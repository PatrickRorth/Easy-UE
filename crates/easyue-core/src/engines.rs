use crate::json::read_json;
use crate::model::{normalize_path, Engine, EngineSource};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LauncherEntry {
    pub install_location: PathBuf,
    pub app_name: String,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub namespace_id: String,
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub artifact_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LauncherInstalled {
    #[serde(default)]
    installation_list: Vec<serde_json::Value>,
}

pub fn read_launcher_installed(path: &Path) -> Vec<LauncherEntry> {
    try_read_launcher_installed(path).unwrap_or_default()
}

/// `None` when the file is missing or unparseable (e.g. mid-rewrite by the
/// Epic launcher). The update check must fail then, not report "up to date".
pub fn try_read_launcher_installed(path: &Path) -> Option<Vec<LauncherEntry>> {
    let file = read_json::<LauncherInstalled>(path)?;
    // Per-entry parsing: one broken entry must not drop the rest.
    file.installation_list
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect::<Vec<_>>()
        .into()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BuildVersion {
    major_version: u32,
    minor_version: u32,
    patch_version: u32,
}

pub fn read_build_version(engine_root: &Path) -> Option<String> {
    let v: BuildVersion = read_json(&engine_root.join("Engine/Build/Build.version"))?;
    Some(format!("{}.{}.{}", v.major_version, v.minor_version, v.patch_version))
}

#[cfg(windows)]
pub fn read_registry_builds() -> Vec<(String, PathBuf)> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Epic Games\Unreal Engine\Builds") else {
        return Vec::new();
    };
    key.enum_values()
        .filter_map(|r| r.ok())
        .filter_map(|(name, _)| key.get_value::<String, _>(&name).ok().map(|p| (name, PathBuf::from(p))))
        .collect()
}

#[cfg(not(windows))]
pub fn read_registry_builds() -> Vec<(String, PathBuf)> {
    Vec::new()
}

fn editor_exe(root: &Path) -> Option<PathBuf> {
    let exe = root.join("Engine/Binaries/Win64/UnrealEditor.exe");
    exe.is_file().then_some(exe)
}

pub fn discover_engines(launcher: &[LauncherEntry], registry: &[(String, PathBuf)]) -> Vec<Engine> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for e in launcher.iter().filter(|e| e.namespace_id == "ue" && e.app_name.starts_with("UE_")) {
        if !seen.insert(normalize_path(&e.install_location)) {
            continue;
        }
        let version = read_build_version(&e.install_location)
            .unwrap_or_else(|| e.app_version.split('-').next().unwrap_or("?").to_string());
        out.push(Engine {
            id: e.app_name.clone(),
            version,
            path: e.install_location.clone(),
            editor_exe: editor_exe(&e.install_location),
            source: EngineSource::Launcher,
        });
    }
    for (id, path) in registry {
        if !seen.insert(normalize_path(path)) {
            continue;
        }
        out.push(Engine {
            id: id.clone(),
            version: read_build_version(path).unwrap_or_else(|| "?".into()),
            path: path.clone(),
            editor_exe: editor_exe(path),
            source: EngineSource::Registry,
        });
    }
    out
}
