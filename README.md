# Easy UE

A friendly Windows launcher for **Unreal Engine**: your projects, engines, Fab plugins and Fab library in one fast app, kept in sync with Epic Games Launcher.

> Easy UE is an independent project. It is not made by, endorsed by or affiliated with Epic Games. Unreal Engine, Fab and Epic Games Launcher are trademarks of Epic Games, Inc.

## Download

1. Go to [Releases](../../releases) and download `EasyUE_x.y.z_x64-setup.exe`.
2. Run it. It installs for your user only and needs no administrator rights.
3. Windows SmartScreen may warn because the installer isn't code-signed yet. Click **More info → Run anyway**.

Requires Windows 10 or 11 (64-bit). WebView2 is installed automatically if it's missing.

## What it does

**Projects**
- All your projects as cards, with the editor's own screenshot, newest first.
- One click opens a project in the right engine version.
- **New project**: one card per installed engine. Click **Create project** and Unreal's own New Project screen opens.

**Engines**
- Every installed Unreal Engine version, with preview builds labelled (e.g. `UE 5.9.0 · Preview 2`).
- Install a new engine and choose its parts (templates, debugging symbols, platforms …) with size and time estimates.
- Update an engine, change the parts of an installed engine, or delete it.
- Interrupted jobs can be resumed or discarded. Cancelling an update leaves the engine as it was.

**Plugins and Fab**
- The Fab/Marketplace plugins in each engine, as cards, with one-click updates and undo.
- Your whole Fab library with search, categories and type filters:
  - Plugin → **Install to engine**
  - Asset pack → **Add to project**
  - Complete project → **Create project**
- The Fab store inside the app.

**In the background**
- Checks for engine, plugin and library updates every 6 hours from the tray.
- Optional start with Windows.
- English (default) or Danish, under **Settings → Language**.

## Safe with Epic Games Launcher

Easy UE works on the same installs as Epic Games Launcher, so it is careful with them:

- What Easy UE installs, updates or deletes is also written to Epic's own records (`LauncherInstalled.dat` and the `.item` manifests), so Epic Games Launcher sees the same state.
- Epic's files are backed up before every change, and Easy UE never writes them while Epic Games Launcher is running.
- Engine files are downloaded to a staging folder first and swapped in at the end. A crash or a cancel rolls back or resumes. A half-replaced engine is never left behind.
- You sign in on Epic's own page. Easy UE never sees your password. The sign-in is stored in Windows Credential Manager and is never written to logs.
- No administrator rights are used.

## Build from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 20+ and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/).

```powershell
npm install
npx tauri dev            # run with hot reload
cargo test --workspace   # Rust tests
npm run check            # Svelte/TypeScript check
npx tauri build          # installer in target/release/bundle/nsis
```

## Project layout

| Folder | What's in it |
| --- | --- |
| `src-tauri/` | The Tauri app: commands, jobs (install, update, delete), tray, sign-in |
| `crates/easyue-core/` | Pure logic: Epic records, manifests, engine and plugin swaps, projects, settings |
| `crates/easyue-epic/` | Talking to Epic and Fab: sign-in, library, manifests, downloads |
| `ui/` | The Svelte 5 interface |
| `docs/` | Design specs and implementation plans (in Danish) |
| `spikes/` | Small throwaway experiments used during research |

## Known limitations

- Windows only.
- The installer is not code-signed yet.
- Projects under `G:\FAB` are treated as protected and never changed (a rule from the author's own setup).
- Change parts only works when the engine is on Epic's newest build. Update the engine first.

## Status

Early but in daily use (version 0.1). Bug reports and ideas are welcome under [Issues](../../issues).
