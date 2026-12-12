import { useEffect, useRef } from "react";

import { setTextNode } from "@/components/ChartFrame";
import { Button, buttonVariants } from "@/components/ui/button";
import { Segmented } from "@/components/ui/controls";
import { SPEEDS, type Speed } from "@/lib/replay-clock";

import { Scrubber } from "./Scrubber";
import type { Replay } from "./useReplay";

const speedOptions = (disabled: boolean) =>
  SPEEDS.map((speed) => ({
    value: String(speed) as `${Speed}`,
    label: `${speed}×`,
    disabled,
  }));

const toSpeed = (value: `${Speed}`): Speed =>
  SPEEDS.find((speed) => String(speed) === value) ?? 1;

/**
 * The replay's controls, under the drawing they drive: play or pause, the
 * station the playhead stands on, the scrubber, and the pace.
 *
 * The station is lettered as the drawing letters a measured value and is
 * rewritten by the frame loop, never by a render. Under reduced motion only
 * the station and the scrubber remain, because a replay that resolves
 * instantly is the finished drawing already on the sheet. `download` is the
 * same race as a GIF file, offered as a plain link; it stays under reduced
 * motion, because saving a file plays nothing here.
 */
export function ReplayControls({
  replay,
  spanMs,
  station,
  scrubLabel,
  download,
}: {
  replay: Replay;
  spanMs: number;
  /** The playhead's position as the sheet states it: a date, or an age. */
  station: (progress: number) => string;
  scrubLabel: string;
  download?: string;
}) {
  const readoutRef = useRef<HTMLSpanElement>(null);
  const { subscribe } = replay;
  useEffect(
    () => subscribe(({ progress }) => setTextNode(readoutRef.current, station(progress))),
    [subscribe, station],
  );

  // Two groups that wrap as wholes: on a phone the button and the station
  // share one line and the scrubber and the pace the next.
  return (
    <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
      <div className="flex items-center gap-4">
        {!replay.reduced && (
          <Button
            variant="quiet"
            onClick={replay.toggle}
            disabled={!replay.ready}
            className="w-[6.5rem]"
          >
            {replay.playing ? "Pause" : replay.finished ? "Replay" : "Play"}
          </Button>
        )}
        <span
          ref={readoutRef}
          aria-hidden="true"
          className="min-w-[6.5rem] font-draft text-[1.125rem] leading-none text-ink tabular-nums"
        >
          {station(replay.progress())}
        </span>
      </div>
      <div className="flex min-w-[15rem] flex-1 items-center gap-4">
        <Scrubber
          replay={replay}
          spanMs={spanMs}
          valueText={station}
          label={scrubLabel}
          className="flex-1"
        />
        {!replay.reduced && (
          <Segmented
            role="radiogroup"
            aria-label="Replay speed"
            value={String(replay.speed) as `${Speed}`}
            options={speedOptions(!replay.ready)}
            onValueChange={(value) => replay.setSpeed(toSpeed(value))}
            itemClassName="min-h-11 px-2.5"
          />
        )}
      </div>
      {download && (
        <a href={download} download className={buttonVariants({ variant: "link" })}>
          Download GIF
        </a>
      )}
    </div>
  );
}
