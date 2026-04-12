use tauri::{AppHandle, Manager};
use tauri::tray::{TrayIconBuilder, MouseButton, MouseButtonState, TrayIconEvent};
use tauri::menu::{Menu, MenuItem, Submenu};

pub fn create_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Create Menu Items
    let show_item = MenuItem::with_id(app, "tray-show", "Show ClawX", true, None::<&str>)?;
    
    let chat_item = MenuItem::with_id(app, "tray-open-chat", "Open Chat", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "tray-open-settings", "Open Settings", true, None::<&str>)?;
    let quick_actions = Submenu::with_items(app, "Quick Actions", true, &[&chat_item, &settings_item])?;
    
    let update_item = MenuItem::with_id(app, "tray-check-updates", "Check for Updates...", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "tray-quit", "Quit ClawX", true, None::<&str>)?;
    
    // 2. Build the Tray Menu
    let tray_menu = Menu::with_items(app, &[
        &show_item,
        &quick_actions,
        &update_item,
        &quit_item,
    ])?;

    // 3. Build the Tray Icon
    let _tray = TrayIconBuilder::new()
        .tooltip("ClawX - AI Assistant")
        .menu(&tray_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}
