/**
 * What a cold repository's page says while its star history is read.
 *
 * Calm and only true: a state line, then the queue position when more than
 * one job is ahead, then the time left only when the API measured one. A
 * repository someone is waiting on is usually read within a minute, so the
 * usual page says one short sentence and nothing else. No percentage, because
 * a read either has the history or it does not.
 *
 * Pure, so `scripts/star-wait.test.mjs` runs it under `node --test`.
 */

import { historyFreshness, noticeText } from "./history-freshness.ts";

export type StarPhase =
  | "idle"
  | "pending"
  | "retrying"
  | "fetching"
  | "backfilling"
  | "analyzing"
  | "complete"
  | "not_found"
  | "restricted"
  | "failed";

/** The `stars` half of `GET /api/repos/{owner}/{repo}/progress.json`. */
export type StarWork = {
  phase: StarPhase;
  /** Jobs a worker takes before this one. */
  queue_position?: number;
  /** Measured from throughput; absent when there is nothing to measure. */
  eta_seconds?: number;
  retry_at?: string;
  blocked_reason?: string;
};

export type StarWait = { state: string; detail: string | null };

/** "less than a minute", "about 1 minute", "about 4 minutes": never seconds. */
export function waitLength(seconds: number): string {
  if (seconds < 60) return "less than a minute";
  const minutes = Math.ceil(seconds / 60);
  if (minutes < 90) return `about ${minutes} minute${minutes === 1 ? "" : "s"}`;
  const hours = Math.round(minutes / 60);
  return `about ${hours} hour${hours === 1 ? "" : "s"}`;
}

function capitalize(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/**
 * The two lines. `remaining` is the live countdown of `eta_seconds`, so the
 * time left moves on between progress frames; `clock` letters a retry time in
 * the reader's own zone.
 */
export function starWait(
  work: StarWork | null,
  remaining: number | undefined,
  clock: (at: Date) => string = (at) =>
    at.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
): StarWait {
  const phase = work?.phase ?? "pending";

  if (phase === "restricted") {
    return {
      state: noticeText(historyFreshness({ history_status: "restricted" })) ?? "",
      detail: null,
    };
  }

  if (phase === "retrying" || phase === "failed" || work?.blocked_reason) {
    const retry = work?.retry_at ? new Date(work.retry_at) : null;
    return {
      state: "The last read did not finish. gitdebt tries again on its own.",
      detail:
        retry && !Number.isNaN(retry.getTime()) ? `Next try at ${clock(retry)}.` : null,
    };
  }

  if (phase === "complete") return { state: "Drawing the star history.", detail: null };

  const state =
    phase === "pending"
      ? "Waiting to read the star history from GitHub."
      : "Reading the star history from GitHub.";
  const parts: string[] = [];
  const position = work?.queue_position ?? 0;
  if (phase === "pending" && position > 1) {
    parts.push(`${position.toLocaleString("en-US")} repositories ahead of this one`);
  }
  // A countdown that ran out says nothing more: "less than a minute" held
  // past its own minute would be the one false line on the page.
  if (remaining !== undefined && remaining > 0) parts.push(`${waitLength(remaining)} left`);
  return { state, detail: parts.length > 0 ? `${capitalize(parts.join(", "))}.` : null };
}
