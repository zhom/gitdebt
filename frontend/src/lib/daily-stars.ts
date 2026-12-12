/**
 * One reading per starred day, from `GET /api/repos/{owner}/{repo}/stars.json`.
 *
 * The analyze payload carries a thinned series: enough to draw the whole
 * history, a reading every week or two. A short window and the question "how
 * many that day" need every day, so the chart fetches the export once, the
 * first time a reader reaches for it, and reads from it from then on.
 *
 * A day with no row is a day nobody starred: the total holds and the gain is
 * zero. Nothing here interpolates.
 */

import { isDay } from "./chart-range.ts";

export type DailyStars = { date: string; total: number; delta: number };

function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

/**
 * Narrow the export body at the boundary. A body without a usable series is
 * null, never a partial one: an incomplete repository's export is empty.
 */
export function parseDailyStars(body: unknown): DailyStars[] | null {
  const series = (body as { series?: unknown } | null)?.series;
  if (!Array.isArray(series)) return null;
  const rows: DailyStars[] = [];
  for (const row of series) {
    const { date, total, delta } = (row ?? {}) as Record<string, unknown>;
    if (typeof date !== "string" || !isDay(date) || !isCount(total)) continue;
    rows.push({ date, total, delta: typeof delta === "number" ? delta : 0 });
  }
  rows.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));
  return rows.length >= 2 ? rows : null;
}

/** Stars gained on each day that has any, keyed by `YYYY-MM-DD`. */
export function gainsByDay(rows: readonly DailyStars[]): Map<string, number> {
  return new Map(rows.map((row) => [row.date, row.delta]));
}

export type Reading = {
  /** `YYYY-MM-DD` */
  date: string;
  total: number;
  /** Stars gained that day; null when only the thinned series is loaded,
   *  or when the day is not one to state. */
  gained: number | null;
  /** The day a rebased total counts from, or null for the running total. */
  since: string | null;
};

function formatDay(day: string, month: "long" | "short"): string {
  return new Date(`${day.slice(0, 10)}T00:00:00Z`).toLocaleDateString("en-US", {
    month,
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

const count = (value: number) => Math.round(value).toLocaleString("en-US");

/** The reading as its three parts, ready to letter on one short line. */
export function readingParts(reading: Reading, unit: string, month: "long" | "short" = "short") {
  const since = reading.since ? ` since ${formatDay(reading.since, month)}` : "";
  return {
    date: formatDay(reading.date, month),
    total: `${count(reading.total)} ${unit}${since}`,
    gained: reading.gained === null ? null : `+${count(reading.gained)} that day`,
  };
}

/** The reading as one sentence, for the live region. */
export function readingSentence(reading: Reading, unit: string): string {
  const parts = readingParts(reading, unit, "long");
  return parts.gained === null
    ? `${parts.date}: ${parts.total}.`
    : `${parts.date}: ${parts.total}, ${parts.gained}.`;
}
