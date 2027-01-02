---
title: "Give an AI agent or a report live GitHub repository data"
metaTitle: "GitHub repository data for AI agents"
description: "Read star history, commit activity and contributors of a public GitHub repository as Markdown, JSON or CSV. No key and no GitHub token."
updatedDate: "2027-01-02"
order: 4
faq:
  - question: "Do I need an API key?"
    answer: "No. The API is public. Each IP address has a rate limit."
  - question: "What happens for a repository that gitdebt does not know yet?"
    answer: "The first request reads the star history from GitHub and returns it within a few seconds. The health figures need an analysis of the commits. Until it is done, health.json answers with status 202, and its Retry-After header says when to ask again."
  - question: "Can an agent read private repositories through gitdebt?"
    answer: "No. gitdebt reads public repositories only."
  - question: "Is there an overview for language models?"
    answer: "Yes. gitdebt.com/llms.txt lists the pages and the API addresses."
related:
  - label: "How to get repository stats from an API"
    href: "/guides/repository-stats-api"
  - label: "gitdebt in the GitHub CLI"
    href: "/integrations/github-cli"
  - label: "GitHub star history API"
    href: "/blog/github-star-history-api"
---

GitHub's own API gives an agent raw commits and counts to add up. gitdebt gives it the result: one page of Markdown with the stars, the recent commits and the people behind a repository.

## Choose the format

| You need | Address after `https://api.gitdebt.com` | Format |
| --- | --- | --- |
| A report to read | `/api/repos/OWNER/REPO/report.md` | Markdown |
| Stars for each day | `/api/repos/OWNER/REPO/stars.json` or `stars.csv` | JSON or CSV |
| Commit activity and contributors | `/api/repos/OWNER/REPO/health.json` | JSON |
| The most-starred repositories | `/api/leaderboard.json` | JSON |
| A picture for a report | `/api/repos/OWNER/REPO/chart.png` | PNG |

## Prompt for a dependency check

```text
For each GitHub dependency in package.json, read
https://api.gitdebt.com/api/repos/OWNER/REPO/report.md
List the commits of the last 90 days and how many people wrote half of the commits.
```

## Use it in a script

```bash
curl -s https://api.gitdebt.com/api/repos/facebook/react/health.json | jq '.bus_factor'
```

The number is how many people wrote half of the commits that gitdebt attributed to a person.

In an n8n workflow, the [gitdebt nodes](/integrations/n8n) read the same data without code.

## Put the source in the report

Say that the data comes from gitdebt and link the repository's page, for example `https://gitdebt.com/facebook/react`. A reader can then check the current number.
