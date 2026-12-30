#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { hasLiveMarkdown, markdownHref } from "../src/lib/static-routing.mjs";
import { CANONICAL_ALIASES } from "./audit-seo.mjs";

const DEFAULT_SITE = "https://gitdebt.com";
// `astro build` refuses to run in production without PUBLIC_API_BASE, so a
// dist directory always had one; this default only covers auditing an existing
// build from a shell that no longer carries the variable.
const DEFAULT_API = "https://api.gitdebt.com";

function walk(directory, extension) {
  if (!fs.existsSync(directory)) return [];
  return fs.readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(directory, entry.name);
    return entry.isDirectory()
      ? walk(file, extension)
      : file.endsWith(extension)
        ? [file]
        : [];
  });
}

function routeForHtml(distDir, file) {
  const relative = path.relative(distDir, file).split(path.sep).join("/");
  if (relative === "index.html") return "/";
  if (relative.endsWith("/index.html")) {
    return `/${relative.slice(0, -"/index.html".length)}`;
  }
  return `/${relative.slice(0, -".html".length)}`;
}

function markdownAlternate(html) {
  for (const match of html.matchAll(/<link\b[^>]*>/gi)) {
    const tag = match[0];
    if (!/\brel=["'][^"']*\balternate\b[^"']*["']/i.test(tag)) continue;
    if (!/\btype=["']text\/markdown["']/i.test(tag)) continue;
    return tag.match(/\bhref=["']([^"']+)["']/i)?.[1] ?? null;
  }
  return null;
}

/**
 * Every page names its Markdown, and the address it names answers: the API's
 * for a page that the API renders live, else a file of this build.
 */
export function auditAgentSurfaces({
  distDir,
  site = process.env.PUBLIC_SITE_URL ?? DEFAULT_SITE,
  apiBase = process.env.PUBLIC_API_BASE ?? DEFAULT_API,
}) {
  const absoluteDist = path.resolve(distDir);
  const errors = [];
  const htmlFiles = walk(absoluteDist, ".html");
  const origins = { site: new URL(site).origin, api: new URL(apiBase).origin };
  let copies = 0;

  for (const file of htmlFiles) {
    const route = routeForHtml(absoluteDist, file);
    // A canonical alias is a copy of another page, and so is its Markdown.
    const source = CANONICAL_ALIASES.get(route) ?? route;
    const expected = markdownHref(source, origins);
    const alternate = markdownAlternate(fs.readFileSync(file, "utf8"));
    if (alternate !== expected) {
      errors.push(
        alternate
          ? `${route}: Markdown alternate is ${alternate}, expected ${expected}`
          : `${route}: missing text/markdown alternate`,
      );
      continue;
    }
    if (hasLiveMarkdown(source)) continue;
    copies += 1;
    const copy = path.join(absoluteDist, new URL(expected).pathname);
    if (!fs.existsSync(copy)) {
      errors.push(`${route}: names ${expected}, which the build did not write`);
    }
  }

  for (const required of ["llms.txt", "llms-full.txt", "pages.json"]) {
    if (!fs.existsSync(path.join(absoluteDist, required))) {
      errors.push(`missing ${required}`);
    }
  }
  // An agent starts here, so an address in it that leads nowhere costs the most.
  const index = path.join(absoluteDist, "llms.txt");
  const listed = fs.existsSync(index) ? fs.readFileSync(index, "utf8") : "";
  for (const [, href] of listed.matchAll(/\]\((https?:[^)]+)\)/g)) {
    const url = new URL(href);
    if (url.origin !== origins.site) continue;
    if (!fs.existsSync(path.join(absoluteDist, url.pathname))) {
      errors.push(`llms.txt: ${href} is not in this build`);
    }
  }
  const robots = fs.existsSync(path.join(absoluteDist, "robots.txt"))
    ? fs.readFileSync(path.join(absoluteDist, "robots.txt"), "utf8")
    : "";
  for (const bot of [
    "GPTBot",
    "OAI-SearchBot",
    "ChatGPT-User",
    "ClaudeBot",
    "Claude-User",
    "PerplexityBot",
    "Google-Extended",
  ]) {
    if (!new RegExp(`User-agent:\\s*${bot}\\b[\\s\\S]*?Allow:\\s*/`, "i").test(robots)) {
      errors.push(`robots.txt does not explicitly allow ${bot}`);
    }
  }

  return { pages: htmlFiles.length, copies, errors };
}

function main() {
  const distDir = process.argv[2] ?? new URL("../dist", import.meta.url).pathname;
  const result = auditAgentSurfaces({ distDir });
  if (result.errors.length > 0) {
    for (const error of result.errors) console.error(`error: ${error}`);
    process.exitCode = 1;
    return;
  }
  console.log(
    `Agent surfaces audit: ${result.pages} HTML pages name their Markdown, ${result.copies} from this build`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main();
