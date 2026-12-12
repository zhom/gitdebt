import { useLayoutEffect, useRef, type RefObject } from "react";

/**
 * The board's two movements: a row travels to its new place, and a figure
 * counts to its new value. Both start from a finished state the markup
 * already shows, and both are skipped under reduced motion, so the board
 * simply reads its new values.
 */

const MOVE_MS = 420;
const COUNT_MS = 380;
const EASE = "cubic-bezier(0.65, 0, 0.35, 1)";

function reducedMotion(): boolean {
  return (
    typeof window === "undefined" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/**
 * FLIP over the keyed children of `list`: after each commit, a row whose key
 * was on the previous commit is translated from where it stood back to where
 * it now stands. Transform only, so nothing reflows while it moves. A row new
 * to the list is simply there.
 *
 * Positions are `offsetTop` within the list, so scrolling between two commits
 * moves nothing.
 */
export function useFlip(list: RefObject<HTMLElement | null>, keys: string[]) {
  const tops = useRef(new Map<string, number>());
  const signature = keys.join("\n");
  useLayoutEffect(() => {
    const root = list.current;
    if (!root) return;
    const rows = Array.from(root.querySelectorAll<HTMLElement>("[data-flip-key]"));
    const previous = tops.current;
    const next = new Map<string, number>();
    const animate = previous.size > 0 && !reducedMotion();
    for (const row of rows) {
      const key = row.dataset.flipKey ?? "";
      const top = row.offsetTop;
      next.set(key, top);
      const from = previous.get(key);
      if (!animate || from === undefined || from === top) continue;
      row.animate(
        [{ transform: `translateY(${from - top}px)` }, { transform: "none" }],
        { duration: MOVE_MS, easing: EASE },
      );
    }
    tops.current = next;
  }, [list, signature]);
}

/**
 * A figure that counts from its last shown value to `value`.
 *
 * React owns the text node and always renders the final string, so the first
 * paint, a screen reader and a stalled script all read the true value. The
 * count rewrites that same node's text frame by frame and ends on exactly what
 * React rendered.
 */
export function useCountTo(value: number, format: (n: number) => string) {
  const ref = useRef<HTMLSpanElement>(null);
  const shown = useRef(value);
  useLayoutEffect(() => {
    const node = ref.current?.firstChild;
    const from = shown.current;
    shown.current = value;
    if (!node || node.nodeType !== Node.TEXT_NODE || from === value || reducedMotion()) {
      return;
    }
    const text = node as Text;
    const start = performance.now();
    let frame = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / COUNT_MS);
      const eased = 1 - (1 - t) ** 3;
      text.nodeValue = format(Math.round(from + (value - from) * eased));
      if (t < 1) frame = requestAnimationFrame(tick);
    };
    text.nodeValue = format(from);
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      text.nodeValue = format(value);
    };
  }, [value, format]);
  return ref;
}
