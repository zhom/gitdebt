import type { APIRoute } from "astro";
import { CATEGORIES } from "@/data/categories";
import { postDay, publishedPosts } from "@/lib/blog";
import { allGuides } from "@/lib/guides";
import { allAlternatives, allIntegrations, allUseCases } from "@/lib/reference";
import { staticComparisonPaths } from "@/lib/build-catalog";

// The pages this repository writes. Repository reports and profiles have
// sitemaps of their own.
export const prerender = true;

function resolveSite(astroSite: URL | undefined): string {
  const fromEnv = import.meta.env.PUBLIC_SITE_URL as string | undefined;
  const base = astroSite?.href ?? fromEnv ?? "https://gitdebt.com";
  return base.replace(/\/$/, "");
}

type SitemapPage = {
  path: string;
  changefreq: string;
  priority: string;
  lastmod?: string;
};

const PAGES: SitemapPage[] = [
  { path: "/", changefreq: "weekly", priority: "1.0" },
  { path: "/compare", changefreq: "weekly", priority: "0.8" },
  { path: "/leaderboard", changefreq: "daily", priority: "0.8" },
  { path: "/badges", changefreq: "weekly", priority: "0.8" },
  { path: "/fix", changefreq: "weekly", priority: "0.8" },
  { path: "/bot", changefreq: "monthly", priority: "0.6" },
  { path: "/robot", changefreq: "yearly", priority: "0.4" },
  // Listed even while the blog is empty: the empty index is `noindex`, and the
  // post-build SEO pass prunes it from the sitemap until a post exists.
  { path: "/blog", changefreq: "weekly", priority: "0.6" },
  { path: "/docs", changefreq: "monthly", priority: "0.7" },
  { path: "/docs/api", changefreq: "monthly", priority: "0.7" },
  { path: "/docs/cli", changefreq: "monthly", priority: "0.7" },
  { path: "/docs/mcp", changefreq: "monthly", priority: "0.7" },
  { path: "/pricing", changefreq: "yearly", priority: "0.5" },
  { path: "/tools", changefreq: "monthly", priority: "0.8" },
  { path: "/alternatives", changefreq: "monthly", priority: "0.7" },
  { path: "/integrations", changefreq: "monthly", priority: "0.8" },
  { path: "/use-cases", changefreq: "monthly", priority: "0.7" },
  { path: "/templates", changefreq: "monthly", priority: "0.7" },
  { path: "/glossary", changefreq: "monthly", priority: "0.6" },
  {
    path: "/research/fastest-growing-github-repositories-2026",
    changefreq: "yearly",
    priority: "0.8",
    lastmod: "2026-12-30",
  },
  { path: "/research/github-star-statistics", changefreq: "yearly", priority: "0.7" },
  { path: "/about", changefreq: "monthly", priority: "0.5" },
  { path: "/privacy", changefreq: "yearly", priority: "0.3" },
  { path: "/terms", changefreq: "yearly", priority: "0.3" },
  ...CATEGORIES.map((c) => ({
    path: `/compare/${c.slug}`,
    changefreq: "weekly",
    priority: "0.7",
  })),
  ...staticComparisonPaths().map(({ params }) => ({
    path: `/vs/${params.owner1}/${params.repo1}/${params.owner2}/${params.repo2}`,
    changefreq: "weekly",
    priority: "0.6",
  })),
];

export const GET: APIRoute = async ({ site }) => {
  const SITE = resolveSite(site);
  // Drafts have no page, so they have no entry either.
  const postPages: SitemapPage[] = (await publishedPosts()).map((post) => ({
    path: `/blog/${post.id}`,
    changefreq: "monthly",
    priority: "0.6",
    lastmod: postDay(post.data.updatedDate ?? post.data.publishDate),
  }));
  const guides = await allGuides();
  const guidePages: SitemapPage[] = guides.map((guide) => ({
    path: `/guides/${guide.id}`,
    changefreq: "monthly",
    priority: "0.7",
    lastmod: postDay(guide.data.updatedDate),
  }));
  const guideIndex: SitemapPage = {
    path: "/guides",
    changefreq: "monthly",
    priority: "0.7",
    lastmod: guidePages.map((page) => page.lastmod ?? "").sort().at(-1),
  };
  const referencePages: SitemapPage[] = [
    ...(await allAlternatives()).map((entry) => ({ base: "/alternatives", entry })),
    ...(await allIntegrations()).map((entry) => ({ base: "/integrations", entry })),
    ...(await allUseCases()).map((entry) => ({ base: "/use-cases", entry })),
  ].map(({ base, entry }) => ({
    path: `${base}/${entry.id}`,
    changefreq: "monthly",
    priority: "0.7",
    lastmod: postDay(entry.data.updatedDate),
  }));
  const pages: SitemapPage[] = [
    ...PAGES,
    ...referencePages,
    guideIndex,
    ...guidePages,
    ...postPages,
  ];

  const urls = pages.map(
    (p) => `  <url>
    <loc>${SITE}${p.path}</loc>${p.lastmod ? `\n    <lastmod>${p.lastmod}</lastmod>` : ""}
    <changefreq>${p.changefreq}</changefreq>
    <priority>${p.priority}</priority>
  </url>`,
  ).join("\n");

  const body = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls}
</urlset>
`;

  return new Response(body, {
    status: 200,
    headers: {
      "Content-Type": "application/xml; charset=utf-8",
    },
  });
};
