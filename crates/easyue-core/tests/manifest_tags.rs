use easyue_core::manifest_tags::*;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;

fn fstring(out: &mut Vec<u8>, s: &str) {
    if s.is_ascii() {
        out.extend(((s.len() + 1) as i32).to_le_bytes());
        out.extend(s.as_bytes());
        out.push(0);
    } else {
        let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
        out.extend((-(u.len() as i32)).to_le_bytes());
        for c in u {
            out.extend(c.to_le_bytes());
        }
    }
}

/// Minimal binary manifest: empty meta, empty chunk list, file section.
fn build_manifest(files: &[(&str, &[&str])], zlib: bool) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend(4u32.to_le_bytes()); // meta: size only
    body.extend(4u32.to_le_bytes()); // chunk list: size only
    let mut fs = Vec::new();
    fs.push(0u8); // version
    fs.extend((files.len() as u32).to_le_bytes());
    for (n, _) in files {
        fstring(&mut fs, n);
    }
    for _ in files {
        fstring(&mut fs, "");
    }
    for _ in files {
        fs.extend([0u8; 20]);
    }
    for _ in files {
        fs.push(0);
    }
    for (_, tags) in files {
        fs.extend((tags.len() as u32).to_le_bytes());
        for t in *tags {
            fstring(&mut fs, t);
        }
    }
    body.extend(((fs.len() + 4) as u32).to_le_bytes());
    body.extend(fs);

    let data_size = body.len() as u32;
    let stored = if zlib {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&body).unwrap();
        e.finish().unwrap()
    } else {
        body
    };
    let header_size = 41u32;
    let mut out = Vec::new();
    out.extend(0x44BEC00Cu32.to_le_bytes());
    out.extend(header_size.to_le_bytes());
    out.extend(data_size.to_le_bytes());
    out.extend((stored.len() as u32).to_le_bytes());
    out.extend([0u8; 20]);
    out.push(if zlib { 1 } else { 0 });
    out.extend([0u8; 4]); // version field, padding to header_size
    out.extend(stored);
    out
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn reads_tags_uncompressed_and_zlib() {
    for z in [false, true] {
        let raw = build_manifest(&[("Engine/a.dll", &[]), ("Engine/b.pdb", &["editor_symbols"]), ("Engine/c", &["platform_Linux", "editor_symbols"])], z);
        let t = read_file_tags(&raw).unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(t["Engine/a.dll"], Vec::<String>::new());
        assert_eq!(t["Engine/c"], vec!["platform_Linux", "editor_symbols"]);
    }
}

#[test]
fn rejects_json_and_truncated() {
    assert_eq!(read_file_tags(b"{\"ManifestFileVersion\":1}"), Err(ManifestError::NotBinary));
    let raw = build_manifest(&[("a", &["x"])], false);
    assert_eq!(read_file_tags(&raw[..raw.len() - 3]), Err(ManifestError::Truncated));
    assert_eq!(read_file_tags(&raw[..10]), Err(ManifestError::Truncated));
}

#[test]
fn utf16_names_are_read() {
    let raw = build_manifest(&[("Engine/æø.txt", &["templates"])], false);
    let t = read_file_tags(&raw).unwrap();
    assert_eq!(t["Engine/æø.txt"], vec!["templates"]);
}

#[test]
fn wanted_rules() {
    let c = set(&["templates"]);
    assert!(wanted(&[], &c));
    assert!(wanted(&["platform_Linux".into(), "templates".into()], &c));
    assert!(!wanted(&["platform_Linux".into()], &c));
}

#[test]
fn chosen_tags_uses_50_percent_of_single_tag_files() {
    let mut f: HashMap<String, Vec<String>> = HashMap::new();
    for i in 0..4 {
        f.insert(format!("s{i}"), vec!["editor_symbols".into()]);
        f.insert(format!("i{i}"), vec!["platform_IOS".into()]);
    }
    f.insert("both".into(), vec!["platform_IOS".into(), "editor_symbols".into()]);
    f.insert("none".into(), vec![]);
    let present = ["s0", "s1", "i0", "both", "none"];
    let c = chosen_tags(&f, |n| present.contains(&n));
    assert_eq!(c, set(&["editor_symbols"]));
}

#[test]
fn part_labels_in_both_languages() {
    assert_eq!(part_label("templates", true), "Skabeloner og startindhold");
    assert_eq!(part_label("editor_symbols", true), "Debug-symboler (stor)");
    assert_eq!(part_label("starter_content", true), "Startindhold");
    assert_eq!(part_label("templates", false), "Templates and starter content");
    assert_eq!(part_label("engine_source", false), "Engine source code");
    assert_eq!(part_label("editor_symbols", false), "Debugging symbols (large)");
    assert_eq!(part_label("platform_VOS", false), "visionOS");
    assert_eq!(part_label("weird_tag", true), "weird_tag");
}

#[test]
#[ignore]
fn real_ue58_manifest() {
    let root = std::path::Path::new(r"F:\UE_5.8");
    let raw = std::fs::read(root.join(".egstore").join("CA2AEA8F2FE571A7FF17B995E740E32A.manifest")).unwrap();
    let t = read_file_tags(&raw).unwrap();
    assert_eq!(t.len(), 355_818);
    let c = chosen_tags(&t, |n| root.join(n).exists());
    assert_eq!(c, set(&["editor_symbols", "engine_source", "metahuman_content", "templates"]));
    let off: Vec<&String> = t.iter().filter(|(n, tg)| wanted(tg, &c) != root.join(n).exists()).map(|(n, _)| n).collect();
    let linux_sym = t.iter().filter(|(_, tg)| tg.iter().any(|x| x == "platform_Linux") && tg.iter().any(|x| x == "editor_symbols")).count();
    let linux_sym_on_disk = t.iter().filter(|(n, tg)| tg.iter().any(|x| x == "platform_Linux") && tg.iter().any(|x| x == "editor_symbols") && root.join(n).exists()).count();
    println!("off={} linux+symbols={} on disk={}", off.len(), linux_sym, linux_sym_on_disk);
    for n in off.iter().take(10) {
        println!("  off: {n} {:?}", t[*n]);
    }
    assert!(off.len() < 50, "{} filer afviger", off.len());
}
