use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

pub const APP_VERSION: &str = "26.12.25";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatLog {
    pub timestamp: String,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub latency_ms: u64,
    pub prompt: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub device_id: String,
    pub custom_name: String,
    pub device_name: String,
    pub blocked: bool,
    pub token_limit: u64,
    pub ip_address: String,
    pub first_connected: String,
    pub last_active: String,
    pub total_requests: u64,
    pub last_model_used: String,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_tokens: u64,
    pub user_agent: String,
    pub chat_logs: Vec<ChatLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChartPoint {
    pub t: String,
    pub tokens: u64,
    pub requests: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConfig {
    pub num_ctx: u32,
    pub max_tokens: u32,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            num_ctx: 4096,
            max_tokens: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    pub upstream_url: String,
    pub upstream_key: String,
    pub active_model: String,
    pub keep_alive: bool,
    pub config: GatewayConfig,
    pub devices: HashMap<String, DeviceRecord>,
    pub total_tokens: u64,
    pub chart: Vec<ChartPoint>,
}

impl Default for PersistedState {
    fn default() -> Self {
        let mut chart = Vec::with_capacity(12);
        for i in (0..12).rev() {
            chart.push(ChartPoint {
                t: format!("T-{i}m"),
                tokens: 0,
                requests: 0,
            });
        }
        Self {
            upstream_url: std::env::var("DEOTIX_UPSTREAM_URL").unwrap_or_default(),
            upstream_key: std::env::var("DEOTIX_UPSTREAM_KEY").unwrap_or_default(),
            active_model: String::new(),
            keep_alive: false,
            config: GatewayConfig::default(),
            devices: HashMap::new(),
            total_tokens: 0,
            chart,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<RwLock<PersistedState>>,
    pub state_path: PathBuf,
    pub start_epoch: u64,
    pub http: reqwest::Client,
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_hhmm() -> String {
    let secs = now_epoch() % 86400;
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

pub fn now_iso() -> String {
    let secs = now_epoch() % 86400;
    format!("{:02}:{:02}:{:02} UTC", secs / 3600, (secs % 3600) / 60, secs % 60)
}

pub fn validate_upstream_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.starts_with("https://")
        || trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://localhost")
    {
        if trimmed.chars().any(|c| c.is_whitespace()) {
            return Err("Upstream URL must not contain whitespace.");
        }
        Ok(trimmed.to_string())
    } else {
        Err("Upstream URL must use https:// or local http://127.0.0.1.")
    }
}

impl AppState {
    pub fn load() -> Self {
        let state_dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Deotix");
        let _ = std::fs::create_dir_all(&state_dir);
        let state_path = state_dir.join("deotix_state.json");

        let persisted = std::fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedState>(&s).ok())
            .unwrap_or_default();

        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            inner: Arc::new(RwLock::new(persisted)),
            state_path,
            start_epoch: now_epoch(),
            http,
        }
    }

    pub async fn save(&self) {
        let snap = self.inner.read().await.clone();
        if let Ok(json) = serde_json::to_string_pretty(&snap) {
            let _ = tokio::fs::write(&self.state_path, json).await;
        }
    }

    pub async fn reload_from_disk(&self) {
        if let Ok(s) = tokio::fs::read_to_string(&self.state_path).await {
            if let Ok(fresh) = serde_json::from_str::<PersistedState>(&s) {
                *self.inner.write().await = fresh;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_upstream_url;

    #[test]
    fn validates_upstream_urls() {
        assert_eq!(validate_upstream_url("").unwrap(), "");
        assert_eq!(
            validate_upstream_url("https://demo.trycloudflare.com/").unwrap(),
            "https://demo.trycloudflare.com"
        );
        assert_eq!(
            validate_upstream_url("http://127.0.0.1:11434").unwrap(),
            "http://127.0.0.1:11434"
        );
        assert!(validate_upstream_url("http://169.254.169.254").is_err());
        assert!(validate_upstream_url("ftp://example.com").is_err());
    }
}
