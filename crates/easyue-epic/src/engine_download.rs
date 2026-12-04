//! Engine manifests from Epic and resumable file download into
//! `<engine>\.egstore\bps`. Files already in bps with the right SHA1 are
//! kept; cancelling keeps bps so the next attempt continues. Chunk memory is
//! capped. Signed URLs are never logged (host names only).

use crate::auth::{map_err, Session};
use crate::download::{candidate_urls, fetch_bytes, fetch_chunk, hex, host, write_part, DownloadError, Progress};
use crate::{with_timeout, EpicError};
use easyue_core::engine_diff::FileEntry;
use easyue_core::install_paths::safe_rel;
use easyue_core::manifest_tags::read_file_tags;
use egs_api::api::types::download_manifest::{DownloadManifest, FileManifestList};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Chunk memory cap; the oldest chunk is dropped first and fetched again if needed.
pub const CACHE_LIMIT: usize = 512 * 1024 * 1024;
/// Chunks fetched together, looking ahead across files (many small files).
const LOOKAHEAD: usize = 16;

pub struct EngineManifest {
    pub raw: Vec<u8>,
    pub build_version: String,
    pub app_name: String,
    pub item_id: String,
    pub namespace: String,
    pub entries: Vec<FileEntry>,
    files: HashMap<String, FileManifestList>,
    bases: Vec<String>,
}

/// File list with SHA1, size and tags, from manifest bytes (no network).
pub fn parse_local_manifest(raw: Vec<u8>) -> Option<Vec<FileEntry>> {
    let tags = read_file_tags(&raw).ok()?;
    let m = DownloadManifest::parse(raw)?;
    Some(
        m.file_manifest_list
            .iter()
            .map(|f| FileEntry { name: f.filename.clone(), sha1: f.file_hash.clone(), size: f.size() as u64, tags: tags.get(&f.filename).cloned().unwrap_or_default() })
            .collect(),
    )
}

fn dir_of(u: &reqwest::Url) -> String {
    let mut d = u.clone();
    d.set_query(None);
    d.set_fragment(None);
    let s = d.to_string();
    match s.rfind('/') {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

const EPIC_DOWN: &str = "Epic is not responding right now. Try again later.";

/// Newest Windows build of `app_name` (e.g. "UE_5.8"). Call with the session
/// lock held, after `refresh`.
pub async fn fetch_engine_manifest(session: &mut Session, app_name: &str) -> Result<EngineManifest, DownloadError> {
    let egs = &mut session.egs;
    // Spec 6.8.3 (F1): the assets call never logs out.
    let assets = with_timeout(async { egs.try_list_assets(None, None).await.map_err(crate::engines::map_assets_err) })
        .await
        .map_err(|_| DownloadError::Network(EPIC_DOWN.into()))?;
    let a = assets.into_iter().find(|a| a.app_name == app_name).ok_or_else(|| DownloadError::Network(format!("{app_name} is not available from Epic")))?;
    let am = with_timeout(async {
        egs.try_asset_manifest(Some("Windows".into()), Some("Live".into()), Some("ue".into()), Some(a.catalog_item_id.clone()), Some(app_name.into()))
            .await
            .map_err(map_err)
    })
    .await
    .map_err(|e| match e {
        EpicError::LoginFailed => DownloadError::Epic(EpicError::LoginFailed),
        _ => DownloadError::Network(EPIC_DOWN.into()),
    })?;
    let el = am.elements.into_iter().next().ok_or_else(|| DownloadError::Network(EPIC_DOWN.into()))?;
    let dirs: Vec<String> = el.manifests.iter().map(|m| dir_of(&m.uri)).collect();
    let client = reqwest::Client::builder().timeout(Duration::from_secs(120)).build().map_err(|_| DownloadError::Network("could not start the HTTP client".into()))?;
    let mut last = EPIC_DOWN.to_string();
    for (i, m) in el.manifests.iter().enumerate() {
        let mut url = m.uri.clone();
        for q in &m.query_params {
            url.query_pairs_mut().append_pair(&q.name, &q.value);
        }
        let Some(raw) = fetch_bytes(&client, url.as_str()).await else {
            last = format!("{} did not respond", host(m.uri.as_str()));
            continue;
        };
        let Ok(tags) = read_file_tags(&raw) else {
            last = format!("{} sent an unreadable manifest", host(m.uri.as_str()));
            continue;
        };
        let Some(mut man) = DownloadManifest::parse(raw.clone()) else { continue };
        man.custom_fields.get_or_insert_with(Default::default).insert("SourceURL".into(), dirs[i].clone());
        let entries = man
            .file_manifest_list
            .iter()
            .map(|f| FileEntry { name: f.filename.clone(), sha1: f.file_hash.clone(), size: f.size() as u64, tags: tags.get(&f.filename).cloned().unwrap_or_default() })
            .collect();
        let mut bases = vec![dirs[i].clone()];
        bases.extend(dirs.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, d)| d.clone()));
        return Ok(EngineManifest {
            raw,
            build_version: el.build_version.clone(),
            app_name: app_name.to_string(),
            item_id: a.catalog_item_id.clone(),
            namespace: a.namespace.clone(),
            entries,
            files: man.files(),
            bases,
        });
    }
    Err(DownloadError::Network(last))
}

/// Chunk cache with a byte cap: oldest out first.
pub(crate) struct ChunkCache {
    map: HashMap<String, Vec<u8>>,
    order: VecDeque<String>,
    bytes: usize,
    limit: usize,
}

impl ChunkCache {
    pub(crate) fn new(limit: usize) -> Self {
        Self { map: HashMap::new(), order: VecDeque::new(), bytes: 0, limit }
    }
    pub(crate) fn get(&self, g: &str) -> Option<&Vec<u8>> {
        self.map.get(g)
    }
    pub(crate) fn contains(&self, g: &str) -> bool {
        self.map.contains_key(g)
    }
    /// Inserts and evicts the oldest chunks over the cap, never `keep`.
    pub(crate) fn insert(&mut self, g: String, data: Vec<u8>, keep: &[String]) {
        if let Some(old) = self.map.insert(g.clone(), data) {
            self.bytes -= old.len();
        } else {
            self.order.push_back(g.clone());
        }
        self.bytes += self.map[&g].len();
        let mut skipped = VecDeque::new();
        while self.bytes > self.limit {
            let Some(o) = self.order.pop_front() else { break };
            if keep.contains(&o) {
                skipped.push_back(o);
                continue;
            }
            self.remove(&o);
        }
        while let Some(s) = skipped.pop_back() {
            self.order.push_front(s);
        }
    }
    pub(crate) fn remove(&mut self, g: &str) {
        if let Some(d) = self.map.remove(g) {
            self.bytes -= d.len();
            self.order.retain(|x| x != g);
        }
    }
}

fn file_sha1(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex(h))
}

/// Names still to download: not in bps, or in bps with the wrong SHA1.
pub(crate) fn files_to_fetch(names: &[String], bps: &Path, entries: &HashMap<&str, &FileEntry>) -> Vec<String> {
    names
        .iter()
        .filter(|n| {
            let Some(e) = entries.get(n.as_str()) else { return true };
            let Ok(rel) = safe_rel(n) else { return true };
            file_sha1(&bps.join(rel)).is_none_or(|s| !s.eq_ignore_ascii_case(&e.sha1))
        })
        .cloned()
        .collect()
}

/// Windows "disk full" (112) and the portable kind become `DiskFull`.
pub(crate) fn map_io_err(e: std::io::Error) -> DownloadError {
    if e.raw_os_error() == Some(112) || e.kind() == std::io::ErrorKind::StorageFull {
        DownloadError::DiskFull
    } else {
        DownloadError::Io(e)
    }
}

/// Unlike plugin staging, bps is kept on every error (resume).
pub(crate) fn finish_engine(_bps: &Path, r: Result<(), DownloadError>) -> Result<(), DownloadError> {
    r
}

/// Builds `names` in `bps`. Progress counts file bytes (resumed files included).
pub async fn download_engine_files(m: &EngineManifest, names: &[String], bps: &Path, cancel: Arc<AtomicBool>, on_progress: impl Fn(Progress) + Send + Sync) -> Result<(), DownloadError> {
    let r = run(m, names, bps, &cancel, &on_progress).await;
    finish_engine(bps, r)
}

async fn run(m: &EngineManifest, names: &[String], bps: &Path, cancel: &AtomicBool, on_progress: &(impl Fn(Progress) + Send + Sync)) -> Result<(), DownloadError> {
    let by_name: HashMap<&str, &FileEntry> = m.entries.iter().map(|e| (e.name.as_str(), e)).collect();
    let total: u64 = names.iter().filter_map(|n| by_name.get(n.as_str())).map(|e| e.size).sum();
    let todo = tokio::task::block_in_place(|| files_to_fetch(names, bps, &by_name));
    let todo_bytes: u64 = todo.iter().filter_map(|n| by_name.get(n.as_str())).map(|e| e.size).sum();
    let mut done = total - todo_bytes;
    on_progress(Progress { done_bytes: done, total_bytes: total });

    let client = reqwest::Client::builder().timeout(Duration::from_secs(60)).build().map_err(|_| DownloadError::Network("could not start the HTTP client".into()))?;
    // Every part in download order, for look-ahead and use counts.
    let mut flat: Vec<(String, String)> = Vec::new(); // (guid, link)
    for n in &todo {
        let f = m.files.get(n).ok_or_else(|| DownloadError::Network("the manifest is missing a file".into()))?;
        for c in &f.file_chunk_parts {
            let link = c.link.as_ref().ok_or_else(|| DownloadError::Network("manifest uden chunk-adresse".into()))?;
            flat.push((c.guid.clone(), link.to_string()));
        }
    }
    let mut uses: HashMap<String, usize> = HashMap::new();
    for (g, _) in &flat {
        *uses.entry(g.clone()).or_default() += 1;
    }
    let mut cache = ChunkCache::new(CACHE_LIMIT);
    let mut pos = 0usize;

    for n in &todo {
        let f = &m.files[n];
        let rel = safe_rel(n).map_err(DownloadError::BadPath)?;
        let dest = bps.join(&rel);
        std::fs::create_dir_all(dest.parent().unwrap()).map_err(map_io_err)?;
        let mut file = std::io::BufWriter::new(std::fs::File::create(&dest).map_err(map_io_err)?);
        let mut h = Sha1::new();
        let written: Result<(), DownloadError> = async {
            for part in &f.file_chunk_parts {
                if !cache.contains(&part.guid) {
                    if cancel.load(Ordering::SeqCst) {
                        return Err(DownloadError::Cancelled);
                    }
                    let mut batch: Vec<(String, String)> = Vec::new();
                    for (g, l) in flat.iter().skip(pos) {
                        if batch.len() >= LOOKAHEAD {
                            break;
                        }
                        if !cache.contains(g) && !batch.iter().any(|(b, _)| b == g) {
                            batch.push((g.clone(), l.clone()));
                        }
                    }
                    let mut set = tokio::task::JoinSet::new();
                    for (g, l) in batch {
                        let (client, urls) = (client.clone(), candidate_urls(&l, &m.bases));
                        set.spawn(async move { (g, fetch_chunk(&client, &urls).await) });
                    }
                    while let Some(j) = set.join_next().await {
                        let (g, r) = j.map_err(|_| DownloadError::Network("download-opgave stoppede".into()))?;
                        let (data, _) = r?;
                        cache.insert(g, data, std::slice::from_ref(&part.guid));
                    }
                }
                let chunk = cache.get(&part.guid).ok_or_else(|| DownloadError::Network("chunk missing".into()))?;
                if !write_part(&mut file, &mut h, chunk, part.offset as u32, part.size as u32).map_err(map_io_err)? {
                    return Err(DownloadError::HashMismatch(f.filename.clone()));
                }
                done += part.size as u64;
                on_progress(Progress { done_bytes: done.min(total), total_bytes: total });
                pos += 1;
                if let Some(c) = uses.get_mut(&part.guid) {
                    *c -= 1;
                    if *c == 0 {
                        cache.remove(&part.guid);
                    }
                }
            }
            std::io::Write::flush(&mut file).map_err(map_io_err)?;
            Ok(())
        }
        .await;
        drop(file);
        if let Err(e) = written {
            let _ = std::fs::remove_file(&dest); // half a file is never kept
            return Err(e);
        }
        if !hex(h).eq_ignore_ascii_case(&f.file_hash) {
            let _ = std::fs::remove_file(&dest);
            return Err(DownloadError::HashMismatch(f.filename.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_evicts_oldest_over_limit() {
        let mut c = ChunkCache::new(10);
        c.insert("a".into(), vec![0; 4], &[]);
        c.insert("b".into(), vec![0; 4], &[]);
        c.insert("c".into(), vec![0; 4], &[]);
        assert!(!c.contains("a"));
        assert!(c.contains("b") && c.contains("c"));
        // The chunk the current part needs is never evicted.
        c.insert("d".into(), vec![0; 4], &["b".into()]);
        assert!(c.contains("b") && c.contains("d"));
        assert!(!c.contains("c"));
        c.remove("b");
        assert_eq!(c.bytes, 4);
    }

    #[test]
    fn resume_skips_files_with_matching_sha1() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Engine")).unwrap();
        std::fs::write(d.path().join("Engine/ok"), b"good").unwrap();
        std::fs::write(d.path().join("Engine/bad"), b"broken").unwrap();
        let e = |n: &str, s: &str| FileEntry { name: n.into(), sha1: s.into(), size: 4, tags: vec![] };
        let good = crate::download::sha1_hex(b"good");
        let list = [e("Engine/ok", &good), e("Engine/bad", &good), e("Engine/missing", &good)];
        let by: HashMap<&str, &FileEntry> = list.iter().map(|x| (x.name.as_str(), x)).collect();
        let names: Vec<String> = list.iter().map(|x| x.name.clone()).collect();
        assert_eq!(files_to_fetch(&names, d.path(), &by), ["Engine/bad", "Engine/missing"]);
    }

    #[test]
    fn disk_full_maps_to_diskfull() {
        assert!(matches!(map_io_err(std::io::Error::from_raw_os_error(112)), DownloadError::DiskFull));
        assert!(matches!(map_io_err(std::io::Error::other("x")), DownloadError::Io(_)));
    }

    #[test]
    fn cancel_keeps_bps() {
        let d = tempfile::tempdir().unwrap();
        let bps = d.path().join("bps");
        std::fs::create_dir_all(&bps).unwrap();
        assert!(matches!(finish_engine(&bps, Err(DownloadError::Cancelled)), Err(DownloadError::Cancelled)));
        assert!(bps.exists());
    }

    #[test]
    #[ignore]
    fn real_ue58_local_manifest_parses() {
        let raw = std::fs::read(r"F:\UE_5.8\.egstore\CA2AEA8F2FE571A7FF17B995E740E32A.manifest").unwrap();
        let e = parse_local_manifest(raw).unwrap();
        assert_eq!(e.len(), 355_818);
        assert!(e.iter().all(|f| f.sha1.len() == 40));
    }
}
