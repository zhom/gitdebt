---
title: API reference
metaTitle: API reference
description: Star history, repository health, leaderboards and README images over HTTP. GET requests, no API key.
order: 2
---

The base address is `https://api.gitdebt.com`. Every endpoint here is a `GET` request with no key and no sign-in, and a browser can call it from any origin. The data covers public GitHub repositories only.

## Repositories

| Path | Answer |
| --- | --- |
| `/api/repos/OWNER/REPO/report.md` | The report as Markdown: stars, records, milestones, health, README snippets |
| `/api/repos/OWNER/REPO/stars.json` | Stars per day: `date`, `total`, `delta` |
| `/api/repos/OWNER/REPO/stars.csv` | The same series as CSV |
| `/api/repos/OWNER/REPO/health.json` | Health summary: commits, contributors, fix-labelled changes, TODO movement |
| `/api/repos/OWNER/REPO/stats.json` | All health data: authors, files, languages, commit calendar |
| `/api/repos/OWNER/REPO/rank.json` | Rank among GitHub repositories by stars |
| `/api/repos/OWNER/REPO/earned-badges.json` | The signal badges that the repository holds |
| `/api/repos/OWNER/REPO/progress.json` | State of the star history read and of the commit analysis, with the expected time |
| `/api/repos/OWNER/REPO/shield.json` | A badge in the format of the Shields.io endpoint badge. `show=gained` with `days=1` to `365`, or `show=rank` |
| `/api/packages/SYSTEM/NAME` | The repository of a package. `SYSTEM` is `npm`, `cargo`, `pypi`, `go`, `maven`, `nuget` or `rubygems` |

`stars.json` and `stars.csv` take these parameters:

- `from=YYYY-MM-DD` and `to=YYYY-MM-DD`, both included.
- `interval=week`, `month` or `year` gives longer steps. Each row then has the first day of its period, the last total in it and the stars gained. Without it, a row is a day.
- `rebase=1` counts from zero at the start of the window.

A day without a new star has no row. For a large repository, set `from` or `interval`: the whole history of `facebook/react` has almost 5,000 rows.

```bash
curl "https://api.gitdebt.com/api/repos/facebook/react/stars.json?from=2026-12-01&to=2026-12-02"
curl "https://api.gitdebt.com/api/repos/facebook/react/stars.csv?from=2026-01-01&interval=month"
```

The first command answers:

```json
{
  "repo": "facebook/react",
  "total_stars": 251707,
  "complete": true,
  "history_kind": "daily_stargazers",
  "approximate": false,
  "series": [
    { "date": "2026-12-01", "total": 250496, "delta": 34 },
    { "date": "2026-12-02", "total": 250531, "delta": 35 }
  ]
}
```

`"complete": false` means that gitdebt has not read the repository yet. It does not mean zero stars. Ask for `report.md` once: it puts the repository in the queue.

## Users, leaderboard and comparisons

| Path | Answer |
| --- | --- |
| `/api/users/LOGIN/stats.json` | Totals over the public repositories of a user or an organization |
| `/api/leaderboard.json` | Repositories ranked by stars or by stars gained |
| `/api/md/vs/OWNER/REPO/OWNER/REPO` | Two repositories side by side, as Markdown |
| `/api/chart.svg?repos=OWNER/REPO,OWNER/REPO` | Up to eight star histories on one chart |

The leaderboard takes `metric=stars` or `metric=velocity`, `window=1`, `7`, `30` or `365` days, `language=Rust`, `created=90` or `365` days, `owner=LOGIN`, `per` and `page`:

```bash
curl "https://api.gitdebt.com/api/leaderboard.json?metric=velocity&window=30&language=Rust&per=10"
```

## Images

Charts, cards and badges are image addresses under `/api/repos/OWNER/REPO/` and `/api/users/LOGIN/`, as `.svg`, `.png` or `.webp`. [badges.md](https://gitdebt.com/badges.md) lists each one with its snippet and parameters. `robot.svg` shows the star count on the visor of the gitdebt robot, and `chart.svg?pen=robot` puts the robot on the star curve.

## README repair

| Path | Answer |
| --- | --- |
| `/api/readme/OWNER/REPO/check.json` | Each image of the README, and if it loads |
| `/api/readme/OWNER/REPO/fix.patch` | A patch that replaces the broken ones |
| `/api/readme/OWNER/REPO/fixed.md` | The whole repaired file |

## Pages as Markdown

`https://gitdebt.com/PATH.md` is the Markdown copy of the page at `PATH`. For a repository, a user, a comparison or a category, it redirects to `https://api.gitdebt.com/api/md/PATH`, so let your client follow redirects.

## Status codes

| Status | Meaning | What to do |
| --- | --- | --- |
| 200 | The answer | |
| 202 | The data is not ready. The body has no figures, and the work is in the queue | Wait for the seconds in `Retry-After`, then ask again |
| 400 | A name or a parameter is not valid | Read `error` in the body |
| 404 | The repository is not public, or the path does not exist | Read the body: it names the closest addresses |
| 429 | Too many requests | Wait for the seconds in `Retry-After` |
| 503 | The service is busy | Ask again in a few seconds |

Add `?enqueue=0` to `report.md`, to a Markdown page or to a data address to read it without starting any work.

## A repository that nobody asked for before

The first request reads the star history from GitHub and then answers. That takes one to three seconds, also for a repository with a long history. When the read cannot finish, for example because GitHub does not answer, the status is 202 and `Retry-After` has the seconds to wait. `complete` and `total_stars` never stand for missing data: a zero is a count of zero.

`health.json` and `stats.json` need an analysis of the commits. Most take a few seconds, and the first request waits for up to 8. After that it answers 202.

An image has the status 200 in each case, because GitHub shows no README image with another status. While a read runs, the image says so in words.

## Limits

One IP address can make 40 requests in 10 seconds for reports, Markdown pages, star history, the leaderboard and progress. For images, `health.json`, `stats.json` and README checks the limit is 160 in 10 seconds, and for the MCP server it is 100 in 10 seconds. The API is free. [Pricing](/pricing) has the details.
