use chrono::{Duration, Utc};
use easyue_core::model::{CheckResult, EngineUpdate, LibraryItem, NewEngine, UpdateInfo};
use easyue_core::seen::{is_due, notification_items, notification_text, Seen};
use std::path::PathBuf;

fn item(id: &str) -> LibraryItem {
    LibraryItem { asset_id: id.into(), title: format!("{id}-title"), url: String::new() }
}

fn pcgex(cl: u64) -> UpdateInfo {
    UpdateInfo {
        title: "PCGEx".into(),
        engine_path: PathBuf::from(r"F:\UE_5.8"),
        artifact_id: "PCGExA".into(),
        asset_id: "pcg".into(),
        namespace: "ns".into(),
        installed_cl: 1,
        latest_cl: cl,
        latest_build: String::new(),
        fab_url: String::new(),
        installable: true,
    }
}

fn result(plugins: Vec<UpdateInfo>, library: &[&str]) -> CheckResult {
    CheckResult {
        plugins,
        engines: vec![EngineUpdate {
            app_name: "UE_5.8".into(),
            engine_path: PathBuf::from(r"F:\UE_5.8"),
            installed_version: "5.8.4".into(),
            latest_version: "5.8.5".into(),
            installed_cl: 58902052,
            latest_cl: 60000000,
        }],
        new_engines: vec![],
        library: library.iter().map(|i| item(i)).collect(),
    }
}

#[test]
fn first_check_baselines_library_but_notifies_updates() {
    let r = result(vec![pcgex(61161087)], &["a", "b", "c"]);
    let mut s = Seen::default();
    assert_eq!(s.apply_check(&r), vec!["UE 5.8.5".to_string(), "PCGEx".to_string()]);
    assert_eq!(s.library_known, vec!["a", "b", "c"]);
    assert!(s.new_purchases(&r.library).is_empty());
}

#[test]
fn same_result_twice_notifies_once() {
    let r = result(vec![pcgex(61161087)], &["a", "b", "c"]);
    let mut s = Seen::default();
    s.apply_check(&r);
    assert!(s.apply_check(&r).is_empty());
}

#[test]
fn new_purchase_notified_and_listed() {
    let mut s = Seen::default();
    s.apply_check(&result(vec![], &["a", "b", "c"]));
    let r = result(vec![], &["a", "b", "c", "d"]);
    assert_eq!(s.apply_check(&r), vec!["d-title".to_string()]);
    assert_eq!(s.new_purchases(&r.library), vec![item("d")]);
    assert!(s.apply_check(&r).is_empty());
}

#[test]
fn dismiss_moves_purchases_to_known() {
    let mut s = Seen::default();
    s.apply_check(&result(vec![], &["a"]));
    let r = result(vec![], &["a", "d"]);
    s.apply_check(&r);
    s.dismiss_purchases(&r.library);
    assert!(s.new_purchases(&r.library).is_empty());
}

#[test]
fn stale_keys_dropped_so_later_build_notifies() {
    let mut s = Seen::default();
    s.apply_check(&result(vec![pcgex(61161087)], &["a"]));
    assert!(s.apply_check(&result(vec![], &["a"])).is_empty());
    assert_eq!(s.apply_check(&result(vec![pcgex(61161087)], &["a"])), vec!["PCGEx".to_string()]);
}

#[test]
fn new_engine_label() {
    let mut r = result(vec![], &["a"]);
    r.engines.clear();
    r.new_engines.push(NewEngine { app_name: "UE_5.10".into(), version: "5.10.0".into() });
    let items = notification_items(&r, &[]);
    assert_eq!(items, vec![("newengine:UE_5.10".to_string(), "Ny motor: UE 5.10".to_string())]);
}

#[test]
fn notification_text_copy() {
    assert_eq!(notification_text(&["A".into()]), Some(("EasyUE: 1 ny opdatering".into(), "A".into())));
    let five: Vec<String> = ["A", "B", "C", "D", "E"].iter().map(|s| s.to_string()).collect();
    assert_eq!(notification_text(&five), Some(("EasyUE: 5 nye opdateringer".into(), "A, B, C og 2 mere".into())));
    assert_eq!(notification_text(&[]), None);
}

#[test]
fn due_after_sleep_uses_wall_clock() {
    let now = Utc::now();
    assert!(is_due(None, now));
    assert!(!is_due(Some(now - Duration::minutes(5 * 60 + 59)), now));
    assert!(is_due(Some(now - Duration::hours(6)), now));
    assert!(is_due(Some(now - Duration::hours(30)), now));
}

#[test]
fn seen_roundtrip_and_broken_file() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("seen.json");
    let s = Seen {
        library_known: vec!["a".into()],
        notified: vec!["plugin:x:1".into()],
        last_check: Some(Utc::now()),
        login_nag_sent: true,
        account_id: Some("acc".into()),
    };
    s.save(&p).unwrap();
    assert_eq!(Seen::load(&p), s);
    std::fs::write(&p, "{").unwrap();
    assert_eq!(Seen::load(&p), Seen::default());
}

#[test]
fn account_change_resets_library_and_notified() {
    let mut s = Seen::default();
    s.set_account("acc1");
    s.apply_check(&result(vec![pcgex(61161087)], &["a", "b"]));
    s.set_account("acc1");
    assert_eq!(s.library_known.len(), 2, "same account keeps state");
    s.set_account("acc2");
    assert!(s.library_known.is_empty());
    assert!(s.notified.is_empty());
    assert_eq!(s.account_id.as_deref(), Some("acc2"));
    // New account's library becomes the baseline: no "new purchases" flood.
    let r = result(vec![], &["x", "y", "z"]);
    s.apply_check(&r);
    assert!(s.new_purchases(&r.library).is_empty());
}

#[test]
fn network_failures_retry_on_next_ticks_then_back_off() {
    use easyue_core::seen::should_check;
    let now = Utc::now();
    let recent = Some(now - Duration::minutes(15));
    assert!(!should_check(recent, now, 0), "fresh success: wait 6 h");
    assert!(should_check(recent, now, 1));
    assert!(should_check(recent, now, 3));
    assert!(!should_check(recent, now, 4), "after 4 failures in a row: normal 6 h rhythm");
    assert!(should_check(Some(now - Duration::hours(6)), now, 4));
}

