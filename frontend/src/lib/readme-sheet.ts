/**
 * A README as a small drawing of itself: a bar for each line of text, a heavier
 * one for a heading, and a frame for each picture, in the order of the file.
 *
 * Pure layout, in the drawing's own units. `scripts/readme-sheet.test.mjs`
 * runs it under `node --test`.
 */

export const SHEET_WIDTH = 320;
const MARGIN = 26;
const INNER = SHEET_WIDTH - 2 * MARGIN;
const MIN_HEIGHT = 300;
const MAX_HEIGHT = 460;

export type Bar = { x: number; y: number; width: number; heading: boolean };
export type Frame = {
  /** Which picture stands here. */
  picture: number;
  x: number;
  y: number;
  width: number;
  height: number;
};
export type SheetLayout = { height: number; bars: Bar[]; frames: Frame[] };

type Size = { width: number; height: number };
const BADGE: Size = { width: 27, height: 10 };
const GAP = 7;

/** Two cards in a row, or up to four when the file has very many. */
function cardSize(cards: number): Size {
  const row = cards > 30 ? 4 : cards > 10 ? 3 : 2;
  const width = Math.floor((INNER - GAP * (row - 1)) / row);
  return { width, height: Math.round(width * 0.58) };
}

type Block =
  | { kind: "heading" }
  | { kind: "text"; lengths: number[] }
  | { kind: "frames"; pictures: number[] };

/** A badge, an icon or a counter takes a small frame. A card takes a large one. */
const SMALL =
  /badge|shields\.io|icon|logo|komarev|emoji|flaticon|visitor|visitcount|counter|buymeacoffee|ko-fi|hits\./i;

/** By host and path. The options after them name icons and logos too. */
const isSmall = (url: string) => SMALL.test(url.split("?")[0]);

function blocksOf(outline: string, lines: number[]): Block[] {
  const at = new Map<number, number[]>();
  lines.forEach((line, picture) => at.set(line, [...(at.get(line) ?? []), picture]));
  const blocks: Block[] = [];
  const length = Math.max(outline.length, ...lines);
  for (let line = 1; line <= length; line += 1) {
    const here = at.get(line);
    const mark = outline[line - 1] ?? "0";
    const last = blocks.at(-1);
    if (mark === "h") blocks.push({ kind: "heading" });
    else if (mark !== "0" && !here) {
      if (last?.kind === "text") last.lengths.push(Number(mark));
      else blocks.push({ kind: "text", lengths: [Number(mark)] });
    }
    if (here) {
      const open = blocks.at(-1);
      if (open?.kind === "frames") open.pictures.push(...here);
      else blocks.push({ kind: "frames", pictures: [...here] });
    }
  }
  return blocks;
}

/** `cap` is the bars one paragraph may take, `k` squeezes the sheet downward. */
function place(blocks: Block[], sizes: Size[], cap: number, k: number): SheetLayout {
  const bars: Bar[] = [];
  const frames: Frame[] = [];
  let y = MARGIN;
  for (const block of blocks) {
    if (block.kind === "heading") {
      if (y > MARGIN) y += 6 * k;
      bars.push({ x: MARGIN, y, width: INNER * 0.42, heading: true });
      y += 14 * k;
    } else if (block.kind === "text") {
      const { lengths } = block;
      const shown = Math.min(cap, lengths.length);
      for (let row = 0; row < shown; row += 1) {
        const length = lengths[Math.floor((row * lengths.length) / shown)];
        bars.push({ x: MARGIN, y, width: (INNER * length) / 9, heading: false });
        y += 8 * k;
      }
      y += 5 * k;
    } else {
      let x = MARGIN;
      let row = 0;
      for (const picture of block.pictures) {
        const { width } = sizes[picture];
        const height = sizes[picture].height * k;
        if (x > MARGIN && x + width > MARGIN + INNER) {
          x = MARGIN;
          y += row + GAP * k;
          row = 0;
        }
        frames.push({ picture, x, y, width, height });
        x += width + GAP;
        row = Math.max(row, height);
      }
      y += row + 11 * k;
    }
  }
  return { height: Math.max(MIN_HEIGHT, Math.ceil(y + MARGIN - 8)), bars, frames };
}

/** The sheet of a README. However long the file is, every picture is on it. */
export function layoutSheet(
  outline: string,
  pictures: { line: number; url: string }[],
): SheetLayout {
  const blocks = blocksOf(
    outline,
    pictures.map((picture) => picture.line),
  );
  const small = pictures.map((picture) => isSmall(picture.url));
  const card = cardSize(small.filter((one) => !one).length);
  const sizes = small.map((one) => (one ? BADGE : card));
  for (const cap of [6, 4, 2, 1]) {
    const layout = place(blocks, sizes, cap, 1);
    if (layout.height <= MAX_HEIGHT) return layout;
  }
  // Then what matters least goes first: the text, and after it the headings.
  const kinds = [["frames", "heading", "text"], ["frames", "heading"], ["frames"]];
  let squeezed = place([], sizes, 1, 1);
  for (const kept of kinds) {
    const shown = blocks.filter((block) => kept.includes(block.kind));
    const k = MAX_HEIGHT / place(shown, sizes, 1, 1).height;
    squeezed = place(shown, sizes, 1, Math.max(0.5, Math.min(1, k)));
    if (k >= 0.5) break;
  }
  return squeezed;
}

/** A star history in miniature: what a replaced picture turns into. */
export function traceIn(frame: Frame): { d: string; length: number } {
  const inset = frame.height * 0.18;
  const left = frame.x + inset;
  const right = frame.x + frame.width - inset;
  const base = frame.y + frame.height - inset;
  const rise = frame.height - 2 * inset;
  const points = [
    [0, 0],
    [0.3, 0.1],
    [0.48, 0.34],
    [0.62, 0.42],
    [0.76, 0.8],
    [1, 1],
  ].map(([at, up]) => [left + (right - left) * at, base - rise * up]);
  const length = points
    .slice(1)
    .reduce((sum, [x, y], i) => sum + Math.hypot(x - points[i][0], y - points[i][1]), 0);
  return {
    d: `M${points.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L")}`,
    length: Math.ceil(length),
  };
}
