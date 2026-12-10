use easyue_core::fab_updates::FAB_NAMESPACE;
use easyue_core::installed::{plugin_dir, InstalledEntry, InstalledList};
use easyue_core::swap::{
    backup_bytes, backup_dir, backup_prev_dir, commit_install, keep_current, journal_path, new_staging_dir, recover, undo, undo_tmp_dir, work_dir, Fs, RealFs,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const F: &str = "ScreenFa843b6739caa7V15";

fn mk_plugin(dir: &Path, marker: &str) {
    fs::create_dir_all(dir.join("Binaries")).unwrap();
    fs::write(dir.join("marker.txt"), marker).unwrap();
}

fn marker(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join("marker.txt")).ok()
}

fn entry(engine: &Path, build: &str, prev: Option<&str>) -> InstalledEntry {
    InstalledEntry {
        engine_path: engine.to_path_buf(),
        folder: F.into(),
        artifact_id: F.into(),
        asset_id: "a".into(),
        namespace: FAB_NAMESPACE.into(),
        title: "ScreenFade Plugin".into(),
        build_version: build.into(),
        previous_build_version: prev.map(str::to_string),
        installed_at: "t".into(),
        has_backup: false,
    }
}

fn staging(engine: &Path, m: &str) -> PathBuf {
    let s = new_staging_dir(engine, F);
    mk_plugin(&s, m);
    s
}

struct Setup {
    _dir: tempfile::TempDir,
    engine: PathBuf,
    list_path: PathBuf,
    list: InstalledList,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let engine = dir.path().join("UE_5.8");
    let list_path = dir.path().join("appdata/installed.json");
    fs::create_dir_all(&engine).unwrap();
    Setup { engine, list_path, list: InstalledList::default(), _dir: dir }
}

fn install(s: &mut Setup, m: &str, build: &str, prev: Option<&str>) {
    let st = staging(&s.engine, m);
    commit_install(&RealFs, &s.engine, &st, entry(&s.engine, build, prev), &mut s.list, &s.list_path).unwrap();
    assert!(!st.exists(), "staging moved");
}

#[test]
fn paths_live_outside_engine_plugins() {
    let e = Path::new(r"F:\UE_5.8");
    assert_eq!(work_dir(e), e.join(".easyue"));
    assert!(new_staging_dir(e, F).starts_with(e.join(".easyue").join("staging")));
    assert_eq!(backup_dir(e, F), e.join(".easyue").join("backup").join(F));
    assert_eq!(backup_prev_dir(e, F), e.join(".easyue").join("backup-prev").join(F));
    assert_eq!(undo_tmp_dir(e, F), e.join(".easyue").join("undo-tmp").join(F));
    assert_eq!(journal_path(e), e.join(".easyue").join("journal.json"));
}

#[test]
fn update_swaps_and_keeps_backup() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1"));
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v1"));
    let e = s.list.get(&s.engine, F).unwrap();
    assert!(e.has_backup);
    assert_eq!(e.previous_build_version.as_deref(), Some("5.8.0-1"));
    assert_eq!(InstalledList::load(&s.list_path), s.list, "list saved");
    assert!(!journal_path(&s.engine).exists());
}

#[test]
fn fresh_install_has_no_backup_folder() {
    let mut s = setup();
    install(&mut s, "v2", "5.8.0-2", Some("ignored"));
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert!(!backup_dir(&s.engine, F).exists());
    let e = s.list.get(&s.engine, F).unwrap();
    assert!(e.has_backup);
    assert_eq!(e.previous_build_version, None);
}

#[test]
fn second_update_replaces_old_backup_only_after_success() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1"));
    install(&mut s, "v3", "5.8.0-3", Some("5.8.0-2"));
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v3"));
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert!(!backup_prev_dir(&s.engine, F).exists());
}

/// Fails every rename whose target is the plugin folder (a locked DLL).
struct FailFs;
impl Fs for FailFs {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if to.ends_with(Path::new("Marketplace").join(F)) {
            return Err(io::Error::from_raw_os_error(32));
        }
        fs::rename(from, to)
    }
}

#[test]
fn locked_file_on_second_rename_restores_old() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1")); // backup = v1
    let before = s.list.clone();
    let st = staging(&s.engine, "v3");
    let r = commit_install(&FailFs, &s.engine, &st, entry(&s.engine, "5.8.0-3", Some("5.8.0-2")), &mut s.list, &s.list_path);
    assert!(r.is_err());
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"), "old plugin intact");
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v1"), "old backup intact");
    assert!(!backup_prev_dir(&s.engine, F).exists());
    assert_eq!(marker(&st).as_deref(), Some("v3"), "staging untouched");
    assert!(!journal_path(&s.engine).exists());
    assert_eq!(s.list, before);
}

#[test]
fn undo_update_restores_previous() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1"));
    undo(&RealFs, &s.engine, F, &mut s.list, &s.list_path).unwrap();
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert!(!backup_dir(&s.engine, F).exists());
    assert!(!undo_tmp_dir(&s.engine, F).exists());
    let e = s.list.get(&s.engine, F).unwrap();
    assert_eq!(e.build_version, "5.8.0-1");
    assert!(!e.has_backup);
    assert_eq!(e.previous_build_version, None);
    assert_eq!(InstalledList::load(&s.list_path), s.list);
    assert!(!journal_path(&s.engine).exists());
}

#[test]
fn undo_fresh_install_removes_plugin_and_entry() {
    let mut s = setup();
    install(&mut s, "v2", "5.8.0-2", None);
    undo(&RealFs, &s.engine, F, &mut s.list, &s.list_path).unwrap();
    assert!(!plugin_dir(&s.engine, F).exists());
    assert!(s.list.get(&s.engine, F).is_none());
    assert!(!undo_tmp_dir(&s.engine, F).exists());
}

#[test]
fn undo_failure_puts_current_back() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1"));
    let before = s.list.clone();
    assert!(undo(&FailFs, &s.engine, F, &mut s.list, &s.list_path).is_err());
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert_eq!(s.list, before);
}

fn write_journal(engine: &Path, kind: &str, e: Option<&InstalledEntry>) {
    let j = serde_json::json!({ "kind": kind, "folder": F, "entry": e });
    fs::create_dir_all(work_dir(engine)).unwrap();
    fs::write(journal_path(engine), j.to_string()).unwrap();
}

#[test]
fn recover_rolls_forward_when_new_folder_present() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v2");
    mk_plugin(&backup_dir(&s.engine, F), "v1");
    mk_plugin(&backup_prev_dir(&s.engine, F), "v0");
    let mut e = entry(&s.engine, "5.8.0-2", Some("5.8.0-1"));
    e.has_backup = true;
    write_journal(&s.engine, "install", Some(&e));
    let acts = recover(&s.engine, &mut s.list, &s.list_path);
    assert!(!acts.is_empty());
    assert_eq!(s.list.get(&s.engine, F).unwrap().build_version, "5.8.0-2");
    assert_eq!(InstalledList::load(&s.list_path), s.list);
    assert!(!backup_prev_dir(&s.engine, F).exists());
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert!(!journal_path(&s.engine).exists());
}

#[test]
fn recover_restores_backup_when_plugin_missing() {
    let mut s = setup();
    mk_plugin(&backup_dir(&s.engine, F), "v1");
    mk_plugin(&backup_prev_dir(&s.engine, F), "v0");
    write_journal(&s.engine, "install", Some(&entry(&s.engine, "5.8.0-2", None)));
    recover(&s.engine, &mut s.list, &s.list_path);
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v0"));
    assert!(s.list.entries.is_empty());
    assert!(!journal_path(&s.engine).exists());
}

#[test]
fn recover_undo_restores_undo_tmp_when_plugin_missing() {
    let mut s = setup();
    mk_plugin(&undo_tmp_dir(&s.engine, F), "v2");
    mk_plugin(&backup_dir(&s.engine, F), "v1");
    write_journal(&s.engine, "undo", None);
    recover(&s.engine, &mut s.list, &s.list_path);
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert!(!undo_tmp_dir(&s.engine, F).exists());
    assert!(!journal_path(&s.engine).exists());
}

fn write_undo_journal(engine: &Path, phase: &str, after: Option<&InstalledEntry>) {
    let j = serde_json::json!({ "kind": "undo", "folder": F, "entry": after, "phase": phase });
    fs::create_dir_all(work_dir(engine)).unwrap();
    fs::write(journal_path(engine), j.to_string()).unwrap();
}

#[test]
fn recover_committed_undo_finishes_list_and_deletes_tmp() {
    // Review I1/I2: crash after the renames of an update-undo.
    let mut s = setup();
    s.list.upsert(InstalledEntry { has_backup: true, ..entry(&s.engine, "5.8.0-2", Some("5.8.0-1")) });
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    mk_plugin(&undo_tmp_dir(&s.engine, F), "v2");
    let after = entry(&s.engine, "5.8.0-1", None);
    write_undo_journal(&s.engine, "committed", Some(&after));
    recover(&s.engine, &mut s.list, &s.list_path);
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert!(!undo_tmp_dir(&s.engine, F).exists());
    let e = s.list.get(&s.engine, F).unwrap();
    assert_eq!(e.build_version, "5.8.0-1");
    assert!(!e.has_backup);
    assert_eq!(InstalledList::load(&s.list_path), s.list);
}

#[test]
fn recover_committed_fresh_undo_never_restores_half_deleted_tmp() {
    // Review I1: killed while deleting undo-tmp of a fresh-install undo.
    let mut s = setup();
    s.list.upsert(InstalledEntry { has_backup: true, ..entry(&s.engine, "5.8.0-2", None) });
    mk_plugin(&undo_tmp_dir(&s.engine, F), "half");
    write_undo_journal(&s.engine, "committed", None);
    recover(&s.engine, &mut s.list, &s.list_path);
    assert!(!plugin_dir(&s.engine, F).exists(), "half plugin must not come back");
    assert!(!undo_tmp_dir(&s.engine, F).exists());
    assert!(s.list.get(&s.engine, F).is_none());
}

#[test]
fn recover_uncommitted_undo_rolls_back_both_folders() {
    // Review I2: crash after backup -> target, before the list was saved.
    let mut s = setup();
    s.list.upsert(InstalledEntry { has_backup: true, ..entry(&s.engine, "5.8.0-2", Some("5.8.0-1")) });
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    mk_plugin(&undo_tmp_dir(&s.engine, F), "v2");
    write_undo_journal(&s.engine, "moving", Some(&entry(&s.engine, "5.8.0-1", None)));
    recover(&s.engine, &mut s.list, &s.list_path);
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert_eq!(marker(&backup_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert!(s.list.get(&s.engine, F).unwrap().has_backup, "list still matches the folders");
}

#[test]
fn failed_list_save_keeps_journal_for_recovery() {
    // Review I6: swap succeeded, saving installed.json failed.
    let mut s = setup();
    let bad_path = s.engine.join("is_a_dir");
    fs::create_dir_all(&bad_path).unwrap();
    let st = staging(&s.engine, "v2");
    let r = commit_install(&RealFs, &s.engine, &st, entry(&s.engine, "5.8.0-2", None), &mut s.list, &bad_path);
    assert!(r.is_err());
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"));
    assert!(journal_path(&s.engine).exists(), "journal kept");
    let mut list = InstalledList::default();
    recover(&s.engine, &mut list, &s.list_path);
    assert_eq!(list.get(&s.engine, F).unwrap().build_version, "5.8.0-2");
}

#[test]
fn recover_deletes_old_staging_dirs() {
    let mut s = setup();
    let st = staging(&s.engine, "half");
    assert!(recover(&s.engine, &mut s.list, &s.list_path).len() >= 1);
    assert!(!st.exists());
    assert!(recover(&s.engine, &mut s.list, &s.list_path).is_empty(), "nothing to do twice");
}

#[test]
fn recover_rollback_drops_pending_epic_records() {
    // A crash mid-update restores the old plugin: Epic must not get the new build.
    let mut s = setup();
    mk_plugin(&backup_dir(&s.engine, F), "v1");
    let rec = easyue_core::plugin_epic::PluginRecord {
        folder: F.into(),
        title: "ScreenFade".into(),
        namespace: "ns".into(),
        asset_id: "a".into(),
        artifact_id: F.into(),
        build_version: "5.8.0-2".into(),
        install_size: 1,
    };
    easyue_core::plugin_epic::save_pending_records(&s.engine, &rec, b"M").unwrap();
    write_journal(&s.engine, "install", Some(&entry(&s.engine, "5.8.0-2", None)));
    recover(&s.engine, &mut s.list, &s.list_path);
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v1"));
    assert!(easyue_core::plugin_epic::pending_folders(&s.engine).is_empty());
}

#[test]
fn keep_current_deletes_old_copy_and_ends_undo() {
    let mut s = setup();
    mk_plugin(&plugin_dir(&s.engine, F), "v1");
    install(&mut s, "v2", "5.8.0-2", Some("5.8.0-1"));
    fs::create_dir_all(backup_prev_dir(&s.engine, F)).unwrap();
    assert!(backup_bytes(&s.engine, F) > 0);
    let freed = keep_current(&s.engine, F, &mut s.list, &s.list_path).unwrap();
    assert!(freed > 0);
    assert!(!backup_dir(&s.engine, F).exists());
    assert!(!backup_prev_dir(&s.engine, F).exists());
    assert_eq!(marker(&plugin_dir(&s.engine, F)).as_deref(), Some("v2"), "plugin untouched");
    assert!(!InstalledList::load(&s.list_path).get(&s.engine, F).unwrap().has_backup);
    assert_eq!(backup_bytes(&s.engine, F), 0);
}

#[test]
fn keep_current_on_fresh_install_just_ends_undo() {
    let mut s = setup();
    install(&mut s, "v1", "5.8.0-1", None);
    assert_eq!(keep_current(&s.engine, F, &mut s.list, &s.list_path).unwrap(), 0);
    assert!(plugin_dir(&s.engine, F).exists());
    assert!(!InstalledList::load(&s.list_path).get(&s.engine, F).unwrap().has_backup);
}
