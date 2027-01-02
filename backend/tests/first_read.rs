//! The first request for a repository that gitdebt never read, on each public
//! surface that shows stars, against a real Postgres, the real router, and a
//! stand-in for GitHub.
//!
//! Gated on `GITDEBT_TEST_DATABASE_URL`, like the other suites. Each test uses
//! names of its own, so they run together on one database.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get as on_get;
use axum::{Json, Router};
use chrono::{Datelike, Utc};
use gitdebt::{
    analyzer::AnalyzerCtx,
    api::{ApiState, router},
    cache::Cache,
    db::Db,
    github::GithubClient,
    rate_limit::{RateLimitTracker, source_for_token},
    repo_history::RepoStorage,
};
use serde_json::{Value, json};
use tower::ServiceExt;

const WEEK: i64 = 7 * 86_400;

/// What the stand-in says about a repository, by how its name starts:
///
/// | Name | GitHub's answer |
/// | --- | --- |
/// | `small` | 80 stars in one page of weeks |
/// | `large` | 65 weeks over three pages, 650 stars |
/// | `hidden` | a count of 1 and an empty history |
/// | `empty` | no stars |
/// | `legal`, `terms` | blocked, 451 and 403 |
/// | `down` | 500 |
/// | anything else | 404, until [`Github::publish`] |
#[derive(Clone, Default)]
struct Github {
    lookups: Arc<AtomicUsize>,
    pages: Arc<AtomicUsize>,
    public: Arc<std::sync::Mutex<Vec<String>>>,
}

impl Github {
    fn publish(&self, repo: &str) {
        self.public.lock().unwrap().push(repo.to_string());
    }

    fn lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }

    fn pages(&self) -> usize {
        self.pages.load(Ordering::SeqCst)
    }

    /// Serve, and return the address.
    async fn serve(&self) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new()
            .route("/repos/{owner}/{repo}", on_get(lookup))
            .route(
                "/repos/{owner}/{repo}/stargazers/history",
                on_get(star_weeks),
            )
            .with_state(self.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        address
    }
}

fn blocked(status: StatusCode) -> Response {
    (
        status,
        Json(json!({ "message": "Repository access blocked" })),
    )
        .into_response()
}

async fn lookup(
    State(github): State<Github>,
    Path((owner, repo)): Path<(String, String)>,
) -> Response {
    github.lookups.fetch_add(1, Ordering::SeqCst);
    // Long enough that requests sent together are all waiting for one read.
    tokio::time::sleep(Duration::from_millis(60)).await;
    let stars = match repo.as_str() {
        name if name.starts_with("small") => 80,
        name if name.starts_with("large") => 650,
        name if name.starts_with("hidden") => 1,
        name if name.starts_with("empty") => 0,
        name if name.starts_with("legal") => {
            return blocked(StatusCode::UNAVAILABLE_FOR_LEGAL_REASONS);
        }
        name if name.starts_with("terms") => return blocked(StatusCode::FORBIDDEN),
        name if name.starts_with("down") => {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        _ if github
            .public
            .lock()
            .unwrap()
            .contains(&format!("{owner}/{repo}")) =>
        {
            80
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    Json(json!({
        "id": 1,
        "private": false,
        "stargazers_count": stars,
        "forks_count": 3,
        "created_at": "2024-01-01T00:00:00Z",
    }))
    .into_response()
}

#[derive(serde::Deserialize)]
struct Page {
    page: i64,
}

async fn star_weeks(
    State(github): State<Github>,
    Path((_, repo)): Path<(String, String)>,
    Query(Page { page }): Query<Page>,
) -> Response {
    github.pages.fetch_add(1, Ordering::SeqCst);
    let today = Utc::now().date_naive();
    let sunday = today - chrono::Duration::days(today.weekday().num_days_from_sunday().into());
    let newest = sunday
        .and_time(chrono::NaiveTime::MIN)
        .and_utc()
        .timestamp();
    let (weeks, per_week) = match repo.as_str() {
        name if name.starts_with("large") => (65, 10),
        name if name.starts_with("hidden") || name.starts_with("empty") => (4, 0),
        _ => (8, 10),
    };
    let on_page = ((page - 1) * 30..(page * 30).min(weeks))
        .map(|back| {
            json!({
                "week": newest - back * WEEK,
                "total": per_week,
                "days": [per_week, 0, 0, 0, 0, 0, 0],
            })
        })
        .collect::<Vec<_>>();
    let last = (weeks + 29) / 30;
    let mut headers = HeaderMap::new();
    if last > 1 {
        let link = format!("<http://github.test/history?per_page=30&page={last}>; rel=\"last\"");
        headers.insert(header::LINK, link.parse().unwrap());
    }
    (headers, Json(on_page)).into_response()
}

struct Site {
    db: Db,
    github: Github,
    /// Two api processes on one database, as in production.
    replicas: [ApiState; 2],
    owner: String,
}

impl Site {
    /// `None` without a test database. `name` keeps the tests apart.
    async fn open(name: &str) -> Option<Self> {
        let db = gitdebt::test_db::shared().await?;
        let github = Github::default();
        let address = github.serve().await;
        let owner = format!("gitdebt-first-{name}-{}", std::process::id());
        let token = format!("token-of-{owner}");
        cleanup(&db, &owner).await;
        let replicas = [
            state(&db, &address, &token).await,
            state(&db, &address, &token).await,
        ];
        Some(Self {
            db,
            github,
            replicas,
            owner,
        })
    }

    fn repo(&self, name: &str) -> String {
        format!("{}/{name}", self.owner)
    }

    async fn get(&self, uri: &str) -> Response {
        get(&self.replicas[0], uri, "192.0.2.1").await
    }

    async fn queue_row(&self, repo: &str) -> Option<(String, bool)> {
        sqlx::query_as(
            "SELECT status, next_attempt_at > NOW() FROM star_fetch_queue WHERE repo = $1",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await
        .unwrap()
    }

    async fn close(self) {
        cleanup(&self.db, &self.owner).await;
    }
}

async fn state(db: &Db, github: &str, token: &str) -> ApiState {
    let rate = Arc::new(RateLimitTracker::load(db.clone()).await.expect("tracker"));
    let client = GithubClient::new(Some(token), rate)
        .expect("github client")
        .with_api_base(github);
    ApiState::with_settings(
        AnalyzerCtx {
            github: Arc::new(client),
            cache: Cache::new(db.clone()),
        },
        None,
        Arc::new(RepoStorage::from_env()),
        None,
        "https://frontend.test".to_string(),
        Some("https://api.test".to_string()),
        None,
    )
    .expect("api state")
}

async fn cleanup(db: &Db, owner: &str) {
    for table in [
        "star_fetch_queue",
        "repo_analysis_queue",
        "repo_star_days",
        "repo_history",
        "repos",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {table} WHERE repo LIKE $1"
        )))
        .bind(format!("{owner}/%"))
        .execute(&db.pool)
        .await
        .expect("cleanup");
    }
}

async fn get(state: &ApiState, uri: &str, client: &str) -> Response {
    let request = Request::builder()
        .uri(uri)
        .header("x-forwarded-for", client)
        .body(Body::empty())
        .expect("request");
    router(state.clone())
        .oneshot(request)
        .await
        .expect("answer")
}

async fn bytes(response: Response) -> Vec<u8> {
    axum::body::to_bytes(response.into_body(), 1 << 22)
        .await
        .expect("body")
        .to_vec()
}

async fn text(response: Response) -> String {
    String::from_utf8(bytes(response).await).expect("text")
}

async fn body_json(response: Response) -> Value {
    serde_json::from_slice(&bytes(response).await).expect("json")
}

fn retry_after(response: &Response) -> u64 {
    response
        .headers()
        .get(header::RETRY_AFTER)
        .expect("Retry-After")
        .to_str()
        .unwrap()
        .parse()
        .expect("seconds")
}

/// The words of the notices that an image shows in place of a figure.
const NOTICES: [&str; 6] = [
    "No star history yet",
    "Reading the star history",
    "GitHub has no public repository",
    "READING STARS",
    "REPOSITORY NOT FOUND",
    "check back soon",
];

macro_rules! open {
    ($name:literal) => {
        match Site::open($name).await {
            Some(site) => site,
            None => {
                eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
                return;
            }
        }
    };
}

#[tokio::test]
async fn each_data_surface_answers_its_first_request_with_the_stars() {
    let site = open!("data");

    let stars = body_json(
        site.get(&format!(
            "/api/repos/{}/stars.json",
            site.repo("small-json")
        ))
        .await,
    )
    .await;
    assert_eq!(stars["total_stars"], 80);
    assert_eq!(stars["complete"], true);
    assert_eq!(stars["series"].as_array().unwrap().len(), 8);

    let csv = text(
        site.get(&format!("/api/repos/{}/stars.csv", site.repo("small-csv")))
            .await,
    )
    .await;
    assert_eq!(csv.trim().lines().count(), 9, "{csv}");
    assert!(csv.trim().ends_with(",80,10"), "{csv}");

    let analyze = site
        .get(&format!(
            "/api/repos/{}/analyze",
            site.repo("small-analyze")
        ))
        .await;
    assert_eq!(analyze.status(), StatusCode::OK);
    let analyze = body_json(analyze).await;
    assert_eq!(analyze["total_stars"], 80);
    assert_eq!(analyze["history_complete"], true);
    assert_eq!(analyze["pending"], false);

    let rank = body_json(
        site.get(&format!("/api/repos/{}/rank.json", site.repo("small-rank")))
            .await,
    )
    .await;
    assert_eq!(rank["stars"], 80);

    let shield = body_json(
        site.get(&format!(
            "/api/repos/{}/shield.json?days=365",
            site.repo("small-shield")
        ))
        .await,
    )
    .await;
    assert_eq!(shield["message"], "+80");

    let usage = body_json(
        site.get(&format!("/api/repos/{}/usage", site.repo("small-usage")))
            .await,
    )
    .await;
    assert_eq!(usage["stars_total"], 80);

    let badges = body_json(
        site.get(&format!(
            "/api/repos/{}/earned-badges.json",
            site.repo("small-badges")
        ))
        .await,
    )
    .await;
    let momentum = badges
        .as_array()
        .unwrap()
        .iter()
        .find(|badge| badge["id"] == "momentum")
        .expect("momentum");
    assert_eq!(momentum["pending"], false);

    for (uri, figures) in [
        (
            format!("/api/repos/{}/report.md", site.repo("small-report")),
            1,
        ),
        (format!("/api/md/{}", site.repo("small-md")), 1),
        (
            format!(
                "/api/md/vs/{}/{}",
                site.repo("small-left"),
                site.repo("small-right")
            ),
            2,
        ),
    ] {
        let response = site.get(&uri).await;
        assert_eq!(response.status(), StatusCode::OK, "{uri}");
        let body = text(response).await;
        assert!(body.matches("| 80 |").count() >= figures, "{uri}: {body}");
    }

    site.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_image_draws_the_stars_on_its_first_request() {
    let site = open!("image");
    let mut names = 0;
    let mut fresh = || {
        names += 1;
        site.repo(&format!("small-{names}"))
    };
    for path in [
        "chart.svg",
        "chart.png",
        "chart.webp",
        "chart.gif",
        "usage.svg",
        "usage.png",
        "usage.webp",
        "badge.svg",
        "badge.png",
        "badge.webp",
        "badge.svg?type=rank",
        "card.svg",
        "card.png",
        "card.webp",
        "card.gif",
        "og.png",
        "og.webp",
        "robot.svg",
        "robot.png",
        "robot.webp",
        "robot.gif",
    ] {
        let uri = format!("/api/repos/{}/{path}", fresh());
        assert_drawn(&site, &uri).await;
    }
    for path in [
        "chart.svg",
        "chart.png",
        "chart.webp",
        "chart.gif",
        "og.png",
        "og.webp",
    ] {
        let uri = format!("/api/{path}?repos={},{}", fresh(), fresh());
        assert_drawn(&site, &uri).await;
    }
    // Every one of them made its own read.
    assert_eq!(site.github.lookups(), 21 + 6 * 2);
    site.close().await;
}

async fn assert_drawn(site: &Site, uri: &str) {
    let response = site.get(uri).await;
    assert_eq!(response.status(), StatusCode::OK, "{uri}");
    assert_eq!(response.headers().get(header::RETRY_AFTER), None, "{uri}");
    let vector = uri.contains(".svg");
    let body = bytes(response).await;
    assert!(!body.is_empty(), "{uri}");
    if vector {
        let svg = String::from_utf8(body).unwrap();
        // A card letters each digit on a wheel of its own.
        let wheels = svg.contains("class=\"w8\"") && svg.contains("class=\"w0\"");
        assert!(svg.contains("80") || wheels, "{uri}: {svg}");
        for notice in NOTICES {
            assert!(!svg.contains(notice), "{uri} says {notice}");
        }
    }
}

#[tokio::test]
async fn each_mcp_tool_answers_its_first_call_with_the_stars() {
    let site = open!("mcp");
    for (tool, arguments, wanted) in [
        (
            "get_star_history",
            json!({ "repository": site.repo("small-a") }),
            "Stars now: 80",
        ),
        (
            "get_repository_report",
            json!({ "repository": site.repo("small-b") }),
            "| GitHub stars | 80 |",
        ),
        (
            "compare_repositories",
            json!({ "repositories": [site.repo("small-c"), site.repo("large-d")] }),
            "| 650 |",
        ),
    ] {
        let (answer, is_error) = call_tool(&site, tool, arguments).await;
        assert!(!is_error, "{tool}: {answer}");
        assert!(answer.contains(wanted), "{tool}: {answer}");
    }
    let (answer, _) = call_tool(
        &site,
        "get_repository_report",
        json!({ "repository": site.repo("small-e") }),
    )
    .await;
    assert!(
        answer.contains(
            "gitdebt is analyzing the commits for the first time. Call this tool again in"
        ),
        "{answer}"
    );
    let (answer, is_error) = call_tool(
        &site,
        "get_star_history",
        json!({ "repository": site.repo("nothing") }),
    )
    .await;
    assert!(
        is_error && answer.contains("not a public GitHub repository"),
        "{answer}"
    );
    site.close().await;
}

async fn call_tool(site: &Site, name: &str, arguments: Value) -> (String, bool) {
    let message = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    });
    let request = Request::post("/mcp")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(message.to_string()))
        .expect("request");
    let response = router(site.replicas[0].clone())
        .oneshot(request)
        .await
        .expect("answer");
    let result = body_json(response).await["result"].clone();
    (
        result["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_string(),
        result["isError"].as_bool().expect("isError"),
    )
}

#[tokio::test]
async fn health_data_gives_an_estimate_and_queues_the_analysis() {
    let site = open!("health");
    for file in ["health.json", "stats.json"] {
        let repo = site.repo(&format!("small-{}", file.replace('.', "-")));
        let response = site.get(&format!("/api/repos/{repo}/{file}")).await;
        assert_eq!(response.status(), StatusCode::ACCEPTED, "{file}");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let wait = retry_after(&response);
        assert!((5..=3_600).contains(&wait), "{wait}");
        let body = body_json(response).await;
        assert_eq!(body["ready"], false);
        assert_eq!(body["retry_after"], wait);
        let priority: Option<i64> = sqlx::query_scalar(
            "SELECT priority FROM repo_analysis_queue WHERE repo = $1 AND status = 'pending'",
        )
        .bind(&repo)
        .fetch_optional(&site.db.pool)
        .await
        .unwrap();
        let priority = priority.expect("the answer promises an analysis that is in the queue");
        assert!(
            priority > gitdebt::repo_analysis::WARM_PRIORITY,
            "{file} waits behind the bulk work"
        );
    }

    // The analysis lands while the request waits.
    let quick = site.repo("small-quick");
    let uri = format!("/api/repos/{quick}/stats.json");
    let (response, ()) = tokio::join!(site.get(&uri), async {
        tokio::time::sleep(Duration::from_millis(600)).await;
        sqlx::query(
            "INSERT INTO repo_history (repo, total_commits, last_analyzed_at, last_analyzed_sha) \
             VALUES ($1, 3, NOW(), 'abc')",
        )
        .bind(&quick)
        .execute(&site.db.pool)
        .await
        .unwrap();
    });
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["ready"], true);

    // An analysis that failed for good has no time to wait for.
    let parked = site.repo("small-parked");
    site.get(&format!("/api/repos/{parked}/stars.json")).await;
    sqlx::query(
        "INSERT INTO repo_analysis_queue (repo, status, phase, priority, enqueued_at, last_error) \
         VALUES ($1, 'dead', 'retrying', 0, NOW(), 'terminal: too large')",
    )
    .bind(&parked)
    .execute(&site.db.pool)
    .await
    .unwrap();
    let response = site.get(&format!("/api/repos/{parked}/health.json")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert!(text(response).await.contains("no health data"));
    site.close().await;
}

/// Sixty requests over two api processes ask GitHub for the repository once
/// and for each page of its history once, and all get the whole history.
#[tokio::test]
async fn requests_sent_together_cause_one_read() {
    let site = open!("together");
    let repo = site.repo("large-crowd");
    let requests = (0..60).map(|index| {
        let uri = match index % 3 {
            0 => format!("/api/repos/{repo}/stars.json"),
            1 => format!("/api/repos/{repo}/stars.csv"),
            _ => format!("/api/repos/{repo}/rank.json"),
        };
        let state = &site.replicas[index % 2];
        async move { get(state, &uri, &format!("192.0.2.{index}")).await }
    });
    for response in futures::future::join_all(requests).await {
        assert_eq!(response.status(), StatusCode::OK);
        assert!(text(response).await.contains("650"));
    }
    assert_eq!(site.github.lookups(), 1);
    assert_eq!(site.github.pages(), 3);
    assert_eq!(site.queue_row(&repo).await, None, "the job is done");
    site.close().await;
}

#[tokio::test]
async fn a_repository_that_github_does_not_show_is_an_error() {
    let site = open!("missing");
    for (name, asked) in [("nothing", 1), ("legal", 2), ("terms", 3)] {
        let repo = site.repo(name);
        for file in [
            "stars.json",
            "stars.csv",
            "rank.json",
            "health.json",
            "stats.json",
            "earned-badges.json",
            "usage",
            "shield.json",
            "report.md",
        ] {
            let response = site.get(&format!("/api/repos/{repo}/{file}")).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{name} {file}");
        }
        for file in [
            "chart.svg",
            "badge.svg",
            "badge.svg?type=rank",
            "card.svg",
            "stats/heatmap.svg",
        ] {
            let svg = text(site.get(&format!("/api/repos/{repo}/{file}")).await).await;
            assert!(
                ["no public repository", "NOT FOUND", "not found"]
                    .iter()
                    .any(|words| svg.contains(words)),
                "{file}: {svg}"
            );
        }
        assert_eq!(site.github.lookups(), asked, "GitHub is asked once");
    }

    // A day later, the name can belong to a public repository.
    let repo = site.repo("nothing");
    site.github.publish(&repo);
    sqlx::query("UPDATE star_fetch_queue SET next_attempt_at = NOW() WHERE repo = $1")
        .bind(&repo)
        .execute(&site.db.pool)
        .await
        .unwrap();
    let response = site.get(&format!("/api/repos/{repo}/stars.json")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["total_stars"], 80);
    site.close().await;
}

/// GitHub fails: no surface states a figure, each says when to ask again, and
/// the job waits in the queue.
#[tokio::test]
async fn a_read_that_cannot_finish_says_when_to_ask_again() {
    let site = open!("down");
    for file in [
        "stars.json",
        "stars.csv",
        "rank.json",
        "usage",
        "health.json",
        "earned-badges.json",
        "analyze",
        "report.md",
    ] {
        let repo = site.repo(&format!("down-{}", file.replace('.', "-")));
        let response = site.get(&format!("/api/repos/{repo}/{file}")).await;
        assert_eq!(response.status(), StatusCode::ACCEPTED, "{file}");
        // The queue tries again 30 seconds after a first failure.
        assert!(
            (5..=60).contains(&retry_after(&response)),
            "{file}: {}",
            retry_after(&response)
        );
        let body = text(response).await;
        assert!(!body.contains("\"total_stars\":0"), "{file}: {body}");
        assert_eq!(
            site.queue_row(&repo).await,
            Some(("pending".to_string(), true)),
            "{file}"
        );
    }
    for file in ["chart.svg", "badge.svg", "card.svg", "shield.json"] {
        let repo = site.repo(&format!("down-{}", file.replace('.', "-")));
        let response = site.get(&format!("/api/repos/{repo}/{file}")).await;
        // GitHub's image proxy breaks an image with any other status.
        assert_eq!(response.status(), StatusCode::OK, "{file}");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert!(retry_after(&response) >= 5, "{file}");
        let body = text(response).await;
        assert!(
            ["Reading the", "READING", "check back soon", "reading"]
                .iter()
                .any(|words| body.contains(words)),
            "{file}: {body}"
        );
    }
    let repo = site.repo("down-chart-svg");
    let calls = site.github.lookups();
    site.get(&format!("/api/repos/{repo}/stars.json")).await;
    assert_eq!(site.github.lookups(), calls, "a parked job is left alone");
    site.close().await;
}

/// Without budget the api asks nothing: the workers get the job, and the
/// answer names the reset.
#[tokio::test]
async fn a_spent_budget_leaves_the_read_to_the_workers() {
    let site = open!("budget");
    let source = source_for_token("default", Some(&format!("token-of-{}", site.owner)));
    sqlx::query(
        "INSERT INTO api_quota (source, remaining, limit_total, reset_at, updated_at) \
         VALUES ($1, 10, 5000, $2, NOW()) \
         ON CONFLICT (source) DO UPDATE SET remaining = 10, reset_at = EXCLUDED.reset_at",
    )
    .bind(&source)
    .bind(Utc::now().timestamp() + 900)
    .execute(&site.db.pool)
    .await
    .unwrap();

    let repo = site.repo("small-queued");
    let response = site.get(&format!("/api/repos/{repo}/stars.json")).await;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert!((800..=900).contains(&retry_after(&response)));
    assert_eq!(site.github.lookups(), 0);
    assert_eq!(
        site.queue_row(&repo).await,
        Some(("pending".to_string(), false))
    );
    sqlx::query("DELETE FROM api_quota WHERE source = $1")
        .bind(&source)
        .execute(&site.db.pool)
        .await
        .unwrap();
    site.close().await;
}

/// One client can start sixty first reads in ten minutes. The next one waits
/// for a worker, and every other client still gets its answer at once.
#[tokio::test]
async fn one_client_cannot_spend_the_budget_of_all() {
    let site = open!("limit");
    let first = futures::future::join_all((0..8).map(|lane| {
        let site = &site;
        async move {
            for index in 0..8 {
                let repo = site.repo(&format!("typo-{lane}-{index}"));
                get(
                    &site.replicas[0],
                    &format!("/api/repos/{repo}/rank.json"),
                    "198.51.100.7",
                )
                .await;
            }
        }
    }));
    first.await;
    assert_eq!(site.github.lookups(), 60);

    let repo = site.repo("small-late");
    let uri = format!("/api/repos/{repo}/rank.json");
    let refused = get(&site.replicas[0], &uri, "198.51.100.7").await;
    assert_eq!(refused.status(), StatusCode::ACCEPTED);
    let other = get(&site.replicas[0], &uri, "198.51.100.8").await;
    assert_eq!(other.status(), StatusCode::OK);
    assert_eq!(body_json(other).await["stars"], 80);
    site.close().await;
}

#[tokio::test]
async fn zero_means_zero() {
    let site = open!("zero");
    let empty = site
        .get(&format!("/api/repos/{}/stars.json", site.repo("empty")))
        .await;
    assert_eq!(empty.status(), StatusCode::OK);
    let empty = body_json(empty).await;
    assert_eq!(empty["total_stars"], 0);
    assert_eq!(empty["complete"], true);

    // GitHub counts the star of a hidden account, and its history leaves it
    // out. The count stands and the read ends.
    let hidden = site
        .get(&format!("/api/repos/{}/stars.json", site.repo("hidden")))
        .await;
    assert_eq!(hidden.status(), StatusCode::OK);
    let hidden = body_json(hidden).await;
    assert_eq!(hidden["total_stars"], 1);
    assert_eq!(hidden["series"], json!([]));
    site.close().await;
}

#[tokio::test]
async fn the_build_reads_nothing() {
    let site = open!("readonly");
    let repo = site.repo("small-build");
    for uri in [
        format!("/api/repos/{repo}/analyze?enqueue=0"),
        format!("/api/repos/{repo}/stars.json?enqueue=0"),
        format!("/api/repos/{repo}/health.json?enqueue=0"),
        format!("/api/md/{repo}?enqueue=0"),
    ] {
        let response = site.get(&uri).await;
        assert_eq!(response.status(), StatusCode::ACCEPTED, "{uri}");
    }
    assert_eq!(site.github.lookups(), 0);
    assert_eq!(site.queue_row(&repo).await, None);
    site.close().await;
}
