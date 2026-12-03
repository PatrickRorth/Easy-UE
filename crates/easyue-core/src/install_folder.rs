//! Where a new engine may go, and which folders EasyUE may delete.

use crate::engines::LauncherEntry;
use crate::model::normalize_path;
use std::path::{Path, PathBuf};

/// Finished projects live here; EasyUE never installs into or deletes under it.
pub const FORBIDDEN_ROOTS: [&str; 1] = [r"G:\FAB"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FolderError {
    NotEmpty,
    Forbidden,
    InsideEngine,
    InsideProject,
    DriveRoot,
}

fn under(p: &str, root: &str) -> bool {
    p == root || p.starts_with(&format!("{root}\\"))
}

/// `a` and `b` overlap: equal, or one inside the other.
fn overlaps(a: &str, b: &str) -> bool {
    under(a, b) || under(b, a)
}

fn is_drive_root(n: &str) -> bool {
    n.len() <= 2 && n.ends_with(':')
}

fn forbidden(n: &str) -> bool {
    FORBIDDEN_ROOTS.iter().any(|f| overlaps(n, &normalize_path(Path::new(f))))
}

pub fn check_install_folder(p: &Path, engines: &[PathBuf], project_dirs: &[PathBuf]) -> Result<(), FolderError> {
    let n = normalize_path(p);
    if forbidden(&n) {
        return Err(FolderError::Forbidden);
    }
    if is_drive_root(&n) {
        return Err(FolderError::DriveRoot);
    }
    if engines.iter().any(|e| overlaps(&n, &normalize_path(e))) {
        return Err(FolderError::InsideEngine);
    }
    if project_dirs.iter().any(|d| overlaps(&n, &normalize_path(d))) {
        return Err(FolderError::InsideProject);
    }
    if p.exists() && std::fs::read_dir(p).map(|mut r| r.next().is_some()).unwrap_or(true) {
        return Err(FolderError::NotEmpty);
    }
    Ok(())
}

/// `<drive of the newest engine>\UE_x.y`, else Epic's default folder.
pub fn default_install_folder(newest_engine: Option<&Path>, app_name: &str) -> PathBuf {
    match newest_engine.map(|e| e.to_string_lossy().chars().take(2).collect::<String>()) {
        Some(d) if d.ends_with(':') => PathBuf::from(format!("{d}\\{app_name}")),
        _ => PathBuf::from(r"C:\Program Files\Epic Games").join(app_name),
    }
}

/// May EasyUE delete `p`? An Epic engine (a UE_* entry in .dat with this
/// exact path and a Build.version), or a folder EasyUE itself is installing
/// or already started deleting. Never a drive root or under G:\FAB.
pub fn delete_target_ok(p: &Path, dat: &[LauncherEntry], easyue_state: Option<&str>) -> Result<(), &'static str> {
    let n = normalize_path(p);
    if is_drive_root(&n) || n.is_empty() {
        return Err("drevrod");
    }
    if forbidden(&n) {
        return Err("forbudt mappe");
    }
    if matches!(easyue_state, Some("installing") | Some("deleting")) {
        return Ok(());
    }
    let registered = dat.iter().any(|e| e.app_name.starts_with("UE_") && normalize_path(&e.install_location) == n);
    if !registered {
        return Err("ikke en Epic-motor");
    }
    if !p.join("Engine").join("Build").join("Build.version").is_file() {
        return Err("ingen Build.version");
    }
    Ok(())
}
