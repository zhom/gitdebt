<div align="center">
  <a href="https://gitdebt.com/robot?ref=readme">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="assets/gitdebt-logo.svg">
      <source media="(prefers-color-scheme: dark)" srcset="frontend/public/robot/gitdebt-logo-dark.svg">
      <img src="frontend/public/robot/gitdebt-logo-light.svg" alt="gitdebt" width="200">
    </picture>
  </a>
  <h1>gitdebt</h1>
  <p>
    Star history and repository health for any public GitHub repository.<br>
    Each chart is a live image that you can put in a README.
  </p>
  <p>
    <a href="https://gitdebt.com">Website</a> ·
    <a href="https://gitdebt.com/leaderboard">Leaderboard</a> ·
    <a href="#put-a-chart-in-your-readme">README images</a> ·
    <a href="#browser-extension">Extension</a> ·
    <a href="#api-and-ai-agents">API</a> ·
    <a href="#self-host-and-develop">Self-host</a>
  </p>
  <p>
    <a href="https://github.com/zhom/gitdebt/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/zhom/gitdebt/actions/workflows/ci.yml/badge.svg"></a>
    <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-111417"></a>
    <a href="https://gitdebt.com/zhom/gitdebt?ref=readme"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/gitdebt/badge.svg?signal=active&theme=dark"><img alt="zhom/gitdebt actively maintained" src="https://api.gitdebt.com/api/repos/zhom/gitdebt/badge.svg?signal=active&theme=light"></picture></a>
    <a href="https://gitdebt.com/zhom/gitdebt?ref=readme"><picture><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/gitdebt/badge.svg?type=rank&theme=dark"><img alt="zhom/gitdebt GitHub star rank" src="https://api.gitdebt.com/api/repos/zhom/gitdebt/badge.svg?type=rank&theme=light"></picture></a>
    <a href="https://www.tensorblock.co/mcp/servers/github-zhom-gitdebt-d9309a99"><img src="https://mcp-index.tensorblock.co/v1/servers/github-zhom-gitdebt-d9309a99/badge.svg" alt="Indexed on TensorBlock MCP Index" /></a>
  </p>
</div>

<p align="center">
  <a href="https://gitdebt.com/compare?repos=nodejs/node,denoland/deno,oven-sh/bun&ref=readme">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/chart.gif?repos=nodejs/node%2Cdenoland/deno%2Coven-sh/bun&motion=race&theme=dark">
      <img alt="Star race of nodejs/node, denoland/deno and oven-sh/bun. Each line draws the stars of one repository from its first star to today." src="https://api.gitdebt.com/api/chart.gif?repos=nodejs/node%2Cdenoland/deno%2Coven-sh/bun&motion=race&theme=light" width="100%">
    </picture>
  </a>
  <br>
  <sub>Node.js, Deno and Bun, raced by gitdebt. The GIF comes live from the gitdebt API.</sub>
</p>

## Key facts

| | |
| --- | --- |
| What it is | gitdebt shows the star history of any public GitHub repository, and what its commits say about upkeep, as reports, README images, an API and an MCP server. |
| Price | Free. There is no paid plan, and nothing asks for a credit card. |
| How to start | Open gitdebt.com/OWNER/REPO. You need no account, API key or GitHub Action. |
| Main difference | The star curve and the commit history of a repository are on one page: commit cadence, how many people share the work, fix-labelled changes and TODO movement. |

## Features

- Star history for any public repository, back to its first star. Open `gitdebt.com/OWNER/REPO`.
- [Leaderboards](https://gitdebt.com/leaderboard) of stars gained in a day, 7 days, 30 days and a year, and of total stars. Filter them by language and by repository age.
- [Compare](https://gitdebt.com/compare) up to eight repositories on one chart, and replay their star race.
- Growth facts for each repository: its GitHub rank by stars, its milestones, its best day, month and year, its longest run of starred days, and the Hacker News stories after which stars arrived.
- Repository health from the git history: commit skyline, commits per month, contributors, language activity, file change frequency, fix-labelled changes and TODO/FIXME movement.
- Stars against package downloads from npm, crates.io, PyPI and Docker Hub.
- README images: clickable contributors, a tabbed panel, charts, cards and badges, each in light and dark.
- A robot for your README that shows the star count on its visor, or rides the star curve.
- Profiles with the total stars and charts of a user or an organization, the projects a person helped build, the ones they joined early, and the people they build with.
- A [README repair tool](https://gitdebt.com/fix) that finds images that no longer load and gives back the fixed file.
- A [GitHub bot](https://gitdebt.com/bot): write `@gitdebt skyline` in an issue of any public repository, and it answers with the chart.
- A browser extension that shows star history on GitHub itself.
- Export as CSV and JSON, and a Markdown copy of each page for AI agents.

Each statement about a repository is neutral or positive, so a maintainer can link gitdebt from their own README. gitdebt does not score or label stargazers.

<p align="center">
  <a href="https://gitdebt.com/facebook/react?ref=readme#stats">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=light&ground=1">
      <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=dark&animate=1">
      <img alt="facebook/react commit skyline: one column for each day of the last 52 weeks" src="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=light&animate=1" width="100%">
    </picture>
  </a>
  <br>
  <sub>The commit skyline of facebook/react. Each column is one day, and the busiest day is red.</sub>
</p>

## Fix a README with broken images

Many README images come from free services that stopped. Open [gitdebt.com/fix](https://gitdebt.com/fix) and enter your login or `OWNER/REPO`, or run this in a checkout:

```bash
curl -fsSL https://api.gitdebt.com/api/readme/OWNER/REPO/fix.patch | git apply --allow-empty
```

Only the addresses of images that do not load change. The addresses of the common stats, top languages and pin cards also work on `api.gitdebt.com` with the same parameters.

## Put a chart in your README

Replace `OWNER/REPO` in a block below and paste it. The images move, follow the reader's light or dark theme, and stay still for readers who ask for reduced motion.

### Clickable contributors

Each person is a link to their GitHub profile. The tiles turn to show commits and the last twelve months. The last tile opens the repository's contribution page. This example shows facebook/react:

<p>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/0" title="Contributor 1: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/0/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/0/tile.svg?theme=dark&animate=1" /><img alt="facebook/react contributor 1" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/0/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/1" title="Contributor 2: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/1/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/1/tile.svg?theme=dark&animate=1" /><img alt="facebook/react contributor 2" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/1/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/2" title="Contributor 3: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/2/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/2/tile.svg?theme=dark&animate=1" /><img alt="facebook/react contributor 3" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/2/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/3" title="Contributor 4: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/3/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/3/tile.svg?theme=dark&animate=1" /><img alt="facebook/react contributor 4" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/3/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/4" title="Contributor 5: open the GitHub profile"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/4/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/4/tile.svg?theme=dark&animate=1" /><img alt="facebook/react contributor 5" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/4/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/repos/facebook/react/contributors/you" title="See where to start"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/you/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/contributors/you/tile.svg?theme=dark&animate=1" /><img alt="You?" src="https://api.gitdebt.com/api/repos/facebook/react/contributors/you/tile.svg?theme=light&animate=1" width="128" /></picture></a>
</p>
<a href="https://gitdebt.com/facebook/react?ref=readme">Contributors on gitdebt</a>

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

A tile shows whoever holds that rank today. For more people, copy a line and raise the number.

### Tabbed panel

Click a name to open its chart. The others close. This panel shows facebook/react.

<details name="gitdebt" open>
<summary><b>Stars</b></summary>
<a href="https://gitdebt.com/facebook/react?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=dark&animate=1" />
    <img alt="facebook/react star history" src="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=light&animate=1" />
  </picture>
</a>
</details>
<details name="gitdebt">
<summary><b>Commits</b></summary>
<a href="https://gitdebt.com/facebook/react?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=dark&animate=1" />
    <img alt="facebook/react commit skyline" src="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=light&animate=1" />
  </picture>
</a>
</details>
<details name="gitdebt">
<summary><b>People</b></summary>
<a href="https://gitdebt.com/facebook/react?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/bus-factor.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/bus-factor.svg?theme=dark&animate=1" />
    <img alt="facebook/react top contributors" src="https://api.gitdebt.com/api/repos/facebook/react/stats/bus-factor.svg?theme=light&animate=1" />
  </picture>
</a>
</details>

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

### One image

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

Replace `chart.svg` with another image:

| Image | Path after `https://api.gitdebt.com` |
| --- | --- |
| Star history | `/api/repos/OWNER/REPO/chart.svg` |
| Commit skyline | `/api/repos/OWNER/REPO/stats/heatmap.svg` |
| Top contributors | `/api/repos/OWNER/REPO/stats/bus-factor.svg` |
| Everyone who contributed | `/api/repos/OWNER/REPO/stats/contributors.svg` |
| Commits per month | `/api/repos/OWNER/REPO/stats/commit-trend.svg` |
| Languages | `/api/repos/OWNER/REPO/stats/lines.svg` |
| Repository card | `/api/repos/OWNER/REPO/card.svg` |
| Stars and forks badge | `/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks` |
| GitHub rank badge | `/api/repos/OWNER/REPO/badge.svg?type=rank` |
| Signal badge | `/api/repos/OWNER/REPO/badge.svg?signal=active` |
| Stars against downloads | `/api/repos/OWNER/REPO/usage.svg` |
| Several repositories | `/api/chart.svg?repos=OWNER/REPO,OWNER/REPO` |
| Star race | `/api/chart.gif?repos=OWNER/REPO,OWNER/REPO&motion=race` |

- `theme=light` or `theme=dark` sets the colors. There is no automatic theme, so use both in a `<picture>`.
- `animate=1` plays the motion. Without it the image is still. Use `.gif` where a site shows an SVG as one frame, and `.png` or `.webp` where SVG does not show.
- In a `srcset`, write each comma in `repos` as `%2C`. A browser reads a comma in `srcset` as a separator.
- `from=YYYY-MM-DD&to=YYYY-MM-DD`, `rebase=1`, `log=1` and `type=timeline` set the window and the scale of a star chart.
- Do not add cache-busting parameters. Images refresh on their own within a few hours.
- A signal badge shows the stars and forks badge until the repository holds the signal. The signals are `active`, `community`, `momentum` and `contributor-ready`.

### Profile README

These go in the README of the repository named after your account. Replace `LOGIN`.

| Image | Path after `https://api.gitdebt.com` |
| --- | --- |
| Profile card | `/api/users/LOGIN/card.svg` |
| Star history of all repositories | `/api/users/LOGIN/chart.svg` |
| Repositories as blocks | `/api/users/LOGIN/stats/repositories.svg` |
| There early | `/api/users/LOGIN/stats/early.svg` |
| Languages | `/api/users/LOGIN/stats/languages.svg` |
| Commit skyline | `/api/users/LOGIN/stats/commit-activity.svg` |

The projects you helped build are tiles that open each repository. For the people you build with, write `crew` in place of `helped`.

```html
<p>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/0" title="Project 1: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 1" src="https://api.gitdebt.com/api/users/LOGIN/helped/0/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/1" title="Project 2: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 2" src="https://api.gitdebt.com/api/users/LOGIN/helped/1/tile.svg?theme=light&animate=1" width="128" /></picture></a>
  <a href="https://api.gitdebt.com/api/users/LOGIN/helped/2" title="Project 3: open the repository"><picture><source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=light&ground=1" /><source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=dark&animate=1" /><img alt="LOGIN project 3" src="https://api.gitdebt.com/api/users/LOGIN/helped/2/tile.svg?theme=light&animate=1" width="128" /></picture></a>
</p>
<a href="https://gitdebt.com/LOGIN?ref=readme">LOGIN on gitdebt</a>
```

[gitdebt.com/badges](https://gitdebt.com/badges) has every image, all parameters and a preview for your repository.

### The robot

It shows the star count on its visor, turns around and counts up again. This one reads facebook/react:

<a href="https://gitdebt.com/facebook/react?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/facebook/react/robot.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/robot.svg?theme=dark&animate=1" />
    <img alt="facebook/react stars on the visor of the gitdebt robot" src="https://api.gitdebt.com/api/repos/facebook/react/robot.svg?theme=light&animate=1" />
  </picture>
</a>

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO stars on the visor of the gitdebt robot" src="https://api.gitdebt.com/api/repos/OWNER/REPO/robot.svg?theme=light&animate=1" />
  </picture>
</a>
```

Add `pen=robot` to the address of a star history, and the robot rides the curve: `chart.svg?pen=robot&animate=1`.

[gitdebt.com/robot](https://gitdebt.com/robot) has the robot to turn by hand, as chat emojis and as a file for a 3D printer. GitHub shows [that file](frontend/public/robot/gitdebt-robot.stl) in 3D. In a terminal, run `curl https://gitdebt.com/robot`.

## Browser extension

On the front page of a public GitHub repository, the extension adds a Star history section under About. It shows a sparkline of all the stars with the exact count on any date you point at, the stars of the last 7 and 30 days, and links to the full report. It adds nothing to other GitHub pages, needs no account and uses GitHub's own light, dark and high-contrast colors.

Install it from the [Chrome Web Store](https://chromewebstore.google.com/detail/gitdebt-github-star-history/amklcgeemgpjacfhdhcekhnekmlhjibl) or [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/gitdebt-github-star-history/). The [source](extension/) and the [privacy disclosure](extension/PRIVACY.md) are in this repository.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="extension/store/captures/panel-dark.png">
  <img alt="The gitdebt section in the GitHub sidebar of facebook/react: a star history sparkline from May 2013 to December 2026, the stars of the last 7 and 30 days, and links to the full report and to compare." src="extension/store/captures/panel-light.png" width="272">
</picture>

## API and AI agents

The API is public and needs no key. Each IP address has a [rate limit](https://gitdebt.com/pricing).

```bash
R=https://api.gitdebt.com/api/repos/facebook/react
curl $R/report.md      # the report as Markdown
curl $R/stars.json     # stars per day
curl $R/stars.csv
curl $R/health.json    # health summary
curl $R/stats.json     # all health data
curl https://api.gitdebt.com/api/leaderboard.json
```

This works for any public repository. When nobody asked for it before, the first request reads its star history from GitHub and answers after a few seconds. An answer with status 202 has no figures yet: wait for the seconds in `Retry-After`.

For AI agents:

- MCP server, no key: `claude mcp add --transport http gitdebt https://api.gitdebt.com/mcp`. The [setup page](https://gitdebt.com/docs/mcp) has other clients and the tools.
- CLI: `gh extension install zhom/gh-gitdebt`, then `gh gitdebt instructions`.
- Skill: `npx skills add zhom/gitdebt`.
- Add `.md` to the address of any page for its Markdown copy, for example `https://gitdebt.com/facebook/react.md`.
- [llms.txt](https://gitdebt.com/llms.txt) lists where to start, and [llms-full.txt](https://gitdebt.com/llms-full.txt) has all the docs in one file.
- To add gitdebt images to a README, give a coding agent `https://gitdebt.com/badges.md`. It has each snippet and a prompt for the task.

The [docs](https://gitdebt.com/docs) have a quickstart and the [API reference](https://gitdebt.com/docs/api).

## How star history is computed

gitdebt reads GitHub's star-history endpoint, `GET /repos/{owner}/{repo}/stargazers/history`. It gives the number of current stargazers for each day on which they starred, back to the week the repository was created. An unstar removes its star, so the curve is exact. gitdebt stores these day counts in Postgres, and each chart and export reads from there. A background worker keeps each series current, and reads the full history again at least every 30 days. gitdebt does not store who starred. The [methodology](https://gitdebt.com/about) has the details for each chart.

## Self-host and develop

You need Rust 1.100 or later, Node.js 22.23.4 or later, pnpm 12 and Docker.

```bash
scripts/db.sh up    # Postgres and Redis in Docker

export DATABASE_URL=postgres://gitdebt:gitdebt@localhost:5432/gitdebt
export REDIS_URL=redis://localhost:6390
export GITHUB_TOKEN=...
cargo run -p backend --bin gitdebt-api       # API on http://localhost:8787
cargo run -p backend --bin gitdebt-worker    # second shell, same variables

pnpm install --frozen-lockfile
PUBLIC_API_BASE=http://localhost:8787 pnpm --filter gitdebt-frontend dev
```

For production:

- The [Dockerfile](Dockerfile) builds two images: `docker build --target api .` and `docker build --target worker .`. You can run more than one replica of each.
- A release build of the API also needs `PUBLIC_API_BASE`. The worker needs a volume for its git clones (`REPOS_DIR`). [backend/.env.example](backend/.env.example) lists each setting.
- The site is static. Build it with `PUBLIC_API_BASE=https://your-api pnpm --filter gitdebt-frontend build`. Deploy it to Cloudflare Workers with `frontend/wrangler.jsonc` (change `name` and `routes`), or serve `frontend/dist` from a host that reads `_headers` and `_redirects` and serves `404.html` for unknown paths.

| Folder | Contents |
| --- | --- |
| `backend/` | Rust API and worker, Postgres schema, chart and image renderers |
| `frontend/` | Astro static site with React islands |
| `extension/` | Browser extension, Manifest V3, no build step |
| `scripts/` | Local database helpers |

## Contributing

- [Add your repository](https://github.com/zhom/gitdebt/issues/new?template=add-repository.yml) to the [community list](COMMUNITY.md). The reply shows your own charts and the block for your README.
- Report a bug or ask for a feature in [Issues](https://github.com/zhom/gitdebt/issues/new/choose).
- Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request.
- Report a vulnerability in private, as [SECURITY.md](SECURITY.md) tells you.
- Follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Star History

<a href="https://gitdebt.com/zhom/gitdebt?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/gitdebt/chart.svg?theme=dark&animate=1" />
    <img alt="Cumulative GitHub stars for zhom/gitdebt over time" src="https://api.gitdebt.com/api/repos/zhom/gitdebt/chart.svg?theme=light&animate=1" />
  </picture>
</a>

## Contributors

<a href="https://gitdebt.com/zhom/gitdebt?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/gitdebt/stats/contributors.svg?theme=dark&animate=1" />
    <img alt="Everyone who has landed commits in zhom/gitdebt, ranked by commit count" src="https://api.gitdebt.com/api/repos/zhom/gitdebt/stats/contributors.svg?theme=light&animate=1" />
  </picture>
</a>

## License

[MIT](LICENSE)

[![As seen on Open Source Alternatives](https://www.opensourcealternatives.to/badge-osa.svg)](https://www.opensourcealternatives.to)
