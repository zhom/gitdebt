//! The MCP server at `/mcp`: the public API as tools for an agent.
//!
//! Streamable HTTP, stateless and without credentials. Every tool only reads.
//! `tools.rs` has the words a model picks a tool from, `subject.rs` reads what
//! a person calls a repository, an account or a day, and `answers.rs` writes
//! the answers, with the figures that the site's own pages show.
//!
//! Two generations of the protocol call the same address. From 2026-07-28 on,
//! each request carries its version in `_meta` and there is no handshake;
//! before that, a client opens with `initialize`. A request is served by the
//! rules of the generation it speaks, and nothing is kept between requests.
//!
//! `Origin` is not restricted. The rule that asks for it protects servers that
//! trust their network position or a cookie, and this one has neither: a
//! browser page reads here only what everyone can read.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Router};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::api::{ApiError, ApiState};
use crate::first_read::Client;

mod answers;
mod subject;
mod tools;

use tools::{INSTRUCTIONS, Tool};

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
/// Repositories of one account that gitdebt reads.
const MAX_PROFILE_ROWS: usize = crate::aggregate::MAX_AGGREGATE_REPOS;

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

async fn serve(
    State(state): State<ApiState>,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match read(&headers, &body) {
        Handled::Done(status, message) => reply(status, &message),
        Handled::Accepted => StatusCode::ACCEPTED.into_response(),
        Handled::Call {
            id,
            tool,
            arguments,
        } => {
            let result = match run(tool, &state, &client, arguments).await {
                Ok(text) => json!({
                    "resultType": "complete",
                    "content": [{ "type": "text", "text": text }],
                    "isError": false,
                }),
                Err(refusal) => refusal.result(),
            };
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

/// What a tool says: its text, or what went wrong and what to do about it.
/// Both reach the model, so a wrong argument can be put right in the next call.
type Answer = Result<String, Refusal>;

/// Why a tool has no answer, in words for the model and in fields for code.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Refusal {
    code: &'static str,
    message: String,
    /// Set when the same call can succeed later.
    retry_after: Option<u64>,
}

/// Seconds after which a fault of this side is worth another try.
const FAULT_RETRY_SECS: u64 = 10;

impl Refusal {
    fn invalid(message: impl Into<String>) -> Self {
        Self::of("invalid_argument", message)
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self::of("not_found", message)
    }

    fn too_large(message: impl Into<String>) -> Self {
        Self::of("too_large", message)
    }

    fn of(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retry_after: None,
        }
    }

    /// A failure of this side, or a 4xx whose text is written for the caller.
    fn from_api(error: &ApiError) -> Self {
        if error.is_server_error() {
            tracing::warn!(?error, "MCP tool failed");
            Self {
                code: "unavailable",
                message: format!(
                    "gitdebt cannot answer now. Nothing is wrong with the arguments. Make the \
                     same call again in {FAULT_RETRY_SECS} seconds."
                ),
                retry_after: Some(FAULT_RETRY_SECS),
            }
        } else if error.is_not_found() {
            Self::not_found(error.to_string())
        } else {
            Self::invalid(error.to_string())
        }
    }

    fn result(&self) -> Value {
        let mut fields = json!({
            "code": self.code,
            "message": self.message,
            "retryable": self.retry_after.is_some(),
        });
        if let Some(seconds) = self.retry_after {
            fields["retry_after_seconds"] = seconds.into();
        }
        json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": self.message }],
            "structuredContent": fields,
            "isError": true,
        })
    }
}

async fn run(tool: Tool, state: &ApiState, client: &Client, arguments: Value) -> Answer {
    match tool {
        Tool::RepositoryReport => answers::report(state, client, parse(tool, arguments)?).await,
        Tool::StarHistory => answers::star_history(state, client, parse(tool, arguments)?).await,
        Tool::CompareRepositories => answers::compare(state, client, parse(tool, arguments)?).await,
        Tool::Profile => answers::profile(state, parse(tool, arguments)?).await,
        Tool::Leaderboard => answers::leaderboard(state, parse(tool, arguments)?).await,
        Tool::ReadmeImages => answers::readme_images(state, client, parse(tool, arguments)?).await,
        Tool::CheckReadme => answers::check_readme(state, parse(tool, arguments)?).await,
    }
}

/// The arguments of a tool. The error names the argument that is not known or
/// not right, and the ones the tool takes.
fn parse<T: DeserializeOwned>(tool: Tool, arguments: Value) -> Result<T, Refusal> {
    serde_json::from_value(arguments).map_err(|error| {
        let schema = &tool.describe()["inputSchema"]["properties"];
        let takes: Vec<&str> = schema
            .as_object()
            .map(|properties| properties.keys().map(String::as_str).collect())
            .unwrap_or_default();
        Refusal::invalid(format!(
            "{} did not run: {error}. Its arguments are {}.",
            tool.name(),
            takes.join(", ")
        ))
    })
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
    fn tools_are_listed_without_a_session() {
        let (status, answer) = ask(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
        assert_eq!(status, StatusCode::OK);
        let tools = answer["result"]["tools"].as_array().expect("tools");
        assert_eq!(tools.len(), Tool::ALL.len());
    }

    #[test]
    fn a_refusal_says_in_fields_if_another_try_can_help() {
        let result = Refusal::from_api(&ApiError::unavailable("a reason for the log")).result();
        assert_eq!(result["isError"], true);
        assert_eq!(result["structuredContent"]["retryable"], true);
        assert_eq!(
            result["structuredContent"]["retry_after_seconds"],
            FAULT_RETRY_SECS
        );
        assert!(!result.to_string().contains("a reason for the log"));

        let result = Refusal::from_api(&ApiError::not_found("no such page")).result();
        assert_eq!(result["structuredContent"]["code"], "not_found");
        assert_eq!(result["structuredContent"]["retryable"], false);
        assert_eq!(result["content"][0]["text"], "no such page");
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

        let refusal = parse::<answers::OneRepository>(
            Tool::RepositoryReport,
            json!({ "repo": "facebook/react" }),
        )
        .err()
        .expect("an unknown argument is refused");
        assert_eq!(refusal.code, "invalid_argument");
        for part in ["unknown field `repo`", "Its arguments are repository."] {
            assert!(refusal.message.contains(part), "{}", refusal.message);
        }
    }
}
