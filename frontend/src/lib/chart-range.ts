/**
 * The window a star chart is read over, and the address that carries it.
 *
 * A page URL and an asset URL say the same thing in the same words: inclusive
 * `from`/`to` days, `rebase=1` to count from zero at the start of the window,
 * `log=1` and `type=timeline`. So a link copied from the page and a PNG saved
 * from it draw the same window, and the backend's 400 on a bad range can never
 * be reached from here: every value is validated when it is read.
 *
 * Pure and framework-free, so `scripts/chart-range.test.mjs` runs it under
 * `node --test`.
 */

export type ChartAxis = "date" | "timeline";

/** A calendar day, the only shape a range bound takes. */
export const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

export type ChartView = {
  /** First day shown, inclusive, or "" for the start of the series. */
  from: string;
  /** Last day shown, inclusive, or "" for the latest reading. */
  to: string;
  /** Count from zero at `from`. Always false when `from` is "". */
  rebase: boolean;
  log: boolean;
  axis: ChartAxis;
};

export const FULL_VIEW: ChartView = {
  from: "",
  to: "",
  rebase: false,
  log: false,
  axis: "date",
};

/** A real calendar day: `2025-02-31` matches the pattern and is not one. */
export function isDay(value: string): boolean {
  if (!DATE_RE.test(value)) return false;
  const at = Date.parse(`${value}T00:00:00Z`);
  return Number.isFinite(at) && new Date(at).toISOString().slice(0, 10) === value;
}

/** The UTC day an instant falls on. */
export function dayOf(at: number): string {
  return new Date(at).toISOString().slice(0, 10);
}

/**
 * Set a window, keeping the one rule a view cannot break: there is nothing to
 * count from without a start, so clearing `from` clears `rebase`.
 */
export function withRange(view: ChartView, from: string, to: string): ChartView {
  const [first, last] = from && to && from > to ? [to, from] : [from, to];
  return { ...view, from: first, to: last, rebase: first ? view.rebase : false };
}

/* ── Presets ─────────────────────────────────────────────────────────────── */

export const RANGE_PRESETS = [
  { value: "1m", label: "1M", months: 1 },
  { value: "3m", label: "3M", months: 3 },
  { value: "1y", label: "1Y", months: 12 },
  { value: "3y", label: "3Y", months: 36 },
  { value: "all", label: "All", months: 0 },
] as const;

export type RangePreset = (typeof RANGE_PRESETS)[number]["value"];

/**
 * The first day of a window of `months` that ends on `end`. A month back from
 * March 31 is the last day of February, not March 3.
 */
export function monthsBefore(end: string, months: number): string {
  const [year, month, day] = end.split("-").map(Number);
  const target = new Date(Date.UTC(year, month - 1 - months, 1));
  const lastDay = new Date(
    Date.UTC(target.getUTCFullYear(), target.getUTCMonth() + 1, 0),
  ).getUTCDate();
  target.setUTCDate(Math.min(day, lastDay));
  return dayOf(target.getTime());
}

/** The view a preset selects. A preset is open-ended: it runs to the latest reading. */
export function presetView(view: ChartView, preset: RangePreset, end: string): ChartView {
  const months = RANGE_PRESETS.find((item) => item.value === preset)?.months ?? 0;
  return withRange(view, months > 0 ? monthsBefore(end, months) : "", "");
}

/** Which preset the view is showing, or null for a window drawn by hand. */
export function presetOf(view: Pick<ChartView, "from" | "to">, end: string): RangePreset | null {
  if (!view.from && !view.to) return "all";
  if (view.to) return null;
  const match = RANGE_PRESETS.find(
    (item) => item.months > 0 && monthsBefore(end, item.months) === view.from,
  );
  return match?.value ?? null;
}

/* ── The address ─────────────────────────────────────────────────────────── */

/** The query keys this module owns, in the order a URL states them. */
const VIEW_KEYS = ["type", "log", "from", "to", "rebase"] as const;

/**
 * Read a view from a query string. Anything malformed is dropped rather than
 * reported: a bad day, or a window that ends before it starts, is the full
 * range, which is what the page draws without a query at all.
 */
export function parseChartView(search: string): ChartView {
  const query = new URLSearchParams(search);
  let from = query.get("from") ?? "";
  let to = query.get("to") ?? "";
  if (!isDay(from)) from = "";
  if (!isDay(to)) to = "";
  if (from && to && from > to) {
    from = "";
    to = "";
  }
  return {
    from,
    to,
    rebase: from !== "" && query.get("rebase") === "1",
    log: query.get("log") === "1",
    axis: query.get("type") === "timeline" ? "timeline" : "date",
  };
}

/** The view as query pairs. Defaults are left out, so the full view is no query. */
export function chartViewParams(view: ChartView): [string, string][] {
  const pairs: [string, string][] = [];
  if (view.axis === "timeline") pairs.push(["type", "timeline"]);
  if (view.log) pairs.push(["log", "1"]);
  if (view.from) pairs.push(["from", view.from]);
  if (view.to) pairs.push(["to", view.to]);
  if (view.rebase && view.from) pairs.push(["rebase", "1"]);
  return pairs;
}

/**
 * A page query carrying `view`, keeping every parameter this module does not
 * own (`/report?repo=` must survive a range change).
 */
export function withChartView(search: string, view: ChartView): string {
  const query = new URLSearchParams(search);
  for (const key of VIEW_KEYS) query.delete(key);
  for (const [key, value] of chartViewParams(view)) query.set(key, value);
  const next = query.toString();
  return next ? `?${next}` : "";
}

/** An API URL with the view applied, for an asset or an export. */
export function viewUrl(
  base: string,
  view: ChartView,
  extra: [string, string][] = [],
): string {
  const query = new URLSearchParams([...chartViewParams(view), ...extra]);
  const text = query.toString();
  return text ? `${base}?${text}` : base;
}

/* ── The window ──────────────────────────────────────────────────────────── */

export type SeriesPoint = { date: string; stars: number };

/**
 * The readings inside `[from, to]`, as the backend windows its own charts and
 * exports: the left edge keeps the true running total, unless `rebase` takes
 * off what accumulated before the window. Points must be date-ascending.
 *
 * The total holds between two readings, so a window whose ends fall between
 * readings is closed on its own ends with the total that held there. A quiet
 * month is then drawn as the level line it was, across the window chosen.
 */
export function windowSeries<T extends SeriesPoint>(
  points: readonly T[],
  view: Pick<ChartView, "from" | "to" | "rebase">,
): T[] {
  if (!view.from && !view.to) return [...points];
  const offset = (stars: number, baseline: number) =>
    view.rebase && view.from ? Math.max(0, stars - baseline) : stars;
  let before: T | null = null;
  let after = false;
  const inside: T[] = [];
  for (const point of points) {
    const day = point.date.slice(0, 10);
    if (view.from && day < view.from) before = point;
    else if (view.to && day > view.to) {
      after = true;
      break;
    } else inside.push(point);
  }
  const baseline = before?.stars ?? 0;
  const out = inside.map((point) => ({ ...point, stars: offset(point.stars, baseline) }));
  if (before && view.from && inside[0]?.date.slice(0, 10) !== view.from) {
    out.unshift({ ...before, date: view.from, stars: offset(baseline, baseline) });
  }
  const last = out.at(-1);
  if (after && last && view.to && last.date.slice(0, 10) !== view.to) {
    out.push({ ...last, date: view.to });
  }
  return out;
}

const DAY_FORMAT: Intl.DateTimeFormatOptions = {
  month: "short",
  day: "numeric",
  year: "numeric",
  timeZone: "UTC",
};

/** "Mar 3, 2021 to Jun 9, 2022", or "Since Mar 3, 2021" for an open window. */
export function rangeLabel(view: Pick<ChartView, "from" | "to">): string {
  const format = (day: string) =>
    new Date(`${day}T00:00:00Z`).toLocaleDateString("en-US", DAY_FORMAT);
  if (view.from && view.to) return `${format(view.from)} to ${format(view.to)}`;
  if (view.from) return `Since ${format(view.from)}`;
  if (view.to) return `Through ${format(view.to)}`;
  return "";
}
