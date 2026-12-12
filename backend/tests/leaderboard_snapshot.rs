//! Exercises the snapshot refresh transaction against real Postgres.

use chrono::NaiveDate;
use gitdebt::leaderboard;
use sqlx::Row;

#[tokio::test]
async fn refresh_measures_complete_series_and_keeps_the_previous_date() {
    let Ok(url) = std::env::var("GITDEBT_TEST_DATABASE_URL") else {
        eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
        return;
    };
    let db = gitdebt::test_db::connect(&url)
        .await
        .expect("connect test db");
    let prefix = format!("leaderboard-test-{}", std::process::id());
    let measured = format!("{prefix}/daily");
    let archive = format!("{prefix}/archive");
    cleanup(&db, &prefix).await;

    // Read just now, so it holds every date the snapshot can end on.
    sqlx::query(
        "INSERT INTO repos (repo, history_complete, history_source, star_count, \
            metadata_fetched_at, stargazers_fetched_at, language) \
         VALUES ($1, TRUE, 'github_history', 5, NOW(), NOW(), 'Rust'), \
                ($2, TRUE, 'gh_archive', 3, NOW(), NULL, NULL)",
    )
    .bind(&measured)
    .bind(&archive)
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO repo_star_days (repo, starred_on, stars, position_before) \
         VALUES ($1, '2020-01-01T00:00:00Z', 5, 0)",
    )
    .bind(&measured)
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM leaderboard_snapshot_state")
        .execute(&db.pool)
        .await
        .unwrap();

    assert!(leaderboard::refresh_if_stale(&db).await.unwrap());
    let row = sqlx::query(
        "SELECT stars, language, gained_1, gained_365, stars_through, spark \
         FROM leaderboard_entries WHERE repo = $1",
    )
    .bind(&measured)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<i64, _>("stars"), 5);
    assert_eq!(
        row.get::<Option<String>, _>("language").as_deref(),
        Some("Rust")
    );
    assert_eq!(row.get::<Option<i64>, _>("gained_1"), Some(0));
    assert_eq!(row.get::<Option<i64>, _>("gained_365"), Some(0));
    assert_eq!(row.get::<Option<i64>, _>("stars_through"), Some(5));
    assert_eq!(
        row.get::<Option<Vec<i32>>, _>("spark")
            .map(|spark| spark.len()),
        Some(leaderboard::SPARK_DAYS as usize)
    );
    // An archive series is ranked by its total and never measured by date.
    let archive_window: Option<i64> =
        sqlx::query_scalar("SELECT gained_7 FROM leaderboard_entries WHERE repo = $1")
            .bind(&archive)
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(archive_window, None);

    // Nothing moved, so nothing is rebuilt.
    assert!(!leaderboard::refresh_if_stale(&db).await.unwrap());

    // When the date advances, the replaced snapshot is kept for movement.
    let as_of: NaiveDate = sqlx::query_scalar(
        "UPDATE leaderboard_snapshot_state SET as_of = as_of - 1 RETURNING as_of",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert!(leaderboard::refresh_if_stale(&db).await.unwrap());
    let previous_as_of: Option<NaiveDate> =
        sqlx::query_scalar("SELECT previous_as_of FROM leaderboard_snapshot_state")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(previous_as_of, Some(as_of));
    let kept: i64 = sqlx::query_scalar("SELECT stars FROM leaderboard_previous WHERE repo = $1")
        .bind(&measured)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(kept, 5);

    cleanup(&db, &prefix).await;
    db.pool.close().await;
}

async fn cleanup(db: &gitdebt::db::Db, prefix: &str) {
    for statement in [
        "DELETE FROM repo_star_days WHERE repo LIKE $1",
        "DELETE FROM leaderboard_entries WHERE repo LIKE $1",
        "DELETE FROM leaderboard_previous WHERE repo LIKE $1",
        "DELETE FROM repos WHERE repo LIKE $1",
    ] {
        sqlx::query(statement)
            .bind(format!("{prefix}/%"))
            .execute(&db.pool)
            .await
            .unwrap();
    }
}
