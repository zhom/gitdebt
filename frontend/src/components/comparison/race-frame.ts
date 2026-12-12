import { setTextNode } from "@/components/ChartFrame";
import { DURATION, EASE_LAND, cubicBezier, easeDraw } from "@/lib/motion";
import { approach } from "@/lib/race-labels";
import { formatCompact } from "@/lib/star-insights";
import {
  cutAt,
  mixInto,
  partialPath,
  pointAt,
  prefixPath,
  valueAt,
  type Point,
} from "@/lib/time-path";

import {
  LABEL_OFFSET,
  labelSlots,
  leaderPath,
  seriesTime,
  translate,
  type Domain,
  type RaceMark,
  type SheetBox,
  type Trace,
} from "./geometry";
import type { ChartAxis } from "@/components/ChartFrame";
import type { ReplayFrame } from "@/components/replay/useReplay";

/**
 * The comparison sheet, drawn one frame at a time.
 *
 * React renders the finished drawing. While a replay plays or the sheet morphs
 * to a new axis or scale, this writes each frame straight to the elements
 * React rendered: a path's `d`, a transform, an opacity, a label's figure.
 * Nothing is measured in the loop, and nothing re-renders. The frame it writes
 * at rest is exactly what React rendered, because both letter it with the same
 * functions from the same geometry.
 *
 * Every element is found by a `data-` attribute after each commit, so the
 * markup stays the one place the drawing is described.
 */

export type RaceGeometry = {
  /** Same key, same drawing: only a sheet with the same series, range and
   *  size can be carried to a new axis or scale point by point. */
  key: string;
  axis: ChartAxis;
  log: boolean;
  box: SheetBox;
  domain: Domain;
  traces: Trace[];
  marks: RaceMark[];
};

type Line = { xs: Float64Array; ys: Float64Array };

type Layer = { current: HTMLElement | SVGElement | null; from: HTMLElement | SVGElement | null };

type Nodes = {
  traces: Map<string, SVGPathElement>;
  pens: Map<string, SVGGElement>;
  leaders: Map<string, SVGGElement>;
  leaderPaths: Map<string, SVGPathElement>;
  dots: Map<string, SVGCircleElement>;
  labels: Map<string, SVGGElement>;
  values: Map<string, SVGTextElement>;
  marks: Map<string, SVGGElement>;
  markDots: Map<string, SVGCircleElement>;
  playhead: SVGGElement | null;
  layers: Layer[];
};

const MORPH_MS = DURATION.morph * 1000;
const SETTLE_MS = DURATION.measure * 1000;
/** How quickly a label travels to a new slot when two lines swap places. */
const LABEL_TAU_MS = 90;

const easeLand = cubicBezier(...EASE_LAND);

/** A datum marked as the pen reaches it: it arrives, overshoots, and sits. */
function settleScale(p: number): number {
  return p < 0.7 ? 1.3 * easeLand(p / 0.7) : 1.3 - 0.3 * ((p - 0.7) / 0.3);
}

const smoothstep = (from: number, to: number, t: number) => {
  const u = Math.min(1, Math.max(0, (t - from) / (to - from)));
  return u * u * (3 - 2 * u);
};

function collect(svg: SVGSVGElement): Nodes {
  const byKey = <T extends Element>(name: string) => {
    const map = new Map<string, T>();
    for (const node of svg.querySelectorAll<T>(`[data-${name}]`)) {
      map.set(node.getAttribute(`data-${name}`) ?? "", node);
    }
    return map;
  };
  const from = byKey<SVGGElement>("layer-from");
  return {
    traces: byKey("trace"),
    pens: byKey("pen"),
    leaders: byKey("leader"),
    leaderPaths: byKey("leader-path"),
    dots: byKey("dot"),
    labels: byKey("label"),
    values: byKey("value"),
    marks: byKey("mark"),
    markDots: byKey("mark-dot"),
    playhead: svg.querySelector("[data-playhead]"),
    layers: [...byKey<SVGGElement>("layer")].map(([part, current]) => ({
      current,
      from: from.get(part) ?? null,
    })),
  };
}

export type RaceFrame = ReturnType<typeof createRaceFrame>;

export function createRaceFrame(onMorphEnd: () => void) {
  let geometry: RaceGeometry | null = null;
  let nodes: Nodes | null = null;
  let morph: { from: Map<string, Line>; elapsed: number } | null = null;
  let reduced = false;
  let clock = 0;
  let active = false;
  const scratch = new Map<string, Line>();
  const shown = new Map<string, Line>();
  const labelY = new Map<string, number>();
  const revealed = new Map<string, number>();
  let written = new WeakMap<Element, Map<string, string>>();

  const set = (node: Element | undefined | null, name: string, value: string) => {
    if (!node) return;
    let cache = written.get(node);
    if (!cache) written.set(node, (cache = new Map()));
    if (cache.get(name) === value) return;
    cache.set(name, value);
    if (name === "opacity" || name === "style-transform") {
      const style = (node as SVGElement).style;
      if (name === "opacity") style.opacity = value;
      else style.transform = value;
    } else {
      node.setAttribute(name, value);
    }
  };

  const mixed = (trace: Trace, from: Line, t: number): Line => {
    let out = scratch.get(trace.slug);
    if (!out || out.xs.length !== trace.line.xs.length) {
      out = { xs: new Float64Array(trace.line.xs.length), ys: new Float64Array(trace.line.xs.length) };
      scratch.set(trace.slug, out);
    }
    mixInto(out.xs, from.xs, trace.line.xs, t);
    mixInto(out.ys, from.ys, trace.line.ys, t);
    return out;
  };

  function draw({ progress, playing, dtMs }: ReplayFrame): boolean {
    if (!geometry || !nodes) return false;
    const { box, domain, axis, traces } = geometry;
    clock += dtMs;
    let moving = false;

    let raw = 1;
    if (morph) {
      morph.elapsed += dtMs;
      raw = reduced ? 1 : Math.min(1, morph.elapsed / MORPH_MS);
      if (raw >= 1) {
        morph = null;
        onMorphEnd();
      } else {
        moving = true;
      }
    }
    const mix = easeDraw(raw);
    const finished = progress >= 1;
    const playX = box.plotL + progress * box.plotW;
    const labelX = (finished ? box.plotR : playX) + LABEL_OFFSET;

    const heads: { trace: Trace; head: Point; at: number }[] = [];
    for (const trace of traces) {
      const { slug, series } = trace;
      const from = morph?.from.get(slug);
      const line =
        from && from.xs.length === trace.line.xs.length ? mixed(trace, from, mix) : trace.line;
      shown.set(slug, line);
      const at = finished ? series.last : seriesTime(series, domain, axis, progress);
      const cut = cutAt(series.drawnTimes, at);
      if (!cut) {
        // Time has not reached this series' first star: nothing is drawn yet.
        set(nodes.traces.get(slug), "d", "");
        set(nodes.labels.get(slug), "opacity", "0");
        set(nodes.leaders.get(slug), "opacity", "0");
        set(nodes.pens.get(slug), "opacity", "");
        labelY.delete(slug);
        continue;
      }
      const head = pointAt(line, cut);
      set(
        nodes.traces.get(slug),
        "d",
        line === trace.line ? prefixPath(trace.path, cut, head) : partialPath(line, cut, head),
      );
      const pen = nodes.pens.get(slug);
      if (playing && !reduced && at < series.last) {
        set(pen, "opacity", "1");
        set(pen, "transform", translate(head.x, head.y));
      } else {
        set(pen, "opacity", "");
      }
      heads.push({ trace, head, at });
    }

    const slots = labelSlots(
      heads.map(({ trace, head }) => ({ key: trace.slug, y: head.y })),
      box,
    );
    for (const { trace, head, at } of heads) {
      const { slug, series } = trace;
      const target = slots.get(slug) ?? head.y;
      const current = labelY.get(slug);
      const y = current === undefined || reduced ? target : approach(current, target, dtMs, LABEL_TAU_MS);
      labelY.set(slug, y);
      if (y !== target) moving = true;
      set(nodes.labels.get(slug), "opacity", "");
      set(nodes.leaders.get(slug), "opacity", "");
      set(nodes.labels.get(slug), "transform", translate(labelX, y));
      set(nodes.leaderPaths.get(slug), "d", leaderPath(head, labelX, y));
      set(nodes.dots.get(slug), "transform", translate(head.x, head.y));
      const value = finished
        ? series.values[series.values.length - 1]
        : valueAt(series.values, cutAt(series.times, at) ?? { index: 0, fraction: 0 });
      setTextNode(nodes.values.get(slug) ?? null, formatCompact(value));
    }

    if (finished) {
      set(nodes.playhead, "opacity", "");
    } else {
      set(nodes.playhead, "opacity", "1");
      set(nodes.playhead, "transform", translate(playX - box.plotL, 0));
    }

    for (const mark of geometry.marks) {
      const node = nodes.marks.get(mark.key);
      const series = traces[mark.series]?.series;
      if (!node || !series) continue;
      const reached = finished || mark.at <= seriesTime(series, domain, axis, progress);
      if (!reached) {
        revealed.delete(mark.key);
        set(node, "opacity", "0");
        continue;
      }
      let since = revealed.get(mark.key);
      if (since === undefined) {
        since = playing && !reduced ? clock : Number.NEGATIVE_INFINITY;
        revealed.set(mark.key, since);
      }
      set(node, "opacity", "");
      const age = clock - since;
      if (age < SETTLE_MS) {
        moving = true;
        set(nodes.markDots.get(mark.key), "style-transform", `scale(${settleScale(age / SETTLE_MS).toFixed(3)})`);
      } else {
        set(nodes.markDots.get(mark.key), "style-transform", "");
      }
    }

    // A new axis or scale letters new notation: the old fades as the lines
    // leave it and the new arrives as they land. Marks sit on the lines, so
    // they go at the very start and come at the very end; the axis lettering
    // hands over at the middle, so two labels never share one place.
    for (const { current, from } of nodes.layers) {
      if (!from) {
        set(current, "opacity", "");
        continue;
      }
      const edge = current?.getAttribute("data-layer") === "marks" ? 0.25 : 0.45;
      set(from, "opacity", (1 - smoothstep(0, edge, raw)).toFixed(3));
      set(current, "opacity", smoothstep(1 - edge, 1, raw).toFixed(3));
    }

    active = !finished || morph !== null || moving;
    return moving;
  }

  return {
    draw,
    /** Re-find the elements after React commits, and forget what was
     *  written: React may have rewritten any of it. */
    bind(svg: SVGSVGElement | null) {
      nodes = svg ? collect(svg) : null;
      written = new WeakMap();
    },
    setGeometry(next: RaceGeometry) {
      geometry = next;
      shown.clear();
    },
    setReduced(next: boolean) {
      reduced = next;
    },
    /** The lines as they stand on screen now, to morph from. */
    shown(): Map<string, Line> {
      const out = new Map<string, Line>();
      for (const trace of geometry?.traces ?? []) {
        const line = shown.get(trace.slug) ?? trace.line;
        out.set(trace.slug, { xs: Float64Array.from(line.xs), ys: Float64Array.from(line.ys) });
      }
      return out;
    },
    startMorph(from: Map<string, Line>) {
      morph = { from, elapsed: 0 };
      active = true;
    },
    /** True while the sheet shows anything other than the finished drawing. */
    active: () => active,
    geometry: () => geometry,
  };
}
