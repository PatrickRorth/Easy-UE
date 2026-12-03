# EasyUE: egen Unreal Engine-launcher til Windows (design)

Dato: 2026-12-03 · Status: til godkendelse

## 1. Hvorfor

Epic Games Launcher svigter i det daglige arbejde:

- Update-knappen i "Installed Plugins" (UE 5.8.4) gør ingenting for Fab-plugins (Cesium, ScreenFade, PCGEx, NWIRO AI Pro, Steam Integration). Loggen siger `Unable to Check Eula because Item is null` og `Found 0 Mod to UPDATE`. Epics katalog (`catcache.bin`) har tom `releaseInfo` for disse varer.
- "Project files not associated" dukker op ved hver start, og "Fix Now" fejler.

Brugeren vil have en launcher, der gør tre ting nemt: **åbne et projekt**, **få besked om og installere opdateringer** (motor, plugins, nye køb) og **købe på Fab**. Den skal se flot ud, men være simpel.

## 2. Mål, ikke-mål, anti-mål

**Mål**
1. Startskærmen er projektlisten. Ét klik åbner et projekt i den rigtige motor.
2. Kører i baggrunden med ikon ved uret, tjekker for opdateringer og viser en Windows-notifikation.
3. Opdatér eller installér Fab-plugins til en valgt motor med ét klik.
4. Installér eller opdatér UE-motorer, fx 5.8.x.
5. Fab-butikken åbnes inde i launcheren, og købet sker på Fabs egen side.

**Ikke-mål**
- Køb via uofficielle API-kald. Køb sker kun på fab.com i et indlejret browservindue.
- At gemme brugerens Epic-adgangskode. Brugeren logger selv ind på Epics side, og launcheren gemmer kun det token, den får tilbage.
- Spil, Mac, Linux.
- Rettelse af filtilknytningen for `.uproject`. Det kan blive en senere fase.

**Anti-mål** (fejl, selv hvis det "virker")
- At ødelægge en motorinstallation eller Epic-launcherens tilstand, så Epic-launcheren ikke længere kan bruges som reserve.
- At fejle i stilhed, når Epic ændrer et API. Launcheren skal sige det tydeligt og pege på Epic-launcheren eller fab.com.
- At gøre noget, der kan ligne misbrug af kontoen: mange kald, scraping, automatiske køb.

## 3. Rammer

- Windows 11. Motorer ligger i `F:\UE_5.7`, `F:\UE_5.8` og `F:\UE_5.9`. Epic-launcheren ligger i `C:\Program Files\Epic Games\Launcher`.
- Rust 1.99.1, Node 22.23 og WebView2 er installeret.
- Projektmappe: `C:\Users\patri\OneDrive\Dokumenter\Projects\EasyUE` (ligger i OneDrive, se pkt. 9).
- Epics launcher-API'er er ikke offentlige. Vi følger samme vej som open source-projekterne Legendary, Heroic og Epic Asset Manager. Det er ikke godkendt af Epic og kan holde op med at virke uden varsel.
- Licens: der kopieres ingen kode fra `NeelFrostrain/UnrealLauncher` (GPL-3.0), kun idéer. `egs-api` er MIT og må bruges.

## 4. Kendte lokale datakilder (verificeret på maskinen)

| Kilde | Indhold | Bruges til |
|---|---|---|
| `C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat` (JSON) | `InstallationList[]`: `InstallLocation`, `AppName`, `AppVersion`, `NamespaceId`, `ItemId`. Motorer har `AppName` = `UE_5.8` og `NamespaceId` = `ue`. | Motorer + installerede plugins |
| `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item` (JSON) | `DisplayName`, `AppName`, `AppVersionString`, `CatalogItemId`, `CatalogNamespace`, `bIsFab`, `CompatibleApps`, `InstallLocation`, `VaultThumbnailUrl`, `MandatoryAppFolderName`, `InstallSize` | Pænt navn, billede, Fab-ID |
| `<motor>\Engine\Plugins\Marketplace\<AppName>\*.uplugin` | `FriendlyName`, `VersionName` (fx "1.4.5"), `CreatedBy`, `EngineVersion` | Plugin-version, som brugeren kender den |
| `<motor>\Engine\Build\Build.version` | `MajorVersion`, `MinorVersion`, `PatchVersion` | Præcis motorversion |
| `HKCU\Software\Epic Games\Unreal Engine\Builds` | Motorer, man selv har bygget (GUID → sti) | `EngineAssociation` = GUID |
| `%LOCALAPPDATA%\UnrealEngine\<ver>\Saved\Config\WindowsEditor\EditorSettings.ini` | `RecentlyOpenedProjectFiles=(ProjectName="…",LastOpenTime=…)` | Projektlisten |
| `<projekt>.uproject` | `EngineAssociation` (fx "5.8") | Hvilken motor åbner projektet |

**Nøgle:** plugin-mappens navn = `AppName` i `.item`/`.dat` = `MandatoryAppFolderName`, fx `ScreenFa843b6739caa7V15`. Det forbinder en lokal mappe med en Fab-vare. Mapper uden `.item`, fx `Aura`, er "lokale plugins" og har ingen opdateringer.

## 5. Tilgange (valgt: Tauri 2)

| | Tauri 2 ✅ | egui | Slint |
|---|---|---|---|
| Flot design | HTML/CSS, fuld kontrol | Svært, ligner et værktøj | Godt |
| Indlejret browser til login/køb | Ja (WebView2) | Nej, ekstern browser + kopiér kode | Nej |
| Ikon ved uret + notifikationer | Indbygget/plugins | Ekstra crates | Ekstra crates |
| Størrelse | < 10 MB | Lille | Lille |

Tauri blev valgt, fordi kun Tauri giver både flot design og login og køb inde i programmet.

## 6. Det brugeren har besluttet

- **Startskærm:** projektlisten, senest åbnede øverst.
- **Baggrund:** kører altid, ikon ved uret, Windows-notifikation om opdateringer (motor, plugin, nye køb), opdatering med ét klik.
- **Design A, "Mørk & rolig":** grafitgrå baggrund (`#16171b`), én varm accentfarve (orange `#f2a33a`), smal ikon-sidebar (Projekter · Motorer/plugins · Fab-butik · Indstillinger), projekter som liste med farvefelt, navn, dato, motor-mærke og ▶-knap. Opdateringer vises som en orange "● N opdateringer"-pille øverst til højre. Mockup ligger i `.superpowers/brainstorm/`.
- **UI-teknologi:** Tauri 2.
- **Kun til brugerens egen pc.** Privat repo. Testfiler må være kopier af rigtige filer. Ingen installer eller kodesignering i F0–F2.
- **Projektlisten** = "senest åbnet" fra alle motorers `EditorSettings.ini` **plus** projektmapper, som brugeren selv tilføjer (fx `F:\Unreal Projects`, `G:\FAB`). De scannes for `.uproject` op til et par niveauer ned. Mapperne gemmes i `%APPDATA%\EasyUE\settings.json`.

### Mine beslutninger efter bygherre-tjek (kan rettes)
- Brugerfladen er kun på dansk. Alle tekster samles i én fil (`ui/src/lib/strings.ts`), så en oversættelse kan komme senere.
- EasyUE beder aldrig om administratorrettigheder. Kan F3/F4 ikke skrive i en motormappe, viser den det i stedet for at prøve. Et hjælpeprogram med forhøjede rettigheder er ikke med.
- `engines.rs` samler motorer fra flere kilder: `LauncherInstalled.dat`, registreringsdatabasens `Builds` og senere EasyUE's egen liste. Dubletter fjernes på normaliseret sti.
- F0 finder kun plugins i motorer (`Engine\Plugins\Marketplace`). Datamodellen har en `InstallTarget` (`Engine` | `Project`), så Fab-asset packs i projekter kan komme til uden at lave typerne om.
- ▶ på et projekt, hvis motor mangler: knappen er grå med teksten "Motor 5.x ikke installeret". `.uproject` ændres aldrig.
- Om EasyUE skal opdatere Epics `LauncherInstalled.dat`/`.item`, når den installerer eller opdaterer en motor, besluttes i starten af F4. F0's læsekode påvirkes ikke.

## 7. Arkitektur (mine valg)

```
EasyUE/
├─ crates/easyue-core/     # ren Rust, ingen Tauri: scanning, modeller, senere Epic-klient
│  ├─ engines.rs           # LauncherInstalled.dat + Build.version + registry Builds
│  ├─ plugins.rs           # Marketplace-mapper ↔ .item ↔ .uplugin
│  ├─ projects.rs          # EditorSettings.ini + brugerens projektmapper + .uproject
│  ├─ settings.rs          # %APPDATA%\EasyUE\settings.json (projektmapper)
│  └─ tests/fixtures/      # kopier af rigtige .dat/.item/.uplugin/.ini
├─ src-tauri/              # Tauri-app: kommandoer, ikon ved uret, notifikationer, vinduer
└─ ui/                     # Svelte + TypeScript + Vite (design A)
```

- **Frontend:** Svelte + TS (min beslutning: lille og enkel, ingen tung runtime).
- **Backend:** tokio, serde/serde_json, `winreg` (registreringsdatabasen, ingen `reg query`-subprocess), `thiserror`.
- **Senere faser:** `reqwest`, `egs-api` (MIT, v0.14.0, sidst opdateret feb. 2026: kan være forældet, så vi forker eller vendorer ved behov), `keyring` (Windows Credential Manager til token), `tauri-plugin-notification`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`.
- `easyue-core` holdes fri af Tauri, så den kan testes med `cargo test` og genbruges i en CLI.
- **Skrivning til Epics filer:** F0–F2 er kun-læs. Fra F3 skriver EasyUE kun i plugin-/motormapper. Den ændrer ikke `.item`/`.dat`, medmindre en senere beslutning siger andet (se pkt. 9).

## 8. Faser

| Fase | Indhold | Færdig når |
|---|---|---|
| **F0 · Skelet (denne runde)** | Tauri-app med design A. Kun-læs scanning af motorer, plugins og projekter. Projektmapper kan tilføjes og fjernes i Indstillinger (det eneste, EasyUE skriver: sin egen `settings.json`). Projekter åbnes med `UnrealEditor.exe "<sti>.uproject"`. Viser motorer og deres Fab-/lokale plugins med navn og version. | `cargo test` grøn på fixtures. Appen viser UE 5.7/5.8/5.9, ~45 plugins med pæne navne og de seneste projekter fra maskinen. ▶ åbner AURATEST2 i 5.8. |
| **F1 · Login + test af Fab-API** | Epic-login i et WebView-vindue (brugeren taster selv). Token i Credential Manager. Test: hent Fab-bibliotek og asset-manifest for ScreenFade/PCGEx. Findes der en nyere version end den installerede? | Klart **ja/nej**: kan Fab-API'et levere nyere plugin-versioner, selvom kataloget er tomt? Bestemmer F3's omfang. |
| **F2 · Baggrund + notifikationer** | Ikon ved uret, start med Windows, ét kørende eksemplar. Tjek ved start + hver 6. time. Windows-notifikation og pille i appen. Sammenligning af installeret og nyeste version. Nye køb fra biblioteket vises. | Notifikation vises for en kendt forældet ting. Lukning af vinduet skjuler det til ikonet. |
| **F3 · Plugin-opdatering/-installation** | Hent chunks fra Epics CDN via manifest. Tjek SHA. Pak ud i en staging-mappe. Byt atomisk med den gamle mappe, som beholdes som backup. "Installér til motor X". | ScreenFade opdateres på 5.8, og motoren starter med pluginnet. Fortryd gendanner det gamle. |
| **F4 · Motorinstallation/-opdatering** | Samme manifestflow for `UE_5.x` (namespace `ue`). Kan genoptages. Opdatering henter kun ændrede filer ved at sammenligne manifester. Viser plads og tid. | 5.8.4 → 5.8.x opdateret uden fuld download. |
| **F5 · Fab-butik** | Fab.com i et indlejret vindue med brugerens session. Efter køb opdateres biblioteket, og "Installér til motor" tilbydes. | Et gratis Fab-produkt kan "købes" og installeres uden Epic-launcheren. |

### F1-resultat (2026-12-03, spike `spikes/fab-check`, branch `f1-spike`)

**JA:** Fab-API'et kender nyere builds, selvom Epic-launcheren siger "Found 0 Mod to UPDATE".

| Plugin (UE 5.8) | Lokal CL | Fab (bibliotek = manifest) |
|---|---|---|
| ScreenFade Plugin | 55836734 | 61091793 ⬆ |
| PCGEx | 59395599 | 61161087 ⬆ |
| NWIRO AI Pro | 59300562 | 61112540 ⬆ |
| Steam Integration & Multiplayer | 59350967 | 61012680 ⬆ |

- 40 installerede Fab-varer: 4 har en nyere version, 35 er opdaterede, 1 er ukendt (`AsyncLoa0a74ccc95d81V14` findes ikke i biblioteket under det artifact- eller item-id).
- Biblioteket har 671 varer.
- **Match-regel:** `LauncherInstalled.dat.ArtifactId` = `FabAsset.project_versions[].artifact_id`. Reserve: `ItemId` = `legacy_item_id`.
- **Versionssammenligning:** changelist = tallet efter første `-` i `AppVersion`/`build_version`.
- `fab_asset_manifest(artifact_id, asset_namespace, asset_id, "Windows")` gav `DownloadInfo` med samme build. Det betyder, at download i F3 er mulig.
- Login: `egs-api` 0.14 `auth_code(None, Some(code))` virkede med launcher-klienten. Koden blev læst fra udklipsholderen og aldrig vist.
- Cesium står ikke i `LauncherInstalled.dat`, så det er installeret ad en anden vej og undersøges separat.

## 9. Risici

1. **Epics brugsvilkår:** Uofficielle API'er bruges, ligesom i Legendary og Heroic. Epic har tolereret det i årevis, men det er ikke en garanti. Afbødning: få kald, ingen automatiske køb, tydelig "ikke tilknyttet Epic"-tekst.
2. **Fab-data mangler måske på serveren:** Den oprindelige fejl skyldes tom `releaseInfo` hos Epic. Hvis Fab-API'et bruger de samme data, kan EasyUE heller ikke opdatere de plugins. Det afklares i F1, før F3 bygges.
3. **Login-klient:** Legendary bruger Epic-launcherens egen OAuth-klient. Det er en gråzone. Koder og 2FA håndteres altid af brugeren i Epics egen side.
4. **Epic-launcheren bliver forvirret:** Hvis EasyUE opdaterer en mappe uden at ændre `.item`, ser Epic stadig den gamle version. Det accepteres i F3, og senere besluttes det, om `.item` skal opdateres.
5. **OneDrive:** Projektet ligger i OneDrive. `target/` og `node_modules/` kan give sync-støj, så de holdes uden for sync, fx ved at sætte `CARGO_TARGET_DIR` uden for OneDrive.
6. **egs-api er måske forældet:** Den er ikke opdateret siden feb. 2026. Vi kan forke den eller selv skrive auth og manifest-parser ud fra den.

## 10. Op til bygherren

- Præcis Svelte-komponentstruktur, ikoner og typografi (Segoe UI Variable) inden for design A.
- Farvefelt pr. projekt: thumbnail fra `Saved/AutoScreenshot.png`, hvis den findes, ellers en farve beregnet ud fra navnet.
- Fejlvisning: tom tilstand, manglende filer og fejl, der ikke kan læses.
- Hvordan dubletter samles, når samme projekt står i flere motorers ini-filer: nyeste `LastOpenTime` vinder.
