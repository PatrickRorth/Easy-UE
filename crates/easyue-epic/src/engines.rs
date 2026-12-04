//! Newest engine builds from Epic's launcher assets list.

use crate::auth::Session;
use crate::EpicError;
use easyue_core::engine_updates::RemoteBuild;
use egs_api::api::error::EpicAPIError;

/// Spec 6.8.3: no error from this call ever logs out (try_login just
/// succeeded, so a 401 here is Epic's problem, not a rejected login).
pub fn map_assets_err(_e: EpicAPIError) -> EpicError {
    EpicError::Network("Epic's engine list did not respond".into())
}

pub async fn fetch_remote_builds(session: &mut Session) -> Result<Vec<RemoteBuild>, EpicError> {
    let assets = session.egs.try_list_assets(None, None).await.map_err(map_assets_err)?;
    Ok(assets
        .into_iter()
        .map(|a| RemoteBuild { app_name: a.app_name, namespace: a.namespace, build_version: a.build_version })
        .collect())
}

/// The catalog text naming an engine build's preview (e.g. "Preview 2").
pub async fn fetch_version_title(session: &mut Session, namespace: &str, catalog_item_id: &str, app_name: &str) -> Result<Option<String>, EpicError> {
    let asset = egs_api::api::types::epic_asset::EpicAsset {
        namespace: namespace.into(),
        catalog_item_id: catalog_item_id.into(),
        app_name: app_name.into(),
        ..Default::default()
    };
    let info = session.egs.try_asset_info(&asset).await.map_err(map_assets_err)?;
    // Seen on UE_5.9 Preview 2: description "Preview 2", no version title.
    Ok(info.and_then(|i| {
        let title = i.release_info.as_ref().and_then(|r| r.iter().find(|x| x.app_id.as_deref() == Some(app_name)).and_then(|x| x.version_title.clone()));
        title.or(i.description)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_api_error_is_network_not_login() {
        assert!(matches!(map_assets_err(EpicAPIError::APIError("errors.com.epicgames.common.server_error".into())), EpicError::Network(_)));
        assert!(matches!(map_assets_err(EpicAPIError::HttpError { status: reqwest::StatusCode::INTERNAL_SERVER_ERROR, body: String::new() }), EpicError::Network(_)));
        // Spec 6.8.3: nothing from the assets call ever logs out, not even 401.
        assert!(matches!(map_assets_err(EpicAPIError::HttpError { status: reqwest::StatusCode::UNAUTHORIZED, body: String::new() }), EpicError::Network(_)));
    }
}
