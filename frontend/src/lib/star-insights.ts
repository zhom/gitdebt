/**
 * Pure helpers for deriving crawlable SEO text (narratives, FAQs,
 * milestones, tables) from the analyze endpoints' cumulative star
 * history. Everything here is deterministic given its inputs — the only
 * time anchor is the data's own last point, never the wall clock — so
 * SSR output stays stable within an edge-cache window.
 */

import { isDay } from "./chart-range.ts";

export type HistoryPoint = { date: string; stars: number };

const DAY_MS = 86_400_000;

/** Parse an ISO date defensively; NaN-safe. */
function ts(date: string): number {
  const t = Date.parse(date);
  return Number.isNaN(t) ? 0 : t;
}

/** Compact human number: 950, 1.2k, 34k, 1.2M. */
export function formatCompact(n: number): string {
  if (!Number.isFinite(n)) return "0";
  const abs = Math.abs(n);
  if (abs >= 1_000_000) {
    const v = n / 1_000_000;
    return `${v >= 10 ? Math.round(v) : Math.round(v * 10) / 10}M`;
  }
  if (abs >= 1_000) {
    const v = n / 1_000;
    return `${v >= 10 ? Math.round(v) : Math.round(v * 10) / 10}k`;
  }
  return String(Math.round(n));
}

/** "Mar 2021" (UTC, en-US) from an ISO date; null when unparseable. */
export function formatMonthYear(date: string | null | undefined): string | null {
  if (!date) return null;
  const t = Date.parse(date);
  if (Number.isNaN(t)) return null;
  return new Date(t).toLocaleDateString("en-US", {
    month: "short",
    year: "numeric",
    timeZone: "UTC",
  });
}

/** Full "March 12, 2021" (UTC, en-US); null when unparseable. */
export function formatFullDate(date: string | null | undefined): string | null {
  if (!date) return null;
  const t = Date.parse(date);
  if (Number.isNaN(t)) return null;
  return new Date(t).toLocaleDateString("en-US", {
    month: "long",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

/** UTC year of the first history point, or null. */
export function firstStarYear(history: HistoryPoint[]): number | null {
  const first = history[0]?.date;
  if (!first) return null;
  const t = Date.parse(first);
  return Number.isNaN(t) ? null : new Date(t).getUTCFullYear();
}

/**
 * Cumulative star total at-or-before a timestamp. History is cumulative
 * and date-ascending (the backend contract); returns 0 before the first
 * point.
 */
function totalAtOrBefore(history: HistoryPoint[], atMs: number): number {
  let total = 0;
  for (const p of history) {
    if (ts(p.date) > atMs) break;
    total = p.stars;
  }
  return total;
}

/**
 * Stars gained in the trailing `days` window, anchored on the LAST data
 * point (not the wall clock — deterministic per dataset). Returns null
 * when the history is empty or shorter than the window would need.
 */
export function gainedInTrailingDays(
  history: HistoryPoint[],
  days: number,
): number | null {
  const last = history[history.length - 1];
  if (!last) return null;
  const lastMs = ts(last.date);
  const cutoff = lastMs - days * DAY_MS;
  const before = totalAtOrBefore(history, cutoff);
  return Math.max(0, last.stars - before);
}

/** Lifetime average stars/day (first→last point); null when degenerate. */
export function lifetimePacePerDay(history: HistoryPoint[]): number | null {
  const first = history[0];
  const last = history[history.length - 1];
  if (!first || !last) return null;
  const spanDays = (ts(last.date) - ts(first.date)) / DAY_MS;
  if (spanDays < 1) return null;
  return last.stars / spanDays;
}

export type Milestone = { threshold: number; date: string };

const MILESTONE_THRESHOLDS = [100, 1_000, 10_000, 100_000, 1_000_000];

/**
 * Dates the cumulative series first crossed each round-number threshold.
 * Quotable, page-unique facts ("react crossed 100k stars in Feb 2019").
 */
export function starMilestones(history: HistoryPoint[]): Milestone[] {
  const out: Milestone[] = [];
  let i = 0;
  for (const threshold of MILESTONE_THRESHOLDS) {
    while (i < history.length && history[i].stars < threshold) i++;
    if (i >= history.length) break;
    out.push({ threshold, date: history[i].date });
  }
  return out;
}

/**
 * Growth-trend verdict comparing the recent pace (trailing 90 days) to
 * the lifetime average. Null when there isn't enough history to say
 * anything honest (under ~180 days of data).
 */
export function growthTrend(
  history: HistoryPoint[],
): "accelerating" | "steady" | "slowing" | null {
  const first = history[0];
  const last = history[history.length - 1];
  if (!first || !last) return null;
  const spanDays = (ts(last.date) - ts(first.date)) / DAY_MS;
  if (spanDays < 180) return null;
  const lifetime = lifetimePacePerDay(history);
  const recent90 = gainedInTrailingDays(history, 90);
  if (lifetime === null || recent90 === null || lifetime <= 0) return null;
  const recentPace = recent90 / 90;
  if (recentPace > lifetime * 1.25) return "accelerating";
  if (recentPace < lifetime * 0.75) return "slowing";
  return "steady";
}

/* ── Highlights ─────────────────────────────────────────────────────────── */

type GainWindow = { stars_gained: number; from: string; to: string; window_days: number };

/**
 * `star_history_insights` from the analyze payload, read from the full daily
 * series. Every field is optional: an older payload simply has fewer facts.
 */
export type StarHistoryInsights = {
  /** Every round number up to the next unreached one, which has nulls. */
  milestones?: {
    stars: number;
    reached_at: string | null;
    days_from_creation: number | null;
    /** Present only when this climb was faster than most tracked repositories. */
    faster_than?: { percent: number; of_repositories: number } | null;
  }[];
  largest_day?: GainWindow | null;
  largest_week?: GainWindow | null;
  largest_month?: GainWindow | null;
  /** Days on which any star arrived. */
  days_with_stars?: number;
  /** The longest run of consecutive starred days; only runs of two or more. */
  longest_streak?: { days: number; from: string; to: string } | null;
  best_year?: { year: number; stars_gained: number } | null;
  /** Present only while stars arrive and the date is within three years. */
  next_milestone?: { stars: number; expected_on: string; stars_last_90_days: number } | null;
  /** Stories that linked the repository, most points first. */
  moments?: {
    source: string;
    title: string;
    url: string;
    points: number;
    comments: number;
    /** `YYYY-MM-DD` */
    posted_on: string;
    /** Stars that day and the two days after. */
    stars_gained: number;
  }[];
};

export type StarHighlight = { label: string; value: string; note: string };

const thousands = (n: number) => Math.round(n).toLocaleString("en-US");

function shortDay(date: string): string | null {
  const t = Date.parse(date.length === 10 ? `${date}T00:00:00Z` : date);
  if (Number.isNaN(t)) return null;
  return new Date(t).toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

/** "560 days", "5.3 years": how long a milestone took, as a person says it. */
function duration(days: number): string {
  if (days < 730) return `${thousands(Math.max(1, days))} day${days === 1 ? "" : "s"}`;
  return `${(days / 365.25).toFixed(1)} years`;
}

/**
 * The facts worth a glance beside the chart, each in a positive or neutral
 * frame: the latest round number reached and how long it took, the next one
 * when stars are arriving, the best day, month and year, and the longest run
 * of starred days.
 *
 * A figure that could only read as bad news for the repository is left out,
 * never softened: no slowdown, no decline, no zero. The page is linked from
 * the repository's own README, and a stat that reads against it there is one
 * the owner cannot safely link to. The backend already withholds a next
 * milestone that is not in sight, so this states it whenever it is given.
 */
/** `/api/repos/{owner}/{repo}/rank.json`: rank among GitHub repositories by stars. */
export type GithubRank = { rank: number | null };

/** Ranks past this are not stated: a six-figure rank does not read as a fact worth a glance. */
const RANK_SHOWN_WITHIN = 100_000;

export function starHighlights(
  insights: StarHistoryInsights | null | undefined,
  githubRank?: GithubRank | null,
): StarHighlight[] {
  if (!insights) return [];
  const out: StarHighlight[] = [];

  const rank = githubRank?.rank;
  if (typeof rank === "number" && rank >= 1 && rank <= RANK_SHOWN_WITHIN) {
    out.push({ label: "GitHub rank", value: `#${thousands(rank)}`, note: "by stars, of all repositories" });
  }

  const reached = insights.milestones?.filter((m) => m.reached_at !== null).at(-1);
  const reachedOn = formatMonthYear(reached?.reached_at);
  const took = reached?.days_from_creation;
  if (reached && reachedOn && typeof took === "number" && took >= 0) {
    out.push({
      label: `Reached ${formatCompact(reached.stars)}`,
      value: duration(took),
      note: `after creation, ${reachedOn}`,
    });
  }

  // The highest milestone whose climb beat most tracked repositories. The API
  // sends the comparison only when it is favourable.
  const fastest = insights.milestones
    ?.filter((m) => m.faster_than && m.faster_than.percent >= 50)
    .at(-1);
  if (fastest?.faster_than) {
    out.push({
      label: `Faster to ${formatCompact(fastest.stars)} than`,
      value: `${fastest.faster_than.percent}%`,
      note: `of ${thousands(fastest.faster_than.of_repositories)} tracked repos`,
    });
  }

  const next = insights.next_milestone;
  const expected = formatMonthYear(next?.expected_on);
  if (next && expected && next.stars_last_90_days > 0) {
    out.push({
      label: `Next ${formatCompact(next.stars)}`,
      value: expected,
      note: "at the pace of the last 90 days",
    });
  }

  const gain = (label: string, window: GainWindow | null | undefined, prefix: string) => {
    const day = window ? shortDay(window.from) : null;
    if (window && day && window.stars_gained > 0) {
      out.push({ label, value: `+${thousands(window.stars_gained)}`, note: `${prefix}${day}` });
    }
  };
  gain("Best day", insights.largest_day, "");
  gain("Best month", insights.largest_month, "30 days from ");

  const year = insights.best_year;
  if (year && year.stars_gained > 0) {
    out.push({ label: "Best year", value: `+${thousands(year.stars_gained)}`, note: String(year.year) });
  }

  const streak = insights.longest_streak;
  const streakFrom = streak ? shortDay(streak.from) : null;
  const streakTo = streak ? shortDay(streak.to) : null;
  if (streak && streak.days >= 2 && streakFrom && streakTo) {
    out.push({
      label: "Longest streak",
      value: `${thousands(streak.days)} days`,
      note: `${streakFrom} to ${streakTo}`,
    });
  }

  const starred = insights.days_with_stars;
  if (typeof starred === "number" && starred > 0) {
    out.push({ label: "Starred days", value: thousands(starred), note: "days with a new star" });
  }
  return out;
}

/* ── Moments ────────────────────────────────────────────────────────────── */

export type StarMoment = {
  title: string;
  url: string;
  points: number;
  /** `YYYY-MM-DD` */
  postedOn: string;
  starsGained: number;
};

/** An address a link may point at: http or https, nothing else. */
function safeUrl(value: unknown): string | null {
  if (typeof value !== "string") return null;
  try {
    const url = new URL(value);
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : null;
  } catch {
    return null;
  }
}

/**
 * The Hacker News stories that explain a spike, most points first: only those
 * after which stars arrived, and only as many as the chart marks. Validated
 * here, at the boundary: the title is plain text, the link is http or https,
 * and the day is a real day.
 */
export function starMoments(
  insights: StarHistoryInsights | null | undefined,
  limit = 3,
): StarMoment[] {
  const out: StarMoment[] = [];
  for (const moment of insights?.moments ?? []) {
    const url = safeUrl(moment?.url);
    const title = typeof moment?.title === "string" ? moment.title.trim() : "";
    const day = typeof moment?.posted_on === "string" ? moment.posted_on : "";
    if (
      moment?.source !== "hacker_news" ||
      !url ||
      !title ||
      !isDay(day) ||
      !(moment.stars_gained > 0)
    ) {
      continue;
    }
    out.push({
      title,
      url,
      points: Math.max(0, Math.round(moment.points) || 0),
      postedOn: day,
      starsGained: moment.stars_gained,
    });
    if (out.length === limit) break;
  }
  return out;
}
