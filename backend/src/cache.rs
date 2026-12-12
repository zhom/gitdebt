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
/// Approximate public star activity reconstructed from the GH Archive corpus.
pub const HISTORY_SOURCE_ARCHIVE: &str = "gh_archive";
/// The exact segment through `repos.history_splice_at`, then archive activity
/// strictly after it. Approximate in its tail and exact everywhere else, which
/// is why it is a third source rather than a flavour of either.
pub const HISTORY_SOURCE_SPLICED: &str = "spliced";

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArchiveStarEvent {
    pub source_event_id: Option<String>,
    pub starred_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ArchiveBackfillState {
    pub github_id: Option<i64>,
    pub cursor: Option<NaiveDate>,
    pub complete: bool,
    pub authoritative_total: Option<i64>,
    pub exact_history_complete: bool,
    /// `metadata_fetched_at IS NULL`. Every public read surface gates on
    /// that timestamp, so a repo with complete history but missing
    /// metadata is invisible until a metadata fetch heals it — the archive
    /// coordinator must not settle such a job without writing metadata.
    pub metadata_missing: bool,
}

type ArchiveBackfillRow = (
    Option<i64>,
    Option<NaiveDate>,
    bool,
    Option<i64>,
    bool,
    bool,
);

async fn upsert_archive_events(
    conn: &mut PgConnection,
    repo: &str,
    start_position: i64,
    items: &[ArchiveStarEvent],
) -> Result<()> {
    let positions: Vec<i64> = (0..items.len())
        .map(|index| start_position.saturating_add(index as i64))
        .collect();
    let source_event_ids: Vec<Option<String>> = items
        .iter()
        .map(|item| item.source_event_id.clone())
        .collect();
    let timestamps: Vec<DateTime<Utc>> = items.iter().map(|item| item.starred_at).collect();
    sqlx::query(
        "INSERT INTO repo_star_arrivals (repo, position, source_event_id, starred_at) \
         SELECT $1, events.position, events.source_event_id, events.starred_at \
         FROM UNNEST($2::BIGINT[], $3::TEXT[], $4::TIMESTAMPTZ[]) \
              AS events(position, source_event_id, starred_at) \
         ON CONFLICT DO NOTHING",
    )
    .bind(repo)
    .bind(positions)
    .bind(source_event_ids)
    .bind(timestamps)
    .execute(conn)
    .await?;
    Ok(())
}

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

/// Recently-viewed repositories with their 7/30-day star gains.
///
/// The `starred_at >= NOW() - INTERVAL '30 days'` bound inside the LATERAL is
/// not redundant with the per-row FILTERs: without it the subquery reads every
/// star row a repository has ever had, and the planner evaluates it for every
/// candidate row rather than only the ones the LIMIT returns. With the bound
/// (and `idx_repos_last_viewed` ordering the outer scan) both become bounded
/// index range scans. `NOW()` is stable within a statement, so rows outside
/// the window contribute 0 to both counters and the result is unchanged.
/// Which repositories the programmatic sitemap publishes. Shared by the page
/// query, the count, and the predicate of `idx_repos_sitemap`, which only
/// serves the query while all three agree.
pub(crate) const SITEMAP_ELIGIBLE_SQL: &str =
    "history_complete = TRUE AND missing = FALSE AND metadata_fetched_at IS NOT NULL";

/// The sitemap's `lastmod`, and the expression `idx_repos_sitemap` is built on.
pub(crate) const SITEMAP_UPDATED_AT_SQL: &str =
    "GREATEST(archive_fetched_at, stargazers_fetched_at, metadata_fetched_at)";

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
    /// writer could splice onto. The archive columns are reset with them: the
    /// hourly follower only advances archive-backed sources, so archive state
    /// left behind would describe a follow that has stopped.
    ///
    /// COVERAGE DATE is the instant of the read, not the last starred day. The
    /// history is complete through the moment GitHub answered, including any
    /// quiet stretch at its end; dating it by the last star would understate
    /// it for every repository that had a quiet week.
    ///
    /// A successful write is positive evidence the repository exists and is
    /// public, so it also clears a stale `missing` tombstone.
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
        // Serialize with the hourly follower and any other writer of this row.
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
                star_count = $2, history_observed_count = $2, \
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
        let row: Option<(i64, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT COALESCE(( \
                    SELECT SUM(days.stars)::BIGINT FROM repo_star_days days \
                    WHERE days.repo = repos.repo AND days.starred_on < $2 \
                ), 0), stargazers_full_read_at \
             FROM repos \
             WHERE repo = $1 AND history_complete = TRUE AND missing = FALSE \
               AND history_source = 'github_history'",
        )
        .bind(repo)
        .bind(before.and_time(chrono::NaiveTime::MIN).and_utc())
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row.map(|(stars_before, full_read_at)| HistoryPrefix {
            stars_before,
            full_read_at,
        }))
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
                star_count = $2, history_observed_count = $2 \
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
                    created_at, archived, pushed_at, updated_at, default_branch, \
                    license_spdx, topics, has_issues, has_discussions, has_pages, \
                    is_template, subscribers_count, open_issues_count, view_count \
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

    /// Read cached timestamps at or after `since`, regardless of completeness.
    /// The GH Archive refresh path uses this small overlap window to remove
    /// events it already stored without retaining actor identities or event
    /// payloads.
    pub async fn get_repo_stargazers_since(
        &self,
        repo: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<DateTime<Utc>>> {
        let rows = sqlx::query_scalar(
            "SELECT starred_at FROM active_repo_star_history \
             WHERE repo = $1 AND starred_at >= $2 ORDER BY starred_at, position",
        )
        .bind(repo)
        .bind(since)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    /// Durable state for a historical GH Archive backfill. `cursor` is the
    /// first day that has not yet been committed.
    pub async fn get_archive_backfill_state(
        &self,
        repo: &str,
    ) -> Result<Option<ArchiveBackfillState>> {
        let row: Option<ArchiveBackfillRow> = sqlx::query_as(
            "SELECT github_id, archive_cursor, archive_complete, star_count, \
                        stargazers_complete, metadata_fetched_at IS NULL \
                 FROM repos WHERE repo = $1",
        )
        .bind(repo)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row.map(
            |(
                github_id,
                cursor,
                complete,
                authoritative_total,
                exact_history_complete,
                metadata_missing,
            )| {
                ArchiveBackfillState {
                    github_id,
                    cursor,
                    complete,
                    authoritative_total,
                    exact_history_complete,
                    metadata_missing,
                }
            },
        ))
    }

    /// Settle the source of a completed archive backfill, and with it the
    /// splice boundary.
    ///
    /// Three cases, decided from the row's own state inside the writer's
    /// transaction rather than by the caller:
    ///
    ///   * The repository already carries a COMPLETE exact stargazer-list
    ///     snapshot. Replacing it with archive activity is a strict loss — the
    ///     exact curve is non-approximate, and the corpus lost most of its
    ///     WatchEvent volume in 2026, so the replacement would be both
    ///     approximate and badly undercounted over exactly the recent window
    ///     people look at. The exact rows are kept and the archive rows become
    ///     the tail: `spliced`, boundary at the exact segment's last star.
    ///   * No exact segment (or a partial one, which no reader may trust):
    ///     the ordinary cold-repository result, `gh_archive`, unchanged.
    ///   * Mid-backfill (`complete = FALSE`): the source is left exactly as it
    ///     was. That is what lets a repository being migrated keep serving its
    ///     old, complete, exact series until the last window lands — the
    ///     accumulating `repo_star_arrivals` rows are not selected by
    ///     `active_repo_star_history` while the source still says `github_api`.
    ///
    /// `history_complete` follows the same rule for the same reason: flipping
    /// it false mid-migration would blank a repository that is currently
    /// serving a complete series, so it only falls for sources whose rows the
    /// view is already selecting.
    const ARCHIVE_WINDOW_SETTLE_SQL: &str = "UPDATE repos SET archive_cursor = $1, \
            archive_complete = $2, \
            archive_fetched_at = CASE WHEN $2 THEN $3 ELSE archive_fetched_at END, \
            archive_truncated_before = TRUE, \
            history_complete = CASE \
                WHEN $2 THEN TRUE \
                WHEN repos.history_source = 'github_api' THEN repos.history_complete \
                ELSE FALSE END, \
            history_source = CASE \
                WHEN NOT $2 THEN repos.history_source \
                WHEN exact_segment.splice_at IS NOT NULL THEN 'spliced' \
                ELSE 'gh_archive' END, \
            history_splice_at = CASE \
                WHEN NOT $2 THEN repos.history_splice_at \
                WHEN exact_segment.splice_at IS NOT NULL THEN exact_segment.splice_at \
                ELSE NULL END, \
            history_splice_position = CASE \
                WHEN NOT $2 THEN repos.history_splice_position \
                WHEN exact_segment.splice_at IS NOT NULL THEN exact_segment.splice_position \
                ELSE NULL END, \
            missing = FALSE \
         FROM ( \
             SELECT MAX(stars.starred_at) AS splice_at, \
                    MAX(stars.position) AS splice_position \
             FROM repo_stargazers stars \
             JOIN repos exact_repo ON exact_repo.repo = stars.repo \
             WHERE stars.repo = $4 AND exact_repo.stargazers_complete \
         ) AS exact_segment \
         WHERE repos.repo = $4";

    /// Restate a repository's provenance from the series a reader actually
    /// gets. Runs after [`Self::ARCHIVE_WINDOW_SETTLE_SQL`] in the same
    /// transaction, because it reads `active_repo_star_history` and therefore
    /// needs the new `history_source` and boundary to already be in place — a
    /// subquery inside the settle statement would still see the old row.
    ///
    /// Reading the view rather than `repo_star_arrivals` is what keeps these
    /// three figures true for a splice: that table holds the archive's full
    /// history back to 2011, but a spliced series uses only the part after the
    /// boundary. Counting the table would inflate the event count and drag
    /// COVERAGE START back to a date the published series does not begin on.
    const ARCHIVE_WINDOW_PROVENANCE_SQL: &str = "UPDATE repos SET \
            history_observed_count = series.observed, \
            history_coverage_start = series.coverage_start, \
            history_coverage_end = series.coverage_end \
         FROM ( \
             SELECT COUNT(*)::BIGINT AS observed, \
                    MIN(starred_at) AS coverage_start, \
                    MAX(starred_at) AS coverage_end \
             FROM active_repo_star_history WHERE repo = $1 \
         ) AS series \
         WHERE repos.repo = $1";

    /// Commit one fully-fetched BigQuery date window and advance the cursor
    /// in the same transaction. Archive rows stay invisible until `complete`
    /// is true, so readers never observe a half-backfilled series.
    pub async fn commit_archive_backfill_window(
        &self,
        repo: &str,
        window_start: NaiveDate,
        next_cursor: NaiveDate,
        items: &[ArchiveStarEvent],
        complete: bool,
    ) -> Result<i64> {
        let mut tx = self.db.pool.begin().await?;
        sqlx::query("INSERT INTO repos (repo) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(repo)
            .execute(&mut *tx)
            .await?;
        sqlx::query("SELECT repo FROM repos WHERE repo = $1 FOR UPDATE")
            .bind(repo)
            .fetch_one(&mut *tx)
            .await?;

        let stored_cursor: Option<NaiveDate> =
            sqlx::query_scalar("SELECT archive_cursor FROM repos WHERE repo = $1")
                .bind(repo)
                .fetch_one(&mut *tx)
                .await?;
        if let Some(stored_cursor) = stored_cursor {
            if stored_cursor != window_start {
                anyhow::bail!(
                    "archive cursor changed for {repo}: expected {window_start}, found {stored_cursor}"
                );
            }
        } else {
            sqlx::query("DELETE FROM repo_star_arrivals WHERE repo = $1")
                .bind(repo)
                .execute(&mut *tx)
                .await?;
        }

        let base: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), 0)::BIGINT \
             FROM repo_star_arrivals WHERE repo = $1",
        )
        .bind(repo)
        .fetch_one(&mut *tx)
        .await?;
        upsert_archive_events(&mut tx, repo, base.saturating_add(1), items).await?;

        // Settle the source (and, for an exact segment, the splice boundary)
        // first: the provenance figures below read the view, which selects on
        // exactly the columns this statement writes.
        sqlx::query(Self::ARCHIVE_WINDOW_SETTLE_SQL)
            .bind(next_cursor)
            .bind(complete)
            .bind(Utc::now())
            .bind(repo)
            .execute(&mut *tx)
            .await?;
        if complete {
            sqlx::query(Self::ARCHIVE_WINDOW_PROVENANCE_SQL)
                .bind(repo)
                .execute(&mut *tx)
                .await?;
        }
        // What the caller logs and the coordinator reports as progress: the
        // rows now stored for this repository, not the subset the published
        // series draws from.
        let observed: i64 =
            sqlx::query_scalar("SELECT COUNT(*)::BIGINT FROM repo_star_arrivals WHERE repo = $1")
                .bind(repo)
                .fetch_one(&mut *tx)
                .await?;
        tx.commit().await?;
        Ok(observed)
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
                 subscribers_count, open_issues_count, metadata_fetched_at, language) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, \
                     $13, $14, $15, $16, $17, $18, $19) \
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
    /// sitemap. Returns `(slug, updated_at)`, the most recent of the archive /
    /// stargazer / metadata fetch timestamps, ordered by it descending then by
    /// slug so pages are stable and non-overlapping.
    ///
    /// The ordering expression is exactly [`SITEMAP_UPDATED_AT_SQL`] because
    /// `idx_repos_sitemap` is built on it — an expression index only serves an
    /// `ORDER BY` that matches it character for character. This query used to
    /// wrap it in `COALESCE(..., NOW())`, which was both dead code (`GREATEST`
    /// returns NULL only when every argument is NULL, and
    /// `metadata_fetched_at IS NOT NULL` is in the predicate) and the reason it
    /// could not be indexed at all: `NOW()` is not immutable. Every page was a
    /// full scan and sort of every eligible repository, and this endpoint gates
    /// the entire static site build.
    pub async fn list_sitemap_repos(
        &self,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<(String, DateTime<Utc>)>> {
        let sql = format!(
            "SELECT repo, {SITEMAP_UPDATED_AT_SQL} AS updated_at \
             FROM repos \
             WHERE {SITEMAP_ELIGIBLE_SQL} \
             ORDER BY {SITEMAP_UPDATED_AT_SQL} DESC, repo ASC \
             LIMIT $1 OFFSET $2"
        );
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.db.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let repo: String = row.try_get("repo")?;
            let updated_at: DateTime<Utc> = row.try_get("updated_at")?;
            out.push((repo, updated_at));
        }
        Ok(out)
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
        DateTime, NaiveDate, PLATFORM_ACTIVITY_SQL, SITEMAP_ELIGIBLE_SQL, SITEMAP_UPDATED_AT_SQL,
        Utc,
    };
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

    /// An expression index only serves an `ORDER BY` that matches it exactly,
    /// and the two live in different files. If they drift, nothing fails —
    /// the sitemap query silently goes back to scanning and sorting every
    /// eligible repository, and that endpoint gates the whole static build.
    #[test]
    fn sitemap_ordering_matches_its_expression_index() {
        let schema = crate::db::concurrent_index_sql("idx_repos_sitemap")
            .expect("the sitemap index must exist");
        assert!(
            schema.contains(SITEMAP_UPDATED_AT_SQL),
            "index expression must match {SITEMAP_UPDATED_AT_SQL}"
        );
        // `GREATEST` is NULL only when every argument is NULL, and the
        // predicate already excludes that — so no COALESCE fallback is needed,
        // and `NOW()` in one would make the expression unindexable.
        assert!(!SITEMAP_UPDATED_AT_SQL.contains("NOW()"));
        assert!(SITEMAP_ELIGIBLE_SQL.contains("metadata_fetched_at IS NOT NULL"));
    }

    /// The activity query and the index that serves it live in different
    /// files; this is the assertion that keeps them together.
    #[test]
    fn platform_activity_has_its_ordering_index() {
        assert!(crate::db::schema_sql().contains("idx_repos_last_viewed"));
    }

    /// A migration must not blank a repository that is currently serving a
    /// complete exact series.
    ///
    /// The archive rows accumulate over many windows, and the view only starts
    /// selecting them when `history_source` flips at the end. So the source
    /// and the completeness flag must both be left alone while a `github_api`
    /// row is being migrated — writing `history_complete = FALSE` per window
    /// (as the archive path does for its own rows, which the view *is*
    /// selecting) would take a working chart offline for the length of a
    /// full-history backfill.
    #[test]
    fn migrating_an_exact_series_keeps_it_readable_until_the_flip() {
        let sql = super::Cache::ARCHIVE_WINDOW_SETTLE_SQL;
        assert!(
            sql.contains("WHEN repos.history_source = 'github_api' THEN repos.history_complete"),
            "an exact series stays complete across the windows of its migration"
        );
        assert!(
            sql.contains("WHEN NOT $2 THEN repos.history_source"),
            "an unfinished window must not move the source"
        );
    }

    /// The splice is decided from the row, not from the caller.
    ///
    /// A completed archive backfill lands on a repository that either has a
    /// trustworthy exact segment or does not, and only the writer's
    /// transaction can read that without racing. `stargazers_complete` is the
    /// gate: a capped, partial stargazer fetch also leaves rows behind, and
    /// splicing onto those would publish exactly the partial data the
    /// completeness invariant exists to hide.
    #[test]
    fn splice_requires_a_complete_exact_segment() {
        let sql = super::Cache::ARCHIVE_WINDOW_SETTLE_SQL;
        assert!(sql.contains("AND exact_repo.stargazers_complete"));
        assert!(sql.contains("WHEN exact_segment.splice_at IS NOT NULL THEN 'spliced'"));
        assert!(
            sql.contains("ELSE 'gh_archive' END"),
            "a repository that was never on the exact path must behave as it does today"
        );
        // Boundary and offset are written together — the view needs both, and
        // `repos_spliced_needs_boundary` rejects the row without them.
        assert!(sql.contains("history_splice_at = CASE"));
        assert!(sql.contains("history_splice_position = CASE"));
    }

    /// Provenance is restated from the published series, never from the table
    /// underneath it. `repo_star_arrivals` holds the archive's full history
    /// back to 2011; a spliced series publishes only the part after the
    /// boundary, so counting the table would inflate the event count and
    /// report a COVERAGE START the series does not have.
    #[test]
    fn spliced_provenance_is_measured_from_the_published_series() {
        let sql = super::Cache::ARCHIVE_WINDOW_PROVENANCE_SQL;
        assert!(sql.contains("FROM active_repo_star_history WHERE repo = $1"));
        assert!(!sql.contains("repo_star_arrivals"));
        for column in [
            "history_observed_count",
            "history_coverage_start",
            "history_coverage_end",
        ] {
            assert!(sql.contains(column), "{column} must be restated");
        }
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

    /// End to end against Postgres: an archive backfill landing on a complete
    /// exact snapshot must keep every exact point, append only archive
    /// activity from strictly after the boundary, and leave the view a single
    /// ordered series with no duplicated or lost point where the two meet.
    #[tokio::test]
    async fn archive_backfill_splices_onto_a_frozen_exact_series() {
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
                stargazers_complete, history_complete, history_source) \
             VALUES ($1, 4242, 3, NOW(), TRUE, TRUE, 'github_api')",
        )
        .bind(&repo)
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

        // The archive's own view of this repository: it covers the whole
        // history, including the part the exact segment already describes, and
        // one event lands exactly ON the boundary.
        let events: Vec<super::ArchiveStarEvent> =
            [at(2, 0), at(11, 0), boundary, at(21, 9), at(22, 9)]
                .into_iter()
                .enumerate()
                .map(|(index, starred_at)| super::ArchiveStarEvent {
                    source_event_id: Some(format!("splice-{index}")),
                    starred_at,
                })
                .collect();
        let window_start = NaiveDate::from_ymd_opt(2011, 2, 12).unwrap();
        let next_cursor = NaiveDate::from_ymd_opt(2026, 8, 1).unwrap();
        cache
            .commit_archive_backfill_window(&repo, window_start, next_cursor, &events, true)
            .await
            .unwrap();

        /// `(history_source, splice_at, splice_position, observed_count,
        /// coverage_start, coverage_end)` as the statement below selects them.
        type SplicedRow = (
            Option<String>,
            Option<DateTime<Utc>>,
            Option<i64>,
            Option<i64>,
            Option<DateTime<Utc>>,
            Option<DateTime<Utc>>,
        );
        let (source, splice_at, splice_position, observed, coverage_start, coverage_end): SplicedRow = sqlx::query_as(
            "SELECT history_source, history_splice_at, history_splice_position, \
                    history_observed_count, history_coverage_start, history_coverage_end \
             FROM repos WHERE repo = $1",
        )
        .bind(&repo)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(source.as_deref(), Some(super::HISTORY_SOURCE_SPLICED));
        assert_eq!(splice_at, Some(boundary));
        assert_eq!(splice_position, Some(3));

        let series: Vec<(i64, DateTime<Utc>)> = sqlx::query_as(
            "SELECT position, starred_at FROM active_repo_star_history \
             WHERE repo = $1 ORDER BY position",
        )
        .bind(&repo)
        .fetch_all(&db.pool)
        .await
        .unwrap();
        // Exact through the boundary, archive strictly after it. The archive's
        // pre-boundary events are dropped (the exact segment already counted
        // those stars) and its on-boundary event is dropped too — that is the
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

        // Provenance describes the published series, not the arrivals table:
        // the archive rows before the boundary are stored but not published.
        assert_eq!(observed, Some(5));
        assert_eq!(coverage_start, Some(at(1, 0)));
        assert_eq!(coverage_end, Some(at(22, 9)));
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
    /// a later writer could otherwise splice onto rows nobody reads, and the
    /// hourly follower would keep stamping a follow that has stopped.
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
