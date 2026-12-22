//! Changes other programs make to the parts folders of a running server (an edit, a `git pull`, a
//! file dropped beside a part, #1071), looked for at an interval ([`watch`]).
//!
//! - A look lists the folders and compares the size and times of every file with those the server
//!   saw last ([`Seen`]); a folder nothing changed in costs that listing and no file is read.
//!   The files the server writes itself are noted as it writes them.
//! - The changed files are taken part by part ([`Group`]: the part file with its picture, 3D
//!   model and attached files), once they stayed the same for [`SETTLE`]: a file still being
//!   written waits for the next look. A part file that holds no part (cut short, a merge
//!   conflict) changes nothing until it is written again.
//! - Listing, waiting and reading happen without the store. It is locked to compare with what is
//!   known and to store the changes, [`BATCH`] parts at a time, so requests go on in between.

use super::catalog_folders::{take_in, CatalogFile, MARKER};
use super::{Store, StoredFile};
use openecraft_core::fsys::{FileSystem, Native, Stat};
use openecraft_core::storage::{part_file, stamps};
use openecraft_core::store::parts_folder::{self, CATALOG, FILES, PARTS};
use openecraft_parts::portal::Catalog;
use openecraft_parts::Part;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// How long a changed file has to stay as it is before it is read: longer than the step of the
/// times of any file system (2 s on FAT), so that no later write keeps the time it was read at.
const SETTLE: Duration = Duration::from_millis(2_500);
/// Parts stored at once, while requests wait.
const BATCH: usize = 20;

/// The size of a file and a hash of its times (on Unix also of the inode).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub len: u64,
    times: u64,
}

impl Mark {
    fn of(stat: &Stat) -> Mark {
        let mut times = DefaultHasher::new();
        (stat.modified, stat.changed, stat.inode).hash(&mut times);
        Mark { len: stat.len, times: times.finish() }
    }
}

/// The mark of the file `path` now, none when there is no file.
pub fn mark(path: &Path) -> io::Result<Option<Mark>> {
    match Native.stat(path) {
        Ok(stat) => Ok((!stat.is_dir).then(|| Mark::of(&stat))),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The files of the parts folders by their path below the folder of the parts
/// (`abb/parts/ABB/X.json`).
pub type Seen = HashMap<String, Mark>;

/// Whether a file of this name is one of the system or of a program that has another open, never
/// a file of a part.
pub fn junk(name: &str) -> bool {
    name.starts_with('.') || name.starts_with("~$") || name.ends_with(".tmp") || ["thumbs.db", "desktop.ini"].contains(&name.to_lowercase().as_str())
}

/// Lists the parts folders of the server below `dir`. Fails when a folder cannot be listed or the
/// marker of the server is missing (a share that is not there): never a listing with less files
/// than there are.
pub fn list(dir: &Path) -> io::Result<Seen> {
    if mark(&dir.join(MARKER))?.is_none() {
        return Err(io::Error::new(io::ErrorKind::NotFound, format!("{} is not there", dir.join(MARKER).display())));
    }
    let mut seen = Seen::new();
    for folder in Native.list(dir)?.into_iter().filter(|e| e.stat.is_dir && !e.name.starts_with('.')) {
        for entry in Native.list(&folder.path)? {
            let rel = format!("{}/{}", folder.name, entry.name);
            if entry.stat.is_dir && [PARTS, FILES].contains(&entry.name.as_str()) {
                walk(&entry.path, &rel, &mut seen)?;
            } else if entry.name == CATALOG {
                put(&mut seen, rel, &entry.path, &entry.stat);
            }
        }
    }
    Ok(seen)
}

fn walk(dir: &Path, rel: &str, seen: &mut Seen) -> io::Result<()> {
    for entry in Native.list(dir)? {
        let rel = format!("{rel}/{}", entry.name);
        if entry.stat.is_dir {
            walk(&entry.path, &rel, seen)?;
        } else if !junk(&entry.name) {
            put(seen, rel, &entry.path, &entry.stat);
        }
    }
    Ok(())
}

fn put(seen: &mut Seen, rel: String, path: &Path, stat: &Stat) {
    if let Some(stat) = stamps::through(&Native, path, stat) {
        seen.insert(rel, Mark::of(&stat));
    }
}

/// The parts folder and the name of the part (`SIE/3RT2015-1BB41`) the file `rel` belongs to; an
/// empty name for the `catalog.json`. None for a file of no part.
fn owner(rel: &str) -> Option<(&str, &str)> {
    let (folder, file) = rel.split_once('/')?;
    if file == CATALOG {
        return Some((folder, ""));
    }
    let (top, file) = file.split_once('/')?;
    if top == PARTS {
        return [".mesh.json", ".json", ".jpg"].iter().find_map(|end| file.strip_suffix(end)).map(|stem| (folder, stem));
    }
    // `<prefix>/<rest>/<file>`: the folder of the files of a part.
    let (end, _) = file.match_indices('/').nth(1)?;
    Some((folder, &file[..end]))
}

/// Files with their marks, none for one that is gone.
type Files = Vec<(String, Option<Mark>)>;

/// The changed files of one part.
#[derive(Clone, Debug)]
pub struct Group {
    pub folder: String,
    /// The part file without its folder and extension; empty for the `catalog.json`.
    pub stem: String,
    /// The changed files with their marks, none for one that is gone; for a part also its part
    /// file, picture and 3D model when they did not change ([`Group::mark`]).
    pub files: Files,
}

impl Group {
    /// The part file below the folder of the parts folder.
    pub fn rel(&self) -> String {
        format!("{PARTS}/{}.json", self.stem)
    }

    /// Notes the files as they are now, with the part file, picture and 3D model of the part: one
    /// the server writes before the group is stored is noticed by [`Group::holds`].
    fn mark(&mut self, dir: &Path) -> io::Result<()> {
        if !self.stem.is_empty() {
            for end in ["json", "jpg", "mesh.json"] {
                let rel = format!("{}/{PARTS}/{}.{end}", self.folder, self.stem);
                if !self.files.iter().any(|(file, _)| *file == rel) {
                    self.files.push((rel, None));
                }
            }
        }
        for (rel, now) in &mut self.files {
            *now = mark(&dir.join(rel.as_str()))?;
        }
        Ok(())
    }

    /// Whether the files are still as they were marked.
    pub fn holds(&self, dir: &Path) -> bool {
        self.files.iter().all(|(rel, now)| mark(&dir.join(rel)).is_ok_and(|m| m == *now))
    }
}

/// The files of `now` that are not as in `seen`, by their part.
pub fn changed(seen: &Seen, now: &Seen) -> Vec<Group> {
    let mut groups: BTreeMap<(&str, &str), Files> = BTreeMap::new();
    let new = now.iter().filter(|(rel, m)| seen.get(*rel) != Some(*m)).map(|(rel, m)| (rel, Some(*m)));
    let gone = seen.keys().filter(|rel| !now.contains_key(*rel)).map(|rel| (rel, None));
    for (rel, m) in new.chain(gone) {
        if let Some(owner) = owner(rel) {
            groups.entry(owner).or_default().push((rel.clone(), m));
        }
    }
    groups.into_iter().map(|((folder, stem), files)| Group { folder: folder.into(), stem: stem.into(), files }).collect()
}

/// What the changed files of a part hold now.
pub enum Content {
    /// The parts of the file (the part, then its variants) with the hash of the file, each with the
    /// files beside it that the server does not know yet.
    Part { parts: Vec<(Part, Vec<StoredFile>)>, hash: String },
    /// The `catalog.json`.
    Catalog(Box<Catalog>),
    Gone,
    /// The file holds no part (no catalog): what the server knew stays.
    Broken,
}

/// Reads the changed part of `group`; none when a file cannot be read now (another program has it
/// open): the next look finds it again.
fn read(dir: &Path, group: &Group) -> Option<Content> {
    let folder = dir.join(&group.folder);
    let rel = if group.stem.is_empty() { CATALOG.to_string() } else { group.rel() };
    let bytes = match Native.read(&folder.join(&rel)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(Content::Gone),
        Err(e) => {
            log::warn!("{}/{rel}: {e}", group.folder);
            return None;
        }
    };
    if group.stem.is_empty() {
        return Some(serde_json::from_slice::<CatalogFile>(&bytes).map_or(Content::Broken, |file| Content::Catalog(Box::new(file.catalog))));
    }
    let parts = parts_folder::read_parts(&Native, &folder, &rel, "");
    let Some(part) = parts.first().filter(|p| !p.number.trim().is_empty()) else { return Some(Content::Broken) };
    // A picture or model that cannot be read would be taken for a removed one.
    for (end, there) in [("jpg", !part.picture.is_empty()), ("mesh.json", part.model_3d.is_some())] {
        let path = folder.join(format!("{PARTS}/{}.{end}", group.stem));
        if !there && mark(&path).ok()?.is_some_and(|m| m.len > 0) {
            Native.read(&path).ok()?;
            return Some(Content::Broken);
        }
    }
    // A variant in the file of its base has the files beside it under its own number.
    let mut taken = Vec::with_capacity(parts.len());
    for (i, part) in parts.into_iter().enumerate() {
        let stem = if i == 0 { group.stem.clone() } else { part_file::stem(&part.number) };
        taken.push(take_in(&folder, &stem, part).ok()?);
    }
    Some(Content::Part { parts: taken, hash: stamps::hash(&bytes) })
}

fn lock(store: &Mutex<Store>) -> MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(|e| e.into_inner())
}

/// Looks once for changes made outside the server and stores them; returns the number of parts
/// changed, added and removed. `settle`: [`SETTLE`], shorter in tests.
pub fn look(store: &Mutex<Store>, settle: Duration) -> io::Result<usize> {
    let Some(dir) = lock(store).parts_dir() else { return Ok(0) };
    let listed = list(&dir)?;
    let mut groups = lock(store).outside_groups(&listed);
    drop(listed);
    if groups.is_empty() {
        return Ok(0);
    }
    for group in &mut groups {
        group.mark(&dir)?;
    }
    std::thread::sleep(settle);
    groups.retain(|g| g.holds(&dir));
    // What the server wrote since the listing is its own.
    lock(store).drop_own(&mut groups);
    // The parts there first: one whose file moved to another folder is found there before its
    // old file is missed.
    let gone = |g: &Group| !g.stem.is_empty() && !dir.join(&g.folder).join(g.rel()).is_file();
    groups.sort_by_cached_key(gone);
    let mut found = 0;
    for batch in groups.chunks(BATCH) {
        let read: Vec<(Group, Content)> = batch.iter().filter_map(|g| Some((g.clone(), read(&dir, g)?))).collect();
        found += lock(store).take_outside(read)?;
    }
    Ok(found)
}

/// Looks for changes made outside the server until it stops, `interval` after each look.
pub fn watch(store: &Mutex<Store>, interval: Duration) {
    let mut failed = false;
    loop {
        std::thread::sleep(interval);
        match look(store, SETTLE) {
            Ok(0) => failed = false,
            Ok(n) => {
                failed = false;
                log::info!("{n} parts changed outside the server: read again, with a history entry each");
            }
            // Said once, not at every look while a share is away.
            Err(e) if !failed => {
                failed = true;
                log::warn!("the folder of the parts cannot be looked at for changes: {e}");
            }
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
