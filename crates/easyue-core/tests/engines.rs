use easyue_core::engines::{discover_engines, read_build_version, read_launcher_installed, LauncherEntry};
use easyue_core::model::EngineSource;
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn entry(loc: &Path, app: &str, ns: &str, ver: &str) -> LauncherEntry {
    LauncherEntry {
        install_location: loc.to_path_buf(),
        app_name: app.into(),
        app_version: ver.into(),
        namespace_id: ns.into(),
        item_id: String::new(),
        artifact_id: String::new(),
    }
}

fn make_engine_root(dir: &Path, version: Option<(u32, u32, u32)>, with_exe: bool) {
    let build = dir.join("Engine/Build");
    fs::create_dir_all(&build).unwrap();
    if let Some((a, b, c)) = version {
        fs::write(
            build.join("Build.version"),
            format!(r#"{{"MajorVersion":{a},"MinorVersion":{b},"PatchVersion":{c}}}"#),
        )
        .unwrap();
    }
    if with_exe {
        let bin = dir.join("Engine/Binaries/Win64");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("UnrealEditor.exe"), b"").unwrap();
    }
}

#[test]
fn launcher_entries_are_parsed() {
    let entries = read_launcher_installed(&fixture("LauncherInstalled.dat"));
    let ue58 = entries.iter().find(|e| e.app_name == "UE_5.8").expect("UE_5.8 entry");
    assert_eq!(ue58.install_location, PathBuf::from("F:\\UE_5.8"));
    assert_eq!(ue58.namespace_id, "ue");
}

#[test]
fn bom_and_garbage_are_tolerated() {
    let dir = tempfile::tempdir().unwrap();
    let bom = dir.path().join("bom.dat");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(fs::read(fixture("LauncherInstalled.dat")).unwrap().as_slice());
    fs::write(&bom, bytes).unwrap();
    assert!(!read_launcher_installed(&bom).is_empty());

    let bad = dir.path().join("bad.dat");
    fs::write(&bad, "{not json").unwrap();
    assert!(read_launcher_installed(&bad).is_empty());

    assert!(read_launcher_installed(&dir.path().join("missing.dat")).is_empty());
}

#[test]
fn build_version_reads_patch() {
    let dir = tempfile::tempdir().unwrap();
    make_engine_root(dir.path(), Some((5, 8, 4)), false);
    assert_eq!(read_build_version(dir.path()), Some("5.8.4".to_string()));
}

#[test]
fn only_ue_namespace_entries_become_engines() {
    let loc = Path::new("Z:\\nope\\UE_5.8");
    let entries = vec![
        entry(loc, "UE_5.8", "ue", "5.8.4-1+++UE5+Release-5.8-Windows"),
        entry(loc, "FabPlugin_5.8", "ue", "5.8.0-1"),
        entry(loc, "ScreenFa843b6739caa7V15", "89efe5924d3d467c839449ab6ab52e7f", "5.8.0-1"),
    ];
    let engines = discover_engines(&entries, &[]);
    assert_eq!(engines.len(), 1);
    assert_eq!(engines[0].id, "UE_5.8");
    assert_eq!(engines[0].source, EngineSource::Launcher);
}

#[test]
fn version_falls_back_to_app_version() {
    let dir = tempfile::tempdir().unwrap();
    make_engine_root(dir.path(), None, false);
    let entries = vec![entry(dir.path(), "UE_5.8", "ue", "5.8.4-58902052+++UE5+Release-5.8-Windows")];
    assert_eq!(discover_engines(&entries, &[])[0].version, "5.8.4");
}

#[test]
fn build_version_wins_over_app_version() {
    let dir = tempfile::tempdir().unwrap();
    make_engine_root(dir.path(), Some((5, 8, 5)), false);
    let entries = vec![entry(dir.path(), "UE_5.8", "ue", "5.8.4-1")];
    assert_eq!(discover_engines(&entries, &[])[0].version, "5.8.5");
}

#[test]
fn registry_and_launcher_dedupe_on_path() {
    let entries = vec![entry(Path::new("F:/UE_5.8"), "UE_5.8", "ue", "5.8.4-1")];
    let registry = vec![("{ABC-123}".to_string(), PathBuf::from("f:\\ue_5.8\\"))];
    let engines = discover_engines(&entries, &registry);
    assert_eq!(engines.len(), 1);
    assert_eq!(engines[0].source, EngineSource::Launcher);
}

#[test]
fn registry_only_engine_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    make_engine_root(dir.path(), Some((5, 6, 1)), true);
    let registry = vec![("{ABC-123}".to_string(), dir.path().to_path_buf())];
    let engines = discover_engines(&[], &registry);
    assert_eq!(engines.len(), 1);
    assert_eq!(engines[0].id, "{ABC-123}");
    assert_eq!(engines[0].version, "5.6.1");
    assert_eq!(engines[0].source, EngineSource::Registry);
}

#[test]
fn editor_exe_found_when_present() {
    let with = tempfile::tempdir().unwrap();
    make_engine_root(with.path(), Some((5, 8, 4)), true);
    let without = tempfile::tempdir().unwrap();
    make_engine_root(without.path(), Some((5, 7, 4)), false);
    let engines = discover_engines(
        &[
            entry(with.path(), "UE_5.8", "ue", "5.8.4-1"),
            entry(without.path(), "UE_5.7", "ue", "5.7.4-1"),
        ],
        &[],
    );
    let e58 = engines.iter().find(|e| e.id == "UE_5.8").unwrap();
    let e57 = engines.iter().find(|e| e.id == "UE_5.7").unwrap();
    assert_eq!(e58.editor_exe, Some(with.path().join("Engine/Binaries/Win64/UnrealEditor.exe")));
    assert_eq!(e57.editor_exe, None);
}

#[test]
fn try_read_launcher_installed_fails_on_missing_or_broken() {
    let dir = tempfile::tempdir().unwrap();
    assert!(easyue_core::engines::try_read_launcher_installed(&dir.path().join("missing.dat")).is_none());
    let broken = dir.path().join("broken.dat");
    std::fs::write(&broken, "{\"InstallationList\": [").unwrap();
    assert!(easyue_core::engines::try_read_launcher_installed(&broken).is_none());
    let ok = dir.path().join("ok.dat");
    std::fs::write(&ok, r#"{"InstallationList":[]}"#).unwrap();
    assert_eq!(easyue_core::engines::try_read_launcher_installed(&ok), Some(vec![]));
}
