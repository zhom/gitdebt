import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { BLOG_TOPICS, blogTopicId } from "../src/lib/blog-topics.ts";
import { buildRelatedIndex } from "../src/lib/related.ts";
import { reportHref, reportLink } from "../src/lib/repo-links.ts";

test("a rare shared topic outranks a common one", () => {
  const related = buildRelatedIndex([
    { slug: "a/db", topics: ["database", "vector"] },
    { slug: "b/db", topics: ["database"] },
    { slug: "c/db", topics: ["database"] },
    { slug: "d/vector", topics: ["vector"] },
    { slug: "e/none", topics: [] },
    { slug: "f/none", topics: [] },
  ]);
  assert.equal(related("a/db", 4)[0], "d/vector");
  assert.ok(!related("a/db", 4).includes("a/db"));
});

test("every entry can be reached from its neighbours", () => {
  const catalog = Array.from({ length: 40 }, (_, i) => ({ slug: `o/${i}`, topics: [] }));
  const related = buildRelatedIndex(catalog);
  const reached = new Set(catalog.flatMap(({ slug }) => related(slug, 8)));
  assert.equal(reached.size, catalog.length);
  for (const { slug } of catalog) assert.equal(related(slug, 8).length, 8, slug);
});

test("an unknown entry and a catalog of one have nothing related", () => {
  const related = buildRelatedIndex([{ slug: "a/b", topics: ["x"] }]);
  assert.deepEqual(related("a/b"), []);
  assert.deepEqual(related("c/d"), []);
});

test("a repository without a page opens in the live report", () => {
  assert.equal(reportHref("a/b"), "/a/b");
  assert.equal(reportHref("a/b", ["c/d"]), "/a/b");
  assert.deepEqual(reportLink("a/b", ["a/b"]), { href: "/report?repo=a/b", rel: "nofollow" });
});

test("every blog topic holds articles", () => {
  const slugs = fs
    .readdirSync(new URL("../src/content/blog/", import.meta.url))
    .filter((file) => file.endsWith(".md"))
    .map((file) => file.replace(/\.md$/, ""));
  for (const topic of BLOG_TOPICS) {
    const count = slugs.filter((slug) => blogTopicId(slug) === topic.id).length;
    assert.ok(count >= 4, `${topic.id}: ${count} articles`);
  }
  assert.equal(blogTopicId("star-history-alternative"), "star-history");
  assert.equal(blogTopicId("react-vs-vue-github-stars"), "compare");
});
