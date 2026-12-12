/**
 * One requestAnimationFrame loop for one drawing.
 *
 * Everything that moves on a sheet (the playhead, a morph, a label settling
 * into its slot) is stepped by this one loop, so a sheet never runs two
 * timers that disagree about the time. The loop runs only while its step asks
 * for another frame, and it holds still while the drawing is off screen or the
 * tab is hidden: nothing is drawn that nobody can see, and the time spent away
 * is not counted, so a replay resumes where the reader left it.
 */

export type FrameLoop = {
  /** Ask for frames until the step returns false. */
  start(): void;
  dispose(): void;
};

/** The longest step one frame may take, so a stalled frame never jumps. */
const MAX_FRAME_MS = 50;

export function createFrameLoop(
  target: Element,
  step: (dtMs: number) => boolean,
): FrameLoop {
  let frame = 0;
  let last = -1;
  let wanted = false;
  let onscreen = true;
  let visible = document.visibilityState !== "hidden";

  const halt = () => {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    last = -1;
  };

  const schedule = () => {
    if (frame) return;
    if (!wanted || !onscreen || !visible) {
      last = -1;
      return;
    }
    frame = requestAnimationFrame(tick);
  };

  function tick(now: number) {
    frame = 0;
    const dt = last < 0 ? 0 : Math.min(MAX_FRAME_MS, now - last);
    last = now;
    wanted = step(dt);
    schedule();
  }

  const observer =
    typeof IntersectionObserver === "function"
      ? new IntersectionObserver((entries) => {
          onscreen = entries[entries.length - 1]?.isIntersecting ?? true;
          if (onscreen) schedule();
          else halt();
        })
      : null;
  observer?.observe(target);

  const onVisibility = () => {
    visible = document.visibilityState !== "hidden";
    if (visible) schedule();
    else halt();
  };
  document.addEventListener("visibilitychange", onVisibility);

  return {
    start() {
      wanted = true;
      schedule();
    },
    dispose() {
      halt();
      wanted = false;
      observer?.disconnect();
      document.removeEventListener("visibilitychange", onVisibility);
    },
  };
}
