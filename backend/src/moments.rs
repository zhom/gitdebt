//! Hacker News stories that linked a repository, so a star spike can show
//! what caused it.
//!
//! A sharp day on a star curve is usually a launch somebody else wrote about.
//! Hacker News is the most common one and the only one with an open search
//! API (`hn.algolia.com`), so gitdebt stores each story that linked the
//! repository itself: its title, link, points, comments and day. The day's
//! stars come from the repository's own series at read time
//! (`star_insights::moment_records`). No account or author is stored.
//!
//! Read surfaces use Postgres only. A background sweep in the worker refreshes
//! each tracked repository about weekly; it never spends GitHub budget.

use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::Row;

use crate::db::Db;

const SEARCH_URL: &str = "https://hn.algolia.com/api/v1/search";

/// Stories kept per repository, most points first.
const KEEP: usize = 10;

/// A story with fewer points never reached the front page.
const MIN_POINTS: i64 = 10;

/// How long a repository's stories serve before the sweep looks again.
const REFRESH_AFTER: chrono::Duration = chrono::Duration::days(7);

/// Repositories one sweep pass looks up, one second apart.
const SWEEP_BATCH: i64 = 60;

const SWEEP_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// One story that linked the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub points: i64,
    pub comments: i64,
    pub posted_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    points: Option<i64>,
    num_comments: Option<i64>,
    created_at: DateTime<Utc>,
}

/// Whether `url` presents `repo` itself (`owner/name`, any case): the
/// repository's front page, its releases, a branch or folder, or its README.
///
/// Stories that link an issue, a pull request, a commit, a discussion or a
/// security advisory are left out. Those are usually about a problem, and a
/// maintainer must be able to link a gitdebt report without it surfacing one.
/// A repository whose name only starts the same never matches
/// (`facebook/react` is not `facebook/react-native`).
pub fn links_repo(url: &str, repo: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.host_str(), Some("github.com" | "www.github.com")) {
        return false;
    }
    let path = parsed.path().trim_end_matches('/').to_ascii_lowercase();
    let want = format!("/{}", repo.to_ascii_lowercase());
    let Some(rest) = path.strip_prefix(&want) else {
        return false;
    };
    if rest.is_empty() {
        return true;
    }
    let mut parts = rest.split('/').skip(1);
    match (parts.next(), parts.next(), parts.next()) {
        (Some("releases" | "tree"), _, _) => true,
        (Some("blob"), Some(_), Some(file)) => file.starts_with("readme"),
        _ => false,
    }
}

/// Words that mark a story as being about a problem rather than about the
/// project: a vulnerability, an outage, a dispute, an absence. Matched on
/// word boundaries, on top of [`crate::safe_copy::BANNED_WORDS`].
const PROBLEM_WORDS: &[&str] = &[
    "archived",
    "backdoor",
    "banned",
    "breach",
    "broke",
    "broken",
    "bug",
    "bugs",
    "can't",
    "compromised",
    "controversy",
    "cve",
    "deprecated",
    "ditch",
    "doesn't",
    "drama",
    "exploit",
    "fail",
    "failed",
    "failure",
    "fake",
    "farewell",
    "goodbye",
    "harmful",
    "hate",
    "isn't",
    "issue",
    "lawsuit",
    "leak",
    "leaked",
    "malware",
    "never",
    "no longer",
    "not",
    "outage",
    "problem",
    "relicense",
    "removed",
    "scam",
    "security",
    "shut down",
    "shutting down",
    "slow",
    "steal",
    "stolen",
    "stop",
    "stopped",
    "sucks",
    "sunset",
    "unusable",
    "vulnerability",
    "vulnerable",
    "won't",
    "worst",
];

/// Whether a story's title can sit on a maintainer's own report: it states
/// a launch, a release or what the project is, and nothing that reads as a
/// problem.
fn title_reads_well(title: &str) -> bool {
    let lower = title.to_lowercase();
    crate::safe_copy::banned_words(&lower).is_empty()
        && !PROBLEM_WORDS
            .iter()
            .any(|word| crate::safe_copy::contains_word(&lower, word))
}

fn keep(repo: &str, hits: Vec<Hit>) -> Vec<Moment> {
    let mut moments: Vec<Moment> = hits
        .into_iter()
        .filter_map(|hit| {
            let url = hit.url?;
            let points = hit.points.unwrap_or(0);
            let title = hit.title.as_deref().unwrap_or_default();
            (points >= MIN_POINTS && links_repo(&url, repo) && title_reads_well(title)).then(|| {
                Moment {
                    external_id: hit.object_id,
                    title: hit.title.unwrap_or_default().chars().take(300).collect(),
                    url,
                    points,
                    comments: hit.num_comments.unwrap_or(0).max(0),
                    posted_at: hit.created_at,
                }
            })
        })
        .collect();
    moments.sort_by(|a, b| b.points.cmp(&a.points).then(a.posted_at.cmp(&b.posted_at)));
    moments.truncate(KEEP);
    moments
}

fn search_url(repo: &str) -> Result<url::Url> {
    let mut url = url::Url::parse(SEARCH_URL)?;
    url.query_pairs_mut()
        .append_pair("query", &format!("github.com/{repo}"))
        .append_pair("restrictSearchableAttributes", "url")
        .append_pair("tags", "story")
        .append_pair("hitsPerPage", "50");
    Ok(url)
}

async fn search(http: &reqwest::Client, repo: &str) -> Result<Vec<Moment>> {
    let response: SearchResponse = http
        .get(search_url(repo)?)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(keep(repo, response.hits))
}

/// Replace a repository's stories and stamp the check, in one transaction.
async fn put(db: &Db, repo: &str, moments: &[Moment]) -> Result<()> {
    let mut tx = db.pool.begin().await?;
    sqlx::query("DELETE FROM repo_moments WHERE repo = $1")
        .bind(repo)
        .execute(&mut *tx)
        .await?;
    for moment in moments {
        sqlx::query(
            "INSERT INTO repo_moments \
                (repo, source, external_id, title, url, points, comments, posted_at) \
             VALUES ($1, 'hacker_news', $2, $3, $4, $5, $6, $7)",
        )
        .bind(repo)
        .bind(&moment.external_id)
        .bind(&moment.title)
        .bind(&moment.url)
        .bind(moment.points)
        .bind(moment.comments)
        .bind(moment.posted_at)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE repos SET moments_checked_at = NOW() WHERE repo = $1")
        .bind(repo)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// A repository's stored stories, most points first.
pub async fn get(db: &Db, repo: &str) -> Result<Vec<Moment>> {
    let rows = sqlx::query(
        "SELECT external_id, title, url, points, comments, posted_at FROM repo_moments \
         WHERE repo = $1 ORDER BY points DESC, posted_at",
    )
    .bind(repo)
    .fetch_all(&db.pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(Moment {
                external_id: row.try_get("external_id")?,
                title: row.try_get("title")?,
                url: row.try_get("url")?,
                points: row.try_get("points")?,
                comments: row.try_get("comments")?,
                posted_at: row.try_get("posted_at")?,
            })
        })
        .collect()
}

/// One pass: repositories with a published history whose stories are unread
/// or older than [`REFRESH_AFTER`], most viewed first.
async fn sweep(db: &Db, http: &reqwest::Client) -> Result<usize> {
    let repos: Vec<String> = sqlx::query_scalar(
        "SELECT repo FROM repos \
         WHERE history_complete AND NOT missing AND metadata_fetched_at IS NOT NULL \
           AND (moments_checked_at IS NULL OR moments_checked_at < $1) \
         ORDER BY moments_checked_at NULLS FIRST, view_count DESC, repo \
         LIMIT $2",
    )
    .bind(Utc::now() - REFRESH_AFTER)
    .bind(SWEEP_BATCH)
    .fetch_all(&db.pool)
    .await?;
    let mut done = 0;
    for repo in repos {
        match search(http, &repo).await {
            Ok(moments) => {
                put(db, &repo, &moments).await?;
                done += 1;
            }
            Err(error) => {
                tracing::warn!(%repo, %error, "hacker news lookup failed");
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(done)
}

/// Spawn the weekly story sweep (startup, then every ten minutes).
pub fn spawn(db: Db) -> Result<()> {
    let http = reqwest::Client::builder()
        .user_agent(concat!("gitdebt/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .build()
        .context("hacker news client")?;
    tokio::spawn(async move {
        loop {
            match sweep(&db, &http).await {
                Ok(0) => {}
                Ok(done) => tracing::info!(done, "hacker news stories refreshed"),
                Err(error) => tracing::warn!(%error, "hacker news sweep failed"),
            }
            tokio::time::sleep(SWEEP_INTERVAL).await;
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_repository_itself_matches() {
        let repo = "facebook/react";
        assert!(links_repo("https://github.com/facebook/react", repo));
        assert!(links_repo("https://github.com/Facebook/React/", repo));
        assert!(links_repo(
            "https://github.com/facebook/react/releases/tag/v19.0.0",
            repo
        ));
        assert!(links_repo(
            "https://github.com/facebook/react/blob/main/README.md",
            repo
        ));
        assert!(!links_repo(
            "https://github.com/facebook/react-native",
            repo
        ));
        assert!(!links_repo("https://example.com/facebook/react", repo));
        assert!(!links_repo("not a url", repo));
        // Problem reports never become a repository's moments.
        for path in [
            "issues/13525",
            "pull/1",
            "commit/26684cf",
            "discussions/9",
            "security/advisories/GHSA-1",
            "blob/main/CHANGELOG.md",
        ] {
            let url = format!("https://github.com/facebook/react/{path}");
            assert!(!links_repo(&url, repo), "{path}");
        }
    }

    /// Stories are replaced whole and stamp the check in one transaction.
    #[tokio::test]
    async fn stories_round_trip_and_stamp_the_check() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let repo = format!("gitdebt-moments-test/{}", std::process::id());
        sqlx::query("INSERT INTO repos (repo) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(&repo)
            .execute(&db.pool)
            .await
            .unwrap();
        let story = |id: &str, points: i64| Moment {
            external_id: id.into(),
            title: id.into(),
            url: format!("https://github.com/{repo}"),
            points,
            comments: 1,
            posted_at: Utc::now(),
        };
        put(&db, &repo, &[story("a", 20), story("b", 90)])
            .await
            .unwrap();
        put(&db, &repo, &[story("c", 50), story("d", 70)])
            .await
            .unwrap();
        let stored: Vec<String> = get(&db, &repo)
            .await
            .unwrap()
            .into_iter()
            .map(|moment| moment.external_id)
            .collect();
        assert_eq!(stored, vec!["d", "c"], "replaced whole, most points first");
        let checked: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT moments_checked_at FROM repos WHERE repo = $1")
                .bind(&repo)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert!(checked.is_some());
        for statement in [
            "DELETE FROM repo_moments WHERE repo = $1",
            "DELETE FROM repos WHERE repo = $1",
        ] {
            sqlx::query(statement)
                .bind(&repo)
                .execute(&db.pool)
                .await
                .unwrap();
        }
    }

    #[test]
    fn only_titles_that_read_well_are_kept() {
        assert!(title_reads_well(
            "Show HN: Donut Browser, an open-source browser"
        ));
        assert!(title_reads_well("React Native 0.59.0-rc.0 released"));
        for title in [
            "React has not had a new release since June 2022",
            "RCE Vulnerability in React and Next.js",
            "Issue: Claude Code is unusable for complex engineering tasks",
            "Why the project is dead",
        ] {
            assert!(!title_reads_well(title), "{title}");
        }
    }

    #[test]
    fn small_and_unrelated_stories_are_dropped() {
        let hit = |id: &str, url: &str, points: i64| Hit {
            object_id: id.into(),
            title: Some(id.into()),
            url: Some(url.into()),
            points: Some(points),
            num_comments: Some(3),
            created_at: Utc::now(),
        };
        let kept = keep(
            "facebook/react",
            vec![
                hit("small", "https://github.com/facebook/react", 4),
                hit("other", "https://github.com/facebook/react-native", 900),
                hit("big", "https://github.com/facebook/react", 300),
                hit("bigger", "https://github.com/facebook/react/releases", 700),
                hit("issue", "https://github.com/facebook/react/issues/1", 999),
            ],
        );
        let ids: Vec<&str> = kept.iter().map(|m| m.external_id.as_str()).collect();
        assert_eq!(ids, vec!["bigger", "big"]);
    }
}
