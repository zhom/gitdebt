//! Star-history sheets: a single cumulative star trace, a multi-repo
//! overlay, and a stars-versus-usage dual-ordinate sheet.
//!
//! Pure: a time series → string. No external SVG library — the markup is
//! short enough to write by hand and we want it deterministic for
//! caching/embedding (same input → same bytes).
//!
//! # The drawing
//!
//! Every asset here is one sheet of a dimensioned engineering drawing, and
//! that is not a coat of paint: it decides what may be on the sheet at all.
//! **Every line terminates on something real.** The abscissa is the baseline
//! the trace is measured from; the ordinate is the axis it is measured
//! against; an extension tick springs from a datum; a dimension line spans
//! two measured points and letters its own value; a leader points at one
//! datum. There is no shaded region under the curve, no gradient, no dither,
//! no glow, no rule laid across the plot to be read against. A drawing plots
//! a line — it does not shade a region, and a horizontal rule at every
//! gradation is graph paper, which measures nothing.
//!
//! Three renderers:
//!   * [`render_svg`] — one repo, one graphite trace. Draws itself in only
//!     when [`ChartOpts::animate`] is explicitly enabled.
//!   * [`render_multi_svg`] — N repos on shared axes, each in its own
//!     plotter pen AND labelled at its own line end, so hue is never the
//!     sole carrier of meaning. [`render_multi_race`] letters the same sheet
//!     with every series cut at one playhead, for the star-race GIF.
//!   * [`render_overlay_svg`] — stars against package downloads on two
//!     ordinates. Always static: an embed's motion is the reader's call.
//!
//! Drafting red is spent on exactly one thing per sheet: the measured value
//! on the final datum (or, in a looping frame, the travelling station that
//! replaces it). It is never a category color, which is why the multi-repo
//! pens come from [`theme::pens_for`] — that accessor cannot hand out the
//! reserved signal pen.
//!
//! Theme colors are baked as concrete hex (no CSS vars) so the SVG renders
//! correctly when embedded as an `<img>` regardless of OS / page theme.

use std::borrow::Cow;

use chrono::{DateTime, Datelike, Utc};
use serde::Serialize;

use crate::brand;
use crate::texture::{
    self, Dimension, MONO, SANS, Side, TitleField, W_EMPHASIS, W_OBJECT, escape_xml,
};
use crate::theme::{self, Theme};

#[derive(Debug, Clone, Serialize)]
pub struct Point {
    /// Serialized as `date` to match the `/analyze` JSON contract.
    #[serde(rename = "date")]
    pub at: DateTime<Utc>,
    /// Cumulative total stars up to (and including) this timestamp.
    pub stars: u32,
}

/// More than one point per horizontal pixel cannot add visible fidelity to
/// the 1200px chart, but it can turn popular repositories into multi-megabyte
/// SVGs. A little oversampling preserves sharp bursts without shipping every
/// archived event to the browser or rasterizer.
const MAX_RENDER_POINTS: usize = 1_600;

// Sheet layout. Every offset below is measured from the plot's own edges, so
// the notation keeps its spacing at any configured width or height.

/// How far the span dimension line sits below the baseline it measures.
const SPAN_DROP: f32 = 26.0;
/// Reach of the two extension ticks that carry the span dimension. Long
/// enough to cross the dimension line and stand a little past it, which is
/// what tells the reader the tick is an extension and not part of the object.
const SPAN_TICK: f32 = 30.0;
/// Reach of an interior gradation tick on the abscissa.
const GRAD_TICK: f32 = 6.0;
/// Baseline of an abscissa gradation's lettering, below the baseline.
const X_LABEL_DROP: f32 = 46.0;
/// Baseline of the sheet title, above the plot.
const TITLE_RISE: f32 = 22.0;
/// Baseline of the final value's leader label, above the plot.
const LEADER_RISE: f32 = 18.0;
/// Width of the title block in the bottom-right corner of the plot.
const TITLE_BLOCK_W: f32 = 268.0;
/// Clearance between the title block's lower edge and the baseline.
const TITLE_BLOCK_LIFT: f32 = 12.0;
/// Lettering sizes. Values are tabular and set in the mono stack; labels are
/// uppercase and tracked, which [`texture::title_block`] handles itself.
const GRAD_SIZE: f32 = 11.0;
const SPAN_VALUE_SIZE: f32 = 11.0;
const LEADER_SIZE: f32 = 12.0;
const SERIES_LABEL_SIZE: f32 = 11.0;
/// Gap between an axis tick and the value lettered outside it.
const GRAD_GUTTER: f32 = 5.0;
/// How far a line-end label sits above the datum it names, how far two of
/// them stand apart when their line ends are too close, and the highest a
/// stack of them may climb before its lettering would sit hard against the
/// sheet's own top edge.
const LABEL_RISE: f32 = 16.0;
const LABEL_STACK: f32 = 17.0;
const LABEL_FLOOR: f32 = 20.0;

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
    /// Emit the brief trace reveal. Embed URLs are static by default because
    /// motion in someone else's README is their call, not ours.
    pub animate: bool,
}

impl Default for ChartOpts {
    fn default() -> Self {
        Self {
            axis: TimeAxis::Date,
            log_y: false,
            animate: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChartConfig {
    pub width: u32,
    pub height: u32,
    pub padding: u32,
    pub repo: String,
    /// Human-readable cumulative metric. Exact GitHub snapshots use
    /// "stars"; archived watch events use "public star actions".
    pub metric_label: String,
    /// Animation duration in seconds for the trace drawing in. Only the
    /// single-repo [`render_svg`] uses this when animation is enabled.
    pub draw_seconds: f32,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            width: 1200,
            height: 600,
            padding: 56,
            repo: String::new(),
            metric_label: "stars".to_string(),
            draw_seconds: 0.22,
        }
    }
}

/// The plotter pen set for `theme`, in its fixed order.
///
/// Kept as a thin accessor over [`theme::Theme::pens`] so surfaces that pin
/// their own series by position keep one source of truth for the ink. Note
/// that index [`theme::SIGNAL_PEN`] is drafting red and is reserved for a
/// measured value: a chart choosing pens for *categories* wants
/// [`theme::pens_for`], which can never hand it out.
pub fn palette(theme: &Theme) -> &'static [&'static str; 8] {
    if theme.dark {
        &theme::DARK.pens
    } else {
        &theme::LIGHT.pens
    }
}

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

fn bounded_render_series<T: Clone>(series: &[T]) -> Cow<'_, [T]> {
    if series.len() > MAX_RENDER_POINTS {
        Cow::Owned(downsample_by_index(series, MAX_RENDER_POINTS))
    } else {
        Cow::Borrowed(series)
    }
}

// Single-repo renderer (may animate)

pub fn render_svg(series: &[Point], cfg: &ChartConfig, theme: &Theme, opts: &ChartOpts) -> String {
    let series = bounded_render_series(series);
    render_single_svg(&series, cfg, theme, opts, 1.0, opts.animate)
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
    let series = bounded_render_series(series);
    render_single_svg(&series, cfg, theme, opts, progress.clamp(0.0, 1.0), false)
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
    let geom = Geometry::new(cfg);
    // X coordinates depend on the alignment mode; in timeline mode the
    // origin is shifted to the first star so day-0 sits at the left edge.
    let xs = x_values(series, opts.axis);
    let (x_min, x_span) = x_range(&xs);
    let y_max = series.last().unwrap().stars.max(1);
    let yscale = YScale::new(y_max, opts.log_y);

    let x_at = |x: f32| geom.pad + ((x - x_min) / x_span) * geom.plot_w;
    let y_at = |v: f32| geom.pad + geom.plot_h - yscale.frac(v) * geom.plot_h;

    // Graphite: the trace is the object this sheet draws.
    let ink = theme.fg;
    let path = build_path(&xs, series, &x_at, &y_at);
    let first_v = xs[0];
    let last_v = *xs.last().unwrap();
    let first_x = x_at(first_v);
    let last_x = x_at(last_v);
    let total = series.last().unwrap().stars;
    let last_y = y_at(total as f32);

    let dash = approximate_path_length(&xs, series, &x_at, &y_at);
    let dash_offset = ((dash as f32) * (1.0 - progress)).round() as u32;

    let ordinate = ordinate_axis(
        &geom,
        geom.left(),
        &value_gradations(&yscale.ticks()),
        &y_at,
        Side::Left,
        theme.border,
        theme.muted,
    );
    let abscissa = abscissa_axis(
        &geom,
        &time_gradations(&nice_x_ticks(first_v, last_v), opts.axis),
        &x_at,
        theme.border,
        theme.muted,
    );
    let span = span_dimension(
        &geom,
        first_x,
        last_x,
        &span_label(first_v, last_v, opts.axis),
        theme,
    );

    // Drafting red, spent once per sheet: on the value measured at the
    // final datum, and on nothing else.
    let measured = format!("{} {}", fmt_count(total), cfg.metric_label);
    let callout = value_leader(&geom, (last_x, last_y), &measured, theme);

    let total_text = fmt_count(total);
    let fields = [
        TitleField {
            label: "metric",
            value: &cfg.metric_label,
        },
        TitleField {
            label: "total",
            value: &total_text,
        },
        TitleField {
            label: "scale",
            value: scale_field(opts),
        },
        TitleField {
            label: "axis",
            value: axis_field(opts.axis),
        },
    ];

    // `<animate>` is emitted only for an explicit on-site opt-in. Public
    // embed URLs are static by default.
    //
    // CRITICAL (static-embed invariant): the STATIC attributes must encode
    // the *end* state (fully-drawn trace, `stroke-dashoffset="0"`), not the
    // start of the draw-in. Consumers that render the SVG as a still (every
    // rasterizer, npm/PyPI/Docker Hub READMEs, CSS `background-image`, and
    // our own PNG/WebP path) never run the `<animate>`, so if the static
    // offset were `{dash}` the whole trace would be dashed out of view and
    // the sheet would render blank. The `<animate>` still starts the on-site
    // draw-in from `{dash}` → `0` and freezes at the end; on a static render
    // the baked `0` offset already shows the complete trace.
    let motion = if animate {
        format!(
            r#"<animate class="motion" attributeName="stroke-dashoffset" from="{dash}" to="0" dur="{dur}s" fill="freeze" calcMode="spline" keySplines="0.23 1 0.32 1" />"#,
            dur = cfg.draw_seconds,
        )
    } else {
        String::new()
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Cumulative {metric_label} for {repo}">
  <style><![CDATA[
    .title {{ fill: {fg}; font: 600 18px {SANS}; }}
    .grad {{ font: {GRAD_SIZE}px {MONO}; font-variant-numeric: tabular-nums; }}
    .footer-link {{ fill: {muted}; font: 600 11px {SANS}; text-decoration: none; letter-spacing: 0.02em; }}
    .footer-link:hover {{ fill: {fg}; }}
{motion_css}  ]]></style>
  <text class="title" x="{title_x:.1}" y="{title_y:.1}">{repo}</text>
{ordinate}{abscissa}{span}  <path d="{path}" fill="none" stroke="{ink}" stroke-width="{W_EMPHASIS}" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="{dash}" stroke-dashoffset="{dash_offset}">{motion}</path>
{callout}{block}{footer}
</svg>"##,
        w = geom.w,
        h = geom.h,
        repo = escape_xml(&cfg.repo),
        fg = theme.fg,
        muted = theme.muted,
        motion_css = reduced_motion_css(animate),
        title_x = geom.left(),
        title_y = geom.top() - TITLE_RISE,
        metric_label = escape_xml(&cfg.metric_label),
        block = sheet_block(&geom, &fields, theme),
        footer = brand::footer_lockup(geom.right(), geom.h - 8.0, theme),
    )
}

// Multi-repo overlay renderer

/// Plot several repos' star histories on shared axes. Each repo draws in its
/// own plotter pen AND carries a label on a leader at its own line end, so
/// the sheet stays readable when hue does not survive (print, a colorblind
/// reader, a monochrome rasterizer). The label states the series' name and
/// its latest reading, and the 100, 1k, 10k, 100k and 1M crossings the sheet
/// has room to letter are marked on each trace.
///
/// The semantic final frame is always baked into the paths. `animate=1` adds
/// a brief trace reveal; consumers that render a still frame still receive
/// the complete drawing. Determinism holds: same input → same bytes.
pub fn render_multi_svg(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> String {
    let bounded = bounded_overlay(series_per_repo);
    match MultiSheet::new(&bounded, cfg, theme, opts) {
        Some(sheet) => sheet.render(1.0),
        None => empty_svg(cfg, theme),
    }
}

/// The same sheet as a race: one frame per `progress`, every series cut at
/// one shared playhead.
///
/// `progress` runs from 0 (the first star on the sheet) to 1 (the latest
/// reading), across calendar time on the date axis and across age since each
/// series' own first star on the timeline axis. A frame draws each trace up
/// to the playhead with a pen on its head, letters each name with the count
/// it had reached, marks the milestones already passed, and states the
/// playhead on a section line. The axes are the finished sheet's, so the
/// race is drawn on the drawing it ends as: progress 1 is exactly
/// [`render_multi_svg`].
///
/// `None` when no series has a point, because there is nothing to race.
pub(crate) fn render_multi_race(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    progress: &[f32],
) -> Option<Vec<String>> {
    let bounded = bounded_overlay(series_per_repo);
    let sheet = MultiSheet::new(&bounded, cfg, theme, opts)?;
    Some(progress.iter().map(|p| sheet.render(*p)).collect())
}

fn bounded_overlay(series_per_repo: &[(String, Vec<Point>)]) -> Vec<(String, Vec<Point>)> {
    series_per_repo
        .iter()
        .map(|(repo, series)| (repo.clone(), bounded_render_series(series).into_owned()))
        .collect()
}

/// Lettering size of the playhead's station, in the title row. Larger than
/// the span it stands in for: it is the one figure a reader follows while
/// the race runs.
const STATION_SIZE: f32 = 16.0;
/// Milestone lettering, and the crossings a trace is marked at.
const MILESTONE_SIZE: f32 = 10.0;
const MILESTONES: [u32; 5] = [100, 1_000, 10_000, 100_000, 1_000_000];
/// A pen riding a head: an open ring around a dot.
const PEN_RING: f32 = 5.0;
const PEN_DOT: f32 = 1.75;

/// Progress at or past the latest reading is the finished drawing. So is a
/// progress that is not a number: nothing is ever hidden for want of one.
fn finishes(progress: f32) -> bool {
    progress.is_nan() || progress >= 1.0
}

/// Where a moment falls on ascending x-values: the segment it is in and how
/// far along it. `None` before the first value; at or past the last value it
/// is the last point.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cut {
    index: usize,
    fraction: f32,
}

fn cut_at(xs: &[f32], at: f32) -> Option<Cut> {
    let last = xs.len().checked_sub(1)?;
    if at.is_nan() || at < xs[0] {
        return None;
    }
    if at >= xs[last] {
        return Some(Cut {
            index: last,
            fraction: 0.0,
        });
    }
    // `at` is below the last value, so `last >= 1` and the segment it falls
    // in is one of `0..last`.
    let index = xs.partition_point(|x| *x <= at).clamp(1, last) - 1;
    let span = xs[index + 1] - xs[index];
    let fraction = if span > 0.0 {
        ((at - xs[index]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(Cut { index, fraction })
}

/// A list of values read at a cut, between the two around it.
fn value_at(values: &[f32], cut: Cut) -> f32 {
    let next = (cut.index + 1).min(values.len() - 1);
    values[cut.index] + (values[next] - values[cut.index]) * cut.fraction
}

/// An axis-aligned box on the sheet, for keeping notation off notation.
#[derive(Debug, Clone, Copy)]
struct Rect {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Rect {
    fn overlaps(&self, other: &Rect, pad: f32) -> bool {
        self.x0 - pad < other.x1
            && other.x0 - pad < self.x1
            && self.y0 - pad < other.y1
            && other.y0 - pad < self.y1
    }

    fn contains(&self, x: f32, y: f32, pad: f32) -> bool {
        x >= self.x0 - pad && x <= self.x1 + pad && y >= self.y0 - pad && y <= self.y1 + pad
    }
}

/// One series as the overlay plots it.
struct OverlayTrace<'a> {
    slug: &'a str,
    pen: &'static str,
    /// The sheet's x-values: a timestamp, or seconds since this series'
    /// own first star.
    xs: Vec<f32>,
    stars: Vec<f32>,
    px: Vec<f32>,
    py: Vec<f32>,
    /// The whole path, and the string offset after each vertex, so a frame
    /// cut at the playhead is a slice of it plus one segment to the head.
    path: String,
    ends: Vec<usize>,
    dash: u32,
}

/// Where a trace stands at one moment.
struct Head<'t> {
    trace: &'t OverlayTrace<'t>,
    at: (f32, f32),
    value: u32,
    /// Still being drawn: the pen rides this head.
    moving: bool,
    path: Cow<'t, str>,
}

/// A round-number crossing marked on a trace.
#[derive(Debug, Clone, PartialEq)]
struct Milestone {
    trace: usize,
    /// The trace's own x-value where it is marked, which the playhead must
    /// reach before the mark appears.
    reached: f32,
    x: f32,
    y: f32,
    label: &'static str,
    label_x: f32,
    label_y: f32,
}

/// The overlay sheet, laid out once from the finished data. [`Self::render`]
/// letters it at any playhead, so every frame of a race and the static sheet
/// share one geometry.
struct MultiSheet<'a> {
    cfg: &'a ChartConfig,
    theme: &'a Theme,
    opts: &'a ChartOpts,
    geom: Geometry,
    x_min: f32,
    x_span: f32,
    traces: Vec<OverlayTrace<'a>>,
    /// Notation that never moves: the two axes.
    axes: String,
    block: String,
    milestones: Vec<Milestone>,
}

impl<'a> MultiSheet<'a> {
    fn new(
        series_per_repo: &'a [(String, Vec<Point>)],
        cfg: &'a ChartConfig,
        theme: &'a Theme,
        opts: &'a ChartOpts,
    ) -> Option<Self> {
        // Drop empty series — a repo with no stars contributes no line and
        // would otherwise divide-by-zero the axis range.
        let active: Vec<&(String, Vec<Point>)> = series_per_repo
            .iter()
            .filter(|(_, s)| !s.is_empty())
            .collect();
        if active.is_empty() {
            return None;
        }
        let geom = Geometry::new(cfg);

        // Shared axes: x-range is the union of every series' x-values; y-max
        // is the largest final star count across all repos.
        let per_xs: Vec<Vec<f32>> = active.iter().map(|(_, s)| x_values(s, opts.axis)).collect();
        let mut x_min = f32::INFINITY;
        let mut x_max = f32::NEG_INFINITY;
        for xs in &per_xs {
            for &x in xs {
                x_min = x_min.min(x);
                x_max = x_max.max(x);
            }
        }
        let x_span = (x_max - x_min).max(1.0);
        let y_max = active
            .iter()
            .map(|(_, s)| s.last().map(|p| p.stars).unwrap_or(0))
            .max()
            .unwrap_or(1)
            .max(1);
        let yscale = YScale::new(y_max, opts.log_y);
        let x_at = |x: f32| geom.pad + ((x - x_min) / x_span) * geom.plot_w;
        let y_at = |v: f32| geom.pad + geom.plot_h - yscale.frac(v) * geom.plot_h;

        // Pens are claimed by repository slug, never by list position, so
        // adding a repo cannot recolor its neighbours — and `pens_for` is the
        // accessor that can never hand a category the reserved drafting red.
        let slugs: Vec<&str> = active.iter().map(|(slug, _)| slug.as_str()).collect();
        let pens = theme::pens_for(theme, &slugs);

        let traces: Vec<OverlayTrace<'a>> = active
            .iter()
            .zip(per_xs)
            .zip(pens)
            .map(|(((slug, series), xs), pen)| {
                let stars: Vec<f32> = series.iter().map(|p| p.stars as f32).collect();
                let px: Vec<f32> = xs.iter().map(|x| x_at(*x)).collect();
                let py: Vec<f32> = stars.iter().map(|v| y_at(*v)).collect();
                let mut path = String::new();
                let mut ends = Vec::with_capacity(px.len());
                for (i, (x, y)) in px.iter().zip(&py).enumerate() {
                    let command = if i == 0 { "M" } else { " L" };
                    path.push_str(&format!("{command} {x:.1} {y:.1}"));
                    ends.push(path.len());
                }
                let dash = approximate_path_length(&xs, series, &x_at, &y_at);
                OverlayTrace {
                    slug: slug.as_str(),
                    pen,
                    xs,
                    stars,
                    px,
                    py,
                    path,
                    ends,
                    dash,
                }
            })
            .collect();

        let ordinate = ordinate_axis(
            &geom,
            geom.left(),
            &value_gradations(&yscale.ticks()),
            &y_at,
            Side::Left,
            theme.border,
            theme.muted,
        );
        // Anchor gradations to evenly-spaced values across the shared time
        // range, rather than evenly-spaced data indices. Star arrivals are
        // commonly clustered after a launch, so index sampling can stack
        // several labels into the same few pixels at the right edge.
        let abscissa = abscissa_axis(
            &geom,
            &time_gradations(&nice_x_ticks(x_min, x_max), opts.axis),
            &x_at,
            theme.border,
            theme.muted,
        );

        let mut sheet = Self {
            cfg,
            theme,
            opts,
            geom,
            x_min,
            x_span,
            traces,
            axes: format!("{ordinate}{abscissa}"),
            block: String::new(),
            milestones: Vec::new(),
        };
        let label_boxes = {
            let finished = sheet.heads(1.0);
            sheet.label_boxes(&finished)
        };
        let block_at = sheet.block_corner(&label_boxes);
        sheet.block = sheet.title_block(block_at);
        let mut avoid = label_boxes;
        avoid.push(block_at);
        sheet.milestones = place_milestones(&sheet.traces, &sheet.geom, avoid);
        Some(sheet)
    }

    fn x_at(&self, x: f32) -> f32 {
        self.geom.pad + ((x - self.x_min) / self.x_span) * self.geom.plot_w
    }

    /// Every trace that has begun by `progress`, cut at the playhead.
    fn heads(&self, progress: f32) -> Vec<Head<'_>> {
        let finished = finishes(progress);
        let at = self.x_min + progress.clamp(0.0, 1.0) * self.x_span;
        self.traces
            .iter()
            .filter_map(|trace| {
                let last = trace.xs.len() - 1;
                if finished {
                    return Some(Head {
                        trace,
                        at: (trace.px[last], trace.py[last]),
                        value: trace.stars[last] as u32,
                        moving: false,
                        path: Cow::Borrowed(trace.path.as_str()),
                    });
                }
                let cut = cut_at(&trace.xs, at)?;
                let head = (value_at(&trace.px, cut), value_at(&trace.py, cut));
                let through = &trace.path[..trace.ends[cut.index]];
                let path = if cut.fraction > 0.0 {
                    Cow::Owned(format!("{through} L {:.1} {:.1}", head.0, head.1))
                } else {
                    Cow::Borrowed(through)
                };
                Some(Head {
                    trace,
                    at: head,
                    value: value_at(&trace.stars, cut).round() as u32,
                    moving: cut.index < last,
                    path,
                })
            })
            .collect()
    }

    /// Where each head's label is lettered. The heights come from
    /// [`label_heights`], which orders the labels by the heights of their
    /// heads: when one line overtakes another, their labels change places.
    fn labels(&self, heads: &[Head<'_>]) -> Vec<(f32, f32)> {
        let ends: Vec<(f32, f32)> = heads.iter().map(|head| head.at).collect();
        let label_ys = label_heights(&ends);
        heads
            .iter()
            .zip(label_ys)
            .map(|(head, y)| (label_x(&self.geom, head.at), y))
            .collect()
    }

    /// The room each label takes, estimated from its length, so the title
    /// block and the milestones can stay clear of it.
    fn label_boxes(&self, heads: &[Head<'_>]) -> Vec<Rect> {
        heads
            .iter()
            .zip(self.labels(heads))
            .map(|(head, (x, y))| {
                let chars = head.trace.slug.chars().count() + 1 + fmt_count(head.value).len();
                let width = chars as f32 * SERIES_LABEL_SIZE * 0.56;
                let half = SERIES_LABEL_SIZE * 0.6;
                let (x0, x1) = if x >= head.at.0 {
                    (x, x + 4.0 + width)
                } else {
                    (x - 4.0 - width, head.at.0)
                };
                Rect {
                    x0,
                    y0: y - half,
                    x1,
                    y1: y + half,
                }
            })
            .collect()
    }

    /// The title block goes in the plot's bottom-right corner, where a
    /// rising trace leaves paper, unless the data is there: a comparison
    /// often has a small series ending in that corner, and a block over it
    /// would hide its line end and its name. Then it moves to the top left,
    /// which a cumulative trace reaches last. Deterministic: the corner with
    /// less of the drawing under it wins, ties to the bottom right.
    fn block_corner(&self, label_boxes: &[Rect]) -> Rect {
        let height = texture::title_block_height(TITLE_FIELDS);
        let bottom_right = Rect {
            x0: self.geom.right() - TITLE_BLOCK_W,
            y0: self.geom.baseline() - TITLE_BLOCK_LIFT - height,
            x1: self.geom.right(),
            y1: self.geom.baseline() - TITLE_BLOCK_LIFT,
        };
        let top_left = Rect {
            x0: self.geom.left() + TITLE_BLOCK_LIFT,
            y0: self.geom.top(),
            x1: self.geom.left() + TITLE_BLOCK_LIFT + TITLE_BLOCK_W,
            y1: self.geom.top() + height,
        };
        let covered = |rect: &Rect| -> usize {
            let points: usize = self
                .traces
                .iter()
                .map(|trace| {
                    trace
                        .px
                        .iter()
                        .zip(&trace.py)
                        .filter(|(x, y)| rect.contains(**x, **y, 6.0))
                        .count()
                })
                .sum();
            // A hidden name is worse than any length of hidden line.
            let names = label_boxes.iter().filter(|b| b.overlaps(rect, 2.0)).count();
            points + names * 10_000
        };
        if covered(&top_left) < covered(&bottom_right) {
            top_left
        } else {
            bottom_right
        }
    }

    fn title_block(&self, at: Rect) -> String {
        let series_count = self.traces.len().to_string();
        let fields: [TitleField<'_>; TITLE_FIELDS] = [
            TitleField {
                label: "series",
                value: &series_count,
            },
            TitleField {
                label: "metric",
                value: &self.cfg.metric_label,
            },
            TitleField {
                label: "scale",
                value: scale_field(self.opts),
            },
            TitleField {
                label: "axis",
                value: axis_field(self.opts.axis),
            },
        ];
        format!(
            "  {}\n",
            texture::title_block(at.x0, at.y0, TITLE_BLOCK_W, &fields, self.theme)
        )
    }

    /// The sheet with every series drawn to `progress` (see
    /// [`render_multi_race`]). Anything at or past 1 is the finished drawing.
    fn render(&self, progress: f32) -> String {
        let finished = finishes(progress);
        let (geom, theme, opts) = (&self.geom, self.theme, self.opts);
        let at = self.x_min + progress.clamp(0.0, 1.0) * self.x_span;
        let heads = self.heads(progress);
        let label_at = self.labels(&heads);

        let mut paths = String::new();
        let mut leaders = String::new();
        let mut labels = String::new();
        let mut pens = String::new();
        for (index, (head, label)) in heads.iter().zip(&label_at).enumerate() {
            let pen = head.trace.pen;
            let motion = if opts.animate && finished {
                format!(
                    "<animate class=\"motion\" attributeName=\"stroke-dashoffset\" from=\"{dash}\" to=\"0\" begin=\"{begin:.2}s\" dur=\"{dur}s\" fill=\"freeze\" calcMode=\"spline\" keySplines=\"0.23 1 0.32 1\" />",
                    dash = head.trace.dash,
                    begin = (index as f32 * 0.07).min(0.35),
                    dur = self.cfg.draw_seconds,
                )
            } else {
                String::new()
            };
            paths.push_str(&format!(
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{pen}\" stroke-width=\"{W_EMPHASIS}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" stroke-dasharray=\"{dash}\" stroke-dashoffset=\"0\">{motion}</path>\n",
                d = head.path,
                dash = head.trace.dash,
            ));
            let (leader, lettering) = series_label(head, *label, theme);
            leaders.push_str(&leader);
            labels.push_str(&lettering);
            if head.moving {
                pens.push_str(&pen_mark(head.at, pen, theme));
            }
        }

        let mut marks = String::new();
        for mark in &self.milestones {
            if finished || at >= mark.reached {
                marks.push_str(&milestone_mark(mark, self.traces[mark.trace].pen, theme));
            }
        }

        // The finished sheet dimensions its whole span. While the race runs
        // that dimension gives way to the playhead: a section line at the
        // moment being drawn, and that moment lettered in the title row. Drafting red, because it is the one travelling
        // station on the sheet.
        let station = if finished {
            span_dimension(
                geom,
                self.x_at(self.x_min),
                self.x_at(self.x_min + self.x_span),
                &span_label(self.x_min, self.x_min + self.x_span, opts.axis),
                theme,
            )
        } else {
            self.playhead(at)
        };

        let title = if self.traces.len() == 1 {
            escape_xml(self.traces[0].slug)
        } else {
            escape_xml(&format!("Star history · {} repos", self.traces.len()))
        };

        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Star history overlay">
  <style><![CDATA[
    .title {{ fill: {fg}; font: 600 18px {SANS}; }}
    .grad {{ font: {GRAD_SIZE}px {MONO}; font-variant-numeric: tabular-nums; }}
    .footer-link {{ fill: {muted}; font: 600 11px {SANS}; text-decoration: none; letter-spacing: 0.02em; }}
    .footer-link:hover {{ fill: {fg}; }}
{motion_css}  ]]></style>
  <text class="title" x="{title_x:.1}" y="{title_y:.1}">{title}</text>
{axes}{station}{block}{paths}{marks}{leaders}{labels}{pens}{footer}
</svg>"##,
            w = geom.w,
            h = geom.h,
            fg = theme.fg,
            muted = theme.muted,
            motion_css = reduced_motion_css(opts.animate && finished),
            title_x = geom.left(),
            title_y = geom.top() - TITLE_RISE,
            axes = self.axes,
            block = self.block,
            footer = brand::footer_lockup(geom.right(), geom.h - 8.0, theme),
        )
    }

    /// The playhead: a section line from the top of the plot down to a
    /// terminator on the baseline, and its station lettered at the right of
    /// the title row. Under the baseline the station would sit on the date
    /// graduations, and at its larger size it overlapped them.
    fn playhead(&self, at: f32) -> String {
        let (geom, theme) = (&self.geom, self.theme);
        let x = self.x_at(at);
        let baseline = geom.baseline();
        format!(
            "  <line x1=\"{x}\" y1=\"{top}\" x2=\"{x}\" y2=\"{baseline}\" stroke=\"{accent}\" stroke-width=\"{W_OBJECT}\" stroke-dasharray=\"3 3\" />{terminator}{value}\n",
            x = texture::coord(x),
            top = texture::coord(geom.top()),
            baseline = texture::coord(baseline),
            accent = theme.accent,
            terminator = texture::terminator(x, baseline, Side::Up, theme.accent),
            // No rule runs under the station, so nothing is cut for it.
            value = format_args!(
                "<text x=\"{x}\" y=\"{y}\" text-anchor=\"end\" fill=\"{accent}\" font-family=\"{MONO}\" font-size=\"{size}\" font-variant-numeric=\"tabular-nums\">{station}</text>",
                x = texture::coord(geom.right()),
                y = texture::coord(geom.top() - TITLE_RISE),
                accent = theme.accent,
                size = texture::coord(STATION_SIZE),
                station = escape_xml(&format_x_tick(at, self.opts.axis)),
            ),
        )
    }
}

/// Rows in the overlay's title block.
const TITLE_FIELDS: usize = 4;

/// Where a line-end label is lettered along x: just short of its datum, or
/// past it when the datum is too near the left edge to letter before it.
fn label_x(geom: &Geometry, datum: (f32, f32)) -> f32 {
    (datum.0 - 14.0).max(geom.left() + 40.0)
}

/// A series' name in its own pen and its reading in ink, on a leader that
/// lands on the datum they describe: the leader, then the lettering. The
/// caller draws every leader before any lettering, so a leader from a stack
/// of labels never runs through a neighbour's name. Lettered over the plot,
/// so it is set on a halo of the ground: a trace climbing through it never
/// cuts a figure.
fn series_label(head: &Head<'_>, label_at: (f32, f32), theme: &Theme) -> (String, String) {
    let pen = head.trace.pen;
    let mark = texture::leader_mark(head.at, label_at, pen);
    let text = format!(
        "  <text x=\"{x}\" y=\"{y}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" stroke=\"{ground}\" stroke-width=\"3\" stroke-linejoin=\"round\" paint-order=\"stroke\" font-family=\"{SANS}\" font-size=\"{size}\"><tspan fill=\"{pen}\">{slug}</tspan><tspan fill=\"{ink}\"> {value}</tspan></text>\n",
        x = texture::coord(mark.text_x),
        y = texture::coord(label_at.1),
        anchor = mark.anchor,
        size = texture::coord(SERIES_LABEL_SIZE),
        slug = escape_xml(head.trace.slug),
        ink = theme.fg,
        ground = theme.bg,
        value = fmt_count(head.value),
    );
    (format!("  {}\n", mark.line), text)
}

/// The plotter pen on the head of a trace still being drawn. It exists only
/// while it moves: a pen at rest would measure nothing.
fn pen_mark(at: (f32, f32), pen: &str, theme: &Theme) -> String {
    format!(
        "  <g transform=\"translate({x} {y})\"><circle r=\"{PEN_RING}\" fill=\"{ground}\" stroke=\"{pen}\" stroke-width=\"{W_OBJECT}\" /><circle r=\"{PEN_DOT}\" fill=\"{pen}\" /></g>\n",
        x = texture::coord(at.0),
        y = texture::coord(at.1),
        ground = theme.bg,
    )
}

fn milestone_mark(mark: &Milestone, pen: &str, theme: &Theme) -> String {
    format!(
        "  <g><circle cx=\"{x}\" cy=\"{y}\" r=\"3\" fill=\"{ground}\" stroke=\"{pen}\" stroke-width=\"{W_OBJECT}\" /><text x=\"{lx}\" y=\"{ly}\" text-anchor=\"end\" fill=\"{ink}\" stroke=\"{ground}\" stroke-width=\"4\" stroke-linejoin=\"round\" paint-order=\"stroke\" font-family=\"{MONO}\" font-size=\"{size}\" font-variant-numeric=\"tabular-nums\">{label}</text></g>\n",
        x = texture::coord(mark.x),
        y = texture::coord(mark.y),
        lx = texture::coord(mark.label_x),
        ly = texture::coord(mark.label_y),
        ground = theme.bg,
        ink = theme.muted,
        size = texture::coord(MILESTONE_SIZE),
        label = mark.label,
    )
}

fn milestone_label(threshold: u32) -> &'static str {
    match threshold {
        100 => "100",
        1_000 => "1k",
        10_000 => "10k",
        100_000 => "100k",
        _ => "1M",
    }
}

/// The 100, 1k, 10k, 100k and 1M crossings the sheet has room to letter.
///
/// A crossing is the first plotted point at or above the threshold, taken
/// only where the trace starts below it, so the mark is a crossing the
/// drawing actually shows. Its label sits up and to the left of the datum: a
/// cumulative trace never falls, so that corner is clear of its own line. A
/// mark is dropped rather than squeezed when its label would touch another
/// label, the title block or a line-end name, when it sits in the tangle
/// along the baseline, or when it is so near its line end that the name
/// there already says it.
fn place_milestones(
    traces: &[OverlayTrace<'_>],
    geom: &Geometry,
    avoid: Vec<Rect>,
) -> Vec<Milestone> {
    let mut taken = avoid;
    let mut kept = Vec::new();
    for (trace_index, trace) in traces.iter().enumerate() {
        let count = trace.stars.len();
        if count < 3 {
            continue;
        }
        let last_x = trace.px[count - 1];
        let mut index = 0;
        for threshold in MILESTONES {
            let threshold_f = threshold as f32;
            if trace.stars[0] >= threshold_f {
                continue;
            }
            while index < count && trace.stars[index] < threshold_f {
                index += 1;
            }
            if index >= count - 1 {
                break;
            }
            let (x, y) = (trace.px[index], trace.py[index]);
            if last_x - x < MILESTONE_SIZE * 4.0 || geom.baseline() - y < 14.0 {
                continue;
            }
            let label = milestone_label(threshold);
            // A figure is about 0.62em wide in the mono stack.
            let width = label.len() as f32 * MILESTONE_SIZE * 0.62 + 2.0;
            let (label_x, label_y) = (x - 5.0, y - 6.0);
            let label_box = Rect {
                x0: label_x - width,
                y0: label_y - MILESTONE_SIZE,
                x1: label_x,
                y1: label_y + 2.0,
            };
            if label_box.x0 < geom.left() + 6.0
                || taken.iter().any(|other| other.overlaps(&label_box, 4.0))
            {
                continue;
            }
            taken.push(Rect {
                x0: label_x - 30.0,
                y0: label_y - 12.0,
                x1: x + 5.0,
                y1: y + 5.0,
            });
            kept.push(Milestone {
                trace: trace_index,
                reached: trace.xs[index],
                x,
                y,
                label,
                label_x,
                label_y,
            });
        }
    }
    kept
}

// Dual-ordinate "stars vs. usage" renderer (always static — NO <animate>)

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

/// Render the "stars vs. real usage" sheet: cumulative **stars** on the left
/// ordinate and cumulative **downloads** on a **right-hand second ordinate**,
/// sharing the time abscissa. Each ordinate is drawn and lettered in its own
/// series' pen, and each line carries a label on a leader at its own end, so
/// the reader knows which trace maps to which scale without decoding hue.
///
/// Static by design (no `<animate>`) — this backs an embeddable README
/// surface, where motion is the reader's call. Deterministic: same input →
/// same bytes.
///
/// When `downloads` is empty (or `cfg.downloads_label` is `None`), renders a
/// stars-only sheet plus a small "no package downloads found" note, so the
/// endpoint always returns a usable image.
pub fn render_overlay_svg(
    stars: &[Point],
    downloads: &[DownloadCumPoint],
    cfg: &ChartConfig,
    overlay: &OverlayConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> String {
    let stars = bounded_render_series(stars);
    let downloads = bounded_render_series(downloads);
    render_overlay_svg_inner(&stars, &downloads, cfg, overlay, theme, opts)
}

fn render_overlay_svg_inner(
    stars: &[Point],
    downloads: &[DownloadCumPoint],
    cfg: &ChartConfig,
    overlay: &OverlayConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> String {
    if stars.is_empty() {
        return empty_svg(cfg, theme);
    }
    let geom = Geometry::new(cfg);

    let has_downloads = overlay.downloads_label.is_some() && !downloads.is_empty();

    // Shared x range: the union of both series' x-values so the two traces
    // share a single calendar/timeline abscissa.
    let star_xs = x_values(stars, opts.axis);
    let dl_xs: Vec<f32> = if has_downloads {
        download_x_values(downloads, opts.axis)
    } else {
        Vec::new()
    };
    let mut x_min = f32::INFINITY;
    let mut x_max = f32::NEG_INFINITY;
    for &x in star_xs.iter().chain(dl_xs.iter()) {
        x_min = x_min.min(x);
        x_max = x_max.max(x);
    }
    if !x_min.is_finite() {
        x_min = 0.0;
        x_max = 1.0;
    }
    let x_span = (x_max - x_min).max(1.0);
    let x_at = |x: f32| geom.pad + ((x - x_min) / x_span) * geom.plot_w;

    // Left ordinate: stars.
    let star_max = stars.last().map(|p| p.stars).unwrap_or(1).max(1);
    let star_scale = YScale::new(star_max, opts.log_y);
    let star_y_at = |v: f32| geom.pad + geom.plot_h - star_scale.frac(v) * geom.plot_h;

    // Right ordinate: cumulative downloads. We reuse the linear/log fraction
    // mapping by scaling against the download max. u64 → f32 for the axis
    // math (precision past 2^24 is irrelevant at chart resolution).
    let dl_max = downloads.last().map(|p| p.total).unwrap_or(0).max(1);
    // Map an actual (possibly > u32) download value through the same
    // fraction curve by normalizing on the f32 max directly.
    let dl_max_f = dl_max as f32;
    let dl_frac = move |v: f32| {
        if opts.log_y {
            let denom = (dl_max_f + 1.0).ln();
            if denom <= 0.0 {
                0.0
            } else {
                (v.max(0.0) + 1.0).ln() / denom
            }
        } else {
            v / dl_max_f
        }
    };
    let dl_y_at = |v: f32| geom.pad + geom.plot_h - dl_frac(v) * geom.plot_h;

    // Two named series, two pens claimed by role. The roles are fixed
    // strings, not the caller's label, so the stars trace keeps one ink
    // whether or not a registry answered.
    let pens = theme::pens_for(theme, &["stars", "downloads"]);
    let star_pen = pens[0];
    let dl_pen = pens[1];

    let mut axes = ordinate_axis(
        &geom,
        geom.left(),
        &value_gradations(&star_scale.ticks()),
        &star_y_at,
        Side::Left,
        theme.border,
        star_pen,
    );
    if has_downloads {
        axes.push_str(&ordinate_axis(
            &geom,
            geom.right(),
            &download_gradations(dl_max, opts.log_y),
            &dl_y_at,
            Side::Right,
            theme.border,
            dl_pen,
        ));
    }
    axes.push_str(&abscissa_axis(
        &geom,
        &time_gradations(&nice_x_ticks(x_min, x_max), opts.axis),
        &x_at,
        theme.border,
        theme.muted,
    ));
    let span = span_dimension(
        &geom,
        x_at(x_min),
        x_at(x_max),
        &span_label(x_min, x_max, opts.axis),
        theme,
    );

    // Traces. The downloads trace is the only dashed one on the sheet: a
    // measured-but-secondary quantity, drawn the way a drawing draws a
    // hidden or referenced edge.
    let star_path = build_path(&star_xs, stars, &x_at, &star_y_at);
    let mut paths = format!(
        "  <path d=\"{star_path}\" fill=\"none\" stroke=\"{star_pen}\" stroke-width=\"{W_EMPHASIS}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" />\n",
    );
    let star_end = (
        x_at(*star_xs.last().unwrap()),
        star_y_at(stars.last().unwrap().stars as f32),
    );
    // Each trace is normalised to its own maximum, so both always end at the
    // very top of the sheet and their two labels always want the same spot.
    // The stacking pass is what keeps them off each other.
    let dl_end = if has_downloads {
        Some((
            x_at(*dl_xs.last().unwrap()),
            dl_y_at(downloads.last().unwrap().total as f32),
        ))
    } else {
        None
    };
    let ends: Vec<(f32, f32)> = std::iter::once(star_end).chain(dl_end).collect();
    let label_ys = label_heights(&ends);

    let mut labels = end_label(&geom, star_end, label_ys[0], "stars", star_pen);
    if let Some(dl_end) = dl_end {
        let dl_path = build_download_path(&dl_xs, downloads, &x_at, &dl_y_at);
        paths.push_str(&format!(
            "  <path d=\"{dl_path}\" fill=\"none\" stroke=\"{dl_pen}\" stroke-width=\"{W_EMPHASIS}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" stroke-dasharray=\"6 4\" />\n",
        ));
        if let Some(dl_label) = overlay.downloads_label.as_ref() {
            labels.push_str(&end_label(&geom, dl_end, label_ys[1], dl_label, dl_pen));
        }
    }

    let title = escape_xml(&format!("{} · stars vs. usage", overlay.repo));
    let mut fields = vec![
        TitleField {
            label: "metric",
            value: &cfg.metric_label,
        },
        TitleField {
            label: "scale",
            value: scale_field(opts),
        },
        TitleField {
            label: "axis",
            value: axis_field(opts.axis),
        },
    ];
    // When no registry answered, the sheet says so in the title block rather
    // than floating a loose note over the drawing. A title block is where a
    // drawing states what it is, and that includes what it does not carry.
    if !has_downloads {
        fields.push(TitleField {
            label: "downloads",
            value: "no package downloads found",
        });
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Stars vs. usage for {repo}">
  <style><![CDATA[
    .title {{ fill: {fg}; font: 600 18px {SANS}; }}
    .grad {{ font: {GRAD_SIZE}px {MONO}; font-variant-numeric: tabular-nums; }}
    .footer-link {{ fill: {muted}; font: 600 11px {SANS}; text-decoration: none; letter-spacing: 0.02em; }}
    .footer-link:hover {{ fill: {fg}; }}
  ]]></style>
  <text class="title" x="{title_x:.1}" y="{title_y:.1}">{title}</text>
{axes}{span}{paths}{labels}{block}{footer}
</svg>"##,
        w = geom.w,
        h = geom.h,
        repo = escape_xml(&overlay.repo),
        fg = theme.fg,
        muted = theme.muted,
        title_x = geom.left(),
        title_y = geom.top() - TITLE_RISE,
        block = sheet_block(&geom, &fields, theme),
        footer = brand::footer_lockup(geom.right(), geom.h - 8.0, theme),
    )
}

// Notation

/// The ordinate: one 1px axis line standing on the baseline, a 0.5px
/// extension tick springing from every gradation, and that gradation's value
/// lettered outside the tick.
///
/// There is deliberately no rule laid across the plot at each gradation. A
/// horizontal line spanning the whole sheet at a round number measures
/// nothing, encloses nothing and separates nothing: it is graph paper. What
/// the reader actually needs measured is measured — the axis itself, the
/// span below it, and the leader that lands on the final datum.
fn ordinate_axis(
    geom: &Geometry,
    x: f32,
    gradations: &[(f32, String)],
    y_at: &impl Fn(f32) -> f32,
    toward: Side,
    rule: &str,
    ink: &str,
) -> String {
    let baseline = geom.baseline();
    // The axis spans the full measured height, from the sheet's own top down
    // to the baseline, not merely up to the last round gradation. A series
    // whose maximum lands between two gradations still has its whole extent
    // measured, which is the point of drawing an axis at all.
    let top = geom.top();
    let mut out = format!(
        "  <line x1=\"{x:.1}\" y1=\"{top:.1}\" x2=\"{x:.1}\" y2=\"{baseline:.1}\" stroke=\"{rule}\" stroke-width=\"{W_OBJECT}\" />\n",
    );
    let reach = texture::TICK_CLEARANCE + texture::TICK_LEN + GRAD_GUTTER;
    let (anchor, text_x) = match toward {
        Side::Left => ("end", x - reach),
        _ => ("start", x + reach),
    };
    for (value, label) in gradations {
        let y = y_at(*value);
        out.push_str("  ");
        out.push_str(&texture::extension_tick(
            x,
            y,
            toward,
            texture::TICK_LEN,
            rule,
        ));
        out.push_str(&format!(
            "<text class=\"grad\" x=\"{text_x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" fill=\"{ink}\">{}</text>\n",
            escape_xml(label),
        ));
    }
    out
}

/// The abscissa: the 1px baseline the whole trace is measured from, plus a
/// 0.5px gradation tick and its lettering at each interior time step.
///
/// The two end gradations carry no lettering. The span dimension underneath
/// already letters where the series starts and where it ends, and printing
/// either twice would be a second answer to a question that has one — and
/// the last of them would sit hard against the sheet's right edge.
fn abscissa_axis(
    geom: &Geometry,
    gradations: &[(f32, String)],
    x_at: &impl Fn(f32) -> f32,
    rule: &str,
    ink: &str,
) -> String {
    let baseline = geom.baseline();
    let mut out = format!(
        "  <line x1=\"{l:.1}\" y1=\"{baseline:.1}\" x2=\"{r:.1}\" y2=\"{baseline:.1}\" stroke=\"{rule}\" stroke-width=\"{W_OBJECT}\" />\n",
        l = geom.left(),
        r = geom.right(),
    );
    let interior = gradations.len().saturating_sub(1);
    for (value, label) in gradations.iter().take(interior).skip(1) {
        let x = x_at(*value);
        out.push_str("  ");
        out.push_str(&texture::extension_tick(
            x,
            baseline,
            Side::Down,
            GRAD_TICK,
            rule,
        ));
        out.push_str(&format!(
            "<text class=\"grad\" x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>\n",
            escape_xml(label),
            y = baseline + X_LABEL_DROP,
        ));
    }
    out
}

/// The overall dimension below the baseline: an extension tick at each end
/// of the plotted span and a dimension line between them carrying the time
/// range, with the rule cut for its own lettering.
///
/// Skipped when the span is too short to dimension. Two terminators and a
/// value crammed into twenty pixels measure nothing legibly.
fn span_dimension(geom: &Geometry, x0: f32, x1: f32, value: &str, theme: &Theme) -> String {
    let width = x1 - x0;
    if !width.is_finite() || width < 96.0 {
        return String::new();
    }
    let baseline = geom.baseline();
    format!(
        "  {left}{right}{dimension}\n",
        left = texture::extension_tick(x0, baseline, Side::Down, SPAN_TICK, theme.border),
        right = texture::extension_tick(x1, baseline, Side::Down, SPAN_TICK, theme.border),
        dimension = texture::dimension_h(
            x0,
            x1,
            baseline + SPAN_DROP,
            &Dimension {
                value,
                ink: theme.muted,
                ground: theme.bg,
                size: SPAN_VALUE_SIZE,
            },
        ),
    )
}

/// The leader that spends this sheet's drafting red: a line from the final
/// datum out to the value measured there, with a filled terminator landing
/// on the point itself.
///
/// The label sits in the header band above the plot, which is empty on the
/// right on every sheet, so the leader is short and can never be crossed by
/// the trace it points at.
fn value_leader(geom: &Geometry, datum: (f32, f32), value: &str, theme: &Theme) -> String {
    let label_x = (datum.0 - 10.0).max(geom.left() + 96.0);
    format!(
        "  {}\n",
        texture::leader(
            datum,
            (label_x, geom.top() - LEADER_RISE),
            value,
            LEADER_SIZE,
            theme.accent,
        )
    )
}

/// A series' own name, on a leader landing on that series' last datum.
///
/// Every multi-series sheet carries these: the pen set sits in one narrow
/// lightness band on purpose, so hue is never the only thing telling two
/// traces apart. `label_y` comes from [`label_heights`], which is what keeps
/// two of them off each other.
fn end_label(geom: &Geometry, datum: (f32, f32), label_y: f32, text: &str, pen: &str) -> String {
    let label_x = (datum.0 - 14.0).max(geom.left() + 40.0);
    format!(
        "  {}\n",
        texture::leader(datum, (label_x, label_y), text, SERIES_LABEL_SIZE, pen)
    )
}

/// Where each line-end label sits, so two of them never land on each other.
///
/// Every label wants to sit [`LABEL_RISE`] above its own line end, in the
/// clear space over a rising trace. When two ends are too close to give both
/// labels that, the pass works bottom-up and lifts the higher one further
/// rather than dropping it onto the trace it belongs to. Two series always
/// collide on the stars-versus-usage sheet, where each trace is normalised
/// to its own maximum and therefore always ends at the very top.
fn label_heights(ends: &[(f32, f32)]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..ends.len()).collect();
    // Bottom-most first, tie-broken by index, so the pass is deterministic
    // whatever order the caller built its series in.
    order.sort_by(|a, b| {
        ends[*b]
            .1
            .partial_cmp(&ends[*a].1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(b))
    });
    let mut out = vec![0.0_f32; ends.len()];
    let mut ceiling = f32::INFINITY;
    for index in order {
        let y = (ends[index].1 - LABEL_RISE).min(ceiling).max(LABEL_FLOOR);
        out[index] = y;
        ceiling = y - LABEL_STACK;
    }
    out
}

/// The title block, in the plot's bottom-right corner with its outer corner
/// cut. It carries only fields the caller already supplies: what was
/// measured, how much of it there is, and the two parameters that decide
/// what the drawing means (its scale and its axis).
fn sheet_block(geom: &Geometry, fields: &[TitleField<'_>], theme: &Theme) -> String {
    let height = texture::title_block_height(fields.len());
    format!(
        "  {}\n",
        texture::title_block(
            geom.right() - TITLE_BLOCK_W,
            geom.baseline() - TITLE_BLOCK_LIFT - height,
            TITLE_BLOCK_W,
            fields,
            theme,
        )
    )
}

/// Gradations for a value axis: each tick and its compact lettering.
fn value_gradations(ticks: &[i32]) -> Vec<(f32, String)> {
    ticks
        .iter()
        .map(|v| (*v as f32, fmt_count(*v as u32)))
        .collect()
}

/// Gradations for the downloads ordinate, worked in `u64`.
///
/// Downloads run into the billions, well past `u32`. Deriving these from a
/// `u32`-clamped scale and then plotting them against the true maximum piles
/// every gradation into the bottom inch of the axis, which is exactly the
/// kind of unreadable notation a drawing is supposed to prevent.
fn download_gradations(max: u64, log: bool) -> Vec<(f32, String)> {
    let max = max.max(1);
    let mut ticks: Vec<u64> = Vec::new();
    if log {
        ticks.push(0);
        ticks.push(1);
        let mut v = 10u64;
        while v < max {
            ticks.push(v);
            v = match v.checked_mul(10) {
                Some(next) => next,
                None => break,
            };
        }
        ticks.push(max);
        ticks.dedup();
    } else {
        // The same "~5 round gradations" rule the star ordinate uses.
        let mut magnitude = 1u64;
        while magnitude.saturating_mul(10) <= max / 4 {
            magnitude = magnitude.saturating_mul(10);
        }
        let step = [1u64, 2, 5, 10]
            .iter()
            .map(|c| c.saturating_mul(magnitude))
            .find(|s| *s > 0 && max / *s <= 5)
            .unwrap_or(magnitude.max(1));
        let mut v = 0u64;
        while v <= max {
            ticks.push(v);
            v = match v.checked_add(step) {
                Some(next) => next,
                None => break,
            };
        }
    }
    ticks
        .iter()
        .map(|v| (*v as f32, fmt_count_u64(*v)))
        .collect()
}

/// Gradations for the time abscissa.
fn time_gradations(ticks: &[f32], axis: TimeAxis) -> Vec<(f32, String)> {
    ticks
        .iter()
        .map(|v| (*v, format_x_tick(*v, axis)))
        .collect()
}

/// The value a span dimension letters: where the series starts and where it
/// ends, in the same lettering the abscissa uses.
fn span_label(first: f32, last: f32, axis: TimeAxis) -> String {
    format!(
        "{} - {}",
        format_x_tick(first, axis),
        format_x_tick(last, axis)
    )
}

fn scale_field(opts: &ChartOpts) -> &'static str {
    if opts.log_y { "LOG" } else { "LINEAR" }
}

fn axis_field(axis: TimeAxis) -> &'static str {
    match axis {
        TimeAxis::Date => "DATE",
        TimeAxis::Timeline => "TIMELINE",
    }
}

/// The reduced-motion rule, emitted only on a sheet that actually moves.
fn reduced_motion_css(animate: bool) -> &'static str {
    if animate {
        "    @media (prefers-reduced-motion: reduce) { .motion { display: none; } }\n"
    } else {
        ""
    }
}

/// Per-point x-values for a cumulative-download series under the given
/// alignment. Mirrors [`x_values`] for `DownloadCumPoint`.
fn download_x_values(series: &[DownloadCumPoint], axis: TimeAxis) -> Vec<f32> {
    match axis {
        TimeAxis::Date => series.iter().map(|p| p.at.timestamp() as f32).collect(),
        TimeAxis::Timeline => {
            let origin = series.first().map(|p| p.at.timestamp()).unwrap_or(0);
            series
                .iter()
                .map(|p| (p.at.timestamp() - origin) as f32)
                .collect()
        }
    }
}

fn build_download_path(
    xs: &[f32],
    series: &[DownloadCumPoint],
    x_at: &impl Fn(f32) -> f32,
    y_at: &impl Fn(f32) -> f32,
) -> String {
    let mut s = String::new();
    for (i, p) in series.iter().enumerate() {
        let x = x_at(xs[i]);
        let y = y_at(p.total as f32);
        if i == 0 {
            s.push_str(&format!("M {x:.1} {y:.1}"));
        } else {
            s.push_str(&format!(" L {x:.1} {y:.1}"));
        }
    }
    s
}

// Shared geometry / scaling helpers

/// Plot-area geometry derived once from the config. The bottom band is
/// reserved for the abscissa's lettering and the footer lockup.
struct Geometry {
    w: f32,
    h: f32,
    pad: f32,
    plot_w: f32,
    plot_h: f32,
}

impl Geometry {
    fn new(cfg: &ChartConfig) -> Self {
        let w = cfg.width as f32;
        let h = cfg.height as f32;
        let pad = cfg.padding as f32;
        let footer = 24.0_f32;
        Self {
            w,
            h,
            pad,
            plot_w: w - pad * 2.0,
            plot_h: h - pad * 2.0 - footer,
        }
    }

    fn left(&self) -> f32 {
        self.pad
    }

    fn right(&self) -> f32 {
        self.pad + self.plot_w
    }

    fn top(&self) -> f32 {
        self.pad
    }

    /// The datum line every trace is measured from: y for a value of zero,
    /// on both the linear and the log scale.
    fn baseline(&self) -> f32 {
        self.pad + self.plot_h
    }
}

/// Per-point x-values for a series under the given alignment.
///   * `Date` — the raw unix timestamp (seconds).
///   * `Timeline` — seconds elapsed since this series' first star, so
///     every series starts at x = 0 and ages are comparable.
fn x_values(series: &[Point], axis: TimeAxis) -> Vec<f32> {
    match axis {
        TimeAxis::Date => series.iter().map(|p| p.at.timestamp() as f32).collect(),
        TimeAxis::Timeline => {
            let origin = series.first().map(|p| p.at.timestamp()).unwrap_or(0);
            series
                .iter()
                .map(|p| (p.at.timestamp() - origin) as f32)
                .collect()
        }
    }
}

fn x_range(xs: &[f32]) -> (f32, f32) {
    let min = xs.iter().copied().fold(f32::INFINITY, f32::min);
    let max = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let min = if min.is_finite() { min } else { 0.0 };
    let max = if max.is_finite() { max } else { 1.0 };
    (min, (max - min).max(1.0))
}

/// Y-axis scaling — linear or log10. Keeps the fraction mapping and the
/// gradation set in one place so every renderer agrees.
struct YScale {
    y_max: u32,
    log: bool,
}

impl YScale {
    fn new(y_max: u32, log: bool) -> Self {
        Self {
            y_max: y_max.max(1),
            log,
        }
    }

    /// Map a value to a 0..=1 fraction of the plot height.
    fn frac(&self, v: f32) -> f32 {
        if self.log {
            // log1p so a value of 0 maps to 0 rather than -inf.
            let denom = (self.y_max as f32 + 1.0).ln();
            if denom <= 0.0 {
                0.0
            } else {
                (v.max(0.0) + 1.0).ln() / denom
            }
        } else {
            v / self.y_max as f32
        }
    }

    /// Integer gradation values (always includes 0 and y_max).
    fn ticks(&self) -> Vec<i32> {
        if self.log {
            log_y_ticks(self.y_max)
        } else {
            nice_y_ticks(self.y_max as f32)
        }
    }
}

fn build_path(
    xs: &[f32],
    series: &[Point],
    x_at: &impl Fn(f32) -> f32,
    y_at: &impl Fn(f32) -> f32,
) -> String {
    let mut s = String::new();
    for (i, p) in series.iter().enumerate() {
        let x = x_at(xs[i]);
        let y = y_at(p.stars as f32);
        if i == 0 {
            s.push_str(&format!("M {x:.1} {y:.1}"));
        } else {
            s.push_str(&format!(" L {x:.1} {y:.1}"));
        }
    }
    s
}

fn approximate_path_length(
    xs: &[f32],
    series: &[Point],
    x_at: &impl Fn(f32) -> f32,
    y_at: &impl Fn(f32) -> f32,
) -> u32 {
    let mut total = 0.0_f32;
    let mut prev: Option<(f32, f32)> = None;
    for (i, p) in series.iter().enumerate() {
        let x = x_at(xs[i]);
        let y = y_at(p.stars as f32);
        if let Some((px, py)) = prev {
            let dx = x - px;
            let dy = y - py;
            total += (dx * dx + dy * dy).sqrt();
        }
        prev = Some((x, y));
    }
    (total.ceil() as u32).max(1)
}

fn nice_y_ticks(y_max: f32) -> Vec<i32> {
    if y_max <= 0.0 {
        return vec![0];
    }
    // Pick a step that yields ~5 gradations at "nice" round values.
    let raw_step = y_max / 4.0;
    let mag = 10f32.powf(raw_step.log10().floor());
    let candidates = [1.0, 2.0, 5.0, 10.0];
    let step = candidates
        .iter()
        .map(|c| c * mag)
        .find(|&s| (y_max / s) <= 5.0)
        .unwrap_or(mag);
    let mut out = Vec::new();
    let mut v = 0.0_f32;
    while v <= y_max + 0.5 {
        out.push(v.round() as i32);
        v += step;
    }
    out
}

/// Power-of-ten gradations for the log ordinate: 0, 1, 10, 100, … up to
/// y_max.
fn log_y_ticks(y_max: u32) -> Vec<i32> {
    let mut out = vec![0, 1];
    let mut v = 10i64;
    while (v as u32) < y_max {
        out.push(v as i32);
        v *= 10;
    }
    out.push(y_max as i32);
    out.dedup();
    out
}

/// Five evenly-spaced x-axis values across the time domain.
///
/// Using time values instead of data indices is important: a repo may earn
/// most of its stars in one launch-week cluster, and index-based gradations
/// would then overlap at the sheet's right edge.
fn nice_x_ticks(min: f32, max: f32) -> Vec<f32> {
    if !min.is_finite() || !max.is_finite() || max <= min {
        return Vec::new();
    }
    const COUNT: usize = 5;
    let span = max - min;
    // A sub-pixel temporal range cannot produce useful labels.
    if span <= f32::EPSILON {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        out.push(min + span * i as f32 / (COUNT - 1) as f32);
    }
    out
}

fn format_x_tick(value: f32, axis: TimeAxis) -> String {
    match axis {
        TimeAxis::Date => DateTime::<Utc>::from_timestamp(value.round() as i64, 0)
            .map(format_tick_date)
            .unwrap_or_default(),
        TimeAxis::Timeline => format_tick_days(value),
    }
}

fn format_tick_date(t: DateTime<Utc>) -> String {
    format!(
        "{} {}",
        match t.month() {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            _ => "Dec",
        },
        t.year()
    )
}

/// Timeline-mode x label: seconds-since-origin → a "day N" / "year N"
/// style age. Keeps labels short on the shared abscissa.
fn format_tick_days(secs: f32) -> String {
    let days = (secs / 86_400.0).round() as i64;
    if days >= 365 {
        let years = days as f32 / 365.0;
        format!("{years:.1}y")
    } else {
        format!("{days}d")
    }
}

/// Compact integer formatting for gradations and measured values:
/// 1234 → "1.2k", 1_500_000 → "1.5M". Deterministic.
fn fmt_count(n: u32) -> String {
    fmt_count_u64(n as u64)
}

/// `u64` variant for the downloads ordinate, which runs into the billions:
/// 1234 → "1.2k", 1_500_000 → "1.5M", 2_000_000_000 → "2.0B".
fn fmt_count_u64(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn empty_svg(cfg: &ChartConfig, theme: &Theme) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">
  <style><![CDATA[
    .footer-link {{ fill: {muted}; font: 600 11px {SANS}; text-decoration: none; letter-spacing: 0.02em; }}
  ]]></style>
  <text x="{cx}" y="{cy}" text-anchor="middle" dominant-baseline="central" fill="{ink3}"
        font-family="{SANS}" font-size="14">No star history available</text>
{footer}
</svg>"##,
        w = cfg.width,
        h = cfg.height,
        cx = cfg.width / 2,
        cy = cfg.height / 2,
        muted = theme.muted,
        ink3 = theme.ink_3,
        footer = brand::footer_lockup(
            cfg.width as f32 - cfg.padding as f32,
            cfg.height as f32 - 8.0,
            theme,
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};
    use chrono::TimeZone;

    fn at(secs: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(secs, 0).unwrap()
    }

    fn animated_opts() -> ChartOpts {
        ChartOpts {
            animate: true,
            ..ChartOpts::default()
        }
    }

    /// Nothing a drawing forbids may appear in a rendered sheet. Checked on
    /// every renderer, in both prints, so a gradient or a pattern cannot
    /// creep back in through one code path.
    fn assert_is_a_drawing(svg: &str) {
        for banned in [
            "linearGradient",
            "radialGradient",
            "<pattern",
            "<mask",
            "url(#",
            "filter=",
            "feGaussianBlur",
            "opacity=",
            "box-shadow",
            "var(--",
            "rx=",
            "ry=",
            "gd-star-base",
            "gd-wave-fill",
            "gd-pixel",
            "data-gitdebt-texture",
        ] {
            assert!(!svg.contains(banned), "{banned} survived in the drawing");
        }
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
    fn downsample_noop_when_small() {
        let s = cumulative_series(&[at(1), at(2), at(3)]);
        assert_eq!(downsample(&s, 400).len(), 3);
    }

    #[test]
    fn renderer_bounds_large_paths_and_preserves_the_exact_total() {
        let arrivals: Vec<_> = (0..100_000).map(at).collect();
        let series = cumulative_series(&arrivals);
        let bounded = bounded_render_series(&series);
        assert_eq!(bounded.len(), MAX_RENDER_POINTS);
        assert_eq!(bounded.first().unwrap().stars, 1);
        assert_eq!(bounded.last().unwrap().stars, 100_000);

        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &LIGHT,
            &ChartOpts::default(),
        );
        // The measured value rides the leader on the final datum.
        assert!(svg.contains("100.0k stars"));
        assert!(svg.len() < 150_000, "bounded chart was {} bytes", svg.len());
    }

    #[test]
    fn x_ticks_are_evenly_spaced_in_time_not_by_star_index() {
        let ticks = nice_x_ticks(0.0, 100.0);
        assert_eq!(ticks, vec![0.0, 25.0, 50.0, 75.0, 100.0]);

        // Degenerate one-point domains intentionally render no date labels
        // instead of stacking several identical labels on one coordinate.
        assert!(nice_x_ticks(42.0, 42.0).is_empty());
    }

    #[test]
    fn render_svg_handles_empty_series() {
        let svg = render_svg(
            &[],
            &ChartConfig::default(),
            &crate::theme::LIGHT,
            &ChartOpts::default(),
        );
        assert!(svg.contains("No star history available"));
        assert!(svg.contains("data-gitdebt-logo=\"true\""));
        assert!(svg.starts_with("<svg"));
    }

    /// The sheet is graphite on paper: the trace is the theme's ink, and the
    /// one measured value on it is the only drafting red anywhere.
    #[test]
    fn the_trace_is_graphite_and_only_the_measured_value_is_red() {
        let arrivals: Vec<_> = (0..10).map(|i| at(i * 86_400)).collect();
        let series = cumulative_series(&arrivals);
        let svg = render_svg(
            &series,
            &ChartConfig {
                repo: "owner/repo".into(),
                ..ChartConfig::default()
            },
            &crate::theme::LIGHT,
            &animated_opts(),
        );
        assert!(svg.contains(&format!("stroke=\"{}\"", LIGHT.fg)));
        assert_eq!(LIGHT.fg, "#111417");
        // Drafting red appears only on the leader: its line, its terminator
        // and its lettering. Nothing else on the sheet is signal.
        assert_eq!(svg.matches(LIGHT.accent).count(), 3);
        // Exactly one trace → exactly one <animate>.
        assert_eq!(svg.matches("<animate ").count(), 1);
        assert!(svg.contains(r#"dur="0.22s""#));
        assert!(svg.contains(r#"keySplines="0.23 1 0.32 1""#));
        assert!(svg.contains("prefers-reduced-motion: reduce"));
        assert!(svg.contains("owner/repo"));
        assert!(svg.contains("stars"));
        assert!(svg.contains("gitdebt.com"));
        assert!(svg.contains("data-gitdebt-logo=\"true\""));
        // No detection language anywhere.
        assert!(!svg.contains("suspicious"));
        assert!(!svg.contains("fake"));
        assert_is_a_drawing(&svg);
    }

    /// The notation is what makes this a drawing rather than a chart with a
    /// theme: a baseline, extension ticks that stand clear of their datums,
    /// a dimension cut for its own value, a leader, and a title block.
    #[test]
    fn the_sheet_carries_its_notation() {
        let series = cumulative_series(&(0..40).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let cfg = ChartConfig {
            repo: "owner/repo".into(),
            ..ChartConfig::default()
        };
        let svg = render_svg(&series, &cfg, &LIGHT, &ChartOpts::default());
        let geom = Geometry::new(&cfg);

        // The baseline runs the full plot width at y = baseline().
        assert!(svg.contains(&format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"",
            geom.left(),
            geom.baseline(),
            geom.right(),
            geom.baseline()
        )));
        // The span dimension is cut for its lettering, not boxed behind it.
        assert!(svg.contains("paint-order=\"stroke\""));
        assert!(svg.contains(&format!("stroke=\"{}\"", LIGHT.bg)));
        // The dimension carries the time range in the sheet's own lettering.
        assert!(svg.contains("Jan 1970 - Feb 1970"));
        // A title block, with its one chamfered corner and its fields.
        assert!(svg.contains(">METRIC<") && svg.contains(">TOTAL<"));
        assert!(svg.contains(">SCALE<") && svg.contains(">AXIS<"));
        assert!(svg.contains(">LINEAR<") && svg.contains(">DATE<"));
        assert!(svg.contains(&format!("letter-spacing=\"{}\"", texture::LABEL_TRACKING)));
        // Three line weights and no others.
        for width in [
            texture::W_CONSTRUCTION,
            texture::W_OBJECT,
            texture::W_EMPHASIS,
        ] {
            assert!(svg.contains(&format!("stroke-width=\"{width}\"")));
        }
        assert!(!svg.contains("stroke-width=\"2.5\""));
        assert!(!svg.contains("stroke-width=\"8\""));
        assert_is_a_drawing(&svg);
    }

    /// Extension ticks stand clear of the datum they measure, and the span's
    /// terminators land exactly on it.
    #[test]
    fn extension_ticks_stand_clear_of_the_baseline() {
        let series = cumulative_series(&(0..30).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let cfg = ChartConfig::default();
        let geom = Geometry::new(&cfg);
        let svg = render_svg(&series, &cfg, &LIGHT, &ChartOpts::default());
        let baseline = geom.baseline();
        // A tick springs from baseline + TICK_CLEARANCE, never from the
        // baseline itself.
        assert!(svg.contains(&format!("y1=\"{:.2}\"", baseline + texture::TICK_CLEARANCE)));
        assert!(svg.contains(&format!(
            "y2=\"{:.2}\"",
            baseline + texture::TICK_CLEARANCE + SPAN_TICK
        )));
        // The dimension line sits between the two ticks' ends.
        assert!(svg.contains(&format!("y1=\"{:.2}\" x2=", baseline + SPAN_DROP)));
    }

    /// The GIF encoder's frames are the same sheet re-plotting itself: only
    /// the trace's own dash offset moves, and every frame is otherwise the
    /// completed drawing. Frame 1 is deliberately still a drawing, not a
    /// half-erased one.
    #[test]
    fn plot_frames_move_only_the_trace_and_the_default_never_moves() {
        let arrivals: Vec<_> = (0..24).map(|i| at(i * 86_400)).collect();
        let series = cumulative_series(&arrivals);
        let cfg = ChartConfig {
            repo: "owner/repo".into(),
            ..ChartConfig::default()
        };
        let opts = ChartOpts::default();
        let start = render_svg_frame(&series, &cfg, &DARK, &opts, 0.0);
        let middle = render_svg_frame(&series, &cfg, &DARK, &opts, 0.5);
        let end = render_svg_frame(&series, &cfg, &DARK, &opts, 1.0);
        assert_ne!(start, middle, "the trace has to actually re-plot");
        assert_ne!(middle, end);
        assert_eq!(end, render_svg_frame(&series, &cfg, &DARK, &opts, 1.0));
        // A frame is a still: never SMIL, whatever the progress.
        for frame in [&start, &middle, &end] {
            assert!(!frame.contains("<animate"));
            assert_is_a_drawing(frame);
        }
        // The completed frame is byte-identical to the default sheet apart
        // from nothing at all: progress 1 IS the default sheet.
        assert_eq!(end, render_svg(&series, &cfg, &DARK, &opts));
        // Progress is clamped, so a caller cannot drive the offset negative.
        assert_eq!(render_svg_frame(&series, &cfg, &DARK, &opts, 4.0), end);
        assert_eq!(render_svg_frame(&series, &cfg, &DARK, &opts, -1.0), start);
    }

    #[test]
    fn render_svg_static_frame_is_full_line_not_blank() {
        // The static (SMIL-stripped) frame MUST show the fully-drawn trace:
        // the trace <path> carries `stroke-dashoffset="0"` (end state), never
        // `stroke-dashoffset="{dash}"` (start state, trace hidden). A consumer
        // that ignores the <animate> would otherwise render blank.
        let arrivals: Vec<_> = (0..12).map(|i| at(i * 86_400)).collect();
        let series = cumulative_series(&arrivals);
        let svg = render_svg(
            &series,
            &ChartConfig {
                repo: "owner/repo".into(),
                ..ChartConfig::default()
            },
            &crate::theme::LIGHT,
            &animated_opts(),
        );
        // The drawable trace's static offset must be exactly 0.
        assert!(
            svg.contains(r#"stroke-dashoffset="0""#),
            "trace path must bake the end-state offset (0 = fully drawn)"
        );
        // The animate still starts hidden (from={dash}) and freezes drawn.
        assert!(svg.contains(r#"from="#) && svg.contains(r#"to="0""#));
        assert!(svg.contains(r#"fill="freeze""#));
        // Guard the exact bug: the path element itself must NOT statically
        // offset by the dash length (which would hide the whole trace).
        // Derive the dash and assert it isn't used as the static dashoffset.
        let xs = x_values(&series, TimeAxis::Date);
        let geom = Geometry::new(&ChartConfig {
            repo: "owner/repo".into(),
            ..ChartConfig::default()
        });
        let y_max = series.last().unwrap().stars.max(1);
        let yscale = YScale::new(y_max, false);
        let (x_min, x_span) = x_range(&xs);
        let x_at = |x: f32| geom.pad + ((x - x_min) / x_span) * geom.plot_w;
        let y_at = |v: f32| geom.pad + geom.plot_h - yscale.frac(v) * geom.plot_h;
        let dash = approximate_path_length(&xs, &series, &x_at, &y_at);
        assert!(dash > 1, "sanity: a real trace has non-trivial length");
        assert!(
            !svg.contains(&format!(r#"stroke-dashoffset="{dash}""#)),
            "static dashoffset must be 0, not the dash length (blank-frame bug)"
        );
    }

    #[test]
    fn render_svg_is_static_by_default_and_leaves_the_canvas_transparent() {
        let series = cumulative_series(&[at(1), at(2)]);
        let light = render_svg(
            &series,
            &ChartConfig::default(),
            &LIGHT,
            &ChartOpts::default(),
        );
        let dark = render_svg(
            &series,
            &ChartConfig::default(),
            &DARK,
            &ChartOpts::default(),
        );
        assert!(!light.contains("<animate"));
        assert!(!dark.contains("<animate"));
        // Neither print paints its sheet: the drawing has to sit on whatever
        // README background the reader has, which the baked-per-theme
        // `<picture>` embed already guarantees is the matching one. The one
        // filled surface is the title block, which is the system's single
        // step of tone and never the full canvas.
        assert!(!light.contains(&format!("fill=\"{}\"", LIGHT.bg)));
        assert!(!dark.contains(&format!("fill=\"{}\"", DARK.bg)));
        assert!(!light.contains("data-gitdebt-canvas"));
        assert!(light.contains(r#"stroke-dashoffset="0""#));
        assert!(dark.contains(r#"stroke-dashoffset="0""#));
        assert_is_a_drawing(&light);
        assert_is_a_drawing(&dark);
    }

    /// The product-level proof: transparency survives all the way to the
    /// bytes a README actually loads, not just to the SVG markup.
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
    fn render_multi_svg_static_no_animate_and_deterministic() {
        let a = cumulative_series(&(0..15).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let b = cumulative_series(&(0..8).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let series = vec![("o/a".to_string(), a), ("o/b".to_string(), b)];
        let svg1 = render_multi_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::LIGHT,
            &ChartOpts::default(),
        );
        let svg2 = render_multi_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::LIGHT,
            &ChartOpts::default(),
        );
        // Embeds MUST be static — motion is opt-in, never a default.
        assert!(!svg1.contains("<animate"));
        // Same input → same bytes.
        assert_eq!(svg1, svg2);
        // Every series is labelled at its own line end.
        assert!(svg1.contains("o/a"));
        assert!(svg1.contains("o/b"));
        assert!(svg1.contains("data-gitdebt-logo=\"true\""));
        assert_is_a_drawing(&svg1);
    }

    /// Pens are claimed by slug, so a series keeps one ink across renders and
    /// across both prints — and no category can ever claim drafting red.
    #[test]
    fn render_multi_svg_pens_per_theme_and_never_the_signal() {
        let a = cumulative_series(&[at(1), at(2), at(3)]);
        let b = cumulative_series(&[at(1), at(2)]);
        let series = vec![("o/a".to_string(), a), ("o/b".to_string(), b)];
        let light = render_multi_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::LIGHT,
            &ChartOpts::default(),
        );
        assert!(light.contains("#6a588a"));
        assert!(light.contains("#1e7777"));
        assert!(!light.contains(LIGHT.accent), "no category is drafting red");
        let dark = render_multi_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::DARK,
            &ChartOpts::default(),
        );
        assert!(dark.contains("#a88fd6"));
        assert!(dark.contains("#5db5b5"));
        assert!(!dark.contains(DARK.accent));
    }

    #[test]
    fn animated_multi_svg_reveals_every_trace_without_hiding_data() {
        let a = cumulative_series(&[at(1), at(2), at(3)]);
        let b = cumulative_series(&[at(1), at(2)]);
        let series = vec![("o/a".to_string(), a), ("o/b".to_string(), b)];
        let svg = render_multi_svg(&series, &ChartConfig::default(), &DARK, &animated_opts());
        // One reveal per trace, and every trace bakes its end state.
        assert_eq!(svg.matches("<animate ").count(), 2);
        assert_eq!(svg.matches(r#"stroke-dashoffset="0""#).count(), 2);
        assert!(svg.contains("#a88fd6"));
        assert!(svg.contains("#5db5b5"));
        assert!(svg.contains("prefers-reduced-motion: reduce"));
        assert!(!svg.contains("animateTransform"));
        assert_is_a_drawing(&svg);
    }

    fn cum_dl(days_vals: &[(i64, u64)]) -> Vec<DownloadCumPoint> {
        days_vals
            .iter()
            .map(|(d, v)| DownloadCumPoint {
                at: at(d * 86_400),
                total: *v,
            })
            .collect()
    }

    #[test]
    fn overlay_dual_axis_static_and_deterministic() {
        let stars = cumulative_series(&(0..20).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let dl = cum_dl(&[(0, 100), (5, 5_000), (10, 50_000), (19, 2_000_000)]);
        let cfg = ChartConfig::default();
        let overlay = OverlayConfig {
            repo: "o/r".into(),
            downloads_label: Some("npm downloads".into()),
        };
        let a = render_overlay_svg(&stars, &dl, &cfg, &overlay, &LIGHT, &ChartOpts::default());
        let b = render_overlay_svg(&stars, &dl, &cfg, &overlay, &LIGHT, &ChartOpts::default());
        // Embeddable → no SMIL.
        assert!(!a.contains("<animate"));
        // Deterministic.
        assert_eq!(a, b);
        // Both series pens are present, and neither is drafting red.
        assert!(a.contains("#1e7777"));
        assert!(a.contains("#282c2f"));
        assert!(!a.contains(LIGHT.accent));
        // Both traces are labelled at their own line ends.
        assert!(a.contains("stars"));
        assert!(a.contains("npm downloads"));
        // The downloads ordinate letters into the millions.
        assert!(a.contains("2.0M"));
        assert!(a.contains("data-gitdebt-logo=\"true\""));
        assert_is_a_drawing(&a);
        // The downloads trace is the only dashed line on the sheet.
        assert_eq!(a.matches("stroke-dasharray").count(), 1);
    }

    #[test]
    fn overlay_stars_only_shows_note() {
        let stars = cumulative_series(&(0..10).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let svg = render_overlay_svg(
            &stars,
            &[],
            &ChartConfig::default(),
            &OverlayConfig {
                repo: "o/r".into(),
                downloads_label: None,
            },
            &LIGHT,
            &ChartOpts::default(),
        );
        assert!(svg.contains("no package downloads found"));
        // The stars trace keeps its own pen whether or not a registry
        // answered, because the pen is claimed by role, not by list index.
        assert!(svg.contains("#1e7777"));
        assert!(!svg.contains("stroke-dasharray"));
        assert!(svg.starts_with("<svg"));
    }

    #[test]
    fn overlay_dark_theme_bakes_dark_pens() {
        let stars = cumulative_series(&[at(1), at(2), at(3)]);
        let dl = cum_dl(&[(0, 10), (1, 20), (2, 30)]);
        let svg = render_overlay_svg(
            &stars,
            &dl,
            &ChartConfig::default(),
            &OverlayConfig {
                repo: "o/r".into(),
                downloads_label: Some("crates downloads".into()),
            },
            &DARK,
            &ChartOpts::default(),
        );
        assert!(svg.contains("#5db5b5")); // dark stars pen
        assert!(svg.contains("#d5d8da")); // dark downloads pen
        assert_is_a_drawing(&svg);
    }

    /// The downloads ordinate is worked in `u64`. Deriving its gradations
    /// from a `u32`-clamped scale and then plotting them against the true
    /// maximum piled every one of them into the bottom inch of the axis.
    #[test]
    fn the_downloads_ordinate_spreads_past_u32() {
        let max = 24_300_000_000_u64; // well past u32::MAX
        let gradations = download_gradations(max, false);
        assert!(gradations.len() >= 4 && gradations.len() <= 7);
        assert_eq!(gradations.first().unwrap().1, "0");
        // The gradations reach the measured maximum instead of stopping at a
        // twentieth of it, and they are evenly spread.
        let top = gradations.last().unwrap().0;
        assert!(
            top >= max as f32 * 0.8,
            "top gradation {top} nowhere near {max}"
        );
        for pair in gradations.windows(2) {
            assert!(pair[1].0 > pair[0].0);
        }
        assert!(gradations.iter().any(|(_, label)| label.ends_with('B')));

        // The log ordinate walks powers of ten and finishes on the maximum.
        let log = download_gradations(max, true);
        assert_eq!(log.first().unwrap().1, "0");
        assert_eq!(log.last().unwrap().0, max as f32);
        // Neither form can loop forever or overflow on an absurd maximum.
        assert!(!download_gradations(u64::MAX, true).is_empty());
        assert!(!download_gradations(u64::MAX, false).is_empty());
        assert_eq!(download_gradations(0, false).first().unwrap().1, "0");
    }

    /// Two line-end labels never sit on each other, and a stack of them
    /// never climbs off the top of the sheet.
    #[test]
    fn line_end_labels_stack_instead_of_colliding() {
        // The stars-versus-usage case: both traces are normalised to their
        // own maximum, so both always end at the very top.
        let tied = label_heights(&[(1144.0, 56.0), (1144.0, 56.0)]);
        assert!((tied[0] - tied[1]).abs() >= LABEL_STACK - 0.01);
        assert!(tied.iter().all(|y| *y >= LABEL_FLOOR));

        // Well-separated ends each keep their own natural rise.
        let apart = label_heights(&[(0.0, 100.0), (0.0, 300.0), (0.0, 500.0)]);
        assert_eq!(
            apart,
            vec![100.0 - LABEL_RISE, 300.0 - LABEL_RISE, 500.0 - LABEL_RISE]
        );

        // The pass does not depend on the caller's ordering.
        let one_way = label_heights(&[(0.0, 200.0), (0.0, 208.0), (0.0, 500.0)]);
        let other_way = label_heights(&[(0.0, 500.0), (0.0, 208.0), (0.0, 200.0)]);
        assert_eq!(one_way[0], other_way[2]);
        assert_eq!(one_way[1], other_way[1]);
        assert_eq!(one_way[2], other_way[0]);
        assert!(label_heights(&[]).is_empty());
    }

    /// The span dimension letters both ends of the plotted range, so the
    /// abscissa letters neither — printing either twice would answer one
    /// question twice, and the last would sit hard against the sheet edge.
    #[test]
    fn the_abscissa_letters_only_its_interior_gradations() {
        let series = cumulative_series(
            &(0..600)
                .map(|i| at(1_650_000_000 + i * 86_400))
                .collect::<Vec<_>>(),
        );
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &LIGHT,
            &ChartOpts::default(),
        );
        let ticks = nice_x_ticks(
            series.first().unwrap().at.timestamp() as f32,
            series.last().unwrap().at.timestamp() as f32,
        );
        let first = format_x_tick(ticks[0], TimeAxis::Date);
        let last = format_x_tick(*ticks.last().unwrap(), TimeAxis::Date);
        // Each end appears exactly once on the sheet: inside the dimension.
        assert_eq!(svg.matches(&first).count(), 1);
        assert_eq!(svg.matches(&last).count(), 1);
        assert!(svg.contains(&format!("{first} - {last}")));
        // The three interior gradations are lettered under the baseline.
        for interior in &ticks[1..ticks.len() - 1] {
            let label = format_x_tick(*interior, TimeAxis::Date);
            assert!(svg.contains(&format!(">{label}<")), "{label} missing");
        }
    }

    #[test]
    fn fmt_count_u64_billions() {
        assert_eq!(fmt_count_u64(0), "0");
        assert_eq!(fmt_count_u64(999), "999");
        assert_eq!(fmt_count_u64(12_345), "12.3k");
        assert_eq!(fmt_count_u64(1_500_000), "1.5M");
        assert_eq!(fmt_count_u64(13_000_000_000), "13.0B");
    }

    #[test]
    fn timeline_alignment_shifts_x_origin() {
        // Two repos with stars at very different absolute dates but the
        // same shape. In timeline mode both start at day 0, so their
        // first-point x must coincide; in date mode they must not.
        let early = cumulative_series(&[at(0), at(86_400), at(2 * 86_400)]);
        let late = cumulative_series(&[at(100 * 86_400), at(101 * 86_400), at(102 * 86_400)]);
        let date_xs_early = x_values(&early, TimeAxis::Date);
        let date_xs_late = x_values(&late, TimeAxis::Date);
        assert_ne!(date_xs_early[0], date_xs_late[0]);

        let tl_xs_early = x_values(&early, TimeAxis::Timeline);
        let tl_xs_late = x_values(&late, TimeAxis::Timeline);
        assert_eq!(tl_xs_early[0], 0.0);
        assert_eq!(tl_xs_late[0], 0.0);
        // And the relative shape is preserved.
        assert_eq!(tl_xs_early, tl_xs_late);
    }

    /// Timeline mode letters ages, and the title block says which axis the
    /// sheet was drawn against so the reader is never guessing.
    #[test]
    fn timeline_sheets_declare_their_axis_and_scale() {
        let series = cumulative_series(&(0..400).map(|i| at(i * 86_400)).collect::<Vec<_>>());
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &LIGHT,
            &ChartOpts {
                axis: TimeAxis::Timeline,
                log_y: true,
                animate: false,
            },
        );
        assert!(svg.contains(">TIMELINE<") && svg.contains(">LOG<"));
        assert!(svg.contains("0d - 1.1y"));
        assert_is_a_drawing(&svg);
    }

    #[test]
    fn log_axis_renders_without_panicking() {
        let series = cumulative_series(&(0..50).map(|i| at(i * 3600)).collect::<Vec<_>>());
        let svg = render_svg(
            &series,
            &ChartConfig::default(),
            &crate::theme::LIGHT,
            &ChartOpts {
                axis: TimeAxis::Date,
                log_y: true,
                animate: false,
            },
        );
        assert!(svg.starts_with("<svg"));
    }

    /// A one-point series has no span to dimension and no room for a leader
    /// label to its left. Neither may render broken notation.
    #[test]
    fn a_single_datum_dimensions_nothing_and_stays_on_the_sheet() {
        let series = cumulative_series(&[at(1_700_000_000)]);
        let cfg = ChartConfig::default();
        let svg = render_svg(&series, &cfg, &LIGHT, &ChartOpts::default());
        let geom = Geometry::new(&cfg);
        // No span dimension: two terminators and a value in zero pixels
        // would measure nothing.
        assert!(!svg.contains("paint-order=\"stroke\""));
        // The leader's label stays inside the sheet rather than running off
        // the left edge.
        assert!(svg.contains(&format!("x=\"{:.2}\"", geom.left() + 96.0 + 4.0)));
        assert!(!svg.contains("NaN"));
        assert_is_a_drawing(&svg);
    }

    /// Two series with one overtake: `o/early` starts first and leads,
    /// `o/late` starts on day 40, climbs four times as fast and passes it
    /// between day 53 and day 54.
    fn race_pair() -> Vec<(String, Vec<Point>)> {
        let day = 86_400;
        let early = (0..=100)
            .map(|d| Point {
                at: at(d * day),
                stars: 10 * d as u32 + 5,
            })
            .collect();
        let late = (40..=100)
            .map(|d| Point {
                at: at(d * day),
                stars: 40 * (d as u32 - 40) + 1,
            })
            .collect();
        vec![("o/early".to_string(), early), ("o/late".to_string(), late)]
    }

    fn values<'h>(heads: &'h [Head<'h>]) -> Vec<(&'h str, u32)> {
        heads
            .iter()
            .map(|head| (head.trace.slug, head.value))
            .collect()
    }

    #[test]
    fn a_cut_finds_the_segment_and_how_far_along_it() {
        let xs = [0.0, 10.0, 20.0, 30.0];
        let cut = |index, fraction| Some(Cut { index, fraction });
        assert_eq!(cut_at(&xs, -1.0), None, "before the first point");
        assert_eq!(cut_at(&xs, 0.0), cut(0, 0.0));
        assert_eq!(cut_at(&xs, 5.0), cut(0, 0.5));
        assert_eq!(cut_at(&xs, 10.0), cut(1, 0.0));
        assert_eq!(cut_at(&xs, 25.0), cut(2, 0.5));
        assert_eq!(cut_at(&xs, 30.0), cut(3, 0.0), "the last point");
        assert_eq!(cut_at(&xs, 99.0), cut(3, 0.0), "past the end stays there");
        assert_eq!(cut_at(&xs, f32::NAN), None);
        assert_eq!(cut_at(&[], 1.0), None);
        // Two readings at one instant: the later one stands.
        assert_eq!(cut_at(&[0.0, 10.0, 10.0, 20.0], 10.0), cut(2, 0.0));
        assert_eq!(
            value_at(
                &[100.0, 200.0, 400.0],
                Cut {
                    index: 1,
                    fraction: 0.25
                }
            ),
            250.0
        );
        assert_eq!(
            value_at(
                &[100.0, 200.0],
                Cut {
                    index: 1,
                    fraction: 0.0
                }
            ),
            200.0
        );
    }

    /// Every series is cut at one playhead: each head stands on the same
    /// station, its count is the reading there, and a series whose first
    /// star the playhead has not reached is not on the sheet yet.
    #[test]
    fn a_race_frame_cuts_every_series_at_one_playhead() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        let opts = ChartOpts::default();
        let sheet = MultiSheet::new(&pair, &cfg, &LIGHT, &opts).unwrap();

        let early_on = sheet.heads(0.3);
        assert_eq!(values(&early_on), vec![("o/early", 305)]);
        let station = sheet.x_at(sheet.x_min + 0.3 * sheet.x_span);
        assert!((early_on[0].at.0 - station).abs() < 0.01);
        assert!(early_on[0].moving);

        // Halfway through a day the count is read between the two days.
        let later = sheet.heads(0.705);
        assert_eq!(values(&later), vec![("o/early", 710), ("o/late", 1221)]);
        let station = sheet.x_at(sheet.x_min + 0.705 * sheet.x_span);
        for head in &later {
            assert!((head.at.0 - station).abs() < 0.01, "{}", head.trace.slug);
            assert!(
                head.path
                    .ends_with(&format!("L {:.1} {:.1}", head.at.0, head.at.1))
            );
            assert!(
                head.trace
                    .path
                    .starts_with(head.path.split(" L").next().unwrap())
            );
        }

        // The finish is the latest reading, and no pen is left moving.
        let done = sheet.heads(1.0);
        assert_eq!(values(&done), vec![("o/early", 1005), ("o/late", 2401)]);
        assert!(done.iter().all(|head| !head.moving));
        assert!(done.iter().all(|head| head.path == head.trace.path));
    }

    /// On the timeline axis the playhead is an age, so every series starts
    /// together and a younger series finishes, and rests, before an older one.
    #[test]
    fn a_timeline_race_runs_every_series_from_its_own_first_star() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        let opts = ChartOpts {
            axis: TimeAxis::Timeline,
            ..ChartOpts::default()
        };
        let sheet = MultiSheet::new(&pair, &cfg, &LIGHT, &opts).unwrap();
        assert_eq!(
            values(&sheet.heads(0.0)),
            vec![("o/early", 5), ("o/late", 1)]
        );
        assert_eq!(
            values(&sheet.heads(0.5)),
            vec![("o/early", 505), ("o/late", 2001)]
        );
        let late_done = sheet.heads(0.8);
        assert_eq!(values(&late_done), vec![("o/early", 805), ("o/late", 2401)]);
        assert!(late_done[0].moving && !late_done[1].moving);
    }

    /// The labels ride the heads in the order of the lines: when one line
    /// overtakes another, their names change places.
    #[test]
    fn line_end_labels_change_places_when_a_line_overtakes() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        let opts = ChartOpts::default();
        let sheet = MultiSheet::new(&pair, &cfg, &LIGHT, &opts).unwrap();
        let label_y = |progress: f32| -> Vec<f32> {
            let heads = sheet.heads(progress);
            sheet.labels(&heads).into_iter().map(|(_, y)| y).collect()
        };
        // Day 50: early 505 leads late 401, so its name stands higher.
        let before = label_y(0.5);
        assert!(before[0] < before[1], "{before:?}");
        // Day 60: late 801 has passed early 605.
        let after = label_y(0.6);
        assert!(after[1] < after[0], "{after:?}");
        // However close the two lines run, the names never sit on each other.
        for progress in (40..=100).map(|p| p as f32 / 100.0) {
            let ys = label_y(progress);
            if let [a, b] = ys[..] {
                assert!((a - b).abs() >= LABEL_STACK - 0.01, "{progress}: {ys:?}");
            }
        }
    }

    /// The race is drawn on the drawing it ends as.
    #[test]
    fn the_finished_race_frame_is_the_static_overlay() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        for theme in [&LIGHT, &DARK] {
            for (axis, log_y) in [(TimeAxis::Date, false), (TimeAxis::Timeline, true)] {
                let opts = ChartOpts {
                    axis,
                    log_y,
                    animate: false,
                };
                let frames =
                    render_multi_race(&pair, &cfg, theme, &opts, &[1.0, 0.5, 0.0]).unwrap();
                assert_eq!(frames[0], render_multi_svg(&pair, &cfg, theme, &opts));
                assert_ne!(frames[1], frames[0]);
                assert_ne!(frames[2], frames[1]);
                for frame in &frames {
                    assert_is_a_drawing(frame);
                }
            }
        }
        assert!(render_multi_race(&[], &cfg, &LIGHT, &ChartOpts::default(), &[0.5]).is_none());
    }

    /// A race frame names every series with the count it has reached, puts a
    /// pen on each moving head, and states the playhead in drafting red. The
    /// finished sheet keeps the names and counts and spends no red at all.
    #[test]
    fn a_race_frame_letters_counts_pens_and_its_station() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        let opts = ChartOpts::default();
        let frames = render_multi_race(&pair, &cfg, &LIGHT, &opts, &[0.7, 1.0]).unwrap();
        let (racing, finished) = (&frames[0], &frames[1]);
        assert!(racing.contains(">o/early</tspan>") && racing.contains("> 705</tspan>"));
        assert!(racing.contains(">o/late</tspan>") && racing.contains("> 1.2k</tspan>"));
        assert_eq!(racing.matches(&format!("r=\"{PEN_RING}\"")).count(), 2);
        assert!(
            racing.contains(">Mar 1970</text>"),
            "the station is the playhead's date"
        );
        assert!(racing.contains(LIGHT.accent));
        assert!(
            !racing.contains("Jan 1970 - Apr 1970"),
            "the span gives way to the station"
        );

        assert!(finished.contains("> 1.0k</tspan>") && finished.contains("> 2.4k</tspan>"));
        assert!(
            !finished.contains(&format!("r=\"{PEN_RING}\"")),
            "no pen at rest"
        );
        assert!(!finished.contains(LIGHT.accent));
        assert!(finished.contains("Jan 1970 - Apr 1970"));
    }

    /// The 100, 1k, 10k, 100k and 1M crossings are marked on the finished
    /// sheet, and in a race each appears once the playhead has passed it.
    #[test]
    fn milestones_are_marked_as_the_pen_passes_them() {
        let pair = race_pair();
        let cfg = ChartConfig::default();
        let opts = ChartOpts::default();
        let sheet = MultiSheet::new(&pair, &cfg, &LIGHT, &opts).unwrap();
        let labels: Vec<(&str, &str)> = sheet
            .milestones
            .iter()
            .map(|mark| (sheet.traces[mark.trace].slug, mark.label))
            .collect();
        // Early's 1k is its very last reading, which its name already states.
        assert_eq!(
            labels,
            vec![("o/early", "100"), ("o/late", "100"), ("o/late", "1k")]
        );
        let finished = sheet.render(1.0);
        for mark in &sheet.milestones {
            let dot = format!(
                "cx=\"{}\" cy=\"{}\" r=\"3\"",
                texture::coord(mark.x),
                texture::coord(mark.y)
            );
            assert!(finished.contains(&dot));
            let progress = (mark.reached - sheet.x_min) / sheet.x_span;
            assert!(
                !sheet.render(progress - 0.01).contains(&dot),
                "{} before",
                mark.label
            );
            assert!(
                sheet.render(progress + 0.01).contains(&dot),
                "{} after",
                mark.label
            );
        }
    }

    /// The title block takes the bottom-right corner unless a line ends
    /// there, and then moves to the top left rather than hide it.
    #[test]
    fn the_title_block_never_sits_on_a_line_end() {
        let cfg = ChartConfig::default();
        let opts = ChartOpts::default();
        let corner = |series: &[(String, Vec<Point>)]| {
            let sheet = MultiSheet::new(series, &cfg, &LIGHT, &opts).unwrap();
            let heads = sheet.heads(1.0);
            let boxes = sheet.label_boxes(&heads);
            (sheet.block_corner(&boxes).x0, sheet.geom.left())
        };
        let (x0, left) = corner(&race_pair());
        assert!(
            x0 > left + TITLE_BLOCK_LIFT,
            "both lines end high: bottom right"
        );

        let mut with_small = race_pair();
        with_small.push((
            "o/small".to_string(),
            (0..=100)
                .map(|d| Point {
                    at: at(d * 86_400),
                    stars: d as u32 + 1,
                })
                .collect(),
        ));
        let (x0, left) = corner(&with_small);
        assert_eq!(
            x0,
            left + TITLE_BLOCK_LIFT,
            "a line ends low on the right: top left"
        );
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
