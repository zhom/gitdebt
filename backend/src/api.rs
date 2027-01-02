use std::time::Duration;

use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Redirect},
    routing::get,
};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::OnceLock;

use axum::extract::ConnectInfo;
use axum_extra::extract::cookie::CookieJar;

use axum::error_handling::HandleErrorLayer;
use axum::middleware::Next;
use moka::future::Cache as MokaCache;
use tower::BoxError;
use tower::limit::GlobalConcurrencyLimitLayer;
use tower::load_shed::LoadShedLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use chrono::{DateTime, Datelike, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::aggregate;
use crate::analyzer::{AnalyzerCtx, analyze_repo, star_series};
use crate::auth::GithubAppConfig;
use crate::badge::{BadgeInput, BadgeStyle, Metric};
use crate::cards;
use crate::chart::{
    ChartConfig, ChartOpts, OverlayConfig, Point, TimeAxis, render_multi_svg, render_overlay_svg,
    render_svg,
};
use crate::export::{self, RangeSpec};
use crate::first_read::{self, Client, FirstRead, FirstReads};
use crate::og::{self, CompareEntry, RepoCard};
use crate::redis::{Decision, HttpLimiter, RedisHandle, WindowLimit};
use crate::repo_endpoints::{ANALYSIS_WAIT, FirstAnalysis, first_analysis, is_valid_slug};
use crate::streak::{CommitStreak, summarize_commit_streak};
use crate::theme::theme_for;
use crate::usage::{self, Resolved, UsageDownloads, UsageOverrides};

#[derive(Clone)]
pub struct ApiState {
    pub analyzer: AnalyzerCtx,
    /// Reads a repository while its first request waits.
    pub(crate) first_reads: std::sync::Arc<FirstReads>,
    /// Reports requests from crawlers and AI agents to Micaforge; `None`
    /// when no ingest key is configured.
    pub agent_log: Option<crate::agent_log::AgentLog>,
    /// Hot in-memory cache of rendered SVGs, keyed by `owner/repo|theme`.
    /// 24h TTL matches star-history's CDN strategy: bytes-deterministic
    /// SVGs collapse repeated embed traffic into one origin render per day.
    pub svg_cache: MokaCache<String, String>,
    /// Pre-serialized JSON bodies for the analyze endpoint, keyed by
    /// `owner/repo`. Short TTL (5 min) so newly-fetched stargazers show
    /// up promptly; long enough to absorb SSR storms on viral pages.
    /// The underlying analyze pass aggregates complete history to UTC days
    /// in Postgres, then downsamples the result. Caching still absorbs the
    /// aggregate query and serialization on repeat hits.
    pub analyze_cache: MokaCache<String, String>,
    /// Hot in-memory cache of rendered repo-history stat SVGs (bug
    /// magnets, top files, heatmap, contributors, todo trend, lines).
    /// Keyed by endpoint name + `owner/repo` + relevant query params
    /// (theme/year/since). 24h TTL matches the `Cache-Control: s-maxage`
    /// on the responses, so origin-cache misses fall through to a
    /// microsecond-scale memory hit instead of a Postgres query.
    pub stat_svg_cache: MokaCache<String, String>,
    /// Rasterized PNG/WebP variants of the SVG charts. Same 24h TTL
    /// since the source SVG is bytes-deterministic — when a chart's
    /// SVG changes (e.g. queue drained, new data), the cache key flips
    /// naturally because the analyze JSON is also re-derived. Keys:
    /// `{endpoint}:{owner}/{repo}|{theme}|{format}[|extra]`.
    /// Byte-weighed (entries range from ~10 KB badges to MB-scale GIFs),
    /// capped at [`RASTER_CACHE_MAX_BYTES`].
    pub raster_cache: MokaCache<String, std::sync::Arc<Vec<u8>>>,
    /// Self-contained avatar data URIs used by contributor media. SVGs loaded
    /// through an `<img>` and the server-side rasterizer cannot reliably load
    /// remote subresources, so the first trusted CDN read is cached here and
    /// baked into every SVG/PNG/WebP variant.
    pub(crate) avatar_data_cache: MokaCache<String, String>,
    pub(crate) avatar_http: reqwest::Client,
    /// The ordered, bot-filtered author roster behind the contributors grid,
    /// keyed by `owner/repo` + analysis revision. A README that links each
    /// avatar embeds one image per rank, so a single page view asks for the
    /// same ranking a dozen times within milliseconds; without this every slot
    /// would repeat the ranked query. Rows carry the *remote* avatar URL —
    /// only the rank a request actually renders is fetched and inlined.
    pub(crate) contributor_roster_cache:
        MokaCache<String, std::sync::Arc<Vec<crate::crew::Member>>>,
    /// Built user aggregates (`aggregate::build` results), keyed by
    /// lowercased login. 5-min TTL like the analyze bodies. This is the
    /// single expensive step behind BOTH `/api/users/:login/analyze` and
    /// the user chart endpoints — memoizing it here means the chart
    /// endpoints' many distinct render keys (theme × axis × `from`/`to`
    /// range) share ONE aggregate build (and one batch of enqueue probes)
    /// per login per TTL, instead of re-running the multi-repo GROUP BY
    /// for every unique query-param combination.
    pub user_agg_cache: MokaCache<String, std::sync::Arc<aggregate::UserAggregate>>,
    /// Serialized leaderboard JSON bodies, 5-min TTL. Deliberately
    /// SEPARATE from `analyze_cache`: the leaderboard key space is
    /// param-derived (metric × per × page ≈ 40k combinations), so sharing
    /// the 500-entry analyze cache would let a param-churning client evict
    /// every warm `/analyze` body (cache pollution).
    pub leaderboard_cache: MokaCache<String, String>,
    /// The site's own page list, for `/api/md/{path}`.
    pub(crate) site_pages: crate::site_pages::SitePages,
    /// GitHub App config (OAuth client_id/secret, webhook secret, session
    /// secret, token encryption key). `None` if env isn't set; auth +
    /// webhook routes return 503.
    pub gh_app: Option<GithubAppConfig>,
    /// Origin allowed to make credentialed (cookie-bearing) requests to
    /// `/api/me` and `/auth/*`. Defaults to local dev frontend.
    pub frontend_origin: String,
    /// This API's own public origin, baked into the asset and data-surface
    /// URLs of server-rendered bodies. It cannot be derived from the frontend
    /// origin (the API answers on its own hostname), and it must never come
    /// from the request's `Host` header, which the client controls and which
    /// would then be edge-cached — and pasted into third-party READMEs.
    /// `None` when `PUBLIC_API_BASE` is unset. Only the Markdown surfaces need
    /// it, so an unset value degrades those to 503 and leaves charts, badges,
    /// analyze and every JSON path serving normally. Refusing to boot over it
    /// was worse than the problem: it took a whole deployment offline for a
    /// variable that had never existed there, and the binary that died was the
    /// one every other surface depends on.
    pub api_origin: Option<String>,
    pub metrics_token: Option<String>,
    /// Bare-clone storage. Written by the worker's repo-analysis pool; the
    /// usage endpoint reuses it (read-only) to read package manifests out of
    /// existing clones (never clones itself; a missing clone or an absent
    /// volume means no manifest-backed package association is shown).
    pub storage: std::sync::Arc<crate::repo_history::RepoStorage>,
    /// Shared Redis for the distributed admission limiter and the cache
    /// invalidation bus. `None` (debug builds only) falls back to
    /// per-process limiting and local-only eviction.
    pub redis: Option<std::sync::Arc<RedisHandle>>,
}

/// RAM budgets for the byte-holding moka caches. These four caches hold
/// rendered bodies whose sizes vary by orders of magnitude (a badge SVG is
/// ~10 KB, a wave GIF can exceed 1 MB), so they are bounded by **weighed
/// bytes**, not entry counts — `max_capacity` is a byte budget and each
/// entry weighs its value's byte length. The small JSON/aggregate caches
/// (analyze, user-agg, leaderboard) stay entry-count-bounded.
const SVG_CACHE_MAX_BYTES: u64 = 32 * 1024 * 1024;
const STAT_SVG_CACHE_MAX_BYTES: u64 = 32 * 1024 * 1024;
const RASTER_CACHE_MAX_BYTES: u64 = 64 * 1024 * 1024;
const AVATAR_CACHE_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// moka weigher unit: clamp a body length into the non-zero `u32` weight
/// moka expects (a zero weight would make an entry free; an over-4GiB body
/// cannot happen but saturates instead of wrapping).
fn byte_weight(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX).max(1)
}

/// Byte-weighed string cache (SVG bodies, avatar data URIs).
fn weighted_string_cache(max_bytes: u64, ttl: Duration) -> MokaCache<String, String> {
    MokaCache::builder()
        .max_capacity(max_bytes)
        .weigher(|_key: &String, value: &String| byte_weight(value.len()))
        .time_to_live(ttl)
        .build()
}

/// Byte-weighed raster cache (PNG/WebP/GIF bodies).
fn weighted_bytes_cache(
    max_bytes: u64,
    ttl: Duration,
) -> MokaCache<String, std::sync::Arc<Vec<u8>>> {
    MokaCache::builder()
        .max_capacity(max_bytes)
        .weigher(|_key: &String, value: &std::sync::Arc<Vec<u8>>| byte_weight(value.len()))
        .time_to_live(ttl)
        .build()
}

impl ApiState {
    pub fn new(
        analyzer: AnalyzerCtx,
        gh_app: Option<GithubAppConfig>,
        storage: std::sync::Arc<crate::repo_history::RepoStorage>,
        redis: Option<std::sync::Arc<RedisHandle>>,
    ) -> anyhow::Result<Self> {
        let frontend_origin_raw = match std::env::var("PUBLIC_FRONTEND_ORIGIN") {
            Ok(value) if !value.trim().is_empty() => value,
            _ if cfg!(debug_assertions) => "http://localhost:14321".to_string(),
            _ => anyhow::bail!("PUBLIC_FRONTEND_ORIGIN must be set in release deployments"),
        };
        let frontend_origin = normalize_origin("PUBLIC_FRONTEND_ORIGIN", &frontend_origin_raw)?;
        // Guessing this one is worse than serving nothing: a wrong value is
        // silently correct-looking output that points a self-hosted deployment
        // at somebody else's API, edge-cached and then pasted permanently into
        // third-party READMEs. So it is never inferred — but it is also never
        // fatal, because only `/api/md/*` reads it.
        //
        // A malformed value degrades exactly like a missing one. Deployment
        // environments strip or keep quotes inconsistently and a bare hostname
        // reads as valid to a human, so `PUBLIC_API_BASE="api.example.com"` is
        // the likely typo — and `Url::parse` rejects both the quotes and the
        // missing scheme with "relative URL without a base". Bailing on that
        // put the whole API into a crash loop over one feature's config.
        let api_origin = match std::env::var("PUBLIC_API_BASE") {
            Ok(value) if !value.trim().is_empty() => {
                match normalize_origin("PUBLIC_API_BASE", value.trim().trim_matches('"')) {
                    Ok(origin) => Some(origin),
                    Err(error) => {
                        tracing::error!(
                            %error,
                            "PUBLIC_API_BASE is set but unusable; /api/md/* and report.md will \
                             answer 503 until it is a scheme-qualified origin such as \
                             https://api.example.com. Every other endpoint is unaffected."
                        );
                        None
                    }
                }
            }
            _ if cfg!(debug_assertions) => Some("http://localhost:8787".to_string()),
            _ => {
                tracing::error!(
                    "PUBLIC_API_BASE is not set; /api/md/* and report.md will answer 503 until \
                     it is. Every other endpoint is unaffected. Set it to this API's own public \
                     origin, e.g. https://api.example.com"
                );
                None
            }
        };
        let metrics_token = match std::env::var("METRICS_TOKEN")
            .ok()
            .filter(|token| !token.trim().is_empty())
        {
            Some(token) => Some(token),
            None if cfg!(debug_assertions) => {
                tracing::warn!("METRICS_TOKEN unset; /metrics is public in debug builds");
                None
            }
            None => anyhow::bail!("METRICS_TOKEN must be set in release deployments"),
        };
        Self::with_settings(
            analyzer,
            gh_app,
            storage,
            redis,
            frontend_origin,
            api_origin,
            metrics_token,
        )
    }

    /// `new` with the deployment settings supplied directly instead of read
    /// from the environment. Tests use this so they exercise the same state
    /// in debug and release builds, where `new` demands real deployment
    /// values.
    #[allow(clippy::too_many_arguments)]
    pub fn with_settings(
        analyzer: AnalyzerCtx,
        gh_app: Option<GithubAppConfig>,
        storage: std::sync::Arc<crate::repo_history::RepoStorage>,
        redis: Option<std::sync::Arc<RedisHandle>>,
        frontend_origin: String,
        api_origin: Option<String>,
        metrics_token: Option<String>,
    ) -> anyhow::Result<Self> {
        let day = Duration::from_secs(24 * 60 * 60);
        let svg_cache = weighted_string_cache(SVG_CACHE_MAX_BYTES, day);
        let analyze_cache = MokaCache::builder()
            .max_capacity(500)
            .time_to_live(Duration::from_secs(5 * 60))
            .build();
        let stat_svg_cache = weighted_string_cache(STAT_SVG_CACHE_MAX_BYTES, day);
        // Raster cache: the largest byte budget because PNGs/GIFs are
        // ~10–100× larger than their source SVGs. Raster bytes are
        // deterministic so re-rasterization on miss is always safe.
        let raster_cache = weighted_bytes_cache(RASTER_CACHE_MAX_BYTES, day);
        let avatar_data_cache = weighted_string_cache(AVATAR_CACHE_MAX_BYTES, day);
        let avatar_http = reqwest::Client::builder()
            .user_agent("gitdebt-avatar-media/1")
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()?;
        // Entry-bounded, not byte-bounded: a roster is at most
        // `CONTRIBUTOR_RANK_LIMIT` rows of login/name/URL, tens of kilobytes
        // at the extreme, so 500 repositories fit in single-digit megabytes.
        // The key carries the analysis revision, so a stale roster is
        // unreachable rather than merely old; the day TTL just reclaims it.
        let contributor_roster_cache = MokaCache::builder()
            .max_capacity(500)
            .time_to_live(day)
            .build();
        let user_agg_cache = MokaCache::builder()
            .max_capacity(500)
            .time_to_live(Duration::from_secs(5 * 60))
            .build();
        let leaderboard_cache = MokaCache::builder()
            .max_capacity(1_000)
            .time_to_live(Duration::from_secs(5 * 60))
            .build();
        Ok(Self {
            first_reads: FirstReads::new(analyzer.clone(), redis.clone()),
            analyzer,
            agent_log: crate::agent_log::AgentLog::from_env(),
            svg_cache,
            analyze_cache,
            stat_svg_cache,
            raster_cache,
            avatar_data_cache,
            avatar_http,
            contributor_roster_cache,
            user_agg_cache,
            leaderboard_cache,
            site_pages: crate::site_pages::SitePages::new(&frontend_origin)?,
            gh_app,
            frontend_origin,
            api_origin,
            metrics_token,
            storage,
            redis,
        })
    }
}

/// Validate one configured public origin. Every origin this process advertises
/// goes through here: a path, query, or credential in a configured origin is a
/// misconfiguration that would be concatenated into links and asset URLs.
fn normalize_origin(variable: &str, raw: &str) -> anyhow::Result<String> {
    let parsed = url::Url::parse(raw).map_err(|e| anyhow::anyhow!("{variable} is invalid: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        anyhow::bail!("{variable} must be an http(s) origin without a path");
    }
    Ok(parsed.origin().ascii_serialization())
}

/// Max body size for the webhook receiver (`POST /webhooks/github`). The
/// handler buffers the body into `Bytes` before it can verify the HMAC, so
/// the cap is the only thing standing between an attacker and an unbounded
/// allocation. GitHub's own payloads are comfortably under this.
const WEBHOOK_BODY_LIMIT: usize = 64 * 1024;

/// Max body size for the extension ping (`POST /api/ext/ping`). The body is
/// a tiny `{owner,repo,stars}` JSON object.
const EXT_BODY_LIMIT: usize = 16 * 1024;

/// Max body size for the MCP server (`POST /mcp`). A tool call is a name and a
/// few short arguments.
const MCP_BODY_LIMIT: usize = 32 * 1024;

pub fn router(state: ApiState) -> Router {
    // Public responses are credential-free and embeddable from any origin.
    // CloudflareIpKeyExtractor only honors forwarded IPs from trusted peers.
    let public_cors = CorsLayer::new()
        .allow_methods([Method::GET])
        .allow_origin(Any)
        .max_age(Duration::from_secs(60 * 60));

    // A surface that shows the stars of one repository reads it first when
    // nobody did. Register each new one under one of these two layers.
    let before_data =
        || axum::middleware::from_fn_with_state(state.clone(), first_read::before_data);
    let before_image =
        || axum::middleware::from_fn_with_state(state.clone(), first_read::before_image);

    // Cold analyze requests can enqueue GitHub work; isolate them from image
    // traffic so scrapers cannot consume the shared API budget.
    let analyze_limiter = HttpLimiter::shared(
        WindowLimit::per_second("analyze", 2, 20),
        state.redis.clone(),
    );
    let analyze = Router::new()
        .route("/api/repos/{owner}/{repo}/stars.csv", get(stars_csv))
        .route("/api/repos/{owner}/{repo}/stars.json", get(stars_json))
        .route(
            "/api/repos/{owner}/{repo}/earned-badges.json",
            get(earned_badges_json),
        )
        .route_layer(before_data())
        // These answer with a page of their own while a read runs, so they
        // ask for it themselves.
        .route("/api/repos/{owner}/{repo}/analyze", get(analyze))
        // The universal agent surface. It sits on the analyze budget because,
        // like `/analyze`, a cold request enqueues durable work.
        .route("/api/repos/{owner}/{repo}/report.md", get(repo_report_md))
        // Every Markdown representation of the site, at the path the page
        // itself lives at. A catch-all never matches an empty remainder, so the
        // home page needs the two bare spellings of its own — and `_redirects`
        // sends both `/.md` and `/index.md` to `/api/md/`.
        .route("/api/md", get(agent_md_home))
        .route("/api/md/", get(agent_md_home))
        .route("/api/md/{*path}", get(agent_md))
        .route("/api/users/{login}/analyze", get(user_analyze))
        .route(
            "/api/leaderboard.json",
            get(crate::leaderboard_api::leaderboard_json),
        )
        .route("/api/activity.json", get(platform_activity))
        .route("/api/sitemap/repos", get(sitemap_repos))
        .merge(crate::packages::router())
        .layer(axum::middleware::from_fn_with_state(
            analyze_limiter.clone(),
            admission,
        ));

    // SSE is deliberately outside the global 60-second request timeout.
    // The handler owns a five-minute lifetime, heartbeats, and a process-wide
    // connection cap; it shares the analyze admission budget because it
    // polls the same ingestion state.
    let progress = Router::new()
        .route(
            "/api/repos/{owner}/{repo}/progress",
            get(crate::progress::repo_progress),
        )
        .route(
            "/api/repos/{owner}/{repo}/progress.json",
            get(crate::progress::repo_progress_snapshot),
        )
        .route(
            "/api/users/{login}/progress",
            get(crate::progress::profile_progress),
        )
        .layer(axum::middleware::from_fn_with_state(
            analyze_limiter,
            admission,
        ))
        .layer(public_cors.clone());

    // Render parameters create an unbounded cache-key space, so even
    // edge-cached images need an origin-side per-IP ceiling.
    let images_limiter = HttpLimiter::shared(
        WindowLimit::per_second("images", 10, 60),
        state.redis.clone(),
    );
    let repo_data = Router::new()
        .route("/api/repos/{owner}/{repo}/usage", get(usage_json))
        .route(
            "/api/repos/{owner}/{repo}/rank.json",
            get(crate::leaderboard_api::rank_json),
        )
        .merge(crate::repo_endpoints::data_router())
        .route_layer(before_data());
    let repo_images = Router::new()
        .route("/api/repos/{owner}/{repo}/chart.svg", get(chart))
        .route("/api/repos/{owner}/{repo}/chart.png", get(chart_png))
        .route("/api/repos/{owner}/{repo}/chart.webp", get(chart_webp))
        .route("/api/repos/{owner}/{repo}/chart.gif", get(chart_gif))
        .route("/api/chart.svg", get(multi_chart))
        .route("/api/chart.png", get(multi_chart_png))
        .route("/api/chart.webp", get(multi_chart_webp))
        .route("/api/chart.gif", get(multi_chart_gif))
        .route("/api/repos/{owner}/{repo}/usage.svg", get(usage_svg))
        .route("/api/repos/{owner}/{repo}/usage.png", get(usage_png))
        .route("/api/repos/{owner}/{repo}/usage.webp", get(usage_webp))
        .route("/api/repos/{owner}/{repo}/badge.svg", get(badge_svg))
        .route("/api/repos/{owner}/{repo}/badge.png", get(badge_png))
        .route("/api/repos/{owner}/{repo}/badge.webp", get(badge_webp))
        .route("/api/repos/{owner}/{repo}/card.svg", get(repo_card_svg))
        .route("/api/repos/{owner}/{repo}/card.png", get(repo_card_png))
        .route("/api/repos/{owner}/{repo}/card.webp", get(repo_card_webp))
        .route("/api/repos/{owner}/{repo}/card.gif", get(repo_card_gif))
        .route("/api/repos/{owner}/{repo}/og.png", get(repo_og_png))
        .route("/api/repos/{owner}/{repo}/og.webp", get(repo_og_webp))
        .route("/api/og.png", get(site_og_png))
        .route("/api/og.webp", get(site_og_webp))
        .merge(crate::shield::router())
        .merge(crate::robot_endpoints::router())
        .route_layer(before_image());
    let images = Router::new()
        .merge(repo_data)
        .merge(repo_images)
        .route("/api/users/{login}/chart.svg", get(user_chart))
        .route("/api/users/{login}/chart.png", get(user_chart_png))
        .route("/api/users/{login}/chart.webp", get(user_chart_webp))
        .route("/api/users/{login}/chart.gif", get(user_chart_gif))
        // Profile signals sit with the media budget, not the analyze
        // budget: they read Postgres and enqueue nothing.
        .route("/api/users/{login}/stats.json", get(user_stats_json))
        .route(
            "/api/users/{login}/stats/{filename}",
            get(user_stat_dispatcher),
        )
        .route("/api/users/{login}/card.svg", get(user_card_svg))
        .route("/api/users/{login}/card.png", get(user_card_png))
        .route("/api/users/{login}/card.webp", get(user_card_webp))
        .route("/api/users/{login}/card.gif", get(user_card_gif))
        .route("/api/users/{login}/og.png", get(user_og_png))
        .route("/api/users/{login}/og.webp", get(user_og_webp))
        .merge(crate::repo_endpoints::public_router())
        .merge(crate::people::router())
        .merge(crate::readme_check::router())
        .layer(axum::middleware::from_fn_with_state(
            images_limiter,
            admission,
        ));

    // Extension origins vary by browser/install. The endpoint accepts no
    // credentials and has its own limiter because it can enqueue work.
    let ext_cors = CorsLayer::new()
        .allow_methods([Method::POST])
        .allow_origin(Any)
        .allow_headers(Any)
        .max_age(Duration::from_secs(60 * 60));
    let ext_limiter =
        HttpLimiter::shared(WindowLimit::per_second("ext", 1, 10), state.redis.clone());
    let ext = Router::new()
        .route("/api/ext/ping", axum::routing::post(ext_ping))
        .layer(axum::middleware::from_fn_with_state(ext_limiter, admission))
        .layer(ext_cors)
        .layer(RequestBodyLimitLayer::new(EXT_BODY_LIMIT));

    let public = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .merge(images)
        .merge(analyze)
        .layer(public_cors);

    // Cookie-bearing routes use one validated origin, never wildcard CORS.
    let frontend_origin: HeaderValue = state
        .frontend_origin
        .parse()
        .expect("PUBLIC_FRONTEND_ORIGIN must be a valid origin URL");
    let credentialed_cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_origin(frontend_origin)
        .allow_credentials(true);
    let credentialed = Router::new()
        .merge(crate::auth::router())
        .layer(credentialed_cors);

    // An agent calls several tools in a row, and one hosted client can call for
    // many people from one address, so tools have a budget of their own.
    let mcp_limiter =
        HttpLimiter::shared(WindowLimit::per_second("mcp", 5, 50), state.redis.clone());
    let mcp = crate::mcp::router()
        .layer(axum::middleware::from_fn_with_state(mcp_limiter, admission))
        .layer(
            CorsLayer::new()
                .allow_methods([Method::GET, Method::POST])
                .allow_origin(Any)
                .allow_headers(Any)
                .max_age(Duration::from_secs(60 * 60)),
        )
        .layer(RequestBodyLimitLayer::new(MCP_BODY_LIMIT));

    let webhook = crate::webhook::router().layer(RequestBodyLimitLayer::new(WEBHOOK_BODY_LIMIT));

    // Repo-history analysis is disk/CPU intensive despite queue deduplication.
    let mutating_limiter = HttpLimiter::shared(
        WindowLimit::per_second("mutating", 1, 5),
        state.redis.clone(),
    );
    let rate_limited = Router::new()
        .merge(crate::repo_endpoints::mutating_router())
        .route(
            "/api/users/{login}/warm",
            axum::routing::post(warm_user_profile),
        )
        .layer(axum::middleware::from_fn_with_state(
            mutating_limiter,
            admission,
        ))
        .layer(
            CorsLayer::new()
                .allow_methods([Method::POST])
                .allow_origin(
                    state
                        .frontend_origin
                        .parse::<HeaderValue>()
                        .expect("PUBLIC_FRONTEND_ORIGIN must be a valid origin URL"),
                )
                .allow_credentials(true),
        );

    let timed = Router::new()
        .merge(public)
        .merge(ext)
        .merge(credentialed)
        .merge(webhook)
        .merge(mcp)
        .merge(rate_limited)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            Duration::from_secs(60),
        ))
        // Text bodies only: the default predicate skips already-compressed
        // image types and event streams, so rasters are never re-encoded on
        // a CPU-constrained host. SVG charts, analyze JSON, and the CSV/JSON
        // exports compress several-fold, and the extension fetches the
        // analyze body on every repository page a user opens.
        .layer(CompressionLayer::new());

    let agent_log = axum::middleware::from_fn_with_state(state.clone(), crate::agent_log::record);
    Router::new()
        .merge(timed)
        .merge(progress)
        .merge(crate::endpoints::router())
        .fallback(crate::endpoints::no_endpoint)
        .layer(agent_log)
        .with_state(state)
        // Shed load instead of queueing it. A saturated raster path otherwise
        // accumulates accepted requests for the full 60-second timeout, each
        // holding its rendered body; the queue, not the CPU, is what turns a
        // burst into an out-of-memory restart.
        .layer(
            tower::ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async { server_busy() }))
                .layer(LoadShedLayer::new())
                .layer(GlobalConcurrencyLimitLayer::new(MAX_INFLIGHT_REQUESTS)),
        )
        .layer(TraceLayer::new_for_http())
}

/// Overload is rejected before a request reaches its route-specific CORS
/// layer. Keep this generic response readable by public cross-origin callers
/// so browsers expose the useful 503/retry signal instead of reporting a
/// misleading CORS failure. No request data, credentials, or internal error
/// details are reflected in the body.
fn server_busy() -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    (StatusCode::SERVICE_UNAVAILABLE, headers, "server busy").into_response()
}

/// Ceiling on requests being served at once, above which the tier sheds
/// rather than queues.
///
/// This limit buys latency and memory, never throughput: the expensive request
/// classes are CPU-bound (rasterization) or Postgres-bound, and the 12 vCPU
/// they run on are shared with the worker's git clones, with Postgres itself,
/// and with co-tenant services on the same host. Past the point where the
/// CPUs are busy, an extra accepted request is a response body held for the
/// full 60-second timeout — and that queue, not the CPU, is what turns a burst
/// into an out-of-memory restart.
///
/// 256 is 16× [`crate::db`]'s Postgres pool, deliberately generous relative to
/// what the box can execute so that cheap cache and CDN-revalidation hits never
/// shed, while a burst of genuinely Postgres-backed requests waits on the pool's
/// bounded acquire timeout rather than being turned away. It replaces a
/// CPU-derived 64-per-core value that allowed 768 in flight here — a queue
/// several times deeper than anything this host can drain inside the request
/// timeout, so it shed far too late to protect anyone. At the ceiling the
/// buffered bodies are tens of megabytes against 32 GB of RAM.
const MAX_INFLIGHT_REQUESTS: usize = 256;

/// Admission middleware shared by the rate-limited route classes.
/// Client identity comes from [`CloudflareIpKeyExtractor`] (forwarding
/// headers honored only from trusted proxies); the budget check runs
/// against the shared limiter backend (Redis, or in-process in debug
/// builds without `REDIS_URL`). Limiter unavailability admits the request.
///
/// The same identity then goes with the request as [`Client`], for the limit
/// on first reads.
async fn admission(
    State(limiter): State<std::sync::Arc<HttpLimiter>>,
    mut request: axum::extract::Request,
    next: Next,
) -> axum::response::Response {
    let key = CloudflareIpKeyExtractor
        .extract(&request)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    match limiter.check(&key).await {
        Decision::Allow => {
            request.extensions_mut().insert(Client(key));
            next.run(request).await
        }
        Decision::Deny { retry_after_secs } => too_many_requests(retry_after_secs),
    }
}

/// 429 with the same envelope tower_governor produced: `retry-after` and
/// `x-ratelimit-after` in seconds plus the plain-text wait hint.
fn too_many_requests(retry_after_secs: u64) -> axum::response::Response {
    let wait = HeaderValue::from_str(&retry_after_secs.to_string())
        .unwrap_or_else(|_| HeaderValue::from_static("1"));
    let mut headers = HeaderMap::new();
    headers.insert("x-ratelimit-after", wait.clone());
    headers.insert(header::RETRY_AFTER, wait);
    (
        StatusCode::TOO_MANY_REQUESTS,
        headers,
        format!("Too Many Requests! Wait for {retry_after_secs}s"),
    )
        .into_response()
}

/// Subscribe to the Redis invalidation channel and evict the published
/// keys from THIS replica's local moka caches. Reconnects forever; a lost
/// subscription only means stale entries age out by TTL, exactly the
/// pre-Redis behavior. No-op without Redis.
pub fn spawn_invalidation_listener(state: &ApiState) {
    let Some(redis) = state.redis.clone() else {
        return;
    };
    let user_agg_cache = state.user_agg_cache.clone();
    let analyze_cache = state.analyze_cache.clone();
    tokio::spawn(async move {
        use futures::StreamExt;
        loop {
            let mut pubsub = match redis.pubsub().await {
                Ok(pubsub) => pubsub,
                Err(error) => {
                    tracing::debug!(%error, "invalidation subscriber: connect failed");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
            };
            if let Err(error) = pubsub.subscribe(crate::redis::INVALIDATION_CHANNEL).await {
                tracing::warn!(%error, "invalidation subscriber: subscribe failed");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            tracing::info!("cache invalidation subscriber connected");
            let mut messages = pubsub.on_message();
            while let Some(message) = messages.next().await {
                let Ok(payload) = message.get_payload::<String>() else {
                    continue;
                };
                let Ok(invalidation) = serde_json::from_str::<crate::redis::Invalidation>(&payload)
                else {
                    continue;
                };
                for key in &invalidation.user_agg {
                    user_agg_cache.invalidate(key).await;
                }
                for key in &invalidation.analyze {
                    analyze_cache.invalidate(key).await;
                }
            }
            // Stream ended: the pub/sub connection dropped. Reconnect.
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn health() -> &'static str {
    "ok"
}

#[derive(Debug, Serialize)]
struct PipelineSignals {
    worker_online: bool,
    worker_last_seen: Option<DateTime<Utc>>,
    histories_complete: i64,
    histories_pending: i64,
    star_jobs_active: i64,
    star_jobs_retrying: i64,
    star_jobs_dead: i64,
    star_jobs_tombstoned: i64,
    analysis_jobs_active: i64,
    analysis_jobs_retrying: i64,
    analysis_jobs_dead: i64,
    analysis_jobs_tombstoned: i64,
    oldest_star_job_seconds: i64,
    oldest_analysis_job_seconds: i64,
}

impl PipelineSignals {
    fn degraded(&self) -> bool {
        (!self.worker_online && (self.star_jobs_active > 0 || self.analysis_jobs_active > 0))
            || self.star_jobs_dead > 0
            || self.analysis_jobs_dead > 0
    }
}

async fn load_pipeline_signals(db: &crate::db::Db) -> Result<PipelineSignals, sqlx::Error> {
    let row = sqlx::query(
        "SELECT \
            EXISTS(SELECT 1 FROM service_heartbeats \
                WHERE service = 'worker' AND seen_at >= NOW() - INTERVAL '45 seconds') \
                AS worker_online, \
            (SELECT MAX(seen_at) FROM service_heartbeats WHERE service = 'worker') \
                AS worker_last_seen, \
            (SELECT COUNT(*)::BIGINT FROM repos WHERE history_complete = TRUE \
                AND missing = FALSE AND metadata_fetched_at IS NOT NULL) \
                AS histories_complete, \
            (SELECT COUNT(*)::BIGINT FROM repos WHERE history_complete = FALSE \
                AND missing = FALSE AND metadata_fetched_at IS NOT NULL) \
                AS histories_pending, \
            (SELECT COUNT(*)::BIGINT FROM star_fetch_queue \
                WHERE status IN ('pending', 'in_progress')) AS star_jobs_active, \
            (SELECT COUNT(*)::BIGINT FROM star_fetch_queue \
                WHERE status IN ('pending', 'in_progress') AND attempts > 0) \
                AS star_jobs_retrying, \
            (SELECT COUNT(*)::BIGINT FROM star_fetch_queue queue \
                WHERE status = 'dead' AND NOT EXISTS ( \
                    SELECT 1 FROM repos \
                    WHERE repos.repo = queue.repo AND repos.missing = TRUE)) \
                AS star_jobs_dead, \
            (SELECT COUNT(*)::BIGINT FROM star_fetch_queue queue \
                WHERE status = 'dead' AND EXISTS ( \
                    SELECT 1 FROM repos \
                    WHERE repos.repo = queue.repo AND repos.missing = TRUE)) \
                AS star_jobs_tombstoned, \
            (SELECT COUNT(*)::BIGINT FROM repo_analysis_queue \
                WHERE status IN ('pending', 'in_progress')) AS analysis_jobs_active, \
            (SELECT COUNT(*)::BIGINT FROM repo_analysis_queue \
                WHERE status IN ('pending', 'in_progress') AND attempts > 0) \
                AS analysis_jobs_retrying, \
            (SELECT COUNT(*)::BIGINT FROM repo_analysis_queue queue \
                WHERE status = 'dead' AND NOT EXISTS ( \
                    SELECT 1 FROM repos \
                    WHERE repos.repo = queue.repo AND repos.missing = TRUE)) \
                AS analysis_jobs_dead, \
            (SELECT COUNT(*)::BIGINT FROM repo_analysis_queue queue \
                WHERE status = 'dead' AND EXISTS ( \
                    SELECT 1 FROM repos \
                    WHERE repos.repo = queue.repo AND repos.missing = TRUE)) \
                AS analysis_jobs_tombstoned, \
            COALESCE((SELECT EXTRACT(EPOCH FROM (NOW() - MIN(enqueued_at)))::BIGINT \
                FROM star_fetch_queue WHERE status IN ('pending', 'in_progress')), 0) \
                AS oldest_star_job_seconds, \
            COALESCE((SELECT EXTRACT(EPOCH FROM (NOW() - MIN(enqueued_at)))::BIGINT \
                FROM repo_analysis_queue WHERE status IN ('pending', 'in_progress')), 0) \
                AS oldest_analysis_job_seconds",
    )
    .fetch_one(&db.pool)
    .await?;
    Ok(PipelineSignals {
        worker_online: row.try_get("worker_online")?,
        worker_last_seen: row.try_get("worker_last_seen")?,
        histories_complete: row.try_get("histories_complete")?,
        histories_pending: row.try_get("histories_pending")?,
        star_jobs_active: row.try_get("star_jobs_active")?,
        star_jobs_retrying: row.try_get("star_jobs_retrying")?,
        star_jobs_dead: row.try_get("star_jobs_dead")?,
        star_jobs_tombstoned: row.try_get("star_jobs_tombstoned")?,
        analysis_jobs_active: row.try_get("analysis_jobs_active")?,
        analysis_jobs_retrying: row.try_get("analysis_jobs_retrying")?,
        analysis_jobs_dead: row.try_get("analysis_jobs_dead")?,
        analysis_jobs_tombstoned: row.try_get("analysis_jobs_tombstoned")?,
        oldest_star_job_seconds: row.try_get::<i64, _>("oldest_star_job_seconds")?.max(0),
        oldest_analysis_job_seconds: row.try_get::<i64, _>("oldest_analysis_job_seconds")?.max(0),
    })
}

/// Readiness probe. Unlike `/health` (liveness — "the process is up"),
/// `/ready` verifies the dependency the server can't function without: the
/// Postgres pool. It also reports pipeline degradation without taking the
/// read API offline: queued/retrying states must remain visible while a
/// provider recovers. 503 is reserved for a database/schema failure.
/// Readiness for orchestrator probes: can this process reach Postgres.
///
/// Deliberately a single primary-key-free `SELECT 1` rather than the pipeline
/// aggregate it used to run. Probes fire on a fixed cadence from every
/// replica and from any external monitor, so a probe that costs several
/// aggregate scans gets slower exactly when the database is loaded, and takes
/// the deployment down at the moment it is least able to absorb it. The
/// pipeline detail lives on the token-gated `/metrics`.
async fn ready(State(state): State<ApiState>) -> impl IntoResponse {
    let db = state.analyzer.cache.db();
    let no_store = {
        let mut h = HeaderMap::new();
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        h
    };
    match sqlx::query("SELECT 1").execute(&db.pool).await {
        Ok(_) => (
            StatusCode::OK,
            no_store,
            Json(serde_json::json!({ "ready": true })),
        ),
        Err(e) => {
            tracing::error!(error = %e, "readiness check failed: database unavailable");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                no_store,
                Json(serde_json::json!({ "ready": false, "error": "database unavailable" })),
            )
        }
    }
}

/// Operational metrics (JSON). The key signal is GitHub rate-budget
/// exhaustion plus queue depth. Cheap: a handful of aggregate queries. When
/// Requires `Authorization: Bearer <METRICS_TOKEN>` in release deployments.
async fn metrics(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    // Optional bearer-token gate.
    if let Some(expected) = state.metrics_token.as_deref() {
        let provided = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "));
        if !provided.is_some_and(|token| constant_time_eq(token.as_bytes(), expected.as_bytes())) {
            return Err(ApiError::unauthorized("metrics unauthorized"));
        }
    }

    let db = state.analyzer.cache.db();

    // Per-source GitHub rate budget (read straight from the persisted
    // `api_quota` table — same numbers the tracker maintains).
    let quota_rows = sqlx::query(
        "SELECT source, remaining, limit_total, reset_at FROM api_quota ORDER BY source",
    )
    .fetch_all(&db.pool)
    .await?;
    let github_budget: Vec<serde_json::Value> = quota_rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "source": r.try_get::<String, _>("source").unwrap_or_default(),
                "remaining": r.try_get::<i64, _>("remaining").unwrap_or(0),
                "limit_total": r.try_get::<i64, _>("limit_total").unwrap_or(0),
                "reset_at": r.try_get::<i64, _>("reset_at").unwrap_or(0),
            })
        })
        .collect();

    // Star-fetch queue depth by status.
    let star_queue = queue_depth_by_status(db, "star_fetch_queue").await?;
    // Repo-analysis queue depth by status.
    let analysis_queue = queue_depth_by_status(db, "repo_analysis_queue").await?;
    let pipeline = load_pipeline_signals(db).await?;

    // Raster saturation: how many of the CPU-bound raster permits are free.
    // `available == 0` for a sustained stretch means chart PNG/WebP encodes
    // are queueing on the semaphore (the CPU is the bottleneck).
    let raster_available = RASTER_PERMITS.available_permits();
    let (progress_total, progress_available) = crate::progress::connection_metrics();

    // In-memory cache occupancy (approximate; moka counts lazily). Entry
    // counts churning on a param-derived cache mean a cache-busting client
    // is evicting warm entries. The byte-holding caches are additionally
    // byte-weighed (`cache_bytes` vs their `*_MAX_BYTES` budgets) — RAM
    // use is bounded even when entries are MB-scale GIFs.
    let cache_entries = serde_json::json!({
        "svg": state.svg_cache.entry_count(),
        "analyze": state.analyze_cache.entry_count(),
        "stat_svg": state.stat_svg_cache.entry_count(),
        "raster": state.raster_cache.entry_count(),
        "avatar": state.avatar_data_cache.entry_count(),
        "user_agg": state.user_agg_cache.entry_count(),
        "leaderboard": state.leaderboard_cache.entry_count(),
    });
    let cache_bytes = serde_json::json!({
        "svg": state.svg_cache.weighted_size(),
        "svg_max": SVG_CACHE_MAX_BYTES,
        "stat_svg": state.stat_svg_cache.weighted_size(),
        "stat_svg_max": STAT_SVG_CACHE_MAX_BYTES,
        "raster": state.raster_cache.weighted_size(),
        "raster_max": RASTER_CACHE_MAX_BYTES,
        "avatar": state.avatar_data_cache.weighted_size(),
        "avatar_max": AVATAR_CACHE_MAX_BYTES,
    });

    let db_pool = serde_json::json!({
        "max": db.pool.options().get_max_connections(),
        "size": db.pool.size(),
        "idle": db.pool.num_idle(),
    });

    let body = serde_json::json!({
        "github_budget": github_budget,
        "star_fetch_queue": star_queue,
        "repo_analysis_queue": analysis_queue,
        "degraded": pipeline.degraded(),
        "pipeline": pipeline,
        // Pool saturation is the failure mode a co-tenant database reaches
        // first, and it is invisible from the outside: every surface just
        // starts returning 500 when `acquire` times out.
        "db_pool": db_pool,
        "raster": {
            "permits_total": RASTER_CONCURRENCY,
            "permits_available": raster_available,
        },
        // Fail-open admissions signal a Redis outage: requests were allowed
        // without a shared budget check. Sustained growth here means the
        // distributed limiter is running blind.
        "rate_limiter": {
            "backend": if state.redis.is_some() { "redis" } else { "memory" },
            "fail_open_total": crate::redis::limiter_fail_open_total(),
        },
        "progress_streams": {
            "connections_limit": progress_total,
            "connections_active": progress_total.saturating_sub(progress_available),
        },
        "cache_entries": cache_entries,
        "cache_bytes": cache_bytes,
    });
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((h, Json(body)))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
        == 0
}

/// Count rows in a queue table grouped by status, returned as
/// `{ pending, in_progress, dead }` (zero-filled). The table name is a
/// fixed literal at every call site — never user input — so the interpolation
/// is safe.
async fn queue_depth_by_status(
    db: &crate::db::Db,
    table: &str,
) -> Result<serde_json::Value, ApiError> {
    let rows = match table {
        "star_fetch_queue" => {
            sqlx::query("SELECT status, COUNT(*) AS n FROM star_fetch_queue GROUP BY status")
                .fetch_all(&db.pool)
                .await?
        }
        "repo_analysis_queue" => {
            sqlx::query("SELECT status, COUNT(*) AS n FROM repo_analysis_queue GROUP BY status")
                .fetch_all(&db.pool)
                .await?
        }
        _ => return Err(ApiError::from(anyhow::anyhow!("unknown queue table"))),
    };
    let mut pending = 0i64;
    let mut in_progress = 0i64;
    let mut dead = 0i64;
    let mut other = 0i64;
    for r in rows {
        let status: String = r.try_get("status").unwrap_or_default();
        let n: i64 = r.try_get("n").unwrap_or(0);
        match status.as_str() {
            "pending" => pending = n,
            "in_progress" => in_progress = n,
            "dead" => dead = n,
            _ => other += n,
        }
    }
    Ok(serde_json::json!({
        "pending": pending,
        "in_progress": in_progress,
        "dead": dead,
        "other": other,
    }))
}

/// `GET /api/repos/{owner}/{repo}/analyze`: the site's own read of one
/// repository. 200 with the whole history, or 202 with what is known while the
/// read is queued. A repository that GitHub does not show says `not_found`.
async fn analyze(
    State(state): State<ApiState>,
    Extension(client): Extension<Client>,
    Path((owner, repo)): Path<(String, String)>,
    Query(query): Query<AnalyzeQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    // Lowercase the memo key so `Owner/Repo` and `owner/repo` share ONE
    // cached body — the analyzer normalizes the same way for the cache /
    // queue underneath, so a split key here would just double the work.
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let key = format!("{owner}/{repo}");
    let enqueue = query.enqueue != Some(0);
    let flight_key = if enqueue {
        key.clone()
    } else {
        format!("readonly:{key}")
    };
    let (json, retry_after) = single_flight_analyze(&state.analyze_cache, flight_key, async {
        let read = first_read_of(&state, &key, &client, enqueue).await?;
        let result = if enqueue {
            analyze_repo(&owner, &repo, &state.analyzer).await?
        } else {
            crate::analyzer::analyze_repo_readonly(&owner, &repo, &state.analyzer).await?
        };
        let json = serde_json::to_string(&result)?;
        Ok((json, read.retry_after().filter(|_| result.pending)))
    })
    .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        analyze_cache_control(retry_after.is_some()),
    );
    let status = match retry_after {
        Some(seconds) => {
            headers.insert(header::RETRY_AFTER, HeaderValue::from(seconds));
            StatusCode::ACCEPTED
        }
        None => StatusCode::OK,
    };
    Ok((status, headers, json))
}

/// Read `repo` from GitHub when nobody did, or only look when the caller said
/// `enqueue=0`.
async fn first_read_of(
    state: &ApiState,
    repo: &str,
    client: &Client,
    may_read: bool,
) -> Result<FirstRead, ApiError> {
    Ok(if may_read {
        state
            .first_reads
            .ensure(repo, client, first_read::DATA_WAIT)
            .await?
    } else {
        state.first_reads.peek(repo).await?
    })
}

#[derive(Debug, Default, Deserialize)]
struct AnalyzeQuery {
    enqueue: Option<u8>,
}

fn analyze_cache_control(live: bool) -> HeaderValue {
    if live {
        HeaderValue::from_static("no-store")
    } else {
        HeaderValue::from_static("public, s-maxage=300, max-age=60")
    }
}

// Agent Markdown

/// One rendered Markdown page and the policy it must be served with, resolved
/// and memoized as a unit: the status and the cache lifetime are views of the
/// same state as the body, and pairing a cached body with a freshly guessed
/// status would eventually tell an agent that a queued repository is ready.
///
/// `canonical_path` is a site path, never an origin: the `Link` header is
/// assembled from it and the configured `frontend_origin` at response time, so
/// a memoized page cannot carry a stale or request-derived host.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MarkdownPage {
    status: u16,
    canonical_path: String,
    body: String,
    freshness: MdFreshness,
    /// Set while a part of the page is still measured: the seconds after which
    /// to ask for it again. The whole page is a 202 only when it has no star
    /// figures. Repository health can follow in a page that has them.
    retry_after: Option<u64>,
}

/// How long a shared cache may hold one Markdown answer.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum MdFreshness {
    /// The body is a view of Postgres, so it follows the analyze matrix:
    /// 200 five minutes, 202 and a page that still waits for a part five
    /// seconds, 404 a day, 400 never.
    Live,
    /// The body is built entirely from compiled-in text and the configured
    /// origins, so it can only change when a new binary is deployed. A day of
    /// shared-cache life is the longest lifetime this API hands out anywhere
    /// (it matches the tombstone), and the short `max-age` keeps a redeploy
    /// visible to a browser within the hour without a purge.
    Compiled,
    /// The body says that the site has no such page, which holds until the
    /// next deployment of the site.
    NoPage,
}

impl MdFreshness {
    fn cache_control(self, status: StatusCode) -> HeaderValue {
        match self {
            Self::Live => report_cache_control(status),
            Self::Compiled => HeaderValue::from_static("public, s-maxage=86400, max-age=3600"),
            Self::NoPage => HeaderValue::from_static("public, s-maxage=600"),
        }
    }
}

impl MarkdownPage {
    fn live(status: StatusCode, canonical_path: &str, body: String) -> Self {
        Self {
            status: status.as_u16(),
            canonical_path: canonical_path.to_string(),
            body,
            freshness: MdFreshness::Live,
            retry_after: None,
        }
    }

    /// The same page while a part of it is still measured.
    fn until(mut self, retry_after: Option<u64>) -> Self {
        self.retry_after = retry_after;
        self
    }

    fn compiled(canonical_path: &str, body: String) -> Self {
        Self {
            status: StatusCode::OK.as_u16(),
            canonical_path: canonical_path.to_string(),
            body,
            freshness: MdFreshness::Compiled,
            retry_after: None,
        }
    }

    fn respond(self, site_origin: &str) -> axum::response::Response {
        let status = self.status();
        let cache_control = match self.retry_after {
            Some(_) => report_cache_control(StatusCode::ACCEPTED),
            None => self.freshness.cache_control(status),
        };
        markdown_response(
            status,
            cache_control,
            self.retry_after.filter(|_| status == StatusCode::ACCEPTED),
            &format!("{site_origin}{}", self.canonical_path),
            self.body,
        )
    }

    fn status(&self) -> StatusCode {
        StatusCode::from_u16(self.status).unwrap_or(StatusCode::OK)
    }
}

/// `Retry-After` of a page that waits for work nothing here can estimate.
const PAGE_RETRY_SECS: u64 = 30;

/// `GET /api/repos/{owner}/{repo}/report.md` — the Markdown report, for ANY
/// public repository.
///
/// The repository-scoped alias of `/api/md/{owner}/{repo}`, kept because it is
/// the URL an agent can guess from the other per-repository data surfaces. The
/// site itself emits no Markdown at all, so both spellings answer here — from
/// the same function, so they cannot become two documents. The first request
/// reads the star history (`first_read.rs`) and queues the health analysis.
/// `?enqueue=0` does neither, exactly as on `/analyze`.
///
/// A complete star history alone is a 200. Gating that on repository health
/// too left every repository whose clone can never be analyzed answering 202
/// forever, with a body that prints no star figures by construction — the one
/// surface built for uncatalogued repositories withholding data it holds.
async fn repo_report_md(
    State(state): State<ApiState>,
    Extension(client): Extension<Client>,
    Path((owner, repo)): Path<(String, String)>,
    Query(query): Query<AnalyzeQuery>,
) -> Result<axum::response::Response, ApiError> {
    let page = repo_markdown_page(&state, &client, &owner, &repo, query.enqueue != Some(0)).await?;
    Ok(page.respond(&state.frontend_origin))
}

/// The repository report, resolved and memoized. Both `report.md` and
/// `/api/md/{owner}/{repo}` render through this one function, so the two URLs
/// cannot drift into two documents for the same repository.
async fn repo_markdown_page(
    state: &ApiState,
    client: &Client,
    owner: &str,
    repo: &str,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Ok(md_rejected(state, markdown_api_origin(state)?));
    }
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let slug = crate::analyzer::repo_key(&owner, &repo);
    // Coalesced on the same moka cache as `/analyze`, in its own key
    // namespace. One viral README can point a burst of agents at a single cold
    // slug; without the single flight each of them repeats the analyze read,
    // the health summary and an enqueue.
    let flight_key = if enqueue {
        format!("report.md:{slug}")
    } else {
        format!("report.md:readonly:{slug}")
    };
    memoized_page(state, flight_key, async {
        build_report(state, client, &owner, &repo, &slug, enqueue).await
    })
    .await
}

/// Only a settled page is memoized. One that still waits for a part goes
/// through the live arm, so concurrent pollers coalesce onto one origin read
/// while its figures stay current.
async fn memoized_page(
    state: &ApiState,
    key: String,
    build: impl std::future::Future<Output = Result<MarkdownPage, ApiError>>,
) -> Result<MarkdownPage, ApiError> {
    let (payload, _) = single_flight_analyze(&state.analyze_cache, key, async {
        let page = build.await?;
        Ok((serde_json::to_string(&page)?, page.retry_after))
    })
    .await?;
    Ok(serde_json::from_str(&payload)?)
}

async fn build_report(
    state: &ApiState,
    client: &Client,
    owner: &str,
    repo: &str,
    slug: &str,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let report = resolve_report(state, client, owner, repo, slug, enqueue, ANALYSIS_WAIT).await?;
    Ok(MarkdownPage::live(
        report.status,
        &format!("/{slug}"),
        crate::agent_report::render(&report.view),
    )
    .until(report.retry_after))
}

/// How long the MCP tool waits for a first analysis. With the first star read
/// this stays under the 60 seconds after which a client gives up.
pub(crate) const TOOL_ANALYSIS_WAIT: std::time::Duration =
    std::time::Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 20 });

/// The windows of recent growth that the MCP tools give, in days.
const TOOL_WINDOWS: [i64; 4] = [7, 30, 90, 365];

/// The report as the MCP tool gives it: its status, its text, and the seconds
/// after which to ask again. The text is empty unless the star history is
/// there.
pub(crate) async fn tool_report(
    state: &ApiState,
    client: &Client,
    owner: &str,
    repo: &str,
) -> Result<(StatusCode, String, Option<u64>), ApiError> {
    let slug = crate::analyzer::repo_key(owner, repo);
    let page = memoized_page(state, format!("report.tool:{slug}"), async {
        let report =
            resolve_report(state, client, owner, repo, &slug, true, TOOL_ANALYSIS_WAIT).await?;
        let cache = &state.analyzer.cache;
        let summary = cache.get_repo_summary(&slug).await?;
        let read_on = summary
            .as_ref()
            .and_then(|summary| summary.stargazers_fetched_at)
            .map(|at| at.date_naive());
        let deltas = if report.status == StatusCode::OK {
            export::load_day_deltas(cache.db(), &slug).await?
        } else {
            Vec::new()
        };
        let facts = crate::agent_report::ToolFacts {
            description: summary
                .as_ref()
                .and_then(|summary| summary.description.clone()),
            archived: summary.as_ref().is_some_and(|summary| summary.archived),
            moved_to: summary.and_then(|summary| summary.moved_to),
            read_on,
            recent: read_on
                .map(|day| TOOL_WINDOWS.map(|days| (days, export::gained(&deltas, day, days))))
                .map(Vec::from)
                .unwrap_or_default(),
            milestones: export::milestones(&deltas),
        };
        let text = crate::agent_report::render_for_tool(&report.view, &facts).unwrap_or_default();
        Ok(MarkdownPage::live(report.status, &format!("/{slug}"), text).until(report.retry_after))
    })
    .await?;
    Ok((page.status(), page.body, page.retry_after))
}

struct ResolvedReport {
    view: crate::agent_report::ReportView,
    status: StatusCode,
    retry_after: Option<u64>,
}

/// Resolve one report from Postgres, after the first read and with the health
/// analysis it needs in the queue. `wait` is for a first analysis.
async fn resolve_report(
    state: &ApiState,
    client: &Client,
    owner: &str,
    repo: &str,
    slug: &str,
    enqueue: bool,
    wait: std::time::Duration,
) -> Result<ResolvedReport, ApiError> {
    let read = first_read_of(state, slug, client, enqueue).await?;
    let result = if enqueue {
        analyze_repo(owner, repo, &state.analyzer).await?
    } else {
        crate::analyzer::analyze_repo_readonly(owner, repo, &state.analyzer).await?
    };
    let mut view = crate::agent_report::ReportView {
        slug: slug.to_string(),
        site_origin: state.frontend_origin.clone(),
        api_origin: markdown_api_origin(state)?.to_string(),
        state: crate::agent_report::ReportState::NotPublic {
            similar: Vec::new(),
        },
    };
    let db = state.analyzer.cache.db();
    if result.not_found || read == FirstRead::NotPublic {
        view.state = crate::agent_report::ReportState::NotPublic {
            similar: similar_repos(db, owner, repo).await?,
        };
        return Ok(ResolvedReport {
            view,
            status: StatusCode::NOT_FOUND,
            retry_after: None,
        });
    }

    let mut analysis = analysis_state(db, slug).await?;

    // A repository nobody has opened on the site is only ever going to get its
    // analysis from a request like this one. The first one waits a moment for
    // it, because most of them are done in seconds. Every other request offers
    // the durable job and goes on: `enqueue_prioritized` owns the freshness
    // decision through `ANALYSIS_IS_CURRENT_SQL`, so asking every time cannot
    // spam the queue, and a once-analyzed repository does not keep the same
    // stale health forever.
    let mut analysis_working = false;
    let mut health_retry = None;
    if enqueue && !analysis.terminal {
        if result.history_complete && !analysis.complete {
            match first_analysis(state, slug, wait).await? {
                FirstAnalysis::Done => analysis.complete = true,
                FirstAnalysis::Later { retry_after } => health_retry = Some(retry_after),
                FirstAnalysis::Unavailable => analysis.terminal = true,
            }
        } else {
            let priority = crate::repo_analysis::VISITOR_PRIORITY_FLOOR;
            match crate::repo_analysis::enqueue_prioritized(db, slug, priority, None).await {
                Ok(outcome) => {
                    analysis_working = outcome != crate::repo_analysis::EnqueueOutcome::Fresh;
                }
                Err(error) => {
                    tracing::warn!(repo = %slug, %error, "agent report analysis enqueue failed");
                }
            }
        }
    }

    // The health summary is six queries. Run them only when a completed
    // analysis backs the slug, i.e. only where the figures get printed.
    let health = if analysis.complete {
        crate::repo_endpoints::load_repo_health(&db.pool, slug)
            .await?
            .map(|body| serde_json::from_value(body).map(Box::new))
            .transpose()?
    } else {
        None
    };
    let health = match health {
        Some(health) => crate::agent_report::ReportHealthSection::Measured(health),
        None if analysis.terminal => crate::agent_report::ReportHealthSection::Unavailable,
        None => crate::agent_report::ReportHealthSection::Running,
    };
    // Star history is the product: it is reported the moment Postgres holds a
    // complete series, whether or not the repository-health differentiator on
    // top of it has landed (or can ever land).
    if result.history_complete {
        view.state =
            crate::agent_report::ReportState::Ready(Box::new(crate::agent_report::ReadyReport {
                stars: crate::agent_report::ReportStars {
                    total_stars: result.total_stars.unwrap_or(0),
                    kind: result.history_kind,
                    approximate: result.history_approximate,
                    event_count: result.history_event_count,
                    created_on: result.created_at.map(|at| at.date_naive()),
                    coverage_start: result.history_coverage_start.map(|at| at.date_naive()),
                    coverage_end: result.history_coverage_end.map(|at| at.date_naive()),
                    insights: result.star_history_insights,
                },
                health,
            }));
        return Ok(ResolvedReport {
            view,
            status: StatusCode::OK,
            retry_after: health_retry,
        });
    }

    let stars = star_queue_state(db, slug).await;
    view.state = crate::agent_report::ReportState::Running(crate::agent_report::RunningReport {
        history_status: result.history_status,
        backfilling: result.backfilling,
        health,
        queue: if !enqueue {
            crate::agent_report::QueueState::NotRequested
        } else if stars.working || analysis_working {
            crate::agent_report::QueueState::Working
        } else {
            crate::agent_report::QueueState::Refused
        },
        queue_position: stars.position,
        queue_depth: result.queued,
    });
    Ok(ResolvedReport {
        view,
        status: StatusCode::ACCEPTED,
        retry_after: Some(read.retry_after().unwrap_or(PAGE_RETRY_SECS)),
    })
}

/// Known repositories that a wrong slug probably meant: the same name under
/// another owner first, then the owner's other repositories, by stars.
async fn similar_repos(
    db: &crate::db::Db,
    owner: &str,
    repo: &str,
) -> Result<Vec<String>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT repo FROM leaderboard_entries \
         WHERE split_part(repo, '/', 2) = $2 OR split_part(repo, '/', 1) = $1 \
         ORDER BY (split_part(repo, '/', 2) = $2) DESC, stars DESC, repo ASC LIMIT 10",
    )
    .bind(owner)
    .bind(repo)
    .fetch_all(&db.pool)
    .await?)
}

fn report_cache_control(status: StatusCode) -> HeaderValue {
    match status {
        // A tombstone is a settled answer; a resolved report follows the
        // analyze policy.
        StatusCode::NOT_FOUND => HeaderValue::from_static("public, s-maxage=86400"),
        // Short, but never `no-store`: several agents that ask for one page
        // must not each reach the origin. Never longer than the shortest
        // `Retry-After`, or the next try reads the same copy.
        StatusCode::ACCEPTED => HeaderValue::from_static("public, s-maxage=5"),
        // A rejected request is never cached: the answer is about this
        // caller's input, and the next caller's is a different one.
        StatusCode::BAD_REQUEST => HeaderValue::from_static("no-store"),
        _ => analyze_cache_control(false),
    }
}

/// Shared response policy for the Markdown report: the type an agent asked
/// for, no indexing (the canonical HTML report is the indexable copy), and a
/// canonical link back to it.
fn markdown_response(
    status: StatusCode,
    cache_control: HeaderValue,
    retry_after: Option<u64>,
    canonical: &str,
    body: String,
) -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, cache_control);
    headers.insert(
        header::HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, follow"),
    );
    if let Ok(link) = HeaderValue::from_str(&format!("<{canonical}>; rel=\"canonical\"")) {
        headers.insert(header::LINK, link);
    }
    if let Some(seconds) = retry_after {
        headers.insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    }
    (status, headers, body).into_response()
}

/// This repository's star-fetch job.
#[derive(Debug, Default, Clone, Copy)]
struct StarQueueState {
    /// A job is queued or a worker holds it.
    working: bool,
    /// Place in the pending line, 1 = next. `None` while a worker already
    /// holds the job, nothing is queued, or the read fails — a progress figure
    /// must never turn a report into an error.
    position: Option<i64>,
}

/// Read that job. The position is the one `progress.json` reports, because the
/// 202 body sends the agent there.
async fn star_queue_state(db: &crate::db::Db, repo: &str) -> StarQueueState {
    let sql = format!(
        "SELECT stars.status, CASE WHEN stars.status = 'pending' THEN {position} END \
         FROM star_fetch_queue stars WHERE stars.repo = $1",
        position = crate::queue::position_sql(),
    );
    let row: Option<(String, Option<i64>)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(repo)
        .fetch_optional(&db.pool)
        .await
        .ok()
        .flatten();
    let Some((status, position)) = row else {
        return StarQueueState::default();
    };
    StarQueueState {
        working: matches!(status.as_str(), "pending" | "in_progress"),
        position,
    }
}

/// Where this repository's health analysis stands.
#[derive(Debug, Clone, Copy)]
struct AnalysisState {
    /// Some completed analysis backs the slug, so there are figures to print.
    /// This is deliberately weaker than `repo_analysis`'s currency predicate:
    /// stale figures are still worth serving, labelled with when they ran.
    /// Whether to re-queue is `enqueue`'s decision, not this flag's.
    complete: bool,
    /// The queue row was parked by `repo_analysis`'s attempt ceiling.
    /// `repo_analysis::enqueue` resets `attempts` and clears `last_error` on a
    /// `dead` row, so enqueueing one revives a clone that already failed every
    /// allowed attempt — once per poll, for as long as an agent follows
    /// `Retry-After`. Rows carrying the terminal marker were parked
    /// deliberately and must stay parked.
    terminal: bool,
}

async fn analysis_state(db: &crate::db::Db, repo: &str) -> Result<AnalysisState, ApiError> {
    let complete = crate::repo_analysis::has_figures(db, repo).await?;
    let terminal = crate::repo_analysis::is_terminal(db, repo).await?;
    Ok(AnalysisState { complete, terminal })
}

// The universal agent surface

/// Every first path segment the site itself owns, mirroring
/// `frontend/src/lib/static-routing.mjs`. A GitHub login or owner colliding
/// with one of these is simply never published, so this dispatcher must not
/// resolve one either — otherwise `/api/md/api/whatever` becomes a repository
/// lookup for the owner `api`, and `/api/md/u/{login}` answers as a repository
/// instead of the profile the site redirects it to.
pub const RESERVED_FIRST_SEGMENTS: &[&str] = &[
    "_astro",
    "404",
    "about",
    "alternatives",
    "api",
    "badges",
    "blog",
    "bot",
    "compare",
    "docs",
    "documentation",
    "faq",
    "favicon.ico",
    "fix",
    "glossary",
    "guides",
    "in-tweet",
    "integrations",
    "leaderboard",
    "mcp",
    "pricing",
    "privacy",
    "profile",
    "quickstart",
    "report",
    "research",
    "robot",
    "robots.txt",
    "sitemap-index.xml",
    "sitemaps",
    "templates",
    "terms",
    "tools",
    "u",
    "use-cases",
    "vs",
];

/// A validated, lowercased repository slug taken from the request path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MdRepo {
    owner: String,
    repo: String,
}

impl MdRepo {
    fn slug(&self) -> String {
        crate::analyzer::repo_key(&self.owner, &self.repo)
    }
}

/// What one `/api/md/{*path}` request resolves to, decided before any data is
/// read. Pure and total: every path lands on exactly one of these, so the
/// routing table is unit-testable without a database.
enum MdRoute {
    Badges,
    Leaderboard,
    /// `/report` and `/profile`, which only look a name up.
    Lookup,
    /// A page whose Markdown the site's own build writes, if it exists.
    SitePage(String),
    Category(Box<crate::catalog::Category>),
    Comparison(MdRepo, MdRepo),
    Profile(String),
    Repo(MdRepo),
    /// The broken images of a repository's README.
    Fix(MdRepo),
    /// A well-formed path the site has no page at.
    NotFound,
    /// A path segment that is not a legal slug. Answered without ever
    /// repeating the input.
    Invalid,
}

/// Resolve a site path to the page that backs it.
///
/// The path arrives already percent-decoded by the extractor and is matched
/// lowercased, because every site path this mirrors is lowercase. A `.md`
/// suffix is deliberately NOT stripped: `path` mirrors the site path exactly,
/// the `_redirects` rule that sends `/<path>.md` here has already removed the
/// extension, and stripping again would make `/api/md/owner/tool.md` mean a
/// different repository than the one that was asked for.
fn md_route(path: &str) -> MdRoute {
    let path = path.trim_matches('/').to_ascii_lowercase();
    let segments: Vec<&str> = path.split('/').collect();
    match segments.as_slice() {
        [""] => MdRoute::SitePage("/".to_string()),
        ["badges"] => MdRoute::Badges,
        ["leaderboard"] => MdRoute::Leaderboard,
        ["report" | "profile"] => MdRoute::Lookup,
        ["compare", slug] => {
            if !is_valid_slug(slug) {
                return MdRoute::Invalid;
            }
            crate::catalog::category(slug)
                .map(|category| MdRoute::Category(Box::new(category)))
                .unwrap_or(MdRoute::NotFound)
        }
        ["vs", first_owner, first_repo, second_owner, second_repo] => {
            match (
                md_repo(first_owner, first_repo),
                md_repo(second_owner, second_repo),
            ) {
                (Some(first), Some(second)) => MdRoute::Comparison(first, second),
                _ => MdRoute::Invalid,
            }
        }
        // A profile README lives in the repository named after its owner.
        ["fix", login] => md_repo(login, login)
            .map(MdRoute::Fix)
            .unwrap_or(MdRoute::Invalid),
        ["fix", owner, repo] => md_repo(owner, repo)
            .map(MdRoute::Fix)
            .unwrap_or(MdRoute::Invalid),
        // A reserved first segment is the site's own, exactly as
        // `static-routing.mjs` decides it: never a login and never an owner.
        [first, ..] if is_reserved_segment(first) => {
            if segments.iter().all(|segment| is_valid_slug(segment)) {
                MdRoute::SitePage(format!("/{path}"))
            } else {
                MdRoute::Invalid
            }
        }
        [login] => {
            if aggregate::is_valid_login(login) {
                MdRoute::Profile((*login).to_string())
            } else {
                MdRoute::Invalid
            }
        }
        [owner, repo] => md_repo(owner, repo)
            .map(MdRoute::Repo)
            .unwrap_or(MdRoute::Invalid),
        _ => MdRoute::NotFound,
    }
}

pub(crate) fn is_reserved_segment(segment: &str) -> bool {
    RESERVED_FIRST_SEGMENTS.contains(&segment)
}

fn md_repo(owner: &str, repo: &str) -> Option<MdRepo> {
    (is_valid_slug(owner) && is_valid_slug(repo)).then(|| MdRepo {
        owner: owner.to_string(),
        repo: repo.to_string(),
    })
}

/// `GET /api/md` and `GET /api/md/`: the home page. A catch-all parameter
/// never matches an empty remainder, so these cannot ride the same route.
async fn agent_md_home(
    State(state): State<ApiState>,
    Extension(client): Extension<Client>,
) -> Result<axum::response::Response, ApiError> {
    agent_md_response(&state, &client, "", false).await
}

/// `GET /api/md/{*path}` — the Markdown representation of any site page.
///
/// One rule, documented in `llms.txt`: the Markdown for a page lives at this
/// route under that page's own site path. Repository reports and comparisons
/// can enqueue durable work exactly like `/analyze`, which is why the route
/// sits on the analyze budget; `?enqueue=0` reads without queueing, the same
/// spelling as everywhere else.
async fn agent_md(
    State(state): State<ApiState>,
    Extension(client): Extension<Client>,
    Path(path): Path<String>,
    Query(query): Query<AnalyzeQuery>,
) -> Result<axum::response::Response, ApiError> {
    agent_md_response(&state, &client, &path, query.enqueue != Some(0)).await
}

async fn agent_md_response(
    state: &ApiState,
    client: &Client,
    path: &str,
    enqueue: bool,
) -> Result<axum::response::Response, ApiError> {
    // A page that the site's build wrote is served by the site. The list comes
    // from that same build, so the target exists and the redirect cannot loop.
    if let MdRoute::SitePage(page) = md_route(path) {
        markdown_api_origin(state)?;
        let known = state.site_pages.all().await;
        if page == "/" || known.iter().any(|known| known.path == page) {
            let file = if page == "/" { "/index" } else { &page };
            let mut response =
                Redirect::temporary(format!("{}{file}.md", state.frontend_origin)).into_response();
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, s-maxage=600"),
            );
            return Ok(response);
        }
    }
    let page = render_agent_md(state, client, path, enqueue).await?;
    Ok(page.respond(&state.frontend_origin))
}

/// The one thing every Markdown body needs and cannot invent: this API's own
/// public origin, for the embed URLs a reader will paste into a README. Absent
/// it, the honest answer is to serve nothing rather than a plausible-looking
/// wrong host — but only here, and only for these routes.
pub(crate) fn markdown_api_origin(state: &ApiState) -> Result<&str, ApiError> {
    state.api_origin.as_deref().ok_or_else(|| {
        ApiError::unavailable("Markdown representations are not configured on this deployment.")
    })
}

async fn render_agent_md(
    state: &ApiState,
    client: &Client,
    path: &str,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let site = &state.frontend_origin;
    let api = markdown_api_origin(state)?;
    match md_route(path) {
        MdRoute::Badges => Ok(MarkdownPage::compiled(
            "/badges",
            crate::agent_docs::render_badge_catalog(site, api),
        )),
        MdRoute::Leaderboard => Ok(MarkdownPage::live(
            StatusCode::OK,
            "/leaderboard",
            crate::leaderboard_api::leaderboard_page(state, api).await?,
        )),
        MdRoute::Lookup => Ok(MarkdownPage::compiled(
            "/report",
            crate::agent_docs::render_lookup(site, api),
        )),
        MdRoute::Category(category) => Ok(MarkdownPage::compiled(
            &format!("/compare/{}", category.slug),
            crate::agent_pages::render_category(&category, site, api),
        )),
        MdRoute::Comparison(first, second) => {
            comparison_markdown_page(state, client, api, &first, &second, enqueue).await
        }
        MdRoute::Profile(login) => profile_markdown_page(state, api, &login, enqueue).await,
        MdRoute::Fix(repo) => Ok(MarkdownPage::live(
            StatusCode::OK,
            "/fix",
            crate::readme_check::markdown(state, &repo.owner, &repo.repo, api).await?,
        )),
        MdRoute::Repo(repo) => {
            repo_markdown_page(state, client, &repo.owner, &repo.repo, enqueue).await
        }
        MdRoute::SitePage(_) | MdRoute::NotFound => Ok(md_no_page(state, api, path).await),
        MdRoute::Invalid => Ok(md_rejected(state, api)),
    }
}

/// The Markdown 404 of an address the site has no page at: the closest real
/// pages, then the addresses that answer for any name.
async fn md_no_page(state: &ApiState, api: &str, path: &str) -> MarkdownPage {
    let pages = state.site_pages.all().await;
    let closest = crate::site_pages::closest(
        path,
        pages.iter(),
        |page| format!("{} {}", page.path, page.title),
        10,
    );
    let site = &state.frontend_origin;
    let lead = if closest.is_empty() {
        format!("gitdebt has no page at this address. {site}/llms.txt lists the pages.")
    } else {
        let list = crate::agent_markdown::bullet(closest.iter().map(|page| {
            let file = if page.path == "/" {
                "/index"
            } else {
                &page.path
            };
            format!("[{}]({site}{file}.md): {}", page.title, page.description)
        }));
        format!("gitdebt has no page at this address. These pages are the closest:\n\n{list}")
    };
    let mut page = md_notice(
        state,
        api,
        StatusCode::NOT_FOUND,
        "/",
        "No page at this address",
        &lead,
    );
    page.freshness = MdFreshness::NoPage;
    page
}

/// The Markdown 400. The rejected path is echoed nowhere — not in the body,
/// and not in the canonical link, which points at the live discovery route
/// instead of at a URL built from the input.
fn md_rejected(state: &ApiState, api: &str) -> MarkdownPage {
    md_notice(
        state,
        api,
        StatusCode::BAD_REQUEST,
        "/report",
        "Invalid path",
        "A path segment here is not a legal GitHub owner, repository, or login \
         name, so it was not looked up.",
    )
}

/// The Markdown 4xx. An agent asked for Markdown, so it gets Markdown rather
/// than the JSON envelope every other API error uses, and every one of these
/// bodies carries the address table so a wrong guess self-corrects on the spot.
fn md_notice(
    state: &ApiState,
    api: &str,
    status: StatusCode,
    canonical_path: &str,
    headline: &str,
    lead: &str,
) -> MarkdownPage {
    let site = &state.frontend_origin;
    let body = format!(
        "# {headline}\n\n\
         {lead}\n\n\
         ## Addresses that answer for any public name\n\n\
         - `{api}/api/md/OWNER/REPO`: the report of a repository\n\
         - `{api}/api/md/LOGIN`: a user or an organization\n\
         - `{api}/api/md/vs/OWNER/REPO/OWNER/REPO`: two repositories side by side\n\
         - `{api}/api/md/compare/CATEGORY`: a curated category\n\
         - `{api}/api/md/fix/OWNER/REPO`: broken images in a README\n\
         - `{api}/api/md/badges`: every README image, with its snippet\n\n\
         Docs: {site}/docs.md\n"
    );
    MarkdownPage::live(status, canonical_path, body)
}

/// One maintainer profile. The aggregate build is the heaviest read in the
/// codebase, so this shares the analyze memo the same way the report does.
async fn profile_markdown_page(
    state: &ApiState,
    api: &str,
    login: &str,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let login = login.to_ascii_lowercase();
    let flight_key = if enqueue {
        format!("md:profile:{login}")
    } else {
        format!("md:profile:readonly:{login}")
    };
    memoized_page(state, flight_key, async {
        build_profile_markdown(state, api, &login, enqueue).await
    })
    .await
}

async fn build_profile_markdown(
    state: &ApiState,
    api: &str,
    login: &str,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let canonical = format!("/{login}");
    let aggregate = if enqueue {
        build_user_aggregate(state, login).await.map(Some)
    } else {
        match aggregate::build_readonly(&state.analyzer, login).await {
            Ok(built) => Ok(Some(std::sync::Arc::new(built))),
            // This page tells a 404 as "not a public account", which nobody checked.
            Err(aggregate::AggregateError::NotListed) => {
                Err(ApiError::unavailable("user not read yet"))
            }
            Err(error) => Err(map_aggregate_err(error)),
        }
    };
    let aggregate = match aggregate {
        Ok(aggregate) => aggregate,
        Err(error) if error.status == StatusCode::NOT_FOUND => {
            return Ok(md_notice(
                state,
                api,
                StatusCode::NOT_FOUND,
                &canonical,
                &format!("{login}: not a public GitHub account"),
                "GitHub does not expose this account to gitdebt's credentials, \
                 so there is nothing to aggregate.",
            ));
        }
        // No cached repository list and no GitHub budget headroom. That is a
        // wait, not a fact about the account: withhold every figure and let the
        // 202 below invite the retry.
        Err(error) if error.status == StatusCode::SERVICE_UNAVAILABLE => None,
        Err(error) => return Err(error),
    };

    // `repos_included` counts only repositories whose COMPLETE star history
    // contributed to the sum, so a zero there means nothing has been measured
    // yet — never that the account has no stars.
    let measured = aggregate
        .as_ref()
        .is_some_and(|aggregate| aggregate.repos_included > 0);
    let view = crate::agent_pages::ProfileView {
        login: login.to_string(),
        total_stars: measured.then(|| {
            i64::try_from(aggregate.as_ref().map_or(0, |a| a.total_stars)).unwrap_or(i64::MAX)
        }),
        // Carried whenever the list itself is known, measured or not: it is what
        // makes the total legible as coverage of a large account rather than as
        // a complete one.
        repos_included: aggregate
            .as_ref()
            .map(|aggregate| i64::from(aggregate.repos_included)),
        // The denominator, straight from GitHub's public-repository count. It is
        // what turns "stars across 3 repositories" into a floor over a capped
        // sample instead of a settled total for a 200-repository organization.
        repos_total: aggregate
            .as_ref()
            .and_then(|aggregate| aggregate.repos_total)
            .and_then(|total| i64::try_from(total).ok()),
        repos_pending: aggregate
            .as_ref()
            .map(|aggregate| i64::from(aggregate.repos_pending)),
        first_year: aggregate
            .as_ref()
            .and_then(|aggregate| aggregate.series.first())
            .map(|point| point.at.year()),
    };
    // 200 as soon as anything is measured, even while other repositories are
    // still draining: the body states the coverage — repositories counted, how
    // many the account owns, how many are still measuring — so partial coverage
    // is disclosed rather than hidden, and a permanently stuck repository in a
    // large organization must not pin a popular profile to a 30-second cache
    // forever.
    let status = if measured {
        StatusCode::OK
    } else {
        StatusCode::ACCEPTED
    };
    Ok(MarkdownPage::live(
        status,
        &canonical,
        crate::agent_pages::render_profile(&view, &state.frontend_origin, api),
    )
    .until((!measured).then_some(PAGE_RETRY_SECS)))
}

/// One head-to-head comparison. Each leg carries its own readiness: a curated
/// pair routinely has one analyzed repository and one that nobody has opened.
async fn comparison_markdown_page(
    state: &ApiState,
    client: &Client,
    api: &str,
    first: &MdRepo,
    second: &MdRepo,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let (first_slug, second_slug) = (first.slug(), second.slug());
    let flight_key = if enqueue {
        format!("md:vs:{first_slug}:{second_slug}")
    } else {
        format!("md:vs:readonly:{first_slug}:{second_slug}")
    };
    memoized_page(state, flight_key, async {
        build_comparison_markdown(state, client, api, first, second, enqueue).await
    })
    .await
}

async fn build_comparison_markdown(
    state: &ApiState,
    client: &Client,
    api: &str,
    first: &MdRepo,
    second: &MdRepo,
    enqueue: bool,
) -> Result<MarkdownPage, ApiError> {
    let canonical = format!("/vs/{}/{}", first.slug(), second.slug());
    let (first_leg, second_leg) = tokio::try_join!(
        comparison_leg(state, client, &first.owner, &first.repo, enqueue),
        comparison_leg(state, client, &second.owner, &second.repo, enqueue),
    )?;

    if let Some(missing) = [&first_leg, &second_leg]
        .into_iter()
        .find(|leg| leg.not_public)
    {
        return Ok(md_notice(
            state,
            api,
            StatusCode::NOT_FOUND,
            &canonical,
            "Comparison unavailable",
            &format!(
                "GitHub does not expose `{}` to gitdebt's credentials, so this \
                 pair cannot be compared. Private repositories are never \
                 analyzed or counted.",
                missing.leg.slug
            ),
        ));
    }

    // 200 only when BOTH curves are complete. A comparison whose legs are not
    // both measured is a partial answer by construction, and the 202 tells an
    // agent the missing side is worth coming back for.
    let retry_after = first_leg.retry_after.max(second_leg.retry_after);
    let status = if retry_after.is_none() {
        StatusCode::OK
    } else {
        StatusCode::ACCEPTED
    };
    Ok(MarkdownPage::live(
        status,
        &canonical,
        crate::agent_pages::render_comparison(
            &first_leg.leg,
            &second_leg.leg,
            &state.frontend_origin,
            api,
        ),
    )
    .until(retry_after))
}

/// One side of a comparison, plus whether GitHub exposes it at all.
pub(crate) struct ComparisonLegState {
    pub(crate) leg: crate::agent_pages::ComparisonLeg,
    pub(crate) not_public: bool,
    /// Set when this side has no figures yet.
    pub(crate) retry_after: Option<u64>,
}

pub(crate) async fn comparison_leg(
    state: &ApiState,
    client: &Client,
    owner: &str,
    repo: &str,
    enqueue: bool,
) -> Result<ComparisonLegState, ApiError> {
    let slug = crate::analyzer::repo_key(owner, repo);
    let read = first_read_of(state, &slug, client, enqueue).await?;
    let result = if enqueue {
        analyze_repo(owner, repo, &state.analyzer).await?
    } else {
        crate::analyzer::analyze_repo_readonly(owner, repo, &state.analyzer).await?
    };
    // `None` unless the history is COMPLETE: the analyze path reports
    // `total_stars = 0` behind an empty series, and publishing that as this
    // side of a comparison is exactly the claim this surface must never make.
    let stars = result.history_complete.then(|| {
        // The same downsampled series the site's own renderer reads, so the
        // two agree on every trailing-window figure.
        let history: Vec<(chrono::NaiveDate, i64)> = result
            .history
            .iter()
            .map(|point| (point.at.date_naive(), i64::from(point.stars)))
            .collect();
        // Either signal alone means the curve is GH Archive star activity;
        // over-claiming exactness would let an agent write "net stars".
        let approximate =
            result.history_approximate || result.history_kind == "public_star_actions";
        crate::agent_prompt::StarSummary::from_history(
            &history,
            result.total_stars.map(i64::from),
            approximate,
        )
    });
    let retry_after = stars
        .is_none()
        .then(|| read.retry_after().unwrap_or(PAGE_RETRY_SECS));
    Ok(ComparisonLegState {
        leg: crate::agent_pages::ComparisonLeg { slug, stars },
        not_public: result.not_found || read == FirstRead::NotPublic,
        retry_after,
    })
}

// Star exports

/// Query params for the export endpoints: an optional inclusive
/// `[from, to]` date window (`YYYY-MM-DD`), `rebase=1` to rebase the
/// cumulative totals to the window start, and `interval` for longer steps.
#[derive(Debug, Default, Clone, Deserialize)]
struct ExportQuery {
    from: Option<String>,
    to: Option<String>,
    rebase: Option<String>,
    interval: Option<String>,
}

impl ExportQuery {
    fn spec(&self) -> Result<RangeSpec, ApiError> {
        parse_range_spec(
            self.from.as_deref(),
            self.to.as_deref(),
            self.rebase.as_deref(),
        )
    }

    fn interval(&self) -> Result<export::Interval, ApiError> {
        export::Interval::parse(self.interval.as_deref()).map_err(ApiError::bad_request)
    }
}

/// Shared `from`/`to`/`rebase` parsing for the export + chart endpoints.
/// Invalid dates or `from > to` → 400 with the (generic) validation text.
fn parse_range_spec(
    from: Option<&str>,
    to: Option<&str>,
    rebase: Option<&str>,
) -> Result<RangeSpec, ApiError> {
    let range = export::DateRange::parse(from, to).map_err(ApiError::bad_request)?;
    let rebase = matches!(rebase, Some("1") | Some("true"));
    Ok(RangeSpec { range, rebase })
}

/// Build the export payload for a repo: per-day (date, total, delta)
/// rows aggregated **in SQL** — never one row per stargazer in memory —
/// then window-filtered. Every caller makes the first read before this
/// (`first_read.rs`), so a history that is not complete here is an error and
/// never an empty series: a reader could not tell that from no stars.
/// Reads Postgres only — never touches GitHub.
pub(crate) async fn build_star_export(
    state: &ApiState,
    owner: &str,
    repo: &str,
    spec: &RangeSpec,
) -> Result<export::StarExport, ApiError> {
    let repo_full = crate::analyzer::repo_key(owner, repo);
    let cache = &state.analyzer.cache;
    let summary = cache.get_repo_summary(&repo_full).await?;

    if summary.as_ref().is_some_and(|s| s.missing) {
        return Err(ApiError::not_found("repo not found"));
    }
    let complete = summary
        .as_ref()
        .is_some_and(|s| s.metadata_fetched_at.is_some() && s.stargazers_complete);
    if !complete {
        return Err(ApiError::unavailable("star history is not complete"));
    }

    let deltas = export::load_day_deltas(cache.db(), &repo_full).await?;
    let full = export::accumulate(&deltas);
    // Full total, NOT window-filtered (matches /analyze semantics).
    let approximate = summary
        .as_ref()
        .is_some_and(crate::cache::RepoSummary::history_is_approximate);
    let total_stars = summary
        .as_ref()
        .and_then(|value| value.star_count)
        .filter(|value| *value >= 0)
        .map(|value| value as u64)
        .unwrap_or_else(|| full.last().map(|row| row.total).unwrap_or(0));
    let series = export::filter_day_stats(&full, spec);
    Ok(export::StarExport {
        repo: repo_full,
        total_stars,
        complete: true,
        // Same three values `/analyze` reports, from the same column, so a
        // downloaded CSV and the chart above it never disagree about what the
        // series is.
        history_kind: match summary
            .as_ref()
            .and_then(|value| value.history_source.as_deref())
        {
            Some(crate::cache::HISTORY_SOURCE_DAILY) => "daily_stargazers",
            Some(crate::cache::HISTORY_SOURCE_ARCHIVE) => "public_star_actions",
            Some(crate::cache::HISTORY_SOURCE_SPLICED) => "stargazers_then_activity",
            _ => "current_stargazers",
        }
        .to_string(),
        approximate,
        series,
    })
}

/// Cache headers shared by the export endpoints — same policy as
/// `/analyze` (5 min edge, 1 min browser) so freshly-fetched history
/// shows up promptly while SSR/scrape storms stay flat.
fn export_response_headers(content_type: &'static str, export: &export::StarExport) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(header::CACHE_CONTROL, analyze_cache_control(false));
    if let Ok(value) = HeaderValue::from_str(&export.history_kind) {
        headers.insert("x-gitdebt-history-kind", value);
    }
    headers
}

/// `GET /api/repos/:owner/:repo/stars.csv` — header `date,total,delta`,
/// one row per day (full granularity — no downsampling).
async fn stars_csv(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ExportQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let (spec, interval) = (q.spec()?, q.interval()?);
    let mut body = build_star_export(&state, &owner, &repo, &spec).await?;
    body.series = export::by_interval(&body.series, interval);
    let headers = export_response_headers("text/csv; charset=utf-8", &body);
    Ok((headers, export::to_csv(&body.series)))
}

/// `GET /api/repos/:owner/:repo/stars.json` —
/// `{repo,total_stars,complete,series:[{date,total,delta}]}`.
async fn stars_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ExportQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let (spec, interval) = (q.spec()?, q.interval()?);
    let mut body = build_star_export(&state, &owner, &repo, &spec).await?;
    body.series = export::by_interval(&body.series, interval);
    let headers = export_response_headers("application/json", &body);
    Ok((headers, Json(body)))
}

// User aggregates

/// Map the aggregate module's error taxonomy onto HTTP statuses. 404 for a
/// GitHub-confirmed missing login; 503 (generic body — 5xx never echoes
/// internals) when there's neither a cached repo list nor budget headroom
/// to fetch one; everything else is a 500.
fn map_aggregate_err(e: aggregate::AggregateError) -> ApiError {
    match e {
        aggregate::AggregateError::LoginNotFound => ApiError::not_found("user not found"),
        aggregate::AggregateError::NotListed => ApiError::not_found("user not read yet"),
        aggregate::AggregateError::Busy => ApiError::unavailable("temporarily unavailable"),
        aggregate::AggregateError::Other(err) => err.into(),
    }
}

/// `GET /api/users/:login/analyze` —
/// `{login,repos_included,repos_pending,repos_analyzed,repos_analyzing,`
/// `total_stars,history:[{date,stars}]}`,
/// summing the cumulative star series across the login's top public repos.
/// Non-blocking on star data: uncached repos are enqueued on the existing
/// star-fetch queue and counted in `repos_pending`. Memoized like
/// `/analyze` (5 min in-process; the `user:` key can't collide with the
/// repo keys, which always contain a slash) with the same cache headers.
async fn user_analyze(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(query): Query<AnalyzeQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !aggregate::is_valid_login(&login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    // `?enqueue=0` is memoized too, under a distinct key. The aggregate build is
    // the heaviest read in the codebase (a bucketed GROUP BY across a login's
    // repositories), and that variant is what the static build and any crawler
    // walking such links hits.
    let readonly = query.enqueue == Some(0);
    let login = login.to_ascii_lowercase();
    let key = if readonly {
        format!("user-readonly:{login}")
    } else {
        format!("user:{login}")
    };
    let (json, unmeasured) = match state.analyze_cache.get(&key).await {
        Some(json) => (json, false),
        None => {
            let agg = if readonly {
                aggregate::build_readonly(&state.analyzer, &login)
                    .await
                    .map(std::sync::Arc::new)
                    .map_err(map_aggregate_err)?
            } else {
                build_user_aggregate(&state, &login).await?
            };
            let json = serde_json::to_string(&agg.to_json())?;
            if readonly || (agg.repos_pending == 0 && agg.repos_analyzing == 0) {
                state.analyze_cache.insert(key, json.clone()).await;
            }
            (json, agg.repos_included == 0 && agg.repos_pending > 0)
        }
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(header::CACHE_CONTROL, analyze_cache_control(unmeasured));
    // No repository of this login is read yet, so its zero is not a count.
    let status = if unmeasured {
        headers.insert(header::RETRY_AFTER, HeaderValue::from(PAGE_RETRY_SECS));
        StatusCode::ACCEPTED
    } else {
        StatusCode::OK
    };
    Ok((status, headers, json))
}

/// Build-or-fetch the login's aggregate through `user_agg_cache` (5 min).
/// Every user endpoint funnels through here so the expensive step — the
/// multi-repo day-delta GROUP BY plus the enqueue probes — runs at most
/// once per login per TTL no matter how many distinct chart render keys
/// (theme/axis/`from`/`to`) are requested. Errors are never memoized:
/// `LoginNotFound` re-reads a cheap tombstone row and `Busy` should retry.
pub(crate) async fn build_user_aggregate(
    state: &ApiState,
    login: &str,
) -> Result<std::sync::Arc<aggregate::UserAggregate>, ApiError> {
    let key = login.to_ascii_lowercase();
    if let Some(aggregate) = state.user_agg_cache.get(&key).await {
        return Ok(aggregate);
    }
    let aggregate = std::sync::Arc::new(
        aggregate::build(&state.analyzer, &key)
            .await
            .map_err(map_aggregate_err)?,
    );
    // A pending aggregate changes as workers land. Caching it for five
    // minutes made a fast backend look frozen to the profile UI.
    if aggregate.repos_pending == 0 && aggregate.repos_analyzing == 0 {
        state.user_agg_cache.insert(key, aggregate.clone()).await;
    }
    Ok(aggregate)
}

/// Credentialed self-profile warm-up. The session login must match the path;
/// an authenticated visitor cannot spend their token or interactive queue
/// priority on somebody else's account.
async fn warm_user_profile(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    jar: CookieJar,
) -> Result<impl IntoResponse, ApiError> {
    if !aggregate::is_valid_login(&login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let config = state
        .gh_app
        .as_ref()
        .ok_or_else(|| ApiError::unavailable("authentication unavailable"))?;
    let user_id = crate::auth::current_user_id(config, &jar)
        .ok_or_else(|| ApiError::unauthorized("sign in required"))?;
    let stored_login: Option<String> =
        sqlx::query_scalar("SELECT login FROM app_users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.analyzer.cache.db().pool)
            .await?;
    let login = login.to_ascii_lowercase();
    if !stored_login.is_some_and(|value| value.eq_ignore_ascii_case(&login)) {
        return Err(ApiError::unauthorized("profile does not match session"));
    }

    let github =
        match crate::auth::user_access_token(state.analyzer.cache.db(), config, user_id).await? {
            Some(token) => state
                .analyzer
                .github
                .for_user_token(&token)
                .map(std::sync::Arc::new)
                .unwrap_or_else(|_| state.analyzer.github.clone()),
            None => state.analyzer.github.clone(),
        };
    let aggregate = aggregate::build_for_user(&state.analyzer, &login, user_id, github)
        .await
        .map_err(map_aggregate_err)?;

    state.user_agg_cache.invalidate(&login).await;
    // The profile report memo shares `analyze_cache` under a distinct key
    // prefix; a warm-up refreshes the owned-repo set, so it must drop too
    // or the report keeps serving the pre-warm totals for its whole TTL.
    let analyze_keys = vec![format!("user:{login}"), format!("user-stats:{login}")];
    for key in &analyze_keys {
        state.analyze_cache.invalidate(key).await;
    }
    // Other replicas hold their own moka caches; publish the evicted keys
    // on the invalidation bus so they drop the same entries. Fire-and-forget
    // — a lost message degrades to TTL staleness, never blocks the response.
    if let Some(redis) = &state.redis {
        crate::redis::publish_invalidation(
            redis,
            crate::redis::Invalidation {
                user_agg: vec![login.clone()],
                analyze: analyze_keys,
            },
        );
    }
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok((headers, Json(aggregate.to_json())))
}

// Profile-level code signals (Postgres only)

/// Known automation accounts that don't carry `[bot]` in the commit
/// author. Kept alongside the SQL fragment below so the profile-level
/// maintenance signal excludes the same population as the per-repo bus
/// factor without reaching across module boundaries.
const PROFILE_BOT_LOGINS: &[&str] = &[
    "dependabot",
    "dependabot-preview",
    "renovate",
    "renovate-bot",
    "mergify",
    "imgbot",
    "allcontributors",
    "pre-commit-ci",
    "github-actions",
    "claude",
    "claude-code",
    "anthropic",
    "cursor",
    "copilot",
    "gitkraken",
    "snyk-bot",
    "stale",
    "deepsource-autofix",
    "codacy-badger",
    "scout-bot",
    "lgtm-com",
];

/// `repo_author_stats` bot exclusion for the profile aggregate. `$2` is
/// bound to [`PROFILE_BOT_LOGINS`].
const PROFILE_NON_BOT_AUTHOR: &str = "author.author_name NOT LIKE '%[bot]%' \
       AND author.author_email NOT LIKE '%[bot]@%' \
       AND (author.github_login IS NULL OR author.github_login NOT LIKE '%[bot]%') \
       AND COALESCE(author.github_login, '') <> ALL($2::text[])";

/// How many of a login's owned repositories the Postgres-only code signals
/// fan out over, most-starred first.
///
/// An organization can own thousands of tracked repositories, and every
/// code signal (commit heatmap, activity ranking, language footprint, bus
/// factor) is a group-by across all of them. Left unbounded, one profile
/// view of a large organization reads millions of daily-commit and
/// per-author rows — work that grows with the account rather than with the
/// page. Two hundred keeps every one of those queries an index scan over a
/// bounded slug set while still covering every repository of all but a
/// handful of accounts; past it, the marginal repository moves a rendered
/// signal by less than a pixel. The account-wide totals
/// (`repos_tracked`/`total_stars`/`total_forks`) stay uncapped, and
/// `repos_scanned` reports the covered slice so a capped profile states its
/// coverage instead of presenting a slice as the whole account.
const PROFILE_MAX_REPOS: i64 = 200;

/// Rolling window for the "recent commit volume" ranking, in days.
const PROFILE_ACTIVE_WINDOW_DAYS: i64 = 90;
/// Rolling window for the aggregated commit heatmap: 52 weeks back from
/// the Monday of the current week, matching the per-repo heatmap.
const PROFILE_HEATMAP_WEEKS: i64 = 52;

#[derive(Debug, Clone, Serialize)]
struct UserLanguage {
    language: String,
    files: i64,
    code: i64,
    blank: i64,
    comment: i64,
}

#[derive(Debug, Clone, Serialize)]
struct UserRepoRow {
    repo: String,
    stars: i64,
    forks: i64,
    /// Analyzed commits over the repo's whole history; `0` until the
    /// clone analysis has completed a pass.
    commits: i64,
    /// Commits landed inside [`PROFILE_ACTIVE_WINDOW_DAYS`].
    commits_recent: i64,
    /// Cumulative monthly star totals. Empty unless the repo's star
    /// history is complete — readers never plot partial history.
    spark: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
struct UserDay {
    date: chrono::NaiveDate,
    value: i64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct UserVisionaryRepo {
    pub(crate) repo: String,
    pub(crate) current_stars: i64,
    pub(crate) stars_at_first_contribution: i64,
    pub(crate) first_contribution_at: DateTime<Utc>,
    pub(crate) owned: bool,
}

/// Everything the profile report renders, derived exclusively from
/// Postgres: `repos`, `repo_history`, `repo_author_stats`,
/// `repo_commit_days` and `repo_lines`. No GitHub call is on this path.
#[derive(Debug, Clone, Serialize)]
struct UserStats {
    login: String,
    /// At least one owned repo has a completed analysis pass. Readers
    /// gate every code-derived number on this.
    ready: bool,
    repos_tracked: i64,
    /// Owned repositories the code signals below actually cover, capped at
    /// [`PROFILE_MAX_REPOS`]. Equal to `repos_tracked` for every account
    /// under the cap; smaller for a large organization, which is what lets
    /// a reader say "top 200 of 2,913" instead of implying full coverage.
    repos_scanned: i64,
    repos_analyzed: i64,
    total_stars: i64,
    total_forks: i64,
    /// Commits authored by this login across every tracked repo.
    authored_commits: i64,
    /// Distinct tracked repos this login authored commits in.
    contributed_repos: i64,
    owned_contributed_repos: i64,
    external_contributed_repos: i64,
    owned_authored_commits: i64,
    external_authored_commits: i64,
    visionary_repos: Vec<UserVisionaryRepo>,
    /// Commits analyzed across the login's owned repos.
    analyzed_commits: i64,
    since_year: Option<i32>,
    /// Owned analyzed repos where one person carries more than half of
    /// the non-bot authorship, and the complement.
    solo_maintained: i64,
    shared_maintained: i64,
    languages: Vec<UserLanguage>,
    top_repos: Vec<UserRepoRow>,
    active_repos: Vec<UserRepoRow>,
    commit_days: Vec<UserDay>,
    /// Consecutive calendar days authored by this resolved GitHub login across
    /// analyzed public repositories. The full tier ladder is public; the UI
    /// only reveals unearned goals to the signed-in owner.
    commit_streak: CommitStreak,
}

/// The bounded owned-repository set every profile code signal reads:
/// publicly-proven, untombstoned repos owned by `login`, most-starred first
/// then slug, capped at [`PROFILE_MAX_REPOS`]. The tie-break keeps a
/// rendered profile byte-identical for a given database state.
///
/// Resolved once per profile render — one owner-prefix pass over `repos`,
/// served by `idx_repos_repo_prefix` — and then bound as a slug array, so
/// the downstream queries become per-repo index lookups instead of
/// owner-prefix scans over `repo_commit_days`, `repo_lines` and
/// `repo_author_stats`, the three tables that grow with commit history
/// rather than with repository count.
pub(crate) async fn load_profile_scope(
    pool: &sqlx::PgPool,
    login: &str,
) -> Result<Vec<String>, ApiError> {
    let rows = sqlx::query(
        "SELECT repo FROM repos \
         WHERE repo LIKE $1 || '/%' \
           AND NOT missing AND moved_to IS NULL \
           AND metadata_fetched_at IS NOT NULL \
         ORDER BY star_count DESC NULLS LAST, repo ASC \
         LIMIT $2",
    )
    .bind(login)
    .bind(PROFILE_MAX_REPOS)
    .fetch_all(pool)
    .await?;
    let mut repos = Vec::with_capacity(rows.len());
    for row in &rows {
        repos.push(row.try_get::<String, _>("repo")?);
    }
    Ok(repos)
}

pub(crate) async fn load_visionary_repos(
    pool: &sqlx::PgPool,
    login: &str,
) -> Result<Vec<UserVisionaryRepo>, ApiError> {
    let rows = sqlx::query(
        "WITH contributions AS ( \
             SELECT author.repo, MIN(author.first_commit_at) AS first_at \
             FROM repo_author_stats author \
             JOIN repos public_repo ON public_repo.repo = author.repo \
             WHERE LOWER(author.github_login) = $1 \
               AND author.first_commit_at IS NOT NULL \
               AND public_repo.missing = FALSE \
               AND public_repo.metadata_fetched_at IS NOT NULL \
             GROUP BY author.repo \
         ), candidates AS ( \
             SELECT contribution.repo, contribution.first_at, \
                    GREATEST(public_repo.star_count, 0)::BIGINT AS current_stars, \
                    LOWER(SPLIT_PART(contribution.repo, '/', 1)) = $1 AS owned \
             FROM contributions contribution \
             JOIN repos public_repo ON public_repo.repo = contribution.repo \
             WHERE public_repo.history_complete = TRUE \
               AND GREATEST(public_repo.star_count, 0) >= 512 \
         ) \
         SELECT candidate.repo, candidate.first_at, candidate.current_stars, candidate.owned, \
                early.stars_at_first \
         FROM candidates candidate \
         CROSS JOIN LATERAL ( \
             SELECT COUNT(*)::BIGINT AS stars_at_first \
             FROM active_repo_star_history star \
             WHERE star.repo = candidate.repo \
               AND star.starred_at <= candidate.first_at \
         ) early \
         WHERE candidate.current_stars > early.stars_at_first * 5 \
         ORDER BY candidate.current_stars DESC, candidate.repo ASC \
         LIMIT 12",
    )
    .bind(login)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(UserVisionaryRepo {
            repo: row.try_get("repo")?,
            current_stars: row.try_get("current_stars")?,
            stars_at_first_contribution: row.try_get("stars_at_first")?,
            first_contribution_at: row.try_get("first_at")?,
            owned: row.try_get("owned")?,
        });
    }
    Ok(out)
}

pub(crate) struct UserContributionTotals {
    pub(crate) authored_commits: i64,
    pub(crate) contributed_repos: i64,
    owned_repos: i64,
    pub(crate) external_repos: i64,
    owned_commits: i64,
    external_commits: i64,
    first_at: Option<DateTime<Utc>>,
}

pub(crate) async fn load_user_contribution_totals(
    pool: &sqlx::PgPool,
    login: &str,
) -> Result<UserContributionTotals, ApiError> {
    let row = sqlx::query(
        "SELECT COALESCE(SUM(author.commits), 0)::BIGINT AS commits, \
                COUNT(DISTINCT author.repo) AS contribs, \
                COUNT(DISTINCT author.repo) FILTER \
                    (WHERE LOWER(SPLIT_PART(author.repo, '/', 1)) = $1) AS owned_contribs, \
                COUNT(DISTINCT author.repo) FILTER \
                    (WHERE LOWER(SPLIT_PART(author.repo, '/', 1)) <> $1) AS external_contribs, \
                COALESCE(SUM(author.commits) FILTER \
                    (WHERE LOWER(SPLIT_PART(author.repo, '/', 1)) = $1), 0)::BIGINT \
                    AS owned_commits, \
                COALESCE(SUM(author.commits) FILTER \
                    (WHERE LOWER(SPLIT_PART(author.repo, '/', 1)) <> $1), 0)::BIGINT \
                    AS external_commits, \
                MIN(author.first_commit_at) AS first_at \
         FROM repo_author_stats author \
         JOIN repos public_repo ON public_repo.repo = author.repo \
         WHERE LOWER(author.github_login) = $1 \
           AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL",
    )
    .bind(login)
    .fetch_one(pool)
    .await?;
    Ok(UserContributionTotals {
        authored_commits: row.try_get("commits")?,
        contributed_repos: row.try_get("contribs")?,
        owned_repos: row.try_get("owned_contribs")?,
        external_repos: row.try_get("external_contribs")?,
        owned_commits: row.try_get("owned_commits")?,
        external_commits: row.try_get("external_commits")?,
        first_at: row.try_get("first_at")?,
    })
}

/// Aggregate the profile report from Postgres. `login` must already be
/// [`cards::is_valid_login`]-validated: it is interpolated into a `LIKE`
/// prefix bind, and that validation guarantees no LIKE metacharacter can
/// widen the owner match.
async fn load_user_stats(db: &crate::db::Db, login: &str) -> Result<UserStats, ApiError> {
    let pool = &db.pool;
    let scope = load_profile_scope(pool, login).await?;

    let owned = sqlx::query(
        "SELECT COUNT(*) AS repos_tracked, \
                COALESCE(SUM(GREATEST(repos.star_count, 0)), 0)::BIGINT AS stars, \
                COALESCE(SUM(GREATEST(repos.forks_count, 0)), 0)::BIGINT AS forks, \
                COUNT(history.repo) FILTER \
                    (WHERE history.last_analyzed_at IS NOT NULL) AS repos_analyzed, \
                COALESCE(SUM(history.total_commits) FILTER \
                    (WHERE history.last_analyzed_at IS NOT NULL), 0)::BIGINT AS analyzed_commits \
         FROM repos \
         LEFT JOIN repo_history history ON history.repo = repos.repo \
         WHERE repos.repo LIKE $1 || '/%' \
           AND NOT repos.missing AND repos.moved_to IS NULL \
           AND repos.metadata_fetched_at IS NOT NULL",
    )
    .bind(login)
    .fetch_one(pool)
    .await?;
    let repos_tracked: i64 = owned.try_get("repos_tracked")?;
    let total_stars: i64 = owned.try_get("stars")?;
    let total_forks: i64 = owned.try_get("forks")?;
    let repos_analyzed: i64 = owned.try_get("repos_analyzed")?;
    let analyzed_commits: i64 = owned.try_get("analyzed_commits")?;

    let contributions = load_user_contribution_totals(pool, login).await?;
    let visionary_repos = load_visionary_repos(pool, login).await?;

    let languages = load_user_language_bars(pool, &scope).await?;

    let top_rows = sqlx::query(
        "SELECT repos.repo AS repo, \
                COALESCE(GREATEST(repos.star_count, 0), 0)::BIGINT AS stars, \
                COALESCE(GREATEST(repos.forks_count, 0), 0)::BIGINT AS forks, \
                COALESCE(history.total_commits, 0)::BIGINT AS commits, \
                repos.history_complete AS history_complete \
         FROM repos \
         LEFT JOIN repo_history history ON history.repo = repos.repo \
         WHERE repos.repo = ANY($1::text[]) \
         ORDER BY stars DESC, repos.repo ASC LIMIT 8",
    )
    .bind(&scope)
    .fetch_all(pool)
    .await?;
    let mut top_repos: Vec<UserRepoRow> = Vec::with_capacity(top_rows.len());
    // Only repos whose star history is confirmed complete may contribute a
    // sparkline; a partial series would draw a shape that isn't real.
    let mut sparkable: Vec<String> = Vec::new();
    for row in top_rows {
        let repo: String = row.try_get("repo")?;
        if row.try_get::<bool, _>("history_complete")? {
            sparkable.push(repo.clone());
        }
        top_repos.push(UserRepoRow {
            repo,
            stars: row.try_get("stars")?,
            forks: row.try_get("forks")?,
            commits: row.try_get("commits")?,
            commits_recent: 0,
            spark: Vec::new(),
        });
    }
    let sparks = load_repo_sparklines(pool, &sparkable).await?;
    for entry in top_repos.iter_mut() {
        if let Some(spark) = sparks.get(&entry.repo) {
            entry.spark = spark.clone();
        }
    }

    let active_rows = sqlx::query(
        "SELECT days.repo AS repo, SUM(days.commits)::BIGINT AS commits_recent \
         FROM repo_commit_days days \
         WHERE days.repo = ANY($1::text[]) \
           AND days.day >= CURRENT_DATE - $2::INT \
         GROUP BY days.repo \
         HAVING SUM(days.commits) > 0 \
         ORDER BY commits_recent DESC, days.repo ASC LIMIT 8",
    )
    .bind(&scope)
    .bind(PROFILE_ACTIVE_WINDOW_DAYS as i32)
    .fetch_all(pool)
    .await?;
    let active_repos: Vec<UserRepoRow> = active_rows
        .into_iter()
        .map(|row| {
            Ok(UserRepoRow {
                repo: row.try_get("repo")?,
                stars: 0,
                forks: 0,
                commits: 0,
                commits_recent: row.try_get("commits_recent")?,
                spark: Vec::new(),
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;

    let (from, to) = profile_heatmap_window();
    let commit_days = load_user_commit_days(pool, &scope, from, to)
        .await?
        .into_iter()
        .map(|day| UserDay {
            date: day.day,
            value: day.commits,
        })
        .collect();
    let commit_streak = load_user_commit_streak(pool, login, Utc::now().date_naive()).await?;

    // Per owned analyzed repo: how many top non-bot authors it takes to
    // pass half of the authorship. Mirrors `repo_charts::compute_bus_factor`
    // (strictly more than 50%) as a window function so the whole profile
    // costs one query instead of one per repo.
    let bus_sql = format!(
        "WITH owned AS ( \
                 SELECT history.repo FROM repo_history history \
                 WHERE history.repo = ANY($1::text[]) \
                   AND history.last_analyzed_at IS NOT NULL \
             ), ranked AS ( \
                 SELECT author.repo AS repo, \
                        SUM(author.commits) OVER (PARTITION BY author.repo)::BIGINT AS total, \
                        SUM(author.commits) OVER ( \
                            PARTITION BY author.repo \
                            ORDER BY author.commits DESC, author.author_email ASC \
                            ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)::BIGINT AS running, \
                        ROW_NUMBER() OVER ( \
                            PARTITION BY author.repo \
                            ORDER BY author.commits DESC, author.author_email ASC) AS rn \
                 FROM repo_author_stats author \
                 JOIN owned ON owned.repo = author.repo \
                 WHERE author.commits > 0 AND {PROFILE_NON_BOT_AUTHOR} \
             ), bus AS ( \
                 SELECT repo, MIN(rn) AS bus_factor FROM ranked \
                 WHERE running * 2 > total GROUP BY repo \
             ) \
             SELECT COUNT(*) FILTER (WHERE bus_factor <= 1) AS solo, \
                    COUNT(*) AS scored FROM bus"
    );
    let bus = sqlx::query(sqlx::AssertSqlSafe(bus_sql))
        .bind(&scope)
        .bind(PROFILE_BOT_LOGINS)
        .fetch_one(pool)
        .await?;
    let solo_maintained: i64 = bus.try_get("solo")?;
    let scored: i64 = bus.try_get("scored")?;

    Ok(UserStats {
        login: login.to_string(),
        ready: repos_analyzed > 0 || contributions.contributed_repos > 0,
        repos_tracked,
        repos_scanned: scope.len() as i64,
        repos_analyzed,
        total_stars,
        total_forks,
        authored_commits: contributions.authored_commits,
        contributed_repos: contributions.contributed_repos,
        owned_contributed_repos: contributions.owned_repos,
        external_contributed_repos: contributions.external_repos,
        owned_authored_commits: contributions.owned_commits,
        external_authored_commits: contributions.external_commits,
        visionary_repos,
        analyzed_commits,
        since_year: contributions.first_at.map(|t| t.year()),
        solo_maintained,
        shared_maintained: (scored - solo_maintained).max(0),
        languages,
        top_repos,
        active_repos,
        commit_days,
        commit_streak,
    })
}

/// 52 weeks ending today, starting on a Monday — the same window the
/// per-repo commit heatmap uses, so the two read identically.
fn profile_heatmap_window() -> (chrono::NaiveDate, chrono::NaiveDate) {
    let today = Utc::now().date_naive();
    let this_monday = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
    (
        this_monday - chrono::Duration::days((PROFILE_HEATMAP_WEEKS - 1) * 7),
        today,
    )
}

/// Cumulative monthly star totals per repo, for the profile's top-repo
/// sparklines. ONE grouped query over the star-history view for the whole
/// set (repo-leading index scan) instead of a per-repo day-delta load —
/// the profile lists up to eight repos and must not turn into eight full
/// history reads. Callers pass only repos with confirmed-complete
/// history, so a plotted line is never a partial series.
async fn load_repo_sparklines(
    pool: &sqlx::PgPool,
    repos: &[String],
) -> Result<std::collections::HashMap<String, Vec<i64>>, ApiError> {
    if repos.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let rows = sqlx::query(
        "SELECT repo, \
                date_trunc('month', starred_at AT TIME ZONE 'UTC')::date AS month, \
                COUNT(*)::BIGINT AS delta \
         FROM active_repo_star_history \
         WHERE repo = ANY($1::text[]) \
         GROUP BY 1, 2 ORDER BY 1, 2",
    )
    .bind(repos)
    .fetch_all(pool)
    .await?;
    let mut out: std::collections::HashMap<String, Vec<i64>> = std::collections::HashMap::new();
    for row in rows {
        let repo: String = row.try_get("repo")?;
        let delta: i64 = row.try_get("delta")?;
        let series = out.entry(repo).or_default();
        let running = series.last().copied().unwrap_or(0) + delta;
        series.push(running);
    }
    // Keep the tail: a sparkline is about the shape of recent growth.
    for series in out.values_mut() {
        if series.len() > 60 {
            series.drain(..series.len() - 60);
        }
    }
    Ok(out)
}

/// Language totals across a [`ProfileScope`], ordered by total lines
/// (falling back to the file census for language sets tokei reported
/// without line counts). The `language` tie-break keeps rendered bytes
/// deterministic. The scope is already tombstone- and visibility-filtered,
/// so this reads `repo_lines` by slug instead of re-joining `repos`.
async fn load_user_language_bars(
    pool: &sqlx::PgPool,
    repos: &[String],
) -> Result<Vec<UserLanguage>, ApiError> {
    if repos.is_empty() {
        return Ok(Vec::new());
    }
    // Repositories whose breakdown is a file census are excluded when any
    // exact-counted repository exists: summing file counts and line counts
    // into one bar renders a language with thousands of lines next to one
    // with nine files under a single "lines" label.
    let rows = sqlx::query(
        "SELECT lines.language AS language, \
                SUM(lines.files)::BIGINT AS files, \
                SUM(lines.lines_code)::BIGINT AS code, \
                SUM(lines.lines_blank)::BIGINT AS blank, \
                SUM(lines.lines_comment)::BIGINT AS comment \
         FROM repo_lines lines \
         WHERE lines.repo = ANY($1::text[]) \
           AND (lines.lines_exact OR NOT EXISTS ( \
               SELECT 1 FROM repo_lines exact_rows \
               WHERE exact_rows.repo = ANY($1::text[]) AND exact_rows.lines_exact \
           )) \
         GROUP BY lines.language \
         HAVING SUM(lines.lines_code + lines.lines_blank + lines.lines_comment) > 0 \
             OR SUM(lines.files) > 0 \
         ORDER BY CASE WHEN SUM(lines.lines_code + lines.lines_blank + lines.lines_comment) > 0 \
                  THEN SUM(lines.lines_code + lines.lines_blank + lines.lines_comment) \
                  ELSE SUM(lines.files) END DESC, lines.language ASC \
         LIMIT 12",
    )
    .bind(repos)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(UserLanguage {
            language: row.try_get("language")?,
            files: row.try_get("files")?,
            code: row.try_get("code")?,
            blank: row.try_get("blank")?,
            comment: row.try_get("comment")?,
        });
    }
    Ok(out)
}

/// Commit days summed across a [`ProfileScope`]. Bound as a slug array so
/// the read is `(repo, day)` index scans over the bounded set — an
/// owner-prefix scan here reads every daily row of every repository the
/// account owns, which for a large organization is millions of rows per
/// profile view.
async fn load_user_commit_days(
    pool: &sqlx::PgPool,
    repos: &[String],
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Result<Vec<crate::repo_charts::DayCount>, ApiError> {
    if repos.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT days.day AS day, SUM(days.commits)::BIGINT AS commits \
         FROM repo_commit_days days \
         WHERE days.repo = ANY($1::text[]) \
           AND days.day BETWEEN $2 AND $3 \
         GROUP BY days.day ORDER BY days.day ASC",
    )
    .bind(repos)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(crate::repo_charts::DayCount {
            day: row.try_get("day")?,
            commits: row.try_get("commits")?,
        });
    }
    Ok(out)
}

/// Complete active-day history for the profile achievement ladder.
///
/// This is intentionally a Postgres-only read over author/day rows, joined to
/// the already-enriched login in `repo_author_stats`. Repository-wide daily
/// totals cannot prove individual activity and are never used for awards.
/// The database reduces every matching repository/day row to at most one date
/// before Rust applies the pure streak math.
async fn load_user_commit_streak(
    pool: &sqlx::PgPool,
    login: &str,
    today: chrono::NaiveDate,
) -> Result<CommitStreak, ApiError> {
    let rows = sqlx::query(
        "SELECT days.day AS day \
         FROM repo_author_stats author \
         JOIN repo_author_commit_days days \
           ON days.repo = author.repo AND days.author_email = author.author_email \
         JOIN repos public_repo ON public_repo.repo = author.repo \
         WHERE LOWER(author.github_login) = $1 \
           AND days.day <= $2 \
           AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL \
         GROUP BY days.day \
         HAVING SUM(days.commits) > 0 \
         ORDER BY days.day ASC",
    )
    .bind(login)
    .bind(today)
    .fetch_all(pool)
    .await?;
    let active_days = rows
        .into_iter()
        .map(|row| row.try_get::<chrono::NaiveDate, _>("day"))
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(summarize_commit_streak(active_days, today))
}

/// Cache/render revision for the profile charts: the number of analyzed
/// owned repos, the newest analysis timestamp, and the analyzed commit
/// total. Any completed analysis pass moves at least one of the three, so
/// a stale chart can never outlive the data it was rendered from.
/// `None` means nothing has been analyzed yet → pending placeholder.
pub(crate) async fn user_stat_revision(
    pool: &sqlx::PgPool,
    login: &str,
) -> Result<Option<String>, ApiError> {
    let row = sqlx::query(
        "SELECT COUNT(*) AS analyzed, \
                COALESCE(EXTRACT(EPOCH FROM MAX(history.last_analyzed_at)), 0)::BIGINT AS at, \
                COALESCE(SUM(history.total_commits), 0)::BIGINT AS commits \
         FROM repos \
         JOIN repo_history history ON history.repo = repos.repo \
         WHERE repos.repo LIKE $1 || '/%' \
           AND NOT repos.missing AND repos.moved_to IS NULL \
           AND repos.metadata_fetched_at IS NOT NULL \
           AND history.last_analyzed_at IS NOT NULL",
    )
    .bind(login)
    .fetch_one(pool)
    .await?;
    let analyzed: i64 = row.try_get("analyzed")?;
    let contributions = sqlx::query(
        "WITH authored AS ( \
             SELECT author.repo, SUM(author.commits)::BIGINT AS commits, \
                    MIN(author.first_commit_at) AS first_at \
             FROM repo_author_stats author \
             JOIN repos public_repo ON public_repo.repo = author.repo \
             WHERE LOWER(author.github_login) = $1 \
               AND public_repo.missing = FALSE \
               AND public_repo.metadata_fetched_at IS NOT NULL \
             GROUP BY author.repo \
         ) \
         SELECT COUNT(*) AS repos, \
                COALESCE(SUM(authored.commits), 0)::BIGINT AS commits, \
                COALESCE(SUM(GREATEST(public_repo.star_count, 0)), 0)::BIGINT AS stars, \
                COUNT(*) FILTER (WHERE public_repo.history_complete) AS complete_histories, \
                COALESCE(SUM(EXTRACT(EPOCH FROM authored.first_at)), 0)::BIGINT AS first_at \
         FROM authored \
         JOIN repos public_repo ON public_repo.repo = authored.repo",
    )
    .bind(login)
    .fetch_one(pool)
    .await?;
    let contributed_repos: i64 = contributions.try_get("repos")?;
    if analyzed <= 0 && contributed_repos <= 0 {
        return Ok(None);
    }
    let at: i64 = row.try_get("at")?;
    let commits: i64 = row.try_get("commits")?;
    let authored_commits: i64 = contributions.try_get("commits")?;
    let contribution_stars: i64 = contributions.try_get("stars")?;
    let complete_histories: i64 = contributions.try_get("complete_histories")?;
    let contribution_first_at: i64 = contributions.try_get("first_at")?;
    Ok(Some(format!(
        "n{analyzed}:t{at}:c{commits}:x{contributed_repos}:a{authored_commits}:\
         s{contribution_stars}:h{complete_histories}:f{contribution_first_at}"
    )))
}

/// `GET /api/users/:login/stats.json` — the profile report's data source.
/// Postgres only; the shape mirrors the per-repo `stats.json` contract
/// (an explicit `ready` flag rather than partial data dressed as final).
async fn user_stats_json(
    State(state): State<ApiState>,
    Path(login): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    if !cards::is_valid_login(&login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let login = login.to_ascii_lowercase();
    let key = format!("user-stats:{login}");
    let (json, retry_after) = single_flight_analyze(&state.analyze_cache, key, async {
        let stats = load_user_stats(state.analyzer.cache.db(), &login).await?;
        let json = serde_json::to_string(&stats)?;
        Ok((json, (!stats.ready).then_some(PAGE_RETRY_SECS)))
    })
    .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        analyze_cache_control(retry_after.is_some()),
    );
    Ok((headers, json))
}

/// Embeddable profile charts. Deliberately a small, fixed set: each one
/// reuses a per-repo renderer over the owner-scoped aggregate, so a
/// profile asset and a repo asset are the same visual language.
#[derive(Clone, Copy, PartialEq, Eq)]
enum UserStatKind {
    /// Aggregated commit heatmap across owned repos.
    CommitActivity,
    /// Monthly commit volume across owned repos.
    CommitTrend,
    /// Language footprint across owned repos.
    Languages,
    /// Authored work split between owned and outside projects.
    Contributions,
    /// Owned repositories as blocks, by stars.
    Repositories,
    /// The curve of a project that grew after this person joined it.
    Early,
}

impl UserStatKind {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "commit-activity" => Some(Self::CommitActivity),
            "commit-trend" => Some(Self::CommitTrend),
            "languages" => Some(Self::Languages),
            "contributions" => Some(Self::Contributions),
            "repositories" => Some(Self::Repositories),
            "early" => Some(Self::Early),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::CommitActivity => "commit-activity",
            Self::CommitTrend => "commit-trend",
            Self::Languages => "languages",
            Self::Contributions => "contributions",
            Self::Repositories => "repositories",
            Self::Early => "early",
        }
    }
}

#[derive(Clone, Copy)]
enum UserStatFormat {
    Svg,
    Raster(crate::raster::RasterFormat),
    Gif,
}

/// `{name}.{svg|gif|png|webp}` — the profile mirror of the per-repo stat
/// dispatcher. Every raster format shares the process-wide encode cap.
fn parse_user_stat_filename(s: &str) -> Option<(UserStatKind, UserStatFormat)> {
    let (name, ext) = s.rsplit_once('.')?;
    let format = match ext {
        "svg" => UserStatFormat::Svg,
        "gif" => UserStatFormat::Gif,
        "png" => UserStatFormat::Raster(crate::raster::RasterFormat::Png),
        "webp" => UserStatFormat::Raster(crate::raster::RasterFormat::Webp),
        _ => return None,
    };
    Some((UserStatKind::parse(name)?, format))
}

/// A person's repositories as cubes, or `None` when no repository has a star.
///
/// It also stands in for a chart of recent commits that has none to show: these
/// images replace broken ones in READMEs, and an empty sheet replaces nothing.
async fn user_blocks(
    pool: &sqlx::PgPool,
    scope: &[String],
    label: &str,
    theme: &crate::theme::Theme,
) -> Result<Option<String>, ApiError> {
    let repos: Vec<(String, i64)> = sqlx::query_as(
        "SELECT repo, star_count::BIGINT FROM repos \
         WHERE repo = ANY($1::text[]) AND star_count > 0",
    )
    .bind(scope)
    .fetch_all(pool)
    .await?;
    Ok((!repos.is_empty()).then(|| crate::solids::repositories(label, &repos, theme)))
}

async fn render_user_stat_svg(
    state: &ApiState,
    login: &str,
    kind: UserStatKind,
    theme: &crate::theme::Theme,
) -> Result<String, ApiError> {
    let pool = &state.analyzer.cache.db().pool;
    let label = format!("@{login}");
    let scope = load_profile_scope(pool, login).await?;
    Ok(match kind {
        UserStatKind::CommitActivity => {
            let (from, to) = profile_heatmap_window();
            let days = load_user_commit_days(pool, &scope, from, to).await?;
            if days.is_empty()
                && let Some(blocks) = user_blocks(pool, &scope, &label, theme).await?
            {
                return Ok(blocks);
            }
            crate::skyline::render(
                &crate::skyline::Skyline {
                    subject: &label,
                    measure: "commits in the last 52 weeks",
                    start: from,
                    end: to,
                    days: &days,
                    // A profile spans many repositories with different
                    // analysis windows, so there is no single day before which
                    // nothing was observed.
                    analyzed_from: None,
                },
                theme,
            )
        }
        UserStatKind::CommitTrend => {
            // Bounded to the same window every other reader of this table
            // uses. It was `2005-01-01 ..= today`, which is "all of git" — the
            // range predicate stopped narrowing anything, so this variant read
            // every stored day for all `PROFILE_MAX_REPOS` repos while the
            // heatmap beside it read one year. It is reachable unauthenticated
            // on an image route, which made the most expensive shape of this
            // query the easiest one for a stranger to trigger.
            //
            // A monthly trend over 52 weeks is also what the chart actually
            // renders; the extra decades were never plotted.
            let (trend_start, trend_end) = profile_heatmap_window();
            let days = load_user_commit_days(pool, &scope, trend_start, trend_end).await?;
            if days.is_empty()
                && let Some(blocks) = user_blocks(pool, &scope, &label, theme).await?
            {
                return Ok(blocks);
            }
            crate::solids::commit_trend(&label, &days, theme)
        }
        UserStatKind::Languages => {
            let rows = load_user_language_bars(pool, &scope).await?;
            let bars: Vec<crate::repo_charts::LanguageBar> =
                written_languages(rows, |row| &row.language)
                    .into_iter()
                    .map(|row| crate::repo_charts::LanguageBar {
                        language: row.language,
                        files: row.files,
                        lines_code: row.code,
                        lines_blank: row.blank,
                        lines_comment: row.comment,
                    })
                    .collect();
            crate::solids::languages(&label, &bars, theme)
        }
        UserStatKind::Repositories => match user_blocks(pool, &scope, &label, theme).await? {
            Some(blocks) => blocks,
            None => crate::solids::repositories(&label, &[], theme),
        },
        UserStatKind::Early => crate::people::early_svg(state, login, theme).await?,
        UserStatKind::Contributions => {
            let totals = load_user_contribution_totals(pool, login).await?;
            let visionary_count = load_visionary_repos(pool, login).await?.len() as i64;
            crate::solids::contribution_profile(
                &label,
                &crate::repo_charts::ContributionProfile {
                    owned_repos: totals.owned_repos,
                    external_repos: totals.external_repos,
                    owned_commits: totals.owned_commits,
                    external_commits: totals.external_commits,
                    visionary_count,
                },
                theme,
            )
        }
    })
}

async fn user_stat_dispatcher(
    State(state): State<ApiState>,
    Path((login, filename)): Path<(String, String)>,
    Query(q): Query<UserStatQuery>,
    request_headers: HeaderMap,
) -> Result<axum::response::Response, ApiError> {
    if !cards::is_valid_login(&login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let Some((kind, format)) = parse_user_stat_filename(&filename) else {
        return Err(ApiError::bad_request("unknown chart or format"));
    };
    let login = login.to_ascii_lowercase();
    let theme = theme_for(q.theme.as_deref());
    let theme_key = if theme.dark { "dark" } else { "light" };

    let Some(revision) = user_stat_revision(&state.analyzer.cache.db().pool, &login).await? else {
        // Nothing analyzed yet — short TTL, never memoized, so the embed
        // heals as soon as the durable queue lands the first pass.
        let mut svg = cards::render_user_pending_card(&login, theme);
        if q.in_app() {
            svg = crate::brand::without_embed_footer(svg);
        }
        return Ok(match format {
            UserStatFormat::Svg => user_stat_svg_response(&request_headers, svg, true, !q.in_app()),
            UserStatFormat::Raster(format) => {
                let bytes = rasterize_limited(svg, format, RASTER_SCALE).await?;
                card_raster_response(&request_headers, format, std::sync::Arc::new(bytes), true)
            }
            UserStatFormat::Gif => {
                let encoded = with_raster_permit(move || {
                    crate::animated_gif::encode_media_gif(&svg, theme.bg)
                })
                .await?
                .map_err(ApiError::from)?;
                gif_media_response(
                    &request_headers,
                    std::sync::Arc::new(encoded.bytes),
                    true,
                    &format!(
                        "{login}-{}-{}.gif",
                        kind.key(),
                        if theme.dark { "dark" } else { "light" }
                    ),
                )?
            }
        });
    };

    let key = format!(
        "user-stat:{}:{login}|{theme_key}|rev:{revision}|{RENDER_REVISION}",
        kind.key(),
    );
    let svg = single_flight(&state.stat_svg_cache, key.clone(), async {
        render_user_stat_svg(&state, &login, kind, theme).await
    })
    .await?;
    // README assets are static by default; SMIL only on an explicit opt-in.
    let mut svg = if q.animate == Some(1) {
        svg
    } else {
        crate::raster::freeze_svg_animations(&svg)
    };
    if q.in_app() {
        svg = crate::brand::without_embed_footer(svg);
    }

    let format = match format {
        UserStatFormat::Svg => {
            if q.ground == Some(1) {
                svg = crate::brand::with_ground(svg, theme);
            }
            return Ok(user_stat_svg_response(
                &request_headers,
                svg,
                false,
                !q.in_app(),
            ));
        }
        UserStatFormat::Gif => {
            let gif_key = format!(
                "{key}|gif|svg:{}|{}",
                svg_digest(&svg),
                if q.in_app() { "app" } else { "embed" }
            );
            let (bytes, short_ttl) = single_flight_gif(&state.raster_cache, gif_key, async move {
                let encoded = with_raster_permit(move || {
                    crate::animated_gif::encode_media_gif(&svg, theme.bg)
                })
                .await?
                .map_err(ApiError::from)?;
                Ok(std::sync::Arc::new(encoded.bytes))
            })
            .await?;
            return gif_media_response(
                &request_headers,
                bytes,
                short_ttl,
                &format!(
                    "{login}-{}-{}.gif",
                    kind.key(),
                    if theme.dark { "dark" } else { "light" }
                ),
            );
        }
        UserStatFormat::Raster(format) => format,
    };
    let raster_key = format!(
        "{key}|{}|{}",
        raster_fmt_key(format),
        if q.in_app() { "app" } else { "embed" }
    );
    if let Some(cached) = state.raster_cache.get(&raster_key).await {
        return Ok(card_raster_response(
            &request_headers,
            format,
            cached,
            false,
        ));
    }
    let bytes = std::sync::Arc::new(rasterize_limited(svg, format, RASTER_SCALE).await?);
    state.raster_cache.insert(raster_key, bytes.clone()).await;
    Ok(card_raster_response(&request_headers, format, bytes, false))
}

#[derive(Debug, Deserialize)]
struct UserStatQuery {
    theme: Option<String>,
    animate: Option<u8>,
    /// See [`crate::brand::with_ground`].
    ground: Option<u8>,
    /// `context=app` — rendered inside gitdebt's own UI, where the embed
    /// attribution footer is redundant chrome. Same explicit opt-in as
    /// the per-repo stat charts; README embeds keep the footer.
    context: Option<String>,
}

impl UserStatQuery {
    fn in_app(&self) -> bool {
        self.context.as_deref() == Some("app")
    }
}

fn user_stat_svg_response(
    request_headers: &HeaderMap,
    svg: String,
    short_ttl: bool,
    branded: bool,
) -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    let body = if branded {
        crate::brand::with_site_link(svg)
    } else {
        svg
    };
    conditional_media_response(request_headers, headers, body.into_bytes())
}

pub(crate) fn gif_media_response(
    request_headers: &HeaderMap,
    bytes: std::sync::Arc<Vec<u8>>,
    short_ttl: bool,
    filename: &str,
) -> Result<axum::response::Response, ApiError> {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("inline; filename=\"{filename}\""))
            .map_err(|_| ApiError::bad_request("invalid media filename"))?,
    );
    Ok(conditional_media_response(
        request_headers,
        headers,
        (*bytes).clone(),
    ))
}

/// Render-or-fetch the aggregate star chart for a login: the summed series
/// as ONE line through the same renderer, params (`theme`/`type`/`log`),
/// and `from`/`to`/`rebase` range filters as the single-repo chart.
/// Memoized in `svg_cache` under `user:`-prefixed keys — EXCEPT the
/// pending/empty aggregate, which for a login is the common cold state by
/// construction (all top repos still on the star-fetch queue). Those
/// renders come back `short_ttl` and are never inserted into the 24h
/// caches, the same self-healing policy as the pending stat cards, so a
/// first view can't pin a blank chart for a day.
async fn ensure_user_chart_svg(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<RenderedCard, ApiError> {
    if !aggregate::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let spec = q.range_spec()?;
    let login = login.to_ascii_lowercase();
    let theme_key = if theme.dark { "dark" } else { "light" };
    let key = format!(
        "user:{login}|{theme_key}|{}|{}|{}",
        q.opts_key(),
        spec.key(),
        user_data_revision(state, &login).await?
    );
    if let Some(cached) = state.svg_cache.get(&key).await {
        return Ok(RenderedCard {
            svg: cached,
            short_ttl: false,
        });
    }
    let agg = build_user_aggregate(state, &login).await?;
    let series = export::filter_points(&agg.series, &spec);
    let pending = agg.repos_included == 0 || series.is_empty();
    let svg = render_svg(
        &series,
        &ChartConfig {
            repo: login,
            ..ChartConfig::default()
        },
        theme,
        &q.opts(),
    );
    if pending {
        // Aggregate still filling (or the window is empty): short TTL,
        // no 24h memo — the `user_agg_cache` above already absorbs the
        // expensive part of a re-render.
        return Ok(RenderedCard {
            svg,
            short_ttl: true,
        });
    }
    state.svg_cache.insert(key, svg.clone()).await;
    Ok(RenderedCard {
        svg,
        short_ttl: false,
    })
}

/// Two-level memoization like the repo chart rasters: the SVG cache
/// absorbs the aggregate build, the raster cache the per-format encode.
/// Pending/empty charts skip the raster cache too (`short_ttl`), same as
/// the card rasters.
async fn ensure_user_chart_raster(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !aggregate::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let spec = q.range_spec()?;
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    let key = format!(
        "user:{}|{theme_key}|{}|{}|{}|{fmt_key}",
        login.to_ascii_lowercase(),
        q.opts_key(),
        spec.key(),
        user_data_revision(state, &login.to_ascii_lowercase()).await?
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    let card = ensure_user_chart_svg(state, login, theme, q).await?;
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

async fn user_chart(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_user_chart_svg(&state, &login, theme, &q).await?;
    Ok(card_svg_response(&request_headers, q.finish(card, theme)))
}

async fn user_chart_png(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_chart_raster(&state, &login, theme, &q, crate::raster::RasterFormat::Png)
            .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn user_chart_webp(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_chart_raster(&state, &login, theme, &q, crate::raster::RasterFormat::Webp)
            .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

/// Real README motion for aggregate profile star history. This is the same
/// bounded wave encoder and exact chart geometry as repository GIFs, fed by
/// the Postgres-only summed series.
async fn user_chart_gif(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if !aggregate::is_valid_login(&login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    q.gif_motion()?;
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_user_chart_gif(&state, &login, theme, &q).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    let filename = format!(
        "inline; filename=\"{}-star-history-{}.gif\"",
        login.to_ascii_lowercase(),
        if theme.dark { "dark" } else { "light" }
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&filename).map_err(|_| ApiError::bad_request("invalid login"))?,
    );
    Ok(conditional_media_response(
        &request_headers,
        headers,
        (*bytes).clone(),
    ))
}

async fn ensure_user_chart_gif(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let motion = q.gif_motion()?;
    let spec = q.range_spec()?;
    let login = login.to_ascii_lowercase();
    let aggregate = build_user_aggregate(state, &login).await?;
    let series = export::filter_points(&aggregate.series, &spec);
    let complete = aggregate.repos_pending == 0 && !series.is_empty();
    let revision = crate::animated_gif::data_revision(&series);
    let theme_key = if theme.dark { "dark" } else { "light" };
    let completeness_key = if complete { "complete" } else { "pending" };
    let key = format!(
        "user-chart-gif:{login}|{theme_key}|{}|{}|motion:{motion}|rev:{revision}|{completeness_key}|{RENDER_REVISION}",
        q.series_opts_key(),
        spec.key(),
    );
    let cfg = ChartConfig {
        repo: login.clone(),
        ..ChartConfig::default()
    };
    let mut opts = q.opts();
    opts.animate = false;
    let theme = *theme;
    let seed = crate::animated_gif::fnv1a(&format!("user:{login}"));
    single_flight_gif(&state.raster_cache, key, async move {
        let encoded = with_raster_permit(move || {
            if motion == crate::animated_gif::MOTION_DRAW {
                crate::animated_gif::encode_draw(&series, &cfg, &theme, &opts)
            } else {
                crate::animated_gif::encode_wave(&series, &cfg, &theme, &opts, seed)
            }
        })
        .await?
        .map_err(ApiError::from)?;
        let bytes = std::sync::Arc::new(encoded.bytes);
        if complete {
            Ok(bytes)
        } else {
            Err(GifMiss::Pending(bytes))
        }
    })
    .await
}

// Browser extension

/// Request body for `POST /api/ext/ping`. `stars` is the client-observed
/// star count scraped from the GitHub page — an **untrusted hint** used
/// only to decide whether the cached set looks stale enough to refresh. It
/// is NEVER persisted as a star count.
///
/// `stars` is `Option`, not a defaulted `i64`: when the extension can't
/// read the count off the DOM it OMITS the field, and an omitted count
/// must fall back to age-based freshness only. Coercing a missing field to
/// `0` (the old `#[serde(default)]` behavior) would read as maximum drift
/// and force-refetch every fresh repo — exactly what omitting it avoids.
#[derive(Debug, Deserialize)]
struct PingBody {
    owner: String,
    repo: String,
    stars: Option<i64>,
}

/// Cache age past which a complete repo is considered stale and worth a
/// refresh ping. The extension pings every repository page its users open, so
/// this is the long background TTL; a real count change still triggers a
/// re-read sooner through [`ping_count_drifted`].
const PING_STALE_TTL: chrono::Duration = crate::analyzer::EMBED_REFRESH_TTL;

/// True when the client-reported star count diverges from the cached
/// count by more than `max(50, 2% of cached)` — the "stale by count"
/// signal. Pure so it's the single source of truth for both the `stale`
/// flag and the enqueue decision.
fn ping_count_drifted(cached_stars: i64, reported_stars: i64) -> bool {
    let drift = (reported_stars - cached_stars).unsigned_abs();
    let threshold = std::cmp::max(50, cached_stars.unsigned_abs() * 2 / 100);
    drift > threshold
}

/// Decide whether a ping should enqueue a fetch, given the cache state.
/// Pure so the threshold is unit-testable. `cached_stars` is `None` when
/// the repo has no complete cached set; `reported_stars` is `None` when the
/// client couldn't read the count and omitted it.
///
///   * unknown (no complete cache) → always enqueue (cold).
///   * known but cache older than the TTL → enqueue (stale by age).
///   * known and fresh, but the count drifted past the threshold →
///     enqueue (stale by count).
///   * known, fresh, and no count reported → do NOT enqueue (an omitted
///     count relies on age-based freshness only, never a coerced 0=drift).
fn ping_should_enqueue(
    cached_stars: Option<i64>,
    reported_stars: Option<i64>,
    fresh: bool,
) -> bool {
    let Some(cached) = cached_stars else {
        return true; // unknown → cold fetch
    };
    if !fresh {
        return true; // stale by age
    }
    // Fresh: only a real, drifted count justifies a refetch. A missing
    // count (None) means "unknown" — not "0" — so we skip count-based
    // enqueue entirely.
    reported_stars.is_some_and(|r| ping_count_drifted(cached, r))
}

async fn ext_ping(
    State(state): State<ApiState>,
    Json(body): Json<PingBody>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&body.owner) || !is_valid_slug(&body.repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let repo_full = format!(
        "{}/{}",
        body.owner.to_ascii_lowercase(),
        body.repo.to_ascii_lowercase()
    );
    let cache = &state.analyzer.cache;

    // Tombstone short-circuit: a repo GitHub already 404'd is never
    // re-enqueued (budget drain). Report it plainly and return — don't even
    // record a view (a dead repo shouldn't accrue priority).
    if cache.repo_is_missing(&repo_full).await.unwrap_or(false) {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return Ok((
            headers,
            Json(serde_json::json!({
                "ok": true,
                "known": false,
                "stale": false,
                "enqueued": false,
                "not_found": true,
            })),
        ));
    }

    let summary = cache.get_repo_summary(&repo_full).await.ok().flatten();
    let known = summary.as_ref().is_some_and(|value| {
        value.stargazers_complete && !value.missing && value.metadata_fetched_at.is_some()
    });
    // Only a recent GitHub star history is fresh. A frozen stargazer-list
    // snapshot or an archive series is never fresh, so a ping on one offers it
    // to the worker, which moves it onto GitHub's star history.
    let fresh = summary
        .as_ref()
        .is_some_and(|value| value.stargazers_fresh_within(PING_STALE_TTL));
    let cached_stars = known
        .then(|| summary.as_ref().and_then(|value| value.star_count))
        .flatten();
    // `stale` here means "we have it but it's worth refreshing" — by age
    // or by the count drifting past the threshold. Unknown is reported via
    // `known: false`, not `stale`.
    let count_drifted = match (cached_stars, body.stars) {
        (Some(c), Some(r)) => ping_count_drifted(c, r),
        // No reported count → no count-based drift (age-only freshness).
        _ => false,
    };
    let stale = known && (!fresh || count_drifted);

    let enqueued = ping_should_enqueue(cached_stars, body.stars, fresh);
    if enqueued {
        // The worker decides full-vs-incremental from the cache state; we
        // just enqueue (idempotent dedup in the queue). The client's
        // reported `stars` is NEVER written.
        crate::analyzer::enqueue_fetch(&state.analyzer, &repo_full).await;
    }

    // Popularity bump, fully off the latency path: spawn it so a slow
    // write never delays the (tiny) ping response.
    let cache_for_view = cache.clone();
    let repo_for_view = repo_full.clone();
    tokio::spawn(async move {
        if let Err(e) = cache_for_view.record_repo_view(&repo_for_view).await {
            tracing::debug!(repo = %repo_for_view, error = %e, "record_repo_view failed");
        }
    });

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    // Don't cache a POST response.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok((
        headers,
        Json(serde_json::json!({
            "ok": true,
            "known": known,
            "stale": stale,
            "enqueued": enqueued,
        })),
    ))
}

/// Query params for the chart endpoints. `theme=light|dark` picks the
/// baked palette; `type=date|timeline` picks the x-axis alignment;
/// `log=1` log-scales the y-axis. `repos` is the comma-separated slug
/// list for the multi-repo overlay endpoints. `from`/`to`
/// (`YYYY-MM-DD`, inclusive) window the series pre-render — the left
/// edge keeps the true running total unless `rebase=1` rebases it to
/// the window start. `animate=1` is an explicit SVG-only on-site reveal;
/// the default is static. `motion=wave|draw` picks the single-repo GIF
/// preset (the GIF route defaults to the looping `wave`); on the comparison
/// GIF, `motion=race` plays the overlay as a star race and its absence keeps
/// the one still frame. `download=1` asks the comparison GIF to be saved
/// rather than shown.
#[derive(Debug, Default, Clone, Deserialize)]
struct ChartQuery {
    theme: Option<String>,
    #[serde(rename = "type")]
    type_: Option<String>,
    log: Option<String>,
    repos: Option<String>,
    from: Option<String>,
    to: Option<String>,
    rebase: Option<String>,
    animate: Option<String>,
    motion: Option<String>,
    download: Option<String>,
    /// `ground=1` paints the sheet's own background. See
    /// [`crate::brand::with_ground`].
    ground: Option<String>,
    /// `pen=robot` puts the gitdebt robot on the pen of one star history. Any
    /// other value is the plain pen.
    pen: Option<String>,
}

impl ChartQuery {
    /// The SVG as this request asked for it. Applied after the render cache,
    /// so one cached sheet serves both forms.
    fn finish(&self, mut card: RenderedCard, theme: &crate::theme::Theme) -> RenderedCard {
        if flag_on(self.ground.as_deref()) {
            card.svg = crate::brand::with_ground(card.svg, theme);
        }
        card
    }

    fn opts(&self) -> ChartOpts {
        ChartOpts {
            axis: TimeAxis::parse(self.type_.as_deref()),
            log_y: matches!(self.log.as_deref(), Some("1") | Some("true")),
            animate: flag_on(self.animate.as_deref()),
            rider: self
                .pen
                .as_deref()
                .is_some_and(|pen| pen.eq_ignore_ascii_case("robot")),
        }
    }
    /// Parsed + validated date-range spec. 400 on invalid dates or
    /// `from > to`.
    fn range_spec(&self) -> Result<RangeSpec, ApiError> {
        parse_range_spec(
            self.from.as_deref(),
            self.to.as_deref(),
            self.rebase.as_deref(),
        )
    }
    /// Stable key fragment for series geometry. GIFs use this fragment so
    /// the SVG-only `animate` option cannot alter their output/cache key.
    fn series_opts_key(&self) -> String {
        let axis = match TimeAxis::parse(self.type_.as_deref()) {
            TimeAxis::Date => "date",
            TimeAxis::Timeline => "timeline",
        };
        let opts = self.opts();
        let log = if opts.log_y { "log" } else { "lin" };
        let pen = if opts.rider { ":robot" } else { "" };
        format!("{axis}:{log}{pen}")
    }
    /// SVG/raster cache fragment, including the explicit animation choice
    /// and the render revision (a renderer redesign must never serve a
    /// stale look under an unchanged data key).
    fn opts_key(&self) -> String {
        let animate = if self.opts().animate {
            "anim"
        } else {
            "static"
        };
        format!("{}:{animate}|{RENDER_REVISION}", self.series_opts_key())
    }
    /// GIF motion preset. Absent → the looping `wave` default; `draw`
    /// stays supported (play-once reveal); anything else is a 400.
    fn gif_motion(&self) -> Result<&'static str, ApiError> {
        match self.motion.as_deref().map(str::trim) {
            None => Ok(crate::animated_gif::MOTION_WAVE),
            Some(value) if value.eq_ignore_ascii_case(crate::animated_gif::MOTION_WAVE) => {
                Ok(crate::animated_gif::MOTION_WAVE)
            }
            Some(value) if value.eq_ignore_ascii_case(crate::animated_gif::MOTION_DRAW) => {
                Ok(crate::animated_gif::MOTION_DRAW)
            }
            _ => Err(ApiError::bad_request(
                "chart.gif supports motion=wave (default) or motion=draw",
            )),
        }
    }
    /// Whether the comparison GIF plays the star race: only when `race` is
    /// asked for by name. Any other value, or none, keeps the one still frame
    /// the overlay always served, because README embeds already in the wild
    /// pass values this route used to ignore and must keep rendering.
    fn overlay_gif_races(&self) -> bool {
        self.motion
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| value.eq_ignore_ascii_case(crate::animated_gif::MOTION_RACE))
    }
}

async fn chart(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_chart_svg(&state, &owner, &repo, theme, &q).await?;
    Ok(card_svg_response(&request_headers, q.finish(card, theme)))
}

async fn chart_png(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_chart_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Png,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn chart_webp(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_chart_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Webp,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

/// Actual README animation. Reads only complete cached Postgres stargazer
/// timestamps. Defaults to the continuously-looping `wave` preset;
/// `motion=draw` keeps the play-once reveal.
async fn chart_gif(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    q.gif_motion()?;
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_chart_gif(&state, &owner, &repo, theme, &q).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    let filename = format!(
        "inline; filename=\"{}-{}-chart-{}.gif\"",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase(),
        if theme.dark { "dark" } else { "light" }
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&filename)
            .map_err(|_| ApiError::bad_request("invalid owner/repo"))?,
    );
    Ok(conditional_media_response(
        &request_headers,
        headers,
        (*bytes).clone(),
    ))
}

async fn ensure_chart_gif(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let motion = q.gif_motion()?;
    let spec = q.range_spec()?;
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let repo_full = format!("{owner}/{repo}");
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    if summary.as_ref().is_some_and(|s| s.missing) {
        return Err(ApiError::not_found("repo not found"));
    }

    // Deliberately bypass `analyzer::star_series`: that helper may enqueue
    // acquisition. Animated embeds are a pure cached-data read and never
    // spend GitHub budget.
    let arrivals = state
        .analyzer
        .cache
        .get_repo_star_series(&repo_full)
        .await?;
    let complete = arrivals.is_some();
    let full = arrivals.unwrap_or_default();
    let series = export::filter_points(&full, &spec);
    let revision = crate::animated_gif::data_revision(&series);
    let theme_key = if theme.dark { "dark" } else { "light" };
    // Completeness is part of the key: pending (incomplete-data) encodes
    // ride the short-TTL policy and must never be answered by a complete
    // cached body (or vice versa), even when the two would render the
    // same series bytes.
    let completeness_key = if complete { "complete" } else { "pending" };
    let key = format!(
        "chart-gif:{repo_full}|{theme_key}|{}|{}|motion:{motion}|rev:{revision}|{completeness_key}|{RENDER_REVISION}",
        q.series_opts_key(),
        spec.key(),
    );

    let cfg = ChartConfig {
        repo: repo_full,
        metric_label: if summary.as_ref().is_some_and(|value| {
            value.history_source.as_deref() == Some(crate::cache::HISTORY_SOURCE_ARCHIVE)
        }) {
            "public star actions"
        } else {
            "stars"
        }
        .to_string(),
        ..ChartConfig::default()
    };
    let mut opts = q.opts();
    opts.animate = false;
    let theme = *theme;
    let seed = crate::animated_gif::fnv1a(&cfg.repo);
    // Single-flight over the raster cache: concurrent misses for the same
    // key coalesce onto ONE encode, and the encode itself runs under a
    // raster permit — a wave GIF rasterizes 14 frames, the most expensive
    // render in the process, so it must queue at the same choke point as
    // every other raster path instead of fanning out on the blocking pool.
    single_flight_gif(&state.raster_cache, key, async move {
        let encoded = with_raster_permit(move || {
            if motion == crate::animated_gif::MOTION_DRAW {
                crate::animated_gif::encode_draw(&series, &cfg, &theme, &opts)
            } else {
                crate::animated_gif::encode_wave(&series, &cfg, &theme, &opts, seed)
            }
        })
        .await?
        .map_err(ApiError::from)?;
        debug_assert_eq!(
            encoded.frame_count,
            if motion == crate::animated_gif::MOTION_DRAW {
                crate::animated_gif::FRAME_COUNT
            } else {
                crate::animated_gif::WAVE_FRAME_COUNT
            },
            "encoder contract"
        );
        debug_assert!(encoded.width > 0 && encoded.height > 0);
        let bytes = std::sync::Arc::new(encoded.bytes);
        if complete {
            Ok(bytes)
        } else {
            // Incomplete cached stargazers: serve the frame short-TTL and
            // never pin it in the 24h raster cache (self-heals once the
            // star queue lands).
            Err(GifMiss::Pending(bytes))
        }
    })
    .await
}

/// Data version of a repository's star history, folded into every media memo
/// key that plots it.
///
/// The render caches are TTL-only — nothing invalidates them, and the Redis
/// invalidation bus reaches only the analyze/aggregate JSON caches — so a key
/// that does not depend on the data pins a README embed at whatever the
/// series looked like when it was first rendered. Each of these components
/// moves in the same transaction that writes new stars or refreshes
/// metadata, and none of them moves while the data is unchanged, so quiet
/// repositories keep their memo.
fn star_data_revision(summary: Option<&crate::cache::RepoSummary>) -> String {
    match summary {
        Some(summary) => format!(
            "d:{}:{}:{}",
            summary
                .stargazers_fetched_at
                .map(|value| value.timestamp_millis())
                .unwrap_or(0),
            summary.history_observed_count.unwrap_or(-1),
            summary.star_count.unwrap_or(-1),
        ),
        None => "d:cold".to_string(),
    }
}

/// Which physical history a repository's series comes from. Part of the memo
/// key because it also selects the rendered metric label.
///
/// Every source is distinguished here even though only the archive one
/// changes the label: a repository that moves from `spliced` to `daily` gets
/// a different curve under the same slug, and a shared key would serve the
/// pre-move render until the rest of the key happened to move.
///
/// A spliced chart is deliberately still labelled "stars", not "public star
/// actions": most of that curve IS an exact stargazer count, and only its tail
/// is activity. Its approximateness is stated in provenance, which can say
/// where the boundary is — an axis label cannot.
fn history_source_key(summary: Option<&crate::cache::RepoSummary>) -> &'static str {
    match summary.and_then(|value| value.history_source.as_deref()) {
        Some(crate::cache::HISTORY_SOURCE_DAILY) => "daily",
        Some(crate::cache::HISTORY_SOURCE_ARCHIVE) => "archive",
        Some(crate::cache::HISTORY_SOURCE_SPLICED) => "spliced",
        _ => "github",
    }
}

/// What an image says when it has no curve to draw: why there is none.
fn nothing_to_draw(summary: Option<&crate::cache::RepoSummary>) -> &'static str {
    match summary {
        Some(summary) if summary.missing => crate::chart::NOT_PUBLIC,
        Some(summary) if summary.stargazers_complete => crate::chart::NO_STARS,
        _ => crate::chart::READING,
    }
}

/// Render-or-fetch the single-repo star-history SVG. Memoized in
/// `svg_cache` keyed by repo + theme + axis/log + date-range + the star data
/// revision so the raster handlers don't have to re-walk the analyze
/// pipeline and no variant can outlive its data.
async fn ensure_chart_svg(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<RenderedCard, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let spec = q.range_spec()?;
    let theme_key = if theme.dark { "dark" } else { "light" };
    // Lowercase the slug in both the memo key and the rendered label so
    // `Owner/Repo` and `owner/repo` share ONE render (and one series load)
    // and produce identical bytes.
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let repo_full = format!("{owner}/{repo}");
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    let archive_activity = summary.as_ref().is_some_and(|value| {
        value.history_source.as_deref() == Some(crate::cache::HISTORY_SOURCE_ARCHIVE)
    });
    let source_key = history_source_key(summary.as_ref());
    let key = format!(
        "{repo_full}|{theme_key}|{source_key}|{}|{}|{}",
        q.opts_key(),
        spec.key(),
        star_data_revision(summary.as_ref())
    );
    single_flight_card(&state.svg_cache, key, async {
        let series = star_series(&owner, &repo, &state.analyzer)
            .await
            .map_err(ApiError::from)?;
        let series = export::filter_points(&series, &spec);
        // Cold / just-enqueued repo (empty series): render the placeholder
        // but serve it short-TTL and never pin it in the 24h svg cache, so a
        // first view can't lock "no data" at origin + CDN for a day.
        let empty = series.is_empty();
        let svg = render_svg(
            &series,
            &ChartConfig {
                repo: repo_full,
                metric_label: if archive_activity {
                    "public star actions"
                } else {
                    "stars"
                }
                .to_string(),
                nothing: nothing_to_draw(summary.as_ref()),
                ..ChartConfig::default()
            },
            theme,
            &q.opts(),
        );
        if empty {
            return Err(RenderMiss::Pending(svg));
        }
        Ok(svg)
    })
    .await
}

/// Render-or-fetch the rasterized single-repo chart. Two-level
/// memoization: the SVG cache absorbs the analyze cost, the raster cache
/// absorbs the per-format encode cost. WebP / PNG entries are independent.
/// Returns `(bytes, short_ttl)`: a cold/empty chart rasterizes uncached and
/// serves short-TTL, matching the SVG path — never pinned for 24h.
async fn ensure_chart_raster(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let spec = q.range_spec()?;
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    let repo_full = crate::analyzer::repo_key(owner, repo);
    // One indexed single-row read so the raster memo carries the same source
    // and data revision as the SVG it encodes. Without it a PNG embed could
    // hold a curve — and a metric label — that the SVG variant had already
    // replaced.
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    let key = format!(
        "chart:{repo_full}|{theme_key}|{}|{}|{}|{}|{fmt_key}",
        history_source_key(summary.as_ref()),
        q.opts_key(),
        spec.key(),
        star_data_revision(summary.as_ref())
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    let card = ensure_chart_svg(state, owner, repo, theme, q).await?;
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

// Multi-repo overlay

/// Max repos accepted in a single overlay request. Keeps the fan-out
/// bounded (each repo is a separate analyze pass) and matches the
/// categorical palette length doubling — beyond ~12 lines the chart is
/// unreadable anyway.
///
/// Shared with `agent_pages`, which truncates the overlay snippets it publishes
/// to this same bound: a hand-copied constant there would silently start
/// printing URLs that render fewer series than they name.
pub(crate) const MAX_OVERLAY_REPOS: usize = 12;

async fn multi_chart(
    State(state): State<ApiState>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_multi_svg(&state, theme, &q).await?;
    Ok(card_svg_response(&request_headers, q.finish(card, theme)))
}

async fn multi_chart_png(
    State(state): State<ApiState>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_multi_raster(&state, theme, &q, crate::raster::RasterFormat::Png).await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn multi_chart_webp(
    State(state): State<ApiState>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_multi_raster(&state, theme, &q, crate::raster::RasterFormat::Webp).await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

async fn multi_chart_gif(
    State(state): State<ApiState>,
    Query(q): Query<ChartQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let races = q.overlay_gif_races();
    let (bytes, short_ttl) = if races {
        ensure_multi_race_gif(&state, theme, &q).await?
    } else {
        ensure_multi_gif(&state, theme, &q).await?
    };
    let filename = format!(
        "star-{}-{}.gif",
        if races { "race" } else { "history-comparison" },
        if theme.dark { "dark" } else { "light" }
    );
    let mut response = gif_media_response(&request_headers, bytes, short_ttl, &filename)?;
    // The compare page's "Download GIF" link: the asset lives on the API's
    // origin, where a link's `download` attribute is ignored, so the
    // response itself says to save it. The bytes are the same either way.
    if flag_on(q.download.as_deref()) {
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
                .map_err(|_| ApiError::bad_request("invalid media filename"))?,
        );
    }
    Ok(response)
}

/// Parse, validate, dedup, and cap the `?repos=` slug list. Returns the
/// normalized `(owner, repo)` pairs in input order plus the canonical
/// `owner/repo` slugs (lowercased). Rejects the request if any slug is
/// malformed or the list is empty.
pub(crate) fn parse_overlay_repos(repos: Option<&str>) -> Result<Vec<(String, String)>, ApiError> {
    let raw = repos
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("missing repos= query param"))?;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for slug in raw.split(',') {
        let slug = slug.trim();
        if slug.is_empty() {
            continue;
        }
        let Some((owner, repo)) = slug.split_once('/') else {
            return Err(ApiError::bad_request(format!("invalid repo slug: {slug}")));
        };
        if !crate::repo_endpoints::is_valid_slug(owner)
            || !crate::repo_endpoints::is_valid_slug(repo)
        {
            return Err(ApiError::bad_request(format!("invalid repo slug: {slug}")));
        }
        let owner = owner.to_ascii_lowercase();
        let repo = repo.to_ascii_lowercase();
        if seen.insert(format!("{owner}/{repo}")) {
            out.push((owner, repo));
            if out.len() >= MAX_OVERLAY_REPOS {
                break;
            }
        }
    }
    if out.is_empty() {
        return Err(ApiError::bad_request("no valid repos in repos= param"));
    }
    Ok(out)
}

/// Data version for an overlay: one indexed read covering every requested
/// slug, so a comparison embed cannot keep showing the moment one project
/// pulled ahead after the other has caught up.
async fn overlay_revision(
    state: &ApiState,
    pairs: &[(String, String)],
) -> Result<String, ApiError> {
    let slugs: Vec<String> = pairs
        .iter()
        .map(|(owner, repo)| crate::analyzer::repo_key(owner, repo))
        .collect();
    let row: (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*)::BIGINT, \
                COALESCE(MAX(EXTRACT(EPOCH FROM stargazers_fetched_at)), 0)::BIGINT, \
                COALESCE(SUM(GREATEST(history_observed_count, 0)), 0)::BIGINT \
         FROM repos WHERE repo = ANY($1)",
    )
    .bind(&slugs)
    .fetch_one(&state.analyzer.cache.db().pool)
    .await?;
    Ok(format!("d:{}:{}:{}", row.0, row.1, row.2))
}

/// Stable cache key for an overlay request: the normalized slug set +
/// theme + axis/log + date-range + the data revision. The slug order is
/// preserved (it drives colors), so reordering produces a distinct,
/// correct key.
fn overlay_key(
    pairs: &[(String, String)],
    theme: &crate::theme::Theme,
    q: &ChartQuery,
    spec: &RangeSpec,
    revision: &str,
) -> String {
    let slugs: Vec<String> = pairs.iter().map(|(o, r)| format!("{o}/{r}")).collect();
    let theme_key = if theme.dark { "dark" } else { "light" };
    format!(
        "multi:{}|{theme_key}|{}|{}|{revision}",
        slugs.join(","),
        q.opts_key(),
        spec.key()
    )
}

/// Render-or-fetch the multi-repo overlay SVG. The render is pending
/// (short-TTL, never memoized) whenever ANY requested repo contributes an
/// empty series while its history is not confirmed complete — a mixed
/// warm+cold overlay would otherwise cache (moka + 4h edge) a chart that
/// silently omits the cold repo's line. A complete repo whose series is
/// empty only because the requested range excludes every point stays a
/// complete render: there is nothing for a short TTL to self-heal.
async fn ensure_multi_svg(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<RenderedCard, ApiError> {
    let spec = q.range_spec()?;
    let pairs = parse_overlay_repos(q.repos.as_deref())?;
    let revision = overlay_revision(state, &pairs).await?;
    let key = overlay_key(&pairs, theme, q, &spec, &revision);
    single_flight_card(&state.svg_cache, key, async {
        let (series_per_repo, pending) = overlay_series(state, &pairs, &spec).await?;
        let cfg = ChartConfig {
            nothing: if pending {
                crate::chart::READING
            } else {
                crate::chart::NO_STARS
            },
            ..ChartConfig::default()
        };
        let svg = render_multi_svg(&series_per_repo, &cfg, theme, &q.opts());
        if pending {
            return Err(RenderMiss::Pending(svg));
        }
        Ok(svg)
    })
    .await
}

/// Every requested repo's cumulative series, windowed to the request's
/// range, and whether the overlay is pending. Postgres only: a cold repo is
/// enqueued and contributes an empty series. Built via the same pipeline as
/// the single chart, sequentially, to keep one large overlay from occupying
/// the entire Postgres pool.
async fn overlay_series(
    state: &ApiState,
    pairs: &[(String, String)],
    spec: &RangeSpec,
) -> Result<(Vec<(String, Vec<Point>)>, bool), ApiError> {
    let mut series_per_repo: Vec<(String, Vec<Point>)> = Vec::with_capacity(pairs.len());
    let mut pending = false;
    for (owner, repo) in pairs {
        let series = star_series(owner, repo, &state.analyzer)
            .await
            .map_err(ApiError::from)?;
        let series = export::filter_points(&series, spec);
        if series.is_empty() {
            // Same completeness gate as `ensure_site_og_raster`: the
            // summary's history-complete flag covers both the exact
            // GitHub snapshot and GH Archive-sourced repos. A cold /
            // just-enqueued repo (all-cold included) keeps the whole
            // overlay on the short-TTL pending policy.
            let summary = state
                .analyzer
                .cache
                .get_repo_summary(&format!("{owner}/{repo}"))
                .await
                .map_err(ApiError::from)?;
            pending |= !summary.is_some_and(|s| s.stargazers_complete || s.missing);
        }
        series_per_repo.push((format!("{owner}/{repo}"), series));
    }
    Ok((series_per_repo, pending))
}

async fn ensure_multi_raster(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let spec = q.range_spec()?;
    let pairs = parse_overlay_repos(q.repos.as_deref())?;
    let fmt_key = raster_fmt_key(format);
    // Encode memo keyed on the rendered SVG, like the animated variant: the
    // SVG memo already absorbs the per-repo series loads, and a content key
    // cannot drift from the bytes it encodes.
    let card = ensure_multi_svg(state, theme, q).await?;
    let key = format!(
        "{}|{fmt_key}|svg:{}",
        overlay_key(&pairs, theme, q, &spec, ""),
        svg_digest(&card.svg)
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

/// Comparison export as a GIF. A finished comparison sheet has no pen left
/// to follow, so this encodes one still frame of it (see
/// [`crate::animated_gif::encode_media_gif`]) rather than inventing motion:
/// the frame is a truthful rendering of the same Postgres-backed series.
async fn ensure_multi_gif(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let card = ensure_multi_svg(state, theme, q).await?;
    let spec = q.range_spec()?;
    let pairs = parse_overlay_repos(q.repos.as_deref())?;
    let key = format!(
        "{}|gif|svg:{}|{RENDER_REVISION}",
        overlay_key(&pairs, theme, q, &spec, ""),
        svg_digest(&card.svg),
    );
    let short_ttl = card.short_ttl;
    let svg = card.svg;
    // Copy the backdrop out of the borrowed theme: the raster closure has to
    // be `'static`, and `theme.bg` alone already is.
    let backdrop = theme.bg;
    single_flight_gif(&state.raster_cache, key, async move {
        let encoded =
            with_raster_permit(move || crate::animated_gif::encode_media_gif(&svg, backdrop))
                .await?
                .map_err(ApiError::from)?;
        let bytes = std::sync::Arc::new(encoded.bytes);
        if short_ttl {
            Err(GifMiss::Pending(bytes))
        } else {
            Ok(bytes)
        }
    })
    .await
}

/// The comparison as a star race (`motion=race`): the overlay's own series,
/// drawn frame by frame by [`crate::animated_gif::encode_race`].
///
/// The key carries everything that changes a frame: the slugs as requested,
/// the print, the axis and the scale, the range, the motion, the data
/// revision of every series, and the render revision. The SVG-only
/// `animate` flag is left out because it cannot change a GIF.
/// Series are read only on a miss, under the same single flight as every
/// other GIF, and the encode queues on the raster permits.
async fn ensure_multi_race_gif(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &ChartQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let spec = q.range_spec()?;
    let pairs = parse_overlay_repos(q.repos.as_deref())?;
    let revision = overlay_revision(state, &pairs).await?;
    let key = overlay_race_key(&pairs, theme, q, &spec, &revision);
    let mut opts = q.opts();
    opts.animate = false;
    let theme = *theme;
    single_flight_gif(&state.raster_cache, key, async move {
        let (series, pending) = overlay_series(state, &pairs, &spec).await?;
        let encoded = with_raster_permit(move || {
            crate::animated_gif::encode_race(&series, &ChartConfig::default(), &theme, &opts)
        })
        .await?
        .map_err(ApiError::from)?;
        let bytes = std::sync::Arc::new(encoded.bytes);
        if pending {
            Err(GifMiss::Pending(bytes))
        } else {
            Ok(bytes)
        }
    })
    .await
}

fn overlay_race_key(
    pairs: &[(String, String)],
    theme: &crate::theme::Theme,
    q: &ChartQuery,
    spec: &RangeSpec,
    revision: &str,
) -> String {
    let slugs: Vec<String> = pairs.iter().map(|(o, r)| format!("{o}/{r}")).collect();
    let theme_key = if theme.dark { "dark" } else { "light" };
    format!(
        "multi-gif:{}|{theme_key}|{}|{}|motion:{}|{revision}|{RENDER_REVISION}",
        slugs.join(","),
        q.series_opts_key(),
        spec.key(),
        crate::animated_gif::MOTION_RACE,
    )
}

fn raster_fmt_key(format: crate::raster::RasterFormat) -> &'static str {
    match format {
        crate::raster::RasterFormat::Png => "png",
        crate::raster::RasterFormat::Webp => "webp",
    }
}

// Stars and package usage

/// Query params for the usage endpoints. Explicit registry overrides
/// (`npm`, `crate`, `pypi`, `docker`) short-circuit package resolution.
/// `theme`/`type`/`log` drive the overlay SVG; `source` picks which
/// resolved package's downloads back the right axis (`auto` = longest
/// history). `from`/`to`/`rebase` window both series pre-render (same
/// semantics as the star charts).
#[derive(Debug, Default, Clone, Deserialize)]
struct UsageQuery {
    theme: Option<String>,
    #[serde(rename = "type")]
    type_: Option<String>,
    log: Option<String>,
    source: Option<String>,
    npm: Option<String>,
    #[serde(rename = "crate")]
    crate_: Option<String>,
    pypi: Option<String>,
    docker: Option<String>,
    from: Option<String>,
    to: Option<String>,
    rebase: Option<String>,
}

impl UsageQuery {
    fn opts(&self) -> ChartOpts {
        ChartOpts {
            axis: TimeAxis::parse(self.type_.as_deref()),
            log_y: matches!(self.log.as_deref(), Some("1") | Some("true")),
            ..ChartOpts::default()
        }
    }
    /// Parsed + validated date-range spec. 400 on invalid dates or
    /// `from > to`.
    fn range_spec(&self) -> Result<RangeSpec, ApiError> {
        parse_range_spec(
            self.from.as_deref(),
            self.to.as_deref(),
            self.rebase.as_deref(),
        )
    }
    fn opts_key(&self) -> String {
        let axis = match TimeAxis::parse(self.type_.as_deref()) {
            TimeAxis::Date => "date",
            TimeAxis::Timeline => "timeline",
        };
        let log = if self.opts().log_y { "log" } else { "lin" };
        format!("{axis}:{log}|{RENDER_REVISION}")
    }
    fn overrides(&self) -> UsageOverrides {
        UsageOverrides {
            npm: self.npm.clone(),
            crate_: self.crate_.clone(),
            pypi: self.pypi.clone(),
            docker: self.docker.clone(),
        }
    }
    /// Cache-key fragment for the override set (so two requests with
    /// different explicit packages don't collide).
    fn overrides_key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.npm.as_deref().unwrap_or("-"),
            self.crate_.as_deref().unwrap_or("-"),
            self.pypi.as_deref().unwrap_or("-"),
            self.docker.as_deref().unwrap_or("-"),
        )
    }
}

/// Resolved bundle reused by both the JSON and SVG usage handlers: the
/// repo's authoritative star/fork counts, the resolved package ids, and the
/// per-source download stats.
struct UsageBundle {
    repo_full: String,
    stars_total: u64,
    forks: i64,
    resolved: Resolved,
    downloads: UsageDownloads,
}

/// Resolve packages + fetch all download sources for a repo. Star/fork
/// counts come from the cache (best-effort — `0` until the metadata refresh
/// lands). Never errors on a missing source.
async fn build_usage(
    state: &ApiState,
    owner: &str,
    repo: &str,
    q: &UsageQuery,
) -> Result<UsageBundle, ApiError> {
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let repo_full = format!("{owner}/{repo}");

    let declared = usage::resolve_packages(&owner, &repo, &q.overrides(), &state.storage).await;
    let downloads = usage::fetch_all(&state.analyzer.cache, &declared).await;
    // A manifest declaration proves repository intent; a successful registry
    // response proves the package exists. Only expose identities satisfying
    // both halves so a stale/typoed manifest can never become a public link.
    let resolved = Resolved {
        npm: downloads
            .npm
            .is_some()
            .then(|| declared.npm.clone())
            .flatten(),
        crate_: downloads
            .crates
            .is_some()
            .then(|| declared.crate_.clone())
            .flatten(),
        pypi: downloads
            .pypi
            .is_some()
            .then(|| declared.pypi.clone())
            .flatten(),
        docker: downloads
            .docker
            .is_some()
            .then(|| declared.docker.clone())
            .flatten(),
    };

    // Authoritative counts (best-effort from cache; the analyze path
    // refreshes them out-of-band).
    let stars_total = state
        .analyzer
        .cache
        .get_repo_star_count(&repo_full)
        .await
        .ok()
        .flatten()
        .map(|value| value.max(0) as u64)
        .unwrap_or(0);
    let forks = state
        .analyzer
        .cache
        .get_repo_forks(&repo_full)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);

    Ok(UsageBundle {
        repo_full,
        stars_total,
        forks,
        resolved,
        downloads,
    })
}

async fn usage_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<UsageQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    // Validate range params for parity with the chart variants (the JSON
    // body itself is not windowed — it carries totals, not a rendered
    // series), so a bad `from=` fails loudly instead of being ignored.
    q.range_spec()?;
    let bundle = build_usage(&state, &owner, &repo, &q).await?;
    let body = serde_json::json!({
        "repo": bundle.repo_full,
        "stars_total": bundle.stars_total,
        "forks": bundle.forks,
        "resolved": bundle.resolved,
        "downloads": bundle.downloads,
    });
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, s-maxage=86400, max-age=3600"),
    );
    Ok((headers, Json(body)))
}

/// Pick which resolved source backs the downloads axis. `source=auto`
/// chooses the resolved package with the longest series (Docker has no
/// series, so it's only picked when it's the only thing with data and an
/// explicit `source=docker` — auto prefers a time series). Returns the
/// chosen `(label, &DownloadStats)` or `None` for stars-only.
fn pick_download_source<'a>(
    downloads: &'a UsageDownloads,
    source: Option<&str>,
) -> Option<(String, &'a usage::DownloadStats)> {
    let want = source.map(|s| s.trim().to_ascii_lowercase());
    let candidates: [(&str, &str, Option<&'a usage::DownloadStats>); 4] = [
        ("npm", "npm downloads", downloads.npm.as_ref()),
        ("crates", "crates downloads", downloads.crates.as_ref()),
        ("pypi", "PyPI downloads", downloads.pypi.as_ref()),
        ("docker", "docker pulls", downloads.docker.as_ref()),
    ];
    match want.as_deref() {
        Some(name) if name != "auto" => candidates
            .iter()
            .find(|(key, _, stats)| *key == name && stats.is_some())
            .map(|(_, label, stats)| (label.to_string(), stats.unwrap())),
        // auto: prefer the source with the longest daily series.
        _ => candidates
            .iter()
            .filter_map(|(_, label, stats)| stats.map(|s| (label.to_string(), s)))
            .max_by_key(|(_, s)| s.series.len())
            .filter(|(_, s)| !s.series.is_empty()),
    }
}

async fn ensure_usage_svg(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &UsageQuery,
) -> Result<RenderedCard, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let spec = q.range_spec()?;
    let theme_key = if theme.dark { "dark" } else { "light" };
    let source_key = q.source.as_deref().unwrap_or("auto");
    let repo_full = crate::analyzer::repo_key(owner, repo);
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    let key = format!(
        "usage:{repo_full}|{theme_key}|{}|src:{source_key}|{}|{}|{}",
        q.opts_key(),
        q.overrides_key(),
        spec.key(),
        star_data_revision(summary.as_ref()),
    );
    single_flight_card(&state.svg_cache, key, async {
        let bundle = build_usage(state, owner, repo, q).await?;
        let stars = star_series(owner, repo, &state.analyzer)
            .await
            .unwrap_or_default();
        let stars = export::filter_points(&stars, &spec);

        let (label, cum) = match pick_download_source(&bundle.downloads, q.source.as_deref()) {
            Some((label, stats)) => (
                Some(label),
                export::filter_downloads(&usage::cumulative_downloads(stats), &spec),
            ),
            None => (None, Vec::new()),
        };

        // Cold repo (no cached star series yet): render the placeholder but
        // serve it short-TTL — never pin an empty overlay for 24h.
        let empty = stars.is_empty();
        let svg = render_overlay_svg(
            &stars,
            &cum,
            &ChartConfig {
                nothing: nothing_to_draw(summary.as_ref()),
                ..ChartConfig::default()
            },
            &OverlayConfig {
                repo: bundle.repo_full,
                downloads_label: label,
            },
            theme,
            &q.opts(),
        );
        if empty {
            return Err(RenderMiss::Pending(svg));
        }
        Ok(svg)
    })
    .await
}

async fn usage_svg(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<UsageQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_usage_svg(&state, &owner, &repo, theme, &q).await?;
    Ok(card_svg_response(&request_headers, card))
}

async fn ensure_usage_raster(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &UsageQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    let card = ensure_usage_svg(state, owner, repo, theme, q).await?;
    let key = format!(
        "usage:{}|{theme_key}|{fmt_key}|svg:{}",
        crate::analyzer::repo_key(owner, repo),
        svg_digest(&card.svg)
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

async fn usage_png(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<UsageQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_usage_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Png,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn usage_webp(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<UsageQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_usage_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Webp,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

// Badges

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct EarnedRepoBadge {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) detail: String,
    pub(crate) earned: bool,
    pub(crate) pending: bool,
}

#[derive(Debug, Default)]
struct RepoBadgeEvidence {
    latest_commit: Option<chrono::NaiveDate>,
    commits_30d: u64,
    contributor_commits: Vec<i64>,
    stars_30d: Option<u64>,
    total_stars: u64,
    analysis_complete: bool,
    stars_complete: bool,
}

fn evaluate_repo_badges(
    evidence: &RepoBadgeEvidence,
    today: chrono::NaiveDate,
) -> Vec<EarnedRepoBadge> {
    let active = evidence.analysis_complete
        && evidence
            .latest_commit
            .is_some_and(|day| day >= today - chrono::Duration::days(29))
        && evidence.commits_30d >= 5;
    let contributors = evidence.contributor_commits.len() as u64;
    let total_commits = evidence
        .contributor_commits
        .iter()
        .copied()
        .fold(0i64, i64::saturating_add);
    let ownership =
        crate::repo_charts::compute_bus_factor(&evidence.contributor_commits, total_commits) as u64;
    let community = evidence.analysis_complete && contributors >= 5 && ownership >= 2;
    let momentum = evidence.stars_complete
        && evidence.stars_30d.is_some_and(|gain| {
            gain >= 25 && (gain >= 100 || gain.saturating_mul(100) >= evidence.total_stars.max(1))
        });

    vec![
        EarnedRepoBadge {
            id: "active",
            label: "actively maintained",
            detail: if evidence.analysis_complete {
                format!(
                    "{} commits / 30d",
                    crate::badge::humanize(evidence.commits_30d)
                )
            } else {
                "analysis pending".to_string()
            },
            earned: active,
            pending: !evidence.analysis_complete,
        },
        EarnedRepoBadge {
            id: "community",
            label: "community powered",
            detail: if evidence.analysis_complete {
                format!("{contributors} contributors")
            } else {
                "analysis pending".to_string()
            },
            earned: community,
            pending: !evidence.analysis_complete,
        },
        EarnedRepoBadge {
            id: "momentum",
            label: "star momentum",
            detail: evidence.stars_30d.map_or_else(
                || "collecting star data".to_string(),
                |gain| format!("+{} stars / 30d", crate::badge::humanize(gain)),
            ),
            earned: momentum,
            pending: !evidence.stars_complete,
        },
    ]
}

pub(crate) async fn load_repo_badges(
    state: &ApiState,
    repo_full: &str,
) -> Result<Vec<EarnedRepoBadge>, ApiError> {
    let db = state.analyzer.cache.db();
    let today = Utc::now().date_naive();
    let readiness = repo_render_readiness(state, repo_full).await?;
    let (latest_commit, commits_30d, contributor_commits) = if readiness.analysis {
        let activity = sqlx::query(
            "SELECT MAX(day) AS latest_commit, \
                    COALESCE(SUM(commits) FILTER \
                        (WHERE day >= $2), 0)::BIGINT AS commits_30d \
             FROM repo_commit_days WHERE repo = $1",
        )
        .bind(repo_full)
        .bind(today - chrono::Duration::days(29))
        .fetch_one(&db.pool)
        .await?;
        let latest_commit: Option<chrono::NaiveDate> = activity.try_get("latest_commit")?;
        let commits_30d: i64 = activity.try_get("commits_30d")?;

        // Badge qualification follows the same broad bot exclusions as the
        // contributor chart. The result contains only aggregate commit counts.
        let contributor_commits = sqlx::query_scalar::<_, i64>(
            "SELECT commits FROM repo_author_stats \
             WHERE repo = $1 \
               AND author_name NOT LIKE '%[bot]%' \
               AND author_email NOT LIKE '%[bot]@%' \
               AND (github_login IS NULL OR github_login NOT LIKE '%[bot]%') \
             ORDER BY commits DESC",
        )
        .bind(repo_full)
        .fetch_all(&db.pool)
        .await?
        .into_iter()
        .map(|value| value.max(0))
        .collect::<Vec<_>>();
        (
            latest_commit,
            commits_30d.max(0) as u64,
            contributor_commits,
        )
    } else {
        (None, 0, Vec::new())
    };

    let summary = state.analyzer.cache.get_repo_summary(repo_full).await?;
    let (stars_30d, total_stars) = if readiness.stars {
        let rows = export::accumulate(&export::load_day_deltas(db, repo_full).await?);
        let gain = rows
            .iter()
            .filter(|row| row.date >= today - chrono::Duration::days(29))
            .map(|row| row.delta)
            .sum();
        let total = summary
            .as_ref()
            .and_then(|value| value.star_count)
            .filter(|value| *value >= 0)
            .map(|value| value as u64)
            .or_else(|| rows.last().map(|row| row.total))
            .unwrap_or(0);
        (Some(gain), total)
    } else {
        (
            None,
            if readiness.metadata {
                summary
                    .as_ref()
                    .and_then(|value| value.star_count)
                    .unwrap_or(0)
                    .max(0) as u64
            } else {
                0
            },
        )
    };

    Ok(evaluate_repo_badges(
        &RepoBadgeEvidence {
            latest_commit,
            commits_30d,
            contributor_commits,
            stars_30d,
            total_stars,
            analysis_complete: readiness.analysis,
            stars_complete: readiness.stars,
        },
        today,
    ))
}

pub(crate) struct ContributorReadinessSignal {
    present: usize,
    total: usize,
    ready: bool,
}

/// The contributor-ready signal, from the readiness row or its absence.
pub(crate) fn contributor_ready_badge(
    readiness: Option<&ContributorReadinessSignal>,
) -> EarnedRepoBadge {
    let (detail, earned, pending) = match readiness {
        Some(value) => (
            format!("{}/{} project guides", value.present, value.total),
            value.ready,
            false,
        ),
        None => ("analysis pending".to_string(), false, true),
    };
    EarnedRepoBadge {
        id: "contributor-ready",
        label: "contributor ready",
        detail,
        earned,
        pending,
    }
}

pub(crate) async fn load_contributor_readiness(
    state: &ApiState,
    repo: &str,
) -> Result<Option<ContributorReadinessSignal>, ApiError> {
    let row = sqlx::query(
        "SELECT r.readme, r.security, r.cla, r.code_of_conduct, r.contributing, \
                r.license, r.codeowners, r.changelog, r.issue_templates, \
                r.pr_template, r.ci, r.tests, r.dependency_updates \
         FROM repo_readiness r \
         JOIN repo_history h ON h.repo = r.repo AND h.head_sha = r.head_sha \
         JOIN repos public_repo ON public_repo.repo = r.repo \
         WHERE r.repo = $1 AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL",
    )
    .bind(repo)
    .fetch_optional(&state.analyzer.cache.db().pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let values = [
        row.try_get::<bool, _>("readme")?,
        row.try_get::<bool, _>("security")?,
        row.try_get::<bool, _>("cla")?,
        row.try_get::<bool, _>("code_of_conduct")?,
        row.try_get::<bool, _>("contributing")?,
        row.try_get::<bool, _>("license")?,
        row.try_get::<bool, _>("codeowners")?,
        row.try_get::<bool, _>("changelog")?,
        row.try_get::<bool, _>("issue_templates")?,
        row.try_get::<bool, _>("pr_template")?,
        row.try_get::<bool, _>("ci")?,
        row.try_get::<bool, _>("tests")?,
        row.try_get::<bool, _>("dependency_updates")?,
    ];
    let readme = values[0];
    let security = values[1];
    let conduct = values[3];
    let contributing = values[4];
    let license = values[5];
    let issue_templates = values[8];
    let pr_template = values[9];
    let ci = values[10];
    let tests = values[11];
    let present = values.iter().filter(|value| **value).count();
    Ok(Some(ContributorReadinessSignal {
        present,
        total: values.len(),
        // A contributor should be able to understand, legally use, change,
        // test, and submit the project. CLA is deliberately informational:
        // many welcoming projects intentionally do not require one.
        ready: readme
            && contributing
            && license
            && conduct
            && ci
            && tests
            && (issue_templates || pr_template)
            && security,
    }))
}

async fn earned_badges_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let repo_full = crate::analyzer::repo_key(&owner, &repo);
    let mut badges = load_repo_badges(&state, &repo_full).await?;
    let readiness = load_contributor_readiness(&state, &repo_full).await?;
    badges.push(contributor_ready_badge(readiness.as_ref()));
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, s-maxage=300, max-age=60"),
    );
    Ok((headers, Json(badges)))
}

/// Query params for the badge endpoints. See AGENTS / the badge-studio
/// contract for the exact param vocabulary.
#[derive(Debug, Default, Clone, Deserialize)]
struct BadgeQuery {
    theme: Option<String>,
    /// `metrics` (default) or `rank`.
    #[serde(rename = "type")]
    type_: Option<String>,
    signal: Option<String>,
    metrics: Option<String>,
    style: Option<String>,
    animate: Option<String>,
    source: Option<String>,
    npm: Option<String>,
    #[serde(rename = "crate")]
    crate_: Option<String>,
    pypi: Option<String>,
    docker: Option<String>,
}

impl BadgeQuery {
    fn animate(&self) -> bool {
        matches!(self.animate.as_deref(), Some("1") | Some("true"))
    }
    fn usage_query(&self) -> UsageQuery {
        UsageQuery {
            theme: self.theme.clone(),
            type_: None,
            log: None,
            source: self.source.clone(),
            npm: self.npm.clone(),
            crate_: self.crate_.clone(),
            pypi: self.pypi.clone(),
            docker: self.docker.clone(),
            // The badge shows lifetime totals — no date windowing.
            from: None,
            to: None,
            rebase: None,
        }
    }
    /// Stable cache-key fragment.
    fn key_fragment(&self, theme: &crate::theme::Theme) -> String {
        let theme_key = if theme.dark { "dark" } else { "light" };
        let metrics = self.metrics.as_deref().unwrap_or("default");
        let style = self.style.as_deref().unwrap_or("flat");
        let source = self.source.as_deref().unwrap_or("auto");
        let signal = self.signal.as_deref().unwrap_or("-");
        let kind = self.type_.as_deref().unwrap_or("metrics");
        format!(
            "{theme_key}|t:{kind}|m:{metrics}|s:{style}|a:{}|signal:{signal}|src:{source}|{}|{}|{}|{}|{RENDER_REVISION}",
            self.animate(),
            self.npm.as_deref().unwrap_or("-"),
            self.crate_.as_deref().unwrap_or("-"),
            self.pypi.as_deref().unwrap_or("-"),
            self.docker.as_deref().unwrap_or("-"),
        )
    }
}

/// Whether the requested metric set needs download data (so we can skip the
/// registry round-trips entirely for a stars/forks-only badge).
fn needs_downloads(metrics: &[Metric]) -> bool {
    metrics.contains(&Metric::Downloads)
}

/// Render-revision constant baked into every media cache key (badges,
/// cards, OG images, GIFs, charts). Bump it whenever renderer output
/// changes for identical data so stale in-process/CDN entries can never
/// serve the previous look under the same key. `r29` = the milestone dates of a
/// star history stand clear of a flat curve. `r24` = a race frame letters
/// its station in the title row, off the date graduations. `r22` = the comparison
/// overlay letters each series' count beside its name, marks its 100 to 1M
/// crossings, and moves its title block off the data. `r21` was: the
/// contributors grid draws the same roster the rank-addressed avatars resolve against, so tied
/// commit counts now order by `author_email` instead of arbitrarily. The
/// ordering is what a pasted README link is addressed by, so the grid and the
/// per-rank tiles have to start from the new order together rather than let an
/// edge-cached grid disagree with the avatars beside it for four hours. `r20`
/// was: shareable assets (charts, stat charts, cards, badges, notice frames)
/// paint no canvas and blend into the embedder's background; GIF frames
/// composite onto the theme tone and OG images stay opaque.
pub(crate) const RENDER_REVISION: &str = "r29";

struct RepoRenderReadiness {
    stars: bool,
    metadata: bool,
    analysis: bool,
    revision: String,
}

async fn repo_render_readiness(
    state: &ApiState,
    repo: &str,
) -> Result<RepoRenderReadiness, ApiError> {
    let summary = state.analyzer.cache.get_repo_summary(repo).await?;
    let (analysis_sha, analysis_active): (Option<String>, bool) = sqlx::query_as(
        "SELECT \
            (SELECT last_analyzed_sha FROM repo_history WHERE repo = $1), \
            EXISTS(SELECT 1 FROM repo_analysis_queue \
                   WHERE repo = $1 AND status IN ('pending', 'in_progress'))",
    )
    .bind(repo)
    .fetch_one(&state.analyzer.cache.db().pool)
    .await?;
    let public = summary
        .as_ref()
        .is_some_and(|value| !value.missing && value.metadata_fetched_at.is_some());
    let stars = public
        && summary
            .as_ref()
            .is_some_and(|value| value.stargazers_complete);
    let metadata = public;
    let analysis = public && analysis_sha.is_some() && !analysis_active;
    let revision = format!(
        "s:{}|m:{}|a:{}",
        summary
            .as_ref()
            .and_then(|value| value.stargazers_fetched_at)
            .map(|value| value.timestamp_millis())
            .unwrap_or(0),
        summary
            .as_ref()
            .and_then(|value| value.metadata_fetched_at)
            .map(|value| value.timestamp_millis())
            .unwrap_or(0),
        analysis_sha.as_deref().unwrap_or("-"),
    );
    Ok(RepoRenderReadiness {
        stars,
        metadata,
        analysis,
        revision,
    })
}

fn svg_digest(svg: &str) -> String {
    let digest = Sha256::digest(svg.as_bytes());
    hex::encode(&digest[..8])
}

async fn build_badge_svg(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &BadgeQuery,
) -> Result<RenderedCard, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let metrics = Metric::parse_list(q.metrics.as_deref());
    let style = BadgeStyle::parse(q.style.as_deref());
    let repo_full = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    let notice = match &summary {
        Some(summary) if summary.missing => Some("REPOSITORY NOT FOUND"),
        Some(summary) if summary.metadata_fetched_at.is_some() => None,
        _ => Some("READING STARS"),
    };
    if let Some(notice) = notice {
        return Ok(RenderedCard {
            svg: crate::badge::notice_badge(notice, theme),
            short_ttl: true,
        });
    }
    match q.type_.as_deref().map(str::trim) {
        None | Some("") | Some("metrics") => {}
        Some("rank") => {
            let rank = crate::github_rank::repo_rank(state.analyzer.cache.db(), &repo_full).await?;
            let stars = summary
                .as_ref()
                .and_then(|value| value.star_count)
                .unwrap_or(0)
                .max(0)
                .unsigned_abs();
            return Ok(RenderedCard {
                svg: crate::badge::render_rank_badge(rank.as_ref(), stars, theme, q.animate()),
                // Ranks are re-measured daily; a pending badge heals sooner.
                short_ttl: rank.is_none(),
            });
        }
        Some(_) => return Err(ApiError::bad_request("unknown badge type")),
    }
    if let Some(signal) = q.signal.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        if signal == "contributor-ready" {
            let readiness = load_contributor_readiness(state, &repo_full).await?;
            let badge = contributor_ready_badge(readiness.as_ref());
            return signal_badge(state, owner, repo, theme, q, &badge).await;
        }
        let badges = load_repo_badges(state, &repo_full).await?;
        let badge = badges
            .iter()
            .find(|badge| badge.id == signal)
            .ok_or_else(|| ApiError::bad_request("unknown badge signal"))?;
        return signal_badge(state, owner, repo, theme, q, badge).await;
    }
    let readiness = repo_render_readiness(state, &repo_full).await?;
    let stable = metrics.iter().all(|metric| match metric {
        Metric::Stars => readiness.stars,
        Metric::Forks => readiness.metadata,
        Metric::Downloads => readiness.analysis,
    });
    let key = format!(
        "badge:{repo_full}|{}|{}",
        q.key_fragment(theme),
        readiness.revision,
    );
    if stable && let Some(cached) = state.svg_cache.get(&key).await {
        return Ok(RenderedCard {
            svg: cached,
            short_ttl: false,
        });
    }

    // Stars + forks from the cache (best-effort).
    let stars = state
        .analyzer
        .cache
        .get_repo_star_count(&repo_full)
        .await
        .ok()
        .flatten()
        .map(|value| value.max(0) as u64);
    let forks = state
        .analyzer
        .cache
        .get_repo_forks(&repo_full)
        .await
        .ok()
        .flatten()
        .map(|n| n.max(0) as u64);

    // Only hit registries if the badge actually shows downloads.
    let downloads = if needs_downloads(&metrics) {
        let uq = q.usage_query();
        let resolved = usage::resolve_packages(owner, repo, &uq.overrides(), &state.storage).await;
        let dl = usage::fetch_all(&state.analyzer.cache, &resolved).await;
        pick_download_source(&dl, q.source.as_deref())
            .map(|(_, stats)| stats.total)
            // Fall back to any source's total (incl. Docker, which has no
            // series) when `auto`/series-pick found nothing.
            .or_else(|| {
                [
                    dl.npm.as_ref(),
                    dl.crates.as_ref(),
                    dl.pypi.as_ref(),
                    dl.docker.as_ref(),
                ]
                .into_iter()
                .flatten()
                .map(|s| s.total)
                .max()
            })
    } else {
        None
    };

    let input = BadgeInput {
        stars,
        forks,
        downloads,
        metrics,
        style,
        animate: q.animate(),
    };
    let svg = crate::badge::render_badge(&input, theme);
    if stable {
        state.svg_cache.insert(key, svg.clone()).await;
    }
    Ok(RenderedCard {
        svg,
        short_ttl: !stable,
    })
}

/// A signal badge states a qualification the repository holds, or that its
/// evidence is still being read. A signal it does not hold serves the metrics
/// badge the same query would get without `signal`: a README that carries the
/// signal never shows the project missing a mark, the URL stays a valid image,
/// and the short TTL lets the signal return as soon as it is earned again.
async fn signal_badge(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &BadgeQuery,
    badge: &EarnedRepoBadge,
) -> Result<RenderedCard, ApiError> {
    let svg = if badge.earned || badge.pending {
        crate::badge::render_signal_badge(
            badge.label,
            &badge.detail,
            badge.earned,
            theme,
            q.animate(),
        )
    } else {
        let metrics = BadgeQuery {
            signal: None,
            ..q.clone()
        };
        Box::pin(build_badge_svg(state, owner, repo, theme, &metrics))
            .await?
            .svg
    };
    // Qualification depends on a moving 30-day window and should
    // self-correct quickly in an existing README.
    Ok(RenderedCard {
        svg,
        short_ttl: true,
    })
}

async fn badge_svg(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<BadgeQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = build_badge_svg(&state, &owner, &repo, theme, &q).await?;
    Ok(card_svg_response(&request_headers, card))
}

async fn ensure_badge_raster(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &BadgeQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let fmt_key = raster_fmt_key(format);
    let card = build_badge_svg(state, owner, repo, theme, q).await?;
    let key = format!(
        "badge:{}/{}|{}|{fmt_key}|{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase(),
        q.key_fragment(theme),
        svg_digest(&card.svg),
    );
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    // Raster shows the final (frozen) frame; freeze_svg_animations in the
    // raster path handles the SMIL → static end-state rewrite.
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

async fn badge_png(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<BadgeQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_badge_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Png,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn badge_webp(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<BadgeQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_badge_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Webp,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

// Social cards

/// OG card scale. **1.0** is load-bearing: the card SVG's viewBox is
/// 1200×630, so scale 1.0 yields a PNG of exactly those dimensions — the
/// size the frontend declares in `og:image:width`/`height`. (Chart embeds
/// rasterize at 2.0 for retina; OG must match the declared size exactly.)
const OG_RASTER_SCALE: f32 = 1.0;

/// Query params for the OG endpoints. `theme` is accepted for symmetry
/// but defaults to the branded dark card; `repos` drives the compare card
/// on `/api/og.png`.
#[derive(Debug, Default, Clone, Deserialize)]
struct OgQuery {
    theme: Option<String>,
    repos: Option<String>,
}

/// Repo OG card. Sources the headline + secondary data best-effort from
/// the cache (stars/forks), the usage pipeline (download total), and the
/// star series (sparkline). Any missing piece is omitted; the card always
/// renders.
async fn build_repo_og_svg(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
) -> Result<String, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let slug = format!("{owner}/{repo}");

    // History drives the sparkline, while the headline falls back to the
    // authoritative metadata total. GitHub can restrict timeline access for
    // a repository even though its public star count remains available; a
    // social card must not turn that situation into a misleading "0 stars".
    let series = star_series(&owner, &repo, &state.analyzer)
        .await
        .unwrap_or_default();
    let metadata_stars = state
        .analyzer
        .cache
        .get_repo_star_count(&slug)
        .await
        .ok()
        .flatten();
    let stars = best_og_star_total(&series, metadata_stars);

    // Forks from the cache (best-effort; 0 → omit the segment).
    let forks = state
        .analyzer
        .cache
        .get_repo_forks(&slug)
        .await
        .ok()
        .flatten()
        .filter(|n| *n > 0)
        .map(|n| n as u64);

    // Best resolved download total + a short source label. Resolve +
    // fetch are themselves cached + best-effort; we never block the card
    // on a registry. `auto` prefers a time series; we fall back to any
    // source's lifetime total (e.g. Docker pulls).
    let resolved =
        usage::resolve_packages(&owner, &repo, &UsageOverrides::default(), &state.storage).await;
    let dl = usage::fetch_all(&state.analyzer.cache, &resolved).await;
    let downloads = best_download_total(&dl);

    let card = RepoCard {
        slug,
        stars,
        forks,
        downloads,
        series,
    };
    Ok(og::render_repo_card(&card, theme))
}

/// Pick the best `(total, short_label)` download figure for the card, in
/// the same precedence as the badge: prefer a source with a daily series,
/// else any source's lifetime total. The label is short ("npm",
/// "crates", "PyPI", "docker") because the card composes "{label}
/// downloads".
fn best_download_total(dl: &UsageDownloads) -> Option<(u64, String)> {
    // Prefer the source with the longest series (richest signal).
    let by_series = [
        ("npm", dl.npm.as_ref()),
        ("crates", dl.crates.as_ref()),
        ("PyPI", dl.pypi.as_ref()),
        ("docker", dl.docker.as_ref()),
    ];
    by_series
        .iter()
        .filter_map(|(label, s)| s.map(|s| (label, s)))
        .filter(|(_, s)| !s.series.is_empty())
        .max_by_key(|(_, s)| s.series.len())
        .map(|(label, s)| (s.total, label.to_string()))
        // No time series anywhere → take the largest lifetime total.
        .or_else(|| {
            by_series
                .iter()
                .filter_map(|(label, s)| s.map(|s| (s.total, label.to_string())))
                .max_by_key(|(total, _)| *total)
                .filter(|(total, _)| *total > 0)
        })
}

/// `None` until either source has a figure: an unread repository has no zero.
fn best_og_star_total(series: &[Point], metadata_stars: Option<i64>) -> Option<u64> {
    let history_total = series.last().map(|point| u64::from(point.stars));
    let metadata_total = metadata_stars.and_then(|total| u64::try_from(total).ok());
    history_total.max(metadata_total)
}

async fn ensure_repo_og_raster(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let slug = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    let readiness = repo_render_readiness(state, &slug).await?;
    let stable = readiness.stars && readiness.metadata && readiness.analysis;
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    let key = format!(
        "og:{slug}|{theme_key}|{fmt_key}|{}|{RENDER_REVISION}",
        readiness.revision,
    );
    if stable && let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    let svg = build_repo_og_svg(state, owner, repo, theme).await?;
    if !stable {
        return Ok((
            std::sync::Arc::new(rasterize_limited(svg, format, OG_RASTER_SCALE).await?),
            true,
        ));
    }
    Ok((
        rasterize_cached_scaled(state, &key, svg, format, OG_RASTER_SCALE).await?,
        false,
    ))
}

async fn repo_og_png(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_repo_og_raster(
        &state,
        &owner,
        &repo,
        theme,
        crate::raster::RasterFormat::Png,
    )
    .await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn repo_og_webp(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_repo_og_raster(
        &state,
        &owner,
        &repo,
        theme,
        crate::raster::RasterFormat::Webp,
    )
    .await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

/// User-profile OG card. Mirrors the repo OG structure: the same
/// Postgres-only [`load_user_card_data`] source as the user card, the same
/// completeness gates (no data → short-TTL placeholder that self-heals;
/// analysis pending → short-TTL, never pinned in the 24h cache), and the
/// same cache-key + revision discipline (content digest + render revision).
async fn ensure_user_og_raster(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !cards::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let login = login.to_ascii_lowercase();
    let data = load_user_card_data(state.analyzer.cache.db(), &login).await?;
    if !data.has_data() {
        // Nothing tracked yet — placeholder at short TTL, never cached,
        // and never an enqueue (cards/OGs don't drive ingestion).
        let svg = og::render_user_empty_og(&login, theme);
        return Ok((
            std::sync::Arc::new(rasterize_limited(svg, format, OG_RASTER_SCALE).await?),
            true,
        ));
    }
    let stable = !data.analysis_pending();
    let svg = og::render_user_og(&data, theme);
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    let key = format!(
        "og-user:{login}|{theme_key}|{fmt_key}|{}|{RENDER_REVISION}",
        svg_digest(&svg),
    );
    if !stable {
        return Ok((
            std::sync::Arc::new(rasterize_limited(svg, format, OG_RASTER_SCALE).await?),
            true,
        ));
    }
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    Ok((
        rasterize_cached_scaled(state, &key, svg, format, OG_RASTER_SCALE).await?,
        false,
    ))
}

async fn user_og_png(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_og_raster(&state, &login, theme, crate::raster::RasterFormat::Png).await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn user_og_webp(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_og_raster(&state, &login, theme, crate::raster::RasterFormat::Webp).await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

/// Build the site card SVG: a compare card when `?repos=` lists ≥2 repos,
/// the default site card otherwise. A single valid repo also yields a
/// compare card (one entry) so `/api/og.png?repos=o/r` is meaningful.
async fn build_site_og_svg(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &OgQuery,
) -> Result<String, ApiError> {
    let Some(raw) = q.repos.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(og::render_default_card(theme));
    };
    // Reuse the overlay parser (validate / dedup / cap / lowercase).
    let pairs = parse_overlay_repos(Some(raw))?;
    let mut entries: Vec<CompareEntry> = Vec::with_capacity(pairs.len());
    for (owner, repo) in &pairs {
        let slug = format!("{owner}/{repo}");
        // Best-effort per repo; a failure contributes an empty series.
        let series = star_series(owner, repo, &state.analyzer)
            .await
            .unwrap_or_default();
        let metadata_stars = state
            .analyzer
            .cache
            .get_repo_star_count(&slug)
            .await
            .ok()
            .flatten();
        // A repository without a figure is left out, not drawn at zero.
        if let Some(stars) = best_og_star_total(&series, metadata_stars) {
            entries.push(CompareEntry {
                slug,
                stars,
                series,
            });
        }
    }
    if entries.is_empty() {
        return Ok(og::render_default_card(theme));
    }
    Ok(og::render_compare_card(&entries, theme))
}

async fn ensure_site_og_raster(
    state: &ApiState,
    theme: &crate::theme::Theme,
    q: &OgQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    let theme_key = if theme.dark { "dark" } else { "light" };
    let fmt_key = raster_fmt_key(format);
    // Normalize the repos list into the cache key so compare cards memoize
    // per slug-set; the default card keys on "site".
    let (repos_key, stable, revision) =
        match q.repos.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => match parse_overlay_repos(Some(raw)) {
                Ok(pairs) => {
                    let mut stable = true;
                    let mut revisions = Vec::with_capacity(pairs.len());
                    for (owner, repo) in &pairs {
                        let summary = state
                            .analyzer
                            .cache
                            .get_repo_summary(&format!("{owner}/{repo}"))
                            .await?;
                        stable &= summary
                            .as_ref()
                            .is_some_and(|value| value.stargazers_complete);
                        revisions.push(
                            summary
                                .and_then(|value| value.stargazers_fetched_at)
                                .map(|value| value.timestamp_millis())
                                .unwrap_or(0)
                                .to_string(),
                        );
                    }
                    (
                        pairs
                            .iter()
                            .map(|(o, r)| format!("{o}/{r}"))
                            .collect::<Vec<_>>()
                            .join(","),
                        stable,
                        revisions.join(","),
                    )
                }
                // Malformed list: surface the error rather than silently
                // serving the default card under a misleading key.
                Err(e) => return Err(e),
            },
            None => ("site".to_string(), true, "static".to_string()),
        };
    let key = format!("og-site:{repos_key}|{theme_key}|{fmt_key}|{revision}|{RENDER_REVISION}");
    if stable && let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    let svg = build_site_og_svg(state, theme, q).await?;
    if !stable {
        return Ok((
            std::sync::Arc::new(rasterize_limited(svg, format, OG_RASTER_SCALE).await?),
            true,
        ));
    }
    Ok((
        rasterize_cached_scaled(state, &key, svg, format, OG_RASTER_SCALE).await?,
        false,
    ))
}

async fn site_og_png(
    State(state): State<ApiState>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_site_og_raster(&state, theme, &q, crate::raster::RasterFormat::Png).await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn site_og_webp(
    State(state): State<ApiState>,
    Query(q): Query<OgQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = og_theme(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_site_og_raster(&state, theme, &q, crate::raster::RasterFormat::Webp).await?;
    Ok(og_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

/// OG cards default to the branded **dark** card. Only an explicit
/// `theme=light` flips to the light variant; anything else (unset,
/// garbage, "dark") → dark.
fn og_theme(name: Option<&str>) -> &'static crate::theme::Theme {
    match name {
        Some(s) if s.eq_ignore_ascii_case("light") => &crate::theme::LIGHT,
        _ => &crate::theme::DARK,
    }
}

/// OG response headers. Same long edge cache as the charts but explicit
/// here because the dimensions + content-type are the contract social
/// platforms validate against.
fn og_response(
    request_headers: &HeaderMap,
    format: crate::raster::RasterFormat,
    bytes: std::sync::Arc<Vec<u8>>,
    short_ttl: bool,
) -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(format.content_type()),
    );
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    conditional_media_response(request_headers, headers, (*bytes).clone())
}

// Profile and repository cards
// The github-readme-stats-shaped embeds (`cards.rs` holds the pure
// renderers + math). Everything here reads Postgres ONLY — never GitHub,
// never the analyze/enqueue pipeline — so a README full of cards can't
// touch the shared PAT budget.

/// Query params for the card endpoints — the GRS-compatible vocabulary
/// (`hide=`, `show=`, `card_width=`, `hide_rank=`, `rank_icon=`,
/// `custom_title=`, `show_icons=`, `number_format=`, `animate=`) plus
/// `theme=light|dark`. Unknown pasted GRS params are ignored by serde;
/// see `cards.rs` for the deliberately-unsupported list.
#[derive(Debug, Default, Clone, Deserialize)]
struct CardQuery {
    theme: Option<String>,
    hide: Option<String>,
    show: Option<String>,
    card_width: Option<u32>,
    hide_border: Option<String>,
    hide_title: Option<String>,
    hide_rank: Option<String>,
    rank_icon: Option<String>,
    custom_title: Option<String>,
    show_icons: Option<String>,
    number_format: Option<String>,
    animate: Option<String>,
}

/// `1`/`true` → on; anything else (including absent) → off.
fn flag_on(v: Option<&str>) -> bool {
    matches!(v, Some("1") | Some("true"))
}

impl CardQuery {
    fn user_options(&self) -> cards::UserCardOptions {
        let hide_rank = flag_on(self.hide_rank.as_deref());
        cards::UserCardOptions {
            metrics: cards::select_user_metrics(self.hide.as_deref(), self.show.as_deref()),
            width: cards::clamp_user_width(self.card_width, hide_rank),
            hide_border: flag_on(self.hide_border.as_deref()),
            hide_title: flag_on(self.hide_title.as_deref()),
            hide_rank,
            rank_icon_percentile: self
                .rank_icon
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case("percentile")),
            custom_title: self.custom_title.clone(),
            show_icons: self.show_icons(),
            number_format: cards::NumberFormat::parse(self.number_format.as_deref()),
            animate: flag_on(self.animate.as_deref()),
        }
    }

    fn repo_options(&self) -> cards::RepoCardOptions {
        cards::RepoCardOptions {
            metrics: cards::select_repo_metrics(self.hide.as_deref(), self.show.as_deref()),
            width: cards::clamp_repo_width(self.card_width),
            hide_border: flag_on(self.hide_border.as_deref()),
            custom_title: self.custom_title.clone(),
            show_icons: self.show_icons(),
            number_format: cards::NumberFormat::parse(self.number_format.as_deref()),
            animate: flag_on(self.animate.as_deref()),
        }
    }

    /// Icons default ON (our cards are designed around them, unlike GRS);
    /// `show_icons=0|false` turns them off.
    fn show_icons(&self) -> bool {
        !matches!(self.show_icons.as_deref(), Some("0") | Some("false"))
    }

    /// Stable, injective cache-key fragment covering every
    /// render-affecting param. Values are length-prefixed so free-text
    /// params (`custom_title`, `hide`) can never collide across field
    /// boundaries — two different param sets always produce two keys.
    fn key_fragment(&self, theme: &crate::theme::Theme) -> String {
        fn kv(out: &mut String, tag: &str, v: Option<&str>) {
            use std::fmt::Write;
            match v {
                Some(v) => {
                    let _ = write!(out, "|{tag}:{}:{v}", v.len());
                }
                None => {
                    let _ = write!(out, "|{tag}:-");
                }
            }
        }
        let mut k = String::from(if theme.dark { "dark" } else { "light" });
        let w = self.card_width.map(|w| w.to_string());
        kv(&mut k, "h", self.hide.as_deref());
        kv(&mut k, "s", self.show.as_deref());
        kv(&mut k, "w", w.as_deref());
        kv(&mut k, "hb", self.hide_border.as_deref());
        kv(&mut k, "ht", self.hide_title.as_deref());
        kv(&mut k, "hr", self.hide_rank.as_deref());
        kv(&mut k, "ri", self.rank_icon.as_deref());
        kv(&mut k, "ct", self.custom_title.as_deref());
        kv(&mut k, "si", self.show_icons.as_deref());
        kv(&mut k, "nf", self.number_format.as_deref());
        kv(&mut k, "a", self.animate.as_deref());
        k.push('|');
        k.push_str(RENDER_REVISION);
        k
    }
}

/// A rendered card (or user aggregate chart) plus the TTL class to serve
/// it with. Pending/empty renders get a short TTL (and are never memoized
/// in the 24h caches) so README embeds self-heal once the existing queues
/// catch up; full renders share the standard chart cache policy.
#[derive(Debug)]
struct RenderedCard {
    svg: String,
    short_ttl: bool,
}

enum AnalyzeMiss {
    Live(String, u64),
    Failed(ApiError),
}

/// `/analyze` single-flight with a conditional cache policy. A body that is
/// complete is memoized for five minutes. One that is not comes with the
/// seconds after which to ask again: it uses moka's error arm, so concurrent
/// requests still coalesce but the live body is never cached. This prevents a
/// same-repo burst from repeating the daily aggregate query or metadata
/// enqueue work 100 times.
async fn single_flight_analyze(
    cache: &MokaCache<String, String>,
    key: String,
    init: impl std::future::Future<Output = Result<(String, Option<u64>), ApiError>>,
) -> Result<(String, Option<u64>), ApiError> {
    match cache
        .try_get_with(key, async {
            match init.await.map_err(AnalyzeMiss::Failed)? {
                (json, Some(retry_after)) => Err(AnalyzeMiss::Live(json, retry_after)),
                (json, None) => Ok(json),
            }
        })
        .await
    {
        Ok(json) => Ok((json, None)),
        Err(error) => match &*error {
            AnalyzeMiss::Live(json, retry_after) => Ok((json.clone(), Some(*retry_after))),
            AnalyzeMiss::Failed(error) => Err(error.clone_shared()),
        },
    }
}

/// Single-flight string memo. Concurrent misses for the same `key` coalesce
/// onto ONE `init` future (moka `try_get_with`) instead of stampeding the
/// origin — a celebrity-repo miss on a viral README embed then runs the
/// aggregate/load once, not once per concurrent request. Determinism is
/// preserved: the closure is the same pure render
/// as before, only its execution is deduplicated. Errors are never memoized
/// (moka only caches the `Ok` value); the shared `Arc<ApiError>` is
/// reconstructed per waiter via [`ApiError::clone_shared`].
pub(crate) async fn single_flight(
    cache: &MokaCache<String, String>,
    key: String,
    init: impl std::future::Future<Output = Result<String, ApiError>>,
) -> Result<String, ApiError> {
    cache
        .try_get_with(key, init)
        .await
        .map_err(|e| e.clone_shared())
}

/// Miss outcome for a single-flight SVG render that must self-heal on the
/// cold/empty path. `Pending` is deliberately returned as the `Err` arm so
/// moka does NOT memoize it into the 24h SVG cache — the placeholder is
/// served at short TTL and re-derived on the next request once the star /
/// analysis queues catch up (same self-healing policy as the pending stat
/// cards). `Failed` carries a real error.
enum RenderMiss {
    Pending(String),
    Failed(ApiError),
}

impl From<ApiError> for RenderMiss {
    fn from(e: ApiError) -> Self {
        RenderMiss::Failed(e)
    }
}

/// Single-flight SVG memo with cold/empty self-healing. Coalesces
/// concurrent misses like [`single_flight`], but the `init` future signals
/// a cold/empty render via `Err(RenderMiss::Pending(svg))` so it is served
/// short-TTL and never pinned in the 24h cache. A full render is cached for
/// 24h and returned with the standard chart cache policy.
async fn single_flight_card(
    cache: &MokaCache<String, String>,
    key: String,
    init: impl std::future::Future<Output = Result<String, RenderMiss>>,
) -> Result<RenderedCard, ApiError> {
    match cache.try_get_with(key, init).await {
        Ok(svg) => Ok(RenderedCard {
            svg,
            short_ttl: false,
        }),
        Err(arc) => match &*arc {
            RenderMiss::Pending(svg) => Ok(RenderedCard {
                svg: svg.clone(),
                short_ttl: true,
            }),
            RenderMiss::Failed(e) => Err(e.clone_shared()),
        },
    }
}

/// Miss outcome for the single-flight GIF encode: [`RenderMiss`]'s policy
/// applied to raster bytes. `Pending` (incomplete cached stargazers) rides
/// the `Err` arm so moka never memoizes it into the 24h raster cache — the
/// frame is served short-TTL and re-encoded on the next request once the
/// star queue catches up. `Failed` carries a real error.
pub(crate) enum GifMiss {
    Pending(std::sync::Arc<Vec<u8>>),
    Failed(ApiError),
}

impl From<ApiError> for GifMiss {
    fn from(e: ApiError) -> Self {
        GifMiss::Failed(e)
    }
}

/// Single-flight GIF memo over the raster cache. Coalesces concurrent
/// misses for the same key onto ONE `init` future (moka `try_get_with`) —
/// a GIF encode rasterizes up to 14 frames, so a same-key stampede must
/// run it once, not once per request. Complete encodes are memoized for
/// 24h and served `(bytes, short_ttl = false)`; pending encodes are served
/// `(bytes, true)` and never cached. Errors are never memoized.
pub(crate) async fn single_flight_gif(
    cache: &MokaCache<String, std::sync::Arc<Vec<u8>>>,
    key: String,
    init: impl std::future::Future<Output = Result<std::sync::Arc<Vec<u8>>, GifMiss>>,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    match cache.try_get_with(key, init).await {
        Ok(bytes) => Ok((bytes, false)),
        Err(arc) => match &*arc {
            GifMiss::Pending(bytes) => Ok((bytes.clone(), true)),
            GifMiss::Failed(e) => Err(e.clone_shared()),
        },
    }
}

/// Cache policy for COMPLETE media renders: browsers hold the bytes for an
/// hour, Cloudflare's edge for four (`s-maxage=14400`), and the edge may
/// serve a stale copy for a day while it revalidates in the background —
/// so a viral README or a 2k-visitor spike hits the origin once per asset
/// per ~4h instead of per request. Renderers are deterministic, so a
/// revalidation is almost always a cheap 304.
const MEDIA_CACHE_CONTROL: &str =
    "public, max-age=3600, s-maxage=14400, stale-while-revalidate=86400";
/// Cache policy for pending/cold renders: short enough that a placeholder
/// self-heals within minutes once the queues catch up. A pending frame
/// must NEVER ride the 4h edge policy.
const PENDING_CACHE_CONTROL: &str = "public, s-maxage=300, max-age=60";

pub(crate) fn card_cache_control(short_ttl: bool) -> HeaderValue {
    if short_ttl {
        HeaderValue::from_static(PENDING_CACHE_CONTROL)
    } else {
        HeaderValue::from_static(MEDIA_CACHE_CONTROL)
    }
}

/// Strong ETag for a deterministic media body: `hex(sha256(body))`
/// truncated to 32 hex chars (128 bits — collision-free for cache
/// revalidation), double-quoted per RFC 9110. Renderers are
/// bytes-deterministic, so identical inputs always revalidate.
pub(crate) fn media_etag(body: &[u8]) -> HeaderValue {
    use std::fmt::Write;
    let digest = Sha256::digest(body);
    let mut tag = String::with_capacity(34);
    tag.push('"');
    for byte in &digest[..16] {
        let _ = write!(tag, "{byte:02x}");
    }
    tag.push('"');
    // Quoted hex is always a valid header value.
    HeaderValue::from_str(&tag).expect("hex etag is a valid header value")
}

/// RFC 9110 §13.1.2 `If-None-Match` evaluation against a strong ETag:
/// `*` matches any current representation; otherwise the field is a
/// comma-separated entity-tag list compared with the *weak* comparison
/// (a `W/` prefix on a candidate is ignored; entity-tags cannot contain
/// commas, so the split is lossless).
pub(crate) fn if_none_match_matches(request_headers: &HeaderMap, etag: &HeaderValue) -> bool {
    let Ok(target) = etag.to_str() else {
        return false;
    };
    request_headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| {
            candidate == "*" || candidate.strip_prefix("W/").unwrap_or(candidate) == target
        })
}

/// Shared conditional-media responder: every media body (SVG/PNG/WebP/GIF/
/// OG) flows through here exactly once. Attaches the strong ETag; when the
/// request's `If-None-Match` matches, answers `304 Not Modified` with the
/// SAME `Cache-Control` + `ETag` (per RFC 9110 §15.4.5) and an empty body,
/// so CDN revalidations cost headers instead of image bytes.
pub(crate) fn conditional_media_response(
    request_headers: &HeaderMap,
    mut headers: HeaderMap,
    body: Vec<u8>,
) -> axum::response::Response {
    let etag = media_etag(&body);
    if if_none_match_matches(request_headers, &etag) {
        let mut not_modified = HeaderMap::new();
        if let Some(cache_control) = headers.remove(header::CACHE_CONTROL) {
            not_modified.insert(header::CACHE_CONTROL, cache_control);
        }
        not_modified.insert(header::ETAG, etag);
        return (StatusCode::NOT_MODIFIED, not_modified).into_response();
    }
    headers.insert(header::ETAG, etag);
    (headers, body).into_response()
}

fn card_svg_response(request_headers: &HeaderMap, card: RenderedCard) -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, card_cache_control(card.short_ttl));
    let body = crate::brand::with_site_link(card.svg);
    conditional_media_response(request_headers, headers, body.into_bytes())
}

pub(crate) fn card_raster_response(
    request_headers: &HeaderMap,
    format: crate::raster::RasterFormat,
    bytes: std::sync::Arc<Vec<u8>>,
    short_ttl: bool,
) -> axum::response::Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(format.content_type()),
    );
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    conditional_media_response(request_headers, headers, (*bytes).clone())
}

/// Rasterize without memoizing — for short-TTL pending/empty cards whose
/// bytes must not sit in the 24h raster cache.
async fn rasterize_uncached(
    svg: String,
    format: crate::raster::RasterFormat,
) -> Result<std::sync::Arc<Vec<u8>>, ApiError> {
    let bytes = rasterize_limited(svg, format, RASTER_SCALE).await?;
    Ok(std::sync::Arc::new(bytes))
}

/// Aggregate the user-card stats from Postgres only: `repos` ownership
/// rows (stars/forks/tracked counts), `repo_author_stats` commit
/// aggregates (commits/contribs/since — via the `LOWER(github_login)`
/// partial index), and `repo_lines` (top languages). The login is
/// [`cards::is_valid_login`]-validated (alphanumeric + `-` only, so the
/// bound value contains no LIKE metacharacters and can never widen the
/// prefix match). SUMs over BIGINT columns are cast back to BIGINT
/// (Postgres would otherwise return NUMERIC).
///
/// Every aggregate column is table-qualified. Both statements join `repos`
/// to a second relation that also has a `repo` column, so an unqualified
/// `repo`/`commits`/`first_commit_at` is a planner-level ambiguity error —
/// a 500 on every profile card, not a wrong number. `card_sql_*` in the
/// tests below execute these exact statements against Postgres for that
/// reason.
///
/// `repos_analyzed` counts repos whose *analysis* is done and current — the
/// same three conditions as [`crate::repo_analysis::analysis_is_current`]
/// minus the enqueue-only freshness window, plus "no live queue row".
/// Author login/avatar enrichment is deliberately not part of it: it is
/// presentation-only metadata resolved best-effort against the GitHub API,
/// and gating this count on it pinned profiles at "Analyzing N
/// repositories" forever for any repo with unresolvable author emails.
async fn load_user_card_data(
    db: &crate::db::Db,
    login: &str,
) -> Result<cards::UserCardData, ApiError> {
    let owned = sqlx::query(
        "SELECT COUNT(*) AS repos_tracked, \
                COALESCE(SUM(GREATEST(star_count, 0)), 0)::BIGINT AS stars, \
                COALESCE(SUM(GREATEST(forks_count, 0)), 0)::BIGINT AS forks, \
                COUNT(history.repo) FILTER \
                    (WHERE history.last_analyzed_at IS NOT NULL \
                       AND history.analysis_revision >= $2 \
                       AND history.last_analyzed_sha IS NOT NULL \
                       AND history.head_sha = history.last_analyzed_sha \
                       AND active.repo IS NULL) AS repos_analyzed \
         FROM repos \
         LEFT JOIN repo_history history ON history.repo = repos.repo \
         LEFT JOIN repo_analysis_queue active \
           ON active.repo = repos.repo \
          AND active.status IN ('pending', 'in_progress') \
         WHERE repos.repo LIKE $1 || '/%' \
           AND NOT repos.missing AND repos.moved_to IS NULL \
           AND repos.metadata_fetched_at IS NOT NULL",
    )
    .bind(login)
    .bind(crate::repo_analysis::CURRENT_ANALYSIS_REVISION)
    .fetch_one(&db.pool)
    .await?;
    let repos_tracked: i64 = owned.try_get("repos_tracked")?;
    let stars: i64 = owned.try_get("stars")?;
    let forks: i64 = owned.try_get("forks")?;
    let repos_analyzed: i64 = owned.try_get("repos_analyzed")?;

    let authored = sqlx::query(
        "SELECT COALESCE(SUM(author.commits), 0)::BIGINT AS commits, \
                COUNT(DISTINCT author.repo) AS contribs, \
                MIN(author.first_commit_at) AS first_at \
         FROM repo_author_stats author \
         JOIN repos public_repo ON public_repo.repo = author.repo \
         WHERE LOWER(author.github_login) = $1 \
           AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL",
    )
    .bind(login)
    .fetch_one(&db.pool)
    .await?;
    let commits: i64 = authored.try_get("commits")?;
    let contribs: i64 = authored.try_get("contribs")?;
    let first_at: Option<chrono::DateTime<chrono::Utc>> = authored.try_get("first_at")?;

    let scope = load_profile_scope(&db.pool, login).await?;
    let langs = load_owner_top_langs(db, &scope).await?;

    Ok(cards::UserCardData {
        login: login.to_string(),
        stars: stars.max(0) as u64,
        commits: commits.max(0) as u64,
        contribs: contribs.max(0) as u64,
        repos_tracked: repos_tracked.max(0) as u64,
        repos_analyzed: repos_analyzed.max(0) as u64,
        forks: forks.max(0) as u64,
        since_year: first_at.map(|t| t.year()),
        langs,
        avatar: None,
        spark: Vec::new(),
    })
}

/// Card languages across a [`ProfileScope`]. Ties are broken by name so
/// rendered card bytes remain deterministic.
async fn load_owner_top_langs(
    db: &crate::db::Db,
    repos: &[String],
) -> Result<Vec<(String, i64)>, ApiError> {
    if repos.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT lines.language, \
                CASE WHEN SUM(lines.lines_code) > 0 THEN SUM(lines.lines_code) \
                     ELSE SUM(lines.files) END::BIGINT AS lines \
         FROM repo_lines lines \
         WHERE lines.repo = ANY($1::text[]) \
         GROUP BY lines.language ORDER BY lines DESC, lines.language LIMIT 24",
    )
    .bind(repos)
    .fetch_all(&db.pool)
    .await?;
    collect_top_langs(rows)
}

/// Card languages for a single repository.
async fn load_repo_top_langs(
    db: &crate::db::Db,
    repo: &str,
) -> Result<Vec<(String, i64)>, ApiError> {
    let rows = sqlx::query(
        "SELECT lines.language, \
                CASE WHEN SUM(lines.lines_code) > 0 THEN SUM(lines.lines_code) \
                     ELSE SUM(lines.files) END::BIGINT AS lines \
         FROM repo_lines lines \
         JOIN repos public_repo ON public_repo.repo = lines.repo \
         WHERE lines.repo = $1 \
           AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL \
         GROUP BY lines.language ORDER BY lines DESC, lines.language LIMIT 24",
    )
    .bind(repo)
    .fetch_all(&db.pool)
    .await?;
    collect_top_langs(rows)
}

fn collect_top_langs(rows: Vec<sqlx::postgres::PgRow>) -> Result<Vec<(String, i64)>, ApiError> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let language: String = row.try_get("language")?;
        let lines: i64 = row.try_get("lines")?;
        out.push((language, lines));
    }
    let mut out = written_languages(out, |(language, _)| language);
    out.truncate(5);
    Ok(out)
}

/// Data, configuration and prose. A lock file or a fixture can hold more
/// lines than the whole program, and says nothing about its author.
const NOT_WRITTEN_AS_CODE: &[&str] = &[
    "JSON",
    "YAML",
    "TOML",
    "XML",
    "SVG",
    "Markdown",
    "Plain Text",
    "Text",
    "CSV",
    "INI",
    "ReStructuredText",
    "AsciiDoc",
    "Protocol Buffers",
];

/// The languages somebody writes code in, or all of them when there is no
/// code: a book in Markdown is Markdown.
fn written_languages<T>(rows: Vec<T>, name: impl Fn(&T) -> &String) -> Vec<T> {
    let is_code = |row: &T| !NOT_WRITTEN_AS_CODE.contains(&name(row).as_str());
    if rows.iter().any(is_code) {
        rows.into_iter().filter(is_code).collect()
    } else {
        rows
    }
}

/// Build the repo-card inputs from Postgres only. `None` cells mean "not
/// observed yet" and are dropped by the renderer — never faked as zero.
/// Star-derived fields (`stars_30d`, `spark`, and the day-accurate total)
/// honor the completeness invariant: they only populate when
/// `stargazers_complete` (readers never trust partial data); otherwise the
/// headline falls back to the denormalized metadata count. The 30-day
/// windows are relative to the *data's* last day, not the wall clock, so
/// renders stay deterministic for a given DB state.
async fn load_repo_card_data(
    state: &ApiState,
    repo_full: &str,
    summary: &crate::cache::RepoSummary,
) -> Result<cards::RepoCardData, ApiError> {
    let db = state.analyzer.cache.db();
    // Approximate, not "archive-backed": a spliced series belongs on this side
    // too. Its headline must come from GitHub's own count because its tail
    // undercounts, and its trailing 30 days are entirely archive activity.
    let approximate = summary.history_is_approximate();

    let (stars, stars_30d, spark) = if summary.stargazers_complete {
        let day_stats = export::accumulate(&export::load_day_deltas(db, repo_full).await?);
        // GitHub's own count, as on the badge beside this card.
        let total = summary
            .star_count
            .and_then(|value| u64::try_from(value).ok())
            .or_else(|| day_stats.last().map(|row| row.total));
        // A WatchEvent count is not net new stars because unstars are absent.
        // Do not render it under the github-readme-stats-compatible
        // `stars_30d` label.
        let stars_30d = (!approximate)
            .then(|| {
                day_stats.last().map(|last| {
                    let cutoff = last.date - chrono::Duration::days(30);
                    day_stats
                        .iter()
                        .filter(|row| row.date > cutoff)
                        .map(|row| row.delta)
                        .sum::<u64>()
                })
            })
            .flatten();
        let points: Vec<Point> = day_stats
            .iter()
            .map(|r| Point {
                at: chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
                    r.date.and_hms_opt(0, 0, 0).expect("midnight is valid"),
                    chrono::Utc,
                ),
                stars: r.total.min(u32::MAX as u64) as u32,
            })
            .collect();
        (total, stars_30d, cards::spark_window(&points, 90, 40))
    } else {
        (
            summary.star_count.filter(|n| *n >= 0).map(|n| n as u64),
            None,
            Vec::new(),
        )
    };

    let forks = state
        .analyzer
        .cache
        .get_repo_forks(repo_full)
        .await
        .ok()
        .flatten()
        .map(|n| n.max(0) as u64);

    // Clone-analysis aggregates — absent until the analysis pipeline has
    // walked the repo at least once.
    let commits: Option<i64> = sqlx::query_scalar(
        "SELECT total_commits FROM repo_history WHERE repo = $1 AND last_analyzed_at IS NOT NULL",
    )
    .bind(repo_full)
    .fetch_optional(&db.pool)
    .await?;
    let contributors: Option<i64> = if commits.is_some() {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM repo_author_stats WHERE repo = $1")
            .bind(repo_full)
            .fetch_one(&db.pool)
            .await?;
        Some(n)
    } else {
        None
    };

    // Total lines, or `None` when the repository only has a file census —
    // its line columns are zero because the count was not run, and printing
    // that as a confident "0 lines of code" is what every large or
    // asset-heavy repository used to render.
    let lines_total: Option<i64> = sqlx::query_scalar(
        "SELECT SUM(lines_code)::BIGINT FROM repo_lines          WHERE repo = $1 AND lines_exact",
    )
    .bind(repo_full)
    .fetch_one(&db.pool)
    .await?;

    // Trailing 30 days of commit activity, anchored on the last observed
    // commit day (determinism — no wall clock).
    let commits_30d: Option<i64> = sqlx::query_scalar(
        "SELECT SUM(commits)::BIGINT FROM repo_commit_days \
         WHERE repo = $1 \
           AND day > (SELECT MAX(day) FROM repo_commit_days WHERE repo = $1) - 30",
    )
    .bind(repo_full)
    .fetch_one(&db.pool)
    .await?;

    let langs = load_repo_top_langs(db, repo_full).await?;

    Ok(cards::RepoCardData {
        slug: repo_full.to_string(),
        stars,
        forks,
        contributors: contributors.map(|n| n.max(0) as u64),
        commits: commits.map(|n| n.max(0) as u64),
        created_year: summary.created_at.map(|t| t.year()),
        lines_total: lines_total.map(|n| n.max(0) as u64),
        commits_30d: commits_30d.map(|n| n.max(0) as u64),
        stars_30d,
        langs,
        spark,
    })
}

/// Data version for a repository card. Beyond the star series it reports
/// commits, contributors and line counts, so it also tracks the analysis head
/// and the public-metadata stamp (which is what clears a tombstone).
async fn repo_card_revision(
    state: &ApiState,
    repo_full: &str,
    summary: Option<&crate::cache::RepoSummary>,
) -> Result<String, ApiError> {
    let analysis_sha: Option<String> =
        sqlx::query_scalar("SELECT last_analyzed_sha FROM repo_history WHERE repo = $1")
            .bind(repo_full)
            .fetch_optional(&state.analyzer.cache.db().pool)
            .await?
            .flatten();
    Ok(format!(
        "{}|m:{}|a:{}",
        star_data_revision(summary),
        summary
            .and_then(|value| value.metadata_fetched_at)
            .map(|value| value.timestamp_millis())
            .unwrap_or(0),
        analysis_sha.as_deref().unwrap_or("-"),
    ))
}

/// Data version for a profile surface: how many of the login's repositories
/// are analyzed, when the newest pass landed, and the star totals behind it.
/// One indexed aggregate — cheap enough for a memo key, and it moves whenever
/// anything the profile renders moves.
async fn user_data_revision(state: &ApiState, login: &str) -> Result<String, ApiError> {
    let row: (i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*)::BIGINT, \
                COALESCE(MAX(EXTRACT(EPOCH FROM repos.stargazers_fetched_at)), 0)::BIGINT, \
                COALESCE(SUM(GREATEST(repos.star_count, 0)), 0)::BIGINT \
         FROM login_repos \
         JOIN repos ON repos.repo = login_repos.repo \
         WHERE login_repos.login = $1",
    )
    .bind(login)
    .fetch_one(&state.analyzer.cache.db().pool)
    .await?;
    Ok(format!("u:{}:{}:{}", row.0, row.1, row.2))
}

/// Render-or-fetch the user profile card. Full cards memoize in
/// `stat_svg_cache`; the "no data yet" card is short-TTL and uncached.
async fn ensure_user_card_svg(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
) -> Result<RenderedCard, ApiError> {
    if !cards::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let login = login.to_ascii_lowercase();
    let key = format!(
        "card:user:{login}|{}|{}",
        q.key_fragment(theme),
        user_data_revision(state, &login).await?
    );
    if let Some(svg) = state.stat_svg_cache.get(&key).await {
        return Ok(RenderedCard {
            svg,
            short_ttl: false,
        });
    }
    let mut data = load_user_card_data(state.analyzer.cache.db(), &login).await?;
    if !data.has_data() {
        // A card in a README is often the only visitor a new profile has, so
        // it asks for the repository list as the profile chart does. The call
        // is bounded and budget-gated in `aggregate`.
        if let Err(error) = build_user_aggregate(state, &login).await {
            tracing::debug!(%login, ?error, "profile card could not start a read");
        }
        return Ok(RenderedCard {
            svg: cards::render_user_empty_card(&login, theme),
            short_ttl: true,
        });
    }
    data.avatar = crate::people::photo(state, &login).await;
    if let Ok(aggregate) = aggregate::build_readonly(&state.analyzer, &login).await {
        data.spark = cards::spark(&aggregate.series);
    }
    let svg =
        cards::render_user_card(&data, &q.user_options(), theme).map_err(ApiError::bad_request)?;
    // Commit/contributor totals are lower bounds while owned tracked repos
    // are still warming. Never pin that intermediate state in the 24h cache:
    // the embed self-heals as the durable analysis queue drains.
    let analysis_pending = data.analysis_pending();
    if !analysis_pending {
        state.stat_svg_cache.insert(key, svg.clone()).await;
    }
    Ok(RenderedCard {
        svg,
        short_ttl: analysis_pending,
    })
}

/// Render-or-fetch the repo stats card. Tombstoned repos get the terminal
/// "not found" card (fully cacheable); cold repos (no star history AND no
/// clone analysis) get the short-TTL pending card.
async fn ensure_repo_card_svg(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
) -> Result<RenderedCard, ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let repo_full = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    // Load the card's inputs *before* the memo probe: every number on this
    // card moves underneath a slug-only key, and nothing invalidates the
    // media caches, so the key has to carry the data version.
    let summary = state.analyzer.cache.get_repo_summary(&repo_full).await?;
    let key = format!(
        "card:repo:{repo_full}|{}|{}",
        q.key_fragment(theme),
        repo_card_revision(state, &repo_full, summary.as_ref()).await?
    );
    if let Some(svg) = state.stat_svg_cache.get(&key).await {
        return Ok(RenderedCard {
            svg,
            short_ttl: false,
        });
    }
    if summary.as_ref().is_some_and(|s| s.missing) {
        // A tombstone is reversible — a repository can be made public again,
        // and the metadata write clears the flag — so it rides the same
        // self-healing short TTL as the pending card instead of the four-hour
        // edge policy.
        return Ok(RenderedCard {
            svg: cards::render_repo_missing_card(&repo_full, theme),
            short_ttl: true,
        });
    }
    let Some(summary) = summary else {
        return Ok(RenderedCard {
            svg: cards::render_repo_pending_card(&repo_full, None, theme),
            short_ttl: true,
        });
    };
    if summary.metadata_fetched_at.is_none() {
        return Ok(RenderedCard {
            svg: cards::render_repo_pending_card(&repo_full, None, theme),
            short_ttl: true,
        });
    }
    let data = load_repo_card_data(state, &repo_full, &summary).await?;
    let analyzed = data.commits.is_some() || data.lines_total.is_some();
    if !analyzed {
        // A card in a README is often the only thing that ever asks for this
        // repository, so it queues the analysis that its other cells need.
        if let Err(error) = crate::repo_analysis::enqueue_prioritized(
            state.analyzer.cache.db(),
            &repo_full,
            crate::repo_analysis::VISITOR_PRIORITY_FLOOR,
            None,
        )
        .await
        {
            tracing::warn!(repo = %repo_full, %error, "card analysis enqueue failed");
        }
    }
    if !summary.stargazers_complete && !analyzed {
        return Ok(RenderedCard {
            svg: cards::render_repo_pending_card(&repo_full, data.stars, theme),
            short_ttl: true,
        });
    }
    let svg =
        cards::render_repo_card(&data, &q.repo_options(), theme).map_err(ApiError::bad_request)?;
    if analyzed {
        state.stat_svg_cache.insert(key, svg.clone()).await;
    }
    Ok(RenderedCard {
        svg,
        short_ttl: !analyzed,
    })
}

async fn ensure_user_card_raster(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !cards::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let card = ensure_user_card_svg(state, login, theme, q).await?;
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    let key = format!(
        "card:user:{}|{}|svg:{}",
        login.to_ascii_lowercase(),
        raster_fmt_key(format),
        svg_digest(&card.svg),
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

async fn ensure_user_card_gif(
    state: &ApiState,
    login: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !cards::is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let login = login.to_ascii_lowercase();
    let card = ensure_user_card_svg(state, &login, theme, q).await?;
    let key = format!(
        "card:user-gif:{login}|{}|svg:{}|{RENDER_REVISION}",
        q.key_fragment(theme),
        svg_digest(&card.svg),
    );
    let short_ttl = card.short_ttl;
    let svg = card.svg;
    // Copy the backdrop out of the borrowed theme: the raster closure has to
    // be `'static`, and `theme.bg` alone already is.
    let backdrop = theme.bg;
    single_flight_gif(&state.raster_cache, key, async move {
        let encoded =
            with_raster_permit(move || crate::animated_gif::encode_media_gif(&svg, backdrop))
                .await?
                .map_err(ApiError::from)?;
        let bytes = std::sync::Arc::new(encoded.bytes);
        if short_ttl {
            Err(GifMiss::Pending(bytes))
        } else {
            Ok(bytes)
        }
    })
    .await
}

async fn ensure_repo_card_raster(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
    format: crate::raster::RasterFormat,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let card = ensure_repo_card_svg(state, owner, repo, theme, q).await?;
    if card.short_ttl {
        return Ok((rasterize_uncached(card.svg, format).await?, true));
    }
    let key = format!(
        "card:repo:{}|{}|svg:{}",
        crate::analyzer::repo_key(owner, repo),
        raster_fmt_key(format),
        svg_digest(&card.svg),
    );
    if let Some(cached) = state.raster_cache.get(&key).await {
        return Ok((cached, false));
    }
    Ok((
        rasterize_cached(state, &key, card.svg, format).await?,
        false,
    ))
}

async fn ensure_repo_card_gif(
    state: &ApiState,
    owner: &str,
    repo: &str,
    theme: &crate::theme::Theme,
    q: &CardQuery,
) -> Result<(std::sync::Arc<Vec<u8>>, bool), ApiError> {
    if !is_valid_slug(owner) || !is_valid_slug(repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    let card = ensure_repo_card_svg(state, &owner, &repo, theme, q).await?;
    let key = format!(
        "card:repo-gif:{owner}/{repo}|{}|svg:{}|{RENDER_REVISION}",
        q.key_fragment(theme),
        svg_digest(&card.svg),
    );
    let short_ttl = card.short_ttl;
    let svg = card.svg;
    // Copy the backdrop out of the borrowed theme: the raster closure has to
    // be `'static`, and `theme.bg` alone already is.
    let backdrop = theme.bg;
    single_flight_gif(&state.raster_cache, key, async move {
        let encoded =
            with_raster_permit(move || crate::animated_gif::encode_media_gif(&svg, backdrop))
                .await?
                .map_err(ApiError::from)?;
        let bytes = std::sync::Arc::new(encoded.bytes);
        if short_ttl {
            Err(GifMiss::Pending(bytes))
        } else {
            Ok(bytes)
        }
    })
    .await
}

async fn user_card_svg(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_user_card_svg(&state, &login, theme, &q).await?;
    Ok(card_svg_response(&request_headers, card))
}

async fn user_card_png(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_card_raster(&state, &login, theme, &q, crate::raster::RasterFormat::Png)
            .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn user_card_webp(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) =
        ensure_user_card_raster(&state, &login, theme, &q, crate::raster::RasterFormat::Webp)
            .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

async fn user_card_gif(
    State(state): State<ApiState>,
    Path(login): Path<String>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_user_card_gif(&state, &login, theme, &q).await?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(header::CACHE_CONTROL, card_cache_control(short_ttl));
    let filename = format!(
        "inline; filename=\"{}-profile-card-{}.gif\"",
        login.to_ascii_lowercase(),
        if theme.dark { "dark" } else { "light" }
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&filename).map_err(|_| ApiError::bad_request("invalid login"))?,
    );
    Ok(conditional_media_response(
        &request_headers,
        headers,
        (*bytes).clone(),
    ))
}

async fn repo_card_svg(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let card = ensure_repo_card_svg(&state, &owner, &repo, theme, &q).await?;
    Ok(card_svg_response(&request_headers, card))
}

async fn repo_card_png(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_repo_card_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Png,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Png,
        bytes,
        short_ttl,
    ))
}

async fn repo_card_webp(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_repo_card_raster(
        &state,
        &owner,
        &repo,
        theme,
        &q,
        crate::raster::RasterFormat::Webp,
    )
    .await?;
    Ok(card_raster_response(
        &request_headers,
        crate::raster::RasterFormat::Webp,
        bytes,
        short_ttl,
    ))
}

async fn repo_card_gif(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<CardQuery>,
    request_headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let theme = theme_for(q.theme.as_deref());
    let (bytes, short_ttl) = ensure_repo_card_gif(&state, &owner, &repo, theme, &q).await?;
    gif_media_response(
        &request_headers,
        bytes,
        short_ttl,
        &format!(
            "{}-{}-repository-card-{}.gif",
            owner.to_ascii_lowercase(),
            repo.to_ascii_lowercase(),
            if theme.dark { "dark" } else { "light" }
        ),
    )
}

// Sitemap data

/// Default + max `per` (page size) for the sitemap endpoint. The default
/// matches a single sitemap chunk's URL ceiling (sitemaps cap at 50k
/// URLs); 20k leaves headroom for per-repo alt URLs on the frontend.
const SITEMAP_PER_DEFAULT: i64 = 20_000;
const SITEMAP_PER_MAX: i64 = 50_000;

#[derive(Debug, Default, Clone, Deserialize)]
struct SitemapQuery {
    page: Option<i64>,
    per: Option<i64>,
}

/// JSON list of analyzed repos (those with cached star history) for the
/// frontend to emit a programmatic sitemap on its own origin. Cheap,
/// stably ordered, and cacheable.
async fn sitemap_repos(
    State(state): State<ApiState>,
    Query(q): Query<SitemapQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let per = q
        .per
        .unwrap_or(SITEMAP_PER_DEFAULT)
        .clamp(1, SITEMAP_PER_MAX);
    let page = q.page.unwrap_or(0).max(0);
    let offset = page.saturating_mul(per);

    let cache = &state.analyzer.cache;
    let total = cache.count_sitemap_repos().await?;
    // An unbounded `page` is an unbounded cache-key space in front of a
    // COUNT plus a sorted scan: every distinct value misses the edge and
    // costs a full pass at the origin. Pages past the end have no content to
    // serve, so they are a client error rather than an expensive empty page.
    if offset > 0 && offset >= total {
        return Err(ApiError::bad_request("page beyond the last page"));
    }
    let rows = cache.list_sitemap_repos(per, offset).await?;
    let repos: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|row| {
            serde_json::json!({
                "slug": row.slug,
                "stars": row.stars,
                "topics": row.topics,
                // RFC3339 (Z), matching the rest of the JSON contract.
                "updated_at": row.updated_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            })
        })
        .collect();

    let body = serde_json::json!({
        "total": total,
        "page": page,
        "per_page": per,
        "repos": repos,
    });
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, s-maxage=3600, max-age=300"),
    );
    Ok((headers, Json(body)))
}

#[derive(Serialize)]
struct PlatformActivityResponse {
    repos: Vec<PlatformActivityItem>,
}

#[derive(Serialize)]
struct PlatformActivityItem {
    repo: String,
    stars: i64,
    views: i64,
    viewed_at: DateTime<Utc>,
    history_ready: bool,
    analysis_ready: bool,
    gained_7d: i64,
    gained_30d: i64,
}

/// A short-lived, Postgres-only pulse of repositories people are actually
/// opening on gitdebt. It reveals no viewer identity and performs no GitHub
/// request, making it safe for a public landing-page surface.
async fn platform_activity(State(state): State<ApiState>) -> Result<impl IntoResponse, ApiError> {
    let rows = state.analyzer.cache.list_platform_activity(8).await?;
    let repos = rows
        .into_iter()
        .map(|row| PlatformActivityItem {
            repo: row.repo,
            stars: row.stars,
            views: row.views,
            viewed_at: row.viewed_at,
            history_ready: row.history_ready,
            analysis_ready: row.analysis_ready,
            gained_7d: row.gained_7d,
            gained_30d: row.gained_30d,
        })
        .collect();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, s-maxage=60, max-age=30"),
    );
    Ok((headers, Json(PlatformActivityResponse { repos })))
}

/// Rasterize `svg` on the blocking pool at the default chart scale
/// (`RASTER_SCALE`) and memoize under `key`. rasterize is CPU-bound
/// (~30–80ms on a 1200×600 chart); spawn_blocking keeps it off the
/// runtime threads.
async fn rasterize_cached(
    state: &ApiState,
    key: &str,
    svg: String,
    format: crate::raster::RasterFormat,
) -> Result<std::sync::Arc<Vec<u8>>, ApiError> {
    rasterize_cached_scaled(state, key, svg, format, RASTER_SCALE).await
}

/// Rasterize at an explicit scale. OG cards rasterize at **1.0** so the
/// PNG is exactly the SVG's 1200×630 viewBox — social platforms require
/// the file dimensions to match the declared `og:image` size, unlike the
/// retina-density chart embeds.
async fn rasterize_cached_scaled(
    state: &ApiState,
    key: &str,
    svg: String,
    format: crate::raster::RasterFormat,
    scale: f32,
) -> Result<std::sync::Arc<Vec<u8>>, ApiError> {
    let bytes = rasterize_limited(svg, format, scale).await?;
    let arc = std::sync::Arc::new(bytes);
    state
        .raster_cache
        .insert(key.to_string(), arc.clone())
        .await;
    Ok(arc)
}

/// Max concurrent SVG rasterizations, process-wide. `rasterize` is
/// 30–80ms of pure CPU per chart; tokio's blocking pool defaults to
/// hundreds of threads, so without a cap a burst of raster misses (or a
/// cache-busting param loop) becomes hundreds of parallel encodes
/// saturating every core. Four permits keeps rasterization to a few
/// cores; excess requests queue briefly on the semaphore instead.
const RASTER_CONCURRENCY: usize = 4;

/// Process-wide raster concurrency permits. Hoisted to a module-level
/// static (from a fn-local one) so `/metrics` can report available permits
/// — the key saturation signal for the CPU-bound raster path.
pub(crate) static RASTER_PERMITS: std::sync::LazyLock<std::sync::Arc<tokio::sync::Semaphore>> =
    std::sync::LazyLock::new(|| {
        std::sync::Arc::new(tokio::sync::Semaphore::new(RASTER_CONCURRENCY))
    });

/// Run one CPU-bound render/encode on the blocking pool under a
/// [`RASTER_PERMITS`] permit. Every raster-class workload — resvg
/// rasterization AND the GIF frame encoder (which rasterizes up to 14
/// frames per request) — must go through here so a burst of misses queues
/// briefly on the semaphore instead of saturating every core.
pub(crate) async fn with_raster_permit<T, F>(work: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    // The permit is moved INTO the blocking closure, so it is released when
    // the CPU work finishes rather than when this future is dropped. A
    // `spawn_blocking` body cannot be cancelled: with the permit held by the
    // caller's future, a timed-out request handed its permit to the next
    // request while its own encode kept running, and the cap stopped bounding
    // anything precisely during the bursts it exists for.
    let permit = RASTER_PERMITS
        .clone()
        .acquire_owned()
        .await
        .expect("raster semaphore is never closed");
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|e| ApiError::from(anyhow::anyhow!("raster task: {e}")))
}

/// The single choke point every raster path (charts, cards, OG, stat
/// SVGs) must go through: semaphore-capped `spawn_blocking` around
/// [`crate::raster::rasterize`].
pub(crate) async fn rasterize_limited(
    svg: String,
    format: crate::raster::RasterFormat,
    scale: f32,
) -> Result<Vec<u8>, ApiError> {
    with_raster_permit(move || crate::raster::rasterize(&svg, format, scale))
        .await?
        .map_err(ApiError::from)
}

/// Scale factor applied to raster output. 2.0 = retina density at the
/// SVG's CSS size — sharp on high-DPI screens, still reasonable file
/// size after lossless WebP / PNG encoding.
const RASTER_SCALE: f32 = 2.0;

/// An IPv4 or IPv6 CIDR block, used to decide whether the socket peer is a
/// trusted reverse proxy whose forwarding headers we honor.
#[derive(Debug, Clone, Copy)]
struct Cidr {
    base: IpAddr,
    prefix: u8,
}

impl Cidr {
    /// Parse `a.b.c.d/n` or `addr::/n` (a bare address = host route, /32 or
    /// /128). Returns `None` on any malformed input.
    fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let (addr_part, prefix_part) = match s.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (s, None),
        };
        let base: IpAddr = addr_part.parse().ok()?;
        let max = if base.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix_part {
            Some(p) => p.parse::<u8>().ok().filter(|n| *n <= max)?,
            None => max,
        };
        Some(Self { base, prefix })
    }

    /// True iff `ip` falls inside this block. v4 and v6 never match across
    /// families (a v4-mapped v6 address is compared as v6 — callers should
    /// normalize the peer, which `SocketAddr` does not, so we also try the
    /// mapped form below).
    fn contains(&self, ip: IpAddr) -> bool {
        match (self.base, ip) {
            (IpAddr::V4(b), IpAddr::V4(x)) => v4_prefix_match(b, x, self.prefix),
            (IpAddr::V6(b), IpAddr::V6(x)) => v6_prefix_match(b, x, self.prefix),
            _ => false,
        }
    }
}

fn v4_prefix_match(base: Ipv4Addr, ip: Ipv4Addr, prefix: u8) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask: u32 = u32::MAX.checked_shl(32 - prefix as u32).unwrap_or(0);
    (u32::from(base) & mask) == (u32::from(ip) & mask)
}

fn v6_prefix_match(base: Ipv6Addr, ip: Ipv6Addr, prefix: u8) -> bool {
    if prefix == 0 {
        return true;
    }
    let mask: u128 = u128::MAX.checked_shl(128 - prefix as u32).unwrap_or(0);
    (u128::from(base) & mask) == (u128::from(ip) & mask)
}

/// Default trusted-proxy CIDRs when `TRUSTED_PROXIES` is unset: loopback,
/// the RFC1918 private ranges (a reverse proxy on the same host/VPC), plus
/// Cloudflare's published IPv4/IPv6 ranges (so a CF-fronted deploy works
/// out of the box). Documented at https://www.cloudflare.com/ips/.
const DEFAULT_TRUSTED_PROXIES: &[&str] = &[
    // Loopback + private.
    "127.0.0.0/8",
    "::1/128",
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    // Cloudflare IPv4.
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    // Cloudflare IPv6.
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

/// Process-wide trusted-proxy set. Parsed once from `TRUSTED_PROXIES`
/// (comma-separated CIDRs) or the documented defaults. We only honor
/// forwarding headers (`cf-connecting-ip`, `x-forwarded-for`, `forwarded`)
/// when the socket peer falls in this set — otherwise a client with a
/// direct connection to the origin (default `0.0.0.0` bind) could spoof a
/// fresh rate-limit bucket on every request.
fn trusted_proxies() -> &'static [Cidr] {
    static CELL: OnceLock<Vec<Cidr>> = OnceLock::new();
    CELL.get_or_init(|| {
        let raw = std::env::var("TRUSTED_PROXIES").ok();
        let specs: Vec<String> = match raw.as_deref() {
            Some(s) if !s.trim().is_empty() => s.split(',').map(|p| p.trim().to_string()).collect(),
            _ => DEFAULT_TRUSTED_PROXIES
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        let mut out = Vec::with_capacity(specs.len());
        for spec in specs {
            match Cidr::parse(&spec) {
                Some(c) => out.push(c),
                None => tracing::warn!(cidr = %spec, "TRUSTED_PROXIES: ignoring invalid CIDR"),
            }
        }
        out
    })
}

/// True iff `peer` is one of the configured trusted reverse proxies.
fn peer_is_trusted(peer: IpAddr) -> bool {
    // Normalize a v4-mapped v6 peer (`::ffff:a.b.c.d`) to plain v4 so it
    // matches the v4 CIDRs too.
    let normalized = match peer {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(peer),
        v4 => v4,
    };
    trusted_proxies()
        .iter()
        .any(|c| c.contains(peer) || c.contains(normalized))
}

/// Custom key extractor that prefers the `cf-connecting-ip` header
/// (set by Cloudflare to the original client IP), but only when the socket
/// peer is a trusted reverse proxy (see [`trusted_proxies`]). Without this
/// header every request behind Cloudflare hashes to one CF egress IP and
/// the per-IP limiter degenerates into a global limit; *with* it but
/// ungated, a client reaching the origin directly could spoof the header
/// for a fresh bucket per request. The gate closes that hole: from an
/// untrusted peer we use the socket peer IP itself and ignore all
/// forwarding headers.
#[derive(Debug, Clone, Copy)]
struct CloudflareIpKeyExtractor;

/// Resolve a client IP with exactly the same trusted-proxy policy as the
/// admission limiter. Long-lived handlers use this to apply concurrency
/// limits that cannot be represented by a windowed admission layer.
pub(crate) fn request_client_ip(
    headers: &HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
) -> Option<IpAddr> {
    let mut request = axum::http::Request::new(());
    *request.headers_mut() = headers.clone();
    if let Some(connect_info) = connect_info {
        request.extensions_mut().insert(connect_info);
    }
    CloudflareIpKeyExtractor.extract(&request)
}

impl CloudflareIpKeyExtractor {
    fn extract<T>(&self, req: &axum::http::Request<T>) -> Option<IpAddr> {
        // The socket peer IP (registered by
        // `into_make_service_with_connect_info::<SocketAddr>` in main.rs).
        let peer = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip());

        // Only trust forwarding headers from a trusted proxy hop.
        if let Some(peer_ip) = peer {
            if peer_is_trusted(peer_ip) {
                if let Some(v) = req.headers().get("cf-connecting-ip")
                    && let Ok(s) = v.to_str()
                    && let Ok(ip) = s.parse::<IpAddr>()
                {
                    return Some(ip);
                }
                // Trusted proxy but no cf-connecting-ip → fall back to the
                // XFF / X-Real-IP / Forwarded chain, then the peer itself.
                return smart_header_ip(req.headers()).or(Some(peer_ip));
            }
            // Untrusted direct peer: key on the peer IP, ignore headers.
            return Some(peer_ip);
        }

        // No ConnectInfo (shouldn't happen with the wiring in main.rs) —
        // fall back to the header-based extraction.
        smart_header_ip(req.headers())
    }
}

/// Header-based client-IP resolution matching tower_governor's
/// `SmartIpKeyExtractor` order: `x-forwarded-for` (first parseable entry),
/// then `x-real-ip`, then RFC 7239 `forwarded`. Callers gate this behind
/// the trusted-proxy check.
fn smart_header_ip(headers: &HeaderMap) -> Option<IpAddr> {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|list| {
            list.split(',')
                .find_map(|entry| entry.trim().parse::<IpAddr>().ok())
        })
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .and_then(|s| s.trim().parse::<IpAddr>().ok())
        })
        .or_else(|| {
            headers
                .get_all(header::FORWARDED)
                .iter()
                .find_map(|value| value.to_str().ok().and_then(forwarded_header_ip))
        })
}

/// Extract the first `for=` identifier from an RFC 7239 `Forwarded` header
/// value. Accepts `for=1.2.3.4`, `for="1.2.3.4:56"`, `for="[2001:db8::1]"`,
/// and `for="[2001:db8::1]:56"`; obfuscated (`_hidden`) and `unknown`
/// identifiers are skipped.
fn forwarded_header_ip(value: &str) -> Option<IpAddr> {
    value
        .split(',')
        .flat_map(|element| element.split(';'))
        .find_map(|pair| {
            let (name, raw) = pair.split_once('=')?;
            if !name.trim().eq_ignore_ascii_case("for") {
                return None;
            }
            let node = raw.trim().trim_matches('"');
            if let Ok(addr) = node.parse::<SocketAddr>() {
                return Some(addr.ip());
            }
            if let Ok(ip) = node.parse::<IpAddr>() {
                return Some(ip);
            }
            // Bracketed IPv6 without a port: `[2001:db8::1]`.
            node.strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .and_then(|inner| inner.parse::<IpAddr>().ok())
        })
}

/// Debug is derived for test ergonomics (`Result<_, ApiError>::unwrap`);
/// the client-facing rendering still goes through `IntoResponse`, which
/// never leaks 5xx internals.
#[derive(Debug)]
pub struct ApiError {
    inner: anyhow::Error,
    status: StatusCode,
}

impl ApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            inner: anyhow::anyhow!(msg.into()),
            status: StatusCode::BAD_REQUEST,
        }
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            inner: anyhow::anyhow!(msg.into()),
            status: StatusCode::UNAUTHORIZED,
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            inner: anyhow::anyhow!(msg.into()),
            status: StatusCode::NOT_FOUND,
        }
    }

    /// 503 — the request can't be served right now (e.g. no cached data
    /// and no GitHub budget headroom) but a retry later will succeed. The
    /// message goes to the log only: `IntoResponse` gives every 5xx a
    /// generic body, never internals.
    pub fn unavailable(msg: impl Into<String>) -> Self {
        Self {
            inner: anyhow::anyhow!(msg.into()),
            status: StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// Whether the fault is on this side or upstream, and not in the request.
    pub(crate) fn is_server_error(&self) -> bool {
        self.status.is_server_error()
    }

    pub(crate) fn is_not_found(&self) -> bool {
        self.status == StatusCode::NOT_FOUND
    }

    /// Reconstruct a shareable copy of this error. `moka`'s single-flight
    /// `try_get_with` hands a failed init back to every coalesced waiter as
    /// `Arc<ApiError>` (the inner `anyhow::Error` isn't `Clone`, so we can't
    /// move it out of the Arc). Status is preserved; the message is
    /// preserved for logging + 4xx bodies (5xx bodies are generic anyway,
    /// so no internals leak through this path either).
    pub fn clone_shared(&self) -> ApiError {
        ApiError {
            inner: anyhow::anyhow!(self.inner.to_string()),
            status: self.status,
        }
    }
}

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(value: E) -> Self {
        Self {
            inner: value.into(),
            status: StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// The text a caller may read. Only a 4xx carries one.
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.status == StatusCode::SERVICE_UNAVAILABLE {
            f.write_str("temporarily unavailable, ask again in a minute")
        } else if self.status.is_server_error() {
            f.write_str("internal error")
        } else {
            self.inner.fmt(f)
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        // 4xx is the user's problem (bad input); 5xx is ours. Log
        // accordingly so the error volume on this stream is signal,
        // not someone hitting `/api/repos/--%/--`.
        //
        // On a 5xx the detailed message (DB errors, reqwest internals,
        // git stderr) goes ONLY to the tracing log — never to the client,
        // which could leak connection strings, internal hostnames, or
        // stack-ish detail. The client gets a generic body. 4xx messages
        // are user-facing validation text and are returned as-is.
        if self.status.is_server_error() {
            tracing::error!(error = ?self.inner, "request failed");
        } else {
            tracing::debug!(error = %self.inner, status = %self.status, "request rejected");
        }
        let mut body = serde_json::json!({ "error": self.to_string() });
        // Only a 4xx is something the reader can put right.
        if !self.status.is_server_error() {
            body["docs"] = crate::endpoints::DOCS.into();
        }
        (self.status, Json(body)).into_response()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn data_formats_never_lead_a_card_that_has_code() {
        let rows = |names: &[&str]| -> Vec<(String, i64)> {
            names.iter().map(|name| (name.to_string(), 1)).collect()
        };
        let names = |rows: Vec<(String, i64)>| -> Vec<String> {
            written_languages(rows, |row| &row.0)
                .into_iter()
                .map(|row| row.0)
                .collect()
        };
        assert_eq!(
            names(rows(&["JSON", "Rust", "Markdown", "TSX"])),
            ["Rust", "TSX"]
        );
        assert_eq!(names(rows(&["Markdown", "YAML"])), ["Markdown", "YAML"]);
    }

    /// Every reserved first segment, named. The site's arbiter is
    /// `frontend/src/lib/static-routing.mjs`; the two lists decide the same
    /// question (which logins can never be published) on two sides of the
    /// wire, so a segment added there and not here would make this API answer
    /// `/api/md/{segment}` as a profile for a page the site owns.
    #[test]
    fn reserved_first_segments_match_the_frontend_arbiter() {
        assert_eq!(
            RESERVED_FIRST_SEGMENTS,
            [
                "_astro",
                "404",
                "about",
                "alternatives",
                "api",
                "badges",
                "blog",
                "bot",
                "compare",
                "docs",
                "documentation",
                "faq",
                "favicon.ico",
                "fix",
                "glossary",
                "guides",
                "in-tweet",
                "integrations",
                "leaderboard",
                "mcp",
                "pricing",
                "privacy",
                "profile",
                "quickstart",
                "report",
                "research",
                "robot",
                "robots.txt",
                "sitemap-index.xml",
                "sitemaps",
                "templates",
                "terms",
                "tools",
                "u",
                "use-cases",
                "vs",
            ]
            .as_slice()
        );

        // Read back from the frontend module itself, so a drift is a failing
        // test rather than a routing surprise in production.
        let source = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../frontend/src/lib/static-routing.mjs"
        ))
        .expect("read the frontend routing contract");
        let (_, body) = source
            .split_once("RESERVED_FIRST_SEGMENTS")
            .and_then(|(_, rest)| rest.split_once("new Set(["))
            .expect("locate the reserved-segment set");
        let (body, _) = body
            .split_once("])")
            .expect("close the reserved-segment set");
        let mut published: Vec<&str> = body
            .split(',')
            .map(|entry| entry.trim().trim_matches('"'))
            .filter(|entry| !entry.is_empty())
            .collect();
        published.sort_unstable();
        let mut reserved = RESERVED_FIRST_SEGMENTS.to_vec();
        reserved.sort_unstable();
        assert_eq!(published, reserved);
    }

    #[test]
    fn md_route_resolves_every_documented_shape() {
        let site_page = |path: &str, page: &str| matches!(md_route(path), MdRoute::SitePage(found) if found == page);
        assert!(site_page("", "/"));
        assert!(site_page("/", "/"));
        // The complete embed catalog, not the `badges` landing page's prose.
        assert!(matches!(md_route("badges"), MdRoute::Badges));
        assert!(matches!(md_route("leaderboard"), MdRoute::Leaderboard));
        assert!(matches!(md_route("report"), MdRoute::Lookup));
        // The site's own build writes these, and may not have the last one.
        assert!(site_page("about", "/about"));
        assert!(site_page("compare", "/compare"));
        assert!(site_page("blog/bus-factor", "/blog/bus-factor"));
        assert!(site_page("docs/none", "/docs/none"));
        assert!(
            matches!(md_route("compare/frontend-frameworks"), MdRoute::Category(category)
                if category.slug == "frontend-frameworks")
        );
        assert!(matches!(
            md_route("compare/not-a-category"),
            MdRoute::NotFound
        ));
        assert!(matches!(md_route("facebook"), MdRoute::Profile(login) if login == "facebook"));
        assert!(
            matches!(md_route("facebook/react"), MdRoute::Repo(repo) if repo.slug() == "facebook/react")
        );
        assert!(
            matches!(md_route("vs/facebook/react/vuejs/vue"), MdRoute::Comparison(first, second)
                if first.slug() == "facebook/react" && second.slug() == "vuejs/vue")
        );
        // Site paths are lowercase, and so is every slug this API stores.
        assert!(
            matches!(md_route("Facebook/React"), MdRoute::Repo(repo) if repo.owner == "facebook")
        );
    }

    /// A login can never shadow a page the site owns, and a reserved owner is
    /// not a repository — `/u/{login}` is a redirect on the site, so
    /// `/api/md/u/{login}` must not answer as the repository `u/{login}`.
    #[test]
    fn md_route_never_serves_a_reserved_segment_as_a_profile_or_owner() {
        for segment in RESERVED_FIRST_SEGMENTS {
            let route = md_route(segment);
            assert!(
                !matches!(route, MdRoute::Profile(_)),
                "{segment} was served as a profile"
            );
            assert!(
                !matches!(md_route(&format!("{segment}/anything")), MdRoute::Repo(_)),
                "{segment} was served as a repository owner"
            );
        }
        for path in ["u/octocat", "api/repos"] {
            assert!(matches!(md_route(path), MdRoute::SitePage(_)), "{path}");
        }
    }

    #[test]
    fn md_route_rejects_illegal_segments_and_unknown_shapes() {
        for path in [
            "ev~il",
            "owner/ev~il",
            "ev~il/repo",
            "compare/ev~il",
            "vs/facebook/react/vuejs/ev~il",
        ] {
            assert!(matches!(md_route(path), MdRoute::Invalid), "{path}");
        }
        // A login longer than GitHub allows is not a slug this API looks up.
        assert!(matches!(md_route(&"a".repeat(40)), MdRoute::Invalid));
        for path in ["a/b/c", "owner//repo"] {
            assert!(matches!(md_route(path), MdRoute::NotFound), "{path}");
        }
        // The site's own segments ask the site, which has no page here either.
        for path in ["vs/facebook/react", "vs/a/b/c/d/e"] {
            assert!(matches!(md_route(path), MdRoute::SitePage(_)), "{path}");
        }
    }

    /// The `.md` suffix belongs to the redirect, not to this route: the
    /// `_redirects` rule captures the site path without it, so a segment that
    /// still ends in `.md` here is part of the repository name.
    #[test]
    fn md_route_does_not_strip_a_representation_suffix() {
        assert!(matches!(md_route("owner/tool.md"), MdRoute::Repo(repo) if repo.repo == "tool.md"));
    }

    #[test]
    fn compiled_pages_outlive_live_ones_in_shared_caches() {
        assert_eq!(
            MdFreshness::Compiled.cache_control(StatusCode::OK),
            HeaderValue::from_static("public, s-maxage=86400, max-age=3600")
        );
        assert_eq!(
            MdFreshness::Live.cache_control(StatusCode::OK),
            HeaderValue::from_static("public, s-maxage=300, max-age=60")
        );
        assert_eq!(
            MdFreshness::Live.cache_control(StatusCode::ACCEPTED),
            HeaderValue::from_static("public, s-maxage=5")
        );
        assert_eq!(
            MdFreshness::Live.cache_control(StatusCode::NOT_FOUND),
            HeaderValue::from_static("public, s-maxage=86400")
        );
        // A rejected request is about its own input and is never cached.
        assert_eq!(
            MdFreshness::Live.cache_control(StatusCode::BAD_REQUEST),
            HeaderValue::from_static("no-store")
        );
    }

    #[test]
    fn configured_origins_are_normalized_and_reject_paths() {
        for variable in ["PUBLIC_FRONTEND_ORIGIN", "PUBLIC_API_BASE"] {
            assert_eq!(
                normalize_origin(variable, "https://gitdebt.com/").unwrap(),
                "https://gitdebt.com"
            );
            assert!(normalize_origin(variable, "https://api.gitdebt.com/v1").is_err());
            assert!(normalize_origin(variable, "https://gitdebt.com/?x=1").is_err());
            assert!(normalize_origin(variable, "javascript:alert(1)").is_err());
        }
    }

    #[test]
    fn secret_comparison_checks_length_and_content() {
        assert!(constant_time_eq(b"token", b"token"));
        assert!(!constant_time_eq(b"token", b"other"));
        assert!(!constant_time_eq(b"token", b"token-longer"));
    }

    fn test_string_cache() -> MokaCache<String, String> {
        MokaCache::builder().max_capacity(64).build()
    }

    /// Every media memo key must carry a data revision.
    ///
    /// These caches are TTL-only: nothing invalidates them, and the Redis
    /// invalidation bus reaches only the analyze/aggregate JSON caches. A key
    /// made of presentation options alone therefore pins a README embed to
    /// whatever the data was when it was first rendered — for a full day at
    /// the origin, and longer once the edge policy is layered on top. The
    /// revision has to move when the data moves and stay put when it does
    /// not, so a quiet repository keeps its memo.
    #[test]
    fn star_data_revision_tracks_the_series_and_nothing_else() {
        let at = |millis: i64| chrono::DateTime::from_timestamp_millis(millis).unwrap();
        let base = crate::cache::RepoSummary {
            missing: false,
            github_id: Some(1),
            stargazers_complete: true,
            stargazers_fetched_at: Some(at(1_000)),
            metadata_fetched_at: Some(at(1_000)),
            star_count: Some(42),
            history_source: Some("gh_archive".to_string()),
            history_observed_count: Some(40),
            history_coverage_start: None,
            history_coverage_end: None,
            created_at: None,
            view_count: 7,
            moved_to: None,
            ..crate::cache::RepoSummary::default()
        };

        let unchanged = star_data_revision(Some(&base));
        assert_eq!(
            unchanged,
            star_data_revision(Some(&base.clone())),
            "identical data must produce an identical key"
        );

        // Each of these moves in the same transaction that appends stars or
        // refreshes public metadata.
        let mut newer_stars = base.clone();
        newer_stars.history_observed_count = Some(41);
        assert_ne!(unchanged, star_data_revision(Some(&newer_stars)));

        let mut refreshed = base.clone();
        refreshed.stargazers_fetched_at = Some(at(2_000));
        assert_ne!(unchanged, star_data_revision(Some(&refreshed)));

        let mut restarred = base.clone();
        restarred.star_count = Some(43);
        assert_ne!(unchanged, star_data_revision(Some(&restarred)));

        // A repository nothing is known about must not share a key with one
        // that has data.
        assert_ne!(unchanged, star_data_revision(None));
    }

    /// The metric label and the underlying table both follow
    /// `history_source`, so it belongs in the key of every variant — the
    /// raster key used to omit what the SVG key included, which let a PNG
    /// embed keep a curve and a label the SVG had already replaced.
    #[test]
    fn history_source_is_part_of_the_render_identity() {
        let mut summary = crate::cache::RepoSummary {
            missing: false,
            github_id: None,
            stargazers_complete: true,
            stargazers_fetched_at: None,
            metadata_fetched_at: None,
            star_count: None,
            history_source: Some("gh_archive".to_string()),
            history_observed_count: None,
            history_coverage_start: None,
            history_coverage_end: None,
            created_at: None,
            view_count: 0,
            moved_to: None,
            ..crate::cache::RepoSummary::default()
        };
        assert_eq!(history_source_key(Some(&summary)), "archive");
        summary.history_source = Some("github_api".to_string());
        assert_eq!(history_source_key(Some(&summary)), "github");
        summary.history_source = Some("github_history".to_string());
        assert_eq!(history_source_key(Some(&summary)), "daily");
        assert_eq!(history_source_key(None), "github");
    }

    /// The two TTL classes are distinct: pending/empty renders get the
    /// short (5-min) envelope, full renders the 4h edge policy (plus
    /// stale-while-revalidate). Cold charts must ride the short class so
    /// a first view can't pin "no data" at the edge for hours.
    #[test]
    fn card_cache_control_short_vs_long() {
        assert_eq!(
            card_cache_control(true).to_str().unwrap(),
            "public, s-maxage=300, max-age=60"
        );
        assert_eq!(
            card_cache_control(false).to_str().unwrap(),
            "public, max-age=3600, s-maxage=14400, stale-while-revalidate=86400"
        );
    }

    /// Strong ETag contract: quoted, 32 hex chars (truncated sha256),
    /// deterministic for identical bytes, distinct for different bytes.
    #[test]
    fn media_etag_is_truncated_quoted_sha256() {
        let tag = media_etag(b"hello");
        // sha256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b16...
        assert_eq!(
            tag.to_str().unwrap(),
            "\"2cf24dba5fb0a30e26e83b2ac5b9e29e\""
        );
        assert_eq!(media_etag(b"hello"), tag);
        assert_ne!(media_etag(b"other"), tag);
    }

    /// RFC 9110 `If-None-Match`: `*` matches anything, comma lists are
    /// split, weak candidates (`W/`) compare by opaque tag, and absent /
    /// non-matching headers never match.
    #[test]
    fn if_none_match_star_lists_and_weak_tags() {
        let etag = media_etag(b"body");
        let mut headers = HeaderMap::new();
        assert!(!if_none_match_matches(&headers, &etag));

        headers.insert(header::IF_NONE_MATCH, HeaderValue::from_static("*"));
        assert!(if_none_match_matches(&headers, &etag));

        let list = format!("\"nope\", W/{} , \"other\"", etag.to_str().unwrap());
        headers.insert(header::IF_NONE_MATCH, HeaderValue::from_str(&list).unwrap());
        assert!(if_none_match_matches(&headers, &etag));

        headers.insert(
            header::IF_NONE_MATCH,
            HeaderValue::from_static("\"aaaa\", \"bbbb\""),
        );
        assert!(!if_none_match_matches(&headers, &etag));
    }

    /// Full SVG render: first response is a 200 carrying an ETag + the 4h
    /// edge policy; replaying the ETag via `If-None-Match` yields a 304
    /// with the SAME Cache-Control + ETag and an empty body; a stale ETag
    /// yields a fresh 200.
    #[tokio::test]
    async fn svg_response_etag_match_is_304_and_mismatch_200() {
        let full = |svg: &str| RenderedCard {
            svg: svg.to_string(),
            short_ttl: false,
        };
        let none = HeaderMap::new();
        let first = card_svg_response(&none, full("<svg>chart</svg>"));
        assert_eq!(first.status(), StatusCode::OK);
        assert_eq!(
            first.headers().get(header::CACHE_CONTROL).unwrap(),
            &card_cache_control(false)
        );
        let etag = first.headers().get(header::ETAG).unwrap().clone();

        let mut revalidate = HeaderMap::new();
        revalidate.insert(header::IF_NONE_MATCH, etag.clone());
        let not_modified = card_svg_response(&revalidate, full("<svg>chart</svg>"));
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(not_modified.headers().get(header::ETAG).unwrap(), &etag);
        assert_eq!(
            not_modified.headers().get(header::CACHE_CONTROL).unwrap(),
            &card_cache_control(false)
        );
        let body = axum::body::to_bytes(not_modified.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(body.is_empty(), "304 must carry no body");

        let mut mismatched = HeaderMap::new();
        mismatched.insert(
            header::IF_NONE_MATCH,
            HeaderValue::from_static("\"deadbeefdeadbeefdeadbeefdeadbeef\""),
        );
        let fresh = card_svg_response(&mismatched, full("<svg>chart</svg>"));
        assert_eq!(fresh.status(), StatusCode::OK);
        let body = axum::body::to_bytes(fresh.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(!body.is_empty());
    }

    /// Raster responses: complete renders ride the 4h edge policy, pending
    /// renders the short one, and the conditional-request path answers 304
    /// for a matching ETag on both classes.
    #[tokio::test]
    async fn raster_response_pending_vs_complete_and_304() {
        let bytes = std::sync::Arc::new(vec![1u8, 2, 3, 4]);
        let none = HeaderMap::new();

        let complete = card_raster_response(
            &none,
            crate::raster::RasterFormat::Png,
            bytes.clone(),
            false,
        );
        assert_eq!(complete.status(), StatusCode::OK);
        assert_eq!(
            complete.headers().get(header::CACHE_CONTROL).unwrap(),
            &HeaderValue::from_static(MEDIA_CACHE_CONTROL)
        );
        assert_eq!(
            complete.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/png"
        );
        let etag = complete.headers().get(header::ETAG).unwrap().clone();

        let pending =
            card_raster_response(&none, crate::raster::RasterFormat::Png, bytes.clone(), true);
        assert_eq!(
            pending.headers().get(header::CACHE_CONTROL).unwrap(),
            &HeaderValue::from_static(PENDING_CACHE_CONTROL)
        );

        let mut revalidate = HeaderMap::new();
        revalidate.insert(header::IF_NONE_MATCH, etag);
        let not_modified =
            card_raster_response(&revalidate, crate::raster::RasterFormat::Png, bytes, false);
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
    }

    #[test]
    fn byte_weight_clamps_to_nonzero_u32() {
        assert_eq!(byte_weight(0), 1);
        assert_eq!(byte_weight(10), 10);
        assert_eq!(byte_weight(usize::MAX), u32::MAX);
    }

    /// The byte-weighed caches enforce their RAM budget: inserting more
    /// bytes than `max_capacity` evicts (or refuses) entries so the
    /// weighted size never exceeds the budget.
    #[tokio::test]
    async fn weighted_caches_evict_to_byte_budget() {
        let cache = weighted_string_cache(1024, Duration::from_secs(60));
        for i in 0..4 {
            cache.insert(format!("k{i}"), "x".repeat(512)).await;
        }
        cache.run_pending_tasks().await;
        assert!(
            cache.weighted_size() <= 1024,
            "weighted size {} exceeds budget",
            cache.weighted_size()
        );
        assert!(cache.entry_count() <= 2);

        let raster = weighted_bytes_cache(1024, Duration::from_secs(60));
        for i in 0..4 {
            raster
                .insert(format!("k{i}"), std::sync::Arc::new(vec![0u8; 512]))
                .await;
        }
        raster.run_pending_tasks().await;
        assert!(raster.weighted_size() <= 1024);
        assert!(raster.entry_count() <= 2);
    }

    #[test]
    fn live_analyze_responses_are_not_cached() {
        assert_eq!(
            analyze_cache_control(true),
            HeaderValue::from_static("no-store")
        );
        assert_eq!(
            analyze_cache_control(false),
            HeaderValue::from_static("public, s-maxage=300, max-age=60")
        );
    }

    /// A cold/empty render (`RenderMiss::Pending`) is served short-TTL and
    /// is NEVER inserted into the 24h svg cache — the next request re-derives
    /// it (self-heals once the queue catches up).
    #[tokio::test]
    async fn single_flight_card_pending_is_short_ttl_and_uncached() {
        let cache = test_string_cache();
        let card = single_flight_card(&cache, "k".into(), async {
            Err::<String, _>(RenderMiss::Pending("<svg>cold</svg>".into()))
        })
        .await
        .unwrap();
        assert!(card.short_ttl, "cold render must be short-TTL");
        assert_eq!(card.svg, "<svg>cold</svg>");
        // Not memoized: the 24h cache stays empty so it self-heals.
        assert!(cache.get("k").await.is_none());
    }

    /// A full render is memoized (24h class) and coalesced: a second call
    /// with a different init returns the FIRST cached value.
    #[tokio::test]
    async fn single_flight_card_full_render_is_cached() {
        let cache = test_string_cache();
        let card = single_flight_card(&cache, "k".into(), async {
            Ok::<_, RenderMiss>("<svg>full</svg>".into())
        })
        .await
        .unwrap();
        assert!(!card.short_ttl);
        assert_eq!(cache.get("k").await.as_deref(), Some("<svg>full</svg>"));
        // Second call: cached value wins, init not re-run.
        let again = single_flight_card(&cache, "k".into(), async {
            Ok::<_, RenderMiss>("<svg>DIFFERENT</svg>".into())
        })
        .await
        .unwrap();
        assert_eq!(again.svg, "<svg>full</svg>");
    }

    /// A real failure propagates (not memoized) and reconstructs via
    /// `clone_shared` with the original status.
    #[tokio::test]
    async fn single_flight_card_failure_propagates_and_is_uncached() {
        let cache = test_string_cache();
        let err = single_flight_card(&cache, "k".into(), async {
            Err::<String, _>(RenderMiss::Failed(ApiError::bad_request("nope")))
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
        assert!(cache.get("k").await.is_none());
    }

    /// The GIF single-flight mirrors the card policy on raster bytes:
    /// complete encodes memoize into the raster cache, pending encodes are
    /// served short-TTL and never cached, real failures propagate uncached
    /// with their status preserved.
    #[tokio::test]
    async fn single_flight_gif_complete_caches_pending_and_failure_do_not() {
        let cache = weighted_bytes_cache(1024 * 1024, Duration::from_secs(60));

        let (bytes, short_ttl) = single_flight_gif(&cache, "k".into(), async {
            Ok(std::sync::Arc::new(vec![1u8, 2]))
        })
        .await
        .unwrap();
        assert!(!short_ttl, "complete encode rides the full cache policy");
        assert_eq!(*bytes, vec![1, 2]);
        assert!(cache.get("k").await.is_some(), "complete encode memoizes");

        let (bytes, short_ttl) = single_flight_gif(&cache, "p".into(), async {
            Err(GifMiss::Pending(std::sync::Arc::new(vec![9u8])))
        })
        .await
        .unwrap();
        assert!(short_ttl, "pending encode must be short-TTL");
        assert_eq!(*bytes, vec![9]);
        assert!(
            cache.get("p").await.is_none(),
            "pending encode never cached"
        );

        let err = single_flight_gif(&cache, "e".into(), async {
            Err(GifMiss::Failed(ApiError::not_found("gone")))
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, StatusCode::NOT_FOUND);
        assert!(cache.get("e").await.is_none());
    }

    /// Concurrent same-key GIF misses coalesce onto ONE encode. Regression
    /// guard for the stampede: distinct keys are bounded by RASTER_PERMITS,
    /// but a same-key burst must not re-encode at all.
    #[tokio::test]
    async fn single_flight_gif_coalesces_concurrent_misses() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let cache = weighted_bytes_cache(1024 * 1024, Duration::from_secs(60));
        let runs = std::sync::Arc::new(AtomicUsize::new(0));
        let init = |runs: std::sync::Arc<AtomicUsize>| async move {
            runs.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(20)).await;
            Ok(std::sync::Arc::new(vec![7u8]))
        };
        let (a, b) = tokio::join!(
            single_flight_gif(&cache, "k".into(), init(runs.clone())),
            single_flight_gif(&cache, "k".into(), init(runs.clone())),
        );
        assert_eq!(*a.unwrap().0, vec![7]);
        assert_eq!(*b.unwrap().0, vec![7]);
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "concurrent same-key misses must share one encode"
        );
    }

    /// The blocking-encode helper must queue on `RASTER_PERMITS`: with
    /// every permit held even a trivial closure cannot run, and releasing
    /// the permits lets it complete. Regression guard for the GIF path
    /// that used a bare `spawn_blocking`, bypassing the raster choke point.
    #[tokio::test]
    async fn raster_permit_helper_waits_for_capacity() {
        let held = RASTER_PERMITS
            .acquire_many(RASTER_CONCURRENCY as u32)
            .await
            .expect("raster semaphore is never closed");
        let task = tokio::spawn(with_raster_permit(|| 42u8));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(
            !task.is_finished(),
            "encode must wait for a raster permit, not bypass the semaphore"
        );
        drop(held);
        assert_eq!(task.await.unwrap().unwrap(), 42);
    }

    /// `single_flight` coalesces + caches the Ok body; a real error is not
    /// memoized and reconstructs with its status preserved.
    #[tokio::test]
    async fn single_flight_caches_ok_and_not_err() {
        let cache = test_string_cache();
        let body = single_flight(&cache, "k".into(), async { Ok("body".to_string()) })
            .await
            .unwrap();
        assert_eq!(body, "body");
        assert_eq!(cache.get("k").await.as_deref(), Some("body"));

        let err = single_flight(&cache, "e".into(), async {
            Err(ApiError::not_found("gone"))
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, StatusCode::NOT_FOUND);
        assert!(cache.get("e").await.is_none());
    }

    #[tokio::test]
    async fn analyze_single_flight_coalesces_one_hundred_live_requests() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let cache = test_string_cache();
        let runs = std::sync::Arc::new(AtomicUsize::new(0));
        let requests = (0..100).map(|_| {
            let runs = runs.clone();
            single_flight_analyze(&cache, "repo".into(), async move {
                runs.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
                Ok(("pending".to_string(), Some(7)))
            })
        });
        let responses = futures::future::join_all(requests).await;
        assert!(
            responses.into_iter().all(|response| {
                matches!(response, Ok((ref body, Some(7))) if body == "pending")
            })
        );
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert!(
            cache.get("repo").await.is_none(),
            "live snapshots must coalesce without becoming stale cache entries"
        );
    }

    /// Full `ApiState` over the test database, or `None` (test no-ops)
    /// when `GITDEBT_TEST_DATABASE_URL` is unset — the same gating
    /// convention as the integration suites.
    pub(crate) async fn test_db_state() -> Option<ApiState> {
        let db = crate::test_db::shared().await?;
        let rate = std::sync::Arc::new(
            crate::rate_limit::RateLimitTracker::load(db.clone())
                .await
                .expect("load rate tracker"),
        );
        let github = std::sync::Arc::new(
            crate::github::GithubClient::new(None, rate)
                .expect("github client")
                // Nothing listens there: a test never asks the real GitHub.
                .with_api_base("http://127.0.0.1:1"),
        );
        let analyzer = AnalyzerCtx {
            github,
            cache: crate::cache::Cache::new(db),
        };
        Some(
            ApiState::with_settings(
                analyzer,
                None,
                std::sync::Arc::new(crate::repo_history::RepoStorage::from_env()),
                None,
                "http://localhost:14321".to_string(),
                Some("http://localhost:8787".to_string()),
                None,
            )
            .expect("api state"),
        )
    }

    async fn cleanup_overlay_rows(state: &ApiState, prefix: &str) {
        let like = format!("{prefix}%");
        for statement in [
            "DELETE FROM star_fetch_queue WHERE repo LIKE $1",
            "DELETE FROM repo_star_days WHERE repo LIKE $1",
            "DELETE FROM repo_stargazers WHERE repo LIKE $1",
            "DELETE FROM repos WHERE repo LIKE $1",
        ] {
            sqlx::query(statement)
                .bind(&like)
                .execute(&state.analyzer.cache.db().pool)
                .await
                .expect("cleanup");
        }
    }

    async fn cleanup_card_rows(state: &ApiState, prefix: &str) {
        let like = format!("{prefix}%");
        for statement in [
            "DELETE FROM repo_analysis_queue WHERE repo LIKE $1",
            "DELETE FROM repo_author_commit_days WHERE repo LIKE $1",
            "DELETE FROM repo_author_stats WHERE repo LIKE $1",
            "DELETE FROM repo_lines WHERE repo LIKE $1",
            "DELETE FROM repo_history WHERE repo LIKE $1",
            "DELETE FROM repos WHERE repo LIKE $1",
        ] {
            sqlx::query(statement)
                .bind(&like)
                .execute(&state.analyzer.cache.db().pool)
                .await
                .expect("cleanup");
        }
    }

    /// `cleanup_card_rows` plus the daily-commit rows the profile report
    /// reads but the card does not.
    async fn cleanup_profile_scope_rows(state: &ApiState, prefix: &str) {
        sqlx::query("DELETE FROM repo_commit_days WHERE repo LIKE $1")
            .bind(format!("{prefix}%"))
            .execute(&state.analyzer.cache.db().pool)
            .await
            .expect("cleanup");
        cleanup_card_rows(state, prefix).await;
    }

    /// Seed one owned repository: a publicly-proven `repos` row plus an
    /// optional analysis state.
    async fn seed_card_repo(
        state: &ApiState,
        repo: &str,
        stars: i64,
        forks: i64,
        analysis: Option<(&str, &str, i32)>,
    ) {
        let db = state.analyzer.cache.db();
        sqlx::query(
            "INSERT INTO repos (repo, star_count, forks_count, metadata_fetched_at, missing) \
             VALUES ($1, $2, $3, NOW(), FALSE) \
             ON CONFLICT (repo) DO UPDATE SET star_count = EXCLUDED.star_count, \
                 forks_count = EXCLUDED.forks_count, \
                 metadata_fetched_at = EXCLUDED.metadata_fetched_at, missing = FALSE",
        )
        .bind(repo)
        .bind(stars)
        .bind(forks)
        .execute(&db.pool)
        .await
        .expect("seed repos row");
        if let Some((analyzed_sha, head_sha, revision)) = analysis {
            sqlx::query(
                "INSERT INTO repo_history \
                    (repo, last_analyzed_sha, head_sha, last_analyzed_at, analysis_revision) \
                 VALUES ($1, $2, $3, NOW(), $4) \
                 ON CONFLICT (repo) DO UPDATE SET \
                     last_analyzed_sha = EXCLUDED.last_analyzed_sha, \
                     head_sha = EXCLUDED.head_sha, \
                     last_analyzed_at = EXCLUDED.last_analyzed_at, \
                     analysis_revision = EXCLUDED.analysis_revision",
            )
            .bind(repo)
            .bind(analyzed_sha)
            .bind(head_sha)
            .bind(revision)
            .execute(&db.pool)
            .await
            .expect("seed repo_history row");
        }
    }

    async fn seed_card_author(
        state: &ApiState,
        repo: &str,
        email: &str,
        login: Option<&str>,
        commits: i64,
        first_commit_at: chrono::DateTime<chrono::Utc>,
    ) {
        sqlx::query(
            "INSERT INTO repo_author_stats \
                (repo, author_email, github_login, avatar_url, commits, \
                 first_commit_at, last_commit_at, enrich_attempted_at) \
             VALUES ($1, $2, $3, \
                     CASE WHEN $3::TEXT IS NULL \
                          THEN 'https://www.gravatar.com/avatar/deadbeef' ELSE NULL END, \
                     $4, $5, $5, NULL)",
        )
        .bind(repo)
        .bind(email)
        .bind(login)
        .bind(commits)
        .bind(first_commit_at)
        .execute(&state.analyzer.cache.db().pool)
        .await
        .expect("seed repo_author_stats row");
    }

    /// Executes the exact profile-card statements against Postgres.
    ///
    /// Both statements join a second relation that also carries `repo`,
    /// `commits` and `first_commit_at` columns, so an unqualified aggregate
    /// is not a wrong number — it is `column reference "repo" is ambiguous`
    /// at plan time, i.e. HTTP 500 on `/api/users/{login}/card.svg` for
    /// every login. A previous fix to this function shipped without a test
    /// that ran the SQL, which is exactly how that reached production. This
    /// test covers the owned-repos query, the authored-commits query and
    /// both language scopes.
    ///
    /// It also pins the readiness contract: a repository whose analysis is
    /// current still counts as analyzed while its author rows are
    /// unenriched. Author identity is presentation-only metadata swept by
    /// `repo_analysis::sweep_author_enrichment`; gating this count on it is
    /// what pinned profiles at "Analyzing N repositories" indefinitely.
    #[tokio::test]
    async fn user_card_sql_aggregates_without_ambiguous_columns() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        use chrono::TimeZone;
        let db = state.analyzer.cache.db().clone();
        let login = "gitdebt-test-card-owner";
        let prefix = format!("{login}/");
        cleanup_card_rows(&state, &prefix).await;
        // A foreign repository this login only contributed to.
        let foreign_prefix = "gitdebt-test-card-foreign/";
        cleanup_card_rows(&state, foreign_prefix).await;

        let analyzed = format!("{prefix}analyzed");
        let unenriched = format!("{prefix}unenriched");
        let mid_analysis = format!("{prefix}mid-analysis");
        let queued = format!("{prefix}queued");
        let foreign = format!("{foreign_prefix}library");
        let revision = crate::repo_analysis::CURRENT_ANALYSIS_REVISION;

        seed_card_repo(&state, &analyzed, 10, 2, Some(("a1", "a1", revision))).await;
        seed_card_repo(&state, &unenriched, 20, 3, Some(("b1", "b1", revision))).await;
        // Analysis stopped short of the head it observed → still working.
        seed_card_repo(&state, &mid_analysis, 5, 0, Some(("c1", "c2", revision))).await;
        // Analysis is current but a live queue row says work is in flight.
        seed_card_repo(&state, &queued, 1, 0, Some(("d1", "d1", revision))).await;
        seed_card_repo(&state, &foreign, 900, 90, Some(("f1", "f1", revision))).await;
        sqlx::query(
            "INSERT INTO repo_analysis_queue (repo, status, enqueued_at) \
             VALUES ($1, 'pending', NOW())",
        )
        .bind(&queued)
        .execute(&db.pool)
        .await
        .expect("seed queue row");

        let first = chrono::Utc.timestamp_opt(1_600_000_000, 0).unwrap(); // 2020
        let later = chrono::Utc.timestamp_opt(1_700_000_000, 0).unwrap(); // 2023
        // Mixed case on purpose: the authored query folds with LOWER().
        seed_card_author(
            &state,
            &analyzed,
            "me@example.com",
            Some("GitDebt-Test-Card-Owner"),
            7,
            later,
        )
        .await;
        seed_card_author(
            &state,
            &foreign,
            "me@work.example",
            Some("gitdebt-test-card-owner"),
            5,
            first,
        )
        .await;
        // Someone else's commits in one of the owned repos.
        seed_card_author(
            &state,
            &analyzed,
            "other@example.com",
            Some("someone-else"),
            4,
            first,
        )
        .await;
        // Unresolved author: no login, gravatar avatar, never attempted.
        seed_card_author(&state, &unenriched, "ghost@example.com", None, 3, first).await;

        for (repo, language, lines) in [
            (&analyzed, "Rust", 900_i64),
            (&analyzed, "TypeScript", 400),
            (&unenriched, "Rust", 100),
            (&foreign, "Go", 5_000),
        ] {
            sqlx::query(
                "INSERT INTO repo_lines (repo, language, files, lines_code) \
                 VALUES ($1, $2, 1, $3)",
            )
            .bind(repo)
            .bind(language)
            .bind(lines)
            .execute(&db.pool)
            .await
            .expect("seed repo_lines row");
        }

        let data = load_user_card_data(&db, login)
            .await
            .expect("profile-card SQL must execute, not 500");

        assert_eq!(data.login, login);
        assert_eq!(data.repos_tracked, 4, "four publicly-proven owned repos");
        assert_eq!(
            data.repos_analyzed, 2,
            "analyzed + unenriched count; the mid-analysis and queued repos do not"
        );
        assert_eq!(
            data.stars, 36,
            "owned repos only — the foreign repo is excluded"
        );
        assert_eq!(data.forks, 5);
        assert_eq!(data.commits, 12, "7 owned + 5 foreign, case-folded login");
        assert_eq!(
            data.contribs, 2,
            "COUNT(DISTINCT author.repo), not repos.repo"
        );
        assert_eq!(data.since_year, Some(2020), "MIN over the author rows");
        assert_eq!(
            data.langs,
            vec![("Rust".to_string(), 1_000), ("TypeScript".to_string(), 400)],
            "owner scope sums the prefix and excludes the foreign repo"
        );

        let repo_langs = load_repo_top_langs(&db, &analyzed)
            .await
            .expect("repo-scope language SQL must execute");
        assert_eq!(
            repo_langs,
            vec![("Rust".to_string(), 900), ("TypeScript".to_string(), 400)]
        );

        // A tombstoned owned repo drops out of every column.
        sqlx::query("UPDATE repos SET missing = TRUE WHERE repo = $1")
            .bind(&analyzed)
            .execute(&db.pool)
            .await
            .expect("tombstone");
        let after = load_user_card_data(&db, login).await.expect("card SQL");
        assert_eq!(after.repos_tracked, 3);
        assert_eq!(after.repos_analyzed, 1);
        assert_eq!(after.commits, 5, "the tombstoned repo's commits are hidden");
        assert_eq!(after.contribs, 1);

        cleanup_card_rows(&state, &prefix).await;
        cleanup_card_rows(&state, foreign_prefix).await;
    }

    /// Organizations are first-class profile subjects, and the big ones own
    /// thousands of repositories. Every code signal must fan out over the
    /// bounded [`PROFILE_MAX_REPOS`] scope — most-starred first — while the
    /// account-wide totals stay uncapped, so the report states its coverage
    /// (`repos_scanned` vs `repos_tracked`) instead of quietly presenting a
    /// slice of an organization as all of it.
    #[tokio::test]
    async fn profile_signals_stay_bounded_for_a_massive_organization() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let db = state.analyzer.cache.db().clone();
        let login = "gitdebt-test-bigorg";
        let prefix = format!("{login}/");
        cleanup_profile_scope_rows(&state, &prefix).await;

        // 25 repositories past the cap. Star counts descend with `n`, so
        // the last 25 are exactly the ones the cap must drop, and they
        // carry marker rows no in-scope repository has.
        let over_cap = PROFILE_MAX_REPOS + 25;
        let seeds: [(&str, i64); 4] = [
            (
                "INSERT INTO repos (repo, star_count, forks_count, metadata_fetched_at, missing) \
                 SELECT $1 || n, $2 - n, 1, NOW(), FALSE FROM generate_series(1, $3) n",
                0,
            ),
            (
                "INSERT INTO repo_history \
                     (repo, last_analyzed_sha, head_sha, last_analyzed_at, \
                      total_commits, analysis_revision) \
                 SELECT $1 || n, 'sha', 'sha', NOW(), 3, $2 FROM generate_series(1, $3) n",
                crate::repo_analysis::CURRENT_ANALYSIS_REVISION as i64,
            ),
            (
                "INSERT INTO repo_lines (repo, language, files, lines_code) \
                 SELECT $1 || n, \
                        CASE WHEN n <= $2 THEN 'ScopeLang' ELSE 'OverCapLang' END, 1, 10 \
                 FROM generate_series(1, $3) n",
                PROFILE_MAX_REPOS,
            ),
            (
                "INSERT INTO repo_commit_days (repo, day, commits) \
                 SELECT $1 || n, \
                        CURRENT_DATE - CASE WHEN n <= $2 THEN 1 ELSE 2 END, \
                        CASE WHEN n <= $2 THEN 5 ELSE 7 END \
                 FROM generate_series(1, $3) n",
                PROFILE_MAX_REPOS,
            ),
        ];
        for (statement, second) in seeds {
            sqlx::query(statement)
                .bind(&prefix)
                .bind(second)
                .bind(over_cap)
                .execute(&db.pool)
                .await
                .expect("seed organization rows");
        }
        sqlx::query(
            "INSERT INTO repo_author_stats \
                 (repo, author_email, author_name, github_login, commits, \
                  first_commit_at, last_commit_at) \
             SELECT $1 || n, 'solo@example.com', 'Solo', 'solo', 9, NOW(), NOW() \
             FROM generate_series(1, $2) n",
        )
        .bind(&prefix)
        .bind(over_cap)
        .execute(&db.pool)
        .await
        .expect("seed authors");

        let scope = load_profile_scope(&db.pool, login)
            .await
            .expect("scope resolves");
        assert_eq!(scope.len() as i64, PROFILE_MAX_REPOS, "the scope is capped");
        assert!(
            scope.contains(&format!("{prefix}1")),
            "the most-starred repository is in scope"
        );
        assert!(
            !scope.contains(&format!("{prefix}{over_cap}")),
            "the least-starred repository past the cap is dropped"
        );

        let stats = load_user_stats(&db, login).await.expect("profile SQL runs");
        assert_eq!(
            stats.repos_tracked, over_cap,
            "the account-wide count stays uncapped"
        );
        assert_eq!(
            stats.repos_scanned, PROFILE_MAX_REPOS,
            "the code signals report the slice they actually cover"
        );
        assert!(
            stats.repos_scanned < stats.repos_tracked,
            "this fixture must exercise the capped case"
        );

        // Every fanned-out signal is confined to the scope.
        let languages: Vec<&str> = stats
            .languages
            .iter()
            .map(|row| row.language.as_str())
            .collect();
        assert_eq!(languages, vec!["ScopeLang"]);
        let heatmap_days: Vec<i64> = stats.commit_days.iter().map(|day| day.value).collect();
        assert_eq!(
            heatmap_days,
            vec![5 * PROFILE_MAX_REPOS],
            "only in-scope repositories contribute commit days"
        );
        assert_eq!(
            stats.commit_streak.longest_days, 0,
            "repository-wide activity cannot impersonate an individual streak"
        );
        assert_eq!(stats.commit_streak.latest_active_date, None);
        assert_eq!(stats.active_repos.len(), 8);
        assert!(
            stats
                .active_repos
                .iter()
                .all(|row| scope.contains(&row.repo)),
            "the activity ranking never reaches past the scope"
        );
        assert_eq!(stats.top_repos.len(), 8);
        assert_eq!(stats.top_repos[0].repo, format!("{prefix}1"));
        assert_eq!(
            stats.solo_maintained, PROFILE_MAX_REPOS,
            "the bus-factor pass scores exactly the scope"
        );

        // An account under the cap reports full coverage.
        let small = "gitdebt-test-smallorg";
        let small_prefix = format!("{small}/");
        cleanup_profile_scope_rows(&state, &small_prefix).await;
        seed_card_repo(&state, &format!("{small_prefix}only"), 4, 0, None).await;
        let small_stats = load_user_stats(&db, small).await.expect("profile SQL runs");
        assert_eq!(small_stats.repos_tracked, 1);
        assert_eq!(small_stats.repos_scanned, 1);

        cleanup_profile_scope_rows(&state, &prefix).await;
        cleanup_profile_scope_rows(&state, &small_prefix).await;
    }

    /// Cache policy for the multi-repo overlay: a mixed warm+cold request
    /// (one complete repo, one with no confirmed history) must ride the
    /// short-TTL pending policy and stay OUT of the 24h svg/raster memos —
    /// otherwise the first view pins an overlay that silently omits the
    /// cold repo's line at the edge for hours. Once every repo is
    /// complete, the same request flips to the complete policy; an
    /// all-cold request stays pending as before.
    #[tokio::test]
    async fn multi_overlay_mixed_warm_cold_is_pending_until_all_complete() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        use chrono::TimeZone;
        let prefix = format!("gitdebt-test-overlay-{}", std::process::id());
        // Sweep the whole family, not just this process' prefix: a run killed
        // mid-test leaves queue rows behind, and a stale row's expired lease
        // is claimable by every other suite sharing the database.
        cleanup_overlay_rows(&state, "gitdebt-test-overlay-").await;
        let warm = format!("{prefix}/warm");
        let cold = format!("{prefix}/cold");
        let events: Vec<(i64, chrono::DateTime<chrono::Utc>)> = (0..5)
            .map(|i| {
                (
                    i + 1,
                    chrono::Utc
                        .timestamp_opt(1_600_000_000 + i * 86_400, 0)
                        .unwrap(),
                )
            })
            .collect();
        // Warm repo: complete stargazers via the cache's atomic writer.
        state
            .analyzer
            .cache
            .put_repo_star_days(
                &warm,
                &crate::star_history::days_of(events.iter().map(|(_, at)| *at)),
            )
            .await
            .expect("seed warm repo");

        let theme = &crate::theme::DARK;
        let q = ChartQuery {
            repos: Some(format!("{warm},{cold}")),
            ..ChartQuery::default()
        };

        // Mixed warm+cold: pending, and neither memo layer keeps it.
        let card = ensure_multi_svg(&state, theme, &q)
            .await
            .expect("mixed overlay renders");
        assert!(
            card.short_ttl,
            "warm+cold overlay must be pending/short-TTL, not the 4h policy"
        );
        state.svg_cache.run_pending_tasks().await;
        assert_eq!(
            state.svg_cache.entry_count(),
            0,
            "pending overlay must not enter the 24h svg cache"
        );
        let (bytes, short_ttl) =
            ensure_multi_raster(&state, theme, &q, crate::raster::RasterFormat::Png)
                .await
                .expect("mixed overlay rasterizes");
        assert!(short_ttl, "raster path shares the pending policy");
        assert!(!bytes.is_empty());
        state.raster_cache.run_pending_tasks().await;
        assert_eq!(
            state.raster_cache.entry_count(),
            0,
            "pending overlay raster must not be memoized"
        );

        // All-cold stays pending (unchanged behavior).
        let q_cold = ChartQuery {
            repos: Some(format!("{prefix}/cold-a,{prefix}/cold-b")),
            ..ChartQuery::default()
        };
        let card = ensure_multi_svg(&state, theme, &q_cold)
            .await
            .expect("all-cold overlay renders");
        assert!(card.short_ttl, "all-cold overlay stays pending");

        // Completing the cold repo flips the SAME request to the complete
        // policy and memoizes it.
        state
            .analyzer
            .cache
            .put_repo_star_days(
                &cold,
                &crate::star_history::days_of(events.iter().map(|(_, at)| *at)),
            )
            .await
            .expect("complete cold repo");
        let card = ensure_multi_svg(&state, theme, &q)
            .await
            .expect("all-warm overlay renders");
        assert!(
            !card.short_ttl,
            "overlay with every repo complete rides the full cache policy"
        );
        state.svg_cache.run_pending_tasks().await;
        assert_eq!(
            state.svg_cache.entry_count(),
            1,
            "complete overlay memoizes in the svg cache"
        );

        cleanup_overlay_rows(&state, &prefix).await;
    }

    /// The race reads the overlay's own Postgres series and shares its
    /// pending policy: a race with a cold repo is served short-TTL and never
    /// memoized, and once every repo is complete it is cached like any GIF.
    #[tokio::test]
    async fn multi_race_gif_is_pending_until_every_series_is_complete() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        use chrono::TimeZone;
        use image::AnimationDecoder;
        let prefix = format!("gitdebt-test-race-{}", std::process::id());
        cleanup_overlay_rows(&state, "gitdebt-test-race-").await;
        let warm = format!("{prefix}/warm");
        let cold = format!("{prefix}/cold");
        let days: Vec<chrono::DateTime<chrono::Utc>> = (0..30)
            .map(|i| {
                chrono::Utc
                    .timestamp_opt(1_600_000_000 + i * 86_400, 0)
                    .unwrap()
            })
            .collect();
        let star_days = crate::star_history::days_of(days.iter().copied());
        // A readable series is a complete history on a repository whose
        // metadata has been read.
        let publish = |repo: String| {
            let state = &state;
            let star_days = &star_days;
            async move {
                state
                    .analyzer
                    .cache
                    .put_repo_star_days(&repo, star_days)
                    .await
                    .expect("seed repo");
                sqlx::query("UPDATE repos SET metadata_fetched_at = now() WHERE repo = $1")
                    .bind(&repo)
                    .execute(&state.analyzer.cache.db().pool)
                    .await
                    .expect("mark metadata read");
            }
        };
        publish(warm.clone()).await;

        let theme = &crate::theme::LIGHT;
        let q = ChartQuery {
            repos: Some(format!("{warm},{cold}")),
            motion: Some("race".into()),
            ..ChartQuery::default()
        };
        let (bytes, short_ttl) = ensure_multi_race_gif(&state, theme, &q)
            .await
            .expect("mixed race renders");
        assert!(short_ttl, "a race with a cold repo is pending");
        state.raster_cache.run_pending_tasks().await;
        assert_eq!(
            state.raster_cache.entry_count(),
            0,
            "pending race is not memoized"
        );
        let frames = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes.as_slice()))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), crate::animated_gif::RACE_FRAME_COUNT);

        publish(cold.clone()).await;
        let (first, short_ttl) = ensure_multi_race_gif(&state, theme, &q)
            .await
            .expect("complete race renders");
        assert!(!short_ttl, "a complete race rides the full cache policy");
        state.raster_cache.run_pending_tasks().await;
        assert_eq!(
            state.raster_cache.entry_count(),
            1,
            "complete race is memoized"
        );
        let (again, _) = ensure_multi_race_gif(&state, theme, &q).await.unwrap();
        assert_eq!(first, again, "a repeat is the memoized bytes");

        cleanup_overlay_rows(&state, &prefix).await;
    }

    #[test]
    fn ping_unknown_always_enqueues() {
        // No complete cached set → cold fetch regardless of freshness/stars.
        assert!(ping_should_enqueue(None, Some(0), false));
        assert!(ping_should_enqueue(None, Some(9_999), true));
        // Cold + omitted count still enqueues (cold beats "no hint").
        assert!(ping_should_enqueue(None, None, true));
    }

    #[test]
    fn ping_stale_by_age_enqueues_even_if_count_matches() {
        // Known, count identical, but cache is stale by age → refresh.
        assert!(ping_should_enqueue(Some(1_000), Some(1_000), false));
    }

    #[test]
    fn ping_fresh_and_close_does_not_enqueue() {
        // Within max(50, 2%): cached 1000 → threshold = max(50, 20) = 50.
        assert!(!ping_should_enqueue(Some(1_000), Some(1_049), true));
        assert!(!ping_should_enqueue(Some(1_000), Some(951), true));
        // Exactly at the threshold is not "more than" → no enqueue.
        assert!(!ping_should_enqueue(Some(1_000), Some(1_050), true));
    }

    #[test]
    fn ping_fresh_but_big_drift_enqueues() {
        // 51 over the 50 floor → enqueue.
        assert!(ping_should_enqueue(Some(1_000), Some(1_051), true));
    }

    #[test]
    fn ping_omitted_count_on_fresh_repo_does_not_enqueue() {
        // Regression: an unreadable count is omitted (None), NOT coerced to
        // 0. A known + fresh repo with no count hint must rely on age-based
        // freshness only — never treat the missing field as max drift.
        assert!(!ping_should_enqueue(Some(1_000), None, true));
        assert!(!ping_should_enqueue(Some(500_000), None, true));
        // But a missing count on a stale-by-age repo still refreshes.
        assert!(ping_should_enqueue(Some(1_000), None, false));
    }

    #[test]
    fn ping_body_omitted_stars_deserializes_to_none() {
        // The extension omits `stars` when the DOM count is unreadable; the
        // backend must see None (not 0) so the drift logic can't force a
        // refetch of a fresh repo.
        let body: PingBody =
            serde_json::from_str(r#"{"owner":"rust-lang","repo":"rust"}"#).unwrap();
        assert_eq!(body.stars, None);
        let with_count: PingBody =
            serde_json::from_str(r#"{"owner":"a","repo":"b","stars":123}"#).unwrap();
        assert_eq!(with_count.stars, Some(123));
    }

    #[test]
    fn ping_threshold_uses_two_percent_for_large_repos() {
        // 100k stars → 2% = 2000 dominates the 50 floor.
        assert!(!ping_count_drifted(100_000, 101_500)); // within 2%
        assert!(ping_count_drifted(100_000, 103_000)); // beyond 2%
    }

    #[test]
    fn ping_threshold_uses_floor_for_small_repos() {
        // 100 stars → 2% = 2, but floor is 50, so <=50 drift is fine.
        assert!(!ping_count_drifted(100, 150));
        assert!(ping_count_drifted(100, 151));
    }

    #[test]
    fn ping_drift_is_symmetric() {
        // A drop in count (cache higher than reported) also triggers.
        assert!(ping_count_drifted(1_000, 900));
        assert!(!ping_count_drifted(1_000, 960));
    }

    #[test]
    fn range_spec_parses_and_rejects() {
        // Valid window + rebase flag.
        let s = parse_range_spec(Some("2020-01-01"), Some("2020-12-31"), Some("1")).unwrap();
        assert!(s.rebase);
        assert_eq!(s.key(), "r:2020-01-01..2020-12-31|rb:1");
        // Unset → noop spec.
        let s = parse_range_spec(None, None, None).unwrap();
        assert!(s.is_noop());
        // rebase=true also accepted; anything else is off.
        assert!(parse_range_spec(None, None, Some("true")).unwrap().rebase);
        assert!(!parse_range_spec(None, None, Some("yes")).unwrap().rebase);
        // Invalid dates and from>to are 400s.
        assert!(parse_range_spec(Some("garbage"), None, None).is_err());
        assert!(parse_range_spec(Some("2021-01-01"), Some("2020-01-01"), None).is_err());
    }

    #[test]
    fn range_spec_errors_are_bad_request() {
        let err = parse_range_spec(Some("nope"), None, None).unwrap_err();
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
        let err = parse_range_spec(Some("2021-01-01"), Some("2020-01-01"), None).unwrap_err();
        assert_eq!(err.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn chart_query_range_spec_flows_through() {
        let q = ChartQuery {
            from: Some("2020-06-01".into()),
            to: Some("2020-06-01".into()),
            rebase: Some("1".into()),
            ..ChartQuery::default()
        };
        let spec = q.range_spec().unwrap();
        assert!(spec.rebase);
        assert_eq!(spec.key(), "r:2020-06-01..2020-06-01|rb:1");
        // Invalid range surfaces as an error from the query helper too.
        let bad = ChartQuery {
            from: Some("2020-13-99".into()),
            ..ChartQuery::default()
        };
        assert!(bad.range_spec().is_err());
    }

    #[test]
    fn chart_animation_is_explicit_and_gif_ignores_svg_flag() {
        let static_query = ChartQuery {
            motion: Some("draw".into()),
            ..ChartQuery::default()
        };
        let animated_query = ChartQuery {
            animate: Some("1".into()),
            motion: Some("DRAW".into()),
            ..ChartQuery::default()
        };
        assert!(!static_query.opts().animate);
        assert!(animated_query.opts().animate);
        assert_ne!(static_query.opts_key(), animated_query.opts_key());
        assert_eq!(
            static_query.series_opts_key(),
            animated_query.series_opts_key(),
            "animate is SVG-only and cannot fragment GIF output"
        );
        assert_eq!(static_query.gif_motion().unwrap(), "draw");
        assert_eq!(animated_query.gif_motion().unwrap(), "draw");
        // Absent → the looping wave default; unknown values stay a 400.
        assert_eq!(ChartQuery::default().gif_motion().unwrap(), "wave");
        let wave = ChartQuery {
            motion: Some("WAVE".into()),
            ..ChartQuery::default()
        };
        assert_eq!(wave.gif_motion().unwrap(), "wave");
        let unknown = ChartQuery {
            motion: Some("sparkle".into()),
            ..ChartQuery::default()
        };
        assert!(unknown.gif_motion().is_err());
    }

    /// The comparison GIF is still unless the race is asked for by name,
    /// and every option that changes a race frame changes its cache key.
    #[test]
    fn overlay_race_is_explicit_and_keyed_on_every_frame_option() {
        assert!(!ChartQuery::default().overlay_gif_races());
        let race = ChartQuery {
            repos: Some("a/b,c/d".into()),
            motion: Some(" Race ".into()),
            ..ChartQuery::default()
        };
        assert!(race.overlay_gif_races());
        // Existing embeds pass values this route ignored; they stay still.
        for other in ["wave", "draw", "", "sparkle"] {
            let q = ChartQuery {
                motion: Some(other.into()),
                ..ChartQuery::default()
            };
            assert!(!q.overlay_gif_races(), "{other}");
        }

        let key = |q: &ChartQuery, theme: &crate::theme::Theme, revision: &str| {
            let pairs = parse_overlay_repos(q.repos.as_deref()).unwrap();
            overlay_race_key(&pairs, theme, q, &q.range_spec().unwrap(), revision)
        };
        let light = &crate::theme::LIGHT;
        let base = key(&race, light, "d:2:1:10");
        assert!(base.contains("motion:race") && base.contains(RENDER_REVISION));
        let variants = [
            ChartQuery {
                type_: Some("timeline".into()),
                ..race.clone()
            },
            ChartQuery {
                log: Some("1".into()),
                ..race.clone()
            },
            ChartQuery {
                from: Some("2025-01-01".into()),
                ..race.clone()
            },
            ChartQuery {
                to: Some("2025-12-31".into()),
                ..race.clone()
            },
            ChartQuery {
                from: Some("2025-01-01".into()),
                rebase: Some("1".into()),
                ..race.clone()
            },
            ChartQuery {
                repos: Some("a/b,c/d,e/f".into()),
                ..race.clone()
            },
        ];
        for variant in &variants {
            assert_ne!(key(variant, light, "d:2:1:10"), base, "{variant:?}");
        }
        assert_ne!(key(&race, &crate::theme::DARK, "d:2:1:10"), base);
        assert_ne!(key(&race, light, "d:2:2:11"), base, "new data, new key");
        // `animate` is SVG-only and cannot change a GIF frame.
        let animated = ChartQuery {
            animate: Some("1".into()),
            ..race.clone()
        };
        assert_eq!(key(&animated, light, "d:2:1:10"), base);
        // Slugs are case-folded before they key anything.
        let shouted = ChartQuery {
            repos: Some("A/B,C/D".into()),
            ..race.clone()
        };
        assert_eq!(key(&shouted, light, "d:2:1:10"), base);
    }

    #[test]
    fn gif_query_supports_existing_chart_geometry_and_range_options() {
        let q = ChartQuery {
            theme: Some("dark".into()),
            type_: Some("timeline".into()),
            log: Some("1".into()),
            from: Some("2026-01-01".into()),
            to: Some("2026-02-01".into()),
            rebase: Some("1".into()),
            motion: Some("draw".into()),
            ..ChartQuery::default()
        };
        assert!(theme_for(q.theme.as_deref()).dark);
        assert_eq!(q.opts().axis, TimeAxis::Timeline);
        assert!(q.opts().log_y);
        assert!(q.range_spec().unwrap().rebase);
        assert_eq!(q.gif_motion().unwrap(), "draw");
        assert!(
            !theme_for(ChartQuery::default().theme.as_deref()).dark,
            "GIF/SVG default theme is light: the drawing is graphite on paper, \
             and ?theme=dark opts into the second print"
        );
    }

    /// The rank badge and the metrics badge share a URL; the type must be
    /// part of every cache key or one would be served for the other.
    #[test]
    fn badge_cache_key_carries_the_type() {
        let theme = theme_for(None);
        let metrics = BadgeQuery::default();
        let rank = BadgeQuery {
            type_: Some("rank".to_string()),
            ..BadgeQuery::default()
        };
        assert_ne!(metrics.key_fragment(theme), rank.key_fragment(theme));
        assert!(rank.key_fragment(theme).contains("|t:rank|"));
    }

    #[test]
    fn card_flag_parsing() {
        assert!(flag_on(Some("1")));
        assert!(flag_on(Some("true")));
        assert!(!flag_on(Some("0")));
        assert!(!flag_on(Some("yes")));
        assert!(!flag_on(None));
    }

    #[test]
    fn card_user_options_defaults() {
        let o = CardQuery::default().user_options();
        assert!(o.show_icons); // icons default ON (unlike GRS)
        assert!(!o.hide_rank);
        assert!(!o.animate);
        assert_eq!(o.width, crate::cards::USER_CARD_DEFAULT_WIDTH);
        assert_eq!(o.number_format, crate::cards::NumberFormat::Short);
    }

    #[test]
    fn card_user_options_overrides_and_clamps() {
        let q = CardQuery {
            hide_rank: Some("1".into()),
            card_width: Some(100), // below the hide_rank floor
            show_icons: Some("0".into()),
            number_format: Some("long".into()),
            rank_icon: Some("Percentile".into()),
            ..CardQuery::default()
        };
        let o = q.user_options();
        assert!(o.hide_rank);
        assert!(o.rank_icon_percentile); // case-insensitive
        assert!(!o.show_icons);
        assert_eq!(o.width, crate::cards::USER_CARD_NORANK_WIDTH); // clamped up
        assert_eq!(o.number_format, crate::cards::NumberFormat::Long);
    }

    #[test]
    fn card_repo_options_width_clamp() {
        let q = CardQuery {
            card_width: Some(10_000),
            ..CardQuery::default()
        };
        assert_eq!(q.repo_options().width, 800); // repo-card max
        assert_eq!(
            CardQuery::default().repo_options().width,
            crate::cards::REPO_CARD_DEFAULT_WIDTH
        );
    }

    #[test]
    fn og_star_total_uses_metadata_when_timeline_is_unavailable() {
        assert_eq!(best_og_star_total(&[], Some(246_580)), Some(246_580));
        assert_eq!(best_og_star_total(&[], Some(-1)), None);
        assert_eq!(best_og_star_total(&[], None), None);

        let series = vec![Point {
            at: chrono::DateTime::UNIX_EPOCH,
            stars: 120,
        }];
        assert_eq!(best_og_star_total(&series, Some(125)), Some(125));
        assert_eq!(best_og_star_total(&series, Some(100)), Some(120));
    }

    #[test]
    fn card_key_fragment_is_injective_and_theme_aware() {
        // A crafted hide= value that embeds another param's spelling must
        // not collide with the honestly-split query (length prefixes make
        // the encoding injective).
        let crafted = CardQuery {
            hide: Some("a|s:1:b".into()),
            ..CardQuery::default()
        };
        let honest = CardQuery {
            hide: Some("a".into()),
            show: Some("b".into()),
            ..CardQuery::default()
        };
        let t = &crate::theme::LIGHT;
        assert_ne!(crafted.key_fragment(t), honest.key_fragment(t));
        // Theme flips the key; identical queries share it.
        let q = CardQuery::default();
        assert_ne!(
            q.key_fragment(&crate::theme::LIGHT),
            q.key_fragment(&crate::theme::DARK)
        );
        assert_eq!(q.key_fragment(t), q.key_fragment(t));
    }

    #[test]
    fn earned_badges_require_current_and_distributed_evidence() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 7, 22).unwrap();
        let badges = evaluate_repo_badges(
            &RepoBadgeEvidence {
                latest_commit: Some(today - chrono::Duration::days(2)),
                commits_30d: 18,
                contributor_commits: vec![40, 35, 25, 10, 5, 5],
                stars_30d: Some(125),
                total_stars: 4_000,
                analysis_complete: true,
                stars_complete: true,
            },
            today,
        );
        assert!(badges.iter().all(|badge| badge.earned));
        assert_eq!(badges[1].detail, "6 contributors");
    }

    #[test]
    fn earned_badges_do_not_turn_unknown_data_into_an_award() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 7, 22).unwrap();
        let badges = evaluate_repo_badges(&RepoBadgeEvidence::default(), today);
        assert!(badges.iter().all(|badge| !badge.earned));
        assert!(badges.iter().all(|badge| badge.pending));
        assert_eq!(badges[0].detail, "analysis pending");
        assert_eq!(badges[2].detail, "collecting star data");
    }

    /// The badge a README carries states a held qualification or a pending
    /// read, never a lapsed one: the least favourable evidence still letters
    /// nothing that grades the project.
    #[test]
    fn earned_badges_never_grade_the_project() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 7, 22).unwrap();
        let lapsed = RepoBadgeEvidence {
            latest_commit: Some(today - chrono::Duration::days(400)),
            commits_30d: 0,
            contributor_commits: vec![900, 3],
            stars_30d: Some(0),
            total_stars: 4_000,
            analysis_complete: true,
            stars_complete: true,
        };
        let readiness = ContributorReadinessSignal {
            present: 5,
            total: 13,
            ready: false,
        };
        let mut badges = evaluate_repo_badges(&lapsed, today);
        badges.extend(evaluate_repo_badges(&RepoBadgeEvidence::default(), today));
        badges.push(contributor_ready_badge(Some(&readiness)));
        badges.push(contributor_ready_badge(None));
        assert_eq!(badges[6].detail, "5/13 project guides");
        assert!(badges[7].pending);
        for badge in badges {
            for earned in [true, false] {
                let svg = crate::badge::render_signal_badge(
                    badge.label,
                    &badge.detail,
                    earned,
                    &crate::theme::LIGHT,
                    false,
                );
                assert_eq!(
                    crate::safe_copy::banned_words(&format!("{} {svg}", badge.detail)),
                    Vec::<&str>::new(),
                    "{} badge",
                    badge.id
                );
            }
        }
    }

    #[test]
    fn cidr_parses_and_matches_v4() {
        let c = Cidr::parse("10.0.0.0/8").unwrap();
        assert!(c.contains("10.1.2.3".parse().unwrap()));
        assert!(c.contains("10.255.255.255".parse().unwrap()));
        assert!(!c.contains("11.0.0.1".parse().unwrap()));
        assert!(!c.contains("192.168.1.1".parse().unwrap()));
    }

    #[test]
    fn cidr_bare_address_is_host_route() {
        let c = Cidr::parse("127.0.0.1").unwrap();
        assert!(c.contains("127.0.0.1".parse().unwrap()));
        assert!(!c.contains("127.0.0.2".parse().unwrap()));
    }

    #[test]
    fn cidr_parses_v6() {
        let c = Cidr::parse("2606:4700::/32").unwrap();
        assert!(c.contains("2606:4700:1::1".parse().unwrap()));
        assert!(!c.contains("2400:cb00::1".parse().unwrap()));
    }

    #[test]
    fn cidr_rejects_garbage() {
        assert!(Cidr::parse("").is_none());
        assert!(Cidr::parse("not-an-ip").is_none());
        assert!(Cidr::parse("10.0.0.0/99").is_none());
        assert!(Cidr::parse("10.0.0.0/abc").is_none());
    }

    #[test]
    fn v4_prefix_match_zero_is_everything() {
        assert!(v4_prefix_match(
            "0.0.0.0".parse().unwrap(),
            "203.0.113.9".parse().unwrap(),
            0
        ));
    }

    #[test]
    fn peer_is_trusted_honors_defaults() {
        // With TRUSTED_PROXIES unset the defaults apply: loopback +
        // RFC1918 + Cloudflare ranges trusted; a random public IP isn't.
        // (This test reads the process-wide OnceLock; it asserts only on
        // the default set, which is stable when the env var is absent.)
        if std::env::var("TRUSTED_PROXIES").is_err() {
            assert!(peer_is_trusted("127.0.0.1".parse().unwrap()));
            assert!(peer_is_trusted("10.1.2.3".parse().unwrap()));
            assert!(peer_is_trusted("192.168.0.5".parse().unwrap()));
            // A Cloudflare range.
            assert!(peer_is_trusted("104.16.0.1".parse().unwrap()));
            // A random public IP is NOT a trusted proxy.
            assert!(!peer_is_trusted("203.0.113.9".parse().unwrap()));
            // v4-mapped loopback normalizes to v4 and matches.
            assert!(peer_is_trusted("::ffff:127.0.0.1".parse().unwrap()));
        }
    }

    fn request_with(peer: Option<&str>, headers: &[(&str, &str)]) -> axum::http::Request<()> {
        let mut request = axum::http::Request::new(());
        for (name, value) in headers {
            request.headers_mut().insert(
                axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_str(value).unwrap(),
            );
        }
        if let Some(peer) = peer {
            let addr: SocketAddr = peer.parse().unwrap();
            request.extensions_mut().insert(ConnectInfo(addr));
        }
        request
    }

    /// The admission key policy: forwarding headers are honored ONLY from a
    /// trusted proxy peer; a direct client cannot spoof a fresh bucket.
    #[test]
    fn key_extraction_gates_forwarding_headers_on_trusted_peer() {
        if std::env::var("TRUSTED_PROXIES").is_ok() {
            return; // policy depends on the process-wide default set
        }
        // Trusted (loopback) peer: cf-connecting-ip wins.
        let req = request_with(
            Some("127.0.0.1:9999"),
            &[("cf-connecting-ip", "203.0.113.7")],
        );
        assert_eq!(
            CloudflareIpKeyExtractor.extract(&req),
            Some("203.0.113.7".parse().unwrap())
        );
        // Trusted peer without cf-connecting-ip: XFF chain applies.
        let req = request_with(
            Some("10.0.0.2:9999"),
            &[("x-forwarded-for", "198.51.100.4, 10.0.0.2")],
        );
        assert_eq!(
            CloudflareIpKeyExtractor.extract(&req),
            Some("198.51.100.4".parse().unwrap())
        );
        // Trusted peer, no headers at all: the peer itself keys the bucket.
        let req = request_with(Some("192.168.1.9:1234"), &[]);
        assert_eq!(
            CloudflareIpKeyExtractor.extract(&req),
            Some("192.168.1.9".parse().unwrap())
        );
        // UNTRUSTED public peer: every forwarding header is ignored.
        let req = request_with(
            Some("203.0.113.50:443"),
            &[
                ("cf-connecting-ip", "1.2.3.4"),
                ("x-forwarded-for", "5.6.7.8"),
            ],
        );
        assert_eq!(
            CloudflareIpKeyExtractor.extract(&req),
            Some("203.0.113.50".parse().unwrap())
        );
    }

    #[test]
    fn smart_header_ip_prefers_xff_then_real_ip_then_forwarded() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("garbage, 198.51.100.1"),
        );
        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.2"));
        headers.insert(
            header::FORWARDED,
            HeaderValue::from_static("for=198.51.100.3"),
        );
        // First parseable XFF entry wins even after junk.
        assert_eq!(
            smart_header_ip(&headers),
            Some("198.51.100.1".parse().unwrap())
        );
        headers.remove("x-forwarded-for");
        assert_eq!(
            smart_header_ip(&headers),
            Some("198.51.100.2".parse().unwrap())
        );
        headers.remove("x-real-ip");
        assert_eq!(
            smart_header_ip(&headers),
            Some("198.51.100.3".parse().unwrap())
        );
        headers.remove(header::FORWARDED);
        assert_eq!(smart_header_ip(&headers), None);
    }

    #[test]
    fn forwarded_header_parses_rfc7239_identifiers() {
        assert_eq!(
            forwarded_header_ip("for=192.0.2.60;proto=http;by=203.0.113.43"),
            Some("192.0.2.60".parse().unwrap())
        );
        assert_eq!(
            forwarded_header_ip("for=\"192.0.2.60:4711\""),
            Some("192.0.2.60".parse().unwrap())
        );
        assert_eq!(
            forwarded_header_ip("For=\"[2001:db8:cafe::17]:4711\""),
            Some("2001:db8:cafe::17".parse().unwrap())
        );
        assert_eq!(
            forwarded_header_ip("for=\"[2001:db8:cafe::17]\""),
            Some("2001:db8:cafe::17".parse().unwrap())
        );
        // Obfuscated and unknown identifiers are skipped, later ones used.
        assert_eq!(
            forwarded_header_ip("for=_hidden, for=192.0.2.61"),
            Some("192.0.2.61".parse().unwrap())
        );
        assert_eq!(forwarded_header_ip("for=unknown"), None);
        assert_eq!(forwarded_header_ip("proto=https"), None);
    }

    #[test]
    fn too_many_requests_preserves_governor_envelope() {
        let response = too_many_requests(7);
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response.headers().get(header::RETRY_AFTER).unwrap(),
            &HeaderValue::from_static("7")
        );
        assert_eq!(
            response.headers().get("x-ratelimit-after").unwrap(),
            &HeaderValue::from_static("7")
        );
    }

    #[test]
    fn server_busy_response_preserves_public_cors() {
        let response = server_busy();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .unwrap(),
            &HeaderValue::from_static("*")
        );
        assert_eq!(
            response.headers().get(header::RETRY_AFTER).unwrap(),
            &HeaderValue::from_static("2")
        );
    }

    #[test]
    fn expected_tombstones_do_not_degrade_readiness() {
        let mut pipeline = PipelineSignals {
            worker_online: true,
            worker_last_seen: None,
            histories_complete: 0,
            histories_pending: 0,
            star_jobs_active: 0,
            star_jobs_retrying: 0,
            star_jobs_dead: 0,
            star_jobs_tombstoned: 1,
            analysis_jobs_active: 0,
            analysis_jobs_retrying: 0,
            analysis_jobs_dead: 0,
            analysis_jobs_tombstoned: 1,
            oldest_star_job_seconds: 0,
            oldest_analysis_job_seconds: 0,
        };
        assert!(!pipeline.degraded());

        pipeline.star_jobs_dead = 1;
        assert!(pipeline.degraded());

        pipeline.star_jobs_dead = 0;
        pipeline.worker_online = false;
        pipeline.analysis_jobs_active = 1;
        assert!(pipeline.degraded());
    }

    // Profile-level stats

    #[test]
    fn profile_stat_filenames_dispatch_known_charts_only() {
        assert!(matches!(
            parse_user_stat_filename("commit-activity.svg"),
            Some((UserStatKind::CommitActivity, UserStatFormat::Svg))
        ));
        assert!(matches!(
            parse_user_stat_filename("commit-trend.png"),
            Some((
                UserStatKind::CommitTrend,
                UserStatFormat::Raster(crate::raster::RasterFormat::Png)
            ))
        ));
        assert!(matches!(
            parse_user_stat_filename("languages.webp"),
            Some((
                UserStatKind::Languages,
                UserStatFormat::Raster(crate::raster::RasterFormat::Webp)
            ))
        ));
        assert!(matches!(
            parse_user_stat_filename("contributions.svg"),
            Some((UserStatKind::Contributions, UserStatFormat::Svg))
        ));
        assert!(matches!(
            parse_user_stat_filename("languages.gif"),
            Some((UserStatKind::Languages, UserStatFormat::Gif))
        ));
        // Unknown chart names and formats are 400s, never a silent default.
        assert!(parse_user_stat_filename("bus-factor.svg").is_none());
        assert!(parse_user_stat_filename("languages").is_none());
    }

    /// The embed attribution footer is on by default and only dropped for
    /// an explicit in-app render — a README asset must always carry it.
    #[test]
    fn profile_stat_in_app_context_is_explicit() {
        let embed = UserStatQuery {
            theme: None,
            animate: None,
            ground: None,
            context: None,
        };
        assert!(!embed.in_app());
        assert!(
            !UserStatQuery {
                context: Some("readme".into()),
                ..embed
            }
            .in_app()
        );
        assert!(
            UserStatQuery {
                theme: None,
                animate: None,
                ground: None,
                context: Some("app".into()),
            }
            .in_app()
        );
    }

    /// Profile charts share the media cache policy: a not-yet-analyzed
    /// profile rides the short TTL so the embed self-heals, a rendered
    /// one rides the 4h edge policy, and both revalidate on a strong ETag.
    #[tokio::test]
    async fn profile_stat_media_policy_and_revalidation() {
        let none = HeaderMap::new();
        let pending = user_stat_svg_response(&none, "<svg>pending</svg>".into(), true, true);
        assert_eq!(
            pending.headers().get(header::CACHE_CONTROL).unwrap(),
            &card_cache_control(true)
        );

        let ready = user_stat_svg_response(&none, "<svg>ready</svg>".into(), false, true);
        assert_eq!(
            ready.headers().get(header::CACHE_CONTROL).unwrap(),
            &card_cache_control(false)
        );
        let etag = ready.headers().get(header::ETAG).unwrap().clone();

        let mut revalidate = HeaderMap::new();
        revalidate.insert(header::IF_NONE_MATCH, etag.clone());
        let not_modified =
            user_stat_svg_response(&revalidate, "<svg>ready</svg>".into(), false, true);
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(not_modified.headers().get(header::ETAG).unwrap(), &etag);
        let body = axum::body::to_bytes(not_modified.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(body.is_empty(), "304 must carry no body");

        // The in-app variant must be a distinct representation, so its
        // ETag cannot collide with the branded README bytes.
        let in_app = user_stat_svg_response(&none, "<svg>ready</svg>".into(), false, false);
        assert_ne!(in_app.headers().get(header::ETAG).unwrap(), &etag);
    }

    async fn cleanup_profile_rows(state: &ApiState, prefix: &str) {
        let like = format!("{prefix}%");
        for statement in [
            "DELETE FROM repo_commit_days WHERE repo LIKE $1",
            "DELETE FROM repo_author_stats WHERE repo LIKE $1",
            "DELETE FROM repo_lines WHERE repo LIKE $1",
            "DELETE FROM repo_history WHERE repo LIKE $1",
            "DELETE FROM repos WHERE repo LIKE $1",
        ] {
            sqlx::query(statement)
                .bind(&like)
                .execute(&state.analyzer.cache.db().pool)
                .await
                .expect("cleanup");
        }
    }

    /// The profile report is Postgres-only and every code-derived number
    /// is gated on a completed analysis pass. This exercises the whole
    /// aggregate: owned totals, authored commits, the language footprint,
    /// the star and recent-activity rankings, and the maintenance signal
    /// (bus factor per owned repo, bots excluded).
    #[tokio::test]
    async fn profile_stats_aggregate_owned_repos_from_postgres() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let login = format!("gitdebtprofile{}", std::process::id());
        let pool = &state.analyzer.cache.db().pool;
        cleanup_profile_rows(&state, &format!("{login}/")).await;

        let solo = format!("{login}/solo");
        let shared = format!("{login}/shared");
        for (repo, stars, forks) in [(&solo, 120i64, 7i64), (&shared, 40, 2)] {
            sqlx::query(
                "INSERT INTO repos (repo, star_count, forks_count, metadata_fetched_at) \
                 VALUES ($1, $2, $3, NOW())",
            )
            .bind(repo)
            .bind(stars)
            .bind(forks)
            .execute(pool)
            .await
            .expect("seed repo");
        }

        // Nothing analyzed yet: the charts must report "pending" so their
        // embeds ride the short TTL and never pin an empty frame.
        assert!(
            user_stat_revision(pool, &login).await.unwrap().is_none(),
            "revision must be absent until an analysis pass completes"
        );
        let cold = load_user_stats(state.analyzer.cache.db(), &login)
            .await
            .expect("cold stats");
        assert!(!cold.ready);
        assert_eq!(cold.repos_tracked, 2);
        assert_eq!(cold.total_stars, 160);

        // Star history only for `solo`, through the atomic writer that flips
        // completeness — `shared` stays incomplete, so it must come back
        // with no sparkline at all rather than a partial one.
        use chrono::TimeZone;
        let events: Vec<(i64, chrono::DateTime<chrono::Utc>)> = (0..6)
            .map(|i| {
                (
                    i + 1,
                    chrono::Utc
                        .timestamp_opt(1_600_000_000 + i * 40 * 86_400, 0)
                        .unwrap(),
                )
            })
            .collect();
        state
            .analyzer
            .cache
            .put_repo_star_days(
                &solo,
                &crate::star_history::days_of(events.iter().map(|(_, at)| *at)),
            )
            .await
            .expect("seed star history");
        // The writer denormalizes star_count from the events it just wrote;
        // restore the metadata headline the rest of the assertions use.
        sqlx::query(
            "UPDATE repos SET star_count = 120, forks_count = 7, metadata_fetched_at = NOW() \
             WHERE repo = $1",
        )
        .bind(&solo)
        .execute(pool)
        .await
        .expect("restore metadata");

        for (repo, commits) in [(&solo, 300i64), (&shared, 100)] {
            sqlx::query(
                "INSERT INTO repo_history (repo, last_analyzed_at, total_commits) \
                 VALUES ($1, NOW(), $2)",
            )
            .bind(repo)
            .bind(commits)
            .execute(pool)
            .await
            .expect("seed history");
        }
        // solo: one human carries >50%. shared: two humans split it evenly,
        // so half of the authorship needs both. The bot row must not tip
        // either verdict.
        for (repo, email, name, gh_login, commits) in [
            (&solo, "solo@example.com", "Solo", Some(&login), 280i64),
            (&solo, "helper@example.com", "Helper", None, 20),
            (&shared, "a@example.com", "A", Some(&login), 50),
            (&shared, "b@example.com", "B", None, 50),
            (&shared, "bot@example.com", "renovate[bot]", None, 900),
        ] {
            sqlx::query(
                "INSERT INTO repo_author_stats \
                     (repo, author_email, author_name, github_login, commits, first_commit_at) \
                 VALUES ($1, $2, $3, $4, $5, TIMESTAMPTZ '2019-04-02T00:00:00Z')",
            )
            .bind(repo)
            .bind(email)
            .bind(name)
            .bind(gh_login)
            .bind(commits)
            .execute(pool)
            .await
            .expect("seed author");
        }
        sqlx::query(
            "INSERT INTO repo_lines (repo, language, files, lines_code, lines_blank, lines_comment) \
             VALUES ($1, 'Rust', 10, 5000, 200, 300), ($2, 'Rust', 4, 1000, 50, 60), \
                    ($2, 'TypeScript', 6, 2000, 100, 120)",
        )
        .bind(&solo)
        .bind(&shared)
        .execute(pool)
        .await
        .expect("seed lines");
        sqlx::query(
            "INSERT INTO repo_commit_days (repo, day, commits) \
             VALUES ($1, CURRENT_DATE - 3, 4), ($1, CURRENT_DATE - 2, 6), \
                    ($2, CURRENT_DATE - 1, 3)",
        )
        .bind(&shared)
        .bind(&solo)
        .execute(pool)
        .await
        .expect("seed commit days");
        sqlx::query(
            "INSERT INTO repo_author_commit_days (repo, author_email, day, commits) \
             VALUES ($1, 'a@example.com', CURRENT_DATE - 3, 4), \
                    ($1, 'a@example.com', CURRENT_DATE - 2, 6), \
                    ($2, 'solo@example.com', CURRENT_DATE - 1, 3)",
        )
        .bind(&shared)
        .bind(&solo)
        .execute(pool)
        .await
        .expect("seed author commit days");

        let stats = load_user_stats(state.analyzer.cache.db(), &login)
            .await
            .expect("stats");
        assert!(stats.ready);
        assert_eq!(stats.repos_tracked, 2);
        assert_eq!(stats.repos_analyzed, 2);
        assert_eq!(stats.total_stars, 160);
        assert_eq!(stats.total_forks, 9);
        assert_eq!(stats.analyzed_commits, 400);
        // Only the rows carrying this login count as authored work.
        assert_eq!(stats.authored_commits, 330);
        assert_eq!(stats.contributed_repos, 2);
        assert_eq!(stats.owned_contributed_repos, 2);
        assert_eq!(stats.external_contributed_repos, 0);
        assert_eq!(stats.owned_authored_commits, 330);
        assert_eq!(stats.external_authored_commits, 0);
        assert!(stats.visionary_repos.is_empty());
        assert_eq!(stats.since_year, Some(2019));
        assert_eq!(stats.solo_maintained, 1);
        assert_eq!(stats.shared_maintained, 1);

        // Language footprint sums across owned repos, biggest first.
        assert_eq!(stats.languages.len(), 2);
        assert_eq!(stats.languages[0].language, "Rust");
        assert_eq!(stats.languages[0].code, 6000);
        assert_eq!(stats.languages[1].language, "TypeScript");

        // Star ranking and recent-activity ranking are independent orders.
        assert_eq!(stats.top_repos[0].repo, solo);
        assert_eq!(stats.top_repos[0].stars, 120);
        assert_eq!(stats.top_repos[0].commits, 300);
        // Sparklines are cumulative and gated on confirmed-complete history.
        assert_eq!(stats.top_repos[0].spark.last().copied(), Some(6));
        assert!(
            stats.top_repos[0]
                .spark
                .windows(2)
                .all(|pair| pair[1] >= pair[0]),
            "a cumulative star series never decreases"
        );
        assert!(
            stats.top_repos[1].spark.is_empty(),
            "incomplete history must not draw a sparkline"
        );
        assert_eq!(stats.active_repos[0].repo, shared);
        assert_eq!(stats.active_repos[0].commits_recent, 10);

        let total_days: i64 = stats.commit_days.iter().map(|d| d.value).sum();
        assert_eq!(total_days, 13);
        assert_eq!(stats.commit_streak.current_days, 3);
        assert_eq!(stats.commit_streak.longest_days, 3);
        assert_eq!(stats.commit_streak.tiers.len(), 5);
        assert!(stats.commit_streak.tiers.iter().all(|tier| !tier.earned));

        // The JSON contract carries both public earned-state data and the
        // stable locked ladder used only when `/api/me` identifies the owner.
        let shape = serde_json::to_value(&stats).expect("serialize profile stats");
        assert_eq!(shape["commit_streak"]["current_days"], 3);
        assert_eq!(shape["commit_streak"]["longest_days"], 3);
        assert_eq!(shape["commit_streak"]["tiers"][0]["days"], 7);
        assert_eq!(shape["commit_streak"]["tiers"][4]["key"], "year-in-motion");
        assert_eq!(shape["commit_streak"]["tiers"][4]["earned"], false);

        // A completed pass yields a revision, and the render revision moves
        // with the data so a stale chart can never outlive it.
        let revision = user_stat_revision(pool, &login)
            .await
            .unwrap()
            .expect("revision after analysis");
        assert!(revision.contains("n2"));
        assert!(revision.contains("c400"));
        sqlx::query("UPDATE repo_history SET total_commits = 301 WHERE repo = $1")
            .bind(&solo)
            .execute(pool)
            .await
            .expect("bump commits");
        let next = user_stat_revision(pool, &login)
            .await
            .unwrap()
            .expect("revision after bump");
        assert_ne!(revision, next);

        // Every profile chart renders deterministically from that state.
        for kind in [
            UserStatKind::CommitActivity,
            UserStatKind::CommitTrend,
            UserStatKind::Languages,
            UserStatKind::Contributions,
        ] {
            let first = render_user_stat_svg(&state, &login, kind, &crate::theme::DARK)
                .await
                .expect("render");
            let second = render_user_stat_svg(&state, &login, kind, &crate::theme::DARK)
                .await
                .expect("render");
            assert_eq!(first, second, "{} must be deterministic", kind.key());
            assert!(first.starts_with("<svg"));
        }

        cleanup_profile_rows(&state, &format!("{login}/")).await;
    }

    #[tokio::test]
    async fn visionary_requires_complete_history_strict_five_x_growth_and_512_stars() {
        let Some(state) = test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        use chrono::TimeZone;

        let login = format!("visionary{}", std::process::id());
        let breakout = format!("outside{}/breakout", std::process::id());
        let early = format!("outside{}/early", std::process::id());
        let repos = vec![breakout.clone(), early.clone()];
        let pool = &state.analyzer.cache.db().pool;

        for repo in &repos {
            for statement in [
                "DELETE FROM repo_author_stats WHERE repo = $1",
                "DELETE FROM repo_star_days WHERE repo = $1",
                "DELETE FROM repo_stargazers WHERE repo = $1",
                "DELETE FROM repo_star_arrivals WHERE repo = $1",
                "DELETE FROM repos WHERE repo = $1",
            ] {
                sqlx::query(statement)
                    .bind(repo)
                    .execute(pool)
                    .await
                    .expect("clean visionary fixture");
            }
        }

        for (repo, current, stars_at_first) in [
            (&breakout, 1001_i64, 200_usize),
            (&early, 512_i64, 20_usize),
        ] {
            let events: Vec<(i64, chrono::DateTime<chrono::Utc>)> = (0..current)
                .map(|index| {
                    (
                        index + 1,
                        Utc.timestamp_opt(1_500_000_000 + index * 86_400, 0)
                            .unwrap(),
                    )
                })
                .collect();
            state
                .analyzer
                .cache
                .put_repo_star_days(
                    repo,
                    &crate::star_history::days_of(events.iter().map(|(_, at)| *at)),
                )
                .await
                .expect("seed complete history");
            sqlx::query(
                "UPDATE repos SET star_count = $2, metadata_fetched_at = NOW() WHERE repo = $1",
            )
            .bind(repo)
            .bind(current)
            .execute(pool)
            .await
            .expect("seed current stars");
            sqlx::query(
                "INSERT INTO repo_author_stats \
                     (repo, author_email, github_login, commits, first_commit_at) \
                 VALUES ($1, $2, $3, 7, $4)",
            )
            .bind(repo)
            .bind(format!("{login}@example.com"))
            .bind(&login)
            .bind(events[stars_at_first - 1].1)
            .execute(pool)
            .await
            .expect("seed attributed contribution");
        }

        let stats = load_user_stats(state.analyzer.cache.db(), &login)
            .await
            .expect("load visionary profile");
        assert_eq!(stats.owned_contributed_repos, 0);
        assert_eq!(stats.external_contributed_repos, 2);
        assert_eq!(stats.external_authored_commits, 14);
        assert_eq!(stats.visionary_repos.len(), 2);
        assert_eq!(stats.visionary_repos[0].current_stars, 1001);
        assert_eq!(stats.visionary_repos[0].stars_at_first_contribution, 200);
        assert_eq!(stats.visionary_repos[1].current_stars, 512);
        assert_eq!(stats.visionary_repos[1].stars_at_first_contribution, 20);

        sqlx::query(
            "UPDATE repos SET star_count = CASE repo WHEN $1 THEN 1000 ELSE 511 END \
             WHERE repo = ANY($2::text[])",
        )
        .bind(&breakout)
        .bind(&repos)
        .execute(pool)
        .await
        .expect("move below award thresholds");
        assert!(
            load_visionary_repos(pool, &login)
                .await
                .expect("reload thresholds")
                .is_empty()
        );

        for repo in &repos {
            for statement in [
                "DELETE FROM repo_author_stats WHERE repo = $1",
                "DELETE FROM repo_star_days WHERE repo = $1",
                "DELETE FROM repo_stargazers WHERE repo = $1",
                "DELETE FROM repo_star_arrivals WHERE repo = $1",
                "DELETE FROM repos WHERE repo = $1",
            ] {
                sqlx::query(statement)
                    .bind(repo)
                    .execute(pool)
                    .await
                    .expect("remove visionary fixture");
            }
        }
    }
}
