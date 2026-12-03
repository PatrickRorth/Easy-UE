//! EasyUE's own list of plugin builds it installed (`installed.json`).
//! Epic's LauncherInstalled.dat and .item files are never changed, so the
//! update check merges this list on top of them.

use crate::engines::LauncherEntry;
use crate::fab_updates::{changelist, FAB_NAMESPACE};
use crate::json::read_json;
use crate::model::{normalize_path, Plugin};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledEntry {
    pub engine_path: PathBuf,
    pub folder: String,
    pub artifact_id: String,
    pub asset_id: String,
    pub namespace: String,
    pub title: String,
    pub build_version: String,
    /// None = fresh install (undo removes the plugin).
    pub previous_build_version: Option<String>,
    pub installed_at: String,
    /// Undo is available.
    pub has_backup: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InstalledList {
    #[serde(default)]
    pub entries: Vec<InstalledEntry>,
}

/// `%APPDATA%\EasyUE\installed.json`
pub fn default_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("EasyUE").join("installed.json")
}

/// `<engine>\Engine\Plugins\Marketplace\<folder>`
pub fn plugin_dir(engine: &Path, folder: &str) -> PathBuf {
    engine.join("Engine").join("Plugins").join("Marketplace").join(folder)
}

fn same(e: &InstalledEntry, engine: &Path, folder: &str) -> bool {
    normalize_path(&e.engine_path) == normalize_path(engine) && e.folder.eq_ignore_ascii_case(folder)
}

impl InstalledList {
    /// Missing file gives an empty list. A broken file is kept as
    /// `<name>.bad` (so a later save cannot erase it) and gives an empty list.
    pub fn load(path: &Path) -> Self {
        match read_json(path) {
            Some(l) => l,
            None => {
                if path.is_file() {
                    let mut bad = path.as_os_str().to_owned();
                    bad.push(".bad");
                    let _ = std::fs::copy(path, PathBuf::from(bad));
                }
                Self::default()
            }
        }
    }

    /// Writes a temp file and renames it into place, so a crash never
    /// leaves a half-written list.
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

    pub fn get(&self, engine: &Path, folder: &str) -> Option<&InstalledEntry> {
        self.entries.iter().find(|e| same(e, engine, folder))
    }

    pub fn upsert(&mut self, entry: InstalledEntry) {
        match self.entries.iter_mut().find(|e| same(e, &entry.engine_path, &entry.folder)) {
            Some(slot) => *slot = entry,
            None => self.entries.push(entry),
        }
    }

    pub fn remove(&mut self, engine: &Path, folder: &str) {
        self.entries.retain(|e| !same(e, engine, folder));
    }
}

/// LauncherInstalled entries with EasyUE's own builds merged in. An own entry
/// counts only when its plugin folder exists (`exists` is asked about
/// `plugin_dir`). The higher changelist wins.
pub fn effective_entries(launcher: &[LauncherEntry], own: &InstalledList, exists: impl Fn(&Path) -> bool) -> Vec<LauncherEntry> {
    let live: Vec<&InstalledEntry> = own.entries.iter().filter(|e| exists(&plugin_dir(&e.engine_path, &e.folder))).collect();
    let matches = |l: &LauncherEntry, e: &InstalledEntry| {
        normalize_path(&l.install_location) == normalize_path(&e.engine_path) && l.artifact_id.eq_ignore_ascii_case(&e.folder)
    };
    let mut out: Vec<LauncherEntry> = launcher
        .iter()
        .map(|l| {
            let mut l = l.clone();
            if l.namespace_id == FAB_NAMESPACE {
                if let Some(e) = live.iter().find(|e| matches(&l, e)) {
                    if changelist(&e.build_version) > changelist(&l.app_version) {
                        l.app_version = e.build_version.clone();
                    }
                }
            }
            l
        })
        .collect();
    for e in live {
        if !launcher.iter().any(|l| matches(l, e)) {
            out.push(LauncherEntry {
                install_location: e.engine_path.clone(),
                app_name: e.folder.clone(),
                app_version: e.build_version.clone(),
                namespace_id: FAB_NAMESPACE.to_string(),
                item_id: String::new(),
                artifact_id: e.artifact_id.clone(),
            });
        }
    }
    out
}

/// Shows EasyUE's title/build for plugins it installed in `engine`.
pub fn overlay_plugins(plugins: &mut [Plugin], engine: &Path, own: &InstalledList) {
    for p in plugins.iter_mut() {
        if let Some(e) = own.get(engine, &p.folder_name) {
            p.display_name = e.title.clone();
            p.app_version = Some(e.build_version.clone());
            p.is_fab = true;
            p.can_undo = e.has_backup;
        }
    }
}
