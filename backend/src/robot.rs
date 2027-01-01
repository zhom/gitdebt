//! The logo as a solid.
//!
//! `assets/robot-model.json` holds a symmetric robot head and the camera that
//! the artwork is drawn from. Every view comes out as the artwork does: one
//! path in one flat ink, where faces are separated by gaps of one width. Fill
//! it with the `evenodd` rule.
//!
//! A drawn logo is never quite a true projection, so the model also carries a
//! small correction for each point. It is whole in the artwork's own pose,
//! which makes that view the logo itself, and it fades out as the head turns
//! away.
//!
//! `frontend/src/lib/robot.ts` is the same code for the site. The tests hold
//! both to `assets/robot-poses.json` and to the artwork.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use serde::Deserialize;

pub type Point = (f64, f64);
pub type Outline = Vec<Point>;
type View = [f64; 9];

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
}

/// What the visor shows. `X` is the artwork's own pair of eyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eyes {
    #[default]
    X,
    Star,
    Heart,
    Happy,
    Line,
}

#[derive(Debug, Clone)]
pub struct Look {
    pub pose: Pose,
    pub eyes: Eyes,
    /// 0 is open and 1 is shut, for the left and the right eye.
    pub lids: [f64; 2],
    /// How far the eyes stand from their place on the visor, in units.
    pub gaze: Point,
    /// Turn of each eye about its own center, in radians.
    pub twist: f64,
    /// Outlines to show on the visor in place of the eyes, about its center.
    pub screen: Option<Vec<Outline>>,
    /// Outlines cut into the back of the head, about its center.
    pub note: Vec<Outline>,
}

impl Look {
    pub fn at(pose: Pose) -> Self {
        Self {
            pose,
            eyes: Eyes::X,
            lids: [0.0; 2],
            gaze: (0.0, 0.0),
            twist: 0.0,
            screen: None,
            note: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    camera: Camera,
    rest: Pose,
    fade: f64,
    depth: f64,
    half_width: f64,
    half_height: f64,
    gap: Gap,
    face: Vec<[f64; 4]>,
    back: Vec<[f64; 2]>,
    waist: Vec<Layer>,
    visor: Vec<[f64; 4]>,
    ear: Ear,
    eyes: [Eye; 2],
}

#[derive(Deserialize)]
struct Camera {
    x: f64,
    y: f64,
    distance: f64,
}

#[derive(Deserialize)]
struct Gap {
    face: f64,
    near: f64,
    far: f64,
}

#[derive(Deserialize)]
struct Layer {
    z: f64,
    shift: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
struct Ear {
    stand: f64,
    outline: Vec<[f64; 2]>,
    near: EarShift,
    far: EarShift,
}

/// How the artwork moves an ear: out from the head, and each point in its plane.
#[derive(Deserialize)]
struct EarShift {
    out: [f64; 2],
    shift: [Vec<[f64; 2]>; 2],
}

#[derive(Deserialize)]
struct Eye {
    at: [f64; 2],
    shift: [f64; 2],
    outline: Vec<[f64; 2]>,
}

#[derive(Deserialize)]
struct Letter {
    width: f64,
    outlines: Vec<Vec<[f64; 2]>>,
}

static MODEL: LazyLock<Model> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/robot-model.json")).expect("robot model")
});
static LETTERS: LazyLock<HashMap<char, Letter>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/robot-letters.json")).expect("robot letters")
});

/// The artboard of the artwork, and of every view.
pub const ARTBOARD: f32 = 512.0;
/// Radius of the edge around the back. The artwork does not show it.
const BACK_EDGE: f64 = 22.0;
/// Share of the camera distance over which a face opens its gap as it turns
/// into view.
const OPENING: f64 = 0.15;
/// The same for the gap that an ear cuts into its wall, which is needed sooner.
const SOCKET_OPENING: f64 = 0.05;
const LID_THICKNESS: f64 = 18.0;
const EYE_WIDTH: f64 = 64.0;

/// The pose of the artwork.
pub fn rest() -> Pose {
    MODEL.rest
}

fn smooth(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// Row-major rotation: roll after pitch after yaw.
fn rotation(pose: Pose) -> View {
    let (sy, cy) = pose.yaw.sin_cos();
    let (sp, cp) = pose.pitch.sin_cos();
    let (sr, cr) = pose.roll.sin_cos();
    [
        cr * cy - sr * sp * sy,
        -sr * cp,
        cr * sy + sr * sp * cy,
        sr * cy + cr * sp * sy,
        cr * cp,
        sr * sy - cr * sp * cy,
        -cp * sy,
        sp,
        cp * cy,
    ]
}

/// 1 in the given view, 0 once the head has turned `fade` radians away.
fn nearness(view: &View, anchor: &View) -> f64 {
    let trace: f64 = view.iter().zip(anchor).map(|(a, b)| a * b).sum();
    let angle = ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos();
    1.0 - smooth(angle / MODEL.fade)
}

fn project(view: &View, x: f64, y: f64, z: f64) -> Point {
    let camera = &MODEL.camera;
    let forward = z + MODEL.depth / 2.0;
    let toward = view[6] * x + view[7] * y + view[8] * forward;
    let scale = camera.distance / (camera.distance - toward);
    (
        camera.x + (view[0] * x + view[1] * y + view[2] * forward) * scale,
        camera.y + (view[3] * x + view[4] * y + view[5] * forward) * scale,
    )
}

fn hull(mut points: Outline) -> Outline {
    fn half(points: impl Iterator<Item = Point>) -> Outline {
        let mut chain: Outline = Vec::new();
        for point in points {
            while let [.., a, b] = chain[..] {
                let turn = (b.0 - a.0) * (point.1 - a.1) - (b.1 - a.1) * (point.0 - a.0);
                if turn > 1e-9 {
                    break;
                }
                chain.pop();
            }
            chain.push(point);
        }
        chain.pop();
        chain
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out = half(points.iter().copied());
    out.extend(half(points.iter().rev().copied()));
    out
}

fn area(outline: &[Point]) -> f64 {
    pairs(outline)
        .map(|((x, y), (nx, ny))| (x * ny - nx * y) / 2.0)
        .sum()
}

/// Each point with the one after it, around the outline.
fn pairs(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    outline
        .iter()
        .copied()
        .zip(outline.iter().copied().cycle().skip(1))
}

/// `outline` grown by `by` on every side. It has to be convex.
fn grow(outline: &[Point], by: f64) -> Outline {
    let side = if area(outline) > 0.0 { 1.0 } else { -1.0 };
    let normals: Vec<Point> = pairs(outline)
        .map(|((x, y), (nx, ny))| {
            let length = (nx - x).hypot(ny - y);
            let length = if length == 0.0 { 1.0 } else { length };
            (side * (ny - y) / length, side * (x - nx) / length)
        })
        .collect();
    let count = outline.len();
    outline
        .iter()
        .enumerate()
        .map(|(index, (x, y))| {
            let (before, after) = (normals[(index + count - 1) % count], normals[index]);
            let reach = by / (1.0 + before.0 * after.0 + before.1 * after.1).max(0.35);
            (
                x + (before.0 + after.0) * reach,
                y + (before.1 + after.1) * reach,
            )
        })
        .collect()
}

/// The part of `outline` inside `window`, which has to be convex.
fn clip(outline: &[Point], window: &[Point]) -> Outline {
    let side = if area(window) > 0.0 { 1.0 } else { -1.0 };
    let mut kept = outline.to_vec();
    for (a, b) in pairs(window) {
        let inside = |(x, y): Point| side * ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0));
        let mut next = Vec::with_capacity(kept.len() + 1);
        for (from, to) in pairs(&kept) {
            let (f, t) = (inside(from), inside(to));
            if f >= 0.0 {
                next.push(from);
            }
            if (f >= 0.0) != (t >= 0.0) {
                let share = f / (f - t);
                next.push((
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share,
                ));
            }
        }
        kept = next;
        if kept.is_empty() {
            break;
        }
    }
    kept
}

/// One stretch of an outline outside a window, and where on the window it
/// starts and ends.
struct Run {
    points: Outline,
    from: f64,
    to: f64,
}

enum Event {
    /// A corner of the subject outside the window.
    Corner(Point),
    /// The subject goes into the window, at this place on it.
    In(Point, f64),
    Out(Point, f64),
}

/// `subject` without the part inside `window`, which has to be convex. A window
/// that lies whole inside comes back as a second outline: a hole.
fn subtract(subject: &[Point], window: &[Point]) -> Vec<Outline> {
    let count = window.len();
    let side = if area(window) > 0.0 { 1.0 } else { -1.0 };
    let ends: Vec<(Point, Point)> = pairs(window).collect();
    let inner: Vec<Vec<f64>> = subject
        .iter()
        .map(|(x, y)| {
            ends.iter()
                .map(|(a, b)| side * ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)))
                .collect()
        })
        .collect();
    let outside: Vec<bool> = inner
        .iter()
        .map(|depths| depths.iter().any(|depth| *depth < 0.0))
        .collect();

    let mut events: Vec<Event> = Vec::new();
    'edges: for (index, (from, to)) in pairs(subject).enumerate() {
        let next = (index + 1) % subject.len();
        if outside[index] {
            events.push(Event::Corner(from));
        }
        if !outside[index] && !outside[next] {
            continue;
        }
        let (mut enter, mut leave) = ((0.0, 0), (1.0, 0));
        for edge in 0..count {
            let (f, t) = (inner[index][edge], inner[next][edge]);
            if f < 0.0 && t < 0.0 {
                continue 'edges;
            }
            let share = f / (f - t);
            if f < 0.0 && share >= enter.0 {
                enter = (share, edge);
            }
            if t < 0.0 && share <= leave.0 {
                leave = (share, edge);
            }
        }
        if enter.0 >= leave.0 {
            continue;
        }
        let crossing = |(share, edge): (f64, usize)| {
            let point = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            let (a, b) = ends[edge];
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            let length = if length == 0.0 { 1.0 } else { length };
            let along = (point.0 - a.0).hypot(point.1 - a.1) / length;
            (point, edge as f64 + along.min(1.0))
        };
        if outside[index] {
            let (point, place) = crossing(enter);
            events.push(Event::In(point, place));
        }
        if outside[next] {
            let (point, place) = crossing(leave);
            events.push(Event::Out(point, place));
        }
    }

    let Some(start) = events
        .iter()
        .position(|event| matches!(event, Event::Out(..)))
    else {
        if events.is_empty() {
            return Vec::new();
        }
        let hole = clip(subject, window);
        let mut out = vec![subject.to_vec()];
        out.extend((hole.len() > 2).then_some(hole));
        return out;
    };
    events.rotate_left(start);
    let mut runs: Vec<Run> = Vec::new();
    for event in events {
        match event {
            Event::Out(point, from) => runs.push(Run {
                points: vec![point],
                from,
                to: from,
            }),
            Event::Corner(point) => {
                if let Some(run) = runs.last_mut() {
                    run.points.push(point);
                }
            }
            Event::In(point, to) => {
                if let Some(run) = runs.last_mut() {
                    run.points.push(point);
                    run.to = to;
                }
            }
        }
    }

    // From the end of a run, follow the window to the start of the nearest one.
    let back = (area(subject) > 0.0) == (side > 0.0);
    let gone = |from: f64, to: f64| {
        let way = if back { from - to } else { to - from };
        way.rem_euclid(count as f64)
    };
    let mut out = Vec::new();
    let mut taken = vec![false; runs.len()];
    for first in 0..runs.len() {
        if taken[first] {
            continue;
        }
        let mut outline: Outline = Vec::new();
        let mut at = first;
        while !taken[at] {
            taken[at] = true;
            outline.extend(&runs[at].points);
            let to = runs[at].to;
            at = (0..runs.len())
                .min_by(|a, b| gone(to, runs[*a].from).total_cmp(&gone(to, runs[*b].from)))
                .unwrap_or(first);
            let reach = gone(to, runs[at].from);
            let mut corner = to.floor() as i64 + i64::from(!back);
            while (to - corner as f64).abs() < reach {
                outline.push(window[corner.rem_euclid(count as i64) as usize]);
                corner += if back { -1 } else { 1 };
            }
        }
        out.push(outline);
    }
    out
}

/// `subject` without any of `cuts`, as outlines for the evenodd rule.
fn without(subject: Outline, cuts: &[Outline]) -> Vec<Outline> {
    let mut parts = vec![subject];
    for (index, cut) in cuts.iter().enumerate() {
        let next: Vec<Vec<Outline>> = parts.iter().map(|part| subtract(part, cut)).collect();
        // A second cut could cross a hole. Count the overlaps instead: each cut
        // takes its area out, and what two share is counted once more.
        let holed = next
            .iter()
            .any(|rest| rest.len() > 1 && rest[0] == parts[0]);
        if let (true, Some(second)) = (holed, cuts.get(index + 1)) {
            let first = clip(&parts[0], cut);
            let shared = clip(&first, second);
            let second = clip(&parts[0], second);
            parts.extend([first, second, shared]);
            return parts;
        }
        parts = next.into_iter().flatten().collect();
    }
    parts
}

/// The weight of the artwork's own correction, and of its mirror image.
#[derive(Clone, Copy)]
struct Weights {
    rest: f64,
    mirrored: f64,
}

/// The two corrections of one outline, weighed. Its points mirror end to end.
fn corrected(outline: &[[f64; 4]], shift: impl Fn(usize) -> [f64; 2], by: Weights) -> Outline {
    let last = outline.len() - 1;
    outline
        .iter()
        .enumerate()
        .map(|(index, [u, v, ..])| {
            let (own, twin) = (shift(index), shift(last - index));
            (
                u + by.rest * own[0] - by.mirrored * twin[0],
                v + by.rest * own[1] + by.mirrored * twin[1],
            )
        })
        .collect()
}

fn star() -> Outline {
    (0..10)
        .map(|index| {
            let angle = f64::from(index) * PI / 5.0 - PI / 2.0;
            let radius = if index % 2 == 0 { 43.0 } else { 19.0 };
            (radius * angle.cos(), radius * angle.sin() + 2.0)
        })
        .collect()
}

fn heart() -> Outline {
    (0..28)
        .map(|index| {
            let t = f64::from(index) * PI / 14.0;
            (
                33.0 * t.sin().powi(3),
                -(26.0 * t.cos()
                    - 10.0 * (2.0 * t).cos()
                    - 4.0 * (3.0 * t).cos()
                    - 2.0 * (4.0 * t).cos())
                    - 2.0,
            )
        })
        .collect()
}

/// A line with round ends, `width` long. A positive `rise` bends it upward.
fn bar(width: f64, rise: f64) -> Outline {
    const STEPS: i32 = 8;
    let half = LID_THICKNESS / 2.0;
    let reach = width / 2.0 - half;
    let side = |sign: f64| {
        (0..=STEPS).map(move |index| {
            let x = -reach + 2.0 * reach * f64::from(index) / f64::from(STEPS);
            let slope = 2.0 * rise * x / (reach * reach);
            let length = 1.0_f64.hypot(slope);
            (
                x + sign * half * -slope / length,
                rise * (x * x / (reach * reach)) - rise / 2.0 + sign * half / length,
            )
        })
    };
    let cap = |end: f64| {
        let slope = 2.0 * rise * end * reach / (reach * reach);
        let from = 1.0_f64.atan2(-slope);
        (1..=5).map(move |index| {
            let angle = from - end * PI * f64::from(index) / 6.0;
            (
                end * reach + half * angle.cos(),
                rise / 2.0 + half * angle.sin(),
            )
        })
    };
    side(1.0)
        .chain(cap(1.0))
        .chain(side(-1.0).rev())
        .chain(cap(-1.0).rev())
        .collect()
}

fn eye(kind: Eyes, index: usize, lid: f64, twist: f64) -> Outline {
    let open = 1.0 - lid;
    if kind == Eyes::Line || open < 0.25 {
        return bar(EYE_WIDTH, 0.0);
    }
    let shape = match kind {
        Eyes::X | Eyes::Line => MODEL.eyes[index]
            .outline
            .iter()
            .map(|[u, v]| (*u, *v))
            .collect(),
        Eyes::Star => star(),
        Eyes::Heart => heart(),
        Eyes::Happy => bar(EYE_WIDTH + 4.0, 30.0),
    };
    let (sin, cos) = twist.sin_cos();
    shape
        .into_iter()
        .map(|(u, v)| (u * cos - v * sin, (u * sin + v * cos) * open))
        .collect()
}

/// One view of the robot as closed outlines.
pub fn outlines(look: &Look) -> Vec<Outline> {
    outlines_on(look, |outline| outline)
}

/// [`outlines`] with every outline passed through `finish` before one is cut
/// with another. Rounding belongs here: two outlines that share an edge still
/// share it afterward, and no hairline opens between them.
pub fn outlines_on(look: &Look, finish: impl Fn(Outline) -> Outline) -> Vec<Outline> {
    static ANCHORS: LazyLock<[View; 2]> = LazyLock::new(|| {
        let rest = MODEL.rest;
        [
            rotation(rest),
            rotation(Pose {
                yaw: -rest.yaw,
                roll: -rest.roll,
                ..rest
            }),
        ]
    });
    let model = &*MODEL;
    let view = rotation(look.pose);
    let by = Weights {
        rest: nearness(&view, &ANCHORS[0]),
        mirrored: nearness(&view, &ANCHORS[1]),
    };
    let at = |outline: Outline, z: f64| -> Outline {
        outline
            .into_iter()
            .map(|(u, v)| project(&view, u, v, z))
            .collect()
    };
    let across = |shift: &dyn Fn(usize) -> [f64; 2], z: f64, inset: f64| {
        let (su, sv) = (
            1.0 - inset / model.half_width,
            1.0 - inset / model.half_height,
        );
        let outline = corrected(&model.face, shift, by)
            .into_iter()
            .map(|(u, v)| (u * su, v * sv))
            .collect();
        at(outline, z)
    };

    // Where the camera stands, seen from the head: it decides which faces show.
    let distance = model.camera.distance;
    let eye_x = view[6] * distance;
    let eye_z = view[8] * distance - model.depth / 2.0;
    let opening = |clearance: f64, share: f64| smooth(clearance / distance / share);

    let edge = BACK_EDGE * (1.0 - by.rest.max(by.mirrored));
    let front = across(&|i| [model.face[i][2], model.face[i][3]], 0.0, 0.0);
    let back = across(&|i| model.back[i], -model.depth, edge);
    let mut shell = front.clone();
    for layer in &model.waist {
        shell.extend(across(&|i| layer.shift[i], layer.z, 0.0));
    }
    shell.extend(across(&|i| model.back[i], edge - model.depth, 0.0));
    shell.extend(across(
        &|i| model.back[i],
        edge * 0.3 - model.depth,
        edge * 0.3,
    ));
    shell.extend(back.iter().copied());
    let head_view = hull(shell);
    let head = finish(head_view.clone());

    let mut out: Vec<Outline> = Vec::new();
    let facing = if eye_z > 0.0 {
        out.push(finish(front.clone()));
        let visor = |i: usize| [model.visor[i][2], model.visor[i][3]];
        out.push(finish(at(corrected(&model.visor, visor, by), 0.0)));
        if let Some(screen) = &look.screen {
            let center = model.eyes[0].at[1];
            for outline in screen {
                let placed = outline.iter().map(|(u, v)| (*u, v + center)).collect();
                out.push(finish(at(placed, 0.0)));
            }
        } else {
            for (index, place) in model.eyes.iter().enumerate() {
                let twin = model.eyes[1 - index].shift;
                let u =
                    place.at[0] + by.rest * place.shift[0] - by.mirrored * twin[0] + look.gaze.0;
                let v =
                    place.at[1] + by.rest * place.shift[1] + by.mirrored * twin[1] + look.gaze.1;
                let shape = eye(look.eyes, index, look.lids[index], look.twist)
                    .into_iter()
                    .map(|(du, dv)| (u + du, v + dv))
                    .collect();
                out.push(finish(at(shape, 0.0)));
            }
        }
        Some(front)
    } else if eye_z < -model.depth {
        out.push(finish(back.clone()));
        // Read from behind, so it runs against the front's own direction.
        for outline in &look.note {
            let placed = outline.iter().map(|(u, v)| (-u, *v)).collect();
            out.push(finish(at(placed, -model.depth)));
        }
        Some(back)
    } else {
        None
    };

    let clearance = if eye_z > 0.0 {
        eye_z
    } else {
        -model.depth - eye_z
    };
    let face = facing
        .as_ref()
        .map(|facing| finish(grow(facing, model.gap.face * opening(clearance, OPENING))));
    let mut cuts: Vec<Outline> = face.into_iter().collect();

    let ear = &model.ear;
    for side in [-1.0, 1.0] {
        let (own, twin) = if side < 0.0 {
            (&ear.near, &ear.far)
        } else {
            (&ear.far, &ear.near)
        };
        let clearance = side * eye_x - model.half_width;
        // Seen along the wall, an ear stands off it by the gap. It meets the
        // wall as its side turns into view and the gap moves onto the wall.
        let foot = if clearance > 0.0 {
            model.gap.far * (1.0 - opening(clearance, OPENING))
        } else {
            0.0
        };
        let mut points = Vec::with_capacity(ear.outline.len() * 2);
        for (layer, stand) in [ear.stand, foot].into_iter().enumerate() {
            let x = side
                * (model.half_width
                    + stand
                    + by.rest * own.out[layer]
                    + by.mirrored * twin.out[layer]);
            for (index, [z, y]) in ear.outline.iter().enumerate() {
                let (own, twin) = (own.shift[layer][index], twin.shift[layer][index]);
                points.push(project(
                    &view,
                    x,
                    y + by.rest * own[1] + by.mirrored * twin[1],
                    z + by.rest * own[0] + by.mirrored * twin[0],
                ));
            }
        }
        let shell_view = hull(points);
        let shell = finish(shell_view.clone());
        if clearance <= 0.0 {
            // Behind the head: the head and its gap cover the near part.
            out.extend(without(shell, &[finish(grow(&head_view, model.gap.far))]));
            continue;
        }
        let fence = facing
            .as_ref()
            .map(|facing| finish(grow(facing, model.gap.far)));
        out.extend(without(shell, fence.as_slice()));
        cuts.push(finish(grow(
            &shell_view,
            model.gap.near * opening(clearance, SOCKET_OPENING),
        )));
    }

    // The wall is the head without the face, the ear and their gaps.
    out.extend(without(head, &cuts));
    out.retain(|outline| outline.len() > 2);
    out
}

/// The outline of the whole robot, without gaps: the ground it stands on when
/// it passes in front of a drawing.
pub fn silhouette(look: &Look) -> Outline {
    hull(outlines(look).concat())
}

/// Closed outlines as path data, placed by `to`. Fill it with `evenodd`.
pub fn path(outlines: &[Outline], digits: usize, to: impl Fn(Point) -> Point) -> String {
    let mut d = String::new();
    for outline in outlines {
        let mut last = String::new();
        let mut open = false;
        for point in outline {
            let (x, y) = to(*point);
            let step = format!("{} {}", number(x, digits), number(y, digits));
            if step == last {
                continue;
            }
            d.push(if open { 'L' } else { 'M' });
            d.push_str(&step);
            open = true;
            last = step;
        }
        d.push('Z');
    }
    d
}

/// The shortest text of a coordinate: no trailing zeros and no negative zero.
fn number(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    let text = if digits > 0 {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" { "0" } else { text }.to_string()
}

/// `text` in the eyes' own strokes about the origin, as large as `width` and
/// `height` allow. A character without a letter is left out.
pub fn lettering(text: &str, width: f64, height: f64) -> Vec<Outline> {
    const HEIGHT: f64 = 63.0;
    const SPACE: f64 = 9.0;
    let set: Vec<&Letter> = text
        .to_uppercase()
        .chars()
        .filter_map(|letter| LETTERS.get(&letter))
        .collect();
    let total = set
        .iter()
        .map(|letter| letter.width + SPACE)
        .sum::<f64>()
        .max(SPACE + 1.0)
        - SPACE;
    let scale = (width / total).min(height / HEIGHT);
    let mut left = -total / 2.0;
    let mut out = Vec::new();
    for letter in set {
        out.extend(letter.outlines.iter().map(|outline| {
            outline
                .iter()
                .map(|[x, y]| ((left + x) * scale, y * scale))
                .collect()
        }));
        left += letter.width + SPACE;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Recorded {
        pose: Pose,
        #[serde(default)]
        eyes: Eyes,
        #[serde(default)]
        lids: [f64; 2],
        #[serde(default)]
        gaze: [f64; 2],
        #[serde(default)]
        twist: f64,
        text: Option<String>,
        d: String,
    }

    /// The site draws the same robot. Its engine writes this file.
    #[test]
    fn both_engines_draw_the_same_robot() {
        let recorded: Vec<Recorded> =
            serde_json::from_str(include_str!("../../assets/robot-poses.json")).expect("poses");
        assert!(recorded.len() > 12);
        for (index, row) in recorded.iter().enumerate() {
            let look = Look {
                eyes: row.eyes,
                lids: row.lids,
                gaze: (row.gaze[0], row.gaze[1]),
                twist: row.twist,
                screen: row.text.as_deref().map(|text| lettering(text, 206.0, 66.0)),
                note: lettering("TODO", 170.0, 56.0),
                ..Look::at(row.pose)
            };
            let own = path(&outlines(&look), 1, |point| point);
            let share = difference(&coverage(&own), &coverage(&row.d));
            assert!(share < 0.0005, "view {index} differs by {share:.5}");
        }
    }

    /// Coverage of one path on the artboard, from 0 to 255 for each pixel.
    fn coverage(d: &str) -> Vec<u8> {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"512\" height=\"512\" viewBox=\"0 0 512 512\"><path fill-rule=\"evenodd\" d=\"{d}\"/></svg>"
        );
        let (rgba, _, _) = crate::raster::rasterize_rgba(&svg, 2.0).expect("raster");
        rgba.as_chunks::<4>().0.iter().map(|px| px[3]).collect()
    }

    /// Ink that only one of two drawings has, as a share of the ink of `b`.
    fn difference(a: &[u8], b: &[u8]) -> f64 {
        let wrong: u64 = a
            .iter()
            .zip(b)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        let ink: u64 = b.iter().map(|b| u64::from(*b)).sum();
        wrong as f64 / ink as f64
    }

    #[test]
    fn the_artwork_is_the_robot_at_rest() {
        let artwork = include_str!("../../assets/gitdebt-logo.svg");
        let start = artwork.find(" d=\"").expect("path") + 4;
        let end = start + artwork[start..].find('"').expect("path end");
        let logo = coverage(&artwork[start..end]);
        let share = |view: &str| difference(&coverage(view), &logo);
        let still = path(&outlines(&Look::at(rest())), 2, |point| point);
        assert!(share(&still) < 0.007, "differs by {:.4}", share(&still));

        let turned = Pose {
            yaw: rest().yaw - 0.1,
            ..rest()
        };
        let turned = path(&outlines(&Look::at(turned)), 2, |point| point);
        assert!(share(&turned) > 0.05, "the check would pass any head");
    }

    #[test]
    fn every_view_stays_on_the_artboard() {
        for step in 0..72 {
            for pitch in [-0.5, 0.0, 0.5] {
                let look = Look::at(Pose {
                    yaw: f64::from(step) * PI / 36.0,
                    pitch,
                    roll: 0.0,
                });
                for (x, y) in outlines(&look).concat() {
                    assert!((-20.0..532.0).contains(&x) && (-20.0..532.0).contains(&y));
                }
            }
        }
    }

    #[test]
    fn coordinates_are_short() {
        assert_eq!(number(-0.04, 1), "0");
        assert_eq!(number(12.0, 1), "12");
        assert_eq!(number(120.0, 0), "120");
        assert_eq!(number(2.4567, 2), "2.46");
    }
}
