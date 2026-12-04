# EasyUE F5: Fab-butik i EasyUE (design)

Dato: 2026-12-04 · Status: til godkendelse · Bygger på hovedspec `docs/specs/2026-12-03-easyue-launcher-design.md` (pkt. 8, F5), F3 (plugin-installation) og F4 (Epic-registre).

## 1. Hvorfor

Brugeren vil se Fab, købe og surfe normalt **og installere derfra, ligesom Fab i Epic-launcheren**. Det skal ske uden at åbne Epic-launcheren. I dag er Fab-siden i EasyUE en tom side med teksten "Kommer i F5".

**Succes (hovedspec pkt. 8):** et gratis Fab-produkt kan "købes" (Add to My Library) og installeres uden Epic-launcheren. Det gælder både en plugin (til en motor) og en asset pack (til et projekt).

## 2. Mål, ikke-mål, anti-mål

**Mål**
1. **Fab i EasyUE:** Fab-siden viser fab.com i fuld udgave inde i EasyUE's eget vindue (ikke et nyt vindue), logget ind som brugeren. Brugeren surfer, søger og køber helt normalt på Fabs egen side.
2. **EasyUE's installationsbjælke (løsning A, brugerens valg):** over Fab-siden står en bjælke, der følger med i, hvilken produktside brugeren er på. Ejer brugeren produktet, tilbyder bjælken:
   - **Plugin:** "Installér til motor…" (F3's installationsflow og dialog).
   - **Asset pack:** "Tilføj til projekt…" (nyt, pkt. 5.5).
3. **Køb opdages hurtigt:** trykker brugeren "Add to My Library" eller køber, ser bjælken det inden for ca. 15 sekunder uden at brugeren gør noget.
4. **Epic holdes opdateret** for plugins, som i F3/F4 (stående regel: det EasyUE gør, skal også ske i den normale launcher).
5. **Navigation:** tilbage, frem, genindlæs og "Forsiden" i bjælken. Links, der fører væk fra Fab/Epic, åbnes i brugerens normale browser.

**Ikke-mål**
- Løsning B: at fange Fabs egen installationsknap. Kan lægges oven på senere, hvis en test viser, at det kan gøres sikkert.
- Andre formater end Unreal Engine (fx FBX, Blender, Quixel-download til disk). Bjælken siger da "Kan ikke installeres fra EasyUE" og intet andet.
- Fortryd for asset packs. EasyUE gemmer dog en liste over tilføjede filer (pkt. 5.5), så fortryd kan bygges senere.
- At EasyUE selv køber eller kalder Fabs køb-API (hovedspec: køb sker kun på fab.com).
- Asset packs til projekter under G:\FAB.

**Anti-mål**
- **Fab får adgang til EasyUE:** fab.com-siden må aldrig kunne kalde EasyUE's kommandoer. Den kører uden Tauri-adgang.
- **Overskrivning i et projekt:** "Tilføj til projekt" må aldrig overskrive eller slette en fil, der allerede findes i projektet.
- **G:\FAB:** projekter under G:\FAB vises aldrig som mål og røres aldrig (brugerens regel: "færdige projekter, som ikke skal berøres").
- **Login/token i logs:** adgangskoder, cookies og tokens logges eller vises aldrig. EasyUE taster aldrig login for brugeren.
- **Stille fejl:** kan EasyUE ikke afgøre, om et produkt kan installeres, siger bjælken det.

## 3. Løsninger, der blev overvejet

| | Løsning | Fordel | Ulempe |
|---|---|---|---|
| **A (valgt)** | EasyUE's egen bjælke over fab.com. Bjælken kender produktsiden ud fra adressen og slår den op i brugerens bibliotek | Afhænger ikke af Fabs knapper. Virker, selvom Fab ændrer sin side | Installationsknappen sidder i EasyUE's bjælke, ikke i Fabs side |
| B | Fang Fabs egen installationsknap og led den til EasyUE | Føles mest som launcheren | Udokumenteret. Skal findes ved forsøg logget ind og kan ændres af Fab uden varsel |
| C | Fab i den normale browser | Ingen kode | Intet login i EasyUE og ingen installation. Udelukket |

**Brugerens valg:** A.

**Brugerens godkendelse (2026-12-04):** EasyUE må skrive asset packs i et projekts `Content`-mappe på disse vilkår: kun når brugeren selv vælger projektet, kun nye filer (aldrig overskrive), og projekter under G:\FAB vises aldrig.

## 4. Fakta (rekognoscering 2026-12-04)

- Hver vare i brugerens Fab-bibliotek har sin fab.com-adresse (`LibraryItem.url`, fx `https://www.fab.com/listings/<uuid>`). Adressen på den side, brugeren står på, kan derfor slås op direkte i biblioteket.
- Logget ud viser en produktside "Add to My Library" eller en pris samt "Distribution method: Plugin" og "Included formats: Unreal Engine".
- EasyUE åbner allerede Epics login-side i et WebView2-vindue (F1). Fab-visningen bruger samme WebView2-profil, så brugeren er formentlig allerede logget ind. Er brugeren ikke logget ind, logger brugeren selv ind på Fabs side.
- Epic-launcheren registrerer ikke "Add to Project" i `LauncherInstalled.dat` (min antagelse, tjekkes i spiken pkt. 7). Asset packs giver derfor ingen Epic-registre.

## 5. Sådan virker det

### 5.1 Fab-visningen
```
┌ Sidebar ┬──────────────────────────────────────────────────┐
│ ▤ ⬢ ◆ ⚙│ ◀ ▶ ⟳ ⌂  Ozone Subdivs · i dit bibliotek  [Installér til motor…] │
│         ├──────────────────────────────────────────────────┤
│         │  fab.com (normal side)                           │
└─────────┴──────────────────────────────────────────────────┘
```
- Fab-siden er en **indlejret webview** i hovedvinduet, placeret i indholdsfeltet til højre for sidebjælken og under EasyUE's bjælke. Den følger vinduets størrelse og skjules, når brugeren går til en anden visning (den bevarer sin side, så brugeren kan vende tilbage).
- Startadresse: `https://www.fab.com/`. Sidste viste adresse huskes i hukommelsen, ikke på disk.
- Tilladte domæner inde i visningen: `fab.com`, `*.fab.com`, `epicgames.com`, `*.epicgames.com` (login og betaling) og de domæner, Fabs betaling kræver (findes i spiken). Andre links åbnes i brugerens normale browser.

### 5.2 Bjælkens tilstande (tekster på dansk)
| Siden | Bjælken viser |
|---|---|
| Ikke en produktside | Kun navigation |
| Produktside, ikke i biblioteket | "Ikke i dit bibliotek endnu" |
| Produktside, i biblioteket, plugin | "I dit bibliotek" + **Installér til motor…** |
| Produktside, i biblioteket, asset pack | "I dit bibliotek" + **Tilføj til projekt…** |
| I biblioteket, men ingen Unreal Engine-build | "Kan ikke installeres fra EasyUE" |
| Ikke logget ind i EasyUE | "Log ind under Indstillinger for at installere" |
| Biblioteket kunne ikke hentes | "Fab svarer ikke lige nu. Prøv igen senere." |

### 5.3 At opdage et køb
- Står brugeren på en produktside, der ikke er i biblioteket, henter EasyUE biblioteket igen hvert 15. sekund, i højst 5 minutter pr. side. Opdages varen, skifter bjælken tilstand, og opdateringspanelets "Nyt i biblioteket" opdateres også.
- Ingen hentning, mens Fab-visningen er skjult.

### 5.4 Plugin: "Installér til motor…"
Genbruger F3: samme dialog (vælg motor med en passende Windows-build), samme job, samme fortryd, og samme Epic-registre (F3/F4: `.item`, `.dat`, `.egstore`-manifest, sync hvis Epic kører).

### 5.5 Asset pack: "Tilføj til projekt…"
- **Dialog:** liste over projekter (fra EasyUE's projektliste), **undtagen alt under G:\FAB**. Projekter, hvis motorversion passer med en af pakkens versioner, står øverst. Andre vises nedtonet med "Kræver UE x.y".
- **Trin:**
  1. Hent pakkens manifest og filer som i F3 (samme download, SHA1-tjek) til en midlertidig mappe under `%LOCALAPPDATA%\EasyUE\staging\`, **ikke** i projektet.
  2. Tjek, at ingen af pakkens filer findes i projektet i forvejen. Findes en fil med samme indhold (SHA1), springes den over. Findes en fil med andet indhold: stop, intet kopieres, og vis "Projektet har allerede filer med samme navn. Intet er ændret."
  3. Kopiér filerne ind i `<projekt>\Content\…`. Kun nye filer.
  4. Gem listen over tilføjede filer i `%APPDATA%\EasyUE\project-adds.json` (projekt, vare, build, filer). Ikke i projektet.
- Projektets editor bør være lukket. Kører den, advares der: "Luk Unreal Editor for <projekt> først."
- Fejler kopieringen halvvejs, slettes de filer, der allerede er kopieret (de står på listen), så projektet er som før.

### 5.6 Ét job ad gangen
Asset pack-jobbet bruger samme jobkø og statuskort som F3/F4 (`InstallState`, `install-state`).

### 5.7 Sikkerhed
- Fab-webviewen får **ingen** Tauri-kapabilitet: den kan ikke kalde nogen kommando. Kun hovedvinduets egen side (`main`) kan.
- EasyUE læser kun adressen på den side, der vises (via navigationshændelser), aldrig sidens indhold eller cookies.
- Adresser logges kun som værtsnavn.

## 6. Arkitektur (mine valg)
- **Indlejring:** Tauri 2 child-webview (`Window::add_child` / multiwebview) i hovedvinduet. Kræver Tauri-featuren `unstable`. **Reserve,** hvis det ikke virker stabilt på WebView2: et separat vindue uden ramme, der følger hovedvinduets indholdsfelt (afgøres i spiken).
- **`easyue-core`:**
  - `fab_page.rs`: adresse → listing-id, opslag i biblioteket, bjælkens tilstand (ren og testbar).
  - `project_add.rs`: konfliktkontrol (pkt. 5.5 trin 2), kopiering med oprydning ved fejl, `project-adds.json`, G:\FAB-udelukkelse. Testes med `tempfile`.
- **`easyue-epic`:** genbruger F3's download. Afgør plugin eller asset pack ud fra manifestet (en `.uplugin` i roden = plugin; `Content/…` = asset pack). Præcis regel findes i spiken.
- **`src-tauri`:** `fab_view.rs` (opret, vis, skjul, størrelse, navigation, domænefilter, hændelse `fab-page` med adresse til UI'et), `project_job.rs` (asset pack-job).
- **UI:** `FabShop.svelte` med bjælken, `ProjectAddDialog.svelte`.

## 7. Spike først (før planen)
Logget ind, med brugeren til stede:
1. Virker child-webview i hovedvinduet med fab.com (login, rul, betalingsside)?
2. Er brugeren logget ind på Fab via F1's WebView2-profil?
3. Ét gratis asset pack og én gratis plugin: hvordan ser manifestet ud (rodmappe, `Content/`, `.uplugin`)?
4. Skriver Epic-launcheren noget i `LauncherInstalled.dat`/`.item` ved "Add to Project"? (Kun-læs: sammenlign filerne før og efter, hvis brugeren vil prøve det i launcheren.)
5. Hvilke domæner bruger Fabs betaling?

## 8. Op til bygherren
- Præcis placering af bjælkens knapper og ikoner (design A: mørk, én orange accent).
- Om "Nyt i biblioteket" i opdateringspanelet får en "Vis på Fab"-knap, der åbner Fab-visningen på varen.
