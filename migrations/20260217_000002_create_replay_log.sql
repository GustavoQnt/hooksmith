CREATE TABLE IF NOT EXISTS replay_log (
    id            TEXT PRIMARY KEY,
    event_id      TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    target_url    TEXT NOT NULL,
    status_code   INTEGER,
    response_body TEXT,
    error_message TEXT,
    duration_ms   INTEGER,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

CREATE INDEX IF NOT EXISTS idx_replay_log_event_id ON replay_log(event_id);
