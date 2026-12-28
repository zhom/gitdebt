import { memo, useMemo, useState, type CSSProperties } from "react";

import {
  layoutSheet,
  SHEET_WIDTH,
  traceIn,
  type Bar,
  type Frame,
} from "@/lib/readme-sheet";
import type { ImageStatus } from "@/lib/readme-check";
import { cn } from "@/lib/utils";

/**
 * The README, drawn while it is checked.
 *
 * It is the waiting view and the map of the result in one: the lines of the
 * file draw from the top, and each picture stands in its place as a frame. Its
 * outline moves until the picture answers. A picture that loads fills in. A
 * broken one is crossed out the way a drawing marks an opening, a trace is
 * drawn over it, and its real replacement takes the frame when it is here. The
 * dimension line under the sheet measures how many have answered.
 *
 * Only gitdebt's own images are shown. The others are a stranger's addresses,
 * and a visitor's browser must not ask for them.
 *
 * Everything here is also in the text beside it, so the drawing is hidden from
 * a screen reader.
 */

export type FrameState = ImageStatus | "asked" | "replaced";

/** The sheet draws from its top edge to its bottom edge in this time. */
const SWEEP_MS = 420;
/** How long a crossed-out frame stands before its replacement is drawn. */
const CROSSED_MS = 520;
/** The trace that holds the place of a replacement, from its wait to its end. */
const TRACE_MS = 1000;

const delay = (ms: number) => ({ "--draw-delay": `${Math.round(ms)}ms` }) as CSSProperties;

type Props = {
  shape: { outline: string; pictures: { line: number; url: string }[] } | null;
  /** The state of each picture, in the order of `shape.pictures`. */
  states: FrameState[];
  answered: number;
  /** The finished replacement of a picture, once it is loaded. */
  replacements: ReadonlyMap<number, string>;
  /** Where a broken picture's entry is on the page. */
  entryId: (picture: number) => string;
  className?: string;
};

export function ReadmeSheet({
  shape,
  states,
  answered,
  replacements,
  entryId,
  className,
}: Props) {
  const layout = useMemo(
    () => (shape ? layoutSheet(shape.outline, shape.pictures) : null),
    [shape],
  );
  const height = layout?.height ?? 300;
  const total = states.length;
  const share = total === 0 ? 0 : answered / total;
  return (
    <svg
      viewBox={`-1 -1 ${SHEET_WIDTH + 2} ${height + 44}`}
      className={cn("block h-auto w-full", className)}
      aria-hidden="true"
      focusable="false"
    >
      <path
        d={`M0 0H${SHEET_WIDTH}V${height - 12}L${SHEET_WIDTH - 12} ${height}H0Z`}
        className="fill-paper stroke-rule-strong"
      />
      {layout ? (
        <Sheet
          key={shape?.outline}
          bars={layout.bars}
          frames={layout.frames}
          height={height}
          states={states}
          replacements={replacements}
          entryId={entryId}
        />
      ) : (
        <path d={`M1 0H${SHEET_WIDTH - 1}`} className="reads stroke-ink-3" />
      )}
      {total > 0 && (
        <g>
          <path
            d={`M0 ${height + 10}v10M${SHEET_WIDTH} ${height + 10}v10M0 ${height + 15}H${SHEET_WIDTH}`}
            className="stroke-rule-strong"
            fill="none"
          />
          <path
            d={`M0 ${height + 15}H${SHEET_WIDTH}`}
            className="gauges stroke-signal"
            strokeWidth="1.5"
            style={{ transform: `scaleX(${share})` }}
          />
          <path
            d={`M0 ${height + 15}l-8 -3.5v7z`}
            className="gauges fill-signal"
            style={{ transform: `translateX(${share * SHEET_WIDTH}px)` }}
          />
          <text x="0" y={height + 38} className="measured fill-signal text-[15px]">
            {answered < total
              ? `${answered} of ${total}`
              : `${total} ${total === 1 ? "image" : "images"}`}
          </text>
        </g>
      )}
    </svg>
  );
}

function Sheet({
  bars,
  frames,
  height,
  states,
  replacements,
  entryId,
}: {
  bars: Bar[];
  frames: Frame[];
  height: number;
  states: FrameState[];
  replacements: ReadonlyMap<number, string>;
  entryId: (picture: number) => string;
}) {
  // The clock of this drawing. An answer that is here before the sweep reaches
  // its frame waits for the sweep. A later one lands at once.
  const [start] = useState(() => performance.now());
  return (
    <g>
      <Bars bars={bars} height={height} />
      {frames.map((frame) => {
        const state = states[frame.picture] ?? "asked";
        const mark = (
          <Mark
            key={`${frame.picture}-${state}`}
            frame={frame}
            state={state}
            replacement={state === "replaced" ? replacements.get(frame.picture) : undefined}
            at={(frame.y / height) * SWEEP_MS}
            start={start}
          />
        );
        return state === "broken" || state === "replaced" ? (
          <a key={frame.picture} href={`#${entryId(frame.picture)}`} tabIndex={-1}>
            {mark}
          </a>
        ) : (
          mark
        );
      })}
    </g>
  );
}

const Bars = memo(function Bars({ bars, height }: { bars: Bar[]; height: number }) {
  return (
    <g>
      {bars.map((bar, index) => (
        <rect
          key={index}
          x={bar.x}
          y={bar.heading ? bar.y : bar.y + 1}
          width={bar.width}
          height={bar.heading ? 5 : 2}
          className={cn("extends", bar.heading ? "fill-ink-3" : "fill-rule-strong")}
          style={delay((bar.y / height) * SWEEP_MS)}
        />
      ))}
    </g>
  );
});

/** One picture in one state. A new state is a new mark, so it draws itself. */
const Mark = memo(function Mark({
  frame,
  state,
  replacement,
  at,
  start,
}: {
  frame: Frame;
  state: FrameState;
  replacement?: string;
  at: number;
  start: number;
}) {
  const [wait] = useState(() => Math.max(0, at - (performance.now() - start)));
  const { x, y, width, height } = frame;
  const box = { x, y, width, height };
  const crossed = `M${x} ${y}L${x + width} ${y + height}M${x + width} ${y}L${x} ${y + height}`;
  const shown = wait > 0 ? "measures" : undefined;
  if (state === "asked") {
    return (
      <g className={shown} style={delay(wait)}>
        <rect {...box} strokeDasharray="4 3" className="asks fill-paper stroke-ink-3" />
      </g>
    );
  }
  if (state === "unknown") {
    return (
      <rect
        {...box}
        strokeDasharray="2 3"
        className={cn("fill-paper stroke-ink-3", shown)}
        style={delay(wait)}
      />
    );
  }
  if (state === "ok") {
    return (
      <g>
        <rect {...box} className="fill-paper stroke-rule-strong" />
        <rect {...box} className="measures fill-rule stroke-rule-strong" style={delay(wait)} />
      </g>
    );
  }
  if (state === "broken") {
    return (
      <g className={shown} style={delay(wait)}>
        <rect {...box} className="fill-paper stroke-ink" strokeWidth="1.25" />
        <path
          d={crossed}
          className="inks-in stroke-ink"
          strokeWidth="1.25"
          style={{
            ...delay(wait),
            ["--draw-length" as string]: Math.ceil(Math.hypot(width, height)),
            ["--duration-draw" as string]: "260ms",
          }}
        />
      </g>
    );
  }
  const trace = traceIn(frame);
  return (
    <g className={shown} style={delay(wait)}>
      <rect {...box} className="fill-paper stroke-ink" strokeWidth="1.25" />
      <path
        d={crossed}
        className="leaves stroke-ink"
        strokeWidth="1.25"
        style={delay(wait + CROSSED_MS)}
      />
      <path
        d={trace.d}
        fill="none"
        className="inks-in stroke-signal"
        strokeWidth={height > 20 ? 2 : 1.25}
        strokeLinejoin="round"
        style={{ ...delay(wait + CROSSED_MS + 160), ["--draw-length" as string]: trace.length }}
      />
      {replacement && <Arrived frame={frame} src={replacement} start={start} at={at} />}
    </g>
  );
});

/** The real image, over the trace. It never covers a trace that still draws. */
function Arrived({
  frame,
  src,
  at,
  start,
}: {
  frame: Frame;
  src: string;
  at: number;
  start: number;
}) {
  const [mounted] = useState(() => performance.now());
  const [style] = useState(() =>
    delay(Math.max(0, start + at + CROSSED_MS + TRACE_MS - mounted)),
  );
  const { x, y, width, height } = frame;
  return (
    <g className="measures" style={style}>
      <rect x={x} y={y} width={width} height={height} className="fill-paper stroke-ink" />
      <image href={src} x={x + 1} y={y + 1} width={width - 2} height={height - 2} />
    </g>
  );
}
