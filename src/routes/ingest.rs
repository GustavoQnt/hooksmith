use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use serde_json::json;
use std::collections::HashMap;
use std::net::SocketAddr;

use crate::error::AppError;
use crate::models::event::{self, WebhookEvent};
use crate::services::hmac as hmac_service;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/hook/{source}", post(ingest_webhook))
}

async fn ingest_webhook(
    State(state): State<AppState>,
    Path(source): Path<String>,
    Query(query_params): Query<HashMap<String, String>>,
    headers: HeaderMap,
    ConnectInfo(remote_socket): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    if headers.len() > state.config.max_header_count {
        return Err(AppError::BadRequest(format!(
            "Too many headers. Max allowed is {}",
            state.config.max_header_count
        )));
    }
    let header_bytes: usize = headers
        .iter()
        .map(|(k, v)| k.as_str().len() + v.as_bytes().len())
        .sum();
    if header_bytes > state.config.max_header_bytes {
        return Err(AppError::BadRequest(format!(
            "Headers too large. Max allowed is {} bytes",
            state.config.max_header_bytes
        )));
    }

    if body.len() > state.config.max_body_bytes {
        return Err(AppError::BadRequest(format!(
            "Payload too large. Max allowed is {} bytes",
            state.config.max_body_bytes
        )));
    }

    let id = ulid::Ulid::new().to_string();

    // Serialize headers to JSON
    let headers_map: HashMap<String, String> = headers
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                v.to_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    let headers_json = serde_json::to_string(&headers_map)
        .map_err(|e| AppError::Internal(format!("Failed to serialize headers: {e}")))?;

    let content_type = headers_map
        .get("content-type")
        .cloned()
        .unwrap_or_else(|| "application/octet-stream".to_string());

    let query_string = if query_params.is_empty() {
        String::new()
    } else {
        query_params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&")
    };

    let remote_addr = Some(remote_socket.to_string());

    // Check HMAC if source has a secret configured
    let hmac_valid = if let Some(source_config) = state.config.source(&source) {
        if let Some(secret) = &source_config.secret {
            let source_name = source.to_ascii_lowercase();
            let valid = if source_name == "stripe" {
                let signature = headers_map
                    .get("stripe-signature")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                hmac_service::validate_stripe_signature(
                    secret,
                    &body,
                    signature,
                    std::time::Duration::from_secs(300),
                )
            } else {
                let signature = headers_map
                    .get("x-hub-signature-256")
                    .map(|s| s.as_str())
                    .unwrap_or("");
                hmac_service::validate_github_signature(secret, &body, signature)
            };
            Some(valid)
        } else {
            None
        }
    } else {
        None
    };

    let now = chrono_now();

    let webhook_event = WebhookEvent {
        id: id.clone(),
        source: source.clone(),
        method: "POST".to_string(),
        headers: headers_json,
        body: body.to_vec(),
        content_type,
        query_string,
        remote_addr,
        status: "received".to_string(),
        hmac_valid: hmac_valid.map(|v| v as i32),
        created_at: now,
        forwarded_at: None,
    };

    event::insert_event(&state.db, &webhook_event).await?;

    // Auto-forward if source has a target configured
    if let Some(source_config) = state.config.source(&source) {
        if !source_config.target.is_empty() {
            let state_clone = state.clone();
            let event_clone = webhook_event.clone();
            let target = source_config.target.clone();
            tokio::spawn(async move {
                match crate::services::forwarder::forward_event(
                    &state_clone.http_client,
                    &event_clone,
                    &target,
                    state_clone.config.upstream_retries,
                )
                .await
                {
                    Ok(result) => {
                        let status = if result.error_message.is_some() {
                            "failed"
                        } else {
                            "forwarded"
                        };
                        let _ = event::update_event_status(
                            &state_clone.db,
                            &event_clone.id,
                            status,
                            Some(&chrono_now()),
                        )
                        .await;
                        tracing::info!(
                            event_id = %event_clone.id,
                            status,
                            "Auto-forwarded webhook to {target}"
                        );
                    }
                    Err(e) => {
                        let _ = event::update_event_status(
                            &state_clone.db,
                            &event_clone.id,
                            "failed",
                            None,
                        )
                        .await;
                        tracing::error!(event_id = %event_clone.id, "Forward failed: {e}");
                    }
                }
            });
        }
    }

    Ok((
        StatusCode::ACCEPTED,
        axum::Json(json!({ "id": id, "source": source })),
    ))
}

fn chrono_now() -> String {
    // Simple ISO 8601 timestamp without chrono dependency
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let secs = now.as_secs();
    let millis = now.subsec_millis();

    // Convert to a basic ISO format - SQLite will also generate these via strftime
    // For a production app you'd use chrono, but this avoids the dependency
    let days_since_epoch = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    // Simple date calculation from days since epoch
    let (year, month, day) = days_to_ymd(days_since_epoch);

    format!(
        "{year:04}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{seconds:02}.{millis:03}Z"
    )
}

fn days_to_ymd(days: u64) -> (u64, u64, u64) {
    // Algorithm from http://howardhinnant.github.io/date_algorithms.html
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}
