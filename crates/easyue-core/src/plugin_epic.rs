//! Keeps Epic Launcher's records in step with plugins EasyUE installs,
//! updates or undoes: `<engine>\.egstore\<guid>.manifest`, the plugin's
//! `.item` and its `LauncherInstalled.dat` entry.

use crate::engines::LauncherEntry;
use crate::epic_records::*;
use crate::installed::{plugin_dir, InstalledEntry, InstalledList};
use crate::model::normalize_path;
use crate::paths::EpicPaths;
use crate::swap::work_dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::io;
use std::path::{Path, PathBuf};

/// What Epic should record for one plugin build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecord {
    pub folder: String,
    pub title: String,
    pub namespace: String,
    pub asset_id: String,
    pub artifact_id: String,
    pub build_version: String,
    pub install_size: u64,
}

pub fn epic_prev_dir(engine: &Path, folder: &str) -> PathBuf {
    work_dir(engine).join("epic-prev").join(folder)
}

fn pending_root(engine: &Path) -> PathBuf {
    work_dir(engine).join("epic-pending")
}

fn sha1_hex(b: &[u8]) -> String {
    Sha1::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn not_found(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, what.to_string())
}

fn manifest_path(engine: &Path, guid: &str) -> PathBuf {
    engine.join(".egstore").join(format!("{guid}.manifest"))
}

fn is_folder(i: &ItemFile, folder: &str) -> bool {
    i.json["MandatoryAppFolderName"].as_str().is_some_and(|f| f.eq_ignore_ascii_case(folder))
}

/// (engine item, the plugin's item if any).
fn find(paths: &EpicPaths, engine: &Path, folder: &str) -> io::Result<(Vec<ItemFile>, ItemFile, Option<ItemFile>)> {
    let items = list_items(&paths.manifests_dir);
    let eng = engine_item(&items, engine).cloned().ok_or_else(|| not_found("motoren findes ikke i Epic Launcher"))?;
    let plugin = plugin_items(&items, &eng.guid()).into_iter().find(|i| is_folder(i, folder)).cloned();
    Ok((items, eng, plugin))
}

fn minimal_item() -> Value {
    json!({
        "FormatVersion": 0,
        "bIsIncompleteInstall": false,
        "ManifestLocation": "",
        "ManifestHash": "",
        "bIsFab": true,
        "BaseURLs": [],
        "CompatibleApps": [],
        "DisplayName": "",
        "InstallationGuid": "",
        "InstallLocation": "",
        "InstallTags": [],
        "HostInstallationGuid": "",
        "StagingLocation": "",
        "InstallSize": 0,
        "MandatoryAppFolderName": "",
        "CatalogNamespace": "",
        "CatalogItemId": "",
        "AppName": "",
        "AppVersionString": "",
        "MainGameCatalogNamespace": "",
        "MainGameCatalogItemId": "",
        "MainGameAppName": ""
    })
}

/// Writes manifest, `.item` and `.dat` entry for `r` (backup first).
pub fn write_plugin_records(paths: &EpicPaths, engine: &Path, r: &PluginRecord, manifest_raw: &[u8]) -> io::Result<()> {
    let (items, eng, existing) = find(paths, engine, &r.folder)?;
    let eloc = eng.json["InstallLocation"].as_str().unwrap_or_default().to_string();
    let mut backup: Vec<&Path> = vec![&paths.launcher_installed];
    if let Some(i) = &existing {
        backup.push(&i.path);
    }
    backup_epic(&backup, &paths.epic_backup, EPIC_BACKUP_KEEP)?;

    let (guid, mut json, item_path) = match existing {
        Some(i) => (i.guid(), i.json, i.path),
        None => {
            let guid = new_guid();
            let sibling = plugin_items(&items, &eng.guid()).into_iter().next();
            let json = match sibling {
                Some(s) => {
                    let mut j = s.json.clone();
                    let old_app = s.app_name();
                    if let Some(urls) = j["BaseURLs"].as_array_mut() {
                        for u in urls.iter_mut() {
                            if let Some(t) = u.as_str() {
                                *u = json!(t.replace(&format!("/{old_app}/"), &format!("/{}/", r.artifact_id)));
                            }
                        }
                    }
                    set_fields(&mut j, &[("VaultThumbnailUrl", json!("")), ("InstallSessionId", json!(new_guid())), ("bIsIncompleteInstall", json!(false))]);
                    j
                }
                None => minimal_item(),
            };
            let path = paths.manifests_dir.join(format!("{guid}.item"));
            (guid, json, path)
        }
    };

    let mpath = manifest_path(engine, &guid);
    std::fs::create_dir_all(mpath.parent().unwrap())?;
    std::fs::write(&mpath, manifest_raw)?;

    set_fields(
        &mut json,
        &[
            ("InstallationGuid", json!(guid)),
            ("InstallLocation", json!(eloc)),
            ("ManifestLocation", json!(format!("{eloc}/.egstore"))),
            ("StagingLocation", json!(format!("{eloc}/.egstore/bps"))),
            ("MandatoryAppFolderName", json!(r.folder)),
            ("DisplayName", json!(r.title)),
            ("AppName", json!(r.artifact_id)),
            ("CatalogNamespace", json!(r.namespace)),
            ("CatalogItemId", json!(r.asset_id)),
            ("AppVersionString", json!(r.build_version)),
            ("ManifestHash", json!(sha1_hex(manifest_raw))),
            ("InstallSize", json!(r.install_size)),
            ("HostInstallationGuid", json!(eng.guid())),
            ("MainGameCatalogNamespace", eng.json["CatalogNamespace"].clone()),
            ("MainGameCatalogItemId", eng.json["CatalogItemId"].clone()),
            ("MainGameAppName", json!(eng.app_name())),
            ("CompatibleApps", json!([eng.app_name()])),
            ("bIsFab", json!(true)),
        ],
    );
    write_epic_json(&item_path, &json)?;

    let mut dat = read_json_value(&paths.launcher_installed)?;
    dat_upsert(
        &mut dat,
        &DatEntry {
            install_location: PathBuf::from(&eloc),
            namespace_id: r.namespace.clone(),
            item_id: r.asset_id.clone(),
            artifact_id: r.artifact_id.clone(),
            app_version: r.build_version.clone(),
            app_name: r.artifact_id.clone(),
        },
    );
    write_epic_json(&paths.launcher_installed, &dat)
}

#[derive(Serialize, Deserialize)]
struct SavedState {
    item_path: Option<PathBuf>,
    item: Option<Value>,
    guid: Option<String>,
    dat_entry: Option<Value>,
}

fn dat_entries(dat: &mut Value) -> &mut Vec<Value> {
    if dat.get("InstallationList").and_then(Value::as_array).is_none() {
        dat["InstallationList"] = json!([]);
    }
    dat["InstallationList"].as_array_mut().unwrap()
}

fn is_entry(e: &Value, engine: &Path, app: &str) -> bool {
    normalize_path(Path::new(e["InstallLocation"].as_str().unwrap_or(""))) == normalize_path(engine) && e["AppName"].as_str().is_some_and(|a| a.eq_ignore_ascii_case(app))
}

/// Saves the plugin's current Epic records so an undo can put them back.
pub fn save_plugin_epic_state(paths: &EpicPaths, engine: &Path, folder: &str) -> io::Result<()> {
    let (_, _, plugin) = find(paths, engine, folder)?;
    let dir = epic_prev_dir(engine, folder);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let app = plugin.as_ref().map(|p| p.app_name()).unwrap_or_else(|| folder.to_string());
    let mut dat = read_json_value(&paths.launcher_installed)?;
    let dat_entry = dat_entries(&mut dat).iter().find(|e| is_entry(e, engine, &app)).cloned();
    if let Some(p) = &plugin {
        let m = manifest_path(engine, &p.guid());
        if m.is_file() {
            std::fs::copy(&m, dir.join("prev.manifest"))?;
        }
    }
    let st = SavedState {
        item_path: plugin.as_ref().map(|p| p.path.clone()),
        guid: plugin.as_ref().map(|p| p.guid()),
        item: plugin.map(|p| p.json),
        dat_entry,
    };
    std::fs::write(dir.join("state.json"), serde_json::to_vec_pretty(&st)?)
}

/// Puts back what `save_plugin_epic_state` saved; removes records that did not exist then.
pub fn restore_plugin_epic_state(paths: &EpicPaths, engine: &Path, folder: &str) -> io::Result<()> {
    let dir = epic_prev_dir(engine, folder);
    let st: SavedState = serde_json::from_slice(&std::fs::read(dir.join("state.json"))?)?;
    let (_, _, current) = find(paths, engine, folder)?;
    let mut backup: Vec<&Path> = vec![&paths.launcher_installed];
    if let Some(c) = &current {
        backup.push(&c.path);
    }
    backup_epic(&backup, &paths.epic_backup, EPIC_BACKUP_KEEP)?;

    // Remove what is there now.
    let app = current.as_ref().map(|c| c.app_name()).unwrap_or_else(|| folder.to_string());
    if let Some(c) = &current {
        let _ = std::fs::remove_file(manifest_path(engine, &c.guid()));
        std::fs::remove_file(&c.path)?;
    }
    let mut dat = read_json_value(&paths.launcher_installed)?;
    let list = dat_entries(&mut dat);
    let pos = list.iter().position(|e| is_entry(e, engine, &app));
    if let Some(p) = pos {
        list.remove(p);
    }

    // Put back what was there before.
    if let (Some(path), Some(item), Some(guid)) = (&st.item_path, &st.item, &st.guid) {
        write_epic_json(path, item)?;
        let prev = dir.join("prev.manifest");
        if prev.is_file() {
            std::fs::copy(&prev, manifest_path(engine, guid))?;
        }
    }
    if let Some(e) = st.dat_entry {
        let list = dat_entries(&mut dat);
        match pos {
            Some(p) if p <= list.len() => list.insert(p, e),
            _ => list.push(e),
        }
    }
    write_epic_json(&paths.launcher_installed, &dat)?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// Saves what Epic should get, before the swap, so a crash in between is
/// fixed on the next start without the network.
pub fn save_pending_records(engine: &Path, r: &PluginRecord, manifest_raw: &[u8]) -> io::Result<()> {
    let dir = pending_root(engine).join(&r.folder);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("new.manifest"), manifest_raw)?;
    std::fs::write(dir.join("info.json"), serde_json::to_vec_pretty(r)?)
}

pub fn clear_pending(engine: &Path, folder: &str) {
    let _ = std::fs::remove_dir_all(pending_root(engine).join(folder));
}

pub fn pending_folders(engine: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(pending_root(engine)) else { return Vec::new() };
    let mut v: Vec<String> = rd.flatten().filter(|e| e.path().join("info.json").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// Writes saved pending records to Epic. False when nothing was pending.
pub fn apply_pending_records(paths: &EpicPaths, engine: &Path, folder: &str) -> io::Result<bool> {
    let dir = pending_root(engine).join(folder);
    let Ok(info) = std::fs::read(dir.join("info.json")) else { return Ok(false) };
    let r: PluginRecord = serde_json::from_slice(&info)?;
    let raw = std::fs::read(dir.join("new.manifest"))?;
    if plugin_dir(engine, folder).is_dir() {
        write_plugin_records(paths, engine, &r, &raw)?;
    }
    clear_pending(engine, folder);
    Ok(true)
}

/// EasyUE entries whose plugin folder exists but Epic records another build.
pub fn plugins_needing_sync(own: &InstalledList, dat: &[LauncherEntry]) -> Vec<InstalledEntry> {
    own.entries
        .iter()
        .filter(|e| plugin_dir(&e.engine_path, &e.folder).is_dir())
        .filter(|e| {
            let want = normalize_path(&e.engine_path);
            !dat.iter().any(|d| normalize_path(&d.install_location) == want && d.app_name.eq_ignore_ascii_case(&e.artifact_id) && d.app_version == e.build_version)
        })
        .cloned()
        .collect()
}
