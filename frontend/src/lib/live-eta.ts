import { useEffect, useState } from "react";

/**
 * Seconds left of a measured wait, ticking down between progress frames.
 * `resetKey` restarts the count when the work it measures changes.
 */
export function useLiveCountdown(
  etaSeconds: number | undefined,
  resetKey: string,
): number | undefined {
  const [remaining, setRemaining] = useState<number | undefined>(etaSeconds);

  useEffect(() => {
    if (etaSeconds === undefined) {
      setRemaining(undefined);
      return;
    }
    const deadline = Date.now() + Math.max(0, etaSeconds) * 1_000;
    const update = () => {
      setRemaining(Math.max(0, Math.ceil((deadline - Date.now()) / 1_000)));
    };
    update();
    const timer = window.setInterval(update, 1_000);
    return () => window.clearInterval(timer);
  }, [etaSeconds, resetKey]);

  return remaining;
}
