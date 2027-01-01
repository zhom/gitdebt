/**
 * The robot in a terminal, and in the console of the browser.
 *
 * A view is filled into a grid of dots, and each block of two by four dots is
 * one braille character. A dot is about square in every terminal.
 */
import { ARTBOARD, REST, robotOutlines, type Eyes, type Look, type Outline, type Pose } from "./robot.ts";

/** The part of the artboard that a view can reach. */
const TOP = 66;
const HEIGHT = 380;
/** Bit of each dot of a braille character, by row and column. */
const BITS = [
  [0x01, 0x08],
  [0x02, 0x10],
  [0x04, 0x20],
  [0x40, 0x80],
] as const;

/** One view as lines of text, `columns` characters wide. */
export function brailleView(look: Look, columns: number): string[] {
  const dot = ARTBOARD / (columns * 2);
  const lines = Math.ceil(HEIGHT / dot / 4);
  const cells = Array.from({ length: lines }, () => new Uint8Array(columns));
  const outlines = robotOutlines(look);
  for (let row = 0; row < lines * 4; row += 1) {
    const y = TOP + (row + 0.5) * dot;
    const crossings: number[] = [];
    for (const outline of outlines) {
      outline.forEach(([x, from], index) => {
        const [nextX, to] = outline[(index + 1) % outline.length];
        if (from <= y !== to <= y) crossings.push(x + ((y - from) / (to - from)) * (nextX - x));
      });
    }
    crossings.sort((a, b) => a - b);
    for (let pair = 0; pair + 1 < crossings.length; pair += 2) {
      const first = Math.ceil(crossings[pair] / dot - 0.5);
      const last = Math.ceil(crossings[pair + 1] / dot - 0.5);
      for (let column = Math.max(0, first); column < Math.min(columns * 2, last); column += 1) {
        cells[row >> 2][column >> 1] |= BITS[row % 4][column % 2];
      }
    }
  }
  return cells.map((line) =>
    [...line]
      .map((bits) => (bits ? String.fromCodePoint(0x2800 + bits) : " "))
      .join("")
      .trimEnd(),
  );
}

/** The logo as text, without empty lines around it. */
export function brailleLogo(columns: number): string {
  const lines = brailleView({ pose: REST }, columns);
  const filled = lines.map((line) => line !== "");
  return lines.slice(filled.indexOf(true), filled.lastIndexOf(true) + 1).join("\n");
}

export type TerminalFilm = {
  /** Lines of every view, so that the next one can be drawn over it. */
  height: number;
  views: string[];
  /** Index of a view, and how long it stays, in milliseconds. */
  cuts: [number, number][];
};

const FRAME_MS = 70;
const FACING: Pose = { yaw: 0, pitch: 0, roll: 0 };
const ease = (t: number) => t * t * (3 - 2 * t);

const between = (from: Pose, to: Pose, t: number): Pose => ({
  yaw: from.yaw + (to.yaw - from.yaw) * t,
  pitch: from.pitch + (to.pitch - from.pitch) * t,
  roll: from.roll + (to.roll - from.roll) * t,
});

/** What `curl gitdebt.com/robot` plays. It opens and ends on the logo. */
export function terminalFilm(
  columns: number,
  lettering: (text: string, width: number, height: number) => Outline[],
): TerminalFilm {
  const views: string[] = [];
  const cuts: [number, number][] = [];
  let height = 0;
  const hold = (look: Look, ms: number) => {
    const lines = brailleView(look, columns);
    height = lines.length;
    const view = lines.join("\n");
    const known = views.indexOf(view);
    cuts.push([known < 0 ? views.push(view) - 1 : known, ms]);
  };
  const move = (ms: number, at: (t: number) => Look) => {
    const count = Math.round(ms / FRAME_MS);
    for (let frame = 1; frame <= count; frame += 1) hold(at(frame / count), FRAME_MS);
  };
  const blink = (look: Look) => {
    for (const lid of [0.5, 1, 0.5]) hold({ ...look, lids: [lid, lid] }, FRAME_MS);
  };
  const say = (text: string) => ({ pose: FACING, screen: lettering(text, 206, 66) });
  const note = lettering("TODO", 170, 56);
  const spin = (from: Pose, eyes: Eyes) =>
    move(1700, (t) => {
      const pose = between(from, REST, ease(t));
      return {
        pose: { ...pose, yaw: pose.yaw + Math.PI * 2 * ease(t) },
        eyes: ease(t) < 0.5 ? eyes : "x",
        note,
      };
    });
  const rest: Look = { pose: REST };

  hold(rest, 900);
  blink(rest);
  hold(rest, 500);
  move(500, (t) => ({ pose: between(REST, FACING, ease(t)), lids: [t, t] }));
  hold(say("HI!"), 1300);
  blink({ pose: FACING });
  const starry: Look = { pose: FACING, eyes: "star" };
  hold(starry, 300);
  move(900, (t) => ({
    ...starry,
    pose: { ...FACING, pitch: -0.2 * Math.abs(Math.sin(t * Math.PI * 2)) },
  }));
  spin(FACING, "star");
  hold(rest, 500);
  move(400, (t) => ({
    pose: between(REST, { yaw: -REST.yaw, pitch: REST.pitch, roll: -REST.roll }, ease(t)),
  }));
  const other: Look = { pose: { yaw: -REST.yaw, pitch: REST.pitch, roll: -REST.roll }, eyes: "heart" };
  hold(other, 1100);
  spin(other.pose, "heart");
  hold(rest, 700);
  blink(rest);
  hold(rest, 0);
  return { height, views, cuts };
}
