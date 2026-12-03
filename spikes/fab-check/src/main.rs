//! THROWAWAY SPIKE (F1). Answers one question:
//! can the Fab API report a newer build than the one installed, for plugins where
//! Epic's launcher says "Found 0 Mod to UPDATE"?
//!
//! The user logs in on Epic's own page and pastes the authorizationCode into this
//! program's hidden prompt. Nothing (code, tokens, account id) is printed or saved.

use egs_api::EpicGames;
use serde::Deserialize;
use std::collections::HashMap;

const LOGIN_URL: &str = "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode";
const FAB_NAMESPACE: &str = "89efe5924d3d467c839449ab6ab52e7f";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Installed {
    installation_list: Vec<Entry>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    install_location: String,
    namespace_id: String,
    item_id: String,
    artifact_id: String,
    app_version: String,
}

/// "5.8.0-55836734+++UE5+Dev-Marketplace-Windows" -> 55836734 (the changelist used for comparison)
fn changelist(build: &str) -> Option<u64> {
    build.split('-').nth(1)?.split('+').next()?.parse().ok()
}

#[tokio::main]
async fn main() {
    let dat = std::fs::read(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat").expect("read LauncherInstalled.dat");
    let dat = dat.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&dat);
    let installed: Installed = serde_json::from_slice(dat).expect("parse LauncherInstalled.dat");
    let fab: Vec<Entry> = installed.installation_list.into_iter().filter(|e| e.namespace_id == FAB_NAMESPACE).collect();
    println!("Installerede Fab-varer: {}", fab.len());

    println!("\n1) Åbner Epics login-side i din browser. Log ind (2FA klarer du selv).");
    println!("2) Siden viser til sidst en tekst med \"authorizationCode\". Markér ALT på siden (Ctrl+A) og kopiér (Ctrl+C).");
    println!("3) Kom tilbage hertil og tryk Enter. Programmet læser koden fra udklipsholderen og rydder den bagefter.");
    println!("   Indsæt IKKE koden nogen andre steder (heller ikke i chatten).\n");
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", LOGIN_URL]).spawn();
    let mut clipboard = arboard::Clipboard::new().expect("open clipboard");
    let code = loop {
        print!("Tryk Enter, når siden er kopieret… ");
        use std::io::Write;
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).ok();
        let text = clipboard.get_text().unwrap_or_default();
        match extract_code(&text) {
            Some(c) => break c,
            None => println!("Fandt ingen authorizationCode i udklipsholderen. Prøv igen."),
        }
    };
    let _ = clipboard.set_text(String::new()); // don't leave the code lying around

    let mut egs = EpicGames::new();
    if !egs.auth_code(None, Some(code)).await {
        eprintln!("\nLogin fejlede (koden er kun gyldig i ca. 5 min og kun én gang). Kør programmet igen.");
        std::process::exit(1);
    }
    println!("\nLogget ind ✓");
    let account_id = egs.user_details().account_id.unwrap_or_default();

    let Some(library) = egs.fab_library_items(account_id).await else {
        eprintln!("Kunne ikke hente Fab-biblioteket.");
        std::process::exit(1);
    };
    println!("Fab-bibliotek: {} varer", library.results.len());

    // Index library by artifact id and by legacy item id.
    let mut by_artifact = HashMap::new();
    let mut by_item = HashMap::new();
    for asset in &library.results {
        if let Some(id) = &asset.legacy_item_id {
            by_item.insert(id.clone(), asset);
        }
        for pv in &asset.project_versions {
            by_artifact.insert(pv.artifact_id.clone(), asset);
        }
    }

    println!("\n{:<44} {:>10} {:>10} {:>10}  RESULTAT", "PLUGIN (motor)", "LOKAL", "BIBLIOTEK", "MANIFEST");
    let (mut newer, mut same, mut unknown) = (0, 0, 0);
    for e in &fab {
        let engine = e.install_location.rsplit('\\').next().unwrap_or("");
        let local_cl = changelist(&e.app_version);
        let Some(asset) = by_artifact.get(&e.artifact_id).or_else(|| by_item.get(&e.item_id)) else {
            println!("{:<44} {:>10} {:>10} {:>10}  IKKE I BIBLIOTEK", format!("{} ({engine})", e.artifact_id), fmt(local_cl), "-", "-");
            unknown += 1;
            continue;
        };
        let title: String = asset.title.chars().take(30).collect();
        // Library: build for this artifact on Windows.
        let lib_cl = asset
            .project_versions
            .iter()
            .filter(|pv| pv.artifact_id == e.artifact_id)
            .flat_map(|pv| pv.build_versions.iter())
            .filter(|b| b.platform.eq_ignore_ascii_case("Windows"))
            .filter_map(|b| changelist(&b.build_version))
            .max();
        // Manifest: what Fab would actually let us download now.
        let man_cl = match egs.fab_asset_manifest(&e.artifact_id, &asset.asset_namespace, &asset.asset_id, Some("Windows")).await {
            Ok(infos) => infos.iter().filter_map(|i| changelist(&i.build_version)).max(),
            Err(err) => {
                eprintln!("   manifest-fejl for {}: {:?}", e.artifact_id, err);
                None
            }
        };
        let best = lib_cl.max(man_cl);
        let verdict = match (local_cl, best) {
            (Some(l), Some(b)) if b > l => {
                newer += 1;
                "NYERE FINDES ⬆"
            }
            (Some(_), Some(_)) => {
                same += 1;
                "opdateret"
            }
            _ => {
                unknown += 1;
                "ukendt"
            }
        };
        println!("{:<44} {:>10} {:>10} {:>10}  {verdict}", format!("{title} ({engine})"), fmt(local_cl), fmt(lib_cl), fmt(man_cl));
    }
    println!("\nOpsummering: {newer} med nyere version · {same} opdateret · {unknown} ukendt");
    println!("(Intet er gemt. Login-koden og tokens er glemt, når programmet lukker.)");
}

/// Accepts the whole JSON page or the bare 32-hex code.
fn extract_code(text: &str) -> Option<String> {
    let text = text.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        return v.get("authorizationCode")?.as_str().map(str::to_string);
    }
    let bare = text.trim_matches('"');
    (bare.len() == 32 && bare.chars().all(|c| c.is_ascii_hexdigit())).then(|| bare.to_string())
}

fn fmt(v: Option<u64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "-".into())
}
