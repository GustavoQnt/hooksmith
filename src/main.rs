mod config;
mod db;
mod error;
mod middleware;
mod models;
mod routes;
mod services;
mod state;

use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use tower_http::request_id::{PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::middleware::request_id::UlidRequestId;
use crate::models::event;

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    // Load config
    let config = config::Config::load();
    tracing::info!(
        host = %config.host,
        port = %config.port,
        sources = config.sources.len(),
        "Configuration loaded"
    );

    // Initialize database
    let pool = db::init_pool(&config.database_url)
        .await
        .expect("Failed to initialize database");
    tracing::info!("Database initialized");

    // Build app state
    let app_state = state::AppState::new(pool, config.clone());
    spawn_retention_task(app_state.db.clone(), config.retention_days);

    // Build router with middleware
    let app = routes::build_router(app_state)
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(SetRequestIdLayer::x_request_id(UlidRequestId))
        .layer(PropagateRequestIdLayer::x_request_id());

    // Start server
    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .expect("Invalid bind address");

    tracing::info!(%addr, "Starting hooksmith server");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind");

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("Failed to install Ctrl+C handler");
    tracing::info!("Shutdown signal received");
}

fn spawn_retention_task(pool: sqlx::SqlitePool, retention_days: u64) {
    if retention_days == 0 {
        tracing::info!("Retention disabled (retention_days=0)");
        return;
    }

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        interval.tick().await;
        loop {
            match event::purge_expired_events(&pool, retention_days).await {
                Ok(removed) => {
                    if removed > 0 {
                        tracing::info!(removed, retention_days, "Purged expired events");
                    }
                }
                Err(e) => tracing::warn!("Retention purge failed: {e}"),
            }
            interval.tick().await;
        }
    });
}
