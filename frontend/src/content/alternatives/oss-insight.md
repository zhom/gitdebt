---
title: "OSS Insight alternatives after the shutdown"
metaTitle: "OSS Insight alternatives"
description: "OSS Insight shut down on December 4, 2026. See which tool replaces each part: README widgets, star history, repository comparison, rankings and SQL."
updatedDate: "2026-12-30"
order: 2
faq:
  - question: "Is OSS Insight still online?"
    answer: "Only as a read-only archive. The analysis pages, the Data Explorer and the public API stopped on December 4, 2026."
  - question: "What happens to OSS Insight widgets in a README?"
    answer: "They show their last snapshot and do not update. Replace the image address to get live data again."
  - question: "Can I still get the OSS Insight data?"
    answer: "Yes. OSS Insight publishes the GitHub events up to November 30, 2026 as a free download on Hugging Face."
  - question: "Does gitdebt have a SQL explorer?"
    answer: "No. gitdebt has a JSON and CSV API for each repository. For SQL over all of GitHub, load the OSS Insight dataset into your own database."
related:
  - label: "Fix the images in a README"
    href: "/fix"
  - label: "GitHub star leaderboard"
    href: "/leaderboard"
  - label: "How to get repository stats from an API"
    href: "/guides/repository-stats-api"
---

No single tool replaces all of OSS Insight. gitdebt covers the README widgets, star history, repository comparison and star rankings. For questions in SQL you need the dataset that OSS Insight left online.

## Find the replacement for each part

| OSS Insight part | Replacement |
| --- | --- |
| Star history widget | gitdebt [star history image](/guides/add-star-history-chart-to-readme) |
| Contributor widget | gitdebt [contributor image](/guides/show-contributors-in-readme) |
| Repository analysis page | The gitdebt report, for example [facebook/react](/facebook/react) |
| Compare two repositories | gitdebt [comparison](/compare), up to eight repositories |
| Collections and rankings | gitdebt [categories](/compare#categories) and [leaderboard](/leaderboard) |
| Developer pages | gitdebt profile pages, at `gitdebt.com/LOGIN` |
| Data Explorer and SQL | The OSS Insight dataset on [Hugging Face](https://huggingface.co/datasets/ossinsight/github-events) |
| Stars by country and company | No equivalent in gitdebt, which does not store who starred a repository |

## Replace the widgets in your README

The [README fixer](/fix) reads a README, finds the images that no longer load, and gives you the changed file or a patch. A widget that still shows its last snapshot counts as a working image, so replace that one by hand:

```markdown
[![Star history of OWNER/REPO](https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

For the contributor widget, change `chart.svg` to `stats/contributors.svg`.

## Move API calls

OSS Insight's public API has stopped. gitdebt answers these without a key:

```bash
curl https://api.gitdebt.com/api/repos/OWNER/REPO/stars.json
curl https://api.gitdebt.com/api/repos/OWNER/REPO/health.json
```

`stars.json` has the stars of each day since the repository was created. `health.json` has commits by month and the number of people behind half of the commits. Neither has issues or pull requests.
