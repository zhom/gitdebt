/**
 * The star leaderboard's data contract and the pure rules around it.
 *
 * `/api/leaderboard.json` ranks a Postgres snapshot of every tracked
 * repository. Windows are calendar dates ending on the snapshot's `as_of`
 * date, the last date GitHub's star history holds complete for nearly every
 * series. A window figure of `null` means the series was not measured to that
 * date, which is not zero.
 *
 * Pure, with no DOM, fetch or clock, so every rule is unit tested under
 * `node --test` (see `scripts/leaderboard.test.mjs`).
 */

/**
 * One row. The API sends only figures that read in the repository's favour:
 * a rise but never a drop, a GitHub rank only within reach, a milestone only
 * once crossed. A developer who links here from their own README never finds
 * a number that works against them, and nothing below adds one.
 */
export type BoardRow = {
  rank: number;
  repo: string;
  stars: number;
  /** Stars gained in the board's window; `null` when not measured. */
  velocity: number | null;
  /** Places climbed since the previous date. */
  rise: number | null;
  /** Not on the previous date's board. */
  isNew: boolean;
  /** Rank among all GitHub repositories by stars, forks excluded. */
  githubRank: number | null;
  /** The largest round star count crossed inside the window. */
  milestone: number | null;
  language: string | null;
  /** Stars on each of the 30 dates ending on `asOf`, oldest first. */
  spark: number[] | null;
};

export type StarTier = { minStars: number; repos: number };

export type Board = {
  view: View;
  page: number;
  perPage: number;
  /** Rows on the whole board; `null` when the API did not say. */
  total: number | null;
  asOf: string | null;
  previousAsOf: string | null;
  rows: BoardRow[];
  languages: { name: string; repos: number }[];
  tiers: { tiers: StarTier[]; checkedAt: string } | null;
};

/** The board a reader picks: one of five windows. */
export type View = "day" | "week" | "month" | "year" | "all";

export const VIEWS: ReadonlyArray<{
  value: View;
  label: string;
  metric: "velocity" | "stars";
  window: 1 | 7 | 30 | 365;
}> = [
  { value: "day", label: "Day", metric: "velocity", window: 1 },
  { value: "week", label: "7 days", metric: "velocity", window: 7 },
  { value: "month", label: "30 days", metric: "velocity", window: 30 },
  { value: "year", label: "Year", metric: "velocity", window: 365 },
  // All time ranks by total stars and prints the 30-day gain beside it.
  { value: "all", label: "All time", metric: "stars", window: 30 },
];

export type Created = "90" | "365";

export type BoardQuery = {
  view: View;
  language: string | null;
  created: Created | null;
  page: number;
};

export const DEFAULT_QUERY: BoardQuery = {
  view: "week",
  language: null,
  created: null,
  page: 0,
};

export const PER_PAGE = 50;

function viewOf(value: View) {
  return VIEWS.find((view) => view.value === value) ?? VIEWS[1];
}

/** The window a board's gain column covers, in days. */
export function windowDays(view: View): number {
  return viewOf(view).window;
}

/** The API URL for one page of one board. */
export function boardUrl(apiBase: string, query: BoardQuery, perPage = PER_PAGE): string {
  const view = viewOf(query.view);
  const params = new URLSearchParams({
    metric: view.metric,
    window: String(view.window),
    per: String(perPage),
    page: String(query.page),
  });
  if (query.language) params.set("language", query.language);
  if (query.created) params.set("created", query.created);
  return `${apiBase}/api/leaderboard.json?${params}`;
}

const isView = (value: string | null): value is View =>
  VIEWS.some((view) => view.value === value);

/** A board query from the page URL's search string. Unknown values drop out. */
export function queryFromSearch(search: string): BoardQuery {
  const params = new URLSearchParams(search);
  const view = params.get("window");
  const created = params.get("created");
  const language = params.get("language")?.trim() ?? "";
  const page = Number.parseInt(params.get("page") ?? "", 10);
  return {
    view: isView(view) ? view : DEFAULT_QUERY.view,
    language: language.length > 0 && language.length <= 40 ? language : null,
    created: created === "90" || created === "365" ? created : null,
    page: Number.isFinite(page) && page > 0 ? Math.min(page - 1, 200) : 0,
  };
}

/** The page URL's search string for a query; defaults are left out. */
export function searchFromQuery(query: BoardQuery): string {
  const params = new URLSearchParams();
  if (query.view !== DEFAULT_QUERY.view) params.set("window", query.view);
  if (query.language) params.set("language", query.language);
  if (query.created) params.set("created", query.created);
  if (query.page > 0) params.set("page", String(query.page + 1));
  const search = params.toString();
  return search ? `?${search}` : "";
}

export function sameQuery(a: BoardQuery, b: BoardQuery): boolean {
  return (
    a.view === b.view &&
    a.language === b.language &&
    a.created === b.created &&
    a.page === b.page
  );
}

const num = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value) ? value : null;
const str = (value: unknown): string | null =>
  typeof value === "string" && value.length > 0 ? value : null;

/**
 * A board from an API body, or `null` when the body is not one.
 *
 * Every field the API added after the first version is optional here, so a
 * build against an older API still renders its rows.
 */
export function parseBoard(body: unknown, view: View): Board | null {
  if (!body || typeof body !== "object") return null;
  const raw = body as Record<string, unknown>;
  if (!Array.isArray(raw.repos)) return null;
  const rows: BoardRow[] = [];
  for (const item of raw.repos as unknown[]) {
    if (!item || typeof item !== "object") continue;
    const row = item as Record<string, unknown>;
    const repo = str(row.repo);
    const rank = num(row.rank);
    const stars = num(row.stars);
    if (!repo || rank === null || stars === null) continue;
    const spark = Array.isArray(row.spark)
      ? (row.spark as unknown[]).map((value) => num(value) ?? 0)
      : null;
    const rise = num(row.rise);
    rows.push({
      rank,
      repo,
      stars,
      velocity: num(row.velocity),
      rise: rise !== null && rise > 0 ? rise : null,
      isNew: row.new === true,
      githubRank: num(row.github_rank),
      milestone: num(row.milestone),
      language: str(row.language),
      spark: spark && spark.length > 1 ? spark : null,
    });
  }
  const languages = Array.isArray(raw.languages)
    ? (raw.languages as unknown[]).flatMap((item) => {
        const facet = item as Record<string, unknown> | null;
        const name = str(facet?.name);
        const repos = num(facet?.repos);
        return name && repos !== null ? [{ name, repos }] : [];
      })
    : [];
  const tierBody = raw.tiers as Record<string, unknown> | null | undefined;
  const tierRows = Array.isArray(tierBody?.tiers)
    ? (tierBody.tiers as unknown[]).flatMap((item) => {
        const tier = item as Record<string, unknown> | null;
        const minStars = num(tier?.min_stars);
        const repos = num(tier?.repos);
        return minStars !== null && repos !== null ? [{ minStars, repos }] : [];
      })
    : [];
  const checkedAt = str(tierBody?.checked_at);
  return {
    view,
    page: num(raw.page) ?? 0,
    perPage: num(raw.per_page) ?? rows.length,
    total: num(raw.total),
    asOf: str(raw.as_of),
    previousAsOf: str(raw.previous_as_of),
    rows,
    languages,
    tiers: checkedAt && tierRows.length > 0 ? { tiers: tierRows, checkedAt } : null,
  };
}

/** Whether a page follows this one. */
export function hasNextPage(board: Board): boolean {
  if (board.total !== null) return (board.page + 1) * board.perPage < board.total;
  return board.rows.length >= board.perPage && board.perPage > 0;
}

export function pageCount(board: Board): number | null {
  if (board.total === null || board.perPage <= 0) return null;
  return Math.max(1, Math.ceil(board.total / board.perPage));
}

/**
 * A sparkline's points in a `width` × `height` box with `pad` clear at the top
 * and bottom: the stars gained since the first date, day by day. It is drawn
 * cumulative, so it climbs where stars arrived and holds level where none did,
 * and it never falls. Each line is scaled to its own 30-day gain, because the
 * line shows shape and the figures beside it show size.
 */
export function sparkPoints(
  spark: number[],
  width: number,
  height: number,
  pad = 1.5,
): [number, number][] {
  if (spark.length < 2) return [];
  const running: number[] = [];
  let total = 0;
  for (const value of spark) {
    total += Math.max(0, value);
    running.push(total);
  }
  const step = width / (spark.length - 1);
  const usable = height - pad * 2;
  return running.map((value, index) => [
    round(index * step),
    round(height - pad - (total > 0 ? (value / total) * usable : 0)),
  ]);
}

/**
 * Summed segment lengths, for the dash that inks a line in. Rounded up, so
 * the dash always covers the whole line and never leaves its end undrawn.
 */
export function polylineLength(points: [number, number][]): number {
  let length = 0;
  for (let index = 1; index < points.length; index += 1) {
    const [x0, y0] = points[index - 1];
    const [x1, y1] = points[index];
    length += Math.hypot(x1 - x0, y1 - y0);
  }
  return Math.ceil(length);
}

const round = (value: number) => Math.round(value * 100) / 100;

/**
 * The star tiers as bands, lowest first: each band runs from its threshold
 * to the next one up, and carries the repositories on this board that fall
 * inside it. `repos` is GitHub's count of repositories with at least the
 * threshold, as the API reports it.
 */
export function tierBands(
  tiers: StarTier[],
  rows: Pick<BoardRow, "repo" | "stars">[],
): { minStars: number; maxStars: number | null; repos: number; here: Pick<BoardRow, "repo" | "stars">[] }[] {
  const sorted = [...tiers].sort((a, b) => a.minStars - b.minStars);
  return sorted
    .map((tier, index) => {
      const next = sorted[index + 1]?.minStars ?? null;
      return {
        minStars: tier.minStars,
        maxStars: next,
        repos: tier.repos,
        here: rows.filter(
          (row) => row.stars >= tier.minStars && (next === null || row.stars < next),
        ),
      };
    });
}

/** "100K", "2.5M": a milestone as it is said aloud. */
export function milestoneLabel(stars: number): string {
  if (stars >= 1_000_000) return `${stars / 1_000_000}M`;
  return `${stars / 1_000}K`;
}

/** The ISO date `days` before `date`. */
export function daysBefore(date: string, days: number): string {
  const parsed = new Date(`${date}T00:00:00Z`);
  parsed.setUTCDate(parsed.getUTCDate() - days);
  return parsed.toISOString().slice(0, 10);
}

/**
 * The dates a board's figures cover, as a phrase: "on December 9, 2026",
 * "Dec 3 to Dec 9". `null` when the API did not say which date it ends on.
 */
export function windowPhrase(view: View, asOf: string | null): string | null {
  if (!asOf) return null;
  const days = windowDays(view);
  if (days === 1) return `on ${longDate(asOf)}`;
  const from = daysBefore(asOf, days - 1);
  if (days === 365) return `${longDate(from)} to ${longDate(asOf)}`;
  return `${shortDate(from)} to ${shortDate(asOf)}`;
}

/** "Dec 9" from an ISO date, read as a calendar date. */
export function shortDate(date: string | null): string | null {
  if (!date) return null;
  const parsed = new Date(`${date}T00:00:00Z`);
  if (Number.isNaN(parsed.getTime())) return null;
  return parsed.toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  });
}

/** "December 9, 2026" from an ISO date. */
export function longDate(date: string | null): string | null {
  if (!date) return null;
  const parsed = new Date(`${date}T00:00:00Z`);
  if (Number.isNaN(parsed.getTime())) return null;
  return parsed.toLocaleDateString("en-US", {
    month: "long",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

/** The owner avatar GitHub serves for a slug, at twice its drawn size. */
export function avatarUrl(repo: string, size: number): string {
  const owner = repo.split("/")[0] ?? repo;
  return `https://avatars.githubusercontent.com/${encodeURIComponent(owner)}?s=${size * 2}`;
}
