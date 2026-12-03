//! Downloads one Fab plugin build from Epic's CDN into a staging folder.
//! Every file is assembled from its chunks and SHA1-checked against the
//! manifest before it is written. Chunks stay in memory only while a later
//! file still needs them. Signed URLs are never logged or shown: errors name
//! only the CDN host.

use crate::auth::{map_err, Session};
use crate::{with_timeout, EpicError};
use easyue_core::install_paths::{plan_layout, PathError, PluginLayout};
use egs_api::api::types::chunk::Chunk;
use egs_api::api::types::download_manifest::{DownloadManifest, FileManifestList};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Chunks fetched at the same time.
const PARALLEL: usize = 4;
/// Tries per CDN host for one chunk.
const TRIES: usize = 3;

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("{0}")]
    Epic(EpicError),
    #[error("mistænkelig sti i manifestet: {0:?}")]
    BadPath(PathError),
    #[error("forkert kontrolsum: {0}")]
    HashMismatch(String),
    #[error("netværk: {0}")]
    Network(String),
    #[error("afbrudt")]
    Cancelled,
    #[error("disken er fuld")]
    DiskFull,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done_bytes: u64,
    pub total_bytes: u64,
}

pub struct PreparedDownload {
    pub layout: PluginLayout,
    pub build_version: String,
    pub app_name: String,
    pub download_bytes: u128,
    pub total_bytes: u128,
    /// The manifest exactly as Epic served it (written to `.egstore`).
    pub manifest_raw: Vec<u8>,
    files: HashMap<String, FileManifestList>,
    /// The CDN base the manifest came from, then the others (fallbacks).
    bases: Vec<String>,
}

pub(crate) fn host(u: &str) -> String {
    u.split('/').nth(2).unwrap_or("CDN").to_string()
}

/// Manifest for the newest Windows build of `artifact_id`. Call with the
/// session lock held (after `refresh`).
pub async fn prepare(session: &mut Session, artifact_id: &str, namespace: &str, asset_id: &str) -> Result<PreparedDownload, DownloadError> {
    let egs = &session.egs;
    let infos = with_timeout(async { egs.fab_asset_manifest(artifact_id, namespace, asset_id, Some("Windows")).await.map_err(map_err) })
        .await
        .map_err(DownloadError::Epic)?;
    let info = infos.into_iter().next().ok_or_else(|| DownloadError::Network("Epic gav ingen download".into()))?;
    let mut last = String::from("Epic gav ingen CDN-adresse");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| DownloadError::Network("kunne ikke starte HTTP-klient".into()))?;
    // The raw bytes are kept: Epic's records store this exact manifest.
    for (i, base) in info.distribution_point_base_urls.iter().enumerate() {
        let Some(point) = info.get_distribution_point_by_base_url(base) else { continue };
        let raw = match fetch_bytes(&client, &point.manifest_url).await {
            Some(r) => r,
            None => {
                last = format!("{} svarede ikke", host(base));
                continue;
            }
        };
        let Some(mut m) = DownloadManifest::parse(raw.clone()) else {
            last = format!("{} sendte et ulæseligt manifest", host(base));
            continue;
        };
        set_source_url(&mut m, base);
        let mut bases = vec![base.clone()];
        bases.extend(info.distribution_point_base_urls.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| b.clone()));
        return from_manifest(m, raw, info.build_version.clone(), bases);
    }
    Err(DownloadError::Network(last))
}

/// What egs-api's private `set_custom_field("SourceURL", …)` does: chunk
/// links in `files()` are built from it.
pub(crate) fn set_source_url(m: &mut DownloadManifest, base: &str) {
    m.custom_fields.get_or_insert_with(Default::default).insert("SourceURL".into(), base.to_string());
}

/// GET with a few tries; None on failure (the URL is never logged).
pub(crate) async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    for attempt in 0..TRIES {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(500 * attempt as u64)).await;
        }
        let Ok(resp) = client.get(url).send().await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        if let Ok(b) = resp.bytes().await {
            return Some(b.to_vec());
        }
    }
    None
}

fn from_manifest(m: DownloadManifest, manifest_raw: Vec<u8>, build_version: String, bases: Vec<String>) -> Result<PreparedDownload, DownloadError> {
    let files = m.files();
    let mut names: Vec<String> = files.keys().cloned().collect();
    names.sort();
    let layout = plan_layout(&names).map_err(DownloadError::BadPath)?;
    Ok(PreparedDownload {
        layout,
        build_version,
        app_name: m.app_name_string.clone(),
        download_bytes: m.total_download_size(),
        total_bytes: m.total_size(),
        manifest_raw,
        files,
        bases,
    })
}

/// Number of file parts that use each chunk guid.
pub(crate) fn chunk_uses(files: &[Vec<String>]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for parts in files {
        for g in parts {
            *m.entry(g.clone()).or_insert(0) += 1;
        }
    }
    m
}

/// Appends `chunk[off..off+size]` to `out` and the hash. Ok(false) when
/// the range falls outside the chunk.
pub(crate) fn write_part(out: &mut impl std::io::Write, h: &mut Sha1, chunk: &[u8], off: u32, size: u32) -> std::io::Result<bool> {
    let (o, n) = (off as usize, size as usize);
    let Some(slice) = o.checked_add(n).and_then(|e| chunk.get(o..e)) else { return Ok(false) };
    out.write_all(slice)?;
    h.update(slice);
    Ok(true)
}

/// Up to `limit` distinct chunk guids, from part `from` on, that are not cached.
pub(crate) fn next_batch(parts: &[String], from: usize, cached: impl Fn(&str) -> bool, limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in parts.iter().skip(from) {
        if out.len() >= limit {
            break;
        }
        if !cached(g) && !out.contains(g) {
            out.push(g.clone());
        }
    }
    out
}

pub(crate) fn hex(h: Sha1) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
pub(crate) fn sha1_hex(data: &[u8]) -> String {
    hex(Sha1::new_with_prefix(data))
}

/// Every download ends here: on error the staging folder is removed.
pub(crate) fn finish(staging: &Path, r: Result<(), DownloadError>) -> Result<(), DownloadError> {
    if r.is_err() && staging.exists() {
        let _ = std::fs::remove_dir_all(staging);
    }
    r
}

/// The same chunk path on each CDN base, the manifest's own base first.
pub(crate) fn candidate_urls(link: &str, bases: &[String]) -> Vec<String> {
    let first = &bases[0];
    let mut v = vec![link.to_string()];
    if let Some(rest) = link.strip_prefix(first.trim_end_matches('/')) {
        for b in &bases[1..] {
            v.push(format!("{}{rest}", b.trim_end_matches('/')));
        }
    }
    v
}

pub(crate) async fn fetch_chunk(client: &reqwest::Client, urls: &[String]) -> Result<(Vec<u8>, u64), DownloadError> {
    let mut last = String::from("CDN");
    for u in urls {
        for attempt in 0..TRIES {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(500 * attempt as u64)).await;
            }
            let Ok(resp) = client.get(u).send().await else { continue };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(body) = resp.bytes().await else { continue };
            let len = body.len() as u64;
            if let Some(c) = Chunk::from_vec(body.to_vec()) {
                return Ok((c.data, len));
            }
        }
        last = host(u);
    }
    Err(DownloadError::Network(format!("{last} svarede ikke")))
}

/// Downloads every file into `staging/<rel>`. Needs no session.
pub async fn download_to(
    p: &PreparedDownload,
    staging: &Path,
    cancel: Arc<AtomicBool>,
    on_progress: impl Fn(Progress) + Send + Sync,
) -> Result<(), DownloadError> {
    let r = run(p, staging, &cancel, &on_progress).await;
    finish(staging, r)
}

async fn run(p: &PreparedDownload, staging: &Path, cancel: &AtomicBool, on_progress: &(impl Fn(Progress) + Send + Sync)) -> Result<(), DownloadError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| DownloadError::Network("kunne ikke starte HTTP-klient".into()))?;
    let total = p.download_bytes as u64;
    let mut done = 0u64;
    let ordered: Vec<&FileManifestList> = p.layout.files.iter().map(|f| &p.files[&f.manifest_name]).collect();
    let mut uses = chunk_uses(&ordered.iter().map(|f| f.file_chunk_parts.iter().map(|c| c.guid.clone()).collect()).collect::<Vec<_>>());
    let mut cache: HashMap<String, Vec<u8>> = HashMap::new();
    std::fs::create_dir_all(staging)?;

    // Parts are written straight to the file and hashed on the way; a chunk
    // is dropped as soon as no later part needs it. A bad hash fails the job,
    // and `finish` removes staging (it is never inside the engine).
    for (planned, f) in p.layout.files.iter().zip(&ordered) {
        let dest = staging.join(&planned.rel);
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(&dest)?);
        let mut h = Sha1::new();
        let guids: Vec<String> = f.file_chunk_parts.iter().map(|c| c.guid.clone()).collect();
        for (i, part) in f.file_chunk_parts.iter().enumerate() {
            if !cache.contains_key(&part.guid) {
                if cancel.load(Ordering::SeqCst) {
                    return Err(DownloadError::Cancelled);
                }
                let batch = next_batch(&guids, i, |g| cache.contains_key(g), PARALLEL);
                let mut set = tokio::task::JoinSet::new();
                for g in batch {
                    let link = f
                        .file_chunk_parts
                        .iter()
                        .find(|c| c.guid == g)
                        .and_then(|c| c.link.as_ref())
                        .ok_or_else(|| DownloadError::Network("manifest uden chunk-adresse".into()))?;
                    let (client, urls) = (client.clone(), candidate_urls(link.as_str(), &p.bases));
                    set.spawn(async move { (g, fetch_chunk(&client, &urls).await) });
                }
                while let Some(joined) = set.join_next().await {
                    let (g, r) = joined.map_err(|_| DownloadError::Network("download-opgave stoppede".into()))?;
                    let (data, len) = r?;
                    done += len;
                    cache.insert(g, data);
                    on_progress(Progress { done_bytes: done.min(total), total_bytes: total });
                }
            }
            let chunk = &cache[&part.guid];
            if !write_part(&mut file, &mut h, chunk, part.offset as u32, part.size as u32)? {
                return Err(DownloadError::HashMismatch(f.filename.clone()));
            }
            if let Some(n) = uses.get_mut(&part.guid) {
                *n -= 1;
                if *n == 0 {
                    cache.remove(&part.guid);
                }
            }
        }
        std::io::Write::flush(&mut file)?;
        drop(file);
        if !hex(h).eq_ignore_ascii_case(&f.file_hash) {
            return Err(DownloadError::HashMismatch(f.filename.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_uses_counts_parts() {
        let u = chunk_uses(&[vec!["a".into(), "b".into()], vec!["a".into()]]);
        assert_eq!(u["a"], 2);
        assert_eq!(u["b"], 1);
    }

    #[test]
    fn write_part_streams_ranges_and_hashes() {
        // Review I3: parts go straight to the file; no whole-file buffer.
        let mut out = Vec::new();
        let mut h = Sha1::new();
        assert!(write_part(&mut out, &mut h, b"hello", 1, 3).unwrap());
        assert!(write_part(&mut out, &mut h, b"world", 0, 2).unwrap());
        assert_eq!(out, b"ellwo");
        assert_eq!(hex(h), sha1_hex(b"ellwo"));
        assert!(!write_part(&mut out, &mut Sha1::new(), b"hello", 4, 3).unwrap(), "range outside chunk");
    }

    #[test]
    fn next_batch_takes_few_distinct_missing_chunks_in_order() {
        // Review I3: only a few chunks are fetched (and held) at a time.
        let parts: Vec<String> = ["a", "b", "a", "c", "d", "e"].iter().map(|s| s.to_string()).collect();
        let cached = |g: &str| g == "b";
        assert_eq!(next_batch(&parts, 0, cached, 2), vec!["a", "c"]);
        assert_eq!(next_batch(&parts, 4, cached, 4), vec!["d", "e"]);
        assert!(next_batch(&parts, 6, cached, 4).is_empty());
    }

    #[test]
    fn sha1_hex_matches_known() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn failed_or_cancelled_download_removes_staging() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().join("st");
        std::fs::create_dir_all(s.join("a")).unwrap();
        assert!(matches!(finish(&s, Err(DownloadError::Cancelled)), Err(DownloadError::Cancelled)));
        assert!(!s.exists());
        std::fs::create_dir_all(&s).unwrap();
        assert!(finish(&s, Ok(())).is_ok());
        assert!(s.exists(), "kept on success");
    }

    #[test]
    fn fallback_urls_swap_only_the_base() {
        let bases = vec!["https://a.example/Builds/x".to_string(), "https://b.example/Builds/x/".to_string()];
        let v = candidate_urls("https://a.example/Builds/x/ChunksV4/01/AB_CD.chunk", &bases);
        assert_eq!(v, vec!["https://a.example/Builds/x/ChunksV4/01/AB_CD.chunk", "https://b.example/Builds/x/ChunksV4/01/AB_CD.chunk"]);
        assert_eq!(candidate_urls("https://other/c.chunk", &bases).len(), 1);
    }
}
