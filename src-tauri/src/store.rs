use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub language: String,
    pub start_minimized: bool,
    pub launch_at_startup: bool,
    pub telemetry_enabled: bool,
    pub machine_id: String,
    pub has_reported_install: bool,
    pub gateway_auto_start: bool,
    pub gateway_port: u16,
    pub gateway_token: String,
    pub proxy_enabled: bool,
    pub proxy_server: String,
    pub proxy_http_server: String,
    pub proxy_https_server: String,
    pub proxy_all_server: String,
    pub proxy_bypass_rules: String,
    pub update_channel: String,
    pub auto_check_update: bool,
    pub auto_download_update: bool,
    pub skipped_versions: Vec<String>,
    pub sidebar_collapsed: bool,
    pub dev_mode_unlocked: bool,
    pub selected_bundles: Vec<String>,
    pub enabled_skills: Vec<String>,
    pub disabled_skills: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            language: "en".to_string(),
            start_minimized: false,
            launch_at_startup: false,
            telemetry_enabled: true,
            machine_id: String::new(),
            has_reported_install: false,
            gateway_auto_start: true,
            gateway_port: 18789,
            gateway_token: format!("clawx-{}", uuid::Uuid::new_v4().simple()),
            proxy_enabled: false,
            proxy_server: String::new(),
            proxy_http_server: String::new(),
            proxy_https_server: String::new(),
            proxy_all_server: String::new(),
            proxy_bypass_rules: "<local>;localhost;127.0.0.1;::1".to_string(),
            update_channel: "stable".to_string(),
            auto_check_update: true,
            auto_download_update: false,
            skipped_versions: vec![],
            sidebar_collapsed: false,
            dev_mode_unlocked: false,
            selected_bundles: vec!["productivity".to_string(), "developer".to_string()],
            enabled_skills: vec![],
            disabled_skills: vec![],
        }
    }
}

pub struct AppStore {
    path: PathBuf,
    data: HashMap<String, serde_json::Value>,
}

impl AppStore {
    pub fn new(_app: &tauri::AppHandle) -> std::io::Result<Self> {
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("clawx");
        std::fs::create_dir_all(&config_dir)?;
        let path = config_dir.join("config.json");

        let data = if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            serde_json::from_str(&content).unwrap_or_default()
        } else {
            HashMap::new()
        };

        Ok(Self { path, data })
    }

    pub fn get<K: AsRef<str>>(&self, key: K) -> Option<serde_json::Value> {
        self.data.get(key.as_ref()).cloned()
    }

    pub fn set<K: AsRef<str>>(&mut self, key: K, value: serde_json::Value) -> std::io::Result<()> {
        self.data.insert(key.as_ref().to_string(), value);
        self.save()
    }

    pub fn get_all(&self) -> &HashMap<String, serde_json::Value> {
        &self.data
    }

    pub fn reset(&mut self) -> std::io::Result<()> {
        self.data.clear();
        self.save()
    }

    fn save(&self) -> std::io::Result<()> {
        let content = serde_json::to_string_pretty(&self.data)?;
        std::fs::write(&self.path, content)?;
        Ok(())
    }
}
