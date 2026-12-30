import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, test } from "node:test";
import {
  auditSeo,
  pruneNoindexSitemapUrls,
} from "./audit-seo.mjs";

const temporaryDirectories = [];
const SITE = "https://example.com";

afterEach(() => {
  for (const directory of temporaryDirectories.splice(0)) {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

function fixture() {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "gitdebt-seo-"));
  temporaryDirectories.push(directory);
  return directory;
}

function write(directory, relative, contents) {
  const filePath = path.join(directory, relative);
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, contents);
}

function page({
  route,
  title,
  description,
  robots = "index,follow",
  imageAlt = "Chart",
}) {
  const canonical = `${SITE}${route === "/" ? "/" : route}`;
  return `<!doctype html>
<html lang="en">
  <head>
    <title>${title}</title>
    <meta name="description" content="${description}">
    <meta name="robots" content="${robots}">
    <link rel="canonical" href="${canonical}">
    <link rel="apple-touch-icon" href="/apple-touch-icon.png">
    <meta property="og:type" content="website">
    <meta property="og:title" content="${title}">
    <meta property="og:description" content="${description}">
    <meta property="og:url" content="${canonical}">
    <meta property="og:image" content="${SITE}/og.png">
    <meta name="twitter:card" content="summary_large_image">
    <meta name="twitter:title" content="${title}">
    <meta name="twitter:description" content="${description}">
    <meta name="twitter:image" content="${SITE}/og.png">
    <script type="application/ld+json">{"@context":"https://schema.org"}</script>
  </head>
  <body><h1>${title}</h1><img src="/chart.svg" alt="${imageAlt}"></body>
</html>`;
}

function sitemaps(directory, routes) {
  write(
    directory,
    "robots.txt",
    `User-agent: *\nAllow: /\nSitemap: ${SITE}/sitemap-index.xml\n`,
  );
  write(
    directory,
    "sitemap-index.xml",
    `<?xml version="1.0"?><sitemapindex><sitemap><loc>${SITE}/sitemaps/pages.xml</loc></sitemap></sitemapindex>`,
  );
  write(
    directory,
    "sitemaps/pages.xml",
    `<?xml version="1.0"?><urlset>${routes
      .map((route) => `<url><loc>${SITE}${route}</loc></url>`)
      .join("")}</urlset>`,
  );
}

test("accepts a healthy static site with a nested sitemap index", () => {
  const directory = fixture();
  write(
    directory,
    "index.html",
    page({
      route: "/",
      title: "Home",
      description: "GitHub repository analytics",
    }),
  );
  write(
    directory,
    "about/index.html",
    page({
      route: "/about",
      title: "About",
      description: "About this repository analytics project",
    }),
  );
  sitemaps(directory, ["/", "/about"]);

  const result = auditSeo({ distDir: directory, site: SITE });
  assert.deepEqual(result.errors, []);
  assert.equal(result.pages, 2);
  assert.equal(result.sitemapUrls, 2);
});

test("rejects noindex URLs listed in the sitemap", () => {
  const directory = fixture();
  write(
    directory,
    "report/index.html",
    page({
      route: "/report",
      title: "Report",
      description: "A live report that should not be indexed",
      robots: "noindex,follow",
    }),
  );
  sitemaps(directory, ["/report"]);

  const result = auditSeo({ distDir: directory, site: SITE });
  assert.ok(
    result.errors.includes("Sitemap URL is noindex: /report"),
    result.errors.join("\n"),
  );
});

test("rejects indexable pages omitted from the sitemap", () => {
  const directory = fixture();
  write(
    directory,
    "index.html",
    page({
      route: "/",
      title: "Home",
      description: "GitHub repository analytics",
    }),
  );
  write(
    directory,
    "repo/index.html",
    page({
      route: "/repo",
      title: "Repository",
      description: "Repository analytics and star history",
    }),
  );
  sitemaps(directory, ["/"]);

  const result = auditSeo({ distDir: directory, site: SITE });
  assert.ok(
    result.errors.includes("Indexable pages outside the sitemap: /repo"),
    result.errors.join("\n"),
  );
});

test("prunes noindex URLs before running the strict audit", () => {
  const directory = fixture();
  write(
    directory,
    "index.html",
    page({
      route: "/",
      title: "Home",
      description: "GitHub repository analytics",
    }),
  );
  write(
    directory,
    "report/index.html",
    page({
      route: "/report",
      title: "Report",
      description: "A live report that should not be indexed",
      robots: "noindex,follow",
    }),
  );
  sitemaps(directory, ["/", "/report"]);

  const pruned = pruneNoindexSitemapUrls({
    distDir: directory,
    site: SITE,
  });
  const result = auditSeo({ distDir: directory, site: SITE });

  assert.equal(pruned.pruned, 1);
  assert.deepEqual(result.errors, []);
  assert.equal(result.sitemapUrls, 1);
  assert.doesNotMatch(
    fs.readFileSync(path.join(directory, "sitemaps/pages.xml"), "utf8"),
    /\/report/,
  );
});

test("detects duplicate metadata and missing image alternatives", () => {
  const directory = fixture();
  const first = page({
    route: "/first",
    title: "Duplicate",
    description: "The same description",
  });
  const second = page({
    route: "/second",
    title: "Duplicate",
    description: "The same description",
  }).replace('alt="Chart"', "");
  write(directory, "first/index.html", first);
  write(directory, "second/index.html", second);
  sitemaps(directory, ["/first", "/second"]);

  const result = auditSeo({ distDir: directory, site: SITE });
  assert.ok(result.errors.some((error) => error.startsWith("Duplicate title:")));
  assert.ok(
    result.errors.some((error) =>
      error.startsWith("Duplicate meta description:"),
    ),
  );
  assert.ok(result.errors.includes("/second: image missing alt"));
});

test("a canonical alias names its original and must be noindex", () => {
  const directory = fixture();
  write(
    directory,
    "index.html",
    page({ route: "/", title: "Home", description: "GitHub repository analytics" }),
  );
  const alias = (robots) =>
    page({
      route: "/",
      title: "Home, in a post",
      description: "GitHub repository analytics inside a post",
      robots,
    });
  write(directory, "in-tweet.html", alias("noindex,follow"));
  sitemaps(directory, ["/"]);
  assert.deepEqual(auditSeo({ distDir: directory, site: SITE }).errors, []);

  write(directory, "in-tweet.html", alias("index,follow"));
  const { errors } = auditSeo({ distDir: directory, site: SITE });
  assert.ok(
    errors.includes("/in-tweet: a canonical alias must be noindex"),
    errors.join("\n"),
  );
});

test("a link to a page the build did not emit is an error", () => {
  const directory = fixture();
  const home = page({ route: "/", title: "Home", description: "Home page" }).replace(
    "</body>",
    `<a href="/about">a</a><a href="/about.md">b</a><a href="/chart.svg">c</a>
     <a href="/vs/a/b/c/d?x=1#y">d</a><a href="https://other.example/gone">e</a></body>`,
  );
  write(directory, "index.html", home);
  write(directory, "chart.svg", "<svg/>");
  write(directory, "about.html", page({ route: "/about", title: "About", description: "About page" }));
  sitemaps(directory, ["/", "/about"]);
  const { errors } = auditSeo({ distDir: directory, site: SITE });
  assert.deepEqual(errors, ["/: links to missing pages: /vs/a/b/c/d"]);
});

test("an article's dead link is a warning", () => {
  const directory = fixture();
  write(
    directory,
    "blog/post.html",
    page({ route: "/blog/post", title: "Post", description: "A post" }).replace(
      "</body>",
      '<a href="/openai/codex">x</a></body>',
    ),
  );
  sitemaps(directory, ["/blog/post"]);
  const { errors, warnings } = auditSeo({ distDir: directory, site: SITE });
  assert.deepEqual(errors, []);
  assert.deepEqual(warnings, ["/blog/post: links to missing pages: /openai/codex"]);
});
