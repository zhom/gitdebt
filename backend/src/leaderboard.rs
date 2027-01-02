//! Durable repository rankings over calendar dates.
//!
//! A refresh reads completed public histories once and atomically replaces
//! `leaderboard_entries`, one small row per ranked repository. Request paths
//! filter, order and page those rows (`leaderboard_api.rs`). It stores
//! repository aggregates only: no actor or stargazer identity is collected.
//!
//! ## Which day is "today"
//!
//! GitHub's star history counts stars by calendar date, and its dates follow
//! US Pacific time rather than UTC (`star_history.rs`). A series read at an
//! instant has every date before that instant's Pacific date complete; the
//! date it was read on is still filling up. Counting that partial date as
//! "today" is why the day column used to read zero for almost every row.
//!
//! So every window ends on one date, `as_of`: the latest date that at least
//! [`AS_OF_COVERAGE`] of the GitHub star-history series hold complete. The
//! 1-day window is that date, the 7-day window is the seven dates ending on
//! it, and so on. A series that does not reach `as_of` (one the refresh sweep
//! has not re-read yet, or an older archive series) carries no window figures
//! at all, which readers treat as "not measured", never as zero. Total stars
//! rank every complete history.
//!
//! ## Moved repositories
//!
//! A renamed or transferred repository can be stored under both names. It
//! takes one place, under the name GitHub has for it now.
//!
//! ## Movement
//!
//! When `as_of` advances, the snapshot being replaced is kept in
//! `leaderboard_previous`, so a row can say how many places it moved since
//! the previous date.

use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{Postgres, Row, Transaction};
use std::time::Duration;

use crate::db::Db;

const REFRESH_LOCK_ID: i64 = 0x6769_7464_6c62_6401;

/// How often the refresher checks whether `as_of` moved.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

/// A snapshot whose `as_of` has not moved is still rebuilt this often, so star
/// totals and newly complete histories join without waiting for a new date.
const REBUILD_AFTER_HOURS: i64 = 6;

/// Share of GitHub star-history series that must hold `as_of` complete.
pub const AS_OF_COVERAGE: f64 = 0.9;

/// Daily points in a row's sparkline, ending on `as_of`.
pub const SPARK_DAYS: i32 = 30;

/// Start the refresher. The transaction-level advisory lock makes this safe
/// when more than one worker replica is running.
pub fn spawn(db: Db) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = refresh_if_stale(&db).await {
                tracing::warn!(%error, "leaderboard snapshot refresh failed");
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

/// The stored snapshot's dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SnapshotState {
    computed_at: DateTime<Utc>,
    as_of: Option<NaiveDate>,
    previous_as_of: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refresh {
    /// The stored snapshot is current.
    Skip,
    /// Replace the snapshot; keep the previous one.
    Rebuild,
    /// `as_of` moved forward: the stored snapshot becomes the previous one.
    Advance,
}

fn decide(state: Option<SnapshotState>, as_of: Option<NaiveDate>, now: DateTime<Utc>) -> Refresh {
    let Some(state) = state else {
        return Refresh::Rebuild;
    };
    // `None < Some(_)`: the first measured date advances an unmeasured one.
    if as_of > state.as_of {
        Refresh::Advance
    } else if as_of != state.as_of
        || now - state.computed_at >= chrono::Duration::hours(REBUILD_AFTER_HOURS)
    {
        Refresh::Rebuild
    } else {
        Refresh::Skip
    }
}

/// The latest date at least `$1` of GitHub star-history series hold
/// complete: each series is complete through the day before the Pacific date
/// it was read on. NULL when no such series exists.
const AS_OF_SQL: &str = "SELECT percentile_disc($1::float8) WITHIN GROUP (\
         ORDER BY (stargazers_fetched_at AT TIME ZONE 'America/Los_Angeles')::date - 1\
     ) \
     FROM repos \
     WHERE history_source = 'github_history' AND history_complete AND NOT missing \
       AND metadata_fetched_at IS NOT NULL AND star_count IS NOT NULL \
       AND stargazers_fetched_at IS NOT NULL";

/// The whole snapshot for `as_of = $1`, with `$2` sparkline days. Hoisted so
/// the rules it encodes can be asserted without a database.
const SNAPSHOT_SQL: &str = "WITH eligible AS MATERIALIZED (\
         SELECT repo, star_count AS stars, language, created_at, \
                $1::date IS NOT NULL \
                AND history_source = 'github_history' \
                AND (stargazers_fetched_at AT TIME ZONE 'America/Los_Angeles')::date - 1 >= $1::date \
                    AS measured \
         FROM repos \
         WHERE history_complete AND NOT missing \
           AND metadata_fetched_at IS NOT NULL AND star_count IS NOT NULL \
           AND NOT EXISTS (\
               SELECT 1 FROM repos current_name \
               WHERE current_name.repo = repos.moved_to \
                 AND current_name.history_complete AND NOT current_name.missing \
                 AND current_name.metadata_fetched_at IS NOT NULL \
                 AND current_name.star_count IS NOT NULL\
           )\
     ), through AS MATERIALIZED (\
         SELECT e.repo, b.days_back, \
                COALESCE((\
                    SELECT d.position_before + d.stars FROM repo_star_days d \
                    WHERE d.repo = e.repo \
                      AND d.starred_on <= (($1::date - b.days_back)::timestamp AT TIME ZONE 'UTC') \
                    ORDER BY d.starred_on DESC LIMIT 1\
                ), 0) AS stars_through \
         FROM eligible e CROSS JOIN unnest(ARRAY[0, 1, 7, 30, 365]) AS b(days_back) \
         WHERE e.measured\
     ), gains AS (\
         SELECT repo, \
                MAX(stars_through) FILTER (WHERE days_back = 0) AS stars_through, \
                MAX(stars_through) FILTER (WHERE days_back = 0) \
                  - MAX(stars_through) FILTER (WHERE days_back = 1) AS gained_1, \
                MAX(stars_through) FILTER (WHERE days_back = 0) \
                  - MAX(stars_through) FILTER (WHERE days_back = 7) AS gained_7, \
                MAX(stars_through) FILTER (WHERE days_back = 0) \
                  - MAX(stars_through) FILTER (WHERE days_back = 30) AS gained_30, \
                MAX(stars_through) FILTER (WHERE days_back = 0) \
                  - MAX(stars_through) FILTER (WHERE days_back = 365) AS gained_365 \
         FROM through GROUP BY repo\
     ), spark AS (\
         SELECT e.repo, array_agg(COALESCE(d.stars, 0) ORDER BY s.days_back DESC) AS spark \
         FROM eligible e \
         CROSS JOIN generate_series(0, $2::int - 1) AS s(days_back) \
         LEFT JOIN repo_star_days d ON d.repo = e.repo \
              AND d.starred_on = (($1::date - s.days_back)::timestamp AT TIME ZONE 'UTC') \
         WHERE e.measured \
         GROUP BY e.repo\
     ) \
     INSERT INTO leaderboard_entries \
         (repo, stars, language, created_at, gained_1, gained_7, gained_30, gained_365, \
          stars_through, spark) \
     SELECT e.repo, e.stars, e.language, e.created_at, \
            g.gained_1, g.gained_7, g.gained_30, g.gained_365, g.stars_through, s.spark \
     FROM eligible e \
     LEFT JOIN gains g ON g.repo = e.repo \
     LEFT JOIN spark s ON s.repo = e.repo";

pub async fn refresh_if_stale(db: &Db) -> Result<bool> {
    let mut tx = db.pool.begin().await.context("begin leaderboard refresh")?;
    let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(REFRESH_LOCK_ID)
        .fetch_one(&mut *tx)
        .await
        .context("lock leaderboard refresh")?;
    if !acquired {
        return Ok(false);
    }

    let state = load_state(&mut tx).await?;
    let as_of: Option<NaiveDate> = sqlx::query_scalar(AS_OF_SQL)
        .bind(1.0 - AS_OF_COVERAGE)
        .fetch_one(&mut *tx)
        .await
        .context("find leaderboard as-of date")?;
    let action = decide(state, as_of, Utc::now());
    if action == Refresh::Skip {
        return Ok(false);
    }
    let previous_as_of = match action {
        Refresh::Advance => {
            rotate(&mut tx).await?;
            state.and_then(|state| state.as_of)
        }
        _ => state.and_then(|state| state.previous_as_of),
    };
    build(&mut tx, as_of).await?;
    sqlx::query(
        "INSERT INTO leaderboard_snapshot_state (id, computed_at, as_of, previous_as_of) \
         VALUES (TRUE, NOW(), $1, $2) \
         ON CONFLICT (id) DO UPDATE SET computed_at = EXCLUDED.computed_at, \
            as_of = EXCLUDED.as_of, previous_as_of = EXCLUDED.previous_as_of",
    )
    .bind(as_of)
    .bind(previous_as_of)
    .execute(&mut *tx)
    .await
    .context("mark leaderboard snapshot complete")?;
    tx.commit().await.context("commit leaderboard refresh")?;
    tracing::info!(?as_of, ?action, "leaderboard snapshot refreshed");
    Ok(true)
}

async fn load_state(tx: &mut Transaction<'_, Postgres>) -> Result<Option<SnapshotState>> {
    let row = sqlx::query(
        "SELECT computed_at, as_of, previous_as_of FROM leaderboard_snapshot_state WHERE id",
    )
    .fetch_optional(&mut **tx)
    .await
    .context("read leaderboard state")?;
    row.map(|row| {
        Ok(SnapshotState {
            computed_at: row.try_get("computed_at")?,
            as_of: row.try_get("as_of")?,
            previous_as_of: row.try_get("previous_as_of")?,
        })
    })
    .transpose()
}

/// The stored snapshot becomes the previous one.
async fn rotate(tx: &mut Transaction<'_, Postgres>) -> Result<()> {
    sqlx::query("DELETE FROM leaderboard_previous")
        .execute(&mut **tx)
        .await
        .context("clear previous leaderboard")?;
    sqlx::query(
        "INSERT INTO leaderboard_previous \
            (repo, stars, gained_1, gained_7, gained_30, gained_365) \
         SELECT repo, stars, gained_1, gained_7, gained_30, gained_365 \
         FROM leaderboard_entries",
    )
    .execute(&mut **tx)
    .await
    .context("keep previous leaderboard")?;
    Ok(())
}

/// Replace the snapshot with one ending on `as_of`.
async fn build(tx: &mut Transaction<'_, Postgres>, as_of: Option<NaiveDate>) -> Result<()> {
    sqlx::query("DELETE FROM leaderboard_entries")
        .execute(&mut **tx)
        .await
        .context("clear leaderboard")?;
    sqlx::query(SNAPSHOT_SQL)
        .bind(as_of)
        .bind(SPARK_DAYS)
        .execute(&mut **tx)
        .await
        .context("build leaderboard snapshot")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hours: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + hours * 3600, 0).unwrap()
    }

    fn date(day: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(2026, 12, day)
    }

    fn state(as_of: Option<NaiveDate>, hours: i64) -> Option<SnapshotState> {
        Some(SnapshotState {
            computed_at: at(hours),
            as_of,
            previous_as_of: None,
        })
    }

    #[test]
    fn a_new_date_keeps_the_old_snapshot_for_movement() {
        assert_eq!(decide(state(date(9), 0), date(10), at(1)), Refresh::Advance);
        assert_eq!(decide(state(None, 0), date(10), at(1)), Refresh::Advance);
        assert_eq!(decide(None, date(10), at(1)), Refresh::Rebuild);
    }

    #[test]
    fn the_same_date_rebuilds_only_when_old_and_never_rotates() {
        assert_eq!(decide(state(date(10), 0), date(10), at(1)), Refresh::Skip);
        assert_eq!(
            decide(state(date(10), 0), date(10), at(REBUILD_AFTER_HOURS)),
            Refresh::Rebuild
        );
        // A date moving back (the sweep fell behind) is rebuilt in place: the
        // previous snapshot is still the older one.
        assert_eq!(decide(state(date(10), 0), date(9), at(1)), Refresh::Rebuild);
    }

    /// Only a series that reaches `as_of` in GitHub's own calendar contributes
    /// window figures, and the windows are differences of the running total
    /// at date boundaries, so a partial date can never be counted.
    #[test]
    fn windows_end_on_a_complete_date() {
        assert!(SNAPSHOT_SQL.contains(
            "(stargazers_fetched_at AT TIME ZONE 'America/Los_Angeles')::date - 1 >= $1::date"
        ));
        assert!(SNAPSHOT_SQL.contains("AND history_source = 'github_history'"));
        assert!(SNAPSHOT_SQL.contains("unnest(ARRAY[0, 1, 7, 30, 365])"));
        assert!(AS_OF_SQL.contains("history_source = 'github_history'"));
        assert!((0.5..1.0).contains(&AS_OF_COVERAGE));
    }

    /// Builds a snapshot inside a rolled-back transaction: a measured series
    /// gets window figures and a 30-point spark that ends on `as_of`, and an
    /// unmeasured one gets none.
    #[tokio::test]
    async fn snapshot_counts_complete_dates_only() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let prefix = "leaderboard-snapshot-test/";
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        // Read on Dec 11, Pacific afternoon: Dec 10 is complete.
        let read_at = "2026-12-11T23:00:00Z";
        for (name, source, read) in [
            ("measured", "github_history", read_at),
            ("behind", "github_history", "2026-12-10T12:00:00Z"),
        ] {
            sqlx::query(
                "INSERT INTO repos (repo, history_complete, history_source, metadata_fetched_at, \
                    stargazers_fetched_at, star_count, language) \
                 VALUES ($1, TRUE, $2, NOW(), $3::timestamptz, 500, 'Rust')",
            )
            .bind(format!("{prefix}{name}"))
            .bind(source)
            .bind(read)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        // 100 stars in March, 5 on Dec 4, 7 on Dec 10, 9 on Dec 11 (partial).
        for (day, stars, before) in [
            ("2026-03-01", 100, 0),
            ("2026-12-04", 5, 100),
            ("2026-12-10", 7, 105),
            ("2026-12-11", 9, 112),
        ] {
            sqlx::query(
                "INSERT INTO repo_star_days (repo, starred_on, stars, position_before) \
                 VALUES ($1, ($2::date)::timestamp AT TIME ZONE 'UTC', $3, $4)",
            )
            .bind(format!("{prefix}measured"))
            .bind(day)
            .bind(stars)
            .bind(before as i64)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        build(&mut tx, Some(as_of)).await.unwrap();

        let row = sqlx::query(
            "SELECT gained_1, gained_7, gained_30, gained_365, stars_through, spark \
             FROM leaderboard_entries WHERE repo = $1",
        )
        .bind(format!("{prefix}measured"))
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let gains: [i64; 4] = [
            row.get("gained_1"),
            row.get("gained_7"),
            row.get("gained_30"),
            row.get("gained_365"),
        ];
        assert_eq!(gains, [7, 12, 12, 112]);
        assert_eq!(
            row.get::<i64, _>("stars_through"),
            112,
            "Dec 11 is not counted"
        );
        let spark: Vec<i32> = row.get("spark");
        assert_eq!(spark.len(), SPARK_DAYS as usize);
        assert_eq!(spark[spark.len() - 1], 7, "the spark ends on as_of");
        assert_eq!(spark[spark.len() - 7], 5);
        assert_eq!(spark.iter().sum::<i32>(), 12);

        let behind: (Option<i64>, Option<Vec<i32>>) =
            sqlx::query_as("SELECT gained_1, spark FROM leaderboard_entries WHERE repo = $1")
                .bind(format!("{prefix}behind"))
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(
            behind,
            (None, None),
            "a series short of as_of is not measured"
        );

        // A repository that is stored under its old name too is ranked once.
        sqlx::query("UPDATE repos SET moved_to = $2 WHERE repo = $1")
            .bind(format!("{prefix}behind"))
            .bind(format!("{prefix}measured"))
            .execute(&mut *tx)
            .await
            .unwrap();
        build(&mut tx, Some(as_of)).await.unwrap();
        let ranked: Vec<String> = sqlx::query_scalar(
            "SELECT repo FROM leaderboard_entries WHERE repo LIKE $1 || '%' ORDER BY repo",
        )
        .bind(prefix)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(ranked, [format!("{prefix}measured")]);
        tx.rollback().await.unwrap();
    }
}
