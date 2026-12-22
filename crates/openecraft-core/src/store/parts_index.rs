//! The search index of the parts of a project folder or a parts folder (roadmap 3.10):
//! `.cache/parts-index.json`, the number, the searched text (`Part::text_fields`, in lower case)
//! and a summary ([`Summary`]) of every part of a library file, a variant beside its base
//! ([`PartRecord`]), with the file's stamp (`storage::stamps`). A parts folder opens from it and reads a part file when the part is used.
//!
//! - The index is a cache, never the project: it is rebuilt from the part files when it is
//!   missing, damaged or of another format, version or list of searched fields; a file whose
//!   stamp no longer holds is read again (a file whose size and times hold as stamped is not
//!   read). It is never an error: a file that cannot be read stays out of it. A folder whose
//!   `.cache/` cannot be written (a share read only), or whose `.cache/` or index is a link,
//!   gets no index: the search runs without it. Searching (a tool that only reads the project)
//!   may write the index: `.cache/` is no part of the project.
//! - A search through it ([`Narrowing::search`]) gives the hits of the search without it: the
//!   index only leaves out parts of the project whose indexed text lacks a word of the query,
//!   and the query is applied to the rest as before. A part counts as indexed only while the
//!   searched text of the part in memory is that of its file ([`PartsIndex::narrowing`]): a
//!   part whose text was edited in memory, or whose file another program changed, is always
//!   searched. Only the searched fields are compared, never the whole part (its models and
//!   pictures).

use super::cache;
use super::layout::{rel_path, walk_listed, CACHE};
use crate::fsys::FileSystem;
use crate::storage::{library, part_file};
use crate::storage::stamps::{self, Listed, Stamp};
use openecraft_parts::api::{PartQuery, SearchResult};
use openecraft_parts::variant::PartRecord;
use openecraft_parts::{FunctionTemplate, Part, Shared, TopGroup, TEXT_FIELDS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::UNIX_EPOCH;

/// The index in the project folder, in [`CACHE`].
pub const FILE: &str = "parts-index.json";
/// The format named by the header of the index.
pub const FORMAT: &str = "openecraft.parts-index";
/// The version of the index: another version is rebuilt.
pub const VERSION: u32 = 4;
/// The `.gitignore` the cache folder gets, the one of the open cache: nothing of it goes into git.
const IGNORE: &[u8] = cache::IGNORE_ALL;

/// A part of a library file as the index knows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub stamp: Stamp,
    /// The part number written in the file.
    pub number: String,
    /// The fields of [`Part::text_fields`] in lower case, one per line.
    pub text: String,
    pub summary: Summary,
}

impl Indexed for Entry {
    const FILE: &'static str = FILE;
    const FORMAT: &'static str = FORMAT;
    const VERSION: u32 = VERSION;

    fn of(part: &Part, stamp: Stamp, _: &Beside) -> Entry {
        Entry { stamp, number: part.number.clone(), text: text(part), summary: Summary::of(part) }
    }

    fn number(&self) -> &str {
        &self.number
    }

    fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    fn set_stamp(&mut self, stamp: Stamp) {
        self.stamp = stamp;
    }
}

/// An entry of an index of part files ([`open_index`]): what it keeps of one part of a file, with
/// the file's stamp. [`Entry`] is the one of the editor; another program keeps what it reads
/// (the parts server its search fields) in a file of its own in `.cache/`.
pub trait Indexed: Clone + PartialEq + Serialize + serde::de::DeserializeOwned {
    /// Its file in `.cache/`.
    const FILE: &'static str;
    /// The format named by the header of the file.
    const FORMAT: &'static str;
    /// Another version is rebuilt.
    const VERSION: u32;
    /// The entry of a part of the file `beside.rel`, with the stamp of the file.
    fn of(part: &Part, stamp: Stamp, beside: &Beside) -> Self;
    /// The number of the part.
    fn number(&self) -> &str;
    fn stamp(&self) -> &Stamp;
    fn set_stamp(&mut self, stamp: Stamp);
    /// Takes the files listed beside the unchanged part file `beside.rel` again (a 3D model
    /// added or removed beside it); by default nothing.
    fn beside(&mut self, _beside: &Beside) {}
}

/// The part file an entry is made of ([`Indexed::of`]) and the other files listed beside it.
pub struct Beside<'a> {
    /// The path of the part file in the folder.
    pub rel: &'a str,
    /// The path in the folder, without its extension, the files beside the part begin with: that
    /// of the part file, for a variant the one a file of its own would have.
    pub stem: &'a str,
    /// The fields the entry of a variant names in the file: none for the part itself, and for a
    /// file that was not read again ([`Indexed::beside`]).
    pub entry: Option<&'a serde_json::Map<String, serde_json::Value>>,
    names: &'a std::collections::BTreeSet<String>,
}

impl Beside<'_> {
    /// Whether the folder has the file `rel` (relative to it) below the folder of the part files.
    pub fn has(&self, rel: &str) -> bool {
        self.names.contains(rel)
    }
}

/// What a part tree, its filter, the search, the update check of the data portal, the choice of
/// accessories and the insert center read of a part ([`openecraft_parts::PartFilter`]), beside its number: a parts folder shows its parts from it without reading their files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    pub type_number: String,
    pub order_number: String,
    pub manufacturer: String,
    pub supplier: String,
    pub description: String,
    pub top_group: TopGroup,
    pub group: String,
    pub subgroup: String,
    pub catalog: String,
    /// The base and the ID of a variant ([`Part::variant_of`], [`Part::variant`]).
    pub variant_of: String,
    pub variant: String,
    pub accessory: bool,
    /// [`Part::wall_mountable`].
    pub wall: bool,
    /// [`Part::floor_standing`].
    pub floor: bool,
    /// What the update check of the data portal compares.
    pub revision: u64,
    pub portal_id: String,
    /// The main parts an accessory fits ([`openecraft_parts::accessory::fits`]).
    pub fits: Vec<String>,
    /// The function templates: whether the part is a device and its main function.
    pub functions: Vec<FunctionTemplate>,
    /// Of each EPLAN representation the key of its symbol and its PLC channel
    /// ([`Part::has_eplan_representations`], the symbols of PLC cards).
    pub representations: Vec<serde_json::Value>,
}

impl Summary {
    pub fn of(part: &Part) -> Summary {
        let p = part;
        Summary {
            type_number: p.type_number.clone(),
            order_number: p.order_number.clone(),
            manufacturer: p.manufacturer.clone(),
            supplier: p.supplier.clone(),
            description: p.description.clone(),
            top_group: p.top_group,
            group: p.group.clone(),
            subgroup: p.subgroup.clone(),
            catalog: p.catalog.clone(),
            variant_of: p.variant_of.clone(),
            variant: p.variant.clone(),
            accessory: p.accessory,
            wall: part.wall_mountable(),
            floor: part.floor_standing(),
            revision: p.revision,
            portal_id: p.portal_id.clone(),
            fits: p.fits.clone(),
            functions: p.functions.clone(),
            representations: p
                .eplan_variants
                .iter()
                .filter(|v| v["symbol"].is_object())
                .map(|v| serde_json::json!({ "symbol": { "key": v["symbol"]["key"], "plc_channel": v["symbol"]["plc_channel"] } }))
                .collect(),
        }
    }

    /// The part `number` as far as the summary knows it: the fields of the summary, the rest
    /// empty.
    pub fn part(&self, number: &str) -> Part {
        let s = self.clone();
        let mut part = Part {
            number: number.to_string(),
            type_number: s.type_number,
            order_number: s.order_number,
            manufacturer: s.manufacturer,
            supplier: s.supplier,
            description: s.description,
            top_group: s.top_group,
            group: s.group,
            subgroup: s.subgroup,
            catalog: s.catalog,
            variant_of: s.variant_of,
            variant: s.variant,
            accessory: s.accessory,
            revision: s.revision,
            portal_id: s.portal_id,
            fits: s.fits,
            functions: s.functions,
            eplan_variants: s.representations.into_iter().map(Shared::new).collect(),
            ..Default::default()
        };
        part.mounting_data.wall_mount = s.wall;
        part.mounting_data.floor_mount = s.floor;
        part
    }
}

/// The text of a part the index searches: a word without white space is in it exactly when
/// [`Part::matches_text`] finds it in one of the fields.
pub fn text(part: &Part) -> String {
    part.text_fields().iter().map(|f| f.to_lowercase()).collect::<Vec<_>>().join("\n")
}

/// `stamp` as the index can write it: a time before 1970 (which serde cannot write) is left
/// out, so that file is read again at every refresh instead of the index being lost.
fn storable(mut stamp: Stamp) -> Stamp {
    for time in [&mut stamp.modified, &mut stamp.changed, &mut stamp.taken] {
        if time.is_some_and(|t| t < UNIX_EPOCH) {
            *time = None;
        }
    }
    stamp
}

/// The index: the parts of the library files by the path of their file in the folder, a part
/// before its variants.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartsIndex {
    pub files: Files<Entry>,
}

/// The entries of an index by the path of their file in the folder: the part of the file, then its
/// variants.
pub type Files<E> = BTreeMap<String, Vec<E>>;

/// The index on disk: the header and the files.
#[derive(Serialize, Deserialize)]
struct Disk<F> {
    format: String,
    version: u32,
    /// The searched fields ([`TEXT_FIELDS`]): an index of other fields is built anew.
    fields: Vec<String>,
    /// What the entries depend on besides the fields ([`build`]): an index of another build is built anew.
    build: String,
    files: F,
}

/// The entries of the bytes of an index file of `E`; none when they are no index of its format,
/// version, searched fields and build.
fn decode<E: Indexed>(bytes: &[u8]) -> Option<Files<E>> {
    let disk: Disk<Files<E>> = serde_json::from_slice(bytes).ok()?;
    (disk.format == E::FORMAT && disk.version == E::VERSION && disk.fields == TEXT_FIELDS && disk.build == build()).then_some(disk.files)
}

fn encode<E: Indexed>(files: &Files<E>) -> Option<Vec<u8>> {
    let disk = Disk { format: E::FORMAT.into(), version: E::VERSION, fields: TEXT_FIELDS.map(String::from).to_vec(), build: build(), files };
    serde_json::to_vec(&disk).ok()
}

/// What the texts of the entries depend on besides [`TEXT_FIELDS`]: the case tables of
/// Unicode (`to_lowercase`).
pub fn build() -> String {
    let (major, minor, update) = char::UNICODE_VERSION;
    format!("unicode {major}.{minor}.{update}")
}

/// What [`open`] did to bring the index up to date.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refresh {
    /// The index on disk was missing, damaged or of another version: built anew.
    pub rebuilt: bool,
    /// Part files read (new, changed, or changed too recently to trust their stamp).
    pub read: usize,
    /// The index was written.
    pub written: bool,
}

impl PartsIndex {
    /// The index of the bytes of its file; none when they are no index of this version and
    /// these searched fields.
    pub fn decode(bytes: &[u8]) -> Option<PartsIndex> {
        decode(bytes).map(|files| PartsIndex { files })
    }

    /// The bytes of the file of the index; none when they cannot be made (then it is not
    /// written, rather than written empty).
    pub fn encode(&self) -> Option<Vec<u8>> {
        encode(&self.files)
    }

    /// The texts of those parts of the project (`own`) that are as their files were indexed,
    /// by their place in `own`: what a search of `own` narrows by. Each part is compared with
    /// the entries of its number by its own searched text, so a part that shares its number
    /// with another is judged by its own text. Built for the parts as they are now
    /// ([`Narrowing::fits`] tells whether it still fits them); it reads no file and looks at
    /// the searched fields only, never at the models or pictures of a part.
    pub fn narrowing(&self, own: &[Part]) -> Narrowing {
        let mut by_number: HashMap<&str, Vec<&Entry>> = HashMap::new();
        for entry in self.files.values().flatten() {
            by_number.entry(&entry.number).or_default().push(entry);
        }
        let mut texts = Vec::with_capacity(own.len());
        let mut fields = Vec::with_capacity(own.len());
        for p in own {
            let known = by_number.get(p.number.as_str()).and_then(|entries| {
                let text = text(p);
                entries.iter().any(|e| e.text == text).then_some(text)
            });
            fields.push(known.as_ref().map(|_| p.text_fields().map(String::from)));
            texts.push(known);
        }
        Narrowing { texts, fields }
    }
}

/// The searched texts of the parts of the project the index holds as they are in memory, by
/// their place in the list it was built for ([`PartsIndex::narrowing`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Narrowing {
    texts: Vec<Option<String>>,
    /// The searched fields of the known parts as they were built for ([`Narrowing::fits`]).
    fields: Vec<Option<[String; TEXT_FIELDS.len()]>>,
}

impl Narrowing {
    /// Whether it still fits the parts `own`: as many, and every known one with the searched
    /// fields it was built for. Compares strings only, so a front end can keep it across
    /// frames and build it again when an edit made it no longer fit.
    pub fn fits(&self, own: &[Part]) -> bool {
        own.len() == self.fields.len() && own.iter().zip(&self.fields).all(|(p, fields)| fields.as_ref().is_none_or(|fields| p.text_fields().iter().zip(fields).all(|(a, b)| *a == b.as_str())))
    }

    /// The number of parts known.
    pub fn len(&self) -> usize {
        self.texts.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Which of `own` (the list it was built for) may match all `words` (in lower case):
    /// those not known and those whose text holds every word. None when it cannot tell (a word
    /// holding a line end, or another list).
    fn narrow<'a>(&self, words: &[String], own: &'a [Part]) -> Option<Vec<&'a Part>> {
        if words.iter().any(|w| w.contains('\n')) || !self.fits(own) {
            return None;
        }
        Some(own.iter().zip(&self.texts).filter(|(_, text)| text.as_ref().is_none_or(|text| words.iter().all(|w| text.contains(w.as_str())))).map(|(p, _)| p).collect())
    }

    /// The parts of the project (`own`, the list it was built for) that may hold the filter
    /// text `text` as [`Part::matches_text`] looks for it: a list to filter as before, with
    /// fewer parts.
    pub fn filter_text<'a>(&self, text: &str, own: &'a [Part]) -> Vec<&'a Part> {
        if text.is_empty() {
            return own.iter().collect();
        }
        self.narrow(&[text.to_lowercase()], own).unwrap_or_else(|| own.iter().collect())
    }

    /// [`PartQuery::search`] of the parts of the project (`own`, the list it was built for)
    /// and `others` (the built-in catalog), with the same result.
    pub fn search(&self, query: &PartQuery, own: &[Part], others: &[&Part], revision: u64) -> SearchResult {
        let words: Vec<String> = query.q.as_deref().unwrap_or("").split_whitespace().map(str::to_lowercase).collect();
        let own: Vec<&Part> = if words.is_empty() { own.iter().collect() } else { self.narrow(&words, own).unwrap_or_else(|| own.iter().collect()) };
        let parts: Vec<Part> = own.into_iter().chain(others.iter().copied()).cloned().collect();
        query.search(&parts, revision)
    }
}

/// The index of the project folder `dir`, brought up to date with the library files of its
/// parts and written back when it changed. None when the folder cannot hold it: `.cache/` or
/// the index is a link, or `.cache/` cannot be written. Never fails otherwise: what cannot be
/// read is left out.
pub fn open(fs: &dyn FileSystem, dir: &Path) -> Option<(PartsIndex, Refresh)> {
    open_in(fs, dir, &library::part_dir())
}

/// [`open`] for the part files below `part_dir` of `dir` (`library/general/part/` of a project
/// folder, `parts/` of a parts folder), the 3D models beside them left out.
pub fn open_in(fs: &dyn FileSystem, dir: &Path, part_dir: &str) -> Option<(PartsIndex, Refresh)> {
    open_index::<Entry>(fs, dir, part_dir).map(|(files, refresh)| (PartsIndex { files }, refresh))
}

/// [`open_in`] for an index of entries `E` in its own file ([`Indexed::FILE`]): the entries by
/// the path of their part file in `dir`.
pub fn open_index<E: Indexed>(fs: &dyn FileSystem, dir: &Path, part_dir: &str) -> Option<(Files<E>, Refresh)> {
    open_index_gone(fs, dir, part_dir).map(|(index, refresh, _)| (index, refresh))
}

/// [`open_index`], with the entries of the index on disk whose part is gone (its file removed, or no
/// longer holding it) since it was written: none when it was built anew.
pub fn open_index_gone<E: Indexed>(fs: &dyn FileSystem, dir: &Path, part_dir: &str) -> Option<(Files<E>, Refresh, Vec<E>)> {
    let cache = dir.join(CACHE);
    let path = cache.join(E::FILE);
    if fs.link_target(&cache).is_some() || fs.link_target(&path).is_some() {
        return None;
    }
    fs.create_dir_all(&cache).ok()?;
    // The cache ignores itself, also in a folder whose `.gitignore` does not list it yet.
    let ignore = cache.join(".gitignore");
    if !fs.exists(&ignore) && fs.link_target(&ignore).is_none() {
        fs.create_new(&ignore, IGNORE).ok()?;
    }
    // Taken before the folder is listed (`stamps::check`); none: nothing can be written.
    let taken = stamps::now(fs, &cache)?;
    let known = fs.read(&path).ok().and_then(|bytes| decode::<E>(&bytes));
    let mut refresh = Refresh { rebuilt: known.is_none(), ..Default::default() };
    let known = known.unwrap_or_default();
    let all: Vec<Listed> = walk_listed(fs, &dir.join(part_dir)).into_iter().map(|(path, stat)| Listed { name: rel_path(dir, &path), path, stat }).collect();
    let names: std::collections::BTreeSet<String> = all.iter().map(|file| file.name.clone()).collect();
    let listed: Vec<&Listed> = all.iter().filter(|file| file.name.starts_with(part_dir) && file.name.ends_with(".json") && !file.name.ends_with(".mesh.json")).collect();
    let resolution = stamps::resolution(listed.iter().map(|file| &file.stat));
    let mut index = BTreeMap::new();
    for file in listed {
        let old = known.get(&file.name).and_then(|entries| Some((entries.first()?, entries)));
        // The entries of a file whose content is the one indexed before, with the files beside them now.
        let kept = |entries: &Vec<E>, stamp: Option<&Stamp>| {
            let mut entries = entries.clone();
            for (i, entry) in entries.iter_mut().enumerate() {
                if let Some(stamp) = stamp {
                    entry.set_stamp(stamp.clone());
                }
                let own = stem(&file.name, part_dir, (i > 0).then(|| entry.number()));
                entry.beside(&Beside { rel: &file.name, stem: &own, entry: None, names: &names });
            }
            entries
        };
        if let Some((_, entries)) = old.filter(|(first, _)| file.through(fs).is_some_and(|stat| first.stamp().holds(&stat, resolution))) {
            index.insert(file.name.clone(), kept(entries, None));
            continue;
        }
        let Ok(content) = fs.read(&file.path) else { continue };
        refresh.read += 1;
        let stamp = storable(file.stamp(fs, stamps::hash(&content), Some(taken)));
        match old.filter(|(first, _)| first.stamp().hash == stamp.hash) {
            Some((_, entries)) => {
                index.insert(file.name.clone(), kept(entries, Some(&stamp)));
            }
            None => {
                let Ok(read) = PartRecord::read(&content) else { continue };
                let Ok(variants) = read.variants() else { continue };
                let entries = std::iter::once(&read.part).chain(&variants).enumerate().map(|(i, part)| {
                    let own = stem(&file.name, part_dir, (i > 0).then_some(part.number.as_str()));
                    E::of(part, stamp.clone(), &Beside { rel: &file.name, stem: &own, entry: i.checked_sub(1).map(|i| &read.entries[i]), names: &names })
                });
                index.insert(file.name.clone(), entries.collect());
            }
        }
    }
    if refresh.rebuilt || index != known {
        refresh.written = encode(&index).is_some_and(|bytes| write(fs, &path, &bytes));
    }
    let holds = |name: &str, number: &str| index.get(name).is_some_and(|now: &Vec<E>| now.iter().any(|e| e.number() == number));
    let gone = known.into_iter().flat_map(|(name, entries)| entries.into_iter().filter(|e| !holds(&name, e.number())).collect::<Vec<_>>()).collect();
    Some((index, refresh, gone))
}

/// The [`Beside::stem`] of the part of the file `rel`, or of its variant `variant`.
fn stem<'a>(rel: &'a str, part_dir: &str, variant: Option<&str>) -> std::borrow::Cow<'a, str> {
    match variant {
        Some(number) => format!("{part_dir}{}", part_file::stem(number)).into(),
        None => rel.strip_suffix(".json").unwrap_or(rel).into(),
    }
}

/// Writes the index through a temporary file of a name of its own, made new: never through
/// a link or file another program put at its place. Whether it was written.
fn write(fs: &dyn FileSystem, path: &Path, bytes: &[u8]) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or(FILE);
    let tmp = path.with_file_name(format!("{name}.{:016x}.tmp", fs.nonce()));
    if fs.create_new(&tmp, bytes).is_err() {
        return false;
    }
    let done = fs.rename(&tmp, path).is_ok();
    if !done {
        let _ = fs.remove_file(&tmp);
    }
    done
}

#[cfg(test)]
mod tests;
