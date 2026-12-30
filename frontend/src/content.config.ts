import { existsSync, readdirSync } from "node:fs";
import { defineCollection } from "astro:content";
import { glob, type Loader } from "astro/loaders";
import { z } from "astro/zod";

/**
 * The blog: one Markdown file per article, committed by an external publisher.
 *
 * The contract a publisher writes against is the file path and the front
 * matter below, nothing else. `src/content/blog/{slug}.md` is published at
 * `/blog/{slug}`; the slug comes from the file name alone, so a `slug` key in
 * the front matter cannot move a post to a URL its file name does not state.
 * Keys the schema does not name are kept rather than refused, because the
 * publisher may add metadata this site has no use for yet.
 */

const BLOG_BASE = "./src/content/blog";

const DATE_ONLY = /^(\d{4})-(\d{2})-(\d{2})$/;
const RFC3339 =
  /^\d{4}-\d{2}-\d{2}[Tt ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:[Zz]|[+-]\d{2}:\d{2})$/;

function isCalendarDate(value: string): boolean {
  const match = DATE_ONLY.exec(value);
  if (!match) return false;
  const [year, month, day] = match.slice(1).map(Number);
  const date = new Date(Date.UTC(year, month - 1, day));
  return (
    date.getUTCFullYear() === year &&
    date.getUTCMonth() === month - 1 &&
    date.getUTCDate() === day
  );
}

/**
 * A publish or update date, normalised to a string.
 *
 * YAML turns an unquoted `2026-10-12` (and an unquoted timestamp) into a Date
 * before the schema sees it, while a quoted one stays a string, so both shapes
 * are accepted. A date-only value stays `YYYY-MM-DD`; a timestamp keeps the
 * publisher's own offset when it arrived as a string, so the calendar day a
 * reader sees is the day the publisher meant.
 */
const postDate = z
  .union([z.string(), z.date()])
  .transform((value, context) => {
    if (value instanceof Date) {
      if (Number.isNaN(value.getTime())) {
        context.addIssue({ code: "custom", message: "Invalid date" });
        return z.NEVER;
      }
      const iso = value.toISOString();
      return iso.endsWith("T00:00:00.000Z") ? iso.slice(0, 10) : iso;
    }
    const trimmed = value.trim();
    if (isCalendarDate(trimmed)) return trimmed;
    if (
      RFC3339.test(trimmed) &&
      isCalendarDate(trimmed.slice(0, 10)) &&
      !Number.isNaN(Date.parse(trimmed))
    ) {
      return trimmed;
    }
    context.addIssue({
      code: "custom",
      message: "Expected a YYYY-MM-DD date or an RFC 3339 timestamp",
    });
    return z.NEVER;
  });

/** `My Post.md` and `my-post.md` both publish at `/blog/my-post`. */
function slugFromFileName(entry: string): string {
  const slug = entry
    .replace(/\.md$/i, "")
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  if (!slug) {
    throw new Error(`Blog post file name has no usable slug: ${entry}`);
  }
  return slug;
}

/**
 * The stock glob loader, quiet when the folder holds no post yet.
 *
 * An empty blog is a normal state for this site, not a misconfiguration, and
 * the stock loader warns about it on every build. Builds here must finish
 * without warnings, so the empty case is answered before the loader runs.
 */
function blogLoader(): Loader {
  const markdown = glob({
    base: BLOG_BASE,
    pattern: "*.md",
    generateId: ({ entry }) => slugFromFileName(entry),
  });
  return {
    name: "gitdebt:blog",
    load: async (context) => {
      const directory = new URL(`${BLOG_BASE}/`, context.config.root);
      const hasPosts =
        existsSync(directory) &&
        readdirSync(directory).some((file) => file.endsWith(".md"));
      if (!hasPosts) {
        context.store.clear();
        return;
      }
      await markdown.load(context);
    },
  };
}

const blog = defineCollection({
  loader: blogLoader(),
  schema: z.looseObject({
    title: z.string(),
    description: z.string(),
    publishDate: postDate,
    updatedDate: postDate.optional(),
    tags: z.array(z.string()).default([]),
    faq: z
      .array(z.object({ question: z.string(), answer: z.string() }))
      .optional(),
    draft: z.boolean().optional(),
  }),
});

/**
 * Task guides: one Markdown file per job, written in this repository.
 *
 * `src/content/guides/{slug}.md` is published at `/guides/{slug}`. Unlike the
 * blog, the folder is never empty and nothing outside the repository writes
 * to it, so the schema is strict: a misspelled key is a build error rather
 * than a silently ignored field. `title` is the page's H1; `metaTitle` is the
 * shorter `<title>` text, because the H1 states the whole task and the tab has
 * to fit it beside " · gitdebt". `order` places the guide in the index and in
 * the previous/next links, and `related` names two to four other guides.
 * `scripts/guides.test.mjs` holds the length and link rules.
 */
const guides = defineCollection({
  loader: glob({ base: "./src/content/guides", pattern: "*.md" }),
  schema: z.strictObject({
    title: z.string(),
    metaTitle: z.string(),
    description: z.string(),
    updatedDate: postDate,
    order: z.number().int().positive(),
    related: z.array(z.string()).min(2).max(4),
  }),
});

/** The legal texts: `src/content/legal/{id}.md`, published at `/{id}`. */
const legal = defineCollection({
  loader: glob({ base: "./src/content/legal", pattern: "*.md" }),
  schema: z.strictObject({ updated: postDate }),
});

/**
 * The documentation: `src/content/docs/{slug}.md` is published at
 * `/docs/{slug}`, and `index.md` at `/docs`. `order` is the reading order.
 */
const docs = defineCollection({
  loader: glob({ base: "./src/content/docs", pattern: "*.md" }),
  schema: z.strictObject({
    title: z.string(),
    metaTitle: z.string(),
    description: z.string(),
    order: z.number().int().positive(),
  }),
});

/**
 * Pages that answer one search. The file name is the last part of the address:
 * `src/content/alternatives/{tool}.md` is at `/alternatives/{tool}`, and its
 * facts are in `src/data/competitors.ts`. `src/content/use-cases/{slug}.md` is
 * at `/use-cases/{slug}`. `src/content/integrations/{slug}.md` is at
 * `/integrations/{slug}`, one page for each plugin that has its own repository.
 */
const referenceSchema = z.strictObject({
  title: z.string(),
  metaTitle: z.string(),
  description: z.string(),
  updatedDate: postDate,
  order: z.number().int().positive(),
  faq: z.array(z.strictObject({ question: z.string(), answer: z.string() })).min(3),
  related: z.array(z.strictObject({ label: z.string(), href: z.string() })).min(2),
});

const alternatives = defineCollection({
  loader: glob({ base: "./src/content/alternatives", pattern: "*.md" }),
  schema: referenceSchema,
});

const useCases = defineCollection({
  loader: glob({ base: "./src/content/use-cases", pattern: "*.md" }),
  schema: referenceSchema,
});

const integrations = defineCollection({
  loader: glob({ base: "./src/content/integrations", pattern: "*.md" }),
  schema: referenceSchema,
});

export const collections = { alternatives, blog, docs, guides, integrations, legal, useCases };
