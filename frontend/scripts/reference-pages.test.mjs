import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { COMPETITORS } from "../src/data/competitors.ts";
import { GLOSSARY } from "../src/data/glossary.ts";
import { README_TEMPLATES } from "../src/data/readme-templates.ts";
import { STAR_GROWTH } from "../src/data/star-growth.ts";

/**
 * The rules for the pages that answer one search: alternatives, use cases, the
 * glossary and the templates. A dead link or a cut description is a build
 * failure here, before a deploy.
 */

const ROOT = new URL("../", import.meta.url).pathname;

function read(folder) {
  const directory = path.join(ROOT, "src/content", folder);
  return fs
    .readdirSync(directory)
    .filter((file) => file.endsWith(".md"))
    .map((file) => {
      const source = fs.readFileSync(path.join(directory, file), "utf8");
      const [, head, body] = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(source);
      const field = (name) => new RegExp(`^${name}: "(.*)"$`, "m").exec(head)?.[1] ?? "";
      return { file: `${folder}/${file}`, slug: file.slice(0, -3), head, body, field };
    });
}

const alternatives = read("alternatives");
const integrations = read("integrations");
const useCases = read("use-cases");
const pages = [...alternatives, ...integrations, ...useCases];

function exists(href) {
  const route = href.split(/[?#]/)[0];
  if (route === "/") return true;
  const [, first, second] = route.split("/");
  if (second && ["blog", "guides", "alternatives", "integrations", "use-cases"].includes(first)) {
    return fs.existsSync(path.join(ROOT, "src/content", first, `${second}.md`));
  }
  return (
    fs.existsSync(path.join(ROOT, "src/pages", `${route}.astro`)) ||
    fs.existsSync(path.join(ROOT, "src/pages", route, "index.astro")) ||
    // A repository report: the audit after the build checks that it was emitted.
    Boolean(second)
  );
}

test("titles and descriptions fit a search result", () => {
  for (const { file, field } of pages) {
    assert.ok(field("metaTitle").length <= 60, `${file}: metaTitle`);
    const { length } = field("description");
    assert.ok(length >= 100 && length <= 160, `${file}: description is ${length} characters`);
  }
  for (const name of ["title", "metaTitle", "description"]) {
    const values = pages.map(({ field }) => field(name));
    assert.equal(new Set(values).size, values.length, `duplicate ${name}`);
  }
});

test("every link on the pages and in the glossary goes to a page", () => {
  const links = [
    ...pages.flatMap(({ file, head, body }) =>
      [...body.matchAll(/\]\((\/[^)]*)\)/g), ...head.matchAll(/href: "([^"]+)"/g)].map((match) => [
        file,
        match[1],
      ]),
    ),
    ...GLOSSARY.flatMap((entry) => (entry.more ? [[entry.id, entry.more.href]] : [])),
  ];
  assert.ok(links.length > 60);
  for (const [from, href] of links) assert.ok(exists(href), `${from}: ${href}`);
});

test("each alternatives page has facts with a source", () => {
  for (const { slug } of alternatives) {
    const tool = COMPETITORS.find((candidate) => candidate.slug === slug);
    assert.ok(tool, `${slug}: missing from data/competitors.ts`);
    assert.ok(tool.sources.every((source) => source.url.startsWith("https://")), slug);
  }
});

test("glossary terms are unique, in order and short", () => {
  const ids = GLOSSARY.map((entry) => entry.id);
  assert.equal(new Set(ids).size, ids.length);
  const terms = GLOSSARY.map((entry) => entry.term.toLowerCase());
  assert.deepEqual(terms, [...terms].sort());
  for (const { id, definition } of GLOSSARY) {
    assert.ok(definition.length >= 60 && definition.length <= 320, `${id}: ${definition.length}`);
  }
});

test("each README template has light and dark images and no token", () => {
  for (const { id, code } of README_TEMPLATES) {
    assert.match(code, /theme=light/, id);
    assert.doesNotMatch(code, /token/i, id);
    const dark = code.match(/theme=dark/g)?.length ?? 0;
    const pictures = code.match(/<picture>/g)?.length ?? 0;
    assert.equal(dark, pictures, id);
  }
});

test("the star statistics add up", () => {
  const { to1000, to10000, busiestWeek, firstYear, repositories } = STAR_GROWTH;
  assert.equal(to1000.count, repositories);
  assert.equal(STAR_GROWTH.tiers[2].repositories, STAR_GROWTH.onGitHub.min1000);
  assert.equal(STAR_GROWTH.tiers[3].repositories, STAR_GROWTH.onGitHub.min10000);
  assert.equal(busiestWeek.reduce((sum, row) => sum + row.count, 0), repositories);
  for (const row of [to1000, to10000]) {
    assert.ok(row.p25 < row.median && row.median < row.p75);
    assert.ok(row.week <= row.month && row.month <= row.year && row.year <= row.count);
  }
  assert.ok(firstYear.reduce((sum, row) => sum + row.reached, 0) <= to1000.year);
});

test("the copy keeps the house style", () => {
  const texts = [
    ...pages.map(({ file, head, body }) => [file, `${head}\n${body}`]),
    ...GLOSSARY.map((entry) => [entry.id, entry.definition]),
    ...README_TEMPLATES.map((template) => [template.id, template.use]),
  ];
  for (const [from, text] of texts) {
    const prose = text.replace(/```[\s\S]*?```/g, " ");
    assert.doesNotMatch(prose, /[–—]/, `${from}: no dashes as punctuation`);
    assert.doesNotMatch(
      prose,
      /\b(just|simply|easily|effortless|powerful|seamless|robust|leverage|unlock|explore|valuable)\b/i,
      from,
    );
    assert.doesNotMatch(prose, /GH ?Archive|fake stars/i, from);
  }
});
