/**
 * The replay's clock: where the playhead stands and whether it moves.
 *
 * Progress runs from 0 (the first star on the sheet) to 1 (the latest
 * reading). 1 is the finished drawing, and a sheet that was never played
 * stands there, so the page always opens on the whole drawing. Pure: the
 * frame loop advances it, the controls seek it, and both read it back.
 */

export type Clock = { progress: number; playing: boolean };

/** The finished drawing, at rest. */
export const FINISHED: Clock = { progress: 1, playing: false };

export const SPEEDS = [0.5, 1, 2] as const;
export type Speed = (typeof SPEEDS)[number];

/** One sweep of the whole sheet at 1×, whatever span the sheet covers. */
export const SWEEP_MS = 12_000;

const clamp01 = (t: number) => (t < 0 ? 0 : t > 1 ? 1 : t);

export function advance(clock: Clock, dtMs: number, speed: Speed): Clock {
  if (!clock.playing) return clock;
  const progress = clock.progress + (dtMs * speed) / SWEEP_MS;
  return progress >= 1 ? FINISHED : { progress, playing: true };
}

/** Play from where the playhead stands, or from the start once finished. */
export function play(clock: Clock): Clock {
  return { progress: clock.progress >= 1 ? 0 : clock.progress, playing: true };
}

export function pause(clock: Clock): Clock {
  return { ...clock, playing: false };
}

/** Seeking takes the playhead in hand, so the replay stops where it is put. */
export function seek(progress: number): Clock {
  return { progress: clamp01(progress), playing: false };
}

const MONTH_MS = 30.4375 * 86_400_000;

/**
 * The progress a scrubber key moves to, over a sheet that spans `spanMs`: an
 * arrow is a month, a page is a year, and Home and End are the two ends.
 * Null for any other key, so the caller leaves it to the browser.
 */
export function keyStep(key: string, progress: number, spanMs: number): number | null {
  const month = spanMs > 0 ? MONTH_MS / spanMs : 1;
  const step: Record<string, number> = {
    ArrowRight: month,
    ArrowUp: month,
    ArrowLeft: -month,
    ArrowDown: -month,
    PageUp: 12 * month,
    PageDown: -12 * month,
  };
  if (key === "Home") return 0;
  if (key === "End") return 1;
  return key in step ? clamp01(progress + step[key]) : null;
}
