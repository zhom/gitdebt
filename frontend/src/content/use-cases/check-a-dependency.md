---
title: "Check a GitHub dependency before you adopt it"
metaTitle: "Check a GitHub dependency before you use it"
description: "Read four things about an open source library in one report: recent commits, who writes them, what changes most, and how its stars grew."
updatedDate: "2026-12-30"
order: 1
faq:
  - question: "Do many stars mean that a library is maintained?"
    answer: "No. Stars count the people who marked the repository at some time. Look at the commits of the last 90 days for maintenance."
  - question: "Can I check a repository that nobody looked up before?"
    answer: "Yes. Enter its name. gitdebt reads the stars first and then the commits, and the page fills in as the data arrives."
  - question: "Does gitdebt find security problems?"
    answer: "No. Use a security tool such as OpenSSF Scorecard or your package manager's audit command for that, and use gitdebt for activity and ownership."
  - question: "Can I do this check in a script?"
    answer: "Yes. The address api.gitdebt.com/api/repos/OWNER/REPO/health.json gives the same readings as JSON, without a key."
related:
  - label: "How to check if a GitHub repo is still maintained"
    href: "/blog/check-github-repo-maintained"
  - label: "Show repository activity in Renovate pull requests"
    href: "/integrations/renovate"
  - label: "Terms in a repository report"
    href: "/glossary"
---

Open the report of the library, for example [fastapi/fastapi](/fastapi/fastapi), and read it in this order. The whole check takes a few minutes, and every reading comes from public data.

## 1. Look at the recent commits

The report shows the commits of the last 90 days and of each month. A small, finished library can be quiet and still be a good choice. A framework or a security library needs steady work.

## 2. See how many people carry the work

The contributor reading says how many people wrote half of the commits. When that is one person, ask what happens to your project if they take a long break: can you fix a bug in the library yourself, or replace it?

## 3. Find where the code changes

The report lists the files with the most commits, and the files that appear most in commits marked as a fix. If the part that you plan to use is at the top of both lists, read its recent changes before you build on it.

## 4. Read the star curve last

The curve shows when people found the project. A jump on one day is often a post on a news site. A line that keeps rising for years says that people keep finding it useful.

## 5. Compare the candidates

Put the libraries on your shortlist into the [comparison](/compare). It draws up to eight on one chart, by date or by days since the first star, with their size and commit activity below.

To see these readings while you edit `package.json` or `Cargo.toml`, use the [VS Code extension](/integrations/vscode).

Save the report link in your decision record. The next person who asks "why this library?" can open it and see the current numbers.
