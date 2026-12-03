#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod commands;
mod token_store;
mod aumid;
mod checker;
mod texts;

/// Tray refresh hook (the tray arrives in Task 5).
pub async fn refresh_tray(_app: &tauri::AppHandle, _view: &checker::CheckStateView) {}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(auth::AuthState::new())
        .manage(checker::CheckState::new())
        .manage(checker::SeenState::load())
        .setup(|app| {
            aumid::register();
            checker::spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_engines,
            commands::list_plugins,
            commands::list_projects,
            commands::launch_project,
            commands::get_settings,
            commands::add_project_folder,
            commands::remove_project_folder,
            auth::auth_status,
            auth::start_login,
            auth::logout,
            auth::auth_capture,
            checker::check_now,
            checker::get_check_state,
            checker::dismiss_new_purchases,
        ])
        .run(tauri::generate_context!())
        .expect("EasyUE kunne ikke starte");
}
