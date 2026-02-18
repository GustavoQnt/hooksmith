CREATE TABLE IF NOT EXISTS events (
    id           TEXT PRIMARY KEY,
    source       TEXT NOT NULL,
    method       TEXT NOT NULL DEFAULT 'POST',
    headers      TEXT NOT NULL,
    body         BLOB NOT NULL,
    content_type TEXT NOT NULL DEFAULT 'application/json',
    query_string TEXT NOT NULL DEFAULT '',
    remote_addr  TEXT,
    status       TEXT NOT NULL DEFAULT 'received',
    hmac_valid   INTEGER,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    forwarded_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_events_source ON events(source);
CREATE INDEX IF NOT EXISTS idx_events_created_at ON events(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_events_status ON events(status);
