//! F5: fab.com inside the main window (a child webview labelled `fab`).
//! The page gets no Tauri capability (see capabilities/default.json). EasyUE
//! only reads the page address, never its content or cookies.

use crate::auth::AuthState;
use crate::checker::{self, CheckStatus};
use crate::token_store;
use easyue_core::fab_page::{bar_state, find_asset, is_launcher_link, launcher_listing_id, listing_id, BarInput, BarState};
use easyue_core::install_paths::{PackageKind, PathError};
use easyue_core::project_add::pick_version;
use easyue_epic::download::{self, DownloadError};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl};
use tauri_plugin_opener::OpenerExt;

pub const FAB_WEBVIEW: &str = "fab";
const HOME: &str = "https://www.fab.com/";

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Nav {
    Allow,
    Install(String),
    External,
    Block,
}

fn scheme(url: &str) -> String {
    url.split(':').next().unwrap_or("").to_ascii_lowercase()
}

fn host(url: &str) -> String {
    url.split_once("://").map(|(_, r)| r.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase()).unwrap_or_default()
}

fn is_epic_or_fab(url: &str) -> bool {
    let h = host(url);
    let h = h.rsplit_once('@').map(|(_, h)| h.to_string()).unwrap_or(h);
    let h = h.split(':').next().unwrap_or("");
    ["fab.com", "epicgames.com"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

fn launcher(url: &str) -> Nav {
    launcher_listing_id(url).map(Nav::Install).unwrap_or(Nav::Block)
}

/// A navigation inside the Fab view. Every http(s) page is allowed (Fab's
/// payment runs on other sites); launcher links are caught; mail and similar
/// links go to Windows; anything else (javascript:, file:) is blocked.
pub(crate) fn nav_decision(url: &str) -> Nav {
    if is_launcher_link(url) {
        return launcher(url);
    }
    match scheme(url).as_str() {
        "http" | "https" => Nav::Allow,
        "about" if url.eq_ignore_ascii_case("about:blank") => Nav::Allow,
        "mailto" | "tel" => Nav::External,
        _ => Nav::Block,
    }
}

/// A page that wants a new window: Fab/Epic pages load in the view, other
/// web pages open in the normal browser.
pub(crate) fn new_window_decision(url: &str) -> Nav {
    if is_launcher_link(url) {
        return launcher(url);
    }
    match scheme(url).as_str() {
        "http" | "https" if is_epic_or_fab(url) => Nav::Allow,
        "http" | "https" | "mailto" => Nav::External,
        _ => Nav::Block,
    }
}

/// The page address without query or fragment (they can hold codes).
fn clean(u: &Url) -> String {
    let mut u = u.clone();
    u.set_query(None);
    u.set_fragment(None);
    u.to_string()
}

#[derive(Default)]
pub struct FabState {
    /// artifact id -> what its download is.
    kinds: Mutex<HashMap<String, PackageKind>>,
    pending: Mutex<HashSet<String>>,
}

fn open_external(app: &AppHandle, url: &str) {
    let _ = app.opener().open_url(url, None::<&str>);
}

fn builder(app: &AppHandle) -> WebviewBuilder<tauri::Wry> {
    let (a1, a2) = (app.clone(), app.clone());
    WebviewBuilder::new(FAB_WEBVIEW, WebviewUrl::External(HOME.parse().expect("home url")))
        .on_navigation(move |u| match nav_decision(u.as_str()) {
            Nav::Allow => {
                let _ = a1.emit_to("main", "fab-page", clean(u));
                true
            }
            Nav::Install(id) => {
                let _ = a1.emit_to("main", "fab-install", id);
                false
            }
            Nav::External => {
                open_external(&a1, u.as_str());
                false
            }
            Nav::Block => false,
        })
        .on_new_window(move |u, _| {
            match new_window_decision(u.as_str()) {
                Nav::Allow => {
                    let (a, u) = (a2.clone(), u.clone());
                    let _ = a2.run_on_main_thread(move || {
                        if let Some(wv) = a.get_webview(FAB_WEBVIEW) {
                            let _ = wv.navigate(u);
                        }
                    });
                }
                Nav::Install(id) => {
                    let _ = a2.emit_to("main", "fab-install", id);
                }
                Nav::External => open_external(&a2, u.as_str()),
                Nav::Block => {}
            }
            NewWindowResponse::Deny
        })
}

/// Shows the Fab view at this spot (logical pixels), creating it the first time.
#[tauri::command]
pub async fn fab_show(app: AppHandle, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let (w, h) = (w.max(50.0), h.max(50.0));
    if app.get_webview(FAB_WEBVIEW).is_none() {
        let win = app.get_window("main").ok_or("hovedvinduet mangler")?;
        win.add_child(builder(&app), LogicalPosition::new(x, y), LogicalSize::new(w, h)).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let a = app.clone();
    app.run_on_main_thread(move || {
        if let Some(wv) = a.get_webview(FAB_WEBVIEW) {
            let _ = wv.set_position(LogicalPosition::new(x, y));
            let _ = wv.set_size(LogicalSize::new(w, h));
            let _ = wv.show();
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fab_hide(app: AppHandle) -> Result<(), String> {
    let a = app.clone();
    app.run_on_main_thread(move || {
        if let Some(wv) = a.get_webview(FAB_WEBVIEW) {
            let _ = wv.hide();
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn fab_nav(app: AppHandle, action: String) -> Result<(), String> {
    let a = app.clone();
    app.run_on_main_thread(move || {
        let Some(wv) = a.get_webview(FAB_WEBVIEW) else { return };
        let _ = match action.as_str() {
            "back" => wv.eval("history.back()"),
            "forward" => wv.eval("history.forward()"),
            "reload" => wv.eval("location.reload()"),
            _ => wv.navigate(HOME.parse().expect("home url")),
        };
    })
    .map_err(|e| e.to_string())
}

/// The address shown now (Fab also changes page without a navigation).
#[tauri::command]
pub async fn fab_current_url(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let a = app.clone();
    app.run_on_main_thread(move || {
        let u = a.get_webview(FAB_WEBVIEW).and_then(|wv| wv.url().ok()).map(|u| clean(&u));
        let _ = tx.send(u);
    })
    .map_err(|e| e.to_string())?;
    Ok(rx.await.ok().flatten())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FabBar {
    pub state: BarState,
    pub asset_id: Option<String>,
    pub title: Option<String>,
}

/// What the install bar should show for this address.
#[tauri::command]
pub async fn fab_bar(app: AppHandle, url: String, waited_out: bool) -> Result<FabBar, String> {
    let listing = listing_id(&url);
    let logged_in = app.state::<AuthState>().session.lock().await.is_some();
    let library_ok = {
        let v = checker::view(&app).await;
        v.last_success.is_some() || !matches!(v.status, CheckStatus::Failed { .. })
    };
    let lib = checker::last_library(&app).await;
    let asset = listing.as_deref().and_then(|id| find_asset(&lib, id));
    let artifact = asset.and_then(|a| pick_version(&a.versions, None)).map(|v| v.artifact_id.clone());
    let kind = artifact.as_ref().and_then(|art| app.state::<FabState>().kinds.lock().unwrap().get(art).copied());
    if let (Some(a), Some(art), None) = (asset, &artifact, kind) {
        if logged_in {
            spawn_kind_lookup(&app, art.clone(), a.namespace.clone(), a.asset_id.clone());
        }
    }
    let state = bar_state(&BarInput { listing: listing.as_deref(), logged_in, library_ok, asset, kind, waited_out });
    Ok(FabBar { state, asset_id: asset.map(|a| a.asset_id.clone()), title: asset.map(|a| a.title.clone()) })
}

/// Fetches the manifest once to learn whether an item is a plugin or an asset pack.
fn spawn_kind_lookup(app: &AppHandle, artifact: String, namespace: String, asset_id: String) {
    if !app.state::<FabState>().pending.lock().unwrap().insert(artifact.clone()) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let kind = {
            let auth = app.state::<AuthState>();
            let mut guard = auth.session.lock().await;
            match guard.as_mut() {
                None => None,
                Some(session) => {
                    if easyue_epic::refresh(session).await.is_ok() {
                        let _ = token_store::save(&session.saved_json());
                        match download::prepare(session, &artifact, &namespace, &asset_id).await {
                            Ok(p) => Some(p.kind),
                            Err(DownloadError::BadPath(PathError::NotInstallable)) | Err(DownloadError::BadPath(_)) => Some(PackageKind::Unknown),
                            Err(_) => None,
                        }
                    } else {
                        None
                    }
                }
            }
        };
        let st = app.state::<FabState>();
        if let Some(k) = kind {
            st.kinds.lock().unwrap().insert(artifact.clone(), k);
        }
        st.pending.lock().unwrap().remove(&artifact);
    });
}

/// On logout: forget the Fab/Epic login in EasyUE's web profile (shared by
/// all of EasyUE's webviews; the main page keeps no data of its own).
pub fn clear_web_login(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(main) = a.get_webview_window("main") {
            let _ = main.clear_all_browsing_data();
        }
        if let Some(wv) = a.get_webview(FAB_WEBVIEW) {
            let _ = wv.navigate(HOME.parse().expect("home url"));
        }
    });
}




#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "com.epicgames.launcher://fab/plugins/egl/listings/6e79a6ea-cc70-4588-b612-bf27042d2e72";

    #[test]
    fn launcher_link_installs() {
        assert_eq!(nav_decision(LINK), Nav::Install("6e79a6ea-cc70-4588-b612-bf27042d2e72".into()));
        assert_eq!(new_window_decision(LINK), Nav::Install("6e79a6ea-cc70-4588-b612-bf27042d2e72".into()));
    }

    #[test]
    fn other_launcher_links_blocked() {
        assert_eq!(nav_decision("com.epicgames.launcher://store"), Nav::Block);
    }

    #[test]
    fn payment_page_allowed_in_view_but_popup_external() {
        assert_eq!(nav_decision("https://checkout.stripe.com/x"), Nav::Allow);
        assert_eq!(new_window_decision("https://checkout.stripe.com/x"), Nav::External);
    }

    #[test]
    fn epic_and_fab_allowed_everywhere() {
        assert_eq!(nav_decision("https://www.epicgames.com/id/login"), Nav::Allow);
        assert_eq!(new_window_decision("https://www.epicgames.com/id/login"), Nav::Allow);
        assert_eq!(new_window_decision("https://www.fab.com/listings/x"), Nav::Allow);
        assert_eq!(new_window_decision("https://fab.com.evil.com/"), Nav::External);
    }

    #[test]
    fn mail_links_go_to_windows() {
        assert_eq!(nav_decision("mailto:a@b.c"), Nav::External);
    }

    #[test]
    fn blank_page_allowed() {
        assert_eq!(nav_decision("about:blank"), Nav::Allow);
    }

    #[test]
    fn script_urls_blocked() {
        assert_eq!(nav_decision("javascript:alert(1)"), Nav::Block);
        assert_eq!(nav_decision("file:///C:/x"), Nav::Block);
    }
}
