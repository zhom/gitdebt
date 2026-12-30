import type { APIRoute } from "astro";
import { staticLogins } from "@/lib/build-catalog";

// Every emitted profile. The post-build SEO pass removes the ones whose page
// is `noindex`, so the final sitemap matches the indexable output.
export const GET: APIRoute = async ({ site }) => {
  const origin = (site ?? new URL("https://gitdebt.com")).href.replace(/\/$/, "");
  const urls = (await staticLogins())
    .map((login) => `  <url>\n    <loc>${origin}/${login}</loc>\n  </url>`)
    .join("\n");
  return new Response(
    `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls}
</urlset>
`,
    { headers: { "Content-Type": "application/xml; charset=utf-8" } },
  );
};
