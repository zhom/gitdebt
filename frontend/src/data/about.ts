/**
 * Who runs gitdebt and how to reach them: the facts and questions of the About
 * page. What the product does and costs is in `facts.ts`.
 */

export type AboutFact = { term: string; text: string; href?: string };

export const ABOUT_FACTS: readonly AboutFact[] = [
  { term: "Price", text: "Free, no paid plan" },
  { term: "Account", text: "Not needed. GitHub sign-in is optional" },
  { term: "Started", text: "July 2026" },
  { term: "Run by", text: "Internet Technology Services LLC" },
  {
    term: "Source code",
    text: "github.com/zhom/gitdebt",
    href: "https://github.com/zhom/gitdebt",
  },
  {
    term: "License",
    text: "MIT",
    href: "https://github.com/zhom/gitdebt/blob/main/LICENSE",
  },
  { term: "Star data", text: "GitHub's star history, counted per day" },
  {
    term: "Browser extension",
    text: "Chrome and Firefox",
    href: "https://github.com/zhom/gitdebt#browser-extension",
  },
  {
    term: "Contact",
    text: "support@gitdebt.com",
    href: "mailto:support@gitdebt.com",
  },
];

export type AboutQuestion = { question: string; answer: string };

export const ABOUT_FAQ: readonly AboutQuestion[] = [
  {
    question: "Is gitdebt part of GitHub?",
    answer:
      "No. gitdebt is an independent project. It reads public data from GitHub's API and from public git repositories.",
  },
  {
    question: "Can I run gitdebt on my own server?",
    answer:
      "Yes. The API, the worker, the site and the browser extension are in one repository under the MIT license. The README has the steps. You need Postgres, Redis and a GitHub token.",
  },
  {
    question: "Does gitdebt know who starred a repository?",
    answer:
      "No. It stores the number of stars for each day. It does not store the people who starred, and it does not score or label accounts.",
  },
  {
    question: "How often does the data change?",
    answer:
      "A background worker refreshes each repository, and popular ones more often. It reads the full star history again at least every 30 days, so removed stars leave the curve. The report shows the date of its data.",
  },
  {
    question: "How do I report a wrong number or a bug?",
    answer:
      "Open an issue at github.com/zhom/gitdebt/issues, or write to support@gitdebt.com. Report a security problem in private, as SECURITY.md in the repository says.",
  },
];
