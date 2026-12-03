use easyue_core::engines::LauncherEntry;
use easyue_core::fab_updates::{changelist, FAB_NAMESPACE};
use easyue_core::installed::{effective_entries, overlay_plugins, plugin_dir, InstalledEntry, InstalledList};
use easyue_core::model::{InstallTarget, Plugin};
use std::path::{Path, PathBuf};

fn entry(engine: &str, folder: &str, build: &str) -> InstalledEntry {
    InstalledEntry {
        engine_path: PathBuf::from(engine),
        folder: folder.into(),
        artifact_id: folder.into(),
        asset_id: "asset".into(),
        namespace: FAB_NAMESPACE.into(),
        title: "ScreenFade Plugin".into(),
        build_version: build.into(),
        previous_build_version: None,
        installed_at: "2026-12-03T15:00:00Z".into(),
        has_backup: true,
    }
}

fn launcher(engine: &str, artifact: &str, ver: &str) -> LauncherEntry {
    LauncherEntry {
        install_location: PathBuf::from(engine),
        app_name: artifact.into(),
        app_version: ver.into(),
        namespace_id: FAB_NAMESPACE.into(),
        item_id: "item".into(),
        artifact_id: artifact.into(),
    }
}

#[test]
fn own_newer_build_wins_over_launcher() {
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-61091793+++UE5")] };
    let l = vec![launcher("F:\\UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-55836734+++UE5")];
    let e = effective_entries(&l, &own, |_| true);
    assert_eq!(e.len(), 1);
    assert_eq!(changelist(&e[0].app_version), Some(61091793));
    assert_eq!(e[0].item_id, "item", "launcher fields are kept");
}

#[test]
fn launcher_newer_build_wins_over_own() {
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-55836734+++UE5")] };
    let l = vec![launcher("F:\\UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-61091793+++UE5")];
    let e = effective_entries(&l, &own, |_| true);
    assert_eq!(e.len(), 1);
    assert_eq!(changelist(&e[0].app_version), Some(61091793));
}

#[test]
fn own_only_entry_is_added_as_fab() {
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "NewPlug", "5.8.0-100+++UE5")] };
    let e = effective_entries(&[], &own, |_| true);
    assert_eq!(e.len(), 1);
    assert_eq!((e[0].artifact_id.as_str(), e[0].namespace_id.as_str()), ("NewPlug", FAB_NAMESPACE));
    assert_eq!(e[0].install_location, PathBuf::from("F:/UE_5.8"));
}

#[test]
fn own_entry_with_missing_folder_is_ignored() {
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "Gone", "5.8.0-100+++UE5")] };
    assert!(effective_entries(&[], &own, |_| false).is_empty());
    // A launcher entry stays, but the own (missing) build does not override it.
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "A", "5.8.0-900+++UE5")] };
    let e = effective_entries(&[launcher("F:/UE_5.8", "A", "5.8.0-100+++UE5")], &own, |_| false);
    assert_eq!(changelist(&e[0].app_version), Some(100));
}

#[test]
fn exists_is_asked_about_the_plugin_folder() {
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "NewPlug", "5.8.0-100+++UE5")] };
    let want = plugin_dir(Path::new("F:/UE_5.8"), "NewPlug");
    assert_eq!(effective_entries(&[], &own, |p| p == want).len(), 1);
}

#[test]
fn list_roundtrip_upsert_is_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("sub/installed.json");
    let mut list = InstalledList::default();
    list.upsert(entry("F:/UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-1+++UE5"));
    list.upsert(entry("f:\\ue_5.8\\", "screenfa843b6739caa7v15", "5.8.0-2+++UE5"));
    assert_eq!(list.entries.len(), 1);
    assert_eq!(list.entries[0].build_version, "5.8.0-2+++UE5");
    assert!(list.get(Path::new("F:\\UE_5.8"), "ScreenFa843b6739caa7V15").is_some());
    list.save(&p).unwrap();
    assert_eq!(InstalledList::load(&p), list);
    list.remove(Path::new("F:/UE_5.8"), "SCREENFA843B6739CAA7V15");
    assert!(list.entries.is_empty());
    std::fs::write(&p, "{broken").unwrap();
    assert_eq!(InstalledList::load(&p), InstalledList::default());
}

#[test]
fn overlay_sets_title_version_and_undo() {
    let mut plugins = vec![Plugin {
        folder_name: "screenfa843b6739caa7v15".into(),
        display_name: "ScreenFade".into(),
        version_name: Some("2.0.0".into()),
        app_version: None,
        catalog_item_id: None,
        is_fab: false,
        thumbnail_url: None,
        created_by: None,
        path: PathBuf::from("F:/UE_5.8/Engine/Plugins/Marketplace/ScreenFa843b6739caa7V15"),
        target: InstallTarget::Engine,
        can_undo: false,
    }];
    let own = InstalledList { entries: vec![entry("F:/UE_5.8", "ScreenFa843b6739caa7V15", "5.8.0-61091793+++UE5")] };
    overlay_plugins(&mut plugins, Path::new("F:\\UE_5.8"), &own);
    assert_eq!(plugins[0].display_name, "ScreenFade Plugin");
    assert_eq!(plugins[0].app_version.as_deref(), Some("5.8.0-61091793+++UE5"));
    assert!(plugins[0].is_fab && plugins[0].can_undo);
    // Other engines are not touched.
    let mut other = plugins.clone();
    other[0].can_undo = false;
    overlay_plugins(&mut other, Path::new("F:\\UE_5.7"), &own);
    assert!(!other[0].can_undo);
}

#[test]
fn save_is_atomic_and_broken_file_is_kept() {
    // Review I7.
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("installed.json");
    let mut list = InstalledList::default();
    list.upsert(entry("F:/UE_5.8", "A", "5.8.0-1+++UE5"));
    list.save(&p).unwrap();
    list.save(&p).unwrap();
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["installed.json"], "no temp files left");
    std::fs::write(&p, "{broken").unwrap();
    assert_eq!(InstalledList::load(&p), InstalledList::default());
    assert_eq!(std::fs::read_to_string(dir.path().join("installed.json.bad")).unwrap(), "{broken");
}
