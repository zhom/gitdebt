---
description: "Star history vs GitHub Insights: which to use? Stars show popularity, Insights show commits and traffic. Learn to match five questions to the right source."
faq:
  - answer: gitdebt does not tell you whether stars are fake. It reads star dates and day counts, never stargazer profiles, and it does not flag stars as fake, real or suspicious. A spike is drawn as it happened, and judging its cause takes context outside the chart, such as a launch or a link from a popular page.
    question: Does gitdebt tell me whether stars are fake?
  - answer: "The contributors graph does not count every commit. GitHub's docs scope it to the default branch, so commits on other branches fall outside it. Credit also depends on the author's email address being associated with an account, so a commit from an unassociated address is not credited to that person."
    question: Does the contributors graph count every commit?
  - answer: "GitHub's traffic view covers visitors from the past 14 days, so the window is two weeks. Visits older than that fall outside the view. gitdebt's star history is built from star dates and day counts, and it draws each spike as it happened."
    question: How long does GitHub keep traffic data?
  - answer: "You can overlay up to eight repositories on one chart using the gitdebt compare page. Each repository's star history is drawn from star dates and day counts, so the lines show when stars arrived, and any spike appears as it happened."
    question: "Can I overlay several repositories' star history on one chart?"
publishDate: "2026-12-27"
tags:
  - star history
  - github insights
  - github stars
  - repository analytics
  - commit activity
  - dependency vetting
title: How to read star history vs GitHub Insights in four steps
---

**Star history vs GitHub Insights is a choice between two separate records. Star history is a dated count of stars on one repository and shows how its popularity grew. GitHub Insights graphs commits, contributors, traffic and forks, which show whether maintainers are still working on it.**

Whether you vet a dependency or track your own project, you usually have both signals in front of you when you weigh star history vs GitHub Insights. They answer different questions. Blending them into one score hides what each one measures.

After reading, you can match five common questions to the right source and read both sources together in four steps.

> **Key Takeaways**
> - [Star history works for any public repository](https://githubstarboost.com/stars-history), while Insights traffic requires push access.
> - Whether a star tool needs a token depends on which GitHub endpoint it calls.
> - When the star curve and commit cadence disagree, record the disagreement as a question for the changelog and issue tracker.
> - gitdebt's health readings come from commit history and are directional signals.

## Star history vs GitHub Insights: which question does each answer?

Star history answers whether people are saving a repository and when, while GitHub Insights answers what is happening inside it: commits, contributors, traffic and forks.

![Illustration for Star history vs GitHub Insights: which question does each answer?](https://api.birchseek.com/m/xYTZ_xMsA6n_8fePP5oYctxMOewa8G26.webp)

| Question | Star history | GitHub Insights | Limit |
| --- | --- | --- | --- |
| Is this popular? | Yes, the star curve | Forks and network only | Stars are bookmarks and can spike |
| Is anyone still committing? | No | Pulse, commits, code frequency | Scoped to the repository you're viewing |
| Who writes the code? | No | Contributors graph | Counts default-branch commits tied to an email |
| Who is visiting? | No | Traffic graph | Push access, 14-day window |
| Can I see it without write access? | Yes, any public repository | Traffic needs push access | Check each graph's access rule |

A star history is a dated count of stars on one repository. [GitHub's docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) say you can star repositories "to keep track of projects you find interesting", which makes a star a bookmark.

Bookmarks arrive unevenly. According to [upvote.club's star history guide](https://upvote.club/github-star-history), bursts "usually line up with a launch, a release or a mention somewhere popular", so a spike says little about health.

[GitHub's docs on repository graphs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/about-repository-graphs) describe the Insights graphs as covering "traffic, projects that depend on the repository, contributors and commits to the repository, and a repository's forks and network".

Each graph has its own access rule, and traffic has the strictest. [GitHub's traffic docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) say "Anyone with push access to a repository can view its traffic, including full clones (not fetches), visitors from the last 14 days, referring sites, and popular content".

So someone without push access to `facebook/react` cannot read its traffic. The same person can still read its star history, because star curves work for "any public GitHub repository", as [GitHub Star Boost's star history page](https://githubstarboost.com/stars-history) puts it.

In star history vs GitHub Insights, stars record what the crowd did and commits record what the maintainers did. For free tools that read both across many repositories, see the guide to [free GitHub repository analytics](https://gitdebt.com/blog/github-repository-analytics-free).

Settle star history vs GitHub Insights by the question you have. Use star history to judge interest in any public repository, including ones you don't maintain. Use Insights to check commit cadence and contributors and, with push access, visitors on a repository you can open on GitHub.

## How is star data read from GitHub today, and is a token needed?

GitHub now serves star history from a dedicated endpoint that returns star counts with timestamps and no stargazer names, and whether a tool needs a token depends on whether it calls that endpoint or the older one. [gitdebt's star history API guide](https://gitdebt.com/blog/github-star-history-api) documents the new endpoint.

GitHub also restricted the older stargazers endpoint in July 2026, as [gitdebt's post on star history not loading](https://gitdebt.com/blog/github-star-history-not-loading) records. A tool that lists dated stargazers to rebuild a curve is calling the restricted endpoint, so the July 2026 change affects it directly.

A tool that reads the history endpoint receives the counts as they are and has no list to rebuild. To check a repository such as `vitejs/vite`, request its history from the new endpoint and read the counts by date. The API guide covers the request and how to migrate older code.

If a README chart stopped rendering after the change, the same troubleshooting post lists the symptoms and the swap to a plain image URL. A chart that fails with a rate limit error has its own fix in [how to fix a GitHub API rate limit error in star history charts](https://gitdebt.com/blog/github-rate-limit-star-history).

The response carries counts, not people, so it can't tell you who starred or why.

## How do you read star history and GitHub Insights together?

Read the crowd signal first, then the maintainer signal. Any gap between them is the finding. Run the steps on `facebook/react` and `vitejs/vite`:

1. Read the star curve twice. Overlay both repositories on [gitdebt's compare page](https://gitdebt.com/compare), which overlays up to eight repositories on one set of axes. View them first by calendar date, then by days since first star, so a younger repository isn't judged against an older one. You're done when both curves start at the same origin and you can compare their first 90 days.
2. Check commit cadence. On github.com, open each repository's Insights tab, then Pulse and Commits. In gitdebt, open the commit trend and commit heatmap. You're done when you can say whether monthly commit volume is steady, rising or fading.
3. Check contributor concentration. Find how few contributors write half the commits, or read the Insights contributors graph. Confirm which branch and which commit emails that graph covers before trusting it.
4. Note where the curve and the commits disagree. A rising curve over fading commits, or a flat curve over steady commits, is the finding. Record it as a question for the changelog and issue tracker.

gitdebt's four readings (maintenance, ownership, repair load, debt markers) come from commit history, not stars. They are directional signals, and fix-labelled changes describe history without proving a bug.

gitdebt complements Insights and doesn't replace it. [Copy the README snippet from the badges page](https://gitdebt.com/badges) to embed the chart as a plain image URL:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
  <img alt="Star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
</picture>
```

[Chart any repository's star history](https://gitdebt.com/) to run the same four steps on your own dependency.

## Frequently asked questions

### Does gitdebt tell me whether stars are fake?

No. According to [gitdebt's methodology page](https://gitdebt.com/about), it reads star dates and day counts, never stargazer profiles, and it does not flag stars as fake, real or suspicious. A spike is drawn as it happened; judging its cause takes context outside the chart, such as a launch or a link from a popular page.

### Does the contributors graph count every commit?

No. [GitHub's docs on contributors](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) scope it to the default branch, and credit depends on the author's email address being associated with an account.

### How long does GitHub keep traffic data?

[GitHub's traffic view](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) covers visitors from the past 14 days.

## Read any repository's curve and commits in one report

Start with the repository you're about to depend on: read its star curve, then its commit-based health readings beside it. If you are weighing several candidates, begin from a curated field such as the [frontend frameworks star history comparison](https://gitdebt.com/compare/frontend-frameworks) and narrow from there. For your own project, add the README snippet so visitors see the curve without leaving the repository. [Chart any repository's star history at gitdebt.com](https://gitdebt.com/).

## Sources

[GitHub Star History and Growth Chart](https://githubstarboost.com/stars-history) · [Viewing contributors to a repository - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-summary-of-repository-activity) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [GitHub Star History: Star Growth Chart for Any Repo](https://upvote.club/github-star-history) · [About repository graphs - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/about-repository-graphs) · [Viewing traffic to a repository - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) · [How to fix GitHub star history not loading in a README](https://gitdebt.com/blog/github-star-history-not-loading) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about). Every other source is linked where the article cites it.

Facts checked on 24 December 2026 against 12 sources.
