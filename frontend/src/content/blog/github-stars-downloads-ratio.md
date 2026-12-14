---
description: What is the GitHub stars to downloads ratio? Divide registry downloads in a stated window by stars, log the read date, and compare only peers. Get the steps.
faq:
  - answer: "In GitHub's REST API, watchers_count mirrors stargazers_count, so both return the star total. The number of people who watch a repository for notifications is subscribers_count, a separate field. Use subscribers_count for a watcher figure, and never treat watchers_count as an independent signal."
    question: Why does watchers_count in the GitHub API equal the star count?
  - answer: Use the stars to downloads ratio only as one directional signal beside commit activity and other checks, never as a ranking or verdict between two libraries. A high ratio on a repository with stalled commits reads differently from the same ratio on an active repository.
    question: Should I use the stars to downloads ratio to choose between two libraries?
  - answer: Re-read the numbers each time you quote them, because star totals and download counts change constantly. Record the source, the window and the read date beside each figure, or describe a repository by its type instead of quoting a live figure.
    question: How often should I re-read the numbers?
publishDate: "2026-12-14"
tags:
  - github stars
  - package downloads
  - npm
  - open source metrics
  - commit activity
  - dependency evaluation
title: How to calculate the GitHub stars to downloads ratio in 4 steps
---

**The GitHub stars to downloads ratio is a package's registry downloads in a stated window divided by its repository's stars, written as downloads per star. Stars count GitHub bookmarks and downloads count registry fetches, so the two numbers come from separate counters. Pick one direction, record the window and the read date, and read the result as a directional signal.**

A repository can show thousands of stars without telling you whether anyone installs it. Maintainers who need traction evidence, developers checking a dependency, and analysts reading GitHub numbers all run into that gap.

The github stars to downloads ratio helps when you keep three records apart: stars are what the crowd did, downloads are what consumers did, and commits are what maintainers did. You will be able to compute the ratio with a repeatable procedure, read it beside commit history, and see where it breaks.

> **Key Takeaways**
> - [gitdebt's stars-versus-downloads guide](https://gitdebt.com/blog/github-stars-vs-downloads) says to compare ratios only between peers in one category; one number alone doesn't mark a package healthy.
> - A high ratio isn't proof of many users, because downloads include automated traffic such as CI, mirrors and bots.
> - Stars are a running total and downloads cover a window, so record the window and read date every time.
> - Read the ratio beside the commit trend: a high ratio means something different on stalled commits than on an active repository.

## What does a star count, and what does a download count?

A GitHub star counts one user's bookmark of a repository, a cumulative total that persists until someone removes it. A download counts one fetch of a package file from a registry, which includes machines as well as people.

![Illustration for What does a star count, and what does a download count?](https://api.birchseek.com/m/B8IZLXqfnkEgZDJitPqQVrtTbSo2LmS-.webp)

[gitdebt's guide to stars versus downloads](https://gitdebt.com/blog/github-stars-vs-downloads) puts it this way: a download is one fetch of a package file from a registry such as npm, PyPI, crates.io or Docker Hub, so it counts installs, CI runs and mirror syncs alike, not only individual people.

GitHub's documentation on [saving repositories with stars](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says: "You can star repositories and topics to keep track of projects you find interesting and discover related content in your news feed." A star is a saved pointer. It says nothing about whether the account ever ran the code.

Each registry sets its own counting rule, so read its documentation before comparing numbers. npm documents its downloads API. The Python Packaging User Guide and PyPI's own statistics documentation cover PyPI.

crates.io documents its download counts, and Docker Hub documents its pull count. One registry's figure is not in the same unit as another's, so treat each as its own measure.

The repository `vercel/next.js` shows how the counters stay apart. It has a star count, and its npm package `next` has a download count. GitHub tallies the first, the npm registry tallies the second, and neither feeds the other.

Add a CI job that installs `next` on every commit, and the download figure can rise while the star count stays where it was.

## How do you calculate the GitHub stars to downloads ratio?

You calculate the GitHub stars to downloads ratio by dividing a package's registry downloads in a stated window by its repository's stars, then writing down the window and the read date. 

1. Identify the package. Open the README install line, then the manifest. You should find one published name.
 - npm: `package.json`
 - PyPI: `pyproject.toml`
 - crates.io: `Cargo.toml`
 - Monorepo: if the repository publishes several packages, pick one and record which, or sum them and say so.
 - Nothing to install: a repository with no package has no ratio.

2. Read downloads for a window. [npm's download-counts documentation](https://github.com/npm/registry/blob/main/docs/download-counts.md) gives point values at `https://api.npmjs.org/downloads/point/{period}[/{package}]` and ranges at `https://api.npmjs.org/downloads/range/{period}[/{package}]`. The call `https://api.npmjs.org/downloads/point/last-week/PACKAGE` returns one number for the last week. For PyPI, the [Python Packaging User Guide](https://packaging.python.org/en/latest/guides/analyzing-pypi-package-downloads/) points to a public download statistics dataset. 
 - For crates.io and Docker Hub, check the package page and its documentation for a history.
 - If you find only one running total, treat the ratio as a snapshot. Repeat the reading later to build your own series.

3. Read stars. Take the cumulative total from the repository page, or the stars gained in the same window from a star history such as a [gitdebt repository report](https://gitdebt.com/report). Cumulative stars against one week of downloads mixes two time scales, so label which one you used.

4. Divide and record. Divide downloads by stars, so the result reads as downloads per star, and keep that direction every time. Write one line per reading with the read date, the registry page, the downloads, the stars and the window.

## What inflates or distorts the numbers behind the ratio?

Automated downloads, lasting stars, repositories with nothing to install, mismatched time windows and multi-package repositories all distort the GitHub stars to downloads ratio. They push it in different directions, so a surprising number is a prompt to look closer.

Downloads include machines. [gitdebt's guide to stars versus downloads](https://gitdebt.com/blog/github-stars-vs-downloads) describes a download as a registry fetch that "includes automated traffic such as CI, mirrors and bots." A build job that reinstalls a package on every run can fetch it again each time, so read a high ratio as an upper bound on human use.

Stars outlive maintenance. A star stays until someone removes it, and a stalled repository can keep both its stars and its downloads. A steady ratio therefore says nothing about whether anyone still maintains the code, which is why the commit trend (monthly commit volume) from the git history belongs beside it.

Some repositories have nothing to install. Curated lists, tutorials and study plans publish no package, so the ratio has no meaning for them.

The same holds for projects that ship through binaries, system packages or containers outside the one registry you read.

Cumulative stars meet per-period downloads. Stars are a running total since the first star, while registry figures often cover a week or a month. Write the window next to the ratio, or compare only ratios built the same way.

One repository can publish many packages. Decide whether to sum downloads across all of them or use the primary package, then record which you did. Summing can count one person's install of several packages several times, and using only the primary package leaves the others out.

The [angular/angular star history and report](https://gitdebt.com/angular/angular) shows the problem. Open it, then search npm for the `@angular` scope: one repository star count sits beside several separate package download counts, so the ratio changes with the packages you choose.

## What is a good GitHub stars to downloads ratio?

A good GitHub stars to downloads ratio exists only relative to peers: no fixed threshold applies, so you judge a ratio against packages in the same category, read over the same window.

Pick one category, such as the repositories on the [frontend frameworks star history comparison](https://gitdebt.com/compare/frontend-frameworks). Read each package's downloads for the same window on the same read date, divide by each repository's stars, and line the results up. The package far from the rest is a question to investigate.

Stars and downloads can diverge for ordinary reasons. Each has a simple cause:

- **Launch spike.** Stars jump after a launch while downloads stay flat.
- **Dependents.** Downloads climb because other packages depend on the one you're checking.
- **CI traffic.** Build jobs fetch the package on every run.
- **Other channels.** A repository that ships through another channel shows almost no registry downloads.

None of these is a warning sign on its own.

A gap between stars and downloads can tempt a reader to suspect purchased or fake stars. The gap alone is not evidence of manipulation, because launch spikes, dependents, CI traffic and other distribution channels produce the same pattern.

gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts or profile stargazers. It stores star dates and day counts only.

## How do you read stars and downloads over time instead of as one number?

You read stars and downloads over time by putting both on one time axis and watching how the ratio moves across many readings. [gitdebt's guide to stars versus downloads](https://gitdebt.com/blog/github-stars-vs-downloads) gives that advice directly: "Read both against peer packages, over time, and beside commit activity."

Start by matching the units. If your download series is weekly and your star series is daily, sum the daily star gains into the same calendar weeks.

Then divide each week's downloads by a fixed denominator, either that week's new stars or the running star total. Keep that choice for every repository you compare.

Next, compare by age rather than by calendar. The [gitdebt compare page](https://gitdebt.com/compare) lets you overlay repositories "by calendar date or days since first star". Reading by days since first star lines up a package launched last spring with one from years ago, so you can compare their first 90 days directly.

Stars can also arrive in bursts, for example after a launch post. A snapshot taken that week catches the spike in the denominator, which is a reason to read the series instead of one reading.

Finally, set the commit trend beside the ratio. Stars record what the crowd did and commits record what maintainers did, so keep them as two separate readings.

To see stars against downloads on one chart, paste this snippet into a README and swap `OWNER/REPO` for your repository. The chart is a plain image URL; keep the `?ref=readme` link around it. More [README embeds and star-history charts](https://gitdebt.com/badges) are listed on the badges page.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <img src="https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg" alt="Stars versus downloads for OWNER/REPO">
</a>
```

The [gitdebt methodology page](https://gitdebt.com/about) documents where each series comes from.

## Frequently asked questions

### Why does watchers_count in the GitHub API equal the star count?

In [GitHub's REST API for repositories](https://docs.github.com/en/rest/repos/repos), watchers_count mirrors stargazers_count, so both return the star total. The number of people who watch a repository for notifications is subscribers_count, a separate field. Use subscribers_count for a watcher figure, and never treat watchers_count as an independent signal.

### Should I use the stars to downloads ratio to choose between two libraries?

Use it as one directional signal beside commit activity and other checks. A ratio far from its peers tells you which library to examine more closely; it does not rank them.

### How often should I re-read the numbers?

Re-read them each time you quote them, because star totals and download counts change constantly. Record the source, window and read date beside each figure, or describe a repository by type instead of quoting a live figure.

## Check a package's downloads against its stars on gitdebt

Find the stars-versus-downloads chart and read it beside the commit trend, checking whether the repository still merges changes.

Next, pick two or three peers from the same category and read their ratios with the same window and the same read date. The [GitHub star velocity leaderboard](https://gitdebt.com/leaderboard) shows which repositories are gaining stars fastest if you want more candidates to compare.

Then copy the stars-versus-downloads snippet from [the README embeds page](https://gitdebt.com/badges) into your README, so readers see both numbers on one chart.

## Sources

[GitHub stars vs downloads: measuring real open source…](https://gitdebt.com/blog/github-stars-vs-downloads) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [npm registry: download counts](https://github.com/npm/registry/blob/main/docs/download-counts.md) · [Analyzing PyPI package downloads](https://packaging.python.org/en/latest/guides/analyzing-pypi-package-downloads/) · [Compare GitHub star history](https://gitdebt.com/compare) · [README badges, star-history charts and embeds](https://gitdebt.com/badges) · [REST API endpoints for repositories - GitHub Docs](https://docs.github.com/en/rest/repos/repos)
