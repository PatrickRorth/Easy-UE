use easyue_core::settings::Settings;

#[test]
fn autostart_setting_defaults_to_none_and_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(&p, r#"{"projectFolders":["F:/Unreal Projects"]}"#).unwrap();
    let s = Settings::load(&p);
    assert_eq!(s.autostart, None);
    assert_eq!(s.project_folders.len(), 1);
    let s2 = Settings { autostart: Some(false), ..s };
    s2.save(&p).unwrap();
    assert_eq!(Settings::load(&p).autostart, Some(false));
}

#[test]
fn language_defaults_to_english_and_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("settings.json");
    std::fs::write(&p, r#"{"projectFolders":[]}"#).unwrap();
    let s = Settings::load(&p);
    assert_eq!(s.language, "en");
    assert!(!s.is_danish());
    let s2 = Settings { language: "da".into(), ..s };
    s2.save(&p).unwrap();
    assert!(Settings::load(&p).is_danish());
    assert_eq!(Settings::default().language, "en");
}
