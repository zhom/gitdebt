import assert from "node:assert/strict";
import { test } from "node:test";

import { bannedWords } from "../src/lib/safe-copy.ts";
import { starHighlights, starMoments } from "../src/lib/star-insights.ts";
import { starWait } from "../src/lib/star-wait.ts";

/** facebook/react's insights, as the analyze payload carries them. */
const REACT = {
  milestones: [
    { stars: 100, reached_at: "2013-05-29", days_from_creation: 5 },
    { stars: 1000, reached_at: "2013-06-02", days_from_creation: 9 },
    { stars: 10000, reached_at: "2014-12-05", days_from_creation: 560 },
    { stars: 100000, reached_at: "2018-09-03", days_from_creation: 1928 },
    { stars: 1000000, reached_at: null, days_from_creation: null },
  ],
  largest_day: { stars_gained: 2493, from: "2018-06-15", to: "2018-06-15", window_days: 1 },
  largest_week: { stars_gained: 5256, from: "2018-06-14", to: "2018-06-20", window_days: 7 },
  largest_month: { stars_gained: 7634, from: "2018-06-13", to: "2018-07-12", window_days: 30 },
  days_with_stars: 4812,
  longest_streak: { days: 1203, from: "2014-03-03", to: "2017-06-18" },
  best_year: { year: 2018, stars_gained: 43210 },
  next_milestone: { stars: 300000, expected_on: "2029-03-28", stars_last_90_days: 5100 },
};

test("highlights state the milestones, the best windows and the longest streak", () => {
  assert.deepEqual(starHighlights(REACT), [
    { label: "Reached 100k", value: "5.3 years", note: "after creation, Sep 2018" },
    { label: "Next 300k", value: "Mar 2029", note: "at the pace of the last 90 days" },
    { label: "Best day", value: "+2,493", note: "Jun 15, 2018" },
    { label: "Best month", value: "+7,634", note: "30 days from Jun 13, 2018" },
    { label: "Best year", value: "+43,210", note: "2018" },
    { label: "Longest streak", value: "1,203 days", note: "Mar 3, 2014 to Jun 18, 2017" },
    { label: "Starred days", value: "4,812", note: "days with a new star" },
  ]);
  // An early milestone is said in days.
  const early = { milestones: [{ stars: 10000, reached_at: "2014-12-05", days_from_creation: 560 }] };
  assert.deepEqual(starHighlights(early), [
    { label: "Reached 10k", value: "560 days", note: "after creation, Dec 2014" },
  ]);
});

test("an older payload without the newer fields still states what it has", () => {
  const older = {
    milestones: REACT.milestones,
    largest_day: REACT.largest_day,
    largest_month: REACT.largest_month,
  };
  assert.deepEqual(
    starHighlights(older).map((item) => item.label),
    ["Reached 100k", "Best day", "Best month"],
  );
  assert.deepEqual(starHighlights(null), []);
  assert.deepEqual(starHighlights(undefined), []);
});

test("nothing that reads as bad news is stated", () => {
  const quiet = {
    milestones: [{ stars: 100, reached_at: null, days_from_creation: null }],
    largest_day: { stars_gained: 0, from: "2020-01-01", to: "2020-01-01", window_days: 1 },
    largest_month: null,
    days_with_stars: 0,
    longest_streak: null,
    best_year: { year: 2020, stars_gained: 0 },
    // A projection with no stars arriving is no projection.
    next_milestone: { stars: 200, expected_on: "2027-01-01", stars_last_90_days: 0 },
  };
  assert.deepEqual(starHighlights(quiet), []);
  for (const item of starHighlights(REACT)) {
    const text = `${item.label} ${item.value} ${item.note}`;
    assert.deepEqual(bannedWords(text), [], text);
    assert.doesNotMatch(text, /-\d|behind|below|;/i, text);
  }
  // The waiting page holds to the same words in every state it can be in.
  for (const phase of ["pending", "fetching", "retrying", "failed", "complete", "restricted"]) {
    const { state, detail } = starWait({ phase, queue_position: 40, eta_seconds: 300 }, 300);
    assert.deepEqual(bannedWords(`${state} ${detail ?? ""}`), [], phase);
  }
});

test("moments keep the stories after which stars arrived, safely, most points first", () => {
  const story = (overrides) => ({
    source: "hacker_news",
    title: "React: a JavaScript library for building user interfaces",
    url: "https://news.ycombinator.com/item?id=5789055",
    points: 412,
    comments: 120,
    posted_on: "2013-05-29",
    stars_gained: 2493,
    ...overrides,
  });
  const moments = starMoments({
    moments: [
      story({}),
      story({ title: "No stars after this one", stars_gained: 0 }),
      story({ title: "<img src=x onerror=alert(1)>", url: "javascript:alert(1)" }),
      story({ title: "Bad day", posted_on: "2013-02-30" }),
      story({ title: "  Second  ", points: 90, stars_gained: 300 }),
      story({ title: "Third", points: 50, stars_gained: 12 }),
      story({ title: "Fourth", points: 40, stars_gained: 9 }),
    ],
  });
  assert.deepEqual(
    moments.map((m) => [m.title, m.points, m.starsGained]),
    [
      ["React: a JavaScript library for building user interfaces", 412, 2493],
      ["Second", 90, 300],
      ["Third", 50, 12],
    ],
  );
  assert.equal(moments[0].url, "https://news.ycombinator.com/item?id=5789055");
  assert.deepEqual(starMoments(null), []);
  assert.deepEqual(starMoments({}), []);
});

test("a global rank and a fast climb are stated only when they flatter", () => {
  const insights = {
    milestones: [
      { stars: 100, reached_at: "2013-05-29", days_from_creation: 5, faster_than: { percent: 84, of_repositories: 5568 } },
      { stars: 1000, reached_at: "2013-06-02", days_from_creation: 9, faster_than: { percent: 85, of_repositories: 2952 } },
      { stars: 10000, reached_at: "2014-12-05", days_from_creation: 560, faster_than: null },
    ],
  };
  const labels = (rank) => starHighlights(insights, rank).map((item) => `${item.label}=${item.value}`);
  const shown = labels({ rank: 42 });
  assert.ok(shown.includes("GitHub rank=#42"));
  assert.ok(shown.includes("Faster to 1k than=85%"));
  assert.ok(!labels({ rank: 250_000 }).some((label) => label.startsWith("GitHub rank")));
  assert.ok(!labels(null).some((label) => label.startsWith("GitHub rank")));
});
