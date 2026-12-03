use easyue_core::model::InstallTarget;
use easyue_core::plugins::{load_item_index, scan_engine_plugins};
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn marketplace(root: &Path) -> PathBuf {
    let m = root.join("Engine/Plugins/Marketplace");
    fs::create_dir_all(&m).unwrap();
    m
}

fn manifests_with_screenfade() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::copy(fixture("ScreenFade.item"), dir.path().join("ABC.item")).unwrap();
    fs::write(dir.path().join("broken.item"), "{nope").unwrap();
    dir
}

#[test]
fn fab_plugin_gets_item_metadata() {
    let engine = tempfile::tempdir().unwrap();
    let folder = marketplace(engine.path()).join("ScreenFa843b6739caa7V15");
    fs::create_dir_all(&folder).unwrap();
    fs::copy(fixture("ScreenFade.uplugin"), folder.join("ScreenFade.uplugin")).unwrap();
    let manifests = manifests_with_screenfade();
    let items = load_item_index(manifests.path());

    let plugins = scan_engine_plugins(engine.path(), &items);
    assert_eq!(plugins.len(), 1);
    let p = &plugins[0];
    assert_eq!(p.display_name, "ScreenFade Plugin");
    assert_eq!(p.version_name.as_deref(), Some("1.4.5"));
    assert!(p.is_fab);
    assert_eq!(p.catalog_item_id.as_deref(), Some("dedceb9e2b444229b10c7d389a1d0bf3"));
    assert!(p.thumbnail_url.is_some());
    assert_eq!(p.created_by.as_deref(), Some("Dry Eel Development"));
    assert_eq!(p.target, InstallTarget::Engine);
}

#[test]
fn folder_without_item_is_local() {
    let engine = tempfile::tempdir().unwrap();
    let folder = marketplace(engine.path()).join("Aura");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Aura.uplugin"), r#"{"FriendlyName":"Aura","VersionName":"0.3"}"#).unwrap();
    let plugins = scan_engine_plugins(engine.path(), &Default::default());
    assert_eq!(plugins[0].display_name, "Aura");
    assert!(!plugins[0].is_fab);
    assert_eq!(plugins[0].catalog_item_id, None);
}

#[test]
fn display_name_fallbacks() {
    let engine = tempfile::tempdir().unwrap();
    let m = marketplace(engine.path());
    fs::create_dir_all(m.join("FolderA")).unwrap();
    fs::write(m.join("FolderA/StemName.uplugin"), r#"{"VersionName":"1"}"#).unwrap();
    fs::create_dir_all(m.join("FolderB")).unwrap();
    let plugins = scan_engine_plugins(engine.path(), &Default::default());
    let names: Vec<_> = plugins.iter().map(|p| p.display_name.as_str()).collect();
    assert_eq!(names, vec!["FolderB", "StemName"]);
}

#[test]
fn broken_uplugin_does_not_drop_plugin() {
    let engine = tempfile::tempdir().unwrap();
    let folder = marketplace(engine.path()).join("Broken");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Broken.uplugin"), "{oops").unwrap();
    let plugins = scan_engine_plugins(engine.path(), &Default::default());
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].version_name, None);
}

#[test]
fn uplugin_with_bom_is_read() {
    let engine = tempfile::tempdir().unwrap();
    let folder = marketplace(engine.path()).join("Bom");
    fs::create_dir_all(&folder).unwrap();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(br#"{"FriendlyName":"Bommy","VersionName":"2.0"}"#);
    fs::write(folder.join("Bom.uplugin"), bytes).unwrap();
    let plugins = scan_engine_plugins(engine.path(), &Default::default());
    assert_eq!(plugins[0].display_name, "Bommy");
    assert_eq!(plugins[0].version_name.as_deref(), Some("2.0"));
}

#[test]
fn missing_marketplace_dir_is_empty() {
    let engine = tempfile::tempdir().unwrap();
    assert!(scan_engine_plugins(engine.path(), &Default::default()).is_empty());
}

#[test]
fn sorted_case_insensitive() {
    let engine = tempfile::tempdir().unwrap();
    let m = marketplace(engine.path());
    for n in ["beta", "Alpha", "Gamma"] {
        fs::create_dir_all(m.join(n)).unwrap();
    }
    let names: Vec<_> = scan_engine_plugins(engine.path(), &Default::default())
        .into_iter()
        .map(|p| p.display_name)
        .collect();
    assert_eq!(names, vec!["Alpha", "beta", "Gamma"]);
}
