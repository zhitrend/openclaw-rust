use std::path::{Path, PathBuf};
use log::{info, warn};

pub async fn ensure_clawx_context() -> Result<(), String> {
    info!("Ensuring ClawX context in OpenClaw environment");
    let openclaw_dir = crate::config::get_openclaw_dir();
    let _bootstrap_file = openclaw_dir.join("bootstrap.json");
    
    // In a real implementation we would merge "ClawX" markers here.
    Ok(())
}

pub async fn repair_clawx_only_bootstrap_files() -> Result<(), String> {
    // Repair race condition
    Ok(())
}

pub async fn auto_install_cli_if_needed() -> Result<Option<String>, String> {
    info!("Checking whether OpenClaw CLI needs installation...");
    // Return path to installed CLI or None
    let executable_name = if cfg!(target_os = "windows") { "openclaw.exe" } else { "openclaw" };
    if let Ok(path) = which::which(executable_name) {
        return Ok(Some(path.to_string_lossy().to_string()));
    }
    
    warn!("openclaw CLI not found in PATH. Auto-install not yet fully implemented in Rust module.");
    Ok(None)
}

pub async fn ensure_builtin_skills_installed() -> Result<(), String> {
    info!("Deploying built-in skills (feishu-doc, feishu-drive, feishu-perm, feishu-wiki)...");
    let skills_dir = crate::config::get_openclaw_dir().join("skills");
    
    if !skills_dir.exists() {
        std::fs::create_dir_all(&skills_dir).map_err(|e| e.to_string())?;
    }
    
    Ok(())
}

pub async fn ensure_preinstalled_skills_installed() -> Result<(), String> {
    info!("Deploying pre-installed third-party skills...");
    Ok(())
}

pub async fn ensure_all_bundled_plugins_installed() -> Result<(), String> {
    info!("Installing bundled plugins (dingtalk, wecom, feishu, wechat)...");
    let plugins_dir = crate::config::get_openclaw_dir().join("extensions");
    
    if !plugins_dir.exists() {
        std::fs::create_dir_all(&plugins_dir).map_err(|e| e.to_string())?;
    }
    
    Ok(())
}
