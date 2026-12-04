use easyue_core::fab_page::*;
use easyue_core::fab_updates::{LibraryAsset, LibraryVersion};
use easyue_core::install_paths::PackageKind;

const ID: &str = "1f65d477-f44e-4ccb-95c1-788c99e33b56";

fn asset(windows: bool) -> LibraryAsset {
    LibraryAsset {
        asset_id: "a1".into(),
        namespace: "ns".into(),
        legacy_item_id: None,
        title: "Norway Maple".into(),
        url: format!("https://www.fab.com/listings/{ID}"),
        versions: vec![LibraryVersion {
            artifact_id: "art".into(),
            engine_versions: vec!["UE_5.4".into()],
            builds: vec![(if windows { "Windows" } else { "Mac" }.into(), "1.0".into())],
        }],
        distribution: String::new(),
        categories: vec![],
        image: None,
    }
}

fn input<'a>(a: Option<&'a LibraryAsset>, kind: Option<PackageKind>) -> BarInput<'a> {
    BarInput { listing: Some(ID), logged_in: true, library_ok: true, asset: a, kind, waited_out: false, kind_failed: false }
}

#[test]
fn listing_id_plain() {
    assert_eq!(listing_id("https://www.fab.com/listings/1F65D477-f44e-4ccb-95c1-788c99e33b56").as_deref(), Some(ID));
}

#[test]
fn listing_id_with_query_and_tail() {
    assert_eq!(listing_id(&format!("https://fab.com/listings/{ID}/reviews?x=1#a")).as_deref(), Some(ID));
}

#[test]
fn listing_id_other_host_none() {
    assert_eq!(listing_id(&format!("https://evil.com/listings/{ID}")), None);
    assert_eq!(listing_id(&format!("https://www.fab.com.evil.com/listings/{ID}")), None);
}

#[test]
fn listing_id_not_uuid_none() {
    assert_eq!(listing_id("https://www.fab.com/listings/abc"), None);
    assert_eq!(listing_id("https://www.fab.com/"), None);
}

#[test]
fn launcher_link_id() {
    let u = "com.epicgames.launcher://fab/plugins/egl/listings/6e79a6ea-cc70-4588-b612-bf27042d2e72";
    assert_eq!(launcher_listing_id(u).as_deref(), Some("6e79a6ea-cc70-4588-b612-bf27042d2e72"));
    assert!(is_launcher_link(u));
    assert!(is_launcher_link("COM.EPICGAMES.LAUNCHER://store"));
}

#[test]
fn launcher_link_http_none() {
    let u = "https://fab/plugins/egl/listings/6e79a6ea-cc70-4588-b612-bf27042d2e72";
    assert_eq!(launcher_listing_id(u), None);
    assert!(!is_launcher_link(u));
}

#[test]
fn find_asset_by_listing() {
    let lib = vec![asset(true)];
    assert_eq!(find_asset(&lib, ID).map(|a| a.asset_id.as_str()), Some("a1"));
    assert!(find_asset(&lib, "6e79a6ea-cc70-4588-b612-bf27042d2e72").is_none());
}

#[test]
fn bar_no_listing() {
    let mut i = input(None, None);
    i.listing = None;
    assert_eq!(bar_state(&i), BarState::NoProduct);
}

#[test]
fn bar_logged_out_beats_library() {
    let mut i = input(None, None);
    i.logged_in = false;
    i.library_ok = false;
    assert_eq!(bar_state(&i), BarState::NeedLogin);
}

#[test]
fn bar_library_down() {
    let mut i = input(None, None);
    i.library_ok = false;
    assert_eq!(bar_state(&i), BarState::LibraryDown);
}

#[test]
fn bar_not_owned_then_waited_out() {
    let mut i = input(None, None);
    assert_eq!(bar_state(&i), BarState::NotOwned);
    i.waited_out = true;
    assert_eq!(bar_state(&i), BarState::NotFoundAfterWait);
}

#[test]
fn bar_owned_without_windows_build() {
    let a = asset(false);
    assert_eq!(bar_state(&input(Some(&a), Some(PackageKind::AssetPack))), BarState::NotInstallable);
}

#[test]
fn bar_owned_kind_unknown_yet() {
    let a = asset(true);
    assert_eq!(bar_state(&input(Some(&a), None)), BarState::Checking);
}

#[test]
fn bar_owned_by_kind() {
    let a = asset(true);
    assert_eq!(bar_state(&input(Some(&a), Some(PackageKind::AssetPack))), BarState::CanAddToProject);
    assert_eq!(bar_state(&input(Some(&a), Some(PackageKind::Plugin))), BarState::CanInstallPlugin);
    assert_eq!(bar_state(&input(Some(&a), Some(PackageKind::Project))), BarState::NotInstallable);
}

#[test]
fn bar_kind_lookup_failed() {
    let a = asset(true);
    let mut i = input(Some(&a), None);
    i.kind_failed = true;
    assert_eq!(bar_state(&i), BarState::KindFailed);
}
