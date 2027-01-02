import type { CSSProperties } from "react";

import { CountingFigure } from "@/components/CountingFigure";
import { letteringBox } from "@/lib/label-cut";
import { formatCompact } from "@/lib/star-insights";

import type { AxisNotation, Crossing, Milestone, SheetBox, Trace } from "./geometry";

/**
 * The comparison sheet's notation: the marks drawn on and around the traces.
 * Each is a pure function of the geometry, so the live sheet and the layer
 * fading out under a morph letter them the same way.
 */

export type Notation = {
  axis: AxisNotation;
  scale: { max: number; log: boolean };
  crossings: Crossing[];
  milestones: Milestone[];
};

export const cssVars = (vars: Record<string, string>) => vars as CSSProperties;

/** Mark dots scale about their own centre when the pen reaches them. */
const OWN_CENTRE: CSSProperties = { transformBox: "fill-box", transformOrigin: "center" };

export function PenMark({ stroke }: { stroke: string }) {
  return (
    <>
      <circle r="5" fill="var(--paper)" stroke={stroke} strokeWidth="1" />
      <circle r="1.75" fill={stroke} />
    </>
  );
}

export function SectionLine({ x, box }: { x: number; box: SheetBox }) {
  return (
    <>
      <line
        x1={x}
        y1={box.plotT}
        x2={x}
        y2={box.baselineY}
        stroke="var(--signal)"
        strokeWidth="1"
        strokeDasharray="3 3"
        strokeLinecap="round"
      />
      <path d={`M${x.toFixed(2)} ${box.baselineY} l-4 8 l8 0 z`} fill="var(--signal)" />
    </>
  );
}

export function ScaleLabel({
  scale,
  box,
  counting = false,
}: {
  scale: Notation["scale"];
  box: SheetBox;
  counting?: boolean;
}) {
  return (
    <text
      x={box.plotL + 10}
      y={box.plotT - 9}
      className="font-draft tnum"
      fontSize="12"
      letterSpacing="0.09em"
      fill="var(--ink-3)"
    >
      {counting ? <CountingFigure svg value={scale.max} format={formatCompact} /> : formatCompact(scale.max)}
      {` STARS${scale.log ? " · LOG" : ""}`}
    </text>
  );
}

/** From the baseline down to the dimension line under it. */
export const AXIS_DROP = 30;

/** The value on that line: the whole span, or the station being read. */
export function axisLettering(notation: AxisNotation, box: SheetBox, station: string | null) {
  return {
    text: station ?? notation.extent,
    x: (box.plotL + box.plotR) / 2,
    y: box.baselineY + AXIS_DROP,
    size: 13,
  };
}

/**
 * The baseline's stations and the dimension under them. The dimension states
 * the whole span at rest and the station being read while the pointer is on
 * it: one line, one value, never two values fighting for one place.
 */
export function AxisMarks({
  notation,
  box,
  station,
}: {
  notation: AxisNotation;
  box: SheetBox;
  station: string | null;
}) {
  const label = axisLettering(notation, box, station);
  return (
    <>
      {notation.ticks.map((tick) => (
        <g key={tick.label}>
          <line
            x1={tick.x}
            y1={box.baselineY}
            x2={tick.x}
            y2={box.baselineY + 4}
            stroke="var(--rule-strong)"
            strokeWidth="0.5"
          />
          <text
            x={tick.x}
            y={box.baselineY + 15}
            textAnchor="middle"
            className="font-mono tnum"
            fontSize="10"
            fill="var(--ink-3)"
          >
            {tick.label}
          </text>
        </g>
      ))}
      {label.text && (
        <text
          x={label.x}
          y={label.y}
          dy="0.34em"
          textAnchor="middle"
          className="font-draft tnum"
          fontSize={label.size}
          letterSpacing="0.1em"
          fill={station ? "var(--signal)" : "var(--ink-3)"}
        >
          {label.text}
        </text>
      )}
    </>
  );
}

const MARK_SIZE = 10;
/** From a crossing up to the baseline of its month. */
const MONTH_RISE = 20;
/** Geist Mono, which letters the month of a crossing. */
const MONO_ADVANCE = 0.6;

/**
 * Where the traces are cut for the labels of `RaceMarks`. The overtaking line
 * climbs steeply through exactly the spot that its month is lettered in.
 */
export function markCuts({ crossings, milestones }: Pick<Notation, "crossings" | "milestones">) {
  return [
    ...crossings.map(({ x, y, month }) => ({
      text: month,
      x,
      y: y - MONTH_RISE,
      size: MARK_SIZE,
      anchor: "middle" as const,
      advance: MONO_ADVANCE,
    })),
    ...milestones.map(({ label, labelX, labelY }) => ({
      text: label,
      x: labelX,
      y: labelY,
      size: MARK_SIZE,
      anchor: "end" as const,
    })),
  ].map(letteringBox);
}

/**
 * Where one line overtakes another, and where each crosses 100, 1K, 10K and
 * 100K stars. On the first draw each is marked the moment its pen reaches it;
 * in a replay the frame loop shows it as the playhead passes. Ink, never red:
 * a crossing is a datum on two series, not the reading the sheet delivers.
 */
export function RaceMarks({
  drawing,
  crossings,
  milestones,
  traces,
  animated,
  keyed = true,
}: {
  drawing: string;
  crossings: Crossing[];
  milestones: Milestone[];
  traces: Trace[];
  animated: boolean;
  /** Only the live layer is driven by the replay. */
  keyed?: boolean;
}) {
  const settles = animated ? "settles" : undefined;
  const delay = (ms: number) => cssVars({ "--draw-delay": `${Math.round(ms)}ms` });
  return (
    <>
      {crossings.map((crossing) => (
        <g
          key={`${drawing}:${crossing.key}`}
          data-mark={keyed ? crossing.key : undefined}
          style={delay(crossing.delay)}
          aria-hidden="true"
        >
          <line
            x1={crossing.x}
            y1={crossing.y - 4}
            x2={crossing.x}
            y2={crossing.y - 16}
            stroke="var(--ink-3)"
            strokeWidth="0.75"
            className={animated ? "rises" : undefined}
            style={
              animated
                ? cssVars({ "--draw-length": "13", animationDelay: "calc(var(--draw-delay) + 60ms)" })
                : undefined
            }
          />
          <circle
            data-mark-dot={keyed ? crossing.key : undefined}
            cx={crossing.x}
            cy={crossing.y}
            r="2.5"
            fill="var(--ink)"
            className={settles}
            style={animated ? undefined : OWN_CENTRE}
          />
          <text
            x={crossing.x}
            y={crossing.y - MONTH_RISE}
            textAnchor="middle"
            className="font-mono tnum"
            fontSize={MARK_SIZE}
            fill="var(--ink-3)"
          >
            {crossing.month}
          </text>
        </g>
      ))}
      {milestones.map((mark) => (
        <g
          key={`${drawing}:${mark.key}`}
          data-mark={keyed ? mark.key : undefined}
          style={delay(mark.delay)}
          aria-hidden="true"
        >
          <circle
            data-mark-dot={keyed ? mark.key : undefined}
            cx={mark.x}
            cy={mark.y}
            r="3"
            fill="var(--paper)"
            stroke={traces[mark.series]?.pen.stroke}
            strokeWidth="1.25"
            className={settles}
            style={animated ? undefined : OWN_CENTRE}
          />
          <text
            x={mark.labelX}
            y={mark.labelY}
            textAnchor="end"
            className="font-draft tnum"
            fontSize={MARK_SIZE}
            letterSpacing="0.08em"
            fill="var(--ink-2)"
          >
            {mark.label}
          </text>
        </g>
      ))}
    </>
  );
}
