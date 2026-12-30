//! Reports API requests from crawlers and AI agents to Micaforge.
//!
//! Agents do not run JavaScript, so the page tracker never sees them; the
//! only witness to a crawler reading `/api/md/*`, a report, or a README chart
//! is the server that answered it. This module ships those requests to
//! Micaforge's signed edge endpoint (`POST /api/log/edge`), where they are
//! classified against its agent catalog.
//!
//! A request from an ordinary browser is never sent: people are counted by the
//! page tracker with a real session, and the API calls a page makes are not
//! page views. [`looks_automated`] keeps the send to clients that do not
//! present as a browser, and Micaforge's own classifier decides the rest.
//!
//! A person's first sign-in goes the same way, as one `sign_up` event without a
//! name, login or address of the account ([`AgentLog::sign_up`]).
//!
//! Off unless `MICAFORGE_INGEST_KEY` is set. Shipping is best effort and never
//! on the request path: a full buffer drops the hit, and a failed send is
//! logged and forgotten.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::Response;
use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha2::Sha256;
use tokio::sync::mpsc;

use crate::api::ApiState;

/// Micaforge's site for gitdebt.com. Public: the page tracker carries it too.
pub const MICAFORGE_SITE_ID: u16 = 51;

const EDGE_ENDPOINT: &str = "https://api.micaforge.com/api/log/edge";

/// Hits waiting to ship. Past this the newest are dropped.
const BUFFER: usize = 4_096;

/// Most hits in one signed batch.
const BATCH: usize = 500;

/// Longest a hit waits before its batch is sent.
const FLUSH_EVERY: Duration = Duration::from_secs(10);

/// One request, in the shape of an edge payload's `agent_events` row.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct Hit {
    timestamp: String,
    user_agent: String,
    method: String,
    hostname: String,
    pathname: String,
    querystring: String,
    status: u16,
    duration_ms: u32,
    content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ip: Option<String>,
}

/// One event of a person, in the shape of an edge payload's `events` row. The
/// user agent and the address only join it to the visit that the page tracker
/// counts: Micaforge stores neither.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct PersonEvent {
    timestamp: String,
    kind: &'static str,
    event_name: &'static str,
    hostname: &'static str,
    pathname: &'static str,
    user_agent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ip: Option<String>,
}

enum Entry {
    Agent(Hit),
    Person(PersonEvent),
}

/// What waits for the next send.
#[derive(Default, Serialize)]
struct EdgePayload {
    site_id: u16,
    events: Vec<PersonEvent>,
    agent_events: Vec<Hit>,
}

impl EdgePayload {
    fn new() -> Self {
        Self {
            site_id: MICAFORGE_SITE_ID,
            ..Self::default()
        }
    }

    fn push(&mut self, entry: Entry) {
        match entry {
            Entry::Agent(hit) => self.agent_events.push(hit),
            Entry::Person(event) => self.events.push(event),
        }
    }

    fn len(&self) -> usize {
        self.events.len() + self.agent_events.len()
    }
}

/// The sending half: cheap to clone, never blocks.
#[derive(Clone)]
pub struct AgentLog {
    tx: mpsc::Sender<Entry>,
}

impl AgentLog {
    /// Start the shipper when `MICAFORGE_INGEST_KEY` is set.
    pub fn from_env() -> Option<Self> {
        let key = std::env::var("MICAFORGE_INGEST_KEY")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())?;
        let (tx, rx) = mpsc::channel(BUFFER);
        tokio::spawn(ship(rx, key));
        Some(Self { tx })
    }

    /// Report that a person signed in for the first time.
    pub fn sign_up(&self, user_agent: &str, ip: Option<IpAddr>) {
        let _ = self
            .tx
            .try_send(Entry::Person(sign_up_event(user_agent, ip)));
    }
}

fn sign_up_event(user_agent: &str, ip: Option<IpAddr>) -> PersonEvent {
    PersonEvent {
        timestamp: Utc::now().to_rfc3339(),
        kind: "custom",
        event_name: "sign_up",
        hostname: "gitdebt.com",
        pathname: "/",
        user_agent: user_agent.to_string(),
        ip: ip.map(|ip| ip.to_string()),
    }
}

/// Whether a user agent presents as something other than a person's browser.
///
/// Errs toward sending: Micaforge classifies everything it receives, and a
/// browser it is sent by mistake lands in its bot table rather than in any
/// human count. What must never happen is the gitdebt site's own API calls
/// being filed as agents, and those come from real browsers.
fn looks_automated(user_agent: &str) -> bool {
    const MARKERS: [&str; 16] = [
        "bot", "crawl", "spider", "agent", "fetch", "python", "curl", "wget", "go-http", "okhttp",
        "headless", "preview", "scrap", "axios", "camo", "gpt",
    ];
    let lower = user_agent.to_ascii_lowercase();
    !lower.starts_with("mozilla/") || MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Middleware: report a finished request when it came from an automated
/// client. Adds no latency beyond a non-blocking channel send.
pub async fn record(State(state): State<ApiState>, request: Request, next: Next) -> Response {
    let Some(log) = state.agent_log.clone() else {
        return next.run(request).await;
    };
    let user_agent = request
        .headers()
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    if !looks_automated(&user_agent) {
        return next.run(request).await;
    }
    let connect_info = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .copied();
    let ip = crate::api::request_client_ip(request.headers(), connect_info);
    let hostname = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .map(|host| host.split(':').next().unwrap_or(host).to_string())
        .unwrap_or_default();
    let method = request.method().to_string();
    let pathname = request.uri().path().to_string();
    let querystring = request.uri().query().unwrap_or_default().to_string();
    let started = std::time::Instant::now();

    let response = next.run(request).await;

    let hit = Hit {
        timestamp: Utc::now().to_rfc3339(),
        user_agent,
        method,
        hostname,
        pathname,
        querystring,
        status: response.status().as_u16(),
        duration_ms: u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX),
        content_type: response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string(),
        ip: ip.map(|ip| ip.to_string()),
    };
    // A full buffer means Micaforge is behind; dropping a hit is the honest
    // cost, holding the response for it is not.
    let _ = log.tx.try_send(Entry::Agent(hit));
    response
}

/// Batch, sign and send until the process ends.
async fn ship(mut rx: mpsc::Receiver<Entry>, key: String) {
    let http = match reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
    {
        Ok(http) => http,
        Err(error) => {
            tracing::warn!(%error, "agent log disabled: no HTTP client");
            return;
        }
    };
    let mut batch = EdgePayload::new();
    let mut tick = tokio::time::interval(FLUSH_EVERY);
    loop {
        tokio::select! {
            entry = rx.recv() => match entry {
                Some(entry) => {
                    batch.push(entry);
                    if batch.len() < BATCH {
                        continue;
                    }
                }
                None => break,
            },
            _ = tick.tick() => {}
        }
        if batch.len() > 0 {
            send(&http, &key, &batch).await;
            batch = EdgePayload::new();
        }
    }
}

async fn send(http: &reqwest::Client, key: &str, batch: &EdgePayload) {
    let body = match serde_json::to_vec(batch) {
        Ok(body) => body,
        Err(error) => {
            tracing::warn!(%error, "agent log batch did not serialize");
            return;
        }
    };
    let t = Utc::now().timestamp();
    let Some(signature) = signature(key, t, &body) else {
        return;
    };
    let result = http
        .post(EDGE_ENDPOINT)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-micaforge-signature", signature)
        .body(body)
        .send()
        .await;
    match result {
        Ok(response) if response.status().is_success() => {}
        Ok(response) => {
            tracing::warn!(status = %response.status(), "agent log batch refused");
        }
        Err(error) => tracing::warn!(%error, "agent log batch not sent"),
    }
}

/// `t=<unix>,v1=<hex HMAC-SHA256 of "<t>.<body>">`, keyed with the ingest key.
fn signature(key: &str, t: i64, body: &[u8]) -> Option<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
    mac.update(t.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    Some(format!(
        "t={t},v1={}",
        hex::encode(mac.finalize().into_bytes())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_stay_out_and_machines_go_in() {
        let chrome = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                      (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
        assert!(!looks_automated(chrome));
        assert!(looks_automated(
            "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.2; +https://openai.com/gptbot)"
        ));
        assert!(looks_automated(
            "Mozilla/5.0 (compatible; ClaudeBot/1.0; +claudebot@anthropic.com)"
        ));
        assert!(looks_automated("github-camo (876de43e)"));
        assert!(looks_automated("curl/8.7.1"));
        assert!(looks_automated(""));
    }

    /// A sign-up says that it happened and nothing about who it was.
    #[test]
    fn a_sign_up_is_one_event_without_an_identity() {
        let mut batch = EdgePayload::new();
        batch.push(Entry::Person(sign_up_event(
            "Mozilla/5.0",
            Some("192.0.2.7".parse().unwrap()),
        )));
        assert_eq!(batch.len(), 1);
        let mut body = serde_json::to_value(&batch).unwrap();
        body["events"][0]["timestamp"].take();
        assert_eq!(
            body,
            serde_json::json!({
                "site_id": MICAFORGE_SITE_ID,
                "events": [{
                    "timestamp": null,
                    "kind": "custom",
                    "event_name": "sign_up",
                    "hostname": "gitdebt.com",
                    "pathname": "/",
                    "user_agent": "Mozilla/5.0",
                    "ip": "192.0.2.7",
                }],
                "agent_events": [],
            })
        );
    }

    /// The signed material is exactly `"<t>.<body>"`, as the edge endpoint
    /// verifies it.
    #[test]
    fn signature_covers_time_and_body() {
        let one = signature("key", 1_700_000_000, b"{}").unwrap();
        assert!(one.starts_with("t=1700000000,v1="));
        assert_eq!(one.len(), "t=1700000000,v1=".len() + 64);
        assert_ne!(one, signature("key", 1_700_000_001, b"{}").unwrap());
        assert_ne!(one, signature("key", 1_700_000_000, b"[]").unwrap());
        assert_ne!(one, signature("other", 1_700_000_000, b"{}").unwrap());
    }
}
