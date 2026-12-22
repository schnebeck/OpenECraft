//! The parts and catalogs of the server as parts folders, as everywhere else (plan 3.10,
//! decision 12, #1071): one folder per catalog below the folder of the parts (`<parts>/abb/`,
//! `<parts>/_/` for the parts of no catalog), each with its `catalog.json` and one part file per
//! part (`store::parts_folder`). [`FolderBackend`] keeps them and only indexes them: the search
//! fields of every part are kept in memory and in `.cache/` of each folder (`parts_index`), so the
//! server starts without reading the part files whose stamps hold. The database of the other
//! backend keeps what is no part data: accounts, history, files, favorites, libraries,
//! submissions, notes and the revision.
//!
//! The attached files of a part are also written beside it (`files/<prefix>/<rest>/<name>`, as
//! in every parts folder), so that a folder holds whole parts. The database keeps every file as
//! well and serves them by their id: a file removed in the folder by another program loses
//! nothing and stays attached, one it replaced becomes the current file ([`take_in`]), the old one
//! that of the history.
//!
//! Changes other programs make are read at start ([`FolderBackend::refresh`]) and, while the server
//! runs, by the looks of [`super::outside`] ([`FolderBackend::take`]).
//!
//! An existing database with parts is copied into parts folders once ([`attach`]): every part is
//! written, read back and compared before the server uses the folders. The parts stay in the
//! database (so an older server still finds them; a part deleted or removed later is deleted
//! there too); a copy that fails leaves the server on the database and logs why.

use super::outside::{self, Content, Group, Seen};
use super::{model_flags, search_text, slim, Backend, Change, Compaction, Snapshot, StoredFile, Trimmed, HistoryLimit, HAS_3D};
use crate::auth::{sha256_hex, Account};
use openecraft_core::fsys::{FileSystem, Native};
use openecraft_core::storage::part_file;
use openecraft_core::storage::stamps::{self, Stamp};
use openecraft_core::store::parts_folder::{self, CATALOG, FILES, PARTS};
use openecraft_core::store::parts_index::{self, open_index_gone, Beside};
use openecraft_parts::portal::{brief, content, Attachment, Catalog, ChangeKind, Submission};
use openecraft_parts::Part;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

/// The file that makes a folder the parts of a server: written last, after the folders were
/// made (or copied from the database and compared).
pub const MARKER: &str = "parts-server.json";
/// The folder of the parts of no catalog.
const NO_CATALOG: &str = "_";
/// The file system of the folders.
const FS: &Native = &Native;

/// What [`MARKER`] holds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Marker {
    format: String,
    /// The revision of the database the parts were copied from; 0 for a new server.
    revision: u64,
    /// The parts copied.
    parts: usize,
    /// The attached files of the parts are written beside them (servers of an earlier version
    /// get them at their next start, [`FolderBackend::place_files`]).
    files: bool,
}

/// The `catalog.json` of a folder, as a bundled catalog has it.
#[derive(Serialize, Deserialize)]
pub(super) struct CatalogFile {
    pub(super) catalog: Catalog,
    #[serde(default)]
    part_links: Vec<serde_json::Value>,
}

/// What the index keeps of a part file: the part reduced to what a search, a list and the
/// dashboard read ([`lite`]) and its models ([`model_flags`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Indexed {
    stamp: Stamp,
    part: Part,
    models: u8,
    /// Its 3D model is a file beside the part file.
    #[serde(default)]
    mesh: bool,
    /// A variant that names its 3D model in the file of its base: it does not have the base's.
    #[serde(default)]
    own_mesh: bool,
    /// Made from the file in this refresh: its content differs from the one indexed before.
    #[serde(skip)]
    fresh: bool,
}

impl parts_index::Indexed for Indexed {
    const FILE: &'static str = "parts-server-index.json";
    const FORMAT: &'static str = "openecraft.parts-server-index";
    const VERSION: u32 = 2;

    fn of(part: &Part, stamp: Stamp, beside: &Beside) -> Indexed {
        // The 3D model is a file beside the part file.
        let own_mesh = beside.entry.is_some_and(|entry| entry.contains_key("model_3d"));
        let mesh = has_mesh(beside, own_mesh);
        let models = model_flags(part) | if mesh { HAS_3D } else { 0 };
        Indexed { stamp, part: lite(part), models, mesh, own_mesh, fresh: true }
    }

    fn number(&self) -> &str {
        &self.part.number
    }

    fn beside(&mut self, beside: &Beside) {
        let mesh = has_mesh(beside, self.own_mesh);
        if mesh != self.mesh {
            self.mesh = mesh;
            self.models = if mesh { self.models | HAS_3D } else { self.models & !HAS_3D };
        }
    }

    fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    fn set_stamp(&mut self, stamp: Stamp) {
        self.stamp = stamp;
    }
}

/// Whether the 3D model of the part `beside` is a file beside it, or for a variant without one
/// (`own`: it names its own) beside its base.
fn has_mesh(beside: &Beside, own: bool) -> bool {
    let has = |stem: &str| beside.has(&format!("{stem}.mesh.json"));
    has(beside.stem) || (!own && beside.rel.strip_suffix(".json").is_some_and(has))
}

/// What the index keeps of a part: the fields of [`slim`] and those the dashboard and the yes/no
/// filters count (`super::extra`).
fn lite(p: &Part) -> Part {
    Part { attachments: p.attachments.clone(), links: p.links.clone(), datasheet: p.datasheet.clone(), eplan_macro: p.eplan_macro.clone(), ..slim(p) }
}

/// A part of the folders as the index knows it.
#[derive(Clone, Debug)]
struct Loc {
    /// The parts folder (its name below the folder of the parts).
    folder: String,
    /// The part file in it (`parts/SIE/3RT2015-1BB41.json`), for a variant that of its base.
    rel: String,
    /// The hash of the part file as the server last read or wrote it.
    hash: String,
    part: Part,
    models: u8,
}

/// A part file that another program added, changed or removed ([`FolderBackend::refresh`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    pub number: String,
    /// The server knew the part before.
    pub known: bool,
    /// The part now; none when its file is gone.
    pub part: Option<Part>,
    /// The files another program put in the folder of the part, which its attachments now name
    /// by the hash of their content, as every file of the server.
    pub files: Vec<StoredFile>,
}

/// `name` as the name of a file in the folder of a part: no folders, no characters or names a
/// file system refuses (`CON.pdf`, a trailing dot), at most 120 characters.
pub fn safe_name(name: &str) -> String {
    let plain: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let plain = plain.trim().trim_start_matches('.').trim_end_matches(['.', ' ']);
    let mut plain = if plain.is_empty() { "file".to_string() } else { plain.to_string() };
    let stem = plain.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let numbered = (stem.starts_with("com") || stem.starts_with("lpt")) && stem.len() == 4 && stem.ends_with(|c: char| c.is_ascii_digit());
    if ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || numbered {
        plain.insert(0, '_');
    }
    if plain.chars().count() > 120 {
        let ext: String = plain.rfind('.').filter(|&i| i > 0 && plain.len() - i <= 16).map(|i| plain[i..].to_string()).unwrap_or_default();
        let keep = 120 - ext.chars().count();
        plain = plain.chars().take(keep).collect::<String>() + &ext;
        // Cut after a space or a dot, the name would end in one again.
        plain = plain.trim_end_matches(['.', ' ']).to_string();
    }
    plain
}

/// The attachments of a part whose files are written beside it, under their own name: those of
/// the server (an id that is no path), with a [`safe_name`] that no attachment before took in
/// another case. The others are kept by the database alone.
fn mirrored(attachments: &[Attachment]) -> Vec<&Attachment> {
    let mut taken = HashSet::new();
    attachments.iter().filter(|a| !a.id.starts_with(&format!("{FILES}/")) && safe_name(&a.name) == a.name && taken.insert(a.name.to_lowercase())).collect()
}

/// `part` read from the file `parts/<stem>.json` of the parts folder `dir`, with the files another
/// program put beside it, or replaced, taken in: named by the hash of their content, as every file
/// of the server, and given back to be stored. A file larger than the server takes in a request is
/// left out. Fails when a file cannot be read now.
pub(super) fn take_in(dir: &Path, stem: &str, mut part: Part) -> io::Result<(Part, Vec<StoredFile>)> {
    let prefix = format!("{FILES}/");
    let own: HashSet<String> = mirrored(&part.attachments).into_iter().map(|a| a.name.clone()).collect();
    let mut files = Vec::new();
    let mut kept = Vec::new();
    for mut a in std::mem::take(&mut part.attachments) {
        let dropped = a.id.starts_with(&prefix);
        // A file of the folder is where the reader found it: for a variant also the folder of its base.
        let path = if dropped { dir.join(&a.id) } else { dir.join(&prefix).join(stem).join(&a.name) };
        let len = if dropped || own.contains(&a.name) { outside::mark(&path)?.map(|m| m.len) } else { None };
        let junk = dropped && a.name.split('/').any(outside::junk);
        let Some(len) = len.filter(|_| !junk) else {
            // One of the server that is gone from the folder: the database has it.
            if !dropped {
                kept.push(a);
            }
            continue;
        };
        if len > openecraft_parts::api::MAX_BODY as u64 {
            log::warn!("{} is larger than the server takes: not attached", path.display());
            if !dropped {
                kept.push(a);
            }
            continue;
        }
        let data = FS.read(&path)?;
        let id = sha256_hex(&data);
        if a.id != id {
            a.id = id;
            a.size = data.len() as u64;
            files.push(StoredFile { id: a.id.clone(), name: a.name.clone(), data });
        }
        kept.push(a);
    }
    part.attachments = kept;
    Ok((part, files))
}

/// The folder of the attached files of a part in its parts folder (`files/SIE/3RT2015-1BB41`).
fn files_of(number: &str) -> String {
    format!("{FILES}/{}", part_file::stem(number))
}

/// Removes the folder `dir` and the folder above it when they are empty.
fn remove_empty(dir: &Path) {
    if std::fs::remove_dir(dir).is_ok() {
        if let Some(parent) = dir.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// The parts folder of a catalog id: the id in lower case where it is a plain name, otherwise
/// what of it is plain with a hash of the id.
pub fn folder_of(catalog: &str) -> String {
    let id = catalog.trim().to_lowercase();
    if id.is_empty() {
        return NO_CATALOG.into();
    }
    let plain = id.len() <= 64 && id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let reserved = ["con", "prn", "aux", "nul"].contains(&id.as_str()) || ((id.starts_with("com") || id.starts_with("lpt")) && id.len() == 4);
    if plain && !reserved {
        return id;
    }
    let kept: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(40).collect();
    format!("{kept}~{}", &sha256_hex(id.as_bytes())[..8])
}

fn other(e: impl ToString) -> io::Error {
    io::Error::other(e.to_string())
}

/// The parts and catalogs in parts folders below `dir`, the rest in `inner`.
pub struct FolderBackend {
    inner: Box<dyn Backend>,
    dir: PathBuf,
    parts: HashMap<String, Loc>,
    /// The numbers by their lower case.
    lower: HashMap<String, Vec<String>>,
    /// The parts whose files changed while the server was stopped, which the next
    /// [`FolderBackend::refresh`] compares with their history; true where the index of their
    /// folder was built anew (every file of it read anew).
    pending: HashMap<String, bool>,
    /// The numbers of the part files removed while the server was stopped (in the index of
    /// their folder, no longer on disk), which the next refresh gives a `Deleted` entry.
    gone: Vec<String>,
    /// The catalogs by their folder.
    catalogs: BTreeMap<String, Catalog>,
    /// The files of the folders as the server last read or wrote them ([`outside`]).
    seen: Seen,
    /// The other files that hold a part of the index, by its number ([`FolderBackend::take`]).
    twice: HashMap<String, Vec<String>>,
    /// The parts the last [`FolderBackend::take`] dropped from the index.
    undo: Vec<(String, Loc)>,
}

impl FolderBackend {
    /// Opens the parts folders below `dir` (made a server's by [`MARKER`]), bringing their
    /// indexes up to date.
    pub fn open(inner: Box<dyn Backend>, dir: &Path) -> io::Result<FolderBackend> {
        let (parts, catalogs, pending, gone) = scan(dir)?;
        let mut backend = FolderBackend { inner, dir: dir.to_path_buf(), parts, lower: HashMap::new(), pending: pending.into_iter().collect(), gone, catalogs, seen: Seen::new(), twice: HashMap::new(), undo: Vec::new() };
        backend.relist();
        Ok(backend)
    }

    /// Lists the numbers by their lower case again.
    fn relist(&mut self) {
        self.lower.clear();
        for n in self.parts.keys() {
            self.lower.entry(n.to_lowercase()).or_default().push(n.clone());
        }
    }

    /// The part of a known file, read whole.
    fn read(&self, loc: &Loc) -> Option<Part> {
        // The licence of the catalog is not given to the part: the file holds the part as stored.
        let mut part = parts_folder::read_part(FS, &self.dir.join(&loc.folder), &loc.rel, &loc.part.number, "");
        match part.as_mut() {
            // A file another program put beside the part is served once a refresh took it in.
            Some(p) => p.attachments.retain(|a| !a.id.starts_with(&format!("{FILES}/"))),
            None => log::warn!("part file {}/{} cannot be read", loc.folder, loc.rel),
        }
        part
    }

    /// The files of `part` that the database lacks although its attachments name them (a part file
    /// another server wrote, with its files beside it), from the parts folder `folder`.
    fn missing_files(&self, folder: &str, part: &Part, files: &mut Vec<StoredFile>) -> io::Result<()> {
        let known: HashSet<String> = self.parts.get(&part.number).map(|l| l.part.attachments.iter().map(|a| a.id.clone()).collect()).unwrap_or_default();
        for a in mirrored(&part.attachments) {
            if known.contains(&a.id) || files.iter().any(|f| f.id == a.id) || self.inner.file(&a.id)?.is_some() {
                continue;
            }
            if let Ok(data) = FS.read(&self.dir.join(folder).join(files_of(&part.number)).join(&a.name)) {
                if sha256_hex(&data) == a.id {
                    files.push(StoredFile { id: a.id.clone(), name: a.name.clone(), data });
                }
            }
        }
        Ok(())
    }

    /// The part as the server last stored it, none when it was deleted or never stored.
    fn last(&self, number: &str) -> io::Result<Option<Part>> {
        Ok(self.inner.history(number)?.into_iter().next().filter(|s| !matches!(s.entry.change, ChangeKind::Deleted | ChangeKind::Removed)).and_then(|s| s.part))
    }

    /// Writes the attached files of every part beside it that are not there yet (a server of an
    /// earlier version), each read back and compared. Returns the files written and those that
    /// could not be: the database still serves them.
    fn place_files(&self) -> (usize, usize) {
        let (mut written, mut failed) = (0, 0);
        for (number, loc) in &self.parts {
            let dir = self.dir.join(&loc.folder).join(files_of(number));
            for a in mirrored(&loc.part.attachments) {
                let path = dir.join(&a.name);
                if FS.is_file(&path) {
                    continue;
                }
                match self.inner.file(&a.id) {
                    Ok(Some(file)) => match put_file(&path, &file.data) {
                        Ok(()) => written += 1,
                        Err(e) => {
                            log::warn!("the file {} of part {number} is not written beside it: {e}", a.name);
                            failed += 1;
                        }
                    },
                    Ok(None) => log::warn!("the file {} ({}) of part {number} is missing in the database", a.name, a.id),
                    Err(e) => {
                        log::warn!("the file {} of part {number} cannot be read: {e}", a.name);
                        failed += 1;
                    }
                }
            }
        }
        (written, failed)
    }

    /// Reads the folders again: the part files another program added, changed or removed since
    /// the server last wrote them, and the catalogs. A file whose part is the one of the newest
    /// history entry of its number is the server's own (written before a stop).
    pub fn refresh(&mut self) -> io::Result<Vec<Outside>> {
        // Listed before the files are read: what changes meanwhile is found by the next look.
        // One that fails leaves the first look to read every part once.
        self.seen = outside::list(&self.dir).unwrap_or_else(|e| {
            log::warn!("the parts folders cannot be listed: {e}");
            Seen::new()
        });
        // A file read anew now is one the server wrote since it opened, or another program
        // changed: the hash the server noted tells them apart.
        let (parts, catalogs, _, mut gone) = scan(&self.dir)?;
        gone.append(&mut self.gone);
        let pending = std::mem::take(&mut self.pending);
        let mut out = Vec::new();
        let mut unknown = 0;
        for (number, loc) in &parts {
            let old = self.parts.get(number);
            if old.is_some_and(|old| old.hash == loc.hash && old.folder == loc.folder) && !pending.contains_key(number) {
                continue;
            }
            let mut placed = false;
            let (part, files) = match parts_folder::read_part(FS, &self.dir.join(&loc.folder), &loc.rel, number, "") {
                Some(part) => {
                    let (mut part, mut files) = self.taken(loc, part);
                    placed = Self::give_catalog(&catalogs, &loc.folder, &mut part);
                    self.missing_files(&loc.folder, &part, &mut files)?;
                    (Some(part), files)
                }
                None => (None, Vec::new()),
            };
            let last = self.last(number)?;
            if !placed && part.as_ref().zip(last.as_ref()).is_some_and(|(p, l)| content(p) == content(l)) {
                continue;
            }
            // A part without history in a folder whose index was built anew (deleted, or of
            // another version) may be one the server stored without history (the example
            // catalog of a new server): no change can be told there.
            if last.is_none() && pending.get(number) == Some(&true) {
                unknown += 1;
                continue;
            }
            out.push(Outside { number: number.clone(), known: last.is_some() || old.is_some_and(|_| !pending.contains_key(number)), part, files });
        }
        if unknown > 0 {
            log::info!("{unknown} parts without history in parts folders whose index was built anew: taken as they are");
        }
        for number in self.parts.keys().filter(|n| !parts.contains_key(*n)) {
            out.push(Outside { number: number.clone(), known: true, part: None, files: Vec::new() });
        }
        // Removed while the server was stopped: a part the history still holds (not one the server
        // deleted itself, nor one it moved to another folder).
        gone.sort();
        gone.dedup();
        for number in gone.into_iter().filter(|n| !parts.contains_key(n) && !self.parts.contains_key(n)) {
            let last = self.inner.history(&number)?.into_iter().next();
            if last.is_some_and(|s| !matches!(s.entry.change, ChangeKind::Deleted | ChangeKind::Removed)) {
                out.push(Outside { number, known: true, part: None, files: Vec::new() });
            }
        }
        // A file put beside a part whose own file is unchanged, or replaced by one of another size.
        let reported: HashSet<String> = out.iter().map(|o| o.number.clone()).collect();
        for number in self.with_new_files(&parts) {
            let loc = &parts[&number];
            if reported.contains(&number) {
                continue;
            }
            if let Some(part) = parts_folder::read_part(FS, &self.dir.join(&loc.folder), &loc.rel, &number, "") {
                let (part, files) = self.taken(loc, part);
                if !files.is_empty() {
                    out.push(Outside { number, known: true, part: Some(part), files });
                }
            }
        }
        // A part file that is served from none of them (its part is in another one too, or it holds
        // none) is noticed by the first look, which says so and waits for the other to go.
        let served: HashSet<(&str, &str)> = parts.values().map(|l| (l.folder.as_str(), l.rel.as_str())).collect();
        self.seen.retain(|rel, _| {
            let Some((folder, file)) = rel.split_once('/') else { return true };
            !(file.starts_with(&format!("{PARTS}/")) && file.ends_with(".json") && !file.ends_with(".mesh.json")) || served.contains(&(folder, file))
        });
        out.sort_by(|a, b| a.number.cmp(&b.number));
        self.parts = parts;
        self.catalogs = catalogs;
        self.relist();
        Ok(out)
    }

    /// [`take_in`] for the part file of `loc`; a file that cannot be read now is left for later.
    fn taken(&self, loc: &Loc, part: Part) -> (Part, Vec<StoredFile>) {
        // A variant in the file of its base has the files beside it under its own number.
        let own = part_file::stem(&part.number);
        let stem = if part.is_variant() { own.as_str() } else { loc.rel.strip_prefix(&format!("{PARTS}/")).and_then(|r| r.strip_suffix(".json")).unwrap_or(&loc.rel) };
        take_in(&self.dir.join(&loc.folder), stem, part.clone()).unwrap_or_else(|e| {
            log::warn!("the files beside {}/{} cannot be read: {e}", loc.folder, loc.rel);
            let mut part = part;
            part.attachments.retain(|a| !a.id.starts_with(&format!("{FILES}/")));
            (part, Vec::new())
        })
    }

    /// The numbers of `parts` with a file beside them that their attachments do not name, or name
    /// with another size.
    fn with_new_files(&self, parts: &HashMap<String, Loc>) -> Vec<String> {
        let mut beside: HashMap<(&str, &str), Vec<(&str, u64)>> = HashMap::new();
        for (rel, mark) in &self.seen {
            let Some((folder, file)) = rel.split_once('/') else { continue };
            if let Some((stem, name)) = file.strip_prefix(&format!("{FILES}/")).and_then(|f| f.match_indices('/').nth(1).map(|(i, _)| (&f[..i], &f[i + 1..]))) {
                beside.entry((folder, stem)).or_default().push((name, mark.len));
            }
        }
        if beside.is_empty() {
            return Vec::new();
        }
        let new = |loc: &Loc| {
            let stem = loc.rel.strip_prefix(&format!("{PARTS}/")).and_then(|r| r.strip_suffix(".json"))?;
            let files = beside.get(&(loc.folder.as_str(), stem))?;
            Some(files.iter().any(|(name, len)| !loc.part.attachments.iter().any(|a| a.name == *name && a.size == *len)))
        };
        parts.iter().filter(|(_, loc)| new(loc) == Some(true)).map(|(number, _)| number.clone()).collect()
    }

    /// Gives `part`, put by another program into the folder of a catalog without naming one, that
    /// catalog, so that it stays there. Whether it did.
    fn give_catalog(catalogs: &BTreeMap<String, Catalog>, folder: &str, part: &mut Part) -> bool {
        match catalogs.get(folder).filter(|c| part.catalog.trim().is_empty() && folder_of(&c.id) == folder && folder != NO_CATALOG) {
            Some(catalog) => {
                part.catalog = catalog.id.clone();
                true
            }
            None => false,
        }
    }

    /// Notes the file `path` as it is now: written or removed by the server itself.
    fn note(&mut self, path: &Path) {
        let Ok(rel) = path.strip_prefix(&self.dir) else { return };
        let rel = rel.to_string_lossy().replace('\\', "/");
        match outside::mark(path) {
            Ok(Some(mark)) => {
                self.seen.insert(rel, mark);
            }
            Ok(None) => {
                self.seen.remove(&rel);
            }
            Err(_) => {}
        }
    }

    /// Notes the part file `rel` of the parts folder `folder`, its picture and its 3D model.
    fn note_part(&mut self, folder: &str, rel: &str) {
        let path = self.dir.join(folder).join(rel);
        let name = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")).unwrap_or_default().to_string();
        for end in ["json", "jpg", "mesh.json"] {
            self.note(&path.with_file_name(format!("{name}.{end}")));
        }
    }

    /// Takes the changed files of parts another program made ([`outside::look`]) into the index and
    /// returns the parts that are not as the server last stored them. Files changed again since
    /// they were read are left for the next look.
    pub(super) fn take(&mut self, read: Vec<(Group, Content)>) -> io::Result<Vec<Outside>> {
        let mut out: Vec<Outside> = Vec::new();
        // The parts whose files these were.
        let mut held: HashMap<(String, String), Vec<String>> = HashMap::new();
        {
            let rels: Vec<String> = read.iter().map(|(g, _)| g.rel()).collect();
            let places: HashSet<(&str, &str)> = read.iter().zip(&rels).map(|((g, _), rel)| (g.folder.as_str(), rel.as_str())).collect();
            for (number, loc) in self.parts.iter().filter(|(_, l)| places.contains(&(l.folder.as_str(), l.rel.as_str()))) {
                // A part file holds a part and its variants.
                held.entry((loc.folder.clone(), loc.rel.clone())).or_default().push(number.clone());
            }
        }
        self.undo.clear();
        for (group, content_now) in read {
            if !group.holds(&self.dir) {
                continue;
            }
            let rel = group.rel();
            for (file, _) in group.files.iter().filter(|(file, now)| now.is_none() && self.seen.contains_key(file) && file.contains(&format!("/{FILES}/"))) {
                log::warn!("{file} was removed outside the server: a part that names it keeps it from the database");
            }
            let held: Vec<String> = held.get(&(group.folder.clone(), rel.clone())).into_iter().flatten().filter(|n| self.parts.get(*n).is_some_and(|l| l.folder == group.folder && l.rel == rel)).cloned().collect();
            match content_now {
                Content::Catalog(catalog) => {
                    self.catalogs.insert(group.folder.clone(), *catalog);
                }
                Content::Gone if group.stem.is_empty() => {
                    self.catalogs.remove(&group.folder);
                }
                Content::Gone => {
                    for number in held {
                        let loc = self.forget(&number);
                        self.undo.extend(loc.map(|l| (number.clone(), l)));
                        out.push(Outside { number, known: true, part: None, files: Vec::new() });
                    }
                }
                Content::Broken => log::warn!("{}/{} holds no part: what the server knew stays until the file is written again", group.folder, if group.stem.is_empty() { CATALOG } else { &rel }),
                Content::Part { parts, hash } => {
                    // A part the file held before and holds no longer (a variant taken out of it too).
                    let now: HashSet<String> = parts.iter().map(|(p, _)| p.number.clone()).collect();
                    for before in held.into_iter().filter(|n| !now.contains(n)) {
                        let loc = self.forget(&before);
                        self.undo.extend(loc.map(|l| (before.clone(), l)));
                        out.push(Outside { number: before, known: true, part: None, files: Vec::new() });
                    }
                    for (mut part, mut files) in parts {
                        let placed = Self::give_catalog(&self.catalogs, &group.folder, &mut part);
                        let number = part.number.clone();
                        // The file of a part that is in another file too: the first is served.
                        if let Some(first) = self.parts.get(&number).filter(|l| l.folder != group.folder || l.rel != rel) {
                            if FS.is_file(&self.dir.join(&first.folder).join(&first.rel)) {
                                log::warn!("part {number} is in {}/{} and in {}/{rel}: the first is served", first.folder, first.rel, group.folder);
                                self.twice.entry(number).or_default().push(format!("{}/{rel}", group.folder));
                                continue;
                            }
                        }
                        self.missing_files(&group.folder, &part, &mut files)?;
                        let last = self.last(&number)?;
                        let old = self.parts.get(&number);
                        let same = match &last {
                            Some(last) => content(last) == content(&part),
                            // A part stored without history (the example catalog of a new server).
                            None => old.is_some_and(|old| old.hash == hash) && files.is_empty() && group.files.iter().all(|(file, now)| file.ends_with(&rel) || self.seen.get(file) == now.as_ref()),
                        };
                        let known = last.is_some() || old.is_some();
                        let list = self.lower.entry(number.to_lowercase()).or_default();
                        if !list.contains(&number) {
                            list.push(number.clone());
                        }
                        self.parts.insert(number.clone(), Loc { models: model_flags(&part), part: lite(&part), folder: group.folder.clone(), rel: rel.clone(), hash: hash.clone() });
                        if placed || !same {
                            out.push(Outside { number, known, part: Some(part), files });
                        }
                    }
                }
            }
            self.saw(&group);
        }
        // Removed in one file and there in another: one change.
        let there: HashSet<String> = out.iter().filter(|o| o.part.is_some()).map(|o| o.number.clone()).collect();
        out.retain(|o| o.part.is_some() || !there.contains(&o.number));
        Ok(out)
    }

    /// The groups of files that are not as the server last read or wrote them ([`outside::changed`]).
    pub(super) fn changed(&self, listed: &Seen) -> Vec<Group> {
        outside::changed(&self.seen, listed)
    }

    /// Whether the server wrote the files of `group` as they are now.
    pub(super) fn own(&self, group: &Group) -> bool {
        group.files.iter().all(|(rel, now)| self.seen.get(rel) == now.as_ref())
    }

    /// Looks at the files of these paths again at the next look: their change was not stored. The
    /// parts [`FolderBackend::take`] dropped come back, so that they are missed again.
    pub(super) fn unsee(&mut self, paths: Vec<String>) {
        for (number, loc) in std::mem::take(&mut self.undo) {
            let list = self.lower.entry(number.to_lowercase()).or_default();
            if !list.contains(&number) {
                list.push(number.clone());
            }
            self.parts.entry(number).or_insert(loc);
        }
        for rel in paths {
            self.seen.insert(rel, Default::default());
        }
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Notes the files of `group` as they were read.
    fn saw(&mut self, group: &Group) {
        for (rel, now) in &group.files {
            match now {
                Some(mark) => {
                    self.seen.insert(rel.clone(), *mark);
                }
                None => {
                    self.seen.remove(rel);
                }
            }
        }
    }

    /// Drops the part `number` from the index; another file that holds it is found by the next look.
    fn forget(&mut self, number: &str) -> Option<Loc> {
        let loc = self.parts.remove(number);
        let key = number.to_lowercase();
        if let Some(list) = self.lower.get_mut(&key) {
            list.retain(|x| x != number);
            if list.is_empty() {
                self.lower.remove(&key);
            }
        }
        for rel in self.twice.remove(number).unwrap_or_default() {
            self.seen.remove(&rel);
        }
        loc
    }

    /// Writes the attached files of `parts` beside them, before their part files: the content from
    /// `files` (those of the change) or the database. Returns the files written, and those of the
    /// folders that no part names any more (an attachment removed or replaced, a part deleted or
    /// moved to another catalog), which [`FolderBackend::drop_files`] removes once the change is stored.
    fn place(&self, parts: &[Part], deleted: &[String], files: &[StoredFile]) -> (Vec<PathBuf>, Vec<(PathBuf, String)>) {
        let (mut written, mut stale) = (Vec::new(), Vec::new());
        for p in parts {
            let folder = folder_of(&p.catalog);
            let dir = self.dir.join(&folder).join(files_of(&p.number));
            let old = self.parts.get(&p.number);
            let wanted = mirrored(&p.attachments);
            let before: Vec<&Attachment> = old.filter(|o| o.folder == folder).map(|o| mirrored(&o.part.attachments)).unwrap_or_default();
            for a in &wanted {
                let path = dir.join(&a.name);
                if before.iter().any(|b| b.name == a.name && b.id == a.id) && FS.is_file(&path) {
                    continue;
                }
                // The same name in another case is the same file where case is ignored: it goes first,
                // so that the file takes the new name.
                if let Some(b) = before.iter().find(|b| b.name != a.name && b.name.to_lowercase() == a.name.to_lowercase()) {
                    let old_path = dir.join(&b.name);
                    if FS.is_file(&old_path) && !self.stored(&old_path, &b.id) {
                        log::warn!("{} differs from the stored file: not replaced by {}", old_path.display(), a.name);
                        continue;
                    }
                    if let Err(e) = FS.remove_file(&old_path).or_else(|e| if FS.is_file(&old_path) { Err(e) } else { Ok(()) }) {
                        log::warn!("{}: {e}", old_path.display());
                        continue;
                    }
                }
                let data = match files.iter().find(|f| f.id == a.id) {
                    Some(f) => Some(f.data.clone()),
                    None => self.inner.file(&a.id).unwrap_or_else(|e| {
                        log::warn!("the file {} of part {} cannot be read: {e}", a.name, p.number);
                        None
                    }).map(|f| f.data),
                };
                match data {
                    // The database keeps the file too: one not written beside the part is still served.
                    // One another program put there that no look has taken in yet stays: the next
                    // look makes it the current file, the one of the server that of the history.
                    Some(data) if self.not_taken_in(&path) && !FS.read(&path).is_ok_and(|d| d == data) => log::warn!("{} was put there by another program and is not read yet: not replaced by the file of part {}", path.display(), p.number),
                    Some(data) if !FS.read(&path).is_ok_and(|d| d == data) => match put_file(&path, &data) {
                        Ok(()) => written.push(path),
                        Err(e) => log::warn!("the file {} of part {} is not written beside it: {e}", a.name, p.number),
                    },
                    // Another program put it there.
                    Some(_) => written.push(path),
                    None => log::warn!("the file {} ({}) of part {} is missing in the database", a.name, a.id, p.number),
                }
            }
            if let Some(old) = old {
                let old_dir = self.dir.join(&old.folder).join(files_of(&p.number));
                for b in mirrored(&old.part.attachments) {
                    if old.folder != folder || !wanted.iter().any(|a| a.name.to_lowercase() == b.name.to_lowercase()) {
                        stale.push((old_dir.join(&b.name), b.id.clone()));
                    }
                }
            }
        }
        for number in deleted {
            if let Some(old) = self.parts.get(number) {
                let old_dir = self.dir.join(&old.folder).join(files_of(number));
                stale.extend(mirrored(&old.part.attachments).into_iter().map(|b| (old_dir.join(&b.name), b.id.clone())));
            }
        }
        (written, stale)
    }

    /// Removes the files [`FolderBackend::place`] found no part names any more, each only when the
    /// database holds the same content (a file another program changed stays), and their
    /// folders when that leaves them empty.
    fn drop_files(&self, stale: Vec<(PathBuf, String)>) {
        for (path, id) in stale {
            if !FS.is_file(&path) {
                continue;
            }
            if !self.stored(&path, &id) {
                log::warn!("{} is no longer attached but differs from the stored file: left in place", path.display());
                continue;
            }
            match FS.remove_file(&path) {
                Ok(()) => remove_empty(path.parent().unwrap_or(&path)),
                Err(e) => log::warn!("{}: {e}", path.display()),
            }
        }
    }

    /// Whether the file `path` was put there or changed by another program since the server last
    /// read or wrote it ([`outside`]), with a content the database does not keep: writing over it
    /// would lose it.
    fn not_taken_in(&self, path: &Path) -> bool {
        let Ok(rel) = path.strip_prefix(&self.dir) else { return false };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let pending = match outside::mark(path) {
            // Before the first listing every file would be new.
            Ok(Some(now)) => self.seen.get(&rel).map_or(!self.seen.is_empty(), |seen| *seen != now),
            _ => false,
        };
        pending && FS.read(path).is_ok_and(|d| self.inner.file(&sha256_hex(&d)).is_ok_and(|f| f.is_none()))
    }

    /// Whether the file `path` holds the content the database keeps under `id`.
    fn stored(&self, path: &Path, id: &str) -> bool {
        self.inner.file(id).ok().flatten().is_some_and(|f| FS.read(path).is_ok_and(|d| d == f.data))
    }

    /// Writes the parts and catalogs of a change into their folders.
    fn write(&mut self, parts: &[Part], deleted: &[String], catalogs: &[Catalog], deleted_catalogs: &[String]) -> io::Result<()> {
        let mut changed: BTreeMap<String, Vec<Part>> = BTreeMap::new();
        let mut removed: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in parts {
            let folder = folder_of(&p.catalog);
            if let Some(old) = self.parts.get(&p.number).filter(|old| old.folder != folder) {
                removed.entry(old.folder.clone()).or_default().push(p.number.clone());
            }
            changed.entry(folder).or_default().push(p.clone());
        }
        for number in deleted {
            if let Some(old) = self.parts.get(number) {
                removed.entry(old.folder.clone()).or_default().push(number.clone());
            }
        }
        let folders: Vec<String> = changed.keys().chain(removed.keys()).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let mut homes: HashMap<String, String> = HashMap::new();
        for folder in folders {
            let mine = changed.get(&folder).map(Vec::as_slice).unwrap_or_default();
            let gone = removed.get(&folder).map(Vec::as_slice).unwrap_or_default();
            let was = |number: &str| self.parts.get(number).filter(|loc| loc.folder == folder && loc.part.is_variant()).map(|loc| loc.part.variant_of.clone()).unwrap_or_default();
            let path = self.dir.join(&folder);
            // The files that may be written, as they are now: a part in one that another program changed
            // meanwhile keeps the hash the server noted, so that the next refresh finds the change.
            let bases = mine.iter().map(|p| p.number.clone()).chain(gone.iter().cloned()).flat_map(|n| [was(&n), n]).chain(mine.iter().filter(|p| p.is_variant()).map(|p| p.variant_of.clone()));
            let hash = |rel: &str| FS.read(&path.join(rel)).map(|bytes| stamps::hash(&bytes)).unwrap_or_default();
            let before: HashMap<String, String> = bases.filter(|n| !n.is_empty()).map(|n| format!("{PARTS}/{}.json", part_file::stem(&n))).map(|rel| (rel.clone(), hash(&rel))).collect();
            let synced = parts_folder::update(FS, &path, mine, mine, gone, &was).map_err(other)?;
            let now: HashSet<&str> = mine.iter().map(|p| p.number.as_str()).collect();
            for (number, rel) in &synced.homes {
                match self.parts.get_mut(number).filter(|loc| loc.folder == folder && !now.contains(number.as_str())) {
                    Some(loc) if before.get(&loc.rel) == Some(&loc.hash) => {
                        loc.rel.clone_from(rel);
                        loc.hash = hash(rel);
                    }
                    Some(loc) => loc.rel.clone_from(rel),
                    None => {}
                }
            }
            homes.extend(synced.homes);
            for number in &synced.skipped {
                log::warn!("the picture of part {number} is no base64: left out of its parts folder");
            }
        }
        for numbers in removed.values() {
            for n in numbers {
                self.forget(n);
            }
        }
        for (folder, mine) in changed {
            for p in mine {
                let rel = homes.remove(&p.number).unwrap_or_else(|| format!("{PARTS}/{}.json", part_file::stem(&p.number)));
                let hash = FS.read(&self.dir.join(&folder).join(&rel)).map(|bytes| stamps::hash(&bytes)).unwrap_or_default();
                let list = self.lower.entry(p.number.to_lowercase()).or_default();
                if !list.contains(&p.number) {
                    list.push(p.number.clone());
                }
                self.parts.insert(p.number.clone(), Loc { models: model_flags(&p), part: lite(&p), folder: folder.clone(), rel, hash });
            }
        }
        for c in catalogs {
            let folder = folder_of(&c.id);
            let file = CatalogFile { catalog: Catalog { parts: 0, ..c.clone() }, part_links: Vec::new() };
            let path = self.dir.join(&folder).join(CATALOG);
            FS.create_dir_all(&self.dir.join(&folder))?;
            FS.write_atomic(&path, &serde_json::to_vec_pretty(&file).map_err(other)?)?;
            self.catalogs.insert(folder, file.catalog);
        }
        for id in deleted_catalogs {
            let folder = folder_of(id);
            let path = self.dir.join(&folder).join(CATALOG);
            if FS.is_file(&path) {
                FS.remove_file(&path)?;
            }
            self.catalogs.remove(&folder);
        }
        Ok(())
    }
}

/// The parts and catalogs of the folders below `dir`, their indexes brought up to date. A number
/// in two files is taken from the first folder (by name) and logged.
/// Also gives the numbers of the files read anew (their content is not the one indexed before),
/// with whether the index of their folder was built anew.
/// And the numbers of the files gone since their index was written.
type Scanned = (HashMap<String, Loc>, BTreeMap<String, Catalog>, Vec<(String, bool)>, Vec<String>);

fn scan(dir: &Path) -> io::Result<Scanned> {
    let mut parts: HashMap<String, Loc> = HashMap::new();
    let mut fresh = Vec::new();
    let mut gone = Vec::new();
    let mut catalogs = BTreeMap::new();
    let mut folders: Vec<_> = FS.list(dir)?.into_iter().filter(|e| e.stat.is_dir && !e.name.starts_with('.')).collect();
    folders.sort_by(|a, b| a.name.cmp(&b.name));
    for folder in folders {
        let path = &folder.path;
        match FS.read(&path.join(CATALOG)).map(|bytes| serde_json::from_slice::<CatalogFile>(&bytes)) {
            Ok(Ok(file)) => {
                catalogs.insert(folder.name.clone(), file.catalog);
            }
            Ok(Err(e)) => log::warn!("{}: {e}", path.join(CATALOG).display()),
            Err(_) => {}
        }
        let (index, refresh, removed) = open_index_gone::<Indexed>(FS, path, &format!("{PARTS}/")).ok_or_else(|| other(format!("the index of {} cannot be written", path.display())))?;
        gone.extend(removed.into_iter().map(|entry| entry.part.number));
        for (rel, entry) in index.into_iter().flat_map(|(rel, entries)| entries.into_iter().map(move |entry| (rel.clone(), entry))) {
            let number = entry.part.number.clone();
            if let Some(first) = parts.get(&number) {
                log::warn!("part {number} is in {}/{} and in {}/{rel}: the first is served", first.folder, first.rel, folder.name);
                continue;
            }
            if entry.fresh {
                fresh.push((number.clone(), refresh.rebuilt));
            }
            parts.insert(number, Loc { folder: folder.name.clone(), rel, hash: entry.stamp.hash, part: entry.part, models: entry.models });
        }
    }
    Ok((parts, catalogs, fresh, gone))
}

/// The backend of a server with the parts folders below `dir`: the folders of a server that has
/// them ([`MARKER`]); new ones for a database without parts; otherwise the parts of the database
/// are copied into them first ([`copy`]). A copy that fails is logged, and the server stays on the
/// database. Fails only when the folders of a server cannot be opened.
pub fn attach(inner: Box<dyn Backend>, dir: &Path) -> io::Result<Box<dyn Backend>> {
    if dir.join(MARKER).is_file() {
        let backend = FolderBackend::open(inner, dir)?;
        let marker = read_marker(dir);
        if !marker.files {
            let (written, failed) = backend.place_files();
            log::info!("{written} attached files written beside their parts in {}; {failed} not (the database still serves them)", dir.display());
            write_marker(dir, &Marker { files: true, ..marker })?;
        }
        return Ok(Box::new(backend));
    }
    if inner.revision() == 0 || inner.count()? == 0 {
        FS.create_dir_all(dir)?;
        write_marker(dir, &Marker { format: MARKER_FORMAT.into(), revision: inner.revision(), parts: 0, files: true })?;
        log::info!("parts kept as parts folders in {}", dir.display());
        return Ok(Box::new(FolderBackend::open(inner, dir)?));
    }
    let started = std::time::Instant::now();
    match copy(inner.as_ref(), dir) {
        Ok(n) => {
            log::info!("{n} parts of the database copied into parts folders in {} ({:.1} s); the database keeps them as they were", dir.display(), started.elapsed().as_secs_f64());
            Ok(Box::new(FolderBackend::open(inner, dir)?))
        }
        Err(e) => {
            log::error!("the parts stay in the database, not moved into parts folders in {}: {e}", dir.display());
            Ok(inner)
        }
    }
}

const MARKER_FORMAT: &str = "openecraft.parts-server";

/// Writes `data` to `path` (through a temporary file) and reads it back.
fn put_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        FS.create_dir_all(parent)?;
    }
    FS.write_atomic(path, data)?;
    if FS.read(path)? != data {
        return Err(other(format!("{} reads back different", path.display())));
    }
    Ok(())
}

fn read_marker(dir: &Path) -> Marker {
    FS.read(&dir.join(MARKER)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn write_marker(dir: &Path, marker: &Marker) -> io::Result<()> {
    FS.write_atomic(&dir.join(MARKER), &serde_json::to_vec_pretty(marker).map_err(other)?)
}

/// Parts read from the database at once while they are copied.
const COPY_BATCH: usize = 500;

/// Copies the parts and catalogs of `from` into parts folders below `dir`: written into a folder
/// beside it, every part read back and compared, then the folder moved to `dir` and [`MARKER`]
/// written. `dir` must not exist or be empty. Returns the number of parts.
pub fn copy(from: &dyn Backend, dir: &Path) -> Result<usize, String> {
    if FS.list(dir).is_ok_and(|entries| !entries.is_empty()) {
        return Err(format!("{} is not empty", dir.display()));
    }
    let tmp = dir.with_extension("copying");
    if tmp.exists() {
        std::fs::remove_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    }
    let result = copy_into(from, &tmp);
    let n = match result {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }
    };
    if dir.exists() {
        std::fs::remove_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::rename(&tmp, dir).map_err(|e| format!("{} to {}: {e}", tmp.display(), dir.display()))?;
    write_marker(dir, &Marker { format: MARKER_FORMAT.into(), revision: from.revision(), parts: n, files: true }).map_err(|e| e.to_string())?;
    Ok(n)
}

fn copy_into(from: &dyn Backend, dir: &Path) -> Result<usize, String> {
    let err = |e: io::Error| e.to_string();
    FS.create_dir_all(dir).map_err(err)?;
    // A variant beside its base, whose file takes it.
    let mut listed: Vec<(String, String)> = Vec::new();
    from.each_brief(&mut |p, _| listed.push((if p.is_variant() { p.variant_of } else { p.number.clone() }, p.number))).map_err(err)?;
    listed.sort();
    let mut chunks: Vec<Vec<String>> = Vec::new();
    let mut last = "";
    for (base, number) in &listed {
        match chunks.last_mut() {
            Some(chunk) if chunk.len() < COPY_BATCH || base == last => chunk.push(number.clone()),
            _ => chunks.push(vec![number.clone()]),
        }
        last = base;
    }
    let mut written: HashMap<String, String> = HashMap::with_capacity(listed.len());
    for chunk in &chunks {
        let parts = from.candidates(&[], chunk, false).map_err(err)?;
        let mut by_folder: BTreeMap<String, Vec<Part>> = BTreeMap::new();
        for p in parts {
            by_folder.entry(folder_of(&p.catalog)).or_default().push(p);
        }
        for (folder, parts) in by_folder {
            let path = dir.join(&folder);
            parts_folder::write(FS, &path, &parts).map_err(|e| format!("{folder}: {e}"))?;
            for p in &parts {
                // The attached files beside the part, before it is read back with them.
                for a in mirrored(&p.attachments) {
                    match from.file(&a.id).map_err(err)? {
                        Some(file) => put_file(&path.join(files_of(&p.number)).join(&a.name), &file.data).map_err(|e| format!("part {}: {e}", p.number))?,
                        None => log::warn!("the file {} ({}) of part {} is missing in the database", a.name, a.id, p.number),
                    }
                }
                let rel = format!("{PARTS}/{}.json", part_file::stem(&p.number));
                if let Some(other) = written.insert(format!("{folder}/{rel}").to_lowercase(), p.number.clone()) {
                    return Err(format!("parts {other} and {} take the same file {folder}/{rel}", p.number));
                }
                let base = p.is_variant().then(|| format!("{PARTS}/{}.json", part_file::stem(&p.variant_of)));
                let back = base.iter().chain([&rel]).find_map(|rel| parts_folder::read_part(FS, &path, rel, &p.number, ""));
                match back {
                    Some(back) if back == *p => {}
                    Some(_) => return Err(format!("part {} reads back different from its file {folder}/{rel}", p.number)),
                    None => return Err(format!("part {} cannot be read back from {folder}/{rel}", p.number)),
                }
            }
        }
    }
    for c in from.catalogs().map_err(err)? {
        let folder = dir.join(folder_of(&c.id));
        FS.create_dir_all(&folder).map_err(err)?;
        let file = CatalogFile { catalog: Catalog { parts: 0, ..c }, part_links: Vec::new() };
        FS.write(&folder.join(CATALOG), &serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?).map_err(err)?;
    }
    // The index of the copy, which the server then opens with it: every part found once.
    let (found, ..) = scan(dir).map_err(err)?;
    if found.len() != listed.len() {
        return Err(format!("{} parts in the database, {} found in the parts folders", listed.len(), found.len()));
    }
    Ok(listed.len())
}

impl Backend for FolderBackend {
    fn kind(&self) -> &'static str {
        self.inner.kind()
    }

    fn revision(&self) -> u64 {
        self.inner.revision()
    }

    fn count(&self) -> io::Result<usize> {
        Ok(self.parts.len())
    }

    fn candidates(&self, words: &[String], numbers: &[String], brief_only: bool) -> io::Result<Vec<Part>> {
        let fits = |loc: &&Loc| {
            let text = search_text(&loc.part);
            words.iter().all(|w| text.contains(w.as_str()))
        };
        let mut locs: Vec<&Loc> = if numbers.is_empty() {
            self.parts.values().filter(fits).collect()
        } else {
            let wanted: HashSet<&str> = numbers.iter().map(String::as_str).collect();
            wanted.into_iter().filter_map(|n| self.parts.get(n)).filter(fits).collect()
        };
        locs.sort_by(|a, b| a.part.number.cmp(&b.part.number));
        Ok(locs.into_iter().filter_map(|loc| self.read(loc)).map(|p| if brief_only { brief(&p) } else { p }).collect())
    }

    fn part(&self, number: &str) -> io::Result<Option<Part>> {
        Ok(self.parts.get(number).and_then(|loc| self.read(loc)))
    }

    fn each_brief(&self, f: &mut dyn FnMut(Part, u8)) -> io::Result<()> {
        for loc in self.parts.values() {
            f(loc.part.clone(), loc.models);
        }
        Ok(())
    }

    fn same_number_any_case(&self, number: &str) -> io::Result<Vec<String>> {
        Ok(self.lower.get(&number.to_lowercase()).cloned().unwrap_or_default())
    }

    fn catalog_counts(&self) -> io::Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        for loc in self.parts.values().filter(|l| !l.part.catalog.is_empty()) {
            *counts.entry(loc.part.catalog.to_lowercase()).or_insert(0) += 1;
        }
        Ok(counts)
    }

    fn catalogs(&self) -> io::Result<Vec<Catalog>> {
        Ok(self.catalogs.values().cloned().collect())
    }

    fn accounts(&self) -> io::Result<Vec<Account>> {
        self.inner.accounts()
    }

    fn history(&self, number: &str) -> io::Result<Vec<Snapshot>> {
        self.inner.history(number)
    }

    fn favorites(&self, user: &str) -> io::Result<Vec<String>> {
        self.inner.favorites(user)
    }

    fn library(&self, name: &str) -> io::Result<Option<String>> {
        self.inner.library(name)
    }

    fn submissions(&self) -> io::Result<Vec<Submission>> {
        self.inner.submissions()
    }

    fn file(&self, id: &str) -> io::Result<Option<StoredFile>> {
        self.inner.file(id)
    }

    fn file_ids(&self) -> io::Result<Vec<String>> {
        self.inner.file_ids()
    }

    /// The database knows the history; the attachments of the parts as they are now are those of
    /// the folders (the parts it still has from before the copy only keep more files).
    fn unused_files(&self, ids: &[String]) -> io::Result<Vec<String>> {
        let used: HashSet<&str> = self.parts.values().flat_map(|l| l.part.attachments.iter().map(|a| a.id.as_str())).collect();
        Ok(self.inner.unused_files(ids)?.into_iter().filter(|id| !used.contains(id.as_str())).collect())
    }

    fn note(&self, key: &str) -> io::Result<Option<String>> {
        self.inner.note(key)
    }

    fn set_note(&mut self, key: &str, value: &str) -> io::Result<()> {
        self.inner.set_note(key, value)
    }

    fn variants_of(&self, bases: &HashSet<&str>) -> Option<Vec<(String, String)>> {
        let mine = |loc: &&Loc| loc.part.is_variant() && bases.contains(loc.part.variant_of.as_str());
        Some(self.parts.values().filter(mine).map(|loc| (loc.part.variant_of.clone(), loc.part.number.clone())).collect())
    }

    /// The part files first (each through a temporary file), then the rest of the change. A
    /// deleted part is deleted in the database too: its copy from before the copy into folders
    /// would keep what a removal on request purges, and the files it names.
    fn commit(&mut self, mut change: Change) -> io::Result<()> {
        let parts = std::mem::take(&mut change.parts);
        let deleted = change.deleted.clone();
        let catalogs = std::mem::take(&mut change.catalogs);
        let deleted_catalogs = std::mem::take(&mut change.deleted_catalogs);
        // The part files the change removes: of deleted parts and of those that move.
        let places = |parts: &HashMap<String, Loc>| -> Vec<(String, String)> { change.deleted.iter().chain(change.history.iter().map(|h| &h.number)).filter_map(|n| parts.get(n)).map(|l| (l.folder.clone(), l.rel.clone())).collect() };
        let before = places(&self.parts);
        let (mut written, stale) = self.place(&parts, &deleted, &change.files);
        let done = self.write(&parts, &deleted, &catalogs, &deleted_catalogs);
        // Its own files are no change of another program, also when the change is not stored.
        written.extend(catalogs.iter().map(|c| &c.id).chain(&deleted_catalogs).map(|id| self.dir.join(folder_of(id)).join(CATALOG)));
        for p in &parts {
            // A variant is in the file of its base.
            let folder = folder_of(&p.catalog);
            let rel = self.parts.get(&p.number).filter(|l| l.folder == folder).map_or_else(|| format!("{PARTS}/{}.json", part_file::stem(&p.number)), |l| l.rel.clone());
            self.note_part(&folder, &rel);
        }
        for (folder, rel) in before {
            self.note_part(&folder, &rel);
        }
        done?;
        self.inner.commit(change)?;
        let gone: Vec<PathBuf> = stale.iter().map(|(path, _)| path.clone()).collect();
        self.drop_files(stale);
        // A file left because another program changed it is one to be found.
        for path in written.into_iter().chain(gone.into_iter().filter(|path| !FS.is_file(path))) {
            self.note(&path);
        }
        Ok(())
    }

    fn trim_history(&mut self, limit: HistoryLimit) -> io::Result<Trimmed> {
        self.inner.trim_history(limit)
    }

    fn size(&self) -> io::Result<u64> {
        self.inner.size()
    }

    fn compaction(&self) -> Option<Compaction> {
        self.inner.compaction()
    }

    fn finish_compaction(&mut self, compaction: Compaction) -> io::Result<bool> {
        self.inner.finish_compaction(compaction)
    }

    fn compact(&mut self) -> io::Result<()> {
        self.inner.compact()
    }

    fn refresh(&mut self) -> io::Result<Vec<Outside>> {
        FolderBackend::refresh(self)
    }

    fn folders(&mut self) -> Option<&mut FolderBackend> {
        Some(self)
    }
}

#[cfg(test)]
mod tests;
