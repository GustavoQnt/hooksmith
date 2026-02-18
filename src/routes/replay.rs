use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;
use crate::models::{event, replay};
use crate::services::forwarder;
use crate::services::idempotency::IdempotencyGuard;
use crate::services::security;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ReplayParams {
    pub to: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/events/{id}/replay", post(replay_event))
}

async fn replay_event(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<ReplayParams>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    security::ensure_admin_authorized(&headers, &state.config.admin_token)?;

    let evt = event::get_event(&state.db, &id).await?;

    // Determine target URL
    let target = if let Some(to) = &params.to {
        to.clone()
    } else {
        state
            .config
            .source(&evt.source)
            .map(|s| s.target.clone())
            .ok_or_else(|| {
                AppError::BadRequest(format!(
                    "No target configured for source '{}'. Use ?to=<url> to specify one.",
                    evt.source
                ))
            })?
    };
    security::validate_replay_target(&target, &state.config.replay_target_allowlist)?;

    // Check idempotency lock
    let guard = IdempotencyGuard::new(
        state.replay_locks.clone(),
        state.config.replay_lock_seconds,
    );
    if !guard.try_acquire(&id).await {
        return Err(AppError::Conflict(format!(
            "Replay for event {id} is locked. Try again in {} seconds.",
            state.config.replay_lock_seconds
        )));
    }

    // Forward
    let result = forwarder::forward_event(
        &state.http_client,
        &evt,
        &target,
        state.config.upstream_retries,
    )
    .await?;

    let replay_id = ulid::Ulid::new().to_string();
    let log = replay::ReplayLog {
        id: replay_id,
        event_id: id.clone(),
        target_url: target,
        status_code: result.status_code,
        response_body: result.response_body.clone(),
        error_message: result.error_message.clone(),
        duration_ms: Some(result.duration_ms),
        created_at: String::new(), // DB default
    };

    replay::insert_replay_log(&state.db, &log).await?;

    Ok(axum::Json(json!({
        "replay_id": log.id,
        "event_id": id,
        "status_code": result.status_code,
        "duration_ms": result.duration_ms,
        "error": result.error_message,
    })))
}
