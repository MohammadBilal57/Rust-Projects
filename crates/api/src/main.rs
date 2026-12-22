mod auth;
mod error;
mod routes;
mod state;

use std::sync::Arc;

use anyhow::Context;
use axum::{extract::DefaultBodyLimit, http::HeaderValue};
use tower_http::{
    cors::{AllowOrigin, Any, CorsLayer},
    trace::TraceLayer,
};

use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    apimon_core::init_tracing();

    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let jwt_secret = std::env::var("JWT_SECRET").context("JWT_SECRET must be set")?;
    anyhow::ensure!(jwt_secret.len() >= 32, "JWT_SECRET must be at least 32 characters");
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let jwt_ttl_hours: i64 = std::env::var("JWT_TTL_HOURS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(24 * 7);
    let cors_origin =
        std::env::var("CORS_ORIGIN").unwrap_or_else(|_| "http://localhost:5173".into());

    let pool = apimon_core::db::connect(&database_url).await?;
    apimon_core::db::migrate(&pool).await?;

    let state = AppState {
        pool,
        jwt_secret: Arc::new(jwt_secret),
        jwt_ttl_hours,
    };

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::exact(
            HeaderValue::from_str(&cors_origin).context("CORS_ORIGIN is not a valid header value")?,
        ))
        .allow_methods(Any)
        .allow_headers(Any);

    let app = routes::router(state)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("api listening on {bind_addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(apimon_core::shutdown_signal())
        .await?;
    Ok(())
}
