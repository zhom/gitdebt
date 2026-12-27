---
description: How do you read a star history log scale chart? Equal steps mean equal ratios, so a straight line is steady percentage growth. Learn when to switch to linear.
faq:
  - answer: "It is exact. gitdebt reads GitHub's own star history as exact daily counts, net of unstars, back to the repository's creation. Older series built from historical data are re-read as gitdebt reaches them. Every chart names its source, coverage date and state."
    question: Is the star history exact or sampled?
  - answer: "No. gitdebt does not flag stars as fake, real or suspicious, on any scale. The log chart only draws the curve."
    question: Does gitdebt flag fake stars on a log chart?
  - answer: "Up to eight. gitdebt's compare page places them on one set of axes, by calendar date or by days since first star."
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

A star history log scale chart plots equal vertical steps as equal ratios, so a straight line means steady percentage growth. Use log to compare very different sizes and linear to check whether one is still adding stars.

Overlay `facebook/react` and `vitejs/vite` on one linear chart and the newer repository sits flat along the bottom. A log axis lifts it into view.

> **Key Takeaways**
> - Every doubling takes the same height on a log axis, so late gains of thousands of stars can look flat.
> - A log axis can't show zero, so the curve starts at a repository's first star.
> - Compare repositories over one date window, and only up to the youngest repository's age.
> - Read a flattened curve beside the commit trend.

## How do you read a star history log scale chart?

Each equal step up means the star count multiplied by the same factor. The slope shows percentage growth only, so read absolute star counts from the data.

A steeper line means a larger monthly percentage.

The logarithm of zero is undefined, so the axis has no height for zero stars.

If a repository climbs from 1,000 to 10,000 stars in one year and from 10,000 to 100,000 the next, both years cover the same vertical distance, because each is a tenfold ratio. The first year added 9,000 stars and the second added 90,000.

The guide to [reading spikes, plateaus and log scale](https://gitdebt.com/blog/read-star-history-chart) covers the other shapes a star curve takes.

## How do you compare repositories of different sizes and ages fairly?

Choose one date window, one scale for your question, and one shared starting point.

1. Fix one date window: set the same from and to dates for every repository.
2. Choose the scale by the question: log if the totals differ by orders of magnitude, or linear if you're checking whether a single repository is still adding stars. A flat linear tail means few new stars, while a bending log curve shows only a lower percentage growth rate.
3. Align by age: switch the x-axis to days since each repository's first star and compare only the first stretch of days, such as the first 90. Past the youngest repository's age, the histories are unequal.

To run the steps, open the [compare page](https://gitdebt.com/compare), add `facebook/react`, `vercel/next.js` and `vitejs/vite`, then pick days since first star and log.

All three curves then start together at the left edge. The curve that is steeper over the first days gained stars faster in percentage terms. Check a linear view before you quote a gap.

## What does a flattened star curve not tell you?

A flattened curve doesn't tell you whether anyone still maintains the code. [GitHub Docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can star repositories "to keep track of projects you find interesting."

On a log axis, a bend means the percentage growth rate fell. A repository can add stars every day and still flatten, because each new star is a smaller ratio of a larger total.

Stars are what the crowd did. Commits are what the maintainers did. gitdebt keeps the two sources separate and never blends them into one score.

## Frequently asked questions

### Is the star history exact or sampled?

According to [gitdebt's methodology page](https://gitdebt.com/about), gitdebt reads GitHub's own star history as exact daily counts, net of unstars, back to the repository's creation. Older series built from historical data are re-read as gitdebt reaches them. Every chart names its source, coverage date and state.

### Does gitdebt flag fake stars on a log chart?

No. gitdebt does not flag stars as fake, real or suspicious, on any scale, does not score accounts, and stores star dates and day counts only, never stargazer profiles. The log chart only draws the curve.

### How many repositories fit on one chart?

Up to eight fit on one set of axes on the [compare page](https://gitdebt.com/compare), by calendar date or days since first star.

## Check your star history log scale chart against commit activity

Look up the repositories you care about at [gitdebt](https://gitdebt.com/), switch the chart to log scale and equal-start growth, and set one date window for all of them. Then open the commit trend and maintenance readings beside the curve.

[Chart any repository's star history](https://gitdebt.com/).

## Sources

[Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [About gitdebt](https://gitdebt.com/about) · [Compare GitHub star history](https://gitdebt.com/compare)

Facts checked on 16 December 2026 against 3 sources.
