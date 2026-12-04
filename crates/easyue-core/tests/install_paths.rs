use easyue_core::install_paths::{classify, layout_for, plan_asset_pack, plan_layout, plan_project, safe_rel, PackageKind, PathError};
use std::path::PathBuf;

#[test]
fn screenfade_layout_is_planned() {
    let names = vec![
        "Engine/Plugins/Marketplace/ScreenFa843b6739caa7V15/ScreenFade.uplugin".to_string(),
        "Engine/Plugins/Marketplace/ScreenFa843b6739caa7V15/Binaries/Win64/UnrealEditor-ScreenFade.dll".to_string(),
    ];
    let l = plan_layout(&names).unwrap();
    assert_eq!(l.folder, "ScreenFa843b6739caa7V15");
    assert_eq!(l.files[0].manifest_name, names[0]);
    assert_eq!(l.files[1].rel, PathBuf::from("Binaries").join("Win64").join("UnrealEditor-ScreenFade.dll"));
}

#[test]
fn unsafe_paths_are_rejected() {
    for bad in [
        "Engine/Plugins/Marketplace/X/../../../evil.dll",
        "C:/Windows/x.dll",
        "/Engine/Plugins/Marketplace/X/a",
        "Engine/Plugins/Marketplace/X//a",
        r"Engine\Plugins\Marketplace\X\..\a",
        "Engine/Plugins/Marketplace/X/./a",
    ] {
        assert!(matches!(plan_layout(&[bad.to_string()]), Err(PathError::Unsafe(_))), "{bad}");
    }
}

#[test]
fn windows_reserved_names_are_rejected() {
    for bad in ["Content/X/NUL", "Content/con", "Content/X/aux.", "Content/COM1/a.uasset", "Content/lpt9 ", "Content/a.uasset.", "Content/X /a"] {
        assert!(matches!(safe_rel(bad), Err(PathError::Unsafe(_))), "{bad}");
    }
    for ok in ["Content/Console/a.uasset", "Content/nul.uasset", "Content/COM10", "Content/a.b.uasset"] {
        assert!(safe_rel(ok).is_ok(), "{ok}");
    }
}

#[test]
fn non_marketplace_and_mixed_are_rejected() {
    assert!(matches!(plan_layout(&["Engine/Binaries/x.dll".into()]), Err(PathError::NotMarketplace(_))));
    assert!(matches!(plan_layout(&["Engine/Plugins/Marketplace/A".into()]), Err(PathError::NotMarketplace(_))));
    assert_eq!(
        plan_layout(&["Engine/Plugins/Marketplace/A/a".into(), "Engine/Plugins/Marketplace/B/b".into()]).unwrap_err(),
        PathError::MixedFolders
    );
    assert_eq!(plan_layout(&[]).unwrap_err(), PathError::Empty);
}

#[test]
fn marketplace_prefix_is_case_insensitive() {
    assert_eq!(plan_layout(&["engine/plugins/marketplace/A/a.txt".into()]).unwrap().folder, "A");
}

fn n(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn classify_asset_pack_only_content() {
    assert_eq!(classify(&n(&["Content/NorwayMaple/a.uasset", "Content/MSPresets/b.uasset"])), PackageKind::AssetPack);
}

#[test]
fn classify_project_has_root_uproject() {
    assert_eq!(classify(&n(&["Config/DefaultEngine.ini", "Content/M4/x.uasset", "M4_V166_UE58.uproject"])), PackageKind::Project);
}

#[test]
fn classify_plugin_has_uplugin() {
    assert_eq!(classify(&n(&["Engine/Plugins/Fab/Fab.uplugin", "Engine/Plugins/Fab/Binaries/x.dll"])), PackageKind::Plugin);
}

#[test]
fn classify_config_without_uproject_is_unknown() {
    assert_eq!(classify(&n(&["Config/DefaultInput.ini", "Content/X/a.uasset"])), PackageKind::Unknown);
}

#[test]
fn classify_backslashes_and_case() {
    assert_eq!(classify(&n(&[r"content\Pack\a.uasset"])), PackageKind::AssetPack);
}

#[test]
fn classify_empty_is_unknown() {
    assert_eq!(classify(&[]), PackageKind::Unknown);
}

#[test]
fn asset_pack_layout_keeps_content_paths() {
    let l = plan_asset_pack(&n(&["Content/Pack/a.uasset"])).unwrap();
    assert_eq!(l.folder, "Content");
    assert_eq!(l.files[0].rel, PathBuf::from("Content/Pack/a.uasset"));
    assert_eq!(l.files[0].manifest_name, "Content/Pack/a.uasset");
}

#[test]
fn asset_pack_layout_rejects_dotdot() {
    assert!(plan_asset_pack(&n(&["Content/../x.uasset"])).is_err());
}

#[test]
fn asset_pack_layout_rejects_outside_content() {
    assert!(plan_asset_pack(&n(&["Content/a.uasset", "Config/x.ini"])).is_err());
}

#[test]
fn layout_for_project_is_a_project_layout() {
    // F6: complete projects can be created ("Opret projekt").
    assert_eq!(layout_for(&n(&["A.uproject", "Content/a.uasset"])).unwrap().0, PackageKind::Project);
    assert_eq!(layout_for(&n(&["Docs/readme.txt"])).unwrap_err(), PathError::NotInstallable);
}

#[test]
fn layout_for_asset_pack() {
    let (k, l) = layout_for(&n(&["Content/P/a.uasset"])).unwrap();
    assert_eq!(k, PackageKind::AssetPack);
    assert_eq!(l.files.len(), 1);
}

#[test]
fn project_layout_keeps_root_paths() {
    let names: Vec<String> = ["Foo.uproject", "Content/Maps/a.umap", "Config/DefaultEngine.ini"].iter().map(|s| s.to_string()).collect();
    let l = plan_project(&names).unwrap();
    assert_eq!(l.folder, "");
    assert_eq!(l.files.len(), 3);
    assert_eq!(l.files[1].rel, PathBuf::from("Content").join("Maps").join("a.umap"));
    assert_eq!(layout_for(&names).unwrap().0, PackageKind::Project);
}

#[test]
fn project_layout_needs_exactly_one_root_uproject() {
    let none: Vec<String> = vec!["Content/a.uasset".into()];
    assert!(plan_project(&none).is_err());
    let two: Vec<String> = vec!["A.uproject".into(), "B.uproject".into()];
    assert!(plan_project(&two).is_err());
    let bad: Vec<String> = vec!["A.uproject".into(), "../x".into()];
    assert!(matches!(plan_project(&bad), Err(PathError::Unsafe(_))));
}
