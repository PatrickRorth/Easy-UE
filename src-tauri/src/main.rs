#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod commands;
mod token_store;
mod updates;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(auth::AuthState(tokio::sync::Mutex::new(None)))
        .manage(updates::UpdatesState(tokio::sync::Mutex::new(None)))
        .setup(|app| {
            auth::restore_in_background(app.handle().clone());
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
            updates::check_updates,
        ])
        .run(tauri::generate_context!())
        .expect("EasyUE kunne ikke starte");
}
