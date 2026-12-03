//! Danish texts shown from Rust (notifications, tray menu, tooltips).
//! UI texts live in ui/src/lib/strings.ts.

pub const LOGIN_NAG_TITLE: &str = "EasyUE";
pub const LOGIN_NAG_BODY: &str = "Log ind igen i EasyUE for at tjekke opdateringer";
pub const NOT_LOGGED_IN: &str = "Du er ikke logget ind hos Epic.";
pub const SEEN_SAVE_FAILED: &str = "Kunne ikke gemme seen.json";

pub const MENU_OPEN: &str = "Åbn EasyUE";
pub const MENU_CHECK: &str = "Tjek nu";
pub const MENU_QUIT: &str = "Afslut";

pub const TIP_LOGGED_OUT: &str = "EasyUE: log ind for at tjekke";
pub const TIP_OFFLINE: &str = "EasyUE: kan ikke nå Epic, prøver igen";
pub const TIP_FAILED: &str = "EasyUE: sidste tjek fejlede";
pub const TIP_UP_TO_DATE: &str = "EasyUE: alt er opdateret";

pub fn tip_updates(n: usize) -> String {
    if n == 1 { "EasyUE: 1 opdatering".into() } else { format!("EasyUE: {n} opdateringer") }
}
