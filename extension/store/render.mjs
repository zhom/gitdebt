// Render the store screenshots, promo tiles and icon from store/captures.
//
//   npm i --no-save playwright-core@1.66.0   (once, in extension/)
//   node store/capture.mjs                   (real screenshots on GitHub)
//   node store/render.mjs
//
// Writes store/media/*.png: opaque 24-bit PNGs at the exact sizes the
// Chrome Web Store and addons.mozilla.org ask for.
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import vm from "node:vm";
import { deflateSync, inflateSync } from "node:zlib";
import { chromium } from "playwright-core";

const store = dirname(fileURLToPath(import.meta.url));
const root = join(store, "..");
const captures = join(store, "captures");
const media = join(store, "media");
mkdirSync(media, { recursive: true });

const url = (path) => pathToFileURL(path).href;
const layout = JSON.parse(readFileSync(join(captures, "panel-layout.json"), "utf8"));
const react = JSON.parse(readFileSync(join(captures, "react-history.json"), "utf8"));
const logic = vm.createContext({});
vm.runInContext(readFileSync(join(root, "logic.js"), "utf8"), logic);
const L = logic.gitdebtLogic;

/* The drawing's palette and voices (frontend/DESIGN.md). */
const CSS = `
@font-face { font-family: "Format 1452"; src: url("${url(join(store, "src/fonts/format-1452.woff2"))}") format("woff2");
  unicode-range: U+0000-002D, U+002F-00B6, U+00B8-FFFF; }
@font-face { font-family: "Geist Mono"; src: url("${url(join(store, "src/fonts/geist-mono.woff2"))}") format("woff2"); font-weight: 100 900; }
:root {
  --paper: #ffffff; --table: #f6f7f9; --ink: #111417; --ink-2: #4f5357; --ink-3: #6c6f73;
  --rule: #dcdee0; --rule-strong: #c2c4c7; --signal: #cc291f;
  --draft: "Format 1452", "DIN Alternate", ui-sans-serif, sans-serif;
  --sans: system-ui, -apple-system, "Segoe UI", sans-serif;
  --mono: "Geist Mono", ui-monospace, monospace;
}
* { box-sizing: border-box; margin: 0; }
html, body { width: 100%; height: 100%; }
body { background: var(--table); color: var(--ink); font: 18px/1.55 var(--sans); overflow: hidden; position: relative; -webkit-font-smoothing: antialiased; }
.abs { position: absolute; }
.mark { display: flex; align-items: center; gap: 12px; font: 400 26px/1 var(--draft); letter-spacing: 0.02em; }
.mark img { width: 36px; height: 36px; display: block; }
h1 { font: 400 46px/1.08 var(--draft); letter-spacing: 0.01em; }
.prose { color: var(--ink-2); text-wrap: pretty; }
/* A sheet: paper with a drawn edge and the one cut, bottom right. */
.sheet { position: absolute; isolation: isolate; }
.sheet::before, .sheet::after { content: ""; position: absolute; z-index: -1;
  clip-path: polygon(0 0, 100% 0, 100% calc(100% - 10px), calc(100% - 10px) 100%, 0 100%); }
.sheet::before { inset: 0; background: var(--rule-strong); }
.sheet::after { inset: 1px; background: var(--paper);
  clip-path: polygon(0 0, 100% 0, 100% calc(100% - 9.6px), calc(100% - 9.6px) 100%, 0 100%); }
.sheet > .view { position: absolute; inset: 1px; overflow: hidden;
  clip-path: polygon(0 0, 100% 0, 100% calc(100% - 9.6px), calc(100% - 9.6px) 100%, 0 100%); }
.label { font: 400 15px/1.2 var(--draft); letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink); }
.note { font-size: 16px; line-height: 1.5; color: var(--ink-2); margin-top: 6px; }
`;

function page(width, height, body) {
  return `<!doctype html><html><head><meta charset="utf-8"><style>${CSS}</style>
<style>html,body{width:${width}px;height:${height}px}</style></head><body>${body}</body></html>`;
}

const icon = url(join(root, "icons/icon-128.png"));
const mark = (size = 36, text = 26) =>
  `<div class="mark" style="font-size:${text}px"><img src="${icon}" style="width:${size}px;height:${size}px" alt="">gitdebt</div>`;

/** A sheet showing part of a capture at `scale` CSS pixels per capture pixel. */
function cropSheet({ x, y, width, height, src, srcX, srcY, scale, srcWidth }) {
  return `<div class="sheet" style="left:${x}px;top:${y}px;width:${width}px;height:${height}px">
  <div class="view"><img src="${src}" style="position:absolute;left:${-srcX * scale}px;top:${-srcY * scale}px;width:${srcWidth * scale}px" alt=""></div></div>`;
}

/** The react/react star history as a drawn trace with its datum and span. */
function trace(width, height, stroke) {
  const g = L.sparkline(react.history, width, height, 4);
  return `<svg width="${width}" height="${height + 30}" viewBox="0 0 ${width} ${height + 30}" style="display:block;overflow:visible">
  <polyline points="${g.points}" fill="none" stroke="var(--ink)" stroke-width="${stroke}" stroke-linejoin="round"/>
  <circle cx="${g.end.x}" cy="${g.end.y}" r="${stroke + 2.5}" fill="var(--signal)"/>
  <line x1="4" x2="${width - 4}" y1="${height + 12}" y2="${height + 12}" stroke="var(--rule-strong)" stroke-width="1"/>
  <line x1="4.5" x2="4.5" y1="${height + 7}" y2="${height + 17}" stroke="var(--rule-strong)"/>
  <line x1="${width - 4.5}" x2="${width - 4.5}" y1="${height + 7}" y2="${height + 17}" stroke="var(--rule-strong)"/>
  <text x="4" y="${height + 30}" font-family="Geist Mono, monospace" font-size="12" fill="var(--ink-3)">${L.monthYear(g.from)}</text>
  <text x="${width - 4}" y="${height + 30}" text-anchor="end" font-family="Geist Mono, monospace" font-size="12" fill="var(--ink-3)">${L.monthYear(g.to)}</text>
</svg>`;
}

const PAGE_W = 1280; // CSS width of the GitHub captures
const githubLight = url(join(captures, "github-light.png"));
const panelLight = url(join(captures, "panel-light.png"));
const panelDark = url(join(captures, "panel-dark.png"));
const popup = url(join(captures, "popup.png"));
const pageHeight = 2292 / 2;

/**
 * A sheet holding the captured section at `scale`, from below the rule
 * GitHub draws above it, with `pad` CSS pixels of paper around it.
 */
function panelSheet({ x, y, src, scale, ground = null }) {
  // The section's own 16px top padding, less GitHub's 1px rule above it
  // (which belongs to GitHub's layout), is the paper above the content.
  const pad = 16 * scale;
  const width = layout.width * scale + pad * 2 + 2;
  const height = (layout.height - 1) * scale + 2;
  return `<div class="sheet" style="left:${x}px;top:${y}px;width:${width}px;height:${height}px">
  <div class="view"${ground ? ` style="background:${ground}"` : ""}><img src="${src}" style="position:absolute;left:${pad}px;top:${-scale - 1}px;width:${layout.width * scale}px" alt=""></div></div>`;
}

const assets = [
  {
    name: "screenshot-1-sidebar", width: 1280, height: 800,
    html: page(1280, 800, `
<div class="abs" style="left:64px;top:64px">${mark()}</div>
<h1 class="abs" style="left:64px;top:232px;width:280px;font-size:42px">Star history in the GitHub sidebar</h1>
<p class="abs prose" style="left:64px;top:420px;width:270px">On a public repository's front page, gitdebt adds one section under About.</p>
${cropSheet({ x: 380, y: 62, width: 872, height: 677, src: githubLight, srcX: 396, srcY: 452, scale: 1, srcWidth: PAGE_W })}`)
  },
  {
    name: "screenshot-2-readings", width: 1280, height: 800,
    html: (() => {
      const scale = 1.5, sx = 400, sy = 130;
      const pad = 16 * scale;
      const imgTop = sy - scale; // matches panelSheet
      const callouts = [
        { part: layout.plot, label: "Star history", note: "The whole history, from GitHub's daily star counts." },
        { part: layout.figures, label: "Recent stars", note: "Stars gained in the last 7 and 30 days." },
        { part: layout.readings, label: "Health readings", note: "Maintenance and ownership, from the commit history." },
        { part: layout.actions, label: "Full report", note: "The complete report and a comparison on gitdebt.com." }
      ];
      const datumX = sx + 1 + pad + layout.width * scale + 8;
      const marks = callouts.map((c) => {
        const cy = Math.round(imgTop + (c.part.y + c.part.height / 2) * scale) + 0.5;
        return `<line x1="${datumX}" x2="900" y1="${cy}" y2="${cy}" stroke="var(--ink)" stroke-width="1"/>
<circle cx="${datumX}" cy="${cy}" r="3" fill="var(--ink)"/>
<foreignObject x="916" y="${cy - 11}" width="320" height="90"><div xmlns="http://www.w3.org/1999/xhtml"><div class="label">${c.label}</div><div class="note">${c.note}</div></div></foreignObject>`;
      }).join("\n");
      return page(1280, 800, `
<div class="abs" style="left:64px;top:64px">${mark()}</div>
<h1 class="abs" style="left:64px;top:232px;width:290px">What the section shows</h1>
<p class="abs prose" style="left:64px;top:390px;width:270px">Read from gitdebt's public API. No GitHub sign-in, no account.</p>
${panelSheet({ x: sx, y: sy, src: panelLight, scale })}
<svg class="abs" style="left:0;top:0" width="1280" height="800">${marks}</svg>`);
    })()
  },
  {
    name: "screenshot-3-themes", width: 1280, height: 800,
    html: page(1280, 800, `
<div class="abs" style="left:64px;top:64px">${mark()}</div>
<h1 class="abs" style="left:64px;top:232px;width:300px">Light and dark, like GitHub</h1>
<p class="abs prose" style="left:64px;top:390px;width:290px">The section takes its colors from the GitHub theme, so it follows light, dark and high-contrast modes.</p>
${panelSheet({ x: 404, y: 170, src: panelLight, scale: 1.25 })}
${panelSheet({ x: 816, y: 170, src: panelDark, scale: 1.25, ground: "#0d1117" })}`)
  },
  {
    name: "screenshot-4-popup", width: 1280, height: 800,
    html: page(1280, 800, `
<div class="abs" style="left:64px;top:64px">${mark()}</div>
<h1 class="abs" style="left:64px;top:232px;width:340px">One switch, no account</h1>
<p class="abs prose" style="left:64px;top:390px;width:340px">The toolbar popup turns the section off and opens the full report. The extension stores one setting.</p>
<p class="abs prose" style="left:64px;top:510px;width:340px">It sends gitdebt only the name and visible star count of the public repositories you open.</p>
${cropSheet({ x: 560, y: 96, width: 336 * 1.5 + 2, height: 407 * 1.5 + 2, src: popup, srcX: 0, srcY: 0, scale: 1.5, srcWidth: 336 })}`)
  },
  {
    name: "promo-small-440x280", width: 440, height: 280,
    html: page(440, 280, `
<div class="sheet" style="left:16px;top:16px;width:408px;height:248px"></div>
<div class="abs" style="left:36px;top:36px">${mark(26, 20)}</div>
<h1 class="abs" style="left:36px;top:80px;font-size:32px">Star history on GitHub</h1>
<div class="abs" style="left:32px;top:142px">${trace(376, 60, 2)}</div>`)
  },
  {
    name: "marquee-1400x560", width: 1400, height: 560,
    html: page(1400, 560, `
<div class="abs" style="left:80px;top:72px">${mark()}</div>
<h1 class="abs" style="left:80px;top:170px;width:560px;font-size:56px">Star history in the GitHub sidebar</h1>
<p class="abs prose" style="left:80px;top:330px;width:500px;font-size:20px">The whole star history, recent star gains and repository health, on every public repository's front page.</p>
${panelSheet({ x: 880, y: 60, src: panelLight, scale: 1.25 })}`)
  }
];

/** PNG with its alpha channel dropped (the Chrome Web Store asks for 24-bit). */
function opaquePng(png) {
  const chunks = [];
  for (let at = 8; at < png.length;) {
    const length = png.readUInt32BE(at);
    chunks.push({ type: png.toString("ascii", at + 4, at + 8), data: png.subarray(at + 8, at + 8 + length) });
    at += 12 + length;
  }
  const ihdr = chunks.find((c) => c.type === "IHDR").data;
  const width = ihdr.readUInt32BE(0);
  const height = ihdr.readUInt32BE(4);
  if (ihdr[8] === 8 && ihdr[9] === 2) return png; // already 24-bit
  if (ihdr[8] !== 8 || ihdr[9] !== 6 || ihdr[12] !== 0) throw new Error("expected 8-bit RGB or RGBA, not interlaced");
  const raw = inflateSync(Buffer.concat(chunks.filter((c) => c.type === "IDAT").map((c) => c.data)));
  const stride = width * 4;
  const rgba = Buffer.alloc(stride * height);
  for (let row = 0; row < height; row++) {
    const filter = raw[row * (stride + 1)];
    const line = raw.subarray(row * (stride + 1) + 1, (row + 1) * (stride + 1));
    for (let i = 0; i < stride; i++) {
      const a = i >= 4 ? rgba[row * stride + i - 4] : 0;
      const b = row > 0 ? rgba[(row - 1) * stride + i] : 0;
      const c = row > 0 && i >= 4 ? rgba[(row - 1) * stride + i - 4] : 0;
      let value = line[i];
      if (filter === 1) value += a;
      else if (filter === 2) value += b;
      else if (filter === 3) value += (a + b) >> 1;
      else if (filter === 4) {
        const p = a + b - c;
        const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
        value += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      rgba[row * stride + i] = value & 255;
    }
  }
  const rgb = Buffer.alloc((width * 3 + 1) * height);
  for (let row = 0; row < height; row++) {
    for (let x = 0; x < width; x++) {
      rgba.copy(rgb, row * (width * 3 + 1) + 1 + x * 3, row * stride + x * 4, row * stride + x * 4 + 3);
    }
  }
  const chunk = (type, data) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "ascii");
    data.copy(out, 8);
    const { crc32 } = globalThis.__zlib;
    out.writeUInt32BE(crc32(Buffer.concat([Buffer.from(type, "ascii"), data])) >>> 0, 8 + data.length);
    return out;
  };
  const header = Buffer.from(ihdr);
  header[9] = 2;
  return Buffer.concat([png.subarray(0, 8), chunk("IHDR", header), chunk("IDAT", deflateSync(rgb, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}
globalThis.__zlib = await import("node:zlib");

const work = mkdtempSync(join(tmpdir(), "gitdebt-render-"));
const browser = await chromium.launch({ headless: true });
for (const asset of assets) {
  const tab = await browser.newPage({ viewport: { width: asset.width, height: asset.height }, deviceScaleFactor: 1 });
  writeFileSync(join(work, asset.name + ".html"), asset.html);
  await tab.goto(url(join(work, asset.name + ".html")));
  await tab.evaluate(() => document.fonts.ready);
  await tab.waitForTimeout(200);
  const png = await tab.screenshot({ type: "png" });
  writeFileSync(join(media, asset.name + ".png"), opaquePng(png));
  await tab.close();
  console.log(asset.name, asset.width + "x" + asset.height);
}
await browser.close();
rmSync(work, { recursive: true, force: true });
copyFileSync(join(root, "icons/icon-128.png"), join(media, "icon-128.png"));
