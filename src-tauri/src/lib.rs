mod gateway;
pub mod config;
pub mod store;
pub mod agent;
pub mod provider;
pub mod channel;
pub mod host_api;
pub mod ipc;
pub mod utils;

use tauri::Manager;
use std::sync::Arc;
use tokio::sync::RwLock;

use gateway::GatewayManager;
use host_api::HostApiState;
use store::AppStore;

const HOST_API_PORT: u16 = 3211;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .setup(|app| {
            let _handle = app.handle().clone();
            let store = Arc::new(RwLock::new(
                AppStore::new(app.handle()).map_err(|e| e.to_string())?
            ));
            let gateway = Arc::new(RwLock::new(GatewayManager::new()));
            let api_state = HostApiState {
                store: store.clone(),
                gateway: gateway.clone(),
            };

            tauri::async_runtime::spawn(async move {
                host_api::start_server(api_state, HOST_API_PORT).await;
            });

            app.manage(store);
            app.manage(gateway);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::ipc_invoke,
            ipc::hostapi_fetch,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
