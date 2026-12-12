/**
 * What the lookup field accepts, and what it suggests.
 *
 * One entry names one repository and opens its report. Several, separated by
 * commas or spaces, open the comparison of all of them. Each one is read the
 * way `parseRepoSlug` reads a pasted address, so a GitHub URL, a clone URL and
 * a bare `owner/repo` all mean the same repository.
 *
 * Suggestions come from the build catalog, fetched once as `/repos.json`, and
 * are ranked here without a request per keystroke.
 *
 * Pure, so `scripts/repo-lookup.test.mjs` runs it under `node --test`.
 */

import { parseRepoSlug } from "./repo-slug.ts";

/** The most repositories one comparison draws. */
export const MAX_COMPARED = 8;

export type Lookup =
  | { kind: "empty" }
  | { kind: "invalid"; entry: string }
  | { kind: "repo"; slug: string }
  | { kind: "compare"; slugs: string[] };

/** The entries in a field value: split on commas and whitespace. */
export function lookupEntries(value: string): string[] {
  return value.split(/[\s,]+/).filter(Boolean);
}

export function parseLookup(value: string): Lookup {
  const entries = lookupEntries(value);
  if (entries.length === 0) return { kind: "empty" };
  const slugs: string[] = [];
  for (const entry of entries) {
    const slug = parseRepoSlug(entry)?.toLowerCase();
    if (!slug) return { kind: "invalid", entry };
    if (!slugs.includes(slug)) slugs.push(slug);
  }
  return slugs.length === 1
    ? { kind: "repo", slug: slugs[0] }
    : { kind: "compare", slugs: slugs.slice(0, MAX_COMPARED) };
}

/** The comparison of `slugs`, in the order given. */
export function compareHref(slugs: readonly string[]): string {
  return `/compare?repos=${encodeURIComponent(slugs.join(","))}`;
}

export function lookupHref(lookup: Extract<Lookup, { kind: "repo" | "compare" }>): string {
  if (lookup.kind === "compare") return compareHref(lookup.slugs);
  const [owner, repo] = lookup.slug.split("/");
  return `/${encodeURIComponent(owner)}/${encodeURIComponent(repo)}`;
}

/**
 * Catalog slugs that match `query`, best first.
 *
 * An exact slug, then an exact repository name, then a slug prefix (an owner
 * prefix is one), then a repository-name prefix, then any substring. Within a
 * rank the catalog's own order holds, and the catalog lists the curated
 * repositories first, so `react` offers `facebook/react` before a fork.
 */
export function suggestRepos(
  catalog: readonly string[],
  query: string,
  limit = 6,
): string[] {
  const needle = query
    .trim()
    .toLowerCase()
    .replace(/^(?:https?:\/\/)?(?:www\.)?github\.com\//, "");
  if (needle.length < 2) return [];
  const ranked: { slug: string; rank: number; index: number }[] = [];
  catalog.forEach((slug, index) => {
    const name = slug.slice(slug.indexOf("/") + 1);
    const rank =
      slug === needle
        ? 0
        : name === needle
          ? 1
          : slug.startsWith(needle)
            ? 2
            : name.startsWith(needle)
              ? 3
              : slug.includes(needle)
                ? 4
                : -1;
    if (rank >= 0) ranked.push({ slug, rank, index });
  });
  ranked.sort((a, b) => a.rank - b.rank || a.index - b.index);
  return ranked.slice(0, limit).map((item) => item.slug);
}
