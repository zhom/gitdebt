#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const DEFAULT_SITE = "https://gitdebt.com";

/**
 * The marker `[owner]/[repo].astro` puts on a page it de-indexed because the
 * build could not read that repository's analyze snapshot — as opposed to the
 * far more common, entirely legitimate "this repository has no history yet".
 *
 * Kept as a literal copy of `src/lib/repo-indexability.ts`: this script runs as
 * plain `.mjs` under `node` with no type stripping, so it cannot import the
 * module the pages use. `repo-indexability.test.mjs` asserts the two agree.
 */
/**
 * Routes that are a second copy of another page and say so: `noindex`, with a
 * canonical that names the original. `/in-tweet` is the homepage's first
 * viewport, built to run framed inside a post on X.
 */
export const CANONICAL_ALIASES = new Map([["/in-tweet", "/"]]);

export const BUILD_DEFECT_META = {
  name: "gitdebt:build-defect",
  unreachable: "snapshot-unreachable",
};

/** How many de-indexed routes a single report line will name before it stops. */
const NAMED_ROUTE_LIMIT = 10;

function namedRoutes(routes) {
  const named = routes.slice(0, NAMED_ROUTE_LIMIT).join(", ");
  const rest = routes.length - NAMED_ROUTE_LIMIT;
  return rest > 0 ? `${named}, and ${rest} more` : named;
}

function walkFiles(directory, predicate) {
  if (!fs.existsSync(directory)) return [];

  const files = [];
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const entryPath = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      files.push(...walkFiles(entryPath, predicate));
    } else if (predicate(entryPath)) {
      files.push(entryPath);
    }
  }
  return files;
}

function decodeXml(value) {
  return value
    .replaceAll("&amp;", "&")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&apos;", "'");
}

function attribute(tag, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = tag.match(
    new RegExp(
      `(?:^|\\s)${escaped}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`,
      "i",
    ),
  );
  return match ? decodeXml(match[1] ?? match[2] ?? match[3] ?? "") : null;
}

function tags(html, tagName) {
  const escaped = tagName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return [...html.matchAll(new RegExp(`<${escaped}\\b[^>]*>`, "gi"))].map(
    (match) => match[0],
  );
}

function metaContent(html, key, value) {
  const target = value.toLowerCase();
  for (const tag of tags(html, "meta")) {
    if (attribute(tag, key)?.toLowerCase() === target) {
      return attribute(tag, "content");
    }
  }
  return null;
}

function linkHref(html, relation) {
  const target = relation.toLowerCase();
  for (const tag of tags(html, "link")) {
    const relations = (attribute(tag, "rel") ?? "")
      .toLowerCase()
      .split(/\s+/);
    if (relations.includes(target)) return attribute(tag, "href");
  }
  return null;
}

function elementText(html, tagName) {
  const escaped = tagName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return (
    html
      .match(new RegExp(`<${escaped}\\b[^>]*>([\\s\\S]*?)</${escaped}>`, "i"))
      ?.[1]?.replace(/<[^>]+>/g, "")
      .trim() ?? null
  );
}

function routeForHtml(distDir, filePath) {
  const relative = path.relative(distDir, filePath).split(path.sep).join("/");
  if (relative === "index.html") return "/";
  if (relative.endsWith("/index.html")) {
    return `/${relative.slice(0, -"/index.html".length)}`;
  }
  return `/${relative.slice(0, -".html".length)}`;
}

function normalizePathname(value) {
  if (value === "/") return "/";
  return value.replace(/\/+$/, "");
}

function htmlFileForUrl(distDir, url) {
  const decodedPath = decodeURIComponent(url.pathname);
  const relative = decodedPath.replace(/^\/+/, "").replace(/\/+$/, "");
  if (
    relative
      .split("/")
      .some((segment) => segment === ".." || segment === ".")
  ) {
    return null;
  }

  const candidates =
    relative.length === 0
      ? [path.join(distDir, "index.html")]
      : [
          path.join(distDir, relative, "index.html"),
          path.join(distDir, `${relative}.html`),
        ];
  return candidates.find((candidate) => fs.existsSync(candidate)) ?? null;
}

function xmlLocs(xml) {
  return [...xml.matchAll(/<loc>\s*([\s\S]*?)\s*<\/loc>/gi)].map((match) =>
    decodeXml(match[1].trim()),
  );
}

/**
 * Links from one page to a page of this site that the build did not emit.
 *
 * The host answers 404 for such an address, although the 404 page may draw a
 * live report in its place. `/*.md` is a redirect, and `/cdn-cgi/` is the
 * host's own.
 */
function deadLinks(distDir, page, siteOrigin, known) {
  const dead = new Set();
  for (const tag of tags(page.html, "a")) {
    const href = attribute(tag, "href");
    if (!href) continue;
    let url;
    try {
      url = new URL(href, `${siteOrigin}${page.route}`);
    } catch {
      dead.add(href);
      continue;
    }
    if (url.origin !== siteOrigin) continue;
    if (url.pathname.endsWith(".md") || url.pathname.startsWith("/cdn-cgi/")) continue;
    if (!known.has(url.pathname)) {
      const file = path.join(distDir, url.pathname);
      known.set(
        url.pathname,
        htmlFileForUrl(distDir, url) !== null ||
          (path.extname(file) !== "" && fs.existsSync(file)),
      );
    }
    if (!known.get(url.pathname)) dead.add(url.pathname);
  }
  return [...dead];
}

function isNoindex(robots) {
  const directives = (robots ?? "")
    .toLowerCase()
    .split(",")
    .map((directive) => directive.trim());
  return directives.includes("noindex") || directives.includes("none");
}

function pageData(distDir, filePath) {
  const html = fs.readFileSync(filePath, "utf8");
  const route = routeForHtml(distDir, filePath);
  const canonical = linkHref(html, "canonical");
  const robots = metaContent(html, "name", "robots");
  const jsonLd = [
    ...html.matchAll(
      /<script\b[^>]*\btype\s*=\s*(?:"application\/ld\+json"|'application\/ld\+json')[^>]*>([\s\S]*?)<\/script>/gi,
    ),
  ].map((match) => match[1].trim());

  return {
    filePath,
    route,
    html,
    title: elementText(html, "title"),
    description: metaContent(html, "name", "description"),
    canonical,
    robots,
    noindex: isNoindex(robots),
    // Not merely "noindex": noindex *because the build could not ask*. Folding
    // this into the noindex total is what hid it — a build that reached nothing
    // and a build where every repository was simply cold print the same number.
    snapshotUnreachable:
      metaContent(html, "name", BUILD_DEFECT_META.name) ===
      BUILD_DEFECT_META.unreachable,
    h1Count: tags(html, "h1").length,
    jsonLd,
  };
}

function pushDuplicateErrors(pages, property, label, errors) {
  const seen = new Map();
  for (const page of pages) {
    const value = page[property];
    if (!value) continue;
    const routes = seen.get(value) ?? [];
    routes.push(page.route);
    seen.set(value, routes);
  }

  for (const routes of seen.values()) {
    if (routes.length > 1) {
      errors.push(`Duplicate ${label}: ${routes.join(", ")}`);
    }
  }
}

function readSitemapGraph(distDir, sitemapUrls, siteOrigin, errors) {
  const pageUrls = [];
  const visitedSitemaps = new Set();
  const sitemapFiles = [];

  function visit(sitemapUrl) {
    let url;
    try {
      url = new URL(sitemapUrl);
    } catch {
      errors.push(`Invalid sitemap URL: ${sitemapUrl}`);
      return;
    }

    if (url.origin !== siteOrigin) {
      errors.push(`Sitemap points to a different origin: ${url.href}`);
      return;
    }

    if (visitedSitemaps.has(url.href)) return;
    visitedSitemaps.add(url.href);

    let relative;
    try {
      relative = decodeURIComponent(url.pathname).replace(/^\/+/, "");
    } catch {
      errors.push(`Invalid sitemap path encoding: ${url.pathname}`);
      return;
    }
    if (
      relative
        .split("/")
        .some((segment) => segment === ".." || segment === ".")
    ) {
      errors.push(`Invalid sitemap path: ${url.pathname}`);
      return;
    }

    const filePath = path.join(distDir, relative);
    if (!fs.existsSync(filePath)) {
      errors.push(`Referenced sitemap is missing: ${url.pathname}`);
      return;
    }

    const xml = fs.readFileSync(filePath, "utf8");
    sitemapFiles.push({ filePath, url, xml });
    const locs = xmlLocs(xml);
    if (/<sitemapindex\b/i.test(xml)) {
      for (const child of locs) visit(child);
    } else if (/<urlset\b/i.test(xml)) {
      pageUrls.push(...locs);
    } else {
      errors.push(`Invalid sitemap document: ${url.pathname}`);
    }
  }

  for (const sitemapUrl of sitemapUrls) visit(sitemapUrl);
  return { pageUrls, sitemapFiles };
}

export function pruneNoindexSitemapUrls({
  distDir,
  site = process.env.PUBLIC_SITE_URL ?? DEFAULT_SITE,
}) {
  const absoluteDist = path.resolve(distDir);
  const siteOrigin = new URL(site).origin;
  const robotsPath = path.join(absoluteDist, "robots.txt");
  if (!fs.existsSync(robotsPath)) return { pruned: 0, filesChanged: 0 };

  const sitemapUrls = [
    ...fs
      .readFileSync(robotsPath, "utf8")
      .matchAll(/^\s*Sitemap:\s*(\S+)\s*$/gim),
  ].map((match) => match[1]);
  const errors = [];
  const graph = readSitemapGraph(
    absoluteDist,
    sitemapUrls,
    siteOrigin,
    errors,
  );
  if (errors.length > 0) {
    throw new Error(errors.join("\n"));
  }

  let pruned = 0;
  let filesChanged = 0;
  for (const sitemap of graph.sitemapFiles) {
    if (!/<urlset\b/i.test(sitemap.xml)) continue;

    const nextXml = sitemap.xml.replace(
      /\s*<url>\s*[\s\S]*?<\/url>/gi,
      (block) => {
        const [loc] = xmlLocs(block);
        if (!loc) return block;

        let url;
        try {
          url = new URL(loc);
        } catch {
          return block;
        }
        const htmlPath = htmlFileForUrl(absoluteDist, url);
        if (!htmlPath) return block;

        const page = pageData(absoluteDist, htmlPath);
        if (!page.noindex) return block;
        pruned += 1;
        return "";
      },
    );

    if (nextXml !== sitemap.xml) {
      fs.writeFileSync(sitemap.filePath, `${nextXml.trimEnd()}\n`);
      filesChanged += 1;
    }
  }

  return { pruned, filesChanged };
}

export function auditSeo({
  distDir,
  site = process.env.PUBLIC_SITE_URL ?? DEFAULT_SITE,
  // The same switch the pages gate on. A build that declares itself production
  // throws on an unreadable snapshot before the page is written, so a marker
  // surviving into this output contradicts the declaration.
  productionBuild = process.env.STATIC_CATALOG_REQUIRED === "1",
}) {
  const absoluteDist = path.resolve(distDir);
  const errors = [];
  const warnings = [];
  const siteUrl = new URL(site);
  const siteOrigin = siteUrl.origin;

  if (!fs.existsSync(absoluteDist)) {
    return {
      pages: 0,
      // Every other return path reports this, and the CLI prints it
      // unconditionally; omitting it here printed "undefined indexable".
      indexablePages: 0,
      sitemapUrls: 0,
      unreachableSnapshots: 0,
      unreachableRoutes: [],
      errors: [`Build output does not exist: ${absoluteDist}`],
      warnings,
    };
  }

  const htmlFiles = walkFiles(absoluteDist, (file) =>
    file.endsWith(".html"),
  );
  if (htmlFiles.length === 0) {
    errors.push("No generated HTML pages found");
  }
  const pages = htmlFiles.map((file) => pageData(absoluteDist, file));
  const byRoute = new Map(pages.map((page) => [page.route, page]));

  for (const page of pages) {
    const prefix = page.route;
    const htmlTag = tags(page.html, "html")[0];
    if (!htmlTag || !attribute(htmlTag, "lang")) {
      errors.push(`${prefix}: missing html lang`);
    }
    if (!page.title) errors.push(`${prefix}: missing title`);
    if (!page.description) errors.push(`${prefix}: missing meta description`);
    if (!page.canonical) errors.push(`${prefix}: missing canonical`);
    if (!page.robots) errors.push(`${prefix}: missing robots metadata`);
    if (!linkHref(page.html, "apple-touch-icon")) {
      errors.push(`${prefix}: missing apple touch icon`);
    }

    for (const [key, value, label] of [
      ["property", "og:type", "Open Graph type"],
      ["property", "og:title", "Open Graph title"],
      ["property", "og:description", "Open Graph description"],
      ["property", "og:url", "Open Graph URL"],
      ["property", "og:image", "Open Graph image"],
      ["name", "twitter:card", "Twitter card"],
      ["name", "twitter:title", "Twitter title"],
      ["name", "twitter:description", "Twitter description"],
      ["name", "twitter:image", "Twitter image"],
    ]) {
      if (!metaContent(page.html, key, value)) {
        errors.push(`${prefix}: missing ${label}`);
      }
    }

    for (const image of tags(page.html, "img")) {
      if (attribute(image, "alt") === null) {
        errors.push(`${prefix}: image missing alt`);
      }
    }

    if (page.canonical) {
      try {
        const canonical = new URL(page.canonical);
        if (canonical.origin !== siteOrigin) {
          errors.push(
            `${prefix}: canonical origin is ${canonical.origin}, expected ${siteOrigin}`,
          );
        }
        const expected = CANONICAL_ALIASES.get(page.route) ?? page.route;
        if (CANONICAL_ALIASES.has(page.route) && !page.noindex) {
          errors.push(`${prefix}: a canonical alias must be noindex`);
        }
        if (
          normalizePathname(canonical.pathname) !==
          normalizePathname(expected)
        ) {
          errors.push(
            `${prefix}: canonical path is ${canonical.pathname}, expected ${expected}`,
          );
        }
        if (canonical.search || canonical.hash) {
          errors.push(`${prefix}: canonical contains a query or fragment`);
        }

        const ogUrl = metaContent(page.html, "property", "og:url");
        if (ogUrl && ogUrl !== canonical.href) {
          errors.push(`${prefix}: Open Graph URL does not match canonical`);
        }
      } catch {
        errors.push(`${prefix}: invalid canonical URL`);
      }
    }

    for (const [key, value, label] of [
      ["property", "og:image", "Open Graph image"],
      ["name", "twitter:image", "Twitter image"],
    ]) {
      const image = metaContent(page.html, key, value);
      if (image) {
        try {
          const imageUrl = new URL(image);
          if (imageUrl.protocol !== "https:") {
            errors.push(`${prefix}: ${label} must use HTTPS`);
          }
        } catch {
          errors.push(`${prefix}: ${label} is not an absolute URL`);
        }
      }
    }

    if (!page.noindex) {
      if (page.h1Count !== 1) {
        errors.push(
          `${prefix}: indexable page must have exactly one h1 (found ${page.h1Count})`,
        );
      }
      if (page.jsonLd.length === 0) {
        errors.push(`${prefix}: indexable page is missing JSON-LD`);
      }
    }

    for (const json of page.jsonLd) {
      try {
        JSON.parse(json);
      } catch {
        errors.push(`${prefix}: invalid JSON-LD`);
      }
    }
  }

  // An article comes from an external publisher and can name any repository, so
  // its dead link is reported and does not stop a deploy.
  const knownPaths = new Map();
  for (const page of pages) {
    const dead = deadLinks(absoluteDist, page, siteOrigin, knownPaths);
    if (dead.length === 0) continue;
    const message = `${page.route}: links to missing pages: ${namedRoutes(dead)}`;
    if (page.route.startsWith("/blog/")) warnings.push(message);
    else errors.push(message);
  }

  pushDuplicateErrors(pages, "title", "title", errors);
  pushDuplicateErrors(pages, "description", "meta description", errors);
  pushDuplicateErrors(
    pages.filter((page) => !CANONICAL_ALIASES.has(page.route)),
    "canonical",
    "canonical",
    errors,
  );

  const robotsPath = path.join(absoluteDist, "robots.txt");
  let sitemapUrls = [];
  if (!fs.existsSync(robotsPath)) {
    errors.push("Missing robots.txt");
  } else {
    sitemapUrls = [
      ...fs
        .readFileSync(robotsPath, "utf8")
        .matchAll(/^\s*Sitemap:\s*(\S+)\s*$/gim),
    ].map((match) => match[1]);
    if (sitemapUrls.length === 0) {
      errors.push("robots.txt does not reference a sitemap");
    }
  }

  const graph = readSitemapGraph(
    absoluteDist,
    sitemapUrls,
    siteOrigin,
    errors,
  );
  const seenSitemapUrls = new Set();
  for (const loc of graph.pageUrls) {
    if (seenSitemapUrls.has(loc)) {
      errors.push(`Duplicate sitemap URL: ${loc}`);
      continue;
    }
    seenSitemapUrls.add(loc);

    let url;
    try {
      url = new URL(loc);
    } catch {
      errors.push(`Invalid page URL in sitemap: ${loc}`);
      continue;
    }
    if (url.origin !== siteOrigin) {
      errors.push(`Sitemap page points to a different origin: ${loc}`);
      continue;
    }

    const htmlPath = htmlFileForUrl(absoluteDist, url);
    if (!htmlPath) {
      errors.push(`Sitemap URL has no generated HTML: ${url.pathname}`);
      continue;
    }
    const route = routeForHtml(absoluteDist, htmlPath);
    const page = byRoute.get(route);
    if (!page) {
      errors.push(`Sitemap URL was not audited: ${url.pathname}`);
    } else if (page.noindex) {
      errors.push(`Sitemap URL is noindex: ${url.pathname}`);
    }
  }

  // Reported on its own line rather than inside the noindex total, and an
  // outright failure when the build claims to be production: the page-level
  // throw should already have stopped it, so reaching here means that guard
  // did not run, and the belt-and-braces cost of saying so is one comparison.
  const unreachableRoutes = pages
    .filter((page) => page.snapshotUnreachable)
    .map((page) => page.route)
    .sort();
  if (productionBuild && unreachableRoutes.length > 0) {
    errors.push(
      `Static snapshot refresh failed for /api/repos/{owner}/{repo}/analyze on ` +
        `${unreachableRoutes.length} page(s), which a production build ` +
        `(STATIC_CATALOG_REQUIRED=1) must fail on rather than de-index: ` +
        `${namedRoutes(unreachableRoutes)}`,
    );
  }

  const indexablePages = pages.filter((page) => !page.noindex);
  const sitemapRoutes = new Set(
    graph.pageUrls.flatMap((loc) => {
      try {
        return [normalizePathname(new URL(loc).pathname)];
      } catch {
        return [];
      }
    }),
  );
  const indexableOutsideSitemap = indexablePages.filter(
    (page) => !sitemapRoutes.has(normalizePathname(page.route)),
  );
  if (indexableOutsideSitemap.length > 0) {
    errors.push(
      `Indexable pages outside the sitemap: ${indexableOutsideSitemap
        .map((page) => page.route)
        .join(", ")}`,
    );
  }

  return {
    pages: pages.length,
    indexablePages: indexablePages.length,
    sitemapUrls: seenSitemapUrls.size,
    unreachableSnapshots: unreachableRoutes.length,
    unreachableRoutes,
    errors: [...new Set(errors)],
    warnings: [...new Set(warnings)],
  };
}

function parseArgs(argv) {
  let distDir = "dist";
  let site = process.env.PUBLIC_SITE_URL ?? DEFAULT_SITE;
  let prune = false;
  let json = false;

  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--prune-noindex-sitemap") {
      prune = true;
    } else if (arg === "--json") {
      json = true;
    } else if (arg === "--dist") {
      distDir = argv[++index];
    } else if (arg.startsWith("--dist=")) {
      distDir = arg.slice("--dist=".length);
    } else if (arg === "--site") {
      site = argv[++index];
    } else if (arg.startsWith("--site=")) {
      site = arg.slice("--site=".length);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return {
    distDir,
    site,
    prune,
    json,
    productionBuild: process.env.STATIC_CATALOG_REQUIRED === "1",
  };
}

function runCli() {
  const options = parseArgs(process.argv.slice(2));
  let pruned = { pruned: 0, filesChanged: 0 };
  if (options.prune) {
    pruned = pruneNoindexSitemapUrls(options);
  }
  const result = auditSeo(options);
  const report = { ...result, prunedSitemapUrls: pruned.pruned };

  if (options.json) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log(
      `SEO audit: ${result.pages} pages, ${result.indexablePages} indexable, ${result.sitemapUrls} sitemap URLs`,
    );
    if (pruned.pruned > 0) {
      console.log(
        `Pruned ${pruned.pruned} noindex sitemap URLs across ${pruned.filesChanged} files`,
      );
    }
    // Its own line, above the warnings, because the noindex total it used to
    // hide inside is a number a healthy build also prints.
    if (result.unreachableSnapshots > 0) {
      console.warn(
        `BACKEND UNREACHABLE: ${result.unreachableSnapshots} of ${result.pages} ` +
          `pages were de-indexed because this build could not read ` +
          `/api/repos/{owner}/{repo}/analyze — not because those repositories ` +
          `have no history`,
      );
      console.warn(`  ${namedRoutes(result.unreachableRoutes)}`);
      if (!options.productionBuild) {
        console.warn(
          `  This build did not set STATIC_CATALOG_REQUIRED=1, so nothing ` +
            `failed. A production build would have stopped at the first one.`,
        );
      }
    }
    for (const warning of result.warnings) console.warn(`warning: ${warning}`);
    for (const error of result.errors) console.error(`error: ${error}`);
  }

  if (result.errors.length > 0) process.exitCode = 1;
}

const isCli =
  process.argv[1] &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isCli) runCli();
