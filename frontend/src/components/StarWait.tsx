import { useLiveCountdown } from "@/lib/live-eta";
import { Robot } from "@/components/Robot";
import { starWait, type StarWork } from "@/lib/star-wait";

/**
 * The place the chart will be drawn, while its star history is read.
 *
 * It holds the chart's own height, so the drawing lands in place without
 * moving anything below it, and it says only what is known: one state line,
 * and a second line only when there is a queue position worth stating or a
 * measured time left. The robot reads while the reader waits. When the history
 * arrives the trace inks in here.
 */
export function StarWait({ work, height }: { work: StarWork | null; height: number }) {
  const remaining = useLiveCountdown(
    work?.eta_seconds,
    `${work?.phase ?? ""}:${work?.queue_position ?? ""}`,
  );
  const { state, detail } = starWait(work, remaining);

  return (
    <div
      role="status"
      className="flex flex-col justify-center gap-1.5 px-1"
      style={{ minHeight: height }}
    >
      <Robot mood="reading" className="mb-5 w-24" />
      <p className="max-w-[48ch] text-[0.9375rem] leading-[1.5] text-ink [text-wrap:pretty]">
        {state}
      </p>
      <p className="min-h-[1.25rem] text-[0.8125rem] leading-[1.5] text-ink-3">{detail}</p>
    </div>
  );
}
