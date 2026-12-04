//! Preview engines: Epic marks them with the app category `engines/preview`;
//! the number ("Preview 2") comes from Epic's catalog and is cached per build.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The engine's `.item` says it is a preview.
pub fn is_preview_item(item: &Value) -> bool {
    item["AppCategories"].as_array().is_some_and(|a| a.iter().any(|c| c.as_str() == Some("engines/preview")))
}

/// "Preview 2" from a catalog version title like "5.9.0 Preview 2"; else "Preview".
pub fn preview_label(version_title: Option<&str>) -> String {
    let t = version_title.unwrap_or("");
    let words: Vec<&str> = t.split_whitespace().collect();
    for w in words.windows(2) {
        if w[0].eq_ignore_ascii_case("preview") && w[1].chars().all(|c| c.is_ascii_digit()) {
            return format!("Preview {}", w[1]);
        }
    }
    "Preview".into()
}

/// `%APPDATA%\EasyUE\preview-labels.json`
pub fn default_path() -> PathBuf {
    crate::settings::default_path().with_file_name("preview-labels.json")
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PreviewCache {
    /// "<AppName>|<build version>" -> label
    labels: BTreeMap<String, String>,
}

impl PreviewCache {
    pub fn load(path: &Path) -> PreviewCache {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }

    pub fn get(&self, app_name: &str, build: &str) -> Option<&str> {
        self.labels.get(&format!("{app_name}|{build}")).map(String::as_str)
    }

    pub fn set(&mut self, app_name: &str, build: &str, label: &str) {
        self.labels.retain(|k, _| !k.starts_with(&format!("{app_name}|")));
        self.labels.insert(format!("{app_name}|{build}"), label.to_string());
    }
}
