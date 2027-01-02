//! The star history of one repository, as one sheet.
//!
//! The curve stands on the baseline and every day's own stars hang below it,
//! so a jump in the curve and the days that made it are read together. The
//! figure is lettered first and the drawing explains it.
//!
//! Every fact on the sheet is neutral or favourable: the total, the stars of
//! the last 30 days when there are any, the best day, and the milestones the
//! curve has passed.

use chrono::{DateTime, Duration, NaiveDate, Utc};

use crate::brand;
use crate::chart::{ChartConfig, ChartOpts, Point, TimeAxis};
use crate::motion::{self, CYCLE_S};
use crate::robot::{self, Eyes, Look};
use crate::robot_film::{self, Film, Place};
use crate::sheet::{MARGIN, Sheet};
use crate::texture::{SANS, coord};
use crate::theme::Theme;

/// Share of the sheet's height at which the curve's plot opens and closes.
const PLOT_TOP: f32 = 0.36;
/// The same with a rider, which needs room over the end of the curve.
const RIDER_TOP: f32 = 0.47;
const BASELINE: f32 = 0.735;
/// Depth of the day columns under the baseline.
const DAYS_DEPTH: f32 = 0.115;
/// Share of a cycle the pen needs to cross the sheet.
const DRAW_SHARE: f32 = 0.2;
const MILESTONES: [u32; 11] = [
    100, 500, 1_000, 5_000, 10_000, 25_000, 50_000, 100_000, 200_000, 500_000, 1_000_000,
];
/// Clear width a milestone needs so that its lettering touches no other.
const MILESTONE_GAP: f32 = 92.0;

/// The day with the most stars, when the series holds single days.
fn best_day(series: &[Point]) -> Option<(NaiveDate, u32)> {
    series
        .windows(2)
        .filter(|pair| pair[1].at - pair[0].at <= Duration::hours(36))
        .map(|pair| {
            (
                pair[1].at.date_naive(),
                pair[1].stars.saturating_sub(pair[0].stars),
            )
        })
        .filter(|(_, gained)| *gained > 1)
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
}

fn stars_at(series: &[Point], at: DateTime<Utc>) -> u32 {
    let after = series.partition_point(|point| point.at <= at);
    after.checked_sub(1).map_or(0, |index| series[index].stars)
}

fn short(n: u32) -> String {
    match n {
        1_000_000.. => format!("{}M", n / 1_000_000),
        1_000.. => format!("{}K", n / 1_000),
        _ => n.to_string(),
    }
}

/// One full plot, mapped from time and stars to the sheet.
struct Plot {
    left: f32,
    right: f32,
    top: f32,
    base: f32,
    start: i64,
    span: f64,
    max: f32,
    log: bool,
}

impl Plot {
    fn x(&self, at: DateTime<Utc>) -> f32 {
        let share = (at.timestamp() - self.start) as f64 / self.span;
        self.left + share.clamp(0.0, 1.0) as f32 * (self.right - self.left)
    }

    fn y(&self, stars: u32) -> f32 {
        let share = if self.log {
            (stars as f32 + 1.0).ln() / (self.max + 1.0).ln()
        } else {
            stars as f32 / self.max
        };
        self.base - share * (self.base - self.top)
    }
}

/// The curve with at most one point for each half unit of width: the shape at
/// full precision, without a path command for each day of a long history.
fn outline(series: &[Point], plot: &Plot) -> Vec<(f32, f32)> {
    thin(
        series
            .iter()
            .map(|point| (plot.x(point.at), plot.y(point.stars))),
    )
}

/// Drop points that stand less than half a unit after the last kept one. The
/// newest point of each step is kept, so the ends stay exact.
pub(crate) fn thin(all: impl Iterator<Item = (f32, f32)>) -> Vec<(f32, f32)> {
    let mut points: Vec<(f32, f32)> = Vec::new();
    for next in all {
        let kept = points.len().checked_sub(2).map(|index| points[index].0);
        match points.last_mut() {
            Some(last) if kept.is_some_and(|kept| next.0 - kept < 0.5) => *last = next,
            _ => points.push(next),
        }
    }
    points
}

pub(crate) fn path(points: &[(f32, f32)]) -> String {
    let mut d = String::with_capacity(points.len() * 12);
    for (index, (x, y)) in points.iter().enumerate() {
        d.push_str(if index == 0 { "M" } else { "L" });
        d.push_str(&format!("{x:.1} {y:.1}"));
    }
    d
}

fn y_on(points: &[(f32, f32)], x: f32) -> f32 {
    let after = points.partition_point(|point| point.0 < x);
    match (after.checked_sub(1).map(|i| points[i]), points.get(after)) {
        (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0),
        (_, Some(b)) => b.1,
        (Some(a), None) => a.1,
        (None, None) => 0.0,
    }
}

/// Year, month or day marks, whichever gives three to eight of them. `sides`
/// are the plot's left and right edges.
pub(crate) fn time_marks(
    start: i64,
    seconds: f64,
    sides: (f32, f32),
    axis: TimeAxis,
) -> Vec<(f32, String)> {
    let days = seconds / 86_400.0;
    let (left, width) = (sides.0, sides.1 - sides.0);
    if axis == TimeAxis::Timeline {
        let step = [7.0, 30.0, 90.0, 180.0, 365.0, 730.0, 1_825.0]
            .into_iter()
            .find(|step| days / step <= 7.0)
            .unwrap_or(3_650.0);
        return (1..)
            .map(|index| index as f64 * step)
            .take_while(|day| *day < days)
            .map(|day| {
                let x = left + (day / days) as f32 * width;
                let label = if step >= 365.0 {
                    let years = (day / 365.0).round() as i64;
                    format!("{years} year{}", if years == 1 { "" } else { "s" })
                } else {
                    format!("day {day:.0}")
                };
                (x, label)
            })
            .collect();
    }
    let months = (days / 30.4).ceil() as i64;
    let step = [1, 2, 3, 6, 12, 24, 36, 60]
        .into_iter()
        .find(|step| months / step <= 7)
        .unwrap_or(120);
    let Some(first) = DateTime::<Utc>::from_timestamp(start, 0) else {
        return Vec::new();
    };
    use chrono::Datelike;
    let mut marks = Vec::new();
    let mut index = i64::from(first.year()) * 12 + i64::from(first.month0()) + 1;
    index += (step - index.rem_euclid(step)) % step;
    while marks.len() < 12 {
        let (year, month) = (index.div_euclid(12) as i32, index.rem_euclid(12) as u32 + 1);
        let Some(day) = NaiveDate::from_ymd_opt(year, month, 1) else {
            break;
        };
        let at = day.and_time(chrono::NaiveTime::MIN).and_utc();
        let passed = (at.timestamp() - start) as f64;
        if passed >= seconds {
            break;
        }
        let label = if month == 1 {
            year.to_string()
        } else {
            day.format("%b").to_string()
        };
        marks.push((left + (passed / seconds) as f32 * width, label));
        index += step;
    }
    marks
}

/// Uncover the traces inside `.plot` from left to right, at one pace through
/// calendar time, then hold them for the rest of the cycle.
pub(crate) fn reveal_css(left: f32) -> String {
    format!(
        "@keyframes plot {{ 0% {{ transform: scaleX(0); }} {draw}%, 100% {{ transform: scaleX(1); }} }}\n\
.plot {{ transform-origin: {left}px 0; animation: plot {CYCLE_S}s linear infinite; }}\n",
        draw = DRAW_SHARE * 100.0,
        left = coord(left),
    )
}

/// Carry `.name` along `points` at the edge of that reveal. It moves at one
/// pace in time, so its climb rate is the star rate. A trace that opens later
/// than the sheet holds its pen on its first star until the reveal arrives.
pub(crate) fn pen_css(name: &str, points: &[(f32, f32)], left: f32, right: f32) -> String {
    const STATIONS: usize = 60;
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return String::new();
    };
    let arrives = |x: f32| (x - left) / (right - left).max(1.0) * DRAW_SHARE * 100.0;
    let mut css = format!(
        "@keyframes {name} {{ 0% {{ transform: translate({:.1}px, {:.1}px); }} ",
        first.0, first.1
    );
    for station in 0..=STATIONS {
        let x = first.0 + (last.0 - first.0) * station as f32 / STATIONS as f32;
        css.push_str(&format!(
            "{:.2}% {{ transform: translate({x:.1}px, {:.1}px); }} ",
            arrives(x),
            y_on(points, x),
        ));
    }
    css.push_str(&format!(
        "100% {{ transform: translate({:.1}px, {:.1}px); }} }}\n.{name} {{ animation: {name} {CYCLE_S}s linear infinite; }}\n",
        last.0, last.1
    ));
    css
}

const RIDER_W: f32 = 64.0;

/// The robot on the pen: it leans with the climb, its eyes turn to stars at
/// each milestone, and it turns around once when the curve is drawn. `sides`
/// are the plot's edges, and `passed` holds the milestones as shares of it.
fn rider(
    points: &[(f32, f32)],
    sides: (f32, f32),
    passed: &[f32],
    progress: f32,
    theme: &Theme,
) -> (String, String) {
    const STATIONS: usize = 40;
    const CHEER_S: f32 = 0.45;
    let (left, width) = (sides.0, sides.1 - sides.0);
    let place = Place {
        x: -RIDER_W / 2.0,
        y: -10.0 - brand::mark_height(RIDER_W),
        width: RIDER_W,
        ink: theme.fg,
        ground: Some(theme.bg),
    };
    // Part of the climb's own angle, read over a stretch as wide as the robot.
    let lean = |share: f32| {
        let x = left + share * width;
        let reach = RIDER_W / 2.0;
        let rise = y_on(points, x - reach) - y_on(points, x + reach);
        (-0.6 * (rise / RIDER_W).atan().to_degrees()).clamp(-36.0, 0.0)
    };
    let rest = Look::at(robot::rest());
    let cheer = Look {
        eyes: Eyes::Star,
        ..rest.clone()
    };
    let crossing = DRAW_SHARE * CYCLE_S;
    let mut film = Film::new(18.0);
    let mut stops: Vec<f32> = passed.iter().map(|share| share * crossing).collect();
    stops.sort_by(f32::total_cmp);
    for stop in stops {
        film.hold_until(&rest, stop);
        film.hold_until(&cheer, (stop + CHEER_S).min(crossing));
    }
    film.hold_until(&rest, crossing);
    film.spin(1.0, rest.pose, Eyes::Star);
    for pause in [2.6, 3.4] {
        film.hold(&rest, pause);
        film.blink(&rest);
    }
    film.hold_until(&rest, CYCLE_S);
    let reel = film.reel("rider", "rider-still", &place);

    let cheers = progress < 1.0
        && passed
            .iter()
            .any(|share| (0.0..0.12).contains(&(progress - share)));
    let still = robot_film::still(if cheers { &cheer } else { &rest }, &place);
    let tilt = if progress < 1.0 { lean(progress) } else { 0.0 };
    let mut css = reel.css;
    css.push_str("@keyframes lean { ");
    for station in 0..=STATIONS {
        let share = station as f32 / STATIONS as f32;
        css.push_str(&format!(
            "{:.1}% {{ transform: rotate({:.1}deg); }} ",
            share * DRAW_SHARE * 100.0,
            lean(share),
        ));
    }
    css.push_str(&format!(
        "{:.1}%, 100% {{ transform: rotate(0deg); }} }}\n.lean {{ animation: lean {CYCLE_S}s linear infinite; }}\n",
        DRAW_SHARE * 100.0 + 2.0,
    ));
    (
        format!(
            "<g class=\"lean\" transform=\"rotate({})\">\n{}<g class=\"rider-still\">{still}</g></g>",
            coord(tilt),
            reel.svg,
        ),
        css,
    )
}

/// The day a person made their first commit, on the curve of the repository.
pub struct Moment<'a> {
    /// `@login`.
    pub who: &'a str,
    pub at: DateTime<Utc>,
    pub stars: u32,
}

/// Width kept clear for the lettering at the top of a moment's flag.
const FLAG_W: f32 = 250.0;

/// Draw the sheet. `progress` cuts the trace for one frame of a GIF: 1 is the
/// finished drawing, and only the trace and its pen depend on it.
pub fn render(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: f32,
) -> String {
    draw(series, cfg, theme, opts, progress, None)
}

/// The same curve with one person's first commit flagged on it: what the
/// repository was when they arrived, and what it is now.
pub fn render_early(series: &[Point], repo: &str, moment: &Moment<'_>, theme: &Theme) -> String {
    let cfg = ChartConfig {
        repo: repo.to_string(),
        ..ChartConfig::default()
    };
    let opts = ChartOpts {
        animate: true,
        ..ChartOpts::default()
    };
    if series.is_empty() {
        return crate::sheet::empty(moment.who, crate::chart::NO_STARS, theme);
    }
    draw(series, &cfg, theme, &opts, 1.0, Some(moment))
}

fn draw(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: f32,
    moment: Option<&Moment<'_>>,
) -> String {
    let (w, h) = (cfg.width as f32, cfg.height as f32);
    let (first, last) = (&series[0], &series[series.len() - 1]);
    let span = (last.at - first.at).num_seconds().max(1) as f64;
    let plot = Plot {
        left: MARGIN,
        right: w - MARGIN,
        top: h * if opts.rider { RIDER_TOP } else { PLOT_TOP },
        base: h * BASELINE,
        start: first.at.timestamp(),
        span,
        max: last.stars.max(1) as f32,
        log: opts.log_y,
    };
    let points = outline(series, &plot);
    let line = path(&points);
    let end = points[points.len() - 1];
    let head_x = plot.left + (plot.right - plot.left) * progress;
    let head = (head_x.min(end.0), y_on(&points, head_x.min(end.0)));

    // The day columns: stars gained per slot of the sheet, hung from the
    // baseline. A slot is one day where the sheet has the width for it.
    let days = (span / 86_400.0).ceil().max(1.0);
    let width = plot.right - plot.left;
    let slots = (days as usize).clamp(1, (width / 3.4) as usize);
    let pitch = width / slots as f32;
    let mut gained = vec![0u32; slots];
    for pair in series.windows(2) {
        let share = (plot.x(pair[1].at) - plot.left) / width;
        let slot = ((share * slots as f32) as usize).min(slots - 1);
        gained[slot] += pair[1].stars.saturating_sub(pair[0].stars);
    }
    let most = gained.iter().copied().max().unwrap_or(0).max(1) as f32;
    let depth = h * DAYS_DEPTH;
    let mut columns = String::new();
    for (slot, count) in gained.iter().enumerate().filter(|(_, count)| **count > 0) {
        columns.push_str(&format!(
            "M{:.1} {:.1}v{:.1}",
            plot.left + (slot as f32 + 0.5) * pitch,
            plot.base + 5.0,
            (*count as f32 / most).sqrt() * depth + 1.0,
        ));
    }

    let flag = moment.map(|moment| {
        let x = plot.x(moment.at);
        // The lettering stands on the side that has the room.
        let ahead = x + FLAG_W < plot.right;
        (moment, x, ahead)
    });

    // Milestones, highest first: the newest is the one a reader came for.
    let mut marks = String::new();
    let mut taken: Vec<f32> = vec![end.0];
    let mut mark_css = String::new();
    let mut passed: Vec<f32> = Vec::new();
    for milestone in MILESTONES.iter().rev().filter(|m| **m <= last.stars) {
        let index = series.partition_point(|point| point.stars < *milestone);
        let Some(point) = series.get(index) else {
            continue;
        };
        let (x, y) = (plot.x(point.at), plot.y(*milestone));
        let under_flag = flag.as_ref().is_some_and(|(_, at, ahead)| {
            let (from, to) = if *ahead {
                (*at, at + FLAG_W)
            } else {
                (at - FLAG_W, *at)
            };
            (x > from - 8.0 && x - MILESTONE_GAP < to && y < plot.top + 76.0)
                || (x - at).abs() < 14.0
                || (*at < x && x - at < MILESTONE_GAP)
        });
        if under_flag
            || x < plot.left + MILESTONE_GAP
            || taken.iter().any(|other| (other - x).abs() < MILESTONE_GAP)
        {
            continue;
        }
        let id = taken.len();
        taken.push(x);
        let when = match opts.axis {
            TimeAxis::Date => point.at.format("%b %Y").to_string(),
            TimeAxis::Timeline => format!("day {}", (point.at - first.at).num_days()),
        };
        marks.push_str(&format!(
            "  <g class=\"m{id}\"><path d=\"M{x} {base}V{y}\" stroke=\"{rule}\" /><circle cx=\"{x}\" cy=\"{y}\" r=\"4.5\" fill=\"{bg}\" stroke=\"{red}\" stroke-width=\"2\" /><text class=\"v\" x=\"{tx}\" y=\"{ty}\" text-anchor=\"end\">{label}</text><text class=\"q\" x=\"{tx}\" y=\"{wy}\" text-anchor=\"end\">{when}</text></g>\n",
            x = coord(x),
            y = coord(y),
            base = coord(plot.base),
            rule = theme.border,
            bg = theme.bg,
            red = theme.accent,
            tx = coord(x - 11.0),
            // Clear of a flat curve, which runs right under the date.
            ty = coord(y - 21.0),
            wy = coord(y - 6.0),
            label = short(*milestone),
        ));
        passed.push((x - plot.left) / width);
        let arrives = (x - plot.left) / width * DRAW_SHARE * 100.0;
        mark_css.push_str(&format!(
            "@keyframes m{id} {{ 0%, {a:.1}% {{ transform: scale(0); }} {b:.1}%, 100% {{ transform: scale(1); }} }}\n\
.m{id} circle {{ transform-box: fill-box; transform-origin: center; animation: m{id} {CYCLE_S}s cubic-bezier(0.3, 1.6, 0.5, 1) infinite; }}\n",
            a = arrives,
            b = arrives + 2.4,
        ));
    }

    if let Some((moment, x, ahead)) = &flag {
        let top = plot.top + 6.0;
        let (text, anchor) = if *ahead {
            (x + 12.0, "start")
        } else {
            (x - 12.0, "end")
        };
        marks.push_str(&format!(
            "  <g class=\"flag\"><path d=\"M{x} {base}V{top}\" stroke=\"{ink}\" stroke-width=\"1.5\" /><circle cx=\"{x}\" cy=\"{y}\" r=\"6\" fill=\"{bg}\" stroke=\"{ink}\" stroke-width=\"2.5\" /><text x=\"{text}\" y=\"{name_y}\" text-anchor=\"{anchor}\" fill=\"{ink}\" font-family=\"{SANS}\" font-size=\"17\" font-weight=\"700\">{who}</text><text class=\"m\" x=\"{text}\" y=\"{note_y}\" text-anchor=\"{anchor}\">first commit at {stars}</text><text class=\"q\" x=\"{text}\" y=\"{when_y}\" text-anchor=\"{anchor}\">{when}</text></g>\n",
            x = coord(*x),
            y = coord(plot.y(moment.stars)),
            base = coord(plot.base),
            top = coord(top),
            ink = theme.fg,
            bg = theme.bg,
            text = coord(text),
            name_y = coord(top + 13.0),
            note_y = coord(top + 34.0),
            when_y = coord(top + 53.0),
            who = crate::texture::escape_xml(&crate::texture::fit(moment.who, 17.0, FLAG_W - 20.0)),
            stars = crate::sheet::count_of(i64::from(moment.stars), "star"),
            when = moment.at.format("%-d %b %Y"),
        ));
        mark_css.push_str(&format!(
            "@keyframes flag {{ 0%, {a:.1}% {{ transform: scaleY(0); }} {b:.1}%, 100% {{ transform: scaleY(1); }} }}\n\
.flag {{ transform-origin: 0 {base}px; animation: flag {CYCLE_S}s cubic-bezier(0.3, 1.3, 0.5, 1) infinite; }}\n",
            a = (x - plot.left) / width * DRAW_SHARE * 100.0,
            b = (x - plot.left) / width * DRAW_SHARE * 100.0 + 3.0,
            base = coord(plot.base),
        ));
    }

    let mut axis = String::new();
    for (x, label) in time_marks(plot.start, span, (plot.left, plot.right), opts.axis) {
        if x > plot.right - 24.0 || x < plot.left + 12.0 {
            continue;
        }
        axis.push_str(&format!(
            "  <text class=\"q\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{label}</text>\n",
            coord(x),
            coord(plot.base + depth + 23.0),
        ));
    }

    let gained_30 = last
        .stars
        .saturating_sub(stars_at(series, last.at - Duration::days(30)));
    let recent = if gained_30 > 0 && last.at - first.at > Duration::days(30) {
        format!(
            "  <text x=\"{x}\" y=\"104\" text-anchor=\"end\" fill=\"{red}\" font-family=\"{SANS}\" font-size=\"26\" font-weight=\"700\">+{gained}</text>\n  <text class=\"q\" x=\"{x}\" y=\"128\" text-anchor=\"end\">last 30 days</text>\n",
            x = coord(plot.right),
            red = theme.accent,
            gained = motion::grouped(i64::from(gained_30)),
        )
    } else {
        String::new()
    };
    let best = best_day(series).map_or_else(String::new, |(day, stars)| {
        format!(
            "Best day +{} on {}",
            motion::grouped(i64::from(stars)),
            day.format("%-d %b %Y"),
        )
    });

    let animate = opts.animate;
    let (rider, rider_css) = if opts.rider {
        rider(&points, (plot.left, plot.right), &passed, progress, theme)
    } else {
        (String::new(), String::new())
    };
    let motion_css = if animate {
        let pen = pen_css("pen", &points, plot.left, plot.right) + &rider_css;
        let reveal = reveal_css(plot.left);
        format!(
            "{pen}{reveal}{mark_css}\
@keyframes ping {{ 0% {{ r: 6px; stroke-width: 2px; }} 70%, 100% {{ r: 20px; stroke-width: 0px; }} }}\n\
.ping {{ animation: ping 2.4s ease-out infinite; }}\n",
        )
    } else {
        String::new()
    };
    // While the pen redraws the trace, the finished one stays in place behind
    // it in the frame ink. The data never leaves the sheet.
    let ghost = if animate || progress < 1.0 {
        format!(
            "  <path d=\"{line}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\" stroke-linejoin=\"round\" />\n",
            theme.border
        )
    } else {
        String::new()
    };
    let drawing = format!(
        r##"{recent}  <clipPath id="plotted"><rect class="plot" x="{left}" y="0" width="{plotted}" height="{h}" /></clipPath>
  <path d="{line}L{end_x} {base}L{left} {base}z" fill="{track}" />
{ghost}  <path d="{columns}" stroke="{bars}" stroke-width="{bar}" fill="none" />
  <path d="M{left} {base}H{right}" stroke="{rule}" stroke-width="1" />
  <g clip-path="url(#plotted)"><path class="trace" d="{line}" fill="none" stroke="{red}" stroke-width="3.5" stroke-linejoin="round" stroke-linecap="round" /></g>
{marks}{axis}  <g class="pen" transform="translate({head_x} {head_y})"><circle class="ping" r="6" fill="none" stroke="{red}" stroke-width="0" /><circle r="6" fill="{red}" stroke="{bg}" stroke-width="2" />{rider}</g>
"##,
        left = coord(plot.left),
        right = coord(plot.right),
        plotted = coord((plot.right + 6.0 - plot.left) * progress),
        base = coord(plot.base),
        end_x = coord(end.0),
        track = theme.track,
        bars = theme.ink_3,
        bar = coord((pitch * 0.72).clamp(0.8, 9.0)),
        rule = theme.border,
        red = theme.accent,
        bg = theme.bg,
        head_x = coord(head.0),
        head_y = coord(head.1),
    );
    let svg = Sheet {
        width: w,
        height: h,
        aria: &format!("{}: {} {}", cfg.repo, last.stars, cfg.metric_label),
        subject: &cfg.repo,
        figure: &motion::grouped(i64::from(last.stars)),
        measure: &cfg.metric_label,
        detail: &best,
        css: "",
        motion: &motion_css,
    }
    .draw(&drawing, theme);
    if animate { svg } else { motion::strip(&svg) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};

    fn series(gains: &[u32]) -> Vec<Point> {
        let start = NaiveDate::from_ymd_opt(2026, 1, 5)
            .expect("date")
            .and_time(chrono::NaiveTime::MIN)
            .and_utc();
        let mut stars = 0;
        gains
            .iter()
            .enumerate()
            .map(|(index, gain)| {
                stars += gain;
                Point {
                    at: start + Duration::days(index as i64),
                    stars,
                }
            })
            .collect()
    }

    fn draw(gains: &[u32], opts: &ChartOpts, theme: &Theme) -> String {
        let cfg = ChartConfig {
            repo: "foo/bar".into(),
            ..ChartConfig::default()
        };
        render(&series(gains), &cfg, theme, opts, 1.0)
    }

    fn moving() -> ChartOpts {
        ChartOpts {
            animate: true,
            ..ChartOpts::default()
        }
    }

    #[test]
    fn a_first_commit_is_flagged_on_the_curve_with_its_star_count() {
        let points = series(&launch());
        for (day, anchor) in [(10, "start"), (115, "end")] {
            let svg = render_early(
                &points,
                "foo/bar",
                &Moment {
                    who: "@ada",
                    at: points[day].at,
                    stars: points[day].stars,
                },
                &LIGHT,
            );
            assert!(svg.contains(&format!("text-anchor=\"{anchor}\" fill=\"{}\"", LIGHT.fg)));
            assert!(svg.contains(&format!(
                "first commit at {}",
                crate::sheet::count_of(i64::from(points[day].stars), "star")
            )));
            assert!(svg.contains("@keyframes flag"));
            assert!(!motion::strip(&svg).contains("@keyframes"));
        }
        assert!(
            render_early(
                &[],
                "foo/bar",
                &Moment {
                    who: "@ada",
                    at: points[0].at,
                    stars: 0
                },
                &DARK
            )
            .contains("@ada")
        );
    }

    fn launch() -> Vec<u32> {
        (0..120)
            .map(|day| if day == 80 { 900 } else { 3 })
            .collect()
    }

    #[test]
    fn the_sheet_states_the_total_the_best_day_and_the_milestones() {
        let svg = draw(&launch(), &ChartOpts::default(), &LIGHT);
        assert!(svg.contains("foo/bar: 1257 stars"));
        assert!(svg.contains("Best day +900 on 26 Mar 2026"));
        assert!(svg.contains(">1K</text>"));
        assert!(svg.contains(">last 30 days</text>"));
        assert!(!svg.contains("@keyframes"));
    }

    #[test]
    fn a_long_dense_history_keeps_its_shape() {
        // Fifteen years of days, all of the growth in the last one.
        let mut gains = vec![1; 5_000];
        gains.extend([40; 365]);
        let points = series(&gains);
        let svg = draw(&gains, &ChartOpts::default(), &LIGHT);
        let trace = svg
            .split("class=\"trace\" d=\"")
            .nth(1)
            .and_then(|d| d.split('"').next())
            .expect("trace");
        let ys: Vec<f32> = trace[1..]
            .split('L')
            .map(|at| {
                at.split(' ')
                    .nth(1)
                    .and_then(|y| y.parse().ok())
                    .expect("y")
            })
            .collect();
        assert!((800..2_000).contains(&ys.len()), "{} points", ys.len());
        // Half way through time the curve is still near the baseline.
        let (base, top) = (ys[0], ys[ys.len() - 1]);
        assert!(base - ys[ys.len() / 2] < (base - top) * 0.2);
        assert!(svg.contains("Best day +40"));
        assert_eq!(points.len(), 5_365);
    }

    #[test]
    fn a_quiet_month_is_left_out_and_never_stated_as_a_loss() {
        let mut gains = vec![5; 60];
        gains.extend([0; 60]);
        let svg = draw(&gains, &ChartOpts::default(), &LIGHT);
        assert!(!svg.contains("last 30 days"));
        assert!(!svg.contains(">+0<") && !svg.contains(">-"));
    }

    /// While the pen redraws the trace, the finished one is on the sheet.
    #[test]
    fn motion_never_takes_the_data_off_the_sheet() {
        let svg = draw(&launch(), &moving(), &DARK);
        assert!(svg.contains("prefers-reduced-motion: no-preference"));
        assert!(svg.contains("@keyframes pen") && svg.contains("@keyframes plot"));
        let ghost = format!(
            "fill=\"none\" stroke=\"{}\" stroke-width=\"2\"",
            DARK.border
        );
        assert!(svg.contains(&ghost));
        assert!(!draw(&launch(), &ChartOpts::default(), &DARK).contains(&ghost));
    }

    #[test]
    fn the_pen_moves_at_one_pace_through_time() {
        let points = [(0.0, 100.0), (50.0, 100.0), (60.0, 10.0), (100.0, 0.0)];
        let css = pen_css("pen", &points, 0.0, 100.0);
        // Half of the sheet is half of the draw, whatever the climb.
        assert!(css.contains("10.00% { transform: translate(50.0px, 100.0px); }"));
        assert!(css.contains("20.00% { transform: translate(100.0px, 0.0px); }"));
    }

    #[test]
    fn short_and_flat_histories_still_draw() {
        for gains in [&[1][..], &[1, 0][..], &[0, 0, 0][..]] {
            for axis in [TimeAxis::Date, TimeAxis::Timeline] {
                let svg = draw(
                    gains,
                    &ChartOpts {
                        axis,
                        log_y: true,
                        animate: true,
                        ..ChartOpts::default()
                    },
                    &LIGHT,
                );
                let still = motion::strip(&svg);
                assert!(
                    !still.contains("NaN") && !still.contains("inf"),
                    "{gains:?}"
                );
                assert!(
                    crate::raster::rasterize(&svg, crate::raster::RasterFormat::Png, 1.0).is_ok()
                );
            }
        }
    }
}
