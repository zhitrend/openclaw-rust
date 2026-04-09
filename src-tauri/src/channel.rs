use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use crate::config;

pub fn list_configured_channels() -> Result<Vec<String>, String> {
    let config = config::read_config_as_value()?;
    let mut configured = Vec::new();
    
    if let Some(channels) = config.get("channels").and_then(|v| v.as_object()) {
        for (name, section) in channels {
            if section.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                configured.push(name.clone());
            }
        }
    }
    
    Ok(configured)
}

pub fn get_channel_config(channel_type: &str) -> Result<Value, String> {
    let config = config::read_config_as_value()?;
    if let Some(channels) = config.get("channels").and_then(|v| v.as_object()) {
        if let Some(section) = channels.get(channel_type) {
            return Ok(section.clone());
        }
    }
    Ok(serde_json::json!({}))
}

pub fn save_channel_config(channel_type: &str, mut config_val: Value) -> Result<(), String> {
    let mut current_config = config::read_config_as_value()?;
    
    if !current_config.is_object() {
        current_config = serde_json::json!({});
    }
    
    let obj = current_config.as_object_mut().unwrap();
    if !obj.contains_key("channels") {
        obj.insert("channels".to_string(), serde_json::json!({}));
    }
    
    let channels = obj.get_mut("channels").unwrap().as_object_mut().unwrap();
    
    // Ensure enabled is set
    if !config_val.is_object() {
        config_val = serde_json::json!({ "enabled": true });
    } else {
        if config_val.get("enabled").is_none() {
            config_val.as_object_mut().unwrap().insert("enabled".to_string(), serde_json::json!(true));
        }
    }
    
    channels.insert(channel_type.to_string(), config_val);
    
    config::write_config_from_value(&current_config)?;
    Ok(())
}

pub fn delete_channel_config(channel_type: &str) -> Result<(), String> {
    let mut current_config = config::read_config_as_value()?;
    
    if let Some(channels) = current_config.get_mut("channels").and_then(|v| v.as_object_mut()) {
        channels.remove(channel_type);
    }
    
    config::write_config_from_value(&current_config)?;
    Ok(())
}
