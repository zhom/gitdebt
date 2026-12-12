// Relative, with its extension: the Node test runner in `scripts/` resolves
// neither the `@/` alias nor an extensionless specifier.
import { SHARED_OWNERSHIP_MIN } from "./repo-health.ts";

export type ComparisonPoint = { date: string; stars: number };
export type ComparisonDay = { date: string; value: number };
export type ComparisonLanguage = {
  language: string;
  files: number;
  code: number;
  blank: number;
  comment: number;
};
export type ComparisonAuthor = { commits: number };
export type ComparisonFile = {
  path: string;
  commits: number;
  fix_commits: number;
};

export type ComparisonStats = {
  ready: boolean;
  total_commits: number;
  attributed_commits?: number;
  analyzed_commits: number;
  analysis_scope_commits: number;
  analysis_truncated: boolean;
  bus_factor: number;
  /** Every non-bot author. Absent from summaries cached before it shipped. */
  contributors?: number;
  files: ComparisonFile[];
  authors: ComparisonAuthor[];
  commit_days: ComparisonDay[];
  todo_days: ComparisonDay[];
  languages: ComparisonLanguage[];
};

type RegistryDownloads = {
  total: number;
  series?: { date: string; downloads: number }[];
};

export type ComparisonUsage = {
  forks: number;
  downloads: {
    npm: RegistryDownloads | null;
    crates: RegistryDownloads | null;
    pypi: RegistryDownloads | null;
    docker: { total: number } | null;
  };
};

export type ComparisonRepo = {
  slug: string;
  totalStars: number;
  createdAt: string | null;
  history: ComparisonPoint[];
  stats: ComparisonStats | null;
  usage: ComparisonUsage | null;
  analysisPending?: boolean;
  /** The live stats read has not answered yet. Until it does, a missing
   *  figure is unread, not unavailable, and the cell says so. */
  statsLoading?: boolean;
  /** The same, for the usage read that supplies forks and downloads. */
  usageLoading?: boolean;
};

/** A figure the live read has not returned yet. */
export const READING = "Reading…";

/**
 * A figure left unsaid because it could only read against the repository: a
 * trailing window with nothing in it. Either repository's maintainer may link
 * the comparison, so the cell states no zero and takes no part in the lead.
 */
export const UNSTATED = "—";

export type ComparisonMetricValue = {
  display: string;
  /** Numeric values let the UI highlight the leader without parsing copy. */
  numeric: number | null;
  note?: string;
};

export type ComparisonMetric = {
  group: "Reach" | "Codebase" | "Maintenance" | "Ownership" | "Change signals";
  label: string;
  description: string;
  /** Marks the row's largest figure as its lead. A row where less would
   *  lead has no lead: marking it would mark the other repository down. */
  higherIsBetter?: true;
  values: ComparisonMetricValue[];
};

function compact(value: number): string {
  return new Intl.NumberFormat("en", {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(value);
}

function unavailable(repo: ComparisonRepo): ComparisonMetricValue {
  return {
    display: repo.analysisPending
      ? "Analysis running"
      : repo.statsLoading
        ? READING
        : "Not available",
    numeric: null,
  };
}

function validDays(days: ComparisonDay[]): { at: number; value: number }[] {
  return days
    .map((day) => ({
      at: Date.parse(`${day.date.slice(0, 10)}T00:00:00Z`),
      value: Math.max(0, day.value),
    }))
    .filter((day) => Number.isFinite(day.at))
    .sort((a, b) => a.at - b.at);
}

/**
 * Sum an inclusive trailing window, anchored to the newest recorded day.
 *
 * It states the window alone, never its change against the window before:
 * a comparison sheet states each repository's facts as they stand, and a
 * negative delta beside a project's name is a claim that it is declining.
 */
export function trailingActivity(
  days: ComparisonDay[],
  windowDays: number,
): { commits: number; activeDays: number } {
  const rows = validDays(days);
  if (rows.length === 0 || windowDays <= 0) {
    return { commits: 0, activeDays: 0 };
  }
  const end = rows.at(-1)!.at;
  const start = end - (windowDays - 1) * 86_400_000;
  let commits = 0;
  let activeDays = 0;
  for (const row of rows) {
    if (row.at >= start && row.at <= end) {
      commits += row.value;
      if (row.value > 0) activeDays += 1;
    }
  }
  return { commits, activeDays };
}

export function dominantLanguage(
  languages: ComparisonLanguage[],
): { language: string; code: number; share: number } | null {
  const rows = languages
    .map((language) => ({ ...language, code: Math.max(0, language.code) }))
    .filter((language) => language.code > 0)
    .sort(
      (a, b) =>
        b.code - a.code || a.language.localeCompare(b.language, "en"),
    );
  const total = rows.reduce((sum, language) => sum + language.code, 0);
  if (rows.length === 0 || total === 0) return null;
  return {
    language: rows[0].language,
    code: rows[0].code,
    share: rows[0].code / total,
  };
}

export function hotFileFixShare(stats: ComparisonStats): number | null {
  const commits = stats.files.reduce(
    (sum, file) => sum + Math.max(0, file.commits),
    0,
  );
  if (commits === 0) return null;
  const fixes = stats.files.reduce(
    (sum, file) => sum + Math.max(0, file.fix_commits),
    0,
  );
  return fixes / commits;
}

function starGain(history: ComparisonPoint[], days: number): number | null {
  const parsed = history
    .map((point) => ({ at: Date.parse(point.date), stars: point.stars }))
    .filter(
      (point) => Number.isFinite(point.at) && Number.isFinite(point.stars),
    )
    .sort((a, b) => a.at - b.at);
  if (parsed.length < 2) return null;
  const end = parsed.at(-1)!;
  const threshold = end.at - days * 86_400_000;
  let baseline = parsed[0];
  for (const point of parsed) {
    if (point.at > threshold) break;
    baseline = point;
  }
  return Math.max(0, end.stars - baseline.stars);
}

function repoAge(createdAt: string | null): number | null {
  if (!createdAt) return null;
  const created = Date.parse(createdAt);
  if (!Number.isFinite(created)) return null;
  return Math.max(0, (Date.now() - created) / (365.25 * 86_400_000));
}

function packageReach(usage: ComparisonUsage | null): {
  total: number;
  label: string;
} | null {
  if (!usage) return null;
  const sources = [
    ["npm", usage.downloads.npm?.total],
    ["crates.io", usage.downloads.crates?.total],
    ["PyPI", usage.downloads.pypi?.total],
    ["Docker", usage.downloads.docker?.total],
  ] as const;
  const available: { label: string; total: number }[] = [];
  for (const [label, total] of sources) {
    if (typeof total === "number" && Number.isFinite(total)) {
      available.push({ label, total });
    }
  }
  available.sort((a, b) => b.total - a.total);
  return available.length > 0
    ? { total: available[0].total, label: available[0].label }
    : null;
}

/** What happened to the markers in the trailing window, stated as a count
 *  of markers resolved: never as a signed delta. Markers added are left
 *  unsaid, because that can only read against the repository. */
export function markerMovement(delta: number): string | undefined {
  if (delta > 0) return undefined;
  if (delta < 0) return `${(-delta).toLocaleString("en")} resolved in 90d`;
  return "unchanged in 90d";
}

function todoSignal(days: ComparisonDay[]): {
  total: number;
  trailingDelta: number;
} | null {
  const rows = validDays(days);
  if (rows.length === 0) return null;
  const latest = rows.at(-1)!;
  const threshold = latest.at - 90 * 86_400_000;
  let baseline = rows[0];
  for (const row of rows) {
    if (row.at > threshold) break;
    baseline = row;
  }
  return {
    total: latest.value,
    trailingDelta: latest.value - baseline.value,
  };
}

export function buildComparisonMetrics(
  repos: ComparisonRepo[],
): ComparisonMetric[] {
  const statsValue = (
    repo: ComparisonRepo,
    read: (stats: ComparisonStats) => ComparisonMetricValue,
  ) => (repo.stats?.ready ? read(repo.stats) : unavailable(repo));

  return [
    {
      group: "Reach",
      label: "GitHub stars",
      description: "Current public GitHub metadata total.",
      higherIsBetter: true,
      values: repos.map((repo) => ({
        display: repo.totalStars.toLocaleString("en"),
        numeric: repo.totalStars,
      })),
    },
    {
      group: "Reach",
      label: "Stars gained · trailing 90d",
      description: "Stars added in the newest 90 days covered by each cached series.",
      higherIsBetter: true,
      values: repos.map((repo) => {
        const value = starGain(repo.history, 90);
        if (value === null) return { display: "History unavailable", numeric: null };
        return value > 0
          ? { display: `+${value.toLocaleString("en")}`, numeric: value }
          : { display: UNSTATED, numeric: null };
      }),
    },
    {
      group: "Reach",
      label: "Forks",
      description: "Current public GitHub metadata total.",
      higherIsBetter: true,
      values: repos.map((repo) =>
        repo.usage
          ? {
              display: repo.usage.forks.toLocaleString("en"),
              numeric: repo.usage.forks,
            }
          : { display: repo.usageLoading ? READING : "Not available", numeric: null },
      ),
    },
    {
      group: "Reach",
      label: "Largest package audience",
      description: "Largest resolved registry total; sources are shown explicitly.",
      higherIsBetter: true,
      values: repos.map((repo) => {
        const reach = packageReach(repo.usage);
        return reach
          ? {
              display: compact(reach.total),
              numeric: reach.total,
              note: reach.label,
            }
          : {
              display: repo.usageLoading ? READING : "No resolved package",
              numeric: null,
            };
      }),
    },
    {
      group: "Reach",
      label: "Repository age",
      description: "Elapsed years since the GitHub creation timestamp.",
      values: repos.map((repo) => {
        const age = repoAge(repo.createdAt);
        return age === null
          ? { display: "Not available", numeric: null }
          : {
              display: `${age.toFixed(age >= 10 ? 0 : 1)} years`,
              numeric: age,
            };
      }),
    },
    {
      group: "Codebase",
      label: "Dominant language",
      description: "Largest share of analyzed code lines at current HEAD.",
      values: repos.map((repo) =>
        statsValue(repo, (stats) => {
          const dominant = dominantLanguage(stats.languages);
          return dominant
            ? {
                display: dominant.language,
                numeric: dominant.share,
                note: `${Math.round(dominant.share * 100)}% of code`,
              }
            : { display: "No code census", numeric: null };
        }),
      ),
    },
    {
      group: "Codebase",
      label: "Code lines",
      description: "Analyzed source lines at current HEAD, excluding blanks and comments.",
      values: repos.map((repo) =>
        statsValue(repo, (stats) => {
          const value = stats.languages.reduce(
            (sum, language) => sum + Math.max(0, language.code),
            0,
          );
          return value > 0
            ? { display: compact(value), numeric: value }
            : { display: "No line census", numeric: null };
        }),
      ),
    },
    {
      group: "Codebase",
      label: "Languages represented",
      description: "Languages with non-zero files or line counts.",
      values: repos.map((repo) =>
        statsValue(repo, (stats) => ({
          display: stats.languages.length.toLocaleString("en"),
          numeric: stats.languages.length,
        })),
      ),
    },
    {
      group: "Maintenance",
      label: "Repository commits",
      description: "Full repository commit total reported by the analysis.",
      higherIsBetter: true,
      values: repos.map((repo) =>
        statsValue(repo, (stats) => ({
          display: compact(stats.total_commits),
          numeric: stats.total_commits,
          note: stats.analysis_truncated
            ? `${compact(stats.analysis_scope_commits)} analyzed`
            : "complete analysis",
        })),
      ),
    },
    {
      group: "Maintenance",
      label: "Commits · trailing 90d",
      description: "Commit count in the newest 90 days covered by the repository analysis.",
      higherIsBetter: true,
      values: repos.map((repo) =>
        statsValue(repo, (stats) => {
          const activity = trailingActivity(stats.commit_days, 90);
          return activity.commits > 0
            ? {
                display: activity.commits.toLocaleString("en"),
                numeric: activity.commits,
                note: `${activity.activeDays} active days`,
              }
            : { display: UNSTATED, numeric: null };
        }),
      ),
    },
    {
      group: "Ownership",
      label: "Contributors",
      description: "Non-bot authors with commits in the analyzed history.",
      higherIsBetter: true,
      values: repos.map((repo) =>
        statsValue(repo, (stats) =>
          typeof stats.contributors === "number" && stats.contributors > 0
            ? {
                display: compact(stats.contributors),
                numeric: stats.contributors,
                note:
                  stats.bus_factor >= SHARED_OWNERSHIP_MIN
                    ? `${stats.bus_factor} write half the commits`
                    : undefined,
              }
            : { display: "Not available", numeric: null },
        ),
      ),
    },
    {
      group: "Change signals",
      label: "Fix-labelled share · frequently changed files",
      description: "Fix-labelled commits divided by commits across the analyzed high-frequency file set.",
      values: repos.map((repo) =>
        statsValue(repo, (stats) => {
          const share = hotFileFixShare(stats);
          return share === null
            ? { display: "Not available", numeric: null }
            : {
                display: `${Math.round(share * 100)}%`,
                numeric: share,
                note: `${stats.files.length} hot files sampled`,
              };
        }),
      ),
    },
    {
      group: "Change signals",
      label: "TODO/FIXME markers",
      description: "Latest marker count, with markers resolved over the trailing 90 days.",
      values: repos.map((repo) =>
        statsValue(repo, (stats) => {
          const signal = todoSignal(stats.todo_days);
          return signal
            ? {
                display: signal.total.toLocaleString("en"),
                numeric: signal.total,
                note: markerMovement(signal.trailingDelta),
              }
            : { display: "No marker history", numeric: null };
        }),
      ),
    },
  ];
}
