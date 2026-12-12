import assert from "node:assert/strict";
import { test } from "node:test";

import {
  FULL_VIEW,
  chartViewParams,
  isDay,
  monthsBefore,
  parseChartView,
  presetOf,
  presetView,
  rangeLabel,
  viewUrl,
  windowSeries,
  withChartView,
  withRange,
} from "../src/lib/chart-range.ts";

test("a day is a real calendar day", () => {
  assert.equal(isDay("2024-02-29"), true);
  assert.equal(isDay("2025-02-29"), false);
  assert.equal(isDay("2025-13-01"), false);
  assert.equal(isDay("2025-1-01"), false);
  assert.equal(isDay(""), false);
});

test("a month back clamps to the end of a shorter month", () => {
  assert.equal(monthsBefore("2026-03-31", 1), "2026-02-28");
  assert.equal(monthsBefore("2024-03-31", 1), "2024-02-29");
  assert.equal(monthsBefore("2026-12-12", 1), "2026-11-12");
  assert.equal(monthsBefore("2026-01-15", 3), "2025-10-15");
  assert.equal(monthsBefore("2026-12-12", 36), "2023-12-12");
});

test("presets are open-ended windows that end on the latest reading", () => {
  const end = "2026-12-12";
  const year = presetView(FULL_VIEW, "1y", end);
  assert.deepEqual([year.from, year.to], ["2025-12-12", ""]);
  assert.equal(presetOf(year, end), "1y");
  assert.equal(presetOf(presetView(year, "all", end), end), "all");
  assert.equal(presetOf(FULL_VIEW, end), "all");
  // A window drawn by hand matches no preset.
  assert.equal(presetOf(withRange(FULL_VIEW, "2021-03-03", "2022-06-09"), end), null);
  // A shared link opened later still states its own window, not a preset.
  assert.equal(presetOf(year, "2027-02-01"), null);
});

test("clearing the start clears rebase, and a reversed window is put in order", () => {
  const rebased = { ...withRange(FULL_VIEW, "2025-01-01", ""), rebase: true };
  assert.equal(withRange(rebased, "", "").rebase, false);
  assert.equal(withRange(rebased, "2024-01-01", "").rebase, true);
  const reversed = withRange(FULL_VIEW, "2026-05-01", "2026-01-01");
  assert.deepEqual([reversed.from, reversed.to], ["2026-01-01", "2026-05-01"]);
});

test("the URL is validated when it is read", () => {
  assert.deepEqual(parseChartView(""), FULL_VIEW);
  assert.deepEqual(
    parseChartView("?from=2025-01-01&to=2025-06-30&rebase=1&log=1&type=timeline"),
    { from: "2025-01-01", to: "2025-06-30", rebase: true, log: true, axis: "timeline" },
  );
  // Not a day, a reversed window, and rebase with nothing to count from: all
  // dropped, never sent to an API that answers them with 400.
  assert.equal(parseChartView("?from=2025-02-30").from, "");
  const reversed = parseChartView("?from=2025-06-01&to=2025-01-01");
  assert.deepEqual([reversed.from, reversed.to], ["", ""]);
  assert.equal(parseChartView("?rebase=1").rebase, false);
  assert.equal(parseChartView("?type=bogus").axis, "date");
});

test("the page query keeps parameters it does not own", () => {
  const view = { ...withRange(FULL_VIEW, "2025-01-01", ""), rebase: true };
  assert.equal(
    withChartView("?repo=jqlang/jq&from=2020-01-01", view),
    "?repo=jqlang%2Fjq&from=2025-01-01&rebase=1",
  );
  assert.equal(withChartView("?log=1&type=timeline", FULL_VIEW), "");
  assert.deepEqual(chartViewParams(FULL_VIEW), []);
});

test("an asset URL carries the same view in the same words", () => {
  const view = { ...withRange(FULL_VIEW, "2025-01-01", "2025-03-31"), log: true };
  assert.equal(
    viewUrl("https://api.example/api/repos/a/b/chart.png", view, [["theme", "light"]]),
    "https://api.example/api/repos/a/b/chart.png?log=1&from=2025-01-01&to=2025-03-31&theme=light",
  );
  assert.equal(viewUrl("https://api.example/x.csv", FULL_VIEW), "https://api.example/x.csv");
});

test("windowing keeps the running total unless it is rebased, as the backend does", () => {
  const points = [
    { date: "2025-01-01T00:00:00Z", stars: 10 },
    { date: "2025-02-01T00:00:00Z", stars: 25 },
    { date: "2025-03-01T00:00:00Z", stars: 40 },
    { date: "2025-04-01T00:00:00Z", stars: 41 },
  ];
  const window = { from: "2025-02-01", to: "2025-03-31", rebase: false };
  // The total held from Mar 1 to the window's end, so the window closes on it.
  assert.deepEqual(
    windowSeries(points, window).map((p) => [p.date.slice(0, 10), p.stars]),
    [["2025-02-01", 25], ["2025-03-01", 40], ["2025-03-31", 40]],
  );
  assert.deepEqual(
    windowSeries(points, { ...window, rebase: true }).map((p) => p.stars),
    [15, 30, 30],
  );
  // Inclusive on both ends, compared by day.
  assert.equal(windowSeries(points, { from: "2025-04-01", to: "2025-04-01", rebase: false }).length, 1);
  assert.equal(windowSeries(points, { from: "", to: "", rebase: false }).length, 4);
  // A quiet window between two readings is the level line the total held.
  assert.deepEqual(
    windowSeries(points, { from: "2025-01-10", to: "2025-01-20", rebase: false }).map((p) => [
      p.date,
      p.stars,
    ]),
    [["2025-01-10", 10], ["2025-01-20", 10]],
  );
  assert.deepEqual(
    windowSeries(points, { from: "2025-01-10", to: "", rebase: true }).map((p) => p.stars),
    [0, 15, 30, 31],
  );
});

test("a range is lettered in plain words", () => {
  assert.equal(rangeLabel({ from: "2021-03-03", to: "2022-06-09" }), "Mar 3, 2021 to Jun 9, 2022");
  assert.equal(rangeLabel({ from: "2021-03-03", to: "" }), "Since Mar 3, 2021");
  assert.equal(rangeLabel({ from: "", to: "" }), "");
});
