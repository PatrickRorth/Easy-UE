# F6 Motorer-siden og Fab-biblioteket Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Preview-mærke på motorer, ret dele i installerede motorer, plugin-kort og hele Fab-biblioteket (søg, kategori, type, handlinger, "Opret projekt") på Motorer-siden.

**Architecture:** Ren logik i `easyue-core` (tests), Epic-kald i `easyue-epic`, kommandoer i `src-tauri`, visning i `ui/src/views/Engines.svelte` + nye komponenter. Genbruger F4's motor-job (`EnginePlan`/`run_engine`/`commit`) og F5's projekt-job (`plan_add`/`commit_add`-mønstret).

**Tech Stack:** Rust (Tauri 2, egs-api 0.14), Svelte 5, TypeScript.

**Spec:** `docs/specs/2026-12-04-f6-motorer-bibliotek-design.md`

## Global Constraints

- Epics filer holdes i takt (`.item`, `LauncherInstalled.dat`); backup først; aldrig mens `EpicGamesLauncher.exe`/`EpicWebHelper.exe` kører.
- G:\FAB røres aldrig (`project_add::is_protected`).
- Ingen administratorrettigheder; tokens, cookies og signerede URL'er logges aldrig.
- Kun nye filer i projekter; intet overskrives.
- Nye kommandoer: `main.rs` `generate_handler!`, `build.rs` `AppManifest::commands`, `capabilities/default.json` `allow-<navn>` (testen `command_acl.rs` håndhæver det).
- Byg/test: `CARGO_TARGET_DIR=C:/dev-build/easyue-target`; `cargo test --workspace`; derefter altid `npx tauri build --debug` før appen startes.
- Tekster på dansk i `ui/src/lib/strings.ts` og `src-tauri/src/texts.rs`. CRLF bevares.

## Review Focus

1. Ret dele, når motoren er ældre end Epics nyeste build → klar besked "Opdatér motoren først", intet slettes.
2. Ret dele fjerner en del, hvis filer også bruges af en beholdt del → de filer bliver.
3. "Opret projekt" til en mappe der findes, eller under G:\FAB → stop før download.
4. Biblioteket med dubletter, tom type eller ingen Windows-build → én række, grå knap med forklaring.
5. Preview uden login/offline → "Preview" uden nummer, gemt nummer bruges hvis kendt.

---

### Task 1: Preview-mærke

**Files:**
- Modify: `crates/easyue-core/src/engines.rs` (eller ny `crates/easyue-core/src/preview.rs`), `crates/easyue-epic/src/engines.rs`, `src-tauri/src/commands.rs` (ny kommando), `ui/src/lib/api.ts`, `ui/src/views/Engines.svelte`
- Test: `crates/easyue-core/tests/preview.rs`

**Interfaces:**
- Produces: `pub fn is_preview_item(item: &serde_json::Value) -> bool` (sand når `categories[].path == "engines/preview"`); `pub fn preview_label(version_title: Option<&str>) -> String` ("Preview 2" ud fra fx "5.9.0 Preview 2" eller "Preview 2"; ellers "Preview"); `PreviewCache` i `%APPDATA%\EasyUE\preview-labels.json` med nøgle `"<AppName>|<AppVersionString>"`.
- `easyue_epic::engines::fetch_version_title(session, namespace, catalog_item_id, app_name) -> Result<Option<String>, EpicError>` via `session.egs.asset_info` → `release_info[].app_id == app_name` → `version_title`.
- Kommando `engine_preview(engine_path: String) -> Option<String>`: `None` = ikke preview; ellers label (cache → net hvis logget ind → "Preview").

- [ ] Step 1: Tests: `is_preview_item` sand/falsk på to JSON-eksempler; `preview_label(Some("5.9.0 Preview 2")) == "Preview 2"`, `Some("Preview 3") == "Preview 3"`, `Some("5.9.0") == "Preview"`, `None == "Preview"`; cache gem/læs rundtur.
- [ ] Step 2: Kør, se dem fejle.
- [ ] Step 3: Implementér; live-tjek hvad `version_title` faktisk indeholder for UE_5.9 (log kun titlen) og ret `preview_label` hvis formatet er et andet.
- [ ] Step 4: UI: motorkortets titel "UE 5.9.0 · Preview 2".
- [ ] Step 5: Tests grønne, commit `feat(f6): preview label on engines`.

### Task 2: Bibliotek-data og kommando

**Files:**
- Modify: `crates/easyue-core/src/fab_updates.rs` (`LibraryAsset` + `categories: Vec<String>`, `image: Option<String>`), `crates/easyue-epic/src/library.rs`, test-hjælpere
- Create: `crates/easyue-core/src/library_view.rs`
- Modify: `src-tauri/src/checker.rs` eller ny `src-tauri/src/library_cmd.rs` (kommando `list_library`)
- Test: `crates/easyue-core/tests/library_view.rs`

**Interfaces:**
- Produces: `pub enum LibKind { Plugin, AssetPack, Project, Other }` (Serialize camelCase) og `pub fn kind_of(distribution: &str) -> LibKind` (`CODE_PLUGIN`→Plugin, `ASSET_PACK`→AssetPack, `COMPLETE_PROJECT`→Project, andet→Other).
- `pub struct LibItem { asset_id, title, kind: LibKind, categories: Vec<String>, image: Option<String>, url, windows: bool, engines: Vec<String> /* "5.8" … */ }` og `pub fn library_view(lib: &[LibraryAsset]) -> Vec<LibItem>` (én pr. asset_id, sorteret efter titel).
- Billede: første `images[]` med `type_field` "thumbnail" ellers første.
- Kommando `list_library() -> Vec<LibItem>` (fra `checker::last_library`).

- [ ] Step 1: Tests: `kind_of` for de fire tilfælde; `library_view` fjerner dubletter, sætter `windows` falsk uden Windows-build, `engines` = "5.8" fra "UE_5.8".
- [ ] Step 2: Se dem fejle. Step 3: Implementér. Step 4: Grøn. Step 5: Commit `feat(f6): library view data`.

### Task 3: Plugin-kort, Fab-bibliotek og fold ind/ud

**Files:**
- Modify: `ui/src/views/Engines.svelte`, `ui/src/lib/strings.ts`, `ui/src/lib/api.ts`
- Create: `ui/src/components/FabLibrary.svelte`, `ui/src/lib/collapse.ts`

**Interfaces:**
- Consumes: `list_library` (Task 2), `InstallDialog` (assetId-tilstand), `ProjectAddDialog`, `CreateProjectDialog` (Task 4; indtil da er knappen skjult).
- `collapse.ts`: `isOpen(key: "plugins" | "library"): boolean`, `setOpen(key, open)` via `localStorage`.

- [ ] Step 1: Plugin-listen bliver kortgitter (samme stil som projektkort; billede, navn, udgiver, version, Fab/Lokal).
- [ ] Step 2: `FabLibrary.svelte`: søgefelt, kategori-vælger (kategorier fra data), type-chips (Alle, Plugins, Asset packs, Projekter, Andet), kortgitter med handlingsknap pr. type; grå knap + titel-forklaring når `!windows`.
- [ ] Step 3: Overskrifterne "Plugins" og "Fab-bibliotek" har ▸/▾ og husker tilstand.
- [ ] Step 4: `npm run check` 0 fejl; bygget app viser det (ruling: ingen JS-testløber, verificeres i appen). Commit `feat(f6): plugin cards and fab library`.

### Task 4: Opret projekt

**Files:**
- Modify: `crates/easyue-core/src/install_paths.rs` (`plan_project`), `crates/easyue-epic/src/download.rs` (Project-layout tilladt), `src-tauri/src/project_job.rs` (`create_project`), `src-tauri/src/texts.rs`
- Create: `ui/src/components/CreateProjectDialog.svelte`
- Test: `crates/easyue-core/tests/install_paths.rs`, `src-tauri/src/project_job.rs` tests

**Interfaces:**
- `pub fn plan_project(names: &[String]) -> Result<PluginLayout, PathError>`: kræver præcis én `.uproject` i roden; `rel` = sikkert navn; folder = "".
- `layout_for` giver `(Project, layout)` i stedet for `NotInstallable`. `installer.rs` og `add_to_project` afviser stadig alt andet end deres egen type.
- `pub fn project_target(parent: &Path, name: &str) -> Result<PathBuf, &'static str>`: renset mappenavn (ingen `\/:*?"<>|`, ikke tomt, ikke reserveret), må ikke findes, ikke under G:\FAB.
- Kommandoer: `create_project_targets(asset_id) -> { defaultParent, defaultName, engines: [{ version, fits, packVersion }] }` og `create_project(asset_id, parent, name, engine_version)`: job "project-create", faser download/copy; downloader til staging og kopierer til målmappen (ny mappe, intet overskrives; fejl → målmappen slettes igen).

- [ ] Step 1: Tests: `plan_project` ok med `Foo.uproject` + `Content/a.uasset`; fejl uden eller med to `.uproject`; `project_target` afviser findes/ulovligt navn/G:\FAB.
- [ ] Step 2: Se fejl. Step 3: Implementér + dialog (navn, mappe med "Vælg…", motorversion). Step 4: Grøn + `npm run check`. Step 5: Commit `feat(f6): create project from fab`.

### Task 5: Ret dele i en installeret motor

**Files:**
- Modify: `crates/easyue-core/src/engine_diff.rs` (`parts_change`), `crates/easyue-core/src/engine_swap.rs` (commit opdaterer komponenter), `src-tauri/src/engines_job.rs` (`installed_parts`, `change_engine_parts`), `ui/src/components/EngineInstallDialog.svelte` (ret-tilstand), `ui/src/views/Engines.svelte` (knap "Ret dele…")
- Test: `crates/easyue-core/tests/engine_diff.rs`, `crates/easyue-core/tests/engine_swap.rs`

**Interfaces:**
- `pub fn parts_change(entries: &[FileEntry], old: &BTreeSet<String>, new: &BTreeSet<String>, exists: impl Fn(&str) -> bool) -> Result<EngineDiff, PathError>`: `changed` = ønsket af `new` og findes ikke; `removed` = ønsket af `old`, ikke af `new`, og findes.
- `installed_parts(engine_path) -> PartsView` med `default_on` = nuværende dele, og fejl `ENGINE_UPDATE_FIRST` hvis installeret build ≠ Epics nyeste.
- `change_engine_parts(engine_path, tags)`: samme `with_job`/`EnginePlan`/`run_engine`; `install_tags` = nye; registry opdateres.
- Epic: research først hvordan `InstallComponents` hænger sammen med tags (sammenlign motorernes `.item` og deres dele). Kan koblingen bevises, opdateres `InstallComponents` i `commit`; ellers ruling: lad `InstallComponents` stå og log det i ledgeren.

- [ ] Step 1: Tests: tilføj del → kun dens manglende filer i `changed`; fjern del → kun dens filer i `removed`; fil med begge tags bliver; intet ændret → tom diff.
- [ ] Step 2: Se fejl. Step 3: Implementér + research + dialog. Step 4: Grøn. Step 5: Commit `feat(f6): change parts of installed engine`.

### Task 6: Live-test

- [ ] Preview-mærke på 5.9; bibliotek søg/filtrér; Installér til motor fra biblioteket; Tilføj til projekt; Opret projekt med et gratis komplet projekt i F:\Unreal Projects; Ret dele: tilføj og fjern en lille del (fx tvOS 3,2 GB eller visionOS 0,2 GB) på en motor, som brugeren godkender.
