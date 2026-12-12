// Capture real screenshots of the extension on GitHub for the store media.
//
//   npm i --no-save playwright-core@1.66.0   (once, in extension/)
//   node store/capture.mjs
//
// Needs Playwright's Chromium (`npx playwright-core install chromium`).
// Writes store/captures/*.png.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const store = dirname(fileURLToPath(import.meta.url));
const root = join(store, "..");
const out = join(store, "captures");
const REPO = "https://github.com/react/react";
mkdirSync(out, { recursive: true });

execFileSync("node", ["build.mjs"], { cwd: root, stdio: "ignore" });
const { version } = JSON.parse(execFileSync("node", ["-p", "JSON.stringify(require('./manifest.json'))"], { cwd: root }).toString());
const work = mkdtempSync(join(tmpdir(), "gitdebt-capture-"));
const ext = join(work, "ext");
execFileSync("unzip", ["-q", join(root, "dist", `gitdebt-chrome-${version}.zip`), "-d", ext]);

async function session(scheme) {
  const context = await chromium.launchPersistentContext(join(work, "profile-" + scheme), {
    headless: true,
    // The full browser: the headless shell cannot load extensions.
    channel: "chromium",
    colorScheme: scheme,
    viewport: { width: 1280, height: 800 },
    deviceScaleFactor: 2,
    ignoreDefaultArgs: ["--disable-extensions"],
    args: ["--enable-unsafe-extension-debugging", "--hide-scrollbars"]
  });
  const cdp = await context.browser().newBrowserCDPSession();
  const { id } = await cdp.send("Extensions.loadUnpacked", { path: ext });
  return { context, page: context.pages()[0], id };
}

async function capturePage(scheme) {
  const { context, page, id } = await session(scheme);
  await page.goto(REPO, { waitUntil: "domcontentloaded" });
  await page.waitForFunction(() => {
    const host = document.getElementById("gitdebt-panel-host");
    return host && host.shadowRoot.querySelector(".gd-readings:not([hidden])");
  }, null, { timeout: 60000 });
  await page.waitForTimeout(500);
  const host = page.locator("#gitdebt-panel-host");
  // From the top of the page to just below the section.
  const bottom = await page.evaluate(() =>
    document.getElementById("gitdebt-panel-host").getBoundingClientRect().bottom + window.scrollY);
  await page.screenshot({ path: join(out, `github-${scheme}.png`), clip: { x: 0, y: 0, width: 1280, height: Math.ceil(bottom + 24) }, fullPage: true });
  await host.screenshot({ path: join(out, `panel-${scheme}.png`) });
  if (scheme === "light") {
    // Where each part of the section sits, for the annotated screenshot.
    const layout = await page.evaluate(() => {
      const host = document.getElementById("gitdebt-panel-host");
      const origin = host.getBoundingClientRect();
      const box = (selector) => {
        const r = host.shadowRoot.querySelector(selector).getBoundingClientRect();
        return { x: r.x - origin.x, y: r.y - origin.y, width: r.width, height: r.height };
      };
      return {
        width: origin.width, height: origin.height,
        plot: box(".gd-plot"), figures: box(".gd-figures"),
        readings: box(".gd-readings"), actions: box(".gd-actions")
      };
    });
    writeFileSync(join(out, "panel-layout.json"), JSON.stringify(layout, null, 2) + "\n");
  }
  if (scheme === "light") {
    await page.setViewportSize({ width: 336, height: 420 });
    await page.goto(`chrome-extension://${id}/popup.html`);
    await page.waitForTimeout(500);
    await page.locator("main").screenshot({ path: join(out, "popup.png") });
  }
  await context.close();
}

// The star history the promo art draws, from the same public API.
const analyze = await (await fetch("https://api.gitdebt.com/api/repos/react/react/analyze?enqueue=0")).json();
writeFileSync(join(out, "react-history.json"), JSON.stringify({
  repo: analyze.repo, total_stars: analyze.total_stars, history: analyze.history
}) + "\n");

try {
  await capturePage("light");
  await capturePage("dark");
} finally {
  rmSync(work, { recursive: true, force: true });
}
console.log("wrote", out);
