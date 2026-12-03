# EasyUE F1 · Login + update check Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The user logs in to Epic inside EasyUE (their own typing, code captured automatically), stays logged in across restarts, and EasyUE shows "● N opdateringer" listing installed Fab plugins that have a newer build on Fab.

**Architecture:** A new crate `crates/easyue-epic` wraps `egs-api` (network, auth, library) and keeps `easyue-core` pure. `easyue-core::fab_updates` compares installed entries with a library snapshot. That comparison is pure and unit-tested. `src-tauri` adds an `epic-login` webview window, a token store in Windows Credential Manager (`keyring`), and commands/events. The UI gets an account section in Indstillinger and an update pill + panel in Projekter.

**Tech Stack:** egs-api =0.14.0, keyring 3 (windows-native), tokio, Tauri 2 (remote capability for one command), Svelte 5.

**Spec:** `docs/specs/2026-12-03-easyue-launcher-design.md` (sections F1, F2, "F1-resultat", risks 1–3)

## Global Constraints

- The user types credentials and 2FA on Epic's own page. EasyUE never sees the password. The authorization code is never shown, logged, put in a URL, or written to disk.
- Tokens (egs `UserData` JSON) live only in Windows Credential Manager: service `EasyUE`, user `epic-account`. Never in `settings.json`, logs or the UI.
- Login client = the one proven in the spike (egs-api default launcher client). Login URL is exactly the spike's `LOGIN_URL`.
- Read-only towards Epic's files, as in F0. No downloading or installing in F1 (that is F3).
- Few calls: the update check runs once at app start (if logged in) plus on the user's "Tjek nu". Background/6-hour checks, tray and toasts are F2, not this plan.
- Match rule (from the spike): `LauncherInstalled.dat.ArtifactId == FabAsset.project_versions[].artifact_id`, fallback `ItemId == legacy_item_id`. Only `NamespaceId == "89efe5924d3d467c839449ab6ab52e7f"`. Changelist = the integer after the first `-` in `AppVersion` / `build_version`, up to the first `+`. Platform filter `Windows` (case-insensitive).
- Danish UI text only in `ui/src/lib/strings.ts`. Design A tokens unchanged.
- Fail visibly: a login or library failure shows a toast with the reason and keeps the rest of the app working.

## Review Focus

1. **Expired or revoked refresh token at start-up:** EasyUE shows "logged out" quietly (no error toast storm) and deletes the stale credential. Tested in Task 3 (`restore` returns `LoggedOut` when login fails) + checked manually in Task 5.
2. **Fab returns 403 (`FabTimeout`) or the network is down:** the check reports one toast "Kunne ikke tjekke Fab: …", the pill is hidden, and no partial "0 opdateringer" is shown as if everything were up to date. Tested in Task 2 (`UpdateCheck::Failed` is not `Ok(vec![])`) + Task 4.
3. **The same plugin installed in two engines** (ScreenFade 5.7 and 5.8): two independent rows. Only the outdated engine's row is listed. Tested in Task 1.
4. **The user closes the login window without finishing:** no hang, state stays logged out, and a new attempt works. Checked in Task 5.
5. **Unparseable or missing build strings** on either side: the item is "ukendt" and never counts as an update. Tested in Task 1.

---

### Task 1: Pure update comparison in easyue-core

**Files:**
- Modify: `crates/easyue-core/src/engines.rs` (`LauncherEntry` gains `item_id: String`, `artifact_id: String`, both `#[serde(default)]`)
- Create: `crates/easyue-core/src/fab_updates.rs`, register in `lib.rs`
- Test: `crates/easyue-core/tests/fab_updates.rs`

**Interfaces:**
- Produces:
  - `fab_updates::FAB_NAMESPACE: &str = "89efe5924d3d467c839449ab6ab52e7f"`
  - `fab_updates::LibraryAsset { asset_id: String, namespace: String, legacy_item_id: Option<String>, title: String, url: String, versions: Vec<LibraryVersion> }`
  - `fab_updates::LibraryVersion { artifact_id: String, engine_versions: Vec<String>, builds: Vec<(String /*platform*/, String /*build_version*/)> }`
  - `fab_updates::changelist(build: &str) -> Option<u64>`
  - `model::UpdateInfo { title: String, engine_path: PathBuf, artifact_id: String, asset_id: String, namespace: String, installed_cl: u64, latest_cl: u64, latest_build: String, fab_url: String }` (camelCase serde)
  - `fab_updates::find_updates(installed: &[LauncherEntry], library: &[LibraryAsset]) -> Vec<UpdateInfo>`: only items where `latest_cl > installed_cl`, sorted by title (case-insensitive)

- [ ] **Step 1: Write failing tests:**
  - `changelist_parses`: `"5.8.0-55836734+++UE5+Dev-Marketplace-Windows"` → `Some(55836734)`; `"5.8.0-61091793"` → `Some(61091793)`; `""`, `"5.8.0"`, `"5.8.0-abc"` → `None`.
  - `newer_build_is_reported`: installed ScreenFade (`artifact_id "ScreenFa843b6739caa7V15"`, `app_version "5.8.0-55836734+++…"`, Fab namespace, location `F:\UE_5.8`), library with that artifact and Windows build `"5.8.0-61091793+++…"` → 1 update: `installed_cl 55836734`, `latest_cl 61091793`, `engine_path "F:\\UE_5.8"`.
  - `same_build_is_not_reported`: equal changelists → empty.
  - `two_engines_independent`: ScreenFade on 5.7 (artifact `…V14`, up to date) and on 5.8 (artifact `…V15`, outdated) → exactly 1 update, for `F:\UE_5.8`.
  - `legacy_item_id_fallback`: no artifact match, but `item_id == legacy_item_id`. Use the max Windows build across that asset's versions whose `engine_versions` contains the installed engine's `major.minor` (taken from the `app_version` prefix, e.g. `"5.8"`) → reported.
  - `non_windows_builds_ignored`: only a `"Mac"` build is newer → empty.
  - `unparseable_never_counts`: installed `app_version "garbage"` or library build `"x"` → empty.
  - `non_fab_namespace_ignored`: an engine entry (`namespace "ue"`) with a matching artifact → empty.
- [ ] **Step 2:** Run `cargo test -p easyue-core --test fab_updates` and expect FAIL (module missing).
- [ ] **Step 3:** Implement. The existing engine tests must still pass after the `LauncherEntry` change: update the `entry()` helper in `tests/engines.rs` with `item_id`/`artifact_id: String::new()`.
- [ ] **Step 4:** Run `cargo test -p easyue-core` and expect all PASS.
- [ ] **Step 5:** Commit `feat(core): compare installed Fab plugins with library builds`.

### Task 2: easyue-epic crate (auth + library, no Tauri)

**Files:**
- Create: `crates/easyue-epic/Cargo.toml` (egs-api =0.14.0, tokio, serde, serde_json, thiserror, easyue-core path), `src/lib.rs`, `src/auth.rs`, `src/library.rs`; add to workspace members
- Test: `crates/easyue-epic/tests/mapping.rs` (offline only)

**Interfaces:**
- Consumes: `fab_updates::{LibraryAsset, LibraryVersion, find_updates}`, `engines::read_launcher_installed`, `paths::EpicPaths`
- Produces:
  - `auth::LOGIN_URL: &str` (exact spike URL)
  - `auth::Session` wrapping `egs_api::EpicGames`
  - `Session::from_code(code: &str) -> Result<Session, EpicError>`
  - `Session::restore(saved_json: &str) -> Result<Session, EpicError>` (`set_user_details` + `login()`)
  - `Session::saved_json(&self) -> String` (serialized `UserData`)
  - `Session::display_name(&self) -> Option<String>`
  - `Session::account_id(&self) -> Option<String>`
  - `auth::extract_code(page_text: &str) -> Option<String>`: same rules as the spike (whole JSON or bare 32-hex)
  - `library::to_library_assets(items: &[egs_api::api::types::fab_library::FabAsset]) -> Vec<LibraryAsset>`
  - `library::fetch_library(session: &mut Session) -> Result<Vec<LibraryAsset>, EpicError>`: on `FabTimeout` or `None`, retry once after 2 s, then `Err`
  - `EpicError` (thiserror): `LoginFailed`, `LibraryUnavailable(String)`, `Network(String)`. Messages are Danish, short, and contain no tokens.
  - `pub enum UpdateCheck { Ok(Vec<UpdateInfo>), Failed(String) }` and `pub async fn check_updates(session: &mut Session, paths: &EpicPaths) -> UpdateCheck`

- [ ] **Step 1: Write failing tests** (offline):
  - `extract_code_from_json_and_bare`: the JSON page shape from Epic (`{"warning":…,"authorizationCode":"<32hex>",…}`, use a fake code `"0123456789abcdef0123456789abcdef"`) → `Some(code)`; the bare code → `Some`; `"hello"` → `None`; JSON with `"authorizationCode":null` → `None`.
  - `maps_fab_asset_fields`: build an `egs_api` `FabAsset` via `serde_json::from_value` from a small JSON fixture (`assetId`, `assetNamespace`, `legacyItemId`, `title`, `url`, `projectVersions[{artifactId, engineVersions, targetPlatforms, buildVersions[{buildVersion, platform}]}]`, plus the other required fields with empty values) → `LibraryAsset` with the same values. Record the fixture in `tests/fixtures/fab_asset.json`.
- [ ] **Step 2:** Run `cargo test -p easyue-epic` and expect FAIL.
- [ ] **Step 3:** Implement. No `println!`/`log` of codes or tokens anywhere in this crate.
- [ ] **Step 4:** Run `cargo test -p easyue-epic` and expect PASS. Run `cargo build -p easyue-epic` with no warnings.
- [ ] **Step 5:** Commit `feat(epic): auth session and Fab library mapping on egs-api`.

### Task 3: Token store + auth commands in src-tauri

**Files:**
- Modify: `src-tauri/Cargo.toml` (keyring 3 with `windows-native`, easyue-epic, tokio sync), `src-tauri/src/main.rs`
- Create: `src-tauri/src/token_store.rs`, `src-tauri/src/auth.rs`
- Create: `src-tauri/capabilities/epic-login.json`
- Test: unit tests inside `token_store.rs` behind `#[cfg(test)]` using service name `EasyUE-test`

**Interfaces:**
- Consumes: `easyue_epic::auth::{Session, LOGIN_URL, extract_code}`
- Produces:
  - `token_store::{save(json: &str) -> Result<(), String>, load() -> Option<String>, clear()}`: service `EasyUE`, user `epic-account`
  - Managed state `AuthState(tokio::sync::Mutex<Option<Session>>)`
  - Commands:
    - `auth_status() -> AuthStatus { logged_in: bool, display_name: Option<String> }`
    - `start_login()`: opens the window
    - `logout()`: clears the store and the state, emits `auth-changed`
    - `auth_capture(code: String)`: allowed ONLY from window `epic-login` via the remote capability
  - Event `auth-changed` with payload `AuthStatus`
  - On app start: `restore` from the store in the background. On failure, `token_store::clear()` and stay logged out (no toast).

Login window (decided):
- `WebviewWindowBuilder::new(app, "epic-login", WebviewUrl::External(LOGIN_URL))`, title "Log ind hos Epic", 520×720.
- It gets an `initialization_script` that, when `location.hostname === "www.epicgames.com" && location.pathname === "/id/api/redirect"`, reads `document.body.innerText`, extracts `authorizationCode`, and calls `window.__TAURI_INTERNALS__.invoke("auth_capture", { code })`.
- `capabilities/epic-login.json`: `"windows": ["epic-login"]`, `"remote": { "urls": ["https://www.epicgames.com/id/api/redirect*"] }`, permissions: only `allow-auth-capture` (define it in `src-tauri/permissions/auth.toml` as `commands.allow = ["auth_capture"]`). The main window does NOT get `auth_capture`.
- `auth_capture` runs `Session::from_code`, saves `saved_json()` to the store, puts the session in state, closes `epic-login`, emits `auth-changed`, then triggers an update check (Task 4).
- The script must not log the code or put it in a URL.
- Fallback if the remote IPC does not fire (record as a ruling): the window shows a small EasyUE page "Kopiér hele siden (Ctrl+A, Ctrl+C) og klik Fortsæt", and Rust reads the clipboard with `arboard`, uses `extract_code`, then clears the clipboard (proven in the spike).

- [ ] **Step 1: Write failing tests** in `token_store.rs`: `roundtrip_and_clear` with the test service: save → load returns the same string → clear → load is `None`.
- [ ] **Step 2:** Run `cargo test -p easyue token_store` and expect FAIL.
- [ ] **Step 3:** Implement the token store, then the auth module, window, capability and permission.
- [ ] **Step 4:** Run `cargo test -p easyue` and expect PASS. Run `cargo build -p easyue` with no warnings.
- [ ] **Step 5:** Commit `feat(app): Epic login window, credential-manager token store`.

### Task 4: Update check command + UI (account section, pill, panel) + CSP

**Files:**
- Create: `src-tauri/src/updates.rs` (command `check_updates() -> Result<Vec<UpdateInfo>, String>`, cached last result in state, event `updates-changed`)
- Modify: `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json` (CSP: `default-src 'self'; img-src 'self' asset: http://asset.localhost https://media.fab.com https:; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`), add `tauri-plugin-opener` (open the Fab URL in the default browser) with `opener:allow-open-url` for the main window
- Modify: `ui/src/lib/api.ts` (types `AuthStatus`, `UpdateInfo`, wrappers `authStatus`, `startLogin`, `logout`, `checkUpdates`, `onAuthChanged`, `onUpdatesChanged`, `openUrl`), `ui/src/lib/strings.ts`
- Create: `ui/src/components/UpdatePill.svelte`, `ui/src/components/UpdatesPanel.svelte`
- Modify: `ui/src/views/Projects.svelte` (pill in the header, left of the search field), `ui/src/views/Settings.svelte` (an "Epic-konto" section above Projektmapper)

**Interfaces:**
- Consumes: `easyue_epic::check_updates`, `AuthState`
- Produces: the `check_updates` command, the `updates-changed` event (payload `Vec<UpdateInfo>`), the UI components

Behaviour:
- **Pill:** hidden when logged out, while checking ("Tjekker…" in muted style), and on failure. Shows `● {n} opdateringer` in the accent style when n > 0, and nothing when n = 0. Click toggles the panel.
- **Panel** (dropdown under the pill, 380px wide): one row per `UpdateInfo` with title, engine (from `engine_path` folder name, e.g. "UE_5.8"), "CL {installed} → {latest}", and a button "Åbn på Fab" (`openUrl(fab_url)`). Footer: "Opdatering med ét klik kommer i F3" + "Tjek nu".
- **Indstillinger → Epic-konto:** logged out: "Log ind med Epic" (accent button) + one muted line "Du logger ind på Epics egen side. EasyUE ser aldrig din adgangskode." Logged in: "Logget ind som {display_name}" + "Log ud" (ghost button).
- **Failure:** one toast `Kunne ikke tjekke Fab: {msg}`. The pill stays hidden.
- **Strings:** all new text goes in `strings.ts`.

- [ ] **Step 1:** Implement the command and wire the CSP. Run `npx svelte-check --tsconfig ./tsconfig.json` and expect 0 errors. Run `cargo build -p easyue` and expect no warnings.
- [ ] **Step 2:** Run `cargo test --workspace` and expect all PASS.
- [ ] **Step 3:** Commit `feat: update check with pill, panel and Epic account settings`.

### Task 5: Verification with the real account (user logs in)

- [ ] **Step 1:** Run `npx tauri build --debug` and start the exe. Expect: logged out, no pill, no error.
- [ ] **Step 2:** The user clicks Indstillinger → "Log ind med Epic", logs in, and the window closes by itself. Expect "Logget ind som …". Within ~10 s the Projekter pill shows `● 4 opdateringer`: ScreenFade, PCGEx, NWIRO AI Pro and Steam Integration on UE_5.8, matching the spike table.
- [ ] **Step 3:** Restart the exe. Expect it to still be logged in and the pill to reappear without a login window.
- [ ] **Step 4:** Open the login window and close it without logging in. Expect no hang and an unchanged state. "Log ud" leads to logged out and the credential being gone: check that `cmdkey /list` shows no `EasyUE` entry.
- [ ] **Step 5:** Check that the Epic files' `LastWriteTime` is unchanged, as in F0. Grep the repo and the log for the test code string and for `refresh_token`: expect no hits outside egs-api.
- [ ] **Step 6:** Commit any fixes and tag `f1`.
