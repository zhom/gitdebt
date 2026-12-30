//! A repository's figures in the JSON that Shields.io's endpoint badge reads.
//!
//! `img.shields.io/endpoint?url=...` draws the badge, so it takes the style,
//! size and logo of the other Shields badges in the row. Only the figures that
//! Shields cannot read itself are here: the stars gained in a window, and the
//! rank among all repositories. A figure that would read against a repository
//! gives way to its star count.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, header},
    response::IntoResponse,
    routing::get,
};
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiState};
use crate::badge::humanize;
use crate::repo_endpoints::is_valid_slug;

const DEFAULT_WINDOW_DAYS: i32 = 30;
const MAX_WINDOW_DAYS: i32 = 365;

pub fn router() -> Router<ApiState> {
    Router::new().route("/api/repos/{owner}/{repo}/shield.json", get(shield_json))
}

#[derive(Debug, Deserialize)]
struct ShieldQuery {
    show: Option<String>,
    days: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    Gained { days: i32 },
    Rank,
}

impl ShieldQuery {
    fn show(&self) -> Result<Show, ApiError> {
        match self.show.as_deref() {
            None | Some("gained") => {
                let days = self.days.unwrap_or(DEFAULT_WINDOW_DAYS);
                if !(1..=MAX_WINDOW_DAYS).contains(&days) {
                    return Err(ApiError::bad_request("days must be from 1 to 365"));
                }
                Ok(Show::Gained { days })
            }
            Some("rank") => Ok(Show::Rank),
            Some(_) => Err(ApiError::bad_request("show must be gained or rank")),
        }
    }
}

/// <https://shields.io/badges/endpoint-badge>
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Shield {
    schema_version: u8,
    label: String,
    message: String,
    color: &'static str,
    logo_svg: String,
}

fn shield(label: impl Into<String>, message: impl Into<String>) -> Shield {
    Shield {
        schema_version: 1,
        label: label.into(),
        message: message.into(),
        color: "111417",
        logo_svg: crate::brand::logo_svg("#fff"),
    }
}

fn stars(total: u64) -> Shield {
    shield("stars", humanize(total))
}

fn gained(days: i32, count: u64, total: u64) -> Shield {
    if count == 0 {
        return stars(total);
    }
    let window = match days {
        1 => "today".to_string(),
        365 => "this year".to_string(),
        days => format!("in {days} days"),
    };
    shield(format!("stars {window}"), format!("+{}", humanize(count)))
}

fn rank(place: Option<i64>, total: u64) -> Shield {
    match place.and_then(crate::github_rank::shown_rank) {
        Some(place) => shield("GitHub star rank", format!("#{}", grouped(place))),
        None => stars(total),
    }
}

fn grouped(value: i64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `GET /api/repos/{owner}/{repo}/shield.json?show=gained|rank&days=1..365`.
/// A repository that gitdebt does not know goes into the queue, as with
/// `/analyze`, and its badge is not cached.
async fn shield_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(query): Query<ShieldQuery>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let show = query.show()?;
    let slug = format!("{owner}/{repo}").to_ascii_lowercase();
    let cache = &state.analyzer.cache;
    let summary = cache.get_repo_summary(&slug).await?;
    if summary.as_ref().is_some_and(|value| value.missing) {
        return Err(ApiError::not_found("repo not found"));
    }
    let known = summary
        .as_ref()
        .filter(|value| value.stargazers_complete && value.metadata_fetched_at.is_some());
    let Some(known) = known else {
        crate::analyzer::enqueue_fetch(&state.analyzer, &slug).await;
        return Ok((
            [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
            Json(shield("stars", "reading")),
        ));
    };
    let total = known.star_count.unwrap_or(0).max(0) as u64;
    let badge = match show {
        Show::Rank => {
            let place = crate::github_rank::repo_rank(cache.db(), &slug).await?;
            rank(place.map(|value| value.rank), total)
        }
        Show::Gained { days } => {
            // The day `days` ago counts, as in the chart's own window figure.
            let count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM active_repo_star_history \
                 WHERE repo = $1 AND starred_at >= CURRENT_DATE - $2::INT",
            )
            .bind(&slug)
            .bind(days)
            .fetch_one(&cache.db().pool)
            .await?;
            gained(days, count.max(0) as u64, total)
        }
    };
    Ok((
        [(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, s-maxage=3600, max-age=300"),
        )],
        Json(badge),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(show: Option<&str>, days: Option<i32>) -> Result<Show, ApiError> {
        ShieldQuery {
            show: show.map(str::to_string),
            days,
        }
        .show()
    }

    #[test]
    fn the_query_names_a_figure_and_a_window() {
        assert_eq!(query(None, None).unwrap(), Show::Gained { days: 30 });
        assert_eq!(
            query(Some("gained"), Some(7)).unwrap(),
            Show::Gained { days: 7 }
        );
        assert_eq!(query(Some("rank"), None).unwrap(), Show::Rank);
        assert!(query(Some("bugs"), None).is_err());
        assert!(query(None, Some(0)).is_err());
        assert!(query(None, Some(366)).is_err());
    }

    #[test]
    fn a_badge_has_the_fields_that_shields_reads() {
        let badge = serde_json::to_value(gained(30, 1_240, 65_018)).unwrap();
        assert_eq!(badge["schemaVersion"], 1);
        assert_eq!(badge["label"], "stars in 30 days");
        assert_eq!(badge["message"], "+1.2k");
        assert!(badge["logoSvg"].as_str().unwrap().starts_with("<svg"));
        assert_eq!(gained(1, 3, 10).label, "stars today");
        assert_eq!(rank(Some(12_345), 9).message, "#12,345");
    }

    #[test]
    fn a_figure_that_reads_badly_gives_way_to_the_star_count() {
        assert_eq!(gained(7, 0, 900), stars(900));
        assert_eq!(rank(None, 900), stars(900));
        assert_eq!(rank(Some(2_000_000), 900), stars(900));
    }
}
