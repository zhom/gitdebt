import { comparisonPenIndices } from "@/lib/pens";

/** Kept as a triplet because build-time callers pass it straight to the
 *  provenance mark, which paints on a canvas and cannot read `oklch()`. */
export type RGB = readonly [number, number, number];

export type Pen = { stroke: string; rgb: RGB; dash?: string };

/**
 * The plotter set: eight pens, each with its own dash. The sRGB triplets are
 * the exact colours of `--pen-1` … `--pen-8` in globals.css, converted once so
 * that a canvas fill and a stroked path are the same ink rather than two
 * neighbouring inks that look like a mistake.
 */
export const PENS: readonly Pen[] = [
  { stroke: "var(--pen-1)", rgb: [40, 44, 47] },
  { stroke: "var(--pen-2)", rgb: [204, 41, 31], dash: "9 4" },
  { stroke: "var(--pen-3)", rgb: [26, 96, 158], dash: "1.5 3.5" },
  { stroke: "var(--pen-4)", rgb: [96, 124, 66], dash: "12 3.5 1.5 3.5" },
  { stroke: "var(--pen-5)", rgb: [162, 94, 43], dash: "4.5 4" },
  { stroke: "var(--pen-6)", rgb: [106, 88, 138], dash: "18 4" },
  { stroke: "var(--pen-7)", rgb: [30, 119, 119], dash: "1.5 3 9 3" },
  { stroke: "var(--pen-8)", rgb: [123, 111, 102], dash: "6 3 1.5 3 1.5 3" },
];

/**
 * Consumed at build time by the vs and compare pages, which hand the triplet to
 * `SeriesProvenance` so the provenance mark takes the same hue as the trace.
 * The name, the signature and the determinism are load-bearing there.
 */
export function comparisonColors(slugs: string[]): Map<string, RGB> {
  const colors = new Map<string, RGB>();
  for (const [slug, index] of comparisonPenIndices(slugs)) {
    colors.set(slug, PENS[index].rgb);
  }
  return colors;
}
