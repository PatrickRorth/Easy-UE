use easyue_core::engine_updates::{engine_version, find_engine_updates, find_new_engines, RemoteBuild};
use easyue_core::engines::LauncherEntry;
use easyue_core::model::NewEngine;
use std::path::PathBuf;

fn remote() -> Vec<RemoteBuild> {
    serde_json::from_str(include_str!("fixtures/assets_sample.json")).unwrap()
}

fn engine(app: &str, ver: &str, loc: &str) -> LauncherEntry {
    LauncherEntry {
        install_location: PathBuf::from(loc),
        app_name: app.into(),
        app_version: ver.into(),
        namespace_id: "ue".into(),
        item_id: String::new(),
        artifact_id: String::new(),
    }
}

fn installed() -> Vec<LauncherEntry> {
    vec![
        engine("UE_5.7", "5.7.4-51494982+++UE5+Release-5.7-Windows", r"F:\UE_5.7"),
        engine("UE_5.8", "5.8.4-58902052+++UE5+Release-5.8-Windows", r"F:\UE_5.8"),
        engine("UE_5.9", "5.9.0-60738873+++UE5+Release-5.9-Windows", r"F:\UE_5.9"),
    ]
}

#[test]
fn engine_version_parses() {
    assert_eq!(engine_version("UE_5.10"), Some((5, 10)));
    assert_eq!(engine_version("UE_4.27Chaos"), None);
    assert_eq!(engine_version("UE_5"), None);
    assert_eq!(engine_version("Foo"), None);
}

#[test]
fn newer_engine_build_reported() {
    let u = find_engine_updates(&installed(), &remote());
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(u[0].app_name, "UE_5.8");
    assert_eq!(u[0].installed_version, "5.8.4");
    assert_eq!(u[0].latest_version, "5.8.5");
    assert_eq!(u[0].installed_cl, 58902052);
    assert_eq!(u[0].latest_cl, 60000000);
    assert_eq!(u[0].engine_path, PathBuf::from(r"F:\UE_5.8"));
}

#[test]
fn same_build_not_reported() {
    let u = find_engine_updates(&installed(), &remote());
    assert!(!u.iter().any(|e| e.app_name == "UE_5.7" || e.app_name == "UE_5.9"));
}

#[test]
fn new_engine_only_above_highest_installed() {
    let n = find_new_engines(&installed(), &remote());
    assert_eq!(n, vec![NewEngine { app_name: "UE_5.10".into(), version: "5.10.0".into() }]);
}

#[test]
fn preview_and_chaos_ignored() {
    let n = find_new_engines(&installed(), &remote());
    let u = find_engine_updates(&installed(), &remote());
    for name in ["UE_5.11", "UE_4.27Chaos"] {
        assert!(!n.iter().any(|e| e.app_name == name));
        assert!(!u.iter().any(|e| e.app_name == name));
    }
}

#[test]
fn no_installed_engines_no_new_engines() {
    assert!(find_new_engines(&[], &remote()).is_empty());
}

#[test]
fn plugin_assets_ignored() {
    let mut inst = installed();
    inst.push(engine("ScreenFa843b6739caa7V15", "5.8.0-55836734+++UE5+Dev-Marketplace-Windows", r"F:\UE_5.8\x"));
    let u = find_engine_updates(&inst, &remote());
    let n = find_new_engines(&inst, &remote());
    assert!(!u.iter().any(|e| e.app_name.starts_with("ScreenFa")));
    assert!(!n.iter().any(|e| e.app_name.starts_with("ScreenFa")));
}
