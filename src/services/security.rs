use axum::http::{HeaderMap, header};
use reqwest::Url;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

use crate::error::AppError;

pub fn ensure_admin_authorized(headers: &HeaderMap, admin_token: &str) -> Result<(), AppError> {
    if admin_token.is_empty() {
        return Err(AppError::Unauthorized("Admin token is not configured".to_string()));
    }

    let auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let expected = format!("Bearer {admin_token}");

    if auth_header == expected {
        Ok(())
    } else {
        Err(AppError::Unauthorized("Invalid or missing bearer token".to_string()))
    }
}

pub fn validate_replay_target(target: &str, allowlist: &[String]) -> Result<(), AppError> {
    let url = Url::parse(target)
        .map_err(|_| AppError::BadRequest("Invalid replay target URL".to_string()))?;

    match url.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(AppError::BadRequest(
                "Replay target must use http or https".to_string(),
            ));
        }
    }

    let host = url
        .host_str()
        .ok_or_else(|| AppError::BadRequest("Replay target host is required".to_string()))?;
    let host_lower = host.to_ascii_lowercase();
    if allowlist.contains(&host_lower) {
        return Ok(());
    }

    if is_local_hostname(host) {
        return Err(AppError::BadRequest(
            "Replay target points to a local/private host".to_string(),
        ));
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_private_ip(ip) {
            return Err(AppError::BadRequest(
                "Replay target points to a local/private host".to_string(),
            ));
        }
        return Ok(());
    }

    // Resolve DNS and deny any local/private result.
    let port = url.port_or_known_default().unwrap_or(80);
    if let Ok(addrs) = (host, port).to_socket_addrs() {
        for addr in addrs {
            if is_private_ip(addr.ip()) {
                return Err(AppError::BadRequest(
                    "Replay target resolves to a local/private host".to_string(),
                ));
            }
        }
    }

    Ok(())
}

fn is_local_hostname(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    lower == "localhost" || lower.ends_with(".localhost") || lower.ends_with(".local")
}

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_ipv4(v4),
        IpAddr::V6(v6) => is_private_ipv6(v6),
    }
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
}

fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    ip.is_loopback()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.is_unspecified()
}

#[cfg(test)]
mod tests {
    use super::{ensure_admin_authorized, validate_replay_target};
    use axum::http::{HeaderMap, HeaderValue, header};

    #[test]
    fn rejects_local_targets() {
        assert!(validate_replay_target("http://localhost:8080", &[]).is_err());
        assert!(validate_replay_target("http://127.0.0.1:8080", &[]).is_err());
        assert!(validate_replay_target("http://[::1]:8080", &[]).is_err());
    }

    #[test]
    fn rejects_non_http_scheme() {
        assert!(validate_replay_target("ftp://example.com", &[]).is_err());
    }

    #[test]
    fn accepts_public_https_target() {
        assert!(validate_replay_target("https://example.com/webhook", &[]).is_ok());
    }

    #[test]
    fn allowlist_can_permit_localhost() {
        let allowlist = vec!["localhost".to_string()];
        assert!(validate_replay_target("http://localhost:3000", &allowlist).is_ok());
    }

    #[test]
    fn validates_bearer_admin_token() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer test-token"),
        );
        assert!(ensure_admin_authorized(&headers, "test-token").is_ok());
        assert!(ensure_admin_authorized(&headers, "wrong-token").is_err());
    }
}
