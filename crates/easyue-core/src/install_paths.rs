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
}

const PREFIX: [&str; 3] = ["engine", "plugins", "marketplace"];

fn plan_one(name: &str) -> Result<(String, PathBuf), PathError> {
    let unsafe_ = || PathError::Unsafe(name.to_string());
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(unsafe_());
    }
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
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
pub fn safe_rel(name: &str) -> Result<PathBuf, PathError> {
    if name.is_empty() {
        return Err(PathError::Empty);
    }
    let unsafe_ = || PathError::Unsafe(name.to_string());
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(unsafe_());
    }
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
        return Err(unsafe_());
    }
    if parts[0].eq_ignore_ascii_case(".egstore") || parts[0].eq_ignore_ascii_case(".easyue") {
        return Err(unsafe_());
    }
    Ok(parts.iter().collect())
}
