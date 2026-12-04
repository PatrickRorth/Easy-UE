//! Fab library fetch + mapping into easyue-core types.

use crate::auth::Session;
use crate::EpicError;
use easyue_core::fab_updates::{LibraryAsset, LibraryVersion};
use egs_api::api::types::fab_library::{FabAsset, FabLibrary};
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
            distribution: a.distribution_method.clone(),
            categories: a.categories.iter().filter_map(|c| c.name.clone()).collect(),
            image: a.images.iter().find(|i| i.type_field.eq_ignore_ascii_case("thumbnail")).or(a.images.first()).map(|i| i.url.clone()),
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

/// Slim library view for "nye køb".
pub fn to_library_items(assets: &[LibraryAsset]) -> Vec<easyue_core::model::LibraryItem> {
    assets
        .iter()
        .map(|a| easyue_core::model::LibraryItem { asset_id: a.asset_id.clone(), title: a.title.clone(), url: a.url.clone() })
        .collect()
}

const LIBRARY_URL: &str = "https://www.fab.com/e/accounts";
const USER_AGENT: &str = "UELauncher/17.0.1-37584233+++Portal+Release-Live Windows/10.0.19043.1.0.64bit";
/// Guards against a cursor loop on Epic's side (100 items per page).
const MAX_PAGES: usize = 200;

/// Walks every page. Any failing page fails the whole fetch: a partial
/// library would hide updates, so it is never returned.
pub(crate) async fn collect_pages<F, Fut>(mut fetch: F) -> Result<Vec<FabAsset>, EpicError>
where
    F: FnMut(Option<String>) -> Fut,
    Fut: std::future::Future<Output = Result<(u16, String), EpicError>>,
{
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let (status, body) = fetch(cursor.take()).await?;
        match status {
            200 => {}
            401 => return Err(EpicError::LoginFailed),
            403 => return Err(EpicError::LibraryUnavailable("Fab refused the request (403)".into())),
            s => return Err(EpicError::LibraryUnavailable(format!("Fab answered {s}"))),
        }
        let page: FabLibrary =
            serde_json::from_str(&body).map_err(|_| EpicError::LibraryUnavailable("uventet svar fra Fab".into()))?;
        out.extend(page.results);
        match page.cursors.next {
            Some(c) if !c.is_empty() => cursor = Some(c),
            _ => return Ok(out),
        }
    }
    Err(EpicError::LibraryUnavailable("for mange sider fra Fab".into()))
}

async fn fetch_once(client: &reqwest::Client, account: &str, token: &str) -> Result<Vec<FabAsset>, EpicError> {
    let url = format!("{LIBRARY_URL}/{account}/ue/library");
    collect_pages(|cursor| {
        let mut req = client.get(&url).bearer_auth(token).query(&[("count", "100")]);
        if let Some(c) = cursor {
            req = req.query(&[("cursor", c)]);
        }
        async move {
            let resp = req.send().await.map_err(|_| EpicError::Network("ingen forbindelse til Fab".into()))?;
            let status = resp.status().as_u16();
            let body = resp.text().await.map_err(|_| EpicError::Network("afbrudt svar fra Fab".into()))?;
            Ok((status, body))
        }
    })
    .await
}

/// Whole Fab library. One retry after 2 s, except when login was rejected.
/// (egs-api's own fab_library_items swallows page errors, so it is not used.)
pub async fn fetch_library(session: &mut Session) -> Result<Vec<LibraryAsset>, EpicError> {
    let user = session.egs.user_details();
    let account = user.account_id.clone().ok_or(EpicError::LoginFailed)?;
    let token = user.access_token().ok_or(EpicError::LoginFailed)?.to_string();
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| EpicError::Network("could not start the HTTP client".into()))?;
    let mut result = fetch_once(&client, &account, &token).await;
    if matches!(result, Err(ref e) if !matches!(e, EpicError::LoginFailed)) {
        tokio::time::sleep(Duration::from_secs(2)).await;
        result = fetch_once(&client, &account, &token).await;
    }
    result.map(|items| to_library_assets(&items))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(id: &str) -> String {
        format!(r#"{{"assetId":"{id}","assetNamespace":"ns","description":"","distributionMethod":"","source":"","title":"{id}","url":"","categories":null,"customAttributes":null,"images":null,"legacyItemId":null,"projectVersions":null}}"#)
    }

    fn page(next: Option<&str>, ids: &[&str]) -> (u16, String) {
        let next = next.map(|n| format!("\"{n}\"")).unwrap_or("null".into());
        let results: Vec<String> = ids.iter().map(|i| asset(i)).collect();
        (200, format!(r#"{{"cursors":{{"next":{next}}},"results":[{}]}}"#, results.join(",")))
    }

    #[tokio::test]
    async fn follows_cursor_across_pages() {
        let got = collect_pages(|cursor| async move {
            Ok(match cursor.as_deref() {
                None => page(Some("c2"), &["a", "b"]),
                Some("c2") => page(None, &["c"]),
                Some(other) => panic!("unexpected cursor {other}"),
            })
        })
        .await
        .unwrap();
        let ids: Vec<_> = got.iter().map(|a| a.asset_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
    }

    #[tokio::test]
    async fn forbidden_page_fails_whole_fetch_not_partial() {
        let r = collect_pages(|cursor| async move {
            Ok(match cursor {
                None => page(Some("c2"), &["a"]),
                Some(_) => (403, "{}".into()),
            })
        })
        .await;
        assert!(matches!(r, Err(EpicError::LibraryUnavailable(_))), "{r:?}");
    }

    #[tokio::test]
    async fn unauthorized_is_login_failed() {
        let r = collect_pages(|_| async { Ok((401, String::new())) }).await;
        assert!(matches!(r, Err(EpicError::LoginFailed)), "{r:?}");
    }

    #[tokio::test]
    async fn bad_json_fails() {
        let r = collect_pages(|_| async { Ok((200, "<html>".to_string())) }).await;
        assert!(matches!(r, Err(EpicError::LibraryUnavailable(_))), "{r:?}");
    }

    #[tokio::test]
    async fn network_error_propagates() {
        let r = collect_pages(|_| async { Err(EpicError::Network("x".into())) }).await;
        assert!(matches!(r, Err(EpicError::Network(_))), "{r:?}");
    }
}
