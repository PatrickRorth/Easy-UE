# EasyUE F2: baggrund, ikon ved uret og notifikationer (design)

Dato: 2026-12-03 · Status: til godkendelse · Bygger på `docs/specs/2026-12-03-easyue-launcher-design.md` (hovedspec, pkt. 6 og 8)

## 1. Hvorfor

Brugeren vil få besked om opdateringer uden at skulle åbne en launcher og kigge. Det gælder Fab-plugins, motorer og nye køb. EasyUE skal derfor køre i baggrunden fra Windows starter, tjekke af sig selv og vise en Windows-notifikation, når der er noget nyt. F1 kan allerede tjekke plugins, men kun når vinduet er åbent, og kun når brugeren logger ind eller klikker "Tjek nu".

**Succes:** en notifikation vises for en kendt forældet ting. Når vinduet lukkes, skjules det til ikonet ved uret (hovedspec pkt. 8).

## 2. Mål, ikke-mål, anti-mål

**Mål**
1. **Ikon ved uret:**
   - Lukker man vinduet, skjules det. Appen kører videre.
   - Venstreklik på ikonet viser vinduet.
   - Højreklik giver menuen "Åbn EasyUE", "Tjek nu" og "Afslut".
2. **Start med Windows:**
   - Appen starter skjult i ikonet.
   - Det er slået til fra start og kan slås fra i Indstillinger.
3. **Ét eksemplar:** startes appen igen, vises det kørende vindue. Der kommer ikke et nyt.
4. **Automatisk tjek:** ved start, efter login er gendannet, og derefter hver 6. time. "Tjek nu" findes stadig.
5. **Tjekket finder tre slags nyt:**
   - **Plugin-opdateringer:** som i F1.
   - **Motoropdateringer:** en installeret `UE_5.x` har en nyere build hos Epic.
   - **Nye køb:** varer i Fab-biblioteket, som ikke var der før.
   - **Ny motorversion:** fx `UE_5.10` findes hos Epic, og den er nyere end den nyeste installerede.
6. **Windows-notifikation kun for det, der er nyt** siden sidste notifikation.
7. **Pillen og panelet i appen** viser plugins, motorer og nye køb. Ikonet ved uret får en orange prik, når der er noget.

**Ikke-mål**
- Installation eller opdatering. Plugins kommer i F3, motorer i F4.
- Klik på en notifikation, der åbner appen. Tauris notifikations-plugin understøtter ikke klik-callbacks på Windows-desktop. Brugeren åbner appen fra ikonet.
- Installer eller kodesignering (hovedspec pkt. 6). Autostart peger på den exe, appen kører fra.
- Andre interval-valg end 6 timer.

**Anti-mål**
- **Notifikations-spam:** den samme opdatering må ikke give en notifikation hver 6. time.
- **"671 nye køb"** første gang biblioteket ses.
- **Stille fejl:** et fejlet baggrundstjek må aldrig ligne "ingen opdateringer" (hovedspec anti-mål).
- **Mange kald:** højst ét tjek ad gangen og ikke oftere end start + hver 6. time + manuelle klik.
- **At logge brugeren ud uden grund:** netværksfejl i baggrunden sletter aldrig det gemte login (F1-reglen gælder fortsat).

## 3. Rammer

- **Tauri 2-plugins:**
  - `tauri-plugin-notification`
  - `tauri-plugin-autostart`
  - `tauri-plugin-single-instance`
  - Tauris indbyggede `tray-icon` feature
- **F0–F2 er kun-læs over for Epics filer.** EasyUE skriver kun i sin egen `%APPDATA%\EasyUE\`.
- **Alle danske tekster** ligger i `ui/src/lib/strings.ts`. Tekster, der vises fra Rust (notifikation, menu, tooltip), ligger samlet i ét Rust-modul (`src-tauri/src/texts.rs`).
- **G:\FAB røres ikke** (brugerens færdige projekter). F2 skriver ingen steder i projektmapper.
- **Build:** `CARGO_TARGET_DIR` = `C:/dev-build/easyue-target`, og exe'en bygges med `npx tauri build --debug`.

## 4. Spike-resultat: motorversioner (2026-12-03, `spikes/engine-check`, commit ba8c2e4)

`EpicGames::try_list_assets(None, None)` kalder `launcher-public-service-prod06 …/assets/Windows?label=Live`.

- **Svar:** 2144 `EpicAsset` (plugins og motorer blandet), med felterne `app_name`, `build_version`, `namespace`, `label_name`.
- **Motorer:** `app_name` = `UE_<major>.<minor>` og `namespace` = `ue`, fx `UE_5.8` med `build_version` `5.8.4-58902052+++UE5+Release-5.8-Windows`.
- **Varianter:** der findes også `UE_4.26Chaos` og `UE_4.27Chaos`. De er ikke rene versioner og ignoreres.
- **Sammenligning:** `changelist()` fra `easyue-core::fab_updates` virker uændret (tallet efter første `-`).
- **Lokalt:** UE_5.7 (51494982), UE_5.8 (58902052) og UE_5.9 (60738873) er alle lig Epics nyeste. Der var ingen rigtig "nyere findes" at se, så logikken er afprøvet på plugins i F1 og testes med fixtures her.
- **Tokens:** spiken genbrugte det gemte login, og der skete ingen token-rotation.

## 5. Tilgange

| | Rust ejer tjek og tidsplan ✅ | UI ejer tjekket (som F1) |
|---|---|---|
| Kører, når vinduet er skjult | Ja | WebView2 kan drosle timere i skjulte vinduer |
| Notifikation uden åbent vindue | Ja | Kræver et levende WebView |
| Ét sted for tilstand | Rust, UI lytter | Delt mellem UI og Rust |

**Valgt: Rust ejer tjek og tidsplan.** Det erstatter F1-beslutningen "UI starter check_updates ved auth-changed". Den beslutning var allerede markeret som midlertidig indtil F2. Der er ikke noget andet fornuftigt valg, fordi tjek og notifikation skal virke med skjult vindue.

## 6. Design (besluttet med brugeren)

### 6.1 Ét samlet tjek

`easyue-epic` får et tjek, der giver ét samlet resultat:

```
CheckResult {
  plugins:       Vec<UpdateInfo>        // som F1
  engines:       Vec<EngineUpdate>      // installeret UE_5.x med nyere build
  new_engines:   Vec<NewEngine>         // UE_x.y nyere end nyeste installerede, ikke installeret
  library_ids:   Vec<String>            // alle asset_id i Fab-biblioteket (til "nye køb")
  library_titles: map asset_id -> (title, fab url)
}
```

- **Rækkefølge i tjekket:**
  1. `try_login` (token-fornyelse som i F1).
  2. Fab-bibliotek (F1-koden).
  3. `try_list_assets`.
  4. Hvis et af kaldene fejler, fejler hele tjekket. Der vises aldrig et halvt resultat (samme regel som F1's Fab-hentning).
- **Motor-match:**
  - Lokale motorer læses fra `LauncherInstalled.dat`: poster med `AppName` `UE_<tal>.<tal>` og `NamespaceId` `ue`.
  - De sammenlignes med `EpicAsset` med samme `app_name`.
  - Opdatering findes, når `changelist(epic) > changelist(lokal)`.
- **Ny motorversion:**
  - Det er en `EpicAsset` med `app_name`, der matcher `^UE_\d+\.\d+$`.
  - Versionen (major, minor) skal være større end den højeste installerede.
  - Er ingen motor installeret, meldes ingen nye motorer.

### 6.2 Tidsplan (Rust)

- **Første tjek:** så snart login er gendannet ved start (eller ved et nyt login).
- **Ure:** en baggrundsløkke vågner hvert 15. minut og tjekker, om der er gået ≥ 6 timer siden sidste *gennemførte eller fejlede* tjek. Tiden måles på væguret. Det sikrer, at tjekket også kommer efter dvale.
- **Ét ad gangen:** kører et tjek allerede, ignoreres nye forsøg ("Tjek nu" er grå i UI og i menuen).
- **"Tjek nu"** (UI eller menu) kører straks og nulstiller 6-timers-uret.
- **Ikke logget ind:** der tjekkes ikke. Tooltip og app siger "Log ind for at tjekke opdateringer".

### 6.3 Husket tilstand: `%APPDATA%\EasyUE\seen.json`

```
{
  "libraryKnown": ["<asset_id>", ...],     // biblioteket, som det så ud ved sidste godkendte status
  "notified":     ["plugin:<artifact_id>:<cl>", "engine:<app_name>:<cl>",
                   "newengine:<app_name>", "purchase:<asset_id>"],
  "lastCheck":    "<RFC 3339 tid>"
}
```

- **Første tjek nogensinde** (filen mangler eller `libraryKnown` er tom): hele biblioteket gemmes som kendt, og der vises ingen "nye køb". Plugin- og motoropdateringer giver stadig notifikation.
- **Nye køb** = `asset_id` i biblioteket, der ikke står i `libraryKnown`. De vises i appen, indtil brugeren klikker "Skjul" i panelet. Først da flyttes de til `libraryKnown` *(min beslutning)*.
- **Notifikation:**
  - Efter hvert vellykket tjek beregnes nøglerne for alt fundet.
  - Nøgler, der ikke står i `notified`, giver én samlet notifikation og tilføjes.
  - Nøgler for ting, der ikke længere findes (fx opdateret i Epic-launcheren), fjernes fra `notified`. Så melder en senere ny build sig igen.
- **Kan filen ikke læses**, behandles det som første tjek. **Kan den ikke skrives**, vises en toast/tooltip. Hellere en gentaget notifikation end en manglende.

### 6.4 Notifikationen

- **Titel:** "EasyUE: N nye opdateringer" (ental "1 ny opdatering").
- **Tekst:** op til 3 navne, fx "PCGEx, UE 5.8.5, Ny motor: UE 5.10", plus "og N mere".
- **Kategorier:** nye køb tæller med som "nyt i biblioteket".
- **Kun én notifikation pr. tjek.** Ingen notifikation, når intet er nyt.
- **Login udløbet i baggrunden** (`LoginFailed`): én notifikation "Log ind igen i EasyUE for at tjekke opdateringer". Den gentages ikke, før der har været et vellykket login.

### 6.5 Ikon ved uret

- **Ikoner:** to versioner, normal og med orange prik (`#f2a33a`). Prikken vises, når pillen ville vise noget, altså plugins + motorer + nye motorer + nye køb > 0.
- **Tooltip:**
  - Normalt "EasyUE: 4 opdateringer" eller "EasyUE: alt er opdateret".
  - Ved fejl "EasyUE: sidste tjek fejlede".
  - Uden login "EasyUE: log ind for at tjekke".
- **Menu:**
  - "Åbn EasyUE".
  - "Tjek nu" (grå under tjek).
  - Skillelinje.
  - "Afslut", som er den eneste vej til at lukke processen.
- **Venstreklik:** vis, gendan og fokusér vinduet.
- **Lukning af vinduet** (X): skjul i stedet for at lukke (`CloseRequested` → `prevent_close` + `hide`).

### 6.6 Autostart og ét eksemplar

- **Autostart:**
  - `tauri-plugin-autostart` med argumentet `--hidden`.
  - Startes appen med `--hidden`, vises hovedvinduet ikke. Startes den uden, vises det.
- **Første kørsel:** autostart slås til, og det huskes i `settings.json` (`autostart: true`). Vælger brugeren fra i Indstillinger, slås det fra i Windows og huskes.
- **Ét eksemplar:** `tauri-plugin-single-instance` registreres først. Når en anden instans starter, vises og fokuseres vinduet i den første.

### 6.7 Brugerfladen

- **Data og events:**
  - Pille og panel læser ét `CheckResult`-agtigt objekt fra Rust (event `updates-changed` + kommando til at hente seneste).
  - `epic.updates` i `updates.svelte.ts` bliver dette objekt.
  - UI'en starter ikke længere tjek selv ved `auth-changed`.
- **Panelet får tre sektioner:**
  - "Plugins" (som F1).
  - "Motorer": "UE 5.8: 5.8.4 → 5.8.5". En ny motor står som "UE 5.10 er udkommet".
  - "Nyt i biblioteket": titel + "Åbn på Fab" + én "Skjul"-knap for alle.
- **Fejl:** tjekstatus (kører / fejlede med årsag / tidspunkt for sidste tjek) sendes som event. UI viser fejl som toast, når vinduet er synligt, og en lille "Sidste tjek fejlede: …"-linje i panelet.
- **Indstillinger:** afkrydsning "Start EasyUE med Windows".

### 6.8 Afklaringer efter bygherre-tjek (mine beslutninger, kan rettes)

1. **Notifikations-identitet (AUMID).**
   - Problem: en debug-exe uden installer har ingen registreret AppUserModelID. Uden den vises Windows-notifikationer måske slet ikke, eller de står som "PowerShell".
   - Løsning: ved hver start skriver EasyUE nøglen `HKCU\Software\Classes\AppUserModelId\dk.easyue.launcher` med `DisplayName` = "EasyUE" og `IconUri` = appens ikon. Notifikationer sendes med den identitet.
   - Det er det eneste sted uden for `%APPDATA%\EasyUE`, EasyUE skriver i F2, ud over autostartens `HKCU\…\Run`-nøgle. Der laves ingen genvej i Start-menuen.
   - Viser notifikationen sig stadig ikke ved live-tjekket, er det en blokerende fejl. Den skal løses, før F2 er færdig.
2. **Login kan ikke gendannes ved opstart, fordi nettet ikke er klar endnu.**
   - Status bliver "kan ikke nå Epic". Det er en tredje tilstand, ud over "logget ind" og "ikke logget ind".
   - Hvert 15. minut prøver løkken at gendanne igen, så længe der er et gemt login og ingen session. Lykkes det, kører tjekket straks.
   - Tooltip: "EasyUE: kan ikke nå Epic, prøver igen". Indstillinger viser "Logget ind (offline)".
3. **`LoginFailed` i baggrunden.**
   - **Kun når Epic afviser login**, behandles det som afvist login, og gemt login slettes (F1-reglen). Det gælder ved `try_login` og ved Fab 401. Fejl fra `try_list_assets` og øvrige `APIError` fra assets-kaldet tæller som almindelig netværksfejl og sletter aldrig login.
   - **Notifikationen "Log ind igen"** sendes både ved afvist gendannelse ved opstart og ved afvisning under et tjek.
   - **Flaget "allerede sendt"** gemmes i `seen.json` (`loginNagSent: true`), så det ikke gentages ved hver opstart. Det nulstilles ved næste vellykkede login.
4. **Fejlet tjek beholder det sidste gode resultat.**
   - Pille, prik og panel viser fortsat det seneste vellykkede resultat, sammen med linjen "Sidste tjek fejlede: <årsag> (<tid>)" i panelet.
   - Tooltip siger "sidste tjek fejlede".
   - Rust-tilstanden er `{ last_good: Option<CheckResult>, status: Idle | Running | Failed(msg, tid), last_success: Option<tid> }`.
   - Ved logud ryddes alt.
5. **Kun Release-builds tæller.**
   - Både motoropdateringer og "ny motorversion" kræver, at `build_version` indeholder `+Release-`, fx `+UE5+Release-5.8`.
   - Previews og andre grene ignoreres. Fixturen skal have en preview-post, som ikke må give notifikation.
6. **Debug-exe'en må ikke vise et konsolvindue ved autostart.** `windows_subsystem = "windows"` gælder også i debug.

## 7. Op til bygherren

- **Modulopdeling i `src-tauri`:** fx `tray.rs`, `scheduler.rs`, `seen.rs`, `texts.rs`. Ren logik, som nøgleberegning, "nyt siden sidst" og motor-match, lægges i `easyue-core`, så den kan testes uden Tauri.
- **Tray-ikoner:** hvordan de to ikoner laves (PNG ud fra `icon.ico`, prik tegnet på), og præcis prik-placering.
- **Teksten** i "og N mere" og præcis rækkefølge af navne. Forslag: motorer først, så plugins, så køb.
- **Om "Tjek nu"** viser en lille spinner i pillen.

## 8. Test (krav)

- **Enhedstests i `easyue-core`:**
  - Motor-match: nyere, samme og ukendt build.
  - Chaos-varianter ignoreres.
  - Ny motorversion er kun > højeste installerede.
  - Første tjek giver ingen køb.
  - Notifikations-nøgler: kun nye, og fjernede ryddes.
  - Ental og flertal i notifikationsteksten.
- **Fixture:** et udsnit af `try_list_assets`-svaret med UE-poster, Chaos og plugins.
- **Manuelt live-tjek:**
  1. Slet en nøgle fra `seen.json`, eller sæt en lokal changelist lavere i en *kopi* af `LauncherInstalled.dat` via en test-sti. Så skal en notifikation komme.
  2. Luk vinduet. Det skal gå til ikonet.
  3. Start exe'en igen. Det kørende vindue skal komme frem.
  4. Genstart Windows eller log ud og ind. Appen skal starte skjult.
