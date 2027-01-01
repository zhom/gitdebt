import { useEffect, useMemo, useRef, useState } from "react";

import { ChartShare } from "@/components/ChartShare";
import { ChartViewer } from "@/components/ChartViewer";
import { CompareField } from "@/components/CompareField";
import { SeriesProvenance } from "@/components/SeriesProvenance";
import { StarHighlights } from "@/components/StarHighlights";
import { StarMoments } from "@/components/StarMoments";
import { StarWait } from "@/components/StarWait";
import type { TracePoint, TraceReading } from "@/components/TraceChart";
import { FULL_VIEW, type ChartView } from "@/lib/chart-range";
import {
  gainsByDay,
  parseDailyStars,
  readingParts,
  readingSentence,
  type DailyStars,
  type Reading,
} from "@/lib/daily-stars";
import {
  isArchiveHistory,
  normalizeAnalyze,
  onRepoData,
  onRepoProgress,
  type AnalyzePayload,
  type AnalyzeResponse,
  type StarPoint,
} from "@/lib/repo-live";
import { starHighlights, starMoments, type GithubRank } from "@/lib/star-insights";
import type { StarWork } from "@/lib/star-wait";

/**
 * A repository's star history: the chart first, its reading above it, its
 * source under it, and the ways to take it away or compare it.
 *
 * It hears the live read through `lib/repo-live.ts` and asks for one thing of
 * its own: the daily export, the first time a reader reaches for the chart or
 * picks a window. The analyze payload is thinned to a reading every week or
 * two, which draws the whole history and cannot answer "how many that day".
 *
 * While the history is still being read, the sheet holds its own height and
 * says so in a sentence; when the history lands, the trace inks in in place.
 */

const CHART_HEIGHT = 440;

type Props = {
  apiBase: string;
  /** `owner/repo`, lower case. */
  repo: string;
  initialData: AnalyzePayload | null;
  embedLink: string;
};

/** What the waiting sheet knows before the first progress frame. */
function workFromData(data: AnalyzeResponse): StarWork {
  if (data.history_status === "restricted") return { phase: "restricted" };
  if (data.history_status === "retrying" || data.history_unavailable) return { phase: "retrying" };
  return { phase: data.pending ? "fetching" : "pending" };
}

export function RepoStarChart({ apiBase, repo, initialData, embedLink }: Props) {
  const seed = useMemo(() => normalizeAnalyze(initialData), [initialData]);
  const [data, setData] = useState<AnalyzeResponse | null>(seed);
  const [work, setWork] = useState<StarWork | null>(null);
  const [daily, setDaily] = useState<DailyStars[] | null>(null);
  const [engaged, setEngaged] = useState(false);
  const [view, setView] = useState<ChartView>(FULL_VIEW);
  const [reading, setReading] = useState<TraceReading | null>(null);
  const [announcement, setAnnouncement] = useState("");

  useEffect(() => onRepoData(repo, setData), [repo]);
  useEffect(() => onRepoProgress(repo, (progress) => setWork(progress.stars)), [repo]);

  const read = data?.history_complete === true && data.history.length >= 2;
  // A reader who left the tab during the wait sees on its icon that it is over.
  const waited = useRef(false);
  useEffect(() => {
    if (data && !read) waited.current = true;
    else if (read && waited.current) {
      waited.current = false;
      void import("@/lib/robot-icon").then(({ cheerFromTab }) => cheerFromTab());
    }
  }, [data, read]);
  const windowed = view.from !== "" || view.to !== "";
  const needDaily = read && (engaged || windowed);

  useEffect(() => {
    if (!needDaily || daily) return;
    let cancelled = false;
    fetch(`${apiBase}/api/repos/${repo}/stars.json`, {
      credentials: "omit",
      headers: { accept: "application/json" },
    })
      .then((response) => (response.ok ? response.json() : null))
      .then((body) => {
        if (!cancelled) setDaily(parseDailyStars(body));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [apiBase, daily, needDaily, repo]);

  const points = useMemo<StarPoint[]>(
    () => (daily ? daily.map((row) => ({ date: row.date, stars: row.total })) : (data?.history ?? [])),
    [daily, data?.history],
  );
  const gains = useMemo(() => (daily ? gainsByDay(daily) : null), [daily]);

  const archive = isArchiveHistory(data);
  const unit = archive ? "star actions" : "stars";

  /**
   * A point on the trace as a reading. A starred day missing from the export
   * gained nothing; a day that lost more stars than it gained states no gain
   * at all, because a negative figure is never put on a repository's page.
   */
  function readingOf(point: TracePoint): Reading {
    const day = point.date.slice(0, 10);
    const gained = gains ? (gains.get(day) ?? 0) : null;
    return {
      date: day,
      total: point.value,
      gained: gained !== null && gained >= 0 ? gained : null,
      since: view.rebase ? view.from : null,
    };
  }

  const [githubRank, setGithubRank] = useState<GithubRank | null>(null);
  useEffect(() => {
    if (!read) return;
    let cancelled = false;
    fetch(`${apiBase}/api/repos/${repo}/rank.json`, {
      credentials: "omit",
      headers: { accept: "application/json" },
    })
      .then((response) => (response.ok ? response.json() : null))
      .then((body) => {
        if (!cancelled && body && typeof body.rank === "number") setGithubRank({ rank: body.rank });
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [apiBase, read, repo]);

  const highlights = useMemo(
    () => (read && data ? starHighlights(data.star_history_insights, githubRank) : []),
    [data, githubRank, read],
  );
  // The stories that sent stars: marked on the trace and listed under it.
  const moments = useMemo(
    () => (read && data ? starMoments(data.star_history_insights) : []),
    [data, read],
  );
  const notes = useMemo(
    () => moments.map((moment) => ({ date: moment.postedOn, label: "HN" })),
    [moments],
  );

  function onReading(next: TraceReading) {
    setReading(next);
    // The pointer is followed by eye; only a keyboard step is spoken.
    if (next.via === "key") setAnnouncement(readingSentence(readingOf(next.point), unit));
  }

  // Before the plot reports its first reading (the server render, and the
  // moment before hydration settles) the line states the latest one, so it
  // is in the markup from the start and never pushes the plot down.
  const latest = points.at(-1);
  const stated = reading?.point ?? (latest ? { date: latest.date, value: latest.stars } : null);
  const parts = stated ? readingParts(readingOf(stated), unit) : null;
  const readout = read && parts && (
    <div className="mb-3">
      <p
        aria-hidden="true"
        className="flex min-h-5 flex-wrap items-baseline gap-x-4 font-mono text-[0.8125rem] tabular-nums"
      >
        <span className="text-ink-2">{parts.date}</span>
        <span className="text-ink">{parts.total}</span>
        {parts.gained && <span className="text-ink-2">{parts.gained}</span>}
      </p>
      <p className="sr-only" aria-live="polite">
        {announcement}
      </p>
    </div>
  );

  const placeholder = data ? (
    <StarWait work={work ?? workFromData(data)} height={CHART_HEIGHT} />
  ) : (
    <div aria-busy="true" style={{ minHeight: CHART_HEIGHT }} />
  );

  return (
    <div
      onPointerEnter={() => setEngaged(true)}
      onFocusCapture={() => setEngaged(true)}
      onTouchStart={() => setEngaged(true)}
    >
      <ChartViewer
        apiBase={apiBase}
        path={`/api/repos/${repo}/chart.svg`}
        alt={`${archive ? "Approximate public star activity" : "Star history"} for ${repo}`}
        priority
        points={points}
        unit={unit}
        syncUrl
        snap
        onReading={onReading}
        onViewChange={setView}
        embedLink={embedLink}
        label={repo}
        readout={readout}
        notes={notes}
        placeholder={data?.history_complete ? undefined : placeholder}
        footer={
          read && (
            <div className="mt-4 flex flex-wrap items-center justify-between gap-x-8 gap-y-1">
              <SeriesProvenance snapshot={data} slug={repo} variant="inline" notice />
              <ChartShare apiBase={apiBase} repo={repo} view={view} />
            </div>
          )
        }
      />
      {read && (
        <>
          {highlights.length > 0 && (
            <div className="mt-6">
              <StarHighlights items={highlights} />
            </div>
          )}
          {moments.length > 0 && (
            <div className="mt-6">
              <StarMoments moments={moments} />
            </div>
          )}
          <div className="mt-6">
            <CompareField repo={repo} />
          </div>
        </>
      )}
    </div>
  );
}
