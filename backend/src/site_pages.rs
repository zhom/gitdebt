//! The pages of the site, as the site itself lists them.
//!
//! The build writes `pages.json`: the path, title and description of every
//! page that has a Markdown copy on the site. Reading it here, in place of a
//! list compiled in, is what lets `/api/md/{path}` know an article that was
//! published after this binary was built, and name the closest real pages when
//! an address does not exist.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::time::Instant;

/// How long a list is served before the next read. A deployment of the site
/// shows up here within this time.
const FRESH: Duration = Duration::from_secs(10 * 60);
/// How long to wait after a failed read. The last good list stays in use.
const RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SitePage {
    pub path: String,
    pub title: String,
    pub description: String,
}

#[derive(Deserialize)]
struct Listing {
    pages: Vec<SitePage>,
}

#[derive(Default)]
struct Held {
    pages: Arc<Vec<SitePage>>,
    next_read: Option<Instant>,
}

#[derive(Clone)]
pub struct SitePages {
    http: reqwest::Client,
    url: String,
    held: Arc<Mutex<Held>>,
}

impl SitePages {
    pub fn new(site_origin: &str) -> anyhow::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .user_agent("gitdebt-api/1")
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(3))
                .build()?,
            url: format!("{site_origin}/pages.json"),
            held: Arc::default(),
        })
    }

    /// The current list. Empty until the first read succeeds. The lock is held
    /// across the read, so a burst of requests costs the site one.
    pub async fn all(&self) -> Arc<Vec<SitePage>> {
        let mut held = self.held.lock().await;
        if held.next_read.is_none_or(|at| at <= Instant::now()) {
            let wait = match self.read().await {
                Ok(pages) => {
                    held.pages = Arc::new(pages);
                    FRESH
                }
                Err(error) => {
                    tracing::warn!(%error, "site page list not read; keeping the last one");
                    RETRY
                }
            };
            held.next_read = Some(Instant::now() + wait);
        }
        held.pages.clone()
    }

    async fn read(&self) -> anyhow::Result<Vec<SitePage>> {
        let listing: Listing = self
            .http
            .get(&self.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .context("request the site page list")?
            .json()
            .await
            .context("parse the site page list")?;
        Ok(listing.pages)
    }
}

/// The lowercase words of a path or a title. Extensions carry no meaning.
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|word| !matches!(word.as_str(), "md" | "html" | "json"))
        .collect()
}

/// How well one candidate word answers one wanted word, from 0 to 1.
fn likeness(wanted: &str, candidate: &str) -> f64 {
    if wanted == candidate {
        return 1.0;
    }
    let shared = wanted
        .bytes()
        .zip(candidate.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let longest = wanted.len().max(candidate.len());
    if shared >= 3 {
        return shared as f64 / longest as f64;
    }
    0.0
}

/// The candidates whose words answer the wanted address best, best first.
///
/// `describe` gives the text a candidate is matched on. A candidate that
/// shares nothing with the address is left out, so the list can be empty.
pub fn closest<'a, T>(
    wanted: &str,
    candidates: impl IntoIterator<Item = &'a T>,
    describe: impl Fn(&T) -> String,
    most: usize,
) -> Vec<&'a T> {
    let wanted = words(wanted);
    let mut scored: Vec<(f64, usize, &'a T)> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(order, candidate)| {
            let has = words(&describe(candidate));
            let score: f64 = wanted
                .iter()
                .map(|word| {
                    has.iter()
                        .map(|other| likeness(word, other))
                        .fold(0.0, f64::max)
                })
                .sum();
            // Of two equal answers, the shorter text says it more exactly.
            let score = score - has.len() as f64 / 1_000.0;
            (score >= 0.5).then_some((score, order, candidate))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(most)
        .map(|(_, _, candidate)| candidate)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<SitePage> {
        [
            ("/", "GitHub star history and repository health charts"),
            ("/blog/bus-factor", "Bus factor of a GitHub repository"),
            ("/docs", "Docs and quickstart"),
            ("/docs/api", "API reference"),
            ("/docs/mcp", "MCP server for GitHub repository data"),
            ("/guides/export-star-history", "Export star history to CSV"),
            ("/pricing", "Pricing: gitdebt is free"),
        ]
        .into_iter()
        .map(|(path, title)| SitePage {
            path: path.to_string(),
            title: title.to_string(),
            description: String::new(),
        })
        .collect()
    }

    fn found(wanted: &str) -> Vec<String> {
        closest(
            wanted,
            &pages(),
            |page| format!("{} {}", page.path, page.title),
            3,
        )
        .into_iter()
        .map(|page| page.path.clone())
        .collect()
    }

    #[test]
    fn a_wrong_address_finds_the_page_it_meant() {
        assert_eq!(found("docs/api-reference")[0], "/docs/api");
        assert_eq!(found("documentation/mcp")[0], "/docs/mcp");
        assert_eq!(found("blog/the-bus-factor.md")[0], "/blog/bus-factor");
        assert_eq!(
            found("guides/star-history-export")[0],
            "/guides/export-star-history"
        );
        assert_eq!(found("price")[0], "/pricing");
    }

    #[test]
    fn an_address_that_shares_nothing_finds_nothing() {
        assert!(found("zzz/qqq").is_empty());
        assert!(found("").is_empty());
    }

    #[test]
    fn the_list_stops_at_its_limit() {
        assert_eq!(found("github star history repository").len(), 3);
    }

    #[tokio::test]
    async fn an_unreachable_site_gives_an_empty_list() {
        let pages = SitePages::new("http://127.0.0.1:9").expect("client");
        assert!(pages.all().await.is_empty());
    }
}
