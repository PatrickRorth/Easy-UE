use easyue_core::engines::{discover_engines, read_launcher_installed, read_registry_builds};
use easyue_core::model::{Engine, Plugin, Project};
use easyue_core::paths::EpicPaths;
use easyue_core::plugins::{load_item_index, scan_engine_plugins};
use easyue_core::projects::{editor_for_engine, launch_editor, launch_project as core_launch, list_projects as core_list, read_engine_association, resolve_engine};
use easyue_core::settings::{default_path, Settings};
use crate::texts;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    #[serde(flatten)]
    pub project: Project,
    pub engine_version: Option<String>,
    pub editor_exe: Option<PathBuf>,
}

pub(crate) fn engines_now() -> Vec<Engine> {
    let paths = EpicPaths::system();
    discover_engines(&read_launcher_installed(&paths.launcher_installed), &read_registry_builds())
}

/// Runs blocking file IO off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_engines() -> Result<Vec<Engine>, String> {
    blocking(engines_now).await
}

#[tauri::command]
pub async fn list_plugins(engine_path: String) -> Result<Vec<Plugin>, String> {
    blocking(move || {
        let items = load_item_index(&EpicPaths::system().manifests_dir);
        let engine = Path::new(&engine_path);
        let mut plugins = scan_engine_plugins(engine, &items);
        let own = easyue_core::installed::InstalledList::load(&easyue_core::installed::default_path());
        easyue_core::installed::overlay_plugins(&mut plugins, engine, &own);
        plugins
    })
    .await
}

#[tauri::command]
pub async fn list_projects() -> Result<Vec<ProjectView>, String> {
    blocking(|| {
        let engines = engines_now();
        let settings = Settings::load(&default_path());
        core_list(&EpicPaths::system().ue_local_app_data, &settings.project_folders)
            .into_iter()
            .map(|project| {
                let engine = resolve_engine(&project.engine_association, &engines);
                ProjectView {
                    engine_version: engine.map(|e| e.version.clone()),
                    editor_exe: engine.and_then(|e| e.editor_exe.clone()),
                    project,
                }
            })
            .collect()
    })
    .await
}

#[tauri::command]
pub async fn launch_project(uproject_path: String) -> Result<(), String> {
    blocking(move || {
        let path = PathBuf::from(&uproject_path);
        let engines = engines_now();
        let exe = resolve_engine(&read_engine_association(&path), &engines)
            .and_then(|e| e.editor_exe.clone())
            .ok_or_else(|| texts::ENGINE_NOT_INSTALLED().to_string())?;
        core_launch(&exe, &path).map_err(|e| texts::launch_failed(&e.to_string()))
    })
    .await?
}

/// "Nyt projekt": starts an engine's editor without a project (Unreal's project browser).
#[tauri::command]
pub async fn launch_engine(engine_path: String) -> Result<(), String> {
    blocking(move || {
        let exe = editor_for_engine(&engines_now(), Path::new(&engine_path)).ok_or_else(|| texts::ENGINE_NOT_INSTALLED().to_string())?;
        launch_editor(&exe).map_err(|e| texts::launch_failed(&e.to_string()))
    })
    .await?
}

#[tauri::command]
pub fn get_settings() -> Settings {
    Settings::load(&default_path())
}

fn update_settings(f: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
    let path = default_path();
    let mut s = Settings::load(&path);
    f(&mut s);
    s.save(&path).map_err(|e| texts::settings_save_failed(&e.to_string()))?;
    Ok(s)
}

#[tauri::command]
pub fn add_project_folder(path: String) -> Result<Settings, String> {
    update_settings(|s| {
        let p = PathBuf::from(path);
        let key = easyue_core::model::normalize_path(&p);
        if !s.project_folders.iter().any(|f| easyue_core::model::normalize_path(f) == key) {
            s.project_folders.push(p);
        }
    })
}

#[tauri::command]
pub fn remove_project_folder(path: String) -> Result<Settings, String> {
    let key = easyue_core::model::normalize_path(Path::new(&path));
    update_settings(|s| s.project_folders.retain(|f| easyue_core::model::normalize_path(f) != key))
}

#[tauri::command]
pub fn get_autostart(app: tauri::AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// UI and message language ("en" or "da"); the UI reloads itself after this.
#[tauri::command]
pub fn set_language(language: String) -> Result<Settings, String> {
    let lang = if language == "da" { "da" } else { "en" };
    let s = update_settings(|s| s.language = lang.into())?;
    texts::set_danish(s.is_danish());
    Ok(s)
}

#[tauri::command]
pub fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    let r = if enabled { al.enable() } else { al.disable() };
    r.map_err(|e| texts::autostart_failed(&e.to_string()))?;
    update_settings(|s| s.autostart = Some(enabled))?;
    Ok(al.is_enabled().unwrap_or(enabled))
}

/// The whole Fab library from the last check, one row per product (F6).
#[tauri::command]
pub async fn list_library(app: tauri::AppHandle) -> Vec<easyue_core::library_view::LibItem> {
    easyue_core::library_view::library_view(&crate::checker::last_library(&app).await)
}
