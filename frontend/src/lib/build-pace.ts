/** The pace of the build's reads from the public analyze routes. */

let scheduleTail = Promise.resolve();
let nextStartAt = 0;

function requestIntervalMs(): number {
  const configured = Number(import.meta.env.STATIC_ANALYZE_INTERVAL_MS);
  if (Number.isFinite(configured) && configured >= 0) {
    return Math.min(5_000, Math.floor(configured));
  }
  // The public analyze budget is 40 requests in each 10-second window for one
  // address (`analyze_limiter` in `backend/src/api.rs`). A production build
  // comes from one address, so pacing its snapshots prevents hundreds of
  // parallel pages from baking 429 responses into permanent HTML. The rest of
  // the window is for the build's catalog and leaderboard reads.
  return import.meta.env.STATIC_CATALOG_REQUIRED === "1" ? 300 : 0;
}

/** Waits for this request's turn. Repository and profile reads share one line. */
export async function waitForStartSlot() {
  const previous = scheduleTail;
  let release!: () => void;
  scheduleTail = new Promise<void>((resolve) => {
    release = resolve;
  });
  await previous;
  const wait = Math.max(0, nextStartAt - Date.now());
  if (wait > 0) {
    await new Promise((resolve) => setTimeout(resolve, wait));
  }
  nextStartAt = Date.now() + requestIntervalMs();
  release();
}

/** How long to wait before the next attempt: what the API asks for, or longer each time. */
export function retryDelay(response: Response, attempt: number): number {
  const retryAfter = Number(response.headers.get("retry-after"));
  if (Number.isFinite(retryAfter) && retryAfter > 0) {
    return Math.min(30_000, retryAfter * 1_000);
  }
  return Math.min(8_000, 500 * 2 ** attempt);
}
