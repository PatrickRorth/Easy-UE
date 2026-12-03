use easyue_core::engine_updates::{installable_engines, RemoteBuild};
use easyue_core::engines::LauncherEntry;
use easyue_core::install_folder::*;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn engines() -> Vec<PathBuf> {
    vec![PathBuf::from(r"F:\UE_5.8")]
}

#[test]
fn gfab_is_forbidden() {
    assert_eq!(check_install_folder(Path::new(r"G:\FAB\UE_5.6"), &engines(), &[]), Err(FolderError::Forbidden));
    assert_eq!(check_install_folder(Path::new(r"g:\fab"), &engines(), &[]), Err(FolderError::Forbidden));
    assert_eq!(check_install_folder(Path::new(r"G:\"), &engines(), &[]), Err(FolderError::Forbidden), "a folder above G:\\FAB contains it");
}

#[test]
fn drive_root_refused() {
    assert_eq!(check_install_folder(Path::new(r"F:\"), &[], &[]), Err(FolderError::DriveRoot));
    assert_eq!(check_install_folder(Path::new("F:"), &[], &[]), Err(FolderError::DriveRoot));
}

#[test]
fn non_empty_refused() {
    let d = tempdir().unwrap();
    std::fs::write(d.path().join("x"), "1").unwrap();
    assert_eq!(check_install_folder(d.path(), &[], &[]), Err(FolderError::NotEmpty));
}

#[test]
fn missing_folder_ok() {
    let d = tempdir().unwrap();
    assert_eq!(check_install_folder(&d.path().join("UE_5.6"), &[], &[]), Ok(()));
    let empty = d.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert_eq!(check_install_folder(&empty, &[], &[]), Ok(()));
}

#[test]
fn inside_engine_refused() {
    assert_eq!(check_install_folder(Path::new(r"F:\UE_5.8\sub"), &engines(), &[]), Err(FolderError::InsideEngine));
    assert_eq!(check_install_folder(Path::new(r"F:\UE_5.8"), &engines(), &[]), Err(FolderError::InsideEngine));
    assert_eq!(check_install_folder(Path::new(r"F:\UE_5.80"), &engines(), &[]), Ok(()));
}

#[test]
fn inside_project_refused() {
    let p = vec![PathBuf::from(r"D:\Projects")];
    assert_eq!(check_install_folder(Path::new(r"D:\Projects\UE_5.6"), &[], &p), Err(FolderError::InsideProject));
    assert_eq!(check_install_folder(Path::new(r"D:\Other\UE_5.6"), &[], &p), Ok(()));
}

#[test]
fn default_folder_on_newest_engine_drive() {
    assert_eq!(default_install_folder(Some(Path::new(r"F:\UE_5.8")), "UE_5.6"), PathBuf::from(r"F:\UE_5.6"));
    assert_eq!(default_install_folder(None, "UE_5.6"), PathBuf::from(r"C:\Program Files\Epic Games\UE_5.6"));
}

fn rb(app: &str, build: &str) -> RemoteBuild {
    RemoteBuild { app_name: app.into(), namespace: "ue".into(), build_version: build.into() }
}

#[test]
fn installable_includes_older_not_installed() {
    let installed = vec![LauncherEntry {
        install_location: PathBuf::from(r"F:\UE_5.8"),
        app_name: "UE_5.8".into(),
        app_version: "5.8.4-1+++UE5+Release-5.8-Windows".into(),
        namespace_id: "ue".into(),
        item_id: String::new(),
        artifact_id: "UE_5.8".into(),
    }];
    let remote = vec![
        rb("UE_5.6", "5.6.1-2+++UE5+Release-5.6-Windows"),
        rb("UE_5.7", "5.7.4-3+++UE5+Release-5.7-Windows"),
        rb("UE_5.8", "5.8.4-1+++UE5+Release-5.8-Windows"),
        rb("UE_5.9", "5.9.0-4+++UE5+Dev-Main-Windows"),
    ];
    let v: Vec<String> = installable_engines(&installed, &remote).into_iter().map(|n| n.app_name).collect();
    assert_eq!(v, ["UE_5.7", "UE_5.6"]);
}

#[test]
fn delete_refuses_non_engine_paths() {
    let d = tempdir().unwrap();
    let eng = d.path().join("UE_5.6");
    std::fs::create_dir_all(eng.join("Engine/Build")).unwrap();
    let dat = |p: &Path| vec![LauncherEntry { install_location: p.to_path_buf(), app_name: "UE_5.6".into(), app_version: String::new(), namespace_id: "ue".into(), item_id: String::new(), artifact_id: "UE_5.6".into() }];
    assert!(delete_target_ok(Path::new(r"F:\"), &dat(Path::new(r"F:\")), None).is_err());
    assert!(delete_target_ok(Path::new(r"G:\FAB\UE_5.8"), &dat(Path::new(r"G:\FAB\UE_5.8")), Some("installing")).is_err());
    assert!(delete_target_ok(&eng, &dat(&eng), None).is_err(), "no Build.version");
    std::fs::write(eng.join("Engine/Build/Build.version"), "{}").unwrap();
    assert!(delete_target_ok(&eng, &[], None).is_err(), "not in .dat");
}

#[test]
fn delete_accepts_registered_engine() {
    let d = tempdir().unwrap();
    let eng = d.path().join("UE_5.6");
    std::fs::create_dir_all(eng.join("Engine/Build")).unwrap();
    std::fs::write(eng.join("Engine/Build/Build.version"), "{}").unwrap();
    let dat = vec![LauncherEntry { install_location: eng.clone(), app_name: "UE_5.6".into(), app_version: String::new(), namespace_id: "ue".into(), item_id: String::new(), artifact_id: "UE_5.6".into() }];
    assert!(delete_target_ok(&eng, &dat, None).is_ok());
}

#[test]
fn delete_retry_accepted_when_state_deleting() {
    let d = tempdir().unwrap();
    let eng = d.path().join("UE_5.6");
    std::fs::create_dir_all(&eng).unwrap();
    assert!(delete_target_ok(&eng, &[], Some("deleting")).is_ok());
}

#[test]
fn delete_accepts_half_install() {
    let d = tempdir().unwrap();
    let eng = d.path().join("UE_5.6");
    std::fs::create_dir_all(&eng).unwrap();
    assert!(delete_target_ok(&eng, &[], Some("installing")).is_ok());
    assert!(delete_target_ok(&eng, &[], Some("installed")).is_err(), "installed engines need the .dat proof");
}

#[test]
fn delete_tree_removes_files_and_reports_bytes() {
    let d = tempdir().unwrap();
    let root = d.path().join("UE_5.6");
    std::fs::create_dir_all(root.join("Engine/Binaries")).unwrap();
    std::fs::write(root.join("Engine/Binaries/a.dll"), vec![0u8; 100]).unwrap();
    std::fs::write(root.join("b.txt"), vec![0u8; 20]).unwrap();
    let ro = root.join("ro.txt");
    std::fs::write(&ro, "x").unwrap();
    let mut perm = std::fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&ro, perm).unwrap();
    assert_eq!(tree_size(&root), 121);
    let mut seen = 0u64;
    delete_tree(&root, |b| seen += b).unwrap();
    assert_eq!(seen, 121);
    assert!(!root.exists());
}

#[cfg(windows)]
#[test]
fn delete_never_follows_junction() {
    let d = tempdir().unwrap();
    let outside = d.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "precious").unwrap();
    let root = d.path().join("UE_5.6");
    std::fs::create_dir_all(&root).unwrap();
    let link = root.join("link");
    let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&outside).output().unwrap().status.success();
    assert!(ok, "mklink /J failed");
    assert_eq!(tree_size(&root), 0, "size never counts through a junction");
    delete_tree(&root, |_| {}).unwrap();
    assert!(!root.exists());
    assert_eq!(std::fs::read_to_string(outside.join("keep.txt")).unwrap(), "precious");
}

#[test]
fn delete_tree_of_missing_folder_is_done() {
    // A retry after the folder was already removed continues with Epic's records.
    let d = tempdir().unwrap();
    assert!(delete_tree(&d.path().join("UE_5.6"), |_| {}).is_ok());
}
