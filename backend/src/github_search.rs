//! GitHub repository search, used only for counts.
//!
//! `GET /search/repositories?q=stars:>N&per_page=1` answers how many public
//! repositories have more than `N` stars in `total_count`, without listing
//! them. Search leaves forks out unless the query asks for them, so every
//! figure built on it is a count of non-fork repositories.
//!
//! GitHub meters search apart from the core REST budget: 30 requests a minute
//! for an authenticated token. The client spends from that bucket under its own
//! [`RateLimitTracker`](crate::rate_limit::RateLimitTracker) source, so a search
//! can never take a star-history read's budget and the tracker never mixes the
//! two windows.

use serde::Deserialize;

use crate::github::{GithubClient, GithubError};

const SEARCH_URL: &str = "https://api.github.com/search/repositories";

#[derive(Deserialize)]
struct SearchCount {
    total_count: i64,
    /// GitHub sets this when the search timed out before counting every
    /// match. Such a count is a floor, not a count, and is never stored.
    #[serde(default)]
    incomplete_results: bool,
}

/// A count search can return, or why it cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error(transparent)]
    Github(#[from] GithubError),
    #[error("search did not finish counting")]
    Incomplete,
}

#[derive(Clone)]
pub struct SearchClient {
    github: GithubClient,
}

impl SearchClient {
    pub fn new(github: &GithubClient) -> Self {
        Self {
            github: github.search_budget(),
        }
    }

    /// How many repositories GitHub search finds with more than `stars`
    /// stars.
    pub async fn count_above(&self, stars: i64) -> Result<i64, SearchError> {
        let url = count_url(stars);
        let response = self.github.send(&url, None).await?;
        let status = response.status().as_u16();
        match status {
            200 => {
                let body: SearchCount = response.json().await.map_err(GithubError::from)?;
                if body.incomplete_results {
                    return Err(SearchError::Incomplete);
                }
                Ok(body.total_count.max(0))
            }
            403 | 429 => Err(GithubError::RateLimited(None).into()),
            _ => Err(GithubError::Api {
                status,
                body: response.text().await.unwrap_or_default(),
            }
            .into()),
        }
    }
}

/// The search URL for "more than `stars` stars". `>` is percent-encoded so
/// the query survives every proxy between here and GitHub.
fn count_url(stars: i64) -> String {
    format!("{SEARCH_URL}?q=stars:%3E{}&per_page=1", stars.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_query_asks_for_strictly_more_stars_and_no_items() {
        assert_eq!(
            count_url(1234),
            "https://api.github.com/search/repositories?q=stars:%3E1234&per_page=1"
        );
        assert_eq!(count_url(-5), count_url(0));
    }

    #[test]
    fn an_incomplete_count_is_flagged() {
        let body: SearchCount =
            serde_json::from_str(r#"{"total_count": 9, "incomplete_results": true, "items": []}"#)
                .unwrap();
        assert!(body.incomplete_results);
        let body: SearchCount = serde_json::from_str(r#"{"total_count": 9}"#).unwrap();
        assert!(!body.incomplete_results);
        assert_eq!(body.total_count, 9);
    }
}
