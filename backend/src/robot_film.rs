//! The robot in motion, inside an asset that has no script.
//!
//! A [`Film`] is a list of views, each held for some seconds. An SVG carries it
//! as a strip: every distinct view once, side by side behind a window of one
//! view, and one stepped animation that moves the strip. A GIF carries it as
//! frames. Both read the same list.
//!
//! The strip is part of the motion layer. [`crate::motion::strip`] removes it,
//! and the still mark that it stands over is the static asset.

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::brand::{INK_W, INK_X, INK_Y};
use crate::motion::{CYCLE_S, FILM_CLOSE, FILM_OPEN};
use crate::robot::{self, ARTBOARD, Eyes, Look, Outline, Point, Pose};
use crate::texture::coord;

/// The part of the artboard that a turned head can reach.
const WINDOW_TOP: f64 = 66.0;
const WINDOW_H: f64 = 380.0;

pub struct Shot {
    pub look: Look,
    pub seconds: f32,
}

/// What an SVG adds to carry a film.
pub struct Reel {
    pub svg: String,
    /// Rules for the motion stylesheet of the asset.
    pub css: String,
}

/// Where a film plays: its artwork's ink starts at (`x`, `y`) and is `width`
/// wide, exactly as [`crate::brand::logo_mark`] places the still one.
pub struct Place<'a> {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub ink: &'a str,
    /// Fills the robot's silhouette first, where it passes over a drawing.
    pub ground: Option<&'a str>,
}

pub struct Film {
    pub shots: Vec<Shot>,
    /// Views in one second of movement.
    fps: f32,
}

/// A movement that starts and ends at rest.
pub fn ease(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The pose a share `t` of the way between two others.
pub fn between(from: Pose, to: Pose, t: f64) -> Pose {
    let mix = |a: f64, b: f64| a + (b - a) * t;
    Pose {
        yaw: mix(from.yaw, to.yaw),
        pitch: mix(from.pitch, to.pitch),
        roll: mix(from.roll, to.roll),
    }
}

/// The robot looks straight at the reader.
pub const FACING: Pose = Pose {
    yaw: 0.0,
    pitch: 0.0,
    roll: 0.0,
};

impl Film {
    pub fn new(fps: f32) -> Self {
        Self {
            shots: Vec::new(),
            fps,
        }
    }

    pub fn seconds(&self) -> f32 {
        self.shots.iter().map(|shot| shot.seconds).sum()
    }

    pub fn hold(&mut self, look: &Look, seconds: f32) {
        self.shots.push(Shot {
            look: look.clone(),
            seconds,
        });
    }

    /// Hold `look` until the film has run for `until` seconds.
    pub fn hold_until(&mut self, look: &Look, until: f32) {
        let left = until - self.seconds();
        if left > 0.0 {
            self.hold(look, left);
        }
    }

    /// Movement for `seconds`. `at` gets the share of it that has passed, and
    /// is asked for its end but not for its start: that is the shot before.
    pub fn play(&mut self, seconds: f32, at: impl Fn(f64) -> Look) {
        let count = (seconds * self.fps).round().max(1.0);
        for frame in 1..=count as u32 {
            self.shots.push(Shot {
                look: at(f64::from(frame) / f64::from(count)),
                seconds: seconds / count,
            });
        }
    }

    pub fn blink(&mut self, look: &Look) {
        for lid in [0.55, 1.0, 1.0, 0.55] {
            self.hold(
                &Look {
                    lids: [lid; 2],
                    ..look.clone()
                },
                0.05,
            );
        }
    }

    /// Turn to another pose with the eyes shut halfway, and open them there as
    /// `to` has them.
    pub fn turn(&mut self, seconds: f32, from: &Look, to: &Look) {
        self.play(seconds, |t| {
            let shown = if t < 0.5 { from } else { to };
            let lid = (1.0 - (2.0 * t - 1.0).abs() * 1.6).clamp(0.0, 1.0);
            Look {
                pose: between(from.pose, to.pose, ease(t)),
                lids: [lid; 2],
                screen: shown.screen.as_ref().map(|text| squash(text, 1.0 - lid)),
                ..shown.clone()
            }
        });
    }

    /// One full turn that ends in the pose of the artwork. `during` is worn
    /// until the back of the head shows.
    pub fn spin(&mut self, seconds: f32, from: Pose, during: Eyes) {
        let note = robot::lettering("TODO", 170.0, 56.0);
        let rest = robot::rest();
        self.play(seconds, |t| {
            let turned = ease(t);
            let mut pose = between(from, rest, turned);
            pose.yaw += TAU * turned;
            Look {
                eyes: if turned < 0.5 { during } else { Eyes::X },
                note: note.clone(),
                ..Look::at(pose)
            }
        });
    }

    /// The strip of this film for an SVG, and the rules that play it. `name`
    /// is its animation, and `still` is the class of the mark it stands over.
    pub fn reel(&self, name: &str, still: &str, place: &Place<'_>) -> Reel {
        // Whole steps of a grid keep a frame small: a fifth of a unit for a
        // footer mark, a tenth for a robot that is looked at.
        let scale = f64::from(place.width / INK_W);
        let grid = if scale < 0.1 { 5.0 } else { 10.0 };
        let slack = 0.8;
        let cell = (f64::from(ARTBOARD) * scale * grid).round();
        let mut frames: Vec<String> = Vec::new();
        let mut known: HashMap<String, usize> = HashMap::new();
        let mut cuts = String::new();
        let mut shown = usize::MAX;
        let (mut clock, seconds) = (0.0_f32, self.seconds());
        for shot in &self.shots {
            let to = |(x, y): Point| (x * scale * grid, (y - WINDOW_TOP) * scale * grid);
            let mut frame = String::new();
            if let Some(ground) = place.ground {
                let below = compact(&[snapped(&robot::silhouette(&shot.look), slack, to)]);
                frame.push_str(&format!("<path fill=\"{ground}\" d=\"{below}\"/>"));
            }
            frame.push_str(&format!(
                "<path d=\"{}\"/>",
                compact(&robot::outlines_on(&shot.look, |outline| snapped(
                    &outline, slack, to
                )))
            ));
            let next = frames.len();
            let index = *known.entry(frame).or_insert_with_key(|frame| {
                frames.push(frame.clone());
                next
            });
            if index != shown {
                let share = clock / seconds * 100.0;
                cuts.push_str(&format!(
                    "{}%{{transform:translateX({}px)}}",
                    short(share),
                    -(cell * index as f64)
                ));
                shown = index;
            }
            clock += shot.seconds;
        }
        let strip: String = frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                format!(
                    "<g transform=\"translate({} 0)\">{frame}</g>",
                    cell * index as f64
                )
            })
            .collect();
        let svg = format!(
            "  {FILM_OPEN} class=\"{name}-film\" visibility=\"hidden\" x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {cell} {vh}\"><g class=\"{name}\" fill=\"{ink}\" fill-rule=\"evenodd\">{strip}</g>{FILM_CLOSE}\n",
            x = coord(place.x - INK_X * scale as f32),
            y = coord(place.y - (INK_Y - WINDOW_TOP as f32) * scale as f32),
            w = coord((cell / grid) as f32),
            h = coord((WINDOW_H * scale) as f32),
            vh = (WINDOW_H * scale * grid).round(),
            ink = place.ink,
        );
        let css = format!(
            "@keyframes {name} {{{cuts}}}\n.{name} {{ animation: {name} {CYCLE_S}s step-end infinite; }}\n.{name}-film {{ visibility: visible; }}\n.{still} {{ visibility: hidden; }}\n",
        );
        Reel { svg, css }
    }
}

/// One view, placed as a film places it.
pub fn still(look: &Look, place: &Place<'_>) -> String {
    let scale = f64::from(place.width / INK_W);
    let to = |(x, y): Point| {
        (
            f64::from(place.x) + (x - f64::from(INK_X)) * scale,
            f64::from(place.y) + (y - f64::from(INK_Y)) * scale,
        )
    };
    let below = place.ground.map_or_else(String::new, |ground| {
        format!(
            "<path fill=\"{ground}\" d=\"{}\" />",
            robot::path(&[robot::silhouette(look)], 1, to)
        )
    });
    format!(
        "{below}<path fill=\"{}\" fill-rule=\"evenodd\" d=\"{}\" />",
        place.ink,
        robot::path(&robot::outlines(look), 2, to),
    )
}

/// Lettering closed to `open` of its height, as an eye is.
pub fn squash(outlines: &[Outline], open: f64) -> Vec<Outline> {
    outlines
        .iter()
        .map(|outline| {
            outline
                .iter()
                .map(|(x, y)| (*x, y * open.max(0.04)))
                .collect()
        })
        .collect()
}

fn short(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// An outline on whole steps of the grid that `to` maps onto. A point that
/// stands less than `slack` steps off the line of its neighbors is left out.
fn snapped(outline: &[Point], slack: f64, to: impl Fn(Point) -> Point) -> Outline {
    let placed: Outline = outline.iter().map(|point| to(*point)).collect();
    let mut steps: Outline = thinned(&placed, slack)
        .into_iter()
        .map(|(x, y)| (x.round(), y.round()))
        .collect();
    steps.dedup();
    while steps.len() > 1 && steps.first() == steps.last() {
        steps.pop();
    }
    steps
}

/// Path data relative to the point before. Where two outlines cross, the
/// crossing keeps two decimals, so that it stays on both.
fn compact(outlines: &[Outline]) -> String {
    let mut d = String::new();
    for outline in outlines {
        let mut steps: Vec<[i64; 2]> = outline
            .iter()
            .map(|(x, y)| [x, y].map(|value| (value * 100.0).round() as i64))
            .collect();
        steps.dedup();
        let [first, rest @ ..] = &steps[..] else {
            continue;
        };
        if rest.len() < 2 {
            continue;
        }
        d.push_str(&format!(
            "M{} {}l",
            hundredths(first[0]),
            hundredths(first[1])
        ));
        let mut at = *first;
        for (index, step) in rest.iter().enumerate() {
            for part in 0..2 {
                let value = step[part] - at[part];
                if value >= 0 && index + part > 0 {
                    d.push(' ');
                }
                d.push_str(&hundredths(value));
            }
            at = *step;
        }
        d.push('z');
    }
    d
}

fn hundredths(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let (whole, part) = (value.abs() / 100, value.abs() % 100);
    match part {
        0 => format!("{sign}{whole}"),
        _ if part % 10 == 0 => format!("{sign}{whole}.{}", part / 10),
        _ => format!("{sign}{whole}.{part:02}"),
    }
}

/// The closed outline with only the points that shape it.
fn thinned(points: &[Point], slack: f64) -> Outline {
    fn keep(points: &[Point], from: usize, to: usize, slack: f64, kept: &mut [bool]) {
        let (a, b) = (points[from], points[to % points.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let off = |p: Point| {
            if length < 1e-9 {
                (p.0 - a.0).hypot(p.1 - a.1)
            } else {
                ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / length
            }
        };
        let far = (from + 1..to).max_by(|i, j| off(points[*i]).total_cmp(&off(points[*j])));
        if let Some(far) = far.filter(|far| off(points[*far]) > slack) {
            kept[far] = true;
            keep(points, from, far, slack, kept);
            keep(points, far, to, slack, kept);
        }
    }
    if points.len() < 4 {
        return points.to_vec();
    }
    let mut kept = vec![false; points.len()];
    kept[0] = true;
    keep(points, 0, points.len(), slack, &mut kept);
    points
        .iter()
        .zip(kept)
        .filter_map(|(point, kept)| kept.then_some(*point))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion;

    fn blinking() -> Film {
        let mut film = Film::new(20.0);
        let rest = Look::at(robot::rest());
        film.hold(&rest, 2.0);
        film.blink(&rest);
        film.hold_until(&rest, CYCLE_S);
        film
    }

    const PLACE: Place<'_> = Place {
        x: 10.0,
        y: 10.0,
        width: 20.0,
        ink: "#111417",
        ground: None,
    };

    #[test]
    fn a_strip_holds_each_view_once() {
        let reel = blinking().reel("nod", "still", &PLACE);
        // Open, half shut and shut. The blink runs over them twice.
        assert_eq!(reel.svg.matches("<path").count(), 3);
        assert_eq!(reel.css.matches("translateX").count(), 5);
        assert!(reel.css.contains("nod 14s step-end infinite"));
        assert!(reel.svg.len() < 2_600, "{} bytes", reel.svg.len());
    }

    #[test]
    fn a_still_asset_has_no_film() {
        let reel = blinking().reel("nod", "still", &PLACE);
        let moving = format!("<svg>\n{}<g/></svg>", reel.svg);
        assert_eq!(motion::strip(&moving), "<svg>\n<g/></svg>");
    }

    #[test]
    fn a_film_fills_its_cycle() {
        assert!((blinking().seconds() - CYCLE_S).abs() < 0.001);
    }

    #[test]
    fn only_the_points_that_shape_an_outline_stay() {
        let square = [
            (0.0, 0.0),
            (5.0, 0.1),
            (10.0, 0.0),
            (10.0, 10.0),
            (5.0, 10.0),
            (0.0, 10.0),
        ];
        assert_eq!(thinned(&square, 0.45).len(), 4);
        assert_eq!(
            compact(&[snapped(&square, 0.45, |point| point)]),
            "M0 0l10 0 0 10-10 0z"
        );
        assert_eq!(
            compact(&[vec![(0.0, 0.0), (1.5, -0.25), (1.0, 2.0)]]),
            "M0 0l1.5-0.25-0.5 2.25z"
        );
    }
}
