import { defaultHandlers, toMdast } from "hast-util-to-mdast";
import rehypeParse from "rehype-parse";
import remarkGfm from "remark-gfm";
import remarkStringify from "remark-stringify";
import { unified } from "unified";
import { visit } from "unist-util-visit";

/**
 * A built page as Markdown, for readers that run no script and want no markup.
 *
 * The input is the page's own HTML, so a page cannot say one thing to a person
 * and another to an agent, and a new page needs no second renderer. Only
 * `<main>` is read. `data-mdast="ignore"` on an element leaves it out.
 */

/**
 * Elements that are chrome or drawing: nothing in them is text to read.
 * `<noscript>` stays: it is written for exactly this reader.
 */
const DROPPED = new Set([
  "button",
  "form",
  "iframe",
  "input",
  "link",
  "meta",
  "script",
  "select",
  "style",
  "svg",
  "template",
  "textarea",
]);

const isElement = (node) => node?.type === "element";

function isDropped(node) {
  if (!isElement(node)) return false;
  const { ariaHidden, ariaLabel, dataMdast } = node.properties ?? {};
  return (
    DROPPED.has(node.tagName) ||
    dataMdast === "ignore" ||
    ariaHidden === "true" ||
    (node.tagName === "nav" && ariaLabel === "Breadcrumb")
  );
}

const isInline = (node) =>
  isElement(node) && ["a", "code", "span", "time"].includes(node.tagName);

/**
 * Drops what is not text, and puts a space between inline elements that only
 * the page's CSS keeps apart. Code keeps its exact characters.
 */
function prune(node) {
  if (!node.children || node.tagName === "pre") return;
  const kept = node.children.filter(
    (child) => child.type !== "comment" && !isDropped(child),
  );
  node.children = kept.flatMap((child, index) =>
    isInline(child) && isInline(kept[index - 1])
      ? [{ type: "text", value: " " }, child]
      : [child],
  );
  for (const child of node.children) prune(child);
}

function find(node, test) {
  if (test(node)) return node;
  for (const child of node.children ?? []) {
    const hit = find(child, test);
    if (hit) return hit;
  }
  return null;
}

/** The name of a fact, and what parts it from its text. A question has a mark. */
function term(children) {
  const last = children.at(-1);
  const closed = last?.type === "text" && /[?:.!]\s*$/.test(last.value);
  return [
    { type: "strong", children },
    { type: "text", value: closed ? " " : ": " },
  ];
}

/** A `<dl>` is a list of named facts: one item per term, its text after it. */
function definitionList(state, node) {
  const items = [];
  const collect = (parent) => {
    for (const child of parent.children ?? []) {
      if (!isElement(child)) continue;
      if (child.tagName === "dt") {
        items.push({
          type: "listItem",
          spread: false,
          children: [
            {
              type: "paragraph",
              children: term(phrasing(state, child)),
            },
          ],
        });
      } else if (child.tagName === "dd" && items.length > 0) {
        const line = items.at(-1).children[0].children;
        if (line.length > 2) line.push({ type: "text", value: " " });
        line.push(...phrasing(state, child));
      } else {
        collect(child);
      }
    }
  };
  collect(node);
  const list = { type: "list", ordered: false, spread: false, children: items };
  state.patch(node, list);
  return list;
}

/** The inline content of a node, with block boundaries reduced to a space. */
function phrasing(state, node) {
  const out = [];
  const flatten = (child) => {
    if (["paragraph", "heading", "listItem", "list"].includes(child.type)) {
      if (out.length > 0) out.push({ type: "text", value: " " });
      child.children.forEach(flatten);
    } else {
      out.push(child);
    }
  };
  state.all(node).forEach(flatten);
  return out;
}

const heading = (state, node) => {
  const result = defaultHandlers.h2(state, node);
  result.depth = Number(node.tagName.slice(1));
  // A line break in a display heading is layout. Markdown headings are one line.
  visit(result, "break", (_, index, parent) => {
    parent.children[index] = { type: "text", value: " " };
  });
  return result;
};

function canonicalUrl(head) {
  const link = find(
    head,
    (node) =>
      isElement(node) &&
      node.tagName === "link" &&
      node.properties?.rel?.includes("canonical"),
  );
  return link?.properties.href ?? null;
}

/**
 * The copy is read away from the site, so no address in it is relative. A link
 * to another page leads to that page's own copy.
 */
function address(node, canonical) {
  if (/^(?!https?:)[a-z][a-z0-9+.-]*:/i.test(node.url)) return node.url;
  const url = new URL(node.url, canonical);
  const isPage =
    node.type === "link" &&
    url.origin === new URL(canonical).origin &&
    url.pathname !== "/" &&
    !url.search &&
    !/\.[a-z0-9]+$/i.test(url.pathname);
  if (isPage) url.pathname += ".md";
  return url.href;
}

/**
 * @param {string} html A complete built page.
 * @returns {string} Its Markdown, ending in one newline.
 */
export function pageMarkdown(html) {
  const document = unified().use(rehypeParse).parse(html);
  const canonical = canonicalUrl(document);
  const main = find(document, (node) => isElement(node) && node.tagName === "main");
  if (!canonical || !main) {
    throw new Error("A page needs a canonical link and a <main> to have a Markdown copy.");
  }
  prune(main);

  const tree = toMdast(
    { type: "root", children: [main] },
    { handlers: { dl: definitionList, h1: heading, h2: heading, h3: heading } },
  );

  visit(tree, ["link", "image", "definition"], (node) => {
    node.url = address(node, canonical);
  });

  const title = tree.children.findIndex(
    (node) => node.type === "heading" && node.depth === 1,
  );
  if (title === -1) {
    throw new Error(`${canonical} has no <h1>, so its Markdown copy has no title.`);
  }
  const [h1] = tree.children.splice(title, 1);
  const write = (children) =>
    unified()
      .use(remarkGfm)
      .use(remarkStringify, { bullet: "-", rule: "-", listItemIndent: "one" })
      .stringify({ type: "root", children });
  return `${write([h1])}\nCanonical HTML: ${canonical}\n\n${write(tree.children)}`;
}
