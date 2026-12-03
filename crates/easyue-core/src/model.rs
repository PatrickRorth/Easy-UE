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
}

/// Lowercase, `/` -> `\`, no trailing `\`. Used for dedupe everywhere.
pub fn normalize_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    s.trim_end_matches('\\').to_string()
}
