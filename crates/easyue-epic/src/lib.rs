//! Epic/Fab online access for EasyUE (egs-api wrapper, no Tauri).

pub mod auth;
pub mod library;

use auth::Session;
use easyue_core::engines::read_launcher_installed;
use easyue_core::fab_updates::find_updates;
use easyue_core::model::UpdateInfo;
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

/// `Failed` is never shown as "0 opdateringer".
#[derive(Debug, Clone, PartialEq)]
pub enum UpdateCheck {
    Ok(Vec<UpdateInfo>),
    Failed(String),
}

pub async fn check_updates(session: &mut Session, paths: &EpicPaths) -> UpdateCheck {
    // Refreshes the access token when it is close to expiry (rotates the
    // refresh token too; the caller persists saved_json() afterwards).
    match session.egs.try_login().await {
        Ok(true) => {}
        Ok(false) => return UpdateCheck::Failed(EpicError::LoginFailed.to_string()),
        Err(e) => return UpdateCheck::Failed(auth::map_err(e).to_string()),
    }
    let installed = read_launcher_installed(&paths.launcher_installed);
    match library::fetch_library(session).await {
        Ok(lib) => UpdateCheck::Ok(find_updates(&installed, &lib)),
        Err(e) => UpdateCheck::Failed(e.to_string()),
    }
}
