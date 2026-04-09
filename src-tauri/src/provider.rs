use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use crate::config::{self, get_openclaw_dir};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDefinition {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAccount {
    pub id: String,
    pub vendor_id: String,
    pub label: String,
    pub enabled: bool,
    pub is_default: bool,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthProfilesStore {
    pub version: i32,
    pub profiles: HashMap<String, AuthProfileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AuthProfileEntry {
    #[serde(rename = "api_key")]
    ApiKey {
        provider: String,
        key: String,
    },
    #[serde(rename = "oauth")]
    OAuth {
        provider: String,
        access: String,
        refresh: String,
        expires: u64,
        email: Option<String>,
        project_id: Option<String>,
    },
}

pub fn list_vendors() -> Vec<ProviderDefinition> {
    vec![
        ProviderDefinition { id: "openai".to_string(), name: "OpenAI".to_string(), description: None },
        ProviderDefinition { id: "anthropic".to_string(), name: "Anthropic".to_string(), description: None },
        ProviderDefinition { id: "google".to_string(), name: "Google Gemini".to_string(), description: None },
        ProviderDefinition { id: "deepseek".to_string(), name: "DeepSeek".to_string(), description: None },
        ProviderDefinition { id: "groq".to_string(), name: "Groq".to_string(), description: None },
    ]
}

pub fn list_accounts() -> Result<Vec<ProviderAccount>, String> {
    let _config = config::read_config()?;
    // In Electron, accounts are derived from openclaw.json's models.providers
    // and potentially other places. For now, let's return a basic list.
    let accounts = Vec::new();
    
    // Logic to derive accounts from config...
    // For now returning empty to match Electron's behavior when nothing is configured.
    Ok(accounts)
}

pub fn save_api_key(provider: &str, api_key: &str, agent_id: Option<&str>) -> Result<(), String> {
    let agent_id = agent_id.unwrap_or("main");
    let profile_path = get_openclaw_dir()
        .join("agents")
        .join(agent_id)
        .join("agent")
        .join("auth-profiles.json");
    
    let mut store = if profile_path.exists() {
        let content = fs::read_to_string(&profile_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).unwrap_or(AuthProfilesStore { version: 1, profiles: HashMap::new() })
    } else {
        AuthProfilesStore { version: 1, profiles: HashMap::new() }
    };

    let profile_id = format!("{}:default", provider);
    store.profiles.insert(profile_id, AuthProfileEntry::ApiKey {
        provider: provider.to_string(),
        key: api_key.to_string(),
    });

    let content = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    fs::create_dir_all(profile_path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(profile_path, content).map_err(|e| e.to_string())?;

    Ok(())
}
