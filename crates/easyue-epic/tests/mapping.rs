use easyue_core::fab_updates::{LibraryAsset, LibraryVersion, FAB_NAMESPACE};
use easyue_epic::auth::extract_code;
use easyue_epic::library::to_library_assets;
use egs_api::api::types::fab_library::FabAsset;

const FAKE: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn extract_code_from_json_and_bare() {
    let json = format!(r#"{{"warning":"x","redirectUrl":"https://localhost/launcher/authorized?code={FAKE}","authorizationCode":"{FAKE}","exchangeCode":null,"sid":null}}"#);
    assert_eq!(extract_code(&json), Some(FAKE.to_string()));
    assert_eq!(extract_code(&format!("  {FAKE}\n")), Some(FAKE.to_string()));
    assert_eq!(extract_code(r#"{"authorizationCode":null}"#), None);
    assert_eq!(extract_code(""), None);
    assert_eq!(extract_code("not a code"), None);
}

#[test]
fn maps_fab_asset_fields() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fab_asset.json")).unwrap();
    let asset: FabAsset = serde_json::from_str(&raw).unwrap();
    let mapped = to_library_assets(&[asset]);
    assert_eq!(
        mapped,
        vec![LibraryAsset {
            asset_id: "asset-123".into(),
            namespace: FAB_NAMESPACE.into(),
            legacy_item_id: Some("dedceb9e2b444229b10c7d389a1d0bf3".into()),
            title: "ScreenFade Plugin".into(),
            url: "https://www.fab.com/listings/abc".into(),
            versions: vec![LibraryVersion {
                artifact_id: "ScreenFa843b6739caa7V15".into(),
                engine_versions: vec!["UE_5.8".into()],
                builds: vec![("Windows".into(), "5.8.0-61091793+++UE5+Dev-Marketplace-Windows".into())],
            }],
            distribution: String::new(),
            categories: vec![],
            image: None,
        }]
    );
}

#[test]
fn library_items_from_assets() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fab_asset.json")).unwrap();
    let asset: FabAsset = serde_json::from_str(&raw).unwrap();
    let items = easyue_epic::library::to_library_items(&to_library_assets(&[asset]));
    assert_eq!(
        items,
        vec![easyue_core::model::LibraryItem {
            asset_id: "asset-123".into(),
            title: "ScreenFade Plugin".into(),
            url: "https://www.fab.com/listings/abc".into(),
        }]
    );
}
