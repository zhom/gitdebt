---
title: "Shields.io badges for star growth and star rank"
metaTitle: "Shields.io badge: stars gained and GitHub rank"
description: "Two Shields.io badges with gitdebt data: the stars that a repository gained in a window of days, and its rank among all GitHub repositories."
updatedDate: "2026-12-30"
order: 7
faq:
  - question: "Why not use the star badge of Shields.io?"
    answer: "Use it for the total. Shields.io has no badge for the stars gained in a window or for the rank, so these two read the figures from gitdebt."
  - question: "What does the badge show when a repository gained no stars?"
    answer: "The total number of stars. The rank badge does the same for a repository that is not in the first 100,000."
  - question: "Can I change the colors and the style?"
    answer: "Yes. All parameters of Shields.io work: style, color, labelColor, label and logo."
  - question: "How often do the figures change?"
    answer: "Stars change within a few hours and the rank about once a day. Shields.io and GitHub keep a badge for some minutes on top of that."
related:
  - label: "All gitdebt badges and cards"
    href: "/badges"
  - label: "Badges for a GitHub README"
    href: "/blog/github-readme-badges"
  - label: "All integrations"
    href: "/integrations"
---

If your README already has a row of [Shields.io](https://shields.io/badges/endpoint-badge) badges, these two fit into it. Shields.io draws the badge and gitdebt gives the number, so the style, the size and the font stay the same as in the rest of the row.

## Stars gained in 30 days

<p><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fapi.gitdebt.com%2Fapi%2Frepos%2Fwithastro%2Fastro%2Fshield.json" height="20" width="180" alt="A Shields.io badge with the stars that withastro/astro gained in 30 days" /></p>

```markdown
[![Stars in 30 days](https://img.shields.io/endpoint?url=https%3A%2F%2Fapi.gitdebt.com%2Fapi%2Frepos%2FOWNER%2FREPO%2Fshield.json)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

Replace `OWNER` and `REPO` in both addresses. For another window, add `%3Fdays%3D7` after `shield.json`. The window can be 1 to 365 days.

## Rank among all repositories

<p><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fapi.gitdebt.com%2Fapi%2Frepos%2Fwithastro%2Fastro%2Fshield.json%3Fshow%3Drank" height="20" width="157" alt="A Shields.io badge with the GitHub star rank of withastro/astro" /></p>

```markdown
[![GitHub star rank](https://img.shields.io/endpoint?url=https%3A%2F%2Fapi.gitdebt.com%2Fapi%2Frepos%2FOWNER%2FREPO%2Fshield.json%3Fshow%3Drank)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

The rank counts the non-fork repositories on GitHub with more stars, plus one.

## Change the look

Add a Shields.io parameter in front of `url`, for example `style=for-the-badge&` or `color=blue&`. A `label` parameter changes the words on the left.

gitdebt also draws its own badges, cards and charts, with a light and a dark version of each. They are on the [badges page](/badges).
