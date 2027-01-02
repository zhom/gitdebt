use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use reqwest::Response;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, LINK, USER_AGENT};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::Semaphore;

use crate::github_app::AppTokens;
use crate::rate_limit::{Pace, RateLimitTracker, search_source, source_for_token};
use crate::star_history::StarHistoryWeek;

const USER_AGENT_STR: &str = concat!("gitdebt/", env!("CARGO_PKG_VERSION"));
pub(crate) const API_BASE: &str = "https://api.github.com";

/// Pages of a repository's star history fetched in parallel. Even the oldest
/// repository on GitHub has under forty pages, so this mostly hides round-trip
/// latency on those few; the per-token budget, not concurrency, is what bounds
/// the walk.
const STAR_HISTORY_FETCH_CONCURRENCY: usize = 8;

/// Weeks per star-history page. GitHub's maximum, so the walk costs as few
/// requests as the endpoint allows: one per thirty weeks of the repository's
/// life.
const STAR_HISTORY_PER_PAGE: u32 = 30;

/// GitHub refuses any star-history page past this one (422, "Pagination is
/// limited to 100 pages") — 3,000 weeks, longer than GitHub has existed.
const STAR_HISTORY_MAX_PAGES: u32 = 100;

/// Concurrent REST requests one client may have outstanding.
///
/// GitHub asks callers to stay under 100 concurrent requests per token, so
/// this is a courtesy limit owed to GitHub rather than a number sized for the
/// host: these requests are network-bound and cost the 12-vCPU co-tenant box
/// almost nothing. 64 keeps clear headroom under GitHub's line while sitting
/// well above the worker's real peak — the star-fetch pool is deliberately
/// small and each of its jobs fans out to at most
/// [`STAR_HISTORY_FETCH_CONCURRENCY`] pages, alongside single metadata lookups —
/// so the semaphore stays a backstop against a pathological fan-out and never
/// the thing that paces normal ingestion. That pacing belongs to
/// `RateLimitTracker`, which is aware of the actual remaining budget.
///
/// A signed-in visitor's OAuth client is a separate instance with its own
/// permits, which is correct: it spends that user's own GitHub allowance and
/// must not be throttled against the shared worker token's traffic.
const MAX_IN_FLIGHT_REQUESTS: usize = 64;

#[derive(Debug, Error)]
pub enum GithubError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("GitHub token contains invalid header characters")]
    InvalidToken,
    /// The App could not get an installation token, so nothing was asked.
    #[error("GitHub App token unavailable: {0}")]
    AppToken(String),
    #[error("repo not found: {0}")]
    NotFound(String),
    /// The star-history endpoint returned 404. On its own this does not say
    /// whether the repository is gone or merely private, and those have
    /// opposite consequences, so the worker settles it through
    /// `/repos/{owner}/{repo}` before tombstoning anything.
    #[error("star history unavailable: {0}")]
    StarHistoryUnavailable(String),
    /// A 403 with no rate-limit signal: access denied rather than budget
    /// spent. Distinct from [`Self::RateLimited`] so it never pauses the pool,
    /// and from a 404 so it never tombstones a repository as `missing`.
    #[error("access forbidden: {0}")]
    Forbidden(String),
    #[error("rate limited; resets at {0:?}")]
    RateLimited(Option<DateTime<Utc>>),
    #[error("github error {status}: {body}")]
    Api { status: u16, body: String },
}

/// The first page of a star history and the page count `Link: rel="last"`
/// reported with it.
#[derive(Debug)]
pub struct StarHistoryHead {
    /// The newest weeks, newest first, as GitHub returns them.
    pub weeks: Vec<StarHistoryWeek>,
    /// Pages in the whole history, at least 1.
    pub last_page: u32,
}

impl StarHistoryHead {
    /// True when page 1 is the whole history.
    pub fn is_whole(&self) -> bool {
        self.last_page <= 1
    }
}

fn star_history_page_url(base: &str, owner: &str, repo: &str, page: u32) -> String {
    format!(
        "{base}/repos/{owner}/{repo}/stargazers/history?per_page={STAR_HISTORY_PER_PAGE}&page={page}"
    )
}

/// A REST `Authorization` value in the form GitHub's git server takes: basic
/// authentication with the token as the password.
fn git_header(authorization: &HeaderValue) -> Result<HeaderValue, GithubError> {
    let token = authorization
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(GithubError::InvalidToken)?;
    let mut value = HeaderValue::from_str(&format!(
        "Basic {}",
        STANDARD.encode(format!("x-access-token:{token}"))
    ))
    .map_err(|_| GithubError::InvalidToken)?;
    value.set_sensitive(true);
    Ok(value)
}

/// What a client signs its requests with.
#[derive(Clone)]
enum Credential {
    Anonymous,
    /// A personal or OAuth token, as its finished `Authorization` header.
    Token(HeaderValue),
    App(Arc<AppTokens>),
}

#[derive(Clone)]
pub struct GithubClient {
    http: reqwest::Client,
    credential: Credential,
    rate: Arc<RateLimitTracker>,
    /// Bucket key for the rate-limit tracker: a kind prefix (`app` for the
    /// data App, `default` for a personal token, `user` for an OAuth user
    /// token) and the App's client id or the token's hash. Tokens with separate GitHub-side budgets
    /// must each have a distinct source so we don't conflate quotas.
    source: String,
    pace: Pace,
    /// GitHub's REST origin. Only a test points it anywhere else.
    api_base: Arc<str>,
    /// Per-client gate holding this client's share of GitHub's
    /// under-100-concurrent-requests guidance; see [`MAX_IN_FLIGHT_REQUESTS`].
    request_permits: Arc<Semaphore>,
}

impl GithubClient {
    /// Shared client that reads as the data App's installation.
    pub fn for_app(app: AppTokens, rate: Arc<RateLimitTracker>) -> Result<Self, GithubError> {
        let source = format!("github:app:{}", app.client_id());
        Self::with_credential(Credential::App(Arc::new(app)), source, rate)
    }

    /// Shared client for an install without the data App: a personal token,
    /// or none.
    pub fn new(token: Option<&str>, rate: Arc<RateLimitTracker>) -> Result<Self, GithubError> {
        Self::with_token("default", token, rate)
    }

    /// Request-scoped client for a logged-in user's OAuth credential. It uses
    /// the same persistent tracker but a token-derived `github:user:*` bucket,
    /// so the user's allowance is never conflated with the shared budget.
    pub fn for_user_token(&self, token: &str) -> Result<Self, GithubError> {
        Self::with_token("user", Some(token), self.rate.clone())
    }

    fn with_token(
        kind: &str,
        token: Option<&str>,
        rate: Arc<RateLimitTracker>,
    ) -> Result<Self, GithubError> {
        let credential = match token {
            Some(t) => {
                let mut value = HeaderValue::from_str(&format!("Bearer {t}"))
                    .map_err(|_| GithubError::InvalidToken)?;
                value.set_sensitive(true);
                Credential::Token(value)
            }
            None => Credential::Anonymous,
        };
        Self::with_credential(credential, source_for_token(kind, token), rate)
    }

    fn with_credential(
        credential: Credential,
        source: String,
        rate: Arc<RateLimitTracker>,
    ) -> Result<Self, GithubError> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_STR));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        let http = reqwest::Client::builder()
            .default_headers(headers)
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(30))
            .pool_idle_timeout(std::time::Duration::from_secs(90))
            .build()?;
        Ok(Self {
            http,
            credential,
            rate,
            source,
            pace: Pace::Immediate,
            api_base: API_BASE.into(),
            request_permits: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS)),
        })
    }

    /// The same client against a stand-in for GitHub.
    #[doc(hidden)]
    pub fn with_api_base(self, api_base: &str) -> Self {
        Self {
            api_base: api_base.into(),
            ..self
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// The same credential, spent from GitHub's search budget (30 requests a
    /// minute), which GitHub meters apart from the core budget. Its own source
    /// key keeps the tracker from mixing the two.
    pub(crate) fn search_budget(&self) -> Self {
        Self {
            source: search_source(&self.source),
            pace: Pace::Immediate,
            ..self.clone()
        }
    }

    /// The same credential for work nobody is waiting on: its requests are
    /// spread over the hour and leave the rest of the bucket to the others.
    pub fn spread(self) -> Self {
        Self {
            pace: Pace::Spread,
            ..self
        }
    }

    /// Non-blocking budget probe for request-path callers: `true` when
    /// `RateLimitTracker::acquire` would return without sleeping. Request
    /// handlers use this to degrade gracefully (serve stale/cached data)
    /// instead of hanging until the reset — only background workers are
    /// allowed to sleep on quota.
    pub async fn has_budget(&self) -> bool {
        self.has_spare_budget(0.0).await
    }

    /// Whether more than `share` of this client's part of the hourly budget
    /// is open to it right now. Background work nobody is waiting on asks this
    /// before it adds more, so it can never be the reason a visitor's request
    /// finds the shared token at its reserve.
    pub async fn has_spare_budget(&self, share: f64) -> bool {
        self.rate.has_headroom(&self.source, self.pace, share).await
    }

    /// The header that signs a git transfer, when the data App can sign it.
    /// GitHub refuses anonymous transfers from an address that makes many, and
    /// a signed one costs nothing of the REST budget. A personal token signs
    /// none: it may open private repositories, and the App cannot.
    pub(crate) async fn git_authorization(&self) -> Result<Option<HeaderValue>, GithubError> {
        let Credential::App(app) = &self.credential else {
            return Ok(None);
        };
        git_header(&app.authorization(&self.http).await?).map(Some)
    }

    /// Seconds until this client's part of the budget is open again, 0 when it
    /// is open now.
    pub(crate) async fn budget_wait(&self) -> u64 {
        self.rate.wait_secs(&self.source, self.pace).await
    }

    /// Send a GET with rate-limit acquire/record bookkeeping, scoped to
    /// this client's source bucket. All public methods route through this
    /// to keep the per-token budget tracker consistent.
    pub(crate) async fn send(
        &self,
        url: &str,
        accept_override: Option<&'static str>,
    ) -> Result<Response, GithubError> {
        self.rate.acquire(&self.source, self.pace).await;
        let _permit = self
            .request_permits
            .acquire()
            .await
            .expect("GitHub request semaphore is never closed");
        let authorization = match &self.credential {
            Credential::Anonymous => None,
            Credential::Token(value) => Some(value.clone()),
            Credential::App(app) => Some(app.authorization(&self.http).await?),
        };
        let mut req = self.http.get(url);
        if let Some(value) = &authorization {
            req = req.header(AUTHORIZATION, value.clone());
        }
        if let Some(a) = accept_override {
            req = req.header(ACCEPT, a);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                self.rate.record_response(&self.source, None).await;
                return Err(e.into());
            }
        };
        self.rate
            .record_response(&self.source, Some(resp.headers()))
            .await;
        if resp.status() == 401
            && let (Credential::App(app), Some(refused)) = (&self.credential, &authorization)
        {
            app.reject(refused).await;
        }
        // A plain 403 is an access denied and must not pause the worker pool.
        if matches!(resp.status().as_u16(), 403 | 429) && is_rate_limited(&resp) {
            self.rate
                .mark_exhausted(&self.source, Some(resp.headers()))
                .await;
        }
        Ok(resp)
    }

    /// A repository's whole star history, from GitHub's own star-history
    /// endpoint: every week back to the creation week, as GitHub returns them
    /// (newest first). See [`crate::star_history`] for what the records mean
    /// and how they become a day series.
    ///
    /// Page 1 carries `Link: rel="last"`, so the remaining pages are known up
    /// front and fetched concurrently; `buffered` keeps them in page order.
    /// Every page still routes through `RateLimitTracker::acquire` (inside
    /// `send`), so the per-token budget holds — concurrency only reclaims
    /// round-trip latency. The walk is short: one request per thirty weeks of
    /// the repository's life.
    ///
    /// A renamed or transferred repository answers with a redirect to
    /// `/repositories/{id}/…`, which the HTTP client follows.
    pub async fn star_history(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<Vec<StarHistoryWeek>, GithubError> {
        let head = self.star_history_head(owner, repo).await?;
        self.star_history_rest(owner, repo, head).await
    }

    /// Page 1 of a star history: the newest thirty weeks, and how many pages
    /// the whole history has. One request. A refresh that can prove nothing
    /// older changed stops here (see `worker::process`).
    pub async fn star_history_head(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<StarHistoryHead, GithubError> {
        let resp = self
            .send(&star_history_page_url(&self.api_base, owner, repo, 1), None)
            .await?;
        let resp = check_status(resp, &format!("{owner}/{repo}")).await?;
        let last_page = parse_last_page(&resp)
            .unwrap_or(1)
            .clamp(1, STAR_HISTORY_MAX_PAGES);
        Ok(StarHistoryHead {
            weeks: resp.json().await?,
            last_page,
        })
    }

    /// The rest of a history whose first page is `head`, appended to it in
    /// page order. Costs one request per remaining page.
    pub async fn star_history_rest(
        &self,
        owner: &str,
        repo: &str,
        head: StarHistoryHead,
    ) -> Result<Vec<StarHistoryWeek>, GithubError> {
        use futures::stream::{self, StreamExt, TryStreamExt};

        let context = format!("{owner}/{repo}");
        let rest: Vec<Vec<StarHistoryWeek>> = stream::iter(2..=head.last_page)
            .map(|page| {
                let url = star_history_page_url(&self.api_base, owner, repo, page);
                let context = context.as_str();
                async move {
                    let resp = self.send(&url, None).await?;
                    let resp = check_status(resp, context).await?;
                    Ok::<_, GithubError>(resp.json::<Vec<StarHistoryWeek>>().await?)
                }
            })
            .buffered(STAR_HISTORY_FETCH_CONCURRENCY)
            .try_collect()
            .await?;
        let mut weeks = head.weeks;
        weeks.extend(rest.into_iter().flatten());
        Ok(weeks)
    }

    /// Resolve `/users/{login}`. GitHub serves user accounts AND
    /// organizations from this path, so the response's `type` is the only
    /// authoritative way to tell them apart — callers must branch on it
    /// rather than assume an account kind from the URL they intend to use
    /// next. `Ok(None)` is a definitive 404.
    pub async fn user(&self, login: &str) -> Result<Option<User>, GithubError> {
        let url = format!("{}/users/{login}", self.api_base);
        let resp = self.send(&url, None).await?;
        match resp.status().as_u16() {
            200 => Ok(Some(resp.json().await?)),
            404 => Ok(None),
            403 | 429 => Err(GithubError::RateLimited(None)),
            s => Err(GithubError::Api {
                status: s,
                body: resp.text().await.unwrap_or_default(),
            }),
        }
    }

    /// Resolve a commit's author. The author block in the response carries
    /// the GitHub-side `login` + `avatar_url` when GitHub knows the user
    /// behind the commit-author email — otherwise it's null. Lets us turn
    /// "Alex Hp <drunkod@gmail.com>" into "drunkod" with the right avatar
    /// without separately maintaining an email→login mapping.
    pub async fn commit_author(
        &self,
        owner: &str,
        repo: &str,
        sha: &str,
    ) -> Result<Option<CommitAuthorInfo>, GithubError> {
        let url = format!("{}/repos/{owner}/{repo}/commits/{sha}", self.api_base);
        let resp = self.send(&url, None).await?;
        match resp.status().as_u16() {
            200 => {
                let body: CommitResponse = resp.json().await?;
                Ok(body.author)
            }
            404 => Ok(None),
            403 | 429 => Err(GithubError::RateLimited(None)),
            s => Err(GithubError::Api {
                status: s,
                body: resp.text().await.unwrap_or_default(),
            }),
        }
    }

    /// Fetch public repository metadata used by star-history, health and
    /// comparison surfaces. GitHub's repository response already carries
    /// these fields, so retaining them adds no API calls and lets report
    /// request paths remain Postgres-only.
    pub async fn repo_metadata(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<Option<RepoMetadata>, GithubError> {
        Ok(match self.repo_visibility(owner, repo).await? {
            RepoVisibility::Public(metadata) => Some(*metadata),
            RepoVisibility::Private | RepoVisibility::Absent => None,
        })
    }

    /// Repository visibility as three distinct facts, because two of them stop
    /// being interchangeable the moment a credential belongs to an owner.
    ///
    /// [`repo_metadata`] collapses "404" and "200 with `private: true`" into
    /// `Ok(None)`, and its callers turn that into a `missing` tombstone. Under
    /// the shared application token the two are genuinely indistinguishable —
    /// a private repository 404s — so the collapse is harmless. Under an
    /// owner's own credential it is not: their private repository answers 200,
    /// and tombstoning it as `missing` records "this repository does not exist"
    /// about one we positively know does. `missing` then drives a permanent
    /// not-found short-circuit that never re-enqueues, so the repository stays
    /// dead even after it is made public again.
    ///
    /// Callers that tombstone must therefore act on `Absent` alone, and treat
    /// `Private` as a reason to hold off rather than to bury.
    ///
    /// [`repo_metadata`]: Self::repo_metadata
    pub async fn repo_visibility(
        &self,
        owner: &str,
        repo: &str,
    ) -> Result<RepoVisibility, GithubError> {
        let url = format!("{}/repos/{owner}/{repo}", self.api_base);
        let resp = self.send(&url, None).await?;
        match resp.status().as_u16() {
            200 => {
                let metadata: RepoMetadata = resp.json().await?;
                // gitdebt is a public-data product: a private repository never
                // becomes a public page, whatever credential could read it.
                Ok(if metadata.private {
                    RepoVisibility::Private
                } else {
                    RepoVisibility::Public(Box::new(metadata))
                })
            }
            // 451 is a repository that GitHub blocked for a legal notice.
            404 | 451 => Ok(RepoVisibility::Absent),
            429 => Err(GithubError::RateLimited(None)),
            403 if is_rate_limited(&resp) => Err(GithubError::RateLimited(None)),
            s => {
                let body = resp.text().await.unwrap_or_default();
                match s {
                    403 if body.contains(ACCESS_BLOCKED) => Ok(RepoVisibility::Absent),
                    403 => Err(GithubError::Forbidden(format!("{owner}/{repo}"))),
                    _ => Err(GithubError::Api { status: s, body }),
                }
            }
        }
    }

    /// List the repositories a login owns, through the endpoint that
    /// matches the account kind.
    ///
    /// The two endpoints are not interchangeable. `/users/{login}/repos`
    /// takes `type=owner|member|all`, and an authenticated call to it can
    /// include repositories the caller can see but the public cannot.
    /// `/orgs/{org}/repos` takes `type=public|private|forks|sources|member`
    /// and is the only one that can be pinned to `public`. So an
    /// organization is listed through the org path with an explicit public
    /// filter — a private repository must never enter a public analytics
    /// pipeline, not even transiently through a signed-in visitor's token.
    ///
    /// Pagination follows the Link header (`next_link`) per the repo-wide
    /// discipline — never a page-counter loop — and stops at
    /// `min(max_pages, REPO_LIST_MAX_PAGES)`. [`RepoList::truncated`]
    /// reports whether GitHub still had pages left, because the caller's
    /// "top N by stars" pick is only exact over a complete list (neither
    /// endpoint can sort by stars; `sort=pushed` biases a truncated walk
    /// toward active repositories).
    ///
    /// `Ok(None)` is a 404 login, so the caller can tombstone it.
    pub async fn login_repos(
        &self,
        login: &str,
        kind: AccountKind,
        max_pages: usize,
    ) -> Result<Option<RepoList>, GithubError> {
        let page_cap = max_pages.clamp(1, REPO_LIST_MAX_PAGES);
        let mut url = repo_list_url(&self.api_base, login, kind);
        let mut items: Vec<RepoListItem> = Vec::new();
        let mut pages = 0usize;
        let truncated = loop {
            let resp = self.send(&url, None).await?;
            match resp.status().as_u16() {
                200 => {}
                404 => return Ok(None),
                403 | 429 => return Err(GithubError::RateLimited(None)),
                s => {
                    return Err(GithubError::Api {
                        status: s,
                        body: resp.text().await.unwrap_or_default(),
                    });
                }
            }
            let next = next_link(&resp);
            let page: Vec<RepoListItem> = resp.json().await?;
            items.extend(page);
            pages += 1;
            match next {
                Some(_) if pages >= page_cap => break true,
                Some(n) => url = n,
                None => break false,
            }
        };
        Ok(Some(RepoList { items, truncated }))
    }

    /// Public repositories owned by the authenticated user. The explicit
    /// visibility filter prevents a broader OAuth grant from ever feeding a
    /// private slug into gitdebt's public analysis queues.
    pub async fn authenticated_public_repos(&self) -> Result<Vec<RepoListItem>, GithubError> {
        self.authenticated_repo_list(&format!(
            "{}/user/repos?per_page=100&visibility=public&affiliation=owner&sort=pushed",
            self.api_base
        ))
        .await
    }

    /// Public repositories starred by the authenticated user. This list is
    /// used only as an ephemeral warm-up hint; the user↔repo relationship is
    /// never persisted.
    pub async fn authenticated_starred_repos(&self) -> Result<Vec<RepoListItem>, GithubError> {
        self.authenticated_repo_list(&format!("{}/user/starred?per_page=100", self.api_base))
            .await
    }

    async fn authenticated_repo_list(
        &self,
        initial_url: &str,
    ) -> Result<Vec<RepoListItem>, GithubError> {
        let mut url = initial_url.to_string();
        let mut out = Vec::new();
        let mut pages = 0usize;
        loop {
            let resp = self.send(&url, None).await?;
            match resp.status().as_u16() {
                200 => {}
                403 | 429 => return Err(GithubError::RateLimited(None)),
                status => {
                    return Err(GithubError::Api {
                        status,
                        body: resp.text().await.unwrap_or_default(),
                    });
                }
            }
            let next = next_link(&resp);
            out.extend(resp.json::<Vec<RepoListItem>>().await?);
            pages += 1;
            match next {
                Some(next) if pages < REPO_LIST_MAX_PAGES => url = next,
                _ => break,
            }
        }
        Ok(out)
    }
}

/// Page cap for [`GithubClient::login_repos`] — see its docs. 10 pages ×
/// 100 repos bounds one full list walk at ≤10 API calls.
pub const REPO_LIST_MAX_PAGES: usize = 10;

/// First-page URL for a login's owned repositories. Split out from the
/// paginating walk so the endpoint/visibility choice per account kind is
/// testable without a live GitHub.
fn repo_list_url(base: &str, login: &str, kind: AccountKind) -> String {
    match kind {
        AccountKind::Organization => {
            format!("{base}/orgs/{login}/repos?per_page=100&type=public&sort=pushed")
        }
        AccountKind::User => {
            format!("{base}/users/{login}/repos?per_page=100&type=owner&sort=pushed")
        }
    }
}

/// The message of GitHub's 403 for a repository that it took down for its terms
/// of service. Nobody can read such a repository, so it counts as absent.
const ACCESS_BLOCKED: &str = "Repository access blocked";

/// Whether a 403 or 429 is about the budget. GitHub uses 403 for both a spent
/// budget and a denied access, so only positive evidence counts:
/// `x-ratelimit-remaining: 0` (primary) or a `Retry-After` (secondary).
fn is_rate_limited(resp: &Response) -> bool {
    let headers = resp.headers();
    resp.status() == 429
        || headers.contains_key("retry-after")
        || headers
            .get("x-ratelimit-remaining")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<i64>().ok())
            == Some(0)
}

async fn check_status(resp: Response, ctx: &str) -> Result<Response, GithubError> {
    let status = resp.status();
    if status == 404 {
        return Err(GithubError::StarHistoryUnavailable(ctx.to_string()));
    }
    if status == 403 || status == 429 {
        // A bare 403 is an access denial and is surfaced distinctly, so it
        // neither pauses the worker pool nor tombstones the repository.
        if is_rate_limited(&resp) {
            return Err(GithubError::RateLimited(None));
        }
        return Err(GithubError::Forbidden(ctx.to_string()));
    }
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(GithubError::Api {
            status: status.as_u16(),
            body,
        });
    }
    Ok(resp)
}

/// Parses the GitHub Link header and returns the URL with `rel=next`, if any.
/// Format example:
///   `<https://api.github.com/...&page=2>; rel="next", <...&page=10>; rel="last"`
pub fn next_link(resp: &Response) -> Option<String> {
    let header = resp.headers().get(LINK)?.to_str().ok()?;
    parse_next_link(header)
}

pub fn parse_next_link(header: &str) -> Option<String> {
    parse_link_rel(header, "next")
}

/// Returns the `page=N` value from the URL with `rel=last` in the Link
/// header. Used to compute total page count up front so the remainder
/// can be fanned out in parallel. Falls back to `None` (= no second
/// page) if the header or the `page` param is missing.
pub fn parse_last_page(resp: &Response) -> Option<u32> {
    let header = resp.headers().get(LINK)?.to_str().ok()?;
    let url = parse_link_rel(header, "last")?;
    url.split('&')
        .chain(url.split('?').skip(1))
        .find_map(|kv| kv.strip_prefix("page="))
        .and_then(|n| n.parse::<u32>().ok())
}

fn parse_link_rel(header: &str, want_rel: &str) -> Option<String> {
    for part in header.split(',') {
        let part = part.trim();
        let (url_part, rest) = part.split_once(';')?;
        let url_part = url_part.trim();
        if !url_part.starts_with('<') || !url_part.ends_with('>') {
            continue;
        }
        let url = &url_part[1..url_part.len() - 1];
        for attr in rest.split(';') {
            let attr = attr.trim();
            if attr == format!(r#"rel="{want_rel}""#) {
                return Some(url.to_string());
            }
        }
    }
    None
}

/// Which GitHub account kind a login resolves to. Only `Organization` gets
/// the org repos endpoint; every other kind GitHub can report (`User`,
/// `Bot`, `Mannequin`, or something added later) is listed through the
/// user path, which is what those accounts actually serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountKind {
    User,
    Organization,
}

impl AccountKind {
    /// GitHub's `type` discriminator, as stored and re-parsed from cache.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Organization => "Organization",
        }
    }

    /// Case-insensitive so a cached value and a live payload agree.
    pub fn parse(value: &str) -> Self {
        if value.eq_ignore_ascii_case("Organization") {
            Self::Organization
        } else {
            Self::User
        }
    }
}

/// Subset of the `/users/{login}` payload. The star-history pipeline no
/// longer scores accounts; the remaining consumers are repo-author
/// enrichment (`repo_analysis`), which reads the display `login`, and the
/// profile aggregate, which needs the account kind to pick a repos
/// endpoint and the public-repo count to report list coverage honestly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub login: String,
    pub id: u64,
    #[serde(rename = "type", default)]
    pub account_type: Option<String>,
    #[serde(default)]
    pub public_repos: Option<i64>,
}

impl User {
    pub fn kind(&self) -> AccountKind {
        self.account_type
            .as_deref()
            .map_or(AccountKind::User, AccountKind::parse)
    }
}

/// One `login_repos` walk: the repositories collected plus whether the page
/// cap cut the walk short of GitHub's last page.
#[derive(Debug, Clone)]
pub struct RepoList {
    pub items: Vec<RepoListItem>,
    pub truncated: bool,
}

/// What a repository lookup actually established.
///
/// Kept separate from `Option<RepoMetadata>` because "absent" and "private" are
/// different facts with opposite consequences: one justifies a permanent
/// tombstone, the other must never produce one. See
/// [`GithubClient::repo_visibility`].
#[derive(Debug, Clone)]
pub enum RepoVisibility {
    /// Exists and is public: the only case gitdebt may publish.
    Public(Box<RepoMetadata>),
    /// Exists, but is private. Readable only because the caller's credential
    /// has access — never publishable, and never a tombstone.
    Private,
    /// GitHub reports nothing here for this caller. With an unprivileged token
    /// that is the ordinary "deleted or never existed" answer.
    Absent,
}

/// Slimmed public repository response. GitHub returns roughly one hundred
/// fields here; these are the stable repository-level facts used by
/// star-history, health, comparison and SEO report surfaces.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RepoMetadata {
    #[serde(default)]
    pub private: bool,
    /// The name GitHub has for it now. GitHub answers for a renamed or
    /// transferred repository under its old name too.
    #[serde(default)]
    pub full_name: Option<String>,
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub stargazers_count: u64,
    #[serde(default)]
    pub forks_count: u64,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub pushed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub default_branch: Option<String>,
    #[serde(default)]
    pub license: Option<RepoLicense>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub language: Option<String>,
    /// The repository's own one-line description, as its owner wrote it.
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub has_issues: bool,
    #[serde(default)]
    pub has_discussions: bool,
    #[serde(default)]
    pub has_pages: bool,
    #[serde(default)]
    pub is_template: bool,
    #[serde(default)]
    pub subscribers_count: u64,
    /// GitHub's `open_issues_count` includes open pull requests. Keep the
    /// upstream name so consumers do not mislabel it as issue-only.
    #[serde(default)]
    pub open_issues_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RepoLicense {
    #[serde(default)]
    pub spdx_id: Option<String>,
}

/// One entry from `/users/{login}/repos`, slimmed to what the org/user
/// aggregate needs: the slug and the star count (for the client-side
/// top-by-stars sort — the endpoint itself can't sort by stars).
#[derive(Debug, Clone, Deserialize)]
pub struct RepoListItem {
    pub full_name: String,
    #[serde(default)]
    pub stargazers_count: i64,
    #[serde(default)]
    pub fork: bool,
    #[serde(default)]
    pub private: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommitAuthorInfo {
    pub login: Option<String>,
    pub id: Option<u64>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct CommitResponse {
    author: Option<CommitAuthorInfo>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_git_transfer_is_signed_with_the_token_as_its_password() {
        let header = git_header(&HeaderValue::from_static("Bearer ghs_example")).unwrap();
        assert!(header.is_sensitive());
        let encoded = header.to_str().unwrap().strip_prefix("Basic ").unwrap();
        assert_eq!(
            STANDARD.decode(encoded).unwrap(),
            b"x-access-token:ghs_example"
        );
        assert!(git_header(&HeaderValue::from_static("token x")).is_err());
    }

    /// A personal token may open private repositories, so it signs no clone.
    #[tokio::test]
    async fn only_the_data_app_signs_a_git_transfer() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let rate = Arc::new(RateLimitTracker::load(db).await.unwrap());
        for token in [None, Some("ghp_example")] {
            let client = GithubClient::new(token, rate.clone()).unwrap();
            assert_eq!(client.git_authorization().await.unwrap(), None);
        }
    }

    /// A login is a user OR an organization, and only the response's
    /// `type` says which. Deserializing it wrong sends an organization to
    /// the user repos endpoint, where the org's repositories are not what
    /// `type=owner` means.
    #[test]
    fn account_kind_comes_from_the_payload_not_the_url() {
        let org: User = serde_json::from_str(
            r#"{"login":"google","id":1342004,"type":"Organization","public_repos":2913}"#,
        )
        .unwrap();
        assert_eq!(org.kind(), AccountKind::Organization);
        assert_eq!(org.public_repos, Some(2913));

        let user: User =
            serde_json::from_str(r#"{"login":"torvalds","id":1024025,"type":"User"}"#).unwrap();
        assert_eq!(user.kind(), AccountKind::User);
        assert_eq!(user.public_repos, None);

        // An account kind GitHub adds later (or omits) must not be guessed
        // into the org endpoint, which would 404 the whole profile.
        let bot: User =
            serde_json::from_str(r#"{"login":"dependabot","id":1,"type":"Bot"}"#).unwrap();
        assert_eq!(bot.kind(), AccountKind::User);
        let bare: User = serde_json::from_str(r#"{"login":"x","id":2}"#).unwrap();
        assert_eq!(bare.kind(), AccountKind::User);
    }

    #[test]
    fn repo_metadata_decodes_the_retained_public_fields() {
        let metadata: RepoMetadata = serde_json::from_str(
            r#"{
                "id": 1024,
                "private": false,
                "stargazers_count": 123,
                "forks_count": 7,
                "created_at": "2020-01-01T00:00:00Z",
                "archived": true,
                "pushed_at": "2026-07-24T12:30:00Z",
                "updated_at": "2026-07-24T14:00:00Z",
                "default_branch": "main",
                "license": {"spdx_id": "Apache-2.0"},
                "topics": ["analytics", "rust"],
                "language": "Rust",
                "has_issues": true,
                "has_discussions": true,
                "has_pages": false,
                "is_template": false,
                "subscribers_count": 42,
                "open_issues_count": 19
            }"#,
        )
        .unwrap();
        assert_eq!(metadata.id, Some(1024));
        assert!(metadata.archived);
        assert_eq!(metadata.default_branch.as_deref(), Some("main"));
        assert_eq!(
            metadata
                .license
                .as_ref()
                .and_then(|license| license.spdx_id.as_deref()),
            Some("Apache-2.0")
        );
        assert_eq!(metadata.topics, vec!["analytics", "rust"]);
        assert_eq!(metadata.language.as_deref(), Some("Rust"));
        assert!(metadata.has_issues);
        assert!(metadata.has_discussions);
        assert!(!metadata.has_pages);
        assert!(!metadata.is_template);
        assert_eq!(metadata.subscribers_count, 42);
        assert_eq!(metadata.open_issues_count, 19);
        assert!(metadata.pushed_at.is_some());
        assert!(metadata.updated_at.is_some());
    }

    /// The two repos endpoints take different, non-overlapping `type`
    /// filters. `public` exists only on the org endpoint, and it is the
    /// reason an organization is listed there: a private repository must
    /// never enter a public analytics pipeline.
    #[test]
    fn repo_list_endpoint_matches_the_account_kind() {
        let org = repo_list_url(API_BASE, "google", AccountKind::Organization);
        assert!(
            org.starts_with("https://api.github.com/orgs/google/repos?"),
            "{org}"
        );
        assert!(org.contains("type=public"), "{org}");

        let user = repo_list_url(API_BASE, "torvalds", AccountKind::User);
        assert!(
            user.starts_with("https://api.github.com/users/torvalds/repos?"),
            "{user}"
        );
        assert!(user.contains("type=owner"), "{user}");

        // Both pull full pages and bias a capped walk toward active repos,
        // since neither endpoint can sort by stars.
        for url in [org, user] {
            assert!(url.contains("per_page=100"), "{url}");
            assert!(url.contains("sort=pushed"), "{url}");
        }
    }

    #[test]
    fn account_kind_round_trips_through_its_cached_string() {
        for kind in [AccountKind::User, AccountKind::Organization] {
            assert_eq!(AccountKind::parse(kind.as_str()), kind);
        }
        assert_eq!(
            AccountKind::parse("organization"),
            AccountKind::Organization,
            "a case-folded cached value must not silently become a user"
        );
        assert_eq!(AccountKind::parse(""), AccountKind::User);
    }

    #[test]
    fn parses_next_link_among_multiple() {
        let header = r#"<https://api.github.com/x?page=2>; rel="next", <https://api.github.com/x?page=10>; rel="last""#;
        assert_eq!(
            parse_next_link(header),
            Some("https://api.github.com/x?page=2".into()),
        );
    }

    #[test]
    fn parses_no_next_when_only_last() {
        let header = r#"<https://api.github.com/x?page=10>; rel="last", <https://api.github.com/x?page=1>; rel="first""#;
        assert_eq!(parse_next_link(header), None);
    }

    #[test]
    fn parses_last_page_from_real_link_header() {
        // The form GitHub actually sends: `next` and `last` separated by comma.
        let header = r#"<https://api.github.com/repositories/123/stargazers?per_page=100&page=2>; rel="next", <https://api.github.com/repositories/123/stargazers?per_page=100&page=47>; rel="last""#;
        assert_eq!(
            parse_link_rel(header, "last").as_deref(),
            Some("https://api.github.com/repositories/123/stargazers?per_page=100&page=47")
        );
        // The full helper that pulls out the page integer.
        // We inline-call it via the same logic the Response-based variant uses.
        let url = parse_link_rel(header, "last").unwrap();
        let page = url
            .split('&')
            .chain(url.split('?').skip(1))
            .find_map(|kv| kv.strip_prefix("page="))
            .and_then(|n| n.parse::<u32>().ok());
        assert_eq!(page, Some(47));
    }

    #[test]
    fn parses_url_with_semicolons_in_query_safely() {
        // Pathological: a URL containing a semicolon inside angle brackets.
        // Our split-on-comma + split-once on ';' relies on '<...>' being the
        // first segment; semicolons inside the URL would break it. GitHub
        // doesn't emit those, but we document the assumption with a guard.
        let header = r#"<https://api.github.com/x?a=1&b=2>; rel="next""#;
        assert_eq!(
            parse_next_link(header),
            Some("https://api.github.com/x?a=1&b=2".into()),
        );
    }
}
