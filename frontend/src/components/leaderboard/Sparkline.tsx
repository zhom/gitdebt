import { polylineLength, sparkPoints } from "@/lib/leaderboard";

/**
 * Thirty days of stars as one trace, scaled to the row's own peak: it shows
 * shape, and the figures beside it show size.
 *
 * The box is drawn 1:1 (its viewBox is its pixel size), so the stroke keeps
 * its true weight and the dash that inks it in is measured in the same space
 * the length was summed in. A new series is a new drawing: the path is keyed
 * by its geometry, so changing the data draws it again.
 */
export function Sparkline({
  spark,
  width = 112,
  height = 24,
  delay = 0,
}: {
  spark: number[];
  width?: number;
  height?: number;
  delay?: number;
}) {
  const points = sparkPoints(spark, width, height);
  if (points.length < 2) return null;
  const d = `M${points.map(([x, y]) => `${x} ${y}`).join("L")}`;
  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      aria-hidden="true"
      focusable="false"
      className="block overflow-visible"
    >
      <path
        key={d}
        d={d}
        fill="none"
        stroke="var(--ink-2)"
        strokeWidth="1"
        strokeLinejoin="round"
        strokeLinecap="round"
        className="inks-in"
        style={{
          ["--draw-length" as string]: String(polylineLength(points)),
          ["--draw-delay" as string]: `${delay}ms`,
        }}
      />
    </svg>
  );
}
