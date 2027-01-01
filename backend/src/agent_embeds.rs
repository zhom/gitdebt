//! The catalog of everything gitdebt can put in somebody else's README, and
//! the rules for putting it there correctly.
//!
//! A faithful port of `frontend/src/lib/readme-embeds.ts`. Both copies exist on
//! purpose: the frontend renders the human `/badges` page and the "Ask an
//! agent" clipboard prompt in the browser, while every `.md` surface is now
//! answered by the API. `backend/tests/fixtures/embed-parity.md` is the golden
//! both languages assert against — from `backend/tests/parity.rs` here and
//! `frontend/scripts/embed-parity.test.mjs` there — so a snippet edited on one
//! side and not the other turns a test red instead of shipping two different
//! READMEs.
//!
//! Everything here is pure and deterministic given a slug and an API origin —
//! no wall clock, no database — so the snippet a visitor copies and the snippet
//! an agent fetches are byte-identical.

use crate::agent_markdown::{bullet, fence};

/// The surface an asset describes, which decides how it is grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbedGroup {
    Headline,
    Health,
    Social,
}

/// One embeddable asset, already pointed at a concrete repository or account.
#[derive(Debug, Clone)]
pub struct EmbedAsset {
    pub id: &'static str,
    /// Display name, also the Markdown heading the snippet sits under.
    pub name: &'static str,
    /// One line: what a reader learns from it.
    pub purpose: &'static str,
    /// Path under the API origin, including any asset-defining query.
    pub path: String,
    /// Alt text. Descriptive, because README images are read by screen readers.
    pub alt: String,
    /// Whether light and dark variants are both worth publishing. False for
    /// assets that ship one baked appearance (social PNGs, the contributor
    /// grid).
    pub themed: bool,
    /// Every encoding the asset's route actually answers with, best first.
    pub formats: &'static [&'static str],
    pub group: EmbedGroup,
    /// Where the asset earns its place, in words an agent can act on.
    pub placement: &'static str,
    /// Set when the asset publishes several images behind native tabs. The
    /// first one is the image [`EmbedAsset::path`] names.
    pub tabs: Option<Vec<EmbedTab>>,
    /// Set when the asset publishes a grid of rank-addressed images rather than
    /// the single image [`EmbedAsset::path`] names. [`EmbedAsset::path`] is
    /// still the first slot, so previews and format swaps keep working.
    pub grid: Option<EmbedGrid>,
}

/// One tab of a panel.
#[derive(Debug, Clone)]
pub struct EmbedTab {
    pub label: &'static str,
    pub path: String,
    pub alt: String,
}

/// A grid of rank-addressed images, each in its own link.
///
/// One `<a><img></a>` per slot rather than one linked image: an SVG embedded
/// through `<img>` renders as an image and not as a document, so an `<a>` drawn
/// inside it is inert. The only way to give twelve faces twelve destinations is
/// twelve elements.
#[derive(Debug, Clone)]
pub struct EmbedGrid {
    /// The rank-addressed route. `{route}/{rank}` redirects to whoever holds
    /// that rank right now, and `{route}/{rank}/avatar.svg` renders them.
    pub route: String,
    /// How many slots the pasted markup carries. Ranks past the end of the list
    /// render an empty image, so this is a ceiling and never a claim.
    pub slots: usize,
    /// Per-slot alt text, suffixed with the slot's 1-based rank.
    pub alt: String,
    /// What one slot is, and what a click on it opens.
    pub kind: &'static str,
    pub opens: &'static str,
    /// Whether the grid ends with an open place that invites the reader.
    pub invite: bool,
    /// The text of the attributed link under the grid.
    pub caption: String,
}

/// Routes that rasterize but do not animate.
const STILL_FORMATS: &[&str] = &["svg", "png", "webp"];
/// Routes wired through `animated_gif`: `chart`, `card`, and every `stats/*`.
const MOTION_FORMATS: &[&str] = &["svg", "png", "webp", "gif"];
/// `og` is a social preview; it has no vector form to serve.
const SOCIAL_FORMATS: &[&str] = &["png", "webp"];

const HEALTH_PLACEMENT: &str = "a Project health or Contributing section";

/// People a published crew shows. With the open place at its end that is one
/// full row of a README, and six lines a maintainer can read before pasting.
const CREW_SLOTS: usize = 5;
/// Rendered width of one tile, in CSS pixels: six to a row on a desktop, two
/// on a phone.
const TILE_PX: u32 = 128;

/// What a published snippet does about motion.
///
/// GitHub passes an SVG through its image proxy byte for byte and plays its CSS
/// animation. It does not pass the reader's reduced-motion setting into the
/// image, so the snippet answers that setting itself, in its first source.
/// That source names no color scheme on purpose: GitHub's script rewrites every
/// source that names the dark one, which would pin the still image for every
/// reader on a dark theme. It carries `ground=1` so it reads on either page.
pub const MOTION_RULE: &str = "Published snippets move. `animate=1` plays in a GitHub \
     README, while the image is on screen. Readers who ask for reduced motion get the \
     still source at the top of the `<picture>`. The bare URL is the finished, static \
     image, so remove `animate=1` for a still README. Use the `.gif` variant where an \
     SVG shows as one static frame: npm, PyPI, and Docker Hub.";

/// Repository-health charts share a route shape, a caveat, and a placement.
struct HealthChart {
    id: &'static str,
    name: &'static str,
    purpose: &'static str,
    alt: &'static str,
}

const HEALTH_CHARTS: &[HealthChart] = &[
    HealthChart {
        id: "heatmap",
        name: "Commit skyline",
        purpose: "The last 52 weeks, one column for each day, the busiest in red.",
        alt: "commit skyline",
    },
    HealthChart {
        id: "commit-trend",
        name: "Commits per month",
        purpose: "Commits per month as solid columns, the busiest in red.",
        alt: "commit trend",
    },
    HealthChart {
        id: "contributors",
        name: "Contributors",
        purpose: "Everyone who made a commit, the most active first.",
        alt: "contributors",
    },
    HealthChart {
        id: "bus-factor",
        name: "Top contributors",
        purpose: "The people who write the most commits, each on their own column.",
        alt: "top contributors",
    },
    HealthChart {
        id: "lines",
        name: "Language activity",
        purpose: "Lines of code by language across the analyzed history.",
        alt: "language activity",
    },
    HealthChart {
        id: "top-files",
        name: "File change frequency",
        purpose: "The files the most commits touch, dependency manifests excluded.",
        alt: "file change frequency",
    },
    HealthChart {
        id: "bug-magnets",
        name: "Fix-labelled changes",
        purpose: "Files most often touched by commits whose message reads like a fix.",
        alt: "fix-labelled changes",
    },
    HealthChart {
        id: "todo-trend",
        name: "TODO/FIXME movement",
        purpose: "The running count of TODO and FIXME markers across the analyzed commits.",
        alt: "recent TODO and FIXME movement",
    },
];

/// Everything embeddable for one repository, in the order a README would want
/// it: the badge row first, then the chart most projects came for, then the
/// evidence a reader would ask for next.
pub fn repo_embed_assets(slug: &str) -> Vec<EmbedAsset> {
    let base = format!("/api/repos/{slug}");
    let mut assets = vec![
        EmbedAsset {
            id: "badge-metrics",
            name: "Metrics badge",
            purpose: "Stars and forks in one chip, served from gitdebt's cache.",
            path: format!("{base}/badge.svg?metrics=stars,forks"),
            alt: format!("{slug} stars and forks"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the badge row directly under the project title, alongside CI and license badges",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "badge-signal",
            name: "Earned signal badge",
            purpose: "One claim that the repository's data supports: actively maintained, community powered, star momentum, or contributor ready.",
            path: format!("{base}/badge.svg?signal=active"),
            alt: format!("{slug} actively maintained"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the badge row, only for signals the repository has earned",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "badge-rank",
            name: "GitHub rank badge",
            purpose: "The repository's rank among all GitHub repositories by stars, or its star \
                      count until it is in the top 100,000.",
            path: format!("{base}/badge.svg?type=rank"),
            alt: format!("{slug} GitHub star rank"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the badge row, next to the metrics badge",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "chart",
            name: "Star history",
            purpose: "The full cumulative star curve, served from Postgres.",
            path: format!("{base}/chart.svg"),
            alt: format!("{slug} star history"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a `## Star history` section near the bottom of the README, above License",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "chart-robot",
            name: "Star history with a rider",
            purpose: "The star curve with the gitdebt robot on the pen. Its eyes turn to stars \
                      at each milestone.",
            path: format!("{base}/chart.svg?pen=robot"),
            alt: format!("{slug} star history, drawn by the gitdebt robot"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the `## Star history` section, in place of the plain chart",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "robot",
            name: "Star robot",
            purpose: "The gitdebt robot with the star count on its visor. It turns around once \
                      and counts up again.",
            path: format!("{base}/robot.svg"),
            alt: format!("{slug} stars on the visor of the gitdebt robot"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the top of the README, under the title",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "card",
            name: "Repository card",
            purpose: "Stars, forks, contributors, languages, and a 90-day sparkline in one panel.",
            path: format!("{base}/card.svg"),
            alt: format!("{slug} repository statistics"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "an About or Project status section, or a docs-site sidebar",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "usage",
            name: "Stars versus downloads",
            purpose: "Star growth against package-registry downloads, for projects that publish a package.",
            path: format!("{base}/usage.svg"),
            alt: format!("{slug} stars versus package downloads"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "next to the star-history chart, when the project ships a package",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "contributor-grid",
            name: "Clickable contributors",
            purpose: "The top contributors as tiles. Each tile links to that person's \
                      GitHub profile, names them, and turns by itself to show their \
                      commits and their last twelve months. The last tile invites the \
                      reader to contribute. Each URL addresses a rank, so the row \
                      changes with the ranking. Add a line for each further rank.",
            // Rank zero: the asset's own path is the first slot, so a preview
            // or a format swap resolves to a real image rather than a template.
            path: format!("{base}/contributors/0/tile.svg"),
            alt: format!("{slug} contributor 1"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a Contributors or Thanks section",
            tabs: None,
            grid: Some(EmbedGrid {
                route: format!("{base}/contributors"),
                slots: CREW_SLOTS,
                alt: format!("{slug} contributor"),
                kind: "Contributor",
                opens: "the GitHub profile",
                invite: true,
                caption: "Contributors on gitdebt".to_string(),
            }),
        },
        EmbedAsset {
            id: "panel",
            name: "Tabbed panel",
            purpose: "Stars, commits and people in one place. A click on a name opens \
                      that chart and closes the others, with no script.",
            path: format!("{base}/chart.svg"),
            alt: format!("{slug} star history"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a Project activity section, in place of separate charts",
            tabs: Some(vec![
                EmbedTab {
                    label: "Stars",
                    path: format!("{base}/chart.svg"),
                    alt: format!("{slug} star history"),
                },
                EmbedTab {
                    label: "Commits",
                    path: format!("{base}/stats/heatmap.svg"),
                    alt: format!("{slug} commit skyline"),
                },
                EmbedTab {
                    label: "People",
                    path: format!("{base}/stats/bus-factor.svg"),
                    alt: format!("{slug} top contributors"),
                },
            ]),
            grid: None,
        },
    ];
    assets.extend(HEALTH_CHARTS.iter().map(|chart| EmbedAsset {
        id: chart.id,
        name: chart.name,
        purpose: chart.purpose,
        path: format!("{base}/stats/{}.svg", chart.id),
        alt: format!("{slug} {}", chart.alt),
        themed: true,
        formats: MOTION_FORMATS,
        group: EmbedGroup::Health,
        placement: HEALTH_PLACEMENT,
        tabs: None,
        grid: None,
    }));
    assets.push(EmbedAsset {
        id: "og",
        name: "Social preview",
        purpose: "A 1200x630 PNG for link unfurls on social platforms and chat apps.",
        path: format!("{base}/og.png"),
        alt: format!("{slug} on gitdebt"),
        themed: false,
        formats: SOCIAL_FORMATS,
        group: EmbedGroup::Social,
        placement: "a docs-site `og:image` meta tag, not the README",
        tabs: None,
        grid: None,
    });
    assets
}

/// Everything embeddable for one maintainer account or organization.
pub fn profile_embed_assets(login: &str) -> Vec<EmbedAsset> {
    let base = format!("/api/users/{login}");
    vec![
        EmbedAsset {
            id: "card",
            name: "Profile card",
            purpose: "Photo, stars, commits, languages, and the star history of all public repositories in one panel.",
            path: format!("{base}/card.svg"),
            alt: format!("{login} on GitHub"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "the top of a profile README, under the introduction",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "helped",
            name: "Projects you helped build",
            purpose: "Other people's projects with your commits in them, as tiles. Each tile \
                      opens the repository and turns by itself to show your commits and your \
                      last twelve months. Each URL addresses a rank, so the row changes with \
                      your work.",
            path: format!("{base}/helped/0/tile.svg"),
            alt: format!("{login} project 1"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a profile README, under a `## Projects I helped build` heading",
            tabs: None,
            grid: Some(EmbedGrid {
                route: format!("{base}/helped"),
                slots: CREW_SLOTS + 1,
                alt: format!("{login} project"),
                kind: "Project",
                opens: "the repository",
                invite: false,
                caption: format!("{login} on gitdebt"),
            }),
        },
        EmbedAsset {
            id: "early",
            name: "There early",
            purpose: "The star curve of a project that grew after your first commit in it, \
                      with that commit flagged at the star count of its day.",
            path: format!("{base}/stats/early.svg"),
            alt: format!("A project {login} joined early"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a profile README, below the card",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "crew",
            name: "People you build with",
            purpose: "The people with commits in the same projects, as tiles. Each tile \
                      opens that person's gitdebt page. Each URL addresses a rank.",
            path: format!("{base}/crew/0/tile.svg"),
            alt: format!("{login} builds with 1"),
            themed: true,
            formats: STILL_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a profile README, under a `## People I build with` heading",
            tabs: None,
            grid: Some(EmbedGrid {
                route: format!("{base}/crew"),
                slots: CREW_SLOTS + 1,
                alt: format!("{login} builds with"),
                kind: "Person",
                opens: "their gitdebt page",
                invite: false,
                caption: format!("{login} on gitdebt"),
            }),
        },
        EmbedAsset {
            id: "repositories",
            name: "Repositories as blocks",
            purpose: "Your most starred repositories as cubes. The volume of a cube is its stars.",
            path: format!("{base}/stats/repositories.svg"),
            alt: format!("{login} repositories by stars"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a profile README, in place of a trophy widget",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "chart",
            name: "Aggregate star history",
            purpose: "One curve summing star growth across every public repository owned.",
            path: format!("{base}/chart.svg"),
            alt: format!("Aggregate star history across {login}'s public repositories"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Headline,
            placement: "a profile README, below the card",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "contributions",
            name: "Contribution footprint",
            purpose: "Authored work in owned projects versus other people's projects.",
            path: format!("{base}/stats/contributions.svg"),
            alt: format!("{login} contribution footprint"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Health,
            placement: "a profile README, in place of a contribution-count widget",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "languages",
            name: "Language footprint",
            purpose: "Lines of code by language across every analyzed owned repository.",
            path: format!("{base}/stats/languages.svg"),
            alt: format!("{login} language footprint"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Health,
            placement: "a profile README, next to the contribution footprint",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "commit-activity",
            name: "Commit activity",
            purpose: "Every commit of the last 52 weeks, summed across owned repositories.",
            path: format!("{base}/stats/commit-activity.svg"),
            alt: format!("{login} commit activity"),
            themed: true,
            formats: MOTION_FORMATS,
            group: EmbedGroup::Health,
            placement: "a profile README, as the activity strip",
            tabs: None,
            grid: None,
        },
        EmbedAsset {
            id: "og",
            name: "Social preview",
            purpose: "A 1200x630 PNG for link unfurls.",
            path: format!("{base}/og.png"),
            alt: format!("{login} on gitdebt"),
            themed: false,
            formats: SOCIAL_FORMATS,
            group: EmbedGroup::Social,
            placement: "a personal site's `og:image` meta tag",
            tabs: None,
            grid: None,
        },
    ]
}

/// Swap an asset path onto another format, preserving its query string. The
/// query is asset-defining (`?metrics=stars,forks` is a different badge), so
/// dropping it here would silently publish the wrong image.
fn with_format(path: &str, format: &str) -> String {
    let (file, query) = match path.find('?') {
        Some(index) => path.split_at(index),
        None => (path, ""),
    };
    match file.rsplit_once('.') {
        Some((stem, "svg" | "png" | "webp" | "gif")) => format!("{stem}.{format}{query}"),
        _ => format!("{file}{query}"),
    }
}

fn with_param(path: &str, key: &str, value: &str) -> String {
    let separator = if path.contains('?') { '&' } else { '?' };
    format!("{path}{separator}{key}={value}")
}

/// The absolute URL a README would carry: no cache-busting revision, no
/// attribution parameter. Attribution belongs on the surrounding link, never on
/// an image URL that a CDN has to key on.
pub fn asset_url(
    api: &str,
    asset: &EmbedAsset,
    theme: Option<&str>,
    format: Option<&str>,
) -> String {
    let format = format
        .or_else(|| asset.formats.first().copied())
        .unwrap_or("svg");
    let mut path = with_format(&asset.path, format);
    // An unthemed asset ships one baked appearance, so `theme` on its URL would
    // only fragment the CDN cache.
    if let Some(theme) = theme.filter(|_| asset.themed) {
        path = with_param(&path, "theme", theme);
    }
    format!("{api}{path}")
}

/// The gitdebt report an embed links back to, carrying README attribution.
pub fn readme_link(site: &str, path: &str) -> String {
    let origin = site.trim_end_matches('/');
    if path.starts_with('/') {
        format!("{origin}{path}?ref=readme")
    } else {
        format!("{origin}/{path}?ref=readme")
    }
}

/// `[![alt](url)](link)` against one baked theme.
pub fn markdown_embed(api: &str, asset: &EmbedAsset, link: &str, theme: &str) -> String {
    format!(
        "[![{}]({})]({link})",
        asset.alt,
        asset_url(api, asset, Some(theme), None)
    )
}

/// A URL as a `srcset` value. GitHub splits a README's `srcset` at each comma,
/// so `metrics=stars,forks` would reach the reader as `metrics=stars` without
/// the rest of the query. The API decodes `%2C` back to a comma.
pub(crate) fn srcset_url(url: &str) -> String {
    url.replace(',', "%2C")
}

/// The `<picture>` alone: the still source for reduced motion where the asset
/// moves, then the dark print, then the light one.
///
/// GitHub renders README images against the reader's theme rather than the
/// page, and an SVG cannot answer that itself because its colors are baked, so
/// both prints ship and `<picture>` chooses.
fn picture_lines(api: &str, path: &str, alt: &str, moves: bool, attributes: &str) -> [String; 5] {
    let url = |theme: &str, extra: &str| {
        let themed = with_param(path, "theme", theme);
        format!("{api}{themed}{extra}")
    };
    let motion = if moves { "&animate=1" } else { "" };
    let still = if moves {
        format!(
            "  <source media=\"(prefers-reduced-motion: reduce)\" srcset=\"{}\" />",
            srcset_url(&url("light", "&ground=1"))
        )
    } else {
        String::new()
    };
    [
        "<picture>".to_string(),
        still,
        format!(
            "  <source media=\"(prefers-color-scheme: dark)\" srcset=\"{}\" />",
            srcset_url(&url("dark", motion))
        ),
        format!(
            "  <img alt=\"{alt}\" src=\"{}\"{attributes} />",
            url("light", motion)
        ),
        "</picture>".to_string(),
    ]
}

/// One linked image that follows the reader's theme.
fn linked_picture(api: &str, path: &str, alt: &str, moves: bool, link: &str) -> String {
    let mut lines = vec![format!("<a href=\"{link}\">")];
    lines.extend(
        picture_lines(api, path, alt, moves, "")
            .into_iter()
            .filter(|line| !line.is_empty())
            .map(|line| format!("  {line}")),
    );
    lines.push("</a>".to_string());
    lines.join("\n")
}

/// The theme-aware form of one asset.
pub fn picture_embed(api: &str, asset: &EmbedAsset, link: &str) -> String {
    let moves = asset.formats.contains(&"gif");
    linked_picture(api, &asset.path, &asset.alt, moves, link)
}

/// One link per person, then the open place, then the attributed link.
///
/// A link drawn inside an image never fires in a README, so each person is an
/// image of their own in an `<a>` of the README's. The `title` is what a
/// pointer reads. It names the rank and not the person, because the same line
/// shows whoever holds the rank today.
pub fn linked_grid_embed(api: &str, grid: &EmbedGrid, link: &str) -> String {
    let route = &grid.route;
    let tile = |slot: &str, alt: &str, title: &str| {
        let picture: String = picture_lines(
            api,
            &format!("{route}/{slot}/tile.svg"),
            alt,
            true,
            &format!(" width=\"{TILE_PX}\""),
        )
        .iter()
        .map(|line| line.trim_start())
        .collect();
        format!("  <a href=\"{api}{route}/{slot}\" title=\"{title}\">{picture}</a>")
    };
    let mut lines = vec!["<p>".to_string()];
    lines.extend((0..grid.slots).map(|rank| {
        let position = rank + 1;
        tile(
            &rank.to_string(),
            &format!("{} {position}", grid.alt),
            &format!("{} {position}: open {}", grid.kind, grid.opens),
        )
    }));
    if grid.invite {
        lines.push(tile("you", "You?", "See where to start"));
    }
    lines.push("</p>".to_string());
    lines.push(format!("<a href=\"{link}\">{}</a>", grid.caption));
    lines.join("\n")
}

/// Several charts behind native tabs: `<details>` elements that share a `name`
/// open one at a time.
pub fn tabbed_embed(api: &str, tabs: &[EmbedTab], link: &str) -> String {
    tabs.iter()
        .enumerate()
        .map(|(index, tab)| {
            format!(
                "<details name=\"gitdebt\"{}>\n<summary><b>{}</b></summary>\n{}\n</details>",
                if index == 0 { " open" } else { "" },
                tab.label,
                linked_picture(api, &tab.path, &tab.alt, true, link),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The snippet to publish: a grid or a panel where the asset is one,
/// theme-aware where that is meaningful, Markdown otherwise.
pub fn best_embed(api: &str, asset: &EmbedAsset, link: &str) -> String {
    match (&asset.grid, &asset.tabs) {
        (Some(grid), _) => linked_grid_embed(api, grid, link),
        (None, Some(tabs)) => tabbed_embed(api, tabs, link),
        (None, None) if asset.themed => picture_embed(api, asset, link),
        (None, None) => markdown_embed(api, asset, link, "dark"),
    }
}

/// The dialect [`best_embed`] returned, for fencing it in a code block.
pub fn best_embed_language(asset: &EmbedAsset) -> &'static str {
    if asset.themed || asset.grid.is_some() {
        "html"
    } else {
        "markdown"
    }
}

/// One asset as a heading, why it earns its place, and its paste-ready snippet.
/// Every document that publishes a snippet publishes it in this shape.
pub(crate) fn asset_section(api: &str, asset: &EmbedAsset, link: &str) -> String {
    format!(
        "### {}\n\n{}\n\nGoes in {}.\n\n{}",
        asset.name,
        asset.purpose,
        asset.placement,
        fence(best_embed_language(asset), &best_embed(api, asset, link))
    )
}

/// The rules block, identical wherever embedding is documented.
pub(crate) fn rules_section() -> String {
    format!("## Embedding rules\n\n{}", bullet(EMBED_RULES))
}

/// The rules that make a published embed correct rather than merely present.
pub const EMBED_RULES: &[&str] = &[
    "You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.",
    "Each asset has its colors baked in, and there is no `theme=auto`. Publish both variants with an HTML `<picture>` element, which follows the reader's OS preference, or pick one with `theme=light` or `theme=dark`.",
    MOTION_RULE,
    "Keep the link and its `?ref=readme` attribution. Never put `ref` in an image URL, so that CDNs can cache it.",
    "Do not add cache-busting query parameters. Images are edge-cached for a few hours and refresh on their own.",
    "Write alt text that says what the image shows, not \"chart\".",
    "A repository nobody has analyzed yet shows a placeholder and queues the work. After a few minutes the real chart replaces it at the same URL.",
];

/// One query parameter that changes what an asset renders.
pub struct QueryParam {
    pub param: &'static str,
    pub applies: &'static str,
    pub effect: &'static str,
}

/// Query parameters that change what an asset renders.
pub const QUERY_REFERENCE: &[QueryParam] = &[
    QueryParam {
        param: "theme=light|dark",
        applies: "every SVG and raster asset",
        effect: "Bakes that palette into the output. Default is light.",
    },
    QueryParam {
        param: "animate=1",
        applies: "SVG charts, cards, and badges",
        effect: "Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.",
    },
    QueryParam {
        param: "ground=1",
        applies: "SVG charts",
        effect: "Paints the sheet's own background, for a page whose theme is unknown.",
    },
    QueryParam {
        param: "from=YYYY-MM-DD&to=YYYY-MM-DD",
        applies: "star-history charts",
        effect: "Inclusive date window. An invalid or inverted range is a 400.",
    },
    QueryParam {
        param: "rebase=1",
        applies: "star-history charts",
        effect: "Starts every series at zero, so projects of different ages compare fairly.",
    },
    QueryParam {
        param: "type=date|timeline",
        applies: "star-history charts",
        effect: "Calendar dates, or days since the first star.",
    },
    QueryParam {
        param: "log=1",
        applies: "star-history charts",
        effect: "Logarithmic y axis.",
    },
    QueryParam {
        param: "pen=robot",
        applies: "/chart.svg of one repository",
        effect: "Puts the gitdebt robot on the curve.",
    },
    QueryParam {
        param: "repos=owner/repo,owner/repo",
        applies: "/api/chart.svg",
        effect: "Overlays several repositories on one chart.",
    },
    QueryParam {
        param: "metrics=stars,forks,downloads",
        applies: "/badge.svg",
        effect: "Chooses the chips and their order. `downloads` needs a published package.",
    },
    QueryParam {
        param: "signal=active|community|momentum|contributor-ready",
        applies: "/badge.svg",
        effect: "Shows one signal, or the metrics badge while the repository does not hold it.",
    },
    QueryParam {
        param: "hide_border=1, hide_title=1, card_width=N",
        applies: "/card.svg",
        effect: "Trims the card for tight layouts.",
    },
];

/// Star-history widgets a project may already carry. An agent should replace
/// these in place rather than stacking a second chart underneath.
pub const EXISTING_STAR_HISTORY_MARKERS: &[&str] = &[
    "star-history.com",
    "api.star-history.com",
    "starchart.cc",
    "stars.medv.io",
    "seladb/starhistory",
];

/// Files worth checking beyond `README.md`, in the order they usually pay off.
pub const CANDIDATE_FILES: &[&str] = &[
    "README.md at the repository root",
    "docs/index.md, docs/README.md, or a docs-site landing page",
    "website/ or site/ landing content, if the project publishes one",
    "CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining",
    // An organization profile README is `profile/README.md` inside a repository
    // literally named `.github`. `.github/profile/README.md` is a path that
    // exists in no other checkout, so an agent told to look there finds nothing.
    "profile/README.md, when the checkout is the account's `.github` repository, \
     which is where an organization profile README lives",
];

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://gitdebt.com";
    const API: &str = "https://api.gitdebt.com";

    #[test]
    fn every_asset_targets_the_requested_entity_with_a_unique_id() {
        for (assets, base) in [
            (repo_embed_assets("owner/repo"), "/api/repos/owner/repo/"),
            (profile_embed_assets("owner"), "/api/users/owner/"),
        ] {
            assert!(!assets.is_empty());
            let mut ids: Vec<&str> = assets.iter().map(|asset| asset.id).collect();
            ids.sort_unstable();
            let unique = ids.len();
            ids.dedup();
            assert_eq!(ids.len(), unique, "duplicate asset id in {base}");
            for asset in &assets {
                assert!(
                    asset.path.starts_with(base),
                    "{} escapes {base}",
                    asset.path
                );
                assert!(!asset.formats.is_empty());
                assert!(!asset.alt.is_empty());
                assert!(!asset.placement.is_empty());
            }
        }
    }

    /// Only the routes wired through `animated_gif` may advertise `.gif`;
    /// promising motion from `badge`, `usage`, or `og` publishes a 404.
    #[test]
    fn only_animating_routes_advertise_gif() {
        for asset in repo_embed_assets("owner/repo") {
            let animates = matches!(
                asset.id,
                "chart" | "chart-robot" | "robot" | "card" | "panel"
            ) || asset.path.contains("/stats/");
            assert_eq!(
                asset.formats.contains(&"gif"),
                animates,
                "{} advertises the wrong motion support",
                asset.id
            );
        }
    }

    #[test]
    fn format_swap_preserves_the_asset_defining_query() {
        let assets = repo_embed_assets("owner/repo");
        let badge = assets
            .iter()
            .find(|asset| asset.id == "badge-metrics")
            .expect("metrics badge");
        assert_eq!(
            asset_url(API, badge, Some("light"), Some("png")),
            "https://api.gitdebt.com/api/repos/owner/repo/badge.png?metrics=stars,forks&theme=light"
        );
        assert_eq!(
            asset_url(API, badge, None, None),
            "https://api.gitdebt.com/api/repos/owner/repo/badge.svg?metrics=stars,forks"
        );
    }

    /// An unthemed asset bakes one appearance, so a `theme` on its URL would
    /// fragment the CDN cache for no visual difference.
    #[test]
    fn theme_only_rides_themed_assets() {
        let assets = repo_embed_assets("owner/repo");
        let og = assets.iter().find(|asset| asset.id == "og").expect("og");
        assert_eq!(
            asset_url(API, og, Some("dark"), None),
            "https://api.gitdebt.com/api/repos/owner/repo/og.png"
        );
        assert_eq!(best_embed_language(og), "markdown");
        assert_eq!(
            best_embed(API, og, "https://gitdebt.com/owner/repo?ref=readme"),
            "[![owner/repo on gitdebt](https://api.gitdebt.com/api/repos/owner/repo/og.png)]\
             (https://gitdebt.com/owner/repo?ref=readme)"
        );
    }

    #[test]
    fn themed_assets_publish_both_variants() {
        let assets = repo_embed_assets("owner/repo");
        let chart = assets
            .iter()
            .find(|asset| asset.id == "chart")
            .expect("chart");
        let snippet = best_embed(API, chart, "https://gitdebt.com/owner/repo?ref=readme");
        assert_eq!(best_embed_language(chart), "html");
        assert!(snippet.contains("prefers-color-scheme: dark"));
        assert!(snippet.contains("chart.svg?theme=dark"));
        assert!(snippet.contains("chart.svg?theme=light"));
        assert!(snippet.contains("alt=\"owner/repo star history\""));
    }

    /// The row's whole promise is that it never needs regenerating: every URL
    /// in it addresses a rank, so nothing in the markup names a person.
    #[test]
    fn the_crew_links_each_rank_and_never_names_a_person() {
        let assets = repo_embed_assets("owner/repo");
        let asset = assets
            .iter()
            .find(|asset| asset.id == "contributor-grid")
            .expect("contributor grid");
        let grid = asset.grid.as_ref().expect("the grid");
        assert_eq!(best_embed_language(asset), "html");
        assert_eq!(asset.path, format!("{}/0/tile.svg", grid.route));

        let link = readme_link(SITE, "/owner/repo");
        let snippet = best_embed(API, asset, &link);
        let lines: Vec<&str> = snippet.lines().collect();
        // The paragraph, everyone, the open place, and the attributed link.
        assert_eq!(lines.len(), grid.slots + 4);
        for (rank, line) in lines[1..=grid.slots].iter().enumerate() {
            assert!(line.starts_with(&format!(
                "  <a href=\"{API}/api/repos/owner/repo/contributors/{rank}\" title=\"Contributor {}: ",
                rank + 1
            )));
            assert!(line.contains(&format!(
                "/contributors/{rank}/tile.svg?theme=dark&animate=1"
            )));
        }
        assert!(lines[grid.slots + 1].contains("/contributors/you\""));
        assert!(lines.last().expect("lines").contains("?ref=readme"));
        assert!(!snippet.contains("github.com"));
    }

    #[test]
    fn a_panel_opens_one_tab_at_a_time() {
        let assets = repo_embed_assets("owner/repo");
        let panel = assets
            .iter()
            .find(|asset| asset.id == "panel")
            .expect("panel");
        let snippet = best_embed(API, panel, &readme_link(SITE, "/owner/repo"));
        assert_eq!(snippet.matches("<details name=\"gitdebt\"").count(), 3);
        assert_eq!(snippet.matches(" open>").count(), 1);
        assert_eq!(snippet.matches("?ref=readme").count(), 3);
    }

    /// GitHub's script pins every source that names the dark scheme when the
    /// reader chose a dark theme. A still source that named it too would freeze
    /// the image for all of them.
    #[test]
    fn the_reduced_motion_source_names_no_color_scheme() {
        let link = readme_link(SITE, "/owner/repo");
        for asset in repo_embed_assets("owner/repo") {
            let snippet = best_embed(API, &asset, &link);
            let stills = snippet.matches("prefers-reduced-motion").count();
            assert_eq!(stills, snippet.matches("ground=1").count(), "{}", asset.id);
            assert_eq!(stills > 0, snippet.contains("animate=1"), "{}", asset.id);
            for media in snippet.split("media=\"").skip(1) {
                let media = media.split('"').next().expect("media");
                assert!(
                    !(media.contains("color-scheme") && media.contains("motion")),
                    "{media}"
                );
            }
        }
    }

    #[test]
    fn readme_link_normalizes_the_origin_and_carries_attribution() {
        assert_eq!(
            readme_link("https://gitdebt.com//", "/owner/repo"),
            "https://gitdebt.com/owner/repo?ref=readme"
        );
        assert_eq!(
            readme_link(SITE, "owner/repo"),
            "https://gitdebt.com/owner/repo?ref=readme"
        );
    }

    /// Attribution stays on the link: an image URL that carries `ref=` or
    /// `render=` splits the CDN cache.
    #[test]
    fn no_image_url_in_any_snippet_carries_a_forbidden_parameter() {
        let link = readme_link(SITE, "/owner/repo");
        let assets = repo_embed_assets("owner/repo")
            .into_iter()
            .chain(profile_embed_assets("owner"));
        for asset in assets {
            let snippet = best_embed(API, &asset, &link);
            for image in snippet
                .split(&['"', '(', ')'][..])
                .filter(|part| part.starts_with(API))
            {
                for forbidden in ["ref=", "render="] {
                    assert!(
                        !image.contains(forbidden),
                        "{} embeds {forbidden} in {image}",
                        asset.id
                    );
                }
            }
            // Attribution still has to be present, on the link.
            assert!(snippet.contains("?ref=readme"));
        }
    }

    #[test]
    fn identical_input_renders_identical_bytes() {
        let link = readme_link(SITE, "/owner/repo");
        let once = repo_embed_assets("owner/repo");
        let twice = repo_embed_assets("owner/repo");
        for (first, second) in once.iter().zip(twice.iter()) {
            assert_eq!(
                best_embed(API, first, &link),
                best_embed(API, second, &link)
            );
        }
    }
}
