use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::Router;

use crate::error::AppError;
use crate::models::event::{self, EventSummary, ListParams, WebhookEvent};
use crate::models::replay::{self, ReplayLog};
use crate::state::AppState;

#[derive(Template)]
#[template(path = "events_list.html")]
struct EventsListTemplate {
    events: Vec<EventSummary>,
    total: i64,
    page: i64,
    per_page: i64,
    source_filter: String,
    has_next: bool,
    has_prev: bool,
}

#[derive(Template)]
#[template(path = "event_detail.html")]
struct EventDetailTemplate {
    event: WebhookEvent,
    body_text: Option<String>,
    body_pretty: Option<String>,
    replays: Vec<ReplayLog>,
    headers_pretty: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(events_page))
        .route("/events/{id}", get(event_detail_page))
}

async fn events_page(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> Result<impl IntoResponse, AppError> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(50);
    let total = event::count_events(
        &state.db,
        params.source.as_deref(),
        params.status.as_deref(),
    )
    .await?;
    let events = event::list_events(&state.db, &params).await?;

    let template = EventsListTemplate {
        has_next: (page * per_page) < total,
        has_prev: page > 1,
        events,
        total,
        page,
        per_page,
        source_filter: params.source.unwrap_or_default(),
    };

    Ok(Html(template.render().map_err(|e| {
        AppError::Internal(format!("Template error: {e}"))
    })?))
}

async fn event_detail_page(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let evt = event::get_event(&state.db, &id).await?;
    let replays = replay::get_replays_for_event(&state.db, &id).await?;

    let body_text = std::str::from_utf8(&evt.body).ok().map(|s| s.to_string());
    let body_pretty = body_text.as_ref().and_then(|s| {
        serde_json::from_str::<serde_json::Value>(s)
            .ok()
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
    });

    let headers_pretty = serde_json::from_str::<serde_json::Value>(&evt.headers)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok())
        .unwrap_or_else(|| evt.headers.clone());

    let template = EventDetailTemplate {
        event: evt,
        body_text,
        body_pretty,
        replays,
        headers_pretty,
    };

    Ok(Html(template.render().map_err(|e| {
        AppError::Internal(format!("Template error: {e}"))
    })?))
}
