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

/// A symlink or junction (Windows reparse point): removed as a link, never entered.
fn is_link(md: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    md.file_type().is_symlink()
}

/// Bytes of the regular files under `root`, never following links.
pub fn tree_size(root: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
            if is_link(&md) {
                continue;
            } else if md.is_dir() {
                stack.push(e.path());
            } else {
                total += md.len();
            }
        }
    }
    total
}

fn remove_file_forced(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let mut perm = std::fs::symlink_metadata(p)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            std::fs::set_permissions(p, perm)?;
            std::fs::remove_file(p)
        }
        r => r,
    }
}

fn remove_link(p: &Path, md: &std::fs::Metadata) -> std::io::Result<()> {
    // A directory link (junction or dir symlink) is removed with remove_dir,
    // which deletes only the link itself.
    if md.is_dir() || std::fs::remove_file(p).is_err() {
        std::fs::remove_dir(p)
    } else {
        Ok(())
    }
}

/// Deletes `root` file by file, reporting freed bytes. Links are removed,
/// their targets are never touched.
pub fn delete_tree(root: &Path, mut on_bytes: impl FnMut(u64)) -> std::io::Result<()> {
    let md = match std::fs::symlink_metadata(root) {
        // Already gone (a retry): nothing left to delete.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        r => r?,
    };
    if is_link(&md) {
        return remove_link(root, &md);
    }
    let mut dirs = vec![root.to_path_buf()];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)?.flatten() {
            let p = e.path();
            let md = std::fs::symlink_metadata(&p)?;
            if is_link(&md) {
                remove_link(&p, &md)?;
            } else if md.is_dir() {
                dirs.push(p.clone());
                stack.push(p);
            } else {
                remove_file_forced(&p)?;
                on_bytes(md.len());
            }
        }
    }
    // Deepest folders first.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        std::fs::remove_dir(&d)?;
    }
    Ok(())
}
