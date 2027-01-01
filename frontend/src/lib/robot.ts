/**
 * The logo as a solid.
 *
 * `assets/robot-model.json` holds a symmetric robot head and the camera that
 * the artwork is drawn from. Every view comes out as the artwork does: one path
 * in one flat ink, where faces are separated by gaps of one width. Fill it with
 * the `evenodd` rule.
 *
 * A drawn logo is never quite a true projection, so the model also carries a
 * small correction for each point. It is whole in the artwork's own pose, which
 * makes that view the logo itself, and it fades out as the head turns away.
 *
 * `backend/src/robot.rs` is the same code for generated media. The two answer
 * alike to a tenth of a unit, and `robot.test.mjs` and the Rust tests hold both
 * to `assets/robot-poses.json` and to the artwork.
 */
import model from "../../../assets/robot-model.json" with { type: "json" };

export type Pose = { yaw: number; pitch: number; roll: number };

/** What the visor shows. `x` is the artwork's own pair of eyes. */
export type Eyes = "x" | "star" | "heart" | "happy" | "line";

export type Look = {
  pose: Pose;
  eyes?: Eyes;
  /** 0 is open and 1 is shut, for the left and the right eye. */
  lids?: readonly [number, number];
  /** How far the eyes stand from their place on the visor, in units. */
  gaze?: readonly [number, number];
  /** Turn of each eye about its own center, in radians. */
  twist?: number;
  /** Outlines to show on the visor in place of the eyes, about its center. */
  screen?: readonly Outline[];
  /** Outlines cut into the back of the head, about its center. */
  note?: readonly Outline[];
};

export type Point = readonly [number, number];
export type Outline = readonly Point[];
type Polygon = Point[];
type Vector = readonly [number, number, number];

/** The pose of the artwork. */
export const REST: Pose = model.rest;

/** The artboard of the artwork, and of every view. */
export const ARTBOARD = 512;

const { camera, gap, depth, halfWidth, halfHeight, ear } = model;
/** Radius of the edge around the back. The artwork does not show it. */
const BACK_EDGE = 22;
/** Share of the camera distance over which a face opens its gap as it turns into view. */
const OPENING = 0.15;
/** The same for the gap that an ear cuts into its wall, which is needed sooner. */
const SOCKET_OPENING = 0.05;
const LID_THICKNESS = 18;
const EYE_WIDTH = 64;

const smooth = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * x * (x * (x * 6 - 15) + 10);
};

/** Row-major rotation: roll after pitch after yaw. */
function rotation({ yaw, pitch, roll }: Pose): number[] {
  const [cy, sy] = [Math.cos(yaw), Math.sin(yaw)];
  const [cp, sp] = [Math.cos(pitch), Math.sin(pitch)];
  const [cr, sr] = [Math.cos(roll), Math.sin(roll)];
  return [
    cr * cy - sr * sp * sy, -sr * cp, cr * sy + sr * sp * cy,
    sr * cy + cr * sp * sy, cr * cp, sr * sy - cr * sp * cy,
    -cp * sy, sp, cp * cy,
  ];
}

const REST_VIEW = rotation(REST);
const MIRRORED_VIEW = rotation({ yaw: -REST.yaw, pitch: REST.pitch, roll: -REST.roll });

/** 1 in the given view, 0 once the head has turned `fade` radians away from it. */
function nearness(view: number[], anchor: number[]): number {
  const trace = view.reduce((sum, value, index) => sum + value * anchor[index], 0);
  const angle = Math.acos(Math.min(1, Math.max(-1, (trace - 1) / 2)));
  return 1 - smooth(angle / model.fade);
}

function project(view: number[], [x, y, z]: Vector): Point {
  const forward = z + depth / 2;
  const depthward = view[6] * x + view[7] * y + view[8] * forward;
  const scale = camera.distance / (camera.distance - depthward);
  return [
    camera.x + (view[0] * x + view[1] * y + view[2] * forward) * scale,
    camera.y + (view[3] * x + view[4] * y + view[5] * forward) * scale,
  ];
}

function hull(points: Outline): Polygon {
  const sorted = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (ordered: Polygon) => {
    const chain: Polygon = [];
    for (const point of ordered) {
      while (chain.length > 1) {
        const [a, b] = [chain[chain.length - 2], chain[chain.length - 1]];
        const turn = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
        if (turn > 1e-9) break;
        chain.pop();
      }
      chain.push(point);
    }
    chain.pop();
    return chain;
  };
  return [...half(sorted), ...half(sorted.reverse())];
}

function area(polygon: Outline): number {
  return polygon.reduce((sum, [x, y], index) => {
    const [nx, ny] = polygon[(index + 1) % polygon.length];
    return sum + (x * ny - nx * y) / 2;
  }, 0);
}

/** `polygon` grown by `by` on every side. It has to be convex. */
function grow(polygon: Outline, by: number): Polygon {
  const side = area(polygon) > 0 ? 1 : -1;
  const count = polygon.length;
  const normals = polygon.map(([x, y], index): Point => {
    const [nx, ny] = polygon[(index + 1) % count];
    const length = Math.hypot(nx - x, ny - y) || 1;
    return [(side * (ny - y)) / length, (side * (x - nx)) / length];
  });
  return polygon.map(([x, y], index) => {
    const [before, after] = [normals[(index + count - 1) % count], normals[index]];
    const reach = by / Math.max(0.35, 1 + before[0] * after[0] + before[1] * after[1]);
    return [x + (before[0] + after[0]) * reach, y + (before[1] + after[1]) * reach];
  });
}

/** The part of `polygon` inside `window`, which has to be convex. */
function clip(polygon: Outline, window: Outline): Polygon {
  const side = area(window) > 0 ? 1 : -1;
  let kept: Outline = polygon;
  for (let index = 0; index < window.length && kept.length > 0; index += 1) {
    const [a, b] = [window[index], window[(index + 1) % window.length]];
    const inside = ([x, y]: Point) =>
      side * ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]));
    const next: Polygon = [];
    for (let at = 0; at < kept.length; at += 1) {
      const [from, to] = [kept[at], kept[(at + 1) % kept.length]];
      const [f, t] = [inside(from), inside(to)];
      if (f >= 0) next.push(from);
      if (f >= 0 !== t >= 0) {
        const share = f / (f - t);
        next.push([from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share]);
      }
    }
    kept = next;
  }
  return [...kept];
}

/** One stretch of an outline outside a window, and where on the window it starts and ends. */
type Run = { points: Point[]; from: number; to: number };

/**
 * `subject` without the part inside `window`, which has to be convex. A window
 * that lies whole inside comes back as a second outline: a hole.
 */
function subtract(subject: Outline, window: Outline): Outline[] {
  const count = window.length;
  const side = area(window) > 0 ? 1 : -1;
  const ends = window.map((a, index) => [a, window[(index + 1) % count]] as const);
  const depths = ([x, y]: Point) =>
    ends.map(([a, b]) => side * ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])));
  const inner = subject.map(depths);
  const outside = inner.map((depth) => depth.some((value) => value < 0));

  // Everything that happens on the way around: a corner outside, and each
  // crossing with its place on the window.
  type Event = { point: Point; cross?: "in" | "out"; place: number };
  const events: Event[] = [];
  subject.forEach((from, index) => {
    const next = (index + 1) % subject.length;
    const to = subject[next];
    if (outside[index]) events.push({ point: from, place: 0 });
    if (!outside[index] && !outside[next]) return;
    let [enter, leave, enterEdge, leaveEdge] = [0, 1, 0, 0];
    for (let edge = 0; edge < count; edge += 1) {
      const [f, t] = [inner[index][edge], inner[next][edge]];
      if (f < 0 && t < 0) return;
      const share = f / (f - t);
      if (f < 0 && share >= enter) [enter, enterEdge] = [share, edge];
      if (t < 0 && share <= leave) [leave, leaveEdge] = [share, edge];
    }
    if (enter >= leave) return;
    const crossing = (share: number, edge: number, cross: "in" | "out"): Event => {
      const point: Point = [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
      const [a, b] = ends[edge];
      const length = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const along = Math.hypot(point[0] - a[0], point[1] - a[1]) / length;
      return { point, cross, place: edge + Math.min(1, along) };
    };
    if (outside[index]) events.push(crossing(enter, enterEdge, "in"));
    if (outside[next]) events.push(crossing(leave, leaveEdge, "out"));
  });

  const start = events.findIndex((event) => event.cross === "out");
  if (start < 0) {
    if (events.length === 0) return [];
    const hole = clip(subject, window);
    return hole.length > 2 ? [subject, hole] : [subject];
  }
  const runs: Run[] = [];
  for (const event of [...events.slice(start), ...events.slice(0, start)]) {
    if (event.cross === "out") runs.push({ points: [], from: event.place, to: 0 });
    const run = runs[runs.length - 1];
    run.points.push(event.point);
    run.to = event.place;
  }

  // From the end of a run, follow the window to the start of the nearest one.
  const back = area(subject) > 0 === side > 0;
  const gone = (from: number, to: number) => (((back ? from - to : to - from) % count) + count) % count;
  const out: Outline[] = [];
  const left = new Set(runs);
  for (const first of runs) {
    if (!left.has(first)) continue;
    const outline: Point[] = [];
    let run = first;
    do {
      left.delete(run);
      outline.push(...run.points);
      const { to } = run;
      run = runs.reduce((near, next) => (gone(to, next.from) < gone(to, near.from) ? next : near));
      const reach = gone(to, run.from);
      let corner = back ? Math.floor(to) : Math.floor(to) + 1;
      while (Math.abs(to - corner) < reach) {
        outline.push(window[((corner % count) + count) % count]);
        corner += back ? -1 : 1;
      }
    } while (run !== first && left.has(run));
    out.push(outline);
  }
  return out;
}

/** `subject` without any of `cuts`, as outlines for the evenodd rule. */
function without(subject: Outline, cuts: readonly Outline[]): Outline[] {
  let parts: Outline[] = [subject];
  for (const [index, cut] of cuts.entries()) {
    const next = parts.map((part) => subtract(part, cut));
    // A second cut could cross a hole. Count the overlaps instead: each cut
    // takes its area out, and what two share is counted once more.
    if (index + 1 < cuts.length && next.some((rest) => rest.length > 1 && rest[0] === parts[0])) {
      const areas = cuts.map((area) => clip(subject, area));
      return [subject, ...areas, clip(areas[0], cuts[1])];
    }
    parts = next.flat();
  }
  return parts;
}

/** The two corrections of one outline, weighed. Its points mirror end to end. */
function corrected(
  outline: readonly (readonly number[])[],
  shift: readonly (readonly number[])[],
  rest: number,
  mirrored: number,
): Polygon {
  const last = outline.length - 1;
  return outline.map(([u, v], index) => {
    const [own, twin] = [shift[index], shift[last - index]];
    return [
      u + rest * own[0] - mirrored * twin[0],
      v + rest * own[1] + mirrored * twin[1],
    ];
  });
}

const FACE_SHIFT = model.face.map(([, , du, dv]) => [du, dv]);
const VISOR_SHIFT = model.visor.map(([, , du, dv]) => [du, dv]);

const STAR: Polygon = Array.from({ length: 10 }, (_, index) => {
  const angle = (index * Math.PI) / 5 - Math.PI / 2;
  const radius = index % 2 === 0 ? 43 : 19;
  return [radius * Math.cos(angle), radius * Math.sin(angle) + 2];
});

const HEART: Polygon = Array.from({ length: 28 }, (_, index) => {
  const t = (index * Math.PI) / 14;
  return [
    33 * Math.sin(t) ** 3,
    -(26 * Math.cos(t) - 10 * Math.cos(2 * t) - 4 * Math.cos(3 * t) - 2 * Math.cos(4 * t)) - 2,
  ];
});

/** A line with round ends, `width` long. A positive `rise` bends it upward. */
function bar(width: number, rise: number): Polygon {
  const half = LID_THICKNESS / 2;
  const reach = width / 2 - half;
  const steps = 8;
  const side = (sign: number) =>
    Array.from({ length: steps + 1 }, (_, index): Point => {
      const x = -reach + (2 * reach * index) / steps;
      const slope = (2 * rise * x) / (reach * reach);
      const length = Math.hypot(1, slope);
      return [
        x + (sign * half * -slope) / length,
        rise * ((x * x) / (reach * reach)) - rise / 2 + (sign * half) / length,
      ];
    });
  const cap = (end: number) => {
    const slope = (2 * rise * end * reach) / (reach * reach);
    const from = Math.atan2(1, -slope);
    return Array.from({ length: 5 }, (_, index): Point => {
      const angle = from - (end * Math.PI * (index + 1)) / 6;
      return [end * reach + half * Math.cos(angle), rise / 2 + half * Math.sin(angle)];
    });
  };
  return [...side(1), ...cap(1), ...side(-1).reverse(), ...cap(-1).reverse()];
}

function eye(kind: Eyes, index: number, lid: number, twist: number): Polygon {
  const open = 1 - lid;
  if (kind === "line" || open < 0.25) return bar(EYE_WIDTH, 0);
  const shape =
    kind === "x"
      ? (model.eyes[index].outline as unknown as Polygon)
      : { star: STAR, heart: HEART, happy: bar(EYE_WIDTH + 4, 30) }[kind];
  const [cos, sin] = [Math.cos(twist), Math.sin(twist)];
  return shape.map(([u, v]) => [u * cos - v * sin, (u * sin + v * cos) * open]);
}

/** One view of the robot as closed outlines. */
export function robotOutlines(look: Look): Outline[] {
  const view = rotation(look.pose);
  const rest = nearness(view, REST_VIEW);
  const mirrored = nearness(view, MIRRORED_VIEW);
  const at = (outline: Outline, z: number) => outline.map(([u, v]) => project(view, [u, v, z]));
  const across = (shift: number[][], z: number, inset = 0) => {
    const [su, sv] = [1 - inset / halfWidth, 1 - inset / halfHeight];
    return at(
      corrected(model.face, shift, rest, mirrored).map(([u, v]): Point => [u * su, v * sv]),
      z,
    );
  };

  // Where the camera stands, seen from the head: it decides which faces show.
  const eyeX = view[6] * camera.distance;
  const eyeZ = view[8] * camera.distance - depth / 2;
  const opening = (clearance: number, share = OPENING) =>
    smooth(clearance / camera.distance / share);

  const edge = BACK_EDGE * (1 - Math.max(rest, mirrored));
  const front = across(FACE_SHIFT, 0);
  const back = across(model.back, -depth, edge);
  const head = hull([
    ...front,
    ...model.waist.flatMap(({ z, shift }) => across(shift, z)),
    ...across(model.back, edge - depth),
    ...across(model.back, edge * 0.3 - depth, edge * 0.3),
    ...back,
  ]);

  const out: Outline[] = [];
  const facing = eyeZ > 0 ? front : eyeZ < -depth ? back : null;
  if (facing === front) {
    out.push(front, at(corrected(model.visor, VISOR_SHIFT, rest, mirrored), 0));
    if (look.screen) {
      const center = model.eyes[0].at[1];
      for (const outline of look.screen) {
        out.push(at(outline.map(([u, v]): Point => [u, v + center]), 0));
      }
    } else {
      const lids = look.lids ?? [0, 0];
      const gaze = look.gaze ?? [0, 0];
      model.eyes.forEach(({ at: place, shift }, index) => {
        const twin = model.eyes[1 - index].shift;
        const u = place[0] + rest * shift[0] - mirrored * twin[0] + gaze[0];
        const v = place[1] + rest * shift[1] + mirrored * twin[1] + gaze[1];
        const shape = eye(look.eyes ?? "x", index, lids[index], look.twist ?? 0);
        out.push(at(shape.map(([du, dv]): Point => [u + du, v + dv]), 0));
      });
    }
  } else if (facing === back) {
    out.push(back);
    // Read from behind, so it runs against the front's own direction.
    for (const outline of look.note ?? []) {
      out.push(at(outline.map(([u, v]): Point => [-u, v]), -depth));
    }
  }

  const face = facing && grow(facing, gap.face * opening(eyeZ > 0 ? eyeZ : -depth - eyeZ));
  const cuts = face ? [face] : [];

  for (const side of [-1, 1] as const) {
    const [own, twin] = side < 0 ? [ear.near, ear.far] : [ear.far, ear.near];
    const clearance = side * eyeX - halfWidth;
    // Seen along the wall, an ear stands off it by the gap. It meets the wall as
    // its side turns into view and the gap moves onto the wall.
    const foot = clearance > 0 ? gap.far * (1 - opening(clearance)) : 0;
    const shell = hull(
      [ear.stand, foot].flatMap((stand, layer) =>
        ear.outline.map(([z, y], index) =>
          project(view, [
            side * (halfWidth + stand + rest * own.out[layer] + mirrored * twin.out[layer]),
            y + rest * own.shift[layer][index][1] + mirrored * twin.shift[layer][index][1],
            z + rest * own.shift[layer][index][0] + mirrored * twin.shift[layer][index][0],
          ]),
        ),
      ),
    );
    if (clearance <= 0) {
      // Behind the head: the head and its gap cover the near part of the ear.
      out.push(...without(shell, [grow(head, gap.far)]));
      continue;
    }
    out.push(...without(shell, facing ? [grow(facing, gap.far)] : []));
    cuts.push(grow(shell, gap.near * opening(clearance, SOCKET_OPENING)));
  }

  // The wall is the head without the face, the ear and their gaps.
  out.push(...without(head, cuts));
  return out.filter((outline) => outline.length > 2);
}

/** Closed outlines as path data. Fill it with the `evenodd` rule. */
export function pathData(outlines: readonly Outline[], digits = 1): string {
  const round = 10 ** digits;
  const number = (value: number) => Math.round(value * round) / round;
  return outlines
    .map((outline) => {
      let d = "";
      let last = "";
      for (const [x, y] of outline) {
        const step = `${number(x)} ${number(y)}`;
        if (step === last) continue;
        d += `${d ? "L" : "M"}${step}`;
        last = step;
      }
      return `${d}Z`;
    })
    .join("");
}

/** One view of the robot as path data. */
export function robotView(look: Look, digits = 1): string {
  return pathData(robotOutlines(look), digits);
}
