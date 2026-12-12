import assert from "node:assert/strict";
import { test } from "node:test";

import {
  DEFAULT_QUERY,
  boardUrl,
  daysBefore,
  hasNextPage,
  milestoneLabel,
  pageCount,
  parseBoard,
  polylineLength,
  queryFromSearch,
  searchFromQuery,
  sparkPoints,
  tierBands,
  windowPhrase,
} from "../src/lib/leaderboard.ts";

const body = {
  metric: "velocity",
  window_days: 7,
  page: 0,
  per_page: 2,
  total: 5,
  as_of: "2026-12-09",
  previous_as_of: "2026-12-08",
  repos: [
    {
      rank: 1,
      repo: "a/one",
      stars: 900,
      velocity: 40,
      rise: 3,
      new: false,
      github_rank: 51,
      milestone: null,
      language: "Rust",
      spark: [1, 2, 3],
    },
    {
      rank: 2,
      repo: "b/two",
      stars: 800,
      velocity: 30,
      rise: null,
      new: true,
      github_rank: null,
      milestone: 1000,
      language: null,
      spark: null,
    },
  ],
  languages: [{ name: "Rust", repos: 4 }],
  tiers: {
    tiers: [
      { min_stars: 10, repos: 3000 },
      { min_stars: 100, repos: 500 },
      { min_stars: 1000, repos: 60 },
    ],
    checked_at: "2026-12-12T10:00:00Z",
  },
};

test("a board parses with every field the API sends", () => {
  const board = parseBoard(body, "week");
  assert.ok(board);
  assert.equal(board.total, 5);
  assert.equal(board.asOf, "2026-12-09");
  assert.deepEqual(board.rows[0], {
    rank: 1,
    repo: "a/one",
    stars: 900,
    velocity: 40,
    rise: 3,
    isNew: false,
    githubRank: 51,
    milestone: null,
    language: "Rust",
    spark: [1, 2, 3],
  });
  assert.equal(board.rows[1].isNew, true);
  assert.equal(board.tiers?.tiers.length, 3);
  assert.equal(hasNextPage(board), true);
  assert.equal(pageCount(board), 3);
});

test("an older API body still renders its rows", () => {
  const board = parseBoard(
    { metric: "velocity", page: 0, per_page: 2, repos: [{ rank: 1, repo: "a/b", stars: 5, velocity: 1 }] },
    "week",
  );
  assert.ok(board);
  assert.equal(board.total, null);
  assert.equal(board.rows[0].spark, null);
  assert.equal(board.rows[0].rise, null);
  assert.equal(board.tiers, null);
  assert.equal(hasNextPage(board), false);
  assert.equal(parseBoard({ nope: true }, "week"), null);
});

test("a drop can never reach the board", () => {
  const board = parseBoard(
    { repos: [{ rank: 4, repo: "a/b", stars: 5, velocity: 1, rise: -2 }] },
    "week",
  );
  assert.equal(board?.rows[0].rise, null);
});

test("the URL round-trips the query and drops defaults", () => {
  assert.equal(searchFromQuery(DEFAULT_QUERY), "");
  const query = { view: "day", language: "C++", created: "90", page: 2 };
  assert.equal(searchFromQuery(query), "?window=day&language=C%2B%2B&created=90&page=3");
  assert.deepEqual(queryFromSearch(searchFromQuery(query)), query);
  assert.deepEqual(queryFromSearch("?window=hour&created=30&page=-4"), DEFAULT_QUERY);
});

test("each view asks the API for its metric and window", () => {
  const url = (view) => new URL(boardUrl("https://api.example", { ...DEFAULT_QUERY, view }));
  assert.equal(url("day").searchParams.get("window"), "1");
  assert.equal(url("year").searchParams.get("window"), "365");
  assert.equal(url("all").searchParams.get("metric"), "stars");
  assert.equal(url("week").searchParams.get("metric"), "velocity");
});

test("the trace is cumulative, so it never falls", () => {
  const points = sparkPoints([5, 0, 1, 0, 4], 40, 10, 1);
  assert.equal(points.length, 5);
  for (let index = 1; index < points.length; index += 1) {
    assert.ok(points[index][1] <= points[index - 1][1], "y never moves down the sheet");
  }
  assert.equal(points.at(-1)[1], 1, "the full gain reaches the top");
  assert.deepEqual(sparkPoints([0, 0, 0], 20, 10, 1).map(([, y]) => y), [9, 9, 9]);
  assert.equal(polylineLength([[0, 0], [3, 4]]), 5);
});

test("tiers place each repository in its own band", () => {
  const bands = tierBands(body.tiers.tiers.map((t) => ({ minStars: t.min_stars, repos: t.repos })), [
    { repo: "a/one", stars: 900 },
    { repo: "c/big", stars: 50_000 },
    { repo: "d/small", stars: 10 },
  ]);
  assert.deepEqual(
    bands.map((band) => [band.minStars, band.maxStars, band.here.map((row) => row.repo)]),
    [
      [10, 100, ["d/small"]],
      [100, 1000, ["a/one"]],
      [1000, null, ["c/big"]],
    ],
  );
});

test("dates and milestones are said the way a reader says them", () => {
  assert.equal(daysBefore("2026-03-01", 1), "2026-02-28");
  assert.equal(windowPhrase("day", "2026-12-09"), "on December 9, 2026");
  assert.equal(windowPhrase("week", "2026-12-09"), "Dec 3 to Dec 9");
  assert.equal(windowPhrase("year", "2026-12-09"), "December 10, 2025 to December 9, 2026");
  assert.equal(windowPhrase("week", null), null);
  assert.equal(milestoneLabel(25_000), "25K");
  assert.equal(milestoneLabel(1_000_000), "1M");
});
