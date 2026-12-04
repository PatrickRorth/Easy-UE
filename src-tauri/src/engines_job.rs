//! Engine jobs (F4): update, resume, install, delete. Shares the one-job
//! lock and the `install-state` event with plugin jobs. Writes only inside
//! the engine (or a new empty folder), `%APPDATA%\EasyUE` and Epic's records.

use crate::auth::AuthState;
use crate::commands::engines_now;
use crate::installer::{check_editor_closed, check_epic_closed, epic_engine, map_download, set_job, BusyGuard, InstallJobView, InstallState};
use crate::{checker, procs, texts, token_store};
use easyue_core::engine_diff::{self, FileEntry};
use easyue_core::engine_swap::{self, bps_dir, new_manifest_path, EnginePlan};
use easyue_core::engines::read_launcher_installed;
use easyue_core::epic_records::{engine_item, list_items};
use easyue_core::manifest_tags::{chosen_tags, read_file_tags};
use easyue_core::model::{normalize_path, EngineSource};
use easyue_core::paths::EpicPaths;
use easyue_core::swap::RealFs;
use easyue_epic::download::{DownloadError, Progress};
use easyue_epic::engine_download::{self, EngineManifest};
use easyue_epic::EpicError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// 50 Mbit/s, used until a download has been measured.
const FALLBACK_BPS: f64 = 6_250_000.0;
static MEASURED_BPS: Mutex<Option<f64>> = Mutex::new(None);

pub fn eta_seconds(remaining_bytes: u64, measured_bps: Option<f64>) -> u64 {
    let rate = measured_bps.filter(|r| *r > 0.0).unwrap_or(FALLBACK_BPS);
    (remaining_bytes as f64 / rate).ceil() as u64
}

pub fn measured_bps() -> Option<f64> {
    *MEASURED_BPS.lock().unwrap()
}

/// Spec 5.4.1: what is downloaded plus what it replaces, plus 10 %.
pub fn space_need(download_bytes: u64, replace_bytes: u64) -> u64 {
    download_bytes.saturating_add(replace_bytes).saturating_mul(11) / 10
}

pub fn plan_still_valid(plan_build: &str, remote_build: &str) -> bool {
    plan_build == remote_build
}

pub fn map_engine_err(e: &DownloadError, engine: &Path) -> String {
    match e {
        DownloadError::DiskFull => texts::DISK_FULL().into(),
        DownloadError::Epic(EpicError::LoginFailed) => texts::INSTALL_NOT_LOGGED_IN().into(),
        DownloadError::Epic(_) | DownloadError::Network(_) => texts::EPIC_DOWN().into(),
        other => map_download(other, engine),
    }
}

// ---- EasyUE's own engine list: chosen parts and job state per folder ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegEntry {
    pub path: PathBuf,
    pub tags: Vec<String>,
    /// "installing", "installed", "deleting" or "" (an Epic engine whose parts were read).
    #[serde(default)]
    pub state: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct EngineRegistry {
    #[serde(default)]
    pub engines: BTreeMap<String, RegEntry>,
}

pub fn registry_path() -> PathBuf {
    easyue_core::installed::default_path().with_file_name("engine-parts.json")
}

impl EngineRegistry {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
    pub fn get(&self, p: &Path) -> Option<&RegEntry> {
        self.engines.get(&normalize_path(p))
    }
    pub fn set(&mut self, p: &Path, tags: Vec<String>, state: &str) {
        self.engines.insert(normalize_path(p), RegEntry { path: p.to_path_buf(), tags, state: state.into() });
    }
    pub fn set_state(&mut self, p: &Path, state: &str) {
        if let Some(e) = self.engines.get_mut(&normalize_path(p)) {
            e.state = state.into();
        }
    }
    pub fn remove(&mut self, p: &Path) {
        self.engines.remove(&normalize_path(p));
    }
}

/// After a finished install or update: a new engine (state "installing")
/// becomes EasyUE's ("installed"); an updated engine keeps its owner.
fn mark_finished(reg: &mut EngineRegistry, engine: &Path, tags: Vec<String>) {
    let state = match reg.get(engine).map(|e| e.state.as_str()) {
        Some("installing") | Some("installed") => "installed",
        _ => "",
    };
    reg.set(engine, tags, state);
}

fn registry_update(f: impl FnOnce(&mut EngineRegistry)) {
    let p = registry_path();
    let mut r = EngineRegistry::load(&p);
    f(&mut r);
    if let Err(e) = r.save(&p) {
        eprintln!("EasyUE: engine-parts.json could not be saved: {e}");
    }
}

// ---- shared job plumbing ----

pub(crate) fn engine_label(app_name: &str) -> String {
    app_name.replace("UE_", "UE ")
}

fn running(app: &AppHandle, engine: &Path, title: &str, phase: &str, done: u64, total: u64) {
    set_job(
        app,
        InstallJobView::Running {
            engine_path: engine.to_string_lossy().into(),
            folder: String::new(),
            title: title.into(),
            done_bytes: done,
            total_bytes: total,
            job: "engine".into(),
            phase: phase.into(),
        },
    );
}

/// Takes the one-job lock and reports the outcome as `install-state`.
async fn with_job<F>(app: &AppHandle, title: String, f: F) -> Result<(), String>
where
    F: AsyncFnOnce(Arc<AtomicBool>) -> Result<String, String>,
{
    let st = app.state::<InstallState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY().into());
    }
    let _guard = BusyGuard(&st);
    let cancel = Arc::new(AtomicBool::new(false));
    *st.cancel.lock().unwrap() = Some(cancel.clone());
    let r = f(cancel).await;
    match &r {
        Ok(build) => {
            set_job(app, InstallJobView::Done { title: title.clone(), build_version: build.clone() });
            let app2 = app.clone();
            tauri::async_runtime::spawn(async move { checker::run_check(&app2).await });
        }
        Err(m) => set_job(app, InstallJobView::Failed { title: title.clone(), message: m.clone() }),
    }
    r.map(|_| ())
}

/// Engine manifest from Epic, under the session lock.
async fn remote_manifest(app: &AppHandle, app_name: &str, engine: &Path) -> Result<EngineManifest, String> {
    let auth = app.state::<AuthState>();
    let mut guard = auth.session.lock().await;
    let session = guard.as_mut().ok_or_else(|| texts::INSTALL_NOT_LOGGED_IN().to_string())?;
    easyue_epic::refresh(session).await.map_err(|e| map_engine_err(&DownloadError::Epic(e), engine))?;
    let _ = token_store::save(&session.saved_json());
    engine_download::fetch_engine_manifest(session, app_name).await.map_err(|e| map_engine_err(&e, engine))
}

fn check_space(root: &Path, need: u64) -> Result<(), String> {
    let probe = root.ancestors().find(|a| a.exists()).unwrap_or(root);
    if let Some(free) = procs::free_bytes(probe) {
        if free < need {
            let drive: String = root.to_string_lossy().chars().take(2).collect();
            return Err(texts::install_no_space(&drive, need / 1_000_000_000 + 1));
        }
    }
    Ok(())
}

/// Download (resumable) → swap → commit, for an update or a new engine.
async fn run_engine(app: &AppHandle, m: &EngineManifest, plan: EnginePlan, title: &str, cancel: Arc<AtomicBool>) -> Result<String, String> {
    let root = plan.engine.clone();
    let bps = bps_dir(&root);
    let last = Mutex::new(Instant::now() - Duration::from_secs(1));
    let started = Instant::now();
    let first = Mutex::new(None::<u64>);
    let (app2, root2, title2) = (app.clone(), root.clone(), title.to_string());
    let progress = move |p: Progress| {
        first.lock().unwrap().get_or_insert(p.done_bytes);
        let mut l = last.lock().unwrap();
        if l.elapsed() >= Duration::from_millis(250) || p.done_bytes >= p.total_bytes {
            *l = Instant::now();
            running(&app2, &root2, &title2, "download", p.done_bytes, p.total_bytes);
            let base = first.lock().unwrap().unwrap_or(0);
            let secs = started.elapsed().as_secs_f64();
            if secs > 5.0 && p.done_bytes > base {
                *MEASURED_BPS.lock().unwrap() = Some((p.done_bytes - base) as f64 / secs);
            }
        }
    };
    if let Err(e) = engine_download::download_engine_files(m, &plan.changed, &bps, cancel, progress).await {
        // Cancel means "forget it" for an update or a parts change: nothing was swapped yet.
        if discard_on_cancel(&e, plan.is_new) {
            discard_plan(&root);
        }
        return Err(map_engine_err(&e, &root));
    }

    // Editor or Epic may have been started during the download; the plan stays (resume).
    if !plan.is_new {
        check_editor_closed(&epic_engine(&root.to_string_lossy())?)?;
    }
    check_epic_closed()?;

    running(app, &root, title, "swap", 0, (plan.changed.len() + plan.removed.len()) as u64);
    let (app3, root3, title3) = (app.clone(), root.clone(), title.to_string());
    let last2 = Mutex::new(Instant::now() - Duration::from_secs(1));
    let p2 = plan.clone();
    let r = tauri::async_runtime::spawn_blocking(move || -> Result<bool, easyue_core::swap::SwapError> {
        let epic = EpicPaths::system();
        engine_swap::swap_in(&RealFs, &epic, &p2, |i, n| {
            let mut l = last2.lock().unwrap();
            if l.elapsed() >= Duration::from_millis(250) || i == n {
                *l = Instant::now();
                running(&app3, &root3, &title3, "swap", i as u64, n as u64);
            }
        })?;
        let io = |e: std::io::Error| easyue_core::swap::SwapError::Io { step: "commit", source: e };
        // The new files are in place. Epic may have started during a long swap:
        // then the commit waits (journal 'committed'), and Fortsæt or the next
        // check finishes it once Epic is closed.
        engine_swap::write_engine_journal(&p2.engine, "committed").map_err(io)?;
        if check_epic_closed().is_err() {
            return Ok(false);
        }
        running(&app3, &root3, &title3, "finish", 0, 0);
        engine_swap::commit(&epic, &p2).map_err(io)?;
        Ok(true)
    })
    .await
    .map_err(|e| texts::install_failed(&e.to_string()))?;
    let committed = r.map_err(|e| crate::installer::map_io(e.io(), &root, true))?;
    if !committed {
        return Err(texts::ENGINE_COMMIT_WAITING().into());
    }
    registry_update(|reg| mark_finished(reg, &root, plan.install_tags.clone()));
    Ok(plan.build_version.clone())
}

/// The engine's Epic app name (UE_x.y) from LauncherInstalled.dat.
fn app_name_of(engine: &Path) -> Option<String> {
    let want = normalize_path(engine);
    read_launcher_installed(&EpicPaths::system().launcher_installed)
        .into_iter()
        .find(|e| normalize_path(&e.install_location) == want && e.app_name.starts_with("UE_"))
        .map(|e| e.app_name)
}

/// Installed manifest, its entries and the chosen parts (read once, then remembered).
fn local_state(engine: &Path) -> Result<(String, String, Vec<FileEntry>, BTreeSet<String>), String> {
    let epic = EpicPaths::system();
    let items = list_items(&epic.manifests_dir);
    let item = engine_item(&items, engine).ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())?;
    let guid = item.guid();
    let version = item.json["AppVersionString"].as_str().unwrap_or("").to_string();
    let raw = std::fs::read(engine.join(".egstore").join(format!("{guid}.manifest"))).map_err(|_| texts::ENGINE_NO_MANIFEST().to_string())?;
    let tags = read_file_tags(&raw).map_err(|_| texts::ENGINE_NO_MANIFEST().to_string())?;
    let entries = engine_download::parse_local_manifest(raw).ok_or_else(|| texts::ENGINE_NO_MANIFEST().to_string())?;
    let reg = EngineRegistry::load(&registry_path());
    let chosen: BTreeSet<String> = match reg.get(engine) {
        Some(e) => e.tags.iter().cloned().collect(),
        None => {
            let c = chosen_tags(&tags, |n| engine.join(n).exists());
            registry_update(|r| r.set(engine, c.iter().cloned().collect(), ""));
            c
        }
    };
    Ok((guid, version, entries, chosen))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartInfo {
    pub tag: String,
    pub label: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineUpdateInfo {
    pub download_bytes: u64,
    pub eta_seconds: u64,
    pub new_parts: Vec<PartInfo>,
}

fn part_sizes(entries: &[FileEntry], only: &BTreeSet<String>) -> Vec<PartInfo> {
    let mut sizes: BTreeMap<String, u64> = BTreeMap::new();
    for f in entries {
        for t in &f.tags {
            if only.is_empty() || only.contains(t) {
                *sizes.entry(t.clone()).or_default() += f.size;
            }
        }
    }
    sizes.into_iter().map(|(tag, bytes)| PartInfo { label: easyue_core::manifest_tags::part_label(&tag, texts::danish()), tag, bytes }).collect()
}

#[tauri::command]
pub async fn engine_update_info(app: AppHandle, engine_path: String) -> Result<EngineUpdateInfo, String> {
    let engine = epic_engine(&engine_path)?;
    let app_name = app_name_of(&engine.path).ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())?;
    let m = remote_manifest(&app, &app_name, &engine.path).await?;
    let root = engine.path.clone();
    let new_entries = m.entries.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (_, _, old, chosen) = local_state(&root)?;
        let d = engine_diff::diff(&old, &new_entries, &chosen, |n| root.join(n).exists()).map_err(|_| texts::INSTALL_BAD_PATH().to_string())?;
        Ok(EngineUpdateInfo { download_bytes: d.download_bytes, eta_seconds: eta_seconds(d.download_bytes, measured_bps()), new_parts: part_sizes(&new_entries, &d.new_tags) })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn update_engine(app: AppHandle, engine_path: String) -> Result<(), String> {
    let engine = epic_engine(&engine_path)?;
    let app_name = app_name_of(&engine.path).ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())?;
    let title = texts::job_updating(&engine_label(&app_name));
    let app2 = app.clone();
    with_job(&app, title.clone(), async move |cancel| {
        check_editor_closed(&engine)?;
        check_epic_closed()?;
        let root = engine.path.clone();
        running(&app2, &root, &title, "download", 0, 0);
        let m = remote_manifest(&app2, &app_name, &root).await?;
        let r2 = root.clone();
        let new_entries = m.entries.clone();
        let (guid, version, diff, chosen) = tauri::async_runtime::spawn_blocking(move || {
            let (guid, version, old, chosen) = local_state(&r2)?;
            let d = engine_diff::diff(&old, &new_entries, &chosen, |n| r2.join(n).exists()).map_err(|_| texts::INSTALL_BAD_PATH().to_string())?;
            Ok::<_, String>((guid, version, d, chosen))
        })
        .await
        .map_err(|e| e.to_string())??;
        if version == m.build_version {
            return Err(texts::ENGINE_ALREADY_CURRENT().into());
        }
        check_space(&root, space_need(diff.download_bytes, diff.replace_bytes))?;
        std::fs::create_dir_all(new_manifest_path(&root).parent().unwrap()).map_err(|e| crate::installer::map_io(&e, &root, false))?;
        std::fs::write(new_manifest_path(&root), &m.raw).map_err(|e| crate::installer::map_io(&e, &root, false))?;
        let plan = EnginePlan {
            engine: root.clone(),
            guid,
            app_name: app_name.clone(),
            build_version: m.build_version.clone(),
            install_size: m.entries.iter().filter(|f| easyue_core::manifest_tags::wanted(&f.tags, &chosen)).map(|f| f.size).sum(),
            install_tags: chosen.into_iter().collect(),
            copy_components: false,
            is_new: false,
            changed: diff.changed,
            removed: diff.removed,
            item_id: m.item_id.clone(),
            namespace: m.namespace.clone(),
            old_tags: None,
        };
        engine_swap::save_plan(&plan).map_err(|e| crate::installer::map_io(&e, &root, false))?;
        run_engine(&app2, &m, plan, &title, cancel).await
    })
    .await
}

/// Throws away a stale plan and its downloaded files.
/// A cancelled update or parts change is thrown away (a new install keeps its
/// half folder, which the user deletes).
fn discard_on_cancel(e: &DownloadError, is_new: bool) -> bool {
    matches!(e, DownloadError::Cancelled) && !is_new
}

/// An unfinished update may be discarded while no files have been swapped yet.
fn may_discard(is_new: bool, journal: Option<&str>) -> bool {
    !is_new && journal.is_none()
}

/// "Discard" on an unfinished update: deletes the downloaded files and the plan.
#[tauri::command]
pub async fn discard_engine_plan(app: AppHandle, engine_path: String) -> Result<(), String> {
    if app.state::<InstallState>().busy.load(Ordering::SeqCst) {
        return Err(texts::INSTALL_BUSY().into());
    }
    let root = PathBuf::from(&engine_path);
    let plan = engine_swap::load_plan(&root).ok_or_else(|| texts::ENGINE_NOTHING_TO_RESUME().to_string())?;
    if !may_discard(plan.is_new, engine_swap::journal_phase(&root).as_deref()) {
        return Err(texts::ENGINE_CANT_DISCARD().into());
    }
    tauri::async_runtime::spawn_blocking(move || discard_plan(&root)).await.map_err(|e| e.to_string())
}

fn discard_plan(root: &Path) {
    let _ = std::fs::remove_dir_all(bps_dir(root));
    let _ = std::fs::remove_file(new_manifest_path(root));
    let _ = std::fs::remove_file(engine_swap::engine_plan_path(root));
}

#[tauri::command]
pub async fn resume_engine(app: AppHandle, engine_path: String) -> Result<(), String> {
    let root = PathBuf::from(&engine_path);
    let plan = engine_swap::load_plan(&root).ok_or_else(|| texts::ENGINE_NOTHING_TO_RESUME().to_string())?;
    let title = if plan.is_new { texts::job_installing(&engine_label(&plan.app_name)) } else { texts::job_updating(&engine_label(&plan.app_name)) };
    let app2 = app.clone();
    let r = with_job(&app, title.clone(), async move |cancel| {
        if !plan.is_new {
            check_editor_closed(&epic_engine(&engine_path)?)?;
        }
        check_epic_closed()?;
        // Files already swapped in, only Epic's records left: finish without downloading.
        if engine_swap::journal_phase(&root).as_deref() == Some("committed") {
            running(&app2, &root, &title, "finish", 0, 0);
            let (epic, p2) = (EpicPaths::system(), plan.clone());
            tauri::async_runtime::spawn_blocking(move || engine_swap::commit(&epic, &p2))
                .await
                .map_err(|e| texts::install_failed(&e.to_string()))?
                .map_err(|e| crate::installer::map_io(&e, &root, false))?;
            registry_update(|reg| mark_finished(reg, &root, plan.install_tags.clone()));
            return Ok(plan.build_version.clone());
        }
        // A rollback that could not finish earlier is retried before new files come in.
        if engine_swap::journal_phase(&root).is_some() && engine_swap::recover_engine(&EpicPaths::system(), &root) == Some("rollback_incomplete") {
            return Err(texts::ENGINE_ROLLBACK_INCOMPLETE().into());
        }
        running(&app2, &root, &title, "download", 0, 0);
        let m = remote_manifest(&app2, &plan.app_name, &root).await?;
        if !plan_still_valid(&plan.build_version, &m.build_version) {
            discard_plan(&root);
            return Err(texts::ENGINE_PLAN_STALE().into());
        }
        if !new_manifest_path(&root).exists() {
            std::fs::write(new_manifest_path(&root), &m.raw).map_err(|e| crate::installer::map_io(&e, &root, false))?;
        }
        run_engine(&app2, &m, plan, &title, cancel).await
    })
    .await;
    r
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineJobInfo {
    pub engine_path: PathBuf,
    pub app_name: String,
    pub is_new: bool,
    pub build_version: String,
    /// "plan" (download/swap can continue), "installing" or "deleting".
    pub state: String,
    pub can_resume: bool,
}

/// Registry folders left "installing" or "deleting" without a saved plan
/// (cut off before the plan was written, or during a delete).
fn half_rows(reg: &EngineRegistry, with_plan: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Vec<EngineJobInfo> {
    reg.engines
        .values()
        .filter(|e| matches!(e.state.as_str(), "installing" | "deleting"))
        .filter(|e| !with_plan.iter().any(|p| normalize_path(p) == normalize_path(&e.path)))
        // A delete whose folder is gone still has Epic's records to remove.
        .filter(|e| e.state == "deleting" || exists(&e.path))
        .map(|e| EngineJobInfo {
            engine_path: e.path.clone(),
            app_name: e.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default(),
            is_new: true,
            build_version: String::new(),
            state: e.state.clone(),
            can_resume: false,
        })
        .collect()
}

fn known_engine_roots() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = engines_now().into_iter().filter(|e| e.source == EngineSource::Launcher).map(|e| e.path).collect();
    for e in EngineRegistry::load(&registry_path()).engines.into_values() {
        if !v.iter().any(|x| normalize_path(x) == normalize_path(&e.path)) {
            v.push(e.path);
        }
    }
    v
}

#[tauri::command]
pub fn list_engine_jobs() -> Vec<EngineJobInfo> {
    let mut v: Vec<EngineJobInfo> = known_engine_roots()
        .into_iter()
        .filter_map(|r| {
            engine_swap::load_plan(&r).map(|p| EngineJobInfo {
                engine_path: r,
                app_name: p.app_name,
                is_new: p.is_new,
                build_version: p.build_version,
                state: "plan".into(),
                can_resume: true,
            })
        })
        .collect();
    let with_plan: Vec<PathBuf> = v.iter().map(|j| j.engine_path.clone()).collect();
    v.extend(half_rows(&EngineRegistry::load(&registry_path()), &with_plan, Path::exists));
    v
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineExtra {
    /// Danish names of the installed optional parts.
    pub parts: Vec<String>,
    /// Installed by EasyUE (offer the Windows prerequisites).
    pub by_easyue: bool,
}

/// Part badges for one engine (read once from its manifest, then remembered).
#[tauri::command]
pub async fn engine_extra(engine_path: String) -> EngineExtra {
    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&engine_path);
        let reg = EngineRegistry::load(&registry_path());
        let by_easyue = reg.get(&root).is_some_and(|e| e.state == "installed");
        let tags: Vec<String> = match reg.get(&root) {
            Some(e) => e.tags.clone(),
            None => match local_state(&root) {
                Ok((_, _, _, c)) => c.into_iter().collect(),
                Err(e) => {
                    eprintln!("EasyUE: parts for {} could not be read: {e}", root.display());
                    vec![]
                }
            },
        };
        EngineExtra { parts: tags.iter().map(|t| easyue_core::manifest_tags::part_label(t, texts::danish())).collect(), by_easyue }
    })
    .await
    .unwrap_or(EngineExtra { parts: vec![], by_easyue: false })
}

/// Finishes or rolls back engine swaps cut off by a crash. Waits while Epic
/// Launcher runs (both write Epic's records); epic_sync retries after each check.
pub fn recover_all_engines() {
    let running = procs::epic_launcher_running(&procs::running_exe_paths());
    recover_engines_at(&EpicPaths::system(), &known_engine_roots(), running);
}

pub(crate) fn recover_engines_at(epic: &EpicPaths, roots: &[PathBuf], epic_running: bool) {
    for root in roots {
        if engine_swap::journal_phase(root).is_none() {
            continue;
        }
        if epic_running {
            eprintln!("EasyUE: engine recovery waits for Epic Launcher to close ({})", root.display());
            continue;
        }
        if let Some(act) = engine_swap::recover_engine(epic, root) {
            eprintln!("EasyUE motor-genopretning ({}): {act}", root.display());
        }
    }
}

/// Some engine has a swap journal left by a crash or a deferred commit.
pub(crate) fn engines_need_recovery() -> bool {
    known_engine_roots().iter().any(|r| engine_swap::journal_phase(r).is_some())
}

// ---- install a new engine (spec 5.5) ----

/// The last engine manifest fetched for the install dialog, reused by install_engine.
static LAST_MANIFEST: Mutex<Option<Arc<EngineManifest>>> = Mutex::new(None);

fn cached_manifest(app_name: &str) -> Option<Arc<EngineManifest>> {
    LAST_MANIFEST.lock().unwrap().as_ref().filter(|m| m.app_name == app_name).cloned()
}

/// The newest installed Epic engine (template and default parts).
fn newest_engine() -> Option<PathBuf> {
    read_launcher_installed(&EpicPaths::system().launcher_installed)
        .into_iter()
        .filter(|e| e.namespace_id == "ue" && e.install_location.is_dir())
        .filter_map(|e| easyue_core::engine_updates::engine_version(&e.app_name).map(|v| (v, e.install_location)))
        .max_by_key(|(v, _)| *v)
        .map(|(_, p)| p)
}

fn newest_engine_parts() -> BTreeSet<String> {
    newest_engine().and_then(|e| local_state(&e).ok()).map(|(_, _, _, c)| c).unwrap_or_default()
}

#[tauri::command]
pub async fn list_installable_engines(app: AppHandle) -> Result<Vec<easyue_core::model::NewEngine>, String> {
    let auth = app.state::<AuthState>();
    let mut guard = auth.session.lock().await;
    let session = guard.as_mut().ok_or_else(|| texts::INSTALL_NOT_LOGGED_IN().to_string())?;
    easyue_epic::refresh(session).await.map_err(|_| texts::EPIC_DOWN().to_string())?;
    let _ = token_store::save(&session.saved_json());
    let remote = easyue_epic::engines::fetch_remote_builds(session).await.map_err(|_| texts::EPIC_DOWN().to_string())?;
    let installed = read_launcher_installed(&EpicPaths::system().launcher_installed);
    Ok(easyue_core::engine_updates::installable_engines(&installed, &remote))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartChoice {
    pub tag: String,
    pub label: String,
    pub bytes: u64,
    pub default_on: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartsView {
    pub build_version: String,
    pub parts: Vec<PartChoice>,
    /// Files without a tag (always installed).
    pub base_bytes: u64,
    pub default_folder: PathBuf,
    pub free_bytes: Option<u64>,
    /// Bytes per second used for time estimates (measured or 50 Mbit/s).
    pub rate_bps: f64,
}

#[tauri::command]
pub async fn engine_parts(app: AppHandle, app_name: String) -> Result<PartsView, String> {
    let newest = newest_engine();
    let default_folder = easyue_core::install_folder::default_install_folder(newest.as_deref(), &app_name);
    let m = match cached_manifest(&app_name) {
        Some(m) => m,
        None => {
            let m = Arc::new(remote_manifest(&app, &app_name, &default_folder).await?);
            *LAST_MANIFEST.lock().unwrap() = Some(m.clone());
            m
        }
    };
    let defaults = tauri::async_runtime::spawn_blocking(newest_engine_parts).await.unwrap_or_default();
    let base_bytes = m.entries.iter().filter(|f| f.tags.is_empty()).map(|f| f.size).sum();
    let parts = part_sizes(&m.entries, &BTreeSet::new())
        .into_iter()
        .map(|p| PartChoice { default_on: defaults.contains(&p.tag), tag: p.tag, label: p.label, bytes: p.bytes })
        .collect();
    let probe = default_folder.ancestors().find(|a| a.exists()).map(Path::to_path_buf).unwrap_or_else(|| default_folder.clone());
    Ok(PartsView {
        build_version: m.build_version.clone(),
        parts,
        base_bytes,
        free_bytes: procs::free_bytes(&probe),
        default_folder,
        rate_bps: measured_bps().unwrap_or(FALLBACK_BPS),
    })
}

/// Bytes per part tag, and bytes of untagged (always installed) files.
fn sizes_of(entries: &[FileEntry]) -> (Vec<(String, u64)>, u64) {
    let base = entries.iter().filter(|f| f.tags.is_empty()).map(|f| f.size).sum();
    (part_sizes(entries, &BTreeSet::new()).into_iter().map(|p| (p.tag, p.bytes)).collect(), base)
}

fn choices_from(sizes: &[(String, u64)], chosen: &BTreeSet<String>) -> Vec<PartChoice> {
    sizes
        .iter()
        .map(|(tag, bytes)| PartChoice {
            default_on: chosen.contains(tag),
            label: easyue_core::manifest_tags::part_label(tag, texts::danish()),
            tag: tag.clone(),
            bytes: *bytes,
        })
        .collect()
}

/// Part sizes per engine and build, so "Change parts" opens without parsing
/// the installed manifest (several seconds) again. A new build misses.
#[derive(Default)]
struct PartSizesCache(BTreeMap<String, (String, Vec<(String, u64)>, u64)>);

impl PartSizesCache {
    fn get(&self, engine: &Path, version: &str) -> Option<(Vec<(String, u64)>, u64)> {
        self.0.get(&normalize_path(engine)).filter(|(v, _, _)| v == version).map(|(_, s, b)| (s.clone(), *b))
    }
    fn put(&mut self, engine: &Path, version: &str, sizes: Vec<(String, u64)>, base: u64) {
        self.0.insert(normalize_path(engine), (version.to_string(), sizes, base));
    }
}

static PART_SIZES: Mutex<PartSizesCache> = Mutex::new(PartSizesCache(BTreeMap::new()));

/// Fills the part sizes cache for every Epic engine (startup, background thread).
pub fn warm_part_sizes() {
    for root in known_engine_roots().into_iter().filter(|r| r.is_dir()) {
        let _ = installed_summary(&root);
    }
}

/// Installed version, part sizes, base bytes and current parts of an engine (cached sizes).
fn installed_summary(root: &Path) -> Result<(String, Vec<(String, u64)>, u64, BTreeSet<String>), String> {
    let epic = EpicPaths::system();
    let version = engine_item(&list_items(&epic.manifests_dir), root)
        .map(|i| i.json["AppVersionString"].as_str().unwrap_or("").to_string())
        .ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())?;
    let cached = PART_SIZES.lock().unwrap().get(root, &version);
    let reg_tags = EngineRegistry::load(&registry_path()).get(root).map(|e| e.tags.iter().cloned().collect::<BTreeSet<String>>());
    if let (Some((sizes, base)), Some(chosen)) = (cached, reg_tags) {
        return Ok((version, sizes, base, chosen));
    }
    let (_, version, entries, chosen) = local_state(root)?;
    let (sizes, base) = sizes_of(&entries);
    PART_SIZES.lock().unwrap().put(root, &version, sizes.clone(), base);
    Ok((version, sizes, base, chosen))
}

/// Parts are downloaded with Epic's newest manifest, so the engine must be on that build.
fn check_same_build(installed: &str, remote: &str) -> Result<(), &'static str> {
    if installed == remote { Ok(()) } else { Err(texts::ENGINE_UPDATE_FIRST()) }
}

/// The last update check found a newer build for this engine.
fn has_known_update(updates: &[easyue_core::model::EngineUpdate], engine: &Path) -> bool {
    let want = normalize_path(engine);
    updates.iter().any(|u| normalize_path(&u.engine_path) == want)
}

/// "Change parts" (F6): the parts of an installed engine, with the current ones ticked.
/// Local only (fast): the installed manifest gives the parts, the last update check
/// says whether Epic has a newer build. change_engine_parts checks Epic again.
#[tauri::command]
pub async fn installed_parts(app: AppHandle, engine_path: String) -> Result<PartsView, String> {
    let engine = epic_engine(&engine_path)?;
    let root = engine.path.clone();
    if has_known_update(&checker::last_engine_updates(&app).await, &root) {
        return Err(texts::ENGINE_UPDATE_FIRST().into());
    }
    let r2 = root.clone();
    let (version, sizes, base_bytes, chosen) = tauri::async_runtime::spawn_blocking(move || installed_summary(&r2)).await.map_err(|e| e.to_string())??;
    Ok(PartsView {
        build_version: version,
        parts: choices_from(&sizes, &chosen),
        base_bytes,
        free_bytes: procs::free_bytes(&root),
        default_folder: root,
        rate_bps: measured_bps().unwrap_or(FALLBACK_BPS),
    })
}

/// "Ret dele" (F6): downloads parts that were added, deletes parts that were removed.
#[tauri::command]
pub async fn change_engine_parts(app: AppHandle, engine_path: String, tags: Vec<String>) -> Result<(), String> {
    let engine = epic_engine(&engine_path)?;
    let app_name = app_name_of(&engine.path).ok_or_else(|| texts::INSTALL_NOT_EPIC_ENGINE().to_string())?;
    let title = texts::job_changing_parts(&engine_label(&app_name));
    let app2 = app.clone();
    with_job(&app, title.clone(), async move |cancel| {
        check_editor_closed(&engine)?;
        check_epic_closed()?;
        let root = engine.path.clone();
        running(&app2, &root, &title, "download", 0, 0);
        let m = match cached_manifest(&app_name) {
            Some(m) => m,
            None => Arc::new(remote_manifest(&app2, &app_name, &root).await?),
        };
        let new: BTreeSet<String> = tags.into_iter().collect();
        let (r2, entries) = (root.clone(), m.entries.clone());
        let new2 = new.clone();
        let (guid, version, diff, old) = tauri::async_runtime::spawn_blocking(move || {
            let (guid, version, _, old) = local_state(&r2)?;
            let d = engine_diff::parts_change(&entries, &old, &new2, |n| r2.join(n).exists()).map_err(|_| texts::INSTALL_BAD_PATH().to_string())?;
            Ok::<_, String>((guid, version, d, old))
        })
        .await
        .map_err(|e| e.to_string())??;
        check_same_build(&version, &m.build_version)?;
        if old == new {
            return Err(texts::ENGINE_PARTS_SAME().into());
        }
        check_space(&root, space_need(diff.download_bytes, 0))?;
        let io = |e: std::io::Error| crate::installer::map_io(&e, &root, false);
        std::fs::create_dir_all(new_manifest_path(&root).parent().unwrap()).map_err(io)?;
        std::fs::write(new_manifest_path(&root), &m.raw).map_err(io)?;
        let plan = EnginePlan {
            engine: root.clone(),
            guid,
            app_name: app_name.clone(),
            build_version: m.build_version.clone(),
            install_size: m.entries.iter().filter(|f| easyue_core::manifest_tags::wanted(&f.tags, &new)).map(|f| f.size).sum(),
            install_tags: new.into_iter().collect(),
            copy_components: false,
            is_new: false,
            changed: diff.changed,
            removed: diff.removed,
            item_id: m.item_id.clone(),
            namespace: m.namespace.clone(),
            old_tags: Some(old.into_iter().collect()),
        };
        engine_swap::save_plan(&plan).map_err(io)?;
        *LAST_MANIFEST.lock().unwrap() = None;
        run_engine(&app2, &m, plan, &title, cancel).await
    })
    .await
}

/// Free bytes on the drive of `folder` (its nearest existing parent).
#[tauri::command]
pub fn free_space(folder: String) -> Option<u64> {
    let p = PathBuf::from(folder.trim());
    let probe = p.ancestors().find(|a| a.exists())?;
    procs::free_bytes(probe)
}

fn project_dirs() -> Vec<PathBuf> {
    let settings = easyue_core::settings::Settings::load(&easyue_core::settings::default_path());
    let mut v = settings.project_folders.clone();
    for p in easyue_core::projects::list_projects(&EpicPaths::system().ue_local_app_data, &settings.project_folders) {
        if let Some(d) = p.uproject_path.parent() {
            v.push(d.to_path_buf());
        }
    }
    v
}

pub(crate) fn folder_error_text(e: easyue_core::install_folder::FolderError) -> &'static str {
    use easyue_core::install_folder::FolderError::*;
    match e {
        NotEmpty => texts::FOLDER_NOT_EMPTY(),
        Forbidden => texts::FOLDER_FORBIDDEN(),
        InsideEngine => texts::FOLDER_IN_ENGINE(),
        InsideProject => texts::FOLDER_IN_PROJECT(),
        DriveRoot => texts::FOLDER_DRIVE_ROOT(),
    }
}

#[tauri::command]
pub async fn install_engine(app: AppHandle, app_name: String, folder: String, tags: Vec<String>) -> Result<(), String> {
    let root = PathBuf::from(folder.trim());
    let title = texts::job_installing(&engine_label(&app_name));
    let app2 = app.clone();
    with_job(&app, title.clone(), async move |cancel| {
        check_epic_closed()?;
        let engines: Vec<PathBuf> = known_engine_roots().into_iter().filter(|e| e.is_dir()).collect();
        easyue_core::install_folder::check_install_folder(&root, &engines, &project_dirs()).map_err(|e| folder_error_text(e).to_string())?;
        running(&app2, &root, &title, "download", 0, 0);
        let m = match cached_manifest(&app_name) {
            Some(m) => m,
            None => Arc::new(remote_manifest(&app2, &app_name, &root).await?),
        };
        let chosen: BTreeSet<String> = tags.into_iter().collect();
        let d = engine_diff::diff(&[], &m.entries, &chosen, |_| false).map_err(|_| texts::INSTALL_BAD_PATH().to_string())?;
        check_space(&root, space_need(d.download_bytes, 0))?;
        // Registered before the download, so a crash leaves a findable half install.
        registry_update(|r| r.set(&root, chosen.iter().cloned().collect(), "installing"));
        let io = |e: std::io::Error| crate::installer::map_io(&e, &root, false);
        std::fs::create_dir_all(new_manifest_path(&root).parent().unwrap()).map_err(io)?;
        std::fs::write(new_manifest_path(&root), &m.raw).map_err(io)?;
        let template_parts = tauri::async_runtime::spawn_blocking(newest_engine_parts).await.unwrap_or_default();
        let plan = EnginePlan {
            engine: root.clone(),
            guid: easyue_core::epic_records::new_guid(),
            app_name: app_name.clone(),
            build_version: m.build_version.clone(),
            install_size: d.download_bytes,
            install_tags: chosen.iter().cloned().collect(),
            copy_components: chosen == template_parts,
            is_new: true,
            changed: d.changed,
            removed: vec![],
            item_id: m.item_id.clone(),
            namespace: m.namespace.clone(),
            old_tags: None,
        };
        engine_swap::save_plan(&plan).map_err(io)?;
        // The manifest (hundreds of MB parsed) is not needed after this job.
        *LAST_MANIFEST.lock().unwrap() = None;
        run_engine(&app2, &m, plan, &title, cancel).await
    })
    .await
}

/// Starts the engine's Visual C++ runtime installer. Windows itself asks
/// for permission (UAC); EasyUE never runs as administrator.
#[tauri::command]
pub fn run_prereqs(engine_path: String) -> Result<(), String> {
    let exe = Path::new(&engine_path).join(r"Engine\Extras\Redist\en-us\vc_redist.x64.exe");
    if !exe.is_file() {
        return Err(texts::PREREQ_MISSING().into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &exe.to_string_lossy(), "/install", "/passive", "/norestart"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| texts::install_failed(&e.to_string()))?;
    }
    Ok(())
}

// ---- delete an engine (spec 5.6) ----

#[tauri::command]
pub async fn engine_size(engine_path: String) -> u64 {
    tauri::async_runtime::spawn_blocking(move || easyue_core::install_folder::tree_size(Path::new(&engine_path))).await.unwrap_or(0)
}

/// `None`: not a preview. Otherwise "Preview 2" (cached per build), or
/// "Preview" when Epic's catalog cannot be asked or has no number.
#[tauri::command]
pub async fn engine_preview(app: AppHandle, engine_path: String) -> Option<String> {
    use easyue_core::preview::{default_path, is_preview_item, preview_label, PreviewCache};
    let root = PathBuf::from(&engine_path);
    let (app_name, build, ns, item_id) = tauri::async_runtime::spawn_blocking(move || {
        let items = list_items(&EpicPaths::system().manifests_dir);
        let it = engine_item(&items, &root)?;
        if !is_preview_item(&it.json) {
            return None;
        }
        let s = |k: &str| it.json[k].as_str().unwrap_or("").to_string();
        Some((s("AppName"), s("AppVersionString"), s("CatalogNamespace"), s("CatalogItemId")))
    })
    .await
    .ok()??;
    if let Some(l) = PreviewCache::load(&default_path()).get(&app_name, &build) {
        return Some(l.to_string());
    }
    let title = {
        let auth = app.state::<AuthState>();
        let mut guard = auth.session.lock().await;
        match guard.as_mut() {
            Some(session) => {
                if easyue_epic::refresh(session).await.is_ok() {
                    let _ = token_store::save(&session.saved_json());
                    easyue_epic::engines::fetch_version_title(session, &ns, &item_id, &app_name).await.ok().flatten()
                } else {
                    None
                }
            }
            None => None,
        }
    };
    let label = preview_label(title.as_deref());
    if title.is_some() {
        let mut c = PreviewCache::load(&default_path());
        c.set(&app_name, &build, &label);
        let _ = c.save(&default_path());
    }
    Some(label)
}

#[tauri::command]
pub async fn delete_engine(app: AppHandle, engine_path: String) -> Result<(), String> {
    let root = PathBuf::from(&engine_path);
    let dat = read_launcher_installed(&EpicPaths::system().launcher_installed);
    let label = app_name_of(&root)
        .or_else(|| engine_swap::load_plan(&root).map(|p| p.app_name))
        .or_else(|| root.file_name().map(|f| f.to_string_lossy().to_string()))
        .map(|a| engine_label(&a))
        .unwrap_or_default();
    let title = texts::job_deleting(&label);
    let app2 = app.clone();
    with_job(&app, title.clone(), async move |_cancel| {
        let state = EngineRegistry::load(&registry_path()).get(&root).map(|e| e.state.clone());
        easyue_core::install_folder::delete_target_ok(&root, &dat, state.as_deref()).map_err(|_| texts::DELETE_NOT_ALLOWED().to_string())?;
        if let Ok(engine) = epic_engine(&engine_path) {
            check_editor_closed(&engine)?;
        }
        check_epic_closed()?;
        // A retry continues even when Build.version is already gone.
        registry_update(|r| {
            if r.get(&root).is_none() {
                r.set(&root, vec![], "deleting");
            } else {
                r.set_state(&root, "deleting");
            }
        });
        running(&app2, &root, &title, "delete", 0, 0);
        let (app3, root3, title3) = (app2.clone(), root.clone(), title.clone());
        let deleted = tauri::async_runtime::spawn_blocking(move || {
            let total = easyue_core::install_folder::tree_size(&root3);
            let mut done = 0u64;
            let mut last = Instant::now() - Duration::from_secs(1);
            easyue_core::install_folder::delete_tree(&root3, |b| {
                done += b;
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    running(&app3, &root3, &title3, "delete", done, total);
                }
            })
        })
        .await
        .map_err(|e| texts::install_failed(&e.to_string()))?;
        if deleted.is_err() || root.exists() {
            return Err(texts::DELETE_FAILED().into());
        }
        // The folder is gone: now Epic's records and EasyUE's own lists.
        check_epic_closed()?;
        easyue_core::epic_records::remove_engine_records(&EpicPaths::system(), &root).map_err(|e| crate::installer::map_io(&e, &root, false))?;
        let list_path = easyue_core::installed::default_path();
        let mut list = easyue_core::installed::InstalledList::load(&list_path);
        let want = normalize_path(&root);
        list.entries.retain(|e| normalize_path(&e.engine_path) != want);
        let _ = list.save(&list_path);
        registry_update(|r| r.remove(&root));
        Ok(String::new())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eta_uses_fallback_50_mbit() {
        assert_eq!(eta_seconds(6_250_000, None), 1);
        assert_eq!(eta_seconds(6_000_000, Some(1e6)), 6);
        assert_eq!(eta_seconds(0, None), 0);
    }

    #[test]
    fn space_need_is_110_percent() {
        assert_eq!(space_need(40, 60), 110);
    }

    #[test]
    fn disk_full_text() {
        assert_eq!(map_engine_err(&DownloadError::DiskFull, Path::new(r"F:\UE_5.8")), texts::DISK_FULL());
        assert_eq!(map_engine_err(&DownloadError::Network("x".into()), Path::new(r"F:\UE_5.8")), texts::EPIC_DOWN());
    }

    #[test]
    fn resume_refused_when_newer_build() {
        assert!(plan_still_valid("5.8.5-1+++UE5", "5.8.5-1+++UE5"));
        assert!(!plan_still_valid("5.8.5-1+++UE5", "5.8.6-2+++UE5"));
    }

    #[test]
    fn registry_roundtrip_and_states() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("engine-parts.json");
        let mut r = EngineRegistry::load(&p);
        r.set(Path::new(r"F:\UE_5.6"), vec!["templates".into()], "installing");
        r.save(&p).unwrap();
        let r = EngineRegistry::load(&p);
        let e = r.get(Path::new(r"f:\ue_5.6\")).unwrap();
        assert_eq!(e.state, "installing");
        assert_eq!(e.tags, ["templates"]);
    }

    #[test]
    fn recovery_waits_while_epic_runs() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("UE_5.6");
        engine_swap::write_engine_journal(&root, "moving").unwrap();
        let epic = EpicPaths {
            launcher_installed: d.path().join("LauncherInstalled.dat"),
            manifests_dir: d.path().join("Manifests"),
            ue_local_app_data: d.path().join("ue"),
            epic_backup: d.path().join("backup"),
        };
        recover_engines_at(&epic, std::slice::from_ref(&root), true);
        assert!(engine_swap::journal_phase(&root).is_some(), "nothing touched while Epic runs");
        recover_engines_at(&epic, std::slice::from_ref(&root), false);
        assert!(engine_swap::journal_phase(&root).is_none(), "handled once Epic is closed");
    }

    #[test]
    fn finished_job_keeps_who_installed_the_engine() {
        let mut r = EngineRegistry::default();
        let (epic_engine, ours, fresh) = (Path::new(r"F:\UE_5.8"), Path::new(r"F:\UE_5.6"), Path::new(r"F:\UE_5.5"));
        r.set(epic_engine, vec![], "");
        r.set(ours, vec![], "installed");
        r.set(fresh, vec![], "installing");
        mark_finished(&mut r, epic_engine, vec!["templates".into()]);
        mark_finished(&mut r, ours, vec![]);
        mark_finished(&mut r, fresh, vec![]);
        assert_eq!(r.get(epic_engine).unwrap().state, "", "an update of an Epic engine stays Epic's");
        assert_eq!(r.get(epic_engine).unwrap().tags, ["templates"]);
        assert_eq!(r.get(ours).unwrap().state, "installed");
        assert_eq!(r.get(fresh).unwrap().state, "installed", "a new install becomes EasyUE's");
    }

    #[test]
    fn half_rows_keeps_delete_whose_folder_is_gone() {
        let mut r = EngineRegistry::default();
        r.set(Path::new(r"F:\Gone"), vec![], "deleting");
        let rows = half_rows(&r, &[], |_| false);
        assert_eq!(rows.len(), 1, "Epic's records still need removing");
    }

    #[test]
    fn half_rows_lists_unfinished_without_plan() {
        let mut r = EngineRegistry::default();
        r.set(Path::new(r"F:\UE_5.6"), vec![], "installing");
        r.set(Path::new(r"F:\UE_5.5"), vec![], "deleting");
        r.set(Path::new(r"F:\UE_5.4"), vec![], "installing");
        r.set(Path::new(r"F:\UE_5.8"), vec![], "installed");
        r.set(Path::new(r"F:\Gone"), vec![], "installing");
        let rows = half_rows(&r, &[PathBuf::from(r"f:\ue_5.4")], |p| !p.ends_with("Gone"));
        let got: Vec<(String, String, bool)> = rows.iter().map(|j| (j.app_name.clone(), j.state.clone(), j.can_resume)).collect();
        assert_eq!(got, [("UE_5.5".to_string(), "deleting".to_string(), false), ("UE_5.6".to_string(), "installing".to_string(), false)]);
        assert!(rows.iter().all(|j| j.is_new));
    }

    fn fe(name: &str, size: u64, tags: &[&str]) -> FileEntry {
        FileEntry { name: name.into(), sha1: String::new(), size, tags: tags.iter().map(|t| t.to_string()).collect() }
    }

    #[test]
    fn part_sizes_cache_is_per_engine_and_version() {
        let mut c = PartSizesCache::default();
        let sizes = vec![("templates".to_string(), 10)];
        c.put(Path::new("F:/UE_5.8"), "5.8.4-1", sizes.clone(), 5);
        assert_eq!(c.get(Path::new(r"f:\ue_5.8"), "5.8.4-1"), Some((sizes, 5)));
        assert_eq!(c.get(Path::new("F:/UE_5.8"), "5.8.5-2"), None, "new build: parse again");
        assert_eq!(c.get(Path::new("F:/UE_5.9"), "5.8.4-1"), None);
    }

    #[test]
    fn installed_choices_marks_current_parts() {
        let entries = vec![fe("a", 5, &[]), fe("b", 10, &["templates"]), fe("c", 20, &["ios"])];
        let chosen: BTreeSet<String> = ["templates".to_string()].into();
        let (sizes, base) = sizes_of(&entries);
        let parts = choices_from(&sizes, &chosen);
        assert_eq!(base, 5);
        let got: Vec<(String, u64, bool)> = parts.iter().map(|p| (p.tag.clone(), p.bytes, p.default_on)).collect();
        assert_eq!(got, [("ios".to_string(), 20, false), ("templates".to_string(), 10, true)]);
    }

    #[test]
    fn cancel_discards_only_update_plans() {
        assert!(discard_on_cancel(&DownloadError::Cancelled, false));
        assert!(!discard_on_cancel(&DownloadError::Cancelled, true), "new install: half engine is deleted separately");
        assert!(!discard_on_cancel(&DownloadError::DiskFull, false), "disk full keeps resume");
    }

    #[test]
    fn discard_only_before_files_are_swapped() {
        assert!(may_discard(false, None));
        assert!(!may_discard(true, None), "new install");
        assert!(!may_discard(false, Some("swapping")));
        assert!(!may_discard(false, Some("committed")));
    }

    #[test]
    fn known_update_blocks_part_change() {
        let u = easyue_core::model::EngineUpdate {
            app_name: "UE_5.8".into(),
            engine_path: PathBuf::from("F:/UE_5.8"),
            installed_version: "5.8.4".into(),
            latest_version: "5.8.5".into(),
            installed_cl: 1,
            latest_cl: 2,
        };
        assert!(has_known_update(std::slice::from_ref(&u), Path::new(r"f:\ue_5.8")));
        assert!(!has_known_update(&[u], Path::new("F:/UE_5.9")));
    }

    #[test]
    fn parts_change_needs_current_build() {
        assert_eq!(check_same_build("5.8.4-1", "5.8.5-2"), Err(texts::ENGINE_UPDATE_FIRST()));
        assert_eq!(check_same_build("5.8.5-2", "5.8.5-2"), Ok(()));
    }
}
