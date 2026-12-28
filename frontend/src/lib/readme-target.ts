/**
 * What the README checker takes: a GitHub login, a repository, or the address
 * of either one. A login means its profile README, which GitHub keeps in the
 * repository named after the account.
 *
 * Pure, so `scripts/readme-target.test.mjs` runs it under `node --test`.
 */

export type ReadmeTarget = { owner: string; repo: string; profile: boolean };

const LOGIN = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?$/;
const REPO = /^[A-Za-z0-9._-]{1,100}$/;

export function readmeTarget(value: string): ReadmeTarget | null {
  const path = value
    .trim()
    .replace(/^@/, "")
    .replace(/^(?:https?:\/\/)?(?:www\.)?github\.com\//i, "")
    .replace(/[?#].*$/, "")
    .replace(/^\/+|\/+$/g, "");
  const [owner, second] = path.split("/");
  if (!owner || !LOGIN.test(owner)) return null;
  const repo = (second ?? owner).replace(/\.git$/, "");
  if (!REPO.test(repo) || repo === "." || repo === "..") return null;
  return { owner, repo, profile: owner.toLowerCase() === repo.toLowerCase() };
}

/** One line for a coding agent. Everything else is behind the address. */
export function agentLine(apiBase: string, target: ReadmeTarget): string {
  return `Read ${apiBase}/api/md/fix/${target.owner}/${target.repo} and repair the README of ${target.owner}/${target.repo}.`;
}

export function patchCommand(apiBase: string, target: ReadmeTarget): string {
  return `curl -fsSL ${apiBase}/api/readme/${target.owner}/${target.repo}/fix.patch | git apply --allow-empty`;
}
