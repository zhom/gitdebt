---
description: How do React vs Vue GitHub stars compare fairly? Line up facebook/react with vuejs/core by days since first star, and keep Vue 2 as its own line. Chart both.
faq:
  - answer: Stars move with a transferred repository, and GitHub Docs lists stars among what is transferred too. A renamed repository stays reachable because GitHub redirects references from the old name, so references to the old name still lead to the same repository.
    question: Do stars stay with a repository that is transferred or renamed?
  - answer: An archived repository is read-only, per GitHub Docs, so commits stop while the repository stays visible. A star count cannot show that status, so read the archived banner and the commit history beside the stars when you compare star counts between projects.
    question: What does an archived repository mean for its star count?
  - answer: You can export the React and Vue star history from the gitdebt comparison in CSV or JSON format, and star history needs no sign-in. To do it, chart facebook/react, vuejs/core and vuejs/vue as separate lines in the comparison, then export the data.
    question: Can I export the React and Vue star history?
publishDate: "2026-12-16"
tags:
  - github stars
  - react
  - vue
  - star history
  - repository comparison
  - open source
title: How to compare react vs vue GitHub stars at the same age
---

**React vs Vue GitHub stars is a fair comparison only when each repository is named: `facebook/react` against `vuejs/core` (Vue 3), with `vuejs/vue` (Vue 2) kept as its own line. Stars record interest, not usage or upkeep, so read each star curve next to that repository's commit history.**

Lists, READMEs and charts often show a number labeled "Vue stars" next to React's, with no repository name and no date. Nothing says whether it counts `vuejs/core`, `vuejs/vue` or something else, or when someone read it.

After reading, you'll be able to name the repository behind each figure in a react vs vue github stars comparison, read both curves at the same age, and check each project's commit history for signs of upkeep.

> **Key Takeaways**
> - Survey labels change between editions, so name the edition and its date beside every survey metric you quote.
> - Equal-start growth compares `facebook/react` and `vuejs/core` at the same age, in [days since each first star](https://gitdebt.com/compare/frontend-frameworks), so the older project's head start drops out.
> - Read `vuejs/vue` as Vue 2 history: quiet recent commits there follow from its end of life.

## React vs Vue GitHub stars: which repositories are being compared?

The comparison sets `facebook/react` against `vuejs/core`, the Vue 3 repository, and keeps `vuejs/vue`, the separate Vue 2 repository, as its own line.

![Illustration for React vs Vue GitHub stars: which repositories are being compared?](https://api.birchseek.com/m/eQ_xkgCoaTu9HCo5Yn18M8L3LZ_YoYJZ.webp)

| Repository | What it holds | Status | How to chart |
| --- | --- | --- | --- |
| `facebook/react` | React | Baseline line | One line, by date |
| `vuejs/core` | Vue 3 | Vue 3 line | Own line, same window |
| `vuejs/vue` | Vue 2 | End of life | Own line, labeled Vue 2 |

The split comes from Vue 3 itself. One [write-up of the star numbers](https://feifeigd.github.io/blog/2026/07/24/ai-react-vs-vue/) explains that "Vue 3 把仓库拆分成了 vuejs/core", so Vue 3 started a new repository.

A bare "Vue stars" figure beside React's doesn't name its repository. It can set a Vue 3 or a Vue 2 count against React without saying which.

In a [gitdebt frontend frameworks comparison](https://gitdebt.com/compare/frontend-frameworks), each repository is its own line, and the lines stay separate. Use `facebook/react` with `vuejs/core` to compare React against current Vue.

What each single-line chart answers:

- Only `vuejs/vue`: a question about Vue 2, up to its end of life.
- Only `vuejs/core`: a question about Vue 3.

Dated figures for each line are in the gitdebt report or comparison.

## What does a GitHub star measure, and what does it miss?

A GitHub star is a bookmark and a sign of appreciation. It doesn't count users, rate satisfaction or show that anyone maintains the project.

[GitHub Docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can star repositories "to keep track of projects you find interesting" and that starring "shows appreciation to the repository maintainer for their work."

Someone can star `facebook/react` and never install it. Someone else can use `vuejs/core` every day without starring it. Maintenance lives in the commit history, so read each repository's commits beside its star curve.

The research and practical checks for a star history are in our [guide to fake GitHub stars](https://gitdebt.com/blog/fake-github-stars). As its [methodology page](https://gitdebt.com/about) states, gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts.

## How do stars compare with npm downloads and developer surveys?

Stars measure interest only, while npm downloads, dependents and developer surveys each measure a different part of adoption.

| Signal | What it counts | Caveat |
| --- | --- | --- |
| Stars | Bookmarks, interest | Not usage or upkeep |
| npm downloads | Package fetches in a window | Includes CI and bots |
| Dependents | Projects that depend on a package | Public GitHub projects only |
| Stack Overflow survey | Developer answers, popularity | One sample per edition |
| State of JS | Usage and satisfaction answers | Labels differ by edition |

Our guide to [GitHub stars versus downloads](https://gitdebt.com/blog/github-stars-vs-downloads) says downloads "count fetches including CI and bots", so a download total counts installs, not people.

Survey results age fast. The [Stack Overflow survey of February 2020](https://gist.github.com/user01010011/827b368f80db6e1dc38858b962655812) covered 65,000 developers and listed popularity next to "loved" and "wanted", so label it 2020, never current.

The [Stack Overflow Developer Survey 2025](https://feifeigd.github.io/blog/2026/07/24/ai-react-vs-vue/) also reports React and Vue usage. Read the respondent count and survey date on each edition's own results page, and do the same for State of JS.

Match the signal to the question:

- Stars show interest in `facebook/react` or `vuejs/core`.
- Downloads show installs.
- Dependents show public reuse.
- Surveys show what developers say they use.

## How do React and Vue GitHub stars compare at the same age?

React and Vue GitHub stars compare fairly at the same age when each repository is aligned to its own first star instead of to the calendar. A calendar-date chart favors the older repository, because it has had more days to collect stars before the newer one appears on the axis.

1. Open the [frontend frameworks comparison](https://gitdebt.com/compare/frontend-frameworks), or add `facebook/react` and `vuejs/core` to a gitdebt comparison. Add `vuejs/vue` as its own line only if Vue 2 matters. You should see one labeled line per repository.

2. Switch the axis from calendar date to days since first star. Every line should then start at the same left-edge point.

3. Pick a scale. Linear shows the absolute gap between lines. Log shows growth rate, so roughly parallel lines mean similar rates.

4. Fix the date window and compare the same day counts, such as the first 90 days of each line. Record the read date beside your reading.

[Chart any repository's star history](https://gitdebt.com/) and export the same window as CSV or JSON to check it in a spreadsheet.

## Do stars show whether React and Vue are still maintained?

Stars can't show whether React or Vue is still maintained, because a star records what the crowd did once, while commits record what the maintainers did. Treat them as two independent sources, and see [reading stars and commits together](https://gitdebt.com/blog/github-compare-stars-commits) for the method.

Open the report for each repository: `facebook/react`, `vuejs/core` and `vuejs/vue`. Each report carries four readings taken from the git history:

- Maintenance: how steady the commit cadence is.
- Ownership: how few contributors write half the commits.
- Repair load: the fix-labelled share of changes.
- Debt markers: TODO and FIXME movement.

Read each reading beside its own star curve as a directional signal. Ownership concentration shows where knowledge has pooled in a codebase. It's not a judgment about any person.

Read `vuejs/vue` as a Vue 2 repository.

[GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) says archiving a repository "makes it read-only for all users and indicates that it's no longer actively maintained". A flat commit line on an archived repository reflects that status.

## Frequently asked questions

### Do stars stay with a repository that is transferred or renamed?

Stars move with a transferred repository: [GitHub Docs on transfers](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository) lists stars among what is transferred too. A renamed repository stays reachable because [GitHub redirects references](https://docs.github.com/en/repositories/creating-and-managing-repositories/renaming-a-repository) from the old name.

### What does an archived repository mean for its star count?

Archiving makes a repository read-only, per [GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories), so commits stop while it stays visible. Stars can't show that status, so read the archived banner and commit history beside them.

### Can I export the React and Vue star history?

Chart `facebook/react`, `vuejs/core` and `vuejs/vue` as separate lines, then export.

## Chart both repositories and put the star history in your README

To finish your react vs vue github stars check, chart `facebook/react` and `vuejs/core` (plus `vuejs/vue` if you need Vue 2) in a [gitdebt frontend frameworks comparison](https://gitdebt.com/compare/frontend-frameworks), aligned by days since first star. Then open each report for its commit history.

To put either chart in your README:

1. Copy the plain image URL snippet from [gitdebt's badges page](https://gitdebt.com/badges) and swap OWNER/REPO in `https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg`.
2. Use the light and dark variants in one `<picture>` element, with `theme=light` and `theme=dark`.
3. Keep the `?ref=readme` link.

[Chart any repository's star history at gitdebt.com](https://gitdebt.com/).

## Sources

[AI 更擅长写 React 还是 Vue？被榜单掩盖的真相 | d7kj](https://feifeigd.github.io/blog/2026/07/24/ai-react-vs-vue/) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [About and methodology - gitdebt](https://gitdebt.com/about) · [GitHub stars vs downloads: measuring real open source…](https://gitdebt.com/blog/github-stars-vs-downloads) · [Front-end frameworks popularity (React, Vue and Angular) ·…](https://gist.github.com/user01010011/827b368f80db6e1dc38858b962655812) · [Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) · [Transferring a repository - GitHub Docs](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository) · [gitdebt README badges and embeds](https://gitdebt.com/badges). Every other source is linked where the article cites it.
