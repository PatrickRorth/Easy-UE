//! Every command the UI can call must be listed in build.rs (app manifest)
//! and allowed in the main window's capability, or Tauri refuses the call
//! silently from the UI's point of view.

fn read(rel: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
}

/// Commands in main.rs's generate_handler! list (`module::name,` lines).
fn handler_commands() -> Vec<String> {
    let main = read("src/main.rs");
    let start = main.find("generate_handler![").expect("generate_handler");
    let body = &main[start..main[start..].find("])").unwrap() + start];
    body.lines()
        .filter_map(|l| l.trim().strip_suffix(','))
        .filter_map(|l| l.rsplit("::").next())
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .map(String::from)
        .collect()
}

#[test]
fn every_command_is_in_manifest_and_capability() {
    let build = read("build.rs");
    let cap = read("capabilities/default.json");
    let cmds = handler_commands();
    assert!(cmds.len() > 20, "parsed {} commands", cmds.len());
    let mut missing = vec![];
    for c in &cmds {
        if !build.contains(&format!("\"{c}\"")) {
            missing.push(format!("build.rs: {c}"));
        }
        // auth_capture is for the epic-login window only.
        if c != "auth_capture" && !cap.contains(&format!("\"allow-{}\"", c.replace('_', "-"))) {
            missing.push(format!("default.json: allow-{}", c.replace('_', "-")));
        }
    }
    assert!(missing.is_empty(), "missing: {missing:#?}");
}

#[test]
fn only_main_webview_gets_commands() {
    let cap: serde_json::Value = serde_json::from_str(&read("capabilities/default.json")).unwrap();
    assert!(cap.get("windows").is_none(), "\"windows\" also matches child webviews such as fab");
    assert_eq!(cap["webviews"], serde_json::json!(["main"]));
    assert!(cap.get("remote").is_none());
}
