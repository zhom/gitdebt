import {
  formatMonthYear,
  gainedInTrailingDays,
  lifetimePacePerDay,
  type HistoryPoint,
} from "./star-insights.ts";

/**
 * The few figures under a repository's name, from whatever is known. The page
 * letters them, and the Worker writes the same ones into the HTML of a page
 * that the build has no file for.
 */

export type RepoFigure = { label: string; value: string };

type Known = {
  /** Null until GitHub answered for the repository. */
  total_stars: number | null;
  created_at: string | null;
  history: HistoryPoint[];
};

const nf = new Intl.NumberFormat("en-US");

/**
 * A repository that is being read still has its star count and creation date
 * from GitHub's metadata, and the gains need the history.
 */
export function repoFigures(data: Known, starActions = false): RepoFigure[] {
  // Nobody has starred it yet, or nobody knows: neither is a figure worth
  // stating.
  const stars = data.total_stars ? [{ label: "Stars", value: nf.format(data.total_stars) }] : [];
  const history = data.history;
  if (history.length < 2) {
    const created = formatMonthYear(data.created_at);
    return created ? [...stars, { label: "Created", value: created }] : stars;
  }
  const gained30 = gainedInTrailingDays(history, 30);
  const gained90 = gainedInTrailingDays(history, 90);
  const pace = lifetimePacePerDay(history);
  // A window with nothing gained is left out rather than stated as +0: the
  // page is linked from the repository's own README and states no figure
  // that reads against it.
  return [
    ...stars,
    ...(gained30 ? [{ label: "Last 30 days", value: `+${nf.format(gained30)}` }] : []),
    ...(gained90 ? [{ label: "Last 90 days", value: `+${nf.format(gained90)}` }] : []),
    ...(pace
      ? [
          {
            label: starActions ? "Actions / day" : "Per day",
            value: pace >= 10 ? nf.format(Math.round(pace)) : pace.toFixed(1),
          },
        ]
      : []),
  ];
}
