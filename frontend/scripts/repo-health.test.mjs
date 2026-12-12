import assert from "node:assert/strict";
import { test } from "node:test";

import {
  SHARED_OWNERSHIP_MIN,
  commitMonthPoints,
  healthReadings,
} from "../src/lib/repo-health.ts";

/** A healthy, actively maintained repository. */
const base = {
  ready: true,
  repo: "acme/widget",
  stars: 12_400,
  archived: false,
  analyzed_at: "2026-07-20T00:00:00Z",
  window_days: 90,
  total_commits: 8_400,
  attributed_commits: 8_000,
  analysis_truncated: false,
  bus_factor: 6,
  contributors: 240,
  top_author_commits: 900,
  commits_window: 400,
  commits_previous_window: 400,
  last_commit_day: "2026-07-19",
  commit_months: [
    { month: "2026-06", commits: 120 },
    { month: "2026-07", commits: 140 },
  ],
  tracked_files: 1_000,
  file_changes: 5_000,
  fix_changes: 600,
  fresh_files: 620,
  hotspot: { path: "src/core/render.ts", commits: 412, fix_commits: 88 },
  todo_delta_window: 0,
  todo_outstanding: 140,
};

const reading = (health, key) =>
  healthReadings(health).find((entry) => entry.key === key);

test("maintenance names the comparison only when it favours the repository", () => {
  assert.equal(reading(base, "maintenance").verdict, "Steady");
  assert.equal(
    reading({ ...base, commits_window: 600 }, "maintenance").verdict,
    "Speeding up",
  );
  assert.equal(
    reading({ ...base, commits_previous_window: 0 }, "maintenance").verdict,
    "Newly active",
  );
  const slower = reading({ ...base, commits_window: 200 }, "maintenance");
  assert.equal(slower.verdict, "Active");
  assert.equal(slower.detail, "200 commits in the last 90 days");
  assert.equal(
    reading({ ...base, commits_window: 1 }, "maintenance").detail,
    "1 commit in the last 90 days",
  );
});

test("a window without commits states no maintenance reading", () => {
  assert.equal(reading({ ...base, commits_window: 0 }, "maintenance"), undefined);
  assert.equal(
    reading(
      { ...base, commits_window: 0, commits_previous_window: 0 },
      "maintenance",
    ),
    undefined,
  );
});

test("ownership is stated only when the work is widely shared", () => {
  assert.equal(SHARED_OWNERSHIP_MIN, 4);
  assert.equal(reading(base, "ownership").verdict, "Shared");
  assert.equal(
    reading(base, "ownership").detail,
    "6 of 240 contributors write half the commits",
  );
  assert.equal(
    reading({ ...base, bus_factor: 24 }, "ownership").verdict,
    "Broadly shared",
  );
  for (const bus of [0, 1, 2, 3]) {
    assert.equal(reading({ ...base, bus_factor: bus }, "ownership"), undefined);
  }
  assert.equal(reading({ ...base, contributors: 0 }, "ownership"), undefined);
});

test("fix work is stated while most changes build", () => {
  assert.equal(reading(base, "repair").verdict, "Balanced");
  assert.equal(reading(base, "repair").detail, "12% of file changes came from fix-labelled commits");
  assert.equal(reading({ ...base, fix_changes: 100 }, "repair").verdict, "Mostly building");
  // A non-zero share must never round away to a flat "0%".
  assert.equal(
    reading({ ...base, fix_changes: 3 }, "repair").detail,
    "<1% of file changes came from fix-labelled commits",
  );
  assert.equal(reading({ ...base, fix_changes: 1_500 }, "repair"), undefined);
  assert.equal(reading({ ...base, file_changes: 0 }, "repair"), undefined);
});

test("debt markers are stated while they are not being added", () => {
  assert.equal(reading(base, "debt").verdict, "Steady");
  assert.equal(
    reading(base, "debt").detail,
    "No new TODO/FIXME markers in the last 90 days",
  );
  const cleared = reading({ ...base, todo_delta_window: -12 }, "debt");
  assert.equal(cleared.verdict, "Being cleared");
  assert.equal(cleared.detail, "12 fewer TODO/FIXME markers than 90 days ago");
  assert.equal(
    reading({ ...base, todo_delta_window: 0, todo_outstanding: 0 }, "debt").verdict,
    "None found",
  );
  assert.equal(reading({ ...base, todo_delta_window: 12 }, "debt"), undefined);
});

test("readings keep their order and are looked up by key", () => {
  assert.deepEqual(
    healthReadings(base).map((entry) => entry.key),
    ["maintenance", "ownership", "repair", "debt"],
  );
  assert.deepEqual(
    healthReadings({ ...base, commits_window: 0, bus_factor: 1 }).map(
      (entry) => entry.key,
    ),
    ["repair", "debt"],
  );
});

test("commit months become plottable points on the first of the month", () => {
  assert.deepEqual(commitMonthPoints(base), [
    { date: "2026-06-01", value: 120 },
    { date: "2026-07-01", value: 140 },
  ]);
});
