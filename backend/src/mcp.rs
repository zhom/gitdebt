//! The MCP server at `/mcp`: the public API as tools for an agent.
//!
//! Streamable HTTP, stateless and without credentials. Every tool only reads,
//! and answers with the Markdown the site's own surfaces render, so an agent
//! that uses a tool and an agent that fetches a page read the same words.
//!
//! Two generations of the protocol call the same address. From 2026-07-28 on,
//! each request carries its version in `_meta` and there is no handshake;
//! before that, a client opens with `initialize`. A request is served by the
//! rules of the generation it speaks, and nothing is kept between requests.
//!
//! `Origin` is not restricted. The rule that asks for it protects servers that
//! trust their network position or a cookie, and this one has neither: a
//! browser page reads here only what everyone can read.

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use base64::Engine;
use chrono::{Datelike, Days, NaiveDate};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::agent_embeds::{
    EmbedAsset, EmbedGroup, asset_section, profile_embed_assets, readme_link, repo_embed_assets,
    rules_section,
};
use crate::agent_markdown::{fence, table, thousands};
use crate::api::{self, ApiError, ApiState};
use crate::export::{DateRange, DayStat, RangeSpec};
use crate::leaderboard_api::{LeaderboardQuery, leaderboard_markdown};

/// The version without a handshake, then the ones that open with `initialize`.
const STATELESS_VERSION: &str = "2026-07-28";
const HANDSHAKE_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

const VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const SETUP: &str = "https://gitdebt.com/docs/mcp";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const HEADER_MISMATCH: i64 = -32020;
const UNSUPPORTED_VERSION: i64 = -32022;

/// Repositories in one comparison, as on the site.
const MAX_COMPARED: usize = 8;
/// Rows of one star series. More than this is a file, not an answer.
const MAX_ROWS: usize = 400;
const MAX_BOARD_ROWS: i64 = 50;

const INSTRUCTIONS: &str = "gitdebt reads public GitHub repositories: star history by day, and \
health from the commit history (commit cadence, contributors, fix-labelled changes, TODO \
movement). Use get_repository_report first; it answers most questions about one repository. A \
repository nobody asked for before is analyzed on the first call: the answer then says to call \
again. A missing figure is not a zero. Give the user the gitdebt.com link of what you used. \
Docs: https://gitdebt.com/docs.md";

pub(crate) fn router() -> Router<ApiState> {
    Router::new().route("/mcp", post(serve).fallback(post_only))
}

/// A person who opens the address in a browser, or a client that asks for the
/// event stream that this server does not have.
async fn post_only() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST")],
        format!(
            "This is the gitdebt MCP server. An MCP client sends it JSON-RPC with POST.\n\
             Setup: {SETUP}\n"
        ),
    )
}

async fn serve(State(state): State<ApiState>, headers: HeaderMap, body: Bytes) -> Response {
    match read(&headers, &body) {
        Handled::Done(status, message) => reply(status, &message),
        Handled::Accepted => StatusCode::ACCEPTED.into_response(),
        Handled::Call {
            id,
            tool,
            arguments,
        } => {
            let (text, is_error) = match tool.run(&state, arguments).await {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            let result = json!({
                "resultType": "complete",
                "content": [{ "type": "text", "text": text }],
                "isError": is_error,
            });
            reply(StatusCode::OK, &success(&id, result))
        }
    }
}

fn reply(status: StatusCode, message: &Value) -> Response {
    let mut response = (status, message.to_string()).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// What one POST asks for, decided without the database.
enum Handled {
    Done(StatusCode, Value),
    /// A notification: there is nothing to answer.
    Accepted,
    Call {
        id: Value,
        tool: Tool,
        arguments: Value,
    },
}

fn success(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

fn read(headers: &HeaderMap, body: &[u8]) -> Handled {
    let refuse = |id: &Value, code, message: &str, data| {
        Handled::Done(StatusCode::BAD_REQUEST, failure(id, code, message, data))
    };
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return refuse(&Value::Null, PARSE_ERROR, "The body is not JSON.", None);
    };
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return refuse(
            &id,
            INVALID_REQUEST,
            "Send one JSON-RPC request per POST, for example \
             {\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}.",
            None,
        );
    };
    if id.is_null() {
        return Handled::Accepted;
    }
    let params = message.get("params").cloned().unwrap_or(Value::Null);

    let stated = params["_meta"][VERSION_META].as_str();
    if let Some(version) = stated {
        if version != STATELESS_VERSION && !HANDSHAKE_VERSIONS.contains(&version) {
            return refuse(
                &id,
                UNSUPPORTED_VERSION,
                "Unsupported protocol version",
                Some(json!({ "supported": supported_versions(), "requested": version })),
            );
        }
        if version == STATELESS_VERSION
            && let Err(name) = headers_match(headers, method, &params, version)
        {
            return refuse(
                &id,
                HEADER_MISMATCH,
                &format!("The {name} header is missing or does not match the body."),
                None,
            );
        }
    }

    let done = |result| Handled::Done(StatusCode::OK, success(&id, result));
    match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = HANDSHAKE_VERSIONS
                .into_iter()
                .find(|version| *version == asked)
                .unwrap_or(HANDSHAKE_VERSIONS[0]);
            done(json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
                "instructions": INSTRUCTIONS,
            }))
        }
        "server/discover" => done(json!({
            "resultType": "complete",
            "supportedVersions": supported_versions(),
            "capabilities": { "tools": {} },
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info() },
            "instructions": INSTRUCTIONS,
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        })),
        "ping" => done(json!({ "resultType": "complete" })),
        "tools/list" => done(json!({
            "resultType": "complete",
            "tools": Tool::ALL.map(Tool::describe),
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        })),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            match Tool::ALL.into_iter().find(|tool| tool.name() == name) {
                Some(tool) => Handled::Call {
                    id,
                    tool,
                    arguments: match &params["arguments"] {
                        Value::Null => json!({}),
                        arguments => arguments.clone(),
                    },
                },
                None => Handled::Done(
                    StatusCode::OK,
                    failure(
                        &id,
                        INVALID_PARAMS,
                        &format!(
                            "There is no tool with this name. The tools are {}.",
                            Tool::ALL.map(Tool::name).join(", ")
                        ),
                        None,
                    ),
                ),
            }
        }
        _ => {
            // The version without a handshake asks for 404 here. An older
            // client takes a 404 for a server that is gone.
            let status = if stated == Some(STATELESS_VERSION) {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            };
            Handled::Done(
                status,
                failure(
                    &id,
                    METHOD_NOT_FOUND,
                    "This server has tools only. Call tools/list, then tools/call.",
                    None,
                ),
            )
        }
    }
}

fn supported_versions() -> Vec<&'static str> {
    std::iter::once(STATELESS_VERSION)
        .chain(HANDSHAKE_VERSIONS)
        .collect()
}

fn server_info() -> Value {
    json!({
        "name": "gitdebt",
        "title": "gitdebt",
        "version": env!("CARGO_PKG_VERSION"),
        "websiteUrl": "https://gitdebt.com",
    })
}

/// The headers that repeat the body for proxies have to repeat it exactly.
/// The error is the name of the header that does not.
fn headers_match(
    headers: &HeaderMap,
    method: &str,
    params: &Value,
    version: &str,
) -> Result<(), &'static str> {
    let is = |name: &str, wanted: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value == wanted || decoded(value).as_deref() == Some(wanted))
    };
    if !is("mcp-protocol-version", version) {
        return Err("MCP-Protocol-Version");
    }
    if !is("mcp-method", method) {
        return Err("Mcp-Method");
    }
    if method == "tools/call" && !is("mcp-name", params["name"].as_str().unwrap_or_default()) {
        return Err("Mcp-Name");
    }
    Ok(())
}

/// `=?base64?…?=`, the form of a value that is not plain ASCII.
fn decoded(value: &str) -> Option<String> {
    let encoded = value.strip_prefix("=?base64?")?.strip_suffix("?=")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    String::from_utf8(bytes).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    RepositoryReport,
    StarHistory,
    CompareRepositories,
    Profile,
    Leaderboard,
    ReadmeImages,
    CheckReadme,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneRepository {
    repository: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StarHistoryArguments {
    repository: String,
    #[serde(default)]
    interval: Interval,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Interval {
    Day,
    Week,
    #[default]
    Month,
    Year,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompareArguments {
    repositories: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileArguments {
    login: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaderboardArguments {
    #[serde(default)]
    rank_by: RankBy,
    days: Option<i64>,
    language: Option<String>,
    owner: Option<String>,
    created_within_days: Option<i64>,
    limit: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RankBy {
    #[default]
    Stars,
    StarsGained,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadmeImagesArguments {
    repository: Option<String>,
    login: Option<String>,
    image: Option<String>,
}

/// What a tool says: its text, or what went wrong and what to do about it.
/// Both reach the model, so a wrong argument can be put right in the next call.
type Answer = Result<String, String>;

impl Tool {
    const ALL: [Self; 7] = [
        Self::RepositoryReport,
        Self::StarHistory,
        Self::CompareRepositories,
        Self::Profile,
        Self::Leaderboard,
        Self::ReadmeImages,
        Self::CheckReadme,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::RepositoryReport => "get_repository_report",
            Self::StarHistory => "get_star_history",
            Self::CompareRepositories => "compare_repositories",
            Self::Profile => "get_profile",
            Self::Leaderboard => "get_leaderboard",
            Self::ReadmeImages => "get_readme_images",
            Self::CheckReadme => "check_readme",
        }
    }

    fn describe(self) -> Value {
        let repository = json!({
            "type": "string",
            "description": "OWNER/REPO, or the address of a public GitHub repository. Example: facebook/react",
        });
        let day = |side: &str| json!({ "type": "string", "description": format!("{side} day, YYYY-MM-DD, included") });
        let (title, description, properties, required) = match self {
            Self::RepositoryReport => (
                "Repository report",
                "Stars, growth records, milestones and repository health (commits in the last 90 days, contributors, fix-labelled changes, TODO movement) of one public GitHub repository. Use it to see if a dependency is popular and if people still work on it.",
                json!({ "repository": repository }),
                json!(["repository"]),
            ),
            Self::StarHistory => (
                "Star history",
                "The stars of one public GitHub repository over time: the total and the stars gained in each day, week, month or year.",
                json!({
                    "repository": repository,
                    "interval": { "type": "string", "enum": ["day", "week", "month", "year"], "default": "month" },
                    "from": day("First"),
                    "to": day("Last"),
                }),
                json!(["repository"]),
            ),
            Self::CompareRepositories => (
                "Compare repositories",
                "Stars and recent growth of two to eight public GitHub repositories in one table, with a link to one chart of all.",
                json!({
                    "repositories": { "type": "array", "items": repository, "minItems": 2, "maxItems": MAX_COMPARED },
                }),
                json!(["repositories"]),
            ),
            Self::Profile => (
                "GitHub profile",
                "Total stars and README images of a GitHub user or organization, over its public repositories.",
                json!({ "login": { "type": "string", "description": "The GitHub login. Example: vercel" } }),
                json!(["login"]),
            ),
            Self::Leaderboard => (
                "Repository leaderboard",
                "Public GitHub repositories ranked by total stars or by stars gained in a period. Filters: language, owner and age.",
                json!({
                    "rank_by": { "type": "string", "enum": ["stars", "stars_gained"], "default": "stars" },
                    "days": { "type": "integer", "enum": [1, 7, 30, 365], "default": 7, "description": "Period of the stars gained" },
                    "language": { "type": "string", "description": "GitHub language name. Example: Rust" },
                    "owner": { "type": "string", "description": "Only repositories of this login" },
                    "created_within_days": { "type": "integer", "enum": [90, 365], "description": "Only repositories younger than this" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_BOARD_ROWS, "default": 20 },
                }),
                json!([]),
            ),
            Self::ReadmeImages => (
                "README images",
                "Ready-to-paste snippets of star history charts, badges, cards and health charts for a README. Give `repository`, or `login` for a profile README. Without `image` it returns the main snippets and the ids of the others.",
                json!({
                    "repository": repository,
                    "login": { "type": "string", "description": "GitHub login, for a profile README" },
                    "image": { "type": "string", "description": "The id of one image, from an earlier answer" },
                }),
                json!([]),
            ),
            Self::CheckReadme => (
                "Check README images",
                "Finds the images in the README of a public GitHub repository that no longer load, with a replacement for each and the command that applies them. For a profile README, use LOGIN/LOGIN.",
                json!({ "repository": repository }),
                json!(["repository"]),
            ),
        };
        json!({
            "name": self.name(),
            "title": title,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {
                "title": title,
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": true,
            },
        })
    }

    async fn run(self, state: &ApiState, arguments: Value) -> Answer {
        match self {
            Self::RepositoryReport => {
                let asked: OneRepository = self.parse(arguments)?;
                let (owner, repo) = repository(&asked.repository)?;
                live(state, &format!("{owner}/{repo}")).await
            }
            Self::StarHistory => star_history(state, self.parse(arguments)?).await,
            Self::CompareRepositories => compare(state, self.parse(arguments)?).await,
            Self::Profile => {
                let asked: ProfileArguments = self.parse(arguments)?;
                live(state, &login(&asked.login)?).await
            }
            Self::Leaderboard => leaderboard(state, self.parse(arguments)?).await,
            Self::ReadmeImages => readme_images(state, &self.parse(arguments)?),
            Self::CheckReadme => {
                let asked: OneRepository = self.parse(arguments)?;
                let (owner, repo) = repository(&asked.repository)?;
                live(state, &format!("fix/{owner}/{repo}")).await
            }
        }
    }

    fn parse<T: DeserializeOwned>(self, arguments: Value) -> Result<T, String> {
        serde_json::from_value(arguments).map_err(|error| {
            format!(
                "The arguments of {} are not valid: {error}. tools/list has the schema.",
                self.name()
            )
        })
    }
}

/// `owner/repo` from a slug or from an address on GitHub or gitdebt.
fn repository(given: &str) -> Result<(String, String), String> {
    let path = given
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let path = ["github.com/", "www.github.com/", "gitdebt.com/"]
        .iter()
        .find_map(|host| path.strip_prefix(host))
        .unwrap_or(path);
    let mut parts = path.split(['/', '?', '#']).filter(|part| !part.is_empty());
    let owner = parts.next().unwrap_or_default().to_ascii_lowercase();
    let repo = parts.next().unwrap_or_default().to_ascii_lowercase();
    let repo = repo.strip_suffix(".git").unwrap_or(&repo).to_string();
    let valid = crate::repo_endpoints::is_valid_slug;
    if !valid(&owner) || !valid(&repo) || api::is_reserved_segment(&owner) {
        return Err("Write the repository as OWNER/REPO, for example facebook/react.".to_string());
    }
    Ok((owner, repo))
}

fn login(given: &str) -> Result<String, String> {
    let login = given
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches('@')
        .to_ascii_lowercase();
    if !crate::aggregate::is_valid_login(&login) || api::is_reserved_segment(&login) {
        return Err("Write the login of a GitHub user or organization, for example vercel.".into());
    }
    Ok(login)
}

/// A failure of this side, or a 4xx whose text is written for the caller.
fn api_failure(error: &ApiError) -> String {
    if error.is_server_error() {
        "gitdebt cannot answer now. Call the tool again in a few seconds.".to_string()
    } else {
        error.to_string()
    }
}

/// A document the site's Markdown route renders, by its path there.
async fn live(state: &ApiState, path: &str) -> Answer {
    let (status, text) = api::live_markdown(state, path)
        .await
        .map_err(|error| api_failure(&error))?;
    match status {
        StatusCode::OK => Ok(text),
        StatusCode::ACCEPTED => Ok(format!(
            "{text}\nThe analysis is in the queue. Call this tool again in 30 seconds.\n"
        )),
        _ => Err(text),
    }
}

async fn star_history(state: &ApiState, asked: StarHistoryArguments) -> Answer {
    let (owner, repo) = repository(&asked.repository)?;
    let spec = RangeSpec {
        range: DateRange::parse(asked.from.as_deref(), asked.to.as_deref())?,
        rebase: false,
    };
    let export = api::build_star_export(state, &owner, &repo, &spec)
        .await
        .map_err(|error| api_failure(&error))?;
    if !export.complete {
        // The report puts the repository in the queue and says where it stands.
        return live(state, &format!("{owner}/{repo}")).await;
    }
    let rows = by_interval(&export.series, asked.interval);
    if rows.len() > MAX_ROWS {
        return Err(format!(
            "That is {} rows, and one answer has at most {MAX_ROWS}. Use a longer interval, or \
             set `from` and `to`.",
            thousands(rows.len() as i64)
        ));
    }
    let api = api::markdown_api_origin(state).map_err(|error| api_failure(&error))?;
    let site = &state.frontend_origin;
    let slug = &export.repo;
    let mut text = format!(
        "# Stars of {slug}\n\nStars now: {}\n\n",
        thousands(i64::try_from(export.total_stars).unwrap_or(i64::MAX))
    );
    if rows.is_empty() {
        text.push_str("No star was added in this period.\n");
    } else {
        let mut csv = String::from("period,total,gained");
        for row in &rows {
            csv.push_str(&format!("\n{},{},{}", row.period, row.total, row.gained));
        }
        text.push_str(&fence("csv", &csv));
        text.push('\n');
    }
    if export.approximate {
        text.push_str(
            "\nThis series counts star actions and cannot see removed stars. Say so, and do not \
             call it a net count.\n",
        );
    }
    text.push_str(&format!(
        "\nChart: {api}/api/repos/{slug}/chart.svg\nPage: {site}/{slug}\n"
    ));
    Ok(text)
}

#[derive(Debug, PartialEq, Eq)]
struct Row {
    period: String,
    total: u64,
    gained: u64,
}

/// The day series in longer steps: the last total of each and the stars in it.
fn by_interval(days: &[DayStat], interval: Interval) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for day in days {
        let period = period_of(day.date, interval);
        match rows.last_mut() {
            Some(row) if row.period == period => {
                row.total = day.total;
                row.gained += day.delta;
            }
            _ => rows.push(Row {
                period,
                total: day.total,
                gained: day.delta,
            }),
        }
    }
    rows
}

/// The name of the period a day is in. A week goes by its Monday.
fn period_of(date: NaiveDate, interval: Interval) -> String {
    match interval {
        Interval::Day => date.to_string(),
        Interval::Week => date
            .checked_sub_days(Days::new(date.weekday().num_days_from_monday().into()))
            .unwrap_or(date)
            .to_string(),
        Interval::Month => date.format("%Y-%m").to_string(),
        Interval::Year => date.year().to_string(),
    }
}

async fn compare(state: &ApiState, asked: CompareArguments) -> Answer {
    let mut slugs = Vec::new();
    for given in &asked.repositories {
        let slug = repository(given)?;
        if !slugs.contains(&slug) {
            slugs.push(slug);
        }
    }
    if !(2..=MAX_COMPARED).contains(&slugs.len()) {
        return Err(format!(
            "Give two to {MAX_COMPARED} different repositories."
        ));
    }
    let legs = futures::future::try_join_all(
        slugs
            .iter()
            .map(|(owner, repo)| api::comparison_leg(state, owner, repo, true)),
    )
    .await
    .map_err(|error| api_failure(&error))?;
    let missing: Vec<&str> = legs
        .iter()
        .filter(|leg| leg.not_public)
        .map(|leg| leg.leg.slug.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Not public on GitHub: {}. Check the names, then compare again.",
            missing.join(", ")
        ));
    }
    let api = api::markdown_api_origin(state).map_err(|error| api_failure(&error))?;
    let legs: Vec<_> = legs.into_iter().map(|leg| leg.leg).collect();
    Ok(crate::agent_pages::render_star_table(
        &legs,
        &state.frontend_origin,
        api,
    ))
}

async fn leaderboard(state: &ApiState, asked: LeaderboardArguments) -> Answer {
    let metric = match asked.rank_by {
        RankBy::Stars => "stars",
        RankBy::StarsGained => "velocity",
    };
    let query = LeaderboardQuery {
        metric: Some(metric.to_string()),
        window: asked.days,
        per: Some(asked.limit.unwrap_or(20).clamp(1, MAX_BOARD_ROWS)),
        page: None,
        language: asked.language,
        created: asked.created_within_days,
        owner: asked.owner,
    };
    let board = leaderboard_markdown(state, &query)
        .await
        .map_err(|error| api_failure(&error))?;
    Ok(format!(
        "# Repository leaderboard\n\n{board}\n\nPage: {}/leaderboard\n",
        state.frontend_origin
    ))
}

fn readme_images(state: &ApiState, asked: &ReadmeImagesArguments) -> Answer {
    let (subject, assets) = match (&asked.repository, &asked.login) {
        (Some(given), None) => {
            let (owner, repo) = repository(given)?;
            let slug = format!("{owner}/{repo}");
            let assets = repo_embed_assets(&slug);
            (slug, assets)
        }
        (None, Some(given)) => {
            let login = login(given)?;
            let assets = profile_embed_assets(&login);
            (login, assets)
        }
        _ => {
            return Err(
                "Give `repository` for a project README, or `login` for a profile README.".into(),
            );
        }
    };
    let api = api::markdown_api_origin(state).map_err(|error| api_failure(&error))?;
    let link = readme_link(&state.frontend_origin, &format!("/{subject}"));
    images_text(&subject, &assets, asked.image.as_deref(), api, &link)
}

fn images_text(
    subject: &str,
    assets: &[EmbedAsset],
    image: Option<&str>,
    api: &str,
    link: &str,
) -> Answer {
    let ids = || {
        assets
            .iter()
            .map(|asset| asset.id)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (shown, others): (Vec<_>, Vec<_>) = assets.iter().partition(|asset| match image {
        Some(id) => asset.id == id,
        None => asset.group == EmbedGroup::Headline,
    });
    if shown.is_empty() {
        return Err(format!(
            "There is no image with this id. The ids are {}.",
            ids()
        ));
    }
    let mut sections = vec![format!("# README images of {subject}")];
    sections.extend(shown.iter().map(|asset| asset_section(api, asset, link)));
    if image.is_none() {
        sections.push(format!(
            "## More images\n\nCall this tool again with `image` set to an id.\n\n{}",
            table(
                &["id", "Image", "What it shows"],
                &others
                    .iter()
                    .map(|asset| vec![
                        format!("`{}`", asset.id),
                        asset.name.to_string(),
                        asset.purpose.to_string(),
                    ])
                    .collect::<Vec<_>>()
            )
        ));
        sections.push(rules_section());
    }
    Ok(format!("{}\n", sections.join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(message: &Value) -> (StatusCode, Value) {
        ask_with(message, &[])
    }

    fn ask_with(message: &Value, sent: &[(&'static str, &str)]) -> (StatusCode, Value) {
        let mut headers = HeaderMap::new();
        for (name, value) in sent {
            headers.insert(*name, HeaderValue::from_str(value).expect("header"));
        }
        match read(&headers, message.to_string().as_bytes()) {
            Handled::Done(status, answer) => (status, answer),
            Handled::Accepted => (StatusCode::ACCEPTED, Value::Null),
            Handled::Call { tool, .. } => (StatusCode::OK, json!({ "called": tool.name() })),
        }
    }

    fn request(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
    }

    fn stateless(method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({ VERSION_META: STATELESS_VERSION });
        request(method, params)
    }

    #[test]
    fn a_handshake_agrees_on_a_version_the_client_knows() {
        for (asked, agreed) in [
            ("2025-06-18", "2025-06-18"),
            ("2025-03-26", "2025-03-26"),
            ("2024-11-05", "2025-11-25"),
            ("2099-01-01", "2025-11-25"),
        ] {
            let (status, answer) = ask(&request("initialize", json!({ "protocolVersion": asked })));
            assert_eq!(status, StatusCode::OK);
            assert_eq!(answer["id"], 7);
            assert_eq!(answer["result"]["protocolVersion"], agreed);
            // Only what is served is advertised: a client lists the rest.
            assert_eq!(answer["result"]["capabilities"], json!({ "tools": {} }));
        }
        let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(ask(&initialized).0, StatusCode::ACCEPTED);
    }

    #[test]
    fn a_stateless_client_discovers_the_server_in_one_request() {
        let sent = [
            ("mcp-protocol-version", STATELESS_VERSION),
            ("mcp-method", "server/discover"),
        ];
        let (status, answer) = ask_with(&stateless("server/discover", json!({})), &sent);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(answer["result"]["supportedVersions"][0], STATELESS_VERSION);
        assert_eq!(answer["result"]["resultType"], "complete");
    }

    #[test]
    fn stateless_headers_have_to_repeat_the_body() {
        let call = stateless("tools/call", json!({ "name": "check_readme" }));
        let version = ("mcp-protocol-version", STATELESS_VERSION);
        let method = ("mcp-method", "tools/call");
        for sent in [
            vec![],
            vec![version],
            vec![version, method],
            vec![version, method, ("mcp-name", "get_profile")],
        ] {
            let (status, answer) = ask_with(&call, &sent);
            assert_eq!(status, StatusCode::BAD_REQUEST, "{sent:?}");
            assert_eq!(answer["error"]["code"], HEADER_MISMATCH);
        }
        for name in ["check_readme", "=?base64?Y2hlY2tfcmVhZG1l?="] {
            let (_, answer) = ask_with(&call, &[version, method, ("mcp-name", name)]);
            assert_eq!(answer["called"], "check_readme");
        }
    }

    #[test]
    fn an_unknown_version_gets_the_ones_that_work() {
        let message = request(
            "tools/list",
            json!({ "_meta": { VERSION_META: "1900-01-01" } }),
        );
        let (status, answer) = ask(&message);
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(answer["error"]["code"], UNSUPPORTED_VERSION);
        assert_eq!(
            answer["error"]["data"]["supported"],
            json!(supported_versions())
        );
    }

    #[test]
    fn tools_are_listed_without_a_session_and_have_closed_schemas() {
        let (status, answer) = ask(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
        assert_eq!(status, StatusCode::OK);
        let tools = answer["result"]["tools"].as_array().expect("tools");
        assert_eq!(tools.len(), Tool::ALL.len());
        for tool in tools {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
            let properties = tool["inputSchema"]["properties"]
                .as_object()
                .expect("properties");
            for required in tool["inputSchema"]["required"]
                .as_array()
                .expect("required")
            {
                assert!(properties.contains_key(required.as_str().expect("name")));
            }
        }
    }

    #[test]
    fn a_wrong_call_says_what_to_call_next() {
        let (_, answer) = ask(&request("tools/call", json!({ "name": "get_stars" })));
        assert_eq!(answer["error"]["code"], INVALID_PARAMS);
        let message = answer["error"]["message"].as_str().expect("message");
        assert!(message.contains("get_star_history"), "{message}");

        let (status, answer) = ask(&request("resources/list", json!({})));
        assert_eq!(status, StatusCode::OK);
        assert_eq!(answer["error"]["code"], METHOD_NOT_FOUND);
        let sent = [
            ("mcp-protocol-version", STATELESS_VERSION),
            ("mcp-method", "resources/list"),
        ];
        let (status, _) = ask_with(&stateless("resources/list", json!({})), &sent);
        assert_eq!(status, StatusCode::NOT_FOUND);

        let batch = json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]);
        assert_eq!(ask(&batch).1["error"]["code"], INVALID_REQUEST);

        let error = Tool::RepositoryReport
            .parse::<OneRepository>(json!({ "repo": "facebook/react" }))
            .err()
            .expect("an unknown argument is refused");
        assert!(error.contains("expected `repository`"), "{error}");
    }

    #[test]
    fn a_repository_is_read_from_a_slug_or_an_address() {
        let react = Ok(("facebook".to_string(), "react".to_string()));
        for given in [
            "facebook/react",
            " Facebook/React ",
            "https://github.com/facebook/react",
            "https://github.com/facebook/react.git",
            "https://github.com/facebook/react/issues?q=1",
            "github.com/facebook/react",
            "https://gitdebt.com/facebook/react",
        ] {
            assert_eq!(repository(given), react, "{given}");
        }
        for given in ["react", "", "a b/c", "docs/api", "https://example.com/"] {
            assert!(repository(given).is_err(), "{given}");
        }
        assert_eq!(login("@Vercel"), Ok("vercel".to_string()));
        assert!(login("a/b").is_err());
    }

    #[test]
    fn a_series_is_summed_by_period_and_keeps_the_last_total() {
        let day = |date: &str, total, delta| DayStat {
            date: date.parse().expect("date"),
            total,
            delta,
        };
        let days = [
            day("2026-11-29", 10, 10),
            day("2026-11-30", 12, 2),
            day("2026-12-01", 15, 3),
            day("2027-01-02", 16, 1),
        ];
        let rows = |interval| {
            by_interval(&days, interval)
                .into_iter()
                .map(|row| (row.period, row.total, row.gained))
                .collect::<Vec<_>>()
        };
        let row = |period: &str, total, gained| (period.to_string(), total, gained);
        assert_eq!(
            rows(Interval::Month),
            [
                row("2026-11", 12, 12),
                row("2026-12", 15, 3),
                row("2027-01", 16, 1)
            ]
        );
        // 2026-11-29 is a Sunday, so the next two days are in the next week.
        assert_eq!(
            rows(Interval::Week),
            [
                row("2026-11-23", 10, 10),
                row("2026-11-30", 15, 5),
                row("2026-12-28", 16, 1)
            ]
        );
        assert_eq!(
            rows(Interval::Year),
            [row("2026", 15, 15), row("2027", 16, 1)]
        );
        assert_eq!(rows(Interval::Day).len(), 4);
    }

    #[test]
    fn readme_images_show_the_main_snippets_and_name_the_rest() {
        let assets = repo_embed_assets("facebook/react");
        let api = "https://api.gitdebt.com";
        let link = readme_link("https://gitdebt.com", "/facebook/react");
        let main = images_text("facebook/react", &assets, None, api, &link).expect("images");
        assert!(main.contains("/api/repos/facebook/react/chart.svg"));
        for asset in &assets {
            let named = main.contains(&format!("### {}\n", asset.name));
            let listed = main.contains(&format!("| `{}` |", asset.id));
            assert!(named != listed, "{}", asset.id);
            let one = images_text("facebook/react", &assets, Some(asset.id), api, &link);
            assert!(one.expect("one image").contains(asset.name));
        }
        let wrong = images_text("facebook/react", &assets, Some("nope"), api, &link);
        assert!(wrong.expect_err("unknown id").contains(assets[0].id));
    }
}
