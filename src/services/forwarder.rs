use reqwest::Client;
use std::collections::HashMap;
use std::time::Instant;

use crate::error::AppError;
use crate::models::event::WebhookEvent;

pub struct ForwardResult {
    pub status_code: Option<i32>,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
    pub duration_ms: i64,
}

pub async fn forward_event(
    client: &Client,
    event: &WebhookEvent,
    target_url: &str,
    retries: u32,
) -> Result<ForwardResult, AppError> {
    let headers: HashMap<String, String> =
        serde_json::from_str(&event.headers).unwrap_or_default();

    let start = Instant::now();

    let mut req = client.request(
        event
            .method
            .parse()
            .unwrap_or(reqwest::Method::POST),
        target_url,
    );

    // Forward relevant headers
    for (key, value) in &headers {
        let lower = key.to_lowercase();
        // Skip hop-by-hop and host headers
        if matches!(
            lower.as_str(),
            "host" | "connection" | "transfer-encoding" | "content-length"
        ) {
            continue;
        }
        if let Ok(v) = reqwest::header::HeaderValue::from_str(value) {
            req = req.header(key.as_str(), v);
        }
    }

    req = req.body(event.body.clone());

    let attempts = retries.saturating_add(1);
    let mut last_error: Option<String> = None;

    for attempt in 0..attempts {
        let req_try = req
            .try_clone()
            .ok_or_else(|| AppError::Internal("Failed to clone replay request".to_string()))?;

        match req_try.send().await {
            Ok(response) => {
                let status = response.status().as_u16() as i32;
                let body = response
                    .text()
                    .await
                    .unwrap_or_else(|e| format!("<failed to read body: {e}>"));
                let duration_ms = start.elapsed().as_millis() as i64;
                return Ok(ForwardResult {
                    status_code: Some(status),
                    response_body: Some(body),
                    error_message: None,
                    duration_ms,
                });
            }
            Err(err) => {
                last_error = Some(err.to_string());
                if attempt + 1 < attempts {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
            }
        }
    }

    let duration_ms = start.elapsed().as_millis() as i64;
    Ok(ForwardResult {
        status_code: None,
        response_body: None,
        error_message: last_error,
        duration_ms,
    })
}
