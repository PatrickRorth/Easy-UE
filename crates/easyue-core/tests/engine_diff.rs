use easyue_core::engine_diff::*;
use easyue_core::install_paths::{safe_rel, PathError};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn f(name: &str, sha: &str, size: u64, tags: &[&str]) -> FileEntry {
    FileEntry { name: name.into(), sha1: sha.into(), size, tags: tags.iter().map(|t| t.to_string()).collect() }
}

fn chosen(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn all(_: &str) -> bool {
    true
}

#[test]
fn unchanged_file_is_skipped() {
    let d = diff(&[f("Engine/a", "1", 10, &[])], &[f("Engine/a", "1", 10, &[])], &chosen(&[]), all).unwrap();
    assert!(d.changed.is_empty());
    assert!(d.removed.is_empty());
    assert_eq!(d.download_bytes, 0);
}

#[test]
fn changed_hash_is_downloaded() {
    let d = diff(&[f("Engine/a", "1", 10, &[])], &[f("Engine/a", "2", 12, &[])], &chosen(&[]), all).unwrap();
    assert_eq!(d.changed, ["Engine/a"]);
    assert_eq!(d.download_bytes, 12);
    assert_eq!(d.replace_bytes, 10);
}

#[test]
fn missing_on_disk_is_downloaded() {
    let d = diff(&[f("Engine/a", "1", 10, &[])], &[f("Engine/a", "1", 10, &[])], &chosen(&[]), |_| false).unwrap();
    assert_eq!(d.changed, ["Engine/a"]);
    assert_eq!(d.replace_bytes, 0, "nothing on disk to replace");
}

#[test]
fn unchosen_tag_is_ignored_even_if_changed() {
    let d = diff(&[f("Engine/l", "1", 10, &["platform_Linux"])], &[f("Engine/l", "2", 10, &["platform_Linux"])], &chosen(&["templates"]), |_| false).unwrap();
    assert!(d.changed.is_empty());
}

#[test]
fn removed_file_listed_only_if_wanted() {
    let old = [f("Engine/gone", "1", 5, &[]), f("Engine/gone_linux", "1", 5, &["platform_Linux"])];
    let d = diff(&old, &[], &chosen(&[]), all).unwrap();
    assert_eq!(d.removed, ["Engine/gone"]);
    assert_eq!(d.replace_bytes, 5);
}

#[test]
fn build_version_is_last() {
    let new = [f("Engine/Build/Build.version", "2", 1, &[]), f("Engine/z", "2", 1, &[]), f("Engine/a", "2", 1, &[])];
    let d = diff(&[], &new, &chosen(&[]), |_| false).unwrap();
    assert_eq!(d.changed, ["Engine/a", "Engine/z", "Engine/Build/Build.version"]);
}

#[test]
fn new_tag_reported_and_not_downloaded() {
    let old = [f("Engine/a", "1", 1, &["templates"])];
    let new = [f("Engine/a", "1", 1, &["templates"]), f("Engine/x", "1", 7, &["new_part"]), f("Engine/y", "1", 3, &["new_part", "templates"])];
    let d = diff(&old, &new, &chosen(&["templates"]), |n| n == "Engine/a").unwrap();
    assert_eq!(d.changed, ["Engine/y"], "a file with a new tag AND a chosen tag is still wanted");
    assert_eq!(d.new_tags, chosen(&["new_part"]));
}

#[test]
fn unsafe_name_is_rejected() {
    for bad in ["../x", "C:/x", "/x", "\\x", "Engine/../../x", "", ".egstore/1.manifest", ".EasyUE/journal.json", "Engine//x"] {
        assert!(diff(&[], &[f(bad, "1", 1, &[])], &chosen(&[]), |_| false).is_err(), "{bad:?}");
        assert!(matches!(safe_rel(bad), Err(PathError::Unsafe(_)) | Err(PathError::Empty)), "{bad:?}");
    }
    assert_eq!(safe_rel("Engine/Binaries/Win64/x.dll").unwrap(), ["Engine", "Binaries", "Win64", "x.dll"].iter().collect::<PathBuf>());
}

#[test]
fn fresh_install_downloads_all_wanted() {
    let new = [f("Engine/a", "1", 1, &[]), f("Engine/b", "1", 2, &["templates"]), f("Engine/c", "1", 4, &["platform_IOS"])];
    let d = diff(&[], &new, &chosen(&["templates"]), |_| false).unwrap();
    assert_eq!(d.changed, ["Engine/a", "Engine/b"]);
    assert_eq!(d.download_bytes, 3);
    assert!(d.new_tags.is_empty(), "a fresh install has no 'new' parts");
}

#[test]
fn case_only_rename_is_not_removed() {
    // NTFS ignores case: Foo.dll and foo.dll are the same file.
    let d = diff(&[f("Engine/Foo.dll", "1", 10, &[])], &[f("Engine/foo.dll", "1", 10, &[])], &chosen(&[]), all).unwrap();
    assert!(d.removed.is_empty(), "removing Foo.dll would delete the new foo.dll");
    assert!(d.changed.is_empty(), "same content, same file on disk");
}

fn entries() -> Vec<FileEntry> {
    vec![
        f("Engine/base.dll", "1", 10, &[]),
        f("Engine/Source/a.cpp", "2", 20, &["engine_source"]),
        f("Engine/Binaries/x.pdb", "3", 30, &["editor_symbols"]),
        f("Engine/Shared/both.txt", "4", 5, &["engine_source", "editor_symbols"]),
    ]
}

#[test]
fn parts_change_adds_only_missing_files_of_new_part() {
    // Source installed; symbols added. both.txt is already there.
    let have = |n: &str| n != "Engine/Binaries/x.pdb";
    let d = parts_change(&entries(), &chosen(&["engine_source"]), &chosen(&["engine_source", "editor_symbols"]), have).unwrap();
    assert_eq!(d.changed, ["Engine/Binaries/x.pdb"]);
    assert_eq!(d.download_bytes, 30);
    assert!(d.removed.is_empty());
}

#[test]
fn parts_change_removes_only_files_no_kept_part_needs() {
    let d = parts_change(&entries(), &chosen(&["engine_source", "editor_symbols"]), &chosen(&["editor_symbols"]), all).unwrap();
    assert_eq!(d.removed, ["Engine/Source/a.cpp"]);
    assert!(d.changed.is_empty());
}

#[test]
fn parts_change_same_parts_is_empty() {
    let d = parts_change(&entries(), &chosen(&["engine_source"]), &chosen(&["engine_source"]), all).unwrap();
    assert!(d.changed.is_empty() && d.removed.is_empty());
}

#[test]
fn parts_change_never_removes_base_files() {
    let d = parts_change(&entries(), &chosen(&["engine_source"]), &chosen(&[]), all).unwrap();
    assert_eq!(d.removed, ["Engine/Shared/both.txt", "Engine/Source/a.cpp"]);
}
