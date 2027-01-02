//! `GET /api/leaderboard.json` and `GET /api/repos/{owner}/{repo}/rank.json`.
//!
//! Both read Postgres only: the snapshot `leaderboard.rs` builds, and the
//! ranks and tiers `github_rank.rs` stores. No GitHub call is made on either
//! path.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::IntoResponse;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::agent_markdown::{document, document_header, table, thousands};
use crate::api::{ApiError, ApiState, single_flight};
use crate::db::Db;
use crate::github_rank::{self, StarTiers};
use crate::repo_endpoints::is_valid_slug;

/// What a board ranks by. `Stars` is total stars ("all time"); `Velocity` is
/// stars gained in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Metric {
    Stars,
    Velocity,
}

impl Metric {
    fn parse(value: Option<&str>) -> Result<Self, &'static str> {
        match value.unwrap_or("stars") {
            "stars" => Ok(Self::Stars),
            "velocity" => Ok(Self::Velocity),
            _ => Err("invalid metric (expected stars or velocity)"),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Stars => "stars",
            Self::Velocity => "velocity",
        }
    }
}

/// A window of calendar dates ending on the snapshot's `as_of` date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Window {
    Day,
    Week,
    Month,
    Year,
}

impl Window {
    fn parse(days: Option<i64>) -> Result<Self, &'static str> {
        match days.unwrap_or(7) {
            1 => Ok(Self::Day),
            7 => Ok(Self::Week),
            30 => Ok(Self::Month),
            365 => Ok(Self::Year),
            _ => Err("invalid window (expected 1, 7, 30, or 365)"),
        }
    }

    fn days(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
            Self::Year => 365,
        }
    }

    /// The snapshot column, from a closed set: never user text in SQL.
    fn column(self) -> &'static str {
        match self {
            Self::Day => "gained_1",
            Self::Week => "gained_7",
            Self::Month => "gained_30",
            Self::Year => "gained_365",
        }
    }
}

/// Repositories created within this many days.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Created {
    Quarter,
    Year,
}

impl Created {
    fn parse(days: Option<i64>) -> Result<Option<Self>, &'static str> {
        match days {
            None => Ok(None),
            Some(90) => Ok(Some(Self::Quarter)),
            Some(365) => Ok(Some(Self::Year)),
            Some(_) => Err("invalid created (expected 90 or 365)"),
        }
    }

    fn days(self) -> i32 {
        match self {
            Self::Quarter => 90,
            Self::Year => 365,
        }
    }
}

const PER_DEFAULT: i64 = 50;
pub(crate) const PER_MAX: i64 = 100;
/// Deep pagination is a scraper pattern, not a reader pattern. Capping `page`
/// bounds the OFFSET; at the maximum page size it still reaches rank 20,100.
pub(crate) const PAGE_MAX: i64 = 200;
const LANGUAGE_MAX_CHARS: usize = 40;
/// Languages offered as filters: the most common on the board.
const LANGUAGE_FACETS: i64 = 40;

#[derive(Debug, Default, Clone, Deserialize)]
pub(crate) struct LeaderboardQuery {
    pub(crate) metric: Option<String>,
    pub(crate) window: Option<i64>,
    pub(crate) per: Option<i64>,
    pub(crate) page: Option<i64>,
    pub(crate) language: Option<String>,
    pub(crate) created: Option<i64>,
    pub(crate) owner: Option<String>,
}

/// Validated request. Each filter is `None` or a value the board can match.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Params {
    metric: Metric,
    window: Window,
    per: i64,
    page: i64,
    /// Lowercased: GitHub language names are matched case-insensitively.
    language: Option<String>,
    created: Option<Created>,
    /// Lowercased owner login.
    owner: Option<String>,
}

impl Params {
    fn parse(q: &LeaderboardQuery) -> Result<Self, &'static str> {
        let language = match q.language.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(value) if valid_language(value) => Some(value.to_lowercase()),
            Some(_) => return Err("invalid language"),
        };
        let owner = match q.owner.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(value) if value.len() <= 39 && is_valid_slug(value) => {
                Some(value.to_ascii_lowercase())
            }
            Some(_) => return Err("invalid owner"),
        };
        Ok(Self {
            metric: Metric::parse(q.metric.as_deref())?,
            window: Window::parse(q.window)?,
            per: q.per.unwrap_or(PER_DEFAULT).clamp(1, PER_MAX),
            page: q.page.unwrap_or(0).clamp(0, PAGE_MAX),
            language,
            created: Created::parse(q.created)?,
            owner,
        })
    }

    /// Every field that changes the body, so two requests share an entry only
    /// when they would get the same bytes.
    fn cache_key(&self) -> String {
        format!(
            "leaderboard:{}:{}:{}:{}:{}:{}:{}",
            self.metric.as_str(),
            self.window.days(),
            self.per,
            self.page,
            self.language.as_deref().unwrap_or("-"),
            self.created.map_or(0, Created::days),
            self.owner.as_deref().unwrap_or("-"),
        )
    }

    fn offset(&self) -> i64 {
        self.page.saturating_mul(self.per)
    }
}

/// GitHub language names: letters, digits, spaces and the few marks real
/// names use ("C++", "C#", "Objective-C", "Ren'Py", "Visual Basic .NET").
fn valid_language(value: &str) -> bool {
    value.chars().count() <= LANGUAGE_MAX_CHARS
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || " +#-.'_*".contains(c))
}

/// One board row. It carries only figures that read in the repository's
/// favour: a rise but never a drop, a rank among GitHub repositories only
/// within [`github_rank::SHOWN_RANK_MAX`], and a milestone only once crossed.
/// A developer linking here from their own README should never find a number
/// that works against them.
#[derive(Debug, Serialize)]
struct BoardRow {
    rank: i64,
    repo: String,
    stars: i64,
    /// Stars gained in the window; `null` when the series does not reach the
    /// snapshot's date.
    velocity: Option<i64>,
    /// Places climbed since the previous date's board under the same filters.
    rise: Option<i64>,
    /// Not on the previous date's board.
    new: bool,
    /// Rank among all GitHub repositories by stars (forks excluded).
    github_rank: Option<i64>,
    /// The largest round star count the series crossed inside the window.
    milestone: Option<i64>,
    language: Option<String>,
    /// Stars on each of the 30 dates ending on `as_of`, oldest first.
    spark: Option<Vec<i32>>,
}

/// Round star counts worth naming when a window crosses one.
const MILESTONES: [i64; 10] = [
    1_000, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000, 500_000, 1_000_000, 2_000_000,
];

/// The largest milestone in `(through - gained, through]`.
fn milestone(through: Option<i64>, gained: Option<i64>) -> Option<i64> {
    let (through, gained) = (through?, gained?);
    MILESTONES
        .iter()
        .rev()
        .copied()
        .find(|&mark| through - gained < mark && mark <= through)
}

/// A rise, or a new entry, from the two ranks. A repository that held its
/// place or fell gets neither: the board shows only movement in its favour.
fn movement(rank: i64, previous_rank: Option<i64>, previous_board: bool) -> (Option<i64>, bool) {
    match previous_rank {
        Some(previous) => (Some(previous - rank).filter(|&rise| rise > 0), false),
        None => (None, previous_board),
    }
}

#[derive(Debug, Serialize)]
struct LanguageFacet {
    name: String,
    repos: i64,
}

#[derive(Debug, Serialize)]
struct Board {
    metric: &'static str,
    window_days: i64,
    page: i64,
    per_page: i64,
    total: i64,
    as_of: Option<NaiveDate>,
    previous_as_of: Option<NaiveDate>,
    computed_at: Option<DateTime<Utc>>,
    repos: Vec<BoardRow>,
    languages: Vec<LanguageFacet>,
    tiers: Option<StarTiers>,
}

/// The filtered board's SQL. `$1` language, `$2` created days, `$3` owner.
fn board_sql(params: &Params) -> String {
    let gained = params.window.column();
    // A velocity board lists repositories that gained stars in the window. A
    // zero is not ranked: last place on a growth board reads against it.
    let measured = match params.metric {
        Metric::Stars => String::new(),
        Metric::Velocity => format!("AND e.{gained} > 0"),
    };
    format!(
        "SELECT e.repo, e.stars, e.language, e.spark, e.stars_through, e.{gained} AS gained, \
                p.stars AS previous_stars, p.{gained} AS previous_gained \
         FROM leaderboard_entries e \
         LEFT JOIN leaderboard_previous p ON p.repo = e.repo \
         WHERE ($1::text IS NULL OR lower(e.language) = $1) \
           AND ($2::int IS NULL OR e.created_at >= NOW() - make_interval(days => $2)) \
           AND ($3::text IS NULL OR split_part(e.repo, '/', 1) = $3) \
           {measured}"
    )
}

/// The page's SQL: the board ranked now and on the previous date, then
/// paged. `$4` offset, `$5` limit.
fn page_sql(params: &Params) -> String {
    // The previous board is ranked by the same rule as this one, so a row
    // that was on it has a place to have climbed from.
    let (order, on_previous, previous_order) = match params.metric {
        Metric::Stars => (
            "stars DESC, repo ASC",
            "previous_stars IS NOT NULL",
            "previous_stars DESC, repo ASC",
        ),
        Metric::Velocity => (
            "gained DESC, stars DESC, repo ASC",
            "COALESCE(previous_gained, 0) > 0",
            "previous_gained DESC, previous_stars DESC, repo ASC",
        ),
    };
    format!(
        "WITH board AS ({board}), ranked AS (\
             SELECT board.*, ROW_NUMBER() OVER (ORDER BY {order}) AS rank, \
                    CASE WHEN {on_previous} THEN ROW_NUMBER() OVER (\
                        PARTITION BY {on_previous} ORDER BY {previous_order}\
                    ) END AS previous_rank \
             FROM board\
         ) \
         SELECT r.rank, r.repo, r.stars, r.gained, r.previous_rank, r.stars_through, \
                r.language, r.spark, g.rank AS github_rank \
         FROM ranked r LEFT JOIN repo_github_ranks g ON g.repo = r.repo \
         ORDER BY r.rank LIMIT $5 OFFSET $4",
        board = board_sql(params),
    )
}

async fn load_board(db: &Db, params: &Params) -> Result<Board, ApiError> {
    let created = params.created.map(Created::days);
    // Both statements are assembled from closed sets (`Window::column` and
    // the metric's order); every request value is a bind parameter.
    let count_sql = format!("SELECT COUNT(*) FROM ({}) board", board_sql(params));
    let total: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(count_sql))
        .bind(params.language.as_deref())
        .bind(created)
        .bind(params.owner.as_deref())
        .fetch_one(&db.pool)
        .await?;
    let rows = sqlx::query(sqlx::AssertSqlSafe(page_sql(params)))
        .bind(params.language.as_deref())
        .bind(created)
        .bind(params.owner.as_deref())
        .bind(params.offset())
        .bind(params.per)
        .fetch_all(&db.pool)
        .await?;
    let state: Option<(DateTime<Utc>, Option<NaiveDate>, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT computed_at, as_of, previous_as_of FROM leaderboard_snapshot_state WHERE id",
    )
    .fetch_optional(&db.pool)
    .await?;
    let previous_board = state.is_some_and(|(_, _, previous)| previous.is_some());
    let repos = rows
        .into_iter()
        .map(|row| {
            let rank: i64 = row.try_get("rank")?;
            let velocity: Option<i64> = row.try_get("gained")?;
            let (rise, new) = movement(rank, row.try_get("previous_rank")?, previous_board);
            let github_rank: Option<i64> = row.try_get("github_rank")?;
            Ok(BoardRow {
                rank,
                repo: row.try_get("repo")?,
                stars: row.try_get("stars")?,
                velocity,
                rise,
                new,
                github_rank: github_rank.and_then(github_rank::shown_rank),
                milestone: milestone(row.try_get("stars_through")?, velocity),
                language: row.try_get("language")?,
                spark: row.try_get("spark")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    let languages = sqlx::query(
        "SELECT language, COUNT(*) AS repos FROM leaderboard_entries \
         WHERE language IS NOT NULL GROUP BY language \
         ORDER BY repos DESC, language ASC LIMIT $1",
    )
    .bind(LANGUAGE_FACETS)
    .fetch_all(&db.pool)
    .await?
    .into_iter()
    .map(|row| {
        Ok(LanguageFacet {
            name: row.try_get("language")?,
            repos: row.try_get("repos")?,
        })
    })
    .collect::<Result<Vec<_>, sqlx::Error>>()?;

    Ok(Board {
        metric: params.metric.as_str(),
        window_days: params.window.days(),
        page: params.page,
        per_page: params.per,
        total,
        as_of: state.and_then(|(_, as_of, _)| as_of),
        previous_as_of: state.and_then(|(_, _, previous)| previous),
        computed_at: state.map(|(computed_at, _, _)| computed_at),
        repos,
        languages,
        tiers: github_rank::star_tiers(db).await?,
    })
}

/// `GET /api/leaderboard.json?metric=stars|velocity&window=1|7|30|365
/// &language=&created=90|365&owner=&per=50&page=0`. Memoized 5 minutes in its
/// own cache, so the parameter space cannot evict warm `/analyze` bodies, and
/// single-flighted so concurrent misses for one page share one query.
pub(crate) async fn leaderboard_json(
    State(state): State<ApiState>,
    Query(q): Query<LeaderboardQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let params = Params::parse(&q).map_err(ApiError::bad_request)?;
    let db = state.analyzer.cache.db().clone();
    let json = single_flight(&state.leaderboard_cache, params.cache_key(), async move {
        let board = load_board(&db, &params).await?;
        Ok(serde_json::to_string(&board)?)
    })
    .await?;
    Ok((json_headers("public, s-maxage=300, max-age=60"), json))
}

/// The same board as a Markdown table, memoized beside the JSON.
pub(crate) async fn leaderboard_markdown(
    state: &ApiState,
    q: &LeaderboardQuery,
) -> Result<String, ApiError> {
    let params = Params::parse(q).map_err(ApiError::bad_request)?;
    let db = state.analyzer.cache.db().clone();
    let key = format!("md:{}", params.cache_key());
    single_flight(&state.leaderboard_cache, key, async move {
        Ok(board_table(&load_board(&db, &params).await?))
    })
    .await
}

/// One board for the MCP tool: its rows as a table, and what a reader has to
/// know to ask for the next rows or to change a filter that matches nothing.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ToolBoard {
    pub(crate) table: String,
    pub(crate) shown: usize,
    pub(crate) total: i64,
    pub(crate) as_of: Option<NaiveDate>,
    /// The languages with the most repositories, by their GitHub names.
    pub(crate) languages: Vec<String>,
}

pub(crate) async fn tool_board(
    state: &ApiState,
    q: &LeaderboardQuery,
) -> Result<ToolBoard, ApiError> {
    let params = Params::parse(q).map_err(ApiError::bad_request)?;
    let db = state.analyzer.cache.db().clone();
    let key = format!("tool:{}", params.cache_key());
    let json = single_flight(&state.leaderboard_cache, key, async move {
        let board = load_board(&db, &params).await?;
        Ok(serde_json::to_string(&ToolBoard {
            table: board_rows(&board),
            shown: board.repos.len(),
            total: board.total,
            as_of: board.as_of,
            languages: board
                .languages
                .into_iter()
                .map(|language| language.name)
                .collect(),
        })?)
    })
    .await?;
    Ok(serde_json::from_str(&json)?)
}

/// `/leaderboard` as a document: the two boards a reader opens it for, and how
/// to ask for the others.
pub(crate) async fn leaderboard_page(state: &ApiState, api: &str) -> Result<String, ApiError> {
    let board = |metric: &str| LeaderboardQuery {
        metric: Some(metric.to_string()),
        per: Some(30),
        ..LeaderboardQuery::default()
    };
    let (gaining, starred) = (board("velocity"), board("stars"));
    let (gaining, starred) = tokio::try_join!(
        leaderboard_markdown(state, &gaining),
        leaderboard_markdown(state, &starred),
    )?;
    Ok(document(&[
        document_header(
            "GitHub repository leaderboard",
            &format!("{}/leaderboard", state.frontend_origin),
        ),
        format!("## Most stars gained in 7 days\n\n{gaining}"),
        format!("## Most stars\n\n{starred}"),
        format!(
            "## Other boards\n\nThe same data as JSON, with filters: \
             `{api}/api/leaderboard.json?metric=velocity&window=30&language=Rust&per=50`. \
             `metric` is `stars` or `velocity` (stars gained), `window` is 1, 7, 30 or 365 \
             days, and `created=90` or `created=365` keeps repositories younger than that \
             many days."
        ),
    ]))
}

fn board_rows(board: &Board) -> String {
    let rows: Vec<Vec<String>> = board
        .repos
        .iter()
        .map(|row| {
            vec![
                row.rank.to_string(),
                format!("`{}`", row.repo),
                thousands(row.stars),
                row.velocity
                    .map_or_else(String::new, |gained| format!("+{}", thousands(gained))),
                row.language.clone().unwrap_or_default(),
            ]
        })
        .collect();
    let gained = match board.window_days {
        1 => "Gained in 1 day".to_string(),
        days => format!("Gained in {days} days"),
    };
    table(&["Rank", "Repository", "Stars", &gained, "Language"], &rows)
}

fn board_table(board: &Board) -> String {
    let as_of = board
        .as_of
        .map_or_else(String::new, |day| format!(" Figures through {day}."));
    format!(
        "{} public repositories match.{as_of}\n\n{}",
        thousands(board.total),
        board_rows(board)
    )
}

#[derive(Debug, Serialize)]
struct RankBody {
    repo: String,
    /// `null` until the search sweep has ranked the repository.
    rank: Option<i64>,
    stars: Option<i64>,
    checked_at: Option<DateTime<Utc>>,
}

/// `GET /api/repos/{owner}/{repo}/rank.json`: the repository's rank among all
/// GitHub repositories by stars, as last measured.
pub(crate) async fn rank_json(
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let repo_full = format!(
        "{}/{}",
        owner.to_ascii_lowercase(),
        repo.to_ascii_lowercase()
    );
    let rank = github_rank::repo_rank(state.analyzer.cache.db(), &repo_full).await?;
    // The rank of a new repository takes up to a day, its star count does not.
    let counted = state.analyzer.cache.get_repo_star_count(&repo_full).await?;
    let cache = if rank.is_some() {
        "public, s-maxage=3600, max-age=600"
    } else {
        "public, s-maxage=300, max-age=60"
    };
    let body = RankBody {
        repo: repo_full,
        rank: rank.as_ref().map(|value| value.rank),
        stars: rank.as_ref().map(|value| value.stars).or(counted),
        checked_at: rank.map(|value| value.checked_at),
    };
    Ok((json_headers(cache), Json(body)))
}

fn json_headers(cache_control: &'static str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control),
    );
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(pairs: &[(&str, &str)]) -> LeaderboardQuery {
        let encoded = pairs
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join("&");
        let uri: axum::http::Uri = format!("/api/leaderboard.json?{encoded}").parse().unwrap();
        Query::<LeaderboardQuery>::try_from_uri(&uri)
            .expect("query")
            .0
    }

    #[test]
    fn defaults_match_the_published_contract() {
        let params = Params::parse(&LeaderboardQuery::default()).unwrap();
        assert_eq!(params.metric, Metric::Stars);
        assert_eq!(params.window, Window::Week);
        assert_eq!((params.per, params.page), (PER_DEFAULT, 0));
        assert_eq!(
            (params.language, params.created, params.owner),
            (None, None, None)
        );
    }

    #[test]
    fn every_window_and_filter_parses() {
        for (days, window) in [
            ("1", Window::Day),
            ("7", Window::Week),
            ("30", Window::Month),
            ("365", Window::Year),
        ] {
            let params =
                Params::parse(&query(&[("metric", "velocity"), ("window", days)])).unwrap();
            assert_eq!(params.window, window);
            assert_eq!(params.window.days().to_string(), days);
        }
        let params = Params::parse(&query(&[
            ("language", "C%2B%2B"),
            ("created", "90"),
            ("owner", "Facebook"),
        ]))
        .unwrap();
        assert_eq!(params.language.as_deref(), Some("c++"));
        assert_eq!(params.created, Some(Created::Quarter));
        assert_eq!(params.owner.as_deref(), Some("facebook"));
        assert!(valid_language("Ren'Py"));
        assert!(valid_language("Visual Basic .NET"));
    }

    /// Fail loudly: a typo'd client must not silently get another ranking.
    #[test]
    fn unknown_values_are_rejected() {
        for pairs in [
            vec![("metric", "downloads")],
            vec![("metric", "STARS")],
            vec![("window", "2")],
            vec![("created", "30")],
            vec![("language", "Rust%3B%20DROP")],
            vec![("owner", "a/b")],
        ] {
            assert!(Params::parse(&query(&pairs)).is_err(), "{pairs:?}");
        }
        assert!(!valid_language(&"x".repeat(LANGUAGE_MAX_CHARS + 1)));
    }

    #[test]
    fn paging_is_clamped_to_reachable_bounds() {
        let params = Params::parse(&query(&[("per", "0"), ("page", "-5")])).unwrap();
        assert_eq!((params.per, params.page), (1, 0));
        let params = Params::parse(&query(&[("per", "10000"), ("page", "99999999")])).unwrap();
        assert_eq!((params.per, params.page), (PER_MAX, PAGE_MAX));
        assert!(params.page.checked_mul(params.per).is_some());
    }

    #[test]
    fn the_cache_key_carries_every_parameter() {
        let base = Params::parse(&query(&[("metric", "velocity"), ("window", "30")])).unwrap();
        let variants = [
            query(&[("metric", "velocity"), ("window", "365")]),
            query(&[("metric", "stars"), ("window", "30")]),
            query(&[("metric", "velocity"), ("window", "30"), ("language", "Go")]),
            query(&[("metric", "velocity"), ("window", "30"), ("created", "365")]),
            query(&[
                ("metric", "velocity"),
                ("window", "30"),
                ("owner", "vercel"),
            ]),
            query(&[("metric", "velocity"), ("window", "30"), ("page", "1")]),
            query(&[("metric", "velocity"), ("window", "30"), ("per", "10")]),
        ];
        for variant in variants {
            let other = Params::parse(&variant).unwrap();
            assert_ne!(base.cache_key(), other.cache_key(), "{other:?}");
        }
    }

    /// A velocity board ranks only measured rows; the window column is chosen
    /// from the closed set, and movement ranks against the same window.
    #[test]
    fn velocity_boards_rank_measured_rows_by_their_window() {
        let params = Params::parse(&query(&[("metric", "velocity"), ("window", "365")])).unwrap();
        let sql = page_sql(&params);
        assert!(sql.contains("AND e.gained_365 > 0"));
        assert!(sql.contains("ORDER BY gained DESC, stars DESC, repo ASC"));
        assert!(sql.contains("p.gained_365 AS previous_gained"));
        let stars = page_sql(&Params::parse(&LeaderboardQuery::default()).unwrap());
        assert!(!stars.contains("AND e.gained_7 > 0"));
        assert!(stars.contains("ORDER BY stars DESC, repo ASC"));
    }

    #[test]
    fn movement_is_only_ever_a_rise_or_a_new_entry() {
        assert_eq!(movement(2, Some(5), true), (Some(3), false));
        assert_eq!(movement(5, Some(5), true), (None, false), "held its place");
        assert_eq!(
            movement(7, Some(5), true),
            (None, false),
            "a drop is not shown"
        );
        assert_eq!(movement(7, None, true), (None, true));
        assert_eq!(movement(7, None, false), (None, false), "no previous board");
    }

    #[test]
    fn a_milestone_is_the_largest_round_count_crossed_in_the_window() {
        assert_eq!(milestone(Some(100_400), Some(900)), Some(100_000));
        assert_eq!(milestone(Some(100_000), Some(1)), Some(100_000));
        assert_eq!(milestone(Some(99_999), Some(5_000)), None);
        assert_eq!(milestone(Some(260_000), Some(200_000)), Some(250_000));
        assert_eq!(milestone(Some(5_100), Some(50)), None);
        assert_eq!(milestone(None, Some(5)), None);
    }

    /// Ranks and movement over a real snapshot, filtered by language, inside a
    /// rolled-back transaction.
    #[tokio::test]
    async fn filtered_boards_rank_within_the_filter_and_report_movement() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let mut tx = db.pool.begin().await.unwrap();
        sqlx::query("DELETE FROM leaderboard_entries")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("DELETE FROM leaderboard_previous")
            .execute(&mut *tx)
            .await
            .unwrap();
        for (repo, stars, language, day) in [
            ("a/one", 900, "Rust", 5),
            ("a/two", 800, "Rust", 50),
            ("b/three", 700, "Go", 500),
        ] {
            sqlx::query(
                "INSERT INTO leaderboard_entries \
                    (repo, stars, language, gained_1, gained_7, gained_30, gained_365, \
                     stars_through, spark) \
                 VALUES ($1, $2, $3, $4, $4, $4, $4, $2, ARRAY[$4::int])",
            )
            .bind(repo)
            .bind(stars as i64)
            .bind(language)
            .bind(day as i64)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        // Yesterday a/one led the day; a/two was not on the board.
        sqlx::query(
            "INSERT INTO leaderboard_previous (repo, stars, gained_1, gained_7, gained_30, gained_365) \
             VALUES ('a/one', 890, 60, 60, 60, 60), ('b/three', 690, 1, 1, 1, 1)",
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let params = Params::parse(&query(&[
            ("metric", "velocity"),
            ("window", "1"),
            ("language", "rust"),
        ]))
        .unwrap();
        let rows = sqlx::query(sqlx::AssertSqlSafe(page_sql(&params)))
            .bind(params.language.as_deref())
            .bind(None::<i32>)
            .bind(None::<String>)
            .bind(0_i64)
            .bind(10_i64)
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        let ranked: Vec<(String, i64, Option<i64>)> = rows
            .iter()
            .map(|row| (row.get("repo"), row.get("rank"), row.get("previous_rank")))
            .collect();
        assert_eq!(
            ranked,
            vec![
                ("a/two".to_string(), 1, None),
                ("a/one".to_string(), 2, Some(1)),
            ]
        );
        tx.rollback().await.unwrap();
    }
}
