//! Epic/Fab online access for EasyUE (egs-api wrapper, no Tauri).

pub mod auth;
pub mod library;
pub mod engines;
pub mod download;

use auth::Session;
use easyue_core::engines::{try_read_launcher_installed, LauncherEntry};
use std::future::Future;
use std::time::Duration;
use easyue_core::fab_updates::{find_updates, LibraryAsset};
use easyue_core::installed::{effective_entries, InstalledList};
use easyue_core::engine_updates::{find_engine_updates, find_new_engines};
use easyue_core::model::CheckResult;
use easyue_core::paths::EpicPaths;

#[derive(Debug, thiserror::Error)]
pub enum EpicError {
    #[error("Login mislykkedes. Log ind igen.")]
    LoginFailed,
    #[error("Kunne ikke hente Fab-biblioteket: {0}")]
    LibraryUnavailable(String),
    #[error("Netværksfejl: {0}")]
    Network(String),
}

/// egs-api builds its HTTP client without a timeout; every Epic call made
/// while the session lock is held goes through this.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(120);

pub async fn with_timeout<T>(f: impl Future<Output = Result<T, EpicError>>) -> Result<T, EpicError> {
    tokio::time::timeout(CALL_TIMEOUT, f).await.unwrap_or_else(|_| Err(EpicError::Network("Epic svarede ikke i tide".into())))
}

/// Installed items, or an error when LauncherInstalled.dat cannot be read:
/// an unreadable file must never look like "everything up to date".
pub fn read_installed(paths: &EpicPaths) -> Result<Vec<LauncherEntry>, EpicError> {
    try_read_launcher_installed(&paths.launcher_installed)
        .ok_or_else(|| EpicError::LibraryUnavailable("kunne ikke læse LauncherInstalled.dat".into()))
}

/// Refreshes the access token when it is close to expiry. This may rotate
/// the refresh token: the caller persists saved_json() straight after.
pub async fn refresh(session: &mut Session) -> Result<(), EpicError> {
    match with_timeout(async { session.egs.try_login().await.map_err(auth::map_err) }).await? {
        true => Ok(()),
        false => Err(EpicError::LoginFailed),
    }
}

/// The check after `refresh`: plugin updates, engine updates, new engines and
/// the library. Any failing part fails the whole check: a partial result would hide updates.
/// `own` is EasyUE's installed list, merged on top of LauncherInstalled.dat
/// for plugins (engines come from Epic's file only).
pub async fn check_after_refresh(session: &mut Session, paths: &EpicPaths, own: &InstalledList) -> Result<CheckOutput, EpicError> {
    let installed = read_installed(paths)?;
    let plugins_installed = effective_entries(&installed, own, |p| p.is_dir());
    with_timeout(async {
        let library = library::fetch_library(session).await?;
        let remote = engines::fetch_remote_builds(session).await?;
        let result = CheckResult {
            plugins: find_updates(&plugins_installed, &library),
            engines: find_engine_updates(&installed, &remote),
            new_engines: find_new_engines(&installed, &remote),
            library: library::to_library_items(&library),
        };
        Ok(CheckOutput { result, library })
    })
    .await
}

/// A check's result plus the full library (for "Installér plugin…").
pub struct CheckOutput {
    pub result: CheckResult,
    pub library: Vec<LibraryAsset>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn stalled_call_times_out_as_network() {
        let r: Result<(), EpicError> = with_timeout(std::future::pending()).await;
        assert!(matches!(r, Err(EpicError::Network(_))), "{r:?}");
    }

    #[tokio::test]
    async fn timeout_passes_results_through() {
        assert!(matches!(with_timeout(async { Err::<(), _>(EpicError::LoginFailed) }).await, Err(EpicError::LoginFailed)));
        assert_eq!(with_timeout(async { Ok::<_, EpicError>(7) }).await.unwrap(), 7);
    }

    #[tokio::test]
    async fn unreadable_launcher_file_fails_the_check() {
        let paths = EpicPaths {
            launcher_installed: std::path::PathBuf::from(r"Z:\does
ot\exist\LauncherInstalled.dat"),
            manifests_dir: std::path::PathBuf::new(),
            ue_local_app_data: std::path::PathBuf::new(),
            epic_backup: std::path::PathBuf::new(),
        };
        assert!(matches!(read_installed(&paths), Err(EpicError::LibraryUnavailable(_))));
    }
}
