import { useEffect, useRef, useState } from "react";

import { FIELD } from "@/components/style-tokens";
import { Button } from "@/components/ui/button";
import { FULL_VIEW, viewUrl, withChartView, type ChartView } from "@/lib/chart-range";

/**
 * Take the chart away: a link to this exact view, the drawing as PNG or SVG,
 * and the readings as CSV or JSON. Every file is the API's own rendering of
 * the view on screen, so what is saved is what was read.
 */

type Asset = {
  label: string;
  description: string;
  url: (view: ChartView) => string;
  file: string;
};

function assets(apiBase: string, repo: string): Asset[] {
  const base = `${apiBase}/api/repos/${repo}`;
  const name = repo.replace("/", "-");
  // The exports take a window and nothing else: scale and axis are the
  // drawing's, not the data's.
  const range = (view: ChartView): ChartView => ({ ...FULL_VIEW, from: view.from, to: view.to, rebase: view.rebase });
  return [
    {
      label: "PNG",
      description: "the chart as a PNG image",
      url: (view) => viewUrl(`${base}/chart.png`, view, [["theme", "light"]]),
      file: `${name}-star-history.png`,
    },
    {
      label: "SVG",
      description: "the chart as an SVG image",
      url: (view) => viewUrl(`${base}/chart.svg`, view, [["theme", "light"]]),
      file: `${name}-star-history.svg`,
    },
    {
      label: "CSV",
      description: "the daily readings as CSV",
      url: (view) => viewUrl(`${base}/stars.csv`, range(view)),
      file: `${name}-stars.csv`,
    },
    {
      label: "JSON",
      description: "the daily readings as JSON",
      url: (view) => viewUrl(`${base}/stars.json`, range(view)),
      file: `${name}-stars.json`,
    },
  ];
}

/**
 * Save a cross-origin file under its own name. A `download` attribute is
 * ignored across origins, so the bytes are fetched and handed over as a blob;
 * if that fails the file opens in a new tab instead.
 */
async function save(url: string, file: string) {
  try {
    const response = await fetch(url, { credentials: "omit" });
    if (!response.ok) throw new Error(String(response.status));
    const href = URL.createObjectURL(await response.blob());
    const anchor = document.createElement("a");
    anchor.href = href;
    anchor.download = file;
    anchor.click();
    setTimeout(() => URL.revokeObjectURL(href), 1_000);
  } catch {
    window.open(url, "_blank", "noopener");
  }
}

const ACTION = "min-h-11 text-[0.8125rem]";

export function ChartShare({
  apiBase,
  repo,
  view,
}: {
  apiBase: string;
  repo: string;
  view: ChartView;
}) {
  const [copied, setCopied] = useState(false);
  const [saving, setSaving] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
  }, []);

  async function copyLink() {
    const { origin, pathname, search } = window.location;
    try {
      await navigator.clipboard.writeText(`${origin}${pathname}${withChartView(search, view)}`);
      setCopied(true);
      if (timer.current) clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), 2_000);
    } catch {
      setCopied(false);
    }
  }

  return (
    <div role="group" aria-label="Share and download" className="flex flex-wrap items-center gap-x-5">
      <Button variant="link" className={ACTION} onClick={copyLink}>
        <span aria-live="polite">{copied ? "Link copied" : "Copy link"}</span>
      </Button>
      {/* The downloads wrap as one group, never one format to a line. */}
      <span className="inline-flex items-center gap-x-3.5">
      <span className={FIELD} aria-hidden="true">
        Download
      </span>
      {assets(apiBase, repo).map((asset) => (
        <Button
          key={asset.label}
          variant="link"
          className={ACTION}
          aria-label={`Download ${asset.description}`}
          disabled={saving === asset.label}
          onClick={async () => {
            setSaving(asset.label);
            await save(asset.url(view), asset.file);
            setSaving(null);
          }}
        >
          {asset.label}
        </Button>
      ))}
      </span>
    </div>
  );
}
