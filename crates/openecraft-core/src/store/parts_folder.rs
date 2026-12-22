//! A parts folder (plan 3.10, #1071): one file per part below `parts/`, the library file of the
//! part as a project folder writes it (`library/general/part/SIE/3RT2015-1BB41.json` there,
//! `parts/SIE/3RT2015-1BB41.json` here, [`part_file::stem`]). Beside it its picture
//! (`parts/SIE/3RT2015-1BB41.jpg`), its 3D model (`parts/SIE/3RT2015-1BB41.mesh.json`) and its
//! other files (`files/SIE/3RT2015-1BB41/<name>`); [`read`] puts them into the part in memory,
//! [`write`] takes them out of it. [`check`] is the quality gate over a parts folder: the checks
//! of its files and those of the parts in them ([`check_parts`]).
//!
//! The variants of a part are in the part file of the part, each with only the fields that differ
//! ([`PartRecord`]). [`read`] gives each as a whole part under its own number, [`write`], [`sync`] and
//! [`update`] put it back into the file of its base. The files beside a variant have the names those
//! of a part of its number have; it takes the ones of its base that it has none for. A variant whose
//! base is not in the folder has a file of its own.

use super::layout::{rel_path, walk_listed};
use crate::fsys::FileSystem;
use crate::model::Project;
use crate::storage::canonical::{written, Node};
use crate::storage::{canonical, library, part_file, split};
use openecraft_parts::portal::{Attachment, AttachmentKind};
use openecraft_parts::quality::{check_parts, Finding};
use openecraft_i18n::{tr_const, tr_fmt};
use openecraft_parts::variant::{self, PartRecord};
use openecraft_parts::{base64, natural_cmp, Mesh3d, Part, Shared};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The folder of the part files in a parts folder.
pub const PARTS: &str = "parts";
/// The file of the catalog of a parts folder: `{ catalog, part_links }` as in a bundled catalog.
pub const CATALOG: &str = "catalog.json";
/// The folder of the other files of the parts (datasheets, manuals), a folder per part.
pub const FILES: &str = "files";
/// The picture of a part beside its part file: a JPEG.
const PICTURE: &str = ".jpg";
/// The 3D model of a part beside its part file: the [`Mesh3d`] written by [`canonical`].
const MODEL: &str = ".mesh.json";

/// The checks of the files of a parts folder, beside [`openecraft_parts::quality::CHECKS`].
pub const CHECKS: &[&str] = &["read", "file_name", "canonical", "beside", "clash", "variant", "stray"];

#[derive(Deserialize)]
struct Head {
    #[serde(default)]
    catalog: openecraft_parts::portal::Catalog,
}

/// A finding of [`check`] with the file it is about, relative to the parts folder.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileFinding {
    pub file: String,
    /// The number of the part, empty when the file holds none.
    pub number: String,
    #[serde(flatten)]
    pub finding: Finding,
}

/// The parts of a folder with what [`check`] finds in its files: the file of each part, in the
/// order of their names, and the parts, the files beside them put in.
struct Scan {
    files: Vec<String>,
    parts: Vec<Part>,
    findings: Vec<FileFinding>,
}

/// The files found beside a part.
#[derive(Default)]
struct Found {
    picture: Option<String>,
    model: Option<Shared<Mesh3d>>,
    files: Vec<Attachment>,
}

/// Whether `a` is a file of a parts folder (its id the path in it), not one of a server.
fn in_folder(a: &Attachment) -> bool {
    a.id.strip_prefix(FILES).is_some_and(|rest| rest.starts_with('/'))
}

/// Puts the files `found` beside a part into it. A variant (`base`: the part and the fields its
/// entry names) takes those of its base for the ones its entry does not name.
fn put_in(part: &mut Part, found: Found, base: Option<(&Part, &Map<String, Value>)>) {
    let base_of = |key: &str| base.filter(|(_, entry)| !entry.contains_key(key)).map(|(base, _)| base);
    match (found.picture, base_of("picture")) {
        (Some(picture), _) => part.picture = picture,
        (None, Some(base)) => part.picture.clone_from(&base.picture),
        _ => {}
    }
    match (found.model, base_of("model_3d")) {
        (Some(model), _) => part.model_3d = Some(model),
        (None, Some(base)) => part.model_3d.clone_from(&base.model_3d),
        _ => {}
    }
    let inherited = base_of("attachments").map(|base| base.attachments.iter().filter(|a| in_folder(a)).cloned().collect::<Vec<_>>()).unwrap_or_default();
    for a in found.files.into_iter().chain(inherited) {
        if !part.attachments.iter().any(|b| b.name == a.name) {
            part.attachments.push(a);
        }
    }
}

fn scan(fs: &dyn FileSystem, dir: &Path) -> Scan {
    let listed = |top: &str| -> BTreeMap<String, u64> { walk_listed(fs, &dir.join(top)).into_iter().map(|(path, stat)| (rel_path(dir, &path), stat.len)).collect() };
    let mut beside = listed(PARTS);
    let mut others = listed(FILES);
    let part_files: Vec<String> = beside.keys().filter(|rel| rel.ends_with(".json") && !rel.ends_with(MODEL)).cloned().collect();
    let mut scan = Scan { files: Vec::new(), parts: Vec::new(), findings: Vec::new() };
    let error = |file: &str, check, number: &str, text, args| FileFinding { file: file.into(), number: number.into(), finding: Finding::error(check, text, args) };
    for rel in part_files {
        beside.remove(&rel);
        let bytes = match fs.read(&dir.join(&rel)) {
            Ok(bytes) => bytes,
            Err(e) => {
                scan.findings.push(error(&rel, "read", "", tr_const!("the file cannot be read: {}"), vec![e.to_string()]));
                continue;
            }
        };
        let Ok(mut file) = PartRecord::read(&bytes) else {
            scan.findings.push(error(&rel, "read", "", tr_const!("the file holds no part"), Vec::new()));
            continue;
        };
        let mut variants = Vec::new();
        for (i, entry) in file.entries.iter().enumerate() {
            match file.expand(entry) {
                Ok(variant) => variants.push((variant, entry.clone())),
                Err(e) => scan.findings.push(error(&rel, "variant", &file.part.number, tr_const!("the variant {} of the file cannot be read: {}"), vec![(i + 1).to_string(), e])),
            }
        }
        let mut part = std::mem::take(&mut file.part);
        let number = part.number.clone();
        let expected = format!("{PARTS}/{}.json", part_file::stem(&number));
        if rel != expected {
            scan.findings.push(error(&rel, "file_name", &number, tr_const!("the file of the part '{}' is {}"), vec![number.clone(), expected]));
        }
        // Line ends of Windows are those of a checkout by git with `core.autocrlf`, not of the writer.
        let lf = unix_line_ends(&bytes);
        if serde_json::from_slice::<Node>(&lf).is_ok_and(|node| written(&node) != lf) {
            scan.findings.push(error(&rel, "canonical", &number, tr_const!("the file is not written as a project writes it (one property per line)"), Vec::new()));
        }
        if !part.picture.is_empty() || part.model_3d.is_some() || variants.iter().any(|(_, entry)| variant::BESIDE.iter().any(|key| entry.get(*key).is_some_and(|v| !v.is_null()))) {
            scan.findings.push(error(&rel, "beside", &number, tr_const!("the picture or the 3D model is in the part file: it belongs in a file beside it"), Vec::new()));
        }
        // A part file names no path (plan 3.10, decision 5): an id below `files/` in it is not
        // taken, so no reader opens a path a part file chose (`files/../..`).
        let mut named = false;
        for p in std::iter::once(&mut part).chain(variants.iter_mut().map(|(p, _)| p)) {
            named |= p.attachments.iter().any(in_folder);
            p.attachments.retain(|a| !in_folder(a));
        }
        if named {
            scan.findings.push(error(&rel, "beside", &number, tr_const!("the part file names a file of the folder: the files of a part are found by its folder"), Vec::new()));
        }
        let mut found = |scan: &mut Scan, stem: &str, number: &str| {
            let mut found = Found::default();
            let picture = format!("{stem}{PICTURE}");
            if beside.remove(&picture).is_some() {
                match fs.read(&dir.join(&picture)) {
                    Ok(bytes) => found.picture = Some(base64::encode(&bytes)),
                    Err(e) => scan.findings.push(error(&picture, "read", number, tr_const!("the file cannot be read: {}"), vec![e.to_string()])),
                }
            }
            let model = format!("{stem}{MODEL}");
            if beside.remove(&model).is_some() {
                match fs.read(&dir.join(&model)).map_err(|e| e.to_string()) {
                    // A part whose file name is that of a model (`ACME.K1.mesh` beside `ACME.K1`).
                    Ok(bytes) if PartRecord::read(&bytes).is_ok() => {
                        scan.findings.push(error(&model, "clash", number, tr_const!("the file holds a part but has the name of the 3D model of the part beside it"), Vec::new()));
                    }
                    Ok(bytes) => match serde_json::from_slice::<Mesh3d>(&bytes) {
                        Ok(mesh) => found.model = Some(Shared::new(mesh)),
                        Err(e) => scan.findings.push(error(&model, "read", number, tr_const!("the file is no 3D model: {}"), vec![e.to_string()])),
                    },
                    Err(e) => scan.findings.push(error(&model, "read", number, tr_const!("the file cannot be read: {}"), vec![e])),
                }
            }
            let folder = format!("{FILES}/{}/", &stem[PARTS.len() + 1..]);
            let mine: Vec<String> = others.range(folder.clone()..).take_while(|(rel, _)| rel.starts_with(&folder)).map(|(rel, _)| rel.clone()).collect();
            for rel in mine {
                let size = others.remove(&rel).unwrap_or_default();
                let name = rel[folder.len()..].to_string();
                found.files.push(Attachment { kind: AttachmentKind::guess(&name), id: rel, name, size });
            }
            found
        };
        put_in(&mut part, found(&mut scan, &rel[..rel.len() - ".json".len()], &number), None);
        let (mut ids, mut whole) = (BTreeSet::new(), Vec::new());
        for (mut variant, entry) in variants {
            if !ids.insert(variant.variant.clone()) {
                scan.findings.push(error(&rel, "variant", &variant.number, tr_const!("the file holds the variant ID {} twice"), vec![variant.variant.clone()]));
            }
            let stem = format!("{PARTS}/{}", part_file::stem(&variant.number));
            let files = found(&mut scan, &stem, &variant.number);
            put_in(&mut variant, files, Some((&part, &entry)));
            whole.push(variant);
        }
        for part in std::iter::once(part).chain(whole) {
            scan.files.push(rel.clone());
            scan.parts.push(part);
        }
    }
    for rel in beside.into_keys().chain(others.into_keys()) {
        scan.findings.push(error(&rel, "stray", "", tr_const!("the file belongs to no part (a part file of the same name, or the folder of its files)"), Vec::new()));
    }
    // The licence of the catalog is the one of its parts that name none (plan 3.10, decision 7).
    // A catalog.json that does not read is named, not taken as one without a licence.
    let licence = match fs.read(&dir.join(CATALOG)).map(|bytes| serde_json::from_slice::<Head>(&bytes)) {
        Ok(Ok(head)) => head.catalog.licence,
        Ok(Err(e)) => {
            scan.findings.push(error(CATALOG, "read", "", tr_const!("the catalog cannot be read: {}"), vec![e.to_string()]));
            String::new()
        }
        Err(_) => String::new(),
    };
    for part in scan.parts.iter_mut().filter(|part| part.licence.trim().is_empty()) {
        part.licence = licence.clone();
    }
    // A variant in a file of its own that takes fields from its base, as the versions before wrote it.
    variant::adopt_all(&mut scan.parts);
    scan
}

/// The parts of the parts folder `dir`, the files beside them put in: the picture, the 3D model
/// and an attachment for each of the other files (its `id` the path in the folder). A part
/// without a licence takes the one of `catalog.json`. What cannot be read is left out
/// ([`check`] names it). The variants of a part follow it, each whole.
pub fn read(fs: &dyn FileSystem, dir: &Path) -> Vec<Part> {
    scan(fs, dir).parts
}

/// The licence of the catalog of the parts folder `dir` (`catalog.json`), the one of its parts
/// that name none; empty without one.
pub fn licence(fs: &dyn FileSystem, dir: &Path) -> String {
    fs.read(&dir.join(CATALOG)).ok().and_then(|bytes| serde_json::from_slice::<Head>(&bytes).ok()).map(|head| head.catalog.licence).unwrap_or_default()
}

/// The parts of the part file `rel` (`parts/<prefix>/<rest>.json`) of the parts folder `dir`, the
/// part and its variants, the files beside them put in as [`read`] puts them, and `licence` given to
/// those that name none: one file read without the others (plan 3.10, decision 11). Empty when the
/// file holds no part.
pub fn read_parts(fs: &dyn FileSystem, dir: &Path, rel: &str, licence: &str) -> Vec<Part> {
    read_file(fs, dir, rel, licence, None).into_iter().map(|(part, _)| part).collect()
}

/// The part `number` of [`read_parts`]: the part of the file or one of its variants.
pub fn read_part(fs: &dyn FileSystem, dir: &Path, rel: &str, number: &str, licence: &str) -> Option<Part> {
    read_file(fs, dir, rel, licence, Some(number)).into_iter().map(|(part, _)| part).find(|p| p.number == number)
}

/// [`read_parts`] with the entry of each variant (none for the part itself); `only`: of the
/// variants only the one of this number.
fn read_file(fs: &dyn FileSystem, dir: &Path, rel: &str, licence: &str, only: Option<&str>) -> Vec<(Part, Option<Map<String, Value>>)> {
    let Some(stem) = rel.strip_suffix(".json").filter(|_| !rel.ends_with(MODEL) && rel.starts_with(&format!("{PARTS}/"))) else { return Vec::new() };
    let Some(mut file) = fs.read(&dir.join(rel)).ok().and_then(|bytes| PartRecord::read(&bytes).ok()) else { return Vec::new() };
    let entries: Vec<Map<String, Value>> = std::mem::take(&mut file.entries);
    let variants: Vec<(Part, Map<String, Value>)> = entries
        .into_iter()
        .filter(|entry| only.is_none_or(|number| entry.get("number").and_then(Value::as_str) == Some(number)))
        .filter_map(|entry| Some((file.expand(&entry).ok()?, entry)))
        .collect();
    let mut part = file.part;
    part.attachments.retain(|a| !in_folder(a));
    put_in(&mut part, find_beside(fs, dir, stem), None);
    let mut out = vec![(part, None)];
    for (mut variant, entry) in variants {
        variant.attachments.retain(|a| !in_folder(a));
        let found = find_beside(fs, dir, &format!("{PARTS}/{}", part_file::stem(&variant.number)));
        put_in(&mut variant, found, Some((&out[0].0, &entry)));
        out.push((variant, Some(entry)));
    }
    for (part, _) in &mut out {
        if part.licence.trim().is_empty() {
            part.licence = licence.to_string();
        }
    }
    out
}

/// The files of the parts folder `dir` beside the part whose file has the path `stem`
/// (`parts/<prefix>/<rest>`).
fn find_beside(fs: &dyn FileSystem, dir: &Path, stem: &str) -> Found {
    let picture = fs.read(&dir.join(format!("{stem}{PICTURE}"))).ok().map(|bytes| base64::encode(&bytes));
    let model = fs.read(&dir.join(format!("{stem}{MODEL}"))).ok().filter(|bytes| PartRecord::read(bytes).is_err()).and_then(|bytes| serde_json::from_slice::<Mesh3d>(&bytes).ok()).map(Shared::new);
    let folder = format!("{FILES}/{}/", &stem[PARTS.len() + 1..]);
    let mut listed: Vec<(String, u64)> = walk_listed(fs, &dir.join(&folder)).into_iter().map(|(path, stat)| (rel_path(dir, &path), stat.len)).collect();
    listed.sort();
    let files = listed.into_iter().map(|(rel, size)| {
        let name = rel[folder.len()..].to_string();
        Attachment { kind: AttachmentKind::guess(&name), id: rel, name, size }
    });
    Found { picture, model, files: files.collect() }
}

/// The findings of the parts folder `dir`, file by file: a file that is no part, picture or 3D
/// model (`read`), a part file whose name is not the one of its number (`file_name`) or that is
/// not laid out as [`canonical`] writes it (`canonical`), a picture or 3D model in the part
/// file instead of beside it (`beside`), a part in a file named as a 3D model (`clash`), an entry
/// of a variant that does not read or repeats an ID (`variant`), a file
/// that belongs to no part (`stray`), and the
/// findings of [`check_parts`] over the parts as [`read`] gives them (`shared`: they are parts of
/// the shared catalogs of OpenECraft, which state their licence).
pub fn check(fs: &dyn FileSystem, dir: &Path, shared: bool) -> Vec<FileFinding> {
    let scan = scan(fs, dir);
    let mut out = scan.findings;
    out.extend(check_parts(&scan.parts, shared).into_iter().map(|(i, finding)| FileFinding { file: scan.files[i].clone(), number: scan.parts[i].number.clone(), finding }));
    out
}

/// [`check`] for parts that are in no folder yet (an import, a suggestion on the parts server):
/// the parts written into a parts folder in memory and that folder checked for the errors of
/// its files ([`CHECKS`]), each finding with the index of its part. A part [`write`]
/// refuses is a finding of its own: a picture that is no base64 (`read`), a file that would
/// have the name of a 3D model (`clash`). Fails only when the parts cannot be written together
/// (two parts of the same file).
pub fn check_unwritten(parts: &[Part]) -> Result<Vec<(usize, FileFinding)>, String> {
    let mut out = Vec::new();
    let mut kept = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let file = format!("{PARTS}/{}.json", part_file::stem(&part.number));
        let error = |check, text, args| (i, FileFinding { file: file.clone(), number: part.number.clone(), finding: Finding::error(check, text, args) });
        if taken(std::slice::from_ref(part)).is_err() {
            out.push(error("clash", tr_const!("the file of the part would have the name of a 3D model: {}"), vec![file.clone()]));
        } else if !part.picture.is_empty() && base64::decode(&part.picture).is_none() {
            out.push(error("read", tr_const!("the picture of the part is no base64"), Vec::new()));
        } else {
            kept.push(i);
        }
    }
    let fs = crate::fsys::MemoryFs::new();
    let dir = Path::new("/parts");
    fs.create_dir_all(&dir.join(PARTS)).map_err(|e| e.to_string())?;
    let mine: Vec<Part> = kept.iter().map(|&i| Part { attachments: parts[i].attachments.iter().filter(|a| !in_folder(a)).cloned().collect(), ..parts[i].clone() }).collect();
    write(&fs, dir, &mine)?;
    let by_number: BTreeMap<&str, usize> = kept.iter().map(|&i| (parts[i].number.as_str(), i)).collect();
    for finding in scan(&fs, dir).findings {
        if let Some(&i) = by_number.get(finding.number.as_str()) {
            out.push((i, finding));
        }
    }
    out.sort_by_key(|(i, _)| *i);
    Ok(out)
}

/// `bytes` with each `\r\n` as `\n`.
fn unix_line_ends(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, b) in bytes.iter().enumerate() {
        if *b != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(*b);
        }
    }
    out
}

/// Writes `parts` as a parts folder below `dir`: the library files of the parts as a project
/// folder writes them, a variant in the file of its base when `parts` has it, the picture and the
/// 3D model of each beside its file. The attachments of the folder's own files (`id` below `files/`) are left out of the part file: [`read`]
/// finds them by their folder, so such a file has to be in the part's folder of `dir` already
/// (written by the caller). Refuses parts that would take the same file, a part whose file
/// would have the name of a 3D model (`ACME.K1.MESH`) and an attachment of the folder that is
/// not in it, before it writes anything.
pub fn write(fs: &dyn FileSystem, dir: &Path, parts: &[Part]) -> Result<(), String> {
    for (rel, content) in files_of(fs, dir, parts, true)?.files {
        put(fs, dir, &rel, &content, false)?;
    }
    Ok(())
}

/// What [`sync`] or [`update`] changed in a parts folder: files written and files removed, and
/// the numbers of the parts whose picture was left out ([`update`]: it is no base64).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Synced {
    pub written: usize,
    pub removed: usize,
    pub skipped: Vec<String>,
    /// The part file that holds each part of the files touched, by its number ([`update`]).
    pub homes: BTreeMap<String, String>,
}

/// Makes the parts folder `dir` hold `parts` and no other part: as [`write`], but a file whose
/// content is already there is not written again (line ends `\r\n` of a checkout count as
/// `\n`), each file is written through a temporary file, and the part files, pictures and 3D
/// models of parts not in `parts` (or no longer with a picture or model) are removed.
/// `catalog.json`, `.cache/`, the folders of the other files below `files/` and other files
/// below `parts/` stay.
pub fn sync(fs: &dyn FileSystem, dir: &Path, parts: &[Part]) -> Result<Synced, String> {
    let wanted = files_of(fs, dir, parts, true)?.files;
    let mut synced = Synced::default();
    for (rel, content) in &wanted {
        if !same(fs, &dir.join(rel), content) {
            put(fs, dir, rel, content, true)?;
            synced.written += 1;
        }
    }
    // A picture or model no part wants any more, and a file that holds a part not in `parts`.
    let ours = |rel: &str, path: &Path| rel.ends_with(PICTURE) || rel.ends_with(MODEL) || (rel.ends_with(".json") && fs.read(path).is_ok_and(|bytes| PartRecord::read(&bytes).is_ok()));
    for (path, _) in walk_listed(fs, &dir.join(PARTS)) {
        let rel = rel_path(dir, &path);
        if !wanted.contains_key(&rel) && ours(&rel, &path) {
            fs.remove_file(&path).map_err(|e| e.to_string())?;
            synced.removed += 1;
        }
    }
    Ok(synced)
}

/// Makes the parts folder `dir` take the edits of a list of parts: writes the files of the parts
/// `changed` that differ (as [`sync`]), removes a picture or model a changed part no longer has,
/// and takes out the part numbers `removed`. Other parts stay as they are, also those another
/// program (a `git pull`, a colleague on a share) added or changed since. `all`, the parts the
/// folder is to hold, is checked for clashes before anything is written. A picture that is no base64
/// is left out and named in [`Synced::skipped`].
///
/// A part file is written whole, with every variant it holds: one that is not among `changed` keeps
/// the fields its entry names and takes the others from the changed base. The variants of a part
/// that is removed, or no longer a base, go into files of their own, whole. `was` gives the base
/// whose file held a part so far (empty: a file of its own, or not known). What goes is removed
/// last, once the files written are read back as they should be.
pub fn update(fs: &dyn FileSystem, dir: &Path, all: &[Part], changed: &[Part], removed: &[String], was: &dyn Fn(&str) -> String) -> Result<Synced, String> {
    taken(all)?;
    let by_number: HashMap<&str, &Part> = changed.iter().map(|p| (p.number.as_str(), p)).collect();
    let gone: BTreeSet<&str> = removed.iter().map(String::as_str).filter(|n| !by_number.contains_key(n)).collect();
    // The parts whose files may hold a part that changed.
    let mut touched: BTreeSet<String> = BTreeSet::new();
    for number in by_number.keys().chain(&gone) {
        touched.insert(number.to_string());
        touched.insert(was(number));
    }
    touched.extend(changed.iter().filter(|p| p.is_variant()).map(|p| p.variant_of.clone()));
    touched.remove("");
    let mut now: Vec<Part> = Vec::new();
    let mut held_numbers: BTreeSet<String> = BTreeSet::new();
    let mut numbers: BTreeSet<String> = touched.clone();
    // The bases whose file does not read: what it holds is not known, so it stays.
    let mut unread: BTreeSet<&str> = BTreeSet::new();
    for base in &touched {
        let rel = format!("{PARTS}/{}.json", part_file::stem(base));
        let Ok(bytes) = fs.read(&dir.join(&rel)) else { continue };
        let file = match PartRecord::read(&bytes).and_then(|file| file.variants().map(|variants| (file, variants))) {
            Ok((file, variants)) => {
                numbers.extend(variants.into_iter().map(|p| p.number));
                file
            }
            Err(e) if keeps(&bytes) => return Err(tr_fmt!("{} is not written: it holds variants or a newer format that cannot be read ({})", rel, e)),
            Err(_) => {
                unread.insert(base.as_str());
                continue;
            }
        };
        let own = file.part.number.as_str();
        // The file of a part without variants that is written or removed: nothing of it stays.
        if file.entries.is_empty() && (by_number.contains_key(own) || gone.contains(own)) {
            continue;
        }
        let held = read_file(fs, dir, &rel, "", None);
        let Some((old, _)) = held.first().cloned() else { continue };
        for (part, entry) in held {
            if by_number.contains_key(part.number.as_str()) || gone.contains(part.number.as_str()) || !held_numbers.insert(part.number.clone()) {
                continue;
            }
            now.push(match (&entry, by_number.get(old.number.as_str())) {
                (Some(entry), Some(new)) => variant::follow(&old, new, &part, &|key| entry.contains_key(key)),
                _ => part,
            });
        }
    }
    now.extend(changed.iter().cloned());
    let planned = files_of(fs, dir, &now, false)?;
    let mut synced = Synced { skipped: planned.skipped, homes: planned.homes, ..Synced::default() };
    for (rel, content) in &planned.files {
        if !same(fs, &dir.join(rel), content) {
            put(fs, dir, rel, content, true)?;
            synced.written += 1;
        }
    }
    let mut obsolete = Vec::new();
    let mut moved = false;
    for number in &numbers {
        if unread.contains(number.as_str()) && !by_number.contains_key(number.as_str()) && !gone.contains(number.as_str()) {
            continue;
        }
        let stem = format!("{PARTS}/{}", part_file::stem(number));
        for (rel, picture) in [(format!("{stem}.json"), false), (format!("{stem}{PICTURE}"), true), (format!("{stem}{MODEL}"), true)] {
            // A file of its own beside the entry of a variant nobody changed (a merge) is not known to be old.
            let other = !picture && !touched.contains(number);
            if !planned.files.contains_key(&rel) && !other && !(picture && synced.skipped.contains(number)) && fs.is_file(&dir.join(&rel)) {
                moved |= synced.homes.contains_key(number);
                obsolete.push(rel);
            }
        }
    }
    // A part that goes into another file is removed from its old one once that file reads back as written.
    if moved {
        if let Some((rel, _)) = planned.files.iter().find(|(rel, content)| !same(fs, &dir.join(rel), content)) {
            return Err(tr_fmt!("{} did not come back as it was written: nothing was removed", rel));
        }
    }
    for rel in obsolete {
        fs.remove_file(&dir.join(&rel)).map_err(|e| e.to_string())?;
        synced.removed += 1;
    }
    Ok(synced)
}

/// Whether the part file `bytes`, which does not read, holds variants or is of a newer format: it
/// is never written over. A file that is no JSON (a merge left its markers in it) and names variants
/// is kept too.
fn keeps(bytes: &[u8]) -> bool {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Head {
        format: u32,
        variants: Vec<Value>,
    }
    match serde_json::from_slice::<Head>(bytes) {
        Ok(head) => head.format >= variant::FILE_FORMAT || !head.variants.is_empty(),
        Err(_) => bytes.windows(10).any(|w| w == b"\"variants\""),
    }
}

/// Whether the file `path` holds `content`, its line ends `\r\n` taken as `\n`.
fn same(fs: &dyn FileSystem, path: &Path, content: &[u8]) -> bool {
    fs.read(path).is_ok_and(|old| old == content || unix_line_ends(&old) == content)
}

fn put(fs: &dyn FileSystem, dir: &Path, rel: &str, content: &[u8], atomic: bool) -> Result<(), String> {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if atomic { fs.write_atomic(&path, content) } else { fs.write(&path, content) }.map_err(|e| e.to_string())
}

/// Refuses parts that would take the same file, or a part whose file would have the name of a 3D
/// model, so that no part's file is written over another's, also where case is ignored (a number
/// with a lower-case letter gets a hash in its name: `ACME.K1.MESH`).
fn taken(parts: &[Part]) -> Result<(), String> {
    let mut taken: BTreeMap<String, &str> = BTreeMap::new();
    for part in parts {
        let stem = format!("{PARTS}/{}", part_file::stem(&part.number));
        if stem.to_lowercase().ends_with(".mesh") {
            return Err(tr_fmt!("the file of the part '{}' would have the name of a 3D model ({})", part.number, format!("{stem}.json")));
        }
        for file in [format!("{stem}.json"), format!("{stem}{PICTURE}"), format!("{stem}{MODEL}")] {
            if let Some(other) = taken.insert(file.to_lowercase(), &part.number) {
                return Err(tr_fmt!("the parts '{}' and '{}' would have the same file {}", other, part.number, file));
            }
        }
    }
    Ok(())
}

/// What [`files_of`] makes of a list of parts.
struct Planned {
    /// The files by their path in the folder.
    files: crate::storage::Files,
    /// The numbers of the parts whose picture was left out.
    skipped: Vec<String>,
    /// The part file of each part by its number.
    homes: BTreeMap<String, String>,
}

/// The files of `parts` in the parts folder `dir`, by their path in it: part files, pictures and
/// models ([`write`] tells what it refuses). A variant whose base is in `parts` goes into the file
/// of the base; one that would not come back from there as it is gets a file of its own. A picture
/// that is no base64 is an error when `strict`, else left out and the number of its part given back.
fn files_of(fs: &dyn FileSystem, dir: &Path, parts: &[Part], strict: bool) -> Result<Planned, String> {
    taken(parts)?;
    let mut out = Planned { files: crate::storage::Files::new(), skipped: Vec::new(), homes: BTreeMap::new() };
    let folder_of = |number: &str| format!("{FILES}/{}/", part_file::stem(number));
    for part in parts {
        // Left out of the part file, a file of the folder that is not in the part's folder would
        // be lost: read finds the files of a part only there, or in that of its base.
        let folder = folder_of(&part.number);
        let base = folder_of(&part.variant_of);
        for a in part.attachments.iter().filter(|a| in_folder(a)) {
            let known = a.id.starts_with(&folder) || (part.is_variant() && a.id.starts_with(&base));
            if !known || a.id.contains("..") || !fs.exists(&dir.join(&a.id)) {
                return Err(tr_fmt!("the file {} of the part '{}' is not in its folder {} of the parts folder", a.id, part.number, folder));
            }
        }
    }
    // The parts that can hold variants, and the variants of each.
    let bases: HashMap<&str, &Part> = parts.iter().filter(|p| p.variant_of.is_empty()).map(|p| (p.number.as_str(), p)).collect();
    let mut variants: BTreeMap<&str, Vec<Entry>> = BTreeMap::new();
    let mut alone: Vec<Part> = Vec::with_capacity(parts.len());
    for part in parts {
        let base = part.is_variant().then(|| bases.get(part.variant_of.as_str()).copied()).flatten();
        let entry = base.map(|base| Entry::of(base, part)).transpose()?;
        // The files of the base a variant that does not take all of them has get into its own folder.
        if part.is_variant() && !entry.as_ref().is_some_and(|e| e.inherits_files) {
            let (own, theirs) = (folder_of(&part.number), folder_of(&part.variant_of));
            for a in part.attachments.iter().filter(|a| in_folder(a) && !a.id.starts_with(&own)) {
                let bytes = fs.read(&dir.join(&a.id)).map_err(|e| format!("{}: {e}", a.id))?;
                out.files.insert(format!("{own}{}", &a.id[theirs.len()..]), bytes);
            }
        }
        match entry {
            Some(entry) => variants.entry(part.variant_of.as_str()).or_default().push(entry),
            None => alone.push(bare(part)),
        }
    }
    let mut files = library_files(&alone)?;
    let mut refused = Vec::new();
    for (base, entries) in &mut variants {
        entries.sort_by(|a, b| natural_cmp(&a.part.variant, &b.part.variant).then_with(|| a.part.number.cmp(&b.part.number)));
        let rel = format!("{PARTS}/{}.json", part_file::stem(base));
        let Some(content) = files.get(&rel) else { return Err(tr_fmt!("the part '{}' cannot be written", base)) };
        let mut written = with_variants(content, entries)?;
        // What does not come back from the file as it is stays out of it.
        let back = PartRecord::read(&written)?;
        let (kept, lost): (Vec<Entry>, Vec<Entry>) = std::mem::take(entries).into_iter().zip(&back.entries).map(|(entry, map)| (back.expand(map).is_ok_and(|p| p == entry.part), entry)).fold(Default::default(), |(mut kept, mut lost), (same, entry)| {
            if same { &mut kept } else { &mut lost }.push(entry);
            (kept, lost)
        });
        if !lost.is_empty() {
            written = if kept.is_empty() { content.clone() } else { with_variants(content, &kept)? };
            refused.extend(lost.into_iter().map(|entry| entry.part));
        }
        out.homes.extend(kept.iter().map(|entry| (entry.part.number.clone(), rel.clone())));
        files.insert(rel, written);
        *entries = kept;
    }
    files.extend(library_files(&refused)?);
    out.homes.extend(alone.iter().chain(&refused).map(|p| (p.number.clone(), format!("{PARTS}/{}.json", part_file::stem(&p.number)))));
    out.files.extend(files);
    // The pictures and models: a variant in the file of its base only has the ones that are not those of the base.
    let inside: HashMap<&str, &Part> = variants.iter().flat_map(|(base, entries)| entries.iter().map(|e| (e.part.number.as_str(), bases[base]))).collect();
    for part in parts {
        let stem = format!("{PARTS}/{}", part_file::stem(&part.number));
        let base = inside.get(part.number.as_str());
        if !part.picture.is_empty() && base.is_none_or(|base| base.picture != part.picture) {
            match base64::decode(&part.picture) {
                Some(bytes) => {
                    out.files.insert(format!("{stem}{PICTURE}"), bytes);
                }
                None if strict => return Err(tr_fmt!("the picture of the part '{}' is no base64", part.number)),
                None => out.skipped.push(part.number.clone()),
            }
        }
        if let Some(mesh) = part.model_3d.as_ref().filter(|_| base.is_none_or(|base| base.model_3d != part.model_3d)) {
            out.files.insert(format!("{stem}{MODEL}"), canonical(&**mesh)?);
        }
    }
    Ok(out)
}

/// `part` as its part file holds it: without the files beside it.
fn bare(part: &Part) -> Part {
    let mut part = part.clone();
    part.picture.clear();
    part.model_3d = None;
    part.attachments.retain(|a| !in_folder(a));
    part
}

/// The part files of `parts` ([`bare`]) by their path in a parts folder.
fn library_files(parts: &[Part]) -> Result<crate::storage::Files, String> {
    let mut out = crate::storage::Files::new();
    if parts.is_empty() {
        return Ok(out);
    }
    let prj = Project { parts: parts.to_vec(), ..Default::default() };
    let mut split_files = split(&prj)?;
    library::extract(&mut split_files)?;
    let from = library::part_dir();
    for (rel, content) in split_files {
        if rel.starts_with(from.as_str()) && rel.ends_with(".json") && PartRecord::read(&content).is_ok() {
            out.insert(format!("{PARTS}/{}", &rel[from.len()..]), content);
        }
    }
    Ok(out)
}

/// A variant as the file of its base holds it.
struct Entry {
    /// The variant, [`bare`].
    part: Part,
    /// Its ID, its number and the fields that differ, in the order a part file has them.
    fields: Vec<(String, Node)>,
    /// It has the files in the folder of its base, all of them.
    inherits_files: bool,
}

impl Entry {
    fn of(base: &Part, part: &Part) -> Result<Entry, String> {
        let fields = |part: &Part| -> Result<Vec<(String, Node)>, String> {
            match serde_json::from_slice::<Node>(&canonical(part)?).map_err(|e| e.to_string())? {
                Node::Map(fields) => Ok(fields),
                _ => Err(tr_fmt!("the part '{}' cannot be written", part.number)),
            }
        };
        let own = bare(part);
        let (theirs, mine) = (fields(&bare(base))?, fields(&own)?);
        let null = || Node::Value(Value::Null);
        let find = |list: &[(String, Node)], key: &str| list.iter().find(|(k, _)| k == key).map(|(_, value)| value.clone());
        let mut out = vec![("variant".to_string(), Node::Value(part.variant.clone().into())), ("number".to_string(), Node::Value(part.number.clone().into()))];
        for (key, value) in &mine {
            let named = ["variant", "number", "variant_of"].contains(&key.as_str());
            if !named && (variant::OWN.contains(&key.as_str()) || find(&theirs, key).as_ref() != Some(value)) {
                out.push((key.clone(), value.clone()));
            }
        }
        // A field left out at its default that the base has.
        for (key, _) in &theirs {
            if !variant::OWN.contains(&key.as_str()) && find(&mine, key).is_none() {
                out.push((key.clone(), null()));
            }
        }
        if part.picture.is_empty() && !base.picture.is_empty() {
            out.push(("picture".into(), null()));
        }
        if part.model_3d.is_none() && base.model_3d.is_some() {
            out.push(("model_3d".into(), null()));
        }
        let folder = format!("{FILES}/{}/", part_file::stem(&base.number));
        let taken = |p: &Part| -> BTreeSet<String> { p.attachments.iter().filter(|a| a.id.starts_with(&folder)).map(|a| a.id.clone()).collect() };
        let inherits_files = own.attachments == bare(base).attachments && taken(part) == taken(base);
        if !inherits_files && find(&out, "attachments").is_none() {
            out.push(("attachments".into(), find(&mine, "attachments").unwrap_or_else(null)));
        }
        Ok(Entry { part: own, fields: out, inherits_files })
    }
}

/// The part file `content` with the variants `entries`.
fn with_variants(content: &[u8], entries: &[Entry]) -> Result<Vec<u8>, String> {
    let Node::Map(mut file) = serde_json::from_slice::<Node>(content).map_err(|e| e.to_string())? else { return Err(openecraft_i18n::tr("the file holds no part").into()) };
    for (key, value) in &mut file {
        if key == "format" {
            *value = Node::Value(variant::FILE_FORMAT.into());
        }
    }
    file.push(("variants".into(), Node::List(entries.iter().map(|entry| Node::Map(entry.fields.clone())).collect())));
    Ok(written(&Node::Map(file)))
}

#[cfg(test)]
mod tests;
