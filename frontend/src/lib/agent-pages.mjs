import fs from "node:fs/promises";
import path from "node:path";
import { pageMarkdown } from "./page-markdown.mjs";
import { hasLiveMarkdown } from "./static-routing.mjs";

/**
 * The files the build adds for readers that are not browsers: a `.md` copy of
 * every page the API does not render live, and `pages.json`, the list of those
 * pages. The API reads that list to send `/api/md/{path}` to the copy, and to
 * name the closest real pages when an address does not exist.
 */

/**
 * Served as a page of their own, but not a page to read: the player card is a
 * second copy of the home page.
 */
const NOT_A_PAGE = new Set(["/in-tweet"]);

const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", "#34": '"', "#38": "&" };

function decode(value) {
  return value.replace(/&(#?\w+);/g, (whole, name) => ENTITIES[name] ?? whole);
}

/** `<title>` without the site name that every title ends on. */
function pageTitle(html) {
  const title = decode(/<title>([^<]*)<\/title>/.exec(html)?.[1] ?? "");
  return title.replace(/\s[·|]\sgitdebt$/, "");
}

function pageDescription(html) {
  return decode(/<meta name="description" content="([^"]*)"/.exec(html)?.[1] ?? "");
}

async function htmlFiles(directory) {
  const entries = await fs.readdir(directory, { recursive: true });
  return entries.filter((entry) => entry.endsWith(".html"));
}

/**
 * @param {string} distDir The finished build output.
 * @returns {Promise<{ path: string; title: string; description: string }[]>}
 *   The pages that now have a `.md` file, by path.
 */
export async function writePageMarkdown(distDir) {
  const pages = [];
  for (const file of await htmlFiles(distDir)) {
    const route = `/${file.split(path.sep).join("/").slice(0, -".html".length)}`;
    const pathname = route === "/index" ? "/" : route;
    if (NOT_A_PAGE.has(pathname) || hasLiveMarkdown(pathname)) continue;
    const html = await fs.readFile(path.join(distDir, file), "utf8");
    await fs.writeFile(path.join(distDir, `${route}.md`), pageMarkdown(html), "utf8");
    pages.push({
      path: pathname,
      title: pageTitle(html),
      description: pageDescription(html),
    });
  }
  pages.sort((a, b) => (a.path < b.path ? -1 : 1));
  await fs.writeFile(
    path.join(distDir, "pages.json"),
    `${JSON.stringify({ pages })}\n`,
    "utf8",
  );
  return pages;
}
