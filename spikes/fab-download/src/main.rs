//! Spike: download the newest ScreenFade (UE 5.8) from Epic's CDN into a temp
//! folder and verify every file against the manifest. Never prints tokens or URLs.
use easyue_core::engines::read_launcher_installed;
use egs_api::api::types::account::UserData;
use egs_api::api::types::chunk::Chunk;
use egs_api::EpicGames;
use keyring::Entry;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const SERVICE: &str = "EasyUE";
const USER: &str = "epic-account";
const ARTIFACT: &str = "ScreenFa843b6739caa7V15";
const OUT: &str = r"C:\dev-build\fab-spike";

fn load() -> Option<String> {
    let n: usize = Entry::new(SERVICE, USER).ok()?.get_password().ok()?.parse().ok()?;
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&Entry::new(SERVICE, &format!("{USER}.{i}")).ok()?.get_password().ok()?);
    }
    Some(s)
}

fn save(json: &str) {
    let chars: Vec<char> = json.chars().collect();
    let chunks: Vec<String> = chars.chunks(1000).map(|c| c.iter().collect()).collect();
    for (i, c) in chunks.iter().enumerate() {
        Entry::new(SERVICE, &format!("{USER}.{i}")).unwrap().set_password(c).unwrap();
    }
    Entry::new(SERVICE, USER).unwrap().set_password(&chunks.len().to_string()).unwrap();
}

fn host(u: &str) -> String {
    u.split('/').nth(2).unwrap_or("?").to_string()
}

fn walk(dir: &Path, base: &Path, out: &mut HashSet<String>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out);
            } else if let Ok(rel) = p.strip_prefix(base) {
                out.insert(rel.to_string_lossy().replace('\\', "/").to_lowercase());
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let before = load().expect("no stored EasyUE login");
    let mut egs = EpicGames::new();
    egs.set_user_details(serde_json::from_str::<UserData>(&before).expect("bad stored json"));
    match egs.try_login().await {
        Ok(true) => {}
        other => { println!("login failed: {:?}", other.map_err(|e| e.to_string())); return; }
    }
    let after = serde_json::to_string(&egs.user_details()).unwrap();
    if after != before { save(&after); println!("(tokens rotated: saved back)"); }
    let account = egs.user_details().account_id.clone().unwrap();

    let local = read_launcher_installed(Path::new(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat"));
    let inst = local.iter().find(|e| e.artifact_id == ARTIFACT).expect("ScreenFade 5.8 not installed");
    println!("installed: {} {} at {}", inst.app_name, inst.app_version, inst.install_location.display());

    let lib = egs.try_fab_library_items(account).await.expect("library");
    let asset = lib.results.iter().find(|a| a.project_versions.iter().any(|v| v.artifact_id == ARTIFACT)).expect("asset not in library");
    println!("asset: {} ns={} id={}", asset.title, asset.asset_namespace, asset.asset_id);

    let infos = egs.fab_asset_manifest(ARTIFACT, &asset.asset_namespace, &asset.asset_id, Some("Windows")).await.expect("fab_asset_manifest");
    println!("download infos: {}", infos.len());
    let info = infos.into_iter().next().expect("no download info");
    println!("build {} format {} type {} bases {:?}", info.build_version, info.asset_format, info.type_field,
        info.distribution_point_base_urls.iter().map(|u| host(u)).collect::<Vec<_>>());

    let mut manifest = None;
    for base in info.distribution_point_base_urls.clone() {
        match egs.fab_download_manifest(info.clone(), &base).await {
            Ok(m) => { println!("manifest from {}", host(&base)); manifest = Some(m); break; }
            Err(e) => println!("manifest from {} failed: {e}", host(&base)),
        }
    }
    let m = manifest.expect("no manifest");
    let files = m.files();
    println!("manifest v{} app={} build={} files={} download={} B total={} B",
        m.manifest_file_version, m.app_name_string, m.build_version_string, files.len(), m.total_download_size(), m.total_size());

    let client = reqwest::Client::new();
    let mut cache: HashMap<String, Vec<u8>> = HashMap::new();
    let out = PathBuf::from(OUT);
    let _ = std::fs::remove_dir_all(&out);
    let (mut ok, mut bad, mut bytes) = (0, 0, 0u64);
    let mut names: Vec<_> = files.keys().cloned().collect();
    names.sort();
    for name in &names {
        let f = &files[name];
        let mut data = Vec::new();
        for part in &f.file_chunk_parts {
            if !cache.contains_key(&part.guid) {
                let url = part.link.as_ref().expect("chunk without link");
                let resp = client.get(url.as_str()).send().await.expect("chunk request");
                let status = resp.status();
                let body = resp.bytes().await.expect("chunk body").to_vec();
                if !status.is_success() { println!("chunk {} -> HTTP {status}", part.guid); return; }
                let c = Chunk::from_vec(body).expect("chunk parse");
                cache.insert(part.guid.clone(), c.data);
            }
            let c = &cache[&part.guid];
            let (o, s) = (part.offset as usize, part.size as usize);
            data.extend_from_slice(&c[o..o + s]);
        }
        let hash: String = Sha1::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        if hash.eq_ignore_ascii_case(&f.file_hash) { ok += 1 } else { bad += 1; println!("HASH MISMATCH {name}") }
        bytes += data.len() as u64;
        let dest = out.join(name);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, &data).unwrap();
    }
    println!("files ok={ok} bad={bad} bytes={bytes} chunks={}", cache.len());
    println!("first files: {:?}", names.iter().take(6).collect::<Vec<_>>());

    // Compare with the installed plugin folder (read-only).
    let mut have = HashSet::new();
    walk(&inst.install_location, &inst.install_location, &mut have);
    let mut got = HashSet::new();
    walk(&out, &out, &mut got);
    let only_new: Vec<_> = got.difference(&have).take(8).collect();
    let only_old: Vec<_> = have.difference(&got).take(8).collect();
    println!("installed files={} downloaded files={} common={}", have.len(), got.len(), got.intersection(&have).count());
    println!("only in download (first 8): {only_new:?}");
    println!("only installed (first 8): {only_old:?}");
    // The new .uplugin version, if present.
    for n in &names {
        if n.to_lowercase().ends_with(".uplugin") {
            let txt = std::fs::read_to_string(out.join(n)).unwrap_or_default();
            let v: serde_json::Value = serde_json::from_str(txt.trim_start_matches('\u{feff}')).unwrap_or_default();
            println!("{n}: VersionName={} EngineVersion={}", v["VersionName"], v["EngineVersion"]);
        }
    }
}
