import assert from "node:assert/strict";
import test from "node:test";

import { changedPages, isDataPage, sitemapPages } from "./indexnow.mjs";

const page = (path) => `https://gitdebt.com${path}`;

test("a sitemap gives each page and its date", () => {
  const xml = `<urlset>
  <url>
    <loc>${page("/guides/a")}</loc>
    <lastmod>2026-12-01</lastmod>
  </url>
  <url><loc>${page("/about")}</loc><changefreq>monthly</changefreq></url>
</urlset>`;
  assert.deepEqual(
    [...sitemapPages(xml)],
    [
      [page("/guides/a"), "2026-12-01"],
      [page("/about"), ""],
    ],
  );
});

test("reports and profiles are data pages, the site's own pages are not", () => {
  assert.equal(isDataPage(page("/facebook/react")), true);
  assert.equal(isDataPage(page("/facebook")), true);
  for (const path of ["/", "/about", "/blog/bus-factor", "/compare/editors"]) {
    assert.equal(isDataPage(page(path)), false, path);
  }
  assert.equal(isDataPage(page("/vs/a/b/c/d")), false);
});

test("new pages and edited pages are sent, refreshed data is not", () => {
  const before = new Map([
    [page("/about"), ""],
    [page("/guides/a"), "2026-12-01"],
    [page("/guides/b"), "2026-12-01"],
    [page("/facebook/react"), "2026-12-01"],
  ]);
  const after = new Map([
    [page("/about"), ""],
    [page("/guides/a"), "2026-12-02"],
    [page("/guides/b"), "2026-12-01"],
    [page("/facebook/react"), "2026-12-02"],
    [page("/denoland/deno"), "2026-12-02"],
  ]);
  assert.deepEqual(changedPages(before, after), [
    page("/guides/a"),
    page("/denoland/deno"),
  ]);
});
