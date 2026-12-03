//! Fab library fetch + mapping into easyue-core types.

use crate::auth::Session;
use crate::EpicError;
use easyue_core::fab_updates::{LibraryAsset, LibraryVersion};
use egs_api::api::error::EpicAPIError;
use egs_api::api::types::fab_library::FabAsset;
use std::time::Duration;

pub fn to_library_assets(items: &[FabAsset]) -> Vec<LibraryAsset> {
    items
        .iter()
        .map(|a| LibraryAsset {
            asset_id: a.asset_id.clone(),
            namespace: a.asset_namespace.clone(),
            legacy_item_id: a.legacy_item_id.clone(),
            title: a.title.clone(),
            url: a.url.clone(),
            versions: a
                .project_versions
                .iter()
                .map(|v| LibraryVersion {
                    artifact_id: v.artifact_id.clone(),
                    engine_versions: v.engine_versions.clone(),
                    builds: v.build_versions.iter().map(|b| (b.platform.clone(), b.build_version.clone())).collect(),
                })
                .collect(),
        })
        .collect()
}

fn describe(e: &EpicAPIError) -> String {
    match e {
        EpicAPIError::FabTimeout => "Fab afviste forespørgslen (403)".into(),
        EpicAPIError::NetworkError(_) => "ingen forbindelse".into(),
        EpicAPIError::HttpError { status, .. } => format!("Fab svarede {status}"),
        EpicAPIError::InvalidCredentials => "login er udløbet".into(),
        _ => "uventet svar fra Fab".into(),
    }
}

/// Whole Fab library. One retry after 2 s on any failure, then `Err`.
pub async fn fetch_library(session: &mut Session) -> Result<Vec<LibraryAsset>, EpicError> {
    let account = session.account_id().ok_or(EpicError::LoginFailed)?;
    let mut last = String::new();
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        match session.egs.try_fab_library_items(account.clone()).await {
            Ok(lib) => return Ok(to_library_assets(&lib.results)),
            Err(e) => last = describe(&e),
        }
    }
    Err(EpicError::LibraryUnavailable(last))
}
