//! Validates the file names in a Fab manifest before anything is written.
//! Every file must live in one folder under `Engine/Plugins/Marketplace/`,
//! with no `..`, drive letters, absolute paths or empty parts.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedFile {
    /// The name exactly as the manifest has it (key into `files()`).
    pub manifest_name: String,
    /// Path relative to the plugin folder.
    pub rel: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginLayout {
    pub folder: String,
    pub files: Vec<PlannedFile>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathError {
    Empty,
    Unsafe(String),
    NotMarketplace(String),
    MixedFolders,
    /// A complete project or an unknown layout: EasyUE installs neither.
    NotInstallable,
}

/// What a Fab download is, judged from its file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PackageKind {
    Plugin,
    AssetPack,
    Project,
    Unknown,
}

fn norm(name: &str) -> String {
    name.replace('\\', "/").to_lowercase()
}

/// `.uproject` in the root = project; any `.uplugin` = plugin; only
/// `Content/…` = asset pack; anything else is unknown.
pub fn classify(names: &[String]) -> PackageKind {
    let names: Vec<String> = names.iter().map(|n| norm(n)).collect();
    if names.is_empty() {
        PackageKind::Unknown
    } else if names.iter().any(|n| !n.contains('/') && n.ends_with(".uproject")) {
        PackageKind::Project
    } else if names.iter().any(|n| n.ends_with(".uplugin")) {
        PackageKind::Plugin
    } else if names.iter().all(|n| n.starts_with("content/")) {
        PackageKind::AssetPack
    } else {
        PackageKind::Unknown
    }
}

/// An asset pack: every file safe and under `Content/`. `rel` is the
/// manifest name as a path relative to the project folder.
pub fn plan_asset_pack(names: &[String]) -> Result<PluginLayout, PathError> {
    if names.is_empty() {
        return Err(PathError::Empty);
    }
    let mut files = Vec::with_capacity(names.len());
    for name in names {
        let rel = safe_rel(name)?;
        if !norm(name).starts_with("content/") || rel.components().count() < 2 {
            return Err(PathError::NotInstallable);
        }
        files.push(PlannedFile { manifest_name: name.clone(), rel });
    }
    Ok(PluginLayout { folder: "Content".into(), files })
}

/// A complete project: exactly one `.uproject` in the root, every file safe.
/// `rel` is the manifest name as a path relative to the new project folder.
pub fn plan_project(names: &[String]) -> Result<PluginLayout, PathError> {
    if names.is_empty() {
        return Err(PathError::Empty);
    }
    let roots = names.iter().filter(|n| { let n = norm(n); !n.contains('/') && n.ends_with(".uproject") }).count();
    if roots != 1 {
        return Err(PathError::NotInstallable);
    }
    let files = names.iter().map(|n| Ok(PlannedFile { manifest_name: n.clone(), rel: safe_rel(n)? })).collect::<Result<Vec<_>, PathError>>()?;
    Ok(PluginLayout { folder: String::new(), files })
}

/// The layout for whatever the download is; unknown layouts fail.
pub fn layout_for(names: &[String]) -> Result<(PackageKind, PluginLayout), PathError> {
    match classify(names) {
        PackageKind::Plugin => plan_layout(names).map(|l| (PackageKind::Plugin, l)),
        PackageKind::AssetPack => plan_asset_pack(names).map(|l| (PackageKind::AssetPack, l)),
        PackageKind::Project => plan_project(names).map(|l| (PackageKind::Project, l)),
        _ => Err(PathError::NotInstallable),
    }
}

const PREFIX: [&str; 3] = ["engine", "plugins", "marketplace"];

fn plan_one(name: &str) -> Result<(String, PathBuf), PathError> {
    let unsafe_ = || PathError::Unsafe(name.to_string());
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(unsafe_());
    }
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || bad_windows_part(p)) {
        return Err(unsafe_());
    }
    // prefix (3) + folder + at least one more part
    if parts.len() < 5 || !parts.iter().zip(PREFIX).all(|(p, want)| p.eq_ignore_ascii_case(want)) {
        return Err(PathError::NotMarketplace(name.to_string()));
    }
    let rel: PathBuf = parts[4..].iter().collect();
    Ok((parts[3].to_string(), rel))
}

pub fn plan_layout(names: &[String]) -> Result<PluginLayout, PathError> {
    if names.is_empty() {
        return Err(PathError::Empty);
    }
    let mut folder: Option<String> = None;
    let mut files = Vec::with_capacity(names.len());
    for name in names {
        let (f, rel) = plan_one(name)?;
        match &folder {
            None => folder = Some(f),
            Some(existing) if !existing.eq_ignore_ascii_case(&f) => return Err(PathError::MixedFolders),
            Some(_) => {}
        }
        files.push(PlannedFile { manifest_name: name.clone(), rel });
    }
    Ok(PluginLayout { folder: folder.unwrap(), files })
}

/// A manifest file name as a safe path relative to the engine root: no
/// absolute paths, drive letters, `..` or empty parts, and never inside
/// `.egstore` or `.easyue` (EasyUE's and Epic's work folders).
/// A name Windows silently changes: a trailing dot or space, or a bare device
/// name (CON, NUL, COM1 …) where writing would go to the device, not a file.
fn bad_windows_part(p: &str) -> bool {
    if p.ends_with('.') || p.ends_with(' ') {
        return true;
    }
    let u = p.to_ascii_uppercase();
    matches!(u.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (u.len() == 4 && (u.starts_with("COM") || u.starts_with("LPT")) && matches!(u.as_bytes()[3], b'1'..=b'9'))
}

pub fn safe_rel(name: &str) -> Result<PathBuf, PathError> {
    if name.is_empty() {
        return Err(PathError::Empty);
    }
    let unsafe_ = || PathError::Unsafe(name.to_string());
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(unsafe_());
    }
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || bad_windows_part(p)) {
        return Err(unsafe_());
    }
    if parts[0].eq_ignore_ascii_case(".egstore") || parts[0].eq_ignore_ascii_case(".easyue") {
        return Err(unsafe_());
    }
    Ok(parts.iter().collect())
}
