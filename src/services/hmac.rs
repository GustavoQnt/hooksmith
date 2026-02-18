use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

pub fn validate_github_signature(secret: &str, body: &[u8], signature_header: &str) -> bool {
    let Some(hex_sig) = signature_header.strip_prefix("sha256=") else {
        return false;
    };

    let Ok(expected_bytes) = hex::decode(hex_sig) else {
        return false;
    };

    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };

    mac.update(body);
    mac.verify_slice(&expected_bytes).is_ok()
}

pub fn compute_signature(secret: &str, body: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(body);
    let result = mac.finalize();
    format!("sha256={}", hex::encode(result.into_bytes()))
}

pub fn validate_stripe_signature(
    secret: &str,
    body: &[u8],
    signature_header: &str,
    tolerance: Duration,
) -> bool {
    let mut timestamp: Option<i64> = None;
    let mut v1_signatures: Vec<&str> = Vec::new();

    for part in signature_header.split(',') {
        let mut kv = part.trim().splitn(2, '=');
        let key = kv.next().unwrap_or_default();
        let value = kv.next().unwrap_or_default();
        match key {
            "t" => timestamp = value.parse::<i64>().ok(),
            "v1" => v1_signatures.push(value),
            _ => {}
        }
    }

    let Some(ts) = timestamp else {
        return false;
    };
    if v1_signatures.is_empty() {
        return false;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let max_skew = tolerance.as_secs() as i64;
    if (now - ts).abs() > max_skew {
        return false;
    }

    let signed_payload = format!("{ts}.{}", String::from_utf8_lossy(body));
    v1_signatures
        .iter()
        .filter_map(|sig| hex::decode(sig).ok())
        .any(|sig| {
            let Ok(mut validator) = HmacSha256::new_from_slice(secret.as_bytes()) else {
                return false;
            };
            validator.update(signed_payload.as_bytes());
            validator.verify_slice(&sig).is_ok()
        })
}

#[cfg(test)]
mod tests {
    use super::{compute_signature, validate_github_signature, validate_stripe_signature};
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn compute_stripe_signature(secret: &str, body: &[u8], timestamp: i64) -> String {
        let payload = format!("{timestamp}.{}", String::from_utf8_lossy(body));
        let mut mac =
            Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac init");
        mac.update(payload.as_bytes());
        let digest = hex::encode(mac.finalize().into_bytes());
        format!("t={timestamp},v1={digest}")
    }

    #[test]
    fn validates_github_signature() {
        let body = br#"{"ok":true}"#;
        let secret = "top-secret";
        let sig = compute_signature(secret, body);
        assert!(validate_github_signature(secret, body, &sig));
        assert!(!validate_github_signature("wrong", body, &sig));
    }

    #[test]
    fn validates_stripe_signature() {
        let body = br#"{"id":"evt_123"}"#;
        let secret = "whsec_test";
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let header = compute_stripe_signature(secret, body, now);
        assert!(validate_stripe_signature(secret, body, &header, Duration::from_secs(300)));
        assert!(!validate_stripe_signature("wrong", body, &header, Duration::from_secs(300)));
    }
}
