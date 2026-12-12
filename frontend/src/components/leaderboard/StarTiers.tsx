import { CAPTION, DATUM, FIELD, HEADING, MEASURE } from "@/components/style-tokens";
import { formatCompact } from "@/lib/star-insights";
import {
  longDate,
  tierBands,
  type BoardRow,
  type StarTier,
} from "@/lib/leaderboard";
import { cn } from "@/lib/utils";

/** Width of one tier on the drawing, in viewBox units. */
const BAND = 100;
const HEIGHT = 18;
/** Where the last tier's span ends when no row on the board is larger. */
const TOP_OF_SCALE = 1_000_000;

const grouped = new Intl.NumberFormat("en-US");
const tierLabel = (stars: number) => `${formatCompact(stars).toUpperCase()}+`;

/**
 * Where a star count falls inside its tier: the log distance from the tier's
 * threshold to the next one, so a tick halfway along a 10K tier sits near
 * 31,600 stars.
 */
function placeInBand(stars: number, min: number, max: number): number {
  const span = Math.log(max / min);
  if (span <= 0) return 0;
  return Math.min(1, Math.max(0, Math.log(stars / min) / span));
}

/**
 * The star tiers as one scale: each threshold is a tick on the line with the
 * number of GitHub repositories at or above it, and every repository on the
 * board is a tick below the line at its own star count. Tiers are drawn equal
 * width, with a log scale inside each, so the six thresholds always fit.
 */
export function StarTiers({
  tiers,
  checkedAt,
  rows,
}: {
  tiers: StarTier[];
  checkedAt: string;
  rows: Pick<BoardRow, "repo" | "stars">[];
}) {
  const bands = tierBands(tiers, rows);
  if (bands.length === 0) return null;
  const top = Math.max(TOP_OF_SCALE, ...rows.map((row) => row.stars));
  const width = bands.length * BAND;
  const ticks = bands.flatMap((band, index) =>
    band.here.map((row) => ({
      repo: row.repo,
      x: index * BAND + BAND * placeInBand(row.stars, band.minStars, band.maxStars ?? top),
    })),
  );
  const checked = longDate(checkedAt.slice(0, 10));

  return (
    <figure className="min-w-0">
      <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
        <h2 className={HEADING}>Star tiers on GitHub</h2>
        {checked && <p className={CAPTION}>Counted {checked}</p>}
      </div>

      <div className="mt-6" aria-hidden="true">
        <div className="grid" style={{ gridTemplateColumns: `repeat(${bands.length}, minmax(0, 1fr))` }}>
          {bands.map((band) => (
            <span key={band.minStars} className={cn(DATUM, "truncate pl-1.5 text-ink")}>
              {formatCompact(band.repos)}
            </span>
          ))}
        </div>
        <svg
          className="mt-1.5 block w-full overflow-visible"
          height={HEIGHT}
          viewBox={`0 0 ${width} ${HEIGHT}`}
          preserveAspectRatio="none"
          focusable="false"
        >
          <line
            x1="0"
            y1="6"
            x2={width}
            y2="6"
            stroke="var(--ink-3)"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />
          {/* A tick at each threshold, and one closing the scale. */}
          {[...bands.map((_, index) => index * BAND), width].map((x) => (
            <line
              key={x}
              x1={x}
              y1="0"
              x2={x}
              y2="6"
              stroke="var(--ink-3)"
              strokeWidth="1"
              vectorEffect="non-scaling-stroke"
            />
          ))}
          {ticks.map((tick) => (
            <line
              key={tick.repo}
              x1={tick.x}
              y1="8"
              x2={tick.x}
              y2={HEIGHT}
              stroke="var(--ink)"
              strokeWidth="1"
              vectorEffect="non-scaling-stroke"
            />
          ))}
        </svg>
        <div className="mt-1.5 grid" style={{ gridTemplateColumns: `repeat(${bands.length}, minmax(0, 1fr))` }}>
          {bands.map((band) => (
            <span key={band.minStars} className={cn(FIELD, "truncate pl-1.5")}>
              {tierLabel(band.minStars)}
            </span>
          ))}
        </div>
      </div>

      <table className="sr-only">
        <caption>GitHub repositories with at least each star count, and the repositories on this board in each tier</caption>
        <thead>
          <tr>
            <th scope="col">Stars</th>
            <th scope="col">Repositories on GitHub</th>
            <th scope="col">On this board</th>
          </tr>
        </thead>
        <tbody>
          {bands.map((band) => (
            <tr key={band.minStars}>
              <th scope="row">
                {band.maxStars === null
                  ? `${grouped.format(band.minStars)} or more`
                  : `${grouped.format(band.minStars)} to ${grouped.format(band.maxStars - 1)}`}
              </th>
              <td>{grouped.format(band.repos)} with at least {grouped.format(band.minStars)}</td>
              <td>{band.here.length}</td>
            </tr>
          ))}
        </tbody>
      </table>

      <figcaption className={cn(CAPTION, MEASURE, "mt-4")}>
        Figures above the line count GitHub repositories with at least that many
        stars, forks excluded. Each tick below it is a repository on this page.
      </figcaption>
    </figure>
  );
}
