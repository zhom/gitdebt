---
description: Why did my GitHub stars drop? A user removing a star is the documented cause. Learn to date the dip in your star history and what to send GitHub Support.
faq:
  - answer: "A repository's star total falls when a user unstars it, an action GitHub Docs describe. One maintainer's forum post notes that users can remove their stars at any time. If the cause stays unclear, send GitHub Support the repository and the dates."
    question: Do GitHub stars go down when someone unstars?
  - answer: "You cannot see by name who unstarred a repository. GitHub Docs describe viewing current stargazers, which are the users who still star it. gitdebt's star series is net of unstars and stores no profiles, so a dip in its data shows as a count."
    question: Can I see who unstarred my repository?
  - answer: A drop on one repository cannot be traced to fake stars from outside GitHub, so the dip by itself does not show that someone bought them. gitdebt does not flag stars as fake, real or suspicious, as its about page states.
    question: Does a drop mean someone bought fake stars?
publishDate: "2026-12-25"
tags:
  - github stars
  - star history
  - unstar
  - github support
  - open source maintenance
title: Why did my GitHub stars drop, and how do I date the dip?
updatedDate: "2026-12-26"
---

**Why did my GitHub stars drop? A star total falls when someone [removes their star](https://github.com/orgs/community/discussions/214362), which users can do at any time. Date the dip first, using your star history by day, and compare it with your commit log. If the cause stays unclear, ask GitHub Support with those dates in hand.**

It's for maintainers asking why did my GitHub stars drop, when the count's lower than last week and nothing in the commits, issues or README explains it.

After reading, you'll be able to sort the possible causes by the evidence behind each, date the dip to a narrow window, and file a Support request that gives GitHub something specific to check. The only inputs are the public star history and the commit log.

> **Key Takeaways**
> - A release or maintenance gap near the dip is a directional signal, not proof of cause.
> - A dated README chart keeps the dip visible.

## What causes GitHub stars to drop, and which causes are documented?

GitHub stars drop most plainly when a user removes their star, an action the GitHub Docs describe. The other causes come from forum replies or from changes you can check in your own settings.

1. A user unstars (documented). To check, read the dip as a net daily change in your gitdebt report.
2. A deleted account (reported in forum replies). Replies in [community discussion #214362](https://github.com/orgs/community/discussions/214362) raise this cause. To check, date the dip, then put that date in a GitHub Support request.
3. A suspended or spam account (reported in forum replies). Use the same dated window in your Support request.
4. A visibility, transfer or ownership change. Open your own repository's settings and history and see whether any such change falls near the date of the dip.

Discussion #214362 is the case to read. On Nov 30, 2026, a maintainer wrote that the star count of `sblantipodi/firefly_luciferin` "keeps decreasing periodically", while granting that users can remove their stars at any time.

Replies in community discussion #214362 name deleted accounts, suspended or spam accounts, and unstars, and advise contacting Support. Treat those replies as reports from other users.

## Why did my GitHub stars drop once, or do they keep dropping?

A one-off drop and a continuing decline look different on the dated star series of a gitdebt report, and the commit history helps explain either one.

1. Open the report. Go to `gitdebt.com/owner/repo`, such as `gitdebt.com/vitejs/vite`, or enter the slug on the [report page](https://gitdebt.com/report).
2. Narrow the date window. Set the inclusive from and to dates a few weeks either side of the dip, because a window covering years hides a small dip.
3. Switch the alignment. Calendar dates show when the dip happened, and days since first star shows the repository's age. Overlay a peer such as `facebook/react` in [compare](https://gitdebt.com/compare) only on days since first star, because a young and an old repository share no calendar.
4. Read net daily counts. Days below zero are net loss. Days at zero or above are net gain.

Three shapes are worth telling apart:

- A sharp rise, then net-negative days within weeks, then a level line. That's a one-off reversion after a spike.
- Net-negative days spread across many weeks. That's a continuing decline.
- A cumulative curve that flattens while daily counts stay at or above zero. Growth slowed, and nothing was removed. [One Hacker News commenter](https://news.ycombinator.com/item?id=49499007) asked, "Did you consider that star growth stalling could mean product maturity?"

Then open the commit history as a separate source. Stars record what the crowd did, and commits record what the maintainers did.

Check whether a release, a README change or a maintenance gap lines up with the dip. For the method, see [how to read stars and commits together](https://gitdebt.com/blog/github-compare-stars-commits).

To run the steps on your own repository, [chart any repository's star history](https://gitdebt.com/).

## What can you send GitHub Support when the cause stays unclear?

When the cause stays unclear, send GitHub Support one dated packet of evidence, then keep a public record of the dip in your README.

1. Write down the evidence. List the repository slug (`OWNER/REPO`), the dip window with start and end dates, the star history source and the date you read it, and what you ruled out: visibility, transfer or ownership changes.
2. Add the usernames of accounts that say they still starred. Only GitHub can say which accounts left or why.
3. Date every screenshot. A screenshot with no read date can't be matched to the series later, because the series moves as new stars arrive.
4. Contact GitHub Support. Send the whole list in one message, so nobody has to ask for it again.
5. Put a [star-history chart](https://gitdebt.com/blog/read-star-history-chart) in your README. Paste this snippet, swapping in your slug.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <img src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg" alt="Star history for OWNER/REPO">
</a>
```

Once committed, the chart shows the dip on its dates to anyone who opens the README.

## Frequently asked questions

### Do GitHub stars go down when someone unstars?

Yes. If the cause stays unclear, send GitHub Support the repository and the dates.

### Can I see who unstarred my repository?

Not by name. GitHub Docs describe viewing current stargazers, not the accounts that left, so a dip in star history shows only as a count.

### Does a drop mean someone bought fake stars?

A drop on one repository can't be traced to fake stars from outside GitHub. gitdebt does not flag stars as fake, real or suspicious, as its [about page](https://gitdebt.com/about) states.

## Chart the dip on your repository's star history

Open your repository's star history on gitdebt, set the window to the weeks around the drop, and keep that dated chart in your README. If you're still asking why did my GitHub stars drop after checking the commit log and your settings, send the dated evidence to GitHub Support, since only GitHub can say which accounts left.

[Chart your repository's star history on gitdebt](https://gitdebt.com/).

## Sources

[One of my repositories is loosing stars. - GitHub](https://github.com/orgs/community/discussions/214362) · [Keeping an open source project going when GitHub stars slow…](https://news.ycombinator.com/item?id=49499007) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/articles/managing-your-stars) · [About gitdebt](https://gitdebt.com/about)

Facts checked on 22 December 2026 against 4 sources.
