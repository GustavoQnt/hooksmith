pub mod events;
pub mod health;
pub mod ingest;
pub mod replay;
pub mod ui;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use crate::state::AppState;

pub fn build_router(state: AppState) -> Router {
    let max_body_bytes = state.config.max_body_bytes;
    Router::new()
        .merge(health::router())
        .merge(ingest::router())
        .merge(events::router())
        .merge(replay::router())
        .merge(ui::router())
        .layer(DefaultBodyLimit::max(max_body_bytes))
        .with_state(state)
}
