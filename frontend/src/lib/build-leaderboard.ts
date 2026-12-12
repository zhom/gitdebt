import { boardUrl, DEFAULT_QUERY, parseBoard, PER_PAGE, type Board, type View } from "./leaderboard.ts";
import { staticCatalogRequired } from "./build-catalog.ts";
import { staticApiBase } from "./static-api-base.ts";

const ATTEMPTS = 6;

/**
 * One board, read at build time so its first page is in the page's HTML.
 *
 * Retries transient failures (5xx, 429, network) with backoff up to about
 * half a minute, because a full build reads the API thousands of times and can
 * meet its rate limit. Then it returns `null`, and a production build
 * (`STATIC_CATALOG_REQUIRED=1`) fails rather than publish a page with no board.
 */
export async function loadBuildBoard(view: View, perPage = PER_PAGE): Promise<Board | null> {
  const url = boardUrl(staticApiBase(), { ...DEFAULT_QUERY, view }, perPage);
  const board = await fetchBoard(url, view);
  if (!board && staticCatalogRequired()) {
    throw new Error(`leaderboard unavailable at build time: ${url}`);
  }
  return board;
}

async function fetchBoard(url: string, view: View): Promise<Board | null> {
  for (let attempt = 0; attempt < ATTEMPTS; attempt += 1) {
    try {
      const response = await fetch(url, {
        headers: { accept: "application/json" },
        signal: AbortSignal.timeout(20_000),
      });
      if (response.ok) return parseBoard(await response.json(), view);
      if (response.status < 500 && response.status !== 429) return null;
    } catch {}
    if (attempt < ATTEMPTS - 1) {
      await new Promise((resolve) => setTimeout(resolve, 1_000 * 2 ** attempt));
    }
  }
  return null;
}
