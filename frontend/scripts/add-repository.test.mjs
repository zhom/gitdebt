import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { field, parseSlug, replyFor, withEntry } from "../../.github/scripts/add-repository.mjs";

test("a repository is read from what people paste", () => {
  for (const value of [
    "owner/repo.js",
    " https://github.com/owner/repo.js ",
    "github.com/owner/repo.js/",
    "https://github.com/owner/repo.js.git",
  ]) {
    assert.equal(parseSlug(value), "owner/repo.js", value);
  }
});

test("nothing but owner/repo comes out of a stranger's issue", () => {
  for (const value of [
    "",
    "owner",
    "owner/..",
    "-owner/repo",
    "owner/repo; rm -rf /",
    "owner/$(id)",
    "owner/repo\nother/repo",
    "https://evil.example/owner/repo",
    "owner/repo)](https://evil.example",
    "<img src=x>/repo",
  ]) {
    assert.equal(parseSlug(value), null, value);
  }
});

test("a form answer ends at the next heading", () => {
  const body = "### Repository\r\n\r\nowner/repo\r\n\r\n### Other\r\n\r\ntext";
  assert.equal(field(body, "Repository"), "owner/repo");
  assert.equal(field(body, "Missing"), "");
  assert.equal(field(null, "Repository"), "");
});

test("the reply shows the block and then gives the same block to copy", () => {
  const reply = replyFor("owner/repo");
  assert.equal(reply.split("/contributors/you/tile.svg").length - 1, 6);
  assert.equal(reply.split('<details name="gitdebt" open>').length - 1, 2);
  assert.ok(reply.includes("https://github.com/owner/repo/edit/HEAD/README.md"));
});

test("the list stays sorted and holds a repository once", () => {
  const list = readFileSync(new URL("../../COMMUNITY.md", import.meta.url), "utf8");
  const one = withEntry(list, "zeta/last");
  const two = withEntry(one, "Alpha/first");
  assert.ok(two.indexOf("Alpha/first") < two.indexOf("zeta/last"));
  assert.ok(two.startsWith(list.split("\n")[0]));
  assert.equal(withEntry(two, "alpha/FIRST"), null);
});
