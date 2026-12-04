/// Read-only: the installed UE 5.8 manifest parses (engine_extra / update need it).
#[test]
#[ignore]
fn real_58_manifest_parses() {
    let raw = std::fs::read(r"F:\UE_5.8\.egstore\CA2AEA8F2FE571A7FF17B995E740E32A.manifest").unwrap();
    let tags = easyue_core::manifest_tags::read_file_tags(&raw);
    println!("tags ok: {}", tags.is_ok());
    let t = std::time::Instant::now();
    let m = easyue_epic::engine_download::parse_local_manifest(raw);
    println!("parsed: {:?} files in {:?}", m.as_ref().map(|v| v.len()), t.elapsed());
    assert!(m.is_some());
}

/// Read-only: the same steps as engine_extra's part detection, timed.
#[test]
#[ignore]
fn real_58_part_detection() {
    use easyue_core::epic_records::{engine_item, list_items};
    let t = std::time::Instant::now();
    let epic = easyue_core::paths::EpicPaths::system();
    let items = list_items(&epic.manifests_dir);
    let engine = std::path::Path::new(r"F:\UE_5.8");
    let item = engine_item(&items, engine);
    println!("items {} engine item found: {} ({:?})", items.len(), item.is_some(), t.elapsed());
    let guid = item.unwrap().guid();
    let raw = std::fs::read(engine.join(".egstore").join(format!("{guid}.manifest"))).unwrap();
    let tags = easyue_core::manifest_tags::read_file_tags(&raw).unwrap();
    println!("tagged files {} ({:?})", tags.len(), t.elapsed());
    let c = easyue_core::manifest_tags::chosen_tags(&tags, |n| engine.join(n).exists());
    println!("chosen {:?} ({:?})", c, t.elapsed());
}
