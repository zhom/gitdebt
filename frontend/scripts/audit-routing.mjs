#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { profileLogin } from "../src/lib/static-routing.mjs";
import { CLOSEST_SLOT } from "../worker/readers.ts";

const REQUIRED_FILE_ROUTES = [
  "about.html",
  "alternatives.html",
  "badges.html",
  "blog.html",
  "bot.html",
  "compare.html",
  "docs.html",
  "fix.html",
  "glossary.html",
  "guides.html",
  "in-tweet.html",
  "integrations.html",
  "leaderboard.html",
  "pricing.html",
  "privacy.html",
  "profile.html",
  "report.html",
  "robot.html",
  "templates.html",
  "terms.html",
  "tools.html",
  "use-cases.html",
];

const CANONICAL_SLASH_ROUTES = [
  ["/about/", "/about"],
  ["/alternatives/", "/alternatives"],
  ["/badges/", "/badges"],
  ["/blog/", "/blog"],
  ["/bot/", "/bot"],
  ["/compare/", "/compare"],
  ["/docs/", "/docs"],
  ["/fix/", "/fix"],
  ["/glossary/", "/glossary"],
  ["/guides/", "/guides"],
  ["/in-tweet/", "/in-tweet"],
  ["/integrations/", "/integrations"],
  ["/leaderboard/", "/leaderboard"],
  ["/pricing/", "/pricing"],
  ["/privacy/", "/privacy"],
  ["/profile/", "/profile"],
  ["/report/", "/report"],
  ["/robot/", "/robot"],
  ["/templates/", "/templates"],
  ["/terms/", "/terms"],
  ["/tools/", "/tools"],
  ["/use-cases/", "/use-cases"],
];

// Maintainer profiles moved from `/u/{login}` to the root path. The legacy
// prefix must keep resolving, and it must stay ahead of the `/*.md` splat so
// `/u/{login}.md` canonicalizes to `/{login}.md` before it is handed to the
// API's Markdown route.
const LEGACY_PROFILE_REDIRECTS = [
  ["/u/:login/", "/:login"],
  ["/u/:login", "/:login"],
];

function redirectRules(contents) {
  return contents
    .split(/\r?\n/)
    .map((line) => line.replace(/(?:^|\s+)#.*$/, "").trim())
    .filter(Boolean)
    .map((line) => {
      const [source, destination, status = "302", ...extra] = line.split(/\s+/);
      return { source, destination, status, extra };
    });
}

function decodeHtml(value) {
  return value
    .replaceAll("&amp;", "&")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&#39;", "'");
}

function tags(html, tagName) {
  const escaped = tagName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return [...html.matchAll(new RegExp(`<${escaped}\\b[^>]*>`, "gi"))].map(
    (match) => match[0],
  );
}

function attribute(tag, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = tag.match(
    new RegExp(
      `(?:^|\\s)${escaped}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`,
      "i",
    ),
  );
  return match ? decodeHtml(match[1] ?? match[2] ?? match[3] ?? "") : null;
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

function canonicalHrefs(html) {
  return tags(html, "link").flatMap((tag) => {
    const relations = (attribute(tag, "rel") ?? "")
      .toLowerCase()
      .split(/\s+/);
    return relations.includes("canonical") ? [attribute(tag, "href")] : [];
  });
}

function elementText(html, tagName) {
  const escaped = tagName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = html.match(
    new RegExp(`<${escaped}\\b[^>]*>([\\s\\S]*?)</${escaped}>`, "i"),
  );
  return match?.[1]?.replace(/<[^>]+>/g, "").trim() ?? null;
}

function badgeSeoErrors(html) {
  const errors = [];
  const prefix = "badges.html";
  const title = elementText(html, "title");
  const description = metaContent(html, "name", "description");
  const robots = metaContent(html, "name", "robots");
  if (!title) errors.push(`${prefix} is missing a title`);
  if (!description) errors.push(`${prefix} is missing a description`);
  if (!robots || /(?:^|,)\s*noindex\s*(?:,|$)/i.test(robots)) {
    errors.push(`${prefix} must have indexable robots metadata`);
  }

  const canonicals = canonicalHrefs(html);
  if (canonicals.length !== 1 || !canonicals[0]) {
    errors.push(`${prefix} must have exactly one canonical URL`);
  } else {
    try {
      const canonical = new URL(canonicals[0]);
      if (
        canonical.protocol !== "https:" ||
        canonical.pathname !== "/badges" ||
        canonical.search ||
        canonical.hash
      ) {
        errors.push(
          `${prefix} canonical must be an HTTPS /badges URL without query or fragment`,
        );
      }
    } catch {
      errors.push(`${prefix} canonical is not an absolute URL`);
    }
  }

  const requiredMeta = [
    ["property", "og:type", "website"],
    ["property", "og:image:type", "image/png"],
    ["property", "og:image:width", "1200"],
    ["property", "og:image:height", "630"],
    ["name", "twitter:card", "summary_large_image"],
    ["name", "twitter:image:type", "image/png"],
    ["name", "twitter:image:width", "1200"],
    ["name", "twitter:image:height", "630"],
  ];
  for (const [key, name, expected] of requiredMeta) {
    if (metaContent(html, key, name) !== expected) {
      errors.push(`${prefix} requires ${name}=${expected}`);
    }
  }

  const ogImage = metaContent(html, "property", "og:image");
  const twitterImage = metaContent(html, "name", "twitter:image");
  for (const [label, value] of [
    ["Open Graph", ogImage],
    ["Twitter", twitterImage],
  ]) {
    try {
      const image = new URL(value ?? "");
      if (image.protocol !== "https:" || !image.pathname.endsWith(".png")) {
        errors.push(`${prefix} ${label} image must be an absolute HTTPS PNG`);
      }
    } catch {
      errors.push(`${prefix} ${label} image must be an absolute HTTPS PNG`);
    }
  }
  if (ogImage && twitterImage && ogImage !== twitterImage) {
    errors.push(`${prefix} Open Graph and Twitter images must match`);
  }

  const jsonLd = [
    ...html.matchAll(
      /<script\b[^>]*\btype\s*=\s*(?:"application\/ld\+json"|'application\/ld\+json')[^>]*>([\s\S]*?)<\/script>/gi,
    ),
  ];
  if (jsonLd.length === 0) {
    errors.push(`${prefix} is missing JSON-LD`);
  }
  for (const match of jsonLd) {
    try {
      JSON.parse(match[1]);
    } catch {
      errors.push(`${prefix} contains invalid JSON-LD`);
    }
  }

  return errors;
}

function headerRules(contents) {
  const rules = [];
  let current = null;
  for (const rawLine of contents.split(/\r?\n/)) {
    const line = rawLine.replace(/(?:^|\s+)#.*$/, "");
    if (!line.trim()) continue;
    if (!/^\s/.test(line)) {
      current = { source: line.trim(), headers: new Map(), detached: new Set() };
      rules.push(current);
      continue;
    }
    if (!current) continue;
    const detach = line.trim().match(/^!\s*(\S+)$/);
    if (detach) {
      current.detached.add(detach[1].toLowerCase());
      continue;
    }
    const separator = line.indexOf(":");
    if (separator === -1) continue;
    const name = line.slice(0, separator).trim().toLowerCase();
    const value = line.slice(separator + 1).trim();
    current.headers.set(name, value);
  }
  return rules;
}

/**
 * The X player card: exactly one `twitter:card`, and it is `player`, because
 * with a second card on the page X picks one of them. The player URL is
 * absolute HTTPS and is the page itself.
 */
export function playerCardErrors(html) {
  const errors = [];
  const cards = [
    ...html.matchAll(/<meta\b[^>]*\bname="twitter:card"[^>]*>/gi),
  ].map((match) => match[0].match(/content="([^"]*)"/)?.[1]);
  if (cards.length !== 1 || cards[0] !== "player") {
    errors.push(`in-tweet.html must carry exactly one twitter:card=player (found ${JSON.stringify(cards)})`);
  }
  const player = html.match(/<meta\b[^>]*\bname="twitter:player"[^>]*\bcontent="([^"]*)"/i)?.[1];
  let playerUrl = null;
  try {
    playerUrl = player ? new URL(player) : null;
  } catch {}
  if (!playerUrl || playerUrl.protocol !== "https:" || playerUrl.pathname !== "/in-tweet") {
    errors.push("in-tweet.html twitter:player must be the absolute HTTPS /in-tweet URL");
  }
  for (const name of ["twitter:player:width", "twitter:player:height", "twitter:image"]) {
    if (!new RegExp(`name="${name}"`).test(html)) {
      errors.push(`in-tweet.html is missing ${name}`);
    }
  }
  if (/name="twitter:player:stream"/.test(html)) {
    errors.push("in-tweet.html must not carry twitter:player:stream");
  }
  if (!hasRobotsNoindex(html)) {
    errors.push("in-tweet.html must be noindex");
  }
  return errors;
}

/** The origins X frames a player card from. */
const X_FRAME_ANCESTORS = [
  "https://x.com",
  "https://*.x.com",
  "https://twitter.com",
  "https://*.twitter.com",
];

/**
 * Only `/in-tweet` may be framed, and only by X. Every other route keeps
 * `frame-ancestors 'none'` and `X-Frame-Options: DENY` from `/*`. The player
 * route has to detach both before it sets its own policy: Cloudflare joins a
 * header set by two matching rules, and a joined `'none'` would still refuse
 * X, as would an inherited `DENY`.
 */
function framingErrors(rules) {
  const errors = [];
  const all = rules.find(({ source }) => source === "/*");
  if (
    all?.headers.get("content-security-policy") !== "frame-ancestors 'none'" ||
    all?.headers.get("x-frame-options") !== "DENY"
  ) {
    errors.push("/* must deny framing with frame-ancestors 'none' and X-Frame-Options DENY");
  }
  const player = rules.find(({ source }) => source === "/in-tweet");
  if (!player) {
    errors.push("/in-tweet must have its own _headers block for X framing");
    return errors;
  }
  for (const name of ["content-security-policy", "x-frame-options"]) {
    if (!player.detached.has(name)) {
      errors.push(`/in-tweet must detach the inherited ${name}`);
    }
  }
  if (player.headers.has("x-frame-options")) {
    errors.push("/in-tweet must not send X-Frame-Options");
  }
  const policy = player.headers.get("content-security-policy") ?? "";
  const ancestors = policy.match(/frame-ancestors\s+([^;]+)/)?.[1].split(/\s+/) ?? [];
  if (
    ancestors.includes("'none'") ||
    !X_FRAME_ANCESTORS.every((origin) => ancestors.includes(origin))
  ) {
    errors.push("/in-tweet must allow framing by x.com and twitter.com only");
  }
  for (const origin of ancestors) {
    if (origin !== "'self'" && !X_FRAME_ANCESTORS.includes(origin)) {
      errors.push(`/in-tweet allows framing by ${origin}`);
    }
  }
  for (const { source, headers } of rules) {
    if (source === "/in-tweet") continue;
    if (/frame-ancestors(?![^;]*'none')/.test(headers.get("content-security-policy") ?? "")) {
      errors.push(`${source} must not relax frame-ancestors`);
    }
  }
  return errors;
}

// Cloudflare's own rule compiler, transcribed from wrangler's
// `workers-shared/asset-worker/src/utils/rules-engine.ts` rather than
// approximated: the host evaluates `_redirects` *before* it looks for an
// asset, so a rule whose expression happens to cover an emitted page replaces
// that page with a 302, and an approximation would be free to disagree about
// exactly which pages those are.
const ESCAPE_REGEX_CHARACTERS = /[-/\\^$*+?.()|[\]{}]/g;
const PLACEHOLDER_REGEX = /:([A-Za-z]\w*)/g;

/** `null` when the rule is one Cloudflare would drop as uncompilable. */
function ruleRegExp(source) {
  let expression = source
    .split("*")
    .map((part) => part.replace(ESCAPE_REGEX_CHARACTERS, "\\$&"))
    .join("(?<splat>.*)");
  for (const match of [...expression.matchAll(PLACEHOLDER_REGEX)]) {
    expression = expression.split(match[0]).join(`(?<${match[1]}>[^/]+)`);
  }
  try {
    return new RegExp(`^${expression}$`);
  } catch {
    return null;
  }
}

function sourceMatches(source, pathname) {
  return ruleRegExp(source)?.test(pathname) ?? false;
}

function isDynamicSource(source) {
  return /[*]|:[A-Za-z]\w*/.test(source);
}

/**
 * Every pathname the host can answer from prerendered HTML: the extensionless
 * route Pages canonicalizes to, plus the literal asset path, which a rule can
 * intercept just as easily.
 */
function emittedHtmlRoutes(absoluteDist) {
  const routes = new Set();
  const walk = (directory, prefix) => {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      const child = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        walk(child, `${prefix}${entry.name}/`);
        continue;
      }
      if (!entry.isFile() || !entry.name.endsWith(".html")) continue;
      routes.add(`/${prefix}${entry.name}`);
      const base = entry.name.slice(0, -".html".length);
      routes.add(base === "index" ? `/${prefix}` : `/${prefix}${base}`);
    }
  };
  walk(absoluteDist, "");
  return [...routes];
}

/** The Markdown files of the output, as site paths. */
function emittedMarkdown(absoluteDist) {
  return fs
    .readdirSync(absoluteDist, { recursive: true })
    .filter((entry) => entry.endsWith(".md"))
    .map((entry) => `/${entry.split(path.sep).join("/")}`);
}

function exactRedirectChain(rules, source) {
  const exact = new Map(
    rules
      .filter(
        ({ source: from, destination }) =>
          !/[*:]/.test(from) &&
          destination.startsWith("/") &&
          !/[*:]/.test(destination),
      )
      .map(({ source: from, destination }) => [from, destination]),
  );
  const hops = [];
  const seen = new Set();
  let cursor = source;
  while (exact.has(cursor) && !seen.has(cursor)) {
    seen.add(cursor);
    const destination = exact.get(cursor);
    hops.push([cursor, destination]);
    cursor = destination;
  }
  return { hops, destination: cursor };
}

function hasRobotsNoindex(html) {
  return /<meta\b[^>]*\bname=["']robots["'][^>]*\bcontent=["'][^"']*\bnoindex\b/i.test(
    html,
  );
}

function exactRedirectCycles(rules) {
  const exact = new Map(
    rules
      .filter(
        ({ source, destination, status }) =>
          // A 200 rewrites the asset lookup. The client is sent nowhere.
          status !== "200" &&
          !/[*:]/.test(source) &&
          destination.startsWith("/") &&
          !/[*:]/.test(destination),
      )
      .map(({ source, destination }) => [source, destination]),
  );
  const cycles = [];

  for (const source of exact.keys()) {
    const seen = new Set();
    let cursor = source;
    while (exact.has(cursor)) {
      if (seen.has(cursor)) {
        cycles.push([...seen, cursor].join(" → "));
        break;
      }
      seen.add(cursor);
      cursor = exact.get(cursor);
    }
  }
  return [...new Set(cycles)];
}

/**
 * `apiBase` is an explicit parameter, never read from the ambient environment.
 * `deploy-site.yml` exports `PUBLIC_API_BASE` at job level, so defaulting to
 * it made this audit's own unit tests pass or fail depending on which workflow
 * invoked them — the routing fixtures carry no deployment identity. The CLI
 * passes it; the tests pass their own. What the Markdown rules must LOOK like
 * is checked unconditionally; only which origin they must point at needs one.
 */
export function auditPagesRouting({ distDir, apiBase }) {
  const absoluteDist = path.resolve(distDir);
  const errors = [];
  const expectedApiBase = apiBase ? apiBase.replace(/\/+$/, "") : null;

  if (!fs.existsSync(absoluteDist)) {
    return [`Build output does not exist: ${absoluteDist}`];
  }

  for (const relative of REQUIRED_FILE_ROUTES) {
    if (!fs.existsSync(path.join(absoluteDist, relative))) {
      errors.push(`Missing file-format route: ${relative}`);
    }
    const directoryRoute = relative.replace(/\.html$/, "/index.html");
    if (fs.existsSync(path.join(absoluteDist, directoryRoute))) {
      errors.push(
        `Directory-format route can trigger Pages slash normalization: ${directoryRoute}`,
      );
    }
  }

  for (const relative of ["404.html", "facebook/react.html"]) {
    if (!fs.existsSync(path.join(absoluteDist, relative))) {
      errors.push(`Missing static-first routing asset: ${relative}`);
    }
  }

  // Maintainer profiles share the root namespace with the application's own
  // pages, so every root-level document is either a known route or a login
  // the reserved-segment set allows.
  const applicationRootPages = new Set([
    ...REQUIRED_FILE_ROUTES,
    "404.html",
    "index.html",
  ]);
  for (const entry of fs.readdirSync(absoluteDist, { withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith(".html")) continue;
    if (applicationRootPages.has(entry.name)) continue;
    const candidate = entry.name.slice(0, -".html".length);
    if (!profileLogin(candidate)) {
      errors.push(
        `Root page ${entry.name} is neither an application route nor a publishable login`,
      );
    }
  }

  const redirectsPath = path.join(absoluteDist, "_redirects");
  if (!fs.existsSync(redirectsPath)) {
    errors.push("Missing _redirects");
  } else {
    const rules = redirectRules(fs.readFileSync(redirectsPath, "utf8"));
    for (const rule of rules) {
      if (rule.extra.length > 0) {
        errors.push(`Invalid _redirects rule: ${JSON.stringify(rule)}`);
      }
    }

    for (const [source, destination] of CANONICAL_SLASH_ROUTES) {
      if (
        !rules.some(
          (rule) =>
            rule.source === source &&
            rule.destination === destination &&
            rule.status === "301",
        )
      ) {
        errors.push(`Missing canonical redirect: ${source} → ${destination}`);
      }
    }

    for (const [source, destination] of LEGACY_PROFILE_REDIRECTS) {
      if (
        !rules.some(
          (rule) =>
            rule.source === source &&
            rule.destination === destination &&
            rule.status === "301",
        )
      ) {
        errors.push(`Missing legacy profile redirect: ${source} → ${destination}`);
      }
    }

    // `/u/{login}/` also matches the generic two-segment slash rule, so the
    // profile rules must be declared first or the legacy path 301s to `/u`.
    const legacyIndex = rules.findIndex(({ source }) => source === "/u/:login/");
    const twoSegmentIndex = rules.findIndex(
      ({ source }) => source === "/:first/:second/",
    );
    if (
      legacyIndex !== -1 &&
      twoSegmentIndex !== -1 &&
      legacyIndex > twoSegmentIndex
    ) {
      errors.push(
        "/u/:login/ must be declared before /:first/:second/ or the generic rule wins",
      );
    }

    const sourceCounts = new Map();
    for (const { source } of rules) {
      sourceCounts.set(source, (sourceCounts.get(source) ?? 0) + 1);
    }
    for (const [source, count] of sourceCounts) {
      if (count > 1) {
        errors.push(`Duplicate redirect source: ${source}`);
      }
    }

    const slashBadgeRules = rules.filter(({ source }) =>
      sourceMatches(source, "/badges/"),
    );
    if (
      slashBadgeRules.length !== 1 ||
      slashBadgeRules[0].source !== "/badges/" ||
      slashBadgeRules[0].destination !== "/badges" ||
      slashBadgeRules[0].status !== "301"
    ) {
      errors.push(
        "/badges/ must match exactly one redirect: /badges/ → /badges 301",
      );
    }
    if (rules.some(({ source }) => sourceMatches(source, "/badges"))) {
      errors.push("/badges must resolve to badges.html without another redirect");
    }
    const badgeChain = exactRedirectChain(rules, "/badges/");
    if (
      badgeChain.hops.length !== 1 ||
      badgeChain.destination !== "/badges"
    ) {
      errors.push("/badges/ must reach /badges in exactly one redirect");
    }

    if (
      rules.some(
        ({ source }) =>
          source === "/*" ||
          (/^\/:[A-Za-z]\w*\/:[A-Za-z]\w*$/.test(source) &&
            !source.endsWith("/")),
      )
    ) {
      errors.push(
        "A catch-all redirect shadows generated repository HTML; fallback must run from 404.html",
      );
    }

    for (const cycle of exactRedirectCycles(rules)) {
      errors.push(`Redirect cycle: ${cycle}`);
    }

    // The general form of "`/*.md` steals `/owner/manual.md`": compile every
    // rule the way Cloudflare does and prove none of them covers a page we
    // actually emitted. A rule that wins here is served instead of the file.
    const emittedRoutes = emittedHtmlRoutes(absoluteDist);
    for (const { source, destination, status } of rules) {
      if (!source.startsWith("/")) continue;
      const pattern = ruleRegExp(source);
      if (!pattern) {
        errors.push(`Uncompilable redirect source: ${source}`);
        continue;
      }
      const shadowed = emittedRoutes.filter((route) => pattern.test(route));
      if (shadowed.length > 0) {
        const sample = shadowed.slice(0, 3).join(", ");
        const rest =
          shadowed.length > 3 ? ` and ${shadowed.length - 3} more` : "";
        errors.push(
          `Redirect ${source} → ${status} ${destination} shadows emitted ` +
            `page(s): ${sample}${rest}`,
        );
      }
    }

    const markdownRules = rules.filter(({ destination }) => {
      if (!/^https?:\/\//i.test(destination)) return false;
      try {
        return new URL(destination).pathname.startsWith("/api/md");
      } catch {
        return false;
      }
    });
    // Whatever has no built copy is rendered by the API. That is a property of
    // the file, not of the deployment, so it is enforced every time.
    const splat = rules.find(({ source }) => source === "/*.md");
    if (!splat || splat.status !== "302") {
      errors.push("Missing Markdown redirect: /*.md → …/api/md/:splat 302");
    } else if (!markdownRules.includes(splat) || !splat.destination.endsWith("/api/md/:splat")) {
      errors.push(
        `Markdown redirect /*.md targets ${splat.destination}, expected a path of /api/md/:splat`,
      );
    }

    // A rule is matched before the asset lookup, so a built `.md` file is
    // served only when a rewrite to itself comes ahead of the splat. It has to
    // be static too: Cloudflare stops classifying rules as static after the
    // first dynamic one.
    const firstDynamic = rules.findIndex(({ source }) => isDynamicSource(source));
    for (const file of emittedMarkdown(absoluteDist)) {
      // The zone redirects an address with an uppercase letter to its
      // lowercase form, so no reader can reach such a file.
      if (file !== file.toLowerCase()) {
        errors.push(`${file} must have a lowercase address`);
      }
      const index = rules.findIndex(({ source }) => source === file);
      const rule = rules[index];
      if (!rule || rule.status !== "200" || rule.destination !== file) {
        errors.push(`${file} is shadowed by /*.md: it needs the rule ${file} ${file} 200`);
      } else if (firstDynamic !== -1 && index > firstDynamic) {
        errors.push(
          `${file} must be declared before ${rules[firstDynamic].source} ` +
            "or Cloudflare demotes it below the splat rules",
        );
      }
    }

    // Which origin they must point at is deployment identity, so it is only
    // checkable when the caller supplied one.
    if (expectedApiBase) {
      for (const { source, destination } of markdownRules) {
        if (!destination.startsWith(`${expectedApiBase}/`)) {
          errors.push(
            `Markdown redirect ${source} targets ${destination} instead of ` +
              `PUBLIC_API_BASE (${expectedApiBase})`,
          );
        }
      }
    }

    // `/u/{login}.md` has to canonicalize to `/{login}.md` first, or it
    // reaches `/api/md/u/{login}` instead of `/api/md/{login}`.
    const splatMarkdownIndex = rules.findIndex(
      ({ source }) => source === "/*.md",
    );
    const legacyProfileIndex = rules.findIndex(
      ({ source }) => source === "/u/:login",
    );
    if (
      splatMarkdownIndex !== -1 &&
      legacyProfileIndex !== -1 &&
      splatMarkdownIndex < legacyProfileIndex
    ) {
      errors.push("/*.md must be declared after /u/:login");
    }
  }

  const headersPath = path.join(absoluteDist, "_headers");
  if (!fs.existsSync(headersPath)) {
    errors.push("Missing _headers");
  } else {
    const rules = headerRules(fs.readFileSync(headersPath, "utf8"));
    const sourceCounts = new Map();
    for (const { source } of rules) {
      sourceCounts.set(source, (sourceCounts.get(source) ?? 0) + 1);
    }
    for (const [source, count] of sourceCounts) {
      if (count > 1) errors.push(`Duplicate _headers block: ${source}`);
    }
    const badges = rules.find(({ source }) => source === "/badges");
    if (
      badges?.headers.get("cache-control") !==
      "public, max-age=0, must-revalidate"
    ) {
      errors.push(
        "/badges must use Cache-Control: public, max-age=0, must-revalidate",
      );
    }

    errors.push(...framingErrors(rules));

    // The host types a `.md` file without a charset, and a reader then guesses.
    const markdown = rules.find(({ source }) => source === "/*.md");
    if (markdown?.headers.get("content-type") !== "text/markdown; charset=utf-8") {
      errors.push("/*.md must state its charset: text/markdown; charset=utf-8");
    }
    if (!/\bnoindex\b/.test(markdown?.headers.get("x-robots-tag") ?? "")) {
      errors.push("/*.md must be noindex: each file is a copy of an HTML page");
    }
  }

  const playerPath = path.join(absoluteDist, "in-tweet.html");
  if (fs.existsSync(playerPath)) {
    errors.push(...playerCardErrors(fs.readFileSync(playerPath, "utf8")));
  }

  const badgesPath = path.join(absoluteDist, "badges.html");
  if (fs.existsSync(badgesPath)) {
    errors.push(...badgeSeoErrors(fs.readFileSync(badgesPath, "utf8")));
  }

  const notFoundPath = path.join(absoluteDist, "404.html");
  if (fs.existsSync(notFoundPath)) {
    const html = fs.readFileSync(notFoundPath, "utf8");
    if (!hasRobotsNoindex(html)) {
      errors.push("404.html must remain noindex");
    }
    if (!/name="gitdebt-route-fallback"\s+content="missing-repo"/i.test(html)) {
      errors.push("404.html is missing the repository fallback marker");
    }
    if (!html.includes(CLOSEST_SLOT)) {
      errors.push("404.html has no place for the closest pages");
    }
  }

  for (const relative of ["profile.html", "report.html"]) {
    const filePath = path.join(absoluteDist, relative);
    if (
      fs.existsSync(filePath) &&
      !hasRobotsNoindex(fs.readFileSync(filePath, "utf8"))
    ) {
      errors.push(`${relative} must remain noindex`);
    }
  }

  return errors;
}

function runCli() {
  const distIndex = process.argv.indexOf("--dist");
  const distDir =
    distIndex === -1 ? "dist" : process.argv[distIndex + 1] ?? "dist";
  const errors = auditPagesRouting({
    distDir,
    apiBase: process.env.PUBLIC_API_BASE,
  });
  if (errors.length === 0) {
    console.log("Pages routing audit: static-first routes and fallback are valid");
    return;
  }
  for (const error of errors) console.error(`error: ${error}`);
  process.exitCode = 1;
}

const isCli =
  process.argv[1] &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (isCli) runCli();
