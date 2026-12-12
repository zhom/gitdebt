import { useEffect, useMemo, useState, type ReactNode } from "react";
import { animate, motion, useMotionValue, useReducedMotion, useTransform } from "motion/react";

import { ButtonLink } from "@/components/ButtonLink";
import { BODY, FIELD, LEAD, MEASURE, TITLE } from "@/components/style-tokens";
import { DURATION, EASE_DRAW } from "@/lib/motion";
import {
  emitRepoData,
  emitRepoProgress,
  isArchiveHistory,
  normalizeAnalyze,
  type AnalyzePayload,
  type AnalyzeResponse,
  type RepoProgress,
} from "@/lib/repo-live";
import {
  formatMonthYear,
  gainedInTrailingDays,
  lifetimePacePerDay,
} from "@/lib/star-insights";
import { cn } from "@/lib/utils";

/**
 * The sheet's title: which repository this is, what it says it is, and the few
 * figures a reader came for. The chart sits directly under it.
 *
 * It also owns the live read. A cold or stale report polls `/analyze` and
 * follows the progress stream here, once, and every other island hears the
 * result through `lib/repo-live.ts`. A complete report asks for nothing.
 *
 * Nothing here is invisible until script runs. The figures render from the
 * build's snapshot; the live read replaces them in place, and the star total
 * counts from the value already on screen.
 */

type Props = {
  owner: string;
  repo: string;
  apiBase: string;
  initialData: AnalyzePayload | null;
};

const POLL_MS = 20_000;
const PROGRESS_POLL_MS = 4_000;

function needsPolling(data: AnalyzeResponse): boolean {
  // Terminal states. Polling them is a request stream that can never change
  // its own answer.
  if (
    data.not_found ||
    data.history_status === "not_public" ||
    data.history_status === "restricted"
  ) {
    return false;
  }
  return (
    data.pending === true ||
    data.backfilling === true ||
    data.history_unavailable === true ||
    data.history_status === "queued" ||
    data.history_status === "retrying" ||
    !data.history_complete
  );
}

const nf = new Intl.NumberFormat("en-US");

/**
 * The figures, from whatever is known. A cold repository still has its star
 * count and creation date from GitHub's metadata within a second or two, so
 * those show while the history is read; the gains need the history.
 */
function figures(data: AnalyzeResponse | null): { label: string; value: ReactNode }[] {
  if (!data) return [];
  // Zero is what the payload says before GitHub's metadata is read, and on a
  // repository nobody has starred yet: neither is a figure worth stating.
  const stars =
    data.total_stars > 0
      ? [{ label: "Stars", value: <CountingFigure value={data.total_stars} /> }]
      : [];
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
            label: isArchiveHistory(data) ? "Actions / day" : "Per day",
            value: pace >= 10 ? nf.format(Math.round(pace)) : pace.toFixed(1),
          },
        ]
      : []),
  ];
}

export function RepoHero({ owner, repo, apiBase, initialData }: Props) {
  const seed = useMemo(() => normalizeAnalyze(initialData), [initialData]);
  const [data, setData] = useState<AnalyzeResponse | null>(seed);

  useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    let progressTimer: ReturnType<typeof setTimeout> | null = null;
    let fetching = false;

    async function tick(schedule = true) {
      if (fetching) return;
      fetching = true;
      try {
        const res = await fetch(`${apiBase}/api/repos/${owner}/${repo}/analyze`, {
          cache: "no-store",
          credentials: "omit",
          headers: { accept: "application/json" },
        });
        if (!res.ok) throw new Error(`API ${res.status}`);
        const next = normalizeAnalyze((await res.json()) as AnalyzePayload);
        if (!cancelled) {
          setData(next);
          emitRepoData(next);
          if (schedule && needsPolling(next)) timer = setTimeout(tick, POLL_MS);
        }
      } catch {
        if (!cancelled && schedule) timer = setTimeout(tick, POLL_MS);
      } finally {
        fetching = false;
      }
    }

    async function enqueueAnalysis() {
      try {
        await fetch(`${apiBase}/api/repos/${owner}/${repo}/analyze-history?view=1`, {
          method: "POST",
          credentials: "include",
          signal: AbortSignal.timeout(8_000),
        });
      } catch {
        // Progress polling still reports the read if this enqueue attempt is
        // interrupted; a later visit can safely retry it.
      }
    }

    let events: EventSource | null = null;
    let lastProgressKey: string | null = null;
    function applyProgress(next: RepoProgress) {
      if (cancelled) return;
      emitRepoProgress(next);
      // Only re-read /analyze when something it reports actually moved.
      // Refetching on every frame turned one open report into a second,
      // uncacheable request stream against the analyze path.
      const key = `${next.terminal}|${next.stars.phase}|${next.analysis.phase}`;
      if (key !== lastProgressKey) {
        lastProgressKey = key;
        void tick(false);
      }
    }

    let progressFailures = 0;
    function scheduleProgressPoll() {
      if (cancelled) return;
      // Exponential backoff with jitter after a failure, so a restarting API
      // tier is not met by a synchronized retry wave from every open tab.
      const base =
        progressFailures === 0
          ? PROGRESS_POLL_MS
          : Math.min(PROGRESS_POLL_MS * 2 ** progressFailures, 60_000);
      const delay = base * (0.85 + Math.random() * 0.3);
      progressTimer = setTimeout(() => void pollProgress(), delay);
    }

    async function pollProgress(schedule = true): Promise<RepoProgress | null> {
      if (cancelled) return null;
      // A backgrounded tab has nothing to show; resume on the next poll.
      if (document.visibilityState !== "visible") {
        if (schedule) scheduleProgressPoll();
        return null;
      }
      try {
        const response = await fetch(`${apiBase}/api/repos/${owner}/${repo}/progress.json`, {
          cache: "no-store",
          credentials: "omit",
          headers: { accept: "application/json" },
        });
        if (!response.ok) throw new Error(`progress ${response.status}`);
        const next = (await response.json()) as RepoProgress;
        progressFailures = 0;
        applyProgress(next);
        if (next.terminal) return next;
        if (schedule) scheduleProgressPoll();
        return next;
      } catch {
        progressFailures += 1;
      }
      if (schedule) scheduleProgressPoll();
      return null;
    }

    function startProgressPolling() {
      if (progressTimer || cancelled) return;
      void pollProgress();
    }

    const handleProgress = (event: MessageEvent<string>) => {
      try {
        const next = JSON.parse(event.data) as RepoProgress;
        applyProgress(next);
        if (next.terminal) events?.close();
      } catch {
        // A malformed frame must not interrupt the polling fallback.
      }
    };

    function connectProgress() {
      if (cancelled) return;
      events = new EventSource(`${apiBase}/api/repos/${owner}/${repo}/progress`);
      events.addEventListener("progress", handleProgress as EventListener);
      for (const eventName of ["timeout", "unavailable", "error"]) {
        events.addEventListener(eventName, () => {
          events?.close();
          startProgressPolling();
        });
      }
    }

    if (!seed || needsPolling(seed)) {
      // Both analyzer reads are enqueue triggers. Wait for them before opening
      // the read-only stream so a cold repo cannot report idle and close before
      // its durable work rows exist.
      void Promise.allSettled([tick(), enqueueAnalysis()]).then(() => {
        void pollProgress(false).then((snapshot) => {
          if (!snapshot?.terminal) connectProgress();
        });
      });
    }
    // Already complete: nothing to enqueue and nothing to watch. Crawlers that
    // render JS walk thousands of these pages, and each avoided enqueue and
    // stream is durable queue work and a live connection saved.
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
      if (progressTimer) clearTimeout(progressTimer);
      events?.close();
    };
  }, [owner, repo, apiBase, seed]);

  const slug = data?.repo ?? `${owner}/${repo}`;

  if (data?.not_found || data?.history_status === "not_public") {
    return (
      <section>
        <h1 className={TITLE}>Repository not public or not found</h1>
        <p className={cn(LEAD, MEASURE, "mt-4")}>
          GitHub did not expose {slug} as a public repository. Check the owner
          and repository name, or open it on GitHub if you have private access.
          gitdebt does not ingest private repository data.
        </p>
        <ButtonLink
          href={`https://github.com/${owner}/${repo}`}
          target="_blank"
          rel="noreferrer"
          variant="link"
          className="mt-6 min-h-11"
        >
          Check {slug} on GitHub
        </ButtonLink>
      </section>
    );
  }

  const description = data?.description?.trim();
  const known = figures(data);

  return (
    <section>
      <header className="flex flex-col gap-x-8 gap-y-3 sm:flex-row sm:items-start sm:justify-between">
        <div className="min-w-0">
          <h1 className={cn(TITLE, "break-words")}>{slug}</h1>
          {description && <p className={cn(BODY, MEASURE, "mt-3")}>{description}</p>}
        </div>
        <ButtonLink
          href={`https://github.com/${owner}/${repo}`}
          target="_blank"
          rel="noreferrer"
          variant="link"
          className="min-h-11 shrink-0 self-start"
        >
          Open on GitHub
        </ButtonLink>
      </header>

      {/* The figures, on one baseline. The row keeps its height before the
          live read lands, so the chart under it never jumps. */}
      <dl
        aria-label={`Figures for ${slug}`}
        className="mt-5 flex min-h-7 flex-wrap items-baseline gap-x-8 gap-y-2"
      >
        {known.map((figure) => (
          <div key={figure.label} className="flex items-baseline gap-2.5">
            <dt className={FIELD}>{figure.label}</dt>
            <dd className="font-draft text-[1.25rem] leading-none tabular-nums text-ink">
              {figure.value}
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/**
 * A figure that counts to a new reading.
 *
 * The motion value is seeded with the value it already has, so the first paint
 * is the finished number; the count only ever runs between two real readings.
 */
function CountingFigure({ value }: { value: number }) {
  const mv = useMotionValue(value);
  const display = useTransform(mv, (n) => Math.round(n).toLocaleString());
  const reduceMotion = useReducedMotion();

  useEffect(() => {
    if (reduceMotion || mv.get() === value) {
      mv.set(value);
      return;
    }
    const controls = animate(mv, value, { duration: DURATION.draw, ease: EASE_DRAW });
    return () => controls.stop();
  }, [value, mv, reduceMotion]);

  return <motion.span>{display}</motion.span>;
}
