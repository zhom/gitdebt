import assert from "node:assert/strict";
import test from "node:test";

import { filmParts, isTerminal, playRobot } from "../worker/terminal.ts";

const ask = (agent, accept = "*/*", method = "GET") =>
  new Request("https://gitdebt.com/robot", {
    method,
    headers: { "user-agent": agent, accept },
  });

const film = { height: 2, views: ["a\nb", "c\nd"], cuts: [[0, 1], [1, 1], [0, 0]] };

test("only a terminal that takes anything gets the film", () => {
  assert.ok(isTerminal(ask("curl/8.7.1")));
  assert.ok(isTerminal(ask("Wget/1.25.0")));
  assert.ok(!isTerminal(ask("curl/8.7.1", "text/html")));
  assert.ok(!isTerminal(ask("curl/8.7.1", "text/markdown")));
  assert.ok(!isTerminal(ask("curl/8.7.1", "*/*", "HEAD")));
  assert.ok(!isTerminal(ask("Mozilla/5.0 (Macintosh)")));
});

test("each view is drawn over the one before it", () => {
  const parts = [...filmParts(film, "https://gitdebt.com")].map(([text]) => text);
  assert.equal(parts[0], "\n\x1b[2Ka\n\x1b[2Kb\n");
  assert.equal(parts[1], "\x1b[2A\x1b[2Kc\n\x1b[2Kd\n");
  assert.match(parts.at(-1), /https:\/\/gitdebt\.com/);
});

test("the film is sent and ends, and a missing one leaves the page to answer", async () => {
  const assets = (status) => ({
    fetch: async (request) => {
      assert.equal(new URL(request.url).pathname, "/robot/terminal.json");
      return new Response(JSON.stringify(film), { status });
    },
  });
  const played = await playRobot(ask("curl/8.7.1"), assets(200));
  assert.equal(played.headers.get("content-type"), "text/plain; charset=utf-8");
  assert.match(await played.text(), /star history of any GitHub repository/);
  assert.equal(await playRobot(ask("curl/8.7.1"), assets(404)), null);
});
