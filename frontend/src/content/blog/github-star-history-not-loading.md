---
description: GitHub star history not loading? GitHub restricted the stargazers endpoint in July 2026. Learn the 4 symptoms and swap a README embed for a plain image URL.
faq:
  - answer: Charts for public repositories were reported restored after GitHub released its aggregate history endpoint on Sep 4, 2026. If your chart is still blank, check the symptom first, because an empty curve, a broken image icon and a 401/403 error each point to a different cause.
    question: Is the GitHub star history chart working again?
  - answer: Public repositories do not need a token to load star history from the aggregate endpoint, which returned 200 without one in one test. The unauthenticated limit is 60 requests per hour. A plain image URL in your README sends no token with its request.
    question: Do I need a token to load star history?
  - answer: "The chart shows only dates and counts for your repository, so it cannot tell you who starred it. GitHub's history endpoint returns star counts per week and per day, and the data it returns contains no user identities, only those totals for each period."
    question: Does the chart show who starred my repository?
publishDate: "2026-12-01"
tags:
  - github
  - star history
  - readme
  - stargazers api
  - repository badges
title: How to fix GitHub star history not loading in a README
updatedDate: "2026-12-16"
---

To fix a README, swap in a [plain image URL](https://gitdebt.com/badges), which needs no token and no sign-in.**

Searches for github star history not loading usually start with a blank chart, either in your own README or in a dependency's.

Each symptom has its own check. A README embed can be replaced with one that keeps rendering, and a repository's commit history still answers the maintenance question while its star chart is down.

> **Key Takeaways**
> - [Token, sign-in and `public_repo` fixes](https://githubcard.com/blog/fix-blank-star-history-embed?lang=en) were interim; public-repository star history doesn't need them.
> - [gitdebt stores star dates](https://gitdebt.com/about) and day counts, never stargazer profiles, and doesn't flag stars as fake, real or suspicious.

## Why is GitHub star history not loading since July 2026?

A stargazers list names every account that starred a repository. Most chart tools rebuilt a growth curve from that list. Once it answered only admins and collaborators, those tools had nothing to draw.

![Illustration for Why is GitHub star history not loading since July 2026?](https://api.birchseek.com/m/E-cK7oJZFEqMOmKvMkjCalbjkxbl4kSP.webp)

The failure looked the same across tools. In [star-history/star-history issue #539](https://github.com/star-history/star-history/issues/539), opened on July 4, 2026, the reporter says the Star History website displayed the graph while the SVG API returned an empty chart, which left the README badge blank too.

A curve rebuilt from the stargazers list carries counts and nothing more. [GitHubCard reported](https://githubcard.com/blog/fix-blank-star-history-embed?lang=en) that it "no longer needs public_repo authorization to load Star History for public repositories."

gitdebt documents where it reads its own star series on its [methodology page](https://gitdebt.com/about).

## GitHub star history not loading in a README: which symptom is it?

Star history not loading in a README shows up as one of four symptoms: a blank curve, a broken image icon, a 401 or 403 from the API, or a chart that renders on a website but not as an embedded image.

1. Blank or empty curve. The image loads but draws no line, because the tool still reads the restricted stargazers list. Check by opening the image URL in a browser tab. Fix it by pointing the README at a chart that doesn't depend on that list.
2. Broken image icon. The `src` is a dead URL or one that needs a token. Open it directly: a 4xx, a 5xx or a sign-in page confirms it. Replace it with a plain public image URL, which the maintainer embeds without any token.
3. A 401 or 403 from the API. The request lacks the admin or collaborator access the stargazers endpoint now requires. Run `curl -i` on the endpoint and read the status. If you only need the curve, call the history endpoint instead.
4. Renders on the website but not as an embedded image. This is the case reported in issue #539. The embed depends on a token or on JavaScript that an `<img>` tag can't supply. Swap in an image that renders without either.

A fifth case looks like a failure and isn't one. A repository nobody has analyzed yet shows a placeholder drawing until its first analysis finishes.

## How do you put a star history chart in a README that doesn't break?

A [star history chart](https://gitdebt.com/blog/read-star-history-chart) that doesn't break in a README is a plain image URL that renders without JavaScript or a token. [gitdebt's README badges page](https://gitdebt.com/badges) publishes that snippet with light and dark variants.

1. Copy the snippet from the badges page. It's a `<picture>` block with a dark source and a light default image.
2. Swap `OWNER/REPO` for your own slug, such as `vitejs/vite`.
3. Keep the link wrapper with `?ref=readme` around the image.
4. Commit the README.
5. Reload the README on GitHub. The chart appears, and switching GitHub to dark mode swaps in the dark drawing.

```html
<a href="https://gitdebt.com/vitejs/vite?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=dark">
    <img alt="Star history for vitejs/vite" src="https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=light">
  </picture>
</a>
```

A repository nobody has analyzed yet renders a placeholder and queues the work. The real chart replaces it at the same URL, so the README needs no second edit.

A saved screenshot avoids the API entirely, but it goes stale the day after you take it. [Charts read public repositories only](https://gitdebt.com/about), and private repositories are never analyzed.

## What does a restored star curve say, and what should you check beside it?

A restored star curve shows how many stars a repository gained over time; the commit history beside it shows whether anyone still maintains the code.

Four chart settings make a star curve easier to read.

1. Align the start. Switch to days since first star so an older and a newer repository begin at the same point.
2. Set a date window. Use an inclusive from and to date to zoom on a launch week or a quiet year.
3. Choose log scale when one repository dwarfs the others, since a linear axis flattens the smaller curve.
4. Export CSV or JSON to keep the numbers. An export is a snapshot and goes stale as new stars arrive.

On a calendar axis, the head-to-head for `facebook/react` and `vercel/next.js` starts the two curves at different points. Switched to days since first star, both begin at day 0, so their first 90 days line up for direct comparison.

A star curve can't say who starred, why they did, or whether anyone still maintains the code.

For the maintenance question, use the commit history as a second source. gitdebt reads [four health readings from commits](https://gitdebt.com/): maintenance (commit cadence), ownership (how few contributors write half the commits, not a judgement about any person), repair load (fix-labelled share of changes) and debt markers (TODO/FIXME movement).

These readings are directional signals, not verdicts, and they stay separate from the star curve.

## Frequently asked questions

### Is the GitHub star history chart working again?

Charts for public repositories were [reported restored](https://githubcard.com/blog/fix-blank-star-history-embed?lang=en) after GitHub released its aggregate history endpoint. If yours is still blank, open the image URL directly: an empty curve, a broken image icon and a 401/403 each point to a different cause.

### Do I need a token to load star history?

A plain image URL in your README sends no token.

### Does the chart show who starred my repository?

No, only dates and counts.

## Replace the broken embed and check the repository behind it

If github star history not loading is what brought you here, replace the broken embed first. Copy the light and dark version from the [README badges page](https://gitdebt.com/badges), keep the `?ref=readme` link around it, and commit.

Then check the repository behind any dependency you use. Stars say a repository is popular; its commits say whether it's alive.

## Sources

[README badges, star-history charts and embeds](https://gitdebt.com/badges) · [Blank Star History Chart? Fix Your Repo - GitHubCard Blog](https://githubcard.com/blog/fix-blank-star-history-embed?lang=en) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [\[Ongoing\] Empty star history chart due since July 1st, 2026…](https://github.com/star-history/star-history/issues/539) · [gitdebt: GitHub star history and repository health](https://gitdebt.com/)
