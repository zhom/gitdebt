import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { afterEach, test } from "node:test";
import { auditAgentSurfaces } from "./audit-agent-surfaces.mjs";

const temporaryDirectories = [];

afterEach(() => {
  for (const directory of temporaryDirectories.splice(0)) {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

function fixture() {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "gitdebt-agents-"));
  temporaryDirectories.push(directory);
  fs.writeFileSync(directory + "/llms.txt", "# gitdebt");
  fs.writeFileSync(directory + "/llms-full.txt", "# gitdebt agent reference");
  fs.writeFileSync(
    directory + "/robots.txt",
    `${[
      "GPTBot",
      "OAI-SearchBot",
      "ChatGPT-User",
      "ClaudeBot",
      "Claude-User",
      "PerplexityBot",
      "Google-Extended",
    ]
      .map((bot) => `User-agent: ${bot}`)
      .join("\n")}\nAllow: /\n`,
  );
  fs.writeFileSync(directory + "/pages.json", '{"pages":[]}');
  return directory;
}

const page = (href) => `<link rel="alternate" type="text/markdown" href="${href}">`;

test("accepts live pages that name the API and built pages that name their copy", () => {
  const directory = fixture();
  fs.mkdirSync(path.join(directory, "owner"), { recursive: true });
  fs.writeFileSync(
    path.join(directory, "owner", "repo.html"),
    page("https://api.gitdebt.com/api/md/owner/repo"),
  );
  fs.writeFileSync(path.join(directory, "index.html"), page("https://gitdebt.com/index.md"));
  fs.writeFileSync(path.join(directory, "index.md"), "# gitdebt");
  // A canonical alias of the home page names the home page's Markdown.
  fs.writeFileSync(path.join(directory, "in-tweet.html"), page("https://gitdebt.com/index.md"));

  const result = auditAgentSurfaces({ distDir: directory });
  assert.deepEqual(result.errors, []);
  assert.equal(result.copies, 2);
});

test("rejects a page that names a Markdown copy the build did not write", () => {
  const directory = fixture();
  fs.writeFileSync(path.join(directory, "about.html"), page("https://gitdebt.com/about.md"));
  assert.deepEqual(auditAgentSurfaces({ distDir: directory }).errors, [
    "/about: names https://gitdebt.com/about.md, which the build did not write",
  ]);
});

test("rejects a page that names the wrong side", () => {
  const directory = fixture();
  fs.writeFileSync(
    path.join(directory, "about.html"),
    page("https://api.gitdebt.com/api/md/about"),
  );
  assert.deepEqual(auditAgentSurfaces({ distDir: directory }).errors, [
    "/about: Markdown alternate is https://api.gitdebt.com/api/md/about, expected https://gitdebt.com/about.md",
  ]);
});

test("rejects an llms.txt entry that the build did not write", () => {
  const directory = fixture();
  fs.writeFileSync(
    directory + "/llms.txt",
    "- [Docs](https://gitdebt.com/docs.md): start\n- [Report](https://api.gitdebt.com/api/md/OWNER/REPO): any",
  );
  assert.deepEqual(auditAgentSurfaces({ distDir: directory }).errors, [
    "llms.txt: https://gitdebt.com/docs.md is not in this build",
  ]);
});

test("page sitemap and emitted comparison pages share one path source", () => {
  const root = path.resolve(import.meta.dirname, "..");
  const sitemap = fs.readFileSync(path.join(root, "src/pages/sitemaps/pages.xml.ts"), "utf8");
  const comparison = fs.readFileSync(path.join(root, "src/pages/vs/[owner1]/[repo1]/[owner2]/[repo2].astro"), "utf8");
  assert.match(sitemap, /staticComparisonPaths\(\)/);
  assert.match(comparison, /staticComparisonPaths\(\)/);
});

test("static repo pages share rate-aware snapshots and comparisons self-heal live", () => {
  const root = path.resolve(import.meta.dirname, "..");
  const read = (relative) =>
    fs.readFileSync(path.join(root, relative), "utf8");
  for (const relative of [
    "src/pages/[owner]/[repo].astro",
    "src/pages/compare/[category].astro",
    "src/pages/vs/[owner1]/[repo1]/[owner2]/[repo2].astro",
  ]) {
    assert.match(
      read(relative),
      /loadBuildRepoSnapshot/,
      `${relative} bypasses the shared deploy snapshot scheduler`,
    );
  }
  assert.match(read("src/lib/build-pace.ts"), /STATIC_ANALYZE_INTERVAL_MS/);
  for (const relative of ["src/lib/build-repo-snapshot.ts", "src/lib/build-profile-snapshot.ts"]) {
    assert.match(read(relative), /await waitForStartSlot\(\)/, `${relative} reads the API unpaced`);
  }
  assert.match(
    read("src/pages/vs/[owner1]/[repo1]/[owner2]/[repo2].astro"),
    /LiveVsComparison[\s\S]*client:load/,
  );
});

test("profiles live at the root and share one login source", () => {
  const root = path.resolve(import.meta.dirname, "..");
  const read = (relative) => fs.readFileSync(path.join(root, relative), "utf8");

  assert.ok(
    !fs.existsSync(path.join(root, "src/pages/u")),
    "the legacy /u profile route must be gone",
  );
  assert.match(read("src/pages/[login].astro"), /staticLoginPaths\(\)/);
  assert.match(read("src/pages/sitemaps/profiles.xml.ts"), /staticLogins\(\)/);

  for (const relative of [
    "src/pages/[login].astro",
    "src/pages/sitemaps/pages.xml.ts",
    "src/pages/sitemaps/profiles.xml.ts",
    "src/components/ProfilePeople.tsx",
    "src/pages/[owner]/[repo].astro",
  ]) {
    assert.doesNotMatch(
      read(relative),
      /\/u\/\$\{/,
      `${relative} still links the legacy /u profile prefix`,
    );
  }

  const header = read("src/components/SiteHeader.astro");
  const ownProfile = read("src/pages/profile.astro");
  assert.doesNotMatch(header, /profile\?login=/);
  assert.match(header, /profile\.href = `\/\$\{encodeURIComponent\(login\)\}`/);
  assert.doesNotMatch(ownProfile, /LiveUserProfile|client:only/);
  assert.match(ownProfile, /location\.replace\(`\/\$\{encodeURIComponent\(login\)\}`\)/);
});

test("the profile drops the monthly commit-volume surface", () => {
  const root = path.resolve(import.meta.dirname, "..");
  const profile = fs.readFileSync(
    path.join(root, "src/components/LiveUserProfile.tsx"),
    "utf8",
  );
  assert.doesNotMatch(profile, /name: "commit-trend"/);
  assert.match(profile, /name: "languages"/);
});
