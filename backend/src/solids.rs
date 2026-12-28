//! Quantities drawn as solids: columns for a run of months, beams for a
//! ranking, and a podium for people.
//!
//! One projection serves them all. The front face carries the measured length
//! at true scale, and the top and end faces only give it depth, so two solids
//! compare exactly as two flat bars do. The largest value is the one red solid.

use chrono::Datelike;

use crate::motion::{self, CYCLE_S, tone};
use crate::repo_charts::{
    AuthorShare, ContributionProfile, DayCount, FileRow, LanguageBar, MonthCount, TodoPoint,
    bucket_months, language_color,
};
use crate::sheet::{self, FOOTER_H, HEADER_H, MARGIN, Sheet, WIDTH, count_of};
use crate::texture::{coord, escape_xml, fit};
use crate::theme::{Theme, pens_for};

/// How far a solid recedes, up and to the right, for one unit of depth.
const RECEDE: (f32, f32) = (0.62, -0.42);

/// The three faces of one ink: front, top, end.
fn faces(ink: &str, theme: &Theme) -> [String; 3] {
    if theme.dark {
        [
            tone(ink, theme.bg, 0.2),
            ink.to_string(),
            tone(ink, theme.bg, 0.55),
        ]
    } else {
        [
            ink.to_string(),
            tone(ink, theme.bg, 0.45),
            tone(ink, "#000000", 0.28),
        ]
    }
}

/// A box whose front face is `w` by `h` with its lower left corner at `(x, y)`.
fn solid(x: f32, y: f32, w: f32, h: f32, depth: f32, inks: &[String; 3]) -> String {
    let (dx, dy) = (depth * RECEDE.0, depth * RECEDE.1);
    let n = coord;
    format!(
        "<path fill=\"{}\" d=\"M{x} {t}h{w}v{h}h-{w}z\"/><path fill=\"{}\" d=\"M{x} {t}l{dx} {dy}h{w}l{bx} {by}z\"/><path fill=\"{}\" d=\"M{r} {t}l{dx} {dy}v{h}l{bx} {by}z\"/>",
        inks[0],
        inks[1],
        inks[2],
        x = n(x),
        t = n(y - h),
        w = n(w),
        h = n(h),
        r = n(x + w),
        dx = n(dx),
        dy = n(dy),
        bx = n(-dx),
        by = n(-dy),
    )
}

fn rise_css(count: usize) -> String {
    let step = (900.0 / count.max(1) as f32).min(60.0);
    format!(
        "@keyframes up {{ from {{ transform: scaleY(0); }} }}\n\
@keyframes swell {{ 0%, 8%, 100% {{ transform: scaleY(1); }} 4% {{ transform: scaleY(0.8); }} }}\n\
.c {{ transform-box: fill-box; transform-origin: 50% 100%; animation: up 0.8s cubic-bezier(0.2, 0.9, 0.2, 1) calc(var(--i) * {step:.0}ms) backwards, swell {CYCLE_S}s ease-in-out calc(6s + var(--i) * {step:.0}ms) infinite; }}\n\
@keyframes land {{ from {{ opacity: 0; }} }}\n\
.note {{ animation: land 0.4s ease-out 1.5s backwards; }}\n"
    )
}

fn grow_css() -> String {
    format!(
        "@keyframes out {{ from {{ transform: scaleX(0); }} }}\n\
@keyframes reach {{ 0%, 8%, 100% {{ transform: scaleX(1); }} 4% {{ transform: scaleX(0.94); }} }}\n\
.c {{ transform-box: fill-box; transform-origin: 0% 50%; animation: out 0.8s cubic-bezier(0.2, 0.9, 0.2, 1) calc(var(--i) * 70ms) backwards, reach {CYCLE_S}s ease-in-out calc(6s + var(--i) * 90ms) infinite; }}\n\
@keyframes land {{ from {{ opacity: 0; }} }}\n\
.note {{ animation: land 0.4s ease-out calc(0.5s + var(--i) * 70ms) backwards; }}\n"
    )
}

/// One column of a run.
struct Column {
    value: i64,
    reading: String,
    /// Lettered on the baseline.
    mark: Option<String>,
}

/// A run of columns on one baseline, with the tallest measured in red.
fn columns(run: &[Column], top: f32, base: f32, theme: &Theme) -> String {
    let span = WIDTH - MARGIN * 2.0;
    let pitch = span / run.len() as f32;
    let width = (pitch * 0.62).min(64.0);
    let depth = (width * 0.62).min(26.0);
    let most = run.iter().map(|c| c.value).max().unwrap_or(0).max(1) as f32;
    // The latest of equal peaks: it is the one a reader remembers.
    let peak = run
        .iter()
        .enumerate()
        .filter(|(_, column)| column.value > 0)
        .max_by_key(|(_, column)| column.value)
        .map(|(index, _)| index);
    let (plain, red) = (faces(theme.ink_3, theme), faces(theme.accent, theme));
    let mut out = String::new();
    let mut last_mark = f32::MIN;
    for (index, column) in run.iter().enumerate() {
        let x = MARGIN + index as f32 * pitch + (pitch - width) / 2.0;
        let is_peak = Some(index) == peak;
        let height = if column.value <= 0 {
            1.0
        } else {
            (column.value as f32 / most * (base - top)).max(2.0)
        };
        out.push_str(&format!(
            "  <g class=\"c\" style=\"--i:{index}\">{}<title>{}</title></g>\n",
            solid(
                x,
                base,
                width,
                height,
                depth,
                if is_peak { &red } else { &plain }
            ),
            escape_xml(&column.reading),
        ));
        if is_peak {
            out.push_str(&format!(
                "  <text class=\"note\" x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"{}\" font-family=\"{}\" font-size=\"16\" font-weight=\"700\">{}</text>\n",
                coord((x + (width + depth * RECEDE.0) / 2.0).clamp(MARGIN + 20.0, WIDTH - MARGIN - 20.0)),
                coord(base - height + depth * RECEDE.1 - 10.0),
                theme.accent,
                crate::texture::SANS,
                motion::grouped(column.value),
            ));
        }
        let middle = x + width / 2.0;
        if let Some(mark) = &column.mark
            && middle - last_mark >= 42.0
        {
            last_mark = middle;
            out.push_str(&format!(
                "  <text class=\"q\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{mark}</text>\n",
                coord(middle),
                coord(base + 22.0),
            ));
        }
    }
    out
}

/// Most columns a sheet holds before months join into quarters, then years.
const MAX_COLUMNS: usize = 48;

/// Months as columns, joined until the run fits its sheet.
fn month_columns(months: &[MonthCount], unit: &str) -> (Vec<Column>, &'static str) {
    let (size, period) = [(1, "month"), (3, "quarter"), (12, "year")]
        .into_iter()
        .find(|(size, _)| months.len() / size <= MAX_COLUMNS)
        .unwrap_or((12, "year"));
    let mut run: Vec<(i32, u32, i64)> = Vec::new();
    for month in months {
        let slot = month.month.month0() / size as u32;
        match run.last_mut() {
            Some(last) if (last.0, last.1) == (month.month.year(), slot) => {
                last.2 = last.2.saturating_add(month.commits);
            }
            _ => run.push((month.month.year(), slot, month.commits)),
        }
    }
    let short = run.len() <= 16;
    let columns = run
        .iter()
        .enumerate()
        .map(|(index, (year, slot, value))| {
            let first = chrono::NaiveDate::from_ymd_opt(*year, slot * size as u32 + 1, 1)
                .expect("a slot opens on a month");
            let name = match size {
                1 => first.format("%b %Y").to_string(),
                3 => format!("Q{} {year}", slot + 1),
                _ => year.to_string(),
            };
            Column {
                value: *value,
                reading: format!("{name}, {}", count_of(*value, unit)),
                mark: if *slot == 0 || (index == 0 && size < 12) {
                    Some(year.to_string())
                } else if short && size == 1 {
                    Some(first.format("%b").to_string())
                } else {
                    None
                },
            }
        })
        .collect();
    (columns, period)
}

const RUN_TOP: f32 = HEADER_H + 34.0;
const RUN_BASE: f32 = 336.0;

/// Commits per month, with the busiest one in red.
pub fn commit_trend(subject: &str, days: &[DayCount], theme: &Theme) -> String {
    let months = bucket_months(days);
    let total: i64 = months.iter().map(|month| month.commits).sum();
    if total <= 0 {
        return sheet::empty(subject, "no commit data yet", theme);
    }
    let (run, period) = month_columns(&months, "commit");
    let peak = run
        .iter()
        .max_by_key(|column| column.value)
        .map(|column| column.reading.clone())
        .unwrap_or_default();
    Sheet {
        width: WIDTH,
        height: RUN_BASE + 34.0 + FOOTER_H,
        aria: &format!("Commits per {period} for {subject}, busiest {peak}"),
        subject,
        figure: &motion::grouped(total),
        measure: &format!("commits, by {period}"),
        detail: &format!("Busiest was {peak}"),
        css: "",
        motion: &rise_css(run.len()),
    }
    .draw(&columns(&run, RUN_TOP, RUN_BASE, theme), theme)
}

/// The running count of TODO and FIXME markers at the end of each month.
pub fn todo_trend(subject: &str, points: &[TodoPoint], theme: &Theme) -> String {
    let Some(last) = points.last() else {
        return sheet::empty(
            subject,
            "no TODO/FIXME movement in the analyzed commit window",
            theme,
        );
    };
    let mut months: Vec<MonthCount> = Vec::new();
    for point in points {
        let month = point.day.with_day(1).unwrap_or(point.day);
        // A month nobody touched a marker in ends where the last one did.
        while let Some(previous) = months.last().copied() {
            let next = previous
                .month
                .checked_add_months(chrono::Months::new(1))
                .unwrap_or(month);
            if previous.month >= month || next >= month {
                break;
            }
            months.push(MonthCount {
                month: next,
                commits: previous.commits,
            });
        }
        match months.last_mut() {
            Some(open) if open.month == month => open.commits = point.running_total,
            _ => months.push(MonthCount {
                month,
                commits: point.running_total,
            }),
        }
    }
    // A running count does not add up across months, so a long history keeps
    // its last months instead of joining them.
    let recent = &months[months.len().saturating_sub(MAX_COLUMNS)..];
    let (run, _) = month_columns(recent, "marker");
    Sheet {
        width: WIDTH,
        height: RUN_BASE + 34.0 + FOOTER_H,
        aria: &format!("Recent TODO/FIXME movement for {subject}"),
        subject,
        figure: &motion::grouped(last.running_total),
        measure: "TODO and FIXME markers",
        detail: "Running count at the end of each month",
        css: "",
        motion: &rise_css(run.len()),
    }
    .draw(&columns(&run, RUN_TOP, RUN_BASE, theme), theme)
}

/// One ranked row.
struct Beam {
    label: String,
    title: String,
    href: Option<String>,
    value: i64,
    note: String,
    ink: String,
}

/// A ranking of beams from one datum. `label_w` is the room for the names.
fn beams(rows: &[Beam], label_w: f32, theme: &Theme) -> (String, f32) {
    const ROW: f32 = 34.0;
    const THICK: f32 = 15.0;
    const DEPTH: f32 = 14.0;
    let datum = MARGIN + label_w;
    let reach = WIDTH - MARGIN - datum - 150.0;
    let most = rows.iter().map(|row| row.value).max().unwrap_or(1).max(1) as f32;
    let mut out = String::new();
    for (index, row) in rows.iter().enumerate() {
        let base = HEADER_H + 22.0 + index as f32 * ROW + THICK;
        let length = (row.value.max(0) as f32 / most * reach).max(2.0);
        let text_y = coord(base - THICK / 2.0 + 5.0);
        let name = format!(
            "<text class=\"v\" x=\"{MARGIN}\" y=\"{text_y}\">{}</text>",
            escape_xml(&row.label)
        );
        let name = match &row.href {
            Some(href) => format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noopener\">{name}</a>",
                escape_xml(href)
            ),
            None => name,
        };
        out.push_str(&format!(
            "  <g style=\"--i:{index}\"><title>{title}</title>{name}<g class=\"c\">{shape}</g><text class=\"note\" x=\"{vx}\" y=\"{text_y}\"><tspan class=\"v\">{value}</tspan><tspan class=\"q\" dx=\"8\">{note}</tspan></text></g>\n",
            title = escape_xml(&row.title),
            shape = solid(datum, base, length, THICK, DEPTH, &faces(&row.ink, theme)),
            vx = coord(datum + length + DEPTH * RECEDE.0 + 10.0),
            value = motion::grouped(row.value),
            note = escape_xml(&row.note),
        ));
    }
    (out, HEADER_H + 22.0 + rows.len() as f32 * ROW)
}

struct FileRanking<'a> {
    title: &'a str,
    detail: &'a str,
    empty: &'a str,
}

fn files(repo: &str, rows: &[FileRow], text: &FileRanking<'_>, theme: &Theme) -> String {
    if rows.is_empty() {
        return sheet::empty(repo, text.empty, theme);
    }
    let rows: Vec<Beam> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| Beam {
            label: sheet::tail(&row.path, 38),
            title: format!("{}: {}", row.path, count_of(row.count, "commit")),
            href: Some(format!("https://github.com/{repo}/blob/HEAD/{}", row.path)),
            value: row.count,
            note: String::new(),
            ink: if index == 0 {
                theme.accent
            } else {
                theme.ink_3
            }
            .to_string(),
        })
        .collect();
    let (drawing, bottom) = beams(&rows, 312.0, theme);
    Sheet {
        width: WIDTH,
        height: bottom + FOOTER_H,
        aria: &format!("{} in {repo}", text.title),
        subject: repo,
        figure: "",
        measure: text.title,
        detail: text.detail,
        css: "",
        motion: &grow_css(),
    }
    .draw(&drawing, theme)
}

pub fn fix_labelled(repo: &str, rows: &[FileRow], theme: &Theme) -> String {
    files(
        repo,
        rows,
        &FileRanking {
            title: "Fix-labelled changes",
            detail: "Fix-labelled commits per file in the analyzed commit window",
            empty: "no fix-labelled changes in the analyzed commit window",
        },
        theme,
    )
}

pub fn top_changed(repo: &str, rows: &[FileRow], theme: &Theme) -> String {
    files(
        repo,
        rows,
        &FileRanking {
            title: "Most active files",
            detail: "Commits per file in the analyzed commit window",
            empty: "no file changes in the analyzed commit window",
        },
        theme,
    )
}

/// Lines of code by language. A tree whose lines were never counted is ranked
/// by files, and says so.
pub fn languages(subject: &str, rows: &[LanguageBar], theme: &Theme) -> String {
    if rows.is_empty() {
        return sheet::empty(subject, "no recognized source files in HEAD", theme);
    }
    let lines = |row: &LanguageBar| row.lines_code + row.lines_blank + row.lines_comment;
    let by_files = rows.iter().all(|row| lines(row) == 0);
    let value = |row: &LanguageBar| if by_files { row.files } else { lines(row) };
    let total: i64 = rows.iter().map(value).sum();
    let code: i64 = rows.iter().map(|row| row.lines_code).sum();
    let all_files: i64 = rows.iter().map(|row| row.files).sum();
    let beams_in: Vec<Beam> = rows
        .iter()
        .map(|row| Beam {
            label: sheet::head(&row.language, 18),
            title: if by_files {
                format!(
                    "{}: {} in current HEAD",
                    row.language,
                    count_of(row.files, "file")
                )
            } else {
                format!(
                    "{}: {} code, {} comments, {} blank",
                    row.language,
                    motion::grouped(row.lines_code),
                    motion::grouped(row.lines_comment),
                    motion::grouped(row.lines_blank),
                )
            },
            href: None,
            value: value(row),
            note: if by_files {
                if row.files == 1 { "file" } else { "files" }.to_string()
            } else {
                count_of(row.files, "file")
            },
            ink: language_color(&row.language, theme),
        })
        .collect();
    let (drawing, bottom) = beams(&beams_in, 152.0, theme);
    let kinds = count_of(rows.len() as i64, "language");
    Sheet {
        width: WIDTH,
        height: bottom + FOOTER_H,
        aria: &format!("Languages of {subject}"),
        subject,
        figure: &motion::grouped(total),
        measure: &if by_files {
            format!("files in {kinds}")
        } else {
            format!("lines in {kinds}")
        },
        detail: &if by_files {
            String::new()
        } else {
            format!(
                "{} lines of code in {}",
                motion::grouped(code),
                count_of(all_files, "file")
            )
        },
        css: "",
        motion: &grow_css(),
    }
    .draw(&drawing, theme)
}

/// Commits in the account's own repositories beside commits in other people's.
pub fn contribution_profile(subject: &str, profile: &ContributionProfile, theme: &Theme) -> String {
    let total = profile.owned_commits.max(0) + profile.external_commits.max(0);
    if total == 0 {
        return sheet::empty(subject, "no tracked commits yet", theme);
    }
    let pens = pens_for(theme, &["owned", "external"]);
    let rows: Vec<Beam> = [
        (
            "Own projects",
            profile.owned_commits,
            profile.owned_repos,
            pens[0],
        ),
        (
            "Other projects",
            profile.external_commits,
            profile.external_repos,
            theme.accent,
        ),
    ]
    .into_iter()
    .filter(|(_, commits, _, _)| *commits > 0)
    .map(|(label, commits, repos, ink)| Beam {
        label: label.to_string(),
        title: format!("{label}: {}", count_of(commits, "commit")),
        href: None,
        value: commits,
        note: if repos == 1 {
            "in 1 repository".to_string()
        } else {
            format!("in {} repositories", motion::grouped(repos))
        },
        ink: ink.to_string(),
    })
    .collect();
    let (drawing, bottom) = beams(&rows, 140.0, theme);
    Sheet {
        width: WIDTH,
        height: bottom + FOOTER_H,
        aria: &format!("Contribution footprint of {subject}"),
        subject,
        figure: &motion::grouped(total),
        measure: "commits across tracked repositories",
        detail: &if profile.visionary_count > 0 {
            count_of(profile.visionary_count, "breakout project")
        } else {
            String::new()
        },
        css: "",
        motion: &grow_css(),
    }
    .draw(&drawing, theme)
}

/// People a podium holds.
const PODIUM: usize = 7;

/// The people who write the most commits, each standing on their own column.
///
/// Heights are the commits themselves. People under one percent of the work
/// are left out, because their column would have no height to read. The sheet
/// credits who is on it and never states how few they are.
pub fn podium(repo: &str, authors: &[AuthorShare], total_commits: i64, theme: &Theme) -> String {
    let mut people: Vec<&AuthorShare> = authors
        .iter()
        .filter(|author| author.commits > 0 && author.commits * 100 >= total_commits)
        .collect();
    people.sort_by(|a, b| {
        b.commits
            .cmp(&a.commits)
            .then_with(|| a.label.cmp(&b.label))
    });
    people.truncate(PODIUM);
    if people.is_empty() || total_commits <= 0 {
        return sheet::empty(repo, "no contributor data yet", theme);
    }
    const FACE: f32 = 68.0;
    let base = 408.0;
    let pitch = ((WIDTH - MARGIN * 2.0) / people.len() as f32).min(150.0);
    let width = 76.0;
    let depth = 34.0;
    let most = people[0].commits as f32;
    let (lead, plain) = (faces(theme.accent, theme), faces(theme.ink_3, theme));
    let mut drawing = String::new();
    for (index, person) in people.iter().enumerate() {
        let x = MARGIN + index as f32 * pitch;
        let height = (person.commits as f32 / most * 130.0).max(4.0);
        let top = base - height;
        let face = match &person.avatar_url {
            Some(url) => format!(
                "<image href=\"{}\" width=\"{FACE}\" height=\"{FACE}\" preserveAspectRatio=\"xMidYMid slice\"/>",
                escape_xml(url)
            ),
            None => format!(
                "<rect width=\"{FACE}\" height=\"{FACE}\" fill=\"{}\"/><text x=\"34\" y=\"34\" text-anchor=\"middle\" dominant-baseline=\"central\" fill=\"{}\" font-family=\"{}\" font-size=\"28\" font-weight=\"600\">{}</text>",
                theme.track,
                theme.fg,
                crate::texture::SANS,
                escape_xml(
                    &person
                        .label
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .to_string()
                ),
            ),
        };
        let share = person.commits as f32 / total_commits as f32 * 100.0;
        let body = format!(
            "<title>{label}: {count}, {share:.1}%</title><g class=\"c\">{shape}</g><g class=\"stand\"><g transform=\"translate({fx} {fy})\">{face}<path class=\"edge\" d=\"M0 0h{FACE}v{FACE}h-{FACE}z\"/></g></g><text class=\"v\" x=\"{x}\" y=\"{ny}\">{name}</text><text class=\"q\" x=\"{x}\" y=\"{cy}\">{count}</text>",
            label = escape_xml(&person.label),
            name = escape_xml(&fit(&person.label, 14.0, pitch - 12.0)),
            count = count_of(person.commits, "commit"),
            shape = solid(
                x,
                base,
                width,
                height,
                depth,
                if index == 0 { &lead } else { &plain }
            ),
            fx = coord(x + depth * RECEDE.0 / 2.0 + 4.0),
            fy = coord(top + depth * RECEDE.1 / 2.0 - FACE),
            x = coord(x),
            ny = coord(base + 22.0),
            cy = coord(base + 40.0),
        );
        let body = match &person.login {
            Some(login) => format!(
                "<a href=\"https://github.com/{}\" target=\"_blank\" rel=\"noopener\">{body}</a>",
                escape_xml(login)
            ),
            None => body,
        };
        drawing.push_str(&format!("  <g style=\"--i:{index}\">{body}</g>\n"));
    }
    let css = format!(
        "    .edge {{ fill: none; stroke: {}; }}\n    a:hover .edge {{ stroke: {}; stroke-width: 3; }}\n",
        theme.border, theme.accent
    );
    Sheet {
        width: WIDTH,
        height: base + 54.0 + FOOTER_H - 14.0,
        aria: &format!("Top contributors for {repo}"),
        subject: repo,
        figure: "",
        measure: "Top contributors",
        detail: "By commits in the analyzed history",
        css: &css,
        motion: &format!(
            "@keyframes up {{ from {{ transform: scaleY(0); }} }}\n\
.c {{ transform-box: fill-box; transform-origin: 50% 100%; animation: up 0.9s cubic-bezier(0.2, 0.9, 0.2, 1) calc(var(--i) * 120ms) backwards; }}\n\
@keyframes arrive {{ from {{ transform: translateY(-70px); opacity: 0; }} }}\n\
@keyframes hop {{ 0%, 6%, 100% {{ transform: translateY(0px); }} 3% {{ transform: translateY(-16px); }} }}\n\
.stand {{ animation: arrive 0.5s cubic-bezier(0.3, 1.4, 0.5, 1) calc(0.7s + var(--i) * 120ms) backwards, hop {}s ease-out calc(4s + var(--i) * 0.35s) infinite; }}\n",
            CYCLE_S * 0.6
        ),
    }
    .draw(&drawing, theme)
}

/// Blocks on the sheet of a person's repositories.
const BLOCKS: usize = 7;

/// A person's repositories as blocks on one ground. A block is a cube and its
/// volume is the stars, so a project with a thousand times the stars is ten
/// times as wide, and the small ones stay in sight.
pub fn repositories(subject: &str, repos: &[(String, i64)], theme: &Theme) -> String {
    let mut named: Vec<&(String, i64)> = repos.iter().filter(|(_, stars)| *stars > 0).collect();
    named.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total: i64 = named.iter().map(|(_, stars)| stars).sum();
    let count = named.len();
    named.truncate(BLOCKS);
    if named.is_empty() {
        return sheet::empty(subject, "no starred repositories yet", theme);
    }
    const GAP: f32 = 22.0;
    const SLOT: f32 = 74.0;
    const TALLEST: f32 = 170.0;
    let base = 386.0;
    let span = WIDTH - MARGIN * 2.0;
    let side = |stars: i64, unit: f32| (stars as f32).cbrt() * unit;
    // A block is as wide as its cube, and at least as wide as its lettering.
    // The top face leans over the next slot by the depth it recedes.
    let slot = |stars: i64, unit: f32| (side(stars, unit) * (1.0 + 0.5 * RECEDE.0)).max(SLOT) + GAP;
    let room = |unit: f32| {
        named
            .iter()
            .map(|(_, stars)| slot(*stars, unit))
            .sum::<f32>()
    };
    let mut unit = TALLEST / (named[0].1 as f32).cbrt();
    while room(unit) > span + GAP && unit > 0.01 {
        unit *= 0.96;
    }
    let (lead, plain) = (faces(theme.accent, theme), faces(theme.ink_3, theme));
    let mut drawing = String::new();
    let mut x = MARGIN;
    for (index, (repo, stars)) in named.iter().enumerate() {
        let edge = side(*stars, unit).max(3.0);
        let width = slot(*stars, unit) - GAP;
        let name = repo.rsplit('/').next().unwrap_or(repo);
        drawing.push_str(&format!(
            "  <a href=\"https://gitdebt.com/{slug}\" target=\"_blank\" rel=\"noopener\"><title>{slug}: {reading}</title><g class=\"c\" style=\"--i:{index}\">{block}</g><text class=\"v\" x=\"{x}\" y=\"{ny}\">{name}</text><text class=\"q\" x=\"{x}\" y=\"{sy}\">{reading}</text></a>\n",
            slug = escape_xml(repo),
            reading = count_of(*stars, "star"),
            block = solid(x, base, edge, edge, edge * 0.5, if index == 0 { &lead } else { &plain }),
            name = escape_xml(&fit(name, 14.0, width + GAP - 8.0)),
            x = coord(x),
            ny = coord(base + 22.0),
            sy = coord(base + 40.0),
        ));
        x += width + GAP;
    }
    Sheet {
        width: WIDTH,
        height: base + 40.0 + FOOTER_H,
        aria: &format!("Repositories of {subject}: {}", count_of(total, "star")),
        subject,
        figure: &motion::grouped(total),
        measure: &format!(
            "stars in {count} {}",
            if count == 1 {
                "repository"
            } else {
                "repositories"
            }
        ),
        detail: "The volume of a block is its stars",
        css: "",
        motion: &rise_css(named.len()),
    }
    .draw(&drawing, theme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion;
    use crate::theme::{DARK, LIGHT};
    use chrono::NaiveDate;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("date")
    }

    fn commit_days() -> Vec<DayCount> {
        [(2026, 1, 4, 3), (2026, 2, 9, 10), (2026, 4, 1, 6)]
            .into_iter()
            .map(|(y, m, d, commits)| DayCount {
                day: day(y, m, d),
                commits,
            })
            .collect()
    }

    #[test]
    fn blocks_fit_the_sheet_and_hold_their_volume() {
        let repos = |stars: &[i64]| -> Vec<(String, i64)> {
            stars
                .iter()
                .enumerate()
                .map(|(index, stars)| (format!("ada/a-long-repository-name-{index}"), *stars))
                .collect()
        };
        for stars in [
            &[5136, 7, 4, 2, 1, 1, 1, 1][..],
            &[9000; 8][..],
            &[1][..],
            &[250_000, 90_000, 80_000, 70_000, 60_000, 50_000, 40_000][..],
        ] {
            let svg = repositories("@ada", &repos(stars), &LIGHT);
            assert_eq!(
                svg.matches("<a href").count(),
                stars.len().min(BLOCKS) + 1,
                "{stars:?}"
            );
            for x in svg.split("class=\"v\" x=\"").skip(1) {
                let x: f32 = x.split('"').next().unwrap_or("").parse().expect("x");
                assert!(
                    (MARGIN..WIDTH - MARGIN - 40.0).contains(&x),
                    "{stars:?}: {x}"
                );
            }
        }
        assert!(repositories("@ada", &repos(&[0]), &LIGHT).contains("no starred"));
        assert!(repositories("@ada", &repos(&[3, 2]), &LIGHT).contains("stars in 2 repositories"));
    }

    fn author(label: &str, commits: i64) -> AuthorShare {
        AuthorShare {
            label: label.to_string(),
            login: Some(label.to_string()),
            avatar_url: None,
            commits,
        }
    }

    fn sheets(theme: &Theme) -> Vec<(&'static str, String)> {
        let rows = [
            FileRow {
                path: "src/auth.rs".into(),
                count: 47,
            },
            FileRow {
                path: "src/<b>.rs".into(),
                count: 12,
            },
        ];
        let langs = [LanguageBar {
            language: "Rust".into(),
            files: 3,
            lines_code: 1_200,
            lines_blank: 100,
            lines_comment: 60,
        }];
        let todo = [
            TodoPoint {
                day: day(2026, 1, 3),
                running_total: 5,
            },
            TodoPoint {
                day: day(2026, 4, 3),
                running_total: 9,
            },
        ];
        let profile = ContributionProfile {
            owned_repos: 4,
            external_repos: 9,
            owned_commits: 900,
            external_commits: 60,
            visionary_count: 0,
        };
        vec![
            ("trend", commit_trend("foo/bar", &commit_days(), theme)),
            ("todo", todo_trend("foo/bar", &todo, theme)),
            ("files", top_changed("foo/bar", &rows, theme)),
            ("fixes", fix_labelled("foo/bar", &rows, theme)),
            ("languages", languages("foo/bar", &langs, theme)),
            ("profile", contribution_profile("@ada", &profile, theme)),
            (
                "podium",
                podium(
                    "foo/bar",
                    &[author("ada", 60), author("bob", 40)],
                    100,
                    theme,
                ),
            ),
            ("empty", commit_trend("foo/bar", &[], theme)),
        ]
    }

    #[test]
    fn every_sheet_is_deterministic_branded_and_free_of_page_colors() {
        for theme in [&LIGHT, &DARK] {
            for ((name, svg), (_, again)) in sheets(theme).into_iter().zip(sheets(theme)) {
                assert_eq!(svg, again, "{name}");
                assert!(svg.contains("data-gitdebt-logo=\"true\""), "{name}");
                assert!(svg.contains(theme.fg), "{name}");
                for banned in ["var(--bg", "<filter", "Gradient", "<pattern", "<b>"] {
                    assert!(!svg.contains(banned), "{name} carries {banned}");
                }
            }
        }
    }

    #[test]
    fn the_finished_drawing_needs_no_motion() {
        for (name, svg) in sheets(&LIGHT) {
            let still = motion::strip(&svg);
            assert!(!still.contains("@keyframes"), "{name}");
            let png = crate::raster::rasterize(&svg, crate::raster::RasterFormat::Png, 1.0);
            assert!(png.is_ok(), "{name} does not rasterize");
        }
    }

    #[test]
    fn the_busiest_month_is_the_red_column() {
        let svg = commit_trend("foo/bar", &commit_days(), &LIGHT);
        assert!(svg.contains("Busiest was Feb 2026, 10 commits"));
        // March had no commits. It keeps its place in the run.
        assert!(svg.contains("Mar 2026, 0 commits"));
        assert_eq!(svg.matches("class=\"c\"").count(), 4);
        // The front face of one column, and the figure over it.
        assert_eq!(
            svg.matches(&format!("fill=\"{}\"", LIGHT.accent)).count(),
            2
        );
    }

    #[test]
    fn a_long_history_joins_months_until_it_fits() {
        let days: Vec<DayCount> = (0..240)
            .map(|index| DayCount {
                day: day(2006 + index / 12, (index % 12) as u32 + 1, 2),
                commits: 5,
            })
            .collect();
        let svg = commit_trend("foo/bar", &days, &LIGHT);
        assert!(svg.contains("commits, by year"));
        assert!(svg.contains("2010, 60 commits"));
        assert_eq!(svg.matches("class=\"c\"").count(), 20);
    }

    #[test]
    fn a_podium_credits_people_and_never_counts_them_as_a_risk() {
        let svg = podium(
            "foo/bar",
            &[author("ada", 990), author("bob", 8), author("tiny", 2)],
            1_000,
            &LIGHT,
        );
        assert!(svg.contains("https://github.com/ada"));
        assert!(svg.contains("990 commits, 99.0%"));
        // Under one percent there is no height to read.
        assert!(!svg.contains("bob") && !svg.contains("tiny"));
        for word in ["risk", "Risk", "factor", "only"] {
            assert!(!svg.contains(word), "{word}");
        }
    }

    #[test]
    fn a_file_row_links_to_the_file_and_escapes_its_name() {
        let svg = top_changed(
            "foo/bar",
            &[FileRow {
                path: "a/<x>&.rs".into(),
                count: 1,
            }],
            &LIGHT,
        );
        assert!(svg.contains("https://github.com/foo/bar/blob/HEAD/a/&lt;x&gt;&amp;.rs"));
        assert!(!svg.contains("<x>"));
    }

    #[test]
    fn a_tree_without_line_counts_is_ranked_by_files() {
        let svg = languages(
            "foo/bar",
            &[LanguageBar {
                language: "Go".into(),
                files: 12,
                lines_code: 0,
                lines_blank: 0,
                lines_comment: 0,
            }],
            &LIGHT,
        );
        assert!(svg.contains("files in 1 language"));
        assert!(svg.contains("Go: 12 files in current HEAD"));
        assert!(!svg.contains("lines"));
    }
}
