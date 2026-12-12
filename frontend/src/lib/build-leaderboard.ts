import { boardUrl, DEFAULT_QUERY, parseBoard, PER_PAGE, type Board, type View } from "./leaderboard.ts";
import { staticApiBase } from "./static-api-base.ts";

/**
 * One board, read at build time so its first page is in the page's HTML.
 *
 * Retries transient failures (5xx, 429, network) a few times, then returns
 * `null`: a page renders its own "unavailable" state rather than failing the
 * build over a board.
 */
export async function loadBuildBoard(view: View, perPage = PER_PAGE): Promise<Board | null> {
  const url = boardUrl(staticApiBase(), { ...DEFAULT_QUERY, view }, perPage);
  for (let attempt = 0; attempt < 3; attempt += 1) {
    try {
      const response = await fetch(url, {
        headers: { accept: "application/json" },
        signal: AbortSignal.timeout(20_000),
      });
      if (response.ok) return parseBoard(await response.json(), view);
      if (response.status < 500 && response.status !== 429) return null;
    } catch {}
    if (attempt < 2) {
      await new Promise((resolve) => setTimeout(resolve, 500 * 2 ** attempt));
    }
  }
  return null;
}
