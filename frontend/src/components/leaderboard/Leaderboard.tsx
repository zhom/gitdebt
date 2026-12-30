import { useCallback, useEffect, useId, useRef, useState } from "react";

import { CAPTION, DATUM, FIELD } from "@/components/style-tokens";
import { CONTROL, Segmented } from "@/components/ui/controls";
import { BoardTable, type BoardVariant } from "@/components/leaderboard/BoardTable";
import { StarTiers } from "@/components/leaderboard/StarTiers";
import {
  DEFAULT_QUERY,
  PER_PAGE,
  VIEWS,
  boardUrl,
  hasNextPage,
  pageCount,
  parseBoard,
  queryFromSearch,
  searchFromQuery,
  shortDate,
  windowPhrase,
  type Board,
  type BoardQuery,
  type Created,
  type View,
} from "@/lib/leaderboard";
import { cn } from "@/lib/utils";

const SELECT = "block min-h-10 w-full px-3 font-mono text-[0.8125rem]";
const PAGE_BUTTON = cn(CONTROL, "min-h-10 px-4 font-draft text-[0.75rem] uppercase tracking-[0.06em] disabled:opacity-40");

const CREATED: { value: Created | ""; label: string }[] = [
  { value: "", label: "Any time" },
  { value: "90", label: "Last 90 days" },
  { value: "365", label: "Last year" },
];

const grouped = new Intl.NumberFormat("en-US");

/** What the figures on this board cover, in one line. */
function boardSummary(board: Board): string {
  const parts: string[] = [];
  if (board.total !== null) {
    parts.push(`${grouped.format(board.total)} ${board.total === 1 ? "repository" : "repositories"}`);
  }
  const span = windowPhrase(board.view, board.asOf);
  if (span) {
    parts.push(board.view === "all" ? `ranked by total stars, gains ${span}` : `stars gained ${span}`);
  }
  const since = shortDate(board.previousAsOf);
  if (since) parts.push(`rises since ${since}`);
  return parts.join(" · ");
}

/**
 * The star leaderboard, live.
 *
 * The page renders the first board into its HTML at build time; this island
 * then reads the board the URL asks for from the API and keeps it current as
 * the reader changes window, filter or page. Rows that are on both boards
 * travel to their new places and their figures count to their new values. The
 * previous board stays on screen while the next one loads, so nothing blanks.
 *
 * The compact variant is the same board with no controls: a fixed window and
 * page, as the home page shows it.
 */
export function Leaderboard({
  apiBase,
  initial,
  variant = "full",
  perPage = PER_PAGE,
  unpublished = [],
}: {
  apiBase: string;
  initial: Board;
  variant?: BoardVariant;
  perPage?: number;
  /** Repositories on the first board that have no page of their own. */
  unpublished?: string[];
}) {
  const full = variant === "full";
  const uid = useId();
  const [board, setBoard] = useState(initial);
  const [query, setQuery] = useState<BoardQuery>({
    ...DEFAULT_QUERY,
    view: initial.view,
    page: initial.page,
  });
  const [status, setStatus] = useState<"idle" | "loading" | "failed">("idle");
  const latest = useRef(0);
  const top = useRef<HTMLDivElement>(null);

  const load = useCallback(
    async (next: BoardQuery) => {
      const request = ++latest.current;
      setStatus("loading");
      try {
        const response = await fetch(boardUrl(apiBase, next, perPage), {
          headers: { accept: "application/json" },
        });
        const parsed = response.ok ? parseBoard(await response.json(), next.view) : null;
        if (request !== latest.current) return;
        if (!parsed) {
          setStatus("failed");
          return;
        }
        setBoard(parsed);
        setStatus("idle");
      } catch {
        if (request === latest.current) setStatus("failed");
      }
    },
    [apiBase, perPage],
  );

  // The built board may be a day old, and the URL may ask for another one.
  useEffect(() => {
    const wanted = full
      ? queryFromSearch(window.location.search)
      : { ...DEFAULT_QUERY, view: initial.view };
    setQuery(wanted);
    void load(wanted);
  }, [full, initial.view, load]);

  const change = (patch: Partial<BoardQuery>) => {
    const next: BoardQuery = { ...query, page: 0, ...patch };
    setQuery(next);
    if (full) {
      const { pathname, hash } = window.location;
      window.history.replaceState(null, "", `${pathname}${searchFromQuery(next)}${hash}`);
    }
    void load(next);
  };

  const turnPage = (page: number) => {
    change({ page });
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    top.current?.scrollIntoView({ block: "start", behavior: reduced ? "auto" : "smooth" });
  };

  const languages = board.languages.map((facet) => facet.name);
  if (query.language && !languages.some((name) => name.toLowerCase() === query.language?.toLowerCase())) {
    languages.unshift(query.language);
  }
  const pages = pageCount(board);

  return (
    <div ref={top} className="scroll-mt-24">
      {full && (
        <div className="flex flex-wrap items-end gap-x-4 gap-y-4">
          <div className="w-full sm:w-auto">
            <p className={FIELD}>Window</p>
            <Segmented<View>
              aria-label="Window"
              value={query.view}
              options={VIEWS.map((view) => ({ value: view.value, label: view.label }))}
              onValueChange={(view) => change({ view })}
              className="mt-2 w-full sm:w-auto"
              itemClassName="px-2 sm:px-3"
            />
          </div>
          <div className="min-w-40 flex-1 sm:flex-none">
            <label htmlFor={`${uid}-language`} className={FIELD}>
              Language
            </label>
            <select
              id={`${uid}-language`}
              value={query.language ?? ""}
              onChange={(event) => change({ language: event.target.value || null })}
              className={cn(CONTROL, SELECT, "mt-2")}
            >
              <option value="">All languages</option>
              {languages.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </div>
          <div className="min-w-40 flex-1 sm:flex-none">
            <label htmlFor={`${uid}-created`} className={FIELD}>
              Created
            </label>
            <select
              id={`${uid}-created`}
              value={query.created ?? ""}
              onChange={(event) =>
                change({ created: (event.target.value || null) as Created | null })
              }
              className={cn(CONTROL, SELECT, "mt-2")}
            >
              {CREATED.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>
        </div>
      )}

      <p className={cn(CAPTION, full ? "mt-6" : "")} role="status" aria-live="polite">
        {status === "failed"
          ? "This board could not be refreshed. It shows the last one that loaded."
          : status === "loading"
            ? "Loading the board."
            : boardSummary(board)}
      </p>

      <div className="mt-3" aria-busy={status === "loading"}>
        <BoardTable board={board} variant={variant} unpublished={unpublished} />
      </div>

      {full && (board.page > 0 || hasNextPage(board)) && (
        <nav aria-label="Board pages" className="mt-4 flex items-center justify-between gap-4">
          <button
            type="button"
            className={PAGE_BUTTON}
            disabled={board.page === 0 || status === "loading"}
            onClick={() => turnPage(board.page - 1)}
          >
            Previous
          </button>
          <span className={cn(DATUM, "text-ink-3")}>
            Page {board.page + 1}
            {pages !== null && ` of ${pages}`}
          </span>
          <button
            type="button"
            className={PAGE_BUTTON}
            disabled={!hasNextPage(board) || status === "loading"}
            onClick={() => turnPage(board.page + 1)}
          >
            Next
          </button>
        </nav>
      )}

      {full && board.tiers && (
        <div className="mt-16">
          <StarTiers
            tiers={board.tiers.tiers}
            checkedAt={board.tiers.checkedAt}
            rows={board.rows}
          />
        </div>
      )}
    </div>
  );
}
