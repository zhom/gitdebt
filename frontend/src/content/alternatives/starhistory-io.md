---
title: "starhistory.io alternative without a GitHub App"
metaTitle: "starhistory.io alternative"
description: "starhistory.io asks you to install a GitHub App with write access. gitdebt charts any public repository from its name, with no app and no login."
updatedDate: "2026-12-30"
order: 6
faq:
  - question: "Why does starhistory.io ask for write access?"
    answer: "Its home page says that GitHub's stargazer list is open only to admins and collaborators, and that the app needs the contents permission to count as one. It also says that it only reads star data."
  - question: "Is a GitHub App still necessary for a star chart?"
    answer: "Not for a public repository. In September 2026 GitHub added an endpoint with the stars of each day for any public repository."
  - question: "Can gitdebt chart a private repository?"
    answer: "No. gitdebt reads public repositories only."
  - question: "Can I set a time range in the image?"
    answer: "Yes. Add from and to dates to the gitdebt image address, for example from=2026-01-01&to=2026-06-30."
related:
  - label: "How to add a star history chart to a README"
    href: "/guides/add-star-history-chart-to-readme"
  - label: "GitHub star history API"
    href: "/blog/github-star-history-api"
  - label: "Star History alternative"
    href: "/alternatives/star-history"
---

starhistory.io draws charts for repositories where you installed its GitHub App. gitdebt draws them for any public repository, also one that you do not own, and installs nothing. Both give you an image address for a README.

## Why the two tools work differently

On June 30, 2026 GitHub limited the list of stargazers to a repository's own admins and collaborators. starhistory.io answered with a GitHub App: when you install it, it counts as a collaborator and can read that list.

In September 2026 GitHub opened a separate endpoint, `/stargazers/history`, with the number of stars for each day and no names. It works for every public repository. gitdebt reads this endpoint, so it needs no access to your account.

## Change the image

```diff
- https://api.starhistory.io/png?repos=OWNER/REPO
+ https://api.gitdebt.com/api/repos/OWNER/REPO/chart.png?theme=light
```

| starhistory.io option | gitdebt parameter |
| --- | --- |
| `style=dark` | `theme=dark` |
| `range=90d` | `from=` and `to=` with dates |
| Several repositories in `repos` | `https://api.gitdebt.com/api/chart.svg?repos=OWNER/REPO,OWNER/REPO` |

After you change the image, you can remove the app in your GitHub settings under Applications.

## When starhistory.io is the better choice

- You want one of its four chart styles.
- You prefer rolling ranges such as the last 90 days in the image address.
