//! Spike (F4): fetch the UE_5.8 manifest from Epic, compare it byte-for-byte
//! with the installed .egstore copy, and list install tags with sizes.
//! Never prints tokens or full URLs (hosts only).
use egs_api::api::types::account::UserData;
use egs_api::api::types::download_manifest::DownloadManifest;
use egs_api::EpicGames;
use keyring::Entry;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

const SERVICE: &str = "EasyUE";
const USER: &str = "epic-account";
const ENGINE: &str = r"F:\UE_5.8";
const LOCAL_MANIFEST: &str = r"F:\UE_5.8\.egstore\CA2AEA8F2FE571A7FF17B995E740E32A.manifest";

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

fn sha1_hex(d: &[u8]) -> String {
    Sha1::digest(d).iter().map(|b| format!("{b:02x}")).collect()
}

struct R<'a> {
    d: &'a [u8],
    p: usize,
}
impl<'a> R<'a> {
    fn u8(&mut self) -> u8 { let v = self.d[self.p]; self.p += 1; v }
    fn u32(&mut self) -> u32 { let v = u32::from_le_bytes(self.d[self.p..self.p + 4].try_into().unwrap()); self.p += 4; v }
    fn i32(&mut self) -> i32 { self.u32() as i32 }
    fn skip(&mut self, n: usize) { self.p += n; }
    fn fstring(&mut self) -> String {
        let len = self.i32();
        if len == 0 { return String::new(); }
        if len > 0 {
            let s = &self.d[self.p..self.p + len as usize];
            self.p += len as usize;
            String::from_utf8_lossy(&s[..s.len() - 1]).into_owned()
        } else {
            let n = (-len) as usize;
            let u: Vec<u16> = (0..n).map(|i| u16::from_le_bytes([self.d[self.p + 2 * i], self.d[self.p + 2 * i + 1]])).collect();
            self.p += 2 * n;
            String::from_utf16_lossy(&u[..n - 1])
        }
    }
}

/// filename -> install tags, read straight from the binary manifest.
fn tags_of(raw: &[u8]) -> Option<HashMap<String, Vec<String>>> {
    let mut h = R { d: raw, p: 0 };
    if h.u32() != 0x44BEC00C { println!("not a binary manifest (json?)"); return None; }
    let header_size = h.u32() as usize;
    let _data_size = h.u32();
    let compressed_size = h.u32() as usize;
    h.skip(20);
    let stored_as = h.u8();
    let body: Vec<u8> = if stored_as & 1 == 1 {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&raw[header_size..header_size + compressed_size]).read_to_end(&mut out).ok()?;
        out
    } else {
        raw[header_size..].to_vec()
    };
    let mut r = R { d: &body, p: 0 };
    let meta = r.u32() as usize; r.skip(meta - 4);
    let chunks = r.u32() as usize; r.skip(chunks - 4);
    let _fm_size = r.u32();
    let _ver = r.u8();
    let count = r.u32() as usize;
    let names: Vec<String> = (0..count).map(|_| r.fstring()).collect();
    for _ in 0..count { r.fstring(); } // symlinks
    r.skip(20 * count); // hashes
    r.skip(count); // flags
    let mut out = HashMap::new();
    for n in &names {
        let c = r.u32();
        out.insert(n.clone(), (0..c).map(|_| r.fstring()).collect());
    }
    Some(out)
}

fn report(label: &str, raw: &[u8]) {
    let Some(m) = DownloadManifest::parse(raw.to_vec()) else { println!("{label}: egs-api parse failed"); return };
    let files: HashMap<String, &egs_api::api::types::download_manifest::FileManifestList> = m.file_manifest_list.iter().map(|f| (f.filename.clone(), f)).collect();
    println!("{label}: app={} build={} files={} total={:.1} GB download={:.1} GB",
        m.app_name_string, m.build_version_string, files.len(), m.total_size() as f64 / 1e9, m.total_download_size() as f64 / 1e9);
    let Some(tags) = tags_of(raw) else { return };
    let mut by_tag: BTreeMap<String, (usize, u128, usize)> = BTreeMap::new();
    for (name, f) in &files {
        let t = tags.get(name).cloned().unwrap_or_default();
        let key = if t.is_empty() { "(ingen tag = altid)".to_string() } else { t.join("+") };
        let e = by_tag.entry(key).or_insert((0, 0, 0));
        e.0 += 1;
        e.1 += f.size();
        if Path::new(ENGINE).join(name).exists() { e.2 += 1; }
    }
    for (k, (n, size, present)) in by_tag {
        println!("  tag {k:<45} files={n:<7} {:>7.2} GB  on disk {present}/{n}", size as f64 / 1e9);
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

    let local = std::fs::read(LOCAL_MANIFEST).expect("local manifest");
    println!("local .egstore manifest: {} bytes sha1={}", local.len(), sha1_hex(&local));
    report("LOCAL", &local);

    let assets = match egs.try_list_assets(None, None).await {
        Ok(a) => a,
        Err(e) => { println!("list_assets failed: {e}"); return; }
    };
    let a = assets.iter().find(|a| a.app_name == "UE_5.8").expect("UE_5.8 not in assets");
    println!("asset UE_5.8 build={} item={} label={}", a.build_version, a.catalog_item_id, a.label_name);

    let am = match egs.try_asset_manifest(Some("Windows".into()), Some("Live".into()), Some("ue".into()), Some(a.catalog_item_id.clone()), Some("UE_5.8".into())).await {
        Ok(m) => m,
        Err(e) => { println!("asset_manifest failed: {e}"); return; }
    };
    let el = &am.elements[0];
    println!("element build={} hash={} manifests={}", el.build_version, el.hash, el.manifests.len());
    let client = reqwest::Client::new();
    for m in &el.manifests {
        let mut url = m.uri.clone();
        for q in &m.query_params { url.query_pairs_mut().append_pair(&q.name, &q.value); }
        let host = m.uri.host_str().unwrap_or("?").to_string();
        match client.get(url.as_str()).send().await {
            Ok(r) if r.status().is_success() => {
                let raw = r.bytes().await.unwrap().to_vec();
                println!("remote from {host}: {} bytes sha1={} same_as_local={}", raw.len(), sha1_hex(&raw), raw == local);
                report("REMOTE", &raw);
                break;
            }
            Ok(r) => println!("remote from {host}: HTTP {}", r.status()),
            Err(_) => println!("remote from {host}: request failed"),
        }
    }

    match egs.try_asset_info(a).await {
        Ok(Some(info)) => {
            let v = serde_json::to_value(&info).unwrap_or_default();
            let s = v.to_string();
            for key in ["1B850664276C402C99DF100AA3929941", "InstallComponent", "SelectiveDownload", "installOptions", "customAttributes"] {
                if let Some(i) = s.to_lowercase().find(&key.to_lowercase()) {
                    println!("catalog has '{key}': ...{}...", &s[i.saturating_sub(80)..(i + 300).min(s.len())]);
                }
            }
        }
        other => println!("asset_info: {:?}", other.map(|o| o.is_some()).map_err(|e| e.to_string())),
    }
}
