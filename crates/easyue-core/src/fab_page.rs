//! The Fab page shown in EasyUE: which product an address points at, and
//! what EasyUE's install bar should say about it. Pure: no network.

use crate::fab_updates::LibraryAsset;
use crate::install_paths::PackageKind;
use serde::Serialize;

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// (scheme, host, path) without query or fragment, lowercased scheme and host.
fn split(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    Some((scheme.to_ascii_lowercase(), host.to_ascii_lowercase(), path.to_string()))
}

fn uuid_after(path: &str, prefix: &[&str]) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() <= prefix.len() || !parts.iter().zip(prefix).all(|(p, want)| p.eq_ignore_ascii_case(want)) {
        return None;
    }
    let id = parts[prefix.len()].to_ascii_lowercase();
    is_uuid(&id).then_some(id)
}

/// The listing uuid of a fab.com product page (`/listings/<uuid>`), lowercased.
pub fn listing_id(url: &str) -> Option<String> {
    let (scheme, host, path) = split(url)?;
    if !(scheme == "https" || scheme == "http") || !(host == "fab.com" || host == "www.fab.com") {
        return None;
    }
    uuid_after(&path, &["listings"])
}

/// The listing uuid in a launcher link `<scheme>://fab/plugins/egl/listings/<uuid>`.
pub fn launcher_listing_id(url: &str) -> Option<String> {
    let (scheme, host, path) = split(url)?;
    if scheme == "http" || scheme == "https" || host != "fab" {
        return None;
    }
    uuid_after(&path, &["plugins", "egl", "listings"])
}

/// A link meant for Epic Games Launcher (Fab's own install button).
pub fn is_launcher_link(url: &str) -> bool {
    url.split_once("://").is_some_and(|(s, _)| s.eq_ignore_ascii_case("com.epicgames.launcher"))
}

/// The library item whose fab.com address has this listing id.
pub fn find_asset<'a>(lib: &'a [LibraryAsset], id: &str) -> Option<&'a LibraryAsset> {
    lib.iter().find(|a| listing_id(&a.url).as_deref() == Some(id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BarState {
    NoProduct,
    NotOwned,
    NotFoundAfterWait,
    NeedLogin,
    LibraryDown,
    Checking,
    /// Could not learn whether it is a plugin or an asset pack (retried later).
    KindFailed,
    CanInstallPlugin,
    CanAddToProject,
    NotInstallable,
}

pub struct BarInput<'a> {
    pub listing: Option<&'a str>,
    pub logged_in: bool,
    pub library_ok: bool,
    pub asset: Option<&'a LibraryAsset>,
    pub kind: Option<PackageKind>,
    /// The page has waited long enough for a purchase to show up.
    pub waited_out: bool,
    /// The last try to learn the package kind failed.
    pub kind_failed: bool,
}

pub fn bar_state(i: &BarInput) -> BarState {
    if i.listing.is_none() {
        return BarState::NoProduct;
    }
    if !i.logged_in {
        return BarState::NeedLogin;
    }
    if !i.library_ok {
        return BarState::LibraryDown;
    }
    let Some(asset) = i.asset else {
        return if i.waited_out { BarState::NotFoundAfterWait } else { BarState::NotOwned };
    };
    let windows = asset.versions.iter().any(|v| v.builds.iter().any(|(p, _)| p.eq_ignore_ascii_case("windows")));
    if !windows {
        return BarState::NotInstallable;
    }
    match i.kind {
        None if i.kind_failed => BarState::KindFailed,
        None => BarState::Checking,
        Some(PackageKind::Plugin) => BarState::CanInstallPlugin,
        Some(PackageKind::AssetPack) => BarState::CanAddToProject,
        Some(_) => BarState::NotInstallable,
    }
}
