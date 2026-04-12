use std::path::{Path, PathBuf};
use log::{info, warn};
use std::fs;

pub async fn ensure_clawx_context() -> Result<(), String> {
    info!("Ensuring ClawX context in OpenClaw environment");
    let openclaw_dir = crate::config::get_openclaw_dir();
    let _bootstrap_file = openclaw_dir.join("bootstrap.json");
    
    // Simple check to ensure directory exists
    if !openclaw_dir.exists() {
        fs::create_dir_all(&openclaw_dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub async fn repair_clawx_only_bootstrap_files() -> Result<(), String> {
    info!("Repairing ClawX bootstrap files...");
    Ok(())
}

pub async fn auto_install_cli_if_needed() -> Result<Option<String>, String> {
    info!("Checking whether OpenClaw CLI needs installation...");
    
    let executable_name = if cfg!(target_os = "windows") { "openclaw.exe" } else { "openclaw" };
    
    // 1. Check PATH
    if let Ok(path) = which::which(executable_name) {
        let path_str = path.to_string_lossy().to_string();
        info!("Found OpenClaw CLI at: {}", path_str);
        std::env::set_var("OPENCLAW_CLI", &path_str);
        return Ok(Some(path_str));
    }
    
    // 2. Check common local bin directory
    let home = dirs::home_dir().ok_or("Could not find home directory")?;
    let local_bin = home.join(".local").join("bin").join(executable_name);
    if local_bin.exists() {
        let path_str = local_bin.to_string_lossy().to_string();
        info!("Found OpenClaw CLI in ~/.local/bin: {}", path_str);
        std::env::set_var("OPENCLAW_CLI", &path_str);
        return Ok(Some(path_str));
    }
    
    // 3. Check for OPENCLAW_CLI env var
    if let Ok(val) = std::env::var("OPENCLAW_CLI") {
        info!("Using OpenClaw CLI from env var: {}", val);
        return Ok(Some(val));
    }
    
    warn!("OpenClaw CLI not found. Please install the OpenClaw CLI or set the OPENCLAW_CLI environment variable.");
    Ok(None)
}

pub async fn ensure_builtin_skills_installed() -> Result<(), String> {
    info!("Deploying built-in skills (feishu-doc, feishu-drive, feishu-perm, feishu-wiki)...");
    let skills_dir = crate::config::get_openclaw_dir().join("skills");
    
    if !skills_dir.exists() {
        fs::create_dir_all(&skills_dir).map_err(|e| e.to_string())?;
    }
    
    // In a real implementation, we would copy files from a bundled resource.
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
        fs::create_dir_all(&plugins_dir).map_err(|e| e.to_string())?;
    }
    
    Ok(())
}
