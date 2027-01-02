---
description: Star history chart hard to read? Read slope (stars per day), not total. Spikes, steps, plateaus signal events; log scale compares size. Learn to vet repos.
faq:
  - answer: Read the slope, stars gained divided by days. Steep segments are bursts of attention, such as a launch or a front-page post. Flat segments mean few new stars arrived. Use log scale to compare sizes, and check commits for health.
    question: How do I read a star history chart?
  - answer: A sudden spike usually follows a dated event, such as a launch, a post, or a mention by a larger account. The chart shows only when the stars arrived. Match the date to your announcements and traffic referrers to find the cause.
    question: Why does my star history chart have a sudden spike?
  - answer: No. It shows only that few new stars arrived. A stable library can be quiet and still be maintained. Open the commit trend and release dates to tell a finished project from an abandoned one.
    question: Does a flat star history chart mean a project is dead?
  - answer: Use log scale to compare growth rates, or to put a mature and a young repository on one chart. Use linear scale for absolute counts. On log scale, equal vertical steps mean equal percentage growth.
    question: Should I use log scale or linear scale?
  - answer: "Only as a hint. A very steep jump on a young repository deserves a second look, but the curve can't show who starred or why. gitdebt doesn't flag stars as fake, real or suspicious, and it doesn't score accounts."
    question: Can a star history chart show fake stars?
publishDate: "2026-10-15"
tags:
  - star-history
  - github-stars
  - repo-maintenance
  - log-scale
  - spikes
  - plateaus
title: "How to read a star history chart: spikes, plateaus and log scale"
updatedDate: "2027-01-02"
---

Read a star history chart by its slope, the stars gained per day. A spike is a burst of attention, a step is a dated event, a plateau means few new stars, and a straight line is a constant rate. Use log scale to [compare repositories of different size](https://gitdebt.com/blog/compare-two-github-repos), and check commits, because stars record popularity and commits record maintenance.

> **Key Takeaways**
> - A finished project and an abandoned one draw the same flat curve. Only commits and releases separate them.
> - A near-vertical jump on a young repository is a reason to check releases and commits.
> - On a log axis, parallel lines mean equal proportional growth. Confirm any claimed lead on the linear view.
> - Align by days since first star to compare launches, and by calendar date to compare the same market period.

## What does a star history chart actually plot?

A star history chart plots a repository's cumulative star count over time, so the slope of the line is stars gained per day. The line says nothing about commits.

![Image generated](https://api.birchseek.com/m/ar0Pti4hPVjmSZrp-r9U4UJUGHvrHOSA.webp)

A star is a bookmark and a thank-you, and measures neither use nor quality. [GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says "Starring makes it easy to find a repository or topic again later" and that "Starring a repository also shows appreciation to the repository maintainer for their work."

gitdebt reads its series from GitHub's own star history. Its [methodology page](https://gitdebt.com/about) describes exact daily counts, net of unstars, back to the repository's creation, re-read on a schedule.

Older series built from historical data are re-read from GitHub's star history as gitdebt reaches them. Every chart names its source and coverage date, so check both before you read a stretch of the curve.

### Read one repository twice

Read the curve in the `facebook/react` report as a total, then as a slope.

1. As a total. Look at the height of the line at the right edge. It shows how many stars the repository has collected, but not when.
2. As a slope. Pick one steep stretch and one flat stretch. Divide each stretch's rise by its number of days.

With made-up figures, a stretch that climbs 600 stars over 30 days gains 20 stars a day. A flat stretch that adds 30 stars over the same 30 days gains 1 a day.

## What do spikes, steps and plateaus on a star history chart mean?

Each shape points to a kind of event, but the curve alone can't confirm which one. Check the dated record beside it.

1. Launch spike and decay. The line climbs sharply for a few days, then bends back toward a gentler slope. Possible causes include a Hacker News or Reddit front-page post, a newsletter mention, [GitHub Trending](https://gitdebt.com/blog/github-trending) or a Product Hunt launch.

Find the spike's date, search for posts from that week, and treat the slope after the decay as the project's baseline rate.

2. Step change. A near-vertical jump is followed by a return to roughly the old slope. A release, a viral post or a listing on a popular index can draw that shape.

Match the date of the jump to the repository's releases page and to dated posts that link to it.

3. Long plateau. The line runs nearly flat for months. Open the commit trend and the maintenance reading before you decide anything.

4. Steady linear versus accelerating growth. On linear axes, a straight line means a roughly constant number of new stars per day. A steepening curve means the daily rate is rising.

To put a number on the change, compare the average daily gain over the last 90 days with the 90 days before.

5. Very steep jump on a young repository. A young repository has little history to set a jump against, so a near-vertical start deserves a second look. Check whether releases, issues, contributors and commits match the attention. The curve shows nothing about who starred.

### Two cautions when comparing repositories

Star velocity is spike-sensitive. The [gitdebt star velocity leaderboard](https://gitdebt.com/leaderboard) ranks repositories by weekly pace, so a high position can come from a single spike. Open the repository's curve to see whether the gain is one step or a steady rate.

Curves can also dip, because the series is [net of unstars](https://gitdebt.com/about). A dip means that period's net count fell.

## When should you switch a star history chart to log scale?

Switch a star history chart to log scale when your question is about proportional growth, or when a mature repository and a young one share the same axes. Stay on linear scale when the question is about absolute numbers. Switching changes only the axis.

The decision takes about two minutes:

1. Write down the question first. "How many more stars per day is it gaining?" needs linear, because vertical distance equals stars. "How fast is it growing in proportion to its size?" needs log.
2. Check the smaller lines in an overlay. If the largest repository (say `facebook/react` against a project one year old) presses every other line flat against the bottom, switch to log.
3. Re-read each pattern. Spikes compress, so a launch spike that dominated the linear view shrinks to a modest bend. A plateau on a mature repository looks flatter still, because a few hundred stars barely move a large total. Early growth looks steeper: 100 to 1,000 stars is the same multiple, 10x, as 10,000 to 100,000.
4. Read vertical distance as a multiple. On a log axis, equal vertical distance means the same multiple. Parallel lines can still hide a difference of thousands of stars a day.
5. Switch back before you state a gap. Log scale makes small early gains look large and flattens big absolute gaps. A repository that looks close behind its rival on log scale can still trail by tens of thousands of stars.

## How do you compare several repositories on one curve fairly?

Overlay them on one set of axes, choose the alignment that matches your question, and rebase the chart to a date window. It takes about five minutes on the [gitdebt compare page](https://gitdebt.com/compare).

1. Add the repositories. Enter the `owner/repo` slugs. The compare page overlays up to eight on one set of axes, with a legend entry for each.
2. Pick the alignment. Calendar date answers "what did each project do in the same market period?" Days since first star answers "how did each grow from launch?" Calendar alignment puts a mature project's current curve beside a new project's launch, two different life stages, so use days since first star for that pairing.
3. Set the scale. If the repositories differ by orders of magnitude, switch to log scale. Stay on linear when you want absolute gaps.
4. Set a date window. Enter a from date and a to date. gitdebt's date windows are inclusive at both ends, according to its [source repository on GitHub](https://github.com/zhom/gitdebt). Rebasing to zero starts each line at zero on the from date, so you compare gains inside the window. Without it, end heights mislead, because the lines don't start together.
5. Read slopes, then check commits. Compare steepness. A steep line says only that attention arrived, so open each report's commit trend before you decide.

For example, open the [frontend frameworks field](https://gitdebt.com/compare/frontend-frameworks), which includes `facebook/react` and `angular/angular`. On calendar date, the older repositories look like long, gentle climbs.

Switch the alignment to days since first star and every line starts at the same origin. Then narrow the window to the first 90 days.

The chart now compares launches and shows which repository gained stars fastest right after release. It doesn't say why one took off, so read the dated events beside each curve.

You can replace the field with your own eight repositories. To put one of these charts in a README, use the [README badges and star history embeds](https://gitdebt.com/badges).

## What can stars not tell you without the commit history?

A star records what the crowd did and a commit records what the maintainers did. gitdebt treats them as two independent sources and never blends them into one score.

Stars can also be inflated. A [2024 arXiv paper](https://arxiv.org/abs/2412.13459) by Hao He and co-authors, titled "4.5 Million (Suspected) Fake Stars in GitHub: A Growing Spiral of Popularity Contests, Scams, and Malware", studies suspected fake stars at scale.

Detection of this kind is an estimate and proves nothing about any one repository.

According to [gitdebt's methodology](https://gitdebt.com/about), gitdebt does not flag stars as fake, real or suspicious, and it doesn't score accounts. It stores star dates and day counts only, never stargazer profiles.

Three readings come from the commit history:

- Maintenance: the direction of recent commits.
- Ownership: how few contributors write half the commits. It shows where knowledge has pooled in a codebase and does not judge any person.
- Repair load: the fix-labelled share of changes.

These signals are directional and can disagree with stars. A popular repository can have few recent commits, and one with a flat star curve can be actively maintained.

The [apache/airflow report](https://gitdebt.com/apache/airflow) shows both on one page: the star curve next to the maintenance cadence, ownership concentration and fix-labelled change charts.

Three other counts add context:

- Forks: copies of the repository that people took to build on or change.
- Contributors: the people whose commits actually landed.
- Release cadence: how often tagged versions ship.

A small, finished library can have a flat curve and few releases and still be fine to depend on.

## Frequently asked questions

### How do I read a star history chart?

Measure the slope of a stretch, stars gained divided by days. Steep segments are bursts of attention, such as a launch or a front-page post, and flat segments mean few new stars. Check the commit history for maintenance.

### Why does my star history chart have a sudden spike?

A spike usually follows a dated event, such as a launch, a post, or a mention by a larger account. The chart shows only when the stars arrived. Match the date to your announcements and traffic referrers.

### Does a flat star history chart mean a project is dead?

No. It shows only that few new stars arrived. A stable library can be quiet and still be maintained. Open the commit trend and release dates to tell a finished project from an abandoned one.

### Should I use log scale or linear scale?

Use log scale to compare growth rates or to put a mature and a young repository on one chart, and linear scale for absolute counts. On log scale, equal vertical steps mean equal percentage growth.

### Can a star history chart show fake stars?

Only as a hint, because the curve can't show who starred or why. A very steep jump on a young repository deserves a second look. gitdebt doesn't flag stars as fake, real or suspicious, and it doesn't score accounts.

## Next steps: read the curve, then check the commits

Today: [analyze a repository](https://gitdebt.com/report) and find the steepest and flattest stretch of its star history chart. Name the pattern, note the dates, then check what happened around them.

This week: overlay that repository with two or three comparable ones, aligned by days since first star.

Ongoing: before you judge a dependency, read the commit-based health readings beside the curve: maintenance, ownership, repair load and debt markers.

Look up any public repository at [gitdebt.com](https://gitdebt.com/). It's free and MIT-licensed, and no sign-in is needed. To put your own chart in a README, copy a light and dark pair from the [README star history snippets page](https://gitdebt.com/badges).

## Sources

[Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [Compare GitHub star history](https://gitdebt.com/compare) · [zhom/gitdebt](https://gitdebt.com/badges) · [4.5 Million (Suspected) Fake Stars in GitHub: A Growing…](https://arxiv.org/abs/2412.13459) · [apache/airflow report](https://gitdebt.com/apache/airflow)
