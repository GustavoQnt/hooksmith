use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ReplayLog {
    pub id: String,
    pub event_id: String,
    pub target_url: String,
    pub status_code: Option<i32>,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

pub async fn insert_replay_log(pool: &SqlitePool, log: &ReplayLog) -> Result<(), AppError> {
    sqlx::query(
        r#"INSERT INTO replay_log (id, event_id, target_url, status_code, response_body, error_message, duration_ms)
           VALUES (?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&log.id)
    .bind(&log.event_id)
    .bind(&log.target_url)
    .bind(log.status_code)
    .bind(&log.response_body)
    .bind(&log.error_message)
    .bind(log.duration_ms)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_replays_for_event(
    pool: &SqlitePool,
    event_id: &str,
) -> Result<Vec<ReplayLog>, AppError> {
    let replays = sqlx::query_as::<_, ReplayLog>(
        "SELECT * FROM replay_log WHERE event_id = ? ORDER BY id DESC",
    )
    .bind(event_id)
    .fetch_all(pool)
    .await?;
    Ok(replays)
}
