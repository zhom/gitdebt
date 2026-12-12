import assert from "node:assert/strict";
import { test } from "node:test";

import {
  UNSTATED,
  buildComparisonMetrics,
  dominantLanguage,
  hotFileFixShare,
  markerMovement,
  trailingActivity,
} from "../src/lib/comparison-insights.ts";

const stats = {
  ready: true,
  total_commits: 1_000,
  analyzed_commits: 100,
  attributed_commits: 100,
  analysis_scope_commits: 1_000,
  analysis_truncated: false,
  bus_factor: 2,
  contributors: 2,
  files: [
    { path: "a.ts", commits: 20, fix_commits: 5 },
    { path: "b.rs", commits: 30, fix_commits: 5 },
  ],
  authors: [{ commits: 60 }, { commits: 40 }],
  commit_days: [
    { date: "2026-01-01", value: 4 },
    { date: "2026-03-30", value: 3 },
    { date: "2026-03-31", value: 0 },
  ],
  todo_days: [
    { date: "2026-01-01", value: 5 },
    { date: "2026-03-31", value: 8 },
  ],
  languages: [
    { language: "Rust", files: 5, code: 600, blank: 30, comment: 50 },
    { language: "TypeScript", files: 7, code: 400, blank: 20, comment: 40 },
  ],
};

test("dominant language uses code, not file count", () => {
  assert.deepEqual(dominantLanguage(stats.languages), {
    language: "Rust",
    code: 600,
    share: 0.6,
  });
});

test("trailing activity uses the newest recorded date instead of wall clock", () => {
  assert.deepEqual(trailingActivity(stats.commit_days, 90), {
    commits: 7,
    activeDays: 2,
  });
});

test("marker movement states markers resolved, never a signed delta or markers added", () => {
  assert.equal(markerMovement(12), undefined);
  assert.equal(markerMovement(-1200), "1,200 resolved in 90d");
  assert.equal(markerMovement(0), "unchanged in 90d");
});

test("no comparison figure carries a negative delta", () => {
  const notes = buildComparisonMetrics([
    {
      slug: "a/b",
      totalStars: 10,
      createdAt: null,
      history: [
        { date: "2026-01-01T00:00:00Z", stars: 500 },
        { date: "2026-06-01T00:00:00Z", stars: 400 },
      ],
      stats: {
        ...stats,
        commit_days: [
          { date: "2026-01-01", value: 50 },
          { date: "2026-06-01", value: 1 },
        ],
        todo_days: [
          { date: "2026-01-01", value: 90 },
          { date: "2026-06-01", value: 10 },
        ],
      },
      usage: null,
    },
  ]).flatMap((metric) => metric.values.flatMap((value) => [value.display, value.note ?? ""]));
  assert.ok(notes.every((text) => !/(^|\s)[-−]\d/.test(text) && !/vs prior/.test(text)), notes.join(" | "));
});

test("the hot-file signal preserves its documented denominator", () => {
  assert.equal(hotFileFixShare(stats), 0.2);
});

test("ownership states contributors, and half the commits only when it is many", () => {
  const row = (repoStats) =>
    buildComparisonMetrics([
      { slug: "a/b", totalStars: 1, createdAt: null, history: [], stats: repoStats, usage: null },
    ]).find((metric) => metric.label === "Contributors").values[0];
  assert.deepEqual(row(stats), { display: "2", numeric: 2, note: undefined });
  assert.deepEqual(row({ ...stats, contributors: 40, bus_factor: 5 }), {
    display: "40",
    numeric: 40,
    note: "5 write half the commits",
  });
  assert.equal(row({ ...stats, contributors: undefined }).display, "Not available");
});

test("an empty trailing window is unstated and takes no part in the lead", () => {
  const repo = (slug, commits, gain) => ({
    slug,
    totalStars: 10,
    createdAt: null,
    history: [
      { date: "2026-01-01", stars: 100 },
      { date: "2026-03-31", stars: 100 + gain },
    ],
    stats: { ...stats, commit_days: [{ date: "2026-03-31", value: commits }] },
    usage: null,
  });
  const metrics = buildComparisonMetrics([repo("a/quiet", 0, 0), repo("b/busy", 9, 40)]);
  const commits = metrics.find((metric) => metric.label === "Commits · trailing 90d");
  const stars = metrics.find((metric) => metric.label === "Stars gained · trailing 90d");
  assert.deepEqual(commits.values[0], { display: UNSTATED, numeric: null });
  assert.deepEqual(stars.values[0], { display: UNSTATED, numeric: null });
  assert.equal(commits.values[1].display, "9");
  assert.equal(stars.values[1].display, "+40");
});

test("no row leads with the smaller figure", () => {
  const metrics = buildComparisonMetrics([
    { slug: "a/b", totalStars: 1, createdAt: null, history: [], stats, usage: null },
  ]);
  assert.ok(metrics.every((metric) => metric.higherIsBetter !== false));
});

test("comparison metrics expose unavailable states instead of invented zeroes", () => {
  const metrics = buildComparisonMetrics([
    {
      slug: "a/ready",
      totalStars: 100,
      createdAt: "2020-01-01T00:00:00Z",
      history: [
        { date: "2026-01-01", stars: 90 },
        { date: "2026-03-31", stars: 100 },
      ],
      stats,
      usage: {
        forks: 12,
        downloads: {
          npm: { total: 500 },
          crates: null,
          pypi: null,
          docker: null,
        },
      },
    },
    {
      slug: "b/pending",
      totalStars: 20,
      createdAt: null,
      history: [],
      stats: null,
      usage: null,
      analysisPending: true,
    },
  ]);
  assert.equal(
    metrics.find((metric) => metric.label === "Dominant language").values[1]
      .display,
    "Analysis running",
  );
  assert.equal(
    metrics.find((metric) => metric.label === "Forks").values[1].display,
    "Not available",
  );
  assert.equal(
    metrics.find((metric) => metric.label === "Largest package audience")
      .values[0].note,
    "npm",
  );
});

test("a figure the live read has not returned is unread, not unavailable", () => {
  const unread = {
    slug: "c/unread",
    totalStars: 10,
    createdAt: null,
    history: [],
    stats: null,
    usage: null,
    statsLoading: true,
    usageLoading: true,
  };
  const metrics = buildComparisonMetrics([unread]);
  const display = (label) =>
    metrics.find((metric) => metric.label === label).values[0].display;
  assert.equal(display("Dominant language"), "Reading…");
  assert.equal(display("Forks"), "Reading…");
  assert.equal(display("Largest package audience"), "Reading…");
  // Once both reads answer with nothing, the cells say so.
  const answered = buildComparisonMetrics([
    { ...unread, statsLoading: false, usageLoading: false },
  ]);
  assert.equal(
    answered.find((metric) => metric.label === "Forks").values[0].display,
    "Not available",
  );
});
