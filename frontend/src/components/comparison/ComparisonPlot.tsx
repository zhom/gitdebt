import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";

import {
  clamp01,
  fullDate,
  stillDrawing,
  stride,
  usePlotWidth,
  valueFraction,
  type ChartAxis,
} from "@/components/ChartFrame";
import { CountingFigure } from "@/components/CountingFigure";
import { ReplayControls } from "@/components/replay/ReplayControls";
import { useReplay } from "@/components/replay/useReplay";
import { CAPTION } from "@/components/style-tokens";
import { formatCompact } from "@/lib/star-insights";

import {
  LABEL_OFFSET,
  RACE_MS,
  axisNotation,
  axisSpan,
  buildTraces,
  domainOf,
  findCrossings,
  findMilestones,
  fitLabel,
  labelSlots,
  leaderPath,
  parseSeries,
  readingAt,
  seriesTime,
  sheetBox,
  stationLabel,
  translate,
  type AxisNotation,
  type ComparisonChartSeries,
  type Crossing,
  type Milestone,
  type SheetBox,
  type Trace,
} from "./geometry";
import { createRaceFrame, type RaceFrame, type RaceGeometry } from "./race-frame";

/**
 * Several series on one sheet, drawn as an overlay of plotted traces, and
 * replayed as a race on demand.
 *
 * The rule that shapes this file: HUE IS NEVER THE ONLY DISTINCTION. Every
 * trace carries a pen colour AND a dash pattern AND its own label lettered at
 * its own line end on a leader, so the sheet is readable in greyscale, on a
 * projector, and by someone who cannot tell two of the pens apart.
 *
 * Like every chart here it is SVG, present in the markup before any script
 * runs, and it opens finished. It first draws itself as a race (`RACE_MS`, CSS
 * only, rewound below the fold by `draw-on-view`). After that, the reader
 * drives it: Replay runs the race again from the first star with the labels
 * riding the line heads, the scrubber stops it on any date, and a new axis or
 * scale carries every point to its new place instead of drawing a new sheet.
 * Those frames are written by `race-frame.ts`; this file only renders the
 * finished drawing they start from and end on.
 */

type Notation = {
  axis: AxisNotation;
  scale: { max: number; log: boolean };
  crossings: Crossing[];
  milestones: Milestone[];
};

/** What the sheet lettered before a new axis or scale, while it fades. */
type FromLayers = Partial<{
  axis: AxisNotation;
  scale: Notation["scale"];
  marks: Pick<Notation, "crossings" | "milestones">;
}>;

const cssVars = (vars: Record<string, string>) => vars as CSSProperties;

/** Mark dots scale about their own centre when the pen reaches them. */
const OWN_CENTRE: CSSProperties = { transformBox: "fill-box", transformOrigin: "center" };

export function ComparisonPlot({
  series,
  axis,
  logScale,
  height,
}: {
  series: ComparisonChartSeries[];
  axis: ChartAxis;
  logScale: boolean;
  height: number;
}) {
  const uid = useId();
  const rootRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const width = usePlotWidth(rootRef);
  const [probe, setProbe] = useState<number | null>(null);
  const [fromLayers, setFromLayers] = useState<FromLayers | null>(null);
  const [morphedFor, setMorphedFor] = useState<string | null>(null);

  const parsed = useMemo(() => parseSeries(series), [series]);
  const box = useMemo(() => sheetBox(width, height), [width, height]);
  const domain = useMemo(() => domainOf(parsed), [parsed]);
  const traces = useMemo(
    () => buildTraces(parsed, domain, axis, logScale, box),
    [parsed, domain, axis, logScale, box],
  );
  const crossings = useMemo(
    () => findCrossings(parsed, domain, axis, logScale, box),
    [parsed, domain, axis, logScale, box],
  );
  const milestones = useMemo(
    () => findMilestones(traces, crossings, domain, axis, box),
    [traces, crossings, domain, axis, box],
  );
  const axisNotes = useMemo(() => axisNotation(domain, axis, box), [domain, axis, box]);

  /** A new set of series or a new range is a new drawing, drawn again. A new
   *  axis or scale is the same drawing carried to new positions. */
  const drawing = `${parsed.map((item) => item.slug).join(",")}:${domain.minDate}:${domain.maxDate}`;
  const geometry = useMemo<RaceGeometry>(
    () => ({
      key: `${drawing}:${width}:${height}`,
      axis,
      log: logScale,
      box,
      domain,
      traces,
      marks: [...crossings, ...milestones],
    }),
    [drawing, width, height, axis, logScale, box, domain, traces, crossings, milestones],
  );
  const notation: Notation = {
    axis: axisNotes,
    scale: { max: domain.maxValue, log: logScale },
    crossings,
    milestones,
  };

  const raceRef = useRef<RaceFrame | null>(null);
  raceRef.current ??= createRaceFrame(() => setFromLayers(null));
  const race = raceRef.current;

  const replay = useReplay({ rootRef, draw: race.draw, resetKey: drawing });
  const engaged = replay.touched || morphedFor === drawing;

  const station = useCallback(
    (progress: number) => stationLabel(domain, axis, progress),
    [domain, axis],
  );

  // After every commit: find the elements again, and if the axis or the scale
  // changed on the same drawing, carry the lines from where they stand to
  // where React just put them, before the browser paints either.
  const lastNotation = useRef(notation);
  useLayoutEffect(() => {
    const previous = race.geometry();
    const before = lastNotation.current;
    lastNotation.current = notation;
    race.bind(svgRef.current);
    race.setReduced(replay.reduced);
    const same = previous?.key === geometry.key;
    const newAxis = same && previous.axis !== geometry.axis;
    const newScale = same && previous.log !== geometry.log;
    const from = (newAxis || newScale) && !replay.reduced ? race.shown() : null;
    if (previous !== geometry) race.setGeometry(geometry);
    // A new axis is a new clock: the playhead returns to the finished sheet.
    if (newAxis) replay.finish();
    if (from && previous) {
      const progress = replay.progress();
      const reached = (marks: Milestone[] | Crossing[]) =>
        marks.filter(
          (mark) =>
            progress >= 1 ||
            mark.at <= seriesTime(previous.traces[mark.series].series, previous.domain, previous.axis, progress),
        );
      race.startMorph(from);
      setFromLayers({
        axis: newAxis ? before.axis : undefined,
        scale: newScale ? before.scale : undefined,
        marks: {
          crossings: reached(before.crossings) as Crossing[],
          milestones: reached(before.milestones) as Milestone[],
        },
      });
      setMorphedFor(drawing);
      setProbe(null);
    }
    if (from || race.active() || !replay.finished) replay.redraw();
  });

  useEffect(() => {
    if (!replay.finished) setProbe(null);
  }, [replay.finished]);

  // The wrapper is rendered either way, so the width measurement is attached
  // before the sheet has two drawable series.
  if (traces.length < 2) {
    return (
      <div ref={rootRef}>
        <p className={`${CAPTION} py-6`} aria-live="polite">
          This range needs at least two repositories with recorded star history.
        </p>
      </div>
    );
  }

  const { plotL, plotT, plotR, plotW, plotH, baselineY } = box;
  const yOf = (value: number) => baselineY - valueFraction(value, domain.maxValue, logScale) * plotH;

  const readings = traces.map((trace) => ({
    trace,
    reading:
      probe === null
        ? readingAt(trace.series, trace.series.last)
        : readingAt(trace.series, seriesTime(trace.series, domain, axis, probe)),
  }));
  const slots = labelSlots(
    traces.map((trace) => ({ key: trace.slug, y: trace.end.y })),
    box,
  );
  const labelX = plotR + LABEL_OFFSET;

  function onPointer(event: React.PointerEvent<SVGSVGElement>) {
    const svg = svgRef.current;
    if (!svg || stillDrawing(svg) || race.active() || !replay.finished) return;
    const rect = svg.getBoundingClientRect();
    if (rect.width === 0) return;
    const vx = ((event.clientX - rect.left) / rect.width) * width;
    setProbe(clamp01((vx - plotL) / plotW));
  }

  const probeX = probe === null ? null : plotL + probe * plotW;
  const stationText = probe === null ? null : station(probe);

  const drawStyle = (trace: Trace) =>
    cssVars({
      "--draw-delay": `${trace.begins}ms`,
      "--duration-draw": `${trace.lasts}ms`,
      "--ease-draw": trace.easing,
    });

  return (
    <div ref={rootRef} data-draw>
      <svg
        ref={svgRef}
        viewBox={`0 0 ${width} ${height}`}
        width="100%"
        height={height}
        preserveAspectRatio="none"
        role="img"
        aria-label={`Star history compared across ${traces.map((trace) => trace.slug).join(", ")}`}
        className="block touch-pan-y select-none"
        onPointerMove={onPointer}
        onPointerDown={onPointer}
        onPointerLeave={() => setProbe(null)}
      >
        {/* ── The frame of the measurement: one baseline carrying the shared
            time span, one vertical extension carrying the value range, and
            the extension lines the span is dimensioned between. No
            gridlines: a gridline measures nothing. ──────────────────────── */}
        <g stroke="var(--rule-strong)" strokeWidth="1" strokeLinecap="round">
          <line x1={plotL} y1={baselineY} x2={plotR} y2={baselineY} />
          <line x1={plotL} y1={baselineY - 4} x2={plotL} y2={baselineY + 34} />
          <line x1={plotR} y1={baselineY - 4} x2={plotR} y2={baselineY + 34} />
          <line x1={plotL} y1={plotT} x2={plotL} y2={baselineY} />
          <line x1={plotL - 4} y1={plotT} x2={plotL + 6} y2={plotT} />
        </g>

        {/* The span is measured as the race finishes, not before it. */}
        <g className="extends" style={cssVars({ "--draw-delay": `${RACE_MS - 280}ms` })}>
          <line
            x1={plotL}
            y1={baselineY + 30}
            x2={plotR}
            y2={baselineY + 30}
            stroke="var(--rule-strong)"
            strokeWidth="1"
            strokeLinecap="round"
          />
        </g>

        <g data-layer="scale">
          <ScaleLabel scale={notation.scale} box={box} counting />
        </g>
        {fromLayers?.scale && (
          <g data-layer-from="scale" aria-hidden="true">
            <ScaleLabel scale={fromLayers.scale} box={box} />
          </g>
        )}

        <g data-layer="axis">
          <AxisMarks notation={axisNotes} box={box} station={stationText} />
        </g>
        {fromLayers?.axis && (
          <g data-layer-from="axis" aria-hidden="true">
            <AxisMarks notation={fromLayers.axis} box={box} station={null} />
          </g>
        )}

        {/* ── The objects. Pen colour and dash pattern both, so no reading
            depends on telling two hues apart. A dashed trace cannot ink in by
            its own dash offset, because its dash IS its identity, so on the
            first draw each is revealed through a mask whose solid twin inks
            in along the same path. The mask is complete in the markup; if it
            never animates, the trace is simply drawn. Once the reader drives
            the sheet, the masks are gone and each path is drawn to the
            playhead directly. ─────────────────────────────────────────── */}
        {!engaged && (
          <defs>
            {traces.map((trace, index) => (
              <mask
                key={`${drawing}:${trace.slug}`}
                id={`${uid}-ink-${index}`}
                maskUnits="userSpaceOnUse"
                x="0"
                y="0"
                width={width}
                height={height}
              >
                <path
                  d={trace.path.d}
                  fill="none"
                  stroke="white"
                  strokeWidth="7"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  className="inks-in"
                  style={{
                    ...drawStyle(trace),
                    ...cssVars({ "--draw-length": String(trace.length) }),
                  }}
                />
              </mask>
            ))}
          </defs>
        )}

        {traces.map((trace, index) => (
          <path
            key={trace.slug}
            data-trace={trace.slug}
            d={trace.path.d}
            fill="none"
            stroke={trace.pen.stroke}
            strokeWidth="1.5"
            strokeDasharray={trace.pen.dash}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
            mask={engaged ? undefined : `url(#${uid}-ink-${index})`}
          />
        ))}

        <g data-layer="marks">
          <RaceMarks
            drawing={drawing}
            crossings={crossings}
            milestones={milestones}
            traces={traces}
            animated={!engaged}
          />
        </g>
        {fromLayers?.marks && (
          <g data-layer-from="marks" aria-hidden="true">
            <RaceMarks
              drawing={`${drawing}:from`}
              crossings={fromLayers.marks.crossings}
              milestones={fromLayers.marks.milestones}
              traces={traces}
              animated={false}
              keyed={false}
            />
          </g>
        )}

        {/* ── The pens. On the first draw each rides its trace's own path;
            in a replay each is carried to its line's head every frame. A pen
            exists only while it moves. ─────────────────────────────────── */}
        {traces.map((trace) =>
          engaged ? (
            <g key={trace.slug} data-pen={trace.slug} opacity="0" aria-hidden="true">
              <PenMark stroke={trace.pen.stroke} />
            </g>
          ) : (
            <g
              key={`${drawing}:${trace.slug}`}
              className="pen"
              style={{ offsetPath: `path("${trace.path.d}")`, ...drawStyle(trace) }}
              aria-hidden="true"
            >
              <PenMark stroke={trace.pen.stroke} />
            </g>
          ),
        )}

        {/* ── The section line: where the sheet is being read. It terminates
            on the baseline, and the value it measures is lettered on the
            dimension below. ────────────────────────────────────────────── */}
        {probeX !== null && <SectionLine x={probeX} box={box} />}

        {/* ── The playhead: the section line the replay moves. Its date is
            lettered beside the scrubber. ──────────────────────────────── */}
        {engaged && (
          <g data-playhead="" opacity="0" aria-hidden="true">
            <SectionLine x={plotL} box={box} />
          </g>
        )}

        {/* ── Every series labelled at its own line end, on a leader. ───── */}
        {readings.map(({ trace, reading }) => {
          const y = slots.get(trace.slug) ?? trace.end.y;
          // With no reading the pointer is left of where this series begins,
          // so the leader lands on its first plotted point: the nearest thing
          // it actually has. A leader never points at nothing.
          const mark =
            reading === null
              ? trace.start
              : {
                  x: probeX === null ? trace.end.x : Math.min(probeX, trace.end.x),
                  y: yOf(reading.value),
                };
          return (
            <g key={trace.slug}>
              {/* The leader is notation: it is drawn when this series' pen
                  lands. The name and the value are content and are lettered
                  at first paint. */}
              <g
                key={drawing}
                data-leader={trace.slug}
                className={engaged ? undefined : "measures"}
                style={
                  engaged
                    ? undefined
                    : cssVars({ "--draw-delay": `${trace.begins + trace.lasts}ms` })
                }
              >
                <path
                  data-leader-path={trace.slug}
                  d={leaderPath(mark, labelX, y)}
                  fill="none"
                  stroke={trace.pen.stroke}
                  strokeWidth="1"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  opacity="0.75"
                />
                <circle
                  data-dot={trace.slug}
                  r="2.5"
                  transform={translate(mark.x, mark.y)}
                  fill={trace.pen.stroke}
                />
              </g>
              <g data-label={trace.slug} transform={translate(labelX, y)}>
                <text
                  dy="-0.1em"
                  className="font-draft tnum"
                  fontSize="11"
                  letterSpacing="0.06em"
                  fill={trace.pen.stroke}
                >
                  {fitLabel(trace.slug, box.charBudget)}
                </text>
                <text
                  data-value={trace.slug}
                  y="13"
                  className="font-draft tnum"
                  fontSize="13"
                  fill="var(--ink)"
                >
                  {reading === null
                    ? "—"
                    : `${reading.approximate ? "≈" : ""}${formatCompact(reading.value)}`}
                </text>
              </g>
            </g>
          );
        })}
      </svg>

      <ReplayControls
        replay={replay}
        spanMs={axisSpan(domain, axis).span}
        station={station}
        scrubLabel={axis === "date" ? "Replay to date" : "Replay to time since first star"}
      />

      <p className="sr-only" aria-live="polite">
        {readings
          .map(
            ({ trace, reading }) =>
              `${trace.slug}: ${
                reading === null
                  ? "no reading yet"
                  : `${Math.round(reading.value).toLocaleString("en-US")} stars on ${fullDate(reading.at)}`
              }.`,
          )
          .join(" ")}
      </p>

      {/* `sr-only` sits on a wrapper, not on each table: Firefox clips a
          table's inner box but paints its caption, so the captions showed. */}
      <div className="sr-only">
        {traces.map((trace) => (
          <table key={trace.slug}>
            <caption>{`Star history for ${trace.slug}`}</caption>
            <thead>
              <tr>
                <th scope="col">Date</th>
                <th scope="col">Stars</th>
              </tr>
            </thead>
            <tbody>
              {stride(trace.series.readings, MAX_ROWS).map((point) => (
                <tr key={point.at}>
                  <td>{fullDate(point.at)}</td>
                  <td>{point.value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}
      </div>
    </div>
  );
}

/** Cap the readable table per series. Every row is still a real reading. */
const MAX_ROWS = 80;

function PenMark({ stroke }: { stroke: string }) {
  return (
    <>
      <circle r="5" fill="var(--paper)" stroke={stroke} strokeWidth="1" />
      <circle r="1.75" fill={stroke} />
    </>
  );
}

function SectionLine({ x, box }: { x: number; box: SheetBox }) {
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

function ScaleLabel({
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
function AxisMarks({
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
function RaceMarks({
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
