# EasyUE F3: plugin-opdatering og -installation (design)

Dato: 2026-12-03 · Status: til godkendelse · Bygger på `docs/specs/2026-12-03-easyue-launcher-design.md` (hovedspec, pkt. 6–9) og F2-designet.

## 1. Hvorfor

Epic-launcheren siger "Found 0 Mod to UPDATE", selvom Fab har nyere plugin-builds. F1 beviste, at det er sandt for 4 af 40 plugins, og F2 giver besked om dem. Brugeren kan stadig ikke få dem installeret. F3 lader EasyUE selv hente og installere en Fab-plugin i en motor, sikkert og med fortryd.

**Succes (hovedspec pkt. 8):** ScreenFade opdateres på 5.8, og motoren starter med pluginnet. Fortryd gendanner det gamle.

## 2. Mål, ikke-mål, anti-mål

**Mål**
1. **Opdatér:** en plugin med en nyere Fab-build kan opdateres med ét klik fra opdateringspanelet.
2. **Installér til motor X:** en Fab-plugin fra biblioteket, som har en Windows-build til motorens version, kan installeres i en installeret motor.
3. **Fortryd:** den seneste opdatering eller installation af en plugin kan rulles tilbage.
4. **EasyUE's egen liste (løsning A, brugerens valg):** EasyUE husker selv, hvilke plugin-builds den har installeret. Opdateringstjekket bruger listen oven på `LauncherInstalled.dat`, så en opdateret plugin ikke bliver ved med at stå som forældet.
5. **Fremdrift:** brugeren ser, hvor langt en download er, og kan afbryde den.

**Ikke-mål**
- Motorinstallation og -opdatering (F4).
- Plugins i projekter (`InstallTarget::Project`), asset packs og ikke-Fab-plugins som Cesium.
- Delta-download, hvor kun ændrede filer hentes (løsning B). Kan lægges oven på senere.
- Ændring af Epics `LauncherInstalled.dat` eller `.item`-filer. Epic-launcheren ser stadig den gamle version (hovedspec risiko 4, accepteret).
- Afinstallation af plugins uden fortryd.
- Administratorrettigheder (hovedspec pkt. 6).

**Anti-mål**
- **En halv plugin:** en afbrudt eller fejlet installation må aldrig efterlade en plugin-mappe med blandede eller manglende filer.
- **Skrivning uden for målet:** EasyUE må aldrig skrive uden for `<motor>\Engine\Plugins\Marketplace\<plugin-mappe>` og sin egen arbejdsmappe (pkt. 5.3). Aldrig i projektmapper og **aldrig i G:\FAB**.
- **Ukontrollerede filer:** en fil, der ikke matcher manifestets SHA1, må aldrig lande i motoren.
- **Dobbelte plugins:** UE må aldrig se to kopier af samme plugin (fx en backup under `Engine\Plugins`).
- **Stille fejl:** en fejl vises altid med årsag. Den må aldrig ligne "opdateret".

## 3. Løsninger, der blev overvejet

| | Løsning | Fordel | Ulempe |
|---|---|---|---|
| **A (valgt)** | Hent hele den nye build til en midlertidig mappe, tjek alle filer, byt mappen ud og behold den gamle som backup | Simpel og sikker. Fejler noget, er den gamle version urørt | Henter hele pluginnet hver gang (ScreenFade: 23 MB) |
| B | Som A, men uændrede filer kopieres lokalt, og kun ændrede chunks hentes | Mindre download ved store plugins | Mere kode, flere fejlmuligheder, lokalt ændrede filer skal fanges |
| C | EasyUE åbner kun Epic-launcheren eller Fab-siden | Næsten ingen ny kode | Løser ikke problemet: Epic-launcheren finder ikke opdateringen |

Brugeren valgte A, efter at A, B og C blev forklaret enkelt. B kan bygges oven på A senere uden at ændre byttet.

## 4. Fakta fra spiken (2026-12-03, `spikes/fab-download`, branch `f3-plugins`)

- `fab_asset_manifest(artifact_id, namespace, asset_id, Some("Windows"))` gav 1 `DownloadInfo` med build `5.8.0-61091793+++UE5+Dev-Marketplace-Windows` og 3 CDN-adresser (cloudfront, akamai, fastly).
- `fab_download_manifest(info, base_url)` hentede og parsede manifestet (v21) fra den første adresse.
- ScreenFade 2.0.0: 62 filer, 109 chunks, 23,7 MB download, 113,8 MB udpakket. **Alle 62 SHA1 matchede.**
- Chunks hentes med almindelig `reqwest` uden login-header. Kun manifest-kaldet kræver session.
- Filstierne i manifestet er relative til motorroden: `Engine/Plugins/Marketplace/ScreenFa843b6739caa7V15/...`. Mappenavnet er lig artifact-id'et og den installerede mappe.
- Den nye build har 5 nye filer og 10 ændrede, men ingen fjernede. Manifestet indeholder også `Intermediate/`-filer.
- `LauncherEntry.install_location` er motorroden (`F:\UE_5.8`), ikke plugin-mappen.
- Spiken holdt alle chunks i hukommelsen (ca. 114 MB). Det duer ikke til store plugins (pkt. 5.4).

## 5. Sådan virker det

### 5.1 Hvor knapperne er

- **Opdateringspanelet, sektion Plugins:** hver række får knappen **Opdatér**. Mens jobbet kører, viser rækken en fremdriftslinje ("Henter 12/23 MB") og **Afbryd**. Efter succes viser den "Opdateret til <version>" og **Fortryd**.
- **Motorens plugin-liste:** en plugin, som EasyUE har opdateret eller installeret, og som har en backup, får **Fortryd**. Øverst i listen står knappen **Installér plugin…**.
- **Installér plugin…** åbner en liste over Fab-biblioteket med søgefelt. Den viser kun varer, der har en Windows-build til motorens version (`engine_versions` indeholder `UE_<major.minor>`), og som ikke allerede er installeret i motoren.
- **Nyt i biblioteket** (opdateringspanelet): hver række får **Installér…**, som viser de installerede motorer, der har en passende build.

### 5.2 Ét job ad gangen

Der kører højst ét installationsjob. Mens det kører, er de andre Opdatér-, Installér- og Fortryd-knapper grå. Tray-menuen ændres ikke.

### 5.3 Trinene i et job

1. **Forhåndstjek**
   - Brugeren skal være logget ind.
   - Målet skal være en motor fra EasyUE's motorliste.
   - Ingen `UnrealEditor.exe` (eller `UnrealEditor-Cmd.exe`) må køre fra den motor. Det tjekkes på exe-stien under motorroden. Ellers vises: "Luk Unreal Editor (UE x.y) først".
2. **Hent manifest**
   - Under sessionslåsen: `refresh`, så `fab_asset_manifest` og så `fab_download_manifest`.
   - Prøv CDN-adresserne i rækkefølge, til én virker.
   - Låsen slippes, inden chunks hentes.
3. **Tjek stierne**
   - Hver filsti skal være relativ og uden `..`, drevbogstav eller tomme dele.
   - Den skal starte med `Engine/Plugins/Marketplace/<mappe>/`, og alle filer skal have **samme** `<mappe>`.
   - Ved opdatering skal `<mappe>` være lig den installerede mappe. Ellers afvises jobbet med en forklaring.
4. **Tjek plads:** fri plads på motorens drev skal være mindst manifestets `total_size` + 10 %.
5. **Hent og byg filer i staging**
   - Staging-mappen er `<motorrod>\.easyue\staging\<mappe>-<tid>`. Den ligger på samme drev, så byttet kan ske med omdøbning, og uden for `Engine\Plugins`, så UE ikke ser den.
   - Hver chunk hentes med op til 3 forsøg pr. CDN-adresse og pakkes ud (`Chunk::from_vec`).
   - Hver fil samles af sine chunk-dele og SHA1-tjekkes mod `file_hash`. Først derefter skrives den.
6. **Byt**
   - Skriv en journalpost: "bytter <mappe> i <motor>".
   - Omdøb den gamle mappe til `<motorrod>\.easyue\backup\<mappe>` (findes den ikke, er det en ny installation).
   - Omdøb staging til `Engine\Plugins\Marketplace\<mappe>`.
   - Fejler den anden omdøbning, omdøbes backuppen tilbage, og jobbet fejler.
   - Ryd journalposten.
7. **Gem i egen liste og opdatér visningen:** EasyUE's liste opdateres (pkt. 5.5), plugin-listen genindlæses, og der køres et tjek (`run_check`), så panelet ikke længere viser opdateringen.

Afbryd eller fejl før trin 6 sletter kun staging-mappen. Motoren er urørt.

### 5.4 Hukommelse

Hukommelsen må ikke vokse med pluginnets størrelse. En chunk holdes kun i hukommelsen, så længe der er filer tilbage, som skal bruge den. Filerne skrives, når de er færdige. Bygherren vælger den præcise metode.

### 5.5 EasyUE's egen liste

Filen er `%APPDATA%\EasyUE\installed.json`. En post pr. (motor, mappe):

```json
{ "enginePath": "F:\\UE_5.8", "folder": "ScreenFa843b6739caa7V15",
  "artifactId": "ScreenFa843b6739caa7V15", "assetId": "dedceb9e…", "namespace": "89efe592…",
  "title": "ScreenFade Plugin", "buildVersion": "5.8.0-61091793+++UE5+Dev-Marketplace-Windows",
  "previousBuildVersion": "5.8.0-55836734+++UE5+Dev-Marketplace-Windows",
  "installedAt": "2026-12-03T15:00:00Z", "hasBackup": true }
```

- **Opdateringstjekket:** for hver installeret Fab-plugin bruges den højeste changelist af `LauncherInstalled.dat` og egen liste, hvis plugin-mappen findes.
- **Plugins, som kun EasyUE har installeret:** de står ikke i `LauncherInstalled.dat`. Egen liste gør, at de også tjekkes for opdateringer.
- **Visning:** motorens plugin-liste bruger titel og version fra egen liste, når den har en post. Der findes ingen `.item` til nye installationer.
- **Slettet mappe:** findes plugin-mappen ikke, ignoreres posten.

### 5.6 Fortryd

- Fortryd findes, når der er en backup for (motor, mappe).
- Samme forhåndstjek som et job (editoren må ikke køre).
- **Opdatering:** den nuværende mappe flyttes til `.easyue\undo-tmp`, backuppen flyttes på plads, og `undo-tmp` slettes. Posten sættes tilbage til `previousBuildVersion`, og `hasBackup` bliver false.
- **Ny installation (ingen tidligere mappe):** Fortryd fjerner pluginnet, og posten slettes.
- **Kun ét niveau:** der gemmes kun én backup pr. plugin. Ved næste opdatering af samme plugin slettes den gamle backup, først når den nye er på plads.

### 5.7 Oprydning ved start

Ved start ser EasyUE efter efterladte journalposter og genopretter som beskrevet i pkt. 6.1 nr. 4. Gamle staging-mapper slettes.

### 5.8 Fejltekster (dansk, i `texts.rs`/`strings.ts`)

| Situation | Tekst |
|---|---|
| Editoren kører | "Luk Unreal Editor (UE 5.8) først." |
| Ikke logget ind | "Log ind hos Epic for at installere." |
| For lidt plads | "Der mangler plads på F: (skal bruge 125 MB)." |
| Ingen skriveadgang | "EasyUE kan ikke skrive i F:\UE_5.8. Prøv at give din bruger skriveadgang til mappen." |
| Forkert kontrolsum | "En fil fra Epic var beskadiget. Intet er ændret. Prøv igen." |
| Netværk | "Download fejlede: Epic svarede ikke. Intet er ændret." |
| Mistænkelig sti i manifestet | "Epics filliste så forkert ud. Intet er ændret." |
| Mappen er låst | "En fil i pluginnet er i brug. Luk programmer, der bruger motoren, og prøv igen." |

## 6. Arkitektur (mine valg)

- **`easyue-core` (ren, testbar uden net):**
  - `install_paths.rs`: tjek og oversættelse af manifest-stier til mappe og relative filstier.
  - `installed.rs`: egen liste med load/save og sammenfletning med `LauncherInstalled.dat` til opdateringstjekket.
  - `swap.rs`: byt, fortryd og oprydning med journal. Den arbejder kun på stier, så den kan testes med `tempfile`.
- **`easyue-epic`:** `download.rs` henter manifest og chunks, samler filer, tjekker SHA1 og melder fremdrift via en callback. Afbrydelse sker med et cancel-token.
- **`src-tauri`:** `installer.rs` med kommandoerne `install_plugin`, `update_plugin`, `undo_plugin`, `cancel_install` og `get_install_state`, samt eventet `install-state` med fremdrift. Proces-tjekket for UnrealEditor ligger også her.
- **Afhængigheder:** `sha1` (egs-api bruger den allerede). Proces-listen hentes via `windows`-craten, som allerede er afhængighed, eller `sysinfo`. Det er bygherrens valg.

## 6.1 Mine beslutninger efter bygherre-tjek (kan rettes)

1. **Kun Epic-motorer er mål.** Motorer, der kun findes i registreringsdatabasen (kildekode-builds), vises ikke som mål. Fab-plugins er færdigbyggede til Epics builds og starter ofte ikke i en kildekode-build. Manifestets build skal også passe til motorens major.minor.
2. **Plugins, som kun er matchet på det gamle item-id, kan ikke opdateres i EasyUE.** Her ligger den nye build under et andet artifact-id og en anden mappe. `UpdateInfo` får feltet `installable` (true kun ved artifact-match). Er det false, viser rækken "Åbn i Fab" i stedet for **Opdatér**. Et mappeskift med to kopier af pluginnet risikeres ikke.
3. **"Opdateret + Fortryd" ligger fast i panelet.** Efter succes forsvinder opdateringen fra Plugins-sektionen, når tjekket kører. I stedet viser en ny sektion "Installeret af EasyUE" alle poster fra `installed.json` med `hasBackup: true`, hver med **Fortryd**. Den overlever genstart. Fortryd findes også i motorens plugin-liste.
4. **Genopretning kører fremad, og fortryd har også journal.**
   - Journalposten indeholder hele den nye listepost.
   - Findes den nye mappe ved start, skrives posten til `installed.json`, og journalen ryddes.
   - Mangler plugin-mappen, flyttes backuppen tilbage.
   - Fortryd skriver sin egen journalpost. Ved start flyttes `undo-tmp` tilbage, hvis plugin-mappen mangler. `undo-tmp` slettes kun, når plugin-mappen findes.

## 7. Op til bygherren

- Præcis UI-placering og udseende af fremdriftslinjen inden for design A.
- Hvor mange chunks der hentes parallelt (forslag: 4).
- Metoden for at holde hukommelsen nede (pkt. 5.4).
- Tidsformat i staging-navne og journalens filformat.
- Om `get_install_state` også skal vise det seneste færdige job efter genstart.
