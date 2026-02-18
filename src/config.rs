use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct SourceConfig {
    pub target: String,
    #[serde(default)]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FileConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_database_url")]
    pub database_url: String,
    #[serde(default = "default_replay_lock_seconds")]
    pub replay_lock_seconds: u64,
    #[serde(default = "default_max_body_bytes")]
    pub max_body_bytes: usize,
    #[serde(default = "default_max_header_bytes")]
    pub max_header_bytes: usize,
    #[serde(default = "default_max_header_count")]
    pub max_header_count: usize,
    #[serde(default = "default_upstream_timeout_ms")]
    pub upstream_timeout_ms: u64,
    #[serde(default = "default_upstream_retries")]
    pub upstream_retries: u32,
    #[serde(default = "default_retention_days")]
    pub retention_days: u64,
    #[serde(default)]
    pub admin_token: String,
    #[serde(default)]
    pub replay_target_allowlist: Vec<String>,
    #[serde(default)]
    pub sources: HashMap<String, SourceConfig>,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}
fn default_port() -> u16 {
    3000
}
fn default_database_url() -> String {
    "sqlite://hooksmith.db".to_string()
}
fn default_replay_lock_seconds() -> u64 {
    5
}
fn default_max_body_bytes() -> usize {
    1024 * 1024
}
fn default_max_header_bytes() -> usize {
    16 * 1024
}
fn default_max_header_count() -> usize {
    128
}
fn default_upstream_timeout_ms() -> u64 {
    10_000
}
fn default_upstream_retries() -> u32 {
    1
}
fn default_retention_days() -> u64 {
    30
}

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub replay_lock_seconds: u64,
    pub max_body_bytes: usize,
    pub max_header_bytes: usize,
    pub max_header_count: usize,
    pub upstream_timeout_ms: u64,
    pub upstream_retries: u32,
    pub retention_days: u64,
    pub admin_token: String,
    pub replay_target_allowlist: Vec<String>,
    pub sources: HashMap<String, SourceConfig>,
}

impl Config {
    pub fn load() -> Self {
        let file_config = Self::load_file();
        Self::apply_env_overrides(file_config)
    }

    fn load_file() -> FileConfig {
        let path = Path::new("hooksmith.toml");
        if path.exists() {
            let content = std::fs::read_to_string(path).unwrap_or_default();
            toml::from_str(&content).unwrap_or_else(|e| {
                tracing::warn!("Failed to parse hooksmith.toml: {e}, using defaults");
                FileConfig {
                    host: default_host(),
                    port: default_port(),
                    database_url: default_database_url(),
                    replay_lock_seconds: default_replay_lock_seconds(),
                    max_body_bytes: default_max_body_bytes(),
                    max_header_bytes: default_max_header_bytes(),
                    max_header_count: default_max_header_count(),
                    upstream_timeout_ms: default_upstream_timeout_ms(),
                    upstream_retries: default_upstream_retries(),
                    retention_days: default_retention_days(),
                    admin_token: String::new(),
                    replay_target_allowlist: Vec::new(),
                    sources: HashMap::new(),
                }
            })
        } else {
            FileConfig {
                host: default_host(),
                port: default_port(),
                database_url: default_database_url(),
                replay_lock_seconds: default_replay_lock_seconds(),
                max_body_bytes: default_max_body_bytes(),
                max_header_bytes: default_max_header_bytes(),
                max_header_count: default_max_header_count(),
                upstream_timeout_ms: default_upstream_timeout_ms(),
                upstream_retries: default_upstream_retries(),
                retention_days: default_retention_days(),
                admin_token: String::new(),
                replay_target_allowlist: Vec::new(),
                sources: HashMap::new(),
            }
        }
    }

    fn apply_env_overrides(file: FileConfig) -> Self {
        let host = std::env::var("HOOKSMITH_HOST").unwrap_or(file.host);
        let port = std::env::var("HOOKSMITH_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.port);
        let database_url =
            std::env::var("HOOKSMITH_DATABASE_URL").unwrap_or(file.database_url);
        let replay_lock_seconds = std::env::var("HOOKSMITH_REPLAY_LOCK_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.replay_lock_seconds);
        let max_body_bytes = std::env::var("HOOKSMITH_MAX_BODY_BYTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.max_body_bytes);
        let max_header_bytes = std::env::var("HOOKSMITH_MAX_HEADER_BYTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.max_header_bytes);
        let max_header_count = std::env::var("HOOKSMITH_MAX_HEADER_COUNT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.max_header_count);
        let upstream_timeout_ms = std::env::var("HOOKSMITH_UPSTREAM_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.upstream_timeout_ms);
        let upstream_retries = std::env::var("HOOKSMITH_UPSTREAM_RETRIES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.upstream_retries);
        let retention_days = std::env::var("HOOKSMITH_RETENTION_DAYS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(file.retention_days);
        let admin_token = std::env::var("HOOKSMITH_ADMIN_TOKEN").unwrap_or(file.admin_token);
        let replay_target_allowlist = std::env::var("HOOKSMITH_REPLAY_TARGET_ALLOWLIST")
            .ok()
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or(file.replay_target_allowlist);

        let mut sources = file.sources;

        // Override sources from env: HOOKSMITH_SOURCE_{NAME}_TARGET, HOOKSMITH_SOURCE_{NAME}_SECRET
        for (key, value) in std::env::vars() {
            if let Some(rest) = key.strip_prefix("HOOKSMITH_SOURCE_") {
                let rest_lower = rest.to_lowercase();
                if let Some(name) = rest_lower.strip_suffix("_target") {
                    sources
                        .entry(name.to_string())
                        .or_insert(SourceConfig {
                            target: String::new(),
                            secret: None,
                        })
                        .target = value;
                } else if let Some(name) = rest_lower.strip_suffix("_secret") {
                    sources
                        .entry(name.to_string())
                        .or_insert(SourceConfig {
                            target: String::new(),
                            secret: None,
                        })
                        .secret = Some(value);
                }
            }
        }

        Config {
            host,
            port,
            database_url,
            replay_lock_seconds,
            max_body_bytes,
            max_header_bytes,
            max_header_count,
            upstream_timeout_ms,
            upstream_retries,
            retention_days,
            admin_token,
            replay_target_allowlist,
            sources,
        }
    }

    pub fn source(&self, name: &str) -> Option<&SourceConfig> {
        self.sources.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::FileConfig;

    #[test]
    fn parses_new_security_and_ops_settings_from_toml() {
        let config: FileConfig = toml::from_str(
            r#"
            max_body_bytes = 4096
            max_header_bytes = 8192
            max_header_count = 64
            upstream_timeout_ms = 7500
            upstream_retries = 2
            retention_days = 14
            admin_token = "abc123"
        "#,
        )
        .expect("toml should parse");

        assert_eq!(config.max_body_bytes, 4096);
        assert_eq!(config.max_header_bytes, 8192);
        assert_eq!(config.max_header_count, 64);
        assert_eq!(config.upstream_timeout_ms, 7500);
        assert_eq!(config.upstream_retries, 2);
        assert_eq!(config.retention_days, 14);
        assert_eq!(config.admin_token, "abc123");
    }
}
