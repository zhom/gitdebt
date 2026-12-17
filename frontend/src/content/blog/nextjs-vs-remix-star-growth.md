---
description: How do you compare Next.js vs Remix star growth fairly? Align each repo to days since its first star, add react-router, and check commits. Start charting.
faq:
  - answer: "Align both repositories to days since their first star, because they started collecting stars at different times. Chart vercel/next.js beside remix-run/remix and remix-run/react-router, since Remix's ideas now live mostly inside React Router. Stars shift with launch spikes and age, so treat them as attention only, never a quality verdict."
    question: How do I compare Next.js and Remix star growth fairly?
  - answer: "You can put up to eight repositories on one set of axes on gitdebt's compare page, so angular/angular can sit beside Next.js and both Remix repositories. Each added curve carries the same limit: stars are net of unstars, and they show attention, not whether anyone maintains the code."
    question: Can I put more than two frameworks on the same chart?
  - answer: "A lower star count doesn't make a framework riskier, because stars say nothing about whether a project is maintained. Check the commit history of the project instead: maintenance, ownership and repair load are directional signals, and none of them is a verdict."
    question: Is a framework with fewer stars riskier to adopt?
publishDate: "2026-12-09"
tags:
  - nextjs
  - remix
  - react router
  - github stars
  - framework comparison
title: How to compare next.js vs remix star growth by repository age
updatedDate: "2026-12-17"
---

**Compare nextjs vs remix star growth by aligning both repositories to days since their first star, because calendar totals favor whichever project launched earlier. Count both `remix-run/remix` and `remix-run/react-router` as Remix, since [gautamkhorana.com's framework comparison](https://gautamkhorana.com/blog/nextjs-vs-remix-vs-astro-2026/) says Remix's ideas now live mostly inside React Router. Then read each curve beside its commit history: stars record attention, and commits show whether maintainers are still working.**

GitHub shows `vercel/next.js` and `remix-run/remix` as two bare star totals. Developers choosing a framework and marketers tracking traction usually start there, but those totals hide each project's age and leave out `remix-run/react-router`.

With the steps here, you can plot both curves by calendar date and from each repository's first star, then set them beside commit history. You will be able to tell a launch spike from steady attention, and a busy repository from a quiet one.

> **Key Takeaways**
> - Stars given to `remix-run/remix` never move to `remix-run/react-router`, so chart the two repositories separately and never sum them.
> - A log scale keeps the smaller curve visible and gives equal percentage growth an equal slope.
> - npm downloads count CI runs as well as people, so they are a third reading beside stars and commits.
> - gitdebt does not flag stars as fake, real or suspicious, and it stores star dates only.

## Nextjs vs Remix star growth: what do the two curves show?

A nextjs vs Remix star growth comparison covers three curves, one for `vercel/next.js` and two for the Remix lineage, and each curve reads differently by calendar date than by days since first star.

| Criterion | Next.js | Remix |
| --- | --- | --- |
| Repositories to chart | `vercel/next.js` | `remix-run/remix` and `remix-run/react-router` |
| Steward | Vercel | Shopify |
| Router generation | App Router | React Router |

[TechLogHub](https://techloghub.com/compare/nextjs-vs-remix) describes Next.js as "Vercel's App Router-based React framework" and Remix as the React framework "now stewarded by Shopify." [Another comparison on pistack.xyz](https://www.pistack.xyz/posts/2026-08-28-nextjs-vs-remix-vs-astro-react-meta-frameworks-comparison/) says Remix is "now built on React Router."

A Remix curve therefore spans two repositories. A star on either one is a separate event on a separate page.

Plotted by calendar date, a cumulative star curve shows when attention arrived. Aligned by days since each repository's first star, it shows the pace both projects had at the same age, which removes the head start of whichever launched earlier.

In either view, look for four features:

- Launch spike: a steep climb in the first days, usually tied to a public announcement.
- Steady slope: the stretch where the line rises at a roughly constant rate.
- Flattening: a slope that eases off over time.
- Later steps: short jumps you can match against a release date on each project's own release page.

The [frontend frameworks comparison](https://gitdebt.com/compare/frontend-frameworks) draws the live curves you can check these features against.

Pick the view that answers your question:

- Calendar view: see when each project's attention arrived and which releases line up with later steps.
- Days-since-first-star view: compare the pace of `vercel/next.js` and the two Remix repositories at the same age.

A star records one account's click at one moment. A curve that has flattened can belong to a well-maintained project, and a steep one can belong to a repository nobody has touched lately.

## Which repositories count as Remix after the React Router v7 merger?

The Remix team announced the change in a post titled ["Merging Remix and React Router"](https://remix.run/blog/merging-remix-and-react-router). [One independent write-up](https://gautamkhorana.com/blog/nextjs-vs-remix-vs-astro-2026/) puts the result this way: "Remix's ideas now live mostly inside React Router."

A GitHub star belongs to the repository that received it. Stars given to `remix-run/remix` don't move to `remix-run/react-router`, and the reverse is also true.

A standalone `remix-run/remix` total therefore describes the older project rather than the whole lineage. Keep that in mind whenever you read a single Remix number.

The [React Router installation docs](https://reactrouter.com/start/framework/installation) scaffold a new app in framework mode with this command:

```bash
npx create-react-router@latest my-react-router-app
```

The generated project imports from `react-router`, not from a `@remix-run` package. A new Remix-style app started today depends on a different repository from the one the old Remix star count describes.

To compare fairly, put both repositories on one drawing against `vercel/next.js`. On [gitdebt's compare page](https://gitdebt.com/compare), add all three slugs and read each curve on its own.

Don't add the two Remix-lineage totals together. `remix-run/react-router` is a router library with a much longer history than framework mode, so a sum would mix two different audiences and ages.

Stars also say nothing about whether either project is maintained, so pair each curve with its commit history. The [frontend frameworks field](https://gitdebt.com/compare/frontend-frameworks) shows a curated overlay before you build your own.

## Why do raw star totals mislead when one repository launched years earlier?

Raw star totals mislead because a repository that launched earlier has had more days to collect stars, so a total compares a long accumulation against a short one.

Pin each project's launch to the first release on its own repository's releases page, for `vercel/next.js` and `remix-run/remix`. The gap between those two dates is the age effect, and every calendar-date chart contains it.

Equal-start comparison removes the age effect. Set each repository's first star as day 0 and plot stars against days since that first star, so both curves are the same age at every point.

[gitdebt's compare page](https://gitdebt.com/compare) offers this aligned view beside the calendar view.

A log scale handles the second problem, which is size. On a linear axis, the larger series flattens the smaller one into a line near zero.

On a log axis, each gridline multiplies the count (for example, 100 then 1,000 then 10,000). Equal percentage growth looks equally steep, and early growth stays visible for both projects.

To compare nextjs vs Remix star growth at the same age:

1. Switch the axis to days since first star.
2. Turn on log scale.
3. Compare the first 90 days of each curve.
4. Repeat for `remix-run/react-router` if you count it as part of Remix.

Alignment leaves other differences in place. The two projects launched into different markets, with different numbers of React developers looking for a framework.

Aligned curves show how each repository grew at the same age. They don't rank the quality of either project. Treat them as one reading among several.

## What does a GitHub star measure, and what does it miss?

A GitHub star is a bookmark a user adds to a repository to show interest and follow it, and unstarring removes it. Star counts therefore measure attention, net of unstars.

Stars do not measure downloads, real usage or whether a project is maintained. They cluster around launches and grow with a repository's age.

[GitHub Docs on saving repositories with stars](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can star repositories to keep track of projects you find interesting. It adds that starring "also shows appreciation to the repository maintainer for their work."

A star total is the current balance, not a running tally of everyone who ever clicked.

Three limits sit beside every star comparison:

- Launch spikes: a launch week can add a steep jump that shows people noticed a project, without showing they adopted it.

- Age: a repository that has existed for years has had more days to collect stars.
- Inactivity: a repository can stop receiving commits and keep every star it has, so only the commit history shows whether anyone still maintains it.

Star-history data usually comes from GitHub's REST API. In [GitHub's starring API reference](https://docs.github.com/en/rest/activity/starring), the stargazers endpoint "Lists the people that have starred the repository," and a custom media type adds a `starred_at` timestamp that "Includes a timestamp of when the star was created."

That endpoint gives dates for stars that exist today. A star that was later removed has no row to read.

Fake stars are a known industry topic. A [research paper on suspected fake GitHub stars](https://arxiv.org/abs/2412.13459) is titled "A Growing Spiral of Popularity Contests, Scams, and Malware."

gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts. It stores star dates and day counts, never stargazer profiles, and its [methodology page](https://gitdebt.com/about) lists where each series comes from.

## Do npm downloads tell a different story from stars?

npm downloads tell a different story because they record a different event: a star is a bookmark someone chose to add, and a download is a package fetched from the npm registry. Stars show attention, while downloads come closer to adoption, with limits of their own.

The npm registry documents its download-counts API in its [public download-counts docs](https://github.com/npm/registry/blob/main/docs/download-counts.md), and the series has a start date: "The earliest date for which data will be returned is January 10, 2015."

A counter of fetches can't tell a developer's laptop from a CI runner that reinstalls dependencies on every build. Both add to the total.

Four things push the two measures apart:

- Automated installs: every pipeline run can add downloads without adding a single user.
- Package count: a framework that ships several packages spreads its installs across them, so one package name understates it.
- Renames and moves: [the gautamkhorana.com comparison](https://gautamkhorana.com/blog/nextjs-vs-remix-vs-astro-2026/) says Remix's ideas "now live mostly inside React Router", so installs for a `remix` package alone miss part of the lineage. Chart the `react-router` packages beside it.
- Star spikes: a launch-day post can add stars with no matching installs.

To compare adoption, list the packages each framework's own docs name, pull each downloads series from the npm API, and set it beside that repository's stars. Compare the shapes of the curves, and base any adoption claim on numbers you can reproduce.

gitdebt's [README embeds](https://gitdebt.com/badges) include a stars-versus-downloads chart that plots one repository's attention and installs together. Both series are directional signals, and neither says whether the project is maintained.

## What do commit histories say that star curves cannot?

Commit histories record what the maintainers did, while star curves record what the crowd did. gitdebt reads the two as independent sources and never blends them into one score.

For `vercel/next.js`, `remix-run/remix` and `remix-run/react-router`, pair each star curve with four readings. [gitdebt's methodology page](https://gitdebt.com/about) explains that gitdebt computes them from a shallow clone of the repository, so each one is a directional signal.

- Maintenance: how recent and regular the commits are. The commit trend chart shows monthly volume.
- Ownership: how few contributors write half the commits. It shows where knowledge has pooled in a codebase; it's not a judgement about any person. The contributors chart shows the spread.
- Repair load: the fix-labelled share of changes. It describes commit messages and doesn't prove bugs.
- Debt markers: whether TODO and FIXME comments are growing or shrinking.

Since Remix merged into React Router v7, read `remix-run/remix` and `remix-run/react-router` on separate reports. Their commit histories cover different stages of the lineage.

The two sources can disagree. A flat curve with steady commits and a rising curve with sparse commits describe different projects, and only the commits show which one you have.

To read both sources for any repository, enter its slug in the [report tool](https://gitdebt.com/report).

## How do you compare nextjs vs Remix star growth on gitdebt?

You can compare nextjs vs Remix star growth on gitdebt in five steps, and none of them needs an account.

1. Open the chart and add the second Remix repository. Go to the [frontend frameworks comparison](https://gitdebt.com/compare/frontend-frameworks), or open the head-to-head page `gitdebt.com/vs/vercel/next.js/remix-run/remix`. Add `remix-run/react-router`, and you should see three lines: one for `vercel/next.js` and two for the Remix lineage.

Now line the curves up.

2. Switch to days since first star, and the three lines start at the same left edge. In the calendar view, the older repository leads simply because it launched first.
3. Try log scale, so lines of very different height sit close enough to compare slopes. A straight line means a steady percentage growth rate, and gaps on a log axis are ratios, not star differences.

Then narrow the dates and keep a copy of the data.

4. Set an inclusive from/to window. Pick two dates, for example the first year after each launch, and both end dates count. The chart rescales to the window, so a launch spike stops flattening everything after it.
5. Export CSV or JSON, then open the file in a spreadsheet to check any point you read off the chart.

Read each curve for its shape. A steep opening followed by a bend suggests a launch spike, and a steady slope suggests continuous accumulation.

The [README badges and embeds page](https://gitdebt.com/badges) offers copy-paste README snippets for [star-history charts](https://gitdebt.com/blog/read-star-history-chart), light and dark. The embed is a plain image URL, `https://api.gitdebt.com/api/repos/vercel/next.js/chart.svg`, and a `<picture>` element swaps in the `theme=light` or `theme=dark` drawing.

Keep the `?ref=readme` link around the image:

```html
<a href="https://gitdebt.com/vercel/next.js?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/vercel/next.js/chart.svg?theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.gitdebt.com/api/repos/vercel/next.js/chart.svg?theme=light">
    <img alt="Star history for vercel/next.js" src="https://api.gitdebt.com/api/repos/vercel/next.js/chart.svg?theme=light">
  </picture>
</a>
```

The embed is an ordinary image, so it needs no script to render. If a repository shows a placeholder, its analysis is queued and the chart appears at the same URL.

## Frequently asked questions

### How do I compare Next.js and Remix star growth fairly?

Align both repositories to days since their first star, because they started collecting stars at different times. Chart vercel/next.js beside remix-run/remix and remix-run/react-router, since Remix's ideas now live mostly inside React Router. Stars shift with launch spikes and age, so treat them as attention only, never a quality verdict.

### Can I put more than two frameworks on the same chart?

Up to eight repositories can share one set of axes on gitdebt's compare page, so angular/angular can sit beside Next.js and both Remix repositories. Each added curve carries the same limit: stars are net of unstars, and they show attention, not whether anyone maintains the code.

### Is a framework with fewer stars riskier to adopt?

A lower star count doesn't make a framework riskier, because stars say nothing about whether a project is maintained. Check the commit history instead: maintenance, ownership and repair load are directional signals, and none of them is a verdict.

## Chart both frameworks from their first star

Open the [frontend-frameworks comparison](https://gitdebt.com/compare/frontend-frameworks) and add `vercel/next.js`, `remix-run/remix` and `remix-run/react-router`. Switch the axis to days since first star, so the launch-date gap stops deciding the picture.

Note the early climb, any launch spikes and the current slope of each curve. Then open each repository's report and check maintenance, ownership and repair load, which come from the git history rather than from stars.

If you track nextjs vs remix star growth over time, add the light and dark snippet to your docs so the chart stays current at the same URL. Stars say a repository is popular. Its commits say whether it is alive.

Start at [gitdebt](https://gitdebt.com/) and chart both frameworks from their first star.

## Sources

[Next.js vs Remix vs Astro 2026: production-grade comparison](https://gautamkhorana.com/blog/nextjs-vs-remix-vs-astro-2026/) · [Next.js vs Remix — 2026 React Framework Comparison](https://techloghub.com/compare/nextjs-vs-remix) · [Next.js vs Remix vs Astro in 2026: Which React…](https://www.pistack.xyz/posts/2026-08-28-nextjs-vs-remix-vs-astro-react-meta-frameworks-comparison/) · [Merging Remix and React Router](https://remix.run/blog/merging-remix-and-react-router) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [4.5 Million (Suspected) Fake Stars in GitHub: A Growing…](https://arxiv.org/abs/2412.13459) · [npm registry download counts API documentation](https://github.com/npm/registry/blob/main/docs/download-counts.md). Every other source is linked where the article cites it.
