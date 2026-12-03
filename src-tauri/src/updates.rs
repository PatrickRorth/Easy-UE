//! Fab plugin update check. The UI triggers it (on login and "Tjek nu").

use crate::auth::AuthState;
use crate::token_store;
use easyue_core::model::UpdateInfo;
use easyue_core::paths::EpicPaths;
use easyue_epic::UpdateCheck;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

/// Last successful result (F2's tray reads this).
pub struct UpdatesState(pub Mutex<Option<Vec<UpdateInfo>>>);

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<Vec<UpdateInfo>, String> {
    let result = {
        let auth = app.state::<AuthState>();
        let mut guard = auth.0.lock().await;
        let session = guard.as_mut().ok_or("Du er ikke logget ind hos Epic.")?;
        let r = easyue_epic::check_updates(session, &EpicPaths::system()).await;
        // Tokens may have been refreshed during the calls.
        let _ = token_store::save(&session.saved_json());
        r
    };
    match result {
        UpdateCheck::Ok(list) => {
            *app.state::<UpdatesState>().0.lock().await = Some(list.clone());
            let _ = app.emit("updates-changed", &list);
            Ok(list)
        }
        UpdateCheck::Failed(msg) => Err(msg),
    }
}
