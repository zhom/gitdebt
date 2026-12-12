/**
 * Stations along a time axis: calendar years on a date axis, years since the
 * first star on a timeline. Each is a datum on the baseline, so the step is
 * chosen to letter as many as the sheet holds and no more.
 *
 * Calendar arithmetic is in UTC, like every date on the site.
 */

export type Tick = {
  /** Epoch ms on a date axis; ms since the first star on a timeline. */
  at: number;
  label: string;
};

const DAY_MS = 86_400_000;
const YEAR_MS = 365.25 * DAY_MS;
const MONTH_MS = YEAR_MS / 12;
const MONTHS = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
const YEAR_STEPS = [1, 2, 5, 10, 20];
const MONTH_STEPS = [1, 2, 3, 6];

const pick = (steps: number[], units: number, maxCount: number) =>
  steps.find((step) => units / step <= maxCount) ?? steps[steps.length - 1];

/** Calendar stations strictly inside `(from, to)`. */
export function dateTicks(from: number, to: number, maxCount: number): Tick[] {
  if (!(to > from) || maxCount < 1) return [];
  const ticks: Tick[] = [];
  const first = new Date(from);
  const years = (to - from) / YEAR_MS;
  if (years >= 2) {
    const step = pick(YEAR_STEPS, years, maxCount);
    let year = Math.ceil((first.getUTCFullYear() + 1) / step) * step;
    for (; ; year += step) {
      const at = Date.UTC(year, 0, 1);
      if (at >= to) break;
      if (at > from) ticks.push({ at, label: String(year) });
    }
    return ticks;
  }
  const step = pick(MONTH_STEPS, (to - from) / MONTH_MS, maxCount);
  let month = first.getUTCFullYear() * 12 + first.getUTCMonth() + 1;
  month = Math.ceil(month / step) * step;
  for (; ; month += step) {
    const year = Math.floor(month / 12);
    const at = Date.UTC(year, month % 12, 1);
    if (at >= to) break;
    if (at > from) ticks.push({ at, label: `${MONTHS[month % 12]} ${year}` });
  }
  return ticks;
}

/** Ages since the first star, strictly inside `(0, span)`. */
export function ageTicks(span: number, maxCount: number): Tick[] {
  if (!(span > 0) || maxCount < 1) return [];
  const years = span / YEAR_MS;
  const [unit, size, steps] =
    years >= 2 ? (["YR", YEAR_MS, YEAR_STEPS] as const) : (["MO", MONTH_MS, MONTH_STEPS] as const);
  const step = pick([...steps], span / size, maxCount);
  const ticks: Tick[] = [];
  for (let n = step; n * size < span; n += step) {
    ticks.push({ at: n * size, label: `${n} ${unit}` });
  }
  return ticks;
}
