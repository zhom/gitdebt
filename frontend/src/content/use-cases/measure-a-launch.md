---
title: "Measure what a launch did for your GitHub stars"
metaTitle: "Measure a launch in GitHub stars"
description: "See how many stars a Show HN, Product Hunt or release post brought, day by day, and compare the weeks after it with the weeks before."
updatedDate: "2026-12-30"
order: 3
faq:
  - question: "How exact are the numbers for each day?"
    answer: "They come from GitHub's own star history: for each day, the number of people who starred the repository then and still do. A person who removes the star disappears from the count."
  - question: "Can I see who starred the repository?"
    answer: "No. gitdebt stores the count for each day and no names."
  - question: "When do the stars of today appear?"
    answer: "gitdebt refreshes repositories in the background and when somebody opens the report. Look again on the next day for a complete number."
  - question: "How large is a normal launch spike?"
    answer: "In 3,607 repositories with 1,000 or more stars, the busiest seven days brought 7.7% of all stars in the median case."
related:
  - label: "GitHub star statistics"
    href: "/research/github-star-statistics"
  - label: "How to read GitHub star spikes"
    href: "/blog/github-star-spikes"
  - label: "How to export star history"
    href: "/guides/export-star-history"
---

After a launch, the total star count says little. Read the stars of each day: how high the launch day was, how fast the number fell, and whether the level after it is higher than before.

## Before the launch

Note the average stars per day of the last 30 days. The report of your repository shows the stars of the last 30 and 90 days. This is the level that you compare with later.

## On the launch day and after

1. Open the report and select one month on the chart.
2. Point at a day to read its stars, or use the arrow keys to go from day to day.
3. Write down which post went out on which day. A curve cannot tell you the source of a star.

To get a message when the repository passes a star milestone, start a workflow with the [n8n trigger](/integrations/n8n).

A second, smaller rise some days later is often a newsletter or a video that picked up the first post.

## Two weeks later

Compare the average stars per day of this week with the note from before the launch. If the number is back at the old level, the launch brought visitors once. If it is higher, something still sends people: a search result, a listing or a mention in another README.

## Share the result

Set the dates in the image address to show only the launch window:

```text
https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?from=2026-11-01&to=2026-11-30&rebase=1
```

`rebase=1` starts the count at zero on the first day, so the chart shows the stars gained in the window. For your own analysis, download the days as [CSV](/guides/export-star-history).
