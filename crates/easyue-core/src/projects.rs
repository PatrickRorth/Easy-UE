use crate::json::{read_json, read_text};
use crate::model::{normalize_path, Engine, EngineSource, Project, ProjectSource};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &["intermediate", "saved", "binaries", "deriveddatacache", ".git"];

/// Parses `RecentlyOpenedProjectFiles=(ProjectName="…",LastOpenTime=2026.12.03-07.49.07)` lines.
pub fn parse_recent_projects(ini: &str) -> Vec<(PathBuf, Option<String>)> {
    ini.lines()
        .filter_map(|line| line.trim().strip_prefix("RecentlyOpenedProjectFiles="))
        .filter_map(|rest| {
            let start = rest.find("ProjectName=\"")? + "ProjectName=\"".len();
            let end = start + rest[start..].find('"')?;
            let path = PathBuf::from(&rest[start..end]);
            let time = rest
                .find("LastOpenTime=")
                .map(|i| &rest[i + "LastOpenTime=".len()..])
                .map(|t| t.trim_end_matches(')').trim())
                .and_then(to_iso);
            Some((path, time))
        })
        .collect()
}

/// "2026.12.03-07.49.07" -> "2026-12-03T07:49:07Z" (UE writes LastOpenTime in UTC)
fn to_iso(t: &str) -> Option<String> {
    let (date, time) = t.split_once('-')?;
    let d: Vec<&str> = date.split('.').collect();
    let h: Vec<&str> = time.split('.').collect();
    if d.len() != 3 || h.len() != 3 || d.iter().chain(&h).any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some(format!("{}-{}-{}T{}:{}:{}Z", d[0], d[1], d[2], h[0], h[1], h[2]))
}

fn is_uproject(p: &Path) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case("uproject"))
}

/// Finds `.uproject` files under `root`, at most `max_depth` folder levels down.
/// Does not descend into a folder that itself holds a `.uproject`.
pub fn scan_project_folder(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, 0, max_depth, &mut out);
    out
}

fn walk(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let entries: Vec<_> = entries.flatten().collect();
    let projects: Vec<PathBuf> = entries.iter().map(|e| e.path()).filter(|p| p.is_file() && is_uproject(p)).collect();
    if !projects.is_empty() {
        out.extend(projects);
        return;
    }
    if depth >= max_depth {
        return;
    }
    for e in entries.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if !SKIP_DIRS.contains(&name.as_str()) {
            walk(&e.path(), depth + 1, max_depth, out);
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UProject {
    #[serde(default)]
    engine_association: String,
}

/// `""` when missing or broken.
pub fn read_engine_association(uproject: &Path) -> String {
    read_json::<UProject>(uproject).map(|u| u.engine_association).unwrap_or_default()
}

fn make_project(path: PathBuf, last_opened: Option<String>, source: ProjectSource) -> Project {
    Project {
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        engine_association: read_engine_association(&path),
        uproject_path: path,
        last_opened,
        source,
    }
}

/// Projects come only from the folders the user chose (Indstillinger).
/// Unreal's "recently opened" lists only add the last-opened time for
/// projects inside those folders; projects elsewhere are never shown.
pub fn list_projects(ue_local_app_data: &Path, folders: &[PathBuf]) -> Vec<Project> {
    let mut by_key: HashMap<String, Project> = HashMap::new();
    for f in folders {
        for path in scan_project_folder(f, 3) {
            if path.is_file() {
                by_key.entry(normalize_path(&path)).or_insert_with(|| make_project(path, None, ProjectSource::Folder));
            }
        }
    }

    if let Ok(versions) = fs::read_dir(ue_local_app_data) {
        for v in versions.flatten() {
            let ini = v.path().join("Saved/Config/WindowsEditor/EditorSettings.ini");
            let Some(text) = read_text(&ini) else { continue };
            for (path, time) in parse_recent_projects(&text) {
                if let Some(existing) = by_key.get_mut(&normalize_path(&path)) {
                    // ISO strings compare chronologically; None < Some.
                    if time > existing.last_opened {
                        existing.last_opened = time;
                    }
                    existing.source = ProjectSource::Recent;
                }
            }
        }
    }

    let mut list: Vec<Project> = by_key.into_values().collect();
    list.sort_by(|a, b| match (&a.last_opened, &b.last_opened) {
        (Some(x), Some(y)) => y.cmp(x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });
    list
}

fn version_parts(v: &str) -> Vec<u32> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// "5.8" matches the newest installed 5.8.x; a GUID matches `Engine::id` (case- and brace-insensitive).
pub fn resolve_engine<'a>(association: &str, engines: &'a [Engine]) -> Option<&'a Engine> {
    let assoc = association.trim();
    if assoc.is_empty() {
        return None;
    }
    let strip = |s: &str| s.trim_matches(|c| c == '{' || c == '}').to_lowercase();
    if let Some(e) = engines.iter().find(|e| strip(&e.id) == strip(assoc)) {
        return Some(e);
    }
    let prefix = format!("{assoc}.");
    engines
        .iter()
        // Like UE itself: version-style associations only map to launcher installs; source builds use GUIDs.
        .filter(|e| e.source == EngineSource::Launcher)
        .filter(|e| e.version == assoc || e.version.starts_with(&prefix))
        .max_by_key(|e| version_parts(&e.version))
}

/// The editor exe of the engine installed in `root` (any case or slash style).
pub fn editor_for_engine(engines: &[Engine], root: &Path) -> Option<PathBuf> {
    let want = normalize_path(root);
    engines.iter().find(|e| normalize_path(&e.path) == want).and_then(|e| e.editor_exe.clone())
}

/// Starts the editor with no project, so Unreal shows its own project browser.
pub fn launch_editor(editor_exe: &Path) -> std::io::Result<()> {
    std::process::Command::new(editor_exe).spawn().map(|_| ())
}

/// Starts the editor detached, without waiting.
pub fn launch_project(editor_exe: &Path, uproject: &Path) -> std::io::Result<()> {
    std::process::Command::new(editor_exe).arg(uproject).spawn().map(|_| ())
}
