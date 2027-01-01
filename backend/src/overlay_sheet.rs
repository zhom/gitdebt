//! Several series on one sheet: repositories against each other, or stars
//! beside downloads.
//!
//! Names never stand inside the plot, so no name can cover a line or another
//! name. The header is a parts list: each series has a number, its name and
//! its reading. The same number sits in a balloon at the end of its line, so
//! the sheet reads without color too.

use chrono::{DateTime, Utc};

use crate::brand;
use crate::chart::{ChartConfig, TimeAxis};
use crate::motion::{self, grouped};
use crate::sheet::MARGIN;
use crate::star_sheet::{path, pen_css, reveal_css, thin, time_marks};
use crate::texture::{SANS, coord, escape_xml, fit, text_width};
use crate::theme::{self, Theme};

const BALLOON: f32 = 10.0;
/// Clear height between two balloons that share a column.
const BALLOON_GAP: f32 = 22.0;
/// Room right of the plot for the balloons.
const GUTTER: f32 = 34.0;
const TRACE: f32 = 3.0;

/// One line of the sheet.
#[derive(Debug, Clone)]
pub struct Series<'a> {
    pub name: &'a str,
    /// Seconds: a timestamp, or the age since this series' own start.
    pub xs: Vec<f64>,
    pub values: Vec<f64>,
}

/// How the sheet is set.
#[derive(Debug, Clone, Copy)]
pub struct Setting<'a> {
    /// Lettered above the parts list when the names do not say it themselves.
    pub subject: Option<&'a str>,
    pub aria: &'a str,
    pub axis: TimeAxis,
    pub log: bool,
    /// Every series on its own scale, for units that cannot share one.
    pub own_scales: bool,
}

struct Trace<'a> {
    series: &'a Series<'a>,
    pen: &'static str,
    points: Vec<(f32, f32)>,
}

/// Where a line stands at one moment.
#[derive(Debug, Clone, Copy)]
struct Head {
    /// The last of the line's points that is past.
    last: usize,
    at: (f32, f32),
    value: f64,
}

/// Cells of the parts list: how many share a row, and how large they letter.
struct Header {
    columns: usize,
    name: f32,
    figure: f32,
    row: f32,
    top: f32,
}

impl Header {
    fn new(count: usize, subject: bool) -> Self {
        let top = if subject { 72.0 } else { 40.0 };
        match count {
            ..=3 => Self {
                columns: count.max(1),
                name: 16.0,
                figure: 40.0,
                row: 46.0,
                top,
            },
            4 => Self {
                columns: 4,
                name: 15.0,
                figure: 30.0,
                row: 38.0,
                top,
            },
            5..=8 => Self {
                columns: 4,
                name: 14.0,
                figure: 22.0,
                row: 30.0,
                top,
            },
            _ => Self {
                columns: 5,
                name: 13.0,
                figure: 20.0,
                row: 28.0,
                top,
            },
        }
    }

    fn rows(&self, count: usize) -> usize {
        count.div_ceil(self.columns)
    }

    /// Baselines of a cell's name and figure.
    fn baselines(&self, index: usize) -> (f32, f32) {
        let name = self.top + (index / self.columns) as f32 * (self.row + 32.0);
        (name, name + self.row)
    }

    fn bottom(&self, count: usize) -> f32 {
        self.baselines(self.columns * (self.rows(count) - 1)).1
    }
}

/// The sheet, laid out once from the finished data. Every frame of a race
/// shares this geometry.
pub struct Overlay<'a> {
    setting: Setting<'a>,
    theme: &'a Theme,
    width: f32,
    height: f32,
    header: Header,
    left: f32,
    right: f32,
    top: f32,
    base: f32,
    start: f64,
    span: f64,
    traces: Vec<Trace<'a>>,
    ticks: Vec<(f32, String)>,
}

/// "250", "1.5K", "200K", "12M", "3B".
pub fn short(n: f64) -> String {
    let (value, unit) = match n {
        n if n >= 1e9 => (n / 1e9, "B"),
        n if n >= 1e6 => (n / 1e6, "M"),
        n if n >= 1e3 => (n / 1e3, "K"),
        n => (n, ""),
    };
    let text = format!("{value:.1}");
    format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text))
}

/// Round values for a scale that ends at `max`: whole numbers only, each one
/// once, however small the scale is.
fn scale_marks(max: f64, log: bool) -> Vec<f64> {
    if log {
        return std::iter::successors(Some(1.0), |mark| Some(mark * 10.0))
            .take_while(|mark| *mark <= max)
            .collect();
    }
    let rough = (max / 4.0).max(1.0);
    let power = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|part| part * power)
        .find(|step| max / step <= 5.0 && step.fract() == 0.0)
        .unwrap_or(power * 10.0);
    (0..)
        .map(|index| f64::from(index) * step)
        .take_while(|mark| *mark <= max)
        .collect()
}

/// Move balloons that share a column apart, and keep them inside the plot.
fn spread(points: &[(f32, f32)], top: f32, base: f32) -> Vec<(f32, f32)> {
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|a, b| points[*a].0.total_cmp(&points[*b].0).then(a.cmp(b)));
    let mut out = points.to_vec();
    let mut columns: Vec<Vec<usize>> = Vec::new();
    for index in order {
        match columns.last_mut() {
            Some(column)
                if points[index].0 - points[column[column.len() - 1]].0 < BALLOON * 2.4 =>
            {
                column.push(index);
            }
            _ => columns.push(vec![index]),
        }
    }
    for mut column in columns {
        column.sort_by(|a, b| points[*a].1.total_cmp(&points[*b].1).then(a.cmp(b)));
        let mut floor = top;
        for index in &column {
            out[*index].1 = out[*index].1.max(floor);
            floor = out[*index].1 + BALLOON_GAP;
        }
        let mut ceiling = base;
        for index in column.iter().rev() {
            out[*index].1 = out[*index].1.min(ceiling);
            ceiling = out[*index].1 - BALLOON_GAP;
        }
    }
    out
}

/// Where a line stands at `x`: the point, and how many of its points are past.
fn cut(xs: &[f64], values: &[f64], points: &[(f32, f32)], x: f64) -> Option<Head> {
    let after = xs.partition_point(|value| *value <= x);
    let last = after.checked_sub(1)?;
    let Some(next) = xs.get(after) else {
        return Some(Head {
            last,
            at: points[last],
            value: values[last],
        });
    };
    let share = ((x - xs[last]) / (next - xs[last]).max(f64::EPSILON)) as f32;
    let (a, b) = (points[last], points[after]);
    Some(Head {
        last,
        at: (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share),
        value: values[last] + (values[after] - values[last]) * f64::from(share),
    })
}

impl<'a> Overlay<'a> {
    /// `None` when no series has a point: there is nothing to draw.
    pub fn new(
        series: &'a [Series<'a>],
        cfg: &ChartConfig,
        theme: &'a Theme,
        setting: Setting<'a>,
    ) -> Option<Self> {
        let series: Vec<&Series<'_>> = series.iter().filter(|one| !one.xs.is_empty()).collect();
        let ends = || series.iter().filter_map(|one| one.xs.last().copied());
        let start = series
            .iter()
            .filter_map(|one| one.xs.first().copied())
            .min_by(f64::total_cmp)?;
        let span = (ends().max_by(f64::total_cmp)? - start).max(1.0);
        let most = |one: &Series<'_>| one.values.iter().copied().fold(1.0_f64, f64::max);
        let shared = series.iter().map(|one| most(one)).fold(1.0_f64, f64::max);

        let (width, height) = (cfg.width as f32, cfg.height as f32);
        let header = Header::new(series.len(), setting.subject.is_some());
        let top = header.bottom(series.len()) + 32.0;
        let base = (height - 66.0).max(top + 40.0);
        let marks = if setting.own_scales {
            Vec::new()
        } else {
            scale_marks(shared, setting.log)
        };
        let lettered = marks
            .iter()
            .map(|mark| text_width(&short(*mark), 13.0))
            .fold(0.0, f32::max);
        let left = MARGIN
            + if marks.is_empty() {
                0.0
            } else {
                lettered + 12.0
            };
        let right = width - MARGIN - GUTTER + BALLOON;
        let y = |value: f64, max: f64| {
            let share = if setting.log {
                (value.max(0.0) + 1.0).ln() / (max + 1.0).ln()
            } else {
                value / max
            };
            base - share as f32 * (base - top)
        };
        let names: Vec<&str> = series.iter().map(|one| one.name).collect();
        let traces = series
            .iter()
            .zip(theme::pens_for(theme, &names))
            .map(|(one, pen)| {
                let max = if setting.own_scales {
                    most(one)
                } else {
                    shared
                };
                Trace {
                    series: one,
                    pen,
                    points: one
                        .xs
                        .iter()
                        .zip(&one.values)
                        .map(|(x, value)| {
                            let share = ((x - start) / span) as f32;
                            (left + share * (right - left), y(*value, max))
                        })
                        .collect(),
                }
            })
            .collect();
        Some(Self {
            ticks: marks
                .iter()
                .map(|mark| (y(*mark, shared), short(*mark)))
                .collect(),
            setting,
            theme,
            width,
            height,
            header,
            left,
            right,
            top,
            base,
            start,
            span,
            traces,
        })
    }

    /// Draw every line up to `progress` of the shared time. At 1 or past it
    /// the drawing is finished, and only then can it carry `motion`.
    pub fn render(&self, progress: f32, animate: bool) -> String {
        let finished = progress.is_nan() || progress >= 1.0;
        let animate = animate && finished;
        let at = self.start + f64::from(progress.clamp(0.0, 1.0)) * self.span;
        let theme = self.theme;
        let heads: Vec<Option<Head>> = self
            .traces
            .iter()
            .map(|trace| {
                let last = trace.points.len() - 1;
                if finished {
                    Some(Head {
                        last,
                        at: trace.points[last],
                        value: trace.series.values[last],
                    })
                } else {
                    cut(&trace.series.xs, &trace.series.values, &trace.points, at)
                }
            })
            .collect();

        let (mut lines, mut ghosts, mut pens, mut css) =
            (String::new(), String::new(), String::new(), String::new());
        for (index, (trace, head)) in self.traces.iter().zip(&heads).enumerate() {
            let Some(Head { last, at: end, .. }) = head else {
                continue;
            };
            let d = path(&thin(trace.points[..=*last].iter().copied().chain([*end])));
            lines.push_str(&format!(
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{TRACE}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" />\n",
                trace.pen
            ));
            if animate {
                // The finished line stays on the sheet behind the running one.
                ghosts.push_str(&format!(
                    "  <path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\" />\n",
                    theme.border
                ));
                css.push_str(&pen_css(
                    &format!("r{index}"),
                    &trace.points,
                    self.left,
                    self.right,
                ));
                pens.push_str(&format!(
                    "  <circle class=\"r{index}\" r=\"5\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\" transform=\"translate({} {})\" />\n",
                    trace.pen,
                    theme.bg,
                    coord(end.0),
                    coord(end.1),
                ));
            }
        }
        if animate {
            css.push_str(&reveal_css(self.left));
            lines = format!(
                "{ghosts}  <clipPath id=\"plotted\"><rect class=\"plot\" x=\"{}\" y=\"0\" width=\"{}\" height=\"{}\" /></clipPath>\n  <g clip-path=\"url(#plotted)\">\n{lines}  </g>\n",
                coord(self.left),
                coord(self.right - self.left + 6.0),
                coord(self.height),
            );
        }
        let (parts, parts_css) = self.parts(&heads);
        css.push_str(&parts_css);
        let (right, baseline) = (self.width - MARGIN, self.height - 18.0);
        let footer = if animate {
            let footer = brand::moving_lockup(right, baseline, theme);
            css.push_str(&footer.css);
            footer.svg
        } else {
            brand::footer_lockup(right, baseline, theme)
        };
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="{aria}">
  <style><![CDATA[
    .n {{ fill: {fg}; font: 600 17px {SANS}; }}
    .q {{ fill: {ink3}; font: 13px {SANS}; }}
    .footer-link {{ fill: {muted}; font: 600 13px {SANS}; }}
  ]]></style>
{motion}{subject}{parts}{axes}{lines}{pens}{balloons}{station}{footer}</svg>"##,
            w = self.width.round(),
            h = self.height.round(),
            aria = escape_xml(self.setting.aria),
            fg = theme.fg,
            muted = theme.muted,
            ink3 = theme.ink_3,
            motion = if animate {
                motion::sheet(&css)
            } else {
                String::new()
            },
            subject = self
                .setting
                .subject
                .map_or_else(String::new, |subject| format!(
                    "  <text class=\"n\" x=\"{MARGIN}\" y=\"40\">{}</text>\n",
                    escape_xml(&fit(subject, 17.0, self.width - MARGIN * 2.0)),
                )),
            axes = self.axes(),
            balloons = self.balloons(&heads),
            station = if finished {
                String::new()
            } else {
                self.station(at)
            },
        )
    }

    /// The header: number, name and reading of every series.
    fn parts(&self, heads: &[Option<Head>]) -> (String, String) {
        let header = &self.header;
        let column = (self.width - MARGIN * 2.0) / header.columns as f32;
        let (mut out, mut rules) = (String::new(), Vec::<String>::new());
        for (index, (trace, head)) in self.traces.iter().zip(heads).enumerate() {
            let x = MARGIN + (index % header.columns) as f32 * column;
            let (name_y, figure_y) = header.baselines(index);
            let r = header.name * 0.62;
            let value = head.map_or(0.0, |head| head.value.round());
            let figure = motion::counter(
                &grouped(value as i64),
                x,
                figure_y,
                header.figure,
                self.theme.fg,
            );
            out.push_str(&balloon(
                x + r,
                name_y - header.name * 0.35,
                r,
                index,
                trace.pen,
            ));
            out.push_str(&format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-family=\"{SANS}\" font-size=\"{}\" font-weight=\"600\">{}</text>\n{}",
                coord(x + r * 2.0 + 8.0),
                coord(name_y),
                self.theme.fg,
                coord(header.name),
                escape_xml(&fit(trace.series.name, header.name, column - r * 2.0 - 24.0)),
                figure.svg,
            ));
            for rule in figure.css.lines() {
                if !rules.iter().any(|known| known == rule) {
                    rules.push(rule.to_string());
                }
            }
        }
        (out, rules.iter().map(|rule| format!("{rule}\n")).collect())
    }

    fn axes(&self) -> String {
        let mut out = format!(
            "  <path d=\"M{} {base}H{}\" stroke=\"{}\" />\n",
            coord(self.left),
            coord(self.right),
            self.theme.border,
            base = coord(self.base),
        );
        let mut above = f32::INFINITY;
        for (y, label) in &self.ticks {
            if above - y < 16.0 {
                continue;
            }
            above = *y;
            out.push_str(&format!(
                "  <text class=\"q\" x=\"{}\" y=\"{}\" text-anchor=\"end\">{label}</text>\n",
                coord(self.left - 10.0),
                coord(y + 4.5),
            ));
        }
        for (x, label) in time_marks(
            self.start as i64,
            self.span,
            (self.left, self.right),
            self.setting.axis,
        ) {
            let half = text_width(&label, 13.0) / 2.0;
            if x - half < self.left || x + half > self.width - MARGIN {
                continue;
            }
            out.push_str(&format!(
                "  <text class=\"q\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{label}</text>\n",
                coord(x),
                coord(self.base + 23.0),
            ));
        }
        out
    }

    /// The numbers at the ends of the lines, with a leader where one had to
    /// move off its own line.
    fn balloons(&self, heads: &[Option<Head>]) -> String {
        let ends: Vec<(usize, (f32, f32))> = heads
            .iter()
            .enumerate()
            .filter_map(|(index, head)| head.map(|head| (index, head.at)))
            .collect();
        let wanted: Vec<(f32, f32)> = ends
            .iter()
            .map(|(_, (x, y))| (x + BALLOON + 7.0, *y))
            .collect();
        let placed = spread(&wanted, self.top, self.base);
        let mut out = String::new();
        for ((index, end), at) in ends.iter().zip(&placed) {
            if (at.1 - end.1).abs() > 6.0 {
                out.push_str(&format!(
                    "  <path d=\"M{} {}L{} {}\" stroke=\"{}\" />\n",
                    coord(end.0),
                    coord(end.1),
                    coord(at.0),
                    coord(at.1),
                    self.traces[*index].pen,
                ));
            }
        }
        for ((index, _), at) in ends.iter().zip(&placed) {
            out.push_str(&balloon(
                at.0,
                at.1,
                BALLOON,
                *index,
                self.traces[*index].pen,
            ));
        }
        out
    }

    /// The moment a race frame stands at, in the footer row, where nothing
    /// else is lettered.
    fn station(&self, at: f64) -> String {
        let text = match self.setting.axis {
            TimeAxis::Date => DateTime::<Utc>::from_timestamp(at as i64, 0)
                .map(|moment| moment.format("%b %Y").to_string())
                .unwrap_or_default(),
            TimeAxis::Timeline => format!("day {}", grouped((at / 86_400.0) as i64)),
        };
        format!(
            "  <text x=\"{MARGIN}\" y=\"{}\" fill=\"{}\" font-family=\"{SANS}\" font-size=\"17\" font-weight=\"700\">{text}</text>\n",
            coord(self.height - 18.0),
            self.theme.accent,
        )
    }
}

fn balloon(x: f32, y: f32, r: f32, index: usize, pen: &str) -> String {
    format!(
        "  <circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{pen}\" /><text x=\"{x}\" y=\"{ty}\" text-anchor=\"middle\" fill=\"{ink}\" font-family=\"{SANS}\" font-size=\"{size}\" font-weight=\"700\">{number}</text>\n",
        x = coord(x),
        y = coord(y),
        r = coord(r),
        ty = coord(y + r * 0.44),
        ink = theme::contrast_on(pen),
        size = coord(r * 1.2),
        number = index + 1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};

    const DAY: f64 = 86_400.0;

    fn line<'a>(name: &'a str, values: &[f64]) -> Series<'a> {
        Series {
            name,
            xs: (0..values.len())
                .map(|day| 1.7e9 + day as f64 * DAY * 90.0)
                .collect(),
            values: values.to_vec(),
        }
    }

    fn setting(log: bool) -> Setting<'static> {
        Setting {
            subject: None,
            aria: "Star history",
            axis: TimeAxis::Date,
            log,
            own_scales: false,
        }
    }

    fn sheet(series: &[Series<'_>], log: bool, progress: f32, animate: bool) -> String {
        Overlay::new(series, &ChartConfig::default(), &LIGHT, setting(log))
            .expect("a sheet")
            .render(progress, animate)
    }

    #[test]
    fn a_small_scale_letters_each_number_once() {
        assert_eq!(scale_marks(2.0, false), [0.0, 1.0, 2.0]);
        assert_eq!(scale_marks(3.0, false), [0.0, 1.0, 2.0, 3.0]);
        assert_eq!(scale_marks(251_700.0, false), [0.0, 100_000.0, 200_000.0]);
        assert_eq!(scale_marks(150.0, true), [1.0, 10.0, 100.0]);
        for max in 1..2_000 {
            let marks = scale_marks(f64::from(max), false);
            assert!((2..=6).contains(&marks.len()), "{max}: {marks:?}");
            assert!(
                marks.iter().all(|mark| mark.fract() == 0.0),
                "{max}: {marks:?}"
            );
        }
        assert_eq!(
            [short(200_000.0), short(1_500.0), short(3e9)],
            ["200K", "1.5K", "3B"]
        );
    }

    #[test]
    fn balloons_stay_apart_and_inside_the_plot() {
        for ys in [
            [150.0; 8],
            [370.0; 8],
            [150.0, 151.0, 152.0, 260.0, 261.0, 372.0, 373.0, 374.0],
        ] {
            let placed = spread(&ys.map(|y| (800.0, y)), 150.0, 374.0);
            let mut sorted: Vec<f32> = placed.iter().map(|point| point.1).collect();
            sorted.sort_by(f32::total_cmp);
            assert!(
                sorted
                    .windows(2)
                    .all(|pair| pair[1] - pair[0] >= BALLOON_GAP - 0.01),
                "{sorted:?}"
            );
            assert!(sorted[0] >= 150.0 && sorted[7] <= 374.0, "{sorted:?}");
        }
        // Lines that end at different times keep their own heights.
        assert_eq!(
            spread(&[(100.0, 200.0), (400.0, 200.0)], 0.0, 400.0),
            [(100.0, 200.0), (400.0, 200.0)]
        );
    }

    #[test]
    fn every_series_is_numbered_in_the_header_and_at_its_end() {
        let names: Vec<String> = (0..10)
            .map(|index| format!("owner/repository-{index}"))
            .collect();
        let series: Vec<Series<'_>> = names
            .iter()
            .map(|name| line(name, &[1.0, 50.0, 90.0]))
            .collect();
        for count in 1..=10 {
            let svg = sheet(&series[..count], false, 1.0, false);
            for (index, name) in names[..count].iter().enumerate() {
                assert!(svg.contains(&name["owner/".len()..]), "{count}: {name}");
                assert_eq!(
                    svg.matches(&format!("font-weight=\"700\">{}</text>\n", index + 1))
                        .count(),
                    2
                );
            }
            assert!(!svg.contains("NaN") && !svg.contains("inf"));
        }
    }

    #[test]
    fn motion_is_a_layer_over_the_finished_sheet() {
        let series = [line("a/b", &[1.0, 5.0, 9.0]), line("c/d", &[2.0, 3.0])];
        let moving = sheet(&series, false, 1.0, true);
        assert!(moving.contains("@keyframes r0") && moving.contains("@keyframes r1"));
        assert_eq!(moving.matches("@keyframes w9 ").count(), 1);
        assert!(!motion::strip(&moving).contains("@keyframes"));
        assert!(!sheet(&series, false, 1.0, false).contains("@keyframes"));
        assert!(crate::raster::rasterize(&moving, crate::raster::RasterFormat::Png, 1.0).is_ok());
    }

    #[test]
    fn a_race_frame_reads_its_own_moment() {
        let series = [line("a/b", &[0.0, 100.0]), line("c/d", &[40.0, 40.0])];
        let half = sheet(&series, false, 0.5, true);
        assert!(!half.contains("@keyframes"));
        assert!(half.contains("Dec 2023") || half.contains("Jan 2024"));
        // a/b stands at 50 of 100 there.
        assert!(half.contains("class=\"w5\"") && half.contains("class=\"w0\""));
        assert_eq!(
            sheet(&series, false, 1.0, false),
            sheet(&series, false, f32::NAN, false)
        );
    }

    #[test]
    fn a_series_that_has_not_started_reads_zero_without_a_line() {
        let late = Series {
            name: "late/one",
            xs: vec![1.7e9 + DAY * 80.0, 1.7e9 + DAY * 90.0],
            values: vec![5.0, 9.0],
        };
        let series = [line("a/b", &[1.0, 9.0]), late];
        let svg = sheet(&series, false, 0.1, false);
        assert!(svg.contains("late/one"));
        assert_eq!(svg.matches("stroke-linecap=\"round\"").count(), 1);
    }

    #[test]
    fn nothing_to_draw_is_none_and_dark_differs() {
        let empty = [Series {
            name: "a/b",
            xs: vec![],
            values: vec![],
        }];
        assert!(Overlay::new(&empty, &ChartConfig::default(), &DARK, setting(false)).is_none());
        let series = [line("a/b", &[1.0, 9.0])];
        let dark = Overlay::new(&series, &ChartConfig::default(), &DARK, setting(true))
            .expect("a sheet")
            .render(1.0, false);
        assert_ne!(dark, sheet(&series, true, 1.0, false));
    }
}
