import type { CSSProperties } from "react";

import { CountingFigure } from "@/components/CountingFigure";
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
  const label = station ?? notation.extent;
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
      {label && (
        <text
          x={(box.plotL + box.plotR) / 2}
          y={box.baselineY + 30}
          dy="0.34em"
          textAnchor="middle"
          className="font-draft tnum"
          fontSize="13"
          letterSpacing="0.1em"
          fill={station ? "var(--signal)" : "var(--ink-3)"}
        >
          <tspan stroke="var(--paper)" strokeWidth="7" paintOrder="stroke" strokeLinejoin="round">
            {label}
          </tspan>
        </text>
      )}
    </>
  );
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
            y={crossing.y - 20}
            textAnchor="middle"
            className="font-mono tnum"
            fontSize="10"
            fill="var(--ink-3)"
          >
            {/* A wide paper halo: the overtaking line climbs steeply through
                exactly this spot. */}
            <tspan stroke="var(--paper)" strokeWidth="6" paintOrder="stroke" strokeLinejoin="round">
              {crossing.month}
            </tspan>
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
            fontSize="10"
            letterSpacing="0.08em"
            fill="var(--ink-2)"
          >
            <tspan stroke="var(--paper)" strokeWidth="4" paintOrder="stroke" strokeLinejoin="round">
              {mark.label}
            </tspan>
          </text>
        </g>
      ))}
    </>
  );
}
