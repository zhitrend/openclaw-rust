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
    pub category: String,
    pub supported_auth_modes: Vec<String>,
    pub default_auth_mode: String,
    pub supports_multiple_accounts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAccount {
    pub id: String,
    pub vendor_id: String,
    pub label: String,
    pub auth_mode: String,
    pub base_url: Option<String>,
    pub api_protocol: Option<String>,
    pub model: Option<String>,
    pub enabled: bool,
    pub is_default: bool,
    pub metadata: Option<HashMap<String, serde_json::Value>>,
    pub created_at: String,
    pub updated_at: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub r#type: String,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderWithKeyInfo {
    #[serde(flatten)]
    pub config: ProviderConfig,
    pub has_key: bool,
    pub key_masked: Option<String>,
}

pub fn list_vendors() -> Vec<ProviderDefinition> {
    vec![
        ProviderDefinition {
            id: "openai".to_string(),
            name: "OpenAI".to_string(),
            description: None,
            category: "official".to_string(),
            supported_auth_modes: vec!["api_key".to_string(), "oauth_browser".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "anthropic".to_string(),
            name: "Anthropic".to_string(),
            description: None,
            category: "official".to_string(),
            supported_auth_modes: vec!["api_key".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "google".to_string(),
            name: "Google Gemini".to_string(),
            description: None,
            category: "official".to_string(),
            supported_auth_modes: vec!["api_key".to_string(), "oauth_browser".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "deepseek".to_string(),
            name: "DeepSeek".to_string(),
            description: None,
            category: "official".to_string(),
            supported_auth_modes: vec!["api_key".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "groq".to_string(),
            name: "Groq".to_string(),
            description: None,
            category: "compatible".to_string(),
            supported_auth_modes: vec!["api_key".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "openrouter".to_string(),
            name: "OpenRouter".to_string(),
            description: None,
            category: "compatible".to_string(),
            supported_auth_modes: vec!["api_key".to_string()],
            default_auth_mode: "api_key".to_string(),
            supports_multiple_accounts: true,
        },
        ProviderDefinition {
            id: "ollama".to_string(),
            name: "Ollama".to_string(),
            description: None,
            category: "local".to_string(),
            supported_auth_modes: vec!["local".to_string(), "api_key".to_string()],
            default_auth_mode: "local".to_string(),
            supports_multiple_accounts: true,
        },
    ]
}

pub fn list_accounts_from_store(store_data: &HashMap<String, serde_json::Value>) -> Vec<ProviderAccount> {
    if let Some(accounts_val) = store_data.get("providerAccounts") {
        if let Ok(accounts_map) = serde_json::from_value::<HashMap<String, ProviderAccount>>(accounts_val.clone()) {
            return accounts_map.into_values().collect();
        }
    }
    Vec::new()
}

pub fn sync_account_to_openclaw(account: &ProviderAccount, api_key: Option<&str>) -> Result<(), String> {
    let config_path = crate::config::get_openclaw_dir().join("openclaw.json");
    let mut config_data: serde_json::Value = if config_path.exists() {
        let content = fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).unwrap_or(serde_json::json!({}))
    } else {
        serde_json::json!({})
    };

    if !config_data.is_object() {
        config_data = serde_json::json!({});
    }

    let obj = config_data.as_object_mut().unwrap();
    
    // Most providers map to a top-level key in openclaw.json matching their vendorId
    let vendor_key = &account.vendor_id;
    let mut provider_entry = obj.get(vendor_key).cloned().unwrap_or(serde_json::json!({}));
    
    if let Some(entry_obj) = provider_entry.as_object_mut() {
        entry_obj.insert("enabled".to_string(), serde_json::json!(account.enabled));
        if let Some(ref url) = account.base_url {
            entry_obj.insert("baseUrl".to_string(), serde_json::json!(url));
        }
        if let Some(ref model) = account.model {
            entry_obj.insert("model".to_string(), serde_json::json!(model));
        }
    } else {
        provider_entry = serde_json::json!({
            "enabled": account.enabled,
            "baseUrl": account.base_url,
            "model": account.model,
        });
    }
    
    obj.insert(vendor_key.clone(), provider_entry);

    let content = serde_json::to_string_pretty(&config_data).map_err(|e| e.to_string())?;
    fs::write(config_path, content).map_err(|e| e.to_string())?;

    if let Some(key) = api_key {
        save_api_key(&account.vendor_id, key, None)?;
    }

    Ok(())
}

pub fn list_legacy_providers_with_key_info() -> Result<Vec<ProviderWithKeyInfo>, String> {
    let config_path = crate::config::get_openclaw_dir().join("openclaw.json");
    let config_data: serde_json::Value = if config_path.exists() {
        let content = fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).unwrap_or(serde_json::Value::Object(serde_json::Map::new()))
    } else {
        serde_json::Value::Object(serde_json::Map::new())
    };

    let mut providers = Vec::new();
    
    // Index to check which ones have keys
    let profile_path = crate::config::get_openclaw_dir().join("agents").join("main").join("agent").join("auth-profiles.json");
    let has_keys: HashMap<String, bool> = if profile_path.exists() {
        let content = fs::read_to_string(&profile_path).unwrap_or_default();
        let store: AuthProfilesStore = serde_json::from_str(&content).unwrap_or_default();
        store.profiles.keys().map(|k| {
            let parts: Vec<&str> = k.split(':').collect();
            (parts[0].to_string(), true)
        }).collect()
    } else {
        HashMap::new()
    };

    let known_vendors = ["openai", "anthropic", "google", "deepseek", "groq", "openrouter", "ollama"];
    for vendor in known_vendors {
        if let Some(entry) = config_data.get(vendor).and_then(|v| v.as_object()) {
            let enabled = entry.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            providers.push(ProviderWithKeyInfo {
                config: ProviderConfig {
                    id: vendor.to_string(),
                    name: vendor.to_string(),
                    r#type: vendor.to_string(),
                    base_url: entry.get("baseUrl").and_then(|v| v.as_str().map(String::from)),
                    model: entry.get("model").and_then(|v| v.as_str().map(String::from)),
                    enabled,
                    created_at: "".to_string(),
                    updated_at: "".to_string(),
                },
                has_key: *has_keys.get(vendor).unwrap_or(&false),
                key_masked: if *has_keys.get(vendor).unwrap_or(&false) { Some("********".to_string()) } else { None },
            });
        }
    }

    Ok(providers)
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

pub fn delete_api_key(provider: &str, agent_id: Option<&str>) -> Result<(), String> {
    let agent_id = agent_id.unwrap_or("main");
    let profile_path = get_openclaw_dir()
        .join("agents")
        .join(agent_id)
        .join("agent")
        .join("auth-profiles.json");
    
    if !profile_path.exists() { return Ok(()); }

    let content = fs::read_to_string(&profile_path).map_err(|e| e.to_string())?;
    let mut store: AuthProfilesStore = serde_json::from_str(&content).map_err(|e| e.to_string())?;

    let profile_id = format!("{}:default", provider);
    store.profiles.remove(&profile_id);

    let content = serde_json::to_string_pretty(&store).map_err(|e| e.to_string())?;
    fs::write(profile_path, content).map_err(|e| e.to_string())?;

    Ok(())
}
