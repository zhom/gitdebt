/**
 * Plain-English readings derived from `/api/repos/{owner}/{repo}/health.json`.
 *
 * Star counts say a repository is popular. These say what its commit history
 * shows about the work behind it. A maintainer links gitdebt from their own
 * README, so a reading states a fact in a neutral or positive frame, and a
 * reading that could only read as a decline or a risk is left out for that
 * repository. Everything here is pure and deterministic given its input (the
 * trailing windows are already resolved server-side, so no wall clock is
 * read), which keeps the thresholds testable.
 */

// Relative, with its extension: this module is covered by the Node test
// runner in `scripts/`, which resolves neither the `@/` alias nor an
// extensionless specifier.
import { formatCompact } from "./star-insights.ts";

export type RepoHealthHotspot = {
  path: string;
  commits: number;
  fix_commits: number;
};

export type RepoHealthMonth = { month: string; commits: number };

/** The `ready: true` shape of the health endpoint. */
export type RepoHealth = {
  ready: boolean;
  repo: string;
  stars: number;
  archived: boolean;
  analyzed_at: string | null;
  /** Length of every trailing window in the payload, in days. */
  window_days: number;
  total_commits: number;
  attributed_commits: number;
  analysis_truncated: boolean;
  bus_factor: number;
  contributors: number;
  top_author_commits: number;
  commits_window: number;
  commits_previous_window: number;
  last_commit_day: string | null;
  commit_months: RepoHealthMonth[];
  tracked_files: number;
  file_changes: number;
  fix_changes: number;
  fresh_files: number;
  hotspot: RepoHealthHotspot | null;
  todo_delta_window: number;
  todo_outstanding: number;
};

export type HealthReadingKey =
  | "maintenance"
  | "ownership"
  | "repair"
  | "debt";

export type HealthReading = {
  key: HealthReadingKey;
  /** Signal name. */
  label: string;
  /** Two or three words a reader can repeat back. */
  verdict: string;
  /** The numbers behind the verdict. */
  detail: string;
};

/**
 * The fewest people who write half the commits for that count to be stated.
 * Below it the figure reads as a warning about somebody's project. The
 * backend's `SHARED_AUTHORSHIP_MIN` and the extension hold the same value.
 */
export const SHARED_OWNERSHIP_MIN = 4;

/** "18%", and "<1%" rather than a misleading "0%". */
function percent(share: number): string {
  if (!Number.isFinite(share) || share <= 0) return "0%";
  const rounded = Math.round(share * 100);
  return rounded === 0 ? "<1%" : `${rounded}%`;
}

function plural(count: number, one: string, many: string): string {
  return count === 1 ? one : many;
}

/** Commits in the trailing window. Absent when there were none. */
function maintenance(health: RepoHealth): HealthReading | null {
  const now = Math.max(0, health.commits_window);
  const before = Math.max(0, health.commits_previous_window);
  if (now === 0) return null;
  // A slower window is still active: the comparison is named only when it
  // is in the repository's favour.
  const verdict =
    before === 0
      ? "Newly active"
      : now >= before * 1.25
        ? "Speeding up"
        : now > before * 0.75
          ? "Steady"
          : "Active";
  return {
    key: "maintenance",
    label: "Maintenance",
    verdict,
    detail: `${formatCompact(now)} ${plural(now, "commit", "commits")} in the last ${health.window_days} days`,
  };
}

/** How many people write half the commits, when that number is wide. */
function ownership(health: RepoHealth): HealthReading | null {
  const bus = Math.max(0, health.bus_factor);
  const people = Math.max(0, health.contributors);
  if (bus < SHARED_OWNERSHIP_MIN || people === 0) return null;
  return {
    key: "ownership",
    label: "Ownership",
    verdict: bus >= 10 ? "Broadly shared" : "Shared",
    detail: `${bus} of ${formatCompact(people)} ${plural(people, "contributor", "contributors")} write half the commits`,
  };
}

/** The fix-labelled share of file changes, while most work is building. */
function repair(health: RepoHealth): HealthReading | null {
  const changes = Math.max(0, health.file_changes);
  if (changes === 0) return null;
  const share = Math.max(0, health.fix_changes) / changes;
  if (share >= 0.2) return null;
  return {
    key: "repair",
    label: "Repair load",
    verdict: share < 0.08 ? "Mostly building" : "Balanced",
    detail: `${percent(share)} of file changes came from fix-labelled commits`,
  };
}

/** TODO/FIXME markers, while they are not being added. */
function debt(health: RepoHealth): HealthReading | null {
  const days = health.window_days;
  const delta = health.todo_delta_window;
  const outstanding = Math.max(0, health.todo_outstanding);
  const base = { key: "debt" as const, label: "Debt markers" };
  if (outstanding === 0 && delta === 0) {
    return {
      ...base,
      verdict: "None found",
      detail: "No TODO or FIXME markers in the analysed history",
    };
  }
  if (delta < 0) {
    return {
      ...base,
      verdict: "Being cleared",
      detail: `${formatCompact(-delta)} fewer TODO/FIXME markers than ${days} days ago`,
    };
  }
  if (delta === 0) {
    return {
      ...base,
      verdict: "Steady",
      detail: `No new TODO/FIXME markers in the last ${days} days`,
    };
  }
  return null;
}

/**
 * The readings that hold for this repository, in the order a maintainer
 * would ask them. Look a reading up by `key`: any of them can be absent.
 */
export function healthReadings(health: RepoHealth): HealthReading[] {
  return [maintenance(health), ownership(health), repair(health), debt(health)].filter(
    (reading): reading is HealthReading => reading !== null,
  );
}

/**
 * The monthly commit series as chart points. Months arrive gap-filled from
 * the backend, so a quiet month plots as a zero rather than disappearing
 * into a straight line between its neighbours.
 */
export function commitMonthPoints(
  health: RepoHealth,
): { date: string; value: number }[] {
  return health.commit_months.map((entry) => ({
    date: `${entry.month}-01`,
    value: Math.max(0, entry.commits),
  }));
}
