use easyue_core::engines::LauncherEntry;
use easyue_core::fab_updates::{changelist, find_updates, install_candidates, LibraryAsset, LibraryVersion, FAB_NAMESPACE};
use std::path::PathBuf;

fn installed(artifact: &str, item: &str, ver: &str, loc: &str, ns: &str) -> LauncherEntry {
    LauncherEntry {
        install_location: PathBuf::from(loc),
        app_name: artifact.into(),
        app_version: ver.into(),
        namespace_id: ns.into(),
        item_id: item.into(),
        artifact_id: artifact.into(),
    }
}

fn version(artifact: &str, engines: &[&str], builds: &[(&str, &str)]) -> LibraryVersion {
    LibraryVersion {
        artifact_id: artifact.into(),
        engine_versions: engines.iter().map(|s| s.to_string()).collect(),
        builds: builds.iter().map(|(p, b)| (p.to_string(), b.to_string())).collect(),
    }
}

fn asset(title: &str, legacy: Option<&str>, versions: Vec<LibraryVersion>) -> LibraryAsset {
    LibraryAsset {
        asset_id: format!("{title}-id"),
        namespace: FAB_NAMESPACE.into(),
        legacy_item_id: legacy.map(str::to_string),
        title: title.into(),
        url: format!("https://www.fab.com/listings/{title}"),
        versions,
        distribution: String::new(),
        categories: vec![],
        image: None,
    }
}

#[test]
fn changelist_parses() {
    assert_eq!(changelist("5.8.0-55836734+++UE5+Dev-Marketplace-Windows"), Some(55836734));
    assert_eq!(changelist("5.8.0-61091793"), Some(61091793));
    assert_eq!(changelist(""), None);
    assert_eq!(changelist("5.8.0"), None);
    assert_eq!(changelist("5.8.0-abc"), None);
}

#[test]
fn newer_build_is_reported() {
    let inst = vec![installed("ScreenFa843b6739caa7V15", "dedce", "5.8.0-55836734+++UE5+Dev-Marketplace-Windows", "F:\\UE_5.8", FAB_NAMESPACE)];
    let lib = vec![asset(
        "ScreenFade Plugin",
        None,
        vec![version("ScreenFa843b6739caa7V15", &["5.8"], &[("Windows", "5.8.0-61091793+++UE5+Dev-Marketplace-Windows")])],
    )];
    let ups = find_updates(&inst, &lib);
    assert_eq!(ups.len(), 1);
    assert_eq!(ups[0].installed_cl, 55836734);
    assert_eq!(ups[0].latest_cl, 61091793);
    assert_eq!(ups[0].engine_path, PathBuf::from("F:\\UE_5.8"));
    assert_eq!(ups[0].title, "ScreenFade Plugin");
    assert_eq!(ups[0].latest_build, "5.8.0-61091793+++UE5+Dev-Marketplace-Windows");
}

#[test]
fn same_build_is_not_reported() {
    let inst = vec![installed("A1", "i", "5.8.0-100", "F:\\UE_5.8", FAB_NAMESPACE)];
    let lib = vec![asset("A", None, vec![version("A1", &["5.8"], &[("Windows", "5.8.0-100")])])];
    assert!(find_updates(&inst, &lib).is_empty());
}

#[test]
fn two_engines_independent() {
    let inst = vec![
        installed("ScreenFaV14", "dedce", "5.7.0-61091992", "F:\\UE_5.7", FAB_NAMESPACE),
        installed("ScreenFaV15", "dedce", "5.8.0-55836734", "F:\\UE_5.8", FAB_NAMESPACE),
    ];
    let lib = vec![asset(
        "ScreenFade Plugin",
        Some("dedce"),
        vec![
            version("ScreenFaV14", &["5.7"], &[("Windows", "5.7.0-61091992")]),
            version("ScreenFaV15", &["5.8"], &[("Windows", "5.8.0-61091793")]),
        ],
    )];
    let ups = find_updates(&inst, &lib);
    assert_eq!(ups.len(), 1);
    assert_eq!(ups[0].engine_path, PathBuf::from("F:\\UE_5.8"));
}

#[test]
fn legacy_item_id_fallback() {
    let inst = vec![installed("OldArtifact", "item-42", "5.8.0-100", "F:\\UE_5.8", FAB_NAMESPACE)];
    let lib = vec![asset(
        "Legacy",
        Some("item-42"),
        vec![
            version("NewArtifact58", &["5.8"], &[("Windows", "5.8.0-200")]),
            version("NewArtifact57", &["5.7"], &[("Windows", "5.7.0-999")]),
        ],
    )];
    let ups = find_updates(&inst, &lib);
    assert_eq!(ups.len(), 1);
    assert_eq!(ups[0].latest_cl, 200);
}

#[test]
fn non_windows_builds_ignored() {
    let inst = vec![installed("A1", "i", "5.8.0-100", "F:\\UE_5.8", FAB_NAMESPACE)];
    let lib = vec![asset("A", None, vec![version("A1", &["5.8"], &[("Mac", "5.8.0-200"), ("windows", "5.8.0-100")])])];
    assert!(find_updates(&inst, &lib).is_empty());
}

#[test]
fn unparseable_never_counts() {
    let lib = vec![asset("A", None, vec![version("A1", &["5.8"], &[("Windows", "5.8.0-200")])])];
    let bad_local = vec![installed("A1", "i", "garbage", "F:\\UE_5.8", FAB_NAMESPACE)];
    assert!(find_updates(&bad_local, &lib).is_empty());
    let lib_bad = vec![asset("A", None, vec![version("A1", &["5.8"], &[("Windows", "x")])])];
    let ok_local = vec![installed("A1", "i", "5.8.0-100", "F:\\UE_5.8", FAB_NAMESPACE)];
    assert!(find_updates(&ok_local, &lib_bad).is_empty());
}

#[test]
fn non_fab_namespace_ignored() {
    let inst = vec![installed("A1", "i", "5.8.0-100", "F:\\UE_5.8", "ue")];
    let lib = vec![asset("A", None, vec![version("A1", &["5.8"], &[("Windows", "5.8.0-200")])])];
    assert!(find_updates(&inst, &lib).is_empty());
}

#[test]
fn sorted_by_title_case_insensitive() {
    let inst = vec![
        installed("B1", "b", "5.8.0-1", "F:\\UE_5.8", FAB_NAMESPACE),
        installed("A1", "a", "5.8.0-1", "F:\\UE_5.8", FAB_NAMESPACE),
    ];
    let lib = vec![
        asset("beta", None, vec![version("B1", &["5.8"], &[("Windows", "5.8.0-2")])]),
        asset("Alpha", None, vec![version("A1", &["5.8"], &[("Windows", "5.8.0-2")])]),
    ];
    let titles: Vec<_> = find_updates(&inst, &lib).into_iter().map(|u| u.title).collect();
    assert_eq!(titles, vec!["Alpha", "beta"]);
}

#[test]
fn legacy_fallback_accepts_ue_prefixed_engine_versions() {
    let inst = vec![installed("Old", "item-7", "5.8.0-100", "F:\\UE_5.8", FAB_NAMESPACE)];
    let lib = vec![asset("Pref", Some("item-7"), vec![version("New58", &["UE_5.8"], &[("Windows", "5.8.0-300")])])];
    assert_eq!(find_updates(&inst, &lib).len(), 1);
}

#[test]
fn artifact_match_is_installable_legacy_match_is_not() {
    let inst = vec![
        installed("ArtA", "itemA", "5.8.0-100+++UE5", "F:/UE_5.8", FAB_NAMESPACE),
        installed("OldArtB", "legacyB", "5.8.0-100+++UE5", "F:/UE_5.8", FAB_NAMESPACE),
    ];
    let lib = vec![
        asset("A", None, vec![version("ArtA", &["UE_5.8"], &[("Windows", "5.8.0-200+++UE5")])]),
        asset("B", Some("legacyB"), vec![version("NewArtB", &["UE_5.8"], &[("Windows", "5.8.0-300+++UE5")])]),
    ];
    let u = find_updates(&inst, &lib);
    assert_eq!(u.len(), 2);
    assert!(u.iter().find(|x| x.title == "A").unwrap().installable);
    assert!(!u.iter().find(|x| x.title == "B").unwrap().installable);
}

#[test]
fn install_candidates_only_plugins() {
    // Values seen in the real library: CODE_PLUGIN, ASSET_PACK, COMPLETE_PROJECT.
    let mk = |title: &str, dist: &str| LibraryAsset {
        distribution: dist.into(),
        ..asset(title, None, vec![version(&format!("art{title}"), &["UE_5.8"], &[("Windows", "5.8.0-1+++UE5")])])
    };
    let lib = vec![mk("Plugin", "CODE_PLUGIN"), mk("Pack", "ASSET_PACK"), mk("Project", "COMPLETE_PROJECT"), mk("Unknown", "")];
    let titles: Vec<String> = install_candidates(&lib, "5.8", &[]).into_iter().map(|c| c.title).collect();
    // Unknown stays: the install job still checks the download's real layout.
    assert_eq!(titles, ["Plugin", "Unknown"]);
}

#[test]
fn install_candidates_once_per_asset_when_library_repeats_it() {
    // Epic's library can list the same asset twice; the dialog needs one row per asset.
    let lib = vec![
        asset("A", None, vec![version("arta", &["UE_5.8"], &[("Windows", "5.8.0-1+++UE5")])]),
        asset("A", None, vec![version("arta", &["UE_5.8"], &[("Windows", "5.8.0-1+++UE5")])]),
    ];
    assert_eq!(install_candidates(&lib, "5.8", &[]).len(), 1);
}

#[test]
fn install_candidates_filter_by_engine_and_installed() {
    let lib = vec![
        asset("A", None, vec![
            version("arta58", &["UE_5.8"], &[("Windows", "5.8.0-61091793+++UE5+Dev-Marketplace-Windows"), ("Mac", "5.8.0-99999999+++UE5")]),
            version("arta57", &["UE_5.7"], &[("Windows", "5.7.0-70000000+++UE5")]),
        ]),
        asset("B", None, vec![version("artb", &["UE_5.7"], &[("Windows", "5.7.0-1+++UE5")])]),
        asset("C", None, vec![version("cart", &["5.8"], &[("Windows", "5.8.0-5+++UE5")])]),
    ];
    let c = install_candidates(&lib, "5.8", &["CART".into()]);
    assert_eq!(c.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), vec!["A"]);
    assert_eq!(c[0].build_version, "5.8.0-61091793+++UE5+Dev-Marketplace-Windows");
    assert_eq!(c[0].artifact_id, "arta58");
    assert_eq!(c[0].asset_id, "A-id");
    assert_eq!(install_candidates(&lib, "5.8", &[]).len(), 2, "C shows when not installed");
}
