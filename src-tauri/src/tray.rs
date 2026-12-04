//! Tray icon: menu, left-click to show, dot + tooltip from the check state.

use crate::auth::AuthState;
use crate::checker::{self, CheckStateView, CheckStatus};
use crate::texts;
use std::sync::atomic::Ordering;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const ICON: &[u8] = include_bytes!("../icons/tray.png");
const ICON_DOT: &[u8] = include_bytes!("../icons/tray-dot.png");

pub struct TrayState {
    tray: TrayIcon<Wry>,
    check: MenuItem<Wry>,
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", texts::MENU_OPEN(), true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", texts::MENU_CHECK(), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", texts::MENU_QUIT(), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &check, &PredefinedMenuItem::separator(app)?, &quit])?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(ICON)?)
        .tooltip(texts::TIP_LOGGED_OUT())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "check" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { checker::run_check(&app).await });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(TrayState { tray, check });
    Ok(())
}

/// Tooltip precedence: logged out, offline, failed, updates, up to date.
pub fn tooltip(logged_in: bool, offline: bool, view: &CheckStateView) -> String {
    let total = view.last_good.as_ref().map_or(0, |v| v.total());
    if offline {
        texts::TIP_OFFLINE().into()
    } else if !logged_in {
        texts::TIP_LOGGED_OUT().into()
    } else if matches!(view.status, CheckStatus::Failed { .. }) {
        texts::TIP_FAILED().into()
    } else if total > 0 {
        texts::tip_updates(total)
    } else {
        texts::TIP_UP_TO_DATE().into()
    }
}

pub async fn refresh(app: &AppHandle, view: &CheckStateView) {
    let Some(state) = app.try_state::<TrayState>() else { return };
    let auth = app.state::<AuthState>();
    // A running check holds the session lock: it is logged in.
    let logged_in = auth.session.try_lock().map(|g| g.is_some()).unwrap_or(true);
    let offline = auth.offline.load(Ordering::SeqCst);
    let total = view.last_good.as_ref().map_or(0, |v| v.total());
    if let Ok(icon) = Image::from_bytes(if total > 0 { ICON_DOT } else { ICON }) {
        let _ = state.tray.set_icon(Some(icon));
    }
    let _ = state.tray.set_tooltip(Some(tooltip(logged_in, offline, view)));
    let _ = state.check.set_enabled(logged_in && !checker::is_running(app));
}
