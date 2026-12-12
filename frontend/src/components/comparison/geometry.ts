import {
  MAX_DRAWN_VERTICES,
  polylineLength,
  shortDate,
  spanLabel,
  stride,
  valueFraction,
  type ChartAxis,
  type Sample,
} from "@/components/ChartFrame";
import { comparisonPenIndices } from "@/lib/pens";
import { spreadLabels } from "@/lib/race-labels";
import {
  cutAt,
  indexedPath,
  valueAt,
  type IndexedPath,
  type Point,
} from "@/lib/time-path";
import { ageTicks, dateTicks } from "@/lib/time-ticks";
import {
  calendarEasing,
  crossingTime,
  traceCrossings,
  traceMilestones,
  type Box,
} from "@/lib/trace-marks";

import { PENS, type Pen } from "./pens";

/**
 * The comparison sheet's geometry, computed once per render from the data, the
 * axis, the scale and the measured width. The markup and the replay both read
 * it, so a frame the loop writes and a frame React renders are lettered by the
 * same functions and the finished drawing is identical either way.
 */

export type ComparisonChartPoint = { date: string; stars: number };
export type ComparisonChartSeries = { slug: string; points: ComparisonChartPoint[] };

export const PAD_L = 14;
export const PAD_T = 30;
export const PAD_B = 46;

/**
 * Vertical room one end-label block needs: an identifier over a value.
 * Measured, not guessed: the value line sits 13 below its identifier and
 * descends about 3 more, so anything under 26 lets the next identifier's caps
 * bite into the value above it.
 */
export const LABEL_PITCH = 28;

/** The gap from the playhead (or the plot's edge) to the label column. */
export const LABEL_OFFSET = 17;

/**
 * The time the pens take to cross the whole sheet when it first draws.
 *
 * Every pen moves at the same pace through time and starts when time reaches
 * its first star, so at any instant all the pens stand on the same date: the
 * draw is the race itself. On the timeline axis every series starts together,
 * so it races by age instead.
 */
export const RACE_MS = 1800;

export type SheetBox = {
  width: number;
  height: number;
  plotL: number;
  plotT: number;
  plotR: number;
  plotW: number;
  plotH: number;
  baselineY: number;
  /** Characters an identifier may take in the label column. */
  charBudget: number;
};

export function sheetBox(width: number, height: number): SheetBox {
  const gutter = Math.round(Math.min(210, Math.max(96, width * 0.26)));
  const plotW = Math.max(40, width - PAD_L - gutter);
  const plotH = Math.max(40, height - PAD_T - PAD_B);
  return {
    width,
    height,
    plotL: PAD_L,
    plotT: PAD_T,
    plotR: PAD_L + plotW,
    plotW,
    plotH,
    baselineY: PAD_T + plotH,
    charBudget: Math.max(6, Math.floor((gutter - 22) / 6)),
  };
}

/* ── The data ────────────────────────────────────────────────────────────── */

export type Reading = { at: number; value: number };

export type ParsedSeries = {
  slug: string;
  pen: Pen;
  /** Every reading, for values and the screen-reader table. */
  readings: Reading[];
  times: Float64Array;
  values: Float64Array;
  /** The thinned readings the trace is drawn through. */
  drawnTimes: Float64Array;
  drawnValues: Float64Array;
  first: number;
  last: number;
};

const column = (readings: Reading[], key: keyof Reading) =>
  Float64Array.from(readings, (reading) => reading[key]);

export function parseSeries(series: ComparisonChartSeries[]): ParsedSeries[] {
  const pens = comparisonPenIndices(series.map((item) => item.slug));
  return series
    .map((item) => {
      const readings = item.points
        .map((point) => ({ at: Date.parse(point.date), value: point.stars }))
        .filter((point) => Number.isFinite(point.at) && Number.isFinite(point.value))
        .sort((a, b) => a.at - b.at);
      const drawn = stride(readings, MAX_DRAWN_VERTICES);
      return {
        slug: item.slug,
        pen: PENS[pens.get(item.slug) ?? 0],
        readings,
        times: column(readings, "at"),
        values: column(readings, "value"),
        drawnTimes: column(drawn, "at"),
        drawnValues: column(drawn, "value"),
        first: readings[0]?.at ?? 0,
        last: readings[readings.length - 1]?.at ?? 0,
      };
    })
    .filter((item) => item.readings.length >= 2);
}

export type Domain = {
  minDate: number;
  maxDate: number;
  /** The oldest series' age at its latest reading. */
  maxAge: number;
  maxValue: number;
};

export function domainOf(parsed: ParsedSeries[]): Domain {
  return {
    minDate: Math.min(...parsed.map((item) => item.first)),
    maxDate: Math.max(...parsed.map((item) => item.last)),
    maxAge: Math.max(1, ...parsed.map((item) => item.last - item.first)),
    maxValue: Math.max(1, ...parsed.flatMap((item) => Array.from(item.values))),
  };
}

/** The playhead's span on an axis: calendar time, or age since a first star. */
export function axisSpan(domain: Domain, axis: ChartAxis) {
  return axis === "date"
    ? { start: domain.minDate, span: Math.max(1, domain.maxDate - domain.minDate) }
    : { start: 0, span: domain.maxAge };
}

/** Where a series' own clock stands when the sheet's stands at `progress`. */
export function seriesTime(
  series: ParsedSeries,
  domain: Domain,
  axis: ChartAxis,
  progress: number,
): number {
  const { start, span } = axisSpan(domain, axis);
  return (axis === "date" ? start : series.first) + progress * span;
}

/** A series' reading at a moment of its own clock, or null before it began. */
export function readingAt(series: ParsedSeries, at: number): Sample | null {
  const cut = cutAt(series.times, at);
  if (!cut) return null;
  const end = at >= series.last;
  return {
    at: end ? series.last : at,
    value: valueAt(series.values, cut),
    approximate: end ? at !== series.last : cut.fraction > 0,
  };
}

/* ── The drawing ─────────────────────────────────────────────────────────── */

export type Trace = {
  slug: string;
  pen: Pen;
  series: ParsedSeries;
  line: { xs: Float64Array; ys: Float64Array };
  path: IndexedPath;
  start: Point;
  end: Point;
  length: number;
  easing: string;
  /** When this pen starts, and how long it takes, at the shared pace. */
  begins: number;
  lasts: number;
};

export function traceLine(
  series: ParsedSeries,
  domain: Domain,
  axis: ChartAxis,
  log: boolean,
  box: SheetBox,
): { xs: Float64Array; ys: Float64Array } {
  const { start, span } = axisSpan(domain, axis);
  const origin = axis === "date" ? start : series.first;
  const xs = series.drawnTimes.map((at) => box.plotL + ((at - origin) / span) * box.plotW);
  const ys = series.drawnValues.map(
    (value) => box.baselineY - valueFraction(value, domain.maxValue, log) * box.plotH,
  );
  return { xs, ys };
}

export function buildTraces(
  parsed: ParsedSeries[],
  domain: Domain,
  axis: ChartAxis,
  log: boolean,
  box: SheetBox,
): Trace[] {
  return parsed.map((series) => {
    const line = traceLine(series, domain, axis, log, box);
    const vertices = Array.from(line.xs, (x, i) => ({ x, y: line.ys[i] }));
    const start = vertices[0];
    const end = vertices[vertices.length - 1];
    return {
      slug: series.slug,
      pen: series.pen,
      series,
      line,
      path: indexedPath(line),
      start,
      end,
      length: polylineLength(vertices),
      easing: calendarEasing(vertices),
      begins: Math.round(((start.x - box.plotL) / box.plotW) * RACE_MS),
      lasts: Math.max(120, Math.round(((end.x - start.x) / box.plotW) * RACE_MS)),
    };
  });
}

/* ── Notation that waits for the pen ─────────────────────────────────────── */

/** A mark on the sheet, revealed when its series' clock reaches `at`. */
export type RaceMark = {
  key: string;
  /** The series whose clock reveals it. */
  series: number;
  at: number;
  x: number;
  y: number;
  /** Milliseconds into the first draw at which the pen reaches it. */
  delay: number;
};

export type Crossing = RaceMark & { month: string };

/**
 * Where one line overtakes another. Crossings are dates, so they are marked on
 * the calendar axis only. Which lines cross is decided on the data alone, on a
 * fixed virtual sheet, and the full readings then say WHEN: measured on the
 * drawn paths instead, the answer moved with the sheet's width.
 */
export function findCrossings(
  parsed: ParsedSeries[],
  domain: Domain,
  axis: ChartAxis,
  log: boolean,
  box: SheetBox,
): Crossing[] {
  if (axis !== "date") return [];
  const SHEET = 1000;
  const { start, span } = axisSpan(domain, axis);
  const virtual = parsed.map((series) =>
    Array.from(series.drawnTimes, (at, i) => ({
      x: ((at - start) / span) * SHEET,
      y: SHEET - valueFraction(series.drawnValues[i], domain.maxValue, log) * SHEET,
    })),
  );
  return traceCrossings(virtual, { baselineY: SHEET, plotH: SHEET, xMax: SHEET }).map(
    (crossing) => {
      const estimate = start + (crossing.x / SHEET) * span;
      const a = parsed[crossing.a];
      const at = crossingTime(a.readings, parsed[crossing.b].readings, estimate, span / 40) ?? estimate;
      const reading = readingAt(a, at);
      const x = box.plotL + ((at - start) / span) * box.plotW;
      const month = shortDate(at).toUpperCase();
      return {
        // Keyed by the overtake itself, never by where it is drawn: a live
        // read that adds a day moves x by a pixel, and a key that moved with
        // it rebuilt the mark and replayed it after the race.
        key: `x:${a.slug}:${parsed[crossing.b].slug}:${month}`,
        series: crossing.a,
        at,
        x,
        y: reading
          ? box.baselineY - valueFraction(reading.value, domain.maxValue, log) * box.plotH
          : box.baselineY - (1 - crossing.y / SHEET) * box.plotH,
        delay: Math.round(((x - box.plotL) / box.plotW) * RACE_MS),
        month,
      };
    },
  );
}

export type Milestone = RaceMark & { label: string; labelX: number; labelY: number };

const MILESTONE_FONT = 10;

/**
 * The 100, 1K, 10K and 100K crossings of every series that the sheet has room
 * to letter. Each is kept clear of the scale label, the label column, the
 * crossing stamps and every mark already kept, and none is lettered in the
 * tangle along the baseline. There is no drop line on a comparison (it would
 * cut every trace below), so there is no drop column to keep clear.
 */
export function findMilestones(
  traces: Trace[],
  crossings: Crossing[],
  domain: Domain,
  axis: ChartAxis,
  box: SheetBox,
): Milestone[] {
  const { span } = axisSpan(domain, axis);
  const kept: Milestone[] = [];
  const avoid: Box[] = [
    { x0: 0, y0: 0, x1: box.plotL + 150, y1: box.plotT },
    { x0: 0, y0: 0, x1: box.plotL + 6, y1: box.height },
    { x0: box.plotR - 4, y0: 0, x1: box.width, y1: box.height },
    ...crossings.map((c) => ({ x0: c.x - 30, y0: c.y - 32, x1: c.x + 30, y1: c.y + 4 })),
  ];
  traces.forEach((trace, index) => {
    const vertices = Array.from(trace.line.xs, (x, i) => ({
      x,
      y: trace.line.ys[i],
      value: trace.series.drawnValues[i],
    }));
    const origin = axis === "date" ? domain.minDate : trace.series.first;
    for (const mark of traceMilestones(vertices, {
      baselineY: Number.NEGATIVE_INFINITY,
      fontSize: MILESTONE_FONT,
      avoid,
      duration: trace.lasts,
      calendar: true,
    })) {
      if (box.baselineY - mark.y < 14) continue;
      kept.push({
        key: `m:${trace.slug}:${mark.threshold}`,
        series: index,
        at: origin + ((mark.x - box.plotL) / box.plotW) * span,
        x: mark.x,
        y: mark.y,
        delay: trace.begins + mark.delay,
        label: mark.label,
        labelX: mark.labelX,
        labelY: mark.labelY,
      });
      avoid.push({ x0: mark.labelX - 30, y0: mark.labelY - 12, x1: mark.x + 5, y1: mark.y + 5 });
    }
  });
  return kept;
}

/* ── The axes ────────────────────────────────────────────────────────────── */

export type AxisNotation = {
  axis: ChartAxis;
  ticks: { x: number; label: string }[];
  extent: string;
};

/** Stations on the baseline, clear of the two extension lines at its ends. */
export function axisNotation(domain: Domain, axis: ChartAxis, box: SheetBox): AxisNotation {
  const { start, span } = axisSpan(domain, axis);
  const maxCount = Math.max(1, Math.floor(box.plotW / 84));
  const ticks = (axis === "date" ? dateTicks(start, start + span, maxCount) : ageTicks(span, maxCount))
    .map((tick) => ({ x: box.plotL + ((tick.at - start) / span) * box.plotW, label: tick.label }))
    .filter((tick) => tick.x > box.plotL + 24 && tick.x < box.plotR - 24);
  return {
    axis,
    ticks,
    extent:
      axis === "date"
        ? spanLabel(domain.minDate, domain.maxDate)
        : `${spanLabel(0, domain.maxAge)} SINCE FIRST STAR`,
  };
}

/** Where the playhead stands, as the sheet states it. */
export function stationLabel(domain: Domain, axis: ChartAxis, progress: number): string {
  const { start, span } = axisSpan(domain, axis);
  if (axis === "date") return shortDate(start + progress * span).toUpperCase();
  return spanLabel(0, progress * span) || "0 MO";
}

/* ── The labels ──────────────────────────────────────────────────────────── */

/** The label slots for a set of line ends. */
export function labelSlots(heads: { key: string; y: number }[], box: SheetBox) {
  return spreadLabels(heads, box.plotT + 4, box.baselineY - 8, LABEL_PITCH);
}

/** Fit an identifier to the gutter. Owner first, then the repository name
 *  alone, then a hard cut: never a string running off the sheet. */
export function fitLabel(slug: string, budget: number): string {
  if (slug.length <= budget) return slug;
  const name = slug.slice(slug.indexOf("/") + 1);
  if (name.length <= budget) return name;
  return `${name.slice(0, Math.max(1, budget - 1))}…`;
}

const fixed = (n: number) => n.toFixed(2);

export const translate = (x: number, y: number) => `translate(${fixed(x)} ${fixed(y)})`;

/** The leader from a reading on the trace to its label at (`labelX`, `labelY`). */
export function leaderPath(mark: Point, labelX: number, labelY: number): string {
  return `M${fixed(mark.x)} ${fixed(mark.y)} L${fixed(labelX - 9)} ${fixed(labelY)} L${fixed(labelX - 4)} ${fixed(labelY)}`;
}
