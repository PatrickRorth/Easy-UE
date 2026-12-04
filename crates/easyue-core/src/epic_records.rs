//! Epic Games Launcher's own records: `LauncherInstalled.dat` and the
//! `Manifests\*.item` files. Written exactly in Epic's format (tab indent,
//! CRLF, no trailing newline) with unknown fields kept in order.

use crate::model::normalize_path;
use serde::Serialize;
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};

pub const EPIC_BACKUP_KEEP: usize = 10;

/// Epic's JSON text for `v`.
pub fn to_epic_string(v: &Value) -> String {
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    v.serialize(&mut ser).expect("serializing a Value cannot fail");
    String::from_utf8(buf).expect("serde_json writes UTF-8").replace('\n', "\r\n")
}

/// Writes via `<path>.easyue-tmp` + rename, so Epic never sees half a file.
pub fn write_epic_json(path: &Path, v: &Value) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".easyue-tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, to_epic_string(v))?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

pub fn read_json_value(path: &Path) -> io::Result<Value> {
    let text = crate::json::read_text(path).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "could not read the file"))?;
    serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[derive(Debug, Clone, PartialEq)]
pub struct DatEntry {
    pub install_location: PathBuf,
    pub namespace_id: String,
    pub item_id: String,
    pub artifact_id: String,
    pub app_version: String,
    pub app_name: String,
}

fn installation_list(dat: &mut Value) -> &mut Vec<Value> {
    if !dat.is_object() {
        *dat = json!({});
    }
    let obj = dat.as_object_mut().unwrap();
    let l = obj.entry("InstallationList").or_insert_with(|| json!([]));
    if !l.is_array() {
        *l = json!([]);
    }
    l.as_array_mut().unwrap()
}

fn loc_of(e: &Value) -> String {
    normalize_path(Path::new(e["InstallLocation"].as_str().unwrap_or("")))
}

fn same(e: &Value, location: &Path, app_name: &str) -> bool {
    loc_of(e) == normalize_path(location) && e["AppName"].as_str() == Some(app_name)
}

/// Updates the entry with the same (location, AppName), or appends one.
pub fn dat_upsert(dat: &mut Value, e: &DatEntry) {
    let l = installation_list(dat);
    let fields = [
        ("NamespaceId", &e.namespace_id),
        ("ItemId", &e.item_id),
        ("ArtifactId", &e.artifact_id),
        ("AppVersion", &e.app_version),
        ("AppName", &e.app_name),
    ];
    if let Some(found) = l.iter_mut().find(|x| same(x, &e.install_location, &e.app_name)) {
        for (k, v) in fields {
            found[k] = json!(v);
        }
        return;
    }
    let mut m = serde_json::Map::new();
    m.insert("InstallLocation".into(), json!(e.install_location.to_string_lossy()));
    for (k, v) in fields {
        m.insert(k.into(), json!(v));
    }
    l.push(Value::Object(m));
}

pub fn dat_remove(dat: &mut Value, location: &Path, app_name: &str) -> bool {
    let l = installation_list(dat);
    let before = l.len();
    l.retain(|x| !same(x, location, app_name));
    l.len() != before
}

/// Removes entries at the engine or below `<engine>\`. Returns how many.
pub fn dat_remove_under(dat: &mut Value, engine: &Path) -> usize {
    let root = normalize_path(engine);
    let prefix = format!("{root}\\");
    let l = installation_list(dat);
    let before = l.len();
    l.retain(|x| {
        let p = loc_of(x);
        p != root && !p.starts_with(&prefix)
    });
    before - l.len()
}

#[derive(Debug, Clone)]
pub struct ItemFile {
    pub path: PathBuf,
    pub json: Value,
}

impl ItemFile {
    fn s(&self, k: &str) -> String {
        self.json[k].as_str().unwrap_or("").to_string()
    }
    pub fn guid(&self) -> String {
        self.s("InstallationGuid")
    }
    pub fn install_location(&self) -> PathBuf {
        PathBuf::from(self.s("InstallLocation"))
    }
    pub fn app_name(&self) -> String {
        self.s("AppName")
    }
}

/// Every readable `*.item` in `dir` (sorted by file name).
pub fn list_items(dir: &Path) -> Vec<ItemFile> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<ItemFile> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|p| read_json_value(&p).ok().filter(Value::is_object).map(|json| ItemFile { path: p, json }))
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn engine_item<'a>(items: &'a [ItemFile], engine: &Path) -> Option<&'a ItemFile> {
    let want = normalize_path(engine);
    items.iter().find(|i| normalize_path(&i.install_location()) == want && i.app_name().starts_with("UE_"))
}

pub fn plugin_items<'a>(items: &'a [ItemFile], engine_guid: &str) -> Vec<&'a ItemFile> {
    items.iter().filter(|i| !engine_guid.is_empty() && i.json["HostInstallationGuid"].as_str() == Some(engine_guid)).collect()
}

pub fn set_fields(v: &mut Value, fields: &[(&str, Value)]) {
    if let Some(o) = v.as_object_mut() {
        for (k, val) in fields {
            o.insert((*k).to_string(), val.clone());
        }
    }
}

/// 32 uppercase hex characters, like Epic's InstallationGuid.
pub fn new_guid() -> String {
    uuid::Uuid::new_v4().simple().to_string().to_uppercase()
}

pub fn epic_backup_root() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("EasyUE").join("epic-backup")
}

/// Copies the files that exist into `<root>\<YYYYMMDD-HHMMSS-NN>` and keeps
/// only the newest `keep` backups.
pub fn backup_epic(files: &[&Path], root: &Path, keep: usize) -> io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    // Next number after the highest one this second (older ones may already be pruned).
    let next = std::fs::read_dir(root)?
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix(&format!("{stamp}-"))?.parse::<u32>().ok())
        .max()
        .map_or(0, |n| n + 1);
    let dir = root.join(format!("{stamp}-{next:03}"));
    std::fs::create_dir_all(&dir)?;
    for (i, f) in files.iter().enumerate() {
        if f.is_file() {
            let name = f.file_name().map(|n| n.to_owned()).unwrap_or_else(|| format!("file{i}").into());
            std::fs::copy(f, dir.join(name))?;
        }
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(root)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    all.sort();
    let extra = all.len().saturating_sub(keep);
    for old in &all[..extra] {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(dir)
}

/// Removes an engine's `.item`, every plugin `.item` hosted by it and all
/// `.dat` entries at or under it (backup first). Returns the `.dat` count.
pub fn remove_engine_records(paths: &crate::paths::EpicPaths, engine: &Path) -> io::Result<usize> {
    let items = list_items(&paths.manifests_dir);
    let mut doomed: Vec<&ItemFile> = Vec::new();
    if let Some(e) = engine_item(&items, engine) {
        doomed.extend(plugin_items(&items, &e.guid()));
        doomed.push(e);
    }
    let mut files: Vec<&Path> = vec![&paths.launcher_installed];
    files.extend(doomed.iter().map(|i| i.path.as_path()));
    backup_epic(&files, &paths.epic_backup, EPIC_BACKUP_KEEP)?;
    for i in doomed {
        std::fs::remove_file(&i.path)?;
    }
    let mut dat = read_json_value(&paths.launcher_installed)?;
    let n = dat_remove_under(&mut dat, engine);
    write_epic_json(&paths.launcher_installed, &dat)?;
    Ok(n)
}
