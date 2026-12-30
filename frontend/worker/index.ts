/**
 * The Worker in front of the static site.
 *
 * It answers every request with the built file, and `_redirects`, `_headers`
 * and `404.html` keep their meaning. It adds one thing: a crawler's or an AI
 * agent's page read is reported to Micaforge after the response. It never
 * renders, rewrites or decides a route.
 */
import { agentHit, reportAgentHit } from "./agents.ts";

type Env = {
  ASSETS: { fetch(request: Request): Promise<Response> };
  /** Secret. When it is not set, no agent read is reported. */
  MICAFORGE_INGEST_KEY?: string;
};

type Context = { waitUntil(promise: Promise<unknown>): void };

export default {
  async fetch(request: Request, env: Env, context: Context): Promise<Response> {
    const startedAt = Date.now();
    const response = await env.ASSETS.fetch(request);
    if (env.MICAFORGE_INGEST_KEY) {
      const hit = agentHit(request, response, startedAt, Date.now());
      if (hit) context.waitUntil(reportAgentHit(hit, env.MICAFORGE_INGEST_KEY));
    }
    return response;
  },
};
