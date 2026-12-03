//! Brings Epic Launcher's records in step with plugins EasyUE installed:
//! first saved pending records (no network), then entries Epic still lists
//! with an older build (needs a manifest from Epic). Skips quietly when Epic
//! Launcher runs, another job runs, or nobody is logged in; tries again after
//! the next check.

use crate::auth::AuthState;
use crate::commands::engines_now;
use crate::installer::{BusyGuard, InstallState};
use crate::{procs, token_store};
use easyue_core::engines::read_launcher_installed;
use easyue_core::installed::{self, InstalledList};
use easyue_core::model::EngineSource;
use easyue_core::paths::EpicPaths;
use easyue_core::plugin_epic::{self, PluginRecord};
use easyue_epic::download;
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicSyncView {
    pub pending: usize,
    pub waiting_for_epic_close: bool,
}

static STATUS: Mutex<EpicSyncView> = Mutex::new(EpicSyncView { pending: 0, waiting_for_epic_close: false });

#[tauri::command]
pub fn epic_sync_status() -> EpicSyncView {
    *STATUS.lock().unwrap()
}

fn set_status(v: EpicSyncView) {
    *STATUS.lock().unwrap() = v;
}

/// Plugins EasyUE installed whose Epic records are still behind.
fn behind(paths: &EpicPaths) -> Vec<easyue_core::installed::InstalledEntry> {
    let own = InstalledList::load(&installed::default_path());
    plugin_epic::plugins_needing_sync(&own, &read_launcher_installed(&paths.launcher_installed))
}

pub async fn sync_pending(app: &AppHandle) {
    // An engine swap cut off by a crash, or a commit deferred while Epic ran.
    if crate::engines_job::engines_need_recovery() && !procs::epic_launcher_running(&procs::running_exe_paths()) {
        let st = app.state::<InstallState>();
        if !st.busy.swap(true, Ordering::SeqCst) {
            let _guard = BusyGuard(&st);
            crate::engines_job::recover_all_engines();
        }
    }
    let paths = EpicPaths::system();
    let engines: Vec<_> = engines_now().into_iter().filter(|e| e.source == EngineSource::Launcher).map(|e| e.path).collect();
    let pending: usize = engines.iter().map(|e| plugin_epic::pending_folders(e).len()).sum::<usize>() + behind(&paths).len();
    if pending == 0 {
        set_status(EpicSyncView::default());
        return;
    }
    if procs::epic_launcher_running(&procs::running_exe_paths()) {
        set_status(EpicSyncView { pending, waiting_for_epic_close: true });
        return;
    }
    // One writer of Epic's files at a time: take the job lock or skip.
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        set_status(EpicSyncView { pending, waiting_for_epic_close: false });
        return;
    }
    let _guard = BusyGuard(&st);

    // 1. Saved records, no network.
    for engine in &engines {
        for folder in plugin_epic::pending_folders(engine) {
            if let Err(e) = plugin_epic::apply_pending_records(&paths, engine, &folder) {
                eprintln!("EasyUE: Epic-sync af {folder} fejlede: {e}");
            }
        }
    }

    // 2. Older plugins (installed before F4): fetch the manifest, only when
    //    Epic's newest build is exactly the one on disk.
    let todo = behind(&paths);
    if !todo.is_empty() {
        let auth = app.state::<AuthState>();
        let mut guard = auth.session.lock().await;
        if let Some(session) = guard.as_mut() {
            if easyue_epic::refresh(session).await.is_ok() {
                let _ = token_store::save(&session.saved_json());
                for e in &todo {
                    let Ok(p) = download::prepare(session, &e.artifact_id, &e.namespace, &e.asset_id).await else { continue };
                    if p.build_version != e.build_version {
                        continue;
                    }
                    let r = PluginRecord {
                        folder: e.folder.clone(),
                        title: e.title.clone(),
                        namespace: e.namespace.clone(),
                        asset_id: e.asset_id.clone(),
                        artifact_id: e.artifact_id.clone(),
                        build_version: e.build_version.clone(),
                        install_size: p.total_bytes as u64,
                    };
                    if let Err(err) = plugin_epic::write_plugin_records(&paths, &e.engine_path, &r, &p.manifest_raw) {
                        eprintln!("EasyUE: Epic-sync af {} fejlede: {err}", e.folder);
                    }
                }
            }
        }
    }

    let left: usize = engines.iter().map(|e| plugin_epic::pending_folders(e).len()).sum::<usize>() + behind(&paths).len();
    set_status(EpicSyncView { pending: left, waiting_for_epic_close: false });
}
