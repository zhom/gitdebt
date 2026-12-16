---
description: Getting a GitHub API rate limit on star history? Read x-ratelimit headers, wait on retry-after, cache with etag, or embed a chart image. Get the fix steps.
faq:
  - answer: "A star history tool can use GitHub's GraphQL API, whose stargazers connection exposes a starredAt field. GraphQL limits are counted in points rather than requests, so the budget works differently from REST. Check the GraphQL rate limit documentation for the current point cost and hourly allowance."
    question: "Can a star history tool use GitHub's GraphQL API instead of REST?"
  - answer: "A 304 response to a conditional request doesn't count against your primary rate limit. GitHub Docs says a conditional request does not count against the primary limit if a 304 is returned. Save the etag from each stargazer page and send it back in If-None-Match."
    question: Does a 304 Not Modified response count against the rate limit?
  - answer: A secondary rate limit is a separate control from the hourly limit. It protects against bursts, such as many concurrent requests, rather than counting requests per hour. GitHub says secondary limits are subject to change without notice, so honor retry-after and slow down instead of tuning to a fixed number.
    question: Is a secondary rate limit the same as the hourly limit?
publishDate: "2026-12-04"
tags:
  - github api
  - rate limiting
  - star history
  - stargazers
  - etag caching
  - readme chart
title: How to fix a GitHub API rate limit error in star history charts
updatedDate: "2026-12-16"
---

**A github api rate limit star history error comes from paginated stargazer requests: a chart for a large repository needs many, and [GitHub's REST rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) allow 60 requests per hour unauthenticated or 5,000 with a token. In a script, classify 403/429, honor `retry-after` and `x-ratelimit-reset`, back off, and cache.**

A script that builds a [star history chart](https://gitdebt.com/blog/read-star-history-chart) runs fine on a small repository, then returns a 403 or 429 partway through a large one, as [Microsoft's Dev Proxy guide to GitHub rate limits](https://learn.microsoft.com/en-us/microsoft-cloud/dev/dev-proxy/concepts/github-api-rate-limit-exceeded) describes. A CI job on a shared network can fail the same way.

Both failures are GitHub API rate limits, and each one needs a different fix.

> **Key Takeaways**
> - A 403 or 429 can be a primary or secondary limit; a plain 403 can be a permission error.
> - The `x-ratelimit-*` response headers report your primary limit status at any time.
> - Secondary limits can change without notice, so documented values aren't fixed.
> - Conditional requests with `etag` stretch the budget; retries are the fallback.

## Why does a GitHub API rate limit star history error happen?

A star history chart hits the rate limit because it needs the date of every star, and [GitHub's starring endpoints](https://docs.github.com/en/rest/activity/starring) return stargazers one page at a time, at most 100 per page. A large repository needs hundreds or thousands of requests.

The dates come from a specific media type. GitHub Docs says `application/vnd.github.star+json` "includes a timestamp of when the star was created", and the default page size is 30.

Each response carries a `Link` header, and the [REST pagination docs](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api) say you can use it "to request additional pages of data."

```bash
curl -H "Accept: application/vnd.github.star+json" \
  "https://api.github.com/repos/OWNER/REPO/stargazers?per_page=100"
```

The call returns one page of 100 stargazers, each with a `starred_at` timestamp. The `Link` header points to the next page, so you repeat the call until the last one.

If a repository has 100,000 stars, it needs 100,000 ÷ 100 = 1,000 list requests at 100 per page. At 60 requests per hour, those 1,000 calls take at least 17 hours. With a token, they use 1,000 of the 5,000 hourly requests.

The unauthenticated budget is also shared. [GitHub's rate limit documentation](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) says those requests "are associated with the originating IP address, and not with the user or application that made the request."

Everyone behind one office network, or every job on one CI runner address, draws from the same 60.

## How do you tell a GitHub API rate limit star history error from a permission error?

A rate limit differs from a permission error in its response headers and message, since both can arrive as a 403. [GitHub's rate limit documentation](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) says an exceeded primary limit returns 403 or 429 with `x-ratelimit-remaining` at 0.

For a secondary limit, the response body carries a message naming it. Read these headers on the failed response before you retry:

1. `x-ratelimit-limit`: the maximum number of requests you can make per hour.
2. `x-ratelimit-remaining`: the number of requests left in the current window.
3. `x-ratelimit-used`: the number of requests you've made in the current window.
4. `x-ratelimit-reset`: the time the window resets, in UTC epoch seconds.
5. `x-ratelimit-resource`: the rate limit bucket the request counted against.

If `x-ratelimit-remaining` is above 0 and no `retry-after` header is present, suspect permissions rather than a limit, and check the message in the body.

GitHub Docs treats these headers as the authoritative source for current limit status, so trust them over the rate limit endpoint if the two differ.

## How do you retry a GitHub API rate limit error when fetching star history?

A script should retry a rate-limited request in a fixed order and give up after a set number of attempts, following GitHub Docs under "[Rate limits for the REST API](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api)".

1. Confirm it is a rate limit. A 403 caused by missing permissions never succeeds on retry, so don't retry it.
2. Read `retry-after`. If the header is present, wait that many seconds before the next request.
3. Read `x-ratelimit-remaining`. If it is 0, wait until the UTC epoch second in `x-ratelimit-reset`.
4. Otherwise wait at least one minute. If requests keep failing, lengthen each wait (1, 2, then 4 minutes).
5. Stop after a set number of retries, such as 5, and raise an error.

If a stargazer page returns `retry-after: 60`, the script sleeps 60 seconds and resends the same page. If it returns `x-ratelimit-remaining: 0`, the script sleeps for the value of `x-ratelimit-reset` minus the current epoch time.

Retries are the fallback for a GitHub API rate limit star history error.

Keep every stargazer page you already hold and request only what changed.

## What scopes does a GitHub token need to read stargazers?

A token for reading stargazers needs very little, because the data is public. Create a fine-grained personal access token, grant only what the form requires for public repositories, and set an expiration date so a forgotten token stops working on its own.

The bigger risk is the budget the token carries. [GitHub's rate limit documentation](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) says the primary rate limit for authenticated users is 5,000 requests per hour, and anyone holding your token spends that budget.

Treat it like a password. Keep it in an environment variable or your CI's secrets store.

Don't paste it into a README, a config file in a public repository, or a CI log that others can read.

## How do you put a star history chart in a README with no token or API calls?

A README chart is a plain image URL, so showing it needs no token and no API code in your repository. Three steps put one in place.

1. Go to the [README badges and embeds page](https://gitdebt.com/badges) and copy the star-history snippet.
2. Replace every `OWNER/REPO` with your repository, for example `vitejs/vite`. Change it in all three image URLs and in the link, or the chart will show the wrong repository.
3. Paste the snippet into `README.md` and push. A repository nobody has analyzed yet shows a placeholder while the work is queued, and the real chart replaces it at the same URL.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
    <img alt="Star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
  </picture>
</a>
```

The snippet carries a light and a dark chart through the paired source tags. Keep the `?ref=readme` link around the image.

The chart shows what the crowd did. The commit history, a separate source, shows what the maintainers did, and both are directional signals, not verdicts.

gitdebt stores star dates and day counts only, never stargazer profiles, and it doesn't flag stars as fake, real or suspicious. The [methodology page](https://gitdebt.com/about) lists each data source.

To compare up to eight repositories on one set of axes, use [the compare page](https://gitdebt.com/compare).

## Frequently asked questions

### Can a star history tool use GitHub's GraphQL API instead of REST?

Yes. [GraphQL limits](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api) are counted in points rather than requests, so check that page for the current point cost and hourly allowance.

### Does a 304 Not Modified response count against the rate limit?

No. [GitHub's REST best practices](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api) say a conditional request does not count against the primary limit if a 304 is returned. Save the `etag` from each stargazer page and send it back in `If-None-Match`.

### Is a secondary rate limit the same as the hourly limit?

A secondary rate limit is a separate control. It protects against bursts, such as many concurrent requests, rather than counting requests per hour, as [Microsoft's Dev Proxy guide](https://learn.microsoft.com/en-us/microsoft-cloud/dev/dev-proxy/concepts/github-api-rate-limit-exceeded) explains. [GitHub says](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) secondary limits are subject to change without notice, so honor `retry-after` and slow down instead of tuning to a fixed number.

## Stop the GitHub API rate limit star history error for good

If the chart is for a README, replace any stargazer-fetching script with the image snippet and delete the token it used.

If a script must keep calling the API, add the header checks and the retry order to its request function, store each page's `etag`, and run it once against a large repository to confirm it waits instead of failing.

To see how a repository's stars move against its peers, check the [star velocity leaderboard](https://gitdebt.com/leaderboard). Look up any public repository at [gitdebt.com](https://gitdebt.com/), then copy its snippet from the [badges page](https://gitdebt.com/badges).

## Sources

[Rate limits for the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) · [GitHub API rate limit exceeded: what it means and how to…](https://github.com/github/docs/blob/main/content/rest/using-the-rest-api/rate-limits-for-the-rest-api.md) · [GitHub API rate limit exceeded: what it means and how to…](https://learn.microsoft.com/en-us/microsoft-cloud/dev/dev-proxy/concepts/github-api-rate-limit-exceeded) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [Using pagination in the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api) · [README badges, star-history charts and embeds](https://gitdebt.com/badges) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [Compare GitHub star history](https://gitdebt.com/compare). Every other source is linked where the article cites it.
