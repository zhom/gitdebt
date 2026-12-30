/**
 * What a page answers to a reader that is not a browser.
 *
 * A client that asks for `text/markdown` gets the page's Markdown copy in
 * place of its HTML. An address that no page has gets the 404 page with the
 * closest real pages written into it, so a reader that runs no script still
 * learns where to go.
 */
import {
  hasLiveMarkdown,
  markdownHref,
} from "../src/lib/static-routing.mjs";
import { BODY, HEADING, PROSE_LINK } from "../src/components/style-tokens.ts";

export type Assets = { fetch(request: Request): Promise<Response> };

type Page = { path: string; title: string; description: string };

/** Where `404.astro` leaves room for the list. */
export const CLOSEST_SLOT = '<div id="closest-pages"></div>';

const MOST = 10;

/** The answer for this reader. Any answer but an HTML page passes unchanged. */
export async function forReader(
  request: Request,
  response: Response,
  assets: Assets,
): Promise<Response> {
  const isRead = request.method === "GET" || request.method === "HEAD";
  const type = response.headers.get("content-type") ?? "";
  if (!isRead || !type.startsWith("text/html")) return response;
  const url = new URL(request.url);

  if (request.headers.get("accept")?.includes("text/markdown")) {
    return markdownCopy(request, response, url, assets);
  }
  // A missing repository or login is not a wrong address: the 404 page renders
  // its live report.
  if (response.status === 404 && !hasLiveMarkdown(url.pathname)) {
    return withClosestPages(request, response, url, assets);
  }
  return response;
}

async function markdownCopy(
  request: Request,
  response: Response,
  url: URL,
  assets: Assets,
): Promise<Response> {
  const copy = markdownHref(url.pathname, { site: url.origin, api: url.origin });
  if (response.ok && !hasLiveMarkdown(url.pathname)) {
    const file = await assets.fetch(new Request(copy, { method: request.method }));
    const headers = new Headers(file.headers);
    headers.set("vary", "Accept");
    return new Response(file.body, { status: file.status, headers });
  }
  // `_redirects` knows who renders the rest: the API, for a repository and for
  // the notice of an address that does not exist.
  return new Response(null, {
    status: 302,
    headers: { location: `${url.pathname}.md`, vary: "Accept" },
  });
}

async function withClosestPages(
  request: Request,
  response: Response,
  url: URL,
  assets: Assets,
): Promise<Response> {
  const listing = await assets.fetch(new Request(new URL("/pages.json", url)));
  if (!listing.ok) return response;
  const { pages } = (await listing.json()) as { pages: Page[] };
  const closest = closestPages(url.pathname, pages);
  if (closest.length === 0) return response;

  const headers = new Headers(response.headers);
  headers.delete("content-length");
  headers.delete("etag");
  if (request.method === "HEAD") {
    return new Response(null, { status: 404, headers });
  }
  const html = (await response.text()).replace(CLOSEST_SLOT, () => list(closest));
  return new Response(html, { status: 404, headers });
}

function list(pages: Page[]): string {
  const items = pages.map(
    (page) =>
      `<li class="${BODY}"><a href="${escape(page.path)}" class="${PROSE_LINK} text-ink">` +
      `${escape(page.title)}</a><span class="block">${escape(page.description)}</span></li>`,
  );
  return (
    `<div id="closest-pages" class="mt-16"><h2 class="${HEADING}">Closest pages</h2>` +
    `<ul role="list" class="mt-6 grid gap-x-12 gap-y-3 sm:grid-cols-2">${items.join("")}</ul></div>`
  );
}

const ESCAPES: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
};

function escape(value: string): string {
  return value.replace(/[&<>"]/g, (character) => ESCAPES[character] ?? character);
}

function words(text: string): Set<string> {
  return new Set(
    text
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter((word) => word && !["md", "html", "json"].includes(word)),
  );
}

/** 1 for the same word, less for a shared beginning of three letters or more. */
function likeness(wanted: string, candidate: string): number {
  if (wanted === candidate) return 1;
  let shared = 0;
  while (shared < wanted.length && wanted[shared] === candidate[shared]) shared += 1;
  return shared >= 3 ? shared / Math.max(wanted.length, candidate.length) : 0;
}

/**
 * The pages whose address and title answer the wanted address best. The API
 * ranks the same way for a Markdown reader (`backend/src/site_pages.rs`).
 */
export function closestPages(pathname: string, pages: Page[]): Page[] {
  const wanted = [...words(pathname)];
  return pages
    .map((page) => {
      const has = [...words(`${page.path} ${page.title}`)];
      const score = wanted.reduce(
        (sum, word) => sum + Math.max(0, ...has.map((other) => likeness(word, other))),
        0,
      );
      // Of two equal answers, the shorter text says it more exactly.
      return { page, score: score - has.length / 1_000 };
    })
    .filter(({ score }) => score >= 0.5)
    .sort((a, b) => b.score - a.score)
    .slice(0, MOST)
    .map(({ page }) => page);
}
