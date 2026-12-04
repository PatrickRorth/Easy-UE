//! The Fab library as shown on the Motorer page: one row per product, with
//! its type, categories, picture and which engines it was made for.

use crate::fab_updates::LibraryAsset;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LibKind {
    Plugin,
    AssetPack,
    Project,
    Other,
}

/// Fab's distribution method (`CODE_PLUGIN`, `ASSET_PACK`, `COMPLETE_PROJECT`).
pub fn kind_of(distribution: &str) -> LibKind {
    match distribution.to_ascii_uppercase().as_str() {
        "CODE_PLUGIN" => LibKind::Plugin,
        "ASSET_PACK" => LibKind::AssetPack,
        "COMPLETE_PROJECT" => LibKind::Project,
        _ => LibKind::Other,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibItem {
    pub asset_id: String,
    pub title: String,
    pub kind: LibKind,
    pub categories: Vec<String>,
    pub image: Option<String>,
    pub url: String,
    /// Some version has a Windows build.
    pub windows: bool,
    /// Engine versions it was made for, e.g. "5.8".
    pub engines: Vec<String>,
}

pub fn library_view(lib: &[LibraryAsset]) -> Vec<LibItem> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<LibItem> = lib
        .iter()
        .filter(|a| seen.insert(a.asset_id.to_ascii_lowercase()))
        .map(|a| {
            let mut engines: Vec<String> = a
                .versions
                .iter()
                .flat_map(|v| &v.engine_versions)
                .map(|e| e.trim_start_matches("UE_").to_string())
                .collect();
            engines.sort_by(|x, y| {
                let n = |s: &str| s.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
                n(x).cmp(&n(y))
            });
            engines.dedup();
            LibItem {
                asset_id: a.asset_id.clone(),
                title: a.title.clone(),
                kind: kind_of(&a.distribution),
                categories: a.categories.clone(),
                image: a.image.clone(),
                url: a.url.clone(),
                windows: a.versions.iter().any(|v| v.builds.iter().any(|(p, _)| p.eq_ignore_ascii_case("windows"))),
                engines,
            }
        })
        .collect();
    out.sort_by_key(|i| i.title.to_lowercase());
    out
}
