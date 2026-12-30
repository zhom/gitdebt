//! Broken images in a README, and the gitdebt image that does the same job.
//!
//! Pure text in, text out. Only the address of a broken image changes, so the
//! author's own markup, order, sizes and line endings survive. An image with no
//! counterpart here is reported and left alone.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use url::Url;

/// One image address in a README.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The address as written, with HTML entities.
    pub raw: String,
    /// The address a browser asks for.
    pub url: String,
    pub line: usize,
    pub range: Range<usize>,
    /// A `<source>`: one version of the picture whose `<img>` comes next.
    pub source: bool,
}

/// What stands in for a broken image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub url: String,
    /// What it shows, in words: "profile card".
    pub shows: &'static str,
}

static IMAGES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)!\[[^\]]*\]\(\s*<?([^)\s>]+)|<(?:img|source)\b[^>]*?\s(?:src|srcset)\s*=\s*(?:"([^"]+)"|'([^']+)')"#,
    )
    .expect("a valid pattern")
});
/// Where Markdown shows text and draws nothing.
static LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<!--.*?-->|```.*?```|~~~.*?~~~|`[^`\n]+`").expect("a valid pattern")
});

/// Every image address, in the order of the text. `base` is where a relative
/// address points.
pub fn images(readme: &str, base: &Url) -> Vec<Found> {
    let literal: Vec<Range<usize>> = LITERAL.find_iter(readme).map(|m| m.range()).collect();
    let mut found = Vec::new();
    for capture in IMAGES.captures_iter(readme) {
        let whole = capture.get(0).expect("a match");
        if literal.iter().any(|range| range.contains(&whole.start())) {
            continue;
        }
        let Some(address) = (1..=3).find_map(|group| capture.get(group)) else {
            continue;
        };
        // A `srcset` can hold several candidates. The first one is enough to
        // say whether the host answers.
        let first = address.as_str().split([' ', ',']).next().unwrap_or("");
        let raw = if address.as_str().contains(", ") || address.as_str().contains(' ') {
            first
        } else {
            address.as_str()
        };
        let decoded = raw.replace("&amp;", "&");
        let Ok(url) = base.join(&decoded) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        found.push(Found {
            raw: raw.to_string(),
            url: url.to_string(),
            line: readme[..address.start()].matches('\n').count() + 1,
            range: address.start()..address.start() + raw.len(),
            source: whole
                .as_str()
                .get(..7)
                .is_some_and(|tag| tag.eq_ignore_ascii_case("<source")),
        });
    }
    found
}

static UNSEEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("a valid pattern"));
/// Markup inside a line: a tag, an image, the target of a link, a table rule.
static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<[^>]*>|!\[[^\]]*\]\([^)]*\)|\]\([^)]*\)|&nbsp;|[\[\]*_`|#>:-]")
        .expect("a valid pattern")
});
/// Lines that an outline goes up to.
const OUTLINE_LINES: usize = 4000;

/// The shape of a README, one character for each line: `0` shows no text, `9`
/// fills the page, and `h` is a heading. The site draws the sheet from it.
pub fn outline(readme: &str) -> String {
    let seen = UNSEEN.replace_all(readme, |hidden: &regex::Captures<'_>| {
        "\n".repeat(hidden[0].matches('\n').count())
    });
    seen.lines()
        .take(OUTLINE_LINES)
        .map(|line| {
            let line = line.trim();
            let text = MARKUP.replace_all(line, "");
            let length = text.trim().chars().count();
            if length == 0 {
                return '0';
            }
            let tag = line.as_bytes();
            let heading = line.starts_with('#')
                || (tag.len() > 2
                    && tag[0] == b'<'
                    && tag[1] | 32 == b'h'
                    && tag[2].is_ascii_digit());
            if heading {
                return 'h';
            }
            char::from(b'0' + length.div_ceil(10).min(9) as u8)
        })
        .collect()
}

/// Theme names of the common card services that have a light ground. Every
/// other name is a dark one.
const LIGHT_THEMES: &[&str] = &[
    "default",
    "default_repocard",
    "light",
    "flat",
    "vue",
    "buefy",
    "graywhite",
    "swift",
    "minimal",
    "github",
    "github-light",
    "solarized-light",
    "flag-india",
    "catppuccin_latte",
    "catppuccin-latte",
    "transparent",
];

/// Whether a card service's theme name asks for a dark card.
pub fn is_dark_theme(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.is_empty() && !LIGHT_THEMES.contains(&name.as_str())
}

fn is_login(text: &str) -> bool {
    crate::cards::is_valid_login(text)
}

fn slug(text: &str) -> Option<String> {
    let (owner, repo) = text.trim_matches('/').split_once('/')?;
    let plain = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            && part != "."
            && part != ".."
    };
    (plain(owner) && plain(repo)).then(|| format!("{owner}/{repo}"))
}

/// The gitdebt image that answers the same question as a known README widget.
pub fn replacement(address: &str, api: &str) -> Option<Replacement> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let path = url.path().trim_end_matches('/').to_ascii_lowercase();
    let query = |names: &[&str]| -> Option<String> {
        url.query_pairs()
            .find(|(key, _)| names.iter().any(|name| key.eq_ignore_ascii_case(name)))
            .map(|(_, value)| value.into_owned())
    };
    let login = || query(&["username", "user"]).filter(|login| is_login(login));
    let person =
        |asset: &str, shows| login().map(|login| (format!("/api/users/{login}/{asset}"), shows));
    let host_has = |part: &str| host.contains(part);

    let (route, shows) = if host_has("readme-stats") || host_has("stats-extended") {
        match path.as_str() {
            "/api/top-langs" => person("stats/languages.svg", "languages")?,
            "/api/pin" => {
                let repo = slug(&format!("{}/{}", login()?, query(&["repo"])?))?;
                (format!("/api/repos/{repo}/card.svg"), "repository card")
            }
            "/api/streak" => person("stats/commit-activity.svg", "commit calendar")?,
            "/api" | "" => person("card.svg", "profile card")?,
            _ => return None,
        }
    } else if host_has("profile-trophy") {
        person("stats/repositories.svg", "repositories by stars")?
    } else if host_has("streak-stats") {
        person("stats/commit-activity.svg", "commit calendar")?
    } else if host_has("activity-graph") {
        person("stats/commit-trend.svg", "commits per month")?
    } else if host_has("contributor-stats") {
        person("stats/contributions.svg", "contributions")?
    } else if host_has("profile-summary-cards") {
        match path.rsplit('/').next().unwrap_or("") {
            "repos-per-language" | "most-commit-language" => {
                person("stats/languages.svg", "languages")?
            }
            "stats" => person("card.svg", "profile card")?,
            "productive-time" => person("stats/commit-trend.svg", "commits per month")?,
            _ => person("stats/commit-activity.svg", "commit calendar")?,
        }
    } else if host == "api.star-history.com" {
        let repos: Vec<String> = query(&["repos"])?.split(',').filter_map(slug).collect();
        match repos.as_slice() {
            [] => return None,
            [repo] => (format!("/api/repos/{repo}/chart.svg"), "star history"),
            many => (
                format!("/api/chart.svg?repos={}", many.join(",")),
                "star history",
            ),
        }
    } else if host == "starchart.cc" {
        let repo = slug(url.path().trim_end_matches(".svg"))?;
        (format!("/api/repos/{repo}/chart.svg"), "star history")
    } else if host == "contrib.rocks" {
        let repo = slug(&query(&["repo"])?)?;
        (
            format!("/api/repos/{repo}/stats/contributors.svg"),
            "contributors",
        )
    } else {
        return None;
    };
    // GitHub shows an image with one of these fragments in that mode only. A
    // pair of images stays a pair only if both keep theirs.
    let mode = url
        .fragment()
        .filter(|part| matches!(*part, "gh-dark-mode-only" | "gh-light-mode-only"));
    let dark = match mode {
        Some(mode) => mode == "gh-dark-mode-only",
        None => query(&["theme"]).is_some_and(|theme| is_dark_theme(&theme)),
    };
    let joint = if route.contains('?') { '&' } else { '?' };
    Some(Replacement {
        url: format!(
            "{api}{route}{joint}{}animate=1{}",
            if dark { "theme=dark&" } else { "" },
            mode.map_or_else(String::new, |mode| format!("#{mode}")),
        ),
        shows,
    })
}

/// `readme` with each of `changes` applied to the address it was found at.
pub fn rewrite(readme: &str, changes: &[(&Found, &Replacement)]) -> String {
    let mut out = String::with_capacity(readme.len());
    let mut at = 0;
    for (found, replacement) in changes {
        // An address inside an HTML attribute keeps its `&` escaped there.
        let escaped = readme[..found.range.start].ends_with(['"', '\'']);
        out.push_str(&readme[at..found.range.start]);
        if escaped {
            out.push_str(&replacement.url.replace('&', "&amp;"));
        } else {
            out.push_str(&replacement.url);
        }
        at = found.range.end;
    }
    out.push_str(&readme[at..]);
    out
}

/// A patch that `git apply` takes. Lines are only replaced, never added or
/// removed, so both sides of each hunk have the same length.
pub fn patch(path: &str, before: &str, after: &str) -> String {
    const CONTEXT: usize = 3;
    let old: Vec<&str> = before.split_inclusive('\n').collect();
    let new: Vec<&str> = after.split_inclusive('\n').collect();
    let changed: Vec<usize> = (0..old.len().min(new.len()))
        .filter(|index| old[*index] != new[*index])
        .collect();
    if changed.is_empty() {
        return String::new();
    }
    let mut hunks: Vec<Range<usize>> = Vec::new();
    for index in changed {
        let (from, to) = (
            index.saturating_sub(CONTEXT),
            (index + CONTEXT + 1).min(old.len()),
        );
        match hunks.last_mut() {
            Some(last) if from <= last.end => last.end = to,
            _ => hunks.push(from..to),
        }
    }
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    let line = |mark: char, text: &str| {
        if text.ends_with('\n') {
            format!("{mark}{text}")
        } else {
            format!("{mark}{text}\n\\ No newline at end of file\n")
        }
    };
    for hunk in hunks {
        let (first, count) = (hunk.start + 1, hunk.len());
        out.push_str(&format!("@@ -{first},{count} +{first},{count} @@\n"));
        let mut index = hunk.start;
        while index < hunk.end {
            if old[index] == new[index] {
                out.push_str(&line(' ', old[index]));
                index += 1;
                continue;
            }
            let run = index
                ..(index..hunk.end)
                    .find(|at| old[*at] == new[*at])
                    .unwrap_or(hunk.end);
            for at in run.clone() {
                out.push_str(&line('-', old[at]));
            }
            for at in run.clone() {
                out.push_str(&line('+', new[at]));
            }
            index = run.end;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const API: &str = "https://api.gitdebt.com";

    fn base() -> Url {
        Url::parse("https://raw.githubusercontent.com/ada/ada/HEAD/").expect("url")
    }

    #[test]
    fn an_outline_has_one_mark_for_each_line_and_counts_only_what_shows() {
        let text = "# Ada\n\n<p align=\"center\">\n<img src=\"https://x.dev/a.svg\">\n</p>\nA short line\n<!-- one\ntwo -->\n[![a](https://x.dev/b.svg)](https://x.dev)\n<h2 align=\"center\">Tools</h2>\n";
        assert_eq!(outline(text), "h00002000h");
        assert_eq!(outline(&"x".repeat(500)), "9");
        assert_eq!(outline(""), "");
        assert_eq!(outline(&"a\n".repeat(9000)).len(), OUTLINE_LINES);
    }

    fn swap(address: &str) -> Option<String> {
        replacement(address, API).map(|found| found.url.replace(API, ""))
    }

    #[test]
    fn images_are_found_where_a_reader_sees_them() {
        let readme = "# Hi\n\
            ![Stats](https://x.dev/a.svg) and [![B](<https://x.dev/b.svg>)](https://x.dev)\n\
            <img width=\"49%\" src=\"https://x.dev/c?a=1&amp;b=2\" />\n\
            <picture><source srcset='https://x.dev/d.svg' media=\"(x)\"><img alt=\"\" src=\"docs/e.png\"></picture>\n\
            `![no](https://x.dev/no1)`\n```md\n![no](https://x.dev/no2)\n```\n<!-- <img src=\"https://x.dev/no3\"> -->\n\
            ![data](data:image/png;base64,AA) ![last](https://x.dev/f.svg \"Title\")\n";
        let found = images(readme, &base());
        let urls: Vec<&str> = found.iter().map(|one| one.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://x.dev/a.svg",
                "https://x.dev/b.svg",
                "https://x.dev/c?a=1&b=2",
                "https://x.dev/d.svg",
                "https://raw.githubusercontent.com/ada/ada/HEAD/docs/e.png",
                "https://x.dev/f.svg",
            ]
        );
        assert_eq!(
            found.iter().map(|one| one.line).collect::<Vec<_>>(),
            [2, 2, 3, 4, 4, 10]
        );
        for one in &found {
            assert_eq!(&readme[one.range.clone()], one.raw);
        }
    }

    #[test]
    fn known_widgets_have_a_counterpart() {
        for (old, new) in [
            (
                "https://github-readme-stats.vercel.app/api?username=ada&show_icons=true",
                "/api/users/ada/card.svg?animate=1",
            ),
            (
                "https://github-readme-stats.vercel.app/api/top-langs/?username=ada&theme=radical",
                "/api/users/ada/stats/languages.svg?theme=dark&animate=1",
            ),
            (
                "https://somebody-github-readme-stats.vercel.app/api/pin/?username=ada&repo=engine&theme=default",
                "/api/repos/ada/engine/card.svg?animate=1",
            ),
            (
                "https://github-profile-trophy.vercel.app/?username=ada",
                "/api/users/ada/stats/repositories.svg?animate=1",
            ),
            (
                "https://nirzak-streak-stats.vercel.app/?user=ada&theme=dark",
                "/api/users/ada/stats/commit-activity.svg?theme=dark&animate=1",
            ),
            (
                "https://activity-graph.herokuapp.com/graph?username=ada",
                "/api/users/ada/stats/commit-trend.svg?animate=1",
            ),
            (
                "https://api.star-history.com/svg?repos=ada/engine&type=Date",
                "/api/repos/ada/engine/chart.svg?animate=1",
            ),
            (
                "https://api.star-history.com/chart?repos=ada/engine,bob/loom",
                "/api/chart.svg?repos=ada/engine,bob/loom&animate=1",
            ),
            (
                "https://starchart.cc/ada/engine.svg",
                "/api/repos/ada/engine/chart.svg?animate=1",
            ),
            (
                "https://contrib.rocks/image?repo=ada/engine",
                "/api/repos/ada/engine/stats/contributors.svg?animate=1",
            ),
        ] {
            assert_eq!(swap(old).as_deref(), Some(new), "{old}");
        }
        for other in [
            "https://visitor-badge.glitch.me/badge?page_id=ada",
            "https://github-readme-stats.vercel.app/api?username=ada%2F..%2Fx",
            "https://github-readme-stats.vercel.app/api/gist?id=1",
            "https://api.star-history.com/svg?repos=",
            "not a url",
        ] {
            assert_eq!(swap(other), None, "{other}");
        }
    }

    #[test]
    fn a_rewrite_changes_addresses_and_nothing_else() {
        let readme = "Hi\r\n<img src=\"https://github-readme-stats.vercel.app/api?username=ada&amp;theme=dark\" width=\"49%\">\r\n![T](https://github-profile-trophy.vercel.app/?username=ada)  \nBye";
        let found = images(readme, &base());
        let new: Vec<Replacement> = found
            .iter()
            .map(|one| replacement(&one.url, API).expect("known"))
            .collect();
        let changes: Vec<_> = found.iter().zip(&new).collect();
        let fixed = rewrite(readme, &changes);
        assert_eq!(
            fixed,
            "Hi\r\n<img src=\"https://api.gitdebt.com/api/users/ada/card.svg?theme=dark&amp;animate=1\" width=\"49%\">\r\n![T](https://api.gitdebt.com/api/users/ada/stats/repositories.svg?animate=1)  \nBye"
        );
        assert_eq!(rewrite(readme, &[]), readme);
        // The result holds nothing left to swap.
        assert!(
            images(&fixed, &base())
                .iter()
                .all(|one| replacement(&one.url, API).is_none())
        );
    }

    #[test]
    fn a_patch_applies_with_git() {
        let before: String = (0..40)
            .map(|line| format!("line {line}\n"))
            .collect::<String>()
            + "last";
        let after = before
            .replace("line 3\n", "three\n")
            .replace("line 5\n", "five\n")
            .replace("line 6\n", "six\n")
            .replace("line 30\n", "thirty\n")
            .replace("last", "end");
        let text = patch("README.md", &before, &after);
        assert_eq!(text.matches("@@ -").count(), 3);
        assert_eq!(patch("README.md", &before, &before), "");

        let dir = std::env::temp_dir().join(format!("gitdebt-patch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        std::fs::write(dir.join("README.md"), &before).expect("readme");
        std::fs::write(dir.join("fix.patch"), &text).expect("patch");
        let done = std::process::Command::new("git")
            .args(["apply", "fix.patch"])
            .current_dir(&dir)
            .output()
            .expect("git");
        let applied = std::fs::read_to_string(dir.join("README.md")).expect("readme");
        std::fs::remove_dir_all(&dir).expect("clean up");
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
        assert_eq!(applied, after);
    }

    #[test]
    fn an_image_for_one_mode_stays_in_that_mode() {
        let api = "https://api.gitdebt.com";
        let swap = |fragment: &str| {
            let address = format!(
                "https://github-readme-stats.vercel.app/api?username=octocat&theme=dark{fragment}"
            );
            replacement(&address, api).expect("a known card").url
        };
        assert_eq!(
            swap("#gh-dark-mode-only"),
            "https://api.gitdebt.com/api/users/octocat/card.svg?theme=dark&animate=1#gh-dark-mode-only"
        );
        assert_eq!(
            swap("#gh-light-mode-only"),
            "https://api.gitdebt.com/api/users/octocat/card.svg?animate=1#gh-light-mode-only"
        );
        assert!(swap("#other").ends_with("theme=dark&animate=1"));
    }

    #[test]
    fn theme_names_map_to_the_two_grounds() {
        for dark in ["dark", "Radical", "tokyonight", "github_dark"] {
            assert!(is_dark_theme(dark), "{dark}");
        }
        for light in ["", "default", "vue", "Light"] {
            assert!(!is_dark_theme(light), "{light}");
        }
    }
}
