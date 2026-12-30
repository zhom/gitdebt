import type { UserAnalyze, UserStats } from "@/components/LiveUserProfile";
import { retryDelay, waitForStartSlot } from "@/lib/build-pace";
import { staticApiBase } from "@/lib/static-api-base";

export type BuildProfileSnapshot = {
  analyze: UserAnalyze | null;
  stats: UserStats | null;
  notFound: boolean;
  error: string | null;
};

/**
 * One shared profile snapshot per login per Astro build.
 *
 * The HTML page and the Markdown representation are separate routes rendering
 * the same account, so without this they would each pay for their own
 * `analyze` + `stats.json` pair. Memoizing here means adding the Markdown
 * surface costs the build nothing.
 *
 * A profile that the API has never read answers 404 and is published without
 * figures, out of the index. Any other failure is tried again, because one slow
 * answer would take a whole organization out of search results until the next
 * build. When every attempt fails, the page renders without live figures rather
 * than failing the build.
 */
const ATTEMPTS = 4;
const TIMEOUT_MS = 20_000;
// For the whole build: an API outage must not stretch it past its time limit.
let retriesLeft = 200;

const snapshots = new Map<string, Promise<BuildProfileSnapshot>>();

type Read<T> = { data: T | null; status: number; error: string | null };

async function read<T>(path: string): Promise<Read<T>> {
  let last: Read<T> = { data: null, status: 0, error: null };
  let wait = 0;
  for (let attempt = 0; attempt < ATTEMPTS; attempt += 1) {
    if (attempt > 0) {
      if (retriesLeft <= 0) return last;
      retriesLeft -= 1;
      await new Promise((resolve) => setTimeout(resolve, wait));
    }
    await waitForStartSlot();
    try {
      const response = await fetch(`${staticApiBase()}${path}`, {
        headers: { accept: "application/json" },
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
      const { status } = response;
      if (response.ok) return { data: (await response.json()) as T, status, error: null };
      last = { data: null, status, error: `backend returned ${status}` };
      if (status < 500 && status !== 429) return last;
      wait = retryDelay(response, attempt);
    } catch (thrown) {
      const error = thrown instanceof Error ? thrown.message : String(thrown);
      last = { data: null, status: 0, error };
      wait = 1_000;
    }
  }
  return last;
}

async function fetchOne(login: string): Promise<BuildProfileSnapshot> {
  const analyze = await read<UserAnalyze>(`/api/users/${login}/analyze?enqueue=0`);
  if (analyze.status === 404) {
    return { analyze: null, stats: null, notFound: true, error: null };
  }
  if (!analyze.data) {
    console.warn(`Profile snapshot unavailable for ${login}: ${analyze.error}`);
    return { analyze: null, stats: null, notFound: false, error: analyze.error };
  }
  // Code signals come from the Postgres-only profile aggregate. A miss is
  // never fatal: the star report still renders without it.
  const stats = await read<UserStats>(`/api/users/${login}/stats.json`);
  return { analyze: analyze.data, stats: stats.data, notFound: false, error: null };
}

export function loadBuildProfileSnapshot(
  login: string,
): Promise<BuildProfileSnapshot> {
  const key = login.trim();
  let snapshot = snapshots.get(key);
  if (!snapshot) {
    snapshot = fetchOne(key);
    snapshots.set(key, snapshot);
  }
  return snapshot;
}
