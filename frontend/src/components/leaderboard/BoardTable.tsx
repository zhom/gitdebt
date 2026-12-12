import { useRef } from "react";

import { CAPTION, DATUM, FIELD } from "@/components/style-tokens";
import { Sparkline } from "@/components/leaderboard/Sparkline";
import { useCountTo, useFlip } from "@/components/leaderboard/motion";
import {
  avatarUrl,
  movement,
  shortDate,
  windowDays,
  type Board,
  type BoardRow,
} from "@/lib/leaderboard";
import { cn } from "@/lib/utils";

export type BoardVariant = "full" | "compact";

/**
 * Track per variant. Literal strings, because Tailwind reads source text.
 * Below `sm` a row is rank, repository and the two figures; the trace joins
 * at `sm` and, on the full board, the GitHub rank at `lg`.
 */
const GRID: Record<BoardVariant, string> = {
  full: "grid grid-cols-[2.25rem_minmax(0,1fr)_4.75rem_4.75rem] sm:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem] lg:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem_6.5rem]",
  compact:
    "grid grid-cols-[2.25rem_minmax(0,1fr)_4.75rem_4.75rem] sm:grid-cols-[3rem_minmax(0,1fr)_8rem_5.75rem_5.75rem]",
};

const AVATAR = 20;
const grouped = new Intl.NumberFormat("en-US");
const formatCount = (n: number) => grouped.format(n);
const formatGain = (n: number) => `+${grouped.format(n)}`;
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
  if (row.velocity !== null) parts.push(`${formatGain(row.velocity)} stars ${gainPhrase(board)}`);
  parts.push(`${formatCount(row.stars)} stars`);
  if (row.githubRank !== null) parts.push(`${formatGithubRank(row.githubRank)} on GitHub by stars`);
  const moved = movement(row);
  if (moved === null) {
    if (board.previousAsOf) parts.push("new on the board");
  } else if (moved !== 0) {
    parts.push(`${moved > 0 ? "up" : "down"} ${Math.abs(moved)} since ${shortDate(board.previousAsOf) ?? "the previous date"}`);
  }
  return parts.join(", ");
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
 * Places moved since the previous date. The direction is carried by the
 * terminator's shape, never by colour alone; a row that held its place says
 * nothing, and a row new to the board says so.
 */
function Movement({ row, board }: { row: BoardRow; board: Board }) {
  const moved = movement(row);
  if (moved === null) {
    return board.previousAsOf ? <span className="text-ink-3">new</span> : null;
  }
  if (moved === 0) return null;
  return (
    <span className="inline-flex items-center gap-1 text-ink-3">
      <svg width="7" height="7" viewBox="0 0 7 7" aria-hidden="true" focusable="false">
        <path d={moved > 0 ? "M3.5 0.5 6.5 6H0.5z" : "M3.5 6.5 0.5 1h6z"} fill="currentColor" />
      </svg>
      {Math.abs(moved)}
    </span>
  );
}

export function BoardTable({
  board,
  variant = "full",
}: {
  board: Board;
  variant?: BoardVariant;
}) {
  const list = useRef<HTMLOListElement>(null);
  useFlip(
    list,
    board.rows.map((row) => row.repo),
  );
  const grid = GRID[variant];
  const full = variant === "full";
  const byStars = board.view === "all";
  const head = cn(FIELD, "px-2 py-2.5 text-right");
  const figure = cn(DATUM, "px-2 text-right text-[0.75rem] sm:text-[0.8125rem]");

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
              href={`/${row.repo}`}
              aria-label={rowLabel(row, board)}
              className={cn(
                grid,
                "min-h-12 items-center border-b border-rule text-ink-2 outline-none transition-colors duration-[--duration-ui] hover:bg-table hover:text-ink focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-signal",
              )}
            >
              <span className="flex flex-col px-2 py-1.5 leading-tight">
                <Count value={row.rank} format={formatCount} className={cn(DATUM, "text-ink-2")} />
                <span className="font-mono text-[0.6875rem] tabular-nums">
                  <Movement row={row} board={board} />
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
                  {row.language && (
                    <span className="hidden truncate text-[0.6875rem] leading-tight text-ink-3 sm:block">
                      {row.language}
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
                {row.velocity === null ? (
                  "—"
                ) : (
                  <Count value={row.velocity} format={formatGain} />
                )}
              </span>
              <span className={cn(figure, byStars ? "text-ink" : "text-ink-3")}>
                <Count value={row.stars} format={formatCount} />
              </span>
              {full && (
                <span className={cn(figure, "hidden text-ink-3 lg:block")}>
                  {row.githubRank === null ? (
                    "—"
                  ) : (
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
