//! Star history charts: the series they are drawn from, their options, and
//! the entry points of the renderers.
//!
//! [`render_svg`] draws one repository ([`crate::star_sheet`]).
//! [`render_multi_svg`] and [`render_multi_race`] draw several, and
//! [`render_overlay_svg`] draws stars beside package downloads
//! ([`crate::overlay_sheet`]). Each one is a pure function: the same input
//! gives the same bytes, with concrete theme colors in the markup.

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::overlay_sheet::{Overlay, Series, Setting};
use crate::sheet;
use crate::theme::Theme;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Point {
    /// Serialized as `date` to match the `/analyze` JSON contract.
    #[serde(rename = "date")]
    pub at: DateTime<Utc>,
    /// Cumulative total stars up to (and including) this timestamp.
    pub stars: u32,
}

/// X-axis alignment for the chart.
///   * `Date` — absolute x-axis by timestamp (default). Repos appear at
///     their real calendar positions.
///   * `Timeline` — x-axis is days-since-each-repo's-first-star, so repos
///     of different ages line up at day 0 and growth shapes can be
///     compared directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeAxis {
    Date,
    Timeline,
}

impl TimeAxis {
    /// Parse the `?type=` query value. Anything but `timeline` (incl.
    /// unset / "date" / garbage) → `Date`, matching the public default.
    pub fn parse(s: Option<&str>) -> Self {
        match s {
            Some(v) if v.eq_ignore_ascii_case("timeline") => TimeAxis::Timeline,
            _ => TimeAxis::Date,
        }
    }
}

/// Rendering knobs shared by every renderer.
#[derive(Debug, Clone)]
pub struct ChartOpts {
    /// X-axis alignment (absolute date vs. days-since-first-star).
    pub axis: TimeAxis,
    /// True → log-scaled y-axis. Useful when overlaying repos that span
    /// several orders of magnitude in star count.
    pub log_y: bool,
    /// Emit the motion layer. The bare URL is static because
    /// motion in someone else's README is their call, not ours.
    pub animate: bool,
    /// The gitdebt robot rides the pen of a single star history.
    pub rider: bool,
}

impl Default for ChartOpts {
    fn default() -> Self {
        Self {
            axis: TimeAxis::Date,
            log_y: false,
            animate: false,
            rider: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChartConfig {
    pub width: u32,
    pub height: u32,
    pub repo: String,
    /// Human-readable cumulative metric. Exact GitHub snapshots use
    /// "stars"; archived watch events use "public star actions".
    pub metric_label: String,
    /// What the sheet says when there is nothing to draw.
    pub nothing: &'static str,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            width: 880,
            height: 440,
            repo: String::new(),
            metric_label: "stars".to_string(),
            nothing: NO_STARS,
        }
    }
}

/// The notices of a sheet without a curve: why there is none.
pub const NO_STARS: &str = "No star history yet";
pub const READING: &str = "Reading the star history from GitHub. Reload in a moment.";
pub const NOT_PUBLIC: &str = "GitHub has no public repository at this name";

/// Build a cumulative total-stars series from per-stargazer arrival
/// timestamps. `arrivals` must be ordered oldest-to-newest. One point per
/// arrival, with `stars` = running count.
pub fn cumulative_series(arrivals: &[DateTime<Utc>]) -> Vec<Point> {
    let mut out = Vec::with_capacity(arrivals.len());
    for (index, t) in arrivals.iter().enumerate() {
        out.push(Point {
            at: *t,
            stars: (index + 1) as u32,
        });
    }
    out
}

/// Downsample a series to at most `max_points` points by even index
/// sampling, always keeping the first and last point. Returns the input
/// unchanged when it already fits. Used so the API's `history` array and
/// the rendered paths stay bounded for huge repos.
pub fn downsample(series: &[Point], max_points: usize) -> Vec<Point> {
    downsample_by_index(series, max_points)
}

/// [`downsample`] for a series that is also read for its trailing windows.
/// Every point of the last `exact_days` days stays, and the one before them,
/// so stars gained in such a window are counted and not estimated.
pub fn downsample_history(series: &[Point], max_points: usize, exact_days: i64) -> Vec<Point> {
    let Some(last) = series.last() else {
        return Vec::new();
    };
    let since = last.at - chrono::Duration::days(exact_days);
    let tail = series
        .partition_point(|point| point.at <= since)
        .saturating_sub(1);
    let (head, tail) = series.split_at(tail);
    if series.len() <= max_points || tail.len() + 2 > max_points {
        return downsample(series, max_points);
    }
    let mut out = downsample(head, max_points - tail.len());
    out.extend_from_slice(tail);
    out
}

fn downsample_by_index<T: Clone>(series: &[T], max_points: usize) -> Vec<T> {
    if series.len() <= max_points || max_points < 2 {
        return series.to_vec();
    }
    let n = series.len();
    let mut out = Vec::with_capacity(max_points);
    // Sample `max_points - 1` evenly-spaced indices across [0, n-1), then
    // always append the true last point so the head and tail are exact.
    for i in 0..(max_points - 1) {
        let idx = i * (n - 1) / (max_points - 1);
        out.push(series[idx].clone());
    }
    out.push(series[n - 1].clone());
    out
}

// Single-repo renderer (may animate)

pub fn render_svg(series: &[Point], cfg: &ChartConfig, theme: &Theme, opts: &ChartOpts) -> String {
    render_single_svg(series, cfg, theme, opts, 1.0, opts.animate)
}

/// Render one static frame of the single-repo sheet. Used by the GIF
/// encoder so every frame comes from the exact same geometry as the SVG
/// endpoint, and so a looping GIF is the sheet re-plotting itself rather
/// than a texture crawling under it. `progress=0` hides the trace, `1` is
/// the completed drawing.
pub(crate) fn render_svg_frame(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: f32,
) -> String {
    render_single_svg(series, cfg, theme, opts, progress.clamp(0.0, 1.0), false)
}

fn render_single_svg(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: f32,
    animate: bool,
) -> String {
    if series.is_empty() {
        return empty_svg(cfg, theme);
    }
    let opts = ChartOpts {
        animate,
        ..opts.clone()
    };
    crate::star_sheet::render(series, cfg, theme, &opts, progress)
}

/// One repository's x-values: calendar time, or its age since its first star.
fn seconds(moments: impl Iterator<Item = DateTime<Utc>>, axis: TimeAxis) -> Vec<f64> {
    let all: Vec<f64> = moments.map(|at| at.timestamp() as f64).collect();
    match (axis, all.first().copied()) {
        (TimeAxis::Timeline, Some(first)) => all.iter().map(|at| at - first).collect(),
        _ => all,
    }
}

fn star_series<'a>(name: &'a str, points: &[Point], axis: TimeAxis) -> Series<'a> {
    Series {
        name,
        xs: seconds(points.iter().map(|point| point.at), axis),
        values: points.iter().map(|point| f64::from(point.stars)).collect(),
    }
}

/// Several repositories on shared axes. One repository gets its own sheet.
pub fn render_multi_svg(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> String {
    let mut drawn = series_per_repo
        .iter()
        .filter(|(_, points)| !points.is_empty());
    if let (Some((repo, points)), None) = (drawn.next(), drawn.next()) {
        let cfg = ChartConfig {
            repo: repo.clone(),
            ..cfg.clone()
        };
        return render_svg(points, &cfg, theme, opts);
    }
    race(series_per_repo, cfg, theme, opts, &[1.0], opts.animate)
        .and_then(|mut frames| frames.pop())
        .unwrap_or_else(|| empty_svg(cfg, theme))
}

/// The same sheet as a race: one frame for each `progress`, from 0 (the first
/// star on the sheet) to 1, which is exactly the still [`render_multi_svg`].
///
/// `None` when no series has a point, because there is nothing to race.
pub(crate) fn render_multi_race(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: &[f32],
) -> Option<Vec<String>> {
    race(series_per_repo, cfg, theme, opts, progress, false)
}

fn race(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: &[f32],
    animate: bool,
) -> Option<Vec<String>> {
    let series: Vec<Series<'_>> = series_per_repo
        .iter()
        .map(|(repo, points)| star_series(repo, points, opts.axis))
        .collect();
    let names: Vec<&str> = series.iter().map(|one| one.name).collect();
    let aria = format!("Star history of {}", names.join(", "));
    let sheet = Overlay::new(
        &series,
        cfg,
        theme,
        Setting {
            subject: None,
            aria: &aria,
            axis: opts.axis,
            log: opts.log_y,
            own_scales: false,
        },
    )?;
    Some(
        progress
            .iter()
            .map(|at| sheet.render(*at, animate))
            .collect(),
    )
}

/// A cumulative download series for the overlay's right-hand ordinate. `at`
/// is the timestamp, `total` is the running cumulative download count up to
/// that point. Kept `u64` because lifetime downloads run into the billions
/// (well past `u32`).
#[derive(Debug, Clone)]
pub struct DownloadCumPoint {
    pub at: DateTime<Utc>,
    pub total: u64,
}

/// Label for the downloads line's end label and right-ordinate values (e.g.
/// "npm downloads", "crates downloads").
#[derive(Debug, Clone)]
pub struct OverlayConfig {
    /// Left-ordinate series label (always "stars").
    pub repo: String,
    /// Right-ordinate series label, e.g. "npm downloads". `None` →
    /// stars-only.
    pub downloads_label: Option<String>,
}

/// Stars beside package downloads, each line on its own scale: the two units
/// share a time axis and nothing else. Without downloads this is the star
/// sheet of the repository.
pub fn render_overlay_svg(
    stars: &[Point],
    downloads: &[DownloadCumPoint],
    cfg: &ChartConfig,
    overlay: &OverlayConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> String {
    let label = match &overlay.downloads_label {
        Some(label) if !downloads.is_empty() && !stars.is_empty() => label,
        _ => {
            let cfg = ChartConfig {
                repo: overlay.repo.clone(),
                ..cfg.clone()
            };
            return render_svg(stars, &cfg, theme, opts);
        }
    };
    let series = [
        star_series(&cfg.metric_label, stars, opts.axis),
        Series {
            name: label,
            xs: seconds(downloads.iter().map(|point| point.at), opts.axis),
            values: downloads.iter().map(|point| point.total as f64).collect(),
        },
    ];
    Overlay::new(
        &series,
        cfg,
        theme,
        Setting {
            subject: Some(&overlay.repo),
            aria: &format!("Stars and {label} of {}", overlay.repo),
            axis: opts.axis,
            log: opts.log_y,
            own_scales: true,
        },
    )
    .map_or_else(
        || empty_svg(cfg, theme),
        |sheet| sheet.render(1.0, opts.animate),
    )
}

fn empty_svg(cfg: &ChartConfig, theme: &Theme) -> String {
    let subject = if cfg.repo.is_empty() {
        "Star history"
    } else {
        &cfg.repo
    };
    sheet::empty(subject, cfg.nothing, theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};
    use chrono::TimeZone;

    fn at(secs: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(secs, 0).unwrap()
    }

    fn repos(names: &[&str], days: i64) -> Vec<(String, Vec<Point>)> {
        names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let first = 1_700_000_000 + index as i64 * 40 * 86_400;
                let arrivals: Vec<_> = (0..days).map(|day| at(first + day * 86_400)).collect();
                (name.to_string(), cumulative_series(&arrivals))
            })
            .collect()
    }

    fn downloads(totals: &[u64]) -> Vec<DownloadCumPoint> {
        totals
            .iter()
            .enumerate()
            .map(|(day, total)| DownloadCumPoint {
                at: at(1_700_000_000 + day as i64 * 86_400),
                total: *total,
            })
            .collect()
    }

    fn usage(totals: &[u64]) -> String {
        render_overlay_svg(
            &repos(&["a/b"], 5)[0].1,
            &downloads(totals),
            &ChartConfig::default(),
            &OverlayConfig {
                repo: "a/b".into(),
                downloads_label: Some("npm downloads".into()),
            },
            &LIGHT,
            &ChartOpts::default(),
        )
    }

    #[test]
    fn one_repository_in_a_comparison_gets_its_own_sheet() {
        let opts = ChartOpts::default();
        let one = repos(&["a/b"], 90);
        let cfg = ChartConfig {
            repo: "a/b".into(),
            ..ChartConfig::default()
        };
        assert_eq!(
            render_multi_svg(&one, &ChartConfig::default(), &LIGHT, &opts),
            render_svg(&one[0].1, &cfg, &LIGHT, &opts)
        );
    }

    #[test]
    fn the_finished_race_frame_is_the_still_comparison() {
        let pair = repos(&["a/b", "c/d"], 90);
        for axis in [TimeAxis::Date, TimeAxis::Timeline] {
            let opts = ChartOpts {
                axis,
                ..ChartOpts::default()
            };
            let cfg = ChartConfig::default();
            let frames =
                render_multi_race(&pair, &cfg, &DARK, &opts, &[0.0, 0.5, 1.0]).expect("frames");
            assert_eq!(frames[2], render_multi_svg(&pair, &cfg, &DARK, &opts));
            assert_ne!(frames[0], frames[1]);
        }
        let none = [("a/b".to_string(), Vec::new())];
        assert!(
            render_multi_race(
                &none,
                &ChartConfig::default(),
                &DARK,
                &ChartOpts::default(),
                &[1.0]
            )
            .is_none()
        );
    }

    #[test]
    fn age_puts_every_first_star_at_the_same_place() {
        let pair = repos(&["a/b", "c/d"], 90);
        let xs = |axis| -> Vec<f64> {
            pair.iter()
                .map(|(name, points)| star_series(name, points, axis).xs[0])
                .collect()
        };
        assert_eq!(xs(TimeAxis::Timeline), [0.0, 0.0]);
        assert_ne!(xs(TimeAxis::Date)[0], xs(TimeAxis::Date)[1]);
    }

    #[test]
    fn stars_and_downloads_stand_on_their_own_scales() {
        let svg = usage(&[1_000_000_000, 6_000_000_000, 13_042_883_291]);
        assert!(svg.contains("a/b") && svg.contains("npm downloads"));
        // The reading is lettered in full, past what a u32 holds.
        assert_eq!(svg.matches("class=\"w3\"").count(), 2);
        assert!(!svg.contains("NaN"));
    }

    #[test]
    fn without_downloads_the_sheet_is_the_star_sheet() {
        let svg = usage(&[]);
        assert!(svg.contains("a/b: 5 stars"));
        assert!(!svg.contains("npm downloads"));
    }

    #[test]
    fn cumulative_series_counts_monotonically() {
        let arrivals = vec![at(1), at(2), at(3), at(4)];
        let s = cumulative_series(&arrivals);
        assert_eq!(s.len(), 4);
        for (i, p) in s.iter().enumerate() {
            assert_eq!(p.stars, (i + 1) as u32);
        }
        assert_eq!(s.last().unwrap().stars, 4);
    }

    #[test]
    fn cumulative_series_empty_is_empty() {
        assert!(cumulative_series(&[]).is_empty());
    }

    #[test]
    fn downsample_keeps_first_and_last() {
        let arrivals: Vec<_> = (0..1000).map(at).collect();
        let s = cumulative_series(&arrivals);
        let ds = downsample(&s, 400);
        assert!(ds.len() <= 400);
        assert_eq!(ds.first().unwrap().stars, s.first().unwrap().stars);
        assert_eq!(ds.last().unwrap().stars, s.last().unwrap().stars);
    }

    #[test]
    fn downsample_history_keeps_each_recent_day() {
        let start = Utc.with_ymd_and_hms(2020, 1, 1, 0, 0, 0).unwrap();
        // Stars arrive on two days of three, so days are missing as they are
        // in a real series.
        let series: Vec<Point> = (0..2_000)
            .filter(|day| day % 3 != 0)
            .enumerate()
            .map(|(index, day)| Point {
                at: start + chrono::Duration::days(day),
                stars: (index as u32 + 1) * 5,
            })
            .collect();
        let sampled = downsample_history(&series, 400, 90);
        assert!(sampled.len() <= 400);
        assert_eq!(sampled.first(), series.first());
        assert!(sampled.is_sorted_by(|a, b| a.at < b.at));
        let gained = |points: &[Point], days: i64| {
            let last = points.last().unwrap();
            let cutoff = last.at - chrono::Duration::days(days);
            let before = points.iter().rfind(|point| point.at <= cutoff).unwrap();
            last.stars - before.stars
        };
        for days in [7, 30, 90] {
            assert_eq!(gained(&sampled, days), gained(&series, days), "{days}");
        }
        assert_eq!(downsample_history(&series[..300], 400, 90).len(), 300);
        assert!(downsample_history(&[], 400, 90).is_empty());
    }

    #[test]
    fn downsample_noop_when_small() {
        let s = cumulative_series(&[at(1), at(2), at(3)]);
        assert_eq!(downsample(&s, 400).len(), 3);
    }

    #[test]
    fn a_huge_history_stays_a_small_file_with_its_exact_total() {
        let arrivals: Vec<_> = (0..100_000).map(at).collect();
        let series = cumulative_series(&arrivals);
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &LIGHT,
            &ChartOpts::default(),
        );
        assert!(svg.contains(": 100000 stars"));
        assert!(svg.len() < 100_000, "{} bytes", svg.len());
    }

    #[test]
    fn chart_rasterizes_onto_a_transparent_canvas() {
        let series = cumulative_series(&[at(1), at(2), at(3)]);
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &DARK,
            &ChartOpts::default(),
        );
        let png = crate::raster::rasterize(&svg, crate::raster::RasterFormat::Png, 1.0)
            .expect("chart png");
        let pixmap = resvg::tiny_skia::Pixmap::decode_png(&png).expect("decode png");
        let at_px = |x: u32, y: u32| pixmap.pixels()[(y * pixmap.width() + x) as usize].alpha();
        assert_eq!(at_px(0, 0), 0, "the corner must stay fully transparent");
        assert!(
            pixmap.pixels().iter().any(|px| px.alpha() > 0),
            "a transparent canvas must not mean an empty chart"
        );
    }

    #[test]
    fn render_svg_dark_theme_uses_light_ink() {
        let series = cumulative_series(&[at(1), at(2)]);
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::DARK,
            &ChartOpts::default(),
        );
        assert!(svg.contains("#e6e8ea"));
        assert!(!svg.contains("#111417"));
    }

    #[test]
    fn render_svg_is_deterministic() {
        let series = cumulative_series(&(0..20).map(|i| at(i * 3600)).collect::<Vec<_>>());
        let cfg = ChartConfig {
            repo: "a/b".into(),
            ..ChartConfig::default()
        };
        let a = render_svg(&series, &cfg, &crate::theme::LIGHT, &ChartOpts::default());
        let b = render_svg(&series, &cfg, &crate::theme::LIGHT, &ChartOpts::default());
        assert_eq!(a, b);
    }

    #[test]
    fn xml_escaped_in_repo_name() {
        let svg = render_svg(
            &cumulative_series(&[at(1), at(2)]),
            &ChartConfig {
                repo: "<script>".into(),
                ..ChartConfig::default()
            },
            &crate::theme::LIGHT,
            &ChartOpts::default(),
        );
        assert!(!svg.contains("<script>"));
        assert!(svg.contains("&lt;script&gt;"));
    }
}
