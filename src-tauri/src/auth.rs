//! Epic login: login window, session state, persisted session restore.
//! Codes and tokens are never logged or shown.

use crate::{checker, token_store};
use easyue_epic::auth::{Session, LOGIN_URL};
use easyue_epic::EpicError;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::Mutex;

pub const LOGIN_WINDOW: &str = "epic-login";

pub struct AuthState {
    pub session: Mutex<Option<Session>>,
    /// A stored login exists but could not be restored (network).
    pub offline: AtomicBool,
    /// Bumped on every login and logout. A restore that started before one of
    /// them is stale and must not touch the session or the keyring.
    pub generation: AtomicU64,
}

impl AuthState {
    pub fn new() -> Self {
        Self { session: Mutex::new(None), offline: AtomicBool::new(false), generation: AtomicU64::new(0) }
    }
}

fn bump_generation(app: &AppHandle) {
    app.state::<AuthState>().generation.fetch_add(1, Ordering::SeqCst);
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub logged_in: bool,
    pub display_name: Option<String>,
    pub offline: bool,
}

pub fn status_of(app: &AppHandle, s: &Option<Session>) -> AuthStatus {
    let offline = s.is_none() && app.state::<AuthState>().offline.load(Ordering::SeqCst);
    AuthStatus { logged_in: s.is_some(), display_name: s.as_ref().and_then(Session::display_name), offline }
}

/// Emits `auth-changed` and refreshes the tray. Call with the session lock held.
pub fn emit_status(app: &AppHandle, s: &Option<Session>) {
    let status = status_of(app, s);
    let _ = app.emit("auth-changed", &status);
    let app = app.clone();
    tauri::async_runtime::spawn(async move { checker::publish(&app).await });
}

fn set_offline(app: &AppHandle, v: bool) {
    app.state::<AuthState>().offline.store(v, Ordering::SeqCst);
}

/// Runs on the Epic redirect page only: hands the code to Rust, never logs it.
const CAPTURE_SCRIPT: &str = r#"
(function () {
  if (location.hostname !== "www.epicgames.com" || location.pathname !== "/id/api/redirect") return;
  function grab() {
    try {
      var data = JSON.parse(document.body.innerText);
      if (data && typeof data.authorizationCode === "string" && data.authorizationCode) {
        window.__TAURI_INTERNALS__.invoke("auth_capture", { code: data.authorizationCode });
      }
    } catch (e) {}
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", grab);
  else grab();
})();
"#;

#[tauri::command]
pub async fn auth_status(app: AppHandle, state: State<'_, AuthState>) -> Result<AuthStatus, String> {
    Ok(status_of(&app, &*state.session.lock().await))
}

#[tauri::command]
pub async fn start_login(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = LOGIN_URL.parse().map_err(|_| "ugyldig login-adresse".to_string())?;
    WebviewWindowBuilder::new(&app, LOGIN_WINDOW, WebviewUrl::External(url))
        .title("Log ind hos Epic")
        .inner_size(520.0, 720.0)
        .initialization_script(CAPTURE_SCRIPT)
        .build()
        .map_err(|e| format!("Kunne ikke åbne login-vinduet: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn logout(app: AppHandle) -> Result<(), String> {
    // Clear under the lock: a running check_updates holds it and saves tokens
    // before releasing, so clearing first would let that save resurrect them.
    let state = app.state::<AuthState>();
    let mut guard = state.session.lock().await;
    *guard = None;
    bump_generation(&app);
    set_offline(&app, false);
    token_store::clear();
    emit_status(&app, &guard);
    drop(guard);
    checker::reset(&app).await;
    Ok(())
}

/// Allowed only from the `epic-login` window (see capabilities/epic-login.json).
#[tauri::command]
pub async fn auth_capture(app: AppHandle, code: String) -> Result<(), String> {
    let session = Session::from_code(&code).await.map_err(|e| e.to_string())?;
    {
        let state = app.state::<AuthState>();
        let mut guard = state.session.lock().await;
        bump_generation(&app);
        // A failed save only means the next start asks for login again.
        let _ = token_store::save(&session.saved_json());
        *guard = Some(session);
        set_offline(&app, false);
        emit_status(&app, &guard);
    }
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = w.close();
    }
    checker::clear_login_nag(&app).await;
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move { checker::run_check(&app2).await });
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreOutcome {
    Restored,
    NoStored,
    Rejected,
    Offline,
}

/// Restores the stored login. A rejected login is cleared (with one "log in
/// again" notification); a network failure keeps it and marks us offline.
/// Never replaces a session that already exists (e.g. a fresh login).
pub async fn try_restore(app: &AppHandle) -> RestoreOutcome {
    let state = app.state::<AuthState>();
    let generation = state.generation.load(Ordering::SeqCst);
    let Some(json) = token_store::load() else {
        set_offline(app, false);
        return RestoreOutcome::NoStored;
    };
    let restored = Session::restore(&json).await;
    let mut guard = state.session.lock().await;
    if guard.is_some() {
        return RestoreOutcome::Restored;
    }
    if state.generation.load(Ordering::SeqCst) != generation {
        // A logout or login happened meanwhile: this restore is stale.
        return RestoreOutcome::NoStored;
    }
    match restored {
        Ok(session) => {
            // Refresh tokens rotate on login: persist the new ones.
            let _ = token_store::save(&session.saved_json());
            *guard = Some(session);
            set_offline(app, false);
            emit_status(app, &guard);
            drop(guard);
            checker::clear_login_nag(app).await;
            RestoreOutcome::Restored
        }
        Err(EpicError::LoginFailed) => {
            token_store::clear();
            set_offline(app, false);
            emit_status(app, &guard);
            drop(guard);
            checker::login_nag(app).await;
            RestoreOutcome::Rejected
        }
        Err(_) => {
            set_offline(app, true);
            emit_status(app, &guard);
            RestoreOutcome::Offline
        }
    }
}
