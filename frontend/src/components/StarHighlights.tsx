import { CAPTION, FIELD } from "@/components/style-tokens";
import type { StarHighlight } from "@/lib/star-insights";
import { cn } from "@/lib/utils";

/**
 * The few facts worth a glance beside the chart, as fields on the drawing: a
 * label, the figure, and what the figure is of. `starHighlights` decides what
 * is stated; this only letters it.
 */
export function StarHighlights({ items }: { items: StarHighlight[] }) {
  if (items.length === 0) return null;
  return (
    <dl className="grid grid-cols-2 gap-x-8 gap-y-5 sm:grid-cols-3 lg:grid-cols-4">
      {items.map((item) => (
        <div key={item.label} className="min-w-0">
          <dt className={FIELD}>{item.label}</dt>
          <dd className="mt-2 font-draft text-[1.25rem] leading-none tabular-nums text-ink">
            {item.value}
          </dd>
          <dd className={cn(CAPTION, "mt-1.5")}>{item.note}</dd>
        </div>
      ))}
    </dl>
  );
}
