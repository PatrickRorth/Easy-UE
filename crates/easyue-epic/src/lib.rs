//! Epic/Fab online access for EasyUE (egs-api wrapper, no Tauri).

pub mod auth;
pub mod library;
pub mod engines;

use auth::Session;
use easyue_core::engines::read_launcher_installed;
use easyue_core::fab_updates::find_updates;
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

/// One full check: plugin updates, engine updates, new engines and the library.
/// Any failing part fails the whole check: a partial result would hide updates.
pub async fn check(session: &mut Session, paths: &EpicPaths) -> Result<CheckResult, EpicError> {
    // Refreshes the access token when it is close to expiry (rotates the
    // refresh token too; the caller persists saved_json() afterwards).
    match session.egs.try_login().await {
        Ok(true) => {}
        Ok(false) => return Err(EpicError::LoginFailed),
        Err(e) => return Err(auth::map_err(e)),
    }
    let installed = read_launcher_installed(&paths.launcher_installed);
    let library = library::fetch_library(session).await?;
    let remote = engines::fetch_remote_builds(session).await?;
    Ok(CheckResult {
        plugins: find_updates(&installed, &library),
        engines: find_engine_updates(&installed, &remote),
        new_engines: find_new_engines(&installed, &remote),
        library: library::to_library_items(&library),
    })
}
