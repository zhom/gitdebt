/**
 * The live read of one repository, and the two window events that carry it.
 *
 * `RepoHero` owns the requests: it polls `/analyze` and follows the progress
 * stream. Every other island on a report hears the result through these two
 * events instead of asking again, so one open report is one request stream.
 * The event names are a contract other islands listen for by name; they are
 * declared here once, with the payloads they carry.
 */

import type { StarHistoryInsights } from "./star-insights.ts";
import type { StarWork } from "./star-wait.ts";

export type StarPoint = { date: string; stars: number };

export type HistoryKind =
  /** GitHub's own star history: exact per day, complete, refreshed. */
  | "daily_stargazers"
  | "current_stargazers"
  | "public_star_actions"
  /** Exact through `history_splice_at`, archive-derived after it. */
  | "stargazers_then_activity"
  | "unavailable";

/**
 * `restricted` is a real terminal value the analyzer emits: the repository is
 * not public, so there is nothing left to attempt.
 */
const HISTORY_STATUSES = [
  "ready",
  "queued",
  "retrying",
  "restricted",
  "not_public",
] as const;

export type HistoryStatus = (typeof HISTORY_STATUSES)[number];

export type AnalyzeResponse = {
  repo: string;
  /** Null until GitHub answered for this repository: a zero is a count. */
  total_stars: number | null;
  created_at: string | null;
  /** GitHub's own one-line description, when the payload carries it. */
  description?: string | null;
  queued: number;
  pending?: boolean;
  history_complete: boolean;
  history_kind: HistoryKind;
  history_event_count: number;
  history_coverage_start: string | null;
  history_coverage_end: string | null;
  /** Where a spliced series changes method; null on every other kind. */
  history_splice_at?: string | null;
  history_approximate: boolean;
  history_status?: HistoryStatus;
  history_unavailable?: boolean;
  backfilling?: boolean;
  not_found?: boolean;
  /** Milestones and best windows, read from the full daily series. */
  star_history_insights?: StarHistoryInsights | null;
  history: StarPoint[];
};

/**
 * The payload as it actually arrives, from `fetch` or a build snapshot.
 * `history_status` is whatever string the backend sent, so it is narrowed at
 * the boundary: an unrecognised status classifies as absent.
 */
export type AnalyzePayload = Omit<AnalyzeResponse, "history_status"> & {
  history_status?: string;
};

export function normalizeAnalyze(payload: AnalyzePayload): AnalyzeResponse;
export function normalizeAnalyze(payload: AnalyzePayload | null): AnalyzeResponse | null;
export function normalizeAnalyze(payload: AnalyzePayload | null): AnalyzeResponse | null {
  if (!payload) return null;
  return {
    ...payload,
    history_status: HISTORY_STATUSES.find((status) => status === payload.history_status),
  };
}

/** True when a star series counts star actions rather than current stargazers. */
export function isArchiveHistory(data: Pick<AnalyzeResponse, "history_kind" | "history_approximate"> | null): boolean {
  return data?.history_kind === "public_star_actions" || data?.history_approximate === true;
}

export type ProgressWork = StarWork & {
  complete: boolean;
  next_page?: number | null;
  detail?: string;
  processed_units?: number;
  total_units?: number;
  percent?: number;
  elapsed_seconds?: number;
  priority?: "interactive";
};

/** `GET /api/repos/{owner}/{repo}/progress.json`, and each frame of its stream. */
export type RepoProgress = {
  repo: string;
  phase: ProgressWork["phase"];
  terminal: boolean;
  stars: ProgressWork;
  analysis: ProgressWork;
};

const DATA_EVENT = "gitdebt:repo-data";
const PROGRESS_EVENT = "gitdebt:repo-progress";

export function emitRepoData(data: AnalyzeResponse) {
  window.dispatchEvent(new CustomEvent(DATA_EVENT, { detail: data }));
}

export function emitRepoProgress(progress: RepoProgress) {
  window.dispatchEvent(new CustomEvent(PROGRESS_EVENT, { detail: progress }));
}

function listen<T extends { repo?: string }>(
  name: string,
  slug: string,
  handler: (detail: T) => void,
): () => void {
  const target = slug.toLowerCase();
  const listener = (event: Event) => {
    const detail = (event as CustomEvent<T>).detail;
    if (detail?.repo?.toLowerCase() === target) handler(detail);
  };
  window.addEventListener(name, listener);
  return () => window.removeEventListener(name, listener);
}

export function onRepoData(slug: string, handler: (data: AnalyzeResponse) => void) {
  return listen(DATA_EVENT, slug, handler);
}

export function onRepoProgress(slug: string, handler: (progress: RepoProgress) => void) {
  return listen(PROGRESS_EVENT, slug, handler);
}
