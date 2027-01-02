/** The markup readers that the build audits share. */

const ENTITIES = {
  "&amp;": "&",
  "&lt;": "<",
  "&gt;": ">",
  "&quot;": '"',
  "&apos;": "'",
  "&#39;": "'",
};

/**
 * One pass over the text, so the result of one entity is never read as the
 * start of the next: `&amp;lt;` is the text `&lt;`, not `<`.
 */
export function decodeEntities(value) {
  return value.replace(
    /&(?:amp|lt|gt|quot|apos|#39);/g,
    (entity) => ENTITIES[entity],
  );
}

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function tags(html, tagName) {
  return [
    ...html.matchAll(new RegExp(`<${escapeRegExp(tagName)}\\b[^>]*>`, "gi")),
  ].map((match) => match[0]);
}

export function attribute(tag, name) {
  const match = tag.match(
    new RegExp(
      `(?:^|\\s)${escapeRegExp(name)}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`,
      "i",
    ),
  );
  return match
    ? decodeEntities(match[1] ?? match[2] ?? match[3] ?? "")
    : null;
}

export function metaContent(html, key, value) {
  const target = value.toLowerCase();
  for (const tag of tags(html, "meta")) {
    if (attribute(tag, key)?.toLowerCase() === target) {
      return attribute(tag, "content");
    }
  }
  return null;
}

/** A `<title>` holds text only: a browser shows a tag in it as written. */
export function titleText(html) {
  const match = html.match(/<title\b[^>]*>([\s\S]*?)<\/title>/i);
  return match ? decodeEntities(match[1]).trim() : null;
}
