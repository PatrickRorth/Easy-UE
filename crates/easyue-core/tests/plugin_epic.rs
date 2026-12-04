use easyue_core::engines::LauncherEntry;
use easyue_core::epic_records::*;
use easyue_core::installed::{InstalledEntry, InstalledList};
use easyue_core::paths::EpicPaths;
use easyue_core::plugin_epic::*;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use tempfile::{tempdir, TempDir};

const ENGINE_GUID: &str = "CA2AEA8F2FE571A7FF17B995E740E32A";

struct Env {
    _d: TempDir,
    paths: EpicPaths,
    engine: PathBuf,
}

fn env(with_sibling: bool, with_existing: bool) -> Env {
    let d = tempdir().unwrap();
    let engine = d.path().join("UE_5.8");
    std::fs::create_dir_all(engine.join("Engine/Plugins/Marketplace/Steam")).unwrap();
    std::fs::create_dir_all(engine.join(".egstore")).unwrap();
    let items = d.path().join("Manifests");
    std::fs::create_dir_all(&items).unwrap();
    let paths = EpicPaths { launcher_installed: d.path().join("LauncherInstalled.dat"), manifests_dir: items.clone(), ue_local_app_data: d.path().join("ue"), epic_backup: d.path().join("backup") };
    let eloc = engine.to_string_lossy().to_string();
    write_epic_json(
        &items.join(format!("{ENGINE_GUID}.item")),
        &json!({"InstallationGuid": ENGINE_GUID, "InstallLocation": eloc, "AppName": "UE_5.8", "CatalogNamespace": "ue", "CatalogItemId": "18b3"}),
    )
    .unwrap();
    let mut dat = json!({"InstallationList": [{"InstallLocation": eloc, "NamespaceId": "ue", "ItemId": "18b3", "ArtifactId": "UE_5.8", "AppVersion": "5.8.4", "AppName": "UE_5.8"}]});
    if with_sibling {
        write_epic_json(
            &items.join("SIB.item"),
            &json!({"InstallationGuid": "SIB", "InstallLocation": eloc, "AppName": "ScreenFaX", "MandatoryAppFolderName": "ScreenFaX", "HostInstallationGuid": ENGINE_GUID,
                    "DisplayName": "ScreenFade", "BaseURLs": ["https://cdn/Builds/EnginePlugins/ScreenFaX/CloudDir"], "VaultThumbnailUrl": "https://img", "bIsFab": true, "InstallSessionId": "OLD"}),
        )
        .unwrap();
    }
    if with_existing {
        write_epic_json(
            &items.join("G1.item"),
            &json!({"InstallationGuid": "G1", "InstallLocation": eloc, "AppName": "Steam", "MandatoryAppFolderName": "Steam", "HostInstallationGuid": ENGINE_GUID,
                    "AppVersionString": "5.8.0-59350967", "ManifestHash": "old", "InstallSize": 1, "DisplayName": "Steam Integration"}),
        )
        .unwrap();
        std::fs::write(engine.join(".egstore/G1.manifest"), b"OLD").unwrap();
        dat["InstallationList"].as_array_mut().unwrap().push(json!({"InstallLocation": eloc, "NamespaceId": "ns", "ItemId": "a1", "ArtifactId": "Steam", "AppVersion": "5.8.0-59350967", "AppName": "Steam"}));
    }
    write_epic_json(&paths.launcher_installed, &dat).unwrap();
    Env { _d: d, paths, engine }
}

fn rec() -> PluginRecord {
    PluginRecord {
        folder: "Steam".into(),
        title: "Steam Integration".into(),
        namespace: "ns".into(),
        asset_id: "a1".into(),
        artifact_id: "Steam".into(),
        build_version: "5.8.0-61012680".into(),
        install_size: 42,
    }
}

fn steam_item(e: &Env) -> Value {
    let items = list_items(&e.paths.manifests_dir);
    items.iter().find(|i| i.json["MandatoryAppFolderName"] == "Steam").unwrap().json.clone()
}

fn dat_steam(e: &Env) -> Option<Value> {
    let v = read_json_value(&e.paths.launcher_installed).unwrap();
    v["InstallationList"].as_array().unwrap().iter().find(|x| x["AppName"] == "Steam").cloned()
}

fn hex(b: &[u8]) -> String {
    Sha1::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn update_writes_manifest_item_and_dat() {
    let e = env(false, true);
    let raw = b"NEWMANIFEST".to_vec();
    write_plugin_records(&e.paths, &e.engine, &rec(), &raw).unwrap();
    assert_eq!(std::fs::read(e.engine.join(".egstore/G1.manifest")).unwrap(), raw);
    let item = steam_item(&e);
    assert_eq!(item["InstallationGuid"], "G1");
    assert_eq!(item["ManifestHash"], hex(&raw));
    assert_eq!(item["AppVersionString"], "5.8.0-61012680");
    assert_eq!(item["InstallSize"], 42);
    assert_eq!(item["DisplayName"], "Steam Integration");
    assert_eq!(dat_steam(&e).unwrap()["AppVersion"], "5.8.0-61012680");
    assert_eq!(read_json_value(&e.paths.launcher_installed).unwrap()["InstallationList"].as_array().unwrap().len(), 2);
}

#[test]
fn fresh_install_creates_item_from_sibling_template() {
    let e = env(true, false);
    write_plugin_records(&e.paths, &e.engine, &rec(), b"M").unwrap();
    let item = steam_item(&e);
    let guid = item["InstallationGuid"].as_str().unwrap().to_string();
    assert_eq!(guid.len(), 32);
    assert_eq!(item["HostInstallationGuid"], ENGINE_GUID);
    assert_eq!(item["AppName"], "Steam");
    assert_eq!(item["CatalogItemId"], "a1");
    assert_eq!(item["DisplayName"], "Steam Integration");
    assert_eq!(item["VaultThumbnailUrl"], "");
    assert_eq!(item["BaseURLs"], json!(["https://cdn/Builds/EnginePlugins/Steam/CloudDir"]));
    assert_ne!(item["InstallSessionId"], "OLD");
    assert_eq!(item["MainGameAppName"], "UE_5.8");
    assert!(e.engine.join(".egstore").join(format!("{guid}.manifest")).exists());
    let d = dat_steam(&e).unwrap();
    assert_eq!(d["ItemId"], "a1");
    assert_eq!(d["NamespaceId"], "ns");
}

#[test]
fn fresh_install_without_template_creates_minimal_item() {
    let e = env(false, false);
    write_plugin_records(&e.paths, &e.engine, &rec(), b"M").unwrap();
    let item = steam_item(&e);
    assert_eq!(item["bIsFab"], true);
    assert_eq!(item["MandatoryAppFolderName"], "Steam");
    assert_eq!(item["ManifestLocation"], format!("{}/.egstore", e.engine.display()));
}

#[test]
fn engine_unknown_to_epic_is_an_error() {
    let e = env(false, false);
    std::fs::remove_file(e.paths.manifests_dir.join(format!("{ENGINE_GUID}.item"))).unwrap();
    assert!(write_plugin_records(&e.paths, &e.engine, &rec(), b"M").is_err());
}

#[test]
fn undo_restores_previous_records() {
    let e = env(false, true);
    let item_before = steam_item(&e);
    save_plugin_epic_state(&e.paths, &e.engine, "Steam").unwrap();
    write_plugin_records(&e.paths, &e.engine, &rec(), b"NEW").unwrap();
    restore_plugin_epic_state(&e.paths, &e.engine, "Steam").unwrap();
    assert_eq!(steam_item(&e), item_before);
    assert_eq!(std::fs::read(e.engine.join(".egstore/G1.manifest")).unwrap(), b"OLD");
    assert_eq!(dat_steam(&e).unwrap()["AppVersion"], "5.8.0-59350967");
}

#[test]
fn undo_of_fresh_install_removes_records() {
    let e = env(true, false);
    save_plugin_epic_state(&e.paths, &e.engine, "Steam").unwrap();
    write_plugin_records(&e.paths, &e.engine, &rec(), b"NEW").unwrap();
    let guid = steam_item(&e)["InstallationGuid"].as_str().unwrap().to_string();
    restore_plugin_epic_state(&e.paths, &e.engine, "Steam").unwrap();
    assert!(list_items(&e.paths.manifests_dir).iter().all(|i| i.json["MandatoryAppFolderName"] != "Steam"));
    assert!(!e.engine.join(".egstore").join(format!("{guid}.manifest")).exists());
    assert!(dat_steam(&e).is_none());
}

#[test]
fn pending_records_written_without_network() {
    let e = env(false, true);
    save_pending_records(&e.engine, &rec(), b"PEND").unwrap();
    assert_eq!(pending_folders(&e.engine), vec!["Steam".to_string()]);
    assert!(apply_pending_records(&e.paths, &e.engine, "Steam").unwrap());
    assert_eq!(std::fs::read(e.engine.join(".egstore/G1.manifest")).unwrap(), b"PEND");
    assert_eq!(dat_steam(&e).unwrap()["AppVersion"], "5.8.0-61012680");
    assert!(pending_folders(&e.engine).is_empty());
    assert!(!apply_pending_records(&e.paths, &e.engine, "Steam").unwrap());
}

fn own(engine: &Path, folder: &str, build: &str) -> InstalledEntry {
    InstalledEntry {
        engine_path: engine.to_path_buf(),
        folder: folder.into(),
        artifact_id: folder.into(),
        asset_id: "a".into(),
        namespace: "n".into(),
        title: folder.into(),
        build_version: build.into(),
        previous_build_version: None,
        installed_at: String::new(),
        has_backup: true,
    }
}

fn dat_entry(engine: &Path, app: &str, ver: &str) -> LauncherEntry {
    LauncherEntry { install_location: engine.to_path_buf(), app_name: app.into(), app_version: ver.into(), namespace_id: String::new(), item_id: String::new(), artifact_id: app.into() }
}

#[test]
fn needing_sync_lists_only_mismatched_existing() {
    let e = env(false, false);
    for f in ["ScreenFade", "Gone", "New"] {
        if f != "Gone" {
            std::fs::create_dir_all(e.engine.join("Engine/Plugins/Marketplace").join(f)).unwrap();
        }
    }
    let list = InstalledList {
        entries: vec![
            own(&e.engine, "Steam", "5.8.0-61012680"),
            own(&e.engine, "ScreenFade", "5.8.0-1"),
            own(&e.engine, "Gone", "5.8.0-2"),
            own(&e.engine, "New", "5.8.0-3"),
        ],
    };
    let dat = vec![dat_entry(&e.engine, "Steam", "5.8.0-59350967"), dat_entry(&e.engine, "ScreenFade", "5.8.0-1"), dat_entry(&e.engine, "Gone", "5.8.0-0")];
    let mut got: Vec<String> = plugins_needing_sync(&list, &dat).into_iter().map(|x| x.folder).collect();
    got.sort();
    assert_eq!(got, ["New", "Steam"]);
}
