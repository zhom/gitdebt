import type { APIRoute } from "astro";

import { CATEGORIES } from "@/data/categories";
import { loadBuildCatalog } from "@/lib/build-catalog";

/**
 * The lookup's suggestion list: every repository this build published a page
 * for, curated ones first, as one static file. The field fetches it once on
 * focus and ranks it in the browser, so typing never issues a request.
 */
export const GET: APIRoute = async () => {
  const published = new Set((await loadBuildCatalog()).map((repo) => repo.slug));
  const curated = [...new Set(CATEGORIES.flatMap((category) => category.repos))].filter(
    (slug) => published.has(slug),
  );
  const first = new Set(curated);
  const rest = [...published].filter((slug) => !first.has(slug));
  return new Response(JSON.stringify({ repos: [...curated, ...rest] }), {
    headers: { "content-type": "application/json" },
  });
};
