//! Which engine files to download and which to remove, from the installed
//! manifest, the new one, the chosen parts and what is on disk.

use crate::install_paths::{safe_rel, PathError};
use crate::manifest_tags::wanted;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Debug, PartialEq)]
pub struct FileEntry {
    pub name: String,
    pub sha1: String,
    pub size: u64,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineDiff {
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub download_bytes: u64,
    pub replace_bytes: u64,
    pub new_tags: BTreeSet<String>,
}

const BUILD_VERSION: &str = "engine/build/build.version";

/// `old` empty = fresh install. Every name is checked with `safe_rel`.
pub fn diff(old: &[FileEntry], new: &[FileEntry], chosen: &BTreeSet<String>, exists: impl Fn(&str) -> bool) -> Result<EngineDiff, PathError> {
    // Lowercase keys: NTFS ignores case, so Foo.dll and foo.dll are one file.
    let key = |n: &str| n.replace('\\', "/").to_lowercase();
    let old_by: HashMap<String, &FileEntry> = old.iter().map(|f| (key(&f.name), f)).collect();
    let new_names: BTreeSet<String> = new.iter().map(|f| key(&f.name)).collect();
    let mut d = EngineDiff::default();

    for f in new {
        safe_rel(&f.name)?;
        if !wanted(&f.tags, chosen) {
            continue;
        }
        let on_disk = exists(&f.name);
        let same = old_by.get(&key(&f.name)).is_some_and(|o| o.sha1.eq_ignore_ascii_case(&f.sha1));
        if same && on_disk {
            continue;
        }
        d.changed.push(f.name.clone());
        d.download_bytes += f.size;
        if on_disk {
            d.replace_bytes += old_by.get(&key(&f.name)).map_or(f.size, |o| o.size);
        }
    }
    for o in old {
        safe_rel(&o.name)?;
        if !new_names.contains(&key(&o.name)) && wanted(&o.tags, chosen) {
            d.removed.push(o.name.clone());
            if exists(&o.name) {
                d.replace_bytes += o.size;
            }
        }
    }
    // Build.version last: an engine cut off mid-swap never claims the new build.
    d.changed.sort_by(|a, b| (a.eq_ignore_ascii_case(BUILD_VERSION), a).cmp(&(b.eq_ignore_ascii_case(BUILD_VERSION), b)));
    d.removed.sort();
    if !old.is_empty() {
        let old_tags: BTreeSet<&String> = old.iter().flat_map(|f| &f.tags).collect();
        d.new_tags = new.iter().flat_map(|f| &f.tags).filter(|t| !old_tags.contains(t)).cloned().collect();
    }
    Ok(d)
}

/// Changing the parts of an installed engine (same build): files of added
/// parts that are missing get downloaded; files only removed parts need and
/// that are on disk get deleted. Base files (no tags) are never removed.
pub fn parts_change(entries: &[FileEntry], old: &BTreeSet<String>, new: &BTreeSet<String>, exists: impl Fn(&str) -> bool) -> Result<EngineDiff, PathError> {
    let mut d = EngineDiff::default();
    for f in entries {
        safe_rel(&f.name)?;
        let (was, will) = (wanted(&f.tags, old), wanted(&f.tags, new));
        if will && !exists(&f.name) {
            d.changed.push(f.name.clone());
            d.download_bytes += f.size;
        } else if was && !will && !f.tags.is_empty() && exists(&f.name) {
            d.removed.push(f.name.clone());
        }
    }
    d.changed.sort();
    d.removed.sort();
    Ok(d)
}
