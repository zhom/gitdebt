---
title: "Star History alternative with commit data"
metaTitle: "Star History alternative for GitHub"
description: "gitdebt draws the star history of any public GitHub repository without a token, and adds commits, contributors and downloads. Compare it with Star History."
updatedDate: "2026-12-30"
order: 1
faq:
  - question: "Does Star History need a GitHub token?"
    answer: "Its website does. Star History's guide says that GitHub's star history API answers only authenticated requests, so you add your own token, which stays in your browser. The image that it gives you for a README works without one."
  - question: "Does gitdebt need a GitHub token?"
    answer: "No. gitdebt reads GitHub on its own server and stores the daily star counts. You type a repository name and see the chart."
  - question: "Can I compare several repositories in both tools?"
    answer: "Yes. Both draw several repositories on one chart, by date or by days since the first star, with a log scale. gitdebt takes up to eight."
  - question: "Do both tools show the same star counts?"
    answer: "Both read GitHub's star history endpoint, which counts current stargazers for each day. Small differences come from when each tool last read the repository."
  - question: "Is gitdebt open source?"
    answer: "Yes. gitdebt and Star History both use the MIT license."
related:
  - label: "How to add a star history chart to a README"
    href: "/guides/add-star-history-chart-to-readme"
  - label: "How to fix a star history chart that does not load"
    href: "/guides/fix-star-history-chart"
  - label: "Compare GitHub repositories"
    href: "/compare"
---

Use gitdebt when you want to see a repository's stars and its commits on one page, or when you do not want to give a website a GitHub token. Use Star History when you like its hand-drawn chart style or its global rank badge.

## What each tool draws

Star History draws one thing: the number of stars over time. Its chart looks sketched by hand, and many README files already have it. The site also publishes weekly star rankings and a newsletter.

gitdebt draws the same curve from the same GitHub endpoint and adds what the commit history says: commits per month, the last 52 weeks as a skyline, how many people write half of the commits, lines of code by language, and stars against package downloads. Each of these is an image for a README too.

## Tokens and accounts

On star-history.com you add a GitHub access token before you can open a chart. Any token works, with no permissions, and it stays in your browser's local storage. gitdebt asks for no token and no account on the website, in the README image or in the API.

## Move a README chart to gitdebt

Replace the image address and the link. `OWNER/REPO` is your repository.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark" />
    <img alt="Star history of OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light" />
  </picture>
</a>
```

To see the result first, open the [README badge generator](/badges) and enter your repository.

## When Star History is the better choice

- You want the sketched look that readers recognise.
- You want a badge with the repository's global rank from Star History.
- You follow its weekly rankings and monthly posts.

Both tools have a Chrome extension. gitdebt also has one for [Firefox](https://addons.mozilla.org/firefox/addon/gitdebt-github-star-history/).
