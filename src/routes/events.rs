use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::routing::{delete, get};
use axum::Router;
use axum::http::StatusCode;
use serde_json::json;

use crate::error::AppError;
use crate::models::event::{self, ListParams};
use crate::services::curl;
use crate::services::security;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/events", get(list_events))
        .route("/api/events/{id}", get(get_event).delete(delete_event))
        .route("/api/events/{id}/curl", get(get_curl))
}

async fn list_events(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<impl IntoResponse, AppError> {
    let total = event::count_events(
        &state.db,
        params.source.as_deref(),
        params.status.as_deref(),
    )
    .await?;
    let events = event::list_events(&state.db, &params).await?;
    let page = params.page.unwrap_or(1);
    let per_page = params.per_page.unwrap_or(50);

    Ok(axum::Json(json!({
        "events": events,
        "total": total,
        "page": page,
        "per_page": per_page,
    })))
}

async fn get_event(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let evt = event::get_event(&state.db, &id).await?;

    // Try to parse body as string for display
    let body_display = std::str::from_utf8(&evt.body)
        .map(|s| s.to_string())
        .ok();

    let replays = crate::models::replay::get_replays_for_event(&state.db, &id).await?;

    Ok(axum::Json(json!({
        "event": evt,
        "body_text": body_display,
        "replays": replays,
    })))
}

async fn delete_event(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    security::ensure_admin_authorized(&headers, &state.config.admin_token)?;
    event::delete_event(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_curl(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let evt = event::get_event(&state.db, &id).await?;

    let target = state
        .config
        .source(&evt.source)
        .map(|s| s.target.as_str())
        .unwrap_or("http://localhost:8080");

    let cmd = curl::generate_curl(&evt, target);
    Ok(cmd)
}
