use easyue_core::fab_updates::{LibraryAsset, LibraryVersion};
use easyue_core::library_view::{kind_of, library_view, LibKind};

fn asset(id: &str, title: &str, dist: &str, platform: &str, engines: &[&str]) -> LibraryAsset {
    LibraryAsset {
        asset_id: id.into(),
        namespace: "ns".into(),
        legacy_item_id: None,
        title: title.into(),
        url: format!("https://www.fab.com/listings/{id}"),
        versions: vec![LibraryVersion {
            artifact_id: format!("art{id}"),
            engine_versions: engines.iter().map(|s| s.to_string()).collect(),
            builds: vec![(platform.into(), "5.8.0-1+++UE5".into())],
        }],
        distribution: dist.into(),
        categories: vec!["Environments".into()],
        image: Some("https://img/x.png".into()),
    }
}

#[test]
fn kind_from_distribution_method() {
    assert_eq!(kind_of("CODE_PLUGIN"), LibKind::Plugin);
    assert_eq!(kind_of("ASSET_PACK"), LibKind::AssetPack);
    assert_eq!(kind_of("COMPLETE_PROJECT"), LibKind::Project);
    assert_eq!(kind_of(""), LibKind::Other);
    assert_eq!(kind_of("SOMETHING_NEW"), LibKind::Other);
}

#[test]
fn library_view_one_row_per_asset_sorted() {
    let lib = vec![asset("b", "Bazaar", "ASSET_PACK", "Windows", &["UE_5.8"]), asset("a", "abbey", "CODE_PLUGIN", "Windows", &["UE_5.7", "UE_5.8"]), asset("b", "Bazaar", "ASSET_PACK", "Windows", &["UE_5.8"])];
    let v = library_view(&lib);
    let titles: Vec<&str> = v.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, ["abbey", "Bazaar"]);
    assert_eq!(v[0].kind, LibKind::Plugin);
    assert_eq!(v[0].engines, ["5.7", "5.8"]);
    assert_eq!(v[0].categories, ["Environments"]);
    assert!(v[0].windows);
}

#[test]
fn library_view_marks_no_windows_build() {
    let v = library_view(&[asset("m", "MacOnly", "ASSET_PACK", "Mac", &["5.8"])]);
    assert!(!v[0].windows);
    assert_eq!(v[0].engines, ["5.8"]);
}
