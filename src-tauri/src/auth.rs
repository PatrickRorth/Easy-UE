//! Epic login: login window, session state, persisted session restore.
//! Codes and tokens are never logged or shown.

use crate::token_store;
use easyue_epic::auth::{Session, LOGIN_URL};
use easyue_epic::EpicError;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::Mutex;

pub const LOGIN_WINDOW: &str = "epic-login";

pub struct AuthState(pub Mutex<Option<Session>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub logged_in: bool,
    pub display_name: Option<String>,
}

fn status_of(s: &Option<Session>) -> AuthStatus {
    AuthStatus { logged_in: s.is_some(), display_name: s.as_ref().and_then(Session::display_name) }
}

async fn set_session(app: &AppHandle, session: Option<Session>) {
    let state = app.state::<AuthState>();
    let mut guard = state.0.lock().await;
    *guard = session;
    let _ = app.emit("auth-changed", status_of(&guard));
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
pub async fn auth_status(state: State<'_, AuthState>) -> Result<AuthStatus, String> {
    Ok(status_of(&*state.0.lock().await))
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
    let mut guard = state.0.lock().await;
    *guard = None;
    token_store::clear();
    let _ = app.emit("auth-changed", status_of(&guard));
    Ok(())
}

/// Allowed only from the `epic-login` window (see capabilities/epic-login.json).
#[tauri::command]
pub async fn auth_capture(app: AppHandle, code: String) -> Result<(), String> {
    let session = Session::from_code(&code).await.map_err(|e| e.to_string())?;
    // A failed save only means the next start asks for login again.
    let _ = token_store::save(&session.saved_json());
    set_session(&app, Some(session)).await;
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = w.close();
    }
    Ok(())
}

/// Background restore at startup. A rejected session is cleared; a network
/// failure keeps the stored session for the next start.
pub fn restore_in_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let Some(json) = token_store::load() else { return };
        match Session::restore(&json).await {
            Ok(session) => {
                // Refresh tokens rotate on login: persist the new ones.
                let _ = token_store::save(&session.saved_json());
                set_session(&app, Some(session)).await;
            }
            Err(EpicError::LoginFailed) => token_store::clear(),
            Err(_) => {}
        }
    });
}
