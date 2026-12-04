use easyue_core::engine_swap::*;
use easyue_core::epic_records::*;
use easyue_core::paths::EpicPaths;
use easyue_core::swap::{Fs, RealFs};
use serde_json::{json, Value};
use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use tempfile::{tempdir, TempDir};

const G: &str = "CA2AEA8F2FE571A7FF17B995E740E32A";
const COMPONENTS: [&str; 2] = ["1B850664276C402C99DF100AA3929941", "731B764E6A4C40329312344A2135CCB8"];

struct Env {
    d: TempDir,
    epic: EpicPaths,
    engine: PathBuf,
}

fn rd(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

fn put(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

fn env() -> Env {
    let d = tempdir().unwrap();
    let engine = d.path().join("UE_5.8");
    let epic = EpicPaths {
        launcher_installed: d.path().join("LauncherInstalled.dat"),
        manifests_dir: d.path().join("Manifests"),
        ue_local_app_data: d.path().join("ue"),
        epic_backup: d.path().join("backup"),
    };
    std::fs::create_dir_all(&epic.manifests_dir).unwrap();
    let loc = engine.to_string_lossy().to_string();
    write_epic_json(
        &epic.manifests_dir.join(format!("{G}.item")),
        &json!({
            "FormatVersion": 0, "bIsIncompleteInstall": false,
            "ManifestLocation": format!("{loc}\\.egstore"),
            "CompleteManifestPath": format!("{loc}\\.egstore\\{G}.manifest"),
            "CompleteVersion": "5.8.4-1", "PendingManifestPath": format!("{loc}\\.egstore\\Pending\\{G}.manifest"),
            "DisplayName": "Unreal Engine", "InstallationGuid": G, "InstallLocation": loc, "InstallSessionId": "S",
            "InstallTags": [], "InstallComponents": COMPONENTS, "HostInstallationGuid": "",
            "StagingLocation": format!("{loc}\\.egstore/bps"), "InstallSize": 100, "MandatoryAppFolderName": "UE_5.8",
            "CatalogNamespace": "ue", "CatalogItemId": "item58", "AppName": "UE_5.8", "AppVersionString": "5.8.4-1"
        }),
    )
    .unwrap();
    write_epic_json(
        &epic.launcher_installed,
        &json!({"InstallationList": [{"InstallLocation": loc, "NamespaceId": "ue", "ItemId": "item58", "ArtifactId": "UE_5.8", "AppVersion": "5.8.4-1", "AppName": "UE_5.8"}]}),
    )
    .unwrap();
    put(&engine.join(".egstore").join(format!("{G}.manifest")), "OLDMANIFEST");
    put(&engine.join("Engine/a"), "old-a");
    put(&engine.join("Engine/b"), "old-b");
    put(&engine.join("Engine/c"), "old-c");
    Env { d, epic, engine }
}

fn plan(e: &Env) -> EnginePlan {
    put(&bps_dir(&e.engine).join("Engine/a"), "new-a");
    put(&bps_dir(&e.engine).join("Engine/d"), "new-d");
    put(&new_manifest_path(&e.engine), "NEWMANIFEST");
    EnginePlan {
        engine: e.engine.clone(),
        guid: G.into(),
        app_name: "UE_5.8".into(),
        build_version: "5.8.5-2".into(),
        install_size: 200,
        install_tags: vec![],
        copy_components: true,
        is_new: false,
        changed: vec!["Engine/a".into(), "Engine/d".into()],
        removed: vec!["Engine/c".into()],
        item_id: "item58".into(),
        namespace: "ue".into(),
        old_tags: None,
    }
}

fn item(e: &Env, guid: &str) -> Value {
    read_json_value(&e.epic.manifests_dir.join(format!("{guid}.item"))).unwrap()
}

fn dat(e: &Env) -> Vec<Value> {
    read_json_value(&e.epic.launcher_installed).unwrap()["InstallationList"].as_array().unwrap().clone()
}

fn assert_engine_as_before(e: &Env) {
    assert_eq!(rd(&e.engine.join("Engine/a")).as_deref(), Some("old-a"));
    assert_eq!(rd(&e.engine.join("Engine/b")).as_deref(), Some("old-b"));
    assert_eq!(rd(&e.engine.join("Engine/c")).as_deref(), Some("old-c"));
    assert!(!e.engine.join("Engine/d").exists());
    assert_eq!(rd(&bps_dir(&e.engine).join("Engine/a")).as_deref(), Some("new-a"), "bps kept for resume");
    assert_eq!(rd(&bps_dir(&e.engine).join("Engine/d")).as_deref(), Some("new-d"));
    let it = item(e, G);
    assert_eq!(it["bIsIncompleteInstall"], false);
    assert_eq!(it["AppVersionString"], "5.8.4-1");
    assert!(!e.engine.join(".egstore/Pending").join(format!("{G}.manifest")).exists());
    assert!(!engine_journal_path(&e.engine).exists());
}

/// Fails the n-th rename (1-based).
struct FailFs(Cell<usize>, usize);
impl Fs for FailFs {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.set(self.0.get() + 1);
        if self.0.get() == self.1 {
            return Err(io::Error::from_raw_os_error(32));
        }
        std::fs::rename(from, to)
    }
}

#[test]
fn swap_and_commit_replaces_files_and_updates_epic() {
    let e = env();
    let p = plan(&e);
    let steps = Cell::new(0);
    swap_in(&RealFs, &e.epic, &p, |_, _| steps.set(steps.get() + 1)).unwrap();
    // While swapping, Epic sees an unfinished install with the Pending manifest.
    assert_eq!(item(&e, G)["bIsIncompleteInstall"], true);
    assert_eq!(rd(&e.engine.join(".egstore/Pending").join(format!("{G}.manifest"))).as_deref(), Some("NEWMANIFEST"));
    commit(&e.epic, &p).unwrap();
    assert_eq!(rd(&e.engine.join("Engine/a")).as_deref(), Some("new-a"));
    assert_eq!(rd(&e.engine.join("Engine/d")).as_deref(), Some("new-d"));
    assert_eq!(rd(&e.engine.join("Engine/b")).as_deref(), Some("old-b"));
    assert!(!e.engine.join("Engine/c").exists());
    assert!(!engine_backup_dir(&e.engine).exists());
    assert!(!bps_dir(&e.engine).exists());
    assert!(!engine_plan_path(&e.engine).exists());
    assert!(!engine_journal_path(&e.engine).exists());
    assert!(!engine_journal_path(&e.engine).parent().unwrap().exists(), "empty .easyue folder removed");
    assert_eq!(rd(&e.engine.join(".egstore").join(format!("{G}.manifest"))).as_deref(), Some("NEWMANIFEST"));
    let it = item(&e, G);
    assert_eq!(it["AppVersionString"], "5.8.5-2");
    assert_eq!(it["CompleteVersion"], "5.8.5-2");
    assert_eq!(it["InstallSize"], 200);
    assert_eq!(it["bIsIncompleteInstall"], false);
    assert!(!e.engine.join(".egstore/Pending").join(format!("{G}.manifest")).exists());
    assert_eq!(dat(&e)[0]["AppVersion"], "5.8.5-2");
    assert!(steps.get() >= 3);
    assert!(std::fs::read_dir(&e.epic.epic_backup).unwrap().count() >= 1);
}

#[test]
fn failure_mid_swap_rolls_back_and_keeps_bps() {
    for n in 1..=4 {
        let e = env();
        let p = plan(&e);
        let r = swap_in(&FailFs(Cell::new(0), n), &e.epic, &p, |_, _| {});
        assert!(r.is_err(), "rename {n}");
        assert_engine_as_before(&e);
    }
}

#[test]
fn crash_in_moving_is_rolled_back_on_recover() {
    let e = env();
    let p = plan(&e);
    save_plan(&p).unwrap();
    // Simulate a crash after a was swapped: journal 'moving', Epic marked.
    swap_in(&RealFs, &e.epic, &p, |_, _| {}).unwrap();
    write_engine_journal(&e.engine, "moving").unwrap();
    assert_eq!(recover_engine(&e.epic, &e.engine), Some("rolled_back"));
    assert_engine_as_before(&e);
}

#[test]
fn crash_in_committed_finishes_on_recover() {
    let e = env();
    let p = plan(&e);
    save_plan(&p).unwrap();
    swap_in(&RealFs, &e.epic, &p, |_, _| {}).unwrap();
    write_engine_journal(&e.engine, "committed").unwrap();
    assert_eq!(recover_engine(&e.epic, &e.engine), Some("committed"));
    assert_eq!(item(&e, G)["AppVersionString"], "5.8.5-2");
    assert_eq!(rd(&e.engine.join("Engine/a")).as_deref(), Some("new-a"));
    assert_eq!(recover_engine(&e.epic, &e.engine), None);
}

#[test]
fn commit_is_idempotent() {
    let e = env();
    let p = plan(&e);
    swap_in(&RealFs, &e.epic, &p, |_, _| {}).unwrap();
    commit(&e.epic, &p).unwrap();
    commit(&e.epic, &p).unwrap();
    assert_eq!(item(&e, G)["AppVersionString"], "5.8.5-2");
    assert_eq!(dat(&e).len(), 1);
}

#[test]
fn new_engine_commit_creates_item_and_dat() {
    let e = env();
    let root = e.d.path().join("UE_5.6");
    for copy in [true, false] {
        let _ = std::fs::remove_dir_all(&root);
        put(&bps_dir(&root).join("Engine/x"), "x");
        put(&new_manifest_path(&root), "M56");
        let guid = new_guid();
        let p = EnginePlan {
            engine: root.clone(),
            guid: guid.clone(),
            app_name: "UE_5.6".into(),
            build_version: "5.6.1-9".into(),
            install_size: 30,
            install_tags: vec!["templates".into()],
            copy_components: copy,
            is_new: true,
            changed: vec!["Engine/x".into()],
            removed: vec![],
            item_id: "item56".into(),
            namespace: "ue".into(),
            old_tags: None,
        };
        swap_in(&RealFs, &e.epic, &p, |_, _| {}).unwrap();
        assert!(!e.epic.manifests_dir.join(format!("{guid}.item")).exists(), "no Epic mark before commit for a new engine");
        commit(&e.epic, &p).unwrap();
        assert_eq!(rd(&root.join("Engine/x")).as_deref(), Some("x"));
        assert_eq!(rd(&root.join(".egstore").join(format!("{guid}.manifest"))).as_deref(), Some("M56"));
        let it = item(&e, &guid);
        let loc = root.to_string_lossy().to_string();
        assert_eq!(it["InstallationGuid"], guid.as_str());
        assert_eq!(it["InstallLocation"], loc.as_str());
        assert_eq!(it["AppName"], "UE_5.6");
        assert_eq!(it["MandatoryAppFolderName"], "UE_5.6");
        assert_eq!(it["CatalogItemId"], "item56");
        assert_eq!(it["CompleteManifestPath"], format!("{loc}\\.egstore\\{guid}.manifest"));
        assert_eq!(it["InstallTags"], json!([]));
        assert_eq!(it["InstallComponents"], if copy { json!(COMPONENTS) } else { json!([]) });
        assert_eq!(it["bIsIncompleteInstall"], false);
        assert_ne!(it["InstallSessionId"], "S");
        assert!(dat(&e).iter().any(|d| d["AppName"] == "UE_5.6" && d["InstallLocation"] == loc.as_str() && d["ItemId"] == "item56"));
        // Clean up for the next round.
        std::fs::remove_file(e.epic.manifests_dir.join(format!("{guid}.item"))).unwrap();
    }
}

#[test]
fn swap_refuses_when_bps_file_missing() {
    let e = env();
    let p = plan(&e);
    std::fs::remove_file(bps_dir(&e.engine).join("Engine/d")).unwrap();
    assert!(swap_in(&RealFs, &e.epic, &p, |_, _| {}).is_err());
    assert_eq!(rd(&e.engine.join("Engine/a")).as_deref(), Some("old-a"));
    assert_eq!(item(&e, G)["bIsIncompleteInstall"], false);
}

#[test]
fn template_is_newest_other_engine() {
    let d = tempdir().unwrap();
    for (g, app, loc) in [("A", "UE_5.7", "F:\\UE_5.7"), ("B", "UE_5.10", "F:\\UE_5.10"), ("C", "UE_5.9", "F:\\UE_5.9")] {
        write_epic_json(&d.path().join(format!("{g}.item")), &json!({"InstallationGuid": g, "AppName": app, "InstallLocation": loc, "HostInstallationGuid": ""})).unwrap();
    }
    write_epic_json(&d.path().join("P.item"), &json!({"InstallationGuid": "P", "AppName": "UE_5.99plugin", "InstallLocation": "F:\\UE_5.10", "HostInstallationGuid": "B"})).unwrap();
    let items = list_items(d.path());
    assert_eq!(engine_template_item(&items, Path::new(r"F:\UE_5.6")).unwrap().guid(), "B");
    assert_eq!(engine_template_item(&items, Path::new(r"F:\UE_5.10")).unwrap().guid(), "C");
}

/// Fails every rename from the n-th on (a file stays locked by antivirus).
struct LockedFs(Cell<usize>, usize);
impl Fs for LockedFs {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.set(self.0.get() + 1);
        if self.0.get() >= self.1 {
            return Err(io::Error::from_raw_os_error(32));
        }
        std::fs::rename(from, to)
    }
}

#[test]
fn failed_rollback_keeps_backup_and_journal_then_recovers() {
    let e = env();
    let p = plan(&e);
    save_plan(&p).unwrap();
    // Rename 1: old a -> backup, 2: new a in place, 3 (d) fails, and every rollback rename fails too.
    assert!(swap_in(&LockedFs(Cell::new(0), 3), &e.epic, &p, |_, _| {}).is_err());
    assert_eq!(rd(&engine_backup_dir(&e.engine).join("Engine/a")).as_deref(), Some("old-a"), "the only copy of old a is kept");
    assert_eq!(journal_phase(&e.engine).as_deref(), Some("moving"), "next start retries the rollback");
    assert_eq!(recover_engine(&e.epic, &e.engine), Some("rolled_back"));
    assert_engine_as_before(&e);
}

const MH: &str = "FC3994348ABE436FA086D7CDF7F980BC";
const SYM: &str = "CCBE618BE52F4E939F4699846EE0CCA9";

fn tags(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn components_after_adds_and_drops_only_proven_parts() {
    let cur = json!(["1B850664276C402C99DF100AA3929941", SYM]);
    let out = components_after(&cur, &tags(&["editor_symbols"]), &tags(&["metahuman_content"]));
    assert_eq!(out, json!(["1B850664276C402C99DF100AA3929941", MH]));
}

#[test]
fn components_after_keeps_unknown_and_avoids_duplicates() {
    let cur = json!([MH, "731B764E6A4C40329312344A2135CCB8"]);
    let out = components_after(&cur, &tags(&[]), &tags(&["metahuman_content", "ios"]));
    assert_eq!(out, json!([MH, "731B764E6A4C40329312344A2135CCB8"]));
}

#[test]
fn commit_part_change_updates_install_components() {
    let e = env();
    let mut p = plan(&e);
    p.build_version = "5.8.4-1".into();
    p.install_tags = tags(&["engine_source", "metahuman_content"]);
    p.old_tags = Some(tags(&["engine_source"]));
    commit(&e.epic, &p).unwrap();
    let it = item(&e, G);
    assert_eq!(it["InstallComponents"], json!([COMPONENTS[0], COMPONENTS[1], MH]));
}

#[test]
fn commit_update_without_part_change_keeps_components() {
    let e = env();
    commit(&e.epic, &plan(&e)).unwrap();
    assert_eq!(item(&e, G)["InstallComponents"], json!(COMPONENTS));
}
