import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import { letteringBox, sheetWithout, splitAround } from "../src/lib/label-cut.ts";

const label = { text: "MAY 2026", x: 20, y: 100, size: 10 };

/** Whether the even-odd rule keeps a point: it is inside an odd number of boxes. */
function kept(path, x, y) {
  const boxes = [...path.matchAll(/M(\S+) (\S+)H(\S+)V(\S+)H/g)].map((match) =>
    match.slice(1).map(Number),
  );
  return boxes.filter(([x0, y0, x1, y1]) => x > x0 && x < x1 && y > y0 && y < y1).length % 2 === 1;
}

test("a line is cut where a label stands and nowhere else", () => {
  const path = sheetWithout(400, 200, [letteringBox(label)]);
  assert.equal(kept(path, 40, 96), false);
  assert.equal(kept(path, 120, 96), true);
  assert.equal(kept(path, 40, 130), true);
  // A stroke on the edge of the sheet keeps its whole width.
  assert.equal(kept(path, 0, 0), true);
  assert.equal(kept(path, 400, 200), true);
});

test("labels that overlap leave one gap", () => {
  const near = { ...label, x: 50 };
  const path = sheetWithout(400, 200, [letteringBox(label), letteringBox(near)]);
  for (const x of [25, 52, 60, 90]) assert.equal(kept(path, x, 96), false, String(x));
});

test("the anchor moves the box", () => {
  const start = letteringBox(label);
  const end = letteringBox({ ...label, anchor: "end" });
  const middle = letteringBox({ ...label, anchor: "middle" });
  assert.ok(end.x1 < start.x1 && middle.x0 < start.x0 && middle.x0 > end.x0);
});

test("a dimension line stops at both sides of its value", () => {
  const [[from, left], [right, to]] = splitAround(0, 300, { text: "7 MO", x: 150, y: 0, size: 13 });
  assert.deepEqual([from, to], [0, 300]);
  assert.ok(left < 150 && right > 150 && right - left < 50);
  // A line shorter than its value has no room for a line.
  const short = splitAround(0, 10, { text: "12 YR 11 MO", x: 5, y: 0, size: 13 });
  assert.deepEqual(short, [[0, 0], [10, 10]]);
});

test("no drawing letters with an outline in the color of the paper", () => {
  const root = new URL("../src/components/", import.meta.url);
  for (const name of readdirSync(root, { recursive: true })) {
    if (!/\.(tsx|astro)$/.test(name)) continue;
    const source = readFileSync(new URL(name, root), "utf8");
    assert.doesNotMatch(source, /paint-?order/i, name);
  }
});
