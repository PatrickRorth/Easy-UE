// Always a GUI app: no console window, also for the debug exe that autostart runs.
#![windows_subsystem = "windows"]

mod auth;
mod aumid;
mod checker;
mod fab_view;
mod procs;
mod project_job;
mod commands;
mod installer;
mod epic_sync;
mod engines_job;
mod texts;
mod token_store;
mod tray;

use tauri::WindowEvent;
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

pub async fn refresh_tray(app: &tauri::AppHandle, view: &checker::CheckStateView) {
    tray::refresh(app, view).await;
}

/// First run: autostart on, remembered in settings.json.
fn first_run_autostart(app: &tauri::AppHandle) {
    let path = easyue_core::settings::default_path();
    let mut s = easyue_core::settings::Settings::load(&path);
    if s.autostart.is_none() && app.autolaunch().enable().is_ok() {
        s.autostart = Some(true);
        let _ = s.save(&path);
    }
}

fn main() {
    tauri::Builder::default()
        // Must be first: a second start only shows the running window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(auth::AuthState::new())
        .manage(checker::CheckState::new())
        .manage(checker::SeenState::load())
        .manage(installer::InstallState::new())
        .manage(fab_view::FabState::default())
        .setup(|app| {
            texts::set_danish(easyue_core::settings::Settings::load(&easyue_core::settings::default_path()).is_danish());
            aumid::register();
            aumid::ensure_shortcut();
            tray::create(app.handle())?;
            first_run_autostart(app.handle());
            if !std::env::args().any(|a| a == "--hidden") {
                tray::show_main(app.handle());
            }
            // Before anything else touches plugin folders.
            installer::recover_all();
            project_job::recover();
            engines_job::recover_all_engines();
            checker::spawn_scheduler(app.handle().clone());
            // Parse installed engine manifests in the background, so "Change parts…" opens at once.
            tauri::async_runtime::spawn_blocking(engines_job::warm_part_sizes);
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window hides it to the tray; "Quit" quits.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_engines,
            commands::list_plugins,
            commands::list_projects,
            commands::launch_project,
            commands::get_settings,
            commands::add_project_folder,
            commands::remove_project_folder,
            commands::get_autostart,
            commands::set_autostart,
            auth::auth_status,
            auth::start_login,
            auth::logout,
            auth::auth_capture,
            checker::check_now,
            checker::get_check_state,
            checker::dismiss_new_purchases,
            installer::update_plugin,
            installer::install_plugin,
            installer::undo_plugin,
            installer::cancel_install,
            installer::get_install_state,
            installer::list_install_candidates,
            installer::list_easyue_installed,
            epic_sync::epic_sync_status,
            engines_job::update_engine,
            engines_job::resume_engine,
            engines_job::engine_update_info,
            engines_job::list_engine_jobs,
            engines_job::list_installable_engines,
            engines_job::engine_parts,
            engines_job::install_engine,
            engines_job::run_prereqs,
            engines_job::engine_size,
            engines_job::engine_extra,
            engines_job::free_space,
            engines_job::delete_engine,
            installer::keep_plugins,
            engines_job::discard_engine_plan,
            commands::set_language,
            commands::launch_engine,
            engines_job::change_engine_parts,
            engines_job::installed_parts,
            project_job::create_project,
            project_job::create_project_targets,
            commands::list_library,
            engines_job::engine_preview,
            project_job::list_add_targets,
            project_job::add_to_project,
            fab_view::fab_show,
            fab_view::fab_hide,
            fab_view::fab_nav,
            fab_view::fab_current_url,
            fab_view::fab_bar,
        ])
        .run(tauri::generate_context!())
        .expect("EasyUE could not start");
}
