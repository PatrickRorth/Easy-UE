//! "Tilføj til projekt": copies an asset pack's `Content` files into a
//! project the user picked. Only new files are written, an existing file is
//! never overwritten, and projects under G:\FAB are never touched. What
//! EasyUE added is kept in `%APPDATA%\EasyUE\project-adds.json`, never in
//! the project.

use crate::fab_updates::LibraryVersion;
use crate::json::read_json;
use crate::model::normalize_path;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The new folder for "Opret projekt": `parent/name` with a clean name that
/// does not exist yet and is not under G:\FAB.
pub fn project_target(parent: &Path, name: &str) -> Result<PathBuf, &'static str> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()) {
        return Err("bad name");
    }
    if crate::install_paths::safe_rel(name).is_err() {
        return Err("bad name");
    }
    let target = parent.join(name);
    if is_protected(&target) {
        return Err("protected");
    }
    if target.exists() {
        return Err("exists");
    }
    Ok(target)
}

/// G:\FAB and everything under it (finished projects, never touched).
pub fn is_protected(path: &Path) -> bool {
    is_protected_under(path, Path::new(r"G:\FAB"))
}

/// Lowercase, `\` only, no trailing `\`, `\\?\` and `\\localhost\g$\` forms
/// turned into plain drive paths.
fn norm_text(p: &Path) -> String {
    let mut s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    if let Some(r) = s.strip_prefix(r"\\?\unc\") {
        s = format!(r"\\{r}");
    } else if let Some(r) = s.strip_prefix(r"\\?\") {
        s = r.to_string();
    }
    for host in [r"\\localhost\", r"\\127.0.0.1\"] {
        if let Some(r) = s.strip_prefix(host) {
            let b = r.as_bytes();
            if b.len() >= 2 && b[1] == b'$' && b[0].is_ascii_alphabetic() {
                s = format!("{}:{}", b[0] as char, &r[2..]);
            }
        }
    }
    s.trim_end_matches('\\').to_string()
}

fn text_under(p: &str, root: &str) -> bool {
    p == root || p.starts_with(&format!("{root}\\"))
}

/// `path` is `root` or inside it, also through junctions, links and `subst`
/// drives: the nearest existing folder is resolved. A folder that exists but
/// cannot be resolved counts as protected.
pub fn is_protected_under(path: &Path, root: &Path) -> bool {
    let root_text = norm_text(root);
    if text_under(&norm_text(path), &root_text) {
        return true;
    }
    let real_root = std::fs::canonicalize(root).map(|r| norm_text(&r)).unwrap_or(root_text);
    let mut existing = path;
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    while !existing.exists() {
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name);
                existing = parent;
            }
            _ => return false,
        }
    }
    let Ok(mut real) = std::fs::canonicalize(existing) else { return true };
    for name in rest.into_iter().rev() {
        real.push(name);
    }
    text_under(&norm_text(&real), &real_root)
}

/// "UE_5.10" -> (5, 10)
fn ue_version(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.strip_prefix("UE_")?.split_once('.')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// "5.8" or "5.8.1" -> (5, 8)
fn mm(s: &str) -> Option<(u32, u32)> {
    let mut it = s.split('.');
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

fn has_windows(v: &LibraryVersion) -> bool {
    v.builds.iter().any(|(p, _)| p.eq_ignore_ascii_case("windows"))
}

/// The pack version to add: newest engine version ≤ the project's; if none,
/// the oldest above it; unknown project = newest. Windows builds only.
pub fn pick_version<'a>(versions: &'a [LibraryVersion], project_mm: Option<&str>) -> Option<&'a LibraryVersion> {
    let mut all: Vec<((u32, u32), &LibraryVersion)> = versions
        .iter()
        .filter(|v| has_windows(v))
        .flat_map(|v| v.engine_versions.iter().filter_map(|e| ue_version(e)).map(move |e| (e, v)))
        .collect();
    all.sort_by_key(|(e, _)| *e);
    match project_mm.and_then(mm) {
        None => all.last().map(|(_, v)| *v),
        Some(p) => all.iter().rev().find(|(e, _)| *e <= p).or_else(|| all.iter().find(|(e, _)| *e > p)).map(|(_, v)| *v),
    }
}

/// The version lists the project's engine exactly.
pub fn fits(v: &LibraryVersion, project_mm: &str) -> bool {
    let want = mm(project_mm);
    want.is_some() && v.engine_versions.iter().any(|e| ue_version(e) == want)
}

/// The engine version a pick was made for, e.g. "5.4" (the one ≤ project, or the lowest).
pub fn pack_version_label(v: &LibraryVersion, project_mm: Option<&str>) -> Option<String> {
    let mut es: Vec<(u32, u32)> = v.engine_versions.iter().filter_map(|e| ue_version(e)).collect();
    es.sort();
    let p = project_mm.and_then(mm);
    let e = match p {
        Some(p) => es.iter().rev().find(|e| **e <= p).or(es.first()),
        None => es.last(),
    }?;
    Some(format!("{}.{}", e.0, e.1))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddFile {
    pub rel: PathBuf,
    pub sha1: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAddRecord {
    /// The project folder (where the `.uproject` is).
    pub project: PathBuf,
    pub asset_id: String,
    pub title: String,
    pub build_version: String,
    /// "adding" while files are copied, "done" after.
    pub state: String,
    pub files: Vec<AddFile>,
    pub added_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectAdds {
    pub adds: Vec<ProjectAddRecord>,
}

impl ProjectAdds {
    /// Missing or broken file = empty list.
    pub fn load(path: &Path) -> Self {
        read_json(path).unwrap_or_default()
    }

    /// Temp file + rename.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    pub fn has(&self, project: &Path, asset_id: &str) -> bool {
        let want = normalize_path(project);
        self.adds.iter().any(|r| normalize_path(&r.project) == want && r.asset_id.eq_ignore_ascii_case(asset_id))
    }
}

/// `%APPDATA%\EasyUE\project-adds.json`
pub fn default_adds_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("EasyUE").join("project-adds.json")
}

#[derive(Debug)]
pub enum AddError {
    /// Files already in the project with other content.
    Conflict(Vec<PathBuf>),
    AlreadyAdded,
    /// The project is under G:\FAB.
    Protected,
    Io(io::Error),
}

impl From<io::Error> for AddError {
    fn from(e: io::Error) -> Self {
        AddError::Io(e)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddPlan {
    pub copy: Vec<AddFile>,
    pub skipped: usize,
}

fn sha1_file(path: &Path) -> io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Which staged files are new to the project. Same content = skipped; other
/// content = conflict (all conflicts are listed, nothing is planned).
pub fn plan_add(staging: &Path, rels: &[PathBuf], project_dir: &Path) -> Result<AddPlan, AddError> {
    let mut copy = Vec::new();
    let mut conflicts = Vec::new();
    let mut skipped = 0;
    for rel in rels {
        let hash = sha1_file(&staging.join(rel))?;
        let dest = project_dir.join(rel);
        if !dest.exists() {
            copy.push(AddFile { rel: rel.clone(), sha1: hash });
        } else if dest.is_file() && sha1_file(&dest)? == hash {
            skipped += 1;
        } else {
            conflicts.push(rel.clone());
        }
    }
    if conflicts.is_empty() {
        Ok(AddPlan { copy, skipped })
    } else {
        Err(AddError::Conflict(conflicts))
    }
}

const PART: &str = ".easyue-part";

fn part_of(to: &Path) -> PathBuf {
    let mut p = to.as_os_str().to_owned();
    p.push(PART);
    PathBuf::from(p)
}

/// Writes `<to>.easyue-part`, then links it in place without replacing (a
/// hard link fails if `to` exists). A crash mid-file leaves only the part
/// file, which recovery removes.
fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = part_of(to);
    let write = || -> io::Result<()> {
        let mut src = std::fs::File::open(from)?;
        let mut dst = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        io::copy(&mut src, &mut dst)?;
        dst.sync_all()
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let linked = match std::fs::hard_link(&part, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(e),
        // No hard links (e.g. exFAT): rename, but only onto a free name.
        Err(_) if !to.exists() => std::fs::rename(&part, to),
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&part);
    linked
}

/// Copies the plan's files. The record is saved as "adding" first (so a
/// crash can be cleaned up), then "done". On failure the files copied so far
/// are removed and the record is dropped: the project is as before. If a
/// removal fails, the record stays "adding" so the next start retries.
pub fn commit_add(staging: &Path, project_dir: &Path, plan: &AddPlan, mut record: ProjectAddRecord, adds_path: &Path) -> Result<(), AddError> {
    if is_protected(project_dir) || is_protected(&record.project) {
        return Err(AddError::Protected);
    }
    let mut adds = ProjectAdds::load(adds_path);
    if adds.has(&record.project, &record.asset_id) {
        return Err(AddError::AlreadyAdded);
    }
    record.state = "adding".into();
    record.files = plan.copy.clone();
    adds.adds.push(record);
    adds.save(adds_path)?;
    let mut done: Vec<PathBuf> = Vec::new();
    for f in &plan.copy {
        let to = project_dir.join(&f.rel);
        if let Err(e) = copy_new(&staging.join(&f.rel), &to) {
            let all_removed = done.iter().all(|p| std::fs::remove_file(p).is_ok() || !p.exists());
            if all_removed {
                adds.adds.pop();
                let _ = adds.save(adds_path);
            }
            return Err(AddError::Io(e));
        }
        done.push(to);
    }
    if let Some(r) = adds.adds.last_mut() {
        r.state = "done".into();
    }
    adds.save(adds_path)?;
    Ok(())
}

/// After a crash: for every record still "adding", deletes the files that
/// still have EasyUE's content (anything else is the user's and stays), then
/// drops the record. Returns how many records were cleaned up.
pub fn recover_adds(adds_path: &Path) -> usize {
    let mut adds = ProjectAdds::load(adds_path);
    let before = adds.adds.len();
    adds.adds.retain(|r| {
        if r.state == "done" {
            return true;
        }
        for f in &r.files {
            let p = r.project.join(&f.rel);
            if sha1_file(&p).is_ok_and(|h| h == f.sha1) {
                let _ = std::fs::remove_file(&p);
            }
            let _ = std::fs::remove_file(part_of(&p));
        }
        false
    });
    let cleaned = before - adds.adds.len();
    if cleaned > 0 {
        let _ = adds.save(adds_path);
    }
    cleaned
}
