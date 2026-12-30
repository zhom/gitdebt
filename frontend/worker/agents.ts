/**
 * Reports page reads by crawlers and AI agents to Micaforge.
 *
 * Agents do not run the page's visit counter, so the Worker that answers them
 * is the only witness. Only a user agent that names a known agent is sent:
 * people are counted by the page. The API reports its own requests
 * (`backend/src/agent_log.rs`) to the same site.
 *
 * Off unless `MICAFORGE_INGEST_KEY` is set. A failed report never changes the
 * page that was served.
 */

/** Micaforge's site for gitdebt.com. Public: `BaseHead.astro` carries it too. */
export const MICAFORGE_SITE_ID = 51;

const EDGE_ENDPOINT = "https://api.micaforge.com/api/log/edge";

/** Product tokens, matched anywhere in the user agent, in any case. */
const AGENT_TOKENS = [
  "GPTBot",
  "OAI-SearchBot",
  "ChatGPT-User",
  "ClaudeBot",
  "Claude-User",
  "Claude-SearchBot",
  "Claude-Code",
  "anthropic-ai",
  "PerplexityBot",
  "Perplexity-User",
  "Googlebot",
  "GoogleOther",
  "Google-CloudVertexBot",
  "Google-InspectionTool",
  "bingbot",
  "BingPreview",
  "meta-externalagent",
  "meta-externalfetcher",
  "FacebookBot",
  "facebookexternalhit",
  "Applebot",
  "Amazonbot",
  "Bytespider",
  "CCBot",
  "cohere-training-data-crawler",
  "MistralAI-User",
  "DuckAssistBot",
  "AI2Bot",
  "Diffbot",
  "FirecrawlAgent",
  "SemrushBot",
  "AhrefsBot",
  "Baiduspider",
  "DuckDuckBot",
  "YandexBot",
  "Twitterbot",
  "LinkedInBot",
  "Discordbot",
  "TelegramBot",
  "Slackbot",
].map((token) => token.toLowerCase());

export type AgentHit = {
  timestamp: string;
  user_agent: string;
  method: string;
  hostname: string;
  pathname: string;
  querystring: string;
  status: number;
  duration_ms: number;
  content_type: string;
  ip?: string;
};

export function isAgent(userAgent: string): boolean {
  const lower = userAgent.toLowerCase();
  return AGENT_TOKENS.some((token) => lower.includes(token));
}

/** The report of one request, or null when no known agent made it. */
export function agentHit(
  request: Request,
  response: Response,
  startedAt: number,
  now: number,
): AgentHit | null {
  const userAgent = request.headers.get("user-agent") ?? "";
  if (!isAgent(userAgent)) return null;
  const url = new URL(request.url);
  const ip = request.headers.get("cf-connecting-ip");
  return {
    timestamp: new Date(now).toISOString(),
    user_agent: userAgent,
    method: request.method,
    hostname: url.hostname,
    pathname: url.pathname,
    querystring: url.search.slice(1),
    status: response.status,
    duration_ms: Math.max(0, now - startedAt),
    content_type:
      response.headers.get("content-type")?.split(";")[0]?.trim() ?? "",
    ...(ip ? { ip } : {}),
  };
}

/** `t=<unix seconds>,v1=<hex HMAC-SHA256 of "<t>.<body>">` */
export async function signature(
  key: string,
  seconds: number,
  body: string,
): Promise<string> {
  const encoder = new TextEncoder();
  const hmac = await crypto.subtle.importKey(
    "raw",
    encoder.encode(key),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const mac = await crypto.subtle.sign(
    "HMAC",
    hmac,
    encoder.encode(`${seconds}.${body}`),
  );
  const hex = Array.from(new Uint8Array(mac), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
  return `t=${seconds},v1=${hex}`;
}

export async function reportAgentHit(hit: AgentHit, key: string): Promise<void> {
  const body = JSON.stringify({
    site_id: MICAFORGE_SITE_ID,
    agent_events: [hit],
  });
  try {
    const response = await fetch(EDGE_ENDPOINT, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "user-agent": "gitdebt-site/1",
        "x-micaforge-signature": await signature(
          key,
          Math.floor(Date.now() / 1_000),
          body,
        ),
      },
      body,
      signal: AbortSignal.timeout(5_000),
    });
    if (!response.ok) {
      console.warn(`agent report refused: HTTP ${response.status}`);
    }
  } catch (error) {
    console.warn(
      `agent report not sent: ${error instanceof Error ? error.name : "error"}`,
    );
  }
}
