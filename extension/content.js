/* global gitdebtLogic */
(() => {
  "use strict";

  if (window.__gitdebtInjected) return;
  window.__gitdebtInjected = true;

  const ext = globalThis.chrome || globalThis.browser;
  const L = gitdebtLogic;

  const HOST_ID = "gitdebt-panel-host";
  const SPARK_HEIGHT = 56;

  const POLL_BASE_MS = 4000;
  const POLL_MAX_MS = 8000;
  // A cold repository reaches a truthful terminal state ("still reading,
  // open the full report") on its own, so a long tail of polls buys nothing.
  const POLL_MAX_ATTEMPTS = 12;
  // The background script gives up on a request after 15 s.
  const REQUEST_TIMEOUT_MS = 15000;
  const MOUNT_WAIT_MS = 10000;
  const CACHE_TTL_MS = 10 * 60 * 1000;

  /* ---------- page reading ---------- */

  /**
   * The repository this page shows, or null. GitHub's own metadata decides
   * visibility; after an in-app navigation the metadata can briefly belong
   * to the previous page, so it must name the repository in the URL.
   */
  function currentRepo() {
    const path = L.resolveRepoPath(location.pathname);
    if (!path) return null;
    const nwo = document.querySelector('meta[name="octolytics-dimension-repository_nwo"]');
    const visibility = document.querySelector('meta[name="octolytics-dimension-repository_public"]');
    if (nwo && visibility) {
      const [owner, repo] = String(nwo.content).split("/");
      if (!owner || !repo || L.repoKey(owner, repo) !== L.repoKey(path.owner, path.repo)) {
        return { ...path, isPublic: null };
      }
      return { owner, repo, root: path.root, isPublic: visibility.content.toLowerCase() === "true" };
    }
    return { ...path, isPublic: legacyVisibility() };
  }

  function legacyVisibility() {
    const header = document.querySelector("#repository-container-header");
    if (!header) return null;
    for (const label of header.querySelectorAll(".Label")) {
      const text = label.textContent.trim().toLowerCase();
      if (text === "public") return true;
      if (text === "private" || text === "internal") return false;
    }
    return null;
  }

  /** The visible star count, as an untrusted freshness hint. */
  function readStarCount() {
    for (const heading of document.querySelectorAll('[class*="PageLayout-Pane"] h3')) {
      if (heading.textContent.trim() !== "Stars") continue;
      const value = heading.nextElementSibling && heading.nextElementSibling.querySelector("strong");
      const n = value ? L.parseCount(value.textContent) : null;
      if (n != null) return n;
    }
    const legacy = document.querySelector("#repo-stars-counter-star");
    if (legacy) {
      const n = L.parseCount(legacy.getAttribute("title")) ?? L.parseCount(legacy.textContent);
      if (n != null) return n;
    }
    const counter = document.querySelector('[data-testid="star-button"] [data-component="CounterLabel"]');
    return counter ? L.parseCount(counter.textContent) : null;
  }

  /**
   * Where the panel goes: after the About section of the repository
   * sidebar. Null until GitHub has rendered and hydrated that sidebar; the
   * panel is never placed anywhere else.
   */
  function findMount() {
    const app = document.querySelector('react-app[app-name="code-view"]');
    if (app && !app.classList.contains("loaded")) return null;
    const about = document.querySelector(
      '[class*="PageLayout-Pane"] [class*="borderGrid"] > [class*="sidebarSection"]'
    );
    // At narrow widths GitHub hides this About copy and shows the rest of
    // the sidebar under the files; the panel then leads that list.
    if (about && about.parentElement.offsetParent !== null) {
      return { parent: about.parentElement, before: about.nextElementSibling, mode: "react" };
    }
    const legacy = document.querySelector(".Layout-sidebar .BorderGrid-row");
    if (legacy && legacy.offsetParent !== null) {
      return { parent: legacy.parentElement, before: legacy.nextElementSibling, mode: "legacy" };
    }
    return null;
  }

  function place(host) {
    const mount = findMount();
    if (!mount) return false;
    host.setAttribute("data-gd-mode", mount.mode);
    if (host.parentElement !== mount.parent || host.nextElementSibling !== mount.before) {
      mount.parent.insertBefore(host, mount.before);
    }
    return true;
  }

  /** Resolves true once placed, false on timeout or a newer navigation. */
  function placeWhenReady(host, token) {
    return new Promise((resolve) => {
      if (place(host)) { resolve(true); return; }
      let frame = 0;
      const finish = (ok) => {
        observer.disconnect();
        clearTimeout(timer);
        cancelAnimationFrame(frame);
        resolve(ok);
      };
      const observer = new MutationObserver(() => {
        if (frame) return;
        frame = requestAnimationFrame(() => {
          frame = 0;
          if (token !== runToken) finish(false);
          else if (place(host)) finish(true);
        });
      });
      observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
      const timer = setTimeout(() => finish(token === runToken && place(host)), MOUNT_WAIT_MS);
    });
  }

  /**
   * GitHub's React sidebar can re-render and drop nodes it does not own.
   * While a panel is shown, put the same node back after its section.
   */
  const keeper = {
    observer: null,
    frame: 0,
    watch(host) {
      this.stop();
      this.observer = new MutationObserver(() => {
        if (this.frame || host.isConnected) return;
        this.frame = requestAnimationFrame(() => {
          this.frame = 0;
          if (!host.isConnected) place(host);
        });
      });
      this.observer.observe(document.body, { childList: true, subtree: true });
    },
    stop() {
      if (this.observer) this.observer.disconnect();
      this.observer = null;
      if (this.frame) cancelAnimationFrame(this.frame);
      this.frame = 0;
    }
  };

  function detectTheme() {
    const mode = document.documentElement.getAttribute("data-color-mode");
    if (mode === "dark" || mode === "light") return mode;
    try {
      return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    } catch (_) {
      return "light";
    }
  }

  /* ---------- network ---------- */

  /**
   * One gitdebt API read, made by the background script (GitHub's page CSP
   * blocks a content script's own cross-origin requests in Firefox).
   * Resolves `{ status, body }` for 200 and 202; rejects otherwise.
   */
  function getJson(path, signal) {
    return new Promise((resolve, reject) => {
      if (signal.aborted) { reject(abortError()); return; }
      const onAbort = () => reject(abortError());
      signal.addEventListener("abort", onAbort, { once: true });
      const timer = setTimeout(() => reject(new Error("timeout")), REQUEST_TIMEOUT_MS + 2000);
      const done = (result) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", onAbort);
        if (result && result.ok) resolve({ status: result.status, body: result.body });
        else reject(new Error("unavailable"));
      };
      try {
        ext.runtime.sendMessage({ type: "gitdebt:read", path }, (result) => {
          done(ext.runtime.lastError ? null : result);
        });
      } catch (_) {
        done(null);
      }
    });
  }

  function repoPath(owner, repo, rest) {
    return "/api/repos/" + owner + "/" + repo + rest;
  }

  function ping(owner, repo, stars) {
    try {
      ext.runtime.sendMessage({ type: "gitdebt:ping", payload: L.pingPayload(owner, repo, stars) }, () => {
        void ext.runtime.lastError;
      });
    } catch (_) { /* extension reloaded; nothing to do */ }
  }

  function abortError() {
    const e = new Error("aborted");
    e.name = "AbortError";
    return e;
  }

  function sleep(ms, signal) {
    return new Promise((resolve, reject) => {
      if (signal.aborted) { reject(abortError()); return; }
      const onAbort = () => { clearTimeout(timer); reject(abortError()); };
      const timer = setTimeout(() => {
        signal.removeEventListener("abort", onAbort);
        resolve();
      }, ms);
      signal.addEventListener("abort", onAbort, { once: true });
    });
  }

  /** Finished readings per repository, so returning to a page is instant. */
  const cache = new Map();

  function cached(key) {
    const entry = cache.get(key);
    if (!entry || Date.now() - entry.at > CACHE_TTL_MS) return null;
    return entry;
  }

  /* ---------- panel ---------- */

  function el(tag, attrs, children) {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (k === "text") node.textContent = v;
      else if (v != null) node.setAttribute(k, v);
    }
    for (const child of [].concat(children || [])) {
      if (child != null) node.append(child);
    }
    return node;
  }

  function svg(tag, attrs) {
    const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs || {})) node.setAttribute(k, v);
    return node;
  }

  function link(text, href, cls, label) {
    return el("a", {
      class: cls, href, target: "_blank", rel: "noopener noreferrer", "aria-label": label
    }, [text, el("span", { class: "gd-leader", "aria-hidden": "true", text: "↗" })]);
  }

  function buildPanel(repo) {
    const host = el("div", { id: HOST_ID });
    const shadow = host.attachShadow({ mode: "open" });
    shadow.append(el("style", { text: PANEL_CSS }));

    const heading = el("div", { class: "gd-head" }, [
      el("h2", { class: "gd-title", text: "Star history" }),
      el("span", { class: "gd-brand", text: "gitdebt" })
    ]);
    const plot = el("div", { class: "gd-plot" });
    const status = el("p", { class: "gd-status", role: "status", "aria-live": "polite" });
    const figures = el("dl", { class: "gd-figures", hidden: "" });
    const readings = el("dl", { class: "gd-readings", hidden: "" });
    const actions = el("div", { class: "gd-actions" }, [
      link("Full report", L.reportUrl(repo.owner, repo.repo), "gd-primary",
        "Open the full gitdebt report in a new tab"),
      link("Compare", L.compareUrl(repo.owner, repo.repo), "gd-link",
        "Compare this repository with others on gitdebt in a new tab")
    ]);
    const card = el("section", {
      class: "gd-panel", "data-theme": detectTheme(), "aria-label": "gitdebt star history"
    }, [heading, plot, status, figures, readings, actions]);
    shadow.append(card);
    return { host, card, plot, status, figures, readings, repo, history: null };
  }

  function setStatus(panel, text) {
    panel.status.textContent = text || "";
    panel.status.hidden = !text;
  }

  function drawSparkline(panel) {
    const history = panel.history;
    panel.plot.textContent = "";
    if (!history) return;
    const width = Math.round(panel.plot.clientWidth) || 272;
    panel.plot.dataset.width = String(width);
    const geometry = L.sparkline(history.points, width, SPARK_HEIGHT, 3);
    if (!geometry) return;
    const label = "Stars of " + panel.repo.owner + "/" + panel.repo.repo + " from " +
      (L.monthYear(geometry.from) || geometry.from) + " to " +
      (L.monthYear(geometry.to) || geometry.to) + ", now " + L.formatCompact(history.total);
    const chart = svg("svg", {
      class: "gd-spark", viewBox: "0 0 " + width + " " + SPARK_HEIGHT,
      width: String(width), height: String(SPARK_HEIGHT), role: "img", "aria-label": label
    });
    // The datum states the reading: the latest one until a pointer stands on
    // the trace, then the recorded one under it, with a leader dropped from
    // it to zero stars.
    const leader = svg("line", { class: "gd-drop", y2: geometry.baseline, hidden: "" });
    const datum = svg("circle", { class: "gd-datum", cx: geometry.end.x, cy: geometry.end.y, r: "2.5" });
    chart.append(svg("polyline", { class: "gd-trace", points: geometry.points }), leader, datum);
    const span = el("div", { class: "gd-span", "aria-hidden": "true" }, [
      el("span", { text: L.monthYear(geometry.from) || "" }),
      el("span", { class: "gd-span-line" }),
      el("span", { text: L.monthYear(geometry.to) || "" })
    ]);
    const day = el("span");
    const stars = el("span", { class: "gd-reading-stars" });
    const reading = el("div", { class: "gd-reading", "aria-hidden": "true", hidden: "" }, [day, stars]);
    panel.plot.append(chart, span, reading);

    let shown = null;
    const stand = (mark) => {
      if (mark === shown) return;
      shown = mark;
      const at = mark || geometry.end;
      datum.setAttribute("cx", at.x);
      datum.setAttribute("cy", at.y);
      leader.setAttribute("x1", at.x);
      leader.setAttribute("x2", at.x);
      leader.setAttribute("y1", at.y);
      leader.toggleAttribute("hidden", !mark);
      span.hidden = Boolean(mark);
      reading.hidden = !mark;
      if (!mark) return;
      day.textContent = L.dayMonthYear(mark.date) || mark.date;
      stars.textContent = L.formatStars(mark.stars);
    };
    const probe = (event) => {
      const box = chart.getBoundingClientRect();
      if (!(box.width > 0)) return;
      const mark = L.nearestMark(geometry.marks, ((event.clientX - box.left) / box.width) * width);
      if (mark) stand(mark);
    };
    chart.addEventListener("pointerdown", probe);
    chart.addEventListener("pointermove", probe);
    chart.addEventListener("pointerleave", () => stand(null));
    chart.addEventListener("pointercancel", () => stand(null));
  }

  function renderGains(panel, gains) {
    panel.figures.textContent = "";
    for (const gain of L.favourableGains(gains)) {
      panel.figures.append(el("dt", { text: gain.label }), el("dd", { text: L.formatChange(gain.value) }));
    }
    panel.figures.hidden = !panel.figures.firstChild;
  }

  function renderReadings(panel, health) {
    panel.readings.textContent = "";
    for (const reading of L.healthReadings(health)) {
      panel.readings.append(
        el("dt", { text: reading.label }),
        el("dd", { class: "gd-verdict", text: reading.verdict }),
        el("dd", { class: "gd-detail", text: reading.detail })
      );
    }
    panel.readings.hidden = !panel.readings.firstChild;
  }

  function renderEntry(panel, entry) {
    panel.history = { points: entry.analyze.history, total: entry.analyze.total_stars };
    drawSparkline(panel);
    renderGains(panel, entry.gains);
    renderReadings(panel, entry.health);
  }

  /* ---------- run ---------- */

  let runToken = 0;
  let runAbort = null;
  let activePanel = null;
  let shownKey = null;
  let pingedKey = null;
  let resizeObserver = null;
  let metaRetries = 0;
  let retryTimer = 0;

  function teardown() {
    runToken += 1;
    clearTimeout(retryTimer);
    if (runAbort) runAbort.abort();
    runAbort = null;
    keeper.stop();
    if (resizeObserver) resizeObserver.disconnect();
    resizeObserver = null;
    activePanel = null;
    shownKey = null;
    const host = document.getElementById(HOST_ID);
    if (host) host.remove();
  }

  function getEnabled() {
    return new Promise((resolve) => {
      try {
        ext.storage.sync.get({ enabled: true }, (items) => {
          const failed = ext.runtime && ext.runtime.lastError;
          resolve(Boolean(failed) || !items || items.enabled !== false);
        });
      } catch (_) {
        resolve(true);
      }
    });
  }

  async function run() {
    const repo = currentRepo();
    const key = repo && repo.isPublic ? L.repoKey(repo.owner, repo.repo) : null;
    if (key && key === shownKey && repo.root && activePanel && activePanel.host.isConnected) return;

    teardown();
    const token = runToken;
    if (repo && repo.isPublic === null && metaRetries < 10) {
      // GitHub has not updated the page metadata for this URL yet.
      metaRetries += 1;
      retryTimer = setTimeout(() => run().catch(() => {}), 300);
      return;
    }
    if (!repo || repo.isPublic !== true) {
      if (!repo) pingedKey = null;
      return;
    }
    if (!(await getEnabled()) || token !== runToken) return;

    if (pingedKey !== key) {
      pingedKey = key;
      ping(repo.owner, repo.repo, readStarCount());
    }
    if (!repo.root) return;

    const panel = buildPanel(repo);
    if (!(await placeWhenReady(panel.host, token))) return;
    activePanel = panel;
    shownKey = key;
    keeper.watch(panel.host);
    resizeObserver = new ResizeObserver(() => {
      if (panel.history && Math.round(panel.plot.clientWidth) !== Number(panel.plot.dataset.width)) {
        drawSparkline(panel);
      }
    });
    resizeObserver.observe(panel.plot);

    const hit = cached(key);
    if (hit) { renderEntry(panel, hit); return; }

    runAbort = new AbortController();
    try {
      await load(panel, key, runAbort.signal);
    } catch (err) {
      if (err && err.name === "AbortError") return;
      setStatus(panel, "gitdebt is not reachable right now.");
    }
  }

  async function load(panel, key, signal) {
    const { owner, repo } = panel.repo;
    setStatus(panel, "Reading star history.");
    let data = null;
    let state = "pending";
    for (let attempt = 0, failures = 0; ; ) {
      try {
        data = (await getJson(repoPath(owner, repo, "/analyze" + (attempt > 0 ? "?enqueue=0" : "")), signal)).body;
        failures = 0;
      } catch (err) {
        if (err && err.name === "AbortError") throw err;
        failures += 1;
        if (failures >= 3) throw err;
        await sleep(POLL_BASE_MS * failures, signal);
        continue;
      }
      state = L.classifyAnalyze(data);
      if (state === "not_found") { teardown(); return; }
      if (Array.isArray(data.history) && data.history.length > 1) {
        panel.history = { points: data.history, total: data.total_stars };
        drawSparkline(panel);
      }
      if (state === "ready" || state === "backfilling") break;
      attempt += 1;
      if (attempt >= POLL_MAX_ATTEMPTS) {
        setStatus(panel, "Still reading. The full report shows progress.");
        return;
      }
      setStatus(panel, state === "retrying"
        ? "Waiting for GitHub's star history. gitdebt retries on its own."
        : "Reading star history. A new repository can take a minute.");
      await sleep(Math.min(POLL_BASE_MS + attempt * 500, POLL_MAX_MS), signal);
      // A background tab is not showing the panel: wait until it is seen.
      while (document.hidden) await sleep(POLL_MAX_MS, signal);
    }

    setStatus(panel, state === "backfilling" ? "Collecting the full history." : "");
    const today = Date.now();
    const [stars, health] = await Promise.all([
      getJson(repoPath(owner, repo, "/stars.json?from=" + L.gainsWindowStart(today)), signal)
        .catch((err) => { if (err.name === "AbortError") throw err; return null; }),
      getJson(repoPath(owner, repo, "/health.json"), signal)
        .catch((err) => { if (err.name === "AbortError") throw err; return null; })
    ]);
    const complete = stars && stars.status === 200 && stars.body && stars.body.complete === true;
    const entry = {
      at: Date.now(),
      analyze: data,
      gains: complete ? L.starGains(stars.body.series, today) : null,
      health: health && health.status === 200 ? health.body : null
    };
    if (state === "ready") cache.set(key, entry);
    renderEntry(panel, entry);
  }

  function refreshTheme() {
    if (activePanel) activePanel.card.setAttribute("data-theme", detectTheme());
  }

  /* ---------- navigation ---------- */

  let pending = 0;
  let lastUrl = location.href;

  function schedule() {
    clearTimeout(pending);
    pending = setTimeout(() => {
      if (location.href !== lastUrl) metaRetries = 0;
      lastUrl = location.href;
      run().catch(() => {});
    }, 120);
  }

  function onMaybeNavigated() {
    if (location.href !== lastUrl) schedule();
  }

  for (const name of ["turbo:load", "turbo:render", "soft-nav:end", "soft-nav:react-done", "pjax:end"]) {
    document.addEventListener(name, schedule);
  }
  window.addEventListener("popstate", onMaybeNavigated);
  // In-app navigations change the title; this catches the ones that fire
  // none of the events above.
  new MutationObserver(onMaybeNavigated).observe(document.head, {
    childList: true, subtree: true, characterData: true
  });
  new MutationObserver(refreshTheme).observe(document.documentElement, {
    attributes: true, attributeFilter: ["data-color-mode"]
  });
  try {
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", refreshTheme);
  } catch (_) { /* ignore */ }

  try {
    ext.runtime.onMessage.addListener((message, _sender, sendResponse) => {
      if (!message || message.type !== "gitdebt:get-repo-context") return;
      const repo = currentRepo();
      sendResponse(repo && repo.isPublic === true
        ? { owner: repo.owner, repo: repo.repo, isPublic: true }
        : { isPublic: false, inRepo: Boolean(repo) });
    });
    ext.storage.onChanged.addListener((changes, area) => {
      if (area === "sync" && changes.enabled) {
        teardown();
        run().catch(() => {});
      }
    });
  } catch (_) { /* ignore */ }

  schedule();

  const PANEL_CSS = `
:host { all: initial; display: block; font-family: inherit; }
* { box-sizing: border-box; }
[hidden] { display: none !important; }

.gd-panel {
  --gd-fg: var(--fgColor-default, var(--color-fg-default, #1f2328));
  --gd-muted: var(--fgColor-muted, var(--color-fg-muted, #59636e));
  --gd-rule: var(--borderColor-default, var(--color-border-default, #d1d9e0));
  --gd-mono: var(--fontStack-monospace, ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace);
  /* Drafting red: the one colour gitdebt adds to the page. It marks the
     measured value, its datum on the trace, and the one primary action. */
  --gd-signal: #cc291f;
  font-size: 14px; line-height: 1.5;
  color: var(--gd-fg);
}
.gd-panel[data-theme="dark"] { --gd-signal: #f0674e; }

.gd-head {
  display: flex; align-items: baseline; justify-content: space-between; gap: 8px;
  margin-bottom: 12px;
}
.gd-title { margin: 0; font-size: 16px; font-weight: 600; line-height: 24px; }
.gd-brand { font: 12px/1.5 var(--gd-mono); color: var(--gd-muted); }

.gd-plot { min-height: ${SPARK_HEIGHT}px; }
.gd-plot:empty { min-height: 0; }
.gd-spark {
  display: block; width: 100%; height: ${SPARK_HEIGHT}px; overflow: visible;
  touch-action: pan-y; -webkit-user-select: none; user-select: none;
}
.gd-trace { fill: none; stroke: var(--gd-fg); stroke-width: 1; stroke-linejoin: round; }
.gd-datum { fill: var(--gd-signal); }
.gd-drop {
  stroke: var(--gd-signal); stroke-width: 1; stroke-dasharray: 3 3; stroke-linecap: round;
}
.gd-reading {
  display: flex; justify-content: space-between; gap: 8px; margin-top: 4px;
  font: 11px/1.5 var(--gd-mono); color: var(--gd-muted);
}
.gd-reading-stars { color: var(--gd-fg); font-variant-numeric: tabular-nums; }
.gd-span {
  display: flex; align-items: center; gap: 6px; margin-top: 4px;
  font: 11px/1.5 var(--gd-mono); color: var(--gd-muted);
}
.gd-span-line { flex: 1; height: 0; border-top: 1px solid var(--gd-rule); position: relative; }
.gd-span-line::before, .gd-span-line::after {
  content: ""; position: absolute; top: -4px; height: 7px; border-left: 1px solid var(--gd-rule);
}
.gd-span-line::before { left: 0; }
.gd-span-line::after { right: 0; }

.gd-status { margin: 8px 0 0; font-size: 12px; line-height: 1.5; color: var(--gd-muted); }

.gd-figures, .gd-readings {
  display: grid; grid-template-columns: auto 1fr; column-gap: 12px; row-gap: 4px;
  margin: 12px 0 0;
}
.gd-figures dt, .gd-readings dt { font-size: 12px; line-height: 20px; color: var(--gd-muted); }
.gd-figures dd, .gd-readings dd { margin: 0; text-align: right; font-size: 12px; line-height: 20px; }
.gd-figures dd { font-family: var(--gd-mono); font-variant-numeric: tabular-nums; }
.gd-readings .gd-detail {
  grid-column: 1 / -1; margin-bottom: 4px; text-align: left;
  line-height: 1.4; color: var(--gd-muted);
}

.gd-actions { display: flex; flex-wrap: wrap; gap: 4px 16px; margin-top: 12px; }
.gd-primary, .gd-link { font-size: 12px; font-weight: 600; text-decoration: none; }
.gd-primary { color: var(--gd-signal); }
.gd-link { color: var(--gd-muted); }
.gd-primary:hover, .gd-link:hover { text-decoration: underline; }
.gd-link:hover { color: var(--gd-fg); }
.gd-leader { margin-left: 2px; }
a:focus-visible { outline: 2px solid var(--gd-signal); outline-offset: 2px; }

@media (forced-colors: active) {
  .gd-trace { stroke: CanvasText; }
  .gd-datum { fill: Highlight; }
  .gd-drop { stroke: Highlight; }
}
`;
})();
