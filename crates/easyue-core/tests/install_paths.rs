use easyue_core::install_paths::{plan_layout, PathError};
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
