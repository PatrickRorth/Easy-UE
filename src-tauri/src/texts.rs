//! Texts shown from Rust (errors, notifications, tray menu, tooltips), in
//! English (default) or Danish. The language comes from settings.json and is
//! set at startup and by `set_language`. UI texts live in ui/src/lib/strings.ts.

use std::sync::atomic::{AtomicBool, Ordering};

static DANISH: AtomicBool = AtomicBool::new(false);

pub fn set_danish(on: bool) {
    DANISH.store(on, Ordering::Relaxed);
}

#[cfg(test)]
thread_local! {
    /// Per-test language, so parallel tests don't see each other's switch.
    static TEST_DANISH: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

pub fn danish() -> bool {
    #[cfg(test)]
    if let Some(v) = TEST_DANISH.with(|c| c.get()) {
        return v;
    }
    DANISH.load(Ordering::Relaxed)
}

/// One text in both languages, as a function named like the old constant.
macro_rules! text {
    ($name:ident, $en:expr, $da:expr) => {
        #[allow(non_snake_case)]
        pub fn $name() -> &'static str {
            if danish() { $da } else { $en }
        }
    };
}

/// English or Danish for formatted texts.
fn pick(en: String, da: String) -> String {
    if danish() { da } else { en }
}

text!(LOGIN_NAG_TITLE, "EasyUE", "EasyUE");
text!(LOGIN_NAG_BODY, "Sign in to EasyUE again to check for updates", "Log ind igen i EasyUE for at tjekke opdateringer");
text!(NOT_LOGGED_IN, "You are not signed in to Epic.", "Du er ikke logget ind hos Epic.");
text!(SEEN_SAVE_FAILED, "Couldn't save seen.json", "Kunne ikke gemme seen.json");

text!(MENU_OPEN, "Open EasyUE", "Åbn EasyUE");
text!(MENU_CHECK, "Check now", "Tjek nu");
text!(MENU_QUIT, "Quit", "Afslut");

text!(TIP_LOGGED_OUT, "EasyUE: sign in to check", "EasyUE: log ind for at tjekke");
text!(TIP_OFFLINE, "EasyUE: can't reach Epic, trying again", "EasyUE: kan ikke nå Epic, prøver igen");
text!(TIP_FAILED, "EasyUE: last check failed", "EasyUE: sidste tjek fejlede");
text!(TIP_UP_TO_DATE, "EasyUE: everything is up to date", "EasyUE: alt er opdateret");

pub fn tip_updates(n: usize) -> String {
    match (danish(), n) {
        (false, 1) => "EasyUE: 1 update".into(),
        (false, _) => format!("EasyUE: {n} updates"),
        (true, 1) => "EasyUE: 1 opdatering".into(),
        (true, _) => format!("EasyUE: {n} opdateringer"),
    }
}

// Plugin install (F3).
text!(INSTALL_NOT_LOGGED_IN, "Sign in to Epic to install.", "Log ind hos Epic for at installere.");
text!(INSTALL_HASH_BAD, "A file from Epic was damaged. Nothing was changed. Try again.", "En fil fra Epic var beskadiget. Intet er ændret. Prøv igen.");
text!(INSTALL_NETWORK, "Download failed: Epic didn't respond. Nothing was changed.", "Download fejlede: Epic svarede ikke. Intet er ændret.");
text!(INSTALL_BAD_PATH, "Epic's file list looked wrong. Nothing was changed.", "Epics filliste så forkert ud. Intet er ændret.");
text!(INSTALL_LOCKED, "A file in the plugin is in use. Close programs that use the engine and try again.", "En fil i pluginnet er i brug. Luk programmer, der bruger motoren, og prøv igen.");
text!(INSTALL_BUSY, "Another job is already running.", "Et andet job kører allerede.");
text!(DISK_FULL, "The disk got full. The engine is as before. Free up space and click Resume.", "Disken blev fuld. Motoren er som før. Frigør plads og tryk Fortsæt.");
text!(EPIC_DOWN, "Epic isn't responding right now. Try again later.", "Epic is not responding right now. Try again later.");
text!(ENGINE_NO_MANIFEST, "The engine's Epic manifest is missing. Let Epic Games Launcher verify the engine first.", "Motorens Epic-manifest mangler. Lad Epic Games Launcher verificere motoren først.");
text!(ENGINE_ALREADY_CURRENT, "The engine is already up to date.", "Motoren er allerede opdateret.");
text!(ENGINE_UPDATE_FIRST, "Update the engine first. Parts can only be changed on Epic's newest version.", "Opdatér motoren først. Dele kan kun rettes på Epics nyeste version.");
text!(ENGINE_PARTS_SAME, "No parts were changed.", "Ingen dele er ændret.");
text!(ENGINE_CANT_DISCARD, "Files are already being replaced. Click Resume to finish.", "Filerne er allerede ved at blive udskiftet. Tryk Fortsæt for at gøre det færdigt.");
text!(ENGINE_NOTHING_TO_RESUME, "There is nothing to resume.", "Der er intet at fortsætte.");
text!(ENGINE_PLAN_STALE, "Epic has a newer version now. Start the update again.", "Epic har en nyere version nu. Start opdateringen igen.");
text!(FOLDER_NOT_EMPTY, "The folder isn't empty. Choose another one.", "Mappen er ikke tom. Vælg en anden.");
text!(FOLDER_FORBIDDEN, "EasyUE may not use that folder.", "Den mappe må EasyUE ikke bruge.");
text!(FOLDER_IN_ENGINE, "The folder is inside another engine.", "Mappen ligger i en anden motor.");
text!(FOLDER_IN_PROJECT, "The folder is inside a project folder.", "Mappen ligger i en projektmappe.");
text!(FOLDER_DRIVE_ROOT, "Choose a folder, not a whole drive.", "Vælg en mappe, ikke et helt drev.");
text!(PREREQ_MISSING, "The engine doesn't include the Windows prerequisites.", "Motoren har ikke Windows-forudsætningerne med.");
text!(DELETE_FAILED, "Couldn't delete everything. Try again.", "Kunne ikke slette alt. Prøv igen.");
text!(DELETE_NOT_ALLOWED, "That folder isn't an engine EasyUE may delete.", "Den mappe er ikke en motor, EasyUE må slette.");
text!(EPIC_RUNNING, "Close Epic Games Launcher first.", "Luk Epic Games Launcher først.");
text!(ENGINE_COMMIT_WAITING, "The new files are in place. Close Epic Games Launcher and click Resume.", "De nye filer er på plads. Luk Epic Games Launcher, og tryk Fortsæt.");
text!(ENGINE_ROLLBACK_INCOMPLETE, "A file is locked, so the engine couldn't be restored. Close programs that use the engine and try again.", "En fil er låst, så motoren kunne ikke sættes tilbage. Luk programmer, der bruger motoren, og prøv igen.");
text!(INSTALL_CANCELLED, "Cancelled. Nothing was changed.", "Afbrudt. Intet er ændret.");
text!(INSTALL_NOT_EPIC_ENGINE, "Plugins can only be installed in engines from Epic.", "Plugins kan kun installeres i motorer fra Epic.");
text!(INSTALL_NOT_INSTALLABLE, "This update can only be installed through Fab.", "Denne opdatering kan kun installeres via Fab.");
text!(INSTALL_NOT_FOUND, "The plugin isn't in your Fab library. Check for updates and try again.", "Pluginnet findes ikke i dit Fab-bibliotek. Tjek for opdateringer og prøv igen.");
text!(INSTALL_FOLDER_MISMATCH, "Epic's new version is in a different folder. Nothing was changed.", "Epics nye version ligger i en anden mappe. Intet er ændret.");
text!(INSTALL_NOT_PLUGIN, "The item isn't a plugin and can't be installed to an engine.", "Varen er ikke en plugin og kan ikke installeres til en motor.");
text!(INSTALL_FOLDER_EXISTS, "The plugin's folder already exists in the engine. Nothing was changed.", "Mappen til pluginnet findes allerede i motoren. Intet er ændret.");
text!(INSTALL_ALREADY_CURRENT, "The newest version is already installed.", "Den nyeste version er allerede installeret.");
text!(UNDO_NOTHING, "There is nothing to undo.", "Der er intet at fortryde.");

pub fn install_editor_running(version: &str) -> String {
    pick(format!("Close Unreal Editor (UE {version}) first."), format!("Luk Unreal Editor (UE {version}) først."))
}

pub fn install_no_space(drive: &str, mb: u64) -> String {
    pick(format!("Not enough space on {drive} (needs {mb} MB)."), format!("Der mangler plads på {drive} (skal bruge {mb} MB)."))
}

pub fn install_no_write(engine: &str) -> String {
    pick(
        format!("EasyUE can't write to {engine}. Try giving your user write access to the folder."),
        format!("EasyUE kan ikke skrive i {engine}. Prøv at give din bruger skriveadgang til mappen."),
    )
}

pub fn install_wrong_engine(build_mm: &str, engine_mm: &str) -> String {
    pick(
        format!("Epic's build is for UE {build_mm}, not UE {engine_mm}. Nothing was changed."),
        format!("Epics build er til UE {build_mm}, ikke UE {engine_mm}. Intet er ændret."),
    )
}

pub fn install_failed(e: &str) -> String {
    pick(format!("The installation failed: {e}"), format!("Installationen fejlede: {e}"))
}

// F5: "Add to project"
text!(PROJECT_ADD_PROTECTED, r"Projects under G:\FAB are not touched.", r"Projekter under G:\FAB røres ikke.");
text!(PROJECT_ADD_ALREADY, "The pack is already added to the project. Nothing was changed.", "Pakken er allerede tilføjet til projektet. Intet er ændret.");
text!(PROJECT_ADD_NO_VERSION, "The pack has no Windows version.", "Pakken har ingen Windows-version.");
text!(PROJECT_ADD_NOT_PACK, "Can't be added from EasyUE: the pack contains more than Content.", "Kan ikke tilføjes fra EasyUE: pakken indeholder mere end Content.");
text!(PROJECT_ADD_CONFLICT, "The project already has files with the same name. Nothing was changed.", "Projektet har allerede filer med samme navn. Intet er ændret.");
text!(PROJECT_ADD_NOT_OWNED, "The item isn't in your library yet.", "Varen er ikke i dit bibliotek endnu.");
text!(PROJECT_ADD_NO_PROJECT, "The project no longer exists.", "Projektet findes ikke længere.");
text!(PROJECT_CREATE_EXISTS, "A folder with that name already exists. Choose another name.", "Der findes allerede en mappe med det navn. Vælg et andet navn.");
text!(PROJECT_CREATE_BAD_NAME, "The name can't be used as a folder name.", "Navnet kan ikke bruges som mappenavn.");
text!(PROJECT_CREATE_NOT_PROJECT, "The item isn't a complete project.", "Varen er ikke et komplet projekt.");
text!(PROJECT_CREATE_NO_PARENT, "The folder doesn't exist.", "Mappen findes ikke.");

pub fn project_add_editor(name: &str) -> String {
    pick(format!("Close Unreal Editor for {name} first."), format!("Luk Unreal Editor for {name} først."))
}

// Misc command errors.
text!(ENGINE_NOT_INSTALLED, "Engine not installed", "Motor ikke installeret");

pub fn launch_failed(e: &str) -> String {
    pick(format!("Couldn't start Unreal: {e}"), format!("Kunne ikke starte Unreal: {e}"))
}

pub fn settings_save_failed(e: &str) -> String {
    pick(format!("Couldn't save settings: {e}"), format!("Kunne ikke gemme indstillinger: {e}"))
}

pub fn autostart_failed(e: &str) -> String {
    pick(format!("Couldn't change autostart: {e}"), format!("Kunne ikke ændre autostart: {e}"))
}

pub fn login_window_failed(e: &str) -> String {
    pick(format!("Couldn't open the sign-in window: {e}"), format!("Kunne ikke åbne login-vinduet: {e}"))
}

text!(TOKEN_SAVE_FAILED, "Couldn't save the sign-in in Windows Credential Manager", "Kunne ikke gemme login i Windows Legitimationsoplysninger");

/// Job titles shown while a job runs.
pub fn job_updating(name: &str) -> String {
    pick(format!("Updating {name}"), format!("Opdaterer {name}"))
}
pub fn job_installing(name: &str) -> String {
    pick(format!("Installing {name}"), format!("Installerer {name}"))
}
pub fn job_deleting(name: &str) -> String {
    pick(format!("Deleting {name}"), format!("Sletter {name}"))
}
pub fn job_changing_parts(name: &str) -> String {
    pick(format!("Changing parts of {name}"), format!("Retter dele i {name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_follow_the_language() {
        TEST_DANISH.with(|c| c.set(Some(false)));
        assert_eq!(EPIC_RUNNING(), "Close Epic Games Launcher first.");
        assert_eq!(tip_updates(2), "EasyUE: 2 updates");
        TEST_DANISH.with(|c| c.set(Some(true)));
        assert_eq!(EPIC_RUNNING(), "Luk Epic Games Launcher først.");
        assert_eq!(install_no_space("F:", 5), "Der mangler plads på F: (skal bruge 5 MB).");
    }
}
