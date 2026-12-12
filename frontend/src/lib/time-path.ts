/**
 * A time series drawn up to a moment, and carried from one layout to another.
 *
 * A replay draws every trace only as far as the playhead, sixty times a
 * second, so the path is never rebuilt from its points while it plays: the
 * whole path is lettered once with the offset where each vertex ends, and a
 * frame is a slice of that string plus one segment to the head. A morph moves
 * every vertex from its old position to its new one, so it mixes two arrays of
 * the same length into a third and letters that.
 *
 * Pure and allocation-light, so the server render, the first client render and
 * every frame letter a path the same way.
 */

export type Polyline = { xs: ArrayLike<number>; ys: ArrayLike<number> };

/** Where a moment falls on a list of ascending vertex times. */
export type Cut = { index: number; fraction: number };

export type Point = { x: number; y: number };

/** A polyline's path data with the string offset after each vertex. */
export type IndexedPath = { d: string; ends: Uint32Array };

const vertex = (command: "M" | "L", x: number, y: number) =>
  `${command}${x.toFixed(2)} ${y.toFixed(2)}`;

/**
 * The segment a moment falls in and how far along it, or null before the
 * first vertex. A moment at or past the last vertex is the last vertex.
 */
export function cutAt(times: ArrayLike<number>, at: number): Cut | null {
  const last = times.length - 1;
  if (last < 0 || at < times[0]) return null;
  if (at >= times[last]) return { index: last, fraction: 0 };
  let lo = 0;
  let hi = last;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (times[mid] <= at) lo = mid;
    else hi = mid;
  }
  const span = times[hi] - times[lo];
  return { index: lo, fraction: span > 0 ? (at - times[lo]) / span : 0 };
}

/** A value list read at a cut, interpolated between the two around it. */
export function valueAt(values: ArrayLike<number>, cut: Cut): number {
  const next = Math.min(values.length - 1, cut.index + 1);
  return values[cut.index] + (values[next] - values[cut.index]) * cut.fraction;
}

/** The point of a polyline at a cut. */
export function pointAt(line: Polyline, cut: Cut): Point {
  return { x: valueAt(line.xs, cut), y: valueAt(line.ys, cut) };
}

/** Path data for a whole polyline, with every vertex's end offset. */
export function indexedPath(line: Polyline): IndexedPath {
  const count = line.xs.length;
  const ends = new Uint32Array(count);
  let d = "";
  for (let i = 0; i < count; i += 1) {
    d += (i === 0 ? "" : " ") + vertex(i === 0 ? "M" : "L", line.xs[i], line.ys[i]);
    ends[i] = d.length;
  }
  return { d, ends };
}

/** The path from the first vertex to the head at `cut`. */
export function prefixPath(path: IndexedPath, cut: Cut, head: Point): string {
  const through = path.d.slice(0, path.ends[cut.index]);
  return cut.fraction > 0 ? `${through} ${vertex("L", head.x, head.y)}` : through;
}

/**
 * The same, lettered from the points rather than sliced: a morphing polyline
 * has no lettered string to slice, because every vertex moves every frame.
 */
export function partialPath(line: Polyline, cut: Cut, head: Point): string {
  let d = "";
  for (let i = 0; i <= cut.index; i += 1) {
    d += (i === 0 ? "" : " ") + vertex(i === 0 ? "M" : "L", line.xs[i], line.ys[i]);
  }
  return cut.fraction > 0 ? `${d} ${vertex("L", head.x, head.y)}` : d;
}

/** Every value of `from` carried `t` of the way to `to`, written into `out`. */
export function mixInto(
  out: Float64Array,
  from: ArrayLike<number>,
  to: ArrayLike<number>,
  t: number,
): Float64Array {
  for (let i = 0; i < out.length; i += 1) out[i] = from[i] + (to[i] - from[i]) * t;
  return out;
}
