use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineSource {
    Launcher,
    Registry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub id: String,
    pub version: String,
    pub path: PathBuf,
    pub editor_exe: Option<PathBuf>,
    pub source: EngineSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallTarget {
    Engine,
    Project,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    pub folder_name: String,
    pub display_name: String,
    pub version_name: Option<String>,
    pub app_version: Option<String>,
    pub catalog_item_id: Option<String>,
    pub is_fab: bool,
    pub thumbnail_url: Option<String>,
    pub created_by: Option<String>,
    pub path: PathBuf,
    pub target: InstallTarget,
    /// EasyUE installed or updated this plugin and can undo it.
    #[serde(default)]
    pub can_undo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectSource {
    Recent,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub uproject_path: PathBuf,
    pub engine_association: String,
    /// ISO UTC time, e.g. "2026-12-03T07:49:07Z".
    pub last_opened: Option<String>,
    pub source: ProjectSource,
}

/// An installed Fab plugin with a newer build available on Fab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub title: String,
    pub engine_path: PathBuf,
    pub artifact_id: String,
    pub asset_id: String,
    pub namespace: String,
    pub installed_cl: u64,
    pub latest_cl: u64,
    pub latest_build: String,
    pub fab_url: String,
    /// True only when matched by artifact id: EasyUE can install the update
    /// into the same folder. Legacy-item matches point to another artifact.
    #[serde(default)]
    pub installable: bool,
}

/// A library plugin that has a Windows build for a given engine version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallCandidate {
    pub asset_id: String,
    pub namespace: String,
    pub artifact_id: String,
    pub title: String,
    pub build_version: String,
}

/// Lowercase, `/` -> `\`, no trailing `\`. Used for dedupe everywhere.
pub fn normalize_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    s.trim_end_matches('\\').to_string()
}

/// An installed engine (UE_x.y) with a newer Release build at Epic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineUpdate {
    pub app_name: String,
    pub engine_path: PathBuf,
    pub installed_version: String,
    pub latest_version: String,
    pub installed_cl: u64,
    pub latest_cl: u64,
}

/// An engine version newer than every installed one (e.g. UE_5.10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewEngine {
    pub app_name: String,
    pub version: String,
}

/// One item in the user's Fab library (for "nye køb").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub asset_id: String,
    pub title: String,
    pub url: String,
}

/// Everything one update check found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub plugins: Vec<UpdateInfo>,
    pub engines: Vec<EngineUpdate>,
    pub new_engines: Vec<NewEngine>,
    pub library: Vec<LibraryItem>,
}
