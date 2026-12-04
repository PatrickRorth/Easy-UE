use easyue_core::fab_updates::LibraryVersion;
use easyue_core::project_add::*;
use std::path::{Path, PathBuf};

fn ver(id: &str, ue: &[&str], windows: bool) -> LibraryVersion {
    LibraryVersion {
        artifact_id: id.into(),
        engine_versions: ue.iter().map(|s| s.to_string()).collect(),
        builds: vec![(if windows { "Windows" } else { "Mac" }.into(), "1".into())],
    }
}

fn write(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn rels(v: &[&str]) -> Vec<PathBuf> {
    v.iter().map(PathBuf::from).collect()
}

fn record(project: &Path) -> ProjectAddRecord {
    ProjectAddRecord {
        project: project.to_path_buf(),
        asset_id: "asset1".into(),
        title: "Pack".into(),
        build_version: "1.0".into(),
        state: String::new(),
        files: vec![],
        added_at: "2026-12-04T00:00:00Z".into(),
    }
}

#[test]
fn protected_paths() {
    assert!(is_protected(Path::new(r"G:\FAB\Proj\Proj.uproject")));
    assert!(is_protected(Path::new("g:/fab")));
    assert!(is_protected(Path::new(r"G:\fab\")));
    assert!(!is_protected(Path::new(r"G:\FABULOUS\x")));
    assert!(!is_protected(Path::new(r"D:\Projects\FAB\x")));
}

#[test]
fn pick_newest_not_above_project() {
    let v = vec![ver("a54", &["UE_5.4"], true), ver("a56", &["UE_5.6"], true)];
    assert_eq!(pick_version(&v, Some("5.5")).unwrap().artifact_id, "a54");
}

#[test]
fn pick_multi_version_entry_matches() {
    let v = vec![ver("all", &["UE_5.1", "UE_5.2", "UE_5.3"], true), ver("a58", &["UE_5.8"], true)];
    assert_eq!(pick_version(&v, Some("5.4")).unwrap().artifact_id, "all");
}

#[test]
fn pick_oldest_above_when_none_below() {
    let v = vec![ver("a58", &["UE_5.8"], true), ver("a56", &["UE_5.6"], true)];
    assert_eq!(pick_version(&v, Some("5.4")).unwrap().artifact_id, "a56");
}

#[test]
fn pick_skips_versions_without_windows() {
    let v = vec![ver("mac58", &["UE_5.8"], false), ver("win_only", &["UE_5.7"], true)];
    assert_eq!(pick_version(&v, Some("5.8")).unwrap().artifact_id, "win_only");
}

#[test]
fn pick_unknown_project_takes_newest() {
    let v = vec![ver("a54", &["UE_5.4"], true), ver("a58", &["UE_5.8"], true)];
    assert_eq!(pick_version(&v, None).unwrap().artifact_id, "a58");
}

#[test]
fn pick_compares_numbers_not_text() {
    let v = vec![ver("a59", &["UE_5.9"], true), ver("a510", &["UE_5.10"], true)];
    assert_eq!(pick_version(&v, Some("5.10")).unwrap().artifact_id, "a510");
}

#[test]
fn fits_exact_major_minor() {
    let v = ver("x", &["UE_5.4", "UE_5.5"], true);
    assert!(fits(&v, "5.5"));
    assert!(!fits(&v, "5.6"));
}

#[test]
fn plan_new_files_are_copied() {
    let (s, p) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    write(s.path(), "Content/P/b.uasset", "b");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset", "Content/P/b.uasset"]), p.path()).unwrap();
    assert_eq!(plan.copy.len(), 2);
    assert_eq!(plan.skipped, 0);
}

#[test]
fn plan_identical_file_is_skipped() {
    let (s, p) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    write(p.path(), "Content/P/a.uasset", "a");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset"]), p.path()).unwrap();
    assert_eq!(plan.copy.len(), 0);
    assert_eq!(plan.skipped, 1);
}

#[test]
fn plan_different_file_is_conflict_and_lists_all() {
    let (s, p) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    for f in ["Content/P/a.uasset", "Content/P/b.uasset", "Content/P/c.uasset"] {
        write(s.path(), f, "new");
    }
    write(p.path(), "Content/P/a.uasset", "old");
    write(p.path(), "Content/P/b.uasset", "old");
    let r = plan_add(s.path(), &rels(&["Content/P/a.uasset", "Content/P/b.uasset", "Content/P/c.uasset"]), p.path());
    assert!(matches!(r, Err(AddError::Conflict(v)) if v.len() == 2));
}

#[test]
fn commit_copies_and_records_done() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    let adds = d.path().join("project-adds.json");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset"]), p.path()).unwrap();
    commit_add(s.path(), p.path(), &plan, record(p.path()), &adds).unwrap();
    assert_eq!(std::fs::read_to_string(p.path().join("Content/P/a.uasset")).unwrap(), "a");
    let list = ProjectAdds::load(&adds);
    assert_eq!(list.adds.len(), 1);
    assert_eq!(list.adds[0].state, "done");
    assert_eq!(list.adds[0].files.len(), 1);
    assert!(list.has(p.path(), "asset1"));
    assert!(!list.has(p.path(), "asset2"));
}

#[test]
fn commit_never_overwrites_file_created_meanwhile() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    write(s.path(), "Content/P/b.uasset", "b");
    let adds = d.path().join("project-adds.json");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset", "Content/P/b.uasset"]), p.path()).unwrap();
    write(p.path(), "Content/P/b.uasset", "user");
    assert!(commit_add(s.path(), p.path(), &plan, record(p.path()), &adds).is_err());
    assert_eq!(std::fs::read_to_string(p.path().join("Content/P/b.uasset")).unwrap(), "user");
    assert!(!p.path().join("Content/P/a.uasset").exists());
    assert!(ProjectAdds::load(&adds).adds.is_empty());
}

#[test]
fn recover_deletes_only_matching_hash() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    write(s.path(), "Content/P/b.uasset", "b");
    let adds = d.path().join("project-adds.json");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset", "Content/P/b.uasset"]), p.path()).unwrap();
    // Simulate a crash mid-copy: record in "adding", both files present, one changed by the user.
    let mut r = record(p.path());
    r.state = "adding".into();
    r.files = plan.copy.clone();
    ProjectAdds { adds: vec![r] }.save(&adds).unwrap();
    write(p.path(), "Content/P/a.uasset", "a");
    write(p.path(), "Content/P/b.uasset", "changed");
    assert_eq!(recover_adds(&adds), 1);
    assert!(!p.path().join("Content/P/a.uasset").exists());
    assert_eq!(std::fs::read_to_string(p.path().join("Content/P/b.uasset")).unwrap(), "changed");
    assert!(ProjectAdds::load(&adds).adds.is_empty());
}

#[test]
fn recover_keeps_done_records() {
    let d = tempfile::tempdir().unwrap();
    let adds = d.path().join("project-adds.json");
    let mut r = record(d.path());
    r.state = "done".into();
    ProjectAdds { adds: vec![r] }.save(&adds).unwrap();
    assert_eq!(recover_adds(&adds), 0);
    assert_eq!(ProjectAdds::load(&adds).adds.len(), 1);
}

#[test]
fn pack_version_label_for_project() {
    let v = ver("x", &["UE_5.1", "UE_5.4"], true);
    assert_eq!(pack_version_label(&v, Some("5.8")).as_deref(), Some("5.4"));
    assert_eq!(pack_version_label(&v, Some("5.0")).as_deref(), Some("5.1"));
    assert_eq!(pack_version_label(&v, None).as_deref(), Some("5.4"));
}

#[test]
fn protected_extended_and_unc_forms() {
    assert!(is_protected(Path::new(r"\\?\G:\FAB\X\X.uproject")));
    assert!(is_protected(Path::new(r"\\?\UNC\localhost\g$\FAB\X")));
    assert!(is_protected(Path::new(r"\\localhost\g$\FAB\X\X.uproject")));
    assert!(is_protected(Path::new(r"\\127.0.0.1\G$\fab")));
}

#[cfg(windows)]
#[test]
fn protected_through_junction() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("FAB");
    std::fs::create_dir_all(root.join("Proj")).unwrap();
    let link = d.path().join("Link");
    let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&root).output().unwrap().status.success();
    assert!(ok, "mklink /J failed");
    assert!(is_protected_under(&link.join("Proj"), &root));
    assert!(is_protected_under(&link.join("Proj").join("New.uproject"), &root));
    assert!(!is_protected_under(d.path(), &root));
}

#[test]
fn commit_refuses_already_added() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    let adds = d.path().join("project-adds.json");
    let mut r = record(p.path());
    r.state = "done".into();
    ProjectAdds { adds: vec![r] }.save(&adds).unwrap();
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset"]), p.path()).unwrap();
    assert!(matches!(commit_add(s.path(), p.path(), &plan, record(p.path()), &adds), Err(AddError::AlreadyAdded)));
    assert!(!p.path().join("Content/P/a.uasset").exists());
}

#[test]
fn copy_failing_partway_rolls_back() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    write(s.path(), "Content/P/b.uasset", "b");
    let adds = d.path().join("project-adds.json");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset", "Content/P/b.uasset"]), p.path()).unwrap();
    std::fs::remove_file(s.path().join("Content/P/b.uasset")).unwrap();
    assert!(commit_add(s.path(), p.path(), &plan, record(p.path()), &adds).is_err());
    assert!(!p.path().join("Content/P/a.uasset").exists());
    assert!(!p.path().join("Content/P/b.uasset").exists());
    assert!(!p.path().join("Content/P/b.uasset.easyue-part").exists());
    assert!(ProjectAdds::load(&adds).adds.is_empty());
}

#[test]
fn recover_deletes_half_written_part_files() {
    let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let adds = d.path().join("project-adds.json");
    let mut r = record(p.path());
    r.state = "adding".into();
    r.files = vec![AddFile { rel: PathBuf::from("Content/P/a.uasset"), sha1: "00".into() }];
    ProjectAdds { adds: vec![r] }.save(&adds).unwrap();
    write(p.path(), "Content/P/a.uasset.easyue-part", "half");
    assert_eq!(recover_adds(&adds), 1);
    assert!(!p.path().join("Content/P/a.uasset.easyue-part").exists());
}

#[test]
fn commit_leaves_no_part_files() {
    let (s, p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(s.path(), "Content/P/a.uasset", "a");
    let plan = plan_add(s.path(), &rels(&["Content/P/a.uasset"]), p.path()).unwrap();
    commit_add(s.path(), p.path(), &plan, record(p.path()), &d.path().join("x.json")).unwrap();
    assert!(!p.path().join("Content/P/a.uasset.easyue-part").exists());
}

#[test]
fn commit_refuses_protected_project() {
    let s = tempfile::tempdir().unwrap();
    let plan = AddPlan { copy: vec![], skipped: 0 };
    let d = tempfile::tempdir().unwrap();
    let r = commit_add(s.path(), Path::new(r"G:\FAB\Proj"), &plan, record(Path::new(r"G:\FAB\Proj")), &d.path().join("x.json"));
    assert!(matches!(r, Err(AddError::Protected)));
}

#[test]
fn project_target_rules() {
    use easyue_core::project_add::project_target;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("Taken")).unwrap();
    assert_eq!(project_target(dir.path(), "  My Game ").unwrap(), dir.path().join("My Game"));
    assert!(project_target(dir.path(), "Taken").is_err());
    assert!(project_target(dir.path(), "").is_err());
    assert!(project_target(dir.path(), "a/b").is_err());
    assert!(project_target(dir.path(), "CON").is_err());
    assert!(project_target(dir.path(), "x.").is_err());
    assert!(project_target(std::path::Path::new(r"G:\FAB\Stuff"), "New").is_err());
}
