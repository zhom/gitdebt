---
description: Want Vite vs webpack GitHub stars? Read each total on its repository page, then compare both from the first star, since webpack is older. Get the steps.
faq:
  - answer: No. OSSInsight has shut down, and its analysis pages, Data Explorer and public API are no longer available. Read vitejs/vite and webpack/webpack on their GitHub pages, or use a star-history tool that names its source.
    question: Can I still use OSSInsight to compare Vite and webpack stars?
  - answer: A star count can't answer that. gitdebt does not flag stars as fake, real or suspicious, and it does not score accounts. Compare the star curve with commits and downloads instead.
    question: Are some of the stars on these repositories fake?
  - answer: "Use the stargazers listing in GitHub's REST API for starring, with the media type that includes a timestamp of when each star was created. The documentation page gives the exact request format."
    question: How do I get star dates from the GitHub API?
publishDate: "2026-12-13"
tags:
  - vite
  - webpack
  - github stars
  - build tools
  - star history
  - open source maintenance
title: How to compare vite vs webpack GitHub stars from the first star
---

Read the current star totals on the `vitejs/vite` and `webpack/webpack` repository pages, because they change daily. The two projects started in different years, so compare them from each repository's first star.

Two totals for the same repository can both be right when each was read on a different day.

> **Key Takeaways**
> - A star is a bookmark. It doesn't record installs or quality.
> - Read stars, commits and npm downloads as three separate signals.
> - Vite 8 moved to Rolldown and Oxc, so your `package.json` version decides which engine builds your project.

## Vite vs webpack GitHub stars: which repository has more?

![An isometric illustration compares two futuristic machines processing glowing cubes, producing streams of digital stars.](https://api.birchseek.com/m/_H3iUNdNYQRSuXqTzNM1V9mJI6uUmLHy.webp)

| Criterion | vitejs/vite | webpack/webpack |
| --- | --- | --- |
| Stars | see the repository page | see the repository page |
| Dev approach | Source served over native ES modules | Dependency graph, bundled |
| Bundling engine | Rolldown and Oxc (Vite 8) | webpack's own bundler |

The [webpack documentation](https://webpack.js.org/concepts/) says that when it processes an application it "builds a dependency graph".A star count says nothing about which approach fits your project.

The [Vite 8 announcement](https://vite.dev/blog/announcing-vite8) on the Vite blog describes Rolldown and the Oxc toolchain replacing esbuild in development and Rollup in production.

The [gitdebt compare page](https://gitdebt.com/compare) puts both repositories on one set of axes, aligned from each one's first star. [How gitdebt works](https://gitdebt.com/about) explains how a star series is read and dated.

- Best for vitejs/vite: new projects that want a dev server serving source over native ES modules.
- Best for webpack/webpack: existing projects already built around its dependency-graph configuration, loaders and plugins.

## Why do Vite and webpack star totals mislead?

A star records interest, and webpack has had years longer to collect them.

[GitHub Docs on starring](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) describes starring as a way to "keep track of projects you find interesting". It doesn't count installs, builds or deployments.

[webpack's release history on GitHub](https://github.com/webpack/webpack/releases) begins in 2012, while Vite's begins in 2020. A lifetime total for webpack therefore includes about eight more years.

The [GitHub REST API for starring](https://docs.github.com/en/rest/activity/starring) exposes when each star was created, which is what makes a curve from the first star possible. [gitdebt's methodology page](https://gitdebt.com/about) states that gitdebt reads GitHub's own star history, net of unstars, and each chart names its source and coverage date.

To read the two curves from the same start:

1. Open the build tools field at `gitdebt.com/compare/build-tools`, or the head-to-head page at `gitdebt.com/vs/vitejs/vite/webpack/webpack`.
2. Switch the axis from calendar date to days since first star.
3. Choose linear or log scale. Log makes a young and an old repository easier to read together.
4. Compare the first 90 days of each curve.

The curves keep moving, so read them on the day you decide.

## How do you tell if a build tool is still maintained?

A maintained build tool is one whose commits, releases and issue handling keep moving. Check three separate sources in order.

| Signal | What it records | Its limit |
| --- | --- | --- |
| Stars | Who bookmarked the repository | Says nothing about use, quality or upkeep |
| Commits | What the maintainers did | A directional signal, not a verdict |
| npm downloads | What got installed | Includes automated installs |

1. Read the star history shape. Look at the curve for `vitejs/vite` and `webpack/webpack`: a steady climb, a flat stretch, or a one-day jump.

2. Check maintenance and ownership from commits. Open the reports at `gitdebt.com/vitejs/vite` and `gitdebt.com/webpack/webpack` for the commit trend, maintenance and ownership readings, then open each GitHub releases page and issues tab for release dates and open issues.

 These signals are directional. Ownership shows where knowledge has pooled in a codebase and does not judge any person.

3. Compare adoption through downloads. Read the weekly downloads on the npm registry pages for `vite` and `webpack`. They don't measure satisfaction.

To run a different tool through the same checks, enter its `owner/repo` in the [gitdebt report form](https://gitdebt.com/report).

## Frequently asked questions

### Can I still use OSSInsight to compare Vite and webpack stars?

No. According to its [Vite and webpack comparison page](https://ossinsight.io/compare/vitejs/vite/webpack/webpack), OSSInsight has shut down, and its analysis pages, Data Explorer and public API are no longer available. Read `vitejs/vite` and `webpack/webpack` on their GitHub pages, or use a star-history tool that names its source.

### Are some of the stars on these repositories fake?

A star count can't answer that. gitdebt doesn't flag stars as fake, real or suspicious, and it doesn't score accounts. Compare the star curve with commits and downloads instead.

### How do I get star dates from the GitHub API?

[GitHub's REST API documentation for starring](https://docs.github.com/en/rest/activity/starring) covers listing stargazers and describes a media type that includes a timestamp of when each star was created. That page gives the exact request format.

## Compare the Vite and webpack star curves yourself

Open the [Vite and webpack head-to-head](https://gitdebt.com/vs/vitejs/vite/webpack/webpack) on gitdebt and switch the axis to days since first star.

Then open the [`vitejs/vite`](https://gitdebt.com/vitejs/vite) and [`webpack/webpack`](https://gitdebt.com/webpack/webpack) reports for the commit trend and stars versus downloads.

To show the same star history in your own README, copy a snippet from the [badges page](https://gitdebt.com/badges).

## Sources

[Concepts | webpack](https://webpack.js.org/concepts/) · [Vite 8 is out! | Vite](https://vite.dev/blog/announcing-vite8) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [Releases · webpack/webpack](https://github.com/webpack/webpack/releases) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [vitejs/vite vs webpack/webpack — GitHub Comparison |…](https://ossinsight.io/compare/vitejs/vite/webpack/webpack)
