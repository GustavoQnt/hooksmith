use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WebhookEvent {
    pub id: String,
    pub source: String,
    pub method: String,
    pub headers: String,
    pub body: Vec<u8>,
    pub content_type: String,
    pub query_string: String,
    pub remote_addr: Option<String>,
    pub status: String,
    pub hmac_valid: Option<i32>,
    pub created_at: String,
    pub forwarded_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct EventSummary {
    pub id: String,
    pub source: String,
    pub method: String,
    pub content_type: String,
    pub status: String,
    pub hmac_valid: Option<i32>,
    pub created_at: String,
    pub body_size: i64,
}

#[derive(Debug, Deserialize)]
pub struct ListParams {
    pub source: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

pub async fn insert_event(pool: &SqlitePool, event: &WebhookEvent) -> Result<(), AppError> {
    sqlx::query(
        r#"INSERT INTO events (id, source, method, headers, body, content_type, query_string, remote_addr, status, hmac_valid, created_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
    )
    .bind(&event.id)
    .bind(&event.source)
    .bind(&event.method)
    .bind(&event.headers)
    .bind(&event.body)
    .bind(&event.content_type)
    .bind(&event.query_string)
    .bind(&event.remote_addr)
    .bind(&event.status)
    .bind(event.hmac_valid)
    .bind(&event.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_events(
    pool: &SqlitePool,
    params: &ListParams,
) -> Result<Vec<EventSummary>, AppError> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * per_page;

    let events = match (&params.source, &params.status) {
        (Some(source), Some(status)) => {
            sqlx::query_as::<_, EventSummary>(
                r#"SELECT id, source, method, content_type, status, hmac_valid, created_at, length(body) as body_size
                   FROM events WHERE source = ? AND status = ? ORDER BY id DESC LIMIT ? OFFSET ?"#,
            )
            .bind(source)
            .bind(status)
            .bind(per_page)
            .bind(offset)
            .fetch_all(pool)
            .await?
        }
        (Some(source), None) => {
            sqlx::query_as::<_, EventSummary>(
                r#"SELECT id, source, method, content_type, status, hmac_valid, created_at, length(body) as body_size
                   FROM events WHERE source = ? ORDER BY id DESC LIMIT ? OFFSET ?"#,
            )
            .bind(source)
            .bind(per_page)
            .bind(offset)
            .fetch_all(pool)
            .await?
        }
        (None, Some(status)) => {
            sqlx::query_as::<_, EventSummary>(
                r#"SELECT id, source, method, content_type, status, hmac_valid, created_at, length(body) as body_size
                   FROM events WHERE status = ? ORDER BY id DESC LIMIT ? OFFSET ?"#,
            )
            .bind(status)
            .bind(per_page)
            .bind(offset)
            .fetch_all(pool)
            .await?
        }
        (None, None) => {
            sqlx::query_as::<_, EventSummary>(
                r#"SELECT id, source, method, content_type, status, hmac_valid, created_at, length(body) as body_size
                   FROM events ORDER BY id DESC LIMIT ? OFFSET ?"#,
            )
            .bind(per_page)
            .bind(offset)
            .fetch_all(pool)
            .await?
        }
    };

    Ok(events)
}

pub async fn count_events(
    pool: &SqlitePool,
    source: Option<&str>,
    status: Option<&str>,
) -> Result<i64, AppError> {
    let count: (i64,) = match (source, status) {
        (Some(s), Some(st)) => {
            sqlx::query_as("SELECT COUNT(*) FROM events WHERE source = ? AND status = ?")
                .bind(s)
                .bind(st)
                .fetch_one(pool)
                .await?
        }
        (Some(s), None) => {
            sqlx::query_as("SELECT COUNT(*) FROM events WHERE source = ?")
                .bind(s)
                .fetch_one(pool)
                .await?
        }
        (None, Some(st)) => {
            sqlx::query_as("SELECT COUNT(*) FROM events WHERE status = ?")
                .bind(st)
                .fetch_one(pool)
                .await?
        }
        (None, None) => {
            sqlx::query_as("SELECT COUNT(*) FROM events")
                .fetch_one(pool)
                .await?
        }
    };
    Ok(count.0)
}

pub async fn get_event(pool: &SqlitePool, id: &str) -> Result<WebhookEvent, AppError> {
    sqlx::query_as::<_, WebhookEvent>("SELECT * FROM events WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Event {id} not found")))
}

pub async fn update_event_status(
    pool: &SqlitePool,
    id: &str,
    status: &str,
    forwarded_at: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE events SET status = ?, forwarded_at = COALESCE(?, forwarded_at) WHERE id = ?")
        .bind(status)
        .bind(forwarded_at)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_hmac_status(
    pool: &SqlitePool,
    id: &str,
    valid: bool,
) -> Result<(), AppError> {
    sqlx::query("UPDATE events SET hmac_valid = ? WHERE id = ?")
        .bind(valid as i32)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_event(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM events WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Event {id} not found")));
    }
    Ok(())
}

pub async fn purge_expired_events(
    pool: &SqlitePool,
    retention_days: u64,
) -> Result<u64, AppError> {
    let window = format!("-{} days", retention_days);
    let result = sqlx::query(
        "DELETE FROM events WHERE datetime(created_at) < datetime('now', ?)",
    )
    .bind(window)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}
