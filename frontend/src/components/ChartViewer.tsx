import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { ChartFrame } from "@/components/ChartFrame";
import { EmbedSnippet } from "@/components/EmbedSnippet";
import { PANEL } from "@/components/style-tokens";
import { TraceChart, type TracePoint, type TraceReading } from "@/components/TraceChart";
import {
  FULL_VIEW,
  dayOf,
  parseChartView,
  viewUrl,
  windowSeries,
  withChartView,
  withRange,
  type ChartAxis,
  type ChartView,
} from "@/lib/chart-range";
import { MEDIA_RENDER_REVISION } from "@/lib/media";
import type { StarPoint } from "@/lib/repo-live";
import { useRenderedTheme } from "@/lib/rendered-theme";
import { cn } from "@/lib/utils";

/**
 * One star series, on a sheet with its controls.
 *
 * It owns the view: the window, the scale, the axis, and whether the window
 * counts from zero. It windows the series the way the API windows its assets,
 * so the drawing, the embed snippet and every download agree. With `syncUrl`
 * the view lives in the page address, so a copied link opens the same chart.
 *
 * Everything that belongs to one repository (the live read, the daily
 * readings, the waiting state, provenance, sharing) is the caller's, handed
 * in through the slots. With fewer than two readings and no placeholder, the
 * sheet shows the server-rendered SVG, the same drawing a README embeds.
 */

export type ChartType = ChartAxis;

/** One shared empty series, so a caller passing none never loops an effect. */
const NO_POINTS: StarPoint[] = [];

const CHART_HEIGHT = 440;

type Props = {
  apiBase: string;
  path: string;
  alt: string;
  caption?: string;
  embedLink?: string;
  label?: string;
  priority?: boolean;
  points?: StarPoint[];
  /** Plural noun for the plotted value. */
  unit?: string;
  /** Read the view from the page address and keep it there. */
  syncUrl?: boolean;
  /** Stand on recorded readings only, and read them by keyboard. */
  snap?: boolean;
  onReading?: (reading: TraceReading) => void;
  onViewChange?: (view: ChartView) => void;
  /** Lettered above the plot. */
  readout?: ReactNode;
  /** Under the plot, inside the sheet. */
  footer?: ReactNode;
  /** Instead of the server image while there are fewer than two readings. */
  placeholder?: ReactNode;
  /** Dated notes drawn on the trace. */
  notes?: { date: string; label: string }[];
};

export function ChartViewer({
  apiBase,
  path,
  alt,
  caption,
  embedLink,
  label,
  priority = false,
  points = NO_POINTS,
  unit = "stars",
  syncUrl = false,
  snap = false,
  onReading,
  onViewChange,
  readout,
  footer,
  placeholder,
  notes,
}: Props) {
  const [view, setView] = useState<ChartView>(FULL_VIEW);
  const [synced, setSynced] = useState(!syncUrl);
  const [touched, setTouched] = useState(false);
  const theme = useRenderedTheme();
  const viewListener = useRef(onViewChange);
  viewListener.current = onViewChange;

  // The address is read after hydration, never during it: the server drew the
  // full range, and a first client render that disagreed would be a mismatch.
  // A view arriving from the address is a new drawing, so it is drawn again.
  useEffect(() => {
    if (!syncUrl) return;
    setView(parseChartView(window.location.search));
    setSynced(true);
  }, [syncUrl]);

  useEffect(() => {
    viewListener.current?.(view);
    if (!syncUrl || !synced) return;
    const { pathname, search, hash } = window.location;
    const next = withChartView(search, view);
    if (next !== search) {
      window.history.replaceState(window.history.state, "", `${pathname}${next}${hash}`);
    }
  }, [view, syncUrl, synced]);

  /** Every control writes through an updater: a preset sets both ends in one
   *  click, and each end must see the other's new value. */
  function change(update: (current: ChartView) => ChartView) {
    setTouched(true);
    setView(update);
  }

  const latest = points[points.length - 1]?.date.slice(0, 10);
  const visible = useMemo(() => windowSeries(points, view), [points, view]);
  const trace = useMemo<TracePoint[]>(
    () => visible.map((point) => ({ date: point.date, value: point.stars })),
    [visible],
  );

  const imageSrc = viewUrl(`${apiBase}${path}`, view, [
    ["animate", touched ? "0" : "1"],
    ["render", String(MEDIA_RENDER_REVISION)],
    ["theme", theme],
  ]);

  // While a placeholder holds the chart's place there is nothing to set a
  // range on, so the sheet carries the placeholder and no controls.
  if (trace.length < 2 && placeholder) {
    return <figure className={cn(PANEL, "min-w-0 max-w-full")}>{placeholder}</figure>;
  }

  return (
    <ChartFrame
      title={caption}
      axis={view.axis}
      onAxisChange={(axis) => change((current) => ({ ...current, axis }))}
      logScale={view.log}
      onLogScaleChange={(log) => change((current) => ({ ...current, log }))}
      from={view.from}
      to={view.to}
      onFromChange={(from) => change((current) => withRange(current, from, current.to))}
      onToChange={(to) => change((current) => withRange(current, current.from, to))}
      onReset={() => change((current) => withRange(current, "", ""))}
      inverted={false}
      latest={latest}
      rebase={view.rebase}
      onRebaseChange={(rebase) => change((current) => ({ ...current, rebase }))}
      embed={
        embedLink && label ? (
          <EmbedSnippet
            apiBase={apiBase}
            chartPath={path}
            linkHref={embedLink}
            label={label}
            state={{
              type: view.axis,
              log: view.log,
              from: view.from,
              to: view.to,
              rebase: view.rebase,
            }}
            variant="menu"
          />
        ) : undefined
      }
    >
      {readout}
      {trace.length >= 2 ? (
        <TraceChart
          points={trace}
          axis={view.axis}
          logScale={view.log}
          height={CHART_HEIGHT}
          valueLabel={unit}
          milestones={!view.rebase}
          snap={snap}
          notes={notes}
          onReading={onReading}
          onSelectRange={(from, to) => {
            const [first, last] = [dayOf(from), dayOf(to)];
            if (first !== last) change((current) => withRange(current, first, last));
          }}
          label={alt}
        />
      ) : (
        <img
          src={imageSrc}
          alt={alt}
          loading={priority ? "eager" : "lazy"}
          fetchPriority={priority ? "high" : "auto"}
          decoding="async"
          className="block w-full select-none"
          draggable={false}
        />
      )}
      {footer}
    </ChartFrame>
  );
}
