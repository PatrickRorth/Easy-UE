# EasyUE F4: install, update and delete engines, kept in sync with Epic Launcher (design)

Date: 2026-12-03 · Status: for approval · Builds on the main spec (`2026-12-03-easyue-launcher-design.md`, pkt. 8 F4) and the F3 design (`2026-12-03-f3-plugins-design.md`).

## 1. Why

The user wants EasyUE to handle their Unreal engines on its own: install new ones, update the ones they have, and delete the ones they no longer use.

The user's main rule (2026-12-03): *"Det vi laver i EasyUE, skal også ske i den normale, så hvis jeg en dag ønsker at bruge den almindelige, så er alt stadig opdateret og alt det andet halløj."*

- Everything EasyUE installs, updates or deletes must also be registered in Epic Launcher's own files.
- The rule covers engines **and plugins**, so it changes F3, which until now wrote only to EasyUE's own list.

**Success:**
- An engine update (e.g. 5.8.4 → 5.8.x) is installed without a full download.
- Epic Launcher then shows the same version as EasyUE, and asks for no update or "verify".

## 2. Goals, non-goals, anti-goals

**Goals**
1. **Update engine:** fetch only changed files, the way Epic itself does (approach A, pkt. 3). Can be resumed after an interruption.
2. **Install new engine:** any `UE_x.y` Epic offers that is not installed (e.g. 5.6 or a future 5.10).
   - The user picks a folder and the optional parts (pkt. 5.3).
   - Disk space and estimated time are shown first.
3. **Delete engine:** confirmed with the size. Epic's records are removed too. Projects are never touched.
4. **Epic in sync:**
   - After each engine or plugin action, `LauncherInstalled.dat`, the `.item` file and the `.egstore` manifest match what is on disk.
   - The plugins F3 already updated (Steam Integration, PCGEx) are brought into sync once.
5. **Progress:** phase, GB, and estimated time left. Cancel and resume.

**Non-goals**
- Reusing chunks from local files (Epic does this to download even less). Changed files are downloaded in full.
- "Verify/repair" of a whole engine.
- Changing the parts of an existing engine (e.g. adding Android later).
- Source builds (registry engines), plugins in projects, other platforms than Windows.
- Undo after a successful engine update (the old files are deleted to free space).
- Running Epic Launcher itself or using its API.

**Anti-goals**
- **A broken engine:**
  - An interrupted update must never leave a mix of old and new files without a way back.
  - The journal must either finish the update or roll it back.
- **A confused Epic Launcher:** it must never want to download the whole engine again, or show a different version than the files have.
- **Data loss:** a delete must never touch projects, G:\FAB, or anything outside the engine folder and Epic's records for that engine.
- **A full disk:** do not start if there is too little space, and stop cleanly if the disk fills up during a job.
- **Silent failures:** every failure is shown with its cause.

## 3. Approaches considered

| | Approach | Advantage | Disadvantage |
|---|---|---|---|
| **A (chosen)** | Download changed files to `.egstore\bps`, check them, then swap them in one at a time. Old files are kept until everything is done | Same as Epic, so Epic Launcher can finish a half update. Needs little extra space. Can be resumed | More steps than a folder swap. Needs a journal |
| B | Build a complete new copy beside the old one and swap the folder | Old engine untouched until the end | Plugins must be moved along. Not Epic's layout, so Epic Launcher can get confused |

The user chose A after asking how Epic does it. Epic (BuildPatchServices):
1. Puts the new manifest in `.egstore\Pending\`.
2. Builds changed files in `.egstore\bps`.
3. Moves them into place.
4. Then updates `.item` and `LauncherInstalled.dat`.

A interrupted run is marked `bIsIncompleteInstall`. A does the same, and also keeps the replaced files until the job is done.

## 4. Facts (recon and spike, 2026-12-03, `spikes/engine-manifest`, branch `f4-engines`)

**Epic's records for UE 5.8:**
- **`C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat`:**
  - JSON, tab-indented, CRLF line endings.
  - The entry holds `InstallLocation`, `NamespaceId: "ue"`, `ItemId`, `ArtifactId: "UE_5.8"`, `AppVersion: "5.8.4-58902052+++UE5+Release-5.8-Windows"` and `AppName`.
- **`C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\CA2AEA8F2FE571A7FF17B995E740E32A.item`:**
  - The name is the `InstallationGuid`.
  - Main fields: `AppVersionString`, `CompleteVersion`, `CompleteManifestPath`, `PendingManifestPath` (`.egstore\Pending\<guid>.manifest`), `StagingLocation` (`.egstore/bps`), `bIsIncompleteInstall`, `InstallSize: 95630264680`, `InstallComponents` (6 GUIDs) and `InstallTags: []`.
  - Also `BaseURLs` (3 CDNs, `/Builds/UE5/Releases/CloudDir`), `ManifestHash: ""` and `LaunchExecutable`.
- **`F:\UE_5.8\.egstore\<guid>.manifest`:** Epic's binary manifest (36 MB, 355,818 files, 140.7 GB in total of which 43.1 GB compressed).
- **Plugin `.item` files:**
  - `ManifestHash` = SHA1 of `<engine>\.egstore\<guid>.manifest`. Checked on ScreenFade: `dea3efb2…` matches.
  - Plugins have `HostInstallationGuid` = the engine's guid, `MainGameAppName: "UE_5.8"`, and `MandatoryAppFolderName` = the folder.

**Optional parts (install tags):**
- egs-api parses them but throws them away, so EasyUE needs its own reader.
- A file without a tag is always installed. A file with tags is installed when at least one of its tags is chosen.
- UE 5.8 on disk:

| Tag | Size | On disk |
|---|---|---|
| (none, always) | 30.0 GB | yes |
| editor_symbols | 53.6 GB (+4.1 GB with Linux) | yes |
| engine_source | 0.6 GB | yes |
| metahuman_content | 6.2 GB | yes |
| templates | 1.1 GB | yes |
| platform_Android | 10.1 GB | no |
| platform_IOS | 8.1 GB | no |
| platform_Linux | 15.7 GB | no |
| platform_TVOS | 3.6 GB | no |
| platform_VOS | 0.1 GB | no |
| platform_WinARM64 | 7.5 GB | no |

- The chosen tags can therefore be read from the local manifest plus the disk. The GUIDs in `InstallComponents` are not needed for that.

**Plugins and other facts:**
- **F3 plugins out of sync:** Epic's `.dat` still says 59395599 for PCGEx and 59350967 for Steam, while the disk has 61161087 and 61012680. ScreenFade matches (its update was undone).
- **Prerequisites:** `Engine\Extras\Redist\en-us\` holds `vc_redist.x64.exe` and `GameInputRedist.msi`.
- **Not verified (blocked by Epic):** Epic's `launcher-service` returned 500/502 all evening.
  - Whether the manifest Epic serves today is byte-identical to the `.egstore` copy could not be checked.
  - Plan task 1 reruns the spike.

## 5. How it works

### 5.1 Writing to Epic's files (shared by engines and plugins)
- **Epic Launcher must be closed.** If `EpicGamesLauncher.exe` (or `EpicWebHelper.exe`) runs, EasyUE shows "Luk Epic Games Launcher først." and does nothing.
- **Backup first:** before the first write in a job, `LauncherInstalled.dat` and every `.item` that will change are copied to `%APPDATA%\EasyUE\epic-backup\<time>\`. The last 10 are kept.
- **`LauncherInstalled.dat`** is read as JSON with unknown fields kept, changed only in the entry concerned, and written back tab-indented with CRLF (Epic's format), via a temp file and rename.
- **`.item`:** existing files are changed field by field, with unknown fields kept. New ones are built from a template:
  - For an engine: copied from the user's newest engine `.item` with new values.
  - For a plugin: copied from an existing plugin `.item` in the same engine.
  - Write: temp file and rename.
- **`.egstore` manifest:** the raw manifest bytes as Epic serves them. The `.item` `ManifestHash` is set to their SHA1 for plugins and left empty for engines (as Epic does).

### 5.2 Plugins (change to F3)
- **Keep the raw manifest bytes:** `download::prepare` fetches the manifest bytes itself (the signed `manifest_url`) and parses them with `DownloadManifest::parse`, so the bytes can be kept. This replaces `fab_download_manifest`.
- **After a successful `commit_install`:**
  1. Write `<engine>\.egstore\<guid>.manifest`. The guid is the existing plugin `.item`'s `InstallationGuid`, or a new uppercase hex GUID for a new install.
  2. Update or create the `.item`: `AppVersionString`, `ManifestHash`, `InstallSize`, `HostInstallationGuid` and `MainGame*` from the engine's `.item`.
  3. Update or add the `.dat` entry (`AppVersion`).
- **Undo:**
  - The previous `.manifest`, `.item` and `.dat` entry are saved in `<engine>\.easyue\backup\<folder>\epic\` during the swap.
  - Undo puts them back. Undo of a fresh install removes them.
- **One-time sync:** at startup (or via a button in Settings), every entry in `installed.json` whose Epic version differs is brought into sync. This needs a manifest download, i.e. login, and Epic Launcher must be closed.
- **Crash between the swap and the Epic writes:** before the swap, what will be written (raw manifest + version) is saved in `<engine>\.easyue\epic-pending\<folder>\`. The next start writes it to Epic without the network. This replaces a new journal phase.

### 5.3 Optional parts (install tags)
- **Own reader:** a minimal binary-manifest reader in `easyue-core` returns `filename → tags` (header, zlib, skip meta and chunk list, file list). It is tested on a fixture built from a real manifest.
- **Chosen parts of an existing engine:** a tag counts as chosen when at least 50% of the files that carry only that tag are on disk (pkt. 6.1.9). This is read once per engine and stored in EasyUE's list.
- **Update:** keeps the same set of tags.
- **Install:** checkboxes with Danish labels and sizes. Defaults are the same as the user's newest engine.

| Tag | Danish label |
|---|---|
| templates | Skabeloner og startindhold |
| engine_source | Motorens kildekode |
| editor_symbols | Debug-symboler (stor) |
| metahuman_content | MetaHuman |
| platform_Android | Android |
| platform_IOS | iOS |
| platform_Linux | Linux |
| platform_TVOS | tvOS |
| platform_VOS | visionOS |
| platform_WinARM64 | Windows ARM64 |

  Unknown tags are shown with their raw name.

### 5.4 Update engine (approach A)
1. **Pre-check:**
   - Epic engine.
   - Unreal Editor closed for that engine (F3's process check).
   - Epic Launcher closed.
   - Logged in.
   - Free space ≥ (size of the files to download + the files they replace) × 1.1.
2. **Fetch manifest:** `try_list_assets`, then `try_asset_manifest` (Windows, Live, ue, item id, app), then the raw bytes. These are kept in `.easyue\` until the swap. Pending and `bIsIncompleteInstall` follow pkt. 6.1.6.
3. **Diff (old manifest from `.egstore`):**
   - **Changed:** the file is in the new manifest, matches the chosen tags, and has a different SHA1 than in the old one (or is missing on disk).
   - **Removed:** the file is in the old manifest and matches the tags, but is not in the new one.
4. **Download:**
   - Each changed file is built in `.egstore\bps\<path>` via F3's streaming download (SHA1 on the fly, at most 4 chunks at a time, CDN fallback).
   - **Resume:** a file already in `bps` with the correct SHA1 is skipped.
5. **Swap** (journal `.easyue\engine-journal.json`, phase `moving`):
   - For each file: the old file goes to `.easyue\engine-backup\<path>`, then the new one from `bps` into place.
   - Removed files go to `engine-backup`.
   - **On error:** roll back from `engine-backup` and keep `bps`, so a later attempt can resume.
6. **Commit** (phase `committed`):
   1. Pending manifest → `<guid>.manifest`.
   2. Update the `.item` (`AppVersionString`, `CompleteVersion`, `InstallSize`, `bIsIncompleteInstall: false`).
   3. Update `.dat` (`AppVersion`).
   4. Delete `engine-backup` and `bps`.
7. **Crash recovery at startup:**
   - `moving`: roll back (old files from `engine-backup`).
   - `committed`: finish steps 6.1–6.4.
   - In both cases `bps` stays, so the update can resume.

Plugins in `Engine\Plugins\Marketplace` are not in the engine manifest and are not touched.

### 5.5 Install new engine
- **Which:**
  - The F2 `NewEngine` list, plus every `UE_x.y` in the assets list that is not installed and has a `+Release-` build.
  - The Updates panel's "Ny motor" row gets **Installér…**.
  - The Engines view gets **Installér motor…**.
- **Folder:**
  - Default `<drive of newest engine>\UE_x.y`.
  - The folder must be empty or not exist.
  - Never under G:\FAB, in a project folder or in another engine.
- **Dialog:** parts (pkt. 5.3), total size, free space, and estimated time (from the measured speed, otherwise "ca. X min ved 50 Mbit/s").
- **Flow:** the same as 5.4 with an empty "old manifest".
  - Download goes to `<folder>\.egstore\bps`, then is moved into place.
  - Then the `.egstore` manifest, a new `.item` (new GUID, template from the newest engine, `InstallTags` = the chosen tags, `InstallComponents: []`) and a `.dat` entry are written.
- **Prerequisites:** afterwards the card shows **Installér Windows-forudsætninger**, which runs `Engine\Extras\Redist\en-us\vc_redist.x64.exe /install /passive /norestart`. Windows itself asks for permission (UAC). EasyUE never asks for admin rights.
- **Resume:** a half install is shown in the Engines view as "Ufærdig installation" with **Fortsæt** and **Slet**.

### 5.6 Delete engine
- **Only Epic engines.** The editor must be closed for the engine, and Epic Launcher must be closed.
- **Confirmation dialog:** "Slet UE 5.8? 95,6 GB slettes permanent fra F:\UE_5.8. Plugins i motoren slettes også. Dine projekter røres ikke." with the buttons **Slet** and **Annullér**.
- **Steps:**
  1. Delete the folder with progress.
  2. When it is completely gone:
     - remove the engine's `.item` and every `.item` with `HostInstallationGuid` = the engine's guid;
     - remove the `.dat` entries with `InstallLocation` = the engine;
     - remove the `installed.json` entries for the engine.
- **Error midway:** "Kunne ikke slette alt. Prøv igen." Epic's records stay until the folder is gone, and a new attempt continues.

### 5.7 Interface
- **Engines view, per engine:** **Opdatér** (when an update exists), **Slet…**, and the selected parts as small badges.
- **Top:** **Installér motor…**.
- **Progress card:** the job (e.g. "Opdaterer UE 5.8"), phase (Henter / Udskifter filer / Afslutter), "12,4 af 43,1 GB · ca. 18 min tilbage", **Afbryd**. Cancel during download keeps `bps` (resume later). Cancel is not offered during the swap.
- **Updates panel:** the engine rows get **Opdatér**, the new-engine rows **Installér…**, and the text "Installation kommer i F4" is removed.
- **One job at a time** across plugins and engines (shared with F3's `InstallState`).

### 5.8 Error texts (Danish)

| Situation | Text |
|---|---|
| Epic Launcher running | "Luk Epic Games Launcher først." |
| Editor running | "Luk Unreal Editor (UE 5.8) først." (F3) |
| Too little space | "Der mangler plads på F: (skal bruge 48 GB)." |
| Disk full during job | "Disken blev fuld. Motoren er som før. Frigør plads og tryk Fortsæt." |
| Epic does not answer | "Epic svarer ikke lige nu. Prøv igen senere." |
| Folder not empty | "Mappen er ikke tom. Vælg en anden." |
| Delete failed | "Kunne ikke slette alt. Prøv igen." |

## 6. Architecture (my choices)
- **`easyue-core`:**
  - `manifest_tags.rs`: tag reader.
  - `engine_diff.rs`: diff by tags and SHA1.
  - `engine_swap.rs`: swap, rollback and recovery with journal.
  - `epic_records.rs`: read and write `.dat` and `.item` with unknown fields kept, backup, templates.
  - All pure and testable with `tempfile`.
- **`easyue-epic`:**
  - `engine_download.rs`: asset manifest, raw bytes, files to `bps` via F3's streaming download (shared code).
  - `download.rs`: changed to keep the raw manifest bytes.
- **`src-tauri`:**
  - `engines_job.rs`: commands `update_engine`, `install_engine`, `delete_engine`, `resume_engine`, `list_installable_engines`, `engine_parts`, `run_prereqs`, `sync_epic_plugins`.
  - Shares `InstallState` and the `install-state` event with F3.
  - `procs.rs` gets `epic_launcher_running()` and `free_bytes` is reused.

### 6.1 My calls (can be changed)
1. A file is "changed" by SHA1 between the old and new manifest, or when it is missing on disk. Local files are not hashed in full: too slow for 140 GB.
2. Engine backup (`engine-backup`) is deleted right after commit, so there is no undo after a successful update. This saves 5–20 GB.
3. Epic Launcher must be closed for every action that writes to Epic's files. It rewrites the files itself while running.
4. A `.item` for a new engine gets `InstallComponents: []` and `InstallTags` = the chosen tags. The GUID→part mapping is unknown, and Epic reads the tags from the manifest.
5. Prerequisites run only when the user clicks.
6. **Epic marks during update:**
   - The Pending manifest and `bIsIncompleteInstall: true` are written only when the swap starts (step 5), not before the download. While EasyUE is still downloading, Epic sees an untouched engine.
   - On rollback (error, cancel or crash recovery in `moving`), `bIsIncompleteInstall` is set back to `false` and the Pending manifest is deleted. Epic then sees the old version, complete.
   - `bps` keeps only EasyUE's own files, so a resume works. It is deleted after commit.
7. **`InstallComponents` for a new engine:** if the chosen parts are the same as the template engine's, its GUIDs are copied. If they differ, the list is left empty.
   - Plan task 1 checks on the first real install that Epic Launcher does not want to download more.
   - If it does, install is limited to the template engine's parts and components are always copied.
8. **If plan task 1 shows that the manifest from Epic is not byte-identical, or is JSON:** the diff still works, because it uses the parsed file list (SHA1 per file), not the raw bytes. The `.egstore` copy is written as the bytes Epic serves, since that is what Epic writes too. The tag reader learns JSON (`InstallTags` per file) only if the spike shows JSON.
9. **Tags on update:**
   - A file is downloaded if it has no tags, or one of its tags is already chosen.
   - Tags that are new in the build are off by default, and the update card says "Ny valgfri del: X (Y GB), ikke installeret".
   - A tag counts as chosen at ≥ 50% of its files on disk (instead of 95%), so a partly present part is kept up to date.
10. **One-time plugin sync, when it can't run** (not logged in, or Epic open): it is skipped silently and tried again at the next start or check. Settings shows "Venter på synkronisering med Epic (luk Epic Games Launcher)". It never blocks startup.

## 7. Left to the builder
- The exact layout of the progress card and dialogs within design A.
- How often progress events are sent (as in F3: at most 4 per second).
- Rounding in the time estimate.
- The order of files in the swap (suggestion: sorted, `Build.version` last).

## 8. Test bed (user's decision, 2026-12-03)
- **Install and delete** are tested live on a throwaway **UE 5.6** with only the base parts (about 30 GB). The user said "Ja, test med 5.6".
- After the install, the user opens Epic Launcher by hand and checks that 5.6 shows as installed and wants no download or verify. EasyUE then deletes 5.6 again, which tests delete.
- **Update** is covered by automatic tests: fixture manifests and a fake CDN in a temp folder. It is tested live on `F:\UE_5.8` the first time Epic releases a new 5.8 build.
- **The plugin Epic sync** (Steam, PCGEx) is tested live on 5.8. The user then opens Epic Launcher and checks the versions.
