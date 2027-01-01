//! What the API says about itself: the answer to an address that no route
//! has, and the files a crawler asks any host for.

use axum::extract::{OriginalUri, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Redirect};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;

use crate::api::ApiState;
use crate::site_pages::closest;

/// The API reference, named by every error body.
pub const DOCS: &str = "https://gitdebt.com/docs/api.md";

/// One public endpoint, as the API reference lists it.
#[derive(Debug, Serialize)]
struct Endpoint {
    path: &'static str,
    returns: &'static str,
}

const fn endpoint(path: &'static str, returns: &'static str) -> Endpoint {
    Endpoint { path, returns }
}

/// The endpoints to offer for a wrong address. `/docs/api` documents each one.
const ENDPOINTS: &[Endpoint] = &[
    endpoint(
        "/api/repos/OWNER/REPO/report.md",
        "repository report as Markdown",
    ),
    endpoint("/api/repos/OWNER/REPO/stars.json", "star history per day"),
    endpoint(
        "/api/repos/OWNER/REPO/stars.csv",
        "star history per day as CSV",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/health.json",
        "repository health summary",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/stats.json",
        "all health data: contributors, files, languages",
    ),
    endpoint("/api/repos/OWNER/REPO/rank.json", "GitHub rank by stars"),
    endpoint(
        "/api/repos/OWNER/REPO/earned-badges.json",
        "signal badges the repository holds",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/progress.json",
        "queue status of a first analysis",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/shield.json",
        "Shields.io endpoint badge",
    ),
    endpoint("/api/packages/SYSTEM/NAME", "repository of a package"),
    endpoint("/api/repos/OWNER/REPO/chart.svg", "star history chart"),
    endpoint("/api/repos/OWNER/REPO/card.svg", "repository card"),
    endpoint(
        "/api/repos/OWNER/REPO/robot.svg",
        "star count on the visor of the gitdebt robot",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/badge.svg",
        "badge with stars and forks",
    ),
    endpoint(
        "/api/repos/OWNER/REPO/stats/contributors.svg",
        "contributors image",
    ),
    endpoint("/api/users/LOGIN/stats.json", "user or organization totals"),
    endpoint("/api/users/LOGIN/card.svg", "profile card"),
    endpoint(
        "/api/leaderboard.json",
        "repositories ranked by stars or stars gained",
    ),
    endpoint(
        "/api/chart.svg?repos=OWNER/REPO,OWNER/REPO",
        "comparison chart",
    ),
    endpoint(
        "/api/readme/OWNER/REPO/check.json",
        "broken images in a README",
    ),
    endpoint(
        "/api/readme/OWNER/REPO/fix.patch",
        "patch that replaces broken README images",
    ),
    endpoint("/api/md/PATH", "any page of gitdebt.com as Markdown"),
    endpoint("/mcp", "MCP server, POST only"),
];

pub(crate) fn router() -> Router<ApiState> {
    Router::new()
        .route("/", get(docs))
        .route("/favicon.ico", get(favicon))
        .route("/robots.txt", get(robots))
}

async fn docs(State(state): State<ApiState>) -> Redirect {
    Redirect::temporary(format!("{}/docs/api", state.frontend_origin))
}

async fn favicon(State(state): State<ApiState>) -> Redirect {
    Redirect::permanent(format!("{}/favicon-32.png", state.frontend_origin))
}

async fn robots() -> &'static str {
    "User-agent: *\nAllow: /\n"
}

#[derive(Serialize)]
struct NoEndpoint {
    error: &'static str,
    closest: Vec<&'static Endpoint>,
    docs: &'static str,
}

/// The answer to every address without a route. It names what to call next
/// and never repeats the address.
pub(crate) async fn no_endpoint(OriginalUri(uri): OriginalUri) -> impl IntoResponse {
    let body = NoEndpoint {
        error: "There is no endpoint at this address.",
        closest: closest(
            uri.path(),
            ENDPOINTS,
            |endpoint| format!("{} {}", endpoint.path, endpoint.returns),
            5,
        ),
        docs: DOCS,
    };
    (
        StatusCode::NOT_FOUND,
        [
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
            (header::CACHE_CONTROL, "public, s-maxage=600"),
        ],
        Json(body),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn body(path: &str) -> serde_json::Value {
        let uri = path.parse().expect("uri");
        let response = no_endpoint(OriginalUri(uri)).await.into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        serde_json::from_slice(&bytes).expect("json")
    }

    #[tokio::test]
    async fn a_wrong_endpoint_names_the_right_one() {
        for (wrong, right) in [
            (
                "/api/repos/facebook/react/star-history",
                "/api/repos/OWNER/REPO/stars.json",
            ),
            (
                "/api/repos/facebook/react/contributors",
                "/api/repos/OWNER/REPO/stats/contributors.svg",
            ),
            ("/api/v1/leaderboard", "/api/leaderboard.json"),
            ("/api/mcp", "/mcp"),
        ] {
            let body = body(wrong).await;
            let paths: Vec<&str> = body["closest"]
                .as_array()
                .expect("closest")
                .iter()
                .filter_map(|entry| entry["path"].as_str())
                .collect();
            assert!(paths.contains(&right), "{wrong}: {paths:?}");
            assert_eq!(body["docs"], DOCS);
        }
    }

    #[tokio::test]
    async fn the_address_is_not_repeated() {
        assert!(!body("/api/ev-il").await.to_string().contains("ev-il"));
    }
}
