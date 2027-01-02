import assert from "node:assert/strict";
import { test } from "node:test";
import { forReader } from "../worker/readers.ts";
import { SUMMARY_SLOT, subjectPage } from "../worker/subject.ts";

/** The parts of the built 404 page that the Worker changes. */
const PAGE = `<html><head><title>Page not found · gitdebt</title>
<meta name="description" content="We couldn't find that">
<link rel="canonical" href="https://gitdebt.com/404">
<link rel="alternate" type="text/markdown" href="https://api.test/api/md/404" title="Markdown representation">
<meta name="robots" content="noindex,follow">
<meta property="og:title" content="Page not found · gitdebt">
<meta property="og:description" content="We couldn't find that">
<meta property="og:url" content="https://gitdebt.com/404">
<meta property="og:image" content="https://api.test/api/og.png">
<meta property="og:image:url" content="https://api.test/api/og.png">
<meta name="twitter:title" content="Page not found · gitdebt">
<meta name="twitter:image" content="https://api.test/api/og.png">
<meta name="gitdebt-agent-markdown" content="https://api.test/api/md/{owner}/{repo}">
</head><body><astro-island client="only">${SUMMARY_SLOT}</astro-island>
<noscript data-missing><h1>Page not found</h1><p>needs JavaScript</p></noscript>
<div id="closest-pages"></div></body></html>`;

const day = (back) => new Date(Date.UTC(2027, 0, 2 - back)).toISOString();
const MOLT = {
  repo: "yushui2022/moltskin-browser",
  total_stars: 3386,
  created_at: "2026-06-01T00:00:00Z",
  description: 'A browser for <agents> & "people"',
  history: [
    { date: day(200), stars: 10 },
    { date: day(31), stars: 3000 },
    { date: day(0), stars: 3386 },
  ],
};

const read = async (path, answer, { status = 200, method = "GET", headers = {}, sent = {} } = {}) => {
  const asked = [];
  const ask = async (url) => {
    asked.push(url);
    if (answer instanceof Error) throw answer;
    return new Response(JSON.stringify(answer), { status, headers: sent });
  };
  const page = new Response(PAGE, { status: 404, headers: { "content-type": "text/html", etag: "x" } });
  const request = new Request(`https://gitdebt.com${path}`, { method, headers });
  const response = await subjectPage(request, page, ask);
  return { response, body: await response.text(), asked };
};

test("a repository without a page states its figures in the HTML", async () => {
  const { response, body, asked } = await read("/Yushui2022/moltskin-browser", MOLT);
  assert.deepEqual(asked, ["https://api.test/api/repos/yushui2022/moltskin-browser/analyze"]);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("etag"), null);
  assert.match(body, /<h1[^>]*>yushui2022\/moltskin-browser<\/h1>/);
  assert.match(body, /<dt[^>]*>Stars<\/dt><dd[^>]*>3,386<\/dd>/);
  assert.match(body, /<dt[^>]*>Last 30 days<\/dt><dd[^>]*>\+386<\/dd>/);
  assert.match(body, /href="\/yushui2022\/moltskin-browser\.md"/);
  assert.match(body, /href="https:\/\/api\.test\/api\/repos\/yushui2022\/moltskin-browser\/stars\.json"/);
  assert.match(body, /A browser for &lt;agents&gt; &amp; &quot;people&quot;/);
  assert.doesNotMatch(body, /Page not found|needs JavaScript|agents>/);
});

test("a link preview gets the repository's title, text and image", async () => {
  const { body } = await read("/yushui2022/moltskin-browser", MOLT);
  const content = (name) => new RegExp(`="${name}" content="([^"]*)"`).exec(body)?.[1];
  const title = "yushui2022/moltskin-browser: star history &amp; stats · gitdebt";
  assert.ok(body.includes(`<title>${title}</title>`));
  assert.equal(content("og:title"), title);
  assert.match(content("og:description"), /3,386 GitHub stars, \+386 in the last 30 days/);
  assert.equal(content("og:url"), "https://gitdebt.com/yushui2022/moltskin-browser");
  for (const name of ["og:image", "og:image:url", "twitter:image"]) {
    assert.equal(content(name), "https://api.test/api/repos/yushui2022/moltskin-browser/og.png");
  }
  assert.match(body, /rel="canonical" href="https:\/\/gitdebt\.com\/yushui2022\/moltskin-browser"/);
  assert.match(body, /href="https:\/\/api\.test\/api\/md\/yushui2022\/moltskin-browser"/);
  // Only built pages are in the sitemap.
  assert.equal(content("robots"), "noindex,follow");
});

test("a login without a page states its figures too", async () => {
  const { response, body } = await read("/zhom", { login: "zhom", total_stars: 1234, repos_included: 7 });
  assert.equal(response.status, 200);
  assert.match(body, /1,234 GitHub stars across 7 public repositories/);
});

test("a name that GitHub does not show stays a 404 and says so", async () => {
  for (const [answer, status] of [
    [{ not_found: true, total_stars: null, history: [] }, 200],
    [{ error: "repo not found" }, 404],
  ]) {
    const { response, body } = await read("/nobody/nothing", answer, { status });
    assert.equal(response.status, 404);
    assert.match(body, /GitHub has no public repository named nobody\/nothing/);
    assert.match(body, /href="https:\/\/gitdebt\.com\/404"/);
  }
});

test("a read that is not done is a 202 and states no figure", async () => {
  const { response, body } = await read(
    "/new/repo",
    { total_stars: null, pending: true, history: [] },
    { status: 202, sent: { "retry-after": "30" } },
  );
  assert.equal(response.status, 202);
  assert.equal(response.headers.get("retry-after"), "30");
  assert.match(body, /gitdebt is reading new\/repo/);
  assert.doesNotMatch(body, /<dt/);
});

test("without an answer, the page is the one that the script completes", async () => {
  for (const [answer, options] of [
    [new Error("timeout"), {}],
    [{ error: "busy" }, { status: 503 }],
  ]) {
    const { response, body } = await read("/new/repo", answer, options);
    assert.equal(response.status, 404);
    assert.equal(body, PAGE);
  }
});

test("a wrong address asks the API nothing", async () => {
  const assets = { fetch: async () => new Response('{"pages":[]}', { status: 200 }) };
  for (const path of ["/blog/nothing", "/docs/api/x", "/vs/a/b/c/d"]) {
    const request = new Request(`https://gitdebt.com${path}`, { headers: { accept: "text/html" } });
    const page = new Response(PAGE, { status: 404, headers: { "content-type": "text/html" } });
    const response = await forReader(request, page, assets);
    assert.equal(response.status, 404, path);
  }
  const { asked } = await read("/blog/nothing", MOLT);
  assert.deepEqual(asked, []);
});

test("a HEAD request gets the same status without a body", async () => {
  const { response, body } = await read("/yushui2022/moltskin-browser", MOLT, { method: "HEAD" });
  assert.equal(response.status, 200);
  assert.equal(body, "");
});
