use crate::config::Config;
use reqwest::Client;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use std::time::Instant;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub http_client: Client,
    pub config: Arc<Config>,
    pub replay_locks: Arc<Mutex<HashMap<String, Instant>>>,
}

impl AppState {
    pub fn new(db: SqlitePool, config: Config) -> Self {
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_millis(config.upstream_timeout_ms))
            .build()
            .expect("Failed to build HTTP client");

        Self {
            db,
            http_client,
            config: Arc::new(config),
            replay_locks: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}
