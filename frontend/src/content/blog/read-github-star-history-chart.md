---
description: How to read a GitHub star history chart? Check the axes, confirm a cumulative line and the date range, then read slope changes. Learn what spikes show.
faq:
  - answer: "A GitHub star bookmarks a repository and shows appreciation to its maintainers, according to GitHub Docs, and it is not a measure of quality. Borges and Valente's research found developers star for several reasons, so a star count is a popularity signal and does not measure maintenance."
    question: What does a GitHub star mean, and is it a measure of quality?
  - answer: "You can add the same chart to your README without signing in, because it is a plain image URL that renders without JavaScript. It also needs no connected repository. The URL format is https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg, with your own owner and repository names in place of OWNER and REPO."
    question: Can I add the same chart to my README without signing in?
  - answer: "gitdebt does not tell you whether a spike on the chart is made of fake stars, because it doesn't flag stars as fake, real or suspicious. To interpret a spike on the star history chart, read it against the repository's releases and commits."
    question: Does gitdebt tell me whether a spike is made of fake stars?
publishDate: "2026-12-30"
tags:
  - github stars
  - star history
  - commit history
  - repository health
  - open source
title: How to read a GitHub star history chart and compare two repos
updatedDate: "2027-01-02"
---

**How to read a GitHub star history chart comes down to four checks: identify the axes, confirm the line is cumulative, check the date range, then read changes in slope rather than the end total. The curve counts star events and says nothing on its own about whether a project is maintained, so pair it with the commit history.**

The same curve shows up in dependency READMEs, launch posts and maintainers' own repositories. Developers vetting a dependency and maintainers embedding a chart both need to know what it can and cannot say.

> **Key Takeaways**
> - Compare repositories by days since each one's first star, so age doesn't skew the comparison.
> - Switch to a log scale when one repository is far larger than the other.
> - A plateau beside steady monthly commits is consistent with a project still being worked on.
> - Record the date of every bend in the slope, then match each one to releases and commits.

## How do you read a GitHub star history chart, step by step?

Learning how to read a GitHub [star history chart](https://gitdebt.com/blog/read-star-history-chart) takes four steps, and each step ends with something you can say about the chart. Follow along on the public report for `vitejs/vite` at `gitdebt.com/vitejs/vite`, or on any other public repository.

![An illustration of a man using a magnifying glass to examine intersecting, upward-pointing arrows against a digital backdrop.](https://api.birchseek.com/m/ldCEsKX5yIAFA4xPcCJTCb6Au2zavNv0.webp)

1. Name the axes. The x-axis is either calendar date or days since the first star. The y-axis is stars, on a linear or log scale. This step is done when you can say in one sentence what the x-axis measures.

2. Confirm the line is cumulative. On a cumulative line, the slope at any point is the rate of new stars, and a flat stretch means few new stars, not missing history. A series that is net of unstars can dip slightly.

3. Check the date range. Set the window to the full history. A window that starts mid-life hides the early climb and makes a mature repository look flat. The first point on the line should be the repository's first star.

4. Read slope changes. Find each bend and read it as stars per day. Write down the date of every bend so you can check it against releases and commits later. The end total is the least informative number on the chart, because it folds every earlier slope into one figure.

## What do spikes, plateaus and staircases show, and what do they not?

Knowing how to read a GitHub star history chart mostly means recognizing five curve shapes, and each one shows a count over time without saying what caused it.

1. Spike: a steep rise over a short span. Many stars arrived in a short time, but the curve does not say why, so check releases, launch dates and commits around that date.

2. Steady climb: a roughly constant slope, meaning a consistent rate of new stars. It says nothing about maintenance, so check the commit trend beside it.

3. Plateau: a near-flat line, meaning few new stars in that window. A mature project can stop gaining stars while commits continue, so a plateau alone does not show decline or abandonment. Check the commit trend.

4. Renewed climb: a flat stretch followed by a rise. It is consistent with a release, a rewrite or fresh attention, so check the release and commit history for that date.

5. Staircase: repeated jumps with flat runs between them. It is consistent with discrete events such as launches or mentions. Match each step to a dated event.

A star curve holds counts by date, so it can't label any star as fake, real or suspicious. Read a spike against releases and commits, the method used in the [guide to reading GitHub star spikes with commit data](https://gitdebt.com/blog/github-star-spikes).

## Linear or log, calendar or aligned: which view compares repos fairly?

Two separate settings decide whether a star history chart compares repositories fairly: a log scale compares growth rates across very different sizes, and alignment to each repository's first star compares a young repository with a mature one.

On a linear scale, equal vertical distance means equal star counts. The larger repository dominates and a smaller one looks flat.

On a log scale, equal steps mean equal ratios, so a straight line is steady percentage growth.

The calendar view shows which repository had more stars on the same day, which favors the older one. The aligned view starts each repository at its own first star and compares the same number of days since launch.

To try both, open the [compare page](https://gitdebt.com/compare) and overlay `facebook/react`, `vercel/next.js` and `vitejs/vite`. Read them by calendar date first, which answers "which is larger on a given date?" Then switch to days since first star, which answers "which grew faster from its own start?"

Finally, change linear to log and recheck both questions. Neither view shows which repository is better.

## Where do the daily star counts come from, and what do they leave out?

A star history chart of someone else's repository is built from GitHub's star counts, because the list of who starred is no longer open to everyone. As [GitShine's report on the 2026 change](https://gitshine.com/blog/github-star-history-2026) records, GitHub limited the stargazers list, both the `/repos/{owner}/{repo}/stargazers` endpoint and the Stargazers page, to a repository's admins and collaborators.

The guide to the [GitHub star history API](https://gitdebt.com/blog/github-star-history-api) covers the endpoint that returns counts and how to migrate old code.

A chart built from counts [shows when stars arrived](https://gitdebt.com/blog/when-repo-got-stars). In the words of [WarmStars](https://warmstars.com/guides/github-star-history), "The curve shows how many. It never shows who."

The way the series is built adds two more limits:

- Unstars: people can remove a star. As the [guide to the GitHub repo star timeline](https://gitdebt.com/blog/github-repo-star-timeline) explains, the cumulative line is net of unstars and can differ slightly from the live total shown on the repository page.
- Weekly buckets: if the series is grouped by week, a spike that lasted two days appears as one week's step.

## How to read a GitHub star history chart with a checklist

A star history chart shows what the crowd did over time, and a short checklist turns each shape into a question to check rather than a verdict.

1. Compare the slope now with earlier years. A flatter slope is consistent with fewer new stars per day, and the curve does not say why.

2. For a spike, look for a dated release or commit burst near the same date.

3. For a plateau, open the commit trend. A flat star line beside steady monthly commits is consistent with a project that is still being worked on.

4. For a renewed climb, look for a recent release.

5. Confirm the chart starts at the first star, so you aren't reading a window as the whole history. If the first point sits far above zero, widen the window before you read anything else.

When you practice how to read a GitHub star history chart, keep one rule in mind. Stars are what the crowd did, and commits are what maintainers did. Read them as two sources and keep them out of a single blended score.

[Chart any repository's star history](https://gitdebt.com/) to run the checklist.

## Frequently asked questions

### What does a GitHub star mean, and is it a measure of quality?

A GitHub star bookmarks a repository and shows appreciation to its maintainers, per [GitHub Docs on saving repositories](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars). [Borges and Valente's research](https://arxiv.org/abs/1811.07643) found developers star for several reasons, so a star count is a popularity signal, not a measure of quality or maintenance.

### Can I add the same chart to my README without signing in?

Yes. According to [gitdebt's README badges page](https://gitdebt.com/badges), the chart is a plain image URL that renders without JavaScript, so it needs no sign-in or connected repository: `https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg`.

### Does gitdebt tell me whether a spike is made of fake stars?

No. As its [methodology page](https://gitdebt.com/about) states, gitdebt doesn't flag stars as fake, real or suspicious. Read a spike against releases and commits instead.

## How to read a GitHub star history chart beside the commit trend

Pick one repository you depend on or maintain, such as `vitejs/vite`, and [chart any repository's star history](https://gitdebt.com/). Run the four steps on its curve and keep the dated list of bends.

Then open the commit trend beside the curve before you call a plateau decline or a spike health. If the repositories you compare differ widely in size, read the guide to [star history on a log scale vs linear](https://gitdebt.com/blog/star-history-log-scale) next.

To show your own curve, copy a snippet from [README badges and embeds](https://gitdebt.com/badges), which come in light and dark, and replace `OWNER/REPO` with your slug.

## Sources

[GitHub Star History After the 2026 Stargazer Change |…](https://gitshine.com/blog/github-star-history-2026) · [GitHub Star History: How to Read a Repo's Growth · WarmStars](https://warmstars.com/guides/github-star-history) · [GitHub repo star timeline: How to read, embed and compare it](https://gitdebt.com/blog/github-repo-star-timeline) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [What's in a GitHub Star? Understanding Repository Starring…](https://arxiv.org/abs/1811.07643) · [README badges, star-history charts and embeds](https://gitdebt.com/badges) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about)

Facts checked on 27 December 2026 against 7 sources.
