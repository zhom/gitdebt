---
description: How do you see when a repo got its stars? Read starred_at from the GitHub API, or open gitdebt for daily counts with no token. Learn both routes today.
faq:
  - answer: "Request the repository's stargazers from the REST API with the header Accept: application/vnd.github.star+json, and each entry carries a starred_at timestamp. Page through the results on large repositories. Without a token or list access, open gitdebt.com/owner/repo for exact daily star counts, net of unstars."
    question: How do I see when a repo got its stars?
  - answer: "Gitdebt does not show who starred a repo or whether the stars are fake, because it stores only star dates and day counts, never stargazer profiles. A chart can't say who starred or why. It doesn't flag stars as fake, real or suspicious, and it doesn't score accounts."
    question: Does gitdebt show who starred a repo or whether the stars are fake?
  - answer: Open gitdebt.com/owner/repo to see exact daily star counts, net of unstars, when you have no token or list access. The chart is built from star dates and day counts only, since gitdebt stores no stargazer profiles, so it shows when stars arrived and nothing about who starred.
    question: How do I see daily star counts for a repo without a token?
publishDate: "2026-12-02"
tags:
  - github stars
  - star history
  - github api
  - stargazers
  - repository analytics
title: How to see when a repo got its stars, with or without a token
updatedDate: "2026-12-16"
---

How to see when a repo got its stars depends on your access. With API access, call the [REST stargazers endpoint](https://docs.github.com/en/rest/activity/starring) using the `application/vnd.github.star+json` media type and read `starred_at` on each entry.

According to [WarmStars' guide to stargazers](https://warmstars.com/guides/see-who-starred-your-github-repo), the star count and the stargazers page show a total and a list of usernames, with no star dates. A maintainer who sees a jump, or an analyst reading someone else's repository, still can't say which week earned it.

This guide shows how to see when a repo got its stars on a repo you own, how to read daily counts on one you don't, and how to check a spike against its releases and commits.

> **Key Takeaways**
> - A dated list holds only stars that still exist, so its total can differ from a chart's.
> - A star jump that lines up with a release or commit burst is consistent with a cause but doesn't prove one.
> - Stars and commits are independent readings: compare them, and never blend them into one score.
> - A tracker that only takes snapshots can't backfill dates from before it started tracking.

## How do you see when a repo got its stars with the GitHub API?

You see when each star happened through the GitHub API by requesting the stargazer list with a custom media type, and that only works if you can read the list.

![Illustration for How do you see when a repo got its stars with the GitHub API?](https://api.birchseek.com/m/NJltdorlkql1MnhgXjtJpl6PU6O8rC_R.webp)

1. Check whether you can read the stargazer list. [WarmStars' guide](https://warmstars.com/guides/see-who-starred-your-github-repo) reports that "Since June 2026 GitHub limits that list to a repo’s admins." It dates the restriction for other people's repositories to June 30, 2026.

 As an owner, open `github.com/OWNER/REPO/stargazers` while signed in. A list of usernames means the API will answer too. For a repo you don't own, use a [star-history chart](https://gitdebt.com/blog/read-star-history-chart) such as a [gitdebt report](https://gitdebt.com/report), which gives daily counts and no names.

2. Run the REST call. [GitHub's stargazer docs](https://docs.github.com/en/rest/activity/starring#list-stargazers) say you can find out when stars were created by passing a custom media type in the `Accept` header. Run it as a signed-in `gh` user, since [GitHub's rate-limit docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) set a limit of 60 requests per hour for unauthenticated requests.

```bash
gh api -H 'Accept: application/vnd.github.star+json' --paginate repos/OWNER/REPO/stargazers
```

 A successful run returns a JSON array whose entries each pair a `starred_at` timestamp with a `user` object.

3. Page through the results. The docs cap `per_page` at 100, so a repository with many stars needs many requests. The `--paginate` flag follows the pages for you, and each request counts against your limit.

 If the run stops partway, the data you have is incomplete. Don't read a partial list as a full history.

4. Use GraphQL if you prefer it.

```bash
gh api graphql --paginate -f query='
query($endCursor: String) {
  repository(owner: "OWNER", name: "REPO") {
    stargazers(first: 100, after: $endCursor) {
      pageInfo { hasNextPage endCursor }
      edges { starredAt }
    }
  }
}'
```

Both routes return only stars that exist today, so an unstarred entry is gone from the list. Neither says why anyone starred.

## How do you see when a repo got its stars without a token?

Without a token, you see when a repo got its stars by opening `gitdebt.com/owner/repo` and reading its star history chart, which needs no sign-in. That route matters because [upvote.club](https://upvote.club/github-star-history) says "GitHub returns the dated stargazer list only to people with access to the repo, so the full graph needs your token."

1. Open the report. Try `gitdebt.com/vitejs/vite` and read the three labels on each chart: its source, coverage date and state. A series labeled historical data is older and is re-read from GitHub's star history as gitdebt reaches it, so check the state before you trust the latest days.

 The [methodology page](https://gitdebt.com/about) explains each label.

2. Set a date window. The from and to dates are inclusive, so both end days are counted. Keep the window to the days around the jump you want to check.

3. Switch to days since first star. On the [compare page](https://gitdebt.com/compare), add `facebook/react` and `vitejs/vite`, then change the axis.

4. Switch to log scale when one repository is far larger than the other, so early growth on the smaller one stays visible.
5. Export CSV or JSON to keep the daily counts.

The API list and the chart answer different questions about how to see when a repo got its stars. The list gives a timestamp for each star that still exists. The chart gives daily counts net of unstars.

[Open a report for any public repository](https://gitdebt.com/report) and read its first 90 days.

## How do you tell what caused a jump in stars?

You tell what caused a jump in stars by checking it against two records that don't come from stars: the repository's release dates and its commit activity.

1. Set a window around the jump. Open the report at `gitdebt.com/owner/repo`, find the steepest rise in the star history, and set the from and to dates a few days either side. A window that is too tight can miss a release that shipped the week before.

2. Compare the window with releases. Open the repository's Releases page on GitHub and note every release dated inside the window or just ahead of it.

3. Check what maintainers did. Read the commit trend and the commit heatmap on the same report for the same dates. A commit burst or a quiet stretch is the maintainer-side record.

4. Record the result as directional. Write down what lines up with the jump, and keep the star reading and the commit reading separate.

On `vercel/next.js`, for example, set a window on its report around any visible rise in the star history. Then open its Releases page and its commit heatmap for those same dates. Note whether a release, a commit burst, both or neither falls inside the window.

To find a jump worth checking, the [gitdebt leaderboard](https://gitdebt.com/leaderboard) ranks repositories by stars gained over recent 1, 7 and 30-day windows.

Whatever the cause, the chart remains a count. [WarmStars' star history guide](https://warmstars.com/guides/github-star-history) puts it plainly: "The curve shows how many. It never shows who."

## Frequently asked questions

### How do I see when a repo got its stars?

Request the repository's stargazers from the [REST starring API](https://docs.github.com/en/rest/activity/starring) with the header `Accept: application/vnd.github.star+json`, and each entry carries a `starred_at` timestamp. Page through the results on large repositories.

### Does gitdebt show who starred a repo or whether the stars are fake?

It shows daily counts, not the names of who starred. It doesn't flag stars as fake, real or suspicious, and it doesn't score accounts.

## Open a report to see when a repo got its stars

Open [gitdebt](https://gitdebt.com/), enter `owner/repo` for any public repository, and find the steepest rise in its star history. Set a date window on that rise, then check the window against the release dates and the commit heatmap.

When a chart is worth keeping, copy the light and dark snippet from the README badges page. It's a plain image URL, so it renders in a README without JavaScript.

## Sources

[REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [How to see who starred your GitHub repo · WarmStars](https://warmstars.com/guides/see-who-starred-your-github-repo) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring#list-stargazers) · [Rate limits for the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) · [GitHub Star History: Star Growth Chart for Any Repo](https://upvote.club/github-star-history) · [GitHub star velocity leaderboard](https://gitdebt.com/leaderboard) · [GitHub Star History: How to Read a Repo's Growth · WarmStars](https://warmstars.com/guides/github-star-history) · [README badges, star-history charts and embeds](https://gitdebt.com/badges). Every other source is linked where the article cites it.
