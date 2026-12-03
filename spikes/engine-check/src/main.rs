//! Spike: newest UE builds from Epic vs installed engines. Never prints tokens.
use easyue_core::engines::read_launcher_installed;
use easyue_core::fab_updates::changelist;
use egs_api::api::types::account::UserData;
use egs_api::EpicGames;
use keyring::Entry;

const SERVICE: &str = "EasyUE";
const USER: &str = "epic-account";

fn load() -> Option<String> {
    let n: usize = Entry::new(SERVICE, USER).ok()?.get_password().ok()?.parse().ok()?;
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&Entry::new(SERVICE, &format!("{USER}.{i}")).ok()?.get_password().ok()?);
    }
    Some(s)
}

fn save(json: &str) {
    // Same chunk format as src-tauri/src/token_store.rs (only used if tokens rotated).
    let chars: Vec<char> = json.chars().collect();
    let chunks: Vec<String> = chars.chunks(1000).map(|c| c.iter().collect()).collect();
    for (i, c) in chunks.iter().enumerate() {
        Entry::new(SERVICE, &format!("{USER}.{i}")).unwrap().set_password(c).unwrap();
    }
    Entry::new(SERVICE, USER).unwrap().set_password(&chunks.len().to_string()).unwrap();
}

#[tokio::main]
async fn main() {
    let before = load().expect("no stored EasyUE login");
    let data: UserData = serde_json::from_str(&before).expect("bad stored json");
    let mut egs = EpicGames::new();
    egs.set_user_details(data);
    match egs.try_login().await {
        Ok(true) => {}
        other => { println!("login failed: {:?}", other.map_err(|e| e.to_string())); return; }
    }
    let after = serde_json::to_string(&egs.user_details()).unwrap();
    if after != before { save(&after); println!("(tokens rotated: saved back)"); }

    let assets = match egs.try_list_assets(None, None).await {
        Ok(a) => a,
        Err(e) => { println!("list_assets failed: {e}"); return; }
    };
    println!("assets total: {}", assets.len());
    let mut ue: Vec<_> = assets.iter().filter(|a| a.namespace == "ue" || a.app_name.starts_with("UE_")).collect();
    ue.sort_by(|a, b| a.app_name.cmp(&b.app_name));
    for a in &ue {
        println!("EPIC  {:<12} ns={:<4} label={} build={} cl={:?}", a.app_name, a.namespace, a.label_name, a.build_version, changelist(&a.build_version));
    }
    let local = read_launcher_installed(std::path::Path::new(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat"));
    for l in local.iter().filter(|l| l.app_name.starts_with("UE_")) {
        let remote = ue.iter().find(|a| a.app_name == l.app_name);
        let (lc, rc) = (changelist(&l.app_version), remote.and_then(|r| changelist(&r.build_version)));
        let verdict = match (lc, rc) { (Some(a), Some(b)) if b > a => "NYERE FINDES", (Some(_), Some(_)) => "opdateret", _ => "ukendt" };
        println!("LOCAL {:<12} {} -> {}", l.app_name, l.app_version, verdict);
    }
}
