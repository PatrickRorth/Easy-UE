use crate::json::read_json;
use crate::model::{InstallTarget, Plugin};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The parts of an Epic `.item` manifest that EasyUE uses.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ItemInfo {
    pub app_name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub app_version_string: String,
    #[serde(default)]
    pub catalog_item_id: String,
    #[serde(default, rename = "bIsFab")]
    pub is_fab: bool,
    #[serde(default)]
    pub vault_thumbnail_url: Option<String>,
}

/// Key = `AppName` (equals the plugin folder name under `Engine/Plugins/Marketplace`).
pub fn load_item_index(manifests_dir: &Path) -> HashMap<String, ItemInfo> {
    let Ok(entries) = fs::read_dir(manifests_dir) else { return HashMap::new() };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|p| read_json::<ItemInfo>(&p))
        .map(|i| (i.app_name.clone(), i))
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct UPlugin {
    friendly_name: Option<String>,
    version_name: Option<String>,
    created_by: Option<String>,
}

fn find_uplugin(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("uplugin")))
}

fn non_empty(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_string())
}

pub fn scan_engine_plugins(engine_root: &Path, items: &HashMap<String, ItemInfo>) -> Vec<Plugin> {
    let Ok(entries) = fs::read_dir(engine_root.join("Engine/Plugins/Marketplace")) else { return Vec::new() };
    let mut plugins: Vec<Plugin> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| {
            let path = e.path();
            let folder_name = e.file_name().to_string_lossy().into_owned();
            let uplugin_path = find_uplugin(&path);
            let up: UPlugin = uplugin_path.as_deref().and_then(read_json).unwrap_or_default();
            let item = items.get(&folder_name);
            let display_name = item
                .and_then(|i| non_empty(&i.display_name))
                .or(up.friendly_name.clone().filter(|s| !s.is_empty()))
                .or_else(|| uplugin_path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_else(|| folder_name.clone());
            Plugin {
                display_name,
                version_name: up.version_name,
                app_version: item.and_then(|i| non_empty(&i.app_version_string)),
                catalog_item_id: item.and_then(|i| non_empty(&i.catalog_item_id)),
                is_fab: item.is_some_and(|i| i.is_fab),
                thumbnail_url: item.and_then(|i| i.vault_thumbnail_url.clone()).filter(|s| !s.is_empty()),
                created_by: up.created_by,
                folder_name,
                path,
                target: InstallTarget::Engine,
                can_undo: false,
            }
        })
        .collect();
    plugins.sort_by_key(|p| p.display_name.to_lowercase());
    plugins
}
