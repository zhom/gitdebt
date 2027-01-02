import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, test } from "node:test";
import { auditPagesRouting } from "./audit-routing.mjs";
import {
  baseRepoSegment,
  hasLiveMarkdown,
  isReservedFirstSegment,
  liveReportRepo,
  markdownHref,
  missingProfileReportTarget,
  missingRepoReportTarget,
  profileLogin,
  RESERVED_FIRST_SEGMENTS,
} from "../src/lib/static-routing.mjs";

const temporaryDirectories = [];

afterEach(() => {
  for (const directory of temporaryDirectories.splice(0)) {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

function fixture() {
  const directory = fs.mkdtempSync(
    path.join(os.tmpdir(), "gitdebt-routing-"),
  );
  temporaryDirectories.push(directory);
  return directory;
}

function write(directory, relative, contents = "") {
  const filePath = path.join(directory, relative);
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, contents);
}

const HEADERS = `/*
  Content-Security-Policy: frame-ancestors 'none'
  X-Frame-Options: DENY

/in-tweet
  ! Content-Security-Policy
  ! X-Frame-Options
  Content-Security-Policy: frame-ancestors 'self' https://x.com https://*.x.com https://twitter.com https://*.twitter.com

/badges
  Cache-Control: public, max-age=0, must-revalidate

/report
  X-Robots-Tag: noindex, follow

/profile
  X-Robots-Tag: noindex, follow

/*.md
  Content-Type: text/markdown; charset=utf-8
  X-Robots-Tag: noindex, follow
`;

const PLAYER_PAGE = `<!doctype html><html lang="en"><head>
<meta name="robots" content="noindex,follow">
<link rel="canonical" href="https://gitdebt.com/">
<meta name="twitter:card" content="player">
<meta name="twitter:image" content="https://api.gitdebt.com/api/og.png">
<meta name="twitter:player" content="https://gitdebt.com/in-tweet">
<meta name="twitter:player:width" content="640">
<meta name="twitter:player:height" content="480">
</head><body></body></html>`;

function validOutput(directory, redirects = null) {
  for (const route of [
    "about",
    "alternatives",
    "badges",
    "blog",
    "bot",
    "compare",
    "docs",
    "fix",
    "glossary",
    "guides",
    "integrations",
    "leaderboard",
    "pricing",
    "privacy",
    "profile",
    "robot",
    "templates",
    "terms",
    "tools",
    "use-cases",
  ]) {
    write(directory, `${route}.html`, "<html></html>");
  }
  write(directory, "in-tweet.html", PLAYER_PAGE);
  write(
    directory,
    "badges.html",
    `<!doctype html><html lang="en"><head>
<title>GitHub README badges · gitdebt</title>
<meta name="description" content="Build accessible GitHub README badges.">
<meta name="robots" content="index,follow">
<link rel="canonical" href="https://gitdebt.com/badges">
<meta property="og:type" content="website">
<meta property="og:image" content="https://api.gitdebt.com/api/og.png">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:image" content="https://api.gitdebt.com/api/og.png">
<meta name="twitter:image:type" content="image/png">
<meta name="twitter:image:width" content="1200">
<meta name="twitter:image:height" content="630">
<script type="application/ld+json">{"@context":"https://schema.org","@type":"CollectionPage"}</script>
</head><body><h1>Badges</h1></body></html>`,
  );
  const noindex =
    '<meta name="robots" content="noindex,follow">';
  write(
    directory,
    "404.html",
    `${noindex}<meta name="gitdebt-route-fallback" content="missing-repo"><meta name="gitdebt-agent-markdown" content="https://api.gitdebt.com/api/md/{owner}/{repo}"><div id="live-summary"></div><noscript data-missing></noscript><div id="closest-pages"></div>`,
  );
  write(directory, "profile.html", noindex);
  write(directory, "report.html", noindex);
  write(directory, "facebook/react.html", "<html></html>");
  write(
    directory,
    "_redirects",
    redirects ??
      `/about/ /about 301
/alternatives/ /alternatives 301
/glossary/ /glossary 301
/templates/ /templates 301
/tools/ /tools 301
/use-cases/ /use-cases 301
/badges/ /badges 301
/blog/ /blog 301
/bot/ /bot 301
/fix/ /fix 301
/compare/ /compare 301
/docs/ /docs 301
/guides/ /guides 301
/integrations/ /integrations 301
/in-tweet/ /in-tweet 301
/leaderboard/ /leaderboard 301
/pricing/ /pricing 301
/report/ /report 301
/robot/ /robot 301
/privacy/ /privacy 301
/profile/ /profile 301
/terms/ /terms 301
/index.md /index.md 200
/docs/api.md /docs/api.md 200
/u/:login/ /:login 301
/u/:login /:login 301
/:first/:second/ /:first/:second 301
/vs/:owner1/:repo1/:owner2/:repo2/ /vs/:owner1/:repo1/:owner2/:repo2 301
/*.md https://api.gitdebt.com/api/md/:splat 302
`,
  );
  write(directory, "_headers", HEADERS);
  write(directory, "index.md", "# gitdebt");
  write(directory, "docs/api.md", "# API reference");
}

test("missing two-segment repo paths fall back to the noindex live report", () => {
  assert.equal(
    missingRepoReportTarget("/Some-Owner/Repo.js"),
    "/some-owner/repo.js",
  );
  assert.equal(
    missingRepoReportTarget("/new-owner/new-repo/"),
    "/new-owner/new-repo",
  );
});

test("only the exact `.md` representation suffix is dropped from a segment", () => {
  assert.equal(baseRepoSegment("tauri-wd.md"), "tauri-wd");
  // `.md` is the only representation the site emits, so no other extension is
  // stripped from a repository that legitimately carries one.
  assert.equal(baseRepoSegment("tauri-wd.json"), "tauri-wd.json");
  assert.equal(baseRepoSegment("tool.js"), "tool.js");
  assert.equal(baseRepoSegment("markdown"), "markdown");
  // A repository really named `.md` keeps its name; only a suffix is dropped.
  assert.equal(baseRepoSegment(".md"), ".md");
});

test("the site's own `.md` representation resolves to the base repository", () => {
  assert.equal(missingRepoReportTarget("/zhom/tauri-wd.md"), "/zhom/tauri-wd");
  assert.equal(
    missingRepoReportTarget("/zhom/tauri-wd.json"),
    "/zhom/tauri-wd.json",
  );
  assert.equal(missingRepoReportTarget("/zhom/.md"), "/zhom/.md");
});

test("the live report reads the same slug the 404 fallback resolves", () => {
  assert.deepEqual(liveReportRepo("/zhom/tauri-wd.md", ""), {
    owner: "zhom",
    repo: "tauri-wd",
  });
  assert.deepEqual(liveReportRepo("/Some-Owner/Repo.js", ""), {
    owner: "some-owner",
    repo: "repo.js",
  });
  assert.deepEqual(liveReportRepo("/new-owner/new-repo/", ""), {
    owner: "new-owner",
    repo: "new-repo",
  });
  // The homepage lookup hands the slug over as a query parameter, which wins.
  assert.deepEqual(liveReportRepo("/report", "?repo=Facebook/React.md"), {
    owner: "facebook",
    repo: "react",
  });
});

test("the live report refuses anything that is not a repository slug", () => {
  for (const [pathname, search] of [
    ["/report", ""],
    ["/only-one-segment", ""],
    ["/one/two/three", ""],
    ["/vs/a", ""],
    ["/owner/..md", ""],
    ["/owner/", ""],
    ["/report", "?repo=vs/anything"],
    ["/report", "?repo=owner/repo/extra"],
  ]) {
    assert.equal(
      liveReportRepo(pathname, search),
      null,
      `${pathname}${search} must not enqueue an analysis`,
    );
  }
  assert.equal(liveReportRepo(undefined, undefined), null);
});

test("application, legal, malformed, and non-repo routes stay on the 404", () => {
  for (const pathname of [
    "/about",
    "/privacy/policy",
    "/profile/zhom",
    "/terms/archive",
    "/compare/frontend-frameworks",
    "/blog/some-article",
    "/guides/some-guide",
    "/u/zhom",
    "/vs/a/b/c/d",
    "/only-one-segment",
    "/one/two/three",
    "/bad%2Frepo/name",
    "/owner/%zz",
  ]) {
    assert.equal(
      missingRepoReportTarget(pathname),
      null,
      `${pathname} must not enter the repo fallback`,
    );
  }
});

test("single missing segments resolve to a root profile report", () => {
  assert.equal(missingProfileReportTarget("/Zhom"), "/zhom");
  assert.equal(missingProfileReportTarget("/some-user/"), "/some-user");
  assert.equal(missingProfileReportTarget("/%7Ahom"), "/zhom");
  // An agent following the site's documented `.md` convention one segment up.
  assert.equal(missingProfileReportTarget("/zhom.md"), "/zhom");
});

test("reserved first segments are never published or resolved as profiles", () => {
  for (const segment of [
    "about",
    "alternatives",
    "glossary",
    "templates",
    "tools",
    "use-cases",
    "research",
    "badges",
    "blog",
    "bot",
    "compare",
    "fix",
    "guides",
    "in-tweet",
    "leaderboard",
    "privacy",
    "profile",
    "report",
    "robot",
    "terms",
    "vs",
    "api",
    "sitemaps",
    "404",
    "u",
    "_astro",
  ]) {
    assert.ok(isReservedFirstSegment(segment), `${segment} must be reserved`);
    assert.equal(profileLogin(segment), null, `${segment} must not be a login`);
    assert.equal(
      missingProfileReportTarget(`/${segment}`),
      null,
      `/${segment} must not open a profile`,
    );
  }
  for (const asset of ["robots.txt", "favicon.ico", "sitemap-index.xml"]) {
    assert.ok(RESERVED_FIRST_SEGMENTS.has(asset));
  }
});

test("malformed, multi-segment, and over-long logins stay on the 404", () => {
  for (const pathname of [
    "/",
    "/owner/repo",
    "/one/two/three",
    "/dot.login",
    "/-leading",
    "/trailing-",
    `/${"a".repeat(40)}`,
    "/%zz",
  ]) {
    assert.equal(
      missingProfileReportTarget(pathname),
      null,
      `${pathname} must not enter the profile fallback`,
    );
  }
});

test("accepts file-format static output with an asset-safe fallback", () => {
  const directory = fixture();
  validOutput(directory);
  assert.deepEqual(auditPagesRouting({ distDir: directory }), []);
});

test("root profiles coexist with repository pages but reserved names do not", () => {
  const directory = fixture();
  validOutput(directory);
  write(directory, "facebook.html", "<html></html>");
  assert.deepEqual(auditPagesRouting({ distDir: directory }), []);

  write(directory, "sitemaps.html", "<html></html>");
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) => error.includes("sitemaps.html")),
    errors.join("\n"),
  );
});

test("requires the legacy /u profile prefix to reach the root in one hop", () => {
  const directory = fixture();
  validOutput(
    directory,
    `/about/ /about 301
/alternatives/ /alternatives 301
/glossary/ /glossary 301
/templates/ /templates 301
/tools/ /tools 301
/use-cases/ /use-cases 301
/badges/ /badges 301
/compare/ /compare 301
/leaderboard/ /leaderboard 301
/report/ /report 301
/robot/ /robot 301
/privacy/ /privacy 301
/profile/ /profile 301
/terms/ /terms 301
/:first/:second/ /:first/:second 301
`,
  );
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) =>
      error.startsWith("Missing legacy profile redirect: /u/:login"),
    ),
    errors.join("\n"),
  );
});

test("rejects a generic two-segment slash rule declared before /u/:login/", () => {
  const directory = fixture();
  validOutput(
    directory,
    `/about/ /about 301
/alternatives/ /alternatives 301
/glossary/ /glossary 301
/templates/ /templates 301
/tools/ /tools 301
/use-cases/ /use-cases 301
/badges/ /badges 301
/compare/ /compare 301
/leaderboard/ /leaderboard 301
/report/ /report 301
/robot/ /robot 301
/privacy/ /privacy 301
/profile/ /profile 301
/terms/ /terms 301
/:first/:second/ /:first/:second 301
/u/:login/ /:login 301
/u/:login /:login 301
`,
  );
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) =>
      error.includes("must be declared before /:first/:second/"),
    ),
    errors.join("\n"),
  );
});

test("rejects redirect loops, directory output, and asset-shadowing fallbacks", () => {
  const directory = fixture();
  validOutput(
    directory,
    `/about/ /about 301
/alternatives/ /alternatives 301
/glossary/ /glossary 301
/templates/ /templates 301
/tools/ /tools 301
/use-cases/ /use-cases 301
/about /about/ 301
/:owner/:repo /report?repo=:owner/:repo 302
`,
  );
  write(directory, "about/index.html", "<html></html>");

  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) => error.includes("Directory-format route")),
    errors.join("\n"),
  );
  assert.ok(
    errors.some((error) => error.includes("shadows generated repository HTML")),
    errors.join("\n"),
  );
  assert.ok(
    errors.some((error) => error.startsWith("Redirect cycle:")),
    errors.join("\n"),
  );
});

test("proves badges slash canonicalization is one-way and exactly one hop", () => {
  const directory = fixture();
  validOutput(directory);
  assert.deepEqual(auditPagesRouting({ distDir: directory }), []);

  validOutput(
    directory,
    `/about/ /about 301
/alternatives/ /alternatives 301
/glossary/ /glossary 301
/templates/ /templates 301
/tools/ /tools 301
/use-cases/ /use-cases 301
/badges/ /badges 301
/badges /badges/ 301
/compare/ /compare 301
/leaderboard/ /leaderboard 301
/report/ /report 301
/robot/ /robot 301
/privacy/ /privacy 301
/profile/ /profile 301
/terms/ /terms 301
`,
  );
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) =>
      error.includes("/badges must resolve to badges.html"),
    ),
    errors.join("\n"),
  );
  assert.ok(
    errors.some((error) => error.includes("exactly one redirect")),
    errors.join("\n"),
  );
});

test("every built Markdown file is served ahead of the splat to the API", () => {
  const directory = fixture();
  validOutput(directory);
  assert.deepEqual(auditPagesRouting({ distDir: directory }), []);

  write(directory, "pricing.md", "# Pricing");
  assert.ok(
    auditPagesRouting({ distDir: directory }).some((error) =>
      error.startsWith("/pricing.md is shadowed by /*.md"),
    ),
  );

  const redirects = path.join(directory, "_redirects");
  const rules = fs.readFileSync(redirects, "utf8");
  fs.writeFileSync(redirects, `${rules}/pricing.md /pricing.md 200\n`);
  assert.ok(
    auditPagesRouting({ distDir: directory }).some((error) =>
      error.startsWith("/pricing.md must be declared before /u/:login/"),
    ),
  );
});

test("Markdown copies are noindex, state their charset and have a lowercase address", () => {
  const directory = fixture();
  validOutput(directory);
  write(directory, "_headers", HEADERS.replace(/\/\*\.md[\s\S]*$/, "/*.md\n  X-Test: 1\n"));
  write(directory, "SKILL.md", "# Skill");
  const errors = auditPagesRouting({ distDir: directory }).join("\n");
  assert.match(errors, /must state its charset/);
  assert.match(errors, /must be noindex/);
  assert.match(errors, /\/SKILL\.md must have a lowercase address/);
});

test("the API renders the Markdown of pages about a named subject only", () => {
  const origins = { site: "https://gitdebt.com", api: "https://api.gitdebt.com" };
  for (const live of [
    "/404",
    "/badges",
    "/compare/build-tools",
    "/facebook",
    "/facebook/react",
    "/vs/a/b/c/d",
  ]) {
    assert.ok(hasLiveMarkdown(live), live);
    assert.equal(markdownHref(live, origins), `https://api.gitdebt.com/api/md${live}`);
  }
  for (const wrong of ["/a/b/c", "/vs/a/b", "/compare/a/b", "/badges/x", "/docs/none", "/openapi.json", "/.well-known/mcp.json"]) {
    assert.ok(!hasLiveMarkdown(wrong), wrong);
  }
  for (const built of ["/about", "/compare", "/docs/api", "/blog/bus-factor", "/pricing"]) {
    assert.ok(!hasLiveMarkdown(built), built);
    assert.equal(markdownHref(built, origins), `https://gitdebt.com${built}.md`);
  }
  assert.equal(markdownHref("/", origins), "https://gitdebt.com/index.md");
});

test("rejects incomplete badges social metadata and duplicate header blocks", () => {
  const directory = fixture();
  validOutput(directory);
  write(
    directory,
    "badges.html",
    `<html><head>
<title>Badges</title>
<meta name="description" content="Badge builder">
<meta name="robots" content="index,follow">
<link rel="canonical" href="https://gitdebt.com/badges">
<meta property="og:type" content="website">
<meta property="og:image" content="https://api.gitdebt.com/api/og.svg">
<meta name="twitter:card" content="summary">
<meta name="twitter:image" content="https://api.gitdebt.com/api/og.svg">
<script type="application/ld+json">{"@context":"https://schema.org"}</script>
</head></html>`,
  );
  write(
    directory,
    "_headers",
    `/badges
  Cache-Control: public, max-age=0, must-revalidate
/badges
  Cache-Control: public, max-age=0, must-revalidate
`,
  );
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) => error.includes("og:image:type=image/png")),
    errors.join("\n"),
  );
  assert.ok(
    errors.some((error) => error.includes("Open Graph image")),
    errors.join("\n"),
  );
  assert.ok(
    errors.includes("Duplicate _headers block: /badges"),
    errors.join("\n"),
  );
});

test("only /in-tweet may be framed, and only by X", () => {
  const directory = fixture();
  validOutput(directory);
  assert.deepEqual(auditPagesRouting({ distDir: directory }), []);

  // Without the detach, Cloudflare joins the two policies and 'none' still wins.
  write(
    directory,
    "_headers",
    HEADERS.replace("  ! Content-Security-Policy\n", "").replace(
      "  ! X-Frame-Options\n",
      "",
    ),
  );
  let errors = auditPagesRouting({ distDir: directory });
  assert.ok(errors.includes("/in-tweet must detach the inherited content-security-policy"), errors.join("\n"));
  assert.ok(errors.includes("/in-tweet must detach the inherited x-frame-options"), errors.join("\n"));

  write(
    directory,
    "_headers",
    HEADERS.replace("https://*.twitter.com", "https://*.twitter.com https://evil.example"),
  );
  errors = auditPagesRouting({ distDir: directory });
  assert.ok(errors.includes("/in-tweet allows framing by https://evil.example"), errors.join("\n"));

  write(
    directory,
    "_headers",
    HEADERS.replace("frame-ancestors 'none'\n  X-Frame-Options: DENY", "frame-ancestors 'self'"),
  );
  errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.includes("/* must deny framing with frame-ancestors 'none' and X-Frame-Options DENY"),
    errors.join("\n"),
  );
});

test("the X player page carries exactly one player card", () => {
  const directory = fixture();
  validOutput(directory);
  write(
    directory,
    "in-tweet.html",
    PLAYER_PAGE.replace(
      '<meta name="twitter:card" content="player">',
      '<meta name="twitter:card" content="player"><meta name="twitter:card" content="summary_large_image">',
    ),
  );
  const errors = auditPagesRouting({ distDir: directory });
  assert.ok(
    errors.some((error) => error.includes("exactly one twitter:card=player")),
    errors.join("\n"),
  );
});
