use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, Row};

use crate::db::Db;
use crate::github::RepoMetadata;

/// A published GitHub star history, seen from just before a refresh window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryPrefix {
    /// Stars the stored series holds on days before the window.
    pub stars_before: i64,
    /// When the whole history was last read, if it ever was by this release.
    pub full_read_at: Option<DateTime<Utc>>,
    /// Stars that were in GitHub's count and not in its history at that read.
    pub hidden_stars: i64,
}

/// Day rows in the column shape `repo_star_days` is written in, numbered from
/// `position_start` (the stars on every earlier day).
struct DayRows {
    starred_on: Vec<DateTime<Utc>>,
    stars: Vec<i32>,
    position_before: Vec<i64>,
    /// Stars across these rows only.
    total: i64,
}

impl DayRows {
    fn encode(days: &[crate::star_history::StarDay], position_start: i64) -> Result<Self> {
        anyhow::ensure!(position_start >= 0, "a position is never negative");
        let mut rows = Self {
            starred_on: Vec::with_capacity(days.len()),
            stars: Vec::with_capacity(days.len()),
            position_before: Vec::with_capacity(days.len()),
            total: 0,
        };
        for day in days {
            anyhow::ensure!(day.stars > 0, "a stored day has at least one star");
            if let Some(previous) = rows.starred_on.last() {
                anyhow::ensure!(
                    previous.date_naive() < day.day,
                    "star days must be strictly ascending"
                );
            }
            rows.starred_on
                .push(day.day.and_time(chrono::NaiveTime::MIN).and_utc());
            rows.stars
                .push(i32::try_from(day.stars).context("stars on one day exceed i32")?);
            rows.position_before
                .push(position_start.saturating_add(rows.total));
            rows.total = rows.total.saturating_add(day.stars);
        }
        Ok(rows)
    }

    async fn insert(&self, conn: &mut PgConnection, repo: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO repo_star_days (repo, starred_on, stars, position_before) \
             SELECT $1, days.starred_on, days.stars, days.position_before \
             FROM UNNEST($2::TIMESTAMPTZ[], $3::INTEGER[], $4::BIGINT[]) \
                  AS days(starred_on, stars, position_before)",
        )
        .bind(repo)
        .bind(&self.starred_on)
        .bind(&self.stars)
        .bind(&self.position_before)
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Cache repository over the Postgres schema. The star-history pipeline
/// caches one row per stargazer per repo (`repo_stargazers`) plus a small
/// per-repo metadata row (`repos`). All multi-row writers use transactions
/// so a failure mid-pagination cannot leave a `*_complete` flag set with
/// missing rows. Readers never return data unless the corresponding
/// `*_complete` flag is true — that is the invariant the rest of the
/// system trusts.
///
/// Timestamp columns are `TIMESTAMPTZ`. sqlx auto-decodes them to
/// `DateTime<Utc>` so the read path no longer hand-parses RFC3339 strings.
#[derive(Clone)]
pub struct Cache {
    db: Db,
}

/// The exact current-membership snapshot from GitHub's stargazer list.
/// Frozen since GitHub restricted that endpoint on 2026-07-20; nothing writes
/// it any more. Rows still carrying it are upgraded to
/// [`HISTORY_SOURCE_DAILY`] as the worker reaches them.
pub const HISTORY_SOURCE_EXACT: &str = "github_api";
/// GitHub's own star history: the current stargazers counted per calendar day,
/// complete from the creation week and net of unstars (`repo_star_days`).
/// Exact, and kept current by re-reading it whole.
pub const HISTORY_SOURCE_DAILY: &str = "github_history";
/// Approximate public star activity reconstructed from historical event data.
/// Nothing writes it any more. Rows still carrying it read as stale, so the
/// sweep moves them onto [`HISTORY_SOURCE_DAILY`].
pub const HISTORY_SOURCE_ARCHIVE: &str = "gh_archive";
/// The exact segment through `repos.history_splice_at`, then archive activity
/// strictly after it. Approximate in its tail and exact everywhere else, which
/// is why it is a third source rather than a flavour of either. Nothing writes
/// it any more either.
pub const HISTORY_SOURCE_SPLICED: &str = "spliced";

/// The single-row `repos` fields the `/analyze` hot path reads, fetched in
/// one query (see [`Cache::get_repo_summary`]).
#[derive(Debug, Clone, Default)]
pub struct RepoSummary {
    pub missing: bool,
    pub github_id: Option<i64>,
    pub stargazers_complete: bool,
    pub stargazers_fetched_at: Option<DateTime<Utc>>,
    pub metadata_fetched_at: Option<DateTime<Utc>>,
    pub star_count: Option<i64>,
    pub history_source: Option<String>,
    pub history_observed_count: Option<i64>,
    pub history_coverage_start: Option<DateTime<Utc>>,
    pub history_coverage_end: Option<DateTime<Utc>>,
    /// Where a spliced series changes method. Read here rather than derived,
    /// because it is the one provenance fact the series itself cannot show:
    /// the curve is continuous across the join and nothing in the drawing says
    /// the points on either side were measured differently.
    ///
    /// Only meaningful while `history_source` is `spliced` — a repository whose
    /// source moves back to an exact snapshot keeps the old boundary in the
    /// column, so every reader must gate on the source (see
    /// [`Self::history_splice_at_if_spliced`]).
    pub history_splice_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub archived: bool,
    pub pushed_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    pub default_branch: Option<String>,
    pub license_spdx: Option<String>,
    pub topics: Vec<String>,
    pub has_issues: bool,
    pub has_discussions: bool,
    pub has_pages: bool,
    pub is_template: bool,
    pub subscribers_count: i64,
    /// GitHub's upstream count includes open pull requests.
    pub open_issues_count: i64,
    pub view_count: i64,
    /// GitHub's current name of a renamed or transferred repository.
    pub moved_to: Option<String>,
}

impl<'row> sqlx::FromRow<'row, sqlx::postgres::PgRow> for RepoSummary {
    fn from_row(row: &'row sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            missing: row.try_get("missing")?,
            github_id: row.try_get("github_id")?,
            stargazers_complete: row.try_get("stargazers_complete")?,
            stargazers_fetched_at: row.try_get("stargazers_fetched_at")?,
            metadata_fetched_at: row.try_get("metadata_fetched_at")?,
            star_count: row.try_get("star_count")?,
            history_source: row.try_get("history_source")?,
            history_observed_count: row.try_get("history_observed_count")?,
            history_coverage_start: row.try_get("history_coverage_start")?,
            history_coverage_end: row.try_get("history_coverage_end")?,
            history_splice_at: row.try_get("history_splice_at")?,
            created_at: row.try_get("created_at")?,
            description: row.try_get("description")?,
            archived: row.try_get("archived")?,
            pushed_at: row.try_get("pushed_at")?,
            updated_at: row.try_get("updated_at")?,
            default_branch: row.try_get("default_branch")?,
            license_spdx: row.try_get("license_spdx")?,
            topics: row.try_get("topics")?,
            has_issues: row.try_get("has_issues")?,
            has_discussions: row.try_get("has_discussions")?,
            has_pages: row.try_get("has_pages")?,
            is_template: row.try_get("is_template")?,
            subscribers_count: row.try_get("subscribers_count")?,
            open_issues_count: row.try_get("open_issues_count")?,
            view_count: row.try_get("view_count")?,
            moved_to: row.try_get("moved_to")?,
        })
    }
}

impl RepoSummary {
    /// Mirror of [`Cache::repo_stargazers_fresh_within`] over the
    /// already-loaded summary. Only GitHub's star history is ever fresh, and
    /// only within `ttl` of its last read.
    ///
    /// Every other source is stale by definition, because each can now be
    /// replaced by something strictly better: a frozen stargazer-list snapshot
    /// stops on the day GitHub restricted that list, and an archive or spliced
    /// series is approximate where GitHub's star history is exact. Reporting
    /// them fresh is what would keep a repository on them forever.
    pub fn stargazers_fresh_within(&self, ttl: chrono::Duration) -> bool {
        self.stargazers_complete
            && self.history_source.as_deref() == Some(HISTORY_SOURCE_DAILY)
            && self
                .stargazers_fetched_at
                .is_some_and(|fetched_at| Utc::now() - fetched_at < ttl)
    }

    /// Whether any part of the plotted series is GH Archive activity.
    ///
    /// True for a spliced series as well as a purely archive-backed one: its
    /// tail counts public star actions, which omit unstars and (since the
    /// upstream corpus lost most of its WatchEvent volume in 2026) undercount
    /// what it does include. A series is approximate if any part of it is.
    pub fn history_is_approximate(&self) -> bool {
        matches!(
            self.history_source.as_deref(),
            Some(HISTORY_SOURCE_ARCHIVE | HISTORY_SOURCE_SPLICED)
        )
    }

    /// The splice boundary, but only for a series that actually has one.
    ///
    /// The column must never be trusted on its own. Writers clear it when
    /// they replace a spliced series, but a row written by an older release
    /// may still carry an instant for a join that no longer exists, and
    /// publishing it would date that join — the read surfaces ask this instead
    /// of the field.
    pub fn history_splice_at_if_spliced(&self) -> Option<DateTime<Utc>> {
        self.history_splice_at
            .filter(|_| self.history_source.as_deref() == Some(HISTORY_SOURCE_SPLICED))
    }
}

/// Meta row for a login's cached public-repos list (the org/user aggregate
/// chart's `login → repos` mapping): fetch timestamp (drives the caller's
/// TTL), completeness flag, and the 404 tombstone. See
/// [`Cache::get_login_repos_meta`].
#[derive(Debug, Clone)]
pub struct LoginReposMeta {
    pub fetched_at: Option<DateTime<Utc>>,
    pub complete: bool,
    pub missing: bool,
    /// GitHub's account kind for this login, as resolved at fetch time.
    /// `None` on rows written before the kind was recorded, or on a
    /// tombstone.
    pub account_kind: Option<crate::github::AccountKind>,
    /// The account's public-repository count at fetch time. The cached list
    /// is capped, so this is what tells a reader how much of the account
    /// the cap actually covers.
    pub public_repos: Option<i64>,
    /// A deeper repos-list walk would still improve this list: the fetch
    /// stopped at a page budget below the full cap. False once no further
    /// walk can add anything, including for an account larger than the cap
    /// itself — coverage is reported from `public_repos`, not from here.
    pub list_truncated: bool,
}

/// What a repos-list fetch learned about the account itself, written
/// alongside the list in the same transaction so the kind and the coverage
/// numbers can never describe a different fetch than the rows do.
#[derive(Debug, Clone, Copy)]
pub struct LoginListFacts {
    pub kind: crate::github::AccountKind,
    pub public_repos: Option<i64>,
    pub truncated: bool,
}

/// A privacy-safe row for the landing-page activity pulse. This is derived
/// entirely from repository counters already stored in Postgres; no viewer,
/// account, or request metadata leaves the backend.
#[derive(Debug, Clone)]
pub struct PlatformActivity {
    pub repo: String,
    pub stars: i64,
    pub views: i64,
    pub viewed_at: DateTime<Utc>,
    pub history_ready: bool,
    pub analysis_ready: bool,
    pub gained_7d: i64,
    pub gained_30d: i64,
}

type PlatformActivityRow = (String, i64, i64, DateTime<Utc>, bool, bool, i64, i64);

/// One row of the programmatic sitemap.
pub struct SitemapRepo {
    pub slug: String,
    pub stars: Option<i64>,
    pub topics: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

/// Which repositories the programmatic sitemap publishes. Shared by the page
/// query and the count, which must agree.
pub(crate) const SITEMAP_ELIGIBLE_SQL: &str =
    "history_complete = TRUE AND missing = FALSE AND metadata_fetched_at IS NOT NULL";

/// The order of the sitemap, and so the set of pages the static site keeps.
///
/// The site builds only the first pages of this list, so the order must not
/// follow refresh times: that published a different set at every build, and a
/// page that search engines knew answered 404 two hours later. Views never go
/// down and star counts move slowly, so a repository that is in stays in.
const SITEMAP_ORDER_SQL: &str = "(view_count >= 3) DESC, star_count DESC NULLS LAST, repo ASC";

/// How many repositories of the sitemap order the static site builds a page
/// for: `STATIC_REPO_LIMIT` in `.github/workflows/deploy-site.yml`.
pub(crate) const SITE_REPO_PAGES: i64 = 3_000;

/// The sitemap's `lastmod`.
pub(crate) const SITEMAP_UPDATED_AT_SQL: &str =
    "GREATEST(archive_fetched_at, stargazers_fetched_at, metadata_fetched_at)";

/// Recently-viewed repositories with their 7/30-day star gains.
///
/// The `starred_at >= NOW() - INTERVAL '30 days'` bound inside the LATERAL is
/// not redundant with the per-row FILTERs: without it the subquery reads every
/// star row a repository has ever had, and the planner evaluates it for every
/// candidate row rather than only the ones the LIMIT returns. With the bound
/// (and `idx_repos_last_viewed` ordering the outer scan) both become bounded
/// index range scans. `NOW()` is stable within a statement, so rows outside
/// the window contribute 0 to both counters and the result is unchanged.
const PLATFORM_ACTIVITY_SQL: &str = "SELECT r.repo, COALESCE(r.star_count, 0), r.view_count, \
            r.last_viewed_at, r.history_complete, \
            (h.last_analyzed_at IS NOT NULL), \
            COALESCE(g.gained_7d, 0), COALESCE(g.gained_30d, 0) \
     FROM repos r \
     LEFT JOIN repo_history h ON h.repo = r.repo \
     LEFT JOIN LATERAL ( \
         SELECT COUNT(*) FILTER (WHERE starred_at >= NOW() - INTERVAL '7 days')::BIGINT AS gained_7d, \
                COUNT(*) FILTER (WHERE starred_at >= NOW() - INTERVAL '30 days')::BIGINT AS gained_30d \
         FROM active_repo_star_history stars \
         WHERE stars.repo = r.repo \
           AND stars.starred_at >= NOW() - INTERVAL '30 days' \
     ) g ON TRUE \
     WHERE r.last_viewed_at IS NOT NULL AND NOT r.missing \
       AND r.metadata_fetched_at IS NOT NULL \
     ORDER BY r.last_viewed_at DESC, r.repo ASC \
     LIMIT $1";

impl LoginReposMeta {
    /// Whether this meta row was fetched within `ttl`. A row without a
    /// timestamp is never fresh.
    pub fn fresh_within(&self, ttl: chrono::Duration) -> bool {
        self.fetched_at.is_some_and(|t| Utc::now() - t < ttl)
    }
}

impl Cache {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// Recently viewed public repositories for the landing page. The result
    /// deliberately contains repository-level activity only and never calls
    /// GitHub on the request path.
    pub async fn list_platform_activity(&self, limit: i64) -> Result<Vec<PlatformActivity>> {
        let rows: Vec<PlatformActivityRow> = sqlx::query_as(PLATFORM_ACTIVITY_SQL)
            .bind(limit.clamp(1, 12))
            .fetch_all(&self.db.pool)
            .await
            .context("list platform activity")?;
        Ok(rows
            .into_iter()
            .map(
                |(
                    repo,
                    stars,
                    views,
                    viewed_at,
                    history_ready,
                    analysis_ready,
                    gained_7d,
                    gained_30d,
                )| PlatformActivity {
                    repo,
                    stars,
                    views,
                    viewed_at,
                    history_ready,
                    analysis_ready,
                    gained_7d,
                    gained_30d,
                },
            )
            .collect())
    }

    /// Underlying database handle. Other modules (auth, webhook,
    /// repo_endpoints) reuse the same pool rather than opening a second
    /// one.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// Cached stargazer timestamps for a repo, oldest-first. Returns
    /// `None` unless the fetch previously completed (`stargazers_complete`)
    /// and current metadata has proved that the repository is public. The
    /// caller then triggers a verified re-fetch. Only non-identifying
    /// timestamps leave the cache layer.
    pub async fn get_repo_stargazers(&self, repo: &str) -> Result<Option<Vec<DateTime<Utc>>>> {
        let complete: Option<bool> = sqlx::query_scalar(
            "SELECT history_complete FROM repos \
             WHERE repo = $1 AND missing = FALSE \
               AND metadata_fetched_at IS NOT NULL",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        if complete != Some(true) {
            return Ok(None);
        }
        let rows: Vec<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT starred_at FROM active_repo_star_history \
             WHERE repo = $1 ORDER BY position",
        )
        .bind(repo)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(Some(rows))
    }

    /// Complete star history at chart granularity: one cumulative point per
    /// UTC day. This preserves the same metadata/public/completeness gate as
    /// [`Self::get_repo_stargazers`] while keeping common read paths bounded
    /// by repository age rather than star count.
    pub async fn get_repo_star_series(
        &self,
        repo: &str,
    ) -> Result<Option<Vec<crate::chart::Point>>> {
        let complete: Option<bool> = sqlx::query_scalar(
            "SELECT history_complete FROM repos \
             WHERE repo = $1 AND missing = FALSE \
               AND metadata_fetched_at IS NOT NULL",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        if complete != Some(true) {
            return Ok(None);
        }
        let deltas = crate::export::load_day_deltas(&self.db, repo).await?;
        Ok(Some(crate::export::cumulative_points(&deltas)))
    }

    /// Atomically replace a repository's star history with GitHub's, and make
    /// it the published series.
    ///
    /// One transaction, so a reader sees either the previous series or this
    /// one and never a mix. The day rows are replaced whole. A refresh that
    /// cannot prove the older days unchanged (see
    /// [`Self::put_repo_star_days_from`]) re-reads and writes the whole
    /// history, which is what carries an unstar of an old star into the curve
    /// as well as a new star.
    ///
    /// Every other source's rows for the repository are deleted in the same
    /// transaction. GitHub's history is complete back to the creation week, so
    /// it supersedes both a frozen stargazer-list snapshot and archive activity,
    /// and keeping either would leave rows no reader selects that a later
    /// writer could splice onto. The archive columns are reset with them, so
    /// no archive state outlives the series it described.
    ///
    /// COVERAGE DATE is the instant of the read, not the last starred day. The
    /// history is complete through the moment GitHub answered, including any
    /// quiet stretch at its end; dating it by the last star would understate
    /// it for every repository that had a quiet week.
    ///
    /// A successful write is positive evidence the repository exists and is
    /// public, so it also clears a stale `missing` tombstone.
    ///
    /// The star count stays the one that GitHub's metadata gave in the same
    /// job: the stars of hidden accounts are in the count and not in the
    /// history. The difference is kept for the next refresh.
    pub async fn put_repo_star_days(
        &self,
        repo: &str,
        days: &[crate::star_history::StarDay],
    ) -> Result<i64> {
        let rows = DayRows::encode(days, 0)?;

        let mut tx = self.db.pool.begin().await?;
        sqlx::query("INSERT INTO repos (repo) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(repo)
            .execute(&mut *tx)
            .await?;
        // Serialize with any other writer of this row.
        sqlx::query("SELECT repo FROM repos WHERE repo = $1 FOR UPDATE")
            .bind(repo)
            .fetch_one(&mut *tx)
            .await?;
        for statement in [
            "DELETE FROM repo_star_days WHERE repo = $1",
            "DELETE FROM repo_stargazers WHERE repo = $1",
            "DELETE FROM repo_star_arrivals WHERE repo = $1",
        ] {
            sqlx::query(statement).bind(repo).execute(&mut *tx).await?;
        }
        rows.insert(&mut tx, repo).await?;
        let now = Utc::now();
        sqlx::query(
            "UPDATE repos SET stargazers_fetched_at = $1, stargazers_full_read_at = $1, \
                stargazers_complete = FALSE, \
                history_complete = TRUE, history_source = 'github_history', \
                star_count = GREATEST(star_count, $2), history_observed_count = $2, \
                history_hidden_stars = GREATEST(star_count - $2, 0), \
                history_coverage_start = $3, history_coverage_end = $1, \
                history_splice_at = NULL, history_splice_position = NULL, \
                archive_complete = FALSE, archive_cursor = NULL, archive_fetched_at = NULL, \
                archive_truncated_before = FALSE, missing = FALSE \
             WHERE repo = $4",
        )
        .bind(now)
        .bind(rows.total)
        .bind(rows.starred_on.first())
        .bind(repo)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(rows.total)
    }

    /// What a refresh needs to know about a published GitHub star history
    /// before it decides whether page 1 is enough: the stars stored on days
    /// before `before`, and when the whole history was last read. `None`
    /// unless the published series is a complete GitHub star history.
    pub async fn github_history_prefix(
        &self,
        repo: &str,
        before: NaiveDate,
    ) -> Result<Option<HistoryPrefix>> {
        let row: Option<(i64, Option<DateTime<Utc>>, i64)> = sqlx::query_as(
            "SELECT COALESCE(( \
                    SELECT SUM(days.stars)::BIGINT FROM repo_star_days days \
                    WHERE days.repo = repos.repo AND days.starred_on < $2 \
                ), 0), stargazers_full_read_at, history_hidden_stars \
             FROM repos \
             WHERE repo = $1 AND history_complete = TRUE AND missing = FALSE \
               AND history_source = 'github_history'",
        )
        .bind(repo)
        .bind(before.and_time(chrono::NaiveTime::MIN).and_utc())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(
            row.map(|(stars_before, full_read_at, hidden_stars)| HistoryPrefix {
                stars_before,
                full_read_at,
                hidden_stars,
            }),
        )
    }

    /// Replace only the days from `from` on, keeping every older day, and
    /// publish the result. The caller has proved with
    /// [`crate::star_history::tail_refresh_is_exact`] that the older days are
    /// unchanged; this writer re-checks inside its transaction that they are
    /// still the `stars_before` it proved that against, so a full write that
    /// lands in between makes this one fail instead of mixing two reads.
    ///
    /// Returns the new total, or `None` when the stored prefix moved and the
    /// caller must read the whole history instead.
    pub async fn put_repo_star_days_from(
        &self,
        repo: &str,
        from: NaiveDate,
        stars_before: i64,
        days: &[crate::star_history::StarDay],
    ) -> Result<Option<i64>> {
        anyhow::ensure!(
            days.iter().all(|day| day.day >= from),
            "a tail write only carries days from its window on"
        );
        let rows = DayRows::encode(days, stars_before)?;
        let from_at = from.and_time(chrono::NaiveTime::MIN).and_utc();

        let mut tx = self.db.pool.begin().await?;
        let current: Option<i64> = sqlx::query_scalar(
            "SELECT COALESCE(( \
                    SELECT SUM(days.stars)::BIGINT FROM repo_star_days days \
                    WHERE days.repo = repos.repo AND days.starred_on < $2 \
                ), 0) \
             FROM repos \
             WHERE repo = $1 AND history_complete = TRUE AND missing = FALSE \
               AND history_source = 'github_history' \
             FOR UPDATE",
        )
        .bind(repo)
        .bind(from_at)
        .fetch_optional(&mut *tx)
        .await?;
        if current != Some(stars_before) {
            tx.rollback().await?;
            return Ok(None);
        }
        sqlx::query("DELETE FROM repo_star_days WHERE repo = $1 AND starred_on >= $2")
            .bind(repo)
            .bind(from_at)
            .execute(&mut *tx)
            .await?;
        rows.insert(&mut tx, repo).await?;
        let total = stars_before.saturating_add(rows.total);
        let now = Utc::now();
        sqlx::query(
            "UPDATE repos SET stargazers_fetched_at = $1, history_coverage_end = $1, \
                star_count = GREATEST(star_count, $2), history_observed_count = $2 \
             WHERE repo = $3",
        )
        .bind(now)
        .bind(total)
        .bind(repo)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(total))
    }

    /// All the single-row `repos` fields the non-blocking analyze path
    /// needs, fetched in ONE query instead of the five separate single-row
    /// SELECTs the path used to issue (`repo_is_missing`,
    /// `repo_stargazers_fresh_within`, `get_repo_star_count`,
    /// `get_repo_created_at`, and the `get_repo_view_count` inside
    /// `enqueue_fetch`). They all hit the same `repos` row, so folding them
    /// removes four round-trips per `/analyze` request — which matters under
    /// the browser-extension's per-page-view volume. The actual stargazer
    /// rows still come from a separate `repo_stargazers` read. Returns
    /// `None` when the repo row doesn't exist (truly cold).
    pub async fn get_repo_summary(&self, repo: &str) -> Result<Option<RepoSummary>> {
        let row = sqlx::query_as::<_, RepoSummary>(
            "SELECT missing, github_id, history_complete AS stargazers_complete, \
                    CASE WHEN history_source = 'github_history' THEN stargazers_fetched_at \
                         ELSE COALESCE(archive_fetched_at, stargazers_fetched_at) END \
                        AS stargazers_fetched_at, \
                    metadata_fetched_at, star_count, history_source, \
                    history_observed_count, history_coverage_start, history_coverage_end, \
                    history_splice_at, \
                    created_at, description, archived, pushed_at, updated_at, default_branch, \
                    license_spdx, topics, has_issues, has_discussions, has_pages, \
                    is_template, subscribers_count, open_issues_count, view_count, moved_to \
             FROM repos WHERE repo = $1",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    /// Whether this repo's stargazer set is complete (the read-side
    /// completeness flag). Cheap single-column read — used by the
    /// non-blocking analyze path to decide between "serve cached history"
    /// and "enqueue + return pending" without loading the rows.
    pub async fn repo_stargazers_complete(&self, repo: &str) -> Result<bool> {
        let complete: Option<bool> = sqlx::query_scalar(
            "SELECT history_complete FROM repos \
             WHERE repo = $1 AND missing = FALSE \
               AND metadata_fetched_at IS NOT NULL",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(complete == Some(true))
    }

    /// True iff the history needs no refresh: GitHub's star history read
    /// within `ttl`. Every other source is stale, for the reason
    /// [`RepoSummary::stargazers_fresh_within`] gives.
    pub async fn repo_stargazers_fresh_within(
        &self,
        repo: &str,
        ttl: chrono::Duration,
    ) -> Result<bool> {
        let row: Option<(bool, Option<DateTime<Utc>>, Option<String>)> = sqlx::query_as(
            "SELECT history_complete, stargazers_fetched_at, history_source \
             FROM repos WHERE repo = $1 AND missing = FALSE \
               AND metadata_fetched_at IS NOT NULL",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(match row {
            Some((true, Some(fetched_at), Some(source))) if source == HISTORY_SOURCE_DAILY => {
                Utc::now() - fetched_at < ttl
            }
            _ => false,
        })
    }

    /// The cached authoritative star count for a repo. Reads the
    /// denormalized `star_count` column (set whenever the stargazer set is
    /// written or metadata refreshed) so a pending analyze can surface a
    /// best-effort total without loading every stargazer row. Returns
    /// `None` when nothing is cached yet.
    pub async fn get_repo_star_count(&self, repo: &str) -> Result<Option<i64>> {
        let n: Option<i64> = sqlx::query_scalar(
            "SELECT star_count FROM repos \
             WHERE repo = $1 AND missing = FALSE \
               AND metadata_fetched_at IS NOT NULL",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?
        .flatten();
        Ok(n)
    }

    /// Best-effort popularity bump: increment `view_count` and stamp
    /// `last_viewed_at`. Called off the request latency path (fire-and-
    /// forget) from `/api/ext/ping` and analyze. Creates the row if the
    /// repo is otherwise unknown so a never-fetched repo still accrues
    /// popularity (which then drives queue priority).
    pub async fn record_repo_view(&self, repo: &str) -> Result<()> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO repos (repo, view_count, last_viewed_at) VALUES ($1, 1, $2) \
             ON CONFLICT (repo) DO UPDATE SET \
                view_count = repos.view_count + 1, last_viewed_at = EXCLUDED.last_viewed_at",
        )
        .bind(repo)
        .bind(now)
        .execute(&self.db.pool)
        .await
        .context("record_repo_view")?;
        Ok(())
    }

    /// Current popularity counter for a repo (0 if unknown). Used as the
    /// star-fetch queue priority when a repo is enqueued.
    pub async fn get_repo_view_count(&self, repo: &str) -> Result<i64> {
        let n: Option<i64> = sqlx::query_scalar("SELECT view_count FROM repos WHERE repo = $1")
            .bind(repo)
            .fetch_optional(&self.db.pool)
            .await?;
        Ok(n.unwrap_or(0))
    }

    /// Read the cached repo creation date. Returns `None` if metadata
    /// hasn't been fetched yet — the caller surfaces `created_at: null`
    /// to the UI rather than blocking.
    pub async fn get_repo_created_at(&self, repo: &str) -> Result<Option<DateTime<Utc>>> {
        let row: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT created_at FROM repos WHERE repo = $1")
                .bind(repo)
                .fetch_optional(&self.db.pool)
                .await?
                .flatten();
        Ok(row)
    }

    /// Read the cached repo fork count. Returns `None` if metadata hasn't
    /// been fetched yet — the usage endpoint surfaces `forks: 0` in that
    /// case (the count is best-effort, never blocks the request).
    pub async fn get_repo_forks(&self, repo: &str) -> Result<Option<i64>> {
        let row: Option<i64> = sqlx::query_scalar("SELECT forks_count FROM repos WHERE repo = $1")
            .bind(repo)
            .fetch_optional(&self.db.pool)
            .await?
            .flatten();
        Ok(row)
    }

    /// Persist the complete retained public-metadata snapshot in one
    /// statement. A reader sees either the previous snapshot or the new one;
    /// `metadata_fetched_at` is never stamped before its sibling fields.
    pub async fn put_repo_metadata(&self, repo: &str, metadata: &RepoMetadata) -> Result<()> {
        anyhow::ensure!(
            !metadata.private,
            "refusing to persist private repository metadata"
        );
        let now = Utc::now();
        let github_id = metadata.id.and_then(|value| i64::try_from(value).ok());
        let stars = i64::try_from(metadata.stargazers_count).unwrap_or(i64::MAX);
        let forks = i64::try_from(metadata.forks_count).unwrap_or(i64::MAX);
        let subscribers = i64::try_from(metadata.subscribers_count).unwrap_or(i64::MAX);
        let open_issues = i64::try_from(metadata.open_issues_count).unwrap_or(i64::MAX);
        let license_spdx = metadata
            .license
            .as_ref()
            .and_then(|license| license.spdx_id.as_deref());
        sqlx::query(
            "INSERT INTO repos \
                (repo, github_id, star_count, forks_count, created_at, archived, \
                 pushed_at, updated_at, default_branch, license_spdx, topics, \
                 has_issues, has_discussions, has_pages, is_template, \
                 subscribers_count, open_issues_count, metadata_fetched_at, language, \
                 description, moved_to) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, \
                     $13, $14, $15, $16, $17, $18, $19, $20, $21) \
             ON CONFLICT (repo) DO UPDATE SET \
                github_id = COALESCE(EXCLUDED.github_id, repos.github_id), \
                star_count = EXCLUDED.star_count, \
                forks_count = EXCLUDED.forks_count, \
                created_at = COALESCE(EXCLUDED.created_at, repos.created_at), \
                archived = EXCLUDED.archived, \
                pushed_at = EXCLUDED.pushed_at, \
                updated_at = EXCLUDED.updated_at, \
                default_branch = EXCLUDED.default_branch, \
                license_spdx = EXCLUDED.license_spdx, \
                topics = EXCLUDED.topics, \
                has_issues = EXCLUDED.has_issues, \
                has_discussions = EXCLUDED.has_discussions, \
                has_pages = EXCLUDED.has_pages, \
                is_template = EXCLUDED.is_template, \
                subscribers_count = EXCLUDED.subscribers_count, \
                open_issues_count = EXCLUDED.open_issues_count, \
                metadata_fetched_at = EXCLUDED.metadata_fetched_at, \
                language = EXCLUDED.language, \
                description = EXCLUDED.description, \
                moved_to = EXCLUDED.moved_to, \
                missing = FALSE",
        )
        .bind(repo)
        .bind(github_id)
        .bind(stars)
        .bind(forks)
        .bind(metadata.created_at)
        .bind(metadata.archived)
        .bind(metadata.pushed_at)
        .bind(metadata.updated_at)
        .bind(metadata.default_branch.as_deref())
        .bind(license_spdx)
        .bind(&metadata.topics)
        .bind(metadata.has_issues)
        .bind(metadata.has_discussions)
        .bind(metadata.has_pages)
        .bind(metadata.is_template)
        .bind(subscribers)
        .bind(open_issues)
        .bind(now)
        .bind(metadata.language.as_deref())
        .bind(
            metadata
                .description
                .as_deref()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(|text| text.chars().take(500).collect::<String>()),
        )
        .bind(
            metadata
                .full_name
                .as_deref()
                .map(str::to_ascii_lowercase)
                .filter(|current| !current.eq_ignore_ascii_case(repo)),
        )
        .execute(&self.db.pool)
        .await
        .context("put_repo_metadata")?;
        Ok(())
    }

    /// Read a cached external-usage blob if it exists and was fetched
    /// within `ttl`. Returns the stored (already-normalized) JSON string
    /// plus its age-freshness flag. `None` means "no usable row" — the
    /// caller should fetch. A stale row (older than `ttl`) is returned via
    /// [`get_usage_any`] so the caller can fall back to it if the refresh
    /// fails.
    pub async fn get_usage_fresh(
        &self,
        source: &str,
        package: &str,
        ttl: chrono::Duration,
    ) -> Result<Option<String>> {
        let row: Option<(String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT body, fetched_at FROM usage_cache WHERE source = $1 AND package = $2",
        )
        .bind(source)
        .bind(package)
        .fetch_optional(&self.db.pool)
        .await?;
        match row {
            Some((body, fetched_at)) if Utc::now() - fetched_at < ttl => Ok(Some(body)),
            _ => Ok(None),
        }
    }

    /// Read a cached external-usage blob regardless of age. Used as the
    /// graceful-degradation fallback when a live refresh errors/times out:
    /// stale data beats a missing source.
    pub async fn get_usage_any(&self, source: &str, package: &str) -> Result<Option<String>> {
        let body: Option<String> =
            sqlx::query_scalar("SELECT body FROM usage_cache WHERE source = $1 AND package = $2")
                .bind(source)
                .bind(package)
                .fetch_optional(&self.db.pool)
                .await?;
        Ok(body)
    }

    /// Upsert a normalized external-usage blob with the current timestamp.
    pub async fn put_usage(&self, source: &str, package: &str, body: &str) -> Result<()> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO usage_cache (source, package, body, fetched_at) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (source, package) DO UPDATE SET \
                body = EXCLUDED.body, fetched_at = EXCLUDED.fetched_at",
        )
        .bind(source)
        .bind(package)
        .bind(body)
        .bind(now)
        .execute(&self.db.pool)
        .await
        .context("put_usage")?;
        Ok(())
    }

    /// Count repos that have real cached star history (the candidates for
    /// the programmatic sitemap). Matches the row set returned by
    /// [`list_sitemap_repos`] so the caller can paginate accurately.
    pub async fn count_sitemap_repos(&self) -> Result<i64> {
        let sql = format!("SELECT COUNT(*) FROM repos WHERE {SITEMAP_ELIGIBLE_SQL}");
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&self.db.pool)
            .await?;
        Ok(n)
    }

    /// A page of repos with real cached star history, for the programmatic
    /// sitemap, in [`SITEMAP_ORDER_SQL`]. `updated_at` is the most recent of the
    /// archive, stargazer and metadata fetch timestamps.
    pub async fn list_sitemap_repos(&self, limit: i64, offset: i64) -> Result<Vec<SitemapRepo>> {
        let sql = format!(
            "SELECT repo, star_count, topics, {SITEMAP_UPDATED_AT_SQL} AS updated_at \
             FROM repos \
             WHERE {SITEMAP_ELIGIBLE_SQL} \
             ORDER BY {SITEMAP_ORDER_SQL} \
             LIMIT $1 OFFSET $2"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.db.pool)
            .await?;
        rows.into_iter()
            .map(|row| {
                Ok(SitemapRepo {
                    slug: row.try_get("repo")?,
                    stars: row.try_get("star_count")?,
                    topics: row.try_get("topics")?,
                    updated_at: row.try_get("updated_at")?,
                })
            })
            .collect()
    }

    /// Tombstone a repo GitHub reports as 404 (private/deleted/typo). Sets
    /// `repos.missing = TRUE` so the analyze + ext-ping enqueue paths
    /// short-circuit instead of re-enqueuing a dead repo on every page view.
    /// Idempotent; creates the row if absent.
    pub async fn mark_repo_missing(&self, repo: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO repos (repo, missing) VALUES ($1, TRUE) \
             ON CONFLICT (repo) DO UPDATE SET missing = TRUE",
        )
        .bind(repo)
        .execute(&self.db.pool)
        .await
        .context("mark_repo_missing")?;
        Ok(())
    }

    /// Whether a repo is tombstoned as missing (404). Read by the
    /// non-blocking analyze + ext-ping paths to avoid re-enqueuing a dead
    /// repo. Returns `false` for unknown repos (never fetched).
    pub async fn repo_is_missing(&self, repo: &str) -> Result<bool> {
        let missing: Option<bool> = sqlx::query_scalar("SELECT missing FROM repos WHERE repo = $1")
            .bind(repo)
            .fetch_optional(&self.db.pool)
            .await?;
        Ok(missing == Some(true))
    }

    // Login repository lists

    /// Meta row for a login's cached public-repos list. One read gives the
    /// caller everything the freshness/tombstone decision needs; the rows
    /// themselves come from [`get_login_repos`]. Returns `None` when the
    /// login has never been fetched.
    pub async fn get_login_repos_meta(&self, login: &str) -> Result<Option<LoginReposMeta>> {
        /// `(fetched_at, complete, missing, account_type, public_repos,
        /// list_truncated)` in the order the statement selects them.
        type MetaRow = (
            Option<DateTime<Utc>>,
            bool,
            bool,
            Option<String>,
            Option<i64>,
            bool,
        );
        let row: Option<MetaRow> = sqlx::query_as(
            "SELECT fetched_at, complete, missing, account_type, public_repos, list_truncated \
             FROM login_repo_lists WHERE login = $1",
        )
        .bind(login)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row.map(
            |(fetched_at, complete, missing, account_type, public_repos, list_truncated)| {
                LoginReposMeta {
                    fetched_at,
                    complete,
                    missing,
                    account_kind: account_type
                        .as_deref()
                        .map(crate::github::AccountKind::parse),
                    public_repos,
                    list_truncated,
                }
            },
        ))
    }

    /// Cached `(repo_slug, stars)` list for a login, in rank order (stars
    /// descending at fetch time). Returns `None` unless the list is
    /// `complete` — readers never trust partial data, the same invariant
    /// as [`get_repo_stargazers`]. Freshness (TTL) is the caller's concern
    /// via [`get_login_repos_meta`]; a stale-but-complete list is still
    /// readable so callers can degrade to it when a refresh fails.
    pub async fn get_login_repos(&self, login: &str) -> Result<Option<Vec<(String, i64)>>> {
        let complete: Option<bool> =
            sqlx::query_scalar("SELECT complete FROM login_repo_lists WHERE login = $1")
                .bind(login)
                .fetch_optional(&self.db.pool)
                .await?;
        if complete != Some(true) {
            return Ok(None);
        }
        let rows =
            sqlx::query("SELECT repo, stars FROM login_repos WHERE login = $1 ORDER BY rank, repo")
                .bind(login)
                .fetch_all(&self.db.pool)
                .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let repo: String = row.try_get("repo")?;
            let stars: i64 = row.try_get("stars")?;
            out.push((repo, stars));
        }
        Ok(Some(out))
    }

    /// Atomically replace a login's cached repo list and mark it complete.
    /// Single transaction, same contract as [`put_repo_stargazers`]: the
    /// visible state is always either the previous complete list or the new
    /// one — never a mix — and a failure mid-write rolls everything back
    /// (including the `complete = FALSE` reset), so no reader ever sees a
    /// half-replaced set. Also clears any `missing` tombstone (a successful
    /// fetch is positive evidence the login exists). Rank is the input
    /// order (callers pass stars-descending).
    pub async fn put_login_repos(
        &self,
        login: &str,
        repos: &[(String, i64)],
        facts: LoginListFacts,
    ) -> Result<()> {
        let now = Utc::now();
        let mut tx = self.db.pool.begin().await?;
        sqlx::query(
            "INSERT INTO login_repo_lists \
                 (login, fetched_at, complete, missing, \
                  account_type, public_repos, list_truncated) \
             VALUES ($1, $2, FALSE, FALSE, $3, $4, $5) \
             ON CONFLICT (login) DO UPDATE SET \
                fetched_at = EXCLUDED.fetched_at, complete = FALSE, missing = FALSE, \
                account_type = EXCLUDED.account_type, \
                public_repos = EXCLUDED.public_repos, \
                list_truncated = EXCLUDED.list_truncated",
        )
        .bind(login)
        .bind(now)
        .bind(facts.kind.as_str())
        .bind(facts.public_repos)
        .bind(facts.truncated)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM login_repos WHERE login = $1")
            .bind(login)
            .execute(&mut *tx)
            .await?;
        // One statement, not one per repo: a cold organization writes the
        // whole capped list, and per-row round trips dominated that write.
        let slugs: Vec<&str> = repos.iter().map(|(repo, _)| repo.as_str()).collect();
        let stars: Vec<i64> = repos.iter().map(|(_, stars)| *stars).collect();
        let ranks: Vec<i64> = (0..repos.len() as i64).collect();
        sqlx::query(
            "INSERT INTO login_repos (login, repo, stars, rank) \
             SELECT $1, entry.repo, entry.stars, entry.rank \
             FROM UNNEST($2::text[], $3::bigint[], $4::bigint[]) \
                  AS entry(repo, stars, rank)",
        )
        .bind(login)
        .bind(&slugs)
        .bind(&stars)
        .bind(&ranks)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE login_repo_lists SET complete = TRUE WHERE login = $1")
            .bind(login)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Tombstone a login GitHub reports as 404. Clears the cached rows and
    /// the `complete` flag in the same transaction and stamps `fetched_at`,
    /// so the tombstone is honored for one TTL and then re-checked (unlike
    /// the forever-tombstone on `repos.missing` — accounts get renamed and
    /// recreated). Idempotent.
    pub async fn mark_login_missing(&self, login: &str) -> Result<()> {
        let now = Utc::now();
        let mut tx = self.db.pool.begin().await?;
        sqlx::query(
            "INSERT INTO login_repo_lists \
                 (login, fetched_at, complete, missing, \
                  account_type, public_repos, list_truncated) \
             VALUES ($1, $2, FALSE, TRUE, NULL, NULL, FALSE) \
             ON CONFLICT (login) DO UPDATE SET \
                fetched_at = EXCLUDED.fetched_at, complete = FALSE, missing = TRUE, \
                account_type = NULL, public_repos = NULL, list_truncated = FALSE",
        )
        .bind(login)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM login_repos WHERE login = $1")
            .bind(login)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Claim the next account that owns one of the first `pages` repositories
    /// of the sitemap order and was never listed, in that order. `None` when
    /// every such account is listed, tombstoned or claimed.
    ///
    /// The claim is a row that is neither complete nor missing. No reader
    /// serves it, two workers cannot take the same account, and an account
    /// whose read failed is free again once its claim is older than
    /// `claimed_before`.
    pub async fn claim_unlisted_owner(
        &self,
        pages: i64,
        claimed_before: DateTime<Utc>,
    ) -> Result<Option<String>> {
        let sql = format!(
            "INSERT INTO login_repo_lists (login, fetched_at) \
             SELECT page.owner, NOW() \
             FROM (SELECT split_part(repo, '/', 1) AS owner, \
                          ROW_NUMBER() OVER (ORDER BY {SITEMAP_ORDER_SQL}) AS place \
                   FROM repos \
                   WHERE {SITEMAP_ELIGIBLE_SQL} \
                   ORDER BY place \
                   LIMIT $1) page \
             LEFT JOIN login_repo_lists listed ON listed.login = page.owner \
             WHERE listed.login IS NULL \
                OR (NOT listed.complete AND NOT listed.missing \
                    AND COALESCE(listed.fetched_at, '-infinity') < $2) \
             ORDER BY page.place \
             LIMIT 1 \
             ON CONFLICT (login) DO UPDATE SET fetched_at = EXCLUDED.fetched_at \
             WHERE NOT login_repo_lists.complete AND NOT login_repo_lists.missing \
               AND COALESCE(login_repo_lists.fetched_at, '-infinity') < $2 \
             RETURNING login"
        );
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(pages)
            .bind(claimed_before)
            .fetch_optional(&self.db.pool)
            .await
            .context("claim_unlisted_owner")
    }

    /// True iff repo metadata has been fetched within the given TTL.
    /// Lets the metadata-refresh path skip recently-fetched repos.
    pub async fn repo_metadata_fresh_within(
        &self,
        repo: &str,
        ttl: chrono::Duration,
    ) -> Result<bool> {
        let row: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT metadata_fetched_at FROM repos \
             WHERE repo = $1 AND missing = FALSE",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?
        .flatten();
        let Some(parsed) = row else { return Ok(false) };
        Ok(Utc::now() - parsed < ttl)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DateTime, NaiveDate, PLATFORM_ACTIVITY_SQL, SITE_REPO_PAGES, SITEMAP_ORDER_SQL, Utc,
    };

    #[test]
    fn site_repo_pages_is_the_limit_of_the_site_build() {
        let workflow = include_str!("../../.github/workflows/deploy-site.yml");
        assert!(workflow.contains(&format!("STATIC_REPO_LIMIT: \"{SITE_REPO_PAGES}\"")));
    }

    // The cache functions require a live Postgres pool, so they're
    // exercised by integration smoke tests rather than unit tests here.
    // What we *can* assert without a DB is the read-side completeness
    // invariant by construction: `get_repo_stargazers` early-returns
    // `None` unless `history_complete` is `true` (see the
    // `complete != Some(true)` guard above), and `put_repo_star_days`
    // flips that flag only inside the committing transaction. Those two
    // properties are what the rest of the system trusts; any change to
    // them should be paired with a regression test against a test DB.
    #[test]
    fn completeness_guard_is_documented() {
        // Placeholder to keep the module's test surface present and make
        // the invariant visible to future editors. The real coverage is
        // the `complete != Some(true)` guard in `get_repo_stargazers`.
    }

    #[test]
    fn platform_activity_is_postgres_only_and_excludes_tombstones() {
        assert!(PLATFORM_ACTIVITY_SQL.contains("NOT r.missing"));
        assert!(PLATFORM_ACTIVITY_SQL.contains("r.metadata_fetched_at IS NOT NULL"));
        assert!(PLATFORM_ACTIVITY_SQL.contains("r.history_complete"));
        assert!(PLATFORM_ACTIVITY_SQL.contains("h.last_analyzed_at IS NOT NULL"));
        assert!(PLATFORM_ACTIVITY_SQL.contains("ORDER BY r.last_viewed_at DESC"));
        assert!(!PLATFORM_ACTIVITY_SQL.to_ascii_lowercase().contains("actor"));
    }

    /// The activity pulse is polled by every open landing page. Both halves
    /// of its bounded plan are load-bearing: the star-window predicate makes
    /// the per-repo counts index range scans instead of reads of a
    /// repository's entire star history, and `idx_repos_last_viewed` makes
    /// the outer scan ordered so the LATERAL runs only for the returned rows.
    /// Without them this single query reads the whole star corpus per request.
    #[test]
    fn platform_activity_counts_are_bounded_to_the_reported_window() {
        assert!(
            PLATFORM_ACTIVITY_SQL.contains("stars.starred_at >= NOW() - INTERVAL '30 days'"),
            "the LATERAL must bound its scan to the widest window it reports"
        );
    }

    /// Refresh times change on every sweep. An order that reads one publishes a
    /// different set of static pages at every build.
    #[test]
    fn sitemap_order_does_not_follow_refresh_times() {
        for column in ["fetched_at", "updated_at", "last_viewed_at", "pushed_at"] {
            assert!(!SITEMAP_ORDER_SQL.contains(column), "{column}");
        }
        assert!(SITEMAP_ORDER_SQL.ends_with("repo ASC"));
    }

    /// The activity query and the index that serves it live in different
    /// files; this is the assertion that keeps them together.
    #[test]
    fn platform_activity_has_its_ordering_index() {
        assert!(crate::db::schema_sql().contains("idx_repos_last_viewed"));
    }

    /// Only GitHub's star history is ever fresh, and only within the TTL.
    ///
    /// A frozen stargazer-list snapshot used to be permanently fresh, which
    /// was right while it was exact and current and became a trap once GitHub
    /// closed that list: nothing would ever refresh it. Archive and spliced
    /// series are approximate where GitHub's history is exact. All three must
    /// read as stale so every view and the background sweep move them onto it.
    #[test]
    fn only_a_recent_github_star_history_is_fresh() {
        let ttl = chrono::Duration::hours(6);
        let read = |source: &str, age: chrono::Duration| super::RepoSummary {
            stargazers_complete: true,
            stargazers_fetched_at: Some(Utc::now() - age),
            history_source: Some(source.to_string()),
            ..Default::default()
        };
        let recent = chrono::Duration::minutes(5);
        let old = chrono::Duration::days(30);
        assert!(read(super::HISTORY_SOURCE_DAILY, recent).stargazers_fresh_within(ttl));
        assert!(!read(super::HISTORY_SOURCE_DAILY, old).stargazers_fresh_within(ttl));
        for source in [
            super::HISTORY_SOURCE_EXACT,
            super::HISTORY_SOURCE_SPLICED,
            super::HISTORY_SOURCE_ARCHIVE,
        ] {
            assert!(
                !read(source, recent).stargazers_fresh_within(ttl),
                "{source} must be offered to GitHub's star history"
            );
        }
        let incomplete = super::RepoSummary {
            stargazers_complete: false,
            ..read(super::HISTORY_SOURCE_DAILY, recent)
        };
        assert!(!incomplete.stargazers_fresh_within(ttl));
    }

    /// Approximate is a property of the whole series: a spliced one is exact
    /// up to its boundary and public star actions after it, and any surface
    /// that reports it as exact is over-claiming about its tail.
    #[test]
    fn spliced_series_report_as_approximate() {
        let with = |source: Option<&str>| super::RepoSummary {
            history_source: source.map(str::to_string),
            ..Default::default()
        };
        assert!(with(Some(super::HISTORY_SOURCE_SPLICED)).history_is_approximate());
        assert!(with(Some(super::HISTORY_SOURCE_ARCHIVE)).history_is_approximate());
        assert!(!with(Some(super::HISTORY_SOURCE_EXACT)).history_is_approximate());
        assert!(!with(Some(super::HISTORY_SOURCE_DAILY)).history_is_approximate());
        assert!(!with(None).history_is_approximate());
    }

    /// The boundary column can outlive the source that gave it meaning: a row
    /// written by an older release may carry a splice instant under another
    /// source. Publishing the raw column would date a
    /// join the series no longer has, on the one surface whose entire job is
    /// stating where the method changed.
    #[test]
    fn the_splice_instant_is_published_only_while_the_series_is_spliced() {
        let at = DateTime::<Utc>::from_timestamp(1_784_000_836, 0).expect("valid instant");
        let with = |source: &str| super::RepoSummary {
            history_source: Some(source.to_string()),
            history_splice_at: Some(at),
            ..Default::default()
        };
        assert_eq!(
            with(super::HISTORY_SOURCE_SPLICED).history_splice_at_if_spliced(),
            Some(at)
        );
        assert_eq!(
            with(super::HISTORY_SOURCE_EXACT).history_splice_at_if_spliced(),
            None
        );
        assert_eq!(
            with(super::HISTORY_SOURCE_ARCHIVE).history_splice_at_if_spliced(),
            None
        );
        assert_eq!(
            super::RepoSummary {
                history_source: Some(super::HISTORY_SOURCE_SPLICED.to_string()),
                ..Default::default()
            }
            .history_splice_at_if_spliced(),
            None
        );
    }

    /// End to end against Postgres: a spliced row left by an older release
    /// still reads as one ordered series. Every exact point through the
    /// boundary, archive activity only strictly after it, and no duplicated or
    /// lost point where the two meet.
    #[tokio::test]
    async fn a_legacy_spliced_series_reads_as_one_ordered_series() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let cache = super::Cache::new(db.clone());
        let repo = format!("gitdebt-splice-test/{}", std::process::id());
        let at = |day: u32, hour: u32| {
            chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 7, day, hour, 0, 0).unwrap()
        };
        let boundary = at(20, 12);

        cleanup_splice_fixture(&db, &repo).await;
        sqlx::query(
            "INSERT INTO repos (repo, github_id, star_count, metadata_fetched_at, \
                stargazers_complete, history_complete, history_source, \
                history_splice_at, history_splice_position) \
             VALUES ($1, 4242, 3, NOW(), TRUE, TRUE, 'spliced', $2, 3)",
        )
        .bind(&repo)
        .bind(boundary)
        .execute(&db.pool)
        .await
        .unwrap();
        let exact: Vec<(i64, DateTime<Utc>)> = vec![(1, at(1, 0)), (2, at(10, 0)), (3, boundary)];
        for (position, starred_at) in &exact {
            sqlx::query(
                "INSERT INTO repo_stargazers (repo, position, starred_at) VALUES ($1, $2, $3)",
            )
            .bind(&repo)
            .bind(position)
            .bind(starred_at)
            .execute(&db.pool)
            .await
            .unwrap();
        }
        // The archive's own rows cover the whole history, including the part
        // the exact segment already describes, and one lands exactly ON the
        // boundary.
        let arrivals = [at(2, 0), at(11, 0), boundary, at(21, 9), at(22, 9)];
        for (index, starred_at) in arrivals.iter().enumerate() {
            sqlx::query(
                "INSERT INTO repo_star_arrivals (repo, position, source_event_id, starred_at) \
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(&repo)
            .bind(index as i64 + 1)
            .bind(format!("splice-{index}"))
            .bind(starred_at)
            .execute(&db.pool)
            .await
            .unwrap();
        }

        let series: Vec<(i64, DateTime<Utc>)> = sqlx::query_as(
            "SELECT position, starred_at FROM active_repo_star_history \
             WHERE repo = $1 ORDER BY position",
        )
        .bind(&repo)
        .fetch_all(&db.pool)
        .await
        .unwrap();
        // Exact through the boundary, archive strictly after it. The archive's
        // pre-boundary rows are dropped (the exact segment already counted
        // those stars) and its on-boundary row is dropped too: that is the
        // one instant both halves could otherwise claim.
        assert_eq!(
            series.iter().map(|(_, at)| *at).collect::<Vec<_>>(),
            vec![at(1, 0), at(10, 0), boundary, at(21, 9), at(22, 9)]
        );
        let positions: Vec<i64> = series.iter().map(|(position, _)| *position).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "position must stay a single strictly-increasing order: {positions:?}"
        );
        assert_eq!(
            cache.get_repo_stargazers(&repo).await.unwrap(),
            Some(series.iter().map(|(_, at)| *at).collect::<Vec<_>>()),
            "the completeness-gated reader serves the spliced series"
        );

        cleanup_splice_fixture(&db, &repo).await;
    }

    /// End to end against Postgres: GitHub's star history replaces whatever
    /// series a repository had, in one transaction, and the view expands it
    /// back into one row per star with a single increasing order.
    ///
    /// The fixture starts from the worst case the upgrade meets in production:
    /// a spliced repository, with exact rows, archive rows, a boundary and
    /// archive follow state. After the write none of that may survive, because
    /// a later writer could otherwise splice onto rows nobody reads.
    #[tokio::test]
    async fn github_star_history_replaces_every_other_series() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let cache = super::Cache::new(db.clone());
        let repo = format!("gitdebt-star-days-test/{}", std::process::id());
        let day = |d: u32| NaiveDate::from_ymd_opt(2026, 7, d).unwrap();
        let at = |d: u32| chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 7, d, 9, 0, 0).unwrap();

        cleanup_splice_fixture(&db, &repo).await;
        sqlx::query(
            "INSERT INTO repos (repo, github_id, star_count, metadata_fetched_at, \
                stargazers_complete, history_complete, history_source, missing, \
                history_splice_at, history_splice_position, archive_complete, \
                archive_cursor, archive_fetched_at) \
             VALUES ($1, 4343, 2, NOW(), TRUE, TRUE, 'spliced', TRUE, $2, 1, TRUE, \
                '2026-07-21', NOW())",
        )
        .bind(&repo)
        .bind(at(2))
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO repo_stargazers (repo, position, starred_at) VALUES ($1, 1, $2)")
            .bind(&repo)
            .bind(at(2))
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO repo_star_arrivals (repo, position, source_event_id, starred_at) \
             VALUES ($1, 1, 'days-test', $2)",
        )
        .bind(&repo)
        .bind(at(3))
        .execute(&db.pool)
        .await
        .unwrap();

        let days = vec![
            crate::star_history::StarDay {
                day: day(1),
                stars: 2,
            },
            crate::star_history::StarDay {
                day: day(4),
                stars: 1,
            },
            crate::star_history::StarDay {
                day: day(9),
                stars: 3,
            },
        ];
        let before = Utc::now();
        assert_eq!(cache.put_repo_star_days(&repo, &days).await.unwrap(), 6);

        type Row = (
            Option<String>,
            bool,
            bool,
            bool,
            Option<i64>,
            Option<i64>,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
            bool,
            Option<DateTime<Utc>>,
        );
        let row: Row = sqlx::query_as(
            "SELECT history_source, history_complete, stargazers_complete, missing, \
                    star_count, history_observed_count, history_coverage_start, \
                    history_coverage_end, history_splice_at, archive_complete, \
                    archive_fetched_at \
             FROM repos WHERE repo = $1",
        )
        .bind(&repo)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(row.0.as_deref(), Some(super::HISTORY_SOURCE_DAILY));
        assert!(row.1, "the series is readable");
        assert!(!row.2, "no stargazer-list snapshot remains");
        assert!(!row.3, "a successful read clears a stale tombstone");
        assert_eq!((row.4, row.5), (Some(6), Some(6)));
        assert_eq!(row.6, Some(at(1) - chrono::Duration::hours(9)));
        assert!(
            row.7.is_some_and(|end| end >= before),
            "coverage runs to the read, not to the last starred day"
        );
        assert_eq!(row.8, None, "no splice boundary survives");
        assert!(
            !row.9 && row.10.is_none(),
            "no archive follow state survives"
        );

        for table in ["repo_stargazers", "repo_star_arrivals"] {
            let left: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT COUNT(*) FROM {table} WHERE repo = $1"
            )))
            .bind(&repo)
            .fetch_one(&db.pool)
            .await
            .unwrap();
            assert_eq!(left, 0, "{table} rows are superseded");
        }

        let series: Vec<(i64, DateTime<Utc>)> = sqlx::query_as(
            "SELECT position, starred_at FROM active_repo_star_history \
             WHERE repo = $1 ORDER BY position",
        )
        .bind(&repo)
        .fetch_all(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            series
                .iter()
                .map(|(position, _)| *position)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6],
            "one row per star, numbered on from earlier days"
        );
        let midnight = |d: u32| at(d) - chrono::Duration::hours(9);
        assert_eq!(
            series.iter().map(|(_, at)| *at).collect::<Vec<_>>(),
            vec![
                midnight(1),
                midnight(1),
                midnight(4),
                midnight(9),
                midnight(9),
                midnight(9)
            ]
        );

        // A refresh replaces the days whole: an unstar on an old day lowers
        // that day, it does not leave the earlier count behind.
        let refreshed = vec![
            crate::star_history::StarDay {
                day: day(1),
                stars: 1,
            },
            crate::star_history::StarDay {
                day: day(9),
                stars: 3,
            },
            crate::star_history::StarDay {
                day: day(12),
                stars: 1,
            },
        ];
        assert_eq!(
            cache.put_repo_star_days(&repo, &refreshed).await.unwrap(),
            5
        );
        let deltas = crate::export::load_day_deltas(&db, &repo).await.unwrap();
        assert_eq!(deltas, vec![(day(1), 1), (day(9), 3), (day(12), 1)]);
        assert!(
            cache
                .repo_stargazers_fresh_within(&repo, chrono::Duration::hours(6))
                .await
                .unwrap()
        );

        // A malformed series never reaches the table.
        let descending = vec![refreshed[1], refreshed[0]];
        assert!(cache.put_repo_star_days(&repo, &descending).await.is_err());
        assert_eq!(
            crate::export::load_day_deltas(&db, &repo)
                .await
                .unwrap()
                .len(),
            3,
            "a rejected write leaves the previous series intact"
        );

        cleanup_splice_fixture(&db, &repo).await;
    }

    /// A page-1 refresh replaces only the days from its window on, numbers
    /// them after the kept prefix, and publishes the new total. A prefix that
    /// moved since it was measured makes the write refuse instead of mixing
    /// two reads.
    #[tokio::test]
    async fn tail_write_keeps_the_proved_prefix() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let cache = super::Cache::new(db.clone());
        let repo = format!("gitdebt-tail-test/{}", std::process::id());
        cleanup_splice_fixture(&db, &repo).await;
        let day = |d: u32| chrono::NaiveDate::from_ymd_opt(2026, 11, d).unwrap();
        let star = |d: u32, stars: i64| crate::star_history::StarDay { day: day(d), stars };

        cache
            .put_repo_star_days(&repo, &[star(1, 5), star(2, 3), star(9, 2)])
            .await
            .unwrap();
        // Not public metadata yet, but the prefix reader only needs the
        // published GitHub history.
        let prefix = cache
            .github_history_prefix(&repo, day(8))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(prefix.stars_before, 8);
        assert!(prefix.full_read_at.is_some());

        // The window lost the old day 9 star pair and gained new days.
        let total = cache
            .put_repo_star_days_from(&repo, day(8), 8, &[star(9, 4), star(10, 1)])
            .await
            .unwrap();
        assert_eq!(total, Some(13));
        let rows: Vec<(DateTime<Utc>, i32, i64)> = sqlx::query_as(
            "SELECT starred_on, stars, position_before FROM repo_star_days \
             WHERE repo = $1 ORDER BY starred_on",
        )
        .bind(&repo)
        .fetch_all(&db.pool)
        .await
        .unwrap();
        let rows: Vec<(chrono::NaiveDate, i32, i64)> = rows
            .into_iter()
            .map(|(at, stars, before)| (at.date_naive(), stars, before))
            .collect();
        assert_eq!(
            rows,
            vec![
                (day(1), 5, 0),
                (day(2), 3, 5),
                (day(9), 4, 8),
                (day(10), 1, 12)
            ]
        );
        let count: Option<i64> = sqlx::query_scalar("SELECT star_count FROM repos WHERE repo = $1")
            .bind(&repo)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(count, Some(13));

        // GitHub counts three stars that its history leaves out. The count
        // stays GitHub's, and the next refresh knows the difference.
        sqlx::query("UPDATE repos SET star_count = 16 WHERE repo = $1")
            .bind(&repo)
            .execute(&db.pool)
            .await
            .unwrap();
        cache
            .put_repo_star_days(&repo, &[star(1, 5), star(2, 3), star(9, 5)])
            .await
            .unwrap();
        let (count, observed): (i64, i64) =
            sqlx::query_as("SELECT star_count, history_observed_count FROM repos WHERE repo = $1")
                .bind(&repo)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!((count, observed), (16, 13));
        let prefix = cache
            .github_history_prefix(&repo, day(8))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((prefix.stars_before, prefix.hidden_stars), (8, 3));

        // A stale proof is refused and changes nothing.
        let refused = cache
            .put_repo_star_days_from(&repo, day(8), 7, &[star(9, 1)])
            .await
            .unwrap();
        assert_eq!(refused, None);
        let stored: i64 =
            sqlx::query_scalar("SELECT SUM(stars)::BIGINT FROM repo_star_days WHERE repo = $1")
                .bind(&repo)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(stored, 13);

        // Only a published GitHub history has a prefix to extend.
        sqlx::query("UPDATE repos SET history_source = 'gh_archive' WHERE repo = $1")
            .bind(&repo)
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            cache.github_history_prefix(&repo, day(8)).await.unwrap(),
            None
        );

        cleanup_splice_fixture(&db, &repo).await;
    }

    /// A repository's own description is stored with its public metadata,
    /// trimmed, and read back by the summary the report uses.
    #[tokio::test]
    async fn description_round_trips_with_metadata() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let cache = super::Cache::new(db.clone());
        let repo = format!("gitdebt-description-test/{}", std::process::id());
        cleanup_splice_fixture(&db, &repo).await;
        let metadata: crate::github::RepoMetadata = serde_json::from_value(serde_json::json!({
            "stargazers_count": 3,
            "forks_count": 0,
            "private": false,
            "description": "  A small tool.  "
        }))
        .unwrap();
        cache.put_repo_metadata(&repo, &metadata).await.unwrap();
        let summary = cache.get_repo_summary(&repo).await.unwrap().unwrap();
        assert_eq!(summary.description.as_deref(), Some("A small tool."));
        cleanup_splice_fixture(&db, &repo).await;
    }

    /// GitHub answers for a transferred repository under its old name too, and
    /// then says which name it has now.
    #[tokio::test]
    async fn a_moved_repository_keeps_its_current_name() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let cache = super::Cache::new(db.clone());
        let repo = format!("gitdebt-moved-test/{}", std::process::id());
        cleanup_splice_fixture(&db, &repo).await;
        for (answered, kept) in [
            ("New-Owner/Name".to_string(), Some("new-owner/name")),
            // Moved back, or the same name in another letter case.
            (repo.to_ascii_uppercase(), None),
        ] {
            let metadata = crate::github::RepoMetadata {
                full_name: Some(answered),
                ..Default::default()
            };
            cache.put_repo_metadata(&repo, &metadata).await.unwrap();
            let summary = cache.get_repo_summary(&repo).await.unwrap().unwrap();
            assert_eq!(summary.moved_to.as_deref(), kept);
        }
        cleanup_splice_fixture(&db, &repo).await;
    }

    async fn cleanup_splice_fixture(db: &crate::db::Db, repo: &str) {
        for statement in [
            "DELETE FROM repo_star_days WHERE repo = $1",
            "DELETE FROM repo_stargazers WHERE repo = $1",
            "DELETE FROM repo_star_arrivals WHERE repo = $1",
            "DELETE FROM repos WHERE repo = $1",
        ] {
            sqlx::query(statement)
                .bind(repo)
                .execute(&db.pool)
                .await
                .unwrap();
        }
    }
}
