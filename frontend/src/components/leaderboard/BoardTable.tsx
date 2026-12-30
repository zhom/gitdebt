import { useRef } from "react";

import { CAPTION, DATUM, FIELD } from "@/components/style-tokens";
import { Sparkline } from "@/components/leaderboard/Sparkline";
import { useCountTo, useFlip } from "@/components/leaderboard/motion";
import {
  avatarUrl,
  milestoneLabel,
  shortDate,
  windowDays,
  type Board,
  type BoardRow,
} from "@/lib/leaderboard";
import { formatCompact } from "@/lib/star-insights";
import { reportLink } from "@/lib/repo-links";
import { cn } from "@/lib/utils";

export type BoardVariant = "full" | "compact";

/**
 * Track per variant. Literal strings, because Tailwind reads source text.
 * Below `sm` a row is rank, repository and the two figures; the trace joins
 * at `sm` and, on the full board, the GitHub rank at `lg`.
 */
const GRID: Record<BoardVariant, string> = {
  full: "grid grid-cols-[2.25rem_minmax(0,1fr)_3.75rem_3.75rem] sm:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem] lg:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem_6.5rem]",
  compact:
    "grid grid-cols-[2.25rem_minmax(0,1fr)_3.75rem_3.75rem] sm:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem]",
};

const AVATAR = 20;
const grouped = new Intl.NumberFormat("en-US");
const formatCount = (n: number) => grouped.format(n);
const formatGain = (n: number) => `+${grouped.format(n)}`;
const formatShortCount = (n: number) => formatCompact(n);
const formatShortGain = (n: number) => `+${formatCompact(n)}`;
const formatGithubRank = (n: number) => `#${grouped.format(n)}`;

/** The gain column's heading: the date itself for one day, else the span. */
function gainHeading(board: Board): string {
  const days = windowDays(board.view);
  if (days === 1) return shortDate(board.asOf) ?? "Day";
  if (days === 365) return "Year";
  return `${days} days`;
}

function gainPhrase(board: Board): string {
  const days = windowDays(board.view);
  if (days === 1) return board.asOf ? `on ${shortDate(board.asOf)}` : "in a day";
  if (days === 365) return "in a year";
  return `in ${days} days`;
}

function rowLabel(row: BoardRow, board: Board): string {
  const parts = [`${row.repo}, rank ${row.rank}`];
  if (row.velocity) parts.push(`${formatGain(row.velocity)} stars ${gainPhrase(board)}`);
  parts.push(`${formatCount(row.stars)} stars`);
  if (row.githubRank !== null) parts.push(`${formatGithubRank(row.githubRank)} on GitHub by stars`);
  if (row.milestone !== null) parts.push(`crossed ${milestoneLabel(row.milestone)} stars`);
  if (row.rise !== null) {
    parts.push(`up ${row.rise} since ${shortDate(board.previousAsOf) ?? "the previous date"}`);
  } else if (row.isNew) {
    parts.push("new on the board");
  }
  return parts.join(", ");
}

/**
 * A figure in full from `sm` up and compact below it, where the repository
 * name needs the room.
 */
function Figure({
  value,
  full,
  short,
}: {
  value: number;
  full: (n: number) => string;
  short: (n: number) => string;
}) {
  return (
    <>
      <Count value={value} format={short} className="sm:hidden" />
      <Count value={value} format={full} className="hidden sm:inline" />
    </>
  );
}

function Count({
  value,
  format,
  className,
}: {
  value: number;
  format: (n: number) => string;
  className?: string;
}) {
  const ref = useCountTo(value, format);
  return (
    <span ref={ref} className={className}>
      {format(value)}
    </span>
  );
}

/**
 * Places climbed since the previous date, or a new entry. The board states
 * only movement in a repository's favour, so a row that held its place or
 * fell says nothing at all.
 */
function Rise({ row }: { row: BoardRow }) {
  if (row.rise !== null) {
    return (
      <span className="inline-flex items-center gap-1 text-ink-3">
        <svg width="7" height="7" viewBox="0 0 7 7" aria-hidden="true" focusable="false">
          <path d="M3.5 0.5 6.5 6H0.5z" fill="currentColor" />
        </svg>
        {row.rise}
      </span>
    );
  }
  return row.isNew ? <span className="text-ink-3">new</span> : null;
}

export function BoardTable({
  board,
  variant = "full",
  unpublished = [],
}: {
  board: Board;
  variant?: BoardVariant;
  unpublished?: string[];
}) {
  const list = useRef<HTMLOListElement>(null);
  useFlip(
    list,
    board.rows.map((row) => row.repo),
  );
  const grid = GRID[variant];
  const full = variant === "full";
  const byStars = board.view === "all";
  const head = cn(FIELD, "whitespace-nowrap px-1 py-2.5 text-right sm:px-2");
  const figure = cn(DATUM, "px-1 text-right text-[0.75rem] sm:px-2 sm:text-[0.8125rem]");

  return (
    <div className="border border-rule-strong bg-paper" data-draw>
      <div className={cn(grid, "items-center border-b border-rule-strong")} aria-hidden="true">
        <span className={cn(head, "text-left")}>#</span>
        <span className={cn(head, "text-left")}>Repository</span>
        <span className={cn(head, "hidden text-left sm:block")}>Last 30 days</span>
        <span className={head}>{gainHeading(board)}</span>
        <span className={head}>Stars</span>
        {full && <span className={cn(head, "hidden lg:block")}>On GitHub</span>}
      </div>

      <ol ref={list} className="relative">
        {board.rows.map((row, index) => (
          <li key={row.repo} data-flip-key={row.repo} className="bg-paper">
            <a
              {...reportLink(row.repo, unpublished)}
              aria-label={rowLabel(row, board)}
              className={cn(
                grid,
                "min-h-12 items-center border-b border-rule text-ink-2 outline-none transition-colors duration-[--duration-ui] hover:bg-table hover:text-ink focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-signal",
              )}
            >
              <span className="flex flex-col px-2 py-1.5 leading-tight">
                <Count value={row.rank} format={formatCount} className={cn(DATUM, "text-ink-2")} />
                <span className="font-mono text-[0.6875rem] tabular-nums">
                  <Rise row={row} />
                </span>
              </span>
              <span className="flex min-w-0 items-center gap-2.5 px-2 py-1.5">
                <img
                  src={avatarUrl(row.repo, AVATAR)}
                  width={AVATAR}
                  height={AVATAR}
                  alt=""
                  loading="lazy"
                  decoding="async"
                  className="size-5 shrink-0 bg-table"
                />
                <span className="min-w-0">
                  <span className="block truncate font-mono text-[0.8125rem] text-ink">
                    {row.repo}
                  </span>
                  {(row.language || row.milestone !== null) && (
                    <span className="block truncate text-[0.6875rem] leading-tight text-ink-3">
                      {row.language && <span className="hidden sm:inline">{row.language}</span>}
                      {row.language && row.milestone !== null && (
                        <span className="hidden sm:inline"> · </span>
                      )}
                      {row.milestone !== null && `crossed ${milestoneLabel(row.milestone)}`}
                    </span>
                  )}
                </span>
              </span>
              <span className="hidden px-2 sm:block">
                {row.spark && (
                  <Sparkline spark={row.spark} delay={Math.min(index, 16) * 35} />
                )}
              </span>
              <span className={cn(figure, byStars ? "text-ink-3" : "text-ink")}>
                {/* A gain of zero or one not measured prints nothing: last
                    on a growth column reads against the repository. */}
                {row.velocity ? (
                  <Figure value={row.velocity} full={formatGain} short={formatShortGain} />
                ) : null}
              </span>
              <span className={cn(figure, byStars ? "text-ink" : "text-ink-3")}>
                <Figure value={row.stars} full={formatCount} short={formatShortCount} />
              </span>
              {full && (
                <span className={cn(figure, "hidden text-ink-3 lg:block")}>
                  {row.githubRank !== null && (
                    <Count value={row.githubRank} format={formatGithubRank} />
                  )}
                </span>
              )}
            </a>
          </li>
        ))}
      </ol>

      {board.rows.length === 0 && (
        <p className={cn(CAPTION, "px-4 py-6")}>No repositories match these filters.</p>
      )}
    </div>
  );
}
