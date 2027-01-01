<!--
embed-parity.md — the cross-language golden for gitdebt's README embed catalog.

What this is: every asset gitdebt can put in somebody else's README — for a
repository and for a profile — with the catalog metadata the /badges page and
the API's Markdown both read off it, and the exact snippet each one produces.

Two implementations render it: backend/src/agent_embeds.rs, asserted by
backend/tests/parity.rs, and frontend/src/lib/readme-embeds.ts, asserted by
frontend/scripts/embed-parity.test.mjs. Both compare byte for byte.

A diff here means the two implementations have drifted. Fix the drift: work out
which side is wrong and change that code. Do not regenerate this file to make a
test pass — that only lets the API and the /badges page disagree quietly.

Fixed inputs: slug OWNER/REPO, login LOGIN, site https://gitdebt.com,
api https://api.gitdebt.com.

Format, deliberately trivial to reproduce in any language:
  "# Repository assets — OWNER/REPO", then one section per asset in catalog
  order, then "# Profile assets — LOGIN" and its sections, then "# Rules" with
  EMBED_RULES as "- " bullets, one line each. An asset section is "## " + the
  asset id, a blank line, one "- key: value" line per catalog field, one
  "- url(FORMAT): " line per advertised format, a blank line, then the
  published snippet fenced in its own language. Sections are separated by one
  blank line and the file ends with a single newline.
-->

# Repository assets — OWNER/REPO

## badge-metrics

- name: Metrics badge
- purpose: Stars and forks in one chip, served from gitdebt's cache.
- placement: the badge row directly under the project title, alongside CI and license badges
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.png?metrics=stars,forks
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.webp?metrics=stars,forks

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="OWNER/REPO stars and forks" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

## badge-signal

- name: Earned signal badge
- purpose: One claim that the repository's data supports: actively maintained, community powered, star momentum, or contributor ready.
- placement: the badge row, only for signals the repository has earned
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=active
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.png?signal=active
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.webp?signal=active

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=active&theme=dark" />
    <img alt="OWNER/REPO actively maintained" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=active&theme=light" />
  </picture>
</a>
```

## badge-rank

- name: GitHub rank badge
- purpose: The repository's rank among all GitHub repositories by stars, or its star count until it is in the top 100,000.
- placement: the badge row, next to the metrics badge
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?type=rank
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.png?type=rank
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/badge.webp?type=rank

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?type=rank&theme=dark" />
    <img alt="OWNER/REPO GitHub star rank" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?type=rank&theme=light" />
  </picture>
</a>
```

## chart

- name: Star history
- purpose: The full cumulative star curve, served from Postgres.
- placement: a `## Star history` section near the bottom of the README, above License
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

## chart-robot

- name: Star history with a rider
- purpose: The star curve with the gitdebt robot on the pen. Its eyes turn to stars at each milestone.
- placement: the `## Star history` section, in place of the plain chart
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?pen=robot
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.png?pen=robot
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.webp?pen=robot
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.gif?pen=robot

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?pen=robot&theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?pen=robot&theme=dark&animate=1" />
    <img alt="OWNER/REPO star history, drawn by the gitdebt robot" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?pen=robot&theme=light&animate=1" />
  </picture>
</a>
```

## robot

- name: Star robot
- purpose: The gitdebt robot with the star count on its visor. It turns around once and counts up again.
- placement: the top of the README, under the title
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/robot.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/robot.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/robot.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO stars on the visor of the gitdebt robot" src="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=light&animate=1" />
  </picture>
</a>
```

## card

- name: Repository card
- purpose: Stars, forks, contributors, languages, and a 90-day sparkline in one panel.
- placement: an About or Project status section, or a docs-site sidebar
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/card.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/card.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/card.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO repository statistics" src="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

## usage

- name: Stars versus downloads
- purpose: Star growth against package-registry downloads, for projects that publish a package.
- placement: next to the star-history chart, when the project ships a package
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/usage.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/usage.webp

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg?theme=dark" />
    <img alt="OWNER/REPO stars versus package downloads" src="https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg?theme=light" />
  </picture>
</a>
```

## contributor-grid

- name: Clickable contributors
- purpose: The top contributors as tiles. Each tile links to that person's GitHub profile, names them, and turns by itself to show their commits and their last twelve months. The last tile invites the reader to contribute. Each URL addresses a rank, so the row changes with the ranking. Add a line for each further rank.
- placement: a Contributors or Thanks section
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.webp

```html
<p>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0" title="Contributor 1: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.svg?theme=dark&animate=1" /><img alt="OWNER/REPO contributor 1" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/0/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/1" title="Contributor 2: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/1/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/1/tile.svg?theme=dark&animate=1" /><img alt="OWNER/REPO contributor 2" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/1/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/2" title="Contributor 3: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/2/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/2/tile.svg?theme=dark&animate=1" /><img alt="OWNER/REPO contributor 3" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/2/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/3" title="Contributor 4: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/3/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/3/tile.svg?theme=dark&animate=1" /><img alt="OWNER/REPO contributor 4" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/3/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/4" title="Contributor 5: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/4/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/4/tile.svg?theme=dark&animate=1" /><img alt="OWNER/REPO contributor 5" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/4/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/you" title="See where to start"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/you/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/you/tile.svg?theme=dark&animate=1" /><img alt="You?" src="https://api.gitdebt.com/api/repos/OWNER/REPO/contributors/you/tile.svg?theme=light&animate=1" width="128" /></picture></a>
</p>
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">Contributors on gitdebt</a>
```

## panel

- name: Tabbed panel
- purpose: Stars, commits and people in one place. A click on a name opens that chart and closes the others, with no script.
- placement: a Project activity section, in place of separate charts
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/chart.gif

```html
<details name="gitdebt" open>
<summary><b>Stars</b></summary>
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
</details>
<details name="gitdebt">
<summary><b>Commits</b></summary>
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO commit skyline" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&animate=1" />
  </picture>
</a>
</details>
<details name="gitdebt">
<summary><b>People</b></summary>
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO top contributors" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&animate=1" />
  </picture>
</a>
</details>
```

## heatmap

- name: Commit skyline
- purpose: The last 52 weeks, one column for each day, the busiest in red.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO commit skyline" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&animate=1" />
  </picture>
</a>
```

## commit-trend

- name: Commits per month
- purpose: Commits per month as solid columns, the busiest in red.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO commit trend" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=light&animate=1" />
  </picture>
</a>
```

## contributors

- name: Contributors
- purpose: Everyone who made a commit, the most active first.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO contributors" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light&animate=1" />
  </picture>
</a>
```

## bus-factor

- name: Top contributors
- purpose: The people who write the most commits, each on their own column.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO top contributors" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&animate=1" />
  </picture>
</a>
```

## lines

- name: Language activity
- purpose: Lines of code by language across the analyzed history.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO language activity" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=light&animate=1" />
  </picture>
</a>
```

## top-files

- name: File change frequency
- purpose: The files the most commits touch, dependency manifests excluded.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO file change frequency" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=light&animate=1" />
  </picture>
</a>
```

## bug-magnets

- name: Fix-labelled changes
- purpose: Files most often touched by commits whose message reads like a fix.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO fix-labelled changes" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=light&animate=1" />
  </picture>
</a>
```

## todo-trend

- name: TODO/FIXME movement
- purpose: The running count of TODO and FIXME markers across the analyzed commits.
- placement: a Project health or Contributing section
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.webp
- url(gif): https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.gif

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO recent TODO and FIXME movement" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=light&animate=1" />
  </picture>
</a>
```

## og

- name: Social preview
- purpose: A 1200x630 PNG for link unfurls on social platforms and chat apps.
- placement: a docs-site `og:image` meta tag, not the README
- group: social
- themed: false
- formats: png, webp
- url(png): https://api.gitdebt.com/api/repos/OWNER/REPO/og.png
- url(webp): https://api.gitdebt.com/api/repos/OWNER/REPO/og.webp

```markdown
[![OWNER/REPO on gitdebt](https://api.gitdebt.com/api/repos/OWNER/REPO/og.png)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

# Profile assets — LOGIN

## card

- name: Profile card
- purpose: Photo, stars, commits, languages, and the star history of all public repositories in one panel.
- placement: the top of a profile README, under the introduction
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/card.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/card.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/card.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/card.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=dark&animate=1" />
    <img alt="LOGIN on GitHub" src="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

## helped

- name: Projects you helped build
- purpose: Other people's projects with your commits in them, as tiles. Each tile opens the repository and turns by itself to show your commits and your last twelve months. Each URL addresses a rank, so the row changes with your work.
- placement: a profile README, under a `## Projects I helped build` heading
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.webp

```html
<p>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/0" title="Project 1: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 1" src="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/1" title="Project 2: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 2" src="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/2" title="Project 3: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 3" src="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/3" title="Project 4: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/3/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/3/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 4" src="https://api.gitdebt.com/api/users/LOGIN/helped/3/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/4" title="Project 5: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/4/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/4/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 5" src="https://api.gitdebt.com/api/users/LOGIN/helped/4/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/5" title="Project 6: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/5/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/5/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 6" src="https://api.gitdebt.com/api/users/LOGIN/helped/5/tile.svg?theme=light&animate=1" width="128" /></picture></a>
</p>
<a href="https://gitdebt.com/LOGIN?ref=readme">LOGIN on gitdebt</a>
```

## early

- name: There early
- purpose: The star curve of a project that grew after your first commit in it, with that commit flagged at the star count of its day.
- placement: a profile README, below the card
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/stats/early.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/stats/early.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/stats/early.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/stats/early.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=dark&animate=1" />
    <img alt="A project LOGIN joined early" src="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&animate=1" />
  </picture>
</a>
```

## crew

- name: People you build with
- purpose: The people with commits in the same projects, as tiles. Each tile opens that person's gitdebt page. Each URL addresses a rank.
- placement: a profile README, under a `## People I build with` heading
- group: headline
- themed: true
- formats: svg, png, webp
- url(svg): https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.webp

```html
<p>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/0" title="Person 1: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 1" src="https://api.gitdebt.com/api/users/LOGIN/crew/0/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/1" title="Person 2: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/1/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/1/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 2" src="https://api.gitdebt.com/api/users/LOGIN/crew/1/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/2" title="Person 3: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/2/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/2/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 3" src="https://api.gitdebt.com/api/users/LOGIN/crew/2/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/3" title="Person 4: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/3/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/3/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 4" src="https://api.gitdebt.com/api/users/LOGIN/crew/3/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/4" title="Person 5: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/4/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/4/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 5" src="https://api.gitdebt.com/api/users/LOGIN/crew/4/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/crew/5" title="Person 6: open their gitdebt page"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/5/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/crew/5/tile.svg?theme=dark&animate=1" /><img alt="LOGIN builds with 6" src="https://api.gitdebt.com/api/users/LOGIN/crew/5/tile.svg?theme=light&animate=1" width="128" /></picture></a>
</p>
<a href="https://gitdebt.com/LOGIN?ref=readme">LOGIN on gitdebt</a>
```

## repositories

- name: Repositories as blocks
- purpose: Your most starred repositories as cubes. The volume of a cube is its stars.
- placement: a profile README, in place of a trophy widget
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/stats/repositories.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/stats/repositories.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/stats/repositories.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=dark&animate=1" />
    <img alt="LOGIN repositories by stars" src="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&animate=1" />
  </picture>
</a>
```

## chart

- name: Aggregate star history
- purpose: One curve summing star growth across every public repository owned.
- placement: a profile README, below the card
- group: headline
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/chart.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/chart.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/chart.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/chart.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=dark&animate=1" />
    <img alt="Aggregate star history across LOGIN's public repositories" src="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

## contributions

- name: Contribution footprint
- purpose: Authored work in owned projects versus other people's projects.
- placement: a profile README, in place of a contribution-count widget
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/stats/contributions.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/stats/contributions.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/stats/contributions.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=dark&animate=1" />
    <img alt="LOGIN contribution footprint" src="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=light&animate=1" />
  </picture>
</a>
```

## languages

- name: Language footprint
- purpose: Lines of code by language across every analyzed owned repository.
- placement: a profile README, next to the contribution footprint
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/stats/languages.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/stats/languages.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/stats/languages.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=dark&animate=1" />
    <img alt="LOGIN language footprint" src="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=light&animate=1" />
  </picture>
</a>
```

## commit-activity

- name: Commit activity
- purpose: Every commit of the last 52 weeks, summed across owned repositories.
- placement: a profile README, as the activity strip
- group: health
- themed: true
- formats: svg, png, webp, gif
- url(svg): https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg
- url(png): https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.webp
- url(gif): https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.gif

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=dark&animate=1" />
    <img alt="LOGIN commit activity" src="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=light&animate=1" />
  </picture>
</a>
```

## og

- name: Social preview
- purpose: A 1200x630 PNG for link unfurls.
- placement: a personal site's `og:image` meta tag
- group: social
- themed: false
- formats: png, webp
- url(png): https://api.gitdebt.com/api/users/LOGIN/og.png
- url(webp): https://api.gitdebt.com/api/users/LOGIN/og.webp

```markdown
[![LOGIN on gitdebt](https://api.gitdebt.com/api/users/LOGIN/og.png)](https://gitdebt.com/LOGIN?ref=readme)
```

# Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.
