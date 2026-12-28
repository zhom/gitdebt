import assert from "node:assert/strict";
import { test } from "node:test";

import { layoutSheet, SHEET_WIDTH, traceIn } from "../src/lib/readme-sheet.ts";

const card = (line) => ({ line, url: `https://x.dev/api/stats?n=${line}` });
const badge = (line) => ({ line, url: `https://img.shields.io/badge/${line}` });

function inside(layout, pictures) {
  assert.deepEqual(
    layout.frames.map((frame) => frame.picture).toSorted((a, b) => a - b),
    pictures.map((_, index) => index),
    "every picture has one frame",
  );
  for (const mark of [...layout.bars, ...layout.frames]) {
    assert.ok(mark.x >= 0 && mark.x + mark.width <= SHEET_WIDTH, "inside the sheet across");
    assert.ok(mark.y >= 0 && mark.y + (mark.height ?? 5) <= layout.height, "and down");
  }
}

test("text, headings and pictures stand in the order of the file", () => {
  const pictures = [badge(3), badge(3), card(7)];
  const layout = layoutSheet("h003500", pictures);
  inside(layout, pictures);
  const [heading, , text] = layout.bars;
  assert.equal(heading.heading, true);
  assert.ok(heading.y < layout.frames[0].y);
  assert.ok(layout.frames[0].y < text.y || layout.frames[0].y < layout.frames[2].y);
  assert.ok(layout.frames[0].width < layout.frames[2].width, "a badge is smaller than a card");
});

test("frames never land on each other", () => {
  const pictures = Array.from({ length: 40 }, (_, i) => (i % 3 ? badge(i + 1) : card(i + 1)));
  const { frames } = layoutSheet("0".repeat(40), pictures);
  frames.forEach((a, i) =>
    frames.slice(i + 1).forEach((b) => {
      const apart =
        a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
      assert.ok(apart, `${a.picture} and ${b.picture}`);
    }),
  );
});

test("a long README keeps every picture and stays a page", () => {
  const pictures = Array.from({ length: 24 }, (_, i) => card(i * 80 + 5));
  const layout = layoutSheet("h099999990".repeat(200), pictures);
  inside(layout, pictures);
  assert.ok(layout.height < 900, String(layout.height));
});

test("a README without images or text is an empty page", () => {
  assert.deepEqual(layoutSheet("", []), { height: 300, bars: [], frames: [] });
});

test("the trace of a replacement stays in its frame", () => {
  const frame = { picture: 0, x: 26, y: 40, width: 130, height: 58 };
  const { d, length } = traceIn(frame);
  const numbers = d.match(/[\d.]+/g).map(Number);
  for (let i = 0; i < numbers.length; i += 2) {
    assert.ok(numbers[i] > 26 && numbers[i] < 156 && numbers[i + 1] > 40 && numbers[i + 1] < 98);
  }
  assert.ok(length > 100 && length < 200);
});
