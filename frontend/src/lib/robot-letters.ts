/**
 * Lettering for the robot's visor and the back of its head.
 *
 * The letters are strokes of the eyes' own weight, stored as outlines, so they
 * turn with the head like everything else on it. They are apart from
 * `robot.ts` because most pages never show them.
 */
import letters from "../../../assets/robot-letters.json" with { type: "json" };
import type { Outline, Point } from "./robot.ts";

type Letter = { width: number; outlines: number[][][] };

/** Cap height of the stored letters, and the space between two of them. */
const HEIGHT = 63;
const SPACE = 9;

/** `text` about the origin, as large as `width` and `height` allow. */
export function lettering(text: string, width: number, height: number): Outline[] {
  const known = letters as Record<string, Letter | undefined>;
  const set = [...text.toUpperCase()].flatMap((letter) => known[letter] ?? []);
  const total = set.reduce((sum, letter) => sum + letter.width + SPACE, -SPACE);
  const scale = Math.min(width / Math.max(1, total), height / HEIGHT);
  let left = -total / 2;
  return set.flatMap((letter) => {
    const from = left;
    left += letter.width + SPACE;
    return letter.outlines.map((outline) =>
      outline.map(([x, y]): Point => [(from + x) * scale, y * scale]),
    );
  });
}
