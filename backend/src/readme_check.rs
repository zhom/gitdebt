//! `/api/readme/{owner}/{repo}/…`: which images of a README are broken, and
//! the README with each one replaced where gitdebt has a counterpart.
//!
//! `check` streams the same result that `check.json` returns: first the shape
//! of the README, then each image as it answers, then the whole report.
//!
//! The addresses come from a stranger's file, so every one is fetched through
//! a client that refuses private networks, on the first request and on each
//! redirect.

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, Sse},
    },
    routing::get,
};
use base64::Engine;
use futures::channel::mpsc;
use futures::stream::{self, StreamExt};
use moka::future::Cache;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use serde::{Deserialize, Serialize};
use url::{Host, Url};

use crate::api::{ApiError, ApiState};
use crate::readme_fix::{self, Found, Replacement};

/// Images one check asks for. A README past it is checked up to here.
const MAX_IMAGES: usize = 120;
const CONCURRENCY: usize = 40;
const MAX_README: usize = 1024 * 1024;

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/api/readme/{owner}/{repo}/check", get(check_stream))
        .route("/api/readme/{owner}/{repo}/check.json", get(check_json))
        .route("/api/readme/{owner}/{repo}/fixed.md", get(fixed_md))
        .route("/api/readme/{owner}/{repo}/fix.patch", get(fix_patch))
        // The addresses of common card services answer here too, so a README
        // is repaired by a change of host alone.
        .route("/api", get(stats_card))
        .route("/api/top-langs", get(top_languages))
        .route("/api/top-langs/", get(top_languages))
        .route("/api/pin", get(pinned_repository))
        .route("/api/pin/", get(pinned_repository))
}

// Fetching an address that a stranger wrote

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_documentation()
                || ip.is_unspecified()
                || ip.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0)
                || (a == 198 && (18..20).contains(&b)))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_public(IpAddr::V4(mapped)),
            // Global unicast is 2000::/3. 6to4 and NAT64 wrap an IPv4 address
            // that this check would not see.
            None => {
                let head = ip.segments()[0];
                (0x2000..0x4000).contains(&head)
                    && head != 0x2002
                    && !(head == 0x2001 && ip.segments()[1] < 0x0200)
            }
        },
    }
}

/// Names resolve only to public addresses, so no name can lead inside.
struct PublicNames;

impl Resolve for PublicNames {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let all: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if all.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(all.into_iter()) as Addrs)
        })
    }
}

/// An address given as a number skips the resolver, so it is refused here.
fn may_fetch(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .port_or_known_default()
            .is_some_and(|port| matches!(port, 80 | 443))
        && matches!(url.host(), Some(Host::Domain(name)) if name.contains('.'))
}

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("gitdebt-readme-check/1 (+https://gitdebt.com/fix)")
        .dns_resolver(Arc::new(PublicNames))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 4 || !may_fetch(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(3))
        .build()
        .expect("a valid client")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Ok,
    Broken,
    /// No answer that proves either: a timeout, a rate limit, a bot wall.
    Unknown,
}

/// The reason for an image whose host names a deployment that is paused.
const SWITCHED_OFF: &str = "switched off";

/// What an answer says about the image. Only an answer that every reader gets
/// counts as broken.
fn judge(code: u16, kind: &str, switched_off: bool) -> (Status, String) {
    match code {
        200..=299 if kind.starts_with("image/") || kind == "application/octet-stream" => {
            (Status::Ok, String::new())
        }
        200..=299 => (Status::Unknown, format!("answers with {kind}")),
        402 | 404 | 410 => (Status::Broken, format!("answers {code}")),
        500..=599 if switched_off => (Status::Broken, format!("answers {code}, {SWITCHED_OFF}")),
        _ => (Status::Unknown, format!("answers {code}")),
    }
}

/// Services that draw an image from the parameters alone: when one address
/// answers, each address does. They are the slow part of a check, so their
/// state is read ahead of it. The path keeps the rest of a host out.
const SERVICES: &[&str] = &[
    "https://komarev.com/ghpvc/?username=gitdebt",
    "https://github-readme-streak-stats.herokuapp.com/?user=gitdebt",
    "https://streak-stats.demolab.com/?user=gitdebt",
    "https://skillicons.dev/icons?i=git",
    "https://github-readme-activity-graph.vercel.app/graph?username=gitdebt",
    "https://github-profile-summary-cards.vercel.app/api/cards/profile-details?username=gitdebt",
    "https://capsule-render.vercel.app/api?type=rect",
    "https://quotes-github-readme.vercel.app/api?type=horizontal",
    "https://readme-typing-svg.herokuapp.com/?lines=gitdebt",
    "https://readme-typing-svg.demolab.com/?lines=gitdebt",
    "https://github-stats-extended.vercel.app/api?username=gitdebt",
    "https://github-readme-stats-fast.vercel.app/api?username=gitdebt",
    "https://github-readme-stats-eight-theta.vercel.app/api?username=gitdebt",
    "https://github-trophies.vercel.app/?username=gitdebt",
    "https://visitor-badge.laobi.icu/badge?page_id=gitdebt",
];
const SERVICES_EVERY: Duration = Duration::from_secs(300);

/// The services that answered in the last pass.
static ANSWERING: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);
/// Images that loaded a short time ago, so that a second check is quick.
static LOADED: LazyLock<Cache<String, ()>> = LazyLock::new(|| {
    Cache::builder()
        .max_capacity(50_000)
        .time_to_live(Duration::from_secs(600))
        .build()
});

/// The host and path that name a service, for `http` and `https` alike.
fn service(url: &Url) -> Option<String> {
    Some(format!(
        "{}{}",
        url.host_str()?,
        url.path().trim_end_matches('/')
    ))
}

/// Keep the state of the common services fresh, so that nobody waits for them.
pub fn spawn_services() {
    tokio::spawn(async {
        let mut every = tokio::time::interval(SERVICES_EVERY);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            every.tick().await;
            let addresses: Vec<Url> = SERVICES
                .iter()
                .filter_map(|address| Url::parse(address).ok())
                .collect();
            let up: HashSet<String> = stream::iter(addresses)
                .map(|url| async move { (ask(&url).await.0 == Status::Ok).then(|| service(&url))? })
                .buffer_unordered(SERVICES.len())
                .filter_map(|one| async move { one })
                .collect()
                .await;
            *ANSWERING.write().unwrap_or_else(|lock| lock.into_inner()) = up;
        }
    });
}

async fn probe(address: &str) -> (Status, String) {
    let Ok(url) = Url::parse(address) else {
        return (Status::Unknown, "not an address".into());
    };
    if !may_fetch(&url) {
        return (Status::Unknown, "not a public address".into());
    }
    let answering = service(&url).is_some_and(|name| {
        ANSWERING
            .read()
            .unwrap_or_else(|lock| lock.into_inner())
            .contains(&name)
    });
    if answering || LOADED.contains_key(address) {
        return (Status::Ok, String::new());
    }
    let answer = ask(&url).await;
    if answer.0 == Status::Ok {
        LOADED.insert(address.to_string(), ()).await;
    }
    answer
}

async fn ask(url: &Url) -> (Status, String) {
    let mut last = (Status::Unknown, String::from("no answer"));
    for turn in 0..2 {
        if turn > 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        match CLIENT
            .get(url.clone())
            .header(header::ACCEPT, "image/*,*/*;q=0.5")
            .send()
            .await
        {
            Ok(answer) => {
                let kind = answer
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .and_then(|kind| kind.to_str().ok())
                    .and_then(|kind| kind.split(';').next())
                    .unwrap_or("no content type")
                    .to_ascii_lowercase();
                // The host names a deployment that is paused or disabled, for
                // everybody. Its other errors belong to one request.
                let off = answer
                    .headers()
                    .get("x-vercel-error")
                    .is_some_and(|error| error.as_bytes().starts_with(b"DEPLOYMENT_"));
                last = judge(answer.status().as_u16(), &kind, off);
                if answer.status().as_u16() < 500 || off {
                    return last;
                }
            }
            // Slow is not broken, and somebody waits for this page.
            Err(error) if error.is_timeout() => return last,
            Err(_) => {
                let host = url.host_str().unwrap_or_default().to_string();
                // A name that does not exist is gone for every reader.
                if tokio::net::lookup_host((host.as_str(), 443)).await.is_err() {
                    last = (Status::Broken, "the host is gone".into());
                }
            }
        }
    }
    last
}

// The check

#[derive(Debug, Clone, Serialize)]
struct Checked {
    line: usize,
    url: String,
    source: bool,
    status: Status,
    #[serde(skip_serializing_if = "String::is_empty")]
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    replacement: Option<Swap>,
}

#[derive(Debug, Clone, Serialize)]
struct Swap {
    url: String,
    shows: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Report {
    owner: String,
    repo: String,
    path: String,
    /// GitHub's editor for the file.
    edit_url: String,
    images: Vec<Checked>,
    broken: usize,
    replaced: usize,
    /// The README with every replaceable broken image replaced.
    fixed: String,
    #[serde(skip)]
    before: String,
}

#[derive(Deserialize)]
struct GithubReadme {
    path: String,
    content: String,
    encoding: String,
    html_url: String,
}

static REPORTS: LazyLock<Cache<String, Arc<Report>>> = LazyLock::new(|| {
    Cache::builder()
        .max_capacity(64 * 1024 * 1024)
        .weigher(|key: &String, report: &Arc<Report>| {
            u32::try_from(key.len() + report.before.len() * 2 + report.images.len() * 300)
                .unwrap_or(u32::MAX)
        })
        .time_to_live(Duration::from_secs(60))
        .build()
});

/// Where a README is.
struct Source {
    path: String,
    /// GitHub's editor for the file.
    edit_url: String,
}

/// The README of a repository. The API gives the file as it is right now, and
/// it knows every name a README can have. When its hourly budget is spent, or
/// it does not answer, the file comes from GitHub's raw host, which has no
/// budget and can be five minutes old.
async fn readme(state: &ApiState, slug: &str) -> Result<(Source, String), ApiError> {
    if state.analyzer.github.has_budget().await {
        match readme_from_api(state, slug).await {
            Err(error) if error.is_server_error() => {
                tracing::debug!(%slug, ?error, "README read moves to the raw host");
            }
            answer => return answer,
        }
    }
    readme_from_raw(slug).await
}

async fn readme_from_api(state: &ApiState, slug: &str) -> Result<(Source, String), ApiError> {
    let answer = state
        .analyzer
        .github
        .send(&format!("https://api.github.com/repos/{slug}/readme"), None)
        .await?;
    match answer.status().as_u16() {
        200 => {}
        404 | 451 => return Err(ApiError::not_found("no public README there")),
        code => return Err(ApiError::unavailable(format!("GitHub answered {code}"))),
    }
    let file: GithubReadme = answer.json().await?;
    if file.encoding != "base64" {
        return Err(ApiError::bad_request("the README is too large to check"));
    }
    let bytes =
        base64::engine::general_purpose::STANDARD.decode(file.content.replace(['\n', '\r'], ""))?;
    let source = Source {
        edit_url: file.html_url.replacen("/blob/", "/edit/", 1),
        path: file.path,
    };
    Ok((source, readme_text(bytes)?))
}

fn readme_text(bytes: Vec<u8>) -> Result<String, ApiError> {
    if bytes.len() > MAX_README {
        return Err(ApiError::bad_request("the README is too large to check"));
    }
    String::from_utf8(bytes).map_err(|_| ApiError::bad_request("the README is not UTF-8 text"))
}

/// The usual names, in the order that GitHub prefers them.
const RAW_NAMES: &[&str] = &[
    ".github/README.md",
    "README.md",
    "readme.md",
    "Readme.md",
    "docs/README.md",
    "README.rst",
    "README",
];

async fn readme_from_raw(slug: &str) -> Result<(Source, String), ApiError> {
    let read = |name: &'static str| async move {
        let answer = CLIENT
            .get(format!(
                "https://raw.githubusercontent.com/{slug}/HEAD/{name}"
            ))
            .send()
            .await?;
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let answer = answer.error_for_status()?;
        Ok::<_, reqwest::Error>(Some((name, first_bytes(answer, MAX_README + 1).await?)))
    };
    let (found, branch) = tokio::join!(
        futures::future::try_join_all(RAW_NAMES.iter().map(|name| read(name))),
        default_branch(slug)
    );
    let Some((name, bytes)) = found?.into_iter().flatten().next() else {
        return Err(ApiError::not_found("no public README there"));
    };
    let source = Source {
        path: name.to_string(),
        edit_url: format!("https://github.com/{slug}/edit/{branch}/{name}"),
    };
    Ok((source, readme_text(bytes)?))
}

/// The start of a body, however long the body is.
async fn first_bytes(mut answer: reqwest::Response, most: usize) -> reqwest::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while bytes.len() < most
        && let Some(chunk) = answer.chunk().await?
    {
        bytes.extend_from_slice(&chunk);
    }
    bytes.truncate(most);
    Ok(bytes)
}

/// The branch that `HEAD` names, from the first line that git itself reads.
async fn default_branch(slug: &str) -> String {
    let refs = async {
        let answer = CLIENT
            .get(format!(
                "https://github.com/{slug}/info/refs?service=git-upload-pack"
            ))
            .send()
            .await
            .ok()?;
        let start = first_bytes(answer, 4096).await.ok()?;
        head_branch(&String::from_utf8_lossy(&start))
    };
    refs.await.unwrap_or_else(|| "HEAD".to_string())
}

fn head_branch(refs: &str) -> Option<String> {
    let (_, name) = refs.split_once("symref=HEAD:refs/heads/")?;
    let name = name.split([' ', '\n', '\0']).next()?;
    (!name.is_empty()).then(|| name.to_string())
}

/// A README that was read and not checked yet.
struct Opened {
    file: Source,
    text: String,
    found: Vec<Found>,
}

async fn open(state: &ApiState, slug: &str) -> Result<Opened, ApiError> {
    let (file, text) = readme(state, slug).await?;
    let folder = file.path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let base = Url::parse(&format!(
        "https://raw.githubusercontent.com/{slug}/HEAD/{folder}{}",
        if folder.is_empty() { "" } else { "/" }
    ))?;
    let found = readme_fix::images(&text, &base);
    Ok(Opened { file, text, found })
}

/// Ask for every image at once. `tell` hears each answer as it arrives.
async fn examine(
    opened: Opened,
    owner: &str,
    repo: &str,
    api: &str,
    tell: impl Fn(&str, Status),
) -> Report {
    let mut addresses: Vec<String> = opened.found.iter().map(|one| one.url.clone()).collect();
    addresses.sort_unstable();
    addresses.dedup();
    addresses.truncate(MAX_IMAGES);
    let mut asked = stream::iter(addresses)
        .map(|address| async move {
            let answer = probe(&address).await;
            (address, answer)
        })
        .buffer_unordered(CONCURRENCY);
    let mut answers = HashMap::new();
    while let Some((address, (status, reason))) = asked.next().await {
        tell(&address, status);
        answers.insert(address, (status, reason));
    }
    report(
        owner,
        repo,
        opened.file,
        opened.text,
        &opened.found,
        &answers,
        api,
    )
}

fn origin(state: &ApiState) -> Result<&str, ApiError> {
    state
        .api_origin
        .as_deref()
        .ok_or_else(|| ApiError::unavailable("no public API origin"))
}

async fn check(state: &ApiState, owner: &str, repo: &str) -> Result<Arc<Report>, ApiError> {
    let slug = format!("{owner}/{repo}");
    REPORTS
        .try_get_with(slug.to_ascii_lowercase(), async {
            let api = origin(state)?;
            let opened = open(state, &slug).await?;
            Ok::<_, ApiError>(Arc::new(examine(opened, owner, repo, api, |_, _| {}).await))
        })
        .await
        .map_err(|error: Arc<ApiError>| error.clone_shared())
}

#[derive(Serialize)]
struct Shape<'a> {
    path: &'a str,
    /// See [`readme_fix::outline`].
    outline: String,
    images: Vec<Place<'a>>,
}

#[derive(Serialize)]
struct Place<'a> {
    line: usize,
    url: &'a str,
    source: bool,
}

#[derive(Serialize)]
struct Answer<'a> {
    url: &'a str,
    status: Status,
}

fn event(name: &str, data: &impl Serialize) -> Event {
    Event::default()
        .event(name)
        .json_data(data)
        .expect("a check event is always JSON")
}

/// The check while it runs. It always reads the README again, because somebody
/// who has just saved the file asks here whether it is right now. A README
/// that cannot be read is an ordinary error status, before the stream starts.
async fn check_stream(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    checked_slug(&owner, &repo)?;
    let api = origin(&state)?.to_string();
    let slug = format!("{owner}/{repo}");
    let opened = open(&state, &slug).await?;
    let shape = event(
        "readme",
        &Shape {
            path: &opened.file.path,
            outline: readme_fix::outline(&opened.text),
            images: opened
                .found
                .iter()
                .map(|one| Place {
                    line: one.line,
                    url: &one.url,
                    source: one.source,
                })
                .collect(),
        },
    );
    let (tell, answers) = mpsc::unbounded();
    // Part of the response, not a task of its own: a closed page stops it.
    let work = async move {
        let report = examine(opened, &owner, &repo, &api, |url, status| {
            let _ = tell.unbounded_send(event("answer", &Answer { url, status }));
        })
        .await;
        let done = event("report", &report);
        REPORTS
            .insert(slug.to_ascii_lowercase(), Arc::new(report))
            .await;
        done
    };
    let events = stream::once(async { shape })
        .chain(stream::select(answers, stream::once(work)))
        .map(Ok::<_, Infallible>);
    let mut response = Sse::new(events).into_response();
    crate::progress::set_stream_headers(response.headers_mut());
    Ok(response)
}

fn report(
    owner: &str,
    repo: &str,
    file: Source,
    before: String,
    found: &[Found],
    answers: &HashMap<String, (Status, String)>,
    api: &str,
) -> Report {
    let mut images = Vec::with_capacity(found.len());
    let mut swaps: Vec<(&Found, Replacement)> = Vec::new();
    for one in found {
        let (status, reason) = answers
            .get(&one.url)
            .cloned()
            .unwrap_or((Status::Unknown, "not checked".into()));
        let swap = (status == Status::Broken)
            .then(|| readme_fix::replacement(&one.url, api))
            .flatten();
        images.push(Checked {
            line: one.line,
            url: one.url.clone(),
            source: one.source,
            status,
            reason,
            replacement: swap.as_ref().map(|swap| Swap {
                url: swap.url.clone(),
                shows: swap.shows,
            }),
        });
        if let Some(swap) = swap {
            swaps.push((one, swap));
        }
    }
    let changes: Vec<_> = swaps.iter().map(|(found, swap)| (*found, swap)).collect();
    Report {
        owner: owner.to_string(),
        repo: repo.to_string(),
        edit_url: file.edit_url,
        path: file.path,
        broken: images
            .iter()
            .filter(|image| image.status == Status::Broken)
            .count(),
        replaced: swaps.len(),
        fixed: readme_fix::rewrite(&before, &changes),
        images,
        before,
    }
}

fn checked_slug(owner: &str, repo: &str) -> Result<(), ApiError> {
    if crate::repo_endpoints::is_valid_slug(owner) && crate::repo_endpoints::is_valid_slug(repo) {
        Ok(())
    } else {
        Err(ApiError::bad_request("invalid owner/repo"))
    }
}

/// Short: somebody who has just saved a README wants the next check to read it.
const CHECK_CACHE: &str = "public, max-age=60, s-maxage=120";

async fn check_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    checked_slug(&owner, &repo)?;
    let report = check(&state, &owner, &repo).await?;
    Ok((
        [(header::CACHE_CONTROL, HeaderValue::from_static(CHECK_CACHE))],
        Json(report.as_ref().clone()),
    )
        .into_response())
}

fn text_response(kind: &'static str, body: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
            (header::CACHE_CONTROL, HeaderValue::from_static(CHECK_CACHE)),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        body,
    )
        .into_response()
}

async fn fixed_md(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    checked_slug(&owner, &repo)?;
    let report = check(&state, &owner, &repo).await?;
    Ok(text_response(
        "text/plain; charset=utf-8",
        report.fixed.clone(),
    ))
}

/// An empty patch means that there is nothing to replace.
async fn fix_patch(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    checked_slug(&owner, &repo)?;
    let report = check(&state, &owner, &repo).await?;
    Ok(text_response(
        "text/x-patch; charset=utf-8",
        readme_fix::patch(&report.path, &report.before, &report.fixed),
    ))
}

/// The same check as a page for a coding agent: what is broken, and the one
/// command that repairs it.
pub(crate) async fn markdown(
    state: &ApiState,
    owner: &str,
    repo: &str,
    api: &str,
) -> Result<String, ApiError> {
    let report = check(state, owner, repo).await?;
    let slug = format!("{owner}/{repo}");
    Ok(format!(
        "{}\nMore images for this README, each with its snippet: {api}/api/md/{}\n",
        page(&report, api, usize::MAX),
        if owner.eq_ignore_ascii_case(repo) {
            owner
        } else {
            &slug
        }
    ))
}

/// Rows of the MCP tool's table. The command repairs the others too.
const TOOL_ROWS: usize = 25;

/// The same check for the MCP tool, with the way to repair a README without a
/// checkout.
pub(crate) async fn tool_markdown(
    state: &ApiState,
    owner: &str,
    repo: &str,
    api: &str,
) -> Result<String, ApiError> {
    let report = check(state, owner, repo).await?;
    let mut out = page(&report, api, TOOL_ROWS);
    out.push_str(&loading(&report));
    if report.replaced > 0 {
        out.push_str(&format!(
            "\nWithout a checkout: open {} and paste the whole fixed file.\n\nA replacement \
             shows figures of the same kind in the design of gitdebt. It keeps a dark theme, and \
             no other option of the old address (theme, layout, colors).\n",
            report.edit_url
        ));
    }
    if report
        .images
        .iter()
        .any(|one| one.reason.ends_with(SWITCHED_OFF))
    {
        out.push_str(
            "\n\"Switched off\" is what the host itself says about the service, for every reader.\n",
        );
    }
    let unknown = report
        .images
        .iter()
        .filter(|one| one.status == Status::Unknown)
        .count();
    if unknown > 0 {
        out.push_str(&format!(
            "\n{unknown} of the {} images gave no clear answer (a time limit or a block for \
             programs). They are not counted as broken.\n",
            report.images.len()
        ));
    }
    Ok(out)
}

/// The images that a README has and that load, for somebody who wants to add
/// another one or who sees more broken ones than this check.
fn loading(report: &Report) -> String {
    let mut seen = HashSet::new();
    let lines: Vec<String> = report
        .images
        .iter()
        .filter(|one| one.status == Status::Ok && seen.insert(one.url.as_str()))
        .take(TOOL_ROWS)
        .map(|one| format!("- line {}: `{}`\n", one.line, one.url.replace('`', "%60")))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("\nImages that load:\n\n{}", lines.concat())
}

fn page(report: &Report, api: &str, rows: usize) -> String {
    let slug = format!("{}/{}", report.owner, report.repo);
    let mut out = format!("# Broken images in {} of {slug}\n\n", report.path);
    if report.images.is_empty() {
        out.push_str("This README has no images.\n");
    } else if report.broken == 0 {
        out.push_str(&format!(
            "None of the {} images is broken.\n",
            report.images.len()
        ));
    } else {
        out.push_str(&format!(
            "{} of the {} images no longer load. Replacements: {}.\n\n",
            report.broken,
            report.images.len(),
            report.replaced
        ));
        out.push_str("| Line | Broken image | Why | Replacement |\n| --- | --- | --- | --- |\n");
        for image in report
            .images
            .iter()
            .filter(|one| one.status == Status::Broken)
            .take(rows)
        {
            out.push_str(&format!(
                "| {} | `{}` | {} | {} |\n",
                image.line,
                image.url.replace('|', "%7C").replace('`', "%60"),
                image.reason,
                image.replacement.as_ref().map_or_else(
                    || "none, remove it or fix its address".to_string(),
                    |swap| format!("{}: `{}`", swap.shows, swap.url),
                ),
            ));
        }
        out.push('\n');
        if report.broken > rows {
            out.push_str(&format!(
                "{} more: {api}/api/readme/{slug}/check.json\n\n",
                report.broken - rows
            ));
        }
    }
    if report.replaced > 0 {
        out.push_str(&format!(
            "Apply the replacements in a checkout of {slug}:\n\n```bash\ncurl -fsSL {api}/api/readme/{slug}/fix.patch | git apply --allow-empty\n```\n\n\
             The whole fixed file: {api}/api/readme/{slug}/fixed.md\n\n\
             The command changes nothing when no image is left to replace. Only the addresses of broken images change. The replacements need no account and no token.\n"
        ));
    }
    out
}

// Addresses of common card services

#[derive(Deserialize)]
struct Card {
    username: Option<String>,
    repo: Option<String>,
    theme: Option<String>,
}

impl Card {
    /// Where the matching gitdebt image is. GitHub's image proxy follows the
    /// redirect, and the theme name is mapped to one of the two grounds.
    fn redirect(&self, asset: &str) -> Result<Response, ApiError> {
        let login = self
            .username
            .as_deref()
            .filter(|login| crate::cards::is_valid_login(login))
            .ok_or_else(|| ApiError::bad_request("add ?username=YOUR_LOGIN"))?;
        let dark = self.theme.as_deref().is_some_and(readme_fix::is_dark_theme);
        let mut to = match (&self.repo, asset) {
            (Some(repo), "pin") if crate::repo_endpoints::is_valid_slug(repo) => {
                format!("/api/repos/{login}/{repo}/card.svg")
            }
            (_, "pin") => return Err(ApiError::bad_request("add &repo=NAME")),
            _ => format!("/api/users/{login}/{asset}"),
        };
        to.push_str(if dark {
            "?theme=dark&animate=1"
        } else {
            "?animate=1"
        });
        let to = HeaderValue::from_str(&to)
            .map_err(|_| ApiError::bad_request("add ?username=YOUR_LOGIN"))?;
        Ok((
            StatusCode::FOUND,
            [
                (header::LOCATION, to),
                (
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=86400"),
                ),
            ],
        )
            .into_response())
    }
}

async fn stats_card(Query(card): Query<Card>) -> Result<Response, ApiError> {
    card.redirect("card.svg")
}

async fn top_languages(Query(card): Query<Card>) -> Result<Response, ApiError> {
    card.redirect("stats/languages.svg")
}

async fn pinned_repository(Query(card): Query<Card>) -> Result<Response, ApiError> {
    card.redirect("pin")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_are_never_public() {
        for ip in [
            "10.0.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
            "2002:0a00:0001::1",
            "64:ff9b::a00:1",
            "2001::1",
        ] {
            assert!(!is_public(ip.parse().expect("ip")), "{ip}");
        }
        for ip in [
            "1.1.1.1",
            "140.82.121.3",
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
        ] {
            assert!(is_public(ip.parse().expect("ip")), "{ip}");
        }
    }

    #[test]
    fn only_plain_public_names_are_fetched() {
        for bad in [
            "http://127.0.0.1/a",
            "http://[::1]/a",
            "http://2130706433/a",
            "http://localhost/a",
            "https://user:pass@x.dev/a",
            "https://x.dev:8080/a",
            "ftp://x.dev/a",
            "http://postgres/a",
        ] {
            assert!(!Url::parse(bad).is_ok_and(|url| may_fetch(&url)), "{bad}");
        }
        assert!(may_fetch(
            &Url::parse("https://img.shields.io/x").expect("url")
        ));
    }

    #[tokio::test]
    async fn a_name_that_points_inside_is_refused() {
        assert_ne!(
            probe("http://localhost.localdomain/a.svg").await.0,
            Status::Ok
        );
        let inside = PublicNames
            .resolve("localhost".parse().expect("name"))
            .await;
        assert!(inside.is_err());
    }

    #[test]
    fn only_a_definite_answer_is_broken() {
        assert_eq!(judge(200, "image/svg+xml", false).0, Status::Ok);
        for code in [402, 404, 410] {
            assert_eq!(judge(code, "text/plain", false).0, Status::Broken);
        }
        assert_eq!(judge(503, "text/plain", true).0, Status::Broken);
        for code in [403, 405, 429, 500, 503] {
            assert_eq!(
                judge(code, "text/plain", false).0,
                Status::Unknown,
                "{code}"
            );
        }
        assert_eq!(judge(200, "text/html", false).0, Status::Unknown);
    }

    #[test]
    fn a_service_is_its_host_and_path_and_nothing_else_there() {
        let name = |text: &str| service(&Url::parse(text).expect("url"));
        let known: HashSet<_> = SERVICES.iter().filter_map(|one| name(one)).collect();
        assert_eq!(known.len(), SERVICES.len());
        for same in [
            "http://streak-stats.demolab.com?user=ada&theme=dark",
            "https://komarev.com/ghpvc?username=ada",
            "https://skillicons.dev/icons?i=rust,go",
        ] {
            assert!(known.contains(&name(same).expect("a name")), "{same}");
        }
        for other in [
            "https://komarev.com/logo.png",
            "https://streak-stats.demolab.com/demo/",
            "https://img.shields.io/badge/a-b-red",
        ] {
            assert!(!known.contains(&name(other).expect("a name")), "{other}");
        }
        for address in SERVICES {
            assert!(may_fetch(&Url::parse(address).expect("url")), "{address}");
        }
    }

    fn sample() -> Report {
        let text = "# Ada\n![s](https://github-readme-stats.vercel.app/api?username=ada)\n![v](https://visitor-badge.glitch.me/badge?page_id=ada)\n![ok](https://x.dev/ok.svg)\n";
        let base = Url::parse("https://raw.githubusercontent.com/ada/ada/HEAD/").expect("url");
        let found = readme_fix::images(text, &base);
        let answers = found
            .iter()
            .map(|one| {
                let code = if one.url.contains("x.dev") { 200 } else { 410 };
                (one.url.clone(), judge(code, "image/svg+xml", false))
            })
            .collect();
        report(
            "ada",
            "ada",
            Source {
                path: "README.md".into(),
                edit_url: "https://github.com/ada/ada/edit/main/README.md".into(),
            },
            text.to_string(),
            &found,
            &answers,
            "https://api.gitdebt.com",
        )
    }

    #[test]
    fn the_default_branch_comes_from_the_first_line_of_the_refs() {
        let refs = "001e# service=git-upload-pack\n0000015d1a2b HEAD\0multi_ack symref=HEAD:refs/heads/trunk/next object-format=sha1\n003f3c4d refs/heads/a\n";
        assert_eq!(head_branch(refs).as_deref(), Some("trunk/next"));
        assert_eq!(head_branch("001e# service=git-upload-pack\n"), None);
        assert_eq!(head_branch("symref=HEAD:refs/heads/ x"), None);
    }

    #[test]
    fn a_report_counts_replaces_and_leaves_the_rest() {
        let report = sample();
        assert_eq!(
            (report.images.len(), report.broken, report.replaced),
            (3, 2, 1)
        );
        assert_eq!(
            report.edit_url,
            "https://github.com/ada/ada/edit/main/README.md"
        );
        assert!(
            report
                .fixed
                .contains("https://api.gitdebt.com/api/users/ada/card.svg?animate=1")
        );
        assert!(report.fixed.contains("visitor-badge.glitch.me"));
        assert!(report.fixed.contains("https://x.dev/ok.svg"));
    }

    #[test]
    fn the_agent_page_holds_one_command_and_every_broken_line() {
        let text = page(&sample(), "https://api.gitdebt.com", usize::MAX);
        assert!(text.contains("2 of the 3 images no longer load. Replacements: 1."));
        assert!(text.contains("curl -fsSL https://api.gitdebt.com/api/readme/ada/ada/fix.patch | git apply --allow-empty"));
        assert!(text.contains("| 2 |") && text.contains("| 3 |") && !text.contains("x.dev/ok.svg"));
        assert!(loading(&sample()).contains("- line 4: `https://x.dev/ok.svg`\n"));
        let short = page(&sample(), "https://api.gitdebt.com", 1);
        assert!(short.contains("| 2 |") && !short.contains("| 3 |"));
        assert!(short.contains("1 more: https://api.gitdebt.com/api/readme/ada/ada/check.json"));
    }

    #[test]
    fn old_card_addresses_redirect_to_the_matching_image() {
        let card = |username: &str, repo: Option<&str>, theme: Option<&str>| Card {
            username: Some(username.into()),
            repo: repo.map(str::to_string),
            theme: theme.map(str::to_string),
        };
        let to = |answer: Response| {
            assert_eq!(answer.status(), StatusCode::FOUND);
            answer.headers()[header::LOCATION]
                .to_str()
                .expect("text")
                .to_string()
        };
        assert_eq!(
            to(card("ada", None, Some("radical"))
                .redirect("card.svg")
                .expect("redirect")),
            "/api/users/ada/card.svg?theme=dark&animate=1"
        );
        assert_eq!(
            to(card("ada", Some("engine"), None)
                .redirect("pin")
                .expect("redirect")),
            "/api/repos/ada/engine/card.svg?animate=1"
        );
        assert!(card("a/../b", None, None).redirect("card.svg").is_err());
        assert!(card("ada", None, None).redirect("pin").is_err());
        assert!(card("ada", Some("x/../y"), None).redirect("pin").is_err());
    }
}
