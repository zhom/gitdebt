/**
 * The Worker in front of the static site.
 *
 * It answers every request with the built file, and `_redirects`, `_headers`
 * and `404.html` keep their meaning. `readers.ts` picks the Markdown copy for a
 * client that asks for it, and writes the closest pages into the 404 page.
 * `terminal.ts` plays the robot to a terminal that asks for its page. A
 * crawler's or an AI agent's page read is reported to Micaforge after the
 * response.
 */
import { agentHit, reportAgentHit } from "./agents.ts";
import { type Assets, forReader } from "./readers.ts";
import { isTerminal, playRobot, ROBOT_PAGE } from "./terminal.ts";

type Env = {
  ASSETS: Assets;
  /** Secret. When it is not set, no agent read is reported. */
  MICAFORGE_INGEST_KEY?: string;
};

type Context = { waitUntil(promise: Promise<unknown>): void };

/**
 * The asset layer moves `/route.html` and `/route/` to `/route` with a 307. The
 * short address is the canonical one for good, so search engines get a 308.
 * `_redirects` has no 307, so every 307 comes from the asset layer.
 */
function permanentMove(response: Response): Response {
  if (response.status !== 307) return response;
  return new Response(null, { status: 308, headers: response.headers });
}

export default {
  async fetch(request: Request, env: Env, context: Context): Promise<Response> {
    const startedAt = Date.now();
    if (new URL(request.url).pathname === ROBOT_PAGE && isTerminal(request)) {
      const film = await playRobot(request, env.ASSETS);
      if (film) return film;
    }
    const file = permanentMove(await env.ASSETS.fetch(request));
    const response = await forReader(request, file, env.ASSETS);
    if (env.MICAFORGE_INGEST_KEY) {
      const hit = agentHit(request, response, startedAt, Date.now());
      if (hit) context.waitUntil(reportAgentHit(hit, env.MICAFORGE_INGEST_KEY));
    }
    return response;
  },
};
