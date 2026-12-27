---
description: "Chroma vs Qdrant GitHub stars: who leads? Qdrant is ahead of Chroma as of 2026-11-23. Learn to check both star histories by date and days since first star."
faq:
  - answer: "No. For either repository, gitdebt does not flag stars as fake, real, or suspicious, and it doesn't score individual accounts. Read the star count beside commit history, since stars show interest and commits show what maintainers did."
    question: Can gitdebt show fake stars for Chroma or Qdrant?
  - answer: Neither wins outright. In one curveindex comparison of vector tools, a different tool leads on each metric. Download counts also include CI and automated installs, so they can overstate real users.
    question: Are package downloads a better signal than stars?
  - answer: No. Each repository keeps its own count, so a client or SDK repository adds nothing to chroma-core/chroma or qdrant/qdrant.
    question: Do client repositories add to the star totals?
publishDate: "2026-12-07"
tags:
  - chroma
  - qdrant
  - github stars
  - vector databases
  - open source health
title: How to compare chroma vs qdrant GitHub stars in 6 steps
updatedDate: "2026-12-17"
---

On GitHub stars, qdrant/qdrant leads chroma-core/chroma, per the [dreaming.press comparison](https://dreaming.press/compare/chroma-vs-qdrant) verified on 2026-12-16. A star lead measures interest and says nothing about which project is better maintained. For exact counts on a date you choose, read a dated chart on [gitdebt's compare page](https://gitdebt.com/compare).

The star figures you find for `chroma-core/chroma` and `qdrant/qdrant` don't match from one page to the next. A count only means something next to the day it was read.

> **Key Takeaways**
> - Client and SDK repositories carry their own star counts, separate from `chroma-core/chroma` and `qdrant/qdrant`.
> - gitdebt's [equal-start view](https://gitdebt.com/compare) aligns curves to days since first star.
> - Download order and star order can differ: [one curveindex comparison](https://www.curveindex.com/posts/compare-chroma-vs-qdrant-python-vs-weaviate-python-vs-pinecone-python-2026-11-23/) found a different tool leading each metric.
> - Maintenance, ownership, repair load and debt markers come from commit history.

## Which has more GitHub stars, chroma-core/chroma or qdrant/qdrant?

`qdrant/qdrant` has more GitHub stars than `chroma-core/chroma`, as of the comparison verified on 2026-12-16. The [dreaming.press comparison](https://dreaming.press/compare/chroma-vs-qdrant), verified on 2026-11-23, says "Qdrant leads Chroma vs Qdrant by community traction."

![Illustration for Which has more GitHub stars, chroma-core/chroma or qdrant/qdrant?](https://api.birchseek.com/m/0Kbmh3MxJYXXHPlQ9moCg9lPmoDXlQyF.webp)

| | `chroma-core/chroma` | `qdrant/qdrant` |
| --- | --- | --- |
| Repository slug | `chroma-core/chroma` | `qdrant/qdrant` |
| Star lead, verified 2026-12-16 | Behind | Ahead |
| License listed | Apache-2.0 | Apache-2.0 |

The [opensourcedex comparison](https://opensourcedex.com/compare/qdrant-vs-chroma) lists both projects under Apache-2.0. Each repository's `LICENSE` file holds the exact terms.

The calendar-date view plots each repository's stars against calendar dates. The days-since-first-star view (equal-start growth) removes the difference in repository age.

Client and SDK repositories, such as a Python client, have their own star counts.

To check the lead yourself, open the head-to-head at `gitdebt.com/vs/chroma-core/chroma/qdrant/qdrant`, or add both repositories to the `vector-databases` field through the [gitdebt compare page](https://gitdebt.com/compare). Read the curves by calendar date first, then by days since first star. Compare the first 90 days.

## What do chroma vs qdrant GitHub stars actually tell you?

They tell you how many people bookmarked each repository. [GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) says you can star repositories "to keep track of projects you find interesting and discover related content in your news feed."

A star doesn't measure usage, code quality or how actively maintainers work.

Stars record what the crowd did, and commit history records what the maintainers did.

[GitHub's REST API documentation for starring](https://docs.github.com/en/rest/activity/starring) covers a `application/vnd.github.star+json` media type, which returns the time each star was given. Tools can draw a history by date from it.

According to [gitdebt's methodology page](https://gitdebt.com/about), gitdebt stores star dates and day counts only, never stargazer profiles.

Downloads add a third view. [curveindex compared Chroma](https://www.curveindex.com/posts/compare-chroma-vs-qdrant-python-vs-weaviate-python-vs-pinecone-python-2026-11-23/) with the Qdrant, Weaviate and Pinecone Python packages and reported that "a different tool leads on each metric."

Download counts also include machines. If a CI job runs `pip install` on every push and a team pushes 40 times a day, that's 40 downloads from one team.

The arXiv paper ["4.5 Million (Suspected) Fake Stars in GitHub"](https://arxiv.org/abs/2412.13459) puts "Suspected" in its title, which marks its findings as inferred. The paper makes no claim about Chroma or Qdrant.

gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts.

## How do you check chroma vs qdrant GitHub stars yourself?

Open a gitdebt report for each repository, then place both on one chart.

1. Open the report page, enter `chroma-core/chroma`, then repeat for `qdrant/qdrant`. Type the full owner/repo slug.
2. Open the [compare view](https://gitdebt.com/compare) and add both repositories, so two lines sit on one set of axes.
3. Switch the axis from calendar date to days since first star. Both lines now start at day 0.
4. Set the date window by entering a from date and a to date. Both dates are inclusive, so write down the end date you chose.
5. Switch the scale from linear to log.
6. Export CSV or JSON and keep the file with your window dates.

Next, read the four health readings below the chart. [gitdebt's about page](https://gitdebt.com/about) says they are computed from "a shallow clone" of the git history.

Maintenance is recent commit activity. Ownership is how few contributors write half the commits, and it doesn't judge any person. Repair load is the fix-labelled share of changes. Debt markers are TODO/FIXME movement.

[Open the gitdebt report for both repositories](https://gitdebt.com/report) and run the six steps.

## Frequently asked questions

### Can gitdebt show fake stars for Chroma or Qdrant?

No. For either repository, gitdebt does not flag stars as fake, real, or suspicious, and it doesn't score individual accounts, as its [methodology page](https://gitdebt.com/about) states. Read the star count beside commit history, since stars show interest and commits show what maintainers did.

### Are package downloads a better signal than stars?

Neither wins outright. In one [curveindex comparison of vector tools](https://www.curveindex.com/posts/compare-chroma-vs-qdrant-python-vs-weaviate-python-vs-pinecone-python-2026-11-23/), a different tool leads on each metric. Download counts also include CI and automated installs, so they can overstate real users.

### Do client repositories add to the star totals?

No. Each repository keeps its own count, so a client or SDK repository adds nothing to `chroma-core/chroma` or `qdrant/qdrant`.

## Read chroma vs qdrant GitHub stars in a gitdebt report

Start from the gitdebt [home page lookup](https://gitdebt.com/) with either slug, and read the commit readings beside the curve.

To see how other fields compare, the [star velocity leaderboard](https://gitdebt.com/leaderboard) ranks repositories by recent star gains.

## Sources

[Chroma vs Qdrant: which to use (live data) — dreaming.press](https://dreaming.press/compare/chroma-vs-qdrant) · [Compare GitHub star history](https://gitdebt.com/compare) · [Qdrant Python Client vs Chroma: downloads and stars differ](https://www.curveindex.com/posts/compare-chroma-vs-qdrant-python-vs-weaviate-python-vs-pinecone-python-2026-11-23/) · [Qdrant vs Chroma comparison, opensourcedex](https://opensourcedex.com/compare/qdrant-vs-chroma) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [4.5 Million (Suspected) Fake Stars in GitHub](https://arxiv.org/abs/2412.13459)
