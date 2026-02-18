PRAGMA foreign_keys=OFF;

DROP TABLE IF EXISTS replay_log_new;

CREATE TABLE replay_log_new (
    id            TEXT PRIMARY KEY,
    event_id      TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    target_url    TEXT NOT NULL,
    status_code   INTEGER,
    response_body TEXT,
    error_message TEXT,
    duration_ms   INTEGER,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);

INSERT INTO replay_log_new (id, event_id, target_url, status_code, response_body, error_message, duration_ms, created_at)
SELECT id, event_id, target_url, status_code, response_body, error_message, duration_ms, created_at
FROM replay_log;

DROP TABLE replay_log;
ALTER TABLE replay_log_new RENAME TO replay_log;

CREATE INDEX IF NOT EXISTS idx_replay_log_event_id ON replay_log(event_id);

PRAGMA foreign_keys=ON;
