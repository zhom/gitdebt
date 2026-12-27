#!/usr/bin/env node
/**
 * "Add my repository".
 *
 *     reply   an issue was opened: answer with the repository's live images and
 *             the block to paste
 *     list    a maintainer accepted it: write the entry to COMMUNITY.md
 *
 * The issue is written by a stranger. Nothing from it reaches a shell, a file
 * or a comment before `parseSlug` has reduced it to `owner/repo`, and what is
 * published is the name GitHub answers with.
 *
 * The snippets come from the site's own catalog, so this cannot drift from
 * what /badges publishes.
 */

import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { bestEmbed, readmeLink, repoEmbedAssets } from "../../frontend/src/lib/readme-embeds.ts";

const API = "https://api.gitdebt.com";
const SITE = "https://gitdebt.com";
const MARKER = "<!-- gitdebt:add-repository -->";
const LIST = fileURLToPath(new URL("../../COMMUNITY.md", import.meta.url));

/** `owner/repo` from what people paste, or null. */
export function parseSlug(value) {
  const match = value
    .trim()
    .match(
      /^(?:https?:\/\/)?(?:www\.)?(?:github\.com\/)?([a-z\d](?:[a-z\d-]{0,37}[a-z\d])?)\/([\w.-]{1,100}?)(?:\.git)?\/?$/i,
    );
  return match && !/^\.+$/.test(match[2]) ? `${match[1]}/${match[2]}` : null;
}

/** The answer under one heading of an issue form. */
export function field(body, heading) {
  const lines = (body ?? "").split(/\r?\n/);
  const start = lines.findIndex((line) => line.trim() === `### ${heading}`);
  if (start === -1) return "";
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith("### "));
  return rest.slice(0, end === -1 ? undefined : end).join("\n").trim();
}

export function replyFor(slug) {
  const link = readmeLink(SITE, `/${slug}`);
  const assets = repoEmbedAssets(slug);
  const block = ["contributor-grid", "panel"]
    .map((id) => bestEmbed(API, assets.find((asset) => asset.id === id), link))
    .join("\n\n");
  return `${MARKER}
These are the live images of \`${slug}\`. A first read can take a few minutes. The images say so until then, and fill in on their own.

${block}

To put this in your README, copy the block, open [your README](https://github.com/${slug}/edit/HEAD/README.md) and paste it. No account, token or Action is needed.

\`\`\`\`html
${block}
\`\`\`\`

[More images](${SITE}/badges?repo=${slug}&ref=readme). We review this issue for the [community list](https://github.com/zhom/gitdebt/blob/main/COMMUNITY.md).`;
}

/** The list with `slug` in it, in alphabetical order, or null if it is there. */
export function withEntry(markdown, slug) {
  const entry = (name) =>
    `- [![${name}](${API}/api/repos/${name}/badge.svg?metrics=stars,forks)](${readmeLink(SITE, `/${name}`)}) [${name}](https://github.com/${name})`;
  const [head, ...rest] = markdown.split(/^(?=- \[!\[)/m);
  const names = rest.map((line) => line.match(/^- \[!\[([^\]]+)\]/)[1]);
  if (names.some((name) => name.toLowerCase() === slug.toLowerCase())) return null;
  names.push(slug);
  names.sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase(), "en"));
  return `${head}${names.map((name) => `${entry(name)}\n`).join("")}`;
}

async function github(path, options = {}) {
  const response = await fetch(`https://api.github.com${path}`, {
    ...options,
    headers: {
      Accept: "application/vnd.github+json",
      Authorization: `Bearer ${process.env.GITHUB_TOKEN}`,
      "X-GitHub-Api-Version": "2022-11-28",
    },
    signal: AbortSignal.timeout(20_000),
  });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`GitHub answered ${response.status} for ${path}`);
  return response.json();
}

async function main(command) {
  const event = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, "utf8"));
  const { issue, repository } = event;
  const slug = parseSlug(field(issue.body, "Repository"));
  const found = slug ? await github(`/repos/${slug}`) : null;
  const usable = found && !found.private && !found.fork && !found.disabled;

  if (command === "reply") {
    const body = usable
      ? replyFor(found.full_name)
      : `${MARKER}\nThis is not a public repository that we can read. Forks are not listed. Open a new issue with the name as \`owner/repo\`.`;
    // Queue the first read, so that the images in the reply have data sooner.
    if (usable) await fetch(`${API}/api/repos/${found.full_name}/progress.json`).catch(() => {});
    await github(`/repos/${repository.full_name}/issues/${issue.number}/comments`, {
      method: "POST",
      body: JSON.stringify({ body }),
    });
    return;
  }

  if (!usable) throw new Error("The issue does not name a public repository.");
  const next = withEntry(readFileSync(LIST, "utf8"), found.full_name);
  if (next) writeFileSync(LIST, next);
  // The person who sent the repository is the author of its entry.
  appendFileSync(
    process.env.GITHUB_OUTPUT,
    `changed=${next ? "true" : "false"}\nauthor=${issue.user.login} <${issue.user.id}+${issue.user.login}@users.noreply.github.com>\n`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv[2]);
