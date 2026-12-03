use serde::de::DeserializeOwned;
use std::path::Path;

/// Reads a text file the way UE writes them: UTF-8 (with or without BOM) or UTF-16LE with BOM.
/// UE saves .uproject/.uplugin/.ini as UTF-16LE as soon as the text has non-ANSI characters (æøå).
pub fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&units));
    }
    let rest = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    String::from_utf8(rest.to_vec()).ok()
}

/// `None` on IO, decoding or parse errors.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&read_text(path)?).ok()
}
