import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
} from "react";

import {
  MAX_DRAWN_VERTICES,
  clamp01,
  fullDate,
  pathData,
  polylineLength,
  sampleAt,
  shortDate,
  spanLabel,
  setTextNode,
  stillDrawing,
  stride,
  useLeaderFollow,
  usePlotWidth,
  valueFraction,
  type ChartAxis,
} from "@/components/ChartFrame";
import { LabelCut, cutBy } from "@/components/LabelCut";
import { letteringBox, splitAround, stampDrop } from "@/lib/label-cut";
import { formatCompact } from "@/lib/star-insights";
import {
  calendarEasing,
  segmentAtX,
  traceMilestones,
} from "@/lib/trace-marks";

/**
 * One measured series, drawn as a dimensioned trace.
 *
 * This replaces a canvas: a low-resolution pixel buffer painted on a seeded
 * wave set and upscaled without smoothing. It looked like a texture and it had
 * one fatal property — with no JavaScript there was NOTHING on the page. No
 * line, no axis, no number, not even alt text. A chart that exists only once a
 * script has run is not a chart.
 *
 * So it is an SVG now, and three rules govern it.
 *
 * 1. EVERY LINE TERMINATES ON SOMETHING REAL. The baseline spans the plot and
 *    carries the time span. The vertical extension spans the value range and
 *    carries the maximum. The leader points at the reading under the pointer.
 *    There is no gridline, because a gridline measures nothing: it is graph
 *    paper drawn behind a drawing.
 *
 * 2. THE DRAWING IS COMPLETE BEFORE IT MOVES. The path is emitted with its
 *    final geometry and full opacity; the animation only slides a dash offset
 *    along a length summed here from the points themselves. If the animation
 *    never runs, the finished drawing is what renders.
 *
 * 3. A LINE IS A LINE. There is no shaded region under the curve. A drawing
 *    plots a value, it does not flood the area beneath it — the fill was never
 *    data, only ink spent on the space below the data.
 */

export type TracePoint = { date: string; value: number };

type Props = {
  points: TracePoint[];
  axis?: ChartAxis;
  logScale?: boolean;
  height?: number;
  valueLabel?: string;
  valueFormatter?: (value: number) => string;
  /** False draws the sheet at its latest reading and ignores the pointer. */
  interactive?: boolean;
  /** Mark round-number crossings. Only a cumulative series has them. */
  milestones?: boolean;
  /**
   * Read recorded points only: the leader stands on a real reading, never
   * between two, and the arrow keys step through the readings one by one.
   */
  snap?: boolean;
  /**
   * The reading the sheet states: the one under the leader, or the latest
   * when nothing is probing. When given, the caller letters and announces it,
   * so this component does not keep a live region of its own.
   */
  onReading?: (reading: TraceReading) => void;
  /** Dragging across the plot with a mouse or pen selects this time window. */
  onSelectRange?: (from: number, to: number) => void;
  /** The accessible name of the plot when it takes keyboard focus. */
  label?: string;
  /**
   * Dated notes on the trace, such as a story that sent stars: a short leader
   * drops onto the reading that day and the note is lettered above it. The
   * caller states the same facts as text; these marks are only the picture.
   */
  notes?: { date: string; label: string }[];
  className?: string;
};

/** Notes closer together than this share one place, so the later is dropped. */
const NOTE_CLEARANCE = 28;
/** From a reading up to the foot of its note. */
const NOTE_RISE = 18;

export type TraceReading = {
  point: TracePoint;
  /** How the reading was reached: the keyboard's are announced. */
  via: "pointer" | "key";
};

/** The shortest drag that is a selection rather than a click, in px. */
const MIN_DRAG = 8;

const PAD_L = 14;
const PAD_T = 30;
/** Clears the baseline, its extension ticks, and the span dimension below. */
const PAD_B = 46;

/** Lettering of a stamp, a milestone and a note. */
const MARK_SIZE = 10.5;
const VALUE_SIZE = 19;
const STAMP_DROP = stampDrop(VALUE_SIZE, MARK_SIZE);

/** Cap the readable table. Every reading is still a real one. */
const MAX_ROWS = 240;

/** A star history draws over longer than a small series: in calendar time
 *  (`calendarEasing`) its pen climb is the star rate, and a launch or a viral
 *  week needs the time to read as the leap it was. */
const STAR_DRAW_MS = 1400;
const DRAW_MS = 900;

type Parsed = { at: number; value: number; date: string };
type Vertex = { x: number; y: number; at: number; value: number };

export function TraceChart({
  points,
  axis = "date",
  logScale = false,
  height = 360,
  valueLabel = "stars",
  valueFormatter = (value) => Math.round(value).toLocaleString(),
  interactive = true,
  milestones = false,
  snap = false,
  onReading,
  onSelectRange,
  label,
  notes,
  className,
}: Props) {
  const uid = useId();
  const rootRef = useRef<HTMLDivElement>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const dropRef = useRef<SVGLineElement>(null);
  const leaderRef = useRef<SVGLineElement>(null);
  const headRef = useRef<SVGGElement>(null);
  const valueRef = useRef<SVGTextElement>(null);
  const stampRef = useRef<SVGTextElement>(null);
  const width = usePlotWidth(rootRef);
  /** Fraction of the plot the pointer is measuring. `null` means the drawing
   *  states its own latest reading, which is what it must say untouched. */
  const [probe, setProbe] = useState<number | null>(null);
  /** A window being dragged out, as two stations in sheet units. */
  const [drag, setDrag] = useState<{ x0: number; x1: number } | null>(null);
  const via = useRef<"pointer" | "key">("pointer");
  const onReadingRef = useRef(onReading);
  onReadingRef.current = onReading;

  const parsed = useMemo<Parsed[]>(
    () =>
      points
        .map((point) => ({
          at: Date.parse(point.date),
          value: point.value,
          date: point.date,
        }))
        .filter(
          (point) => Number.isFinite(point.at) && Number.isFinite(point.value),
        )
        .sort((a, b) => a.at - b.at),
    [points],
  );

  const rightGutter = Math.round(Math.min(140, Math.max(84, width * 0.15)));
  const plotW = Math.max(40, width - PAD_L - rightGutter);
  const plotH = Math.max(40, height - PAD_T - PAD_B);
  const baselineY = PAD_T + plotH;
  const plotR = PAD_L + plotW;

  const geometry = useMemo(() => {
    if (parsed.length < 2) return null;
    const max = Math.max(1, ...parsed.map((point) => point.value));
    const t0 = parsed[0].at;
    const t1 = parsed[parsed.length - 1].at;
    const spanT = Math.max(1, t1 - t0);
    const drawn = stride(parsed, MAX_DRAWN_VERTICES);

    const vertices: Vertex[] = drawn.map((point, index) => ({
      x:
        PAD_L +
        (axis === "timeline"
          ? index / Math.max(1, drawn.length - 1)
          : (point.at - t0) / spanT) *
          plotW,
      y: PAD_T + plotH - valueFraction(point.value, max, logScale) * plotH,
      at: point.at,
      value: point.value,
    }));

    return {
      max,
      vertices,
      d: pathData(vertices),
      length: polylineLength(vertices),
      easing: calendarEasing(vertices),
      first: vertices[0],
      last: vertices[vertices.length - 1],
      span: spanLabel(t0, t1),
    };
  }, [axis, logScale, parsed, plotH, plotW]);

  /** Where a recorded reading stands across the plot, as a fraction. */
  const fractionOf = useCallback(
    (index: number) => {
      if (parsed.length < 2) return 1;
      if (axis === "timeline") return index / (parsed.length - 1);
      const t0 = parsed[0].at;
      return (parsed[index].at - t0) / Math.max(1, parsed[parsed.length - 1].at - t0);
    },
    [axis, parsed],
  );

  /** The recorded reading nearest a fraction of the plot. */
  const nearestIndex = useCallback(
    (fraction: number) => {
      const last = parsed.length - 1;
      if (axis === "timeline") return Math.round(clamp01(fraction) * last);
      const target = parsed[0].at + clamp01(fraction) * (parsed[last].at - parsed[0].at);
      let lo = 0;
      let hi = last;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (parsed[mid].at < target) lo = mid + 1;
        else hi = mid;
      }
      return lo > 0 && target - parsed[lo - 1].at < parsed[lo].at - target ? lo - 1 : lo;
    },
    [axis, parsed],
  );

  /** The time at a station across the plot. */
  const timeAt = useCallback(
    (x: number) => {
      const fraction = clamp01((x - PAD_L) / plotW);
      if (axis === "timeline") return parsed[nearestIndex(fraction)].at;
      return parsed[0].at + fraction * (parsed[parsed.length - 1].at - parsed[0].at);
    },
    [axis, nearestIndex, parsed, plotW],
  );

  /** The pointer's station in sheet units, or null while the pen still draws. */
  const stationOf = useCallback(
    (event: PointerEvent<SVGSVGElement>) => {
      const svg = svgRef.current;
      if (!svg || stillDrawing(svg)) return null;
      const box = svg.getBoundingClientRect();
      if (box.width === 0) return null;
      const vx = ((event.clientX - box.left) / box.width) * width;
      return Math.min(PAD_L + plotW, Math.max(PAD_L, vx));
    },
    [plotW, width],
  );

  const onPointer = useCallback(
    (event: PointerEvent<SVGSVGElement>) => {
      const x = stationOf(event);
      if (x === null) return;
      via.current = "pointer";
      setProbe((x - PAD_L) / plotW);
      setDrag((current) => (current ? { ...current, x1: x } : current));
    },
    [plotW, stationOf],
  );

  const onPointerDown = useCallback(
    (event: PointerEvent<SVGSVGElement>) => {
      onPointer(event);
      if (!onSelectRange || event.pointerType === "touch" || event.button !== 0) return;
      const x = stationOf(event);
      if (x === null) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      setDrag({ x0: x, x1: x });
    },
    [onPointer, onSelectRange, stationOf],
  );

  const onPointerUp = useCallback(() => {
    if (!drag) return;
    setDrag(null);
    const a = Math.min(drag.x0, drag.x1);
    const b = Math.max(drag.x0, drag.x1);
    if (b - a >= MIN_DRAG && parsed.length >= 2) onSelectRange?.(timeAt(a), timeAt(b));
  }, [drag, onSelectRange, parsed.length, timeAt]);

  /** The arrow keys step through the readings; Escape returns to the latest. */
  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      if (parsed.length < 2) return;
      const last = parsed.length - 1;
      const current = probe === null ? last : nearestIndex(probe);
      const steps: Record<string, number> = {
        ArrowLeft: event.shiftKey ? -7 : -1,
        ArrowRight: event.shiftKey ? 7 : 1,
        PageUp: -30,
        PageDown: 30,
        Home: -last,
        End: last,
      };
      if (event.key === "Escape") {
        if (drag) setDrag(null);
        via.current = "key";
        setProbe(null);
        return;
      }
      const step = steps[event.key];
      if (step === undefined) return;
      event.preventDefault();
      via.current = "key";
      setProbe(fractionOf(Math.min(last, Math.max(0, current + step))));
    },
    [drag, fractionOf, nearestIndex, parsed.length, probe],
  );

  /** The date at the origin, offset clear of the value extension it sits on.
   *  A cumulative trace only climbs, so the sheet under its start is free.
   *  Above the start, a flat trace runs through the date. */
  const origin = useMemo(() => {
    if (!geometry) return null;
    const { first } = geometry;
    const under = first.y + 16;
    return {
      text: shortDate(first.at).toUpperCase(),
      x: first.x + 6,
      y: under <= baselineY - 6 ? under : Math.max(PAD_T + 12, first.y - 11),
      size: MARK_SIZE,
    };
  }, [geometry, baselineY]);

  const scaleLabel = geometry
    ? `${formatCompact(geometry.max)} ${valueLabel.toUpperCase()}${logScale ? " · LOG" : ""}`
    : "";

  const marks = useMemo(() => {
    if (!geometry || !origin || !milestones) return [];
    return traceMilestones(geometry.vertices, {
      baselineY,
      fontSize: MARK_SIZE,
      avoid: [
        letteringBox(origin),
        // The scale label over the value extension.
        { x0: 0, y0: 0, x1: PAD_L + 140, y1: PAD_T },
        // The value column at the right margin.
        { x0: plotR - 4, y0: 0, x1: width, y1: height },
      ],
      duration: STAR_DRAW_MS,
      calendar: true,
    });
  }, [geometry, origin, milestones, baselineY, plotR, width, height]);

  // Notes are placed on the reading of their day and arrive as the pen does:
  // the trace draws in calendar time, so that is its share of the sheet's x.
  const placedNotes = useMemo(() => {
    if (!geometry || !notes?.length) return [];
    const { vertices, first, last } = geometry;
    const placed: { x: number; y: number; label: string; delay: number; key: string }[] = [];
    const scale = letteringBox({ text: scaleLabel, x: PAD_L + 10, y: PAD_T - 9, size: 12 });
    for (const note of notes) {
      const at = Date.parse(note.date.length === 10 ? `${note.date}T00:00:00Z` : note.date);
      if (!Number.isFinite(at) || at < first.at || at > last.at) continue;
      const fraction =
        axis === "timeline"
          ? fractionOf(nearestIndex((at - first.at) / Math.max(1, last.at - first.at)))
          : (at - first.at) / Math.max(1, last.at - first.at);
      const x = PAD_L + fraction * plotW;
      if (placed.some((other) => Math.abs(other.x - x) < NOTE_CLEARANCE)) continue;
      const { index, fraction: along } = segmentAtX(vertices, x);
      const a = vertices[index];
      const b = vertices[Math.min(vertices.length - 1, index + 1)];
      const y = a.y + (b.y - a.y) * along;
      // No room under the scale label: the caller's text still has the note.
      if (x < scale.x1 + NOTE_CLEARANCE / 2 && y - NOTE_RISE < PAD_T + MARK_SIZE) continue;
      placed.push({
        x,
        y,
        label: note.label,
        delay: Math.round(((x - first.x) / Math.max(1, last.x - first.x)) * STAR_DRAW_MS),
        key: `${note.date}:${note.label}`,
      });
    }
    return placed;
  }, [axis, fractionOf, geometry, nearestIndex, notes, plotW, scaleLabel]);

  /** Every label that stands where a line can run. The lines are cut there. */
  const cuts = useMemo(
    () =>
      origin
        ? [
            origin,
            ...marks.map((mark) => ({
              text: mark.label,
              x: mark.labelX,
              y: mark.labelY,
              size: MARK_SIZE,
              anchor: "end" as const,
            })),
            ...placedNotes.map((note) => ({
              text: note.label,
              x: note.x,
              y: Math.max(PAD_T, note.y - NOTE_RISE) - 4,
              size: MARK_SIZE,
              anchor: "middle" as const,
            })),
          ].map(letteringBox)
        : [],
    [origin, marks, placedNotes],
  );

  // The reading the sheet is currently stating. Untouched, it states its own
  // latest value; under the pointer it states the reading there, and says so
  // with "≈" when that reading falls between two recorded ones. A snapped
  // sheet only ever stands on a recorded reading.
  const probing = geometry !== null && probe !== null && interactive;
  const snapped = probing && snap ? nearestIndex(probe) : null;
  const reading = !geometry
    ? null
    : !probing
      ? { at: geometry.last.at, value: geometry.last.value, approximate: false }
      : snapped !== null
        ? { at: parsed[snapped].at, value: parsed[snapped].value, approximate: false }
        : sampleAt(parsed, probe, axis);
  const activeX = !geometry
    ? 0
    : !probing
      ? geometry.last.x
      : PAD_L + (snapped !== null ? fractionOf(snapped) : probe) * plotW;

  // The caller hears every change of reading, and how it was reached.
  const readingIndex = !probing ? null : (snapped ?? nearestIndex(probe));
  useEffect(() => {
    if (parsed.length < 2) return;
    const point = parsed[readingIndex ?? parsed.length - 1];
    onReadingRef.current?.({
      point: { date: point.date, value: point.value },
      via: via.current,
    });
  }, [parsed, readingIndex]);
  const activeY =
    !geometry || !reading
      ? 0
      : PAD_T +
        plotH -
        valueFraction(reading.value, geometry.max, logScale) * plotH;

  useLeaderFollow(
    activeX,
    (x, settled) => {
      if (!geometry || !reading) return;
      // Settled, the leader states the reading React rendered. In transit it
      // states the trace where it actually stands, so the terminator stays on
      // the line and the value always matches its own height.
      let y = activeY;
      let value = `${reading.approximate ? "≈" : ""}${formatCompact(reading.value)}`;
      let stamp = shortDate(reading.at).toUpperCase();
      if (!settled) {
        const { vertices } = geometry;
        const { index, fraction } = segmentAtX(vertices, x);
        const a = vertices[index];
        const b = vertices[Math.min(vertices.length - 1, index + 1)];
        y = a.y + (b.y - a.y) * fraction;
        value = `≈${formatCompact(a.value + (b.value - a.value) * fraction)}`;
        stamp = shortDate(a.at + (b.at - a.at) * fraction).toUpperCase();
      }
      dropRef.current?.setAttribute("x1", String(x));
      dropRef.current?.setAttribute("x2", String(x));
      dropRef.current?.setAttribute("y1", String(y));
      leaderRef.current?.setAttribute("x1", String(x));
      leaderRef.current?.setAttribute("y1", String(y));
      leaderRef.current?.setAttribute("y2", String(y));
      headRef.current?.setAttribute("transform", `translate(${x} ${y})`);
      valueRef.current?.setAttribute("y", String(y));
      stampRef.current?.setAttribute("y", String(Math.min(height - 8, y + STAMP_DROP)));
      setTextNode(valueRef.current, value);
      setTextNode(stampRef.current, stamp);
    },
    `${width}:${height}:${axis}:${logScale}:${geometry?.first.at}:${geometry?.last.at}`,
  );

  // The wrapper is rendered either way, so the width measurement is attached
  // before the series has any readings and is already correct on the render
  // where the first two arrive.
  if (!geometry || !reading || !origin) {
    return (
      <div ref={rootRef} className={className}>
        <p className="py-6 text-[0.8125rem] text-ink-3">
          Not enough readings to draw this series.
        </p>
      </div>
    );
  }

  const { max, d, length, easing, first, last, span } = geometry;
  const isProbing = probing;
  const selection = (() => {
    if (!drag || Math.abs(drag.x1 - drag.x0) < 1) return null;
    const a = Math.min(drag.x0, drag.x1);
    const b = Math.max(drag.x0, drag.x1);
    const label = spanLabel(timeAt(a), timeAt(b));
    // Half the lettered width plus a clearance, never wider than the span.
    const half = Math.min((b - a) / 2, (label.length * 12 * 0.62) / 2 + 6);
    const mid = (a + b) / 2;
    return { a, b, label, gapA: mid - half, gapB: mid + half };
  })();
  const keyboard = interactive && snap;
  /** A new scale, axis or range is a new drawing, so the pen draws it. */
  const drawing = `${axis}:${logScale}:${first.at}:${last.at}`;

  const rows = stride(parsed, MAX_ROWS);
  const cut = `${uid}-cut`;
  const spanLetters = { text: span, x: (PAD_L + plotR) / 2, y: baselineY + 22, size: 13 };

  return (
    <div
      ref={rootRef}
      className={className}
      style={{
        ["--duration-draw" as string]: `${milestones ? STAR_DRAW_MS : DRAW_MS}ms`,
      }}
      data-draw
      // The plot reads by keyboard: it takes focus, the arrow keys step
      // through the readings, and the caller announces each one.
      {...(keyboard
        ? {
            tabIndex: 0,
            role: "group",
            "aria-label": `${label ?? valueLabel}. Arrow keys read each recorded day; Home and End jump to the first and the latest.`,
            onKeyDown,
            onBlur: () => setProbe(null),
          }
        : {})}
    >
      <svg
        ref={svgRef}
        viewBox={`0 0 ${width} ${height}`}
        width="100%"
        height={height}
        preserveAspectRatio="none"
        role="img"
        aria-labelledby={`${uid}-title`}
        className={`block touch-pan-y select-none ${onSelectRange ? "cursor-crosshair" : ""}`}
        onPointerMove={interactive ? onPointer : undefined}
        onPointerDown={interactive ? onPointerDown : undefined}
        onPointerUp={interactive ? onPointerUp : undefined}
        onPointerCancel={interactive ? () => setDrag(null) : undefined}
        onPointerLeave={
          interactive
            ? () => {
                if (!drag) setProbe(null);
              }
            : undefined
        }
      >
        <title id={`${uid}-title`}>
          {`${valueLabel} from ${fullDate(first.at)} to ${fullDate(last.at)}, peaking at ${valueFormatter(max)}.`}
        </title>

        <LabelCut id={cut} width={width} height={height} boxes={cuts} />

        {/* ── The baseline. It encloses the plot and carries the time span, so
            it measures the drawing's whole x extent. ─────────────────────── */}
        <g stroke="var(--rule-strong)" strokeWidth="1" strokeLinecap="round">
          <line x1={PAD_L} y1={baselineY} x2={plotR} y2={baselineY} />
          {/* Extension lines: the two ticks a dimension springs from. */}
          <line x1={PAD_L} y1={baselineY - 4} x2={PAD_L} y2={baselineY + 9} />
          <line x1={plotR} y1={baselineY - 4} x2={plotR} y2={baselineY + 9} />
          {/* The value extension: it spans the plot's y range, from the
              baseline to the level of the largest reading. */}
          <line x1={PAD_L} y1={PAD_T} x2={PAD_L} y2={baselineY} />
          <line x1={PAD_L - 4} y1={PAD_T} x2={PAD_L + 6} y2={PAD_T} />
        </g>

        <text
          x={PAD_L + 10}
          y={PAD_T - 9}
          className="font-draft tnum"
          fontSize="12"
          letterSpacing="0.09em"
          fill="var(--ink-3)"
        >
          {scaleLabel}
        </text>

        {/* The span dimension, drawn below the baseline between the two
            extension ticks, and cut where its value is lettered. */}
        {span && (
          <>
            <g
              className="extends"
              // Measured as the trace finishes, whatever its draw length.
              style={{ ["--draw-delay" as string]: "calc(var(--duration-draw) - 280ms)" }}
            >
              {splitAround(PAD_L, plotR, spanLetters).map(([x1, x2]) => (
                <line
                  key={x1}
                  x1={x1}
                  y1={spanLetters.y}
                  x2={x2}
                  y2={spanLetters.y}
                  stroke="var(--rule-strong)"
                  strokeWidth="1"
                />
              ))}
            </g>
            <text
              x={spanLetters.x}
              y={spanLetters.y}
              dy="0.34em"
              textAnchor="middle"
              className="font-draft tnum"
              fontSize={spanLetters.size}
              letterSpacing="0.1em"
              fill="var(--ink-3)"
            >
              {span}
            </text>
          </>
        )}

        {/* ── The object: the trace. Emitted complete; the dash offset is the
            only thing that moves. ───────────────────────────────────────── */}
        <g key={drawing}>
          <g clipPath={cutBy(cut)}>
            <path
              d={d}
              fill="none"
              stroke="var(--ink)"
              strokeWidth="1.75"
              strokeLinejoin="round"
              strokeLinecap="round"
              className="inks-in"
              style={{
                ["--draw-length" as string]: String(length),
                ["--ease-draw" as string]: easing,
              }}
              vectorEffect="non-scaling-stroke"
            />
          </g>

          {/* Round-number crossings, projected onto the baseline as the pen
              reaches each one. The figure is lettered at first paint. */}
          {marks.map((mark) => (
            <g
              key={mark.threshold}
              style={{ ["--draw-delay" as string]: `${mark.delay}ms` }}
            >
              <line
                x1={mark.x}
                y1={mark.y}
                x2={mark.x}
                y2={baselineY}
                stroke="var(--ink-2)"
                strokeWidth="1"
                strokeDasharray="3 3"
                className="drops"
              />
              <circle
                cx={mark.x}
                cy={mark.y}
                r="3.25"
                fill="var(--paper)"
                stroke="var(--ink)"
                strokeWidth="1.5"
                className="settles"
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

          {/* Dated notes: a leader dropping onto the day's reading, lettered
              above. The lettering is there at first paint; the leader falls
              as the pen reaches the day. */}
          {placedNotes.map((note) => (
            <g
              key={note.key}
              aria-hidden="true"
              style={{ ["--draw-delay" as string]: `${note.delay}ms` }}
            >
              <line
                x1={note.x}
                y1={Math.max(PAD_T, note.y - NOTE_RISE)}
                x2={note.x}
                y2={note.y - 4}
                stroke="var(--ink-2)"
                strokeWidth="1"
                className="drops"
              />
              <text
                x={note.x}
                y={Math.max(PAD_T, note.y - NOTE_RISE) - 4}
                textAnchor="middle"
                className="font-draft tnum"
                fontSize={MARK_SIZE}
                letterSpacing="0.08em"
                fill="var(--ink-2)"
              >
                {note.label}
              </text>
            </g>
          ))}

          {/* The pen rides the leading edge of the ink and lifts at the end. */}
          <g
            className="pen"
            style={{
              offsetPath: `path("${d}")`,
              ["--ease-draw" as string]: easing,
            }}
            aria-hidden="true"
          >
            <circle r="6" fill="var(--paper)" stroke="var(--ink)" strokeWidth="1" />
            <circle r="2" fill="var(--signal)" />
          </g>
        </g>

        {/* ── A window being drawn out. Two extension lines rise from the
            baseline at its ends and a dimension line between them carries
            its span, the notation a drawing uses for any measured length. */}
        {selection && (
          <g aria-hidden="true" pointerEvents="none" stroke="var(--ink-2)" strokeWidth="1">
            <line x1={selection.a} y1={PAD_T} x2={selection.a} y2={baselineY} />
            <line x1={selection.b} y1={PAD_T} x2={selection.b} y2={baselineY} />
            {/* The dimension line is cut where its value is lettered. */}
            <line x1={selection.a} y1={PAD_T + 12} x2={selection.gapA} y2={PAD_T + 12} />
            <line x1={selection.gapB} y1={PAD_T + 12} x2={selection.b} y2={PAD_T + 12} />
            <path
              d={`M${selection.a} ${PAD_T + 12} l5 -3.2 l0 6.4 z`}
              fill="var(--ink-2)"
              stroke="none"
            />
            <path
              d={`M${selection.b} ${PAD_T + 12} l-5 -3.2 l0 6.4 z`}
              fill="var(--ink-2)"
              stroke="none"
            />
            <text
              x={(selection.a + selection.b) / 2}
              y={PAD_T + 12}
              dy="0.34em"
              textAnchor="middle"
              className="font-draft tnum"
              fontSize="12"
              letterSpacing="0.08em"
              fill="var(--ink-2)"
              stroke="none"
            >
              {selection.label}
            </text>
          </g>
        )}

        {/* ── The measured value. A leader drops from the datum to the
            baseline and a second runs out to the value at the right margin.
            Both terminate on real points. ───────────────────────────────── */}
        <g>
          {/* The notation waits for the trace: until the pen reaches the
              latest reading there is nothing there to measure. Keyed to the
              drawing, so a redrawn trace is measured again when it lands. */}
          <g
            key={drawing}
            className="measures"
            clipPath={cutBy(cut)}
            style={{ ["--draw-delay" as string]: "var(--duration-draw)" }}
          >
            <line
              ref={dropRef}
              x1={activeX}
              y1={activeY}
              x2={activeX}
              y2={baselineY}
              stroke="var(--signal)"
              strokeWidth="1"
              strokeDasharray="3 3"
              strokeLinecap="round"
              opacity={isProbing ? 1 : 0.55}
            />
            <line
              ref={leaderRef}
              x1={activeX}
              y1={activeY}
              x2={plotR + 8}
              y2={activeY}
              stroke="var(--signal)"
              strokeWidth="1"
              strokeLinecap="round"
              opacity={isProbing ? 1 : 0.55}
            />
            {/* The terminator: a filled arrowhead landing on the datum. */}
            <g ref={headRef} transform={`translate(${activeX} ${activeY})`}>
              <path d="M0 0 l-5 -3.2 l0 6.4 z" fill="var(--signal)" />
              <circle r="2.5" fill="var(--signal)" />
            </g>
          </g>

          <text
            ref={valueRef}
            x={plotR + 12}
            y={activeY}
            dy="0.32em"
            className="font-draft tnum"
            fontSize={VALUE_SIZE}
            fill="var(--signal)"
          >
            {`${reading.approximate ? "≈" : ""}${formatCompact(reading.value)}`}
          </text>
          <text
            ref={stampRef}
            x={plotR + 12}
            y={Math.min(height - 8, activeY + STAMP_DROP)}
            className="font-draft tnum"
            fontSize={MARK_SIZE}
            letterSpacing="0.08em"
            fill="var(--ink-3)"
          >
            {shortDate(reading.at).toUpperCase()}
          </text>
        </g>

        {/* The origin datum. The drawing states where the object begins. */}
        <g>
          <circle cx={first.x} cy={first.y} r="2" fill="var(--ink-3)" />
          <text
            x={origin.x}
            y={origin.y}
            className="font-draft tnum"
            fontSize={MARK_SIZE}
            letterSpacing="0.08em"
            fill="var(--ink-3)"
          >
            {origin.text}
          </text>
        </g>
      </svg>

      {/* The reading, announced. The visible statement of it is lettered into
          the drawing above, which a screen reader cannot follow inside an
          image; this says the same words. A caller that letters the reading
          itself announces it too. */}
      {!onReading && (
        <p className="sr-only" aria-live="polite">
          {`${reading.approximate ? "About " : ""}${valueFormatter(reading.value)} ${valueLabel} on ${fullDate(reading.at)}.`}
        </p>
      )}

      {/* The reading behind the drawing. A chart that only exists as a picture
          is unreadable to a screen reader and to an agent; the numbers are on
          the page either way, with or without a script. */}
      {/* `sr-only` sits on a wrapper, not on the table: Firefox clips a table's
          inner box but paints its caption, so the caption showed on the sheet. */}
      <div className="sr-only">
        <table>
          <caption>{`${valueLabel} by date`}</caption>
          <thead>
            <tr>
              <th scope="col">Date</th>
              <th scope="col">{valueLabel}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.date}>
                <td>{fullDate(row.at)}</td>
                <td>{valueFormatter(row.value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
