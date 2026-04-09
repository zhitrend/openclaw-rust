use serde::{Deserialize, Serialize};
use std::collections::{HashMap};
use std::fs;
use crate::config::{self, OpenClawConfig, AgentListEntry, get_openclaw_dir};

const MAIN_AGENT_ID: &str = "main";
const MAIN_AGENT_NAME: &str = "Main Agent";
const DEFAULT_WORKSPACE_PATH: &str = "~/.openclaw/workspace";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSummary {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub model_display: String,
    pub model_ref: Option<String>,
    pub override_model_ref: Option<String>,
    pub inherited_model: bool,
    pub workspace: String,
    pub agent_dir: String,
    pub main_session_key: String,
    pub channel_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsSnapshot {
    pub agents: Vec<AgentSummary>,
    pub default_agent_id: String,
    pub default_model_ref: Option<String>,
    pub configured_channel_types: Vec<String>,
    pub channel_owners: HashMap<String, String>,
    pub channel_account_owners: HashMap<String, String>,
}

pub fn list_agents_snapshot() -> Result<AgentsSnapshot, String> {
    let config = config::read_config()?;
    build_snapshot_from_config(&config)
}

fn build_snapshot_from_config(config: &OpenClawConfig) -> Result<AgentsSnapshot, String> {
    let agents_config = config.agents.as_ref();
    let entries = agents_config.and_then(|a| a.list.as_ref()).cloned().unwrap_or_default();
    
    let default_agent_id = entries.iter()
        .find(|e| e.default.unwrap_or(false))
        .map(|e| e.id.clone())
        .unwrap_or_else(|| entries.first().map(|e| e.id.clone()).unwrap_or_else(|| MAIN_AGENT_ID.to_string()));

    let default_model = agents_config.and_then(|a| a.defaults.as_ref())
        .and_then(|d| d.model.as_ref());

    let default_model_ref = resolve_model_ref(default_model);

    // Map bindings: channel -> agent_id
    let mut channel_account_owners = HashMap::new();
    let mut channel_owners = HashMap::new();
    if let Some(bindings) = &config.bindings {
        for binding in bindings {
            if let Some(r#match) = &binding.r#match {
                if let Some(channel) = &r#match.channel {
                    if let Some(account_id) = &r#match.account_id {
                        channel_account_owners.insert(format!("{}:{}", channel, account_id), binding.agent_id.clone());
                    } else {
                        channel_owners.insert(channel.clone(), binding.agent_id.clone());
                    }
                }
            }
        }
    }

    let mut agents = Vec::new();
    for entry in &entries {
        let explicit_model_ref = resolve_model_ref(entry.model.as_ref());
        let inherited_model = explicit_model_ref.is_none() && default_model_ref.is_some();
        let model_ref = explicit_model_ref.clone().or_else(|| default_model_ref.clone());
        
        let model_display = model_ref.as_ref()
            .map(|m| m.split('/').last().unwrap_or(m))
            .unwrap_or("Not configured")
            .to_string();

        let mut channel_types = Vec::new();
        // Check which channels this agent owns
        for (key, owner) in &channel_account_owners {
            if owner == &entry.id {
                let channel = key.split(':').next().unwrap_or("").to_string();
                if !channel_types.contains(&channel) {
                    channel_types.push(channel);
                }
            }
        }
        for (channel, owner) in &channel_owners {
            if owner == &entry.id {
                if !channel_types.contains(channel) {
                    channel_types.push(channel.clone());
                }
            }
        }

        agents.push(AgentSummary {
            id: entry.id.clone(),
            name: entry.name.clone().unwrap_or_else(|| entry.id.clone()),
            is_default: entry.id == default_agent_id,
            model_display,
            model_ref,
            override_model_ref: explicit_model_ref,
            inherited_model,
            workspace: entry.workspace.clone().unwrap_or_else(|| format!("~/.openclaw/workspace-{}", entry.id)),
            agent_dir: entry.agent_dir.clone().unwrap_or_else(|| format!("~/.openclaw/agents/{}/agent", entry.id)),
            main_session_key: format!("agent:{}:main", entry.id),
            channel_types,
        });
    }

    if agents.is_empty() {
        // Add synthetic main agent if list is empty
        agents.push(AgentSummary {
            id: MAIN_AGENT_ID.to_string(),
            name: MAIN_AGENT_NAME.to_string(),
            is_default: true,
            model_display: default_model_ref.as_ref().map(|m| m.split('/').last().unwrap_or(m)).unwrap_or("Not configured").to_string(),
            model_ref: default_model_ref.clone(),
            override_model_ref: None,
            inherited_model: true,
            workspace: DEFAULT_WORKSPACE_PATH.to_string(),
            agent_dir: format!("~/.openclaw/agents/{}/agent", MAIN_AGENT_ID),
            main_session_key: format!("agent:{}:main", MAIN_AGENT_ID),
            channel_types: Vec::new(),
        });
    }

    Ok(AgentsSnapshot {
        agents,
        default_agent_id,
        default_model_ref,
        configured_channel_types: Vec::new(), // TODO: list configured channels from openclaw.json
        channel_owners: channel_owners,
        channel_account_owners: channel_account_owners,
    })
}

pub fn update_agent_name(agent_id: &str, name: &str) -> Result<AgentsSnapshot, String> {
    let mut config = config::read_config()?;
    if let Some(agents) = config.agents.as_mut() {
        if let Some(list) = agents.list.as_mut() {
            if let Some(entry) = list.iter_mut().find(|e| e.id == agent_id) {
                entry.name = Some(name.to_string());
            } else {
                return Err(format!("Agent {} not found", agent_id));
            }
        }
    }
    config::write_config(&config)?;
    build_snapshot_from_config(&config)
}

pub fn update_agent_model(agent_id: &str, model_ref: Option<String>) -> Result<AgentsSnapshot, String> {
    let mut config = config::read_config()?;
    if let Some(agents) = config.agents.as_mut() {
        if let Some(list) = agents.list.as_mut() {
            if let Some(entry) = list.iter_mut().find(|e| e.id == agent_id) {
                if let Some(m) = model_ref {
                    entry.model = Some(serde_json::json!({"primary": m}));
                } else {
                    entry.model = None;
                }
            } else {
                return Err(format!("Agent {} not found", agent_id));
            }
        }
    }
    config::write_config(&config)?;
    build_snapshot_from_config(&config)
}

pub fn delete_agent(agent_id: &str) -> Result<AgentsSnapshot, String> {
    if agent_id == MAIN_AGENT_ID {
        return Err("Cannot delete main agent".to_string());
    }

    let mut config = config::read_config()?;
    let mut removed = false;
    if let Some(agents) = config.agents.as_mut() {
        if let Some(list) = agents.list.as_mut() {
            let len_before = list.len();
            list.retain(|e| e.id != agent_id);
            removed = list.len() < len_before;
        }
    }

    if !removed {
        return Err(format!("Agent {} not found", agent_id));
    }

    // Clean up bindings
    if let Some(bindings) = config.bindings.as_mut() {
        bindings.retain(|b| b.agent_id != agent_id);
    }

    config::write_config(&config)?;

    // NOTE: In Electron we deferred workspace removal. For simplicity here we might want to do it or not.
    // Let's at least remove the runtime directory.
    let agents_dir = get_openclaw_dir().join("agents").join(agent_id);
    let _ = fs::remove_dir_all(agents_dir);

    build_snapshot_from_config(&config)
}

fn resolve_model_ref(model: Option<&serde_json::Value>) -> Option<String> {
    match model {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(serde_json::Value::Object(o)) => {
            o.get("primary").and_then(|v| v.as_str()).map(|s| s.to_string())
        }
        _ => None,
    }
}

pub fn create_agent(name: &str) -> Result<AgentsSnapshot, String> {
    let mut config = config::read_config()?;
    let id = slugify(name);
    
    let mut agents_config = config.agents.take().unwrap_or_default();
    let mut list = agents_config.list.take().unwrap_or_default();
    
    // Check if ID already exists
    let mut final_id = id.clone();
    let mut counter = 2;
    while list.iter().any(|e| e.id == final_id) {
        final_id = format!("{}-{}", id, counter);
        counter += 1;
    }

    let new_entry = AgentListEntry {
        id: final_id.clone(),
        name: Some(name.to_string()),
        default: Some(false),
        workspace: Some(format!("~/.openclaw/workspace-{}", final_id)),
        agent_dir: Some(format!("~/.openclaw/agents/{}/agent", final_id)),
        model: None,
    };

    list.push(new_entry);
    agents_config.list = Some(list);
    config.agents = Some(agents_config);
    
    config::write_config(&config)?;
    
    // Provision directories
    provision_agent_dirs(&final_id)?;

    build_snapshot_from_config(&config)
}

fn slugify(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect::<String>()
        .replace(' ', "-")
}

fn provision_agent_dirs(agent_id: &str) -> Result<(), String> {
    let openclaw_dir = get_openclaw_dir();
    let agents_dir = openclaw_dir.join("agents").join(agent_id);
    let agent_run_dir = agents_dir.join("agent");
    let sessions_dir = agents_dir.join("sessions");
    let workspace_dir = openclaw_dir.join(format!("workspace-{}", agent_id));

    fs::create_dir_all(&agent_run_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&sessions_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&workspace_dir).map_err(|e| e.to_string())?;

    Ok(())
}
