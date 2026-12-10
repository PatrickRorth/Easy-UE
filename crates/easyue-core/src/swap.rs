//! Swaps a verified plugin folder into an engine, with one backup, undo and
//! crash recovery. Work folders live in `<engine>\.easyue`, outside
//! `Engine\Plugins`, so Unreal never sees a second copy of a plugin.
//!
//! A journal (`.easyue\journal.json`) is written before anything moves and
//! removed last; `recover` finishes or rolls back a swap that was cut off.

use crate::installed::{plugin_dir, InstalledEntry, InstalledList};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub fn work_dir(engine: &Path) -> PathBuf {
    engine.join(".easyue")
}

fn staging_root(engine: &Path) -> PathBuf {
    work_dir(engine).join("staging")
}

/// A new, unique staging folder (not created).
pub fn new_staging_dir(engine: &Path, folder: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    staging_root(engine).join(format!("{folder}-{millis}-{}", SEQ.fetch_add(1, Ordering::SeqCst)))
}

pub fn backup_dir(engine: &Path, folder: &str) -> PathBuf {
    work_dir(engine).join("backup").join(folder)
}

pub fn backup_prev_dir(engine: &Path, folder: &str) -> PathBuf {
    work_dir(engine).join("backup-prev").join(folder)
}

pub fn undo_tmp_dir(engine: &Path, folder: &str) -> PathBuf {
    work_dir(engine).join("undo-tmp").join(folder)
}

pub fn journal_path(engine: &Path) -> PathBuf {
    work_dir(engine).join("journal.json")
}

#[derive(Debug)]
pub enum SwapError {
    Io { step: &'static str, source: io::Error },
}

impl std::fmt::Display for SwapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SwapError::Io { step, source } => write!(f, "{step}: {source}"),
        }
    }
}

impl std::error::Error for SwapError {}

impl SwapError {
    pub fn io(&self) -> &io::Error {
        match self {
            SwapError::Io { source, .. } => source,
        }
    }
}

fn err(step: &'static str) -> impl FnOnce(io::Error) -> SwapError {
    move |source| SwapError::Io { step, source }
}

/// The renames that can fail on a locked file go through this (test seam).
pub trait Fs {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
}

pub struct RealFs;

impl Fs for RealFs {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Install,
    Undo,
}

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    kind: Kind,
    folder: String,
    #[serde(default)]
    entry: Option<InstalledEntry>,
    #[serde(default)]
    staging: Option<PathBuf>,
    /// Undo only: "moving" (roll back on recovery) or "committed" (the
    /// folders are final; recovery applies `entry`, or removes it when None).
    #[serde(default)]
    phase: Option<String>,
}

const COMMITTED: &str = "committed";

fn write_journal(engine: &Path, j: &Journal) -> Result<(), SwapError> {
    std::fs::create_dir_all(work_dir(engine)).map_err(err("journal"))?;
    let json = serde_json::to_string(j).map_err(|e| SwapError::Io { step: "journal", source: io::Error::other(e) })?;
    std::fs::write(journal_path(engine), json).map_err(err("journal"))
}

fn clear_journal(engine: &Path) {
    let _ = std::fs::remove_file(journal_path(engine));
}

fn ensure_parent(p: &Path) -> Result<(), SwapError> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(err("mkdir"))?;
    }
    Ok(())
}

fn remove_dir(p: &Path) {
    if p.exists() {
        let _ = std::fs::remove_dir_all(p);
    }
}

/// Moves `staging` into the engine's plugin folder. The current folder (if
/// any) becomes the backup; the previous backup is removed only after the
/// new folder is in place. On failure the engine is as before.
///
/// `entry.previous_build_version` is the caller's old build; it is set to
/// None when there was no plugin folder (fresh install).
pub fn commit_install(
    fs: &dyn Fs,
    engine: &Path,
    staging: &Path,
    mut entry: InstalledEntry,
    list: &mut InstalledList,
    list_path: &Path,
) -> Result<(), SwapError> {
    let folder = entry.folder.clone();
    let target = plugin_dir(engine, &folder);
    let backup = backup_dir(engine, &folder);
    let prev = backup_prev_dir(engine, &folder);
    let had_old = target.exists();
    if !had_old {
        entry.previous_build_version = None;
    }
    entry.has_backup = true;

    write_journal(engine, &Journal { kind: Kind::Install, folder: folder.clone(), entry: Some(entry.clone()), staging: Some(staging.to_path_buf()), phase: None })?;

    let result = (|| {
        remove_dir(&prev);
        if backup.exists() {
            ensure_parent(&prev)?;
            fs.rename(&backup, &prev).map_err(err("backup-prev"))?;
        }
        if had_old {
            ensure_parent(&backup)?;
            if let Err(e) = fs.rename(&target, &backup) {
                if prev.exists() {
                    let _ = std::fs::rename(&prev, &backup);
                }
                return Err(err("backup")(e));
            }
        }
        ensure_parent(&target)?;
        if let Err(e) = fs.rename(staging, &target) {
            if had_old {
                let _ = std::fs::rename(&backup, &target);
            }
            if prev.exists() {
                let _ = std::fs::rename(&prev, &backup);
            }
            return Err(err("swap")(e));
        }
        Ok(())
    })();

    if let Err(e) = result {
        clear_journal(engine);
        return Err(e);
    }
    remove_dir(&prev);
    list.upsert(entry);
    // On a failed save the journal stays: recover() records the entry later.
    list.save(list_path).map_err(err("list"))?;
    clear_journal(engine);
    Ok(())
}

/// Bytes held by the old copies of `folder` (kept for Undo).
pub fn backup_bytes(engine: &Path, folder: &str) -> u64 {
    crate::install_folder::tree_size(&backup_dir(engine, folder)) + crate::install_folder::tree_size(&backup_prev_dir(engine, folder))
}

/// "Keep": the current version works, so the old copy is deleted and Undo ends.
/// Undo is switched off first, so a failed delete never leaves an Undo that
/// points at half a folder. Returns the bytes freed.
pub fn keep_current(engine: &Path, folder: &str, list: &mut InstalledList, list_path: &Path) -> io::Result<u64> {
    let freed = backup_bytes(engine, folder);
    if let Some(mut e) = list.get(engine, folder).cloned() {
        e.has_backup = false;
        list.upsert(e);
        list.save(list_path)?;
    }
    for dir in [backup_dir(engine, folder), backup_prev_dir(engine, folder)] {
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
    }
    Ok(freed)
}

/// Rolls back the last install or update of `folder`.
pub fn undo(fs: &dyn Fs, engine: &Path, folder: &str, list: &mut InstalledList, list_path: &Path) -> Result<(), SwapError> {
    let Some(old) = list.get(engine, folder).cloned() else {
        return Err(SwapError::Io { step: "undo", source: io::Error::new(io::ErrorKind::NotFound, "nothing to undo") });
    };
    let target = plugin_dir(engine, folder);
    let backup = backup_dir(engine, folder);
    let tmp = undo_tmp_dir(engine, folder);
    let after: Option<InstalledEntry> = old.previous_build_version.as_ref().map(|prev_build| InstalledEntry {
        build_version: prev_build.clone(),
        previous_build_version: None,
        has_backup: false,
        ..old.clone()
    });
    let journal = |phase: &str| Journal {
        kind: Kind::Undo,
        folder: folder.to_string(),
        entry: after.clone(),
        staging: None,
        phase: Some(phase.to_string()),
    };

    write_journal(engine, &journal("moving"))?;
    let result = (|| {
        remove_dir(&tmp);
        if target.exists() {
            ensure_parent(&tmp)?;
            fs.rename(&target, &tmp).map_err(err("undo-tmp"))?;
        }
        if after.is_some() {
            if let Err(e) = fs.rename(&backup, &target) {
                if tmp.exists() {
                    let _ = std::fs::rename(&tmp, &target);
                }
                return Err(err("restore")(e));
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        clear_journal(engine);
        return Err(e);
    }

    // The folders are final from here; recover() finishes the rest.
    write_journal(engine, &journal(COMMITTED))?;
    apply_undo(list, engine, folder, after);
    list.save(list_path).map_err(err("list"))?;
    remove_dir(&tmp);
    clear_journal(engine);
    Ok(())
}

fn apply_undo(list: &mut InstalledList, engine: &Path, folder: &str, after: Option<InstalledEntry>) {
    match after {
        Some(e) => list.upsert(e),
        None => list.remove(engine, folder),
    }
}

/// Finishes or rolls back a swap cut off by a crash, and removes leftover
/// staging folders. Returns one line per action taken.
pub fn recover(engine: &Path, list: &mut InstalledList, list_path: &Path) -> Vec<String> {
    let mut acts = Vec::new();
    let jp = journal_path(engine);
    if let Some(j) = std::fs::read_to_string(&jp).ok().and_then(|s| serde_json::from_str::<Journal>(&s).ok()) {
        let target = plugin_dir(engine, &j.folder);
        let backup = backup_dir(engine, &j.folder);
        let prev = backup_prev_dir(engine, &j.folder);
        match j.kind {
            Kind::Install => {
                let staging_left = j.staging.as_ref().is_some_and(|s| s.exists());
                if target.exists() && !staging_left {
                    if let Some(e) = j.entry {
                        list.upsert(e);
                        let _ = list.save(list_path);
                    }
                    remove_dir(&prev);
                    acts.push(format!("{}: new version finished", j.folder));
                } else {
                    if !target.exists() && backup.exists() {
                        let _ = ensure_parent(&target);
                        let _ = std::fs::rename(&backup, &target);
                    }
                    if prev.exists() && !backup.exists() {
                        let _ = std::fs::rename(&prev, &backup);
                    }
                    // The new build never landed: Epic must not be told it did.
                    crate::plugin_epic::clear_pending(engine, &j.folder);
                    acts.push(format!("{}: gammel version gendannet", j.folder));
                }
            }
            Kind::Undo => {
                let tmp = undo_tmp_dir(engine, &j.folder);
                if j.phase.as_deref() == Some(COMMITTED) {
                    apply_undo(list, engine, &j.folder, j.entry);
                    let _ = list.save(list_path);
                    remove_dir(&tmp);
                    acts.push(format!("{}: undo finished", j.folder));
                } else if tmp.exists() {
                    // Roll back: the backup may already be in place.
                    if target.exists() && !backup.exists() {
                        let _ = ensure_parent(&backup);
                        let _ = std::fs::rename(&target, &backup);
                    }
                    if !target.exists() {
                        let _ = ensure_parent(&target);
                        let _ = std::fs::rename(&tmp, &target);
                    }
                    acts.push(format!("{}: undo rolled back", j.folder));
                }
            }
        }
        clear_journal(engine);
    } else if jp.exists() {
        clear_journal(engine);
        acts.push("unreadable journal removed".into());
    }
    if let Ok(rd) = std::fs::read_dir(staging_root(engine)) {
        for e in rd.flatten() {
            remove_dir(&e.path());
            acts.push(format!("staging fjernet: {}", e.file_name().to_string_lossy()));
        }
    }
    acts
}
