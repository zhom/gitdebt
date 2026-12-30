/**
 * Related pages of one catalog: repositories or articles.
 *
 * Two entries are related when they share topics, and a topic counts for more
 * the fewer entries use it. The nearest entries in catalog order complete the
 * list, so each page links to its neighbours and every page in the catalog can
 * be reached from any other.
 */

export type RelatedInput = { slug: string; topics: readonly string[] };

/** Topics that say nothing about the subject. */
const NOISE = new Set(["hacktoberfest", "open-source", "open source", "opensource", "awesome", "github"]);
const NEIGHBOURS = 2;

export type RelatedIndex = (slug: string, count?: number) => string[];

export function buildRelatedIndex(catalog: readonly RelatedInput[]): RelatedIndex {
  const position = new Map(catalog.map((repo, index) => [repo.slug, index]));
  const byTopic = new Map<string, number[]>();
  catalog.forEach((repo, index) => {
    for (const topic of new Set(repo.topics)) {
      if (NOISE.has(topic)) continue;
      const members = byTopic.get(topic);
      if (members) members.push(index);
      else byTopic.set(topic, [index]);
    }
  });

  return (slug, count = 8) => {
    const self = position.get(slug);
    if (self === undefined) return [];

    const scores = new Map<number, number>();
    for (const topic of new Set(catalog[self].topics)) {
      const members = byTopic.get(topic) ?? [];
      const weight = Math.log(catalog.length / Math.max(1, members.length));
      for (const index of members) {
        if (index !== self) scores.set(index, (scores.get(index) ?? 0) + weight);
      }
    }
    const byRelevance = [...scores]
      .sort(([a, scoreA], [b, scoreB]) => scoreB - scoreA || a - b)
      .map(([index]) => index);

    const picked = new Set(byRelevance.slice(0, count - NEIGHBOURS));
    for (let step = 1; picked.size < count && step < catalog.length; step += 1) {
      for (const index of [self - step, self + step]) {
        if (index >= 0 && index < catalog.length && picked.size < count) picked.add(index);
      }
    }
    return [...picked].map((index) => catalog[index].slug);
  };
}
