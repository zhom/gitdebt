import { CAPTION, FIELD, PROSE_LINK } from "@/components/style-tokens";
import type { StarMoment } from "@/lib/star-insights";
import { cn } from "@/lib/utils";

const DAY: Intl.DateTimeFormatOptions = {
  month: "short",
  day: "numeric",
  year: "numeric",
  timeZone: "UTC",
};

const count = (n: number) => Math.round(n).toLocaleString("en-US");

/**
 * The stories behind the spikes, as text: each one marked on the chart is
 * listed here with its day, its title as a link, and what followed it. The
 * title is the story's own words and is only ever text.
 */
export function StarMoments({ moments }: { moments: StarMoment[] }) {
  if (moments.length === 0) return null;
  return (
    <div>
      <p className={FIELD}>On Hacker News</p>
      <ul className="mt-2.5 space-y-2">
        {moments.map((moment) => (
          <li key={moment.url} className="text-[0.8125rem] leading-[1.5] text-ink-2 [text-wrap:pretty]">
            <span className="mr-2 font-mono tabular-nums text-ink-3">
              {new Date(`${moment.postedOn}T00:00:00Z`).toLocaleDateString("en-US", DAY)}
            </span>
            <a href={moment.url} rel="noopener noreferrer" className={cn(PROSE_LINK, "text-ink")}>
              {moment.title}
            </a>
            <span className={cn(CAPTION, "ml-2 whitespace-nowrap")}>
              {count(moment.points)} points · +{count(moment.starsGained)} stars in 3 days
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
