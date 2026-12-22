//! A catalog of the server as a ZIP archive of its parts folder (plan 3.10, #1071): the export
//! writes the catalog and its parts as a parts folder in memory (`catalog.json`, the part files
//! with their pictures and 3D models, the attached files below `files/`), the import reads such
//! an archive and runs the quality gate over it (`parts_folder::check`).

use crate::auth::sha256_hex;
use crate::storage::catalog_folders::safe_name;
use crate::storage::StoredFile;
use openecraft_core::fsys::{FileSystem, MemoryFs};
use openecraft_core::storage::part_file;
use openecraft_core::store::parts_folder::{self, CATALOG, FILES, PARTS};
use openecraft_core::store::parts_zip;
use openecraft_parts::api::ImportFailure;
use openecraft_parts::portal::Catalog;
use openecraft_parts::quality::Severity;
use openecraft_parts::Part;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

/// The archive of `catalog` with `parts`, dated `date`. `file` gives the content of an
/// attachment by its id; an attachment whose file the server no longer has is left out.
pub fn pack(catalog: &Catalog, mut parts: Vec<Part>, file: &dyn Fn(&str) -> Option<Vec<u8>>, date: &str) -> Result<Vec<u8>, String> {
    let fs = MemoryFs::new();
    let dir = Path::new("/catalog");
    fs.create_dir_all(&dir.join(PARTS)).map_err(|e| e.to_string())?;
    let head = serde_json::json!({ "catalog": Catalog { parts: 0, logo: None, ..catalog.clone() }, "part_links": [] });
    fs.write(&dir.join(CATALOG), &serde_json::to_vec_pretty(&head).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    for part in &mut parts {
        let folder = format!("{FILES}/{}", part_file::stem(&part.number));
        let mut names = BTreeSet::new();
        let mut kept = Vec::new();
        for mut a in std::mem::take(&mut part.attachments) {
            let Some(data) = file(&a.id) else { continue };
            let name = file_name(&a.name, &names);
            names.insert(name.to_lowercase());
            fs.create_dir_all(&dir.join(&folder)).map_err(|e| e.to_string())?;
            fs.write(&dir.join(format!("{folder}/{name}")), &data).map_err(|e| e.to_string())?;
            a.id = format!("{folder}/{name}");
            a.name = name;
            kept.push(a);
        }
        part.attachments = kept;
    }
    // A picture that is no base64 is left out, as in the parts folders of the server.
    parts_folder::update(&fs, dir, &parts, &parts, &[], &|_| String::new())?;
    parts_zip::pack(&fs, dir, date)
}

/// `name` as the name of a file in the folder of a part ([`safe_name`]), and not one of `taken`
/// (in lower case).
fn file_name(name: &str, taken: &BTreeSet<String>) -> String {
    let plain = safe_name(name);
    let (stem, ext) = match plain.rfind('.') {
        Some(i) if i > 0 => (&plain[..i], &plain[i..]),
        _ => (plain.as_str(), ""),
    };
    (1..).map(|n| if n == 1 { plain.clone() } else { format!("{stem} ({n}){ext}") }).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or_default()
}

/// An archive read for an import: its catalog, the parts that passed the gate with the path of
/// their file, the files their attachments name (by the id each attachment now has, the hash of
/// its content), and what the gate refused.
pub struct Unpacked {
    pub catalog: Option<Catalog>,
    pub parts: Vec<(String, Part)>,
    pub files: Vec<StoredFile>,
    pub failed: Vec<ImportFailure>,
}

/// The parts folder of the archive `bytes`, checked by the quality gate: a part with an error is
/// listed in [`Unpacked::failed`] and left out, a file that holds no part is listed. The parts
/// are as their files hold them (the licence of `catalog.json` is the gate's, not stored); a
/// `catalog.json` that names no licence has `licence`, the one of the catalog the parts go into;
/// a part without one is refused only by a server of the shared parts (`shared`).
pub fn unpack(bytes: &[u8], licence: &str, shared: bool) -> Result<Unpacked, String> {
    let folder = parts_zip::unpack(bytes)?;
    folder.default_licence(licence)?;
    let mut failed = Vec::new();
    let mut refused = HashSet::new();
    for f in folder.check(shared).into_iter().filter(|f| f.finding.severity == Severity::Error) {
        if !f.number.is_empty() {
            refused.insert(f.number.clone());
        }
        failed.push(ImportFailure { number: f.number, file: f.file, check: f.finding.check.into(), message: f.finding.message });
    }
    let mut parts = Vec::new();
    let mut files = Vec::new();
    for (rel, mut part) in folder.parts() {
        if refused.contains(&part.number) {
            continue;
        }
        for a in &mut part.attachments {
            if let Some(data) = a.id.starts_with(&format!("{FILES}/")).then(|| folder.file(&a.id)).flatten() {
                a.id = sha256_hex(&data);
                a.size = data.len() as u64;
                files.push(StoredFile { id: a.id.clone(), name: a.name.clone(), data });
            }
        }
        parts.push((rel, part));
    }
    Ok(Unpacked { catalog: folder.catalog(), parts, files, failed })
}

#[cfg(test)]
mod tests;
