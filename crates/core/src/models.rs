use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

pub const USER_COLUMNS: &str = "id, email, password_hash, plan, created_at";

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub plan: String,
    pub created_at: DateTime<Utc>,
}

pub const MONITOR_COLUMNS: &str = "id, user_id, name, url, method, expected_status, timeout_ms, \
     interval_s, enabled, state, consecutive_failures, next_check_at, created_at";

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Monitor {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub url: String,
    pub method: String,
    pub expected_status: i32,
    pub timeout_ms: i32,
    pub interval_s: i32,
    pub enabled: bool,
    /// `unknown` | `up` | `down`
    pub state: String,
    pub consecutive_failures: i32,
    pub next_check_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}
