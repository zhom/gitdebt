//! What each tool answers: Markdown for a model that has to tell a person.
//!
//! An answer carries its figures with their unit and date, the gitdebt page
//! that shows the same, and how an argument was read when that was not plain.

use axum::http::StatusCode;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;

use super::subject::{self, End, Repository};
use super::{Answer, MAX_BOARD_ROWS, MAX_COMPARED, MAX_PROFILE_ROWS, MAX_ROWS, Refusal};
use crate::agent_embeds::{
    EmbedAsset, EmbedGroup, asset_section, asset_url, profile_embed_assets, readme_link,
    repo_embed_assets,
};
use crate::agent_markdown::{bullet, document, fence, table, thousands};
use crate::agent_report::ReportHealth;
use crate::api::{self, ApiState};
use crate::export::{self, DayStat, Interval};
use crate::first_read::{Client, DATA_WAIT, FirstRead};
use crate::github_rank;
use crate::leaderboard_api::{self, LeaderboardQuery};
use crate::repo_endpoints::{FirstAnalysis, contributor_logins, first_analysis, load_repo_health};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OneRepository {
    pub(super) repository: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StarHistoryArguments {
    repository: String,
    interval: Option<Interval>,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CompareArguments {
    repositories: Vec<String>,
    date: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProfileArguments {
    login: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LeaderboardArguments {
    rank_by: Option<RankBy>,
    days: Option<i64>,
    language: Option<String>,
    owner: Option<String>,
    created_within_days: Option<i64>,
    limit: Option<i64>,
    page: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RankBy {
    Stars,
    StarsGained,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReadmeImagesArguments {
    repository: Option<String>,
    login: Option<String>,
    image: Option<String>,
}

/// The answer, after the sentence that says how the argument was read.
fn read_as(repository: &Repository, text: &str) -> String {
    match &repository.read_as {
        Some(sentence) => format!("{sentence}\n\n{text}"),
        None => text.to_string(),
    }
}

fn reading(slug: &str, seconds: u64) -> String {
    format!(
        "# {slug}\n\ngitdebt is reading the star history of {slug} from GitHub for the first \
         time. There are no figures yet, and that is not a zero. Call this tool again in \
         {seconds} seconds.\n"
    )
}

// One repository

pub(super) async fn report(state: &ApiState, client: &Client, asked: OneRepository) -> Answer {
    let repository = subject::repository(state, &asked.repository).await?;
    let Repository { owner, repo, .. } = &repository;
    let (status, text, retry_after) = api::tool_report(state, client, owner, repo)
        .await
        .map_err(|error| Refusal::from_api(&error))?;
    let text = match status {
        StatusCode::OK => text,
        StatusCode::NOT_FOUND => return Err(subject::not_public(state, owner, repo).await),
        _ => reading(&repository.slug(), retry_after.unwrap_or(30)),
    };
    let waits = retry_after.filter(|_| status == StatusCode::OK);
    let text = match waits {
        Some(seconds) => format!(
            "{text}\n## Repository health\n\ngitdebt is analyzing the commits for the first time. \
             Call this tool again in {seconds} seconds for the commits, the contributors and the \
             last commit. The star figures are final.\n"
        ),
        None => text,
    };
    Ok(read_as(&repository, &text))
}

/// Spans up to this many days are listed by day when nobody chose a step.
const DAILY_SPAN: i64 = 62;

pub(super) async fn star_history(
    state: &ApiState,
    client: &Client,
    asked: StarHistoryArguments,
) -> Answer {
    let from = subject::day(asked.from.as_deref(), End::First)?;
    let to = subject::day(asked.to.as_deref(), End::Last)?;
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(Refusal::invalid(format!(
            "`from` ({from}) is after `to` ({to}). Exchange them."
        )));
    }
    let repository = subject::repository(state, &asked.repository).await?;
    let Repository { owner, repo, .. } = &repository;
    let slug = repository.slug();
    match state
        .first_reads
        .ensure(&slug, client, DATA_WAIT)
        .await
        .map_err(|error| Refusal::from_api(&error.into()))?
    {
        FirstRead::Ready => {}
        FirstRead::NotPublic => return Err(subject::not_public(state, owner, repo).await),
        FirstRead::Later { retry_after } => {
            return Ok(read_as(&repository, &reading(&slug, retry_after)));
        }
    }
    let export = api::build_star_export(state, owner, repo, &export::RangeSpec::default())
        .await
        .map_err(|error| Refusal::from_api(&error))?;
    let summary = state
        .analyzer
        .cache
        .get_repo_summary(&slug)
        .await
        .map_err(|error| Refusal::from_api(&error.into()))?;
    let day_of = |at: Option<chrono::DateTime<Utc>>| at.map(|at| at.date_naive());
    let series = Series {
        slug: &slug,
        days: &export.series,
        stars_now: i64::try_from(export.total_stars).unwrap_or(i64::MAX),
        read_on: day_of(summary.as_ref().and_then(|row| row.stargazers_fetched_at))
            .or(export.series.last().map(|day| day.date))
            .unwrap_or_else(|| Utc::now().date_naive()),
        created_on: day_of(summary.as_ref().and_then(|row| row.created_at)),
        moved_to: summary.and_then(|row| row.moved_to),
        approximate: export.approximate,
    };
    let text = series.text(
        asked.interval,
        from,
        to,
        &state.frontend_origin,
        api_origin(state)?,
    )?;
    Ok(read_as(&repository, &text))
}

fn api_origin(state: &ApiState) -> Result<&str, Refusal> {
    api::markdown_api_origin(state).map_err(|error| Refusal::from_api(&error))
}

/// A complete star history and the day it was read on.
struct Series<'a> {
    slug: &'a str,
    /// The days that gained a star, oldest first.
    days: &'a [DayStat],
    moved_to: Option<String>,
    stars_now: i64,
    read_on: NaiveDate,
    created_on: Option<NaiveDate>,
    approximate: bool,
}

impl Series<'_> {
    /// Stars up to and including `day`.
    fn total_on(&self, day: NaiveDate) -> u64 {
        let after = self.days.partition_point(|row| row.date <= day);
        after.checked_sub(1).map_or(0, |last| self.days[last].total)
    }

    fn text(
        &self,
        interval: Option<Interval>,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
        site: &str,
        api: &str,
    ) -> Answer {
        let slug = self.slug;
        let now = format!(
            "Stars now: {} (read from GitHub on {})",
            thousands(self.stars_now),
            self.read_on
        );
        let page = format!("Page: {site}/{slug}");
        let Some(first_star) = self.days.first().map(|day| day.date) else {
            return Ok(format!(
                "# Stars of {slug}\n\n{now}\n{page}\n\nNobody has starred it yet.\n"
            ));
        };
        let start = self.created_on.unwrap_or(first_star).min(first_star);
        if let Some(from) = from.filter(|from| *from > self.read_on) {
            return Err(Refusal::invalid(format!(
                "`from` ({from}) is after the last day with data ({}).",
                self.read_on
            )));
        }
        if let Some(to) = to.filter(|to| *to < start) {
            return Err(Refusal::invalid(format!(
                "`to` ({to}) is before {slug} existed. Its first day is {start}."
            )));
        }
        let first = from.map_or(first_star, |from| from.max(start));
        let last = to.map_or(self.read_on, |to| to.min(self.read_on));
        let interval = interval.unwrap_or(if (last - first).num_days() < DAILY_SPAN {
            Interval::Day
        } else {
            Interval::Month
        });
        let periods = interval.periods(first, last, MAX_ROWS);
        let every_day = format!("{api}/api/repos/{slug}/stars.csv");
        if periods.len() > MAX_ROWS {
            return Err(Refusal::too_large(format!(
                "{first} to {last} is more than {MAX_ROWS} rows of this interval. Use a longer \
                 `interval`, or set `from` and `to` closer together. Every day as a file: \
                 {every_day}"
            )));
        }

        let before = first.pred_opt().map_or(0, |day| self.total_on(day));
        let mut csv = String::from(match interval {
            Interval::Day => "date,total,gained",
            Interval::Week | Interval::Month | Interval::Year => {
                "first_day,total_at_the_end,gained"
            }
        });
        let mut total = before;
        for period in &periods {
            let end = interval
                .next(*period)
                .and_then(|next| next.pred_opt())
                .map_or(last, |end| end.min(last));
            let reached = self.total_on(end);
            csv.push_str(&format!("\n{period},{reached},{}", reached - total));
            total = reached;
        }
        let mut lines = vec![now];
        if from.is_some() || to.is_some() {
            lines.push(format!(
                "From {first} to {last}: +{} stars, from {} before to {} at the end of {last}",
                thousands((total - before) as i64),
                thousands(before as i64),
                thousands(total as i64),
            ));
        }
        lines.push(page);
        if let Some(current) = &self.moved_to {
            lines.push(format!("GitHub now has this repository at {current}."));
        }

        let mut notes = Vec::new();
        if let Some(from) = from.filter(|from| *from < start) {
            notes.push(format!(
                "You asked for data from {from}. The repository has data from {start}."
            ));
        }
        if let Some(to) = to.filter(|to| *to > self.read_on) {
            notes.push(format!(
                "You asked for data to {to}. There is data to {last}."
            ));
        }
        if interval != Interval::Day {
            notes.push(format!(
                "The first row starts on {first} and the last row ends on {last}."
            ));
        }
        notes.push(if self.approximate {
            "This series counts star actions and cannot see removed stars. Say so, and do not \
             call it a net count."
                .to_string()
        } else {
            "The series counts the stars that still exist, by the day they were given. Stars that \
             people took back since then are missing, so a count from that day can be higher. \
             GitHub does not publish by how much."
                .to_string()
        });
        // A curve needs a few points: one day is a dot.
        let range = if (from.is_some() || to.is_some()) && (last - first).num_days() >= 7 {
            format!("?from={first}&to={last}")
        } else {
            String::new()
        };
        Ok(document(&[
            format!("# Stars of {slug}"),
            lines.join("\n"),
            fence("csv", &csv),
            notes.join(" "),
            bullet(&[
                format!("Chart as a PNG: {api}/api/repos/{slug}/chart.png{range}"),
                format!("Chart as an SVG: {api}/api/repos/{slug}/chart.svg{range}"),
                format!("Every day as a file: {every_day}"),
            ]),
        ]))
    }
}

// Several repositories

/// One row of a comparison. A figure that nobody measured is `None`.
#[derive(Debug, Default)]
struct Compared {
    slug: String,
    stars: Option<i64>,
    /// Stars gained in 30, 90 and 365 days.
    gained: Option<[i64; 3]>,
    /// Stars at the end of the past date that was asked for.
    stars_then: Option<i64>,
    health: Option<Box<ReportHealth>>,
    created_on: Option<NaiveDate>,
    read_on: Option<NaiveDate>,
    moved_to: Option<String>,
    archived: bool,
    /// The owner's own one-line description: a stranger's words.
    description: Option<String>,
    approximate: bool,
    /// Seconds until the missing figures are likely there.
    retry_after: Option<u64>,
    /// The analysis failed for good.
    no_health: bool,
}

pub(super) async fn compare(state: &ApiState, client: &Client, asked: CompareArguments) -> Answer {
    if asked.repositories.len() > MAX_COMPARED {
        return Err(Refusal::invalid(format!(
            "{} repositories are too many. One comparison has two to {MAX_COMPARED}. Make \
             several calls.",
            asked.repositories.len()
        )));
    }
    let date = subject::day(asked.date.as_deref(), End::Last)?;
    if let Some(date) = date.filter(|date| *date >= Utc::now().date_naive()) {
        return Err(Refusal::invalid(format!(
            "`date` ({date}) is not a past date. Leave it out for the stars of now."
        )));
    }
    let read = futures::future::join_all(
        asked
            .repositories
            .iter()
            .map(|given| subject::repository(state, given)),
    )
    .await;
    let mut wanted: Vec<Repository> = Vec::new();
    let mut left_out: Vec<String> = Vec::new();
    for answer in read {
        match answer {
            Ok(one) if wanted.iter().any(|known| known.slug() == one.slug()) => {}
            Ok(one) => wanted.push(one),
            Err(refusal) if refusal.retry_after.is_some() => return Err(refusal),
            Err(refusal) => left_out.push(refusal.message),
        }
    }
    let rows = futures::future::try_join_all(
        wanted
            .iter()
            .map(|repository| compared(state, client, repository, date)),
    )
    .await?;
    let mut known = Vec::new();
    for (repository, row) in wanted.iter().zip(rows) {
        match row {
            Some(row) => known.push(row),
            None => left_out.push(
                subject::not_public(state, &repository.owner, &repository.repo)
                    .await
                    .message,
            ),
        }
    }
    if known.len() < 2 {
        let mut message =
            format!("A comparison needs two to {MAX_COMPARED} different repositories.");
        for reason in &left_out {
            message.push(' ');
            message.push_str(reason);
        }
        return Err(Refusal::invalid(message));
    }
    let mut text = comparison(&known, date, &state.frontend_origin, api_origin(state)?);
    let notes: Vec<String> = wanted
        .into_iter()
        .filter_map(|repository| repository.read_as)
        .chain(
            left_out
                .into_iter()
                .map(|reason| format!("Left out: {reason}")),
        )
        .collect();
    if !notes.is_empty() {
        text = format!("{}\n\n{text}", notes.join("\n"));
    }
    Ok(text)
}

/// `None` when GitHub does not show the repository to the public.
async fn compared(
    state: &ApiState,
    client: &Client,
    repository: &Repository,
    date: Option<NaiveDate>,
) -> Result<Option<Compared>, Refusal> {
    let failed = |error: api::ApiError| Refusal::from_api(&error);
    let Repository { owner, repo, .. } = repository;
    let leg = api::comparison_leg(state, client, owner, repo, true)
        .await
        .map_err(failed)?;
    if leg.not_public {
        return Ok(None);
    }
    let slug = repository.slug();
    let Some(stars) = leg.leg.stars else {
        return Ok(Some(Compared {
            slug,
            retry_after: leg.retry_after,
            ..Compared::default()
        }));
    };
    let cache = &state.analyzer.cache;
    let db = cache.db();
    let summary = cache
        .get_repo_summary(&slug)
        .await
        .map_err(|error| failed(error.into()))?;
    let deltas = export::load_day_deltas(db, &slug)
        .await
        .map_err(|error| failed(error.into()))?;
    let day_of = |at: Option<chrono::DateTime<Utc>>| at.map(|at| at.date_naive());
    let read_on = day_of(summary.as_ref().and_then(|row| row.stargazers_fetched_at));
    let mut row = Compared {
        slug,
        stars: stars.total_stars,
        gained: read_on.map(|day| [30, 90, 365].map(|days| export::gained(&deltas, day, days))),
        stars_then: date.map(|date| export::total_on(&deltas, date)),
        created_on: day_of(summary.as_ref().and_then(|row| row.created_at)),
        read_on,
        archived: summary.as_ref().is_some_and(|row| row.archived),
        description: summary.as_ref().and_then(|row| row.description.clone()),
        moved_to: summary.and_then(|row| row.moved_to),
        approximate: stars.approximate,
        ..Compared::default()
    };
    let health = match load_repo_health(&db.pool, &row.slug)
        .await
        .map_err(failed)?
    {
        Some(body) => Some(body),
        None => match first_analysis(state, &row.slug, api::TOOL_ANALYSIS_WAIT)
            .await
            .map_err(failed)?
        {
            FirstAnalysis::Done => load_repo_health(&db.pool, &row.slug)
                .await
                .map_err(failed)?,
            FirstAnalysis::Later { retry_after } => {
                row.retry_after = Some(retry_after);
                None
            }
            FirstAnalysis::Unavailable => {
                row.no_health = true;
                None
            }
        },
    };
    row.health = health
        .map(serde_json::from_value)
        .transpose()
        .map_err(|error| failed(error.into()))?;
    Ok(Some(row))
}

/// What a cell holds when nobody measured its figure.
const NOT_MEASURED: &str = "—";

fn comparison(rows: &[Compared], date: Option<NaiveDate>, site: &str, api: &str) -> String {
    let or_dash = |value: Option<String>| value.unwrap_or_else(|| NOT_MEASURED.to_string());
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            let health = row.health.as_deref();
            let gained = |at: usize| {
                or_dash(
                    row.gained
                        .map(|gained| format!("+{}", thousands(gained[at]))),
                )
            };
            // For repositories of different sizes the share says more.
            let year = row.gained.map(|[.., year]| {
                let before = row.stars.unwrap_or(0) - year;
                if before > 0 {
                    let share = year as f64 * 100.0 / before as f64;
                    format!("+{} ({share:.1}%)", thousands(year))
                } else {
                    format!("+{}", thousands(year))
                }
            });
            let mut cells = vec![row.slug.clone(), or_dash(row.stars.map(thousands))];
            if date.is_some() {
                cells.push(or_dash(row.stars_then.map(thousands)));
            }
            cells.extend([
                gained(0),
                gained(1),
                or_dash(year),
                or_dash(health.map(|health| thousands(health.commits_window.max(0)))),
                or_dash(health.map(|health| thousands(health.commits_previous_window.max(0)))),
                or_dash(
                    health
                        .and_then(|health| health.last_commit_day)
                        .map(|day| day.to_string()),
                ),
                or_dash(health.map(|health| thousands(health.contributors.max(0)))),
                or_dash(row.created_on.map(|day| day.to_string())),
            ]);
            cells
        })
        .collect();
    let then = date.map(|date| format!("Stars at the end of {date}"));
    let mut headers = vec!["Repository", "Stars"];
    headers.extend(then.as_deref());
    headers.extend([
        "Gained in 30 days",
        "in 90 days",
        "in 365 days",
        "Commits in 90 days",
        "in the 90 before",
        "Last commit",
        "Contributors, all time",
        "Created",
    ]);
    let repos = rows
        .iter()
        .map(|row| row.slug.replace('/', "%2F"))
        .collect::<Vec<_>>()
        .join("%2C");
    let mut sections = vec![
        format!("# {} repositories compared", rows.len()),
        format!(
            "Page: {site}/compare?repos={repos}\n\
             One picture with all star curves, whole history: \
             {api}/api/chart.png?repos={repos} (PNG for slides and documents), \
             {api}/api/chart.svg?repos={repos} (SVG for the web). For a shorter period add \
             &from=YYYY-MM-DD and &rebase=1, which starts each curve at zero."
        ),
        table(&headers, &cells),
    ];
    let mut notes: Vec<String> = Vec::new();
    if date.is_some() {
        notes.push(
            "The stars of the past date are the ones that still exist, so the count that GitHub \
             showed on that day can have been higher."
                .to_string(),
        );
    }
    for row in rows {
        let slug = &row.slug;
        if let Some(current) = &row.moved_to {
            notes.push(format!("GitHub now has {slug} at {current}."));
        }
        if row.approximate {
            notes.push(format!(
                "The stars that {slug} gained are star actions, without removed stars."
            ));
        }
        if row.no_health {
            notes.push(format!(
                "gitdebt could not analyze the commits of {slug}. Another call does not change that."
            ));
        }
    }
    let archived: Vec<&str> = rows
        .iter()
        .filter(|row| row.archived)
        .map(|row| row.slug.as_str())
        .collect();
    if !archived.is_empty() {
        notes.push(format!(
            "Archived on GitHub, so their owners made them read-only: {}.",
            archived.join(", ")
        ));
    } else if rows.iter().all(|row| row.stars.is_some()) {
        notes.push("None of them is archived on GitHub.".to_string());
    }
    let waiting: Vec<&str> = rows
        .iter()
        .filter(|row| row.retry_after.is_some())
        .map(|row| row.slug.as_str())
        .collect();
    if let Some(seconds) = rows.iter().filter_map(|row| row.retry_after).max() {
        notes.push(format!(
            "{NOT_MEASURED} is a figure that is not measured yet, not a zero. gitdebt reads {} \
             for the first time. Call this tool again in {seconds} seconds for the full table.",
            waiting.join(", ")
        ));
    }
    if let (Some(first), Some(last)) = (
        rows.iter().filter_map(|row| row.read_on).min(),
        rows.iter().filter_map(|row| row.read_on).max(),
    ) {
        notes.push(if first == last {
            format!("Stars were read from GitHub on {last}.")
        } else {
            format!("Stars were read from GitHub between {first} and {last}.")
        });
    }
    if let Some(counted) = rows
        .iter()
        .filter_map(|row| row.health.as_ref()?.analyzed_at)
        .min()
    {
        notes.push(format!(
            "Commits were read on {} or later. They count bots and leave out merges. \
             Contributors are people, without bots.",
            counted.date_naive()
        ));
    }
    notes.push(
        "Not covered: releases, a deprecation in a package registry and security notices. The \
         downloads of a package next to its stars are in the image `usage` of get_readme_images."
            .to_string(),
    );
    let described: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let words = serde_json::Value::from(row.description.as_deref()?);
            Some(format!("{}: {words}", row.slug))
        })
        .collect();
    if !described.is_empty() {
        sections.push(format!(
            "What they are, in the words of their owners:\n\n{}",
            bullet(&described)
        ));
    }
    sections.push(bullet(&notes));
    document(&sections)
}

// An account

/// Repositories that a profile lists when nobody says how many.
const PROFILE_ROWS: usize = 10;

pub(super) async fn profile(state: &ApiState, asked: ProfileArguments) -> Answer {
    let login = subject::login(&asked.login)?;
    let limit = asked.limit.unwrap_or(PROFILE_ROWS);
    if !(1..=MAX_PROFILE_ROWS).contains(&limit) {
        return Err(Refusal::invalid(format!(
            "`limit` can be 1 to {MAX_PROFILE_ROWS}."
        )));
    }
    let aggregate = match api::build_user_aggregate(state, &login).await {
        Ok(aggregate) => aggregate,
        Err(error) if error.is_not_found() => {
            return Err(Refusal::not_found(format!(
                "GitHub has no public user or organization with the login `{login}`. Check the \
                 spelling."
            )));
        }
        Err(error) => return Err(Refusal::from_api(&error)),
    };
    let cache = &state.analyzer.cache;
    let listed = cache
        .get_login_repos_meta(&login)
        .await
        .map_err(|error| Refusal::from_api(&error.into()))?;
    let pool = &cache.db().pool;
    let commits = match aggregate.account_type.as_deref() {
        Some("Organization") => None,
        _ => Some(
            api::load_user_contribution_totals(pool, &login)
                .await
                .map_err(|error| Refusal::from_api(&error))?,
        ),
    };
    Ok(profile_text(
        &aggregate,
        commits.as_ref().map(|found| Commits {
            authored: found.authored_commits,
            repositories: found.contributed_repos,
            of_others: found.external_repos,
        }),
        limit,
        listed
            .and_then(|list| list.fetched_at)
            .map(|at| at.date_naive()),
        &state.frontend_origin,
    ))
}

/// The commits of a person in the repositories that gitdebt has analyzed.
struct Commits {
    authored: i64,
    repositories: i64,
    of_others: i64,
}

fn profile_text(
    aggregate: &crate::aggregate::UserAggregate,
    commits: Option<Commits>,
    limit: usize,
    listed_on: Option<NaiveDate>,
    site: &str,
) -> String {
    let login = &aggregate.login;
    let listed = aggregate.repos.len() as i64;
    let total = aggregate
        .repos_total
        .and_then(|total| i64::try_from(total).ok())
        .unwrap_or(listed)
        .max(listed);
    let stars: i64 = aggregate
        .repos
        .iter()
        .map(|(_, stars)| (*stars).max(0))
        .sum();
    let kind = match aggregate.account_type.as_deref() {
        Some("Organization") => "organization",
        Some(_) => "user",
        None => "account",
    };
    let mut rows = vec![
        vec![
            if total > listed {
                format!(
                    "Stars of its {} most starred repositories",
                    thousands(listed)
                )
            } else {
                "Stars of its public repositories".to_string()
            },
            thousands(stars),
        ],
        vec!["Public repositories".to_string(), thousands(total)],
    ];
    let least = aggregate
        .repos
        .last()
        .map_or(0, |(_, stars)| (*stars).max(0));
    if total > listed {
        rows.insert(
            1,
            vec![
                "Stars of all its repositories".to_string(),
                format!(
                    "between {} and {}: each of the other {} has at most {}",
                    thousands(stars),
                    thousands(stars + (total - listed) * least),
                    thousands(total - listed),
                    thousands(least)
                ),
            ],
        );
    }
    if let Some(first) = aggregate.series.first() {
        rows.push(vec![
            "First star".to_string(),
            first.at.date_naive().to_string(),
        ]);
    }
    if let Some(found) = commits.filter(|found| found.authored > 0) {
        rows.push(vec![
            "Commits found so far".to_string(),
            format!(
                "{} in {} repositories, {} of them owned by others. Repositories that gitdebt has \
                 not analyzed are not counted",
                thousands(found.authored),
                thousands(found.repositories),
                thousands(found.of_others)
            ),
        ]);
    }
    let mut sections = vec![
        format!("# {login}, a GitHub {kind}"),
        format!("Page: {site}/{login}"),
        table(&["Fact", "Value"], &rows),
    ];
    if aggregate.repos.is_empty() {
        sections
            .push("It has no public repositories of its own. Forks are not listed.".to_string());
    } else {
        let top: Vec<Vec<String>> = aggregate
            .repos
            .iter()
            .filter(|(_, stars)| *stars > 0)
            .take(limit)
            .map(|(repo, stars)| vec![repo.clone(), thousands(*stars)])
            .collect();
        if !top.is_empty() {
            sections.push(format!(
                "## Most starred repositories\n\n{}",
                table(&["Repository", "Stars"], &top)
            ));
        }
    }
    let mut notes = vec![match listed_on {
        Some(day) => format!("The star counts are from the list that GitHub gave on {day}."),
        None => "The star counts are from the list of the account.".to_string(),
    }];
    let with_stars = aggregate.repos.iter().filter(|(_, stars)| *stars > 0);
    if with_stars.count() > limit {
        notes.push(format!(
            "This list has {limit} rows. For more set `limit`, up to {MAX_PROFILE_ROWS}."
        ));
    }
    notes.push(format!(
        "For images on the profile page call get_readme_images with login `{login}`."
    ));
    sections.push(bullet(&notes));
    document(&sections)
}

// A ranking

/// What people call a language that GitHub writes in another way.
const LANGUAGE_NAMES: [(&str, &str); 12] = [
    ("golang", "Go"),
    ("js", "JavaScript"),
    ("node", "JavaScript"),
    ("ts", "TypeScript"),
    ("py", "Python"),
    ("rb", "Ruby"),
    ("rs", "Rust"),
    ("cpp", "C++"),
    ("csharp", "C#"),
    ("bash", "Shell"),
    ("objc", "Objective-C"),
    ("jupyter", "Jupyter Notebook"),
];

pub(super) async fn leaderboard(state: &ApiState, asked: LeaderboardArguments) -> Answer {
    let rank_by = asked.rank_by.unwrap_or(if asked.days.is_some() {
        RankBy::StarsGained
    } else {
        RankBy::Stars
    });
    let days = asked.days.unwrap_or(match rank_by {
        RankBy::Stars => 30,
        RankBy::StarsGained => 7,
    });
    if ![1, 7, 30, 365].contains(&days) {
        return Err(Refusal::invalid(format!(
            "`days` is {days}. It can be 1, 7, 30 or 365."
        )));
    }
    if asked
        .created_within_days
        .is_some_and(|days| ![90, 365].contains(&days))
    {
        return Err(Refusal::invalid(
            "`created_within_days` can be 90 or 365.".to_string(),
        ));
    }
    let limit = asked.limit.unwrap_or(20);
    let page = asked.page.unwrap_or(1);
    if !(1..=MAX_BOARD_ROWS).contains(&limit) || !(1..=leaderboard_api::PAGE_MAX).contains(&page) {
        return Err(Refusal::invalid(format!(
            "`limit` can be 1 to {MAX_BOARD_ROWS} and `page` 1 to {}.",
            leaderboard_api::PAGE_MAX
        )));
    }
    let language = asked
        .language
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let renamed = language.and_then(|name| {
        LANGUAGE_NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, github)| *github)
    });
    let owner = asked.owner.as_deref().map(subject::login).transpose()?;
    let board = leaderboard_api::tool_board(
        state,
        &LeaderboardQuery {
            metric: Some(
                match rank_by {
                    RankBy::Stars => "stars",
                    RankBy::StarsGained => "velocity",
                }
                .to_string(),
            ),
            window: Some(days),
            per: Some(limit),
            page: Some(page - 1),
            language: renamed.or(language).map(str::to_string),
            created: asked.created_within_days,
            owner: owner.clone(),
        },
    )
    .await
    .map_err(|error| Refusal::from_api(&error))?;

    let mut title = match rank_by {
        RankBy::Stars => "# Public GitHub repositories with the most stars".to_string(),
        RankBy::StarsGained => format!(
            "# Public GitHub repositories that gained the most stars in {days} day{}",
            if days == 1 { "" } else { "s" }
        ),
    };
    for filter in [
        renamed.or(language).map(|name| format!("in {name}")),
        owner.as_ref().map(|owner| format!("of {owner}")),
        asked
            .created_within_days
            .map(|days| format!("created in the last {days} days")),
    ]
    .into_iter()
    .flatten()
    {
        title.push_str(", ");
        title.push_str(&filter);
    }
    if board.total == 0 {
        let mut why = "No repository that gitdebt knows matches these filters.".to_string();
        if let Some(name) = language.filter(|name| {
            renamed.is_none()
                && !board.languages.is_empty()
                && !board
                    .languages
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(name))
        }) {
            why.push_str(&format!(
                " `{name}` is not one of the common languages: {}.",
                board.languages.join(", ")
            ));
        }
        if let Some(owner) = &owner {
            why.push_str(&format!(
                " gitdebt ranks the repositories that it has read. For all repositories of \
                 {owner} call get_profile."
            ));
        } else {
            why.push_str(" Leave out a filter, or use a longer period.");
        }
        return Ok(document(&[title, why]));
    }
    let first = (page - 1) * limit + 1;
    let last = first + board.shown as i64 - 1;
    let place = if board.shown == 0 {
        format!(
            "There are {} repositories, so page {page} is empty.",
            thousands(board.total)
        )
    } else {
        format!(
            "Rank {} to {} of {} repositories that gitdebt knows.",
            thousands(first),
            thousands(last),
            thousands(board.total)
        )
    };
    let more = if board.shown > 0 && last < board.total {
        format!(" For the next ones set `page` to {}.", page + 1)
    } else {
        String::new()
    };
    let as_of = board.as_of.map_or_else(String::new, |day| {
        format!(
            " The gains count to {day}. A star total is from the last read of its repository, \
                 so a report can have a newer one."
        )
    });
    let site = &state.frontend_origin;
    let link = match &owner {
        Some(owner) => format!("{site}/{owner}"),
        None => board_link(
            site,
            rank_by,
            days,
            renamed.or(language),
            asked.created_within_days,
        ),
    };
    Ok(document(&[
        title,
        format!("Page: {link}"),
        board.table,
        format!("{place}{more}{as_of} Each one has a page at {site}/OWNER/REPO."),
    ]))
}

/// The same board on the site.
fn board_link(
    site: &str,
    rank_by: RankBy,
    days: i64,
    language: Option<&str>,
    created: Option<i64>,
) -> String {
    let window = match (rank_by, days) {
        (RankBy::Stars, _) => "all",
        (_, 1) => "day",
        (_, 30) => "month",
        (_, 365) => "year",
        _ => "week",
    };
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("window", window);
    if let Some(language) = language {
        query.append_pair("language", language);
    }
    if let Some(created) = created {
        query.append_pair("created", &created.to_string());
    }
    format!("{site}/leaderboard?{}", query.finish())
}

// A README

pub(super) async fn readme_images(
    state: &ApiState,
    client: &Client,
    asked: ReadmeImagesArguments,
) -> Answer {
    let api = api_origin(state)?;
    let site = &state.frontend_origin;
    match (&asked.repository, &asked.login) {
        (Some(given), None) => {
            let repository = subject::repository(state, given).await?;
            let Repository { owner, repo, .. } = &repository;
            let slug = repository.slug();
            // The read makes the image ready before somebody publishes it.
            let read = state
                .first_reads
                .ensure(&slug, client, DATA_WAIT)
                .await
                .map_err(|error| Refusal::from_api(&error.into()))?;
            if read == FirstRead::NotPublic {
                return Err(subject::not_public(state, owner, repo).await);
            }
            let (assets, mut now) = signals(state, &slug, repo_embed_assets(&slug)).await?;
            now.extend(shown_now(state, &slug, &assets).await?);
            let link = readme_link(site, &format!("/{slug}"));
            let set = ImageSet {
                subject: &slug,
                assets: &assets,
                main: &["badge-metrics", "chart"],
                start: START_PROJECT,
                now: &now,
            };
            let text = set.text(asked.image.as_deref(), api, &link)?;
            let text = format!(
                "{text}\nAll images of {slug} on one page, with their snippets: {site}/badges?repo={slug}\n"
            );
            Ok(read_as(&repository, &text))
        }
        (None, Some(given)) => {
            let login = subject::login(given)?;
            let link = readme_link(site, &format!("/{login}"));
            let set = ImageSet {
                subject: &login,
                assets: &profile_embed_assets(&login),
                main: &["card"],
                start: START_PROFILE,
                now: &[],
            };
            let text = set.text(asked.image.as_deref(), api, &link)?;
            Ok(format!(
                "{text}\nA profile README is the README.md of the repository {login}/{login}. An \
                 organization has it in profile/README.md of {login}/.github.\n"
            ))
        }
        (Some(_), Some(_)) => Err(Refusal::invalid(
            "Give `repository` or `login`, not both. `repository` is for the README of a project, \
             `login` for the README of a GitHub profile.",
        )),
        (None, None) => Err(Refusal::invalid(
            "Give `repository` for the README of a project, or `login` for the README of a GitHub \
             profile.",
        )),
    }
}

/// The signal badge as the one signal that the repository holds, and what the
/// repository did for it. It leaves the list when the repository holds none:
/// the badge would show other figures.
async fn signals(
    state: &ApiState,
    slug: &str,
    assets: Vec<EmbedAsset>,
) -> Result<(Vec<EmbedAsset>, Vec<Shown>), Refusal> {
    let failed = |error: api::ApiError| Refusal::from_api(&error);
    let mut badges = api::load_repo_badges(state, slug).await.map_err(failed)?;
    let readiness = api::load_contributor_readiness(state, slug)
        .await
        .map_err(failed)?;
    badges.push(api::contributor_ready_badge(readiness.as_ref()));
    let held = badges.into_iter().find(|badge| badge.earned);
    let assets = assets
        .into_iter()
        .filter_map(|mut asset| {
            if asset.id != SIGNAL_BADGE {
                return Some(asset);
            }
            let held = held.as_ref()?;
            asset.path = format!("/api/repos/{slug}/badge.svg?signal={}", held.id);
            asset.alt = format!("{slug} {}", held.label);
            Some(asset)
        })
        .collect();
    let now = held.map(|held| {
        (
            SIGNAL_BADGE,
            format!(
                "{slug} has earned \"{}\" ({}), so the badge shows that.",
                held.label, held.detail
            ),
        )
    });
    Ok((assets, Vec::from_iter(now)))
}

/// What an image shows at this moment, by the id of the image.
type Shown = (&'static str, String);

/// What the rank badge and the contributor tiles show now, which their
/// descriptions cannot say.
async fn shown_now(
    state: &ApiState,
    slug: &str,
    assets: &[EmbedAsset],
) -> Result<Vec<Shown>, Refusal> {
    let failed = |error: api::ApiError| Refusal::from_api(&error);
    let rank = github_rank::repo_rank(state.analyzer.cache.db(), slug)
        .await
        .map_err(|error| failed(error.into()))?
        .and_then(|rank| github_rank::shown_rank(rank.rank));
    let mut now = vec![(
        "badge-rank",
        match rank {
            Some(rank) => format!("It shows #{} now.", thousands(rank)),
            None => "It shows the star count now.".to_string(),
        },
    )];
    let tiles = assets
        .iter()
        .find_map(|asset| asset.grid.as_ref())
        .map_or(0, |grid| grid.slots);
    let people = contributor_logins(state, slug, tiles)
        .await
        .map_err(failed)?;
    if !people.is_empty() {
        let names: Vec<String> = people
            .into_iter()
            .map(|login| login.unwrap_or_else(|| "a person without a GitHub login".to_string()))
            .collect();
        now.push((
            "contributor-grid",
            format!(
                "The tiles show these people now, in this order: {}. Bots are left out, and a \
                 tile after the last person is empty.",
                names.join(", ")
            ),
        ));
    }
    Ok(now)
}

const SIGNAL_BADGE: &str = "badge-signal";

/// What to take when somebody does not know yet.
const START_PROJECT: &str = "The two above are a good start for every project. For the people of \
the project add `contributor-grid`. For something playful take `robot` at the top, or `chart-robot` \
in place of `chart`.";
const START_PROFILE: &str = "Under the card, `helped` shows work in the projects of others and \
`repositories` shows your own.";

/// Everything that one README can show.
struct ImageSet<'a> {
    /// `owner/repo`, or a login.
    subject: &'a str,
    assets: &'a [EmbedAsset],
    /// The ids of the images to start with.
    main: &'static [&'static str],
    start: &'static str,
    now: &'a [Shown],
}

impl ImageSet<'_> {
    fn text(&self, image: Option<&str>, api: &str, link: &str) -> Answer {
        let assets = self.assets;
        let asked: Vec<&str> = image
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .collect();
        let unknown: Vec<&str> = asked
            .iter()
            .copied()
            .filter(|id| assets.iter().all(|asset| asset.id != *id))
            .collect();
        if !unknown.is_empty() {
            let ids: Vec<&str> = assets.iter().map(|asset| asset.id).collect();
            return Err(Refusal::invalid(format!(
                "There is no image `{}` for {}. The ids are {}.",
                unknown.join("`, `"),
                self.subject,
                ids.join(", ")
            )));
        }
        let (shown, others): (Vec<&EmbedAsset>, Vec<&EmbedAsset>) =
            assets.iter().partition(|asset| {
                if asked.is_empty() {
                    self.main.contains(&asset.id)
                } else {
                    asked.contains(&asset.id)
                }
            });
        let mut sections = vec![format!("# README images of {}", self.subject)];
        sections.extend(shown.iter().map(|asset| self.section(asset, api, link)));
        if asked.is_empty() {
            let list = |group: &dyn Fn(EmbedGroup) -> bool| {
                let rows: Vec<Vec<String>> = others
                    .iter()
                    .filter(|asset| group(asset.group))
                    .map(|asset| {
                        vec![
                            asset.id.to_string(),
                            asset.name.to_string(),
                            asset.purpose.to_string(),
                        ]
                    })
                    .collect();
                table(&["id", "Image", "What it shows"], &rows)
            };
            sections.push(format!(
                "## More images\n\n{} For their snippets call this tool again with `image` set to \
                 one or more ids.\n\n{}",
                self.start,
                list(&|group| group != EmbedGroup::Health)
            ));
            sections.push(format!(
                "Charts from the commits, for a page about the work on the code:\n\n{}",
                list(&|group| group == EmbedGroup::Health)
            ));
        }
        sections.push(PASTE.to_string());
        let moving: Vec<String> = shown
            .iter()
            .filter(|asset| moves(asset))
            .map(|asset| format!("`{}`", asset.id))
            .collect();
        if !moving.is_empty() {
            sections.push(format!("Images that move: {}. {MOTION}", moving.join(", ")));
        }
        Ok(document(&sections))
    }

    fn section(&self, asset: &EmbedAsset, api: &str, link: &str) -> String {
        let motion = if moves(asset) { "&animate=1" } else { "" };
        let part = if asset.grid.is_some() {
            " (the first of its tiles)"
        } else if asset.tabs.is_some() {
            " (the first of its tabs)"
        } else {
            ""
        };
        let now = self
            .now
            .iter()
            .find(|(id, _)| *id == asset.id)
            .map(|(_, text)| format!("\n\n{text}"))
            .unwrap_or_default();
        format!(
            "{}{now}\n\nThe person can look at it here{part}: {}{motion}",
            asset_section(api, asset, link),
            asset_url(api, asset, Some("light"), None)
        )
    }
}

/// Whether the published snippet of an image moves. A grid is made of tiles
/// that turn, although its route has no GIF.
fn moves(asset: &EmbedAsset) -> bool {
    asset.formats.contains(&"gif") || asset.grid.is_some()
}

const PASTE: &str = "The images are free and need no account, token or GitHub Action. To paste a \
snippet on GitHub: open the README, choose the pencil, paste, and look at the Preview tab. Each \
snippet has a version for the light and the dark theme, and updates by itself. Keep the link with \
`?ref=readme`: it counts the visits from READMEs.";

const MOTION: &str = "Readers who ask for reduced motion get a still one, which is the first \
`<source>` and reads on both themes. To stop the motion for everybody remove `&animate=1`. npm, \
PyPI and Docker Hub show an SVG without motion, so change `.svg` to `.gif` there.";

pub(super) async fn check_readme(state: &ApiState, asked: OneRepository) -> Answer {
    let repository = subject::readme(state, &asked.repository).await?;
    let Repository { owner, repo, .. } = &repository;
    let api = api_origin(state)?;
    let text = match crate::readme_check::tool_markdown(state, owner, repo, api).await {
        Ok(text) => text,
        Err(error) if error.is_not_found() => {
            return Err(Refusal::not_found(format!(
                "GitHub shows no public README in {owner}/{repo}. Check the owner and the name. \
                 gitdebt cannot read a private repository. For the README on the profile of \
                 {owner} give the login alone: `{owner}`.{}",
                subject::closest_sentence(&subject::closest(state, owner, repo).await?)
            )));
        }
        Err(error) => return Err(Refusal::from_api(&error)),
    };
    let more = if owner == repo {
        format!("login `{owner}`")
    } else {
        format!("repository `{owner}/{repo}`")
    };
    Ok(read_as(
        &repository,
        &format!("{text}\nFor other images in this README call get_readme_images with {more}.\n"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://gitdebt.com";
    const API: &str = "https://api.gitdebt.com";

    fn d(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").expect("date")
    }

    fn days(rows: &[(&str, i64)]) -> Vec<DayStat> {
        export::accumulate(
            &rows
                .iter()
                .map(|(date, stars)| (d(date), *stars))
                .collect::<Vec<_>>(),
        )
    }

    fn series(rows: &[DayStat]) -> Series<'_> {
        Series {
            slug: "acme/rocket",
            days: rows,
            stars_now: 1_500,
            read_on: d("2026-03-10"),
            created_on: Some(d("2025-12-20")),
            moved_to: None,
            approximate: false,
        }
    }

    #[test]
    fn a_date_without_a_new_star_still_has_a_total() {
        let rows = days(&[("2026-01-02", 900), ("2026-02-01", 600)]);
        let day = Some(d("2026-01-15"));
        let text = series(&rows)
            .text(None, day, day, SITE, API)
            .expect("one day");
        assert!(
            text.contains("date,total,gained\n2026-01-15,900,0\n"),
            "{text}"
        );
        assert!(
            text.contains("+0 stars, from 900 before to 900 at the end"),
            "{text}"
        );
    }

    #[test]
    fn a_series_has_a_row_for_each_period_and_ends_on_the_last_read() {
        let rows = days(&[("2026-01-02", 900), ("2026-03-01", 600)]);
        let text = series(&rows)
            .text(
                None,
                Some(d("2025-01-01")),
                Some(d("2026-12-31")),
                SITE,
                API,
            )
            .expect("months");
        // It starts with the repository, not with the date that was asked for.
        assert!(
            text.contains(
                "first_day,total_at_the_end,gained\n2025-12-01,0,0\n2026-01-01,900,900\n2026-02-01,900,0\n\
                 2026-03-01,1500,600\n"
            ),
            "{text}"
        );
        assert!(text.contains("You asked for data from 2025-01-01."));
        assert!(text.contains("You asked for data to 2026-12-31. There is data to 2026-03-10."));
        assert!(text.contains("Page: https://gitdebt.com/acme/rocket\n"));

        let text = series(&rows)
            .text(Some(Interval::Day), Some(d("2026-02-28")), None, SITE, API)
            .expect("days");
        assert!(text.contains("2026-02-28,900,0\n2026-03-01,1500,600\n2026-03-02,1500,0\n"));
    }

    #[test]
    fn a_range_without_data_says_which_days_have_some() {
        let rows = days(&[("2026-01-02", 900)]);
        let none = |from: Option<&str>, to: Option<&str>| {
            series(&rows)
                .text(None, from.map(d), to.map(d), SITE, API)
                .expect_err("no data")
                .message
        };
        assert!(none(Some("2026-04-01"), None).contains("2026-03-10"));
        assert!(none(None, Some("2020-01-01")).contains("2025-12-20"));

        let old = Series {
            created_on: Some(d("2015-01-01")),
            ..series(&rows)
        };
        let refusal = old
            .text(Some(Interval::Day), Some(d("2015-01-01")), None, SITE, API)
            .expect_err("too many rows");
        assert_eq!(refusal.code, "too_large");
        assert!(refusal.message.contains("/acme/rocket/stars.csv"));
    }

    #[test]
    fn a_comparison_marks_what_is_not_measured() {
        let health: ReportHealth = serde_json::from_value(serde_json::json!({
            "archived": true, "analyzed_at": "2026-03-09T01:00:00Z", "window_days": 90, "total_commits": 900, "attributed_commits": 880,
            "analysis_truncated": false, "bus_factor": 1, "contributors": 12,
            "top_author_commits": 860, "commits_window": 0, "commits_previous_window": 40,
            "last_commit_day": "2026-01-09", "tracked_files": 1, "file_changes": 1,
            "fix_changes": 1, "fresh_files": 1, "todo_delta_window": 0, "todo_outstanding": 0,
        }))
        .expect("health");
        let text = comparison(
            &[
                Compared {
                    slug: "a/one".into(),
                    stars: Some(12_000),
                    gained: Some([0, 30, 4_000]),
                    stars_then: Some(7_000),
                    health: Some(Box::new(health)),
                    created_on: Some(d("2020-01-01")),
                    read_on: Some(d("2026-03-10")),
                    moved_to: Some("b/one".into()),
                    archived: true,
                    description: Some("A \"one\" tool".into()),
                    ..Compared::default()
                },
                Compared {
                    slug: "c/two".into(),
                    retry_after: Some(20),
                    ..Compared::default()
                },
            ],
            Some(d("2024-02-29")),
            SITE,
            API,
        );
        for part in [
            "| Repository | Stars | Stars at the end of 2024-02-29 | Gained in 30 days |",
            "| a/one | 12,000 | 7,000 | +0 | +30 | +4,000 (50.0%) | 0 | 40 | 2026-01-09 | 12 | 2020-01-01 |",
            "| c/two | — | — | — | — | — | — | — | — | — | — |",
            "Page: https://gitdebt.com/compare?repos=a%2Fone%2Cc%2Ftwo\n",
            "GitHub now has a/one at b/one.",
            r#"- a/one: "A \"one\" tool""#,
            "Commits were read on 2026-03-09 or later.",
            "https://api.gitdebt.com/api/chart.png?repos=a%2Fone%2Cc%2Ftwo (PNG",
            "Archived on GitHub, so their owners made them read-only: a/one.",
            "gitdebt reads c/two for the first time. Call this tool again in 20 seconds",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
    }

    #[test]
    fn a_profile_names_its_repositories_and_what_the_sum_leaves_out() {
        let mut aggregate = crate::aggregate::UserAggregate {
            login: "acme".into(),
            repos_included: 0,
            repos_pending: 2,
            repos_analyzed: 0,
            repos_analyzing: 0,
            repos_unanalyzed: 2,
            repos_total: Some(1_200),
            account_type: Some("User".into()),
            list_truncated: false,
            repos: vec![("acme/rocket".into(), 1_500), ("acme/boat".into(), 20)],
            total_stars: 0,
            series: Vec::new(),
        };
        let commits = || {
            Some(Commits {
                authored: 7_000,
                repositories: 90,
                of_others: 67,
            })
        };
        let text = profile_text(&aggregate, commits(), 1, None, SITE);
        assert!(
            !text.contains("acme/boat") && text.contains("set `limit`"),
            "{text}"
        );
        let text = profile_text(&aggregate, commits(), 10, Some(d("2026-03-10")), SITE);
        for part in [
            "# acme, a GitHub user",
            "| Stars of its 2 most starred repositories | 1,520 |",
            "| acme/rocket | 1,500 |",
            "between 1,520 and 25,480: each of the other 1,198 has at most 20",
            "GitHub gave on 2026-03-10",
            "7,000 in 90 repositories, 67 of them owned by others",
        ] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        aggregate.repos.clear();
        aggregate.repos_total = Some(0);
        assert!(profile_text(&aggregate, None, 10, None, SITE).contains("no public repositories"));
    }

    #[test]
    fn readme_images_show_the_main_snippet_and_name_the_rest() {
        let assets = repo_embed_assets("facebook/react");
        let link = readme_link(SITE, "/facebook/react");
        let set = ImageSet {
            subject: "facebook/react",
            assets: &assets,
            main: &["badge-metrics", "chart"],
            start: START_PROJECT,
            now: &[(SIGNAL_BADGE, "It has earned this.".to_string())],
        };
        let images = |ids: Option<&str>| set.text(ids, API, &link);
        let main = images(None).expect("images");
        // Under about 2,000 tokens.
        assert!(main.len() < 8_000, "{}", main.len());
        for asset in &assets {
            let named = main.contains(&format!("### {}\n", asset.name));
            let listed = main.contains(&format!("| {} |", asset.id));
            assert!(named != listed, "{}", asset.id);
            let one = images(Some(asset.id)).expect("one image");
            assert!(one.contains(&format!("### {}\n", asset.name)));
            // The preview shows what the snippet publishes.
            assert_eq!(
                one.contains("&animate=1\n\nThe images are free"),
                one.contains("&animate=1\" />") || one.contains("&animate=1\" width"),
                "{}",
                asset.id
            );
            assert_eq!(one.contains("earned this"), asset.id == SIGNAL_BADGE);
        }
        let two = images(Some("chart, badge-metrics")).expect("two images");
        assert_eq!(two.matches("\n### ").count(), 2);
        let badge = images(Some("badge-metrics")).expect("badge");
        assert!(!badge.contains("animate=1"), "{badge}");
        let wrong = images(Some("chart,nope")).expect_err("unknown id").message;
        assert!(wrong.contains("`nope`") && wrong.contains(assets[0].id));
    }

    #[test]
    fn the_images_to_start_with_exist() {
        for (start, assets) in [
            (START_PROJECT, repo_embed_assets("a/b")),
            (START_PROFILE, profile_embed_assets("a")),
        ] {
            for id in start.split('`').skip(1).step_by(2) {
                assert!(assets.iter().any(|asset| asset.id == id), "{id}");
            }
        }
    }

    #[test]
    fn a_ranking_links_to_the_same_ranking_on_the_site() {
        assert_eq!(
            board_link(SITE, RankBy::StarsGained, 30, Some("C++"), Some(90)),
            "https://gitdebt.com/leaderboard?window=month&language=C%2B%2B&created=90"
        );
        assert_eq!(
            board_link(SITE, RankBy::Stars, 7, None, None),
            "https://gitdebt.com/leaderboard?window=all"
        );
    }
}
