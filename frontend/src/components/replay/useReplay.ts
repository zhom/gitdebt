import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type RefObject,
} from "react";

import { createFrameLoop, type FrameLoop } from "@/lib/frame-loop";
import {
  FINISHED,
  advance,
  pause,
  play,
  seek,
  type Clock,
  type Speed,
} from "@/lib/replay-clock";

/**
 * A replay of a time-series drawing, and the one frame loop that draws it.
 *
 * The sheet opens finished (progress 1) and the replay starts only from the
 * reader's action. While it plays, nothing re-renders: every frame calls the
 * sheet's `draw` with the clock, the sheet writes its own geometry straight to
 * the DOM, and the controls subscribe the same way. React state changes only
 * when the replay starts, pauses, finishes or is sought, which is all the
 * controls need to letter themselves.
 *
 * `draw` returns true while the drawing still moves without the clock (a
 * morph, a label settling into its slot), so the same loop carries that motion
 * too and stops when everything is still.
 *
 * Reduced motion keeps the scrubber, which is direct manipulation, and
 * removes play: a replay that resolves instantly is the finished drawing.
 */

export type ReplayFrame = { progress: number; playing: boolean; dtMs: number };

export type Replay = {
  /** The island is live. Until then the controls are drawn disabled, so the
   *  row never shifts the page when they wake. */
  ready: boolean;
  playing: boolean;
  /** The playhead is on the finished drawing. */
  finished: boolean;
  /** The reader has played or sought since this drawing was made. */
  touched: boolean;
  reduced: boolean;
  speed: Speed;
  setSpeed: (speed: Speed) => void;
  toggle: () => void;
  seek: (progress: number) => void;
  /** Back to the finished drawing, stopped. */
  finish: () => void;
  /** The live progress, read outside React. */
  progress: () => number;
  /** Ask for frames: something on the sheet started to move. */
  wake: () => void;
  /** Draw the current frame now, before the browser paints. */
  redraw: () => void;
  subscribe: (listener: (frame: ReplayFrame) => void) => () => void;
};

export function useReplay({
  rootRef,
  draw,
  resetKey,
}: {
  rootRef: RefObject<Element | null>;
  draw: (frame: ReplayFrame) => boolean;
  /** A new drawing: the replay returns to the finished sheet. */
  resetKey: string;
}): Replay {
  const reduced = useReducedMotionPreference();
  const ready = useSyncExternalStore(subscribeNothing, isClient, isServer);
  const [playing, setPlaying] = useState(false);
  const [finished, setFinished] = useState(true);
  const [touchedFor, setTouchedFor] = useState<string | null>(null);
  const touched = touchedFor === resetKey;
  const [speed, setSpeed] = useState<Speed>(1);

  const clock = useRef<Clock>(FINISHED);
  const speedRef = useRef(speed);
  speedRef.current = speed;
  const drawRef = useRef(draw);
  drawRef.current = draw;
  const listeners = useRef(new Set<(frame: ReplayFrame) => void>());
  const loop = useRef<FrameLoop | null>(null);

  const publish = useCallback((next: Clock) => {
    clock.current = next;
    setPlaying(next.playing);
    setFinished(next.progress >= 1);
  }, []);

  const frame = useCallback((dtMs: number) => {
    const before = clock.current;
    const next = advance(before, dtMs, speedRef.current);
    clock.current = next;
    const current = { progress: next.progress, playing: next.playing, dtMs };
    const moving = drawRef.current(current);
    for (const listener of listeners.current) listener(current);
    if (before.playing && !next.playing) publish(next);
    return next.playing || moving;
  }, [publish]);

  useEffect(() => {
    const node = rootRef.current;
    if (!node) return;
    const created = createFrameLoop(node, frame);
    loop.current = created;
    return () => {
      created.dispose();
      loop.current = null;
    };
  }, [rootRef, frame]);

  // A new drawing opens finished. This runs before the sheet's own layout
  // effects, so the sheet never draws the new geometry at the old playhead.
  const previousKey = useRef(resetKey);
  useLayoutEffect(() => {
    if (previousKey.current === resetKey) return;
    previousKey.current = resetKey;
    publish(FINISHED);
  }, [resetKey, publish]);

  const wake = useCallback(() => loop.current?.start(), []);

  return useMemo<Replay>(
    () => ({
      ready,
      playing,
      finished,
      touched,
      reduced,
      speed,
      setSpeed,
      toggle: () => {
        if (reduced) return;
        publish(clock.current.playing ? pause(clock.current) : play(clock.current));
        setTouchedFor(resetKey);
        wake();
      },
      seek: (progress) => {
        publish(seek(progress));
        setTouchedFor(resetKey);
        wake();
      },
      finish: () => publish(FINISHED),
      progress: () => clock.current.progress,
      wake,
      redraw: () => {
        if (frame(0)) wake();
      },
      subscribe: (listener) => {
        listeners.current.add(listener);
        return () => listeners.current.delete(listener);
      },
    }),
    [ready, playing, finished, touched, reduced, speed, publish, wake, frame, resetKey],
  );
}

const subscribeNothing = () => () => {};
const isClient = () => true;
const isServer = () => false;

const REDUCED_MOTION = "(prefers-reduced-motion: reduce)";

/**
 * The reader's motion preference, read so that hydration agrees with the
 * server: the static page is rendered without it, and the client applies it on
 * the render after hydration.
 */
function useReducedMotionPreference(): boolean {
  return useSyncExternalStore(
    (onChange) => {
      const query = window.matchMedia(REDUCED_MOTION);
      query.addEventListener("change", onChange);
      return () => query.removeEventListener("change", onChange);
    },
    () => window.matchMedia(REDUCED_MOTION).matches,
    () => false,
  );
}
