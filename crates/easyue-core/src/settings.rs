use crate::json::read_json;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub project_folders: Vec<PathBuf>,
    /// None = never decided (first run turns autostart on).
    #[serde(default)]
    pub autostart: Option<bool>,
    /// UI and message language: "en" (default) or "da".
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    "en".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings { project_folders: Vec::new(), autostart: None, language: default_language() }
    }
}

/// `%APPDATA%\EasyUE\settings.json`
pub fn default_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("EasyUE").join("settings.json")
}

impl Settings {
    pub fn is_danish(&self) -> bool {
        self.language == "da"
    }

    /// Missing or broken file gives the default.
    pub fn load(path: &Path) -> Settings {
        read_json(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::write(path, json)
    }
}
