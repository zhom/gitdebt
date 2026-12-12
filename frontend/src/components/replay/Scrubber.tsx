import { useEffect, useRef } from "react";

import { keyStep } from "@/lib/replay-clock";
import { cn } from "@/lib/utils";

import type { Replay } from "./useReplay";

/**
 * The scrubber: the sheet's time span drawn as a dimension line, inked up to
 * the playhead, with the playhead as a red station on it.
 *
 * It is a slider in the accessibility tree and from the keyboard (an arrow is
 * a month, a page is a year, Home and End are the two ends), and a drag
 * surface for a pointer. While the replay plays, the loop moves the ink and the
 * station by transform and nothing re-renders.
 */
export function Scrubber({
  replay,
  spanMs,
  valueText,
  label,
  className,
}: {
  replay: Replay;
  /** The time the whole span covers, so a key steps a calendar month. */
  spanMs: number;
  valueText: (progress: number) => string;
  label: string;
  className?: string;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  const inkRef = useRef<HTMLSpanElement>(null);
  const stationRef = useRef<HTMLSpanElement>(null);
  const box = useRef<DOMRect | null>(null);
  const progress = replay.progress();

  const { subscribe } = replay;
  useEffect(() => {
    let text = "";
    return subscribe(({ progress: p }) => {
      if (inkRef.current) inkRef.current.style.transform = `scaleX(${p})`;
      if (stationRef.current) stationRef.current.style.transform = `translateX(${p * 100}%)`;
      const next = valueText(p);
      if (next === text || !rootRef.current) return;
      text = next;
      rootRef.current.setAttribute("aria-valuenow", String(Math.round(p * 100)));
      rootRef.current.setAttribute("aria-valuetext", next);
    });
  }, [subscribe, valueText]);

  const seekTo = (clientX: number) => {
    const rect = box.current;
    if (!rect || rect.width === 0) return;
    replay.seek((clientX - rect.left) / rect.width);
  };

  return (
    <div
      ref={rootRef}
      role="slider"
      tabIndex={replay.ready ? 0 : -1}
      aria-label={label}
      aria-disabled={replay.ready ? undefined : true}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(progress * 100)}
      aria-valuetext={valueText(progress)}
      className={cn(
        "relative h-11 min-w-0 touch-pan-y outline-none select-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-signal",
        replay.ready ? "cursor-pointer" : "opacity-40",
        className,
      )}
      onPointerDown={(event) => {
        if (!replay.ready || event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        // Measured once per drag, never inside the frame loop.
        box.current = event.currentTarget.getBoundingClientRect();
        seekTo(event.clientX);
      }}
      onPointerMove={(event) => {
        if (box.current) seekTo(event.clientX);
      }}
      onPointerUp={() => {
        box.current = null;
      }}
      onPointerCancel={() => {
        box.current = null;
      }}
      onKeyDown={(event) => {
        if (!replay.ready) return;
        const next = keyStep(event.key, replay.progress(), spanMs);
        if (next === null) return;
        event.preventDefault();
        replay.seek(next);
      }}
    >
      {/* The span, between its two extension lines. */}
      <span aria-hidden="true" className="absolute inset-x-0 top-1/2 h-px bg-rule-strong" />
      <span aria-hidden="true" className="absolute top-1/2 left-0 -mt-1 h-2.5 w-px bg-rule-strong" />
      <span aria-hidden="true" className="absolute top-1/2 right-0 -mt-1 h-2.5 w-px bg-rule-strong" />
      {/* What the pens have drawn. */}
      <span
        ref={inkRef}
        aria-hidden="true"
        className="absolute inset-x-0 top-1/2 -mt-px h-[2px] origin-left bg-ink"
        style={{ transform: `scaleX(${progress})` }}
      />
      {/* The playhead's station. */}
      <span
        ref={stationRef}
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{ transform: `translateX(${progress * 100}%)` }}
      >
        <span className="absolute top-1/2 left-0 -mt-2 -ml-px h-4 w-[2px] bg-signal" />
      </span>
    </div>
  );
}
