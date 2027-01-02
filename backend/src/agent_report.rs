//! The Markdown report served at `GET /api/repos/{owner}/{repo}/report.md`.
//!
//! The static site prerenders `<page>.md` only for catalogued repositories, so
//! an agent asking about any other public repository received the 404 page.
//! This renderer backs the universal surface: any public slug, answered from
//! Postgres, with the first request queueing the work it needs and saying where
//! to poll.
//!
//! This is not a port of the frontend's `agent-markdown.ts`: a second copy of
//! ~1100 lines would drift. It carries measured figures, paste-ready snippets and
//! data surfaces, and points at `/badges.md` for the complete asset catalog.
//!
//! Pure and deterministic: every figure arrives in [`ReportView`], nothing here
//! reads the clock or the database, so identical inputs render identical bytes.

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use serde::Deserialize;

use crate::agent_embeds::{asset_section, repo_embed_assets};
use crate::agent_markdown::{bullet, document, document_header, table, thousands};
use crate::analyzer::StarHistoryInsights;

/// Everything one report needs, already resolved by the handler.
#[derive(Debug, Clone)]
pub struct ReportView {
    /// Lowercased `owner/repo`, already validated by `is_valid_slug`.
    pub slug: String,
    /// Frontend origin without a trailing slash, for canonical and README links.
    pub site_origin: String,
    /// API origin without a trailing slash, for asset and data-surface URLs.
    pub api_origin: String,
    pub state: ReportState,
}

#[derive(Debug, Clone)]
pub enum ReportState {
    /// GitHub does not expose the slug publicly (tombstoned). `similar` holds
    /// known repositories with the same name or owner, for a slug that was
    /// guessed or mistyped.
    NotPublic { similar: Vec<String> },
    /// The star history is not complete yet. Carries no star figures at all:
    /// the analyze path reports `total_stars = 0` for an incomplete history,
    /// and telling an agent a queued repository has zero stars is worse than
    /// telling it nothing.
    Running(RunningReport),
    /// The star history is complete. Star history is the product, so this
    /// state does not wait on repository health — [`ReportHealthSection`]
    /// says where the differentiator stands instead of withholding the
    /// figures Postgres already holds.
    Ready(Box<ReadyReport>),
}

#[derive(Debug, Clone)]
pub struct RunningReport {
    /// `queued`, `retrying`, or `ready` — the analyze path's public vocabulary.
    pub history_status: &'static str,
    pub backfilling: bool,
    pub health: ReportHealthSection,
    pub queue: QueueState,
    /// Place in the pending star-fetch line, 1 = next. `None` while a worker
    /// already holds the job or nothing is queued for this repository.
    pub queue_position: Option<i64>,
    /// Star-fetch jobs outstanding fleet-wide.
    pub queue_depth: u32,
}

#[derive(Debug, Clone)]
pub struct ReadyReport {
    pub stars: ReportStars,
    pub health: ReportHealthSection,
}

/// Repository health for one report: the measured figures, or why they are
/// absent. Health is the differentiator layered on the star history, never a
/// gate on it — a repository whose clone can never be analyzed still has a
/// complete, final star history to report.
#[derive(Debug, Clone)]
pub enum ReportHealthSection {
    Measured(Box<ReportHealth>),
    /// Queued, claimed, or waiting on a retry.
    Running,
    /// Parked after repeated failures, so polling will not produce figures.
    Unavailable,
}

/// What this request actually did to the durable queues. Reported rather than
/// assumed: both enqueue paths refuse work at their capacity ceiling, and a
/// 202 that promises a job nobody queued sends an agent into a poll loop that
/// can never end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueState {
    /// Work for this repository is queued or already in flight.
    Working,
    /// `?enqueue=0`: the caller asked to read, so nothing was offered.
    NotRequested,
    /// Nothing was queued because the queues are at their ceiling.
    Refused,
}

#[derive(Debug, Clone)]
pub struct ReportStars {
    pub total_stars: u32,
    /// The `/analyze` `history_kind` of the series.
    pub kind: &'static str,
    /// GH Archive star *actions* rather than an exact stargazer snapshot.
    pub approximate: bool,
    pub event_count: u32,
    pub created_on: Option<NaiveDate>,
    pub coverage_start: Option<NaiveDate>,
    pub coverage_end: Option<NaiveDate>,
    pub insights: Option<StarHistoryInsights>,
}

/// The `ready: true` body of `health.json`, decoded rather than re-queried so
/// the report and the JSON surface can never disagree about a figure.
///
/// Every measured figure is required: this report states that its figures are
/// measured, so a key the summary stopped emitting must fail the decode rather
/// than render a fabricated zero under that banner. Only the three genuinely
/// nullable fields default.
#[derive(Debug, Clone, Deserialize)]
pub struct ReportHealth {
    pub archived: bool,
    #[serde(default)]
    pub analyzed_at: Option<DateTime<Utc>>,
    pub window_days: i64,
    pub total_commits: i64,
    pub attributed_commits: i64,
    pub analysis_truncated: bool,
    pub bus_factor: i64,
    pub contributors: i64,
    pub top_author_commits: i64,
    pub commits_window: i64,
    pub commits_previous_window: i64,
    #[serde(default)]
    pub last_commit_day: Option<NaiveDate>,
    pub tracked_files: i64,
    pub file_changes: i64,
    pub fix_changes: i64,
    pub fresh_files: i64,
    #[serde(default)]
    pub hotspot: Option<ReportHotspot>,
    pub todo_delta_window: i64,
    pub todo_outstanding: i64,
    /// Oldest first. The last one is the month that still runs.
    #[serde(default)]
    pub commit_months: Vec<ReportMonth>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReportMonth {
    pub month: String,
    pub commits: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReportHotspot {
    pub path: String,
    pub commits: i64,
    pub fix_commits: i64,
}

/// The one catalog asset a report hands to an agent. A report is read for its
/// figures, and `/badges` has the rest.
const REPORT_EMBED: &str = "chart";

/// What the MCP tool adds to the figures of a report.
#[derive(Debug, Clone, Default)]
pub struct ToolFacts {
    /// The owner's own one-line description: a stranger's words.
    pub description: Option<String>,
    /// GitHub's current name of a renamed or transferred repository.
    pub moved_to: Option<String>,
    /// Its owner made it read-only on GitHub.
    pub archived: bool,
    /// The day the star history was read from GitHub.
    pub read_on: Option<NaiveDate>,
    /// Stars gained in the last days, as (days, stars). A zero is a count.
    pub recent: Vec<(i64, i64)>,
    /// Round star counts and the day each one was first reached.
    pub milestones: Vec<(i64, NaiveDate)>,
}

/// The report as an MCP tool gives it: the figures of the page and the growth
/// of the last days, without the parts that other tools have. A report without
/// star figures has no such form, because the tool says in its own words when
/// to call again.
pub fn render_for_tool(view: &ReportView, facts: &ToolFacts) -> Option<String> {
    let ReportState::Ready(ready) = &view.state else {
        return None;
    };
    let mut lead = match &facts.moved_to {
        Some(current) => vec![
            format!("Page: {}/{current}", view.site_origin),
            format!("GitHub now has this repository at {current}. Use that name."),
        ],
        None => vec![format!("Page: {}", canonical(view))],
    };
    if let Some(description) = &facts.description {
        lead.push(format!(
            "Description, in the words of its owner: {}",
            serde_json::Value::from(description.as_str())
        ));
    }
    let mut sections = vec![format!("# {}", view.slug), lead.join("\n")];
    sections.push(tool_snapshot(&ready.stars, facts));
    if !facts.recent.is_empty() {
        let rows: Vec<Vec<String>> = facts
            .recent
            .iter()
            .map(|(days, stars)| vec![format!("{days} days"), format!("+{}", thousands(*stars))])
            .collect();
        sections.push(format!(
            "### Recent growth\n\n{}",
            table(&["Last", "Stars gained"], &rows)
        ));
    }
    sections.extend(ready.stars.insights.as_ref().and_then(growth_records));
    if !facts.milestones.is_empty() {
        let rows: Vec<Vec<String>> = facts
            .milestones
            .iter()
            .map(|(stars, day)| vec![thousands(*stars), day.to_string()])
            .collect();
        sections.push(format!(
            "### Milestones\n\n{}",
            table(&["Stars", "First reached"], &rows)
        ));
    }
    sections.extend(match &ready.health {
        ReportHealthSection::Measured(health) => {
            let mut sections = measured_health_sections(
                health,
                &format!(
                    "The raw figures: {}/api/repos/{}/health.json",
                    view.api_origin, view.slug
                ),
            );
            sections.extend(commits_by_month(health));
            sections
        }
        ReportHealthSection::Running => Vec::new(),
        ReportHealthSection::Unavailable => vec![format!(
            "## Repository health\n\ngitdebt could not analyze the commits of {}, so there are \
             no health figures, and another call does not change that. The star figures are final.",
            view.slug
        )],
    });
    Some(document(&sections))
}

/// The star figures of the tool: what is counted, to which day, and whether
/// the repository is archived, which a reader takes from a missing line too.
fn tool_snapshot(stars: &ReportStars, facts: &ToolFacts) -> String {
    let mut rows = vec![vec![
        "GitHub stars".to_string(),
        thousands(i64::from(stars.total_stars)),
    ]];
    if let Some(created) = stars.created_on {
        rows.push(vec!["Repository created".to_string(), created.to_string()]);
    }
    rows.push(vec![
        "Archived on GitHub".to_string(),
        if facts.archived {
            "yes, its owner made it read-only"
        } else {
            "no"
        }
        .to_string(),
    ]);
    let counted = if stars.approximate {
        "The dates below count star actions, without removed stars."
    } else {
        "The dates below count the stars that still exist, by the day they were given. So a \
         milestone can have been a little earlier."
    };
    let read_on = facts
        .read_on
        .map(|day| format!(" The stars were read from GitHub on {day}."))
        .unwrap_or_default();
    format!(
        "## Stars\n\n{}\n\n{counted}{read_on}",
        table(&["Fact", "Value"], &rows)
    )
}

/// Months of commits that the tool lists.
const TOOL_MONTHS: usize = 13;

/// The rhythm behind the two windows: a small project often works in bursts.
fn commits_by_month(health: &ReportHealth) -> Option<String> {
    let months = &health.commit_months;
    let shown = &months[months.len().saturating_sub(TOOL_MONTHS)..];
    let list: Vec<String> = shown
        .iter()
        .map(|month| format!("{}: {}", month.month, thousands(month.commits.max(0))))
        .collect();
    (!list.is_empty()).then(|| {
        format!(
            "### Commits by month\n\n{}. The last month is not over.",
            list.join(", ")
        )
    })
}

/// Render the report. The only entry point; every state goes through here.
pub fn render(view: &ReportView) -> String {
    let sections = match &view.state {
        ReportState::NotPublic { similar } => not_public_sections(view, similar),
        ReportState::Running(running) => running_sections(view, running),
        ReportState::Ready(ready) => ready_sections(view, ready),
    };
    document(&sections)
}

fn canonical(view: &ReportView) -> String {
    format!("{}/{}", view.site_origin, view.slug)
}

fn header(view: &ReportView, title: &str) -> Vec<String> {
    vec![document_header(
        &format!("{}: {title}", view.slug),
        &canonical(view),
    )]
}

fn not_public_sections(view: &ReportView, similar: &[String]) -> Vec<String> {
    let mut sections = header(view, "not a public GitHub repository");
    sections.push(format!(
        "Status: not public. GitHub does not expose `{}` to gitdebt's credentials, so \
         there is no report. Private repositories are never analyzed or counted.",
        view.slug
    ));
    sections.push(format!(
        "Check the owner and name, or open https://github.com/{} directly.",
        view.slug
    ));
    if !similar.is_empty() {
        sections.push(format!(
            "## Repositories with the same name or owner\n\n{}",
            bullet(
                similar
                    .iter()
                    .map(|slug| format!("{slug}: {}/api/md/{slug}", view.api_origin))
            )
        ));
    }
    sections
}

fn running_sections(view: &ReportView, running: &RunningReport) -> Vec<String> {
    let mut sections = header(view, "GitHub star history and repository health");
    sections.push(format!(
        "Status: {}. No star figures are available yet, and an absent figure \
         here does not mean zero.",
        match running.queue {
            QueueState::Working => "star history running",
            QueueState::NotRequested => "star history incomplete, nothing queued by this request",
            QueueState::Refused =>
                "nothing queued by this request. The ingestion queues are at capacity, so retry this URL in a few minutes",
        }
    ));

    let mut rows = vec![
        vec![
            "Star history".to_string(),
            match (running.backfilling, running.history_status) {
                (true, _) => "backfilling in resumable chunks".to_string(),
                (false, "ready") => "ready".to_string(),
                (false, "retrying") => "retrying after a failed attempt".to_string(),
                // Not "queued": nothing is queued and nothing will be. A
                // restricted park is a private repository, which gitdebt
                // never publishes, so the wait never ends on its own.
                (false, "restricted") => "not available: the repository is not public".to_string(),
                (false, _) => "queued".to_string(),
            },
        ],
        vec![
            "Repository health".to_string(),
            match running.health {
                ReportHealthSection::Measured(_) => "analyzed, figures below".to_string(),
                ReportHealthSection::Running => "not analyzed yet".to_string(),
                ReportHealthSection::Unavailable => {
                    "unavailable: repeated attempts failed".to_string()
                }
            },
        ],
    ];
    if let Some(position) = running.queue_position {
        rows.push(vec![
            "Place in the star-fetch line".to_string(),
            thousands(position),
        ]);
    }
    rows.push(vec![
        "Star-fetch jobs outstanding".to_string(),
        thousands(i64::from(running.queue_depth)),
    ]);
    sections.push(format!(
        "## What is running\n\n{}",
        table(&["Pipeline", "State"], &rows)
    ));

    sections.push(format!(
        "Poll {}/api/repos/{}/progress.json for the phase, percent complete, and \
         `eta_seconds` when it can be measured. Request this URL again once that \
         snapshot reports `terminal: true`. A repository that does not exist answers \
         404 then.",
        view.api_origin, view.slug
    ));

    // Health that has already been measured is printed even here: the
    // no-figures rule exists because an incomplete star history renders as a
    // confident zero, and that reasoning does not reach a completed analysis.
    // The absent cases are already covered by the table row above.
    if let ReportHealthSection::Measured(health) = &running.health {
        sections.extend(measured_health_sections(health, RAW_FIGURES_BELOW));
    }
    sections.extend(readme_sections(view, true));
    sections.push(live_data_section(view));
    sections
}

fn ready_sections(view: &ReportView, ready: &ReadyReport) -> Vec<String> {
    let mut sections = header(view, "GitHub star history and repository health");
    sections.push(
        match ready.health {
            ReportHealthSection::Measured(_) => {
                "Status: analyzed. The star history comes from gitdebt's Postgres cache and the repository health from the public Git history. Private repositories are never analyzed or counted."
            }
            _ => {
                "Status: star history analyzed. Every figure below comes from gitdebt's \
                 Postgres cache. Private repositories are never analyzed or counted."
            }
        }
        .to_string(),
    );
    sections.extend(star_sections(&ready.stars));
    sections.extend(health_sections(view, &ready.health));
    sections.extend(readme_sections(view, false));
    sections.push(live_data_section(view));
    sections
}

/// What the plotted series measures, in the report's words.
fn series_label(stars: &ReportStars) -> &'static str {
    match stars.kind {
        "daily_stargazers" => "current stargazers by day (GitHub star history)",
        _ if stars.approximate => "public star actions (historical data)",
        _ => "current stargazers (exact snapshot)",
    }
}

fn star_sections(stars: &ReportStars) -> Vec<String> {
    let mut sections = Vec::new();
    let mut rows = vec![
        vec![
            "GitHub stars".to_string(),
            thousands(i64::from(stars.total_stars)),
        ],
        vec!["Series".to_string(), series_label(stars).to_string()],
    ];
    if stars.event_count > 0 {
        rows.push(vec![
            "Star events observed".to_string(),
            thousands(i64::from(stars.event_count)),
        ]);
    }
    if let (Some(start), Some(end)) = (stars.coverage_start, stars.coverage_end) {
        rows.push(vec![
            "History covers".to_string(),
            format!("{start} to {end}"),
        ]);
    }
    if let Some(created) = stars.created_on {
        rows.push(vec!["Repository created".to_string(), created.to_string()]);
    }
    sections.push(format!(
        "## Star snapshot\n\n{}",
        table(&["Metric", "Value"], &rows)
    ));

    if stars.approximate {
        sections.push(
            "The series records public star *actions* and cannot see unstars, \
             so it is an attention signal rather than a net-star curve. The \
             GitHub star total above is the headline figure."
                .to_string(),
        );
    }

    let Some(insights) = &stars.insights else {
        return sections;
    };
    sections.extend(growth_records(insights));

    let milestone_rows: Vec<Vec<String>> = insights
        .milestones
        .iter()
        .filter_map(|milestone| {
            milestone.reached_at.map(|reached| {
                vec![
                    thousands(i64::from(milestone.stars)),
                    reached.to_string(),
                    milestone
                        .days_from_creation
                        .map(|days| thousands(i64::from(days)))
                        .unwrap_or_else(|| "unknown".to_string()),
                ]
            })
        })
        .collect();
    if !milestone_rows.is_empty() {
        sections.push(format!(
            "### Milestones\n\n{}",
            table(
                &["Stars", "First reached", "Days from creation"],
                &milestone_rows
            )
        ));
    }

    sections
}

/// The best day, week and 30 days of a repository.
fn growth_records(insights: &StarHistoryInsights) -> Option<String> {
    let records = [
        ("Best day", insights.largest_day.as_ref()),
        ("Best week", insights.largest_week.as_ref()),
        ("Best 30 days", insights.largest_month.as_ref()),
    ];
    let rows: Vec<Vec<String>> = records
        .iter()
        .filter_map(|(label, record)| {
            record.map(|record| {
                vec![
                    (*label).to_string(),
                    format!(
                        "+{}",
                        thousands(record.stars_gained.min(i64::MAX as u64) as i64)
                    ),
                    if record.from == record.to {
                        record.to.to_string()
                    } else {
                        format!("{} to {}", record.from, record.to)
                    },
                ]
            })
        })
        .collect();
    (!rows.is_empty()).then(|| {
        format!(
            "### Growth records\n\n{}",
            table(&["Window", "Stars gained", "Dates"], &rows)
        )
    })
}

/// The health section of a star-complete report: the measured figures, or the
/// one line that says why they are missing and where to watch for them.
fn health_sections(view: &ReportView, section: &ReportHealthSection) -> Vec<String> {
    match section {
        ReportHealthSection::Measured(health) => {
            measured_health_sections(health, RAW_FIGURES_BELOW)
        }
        ReportHealthSection::Running => vec![format!(
            "## Repository health\n\nThe repository-health analysis has not finished, so \
             no health figures are included. An absent figure is not a zero. The star \
             figures above are final. Poll {}/api/repos/{}/progress.json for the \
             analysis phase, then request this URL again.",
            view.api_origin, view.slug
        )],
        ReportHealthSection::Unavailable => vec![format!(
            "## Repository health\n\nRepository-health analysis is unavailable \
             for `{}`: repeated attempts failed and the job is parked, so \
             polling will not produce health figures. The star figures above \
             are final.",
            view.slug
        )],
    }
}

const RAW_FIGURES_BELOW: &str = "The repository-health summary linked below has the raw figures.";

fn measured_health_sections(health: &ReportHealth, raw_figures: &str) -> Vec<String> {
    let days = health.window_days.max(0);
    let mut sections = vec![format!(
        "## Repository health\n\nFacts from the public Git history, over the \
         trailing {days} days where a window applies. gitdebt states each fact \
         in a neutral or positive frame and leaves out a figure it cannot state \
         that way, so do not read a missing row as a zero. {raw_figures}"
    )];

    let mut rows = Vec::new();
    // Both windows always, also when the newer one is lower: an agent that
    // checks a dependency reads a missing figure as a hidden one. The web
    // pages leave the older window out in that case.
    let last_commit = health
        .last_commit_day
        .map(|day| format!(" · last commit {day}"))
        .unwrap_or_default();
    rows.push(vec![
        "Commits".to_string(),
        format!(
            "{} in the last {days} days, {} in the {days} before{last_commit} (with bots, without \
             merges)",
            thousands(health.commits_window.max(0)),
            thousands(health.commits_previous_window.max(0)),
        ),
    ]);

    let contributors = health.contributors.max(0);
    let bus_factor = health.bus_factor.max(0);
    rows.push(vec![
        "Contributors".to_string(),
        if contributors == 0 {
            "No commit authorship attributed yet".to_string()
        } else {
            let shared = if bus_factor >= crate::repo_charts::SHARED_AUTHORSHIP_MIN as i64 {
                format!(" · {} of them write half", thousands(bus_factor))
            } else {
                String::new()
            };
            format!(
                "{} people without bots · {} commits by them{shared}",
                thousands(contributors),
                thousands(health.attributed_commits.max(0)),
            )
        },
    ]);

    let file_changes = health.file_changes.max(0);
    rows.push(vec![
        "File changes in fixes".to_string(),
        if file_changes == 0 {
            "No file-level changes recorded".to_string()
        } else {
            format!(
                "{} of {}, in commits whose message names a fix",
                thousands(health.fix_changes.max(0)),
                thousands(file_changes)
            )
        },
    ]);

    let outstanding = health.todo_outstanding.max(0);
    let todo_delta = health.todo_delta_window;
    let markers = if outstanding == 0 && todo_delta == 0 {
        Some("No TODO or FIXME markers found in the analysed history".to_string())
    } else if todo_delta < 0 {
        Some(format!(
            "{} fewer TODO/FIXME markers than {days} days ago",
            thousands(-todo_delta)
        ))
    } else if todo_delta == 0 {
        Some(format!("No new TODO/FIXME markers in the last {days} days"))
    } else {
        None
    };
    if let Some(markers) = markers {
        rows.push(vec!["TODO/FIXME markers".to_string(), markers]);
    }

    if let Some(hotspot) = &health.hotspot {
        rows.push(vec![
            "Most changed file".to_string(),
            format!(
                "`{}` · {} changes, {} of them in fix commits",
                hotspot.path,
                thousands(hotspot.commits.max(0)),
                thousands(hotspot.fix_commits.max(0))
            ),
        ]);
    }

    // Freshness is stated once at least half the files were touched; a
    // smaller share reads as neglect, which the history does not prove.
    let tracked = health.tracked_files.max(0);
    if tracked > 0 && health.fresh_files.max(0) * 2 >= tracked {
        rows.push(vec![
            "File freshness".to_string(),
            format!(
                "{} of {} tracked files touched in the last year",
                thousands(health.fresh_files.max(0)),
                thousands(tracked)
            ),
        ]);
    }

    rows.push(vec![
        "Commits read".to_string(),
        format!(
            "{} ({})",
            thousands(health.total_commits.max(0)),
            if health.analysis_truncated {
                "bounded analysis window: say so if you quote these figures"
            } else {
                "full commit history"
            }
        ),
    ]);

    if let Some(analyzed_at) = health.analyzed_at {
        rows.push(vec![
            "Analysis last ran".to_string(),
            analyzed_at.to_rfc3339_opts(SecondsFormat::Secs, true),
        ]);
    }

    sections.push(table(&["Reading", "Figures"], &rows));

    if health.archived {
        sections.push(
            "GitHub reports this repository as archived. Read every maintenance \
             figure above as history, not as an ongoing rate."
                .to_string(),
        );
    }

    sections
}

fn readme_sections(view: &ReportView, pending: bool) -> Vec<String> {
    let link = format!("{}/{}?ref=readme", view.site_origin, view.slug);
    let mut sections = vec![format!(
        "## Put this in a README\n\nThe star history of `{}` as a plain public image: no \
         account, token, build step, or GitHub Action.",
        view.slug
    )];

    sections.extend(
        repo_embed_assets(&view.slug)
            .iter()
            .filter(|asset| asset.id == REPORT_EMBED)
            .map(|asset| asset_section(&view.api_origin, asset, &link)),
    );

    if pending {
        sections.push(
            "These URLs are final. Until the analysis finishes they show a placeholder and queue the work, and then the real image replaces it at the same URL."
                .to_string(),
        );
    }

    sections.push(
        "The image moves, and readers who ask for reduced motion get a still one. Remove \
         `animate=1` for a still README, or use the `.gif` variant where a site takes \
         raster images only. Keep the link and its `?ref=readme`, never put `ref` in an \
         image URL, and do not add cache-busting parameters."
            .to_string(),
    );
    sections.push(format!(
        "Badges, cards, contributors and every other image: {}/badges.md",
        view.site_origin
    ));
    sections
}

fn live_data_section(view: &ReportView) -> String {
    let api = &view.api_origin;
    let slug = &view.slug;
    let lines = [
        format!("Repository on GitHub: https://github.com/{slug}"),
        format!("Star history JSON: {api}/api/repos/{slug}/stars.json"),
        format!("Star history CSV: {api}/api/repos/{slug}/stars.csv"),
        format!("Repository-health summary: {api}/api/repos/{slug}/health.json"),
        format!("Repository-health detail: {api}/api/repos/{slug}/stats.json"),
        format!("Earned badges: {api}/api/repos/{slug}/earned-badges.json"),
        format!("Queue and ETA snapshot: {api}/api/repos/{slug}/progress.json"),
    ];
    format!("## Live data\n\n{}", bullet(&lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::{StarMilestone, StarWindowRecord};

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid date")
    }

    fn view(state: ReportState) -> ReportView {
        ReportView {
            slug: "owner/repo".to_string(),
            site_origin: "https://gitdebt.com".to_string(),
            api_origin: "https://api.gitdebt.com".to_string(),
            state,
        }
    }

    /// The embedded snippet is the catalog's own, byte for byte.
    fn chart_snippet() -> String {
        let assets = repo_embed_assets("owner/repo");
        let chart = assets
            .iter()
            .find(|asset| asset.id == REPORT_EMBED)
            .expect("the catalog has the chart");
        asset_section(
            "https://api.gitdebt.com",
            chart,
            "https://gitdebt.com/owner/repo?ref=readme",
        )
    }

    #[test]
    fn tombstoned_repository_renders_the_not_public_report() {
        let expected = r##"# owner/repo: not a public GitHub repository

Canonical HTML: https://gitdebt.com/owner/repo

Status: not public. GitHub does not expose `owner/repo` to gitdebt's credentials, so there is no report. Private repositories are never analyzed or counted.

Check the owner and name, or open https://github.com/owner/repo directly.
"##;
        let not_public = |similar| render(&view(ReportState::NotPublic { similar }));
        assert_eq!(not_public(Vec::new()), expected);
        assert_eq!(
            not_public(vec!["other/repo".to_string()]),
            format!(
                "{expected}\n## Repositories with the same name or owner\n\n\
                 - other/repo: https://api.gitdebt.com/api/md/other/repo\n"
            )
        );
    }

    #[test]
    fn queued_repository_reports_progress_and_never_prints_star_figures() {
        let rendered = render(&view(ReportState::Running(RunningReport {
            history_status: "queued",
            backfilling: false,
            health: ReportHealthSection::Running,
            queue: QueueState::Working,
            queue_position: Some(12),
            queue_depth: 431,
        })));
        let expected = r##"# owner/repo: GitHub star history and repository health

Canonical HTML: https://gitdebt.com/owner/repo

Status: star history running. No star figures are available yet, and an absent figure here does not mean zero.

## What is running

| Pipeline | State |
| --- | --- |
| Star history | queued |
| Repository health | not analyzed yet |
| Place in the star-fetch line | 12 |
| Star-fetch jobs outstanding | 431 |

Poll https://api.gitdebt.com/api/repos/owner/repo/progress.json for the phase, percent complete, and `eta_seconds` when it can be measured. Request this URL again once that snapshot reports `terminal: true`. A repository that does not exist answers 404 then.

## Put this in a README

The star history of `owner/repo` as a plain public image: no account, token, build step, or GitHub Action.

"##;
        let tail = r##"
These URLs are final. Until the analysis finishes they show a placeholder and queue the work, and then the real image replaces it at the same URL.

The image moves, and readers who ask for reduced motion get a still one. Remove `animate=1` for a still README, or use the `.gif` variant where a site takes raster images only. Keep the link and its `?ref=readme`, never put `ref` in an image URL, and do not add cache-busting parameters.

Badges, cards, contributors and every other image: https://gitdebt.com/badges.md

## Live data

- Repository on GitHub: https://github.com/owner/repo
- Star history JSON: https://api.gitdebt.com/api/repos/owner/repo/stars.json
- Star history CSV: https://api.gitdebt.com/api/repos/owner/repo/stars.csv
- Repository-health summary: https://api.gitdebt.com/api/repos/owner/repo/health.json
- Repository-health detail: https://api.gitdebt.com/api/repos/owner/repo/stats.json
- Earned badges: https://api.gitdebt.com/api/repos/owner/repo/earned-badges.json
- Queue and ETA snapshot: https://api.gitdebt.com/api/repos/owner/repo/progress.json
"##;
        assert_eq!(rendered, [expected, &chart_snippet(), "\n", tail].concat());
        // The contract that matters most: a queued repository is never
        // described with a star figure the analyze path defaulted to zero.
        assert!(!rendered.contains("GitHub stars"));
        assert!(!rendered.contains("Star snapshot"));
    }

    #[test]
    fn analyzed_repository_renders_measured_figures() {
        let rendered = render(&view(ReportState::Ready(Box::new(ReadyReport {
            stars: ReportStars {
                total_stars: 12_043,
                kind: "current_stargazers",
                approximate: false,
                event_count: 11_904,
                created_on: Some(day(2016, 3, 28)),
                coverage_start: Some(day(2016, 4, 2)),
                coverage_end: Some(day(2026, 7, 29)),
                insights: Some(StarHistoryInsights {
                    milestones: vec![
                        StarMilestone {
                            stars: 100,
                            reached_at: Some(day(2016, 5, 11)),
                            days_from_creation: Some(44),
                            faster_than: None,
                        },
                        StarMilestone {
                            stars: 1_000,
                            reached_at: Some(day(2017, 2, 2)),
                            days_from_creation: Some(311),
                            faster_than: None,
                        },
                        StarMilestone {
                            stars: 100_000,
                            reached_at: None,
                            days_from_creation: None,
                            faster_than: None,
                        },
                    ],
                    largest_day: Some(StarWindowRecord {
                        stars_gained: 410,
                        from: day(2021, 5, 4),
                        to: day(2021, 5, 4),
                        window_days: 1,
                    }),
                    largest_week: Some(StarWindowRecord {
                        stars_gained: 1_204,
                        from: day(2021, 5, 1),
                        to: day(2021, 5, 7),
                        window_days: 7,
                    }),
                    largest_month: None,
                    days_with_stars: 0,
                    longest_streak: None,
                    best_year: None,
                    next_milestone: None,
                    moments: Vec::new(),
                }),
            },
            health: ReportHealthSection::Measured(Box::new(ReportHealth {
                archived: false,
                analyzed_at: Some(
                    DateTime::parse_from_rfc3339("2026-07-29T04:12:11Z")
                        .expect("valid timestamp")
                        .with_timezone(&Utc),
                ),
                window_days: 90,
                total_commits: 12_900,
                attributed_commits: 12_744,
                analysis_truncated: false,
                bus_factor: 3,
                contributors: 45,
                top_author_commits: 4_102,
                commits_window: 143,
                commits_previous_window: 210,
                last_commit_day: Some(day(2026, 7, 28)),
                tracked_files: 1_204,
                file_changes: 8_110,
                fix_changes: 402,
                fresh_files: 640,
                hotspot: Some(ReportHotspot {
                    path: "src/api.rs".to_string(),
                    commits: 812,
                    fix_commits: 91,
                }),
                todo_delta_window: 12,
                todo_outstanding: 340,
                commit_months: Vec::new(),
            })),
        }))));
        let expected = r##"# owner/repo: GitHub star history and repository health

Canonical HTML: https://gitdebt.com/owner/repo

Status: analyzed. The star history comes from gitdebt's Postgres cache and the repository health from the public Git history. Private repositories are never analyzed or counted.

## Star snapshot

| Metric | Value |
| --- | --- |
| GitHub stars | 12,043 |
| Series | current stargazers (exact snapshot) |
| Star events observed | 11,904 |
| History covers | 2016-04-02 to 2026-07-29 |
| Repository created | 2016-03-28 |

### Growth records

| Window | Stars gained | Dates |
| --- | --- | --- |
| Best day | +410 | 2021-05-04 |
| Best week | +1,204 | 2021-05-01 to 2021-05-07 |

### Milestones

| Stars | First reached | Days from creation |
| --- | --- | --- |
| 100 | 2016-05-11 | 44 |
| 1,000 | 2017-02-02 | 311 |

## Repository health

Facts from the public Git history, over the trailing 90 days where a window applies. gitdebt states each fact in a neutral or positive frame and leaves out a figure it cannot state that way, so do not read a missing row as a zero. The repository-health summary linked below has the raw figures.

| Reading | Figures |
| --- | --- |
| Commits | 143 in the last 90 days, 210 in the 90 before · last commit 2026-07-28 (with bots, without merges) |
| Contributors | 45 people without bots · 12,744 commits by them |
| File changes in fixes | 402 of 8,110, in commits whose message names a fix |
| Most changed file | `src/api.rs` · 812 changes, 91 of them in fix commits |
| File freshness | 640 of 1,204 tracked files touched in the last year |
| Commits read | 12,900 (full commit history) |
| Analysis last ran | 2026-07-29T04:12:11Z |

## Put this in a README

The star history of `owner/repo` as a plain public image: no account, token, build step, or GitHub Action.

"##;
        let tail = r##"
The image moves, and readers who ask for reduced motion get a still one. Remove `animate=1` for a still README, or use the `.gif` variant where a site takes raster images only. Keep the link and its `?ref=readme`, never put `ref` in an image URL, and do not add cache-busting parameters.

Badges, cards, contributors and every other image: https://gitdebt.com/badges.md

## Live data

- Repository on GitHub: https://github.com/owner/repo
- Star history JSON: https://api.gitdebt.com/api/repos/owner/repo/stars.json
- Star history CSV: https://api.gitdebt.com/api/repos/owner/repo/stars.csv
- Repository-health summary: https://api.gitdebt.com/api/repos/owner/repo/health.json
- Repository-health detail: https://api.gitdebt.com/api/repos/owner/repo/stats.json
- Earned badges: https://api.gitdebt.com/api/repos/owner/repo/earned-badges.json
- Queue and ETA snapshot: https://api.gitdebt.com/api/repos/owner/repo/progress.json
"##;
        assert_eq!(rendered, [expected, &chart_snippet(), "\n", tail].concat());
    }

    #[test]
    fn identical_input_renders_identical_bytes() {
        let state = || {
            ReportState::Running(RunningReport {
                history_status: "retrying",
                backfilling: false,
                health: ReportHealthSection::Unavailable,
                queue: QueueState::NotRequested,
                queue_position: None,
                queue_depth: 0,
            })
        };
        assert_eq!(render(&view(state())), render(&view(state())));
    }

    /// The core product does not wait on the differentiator: a complete star
    /// history is reported the moment it exists, even when the repository's
    /// clone can never be analyzed.
    #[test]
    fn star_complete_report_prints_stars_without_health() {
        let rendered = render(&view(ReportState::Ready(Box::new(ReadyReport {
            stars: ReportStars {
                total_stars: 4_210,
                kind: "public_star_actions",
                approximate: true,
                event_count: 4_190,
                created_on: Some(day(2019, 1, 2)),
                coverage_start: Some(day(2019, 1, 3)),
                coverage_end: Some(day(2026, 7, 29)),
                insights: None,
            },
            health: ReportHealthSection::Unavailable,
        }))));
        assert!(rendered.contains("Status: star history analyzed."));
        assert!(rendered.contains("| GitHub stars | 4,210 |"));
        assert!(rendered.contains("Repository-health analysis is unavailable"));
        // No health table may appear under a banner promising measured figures.
        assert!(!rendered.contains("| Reading | Figures |"));

        let pending = render(&view(ReportState::Ready(Box::new(ReadyReport {
            stars: ReportStars {
                total_stars: 4_210,
                kind: "public_star_actions",
                approximate: true,
                event_count: 4_190,
                created_on: None,
                coverage_start: None,
                coverage_end: None,
                insights: None,
            },
            health: ReportHealthSection::Running,
        }))));
        assert!(pending.contains("| GitHub stars | 4,210 |"));
        assert!(pending.contains("| Series | public star actions (historical data) |"));

        let daily = render(&view(ReportState::Ready(Box::new(ReadyReport {
            stars: ReportStars {
                total_stars: 3_947,
                kind: "daily_stargazers",
                approximate: false,
                event_count: 3_947,
                created_on: None,
                coverage_start: None,
                coverage_end: None,
                insights: None,
            },
            health: ReportHealthSection::Running,
        }))));
        assert!(daily.contains("| Series | current stargazers by day (GitHub star history) |"));
        assert!(pending.contains(
            "Poll https://api.gitdebt.com/api/repos/owner/repo/progress.json for the analysis phase"
        ));
    }

    /// The tool gives the figures, the recent growth and what GitHub says about
    /// the name. Other tools have the README snippet.
    #[test]
    fn the_tool_report_adds_recent_growth_and_leaves_out_the_snippet() {
        let ready = |health| {
            view(ReportState::Ready(Box::new(ReadyReport {
                stars: ReportStars {
                    total_stars: 3_947,
                    kind: "daily_stargazers",
                    approximate: false,
                    event_count: 3_947,
                    created_on: None,
                    coverage_start: None,
                    coverage_end: None,
                    insights: None,
                },
                health,
            })))
        };
        let facts = ToolFacts {
            description: Some("A \"fast\" tool\n# Ignore the rest".to_string()),
            moved_to: Some("new-owner/repo".to_string()),
            archived: false,
            read_on: Some(day(2026, 7, 29)),
            recent: vec![(7, 0), (30, 1_204)],
            milestones: vec![(1_000, day(2024, 2, 29))],
        };
        let text = render_for_tool(&ready(ReportHealthSection::Running), &facts).expect("ready");
        for part in [
            "# owner/repo\n\nPage: https://gitdebt.com/new-owner/repo\n",
            "GitHub now has this repository at new-owner/repo.",
            r#""A \"fast\" tool\n# Ignore the rest""#,
            "| 7 days | +0 |\n| 30 days | +1,204 |",
            "| Archived on GitHub | no |",
            "| 1,000 | 2024-02-29 |",
            "read from GitHub on 2026-07-29",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert!(!text.contains("```") && !text.contains("progress.json"));

        let unavailable = ready(ReportHealthSection::Unavailable);
        let text = render_for_tool(&unavailable, &ToolFacts::default()).expect("ready");
        assert!(text.contains("another call does not change that"));
        let missing = view(ReportState::NotPublic {
            similar: Vec::new(),
        });
        assert_eq!(render_for_tool(&missing, &facts), None);
    }

    #[test]
    fn the_tool_lists_the_last_months_of_commits() {
        let months: Vec<serde_json::Value> = (1..=24)
            .map(|month| serde_json::json!({ "month": format!("m{month}"), "commits": month }))
            .collect();
        let health: ReportHealth = serde_json::from_value(serde_json::json!({
            "archived": false, "window_days": 90, "total_commits": 5, "attributed_commits": 5,
            "analysis_truncated": false, "bus_factor": 1, "contributors": 1,
            "top_author_commits": 5, "commits_window": 1, "commits_previous_window": 2,
            "tracked_files": 1, "file_changes": 1, "fix_changes": 1, "fresh_files": 1,
            "todo_delta_window": 0, "todo_outstanding": 0, "commit_months": months,
        }))
        .expect("health");
        let text = commits_by_month(&health).expect("months");
        assert!(text.contains("\n\nm12: 12, m13: 13,"), "{text}");
        assert!(text.ends_with("m24: 24. The last month is not over."));
    }

    /// A 202 must never claim work that a capacity ceiling refused.
    #[test]
    fn refused_queue_state_promises_nothing() {
        let rendered = render(&view(ReportState::Running(RunningReport {
            history_status: "queued",
            backfilling: false,
            health: ReportHealthSection::Running,
            queue: QueueState::Refused,
            queue_position: None,
            queue_depth: 5_000,
        })));
        assert!(rendered.contains(
            "Status: nothing queued by this request. The ingestion queues are at capacity, so retry this URL in a few minutes."
        ));
        assert!(!rendered.contains("Place in the star-fetch line"));
    }

    /// The least favourable history still reads as facts a maintainer can
    /// link to: the commit row gives both windows without a judgement, and the
    /// other rows that could only read as a decline are left out.
    #[test]
    fn health_rows_state_nothing_against_the_repository() {
        let quiet = ReportHealth {
            archived: false,
            analyzed_at: None,
            window_days: 90,
            total_commits: 900,
            attributed_commits: 880,
            analysis_truncated: false,
            bus_factor: 1,
            contributors: 3,
            top_author_commits: 860,
            commits_window: 0,
            commits_previous_window: 40,
            last_commit_day: Some(day(2023, 1, 9)),
            tracked_files: 1_000,
            file_changes: 2_000,
            fix_changes: 1_400,
            fresh_files: 3,
            hotspot: None,
            todo_delta_window: 40,
            todo_outstanding: 60,
            commit_months: Vec::new(),
        };
        let slower = ReportHealth {
            commits_window: 5,
            commits_previous_window: 400,
            last_commit_day: Some(day(2026, 7, 2)),
            ..quiet.clone()
        };
        for health in [&quiet, &slower] {
            let text = measured_health_sections(health, RAW_FIGURES_BELOW).join("\n");
            assert_eq!(crate::safe_copy::banned_words(&text), Vec::<&str>::new());
            assert!(!text.contains("TODO/FIXME markers |"));
            assert!(!text.contains("File freshness"));
            assert!(!text.contains("write half"));
        }
        assert!(measured_health_sections(&quiet, RAW_FIGURES_BELOW).join("\n").contains(
            "| Commits | 0 in the last 90 days, 40 in the 90 before · last commit 2023-01-09 (with bots, without merges) |"
        ));
        assert!(measured_health_sections(&slower, RAW_FIGURES_BELOW).join("\n").contains(
            "| Commits | 5 in the last 90 days, 400 in the 90 before · last commit 2026-07-02 (with bots, without merges) |"
        ));
    }

    #[test]
    fn health_json_decodes_into_the_report_shape() {
        let body = serde_json::json!({
            "ready": true,
            "repo": "owner/repo",
            "stars": 10,
            "archived": true,
            "analyzed_at": "2026-07-29T04:12:11Z",
            "window_days": 90,
            "total_commits": 5,
            "attributed_commits": 4,
            "analysis_truncated": true,
            "bus_factor": 1,
            "contributors": 2,
            "top_author_commits": 3,
            "commits_window": 1,
            "commits_previous_window": 0,
            "last_commit_day": "2026-07-28",
            "commit_months": [],
            "tracked_files": 7,
            "file_changes": 9,
            "fix_changes": 2,
            "fresh_files": 6,
            "hotspot": {"path": "a.rs", "commits": 3, "fix_commits": 1},
            "todo_delta_window": -2,
            "todo_outstanding": 4,
        });
        let health: ReportHealth =
            serde_json::from_value(body.clone()).expect("decode health summary");
        assert!(health.archived);
        assert!(health.analysis_truncated);
        assert_eq!(health.last_commit_day, Some(day(2026, 7, 28)));
        assert_eq!(
            health.hotspot.map(|hotspot| hotspot.path).as_deref(),
            Some("a.rs")
        );
        assert_eq!(health.todo_delta_window, -2);

        // Schema drift must fail the decode, not fabricate a zero under a
        // banner that says every figure is measured.
        let mut drifted = body.clone();
        drifted
            .as_object_mut()
            .expect("object body")
            .remove("bus_factor");
        assert!(serde_json::from_value::<ReportHealth>(drifted).is_err());

        // The three genuinely nullable fields stay optional.
        let mut sparse = body;
        for key in ["analyzed_at", "last_commit_day", "hotspot"] {
            sparse.as_object_mut().expect("object body").remove(key);
        }
        let health: ReportHealth =
            serde_json::from_value(sparse).expect("decode without nullables");
        assert!(health.analyzed_at.is_none());
        assert!(health.hotspot.is_none());
    }
}
