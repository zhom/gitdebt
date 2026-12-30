/**
 * What each star-history and README-chart tool does, from its own site, README
 * or repository. The alternatives pages and their tables read only this file,
 * so a fact is corrected in one place.
 *
 * State what a tool does and what its own pages say. Never rank a tool or call
 * it broken. A value that the source does not give is `null` and prints as
 * "Not stated".
 */

export type ToolFacts = {
  slug: string;
  name: string;
  url: string;
  shows: string;
  account: string;
  image: string | null;
  exports: string | null;
  price: string;
  license: string | null;
  sources: { label: string; url: string }[];
};

export const GITDEBT_FACTS: ToolFacts = {
  slug: "gitdebt",
  name: "gitdebt",
  url: "https://gitdebt.com",
  shows: "Star history, commits, contributors, languages and package downloads",
  account: "None",
  image: "SVG, PNG, WebP and animated GIF, light and dark",
  exports: "CSV, JSON and Markdown",
  price: "Free",
  license: "MIT",
  sources: [{ label: "gitdebt repository", url: "https://github.com/zhom/gitdebt" }],
};

export const COMPETITORS: readonly ToolFacts[] = [
  {
    slug: "star-history",
    name: "Star History",
    url: "https://www.star-history.com",
    shows: "Star history, a global rank badge and weekly rankings",
    account: "None for the README image. The website asks for your GitHub token",
    image: "SVG, light and dark",
    exports: "PNG and CSV",
    price: "Free",
    license: "MIT",
    sources: [
      {
        label: "Star History user guide",
        url: "https://www.star-history.com/blog/how-to-use-github-star-history",
      },
      { label: "Star History repository", url: "https://github.com/star-history/star-history" },
    ],
  },
  {
    slug: "oss-insight",
    name: "OSS Insight",
    url: "https://ossinsight.io",
    shows: "A read-only archive. The service shut down on December 4, 2026",
    account: "None",
    image: "The last snapshot of each widget",
    exports: "The full dataset, up to November 30, 2026",
    price: "Free",
    license: "Apache-2.0",
    sources: [
      { label: "OSS Insight shutdown notice", url: "https://ossinsight.io" },
      { label: "OSS Insight repository", url: "https://github.com/pingcap/ossinsight" },
    ],
  },
  {
    slug: "repobeats",
    name: "Repobeats",
    url: "https://repobeats.axiom.co",
    shows: "Recent issues, pull requests and commits, with the top contributors",
    account: "GitHub login",
    image: "One activity image for each repository",
    exports: null,
    price: "Free",
    license: null,
    sources: [{ label: "Repobeats home page", url: "https://repobeats.axiom.co" }],
  },
  {
    slug: "contrib-rocks",
    name: "contrib.rocks",
    url: "https://contrib.rocks",
    shows: "Contributor avatars",
    account: "None",
    image: "SVG",
    exports: null,
    price: "Free",
    license: null,
    sources: [
      { label: "contrib.rocks repository", url: "https://github.com/lacolaco/contributors-img" },
    ],
  },
  {
    slug: "github-readme-stats",
    name: "GitHub Readme Stats",
    url: "https://github.com/anuraghazra/github-readme-stats",
    shows: "Profile stats, top languages, and repository and gist cards",
    account: "None for the public server. Your own server needs a GitHub token",
    image: "SVG, with themes",
    exports: null,
    price: "Free",
    license: "MIT",
    sources: [
      {
        label: "GitHub Readme Stats README",
        url: "https://github.com/anuraghazra/github-readme-stats#readme",
      },
    ],
  },
  {
    slug: "starhistory-io",
    name: "starhistory.io",
    url: "https://starhistory.io",
    shows: "Star history of the repositories where its GitHub App is installed",
    account: "GitHub App with write access to repository contents",
    image: "PNG, in four styles",
    exports: null,
    price: "Free",
    license: null,
    sources: [{ label: "starhistory.io home page", url: "https://starhistory.io" }],
  },
  {
    slug: "daily-stars-explorer",
    name: "Daily Stars Explorer",
    url: "https://emanuelef.github.io/daily-stars-explorer/",
    shows: "Daily stars, commits, issues, pull requests, forks and mentions on news sites",
    account: "None. Your own server needs a GitHub token",
    image: null,
    exports: "CSV and JSON",
    price: "Free",
    license: "MIT",
    sources: [
      {
        label: "Daily Stars Explorer README",
        url: "https://github.com/emanuelef/daily-stars-explorer#readme",
      },
    ],
  },
];

export const TOOL_ROWS: readonly { label: string; value: (tool: ToolFacts) => string }[] = [
  { label: "Shows", value: (tool) => tool.shows },
  { label: "Account or token", value: (tool) => tool.account },
  { label: "README image", value: (tool) => tool.image ?? "Not stated" },
  { label: "Export", value: (tool) => tool.exports ?? "Not stated" },
  { label: "Price", value: (tool) => tool.price },
  { label: "License", value: (tool) => tool.license ?? "Not stated" },
];

export function competitor(slug: string): ToolFacts {
  const match = COMPETITORS.find((tool) => tool.slug === slug);
  if (!match) throw new Error(`No facts for the tool "${slug}" in data/competitors.ts`);
  return match;
}
