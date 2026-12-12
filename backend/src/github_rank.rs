//! Where a repository stands among every repository on GitHub, by stars.
//!
//! Two figures, both read from GitHub's repository search count
//! ([`crate::github_search`]) by a paced worker task and stored in Postgres,
//! so request paths only read rows:
//!
//! - a tracked repository's rank: one plus the number of repositories with
//!   more stars than it has;
//! - the star tiers: how many repositories have at least 10, 100, 1k, 10k,
//!   50k and 100k stars.
//!
//! Search leaves forks out, so both are "among non-fork repositories". The
//! search budget allows 30 requests a minute; the task spends at most
//! [`SEARCHES_PER_MINUTE`], most-viewed repositories first, and re-checks each
//! one about daily.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::Row;

use crate::db::Db;
use crate::github::GithubClient;
use crate::github_search::{SearchClient, SearchError};

/// The star counts a tier starts at.
pub const TIER_THRESHOLDS: [i64; 6] = [10, 100, 1_000, 10_000, 50_000, 100_000];

/// The deepest rank a display surface prints. gitdebt never shows a figure
/// that can only read against a repository, and a rank in the millions is one;
/// surfaces leave it out rather than print it. `rank.json` still returns it.
pub const SHOWN_RANK_MAX: i64 = 100_000;

/// A rank fit to print, or `None` when it is past [`SHOWN_RANK_MAX`].
pub fn shown_rank(rank: i64) -> Option<i64> {
    (1..=SHOWN_RANK_MAX).contains(&rank).then_some(rank)
}

/// Searches one leader may spend each minute, below GitHub's 30 so another
/// reader of the same token's search bucket still has room.
const SEARCHES_PER_MINUTE: u64 = 12;
const SEARCH_INTERVAL: Duration = Duration::from_secs(60 / SEARCHES_PER_MINUTE);

/// A rank older than this is checked again. Just under a day, so a daily
/// cadence does not slip a little later every day.
const RANK_TTL_HOURS: i32 = 23;
const TIERS_TTL_HOURS: i32 = 23;

/// Repositories one pass ranks. Five minutes of search budget.
const RANK_BATCH: i64 = 60;

/// Wait before the next pass when nothing was due, and after a failure.
const IDLE: Duration = Duration::from_secs(10 * 60);
const BACKOFF: Duration = Duration::from_secs(60);

/// Session advisory lock for the single leader ("gitdrank").
const LEADER_LOCK_ID: i64 = 0x6769_7464_7261_6e6b;

/// One repository's rank, as last measured.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GithubRank {
    pub rank: i64,
    /// The star count the rank was measured at.
    pub stars: i64,
    pub checked_at: DateTime<Utc>,
}

/// How many GitHub repositories have at least `min_stars` stars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarTier {
    pub min_stars: i64,
    pub repos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarTiers {
    pub tiers: Vec<StarTier>,
    pub checked_at: DateTime<Utc>,
}

/// Run the sweep on exactly one worker replica.
pub fn spawn(database_url: String, db: Db, github: Arc<GithubClient>) {
    let search = SearchClient::new(&github);
    crate::bootstrap::spawn_leader(database_url, LEADER_LOCK_ID, "github-rank", move || {
        run(db.clone(), search.clone())
    });
}

async fn run(db: Db, search: SearchClient) {
    loop {
        let pause = match pass(&db, &search).await {
            Ok(0) => IDLE,
            Ok(searches) => {
                tracing::info!(searches, "github rank sweep pass");
                Duration::ZERO
            }
            Err(error) => {
                tracing::warn!(%error, "github rank sweep failed");
                BACKOFF
            }
        };
        tokio::time::sleep(pause).await;
    }
}

/// One pass: the tiers when they are stale, then a batch of due ranks.
/// Returns the searches spent.
async fn pass(db: &Db, search: &SearchClient) -> Result<usize> {
    let mut spent = 0;
    if tiers_due(db).await? {
        for min_stars in TIER_THRESHOLDS {
            let repos = paced(search.count_above(min_stars - 1)).await;
            spent += 1;
            put_tier(db, min_stars, repos.context("count star tier")?).await?;
        }
    }
    for (repo, stars) in due_ranks(db, RANK_BATCH).await? {
        let above = paced(search.count_above(stars)).await;
        spent += 1;
        match above {
            Ok(above) => put_rank(db, &repo, stars, above + 1).await?,
            // A count that timed out says nothing about this repository;
            // it stays due and the pass moves on.
            Err(SearchError::Incomplete) => {
                tracing::debug!(%repo, "github rank count incomplete; retrying later")
            }
            Err(error) => return Err(error).context("count repositories above"),
        }
    }
    Ok(spent)
}

/// Spend one search, then hold the pace whatever its outcome.
async fn paced<T>(search: impl std::future::Future<Output = T>) -> T {
    let result = search.await;
    tokio::time::sleep(SEARCH_INTERVAL).await;
    result
}

async fn tiers_due(db: &Db) -> Result<bool> {
    let fresh: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM github_star_tiers \
         WHERE min_stars = ANY($1) AND checked_at > NOW() - make_interval(hours => $2)",
    )
    .bind(&TIER_THRESHOLDS[..])
    .bind(TIERS_TTL_HOURS)
    .fetch_one(&db.pool)
    .await
    .context("check star tier freshness")?;
    Ok(fresh < TIER_THRESHOLDS.len() as i64)
}

/// Ranked repositories whose rank is missing or stale, most viewed first.
/// The same rows the leaderboard ranks, so every board row can carry one.
async fn due_ranks(db: &Db, limit: i64) -> Result<Vec<(String, i64)>> {
    let rows = sqlx::query(
        "SELECT r.repo, r.star_count FROM repos r \
         LEFT JOIN repo_github_ranks g ON g.repo = r.repo \
         WHERE r.history_complete AND NOT r.missing \
           AND r.metadata_fetched_at IS NOT NULL AND r.star_count IS NOT NULL \
           AND (g.checked_at IS NULL \
                OR g.checked_at < NOW() - make_interval(hours => $2)) \
         ORDER BY r.view_count DESC, r.repo ASC \
         LIMIT $1",
    )
    .bind(limit)
    .bind(RANK_TTL_HOURS)
    .fetch_all(&db.pool)
    .await
    .context("select due github ranks")?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get("repo")?,
                row.try_get::<i64, _>("star_count")?.max(0),
            ))
        })
        .collect()
}

async fn put_rank(db: &Db, repo: &str, stars: i64, rank: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO repo_github_ranks (repo, stars, rank, checked_at) \
         VALUES ($1, $2, $3, NOW()) \
         ON CONFLICT (repo) DO UPDATE SET \
            stars = EXCLUDED.stars, rank = EXCLUDED.rank, checked_at = EXCLUDED.checked_at",
    )
    .bind(repo)
    .bind(stars)
    .bind(rank)
    .execute(&db.pool)
    .await
    .context("store github rank")?;
    Ok(())
}

async fn put_tier(db: &Db, min_stars: i64, repos: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO github_star_tiers (min_stars, repos, checked_at) \
         VALUES ($1, $2, NOW()) \
         ON CONFLICT (min_stars) DO UPDATE SET \
            repos = EXCLUDED.repos, checked_at = EXCLUDED.checked_at",
    )
    .bind(min_stars)
    .bind(repos)
    .execute(&db.pool)
    .await
    .context("store star tier")?;
    Ok(())
}

/// A repository's stored rank, or `None` before the sweep has reached it.
pub async fn repo_rank(db: &Db, repo: &str) -> Result<Option<GithubRank>> {
    let row = sqlx::query("SELECT rank, stars, checked_at FROM repo_github_ranks WHERE repo = $1")
        .bind(repo)
        .fetch_optional(&db.pool)
        .await
        .context("read github rank")?;
    row.map(|row| {
        Ok(GithubRank {
            rank: row.try_get("rank")?,
            stars: row.try_get("stars")?,
            checked_at: row.try_get("checked_at")?,
        })
    })
    .transpose()
}

/// Every tier, or `None` until each threshold has been counted once. A
/// partial set would draw a figure with a step missing.
pub async fn star_tiers(db: &Db) -> Result<Option<StarTiers>> {
    let rows = sqlx::query(
        "SELECT min_stars, repos, checked_at FROM github_star_tiers \
         WHERE min_stars = ANY($1) ORDER BY min_stars ASC",
    )
    .bind(&TIER_THRESHOLDS[..])
    .fetch_all(&db.pool)
    .await
    .context("read star tiers")?;
    if rows.len() != TIER_THRESHOLDS.len() {
        return Ok(None);
    }
    let mut tiers = Vec::with_capacity(rows.len());
    let mut checked_at: Option<DateTime<Utc>> = None;
    for row in rows {
        let at: DateTime<Utc> = row.try_get("checked_at")?;
        // The figure is as old as its oldest count.
        checked_at = Some(checked_at.map_or(at, |oldest| oldest.min(at)));
        tiers.push(StarTier {
            min_stars: row.try_get("min_stars")?,
            repos: row.try_get("repos")?,
        });
    }
    Ok(checked_at.map(|checked_at| StarTiers { tiers, checked_at }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pace_stays_under_the_search_budget() {
        const { assert!(SEARCHES_PER_MINUTE < 30) };
        assert_eq!(SEARCH_INTERVAL, Duration::from_secs(5));
        // A day of budget re-checks every tracked repository with room to
        // spare: 17,280 searches against roughly 11,400 repositories.
        const { assert!(SEARCHES_PER_MINUTE * 60 * 24 > 15_000) };
    }

    #[test]
    fn only_a_rank_a_repository_would_show_is_shown() {
        assert_eq!(shown_rank(1), Some(1));
        assert_eq!(shown_rank(SHOWN_RANK_MAX), Some(SHOWN_RANK_MAX));
        assert_eq!(shown_rank(SHOWN_RANK_MAX + 1), None);
        assert_eq!(shown_rank(0), None);
    }

    #[test]
    fn tiers_ascend_from_ten_stars() {
        assert!(TIER_THRESHOLDS.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(TIER_THRESHOLDS[0], 10);
    }

    /// Unranked repositories and stale ranks are due, most viewed first; a
    /// rank checked within the TTL is not, and tiers read back only when every
    /// threshold has a count.
    #[tokio::test]
    async fn due_ranks_are_missing_or_stale_and_most_viewed_first() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let prefix = "rank-sweep-test/";
        cleanup(&db, prefix).await;
        for (name, views) in [("fresh", 900), ("stale", 500), ("never", 700)] {
            sqlx::query(
                "INSERT INTO repos (repo, history_complete, metadata_fetched_at, star_count, view_count) \
                 VALUES ($1, TRUE, NOW(), 1234, $2)",
            )
            .bind(format!("{prefix}{name}"))
            .bind(views as i64)
            .execute(&db.pool)
            .await
            .expect("insert repo");
        }
        put_rank(&db, &format!("{prefix}fresh"), 1234, 40)
            .await
            .unwrap();
        put_rank(&db, &format!("{prefix}stale"), 1200, 41)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE repo_github_ranks SET checked_at = NOW() - INTERVAL '2 days' WHERE repo = $1",
        )
        .bind(format!("{prefix}stale"))
        .execute(&db.pool)
        .await
        .unwrap();

        let due: Vec<String> = due_ranks(&db, 100_000)
            .await
            .unwrap()
            .into_iter()
            .map(|(repo, _)| repo)
            .filter(|repo| repo.starts_with(prefix))
            .collect();
        assert_eq!(
            due,
            vec![format!("{prefix}never"), format!("{prefix}stale")]
        );

        let fresh = repo_rank(&db, &format!("{prefix}fresh"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((fresh.rank, fresh.stars), (40, 1234));
        assert!(
            repo_rank(&db, &format!("{prefix}never"))
                .await
                .unwrap()
                .is_none()
        );
        cleanup(&db, prefix).await;
    }

    async fn cleanup(db: &Db, prefix: &str) {
        for statement in [
            "DELETE FROM repo_github_ranks WHERE repo LIKE $1",
            "DELETE FROM repos WHERE repo LIKE $1",
        ] {
            sqlx::query(statement)
                .bind(format!("{prefix}%"))
                .execute(&db.pool)
                .await
                .expect("cleanup");
        }
    }
}
