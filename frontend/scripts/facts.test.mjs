import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { FAQ, KEY_FACTS, RATE_LIMITS } from "../src/data/facts.ts";

const ROOT = path.resolve(import.meta.dirname, "../..");
const read = (file) => fs.readFileSync(path.join(ROOT, file), "utf8");

test("the README states the key facts in the site's words", () => {
  const readme = read("README.md");
  for (const fact of KEY_FACTS) {
    assert.ok(readme.includes(`| ${fact.term} | ${fact.text} |`), fact.term);
  }
});

test("the published limits are the ones the API enforces", () => {
  const api = read("backend/src/api.rs");
  const perWindow = (name) => {
    const rule = new RegExp(`per_second\\("${name}", (\\d+), (\\d+)\\)`).exec(api);
    assert.ok(rule, `api.rs has no ${name} limiter`);
    return Number(rule[1]) * 10 + Number(rule[2]);
  };
  assert.deepEqual(
    RATE_LIMITS.map((entry) => entry.limit),
    [perWindow("analyze"), perWindow("images"), perWindow("mcp")],
  );
  const docs = read("frontend/src/content/docs/api.md");
  for (const { limit } of RATE_LIMITS) assert.ok(docs.includes(` ${limit} `), String(limit));
});

test("the home page answers 8 to 15 questions", () => {
  assert.ok(FAQ.length >= 8 && FAQ.length <= 15, String(FAQ.length));
  assert.equal(new Set(FAQ.map((item) => item.question)).size, FAQ.length);
});
