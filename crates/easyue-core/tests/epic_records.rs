use easyue_core::epic_records::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tempfile::tempdir;

const DAT: &str = "{\r\n\t\"InstallationList\": [\r\n\t\t{\r\n\t\t\t\"InstallLocation\": \"F:\\\\UE_5.8\",\r\n\t\t\t\"NamespaceId\": \"ue\",\r\n\t\t\t\"ItemId\": \"x\",\r\n\t\t\t\"ArtifactId\": \"UE_5.8\",\r\n\t\t\t\"AppVersion\": \"5.8.4-58902052+++UE5+Release-5.8-Windows\",\r\n\t\t\t\"AppName\": \"UE_5.8\"\r\n\t\t},\r\n\t\t{\r\n\t\t\t\"InstallLocation\": \"D:\\\\Games\\\\Fortnite\",\r\n\t\t\t\"AppName\": \"Fortnite\",\r\n\t\t\t\"Extra\": 7,\r\n\t\t\t\"Tags\": []\r\n\t\t}\r\n\t]\r\n}";

fn list(v: &Value) -> &Vec<Value> {
    v["InstallationList"].as_array().unwrap()
}

fn entry(loc: &str, app: &str, ver: &str) -> DatEntry {
    DatEntry {
        install_location: PathBuf::from(loc),
        namespace_id: "ue".into(),
        item_id: "i".into(),
        artifact_id: app.into(),
        app_version: ver.into(),
        app_name: app.into(),
    }
}

#[test]
fn dat_roundtrip_keeps_format_and_unknown_entries() {
    let d = tempdir().unwrap();
    let p = d.path().join("LauncherInstalled.dat");
    std::fs::write(&p, DAT).unwrap();
    let v = read_json_value(&p).unwrap();
    write_epic_json(&p, &v).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), DAT);
}

#[test]
fn dat_upsert_changes_only_version() {
    let mut v: Value = serde_json::from_str(DAT).unwrap();
    dat_upsert(&mut v, &entry(r"f:\ue_5.8\", "UE_5.8", "5.8.5-1+++UE5+Release-5.8-Windows"));
    let l = list(&v);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0]["AppVersion"], "5.8.5-1+++UE5+Release-5.8-Windows");
    assert_eq!(l[0]["InstallLocation"], "F:\\UE_5.8", "existing location spelling is kept");
    assert_eq!(l[1], json!({"InstallLocation": "D:\\Games\\Fortnite", "AppName": "Fortnite", "Extra": 7, "Tags": []}));
}

#[test]
fn dat_upsert_adds_new_entry() {
    let mut v: Value = serde_json::from_str(DAT).unwrap();
    dat_upsert(&mut v, &entry(r"F:\UE_5.6", "UE_5.6", "5.6.1-1"));
    let l = list(&v);
    assert_eq!(l.len(), 3);
    assert_eq!(l[2]["AppName"], "UE_5.6");
    assert_eq!(l[2]["InstallLocation"], "F:\\UE_5.6");
    let keys: Vec<&String> = l[2].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["InstallLocation", "NamespaceId", "ItemId", "ArtifactId", "AppVersion", "AppName"]);
}

#[test]
fn dat_remove_one_entry() {
    let mut v: Value = serde_json::from_str(DAT).unwrap();
    assert!(dat_remove(&mut v, Path::new(r"F:\UE_5.8"), "UE_5.8"));
    assert!(!dat_remove(&mut v, Path::new(r"F:\UE_5.8"), "UE_5.8"));
    assert_eq!(list(&v).len(), 1);
}

#[test]
fn dat_remove_under_engine_removes_engine_and_plugins_only() {
    let mut v = json!({"InstallationList": [
        {"InstallLocation": "F:\\UE_5.8", "AppName": "UE_5.8"},
        {"InstallLocation": "F:\\UE_5.8\\Engine\\Plugins\\Marketplace\\X", "AppName": "X"},
        {"InstallLocation": "F:\\UE_5.80", "AppName": "UE_5.80"},
        {"InstallLocation": "D:\\Games\\Fortnite", "AppName": "Fortnite"}
    ]});
    assert_eq!(dat_remove_under(&mut v, Path::new(r"F:\UE_5.8\")), 2);
    let names: Vec<&str> = list(&v).iter().map(|e| e["AppName"].as_str().unwrap()).collect();
    assert_eq!(names, ["UE_5.80", "Fortnite"]);
}

fn write_item(dir: &Path, guid: &str, v: Value) {
    let mut v = v;
    v["InstallationGuid"] = json!(guid);
    write_epic_json(&dir.join(format!("{guid}.item")), &v).unwrap();
}

#[test]
fn item_lookup_by_engine_and_host_guid() {
    let d = tempdir().unwrap();
    write_item(d.path(), "E58", json!({"InstallLocation": "F:\\UE_5.8", "AppName": "UE_5.8"}));
    write_item(d.path(), "P1", json!({"InstallLocation": "F:\\UE_5.8", "AppName": "ScreenFade", "HostInstallationGuid": "E58"}));
    write_item(d.path(), "P2", json!({"InstallLocation": "F:\\UE_5.7", "AppName": "Other", "HostInstallationGuid": "E57"}));
    std::fs::write(d.path().join("broken.item"), "{nope").unwrap();
    let items = list_items(d.path());
    assert_eq!(items.len(), 3);
    let e = engine_item(&items, Path::new(r"f:\ue_5.8")).unwrap();
    assert_eq!(e.guid(), "E58");
    assert_eq!(e.app_name(), "UE_5.8");
    assert_eq!(e.install_location(), PathBuf::from(r"F:\UE_5.8"));
    let p: Vec<String> = plugin_items(&items, "E58").iter().map(|i| i.guid()).collect();
    assert_eq!(p, ["P1"]);
}

#[test]
fn set_fields_keeps_others() {
    let mut v = json!({"A": 1, "B": 2});
    set_fields(&mut v, &[("B", json!(3)), ("C", json!("x"))]);
    assert_eq!(v, json!({"A": 1, "B": 3, "C": "x"}));
}

#[test]
fn new_guid_is_32_upper_hex_and_unique() {
    let (a, b) = (new_guid(), new_guid());
    assert_ne!(a, b);
    assert_eq!(a.len(), 32);
    assert!(a.chars().all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)));
}

#[test]
fn backup_copies_and_keeps_last_n() {
    let d = tempdir().unwrap();
    let src = d.path().join("a.item");
    std::fs::write(&src, "x").unwrap();
    let missing = d.path().join("missing.item");
    let root = d.path().join("backup");
    let mut last = PathBuf::new();
    for _ in 0..12 {
        last = backup_epic(&[&src, &missing], &root, 10).unwrap();
    }
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 10);
    assert_eq!(std::fs::read_to_string(last.join("a.item")).unwrap(), "x");
    assert!(!last.join("missing.item").exists());
}

#[test]
fn write_is_atomic_no_tmp_left() {
    let d = tempdir().unwrap();
    let p = d.path().join("x.item");
    write_epic_json(&p, &json!({"A": []})).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\r\n\t\"A\": []\r\n}");
    let names: Vec<String> = std::fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["x.item"]);
}

/// Read-only: our writer reproduces Epic's real files byte for byte.
#[test]
#[ignore]
fn real_epic_files_roundtrip_byte_identical() {
    let paths = easyue_core::paths::EpicPaths::system();
    let mut files = vec![paths.launcher_installed.clone()];
    files.extend(std::fs::read_dir(&paths.manifests_dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "item")));
    for f in files {
        let raw = std::fs::read_to_string(&f).unwrap();
        let v = read_json_value(&f).unwrap();
        assert_eq!(to_epic_string(&v), raw, "{}", f.display());
    }
}

#[test]
fn remove_engine_records_removes_engine_and_plugin_items() {
    let d = tempdir().unwrap();
    let items = d.path().join("Manifests");
    std::fs::create_dir_all(&items).unwrap();
    let paths = easyue_core::paths::EpicPaths {
        launcher_installed: d.path().join("LauncherInstalled.dat"),
        manifests_dir: items.clone(),
        ue_local_app_data: d.path().join("ue"),
        epic_backup: d.path().join("backup"),
    };
    write_item(&items, "E56", json!({"InstallLocation": "F:\\UE_5.6", "AppName": "UE_5.6", "HostInstallationGuid": ""}));
    write_item(&items, "P1", json!({"InstallLocation": "F:\\UE_5.6", "AppName": "A", "HostInstallationGuid": "E56"}));
    write_item(&items, "P2", json!({"InstallLocation": "F:\\UE_5.6", "AppName": "B", "HostInstallationGuid": "E56"}));
    write_item(&items, "E58", json!({"InstallLocation": "F:\\UE_5.8", "AppName": "UE_5.8", "HostInstallationGuid": ""}));
    write_item(&items, "P3", json!({"InstallLocation": "F:\\UE_5.8", "AppName": "C", "HostInstallationGuid": "E58"}));
    write_epic_json(&paths.launcher_installed, &json!({"InstallationList": [
        {"InstallLocation": "F:\\UE_5.6", "AppName": "UE_5.6"},
        {"InstallLocation": "F:\\UE_5.6", "AppName": "A"},
        {"InstallLocation": "F:\\UE_5.8", "AppName": "UE_5.8"},
        {"InstallLocation": "F:\\UE_5.8", "AppName": "C"},
        {"InstallLocation": "D:\\Games\\Fortnite", "AppName": "Fortnite"}
    ]})).unwrap();
    assert_eq!(remove_engine_records(&paths, Path::new(r"F:\UE_5.6")).unwrap(), 2);
    let left: Vec<String> = list_items(&items).iter().map(|i| i.guid()).collect();
    assert_eq!(left, ["E58", "P3"]);
    let dat = read_json_value(&paths.launcher_installed).unwrap();
    assert_eq!(list(&dat).len(), 3);
    assert!(std::fs::read_dir(&paths.epic_backup).unwrap().count() == 1);
}
