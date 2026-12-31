//! Integration tests for the `login → public repos` mapping cache backing
//! the org/user aggregate charts, against a real Postgres.
//!
//! Gated on `GITDEBT_TEST_DATABASE_URL` (same convention as
//! `queue_and_analyze.rs`) so `cargo test` stays green in environments
//! without a database. To run:
//!
//! ```bash
//! scripts/db.sh up
//! GITDEBT_TEST_DATABASE_URL=postgres://gitdebt:gitdebt@localhost:5432/gitdebt \
//!   cargo test --test login_repos
//! ```
//!
//! What these lock down is the cache invariant from CLAUDE.md applied to
//! the new tables: readers never trust partial data (`get_login_repos`
//! returns `None` unless `complete = TRUE`), and writers commit atomically
//! (`put_login_repos` replaces the whole set + flips the flag in one
//! transaction; `mark_login_missing` tombstones + clears rows in one
//! transaction).

use std::sync::OnceLock;

use chrono::{Duration, Utc};
use gitdebt::cache::{Cache, LoginListFacts};
use gitdebt::db::Db;
use gitdebt::github::AccountKind;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::Mutex;

static SCHEMA_READY: OnceLock<()> = OnceLock::new();
static SCHEMA_LOCK: Mutex<()> = Mutex::const_new(());

async fn test_db() -> Option<Db> {
    let url = std::env::var("GITDEBT_TEST_DATABASE_URL").ok()?;

    let schema_guard = SCHEMA_LOCK.lock().await;
    if SCHEMA_READY.get().is_none() {
        let db = gitdebt::test_db::connect(&url)
            .await
            .expect("connect test db");
        SCHEMA_READY.set(()).expect("schema initialized once");
        return Some(db);
    }
    drop(schema_guard);

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect test pool");
    Some(Db { pool })
}

/// Account facts for the cases that don't exercise the account kind.
fn user_facts() -> LoginListFacts {
    LoginListFacts {
        kind: AccountKind::User,
        public_repos: None,
        truncated: false,
    }
}

async fn cleanup(db: &Db, login: &str) {
    let _ = sqlx::query("DELETE FROM login_repos WHERE login = $1")
        .bind(login)
        .execute(&db.pool)
        .await;
    let _ = sqlx::query("DELETE FROM login_repo_lists WHERE login = $1")
        .bind(login)
        .execute(&db.pool)
        .await;
}

#[tokio::test]
async fn unknown_login_reads_as_none() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-unknown";
    cleanup(&db, login).await;

    assert!(cache.get_login_repos_meta(login).await.unwrap().is_none());
    assert!(cache.get_login_repos(login).await.unwrap().is_none());
}

#[tokio::test]
async fn put_then_get_roundtrip_in_rank_order() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-roundtrip";
    cleanup(&db, login).await;

    // Input order (stars-desc, per the aggregate module) is the rank.
    let repos = vec![
        (format!("{login}/big"), 500i64),
        (format!("{login}/mid"), 50i64),
        (format!("{login}/small"), 5i64),
    ];
    cache
        .put_login_repos(login, &repos, user_facts())
        .await
        .unwrap();

    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(meta.complete, "put marks the list complete");
    assert!(!meta.missing);
    assert!(meta.fetched_at.is_some(), "put stamps fetched_at");
    assert!(
        meta.fresh_within(chrono::Duration::hours(1)),
        "a just-written list is fresh"
    );

    let got = cache.get_login_repos(login).await.unwrap().unwrap();
    assert_eq!(got, repos, "read returns the exact set in rank order");

    cleanup(&db, login).await;
}

#[tokio::test]
async fn put_replaces_wholesale_not_merges() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-replace";
    cleanup(&db, login).await;

    let first = vec![
        (format!("{login}/gone"), 100i64),
        (format!("{login}/kept"), 10i64),
    ];
    cache
        .put_login_repos(login, &first, user_facts())
        .await
        .unwrap();

    // Second fetch: `gone` was deleted upstream, `new` appeared, `kept`'s
    // count changed. The visible set must be exactly the new one.
    let second = vec![
        (format!("{login}/new"), 900i64),
        (format!("{login}/kept"), 12i64),
    ];
    cache
        .put_login_repos(login, &second, user_facts())
        .await
        .unwrap();

    let got = cache.get_login_repos(login).await.unwrap().unwrap();
    assert_eq!(
        got, second,
        "old rows are gone, counts updated, rank re-derived"
    );

    cleanup(&db, login).await;
}

#[tokio::test]
async fn incomplete_list_is_never_served() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-partial";
    cleanup(&db, login).await;

    // Simulate a writer that died mid-replace: meta row exists with
    // complete = FALSE and some rows present (what a crashed transaction
    // could NOT actually leave behind — but what a bug in a future writer
    // might). The reader must refuse to serve it.
    sqlx::query(
        "INSERT INTO login_repo_lists (login, fetched_at, complete, missing) \
         VALUES ($1, NOW(), FALSE, FALSE)",
    )
    .bind(login)
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO login_repos (login, repo, stars, rank) VALUES ($1, $2, 1, 0)")
        .bind(login)
        .bind(format!("{login}/half-written"))
        .execute(&db.pool)
        .await
        .unwrap();

    assert!(
        cache.get_login_repos(login).await.unwrap().is_none(),
        "readers never trust partial data: complete = FALSE ⇒ None"
    );
    // The meta read still works so callers can decide to re-fetch.
    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(!meta.complete);

    cleanup(&db, login).await;
}

#[tokio::test]
async fn missing_tombstone_clears_rows_and_put_clears_tombstone() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-missing";
    cleanup(&db, login).await;

    // Cached list exists, then GitHub starts 404ing the login.
    let repos = vec![(format!("{login}/r"), 3i64)];
    cache
        .put_login_repos(login, &repos, user_facts())
        .await
        .unwrap();
    cache.mark_login_missing(login).await.unwrap();

    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(meta.missing, "tombstone recorded");
    assert!(!meta.complete, "tombstone clears completeness");
    assert!(meta.fetched_at.is_some(), "tombstone is TTL-stamped");
    assert!(
        cache.get_login_repos(login).await.unwrap().is_none(),
        "no rows served for a tombstoned login"
    );
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM login_repos WHERE login = $1")
        .bind(login)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "tombstone deletes the cached rows");

    // A later successful fetch (account recreated / renamed back) clears
    // the tombstone atomically.
    cache
        .put_login_repos(login, &repos, user_facts())
        .await
        .unwrap();
    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(!meta.missing);
    assert!(meta.complete);
    assert_eq!(cache.get_login_repos(login).await.unwrap().unwrap(), repos);

    cleanup(&db, login).await;
}

/// A login is a first-class profile subject whether it is a user or an
/// organization, and the two are listed through different GitHub endpoints.
/// The resolved kind must survive the cache round trip, together with the
/// coverage facts that let a capped organization list describe itself.
#[tokio::test]
async fn account_kind_and_coverage_survive_the_cache_round_trip() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-org";
    cleanup(&db, login).await;

    let repos = vec![(format!("{login}/flagship"), 90_000i64)];
    cache
        .put_login_repos(
            login,
            &repos,
            LoginListFacts {
                kind: AccountKind::Organization,
                public_repos: Some(2_913),
                truncated: true,
            },
        )
        .await
        .unwrap();

    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert_eq!(meta.account_kind, Some(AccountKind::Organization));
    assert_eq!(meta.public_repos, Some(2_913));
    assert!(
        meta.list_truncated,
        "a page-capped walk must remember that it was capped"
    );
    assert!(meta.complete, "the rows themselves are complete and served");
    assert_eq!(cache.get_login_repos(login).await.unwrap().unwrap(), repos);

    // The account is re-listed after the background walk finishes: the
    // truncation flag and the counts are replaced, never merged.
    cache
        .put_login_repos(
            login,
            &repos,
            LoginListFacts {
                kind: AccountKind::Organization,
                public_repos: Some(2_920),
                truncated: false,
            },
        )
        .await
        .unwrap();
    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(!meta.list_truncated);
    assert_eq!(meta.public_repos, Some(2_920));

    // A later 404 clears the account facts along with the rows, so a
    // tombstone never carries stale coverage numbers.
    cache.mark_login_missing(login).await.unwrap();
    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(meta.missing);
    assert_eq!(meta.account_kind, None);
    assert_eq!(meta.public_repos, None);
    assert!(!meta.list_truncated);

    cleanup(&db, login).await;
}

#[tokio::test]
async fn empty_repo_list_is_a_valid_complete_list() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    let login = "gitdebt-test-login-empty";
    cleanup(&db, login).await;

    // A login with zero public repos caches an empty-but-complete list, so
    // the aggregate doesn't re-hit GitHub on every request.
    cache
        .put_login_repos(login, &[], user_facts())
        .await
        .unwrap();
    let meta = cache.get_login_repos_meta(login).await.unwrap().unwrap();
    assert!(meta.complete);
    let got = cache.get_login_repos(login).await.unwrap().unwrap();
    assert!(got.is_empty());

    cleanup(&db, login).await;
}

/// The owner sweep reads each account once: a claim hides the account from the
/// other workers without publishing anything, and a listed or missing account
/// never comes back.
#[tokio::test]
async fn an_owner_is_claimed_once_and_stays_unreadable_until_listed() {
    let Some(db) = test_db().await else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let cache = Cache::new(db.clone());
    // More stars than any other fixture, so these are the first two pages of
    // the sitemap order.
    let owners = [
        ("gitdebt-test-owner-first", i64::MAX),
        ("gitdebt-test-owner-second", i64::MAX - 1),
    ];
    let [first, second] = owners.map(|(login, _)| login);
    for (login, stars) in owners {
        cleanup(&db, login).await;
        sqlx::query(
            "INSERT INTO repos (repo, star_count, view_count, history_complete, missing, \
                                metadata_fetched_at) \
             VALUES ($1, $2, 3, TRUE, FALSE, NOW()) \
             ON CONFLICT (repo) DO UPDATE SET star_count = EXCLUDED.star_count",
        )
        .bind(format!("{login}/repo"))
        .bind(stars)
        .execute(&db.pool)
        .await
        .unwrap();
    }
    let claim = async |claimed_before| cache.claim_unlisted_owner(2, claimed_before).await.unwrap();
    let hour_ago = Utc::now() - Duration::hours(1);

    let (one, other) = tokio::join!(claim(hour_ago), claim(hour_ago));
    let mut claimed: Vec<String> = [one, other].into_iter().flatten().collect();
    // Two workers that ask at the same moment may collide on one account. The
    // one that loses asks again.
    while let Some(login) = claim(hour_ago).await {
        claimed.push(login);
    }
    claimed.sort();
    assert_eq!(claimed, [first, second]);
    assert!(cache.get_login_repos(first).await.unwrap().is_none());

    // A read that failed left only the claim, and the claim runs out.
    let later = Utc::now() + Duration::minutes(1);
    assert_eq!(claim(later).await.as_deref(), Some(first));

    cache
        .put_login_repos(first, &[], user_facts())
        .await
        .unwrap();
    cache.mark_login_missing(second).await.unwrap();
    assert_eq!(claim(later).await, None);

    for (login, _) in owners {
        cleanup(&db, login).await;
        sqlx::query("DELETE FROM repos WHERE repo = $1")
            .bind(format!("{login}/repo"))
            .execute(&db.pool)
            .await
            .unwrap();
    }
}
