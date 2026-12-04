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
