//! Epic session JSON in Windows Credential Manager.
//! A credential blob is capped at 2560 bytes, so the JSON is split into
//! chunks: `<user>` holds the chunk count, `<user>.<i>` holds each chunk.

use keyring::Entry;

const SERVICE: &str = "EasyUE";
const USER: &str = "epic-account";
const CHUNK_CHARS: usize = 1000;

pub struct Store {
    service: &'static str,
}

impl Store {
    pub fn new(service: &'static str) -> Self {
        Self { service }
    }

    fn entry(&self, user: &str) -> Option<Entry> {
        Entry::new(self.service, user).ok()
    }

    fn count(&self) -> Option<usize> {
        self.entry(USER)?.get_password().ok()?.parse().ok()
    }

    /// Writes the new chunks and count first, then removes leftover chunks,
    /// so a failure midway never leaves the store empty.
    pub fn save(&self, json: &str) -> Result<(), String> {
        let old = self.count().unwrap_or(0);
        let chars: Vec<char> = json.chars().collect();
        let chunks: Vec<String> = chars.chunks(CHUNK_CHARS).map(|c| c.iter().collect()).collect();
        let err = |_| "Kunne ikke gemme login i Windows Legitimationsoplysninger".to_string();
        for (i, chunk) in chunks.iter().enumerate() {
            let e = self.entry(&format!("{USER}.{i}")).ok_or("keyring utilgængelig")?;
            e.set_password(chunk).map_err(err)?;
        }
        let e = self.entry(USER).ok_or("keyring utilgængelig")?;
        e.set_password(&chunks.len().to_string()).map_err(err)?;
        for i in chunks.len()..old {
            if let Some(e) = self.entry(&format!("{USER}.{i}")) {
                let _ = e.delete_credential();
            }
        }
        Ok(())
    }

    pub fn load(&self) -> Option<String> {
        let n = self.count()?;
        let mut out = String::new();
        for i in 0..n {
            out.push_str(&self.entry(&format!("{USER}.{i}"))?.get_password().ok()?);
        }
        (!out.is_empty()).then_some(out)
    }

    pub fn clear(&self) {
        if let Some(n) = self.count() {
            for i in 0..n {
                if let Some(e) = self.entry(&format!("{USER}.{i}")) {
                    let _ = e.delete_credential();
                }
            }
        }
        if let Some(e) = self.entry(USER) {
            let _ = e.delete_credential();
        }
    }
}

pub fn save(json: &str) -> Result<(), String> {
    Store::new(SERVICE).save(json)
}

pub fn load() -> Option<String> {
    Store::new(SERVICE).load()
}

pub fn clear() {
    Store::new(SERVICE).clear()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clear() {
        let s = Store::new("EasyUE-test");
        s.clear();
        let short = r#"{"account_id":"abc"}"#;
        s.save(short).unwrap();
        assert_eq!(s.load().as_deref(), Some(short));
        // Real sessions carry two long tokens; must survive the per-credential size cap.
        let long: String = format!(r#"{{"t":"{}"}}"#, "x".repeat(6000));
        s.save(&long).unwrap();
        assert_eq!(s.load(), Some(long));
        // Shrinking must not leave stale chunks behind.
        s.save(short).unwrap();
        assert_eq!(s.load().as_deref(), Some(short));
        s.clear();
        assert_eq!(s.load(), None);
    }
}
