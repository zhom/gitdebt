---
description: How to add star history to README.md? Paste a gitdebt chart image URL with your OWNER/REPO and link it to your report. Get light and dark snippets and fixes.
faq:
  - answer: "You can compare several repositories on gitdebt's star history compare page and link to that view from your README. Open the page, enter each owner/repo slug, and view their histories together. Then add a text link to the comparison below your own chart so readers can click through to it."
    question: Can one README chart compare several repositories?
  - answer: "Plot calendar dates to show when growth happened, or days since first star to suit projects of different ages. The days-since-first-star view hides which events coincided. A log scale is another option: it shows growth ratios, but it can make large absolute gaps between projects look small."
    question: Should you plot dates or days since first star?
  - answer: You can animate the star chart by using the public chart.gif image URL, which gives you a GIF drawn from real star history. Wrap that GIF image in a link to your report, so readers who click the animated chart can reach the report.
    question: Can the star chart be animated?
publishDate: "2026-12-31"
tags:
  - github
  - readme
  - star history
  - markdown
  - github actions
title: How to add star history to a GitHub README that stays updated
---

**How to add star history to README.md: insert an image with the URL `https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg` and wrap it in a link to your report at `https://gitdebt.com/OWNER/REPO`. Replace `OWNER/REPO` with your repository slug, and [gitdebt draws the chart](https://gitdebt.com/guides/add-star-history-chart-to-readme) from GitHub's own star history.**

Maintainers who want visitors to see a repository's growth need a chart that keeps updating after the README is committed. gitdebt redraws the hosted chart, and you don't have to edit the snippet again.

> **Key Takeaways**
> - A README chart has to be an image, because [GitHub Flavored Markdown](https://github.github.com/gfm/) filters out `<iframe>` tags.
> - A [`<picture>` element with `prefers-color-scheme`](https://gitdebt.com/guides/add-star-history-chart-to-readme) lets you serve light and dark charts.
> - A placeholder is expected on a repository gitdebt has not analyzed yet, so leave the snippet alone.
> - If you [generate the SVG yourself](https://templatesgrokbot.com/blog/add-a-self-hosted-star-history-chart-to-your-github-readme), the script and scheduled workflow are yours to maintain.

## How to add star history to README.md with a snippet

Add the chart by pasting one of two snippets into `README.md`, replacing `OWNER/REPO` with your repository's slug, and committing the file.

Plain Markdown:

```text
[![Star history](https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

Light and dark:

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <img src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light" alt="Star history of OWNER/REPO">
  </picture>
</a>
```

[gitdebt's README guide](https://gitdebt.com/guides/add-star-history-chart-to-readme) lists two prerequisites: a public GitHub repository and permission to change its README. It defines the slug as "the owner/repo part of the repository URL."

1. Copy the slug from your repository's address. You should have two names joined by a slash.
2. Replace every `OWNER/REPO` in your chosen snippet, including the one in the alt text of the light and dark version.
3. Paste the snippet into `README.md`. Each URL in the editor should now hold your slug.
4. Preview the file, then commit it. A chart or a temporary placeholder should appear where you pasted the snippet.
5. Click the image. Your repository's report should open.

For `https://github.com/facebook/react`, the slug is `facebook/react`, and the link target becomes `https://gitdebt.com/facebook/react?ref=readme`. You can [chart any repository's star history](https://gitdebt.com/) before editing your file.

If the wrong theme shows up, use our [GitHub README picture element walkthrough](https://gitdebt.com/blog/github-readme-picture-element) to correct the markup.

Read the curve as a record of stars. It can't show whether anyone still maintains the project, and a count over time can't tell you if a star is fake. For the shapes it can show, see [how to read spikes and plateaus](https://gitdebt.com/blog/read-star-history-chart).

Other parameters and assets are listed on the [README badges and embeds page](https://gitdebt.com/badges).

## Why is the star history chart in your README missing or out of date?

A star history chart in a README can be missing or stale because gitdebt hasn't analyzed the repository yet, GitHub is showing a cached copy, or the setup is wrong.

Right after your commit, you might see a placeholder while gitdebt analyzes the repository for the first time.

After that, gitdebt re-reads the star series on a schedule. According to its [About page](https://gitdebt.com/about), "Every chart names its source, coverage date and state."

GitHub adds a cache of its own. It serves README images through Camo, a proxy that, [GitHub Docs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) explains, "generates an anonymous URL proxy for each file." A cached copy can therefore appear after the source chart changes.

Run the check that matches your symptom:

1. If the image is broken, open the image URL from your README source in a new tab. If it loads there, move the snippet outside any code block, then preview the file again.
2. If you see the wrong chart or no data, compare the slug in the snippet with your repository address. Check the image URLs and the report link separately.
3. If the repository is private, use a public one.
4. If the chart looks stale, read its coverage date, then open the image URL directly and compare the two dates.

When the direct URL shows a newer chart than your README, run `curl -X PURGE` on the image's `camo.githubusercontent.com` address. GitHub Docs says to use purging "very sparingly" because it forces every GitHub user to request the image again.

If the image still fails, work through our fixes for [GitHub star history not loading in a README](https://gitdebt.com/blog/github-star-history-not-loading).

## Hosted image URL or scheduled workflow: which should you use?

Use a hosted image URL if you want nothing to run, and a scheduled workflow if you want the chart file to live in your own repository.

For the self-generated route, you write a script that draws an SVG (a vector image file) and run it from a GitHub Actions workflow with an `on: schedule` trigger. For example, `cron: '17 3 * * *'` schedules a daily run at 03:17 UTC.

Give the job `contents: write` permission, have it commit the file to `assets/star-history.svg`, and add this line to `README.md`:

```text
![Star history](assets/star-history.svg)
```

The path works without a full URL because GitHub Docs says you can [define relative links and image paths](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) to files in your repository. Before writing the script, check [what changed in the GitHub star history API](https://gitdebt.com/blog/github-star-history-api).

The schedule is approximate. GitHub Docs says [scheduled events can be delayed](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows) during periods of high load, including the start of every hour, and some queued jobs may be dropped.

 According to the same GitHub documentation, in a public repository, scheduled workflows are automatically disabled when no repository activity has occurred in 60 days.

GitHub's REST API docs set the [rate limit for `GITHUB_TOKEN`](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api), the built-in workflow credential, at 1,000 requests per hour per repository. GitHub Enterprise Cloud resources get a higher limit.

| | Hosted image URL | Scheduled workflow |
| --- | --- | --- |
| Best for | The least upkeep | Control over the chart file |
| Who draws the chart | A third-party service | Your own script |
| What you maintain | The README snippet | The script, the workflow and the snippet |
| What can break it | The service goes down or changes its URLs | Runs are delayed, dropped or disabled |

## Frequently asked questions

### Can one README chart compare several repositories?

You can compare repositories on gitdebt's [star history compare page](https://gitdebt.com/compare) and link to the result from your README. Enter each owner/repo slug to view the histories together, then add a text link to that comparison under your own chart.

### Should you plot dates or days since first star?

Plot calendar dates to show when growth happened, and days since first star to compare projects of different ages. The second view hides which events coincided. A [log scale shows growth ratios](https://gitdebt.com/blog/star-history-log-scale) and can make large absolute gaps look small.

### Can the star chart be animated?

Yes. Use the public [chart.gif image URL](https://gitdebt.com/blog/github-star-chart-animated-gif), wrapped in a link to your report, for a GIF drawn from real star history.

## Add the chart to your README and check it renders

To add star history to your README, start with your own `owner/repo` slug and [preview your star history chart](https://gitdebt.com/), then commit the light and dark snippet with that slug in it.

Open the README on GitHub and view it once in a light theme and once in a dark theme. Click the chart in each view to confirm it opens your report.

If you add a commit-based embed, such as a commit calendar or an actively maintained badge, keep it apart from the star chart. Its data comes from commits, so treat its view of maintenance as a directional signal.

## Sources

[Add a star history chart to a GitHub README · gitdebt](https://gitdebt.com/guides/add-star-history-chart-to-readme) · [GitHub Flavored Markdown Spec](https://github.github.com/gfm/) · [Add a self-hosted star history chart to your GitHub README](https://templatesgrokbot.com/blog/add-a-self-hosted-star-history-chart-to-your-github-readme) · [gitdebt About page](https://gitdebt.com/about) · [GitHub Docs: About anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) · [About the repository README file - GitHub Docs](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) · [Events that trigger workflows - GitHub Docs](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows) · [Rate limits for the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api). Every other source is linked where the article cites it.

Facts checked on 28 December 2026 against 10 sources.
