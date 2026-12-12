/**
 * No repository surface letters a word from `BANNED_WORDS`.
 *
 * Each surface gets the least favourable input it can: no recent commits, one
 * author, mostly fix work, a growing TODO count, a slower star pace. Whatever
 * it still states must read as a neutral or positive fact.
 */

import assert from "node:assert/strict";
import { test } from "node:test";

import { repoAgentPrompt } from "../src/lib/agent-prompt.ts";
import { buildComparisonMetrics } from "../src/lib/comparison-insights.ts";
import { profileEmbedAssets, repoEmbedAssets } from "../src/lib/readme-embeds.ts";
import { healthReadings } from "../src/lib/repo-health.ts";
import { BANNED_WORDS, bannedWords } from "../src/lib/safe-copy.ts";

test("matches whole words in any case", () => {
  assert.deepEqual(bannedWords("Bus factor 1"), ["bus factor"]);
  assert.deepEqual(bannedWords("Went quiet."), ["quiet", "went quiet"]);
  assert.deepEqual(bannedWords("Risk: High"), ["risk"]);
  assert.deepEqual(
    bannedWords("asterisk, solos-free, deadline, quietly, Top contributors"),
    [],
  );
  assert.ok(BANNED_WORDS.every((word) => word === word.toLowerCase()));
});

/** Every combination of the least favourable values each field can take. */
function adverseHealth() {
  const base = {
    ready: true,
    repo: "acme/widget",
    stars: 40,
    archived: false,
    analyzed_at: "2026-07-20T00:00:00Z",
    window_days: 90,
    total_commits: 900,
    attributed_commits: 880,
    analysis_truncated: true,
    contributors: 3,
    top_author_commits: 860,
    last_commit_day: "2023-01-09",
    commit_months: [],
    tracked_files: 1_000,
    file_changes: 2_000,
    fresh_files: 3,
    hotspot: null,
    todo_outstanding: 60,
  };
  const cases = [];
  for (const [commits_window, commits_previous_window] of [
    [0, 0],
    [0, 40],
    [5, 400],
    [400, 400],
  ]) {
    for (const bus_factor of [0, 1, 2, 3, 12]) {
      for (const fix_changes of [0, 300, 700, 1_900]) {
        for (const todo_delta_window of [-30, 0, 15, 60]) {
          cases.push({
            ...base,
            commits_window,
            commits_previous_window,
            bus_factor,
            fix_changes,
            todo_delta_window,
          });
        }
      }
    }
  }
  return cases;
}

test("no health reading letters a banned word", () => {
  for (const health of adverseHealth()) {
    for (const reading of healthReadings(health)) {
      const text = `${reading.label} ${reading.verdict} ${reading.detail}`;
      assert.deepEqual(bannedWords(text), [], text);
    }
  }
});

test("no embed in the catalog describes itself with a banned word", () => {
  for (const asset of [
    ...repoEmbedAssets("acme/widget"),
    ...profileEmbedAssets("acme"),
  ]) {
    const text = [asset.name, asset.purpose, asset.alt, asset.placement].join(" ");
    assert.deepEqual(bannedWords(text), [], asset.id);
  }
});

test("a slower star pace leaves the prompt's star facts favourable", () => {
  const prompt = repoAgentPrompt({
    slug: "acme/widget",
    siteOrigin: "https://gitdebt.com",
    apiBase: "https://api.gitdebt.com",
    stars: {
      totalStars: 207_900,
      gained30: 0,
      gained90: 300,
      trend: "slowing",
      firstStarMonth: "Feb 2014",
      approximate: false,
    },
  });
  const facts = prompt
    .split("\n")
    .find((line) => line.includes("GitHub stars"));
  assert.equal(facts, "- 207,900 GitHub stars (+300 in 90 days).");
  assert.deepEqual(bannedWords(facts), []);
});

test("no comparison row letters a banned word", () => {
  for (const health of adverseHealth().slice(0, 40)) {
    const stats = {
      ready: true,
      total_commits: health.total_commits,
      attributed_commits: health.attributed_commits,
      analyzed_commits: health.attributed_commits,
      analysis_scope_commits: health.total_commits,
      analysis_truncated: health.analysis_truncated,
      bus_factor: health.bus_factor,
      contributors: health.contributors,
      files: [{ path: "a.ts", commits: 10, fix_commits: 9 }],
      authors: [{ commits: 860 }, { commits: 20 }],
      commit_days: [{ date: "2026-03-31", value: health.commits_window }],
      todo_days: [
        { date: "2026-01-01", value: 10 },
        { date: "2026-03-31", value: 10 + health.todo_delta_window },
      ],
      languages: [],
    };
    const metrics = buildComparisonMetrics([
      {
        slug: "acme/widget",
        totalStars: 40,
        createdAt: null,
        history: [
          { date: "2026-01-01", stars: 40 },
          { date: "2026-03-31", stars: 40 },
        ],
        stats,
        usage: null,
      },
    ]);
    for (const metric of metrics) {
      const text = [
        metric.label,
        metric.description,
        ...metric.values.flatMap((value) => [value.display, value.note ?? ""]),
      ].join(" ");
      assert.deepEqual(bannedWords(text), [], text);
      for (const value of metric.values) {
        assert.doesNotMatch(value.note ?? "", /added in 90d/, metric.label);
      }
    }
  }
});
