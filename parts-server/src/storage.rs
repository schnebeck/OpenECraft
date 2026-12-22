//! Data of the portal: parts, catalogs, history, accounts, favorites, files,
//! libraries (JSON documents shared by all projects, e.g. the company's forms) and
//! submissions (part proposals awaiting approval).
//! [`Store`] holds the rules (revisions, history, attachments); a [`Backend`] only
//! persists them: SQLite (default) or JSON files, the parts and catalogs in parts folders
//! ([`catalog_folders`]) beside them.

pub mod catalog_folders;
mod json;
pub mod outside;
pub mod sqlite;

use crate::auth::{sha256_hex, Account};
use crate::bundled::{self, Bundle};
use openecraft_parts::accessory::{accessories_of, mains_of};
use openecraft_parts::api::{Accessories, ExportInfo, HistoryRetention, Installed, PartQuery};
use openecraft_parts::portal::{brief, content, Attachment, AttachmentKind, Has, Catalog, ChangeKind, HistoryEntry, SearchResult, Submission};
use openecraft_parts::{default_catalog, ConnectionPoint, Mesh3d, Model2d, Part, Photometry, Shared};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io;
use std::path::Path;

/// Key of the note of the last clean-up of unused files (see [`Store::collect_garbage_if_changed`]).
const GARBAGE_NOTE: &str = "garbage_collected";

pub use json::JsonBackend;
pub use sqlite::{Compaction, SqliteBackend};

/// Which history entries of a part a backend removes. The newest entry of a part is
/// always kept: it tells who changed the part last (see [`Store::install`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryLimit {
    /// Entries kept per part.
    pub keep: usize,
    /// Entries of an earlier time (Unix time) are removed.
    pub before: Option<u64>,
}

impl Default for HistoryLimit {
    /// No limit.
    fn default() -> Self {
        HistoryLimit { keep: usize::MAX, before: None }
    }
}

impl HistoryLimit {
    /// The limit of `retention` at the time `now`.
    pub fn new(retention: HistoryRetention, now: u64) -> HistoryLimit {
        HistoryLimit { keep: retention.keep.max(1), before: retention.max_age_days.map(|d| now.saturating_sub(d.saturating_mul(86_400))) }
    }

    pub fn is_none(&self) -> bool {
        *self == HistoryLimit::default()
    }

    /// Whether an entry is removed: `position` 0 is the newest entry of its part.
    pub fn removes(&self, position: usize, time: u64) -> bool {
        position > 0 && (position >= self.keep || self.before.is_some_and(|b| time < b))
    }
}

/// History entries a backend removed, with the ids of the files they referred to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trimmed {
    pub entries: usize,
    pub files: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StorageKind {
    Sqlite,
    Json,
}

impl StorageKind {
    /// The explicit choice, otherwise JSON for `.json` files and SQLite for all others.
    pub fn resolve(choice: Option<StorageKind>, path: &Path) -> StorageKind {
        choice.unwrap_or(if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) { StorageKind::Json } else { StorageKind::Sqlite })
    }
}

/// One history entry with the part as of that change.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub number: String,
    pub entry: HistoryEntry,
    pub part: Option<Part>,
}

/// A file of an attachment.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredFile {
    pub id: String,
    pub name: String,
    pub data: Vec<u8>,
}

/// Everything a request changes, saved at once (all or nothing).
#[derive(Clone, Debug, Default)]
pub struct Change {
    pub revision: u64,
    pub parts: Vec<Part>,
    pub deleted: Vec<String>,
    /// Parts whose history so far is dropped, before `history` is added.
    pub purged: Vec<String>,
    pub history: Vec<Snapshot>,
    pub catalogs: Vec<Catalog>,
    pub deleted_catalogs: Vec<String>,
    pub accounts: Vec<Account>,
    pub deleted_accounts: Vec<String>,
    pub favorites: Vec<(String, Vec<String>)>,
    /// Libraries by name (JSON text).
    pub libraries: Vec<(String, String)>,
    /// Submissions awaiting approval.
    pub submissions: Vec<Submission>,
    pub deleted_submissions: Vec<String>,
    pub files: Vec<StoredFile>,
    /// Ids of files no part or history entry refers to any more.
    pub deleted_files: Vec<String>,
    /// Applied to the history of the parts in `history` after it was added.
    pub history_limit: HistoryLimit,
}

pub trait Backend: Send {
    fn kind(&self) -> &'static str;
    /// Revision of the last change (0: new database).
    fn revision(&self) -> u64;
    fn count(&self) -> io::Result<usize>;
    /// Parts that may contain all `words` (lower case) and have one of the `numbers`
    /// (any number if empty). The models are left out if `brief`.
    fn candidates(&self, words: &[String], numbers: &[String], brief: bool) -> io::Result<Vec<Part>>;
    fn part(&self, number: &str) -> io::Result<Option<Part>>;
    /// Calls `f` with every part, without its models, one at a time. The default
    /// loads them all first; a backend that can stream overrides it.
    /// The second argument is [`model_flags`] of the part, which `brief` parts have no
    /// models for: a backend that streams them keeps the flags apart (see
    /// [`Backend::fill_model_flags`]).
    fn each_brief(&self, f: &mut dyn FnMut(Part, u8)) -> io::Result<()> {
        for p in self.candidates(&[], &[], false)? {
            let flags = model_flags(&p);
            f(brief(&p), flags);
        }
        Ok(())
    }
    /// Notes the [`model_flags`] of the parts that have none noted yet (a database of
    /// an earlier version) and returns their number; a backend that does not keep
    /// them apart has nothing to do.
    fn fill_model_flags(&mut self) -> io::Result<usize> {
        Ok(0)
    }
    /// Numbers of the parts whose number is `number` in other letter case (and maybe
    /// `number` itself). The default searches; a backend with an index overrides it.
    fn same_number_any_case(&self, number: &str) -> io::Result<Vec<String>> {
        numbers_found_by_search(self, number)
    }
    /// The whole variants of the parts `bases` as (base, number); none where only the search index of
    /// the store tells them.
    fn variants_of(&self, _bases: &HashSet<&str>) -> Option<Vec<(String, String)>> {
        None
    }
    /// Number of parts per catalog id.
    fn catalog_counts(&self) -> io::Result<HashMap<String, usize>>;
    fn catalogs(&self) -> io::Result<Vec<Catalog>>;
    fn accounts(&self) -> io::Result<Vec<Account>>;
    /// History of a part, newest first.
    fn history(&self, number: &str) -> io::Result<Vec<Snapshot>>;
    fn favorites(&self, user: &str) -> io::Result<Vec<String>>;
    /// A library (JSON text) by name.
    fn library(&self, name: &str) -> io::Result<Option<String>>;
    /// Submissions awaiting approval, oldest first.
    fn submissions(&self) -> io::Result<Vec<Submission>>;
    fn file(&self, id: &str) -> io::Result<Option<StoredFile>>;
    /// Ids of all stored files.
    fn file_ids(&self) -> io::Result<Vec<String>>;
    /// Those of `ids` that no part and no history entry refers to.
    fn unused_files(&self, ids: &[String]) -> io::Result<Vec<String>>;
    /// A value the store keeps about itself (e.g. what the last clean-up saw). The
    /// default keeps nothing, so anything that depends on it is simply done again.
    fn note(&self, _key: &str) -> io::Result<Option<String>> {
        Ok(None)
    }
    fn set_note(&mut self, _key: &str, _value: &str) -> io::Result<()> {
        Ok(())
    }
    /// Ids of the files a part and its history refer to.
    fn file_refs(&self, number: &str) -> io::Result<Vec<String>> {
        let current = self.part(number)?.map(|p| p.attachments).unwrap_or_default();
        let history = self.history(number)?.into_iter().flat_map(|s| s.part.map(|p| p.attachments).unwrap_or_default());
        Ok(current.into_iter().chain(history).map(|a| a.id).collect())
    }
    fn commit(&mut self, change: Change) -> io::Result<()>;
    /// Removes the history entries of all parts the limit removes.
    fn trim_history(&mut self, limit: HistoryLimit) -> io::Result<Trimmed>;
    /// Size of the stored data (bytes; 0 if not known).
    fn size(&self) -> io::Result<u64> {
        Ok(0)
    }
    /// Starts compacting the database: a copy without free space is made without the
    /// backend (while the server goes on), see [`Compaction`]. `None` if there is
    /// nothing to compact.
    fn compaction(&self) -> Option<Compaction> {
        None
    }
    /// Takes the copy of a finished compaction in place of the database. Returns false
    /// (and drops the copy) if the database was changed in between.
    fn finish_compaction(&mut self, compaction: Compaction) -> io::Result<bool> {
        compaction.discard();
        Ok(false)
    }
    /// Compacts the database in place (blocking all requests until it is done).
    fn compact(&mut self) -> io::Result<()> {
        Ok(())
    }
    /// Reads again what other programs changed of the stored parts (the part files of
    /// [`catalog_folders`]); a database has nothing to read.
    fn refresh(&mut self) -> io::Result<Vec<catalog_folders::Outside>> {
        Ok(Vec::new())
    }
    /// The parts folders of a backend that keeps its parts there: what the looks for outside
    /// changes ([`outside`]) work on.
    fn folders(&mut self) -> Option<&mut catalog_folders::FolderBackend> {
        None
    }
}

pub fn open_backend(kind: StorageKind, path: &Path) -> io::Result<Box<dyn Backend>> {
    Ok(match kind {
        StorageKind::Sqlite => Box::new(SqliteBackend::open(path)?),
        StorageKind::Json => Box::new(JsonBackend::open(path)?),
    })
}

pub(crate) fn now_nanos() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The numbers of the parts a text search for `number` finds: the candidates of
/// [`Backend::same_number_any_case`] where no index answers it.
pub(crate) fn numbers_found_by_search<B: Backend + ?Sized>(backend: &B, number: &str) -> io::Result<Vec<String>> {
    let words: Vec<String> = number.split_whitespace().map(str::to_lowercase).collect();
    Ok(backend.candidates(&words, &[], true)?.into_iter().map(|p| p.number).collect())
}

pub struct Store {
    backend: Box<dyn Backend>,
    pub revision: u64,
    /// Kept in memory: needed for every authorized request.
    accounts: Vec<Account>,
    /// History kept per part.
    retention: HistoryRetention,
    /// What searches filter, sort and count, kept in memory ([`SlimIndex`]).
    slim: std::sync::Mutex<Option<SlimIndex>>,
    /// Whether the search index stays in memory between requests ([`Store::set_search_index`]).
    keep_index: bool,
}

/// The parts reduced to the fields a search reads (see [`slim`]), so that a search or
/// a list neither reads the database nor holds whole parts: only the parts of the
/// requested page are read in full. Kept up to date by [`Store::commit`]; dropped when
/// a commit fails and built again at the next request. It follows the commits of this
/// store only, not changes another process makes to the database: the server is the
/// only writer of its database, as [`Store::revision`] already assumes.
#[derive(Default)]
struct SlimIndex {
    revision: u64,
    parts: Vec<Part>,
    /// What the dashboard counts beyond the slim parts, in the order of `parts`.
    extras: Vec<Extra>,
    slot_of: HashMap<String, usize>,
}

impl SlimIndex {
    fn put(&mut self, part: Part, extra: Extra) {
        match self.slot_of.get(&part.number) {
            Some(&i) => {
                self.parts[i] = part;
                self.extras[i] = extra;
            }
            None => {
                self.slot_of.insert(part.number.clone(), self.parts.len());
                self.parts.push(part);
                self.extras.push(extra);
            }
        }
    }

    fn remove(&mut self, number: &str) {
        if let Some(i) = self.slot_of.remove(number) {
            self.parts.swap_remove(i);
            self.extras.swap_remove(i);
            if let Some(moved) = self.parts.get(i) {
                self.slot_of.insert(moved.number.clone(), i);
            }
        }
    }
}

/// Parts [`Store::full`] reads with one query: well below SQLite's limit on bound
/// parameters.
const FULL_BATCH: usize = 500;

/// Bit of [`model_flags`]: the part has a front view with drawing elements.
pub(crate) const HAS_2D: u8 = 1;
/// Bit of [`model_flags`]: the part has a 3D mesh with triangles.
pub(crate) const HAS_3D: u8 = 2;

/// Which models a part has, as the dashboard counts them ([`HAS_2D`], [`HAS_3D`]).
pub(crate) fn model_flags(p: &Part) -> u8 {
    let d2 = p.model_2d.as_ref().is_some_and(|m| !m.prims.is_empty());
    let d3 = p.model_3d.as_ref().is_some_and(|m| !m.triangles.is_empty());
    (u8::from(d2) * HAS_2D) | (u8::from(d3) * HAS_3D)
}

/// [`model_flags`] of the stored models of a part (their JSON), found without building
/// the models: the drawing elements and the triangles are only counted, which is many
/// times faster for large meshes. What this quick reading does not take (a value of
/// another shape) is read in full as before.
pub(crate) fn model_flags_of_json(json: &str) -> u8 {
    use serde::de::{Deserializer, IgnoredAny, SeqAccess, Visitor};
    use serde::Deserialize;

    /// The number of elements of a list, which are skipped.
    #[derive(Default)]
    struct Count(usize);
    impl<'de> Deserialize<'de> for Count {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Count, D::Error> {
            struct Counter;
            impl<'de> Visitor<'de> for Counter {
                type Value = Count;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("a list")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Count, A::Error> {
                    let mut n = 0;
                    while seq.next_element::<IgnoredAny>()?.is_some() {
                        n += 1;
                    }
                    Ok(Count(n))
                }
            }
            d.deserialize_seq(Counter)
        }
    }
    /// The number of drawing elements, each read (and dropped) so that an element this
    /// version cannot read fails as in the full reading.
    #[derive(Default)]
    struct Prims(usize);
    impl<'de> Deserialize<'de> for Prims {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Prims, D::Error> {
            struct Counter;
            impl<'de> Visitor<'de> for Counter {
                type Value = Prims;
                fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                    f.write_str("a list of drawing elements")
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Prims, A::Error> {
                    let mut n = 0;
                    while seq.next_element::<openecraft_parts::Prim2d>()?.is_some() {
                        n += 1;
                    }
                    Ok(Prims(n))
                }
            }
            d.deserialize_seq(Counter)
        }
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Front {
        prims: Prims,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Mesh {
        triangles: Count,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Models {
        model_2d: Option<Front>,
        model_3d: Option<Mesh>,
    }
    match serde_json::from_str::<Models>(json) {
        Ok(m) => (u8::from(m.model_2d.is_some_and(|f| f.prims.0 > 0)) * HAS_2D) | (u8::from(m.model_3d.is_some_and(|m| m.triangles.0 > 0)) * HAS_3D),
        Err(_) => model_flags(&join_models(Part::default(), Some(json))),
    }
}

/// The dashboard figures of a part that its slim copy leaves out: models (from
/// [`model_flags`]) and attached files.
#[derive(Clone, Copy, Debug, Default)]
struct Extra {
    models: u8,
    files: u32,
    file_size: u64,
    datasheet: bool,
    links: bool,
    eplan_macro: bool,
}

impl Extra {
    /// What the search offers as yes/no filters ([`Has`]).
    fn has(&self) -> Has {
        Has { model_3d: self.models & HAS_3D != 0, model_2d: self.models & HAS_2D != 0, datasheet: self.datasheet, eplan_macro: self.eplan_macro }
    }
}

fn extra(p: &Part, models: u8) -> Extra {
    Extra {
        models,
        files: p.attachments.len() as u32,
        file_size: p.attachments.iter().map(|a| a.size).sum(),
        // As the dashboard counts them: a datasheet field, link or file.
        datasheet: !p.datasheet_url().is_empty() || p.attachments.iter().any(|a| a.kind == AttachmentKind::Datasheet),
        links: !p.links.is_empty(),
        eplan_macro: !p.eplan_macro.trim().is_empty(),
    }
}

/// The fields of a part that [`PartQuery`] matches, sorts and counts.
fn slim(p: &Part) -> Part {
    Part {
        number: p.number.clone(),
        type_number: p.type_number.clone(),
        order_number: p.order_number.clone(),
        manufacturer: p.manufacturer.clone(),
        description: p.description.clone(),
        top_group: p.top_group,
        group: p.group.clone(),
        subgroup: p.subgroup.clone(),
        catalog: p.catalog.clone(),
        variant_of: p.variant_of.clone(),
        variant: p.variant.clone(),
        lifecycle: p.lifecycle,
        revision: p.revision,
        modified: p.modified,
        price: p.price,
        voltage: p.voltage.clone(),
        current: p.current.clone(),
        power: p.power.clone(),
        tech_data: p.tech_data.clone(),
        mounting_data: p.mounting_data.clone(),
        // For finding accessories (`Store::accessories`).
        accessories: p.accessories.clone(),
        fits: p.fits.clone(),
        // For the dashboard (`Store::dashboard`).
        width: p.width,
        height: p.height,
        ..Default::default()
    }
}

impl Store {
    /// Opens the database; a new one is filled with the example catalog and the
    /// bundled manufacturer catalogs (tests: the server keeps its parts in parts folders).
    #[cfg(test)]
    pub fn open(kind: StorageKind, path: &Path) -> io::Result<Store> {
        Store::open_with_parts(kind, path, None)
    }

    /// [`Store::open`] with the parts and catalogs in the parts folders below `parts`
    /// ([`catalog_folders::attach`]: the parts of an existing database are copied there first).
    pub fn open_with_parts(kind: StorageKind, path: &Path, parts: Option<&Path>) -> io::Result<Store> {
        let mut backend = open_backend(kind, path)?;
        if let Some(dir) = parts {
            backend = catalog_folders::attach(backend, dir)?;
        }
        let new = backend.revision() == 0 && backend.count()? == 0;
        let mut store = Store::with_backend(backend, default_catalog())?;
        if new {
            for bundle in bundled::all().map_err(io::Error::other)? {
                store.install(bundle)?;
            }
        }
        Ok(store)
    }

    /// Opens a backend; seeds it with `seed` if it is new.
    pub fn with_backend(backend: Box<dyn Backend>, seed: Vec<Part>) -> io::Result<Store> {
        let mut store = Store { revision: backend.revision(), accounts: backend.accounts()?, backend, retention: HistoryRetention::default(), slim: Default::default(), keep_index: true };
        // A new database beside parts folders that hold parts (a checkout) takes them as they are.
        if store.revision == 0 && store.backend.count()? == 0 {
            let time = now();
            let parts = seed.into_iter().map(|p| Part { revision: 1, modified: time, ..p }).collect();
            store.backend.commit(Change { revision: 1, parts, ..Default::default() })?;
            store.revision = 1;
        }
        Ok(store)
    }

    /// A store that is not persisted (tests).
    #[cfg(test)]
    pub fn in_memory(parts: Vec<Part>) -> Store {
        Store::with_backend(Box::new(JsonBackend::in_memory()), parts).unwrap()
    }

    #[cfg(test)]
    pub fn into_backend(self) -> Box<dyn Backend> {
        self.backend
    }

    pub fn kind(&self) -> &'static str {
        self.backend.kind()
    }

    pub fn retention(&self) -> HistoryRetention {
        self.retention
    }

    /// Keeps the search index in memory between requests (`true`, the default) or builds
    /// it for each search, list, dashboard and accessory lookup and drops it afterwards
    /// (`false`): little memory at rest, but every such request reads all parts.
    pub fn set_search_index(&mut self, keep: bool) {
        self.keep_index = keep;
        if !keep {
            *self.slim.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    /// Sets the history kept per part for the next changes ([`Store::trim_history`]
    /// applies it to the history there is).
    pub fn set_retention(&mut self, retention: HistoryRetention) {
        self.retention = HistoryRetention { keep: retention.keep.max(1), ..retention };
    }

    /// Removes the history entries `retention` does not keep from all parts, then the
    /// files only they referred to. Returns the number of removed entries and files.
    pub fn trim_history(&mut self, retention: HistoryRetention) -> io::Result<(usize, usize)> {
        // Removing history entries keeps the revision: the next clean-up must not be
        // skipped if the files they used are not removed here (an error, a stop).
        let trimmed = match self.backend.trim_history(HistoryLimit::new(retention, now())) {
            Ok(t) => t,
            Err(e) => {
                let _ = self.backend.set_note(GARBAGE_NOTE, "");
                return Err(e);
            }
        };
        if trimmed.entries > 0 {
            self.backend.set_note(GARBAGE_NOTE, "")?;
        }
        let files = self.remove_unused(trimmed.files)?;
        Ok((trimmed.entries, files))
    }

    /// Size of the stored data (bytes; 0 if not known).
    pub fn size(&self) -> io::Result<u64> {
        self.backend.size()
    }

    /// See [`Backend::compaction`].
    pub fn compaction(&self) -> Option<Compaction> {
        self.backend.compaction()
    }

    /// See [`Backend::finish_compaction`].
    pub fn finish_compaction(&mut self, compaction: Compaction) -> io::Result<bool> {
        self.backend.finish_compaction(compaction)
    }

    /// See [`Backend::compact`].
    pub fn compact(&mut self) -> io::Result<()> {
        self.backend.compact()
    }

    pub fn count(&self) -> io::Result<usize> {
        self.backend.count()
    }

    pub fn get(&self, number: &str) -> io::Result<Option<Part>> {
        self.backend.part(number)
    }

    /// Number of a part that differs from `number` only in case.
    pub fn other_case(&self, number: &str) -> io::Result<Option<String>> {
        let key = number.to_lowercase();
        Ok(self.backend.same_number_any_case(number)?.into_iter().find(|n| n != number && n.to_lowercase() == key))
    }

    /// The parts of the text and the numbers of `q`; `brief`: without their models,
    /// files and the like, which the yes/no filters ([`openecraft_parts::portal::Has`])
    /// need.
    fn candidates(&self, q: &PartQuery, brief: bool) -> io::Result<Vec<Part>> {
        let words: Vec<String> = q.q.as_deref().unwrap_or("").split_whitespace().map(str::to_lowercase).collect();
        self.backend.candidates(&words, &q.numbers, brief)
    }

    pub fn list(&self, q: &PartQuery) -> io::Result<(usize, Vec<Part>)> {
        // Without a limit (the exports) the page is every matching part: one scan of the
        // database reads them faster than looking each of them up.
        if !q.numbers.is_empty() || q.limit.is_none() {
            // The query briefs the page itself; the filters need the whole parts.
            return Ok(q.apply(&self.candidates(q, q.brief && q.attributes.is_empty())?));
        }
        let (total, page) = self.with_index(|index| q.apply_with(&index.parts, |i| index.extras[i].has()))?;
        Ok((total, self.full(page, q.brief)?))
    }

    pub fn search(&self, q: &PartQuery) -> io::Result<SearchResult> {
        if !q.numbers.is_empty() {
            // Whole parts (a list of favorites, not the database): the yes/no filters
            // and their facets need them; the query briefs the parts it returns.
            return Ok(q.search(&self.candidates(q, false)?, self.revision));
        }
        let mut result = self.with_index(|index| q.search_with(&index.parts, self.revision, |i| index.extras[i].has()))?;
        result.parts = self.full(std::mem::take(&mut result.parts), q.brief)?;
        Ok(result)
    }

    /// The accessories of `part` and the parts it fits, as [`Accessories::of`] over all
    /// parts, but found in the search index: only the parts found are read in full.
    pub fn accessories(&self, part: &Part) -> io::Result<Accessories> {
        let (accessories, fits) = self.with_slim(|parts| {
            let owned = |v: Vec<&Part>| v.into_iter().cloned().collect::<Vec<Part>>();
            (owned(accessories_of(parts, part)), owned(mains_of(parts, part)))
        })?;
        Ok(Accessories { accessories: self.full(accessories, true)?, fits: self.full(fits, true)? })
    }

    /// Builds the search index now (at startup) rather than at the first search.
    /// Returns the number of parts in it.
    pub fn warm_up(&self) -> io::Result<usize> {
        self.with_slim(|parts| parts.len())
    }

    /// The figures of the dashboard, as [`openecraft_parts::dashboard::dashboard`] over
    /// all parts, but counted in the search index (models from their noted flags): only
    /// the recently changed parts it lists are read in full.
    pub fn dashboard(&self, now: u64) -> io::Result<openecraft_parts::dashboard::Dashboard> {
        let mut d = self.with_index(|index| {
            // The slim parts have no models and no files: those come from the extras.
            let mut d = openecraft_parts::dashboard::dashboard(&index.parts, now);
            let x = &index.extras;
            let c = &mut d.coverage;
            c.model_2d = x.iter().filter(|e| e.models & HAS_2D != 0).count();
            c.model_3d = x.iter().filter(|e| e.models & HAS_3D != 0).count();
            c.files = x.iter().filter(|e| e.files > 0).count();
            c.datasheet = x.iter().filter(|e| e.datasheet).count();
            c.links = x.iter().filter(|e| e.links).count();
            d.files = x.iter().map(|e| e.files as usize).sum();
            d.file_size = x.iter().map(|e| e.file_size).sum();
            d
        })?;
        d.recent = self.full(std::mem::take(&mut d.recent), true)?;
        Ok(d)
    }

    /// Reads again the part files other programs changed (an edit, a `git pull`), as one
    /// revision: each changed, added or removed part gets a history entry that names no user,
    /// and a changed or added part the revision and time of it (written to its file), so that
    /// the update checks of the clients find it. Returns their number.
    pub fn reindex(&mut self) -> io::Result<usize> {
        let outside = self.backend.refresh();
        *self.slim.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let outside = outside?;
        let n = self.store_outside(outside)?;
        if n > 0 {
            *self.slim.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        Ok(n)
    }

    /// Stores the changes other programs made to the part files as one revision
    /// ([`Store::reindex`]).
    fn store_outside(&mut self, outside: Vec<catalog_folders::Outside>) -> io::Result<usize> {
        if outside.is_empty() {
            return Ok(0);
        }
        let revision = self.revision + 1;
        let time = now();
        let mut change = Change::default();
        for o in &outside {
            let (kind, part) = match &o.part {
                Some(p) => (if o.known { ChangeKind::Changed } else { ChangeKind::Created }, Some(Part { revision, modified: time, ..p.clone() })),
                // As a deletion through the server: the part as it was.
                None => (ChangeKind::Deleted, self.backend.history(&o.number)?.into_iter().next().and_then(|s| s.part)),
            };
            change.parts.extend(part.clone().filter(|_| o.part.is_some()));
            change.files.extend(o.files.iter().cloned());
            if o.part.is_none() {
                change.deleted.push(o.number.clone());
            }
            change.history.push(Snapshot { number: o.number.clone(), entry: HistoryEntry { revision, time, change: kind, ..Default::default() }, part });
        }
        self.commit(change, true)?;
        Ok(outside.len())
    }

    /// The folder of the parts folders, none on a database ([`outside::look`]).
    fn parts_dir(&mut self) -> Option<std::path::PathBuf> {
        self.backend.folders().map(|f| f.dir().to_path_buf())
    }

    /// The files of `listed` that are not as the server last read or wrote them, by their part.
    fn outside_groups(&mut self, listed: &outside::Seen) -> Vec<outside::Group> {
        self.backend.folders().map(|f| f.changed(listed)).unwrap_or_default()
    }

    /// Leaves out the groups whose files the server wrote as they are now.
    fn drop_own(&mut self, groups: &mut Vec<outside::Group>) {
        if let Some(folders) = self.backend.folders() {
            groups.retain(|g| !folders.own(g));
        }
    }

    /// Stores what other programs changed of the parts read by [`outside::look`]; returns the
    /// number of parts changed, added and removed. A change that is not stored is found again by
    /// the next look. The search index stays: the commit brings it up to date.
    fn take_outside(&mut self, read: Vec<(outside::Group, outside::Content)>) -> io::Result<usize> {
        let paths: Vec<String> = read.iter().flat_map(|(g, _)| g.files.iter().map(|(rel, _)| rel.clone())).collect();
        let Some(folders) = self.backend.folders() else { return Ok(0) };
        let done = folders.take(read).and_then(|outside| self.store_outside(outside));
        if done.is_err() {
            if let Some(folders) = self.backend.folders() {
                folders.unsee(paths);
            }
        }
        done
    }

    /// Notes the model flags of parts stored by an earlier version (see
    /// [`Backend::fill_model_flags`]); returns their number.
    pub fn fill_model_flags(&mut self) -> io::Result<usize> {
        let n = self.backend.fill_model_flags()?;
        if n > 0 {
            *self.slim.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        Ok(n)
    }

    /// Calls `f` with the parts of the search index, built first if needed.
    fn with_slim<R>(&self, f: impl FnOnce(&[Part]) -> R) -> io::Result<R> {
        self.with_index(|index| f(&index.parts))
    }

    /// Calls `f` with the search index, built first if needed.
    fn with_index<R>(&self, f: impl FnOnce(&SlimIndex) -> R) -> io::Result<R> {
        if !self.keep_index {
            return Ok(f(&self.build_index()?));
        }
        let mut slot = self.slim.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_ref().is_none_or(|s| s.revision != self.revision) {
            *slot = None;
            *slot = Some(self.build_index()?);
        }
        Ok(f(slot.get_or_insert_with(Default::default)))
    }

    /// The search index of the stored parts, read from the database.
    fn build_index(&self) -> io::Result<SlimIndex> {
        let mut index = SlimIndex { revision: self.revision, ..Default::default() };
        self.backend.each_brief(&mut |p, models| index.put(slim(&p), extra(&p, models)))?;
        Ok(index)
    }

    /// The stored parts of a page of the search index, in its order: read in batches
    /// the database takes at once, without their models if `brief_only`. A part the
    /// index lists but the database no longer has is left out (and logged) rather than
    /// answered with its slim copy, which lacks most fields.
    fn full(&self, page: Vec<Part>, brief_only: bool) -> io::Result<Vec<Part>> {
        let numbers: Vec<String> = page.iter().map(|s| s.number.clone()).collect();
        let mut found: HashMap<String, Part> = HashMap::with_capacity(numbers.len());
        for chunk in numbers.chunks(FULL_BATCH) {
            found.extend(self.backend.candidates(&[], chunk, brief_only)?.into_iter().map(|p| (p.number.clone(), p)));
        }
        Ok(page
            .into_iter()
            .filter_map(|s| match found.remove(&s.number) {
                Some(p) if brief_only => Some(brief(&p)),
                Some(p) => Some(p),
                None => {
                    log::warn!("part {} is in the search index but not in the database", s.number);
                    None
                }
            })
            .collect())
    }

    /// All parts (tests).
    #[cfg(test)]
    pub fn all_parts(&self) -> io::Result<Vec<Part>> {
        self.candidates(&PartQuery::default(), false)
    }

    /// All parts with their models (every model in memory at once: tests only).
    #[cfg(test)]
    pub fn all(&self) -> io::Result<Vec<Part>> {
        Ok(PartQuery::default().apply(&self.candidates(&PartQuery::default(), false)?).1)
    }

    /// Saves a change as the next revision (if it changes parts or catalogs), then
    /// removes the files the changed parts no longer use (see [`Store::remove_unused`]).
    fn commit(&mut self, mut change: Change, new_revision: bool) -> io::Result<()> {
        change.revision = if new_revision { self.revision + 1 } else { self.revision };
        change.history_limit = HistoryLimit::new(self.retention, now());
        let mut files = Vec::new();
        for number in change.parts.iter().map(|p| &p.number).chain(&change.deleted) {
            files.extend(self.file_refs(number)?);
        }
        // The files the new versions keep stay: an import or a new attachment then need
        // no search through all parts and their history.
        let kept: HashSet<&str> = change.parts.iter().flat_map(|p| p.attachments.iter().map(|a| a.id.as_str())).collect();
        files.retain(|id| !kept.contains(id.as_str()));
        let accounts = change.accounts.clone();
        let deleted = change.deleted_accounts.clone();
        let revision = change.revision;
        let slim_parts: Vec<(Part, Extra)> = change.parts.iter().map(|p| (slim(p), extra(p, model_flags(p)))).collect();
        let removed = change.deleted.clone();
        let before = self.revision;
        if let Err(e) = self.backend.commit(change) {
            *self.slim.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Err(e);
        }
        self.revision = revision;
        {
            let mut slot = self.slim.lock().unwrap_or_else(|e| e.into_inner());
            match slot.as_mut() {
                Some(index) if index.revision == before => {
                    for n in &removed {
                        index.remove(n);
                    }
                    for (p, x) in slim_parts {
                        index.put(p, x);
                    }
                    index.revision = revision;
                }
                _ => *slot = None,
            }
        }
        for a in accounts {
            match self.accounts.iter_mut().find(|x| x.user.name == a.user.name) {
                Some(x) => *x = a,
                None => self.accounts.push(a),
            }
        }
        self.accounts.retain(|a| !deleted.contains(&a.user.name));
        // The change itself is saved; a file left over here is removed by the next
        // clean-up at startup.
        if let Err(e) = self.remove_unused(files) {
            log::warn!("unused files not removed: {e}");
        }
        Ok(())
    }

    /// Ids of the files a part and its history refer to.
    fn file_refs(&self, number: &str) -> io::Result<Vec<String>> {
        self.backend.file_refs(number)
    }

    /// Deletes those of the files that no part and no history entry refers to (files
    /// stay as long as an older version of a part in the history needs them).
    /// Returns the number of deleted files.
    fn remove_unused(&mut self, mut ids: Vec<String>) -> io::Result<usize> {
        ids.sort();
        ids.dedup();
        if ids.is_empty() {
            return Ok(0);
        }
        // The logos of the catalogs are files too.
        let logos: Vec<String> = self.backend.catalogs()?.into_iter().filter_map(|c| c.logo.map(|l| l.id)).collect();
        let unused: Vec<String> = self.backend.unused_files(&ids)?.into_iter().filter(|id| !logos.contains(id)).collect();
        let n = unused.len();
        if n > 0 {
            self.backend.commit(Change { revision: self.revision, deleted_files: unused, ..Default::default() })?;
        }
        Ok(n)
    }

    /// Deletes all files nothing refers to any more (e.g. left by earlier versions).
    pub fn collect_garbage(&mut self) -> io::Result<usize> {
        let ids = self.backend.file_ids()?;
        let n = self.remove_unused(ids)?;
        let state = self.garbage_state()?;
        if let Err(e) = self.backend.set_note(GARBAGE_NOTE, &state) {
            log::warn!("clean-up not noted, it runs again at the next start: {e}");
        }
        Ok(n)
    }

    /// Like [`Store::collect_garbage`], but skipped (`None`) when neither the revision
    /// nor the number of stored files changed since the last clean-up: the search for
    /// unused files reads every part and its whole history, which takes many minutes
    /// on a large database. Skipping never deletes anything; a file left over is then
    /// removed by the next clean-up after a change.
    pub fn collect_garbage_if_changed(&mut self) -> io::Result<Option<usize>> {
        let state = self.garbage_state()?;
        if self.backend.note(GARBAGE_NOTE)?.as_deref() == Some(state.as_str()) {
            return Ok(None);
        }
        self.collect_garbage().map(Some)
    }

    /// What a clean-up depends on: the version of the server (which decides what
    /// counts as used), the revision and the number of stored files.
    fn garbage_state(&self) -> io::Result<String> {
        Ok(format!("{} {} {}", env!("CARGO_PKG_VERSION"), self.revision, self.backend.file_ids()?.len()))
    }

    /// Inserts or replaces parts as one revision. Parts equal to the stored version
    /// are left as they are. Returns the stored parts, with whether each was created.
    pub fn put_parts(&mut self, user: &str, parts: Vec<Part>) -> io::Result<Vec<(Part, bool)>> {
        self.put_parts_with_files(user, parts, Vec::new())
    }

    /// [`Store::put_parts`] with the files the parts' attachments name, stored in the same
    /// revision (an import of a parts folder).
    pub fn put_parts_with_files(&mut self, user: &str, parts: Vec<Part>, files: Vec<StoredFile>) -> io::Result<Vec<(Part, bool)>> {
        let revision = self.revision + 1;
        let time = now();
        let mut change = Change::default();
        let mut out = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let given = parts.len();
        for part in self.with_variants(parts)? {
            let old = match seen.get(&part.number) {
                Some(&i) => Some(change.parts[i].clone()),
                None => self.backend.part(&part.number)?,
            };
            if let Some(old) = old.as_ref().filter(|o| content(o) == content(&part)) {
                out.push((old.clone(), false));
                continue;
            }
            let stored = Part { revision, modified: time, ..part };
            let kind = if old.is_some() { ChangeKind::Changed } else { ChangeKind::Created };
            change.history.push(Snapshot {
                number: stored.number.clone(),
                entry: HistoryEntry { revision, time, user: user.into(), change: kind, ..Default::default() },
                part: Some(stored.clone()),
            });
            match seen.get(&stored.number) {
                Some(&i) => change.parts[i] = stored.clone(),
                None => {
                    seen.insert(stored.number.clone(), change.parts.len());
                    change.parts.push(stored.clone());
                }
            }
            out.push((stored, old.is_none()));
        }
        if !change.parts.is_empty() {
            let used: HashSet<&str> = change.parts.iter().flat_map(|p| p.attachments.iter().map(|a| a.id.as_str())).collect();
            change.files = files.into_iter().filter(|f| used.contains(f.id.as_str())).collect();
            self.commit(change, true)?;
        }
        out.truncate(given);
        Ok(out)
    }

    /// `parts` as they are stored: one that takes fields from a base the server knows is a whole
    /// variant of it (`openecraft_parts::variant`), and after them the variants of the changed ones
    /// that are not among `parts`, following their base within its catalog.
    fn with_variants(&self, mut parts: Vec<Part>) -> io::Result<Vec<Part>> {
        if parts.iter().any(Part::inherits) {
            let mut bases: HashMap<String, Part> = HashMap::new();
            let own: HashMap<&str, &Part> = parts.iter().map(|p| (p.number.as_str(), p)).collect();
            let mut wanted: Vec<String> = parts.iter().filter(|p| p.inherits()).map(|p| p.variant_of.clone()).collect();
            while let Some(number) = wanted.pop() {
                if own.contains_key(number.as_str()) || bases.contains_key(&number) {
                    continue;
                }
                if let Some(base) = self.backend.part(&number)? {
                    wanted.extend(base.inherits().then(|| base.variant_of.clone()));
                    bases.insert(number, base);
                }
            }
            let find = |n: &str| own.get(n).copied().or_else(|| bases.get(n));
            let mut whole = Vec::new();
            for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.inherits()) {
                if let Some(mut variant) = openecraft_parts::variant::adopt(p, &find) {
                    // The ID it has on the server stays.
                    if let Some(old) = self.backend.part(&p.number)?.filter(|old| old.is_variant() && old.variant_of == variant.variant_of) {
                        variant.variant = old.variant;
                    }
                    whole.push((i, variant));
                }
            }
            for (i, variant) in whole {
                parts[i] = variant;
            }
        }
        let given: HashSet<&str> = parts.iter().map(|p| p.number.as_str()).collect();
        let listed = match self.backend.variants_of(&given) {
            Some(list) => list,
            None => self.with_slim(|all| all.iter().filter(|p| p.is_variant() && given.contains(p.variant_of.as_str())).map(|p| (p.variant_of.clone(), p.number.clone())).collect())?,
        };
        let mut following = Vec::new();
        for (base, number) in listed.into_iter().filter(|(_, number)| !given.contains(number.as_str())) {
            let (Some(old), Some(new), Some(variant)) = (self.backend.part(&base)?, parts.iter().rev().find(|p| p.number == base), self.backend.part(&number)?) else { continue };
            if content(&old) != content(new) && variant.catalog.eq_ignore_ascii_case(&old.catalog) {
                following.push(openecraft_parts::variant::follow(&old, new, &variant, &|_| false));
            }
        }
        following.sort_by(|a, b| a.number.cmp(&b.number));
        parts.extend(following);
        Ok(parts)
    }

    /// Removes a part. Returns false if it did not exist.
    pub fn delete(&mut self, user: &str, number: &str) -> io::Result<bool> {
        let Some(old) = self.backend.part(number)? else { return Ok(false) };
        let entry = HistoryEntry { revision: self.revision + 1, time: now(), user: user.into(), change: ChangeKind::Deleted, ..Default::default() };
        let change = Change { deleted: vec![number.into()], history: vec![Snapshot { number: number.into(), entry, part: Some(old) }], ..Default::default() };
        self.commit(change, true)?;
        Ok(true)
    }

    /// Removes a part on request with its older versions and the files only they use: what
    /// stays is who removed it, when and why. Returns false if the part did not exist.
    pub fn remove(&mut self, user: &str, number: &str, reason: &str) -> io::Result<bool> {
        if self.backend.part(number)?.is_none() {
            return Ok(false);
        }
        let entry = HistoryEntry { revision: self.revision + 1, time: now(), user: user.into(), change: ChangeKind::Removed, reason: reason.into() };
        let history = vec![Snapshot { number: number.into(), entry, part: None }];
        self.commit(Change { deleted: vec![number.into()], purged: vec![number.into()], history, ..Default::default() }, true)?;
        Ok(true)
    }

    /// Whether a part was removed on request and not added again since.
    pub fn removed(&self, number: &str) -> io::Result<bool> {
        Ok(self.backend.history(number)?.first().is_some_and(|s| s.entry.change == ChangeKind::Removed))
    }

    /// The manufacturers of the stored parts and catalogs as they are spelled, sorted.
    pub fn manufacturers(&self) -> io::Result<Vec<String>> {
        let mut names: BTreeSet<String> = self.with_slim(|parts| parts.iter().map(|p| p.manufacturer.clone()).collect())?;
        names.extend(self.catalogs()?.into_iter().map(|c| c.manufacturer));
        names.remove("");
        Ok(names.into_iter().collect())
    }

    pub fn history(&self, number: &str) -> io::Result<Vec<HistoryEntry>> {
        Ok(self.backend.history(number)?.into_iter().map(|s| s.entry).collect())
    }

    /// The part as of a change.
    pub fn history_part(&self, number: &str, revision: u64) -> io::Result<Option<Part>> {
        Ok(self.backend.history(number)?.into_iter().find(|s| s.entry.revision == revision).and_then(|s| s.part))
    }

    /// Catalogs with their number of parts.
    pub fn catalogs(&self) -> io::Result<Vec<Catalog>> {
        let counts = self.backend.catalog_counts()?;
        let mut list = self.backend.catalogs()?;
        for c in &mut list {
            c.parts = counts.get(&c.id.to_lowercase()).copied().unwrap_or(0);
        }
        list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        Ok(list)
    }

    pub fn catalog(&self, id: &str) -> io::Result<Option<Catalog>> {
        Ok(self.catalogs()?.into_iter().find(|c| c.id.eq_ignore_ascii_case(id)))
    }

    /// Stores a catalog; its logo stays as it is ([`Store::set_logo`] changes it).
    pub fn put_catalog(&mut self, catalog: Catalog) -> io::Result<Catalog> {
        let logo = self.catalog(&catalog.id)?.and_then(|c| c.logo);
        let stored = Catalog { modified: now(), parts: 0, logo, ..catalog };
        self.commit(Change { catalogs: vec![stored.clone()], ..Default::default() }, true)?;
        Ok(self.catalog(&stored.id)?.unwrap_or(stored))
    }

    pub fn delete_catalog(&mut self, id: &str) -> io::Result<()> {
        let logo = self.catalog(id)?.and_then(|c| c.logo);
        self.commit(Change { deleted_catalogs: vec![id.into()], ..Default::default() }, true)?;
        self.remove_unused(logo.into_iter().map(|l| l.id).collect())?;
        Ok(())
    }

    /// Sets (`Some((file name, image))`) or removes the logo of a catalog. `None` if
    /// the catalog does not exist.
    pub fn set_logo(&mut self, id: &str, logo: Option<(&str, Vec<u8>)>) -> io::Result<Option<Catalog>> {
        let Some(mut catalog) = self.catalog(id)? else { return Ok(None) };
        let old = catalog.logo.take();
        let mut files = Vec::new();
        if let Some((name, data)) = logo {
            let file_id = sha256_hex(&data);
            catalog.logo = Some(Attachment { id: file_id.clone(), name: name.into(), kind: AttachmentKind::Image, size: data.len() as u64 });
            files.push(StoredFile { id: file_id, name: name.into(), data });
        }
        let stored = Catalog { modified: now(), parts: 0, ..catalog };
        self.commit(Change { catalogs: vec![stored.clone()], files, ..Default::default() }, true)?;
        self.remove_unused(old.into_iter().map(|l| l.id).collect())?;
        self.catalog(&stored.id)
    }

    /// Installs a bundled catalog: stores the catalog if it is missing or has another
    /// version, adds its new parts and updates the parts nobody but the installer has
    /// changed. Parts users changed or deleted, and parts of another catalog with the
    /// same number, are kept.
    pub fn install(&mut self, bundle: Bundle) -> io::Result<Installed> {
        let mut result = Installed::default();
        let Bundle { catalog, parts, logo, .. } = bundle;
        if self.catalog(&catalog.id)?.is_none_or(|c| c.version != catalog.version) {
            self.put_catalog(catalog.clone())?;
        }
        // The bundled logo while the catalog has none (also after it was removed).
        if let Some(svg) = logo.filter(|_| self.catalog(&catalog.id).ok().flatten().is_some_and(|c| c.logo.is_none())) {
            self.set_logo(&catalog.id, Some((&format!("{}.svg", catalog.id), svg.as_bytes().to_vec())))?;
        }
        let mut changed = Vec::new();
        for part in parts {
            let old = self.backend.part(&part.number)?;
            if old.as_ref().is_some_and(|o| content(o) == content(&part)) {
                continue;
            }
            let by_user = self.backend.history(&part.number)?.first().is_some_and(|s| s.entry.user != bundled::INSTALLER);
            let other_catalog = old.as_ref().is_some_and(|o| !o.catalog.eq_ignore_ascii_case(&catalog.id));
            if by_user || other_catalog {
                result.kept.push(part.number);
                continue;
            }
            match old {
                Some(_) => result.updated += 1,
                None => result.added += 1,
            }
            changed.push(part);
        }
        if !changed.is_empty() {
            self.put_parts(bundled::INSTALLER, changed)?;
        }
        Ok(result)
    }

    pub fn accounts(&self) -> &[Account] {
        &self.accounts
    }

    /// A copy of the whole database (parts with history and files, catalogs, accounts,
    /// favorites, submissions) as one SQLite file, which the server opens with `--data`
    /// or copies with `--migrate-from`. Its `meta` table keeps the fields of `info`
    /// (the version of the server, `export.` before their names).
    pub fn backup(&self, info: &ExportInfo) -> io::Result<Vec<u8>> {
        let dir = std::env::temp_dir().join(format!("openecraft-backup-{}-{}", std::process::id(), now_nanos()));
        // The copy holds the password hashes: only this user may read it.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&dir)?;
        #[cfg(not(unix))]
        std::fs::create_dir(&dir)?;
        let path = dir.join("backup.sqlite");
        let copy = || {
            let mut target = SqliteBackend::open(&path)?;
            migrate(self.backend.as_ref(), &mut target)?;
            for (key, value) in info.fields() {
                target.set_meta(&format!("export.{key}"), &value)?;
            }
            drop(target);
            std::fs::read(&path)
        };
        let result = copy();
        std::fs::remove_dir_all(&dir).ok();
        result
    }

    pub fn account(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.user.name.eq_ignore_ascii_case(name))
    }

    /// Account of a session token.
    pub fn session(&self, token: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.has_session(token))
    }

    pub fn put_account(&mut self, account: Account) -> io::Result<()> {
        self.commit(Change { accounts: vec![account], ..Default::default() }, false)
    }

    pub fn delete_account(&mut self, name: &str) -> io::Result<()> {
        self.commit(Change { deleted_accounts: vec![name.into()], ..Default::default() }, false)
    }

    pub fn favorites(&self, user: &str) -> io::Result<Vec<String>> {
        self.backend.favorites(user)
    }

    pub fn set_favorites(&mut self, user: &str, numbers: Vec<String>) -> io::Result<()> {
        self.commit(Change { favorites: vec![(user.into(), numbers)], ..Default::default() }, false)
    }

    pub fn library(&self, name: &str) -> io::Result<Option<String>> {
        self.backend.library(name)
    }

    /// Stores a library (JSON text), replacing the one of that name.
    pub fn put_library(&mut self, name: &str, json: String) -> io::Result<()> {
        self.commit(Change { libraries: vec![(name.into(), json)], ..Default::default() }, false)
    }

    /// Submissions awaiting approval, oldest first.
    pub fn submissions(&self) -> io::Result<Vec<Submission>> {
        self.backend.submissions()
    }

    pub fn put_submission(&mut self, submission: Submission) -> io::Result<()> {
        self.commit(Change { submissions: vec![submission], ..Default::default() }, false)
    }

    /// Removes a submission (approved or rejected); false if it did not exist.
    pub fn delete_submission(&mut self, id: &str) -> io::Result<bool> {
        if !self.submissions()?.iter().any(|s| s.id == id) {
            return Ok(false);
        }
        self.commit(Change { deleted_submissions: vec![id.into()], ..Default::default() }, false)?;
        Ok(true)
    }

    /// Stores a file and attaches it to a part (a file of the same name, in any case, is
    /// replaced). The name is made one a parts folder can hold ([`catalog_folders::safe_name`]).
    /// `None` if the part does not exist.
    pub fn attach(&mut self, user: &str, number: &str, name: &str, kind: Option<AttachmentKind>, data: Vec<u8>) -> io::Result<Option<Part>> {
        let Some(mut part) = self.backend.part(number)? else { return Ok(None) };
        let name = catalog_folders::safe_name(name);
        let id = sha256_hex(&data);
        let attachment = Attachment { id: id.clone(), name: name.clone(), kind: kind.unwrap_or_else(|| AttachmentKind::guess(&name)), size: data.len() as u64 };
        part.attachments.retain(|a| a.name.to_lowercase() != name.to_lowercase());
        part.attachments.push(attachment);
        let file = StoredFile { id, name, data };
        self.put_with_files(user, part, vec![file])
    }

    /// Removes an attachment from a part (the file stays for older versions).
    pub fn detach(&mut self, user: &str, number: &str, id: &str) -> io::Result<Option<Part>> {
        let Some(mut part) = self.backend.part(number)? else { return Ok(None) };
        let before = part.attachments.len();
        part.attachments.retain(|a| a.id != id);
        if part.attachments.len() == before {
            return Ok(None);
        }
        self.put_with_files(user, part, Vec::new())
    }

    fn put_with_files(&mut self, user: &str, part: Part, files: Vec<StoredFile>) -> io::Result<Option<Part>> {
        let revision = self.revision + 1;
        let time = now();
        let stored = Part { revision, modified: time, ..part };
        let entry = HistoryEntry { revision, time, user: user.into(), change: ChangeKind::Changed, ..Default::default() };
        let change = Change {
            parts: vec![stored.clone()],
            history: vec![Snapshot { number: stored.number.clone(), entry, part: Some(stored.clone()) }],
            files,
            ..Default::default()
        };
        self.commit(change, true)?;
        Ok(Some(stored))
    }

    pub fn file(&self, id: &str) -> io::Result<Option<StoredFile>> {
        self.backend.file(id)
    }
}

/// The models of a part as they are stored (keys as `serde_json::json!` sorts them).
#[derive(serde::Serialize)]
pub(crate) struct ModelsRef<'a> {
    connection_points: &'a [ConnectionPoint],
    eplan_variants: &'a [Shared<serde_json::Value>],
    model_2d: &'a Option<Shared<Model2d>>,
    model_3d: &'a Option<Shared<Mesh3d>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    photometry: &'a Option<Shared<Photometry>>,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct Models {
    connection_points: Vec<ConnectionPoint>,
    eplan_variants: Vec<Shared<serde_json::Value>>,
    model_2d: Option<Shared<Model2d>>,
    model_3d: Option<Shared<Mesh3d>>,
    photometry: Option<Shared<Photometry>>,
}

/// Part data without the models, and the models (stored apart, so lists stay small).
pub(crate) fn split_models(part: &Part) -> (Part, Option<ModelsRef<'_>>) {
    let models = (part.model_2d.is_some() || part.model_3d.is_some() || part.photometry.is_some() || !part.connection_points.is_empty() || !part.eplan_variants.is_empty()).then(|| {
        ModelsRef { connection_points: &part.connection_points, eplan_variants: &part.eplan_variants, model_2d: &part.model_2d, model_3d: &part.model_3d, photometry: &part.photometry }
    });
    (brief(part), models)
}

pub(crate) fn join_models(mut part: Part, models: Option<&str>) -> Part {
    let Some(models) = models else { return part };
    // At once; a model this version cannot read is left out alone.
    if let Ok(m) = serde_json::from_str::<Models>(models) {
        (part.connection_points, part.eplan_variants, part.model_2d, part.model_3d, part.photometry) = (m.connection_points, m.eplan_variants, m.model_2d, m.model_3d, m.photometry);
    } else if let Ok(m) = serde_json::from_str::<serde_json::Value>(models) {
        part.model_2d = serde_json::from_value(m["model_2d"].clone()).unwrap_or(None);
        part.model_3d = serde_json::from_value(m["model_3d"].clone()).unwrap_or(None);
        part.photometry = serde_json::from_value(m["photometry"].clone()).unwrap_or(None);
        part.connection_points = serde_json::from_value(m["connection_points"].clone()).unwrap_or_default();
        part.eplan_variants = serde_json::from_value(m["eplan_variants"].clone()).unwrap_or_default();
    }
    part
}

/// Lower case text the search words are looked up in.
pub(crate) fn search_text(p: &Part) -> String {
    let name = openecraft_parts::tidy::manufacturer_name(&p.manufacturer).unwrap_or("");
    [p.number.as_str(), &p.type_number, &p.order_number, &p.manufacturer, &p.description, &p.group, &p.subgroup, &p.catalog, name]
        .iter()
        .map(|s| s.to_lowercase())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Copies all data of one backend into an empty one (change of the storage).
pub fn migrate(from: &dyn Backend, to: &mut dyn Backend) -> io::Result<usize> {
    let parts = from.candidates(&[], &[], false)?;
    let mut change = Change { revision: from.revision().max(1), catalogs: from.catalogs()?, accounts: from.accounts()?, ..Default::default() };
    for id in change.catalogs.iter().filter_map(|c| c.logo.as_ref().map(|l| l.id.clone())).collect::<Vec<_>>() {
        if !change.files.iter().any(|f| f.id == id) {
            change.files.extend(from.file(&id)?);
        }
    }
    for p in &parts {
        let history = from.history(&p.number)?;
        let attachments = p.attachments.iter().chain(history.iter().flat_map(|s| s.part.iter().flat_map(|p| &p.attachments)));
        for a in attachments {
            if !change.files.iter().any(|f| f.id == a.id) {
                change.files.extend(from.file(&a.id)?);
            }
        }
        change.history.extend(history.into_iter().rev());
    }
    for a in &change.accounts {
        change.favorites.push((a.user.name.clone(), from.favorites(&a.user.name)?));
    }
    let n = parts.len();
    change.parts = parts;
    change.submissions = from.submissions()?;
    to.commit(change)?;
    Ok(n)
}

#[cfg(test)]
mod tests;
