//! What the user has already been told about (`%APPDATA%\EasyUE\seen.json`),
//! notification text and the 6-hour due rule. Pure apart from load/save.

use crate::json::read_json;
use crate::model::{CheckResult, LibraryItem};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Seen {
    pub library_known: Vec<String>,
    pub notified: Vec<String>,
    pub last_check: Option<DateTime<Utc>>,
    pub login_nag_sent: bool,
    /// Epic account the state belongs to.
    pub account_id: Option<String>,
}

/// `%APPDATA%\EasyUE\seen.json`
pub fn default_path() -> PathBuf {
    crate::settings::default_path().with_file_name("seen.json")
}

impl Seen {
    /// Missing or broken file gives the default (treated as a first check).
    pub fn load(path: &Path) -> Seen {
        read_json(path).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::write(path, json)
    }

    /// Library items not seen before. Empty until a baseline exists.
    pub fn new_purchases(&self, library: &[LibraryItem]) -> Vec<LibraryItem> {
        if self.library_known.is_empty() {
            return Vec::new();
        }
        let known: HashSet<&str> = self.library_known.iter().map(String::as_str).collect();
        library.iter().filter(|i| !known.contains(i.asset_id.as_str())).cloned().collect()
    }

    /// Labels to notify for this result. Remembers what was notified and
    /// forgets keys that are gone, so a later build notifies again.
    pub fn apply_check(&mut self, r: &CheckResult) -> Vec<String> {
        if self.library_known.is_empty() {
            self.library_known = ids(&r.library);
        }
        let current = notification_items(r, &self.new_purchases(&r.library));
        let notified: HashSet<&str> = self.notified.iter().map(String::as_str).collect();
        let labels = current.iter().filter(|(k, _)| !notified.contains(k.as_str())).map(|(_, l)| l.clone()).collect();
        self.notified = current.into_iter().map(|(k, _)| k).collect();
        labels
    }

    /// A different Epic account starts from scratch (its library becomes the
    /// new baseline on the next check).
    pub fn set_account(&mut self, account_id: &str) {
        if self.account_id.as_deref() != Some(account_id) {
            self.library_known.clear();
            self.notified.clear();
            self.account_id = Some(account_id.to_string());
        }
    }

    pub fn dismiss_purchases(&mut self, library: &[LibraryItem]) {
        self.library_known = ids(library);
    }
}

fn ids(library: &[LibraryItem]) -> Vec<String> {
    library.iter().map(|i| i.asset_id.clone()).collect()
}

/// (key, label) for everything worth a notification: engines, new engines, plugins, purchases.
pub fn notification_items(r: &CheckResult, new_purchases: &[LibraryItem]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in &r.engines {
        out.push((format!("engine:{}:{}", e.app_name, e.latest_cl), format!("UE {}", e.latest_version)));
    }
    for n in &r.new_engines {
        let label = match crate::engine_updates::engine_version(&n.app_name) {
            Some((major, minor)) => format!("Ny motor: UE {major}.{minor}"),
            None => format!("Ny motor: {}", n.app_name),
        };
        out.push((format!("newengine:{}", n.app_name), label));
    }
    for p in &r.plugins {
        out.push((format!("plugin:{}:{}", p.artifact_id, p.latest_cl), p.title.clone()));
    }
    for i in new_purchases {
        out.push((format!("purchase:{}", i.asset_id), i.title.clone()));
    }
    out
}

/// (title, body) or None when there is nothing to say.
pub fn notification_text(labels: &[String]) -> Option<(String, String)> {
    let n = labels.len();
    if n == 0 {
        return None;
    }
    let title = if n == 1 { "EasyUE: 1 ny opdatering".to_string() } else { format!("EasyUE: {n} nye opdateringer") };
    let mut body = labels.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if n > 3 {
        body.push_str(&format!(" og {} mere", n - 3));
    }
    Some((title, body))
}

/// Failures in a row that get a retry on the next 15-minute tick, before the
/// normal 6-hour rhythm resumes (Wi-Fi is often not back right after wake).
pub const QUICK_RETRIES: u32 = 3;

/// Scheduler rule: due by the 6-hour rule, or a quick retry after a failure.
pub fn should_check(last: Option<DateTime<Utc>>, now: DateTime<Utc>, failures_in_row: u32) -> bool {
    is_due(last, now) || (1..=QUICK_RETRIES).contains(&failures_in_row)
}

/// A check is due when none has run, or 6 hours of wall-clock time have passed.
pub fn is_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_none_or(|l| now - l >= Duration::hours(6))
}
