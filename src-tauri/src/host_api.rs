use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put, delete},
    Json, Router,
};
use serde_json::Value;
use std::sync::Arc;
use std::collections::HashMap;
use std::fs;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};

use crate::gateway::GatewayManager;
use crate::store::AppStore;

#[derive(Clone)]
pub struct HostApiState {
    pub store: Arc<RwLock<AppStore>>,
    pub gateway: Arc<RwLock<GatewayManager>>,
}

pub async fn start_server(state: HostApiState, port: u16) {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/events", get(sse_events))
        .route("/api/app/gateway-info", get(gateway_info))
        .route("/api/app/openclaw-doctor", post(openclaw_doctor))
        .route("/api/gateway/status", get(gateway_status))
        .route("/api/gateway/health", get(gateway_health))
        .route("/api/gateway/start", post(gateway_start))
        .route("/api/gateway/stop", post(gateway_stop))
        .route("/api/gateway/restart", post(gateway_restart))
        .route("/api/gateway/control-ui", get(gateway_control_ui))
        .route("/api/chat/send-with-media", post(chat_send_with_media))
        .route("/api/settings", get(get_all_settings).put(put_settings))
        .route("/api/settings/reset", post(reset_settings))
        .route("/api/settings/{key}", get(get_setting).put(put_setting))
        .route("/api/provider-vendors", get(provider_vendors))
        .route("/api/provider-accounts", get(provider_accounts).post(create_provider_account))
        .route("/api/provider-accounts/default", get(get_default_account).put(set_default_account))
        .route("/api/provider-accounts/{id}", put(update_provider_account).delete(delete_provider_account))
        .route("/api/providers", get(legacy_providers))
        .route("/api/providers/default", get(get_legacy_default))
        .route("/api/providers/validate", post(validate_legacy_provider))
        .route("/api/agents", get(agents_list).post(agents_create))
        .route("/api/agents/{id}", put(agents_update).delete(agents_delete))
        .route("/api/agents/{id}/model", put(agents_update_model))
        .route("/api/channels/configured", get(channels_configured))
        .route("/api/channels/{channel_type}/config", get(get_channel_config).post(save_channel_config).delete(delete_channel_config))
        .route("/api/skills/configs", get(skills_configs))
        .route("/api/clawhub/list", get(clawhub_list))
        .route("/api/cron/jobs", get(cron_jobs))
        .route("/api/usage/recent-token-history", get(usage_history))
        .route("/api/logs", get(logs_recent))
        .fallback(not_found)
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
        .await
        .expect("Failed to bind Host API");
    axum::serve(listener, app).await.expect("Host API server error");
}

async fn sse_events(State(state): State<HostApiState>) -> impl IntoResponse {
    let gateway = state.gateway.read().await;
    let status = gateway.get_status().await;
    let data = serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string());
    
    (
        [
            ("Content-Type", "text/event-stream; charset=utf-8"),
            ("Cache-Control", "no-cache, no-transform"),
            ("Connection", "keep-alive"),
            ("Access-Control-Allow-Origin", "*"),
        ],
        axum::body::Body::from(format!(": connected\n\nevent: gateway:status\ndata: {}\n\n", data)),
    )
}

async fn gateway_info(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    let status = gateway.get_status().await;
    let store = state.store.read().await;
    let token = store.get("gatewayToken").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    Json(serde_json::json!({
        "wsUrl": format!("ws://127.0.0.1:{}/ws", status.port),
        "token": token,
        "port": status.port
    }))
}

async fn openclaw_doctor(Json(body): Json<Value>) -> Json<Value> {
    let mode = body.get("mode").and_then(|v| v.as_str()).unwrap_or("diagnose");
    Json(serde_json::json!({
        "success": true,
        "output": format!("OpenClaw Doctor ({} mode) - Rust implementation", mode),
        "errors": []
    }))
}

async fn gateway_status(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    Json(serde_json::to_value(gateway.get_status().await).unwrap())
}

async fn gateway_health(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    Json(gateway.check_health().await)
}

async fn gateway_start(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    match gateway.start(None).await {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_stop(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    match gateway.stop().await {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_restart(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    match gateway.restart(None).await {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_control_ui(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    let status = gateway.get_status().await;
    let store = state.store.read().await;
    let token = store.get("gatewayToken").and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let url = format!("http://127.0.0.1:{}?token={}", status.port, urlencoding::encode(&token));
    Json(serde_json::json!({
        "success": true,
        "url": url,
        "token": token,
        "port": status.port
    }))
}

async fn chat_send_with_media(Json(_body): Json<Value>) -> Json<Value> {
    Json(serde_json::json!({"success": false, "error": "chat.send with media - Rust implementation placeholder"}))
}

async fn get_all_settings(State(state): State<HostApiState>) -> Json<Value> {
    let store = state.store.read().await;
    let data: Value = serde_json::to_value(store.get_all()).unwrap_or(Value::Object(Default::default()));
    Json(data)
}

async fn put_settings(State(state): State<HostApiState>, Json(patch): Json<serde_json::Map<String, Value>>) -> Json<Value> {
    let mut store = state.store.write().await;
    for (k, v) in patch {
        let _ = store.set(&k, v);
    }
    Json(serde_json::json!({"success": true}))
}

async fn get_setting(State(state): State<HostApiState>, Path(key): Path<String>) -> Json<Value> {
    let store = state.store.read().await;
    let value = store.get(&key).unwrap_or(serde_json::Value::Null);
    Json(serde_json::json!({"value": value}))
}

async fn put_setting(
    State(state): State<HostApiState>,
    Path(key): Path<String>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let value = body.get("value").cloned().unwrap_or(serde_json::Value::Null);
    let mut store = state.store.write().await;
    match store.set(&key, value) {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e.to_string()})),
    }
}

async fn reset_settings(State(state): State<HostApiState>) -> Json<Value> {
    let mut store = state.store.write().await;
    match store.reset() {
        Ok(_) => Json(serde_json::json!({"success": true, "settings": {}})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e.to_string()})),
    }
}

async fn provider_vendors() -> Json<Value> {
    Json(serde_json::json!(super::provider::list_vendors()))
}

async fn provider_accounts(State(state): State<HostApiState>) -> Json<Value> {
    let store = state.store.read().await;
    let accounts = super::provider::list_accounts_from_store(store.get_all());
    Json(serde_json::json!(accounts))
}

async fn get_default_account(State(state): State<HostApiState>) -> Json<Value> {
    let store = state.store.read().await;
    let account_id = store.get("defaultProviderAccountId").and_then(|v| v.as_str().map(String::from));
    Json(serde_json::json!({"accountId": account_id}))
}

async fn set_default_account(State(state): State<HostApiState>, Json(body): Json<Value>) -> Json<Value> {
    let account_id = body.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    let mut store = state.store.write().await;
    let _ = store.set("defaultProviderAccountId", serde_json::json!(account_id));
    
    // Also update isDefault on all accounts in store
    if let Some(mut accounts_val) = store.get("providerAccounts") {
        if let Ok(mut accounts_map) = serde_json::from_value::<HashMap<String, super::provider::ProviderAccount>>(accounts_val.clone()) {
            for (id, acc) in accounts_map.iter_mut() {
                acc.is_default = id == account_id;
            }
            let _ = store.set("providerAccounts", serde_json::to_value(accounts_map).unwrap());
        }
    }
    
    Json(serde_json::json!({"success": true}))
}

async fn create_provider_account(State(state): State<HostApiState>, Json(body): Json<Value>) -> Json<Value> {
    let account_val = body.get("account").cloned().unwrap_or(serde_json::Value::Null);
    let api_key = body.get("apiKey").and_then(|v| v.as_str());
    
    if let Ok(account) = serde_json::from_value::<super::provider::ProviderAccount>(account_val.clone()) {
        let mut store = state.store.write().await;
        let mut accounts = store.get("providerAccounts")
            .and_then(|v| serde_json::from_value::<HashMap<String, super::provider::ProviderAccount>>(v).ok())
            .unwrap_or_default();
        
        accounts.insert(account.id.clone(), account.clone());
        let _ = store.set("providerAccounts", serde_json::to_value(accounts).unwrap());
        
        // Sync to openclaw.json
        if let Err(e) = super::provider::sync_account_to_openclaw(&account, api_key) {
            return Json(serde_json::json!({"success": false, "error": e}));
        }
        
        Json(serde_json::json!({"success": true, "account": account}))
    } else {
        Json(serde_json::json!({"success": false, "error": "Invalid account data"}))
    }
}

async fn update_provider_account(
    State(state): State<HostApiState>,
    Path(id): Path<String>,
    Json(body): Json<Value>
) -> Json<Value> {
    let updates = body.get("updates").cloned().unwrap_or(serde_json::json!({}));
    let api_key = body.get("apiKey").and_then(|v| v.as_str());
    
    let mut store = state.store.write().await;
    let mut accounts = store.get("providerAccounts")
        .and_then(|v| serde_json::from_value::<HashMap<String, super::provider::ProviderAccount>>(v).ok())
        .unwrap_or_default();
    
    if let Some(existing) = accounts.get_mut(&id) {
        // Apply updates manually or via merge
        let mut existing_val = serde_json::to_value(&existing).unwrap();
        if let Some(updates_obj) = updates.as_object() {
            if let Some(existing_obj) = existing_val.as_object_mut() {
                for (k, v) in updates_obj {
                    existing_obj.insert(k.clone(), v.clone());
                }
            }
        }
        
        if let Ok(updated) = serde_json::from_value::<super::provider::ProviderAccount>(existing_val) {
            *existing = updated.clone();
            let _ = store.set("providerAccounts", serde_json::to_value(&accounts).unwrap());
            
            // Sync to openclaw.json
            if let Err(e) = super::provider::sync_account_to_openclaw(&updated, api_key) {
                return Json(serde_json::json!({"success": false, "error": e}));
            }
            
            Json(serde_json::json!({"success": true, "account": updated}))
        } else {
            Json(serde_json::json!({"success": false, "error": "Failed to apply updates"}))
        }
    } else {
        Json(serde_json::json!({"success": false, "error": "Account not found"}))
    }
}

async fn delete_provider_account(State(state): State<HostApiState>, Path(id): Path<String>) -> Json<Value> {
    let mut store = state.store.write().await;
    let mut accounts = store.get("providerAccounts")
        .and_then(|v| serde_json::from_value::<HashMap<String, super::provider::ProviderAccount>>(v).ok())
        .unwrap_or_default();
    
    if let Some(account) = accounts.remove(&id) {
        let _ = store.set("providerAccounts", serde_json::to_value(&accounts).unwrap());
        
        // Also remove from openclaw.json? Usually we just disable it or remove it.
        // For simplicity, let's just remove the API key if it's there.
        let _ = super::provider::delete_api_key(&account.vendor_id, None);
        
        Json(serde_json::json!({"success": true}))
    } else {
        Json(serde_json::json!({"success": false, "error": "Account not found"}))
    }
}

async fn legacy_providers() -> Json<Value> {
    match super::provider::list_legacy_providers_with_key_info() {
        Ok(providers) => Json(serde_json::json!(providers)),
        Err(_) => Json(serde_json::json!([])),
    }
}

async fn get_legacy_default() -> Json<Value> {
    Json(serde_json::json!({"providerId": null}))
}

async fn validate_legacy_provider(Json(_body): Json<Value>) -> Json<Value> {
    Json(serde_json::json!({"valid": true}))
}

async fn agents_list() -> Json<Value> {
    match super::agent::list_agents_snapshot() {
        Ok(snapshot) => Json(serde_json::to_value(snapshot).unwrap()),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn agents_create(State(state): State<HostApiState>, Json(body): Json<Value>) -> Json<Value> {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("Agent");
    match super::agent::create_agent(name) {
        Ok(snapshot) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn agents_update(State(state): State<HostApiState>, Path(id): Path<String>, Json(body): Json<Value>) -> Json<Value> {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("Agent");
    match super::agent::update_agent_name(&id, name) {
        Ok(snapshot) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn agents_delete(State(state): State<HostApiState>, Path(id): Path<String>) -> Json<Value> {
    match super::agent::delete_agent(&id) {
        Ok(snapshot) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn agents_update_model(State(state): State<HostApiState>, Path(id): Path<String>, Json(body): Json<Value>) -> Json<Value> {
    let model_ref = body.get("modelRef").and_then(|v| v.as_str().map(String::from));
    match super::agent::update_agent_model(&id, model_ref) {
        Ok(snapshot) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn channels_configured() -> Json<Value> {
    match super::channel::list_configured_channels() {
        Ok(channels) => Json(serde_json::json!(channels)),
        Err(_) => Json(serde_json::json!([])),
    }
}

async fn get_channel_config(Path(channel_type): Path<String>) -> Json<Value> {
    match super::channel::get_channel_config(&channel_type) {
        Ok(config) => Json(config),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn save_channel_config(
    State(state): State<HostApiState>,
    Path(channel_type): Path<String>,
    Json(body): Json<Value>
) -> Json<Value> {
    match super::channel::save_channel_config(&channel_type, body) {
        Ok(_) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::json!({"success": true}))
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn delete_channel_config(
    State(state): State<HostApiState>,
    Path(channel_type): Path<String>
) -> Json<Value> {
    match super::channel::delete_channel_config(&channel_type) {
        Ok(_) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload().await;
            Json(serde_json::json!({"success": true}))
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn skills_configs() -> Json<Value> {
    let mut configs = HashMap::new();
    let agents_dir = crate::config::get_openclaw_dir().join("agents");
    
    if agents_dir.exists() {
        if let Ok(entries) = fs::read_dir(agents_dir) {
            for entry in entries.filter_map(Result::ok) {
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let agent_id = entry.file_name().to_string_lossy().to_string();
                    let skill_config_path = entry.path().join("agent").join("skills.json");
                    if skill_config_path.exists() {
                        if let Ok(content) = fs::read_to_string(skill_config_path) {
                            if let Ok(json) = serde_json::from_str::<Value>(&content) {
                                configs.insert(agent_id, json);
                            }
                        }
                    }
                }
            }
        }
    }
    
    Json(serde_json::to_value(configs).unwrap_or(serde_json::json!({})))
}

async fn clawhub_list() -> Json<Value> {
    let skills_dir = crate::config::get_openclaw_dir().join("skills");
    let mut results = Vec::new();
    
    if skills_dir.exists() {
        if let Ok(entries) = fs::read_dir(skills_dir) {
            for entry in entries.filter_map(Result::ok) {
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let slug = entry.file_name().to_string_lossy().to_string();
                    results.push(serde_json::json!({
                        "slug": slug,
                        "version": "1.0.0",
                        "source": "openclaw-managed",
                        "baseDir": entry.path().to_string_lossy().to_string(),
                    }));
                }
            }
        }
    }
    
    Json(serde_json::json!(results))
}

async fn cron_jobs() -> Json<Value> {
    let mut jobs = Vec::new();
    let agents_dir = crate::config::get_openclaw_dir().join("agents");
    
    if agents_dir.exists() {
        if let Ok(entries) = fs::read_dir(agents_dir) {
            for entry in entries.filter_map(Result::ok) {
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    let cron_path = entry.path().join("agent").join("cron.json");
                    if cron_path.exists() {
                        if let Ok(content) = fs::read_to_string(cron_path) {
                            if let Ok(json) = serde_json::from_str::<Value>(&content) {
                                if let Some(arr) = json.as_array() {
                                    jobs.extend(arr.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    Json(serde_json::to_value(jobs).unwrap_or(serde_json::json!([])))
}

async fn usage_history() -> Json<Value> {
    Json(serde_json::json!([]))
}

async fn logs_recent() -> Json<Value> {
    Json(serde_json::json!([]))
}

async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(serde_json::json!({"success": false, "error": "Not found"}))).into_response()
}
