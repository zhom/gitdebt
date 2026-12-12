import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (file) => readFileSync(join(root, file), "utf8");
const manifest = JSON.parse(read("manifest.json"));
const packageJson = JSON.parse(read("package.json"));

test("the manifest keeps permissions and data declarations narrow", () => {
  assert.equal(manifest.manifest_version, 3);
  assert.equal(manifest.incognito, "not_allowed");
  assert.deepEqual(manifest.permissions, ["storage"]);
  assert.equal("host_permissions" in manifest, false);
  assert.equal("optional_permissions" in manifest, false);
  assert.equal("web_accessible_resources" in manifest, false);
  assert.deepEqual(manifest.content_scripts, [{
    matches: ["https://github.com/*"],
    js: ["logic.js", "content.js"],
    css: ["content.css"],
    run_at: "document_idle"
  }]);
  assert.deepEqual(manifest.background, { service_worker: "background.js", scripts: ["background.js"] });
  const gecko = manifest.browser_specific_settings.gecko;
  assert.equal(gecko.id, "gitdebt@gitdebt.com");
  assert.deepEqual(gecko.data_collection_permissions.required, ["browsingActivity", "websiteContent"]);
  assert.ok(Number.parseFloat(gecko.strict_min_version) >= 140);
  assert.ok(manifest.description.length <= 132);
  assert.ok(manifest.name.length <= 75);
});

test("package metadata and production settings stay in sync", () => {
  assert.equal(packageJson.version, manifest.version);
  for (const file of ["content.js", "background.js", "popup.js", "logic.js"]) {
    assert.equal(read(file).includes("localhost"), false, file);
  }
});

test("the content script reads GitHub's visibility and never fetches itself", () => {
  const content = read("content.js");
  assert.ok(content.includes("octolytics-dimension-repository_public"));
  assert.ok(content.includes("octolytics-dimension-repository_nwo"));
  assert.equal(/\bfetch\(/.test(content), false);
  assert.equal(content.includes("innerHTML"), false);
  assert.ok(content.includes("gitdebt:get-repo-context"));
  assert.ok(read("popup.js").includes("gitdebt:get-repo-context"));
  // The panel only ever joins the repository sidebar.
  assert.equal(/Layout-main|querySelector\("main"\)/.test(content), false);
});

function loadBackground() {
  let listener = null;
  const requests = [];
  const chrome = {
    runtime: {
      id: "self",
      onMessage: { addListener: (fn) => { listener = fn; } }
    }
  };
  const fetch = async (url, init) => {
    requests.push({ url, method: init.method || "GET", body: init.body, credentials: init.credentials });
    return { ok: true, status: 200, json: async () => ({ ok: 1 }) };
  };
  const context = vm.createContext({ chrome, fetch, AbortController, setTimeout, clearTimeout });
  vm.runInContext(read("background.js"), context);
  const sender = { id: "self", tab: { id: 1 }, url: "https://github.com/react/react" };
  const send = (message, from = sender) => new Promise((resolve) => {
    const async = listener(message, from, resolve);
    if (!async) resolve(undefined);
  });
  return { send, requests };
}

test("the background relay accepts only the panel's own requests", async () => {
  const { send, requests } = loadBackground();
  for (const path of [
    "/api/repos/react/react/analyze",
    "/api/repos/react/react/analyze?enqueue=0",
    "/api/repos/react/react/health.json",
    "/api/repos/react/react/stars.json?from=2026-11-12"
  ]) {
    assert.deepEqual(JSON.parse(JSON.stringify(await send({ type: "gitdebt:read", path }))),
      { ok: true, status: 200, body: { ok: 1 } }, path);
  }
  for (const path of [
    "https://evil.example/x", "/api/me", "/api/repos/a/b/stars.csv",
    "/api/repos/a/b/analyze?enqueue=1", "/api/repos/a/../me", "//evil.example/api/repos/a/b/analyze"
  ]) {
    assert.equal((await send({ type: "gitdebt:read", path })).ok, false, path);
  }
  const strangers = [
    { id: "other", tab: { id: 1 }, url: "https://github.com/a/b" },
    { id: "self", url: "https://github.com/a/b" },
    { id: "self", tab: { id: 1 }, url: "https://evil.example/" }
  ];
  for (const from of strangers) {
    assert.equal(await send({ type: "gitdebt:read", path: "/api/repos/a/b/analyze" }, from), undefined);
  }
  await send({ type: "gitdebt:ping", payload: { owner: "a", repo: "b", stars: 12, extra: "x" } });
  await send({ type: "gitdebt:ping", payload: { owner: "a/b", repo: "c" } });
  const pings = requests.filter((r) => r.method === "POST");
  assert.equal(pings.length, 1);
  assert.equal(pings[0].url, "https://api.gitdebt.com/api/ext/ping");
  assert.deepEqual(JSON.parse(pings[0].body), { owner: "a", repo: "b", stars: 12 });
  assert.ok(requests.every((r) => r.url.startsWith("https://api.gitdebt.com/api/") && r.credentials === "omit"));
});
