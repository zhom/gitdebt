import assert from "node:assert/strict";
import { test } from "node:test";
import { CLOSEST_SLOT, forReader, rank } from "../worker/readers.ts";

const PAGES = [
  { path: "/", title: "GitHub star history", description: "Home" },
  { path: "/blog/bus-factor", title: "Bus factor", description: "Who writes <half>" },
  { path: "/docs", title: "Docs and quickstart", description: "Start" },
  { path: "/docs/api", title: "API reference", description: "Endpoints" },
  { path: "/pricing", title: "Pricing: gitdebt is free", description: "Free" },
];

const FILES = {
  "/docs.md": "# Quickstart",
  "/index.md": "# Star history",
  "/pages.json": JSON.stringify({ pages: PAGES }),
};

const assets = {
  async fetch(request) {
    const body = FILES[new URL(request.url).pathname];
    return new Response(body ?? "missing", {
      status: body ? 200 : 404,
      headers: { "content-type": "text/markdown; charset=utf-8" },
    });
  },
};

const html = (status) =>
  new Response(`<main>${CLOSEST_SLOT}</main>`, {
    status,
    headers: { "content-type": "text/html; charset=utf-8", "x-frame-options": "DENY" },
  });

const read = (path, status, accept = "text/html", method = "GET") =>
  forReader(
    new Request(`https://gitdebt.com${path}`, { method, headers: { accept } }),
    html(status),
    assets,
  );

test("a reader that asks for Markdown gets the page's copy", async () => {
  for (const [path, text] of [
    ["/docs", "# Quickstart"],
    ["/", "# Star history"],
  ]) {
    const response = await read(path, 200, "text/markdown, text/html, */*");
    assert.equal(response.status, 200);
    assert.equal(response.headers.get("content-type"), "text/markdown; charset=utf-8");
    assert.equal(response.headers.get("vary"), "Accept");
    assert.equal(await response.text(), text);
  }
});

test("what the API renders is asked for at its Markdown address", async () => {
  for (const [path, status] of [
    ["/facebook/react", 200],
    ["/new-owner/new-repo", 404],
  ]) {
    const response = await read(path, status, "text/markdown");
    assert.equal(response.status, 302);
    assert.equal(response.headers.get("location"), `${path}.md`);
  }
});

test("a wrong address gets the closest pages in the HTML", async () => {
  const response = await read("/docs/api-reference", 404);
  assert.equal(response.status, 404);
  assert.equal(response.headers.get("x-frame-options"), "DENY");
  const body = await response.text();
  assert.match(body, /<h2[^>]*>Closest pages<\/h2>/);
  assert.ok(body.indexOf('href="/docs/api"') < body.indexOf('href="/docs"'));

  const escaped = await (await read("/blog/the-bus-factor", 404)).text();
  assert.match(escaped, /Who writes &lt;half&gt;/);
});

test("a client that takes no HTML gets the list as Markdown", async () => {
  for (const accept of ["*/*", "application/json", "text/markdown, text/html"]) {
    const response = await read("/blog/the-bus-factor", 404, accept);
    assert.equal(response.status, 404);
    assert.equal(response.headers.get("content-type"), "text/markdown; charset=utf-8");
    assert.match(
      await response.text(),
      /- \[Bus factor\]\(https:\/\/gitdebt\.com\/blog\/bus-factor\.md\): Who writes <half>/,
    );
  }
});

test("a browser, a file and a missing repository pass unchanged", async () => {
  for (const [path, status] of [
    ["/docs", 200],
    ["/new-owner/new-repo", 404],
  ]) {
    const body = await (await read(path, status)).text();
    assert.ok(body.includes(CLOSEST_SLOT), path);
  }
  const file = new Response("text", { headers: { "content-type": "text/plain" } });
  const request = new Request("https://gitdebt.com/llms.txt", {
    headers: { accept: "text/markdown" },
  });
  assert.equal(await forReader(request, file, assets), file);
  assert.equal((await read("/docs", 200, "text/markdown", "POST")).status, 200);
});

test("an address that shares nothing with a page gets no list", async () => {
  assert.deepEqual(rank("/zzz/qqq/xxx", PAGES), []);
  const body = await (await read("/zzz/qqq/xxx", 404)).text();
  assert.ok(body.includes(CLOSEST_SLOT));
});
