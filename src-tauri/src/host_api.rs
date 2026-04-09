use axum::{
    extract::{Path, State},
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};

use super::gateway::GatewayManager;
use super::store::AppStore;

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
        .route("/api/provider-accounts", get(provider_accounts))
        .route("/api/provider-accounts/default", get(get_default_account).put(set_default_account))
        .route("/api/agents", get(agents_list).post(agents_create))
        .route("/api/agents/{id}", put(agents_update).delete(agents_delete))
        .route("/api/agents/{id}/model", put(agents_update_model))
        .route("/api/channels/configured", get(channels_configured))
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
    let status = gateway.get_status();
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
    let status = gateway.get_status();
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
    Json(serde_json::to_value(gateway.get_status()).unwrap())
}

async fn gateway_health(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    Json(gateway.check_health().await)
}

async fn gateway_start(State(state): State<HostApiState>) -> Json<Value> {
    let mut gateway = state.gateway.write().await;
    match gateway.start() {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_stop(State(state): State<HostApiState>) -> Json<Value> {
    let mut gateway = state.gateway.write().await;
    match gateway.stop() {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_restart(State(state): State<HostApiState>) -> Json<Value> {
    let mut gateway = state.gateway.write().await;
    match gateway.restart() {
        Ok(_) => Json(serde_json::json!({"success": true})),
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn gateway_control_ui(State(state): State<HostApiState>) -> Json<Value> {
    let gateway = state.gateway.read().await;
    let status = gateway.get_status();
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

async fn provider_accounts() -> Json<Value> {
    match super::provider::list_accounts() {
        Ok(accounts) => Json(serde_json::json!(accounts)),
        Err(_) => Json(serde_json::json!([])),
    }
}

async fn get_default_account() -> Json<Value> {
    Json(serde_json::json!({"accountId": null}))
}

async fn set_default_account(Json(_body): Json<Value>) -> Json<Value> {
    Json(serde_json::json!({"success": true}))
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
            let _ = gateway.reload();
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
            let _ = gateway.reload();
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn agents_delete(State(state): State<HostApiState>, Path(id): Path<String>) -> Json<Value> {
    match super::agent::delete_agent(&id) {
        Ok(snapshot) => {
            let gateway = state.gateway.read().await;
            let _ = gateway.reload();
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
            let _ = gateway.reload();
            Json(serde_json::to_value(snapshot).unwrap())
        }
        Err(e) => Json(serde_json::json!({"success": false, "error": e})),
    }
}

async fn channels_configured() -> Json<Value> {
    Json(serde_json::json!([]))
}

async fn skills_configs() -> Json<Value> {
    Json(serde_json::json!([]))
}

async fn clawhub_list() -> Json<Value> {
    Json(serde_json::json!([]))
}

async fn cron_jobs() -> Json<Value> {
    Json(serde_json::json!([]))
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
