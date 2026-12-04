//! "Tilføj til projekt" (F5): downloads an asset pack and copies its
//! `Content` files into a project the user picked. Uses the same job slot and
//! `install-state` event as the plugin and engine jobs. Never touches G:\FAB.

use crate::auth::AuthState;
use crate::commands::engines_now;
use crate::installer::{major_minor, map_download, set_job, BusyGuard, InstallJobView, InstallState};
use crate::{checker, procs, texts, token_store};
use easyue_core::install_paths::PackageKind;
use easyue_core::paths::EpicPaths;
use easyue_core::project_add::{
    commit_add, default_adds_path, fits, is_protected, pack_version_label, pick_version, plan_add, recover_adds, AddError,
    ProjectAddRecord, ProjectAdds,
};
use easyue_core::projects::{list_projects as core_list, read_engine_association, resolve_engine};
use easyue_core::settings::{default_path, Settings};
use easyue_epic::download::{self, DownloadError, Progress};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTarget {
    pub name: String,
    pub uproject_path: String,
    pub engine_version: Option<String>,
    /// The pack has a version for exactly this engine.
    pub fits: bool,
    /// The engine version the chosen pack version was made for, e.g. "5.4".
    pub pack_version: Option<String>,
    pub already_added: bool,
}

/// Fitting projects first, then by name.
fn sort_targets(v: &mut [AddTarget]) {
    v.sort_by(|a, b| b.fits.cmp(&a.fits).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

/// An editor from the project's engine blocks; with an unknown engine any editor does.
fn editor_blocks(exes: &[PathBuf], engine: Option<&Path>) -> bool {
    match engine {
        Some(e) => procs::editor_running_under(exes, e),
        None => exes.iter().any(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            n == "unrealeditor.exe" || n == "unrealeditor-cmd.exe"
        }),
    }
}

/// The drive and byte count that are short, if any. The pack is downloaded on
/// the staging drive and copied to the project drive; one drive may be both.
fn space_shortfall(need: u64, staging: (&str, Option<u64>), project: (&str, Option<u64>)) -> Option<(String, u64)> {
    if staging.0.eq_ignore_ascii_case(project.0) {
        let both = need.saturating_mul(2);
        return match staging.1 {
            Some(free) if free < both => Some((staging.0.to_string(), both)),
            _ => None,
        };
    }
    [staging, project].into_iter().find_map(|(drive, free)| match free {
        Some(f) if f < need => Some((drive.to_string(), need)),
        _ => None,
    })
}

fn drive_of(p: &Path) -> String {
    p.to_string_lossy().chars().take(2).collect::<String>().to_ascii_uppercase()
}

fn staging_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("EasyUE").join("staging")
}

/// At start-up: finish cleaning a crashed add and drop leftover downloads.
pub fn recover() {
    let n = recover_adds(&default_adds_path());
    if n > 0 {
        eprintln!("EasyUE: {n} afbrudt(e) projekt-tilføjelse(r) ryddet op");
    }
    let _ = std::fs::remove_dir_all(staging_root());
}

/// (engine path, "5.8") for a project, if its engine is installed.
fn project_engine(uproject: &Path) -> (Option<PathBuf>, Option<String>) {
    let engines = engines_now();
    match resolve_engine(&read_engine_association(uproject), &engines) {
        Some(e) => (Some(e.path.clone()), Some(major_minor(&e.version))),
        None => (None, None),
    }
}

#[tauri::command]
pub async fn list_add_targets(app: AppHandle, asset_id: String) -> Result<Vec<AddTarget>, String> {
    let lib = checker::last_library(&app).await;
    let asset = lib.into_iter().find(|a| a.asset_id.eq_ignore_ascii_case(&asset_id)).ok_or_else(|| texts::PROJECT_ADD_NOT_OWNED.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let settings = Settings::load(&default_path());
        let adds = ProjectAdds::load(&default_adds_path());
        let engines = engines_now();
        let mut out: Vec<AddTarget> = core_list(&EpicPaths::system().ue_local_app_data, &settings.project_folders)
            .into_iter()
            .filter(|p| !is_protected(&p.uproject_path))
            .map(|p| {
                let mm = resolve_engine(&p.engine_association, &engines).map(|e| major_minor(&e.version));
                let chosen = pick_version(&asset.versions, mm.as_deref());
                let dir = p.uproject_path.parent().map(Path::to_path_buf).unwrap_or_default();
                AddTarget {
                    name: p.name.clone(),
                    uproject_path: p.uproject_path.to_string_lossy().into_owned(),
                    fits: match (&mm, chosen) {
                        (Some(m), Some(v)) => fits(v, m),
                        _ => false,
                    },
                    pack_version: chosen.and_then(|v| pack_version_label(v, mm.as_deref())),
                    engine_version: mm,
                    already_added: adds.has(&dir, &asset.asset_id),
                }
            })
            .collect();
        sort_targets(&mut out);
        out
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_to_project(app: AppHandle, asset_id: String, uproject_path: String) -> Result<(), String> {
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY.into());
    }
    let _guard = BusyGuard(&st);
    let cancel = Arc::new(AtomicBool::new(false));
    *st.cancel.lock().unwrap() = Some(cancel.clone());
    let staging = staging_root().join(format!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let mut title = String::new();
    let result = job(&app, &asset_id, Path::new(&uproject_path), &staging, cancel, &mut title).await;
    let _ = std::fs::remove_dir_all(&staging);
    match &result {
        Ok(build) => set_job(&app, InstallJobView::Done { title: title.clone(), build_version: build.clone() }),
        Err(message) => set_job(&app, InstallJobView::Failed { title: title.clone(), message: message.clone() }),
    }
    result.map(|_| ())
}

fn running(project_dir: &Path, asset_id: &str, title: &str, done: u64, total: u64, phase: &str) -> InstallJobView {
    InstallJobView::Running {
        engine_path: project_dir.to_string_lossy().into_owned(),
        folder: asset_id.to_string(),
        title: title.to_string(),
        done_bytes: done,
        total_bytes: total,
        job: "project".into(),
        phase: phase.into(),
    }
}

/// Returns the added build version.
async fn job(app: &AppHandle, asset_id: &str, uproject: &Path, staging: &Path, cancel: Arc<AtomicBool>, title_out: &mut String) -> Result<String, String> {
    let project_dir = uproject.parent().map(Path::to_path_buf).ok_or_else(|| texts::PROJECT_ADD_NO_PROJECT.to_string())?;
    let name = uproject.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if is_protected(uproject) {
        return Err(texts::PROJECT_ADD_PROTECTED.into());
    }
    if !uproject.is_file() {
        return Err(texts::PROJECT_ADD_NO_PROJECT.into());
    }
    if ProjectAdds::load(&default_adds_path()).has(&project_dir, asset_id) {
        return Err(texts::PROJECT_ADD_ALREADY.into());
    }
    let (engine, mm) = project_engine(uproject);
    let check_editor = || {
        if editor_blocks(&procs::running_exe_paths(), engine.as_deref()) {
            Err(texts::project_add_editor(&name))
        } else {
            Ok(())
        }
    };
    check_editor()?;

    let lib = checker::last_library(app).await;
    let asset = lib.into_iter().find(|a| a.asset_id.eq_ignore_ascii_case(asset_id)).ok_or_else(|| texts::PROJECT_ADD_NOT_OWNED.to_string())?;
    *title_out = asset.title.clone();
    let title = asset.title.clone();
    let version = pick_version(&asset.versions, mm.as_deref()).ok_or_else(|| texts::PROJECT_ADD_NO_VERSION.to_string())?.clone();
    set_job(app, running(&project_dir, asset_id, &title, 0, 0, "download"));

    let prepared = {
        let auth = app.state::<AuthState>();
        let mut guard = auth.session.lock().await;
        let session = guard.as_mut().ok_or_else(|| texts::INSTALL_NOT_LOGGED_IN.to_string())?;
        easyue_epic::refresh(session).await.map_err(|e| map_download(&DownloadError::Epic(e), &project_dir))?;
        let _ = token_store::save(&session.saved_json());
        download::prepare(session, &version.artifact_id, &asset.namespace, &asset.asset_id).await.map_err(|e| match e {
            DownloadError::BadPath(_) => texts::PROJECT_ADD_NOT_PACK.to_string(),
            e => map_download(&e, &project_dir),
        })?
    };
    if prepared.kind != PackageKind::AssetPack {
        return Err(texts::PROJECT_ADD_NOT_PACK.into());
    }
    let need = (prepared.total_bytes as u64).saturating_mul(11) / 10;
    let root = staging_root();
    let staging_drive = drive_of(&root);
    let project_drive = drive_of(&project_dir);
    if let Some((drive, bytes)) = space_shortfall(
        need,
        (&staging_drive, procs::free_bytes(root.ancestors().find(|a| a.exists()).unwrap_or(&root))),
        (&project_drive, procs::free_bytes(&project_dir)),
    ) {
        return Err(texts::install_no_space(&drive, bytes / 1_000_000 + 1));
    }

    let last_emit = Mutex::new(Instant::now() - Duration::from_secs(1));
    let (app2, pd, t2, aid) = (app.clone(), project_dir.clone(), title.clone(), asset_id.to_string());
    download::download_to(&prepared, staging, cancel, move |p: Progress| {
        let mut last = last_emit.lock().unwrap();
        if last.elapsed() >= Duration::from_millis(250) || p.done_bytes >= p.total_bytes {
            *last = Instant::now();
            set_job(&app2, running(&pd, &aid, &t2, p.done_bytes, p.total_bytes, "download"));
        }
    })
    .await
    .map_err(|e| map_download(&e, &project_dir))?;

    // The editor may have been started during the download.
    check_editor()?;
    set_job(app, running(&project_dir, asset_id, &title, 0, 0, "copy"));
    let rels: Vec<PathBuf> = prepared.layout.files.iter().map(|f| f.rel.clone()).collect();
    let record = ProjectAddRecord {
        project: project_dir.clone(),
        asset_id: asset.asset_id.clone(),
        title: title.clone(),
        build_version: prepared.build_version.clone(),
        state: String::new(),
        files: vec![],
        added_at: chrono::Utc::now().to_rfc3339(),
    };
    let (st, pd) = (staging.to_path_buf(), project_dir.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let plan = plan_add(&st, &rels, &pd)?;
        commit_add(&st, &pd, &plan, record, &default_adds_path())
    })
    .await
    .map_err(|e| texts::install_failed(&e.to_string()))?
    .map_err(|e| match e {
        AddError::Conflict(_) => texts::PROJECT_ADD_CONFLICT.to_string(),
        AddError::AlreadyAdded => texts::PROJECT_ADD_ALREADY.to_string(),
        AddError::Protected => texts::PROJECT_ADD_PROTECTED.to_string(),
        AddError::Io(e) => texts::install_failed(&e.to_string()),
    })?;
    Ok(prepared.build_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(name: &str, fits: bool) -> AddTarget {
        AddTarget { name: name.into(), uproject_path: String::new(), engine_version: None, fits, pack_version: None, already_added: false }
    }

    #[test]
    fn sort_targets_fitting_first_then_name() {
        let mut v = vec![t("b", false), t("C", true), t("a", false), t("A2", true)];
        sort_targets(&mut v);
        let names: Vec<&str> = v.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["A2", "C", "a", "b"]);
    }

    #[test]
    fn space_shortfall_checks_both_drives() {
        // Download on C:, copy to F:: each drive needs the pack once.
        assert_eq!(space_shortfall(100, ("C:", Some(50)), ("F:", Some(500))), Some(("C:".into(), 100)));
        assert_eq!(space_shortfall(100, ("C:", Some(500)), ("F:", Some(50))), Some(("F:".into(), 100)));
        assert_eq!(space_shortfall(100, ("C:", Some(500)), ("F:", Some(500))), None);
        // Same drive: download and copy both land there.
        assert_eq!(space_shortfall(100, ("C:", Some(150)), ("c:", Some(150))), Some(("C:".into(), 200)));
        assert_eq!(space_shortfall(100, ("C:", Some(250)), ("C:", Some(250))), None);
        // Unknown free space is not a stop.
        assert_eq!(space_shortfall(100, ("C:", None), ("F:", None)), None);
    }

    #[test]
    fn editor_blocks_rules() {
        let exes = vec![PathBuf::from(r"C:\UE_5.8\Engine\Binaries\Win64\UnrealEditor.exe")];
        assert!(editor_blocks(&exes, None));
        assert!(editor_blocks(&exes, Some(Path::new(r"C:\UE_5.8"))));
        assert!(!editor_blocks(&exes, Some(Path::new(r"C:\UE_5.7"))));
        assert!(!editor_blocks(&[PathBuf::from("notepad.exe")], None));
    }
}
