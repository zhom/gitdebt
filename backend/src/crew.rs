//! The people of a repository.
//!
//! GitHub turns off pointer events inside an image, so a README can only link
//! a person when that person is an image of their own. [`render_tile`] draws
//! one: the README puts it in its own `<a>`, the click opens the profile, and
//! the tile turns by itself to show what the person did.
//!
//! [`render_wall`] is everyone on one sheet, for the places that take a single
//! image. Opened as a document, each face there answers the pointer.

use crate::motion::{self, CYCLE_S};
use crate::repo_charts::ContributorRow;
use crate::sheet::{FOOTER_H, MARGIN, Sheet, WIDTH, count_of};
use crate::texture::{SANS, coord, escape_xml, fit};
use crate::theme::Theme;

/// Sheet size of one tile, in its own units.
pub const TILE_W: f32 = 132.0;
pub const TILE_H: f32 = 176.0;
const FACE: f32 = 124.0;
const INSET: f32 = 4.0;
const CUT: f32 = 14.0;

/// Months of activity on the back of a tile.
pub const ACTIVITY_MONTHS: usize = 12;

/// One person, with what the sheet states about them.
#[derive(Debug, Clone)]
pub struct Member {
    pub row: ContributorRow,
    /// Commits per month, oldest first, ending with the current month.
    pub months: [i64; ACTIVITY_MONTHS],
    /// What `row.commits` counts, in the singular: "commit" for a person or a
    /// project, "shared project" for somebody you build with.
    pub unit: &'static str,
    /// `owner/repo` when the tile is a project and not a person.
    pub project: Option<String>,
}

fn label(row: &ContributorRow) -> &str {
    row.login.as_deref().unwrap_or(&row.name)
}

fn commits(n: i64) -> String {
    count_of(n, "commit")
}

/// The square with the product's one cut corner.
fn cut_square(size: f32, cut: f32) -> String {
    format!(
        "M0 0H{s}V{e}L{e} {s}H0z",
        s = coord(size),
        e = coord(size - cut)
    )
}

/// The photo cut to its frame, or the person's initial when there is none.
fn face(row: &ContributorRow, size: f32, clip: &str, theme: &Theme) -> String {
    match &row.avatar_url {
        Some(url) => format!(
            "<image href=\"{}\" width=\"{s}\" height=\"{s}\" clip-path=\"url(#{clip})\" preserveAspectRatio=\"xMidYMid slice\" />",
            escape_xml(url),
            s = coord(size),
        ),
        None => format!(
            "<rect width=\"{s}\" height=\"{s}\" clip-path=\"url(#{clip})\" fill=\"{track}\" /><text x=\"{c}\" y=\"{c}\" text-anchor=\"middle\" dominant-baseline=\"central\" fill=\"{ink}\" font-family=\"{SANS}\" font-size=\"{fs}\" font-weight=\"600\">{initial}</text>",
            s = coord(size),
            c = coord(size / 2.0),
            fs = coord(size * 0.4),
            track = theme.track,
            ink = theme.fg,
            initial = escape_xml(
                &label(row)
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string()
            ),
        ),
    }
}

/// One person as a README tile. `rank` is 0-based and staggers the turn, so a
/// row of tiles turns as a wave.
pub fn render_tile(member: &Member, rank: usize, theme: &Theme) -> String {
    let row = &member.row;
    let most = member.months.iter().copied().max().unwrap_or(0).max(1) as f32;
    let step = (FACE - 28.0) / ACTIVITY_MONTHS as f32;
    let mut bars = String::new();
    // A quiet year is left out: an empty row of bars says nothing kind about
    // somebody whose work is the figure above it.
    let active = member.months.iter().any(|count| *count > 0);
    for (index, count) in member.months.iter().enumerate().filter(|_| active) {
        bars.push_str(&format!(
            "M{:.1} 108v{:.1}",
            14.0 + (index as f32 + 0.5) * step,
            -(1.0 + *count as f32 / most * 36.0),
        ));
    }
    let delay = coord((rank % 12) as f32 * 0.22);
    let css = format!(
        "@keyframes front {{ 0%, 46%, 96%, 100% {{ transform: scaleX(1); }} 49%, 93% {{ transform: scaleX(0); }} }}\n\
@keyframes back {{ 0%, 49%, 93%, 100% {{ transform: scaleX(0); }} 52%, 90% {{ transform: scaleX(1); }} }}\n\
.front, .back {{ transform-origin: {mid}px 0; animation: front {cycle}s ease-in-out {delay}s infinite; }}\n\
.back {{ animation-name: back; }}\n",
        mid = coord(FACE / 2.0),
        cycle = CYCLE_S * 0.75,
    );
    let name = label(row);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {TILE_W:.0} {TILE_H:.0}" width="{TILE_W:.0}" height="{TILE_H:.0}" role="img" aria-label="{full}, {reading}">
{motion}  <clipPath id="cut"><path d="{outline}" /></clipPath>
  <g transform="translate({INSET} {INSET})">
    <g class="back" transform="scale(0 1)">
      <path d="{outline}" fill="{track}" />
      <text x="14" y="42" fill="{fg}" font-family="{SANS}" font-size="28" font-weight="700">{count}</text>
      <text x="14" y="60" fill="{ink3}" font-family="{SANS}" font-size="13">{unit}</text>
      <path d="{bars}" stroke="{red}" stroke-width="{bar}" />
    </g>
    <g class="front">{photo}</g>
    <path d="{outline}" fill="none" stroke="{border}" />
  </g>
  <text x="{INSET}" y="148" fill="{fg}" font-family="{SANS}" font-size="14" font-weight="600">{name}</text>
  <text x="{INSET}" y="166" fill="{ink3}" font-family="{SANS}" font-size="13">{reading}</text>
</svg>"##,
        full = escape_xml(name),
        name = escape_xml(&fit(name, 14.0, FACE)),
        reading = count_of(row.commits, member.unit),
        motion = motion::sheet(&css),
        outline = cut_square(FACE, CUT),
        track = theme.track,
        fg = theme.fg,
        ink3 = theme.ink_3,
        red = theme.accent,
        border = theme.border,
        count = motion::grouped(row.commits),
        unit = if row.commits == 1 {
            member.unit.to_string()
        } else {
            format!("{}s", member.unit)
        },
        bar = coord(step * 0.66),
        photo = face(row, FACE, "cut", theme),
    )
}

/// The open place at the end of a crew: it links to the repository's own
/// contribution page.
pub fn render_open_tile(theme: &Theme) -> String {
    let css = "@keyframes march { to { stroke-dashoffset: -24; } }\n.edge { animation: march 1.6s linear infinite; }\n\
@keyframes beat { 0%, 100% { transform: scale(1); } 50% { transform: scale(1.18); } }\n\
.plus { transform-origin: 62px 62px; animation: beat 1.6s ease-in-out infinite; }\n";
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {TILE_W:.0} {TILE_H:.0}" width="{TILE_W:.0}" height="{TILE_H:.0}" role="img" aria-label="You? See where to start">
{motion}  <g transform="translate({INSET} {INSET})">
    <path class="edge" d="{outline}" fill="none" stroke="{red}" stroke-width="2" stroke-dasharray="7 5" />
    <path class="plus" d="M62 44V80M44 62H80" stroke="{red}" stroke-width="3" />
  </g>
  <text x="{INSET}" y="148" fill="{fg}" font-family="{SANS}" font-size="14" font-weight="600">You?</text>
  <text x="{INSET}" y="166" fill="{ink3}" font-family="{SANS}" font-size="13">See where to start</text>
</svg>"##,
        motion = motion::sheet(css),
        outline = cut_square(FACE, CUT),
        red = theme.accent,
        fg = theme.fg,
        ink3 = theme.ink_3,
    )
}

/// People drawn large on the wall.
pub const LEADS: usize = 7;
const LEAD: f32 = 104.0;
const REST: f32 = 40.0;
const REST_GAP: f32 = 8.0;

/// Everyone on one sheet: the most active people first and large, then the
/// rest of the crew.
pub fn render_wall(repo: &str, members: &[ContributorRow], theme: &Theme) -> String {
    let span = WIDTH - MARGIN * 2.0;
    let lead_step = (span - LEAD) / (LEADS - 1) as f32;
    let per_row = ((span + REST_GAP) / (REST + REST_GAP)) as usize;
    let mut people = String::new();
    for (index, row) in members.iter().enumerate() {
        let lead = index < LEADS;
        let size = if lead { LEAD } else { REST };
        let (x, y) = if lead {
            (MARGIN + index as f32 * lead_step, 136.0)
        } else {
            let place = index - LEADS;
            (
                MARGIN + (place % per_row) as f32 * (REST + REST_GAP),
                306.0 + (place / per_row) as f32 * (REST + REST_GAP),
            )
        };
        let name = label(row);
        let clip = format!("f{index}");
        let caption = if lead {
            format!(
                "<text class=\"v\" y=\"{}\">{}</text><text class=\"q\" y=\"{}\">{}</text>",
                coord(LEAD + 20.0),
                escape_xml(&fit(name, 14.0, lead_step - 8.0)),
                coord(LEAD + 38.0),
                commits(row.commits),
            )
        } else {
            String::new()
        };
        let outline = cut_square(size, if lead { CUT } else { 6.0 });
        let body = format!(
            "<title>{name}, {commits}</title><clipPath id=\"{clip}\"><path d=\"{outline}\" /></clipPath>{photo}<path class=\"edge\" d=\"{outline}\" />{caption}",
            name = escape_xml(name),
            commits = commits(row.commits),
            photo = face(row, size, &clip, theme),
        );
        let body = match &row.login {
            Some(login) => format!(
                "<a href=\"https://github.com/{}\" target=\"_blank\" rel=\"noopener\">{body}</a>",
                escape_xml(login)
            ),
            None => body,
        };
        people.push_str(&format!(
            "  <g transform=\"translate({} {})\"><g class=\"p{}\" style=\"--i:{index}\">{body}</g></g>\n",
            coord(x),
            coord(y),
            if lead { " lead" } else { "" },
        ));
    }
    let rows = members.len().saturating_sub(LEADS).div_ceil(per_row);
    let bottom = if rows > 0 {
        306.0 + rows as f32 * (REST + REST_GAP)
    } else {
        292.0
    };
    let turns = members.len().clamp(1, LEADS) as f32;
    let cycle = turns * 0.9 + 1.2;
    let css = format!(
        "    .edge {{ fill: none; stroke: {}; }}\n    a:hover .edge {{ stroke: {}; stroke-width: 3; }}\n",
        theme.border, theme.accent,
    );
    Sheet {
        width: WIDTH,
        height: bottom + FOOTER_H,
        aria: &format!(
            "{repo}: {}",
            count_of(members.len() as i64, "contributor")
        ),
        subject: repo,
        figure: &motion::grouped(members.len() as i64),
        measure: if members.len() == 1 {
            "contributor"
        } else {
            "contributors"
        },
        detail: "",
        css: &css,
        motion: &format!(
            "@keyframes drop {{ from {{ transform: translateY(-26px) scale(0.6); }} }}\n\
@keyframes step {{ 0%, {on}%, 100% {{ transform: translateY(0px); }} {mid}% {{ transform: translateY(-10px); }} }}\n\
@keyframes mark {{ 0%, {on}%, 100% {{ stroke: {border}; stroke-width: 1px; }} {mid}% {{ stroke: {red}; stroke-width: 3px; }} }}\n\
.p {{ transform-box: fill-box; transform-origin: center; animation: drop 0.6s cubic-bezier(0.3, 1.5, 0.5, 1) calc(var(--i) * 28ms) backwards; }}\n\
.lead {{ animation: drop 0.6s cubic-bezier(0.3, 1.5, 0.5, 1) calc(var(--i) * 28ms) backwards, step {cycle}s ease-in-out calc(1.4s + var(--i) * 0.9s) infinite; }}\n\
.lead .edge {{ animation: mark {cycle}s ease-in-out calc(1.4s + var(--i) * 0.9s) infinite; }}\n",
            cycle = coord(cycle),
            on = coord(100.0 * 1.2 / cycle),
            mid = coord(100.0 * 0.6 / cycle),
            border = theme.border,
            red = theme.accent,
        ),
    }
    .draw(&people, theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::{RasterFormat, rasterize};
    use crate::theme::{DARK, LIGHT};

    fn person(login: Option<&str>, name: &str, commits: i64) -> ContributorRow {
        ContributorRow {
            login: login.map(str::to_string),
            name: name.to_string(),
            avatar_url: None,
            commits,
        }
    }

    fn tile(rank: usize, theme: &Theme) -> String {
        render_tile(
            &Member {
                row: person(Some("ada"), "Ada", 1_749),
                months: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
                unit: "commit",
                project: None,
            },
            rank,
            theme,
        )
    }

    #[test]
    fn a_tile_shows_the_person_and_their_work_without_motion() {
        let svg = tile(0, &LIGHT);
        let still = motion::strip(&svg);
        assert!(still.contains(">ada</text>"));
        assert!(still.contains(">1,749 commits</text>"));
        // The back is folded away until the tile turns.
        assert!(still.contains("class=\"back\" transform=\"scale(0 1)\""));
        assert!(!still.contains("@keyframes"));
        assert!(rasterize(&svg, RasterFormat::Png, 1.0).is_ok());
        assert_ne!(svg, tile(0, &DARK));
    }

    #[test]
    fn a_tile_letters_its_own_unit_and_fits_a_long_name() {
        let shared = render_tile(
            &Member {
                row: person(Some("a-login-of-thirty-nine-characters-long1"), "x", 3),
                months: [0; ACTIVITY_MONTHS],
                unit: "shared project",
                project: None,
            },
            0,
            &LIGHT,
        );
        assert!(shared.contains(">3 shared projects</text>"));
        assert!(shared.contains("…</text>"));
    }

    #[test]
    fn a_quiet_year_draws_no_empty_bars() {
        let quiet = render_tile(
            &Member {
                row: person(Some("ada"), "Ada", 1_267),
                months: [0; ACTIVITY_MONTHS],
                unit: "commit",
                project: None,
            },
            0,
            &LIGHT,
        );
        assert!(!quiet.contains("108v"));
        assert!(quiet.contains(">1,267</text>"));
        assert!(tile(0, &LIGHT).contains("108v"));
    }

    #[test]
    fn a_row_of_tiles_turns_as_a_wave() {
        assert_eq!(tile(3, &LIGHT), tile(3, &LIGHT));
        assert_ne!(tile(0, &LIGHT), tile(3, &LIGHT));
        assert_eq!(
            motion::strip(&tile(0, &LIGHT)),
            motion::strip(&tile(3, &LIGHT))
        );
    }

    #[test]
    fn a_tile_carries_no_link_of_its_own() {
        // The README's `<a>` owns the tile. A link inside an image never fires.
        assert!(!tile(0, &LIGHT).contains("<a "));
        assert!(!render_open_tile(&LIGHT).contains("<a "));
    }

    #[test]
    fn the_wall_holds_everyone_and_links_each_login() {
        let people: Vec<ContributorRow> = (0..29)
            .map(|index| person(Some(&format!("author-{index}")), "x", 29 - index))
            .chain([person(None, "No <Login>", 1)])
            .collect();
        let svg = render_wall("foo/bar", &people, &LIGHT);
        assert_eq!(svg.matches("<clipPath").count(), 30);
        assert_eq!(svg.matches("href=\"https://github.com/author-").count(), 29);
        assert!(svg.contains("foo/bar: 30 contributors"));
        assert!(svg.contains("No &lt;Login&gt;"));
        assert!(rasterize(&svg, RasterFormat::Png, 1.0).is_ok());
    }
}
