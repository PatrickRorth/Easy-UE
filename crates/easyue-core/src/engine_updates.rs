//! Installed engines (LauncherInstalled.dat) vs Epic's launcher assets.
//! Pure: no network. Only Release builds of plain `UE_<int>.<int>` count.

use crate::engines::LauncherEntry;
use crate::fab_updates::changelist;
use crate::model::{EngineUpdate, NewEngine};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBuild {
    pub app_name: String,
    pub namespace: String,
    pub build_version: String,
}

/// "UE_5.10" -> (5, 10). Variants like "UE_4.27Chaos" are not engines.
pub fn engine_version(app_name: &str) -> Option<(u32, u32)> {
    let (major, minor) = app_name.strip_prefix("UE_")?.split_once('.')?;
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(major) || !all_digits(minor) {
        return None;
    }
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// "5.8.4-58902052+++…" -> "5.8.4"
fn version_part(build: &str) -> String {
    build.split('-').next().unwrap_or_default().to_string()
}

fn local_engines(installed: &[LauncherEntry]) -> impl Iterator<Item = &LauncherEntry> {
    installed.iter().filter(|e| e.namespace_id == "ue" && engine_version(&e.app_name).is_some())
}

fn release_engines(remote: &[RemoteBuild]) -> impl Iterator<Item = &RemoteBuild> {
    remote
        .iter()
        .filter(|r| r.namespace == "ue" && engine_version(&r.app_name).is_some() && r.build_version.contains("+Release-"))
}

pub fn find_engine_updates(installed: &[LauncherEntry], remote: &[RemoteBuild]) -> Vec<EngineUpdate> {
    let mut out: Vec<EngineUpdate> = local_engines(installed)
        .filter_map(|l| {
            let r = release_engines(remote).find(|r| r.app_name == l.app_name)?;
            let (installed_cl, latest_cl) = (changelist(&l.app_version)?, changelist(&r.build_version)?);
            (latest_cl > installed_cl).then(|| EngineUpdate {
                app_name: l.app_name.clone(),
                engine_path: l.install_location.clone(),
                installed_version: version_part(&l.app_version),
                latest_version: version_part(&r.build_version),
                installed_cl,
                latest_cl,
            })
        })
        .collect();
    out.sort_by(|a, b| a.app_name.cmp(&b.app_name));
    out
}

pub fn find_new_engines(installed: &[LauncherEntry], remote: &[RemoteBuild]) -> Vec<NewEngine> {
    let Some(highest) = local_engines(installed).filter_map(|e| engine_version(&e.app_name)).max() else {
        return Vec::new();
    };
    let mut out: Vec<((u32, u32), NewEngine)> = release_engines(remote)
        .filter_map(|r| {
            let v = engine_version(&r.app_name)?;
            (v > highest).then(|| (v, NewEngine { app_name: r.app_name.clone(), version: version_part(&r.build_version) }))
        })
        .collect();
    out.sort_by_key(|(v, _)| *v);
    out.into_iter().map(|(_, n)| n).collect()
}

/// Every Release UE_x.y at Epic that is not installed (older ones too),
/// newest first. Used by "Installér motor…".
pub fn installable_engines(installed: &[LauncherEntry], remote: &[RemoteBuild]) -> Vec<NewEngine> {
    let have: Vec<&str> = local_engines(installed).map(|e| e.app_name.as_str()).collect();
    let mut out: Vec<((u32, u32), NewEngine)> = release_engines(remote)
        .filter(|r| !have.contains(&r.app_name.as_str()))
        .filter_map(|r| Some((engine_version(&r.app_name)?, NewEngine { app_name: r.app_name.clone(), version: version_part(&r.build_version) })))
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.dedup_by(|a, b| a.1.app_name == b.1.app_name);
    out.into_iter().map(|(_, n)| n).collect()
}
