import assert from "node:assert/strict";
import { test } from "node:test";

import {
  gainsByDay,
  parseDailyStars,
  readingParts,
  readingSentence,
} from "../src/lib/daily-stars.ts";
import { starWait, waitLength } from "../src/lib/star-wait.ts";

test("the daily export is narrowed at the boundary", () => {
  const rows = parseDailyStars({
    series: [
      { date: "2026-01-02", total: 12, delta: 2 },
      { date: "2026-01-01", total: 10, delta: 10 },
      { date: "not-a-day", total: 1, delta: 1 },
      { date: "2026-01-03", total: "13", delta: 1 },
    ],
  });
  assert.deepEqual(rows, [
    { date: "2026-01-01", total: 10, delta: 10 },
    { date: "2026-01-02", total: 12, delta: 2 },
  ]);
  assert.equal(parseDailyStars({ series: [] }), null);
  assert.equal(parseDailyStars(null), null);
  assert.equal(parseDailyStars({ error: "not ready" }), null);
  assert.equal(gainsByDay(rows).get("2026-01-02"), 2);
});

test("a reading states the day, the total and the gain that day", () => {
  const reading = { date: "2026-12-11", total: 252542, gained: 38, since: null };
  assert.deepEqual(readingParts(reading, "stars"), {
    date: "Dec 11, 2026",
    total: "252,542 stars",
    gained: "+38 that day",
  });
  // A rebased total says what it counts from.
  assert.equal(
    readingParts({ ...reading, total: 1747, since: "2026-11-12" }, "stars").total,
    "1,747 stars since Nov 12, 2026",
  );
  assert.equal(
    readingSentence(reading, "stars"),
    "December 11, 2026: 252,542 stars, +38 that day.",
  );
  // Before the daily series lands, the gain is not guessed.
  assert.equal(
    readingSentence({ ...reading, gained: null }, "stars"),
    "December 11, 2026: 252,542 stars.",
  );
});

test("the wait is said in minutes, never as a countdown of seconds", () => {
  assert.equal(waitLength(12), "less than a minute");
  assert.equal(waitLength(60), "about 1 minute");
  assert.equal(waitLength(282), "about 5 minutes");
  assert.equal(waitLength(7200), "about 2 hours");
});

test("a waiting page states only what is known", () => {
  // Nothing measured yet: one sentence.
  assert.deepEqual(starWait({ phase: "pending" }, undefined), {
    state: "Waiting to read the star history from GitHub.",
    detail: null,
  });
  // Position 1 means one job ahead of it: too soon to be worth a number.
  assert.equal(starWait({ phase: "pending", queue_position: 1 }, undefined).detail, null);
  assert.equal(
    starWait({ phase: "pending", queue_position: 620, eta_seconds: 282 }, 282).detail,
    "620 repositories ahead of this one, about 5 minutes left.",
  );
  // A time left appears only when the API measured one.
  assert.equal(
    starWait({ phase: "fetching" }, 40).detail,
    "Less than a minute left.",
  );
  assert.equal(starWait({ phase: "fetching" }, undefined).state, "Reading the star history from GitHub.");
  assert.equal(starWait({ phase: "fetching", eta_seconds: 30 }, 0).detail, null);
  assert.equal(starWait(null, undefined).state, "Waiting to read the star history from GitHub.");
});

test("a stalled or closed read says what happened, with no percentage", () => {
  const retry = starWait(
    { phase: "retrying", retry_at: "2026-12-12T14:05:00Z" },
    undefined,
    () => "14:05",
  );
  assert.equal(retry.state, "The last read did not finish. gitdebt tries again on its own.");
  assert.equal(retry.detail, "Next try at 14:05.");
  assert.match(starWait({ phase: "restricted" }, undefined).state, /not public/);
  for (const phase of ["pending", "fetching", "retrying", "complete"]) {
    const { state, detail } = starWait({ phase, queue_position: 9, eta_seconds: 90 }, 90);
    assert.doesNotMatch(`${state} ${detail ?? ""}`, /%|percent|queue position/i);
  }
});
