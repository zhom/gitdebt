import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const context = vm.createContext({});
vm.runInContext(readFileSync(join(root, "logic.js"), "utf8"), context);
const L = context.gitdebtLogic;
const plain = (value) => JSON.parse(JSON.stringify(value));
const DAY = 86400000;
const TODAY = Date.parse("2026-12-12T15:00:00Z");

test("repository paths resolve only inside a repository", () => {
  assert.deepEqual(plain(L.resolveRepoPath("/react/react")), { owner: "react", repo: "react", root: true });
  assert.deepEqual(plain(L.resolveRepoPath("/react/react/")), { owner: "react", repo: "react", root: true });
  assert.deepEqual(plain(L.resolveRepoPath("/react/react/issues/1")), { owner: "react", repo: "react", root: false });
  for (const path of ["/", "/torvalds", "/orgs/facebook/repositories", "/settings/profile",
    "/topics/react", "/a/..", "/a b/c", "/%E0%A4%A/x"]) {
    assert.equal(L.resolveRepoPath(path), null, path);
  }
});

test("GitHub star counts parse without treating labels as numbers", () => {
  assert.equal(L.parseCount("12,345"), 12345);
  assert.equal(L.parseCount("12.3k"), 12300);
  assert.equal(L.parseCount("252.5k"), 252500);
  assert.equal(L.parseCount("1.2M"), 1200000);
  assert.equal(L.parseCount("Star"), null);
  assert.equal(L.parseCount(""), null);
  assert.equal(L.parseCount(null), null);
});

test("freshness pings omit unreadable star counts", () => {
  for (const stars of [null, undefined, NaN, "12"]) {
    assert.deepEqual(plain(L.pingPayload("o", "r", stars)), { owner: "o", repo: "r" });
  }
  assert.deepEqual(plain(L.pingPayload("o", "r", 0)), { owner: "o", repo: "r", stars: 0 });
});

test("analysis responses have safe terminal and pending states", () => {
  assert.equal(L.classifyAnalyze({ not_found: true }), "not_found");
  assert.equal(L.classifyAnalyze({ history_unavailable: true }), "retrying");
  assert.equal(L.classifyAnalyze({ history_status: "retrying" }), "retrying");
  assert.equal(L.classifyAnalyze({ history_status: "not_public" }), "not_found");
  assert.equal(L.classifyAnalyze({ backfilling: true }), "backfilling");
  assert.equal(L.classifyAnalyze({ history_complete: true, pending: false }), "ready");
  for (const value of [null, undefined, {}, { pending: true }, { history_complete: false }]) {
    assert.equal(L.classifyAnalyze(value), "pending");
  }
});

test("star gains count from the running total before each window", () => {
  assert.equal(L.gainsWindowStart(TODAY), "2026-11-12");
  const series = [
    { date: "2026-11-12", total: 1010, delta: 10 },
    { date: "2026-11-20", total: 1030, delta: 20 },
    { date: "2026-12-05", total: 1035, delta: 5 },
    { date: "2026-12-06", total: 1040, delta: 5 },
    { date: "2026-12-11", total: 1052, delta: 12 }
  ];
  // 30 days: from the total at the end of 2026-11-12 (1010) to the latest.
  // 7 days: from the total at the end of 2026-12-05 (1035) to the latest.
  assert.deepEqual(plain(L.starGains(series, TODAY)), { d7: 17, d30: 42 });
  // No row on or before a cutoff: the total before the first row counts.
  const late = [{ date: "2026-12-10", total: 500, delta: 3 }];
  assert.deepEqual(plain(L.starGains(late, TODAY)), { d7: 3, d30: 3 });
  assert.deepEqual(plain(L.starGains([], TODAY)), { d7: 0, d30: 0 });
  assert.equal(L.starGains(null, TODAY), null);
  assert.equal(L.starGains([{ date: "x" }], TODAY), null);
});

test("only star gains above zero are stated", () => {
  assert.deepEqual(plain(L.favourableGains({ d7: 3, d30: 40 }).map((g) => g.label)), ["Last 7 days", "Last 30 days"]);
  assert.deepEqual(plain(L.favourableGains({ d7: 0, d30: 12 }).map((g) => g.value)), [12]);
  assert.equal(L.favourableGains({ d7: -2, d30: -5 }).length, 0);
  assert.equal(L.favourableGains(null).length, 0);
  assert.equal(L.formatChange(1234), "+1,234");
});

test("the sparkline spans time on x and zero to the peak on y", () => {
  const g = L.sparkline([
    { date: "2020-01-01T00:00:00Z", stars: 0 },
    { date: "2022-01-01T00:00:00Z", stars: 50 },
    { date: "2024-01-01T00:00:00Z", stars: 100 }
  ], 104, 54, 2);
  // 2022-01-01 is 731 of the 1461 days, so x lands just short of the middle.
  assert.equal(g.points, "2,52 52,27 102,2");
  assert.deepEqual(plain(g.end), { x: 102, y: 2 });
  assert.equal(g.baseline, 52);
  assert.deepEqual(plain(g.marks[1]), { x: 52, y: 27, date: "2022-01-01", stars: 50 });
  assert.equal(g.from, "2020-01-01");
  assert.equal(g.to, "2024-01-01");
  assert.equal(L.sparkline([{ date: "2020-01-01", stars: 1 }], 100, 50), null);
  assert.equal(L.sparkline("x", 100, 50), null);
});

test("the pointer stands on the nearest recorded reading", () => {
  const marks = [{ x: 2 }, { x: 52 }, { x: 102 }];
  assert.equal(L.nearestMark(marks, -40).x, 2);
  assert.equal(L.nearestMark(marks, 26).x, 2);
  assert.equal(L.nearestMark(marks, 28).x, 52);
  assert.equal(L.nearestMark(marks, 80).x, 102);
  assert.equal(L.nearestMark(marks, 500).x, 102);
  assert.equal(L.nearestMark([], 10), null);
  assert.equal(L.nearestMark(marks, NaN), null);
});

test("a sparkline that would end in a decline is not drawn", () => {
  const ending = (last) => L.sparkline([
    { date: "2020-01-01T00:00:00Z", stars: 0 },
    { date: "2022-01-01T00:00:00Z", stars: 1000 },
    { date: "2024-01-01T00:00:00Z", stars: last }
  ], 104, 54, 2);
  assert.equal(ending(900), null);
  assert.notEqual(ending(995), null, "a dip under 1% is invisible and kept");
});

test("health readings state only favourable or neutral facts", () => {
  const base = { ready: true, window_days: 90, contributors: 2034, bus_factor: 10 };
  const read = (extra) => plain(L.healthReadings({ ...base, ...extra }));

  assert.deepEqual(read({ commits_window: 154, commits_previous_window: 184 }), [
    { label: "Maintenance", verdict: "Steady", detail: "154 commits in the last 90 days." },
    { label: "Ownership", verdict: "Broadly shared", detail: "10 of 2k contributors write half the commits." }
  ]);
  assert.equal(read({ commits_window: 300, commits_previous_window: 100 })[0].verdict, "Speeding up");
  assert.equal(read({ commits_window: 5, commits_previous_window: 0 })[0].verdict, "Newly active");
  // A decline is never named: the pace is stated without a comparison.
  const slowing = read({ commits_window: 20, commits_previous_window: 100 })[0];
  assert.equal(slowing.verdict, "Active");
  assert.equal(slowing.detail, "20 commits in the last 90 days.");
  // No commits, or ownership resting on few people: the reading is left out.
  assert.deepEqual(read({ commits_window: 0, commits_previous_window: 40, bus_factor: 1 }), []);
  assert.equal(read({ commits_window: 9, bus_factor: 3 }).length, 1);
  assert.equal(read({ commits_window: 9, bus_factor: 4 })[1].verdict, "Shared");

  const unfavourable = /slow|quiet|dormant|declin|drop|down|risk|one person|few/i;
  for (const now of [0, 1, 10, 100]) {
    for (const before of [0, 1, 10, 100, 1000]) {
      for (const bus of [0, 1, 2, 3, 4, 12]) {
        for (const r of read({ commits_window: now, commits_previous_window: before, bus_factor: bus })) {
          assert.doesNotMatch(r.verdict + " " + r.detail, unfavourable);
        }
      }
    }
  }
  assert.deepEqual(plain(L.healthReadings({ ready: false })), []);
  assert.deepEqual(plain(L.healthReadings(null)), []);
});

test("figures match the site's compact format", () => {
  assert.equal(L.formatCompact(940), "940");
  assert.equal(L.formatCompact(2034), "2k");
  assert.equal(L.formatCompact(2534), "2.5k");
  assert.equal(L.formatCompact(252548), "253k");
  assert.equal(L.formatCompact(1234567), "1.2M");
  assert.equal(L.monthYear("2013-05-29"), "May 2013");
  assert.equal(L.monthYear("nope"), null);
  assert.equal(L.dayMonthYear("2013-06-10T00:00:00Z"), "Jun 10, 2013");
  assert.equal(L.dayMonthYear("nope"), null);
  assert.equal(L.formatStars(1), "1 star");
  assert.equal(L.formatStars(252564), "252,564 stars");
});

test("report links carry the extension attribution", () => {
  assert.equal(L.reportUrl("react", "react"), "https://gitdebt.com/report?repo=react%2Freact&ref=extension");
  assert.equal(L.compareUrl("a", "b.c"), "https://gitdebt.com/compare?repos=a%2Fb.c&ref=extension");
  assert.equal(L.repoKey("Foo", "Bar"), "foo/bar");
  assert.equal(L.utcDay(TODAY - DAY), "2026-12-11");
});
