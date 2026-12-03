// All UI text in one place (Danish only for now).
export const t = {
  nav: {
    projects: "Projekter",
    engines: "Motorer",
    fab: "Fab-butik",
    settings: "Indstillinger",
  },
  projects: {
    title: "Projekter",
    search: "Søg projekt…",
    open: "Åbn",
    loading: "Finder projekter…",
    empty: "Ingen projekter fundet. Tilføj en projektmappe under Indstillinger.",
    noMatch: "Ingen projekter matcher søgningen.",
    engineMissing: (assoc: string) => (assoc ? `Motor ${assoc} ikke installeret` : "Ingen motor angivet"),
    today: "i dag",
    yesterday: "i går",
    neverOpened: "ikke åbnet endnu",
    launching: (name: string) => `Starter ${name}…`,
  },
  engines: {
    title: "Motorer",
    loading: "Finder motorer…",
    empty: "Ingen motorer fundet.",
    plugins: "Plugins",
    noPlugins: "Ingen Marketplace/Fab-plugins i denne motor.",
    fab: "Fab",
    local: "Lokal",
    sourceBuild: "Egen build",
    noEditor: "UnrealEditor.exe mangler",
    pluginCount: (n: number) => `${n} plugins`,
  },
  fab: {
    title: "Fab-butik",
    soon: "Kommer i F5. Her kan du købe på Fabs egen side direkte i EasyUE.",
  },
  settings: {
    title: "Indstillinger",
    folders: "Projektmapper",
    foldersHelp: "EasyUE finder alle .uproject i disse mapper (op til 3 niveauer ned), ud over dem du har åbnet i Unreal for nylig.",
    add: "Tilføj mappe…",
    remove: "Fjern",
    none: "Ingen mapper tilføjet endnu.",
  },
  error: (e: unknown) => `Fejl: ${String(e)}`,
};

export const months = ["jan", "feb", "mar", "apr", "maj", "jun", "jul", "aug", "sep", "okt", "nov", "dec"];
