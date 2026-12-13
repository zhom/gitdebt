/*
 * Pure logic shared by the content script and the tests. No DOM, no network,
 * no clock: every input is passed in, so each function is testable as is.
 * Loaded as a content script before content.js; tests load it in a VM.
 */
// eslint-disable-next-line no-unused-vars
var gitdebtLogic = (() => {
  "use strict";

  const SITE_BASE = "https://gitdebt.com";
  const DAY_MS = 86400000;

  /** First path segments that are GitHub pages, never an owner. */
  const RESERVED_OWNERS = new Set([
    "features", "topics", "collections", "sponsors", "marketplace",
    "settings", "notifications", "explore", "about", "pricing", "login",
    "join", "new", "organizations", "orgs", "users", "search", "trending",
    "dashboard", "watching", "stars", "issues", "pulls", "codespaces",
    "apps", "github-copilot", "copilot", "account", "logout", "signup",
    "contact", "site", "security", "enterprise", "team", "customer-stories",
    "readme", "nonprofit", "education", "premium-support", "git-guides",
    "mobile", "discussions", "sponsors-waitlist", "assets", "favicons",
    "404", "home", "tos", "privacy", "resources", "solutions", "events",
    "partners", "why-github", "accelerator", "models", "spark", "enterprises"
  ]);

  const NAME_RE = /^[A-Za-z0-9_.-]{1,100}$/;

  /**
   * The repository a GitHub path belongs to, and whether the path is the
   * repository's front page. Null for every path that is not in a repository.
   */
  function resolveRepoPath(pathname) {
    let parts;
    try {
      parts = String(pathname || "").split("/").filter(Boolean).map(decodeURIComponent);
    } catch (_) {
      return null;
    }
    if (parts.length < 2) return null;
    const [owner, repo] = parts;
    if (RESERVED_OWNERS.has(owner.toLowerCase())) return null;
    if (!NAME_RE.test(owner) || !NAME_RE.test(repo)) return null;
    if (repo === "." || repo === "..") return null;
    return { owner, repo, root: parts.length === 2 };
  }

  function repoKey(owner, repo) {
    return (owner + "/" + repo).toLowerCase();
  }

  /** "12,345", "12.3k" and "1.2M" as GitHub prints them; null for labels. */
  function parseCount(raw) {
    if (raw == null) return null;
    const s = String(raw).trim().toLowerCase().replace(/,/g, "");
    if (!s) return null;
    const m = s.match(/^([0-9]*\.?[0-9]+)\s*([km])?$/);
    if (!m) return null;
    let n = parseFloat(m[1]);
    if (!Number.isFinite(n)) return null;
    if (m[2] === "k") n *= 1000;
    else if (m[2] === "m") n *= 1000000;
    return Math.round(n);
  }

  function pingPayload(owner, repo, stars) {
    const payload = { owner, repo };
    if (Number.isFinite(stars)) payload.stars = stars;
    return payload;
  }

  function classifyAnalyze(data) {
    if (!data) return "pending";
    if (data.not_found === true) return "not_found";
    if (data.history_status === "not_public") return "not_found";
    if (data.history_status === "retrying" || data.history_unavailable === true) {
      return "retrying";
    }
    if (data.backfilling === true) return "backfilling";
    if (data.history_complete === true && data.pending !== true) return "ready";
    return "pending";
  }

  /** "252.5k", "1.2M", "940". Matches the site's compact figures. */
  function formatCompact(n) {
    if (!Number.isFinite(n)) return "0";
    const abs = Math.abs(n);
    if (abs >= 1000000) {
      const v = n / 1000000;
      return (v >= 10 ? Math.round(v) : Math.round(v * 10) / 10) + "M";
    }
    if (abs >= 1000) {
      const v = n / 1000;
      return (v >= 10 ? Math.round(v) : Math.round(v * 10) / 10) + "k";
    }
    return String(Math.round(n));
  }

  /** "+1,234", "0", "-3": an exact change with its sign. */
  function formatChange(n) {
    if (!Number.isFinite(n) || n === 0) return "0";
    const exact = Math.abs(Math.round(n)).toLocaleString("en-US");
    return (n > 0 ? "+" : "-") + exact;
  }

  /** "2026-12-12" for a timestamp, in UTC. */
  function utcDay(ms) {
    return new Date(ms).toISOString().slice(0, 10);
  }

  /** "May 2013" for an ISO date, in UTC; null when unparseable. */
  function monthYear(date) {
    if (!date) return null;
    const at = Date.parse(date);
    if (Number.isNaN(at)) return null;
    return new Date(at).toLocaleDateString("en-US", {
      month: "short",
      year: "numeric",
      timeZone: "UTC"
    });
  }

  /** The first day of the stars.json window that `starGains` needs. */
  function gainsWindowStart(todayMs) {
    return utcDay(todayMs - 30 * DAY_MS);
  }

  /**
   * Stars gained in the last 7 and 30 days from a stars.json series read
   * with `from=gainsWindowStart(today)`. Rows are starred days in ascending
   * order with a running total; days without stars have no row. Null when
   * the series is not a list.
   */
  function starGains(series, todayMs) {
    if (!Array.isArray(series)) return null;
    if (series.length === 0) return { d7: 0, d30: 0 };
    const rows = series.filter((row) =>
      row && typeof row.date === "string" &&
      Number.isFinite(row.total) && Number.isFinite(row.delta));
    if (rows.length === 0) return null;
    const latest = rows[rows.length - 1].total;
    const before = rows[0].total - rows[0].delta;
    const totalAt = (day) => {
      let total = before;
      for (const row of rows) {
        if (row.date > day) break;
        total = row.total;
      }
      return total;
    };
    return {
      d7: latest - totalAt(utcDay(todayMs - 7 * DAY_MS)),
      d30: latest - totalAt(utcDay(todayMs - 30 * DAY_MS))
    };
  }

  /** "Jun 10, 2013" for an ISO date, in UTC; null when unparseable. */
  function dayMonthYear(date) {
    const at = date ? Date.parse(date) : NaN;
    if (Number.isNaN(at)) return null;
    return new Date(at).toLocaleDateString("en-US", {
      month: "short",
      day: "numeric",
      year: "numeric",
      timeZone: "UTC"
    });
  }

  /** "1 star", "252,564 stars": an exact total. */
  function formatStars(n) {
    const exact = Math.max(0, Math.round(Number(n) || 0));
    return exact.toLocaleString("en-US") + (exact === 1 ? " star" : " stars");
  }

  /**
   * Geometry for a cumulative star sparkline, `width` x `height` user units
   * at 1:1. x is time, y runs from zero stars to the highest total, so the
   * curve keeps its true proportions. `marks` are the recorded readings in
   * time order, for the pointer to stand on, and `baseline` is the y of zero
   * stars. Null with fewer than two dated points, and null when the curve
   * ends more than 1% below its own peak: the panel never draws a
   * repository's growth as a decline.
   */
  function sparkline(history, width, height, inset) {
    if (!Array.isArray(history) || !(width > 0) || !(height > 0)) return null;
    const pad = Number.isFinite(inset) ? inset : 2;
    const points = [];
    for (const point of history) {
      const at = point ? Date.parse(point.date) : NaN;
      if (Number.isNaN(at) || !Number.isFinite(point.stars)) continue;
      points.push({ at, stars: Math.max(0, point.stars) });
    }
    points.sort((a, b) => a.at - b.at);
    if (points.length < 2) return null;
    const first = points[0].at;
    const span = points[points.length - 1].at - first || 1;
    const top = Math.max(1, ...points.map((p) => p.stars));
    if (points[points.length - 1].stars < top * 0.99) return null;
    const w = width - pad * 2;
    const h = height - pad * 2;
    const round = (v) => Math.round(v * 10) / 10;
    const marks = points.map((p) => ({
      x: round(pad + ((p.at - first) / span) * w),
      y: round(pad + h - (p.stars / top) * h),
      date: utcDay(p.at),
      stars: p.stars
    }));
    const end = marks[marks.length - 1];
    return {
      points: marks.map((m) => m.x + "," + m.y).join(" "),
      marks,
      end: { x: end.x, y: end.y },
      baseline: round(pad + h),
      from: utcDay(first),
      to: utcDay(points[points.length - 1].at)
    };
  }

  /** The mark closest to `x` in marks sorted by x; null when there are none. */
  function nearestMark(marks, x) {
    if (!Array.isArray(marks) || marks.length === 0 || !Number.isFinite(x)) return null;
    let lo = 0;
    let hi = marks.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (marks[mid].x < x) lo = mid + 1;
      else hi = mid;
    }
    const before = marks[Math.max(0, lo - 1)];
    return Math.abs(before.x - x) <= Math.abs(marks[lo].x - x) ? before : marks[lo];
  }

  function plural(count, one, many) {
    return count === 1 ? one : many;
  }

  /**
   * Readings from health.json. The panel states only favourable or neutral
   * facts, so a developer can link to gitdebt without the panel arguing
   * against their project: a reading that could only read as a decline or a
   * risk is left out, never reworded. Empty when the payload is not a
   * finished analysis.
   */
  function healthReadings(health) {
    if (!health || health.ready !== true) return [];
    const readings = [];
    const days = Number.isFinite(health.window_days) ? health.window_days : 90;

    const now = Math.max(0, Number(health.commits_window) || 0);
    const before = Math.max(0, Number(health.commits_previous_window) || 0);
    if (now > 0) {
      let verdict = "Active";
      if (before === 0) verdict = "Newly active";
      else if (now >= before * 1.25) verdict = "Speeding up";
      else if (now > before * 0.75) verdict = "Steady";
      readings.push({
        label: "Maintenance",
        verdict,
        detail: formatCompact(now) + " " + plural(now, "commit", "commits") +
          " in the last " + days + " days."
      });
    }

    const bus = Math.max(0, Number(health.bus_factor) || 0);
    const people = Math.max(0, Number(health.contributors) || 0);
    if (bus >= 4 && people > 0) {
      readings.push({
        label: "Ownership",
        verdict: bus >= 10 ? "Broadly shared" : "Shared",
        detail: bus + " of " + formatCompact(people) + " " +
          plural(people, "contributor", "contributors") +
          " write half the commits."
      });
    }
    return readings;
  }

  /**
   * The star gains worth stating: a window with no net gain is left out,
   * because it can only read as a decline.
   */
  function favourableGains(gains) {
    if (!gains) return [];
    return [
      { label: "Last 7 days", value: gains.d7 },
      { label: "Last 30 days", value: gains.d30 }
    ].filter((gain) => Number.isFinite(gain.value) && gain.value > 0);
  }

  function reportUrl(owner, repo) {
    return SITE_BASE + "/report?repo=" +
      encodeURIComponent(owner + "/" + repo) + "&ref=extension";
  }

  function compareUrl(owner, repo) {
    return SITE_BASE + "/compare?repos=" +
      encodeURIComponent(owner + "/" + repo) + "&ref=extension";
  }

  return {
    resolveRepoPath, repoKey, parseCount, pingPayload, classifyAnalyze,
    formatCompact, formatChange, formatStars, utcDay, monthYear, dayMonthYear,
    gainsWindowStart, starGains, favourableGains, sparkline, nearestMark,
    healthReadings, reportUrl, compareUrl
  };
})();
