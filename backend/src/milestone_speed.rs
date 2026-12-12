//! How a repository's climb to a star milestone compares with every
//! repository gitdebt tracks that reached the same milestone.
//!
//! Stated only in the favourable direction: "reached 1k stars faster than 87%
//! of the 2,959 tracked repositories that reached 1k". A repository slower
//! than the median gets no comparison at all, so the fact can only ever help
//! the maintainer who links to it.
//!
//! The corpus is the day each GitHub star history crossed each milestone,
//! measured from the repository's creation date. It is read in one query
//! (each crossing is the single day row whose star range spans the
//! milestone) and kept per process for [`TTL`], refreshed in the background
//! so no request waits on it.

use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::db::Db;

/// Milestones compared. The same rungs the report's milestone list uses.
pub const MILESTONES: [u32; 4] = [100, 1_000, 10_000, 100_000];

/// Fewer repositories than this make a share too coarse to state.
const MIN_CORPUS: usize = 100;

/// A share below this is not stated: the comparison would not flatter.
const MIN_FAVOURABLE_PERCENT: u8 = 50;

/// How long one measurement serves before a background refresh.
const TTL: Duration = Duration::from_secs(12 * 60 * 60);

/// Days from creation to each milestone across the tracked corpus, sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MilestoneSpeeds {
    days: [Vec<u32>; 4],
}

/// One favourable comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct FasterThan {
    /// Share of the corpus that took longer, in whole percent.
    pub percent: u8,
    /// Tracked repositories that reached the milestone.
    pub of_repositories: u32,
}

impl MilestoneSpeeds {
    fn from_rows(rows: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut speeds = Self::default();
        for (stars, days) in rows {
            if let Some(index) = MILESTONES.iter().position(|rung| *rung == stars) {
                speeds.days[index].push(days);
            }
        }
        for days in &mut speeds.days {
            days.sort_unstable();
        }
        speeds
    }

    /// The comparison for a repository that reached `milestone` in `days`,
    /// or `None` when it would not be favourable or the corpus is too small.
    pub fn faster_than(&self, milestone: u32, days: u32) -> Option<FasterThan> {
        let index = MILESTONES.iter().position(|rung| *rung == milestone)?;
        let corpus = &self.days[index];
        if corpus.len() < MIN_CORPUS {
            return None;
        }
        // Repositories that needed strictly more days.
        let slower = corpus.len() - corpus.partition_point(|other| *other <= days);
        let percent = u8::try_from(slower * 100 / corpus.len()).unwrap_or(100);
        (percent >= MIN_FAVOURABLE_PERCENT).then(|| FasterThan {
            percent,
            of_repositories: u32::try_from(corpus.len()).unwrap_or(u32::MAX),
        })
    }
}

/// Read the whole corpus. About 0.2 s per milestone on the production table.
async fn measure(db: &Db) -> Result<MilestoneSpeeds> {
    let rows: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT rung.stars::INT, \
                GREATEST(0, days.starred_on::DATE - repos.created_at::DATE)::INT \
         FROM UNNEST($1::BIGINT[]) AS rung(stars) \
         JOIN repo_star_days days \
           ON days.position_before < rung.stars \
          AND days.position_before + days.stars >= rung.stars \
         JOIN repos ON repos.repo = days.repo \
         WHERE repos.history_source = 'github_history' AND repos.history_complete \
           AND NOT repos.missing AND repos.created_at IS NOT NULL",
    )
    .bind(MILESTONES.map(i64::from).to_vec())
    .fetch_all(&db.pool)
    .await?;
    Ok(MilestoneSpeeds::from_rows(rows.into_iter().filter_map(
        |(stars, days)| Some((u32::try_from(stars).ok()?, u32::try_from(days).ok()?)),
    )))
}

struct Cached {
    speeds: Option<Arc<MilestoneSpeeds>>,
    measured_at: Option<Instant>,
    refreshing: bool,
}

fn cell() -> &'static RwLock<Cached> {
    static CELL: OnceLock<RwLock<Cached>> = OnceLock::new();
    CELL.get_or_init(|| {
        RwLock::new(Cached {
            speeds: None,
            measured_at: None,
            refreshing: false,
        })
    })
}

/// The last measurement, starting a background refresh when it is missing
/// or older than [`TTL`]. Never waits on the database.
pub fn current(db: &Db) -> Option<Arc<MilestoneSpeeds>> {
    let stale = {
        let cached = cell()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let due = cached.measured_at.is_none_or(|at| at.elapsed() >= TTL);
        if !due || cached.refreshing {
            return cached.speeds.clone();
        }
        cached.speeds.clone()
    };
    {
        let mut cached = cell()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cached.refreshing {
            return stale;
        }
        cached.refreshing = true;
    }
    let db = db.clone();
    tokio::spawn(async move {
        let measured = measure(&db).await;
        let mut cached = cell()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cached.refreshing = false;
        match measured {
            Ok(speeds) => {
                cached.speeds = Some(Arc::new(speeds));
                cached.measured_at = Some(Instant::now());
            }
            Err(error) => tracing::warn!(%error, "milestone speed measurement failed"),
        }
    });
    stale
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus(days: impl IntoIterator<Item = u32>) -> MilestoneSpeeds {
        MilestoneSpeeds::from_rows(days.into_iter().map(|days| (1_000, days)))
    }

    #[test]
    fn only_a_favourable_share_is_stated() {
        // 200 repositories took 1..=200 days.
        let speeds = corpus(1..=200);
        let fast = speeds.faster_than(1_000, 10).unwrap();
        assert_eq!(fast.percent, 95);
        assert_eq!(fast.of_repositories, 200);
        assert_eq!(speeds.faster_than(1_000, 100).map(|f| f.percent), Some(50));
        // Slower than the median: no comparison at all.
        assert_eq!(speeds.faster_than(1_000, 101), None);
        assert_eq!(speeds.faster_than(1_000, 500), None);
    }

    #[test]
    fn a_small_corpus_or_unknown_rung_says_nothing() {
        assert_eq!(corpus(1..=50).faster_than(1_000, 1), None);
        assert_eq!(corpus(1..=200).faster_than(10_000, 1), None);
        assert_eq!(corpus(1..=200).faster_than(42, 1), None);
    }
}
