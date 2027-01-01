<!--
prompt-parity.md — the cross-language golden for the "Ask an agent" prompt.

What this is: the complete prompt gitdebt hands a coding agent, rendered in
every state that changes it — a repository with nothing measured, one with a
complete star history, one whose curve is historical star activity (with and
without a resolved total), and a profile with and without measured totals.

Two implementations render it: backend/src/agent_prompt.rs, asserted by
backend/tests/parity.rs, and frontend/src/lib/agent-prompt.ts, asserted by
frontend/scripts/embed-parity.test.mjs. Both compare byte for byte. The
frontend copy still backs the clipboard button while the Rust copy is what the
API serves, so a sentence reworded on one side and not the other would ship two
different prompts for the same repository.

A diff here means the two implementations have drifted. Fix the drift: work out
which side is wrong and change that code. Do not regenerate this file to make a
test pass.

Fixed inputs, no wall clock anywhere: site https://gitdebt.com,
api https://api.gitdebt.com, login LOGIN, and a synthetic star history of 600
daily points of +3 stars from 2013-03-09 followed by 90 daily points of +30.
OWNER/REPO is the placeholder slug, which is what selects the "resolve the
repository" opening; owner/repo is a resolved slug, the only way to reach the
other branch.

Format: one "===== BEGIN <label> =====" / "===== END <label> =====" pair per
rendered prompt with the prompt verbatim in between, blocks separated by one
blank line, single trailing newline.
-->

===== BEGIN repo OWNER/REPO — nothing measured =====
# Add gitdebt analytics to the project's README

gitdebt (https://gitdebt.com) turns public GitHub data into plain image URLs: star history, a metrics badge, and repository-health charts. The URLs below are live and point at this project.

## Step 0: resolve the repository

Run `git remote get-url origin` and take the `owner/repo` slug from it. Replace every `OWNER/REPO` below with that slug, lowercased. If the remote is not a public GitHub repository, stop and say so: gitdebt only serves public repositories.

## Numbers

Do not write statistics into the README by hand, because they go stale. The images below update from live data. If you need a figure for prose, read it from https://api.gitdebt.com/api/repos/OWNER/REPO/health.json.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/OWNER/REPO/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/OWNER/REPO

## What to add

Paste these snippets as they are. They have light and dark variants and alt text.

### 1. Metrics badge: the badge row directly under the project title, alongside CI and license badges

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="OWNER/REPO stars and forks" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

### 2. Star history: a `## Star history` section near the bottom of the README, above License

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

Give it a `## Star history` heading if the README has none.

### 3. Repository card (optional): an About or Project status section, or a docs-site sidebar

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO repository statistics" src="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. Repository-health charts (optional)

Each of these is the same `<picture>` shape as above, with a different path. Add at most two, in a Project health or Contributing section. More of them clutter the page and slow it down.

- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg` (Commit skyline): The last 52 weeks, one column for each day, the busiest in red.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg` (Commits per month): Commits per month as solid columns, the busiest in red.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg` (Contributors): Everyone who made a commit, the most active first.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg` (Top contributors): The people who write the most commits, each on their own column.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg` (Language activity): Lines of code by language across the analyzed history.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg` (File change frequency): The files the most commits touch, dependency manifests excluded.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg` (Fix-labelled changes): Files most often touched by commits whose message reads like a fix.
- `https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg` (TODO/FIXME movement): The running count of TODO and FIXME markers across the analyzed commits.

### 5. Earned signal badge (optional)

Fetch `https://api.gitdebt.com/api/repos/OWNER/REPO/earned-badges.json` first. It returns one entry per signal with an `earned` boolean. Publish only the signals where `earned` is `true`. Any other signal shows the metrics badge, which repeats the badge row.

Badge URL shape: `https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=SIGNAL&theme=dark`, where `SIGNAL` is `active`, `community`, `momentum`, or `contributor-ready`.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## If the project already shows a star-history chart

Replace it in place. Keep the heading and prose around it, and swap only the image and its link. Do not stack a second chart underneath. Search the repository for these markers:

- `star-history.com`
- `api.star-history.com`
- `starchart.cc`
- `stars.medv.io`
- `seladb/starhistory`

## Where else to look

- README.md at the repository root
- docs/index.md, docs/README.md, or a docs-site landing page
- website/ or site/ landing content, if the project publishes one
- CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining
- profile/README.md, when the checkout is the account's `.github` repository, which is where an organization profile README lives

Change a file only where the addition belongs.

## Tuning

Query parameters, if the defaults do not fit:

- `theme=light|dark` (every SVG and raster asset): Bakes that palette into the output. Default is light.
- `animate=1` (SVG charts, cards, and badges): Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.
- `ground=1` (SVG charts): Paints the sheet's own background, for a page whose theme is unknown.
- `from=YYYY-MM-DD&to=YYYY-MM-DD` (star-history charts): Inclusive date window. An invalid or inverted range is a 400.
- `rebase=1` (star-history charts): Starts every series at zero, so projects of different ages compare fairly.
- `type=date|timeline` (star-history charts): Calendar dates, or days since the first star.
- `log=1` (star-history charts): Logarithmic y axis.
- `pen=robot` (/chart.svg of one repository): Puts the gitdebt robot on the curve.
- `repos=owner/repo,owner/repo` (/api/chart.svg): Overlays several repositories on one chart.
- `metrics=stars,forks,downloads` (/badge.svg): Chooses the chips and their order. `downloads` needs a published package.
- `signal=active|community|momentum|contributor-ready` (/badge.svg): Shows one signal, or the metrics badge while the repository does not hold it.
- `hide_border=1, hide_title=1, card_width=N` (/card.svg): Trims the card for tight layouts.

## Finish

1. Request each URL you added and confirm it answers 200 with an image content type.
2. Confirm every image is wrapped in the link with `?ref=readme` and carries alt text.
3. Confirm you changed nothing else: no reformatting, no reflowed prose, no reordered badges.
4. Report what you added and where, and link the full report: https://gitdebt.com/OWNER/REPO
===== END repo OWNER/REPO — nothing measured =====

===== BEGIN repo owner/repo — complete star history =====
# Add gitdebt analytics to the owner/repo README

gitdebt (https://gitdebt.com) turns public GitHub data into plain image URLs: star history, a metrics badge, and repository-health charts. The URLs below are live and point at this project.

## What gitdebt has measured

- 4,500 GitHub stars (+2,700 in 90 days, +900 in 30), running ahead of its lifetime pace.
- Star history begins Mar 2013.

If you write prose around the images, use only these numbers. Check them at https://api.gitdebt.com/api/repos/owner/repo/health.json and https://api.gitdebt.com/api/repos/owner/repo/stars.json.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/owner/repo/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/owner/repo

## What to add

Paste these snippets as they are. They have light and dark variants and alt text.

### 1. Metrics badge: the badge row directly under the project title, alongside CI and license badges

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="owner/repo stars and forks" src="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

### 2. Star history: a `## Star history` section near the bottom of the README, above License

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=dark&animate=1" />
    <img alt="owner/repo star history" src="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

Give it a `## Star history` heading if the README has none.

### 3. Repository card (optional): an About or Project status section, or a docs-site sidebar

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=dark&animate=1" />
    <img alt="owner/repo repository statistics" src="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. Repository-health charts (optional)

Each of these is the same `<picture>` shape as above, with a different path. Add at most two, in a Project health or Contributing section. More of them clutter the page and slow it down.

- `https://api.gitdebt.com/api/repos/owner/repo/stats/heatmap.svg` (Commit skyline): The last 52 weeks, one column for each day, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/commit-trend.svg` (Commits per month): Commits per month as solid columns, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/contributors.svg` (Contributors): Everyone who made a commit, the most active first.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bus-factor.svg` (Top contributors): The people who write the most commits, each on their own column.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/lines.svg` (Language activity): Lines of code by language across the analyzed history.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/top-files.svg` (File change frequency): The files the most commits touch, dependency manifests excluded.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bug-magnets.svg` (Fix-labelled changes): Files most often touched by commits whose message reads like a fix.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/todo-trend.svg` (TODO/FIXME movement): The running count of TODO and FIXME markers across the analyzed commits.

### 5. Earned signal badge (optional)

Fetch `https://api.gitdebt.com/api/repos/owner/repo/earned-badges.json` first. It returns one entry per signal with an `earned` boolean. Publish only the signals where `earned` is `true`. Any other signal shows the metrics badge, which repeats the badge row.

Badge URL shape: `https://api.gitdebt.com/api/repos/owner/repo/badge.svg?signal=SIGNAL&theme=dark`, where `SIGNAL` is `active`, `community`, `momentum`, or `contributor-ready`.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## If the project already shows a star-history chart

Replace it in place. Keep the heading and prose around it, and swap only the image and its link. Do not stack a second chart underneath. Search the repository for these markers:

- `star-history.com`
- `api.star-history.com`
- `starchart.cc`
- `stars.medv.io`
- `seladb/starhistory`

## Where else to look

- README.md at the repository root
- docs/index.md, docs/README.md, or a docs-site landing page
- website/ or site/ landing content, if the project publishes one
- CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining
- profile/README.md, when the checkout is the account's `.github` repository, which is where an organization profile README lives

Change a file only where the addition belongs.

## Tuning

Query parameters, if the defaults do not fit:

- `theme=light|dark` (every SVG and raster asset): Bakes that palette into the output. Default is light.
- `animate=1` (SVG charts, cards, and badges): Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.
- `ground=1` (SVG charts): Paints the sheet's own background, for a page whose theme is unknown.
- `from=YYYY-MM-DD&to=YYYY-MM-DD` (star-history charts): Inclusive date window. An invalid or inverted range is a 400.
- `rebase=1` (star-history charts): Starts every series at zero, so projects of different ages compare fairly.
- `type=date|timeline` (star-history charts): Calendar dates, or days since the first star.
- `log=1` (star-history charts): Logarithmic y axis.
- `pen=robot` (/chart.svg of one repository): Puts the gitdebt robot on the curve.
- `repos=owner/repo,owner/repo` (/api/chart.svg): Overlays several repositories on one chart.
- `metrics=stars,forks,downloads` (/badge.svg): Chooses the chips and their order. `downloads` needs a published package.
- `signal=active|community|momentum|contributor-ready` (/badge.svg): Shows one signal, or the metrics badge while the repository does not hold it.
- `hide_border=1, hide_title=1, card_width=N` (/card.svg): Trims the card for tight layouts.

## Finish

1. Request each URL you added and confirm it answers 200 with an image content type.
2. Confirm every image is wrapped in the link with `?ref=readme` and carries alt text.
3. Confirm you changed nothing else: no reformatting, no reflowed prose, no reordered badges.
4. Report what you added and where, and link the full report: https://gitdebt.com/owner/repo
===== END repo owner/repo — complete star history =====

===== BEGIN repo owner/repo — approximate star history =====
# Add gitdebt analytics to the owner/repo README

gitdebt (https://gitdebt.com) turns public GitHub data into plain image URLs: star history, a metrics badge, and repository-health charts. The URLs below are live and point at this project.

## What gitdebt has measured

- 4,500 GitHub stars (+2,700 in 90 days, +900 in 30), running ahead of its lifetime pace.
- The star curve is historical star activity, not a net-star series: it records star actions and cannot see unstars. Describe it as star activity, never as net stars.
- Star history begins Mar 2013.

If you write prose around the images, use only these numbers. Check them at https://api.gitdebt.com/api/repos/owner/repo/health.json and https://api.gitdebt.com/api/repos/owner/repo/stars.json.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/owner/repo/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/owner/repo

## What to add

Paste these snippets as they are. They have light and dark variants and alt text.

### 1. Metrics badge: the badge row directly under the project title, alongside CI and license badges

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="owner/repo stars and forks" src="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

### 2. Star history: a `## Star history` section near the bottom of the README, above License

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=dark&animate=1" />
    <img alt="owner/repo star history" src="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

Give it a `## Star history` heading if the README has none.

### 3. Repository card (optional): an About or Project status section, or a docs-site sidebar

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=dark&animate=1" />
    <img alt="owner/repo repository statistics" src="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. Repository-health charts (optional)

Each of these is the same `<picture>` shape as above, with a different path. Add at most two, in a Project health or Contributing section. More of them clutter the page and slow it down.

- `https://api.gitdebt.com/api/repos/owner/repo/stats/heatmap.svg` (Commit skyline): The last 52 weeks, one column for each day, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/commit-trend.svg` (Commits per month): Commits per month as solid columns, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/contributors.svg` (Contributors): Everyone who made a commit, the most active first.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bus-factor.svg` (Top contributors): The people who write the most commits, each on their own column.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/lines.svg` (Language activity): Lines of code by language across the analyzed history.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/top-files.svg` (File change frequency): The files the most commits touch, dependency manifests excluded.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bug-magnets.svg` (Fix-labelled changes): Files most often touched by commits whose message reads like a fix.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/todo-trend.svg` (TODO/FIXME movement): The running count of TODO and FIXME markers across the analyzed commits.

### 5. Earned signal badge (optional)

Fetch `https://api.gitdebt.com/api/repos/owner/repo/earned-badges.json` first. It returns one entry per signal with an `earned` boolean. Publish only the signals where `earned` is `true`. Any other signal shows the metrics badge, which repeats the badge row.

Badge URL shape: `https://api.gitdebt.com/api/repos/owner/repo/badge.svg?signal=SIGNAL&theme=dark`, where `SIGNAL` is `active`, `community`, `momentum`, or `contributor-ready`.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## If the project already shows a star-history chart

Replace it in place. Keep the heading and prose around it, and swap only the image and its link. Do not stack a second chart underneath. Search the repository for these markers:

- `star-history.com`
- `api.star-history.com`
- `starchart.cc`
- `stars.medv.io`
- `seladb/starhistory`

## Where else to look

- README.md at the repository root
- docs/index.md, docs/README.md, or a docs-site landing page
- website/ or site/ landing content, if the project publishes one
- CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining
- profile/README.md, when the checkout is the account's `.github` repository, which is where an organization profile README lives

Change a file only where the addition belongs.

## Tuning

Query parameters, if the defaults do not fit:

- `theme=light|dark` (every SVG and raster asset): Bakes that palette into the output. Default is light.
- `animate=1` (SVG charts, cards, and badges): Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.
- `ground=1` (SVG charts): Paints the sheet's own background, for a page whose theme is unknown.
- `from=YYYY-MM-DD&to=YYYY-MM-DD` (star-history charts): Inclusive date window. An invalid or inverted range is a 400.
- `rebase=1` (star-history charts): Starts every series at zero, so projects of different ages compare fairly.
- `type=date|timeline` (star-history charts): Calendar dates, or days since the first star.
- `log=1` (star-history charts): Logarithmic y axis.
- `pen=robot` (/chart.svg of one repository): Puts the gitdebt robot on the curve.
- `repos=owner/repo,owner/repo` (/api/chart.svg): Overlays several repositories on one chart.
- `metrics=stars,forks,downloads` (/badge.svg): Chooses the chips and their order. `downloads` needs a published package.
- `signal=active|community|momentum|contributor-ready` (/badge.svg): Shows one signal, or the metrics badge while the repository does not hold it.
- `hide_border=1, hide_title=1, card_width=N` (/card.svg): Trims the card for tight layouts.

## Finish

1. Request each URL you added and confirm it answers 200 with an image content type.
2. Confirm every image is wrapped in the link with `?ref=readme` and carries alt text.
3. Confirm you changed nothing else: no reformatting, no reflowed prose, no reordered badges.
4. Report what you added and where, and link the full report: https://gitdebt.com/owner/repo
===== END repo owner/repo — approximate star history =====

===== BEGIN repo owner/repo — approximate star history, total not resolved =====
# Add gitdebt analytics to the owner/repo README

gitdebt (https://gitdebt.com) turns public GitHub data into plain image URLs: star history, a metrics badge, and repository-health charts. The URLs below are live and point at this project.

## What gitdebt has measured

- The star curve is historical star activity, not a net-star series: it records star actions and cannot see unstars. Describe it as star activity, never as net stars.
- Star history begins Mar 2013.

If you write prose around the images, use only these numbers. Check them at https://api.gitdebt.com/api/repos/owner/repo/health.json and https://api.gitdebt.com/api/repos/owner/repo/stars.json.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/owner/repo/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/owner/repo

## What to add

Paste these snippets as they are. They have light and dark variants and alt text.

### 1. Metrics badge: the badge row directly under the project title, alongside CI and license badges

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="owner/repo stars and forks" src="https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

### 2. Star history: a `## Star history` section near the bottom of the README, above License

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=dark&animate=1" />
    <img alt="owner/repo star history" src="https://api.gitdebt.com/api/repos/owner/repo/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

Give it a `## Star history` heading if the README has none.

### 3. Repository card (optional): an About or Project status section, or a docs-site sidebar

```html
<a href="https://gitdebt.com/owner/repo?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=dark&animate=1" />
    <img alt="owner/repo repository statistics" src="https://api.gitdebt.com/api/repos/owner/repo/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. Repository-health charts (optional)

Each of these is the same `<picture>` shape as above, with a different path. Add at most two, in a Project health or Contributing section. More of them clutter the page and slow it down.

- `https://api.gitdebt.com/api/repos/owner/repo/stats/heatmap.svg` (Commit skyline): The last 52 weeks, one column for each day, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/commit-trend.svg` (Commits per month): Commits per month as solid columns, the busiest in red.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/contributors.svg` (Contributors): Everyone who made a commit, the most active first.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bus-factor.svg` (Top contributors): The people who write the most commits, each on their own column.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/lines.svg` (Language activity): Lines of code by language across the analyzed history.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/top-files.svg` (File change frequency): The files the most commits touch, dependency manifests excluded.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/bug-magnets.svg` (Fix-labelled changes): Files most often touched by commits whose message reads like a fix.
- `https://api.gitdebt.com/api/repos/owner/repo/stats/todo-trend.svg` (TODO/FIXME movement): The running count of TODO and FIXME markers across the analyzed commits.

### 5. Earned signal badge (optional)

Fetch `https://api.gitdebt.com/api/repos/owner/repo/earned-badges.json` first. It returns one entry per signal with an `earned` boolean. Publish only the signals where `earned` is `true`. Any other signal shows the metrics badge, which repeats the badge row.

Badge URL shape: `https://api.gitdebt.com/api/repos/owner/repo/badge.svg?signal=SIGNAL&theme=dark`, where `SIGNAL` is `active`, `community`, `momentum`, or `contributor-ready`.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## If the project already shows a star-history chart

Replace it in place. Keep the heading and prose around it, and swap only the image and its link. Do not stack a second chart underneath. Search the repository for these markers:

- `star-history.com`
- `api.star-history.com`
- `starchart.cc`
- `stars.medv.io`
- `seladb/starhistory`

## Where else to look

- README.md at the repository root
- docs/index.md, docs/README.md, or a docs-site landing page
- website/ or site/ landing content, if the project publishes one
- CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining
- profile/README.md, when the checkout is the account's `.github` repository, which is where an organization profile README lives

Change a file only where the addition belongs.

## Tuning

Query parameters, if the defaults do not fit:

- `theme=light|dark` (every SVG and raster asset): Bakes that palette into the output. Default is light.
- `animate=1` (SVG charts, cards, and badges): Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.
- `ground=1` (SVG charts): Paints the sheet's own background, for a page whose theme is unknown.
- `from=YYYY-MM-DD&to=YYYY-MM-DD` (star-history charts): Inclusive date window. An invalid or inverted range is a 400.
- `rebase=1` (star-history charts): Starts every series at zero, so projects of different ages compare fairly.
- `type=date|timeline` (star-history charts): Calendar dates, or days since the first star.
- `log=1` (star-history charts): Logarithmic y axis.
- `pen=robot` (/chart.svg of one repository): Puts the gitdebt robot on the curve.
- `repos=owner/repo,owner/repo` (/api/chart.svg): Overlays several repositories on one chart.
- `metrics=stars,forks,downloads` (/badge.svg): Chooses the chips and their order. `downloads` needs a published package.
- `signal=active|community|momentum|contributor-ready` (/badge.svg): Shows one signal, or the metrics badge while the repository does not hold it.
- `hide_border=1, hide_title=1, card_width=N` (/card.svg): Trims the card for tight layouts.

## Finish

1. Request each URL you added and confirm it answers 200 with an image content type.
2. Confirm every image is wrapped in the link with `?ref=readme` and carries alt text.
3. Confirm you changed nothing else: no reformatting, no reflowed prose, no reordered badges.
4. Report what you added and where, and link the full report: https://gitdebt.com/owner/repo
===== END repo owner/repo — approximate star history, total not resolved =====

===== BEGIN profile LOGIN — measured =====
# Add gitdebt profile analytics to LOGIN's profile README

gitdebt (https://gitdebt.com) renders aggregate public-repository statistics for an account as plain image URLs. A profile README is in a repository named after the account: `LOGIN/LOGIN` for a user. For an organization, it is `profile/README.md` in a repository named `.github`. Create it if it does not exist.

## What gitdebt has measured

- 90,120 stars across LOGIN's public repositories (42 repositories counted).

Check it at https://api.gitdebt.com/api/users/LOGIN/stats.json.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/LOGIN/LOGIN/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/LOGIN/LOGIN

## What to add

Paste these as they are. They have light and dark variants. The card and one or two others are enough for one README.

### 1. Profile card: the top of a profile README, under the introduction

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=dark&animate=1" />
    <img alt="LOGIN on GitHub" src="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 2. Projects you helped build: a profile README, under a `## Projects I helped build` heading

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

### 3. There early: a profile README, below the card

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=dark&animate=1" />
    <img alt="A project LOGIN joined early" src="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. People you build with: a profile README, under a `## People I build with` heading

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

### 5. Repositories as blocks: a profile README, in place of a trophy widget

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=dark&animate=1" />
    <img alt="LOGIN repositories by stars" src="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 6. Aggregate star history: a profile README, below the card

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=dark&animate=1" />
    <img alt="Aggregate star history across LOGIN's public repositories" src="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 7. More charts

- `https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg` (Contribution footprint): Authored work in owned projects versus other people's projects.
- `https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg` (Language footprint): Lines of code by language across every analyzed owned repository.
- `https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg` (Commit activity): Every commit of the last 52 weeks, summed across owned repositories.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## Finish

1. Request each URL and confirm it answers 200 with an image content type.
2. Confirm every image keeps its link wrapper and alt text.
3. Report what you added, and link the full report: https://gitdebt.com/LOGIN
===== END profile LOGIN — measured =====

===== BEGIN profile LOGIN — nothing measured =====
# Add gitdebt profile analytics to LOGIN's profile README

gitdebt (https://gitdebt.com) renders aggregate public-repository statistics for an account as plain image URLs. A profile README is in a repository named after the account: `LOGIN/LOGIN` for a user. For an organization, it is `profile/README.md` in a repository named `.github`. Create it if it does not exist.

## First: repair broken images

This patch replaces each dead image of a README image service with the matching gitdebt one, and changes nothing else. It is empty when nothing is broken.

```bash
curl -fsSL https://api.gitdebt.com/api/readme/LOGIN/LOGIN/fix.patch | git apply --allow-empty
```

The list of broken images, with reasons: https://api.gitdebt.com/api/md/fix/LOGIN/LOGIN

## What to add

Paste these as they are. They have light and dark variants. The card and one or two others are enough for one README.

### 1. Profile card: the top of a profile README, under the introduction

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=dark&animate=1" />
    <img alt="LOGIN on GitHub" src="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 2. Projects you helped build: a profile README, under a `## Projects I helped build` heading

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

### 3. There early: a profile README, below the card

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=dark&animate=1" />
    <img alt="A project LOGIN joined early" src="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 4. People you build with: a profile README, under a `## People I build with` heading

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

### 5. Repositories as blocks: a profile README, in place of a trophy widget

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=dark&animate=1" />
    <img alt="LOGIN repositories by stars" src="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 6. Aggregate star history: a profile README, below the card

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=dark&animate=1" />
    <img alt="Aggregate star history across LOGIN's public repositories" src="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

### 7. More charts

- `https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg` (Contribution footprint): Authored work in owned projects versus other people's projects.
- `https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg` (Language footprint): Lines of code by language across every analyzed owned repository.
- `https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg` (Commit activity): Every commit of the last 52 weeks, summed across owned repositories.

## Rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## Finish

1. Request each URL and confirm it answers 200 with an image content type.
2. Confirm every image keeps its link wrapper and alt text.
3. Report what you added, and link the full report: https://gitdebt.com/LOGIN
===== END profile LOGIN — nothing measured =====
