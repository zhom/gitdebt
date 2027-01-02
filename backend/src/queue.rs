//! Persistent star-history fetch queue.
//!
//! Refreshes of published histories, and every read nobody waits for, go
//! through this queue. The background worker (`worker.rs`) drains it under the
//! shared `RateLimitTracker`, so the queue *physically cannot* exceed the
//! GitHub budget no matter how many repos are enqueued.
//!
//! A repository with no history at all is read while its first request waits
//! (`first_read.rs`). Its queue row is the lock: [`claim_first`] gives the read
//! to one process, and every other one waits for that result.
//!
//! Backed by the `star_fetch_queue` table. Mirrors the proven shape of
//! `repo_analysis` (Postgres-backed, `FOR UPDATE SKIP LOCKED` claim) but
//! is a distinct queue because the workload is GitHub-API-bound, not
//! disk/CPU-bound.
//!
//! Invariants:
//!   * **Dedup.** A repo already `pending` or `in_progress` is never
//!     re-enqueued to a second row (PK is the slug). Re-enqueuing a
//!     repo that finished (row gone) starts a fresh job.
//!   * **Priority.** Popularity-first (`view_count` snapshot at enqueue),
//!     then FIFO (`enqueued_at`). Hot repos drain first under a tight
//!     budget.
//!   * **Completeness.** This queue never writes the stargazer cache
//!     directly. The worker does, and only flips `stargazers_complete`
//!     inside the committed write transaction (see `cache.rs`).

use anyhow::Result;
use chrono::Utc;
use sqlx::Row;

use crate::db::Db;

/// Durable retry delay for a repository-specific transient failure.
///
/// Jobs never become terminal merely because an upstream service or the
/// network failed repeatedly. The delay grows from 30 seconds to one hour,
/// which bounds request spend without lying to readers that history can never
/// arrive.
pub fn retry_delay_seconds(attempts_before: i64) -> i64 {
    let shift = attempts_before.clamp(0, 7) as u32;
    (30_i64.saturating_mul(1_i64 << shift)).min(3_600)
}

/// A claimed job and its resumable backfill cursor.
#[derive(Debug, Clone)]
pub struct Job {
    pub repo: String,
    pub partial: bool,
    pub next_page: u32,
}

/// Queue state needed by one `/analyze` response, loaded in one round trip.
#[derive(Debug, Clone, Copy, Default)]
pub struct RepoQueueStatus {
    pub queued: i64,
    pub backfilling: bool,
    pub retrying: bool,
    /// The row is parked because GitHub will not serve this repository's
    /// stargazers to gitdebt, not because anything failed.
    ///
    /// Distinct from `retrying` and load-bearing for the caller: a restricted
    /// park is terminal until something changes outside gitdebt, so a client
    /// told "retrying" polls forever for a retry that is never scheduled.
    /// Since GitHub limited the stargazers endpoint to a repository's own
    /// admins and collaborators (July 2026), this is the ordinary state of
    /// every repository the configured credential does not administer — not
    /// an error worth reporting as one.
    pub restricted: bool,
}

/// Who is asking for a star-history read, which decides where it lands in
/// [`CLAIM_ORDER`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Demand {
    /// A request that came from someone looking at the repository now: a
    /// report view, a poll, an embed impression, an extension ping. Moves the
    /// job's `wanted_at` to now.
    Live,
    /// Speculative or housekeeping work nobody is waiting on. Never moves
    /// `wanted_at`, so it can never outrank a live request.
    Background,
}

/// Enqueue a repo for a star-history fetch at the given priority.
///
/// Dedup: if a row already exists and is `in_progress`, it's left alone
/// (don't yank a job out from under a worker). If it's `pending` we only
/// bump its priority upward (a freshly-hot repo should jump the line) and
/// never reset `partial`/`attempts`. A repo with no row (never enqueued,
/// or finished and the row was deleted) gets a fresh `pending` row.
///
/// `priority` is the caller's popularity snapshot (typically the repo's
/// `view_count`); higher drains first among jobs of the same kind (see
/// [`CLAIM_ORDER`]).
///
/// A repository whose GitHub star history was read within
/// [`crate::analyzer::STARGAZER_REFRESH_TTL`] is not enqueued at all: some
/// callers (sign-in warm-up, the metadata backfill) offer repositories without
/// checking freshness first, and re-reading a history that cannot have moved
/// would spend budget for nothing.
pub async fn enqueue(db: &Db, repo: &str, priority: i64, demand: Demand) -> Result<()> {
    let now = Utc::now();
    // A `dead` row is reserved for a confirmed permanent condition (a 404
    // tombstone, or a private repository parked restricted). Transient
    // failures stay pending with a durable `next_attempt_at`.
    sqlx::query(
        "INSERT INTO star_fetch_queue (repo, status, priority, enqueued_at, wanted_at) \
         SELECT $1, 'pending', $2, $3, CASE WHEN $5 THEN $3 ELSE '-infinity'::TIMESTAMPTZ END \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM repos \
             WHERE repo = $1 AND history_complete = TRUE \
               AND history_source = 'github_history' \
               AND stargazers_fetched_at > $4 \
               AND metadata_fetched_at IS NOT NULL \
         ) \
         ON CONFLICT (repo) DO UPDATE SET \
            priority = GREATEST(star_fetch_queue.priority, EXCLUDED.priority), \
            wanted_at = GREATEST(star_fetch_queue.wanted_at, EXCLUDED.wanted_at), \
            status = CASE WHEN star_fetch_queue.status IN ('in_progress', 'dead') \
                          THEN star_fetch_queue.status ELSE 'pending' END",
    )
    .bind(repo)
    .bind(priority)
    .bind(now)
    .bind(now - crate::analyzer::STARGAZER_REFRESH_TTL)
    .bind(demand == Demand::Live)
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// Record that someone is still waiting on `repo`, without enqueuing it.
/// Progress polls call this so the job they watch keeps its place at the
/// front of [`CLAIM_ORDER`]. Writes at most once every ten seconds per row.
pub async fn touch_wanted(db: &Db, repo: &str) -> Result<()> {
    sqlx::query(
        "UPDATE star_fetch_queue SET wanted_at = NOW() \
         WHERE repo = $1 AND status = 'pending' \
           AND wanted_at < NOW() - INTERVAL '10 seconds'",
    )
    .bind(repo)
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// How recently a job must have been asked for to count as watched.
///
/// Progress polls move `wanted_at` every ten seconds at most, so a person
/// with the page open stays inside this window and one who left drops out of
/// it within a couple of minutes.
const WATCHED_WITHIN: &str = "INTERVAL '2 minutes'";

/// Sort key of a claimable job, as SQL over a queue alias and a `repos`
/// alias, highest first. In order:
///
///  1. Watched cold jobs: no published history, asked for within
///     [`WATCHED_WITHIN`]. A person is looking at an empty page.
///  2. Other cold jobs. Somebody asked, nobody is watching now.
///  3. `priority`: the requester's band (signed-in, warm-up, visitor) and
///     popularity inside it.
///  4. `wanted_at`: the most recently wanted first, so the person who asked a
///     second ago is not queued behind a crawler that asked an hour ago and
///     left.
///
/// A refresh of a history that is already published is never urgent: its
/// readers already see the last read. That is why kind outranks priority.
fn claim_key(queue: &str, repos: &str) -> [String; 4] {
    let cold = format!("NOT COALESCE({repos}.history_complete, FALSE)");
    [
        format!("({cold} AND {queue}.wanted_at > NOW() - {WATCHED_WITHIN})"),
        cold,
        format!("{queue}.priority"),
        format!("{queue}.wanted_at"),
    ]
}

/// `ORDER BY` for claiming, over `q` (queue) and `r` (repos). FIFO breaks the
/// remaining ties.
fn claim_order() -> String {
    let key = claim_key("q", "r")
        .map(|part| format!("{part} DESC"))
        .join(", ");
    format!("{key}, q.enqueued_at")
}

const CLAIMABLE: &str = "((q.status = 'pending' AND q.next_attempt_at <= NOW()) \
     OR (q.status = 'in_progress' AND q.claimed_at < NOW() - \
         CASE WHEN q.worker_id LIKE 'first-read:%' THEN INTERVAL '2 minutes' \
              ELSE INTERVAL '15 minutes' END))";

/// Marks a claim that a request holds. It is bounded to well under a minute
/// (`first_read::READ_LIMIT`), so a claim that outlives two belongs to a
/// process that died.
const FIRST_READ_PREFIX: &str = "first-read:";

/// How long a repository that GitHub does not show stays settled. A name can
/// become a public repository at any time, so the next request after this asks
/// GitHub once more.
const SETTLED_FOR: &str = "INTERVAL '1 day'";

/// What a request for a repository can count on, before it asks GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// A complete public history is published.
    Ready,
    /// GitHub did not show this repository, and was asked within a day.
    NotPublic,
    /// The last read failed. The next one may start after these seconds.
    Parked { seconds: u64 },
    /// No history, and nothing forbids a read now. `missing` is set when GitHub
    /// did not show the repository the last time, a day or more ago.
    Open { missing: bool },
}

/// Where a repository stands, in one round trip over primary keys.
pub async fn standing(db: &Db, repo: &str) -> Result<Standing> {
    let (ready, missing, status, seconds): (bool, bool, Option<String>, i64) = sqlx::query_as(
        "SELECT COALESCE(r.history_complete AND r.metadata_fetched_at IS NOT NULL, FALSE), \
                COALESCE(r.missing, FALSE), q.status, \
                COALESCE(CEIL(EXTRACT(EPOCH FROM q.next_attempt_at - NOW())), 0)::BIGINT \
         FROM (SELECT $1::TEXT AS repo) asked \
         LEFT JOIN repos r ON r.repo = asked.repo \
         LEFT JOIN star_fetch_queue q ON q.repo = asked.repo",
    )
    .bind(repo)
    .fetch_one(&db.pool)
    .await?;
    let waits = seconds > 0;
    Ok(match status.as_deref() {
        _ if ready && !missing => Standing::Ready,
        Some("dead") if waits => Standing::NotPublic,
        // A failed look at a name that GitHub did not show changes nothing.
        Some("pending") if waits && missing => Standing::NotPublic,
        Some("pending") if waits => Standing::Parked {
            seconds: seconds.unsigned_abs(),
        },
        _ => Standing::Open { missing },
    })
}

/// Take the first read of `repo` for one waiting request, or `false` when a
/// worker or another process has it. `claimant` names this process.
pub async fn claim_first(db: &Db, repo: &str, claimant: &str) -> Result<bool> {
    let sql = format!(
        "INSERT INTO star_fetch_queue AS q \
            (repo, status, priority, enqueued_at, wanted_at, claimed_at, worker_id) \
         VALUES ($1, 'in_progress', 0, NOW(), NOW(), NOW(), $2) \
         ON CONFLICT (repo) DO UPDATE SET \
            status = 'in_progress', wanted_at = NOW(), claimed_at = NOW(), worker_id = $2 \
         WHERE {CLAIMABLE} OR (q.status = 'dead' AND q.next_attempt_at <= NOW())"
    );
    let claimed = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(repo)
        .bind(format!("{FIRST_READ_PREFIX}{claimant}"))
        .execute(&db.pool)
        .await?;
    Ok(claimed.rows_affected() > 0)
}

/// Hand a first read that ran out of time to the workers.
pub async fn release_first(db: &Db, repo: &str, claimant: &str) -> Result<()> {
    sqlx::query(
        "UPDATE star_fetch_queue SET status = 'pending', worker_id = NULL, claimed_at = NULL \
         WHERE repo = $1 AND status = 'in_progress' AND worker_id = $2",
    )
    .bind(repo)
    .bind(format!("{FIRST_READ_PREFIX}{claimant}"))
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// Rank of repository `$1`'s pending job among the jobs a worker can claim
/// right now, in claim order, as a scalar subquery: 1 means next. NULL when
/// `$1` has no pending job. Built from the same key as the claim itself, so
/// the position a page reports is the order the workers really follow.
pub(crate) fn position_sql() -> String {
    format!(
        "(SELECT COUNT(*)::BIGINT + 1 \
          FROM star_fetch_queue q LEFT JOIN repos r ON r.repo = q.repo, \
               (SELECT {mine} FROM star_fetch_queue mq \
                LEFT JOIN repos mr ON mr.repo = mq.repo \
                WHERE mq.repo = $1 AND mq.status = 'pending') AS mine(w, c, p, t) \
          WHERE q.status = 'pending' AND q.next_attempt_at <= NOW() AND q.repo <> $1 \
            AND ({ahead}) > (mine.w, mine.c, mine.p, mine.t))",
        mine = claim_key("mq", "mr").join(", "),
        ahead = claim_key("q", "r").join(", "),
    )
}

/// Set-based deployment bootstrap for a trusted, already-validated list of
/// repository slugs. Only cold or stale histories are offered; fresh rows,
/// tombstones, and terminal queue rows are left untouched. One statement
/// handles the whole catalog, avoiding hundreds of request-path round trips
/// and public rate-limit checks during a deploy.
pub async fn enqueue_cold_or_stale_many(db: &Db, repos: &[String], priority: i64) -> Result<u64> {
    if repos.is_empty() {
        return Ok(0);
    }
    let result = sqlx::query(
        "WITH requested(repo) AS ( \
             SELECT DISTINCT UNNEST($1::TEXT[]) \
         ), eligible AS ( \
             SELECT requested.repo \
             FROM requested \
             LEFT JOIN repos cached ON cached.repo = requested.repo \
             WHERE cached.repo IS NULL \
                OR (cached.missing = FALSE AND ( \
                    cached.history_complete = FALSE \
                    OR cached.history_source IS DISTINCT FROM 'github_history' \
                    OR cached.stargazers_fetched_at IS NULL \
                    OR cached.stargazers_fetched_at < NOW() - INTERVAL '6 hours' \
                )) \
         ) \
         INSERT INTO star_fetch_queue (repo, status, priority, enqueued_at, wanted_at) \
         SELECT repo, 'pending', $2, NOW(), '-infinity'::TIMESTAMPTZ FROM eligible \
         ON CONFLICT (repo) DO UPDATE SET \
            priority = GREATEST(star_fetch_queue.priority, EXCLUDED.priority) \
         WHERE star_fetch_queue.status = 'pending' \
           AND star_fetch_queue.priority < EXCLUDED.priority",
    )
    .bind(repos)
    .bind(priority.max(0))
    .execute(&db.pool)
    .await?;
    Ok(result.rows_affected())
}

/// The background sweep's selection, hoisted so a test can read its clauses.
///
/// Two kinds of repository, in this order:
///
///  1. Published histories that are not GitHub's star history yet: a
///     stargazer-list snapshot frozen by the July 2026 restriction, or an
///     approximate archive or spliced series. Each is strictly improved by one
///     read, so they drain first, most-viewed first.
///  2. GitHub star histories last read before `$2`, oldest read first among
///     equally viewed repositories.
///
/// Only repositories with published history and public metadata: a cold
/// repository is read when somebody asks for it, not speculatively. A
/// repository holding a queue row of any status is skipped — pending and
/// in-progress work is already handled, and a `dead` park is a decision this
/// sweep must not reverse.
const STAR_HISTORY_SWEEP_SQL: &str = "WITH eligible AS ( \
         SELECT repo FROM repos \
         WHERE history_complete = TRUE \
           AND NOT missing \
           AND metadata_fetched_at IS NOT NULL \
           AND ( \
               history_source IS DISTINCT FROM 'github_history' \
               OR stargazers_fetched_at IS NULL \
               OR stargazers_fetched_at < $2 \
           ) \
           AND NOT EXISTS ( \
               SELECT 1 FROM star_fetch_queue q WHERE q.repo = repos.repo \
           ) \
         ORDER BY (history_source IS NOT DISTINCT FROM 'github_history'), \
                  view_count DESC, stargazers_fetched_at NULLS FIRST, repo \
         LIMIT $1 \
     ) \
     INSERT INTO star_fetch_queue (repo, status, priority, enqueued_at, wanted_at) \
     SELECT repo, 'pending', 0, NOW(), '-infinity'::TIMESTAMPTZ FROM eligible \
     ON CONFLICT (repo) DO NOTHING \
     RETURNING repo";

/// One bounded pass of the background star-history sweep: see
/// [`STAR_HISTORY_SWEEP_SQL`] for what it selects. Priority 0, so anything a
/// visitor is waiting on drains first. Returns the repositories enqueued.
pub async fn enqueue_star_history_sweep(
    db: &Db,
    limit: i64,
    stale_before: chrono::DateTime<Utc>,
) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(STAR_HISTORY_SWEEP_SQL)
        .bind(limit.clamp(1, 5_000))
        .bind(stale_before)
        .fetch_all(&db.pool)
        .await?)
}

/// True iff the repo currently has a `pending` or `in_progress` row.
/// Lets the analyze/ping paths report "already queued" without a second
/// enqueue.
pub async fn is_active(db: &Db, repo: &str) -> Result<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM star_fetch_queue \
         WHERE repo = $1 AND status IN ('pending', 'in_progress')",
    )
    .bind(repo)
    .fetch_one(&db.pool)
    .await?;
    Ok(n > 0)
}

/// Count of jobs not yet finished (`pending` + `in_progress`). Surfaced
/// as the `queued` field on the analyze response so the frontend can show
/// queue depth / progress.
pub async fn pending_count(db: &Db) -> Result<i64> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM star_fetch_queue WHERE status IN ('pending', 'in_progress')",
    )
    .fetch_one(&db.pool)
    .await?;
    Ok(n)
}

/// The one-round-trip projection behind [`RepoQueueStatus`], named so a test
/// can assert which statuses each subquery reads.
const REPO_STATUS_SQL: &str = "SELECT \
            (SELECT COUNT(*)::BIGINT FROM star_fetch_queue \
             WHERE status IN ('pending', 'in_progress')), \
            EXISTS(SELECT 1 FROM star_fetch_queue \
             WHERE repo = $1 AND partial = TRUE \
               AND status IN ('pending', 'in_progress')), \
            EXISTS(SELECT 1 FROM star_fetch_queue \
             WHERE repo = $1 AND status IN ('pending', 'in_progress') \
               AND attempts > 0), \
            EXISTS(SELECT 1 FROM star_fetch_queue \
             WHERE repo = $1 AND status = 'dead' AND last_error LIKE $2)";

pub async fn repo_status(db: &Db, repo: &str) -> Result<RepoQueueStatus> {
    let row: (i64, bool, bool, bool) = sqlx::query_as(REPO_STATUS_SQL)
        .bind(repo)
        // The restricted park is `dead`, so it is deliberately NOT constrained to
        // the pending/in_progress statuses the three counters above use.
        .bind(format!("{RESTRICTED_MARKER}%"))
        .fetch_one(&db.pool)
        .await?;
    Ok(RepoQueueStatus {
        queued: row.0,
        backfilling: row.1,
        retrying: row.2,
        restricted: row.3,
    })
}

/// Count of currently-`pending` jobs (excludes `in_progress` and `dead`).
/// Used to enforce the global enqueue ceiling so a script spamming pings
/// can't grow the queue unbounded.
pub async fn pending_only_count(db: &Db) -> Result<i64> {
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM star_fetch_queue WHERE status = 'pending'")
            .fetch_one(&db.pool)
            .await?;
    Ok(n)
}

/// Count of `pending` jobs of the kind that a job for `repo` would be: a
/// refresh of a published history, or a first read.
pub async fn pending_like(db: &Db, repo: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM star_fetch_queue q \
         LEFT JOIN repos r ON r.repo = q.repo \
         WHERE q.status = 'pending' \
           AND COALESCE(r.history_complete, FALSE) = COALESCE( \
               (SELECT history_complete FROM repos WHERE repo = $1), FALSE)",
    )
    .bind(repo)
    .fetch_one(&db.pool)
    .await?)
}

/// True iff the repo has an active job that's a `partial` continuation —
/// i.e. it exceeded the per-attempt page cap and is being backfilled in
/// chunks. Surfaced as the `backfilling` flag on the analyze response.
pub async fn is_backfilling(db: &Db, repo: &str) -> Result<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM star_fetch_queue \
         WHERE repo = $1 AND partial = TRUE AND status IN ('pending', 'in_progress')",
    )
    .bind(repo)
    .fetch_one(&db.pool)
    .await?;
    Ok(n > 0)
}

/// True when an active job has already failed at least once. Public responses
/// use this to distinguish a normal queue wait from a delayed retry without
/// exposing internal error text.
pub async fn is_retrying(db: &Db, repo: &str) -> Result<bool> {
    let retrying: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM star_fetch_queue \
         WHERE repo = $1 AND status IN ('pending', 'in_progress') \
           AND attempts > 0)",
    )
    .bind(repo)
    .fetch_one(&db.pool)
    .await?;
    Ok(retrying)
}

/// On startup, requeue only expired `in_progress` claims. A rolling deploy can
/// briefly run old and new replicas against the same database; resetting every
/// live claim would create duplicate writers. Fresh claims self-recover through
/// the same 15-minute lease predicate in the claim functions.
pub async fn reset_inflight_on_startup(db: &Db) -> Result<u64> {
    let res = sqlx::query(
        "UPDATE star_fetch_queue SET status = 'pending', worker_id = NULL, claimed_at = NULL \
         WHERE status = 'in_progress' \
           AND (claimed_at IS NULL OR claimed_at < NOW() - INTERVAL '15 minutes')",
    )
    .execute(&db.pool)
    .await?;
    Ok(res.rows_affected())
}

/// Atomically claim the next job in [`claim_key`] order for `worker_id`.
/// `FOR UPDATE SKIP LOCKED` lets multiple workers claim distinct rows
/// without blocking each other. With `cold_only`, refreshes of published
/// histories are skipped: the worker keeps the last of its budget for
/// repositories that have no history at all.
pub async fn claim_one(db: &Db, worker_id: &str, cold_only: bool) -> Result<Option<Job>> {
    let now = Utc::now();
    let sql = format!(
        "UPDATE star_fetch_queue \
         SET status = 'in_progress', worker_id = $1, claimed_at = $2 \
         WHERE repo = ( \
            SELECT q.repo FROM star_fetch_queue q \
            LEFT JOIN repos r ON r.repo = q.repo \
            WHERE {CLAIMABLE} \
              AND (NOT $3 OR NOT COALESCE(r.history_complete, FALSE)) \
            ORDER BY {order} \
            FOR UPDATE OF q SKIP LOCKED LIMIT 1 \
         ) \
         RETURNING repo, partial, next_page",
        order = claim_order(),
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(worker_id)
        .bind(now)
        .bind(cold_only)
        .fetch_optional(&db.pool)
        .await?;
    Ok(row.map(|r| Job {
        repo: r.try_get::<String, _>("repo").unwrap_or_default(),
        partial: r.try_get::<bool, _>("partial").unwrap_or(false),
        next_page: r
            .try_get::<i64, _>("next_page")
            .unwrap_or(1)
            .clamp(1, u32::MAX as i64) as u32,
    }))
}

/// Re-open every non-missing job parked `dead`, once per worker start.
///
/// Almost every such park was made against a source that no longer decides
/// anything: older releases parked repositories `restricted` when GitHub
/// closed the stargazer list, and parked whole batches after failures of a
/// star source gitdebt no longer reads. GitHub's star history serves every public repository, so those
/// jobs can now succeed. A private repository simply parks again after one
/// metadata lookup; confirmed 404 tombstones remain terminal.
pub async fn revive_parked_on_startup(db: &Db) -> Result<u64> {
    let result = sqlx::query(
        "UPDATE star_fetch_queue SET status = 'pending', attempts = 0, \
            partial = FALSE, next_page = 1, next_attempt_at = NOW(), \
            worker_id = NULL, claimed_at = NULL, last_error = NULL \
         WHERE status = 'dead' \
           AND NOT EXISTS ( \
               SELECT 1 FROM repos \
               WHERE repos.repo = star_fetch_queue.repo AND repos.missing = TRUE \
           )",
    )
    .execute(&db.pool)
    .await?;
    Ok(result.rows_affected())
}

/// Mark a job done by deleting its row. The stargazer cache was already
/// committed complete by the worker; the queue row is just bookkeeping.
pub async fn complete(db: &Db, repo: &str) -> Result<()> {
    sqlx::query("DELETE FROM star_fetch_queue WHERE repo = $1")
        .bind(repo)
        .execute(&db.pool)
        .await?;
    Ok(())
}

/// Re-queue a job that hit the per-attempt page cap before finishing the
/// whole stargazer list. Successful chunks do not consume the transient
/// failure budget: the cursor advances and the row returns to `pending`.
pub async fn requeue_partial(db: &Db, repo: &str, next_page: u32) -> Result<()> {
    sqlx::query(
        "UPDATE star_fetch_queue SET partial = TRUE, \
            next_page = $1, worker_id = NULL, claimed_at = NULL, status = 'pending', \
            attempts = 0, next_attempt_at = NOW(), last_error = NULL \
         WHERE repo = $2",
    )
    .bind(i64::from(next_page.max(1)))
    .bind(repo)
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// Record a repository-specific transient failure and schedule a durable,
/// exponentially delayed retry. Only explicit permanent classifications use
/// [`mark_dead`].
pub async fn fail(db: &Db, repo: &str, err: &str) -> Result<()> {
    sqlx::query(
        "UPDATE star_fetch_queue SET \
            attempts = attempts + 1, \
            last_error = $1, \
            worker_id = NULL, \
            claimed_at = NULL, \
            status = 'pending', \
            next_attempt_at = NOW() + CASE \
                WHEN attempts <= 0 THEN INTERVAL '30 seconds' \
                WHEN attempts = 1 THEN INTERVAL '1 minute' \
                WHEN attempts = 2 THEN INTERVAL '2 minutes' \
                WHEN attempts = 3 THEN INTERVAL '4 minutes' \
                WHEN attempts = 4 THEN INTERVAL '8 minutes' \
                WHEN attempts = 5 THEN INTERVAL '16 minutes' \
                WHEN attempts = 6 THEN INTERVAL '32 minutes' \
                ELSE INTERVAL '1 hour' \
            END \
         WHERE repo = $2",
    )
    .bind(err)
    .bind(repo)
    .execute(&db.pool)
    .await?;
    Ok(())
}

/// Park a job in the terminal `dead` status immediately, without bumping
/// attempts toward the cap. Used for *permanent* failures the worker can
/// recognize up front — chiefly GitHub `NotFound` (private/deleted/typo'd
/// repo): retrying can never succeed, so we stop now rather than burning
/// five attempts. The caller also tombstones the repo (`mark_repo_missing`)
/// so the enqueue paths short-circuit. `next_attempt_at` then says from when
/// a request may ask GitHub again ([`standing`]).
pub async fn mark_dead(db: &Db, repo: &str, err: &str) -> Result<()> {
    let sql = format!(
        "UPDATE star_fetch_queue SET status = 'dead', last_error = $1, \
            worker_id = NULL, claimed_at = NULL, next_attempt_at = NOW() + {SETTLED_FOR} \
         WHERE repo = $2"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(err)
        .bind(repo)
        .execute(&db.pool)
        .await?;
    Ok(())
}

/// Sentinel `last_error` prefix for a repo parked because GitHub is serving
/// an empty or forbidden stargazer response (the 2026-06-30 restriction, or
/// a durable 403). The repo is **not** missing — it exists, we just can't
/// read its stargazers — so it is parked `dead` WITHOUT a `repos.missing`
/// tombstone. Callers/readers (the API surface) can distinguish this from a
/// genuine 404 by matching this prefix on a `dead` row whose `repos.missing`
/// is `FALSE`, and present it as "restricted, not missing".
pub const RESTRICTED_MARKER: &str = "restricted:";

/// Park a repo `dead` because its stargazer list is unavailable (empty-200
/// or durable 403). Same terminal effect as [`mark_dead`] — the job stops
/// consuming GitHub budget on every view — but stamps the [`RESTRICTED_MARKER`]
/// so the state reads as "restricted" rather than "failed/missing". The
/// caller must NOT tombstone the repo as `missing`.
pub async fn mark_restricted(db: &Db, repo: &str, detail: &str) -> Result<()> {
    let err = format!("{RESTRICTED_MARKER} {detail}");
    mark_dead(db, repo, &err).await
}

/// True iff a `last_error` string denotes the restricted park (see
/// [`RESTRICTED_MARKER`]). Pure so the classification is unit-testable.
pub fn is_restricted_error(last_error: &str) -> bool {
    last_error.starts_with(RESTRICTED_MARKER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_retry_delay_is_bounded() {
        assert_eq!(retry_delay_seconds(0), 30);
        assert_eq!(retry_delay_seconds(1), 60);
        assert_eq!(retry_delay_seconds(6), 1_920);
        assert_eq!(retry_delay_seconds(7), 3_600);
        assert_eq!(retry_delay_seconds(100), 3_600);
    }

    #[test]
    fn restricted_marker_roundtrips() {
        // A restricted park stamps a recognizable, prefix-matchable error so
        // the API can tell "restricted, not missing" from a plain failure.
        let err = format!("{RESTRICTED_MARKER} stargazers unavailable (403)");
        assert!(is_restricted_error(&err));
        // A generic failure is NOT classified restricted.
        assert!(!is_restricted_error("http error: connection reset"));
        assert!(!is_restricted_error("repo not found: o/r"));
    }

    /// The restricted probe must look at `dead` rows, and no other counter may.
    ///
    /// The three original counters in `repo_status` all constrain themselves to
    /// `('pending', 'in_progress')`, because they describe work in flight. A
    /// restricted park is the opposite: `mark_restricted` writes `dead`, so a
    /// probe carrying the same status constraint would never see one and every
    /// restricted repository would keep reporting "queued" forever.
    #[test]
    fn restricted_probe_reads_parked_rows_not_in_flight_ones() {
        let sql = REPO_STATUS_SQL;
        let restricted_clause = sql
            .split("EXISTS(")
            .nth(3)
            .expect("repo_status has a fourth subquery for the restricted park");
        assert!(
            restricted_clause.contains("status = 'dead'"),
            "the restricted probe must read parked rows: {restricted_clause}"
        );
        assert!(
            !restricted_clause.contains("'in_progress'"),
            "a restricted park is never in flight: {restricted_clause}"
        );
        // And the in-flight counters must not have drifted onto dead rows.
        for (index, clause) in sql.split("EXISTS(").enumerate().skip(1).take(2) {
            assert!(
                clause.contains("'pending', 'in_progress'"),
                "subquery {index} describes work in flight: {clause}"
            );
        }
    }

    /// The sweep upgrades every non-GitHub history before it refreshes any
    /// GitHub one, never touches a repository nobody has published, and never
    /// overrides an existing queue row of any status.
    #[test]
    fn sweep_upgrades_first_and_respects_existing_rows() {
        let sql = STAR_HISTORY_SWEEP_SQL;
        for clause in [
            "history_complete = TRUE",
            "NOT missing",
            "metadata_fetched_at IS NOT NULL",
            "history_source IS DISTINCT FROM 'github_history'",
            "stargazers_fetched_at < $2",
            "NOT EXISTS",
            "ON CONFLICT (repo) DO NOTHING",
        ] {
            assert!(sql.contains(clause), "sweep is missing `{clause}`");
        }
        // FALSE sorts before TRUE: upgrades drain ahead of refreshes.
        assert!(sql.contains("ORDER BY (history_source IS NOT DISTINCT FROM 'github_history')"));
        let selection = sql
            .split("INSERT INTO")
            .next()
            .expect("the selection precedes the insert");
        assert!(
            !selection.contains("status"),
            "a queue row of any status must block the sweep"
        );
    }

    /// Against Postgres: the sweep offers upgrades and stale refreshes, and
    /// leaves fresh, cold, tombstoned and already-queued repositories alone.
    #[tokio::test]
    async fn sweep_offers_upgrades_and_stale_refreshes_only() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let prefix = format!("gitdebt-sweep-test-{}", std::process::id());
        let frozen = format!("{prefix}/frozen");
        let spliced = format!("{prefix}/spliced");
        let stale = format!("{prefix}/stale");
        let fresh = format!("{prefix}/fresh");
        let cold = format!("{prefix}/cold");
        let tombstoned = format!("{prefix}/tombstoned");
        let queued = format!("{prefix}/queued");
        let all = [
            frozen.clone(),
            spliced.clone(),
            stale.clone(),
            fresh.clone(),
            cold.clone(),
            tombstoned.clone(),
            queued.clone(),
        ];
        clear_migration_fixture(&db, &all).await;

        for (repo, source, complete, missing, read_hours_ago) in [
            (&frozen, Some("github_api"), true, false, None),
            (&spliced, Some("spliced"), true, false, None),
            (&stale, Some("github_history"), true, false, Some(48)),
            (&fresh, Some("github_history"), true, false, Some(1)),
            (&cold, None, false, false, None),
            (&tombstoned, Some("github_api"), true, true, None),
            (&queued, Some("github_api"), true, false, None),
        ] {
            sqlx::query(
                "INSERT INTO repos (repo, github_id, star_count, metadata_fetched_at, \
                    history_complete, history_source, missing, stargazers_fetched_at, \
                    history_splice_at, history_splice_position) \
                 VALUES ($1, 777, 10, NOW(), $2, $3, $4, \
                    NOW() - $5 * INTERVAL '1 hour', \
                    CASE WHEN $3 = 'spliced' THEN NOW() END, \
                    CASE WHEN $3 = 'spliced' THEN 1 END)",
            )
            .bind(repo)
            .bind(complete)
            .bind(source)
            .bind(missing)
            .bind(read_hours_ago.map(f64::from))
            .execute(&db.pool)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO star_fetch_queue (repo, status, priority, enqueued_at) \
             VALUES ($1, 'dead', 0, NOW())",
        )
        .bind(&queued)
        .execute(&db.pool)
        .await
        .unwrap();

        let swept =
            enqueue_star_history_sweep(&db, 5_000, Utc::now() - chrono::Duration::hours(24))
                .await
                .unwrap();
        // The sweep is global by design. Hand back every row it added outside
        // this fixture, or another suite sharing the database claims them.
        let outside: Vec<&String> = swept
            .iter()
            .filter(|repo| !repo.starts_with(&prefix))
            .collect();
        sqlx::query("DELETE FROM star_fetch_queue WHERE repo = ANY($1)")
            .bind(&outside)
            .execute(&db.pool)
            .await
            .unwrap();
        let mut offered: Vec<String> = sqlx::query_scalar(
            "SELECT repo FROM star_fetch_queue WHERE repo = ANY($1) AND status = 'pending'",
        )
        .bind(&all[..])
        .fetch_all(&db.pool)
        .await
        .unwrap();
        offered.sort();
        let mut expected = vec![frozen.clone(), spliced.clone(), stale.clone()];
        expected.sort();
        assert_eq!(offered, expected);

        // A fresh GitHub star history is never re-enqueued by an ordinary
        // offer either; a stale or legacy one is.
        sqlx::query("DELETE FROM star_fetch_queue WHERE repo = ANY($1)")
            .bind(&all[..])
            .execute(&db.pool)
            .await
            .unwrap();
        enqueue(&db, &fresh, 1, Demand::Background).await.unwrap();
        enqueue(&db, &frozen, 1, Demand::Background).await.unwrap();
        let offered: Vec<String> =
            sqlx::query_scalar("SELECT repo FROM star_fetch_queue WHERE repo = ANY($1)")
                .bind(&all[..])
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(offered, vec![frozen.clone()]);

        clear_migration_fixture(&db, &all).await;
    }

    /// A person waiting on a repository with no history is served before
    /// everything else, then other cold repositories, and refreshes of
    /// published histories last, whatever their priority. The reported
    /// position follows the same order, and a worker short of budget takes
    /// cold work only.
    #[tokio::test]
    async fn claim_order_serves_watched_cold_repos_first() {
        let Some(db) = crate::test_db::shared().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let prefix = format!("gitdebt-claim-order-{}", std::process::id());
        let watched = format!("{prefix}/watched");
        let unwatched = format!("{prefix}/unwatched");
        let refresh = format!("{prefix}/refresh");
        let all = vec![watched.clone(), unwatched.clone(), refresh.clone()];
        clear_migration_fixture(&db, &all).await;

        // A published history, stale, with a large popularity bonus.
        sqlx::query(
            "INSERT INTO repos (repo, history_complete, history_source, \
                stargazers_fetched_at, metadata_fetched_at) \
             VALUES ($1, TRUE, 'github_history', NOW() - INTERVAL '2 days', NOW())",
        )
        .bind(&refresh)
        .execute(&db.pool)
        .await
        .unwrap();
        enqueue(&db, &refresh, 9_000_000, Demand::Live)
            .await
            .unwrap();
        // Cold, asked for by background work an hour ago.
        enqueue(&db, &unwatched, 5_000, Demand::Background)
            .await
            .unwrap();
        // Cold, and somebody is looking at it now.
        enqueue(&db, &watched, 0, Demand::Live).await.unwrap();

        let position = |repo: String| {
            let db = db.clone();
            async move {
                let sql = format!("SELECT {}", position_sql());
                sqlx::query_scalar::<_, Option<i64>>(sqlx::AssertSqlSafe(sql))
                    .bind(repo)
                    .fetch_one(&db.pool)
                    .await
                    .unwrap()
                    .unwrap()
            }
        };
        let watched_at = position(watched.clone()).await;
        let unwatched_at = position(unwatched.clone()).await;
        let refresh_at = position(refresh.clone()).await;
        assert!(watched_at < unwatched_at, "{watched_at} < {unwatched_at}");
        assert!(unwatched_at < refresh_at, "{unwatched_at} < {refresh_at}");

        // A poll keeps the watched job in front without enqueuing anything.
        touch_wanted(&db, &watched).await.unwrap();

        // Other tests share this database, and their cold rows may sit ahead
        // of these. Hold every foreign claim until the end so the loops end,
        // then hand them back.
        let mut foreign = Vec::new();
        let mut cold = Vec::new();
        while cold.len() < 2 {
            let job = claim_one(&db, "order-test", true).await.unwrap().unwrap();
            assert_ne!(
                job.repo, refresh,
                "a refresh is never claimed short of budget"
            );
            if all.contains(&job.repo) {
                cold.push(job.repo);
            } else {
                foreign.push(job.repo);
            }
        }
        assert_eq!(cold, vec![watched.clone(), unwatched.clone()]);
        while let Some(job) = claim_one(&db, "order-test", true).await.unwrap() {
            assert_ne!(
                job.repo, refresh,
                "a refresh is never claimed short of budget"
            );
            foreign.push(job.repo);
        }
        let refreshed = loop {
            let job = claim_one(&db, "order-test", false).await.unwrap().unwrap();
            if job.repo == refresh {
                break job.repo;
            }
            foreign.push(job.repo);
        };
        assert_eq!(refreshed, refresh);
        sqlx::query(
            "UPDATE star_fetch_queue SET status = 'pending', worker_id = NULL, claimed_at = NULL \
             WHERE repo = ANY($1)",
        )
        .bind(&foreign)
        .execute(&db.pool)
        .await
        .unwrap();

        clear_migration_fixture(&db, &all).await;
    }

    async fn clear_migration_fixture(db: &Db, repos: &[String]) {
        for statement in [
            "DELETE FROM star_fetch_queue WHERE repo = ANY($1)",
            "DELETE FROM repos WHERE repo = ANY($1)",
        ] {
            sqlx::query(statement)
                .bind(repos)
                .execute(&db.pool)
                .await
                .unwrap();
        }
    }
}
