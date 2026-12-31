---
description: "Star history vs GitHub Insights: which to use? Stars show popularity, Insights show commits and traffic. Learn to match five questions to the right source."
faq:
  - answer: No. It reads star dates and day counts, never stargazer profiles, and it does not flag stars as fake, real or suspicious. To judge the cause of a spike, look for context outside the chart, such as a launch or a link from a popular page.
    question: Does gitdebt tell me whether stars are fake?
  - answer: "No. GitHub's docs scope it to the default branch, and credit depends on the author's email address being associated with an account."
    question: Does the contributors graph count every commit?
  - answer: "GitHub's traffic view covers visitors from the past 14 days."
    question: How long does GitHub keep traffic data?
  - answer: "Yes. The gitdebt compare page overlays up to eight repositories on one chart."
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
updatedDate: "2026-12-31"
---

Star history vs [GitHub Insights](https://gitdebt.com/blog/github-insights) compares two separate records. Star history is a dated count of stars on one repository and shows how its popularity grew. GitHub Insights graphs commits, contributors, traffic and forks, which show whether maintainers are still working on it.

Blending the two into one score hides what each one measures.

> **Key Takeaways**
> - [Star history works for any public repository](https://githubstarboost.com/stars-history), while Insights traffic requires push access.
> - Whether a star tool needs a token depends on which GitHub endpoint it calls.
> - When the star curve and commit cadence disagree, look for the reason in the changelog and issue tracker.
> - gitdebt's health readings come from commit history, not stars.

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

[GitHub's docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) say you can star repositories "to keep track of projects you find interesting", which makes a star a bookmark.

Bookmarks arrive unevenly. According to [upvote.club's star history guide](https://upvote.club/github-star-history), bursts "usually line up with a launch, a release or a mention somewhere popular", so a spike says little about health.

[GitHub's docs on repository graphs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/about-repository-graphs) describe the Insights graphs as covering "traffic, projects that depend on the repository, contributors and commits to the repository, and a repository's forks and network".

Traffic has the strictest access rule. [GitHub's traffic docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) say "Anyone with push access to a repository can view its traffic, including full clones (not fetches), visitors from the last 14 days, referring sites, and popular content".

Someone without push access to `facebook/react` cannot read its traffic. The same person can still read its star history, because star curves work for "any public GitHub repository", as [GitHub Star Boost's star history page](https://githubstarboost.com/stars-history) puts it.

Stars record what the crowd did, and commits record what the maintainers did. For free tools that read both across many repositories, see the guide to [free GitHub repository analytics](https://gitdebt.com/blog/github-repository-analytics-free).

Use star history to judge interest in any public repository, including ones you don't maintain. Use Insights to check commit cadence and contributors and, with push access, visitors on a repository you can open on GitHub.

## How is star data read from GitHub today, and is a token needed?

GitHub now serves star history from a dedicated endpoint that returns star counts with timestamps and no stargazer names. Whether a tool needs a token depends on whether it calls that endpoint or the older one. [gitdebt's star history API guide](https://gitdebt.com/blog/github-star-history-api) documents the new endpoint.

GitHub restricted the older stargazers endpoint in July 2026, as [gitdebt's post on star history not loading](https://gitdebt.com/blog/github-star-history-not-loading) records. A tool that lists dated stargazers to rebuild a curve is calling the restricted endpoint.

To check a repository such as `vitejs/vite`, request its history from the new endpoint and read the counts by date. The API guide covers the request and how to migrate older code.

If a README chart stopped rendering after the change, the same troubleshooting post lists the symptoms and the swap to a plain image URL. A chart that fails with a rate limit error has its own fix in [how to fix a GitHub API rate limit error in star history charts](https://gitdebt.com/blog/github-rate-limit-star-history).

The response can't tell you who starred or why.

## How do you read star history and GitHub Insights together?

Read the crowd signal first, then the maintainer signal. Run the steps on `facebook/react` and `vitejs/vite`:

1. Read the star curve twice. Overlay both repositories on [gitdebt's compare page](https://gitdebt.com/compare), which takes up to eight repositories. View them first by calendar date, then by days since first star, so a younger repository isn't judged against an older one. Compare their first 90 days.
2. Check commit cadence. On github.com, open each repository's Insights tab, then Pulse and Commits. In gitdebt, open the commit trend and commit heatmap. Note whether monthly commit volume is steady, rising or fading.
3. Check contributor concentration. Find how few contributors write half the commits, or read the Insights contributors graph. Confirm which branch and which commit emails that graph covers before trusting it.
4. Note where the curve and the commits disagree. A rising curve over fading commits, or a flat curve over steady commits, is worth recording as a question for the changelog and issue tracker.

gitdebt's four readings (maintenance, ownership, repair load, debt markers) come from commit history. Fix-labelled changes describe history without proving a bug.

gitdebt complements Insights. [Copy the README snippet from the badges page](https://gitdebt.com/badges) to embed the chart as a plain image URL:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
  <img alt="Star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
</picture>
```

[Chart any repository's star history](https://gitdebt.com/).

## Frequently asked questions

### Does gitdebt tell me whether stars are fake?

No. According to [gitdebt's methodology page](https://gitdebt.com/about), it reads star dates and day counts, never stargazer profiles, and it does not flag stars as fake, real or suspicious. To judge the cause of a spike, look for context outside the chart, such as a launch or a link from a popular page.

### Does the contributors graph count every commit?

No. [GitHub's docs on contributors](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) scope it to the default branch, and credit depends on the author's email address being associated with an account.

### How long does GitHub keep traffic data?

[GitHub's traffic view](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) covers visitors from the past 14 days.

## Read any repository's curve and commits in one report

Start with the repository you're about to depend on: read its star curve, then its commit-based health readings beside it. If you are weighing several candidates, begin from a curated field such as the [frontend frameworks star history comparison](https://gitdebt.com/compare/frontend-frameworks) and narrow from there. [Chart any repository's star history at gitdebt.com](https://gitdebt.com/).

## Sources

[GitHub Star History and Growth Chart](https://githubstarboost.com/stars-history) · [Viewing contributors to a repository - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-summary-of-repository-activity) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [GitHub Star History: Star Growth Chart for Any Repo](https://upvote.club/github-star-history) · [About repository graphs - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/about-repository-graphs) · [Viewing traffic to a repository - GitHub Docs](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-traffic-to-a-repository) · [How to fix GitHub star history not loading in a README](https://gitdebt.com/blog/github-star-history-not-loading) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about). Every other source is linked where the article cites it.

Facts checked on 24 December 2026 against 12 sources.
