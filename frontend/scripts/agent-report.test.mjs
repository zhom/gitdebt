import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import test from "node:test";

import worker from "../worker/index.ts";
import {
  agentHit,
  isAgent,
  MICAFORGE_SITE_ID,
  signature,
} from "../worker/agents.ts";

const CLAUDE =
  "Mozilla/5.0 (compatible; ClaudeBot/1.0; +claudebot@anthropic.com)";
const CHROME =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/143.0.0.0 Safari/537.36";

function request(userAgent, url = "https://gitdebt.com/blog?ref=x") {
  return new Request(url, {
    headers: { "user-agent": userAgent, "cf-connecting-ip": "192.0.2.7" },
  });
}

function page() {
  return new Response("<h1>Blog</h1>", {
    headers: { "content-type": "text/html; charset=utf-8" },
  });
}

test("a crawler is an agent and a browser is not", () => {
  assert.equal(isAgent(CLAUDE), true);
  assert.equal(isAgent("chatgpt-user/1.0"), true);
  assert.equal(isAgent(CHROME), false);
  assert.equal(isAgent(""), false);
});

test("a hit states the page, the answer and the time", () => {
  assert.deepEqual(agentHit(request(CLAUDE), page(), 1_000, 1_012), {
    timestamp: "1970-01-01T00:00:01.012Z",
    user_agent: CLAUDE,
    method: "GET",
    hostname: "gitdebt.com",
    pathname: "/blog",
    querystring: "ref=x",
    status: 200,
    duration_ms: 12,
    content_type: "text/html",
    ip: "192.0.2.7",
  });
  assert.equal(agentHit(request(CHROME), page(), 0, 1), null);
});

test("the signature is the HMAC of the time and the exact body", async () => {
  const expected = createHmac("sha256", "key").update('7.{"a":1}').digest("hex");
  assert.equal(await signature("key", 7, '{"a":1}'), `t=7,v1=${expected}`);
});

/** Runs the Worker once and returns the answer and the reports it sent. */
async function run(userAgent, { key, reportStatus = 202 } = {}) {
  const reports = [];
  const pending = [];
  const realFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    reports.push({ url, init });
    if (reportStatus === null) throw new TypeError("network");
    return new Response(null, { status: reportStatus });
  };
  try {
    const response = await worker.fetch(
      request(userAgent),
      { ASSETS: { fetch: async () => page() }, MICAFORGE_INGEST_KEY: key },
      { waitUntil: (promise) => pending.push(promise) },
    );
    await Promise.all(pending);
    return { response, reports };
  } finally {
    globalThis.fetch = realFetch;
  }
}

test("the Worker serves the file and reports an agent once", async () => {
  const { response, reports } = await run(CLAUDE, { key: "key" });
  assert.equal(await response.text(), "<h1>Blog</h1>");
  assert.equal(reports.length, 1);
  assert.equal(reports[0].url, "https://api.micaforge.com/api/log/edge");
  const body = JSON.parse(reports[0].init.body);
  assert.equal(body.site_id, MICAFORGE_SITE_ID);
  assert.equal(body.agent_events[0].pathname, "/blog");
});

test("a person, or a site without a key, sends no report", async () => {
  assert.equal((await run(CHROME, { key: "key" })).reports.length, 0);
  assert.equal((await run(CLAUDE)).reports.length, 0);
});

test("a move to the short address is permanent", async () => {
  const headers = { location: "/about" };
  const answer = (status) =>
    worker.fetch(
      request(CHROME),
      { ASSETS: { fetch: async () => new Response(null, { status, headers }) } },
      { waitUntil: () => {} },
    );
  const moved = await answer(307);
  assert.equal(moved.status, 308);
  assert.equal(moved.headers.get("location"), "/about");
  assert.equal((await answer(302)).status, 302);
});

test("a failed report does not change the page", async (context) => {
  context.mock.method(console, "warn", () => {});
  for (const reportStatus of [500, null]) {
    const { response } = await run(CLAUDE, { key: "key", reportStatus });
    assert.equal(response.status, 200);
  }
});
