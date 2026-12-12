import assert from "node:assert/strict";
import { test } from "node:test";

import {
  RACE_PARAMS,
  appendParams,
  raceGifUrl,
  stateParams,
  withFormat,
} from "../src/lib/embed-url.ts";

const API = "https://api.gitdebt.com";
const OVERLAY = `/api/chart.svg?repos=${encodeURIComponent("a/b,c/d")}`;

test("an asset changes format and keeps its query", () => {
  assert.equal(withFormat(OVERLAY, "gif"), "/api/chart.gif?repos=a%2Fb%2Cc%2Fd");
  assert.equal(withFormat("/api/repos/o/r/chart.svg", "png"), "/api/repos/o/r/chart.png");
});

test("a parameter is set once, replacing any value it had", () => {
  assert.equal(appendParams("/x?log=1", ["log=0", "type=timeline"]), "/x?log=0&type=timeline");
  assert.equal(appendParams("/x", []), "/x");
});

test("only a well-formed range reaches the URL", () => {
  assert.deepEqual(stateParams({ type: "date", log: true, from: "2025-01-01", to: "2025-13" }), [
    "type=date",
    "log=1",
    "from=2025-01-01",
  ]);
  assert.deepEqual(stateParams(undefined), []);
});

test("the race GIF carries the overlay's repositories and every option on the sheet", () => {
  const url = new URL(
    raceGifUrl(API, OVERLAY, { type: "timeline", log: true, from: "2024-01-01", to: "2025-06-30" }),
  );
  assert.equal(url.origin + url.pathname, `${API}/api/chart.gif`);
  assert.deepEqual(Object.fromEntries(url.searchParams), {
    repos: "a/b,c/d",
    type: "timeline",
    log: "1",
    from: "2024-01-01",
    to: "2025-06-30",
    motion: "race",
    download: "1",
  });
  // The race is asked for by name, the way the README snippet asks for it,
  // and nothing about attribution rides an image URL.
  assert.deepEqual(RACE_PARAMS, ["motion=race"]);
  assert.equal(url.searchParams.has("ref"), false);
});
