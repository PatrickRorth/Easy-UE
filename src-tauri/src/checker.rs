//! Background update check: state, run_check, scheduler, notifications.
//! Rust owns the check so it runs with the window hidden (F2 spec 5).

use crate::auth::{self, AuthState, RestoreOutcome};
use crate::{texts, token_store};
use chrono::{DateTime, Utc};
use easyue_core::model::{CheckResult, EngineUpdate, LibraryItem, NewEngine, UpdateInfo};
use easyue_core::fab_updates::LibraryAsset;
use easyue_core::installed::{self, InstalledList};
use easyue_core::paths::EpicPaths;
use easyue_core::seen::{self, notification_text, should_check, Seen};
use easyue_epic::EpicError;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Mutex;

/// What the UI sees of one result. The full library never leaves Rust.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckView {
    pub plugins: Vec<UpdateInfo>,
    pub engines: Vec<EngineUpdate>,
    pub new_engines: Vec<NewEngine>,
    pub new_purchases: Vec<LibraryItem>,
}

impl CheckView {
    pub fn from_result(r: &CheckResult, seen: &Seen) -> CheckView {
        CheckView {
            plugins: r.plugins.clone(),
            engines: r.engines.clone(),
            new_engines: r.new_engines.clone(),
            new_purchases: seen.new_purchases(&r.library),
        }
    }

    pub fn total(&self) -> usize {
        self.plugins.len() + self.engines.len() + self.new_engines.len() + self.new_purchases.len()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CheckStatus {
    Idle,
    Running,
    Failed { message: String, at: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckStateView {
    pub last_good: Option<CheckView>,
    pub status: CheckStatus,
    pub last_success: Option<String>,
}

struct Inner {
    last_good: Option<CheckResult>,
    /// Full Fab library from the last good check (install candidates).
    last_library: Vec<LibraryAsset>,
    status: CheckStatus,
    last_success: Option<DateTime<Utc>>,
}

pub struct CheckState {
    inner: Mutex<Inner>,
    running: AtomicBool,
    /// Failed checks in a row (quick retries on the next ticks, see should_check).
    failures: AtomicU32,
}

/// Clears `running` even if the check panics or is cancelled.
struct RunningGuard<'a>(&'a AtomicBool);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl CheckState {
    pub fn new() -> Self {
        Self { inner: Mutex::new(Inner { last_good: None, last_library: Vec::new(), status: CheckStatus::Idle, last_success: None }), running: AtomicBool::new(false), failures: AtomicU32::new(0) }
    }
}

/// `seen.json`, loaded once at start.
pub struct SeenState(pub Mutex<Seen>);

impl SeenState {
    pub fn load() -> Self {
        Self(Mutex::new(Seen::load(&seen::default_path())))
    }
}

fn save_seen(s: &Seen) -> Result<(), String> {
    s.save(&seen::default_path()).map_err(|_| texts::SEEN_SAVE_FAILED().to_string())
}

pub async fn view(app: &AppHandle) -> CheckStateView {
    let st = app.state::<CheckState>();
    let inner = st.inner.lock().await;
    let seen = app.state::<SeenState>();
    let seen = seen.0.lock().await;
    CheckStateView {
        last_good: inner.last_good.as_ref().map(|r| CheckView::from_result(r, &seen)),
        status: inner.status.clone(),
        last_success: inner.last_success.map(|t| t.to_rfc3339()),
    }
}

/// Emits `check-state` and refreshes the tray.
pub async fn publish(app: &AppHandle) {
    let v = view(app).await;
    let _ = app.emit("check-state", &v);
    crate::refresh_tray(app, &v).await;
}

pub fn is_running(app: &AppHandle) -> bool {
    app.state::<CheckState>().running.load(Ordering::SeqCst)
}

/// Called on logout: forget everything shown.
pub async fn reset(app: &AppHandle) {
    {
        let st = app.state::<CheckState>();
        let mut inner = st.inner.lock().await;
        *inner = Inner { last_good: None, last_library: Vec::new(), status: CheckStatus::Idle, last_success: None };
    }
    publish(app).await;
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// One "log in again" notification until the next successful login.
pub async fn login_nag(app: &AppHandle) {
    let seen = app.state::<SeenState>();
    let mut seen = seen.0.lock().await;
    if !seen.login_nag_sent {
        notify(app, texts::LOGIN_NAG_TITLE(), texts::LOGIN_NAG_BODY());
        seen.login_nag_sent = true;
        let _ = save_seen(&seen);
    }
}

pub async fn clear_login_nag(app: &AppHandle) {
    let seen = app.state::<SeenState>();
    let mut seen = seen.0.lock().await;
    if seen.login_nag_sent {
        seen.login_nag_sent = false;
        let _ = save_seen(&seen);
    }
}

/// The Fab library from the last good check (empty before the first one).
pub async fn last_library(app: &AppHandle) -> Vec<LibraryAsset> {
    app.state::<CheckState>().inner.lock().await.last_library.clone()
}

/// Plugin updates from the last good check.
pub async fn last_plugin_updates(app: &AppHandle) -> Vec<UpdateInfo> {
    app.state::<CheckState>().inner.lock().await.last_good.as_ref().map(|r| r.plugins.clone()).unwrap_or_default()
}

/// Engine updates from the last good check.
pub async fn last_engine_updates(app: &AppHandle) -> Vec<EngineUpdate> {
    app.state::<CheckState>().inner.lock().await.last_good.as_ref().map(|r| r.engines.clone()).unwrap_or_default()
}

/// Runs one check now unless one is already running.
pub async fn run_check(app: &AppHandle) {
    let st = app.state::<CheckState>();
    if st.running.swap(true, Ordering::SeqCst) {
        return;
    }
    {
        st.inner.lock().await.status = CheckStatus::Running;
    }
    publish(app).await;

    let _guard = RunningGuard(&st.running);

    let outcome = {
        let auth = app.state::<AuthState>();
        let mut guard = auth.session.lock().await;
        match guard.as_mut() {
            None => None,
            Some(session) => {
                let account = session.account_id();
                let r = match easyue_epic::refresh(session).await {
                    Ok(()) => {
                        // Persist rotated tokens before the long calls: quitting mid-check
                        // must not leave an already-used refresh token in the keyring.
                        let _ = token_store::save(&session.saved_json());
                        easyue_epic::check_after_refresh(session, &EpicPaths::system(), &InstalledList::load(&installed::default_path())).await
                    }
                    Err(e) => Err(e),
                };
                if matches!(r, Err(EpicError::LoginFailed)) {
                    *guard = None;
                    token_store::clear();
                    auth::emit_status(app, &guard);
                }
                Some((account, r))
            }
        }
    };

    let now = Utc::now();
    let at = now.to_rfc3339();
    match outcome {
        None => st.inner.lock().await.status = CheckStatus::Idle,
        Some((account, result)) => {
            // Lock order everywhere: inner before seen (see `view`).
            let mut inner = st.inner.lock().await;
            let seen = app.state::<SeenState>();
            let mut seen = seen.0.lock().await;
            seen.last_check = Some(now);
            if result.is_ok() {
                st.failures.store(0, Ordering::SeqCst);
                if let Some(id) = account.as_deref() {
                    seen.set_account(id);
                }
            } else {
                st.failures.fetch_add(1, Ordering::SeqCst);
            }
            let mut nag = false;
            match result {
                Ok(out) => {
                    let r = out.result;
                    inner.last_library = out.library;
                    let labels = seen.apply_check(&r);
                    if let Some((title, body)) = notification_text(&labels) {
                        notify(app, &title, &body);
                    }
                    inner.status = match save_seen(&seen) {
                        Ok(()) => CheckStatus::Idle,
                        Err(message) => CheckStatus::Failed { message, at },
                    };
                    inner.last_good = Some(r);
                    inner.last_success = Some(now);
                }
                Err(e) => {
                    let _ = save_seen(&seen);
                    if matches!(e, EpicError::LoginFailed) {
                        inner.last_good = None;
                        nag = true;
                    }
                    inner.status = CheckStatus::Failed { message: e.to_string(), at };
                }
            }
            drop(seen);
            drop(inner);
            if nag {
                login_nag(app).await;
            }
        }
    }
    drop(_guard);
    publish(app).await;
    crate::epic_sync::sync_pending(app).await;
}

const TICK: Duration = Duration::from_secs(15 * 60);

/// Restore login, check, then every 15 min: retry an offline restore, or
/// check when 6 h of wall-clock time have passed since the last attempt.
pub fn spawn_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if auth::try_restore(&app).await == RestoreOutcome::Restored {
            run_check(&app).await;
        }
        loop {
            tokio::time::sleep(TICK).await;
            tick(&app).await;
        }
    });
}

async fn tick(app: &AppHandle) {
    let auth = app.state::<AuthState>();
    let logged_in = auth.session.lock().await.is_some();
    if !logged_in {
        if auth.offline.load(Ordering::SeqCst) && auth::try_restore(app).await == RestoreOutcome::Restored {
            run_check(app).await;
        }
        return;
    }
    let last = app.state::<SeenState>().0.lock().await.last_check;
    let failures = app.state::<CheckState>().failures.load(Ordering::SeqCst);
    if should_check(last, Utc::now(), failures) {
        run_check(app).await;
    }
}

#[tauri::command]
pub async fn check_now(app: AppHandle) -> Result<(), String> {
    if app.state::<AuthState>().session.lock().await.is_none() {
        return Err(texts::NOT_LOGGED_IN().into());
    }
    tauri::async_runtime::spawn(async move { run_check(&app).await });
    Ok(())
}

#[tauri::command]
pub async fn get_check_state(app: AppHandle) -> Result<CheckStateView, String> {
    Ok(view(&app).await)
}

#[tauri::command]
pub async fn dismiss_new_purchases(app: AppHandle) -> Result<CheckStateView, String> {
    {
        let st = app.state::<CheckState>();
        let inner = st.inner.lock().await;
        if let Some(r) = inner.last_good.as_ref() {
            let seen = app.state::<SeenState>();
            let mut seen = seen.0.lock().await;
            seen.dismiss_purchases(&r.library);
            save_seen(&seen)?;
        }
    }
    publish(&app).await;
    Ok(view(&app).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> LibraryItem {
        LibraryItem { asset_id: id.into(), title: id.into(), url: String::new() }
    }

    #[test]
    fn check_view_hides_library_and_lists_new_purchases() {
        let r = CheckResult { plugins: vec![], engines: vec![], new_engines: vec![], library: vec![item("a"), item("b"), item("c")] };
        let seen = Seen { library_known: vec!["a".into(), "b".into()], ..Seen::default() };
        let v = CheckView::from_result(&r, &seen);
        assert_eq!(v.new_purchases, vec![item("c")]);
        let json = serde_json::to_value(&v).unwrap();
        assert!(json.get("library").is_none());
        assert!(json.get("newPurchases").is_some());
    }
}
