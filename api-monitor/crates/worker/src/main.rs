//! Checker worker.
//!
//! Step 1 (this scaffold): boots, runs migrations, and logs how many monitors are due.
//! Step 2 replaces `tick` with the real loop:
//!   claim due monitors  (SELECT ... FOR UPDATE SKIP LOCKED, bump next_check_at)
//!   -> resolve DNS and reject blocked IPs (apimon_core::validate::is_blocked_ip)
//!   -> run the HTTP check with a timeout and body-size cap
//!   -> INSERT into `checks`, update monitor state, open/resolve incidents.

use std::time::Duration;

use anyhow::Context;
use sqlx::PgPool;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    apimon_core::init_tracing();

    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let tick_secs: u64 = std::env::var("WORKER_TICK_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);

    let pool = apimon_core::db::connect(&database_url).await?;
    apimon_core::db::migrate(&pool).await?;

    tracing::info!(tick_secs, "worker started");

    let shutdown = apimon_core::shutdown_signal();
    tokio::pin!(shutdown);
    let mut interval = tokio::time::interval(Duration::from_secs(tick_secs));

    loop {
        tokio::select! {
            _ = interval.tick() => {
                if let Err(err) = tick(&pool).await {
                    tracing::error!(error = ?err, "scheduler tick failed");
                }
            }
            _ = &mut shutdown => {
                tracing::info!("shutting down");
                break;
            }
        }
    }
    Ok(())
}

async fn tick(pool: &PgPool) -> anyhow::Result<()> {
    let due: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM monitors WHERE enabled AND next_check_at <= now()",
    )
    .fetch_one(pool)
    .await?;
    tracing::info!(due, "tick (checker not implemented yet)");
    Ok(())
}
