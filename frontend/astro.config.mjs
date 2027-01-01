// @ts-check
import fs from "node:fs/promises";
import { defineConfig } from "astro/config";
import react from "@astrojs/react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";
import { writePageMarkdown } from "./src/lib/agent-pages.mjs";

/**
 * The API origin Vite resolved for this build, i.e. the exact value
 * `staticApiBase()` bakes into `og:image`, chart, badge and
 * `<link rel="alternate">` URLs. Captured from Vite rather than re-read from
 * `process.env` so `.env` files, `--mode` overrides and shell exports all
 * resolve identically; the two documented agent entry points
 * (`<link rel="alternate">` and `/{path}.md`) must never point at different
 * backends.
 * @type {string | null}
 */
let resolvedApiBase = null;
// Defaults to the strict reading: if the capture plugin never ran we know
// nothing about this build, and guessing a localhost origin would ship a
// `_redirects` that points production at a developer's machine.
let productionBuild = true;

const captureApiBase = {
  name: "gitdebt:capture-api-base",
  /** @param {{ env: Record<string, unknown>; isProduction: boolean }} config */
  configResolved(config) {
    const configured = config.env.PUBLIC_API_BASE;
    resolvedApiBase =
      typeof configured === "string" && configured ? configured : null;
    productionBuild = config.isProduction;
  },
};

function apiBaseForRedirects() {
  if (resolvedApiBase) return resolvedApiBase.replace(/\/+$/, "");
  if (productionBuild) {
    throw new Error(
      "PUBLIC_API_BASE is not set. Cloudflare's `_redirects` sends " +
        "`/{path}.md` to the API at build time; export PUBLIC_API_BASE " +
        "(e.g. https://api.gitdebt.com) before `astro build`.",
    );
  }
  return "http://localhost:8787";
}

/**
 * Addresses that agents and people try and that were never pages here, each
 * with the page that answers the question. Their first segments are reserved
 * in `static-routing.mjs`, so none of them hides a GitHub login's profile.
 */
const GUESSED_ADDRESSES = [
  ["/api", "/docs/api"],
  ["/docs/quickstart", "/docs"],
  ["/documentation", "/docs"],
  ["/documentation.md", "/docs.md"],
  ["/faq", "/#faq"],
  ["/mcp", "/docs/mcp"],
  ["/quickstart", "/docs"],
];

/**
 * The only source of `_redirects`. It cannot live in `public/` because the
 * Markdown destinations have to carry the per-deploy API origin, and it cannot
 * be an Astro endpoint because `src/pages/` skips every `_`-prefixed entry.
 * @param {string} apiBase
 * @param {string[]} markdownPages Site paths that have a built `.md` file.
 */
function pagesRedirects(apiBase, markdownPages) {
  const copies = markdownPages.map((page) => {
    const file = `${page === "/" ? "/index" : page}.md`;
    return `${file} ${file} 200`;
  });
  return `/about/ /about 301
/alternatives/ /alternatives 301
/badges/ /badges 301
/blog/ /blog 301
/bot/ /bot 301
/compare/ /compare 301
/docs/ /docs 301
/fix/ /fix 301
/glossary/ /glossary 301
/guides/ /guides 301
/in-tweet/ /in-tweet 301
/integrations/ /integrations 301
/leaderboard/ /leaderboard 301
/pricing/ /pricing 301
/report/ /report 301
/robot/ /robot 301
/privacy/ /privacy 301
/profile/ /profile 301
/templates/ /templates 301
/terms/ /terms 301
/tools/ /tools 301
/use-cases/ /use-cases 301
${GUESSED_ADDRESSES.map(([from, to]) => `${from} ${to} 301`).join("\n")}
# The built Markdown copies. A redirect is matched before the asset lookup, so
# without a rule of its own each file would be shadowed by \`/*.md\` below. A
# rewrite to itself serves the file. These rules are static and have to stay
# above the first placeholder rule: Cloudflare stops classifying rules as
# static once it has seen a dynamic one, and only static rules are matched
# ahead of every splat.
${copies.join("\n")}
/skill.md /skill.md 200
/u/:login/ /:login 301
/u/:login /:login 301
/:first/:second/ /:first/:second 301
/vs/:owner1/:repo1/:owner2/:repo2/ /vs/:owner1/:repo1/:owner2/:repo2 301
# Every other Markdown address is rendered live by the API: repositories,
# logins, comparisons and categories, and the notice for a path that does not
# exist. Declared after \`/u/:login\` so a legacy \`/u/{login}.md\` canonicalizes
# to \`/{login}.md\` first and reaches \`/api/md/{login}\`, not \`/api/md/u/{login}\`.
/*.md ${apiBase}/api/md/:splat 302
`;
}

/** @type {import("astro").AstroIntegration} */
const emitAgentPages = {
  name: "gitdebt:agent-pages",
  hooks: {
    "astro:build:done": async ({ dir, logger }) => {
      const apiBase = apiBaseForRedirects();
      const pages = await writePageMarkdown(fileURLToPath(dir));
      await fs.writeFile(
        new URL("./_redirects", dir),
        pagesRedirects(
          apiBase,
          pages.map((page) => page.path),
        ),
        "utf8",
      );
      logger.info(
        `${pages.length} pages have a .md copy, the rest resolve to ${apiBase}/api/md/`,
      );
    },
  },
};

export default defineConfig({
  output: "static",
  build: {
    // The host serves `route.html` at `/route`. Directory output would
    // normalize `/route` to `/route/`, fighting our no-trailing-slash canonicals.
    format: "file",
    // Most of a page's time is a wait for the API. The repository reads keep
    // their own pace (`build-repo-snapshot.ts`).
    concurrency: 4,
  },
  integrations: [react(), emitAgentPages],
  site: process.env.PUBLIC_SITE_URL ?? "https://gitdebt.com",
  trailingSlash: "never",
  prerenderConflictBehavior: "error",
  security: {
    csp: {
      directives: [
        "default-src 'self'",
        "base-uri 'self'",
        "connect-src 'self' https:",
        "font-src 'self' data:",
        "form-action 'self'",
        // Google's preferred-source library talks to its own service frame.
        "frame-src https://news.google.com",
        "img-src 'self' data: https:",
        "manifest-src 'self'",
        "object-src 'none'",
        "worker-src 'self' blob:",
      ],
      // Google's publisher library for the preferred-source button
      // (`src/lib/preferred-source.ts`), loaded by the page's own script, and
      // the Micaforge visit counter in `BaseHead.astro`.
      scriptDirective: {
        resources: ["'self'", "https://news.google.com", "https://api.micaforge.com"],
      },
      styleDirective: {
        resources: [
          { resource: "'self'", kind: "element" },
          { resource: "'unsafe-inline'", kind: "attribute" },
        ],
        // The one `<style>` Google's preferred-source library injects. A new
        // library version that changes it is blocked again, not loosened:
        // re-hash the element it injects and replace this value (last done
        // December 2026).
        hashes: [
          {
            hash: "sha256-osjlH7/NDSv2ib+CuSEqCPxvyu9xbogdOyU6ec01KRs=",
            kind: "element",
          },
        ],
      },
    },
  },
  markdown: {
    syntaxHighlight: false,
  },
  vite: {
    plugins: [tailwindcss(), captureApiBase],
    build: {
      minify: "oxc",
      cssMinify: "lightningcss",
      sourcemap: false,
    },
  },
  server: {
    port: 14321,
  },
});
