import type { Box } from "./trace-marks.ts";

/**
 * Gaps in a drawing's lines for its lettering.
 *
 * Lettering that stands on a line needs the line cut under it. An outline in
 * the color of the paper does that only while the paper has the color the
 * outline was given: a browser or an extension that recolors the page treats
 * the two differently, and the outline turns into a light blot around the
 * text. So the lines are clipped. The gap is a shape and has no color.
 *
 * Pure, so the server and the browser cut the same gaps.
 */

export type Lettering = {
  text: string;
  x: number;
  /** The baseline. */
  y: number;
  size: number;
  anchor?: "start" | "middle" | "end";
  /** Width of a character as a share of the size, with its tracking. */
  advance?: number;
};

/** Format 1452 is condensed: 0.46em on average, and 0.08em of tracking. */
const DRAFT_ADVANCE = 0.56;
/** What a line keeps clear of the lettering on each side. */
const CLEARANCE = 3;

export function letteringWidth({ text, size, advance = DRAFT_ADVANCE }: Lettering): number {
  return text.length * size * advance;
}

/** The box a line has to stay out of. */
export function letteringBox(lettering: Lettering): Box {
  const { x, y, size, anchor = "start" } = lettering;
  const width = letteringWidth(lettering);
  const left = anchor === "start" ? x : anchor === "end" ? x - width : x - width / 2;
  return {
    x0: left - CLEARANCE,
    y0: y - size * 0.76 - CLEARANCE,
    x1: left + width + CLEARANCE,
    y1: y + CLEARANCE,
  };
}

const touch = (a: Box, b: Box) =>
  a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;

const around = (a: Box, b: Box): Box => ({
  x0: Math.min(a.x0, b.x0),
  y0: Math.min(a.y0, b.y0),
  x1: Math.max(a.x1, b.x1),
  y1: Math.max(a.y1, b.y1),
});

/** Two gaps that overlap are one gap: the even-odd rule fills an overlap. */
function apart(boxes: Box[]): Box[] {
  const out: Box[] = [];
  for (const box of boxes) {
    let next = box;
    for (let index = out.findIndex((other) => touch(other, next)); index >= 0; ) {
      next = around(next, out[index]);
      out.splice(index, 1);
      index = out.findIndex((other) => touch(other, next));
    }
    out.push(next);
  }
  return out;
}

const outline = ({ x0, y0, x1, y1 }: Box) =>
  `M${x0.toFixed(1)} ${y0.toFixed(1)}H${x1.toFixed(1)}V${y1.toFixed(1)}H${x0.toFixed(1)}Z`;

/** The sheet without the boxes, as a path for `clip-rule="evenodd"`. */
export function sheetWithout(width: number, height: number, boxes: Box[]): string {
  // The sheet is drawn larger than it is, so its own edge clips no stroke.
  const sheet = { x0: -20, y0: -20, x1: width + 20, y1: height + 20 };
  return [sheet, ...apart(boxes)].map(outline).join("");
}

/**
 * From the level a value is centered on down to the baseline of the date under
 * it, so that the two never touch.
 */
export function stampDrop(valueSize: number, stampSize: number): number {
  return Math.round(valueSize * 0.32 + 7 + stampSize * 0.72);
}

/** The two halves of a line from `x0` to `x1` with a value lettered on it. */
export function splitAround(
  x0: number,
  x1: number,
  value: Lettering,
): [[number, number], [number, number]] {
  const middle = (x0 + x1) / 2;
  const half = Math.min((x1 - x0) / 2, letteringWidth(value) / 2 + CLEARANCE * 2);
  return [
    [x0, middle - half],
    [middle + half, x1],
  ];
}
