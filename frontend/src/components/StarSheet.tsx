import { useCallback, useId, useMemo, useRef, useState } from "react";
import type { HistoryPoint } from "@/lib/star-insights";
import {
  formatCompact,
  formatFullDate,
  formatMonthYear,
} from "@/lib/star-insights";
import {
  MAX_DRAWN_VERTICES,
  setTextNode,
  stillDrawing,
  useLeaderFollow,
  usePlotWidth,
} from "@/components/ChartFrame";
import { LabelCut, cutBy } from "@/components/LabelCut";
import { letteringBox, splitAround, stampDrop } from "@/lib/label-cut";
import { calendarEasing, segmentAtX, traceMilestones } from "@/lib/trace-marks";

/**
 * The signature artifact: a repository's star history drawn as a dimensioned
 * technical drawing.
 *
 * A star history is a measurement of a thing over time, so it is drawn the way
 * a measurement is drawn. The trace is the object. Dimension lines span two
 * real points on it and carry the value of that span. Leaders point at real
 * data. The title block states where the numbers came from.
 *
 * Two rules govern everything here.
 *
 * 1. EVERY LINE TERMINATES ON SOMETHING REAL. There is no line in this drawing
 *    that does not measure, point at, or enclose an actual datum. That is what
 *    keeps drafting notation from decaying into ornament.
 *
 * 2. THE DRAWING IS COMPLETE BEFORE IT MOVES. The path is emitted with its
 *    final geometry and full opacity; the animation only slides a dash offset
 *    along a length computed here, deterministically, from the points
 *    themselves. If the animation never runs — reduced motion, a throttled
 *    tab, a screenshot pass, no hydration at all — the finished drawing is what
 *    renders. Nothing on this sheet is invisible waiting for a timeline.
 */

type Provenance = {
  /** e.g. "Historical data" — from history-freshness.ts. Never a count. */
  source: string;
  /** e.g. "Through Aug 2026". */
  coverage: string;
  /** e.g. "Complete" / "Updating". */
  state: string;
};

type Props = {
  repo: string;
  history: HistoryPoint[];
  provenance?: Provenance;
  /** Drawn height of the plot area. The sheet adds the title block below it. */
  height?: number;
  className?: string;
};

/**
 * The sheet is lettered at 1:1.
 *
 * A fixed viewBox stretched to fit letters its own type at whatever horizontal
 * scale the container imposes: on a 390px phone a 1000-unit sheet condenses
 * every label to 35% of its width, so the span dimension and the measured value
 * arrive squashed and unreadable. The viewBox width is therefore the MEASURED
 * width, which makes `preserveAspectRatio="none"` an identity transform for
 * type. Before the measurement lands the sheet draws at `FALLBACK_W` — a
 * complete drawing with every line and value already in the markup, only not
 * yet exactly proportioned.
 */
const FALLBACK_W = 1000;
/** Below this the sheet is a phone, and the value column has to give way. */
const NARROW = 520;
const PAD_L = 16;
const PAD_T = 28;
const PAD_B = 44; // clears the baseline dimension line and its span value

/** Cap the drawn polyline (see `MAX_DRAWN_VERTICES`). */
const MAX_SAMPLES = MAX_DRAWN_VERTICES;

/**
 * The trace draws in calendar time over this long: the pen crosses the sheet
 * at an even pace through the years, so how fast it climbs is how fast the
 * stars came. Long enough that a decade reads as a decade and a viral week as
 * a leap; the measured value lands when the pen does.
 */
const DRAW_MS = 1400;

type Pt = { x: number; y: number; date: string; stars: number };

/** Even-stride sample that always keeps the first and last real points. */
function sample(history: HistoryPoint[]): HistoryPoint[] {
  if (history.length <= MAX_SAMPLES) return history;
  const step = (history.length - 1) / (MAX_SAMPLES - 1);
  const out: HistoryPoint[] = [];
  for (let i = 0; i < MAX_SAMPLES; i += 1) {
    out.push(history[Math.round(i * step)]);
  }
  return out;
}

/**
 * Polyline length, summed here rather than measured from the DOM.
 *
 * `getTotalLength()` would need an effect, which means the first paint would
 * carry a wrong dash length and the stroke would animate to somewhere short of
 * its own end — the half-drawn line that reads as broken. Summing the segments
 * is exact for a polyline and identical on the server and the client.
 */
function polylineLength(pts: Pt[]): number {
  let total = 0;
  for (let i = 1; i < pts.length; i += 1) {
    total += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
  }
  return Math.ceil(total);
}

/** Whole months between two ISO dates, as a drawing states a span. */
function spanLabel(fromISO: string, toISO: string): string {
  const from = Date.parse(fromISO);
  const to = Date.parse(toISO);
  if (Number.isNaN(from) || Number.isNaN(to) || to <= from) return "";
  const months = Math.max(1, Math.round((to - from) / 2_629_800_000));
  const years = Math.floor(months / 12);
  const rest = months % 12;
  if (years === 0) return `${months} MO`;
  if (rest === 0) return `${years} YR`;
  return `${years} YR ${rest} MO`;
}

export function StarSheet({
  repo,
  history,
  provenance,
  height = 380,
  className,
}: Props) {
  const uid = useId();
  const svgRef = useRef<SVGSVGElement>(null);
  const frameRef = useRef<HTMLElement>(null);
  const dropRef = useRef<SVGLineElement>(null);
  const leaderRef = useRef<SVGLineElement>(null);
  const headRef = useRef<SVGGElement>(null);
  const valueRef = useRef<SVGTextElement>(null);
  const stampRef = useRef<SVGTextElement>(null);
  const viewW = usePlotWidth(frameRef, FALLBACK_W);
  const narrow = viewW < NARROW;
  /**
   * The value column: enough for the figure and, beneath it, the LONGEST date
   * the sheet can state — not the one it happens to be stating today.
   *
   * Sizing this to the current string is how it broke. At 96 the column held
   * 82px and "AUGUST 28, 2026" measures 81.8px, so the drawing cleared its own
   * right edge by two tenths of a pixel and looked correct for a week. The
   * moment the coverage date rolled into September the stamp grew to 96.7px and
   * "SEPTEMBER 3, 2026" was sliced by the SVG's own viewBox, because an SVG
   * root clips at its bounds.
   *
   * So the budget is the widest case with a real margin, measured in the
   * browser rather than estimated: "SEPTEMBER 30, 2026" is 104px at 10.5px with
   * 0.08em tracking; the stamp starts 14px past the dimension's end; text is
   * never set against the rim, so 8px is kept clear. 14 + 104 + 8 = 126.
   */
  const padR = narrow ? 74 : 126;
  const valueSize = narrow ? 15 : 19;
  const dateSize = narrow ? 9 : 10.5;
  /**
   * A narrow sheet states the month, a wide one states the day.
   *
   * A phone cannot spare 126px for a value column, and the abbreviated stamp
   * ("SEP 2026", 38.6px) sits inside the 60px a 74px column leaves. A drawing
   * that cannot letter a value inside its own sheet states a coarser one rather
   * than a clipped one.
   */
  const stampDate = (iso: string) =>
    ((narrow ? formatMonthYear(iso) : formatFullDate(iso)) ?? "").toUpperCase();
  /** Index the pointer is measuring. `null` means the drawing states its own
   *  latest value, which is what it must say when nobody is touching it. */
  const [probe, setProbe] = useState<number | null>(null);

  const geometry = useMemo(() => {
    const clean = history.filter(
      (p) => p && typeof p.stars === "number" && !Number.isNaN(Date.parse(p.date)),
    );
    if (clean.length < 2) return null;

    const pts = sample(clean);
    const t0 = Date.parse(pts[0].date);
    const t1 = Date.parse(pts[pts.length - 1].date);
    const maxStars = pts[pts.length - 1].stars || 1;
    const spanT = Math.max(1, t1 - t0);

    const plotW = viewW - PAD_L - padR;
    const plotH = height - PAD_T - PAD_B;

    const points: Pt[] = pts.map((p) => ({
      x: PAD_L + ((Date.parse(p.date) - t0) / spanT) * plotW,
      y: PAD_T + plotH - (p.stars / maxStars) * plotH,
      date: p.date,
      stars: p.stars,
    }));

    return {
      points,
      d: points.map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(2)} ${p.y.toFixed(2)}`).join(" "),
      length: polylineLength(points),
      easing: calendarEasing(points),
      plotH,
      baselineY: PAD_T + plotH,
      first: points[0],
      last: points[points.length - 1],
    };
  }, [history, height, viewW, padR]);

  const onPointer = useCallback(
    (event: React.PointerEvent<SVGSVGElement>) => {
      const svg = svgRef.current;
      if (!svg || !geometry || stillDrawing(svg)) return;
      const box = svg.getBoundingClientRect();
      if (box.width === 0) return;
      const vx = ((event.clientX - box.left) / box.width) * viewW;
      // Nearest sample on x. The drawing measures a real datum, never an
      // interpolated one: a dimension that lands between two readings is a
      // number the data never contained.
      let best = 0;
      let bestDx = Infinity;
      for (let i = 0; i < geometry.points.length; i += 1) {
        const dx = Math.abs(geometry.points[i].x - vx);
        if (dx < bestDx) {
          bestDx = dx;
          best = i;
        }
      }
      setProbe(best);
    },
    [geometry, viewW],
  );

  /** The date at the origin, over the start of the trace. */
  const origin = useMemo(() => {
    if (!geometry) return null;
    const { first } = geometry;
    return { text: stampDate(first.date), x: first.x, y: first.y - 12, size: dateSize };
  }, [geometry, dateSize]);

  const marks = useMemo(() => {
    if (!geometry || !origin) return [];
    const { points, baselineY } = geometry;
    const reserved = [
      letteringBox(origin),
      // The value column at the right margin.
      { x0: viewW - padR - 6, y0: 0, x1: viewW, y1: height },
    ];
    return traceMilestones(
      points.map((p) => ({ x: p.x, y: p.y, value: p.stars })),
      {
        baselineY,
        fontSize: dateSize,
        avoid: reserved,
        duration: DRAW_MS,
        calendar: true,
      },
    );
  }, [geometry, origin, dateSize, viewW, padR, height]);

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
              size: dateSize,
              anchor: "end" as const,
            })),
          ].map(letteringBox)
        : [],
    [origin, marks, dateSize],
  );
  const drop = stampDrop(valueSize, dateSize);

  const active = geometry
    ? probe === null
      ? geometry.last
      : geometry.points[probe]
    : null;

  useLeaderFollow(
    active?.x ?? 0,
    (x, settled) => {
      if (!geometry || !active) return;
      const { points } = geometry;
      // Settled, the leader states the sampled datum React rendered. In
      // transit it states the trace where it actually stands, so the value
      // always matches the height it is lettered at.
      let y = active.y;
      let value = formatCompact(active.stars);
      let stamp = stampDate(active.date);
      if (!settled) {
        const { index, fraction } = segmentAtX(points, x);
        const a = points[index];
        const b = points[Math.min(points.length - 1, index + 1)];
        const at = Date.parse(a.date) + (Date.parse(b.date) - Date.parse(a.date)) * fraction;
        y = a.y + (b.y - a.y) * fraction;
        value = `≈${formatCompact(a.stars + (b.stars - a.stars) * fraction)}`;
        stamp = stampDate(new Date(at).toISOString());
      }
      dropRef.current?.setAttribute("x1", String(x));
      dropRef.current?.setAttribute("x2", String(x));
      dropRef.current?.setAttribute("y1", String(y));
      leaderRef.current?.setAttribute("x1", String(x));
      leaderRef.current?.setAttribute("y1", String(y));
      leaderRef.current?.setAttribute("y2", String(y));
      headRef.current?.setAttribute("transform", `translate(${x} ${y})`);
      valueRef.current?.setAttribute("y", String(y));
      stampRef.current?.setAttribute("y", String(Math.min(height - 6, y + drop)));
      setTextNode(valueRef.current, value);
      setTextNode(stampRef.current, stamp);
    },
    `${viewW}:${height}`,
  );

  if (!geometry || !active || !origin) {
    return (
      <p className="text-[0.8125rem] text-ink-3">
        Not enough history to draw {repo}.
      </p>
    );
  }

  const { points, d, length, easing, baselineY, first, last } = geometry;
  const isProbing = probe !== null;
  const span = spanLabel(first.date, last.date);
  const cut = `${uid}-cut`;
  const plotR = viewW - padR;
  const spanLetters = { text: span, x: (PAD_L + plotR) / 2, y: baselineY + 22, size: 13 };

  return (
    <figure
      ref={frameRef}
      className={className}
      style={{ ["--duration-draw" as string]: `${DRAW_MS}ms` }}
      data-draw
    >
      <svg
        ref={svgRef}
        viewBox={`0 0 ${viewW} ${height}`}
        width="100%"
        height={height}
        preserveAspectRatio="none"
        role="img"
        aria-labelledby={`${uid}-title`}
        className="block touch-pan-y select-none"
        onPointerMove={onPointer}
        onPointerLeave={() => setProbe(null)}
      >
        <title id={`${uid}-title`}>
          {`Star history for ${repo}: ${formatCompact(last.stars)} stars, ${formatFullDate(first.date)} to ${formatFullDate(last.date)}.`}
        </title>

        <LabelCut id={cut} width={viewW} height={height} boxes={cuts} />

        {/* ── The baseline. It encloses the plot and carries the time span, so
            it measures the drawing's whole x extent. ─────────────────────── */}
        <g stroke="var(--rule-strong)" strokeWidth="1" strokeLinecap="round">
          <line x1={PAD_L} y1={baselineY} x2={viewW - padR} y2={baselineY} />
          {/* Extension lines: the two vertical ticks a dimension springs from. */}
          <line x1={PAD_L} y1={baselineY - 4} x2={PAD_L} y2={baselineY + 10} />
          <line
            x1={viewW - padR}
            y1={baselineY - 4}
            x2={viewW - padR}
            y2={baselineY + 10}
          />
        </g>

        {/* The span dimension, drawn below the baseline between the two
            extension ticks, and cut where its value is lettered. */}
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
          className="font-draft"
          fontSize={spanLetters.size}
          letterSpacing="0.1em"
          fill="var(--ink-3)"
        >
          {span}
        </text>

        {/* ── The object: the trace. Emitted complete; the dash offset is the
            only thing that moves. ───────────────────────────────────────── */}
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

        {/* ── Milestones. Each round number the trace crosses is projected
            onto the baseline the moment the pen reaches it: the drop line
            falls from the datum and the datum is marked. The figure is
            lettered at first paint; only the notation waits for the pen. ── */}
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
              className="font-draft"
              fontSize={dateSize}
              letterSpacing="0.08em"
              fill="var(--ink-2)"
            >
              {mark.label}
            </text>
          </g>
        ))}

        {/* ── The pen. It rides the leading edge of the ink on the trace's
            own path, at the same calendar pace, and lifts when the trace is
            finished. ──────────────────────────────────────────────────── */}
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

        {/* ── The measured value. A leader drops from the datum to the
            baseline and a second runs out to the value at the right margin.
            Both terminate on real points. ───────────────────────────────── */}
        <g>
          {/* The notation, and only the notation.
              It waits for the trace, because until the trace arrives at this
              datum there is nothing here to measure. Previously all four of
              these were painted at t=0 while the trace was still travelling,
              so for the length of the draw an arrowhead sat at the far right
              of the sheet pointing at a point the object had not reached —
              the one thing a dimensioned drawing may never show. The delay is
              the draw's own duration, read from the same token, so the two
              cannot drift apart. */}
          <g
            className="measures"
            clipPath={cutBy(cut)}
            style={{ ["--draw-delay" as string]: "var(--duration-draw)" }}
          >
            <line
              ref={dropRef}
              x1={active.x}
              y1={active.y}
              x2={active.x}
              y2={baselineY}
              stroke="var(--signal)"
              strokeWidth="1"
              strokeDasharray="3 3"
              strokeLinecap="round"
              opacity={isProbing ? 1 : 0.55}
            />
            <line
              ref={leaderRef}
              x1={active.x}
              y1={active.y}
              x2={viewW - padR + 10}
              y2={active.y}
              stroke="var(--signal)"
              strokeWidth="1"
              strokeLinecap="round"
              opacity={isProbing ? 1 : 0.55}
            />
            {/* The terminator: a filled arrowhead landing on the datum. */}
            <g ref={headRef} transform={`translate(${active.x} ${active.y})`}>
              <path d="M0 0 l-5 -3.2 l0 6.4 z" fill="var(--signal)" />
              <circle r="2.5" fill="var(--signal)" />
            </g>
          </g>

          {/* The value is content, so it is lettered at first paint and is
              never inside the group above. */}
          <text
            ref={valueRef}
            x={viewW - padR + 14}
            y={active.y}
            dy="0.32em"
            className="font-draft"
            fontSize={valueSize}
            fill="var(--signal)"
            style={{ fontVariantNumeric: "tabular-nums" }}
          >
            {formatCompact(active.stars)}
          </text>
          <text
            ref={stampRef}
            x={viewW - padR + 14}
            y={Math.min(height - 6, active.y + drop)}
            className="font-draft"
            fontSize={dateSize}
            letterSpacing="0.08em"
            fill="var(--ink-3)"
          >
            {stampDate(active.date)}
          </text>
        </g>

        {/* The origin datum. The drawing states where the object begins.
            Its stamp sits over the start of the trace, which is cut there:
            without the gap the curve runs through the date and both become
            unreadable. */}
        <g>
          <circle cx={first.x} cy={first.y} r="2" fill="var(--ink-3)" />
          <text
            x={origin.x}
            y={origin.y}
            className="font-draft"
            fontSize={dateSize}
            letterSpacing="0.08em"
            fill="var(--ink-3)"
          >
            {origin.text}
          </text>
        </g>
      </svg>

      {/* The title block. A drawing states its source on the sheet, and this
          product is required to state SOURCE, COVERAGE and STATE and nothing
          more — never a count, never a percentage. The strings arrive already
          written by history-freshness.ts; this block only letters them. */}
      {provenance && (
        <figcaption className="mt-3 flex justify-end">
          <dl className="cut-edge grid grid-cols-[auto_auto] gap-x-6 gap-y-1 px-4 py-3 [--pad-x:1rem] [--pad-y:0.75rem]">
            {[
              ["Source", provenance.source],
              ["Coverage", provenance.coverage],
              ["State", provenance.state],
            ].map(([label, value]) => (
              <div key={label} className="contents">
                <dt className="drafted">{label}</dt>
                <dd className="font-mono text-[0.75rem] text-ink-2">{value}</dd>
              </div>
            ))}
          </dl>
        </figcaption>
      )}

      {/* The reading behind the drawing. A chart that only exists as a picture
          is unreadable to a screen reader and to an agent; the numbers are on
          the page either way. */}
      {/* `sr-only` sits on a wrapper, not on the table: Firefox clips a table's
          inner box but paints its caption, so the caption showed on the sheet. */}
      <div className="sr-only">
        <table>
          <caption>{`Star history for ${repo}`}</caption>
          <thead>
            <tr>
              <th scope="col">Date</th>
              <th scope="col">Stars</th>
            </tr>
          </thead>
          <tbody>
            {points.map((p) => (
              <tr key={p.date}>
                <td>{formatFullDate(p.date)}</td>
                <td>{p.stars}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </figure>
  );
}
