/**
 * Tells the search engines that read IndexNow which pages a deploy added or
 * changed.
 *
 *   node scripts/indexnow.mjs save STATE.json          before the deploy
 *   node scripts/indexnow.mjs submit STATE.json DIST   after the deploy
 *
 * `save` stores the live sitemaps, and `submit` compares them with the sitemaps
 * in the build. A repository report or a profile is sent only when it is new:
 * its date moves with each data refresh, and thousands of daily notices for
 * them would bury the pages that a person changed.
 */
import { readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

import {
  isReservedFirstSegment,
  missingProfileReportTarget,
  missingRepoReportTarget,
} from "../src/lib/static-routing.mjs";

const SITE = "https://gitdebt.com";
/** Public by design: it is served at `/<key>.txt`. */
const KEY = "97afaff126cc4bb889ffa0fbe341b0c8";
const ENDPOINT = "https://api.indexnow.org/indexnow";
/** The protocol's limit for one request. */
const BATCH = 10_000;

/** @param {string} xml @returns {Map<string, string>} page address to its date */
export function sitemapPages(xml) {
  const pages = new Map();
  for (const [, body] of xml.matchAll(/<url>([\s\S]*?)<\/url>/g)) {
    const loc = body.match(/<loc>([^<]+)<\/loc>/)?.[1].trim();
    if (loc) pages.set(loc, body.match(/<lastmod>([^<]+)<\/lastmod>/)?.[1] ?? "");
  }
  return pages;
}

/** Whether the page's date follows a data refresh and not an edit. */
export function isDataPage(url) {
  const { pathname } = new URL(url);
  if (isReservedFirstSegment(pathname.split("/")[1])) return false;
  return Boolean(
    missingRepoReportTarget(pathname) || missingProfileReportTarget(pathname),
  );
}

/** @param {Map<string, string>} before @param {Map<string, string>} after */
export function changedPages(before, after) {
  return [...after]
    .filter(([url, date]) => {
      const previous = before.get(url);
      if (previous === undefined) return true;
      return !isDataPage(url) && date !== "" && date > previous;
    })
    .map(([url]) => url);
}

async function text(url) {
  const response = await fetch(url, { signal: AbortSignal.timeout(20_000) });
  if (!response.ok) throw new Error(`${url} answered HTTP ${response.status}`);
  return response.text();
}

async function livePages() {
  const index = await text(`${SITE}/sitemap-index.xml`);
  const sitemaps = [...index.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
  const files = await Promise.all(sitemaps.map(text));
  return new Map(files.flatMap((xml) => [...sitemapPages(xml)]));
}

async function builtPages(dist) {
  const directory = path.join(dist, "sitemaps");
  const names = (await readdir(directory)).filter((name) => name.endsWith(".xml"));
  const files = await Promise.all(
    names.map((name) => readFile(path.join(directory, name), "utf8")),
  );
  return new Map(files.flatMap((xml) => [...sitemapPages(xml)]));
}

async function submit(urls) {
  for (let start = 0; start < urls.length; start += BATCH) {
    const response = await fetch(ENDPOINT, {
      method: "POST",
      headers: { "content-type": "application/json; charset=utf-8" },
      body: JSON.stringify({
        host: new URL(SITE).host,
        key: KEY,
        keyLocation: `${SITE}/${KEY}.txt`,
        urlList: urls.slice(start, start + BATCH),
      }),
      signal: AbortSignal.timeout(30_000),
    });
    if (!response.ok) {
      throw new Error(`IndexNow answered HTTP ${response.status}`);
    }
  }
}

async function main([command, stateFile, dist]) {
  if (command === "save" && stateFile) {
    // A site that does not answer must not stop the deploy that may repair it.
    const pages = await livePages().catch((error) => {
      console.warn(`The live sitemaps were not read: ${error.message}`);
      return null;
    });
    await writeFile(stateFile, JSON.stringify(pages && [...pages]));
    console.log(`${pages?.size ?? 0} live pages saved`);
    return;
  }
  if (command === "submit" && stateFile && dist) {
    const saved = JSON.parse(await readFile(stateFile, "utf8"));
    if (!saved) {
      console.log("No live sitemap to compare with. Nothing was sent.");
      return;
    }
    const urls = changedPages(new Map(saved), await builtPages(dist));
    if (urls.length > 0) await submit(urls);
    console.log(`${urls.length} pages sent to IndexNow`);
    for (const url of urls.slice(0, 50)) console.log(url);
    return;
  }
  throw new Error("Usage: indexnow.mjs save STATE.json | submit STATE.json DIST");
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await main(process.argv.slice(2));
}
