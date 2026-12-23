use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use apimon_core::{
    models::{Monitor, MONITOR_COLUMNS},
    plan::Plan,
    validate::validate_monitor_url,
};

use crate::{auth::AuthUser, error::ApiError, state::AppState};

const DEFAULT_INTERVAL_S: i32 = 300;
const DEFAULT_TIMEOUT_MS: i32 = 10_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_one).patch(update).delete(remove))
}

#[derive(Deserialize)]
struct CreateMonitor {
    name: String,
    url: String,
    method: Option<String>,
    expected_status: Option<i32>,
    timeout_ms: Option<i32>,
    interval_s: Option<i32>,
}

#[derive(Deserialize)]
struct UpdateMonitor {
    name: Option<String>,
    url: Option<String>,
    method: Option<String>,
    expected_status: Option<i32>,
    timeout_ms: Option<i32>,
    interval_s: Option<i32>,
    enabled: Option<bool>,
}

/// The user-editable fields, validated together for both create and update.
struct Fields {
    name: String,
    url: String,
    method: String,
    expected_status: i32,
    timeout_ms: i32,
    interval_s: i32,
}

impl Fields {
    fn validate(&mut self, plan: Plan) -> Result<(), ApiError> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() || self.name.chars().count() > 100 {
            return Err(bad("name must be 1-100 characters"));
        }

        self.url = validate_monitor_url(&self.url).map_err(ApiError::BadRequest)?.to_string();

        self.method = self.method.trim().to_uppercase();
        if !matches!(self.method.as_str(), "GET" | "HEAD" | "POST") {
            return Err(bad("method must be GET, HEAD or POST"));
        }
        if !(100..=599).contains(&self.expected_status) {
            return Err(bad("expected_status must be between 100 and 599"));
        }
        if !(1_000..=30_000).contains(&self.timeout_ms) {
            return Err(bad("timeout_ms must be between 1000 and 30000"));
        }
        if self.interval_s > 86_400 {
            return Err(bad("interval_s must be at most 86400"));
        }
        if self.interval_s < plan.min_interval_s() {
            return Err(ApiError::PlanLimit(format!(
                "the {} plan allows a minimum interval of {} seconds",
                plan.as_str(),
                plan.min_interval_s()
            )));
        }
        Ok(())
    }
}

fn bad(msg: &str) -> ApiError {
    ApiError::BadRequest(msg.to_string())
}

async fn load_plan(pool: &PgPool, user_id: Uuid) -> Result<Plan, ApiError> {
    let plan: Option<String> = sqlx::query_scalar("SELECT plan FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    plan.map(|p| Plan::parse(&p)).ok_or(ApiError::Unauthorized)
}

async fn fetch_owned(pool: &PgPool, id: Uuid, user_id: Uuid) -> Result<Monitor, ApiError> {
    let sql = format!("SELECT {MONITOR_COLUMNS} FROM monitors WHERE id = $1 AND user_id = $2");
    sqlx::query_as::<_, Monitor>(&sql)
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn list(State(state): State<AppState>, auth: AuthUser) -> Result<Json<Vec<Monitor>>, ApiError> {
    let sql = format!(
        "SELECT {MONITOR_COLUMNS} FROM monitors WHERE user_id = $1 ORDER BY created_at DESC"
    );
    let monitors = sqlx::query_as::<_, Monitor>(&sql)
        .bind(auth.id)
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(monitors))
}

async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateMonitor>,
) -> Result<(StatusCode, Json<Monitor>), ApiError> {
    let plan = load_plan(&state.pool, auth.id).await?;

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM monitors WHERE user_id = $1")
        .bind(auth.id)
        .fetch_one(&state.pool)
        .await?;
    if count >= plan.max_monitors() {
        return Err(ApiError::PlanLimit(format!(
            "the {} plan allows up to {} monitors",
            plan.as_str(),
            plan.max_monitors()
        )));
    }

    let mut f = Fields {
        name: body.name,
        url: body.url,
        method: body.method.unwrap_or_else(|| "GET".into()),
        expected_status: body.expected_status.unwrap_or(200),
        timeout_ms: body.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS),
        interval_s: body.interval_s.unwrap_or(DEFAULT_INTERVAL_S),
    };
    f.validate(plan)?;

    let sql = format!(
        "INSERT INTO monitors (user_id, name, url, method, expected_status, timeout_ms, interval_s) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {MONITOR_COLUMNS}"
    );
    let monitor = sqlx::query_as::<_, Monitor>(&sql)
        .bind(auth.id)
        .bind(&f.name)
        .bind(&f.url)
        .bind(&f.method)
        .bind(f.expected_status)
        .bind(f.timeout_ms)
        .bind(f.interval_s)
        .fetch_one(&state.pool)
        .await?;

    Ok((StatusCode::CREATED, Json(monitor)))
}

async fn get_one(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Monitor>, ApiError> {
    Ok(Json(fetch_owned(&state.pool, id, auth.id).await?))
}

async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMonitor>,
) -> Result<Json<Monitor>, ApiError> {
    let plan = load_plan(&state.pool, auth.id).await?;
    let existing = fetch_owned(&state.pool, id, auth.id).await?;

    let mut f = Fields {
        name: body.name.unwrap_or_else(|| existing.name.clone()),
        url: body.url.unwrap_or_else(|| existing.url.clone()),
        method: body.method.unwrap_or_else(|| existing.method.clone()),
        expected_status: body.expected_status.unwrap_or(existing.expected_status),
        timeout_ms: body.timeout_ms.unwrap_or(existing.timeout_ms),
        interval_s: body.interval_s.unwrap_or(existing.interval_s),
    };
    f.validate(plan)?;
    let enabled = body.enabled.unwrap_or(existing.enabled);

    // If what is being checked changed (or the monitor was just re-enabled),
    // forget the old state and check again right away.
    let reset = f.url != existing.url
        || f.method != existing.method
        || f.expected_status != existing.expected_status
        || (enabled && !existing.enabled);

    let sql = format!(
        "UPDATE monitors SET name = $3, url = $4, method = $5, expected_status = $6, \
                timeout_ms = $7, interval_s = $8, enabled = $9, \
                state = CASE WHEN $10 THEN 'unknown' ELSE state END, \
                consecutive_failures = CASE WHEN $10 THEN 0 ELSE consecutive_failures END, \
                next_check_at = CASE WHEN $10 THEN now() ELSE next_check_at END \
         WHERE id = $1 AND user_id = $2 RETURNING {MONITOR_COLUMNS}"
    );
    let monitor = sqlx::query_as::<_, Monitor>(&sql)
        .bind(id)
        .bind(auth.id)
        .bind(&f.name)
        .bind(&f.url)
        .bind(&f.method)
        .bind(f.expected_status)
        .bind(f.timeout_ms)
        .bind(f.interval_s)
        .bind(enabled)
        .bind(reset)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;

    Ok(Json(monitor))
}

async fn remove(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let result = sqlx::query("DELETE FROM monitors WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(auth.id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
