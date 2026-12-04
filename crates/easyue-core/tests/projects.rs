use easyue_core::model::{Engine, EngineSource, ProjectSource};
use easyue_core::projects::{editor_for_engine, list_projects, parse_recent_projects, read_engine_association, resolve_engine, scan_project_folder};
use easyue_core::settings::Settings;
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn make_project(dir: &Path, name: &str, assoc: &str) -> PathBuf {
    let p = dir.join(name);
    fs::create_dir_all(&p).unwrap();
    let file = p.join(format!("{name}.uproject"));
    fs::write(&file, format!(r#"{{"FileVersion":3,"EngineAssociation":"{assoc}"}}"#)).unwrap();
    file
}

fn write_ini(lad: &Path, ver: &str, lines: &[(String, &str)]) {
    let dir = lad.join(ver).join("Saved/Config/WindowsEditor");
    fs::create_dir_all(&dir).unwrap();
    let body: String = lines
        .iter()
        .map(|(p, t)| format!("RecentlyOpenedProjectFiles=(ProjectName=\"{p}\",LastOpenTime={t})\n"))
        .collect();
    fs::write(dir.join("EditorSettings.ini"), format!("[/Script/UnrealEd.EditorSettings]\n{body}")).unwrap();
}

fn engine(id: &str, version: &str) -> Engine {
    Engine { id: id.into(), version: version.into(), path: PathBuf::from(id), editor_exe: None, source: EngineSource::Launcher }
}

#[test]
fn recent_lines_parsed() {
    let ini = fs::read_to_string(fixture("EditorSettings.ini")).unwrap();
    let recents = parse_recent_projects(&ini);
    assert_eq!(recents.len(), 3);
    assert_eq!(recents[0].0, PathBuf::from("F:/Unreal Projects/AURATEST2/AURATEST2.uproject"));
    assert_eq!(recents[0].1.as_deref(), Some("2026-12-03T07:49:07Z"));
}

#[test]
fn duplicates_across_engines_merge_newest() {
    let lad = tempfile::tempdir().unwrap();
    let projects = tempfile::tempdir().unwrap();
    let file = make_project(projects.path(), "Dup", "5.8");
    let fwd = file.to_string_lossy().replace('\\', "/");
    let upper = file.to_string_lossy().to_uppercase();
    write_ini(lad.path(), "5.7", &[(fwd, "2026.01.01-10.00.00")]);
    write_ini(lad.path(), "5.8", &[(upper, "2026.06.01-10.00.00")]);
    let list = list_projects(lad.path(), &[projects.path().to_path_buf()]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Dup");
    assert_eq!(list[0].last_opened.as_deref(), Some("2026-06-01T10:00:00Z"));
    assert_eq!(list[0].engine_association, "5.8");
}

#[test]
fn deleted_projects_hidden() {
    let lad = tempfile::tempdir().unwrap();
    write_ini(lad.path(), "5.8", &[("Z:/gone/Gone.uproject".into(), "2026.01.01-10.00.00")]);
    assert!(list_projects(lad.path(), &[]).is_empty());
}

#[test]
fn folder_scan_finds_nested_but_not_inside_projects() {
    let root = tempfile::tempdir().unwrap();
    let a = make_project(root.path(), "A", "5.8");
    let b = make_project(&root.path().join("group"), "B", "5.7");
    make_project(&root.path().join("A/Plugins"), "X", "5.8");
    make_project(&root.path().join("d1/d2/d3"), "TooDeep", "5.8");
    let mut found = scan_project_folder(root.path(), 3);
    found.sort();
    let mut expected = vec![a, b];
    expected.sort();
    assert_eq!(found, expected);
}

#[test]
fn folder_projects_appear_in_list() {
    let lad = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    make_project(root.path(), "Folder1", "5.9");
    let list = list_projects(lad.path(), &[root.path().to_path_buf()]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].source, ProjectSource::Folder);
    assert_eq!(list[0].last_opened, None);
}

#[test]
fn recent_beats_folder_for_same_project() {
    let lad = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let file = make_project(root.path(), "Both", "5.8");
    write_ini(lad.path(), "5.8", &[(file.to_string_lossy().into_owned(), "2026.02.02-02.02.02")]);
    let list = list_projects(lad.path(), &[root.path().to_path_buf()]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].source, ProjectSource::Recent);
}

#[test]
fn sort_order() {
    let lad = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let old = make_project(root.path(), "Old", "5.8");
    let new = make_project(root.path(), "New", "5.8");
    let scan = tempfile::tempdir().unwrap();
    make_project(scan.path(), "Zed", "5.8");
    make_project(scan.path(), "Abe", "5.8");
    write_ini(
        lad.path(),
        "5.8",
        &[(old.to_string_lossy().into_owned(), "2026.01.01-00.00.00"), (new.to_string_lossy().into_owned(), "2026.03.01-00.00.00")],
    );
    let names: Vec<_> =
        list_projects(lad.path(), &[root.path().to_path_buf(), scan.path().to_path_buf()]).into_iter().map(|p| p.name).collect();
    assert_eq!(names, vec!["New", "Old", "Abe", "Zed"]);
}

#[test]
fn resolve_engine_cases() {
    let mut source_build = engine("{ABC-123}", "5.6.1");
    source_build.source = EngineSource::Registry;
    let engines = vec![engine("UE_5.7", "5.7.4"), engine("UE_5.8", "5.8.4"), source_build];
    assert_eq!(resolve_engine("5.8", &engines).unwrap().id, "UE_5.8");
    assert_eq!(resolve_engine("abc-123", &engines).unwrap().id, "{ABC-123}");
    assert_eq!(resolve_engine("{abc-123}", &engines).unwrap().id, "{ABC-123}");
    assert!(resolve_engine("5.6", &engines).is_none());
    assert!(resolve_engine("5.80", &engines).is_none());
    assert!(resolve_engine("", &engines).is_none());
}

#[test]
fn resolve_engine_picks_newest_patch() {
    let engines = vec![engine("a", "5.8.2"), engine("b", "5.8.10"), engine("c", "5.8.4")];
    assert_eq!(resolve_engine("5.8", &engines).unwrap().id, "b");
}

#[test]
fn settings_roundtrip_and_broken_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub/settings.json");
    let s = Settings { project_folders: vec![PathBuf::from("F:\\Unreal Projects"), PathBuf::from("G:\\FAB")], ..Default::default() };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path), s);
    fs::write(&path, "{broken").unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
    assert_eq!(Settings::load(&dir.path().join("missing.json")), Settings::default());
}

#[test]
fn engine_association_bom_and_missing() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("g.uproject");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(br#"{"EngineAssociation":"5.8"}"#);
    fs::write(&good, bytes).unwrap();
    assert_eq!(read_engine_association(&good), "5.8");
    let bad = dir.path().join("b.uproject");
    fs::write(&bad, "{x").unwrap();
    assert_eq!(read_engine_association(&bad), "");
}

fn utf16le_with_bom(s: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for u in s.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes
}

#[test]
fn utf16_uproject_association_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("u.uproject");
    fs::write(&f, utf16le_with_bom(r#"{"Description":"Spil med æøå","EngineAssociation":"5.8"}"#)).unwrap();
    assert_eq!(read_engine_association(&f), "5.8");
}

#[test]
fn utf16_editor_settings_ini_is_read() {
    let lad = tempfile::tempdir().unwrap();
    let projects = tempfile::tempdir().unwrap();
    let file = make_project(projects.path(), "Spil_ø", "5.8");
    let dir = lad.path().join("5.8/Saved/Config/WindowsEditor");
    fs::create_dir_all(&dir).unwrap();
    let ini = format!(
        "[/Script/UnrealEd.EditorSettings]\r\nRecentlyOpenedProjectFiles=(ProjectName=\"{}\",LastOpenTime=2026.12.03-13.39.29)\r\n",
        file.to_string_lossy()
    );
    fs::write(dir.join("EditorSettings.ini"), utf16le_with_bom(&ini)).unwrap();
    let list = list_projects(lad.path(), &[projects.path().to_path_buf()]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "Spil_ø");
}

#[test]
fn only_chosen_folders_are_listed() {
    // Recently opened projects outside the chosen folders are not shown;
    // the ini only supplies "last opened" for projects inside them.
    let lad = tempfile::tempdir().unwrap();
    let chosen = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let inside = make_project(chosen.path(), "Inside", "5.8");
    let outside = make_project(elsewhere.path(), "Outside", "5.8");
    write_ini(
        lad.path(),
        "5.8",
        &[(inside.to_string_lossy().into_owned(), "2026.05.05-05.05.05"), (outside.to_string_lossy().into_owned(), "2026.06.06-06.06.06")],
    );
    let list = list_projects(lad.path(), &[chosen.path().to_path_buf()]);
    let names: Vec<_> = list.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Inside"]);
    assert_eq!(list[0].last_opened.as_deref(), Some("2026-05-05T05:05:05Z"));
    assert!(list_projects(lad.path(), &[]).is_empty(), "no folders chosen: no projects");
}

#[test]
fn editor_for_engine_matches_folder_case_and_slashes() {
    let mut e = engine("F:/UE_5.8", "5.8.4");
    e.editor_exe = Some(PathBuf::from("F:/UE_5.8/Engine/Binaries/Win64/UnrealEditor.exe"));
    let engines = vec![engine("F:/UE_5.7", "5.7.4"), e];
    assert_eq!(editor_for_engine(&engines, Path::new(r"f:\ue_5.8\")), Some(PathBuf::from("F:/UE_5.8/Engine/Binaries/Win64/UnrealEditor.exe")));
    assert_eq!(editor_for_engine(&engines, Path::new("F:/UE_5.7")), None, "no exe");
    assert_eq!(editor_for_engine(&engines, Path::new("F:/UE_5.9")), None, "unknown");
}
