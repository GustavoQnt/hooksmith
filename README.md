# hooksmith

Self-hosted webhook relay and replay tool. Sits between webhook providers (GitHub, Stripe, etc.) and your local services — captures every incoming webhook, stores it in SQLite, optionally auto-forwards it, and lets you replay any event on demand through a browser UI or JSON API.

Built with Rust. Ships as a single binary. No external dependencies beyond SQLite.

## Features

- **Capture** incoming webhooks from any source via `POST /hook/{source}`
- **Auto-forward** to configured targets in the background (non-blocking, always returns `202` immediately)
- **Replay** any stored event to any URL, with retry support
- **HMAC validation** for GitHub (`X-Hub-Signature-256`) and Stripe (`Stripe-Signature`) webhooks
- **Browser UI** with htmx — list, inspect, replay, copy as cURL, delete
- **JSON API** for programmatic access
- **Anti-SSRF** protection on replay targets with configurable allowlist
- **Admin auth** via Bearer token for destructive/replay operations
- **Auto-purge** old events based on configurable retention policy
- **Idempotency guard** prevents accidental double-replays
- **cURL export** for any captured event
- **Zero external services** — SQLite only, no Redis, no message queue

## Quick Start

### Docker (recommended)

```bash
git clone https://github.com/gustavoqnt/hooksmith.git
cd hooksmith

# Create your config
cp hooksmith.toml.example hooksmith.toml
cp .env.example .env

# Edit hooksmith.toml to configure your sources and admin token
# Edit .env to override any defaults

docker compose up -d --build
```

The server starts at **http://localhost:3000**.

### From Source

Requires Rust 1.85+.

```bash
git clone https://github.com/gustavoqnt/hooksmith.git
cd hooksmith

cp hooksmith.toml.example hooksmith.toml
# Edit hooksmith.toml with your settings

cargo run --release
```

## Configuration

Hooksmith uses a dual config system: a `hooksmith.toml` file for human-friendly setup, with environment variables as overrides. Env vars always take precedence.

### Config File

```toml
host = "0.0.0.0"
port = 3000
database_url = "sqlite://hooksmith.db"
admin_token = "your-secret-token"

# Limits
max_body_bytes = 1048576       # 1 MiB
max_header_bytes = 16384       # 16 KiB
max_header_count = 128

# Forwarding behavior
upstream_timeout_ms = 10000    # 10s
upstream_retries = 1           # 1 retry after initial failure

# Replay
replay_lock_seconds = 5        # Prevent duplicate replays within this window
replay_target_allowlist = []   # Hosts that bypass anti-SSRF checks

# Retention
retention_days = 30            # Auto-purge events older than this (0 = disabled)

# Sources — each source gets its own webhook endpoint at /hook/{name}
[sources.github]
target = "http://host.docker.internal:8080/github-webhook"
secret = "your-github-webhook-secret"

[sources.stripe]
target = "http://host.docker.internal:8080/stripe-webhook"
secret = "whsec_your-stripe-signing-secret"
```

### Environment Variables

Every config option can be overridden via env vars:

| Env Var | Default | Description |
|---------|---------|-------------|
| `HOOKSMITH_HOST` | `0.0.0.0` | Bind address |
| `HOOKSMITH_PORT` | `3000` | Listen port |
| `HOOKSMITH_DATABASE_URL` | `sqlite://hooksmith.db` | SQLite database path |
| `HOOKSMITH_ADMIN_TOKEN` | _(empty)_ | Bearer token for admin endpoints |
| `HOOKSMITH_MAX_BODY_BYTES` | `1048576` | Max request body size (bytes) |
| `HOOKSMITH_MAX_HEADER_BYTES` | `16384` | Max total header size (bytes) |
| `HOOKSMITH_MAX_HEADER_COUNT` | `128` | Max number of headers per request |
| `HOOKSMITH_UPSTREAM_TIMEOUT_MS` | `10000` | HTTP client timeout (ms) |
| `HOOKSMITH_UPSTREAM_RETRIES` | `1` | Retry attempts after initial failure |
| `HOOKSMITH_RETENTION_DAYS` | `30` | Auto-purge after N days (0 = disabled) |
| `HOOKSMITH_REPLAY_LOCK_SECONDS` | `5` | Idempotency lock window (seconds) |
| `HOOKSMITH_REPLAY_TARGET_ALLOWLIST` | _(empty)_ | Comma-separated hosts to bypass SSRF checks |
| `HOOKSMITH_SOURCE_<NAME>_TARGET` | — | Forward URL for source `<name>` |
| `HOOKSMITH_SOURCE_<NAME>_SECRET` | — | HMAC secret for source `<name>` |

### Configuring Sources

Sources define named webhook endpoints. When a webhook arrives at `/hook/github`, hooksmith looks up the `github` source config to determine where to forward it and how to validate its signature.

**Via TOML:**

```toml
[sources.github]
target = "http://localhost:8080/webhook"
secret = "my-secret"
```

**Via env vars:**

```bash
HOOKSMITH_SOURCE_GITHUB_TARGET=http://localhost:8080/webhook
HOOKSMITH_SOURCE_GITHUB_SECRET=my-secret
```

Unknown sources (no config entry) are still accepted and stored — they just won't be auto-forwarded or HMAC-validated.

## Usage

### Receiving Webhooks

Point your webhook provider to:

```
https://your-server.com/hook/{source}
```

For example, in GitHub webhook settings, set the Payload URL to:

```
https://your-server.com/hook/github
```

Hooksmith will:
1. Accept the webhook and return `202 Accepted` immediately
2. Store the full request (headers, body, metadata) in SQLite
3. Validate the HMAC signature if a secret is configured
4. Auto-forward to the configured target in the background (if set)

### API

#### List Events

```bash
curl http://localhost:3000/api/events
curl http://localhost:3000/api/events?source=github&status=received&page=1&per_page=50
```

#### Get Event Detail

```bash
curl http://localhost:3000/api/events/{id}
```

#### Replay an Event

Replay to the configured target:

```bash
curl -X POST http://localhost:3000/api/events/{id}/replay \
  -H "Authorization: Bearer your-admin-token"
```

Replay to a custom URL:

```bash
curl -X POST "http://localhost:3000/api/events/{id}/replay?to=https://httpbin.org/post" \
  -H "Authorization: Bearer your-admin-token"
```

#### Export as cURL

```bash
curl http://localhost:3000/api/events/{id}/curl
```

Returns a ready-to-paste `curl` command that reproduces the original webhook request.

#### Delete an Event

```bash
curl -X DELETE http://localhost:3000/api/events/{id} \
  -H "Authorization: Bearer your-admin-token"
```

#### Health Check

```bash
curl http://localhost:3000/health
```

### Browser UI

Open **http://localhost:3000** in your browser.

The UI provides:

- **Events list** — filter by source, paginated, with status and HMAC badges
- **Event detail** — full headers, formatted body, metadata
- **Replay button** — replays the event and shows the result inline
- **Copy cURL button** — copies the curl command to clipboard
- **Delete button** — with confirmation dialog
- **Replay history** — shows all past replays with status codes and duration

## API Reference

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| `GET` | `/health` | No | Health check |
| `POST` | `/hook/{source}` | No | Receive webhook |
| `GET` | `/api/events` | No | List events (paginated) |
| `GET` | `/api/events/{id}` | No | Event detail + replay history |
| `POST` | `/api/events/{id}/replay` | Bearer | Replay event |
| `DELETE` | `/api/events/{id}` | Bearer | Delete event |
| `GET` | `/api/events/{id}/curl` | No | Generate cURL command |
| `GET` | `/` | No | Browser UI: events list |
| `GET` | `/events/{id}` | No | Browser UI: event detail |

**Query parameters for `GET /api/events`:**

| Param | Default | Description |
|-------|---------|-------------|
| `source` | — | Filter by source name |
| `status` | — | Filter by status (`received`, `forwarded`, `failed`) |
| `page` | `1` | Page number |
| `per_page` | `50` | Items per page (max 200) |

**Query parameters for `POST /api/events/{id}/replay`:**

| Param | Default | Description |
|-------|---------|-------------|
| `to` | Source's configured target | Override replay destination URL |

## Security

### Admin Authentication

The `POST /api/events/{id}/replay` and `DELETE /api/events/{id}` endpoints require an `Authorization: Bearer <token>` header matching the configured `admin_token`. Requests without a valid token receive `401 Unauthorized`.

### HMAC Signature Validation

When a source has a `secret` configured, hooksmith validates incoming webhook signatures:

- **GitHub**: validates `X-Hub-Signature-256` header (HMAC-SHA256)
- **Stripe**: validates `Stripe-Signature` header with timestamp tolerance (300s) and support for key rotation (multiple `v1=` values)

The validation result is stored with each event and displayed in the UI as a badge.

### Anti-SSRF Protection

All replay target URLs (both configured and ad-hoc `?to=` overrides) are validated against SSRF attacks:

- Only `http` and `https` schemes are allowed
- Blocks private IP ranges (`10.x`, `172.16-31.x`, `192.168.x`), loopback (`127.x`, `::1`), link-local, and other reserved ranges
- Blocks local hostnames (`localhost`, `*.localhost`, `*.local`)
- Resolves DNS names and blocks them if they resolve to private addresses (DNS rebinding protection)
- **Allowlist**: the `replay_target_allowlist` config lets you bypass these checks for specific hosts (e.g., `host.docker.internal` for Docker-to-host communication)

## Architecture

```
Webhook Provider                hooksmith                     Your Service
(GitHub, Stripe)                                             (localhost:8080)
       |                            |                              |
       |--- POST /hook/github ----->|                              |
       |<--- 202 Accepted ---------|                              |
       |                            |--- forward (async) -------->|
       |                            |    store in SQLite           |
       |                            |                              |
       |                     [Browser UI / API]                    |
       |                            |--- replay (on demand) ----->|
```

### Stack

- **axum** — HTTP framework
- **tokio** — async runtime
- **sqlx + SQLite** — persistence (WAL mode, embedded migrations)
- **reqwest** — HTTP client for forwarding (rustls-tls, no OpenSSL dependency)
- **askama** — compile-time HTML templates
- **htmx + Pico CSS** — browser UI (no build step, no node_modules)
- **tower-http** — middleware (CORS, tracing, request IDs)

### Design Decisions

- **Single binary**: server, UI, and migrations all compiled into one executable
- **Body stored as BLOB**: webhooks aren't always JSON — raw bytes are preserved for faithful replay
- **ULID identifiers**: time-sortable, so `ORDER BY id DESC` gives chronological order
- **Auto-forward is fire-and-forget**: the ingest endpoint never blocks on forwarding
- **In-memory replay locks**: simple and effective for single-instance deployments
- **No chrono dependency**: timestamps are generated with a lightweight custom implementation

## Project Structure

```
hooksmith/
  Cargo.toml
  Dockerfile
  docker-compose.yml
  hooksmith.toml.example
  .env.example
  migrations/
    20260217_000001_create_events.sql
    20260217_000002_create_replay_log.sql
    20260217_000003_enforce_replay_cascade.sql
  templates/
    base.html
    events_list.html
    event_detail.html
    partials/
      event_row.html
      toast.html
  src/
    main.rs              # Bootstrap: config, db, router, server
    config.rs            # Config struct + env var overrides
    db.rs                # SQLite pool + migrations
    error.rs             # AppError enum + HTTP responses
    state.rs             # AppState (shared across handlers)
    models/
      event.rs           # WebhookEvent struct + queries
      replay.rs          # ReplayLog struct + queries
    routes/
      health.rs          # GET /health
      ingest.rs          # POST /hook/{source}
      events.rs          # Events API (list, detail, delete, curl)
      replay.rs          # POST /api/events/{id}/replay
      ui.rs              # Browser UI routes
    services/
      forwarder.rs       # HTTP forwarding with retries
      hmac.rs            # GitHub/Stripe signature validation
      idempotency.rs     # Replay dedup lock
      curl.rs            # cURL command generation
      security.rs        # Admin auth + anti-SSRF validation
    middleware/
      request_id.rs      # X-Request-Id generation (ULID)
```

## License

MIT
