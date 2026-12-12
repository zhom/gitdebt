import assert from "node:assert/strict";
import { test } from "node:test";

import { cubicBezier, easeDraw } from "../src/lib/motion.ts";
import { approach, spreadLabels } from "../src/lib/race-labels.ts";
import {
  FINISHED,
  SWEEP_MS,
  advance,
  keyStep,
  pause,
  play,
  seek,
} from "../src/lib/replay-clock.ts";
import {
  cutAt,
  indexedPath,
  mixInto,
  partialPath,
  pointAt,
  prefixPath,
  valueAt,
} from "../src/lib/time-path.ts";
import { ageTicks, dateTicks } from "../src/lib/time-ticks.ts";

const line = { xs: [0, 10, 20, 30], ys: [100, 80, 40, 0] };
const times = [1000, 2000, 3000, 4000];

/* ── Paths drawn to a moment ─────────────────────────────────────────────── */

test("a moment before the first reading has no cut", () => {
  assert.equal(cutAt(times, 999), null);
  assert.equal(cutAt([], 5), null);
});

test("a cut names the segment and how far along it the moment falls", () => {
  assert.deepEqual(cutAt(times, 1000), { index: 0, fraction: 0 });
  assert.deepEqual(cutAt(times, 2500), { index: 1, fraction: 0.5 });
  assert.deepEqual(cutAt(times, 3999), { index: 2, fraction: 0.999 });
  // At or past the end, the cut is the last vertex itself.
  assert.deepEqual(cutAt(times, 4000), { index: 3, fraction: 0 });
  assert.deepEqual(cutAt(times, 9000), { index: 3, fraction: 0 });
});

test("a value list is read between the two readings around the cut", () => {
  assert.equal(valueAt([10, 20, 40], { index: 1, fraction: 0.25 }), 25);
  assert.equal(valueAt([10, 20, 40], { index: 2, fraction: 0 }), 40);
  assert.deepEqual(pointAt(line, { index: 1, fraction: 0.5 }), { x: 15, y: 60 });
});

test("a path is lettered once with every vertex's end", () => {
  const path = indexedPath(line);
  assert.equal(path.d, "M0.00 100.00 L10.00 80.00 L20.00 40.00 L30.00 0.00");
  assert.equal(path.d.slice(0, path.ends[0]), "M0.00 100.00");
  assert.equal(path.ends[3], path.d.length);
});

test("a prefix is the lettered path through the cut plus one segment to the head", () => {
  const path = indexedPath(line);
  const cut = { index: 1, fraction: 0.5 };
  const head = pointAt(line, cut);
  assert.equal(prefixPath(path, cut, head), "M0.00 100.00 L10.00 80.00 L15.00 60.00");
  // On a vertex, no zero-length segment is added.
  assert.equal(prefixPath(path, { index: 2, fraction: 0 }, pointAt(line, { index: 2, fraction: 0 })),
    "M0.00 100.00 L10.00 80.00 L20.00 40.00");
  // The whole path at the last vertex.
  assert.equal(prefixPath(path, { index: 3, fraction: 0 }, { x: 30, y: 0 }), path.d);
});

test("a morphing path letters the same string as a sliced one", () => {
  const path = indexedPath(line);
  for (const at of [1000, 1700, 2500, 3999, 4000]) {
    const cut = cutAt(times, at);
    const head = pointAt(line, cut);
    assert.equal(partialPath(line, cut, head), prefixPath(path, cut, head));
  }
});

test("a morph carries every value from one layout to the other", () => {
  const out = new Float64Array(3);
  mixInto(out, [0, 10, 20], [100, 10, -20], 0);
  assert.deepEqual([...out], [0, 10, 20]);
  mixInto(out, [0, 10, 20], [100, 10, -20], 0.5);
  assert.deepEqual([...out], [50, 10, 0]);
  mixInto(out, [0, 10, 20], [100, 10, -20], 1);
  assert.deepEqual([...out], [100, 10, -20]);
});

test("the draw easing starts and ends at rest and is symmetric", () => {
  assert.equal(easeDraw(0), 0);
  assert.equal(easeDraw(1), 1);
  assert.ok(Math.abs(easeDraw(0.5) - 0.5) < 1e-4);
  assert.ok(easeDraw(0.25) < 0.25);
  assert.ok(easeDraw(0.75) > 0.75);
  // Linear control points are the identity.
  const linear = cubicBezier(0, 0, 1, 1);
  for (const t of [0.1, 0.33, 0.9]) assert.ok(Math.abs(linear(t) - t) < 1e-4);
});

/* ── Labels ──────────────────────────────────────────────────────────────── */

test("labels are pushed apart to the pitch, in the order of their lines", () => {
  const placed = spreadLabels(
    [
      { key: "a", y: 100 },
      { key: "b", y: 101 },
      { key: "c", y: 300 },
    ],
    0,
    400,
    28,
  );
  assert.equal(placed.get("a"), 100);
  assert.equal(placed.get("b"), 128);
  assert.equal(placed.get("c"), 300);
});

test("labels are held inside the plot", () => {
  const placed = spreadLabels(
    [
      { key: "a", y: 395 },
      { key: "b", y: 399 },
      { key: "c", y: -40 },
    ],
    10,
    400,
    28,
  );
  assert.equal(placed.get("c"), 10);
  assert.equal(placed.get("b"), 400);
  assert.equal(placed.get("a"), 372);
});

test("labels swap slots when their lines cross", () => {
  const before = spreadLabels([{ key: "a", y: 200 }, { key: "b", y: 205 }], 0, 400, 28);
  const after = spreadLabels([{ key: "a", y: 205 }, { key: "b", y: 200 }], 0, 400, 28);
  assert.ok(before.get("a") < before.get("b"));
  assert.ok(after.get("b") < after.get("a"));
  // A tie keeps the caller's order, so the same inputs place the same way.
  const tie = spreadLabels([{ key: "b", y: 200 }, { key: "a", y: 200 }], 0, 400, 28);
  assert.ok(tie.get("b") < tie.get("a"));
});

test("a label approaches its slot without overshooting and then lands", () => {
  let y = 0;
  let previous = y;
  for (let frame = 0; frame < 120 && y !== 100; frame += 1) {
    y = approach(y, 100, 16, 90);
    assert.ok(y > previous && y <= 100);
    previous = y;
  }
  assert.equal(y, 100);
  // A frame of no time moves nothing; no time constant moves all the way.
  assert.equal(approach(40, 100, 0, 90), 40);
  assert.equal(approach(40, 100, 16, 0), 100);
});

/* ── The clock ───────────────────────────────────────────────────────────── */

test("the replay opens finished and plays from the start", () => {
  assert.deepEqual(FINISHED, { progress: 1, playing: false });
  assert.deepEqual(play(FINISHED), { progress: 0, playing: true });
  assert.deepEqual(play({ progress: 0.4, playing: false }), { progress: 0.4, playing: true });
});

test("the clock sweeps the sheet in the same time at any span, scaled by speed", () => {
  const half = advance({ progress: 0, playing: true }, SWEEP_MS / 2, 1);
  assert.equal(half.progress, 0.5);
  assert.equal(advance({ progress: 0, playing: true }, SWEEP_MS / 4, 2).progress, 0.5);
  assert.deepEqual(advance(half, SWEEP_MS, 1), FINISHED);
  // A paused clock does not move.
  const paused = pause(half);
  assert.equal(advance(paused, 1000, 2), paused);
});

test("seeking holds the playhead where it is put", () => {
  assert.deepEqual(seek(0.3), { progress: 0.3, playing: false });
  assert.deepEqual(seek(-1), { progress: 0, playing: false });
  assert.deepEqual(seek(2), { progress: 1, playing: false });
});

test("scrubber keys step a month, a page a year, and Home and End the ends", () => {
  const span = 10 * 365.25 * 86_400_000;
  const month = keyStep("ArrowRight", 0.5, span) - 0.5;
  assert.ok(Math.abs(month - 1 / 120) < 1e-9);
  assert.ok(Math.abs(keyStep("PageDown", 0.5, span) - (0.5 - 1 / 10)) < 1e-9);
  assert.equal(keyStep("Home", 0.5, span), 0);
  assert.equal(keyStep("End", 0.5, span), 1);
  assert.equal(keyStep("ArrowLeft", 0, span), 0);
  assert.equal(keyStep("Tab", 0.5, span), null);
});

/* ── Stations on the time axis ───────────────────────────────────────────── */

test("a date axis is stationed on calendar years inside its span", () => {
  const from = Date.UTC(2013, 4, 29);
  const to = Date.UTC(2026, 11, 11);
  const ticks = dateTicks(from, to, 7);
  assert.deepEqual(
    ticks.map((tick) => tick.label),
    ["2014", "2016", "2018", "2020", "2022", "2024", "2026"],
  );
  assert.ok(ticks.every((tick) => tick.at > from && tick.at < to));
  assert.equal(ticks[0].at, Date.UTC(2014, 0, 1));
  // Room for three: every five years.
  assert.deepEqual(dateTicks(from, to, 3).map((tick) => tick.label), ["2015", "2020", "2025"]);
});

test("a short date axis is stationed on months", () => {
  const ticks = dateTicks(Date.UTC(2025, 10, 15), Date.UTC(2026, 5, 2), 4);
  assert.deepEqual(ticks.map((tick) => tick.label), ["JAN 2026", "MAR 2026", "MAY 2026"]);
});

test("a timeline is stationed on ages since the first star", () => {
  const year = 365.25 * 86_400_000;
  assert.deepEqual(ageTicks(13.5 * year, 7).map((tick) => tick.label), [
    "2 YR",
    "4 YR",
    "6 YR",
    "8 YR",
    "10 YR",
    "12 YR",
  ]);
  assert.deepEqual(ageTicks(0.9 * year, 4).map((tick) => tick.label), ["3 MO", "6 MO", "9 MO"]);
  assert.deepEqual(ageTicks(0, 4), []);
});
