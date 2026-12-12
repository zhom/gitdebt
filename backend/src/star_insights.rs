//! Growth facts read from a daily star series, for the report and embeds.
//!
//! Every fact here is one a maintainer can link to without it working
//! against them: records, streaks and milestones reached or ahead. Nothing
//! compares a repository with its own past to call it slower, and a forecast
//! exists only while stars are arriving. A fact that would read badly is not
//! computed at all, rather than computed and hidden by a caller.
//!
//! Pure: input is the series as `(calendar date, stars gained that day)` in
//! ascending date order, plus today's date where a fact needs one.

use chrono::{Datelike, Days, NaiveDate};
use serde::Serialize;

/// Round numbers a next milestone can be.
const MILESTONE_LADDER: [u64; 16] = [
    10, 25, 50, 100, 250, 500, 1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000,
    500_000, 1_000_000,
];

/// Days of recent history a pace is measured over.
const PACE_WINDOW_DAYS: u64 = 90;

/// Furthest ahead a next milestone is forecast. Past this the date says more
/// about the arithmetic than about the repository.
const FORECAST_HORIZON_DAYS: u64 = 3 * 365;

/// The longest run of consecutive calendar days that each brought a star.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarStreak {
    pub days: u32,
    pub from: NaiveDate,
    pub to: NaiveDate,
}

/// The calendar year that brought the most stars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BestYear {
    pub year: i32,
    pub stars_gained: u64,
}

/// The next round number of stars, when the recent pace reaches it within
/// [`FORECAST_HORIZON_DAYS`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NextMilestone {
    pub stars: u64,
    pub expected_on: NaiveDate,
    /// Stars gained over the last [`PACE_WINDOW_DAYS`] days, the pace the
    /// date assumes.
    pub stars_last_90_days: u64,
}

/// A story that linked the repository, with the stars that arrived around it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MomentRecord {
    pub source: &'static str,
    pub title: String,
    pub url: String,
    pub points: i64,
    pub comments: i64,
    pub posted_on: NaiveDate,
    /// Stars on the day of the story and the [`MOMENT_TAIL_DAYS`] after it.
    pub stars_gained: u64,
}

/// Days after a story whose stars still count toward it.
pub const MOMENT_TAIL_DAYS: u64 = 2;

/// Stories, each with the stars its day and the next [`MOMENT_TAIL_DAYS`]
/// brought, in the order given. A story before the series begins keeps a
/// count of zero rather than being dropped: the link is still a fact.
pub fn moment_records(
    daily: &[(NaiveDate, u64)],
    moments: &[crate::moments::Moment],
) -> Vec<MomentRecord> {
    moments
        .iter()
        .map(|moment| {
            let posted_on = moment.posted_at.date_naive();
            let until = posted_on
                .checked_add_days(Days::new(MOMENT_TAIL_DAYS))
                .unwrap_or(posted_on);
            MomentRecord {
                source: "hacker_news",
                title: moment.title.clone(),
                url: moment.url.clone(),
                points: moment.points,
                comments: moment.comments,
                posted_on,
                stars_gained: daily
                    .iter()
                    .filter(|(day, _)| *day >= posted_on && *day <= until)
                    .map(|(_, gained)| *gained)
                    .sum(),
            }
        })
        .collect()
}

/// Days that brought at least one star.
pub fn days_with_stars(daily: &[(NaiveDate, u64)]) -> u32 {
    let days = daily.iter().filter(|(_, stars)| *stars > 0).count();
    u32::try_from(days).unwrap_or(u32::MAX)
}

/// The longest streak, if any run is at least two days long.
pub fn longest_streak(daily: &[(NaiveDate, u64)]) -> Option<StarStreak> {
    let mut best: Option<StarStreak> = None;
    let mut current: Option<StarStreak> = None;
    for (day, _) in daily.iter().filter(|(_, stars)| *stars > 0) {
        current = Some(match current {
            Some(run) if run.to.checked_add_days(Days::new(1)) == Some(*day) => StarStreak {
                days: run.days.saturating_add(1),
                to: *day,
                ..run
            },
            _ => StarStreak {
                days: 1,
                from: *day,
                to: *day,
            },
        });
        if let Some(run) = &current
            && best.as_ref().is_none_or(|record| run.days > record.days)
        {
            best = Some(run.clone());
        }
    }
    best.filter(|run| run.days >= 2)
}

/// The calendar year with the most stars. Ties go to the earlier year.
pub fn best_year(daily: &[(NaiveDate, u64)]) -> Option<BestYear> {
    let mut best: Option<BestYear> = None;
    let mut year: Option<BestYear> = None;
    for (day, stars) in daily {
        year = Some(match year {
            Some(current) if current.year == day.year() => BestYear {
                stars_gained: current.stars_gained.saturating_add(*stars),
                ..current
            },
            Some(previous) => {
                keep_better(&mut best, previous);
                BestYear {
                    year: day.year(),
                    stars_gained: *stars,
                }
            }
            None => BestYear {
                year: day.year(),
                stars_gained: *stars,
            },
        });
    }
    if let Some(last) = year {
        keep_better(&mut best, last);
    }
    best.filter(|year| year.stars_gained > 0)
}

fn keep_better(best: &mut Option<BestYear>, candidate: BestYear) {
    if best
        .as_ref()
        .is_none_or(|record| candidate.stars_gained > record.stars_gained)
    {
        *best = Some(candidate);
    }
}

/// The next round number above `total`, and the date the last
/// [`PACE_WINDOW_DAYS`] days' pace reaches it. `None` when no stars arrived
/// in that window, when there is no rung left, or when the date is past
/// [`FORECAST_HORIZON_DAYS`].
pub fn next_milestone(
    daily: &[(NaiveDate, u64)],
    total: u64,
    today: NaiveDate,
) -> Option<NextMilestone> {
    let stars = MILESTONE_LADDER.into_iter().find(|rung| *rung > total)?;
    let window_start = today.checked_sub_days(Days::new(PACE_WINDOW_DAYS - 1))?;
    let recent: u64 = daily
        .iter()
        .filter(|(day, _)| *day >= window_start && *day <= today)
        .map(|(_, gained)| *gained)
        .sum();
    if recent == 0 {
        return None;
    }
    let needed = stars - total;
    // Whole days at the window's average pace, rounded up.
    let days = needed
        .saturating_mul(PACE_WINDOW_DAYS)
        .div_ceil(recent)
        .max(1);
    if days > FORECAST_HORIZON_DAYS {
        return None;
    }
    Some(NextMilestone {
        stars,
        expected_on: today.checked_add_days(Days::new(days))?,
        stars_last_90_days: recent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn streak_is_the_longest_unbroken_run() {
        let daily = vec![
            (d("2026-01-01"), 3),
            (d("2026-01-02"), 1),
            (d("2026-01-04"), 2),
            (d("2026-01-05"), 1),
            (d("2026-01-06"), 4),
            (d("2026-01-07"), 0),
            (d("2026-01-08"), 1),
        ];
        assert_eq!(
            longest_streak(&daily),
            Some(StarStreak {
                days: 3,
                from: d("2026-01-04"),
                to: d("2026-01-06"),
            })
        );
        assert_eq!(days_with_stars(&daily), 6);
        // A single starred day is not a streak worth stating.
        assert_eq!(longest_streak(&[(d("2026-01-01"), 9)]), None);
        assert_eq!(longest_streak(&[]), None);
    }

    #[test]
    fn a_moment_counts_its_day_and_the_two_after() {
        let daily = vec![
            (d("2026-03-01"), 5),
            (d("2026-03-02"), 40),
            (d("2026-03-03"), 30),
            (d("2026-03-04"), 20),
            (d("2026-03-05"), 9),
        ];
        let story = crate::moments::Moment {
            external_id: "1".into(),
            title: "Show HN".into(),
            url: "https://github.com/o/r".into(),
            points: 300,
            comments: 80,
            posted_at: chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 3, 2, 15, 0, 0)
                .unwrap(),
        };
        let records = moment_records(&daily, &[story]);
        assert_eq!(records[0].posted_on, d("2026-03-02"));
        assert_eq!(records[0].stars_gained, 90);
    }

    #[test]
    fn best_year_sums_calendar_years() {
        let daily = vec![
            (d("2024-12-31"), 5),
            (d("2025-01-01"), 4),
            (d("2025-06-01"), 4),
            (d("2026-02-01"), 7),
        ];
        assert_eq!(
            best_year(&daily),
            Some(BestYear {
                year: 2025,
                stars_gained: 8
            })
        );
        assert_eq!(best_year(&[]), None);
    }

    #[test]
    fn next_milestone_uses_the_recent_pace() {
        let today = d("2026-12-12");
        // 90 stars over the last 90 days: one a day.
        let daily: Vec<(NaiveDate, u64)> = (0..90)
            .map(|offset| (today - chrono::Duration::days(offset), 1))
            .collect();
        let next = next_milestone(&daily, 960, today).unwrap();
        assert_eq!(next.stars, 1_000);
        assert_eq!(next.stars_last_90_days, 90);
        assert_eq!(next.expected_on, d("2027-01-21"));
    }

    /// No forecast while no stars arrive, and none so far out that it reads
    /// as a slow repository rather than a date.
    #[test]
    fn next_milestone_is_absent_when_it_would_read_badly() {
        let today = d("2026-12-12");
        let old = vec![(d("2020-01-01"), 500)];
        assert_eq!(next_milestone(&old, 500, today), None);
        let trickle = vec![(today, 1)];
        assert_eq!(next_milestone(&trickle, 90_001, today), None);
        assert_eq!(next_milestone(&trickle, 2_000_000, today), None);
    }
}
