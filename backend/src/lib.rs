pub mod agent_docs;
pub mod agent_embeds;
pub mod agent_log;
pub mod agent_markdown;
pub mod agent_pages;
pub mod agent_prompt;
pub mod agent_report;
pub mod aggregate;
pub mod analyzer;
pub mod animated_gif;
pub mod api;
pub mod auth;
pub mod badge;
pub mod bootstrap;
pub mod bot;
pub mod brand;
pub mod cache;
pub mod cards;
pub mod catalog;
pub mod chart;
pub mod code_count;
pub mod crew;
pub mod crypto;
pub mod db;
pub mod endpoints;
pub mod export;
pub mod first_read;
pub mod github;
pub mod github_app;
pub mod github_rank;
pub mod github_search;
pub mod leaderboard;
pub mod leaderboard_api;
pub mod mcp;
pub mod milestone_speed;
pub mod moments;
pub mod motion;
pub mod og;
pub mod overlay_sheet;
pub mod packages;
pub mod people;
pub mod progress;
pub mod queue;
pub mod raster;
pub mod rate_limit;
pub mod readme_check;
pub mod readme_fix;
pub mod redis;
pub mod repo_analysis;
pub mod repo_charts;
pub mod repo_endpoints;
pub mod repo_history;
pub mod repo_stats;
pub mod robot;
pub mod robot_card;
mod robot_endpoints;
pub mod robot_film;
pub mod robot_reel;
mod safe_copy;
pub mod sheet;
pub mod shield;
pub mod site_pages;
pub mod skyline;
pub mod solids;
pub mod star_history;
pub mod star_insights;
pub mod star_sheet;
pub mod streak;
pub mod texture;
pub mod theme;
pub mod usage;
pub mod webhook;
pub mod worker;

/// Postgres handles for DB-backed tests, shared by the unit tests in this
/// crate and by the integration suites in `backend/tests/`.
///
/// Each `#[tokio::test]` runs on its own runtime, so a pool cannot be shared
/// between tests (sqlx ties pool background tasks to the creating runtime).
/// Every test therefore opens its own small pool, but only the first one
/// applies the schema: re-running the idempotent DDL while other tests hold
/// row locks deadlocks in Postgres.
#[doc(hidden)]
pub mod test_db {
    use crate::db::Db;

    /// Connections per test pool. Test threads run in parallel, so these sum
    /// against Postgres' connection limit.
    const TEST_POOL_SIZE: u32 = 2;

    static SCHEMA_APPLIED: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);

    /// A pool on the test database, applying the schema on first use.
    pub async fn connect(database_url: &str) -> anyhow::Result<Db> {
        {
            let mut applied = SCHEMA_APPLIED.lock().await;
            if !*applied {
                Db::connect_with_pool_size(database_url, TEST_POOL_SIZE).await?;
                *applied = true;
            }
        }
        Db::connect_pool_only(database_url, TEST_POOL_SIZE).await
    }

    /// The test database, or `None` when `GITDEBT_TEST_DATABASE_URL` is unset
    /// so DB-backed tests can skip instead of failing.
    pub async fn shared() -> Option<Db> {
        let url = std::env::var("GITDEBT_TEST_DATABASE_URL").ok()?;
        Some(connect(&url).await.expect("connect test db"))
    }
}
