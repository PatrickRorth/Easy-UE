//! Swaps downloaded engine files into place the way Epic's installer does:
//! new files wait in `.egstore\bps`, replaced and removed files go to
//! `.easyue\engine-backup` until the commit. A journal makes a crash safe:
//! `moving` rolls back on the next start, `committed` finishes.

use crate::engine_updates::engine_version;
use crate::epic_records::*;
use crate::install_paths::safe_rel;
use crate::model::normalize_path;
use crate::paths::EpicPaths;
use crate::swap::{work_dir, Fs, SwapError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};

pub fn bps_dir(engine: &Path) -> PathBuf {
    engine.join(".egstore").join("bps")
}
pub fn engine_backup_dir(engine: &Path) -> PathBuf {
    work_dir(engine).join("engine-backup")
}
pub fn engine_journal_path(engine: &Path) -> PathBuf {
    work_dir(engine).join("engine-journal.json")
}
pub fn engine_plan_path(engine: &Path) -> PathBuf {
    work_dir(engine).join("engine-plan.json")
}
pub fn new_manifest_path(engine: &Path) -> PathBuf {
    work_dir(engine).join("new.manifest")
}
fn pending_manifest(engine: &Path, guid: &str) -> PathBuf {
    engine.join(".egstore").join("Pending").join(format!("{guid}.manifest"))
}
fn complete_manifest(engine: &Path, guid: &str) -> PathBuf {
    engine.join(".egstore").join(format!("{guid}.manifest"))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginePlan {
    pub engine: PathBuf,
    pub guid: String,
    pub app_name: String,
    pub build_version: String,
    pub install_size: u64,
    pub install_tags: Vec<String>,
    /// New engine: copy the template engine's InstallComponents (same parts).
    pub copy_components: bool,
    pub is_new: bool,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub item_id: String,
    pub namespace: String,
    /// F6 "Ret dele": the parts before the change. Some → commit updates the
    /// proven InstallComponents GUIDs from old_tags to install_tags.
    #[serde(default)]
    pub old_tags: Option<Vec<String>>,
}

/// Part tags whose Epic InstallComponents GUID is proven (seen on real
/// installs). Other parts have no derivable GUID and are left as they are.
const PROVEN_COMPONENTS: [(&str, &str); 2] = [
    ("metahuman_content", "FC3994348ABE436FA086D7CDF7F980BC"),
    ("editor_symbols", "CCBE618BE52F4E939F4699846EE0CCA9"),
];

/// InstallComponents after a part change: adds/drops only proven GUIDs, keeps the rest.
pub fn components_after(current: &Value, old: &[String], new: &[String]) -> Value {
    let mut out: Vec<Value> = current.as_array().cloned().unwrap_or_default();
    for (tag, guid) in PROVEN_COMPONENTS {
        let (was, will) = (old.iter().any(|t| t == tag), new.iter().any(|t| t == tag));
        let has = out.iter().any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(guid)));
        if will && !has {
            out.push(json!(guid));
        } else if was && !will {
            out.retain(|v| !v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(guid)));
        }
    }
    Value::Array(out)
}

pub fn save_plan(p: &EnginePlan) -> io::Result<()> {
    let path = engine_plan_path(&p.engine);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, serde_json::to_vec(p)?)
}

pub fn load_plan(engine: &Path) -> Option<EnginePlan> {
    serde_json::from_slice(&std::fs::read(engine_plan_path(engine)).ok()?).ok()
}

#[derive(Serialize, Deserialize)]
struct EngineJournal {
    phase: String,
}

pub fn write_engine_journal(engine: &Path, phase: &str) -> io::Result<()> {
    let p = engine_journal_path(engine);
    std::fs::create_dir_all(p.parent().unwrap())?;
    // Temp file + rename: a cut-off write never leaves a truncated journal.
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(&EngineJournal { phase: phase.into() })?)?;
    std::fs::rename(&tmp, &p)
}

pub fn journal_phase(engine: &Path) -> Option<String> {
    serde_json::from_slice::<EngineJournal>(&std::fs::read(engine_journal_path(engine)).ok()?).ok().map(|j| j.phase)
}

fn io_err(step: &'static str) -> impl FnOnce(io::Error) -> SwapError {
    move |source| SwapError::Io { step, source }
}

fn rel(name: &str) -> Result<PathBuf, SwapError> {
    safe_rel(name).map_err(|e| SwapError::Io { step: "path", source: io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")) })
}

fn ensure_parent(p: &Path) -> io::Result<()> {
    match p.parent() {
        Some(d) => std::fs::create_dir_all(d),
        None => Ok(()),
    }
}

fn item_path(epic: &EpicPaths, guid: &str) -> PathBuf {
    epic.manifests_dir.join(format!("{guid}.item"))
}

/// Sets or clears Epic's "unfinished update" mark on an existing engine.
fn mark_incomplete(epic: &EpicPaths, p: &EnginePlan, on: bool) -> io::Result<()> {
    let ip = item_path(epic, &p.guid);
    let mut item = read_json_value(&ip)?;
    let pending = pending_manifest(&p.engine, &p.guid);
    if on {
        ensure_parent(&pending)?;
        std::fs::copy(new_manifest_path(&p.engine), &pending)?;
    } else if pending.exists() {
        std::fs::remove_file(&pending)?;
    }
    set_fields(&mut item, &[("bIsIncompleteInstall", json!(on))]);
    write_epic_json(&ip, &item)
}

/// Moves every downloaded file into the engine. On error everything is
/// rolled back (bps keeps the new files for a resume) and the error returned.
pub fn swap_in(fs: &dyn Fs, epic: &EpicPaths, p: &EnginePlan, on_step: impl Fn(usize, usize)) -> Result<(), SwapError> {
    let bps = bps_dir(&p.engine);
    let backup = engine_backup_dir(&p.engine);
    for n in &p.changed {
        if !bps.join(rel(n)?).is_file() {
            return Err(SwapError::Io { step: "bps", source: io::Error::new(io::ErrorKind::NotFound, n.clone()) });
        }
    }
    for n in &p.removed {
        rel(n)?;
    }
    write_engine_journal(&p.engine, "moving").map_err(io_err("journal"))?;
    if !p.is_new {
        backup_epic(&[&item_path(epic, &p.guid)], &epic.epic_backup, EPIC_BACKUP_KEEP).map_err(io_err("epic-backup"))?;
        if let Err(e) = mark_incomplete(epic, p, true) {
            let _ = rollback(fs, epic, p);
            return Err(io_err("epic")(e));
        }
    }

    let total = p.changed.len() + p.removed.len();
    let result = (|| {
        for (i, n) in p.changed.iter().enumerate() {
            let r = rel(n)?;
            let target = p.engine.join(&r);
            if target.exists() {
                let b = backup.join(&r);
                ensure_parent(&b).map_err(io_err("mkdir"))?;
                fs.rename(&target, &b).map_err(io_err("backup"))?;
            }
            ensure_parent(&target).map_err(io_err("mkdir"))?;
            fs.rename(&bps.join(&r), &target).map_err(io_err("swap"))?;
            on_step(i + 1, total);
        }
        for (i, n) in p.removed.iter().enumerate() {
            let r = rel(n)?;
            let target = p.engine.join(&r);
            if target.exists() {
                let b = backup.join(&r);
                ensure_parent(&b).map_err(io_err("mkdir"))?;
                fs.rename(&target, &b).map_err(io_err("remove"))?;
            }
            on_step(p.changed.len() + i + 1, total);
        }
        Ok(())
    })();
    if result.is_err() {
        // On a failed rollback the journal stays 'moving': the next start retries.
        let _ = rollback(fs, epic, p);
    }
    result
}

/// Puts the old files back and the new ones back into bps, clears Epic's
/// mark and the journal. Works from what is on disk, so it is safe after a
/// crash at any point of `swap_in`. If any file cannot be moved back, the
/// backup, the journal ('moving') and Epic's mark stay, and an error is
/// returned, so a later attempt can finish the job.
pub fn rollback(fs: &dyn Fs, epic: &EpicPaths, p: &EnginePlan) -> io::Result<()> {
    let bps = bps_dir(&p.engine);
    let backup = engine_backup_dir(&p.engine);
    let mut first_err: Option<io::Error> = None;
    let mut note = |r: io::Result<()>| {
        if let Err(e) = r {
            first_err.get_or_insert(e);
        }
    };
    for n in p.removed.iter().rev() {
        let Ok(r) = safe_rel(n) else { continue };
        let b = backup.join(&r);
        if b.exists() {
            let t = p.engine.join(&r);
            note(ensure_parent(&t).and_then(|_| fs.rename(&b, &t)));
        }
    }
    for n in p.changed.iter().rev() {
        let Ok(r) = safe_rel(n) else { continue };
        let (t, nb, ob) = (p.engine.join(&r), bps.join(&r), backup.join(&r));
        if !nb.exists() && t.exists() {
            note(ensure_parent(&nb).and_then(|_| fs.rename(&t, &nb)));
        }
        if ob.exists() && !t.exists() {
            note(fs.rename(&ob, &t));
        }
    }
    if let Some(e) = first_err {
        let _ = write_engine_journal(&p.engine, "moving");
        return Err(e);
    }
    if !p.is_new {
        mark_incomplete(epic, p, false)?;
    }
    let _ = std::fs::remove_dir_all(&backup);
    let _ = std::fs::remove_file(engine_journal_path(&p.engine));
    Ok(())
}

fn new_engine_item(epic: &EpicPaths, p: &EnginePlan) -> Value {
    let ip = item_path(epic, &p.guid);
    if let Ok(v) = read_json_value(&ip) {
        return v; // second commit after a crash: keep what was written
    }
    let items = list_items(&epic.manifests_dir);
    match engine_template_item(&items, &p.engine) {
        Some(t) => {
            let mut v = t.json.clone();
            let comps = if p.copy_components { v["InstallComponents"].clone() } else { json!([]) };
            set_fields(&mut v, &[("InstallComponents", comps), ("InstallSessionId", json!(new_guid())), ("EoshRevision", json!(""))]);
            v
        }
        None => json!({"FormatVersion": 0, "LaunchExecutable": "Engine/Binaries/Win64/UnrealEditor.exe", "DisplayName": "Unreal Engine",
                        "bIsExecutable": true, "bRequiresAuth": true, "bAllowMultipleInstances": true, "InstallComponents": [],
                        "HostInstallationGuid": "", "TechnicalType": "engines/ue5,engines", "AppCategories": ["engines/ue5", "engines"]}),
    }
}

/// Makes the new build final: manifest in place, Epic's records updated,
/// work folders removed. Every step can run again after a crash.
pub fn commit(epic: &EpicPaths, p: &EnginePlan) -> io::Result<()> {
    write_engine_journal(&p.engine, "committed")?;
    let ip = item_path(epic, &p.guid);
    backup_epic(&[&epic.launcher_installed, &ip], &epic.epic_backup, EPIC_BACKUP_KEEP)?;

    let nm = new_manifest_path(&p.engine);
    let cm = complete_manifest(&p.engine, &p.guid);
    if nm.exists() {
        ensure_parent(&cm)?;
        std::fs::rename(&nm, &cm)?;
    }

    let loc = if p.is_new {
        p.engine.to_string_lossy().to_string()
    } else {
        read_json_value(&ip)?["InstallLocation"].as_str().map(String::from).unwrap_or_else(|| p.engine.to_string_lossy().to_string())
    };
    let mut item = if p.is_new { new_engine_item(epic, p) } else { read_json_value(&ip)? };
    let mut fields = vec![
        ("AppVersionString", json!(p.build_version)),
        ("CompleteVersion", json!(p.build_version)),
        ("InstallSize", json!(p.install_size)),
        ("bIsIncompleteInstall", json!(false)),
    ];
    if let (false, Some(old)) = (p.is_new, &p.old_tags) {
        fields.push(("InstallComponents", components_after(&item["InstallComponents"], old, &p.install_tags)));
    }
    if p.is_new {
        let folder = p.engine.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| p.app_name.clone());
        fields.extend([
            ("InstallationGuid", json!(p.guid)),
            ("InstallLocation", json!(loc)),
            ("ManifestLocation", json!(format!("{loc}\\.egstore"))),
            ("CompleteManifestPath", json!(format!("{loc}\\.egstore\\{}.manifest", p.guid))),
            ("PendingManifestPath", json!(format!("{loc}\\.egstore\\Pending\\{}.manifest", p.guid))),
            ("StagingLocation", json!(format!("{loc}\\.egstore/bps"))),
            ("MandatoryAppFolderName", json!(folder)),
            ("AppName", json!(p.app_name)),
            ("CatalogNamespace", json!(p.namespace)),
            ("CatalogItemId", json!(p.item_id)),
            ("InstallTags", json!([])),
            ("ManifestHash", json!("")),
        ]);
    }
    set_fields(&mut item, &fields);
    write_epic_json(&ip, &item)?;
    let pm = pending_manifest(&p.engine, &p.guid);
    if pm.exists() {
        std::fs::remove_file(&pm)?;
    }

    let mut dat = read_json_value(&epic.launcher_installed)?;
    dat_upsert(
        &mut dat,
        &DatEntry {
            install_location: PathBuf::from(&loc),
            namespace_id: p.namespace.clone(),
            item_id: p.item_id.clone(),
            artifact_id: p.app_name.clone(),
            app_version: p.build_version.clone(),
            app_name: p.app_name.clone(),
        },
    );
    write_epic_json(&epic.launcher_installed, &dat)?;

    let _ = std::fs::remove_dir_all(engine_backup_dir(&p.engine));
    let _ = std::fs::remove_dir_all(bps_dir(&p.engine));
    let _ = std::fs::remove_file(engine_plan_path(&p.engine));
    std::fs::remove_file(engine_journal_path(&p.engine)).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })?;
    // Only when empty: plugin undo data may live there too.
    let _ = std::fs::remove_dir(work_dir(&p.engine));
    Ok(())
}

/// Finishes or rolls back a swap cut off by a crash.
pub fn recover_engine(epic: &EpicPaths, engine: &Path) -> Option<&'static str> {
    let phase = journal_phase(engine)?;
    let Some(plan) = load_plan(engine) else {
        let _ = std::fs::remove_file(engine_journal_path(engine));
        return None;
    };
    if phase == "committed" {
        match commit(epic, &plan) {
            Ok(()) => Some("committed"),
            Err(e) => {
                eprintln!("EasyUE: motor-commit kunne ikke færdiggøres: {e}");
                None
            }
        }
    } else {
        match rollback(&crate::swap::RealFs, epic, &plan) {
            Ok(()) => Some("rolled_back"),
            Err(e) => {
                eprintln!("EasyUE: motor-tilbagerulning ikke færdig (prøver igen): {e}");
                Some("rollback_incomplete")
            }
        }
    }
}

/// `.item` of the newest installed UE_x.y engine, not at `exclude`.
pub fn engine_template_item<'a>(items: &'a [ItemFile], exclude: &Path) -> Option<&'a ItemFile> {
    let ex = normalize_path(exclude);
    items
        .iter()
        .filter(|i| i.json["HostInstallationGuid"].as_str().unwrap_or("").is_empty())
        .filter(|i| normalize_path(&i.install_location()) != ex)
        .filter_map(|i| engine_version(&i.app_name()).map(|v| (v, i)))
        .max_by_key(|(v, _)| *v)
        .map(|(_, i)| i)
}
