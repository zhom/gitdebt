# gitdebt agent guide

gitdebt is an open-source GitHub star-history and repository-health analytics
tool. The backend is Rust/Axum/Postgres built as two binaries — `gitdebt-api`
serves HTTP and `gitdebt-worker` runs ingestion and analysis; any replica
count of either is safe. The frontend is static Astro/React, and `extension/`
is a zero-build MV3 browser extension. The visual system is a light-first
dimensioned technical drawing; light is the default theme for the site and for
server-rendered assets.

## Design system

The product measures a repository, so every surface is drawn as a technical
drawing of one. `frontend/DESIGN.md` is the full record. These are the rules
that a change can silently break.

- **Every line terminates on something real.** A dimension line spans two
  measured points and carries a value; a leader points at a datum; a frame
  encloses a sheet. A rule that measures nothing, separates nothing and
  encloses nothing does not belong on the sheet. No page grid, graph paper,
  texture, gradient or glow anywhere in the product.
- **One saturated colour.** Drafting red (`#cc291f` light, `#f0674e` dark) is
  spent only on a measured value and its terminators, on the primary data
  trace, and on at most one primary action per surface. It is never a tag, a
  status dot, or a category colour. Everything else is graphite in three steps.
- **Three type voices.** Format 1452 (self-hosted, OFL) letters the drawing —
  headings, field labels, measured values. `system-ui` carries prose. Geist
  Mono carries data. A caption is prose set small, not a field label. Mixing
  them puts tracked caps on every short string.
- **Square, with one cut.** Everything is square except a 10px chamfer on the
  bottom-right of a panel and of the primary action. Depth comes from the
  paper/table step and from line weight, not from shadow.
- **Charts render as server-side SVG plus a screen-reader table**, so the data
  is in the markup before any script runs. Motion plays over a finished
  drawing. The one rewind is `lib/draw-on-view.ts`: a `[data-draw]` drawing
  replays as it scrolls into view, rewound only after a person has scrolled and
  only while it is wholly off-screen, so nothing visible is ever hidden.
- The site's `globals.css` holds the palette in oklch and `backend/src/theme.rs`
  holds the same colours as hex. They must not drift, or a chart stops matching
  the page that embeds it.

## Product boundary

- Star history is the core product; repo-health charts are the differentiator.
- Never add fake-star detection, suspicious-account labels, per-stargazer
  scoring, or name-and-shame features.
- Maintainers link gitdebt from their own READMEs. Every repository surface
  (report sections, charts, badges, cards, OG images, Markdown reports,
  profiles) states facts in a neutral or positive frame: no decline, negative
  delta, or label such as slowing, dormant or risky. A fact that can only
  read badly for a repository is left out for it. A signal badge it does not
  hold serves the metrics badge. `frontend/src/lib/safe-copy.ts` and
  `backend/src/safe_copy.rs` hold the banned words that tests check.
- One exception, for agents that check a dependency: the Markdown reports and
  the MCP tools always print both commit figures, of the last 90 days and of the
  90 before, also when the newer one is lower or zero. They print them without a
  comment. The MCP tools print a zero of stars gained in the same way: a row that
  is missing makes an agent guess. The web pages, charts, badges and cards keep
  the rule above.
- Star history comes from GitHub's own star-history endpoint
  (`GET /repos/{o}/{r}/stargazers/history`, public since September 2026):
  current stargazers counted per calendar day, exact, net of unstars, and
  complete back to the creation week. `star_history.rs` reduces it to
  `repo_star_days` (one row per starred day; `history_source =
  'github_history'`). Its days are not UTC-aligned, so store the date GitHub
  reports and never invent an instant for a star.
- Store star day counts. Older archive rows also keep the opaque event ID they
  were written with. Do not collect actors, stargazer profiles, or event
  payloads.
- Never read GitHub's stargazer list (`/stargazers` without `/history`). GitHub
  limited it to a repository's own admins and collaborators in July 2026, and
  it names every stargazer. Star-series read surfaces must use Postgres.
- Provenance copy states SOURCE, COVERAGE DATE, and STATE — never a count,
  percentage, completeness score, or any figure implying how many stars are
  missing. An archive series counts re-stars and can exceed the repository's
  own star total, so a gap number is wrong. User-visible copy names the source
  as "historical data" and never names GH Archive; the `gh_archive` source
  value and table names still do, on purpose. `history-freshness.ts` owns every
  one of these strings; `SeriesProvenance.tsx` and `provenance-embed.ts` render
  them and add none of their own. Enforced by `history-freshness.test.mjs` and
  `provenance-embed.test.mjs`.
- There is no repository connection flow, and star history does not need one.
  `repo_star_grants` in `db.rs` has no reader, writer or route, although its
  schema comment reads as if the feature shipped. No copy may offer connecting
  a repository, or signing in, as a way to get star history.

## Repository map

```text
backend/   Rust API + worker binaries, Postgres cache, charts, rasterization
frontend/  Astro 7 static site, React islands, Tailwind v4
extension/ Browser-native MV3 extension
scripts/   Local database helpers
```

`gitdebt-api` needs Postgres (`DATABASE_URL`) and Redis (`REDIS_URL`);
`gitdebt-worker` needs Postgres. `scripts/db.sh up` starts both stores
locally.

Read the relevant module before changing it. Important backend modules:

- `db.rs`, `cache.rs`: schema and completeness contracts
- `queue.rs`, `worker.rs`, `analyzer.rs`: non-blocking ingestion
- `star_history.rs`, `worker.rs`: GitHub star-history reads, the refresh sweep
- `first_read.rs`: the read that the first request for a repository waits for
- Archive and spliced series (`history_source` `gh_archive` or `spliced`)
  have no writer. `active_repo_star_history` still reads them, they are always
  stale, and the sweep moves them onto GitHub's star history.
- `sheet.rs`, `motion.rs`: the frame and the motion layer every asset shares
- `star_sheet.rs`, `skyline.rs`, `solids.rs`, `crew.rs`: star history, commit
  skyline, columns/beams/podium/blocks, and tiles
- `chart.rs`, `overlay_sheet.rs`: chart options and entry points, and several
  series on one sheet
- `cards.rs`, `badge.rs`, `og.rs`: cards, badges, social
- `robot.rs`, `robot_film.rs`: the logo as a solid, and its motion in an SVG or a
  GIF. `robot_card.rs` is the README image, `robot_reel.rs` the logo alone
- `people.rs`: projects a person helped build, joined early, and their crew
- `readme_fix.rs`, `readme_check.rs`: dead README images and what replaces them
- `mcp.rs`: the MCP server at `/mcp`. `mcp/tools.rs` has the names and
  descriptions, `mcp/subject.rs` reads names and dates, `mcp/answers.rs` writes
  the answers. `mcp-evals/prompts.json` tests which tool a model picks: run it
  after each change of a name, description, schema or the instructions
- `site_pages.rs`, `endpoints.rs`: the site's page list and the endpoint list,
  which name the closest address in a 404
- `bot.rs`: the `@gitdebt` mention bot; `assets/bot-commands.json` is its one
  command list
- `cargo run -p backend --example gallery` draws all of them from recorded data
- `export.rs`, `aggregate.rs`, `usage.rs`: Postgres-backed data surfaces
- `leaderboard.rs`, `leaderboard_api.rs`: the ranked snapshot and its API
- `github_app.rs`: tokens of the GitHub App that reads public data for the api and
  the workers. The App people sign in with is a separate one (`auth.rs`)
- `github_search.rs`, `github_rank.rs`: GitHub rank and star tiers from search
  counts, paced in the separate search budget
- `repo_endpoints.rs`, `api.rs`: routing and response policy

## Commands

```bash
# Backend
scripts/db.sh up
GITDEBT_TEST_DATABASE_URL=postgres://gitdebt:gitdebt@localhost:5432/gitdebt \
  cargo test --workspace
cargo build --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Frontend
pnpm install --frozen-lockfile
pnpm --filter gitdebt-frontend test          # every scripts/*.test.mjs
PUBLIC_API_BASE=https://api.gitdebt.com \
  pnpm --filter gitdebt-frontend build       # check + build + 3 audit scripts

# Extension
npm --prefix extension ci
npm --prefix extension run package
```

## Required invariants

- Preserve user changes in a dirty worktree; do not rewrite unrelated files.
- Readers must never serve partial cache data. A `*_complete` flag gates reads.
- Writers replace entity data and flip completeness atomically in one
  transaction. Errors must leave data incomplete.
- A refresh reads the repository (its star count) and page 1 of its GitHub
  star history, and replaces only page 1's weeks when
  `star_history::tail_refresh_is_exact` proves every older day unchanged
  (older days can lose stars, never gain them, so a matching count means none
  moved). Otherwise, and at least every 30 days, it re-reads the whole
  history, so unstars of old stars leave the curve too. Only a
  `github_history` series read within the TTL is fresh; frozen stargazer-list
  snapshots and archive or spliced series are always stale, so views and the
  background sweep move them onto GitHub's star history.
- The star queue claims cold repositories someone is watching first (polls
  move `wanted_at`), then other cold repositories, then refreshes. Workers keep
  the last 10% of the hourly GitHub budget for cold repositories. The progress
  position is built from the same claim key.
- The worker lists the repositories of each account that has a page on the site,
  once (`worker::spawn_owner_sweep`), so its profile has figures and can be
  indexed. The sweep reads no star history. `SITE_REPO_PAGES` in `cache.rs` is
  the site's `STATIC_REPO_LIMIT`.
- The worker spreads its GitHub calls over the hour (`Pace::Spread`) and leaves a
  tenth of the budget to the api. A personal token is also its owner's, so
  gitdebt takes at most two fifths of it (`rate_limit::allowance`).
- GitHub 404/deleted/blocked entities are tombstoned. Private ones are parked
  `restricted`, never tombstoned. A request asks GitHub again about either after
  a day.
- The first request for a repository returns its real star history.
  `first_read.rs` reads it from GitHub while the request waits, once for all
  requests and api replicas: the queue row is the lock. Register every route
  that shows the stars of a repository under `first_read::before_data` or
  `before_image`, and add it to `backend/tests/first_read.rs`.
- No answer states a zero or an empty series for a repository that was not
  read. Data that is not ready is a 202 with a `Retry-After` that somebody
  measured, and its job is in the queue. An image keeps the status 200 and says
  it in words, within 3 seconds: GitHub's image proxy gives up after 4 and
  breaks an image with any other status.
- Everything but that first read stays off the request path: refreshes and
  commit analyses are durable queue work. A first health answer waits a few
  seconds for the worker and never does the analysis itself.
- An analysis that runs longer than `repo_analysis::LONG_RUN` keeps its worker
  only while less than half of the pool holds such runs (`long_run`), so a small
  repository never waits for a giant. A request never shortens the back-off of a
  failed job. One that waits for its first analysis goes ahead of all bulk work
  (`WAITING_PRIORITY`), and a reserved worker puts its bulk job back for it.
- The data App signs each git transfer (`GithubClient::git_authorization`):
  GitHub refuses anonymous clones from a busy address. A personal token signs
  none, because it may open private repositories.
- Queue jobs, GitHub budgets, and worker state remain durable in Postgres.
- Validate every repo slug and external registry override.
- Forwarded client-IP headers are trusted only from configured proxies.
- OAuth tokens stay encrypted at rest; session and webhook checks remain
  constant-time.

If `db.rs` or `cache.rs` changes, add a test that exercises the affected cache
or startup invariant.

## Rendering and API contracts

- Renderers are deterministic: identical inputs must produce identical bytes.
- SVGs bake concrete theme colors. A bare asset URL is the finished, static
  sheet and `animate=1` adds the motion. Published snippets carry it.
- Motion is one stylesheet (`motion.rs`) over a finished drawing. `motion::strip`
  removes it, and what is left must be the static asset, byte for byte.
- GitHub shows an SVG through `<img>`: no pointer events, no links inside it, and
  no reduced-motion setting. So each clickable thing is an image of its own in
  the README's `<a>`, and a moving snippet opens with a still source for
  `prefers-reduced-motion`. That source must not name a color scheme: GitHub's
  script pins every source that names the dark one.
- On the site, a line is cut under its lettering by geometry (`label-cut.ts`),
  never by an outline in the paper color: a tool that darkens the page recolors
  the two differently.
- Lettering never lands on lettering. Fit a name with `texture::fit`, which
  measures it, and never by a number of characters. Series names stand in the
  numbered header of `overlay_sheet.rs`, not inside the plot.
- A README's image addresses are a stranger's input. `readme_check.rs` fetches
  them through a client that resolves public addresses only, and calls an image
  broken only on an answer that every reader gets.
- The bot answers only a comment that names it, once, and mentions nobody.
- The robot at rest is the artwork of the logo. `backend/src/robot.rs` and
  `frontend/src/lib/robot.ts` are the same engine over `assets/robot-model.json`,
  and tests hold both to `assets/robot-poses.json` and to the logo. Change both,
  then run `node --experimental-strip-types scripts/robot-files.mjs` in
  `frontend/` and `cargo run -p backend --example logo_assets`.
- Raster and SVG cache keys must include all data-affecting options.
- Date ranges use inclusive `from`/`to` plus optional `rebase=1`; invalid ranges
  return 400.
- Exports, aggregates, cards, leaderboards, and sitemap feeds read Postgres and
  do not call GitHub on their request paths.
- OG images are 1200×630 PNGs.
- Keep README/extension attribution values (`ref=readme`, `ref=extension`)
  stable and out of image URLs.

When adding a repo-health chart: implement a pure renderer with math tests,
wire it through the shared SVG/PNG/WebP dispatcher, then surface it in the
frontend grid.

## Frontend contract

- Astro output stays fully static; do not add a server adapter or
  `prerender = false`. The Worker in `frontend/worker/` serves the built files
  and reports the page reads of crawlers and AI agents to Micaforge. For a
  reader without a browser it does more: it answers `Accept: text/markdown`
  with the page's copy, writes the closest pages into `404.html`, and writes the
  title and figures of a repository or a login that has no built page into the
  same file, with status 200 (`subject.ts`). Rendering and routes stay in the
  build, `_redirects` and `_headers`.
- `.github/workflows/deploy-site.yml` deploys the site on each push and every two
  hours, then sends new and edited pages to IndexNow.
- Every page has a Markdown copy at its address plus `.md`. The API renders the
  pages that `hasLiveMarkdown` in `static-routing.mjs` names. The build writes
  the others from their own HTML (`page-markdown.mjs`), so a new page needs no
  extra work. Put `data-mdast="ignore"` on a control or a drawing that is not
  text.
- `src/data/facts.ts` has the product facts, the limits and the home page's
  questions. `/pricing`, `/docs`, `llms.txt` and the README repeat its words, and
  `facts.test.mjs` compares them.
- `src/content/docs/*.md` is the documentation. A change to an endpoint, a limit
  or an MCP tool changes it in the same commit.
- `build-catalog.ts` is the single build-time catalog source.
- Production catalog failures must fail the build instead of publishing an
  accidentally empty catalog.
- Sitemap URLs must exactly match emitted, indexable pages.
- Never run two frontend builds against one `dist`. `astro build` empties
  `outDir` at startup only, so an overlapping build keeps writing pages from its
  own older catalog window into the same tree. `audit-seo` then fails with
  `Indexable pages outside the sitemap` for those pages, which is not a sitemap
  bug. When you see that failure, make sure that no build is running and compare
  the reported page count with the HTML file count.
- `/report` remains the live client-side discovery route.

## Finish checklist

Run the smallest relevant tests while iterating, then the full affected
backend/frontend/extension checks before handoff. Report any test not run and
any remaining security-audit warning.
