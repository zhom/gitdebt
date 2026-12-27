---
description: Need a free GitHub star chart maker? gitdebt draws your star history from one image URL in your README, with no token or app. Copy the snippet and start.
faq:
  - answer: "Yes. gitdebt is free and MIT-licensed, and needs no token, sign-in, GitHub App or workflow. Paste one picture snippet with your owner/repo into the README."
    question: Is there a free GitHub star chart maker that needs no token?
  - answer: "Use a picture element with two sources: one image URL ending in theme=dark for dark viewers and one ending in theme=light for light viewers. The README snippets page has the full block to copy."
    question: How do I show a dark mode star chart in my README?
  - answer: "Nobody has analyzed that repository yet, so the image URL returns a placeholder while the work is queued. The real chart replaces it at the same URL. Reload the page after a short wait."
    question: Why is my new chart a placeholder?
  - answer: "Only as a net change: a dip means more stars were removed than added that day. gitdebt keeps star dates and day counts only, so it can't tell you who removed a star."
    question: Does the star chart show unstars?
publishDate: "2026-11-21"
tags:
  - github stars
  - star history
  - readme
  - repository comparison
  - open source
  - gitdebt
title: "Free GitHub star chart maker: Add one image URL to your README"
updatedDate: "2026-12-17"
---

gitdebt is a free github star chart maker for public repositories: put one image URL, `https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg`, in your README and it draws the star history. Swap OWNER/REPO for your repository, or copy the ready-made [README snippet](https://gitdebt.com/badges).

Other makers need setup first: [some tools](https://starhistory.io/) have you install a GitHub App, and [others run a scheduled workflow](https://skillsclaude.org/skills/star-history-chart) on a repository token.

> **Key Takeaways**
> - One [README snippet](https://gitdebt.com/badges) carries a light and a dark drawing.
> - Stars show what the crowd did. Commit history shows what maintainers did.

## What is a free GitHub star chart maker and what does it chart?

A star chart maker turns a public repository's star history into a [star-history chart](https://gitdebt.com/blog/read-star-history-chart), a line of cumulative stars over time, so a launch week, a steady climb or a plateau becomes visible. gitdebt charts public repositories only.

![Illustration for What is a free GitHub star chart maker and what does it chart?](https://api.birchseek.com/m/96rhkGBh3BHw_Wv_faYxwP6tK1T4pB25.webp)

Stars are bookmarks. [GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can "star repositories and topics to keep track of projects you find interesting and discover related content in your news feed." The number on a repository page is a single total for today, with no dates.

## How do you add a free GitHub star chart to your README?

To add a [GitHub star chart to your README](https://gitdebt.com/blog/github-stars-chart-readme), paste one HTML snippet that points at a plain image URL, with `OWNER/REPO` swapped for your repository.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <img alt="Star history chart" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
  </picture>
</a>
```

1. Copy the snippet, or take it from the [README snippets on the badges page](https://gitdebt.com/badges).
2. Replace `OWNER/REPO` in all three places: the link, the dark `srcset` and the light `src`.
3. Keep the `?ref=readme` link around the image. It sends a reader who clicks the chart to the full report.
4. Paste the block into `README.md` and commit it. Open the rendered README and switch GitHub between light and dark appearance to confirm each drawing loads.

For `vitejs/vite`, the dark source is `https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=dark` and the light fallback is `https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=light`. The link target becomes `https://gitdebt.com/vitejs/vite?ref=readme`.

### Why it works with no setup

The README holds only an image URL, so it needs no JavaScript, build step, GitHub App or write access to your repository.

GitHub's page on [anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) says it uses the open-source project Camo, which "generates an anonymous URL proxy for each file". Your chart reaches readers through that proxy.

The docs also describe purging Camo's cache, noting that it "forces every GitHub user to re-request the image". An updated chart appears when the proxy refreshes its cached copy.

SVG is static by default, and `animate=1` opts an SVG into motion. The same URL pattern serves other assets: swap `chart.svg` for `chart.gif`, `card.svg` or `badge.svg`.

### What a repository nobody has analyzed shows

If nobody has analyzed the repository yet, the image URL renders a placeholder and queues the work. The real chart replaces the placeholder at the same URL.

## Where does a free GitHub star chart maker get its data, and what are the limits?

The data comes from GitHub's own star history for a public repository.

The GitHub Docs page for the REST API's [Starring endpoints](https://docs.github.com/en/rest/activity/starring) describes the list-stargazers endpoint as one that lists the people who have starred the repository. The same page documents a custom media type, `application/vnd.github.star+json`, which includes a timestamp of when the star was created.

Older series built from GitHub's stargazer list or historical data are re-read from GitHub's star history as gitdebt reaches them.

The series has three limits:

- Net of unstars: a dip means more stars were removed than added that day. The series can't say who unstarred, because gitdebt keeps only day counts.
- Coverage date: the line is current only to the date it was last read. A flat tail on a busy repository may only mean a stale read.
- Scheduled reads: the newest days land after the day itself.

Every chart names its source, its coverage date and its state. When a curve looks wrong, check the coverage date first.

## How do you use a free GitHub star chart maker for any repository or several at once?

Enter an `owner/repo` at gitdebt.com/report for one chart, or use the compare page to put several on one set of axes.

1. Open the report form. Go to https://gitdebt.com/report and type the slug in `owner/repo` form, for example `vitejs/vite`.
2. Read the report. Your chart lives at `gitdebt.com/owner/repo`. If nobody has analyzed the repository yet, you'll see a placeholder first. The real chart replaces it at the same URL once the work finishes, so reload that address later.
3. Open the comparison page. On [gitdebt compare](https://gitdebt.com/compare), add repositories one by one, up to eight.
4. Pick the axes. Calendar date lines repositories up by when growth happened. Days since first star lines them up by age, the fairer view when one project launched years after another.
5. Try a head-to-head page for two repositories. The URL pattern is `https://gitdebt.com/vs/owner1/repo1/owner2/repo2`.
6. Check the numbers yourself. Open `https://api.gitdebt.com/api/repos/owner/repo/stars.json` and compare the series with what the chart draws.

On a log axis, a straight rising line means steady percentage growth. It doesn't mean steady star gains.

### Example: equal-start growth

On the compare page, switch several repositories to equal-start growth. Every line now begins at its own first star, so you can compare the first 90 days of each repository. Switch the scale to log if one line sits far above the rest and flattens the others.

## How do you read a free GitHub star chart maker's output without over-reading it?

Choose the axis, the scale and the window, in that order, and only then read the shape of the line.

1. Pick the axis. Calendar date answers "what happened when", so use it to line a jump up with a release or a launch post. Days since first star aligns repositories of different ages.
2. Pick the scale. Linear scale shows absolute gaps and hides early growth, so use it to ask who is ahead. Log scale makes small and large repositories comparable, so use it to ask who is growing faster.
3. Pick the window. Set an inclusive from/to date range to isolate a launch or a release. If the window starts the day after a spike, it cuts out the event you meant to study.
4. Read the shape. A spike shows that many stars arrived in a short window.

 The chart can't say why (a launch post, a trending list, a link from elsewhere) or whether those users stayed engaged. A plateau shows only that stars arrive slowly. Usage or maintenance may continue.

To try it, open the compare page and add `vercel/next.js` and `vitejs/vite`. Switch the axis to days since first star and the scale to log, then set the window to the first 90 days.

The steeper slope is the repository that gathered stars faster in its opening weeks. Switch to calendar date and the same two lines separate by age.

Stars measure attention, so pair each reading with package downloads or commit history before you draw a conclusion about a repository.

## Can a free GitHub star chart maker tell you whether stars are fake?

No. A star chart counts stars by date and says nothing about who gave them. gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts.

A research paper on arXiv, ["4.5 Million (Suspected) Fake Stars in GitHub: A Growing Spiral of Popularity Contests, Scams, and Malware"](https://arxiv.org/abs/2412.13459), studies fake stars by judging the accounts behind each one. It calls its findings suspected, not confirmed.

A sharp spike can come from a launch post or a release, and the line alone can't separate those causes from any other. For a dependency decision, check the commit history next.

## Is a repository with many stars still maintained?

The star count can't tell you. A popular repository can go quiet in its commits while its star line keeps climbing.

gitdebt reads stars and commits separately and never blends them. Beside the star history, each report shows [four health readings from the commit history](https://gitdebt.com/):

- Maintenance: how steadily commits land.
- Ownership: how few contributors write half the commits.
- Repair load: the share of changes labelled as fixes.
- Debt markers: how TODO and FIXME comments move over time.

The readings are computed from a [shallow git clone analyzed server-side](https://gitdebt.com/about). They are directional signals. Ownership concentration shows where knowledge has pooled in a codebase and does not judge any person.

To check a repository, open the [angular/angular report](https://gitdebt.com/angular/angular) and follow this order:

1. Read the star history first, as a record of popularity.
2. Read the maintenance reading, then the commit trend.
3. Ask whether stars and commits move together or diverge.

## Frequently asked questions

### Is there a free GitHub star chart maker that needs no token?

Yes. gitdebt needs no sign-in, token or workflow. You paste one picture snippet with your owner/repo into the README.

### How do I show a dark mode star chart in my README?

Use a `picture` element with two sources: one image URL ending in `theme=dark` for dark viewers and one ending in `theme=light` for light viewers. The [README snippets page](https://gitdebt.com/badges) has the full block to copy.

### Why is my new chart a placeholder?

Nobody has analyzed that repository yet, so the image URL returns a placeholder while the work is queued. The real chart replaces it at the same URL. Reload the page after a short wait.

### Does the star chart show unstars?

Only as a net change: a dip means more stars were removed than added that day. The chart can't say who unstarred.

## What should you do next?

- Today: paste the [README snippet](https://gitdebt.com/badges) into your README and swap `OWNER/REPO` for your repository.
- This week: put your repository next to two or three alternatives on the [compare page](https://gitdebt.com/compare) and switch the axis to days since first star.
- At your next dependency review: read stars beside the maintenance reading, since the two can disagree.

To chart a repository now, enter its `owner/repo` on the [report page](https://gitdebt.com/report).

## Sources

[starhistory.io — Professional GitHub Star Charts](https://starhistory.io/) · [Generate Self-Hosted Star History Charts | SkillsClaude](https://skillsclaude.org/skills/star-history-chart) · [README badges, star-history charts and embeds](https://gitdebt.com/badges) · [gitdebt: GitHub star history and repository health](https://gitdebt.com/) · [Saving repositories with stars](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [About anonymized URLs - GitHub Docs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) · [REST API endpoints for starring](https://docs.github.com/en/rest/activity/starring) · [gitdebt methodology](https://gitdebt.com/about). Every other source is linked where the article cites it.
