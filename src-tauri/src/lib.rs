mod gateway;
pub mod config;
pub mod store;
pub mod agent;
pub mod provider;
pub mod channel;
pub mod host_api;
pub mod ipc;
pub mod utils;
pub mod tray;
pub mod menu;
pub mod workspace_utils;
pub mod oauth;
pub mod gateway_sync;

use tauri::Manager;
use tauri::Emitter;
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
        .plugin(tauri_plugin_os::init())
        // .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--silently"])))
        .on_menu_event(|app, event| {
            match event.id.as_ref() {
                "tray-show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "tray-open-chat" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        let _ = window.emit("navigate", "/");
                    }
                }
                "tray-open-settings" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        let _ = window.emit("navigate", "/settings");
                    }
                }
                "tray-check-updates" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("update:check", ());
                    }
                }
                "tray-quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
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

            let gateway_clone = gateway.clone();
            let store_clone = store.clone();

            tauri::async_runtime::spawn(async move {
                let _ = workspace_utils::ensure_clawx_context().await;
                let _ = workspace_utils::repair_clawx_only_bootstrap_files().await;
                let _ = workspace_utils::auto_install_cli_if_needed().await;
                let _ = workspace_utils::ensure_builtin_skills_installed().await;
                let _ = workspace_utils::ensure_preinstalled_skills_installed().await;
                let _ = workspace_utils::ensure_all_bundled_plugins_installed().await;
                
                let s = store_clone.read().await;
                let _ = gateway_sync::sync_gateway_config_before_launch(&s).await;
                let auto_start = s.get("gatewayAutoStart").and_then(|v| v.as_bool()).unwrap_or(true);
                drop(s);

                if auto_start {
                    let g = gateway_clone.read().await;
                    let _ = g.start(None).await;
                }
                
                tokio::spawn(gateway_sync::start_config_sync());
            });

            app.manage(store);
            app.manage(gateway);

            let _ = tray::create_tray(&app.handle());
            let _ = menu::create_menu(&app.handle());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::ipc_invoke,
            ipc::hostapi_fetch,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
