use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpenClawConfig {
    pub agents: Option<AgentsConfig>,
    pub bindings: Option<Vec<BindingConfig>>,
    pub channels: Option<HashMap<String, ChannelSectionConfig>>,
    pub session: Option<SessionConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentsConfig {
    pub defaults: Option<AgentDefaultsConfig>,
    pub list: Option<Vec<AgentListEntry>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentDefaultsConfig {
    pub workspace: Option<String>,
    pub model: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentListEntry {
    pub id: String,
    pub name: Option<String>,
    pub default: Option<bool>,
    pub workspace: Option<String>,
    pub agent_dir: Option<String>,
    pub model: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BindingConfig {
    pub agent_id: String,
    #[serde(rename = "match")]
    pub r#match: Option<BindingMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BindingMatch {
    pub channel: Option<String>,
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSectionConfig {
    pub accounts: Option<HashMap<String, serde_json::Value>>,
    pub default_account: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    pub main_key: Option<String>,
}

pub fn get_openclaw_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".openclaw")
}

pub fn read_config() -> Result<OpenClawConfig, String> {
    let config_path = get_openclaw_dir().join("openclaw.json");
    if !config_path.exists() {
        return Ok(OpenClawConfig::default());
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read openclaw.json: {}", e))?;
    
    serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse openclaw.json: {}", e))
}

pub fn write_config(config: &OpenClawConfig) -> Result<(), String> {
    let openclaw_dir = get_openclaw_dir();
    if !openclaw_dir.exists() {
        fs::create_dir_all(&openclaw_dir)
            .map_err(|e| format!("Failed to create .openclaw directory: {}", e))?;
    }

    let config_path = openclaw_dir.join("openclaw.json");
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize openclaw.json: {}", e))?;
    
    fs::write(config_path, content)
        .map_err(|e| format!("Failed to write openclaw.json: {}", e))
}

pub fn read_config_as_value() -> Result<serde_json::Value, String> {
    let config_path = get_openclaw_dir().join("openclaw.json");
    if !config_path.exists() {
        return Ok(serde_json::json!({}));
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read openclaw.json: {}", e))?;
    
    serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse openclaw.json: {}", e))
}

pub fn write_config_from_value(value: &serde_json::Value) -> Result<(), String> {
    let openclaw_dir = get_openclaw_dir();
    let config_path = openclaw_dir.join("openclaw.json");
    let content = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Failed to serialize openclaw.json: {}", e))?;
    
    fs::write(config_path, content)
        .map_err(|e| format!("Failed to write openclaw.json: {}", e))
}
