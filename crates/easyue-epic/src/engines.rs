//! Newest engine builds from Epic's launcher assets list.

use crate::auth::Session;
use crate::EpicError;
use easyue_core::engine_updates::RemoteBuild;
use egs_api::api::error::EpicAPIError;

/// Only a 401 means the login was rejected. Everything else from this call
/// (including Epic error JSON) is a network problem and never logs out.
pub fn map_assets_err(e: EpicAPIError) -> EpicError {
    match e {
        EpicAPIError::HttpError { status, .. } if status.as_u16() == 401 => EpicError::LoginFailed,
        _ => EpicError::Network("Epic-motorlisten svarede ikke".into()),
    }
}

pub async fn fetch_remote_builds(session: &mut Session) -> Result<Vec<RemoteBuild>, EpicError> {
    let assets = session.egs.try_list_assets(None, None).await.map_err(map_assets_err)?;
    Ok(assets
        .into_iter()
        .map(|a| RemoteBuild { app_name: a.app_name, namespace: a.namespace, build_version: a.build_version })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_api_error_is_network_not_login() {
        assert!(matches!(map_assets_err(EpicAPIError::APIError("errors.com.epicgames.common.server_error".into())), EpicError::Network(_)));
        assert!(matches!(map_assets_err(EpicAPIError::HttpError { status: reqwest::StatusCode::INTERNAL_SERVER_ERROR, body: String::new() }), EpicError::Network(_)));
        assert!(matches!(map_assets_err(EpicAPIError::HttpError { status: reqwest::StatusCode::UNAUTHORIZED, body: String::new() }), EpicError::LoginFailed));
    }
}
