#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::list_engines,
            commands::list_plugins,
            commands::list_projects,
            commands::launch_project,
            commands::get_settings,
            commands::add_project_folder,
            commands::remove_project_folder,
        ])
        .run(tauri::generate_context!())
        .expect("EasyUE kunne ikke starte");
}
