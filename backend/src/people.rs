//! What a person did beyond their own repositories: the projects they helped
//! build, the ones they joined early, and the people they build with.
//!
//! Everything is counted from commits. A README links these as tiles, one
//! image for each `<a>`, because GitHub turns off links inside an image. The
//! URLs name a rank, so pasted markup stays current when the ranking changes.

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{Datelike, NaiveDate, Utc};
use serde::Serialize;

use crate::api::{ApiError, ApiState, RENDER_REVISION};
use crate::cards::is_valid_login;
use crate::crew::{ACTIVITY_MONTHS, Member};
use crate::repo_charts::ContributorRow;
use crate::repo_endpoints::{
    BOT_LOGINS, CONTRIBUTOR_REDIRECT_CACHE, LARGE_AVATAR, NON_BOT_AUTHOR_FILTER, PersonAsset,
    StatQuery, blank_avatar_response, is_github_login, parse_avatar_filename, parse_rank,
    person_response, self_contained_avatar, stat_svg_motion,
};
use crate::theme::{Theme, theme_for};

/// Tiles a list holds.
const LIMIT: i64 = 12;
/// Projects that decide who somebody builds with: the ones they work on most.
const SHARED_PROJECTS: i64 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    /// Other people's projects with this person's commits in them.
    Helped,
    /// People with commits in the same projects.
    Crew,
}

impl List {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "helped" => Some(Self::Helped),
            "crew" => Some(Self::Crew),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Helped => "helped",
            Self::Crew => "crew",
        }
    }
}

pub fn router() -> Router<ApiState> {
    Router::new()
        .route("/api/users/{login}/people.json", get(people_json))
        .route("/api/users/{login}/{list}/{rank}/{filename}", get(tile))
        .route("/api/users/{login}/{list}/{rank}", get(destination))
}

/// A person's own photo, ready to stand inside an SVG.
pub(crate) async fn photo(state: &ApiState, login: &str) -> Option<String> {
    self_contained_avatar(state, avatar_url(login), LARGE_AVATAR).await
}

/// GitHub serves the photo of any account at its login.
fn avatar_url(login: &str) -> String {
    format!("https://avatars.githubusercontent.com/{login}")
}

/// The first of the twelve months a tile shows, as months since year 0.
fn first_month(today: NaiveDate) -> i32 {
    today.year() * 12 + today.month0() as i32 - (ACTIVITY_MONTHS as i32 - 1)
}

async fn helped(pool: &sqlx::PgPool, login: &str) -> Result<Vec<Member>, ApiError> {
    let first = first_month(Utc::now().date_naive());
    let since = NaiveDate::from_ymd_opt(first.div_euclid(12), first.rem_euclid(12) as u32 + 1, 1)
        .expect("a month ordinal is a month");
    // The work counts more than the size of the project, so that one typo fix
    // in a giant does not stand before a year of commits elsewhere.
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT author.repo, SUM(author.commits)::BIGINT AS commits \
         FROM repo_author_stats author \
         JOIN repos public_repo ON public_repo.repo = author.repo \
         WHERE LOWER(author.github_login) = $1 \
           AND LOWER(SPLIT_PART(author.repo, '/', 1)) <> $1 \
           AND public_repo.missing = FALSE \
           AND public_repo.metadata_fetched_at IS NOT NULL \
         GROUP BY author.repo, public_repo.star_count \
         ORDER BY LN(GREATEST(public_repo.star_count, 0) + 2) \
                  * POWER(LN(SUM(author.commits)::DOUBLE PRECISION + 1), 2) DESC, \
                  author.repo ASC \
         LIMIT $2",
    )
    .bind(login)
    .bind(LIMIT)
    .fetch_all(pool)
    .await?;
    let repos: Vec<String> = rows.iter().map(|(repo, _)| repo.clone()).collect();
    let active: Vec<(String, i32, i64)> = sqlx::query_as(
        "SELECT days.repo, \
                (EXTRACT(YEAR FROM days.day) * 12 + EXTRACT(MONTH FROM days.day) - 1)::INT, \
                SUM(days.commits)::BIGINT \
         FROM repo_author_commit_days days \
         JOIN repo_author_stats author \
           ON author.repo = days.repo AND author.author_email = days.author_email \
         WHERE days.repo = ANY($1::text[]) AND days.day >= $2 \
           AND LOWER(author.github_login) = $3 \
         GROUP BY 1, 2",
    )
    .bind(&repos)
    .bind(since)
    .bind(login)
    .fetch_all(pool)
    .await?;
    let mut months: HashMap<String, [i64; ACTIVITY_MONTHS]> = HashMap::new();
    for (repo, month, commits) in active {
        if let Some(slot) = usize::try_from(month - first)
            .ok()
            .filter(|slot| *slot < ACTIVITY_MONTHS)
        {
            months.entry(repo).or_default()[slot] += commits;
        }
    }
    Ok(rows
        .into_iter()
        .map(|(repo, commits)| {
            let (owner, name) = repo.split_once('/').unwrap_or(("", &repo));
            Member {
                months: months.remove(&repo).unwrap_or_default(),
                unit: "commit",
                row: ContributorRow {
                    login: None,
                    name: name.to_string(),
                    avatar_url: Some(avatar_url(owner)),
                    commits,
                },
                project: Some(repo.clone()),
            }
        })
        .collect())
}

async fn crew(pool: &sqlx::PgPool, login: &str) -> Result<Vec<Member>, ApiError> {
    // Two people build a project together as much as the smaller of their two
    // shares of it. In a project of thousands that is almost nothing, so the
    // colleague from a small team stands before a stranger from a giant one.
    let sql = format!(
        "WITH mine AS ( \
             SELECT author.repo, SUM(author.commits)::BIGINT AS commits \
             FROM repo_author_stats author \
             JOIN repos public_repo ON public_repo.repo = author.repo \
             WHERE LOWER(author.github_login) = $1 \
               AND public_repo.missing = FALSE \
               AND public_repo.metadata_fetched_at IS NOT NULL \
             GROUP BY author.repo ORDER BY commits DESC, author.repo ASC LIMIT $3 \
         ), theirs AS ( \
             SELECT repo, github_login, author_name, author_email, commits \
             FROM repo_author_stats \
             WHERE repo IN (SELECT repo FROM mine) \
               AND NULLIF(github_login, '') IS NOT NULL \
               AND LOWER(github_login) <> $1 AND {NON_BOT_AUTHOR_FILTER} \
         ), pairs AS ( \
             SELECT theirs.repo, LOWER(theirs.github_login) AS person, \
                    MAX(theirs.github_login) AS label, SUM(theirs.commits)::BIGINT AS commits \
             FROM theirs GROUP BY 1, 2 \
         ), totals AS ( \
             SELECT repo, GREATEST(SUM(commits), 1)::DOUBLE PRECISION AS commits \
             FROM repo_author_stats WHERE repo IN (SELECT repo FROM mine) GROUP BY repo \
         ) \
         SELECT MAX(pairs.label), COUNT(*)::BIGINT \
         FROM pairs JOIN mine ON mine.repo = pairs.repo JOIN totals ON totals.repo = pairs.repo \
         GROUP BY pairs.person \
         ORDER BY SUM(LEAST(mine.commits, pairs.commits) / totals.commits) DESC, \
                  COUNT(*) DESC, pairs.person ASC \
         LIMIT $4",
    );
    let rows: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(login)
        .bind(BOT_LOGINS)
        .bind(SHARED_PROJECTS)
        .bind(LIMIT)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .filter(|(person, _)| is_github_login(person))
        .map(|(person, shared)| Member {
            months: [0; ACTIVITY_MONTHS],
            unit: "shared project",
            row: ContributorRow {
                name: person.clone(),
                avatar_url: Some(avatar_url(&person)),
                login: Some(person),
                commits: shared,
            },
            project: None,
        })
        .collect())
}

/// One list, computed once for each revision of the person's data.
async fn members(
    state: &ApiState,
    login: &str,
    list: List,
) -> Result<Option<(Arc<Vec<Member>>, String)>, ApiError> {
    let pool = &state.analyzer.cache.db().pool;
    let Some(revision) = crate::api::user_stat_revision(pool, login).await? else {
        return Ok(None);
    };
    let key = format!("{}:{login}|rev:{revision}", list.key());
    let rows = state
        .contributor_roster_cache
        .try_get_with(key.clone(), async {
            let rows = match list {
                List::Helped => helped(pool, login).await?,
                List::Crew => crew(pool, login).await?,
            };
            Ok::<_, ApiError>(Arc::new(rows))
        })
        .await
        .map_err(|error: Arc<ApiError>| error.clone_shared())?;
    Ok(Some((rows, key)))
}

fn checked(login: &str, list: &str, rank: &str) -> Result<(String, List, usize), ApiError> {
    if !is_valid_login(login) {
        return Err(ApiError::bad_request("invalid login"));
    }
    let list = List::parse(list).ok_or_else(|| ApiError::bad_request("unknown list"))?;
    let rank = parse_rank(rank).ok_or_else(|| ApiError::bad_request("invalid rank"))?;
    Ok((login.to_ascii_lowercase(), list, rank))
}

/// `GET /api/users/{login}/{helped|crew}/{rank}/tile.{svg|png|webp}`
async fn tile(
    State(state): State<ApiState>,
    Path((login, list, rank, filename)): Path<(String, String, String, String)>,
    Query(q): Query<StatQuery>,
    request_headers: HeaderMap,
) -> Result<Response, ApiError> {
    let (login, list, rank) = checked(&login, &list, &rank)?;
    let Some((PersonAsset::Tile, format)) = parse_avatar_filename(&filename) else {
        return Err(ApiError::bad_request("unknown tile format"));
    };
    let Some((rows, key)) = members(&state, &login, list).await? else {
        return blank_avatar_response(&state, &request_headers, format, true).await;
    };
    let Some(member) = rows.get(rank) else {
        return blank_avatar_response(&state, &request_headers, format, false).await;
    };
    let theme = theme_for(q.theme.as_deref());
    let key = format!(
        "tile-{key}|{rank}|{}|{RENDER_REVISION}",
        if theme.dark { "dark" } else { "light" }
    );
    let svg = crate::api::single_flight(&state.stat_svg_cache, key.clone(), async {
        let mut member = member.clone();
        member.row.avatar_url = match member.row.avatar_url {
            Some(url) => self_contained_avatar(&state, url, LARGE_AVATAR).await,
            None => None,
        };
        Ok(crate::crew::render_tile(&member, rank, theme))
    })
    .await?;
    let svg = q.finish(stat_svg_motion(svg, q.animate()), theme);
    person_response(&state, &request_headers, svg, format, key).await
}

/// Where a tile leads: a project's repository, or a person's own page here.
/// A place nobody holds leads to the page of the person who published it.
fn address(login: &str, member: Option<&Member>) -> String {
    match member {
        Some(Member {
            project: Some(repo),
            ..
        }) => format!("https://github.com/{repo}"),
        Some(Member { row, .. }) if row.login.is_some() => {
            format!(
                "https://gitdebt.com/{}",
                row.login.as_deref().unwrap_or(login)
            )
        }
        _ => format!("https://gitdebt.com/{login}"),
    }
}

/// `GET /api/users/{login}/{helped|crew}/{rank}`
async fn destination(
    State(state): State<ApiState>,
    Path((login, list, rank)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    let (login, list, rank) = checked(&login, &list, &rank)?;
    let rows = members(&state, &login, list).await?;
    let member = rows.as_ref().and_then(|(rows, _)| rows.get(rank));
    let location = HeaderValue::from_str(&address(&login, member))
        .map_err(|_| ApiError::bad_request("invalid destination"))?;
    Ok((
        StatusCode::FOUND,
        [
            (header::LOCATION, location),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static(CONTRIBUTOR_REDIRECT_CACHE),
            ),
        ],
    )
        .into_response())
}

#[derive(Serialize)]
struct Project {
    repo: String,
    commits: i64,
}

#[derive(Serialize)]
struct Colleague {
    login: String,
    shared_projects: i64,
}

#[derive(Serialize)]
struct People {
    login: String,
    ready: bool,
    helped: Vec<Project>,
    crew: Vec<Colleague>,
}

/// `GET /api/users/{login}/people.json`: both lists, for the profile page.
async fn people_json(
    State(state): State<ApiState>,
    Path(login): Path<String>,
) -> Result<Response, ApiError> {
    let (login, ..) = checked(&login, "helped", "0")?;
    let projects = members(&state, &login, List::Helped).await?;
    let people = members(&state, &login, List::Crew).await?;
    let ready = projects.is_some();
    let rows = |found: Option<(Arc<Vec<Member>>, String)>| {
        found
            .map(|(rows, _)| rows.as_ref().clone())
            .unwrap_or_default()
    };
    let body = People {
        ready,
        helped: rows(projects)
            .into_iter()
            .filter_map(|member| {
                Some(Project {
                    commits: member.row.commits,
                    repo: member.project?,
                })
            })
            .collect(),
        crew: rows(people)
            .into_iter()
            .filter_map(|member| {
                Some(Colleague {
                    shared_projects: member.row.commits,
                    login: member.row.login?,
                })
            })
            .collect(),
        login,
    };
    Ok((
        [(
            header::CACHE_CONTROL,
            HeaderValue::from_static(if ready {
                "public, max-age=300, s-maxage=1800"
            } else {
                "public, max-age=30, s-maxage=60"
            }),
        )],
        Json(body),
    )
        .into_response())
}

/// The project that grew the most after this person's first commit in it, on
/// that project's own star curve. Other people's projects come first: having
/// been first in one's own repository says nothing.
pub(crate) async fn early_svg(
    state: &ApiState,
    login: &str,
    theme: &Theme,
) -> Result<String, ApiError> {
    let pool = &state.analyzer.cache.db().pool;
    let mut found = crate::api::load_visionary_repos(pool, login).await?;
    found.sort_by_key(|repo| (repo.owned, std::cmp::Reverse(repo.current_stars)));
    let who = format!("@{login}");
    let Some(best) = found.first() else {
        return Ok(crate::sheet::empty(
            &who,
            "Projects joined before they were known appear here",
            theme,
        ));
    };
    let series = state
        .analyzer
        .cache
        .get_repo_star_series(&best.repo)
        .await?
        .unwrap_or_default();
    Ok(crate::star_sheet::render_early(
        &series,
        &best.repo,
        &crate::star_sheet::Moment {
            who: &who,
            at: best.first_contribution_at,
            stars: u32::try_from(best.stars_at_first_contribution).unwrap_or(0),
        },
        theme,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(login: Option<&str>, project: Option<&str>) -> Member {
        Member {
            row: ContributorRow {
                login: login.map(str::to_string),
                name: "x".into(),
                avatar_url: None,
                commits: 1,
            },
            months: [0; ACTIVITY_MONTHS],
            unit: "commit",
            project: project.map(str::to_string),
        }
    }

    #[test]
    fn a_project_leads_to_its_repository_and_a_person_to_their_page() {
        let project = member(None, Some("tauri-apps/tauri"));
        assert_eq!(
            address("ada", Some(&project)),
            "https://github.com/tauri-apps/tauri"
        );
        let person = member(Some("grace"), None);
        assert_eq!(address("ada", Some(&person)), "https://gitdebt.com/grace");
        assert_eq!(address("ada", None), "https://gitdebt.com/ada");
    }

    #[test]
    fn only_the_two_lists_and_plain_ranks_are_addressable() {
        assert!(checked("ada", "helped", "0").is_ok());
        assert!(checked("Ada", "crew", "11").is_ok_and(|(login, ..)| login == "ada"));
        for (login, list, rank) in [
            ("a/b", "crew", "0"),
            ("ada", "stars", "0"),
            ("ada", "crew", "01"),
        ] {
            assert!(checked(login, list, rank).is_err());
        }
    }

    #[test]
    fn a_year_of_months_ends_with_this_one() {
        let day = |y, m| NaiveDate::from_ymd_opt(y, m, 15).expect("date");
        assert_eq!(first_month(day(2026, 12)), 2026 * 12);
        assert_eq!(first_month(day(2026, 1)), 2025 * 12 + 1);
    }

    mod database {
        use super::*;

        async fn seeded() -> Option<crate::db::Db> {
            let db = crate::test_db::shared().await?;
            for (repo, stars) in [
                ("people-owner/big", 9_000_i64),
                ("people-owner/small", 40),
                ("people-ada/own", 10),
            ] {
                sqlx::query(
                    "INSERT INTO repos (repo, star_count, metadata_fetched_at, missing) \
                     VALUES ($1, $2, NOW(), FALSE) \
                     ON CONFLICT (repo) DO UPDATE SET star_count = EXCLUDED.star_count, \
                         metadata_fetched_at = NOW(), missing = FALSE",
                )
                .bind(repo)
                .bind(stars)
                .execute(&db.pool)
                .await
                .expect("seed repo");
            }
            for (repo, email, login, commits) in [
                ("people-owner/big", "ada@x", "People-Ada", 30_i64),
                ("people-owner/big", "grace@x", "people-grace", 300),
                ("people-owner/big", "one@x", "people-once", 1),
                ("people-owner/small", "ada@x", "People-Ada", 5),
                ("people-owner/small", "grace@x", "people-grace", 2),
                ("people-owner/small", "bot@x", "dependabot", 80),
                ("people-ada/own", "ada@x", "People-Ada", 400),
            ] {
                sqlx::query(
                    "INSERT INTO repo_author_stats (repo, author_email, author_name, github_login, commits) \
                     VALUES ($1, $2, $3, $3, $4) \
                     ON CONFLICT (repo, author_email) DO UPDATE SET commits = EXCLUDED.commits",
                )
                .bind(repo)
                .bind(email)
                .bind(login)
                .bind(commits)
                .execute(&db.pool)
                .await
                .expect("seed author");
            }
            Some(db)
        }

        #[tokio::test]
        async fn lists_leave_out_own_projects_bots_and_the_person() {
            let Some(db) = seeded().await else { return };
            let projects = helped(&db.pool, "people-ada").await.expect("helped");
            let names: Vec<_> = projects
                .iter()
                .map(|one| one.project.clone().unwrap())
                .collect();
            assert_eq!(names, ["people-owner/big", "people-owner/small"]);
            assert_eq!(projects[0].row.commits, 30);

            let people = crew(&db.pool, "people-ada").await.expect("crew");
            let logins: Vec<_> = people
                .iter()
                .map(|one| one.row.login.clone().unwrap())
                .collect();
            assert_eq!(logins, ["people-grace", "people-once"]);
            assert_eq!(people[0].row.commits, 2);
        }
    }
}
