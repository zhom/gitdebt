import assert from "node:assert/strict";
import { test } from "node:test";

import { nextMilestone, starHighlights } from "../src/lib/star-insights.ts";

const REACT = {
  milestones: [
    { stars: 100, reached_at: "2013-05-29", days_from_creation: 5 },
    { stars: 1000, reached_at: "2013-06-02", days_from_creation: 9 },
    { stars: 10000, reached_at: "2014-12-05", days_from_creation: 560 },
    { stars: 100000, reached_at: "2018-09-03", days_from_creation: 1928 },
  ],
  largest_day: { stars_gained: 2493, from: "2018-06-15", to: "2018-06-15", window_days: 1 },
  largest_week: { stars_gained: 5256, from: "2018-06-14", to: "2018-06-20", window_days: 7 },
  largest_month: { stars_gained: 7634, from: "2018-06-13", to: "2018-07-12", window_days: 30 },
};

const growing = [
  { date: "2026-06-01T00:00:00Z", stars: 247000 },
  { date: "2026-09-12T00:00:00Z", stars: 247448 },
  { date: "2026-12-11T00:00:00Z", stars: 252548 },
];

test("the next milestone is the next round figure", () => {
  assert.equal(nextMilestone(36632), 40000);
  assert.equal(nextMilestone(252548), 300000);
  assert.equal(nextMilestone(9999), 10000);
  assert.equal(nextMilestone(10000), 20000);
  assert.equal(nextMilestone(3), 10);
});

test("highlights state the best day, best month, latest milestone and next one", () => {
  assert.deepEqual(starHighlights(REACT, growing, 252548), [
    { label: "Best day", value: "+2,493", note: "Jun 15, 2018" },
    { label: "Best month", value: "+7,634", note: "30 days from Jun 13, 2018" },
    { label: "Reached 100k", value: "5.3 years", note: "after creation, Sep 2018" },
    { label: "Next 300k", value: "Mar 2029", note: "at the pace of the last 90 days" },
  ]);
  // The payload lists the next unreached milestone with nulls; the latest
  // reached one is stated.
  const early = {
    milestones: [
      { stars: 10000, reached_at: "2014-12-05", days_from_creation: 560 },
      { stars: 100000, reached_at: null, days_from_creation: null },
    ],
  };
  assert.deepEqual(starHighlights(early, [], 12000), [
    { label: "Reached 10k", value: "560 days", note: "after creation, Dec 2014" },
  ]);
});

test("nothing that reads as bad news is stated", () => {
  // A flat or shrinking recent window gives no projection at all, rather than
  // a projection decades away or a "slowing" verdict.
  const flat = [
    { date: "2026-01-01T00:00:00Z", stars: 500 },
    { date: "2026-12-01T00:00:00Z", stars: 500 },
  ];
  assert.deepEqual(starHighlights(null, flat, 500), []);
  const shrinking = [
    { date: "2026-09-01T00:00:00Z", stars: 520 },
    { date: "2026-12-01T00:00:00Z", stars: 500 },
  ];
  assert.deepEqual(starHighlights(null, shrinking, 500), []);
  // A crawl that would take years to reach the next figure is left out.
  const slow = [
    { date: "2026-09-01T00:00:00Z", stars: 252000 },
    { date: "2026-12-01T00:00:00Z", stars: 252010 },
  ];
  assert.equal(starHighlights(null, slow, 252010).length, 0);
  // A best day of zero is no highlight.
  assert.deepEqual(
    starHighlights({ largest_day: { stars_gained: 0, from: "2020-01-01", to: "2020-01-01", window_days: 1 } }, [], 0),
    [],
  );
  for (const item of starHighlights(REACT, growing, 252548)) {
    assert.doesNotMatch(`${item.label} ${item.value} ${item.note}`, /slow|declin|drop|down|-\d|behind|below/i);
  }
});
