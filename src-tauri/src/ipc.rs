use serde::{Deserialize, Serialize};
use tauri::State;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::gateway::GatewayManager;
use crate::store::AppStore;

const HOST_API_BASE: &str = "http://127.0.0.1:3211";

#[derive(Debug, Deserialize)]
pub struct HostApiFetchRequest {
    pub path: String,
    #[serde(default = "default_method")]
    pub method: String,
    pub headers: Option<std::collections::HashMap<String, String>>,
    pub body: Option<serde_json::Value>,
}

fn default_method() -> String {
    "GET".to_string()
}

#[derive(Debug, Serialize)]
pub struct HostApiFetchResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<HostApiFetchData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<HostApiFetchError>,
}

#[derive(Debug, Serialize)]
pub struct HostApiFetchData {
    pub status: u16,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HostApiFetchError {
    pub message: String,
}

#[tauri::command]
pub async fn hostapi_fetch(
    path: String,
    method: Option<String>,
    headers: Option<std::collections::HashMap<String, String>>,
    body: Option<serde_json::Value>,
) -> Result<HostApiFetchResponse, String> {
    if !path.starts_with('/') {
        return Ok(HostApiFetchResponse {
            ok: false,
            data: None,
            error: Some(HostApiFetchError {
                message: format!("Invalid path: {}", path),
            }),
        });
    }

    let url = format!("{}{}", HOST_API_BASE, path);
    let method_str = method.unwrap_or_else(|| "GET".to_string()).to_uppercase();

    let client = reqwest::Client::new();
    let mut req = match method_str.as_str() {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        "PUT" => client.put(&url),
        "DELETE" => client.delete(&url),
        _ => client.get(&url),
    };

    if let Some(h) = headers {
        for (k, v) in h {
            req = req.header(k, v);
        }
    }

    if let Some(b) = body {
        if b.is_string() {
            req = req.body(b.as_str().unwrap_or("").to_string());
        } else {
            req = req.json(&b);
        }
    }

    match req.send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            let ok = response.status().is_success();
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");

            let (json, text) = if status != 204 {
                if content_type.contains("application/json") {
                    let json: Option<serde_json::Value> = response.json().await.ok();
                    (json, None)
                } else {
                    let text: Option<String> = response.text().await.ok();
                    (None, text)
                }
            } else {
                (None, None)
            };

            Ok(HostApiFetchResponse {
                ok,
                data: Some(HostApiFetchData {
                    status,
                    ok,
                    json,
                    text,
                }),
                error: None,
            })
        }
        Err(e) => Ok(HostApiFetchResponse {
            ok: false,
            data: None,
            error: Some(HostApiFetchError {
                message: e.to_string(),
            }),
        }),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AppRequest {
    pub id: Option<String>,
    pub module: String,
    pub action: String,
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct AppResponse {
    pub id: Option<String>,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AppError>,
}

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: String,
    pub message: String,
}

#[tauri::command]
pub async fn ipc_invoke(
    channel: String,
    args: Option<Vec<serde_json::Value>>,
    app_handle: tauri::AppHandle,
    store: State<'_, Arc<RwLock<AppStore>>>,
    gateway: State<'_, Arc<RwLock<GatewayManager>>>,
) -> Result<serde_json::Value, String> {
    let args_vec = args.unwrap_or_default();
    let arg0 = args_vec.get(0).cloned();

    // hostapi:fetch - proxy to HTTP
    if channel == "hostapi:fetch" {
        let req_val = arg0.unwrap_or(serde_json::Value::Null);
        let path = req_val.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let method = req_val.get("method").and_then(|v| v.as_str()).map(|s| s.to_string());
        let headers = req_val.get("headers").and_then(|v| serde_json::from_value(v.clone()).ok());
        let body = req_val.get("body").cloned();
        
        let resp = hostapi_fetch(path, method, headers, body).await?;
        return Ok(serde_json::to_value(resp).map_err(|e| e.to_string())?);
    }

    // app:request - unified handler
    if channel == "app:request" {
        let req: AppRequest = serde_json::from_value(arg0.unwrap_or(serde_json::Value::Null))
            .map_err(|e| e.to_string())?;
        return handle_app_request(req, store, gateway).await;
    }

    // gateway:*
    if channel.starts_with("gateway:") {
        return handle_gateway(&channel, &args_vec, gateway, store).await;
    }

    // settings:*
    if channel.starts_with("settings:") {
        return handle_settings(&channel, &args_vec, store).await;
    }

    // app:*
    if channel.starts_with("app:") {
        return handle_app(&channel, &args_vec, app_handle).await;
    }

    // shell:*
    if channel.starts_with("shell:") {
        return handle_shell(&channel, &args_vec).await;
    }


    // Fallback: proxy to Host API
    let path = channel_to_path(&channel, &args_vec);
    if let Some(path) = path {
        let resp = hostapi_fetch(path, Some("GET".to_string()), None, arg0).await?;
        if resp.ok {
            if let Some(data) = resp.data {
                return Ok(data.json.unwrap_or(serde_json::Value::Null));
            }
        }
    }

    handle_misc(&channel, &args_vec, store).await
}

fn channel_to_path(channel: &str, _args: &[serde_json::Value]) -> Option<String> {
    match channel {
        "gateway:status" => Some("/api/gateway/status".to_string()),
        "provider:list" => Some("/api/provider-accounts".to_string()),
        "cron:list" => Some("/api/cron/jobs".to_string()),
        "usage:recentTokenHistory" => Some("/api/usage/recent-token-history".to_string()),
        _ => None,
    }
}

async fn handle_app_request(
    req: AppRequest,
    store: State<'_, Arc<RwLock<AppStore>>>,
    gateway: State<'_, Arc<RwLock<GatewayManager>>>,
) -> Result<serde_json::Value, String> {
    let module = &req.module;
    let action = &req.action;
    let payload = &req.payload;

    match (module.as_str(), action.as_str()) {
        ("settings", "getAll") => {
            let s = store.read().await;
            let data = serde_json::to_value(s.get_all()).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": data}))
        }
        ("settings", "get") => {
            let key = payload.as_ref().and_then(|p| p.get("key")).and_then(|v| v.as_str()).unwrap_or("");
            let s = store.read().await;
            let value = s.get(key).unwrap_or(serde_json::Value::Null);
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": value}))
        }
        ("settings", "set") => {
            let key = payload.as_ref().and_then(|p| p.get("key")).and_then(|v| v.as_str()).unwrap_or("");
            let value = payload.as_ref().and_then(|p| p.get("value")).cloned().unwrap_or(serde_json::Value::Null);
            let mut s = store.write().await;
            s.set(key, value).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": null}))
        }
        ("settings", "setMany") => {
            let patch = payload.as_ref().and_then(|p| p.as_object()).cloned().unwrap_or_default();
            let mut s = store.write().await;
            for (k, v) in patch {
                let _ = s.set(&k, v);
            }
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": null}))
        }
        ("settings", "reset") => {
            let mut s = store.write().await;
            s.reset().map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": null}))
        }
        ("gateway", "status") => {
            let g = gateway.read().await;
            let status = serde_json::to_value(g.get_status().await).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": status}))
        }
        ("agents", "list") => {
            match crate::agent::list_agents_snapshot() {
                Ok(snapshot) => Ok(serde_json::json!({"id": req.id, "ok": true, "data": snapshot})),
                Err(e) => Ok(serde_json::json!({"id": req.id, "ok": false, "error": {"code": "ERROR", "message": e}})),
            }
        }
        ("agents", "create") => {
            let name = payload.as_ref().and_then(|p| p.get("name")).and_then(|v| v.as_str()).unwrap_or("Agent");
            match crate::agent::create_agent(name) {
                Ok(snapshot) => Ok(serde_json::json!({"id": req.id, "ok": true, "data": snapshot})),
                Err(e) => Ok(serde_json::json!({"id": req.id, "ok": false, "error": {"code": "ERROR", "message": e}})),
            }
        }
        ("provider", "list") | ("provider", "listVendors") => {
            let vendors = crate::provider::list_vendors();
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": vendors}))
        }
        ("provider", _) | ("cron", _) | ("usage", _) => {
            let path = format!("/api/{}/{}", module, action.replace("recentTokenHistory", "recent-token-history"));
            let client = reqwest::Client::new();
    let url = format!("{}{}", HOST_API_BASE, path);
    let method_str = method.unwrap_or_else(|| "GET".to_string()).to_uppercase();
                Ok(res) => {
                    let json: serde_json::Value = res.json().await.unwrap_or(serde_json::Value::Null);
                    Ok(serde_json::json!({"id": req.id, "ok": true, "data": json}))
                }
                Err(_) => Ok(serde_json::json!({
                    "id": req.id,
                    "ok": true,
                    "data": null
                })),
            }
        }
        ("app", "version") => Ok(serde_json::json!({"id": req.id, "ok": true, "data": "0.2.2"})),
        ("app", "name") => Ok(serde_json::json!({"id": req.id, "ok": true, "data": "ClawX"})),
        ("app", "platform") => {
            let platform = std::env::consts::OS;
            Ok(serde_json::json!({"id": req.id, "ok": true, "data": platform}))
        }
        ("update", _) => Ok(serde_json::json!({
            "id": req.id,
            "ok": true,
            "data": null
        })),
        _ => Ok(serde_json::json!({
            "id": req.id,
            "ok": false,
            "error": {"code": "UNSUPPORTED", "message": format!("APP_REQUEST_UNSUPPORTED: {}:{}", module, action)}
        })),
    }
}

async fn handle_gateway(
    channel: &str,
    args: &[serde_json::Value],
    gateway: State<'_, Arc<RwLock<GatewayManager>>>,
    store: State<'_, Arc<RwLock<AppStore>>>,
) -> Result<serde_json::Value, String> {
    match channel {
        "gateway:status" => {
            let g = gateway.read().await;
            Ok(serde_json::to_value(g.get_status().await).map_err(|e| e.to_string())?)
        }
        "gateway:isConnected" => {
            let g = gateway.read().await;
            let status = g.get_status().await;
            Ok(serde_json::json!(status.state == "running"))
        }
        "gateway:start" => {
            let g = gateway.read().await; // Note: start is now taking &self
            g.start(None).await?;
            Ok(serde_json::json!(null))
        }
        "gateway:stop" => {
            let g = gateway.read().await; // Note: stop is now taking &self
            g.stop().await?;
            Ok(serde_json::json!(null))
        }
        "gateway:restart" => {
            let g = gateway.read().await; // Note: restart is now taking &self
            g.restart(None).await?;
            Ok(serde_json::json!(null))
        }
        "gateway:getControlUiUrl" => {
            let g = gateway.read().await;
            let status = g.get_status().await;
            let s = store.read().await;
            let token = s.get("gatewayToken")
                .and_then(|v| v.as_str().map(String::from))
                .unwrap_or_default();
            let url = format!("http://127.0.0.1:{}?token={}", status.port, urlencoding::encode(&token));
            Ok(serde_json::json!({
                "success": true,
                "url": url,
                "token": token
            }))
        }
        "gateway:httpProxy" => {
            let req = args.get(0).and_then(|v| v.as_object()).ok_or("gateway:httpProxy requires request object")?;
            let path = req.get("path").and_then(|v| v.as_str()).unwrap_or("/rpc");
            let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("POST");
            let body = req.get("body");
            let g = gateway.read().await;
            let base = format!("http://127.0.0.1:{}", g.get_status().await.port);
            let url = format!("{}{}", base, path);
            let client = reqwest::Client::new();
            let mut http_req = match method {
                "POST" => client.post(&url),
                "GET" => client.get(&url),
                "PUT" => client.put(&url),
                "DELETE" => client.delete(&url),
                _ => client.get(&url),
            };
            if let Some(b) = body {
                http_req = http_req.json(b);
            }
            match http_req.send().await {
                Ok(res) => {
                    let status = res.status().as_u16();
                    let json: Option<serde_json::Value> = res.json().await.ok();
                    Ok(serde_json::json!({
                        "ok": status >= 200 && status < 300,
                        "data": {"status": status, "ok": status >= 200 && status < 300, "json": json}
                    }))
                }
                Err(e) => Ok(serde_json::json!({
                    "ok": false,
                    "error": {"message": e.to_string()}
                })),
            }
        }
        "gateway:health" => {
            let g = gateway.read().await;
            let health = g.check_health().await;
            Ok(health)
        }
        _ => Err(format!("Unknown gateway channel: {}", channel)),
    }
}

async fn handle_settings(
    channel: &str,
    args: &[serde_json::Value],
    store: State<'_, Arc<RwLock<AppStore>>>,
) -> Result<serde_json::Value, String> {
    match channel {
        "settings:get" => {
            let key = args.get(0).and_then(|a| a.get("key")).and_then(|v| v.as_str()).unwrap_or("");
            let s = store.read().await;
            Ok(s.get(key).unwrap_or(serde_json::Value::Null))
        }
        "settings:getAll" => {
            let s = store.read().await;
            Ok(serde_json::to_value(s.get_all()).map_err(|e| e.to_string())?)
        }
        "settings:set" => {
            let payload = args.get(0).and_then(|a| a.as_object()).cloned().unwrap_or_default();
            let key = payload.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let value = payload.get("value").cloned().unwrap_or(serde_json::Value::Null);
            let mut s = store.write().await;
            s.set(key, value).map_err(|e| e.to_string())?;
            Ok(serde_json::json!(null))
        }
        _ => Err(format!("Unknown settings channel: {}", channel)),
    }
}

async fn handle_app(channel: &str, args: &[serde_json::Value], app_handle: tauri::AppHandle) -> Result<serde_json::Value, String> {
    match channel {
        "app:version" => Ok(serde_json::json!("0.2.2")),
        "app:name" => Ok(serde_json::json!("ClawX")),
        "app:platform" => Ok(serde_json::json!(std::env::consts::OS)),
        "app:getPath" => {
            let _name = args.get(0).and_then(|v| v.as_str()).unwrap_or("userData");
            let path = dirs::config_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("clawx");
            Ok(serde_json::json!(path.to_string_lossy()))
        }
        "app:quit" => {
            app_handle.exit(0);
            Ok(serde_json::json!(null))
        }
        "app:relaunch" => {
            app_handle.restart();
            Ok(serde_json::json!(null))
        }
        _ => Err(format!("Unknown app channel: {}", channel)),
    }
}

async fn handle_shell(channel: &str, _args: &[serde_json::Value]) -> Result<serde_json::Value, String> {
    match channel {
        "shell:openExternal" => {
            let url = _args.get(0).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let _ = open::that(url);
            Ok(serde_json::json!(null))
        }
        "shell:showItemInFolder" => {
            let path = _args.get(0).and_then(|v| v.as_str()).unwrap_or("").to_string();
            show_item_in_folder(&path);
            Ok(serde_json::json!(null))
        }
        "shell:openPath" => {
            let path = _args.get(0).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let _ = open::that(path);
            Ok(serde_json::json!(null))
        }
        _ => Err(format!("Unknown shell channel: {}", channel)),
    }
}

fn show_item_in_folder(path: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").args(["-R", path]).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").args(["/select,", path]).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = std::process::Command::new("xdg-open").arg(std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(path))).spawn();
}

async fn handle_misc(
    channel: &str,
    args: &[serde_json::Value],
    store: State<'_, Arc<RwLock<AppStore>>>,
) -> Result<serde_json::Value, String> {
    match channel {
        "window:minimize" | "window:maximize" | "window:close" => Ok(serde_json::json!(null)),
        "window:isMaximized" => Ok(serde_json::json!(false)),
        "dialog:open" => Ok(serde_json::json!({ "canceled": true })),
        "file:stage" => {
            let file_paths = args.iter().flat_map(|v| v.as_array()).flatten().filter_map(|v| v.as_str()).collect::<Vec<_>>();
            let outbound_dir = crate::config::get_openclaw_dir().join("media").join("outbound");
            std::fs::create_dir_all(&outbound_dir).map_err(|e| e.to_string())?;

            let mut results = Vec::new();
            for file_path in file_paths {
                let id = uuid::Uuid::new_v4().to_string();
                let path = std::path::Path::new(file_path);
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let fileName = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let staged_name = if ext.is_empty() { id.clone() } else { format!("{}.{}", id, ext) };
                let staged_path = outbound_dir.join(&staged_name);
                
                std::fs::copy(path, &staged_path).map_err(|e| e.to_string())?;
                let meta = std::fs::metadata(&staged_path).map_err(|e| e.to_string())?;
                
                results.push(serde_json::json!({
                    "id": id,
                    "fileName": fileName,
                    "mimeType": "application/octet-stream", // Simplified
                    "fileSize": meta.len(),
                    "stagedPath": staged_path.to_string_lossy(),
                    "preview": null
                }));
            }
            Ok(serde_json::json!(results))
        }
        "file:stageBuffer" => {
            let payload = args.get(0).ok_or("Missing payload")?;
            let base64 = payload.get("base64").and_then(|v| v.as_str()).ok_or("Missing base64")?;
            let fileName = payload.get("fileName").and_then(|v| v.as_str()).ok_or("Missing fileName")?;
            
            let outbound_dir = crate::config::get_openclaw_dir().join("media").join("outbound");
            std::fs::create_dir_all(&outbound_dir).map_err(|e| e.to_string())?;
            
            let id = uuid::Uuid::new_v4().to_string();
            let path = std::path::Path::new(fileName);
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let staged_name = if ext.is_empty() { id.clone() } else { format!("{}.{}", id, ext) };
            let staged_path = outbound_dir.join(&staged_name);
            
            use base64::{Engine as _, engine::general_purpose};
            let buffer = general_purpose::STANDARD.decode(base64).map_err(|e| e.to_string())?;
            std::fs::write(&staged_path, &buffer).map_err(|e| e.to_string())?;
            
            Ok(serde_json::json!({
                "id": id,
                "fileName": fileName,
                "mimeType": "application/octet-stream",
                "fileSize": buffer.len(),
                "stagedPath": staged_path.to_string_lossy(),
                "preview": null
            }))
        }
        "session:delete" => {
            let session_key = args.get(0).and_then(|v| v.as_str()).unwrap_or("");
            if !session_key.starts_with("agent:") {
                return Err("Invalid session key".to_string());
            }
            let parts: Vec<&str> = session_key.split(':').collect();
            if parts.len() < 3 {
                return Err("Invalid session key format".to_string());
            }
            let agent_id = parts[1];
            let suffix = parts[2];
            
            let sessions_dir = crate::config::get_openclaw_dir().join("agents").join(agent_id).join("sessions");
            let session_file = sessions_dir.join(format!("{}.jsonl", suffix));
            let deleted_file = sessions_dir.join(format!("{}.deleted.jsonl", suffix));
            
            if session_file.exists() {
                std::fs::rename(session_file, deleted_file).map_err(|e| e.to_string())?;
            }
            
            // Also try to remove from sessions.json if it exists
            let sessions_json_path = sessions_dir.join("sessions.json");
            if sessions_json_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&sessions_json_path) {
                    if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&content) {
                        if let Some(sessions) = json.get_mut("sessions").and_then(|s| s.as_array_mut()) {
                            sessions.retain(|s| s.get("key").and_then(|k| k.as_str()) != Some(session_key));
                        } else if let Some(obj) = json.as_object_mut() {
                            obj.remove(session_key);
                        }
                        let _ = std::fs::write(&sessions_json_path, serde_json::to_string_pretty(&json).unwrap());
                    }
                }
            }
            
            Ok(serde_json::json!({ "success": true }))
        }
        "media:getThumbnails" => Ok(serde_json::json!([])),
        "media:saveImage" => Ok(serde_json::json!({ "success": false })),
        "uv:check" => {
            let installed = crate::utils::check_command_installed("uv");
            Ok(serde_json::json!({ "installed": installed }))
        }
        "uv:install-all" => Ok(serde_json::json!({ "success": false, "error": "Tauri auto-install not yet implemented" })),
        "openclaw:status" => {
            let installed = crate::utils::check_command_installed("openclaw");
            let version = if installed { crate::utils::get_command_version("openclaw") } else { None };
            Ok(serde_json::json!({ "installed": installed, "version": version }))
        }
        "openclaw:isReady" => {
            let installed = crate::utils::check_command_installed("openclaw");
            Ok(serde_json::json!(installed))
        }
        "openclaw:getDir" | "openclaw:getConfigDir" | "openclaw:getSkillsDir" => {
            let path = crate::config::get_openclaw_dir();
            Ok(serde_json::json!(path.to_string_lossy()))
        }
        "openclaw:getCliCommand" => Ok(serde_json::json!("openclaw")),
        "log:getDir" => {
            let path = crate::config::get_openclaw_dir().join("logs");
            Ok(serde_json::json!(path.to_string_lossy()))
        }
        "log:listFiles" => {
            let path = crate::config::get_openclaw_dir().join("logs");
            let mut files = Vec::new();
            if path.exists() {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        if let Ok(meta) = entry.metadata() {
                            if meta.is_file() {
                                files.push(entry.file_name().to_string_lossy().to_string());
                            }
                        }
                    }
                }
            }
            Ok(serde_json::json!(files))
        }
        "log:readFile" => {
            let filename = args.get(0).and_then(|v| v.as_str()).unwrap_or("");
            let path = crate::config::get_openclaw_dir().join("logs").join(filename);
            if path.exists() {
                let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                Ok(serde_json::json!(content))
            } else {
                Err("Log file not found".to_string())
            }
        }
        "log:getRecent" => {
            // Simplified: return most recent log file content
            let path = crate::config::get_openclaw_dir().join("logs");
            let mut latest_file = None;
            let mut latest_time = std::time::SystemTime::UNIX_EPOCH;

            if path.exists() {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        if let Ok(meta) = entry.metadata() {
                            if let Ok(modified) = meta.modified() {
                                if modified > latest_time {
                                    latest_time = modified;
                                    latest_file = Some(entry.path());
                                }
                            }
                        }
                    }
                }
            }

            if let Some(p) = latest_file {
                let content = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
                Ok(serde_json::json!(content))
            } else {
                Ok(serde_json::json!(null))
            }
        }
        _ => Err(format!("Unknown channel: {}", channel)),
    }
}
