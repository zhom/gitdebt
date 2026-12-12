/*
 * Network relay for the content script.
 *
 * GitHub's page Content-Security-Policy blocks a content script's own
 * requests to other origins in Firefox, so the GitHub panel asks this script
 * to make them. It accepts only the few gitdebt API requests the panel needs,
 * from this extension's own content scripts, and nothing else.
 */
(() => {
  "use strict";

  const ext = globalThis.chrome || globalThis.browser;
  const API_BASE = "https://api.gitdebt.com";
  const TIMEOUT_MS = 15000;
  const NAME = "[A-Za-z0-9_.-]{1,100}";
  const READ_PATH = new RegExp(
    "^/api/repos/" + NAME + "/" + NAME +
    "/(analyze(\\?enqueue=0)?|health\\.json|stars\\.json\\?from=\\d{4}-\\d{2}-\\d{2})$"
  );
  const NAME_RE = new RegExp("^" + NAME + "$");

  async function request(path, init) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), TIMEOUT_MS);
    try {
      const res = await fetch(API_BASE + path, {
        ...init,
        credentials: "omit",
        referrerPolicy: "no-referrer",
        signal: controller.signal
      });
      return res;
    } finally {
      clearTimeout(timer);
    }
  }

  async function read(path) {
    if (typeof path !== "string" || !READ_PATH.test(path)) {
      return { ok: false, error: "rejected" };
    }
    try {
      const res = await request(path, { headers: { Accept: "application/json" } });
      if (!res.ok && res.status !== 202) return { ok: false, status: res.status };
      return { ok: true, status: res.status, body: await res.json() };
    } catch (_) {
      return { ok: false, error: "network" };
    }
  }

  function ping(payload) {
    if (!payload || !NAME_RE.test(payload.owner) || !NAME_RE.test(payload.repo)) return;
    const body = { owner: payload.owner, repo: payload.repo };
    if (Number.isSafeInteger(payload.stars) && payload.stars >= 0) body.stars = payload.stars;
    request("/api/ext/ping", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body)
    }).catch(() => {});
  }

  function fromOwnContentScript(sender) {
    return sender && sender.id === ext.runtime.id && sender.tab &&
      typeof sender.url === "string" && sender.url.startsWith("https://github.com/");
  }

  ext.runtime.onMessage.addListener((message, sender, sendResponse) => {
    if (!message || !fromOwnContentScript(sender)) return false;
    if (message.type === "gitdebt:ping") {
      ping(message.payload);
      return false;
    }
    if (message.type === "gitdebt:read") {
      read(message.path).then(sendResponse);
      return true;
    }
    return false;
  });
})();
