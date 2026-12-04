# F6 · Motorer-siden: preview-mærke, ret dele, plugin-kort og hele Fab-biblioteket

Status: udkast til godkendelse (2026-12-04).

## 1. Hvorfor

Brugeren vil kunne klare alt fra Motorer-siden, som i Epic-launcherens "Library": se sine motorer, rette i dem, se plugins og finde og bruge alle sine Fab-ting. Epic-launcheren skal ikke være nødvendig.

## 2. Mål

1. **Preview-mærke:** en motor i preview vises som "UE 5.9.0 · Preview 2" (eller "Preview", hvis nummeret ikke kan findes).
2. **Ret dele i en installeret motor:** samme dele-liste som "Installér motor…" med de nuværende dele afkrydset. Tilføj eller fjern dele uden at hente hele motoren igen.
3. **Plugins som kort:** pluginsene i den valgte motor vises som kort (billede, navn, udgiver, version, Fab/Lokal), som projektkortene.
4. **Fab-bibliotek under plugins:** alle brugerens Fab-ting med søgning, kategorifilter og typefilter (Plugin, Asset pack, Projekt). Hver ting har sin handling:
   - Plugin → "Installér til motor"
   - Asset pack → "Tilføj til projekt"
   - Komplet projekt → "Opret projekt"
5. **Fold ind/ud:** "Plugins" og "Fab-bibliotek" kan foldes sammen. Valget huskes.

## 3. Ikke-mål

- Ikke Epic-launcherens udseende; EasyUE's egen stil.
- Ingen afinstallering af Fab-ting fra projekter (kan komme senere).
- Ingen ændring af G:\FAB-projekter (uændret regel).

## 4. Regler der stadig gælder

- Epics filer holdes i takt: ændres en motors dele, opdateres `.item` (`InstallComponents`/`InstallTags`) og `LauncherInstalled.dat` som ved installation. Backup først, og aldrig mens Epic kører.
- Ingen administratorrettigheder. Ingen tokens i logs.
- Kun nye filer i projekter; intet overskrives.

## 5. Design

### 5.1 Preview
- En motor er preview, når dens `.item` har kategorien `engines/preview` (set på UE 5.9).
- Nummeret ("Preview 2") hentes fra Epics katalog for motoren (titel/udgivelsesinfo), når brugeren er logget ind, og gemmes, så det også vises offline. Findes intet nummer, står der kun "Preview".

### 5.2 Ret dele
- Knappen "Ret dele…" på det valgte motorkort åbner en dialog som "Installér motor", men med version og mappe låst og nuværende dele afkrydset.
- EasyUE henter manifestet for den installerede build og regner forskellen ud fra delenes filer:
  - Tilføjede dele: kun deres manglende filer hentes.
  - Fjernede dele: kun filer, der hører til de fjernede dele og ingen af de beholdte, slettes.
- Bruger samme job-plads og fremgang som motor-jobs. Blokeres, mens editoren for den motor kører.
- Til sidst opdateres EasyUE's `engine-parts.json` og Epics `.item`/`.dat`.

### 5.3 Plugin-kort
- Samme kortstil som projekter. Billede fra Fab-biblioteket, når pluginnet findes der; ellers den nuværende farveflade.

### 5.4 Fab-bibliotek
- Data: biblioteket fra det seneste tjek. Nye felter gemmes: type (`distributionMethod`: `CODE_PLUGIN`, `ASSET_PACK`, `COMPLETE_PROJECT`), kategorier og et billede.
- Søgning i titel. Kategorifilter bygget af kategorierne i biblioteket. Typefilter.
- Handlinger:
  - "Installér til motor": den eksisterende dialog (vælg motor).
  - "Tilføj til projekt": den eksisterende F5-dialog.
  - "Opret projekt" (nyt): vælg navn og mappe (standard: første projektmappe i Indstillinger). Projektet hentes til en ny mappe. Findes mappen, stoppes der. Bagefter vises projektet på Projekter-siden.
- En ting uden Windows-build eller uden passende motor får en grå knap med en forklaring.

## 6. Rækkefølge

1. Preview-mærke (lille).
2. Plugin-kort, Fab-bibliotek og fold ind/ud.
3. "Opret projekt".
4. Ret dele i motor.

Hver del testes for sig og kan flettes for sig.

## 7. Mine valg (kan rettes)

- "Opret projekt" er med, fordi brugeren bad om biblioteket "ligesom Epics", hvor det findes.
- Bibliotekslisten viser alle typer samlet med typefilter, ikke tre separate lister.
- Ukendt type (tomt felt) vises under "Andet" og får ingen handling, før downloaden viser typen.
