import assert from "node:assert/strict";
import { test } from "node:test";

import {
  MAX_COMPARED,
  lookupHref,
  parseLookup,
  suggestRepos,
} from "../src/lib/repo-lookup.ts";

test("one entry opens a report, several open the comparison", () => {
  assert.deepEqual(parseLookup("  "), { kind: "empty" });
  assert.deepEqual(parseLookup("Facebook/React"), { kind: "repo", slug: "facebook/react" });
  assert.deepEqual(parseLookup("https://github.com/jqlang/jq/tree/master/src"), {
    kind: "repo",
    slug: "jqlang/jq",
  });
  assert.deepEqual(parseLookup("facebook/react, vuejs/vue sveltejs/svelte"), {
    kind: "compare",
    slugs: ["facebook/react", "vuejs/vue", "sveltejs/svelte"],
  });
  // A repeated entry is one repository, so it is a report, not a comparison.
  assert.deepEqual(parseLookup("vuejs/vue,https://github.com/vuejs/vue"), {
    kind: "repo",
    slug: "vuejs/vue",
  });
  assert.deepEqual(parseLookup("facebook/react react"), { kind: "invalid", entry: "react" });
  const many = Array.from({ length: 10 }, (_, i) => `o/r${i}`).join(" ");
  const parsed = parseLookup(many);
  assert.equal(parsed.kind, "compare");
  assert.equal(parsed.slugs.length, MAX_COMPARED);
});

test("the lookup goes to the report or to the comparison", () => {
  assert.equal(lookupHref({ kind: "repo", slug: "facebook/react" }), "/facebook/react");
  assert.equal(
    lookupHref({ kind: "compare", slugs: ["facebook/react", "vuejs/vue"] }),
    "/compare?repos=facebook%2Freact%2Cvuejs%2Fvue",
  );
});

test("suggestions rank the closest names first and keep the catalog order", () => {
  const catalog = [
    "facebook/react",
    "vuejs/vue",
    "preactjs/preact",
    "reactjs/react.dev",
    "remix-run/react-router",
    "someone/react",
  ];
  assert.deepEqual(suggestRepos(catalog, "r"), [], "one letter suggests nothing");
  assert.deepEqual(suggestRepos(catalog, "react").slice(0, 3), [
    "facebook/react",
    "someone/react",
    "reactjs/react.dev",
  ]);
  assert.deepEqual(suggestRepos(catalog, "vue"), ["vuejs/vue"]);
  assert.deepEqual(suggestRepos(catalog, "github.com/face"), ["facebook/react"]);
  assert.equal(suggestRepos(catalog, "react", 2).length, 2);
});
