//! Install tags ("optional parts") per file, read straight from Epic's binary
//! manifest. egs-api parses the tags but drops them, so EasyUE reads them here.

use std::collections::{BTreeSet, HashMap};
use std::io::Read;

const MAGIC: u32 = 0x44BE_C00C;

#[derive(Debug, PartialEq)]
pub enum ManifestError {
    NotBinary,
    Truncated,
    Zlib,
}

struct R<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ManifestError> {
        let end = self.p.checked_add(n).ok_or(ManifestError::Truncated)?;
        let s = self.d.get(self.p..end).ok_or(ManifestError::Truncated)?;
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, ManifestError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, ManifestError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn skip(&mut self, n: usize) -> Result<(), ManifestError> {
        self.take(n).map(|_| ())
    }
    fn fstring(&mut self) -> Result<String, ManifestError> {
        let len = self.u32()? as i32;
        if len == 0 {
            return Ok(String::new());
        }
        if len > 0 {
            let s = self.take(len as usize)?;
            Ok(String::from_utf8_lossy(&s[..s.len() - 1]).into_owned())
        } else {
            let n = (len as i64).unsigned_abs() as usize;
            let b = self.take(n.checked_mul(2).ok_or(ManifestError::Truncated)?)?;
            let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Ok(String::from_utf16_lossy(&u[..n - 1]))
        }
    }
}

/// filename -> install tags (empty = always installed).
pub fn read_file_tags(raw: &[u8]) -> Result<HashMap<String, Vec<String>>, ManifestError> {
    if raw.len() < 4 || u32::from_le_bytes(raw[..4].try_into().unwrap()) != MAGIC {
        return Err(ManifestError::NotBinary);
    }
    let mut h = R { d: raw, p: 4 };
    let header_size = h.u32()? as usize;
    let data_size = h.u32()? as usize;
    let compressed_size = h.u32()? as usize;
    h.skip(20)?;
    let stored_as = h.u8()?;
    let stored = raw.get(header_size..).ok_or(ManifestError::Truncated)?;
    let body: Vec<u8> = if stored_as & 1 == 1 {
        let src = stored.get(..compressed_size).ok_or(ManifestError::Truncated)?;
        let mut out = Vec::with_capacity(data_size);
        flate2::read::ZlibDecoder::new(src).read_to_end(&mut out).map_err(|_| ManifestError::Zlib)?;
        out
    } else {
        stored.get(..data_size).ok_or(ManifestError::Truncated)?.to_vec()
    };
    let mut r = R { d: &body, p: 0 };
    let meta = r.u32()? as usize;
    r.skip(meta.checked_sub(4).ok_or(ManifestError::Truncated)?)?;
    let chunks = r.u32()? as usize;
    r.skip(chunks.checked_sub(4).ok_or(ManifestError::Truncated)?)?;
    let _size = r.u32()?;
    let _version = r.u8()?;
    let count = r.u32()? as usize;
    if count > body.len() {
        return Err(ManifestError::Truncated);
    }
    let names = (0..count).map(|_| r.fstring()).collect::<Result<Vec<_>, _>>()?;
    for _ in 0..count {
        r.fstring()?; // symlink targets
    }
    r.skip(20 * count)?; // hashes
    r.skip(count)?; // flags
    let mut out = HashMap::with_capacity(count);
    for n in names {
        let c = r.u32()? as usize;
        if c > body.len() {
            return Err(ManifestError::Truncated);
        }
        let tags = (0..c).map(|_| r.fstring()).collect::<Result<Vec<_>, _>>()?;
        out.insert(n, tags);
    }
    Ok(out)
}

/// A file is installed when it has no tags or any of its tags is chosen.
pub fn wanted(tags: &[String], chosen: &BTreeSet<String>) -> bool {
    tags.is_empty() || tags.iter().any(|t| chosen.contains(t))
}

/// Tags whose single-tag files are at least 50 % present (spec 6.1.9).
pub fn chosen_tags(files: &HashMap<String, Vec<String>>, exists: impl Fn(&str) -> bool) -> BTreeSet<String> {
    let mut count: HashMap<&str, (usize, usize)> = HashMap::new();
    for (name, tags) in files {
        if let [t] = tags.as_slice() {
            let e = count.entry(t.as_str()).or_default();
            e.0 += 1;
            if exists(name) {
                e.1 += 1;
            }
        }
    }
    count.into_iter().filter(|(_, (n, p))| *n > 0 && p * 2 >= *n).map(|(t, _)| t.to_string()).collect()
}

/// Display name for an install tag in English or Danish; unknown tags keep their raw name.
pub fn part_label(tag: &str, danish: bool) -> String {
    let (en, da) = match tag {
        "templates" => ("Templates and starter content", "Skabeloner og startindhold"),
        "engine_source" => ("Engine source code", "Motorens kildekode"),
        "editor_symbols" => ("Debugging symbols (large)", "Debug-symboler (stor)"),
        "starter_content" => ("Starter content", "Startindhold"),
        "metahuman_content" => ("MetaHuman", "MetaHuman"),
        "platform_Android" => ("Android", "Android"),
        "platform_IOS" => ("iOS", "iOS"),
        "platform_Linux" => ("Linux", "Linux"),
        "platform_TVOS" => ("tvOS", "tvOS"),
        "platform_VOS" => ("visionOS", "visionOS"),
        "platform_WinARM64" => ("Windows ARM64", "Windows ARM64"),
        other => (other, other),
    };
    if danish { da } else { en }.to_string()
}
