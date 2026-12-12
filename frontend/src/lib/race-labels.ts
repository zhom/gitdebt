/**
 * The labels at the line ends: placed apart, and moved as a hand moves them.
 *
 * Each series is named at its own line end. Two ends can sit at the same
 * height, so the labels are pushed apart to a fixed pitch in the order of
 * their lines. When one line overtakes another that order flips, and the two
 * labels swap slots: `approach` carries each label to its new slot over a few
 * frames, so a reader sees the overtake as the two names change places.
 */

/**
 * Push labels apart so no two are closer than `pitch`, in the order of their
 * desired heights, then hold them between `top` and `bottom`. Ties keep the
 * caller's order, so the same inputs always place the same way.
 */
export function spreadLabels(
  desired: readonly { key: string; y: number }[],
  top: number,
  bottom: number,
  pitch: number,
): Map<string, number> {
  const placed = desired
    .map((item, order) => ({ key: item.key, y: item.y, order }))
    .sort((a, b) => a.y - b.y || a.order - b.order);
  for (let i = 0; i < placed.length; i += 1) {
    const floor = i === 0 ? top : placed[i - 1].y + pitch;
    placed[i].y = Math.max(placed[i].y, floor);
  }
  for (let i = placed.length - 1; i >= 0; i -= 1) {
    const ceiling = i === placed.length - 1 ? bottom : placed[i + 1].y - pitch;
    placed[i].y = Math.min(placed[i].y, ceiling);
  }
  return new Map(placed.map((item) => [item.key, Math.round(item.y * 100) / 100]));
}

/**
 * One frame of a label travelling to its slot: an exponential approach with
 * time constant `tau`, exact for any frame length, and never past the target.
 * Within a twentieth of a pixel it lands exactly.
 */
export function approach(
  current: number,
  target: number,
  dtMs: number,
  tauMs: number,
): number {
  if (tauMs <= 0) return target;
  const next = target + (current - target) * Math.exp(-dtMs / tauMs);
  return Math.abs(next - target) < 0.05 ? target : next;
}
