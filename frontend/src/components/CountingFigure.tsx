import { useEffect } from "react";
import {
  animate,
  motion,
  useMotionValue,
  useReducedMotion,
  useTransform,
} from "motion/react";

import { DURATION, EASE_DRAW } from "@/lib/motion";

/**
 * A figure that counts to a new reading.
 *
 * The motion value is seeded with the value it already has, so the first paint
 * is the finished number: the count only runs between two real readings, as
 * when a repository joins a comparison and the scale grows, or a live read
 * lands on a different total than the build did. No frame is ever empty.
 * Reduced motion sets the new figure at once.
 *
 * `format` must be a stable function (declared at module level), because it
 * letters every frame of the count.
 */
export function CountingFigure({
  value,
  format = groupThousands,
  svg = false,
}: {
  value: number;
  format?: (value: number) => string;
  /** Letter inside an SVG `<text>` rather than in HTML. */
  svg?: boolean;
}) {
  const mv = useMotionValue(value);
  const display = useTransform(mv, format);
  const reduceMotion = useReducedMotion();

  useEffect(() => {
    if (reduceMotion || mv.get() === value) {
      mv.set(value);
      return;
    }
    const controls = animate(mv, value, {
      duration: DURATION.draw,
      ease: EASE_DRAW,
    });
    return () => controls.stop();
  }, [value, mv, reduceMotion]);

  return svg ? <motion.tspan>{display}</motion.tspan> : <motion.span>{display}</motion.span>;
}

function groupThousands(value: number): string {
  return Math.round(value).toLocaleString("en-US");
}
