//! What the repository-health sheets are drawn from: the row types the queries
//! fill, the pure arithmetic over them, the ink of each language, and the bare
//! avatar tile. The sheets themselves live in [`crate::skyline`],
//! [`crate::crew`] and [`crate::solids`].

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

use crate::texture::{self, escape_xml};
use crate::theme::Theme;

#[derive(Debug, Clone, Serialize)]
pub struct FileRow {
    pub path: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContributorRow {
    pub login: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
    pub commits: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayCount {
    pub day: NaiveDate,
    pub commits: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TodoPoint {
    pub day: NaiveDate,
    pub running_total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LanguageBar {
    pub language: String,
    pub files: i64,
    pub lines_code: i64,
    pub lines_blank: i64,
    pub lines_comment: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContributionProfile {
    pub owned_repos: i64,
    pub external_repos: i64,
    pub owned_commits: i64,
    pub external_commits: i64,
    pub visionary_count: i64,
}

/// Rendered edge of a contributor's photo, and the margin the sheet holds
/// around it for the frame line. Shared by the grid and the single-avatar
/// asset so a README that lays the standalone tiles out itself lands on the
/// same geometry the chart draws.
pub const AVATAR_SIZE: u32 = 62;
pub const AVATAR_MARGIN: u32 = 5;

/// Edge of the square one standalone avatar occupies: the photo plus its
/// margin on both sides.
pub const AVATAR_TILE: u32 = AVATAR_SIZE + AVATAR_MARGIN * 2;

fn reveal_begin(index: usize) -> f32 {
    (index as f32 * 0.018).min(0.09)
}

/// The finished-frame reveal.
///
/// The element it sits on already carries `opacity="1"`, so a renderer that
/// never plays the animation — every rasterizer, and the static default —
/// still draws the whole sheet. Nothing on a sheet is gated on motion.
fn motion_reveal(index: usize) -> String {
    format!(
        "<animate class=\"motion\" attributeName=\"opacity\" from=\"0\" to=\"1\" dur=\"0.2s\" begin=\"{:.2}s\" fill=\"freeze\" />",
        reveal_begin(index),
    )
}

// ---------------------------------------------------------------------------
// Contributors
// ---------------------------------------------------------------------------

/// The lettering and line roles a placed photo needs.
///
/// A photo is an object on the sheet: it sits square, inside a 1px frame, and
/// carries no ring, no glow and no rounded corner. When there is no photo the
/// frame holds the person's initial on the second ground instead.
fn avatar_css(theme: &Theme) -> String {
    format!(
        r##"    .avatar-edge {{ fill: none; stroke: {border}; stroke-width: {object}; }}
    .avatar-fallback-bg {{ fill: {track}; }}
    .avatar-fallback {{ fill: {fg}; font: 600 22px {mono}; }}"##,
        border = theme.border,
        object = texture::W_OBJECT,
        track = theme.track,
        fg = theme.fg,
        mono = texture::MONO,
    )
}

/// The photo itself, or the initial when a contributor has none.
///
/// Centred by `dominant-baseline`, not by a guessed offset: a glyph that sits
/// high in its frame is the most repeated execution miss there is.
fn avatar_photo(url: Option<&str>, label: &str, clip_id: &str) -> String {
    let size = AVATAR_SIZE as f32;
    match url {
        Some(url) => format!(
            r#"<image href="{url}" x="0" y="0" width="{size:.0}" height="{size:.0}" clip-path="url(#{clip_id})" preserveAspectRatio="xMidYMid slice" />"#,
            url = escape_xml(url),
        ),
        None => {
            let initial = label
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            format!(
                r#"<rect class="avatar-fallback-bg" x="0" y="0" width="{size:.0}" height="{size:.0}" /><text class="avatar-fallback" x="{c}" y="{c}" text-anchor="middle" dominant-baseline="central">{initial}</text>"#,
                c = texture::coord(size / 2.0),
                initial = escape_xml(&initial),
            )
        }
    }
}

/// One contributor's photo as a standalone asset: the square, its frame, and
/// nothing else. No title, no caption, no title block, no colophon.
///
/// The grid's own `<a>` wrappers can never fire in a README. An SVG loaded
/// through an HTML `<img>` renders in SVG2 secure animated mode, where
/// declarative animation still plays but script, external references and every
/// form of interactivity are switched off. A linked contributor grid therefore
/// has to be one `<a>` per tile in the README's *own* markup, which needs one
/// image per tile — this one.
///
/// `rank` only shifts the reveal delay, reusing the grid's stagger so a README
/// laid out from these tiles fades in exactly like the single-image chart.
pub fn render_contributor_avatar(
    contributor: &ContributorRow,
    rank: usize,
    theme: &Theme,
) -> String {
    let label = contributor
        .login
        .clone()
        .unwrap_or_else(|| contributor.name.clone());
    // Intrinsic width/height as well as the viewBox: a README lays these out
    // as bare `<img>` tiles, and a sizeless SVG would be stretched to the
    // viewer's default replaced-element box instead of staying a 72px tile.
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {AVATAR_TILE} {AVATAR_TILE}" width="{AVATAR_TILE}" height="{AVATAR_TILE}" role="img" aria-label="{label}">
  <style><![CDATA[
{avatar_css}
    @media (prefers-reduced-motion: reduce) {{
      .motion {{ display: none; }}
    }}
  ]]></style>
  <g transform="translate({AVATAR_MARGIN}, {AVATAR_MARGIN})" opacity="1">
    {motion}
    <clipPath id="gd-avatar-clip"><rect width="{AVATAR_SIZE}" height="{AVATAR_SIZE}" /></clipPath>
    {photo}
    <rect class="avatar-edge" x="0" y="0" width="{AVATAR_SIZE}" height="{AVATAR_SIZE}" />
  </g>
</svg>"##,
        label = escape_xml(&label),
        avatar_css = avatar_css(theme),
        motion = motion_reveal(rank),
        photo = avatar_photo(contributor.avatar_url.as_deref(), &label, "gd-avatar-clip"),
    )
}

/// The answer for a contributor slot nobody occupies.
///
/// A README grid is pasted with a fixed number of slots and the author set
/// underneath it shrinks and grows, so the tail slots have to disappear rather
/// than break: a 404 draws the broken-image glyph, and any visible placeholder
/// would assert a contributor who does not exist.
pub fn render_blank_avatar() -> String {
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1" width="1" height="1" role="presentation"></svg>"#
        .to_string()
}

// ---------------------------------------------------------------------------
// Per-language ink
// ---------------------------------------------------------------------------

/// Achromatic gray for buckets that are not one language: the synthetic
/// `Config` rollup and anything the census could not name. Documented
/// meaning: "no single language".
const NEUTRAL_LANGUAGE_COLOR: &str = "#8b8b8b";

/// The conventional color for a language, as readers already expect it
/// (Go cyan, Rust rust, TypeScript blue, …). Synthetic aliases inherit
/// their parent language's color. `None` → no conventional color exists,
/// so the caller derives a stable hue from the name instead.
///
/// These are the real language brand colours and they are deliberately
/// outside the drawing's palette: a reader recognises Rust by its own colour
/// and would not recognise it in a plotter pen, so the redraw left every hex
/// here untouched. Any surface that shows a language mirrors this table
/// exactly, so a bar is the same hue in the app and in an exported sheet.
/// This map is the *source* hue
/// only; [`language_color`] is what renders, because these values were picked
/// against a white page and several of them (`#292929`, `#012456`,
/// `#f1e05a`) are unreadable on one of our two prints untouched.
fn conventional_language_color(name: &str) -> Option<&'static str> {
    Some(match name {
        "Rust" => "#dea584",
        "TypeScript" | "TSX" => "#3178c6",
        "JavaScript" | "JSX" => "#f1e05a",
        "Python" => "#3572a5",
        "Go" => "#00add8",
        "Ruby" => "#701516",
        "Java" => "#b07219",
        "Kotlin" => "#a97bff",
        "Swift" => "#f05138",
        "Objective-C" => "#438eff",
        "C" => "#555555",
        "C++" => "#f34b7d",
        "C#" => "#178600",
        "Shell" | "Bash" => "#89e051",
        "PowerShell" => "#012456",
        "HTML" => "#e34c26",
        "CSS" => "#563d7c",
        "SCSS" => "#c6538c",
        "Less" => "#1d365d",
        "Vue" => "#41b883",
        "Svelte" => "#ff3e00",
        "Astro" => "#ff5a03",
        "Markdown" => "#083fa1",
        "TOML" => "#9c4221",
        "YAML" => "#cb171e",
        "JSON" => "#292929",
        "XML" => "#0060ac",
        "SVG" => "#ff9900",
        "Dockerfile" => "#384d54",
        "Lua" => "#000080",
        "Perl" => "#0298c3",
        "PHP" => "#4f5d95",
        "Scala" => "#c22d40",
        "Groovy" => "#4298b8",
        "Haskell" => "#5e5086",
        "Elixir" => "#6e4a7e",
        "Erlang" => "#b83998",
        "OCaml" => "#3be133",
        "Dart" => "#00b4ab",
        "Zig" => "#ec915c",
        "R" => "#198ce7",
        "Julia" => "#a270ba",
        "Nix" => "#7e7eff",
        "Makefile" => "#427819",
        "CMake" => "#da3434",
        "SQL" => "#e38c00",
        "GraphQL" => "#e10098",
        "Verilog" => "#b2b7f8",
        "Terraform" | "HCL" => "#844fba",
        "TeX" => "#3d6117",
        "Config" => NEUTRAL_LANGUAGE_COLOR,
        _ => return None,
    })
}

/// Stable per-language ink, legibility-corrected for `theme`.
///
/// Two rules, in order:
///   1. hue is the language's conventional color when one exists, and a
///      deterministic name-derived hue otherwise — so two languages never
///      share a bar color just because they are adjacent in the list;
///   2. the result is pushed into the print's readable luminance band by
///      blending toward white (dark) or black (light). Hue survives; only
///      lightness moves. Same input → same bytes.
pub fn language_color(name: &str, theme: &Theme) -> String {
    let rgb = conventional_language_color(name)
        .and_then(parse_hex)
        .unwrap_or_else(|| hashed_language_rgb(name));
    let (min, max) = if theme.dark {
        (0.30_f32, 0.94_f32)
    } else {
        (0.06_f32, 0.55_f32)
    };
    format_hex(clamp_luma(rgb, min, max))
}

/// Relative luminance of an sRGB triple, in `0.0..=1.0`. Deliberately the
/// cheap non-linearized form: this only has to rank colors consistently.
fn luma([r, g, b]: [f32; 3]) -> f32 {
    (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255.0
}

/// Blend toward white or black until the luminance lands inside
/// `[min, max]`. Both blends are affine in each channel, so the resulting
/// luminance is exactly the requested bound.
fn clamp_luma(rgb: [f32; 3], min: f32, max: f32) -> [f32; 3] {
    let l = luma(rgb);
    if l < min {
        let t = (min - l) / (1.0 - l).max(f32::EPSILON);
        rgb.map(|c| c + (255.0 - c) * t)
    } else if l > max {
        let t = (l - max) / l.max(f32::EPSILON);
        rgb.map(|c| c * (1.0 - t))
    } else {
        rgb
    }
}

fn parse_hex(hex: &str) -> Option<[f32; 3]> {
    let raw = hex.strip_prefix('#')?;
    if raw.len() != 6 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&raw[i..i + 2], 16).ok().map(f32::from);
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn format_hex(rgb: [f32; 3]) -> String {
    let ch = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", ch(rgb[0]), ch(rgb[1]), ch(rgb[2]))
}

/// Deterministic fallback hue for languages with no conventional color.
/// FNV-1a over the name picks a hue; saturation and lightness are fixed
/// so every derived color starts inside a sane band before the theme
/// clamp runs.
fn hashed_language_rgb(name: &str) -> [f32; 3] {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    // 24 evenly spaced hues, offset so the first bucket is not pure red.
    let hue = ((hash % 24) as f32) * 15.0 + 7.0;
    hsl_to_rgb(hue, 0.62, 0.58)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [(r + m) * 255.0, (g + m) * 255.0, (b + m) * 255.0]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MonthCount {
    /// First day of the month bucket.
    pub month: NaiveDate,
    pub commits: i64,
}

/// Aggregate per-day commit counts into contiguous month buckets.
/// Months between the first and last observed commit with no activity
/// get an explicit zero bucket, so a trend line shows dormant stretches
/// instead of interpolating across them. Input need not be sorted.
pub fn bucket_months(days: &[DayCount]) -> Vec<MonthCount> {
    use std::collections::BTreeMap;
    let mut by_month: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for d in days {
        let entry = by_month.entry(month_of(d.day)).or_insert(0);
        *entry = entry.saturating_add(d.commits);
    }
    let (Some(first), Some(last)) = (
        by_month.keys().next().copied(),
        by_month.keys().next_back().copied(),
    ) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cur = first;
    loop {
        out.push(MonthCount {
            month: cur,
            commits: by_month.get(&cur).copied().unwrap_or(0),
        });
        if cur >= last {
            break;
        }
        cur = next_month(cur);
    }
    out
}

fn month_of(d: NaiveDate) -> NaiveDate {
    // Day 1 of an existing date's (year, month) is always constructible.
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn next_month(d: NaiveDate) -> NaiveDate {
    let (y, m) = if d.month() == 12 {
        (d.year() + 1, 1)
    } else {
        (d.year(), d.month() + 1)
    };
    // (y, m, 1) is always a valid date for m in 1..=12.
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(d)
}

// ---------------------------------------------------------------------------
// Bus factor
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct AuthorShare {
    /// Display label — GitHub login when known, otherwise author name.
    pub label: String,
    pub login: Option<String>,
    pub avatar_url: Option<String>,
    pub commits: i64,
}

/// Minimum number of top contributors whose combined commits strictly
/// exceed 50% of `total_commits` — i.e. how many people the project
/// could lose before more than half of its authorship knowledge is gone.
///
/// `commits` need not be sorted (a descending copy is taken internally)
/// and non-positive entries are ignored. Returns 0 when there are no
/// commits at all. If `commits` is a truncated top-N prefix whose sum
/// never crosses half of `total_commits`, the prefix length is returned
/// as a lower bound — by definition the true bus factor is at least
/// that large.
pub fn compute_bus_factor(commits: &[i64], total_commits: i64) -> usize {
    if total_commits <= 0 {
        return 0;
    }
    let mut sorted: Vec<i64> = commits.iter().copied().filter(|c| *c > 0).collect();
    if sorted.is_empty() {
        return 0;
    }
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut acc = 0i64;
    for (i, c) in sorted.iter().enumerate() {
        acc = acc.saturating_add(*c);
        if acc.saturating_mul(2) > total_commits {
            return i + 1;
        }
    }
    sorted.len()
}

/// The fewest people who write half the commits for that count to be stated.
/// Below it the same figure reads as a warning about somebody's project, and
/// a maintainer must be able to link any gitdebt surface without that. The
/// count is then left off and the chart credits the people it plots.
pub const SHARED_AUTHORSHIP_MIN: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    /// The standalone tile is the grid's photo and nothing else: no title, no
    /// caption, no title block, no colophon. Its geometry has to match the
    /// grid's cell exactly, or a README grid built from these tiles would not
    /// line up with the chart it came from.
    #[test]
    fn contributor_avatar_is_one_photo_on_a_transparent_tile() {
        let row = ContributorRow {
            login: Some("zhom".into()),
            name: "zhom".into(),
            avatar_url: Some("data:image/png;base64,AAAA".into()),
            commits: 100,
        };
        let svg = render_contributor_avatar(&row, 0, &theme::DARK);

        assert!(svg.contains("viewBox=\"0 0 72 72\""));
        assert!(svg.contains("width=\"72\" height=\"72\""));
        assert!(svg.contains("transform=\"translate(5, 5)\""));
        assert!(svg.contains(
            "<clipPath id=\"gd-avatar-clip\"><rect width=\"62\" height=\"62\" /></clipPath>"
        ));
        assert!(svg.contains("class=\"avatar-edge\" x=\"0\" y=\"0\" width=\"62\" height=\"62\""));
        assert!(svg.contains("<image href=\"data:image/png;base64,AAAA\""));
        assert!(svg.contains("aria-label=\"zhom\""));

        assert!(!svg.contains("<title>"));
        assert!(!svg.contains("class=\"title\""));
        assert!(!svg.contains("class=\"caption\""));
        assert!(!svg.contains("data-gitdebt-logo"));
        assert!(!svg.contains("footer-link"));
        // Transparent like every other shareable surface: no sheet is painted
        // behind the photo.
        assert!(!svg.contains(&format!("fill=\"{}\"", theme::DARK.bg)));
        assert!(!svg.contains("<circle"));
        // Baked ink only.
        assert!(!svg.contains("var(--"));
        assert!(!svg.contains("prefers-color-scheme"));
        assert!(svg.contains(theme::DARK.border));

        assert_eq!(svg, render_contributor_avatar(&row, 0, &theme::DARK));
        assert_ne!(svg, render_contributor_avatar(&row, 0, &theme::LIGHT));
    }

    /// The tile carries the grid's own stagger so a README laid out from them
    /// reveals like the single-image chart, and freezes to a finished frame
    /// when motion is off.
    #[test]
    fn contributor_avatar_reveal_is_staggered_by_rank_and_freezes_static() {
        let row = ContributorRow {
            login: None,
            name: "Ada Lovelace".into(),
            avatar_url: None,
            commits: 3,
        };
        let first = render_contributor_avatar(&row, 0, &theme::LIGHT);
        let third = render_contributor_avatar(&row, 3, &theme::LIGHT);
        assert!(first.contains("begin=\"0.00s\""));
        assert!(third.contains(&format!("begin=\"{:.2}s\"", reveal_begin(3))));
        assert_ne!(first, third);

        // No avatar URL → the initial, never a broken <image>, and centred by
        // the baseline rather than a guessed offset.
        assert!(first.contains(">A</text>"));
        assert!(first.contains("dominant-baseline=\"central\""));
        assert!(!first.contains("<image"));

        // Static is the default output, and it is complete: the reveal's
        // finished opacity is already on the element.
        let frozen = crate::raster::freeze_svg_animations(&first);
        assert!(!frozen.contains("<animate"));
        assert!(frozen.contains("opacity=\"1\""));
    }

    /// A README grid is pasted with a fixed slot count and the author list
    /// underneath it moves, so the tail slots have to vanish rather than draw
    /// anything at all.
    #[test]
    fn blank_avatar_is_an_empty_one_pixel_tile() {
        let svg = render_blank_avatar();
        assert!(svg.contains("viewBox=\"0 0 1 1\""));
        assert!(svg.contains("width=\"1\" height=\"1\""));
        assert!(!svg.contains("fill="));
        assert!(!svg.contains("<rect"));
        assert!(!svg.contains("<circle"));
        assert!(!svg.contains("<text"));
        assert_eq!(svg, render_blank_avatar());
    }

    /// Both tiles have to survive the raster dispatcher in every encoding the
    /// route answers — an empty slot that 500s is the broken-image icon the
    /// transparent tile exists to avoid, and the 1x1 blank is the smallest
    /// surface either encoder will ever be handed.
    #[test]
    fn avatar_tiles_rasterize() {
        let row = ContributorRow {
            login: Some("zhom".into()),
            name: "zhom".into(),
            avatar_url: None,
            commits: 1,
        };
        for format in [
            crate::raster::RasterFormat::Png,
            crate::raster::RasterFormat::Webp,
        ] {
            let blank = crate::raster::rasterize(&render_blank_avatar(), format, 2.0)
                .expect("blank tile rasterizes");
            assert!(!blank.is_empty());

            let tile = crate::raster::rasterize(
                &render_contributor_avatar(&row, 0, &theme::DARK),
                format,
                2.0,
            )
            .expect("avatar tile rasterizes");
            assert!(!tile.is_empty());
        }
    }

    #[test]
    fn bus_factor_empty_is_zero() {
        assert_eq!(compute_bus_factor(&[], 0), 0);
        assert_eq!(compute_bus_factor(&[], 100), 0);
        assert_eq!(compute_bus_factor(&[0, 0], 0), 0);
        // Non-positive entries are ignored even with a bogus total.
        assert_eq!(compute_bus_factor(&[0, -3], 10), 0);
    }

    #[test]
    fn bus_factor_single_author_is_one() {
        assert_eq!(compute_bus_factor(&[42], 42), 1);
    }

    #[test]
    fn bus_factor_dominant_author() {
        // 60/30/10 → the top author alone exceeds half.
        assert_eq!(compute_bus_factor(&[60, 30, 10], 100), 1);
    }

    #[test]
    fn bus_factor_even_split_needs_strict_majority() {
        // 4 × 25: two authors reach exactly 50%, which does NOT exceed half.
        assert_eq!(compute_bus_factor(&[25, 25, 25, 25], 100), 3);
        // 50/50 needs both.
        assert_eq!(compute_bus_factor(&[50, 50], 100), 2);
    }

    #[test]
    fn bus_factor_input_order_does_not_matter() {
        assert_eq!(compute_bus_factor(&[1, 100, 2], 103), 1);
    }

    #[test]
    fn bus_factor_truncated_prefix_is_lower_bound() {
        // Top-2 prefix sums to 20 of 100 → can't cross half; report the
        // prefix length as a lower bound.
        assert_eq!(compute_bus_factor(&[10, 10], 100), 2);
    }

    #[test]
    fn bucket_months_empty() {
        assert!(bucket_months(&[]).is_empty());
    }

    #[test]
    fn bucket_months_sums_within_month_and_fills_gaps() {
        let d = |y, m, day, c| DayCount {
            day: NaiveDate::from_ymd_opt(y, m, day).unwrap(),
            commits: c,
        };
        // Unsorted on purpose; Feb and Mar are dormant.
        let days = vec![d(2026, 4, 2, 5), d(2026, 1, 5, 3), d(2026, 1, 20, 4)];
        let months = bucket_months(&days);
        assert_eq!(months.len(), 4);
        assert_eq!(
            months[0],
            MonthCount {
                month: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                commits: 7,
            }
        );
        assert_eq!(months[1].commits, 0);
        assert_eq!(months[2].commits, 0);
        assert_eq!(
            months[3],
            MonthCount {
                month: NaiveDate::from_ymd_opt(2026, 4, 1).unwrap(),
                commits: 5,
            }
        );
    }

    #[test]
    fn bucket_months_crosses_year_boundary() {
        let d = |y, m, day, c| DayCount {
            day: NaiveDate::from_ymd_opt(y, m, day).unwrap(),
            commits: c,
        };
        let days = vec![d(2025, 12, 31, 1), d(2026, 1, 1, 2)];
        let months = bucket_months(&days);
        assert_eq!(months.len(), 2);
        assert_eq!(
            months[0].month,
            NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
        );
        assert_eq!(
            months[1].month,
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()
        );
    }

    #[test]
    fn language_colors_are_deterministic_stable_and_distinct() {
        // Same input → same bytes, in both prints.
        for theme in [&theme::LIGHT, &theme::DARK] {
            assert_eq!(language_color("Rust", theme), language_color("Rust", theme));
            assert_eq!(
                language_color("Made-up lang", theme),
                language_color("Made-up lang", theme)
            );
        }
        // The conventional hue survives; only lightness is corrected. These
        // are real language brand colours and are not part of the palette.
        assert_eq!(conventional_language_color("Rust"), Some("#dea584"));
        assert_eq!(conventional_language_color("Go"), Some("#00add8"));
        assert_eq!(conventional_language_color("Config"), Some("#8b8b8b"));
        assert_eq!(conventional_language_color("Unknown language"), None);

        // Every common language resolves to its own color, per print.
        let langs = [
            "Rust",
            "TypeScript",
            "JavaScript",
            "Python",
            "Go",
            "C",
            "C++",
            "C#",
            "Java",
            "Kotlin",
            "Swift",
            "Ruby",
            "PHP",
            "Shell",
            "HTML",
            "CSS",
            "Vue",
            "Svelte",
            "Dart",
            "Scala",
            "Elixir",
            "Haskell",
            "Lua",
            "Zig",
            "Nix",
            "Markdown",
            "JSON",
            "YAML",
            "TOML",
            "SQL",
            "Dockerfile",
        ];
        for theme in [&theme::LIGHT, &theme::DARK] {
            let mut seen: std::collections::BTreeMap<String, &str> = Default::default();
            for name in langs {
                let color = language_color(name, theme);
                assert_eq!(color.len(), 7, "{name} must render as #rrggbb");
                if let Some(other) = seen.insert(color.clone(), name) {
                    panic!(
                        "{name} collides with {other} at {color} (dark={})",
                        theme.dark
                    );
                }
            }
        }
    }

    #[test]
    fn language_colors_stay_legible_on_both_prints() {
        // Near-black dark ground: nothing may sink below the readable floor
        // (Lua's #000080 and JSON's #292929 are the worst cases).
        for name in ["Lua", "JSON", "PowerShell", "Ruby", "C", "Less", "Made-up"] {
            let dark = parse_hex(&language_color(name, &theme::DARK)).expect("hex");
            assert!(
                luma(dark) >= 0.29,
                "{name} is too dark on the dark print: {dark:?}"
            );
            let light = parse_hex(&language_color(name, &theme::LIGHT)).expect("hex");
            assert!(
                luma(light) <= 0.56,
                "{name} is too light on the light print: {light:?}"
            );
        }
        for name in ["JavaScript", "OCaml", "Shell", "SVG"] {
            let light = parse_hex(&language_color(name, &theme::LIGHT)).expect("hex");
            assert!(luma(light) <= 0.56, "{name} washes out on paper");
        }
    }

    #[test]
    fn unnamed_languages_get_stable_hashed_hues() {
        let a = language_color("Whatsit", &theme::DARK);
        let b = language_color("Thingamajig", &theme::DARK);
        assert_ne!(a, b, "distinct unknown languages must not share a hue");
        assert_eq!(a, language_color("Whatsit", &theme::DARK));
        // `Config` is the documented "no single language" bucket and keeps
        // the achromatic gray rather than picking up a hue.
        assert_eq!(
            conventional_language_color("Config"),
            Some(NEUTRAL_LANGUAGE_COLOR)
        );
    }
}
