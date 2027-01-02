import type { APIRoute } from "astro";

import { KEY_FACTS, SUMMARY } from "@/data/facts";
import { allDocs, docPath } from "@/lib/docs";
import { EXTENSION_STORES } from "@/lib/extension-links";
import { allGuides } from "@/lib/guides";
import { staticApiBase } from "@/lib/static-api-base";

/**
 * The index an agent reads first. Every link is to Markdown or JSON, and the
 * lists come from the collections, so a new document is listed by existing.
 */
export const prerender = true;

export const GET: APIRoute = async ({ site }) => {
  const origin = (site ?? new URL("https://gitdebt.com")).origin;
  const api = staticApiBase();
  const link = (title: string, href: string, note: string) =>
    `- [${title}](${href}): ${note}`;
  const page = (title: string, path: string, note: string) =>
    link(title, `${origin}${path}.md`, note);

  const docs = await allDocs();
  const guides = await allGuides();

  const body = [
    "# gitdebt",
    `> ${SUMMARY}`,
    KEY_FACTS.slice(1)
      .map((fact) => `- ${fact.term}: ${fact.text}`)
      .join("\n"),
    "## Start here",
    [
      ...docs.map((doc) =>
        page(
          doc.data.title,
          docPath(doc),
          doc.data.description,
        ),
      ),
      page("Pricing", "/pricing", "$0, one plan, and the request limits"),
      link("Skill", `${origin}/skill.md`, "install it with `npx skills add zhom/gitdebt`"),
    ].join("\n"),
    "## Data about a repository",
    [
      "Replace the capitals. Each address works for any public repository, also one that nobody asked for before: the first request reads its star history and returns it. Health figures can take longer. An answer with status 202 has no figures yet: wait for the seconds in `Retry-After`, then ask again.",
      "",
      link("Report", `${api}/api/md/OWNER/REPO`, "stars, growth records, health and README snippets"),
      link("User or organization", `${api}/api/md/LOGIN`, "totals over its public repositories"),
      link("Comparison", `${api}/api/md/vs/OWNER/REPO/OWNER/REPO`, "two repositories side by side"),
      link("Star history", `${api}/api/repos/OWNER/REPO/stars.json`, "stars per day as JSON"),
      link("Health", `${api}/api/repos/OWNER/REPO/health.json`, "commits, contributors, fix-labelled changes, TODO movement"),
      link("Leaderboard", `${api}/api/leaderboard.json`, "repositories by stars or by stars gained"),
    ].join("\n"),
    "## README images",
    [
      link("Every image", `${api}/api/md/badges`, "each chart, card and badge with its snippet and parameters"),
      link("Repair a README", `${api}/api/md/fix/OWNER/REPO`, "images that no longer load, and the command that replaces them"),
      page("GitHub bot", "/bot", "commands for `@gitdebt` in an issue or a pull request"),
    ].join("\n"),
    "## Guides",
    guides
      .map((guide) => page(guide.data.title, `/guides/${guide.id}`, guide.data.description))
      .join("\n"),
    "## Choose and compare",
    [
      page("Tools", "/tools", "what each page of gitdebt does"),
      page("Integrations", "/integrations", "VS Code, GitHub Actions, Renovate, n8n, the GitHub CLI, Shields.io and browsers"),
      page("Use cases", "/use-cases", "check a dependency, measure a launch, give an agent GitHub data"),
      page("Alternatives", "/alternatives", "tools that chart GitHub stars, contributors or activity, side by side"),
      page("README templates", "/templates", "README.md templates for a library, an application or a profile"),
      page("Glossary", "/glossary", "the terms of a report"),
      page("Star statistics", "/research/github-star-statistics", "how long repositories take to reach 1,000 and 10,000 stars"),
    ].join("\n"),
    "## Optional",
    [
      page("How gitdebt works", "/about", "where each figure comes from"),
      page("The robot", "/robot", "the gitdebt logo in 3D: README images, chat emojis and a file for 3D printers"),
      page("Articles", "/blog", "star history, README images and repository health"),
      page("Privacy", "/privacy", "what gitdebt stores"),
      page("Terms", "/terms", "the terms of use"),
      ...EXTENSION_STORES.map((store) =>
        link(`Extension for ${store.name}`, store.url, "star history on GitHub's own pages"),
      ),
      link("Source code", "https://github.com/zhom/gitdebt", "MIT license"),
      link("All docs in one file", `${origin}/llms-full.txt`, "quickstart, API, MCP server and FAQ"),
    ].join("\n"),
  ].join("\n\n");

  return new Response(`${body}\n`, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
};
