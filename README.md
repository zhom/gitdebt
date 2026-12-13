<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="frontend/public/favicon.svg">
    <img src="assets/gitdebt-logo.svg" alt="gitdebt" width="96">
  </picture>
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

## Features

- Star history for any public repository, back to its first star. Open `gitdebt.com/OWNER/REPO`.
- [Leaderboards](https://gitdebt.com/leaderboard) of stars gained in a day, 7 days, 30 days and a year, and of total stars. Filter them by language and by repository age.
- [Compare](https://gitdebt.com/compare) up to eight repositories on one chart, and replay their star race.
- Growth facts for each repository: its GitHub rank by stars, its milestones, its best day, month and year, its longest run of starred days, and the Hacker News stories after which stars arrived.
- Repository health from the git history: commit calendar, commits per month, contributors, language activity, file change frequency, fix-labelled changes and TODO/FIXME movement.
- Stars against package downloads from npm, crates.io, PyPI and Docker Hub.
- README images: charts, cards and badges as SVG, PNG, WebP and GIF, each in light and dark.
- Profiles with the total stars and charts of a user or an organization.
- A browser extension that shows star history on GitHub itself.
- Export as CSV and JSON, and a Markdown copy of each page for AI agents.

Each statement about a repository is neutral or positive, so a maintainer can link gitdebt from their own README. gitdebt does not score or label stargazers.

<p align="center">
  <a href="https://gitdebt.com/facebook/react?ref=readme#stats">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=dark">
      <img alt="facebook/react commit activity calendar for the last 52 weeks" src="https://api.gitdebt.com/api/repos/facebook/react/stats/heatmap.svg?theme=light" width="100%">
    </picture>
  </a>
  <br>
  <sub>The commit calendar of facebook/react, one of the health charts.</sub>
</p>

## Put a chart in your README

This is the card of this repository, served live:

<p align="center">
  <a href="https://gitdebt.com/zhom/gitdebt?ref=readme">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/zhom/gitdebt/card.svg?theme=dark">
      <img alt="zhom/gitdebt repository statistics" src="https://api.gitdebt.com/api/repos/zhom/gitdebt/card.svg?theme=light" width="400">
    </picture>
  </a>
</p>

Paste this in your README and replace `OWNER/REPO`. GitHub shows the light or dark image to match the reader's theme.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light" />
  </picture>
</a>
```

Replace `chart.svg` with another image:

| Image | Path after `https://api.gitdebt.com` |
| --- | --- |
| Star history | `/api/repos/OWNER/REPO/chart.svg` |
| Repository card | `/api/repos/OWNER/REPO/card.svg` |
| Stars and forks badge | `/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks` |
| GitHub rank badge | `/api/repos/OWNER/REPO/badge.svg?type=rank` |
| Signal badge | `/api/repos/OWNER/REPO/badge.svg?signal=active` |
| Stars against downloads | `/api/repos/OWNER/REPO/usage.svg` |
| Commit calendar | `/api/repos/OWNER/REPO/stats/heatmap.svg` |
| Commits per month | `/api/repos/OWNER/REPO/stats/commit-trend.svg` |
| Several repositories | `/api/chart.svg?repos=OWNER/REPO,OWNER/REPO` |
| Star race | `/api/chart.gif?repos=OWNER/REPO,OWNER/REPO&motion=race` |

- `theme=light` or `theme=dark` sets the colors. There is no automatic theme, so use both in a `<picture>`.
- In a `srcset`, write each comma in `repos` as `%2C`. A browser reads a comma in `srcset` as a separator.
- `from=YYYY-MM-DD&to=YYYY-MM-DD`, `rebase=1`, `log=1` and `type=timeline` set the window and the scale of a star chart.
- Images are static. Add `animate=1` to an SVG for motion, or use `.gif`. Use `.png` or `.webp` where SVG does not show.
- Do not add cache-busting parameters. Images refresh on their own within a few hours.
- A signal badge shows the stars and forks badge until the repository holds the signal. The signals are `active`, `community`, `momentum` and `contributor-ready`.

[gitdebt.com/badges](https://gitdebt.com/badges) has every image, the contributor grid, all parameters and a preview for your repository.

## Browser extension

On the front page of a public GitHub repository, the extension adds a Star history section under About. It shows a sparkline of all the stars with the exact count on any date you point at, the stars of the last 7 and 30 days, and links to the full report. It adds nothing to other GitHub pages, needs no account and uses GitHub's own light, dark and high-contrast colors.

Install it from the [Chrome Web Store](https://chromewebstore.google.com/detail/gitdebt-github-star-history/amklcgeemgpjacfhdhcekhnekmlhjibl) or [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/gitdebt-github-star-history/). The [source](extension/) and the [privacy disclosure](extension/PRIVACY.md) are in this repository.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="extension/store/captures/panel-dark.png">
  <img alt="The gitdebt section in the GitHub sidebar of facebook/react: a star history sparkline from May 2013 to December 2026, the stars of the last 7 and 30 days, and links to the full report and to compare." src="extension/store/captures/panel-light.png" width="272">
</picture>

## API and AI agents

The API is public and needs no key. Each IP address has a rate limit.

```bash
R=https://api.gitdebt.com/api/repos/facebook/react
curl $R/stars.json     # stars per day
curl $R/stars.csv
curl $R/health.json    # health summary
curl $R/stats.json     # all health data
curl $R/report.md      # the report as Markdown
curl https://api.gitdebt.com/api/leaderboard.json
```

For a repository that gitdebt has not read yet, `report.md` answers 202 and puts the repository in a queue. `/api/repos/OWNER/REPO/progress.json` then gives its place in the queue and the expected time.

For AI agents:

- [llms.txt](https://gitdebt.com/llms.txt) and [llms-full.txt](https://gitdebt.com/llms-full.txt) list each surface.
- Each page has a Markdown copy at `https://api.gitdebt.com/api/md/PATH`, where `PATH` is the page's path on gitdebt.com.
- To add gitdebt images to a README, give a coding agent `https://api.gitdebt.com/api/md/badges`. It has each snippet and a prompt for the task.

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
- The site is static. Build it with `PUBLIC_API_BASE=https://your-api pnpm --filter gitdebt-frontend build`. Serve `frontend/dist` from Cloudflare Pages, or from a host that reads `_headers` and `_redirects` and serves `404.html` for unknown paths.

| Folder | Contents |
| --- | --- |
| `backend/` | Rust API and worker, Postgres schema, chart and image renderers |
| `frontend/` | Astro static site with React islands |
| `extension/` | Browser extension, Manifest V3, no build step |
| `scripts/` | Local database helpers |

## Contributing

- Report a bug or ask for a feature in [Issues](https://github.com/zhom/gitdebt/issues/new/choose).
- Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request.
- Report a vulnerability in private, as [SECURITY.md](SECURITY.md) tells you.
- Follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

[MIT](LICENSE)
