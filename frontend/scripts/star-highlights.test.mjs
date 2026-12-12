import assert from "node:assert/strict";
import { test } from "node:test";

import { starHighlights } from "../src/lib/star-insights.ts";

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
    assert.doesNotMatch(
      `${item.label} ${item.value} ${item.note}`,
      /slow|declin|drop|down|-\d|behind|below|;/i,
    );
  }
});
