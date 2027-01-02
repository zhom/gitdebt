//! The first request for a repository returns its star history.
//!
//! GitHub's star history costs one request per thirty weeks of a repository's
//! life, so even the oldest one is read in a few seconds. A surface that shows
//! stars therefore waits for that read instead of answering with nothing:
//! [`FirstReads::ensure`] runs before the surface loads any data, and says
//! whether the history is there, whether GitHub shows the repository at all,
//! or when to ask again.
//!
//! What keeps this safe:
//!
//!   * **One read per repository.** Requests in this process share one flight,
//!     and processes share the queue row ([`queue::claim_first`]).
//!   * **The read outlives its request.** It runs on its own task, so a client
//!     that gives up does not cancel what the next one needs.
//!   * **The budget rules hold.** A read starts only when the api has budget,
//!     at most [`MAX_READS`] run at once, and one client can start
//!     [`READS_PER_CLIENT`]. Past that the workers read it at their own pace.
//!   * **It writes through the worker's path** ([`worker::read_claimed`]), with
//!     the same completeness and tombstone rules.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    Json,
    extract::{Query, RawPathParams, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use tokio::sync::{Semaphore, watch};
use tokio::time::{Instant, sleep, timeout};

use crate::analyzer::{self, AnalyzerCtx};
use crate::api::{ApiError, ApiState};
use crate::queue::{self, Standing};
use crate::redis::{Decision, HttpLimiter, RedisHandle, WindowLimit};
use crate::repo_endpoints::is_valid_slug;
use crate::worker::{self, Settled, WorkerCtx};

/// How long a data answer waits for a read. A normal one takes one to three
/// seconds.
pub(crate) const DATA_WAIT: Duration = Duration::from_secs(25);
/// The same for an image. GitHub's image proxy gives up after four seconds and
/// then shows a broken image, so the notice has to leave before that. A debug
/// build on a busy test machine is not held to it.
const IMAGE_WAIT: Duration = Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 3 });
/// A read that is not done after this goes to the workers. Under the two
/// minutes after which a claim counts as abandoned.
const READ_LIMIT: Duration = Duration::from_secs(50);
/// How often a flight looks for a result that another process is reading.
const POLL: Duration = Duration::from_millis(400);

/// Reads this process runs at once. Each uses up to eight connections to
/// GitHub, which wants fewer than a hundred for one credential.
const MAX_READS: usize = 8;

/// First reads one client can start. An hour of these is a third of the
/// hourly GitHub budget for repositories of average age.
const READS_PER_CLIENT: WindowLimit = WindowLimit {
    name: "first-read",
    window_secs: 600,
    max_per_window: 60,
};

/// `Retry-After` of a read that runs now and only needs longer.
const RUNNING_RETRY_SECS: u64 = 10;
/// The same for a queued read whose wait nothing measures.
const QUEUED_RETRY_SECS: u64 = 30;
const RETRY_SECS: std::ops::RangeInclusive<u64> = 5..=3_600;

/// What a surface can show of a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstRead {
    /// Its whole star history is in Postgres.
    Ready,
    /// GitHub does not show it to the public.
    NotPublic,
    /// The read is queued and not done.
    Later { retry_after: u64 },
}

impl FirstRead {
    fn later(seconds: u64) -> Self {
        Self::Later {
            retry_after: seconds.clamp(*RETRY_SECS.start(), *RETRY_SECS.end()),
        }
    }

    pub(crate) fn retry_after(self) -> Option<u64> {
        match self {
            Self::Later { retry_after } => Some(retry_after),
            Self::Ready | Self::NotPublic => None,
        }
    }
}

/// Who asks, as the rate limiters name them. The admission layer sets it.
#[derive(Debug, Clone)]
pub(crate) struct Client(pub String);

type Flight = watch::Receiver<Option<FirstRead>>;

pub struct FirstReads {
    analyzer: AnalyzerCtx,
    /// Names this process in the queue rows it claims.
    claimant: String,
    flights: Mutex<HashMap<String, Flight>>,
    permits: Semaphore,
    limiter: Arc<HttpLimiter>,
}

impl FirstReads {
    pub(crate) fn new(analyzer: AnalyzerCtx, redis: Option<Arc<RedisHandle>>) -> Arc<Self> {
        Arc::new(Self {
            analyzer,
            claimant: format!("{:016x}", rand::random::<u64>()),
            flights: Mutex::new(HashMap::new()),
            permits: Semaphore::new(MAX_READS),
            limiter: HttpLimiter::shared(READS_PER_CLIENT, redis),
        })
    }

    fn db(&self) -> &crate::db::Db {
        self.analyzer.cache.db()
    }

    /// Where `repo` stands now, without a read. For a caller that must not
    /// start work, such as the site's build.
    pub(crate) async fn peek(&self, repo: &str) -> anyhow::Result<FirstRead> {
        Ok(match queue::standing(self.db(), repo).await? {
            Standing::Ready => FirstRead::Ready,
            Standing::NotPublic => FirstRead::NotPublic,
            Standing::Parked { seconds } => FirstRead::later(seconds),
            Standing::Open { missing: true } => FirstRead::NotPublic,
            // Nothing is queued, so there is no place in the queue to measure.
            Standing::Open { missing: false } => FirstRead::later(QUEUED_RETRY_SECS),
        })
    }

    /// Wait up to `wait` until `repo` has its star history, and read it from
    /// GitHub when nobody does. `repo` is a validated, lowercase `owner/repo`.
    pub(crate) async fn ensure(
        self: &Arc<Self>,
        repo: &str,
        client: &Client,
        wait: Duration,
    ) -> anyhow::Result<FirstRead> {
        let missing = match queue::standing(self.db(), repo).await? {
            Standing::Ready => return Ok(FirstRead::Ready),
            Standing::NotPublic => return Ok(FirstRead::NotPublic),
            Standing::Parked { seconds } => return Ok(FirstRead::later(seconds)),
            Standing::Open { missing } => missing,
        };
        let running = self.lock_flights().get(repo).cloned();
        let mut flight = match running {
            Some(flight) => flight,
            None if self.may_read(client).await => self.join_or_start(repo),
            // The last answer about a name that GitHub did not show still
            // stands until somebody may ask again.
            None if missing => return Ok(FirstRead::NotPublic),
            None => {
                analyzer::enqueue_fetch(&self.analyzer, repo).await;
                return Ok(FirstRead::later(self.queue_secs(repo).await));
            }
        };
        let landed = timeout(wait, flight.wait_for(Option::is_some)).await;
        Ok(match landed {
            Ok(Ok(result)) => result.unwrap_or(FirstRead::later(RUNNING_RETRY_SECS)),
            // The wait ended first, or the flight's task died.
            Ok(Err(_)) | Err(_) => FirstRead::later(RUNNING_RETRY_SECS),
        })
    }

    /// Whether this request may read from GitHub itself. Otherwise the job is
    /// for the workers.
    async fn may_read(&self, client: &Client) -> bool {
        self.analyzer.github.has_budget().await
            && self.limiter.check(&client.0).await == Decision::Allow
    }

    /// Seconds until the workers likely have `repo`: its place in the queue,
    /// or the reset of the budget when that is further away.
    async fn queue_secs(&self, repo: &str) -> u64 {
        let queued = crate::progress::queued_star_read_secs(self.db(), repo)
            .await
            .unwrap_or(QUEUED_RETRY_SECS);
        queued.max(self.analyzer.github.budget_wait().await)
    }

    fn lock_flights(&self) -> std::sync::MutexGuard<'_, HashMap<String, Flight>> {
        self.flights
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn join_or_start(self: &Arc<Self>, repo: &str) -> Flight {
        let mut flights = self.lock_flights();
        if let Some(flight) = flights.get(repo) {
            return flight.clone();
        }
        let (land, flight) = watch::channel(None);
        flights.insert(repo.to_string(), flight.clone());
        let this = self.clone();
        let repo = repo.to_string();
        tokio::spawn(async move {
            let result = this.fly(&repo).await.unwrap_or_else(|error| {
                tracing::warn!(%repo, %error, "first read failed");
                FirstRead::later(QUEUED_RETRY_SECS)
            });
            // Out of the map before it lands: a request that arrives after
            // this reads the new state from Postgres.
            this.lock_flights().remove(&repo);
            let _ = land.send(Some(result));
        });
        flight
    }

    async fn fly(&self, repo: &str) -> anyhow::Result<FirstRead> {
        let deadline = Instant::now() + READ_LIMIT;
        loop {
            {
                let _permit = self.permits.acquire().await?;
                if queue::claim_first(self.db(), repo, &self.claimant).await? {
                    return self.read(repo, deadline).await;
                }
            }
            // A worker or the other api process has it.
            sleep(POLL).await;
            match queue::standing(self.db(), repo).await? {
                Standing::Open { .. } if Instant::now() < deadline => {}
                Standing::Open { .. } => return Ok(FirstRead::later(RUNNING_RETRY_SECS)),
                Standing::Ready => return Ok(FirstRead::Ready),
                Standing::NotPublic => return Ok(FirstRead::NotPublic),
                Standing::Parked { seconds } => return Ok(FirstRead::later(seconds)),
            }
        }
    }

    async fn read(&self, repo: &str, deadline: Instant) -> anyhow::Result<FirstRead> {
        // Whoever held the row may have published between the look and the
        // claim.
        if queue::standing(self.db(), repo).await? == Standing::Ready {
            queue::complete(self.db(), repo).await?;
            return Ok(FirstRead::Ready);
        }
        let started = Instant::now();
        let ctx = WorkerCtx::new(self.analyzer.github.clone(), self.analyzer.cache.clone());
        let read = worker::read_claimed(&ctx, repo);
        match tokio::time::timeout_at(deadline, read).await {
            Ok(Settled::Published) => {
                let elapsed_ms = started.elapsed().as_millis() as u64;
                tracing::info!(%repo, elapsed_ms, "first read answered a waiting request");
                Ok(FirstRead::Ready)
            }
            Ok(Settled::NotPublic) => Ok(FirstRead::NotPublic),
            Ok(Settled::Retrying) => self.peek(repo).await,
            Err(_) => {
                tracing::warn!(%repo, "first read ran out of time; a worker gets it");
                queue::release_first(self.db(), repo, &self.claimant).await?;
                Ok(FirstRead::later(self.queue_secs(repo).await))
            }
        }
    }
}

/// The repositories a request names outside its path, and whether it may start
/// work. Both are checked by the surface itself, so a wrong value passes here.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Named {
    repos: Option<String>,
    enqueue: Option<String>,
}

fn named_repos(path: &RawPathParams, query: &Named) -> Vec<String> {
    let part = |wanted: &str| {
        path.iter()
            .find_map(|(name, value)| (name == wanted).then_some(value))
    };
    if let (Some(owner), Some(repo)) = (part("owner"), part("repo")) {
        return if is_valid_slug(owner) && is_valid_slug(repo) {
            vec![crate::analyzer::repo_key(owner, repo)]
        } else {
            Vec::new()
        };
    }
    crate::api::parse_overlay_repos(query.repos.as_deref())
        .unwrap_or_default()
        .into_iter()
        .map(|(owner, repo)| crate::analyzer::repo_key(&owner, &repo))
        .collect()
}

async fn ensure_named(
    state: &ApiState,
    repos: &[String],
    may_read: bool,
    client: &Client,
    wait: Duration,
) -> Result<Vec<FirstRead>, ApiError> {
    let reads = repos.iter().map(|repo| async move {
        if may_read {
            state.first_reads.ensure(repo, client, wait).await
        } else {
            state.first_reads.peek(repo).await
        }
    });
    Ok(futures::future::try_join_all(reads).await?)
}

fn client_of(request: &Request) -> Client {
    request
        .extensions()
        .get::<Client>()
        .cloned()
        .unwrap_or_else(|| Client("unknown".to_string()))
}

/// Runs before each data surface of one repository. The surface then always
/// has a complete history, so none of them can state a zero it did not read.
pub(crate) async fn before_data(
    State(state): State<ApiState>,
    path: RawPathParams,
    Query(named): Query<Named>,
    request: Request,
    next: Next,
) -> Response {
    let repos = named_repos(&path, &named);
    let may_read = named.enqueue.as_deref() != Some("0");
    let client = client_of(&request);
    let reads = match ensure_named(&state, &repos, may_read, &client, DATA_WAIT).await {
        Ok(reads) => reads,
        Err(error) => return error.into_response(),
    };
    if reads.contains(&FirstRead::NotPublic) {
        return ApiError::not_found("repo not found").into_response();
    }
    match reads.iter().find_map(|read| read.retry_after()) {
        Some(seconds) => not_yet(
            repos.first().map_or("", String::as_str),
            seconds,
            "gitdebt is reading the star history of this repository from GitHub.",
        ),
        None => next.run(request).await,
    }
}

/// Runs before each image that draws stars. The image of a repository without
/// a history says so in words, and this tells how soon it is worth asking again.
///
/// Its status stays 200: GitHub's image proxy answers any other one with a
/// broken image.
pub(crate) async fn before_image(
    State(state): State<ApiState>,
    path: RawPathParams,
    Query(named): Query<Named>,
    request: Request,
    next: Next,
) -> Response {
    let repos = named_repos(&path, &named);
    let client = client_of(&request);
    let reads = match ensure_named(&state, &repos, true, &client, IMAGE_WAIT).await {
        Ok(reads) => reads,
        Err(error) => return error.into_response(),
    };
    let mut response = next.run(request).await;
    if let Some(seconds) = reads.iter().find_map(|read| read.retry_after()) {
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    }
    response
}

/// The 202 of a data surface: there is an answer, and not yet.
pub(crate) fn not_yet(repo: &str, retry_after: u64, reason: &str) -> Response {
    (
        StatusCode::ACCEPTED,
        [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (header::RETRY_AFTER, HeaderValue::from(retry_after)),
        ],
        Json(serde_json::json!({
            "repo": repo,
            "ready": false,
            "complete": false,
            "retry_after": retry_after,
            "message": format!("{reason} Ask again in {retry_after} seconds."),
        })),
    )
        .into_response()
}
