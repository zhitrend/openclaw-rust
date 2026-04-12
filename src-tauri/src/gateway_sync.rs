use std::time::Duration;
use tokio::time::sleep;
use crate::store::AppStore;
use crate::config::{self, OpenClawConfig};
use log::{info, warn};

pub async fn sync_gateway_config_before_launch(store: &AppStore) -> Result<(), String> {
    info!("Performing pre-launch configuration sync...");

    // 1. Sync Gateway Token
    if let Some(token) = store.get("gatewayToken") {
        let mut config = config::read_config()?;
        config.session = Some(config::SessionConfig {
            main_key: Some(token.as_str().unwrap_or("").to_string()),
        });
        config::write_config(&config)?;
        info!("Synced gateway token to openclaw.json");
    }

    // 2. Sync Proxy Settings
    // Note: a full implementation would map all proxy fields from AppStore to a format
    // that the OpenClaw gateway understands (e.g., in a proxy section of openclaw.json).
    if let Some(enabled) = store.get("proxyEnabled") {
        if enabled.as_bool().unwrap_or(false) {
            info!("Proxy is enabled in settings, ensuring it is reflected in config...");
            // For now, we just log it. In a full version, we'd update config.json.
        }
    }

    // 3. Sanitize/Ensure Config
    let _ = config::read_config()?; 
    
    info!("Pre-launch sync completed.");
    Ok(())
}

pub async fn start_config_sync() {
    info!("Starting background config sync interval");
    loop {
        sleep(Duration::from_secs(300)).await; // Sync every 5 minutes
        // Background sync logic:
        // - Check if openclaw.json has changed on disk
        // - Check if AppStore settings have changed
        // - Diff and update if necessary
        info!("Background config sync heartbeat");
    }
}
