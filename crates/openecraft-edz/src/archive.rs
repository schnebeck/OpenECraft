//! Reading the archive and assigning its files to the parts.

use openecraft_parts::portal::AttachmentKind;
use openecraft_parts::xml::{self, Element};
use openecraft_parts::Part;
use sevenz_rust2::{ArchiveReader, Password};
use std::io::{Cursor, Read};

/// A file of the archive that belongs to a part.
#[derive(Clone, Debug, PartialEq)]
pub struct EdzFile {
    /// Part number.
    pub part: String,
    /// File name without folders.
    pub name: String,
    pub kind: AttachmentKind,
    pub data: Vec<u8>,
}

/// The content of an EDZ file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edz {
    pub parts: Vec<Part>,
    pub files: Vec<EdzFile>,
}

/// The bytes are an EDZ file: a 7-Zip archive, or a ZIP archive with a `manifest.xml`
/// and the parts XML below `items/partxml` (as ABB publishes them).
pub fn is_edz(bytes: &[u8]) -> bool {
    bytes.starts_with(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]) || is_zip_edz(bytes)
}

/// A ZIP archive whose central directory names a `manifest.xml` and a parts XML.
fn is_zip_edz(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"PK\x03\x04") || bytes.len() < 22 {
        return false;
    }
    // The end of the central directory, at most a comment of 64 kB from the end.
    let last = bytes.len() - 22;
    let Some(end) = (last.saturating_sub(0xFFFF)..=last).rev().find(|&i| bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]) else { return false };
    let start = u32::from_le_bytes([bytes[end + 16], bytes[end + 17], bytes[end + 18], bytes[end + 19]]) as usize;
    let Some(dir) = bytes.get(start..end) else { return false };
    let has = |name: &[u8]| dir.windows(name.len()).any(|w| w.eq_ignore_ascii_case(name));
    has(b"manifest.xml") && (has(b"items/partxml/") || has(b"items\\partxml\\"))
}

/// Most an archive may unpack to (all files together): more is refused rather than
/// running out of memory on a crafted archive.
pub const MAX_UNPACKED: u64 = 1 << 30;

/// The files of the archive: path (with `/`) and content.
pub(crate) fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    unpack_with_limit(bytes, MAX_UNPACKED)
}

fn unpack_with_limit(bytes: &[u8], limit: u64) -> Result<Vec<(String, Vec<u8>)>, String> {
    if is_zip_edz(bytes) {
        let files = openecraft_core::zip::read_zip(bytes).map_err(|e| format!("not a readable EDZ archive: {e}"))?;
        return Ok(files.into_iter().filter(|(name, _)| !name.ends_with(['/', '\\'])).map(|(name, data)| (name.replace('\\', "/"), data)).collect());
    }
    let mut reader = ArchiveReader::new(Cursor::new(bytes), Password::empty()).map_err(|e| format!("not a readable EDZ archive: {e}"))?;
    let mut files = Vec::new();
    let mut left = limit;
    let mut too_large = false;
    reader
        .for_each_entries(|entry, data| {
            let mut buf = Vec::new();
            Read::take(&mut *data, left + 1).read_to_end(&mut buf)?;
            if buf.len() as u64 > left {
                too_large = true;
                return Ok(false);
            }
            left -= buf.len() as u64;
            if !entry.is_directory() {
                files.push((entry.name().replace('\\', "/"), buf));
            }
            Ok(true)
        })
        .map_err(|e| format!("not a readable EDZ archive: {e}"))?;
    if too_large {
        return Err(format!("the EDZ archive unpacks to more than {} MB", limit >> 20));
    }
    Ok(files)
}

/// EDZ archives of at most this size are read in memory ([`read`]); larger ones are
/// unpacked to a folder ([`unpack_to`]) and read from there in pieces
/// ([`crate::folder::Unpacked`]).
pub const IN_MEMORY: u64 = 256 << 20;

/// Unpacks the EDZ archive `path` into the folder `dest` (created when missing), one file
/// at a time, so that an archive of several gigabytes never is in memory. Refuses entries
/// that would leave the folder and more than `limit` bytes in all. Gives the bytes written.
pub fn unpack_to(path: &std::path::Path, dest: &std::path::Path, limit: u64) -> Result<u64, String> {
    use std::io::Write;
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut head = [0u8; 6];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).map_err(|e| error(&e))?;
    let target = |name: &str| -> Result<std::path::PathBuf, String> {
        let mut out = dest.to_path_buf();
        for part in name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
            if part == ".." || part.contains(':') {
                return Err(format!("the EDZ archive has an entry outside its folder: {name}"));
            }
            out.push(part);
        }
        Ok(out)
    };
    let mut written = 0u64;
    if !head.starts_with(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]) {
        // A ZIP EDZ (ABB) is small enough to read at once; one larger than it may unpack to
        // (`read_zip` stops at `MAX_UNPACKED`) is refused before it is read.
        let most = limit.min(openecraft_core::zip::MAX_UNPACKED as u64);
        if std::fs::metadata(path).map_err(|e| error(&e))?.len() > most {
            return Err(format!("the EDZ archive is larger than {} MB", most >> 20));
        }
        let bytes = std::fs::read(path).map_err(|e| error(&e))?;
        for (name, data) in unpack_with_limit(&bytes, limit)? {
            let out = target(&name)?;
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir).map_err(|e| error(&e))?;
            }
            std::fs::write(&out, &data).map_err(|e| error(&e))?;
            written += data.len() as u64;
        }
        return Ok(written);
    }
    let file = std::fs::File::open(path).map_err(|e| error(&e))?;
    let mut reader = ArchiveReader::new(std::io::BufReader::new(file), Password::empty()).map_err(|e| format!("not a readable EDZ archive: {e}"))?;
    let mut failure = None;
    reader
        .for_each_entries(|entry, data| {
            if entry.is_directory() {
                return Ok(true);
            }
            let result = (|| -> Result<(), String> {
                let out = target(entry.name())?;
                if let Some(dir) = out.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| error(&e))?;
                }
                let mut file = std::io::BufWriter::new(std::fs::File::create(&out).map_err(|e| error(&e))?);
                let mut left = limit.saturating_sub(written);
                let mut buf = vec![0u8; 1 << 16];
                loop {
                    let n = data.read(&mut buf).map_err(|e| format!("not a readable EDZ archive: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    if n as u64 > left {
                        return Err(format!("the EDZ archive unpacks to more than {} MB", limit >> 20));
                    }
                    left -= n as u64;
                    written += n as u64;
                    file.write_all(&buf[..n]).map_err(|e| error(&e))?;
                }
                file.flush().map_err(|e| error(&e))
            })();
            match result {
                Ok(()) => Ok(true),
                Err(e) => {
                    failure = Some(e);
                    Ok(false)
                }
            }
        })
        .map_err(|e| format!("not a readable EDZ archive: {e}"))?;
    failure.map_or(Ok(written), Err)
}

/// Text of an XML file: UTF-16 with byte order mark, UTF-8, otherwise Windows-1252 (as
/// some manufacturers write their parts).
pub fn text(data: &[u8]) -> String {
    match data {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        [0xFE, 0xFF, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>()),
        _ => match std::str::from_utf8(data) {
            Ok(text) => text.to_owned(),
            Err(_) => openecraft_core::charset::windows_1252(data),
        },
    }
}

/// File extensions of EPLAN window macros: `.ema`, and `.ems` as EPLAN 2025 names the
/// macros of the Data Portal.
pub const MACRO_EXTENSIONS: [&str; 2] = ["ema", "ems"];

/// The content is an EPLAN macro (`EplanPxfRoot`), not a project or symbol library export,
/// whatever the name of its file: only its beginning is looked at.
pub fn is_macro(data: &[u8]) -> bool {
    let head = text(&data[..data.len().min(4096)]);
    head.contains("<EplanPxfRoot") && !openecraft_core::symlib::ema::definitions::is_definitions_export(&head)
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Kind of a file by its manifest item type.
fn kind(item_type: &str, name: &str) -> AttachmentKind {
    match item_type {
        "picture" => AttachmentKind::Image,
        // EPLAN macros, not macro libraries of OpenECraft.
        "macro" => AttachmentKind::Other,
        _ => AttachmentKind::guess(name),
    }
}

/// Packages of the manifest: part number and its items (type, path in the archive).
fn manifest(root: &Element) -> Vec<(String, Vec<(String, String)>)> {
    let mut packages = Vec::new();
    root.descendants("package", &mut packages);
    packages
        .into_iter()
        .filter(|p| p.attribute("type") == Some("part"))
        .filter_map(|p| {
            let key = p.attribute("key")?.to_string();
            let mut items = Vec::new();
            p.descendants("item", &mut items);
            let items = items
                .into_iter()
                .filter_map(|i| {
                    let t = i.attribute("type")?;
                    Some((t.to_string(), format!("items/{t}/{}", i.attribute("locator")?.replace('\\', "/"))))
                })
                .collect();
            Some((key, items))
        })
        .collect()
}

/// The part numbers the variants of each part of the parts XML texts get
/// ([`openecraft_parts::variant_numbers`]), by the part's number.
fn variant_numbers(texts: &[String]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for root in texts.iter().filter_map(|t| xml::parse(t.trim_start_matches('\u{feff}')).ok()) {
        let mut found = Vec::new();
        root.descendants("part", &mut found);
        for el in found {
            let Some(partnr) = el.attribute("P_ARTICLE_PARTNR").map(openecraft_parts::language_text) else { continue };
            let i = match out.iter().position(|(n, _)| *n == partnr) {
                Some(i) => i,
                None => {
                    out.push((partnr, Vec::new()));
                    out.len() - 1
                }
            };
            for (_, number) in openecraft_parts::variant_numbers(el) {
                if !number.is_empty() && !out[i].1.contains(&number) {
                    out[i].1.push(number);
                }
            }
        }
    }
    out
}

fn add(out: &mut Vec<EdzFile>, part: &str, item_type: &str, path: &str, data: &[u8]) {
    let name = file_name(path).to_string();
    if !out.iter().any(|f| f.part == part && f.name == name) {
        out.push(EdzFile { part: part.to_string(), kind: kind(item_type, &name), name, data: data.to_vec() });
    }
}

/// Reads an EDZ file: its parts with their files.
pub fn read(bytes: &[u8]) -> Result<Edz, String> {
    read_with_library(bytes,&[])
}

pub(crate) fn read_with_library(bytes: &[u8], mappings: &[openecraft_core::symlib::UserSymbol]) -> Result<Edz,String> {
    let files = unpack(bytes)?;
    let is_xml = |path: &str| path.to_lowercase().ends_with(".xml") && !path.eq_ignore_ascii_case("manifest.xml");
    let texts: Vec<String> = files.iter().filter(|(p, _)| is_xml(p)).map(|(_, d)| text(d)).collect();
    if texts.is_empty() {
        return Err("the EDZ file has no parts".into());
    }
    let mut parts = openecraft_parts::from_eplan_documents(&texts.iter().map(String::as_str).collect::<Vec<_>>())?;
    for p in &mut parts {
        p.migrate_tech_data();
    }
    let packages = files.iter().find(|(p, _)| p.eq_ignore_ascii_case("manifest.xml")).and_then(|(_, d)| xml::parse(&text(d)).ok()).map(|m| manifest(&m)).unwrap_or_default();
    let mut out = Vec::new();
    // The macro items (part, file name): one that is not a macro is reported, not skipped.
    let mut macro_items = Vec::new();
    // A package names its part by the part number; its files belong to every variant of the part
    // (`<part number>-V2`).
    let variants = variant_numbers(&texts);
    for (key, items) in &packages {
        let numbers = variants.iter().find(|(n, _)| n == key).map_or_else(|| vec![key.clone()], |(_, numbers)| numbers.clone());
        for number in numbers.iter().filter(|n| parts.iter().any(|p| &p.number == *n)) {
            for (item_type, path) in items.iter().filter(|(t, _)| t != "partxml") {
                if let Some((_, data)) = files.iter().find(|(p, _)| p.eq_ignore_ascii_case(path)) {
                    add(&mut out, number, item_type, path, data);
                    if item_type == "macro" {
                        macro_items.push((number.clone(), file_name(path).to_string()));
                    }
                }
            }
        }
    }
    // Without a usable manifest the pictures and macros belong to the only part.
    if out.is_empty() && parts.len() == 1 {
        for (path, data) in &files {
            if let Some(item_type) = path.strip_prefix("items/").and_then(|p| p.split_once('/')).map(|(t, _)| t).filter(|t| *t != "partxml") {
                add(&mut out, &parts[0].number, item_type, path, data);
                if item_type == "macro" {
                    macro_items.push((parts[0].number.clone(), file_name(path).to_string()));
                }
            }
        }
    }
    for file in &out {
        if file.kind == AttachmentKind::Image {
            continue;
        }
        let readable = is_macro(&file.data);
        if !readable && !macro_items.iter().any(|(part, name)| *part == file.part && *name == file.name) {
            continue;
        }
        let Some(part) = parts.iter_mut().find(|p| p.number == file.part) else { continue };
        if !readable {
            part.eplan_variants.push(serde_json::json!({"source": file.name, "unreadable": true, "error": "Expected an EPLAN window macro"}).into());
            continue;
        }
        let source = text(&file.data);
        let reference = (file_name(&part.eplan_macro).eq_ignore_ascii_case(&file.name)).then_some(part.eplan_macro.as_str());
        match openecraft_core::symlib::ema::decode_source(&source,reference,mappings) {
            Ok(variants) => part.eplan_variants.extend(variants.iter().map(|v| openecraft_parts::Shared::new(serde_json::json!(v)))),
            Err(error) => part.eplan_variants.push(serde_json::json!({"source": file.name, "error": error}).into()),
        }
        // The 3D macro of a device (x across its front, y up, z towards the front).
        if part.model_3d.is_none() {
            match crate::layout::model(&source) {
                Ok(Some(mesh)) => part.model_3d = Some(mesh.into()),
                Ok(None) => {}
                Err(error) => part.eplan_variants.push(serde_json::json!({"source": file.name, "error": error}).into()),
            }
        }
    }
    for part in &mut parts {
        part.mounting_data.rail = part.effective_rail_mount();
        if let Some(picture) = out.iter().filter(|f| f.part == part.number && f.kind == AttachmentKind::Image).find_map(|f| crate::picture::thumbnail(&f.data)) {
            part.picture = picture;
        }
    }
    Ok(Edz { parts, files: out })
}

/// Imports a parts file: an EDZ archive (its parts without the files), otherwise
/// CSV, JSON, BMEcat or EPLAN parts XML ([`openecraft_parts::import`]).
pub fn import(bytes: &[u8]) -> Result<Vec<Part>, String> {
    if is_edz(bytes) {
        read(bytes).map(|e| e.parts)
    } else {
        openecraft_parts::import(&text(bytes))
    }
}

#[cfg(test)]
mod tests;
