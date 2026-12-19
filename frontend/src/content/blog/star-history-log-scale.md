---
description: How do you read a star history log scale chart? Equal steps mean equal ratios, so a straight line is steady percentage growth. Learn when to switch to linear.
faq:
  - answer: "The star history is exact. gitdebt reads GitHub's own star history as exact daily counts, net of unstars, back to the repository's creation. Older series built from historical data are re-read as gitdebt reaches them. Every chart names its source, coverage date and state."
    question: Is the star history exact or sampled?
  - answer: "gitdebt does not flag stars as fake, real or suspicious, on a log chart or on any other scale. The log chart only draws the curve of star counts. The curve is drawn from GitHub's star history, read as exact daily counts net of unstars."
    question: Does gitdebt flag fake stars on a log chart?
  - answer: "Up to eight repositories fit on one chart. gitdebt's compare page places them on one set of axes, and you can plot them by calendar date or by days since first star. Both views show up to eight repositories at once."
    question: How many repositories fit on one chart?
publishDate: "2026-12-19"
tags:
  - github stars
  - star history
  - log scale
  - repository comparison
  - commit trend
title: How to read a star history chart on a log scale vs linear
---

A star history log scale chart plots equal vertical steps as equal ratios, so a straight line means steady percentage growth. Use log to compare very different sizes and linear to check whether one is still adding stars. Stars show popularity, not maintenance.

Overlay `facebook/react` and `vitejs/vite` on one linear chart and the newer repository sits flat along the bottom. A log axis lifts it into view. The slope then measures ratios, and reading it as raw stars leads to wrong comparisons.

After reading, you can interpret a log curve, pick the right scale for a question, align repositories by age, and check commits beside the stars to see whether anyone still maintains the code.

> **Key Takeaways**
> - Every doubling takes the same height on a log axis, so late gains of thousands of stars can look flat.
> - A log axis can't show zero, so the curve starts at a repository's first star.
> - Compare repositories over one date window, and only up to the youngest repository's age.
> - Read a flattened curve beside the commit trend, never blended with it.

## How do you read a star history log scale chart?

A star history log scale chart spaces the vertical axis by ratio, so each equal step up means the star count multiplied by the same factor. The slope shows percentage growth only, so read absolute star counts from the data.

A repository that gains the same percentage every month draws a straight line on a log axis. A steeper line means a larger monthly percentage.

The logarithm of zero is undefined, so the axis has no height for zero stars. The curve starts at the repository's first star.

The scale compresses late gains. If a repository climbs from 1,000 to 10,000 stars in one year and from 10,000 to 100,000 the next, both years cover the same vertical distance, because each is a tenfold ratio. The first year added 9,000 stars and the second added 90,000.

A late stretch that looks flat can still hold thousands of stars, because a small ratio on a large total is a large count. The guide to [reading spikes, plateaus and log scale](https://gitdebt.com/blog/read-star-history-chart) covers the other shapes a star curve takes.

## How do you compare repositories of different sizes and ages fairly?

Comparing repositories fairly takes three decisions: one date window, one scale chosen for your question, and one shared starting point.

1. Fix one date window: set the same from and to dates for every repository, since different windows compare different stretches of history.
2. Choose the scale by the question: log if the totals differ by orders of magnitude, or linear if you're checking whether a single repository is still adding stars, since a flat linear tail means few new stars while a bending log curve shows only slowing percentage growth.
3. Align by age: switch the x-axis to days since each repository's first star and compare only the first stretch of days, such as the first 90, because reading past the youngest repository's age compares unequal histories.

To run the steps, open the [compare page](https://gitdebt.com/compare), add `facebook/react`, `vercel/next.js` and `vitejs/vite`, then pick days since first star and log.

All three curves then start together at the left edge, and none is squashed along the bottom. The curve that is steeper over the first days gained stars faster in percentage terms. Check a linear view before you quote a gap, because the log axis hides how large each gain was in absolute stars.

[Chart any repository's star history](https://gitdebt.com/) to run the same steps on your own pair.

## What does a flattened star curve not tell you?

A flattened star curve shows that a repository is gaining stars more slowly, and it says nothing about whether anyone still maintains the code. [GitHub Docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can star repositories "to keep track of projects you find interesting," so a star records interest. It doesn't record upkeep.

On a log axis, a bend means the percentage growth rate fell. A repository can add stars every day and still flatten, because each new star is a smaller ratio of a larger total.

Stars are what the crowd did; commits are what the maintainers did. gitdebt keeps the two sources separate and never blends them into one score. Treat each reading as a directional signal for where to look next.

## Frequently asked questions

### Is the star history exact or sampled?

According to [gitdebt's methodology page](https://gitdebt.com/about), gitdebt reads GitHub's own star history as exact daily counts, net of unstars, back to the repository's creation. Older series built from historical data are re-read as gitdebt reaches them. Every chart names its source, coverage date and state.

### Does gitdebt flag fake stars on a log chart?

No. gitdebt does not flag stars as fake, real or suspicious, on any scale, does not score accounts, and stores star dates and day counts only, never stargazer profiles. The log chart only draws the curve.

### How many repositories fit on one chart?

Up to eight repositories fit on one set of axes on the [compare page](https://gitdebt.com/compare), by calendar date or days since first star.

## Check your star history log scale chart against commit activity

Look up the repositories you care about at [gitdebt](https://gitdebt.com/), switch the chart to log scale and equal-start growth, and set one date window for all of them. Then open the commit trend and maintenance readings beside the curve and read them side by side, keeping the two sources apart.

Stars say a repository is popular; its commits say whether it is alive. [Chart any repository's star history](https://gitdebt.com/) and check both.

## Sources

[Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [About gitdebt](https://gitdebt.com/about) · [Compare GitHub star history](https://gitdebt.com/compare)

Facts checked on 16 December 2026 against 3 sources.
