/**
 * What gitdebt is, what it costs and how to start: the product facts, stated
 * once. The home page, /pricing, /docs and llms.txt all print these words, so
 * a reader who meets two of them never has to decide which one is right. The
 * README repeats `KEY_FACTS`; `facts.test.mjs` holds the two together.
 */

export type Fact = { term: string; text: string };

export const SUMMARY =
  "gitdebt shows the star history of any public GitHub repository, and what its commits say about upkeep, as reports, README images, an API and an MCP server.";

export const KEY_FACTS: readonly Fact[] = [
  { term: "What it is", text: SUMMARY },
  {
    term: "Price",
    text: "Free. There is no paid plan, and nothing asks for a credit card.",
  },
  {
    term: "How to start",
    text: "Open gitdebt.com/OWNER/REPO. You need no account, API key or GitHub Action.",
  },
  {
    term: "Main difference",
    text: "The star curve and the commit history of a repository are on one page: commit cadence, how many people share the work, fix-labelled changes and TODO movement.",
  },
];

/**
 * Requests one IP address may make in ten seconds. The limiter in
 * `backend/src/api.rs` owns the numbers; `facts.test.mjs` reads them there.
 */
export const RATE_LIMITS = [
  {
    limit: 40,
    covers: "Reports, Markdown pages, star history, leaderboard, progress",
  },
  { limit: 160, covers: "Images, health and stats JSON, README checks" },
  { limit: 100, covers: "MCP server" },
] as const;

export type Question = { question: string; answer: string };

export const FAQ: readonly Question[] = [
  {
    question: "What is gitdebt?",
    answer:
      "A website and an API for public GitHub repositories. It draws the star history of a repository and reads its commit history: commits per month, contributors, files that change often, fix-labelled changes, languages and TODO comments.",
  },
  {
    question: "Who is it for?",
    answer:
      "Developers who choose a dependency and want to know if people still work on it, maintainers who want charts and badges in a README, and coding agents that need repository data without a GitHub token.",
  },
  {
    question: "Is gitdebt free?",
    answer:
      "Yes. There is no paid plan and nothing asks for a credit card. The code is open source under the MIT license.",
  },
  {
    question: "Do I need an account or an API key?",
    answer:
      "No. Reports, images, the API and the MCP server work without either. GitHub sign-in is optional: it links to your profile report and queues your own public repositories for analysis.",
  },
  {
    question: "Where does the star history come from?",
    answer:
      "From GitHub's own star history, by day, back to the week the repository was created. It counts the people who star the repository now, so a removed star leaves the curve. gitdebt stores the counts and never who starred.",
  },
  {
    question: "What does the repository health part show?",
    answer:
      "Four readings from the commit history: commits in the last 90 days against the 90 days before, how many people write half of the commits, the share of file changes from fix-labelled commits, and how TODO and FIXME comments change. They describe activity. They do not prove code quality.",
  },
  {
    question: "How do I put a star history chart in my README?",
    answer:
      "Open gitdebt.com/badges, enter the repository and copy the snippet. Each chart, card and badge is an image URL with a light and a dark version. It updates on its own and needs no GitHub Action.",
  },
  {
    question: "How is it different from other star history tools?",
    answer:
      "Star history tools draw the star curve. gitdebt puts the commit history next to it, so you see when attention arrived and if work continued. It also finds README images that no longer load and gives you a patch that replaces them.",
  },
  {
    question: "Can I compare repositories?",
    answer:
      "Yes, up to eight on one chart, by calendar date or by time since each first star.",
  },
  {
    question: "Can an AI agent use gitdebt?",
    answer:
      "Yes. Add .md to the address of a page for its Markdown, or connect the MCP server at https://api.gitdebt.com/mcp. Neither needs a key. gitdebt.com/llms.txt lists the entry points.",
  },
  {
    question: "Does it work for private repositories?",
    answer:
      "No. gitdebt reads public repositories only, and signing in does not change that.",
  },
  {
    question: "How long does the first report of a repository take?",
    answer:
      "The star history of a repository that nobody opened before comes from GitHub within a few seconds. The health figures follow when its commits are analyzed, which takes seconds for most repositories and minutes for very large ones.",
  },
];
