import { useMemo, useState } from "react";

import { ChartFrame, DATE_RE, type ChartAxis } from "@/components/ChartFrame";
import { ComparisonPlot } from "@/components/comparison/ComparisonPlot";
import type { ComparisonChartSeries } from "@/components/comparison/geometry";
import { EmbedSnippet } from "@/components/EmbedSnippet";
import { RACE_PARAMS, raceGifUrl, type EmbedState } from "@/lib/embed-url";

export type {
  ComparisonChartPoint,
  ComparisonChartSeries,
} from "@/components/comparison/geometry";
export { comparisonColors, type RGB } from "@/components/comparison/pens";

/**
 * Several series on one sheet: the frame and its controls around the plot.
 *
 * The plot (`comparison/ComparisonPlot.tsx`) is SVG, present in the markup
 * before any script runs, and every trace carries a pen colour, a dash pattern
 * and its own label at its own line end, so hue is never the only distinction.
 * The canvas it replaced drew nothing at all without JavaScript, and it opened
 * with a left-to-right wipe that hid the data until the wipe finished: the
 * exact failure the site's motion rule exists to forbid.
 */

type Props = {
  apiBase: string;
  path: string;
  caption: string;
  embedLink: string;
  label: string;
  series: ComparisonChartSeries[];
  height?: number;
};

export function ComparisonSheet({
  apiBase,
  path,
  caption,
  embedLink,
  label,
  series,
  height = 460,
}: Props) {
  const [axis, setAxis] = useState<ChartAxis>("date");
  const [logScale, setLogScale] = useState(false);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");

  const validFrom = DATE_RE.test(from) ? from : "";
  const validTo = DATE_RE.test(to) ? to : "";
  // An inverted range is reported rather than silently applied: emptying the
  // series without saying why reads as a broken chart.
  const inverted = Boolean(validFrom && validTo && validFrom > validTo);
  const appliedFrom = inverted ? "" : validFrom;
  const appliedTo = inverted ? "" : validTo;

  const visibleSeries = useMemo(() => {
    const fromMs = appliedFrom
      ? Date.parse(`${appliedFrom}T00:00:00Z`)
      : -Infinity;
    const toMs = appliedTo ? Date.parse(`${appliedTo}T23:59:59Z`) : Infinity;
    return series
      .map((item) => ({
        ...item,
        points: item.points.filter((point) => {
          const at = Date.parse(point.date);
          return Number.isFinite(at) && at >= fromMs && at <= toMs;
        }),
      }))
      .filter((item) => item.points.length >= 2);
  }, [appliedFrom, appliedTo, series]);

  const state: EmbedState = {
    type: axis,
    log: logScale,
    from: appliedFrom,
    to: appliedTo,
  };

  return (
    <ChartFrame
      title={caption}
      axis={axis}
      onAxisChange={setAxis}
      logScale={logScale}
      onLogScaleChange={setLogScale}
      from={from}
      to={to}
      onFromChange={setFrom}
      onToChange={setTo}
      onReset={() => {
        setFrom("");
        setTo("");
      }}
      inverted={inverted}
      embed={
        <EmbedSnippet
          apiBase={apiBase}
          chartPath={path}
          linkHref={embedLink}
          label={label}
          state={state}
          gifParams={RACE_PARAMS}
          variant="menu"
        />
      }
    >
      {/* The plot states its own shortfall — the sheet does not need a second
          copy of that sentence, and two copies is how they drift apart. */}
      <ComparisonPlot
        series={visibleSeries}
        axis={axis}
        logScale={logScale}
        height={height}
        gifHref={raceGifUrl(apiBase, path, state)}
      />
    </ChartFrame>
  );
}
