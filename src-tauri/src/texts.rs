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

// Plugin install (F3). Wording from docs/specs/2026-12-03-f3-plugins-design.md pkt. 5.8.
pub const INSTALL_NOT_LOGGED_IN: &str = "Log ind hos Epic for at installere.";
pub const INSTALL_HASH_BAD: &str = "En fil fra Epic var beskadiget. Intet er ændret. Prøv igen.";
pub const INSTALL_NETWORK: &str = "Download fejlede: Epic svarede ikke. Intet er ændret.";
pub const INSTALL_BAD_PATH: &str = "Epics filliste så forkert ud. Intet er ændret.";
pub const INSTALL_LOCKED: &str = "En fil i pluginnet er i brug. Luk programmer, der bruger motoren, og prøv igen.";
pub const INSTALL_BUSY: &str = "Et andet job kører allerede.";
pub const DISK_FULL: &str = "Disken blev fuld. Motoren er som før. Frigør plads og tryk Fortsæt.";
pub const EPIC_DOWN: &str = "Epic svarer ikke lige nu. Prøv igen senere.";
pub const ENGINE_NO_MANIFEST: &str = "Motorens Epic-manifest mangler. Lad Epic Games Launcher verificere motoren først.";
pub const ENGINE_ALREADY_CURRENT: &str = "Motoren er allerede opdateret.";
pub const ENGINE_UPDATE_FIRST: &str = "Opdatér motoren først. Dele kan kun rettes på Epics nyeste version.";
pub const ENGINE_PARTS_SAME: &str = "Ingen dele er ændret.";
pub const ENGINE_NOTHING_TO_RESUME: &str = "Der er intet at fortsætte.";
pub const ENGINE_PLAN_STALE: &str = "Epic har en nyere version nu. Start opdateringen igen.";
pub const FOLDER_NOT_EMPTY: &str = "Mappen er ikke tom. Vælg en anden.";
pub const FOLDER_FORBIDDEN: &str = "Den mappe må EasyUE ikke bruge.";
pub const FOLDER_IN_ENGINE: &str = "Mappen ligger i en anden motor.";
pub const FOLDER_IN_PROJECT: &str = "Mappen ligger i en projektmappe.";
pub const FOLDER_DRIVE_ROOT: &str = "Vælg en mappe, ikke et helt drev.";
pub const PREREQ_MISSING: &str = "Motoren har ikke Windows-forudsætningerne med.";
pub const DELETE_FAILED: &str = "Kunne ikke slette alt. Prøv igen.";
pub const DELETE_NOT_ALLOWED: &str = "Den mappe er ikke en motor, EasyUE må slette.";
pub const EPIC_RUNNING: &str = "Luk Epic Games Launcher først.";
pub const ENGINE_COMMIT_WAITING: &str = "De nye filer er på plads. Luk Epic Games Launcher, og tryk Fortsæt.";
pub const ENGINE_ROLLBACK_INCOMPLETE: &str = "En fil er låst, så motoren kunne ikke sættes tilbage. Luk programmer, der bruger motoren, og prøv igen.";
pub const INSTALL_CANCELLED: &str = "Afbrudt. Intet er ændret.";
pub const INSTALL_NOT_EPIC_ENGINE: &str = "Plugins kan kun installeres i motorer fra Epic.";
pub const INSTALL_NOT_INSTALLABLE: &str = "Denne opdatering kan kun installeres via Fab.";
pub const INSTALL_NOT_FOUND: &str = "Pluginnet findes ikke i dit Fab-bibliotek. Tjek for opdateringer og prøv igen.";
pub const INSTALL_FOLDER_MISMATCH: &str = "Epics nye version ligger i en anden mappe. Intet er ændret.";
pub const INSTALL_NOT_PLUGIN: &str = "Varen er ikke en plugin og kan ikke installeres til en motor.";
pub const INSTALL_FOLDER_EXISTS: &str = "Mappen til pluginnet findes allerede i motoren. Intet er ændret.";
pub const INSTALL_ALREADY_CURRENT: &str = "Den nyeste version er allerede installeret.";
pub const UNDO_NOTHING: &str = "Der er intet at fortryde.";

pub fn install_editor_running(version: &str) -> String {
    format!("Luk Unreal Editor (UE {version}) først.")
}

pub fn install_no_space(drive: &str, mb: u64) -> String {
    format!("Der mangler plads på {drive} (skal bruge {mb} MB).")
}

pub fn install_no_write(engine: &str) -> String {
    format!("EasyUE kan ikke skrive i {engine}. Prøv at give din bruger skriveadgang til mappen.")
}

pub fn install_wrong_engine(build_mm: &str, engine_mm: &str) -> String {
    format!("Epics build er til UE {build_mm}, ikke UE {engine_mm}. Intet er ændret.")
}

pub fn install_failed(e: &str) -> String {
    format!("Installationen fejlede: {e}")
}

// F5: "Tilføj til projekt"
pub const PROJECT_ADD_PROTECTED: &str = r"Projekter under G:\FAB røres ikke.";
pub const PROJECT_ADD_ALREADY: &str = "Pakken er allerede tilføjet til projektet. Intet er ændret.";
pub const PROJECT_ADD_NO_VERSION: &str = "Pakken har ingen Windows-version.";
pub const PROJECT_ADD_NOT_PACK: &str = "Kan ikke tilføjes fra EasyUE: pakken indeholder mere end Content.";
pub const PROJECT_ADD_CONFLICT: &str = "Projektet har allerede filer med samme navn. Intet er ændret.";
pub const PROJECT_ADD_NOT_OWNED: &str = "Varen er ikke i dit bibliotek endnu.";
pub const PROJECT_ADD_NO_PROJECT: &str = "Projektet findes ikke længere.";
pub const PROJECT_CREATE_EXISTS: &str = "Der findes allerede en mappe med det navn. Vælg et andet navn.";
pub const PROJECT_CREATE_BAD_NAME: &str = "Navnet kan ikke bruges som mappenavn.";
pub const PROJECT_CREATE_NOT_PROJECT: &str = "Varen er ikke et komplet projekt.";
pub const PROJECT_CREATE_NO_PARENT: &str = "Mappen findes ikke.";

pub fn project_add_editor(name: &str) -> String {
    format!("Luk Unreal Editor for {name} først.")
}
