//! Compares installed Fab plugins (LauncherInstalled.dat) with a Fab library snapshot.
//! Pure: no network. The rules were proven by the F1 spike.

use crate::engines::LauncherEntry;
use crate::model::{InstallCandidate, UpdateInfo};

pub const FAB_NAMESPACE: &str = "89efe5924d3d467c839449ab6ab52e7f";

#[derive(Debug, Clone, PartialEq)]
pub struct LibraryAsset {
    pub asset_id: String,
    pub namespace: String,
    pub legacy_item_id: Option<String>,
    pub title: String,
    pub url: String,
    pub versions: Vec<LibraryVersion>,
    /// Fab's distribution method, e.g. "plugin" or "asset-pack" ("" if unknown).
    pub distribution: String,
    /// Fab category names, e.g. "Environments".
    pub categories: Vec<String>,
    /// A picture of the product (thumbnail when Fab has one).
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LibraryVersion {
    pub artifact_id: String,
    pub engine_versions: Vec<String>,
    /// (platform, build_version)
    pub builds: Vec<(String, String)>,
}

/// "5.8.0-55836734+++UE5+…" -> 55836734
pub fn changelist(build: &str) -> Option<u64> {
    build.split_once('-')?.1.split('+').next()?.parse().ok()
}

/// "5.8.0-…" -> "5.8"
fn major_minor(app_version: &str) -> Option<String> {
    let v = app_version.split('-').next()?;
    let mut parts = v.split('.');
    Some(format!("{}.{}", parts.next()?, parts.next()?))
}

/// Newest Windows build (changelist, build string) among `versions`.
fn newest_windows<'a>(versions: impl Iterator<Item = &'a LibraryVersion>) -> Option<(u64, String)> {
    versions
        .flat_map(|v| v.builds.iter())
        .filter(|(platform, _)| platform.eq_ignore_ascii_case("Windows"))
        .filter_map(|(_, b)| changelist(b).map(|cl| (cl, b.clone())))
        .max_by_key(|(cl, _)| *cl)
}

pub fn find_updates(installed: &[LauncherEntry], library: &[LibraryAsset]) -> Vec<UpdateInfo> {
    let mut out: Vec<UpdateInfo> = installed
        .iter()
        .filter(|e| e.namespace_id == FAB_NAMESPACE)
        .filter_map(|e| {
            let installed_cl = changelist(&e.app_version)?;
            // 1) exact artifact match
            let by_artifact = library.iter().find_map(|a| {
                let v: Vec<_> = a.versions.iter().filter(|v| v.artifact_id == e.artifact_id).collect();
                (!v.is_empty()).then(|| (a, newest_windows(v.into_iter())))
            });
            // 2) legacy item id, restricted to the installed engine's major.minor
            let installable = by_artifact.is_some();
            let (asset, newest) = match by_artifact {
                Some(found) => found,
                None => {
                    let mm = major_minor(&e.app_version)?;
                    let a = library.iter().find(|a| a.legacy_item_id.as_deref() == Some(e.item_id.as_str()) && !e.item_id.is_empty())?;
                    (a, newest_windows(a.versions.iter().filter(|v| v.engine_versions.iter().any(|ev| ev.strip_prefix("UE_").unwrap_or(ev) == mm))))
                }
            };
            let (latest_cl, latest_build) = newest?;
            (latest_cl > installed_cl).then(|| UpdateInfo {
                title: asset.title.clone(),
                engine_path: e.install_location.clone(),
                artifact_id: e.artifact_id.clone(),
                asset_id: asset.asset_id.clone(),
                namespace: asset.namespace.clone(),
                installed_cl,
                latest_cl,
                latest_build,
                fab_url: asset.url.clone(),
                installable,
            })
        })
        .collect();
    out.sort_by_key(|u| u.title.to_lowercase());
    out
}

/// Library plugins with a Windows build for engine `engine_mm` ("5.8"),
/// minus those whose artifact folder is already installed. Sorted by title.
/// Fab says it is a plugin (`CODE_PLUGIN`), or does not say. Asset packs and
/// complete projects are not plugins.
pub fn may_be_plugin(distribution: &str) -> bool {
    distribution.is_empty() || distribution.to_ascii_uppercase().contains("PLUGIN")
}

pub fn install_candidates(library: &[LibraryAsset], engine_mm: &str, installed_folders: &[String]) -> Vec<InstallCandidate> {
    let ue = format!("UE_{engine_mm}");
    let mut out: Vec<InstallCandidate> = library
        .iter()
        .filter(|a| may_be_plugin(&a.distribution))
        .filter_map(|a| {
            let (cl_build, artifact) = a
                .versions
                .iter()
                .filter(|v| v.engine_versions.iter().any(|ev| ev == &ue || ev == engine_mm))
                .filter_map(|v| newest_windows(std::iter::once(v)).map(|nb| (nb, &v.artifact_id)))
                .max_by_key(|((cl, _), _)| *cl)?;
            if installed_folders.iter().any(|f| f.eq_ignore_ascii_case(artifact)) {
                return None;
            }
            Some(InstallCandidate {
                asset_id: a.asset_id.clone(),
                namespace: a.namespace.clone(),
                artifact_id: artifact.clone(),
                title: a.title.clone(),
                build_version: cl_build.1,
            })
        })
        .collect();
    out.sort_by_key(|c| c.title.to_lowercase());
    // Epic's library can list the same asset twice: keep one row per asset.
    let mut seen = std::collections::HashSet::new();
    out.retain(|c| seen.insert(c.asset_id.to_ascii_lowercase()));
    out
}
