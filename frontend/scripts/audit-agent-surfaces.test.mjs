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
    ["GPTBot", "ClaudeBot", "PerplexityBot", "Google-Extended"]
      .map((bot) => `User-agent: ${bot}\nAllow: /`)
      .join("\n\n"),
  );
  return directory;
}

test("accepts pages whose alternates name the API's Markdown route", () => {
  const directory = fixture();
  fs.mkdirSync(path.join(directory, "owner", "repo"), { recursive: true });
  fs.writeFileSync(
    path.join(directory, "owner", "repo", "index.html"),
    '<link rel="alternate" type="text/markdown" href="https://api.gitdebt.com/api/md/owner/repo">',
  );
  // The home page maps to the empty path, not a segment named `index`.
  fs.writeFileSync(
    path.join(directory, "index.html"),
    '<link rel="alternate" type="text/markdown" href="https://api.gitdebt.com/api/md/">',
  );
  // A canonical alias of the home page names the home page's Markdown.
  fs.writeFileSync(
    path.join(directory, "in-tweet.html"),
    '<link rel="alternate" type="text/markdown" href="https://api.gitdebt.com/api/md/">',
  );

  assert.deepEqual(auditAgentSurfaces({ distDir: directory }).errors, []);
});

test("rejects a page that still points its alternate at the site origin", () => {
  const directory = fixture();
  fs.writeFileSync(
    path.join(directory, "index.html"),
    '<link rel="alternate" type="text/markdown" href="https://gitdebt.com/index.md">',
  );

  const result = auditAgentSurfaces({ distDir: directory });
  assert.ok(
    result.errors.some((error) =>
      error.startsWith("/: Markdown alternate is https://gitdebt.com/index.md"),
    ),
    result.errors.join("\n"),
  );
});

test("rejects any prerendered Markdown, which the /*.md redirect would shadow", () => {
  const directory = fixture();
  fs.writeFileSync(
    path.join(directory, "index.html"),
    '<link rel="alternate" type="text/markdown" href="https://api.gitdebt.com/api/md/">',
  );
  fs.mkdirSync(path.join(directory, "owner"), { recursive: true });
  fs.writeFileSync(path.join(directory, "owner", "repo.md"), "# owner/repo");

  const result = auditAgentSurfaces({ distDir: directory });
  assert.ok(
    result.errors.some((error) => error.startsWith("owner/repo.md:")),
    result.errors.join("\n"),
  );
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
  assert.match(
    read("src/lib/build-repo-snapshot.ts"),
    /STATIC_ANALYZE_INTERVAL_MS/,
  );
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
