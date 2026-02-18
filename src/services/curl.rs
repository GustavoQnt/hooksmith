use crate::models::event::WebhookEvent;
use std::collections::HashMap;

pub fn generate_curl(event: &WebhookEvent, target_url: &str) -> String {
    let mut parts = vec![format!("curl -X {}", event.method)];

    let headers: HashMap<String, String> =
        serde_json::from_str(&event.headers).unwrap_or_default();

    for (key, value) in &headers {
        let lower = key.to_lowercase();
        if matches!(
            lower.as_str(),
            "host" | "connection" | "transfer-encoding" | "content-length"
        ) {
            continue;
        }
        parts.push(format!("  -H '{}: {}'", key, value.replace('\'', "'\\''")));
    }

    // Try to format body as string, fall back to base64
    if let Ok(body_str) = std::str::from_utf8(&event.body) {
        let escaped = body_str.replace('\'', "'\\''");
        parts.push(format!("  -d '{escaped}'"));
    } else {
        parts.push("  --data-binary @-  # binary body, use replay instead".to_string());
    }

    parts.push(format!("  '{target_url}'"));

    parts.join(" \\\n")
}
