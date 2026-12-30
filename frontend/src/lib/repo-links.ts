/**
 * Where a repository's report opens.
 *
 * Only repositories in the build catalog have a page of their own. The address
 * of any other one draws the live report too, but with HTTP status 404, so a
 * link in built HTML goes to `/report` for it. `unpublished` names those
 * repositories; an empty list means nobody checked, as in the live shells.
 */
export function reportHref(slug: string, unpublished: readonly string[] = []): string {
  return unpublished.includes(slug) ? `/report?repo=${slug}` : `/${slug}`;
}

/** The link attributes for a repository. `/report` is one page, not thousands. */
export function reportLink(
  slug: string,
  unpublished: readonly string[] = [],
): { href: string; rel?: "nofollow" } {
  const href = reportHref(slug, unpublished);
  return href.startsWith("/report") ? { href, rel: "nofollow" } : { href };
}
