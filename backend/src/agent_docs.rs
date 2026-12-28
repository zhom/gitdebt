//! The Markdown documents that are not about one repository: the home page,
//! the site's static pages, and the complete README embed catalog.
//!
//! A port of `staticMarkdown` / `badgeCatalogMarkdown` in
//! `frontend/src/lib/agent-markdown.ts` plus `frontend/src/pages/index.md.ts`.
//! The static site no longer emits `.md` at all; `<page>.md` redirects here, so
//! these renderers are the only surface serving them and the wording is the
//! wording that shipped.
//!
//! `/badges` is the one document worth an agent's full attention: every asset
//! gitdebt can embed, each as a headed paste-ready snippet, the query reference,
//! and the generic agent prompt whole. Per-repository reports point here instead
//! of repeating it thousands of times.
//!
//! Pure and deterministic: origins in, bytes out. Nothing here reads the clock
//! or the database.

use crate::agent_embeds::{
    QUERY_REFERENCE, asset_section, profile_embed_assets, readme_link, repo_embed_assets,
    rules_section,
};
use crate::agent_markdown::{bullet, document, document_header, fence, origin, outer_fence, table};
use crate::agent_prompt::{PLACEHOLDER_SLUG, repo_agent_prompt};

/// The account name the catalog's profile snippets are written against, the
/// counterpart of [`PLACEHOLDER_SLUG`] for `/api/users/...` assets.
const PLACEHOLDER_LOGIN: &str = "LOGIN";

/// One page of the static site, in the words its HTML counterpart uses. The
/// list is the frontend's `STATIC_PAGES`, and the titles and descriptions are
/// the ones the HTML `<title>`/`<meta>` carry, so an agent that reads the
/// Markdown and an agent that reads the page agree on what the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticPage {
    pub path: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

const STATIC_PAGES: &[StaticPage] = &[
    StaticPage {
        path: "404",
        title: "Page not found",
        description: "Search for a public GitHub repository report on gitdebt.",
    },
    StaticPage {
        path: "about",
        title: "About gitdebt",
        description: "How gitdebt collects and presents public GitHub repository analytics.",
    },
    StaticPage {
        path: "badges",
        title: "GitHub repository badges",
        description: "Badges and README images for public GitHub repositories.",
    },
    StaticPage {
        path: "compare",
        title: "Compare GitHub repositories",
        description: "Compare star history and growth for public GitHub repositories.",
    },
    StaticPage {
        path: "fix",
        title: "Fix broken README images",
        description: "Find the images of a public README that no longer load, and replace them.",
    },
    StaticPage {
        path: "leaderboard",
        title: "GitHub repository leaderboard",
        description: "Public repositories ranked by stars and recent growth.",
    },
    StaticPage {
        path: "privacy",
        title: "gitdebt privacy policy",
        description: "The gitdebt privacy and public-data policy.",
    },
    StaticPage {
        path: "profile",
        title: "GitHub profile statistics",
        description: "Open aggregate statistics for a user's public GitHub repositories.",
    },
    StaticPage {
        path: "report",
        title: "GitHub repository report",
        description: "Open the live analysis of a public repository.",
    },
    StaticPage {
        path: "terms",
        title: "gitdebt terms",
        description: "Terms for using gitdebt and its public analytics API.",
    },
];

/// The static page at a site path, if there is one.
///
/// Surrounding slashes are tolerated so the route can hand over whatever the
/// URL carried; nothing else is normalized, because a static path that differs
/// in case is a different URL and must not be answered from here.
pub fn static_page(path: &str) -> Option<&'static StaticPage> {
    let path = path.trim_matches('/');
    STATIC_PAGES.iter().find(|page| page.path == path)
}

/// `/` — the entry document. Reached at `/api/md/`, so it names the one URL
/// shape that answers for any public repository rather than only the curated
/// links the HTML home page offers.
pub fn render_home(site: &str, api: &str) -> String {
    let (site, api) = (origin(site), origin(api));
    let sections = [
        document_header("gitdebt", &format!("{site}/")),
        "> Star history and repository-health analytics for public GitHub repositories."
            .to_string(),
        "gitdebt shows star history, growth, contributors, ownership, language activity, \
         file change frequency, fix-labelled changes, maintenance cadence, and \
         README-ready media. Private repositories are never analyzed or counted."
            .to_string(),
        "The homepage carries a live health scorecard: four readings from a repository's \
         own commit history. They are maintenance (commits in the trailing 90 days \
         against the 90 before), ownership (how many contributors write half the \
         commits), repair load (the fix-labelled share of file changes), and debt \
         markers (TODO/FIXME movement)."
            .to_string(),
        bullet([
            format!("[Analyze a repository]({site}/report)"),
            format!("[Repository leaderboard]({site}/leaderboard)"),
            format!("[Compare repositories]({site}/compare)"),
            format!("[Badge catalog]({site}/badges)"),
            format!("[About and API behavior]({site}/about)"),
            format!(
                "[Live Markdown report for any public repository]({api}/api/repos/{PLACEHOLDER_SLUG}/report.md)"
            ),
        ]),
    ];
    document(&sections)
}

/// One static page. `/badges` is the catalog rather than a stub, exactly as the
/// prerendered site served it.
pub fn render_static(page: &StaticPage, site: &str, api: &str) -> String {
    if page.path == "badges" {
        return render_badge_catalog(site, api);
    }

    let site = origin(site);
    let sections = [
        document_header(page.title, &format!("{site}/{}", page.path)),
        format!("> {}", page.description),
        "gitdebt reports star history, growth, contributors, ownership \
         concentration, language activity, file change frequency, fix-labelled \
         changes, maintenance cadence, and README-ready media for public GitHub \
         repositories."
            .to_string(),
        bullet([
            format!("Repository report: {site}/report"),
            format!("Repository leaderboard: {site}/leaderboard"),
            format!("Compare repositories: {site}/compare"),
            format!("README asset catalog: {site}/badges.md"),
            format!("API behaviour and methodology: {site}/about"),
            format!("Agent index: {site}/llms.txt"),
        ]),
    ];
    document(&sections)
}

/// `/badges` — every asset, every snippet, in a form an agent can act on
/// without a second request.
pub fn render_badge_catalog(site: &str, api: &str) -> String {
    let (site, api) = (origin(site), origin(api));
    let repo_link = readme_link(site, &format!("/{PLACEHOLDER_SLUG}"));
    let profile_link = readme_link(site, &format!("/{PLACEHOLDER_LOGIN}"));

    let mut sections = vec![
        document_header(
            "Everything gitdebt can embed in a README",
            &format!("{site}/badges"),
        ),
        "> Star-history charts, a metrics badge, signal badges, repository and \
         maintainer cards, clickable contributors, a tabbed panel, eight \
         repository-health charts, and a social preview. Every asset is a plain public \
         image URL."
            .to_string(),
        format!(
            "Replace `{PLACEHOLDER_SLUG}` with a lowercased `owner/repo` slug, and \
             `{PLACEHOLDER_LOGIN}` with a GitHub account name. Change nothing else."
        ),
        rules_section(),
        "## Repository assets".to_string(),
    ];

    for asset in repo_embed_assets(PLACEHOLDER_SLUG) {
        sections.push(asset_section(api, &asset, &repo_link));
    }

    sections.push("## Profile assets".to_string());
    for asset in profile_embed_assets(PLACEHOLDER_LOGIN) {
        sections.push(asset_section(api, &asset, &profile_link));
    }

    sections.push(format!(
        "## Multi-repository overlay\n\nOne chart, several series, for a \
         comparison table or a docs page.\n\n{}",
        fence(
            "markdown",
            &format!(
                "![Star history comparison]({api}/api/chart.svg?repos=owner%2Frepo%2Cother%2Frepo&rebase=1&theme=dark)"
            )
        )
    ));
    sections.push(parameter_section());
    sections.push(
        "## Agent prompt\n\nThe `/badges` page and every repository report carry an *Ask \
         an agent* button that copies this prompt, filled in for the repository being \
         viewed. The generic form:"
            .to_string(),
    );
    // The prompt carries fenced snippets of its own, so it needs a fence one
    // backtick longer than anything inside it or the catalog ends mid-document.
    sections.push(outer_fence(
        "markdown",
        repo_agent_prompt(PLACEHOLDER_SLUG, site, api, None).trim_end(),
    ));

    document(&sections)
}

fn parameter_section() -> String {
    format!(
        "## Query parameters\n\n{}",
        table(
            &["Parameter", "Applies to", "Effect"],
            &QUERY_REFERENCE
                .iter()
                .map(|entry| vec![
                    format!("`{}`", entry.param),
                    entry.applies.to_string(),
                    entry.effect.to_string(),
                ])
                .collect::<Vec<_>>()
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_embeds::{EmbedGroup, asset_url};

    const SITE: &str = "https://gitdebt.com";
    const API: &str = "https://api.gitdebt.com";

    #[test]
    fn static_pages_resolve_by_exact_path() {
        assert_eq!(
            static_page("about").map(|page| page.title),
            Some("About gitdebt")
        );
        // The route may hand over the path with its slashes still attached.
        assert_eq!(static_page("/terms/"), static_page("terms"));
        // A repository slug must fall through to the repository renderer.
        assert!(static_page("facebook/react").is_none());
        assert!(static_page("About").is_none());
        assert!(static_page("").is_none());
    }

    #[test]
    fn home_document_is_stable() {
        let expected = r##"# gitdebt

Canonical HTML: https://gitdebt.com/

> Star history and repository-health analytics for public GitHub repositories.

gitdebt shows star history, growth, contributors, ownership, language activity, file change frequency, fix-labelled changes, maintenance cadence, and README-ready media. Private repositories are never analyzed or counted.

The homepage carries a live health scorecard: four readings from a repository's own commit history. They are maintenance (commits in the trailing 90 days against the 90 before), ownership (how many contributors write half the commits), repair load (the fix-labelled share of file changes), and debt markers (TODO/FIXME movement).

- [Analyze a repository](https://gitdebt.com/report)
- [Repository leaderboard](https://gitdebt.com/leaderboard)
- [Compare repositories](https://gitdebt.com/compare)
- [Badge catalog](https://gitdebt.com/badges)
- [About and API behavior](https://gitdebt.com/about)
- [Live Markdown report for any public repository](https://api.gitdebt.com/api/repos/OWNER/REPO/report.md)
"##;
        assert_eq!(render_home(SITE, API), expected);
        // A configured origin with a trailing slash must not double it, and
        // that holds for the API origin as much as for the site's.
        assert_eq!(
            render_home("https://gitdebt.com/", "https://api.gitdebt.com/"),
            expected
        );
    }

    #[test]
    fn static_document_is_stable() {
        let expected = r##"# About gitdebt

Canonical HTML: https://gitdebt.com/about

> How gitdebt collects and presents public GitHub repository analytics.

gitdebt reports star history, growth, contributors, ownership concentration, language activity, file change frequency, fix-labelled changes, maintenance cadence, and README-ready media for public GitHub repositories.

- Repository report: https://gitdebt.com/report
- Repository leaderboard: https://gitdebt.com/leaderboard
- Compare repositories: https://gitdebt.com/compare
- README asset catalog: https://gitdebt.com/badges.md
- API behaviour and methodology: https://gitdebt.com/about
- Agent index: https://gitdebt.com/llms.txt
"##;
        let page = static_page("about").expect("about page");
        assert_eq!(render_static(page, SITE, API), expected);
    }

    /// `/badges` is the catalog, not a stub, exactly as the prerendered site
    /// served it — the route dispatches on the page list alone.
    #[test]
    fn badges_static_page_renders_the_catalog() {
        let page = static_page("badges").expect("badges page");
        assert_eq!(
            render_static(page, SITE, API),
            render_badge_catalog(SITE, API)
        );
    }

    /// The catalog's own bytes. The embedded prompt is asserted against
    /// [`repo_agent_prompt`] rather than duplicated into this golden: it must be
    /// that renderer's output verbatim, and a second copy here would only make
    /// one edit fail twice.
    #[test]
    fn badge_catalog_document_is_stable() {
        let rendered = render_badge_catalog(SITE, API);
        let (frame, prompt) = rendered
            .split_once("````markdown\n")
            .expect("the prompt is wrapped in a four-backtick fence");
        assert_eq!(
            frame,
            r##"# Everything gitdebt can embed in a README

Canonical HTML: https://gitdebt.com/badges

> Star-history charts, a metrics badge, signal badges, repository and maintainer cards, clickable contributors, a tabbed panel, eight repository-health charts, and a social preview. Every asset is a plain public image URL.

Replace `OWNER/REPO` with a lowercased `owner/repo` slug, and `LOGIN` with a GitHub account name. Change nothing else.

## Embedding rules

- You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.
- Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.
- Published snippets move. `animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. The bare URL is the finished, static image, so remove `animate=1` for a still README. Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.
- Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.
- Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.
- Write alt text that says what the image shows, not "chart".
- A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.

## Repository assets

### Metrics badge

Stars and forks in one chip, served from gitdebt's cache.

Goes in the badge row directly under the project title, alongside CI and license badges.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars%2Cforks&theme=dark" />
    <img alt="OWNER/REPO stars and forks" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks&theme=light" />
  </picture>
</a>
```

### Earned signal badge

One claim that the repository's data supports: actively maintained, community powered, star momentum, or contributor ready.

Goes in the badge row, only for signals the repository has earned.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=active&theme=dark" />
    <img alt="OWNER/REPO actively maintained" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?signal=active&theme=light" />
  </picture>
</a>
```

### GitHub rank badge

The repository's rank among all GitHub repositories by stars, or its star count until it is in the top 100,000.

Goes in the badge row, next to the metrics badge.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?type=rank&theme=dark" />
    <img alt="OWNER/REPO GitHub star rank" src="https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?type=rank&theme=light" />
  </picture>
</a>
```

### Star history

The full cumulative star curve, served from Postgres.

Goes in a `## Star history` section near the bottom of the README, above License.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Repository card

Stars, forks, contributors, languages, and a 90-day sparkline in one panel.

Goes in an About or Project status section, or a docs-site sidebar.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO repository statistics" src="https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Stars versus downloads

Star growth against package-registry downloads, for projects that publish a package.

Goes in next to the star-history chart, when the project ships a package.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg?theme=dark" />
    <img alt="OWNER/REPO stars versus package downloads" src="https://api.gitdebt.com/api/repos/OWNER/REPO/usage.svg?theme=light" />
  </picture>
</a>
```

### Clickable contributors

The top contributors as tiles. Each tile links to that person's GitHub profile, names them, and turns by itself to show their commits and their last twelve months. The last tile invites the reader to contribute. Each URL addresses a rank, so the row changes with the ranking. Add a line for each further rank.

Goes in a Contributors or Thanks section.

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

### Tabbed panel

Stars, commits and people in one place. A click on a name opens that chart and closes the others, with no script.

Goes in a Project activity section, in place of separate charts.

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

### Commit skyline

The last 52 weeks, one column for each day, the busiest in red.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO commit skyline" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/heatmap.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Commits per month

Commits per month as solid columns, the busiest in red.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO commit trend" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/commit-trend.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Contributors

Everyone who made a commit, the most active first.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO contributors" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Top contributors

The people who write the most commits, each on their own column.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO top contributors" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bus-factor.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Language activity

Lines of code by language across the analyzed history.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO language activity" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/lines.svg?theme=light&animate=1" />
  </picture>
</a>
```

### File change frequency

The files the most commits touch, dependency manifests excluded.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO file change frequency" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/top-files.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Fix-labelled changes

Files most often touched by commits whose message reads like a fix.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO fix-labelled changes" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/bug-magnets.svg?theme=light&animate=1" />
  </picture>
</a>
```

### TODO/FIXME movement

The running count of TODO and FIXME markers across the analyzed commits.

Goes in a Project health or Contributing section.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO recent TODO and FIXME movement" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/todo-trend.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Social preview

A 1200x630 PNG for link unfurls on social platforms and chat apps.

Goes in a docs-site `og:image` meta tag, not the README.

```markdown
[![OWNER/REPO on gitdebt](https://api.gitdebt.com/api/repos/OWNER/REPO/og.png)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

## Profile assets

### Profile card

Photo, stars, commits, languages, and the star history of all public repositories in one panel.

Goes in the top of a profile README, under the introduction.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=dark&animate=1" />
    <img alt="LOGIN on GitHub" src="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Projects you helped build

Other people's projects with your commits in them, as tiles. Each tile opens the repository and turns by itself to show your commits and your last twelve months. Each URL addresses a rank, so the row changes with your work.

Goes in a profile README, under a `## Projects I helped build` heading.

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

### There early

The star curve of a project that grew after your first commit in it, with that commit flagged at the star count of its day.

Goes in a profile README, below the card.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=dark&animate=1" />
    <img alt="A project LOGIN joined early" src="https://api.gitdebt.com/api/users/LOGIN/stats/early.svg?theme=light&animate=1" />
  </picture>
</a>
```

### People you build with

The people with commits in the same projects, as tiles. Each tile opens that person's gitdebt page. Each URL addresses a rank.

Goes in a profile README, under a `## People I build with` heading.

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

### Repositories as blocks

Your most starred repositories as cubes. The volume of a cube is its stars.

Goes in a profile README, in place of a trophy widget.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=dark&animate=1" />
    <img alt="LOGIN repositories by stars" src="https://api.gitdebt.com/api/users/LOGIN/stats/repositories.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Aggregate star history

One curve summing star growth across every public repository owned.

Goes in a profile README, below the card.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=dark&animate=1" />
    <img alt="Aggregate star history across LOGIN's public repositories" src="https://api.gitdebt.com/api/users/LOGIN/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Contribution footprint

Authored work in owned projects versus other people's projects.

Goes in a profile README, in place of a contribution-count widget.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=dark&animate=1" />
    <img alt="LOGIN contribution footprint" src="https://api.gitdebt.com/api/users/LOGIN/stats/contributions.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Language footprint

Lines of code by language across every analyzed owned repository.

Goes in a profile README, next to the contribution footprint.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=dark&animate=1" />
    <img alt="LOGIN language footprint" src="https://api.gitdebt.com/api/users/LOGIN/stats/languages.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Commit activity

Every commit of the last 52 weeks, summed across owned repositories.

Goes in a profile README, as the activity strip.

```html
<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=dark&animate=1" />
    <img alt="LOGIN commit activity" src="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=light&animate=1" />
  </picture>
</a>
```

### Social preview

A 1200x630 PNG for link unfurls.

Goes in a personal site's `og:image` meta tag.

```markdown
[![LOGIN on gitdebt](https://api.gitdebt.com/api/users/LOGIN/og.png)](https://gitdebt.com/LOGIN?ref=readme)
```

## Multi-repository overlay

One chart, several series, for a comparison table or a docs page.

```markdown
![Star history comparison](https://api.gitdebt.com/api/chart.svg?repos=owner%2Frepo%2Cother%2Frepo&rebase=1&theme=dark)
```

## Query parameters

| Parameter | Applies to | Effect |
| --- | --- | --- |
| `theme=light\|dark` | every SVG and raster asset | Bakes that palette into the output. Default is light. |
| `animate=1` | SVG charts, cards, and badges | Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame. |
| `ground=1` | SVG charts | Paints the sheet's own background, for a page whose theme is unknown. |
| `from=YYYY-MM-DD&to=YYYY-MM-DD` | star-history charts | Inclusive date window. An invalid or inverted range is a 400. |
| `rebase=1` | star-history charts | Starts every series at zero, so projects of different ages compare fairly. |
| `type=date\|timeline` | star-history charts | Calendar dates, or days since the first star. |
| `log=1` | star-history charts | Logarithmic y axis. |
| `repos=owner/repo,owner/repo` | /api/chart.svg | Overlays several repositories on one chart. |
| `metrics=stars,forks,downloads` | /badge.svg | Chooses the chips and their order. `downloads` needs a published package. |
| `signal=active\|community\|momentum\|contributor-ready` | /badge.svg | Shows one signal, or the metrics badge while the repository does not hold it. |
| `hide_border=1, hide_title=1, card_width=N` | /card.svg | Trims the card for tight layouts. |

## Agent prompt

The `/badges` page and every repository report carry an *Ask an agent* button that copies this prompt, filled in for the repository being viewed. The generic form:

"##
        );
        assert_eq!(
            prompt,
            format!(
                "{}\n````\n",
                repo_agent_prompt(PLACEHOLDER_SLUG, SITE, API, None).trim_end()
            )
        );
    }

    /// The embedded prompt carries fenced snippets of its own. If its wrapper
    /// were a three-backtick fence the prompt's first snippet would close it and
    /// the rest of the catalog would render as prose — silently, for every agent
    /// that reads it.
    #[test]
    fn badge_catalog_wraps_the_prompt_in_a_longer_fence() {
        let rendered = render_badge_catalog(SITE, API);
        let outer: Vec<&str> = rendered
            .lines()
            .filter(|line| line.starts_with("````"))
            .collect();
        assert_eq!(outer, vec!["````markdown", "````"]);
        assert!(rendered.ends_with("\n````\n"));

        let prompt = rendered
            .split_once("````markdown\n")
            .expect("outer fence")
            .1;
        // The prompt's three `<picture>` snippets keep their own fences intact.
        assert_eq!(prompt.matches("```html\n<a href=").count(), 3);
        // Those three and the repair command.
        assert_eq!(prompt.matches("\n```\n").count(), 4);
    }

    /// Every asset the catalog is the catalog *of* has to appear in it: a
    /// dropped asset is invisible in a 20-section document.
    #[test]
    fn every_asset_is_published_with_its_snippet() {
        let rendered = render_badge_catalog(SITE, API);
        let assets = repo_embed_assets(PLACEHOLDER_SLUG)
            .into_iter()
            .chain(profile_embed_assets(PLACEHOLDER_LOGIN));
        for asset in assets {
            assert!(
                rendered.contains(&format!("Goes in {}.", asset.placement)),
                "{} lost its placement",
                asset.id
            );
            // A themed asset's dark URL is a `srcset`, where commas are encoded.
            let url = match asset.themed {
                true => {
                    crate::agent_embeds::srcset_url(&asset_url(API, &asset, Some("dark"), None))
                }
                false => asset_url(API, &asset, None, None),
            };
            assert!(rendered.contains(&url), "{} lost its URL", asset.id);
            // Attribution rides the link, never the image URL.
            assert!(!asset.path.contains("ref=readme"));
        }
        // Health charts are catalogued in full here, not summarized as a table.
        assert!(
            repo_embed_assets(PLACEHOLDER_SLUG)
                .iter()
                .any(|asset| asset.group == EmbedGroup::Health)
        );
    }

    /// Half the documented parameters carry a pipe in their own syntax, so the
    /// query reference is the one table in this repository whose real data
    /// depends on the shared escaping.
    #[test]
    fn the_query_reference_escapes_its_own_pipes() {
        let rendered = parameter_section();
        assert!(rendered.contains("| `theme=light\\|dark` |"));
        assert!(rendered.contains("| `type=date\\|timeline` |"));
        assert!(!rendered.contains("`theme=light|dark`"));
    }

    #[test]
    fn identical_input_renders_identical_bytes() {
        assert_eq!(render_home(SITE, API), render_home(SITE, API));
        // Both origins are normalized upstream; neither may produce `host//path`.
        assert_eq!(
            render_badge_catalog(SITE, API),
            render_badge_catalog("https://gitdebt.com/", "https://api.gitdebt.com/")
        );
        let page = static_page("privacy").expect("privacy page");
        assert_eq!(
            render_static(page, SITE, API),
            render_static(page, SITE, API)
        );
    }

    /// No origin is baked in: both come from `ApiState`.
    #[test]
    fn origins_come_from_the_caller() {
        let rendered =
            render_badge_catalog("https://staging.example", "https://api.staging.example");
        assert!(!rendered.contains("gitdebt.com"));
        assert!(rendered.contains("Canonical HTML: https://staging.example/badges"));
        assert!(
            render_home("https://staging.example", "https://api.staging.example")
                .contains("https://api.staging.example/api/repos/OWNER/REPO/report.md")
        );
    }
}
