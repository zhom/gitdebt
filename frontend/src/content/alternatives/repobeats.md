---
title: "Repobeats alternative without a GitHub login"
metaTitle: "Repobeats alternative for a README"
description: "Repobeats needs a GitHub login for its activity image. gitdebt draws commits, contributors and star history from the repository name alone."
updatedDate: "2026-12-30"
order: 3
faq:
  - question: "Does Repobeats need a login?"
    answer: "Yes. You sign in with GitHub to make the image for your repository."
  - question: "Does gitdebt show issues and pull requests?"
    answer: "No. gitdebt reads stars and the git history. Keep Repobeats if you want issues and pull requests in the image."
  - question: "Can I use the gitdebt images for a repository that I do not own?"
    answer: "Yes. Each image works for any public repository, because the address holds only its name."
  - question: "What do the gitdebt images cost?"
    answer: "Nothing. gitdebt is free and has no paid plan."
related:
  - label: "How to put a commit activity graph in a README"
    href: "/guides/commit-activity-graph-readme"
  - label: "How to show contributors in a README"
    href: "/guides/show-contributors-in-readme"
  - label: "README badge generator"
    href: "/badges"
---

Repobeats puts one image with recent issues, pull requests, commits and top contributors into your README, after you sign in with GitHub. With gitdebt you put the parts that you want into the README as separate images, and you do not sign in. Issues and pull requests are only in Repobeats.

## Which image replaces which part

| In the Repobeats image | gitdebt image |
| --- | --- |
| Commits over time | `stats/commit-trend.svg`, commits per month |
| Contribution heatmap | `stats/heatmap.svg`, the last 52 weeks |
| Top contributors | `stats/bus-factor.svg`, with the share of each person |
| Issues and pull requests | None |
| Not in Repobeats | `chart.svg`, star history since the first day |

Put each path after `https://api.gitdebt.com/api/repos/OWNER/REPO/`.

## Add the commit skyline

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=dark" />
  <img alt="Commits of the last 52 weeks in OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light" />
</picture>
```

Add `&animate=1` to both addresses for a version that moves. The first request for a new repository starts the analysis, and the same address shows the chart when it is ready.

## When Repobeats is the better choice

- Your project lives in its issues, and you want visitors to see them move.
- You want one image and no choices.
