//! Plugin install, update and undo (F3). One job at a time; progress goes
//! out as the `install-state` event. Writes only to the engine's plugin
//! folder, `<engine>\.easyue` and `%APPDATA%\EasyUE\installed.json`.

use crate::auth::AuthState;
use crate::commands::engines_now;
use crate::{checker, procs, texts, token_store};
use easyue_core::engines::read_launcher_installed;
use easyue_core::fab_updates::{changelist, install_candidates};
use easyue_core::install_paths::{PackageKind, PathError};
use easyue_core::installed::{self, effective_entries, plugin_dir, InstalledEntry, InstalledList};
use easyue_core::model::{normalize_path, Engine, EngineSource, InstallCandidate};
use easyue_core::paths::EpicPaths;
use easyue_core::plugin_epic::{self, PluginRecord};
use easyue_core::swap::{self, new_staging_dir, RealFs};
use easyue_epic::download::{self, DownloadError, Progress};
use easyue_epic::EpicError;
use serde::Serialize;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum InstallJobView {
    Idle,
    /// `job`: "plugin" or "engine". `phase`: "download", "swap", "finish" or "delete".
    Running { engine_path: String, folder: String, title: String, done_bytes: u64, total_bytes: u64, job: String, phase: String },
    Failed { title: String, message: String },
    Done { title: String, build_version: String },
}

pub struct InstallState {
    pub(crate) job: Mutex<InstallJobView>,
    pub(crate) busy: AtomicBool,
    pub(crate) cancel: Mutex<Option<Arc<AtomicBool>>>,
}

impl InstallState {
    pub fn new() -> Self {
        Self { job: Mutex::new(InstallJobView::Idle), busy: AtomicBool::new(false), cancel: Mutex::new(None) }
    }
}

pub(crate) struct BusyGuard<'a>(pub(crate) &'a InstallState);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        *self.0.cancel.lock().unwrap() = None;
        self.0.busy.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn set_job(app: &AppHandle, v: InstallJobView) {
    *app.state::<InstallState>().job.lock().unwrap() = v.clone();
    let _ = app.emit("install-state", &v);
}

/// IO error to Danish text. A failed rename on Windows (sharing violation or
/// access denied) almost always means a file in the plugin is in use.
pub fn map_io(e: &io::Error, engine: &Path, renaming: bool) -> String {
    match e.raw_os_error() {
        Some(32) | Some(33) => return texts::INSTALL_LOCKED().into(),
        Some(5) if renaming => return texts::INSTALL_LOCKED().into(),
        _ => {}
    }
    if e.kind() == io::ErrorKind::PermissionDenied {
        return texts::install_no_write(&engine.display().to_string());
    }
    texts::install_failed(&e.to_string())
}

pub(crate) fn map_download(e: &DownloadError, engine: &Path) -> String {
    match e {
        DownloadError::Epic(EpicError::LoginFailed) => texts::INSTALL_NOT_LOGGED_IN().into(),
        DownloadError::Epic(_) | DownloadError::Network(_) => texts::INSTALL_NETWORK().into(),
        DownloadError::BadPath(PathError::NotInstallable) => texts::INSTALL_NOT_PLUGIN().into(),
        DownloadError::BadPath(_) => texts::INSTALL_BAD_PATH().into(),
        DownloadError::HashMismatch(_) => texts::INSTALL_HASH_BAD().into(),
        DownloadError::Cancelled => texts::INSTALL_CANCELLED().into(),
        DownloadError::DiskFull => texts::DISK_FULL().into(),
        DownloadError::Io(io) => map_io(io, engine, false),
    }
}

/// "5.8.4" or "5.8.0-123+++…" -> "5.8"
pub(crate) fn major_minor(v: &str) -> String {
    let v = v.split('-').next().unwrap_or("");
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// The Epic (launcher) engine at `path`, or a Danish error.
pub(crate) fn epic_engine(path: &str) -> Result<Engine, String> {
    let want = normalize_path(Path::new(path));
    engines_now()
        .into_iter()
        .find(|e| normalize_path(&e.path) == want && e.source == EngineSource::Launcher)
        .ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())
}

/// Epic Launcher rewrites its own files while running (spec 5.1).
pub(crate) fn check_epic_closed() -> Result<(), String> {
    if procs::epic_launcher_running(&procs::running_exe_paths()) {
        return Err(texts::EPIC_RUNNING().into());
    }
    Ok(())
}

pub(crate) fn check_editor_closed(engine: &Engine) -> Result<(), String> {
    if procs::editor_running_under(&procs::running_exe_paths(), &engine.path) {
        return Err(texts::install_editor_running(&major_minor(&engine.version)));
    }
    Ok(())
}

struct Target {
    artifact_id: String,
    asset_id: String,
    namespace: String,
    title: String,
    /// The build that is installed now (None = fresh install).
    previous_build: Option<String>,
    is_update: bool,
}

async fn run_job(app: &AppHandle, engine_path: &str, target: Target) -> Result<(), String> {
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY().into());
    }
    let _guard = BusyGuard(&st);
    let cancel = Arc::new(AtomicBool::new(false));
    *st.cancel.lock().unwrap() = Some(cancel.clone());

    let result = job(app, engine_path, &target, cancel).await;
    match &result {
        Ok(build) => {
            set_job(app, InstallJobView::Done { title: target.title.clone(), build_version: build.clone() });
            let app2 = app.clone();
            tauri::async_runtime::spawn(async move { checker::run_check(&app2).await });
        }
        Err(message) => set_job(app, InstallJobView::Failed { title: target.title.clone(), message: message.clone() }),
    }
    result.map(|_| ())
}

/// Returns the installed build version.
async fn job(app: &AppHandle, engine_path: &str, t: &Target, cancel: Arc<AtomicBool>) -> Result<String, String> {
    let engine = epic_engine(engine_path)?;
    check_editor_closed(&engine)?;
    check_epic_closed()?;
    set_job(
        app,
        InstallJobView::Running {
            engine_path: engine_path.into(),
            folder: t.artifact_id.clone(),
            title: t.title.clone(),
            done_bytes: 0,
            total_bytes: 0,
            job: "plugin".into(),
            phase: "download".into(),
        },
    );

    // Manifest under the session lock; the chunk download runs without it.
    let prepared = {
        let auth = app.state::<AuthState>();
        let mut guard = auth.session.lock().await;
        let session = guard.as_mut().ok_or_else(|| texts::INSTALL_NOT_LOGGED_IN().to_string())?;
        easyue_epic::refresh(session).await.map_err(|e| map_download(&DownloadError::Epic(e), &engine.path))?;
        let _ = token_store::save(&session.saved_json());
        download::prepare(session, &t.artifact_id, &t.namespace, &t.asset_id).await.map_err(|e| map_download(&e, &engine.path))?
    };

    if prepared.kind != PackageKind::Plugin {
        return Err(texts::INSTALL_NOT_PLUGIN().into());
    }
    let folder = prepared.layout.folder.clone();
    if t.is_update && !folder.eq_ignore_ascii_case(&t.artifact_id) {
        return Err(texts::INSTALL_FOLDER_MISMATCH().into());
    }
    fresh_target_free(t.is_update, plugin_dir(&engine.path, &folder).exists())?;
    let (build_mm, engine_mm) = (major_minor(&prepared.build_version), major_minor(&engine.version));
    if build_mm != engine_mm {
        return Err(texts::install_wrong_engine(&build_mm, &engine_mm));
    }
    let need = (prepared.total_bytes as u64).saturating_mul(11) / 10;
    if let Some(free) = procs::free_bytes(&engine.path) {
        if free < need {
            let drive: String = engine.path.to_string_lossy().chars().take(2).collect();
            return Err(texts::install_no_space(&drive, need / 1_000_000 + 1));
        }
    }

    let staging = new_staging_dir(&engine.path, &folder);
    let last_emit = Mutex::new(Instant::now() - Duration::from_secs(1));
    let (app2, ep, title, fold) = (app.clone(), engine_path.to_string(), t.title.clone(), folder.clone());
    download::download_to(&prepared, &staging, cancel, move |p: Progress| {
        let mut last = last_emit.lock().unwrap();
        if last.elapsed() >= Duration::from_millis(250) || p.done_bytes >= p.total_bytes {
            *last = Instant::now();
            set_job(
                &app2,
                InstallJobView::Running {
                    engine_path: ep.clone(),
                    folder: fold.clone(),
                    title: title.clone(),
                    done_bytes: p.done_bytes,
                    total_bytes: p.total_bytes,
                    job: "plugin".into(),
                    phase: "download".into(),
                },
            );
        }
    })
    .await
    .map_err(|e| map_download(&e, &engine.path))?;

    // The editor may have been started during the download.
    if let Err(e) = check_editor_closed(&engine) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }

    let entry = InstalledEntry {
        engine_path: engine.path.clone(),
        folder: folder.clone(),
        artifact_id: t.artifact_id.clone(),
        asset_id: t.asset_id.clone(),
        namespace: t.namespace.clone(),
        title: t.title.clone(),
        build_version: prepared.build_version.clone(),
        previous_build_version: t.previous_build.clone(),
        installed_at: chrono::Utc::now().to_rfc3339(),
        has_backup: true,
    };
    // Epic's records: what is there now (for undo) and what it should get
    // (written after the swap, or by epic_sync after a crash).
    let paths = EpicPaths::system();
    let record = PluginRecord {
        folder: folder.clone(),
        title: t.title.clone(),
        namespace: t.namespace.clone(),
        asset_id: t.asset_id.clone(),
        artifact_id: t.artifact_id.clone(),
        build_version: prepared.build_version.clone(),
        install_size: prepared.total_bytes as u64,
    };
    let epic_saved = plugin_epic::save_plugin_epic_state(&paths, &engine.path, &folder)
        .inspect_err(|e| eprintln!("EasyUE: Epic status for {folder} could not be saved: {e}"))
        .is_ok();
    if epic_saved {
        plugin_epic::save_pending_records(&engine.path, &record, &prepared.manifest_raw).map_err(|e| map_io(&e, &engine.path, false))?;
    }

    let engine_root = engine.path.clone();
    let committed = tauri::async_runtime::spawn_blocking(move || {
        let list_path = installed::default_path();
        let mut list = InstalledList::load(&list_path);
        let r = swap::commit_install(&RealFs, &engine_root, &staging, entry, &mut list, &list_path);
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        r
    })
    .await
    .map_err(|e| texts::install_failed(&e.to_string()))?;
    if let Err(e) = committed {
        plugin_epic::clear_pending(&engine.path, &folder);
        return Err(map_io(e.io(), &engine.path, true));
    }
    if epic_saved && check_epic_closed().is_ok() {
        if let Err(e) = plugin_epic::apply_pending_records(&paths, &engine.path, &folder) {
            eprintln!("EasyUE: Epic opdateres senere for {folder}: {e}");
        }
    }
    Ok(prepared.build_version)
}

/// False when the installed build is already the update's build (a stale click).
fn update_still_needed(latest_cl: u64, installed: Option<&str>) -> bool {
    latest_cl > installed.and_then(changelist).unwrap_or(0)
}

/// A fresh install never replaces an existing folder (its undo would delete it).
fn fresh_target_free(is_update: bool, exists: bool) -> Result<(), String> {
    if !is_update && exists {
        return Err(texts::INSTALL_FOLDER_EXISTS().into());
    }
    Ok(())
}

/// The installed build for (engine, artifact) from LauncherInstalled + own list.
fn installed_build(engine: &Path, artifact_id: &str) -> Option<String> {
    let launcher = read_launcher_installed(&EpicPaths::system().launcher_installed);
    let own = InstalledList::load(&installed::default_path());
    let want = normalize_path(engine);
    effective_entries(&launcher, &own, |p| p.is_dir())
        .into_iter()
        .find(|e| normalize_path(&e.install_location) == want && e.artifact_id.eq_ignore_ascii_case(artifact_id))
        .map(|e| e.app_version)
}

#[tauri::command]
pub async fn update_plugin(app: AppHandle, engine_path: String, artifact_id: String) -> Result<(), String> {
    let want = normalize_path(Path::new(&engine_path));
    let u = checker::last_plugin_updates(&app)
        .await
        .into_iter()
        .find(|u| normalize_path(&u.engine_path) == want && u.artifact_id.eq_ignore_ascii_case(&artifact_id))
        .ok_or_else(|| texts::INSTALL_NOT_FOUND().to_string())?;
    if !u.installable {
        return Err(texts::INSTALL_NOT_INSTALLABLE().into());
    }
    let previous_build = installed_build(Path::new(&engine_path), &artifact_id);
    if !update_still_needed(u.latest_cl, previous_build.as_deref()) {
        return Err(texts::INSTALL_ALREADY_CURRENT().into());
    }
    let target = Target {
        artifact_id: u.artifact_id,
        asset_id: u.asset_id,
        namespace: u.namespace,
        title: u.title,
        previous_build,
        is_update: true,
    };
    run_job(&app, &engine_path, target).await
}

#[tauri::command]
pub async fn install_plugin(app: AppHandle, engine_path: String, asset_id: String, namespace: String, artifact_id: String) -> Result<(), String> {
    let title = checker::last_library(&app)
        .await
        .into_iter()
        .find(|a| a.asset_id == asset_id)
        .map(|a| a.title)
        .ok_or_else(|| texts::INSTALL_NOT_FOUND().to_string())?;
    let previous_build = installed_build(Path::new(&engine_path), &artifact_id);
    let target = Target { artifact_id, asset_id, namespace, title, previous_build, is_update: false };
    run_job(&app, &engine_path, target).await
}

#[tauri::command]
pub async fn undo_plugin(app: AppHandle, engine_path: String, folder: String) -> Result<(), String> {
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY().into());
    }
    let _guard = BusyGuard(&st);
    let engine = epic_engine(&engine_path)?;
    check_editor_closed(&engine)?;
    check_epic_closed()?;
    let root = engine.path.clone();
    let folder2 = folder.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let list_path = installed::default_path();
        let mut list = InstalledList::load(&list_path);
        if !list.get(&root, &folder).is_some_and(|e| e.has_backup) {
            return Err(None);
        }
        swap::undo(&RealFs, &root, &folder, &mut list, &list_path).map_err(Some)
    })
    .await
    .map_err(|e| texts::install_failed(&e.to_string()))?;
    match r {
        Ok(()) => {}
        Err(None) => return Err(texts::UNDO_NOTHING().into()),
        Err(Some(e)) => return Err(map_io(e.io(), &engine.path, true)),
    }
    // Epic's records go back to what they were before the install.
    plugin_epic::clear_pending(&engine.path, &folder2);
    if plugin_epic::epic_prev_dir(&engine.path, &folder2).join("state.json").is_file() {
        if let Err(e) = plugin_epic::restore_plugin_epic_state(&EpicPaths::system(), &engine.path, &folder2) {
            eprintln!("EasyUE: Epic records for {folder2} could not be rolled back: {e}");
        }
    }
    set_job(&app, InstallJobView::Idle);
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move { checker::run_check(&app2).await });
    Ok(())
}

#[tauri::command]
pub fn cancel_install(state: State<'_, InstallState>) {
    if let Some(c) = state.cancel.lock().unwrap().as_ref() {
        c.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
pub fn get_install_state(state: State<'_, InstallState>) -> InstallJobView {
    state.job.lock().unwrap().clone()
}

#[tauri::command]
pub async fn list_install_candidates(app: AppHandle, engine_path: String) -> Result<Vec<InstallCandidate>, String> {
    let engine = epic_engine(&engine_path)?;
    let library = checker::last_library(&app).await;
    let folders: Vec<String> = std::fs::read_dir(engine.path.join("Engine").join("Plugins").join("Marketplace"))
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    Ok(install_candidates(&library, &major_minor(&engine.version), &folders))
}

/// A row in "Installed by EasyUE": the entry plus the size of its old copy.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledRow {
    #[serde(flatten)]
    pub entry: InstalledEntry,
    pub backup_bytes: u64,
}

#[tauri::command]
pub async fn list_easyue_installed() -> Result<Vec<InstalledRow>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        InstalledList::load(&installed::default_path())
            .entries
            .into_iter()
            .filter(|e| e.has_backup && plugin_dir(&e.engine_path, &e.folder).is_dir())
            .map(|e| InstalledRow { backup_bytes: swap::backup_bytes(&e.engine_path, &e.folder), entry: e })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// "Keep": the update works, delete the old copy (no more Undo). None = every plugin.
/// Returns the bytes freed.
#[tauri::command]
pub async fn keep_plugins(app: AppHandle, engine_path: Option<String>, folder: Option<String>) -> Result<u64, String> {
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY().into());
    }
    let _guard = BusyGuard(&st);
    tauri::async_runtime::spawn_blocking(move || {
        let list_path = installed::default_path();
        let mut list = InstalledList::load(&list_path);
        let targets: Vec<(PathBuf, String)> = list
            .entries
            .iter()
            .filter(|e| e.has_backup)
            .filter(|e| engine_path.as_deref().is_none_or(|p| normalize_path(&e.engine_path) == normalize_path(Path::new(p))))
            .filter(|e| folder.as_deref().is_none_or(|f| e.folder == f))
            .map(|e| (e.engine_path.clone(), e.folder.clone()))
            .collect();
        let mut freed = 0;
        for (engine, f) in targets {
            freed += swap::keep_current(&engine, &f, &mut list, &list_path).map_err(|e| texts::install_failed(&e.to_string()))?;
        }
        Ok(freed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Finishes or rolls back swaps cut off by a crash, for every Epic engine.
pub fn recover_all() {
    let list_path = installed::default_path();
    let mut list = InstalledList::load(&list_path);
    let engines: Vec<PathBuf> = engines_now().into_iter().filter(|e| e.source == EngineSource::Launcher).map(|e| e.path).collect();
    for engine in engines {
        for act in swap::recover(&engine, &mut list, &list_path) {
            eprintln!("EasyUE genopretning ({}): {act}", engine.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_map_to_texts() {
        let e = Path::new(r"F:\UE_5.8");
        assert_eq!(map_io(&io::Error::from_raw_os_error(32), e, false), texts::INSTALL_LOCKED());
        assert_eq!(map_io(&io::Error::from_raw_os_error(5), e, true), texts::INSTALL_LOCKED());
        assert_eq!(map_io(&io::Error::from_raw_os_error(5), e, false), texts::install_no_write(r"F:\UE_5.8"));
        assert_eq!(map_io(&io::Error::from(io::ErrorKind::PermissionDenied), e, false), texts::install_no_write(r"F:\UE_5.8"));
        assert!(map_io(&io::Error::other("x"), e, false).starts_with("The installation failed"));
    }

    #[test]
    fn download_errors_never_leak_urls() {
        let e = Path::new(r"F:\UE_5.8");
        assert_eq!(map_download(&DownloadError::Network("cdn.example did not respond".into()), e), texts::INSTALL_NETWORK());
        assert_eq!(map_download(&DownloadError::HashMismatch("a.dll".into()), e), texts::INSTALL_HASH_BAD());
        assert_eq!(map_download(&DownloadError::Epic(EpicError::LoginFailed), e), texts::INSTALL_NOT_LOGGED_IN());
        assert_eq!(map_download(&DownloadError::Cancelled, e), texts::INSTALL_CANCELLED());
    }

    #[test]
    fn stale_update_click_is_refused() {
        // Review I4: the panel may still show an update that is installed now.
        assert!(update_still_needed(61091793, Some("5.8.0-55836734+++UE5")));
        assert!(!update_still_needed(61091793, Some("5.8.0-61091793+++UE5")));
        assert!(update_still_needed(5, None));
    }

    #[test]
    fn fresh_install_never_overwrites_a_folder() {
        // Review I5.
        assert!(fresh_target_free(false, false).is_ok());
        assert_eq!(fresh_target_free(false, true).unwrap_err(), texts::INSTALL_FOLDER_EXISTS());
        assert!(fresh_target_free(true, true).is_ok());
    }

    #[test]
    fn major_minor_handles_versions_and_builds() {
        assert_eq!(major_minor("5.8.4"), "5.8");
        assert_eq!(major_minor("5.8.0-61091793+++UE5+Dev-Marketplace-Windows"), "5.8");
        assert_eq!(major_minor("5.10.1"), "5.10");
    }
}
