use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub struct IdempotencyGuard {
    locks: Arc<Mutex<HashMap<String, Instant>>>,
    lock_duration: Duration,
}

impl IdempotencyGuard {
    pub fn new(locks: Arc<Mutex<HashMap<String, Instant>>>, lock_seconds: u64) -> Self {
        Self {
            locks,
            lock_duration: Duration::from_secs(lock_seconds),
        }
    }

    pub async fn try_acquire(&self, event_id: &str) -> bool {
        let mut map = self.locks.lock().await;

        // Clean up expired locks
        let now = Instant::now();
        map.retain(|_, expires| *expires > now);

        if map.contains_key(event_id) {
            return false;
        }

        map.insert(event_id.to_string(), now + self.lock_duration);
        true
    }
}
