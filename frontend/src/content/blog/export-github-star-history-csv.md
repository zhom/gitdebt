---
description: How do you export a GitHub star history CSV? Open the gitdebt report, set a date window and download the file with no sign-in or script. Get your CSV now.
faq:
  - answer: "The quickest way is to open the repository's gitdebt report, set an optional date window and download the CSV or JSON. No sign-in, token or script is required. For raw GitHub data, call GET /repos/{owner}/{repo}/stargazers/history, which returns weekly counts without stargazer identities."
    question: "What's the quickest way to export a GitHub star history CSV?"
  - answer: The export does not label any star as fake, real or suspicious. gitdebt stores star dates and day counts, never stargazer profiles, so the file contains no per-person information. Private repositories are never analyzed or counted, so only public repositories can be exported.
    question: Does the export show which stars are fake?
  - answer: "For JSON, fetch https://api.gitdebt.com/api/repos/OWNER/REPO/stars.json and replace OWNER and REPO with the repository's owner and name. Scripts and automation can read that endpoint directly instead of parsing a CSV file. For a README chart, gitdebt.com/badges has copy-paste star-history embeds with light and dark variants."
    question: How do I get JSON for automation or a README chart instead of a CSV?
publishDate: "2026-12-06"
tags:
  - github
  - star history
  - csv export
  - github api
  - pandas
  - repository analytics
title: How to export GitHub star history to CSV without a script
---

GitHub's own route is the aggregate endpoint `GET /repos/{owner}/{repo}/stargazers/history`, which returns weekly counts without identities, because the per-stargazer list is limited to admins and collaborators.**

Analysts, maintainers and devrel marketers often need star history for a repository they don't administer. The usual advice starts with a terminal, a token or a paid scraper, yet the job needs only star dates and day counts in a spreadsheet.

By the end you can download the file, read its columns, chart it in Sheets, Excel or pandas, and line up several repositories from the same day zero.

> **Key Takeaways**
> - Read the header row first: a per-period column needs a running sum before it charts as a growth curve.
> - Leave the latest row out of growth comparisons, and check each source's day edges before comparing series from different tools.
> - Align repositories by days since first star on the [compare view](https://gitdebt.com/compare) so launches share a day zero.
> - Read commit health in the same report before judging whether a repository is maintained, since stars only record what the crowd did.

## How do you export GitHub star history CSV files without a script?

1. Go to the [gitdebt report page](https://gitdebt.com/report) and enter `owner/repo`, or open `gitdebt.com/owner/repo` directly.
2. Enter a from date and a to date. Use a narrow window when you only need one launch period, which keeps the file short enough to scan by eye.

3. Pick CSV or JSON and download it. The JSON is also at `https://api.gitdebt.com/api/repos/OWNER/REPO/stars.json`, which suits a spreadsheet import or a notebook.
4. Open the file and read the header row before charting. Check the column names and whether the values are running totals or per-day additions, because a per-day column charted as cumulative draws the wrong curve.

To check the result, open the report for `facebook/react`, set a window covering one quarter and download the CSV. The file should contain one row per day in that window, with the first and last rows matching your two dates.

The series comes from GitHub's own star history. According to the [gitdebt methodology page](https://gitdebt.com/about), these are exact daily counts, net of unstars, back to the repository's creation.

GitHub's aggregate API endpoint works differently: it returns "aggregate stars by calendar week," a coarser bucket.

The export holds aggregate counts only. gitdebt stores star dates and day counts, never stargazer profiles; it does not flag stars as fake, real or suspicious, and it doesn't score accounts.

[Open the gitdebt report](https://gitdebt.com/report) for a repository you track and download its CSV.

## What do the rows hold, and where do the numbers stop being exact?

A star-history file pairs each time bucket (a day or a week) with a star count, and that count is either a running total or the stars added in the period. Mixing the two up is the error to avoid.

According to [one star-history API walkthrough](https://muddaser.com/github-star-history-api-curl-python-csv-chart/), GitHub's aggregate endpoint returns stars added per calendar week, so a running total comes from summing the buckets.

### What a row holds

A per-period column holds the stars added inside that bucket. [One open-source CLI](https://github.com/vitalio-sh/github-star-history-csv/blob/main/README.md) exports a `starsadded` column for this, so you can "compare weeks of growth" without calculating differences, plus a cumulative series for pandas.

A cumulative column holds the running total up to the end of that bucket. To get additions from it, subtract each row from the one before.

Bucket size and row order depend on the source. GitHub's endpoint groups by week and also gives a seven-value daily breakdown inside each week, so check the REST docs for the day order before you map those values to weekdays.

For any downloaded file, including one from gitdebt, read the header row for the exact column names and row order. Expect a date column and a star-count column, and don't assume which comes first or whether the oldest row leads.

### Where the numbers stop being exact

Run these checks on every file before you compare it with another:

- **Latest row:** it covers a period that is still open, so its count is partial and will rise. Leave it out of growth-rate comparisons, or label it as incomplete.
- **Bucket edges:** they vary between tools. Don't assume a boundary falls at UTC midnight, because a star near midnight can land in a different row, so check how each tool cuts its days.
- **Unstars:** they lower a running total. A series that ignores them can overstate the total, which is why counts net of unstars are the safer base for a cumulative column.

## How do you export GitHub star history CSV data with GitHub's own API?

GitHub's own export route is the aggregate stargazers history endpoint, because the list of individual stargazers is now restricted.

The [WarmStars guide](https://warmstars.com/guides/export-github-stargazers-csv) states that "Since June 30, 2026, GitHub limits that list to a repo’s admins and collaborators." For a repository you don't administer, that list is closed.

The replacement is `GET /repos/{owner}/{repo}/stargazers/history`. It "returns aggregate stars by calendar week plus a seven-value daily breakdown, without exposing individual stargazer identities," according to [one API walkthrough](https://muddaser.com/github-star-history-api-curl-python-csv-chart/).

1. Send the first request without a token. The same walkthrough says "Public repositories can be queried without authentication; fine-grained tokens for other accessible repositories need Metadata: read permission." If you use a token, grant only that permission, since public data needs no extra privilege.

```bash
curl -L \
  -H "Accept: application/vnd.github+json" \
  "https://api.github.com/repos/vitejs/vite/stargazers/history?per_page=$PER_PAGE&page=1"
```

2. Set `per_page` to the maximum listed in GitHub's REST docs for this endpoint, and read the page limits there rather than from memory. The largest page size cuts the number of calls.

3. Loop over `page` until a page returns fewer items than `per_page`. That short page is the last one; a script that stops after page 1 writes a partial file without raising an error.

4. Sum the weekly values into a cumulative column. Each item is a week's additions, so keep a running total and write one row per week with Python's `csv` module (columns such as `week`, `stars_added`, `cumulative`).

5. Check the file. It should hold a header row plus one row per week, with a cumulative column that never shrinks unless the source reports net unstars.

Read GitHub's REST rate-limit docs before you loop over many repositories. They give separate limits for authenticated and unauthenticated requests, and a token raises the ceiling for a long run.

In the API's weekly series, the latest week may be incomplete and week edges may not match UTC days. For daily counts without a script, use the gitdebt export.

Whichever route you take, export GitHub star history CSV files for every repository with the same method. A weekly file and a daily file will not line up row for row.

## How do you chart the file in Sheets, Excel or pandas?

You chart a star-history CSV by importing it as UTF-8, plotting the cumulative column, deriving additions and aligning each repository to its own first day. Any file works once you rename the placeholder columns (`date`, `cumulative`, `additions`) to match your header.

1. Import the file as UTF-8. In Google Sheets, choose File > Import, upload the CSV and keep the separator on comma. In Excel, choose Data > From Text/CSV and set the file origin to UTF-8. Check that the date column reads as dates, not text.

2. Select the date and cumulative columns, then insert a line chart. If the file holds only per-period values, add a running sum first: `=C2` in the first row, then `=D2+C3` filled down.

3. Derive additions with a helper column that subtracts yesterday's total from today's (`=B3-B2`). Leave the first row equal to its own value.

4. Align from day zero: add `=A2-$A$2` as a days-since-first-star column and use it as the chart's x-axis.

In pandas, the same procedure is a few lines:

```python
import pandas as pd

df = pd.read_csv("stars.csv", parse_dates=["date"])
df = df.sort_values("date")

# If the file holds cumulative totals:
df["additions"] = df["cumulative"].diff()
# If it holds per-period additions instead:
# df["cumulative"] = df["additions"].cumsum()

df["days_since_first"] = (df["date"] - df["date"].iloc[0]).dt.days
df.plot(x="days_since_first", y="cumulative")
```

To compare the first 90 days of `vuejs/core` and `sveltejs/svelte`, export one file per repository and run the snippet on each. Keep rows where `days_since_first` is 90 or less, then plot both series on one set of axes.

On calendar dates the two launches start at different points on the x-axis. On days since first star they start together, so their early growth can be read side by side.

The [gitdebt compare page](https://gitdebt.com/compare) builds this view without a spreadsheet.

## Should you read commit health next to the star numbers?

Yes: read commit health beside the star numbers, because a star CSV records what the crowd did and says nothing about whether a repository is maintained.

The [angular/angular report](https://gitdebt.com/angular/angular) shows the layout.

According to gitdebt's [about page](https://gitdebt.com/about), these readings are computed from a shallow clone of the git history, not from stars. A repository can show a steep star curve and a flat commit trend, and only the commits speak to upkeep.

Treat the readings as directional signals rather than verdicts. Ownership concentration shows where knowledge has pooled in a codebase; it is not a judgement about any person.

Read them in a fixed order so two repositories get the same treatment. Start with the commit trend and commit heatmap for maintenance, then ownership concentration for how concentrated authorship is. Finish with fix-labelled changes for repair load and TODO/FIXME movement for debt markers.

## Frequently asked questions

### What's the quickest way to export GitHub star history CSV files?

Open the repository's gitdebt report, set an optional date window and download the CSV or JSON. For raw GitHub data, call GET /repos/{owner}/{repo}/stargazers/history, which returns weekly counts without stargazer identities.

### Does the export show which stars are fake?

No. The export doesn't label any star as fake, real or suspicious, and gitdebt stores star dates and day counts, never stargazer profiles.

### How do I get JSON for automation or a README chart instead of a CSV?

Fetch https://api.gitdebt.com/api/repos/OWNER/REPO/stars.json after swapping in the repository's owner and name. For a README chart, gitdebt.com/badges has copy-paste star-history embeds with light and dark variants.

## Export GitHub star history CSV files and chart them

Open the [gitdebt report](https://gitdebt.com/report) for your repository, set the date window and download the CSV.

Chart the file next, plotting the cumulative column for the running total. To weigh the repository against its rivals, load them together on the [compare page](https://gitdebt.com/compare) and switch the axis to days since first star.

Maintainers can put the same series in a README with the [chart embeds on the badges page](https://gitdebt.com/badges). Each embed is a plain image URL, so it renders without JavaScript.

Before you adopt a dependency, open its report and check the commit trend beside the star curve.

## Sources

[GitHub Star History API: Curl, Python, CSV And Chart Guide](https://muddaser.com/github-star-history-api-curl-python-csv-chart/) · [How to export a GitHub stargazers list to CSV · WarmStars](https://warmstars.com/guides/export-github-stargazers-csv) · [Compare GitHub star history](https://gitdebt.com/compare) · [gitdebt methodology](https://gitdebt.com/about) · [github-star-history-csv/README.md at main ·…](https://github.com/vitalio-sh/github-star-history-csv/blob/main/README.md) · [README badges, star-history charts and embeds](https://gitdebt.com/badges)
