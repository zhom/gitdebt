//! Shared process bootstrap for the `gitdebt-api` and `gitdebt-worker`
//! binaries: env/tracing init, the Postgres + GitHub client stack both
//! processes need, the common shutdown signal and the service heartbeat.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use tracing_subscriber::{EnvFilter, fmt};

use crate::auth::GithubAppConfig;
use crate::cache::Cache;
use crate::db::Db;
use crate::github::GithubClient;
use crate::rate_limit::RateLimitTracker;

/// Everything both binaries need before doing anything useful.
pub struct Services {
    pub db: Db,
    pub cache: Cache,
    pub github: Arc<GithubClient>,
    pub gh_app: Option<GithubAppConfig>,
}

/// Load `.env` and install the tracing subscriber. Call first in `main`.
pub fn init_process() {
    let _ = dotenvy::dotenv();
    fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
}

/// Connect the shared service stack: GITHUB_TOKEN policy check, Postgres
/// (schema applied), the persistent GitHub budget tracker, the GitHub
/// client, and the optional GitHub App config.
pub async fn connect_services() -> Result<Services> {
    let token = std::env::var("GITHUB_TOKEN")
        .ok()
        .filter(|value| !value.trim().is_empty());
    if token.is_none() {
        if cfg!(debug_assertions) {
            tracing::warn!("GITHUB_TOKEN not set; unauthenticated requests are limited to 60/hour");
        } else {
            anyhow::bail!("GITHUB_TOKEN must be set in release deployments");
        }
    }

    let database_url = std::env::var("DATABASE_URL").context(
        "DATABASE_URL must be set (postgres://user:pass@host:port/db). \
                  Run `scripts/db.sh up` to start a local Postgres in Docker.",
    )?;
    let db = Db::connect(&database_url).await?;
    tracing::info!("postgres connected; schema applied");
    let cache = Cache::new(db.clone());

    let rate = Arc::new(RateLimitTracker::load(db.clone()).await?);
    let github = Arc::new(GithubClient::new(token.as_deref(), rate)?);
    let gh_app =
        GithubAppConfig::from_env().context("GitHub App config invalid; refusing to start")?;
    if gh_app.is_some() {
        tracing::info!("GitHub App OAuth configured (tokens encrypted at rest)");
    } else {
        tracing::warn!(
            "GitHub App not configured (set GITHUB_APP_CLIENT_ID, GITHUB_APP_CLIENT_SECRET, \
             GITHUB_WEBHOOK_SECRET, SESSION_SECRET, TOKEN_ENCRYPTION_KEY); \
             /auth/* and /webhooks/github will 503"
        );
    }

    Ok(Services {
        db,
        cache,
        github,
        gh_app,
    })
}

/// Bind address from `PORT` (falling back to `default_port`) and
/// `BIND_LOCAL`. `0.0.0.0` in container deployments; localhost-only when
/// `BIND_LOCAL=1` keeps dev safe.
pub fn bind_addr(default_port: u16) -> SocketAddr {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(default_port);
    let host: [u8; 4] = if std::env::var("BIND_LOCAL").ok().as_deref() == Some("1") {
        [127, 0, 0, 1]
    } else {
        [0, 0, 0, 0]
    };
    SocketAddr::from((host, port))
}

/// Resolve on Ctrl+C or SIGTERM (Docker stop / redeploy) so in-flight
/// requests finish instead of dropping connections.
pub async fn shutdown_signal() {
    use tokio::signal;
    let ctrl_c = async {
        signal::ctrl_c().await.expect("install Ctrl+C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => tracing::info!("ctrl+c received; shutting down"),
        _ = terminate => tracing::info!("SIGTERM received; shutting down"),
    }
}

/// Publish one process's liveness to Postgres. The API uses the worker row to
/// expose an API-only/mis-targeted deployment immediately instead of letting
/// cold queue jobs appear to run forever.
pub fn spawn_service_heartbeat(db: Db, service: &'static str) {
    let host = std::env::var("HOSTNAME")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let started = chrono::Utc::now();
    let instance_id = format!(
        "{service}:{host}:{}:{}",
        std::process::id(),
        started.timestamp_millis()
    );
    tokio::spawn(async move {
        if let Err(error) =
            sqlx::query("DELETE FROM service_heartbeats WHERE seen_at < NOW() - INTERVAL '7 days'")
                .execute(&db.pool)
                .await
        {
            tracing::warn!(service, %error, "stale service heartbeat cleanup failed");
        }
        loop {
            if let Err(error) = sqlx::query(
                "INSERT INTO service_heartbeats \
                    (instance_id, service, started_at, seen_at) \
                 VALUES ($1, $2, $3, NOW()) \
                 ON CONFLICT (instance_id) DO UPDATE SET seen_at = NOW()",
            )
            .bind(&instance_id)
            .bind(service)
            .bind(started)
            .execute(&db.pool)
            .await
            {
                tracing::warn!(service, %error, "service heartbeat failed");
            }
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
}
