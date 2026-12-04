use easyue_core::preview::{is_preview_item, preview_label, PreviewCache};
use serde_json::json;

#[test]
fn preview_item_from_app_categories() {
    assert!(is_preview_item(&json!({"AppCategories": ["engines/ue5", "engines", "engines/preview"]})));
    assert!(!is_preview_item(&json!({"AppCategories": ["engines/ue5", "engines"]})));
    assert!(!is_preview_item(&json!({})));
}

#[test]
fn preview_label_keeps_the_number() {
    assert_eq!(preview_label(Some("5.9.0 Preview 2")), "Preview 2");
    assert_eq!(preview_label(Some("Preview 3")), "Preview 3");
    assert_eq!(preview_label(Some("5.9.0 preview")), "Preview");
    assert_eq!(preview_label(Some("5.9.0")), "Preview");
    assert_eq!(preview_label(None), "Preview");
}

#[test]
fn preview_cache_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("preview-labels.json");
    let mut c = PreviewCache::load(&p);
    assert_eq!(c.get("UE_5.9", "5.9.0-1"), None);
    c.set("UE_5.9", "5.9.0-1", "Preview 2");
    c.save(&p).unwrap();
    let c = PreviewCache::load(&p);
    assert_eq!(c.get("UE_5.9", "5.9.0-1"), Some("Preview 2"));
    // A newer build forgets the old label.
    assert_eq!(c.get("UE_5.9", "5.9.0-2"), None);
}
