import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";

import { CAPTION, FIELD, PANEL } from "@/components/style-tokens";
import { Segmented, Separator, Switch } from "@/components/ui/controls";
import { Terminator } from "@/components/ui/marks";
import {
  RANGE_PRESETS,
  dayOf,
  monthsBefore,
  presetOf,
  rangeLabel,
  type ChartAxis,
  type RangePreset,
} from "@/lib/chart-range";
import { SPRING } from "@/lib/motion";
import { cn } from "@/lib/utils";

/**
 * The sheet a plotted chart is drawn on, and the pure geometry every chart on
 * this site shares.
 *
 * `ChartViewer` and `ComparisonSheet` share one control row: the range
 * presets, the scale and axis switches, and the embed menu. A range is picked
 * in one click (1M, 3M, 1Y, 3Y, All) or drawn by dragging across the plot;
 * there are no date fields to type into.
 *
 * The measuring helpers sit here too, because both charts measure the same way
 * and neither of them may guess: `usePlotWidth` reads the real drawn width so
 * the drawing is lettered at true size instead of being stretched by a
 * `preserveAspectRatio="none"` viewBox, and `polylineLength` sums a path's
 * segments rather than asking the DOM for them after the fact.
 */

export type { ChartAxis } from "@/lib/chart-range";
export { DATE_RE } from "@/lib/chart-range";

const AXIS_OPTIONS = [
  { value: "date" as const, label: "Date" },
  { value: "timeline" as const, label: "Timeline" },
];

const SCALE_OPTIONS = [
  { value: "linear" as const, label: "Linear" },
  { value: "log" as const, label: "Log" },
];

const PRESET_OPTIONS = RANGE_PRESETS.map((preset) => ({
  value: preset.value,
  label: preset.label,
}));

/* ── Interpolation ───────────────────────────────────────────────────────── */

/**
 * `approximate` means ONE thing: the reading was interpolated between two
 * samples rather than landing on one. It is a geometry fact about where the
 * pointer is and it is NOT source provenance — it says nothing about whether
 * the series came from GitHub's stargazer list or from public historical star
 * events. That distinction belongs to `SeriesProvenance`. Do not wire this flag
 * to a provenance marker; the two words collide and mean different things.
 */
export type Sample = { at: number; value: number; approximate: boolean };

export function sampleAt(
  points: { at: number; value: number }[],
  fraction: number,
  axis: "date" | "timeline",
): Sample {
  const first = points[0];
  const last = points[points.length - 1];
  if (points.length === 1) return { ...first, approximate: false };

  let low = 0;
  let high = 1;
  let target = first.at;
  if (axis === "timeline") {
    const position = fraction * (points.length - 1);
    low = Math.floor(position);
    high = Math.min(points.length - 1, Math.ceil(position));
    const local = position - low;
    target = points[low].at + (points[high].at - points[low].at) * local;
  } else {
    target = first.at + (last.at - first.at) * fraction;
    let lo = 0;
    let hi = points.length - 1;
    while (lo < hi) {
      const mid = Math.floor((lo + hi) / 2);
      if (points[mid].at < target) lo = mid + 1;
      else hi = mid;
    }
    high = lo;
    low = Math.max(0, high - 1);
  }

  const before = points[low];
  const after = points[high];
  const span = Math.max(1, after.at - before.at);
  const local = high === low ? 0 : (target - before.at) / span;
  return {
    at: target,
    value: before.value + (after.value - before.value) * local,
    approximate: target !== before.at && target !== after.at,
  };
}

export function valueFraction(
  value: number,
  max: number,
  logScale: boolean,
): number {
  if (logScale) return Math.log(Math.max(0, value) + 1) / Math.log(max + 1);
  return Math.max(0, value) / Math.max(1, max);
}

export const clamp01 = (t: number) => (t < 0 ? 0 : t > 1 ? 1 : t);

/* ── Geometry ────────────────────────────────────────────────────────────── */

export type Vertex = { x: number; y: number };

/**
 * Polyline length, summed here rather than measured from the DOM.
 *
 * `getTotalLength()` would need an effect, which means the first paint would
 * carry a wrong dash length and the stroke would animate to somewhere short of
 * its own end — the half-drawn line that reads as broken. Summing the segments
 * is exact for a polyline and identical on the server and the client.
 */
export function polylineLength(points: Vertex[]): number {
  let total = 0;
  for (let i = 1; i < points.length; i += 1) {
    total += Math.hypot(
      points[i].x - points[i - 1].x,
      points[i].y - points[i - 1].y,
    );
  }
  return Math.ceil(total);
}

export function pathData(points: Vertex[]): string {
  return points
    .map(
      (p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(2)} ${p.y.toFixed(2)}`,
    )
    .join(" ");
}

/**
 * The most vertices a drawn trace may have.
 *
 * A plot resolves at the pixel, not at the sample, so 200 is already finer
 * than any sheet needs. It is also a hard ceiling: WebKit places the dash of
 * a stroke wrongly on a path of more than about 250 segments, so a trace that
 * inks in by its dash offset showed pieces of itself ahead of the pen for the
 * whole draw in Safari. Only the drawn path is thinned; probes, leaders and
 * the screen-reader tables still read the full series.
 */
export const MAX_DRAWN_VERTICES = 200;

/** Even-stride sample that always keeps the first and last real readings. */
export function stride<T>(items: T[], limit: number): T[] {
  if (items.length <= limit) return items;
  const step = (items.length - 1) / (limit - 1);
  const out: T[] = [];
  for (let i = 0; i < limit; i += 1) out.push(items[Math.round(i * step)]);
  return out;
}

/** Whole months between two epoch times, as a drawing states a span. */
export function spanLabel(from: number, to: number): string {
  if (!Number.isFinite(from) || !Number.isFinite(to) || to <= from) return "";
  // A window shorter than a month is stated in days: "1 MO" over nine days
  // would be a dimension that measures something else.
  const days = Math.round((to - from) / 86_400_000);
  if (days < 28) return `${Math.max(1, days)} D`;
  const months = Math.max(1, Math.round((to - from) / 2_629_800_000));
  const years = Math.floor(months / 12);
  const rest = months % 12;
  if (years === 0) return `${months} MO`;
  if (rest === 0) return `${years} YR`;
  return `${years} YR ${rest} MO`;
}

export function shortDate(at: number): string {
  return new Date(at).toLocaleDateString("en-US", {
    month: "short",
    year: "numeric",
    timeZone: "UTC",
  });
}

export function fullDate(at: number): string {
  return new Date(at).toLocaleDateString("en-US", {
    month: "long",
    day: "numeric",
    year: "numeric",
    timeZone: "UTC",
  });
}

/**
 * The drawn width of the plot, in real CSS pixels.
 *
 * A chart laid out in a fixed viewBox and stretched to fit letters its own type
 * at whatever horizontal scale the container happens to impose — condensed to a
 * third of its width on a phone, widened on a desktop. So the drawing is
 * lettered at 1:1 instead: the viewBox width IS the measured width.
 *
 * Before the measurement lands the chart draws at `fallback`, stretched. That
 * is a complete, readable drawing with every line, value and label already in
 * the markup — nothing here is invisible until this runs, it only becomes
 * exactly proportioned.
 */
export function usePlotWidth(
  ref: RefObject<HTMLElement | null>,
  fallback = 1000,
): number {
  const [width, setWidth] = useState(fallback);

  useEffect(() => {
    const node = ref.current;
    if (!node) return;
    const measure = () => {
      const next = Math.round(node.getBoundingClientRect().width);
      if (next > 0) setWidth((previous) => (previous === next ? previous : next));
    };
    measure();
    if (typeof ResizeObserver !== "function") return;
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [ref]);

  return width;
}

/**
 * The leader follows the pointer the way a hand moves a pen: it travels along
 * the trace to the next datum instead of teleporting there.
 *
 * Only the station `x` is sprung. The caller puts the terminator back ON the
 * trace at every frame and states the reading there, so the leader never cuts
 * a chord across the curve and the value it carries always matches its own
 * height — every line keeps terminating on something real while it moves.
 *
 * React renders the leader at its target, so the markup, the first paint and
 * the settled state are always the true reading. `draw(x, false)` writes an
 * in-transit frame directly to the DOM, so a 240-row table is not re-rendered
 * sixty times a second; `draw(x, true)` writes exactly what React rendered, and
 * is called whenever the motion ends, is cut short, or is skipped. Reduced
 * motion jumps.
 */
export function useLeaderFollow(
  x: number,
  draw: (x: number, settled: boolean) => void,
  /** Changes when the sheet itself is redrawn (a resize, a new range). The
   *  leader then moves with the drawing instead of chasing it. */
  layoutKey: string | number = "",
) {
  const state = useRef<{ x: number; v: number } | null>(null);
  const layout = useRef(layoutKey);
  const drawRef = useRef(draw);
  drawRef.current = draw;

  useLayoutEffect(() => {
    const current = state.current;
    const relaid = layout.current !== layoutKey;
    layout.current = layoutKey;
    const reduced =
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!current || reduced || relaid) {
      state.current = { x, v: 0 };
      // A spring cut short leaves attributes React will not rewrite, because
      // their props did not change. Put every drawn part on the target.
      drawRef.current(x, true);
      return;
    }
    if (current.x === x) return;

    drawRef.current(current.x, false);
    const { stiffness, damping, mass } = SPRING.follow;
    let frame = 0;
    let last = performance.now();
    const step = (now: number) => {
      let remaining = Math.min(0.05, (now - last) / 1000);
      last = now;
      // Semi-implicit Euler in small steps: stable for this stiffness at any
      // frame rate a browser actually delivers.
      while (remaining > 0) {
        const dt = Math.min(remaining, 1 / 240);
        remaining -= dt;
        current.v += ((-stiffness * (current.x - x) - damping * current.v) / mass) * dt;
        current.x += current.v * dt;
      }
      if (Math.abs(current.x - x) < 0.05 && Math.abs(current.v) < 1) {
        Object.assign(current, { x, v: 0 });
        drawRef.current(x, true);
        return;
      }
      drawRef.current(current.x, false);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [x, layoutKey]);
}

/**
 * True while a sheet's trace is still inking in, or is rewound waiting for the
 * reader to scroll to it. The pointer is ignored then: a leader standing over
 * a plot the pen has not reached yet measures nothing.
 */
export function stillDrawing(svg: SVGSVGElement | null): boolean {
  if (!svg || typeof svg.getAnimations !== "function") return false;
  return svg
    .getAnimations({ subtree: true })
    .some(
      (animation) =>
        typeof CSSAnimation !== "undefined" &&
        animation instanceof CSSAnimation &&
        animation.animationName === "draw-stroke" &&
        animation.playState !== "finished",
    );
}

/** Replace the text of a `<text>` whose only child is the string React
 *  rendered. Writing the node React owns, never `textContent`, keeps React's
 *  reference to it alive for its next update. */
export function setTextNode(element: Element | null, value: string) {
  const node = element?.firstChild;
  if (node && node.nodeType === Node.TEXT_NODE && node.nodeValue !== value) {
    node.nodeValue = value;
  }
}

/* ── The sheet ───────────────────────────────────────────────────────────── */

export type ChartFrameProps = {
  /** Names what is plotted. A field label on the drawing, not a caption. */
  title?: string;
  axis: ChartAxis;
  onAxisChange: (axis: ChartAxis) => void;
  logScale: boolean;
  onLogScaleChange: (logScale: boolean) => void;
  /** Inclusive window, `YYYY-MM-DD` or "" for an open end. */
  from: string;
  to: string;
  onFromChange: (value: string) => void;
  onToChange: (value: string) => void;
  /** The full range. The `All` preset calls it. */
  onReset: () => void;
  /** True when `to` precedes `from`. Reported, never silently applied. */
  inverted: boolean;
  /** The last day of the series; presets count back from it. Today when omitted. */
  latest?: string;
  /** Count from zero at the window's start. Offered only while a window is set. */
  rebase?: boolean;
  onRebaseChange?: (rebase: boolean) => void;
  /** The embed menu, built by the caller because only it knows the asset URL. */
  embed?: ReactNode;
  className?: string;
  children: ReactNode;
};

export function ChartFrame({
  title,
  axis,
  onAxisChange,
  logScale,
  onLogScaleChange,
  from,
  to,
  onFromChange,
  onToChange,
  onReset,
  inverted,
  latest,
  rebase = false,
  onRebaseChange,
  embed,
  className,
  children,
}: ChartFrameProps) {
  const id = useId();
  const end = latest?.slice(0, 10) || dayOf(Date.now());
  const preset = presetOf({ from, to }, end);
  const custom = preset === null && !inverted ? rangeLabel({ from, to }) : "";

  function pick(next: RangePreset) {
    const months = RANGE_PRESETS.find((item) => item.value === next)?.months ?? 0;
    if (months === 0) {
      onReset();
      return;
    }
    // The open end first: a window still closed on an earlier day would
    // otherwise read as reversed for the moment the new start arrives.
    onToChange("");
    onFromChange(monthsBefore(end, months));
  }

  return (
    <figure className={cn(PANEL, "min-w-0 max-w-full", className)}>
      <figcaption className="flex min-w-0 flex-wrap items-center gap-x-6 gap-y-3">
        {title && <span className={FIELD}>{title}</span>}

        {/* The basis is the width in which the controls fit on two lines. With
            less room beside the title they take the line below it. A zero basis
            never wraps: it squeezes them until the labels overlap. */}
        <div className="flex min-w-0 grow basis-[min(100%,24rem)] flex-wrap items-center gap-x-3 gap-y-2">
          <Segmented
            role="radiogroup"
            aria-label="Range"
            value={preset}
            options={PRESET_OPTIONS}
            onValueChange={pick}
            itemClassName="min-h-11 px-2.5 sm:px-3"
          />
          {custom && (
            <span className={cn(CAPTION, "font-mono tabular-nums")}>{custom}</span>
          )}
          {from && onRebaseChange && (
            <span className="inline-flex min-h-11 items-center gap-2">
              <Switch
                checked={rebase}
                onCheckedChange={onRebaseChange}
                aria-labelledby={`${id}-rebase`}
              />
              <span id={`${id}-rebase`} className={FIELD}>
                From zero
              </span>
            </span>
          )}
          <Segmented
            role="radiogroup"
            aria-label="Value scale"
            value={logScale ? "log" : "linear"}
            options={SCALE_OPTIONS}
            onValueChange={(value) => onLogScaleChange(value === "log")}
            itemClassName="min-h-11"
          />
          <Segmented
            role="radiogroup"
            aria-label="Chart axis"
            value={axis}
            options={AXIS_OPTIONS}
            onValueChange={onAxisChange}
            itemClassName="min-h-11"
          />
          {embed}
        </div>
      </figcaption>

      {inverted && (
        <p
          role="alert"
          className="mt-3 flex items-start gap-2 text-[0.8125rem] leading-[1.5] text-ink"
        >
          <Terminator size={14} className="mt-[0.2rem] shrink-0 text-signal" />
          The end date is before the start date. Showing the full range.
        </p>
      )}

      <Separator className="my-4" />

      {children}
    </figure>
  );
}
