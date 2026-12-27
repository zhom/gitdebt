//! The commit calendar, built as a model.
//!
//! One column for each day, seven days deep and a year long, drawn in one
//! fixed axonometric projection. A column's height and ink both state the
//! commits of its day. The busiest day is the one red column on the sheet.
//!
//! Each column links to that day's commits and carries its reading as a
//! `<title>`, so the sheet answers the pointer wherever it is opened as a
//! document. In a README it is an image: there the motion carries it.

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate};

use crate::motion::{self, CYCLE_S, tone};
use crate::repo_charts::DayCount;
use crate::sheet::{Sheet, WIDTH};
use crate::texture::{SANS, coord, escape_xml};
use crate::theme::Theme;

/// Step along the weeks (to the right, away from the reader) and along the
/// days (to the right, toward the reader).
const WEEK: (f32, f32) = (13.2, -4.4);
const DAY: (f32, f32) = (8.6, 5.6);
/// Share of a step the column fills. The rest is the street between columns.
const FILL: f32 = 0.84;
const TOWER: f32 = 132.0;
const SLAB: f32 = 2.0;

/// What one calendar is drawn from.
pub struct Skyline<'a> {
    /// `owner/repo`, or `@login` for a profile.
    pub subject: &'a str,
    /// What the figure counts, lettered after it: "commits in 2026".
    pub measure: &'a str,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub days: &'a [DayCount],
    /// First day the analysis read, when its window is capped. A day before it
    /// is unobserved, which is not the same as empty.
    pub analyzed_from: Option<NaiveDate>,
}

/// The three visible faces of one ink: top, week side, day side.
fn faces(ink: &str, theme: &Theme) -> [String; 3] {
    if theme.dark {
        [
            ink.to_string(),
            tone(ink, theme.bg, 0.34),
            tone(ink, theme.bg, 0.58),
        ]
    } else {
        [
            tone(ink, theme.bg, 0.42),
            tone(ink, theme.bg, 0.18),
            ink.to_string(),
        ]
    }
}

fn level(count: i64, steps: (i64, i64, i64)) -> usize {
    match count {
        ..=0 => 0,
        n if n <= steps.0 => 1,
        n if n <= steps.1 => 2,
        n if n <= steps.2 => 3,
        _ => 4,
    }
}

fn quartiles(counts: impl Iterator<Item = i64>) -> (i64, i64, i64) {
    let mut sorted: Vec<i64> = counts.filter(|count| *count > 0).collect();
    sorted.sort_unstable();
    let at = |share: f32| {
        sorted
            .get(((sorted.len().max(1) - 1) as f32 * share).round() as usize)
            .copied()
            .unwrap_or(0)
    };
    (at(0.25), at(0.5), at(0.75))
}

/// The longest run of consecutive days with a commit.
fn longest_run(counts: &BTreeMap<NaiveDate, i64>) -> i64 {
    let mut best = 0;
    let mut run = 0;
    let mut last: Option<NaiveDate> = None;
    for day in counts.iter().filter(|(_, n)| **n > 0).map(|(day, _)| *day) {
        run = if last.is_some_and(|last| day - last == Duration::days(1)) {
            run + 1
        } else {
            1
        };
        best = best.max(run);
        last = Some(day);
    }
    best
}

/// A solid standing on the plan at `(x, y)`, `height` tall: a flat outline per
/// face, in the order they are painted.
fn solid(x: f32, y: f32, height: f32, class: &str) -> String {
    let (wx, wy) = (WEEK.0 * FILL, WEEK.1 * FILL);
    let (dx, dy) = (DAY.0 * FILL, DAY.1 * FILL);
    let h = coord(height);
    let path = |m: String, rest: String, face: char| {
        format!("<path class=\"{class}{face}\" d=\"M{m}{rest}z\"/>")
    };
    let n = |v: f32| coord(v);
    let top = path(
        format!("{} {}", n(x), n(y - height)),
        format!(
            "l{} {} {} {} {} {}",
            n(dx),
            n(dy),
            n(wx),
            n(wy),
            n(-dx),
            n(-dy)
        ),
        't',
    );
    if height <= SLAB {
        return top;
    }
    let week_side = path(
        format!("{} {}", n(x), n(y - height)),
        format!("l{} {}v{h}l{} {}", n(dx), n(dy), n(-dx), n(-dy)),
        'w',
    );
    let day_side = path(
        format!("{} {}", n(x + dx), n(y + dy - height)),
        format!("l{} {}v{h}l{} {}", n(wx), n(wy), n(-wx), n(-wy)),
        'd',
    );
    format!("{top}{week_side}{day_side}")
}

pub fn render(input: &Skyline<'_>, theme: &Theme) -> String {
    let counts: BTreeMap<NaiveDate, i64> = input
        .days
        .iter()
        .map(|day| (day.day, day.commits))
        .collect();
    let in_window: BTreeMap<NaiveDate, i64> = counts
        .range(input.start..=input.end.max(input.start))
        .map(|(day, count)| (*day, *count))
        .collect();
    let total: i64 = in_window.values().sum();
    let steps = quartiles(in_window.values().copied());
    let peak = in_window
        .iter()
        .filter(|(_, count)| **count > 0)
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map(|(day, count)| (*day, *count));
    let max = peak.map_or(1, |(_, count)| count).max(1);

    let first = input.start - Duration::days(input.start.weekday().num_days_from_monday() as i64);
    let weeks = ((input.end - first).num_days().max(0) / 7 + 1) as usize;
    let run_w = weeks as f32 * WEEK.0 + 7.0 * DAY.0;
    let origin_x = (WIDTH - run_w) / 2.0;
    // The far end is the highest point of the plan. It clears the header by a
    // tower, and the near end sets the foot of the sheet.
    let far_y = 96.0 + TOWER;
    let origin_y = far_y - weeks as f32 * WEEK.1;
    let foot = origin_y + 7.0 * DAY.1;
    let height = foot + 40.0;
    let at = |week: usize, weekday: usize| {
        (
            origin_x + week as f32 * WEEK.0 + weekday as f32 * DAY.0,
            origin_y + week as f32 * WEEK.1 + weekday as f32 * DAY.1,
        )
    };

    // Painted from the far corner to the near one, so a near column covers a
    // far one and no depth test is needed.
    let mut model = String::with_capacity(weeks * 7 * 220);
    let mut callout = String::new();
    for week in (0..weeks).rev() {
        model.push_str(&format!("  <g class=\"wk\" style=\"--i:{week}\">\n",));
        for weekday in 0..7 {
            let day = first + Duration::days((week * 7 + weekday) as i64);
            if day < input.start || day > input.end {
                continue;
            }
            let count = counts.get(&day).copied().unwrap_or(0).max(0);
            let (x, y) = at(week, weekday);
            let is_peak = peak.is_some_and(|(peak_day, _)| peak_day == day);
            let height = if count == 0 {
                0.0
            } else {
                SLAB + (TOWER - SLAB) * (count as f32 / max as f32).powf(0.72)
            };
            let class = if is_peak {
                "p".to_string()
            } else {
                format!("s{}", level(count, steps))
            };
            let reading = if input.analyzed_from.is_some_and(|from| day < from) {
                format!("{day} · outside the analyzed window")
            } else {
                format!(
                    "{day} · {count} commit{}",
                    if count == 1 { "" } else { "s" }
                )
            };
            let shape = solid(x, y, height, &class);
            if input.subject.starts_with('@') || count == 0 {
                model.push_str(&format!(
                    "<g class=\"c\">{shape}<title>{reading}</title></g>\n"
                ));
            } else {
                model.push_str(&format!(
                    "<a class=\"c\" href=\"https://github.com/{repo}/commits?since={day}T00%3A00%3A00Z&amp;until={day}T23%3A59%3A59Z\" target=\"_blank\" rel=\"noopener\">{shape}<title>{reading}</title></a>\n",
                    repo = escape_xml(input.subject),
                ));
            }
            if is_peak {
                let (cx, cy) = (
                    x + (WEEK.0 + DAY.0) * FILL / 2.0,
                    y - height + (WEEK.1 + DAY.1) * FILL / 2.0,
                );
                let anchor = if cx > WIDTH - 190.0 { "end" } else { "start" };
                let side = if anchor == "end" { -8.0 } else { 8.0 };
                callout = format!(
                    "  <g class=\"note\"><path d=\"M{x} {y}V{top}\" stroke=\"{red}\" stroke-width=\"1\" fill=\"none\" /><text x=\"{tx}\" y=\"{ty}\" text-anchor=\"{anchor}\" fill=\"{red}\" font-family=\"{SANS}\" font-size=\"15\" font-weight=\"600\">{count} on {when}</text></g>\n",
                    x = coord(cx),
                    y = coord(cy),
                    top = coord(cy - 34.0),
                    red = theme.accent,
                    tx = coord(cx + side),
                    ty = coord(cy - 24.0),
                    when = day.format("%-d %b"),
                );
            }
        }
        model.push_str("  </g>\n");
    }

    // Months stand on the near edge, under the first week that opens them.
    let mut months = String::new();
    let mut last_label = f32::MIN;
    for week in 0..weeks {
        let monday = first + Duration::days(week as i64 * 7);
        let opens = (0..7)
            .map(|offset| monday + Duration::days(offset))
            .find(|day| day.day() == 1 && *day >= input.start && *day <= input.end);
        let Some(day) = opens else { continue };
        let (x, y) = at(week, 7);
        if x - last_label < 44.0 {
            continue;
        }
        last_label = x;
        let label = if day.month() == 1 {
            day.format("%Y").to_string()
        } else {
            day.format("%b").to_string()
        };
        months.push_str(&format!(
            "  <text class=\"q\" x=\"{}\" y=\"{}\">{label}</text>\n",
            coord(x + 6.0),
            coord(y + 16.0),
        ));
    }

    let mut inks = String::new();
    let ground = [theme.track.to_string(), String::new(), String::new()];
    let ladder = [theme.border, theme.ink_3, theme.muted, theme.fg];
    let mut paint = |class: &str, tones: &[String; 3]| {
        for (face, tone) in ['t', 'w', 'd'].iter().zip(tones) {
            if !tone.is_empty() {
                inks.push_str(&format!("    .{class}{face} {{ fill: {tone}; }}\n"));
            }
        }
    };
    paint("s0", &ground);
    for (index, ink) in ladder.iter().enumerate() {
        paint(&format!("s{}", index + 1), &faces(ink, theme));
    }
    paint("p", &faces(theme.accent, theme));

    let run = longest_run(&in_window);
    let measure = match input.analyzed_from {
        Some(from) if from > input.start => format!("{} since {from}", input.measure),
        _ => input.measure.to_string(),
    };
    let detail = if run > 1 {
        format!("Longest run: {run} days")
    } else {
        String::new()
    };
    let css = format!("    .c:hover path {{ fill: {}; }}\n{inks}", theme.accent);
    Sheet {
        width: WIDTH,
        height,
        aria: &format!("{}: {total} {measure}", input.subject),
        subject: input.subject,
        figure: &motion::grouped(total),
        measure: &measure,
        detail: &detail,
        css: &css,
        motion: &format!(
            "@keyframes rise {{ from {{ transform: scaleY(0); }} }}\n\
@keyframes swell {{ 0%, 9%, 100% {{ transform: scaleY(1); }} 4% {{ transform: scaleY(0.62); }} }}\n\
.c {{ transform-box: fill-box; transform-origin: 50% 100%; animation: rise 0.9s cubic-bezier(0.2, 0.9, 0.2, 1) calc(var(--i) * 22ms) backwards, swell {CYCLE_S}s ease-in-out calc(5s + var(--i) * 34ms) infinite; }}\n\
@keyframes land {{ from {{ opacity: 0; }} }}\n\
.note {{ animation: land 0.4s ease-out 1.9s backwards; }}\n",
        ),
    }
    .draw(&format!("{model}{callout}{months}"), theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).expect("date")
    }

    fn sample(days: &[DayCount], analyzed_from: Option<NaiveDate>, theme: &Theme) -> String {
        render(
            &Skyline {
                subject: "foo/bar",
                measure: "commits in 2026",
                start: day(1, 1),
                end: day(12, 31),
                days,
                analyzed_from,
            },
            theme,
        )
    }

    fn days() -> Vec<DayCount> {
        [(3, 3, 2), (3, 4, 40), (3, 5, 1), (9, 9, 5)]
            .into_iter()
            .map(|(m, d, commits)| DayCount {
                day: day(m, d),
                commits,
            })
            .collect()
    }

    #[test]
    fn every_day_stands_on_the_plan_once() {
        let svg = sample(&days(), None, &LIGHT);
        assert_eq!(svg.matches("class=\"c\"").count(), 365);
        assert!(svg.contains("2026-03-05 · 1 commit<"));
        assert!(svg.contains("2026-01-05 · 0 commits"));
        assert_eq!(svg, sample(&days(), None, &LIGHT));
        assert_ne!(svg, sample(&days(), None, &DARK));
    }

    #[test]
    fn the_busiest_day_is_the_only_red_column() {
        let svg = sample(&days(), None, &LIGHT);
        assert!(svg.contains(">40 on 4 Mar<"));
        assert_eq!(svg.matches("class=\"pt\"").count(), 1);
        assert!(svg.contains("Longest run: 3 days"));
        assert!(svg.contains("https://github.com/foo/bar/commits?since=2026-03-04T"));
    }

    /// A day the analysis never read must not be stated as a day with no work.
    #[test]
    fn an_unread_day_is_not_a_zero() {
        let svg = sample(&days(), Some(day(3, 1)), &LIGHT);
        assert!(svg.contains("2026-01-05 · outside the analyzed window"));
        assert!(!svg.contains("2026-01-05 · 0 commits"));
        assert!(svg.contains("commits in 2026 since 2026-03-01"));
    }

    #[test]
    fn a_year_without_commits_still_draws_its_plan() {
        let svg = sample(&[], None, &LIGHT);
        assert_eq!(svg.matches("class=\"c\"").count(), 365);
        assert!(!svg.contains("class=\"note\""));
        assert!(crate::raster::rasterize(&svg, crate::raster::RasterFormat::Png, 1.0).is_ok());
    }

    #[test]
    fn the_longest_run_counts_consecutive_days() {
        let counts = days().iter().map(|d| (d.day, d.commits)).collect();
        assert_eq!(longest_run(&counts), 3);
        assert_eq!(longest_run(&BTreeMap::new()), 0);
    }
}
