fn main() {
    // Listing app commands turns on per-window ACL: each window may call only
    // the commands its capability allows (auth_capture is epic-login only).
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "list_engines",
        "list_plugins",
        "list_projects",
        "launch_project",
        "get_settings",
        "add_project_folder",
        "remove_project_folder",
        "get_autostart",
        "set_autostart",
        "auth_status",
        "start_login",
        "logout",
        "auth_capture",
        "check_now",
        "get_check_state",
        "dismiss_new_purchases",
        "update_plugin",
        "install_plugin",
        "undo_plugin",
        "cancel_install",
        "get_install_state",
        "list_install_candidates",
        "list_easyue_installed",
    ])))
    .expect("tauri build failed");
}
