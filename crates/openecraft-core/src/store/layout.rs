//! The project folder: `Name.oecproj` (JSON: name, format, project ID, standards)
//! next to `project.json` (the index of the split format), `pages/`, `data/`,
//! `documents/` (the embedded files by their hash, `storage::EMBEDDED` under another
//! name), `models/`, `.gitattributes` and `.gitignore`. A save writes what differs,
//! every file through a temporary file and a rename. Old project files (`.oec`,
//! `.oecp`, `.oecz`) become a folder with [`ProjectFolder::import`].
//! A save writes and removes only files that still hold what the project read from
//! them: what another program changed meanwhile (a pull) is kept and counted
//! ([`Saved::foreign`]). There is no database: the files are the project (ADR 0015).
//! Every save and commit records the hashes of the files and, before its first write of
//! the day, takes the daily backup; opening checks the files that changed since
//! ([`integrity`]).
//! shortcut: no journal over several files and no `.lock` yet, the operation journal (roadmap 3.26) takes over the crash safety

use super::cache::{self, Context};
use super::fold;
use super::history::{Touched, Writer};
use super::integrity::{self, Folded, BACKUP};
use super::split_folder::{self, Saved};
use super::parts_index::{self, PartsIndex};
use super::{Changeset, Loaded, Meta, ProjectStore, Revision};
use crate::archive::{self, ArchiveOptions, Conversion};
use crate::changes::ChangeSet;
use crate::fsys::{self, FileSystem, Fs, Stat};
use crate::model::page_graphics::{graphics_left_on, GraphicsSource};
use crate::phases;
use crate::model::{Page, Project};
use crate::storage::sections::{self, Codec};
use crate::storage::stamps::{self, Stamp, Table};
use crate::storage::{self, graphics, library, snapshots, Files, EMBEDDED};
use crate::working_copy::{self, Place};
use crate::zip::{self, ZipWriter};
use openecraft_i18n::{io_error, tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

mod drawn;
pub use drawn::{hold_drawings, Adopted, FolderGraphics};

pub const EXT: &str = "oecproj";
pub(crate) const DOCUMENTS: &str = "documents";
const MODELS: &str = "models";
/// The index of the split format on disk.
const INDEX_FILE: &str = "project.json";
const LIBRARY: &str = library::DIR;
const MANIFEST_FILE: &str = "manifest.json";
const PDF_FILE: &str = "project.pdf";
const ATTRIBUTES: &str = "# OpenECraft project folder: no conversion of line ends, merged record by record\n# (git config merge.openecraft.driver, see docs/command-line.md).\n*.oecproj -text\nproject.json -text merge=openecraft\npages/*.json -text merge=openecraft\ndata/**/*.json -text merge=openecraft\ndocuments/** binary\nmodels/** binary\nlibrary/**/*.json -text\nlibrary/*/part/**/*.json merge=openecraft\nlibrary/*/dictionary/*.json merge=openecraft\nlibrary/*/*.order.json merge=openecraft\nrevisions/** -text\nhistory/** -text\n*.jsonl -text\n";
/// The lines of [`ATTRIBUTES`] a folder of an older layout lacks, with the folder layout that
/// added them (9 the part files, 10 the dictionary, 11 the order of every kind, the parts' too, which
/// layout 9 and 10 named in a line of their own that stays, 16 the snapshots): the first save or commit of this version
/// adds those of the layouts after the folder's to the `.gitattributes` it has (`attribute_own_files`).
const LATER_ATTRIBUTES: [(u32, &str); 4] = [
    (9, "library/*/part/**/*.json merge=openecraft"),
    (10, "library/*/dictionary/*.json merge=openecraft"),
    (11, "library/*/*.order.json merge=openecraft"),
    (16, "revisions/** -text"),
];
/// Folders and file at the root of a project folder that are not the project (the entries of `IGNORE`).
const NON_PROJECT_DIRS: [&str; 5] = ["journal", CACHE, ".session", ".save", "output"];
/// The folder of the caches (open cache, search indexes), which can always be deleted and rebuilt.
pub const CACHE: &str = cache::DIR;
const NON_PROJECT_FILE: &str = integrity::BACKUP;
/// Layout of folders that develop builds converted into `project.oecdb` (with that file); no longer read.
const DB_LAYOUT: u32 = 3;
const IGNORE: &str = "# OpenECraft: what is not the project (history/ is committed)\n/journal/\n/.cache/\n/.session/\n/.save/\n.lock\n*.tmp\n/output/\n/backup.oecz\n";

/// The files of a folder as they were when its project was read or last saved, by path in
/// the folder: their stamps (`storage::stamps`; `documents/` files by their name: no hash)
/// and their SHA-256 hashes, which the record keeps beside the BLAKE3 ones for the builds
/// before ([`Folded`]).
#[derive(Clone, Debug, Default)]
struct Seen {
    stamps: Table,
    sha256: BTreeMap<String, String>,
}

impl Seen {
    /// The file `rel` holds `content` as it was seen.
    fn holds(&self, rel: &str, content: &[u8]) -> bool {
        self.stamps.get(rel).is_some_and(|s| !s.hash.is_empty() && s.hash == stamps::hash(content))
    }

    /// The file `rel` seen with `content` (read or written) as `stamp`. Its SHA-256 hash is
    /// the one the record `recorded` or this has for it while its BLAKE3 hash is the same,
    /// so that an unchanged file is not hashed twice.
    fn insert(&mut self, rel: String, stamp: Stamp, content: &[u8], recorded: Option<&Folded>) {
        let same = |blake3: Option<&String>, sha256: Option<&String>| (blake3 == Some(&stamp.hash)).then(|| sha256.cloned()).flatten();
        let carried = recorded.and_then(|r| same(r.blake3.get(&rel), r.hashes.get(&rel))).or_else(|| same(self.stamps.get(&rel).map(|s| &s.hash), self.sha256.get(&rel)));
        self.sha256.insert(rel.clone(), carried.unwrap_or_else(|| storage::sha256(content)));
        self.stamps.insert(rel, stamp);
    }

    /// A file known by its name (`documents/`): no hash.
    fn name(&mut self, rel: String) {
        self.sha256.remove(&rel);
        self.stamps.insert(rel, Stamp::default());
    }

    fn remove(&mut self, rel: &str) {
        self.stamps.remove(rel);
        self.sha256.remove(rel);
    }

    /// The hashes for the record.
    fn folded(&self) -> Folded {
        Folded { hashes: self.sha256.clone(), blake3: self.stamps.iter().map(|(rel, s)| (rel.clone(), s.hash.clone())).collect() }
    }
}

/// A file of a file system ([`FileSystem::id`]): the caches of the process keep the
/// folders of several file systems at one path apart.
type Key = (u64, PathBuf);

/// `Seen` of every opened manifest. A front end opens the folder again for every
/// save, so the files read must outlive a `ProjectFolder`.
static SEEN: Mutex<BTreeMap<Key, Seen>> = Mutex::new(BTreeMap::new());

/// The day the daily backup of each manifest was last taken or found not due, so a
/// commit opens the backup once a day at most, and when a backup that failed that day is
/// tried again (`u64::MAX` after one that did not fail).
static BACKED: Mutex<BTreeMap<Key, (String, u64)>> = Mutex::new(BTreeMap::new());

/// Seconds after which a daily backup that failed (a file held by another program, a
/// full disk) is tried again.
const BACKUP_RETRY: u64 = 600;

/// The hash of the record of the hashes of each folder as this process last wrote or
/// found it: an unchanged record is not written again.
static RECORDED: Mutex<BTreeMap<Key, String>> = Mutex::new(BTreeMap::new());

/// The lines of `IGNORE` for the files of this app in the folder that are no part of the
/// project, added to a `.gitignore` an older version wrote (also found without the `/`):
/// the record and the daily backup. Not the open cache: `.cache/` ignores itself, so a
/// `.gitignore` git tracks is not changed for it.
const OWN_FILES: [&str; 2] = ["/journal/", "/backup.oecz"];

/// The content of `Name.oecproj`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub name: String,
    /// File format of the project (`Project::format`).
    pub format: crate::model::FileFormat,
    /// Version of the folder format ([`FOLDER_LAYOUT`]).
    pub layout: u32,
    /// Identifies the project through copies and renames.
    pub id: String,
    /// The standards of the project in the order of their precedence.
    pub standards: Vec<String>,
}

/// The path names the manifest of a project folder.
pub fn is_manifest(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// What the computer's record of working copies keys the project at `path` by
/// ([`crate::working_copy::Computer`]): the ID of a project folder, which follows it
/// through copies, moves and reclones; none for a single project file. A split project
/// names no ID (nor does a folder whose manifest cannot be read, as in the browser):
/// all of them share one key, so two clones of one on a computer never give an id twice.
pub fn project_key(path: &Path) -> Option<String> {
    project_key_in(&fsys::native(), path)
}

/// [`project_key`] of a folder on the file system `fs` (the browser's private one).
pub fn project_key_in(fs: &Fs, path: &Path) -> Option<String> {
    let id = is_manifest(path).then(|| ProjectFolder::open_in(fs, path).ok().map(|f| f.manifest.id)).flatten().filter(|id| !id.is_empty());
    id.or_else(|| (is_manifest(path) || super::split_folder::is_index(path)).then(|| SHARED_KEY.to_string()))
}

/// What this computer knows of the place of the project folder of `manifest`
/// ([`working_copy::Place`]): a copy made by hand when another folder with its ID is
/// still where it was opened before (the folder opened first counts as the original).
/// A folder in a git work tree is never told, since it cannot be told from a clone,
/// which goes on as the same project; a folder without an ID tells nothing.
pub fn recognise(manifest: &Path) -> Place {
    working_copy::with_installed(|record| recognise_in(record, manifest)).unwrap_or(Place::Known)
}

/// [`recognise`] with the record `record`.
pub(crate) fn recognise_in(record: &mut working_copy::Installed, manifest: &Path) -> Place {
    match whereabouts(manifest) {
        Some((id, at, clone)) => record.place(&id, &at, clone, |other| held(other, &id), |other| same_folder(&at, other)),
        None => Place::Known,
    }
}

/// Keeps the copy of `manifest` as a place of its project: [`recognise`] no longer
/// tells it.
pub fn keep_place(manifest: &Path) {
    working_copy::with_installed(|record| keep_place_in(record, manifest));
}

/// [`keep_place`] with the record `record`.
pub(crate) fn keep_place_in(record: &mut working_copy::Installed, manifest: &Path) {
    if let Some((id, at, _)) = whereabouts(manifest) {
        record.accept(&id, &at);
    }
}

/// The project ID a project saved as `path` takes: that of the project folder there, a
/// new one for every other place (Save as makes a project of its own).
pub fn id_at(path: &Path) -> String {
    let there = is_manifest(path).then(|| ProjectFolder::open(path).ok()).flatten().map(|f| f.manifest.id);
    there.filter(|id| !id.is_empty()).unwrap_or_else(crate::uuid::v7)
}

/// Gives the project folder of `manifest` a new project ID ([`ProjectFolder::renew_id`]).
pub fn renew_id(manifest: &Path) -> Result<String, String> {
    ProjectFolder::open(manifest)?.renew_id()
}

/// The project ID of the folder of `manifest`, its canonical path and whether it lies in
/// a git work tree.
fn whereabouts(manifest: &Path) -> Option<(String, String, bool)> {
    let fs = fsys::Native;
    let id = ProjectFolder::open(manifest).ok()?.manifest.id;
    let at = fs.canonicalize(manifest).ok().filter(|_| !id.is_empty())?;
    let clone = folder_of(&at).ancestors().any(|dir| fs.exists(&dir.join(".git")));
    Some((id, at.display().to_string(), clone))
}

/// What the recorded place `manifest` of the project `id` holds now: gone only when its
/// manifest is not there while its drive or share is ([`volume_there`]: a folder moved
/// or deleted, also with the folders around it), or when it names another project;
/// anything else (a drive not mounted, a server offline, a locked or damaged file)
/// cannot be told.
fn held(manifest: &str, id: &str) -> working_copy::Held {
    use working_copy::Held;
    let fs = fsys::Native;
    let path = Path::new(manifest);
    match fs.read(path) {
        Ok(bytes) => match serde_json::from_slice::<Manifest>(&bytes) {
            Ok(m) if m.id == id => Held::Project,
            Ok(_) => Held::Gone,
            Err(_) => Held::Unknown,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && volume_there(path) => Held::Gone,
        Err(_) => Held::Unknown,
    }
}

/// The drive or share of the missing `path` is there, so `path` was moved or deleted: a
/// path of Windows (a drive letter, a share) has its root; elsewhere the nearest folder
/// above it that exists holds something (a mount point without its file system is
/// empty) and is no folder removable media are mounted in.
fn volume_there(path: &Path) -> bool {
    let fs = fsys::Native;
    if matches!(path.components().next(), Some(std::path::Component::Prefix(_))) {
        return path.ancestors().last().is_some_and(|root| fs.is_dir(root));
    }
    let Some(dir) = path.ancestors().skip(1).find(|dir| fs.is_dir(dir)) else { return false };
    let media = ["/Volumes", "/media", "/run/media"].map(Path::new);
    let mounts = media.iter().any(|m| dir == *m || dir.parent() == Some(*m));
    !mounts && fs.list(dir).is_ok_and(|found| !found.is_empty())
}

/// The manifests `at` and `other` lie in the same folder under two spellings (a share
/// reached by two names, a drive mounted twice): a file with a random name written beside
/// `at` is seen beside `other`.
fn same_folder(at: &str, other: &str) -> bool {
    let fs = fsys::Native;
    let (Some(here), Some(there)) = (Path::new(at).parent(), Path::new(other).parent()) else { return false };
    let name = format!(".oecprobe-{:016x}.tmp", working_copy::random());
    if fs.write(&here.join(&name), b"").is_err() {
        return false;
    }
    let seen = fs.exists(&there.join(&name));
    let _ = fs.remove_file(&here.join(&name));
    seen
}

/// The key of the projects that name no ID ([`project_key`]).
pub const SHARED_KEY: &str = crate::working_copy::SHARED;

/// Where a project folder saved as `chosen` goes: there, if the folder is empty or holds
/// a project folder already, otherwise into a new folder named like the file.
pub fn place(chosen: &Path) -> PathBuf {
    let fs = fsys::Native;
    let mut manifest = chosen.to_path_buf();
    if !is_manifest(chosen) {
        manifest.as_mut_os_string().push(format!(".{EXT}"));
    }
    let dir = folder_of(&manifest);
    let free = fs.is_file(&manifest) || fs.list(dir).map_or(true, |entries| entries.is_empty());
    match (free, manifest.file_stem(), manifest.file_name()) {
        (false, Some(stem), Some(name)) => dir.join(stem).join(name),
        _ => manifest,
    }
}

/// Keeps the original of a folder that opening converted: a copy of the whole folder
/// beside it ([`backup_path`]; `.git` is left out, git keeps its own history). Returns the
/// copy, or none when nothing was converted.
pub fn backup_original(manifest: &Path, conv: &Conversion) -> Result<Option<PathBuf>, String> {
    if !conv.converted() {
        return Ok(None);
    }
    keep_original(manifest, conv.from).map(Some)
}

/// Keeps the folder of `manifest`, of the format `from`, as it is on the disk: a copy of it
/// beside it ([`backup_path`]). Returns the copy.
pub fn keep_original(manifest: &Path, from: crate::model::FileFormat) -> Result<PathBuf, String> {
    let backup = backup_path(manifest, from)?;
    let fs: &dyn FileSystem = &fsys::Native;
    let dir = fs.canonicalize(folder_of(manifest)).map_err(|e| cannot_read(manifest, &e))?;
    if !fs.exists(&backup) {
        copy_dir(fs, &dir, &backup)?;
    }
    Ok(backup)
}

/// The file format the index of the project folder of `manifest` names (none: it cannot be read).
pub fn format_on_disk(fs: &dyn FileSystem, manifest: &Path) -> Option<crate::model::FileFormat> {
    storage::index_format(&fs.read(&folder_of(manifest).join(INDEX_FILE)).ok()?)
}

/// Reorganises a project folder (roadmap 3.23): keeps a copy of the folder beside it as
/// `<folder>.reorganized-<date>.bak` (`-2`, `-3`, … when that is there; `.git` left out),
/// reads the project and writes every file again in the current layout and format, so
/// files of pages and records the project no longer has are removed. Returns the copy,
/// what the save did and the project as read again from the files written.
pub fn reorganize(manifest: &Path) -> Result<(PathBuf, Saved, Loaded), String> {
    let fs: &dyn FileSystem = &fsys::Native;
    let dir = fs.canonicalize(folder_of(manifest)).map_err(|e| cannot_read(manifest, &e))?;
    let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Err(tr_fmt!("{} is at the root of a drive: no copy of the original can be kept beside it; move the project into a folder of its own first", manifest.display()));
    };
    let today = openecraft_parts::date_from_unix(now(fs));
    let backup = (1..).map(|n| dir.with_file_name(if n == 1 { format!("{name}.reorganized-{today}.bak") } else { format!("{name}.reorganized-{today}-{n}.bak") })).find(|b| !fs.exists(b)).unwrap_or_default();
    // Read first: a folder that cannot be read (or is of a newer format) leaves no copy behind.
    let folder = ProjectFolder::open(manifest)?;
    let mut loaded = folder.load_to_save()?;
    copy_dir(fs, &dir, &backup)?;
    let saved = folder.save(&loaded.project)?;
    // The project as the files now hold it, so that a check sees what was written: read from the
    // files, not from the open cache the save wrote, by the folder as the save left it.
    let ((written, _), _) = ProjectFolder::open(manifest)?.read(None)?;
    loaded.project = written.project;
    Ok((backup, saved, loaded))
}

/// Where the copy of the folder of `manifest` (a project folder or split project) of the
/// format `from` goes: `<folder>.format<N>.bak` beside it, or `<folder>.format<N>.<k>.bak`
/// when that holds another original (an earlier copy stays; a copy of the same files is
/// kept once). A folder at the root of a drive has no
/// place beside it and is refused.
pub fn backup_path(manifest: &Path, from: crate::model::FileFormat) -> Result<PathBuf, String> {
    let fs: &dyn FileSystem = &fsys::Native;
    let dir = fs.canonicalize(folder_of(manifest)).map_err(|e| cannot_read(manifest, &e))?;
    let Some(name) = dir.file_name() else {
        return Err(tr_fmt!("{} is at the root of a drive: no copy of the original can be kept beside it; move the project into a folder of its own first", manifest.display()));
    };
    let backup = (0..)
        .map(|k| {
            let mut name = name.to_owned();
            name.push(if k == 0 { format!(".format{from}.bak") } else { format!(".format{from}.{k}.bak") });
            dir.with_file_name(name)
        })
        // A copy of the same original is kept once.
        .find(|b| !fs.exists(b) || same_dir(fs, &dir, b))
        .expect("a free name");
    Ok(backup)
}

/// Whether the folder `copy` holds the files of `dir` as they are, as [`copy_dir`] copies
/// them (`.git` left out).
fn same_dir(fs: &dyn FileSystem, dir: &Path, copy: &Path) -> bool {
    let (Ok(ours), Ok(theirs)) = (fs.list(dir), fs.list(copy)) else { return false };
    let ours: Vec<_> = ours.into_iter().filter(|e| e.path != copy && e.name != ".git").collect();
    ours.len() == theirs.len()
        && ours.iter().all(|e| {
            let other = copy.join(&e.name);
            if e.stat.is_dir {
                fs.is_dir(&other) && same_dir(fs, &e.path, &other)
            } else {
                fs.is_file(&other) && fs.read(&e.path).is_ok_and(|a| fs.read(&other).is_ok_and(|b| a == b))
            }
        })
}

fn copy_dir(fs: &dyn FileSystem, from: &Path, to: &Path) -> Result<(), String> {
    make_dir(fs, to)?;
    for entry in fs.list(from).map_err(|e| cannot_read(from, &e))? {
        // A target inside the source is not copied into itself; git keeps its own history.
        if entry.path == to || entry.name == ".git" {
            continue;
        }
        let target = to.join(&entry.name);
        if entry.stat.is_dir {
            copy_dir(fs, &entry.path, &target)?;
        } else {
            fs.copy(&entry.path, &target).map_err(|e| cannot_write(&target, &e))?;
        }
    }
    Ok(())
}

/// The project of a project folder or split project whose files are given by their paths in
/// its folder (`pages/0.3.json`), as a commit of git holds them: `entry` is the name of its
/// manifest (`.oecproj`) or index (`.oecp`), read as the folder on disk is read. For the
/// other side of a pull or merge before it is merged (`resolve_client_clash`, [`crate::working_copy::resolve_here`]).
pub fn read_files(entry: &str, files: &BTreeMap<String, Vec<u8>>) -> Result<Project, String> {
    if !files.contains_key(entry) {
        return Err(tr_fmt!("{} is missing at this revision", entry));
    }
    let memory = fsys::MemoryFs::shared();
    let root = Path::new("/folder");
    for (rel, content) in files {
        let path = root.join(rel);
        let written = path.parent().map_or(Ok(()), |dir| memory.create_dir_all(dir)).and_then(|()| memory.write(&path, content));
        written.map_err(|e| cannot_write(&path, &e))?;
    }
    let fs: Fs = memory;
    let path = root.join(entry);
    if is_manifest(&path) {
        ProjectFolder::open_in(&fs, &path)?.peek().map(|loaded| loaded.project)
    } else {
        storage::folder::open_in(&*fs, &path).map(|(prj, _)| prj)
    }
}

/// The files of a folder beside the project an archive takes, as read by
/// [`ProjectFolder::beside_project`] (path in the folder, content).
#[derive(Clone, Debug, Default)]
pub struct Beside(Vec<(String, Vec<u8>)>);

/// An open project folder.
#[derive(Clone, Debug)]
pub struct ProjectFolder {
    fs: Fs,
    manifest_path: PathBuf,
    pub manifest: Manifest,
    /// Who the open cache is for (`store::cache`).
    pub(crate) cache: CacheFor,
    /// Who writes the open cache: none, the writer of the process (`cache::submit`).
    pub(crate) writer: Option<cache::Writer>,
    /// The source of the drawings of a read that is not kept (a refresh): its own, so that its
    /// pages on disk are never loaded by a save of the folder ([`ProjectFolder::graphics`]).
    graphics: Option<std::sync::Arc<FolderGraphics>>,
    /// Takes the daily backup ([`ProjectFolderStore::without_copies`]).
    backup: bool,
}

thread_local! {
    /// The open cache [`with_open_cache`] gives the folders read on this thread.
    static GIVEN: std::cell::RefCell<Option<Context>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The build ID of the folders a unit test opens on its thread ([`CacheFor::opened`]): none
    /// unless the test gives one, as the unit tests are built without one.
    pub(crate) static OPENED_BUILD: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the open cache of `ctx` for the project folders opened from their manifest
/// that `f` reads and saves on this thread, instead of the installed user's: for the tests
/// and benchmarks of other crates, which are built without a build ID.
pub fn with_open_cache<R>(ctx: Context, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Context>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            GIVEN.with(|given| *given.borrow_mut() = before);
        }
    }
    let _restore = Restore(GIVEN.with(|given| given.borrow_mut().replace(ctx)));
    f()
}

/// Whose open cache a folder reads and writes (`store::cache`).
#[derive(Clone, Debug)]
pub(crate) enum CacheFor {
    /// No one's: the files are read.
    None,
    /// The user of the computer's record with this build ID, looked up when the project is
    /// read or saved, never when the folder is opened: [`recognise`] opens folders while it
    /// holds the record.
    Installed(Option<&'static str>),
    /// The one of this context: of the tests, and of a refresh of the cache, which takes the
    /// context of the commit to the thread it runs on.
    Given(Context),
}

impl CacheFor {
    /// The cache of a folder opened from its manifest: the installed user's with this build.
    /// In the unit tests of this crate the build of [`OPENED_BUILD`].
    fn opened() -> CacheFor {
        #[cfg(test)]
        let build = OPENED_BUILD.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let build = cache::build_id();
        CacheFor::Installed(build)
    }

    fn context(&self) -> Option<Context> {
        match self {
            CacheFor::None => None,
            CacheFor::Installed(build) => GIVEN.with(|given| given.borrow().clone()).or_else(|| Context::installed_as(*build)),
            CacheFor::Given(ctx) => Some(ctx.clone()),
        }
    }
}

impl PartialEq for ProjectFolder {
    fn eq(&self, other: &ProjectFolder) -> bool {
        self.fs.id() == other.fs.id() && self.manifest_path == other.manifest_path && self.manifest == other.manifest
    }
}

impl ProjectFolder {
    /// Writes `prj` into the new or empty folder `dir` and opens it; the manifest is
    /// named after the project.
    pub fn create(dir: &Path, prj: &Project) -> Result<ProjectFolder, String> {
        ProjectFolder::create_in(&fsys::native(), dir, prj)
    }

    /// [`ProjectFolder::create`] on the file system `fs`.
    pub(crate) fn create_in(fs: &Fs, dir: &Path, prj: &Project) -> Result<ProjectFolder, String> {
        ProjectFolder::create_at_in(fs, &dir.join(format!("{}.{EXT}", file_stem(&prj.info.name))), prj)
    }

    /// Like [`ProjectFolder::create`] with the manifest as given; the folder is its parent.
    pub fn create_at(manifest_path: &Path, prj: &Project) -> Result<ProjectFolder, String> {
        ProjectFolder::create_at_in(&fsys::native(), manifest_path, prj)
    }

    /// [`ProjectFolder::create_at`] on the file system `fs`.
    pub(crate) fn create_at_in(fs: &Fs, manifest_path: &Path, prj: &Project) -> Result<ProjectFolder, String> {
        let dir = folder_of(manifest_path);
        if fs.list(dir).is_ok_and(|entries| !entries.is_empty()) {
            return Err(tr_fmt!("The folder {} is not empty: a project folder needs a folder of its own", dir.display()));
        }
        make_dir(&**fs, dir)?;
        // The project's ID is the folder's (one for the folder and the GUIDs of its objects); a
        // project without one gets a new folder ID, and its own when it is saved by a session
        // ([`id_at`]). Nothing of the working copy it was.
        let id = if prj.info.id.is_empty() { new_id(&**fs, dir, &prj.info.name) } else { prj.info.id.clone() };
        let manifest = Manifest { id, standards: vec!["general".into()], ..Default::default() };
        let folder = ProjectFolder { fs: fs.clone(), manifest_path: manifest_path.to_path_buf(), manifest, cache: CacheFor::None, backup: true, writer: None, graphics: None };
        folder.save(&prj.as_new_project())?;
        ProjectFolder::open_in(fs, manifest_path)
    }

    /// Opens the folder of a manifest.
    pub fn open(manifest: &Path) -> Result<ProjectFolder, String> {
        ProjectFolder::open_in(&fsys::native(), manifest)
    }

    /// [`ProjectFolder::open`] on the file system `fs`.
    pub(crate) fn open_in(fs: &Fs, manifest: &Path) -> Result<ProjectFolder, String> {
        let bytes = fs.read(manifest).map_err(|e| cannot_read(manifest, &e))?;
        integrity::check_file(&manifest.file_name().unwrap_or_default().to_string_lossy(), &bytes).map_err(|e| integrity::with_backup(&**fs, folder_of(manifest), e))?;
        let data: Manifest = serde_json::from_slice(&bytes).map_err(|e| tr_fmt!("Not a valid project file: {}", e))?;
        // A layout the folder format never had: the database folder of a develop build.
        if data.layout == DB_LAYOUT && fs.exists(&folder_of(manifest).join("project.oecdb")) {
            let dir = folder_of(manifest);
            let mut bak = dir.as_os_str().to_os_string();
            bak.push(".split.bak");
            return Err(tr_fmt!("{} holds its project in project.oecdb, which this version no longer reads. The JSON files from before the conversion are in {}.", dir.display(), PathBuf::from(bak).display()));
        }
        if data.layout > FOLDER_LAYOUT || data.layout == DB_LAYOUT {
            return Err(crate::error_kind::coded(crate::error_kind::ErrorKind::NeedsUpgrade, tr_fmt!("The project was written by a newer version (file layout {})", data.layout)));
        }
        Ok(ProjectFolder { fs: fs.clone(), manifest_path: manifest.to_path_buf(), manifest: data, cache: CacheFor::opened(), backup: true, writer: None, graphics: None })
    }

    /// The manifest on disk: none when there is none, an error when it is damaged or
    /// half-merged (it is never written over then).
    fn disk_manifest(&self) -> Result<Option<Manifest>, String> {
        if !self.fs.is_file(&self.manifest_path) {
            return Ok(None);
        }
        ProjectFolder::open_in(&self.fs, &self.manifest_path).map(|f| Some(f.manifest))
    }

    /// Gives the folder a new project ID (a copy made by hand becomes a project of its
    /// own); the project files stay as they are. Returns the new ID.
    pub fn renew_id(&mut self) -> Result<String, String> {
        let base = self.disk_manifest()?.unwrap_or_else(|| self.manifest.clone());
        let id = new_id(&*self.fs, self.dir(), &base.name);
        let manifest = Manifest { id: id.clone(), ..base };
        let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "
";
        write_atomic(&*self.fs, &self.manifest_path, json.as_bytes())?;
        self.manifest = manifest;
        Ok(id)
    }

    /// Raises the layout of the manifest on disk before library files appear.
    fn stamp(&self, layout: u32) -> Result<(), String> {
        let base = self.disk_manifest()?.unwrap_or_else(|| self.manifest.clone());
        if base.layout >= layout {
            return Ok(());
        }
        let json = serde_json::to_string_pretty(&Manifest { layout, ..base }).map_err(|e| e.to_string())? + "\n";
        write_atomic(&*self.fs, &self.manifest_path, json.as_bytes())
    }

    fn dir(&self) -> &Path {
        folder_of(&self.manifest_path)
    }

    /// The manifest in the caches of the process.
    fn key(&self) -> Key {
        (self.fs.id(), self.manifest_path.clone())
    }

    /// The project of the folder; the files it was read from are remembered for
    /// [`ProjectFolder::save`]. Of `documents/` only the files the project names are read.
    /// The open cache gives it when every file is as the cache saw it; otherwise the files
    /// are read and the cache is written anew.
    pub fn load(&self) -> Result<Loaded, String> {
        self.open_project(true).map(|(loaded, _)| loaded)
    }

    /// The project of the folder as [`ProjectFolder::load`] reads it, without remembering its
    /// files or writing the open cache: for tools that only read a folder a session of the
    /// process may have open.
    pub fn peek(&self) -> Result<Loaded, String> {
        self.open_project(false).map(|(loaded, _)| loaded)
    }

    /// The project of the folder for a save over it that follows at once (a conversion in
    /// place, a download over it): its files are remembered as [`ProjectFolder::load`]
    /// remembers them, the open cache is not written (the save writes it).
    pub fn load_to_save(&self) -> Result<Loaded, String> {
        let ((loaded, seen), _) = self.read_cached(false, &|| false)?;
        remember(self.key(), seen);
        Ok(loaded)
    }

    /// [`ProjectFolder::load`] (`write`) or [`ProjectFolder::peek`], and where the project
    /// came from.
    pub(crate) fn open_project(&self, write: bool) -> Result<(Loaded, Opened), String> {
        // The phases of the open in the log of the cache (`OPENECRAFT_CACHE_LOG`).
        let ((loaded, seen), opened) = if cache::logging() && !phases::measuring() {
            let (read, phases) = phases::measure(|| self.read_cached(write, &|| false));
            let read = read?;
            cache::log(self.dir(), &format!("{:?} in phases: {phases}", read.1));
            read
        } else {
            self.read_cached(write, &|| false)?
        };
        if write {
            remember(self.key(), seen);
        }
        Ok((loaded, opened))
    }

    /// Whether the folder is of the layout this version writes (an older one is upgraded by
    /// its next save).
    pub fn is_current(&self) -> bool {
        self.manifest.layout >= FOLDER_LAYOUT
    }

    /// The files that differ from the record of the last fold or save (`journal/folded.json`),
    /// as this process last read or wrote them, otherwise as they are now: the hash check of
    /// a replay of the journal (plan 3.26 PR 3). None without a record: nothing is known.
    pub fn changed_since_fold(&self) -> Option<Vec<String>> {
        let (dir, fs) = (self.dir(), &*self.fs);
        let recorded = integrity::read_hashes(fs, dir)?;
        let seen = SEEN.lock().ok().and_then(|all| all.get(&self.key()).cloned()).unwrap_or_else(|| hash_disk(fs, dir));
        Some(integrity::changed(Some(&recorded), &seen.folded()))
    }

    /// Finishes a step that stopped after its journal was written ([`fold::recover`]): returns how
    /// many files another program changed meanwhile and kept.
    fn finish_step(&self, retry: &fold::Retry) -> Result<usize, String> {
        let kept = fold::recover(&*self.fs, self.dir(), retry)?.map_or(0, |kept| kept.len());
        self.graphics().set_stopped(false);
        Ok(kept)
    }

    /// The project from the open cache, or from the files; `write`: a miss writes the cache.
    /// `stop`: the read is part of a write of the cache that is to stop (a refresh,
    /// [`ProjectFolder::refresh_cache`]).
    fn read_cached(&self, write: bool, stop: &dyn Fn() -> bool) -> Result<((Loaded, Seen), Opened), String> {
        // A folder of an older version has another ID than its project: the project keeps its
        // own, so that the GUIDs of exchange files written before stay.
        let ((mut loaded, seen), opened) = self.read_cached_records(write, stop)?;
        // The revisions whose records name their snapshots get their pages and projects.
        let (dir, fs) = (self.dir(), &*self.fs);
        snapshots::fill(&mut loaded.project, &|name| fs.read(&dir.join(name)).ok(), &|files| read_files(storage::INDEX, files));
        Ok(((loaded, seen), opened))
    }

    /// [`ProjectFolder::read_cached`] with the records of the revisions as the files have them.
    fn read_cached_records(&self, write: bool, stop: &dyn Fn() -> bool) -> Result<((Loaded, Seen), Opened), String> {
        let (dir, fs) = (self.dir(), &*self.fs);
        // A fold a crash stopped is finished before the files are read.
        self.finish_step(&fold::Retry::default())?;
        let Some(ctx) = self.cache.context() else { return Ok((self.read_listed(None, None, write)?.0, Opened::Files)) };
        // A folder of an older layout has no cache: its open writes nothing, the first save
        // makes it of this layout.
        if self.manifest.layout != FOLDER_LAYOUT {
            return Ok((self.read_listed(None, None, write)?.0, Opened::Files));
        }
        let ctx = &ctx;
        let (miss, looked) = match self.cached(ctx, write) {
            Ok((hit, opened)) => {
                cache::log(dir, &format!("read: {opened:?}"));
                return Ok((hit, opened));
            }
            Err(miss) => miss,
        };
        cache::log(dir, &miss);
        if !write {
            return Ok((self.read(None)?.0, Opened::Files));
        }
        // The time and the listing the check of the cache took, when it got that far: the
        // files listed after that time are read.
        let (clock, listed) = match looked {
            Some((taken, listed)) => (Some((taken, false)), Some(listed)),
            None => (cache::clock(fs, dir), None),
        };
        // `.cache/` made for this open goes again when the open writes no cache; a read that
        // stopped leaves it to the newer write, which may have begun in it.
        let unmake = || {
            if clock.is_some_and(|(_, made)| made) && !stop() {
                cache::unmake(fs, dir);
            }
        };
        let ((loaded, seen), encoded) = self.read_listed(clock.map(|(taken, _)| taken), listed, true).inspect_err(|_| unmake())?;
        // Handed to the writer (none: written at once, with this result).
        let written = match (clock, encoded) {
            // Sections of the files as they stand, which need not be normalised: no index.
            (Some((_, made)), Some(encoded)) if !loaded.conversion.converted() && loaded.conversion.steps.is_empty() => self.write_cache(ctx, encoded, Vec::new(), loaded.project.clone(), &seen, made),
            _ => {
                unmake();
                Some(Ok(false))
            }
        };
        let opened = if written.as_ref().is_none_or(|w| w == &Ok(true)) { Opened::Written } else { Opened::Files };
        Ok(((loaded, seen), opened))
    }

    /// The project from the open cache when every file holds the stamp the cache has of it
    /// (`storage::stamps::check`, which hashes the files whose size or time changed), or with
    /// the files changed since read alone ([`ProjectFolder::patched`]); the error says why
    /// not, with the time taken and the files listed when the files changed (`write`), for
    /// the read of the files that follows. `write`: files hashed again with an unchanged hash
    /// get their new stamps in the cache when that spares the next open the hash.
    fn cached(&self, ctx: &Context, write: bool) -> Result<((Loaded, Seen), Opened), Miss> {
        let (dir, fs) = (self.dir(), &*self.fs);
        let cached = phases::time("cache", || cache::read(fs, dir, ctx, FOLDER_LAYOUT)).map_err(|e| (e, None))?;
        let taken = if write { cache::clock(fs, dir).map(|(taken, _)| taken) } else { None };
        let listed = phases::time("list", || listed_files(fs, dir)).map_err(|e| (e, None))?;
        let now = phases::time("check", || stamps::check(fs, &listed, &cached.files.stamps, taken, &|_| true)).map_err(|e| (e, None))?;
        let documents = format!("{DOCUMENTS}/");
        let before: Vec<(&String, &Stamp)> = cached.files.stamps.iter().filter(|(rel, _)| !rel.starts_with(&documents)).collect();
        let gone_or_changed = before.iter().filter(|(rel, stamp)| now.get(*rel).is_none_or(|s| s.hash != stamp.hash)).map(|(rel, _)| (*rel).clone());
        let changed: BTreeSet<String> = gone_or_changed.chain(now.keys().filter(|rel| !cached.files.stamps.contains_key(*rel)).cloned()).collect();
        if !changed.is_empty() {
            return match self.patched(ctx, &cached, now, &changed, taken, write) {
                Ok(patched) => Ok((patched, Opened::Patched)),
                Err(e) => Err((format!("files changed: {e}"), taken.map(|taken| (taken, listed)))),
            };
        }
        let cache::Decoded { mut project, named, drawn } = cached.project(fs, dir, write).map_err(|e| (e, None))?;
        self.put_on_disk(&mut project, &drawn);
        let sha256 = cached.files.sha256.iter().filter(|(rel, _)| now.contains_key(*rel)).map(|(rel, h)| (rel.clone(), h.clone())).collect();
        // A stamp taken anew helps when the file's size or times changed, or when it holds
        // now and did not before; one that differs only in its time (a file dated after the
        // time taken, or without a time, hashed at every open) is not written again.
        let resolution = stamps::resolution(listed.iter().map(|file| &file.stat));
        let helps = |old: &Stamp, new: &Stamp| Stamp { taken: None, ..old.clone() } != Stamp { taken: None, ..new.clone() } || (old.racy(resolution) && !new.racy(resolution));
        // A cache of a build before this one does not know the drawings: written again with them.
        let learned = write && drawn != cached.files.drawings;
        if taken.is_some() && (learned || before.iter().any(|(rel, stamp)| now.get(*rel).is_some_and(|new| helps(stamp, new)))) {
            let mut stamps = now.clone();
            stamps.extend(cached.files.stamps.iter().filter(|(rel, _)| rel.starts_with(&documents)).map(|(rel, s)| (rel.clone(), s.clone())));
            let files = cache::Files { stamps, sha256: cached.files.sha256.clone(), documents: BTreeSet::new(), drawings: drawn.clone() };
            let (fs, dir, ctx) = (self.fs.clone(), dir.to_path_buf(), ctx.clone());
            self.hand_over(move |stop| {
                let restamped = cached.restamp(&*fs, &dir, &ctx, FOLDER_LAYOUT, files, stop);
                cache::log(&dir, &format!("stamps taken anew: {restamped:?}"));
                restamped.map(|()| true)
            });
        }
        let mut seen = Seen { stamps: now, sha256 };
        for name in named {
            seen.name(format!("{DOCUMENTS}/{name}"));
        }
        let recorded = integrity::read_hashes(fs, dir);
        let changed = integrity::changed(recorded.as_ref(), &seen.folded());
        // The format of the files the cache was written from (`normalize` stamps it: 9 with standards).
        let from = project.format;
        Ok(((Loaded { project, conversion: Conversion { from, steps: Vec::new() }, changed }, seen), Opened::Cache))
    }

    /// The project from the open cache `cached` with the files `changed` since it was written
    /// (added, changed or removed; `now` the stamps of the files there now) read alone (plan
    /// 3.27, section 3): a page file gives the section of its page, a graphics file the
    /// drawing of its page; any other file (the index, `data/`, the library) the section of
    /// the rest, read from all of those files but never from the pages; a file below `pages/`
    /// or `data/` that is not `.json` is never read and only gets its stamp. The pages are in
    /// the order of the index. A file with merge markers, or one that cannot be taken alone
    /// (another layout or format, a page file with its graphics or not named by its page, an
    /// embedded file of another name), is an error: the files are read as without a cache,
    /// which refuses the markers as before. With the time `taken` (`write`) the cache is
    /// written anew with the sections taken. `on_disk`: the drawings stay on disk
    /// ([`ProjectFolder::put_on_disk`]).
    fn patched(&self, ctx: &Context, cached: &cache::Cached, now: Table, changed: &BTreeSet<String>, taken: Option<std::time::SystemTime>, on_disk: bool) -> Result<(Loaded, Seen), String> {
        const PAGES: &str = "pages/";
        let (dir, fs) = (self.dir(), &*self.fs);
        if cached.codec() != Codec::Json {
            return Err("the sections are not in the form of the files".into());
        }
        // Files below `pages/` and `data/` that are not `.json` (`.DS_Store`, `*.orig` of a
        // merge tool, editor backups) are never read: they keep their stamps, nothing more.
        let sha256 = cached.files.sha256.iter().filter(|(rel, _)| now.contains_key(*rel) && !changed.contains(*rel)).map(|(rel, h)| (rel.clone(), h.clone())).collect();
        let changed: BTreeSet<&String> = changed.iter().filter(|rel| rel.ends_with(".json") || !(rel.starts_with(PAGES) || rel.starts_with("data/"))).collect();
        let page_of = |rel: &str| sections::page_id(rel).or_else(|| graphics::page_file(rel).as_deref().and_then(sections::page_id));
        if let Some(other) = changed.iter().find(|rel| rel.starts_with(PAGES) && page_of(rel).is_none()) {
            return Err(format!("{other} is no file of a page"));
        }
        let recorded = integrity::read_hashes(fs, dir);
        // Files read as the check of the stamps found them.
        let read_all = |names: &[&String], stamps: &Table| -> Result<Files, String> {
            let read = crate::parallel::par_map(names, |rel| -> Result<(String, Vec<u8>), String> {
                let path = dir.join(rel);
                let content = fs.read(&path).map_err(|e| cannot_read(&path, &e))?;
                if stamps.get(*rel).is_none_or(|stamp| stamp.hash != stamps::hash(&content)) {
                    return Err(format!("{rel} changed while it was read"));
                }
                Ok(((*rel).clone(), content))
            });
            read.into_iter().collect()
        };
        let present: Vec<&String> = changed.iter().copied().filter(|rel| now.contains_key(*rel)).collect();
        let read = read_all(&present, &now)?;
        let mut seen = Seen { stamps: now, sha256 };
        for (rel, content) in &read {
            let stamp = seen.stamps.get(rel).cloned().unwrap_or_default();
            seen.insert(rel.clone(), stamp, content, recorded.as_ref());
        }
        // The markers as the read of the files checks them: in the files this app did not
        // write as they are now.
        let flagged = integrity::changed(recorded.as_ref(), &seen.folded());
        for (rel, content) in read.iter().filter(|(rel, _)| rel.ends_with(".json")) {
            if recorded.is_none() || flagged.binary_search(rel).is_ok() {
                integrity::check_markers(rel, content)?;
            }
        }
        let index = match read.get(INDEX_FILE) {
            Some(content) => content.clone(),
            None => read_all(&[&INDEX_FILE.to_string()], &seen.stamps)?.remove(INDEX_FILE).unwrap_or_default(),
        };
        let order = storage::page_order(&index, seen.stamps.keys().filter(|rel| rel.starts_with(PAGES))).ok_or("the index is not of this layout and format")?;
        if order.iter().collect::<BTreeSet<_>>().len() != order.len() {
            return Err("the index names a page twice".into());
        }
        // The rest of the project, from all files but the pages, when one of them changed.
        let rest = if changed.iter().any(|rel| !rel.starts_with(PAGES)) {
            let others: Vec<&String> = seen.stamps.keys().filter(|rel| !rel.starts_with(PAGES) && !read.contains_key(*rel)).collect();
            let others = read_all(&others, &seen.stamps)?;
            let (mut files, mut items) = (Files::new(), Files::new());
            for (rel, content) in read.iter().filter(|(rel, _)| !rel.starts_with(PAGES)).chain(&others) {
                match rel {
                    rel if rel == INDEX_FILE => files.insert(storage::INDEX.to_string(), content.clone()),
                    rel if rel.starts_with(&format!("{LIBRARY}/")) => items.insert(rel.clone(), content.clone()),
                    rel => files.insert(rel.clone(), content.clone()),
                };
            }
            library::restore(&mut files, &items)?;
            Some(storage::join_rest(&files)?.ok_or("the index is not of this layout and format")?)
        } else {
            None
        };
        let kept: BTreeMap<&str, &[u8]> = cached.sections().collect();
        let mut taken_sections: Vec<(&str, &[u8])> = Vec::with_capacity(order.len() + 1);
        taken_sections.push((sections::REST, rest.as_deref().or_else(|| kept.get(sections::REST).copied()).ok_or("the cache has no rest")?));
        for path in &order {
            let id = sections::page_id(path).ok_or_else(|| format!("{path} is not named by its page"))?;
            let section = match read.get(path) {
                Some(content) if graphics::engineering_only(content) == Some(id) => content.as_slice(),
                Some(_) => return Err(format!("{path} holds more than the engineering of its page")),
                None if seen.stamps.contains_key(path) => kept.get(path.as_str()).copied().ok_or_else(|| format!("{path} is not in the cache"))?,
                None => return Err(format!("{path} is missing")),
            };
            taken_sections.push((path.as_str(), section));
        }
        let documents: BTreeSet<String> = taken_sections.iter().flat_map(|(_, bytes)| storage::named_embedded(bytes)).collect();
        if !documents.iter().all(|path| storage::is_embedded_name(&path[EMBEDDED.len()..])) {
            return Err("an embedded file of another name".into());
        }
        let cache::Decoded { mut project, named, drawn } = cached.project_of(fs, dir, &taken_sections, &seen.stamps, &documents, on_disk)?;
        self.put_on_disk(&mut project, &drawn);
        for name in named {
            seen.name(format!("{DOCUMENTS}/{name}"));
        }
        if taken.is_some() {
            let files = cache::Files { stamps: seen.stamps.clone(), sha256: seen.sha256.clone(), documents, drawings: drawn };
            // The indexes none of the changed files feeds hold still.
            let fed: BTreeSet<String> = changed.iter().map(|rel| (*rel).clone()).collect();
            let kept = storage::indexes::kept(cached.indexes(), &fed);
            let sections: Vec<(String, Vec<u8>)> = taken_sections.iter().copied().chain(kept).map(|(name, bytes)| (name.to_string(), bytes.to_vec())).collect();
            let (fs, dir, ctx, codec) = (self.fs.clone(), dir.to_path_buf(), ctx.clone(), cached.codec());
            self.hand_over(move |stop| {
                let written = cache::write_sections(&*fs, &dir, &ctx, FOLDER_LAYOUT, codec, &files, &sections, stop);
                cache::log(&dir, &format!("written with the files changed: {written:?}"));
                written.map(|()| true)
            });
        }
        let changed = integrity::changed(recorded.as_ref(), &seen.folded());
        let from = project.format;
        Ok((Loaded { project, conversion: Conversion { from, steps: Vec::new() }, changed }, seen))
    }

    /// Hands the write `work` of the open cache to the writer (`cache::submit`); best effort:
    /// an error is no error of the open or save. The result when it was written at once.
    fn hand_over(&self, work: impl FnOnce(&dyn Fn() -> bool) -> Result<bool, String> + Send + 'static) -> Option<Result<bool, String>> {
        let work: cache::Work = Box::new(work);
        // The read of a refresh: run by the refresh, under its number.
        let work = match &self.writer {
            Some(writer) => writer.keep(work)?,
            None => work,
        };
        cache::submit_to(self.writer.as_ref(), cache::Write::new(&*self.fs, self.dir(), work))
    }

    /// Writes the open cache of the sections `encoded` of the files `seen`, read with stamps of a
    /// time, with the open-time indexes `built` and the drawings of `prj`; `made`: `.cache/` was made for it and goes again when no cache is written.
    fn write_cache(&self, ctx: &Context, encoded: sections::Encoded, built: Vec<(String, Vec<u8>)>, prj: Project, seen: &Seen, made: bool) -> Option<Result<bool, String>> {
        let mut files = cache::Files { stamps: seen.stamps.clone(), sha256: seen.sha256.clone(), documents: BTreeSet::new(), drawings: BTreeMap::new() };
        let (fs, dir, ctx, source) = (self.fs.clone(), self.dir().to_path_buf(), ctx.clone(), self.graphics());
        self.hand_over(move |stop| {
            files.drawings = source.drawings(&prj, &files.stamps);
            let written = cache::write(&*fs, &dir, &ctx, FOLDER_LAYOUT, encoded, built, files, stop);
            cache::log(&dir, &format!("written: {written:?}"));
            // A write that stopped leaves `.cache/` to the newer one, which may have begun in it.
            if written != Ok(true) && made && !stop() {
                cache::unmake(&*fs, &dir);
            }
            written
        })
    }

    /// The write of the open cache of the folder as its commits left it (plan 3.27, section 5:
    /// the saved state only, never an edit since): when it runs, the files changed since the
    /// cache was written are read alone into their sections, as an open does
    /// ([`ProjectFolder::patched`]), and the cache is written anew, all on the thread of the
    /// write. A commit writes only what changed, so the files, not the project in memory,
    /// say what the folder holds. None without a cache, for a folder this process did not
    /// read to edit ([`ProjectFolder::load`]: a reader never writes the cache) and for one of
    /// an older layout. Whether a cache was written.
    pub fn refresh_cache(&self) -> Option<cache::Write> {
        let context = self.cache.context()?;
        let read = SEEN.lock().is_ok_and(|all| all.contains_key(&self.key()));
        if !read || self.manifest.layout != FOLDER_LAYOUT {
            return None;
        }
        let mut folder = self.clone();
        // The cache of the user of the commit, also on a thread that has no context given.
        folder.cache = CacheFor::Given(context);
        // The writes of the read run in this one, under its number and with its question
        // whether to stop: a newer write of the folder handed out meanwhile still wins.
        let kept = cache::Writer::within();
        folder.writer = Some(kept.clone());
        // The project it reads is held while its cache is written, never kept: its pages on
        // disk are not those a save of the folder loads first (`FolderGraphics::keep`).
        folder.graphics = Some(folder.new_graphics());
        Some(cache::Write::new(&*self.fs, self.dir(), move |stop| {
            if stop() {
                return Err(cache::STOPPED.into());
            }
            // The records as the files have them: the cache holds them so, the snapshots are not read.
            let read = folder.read_cached_records(true, stop);
            if stop() {
                return Err(cache::STOPPED.into());
            }
            read?;
            kept.run_kept(stop)
        }))
    }

    /// The project of the files, the files seen and their sections for the open cache
    /// (`storage::sections::of_files`: none when they do not give the project as the files do;
    /// made only for a read whose stamps have the time `taken`: that of an open that writes
    /// the cache).
    fn read(&self, taken: Option<std::time::SystemTime>) -> Result<((Loaded, Seen), Option<sections::Encoded>), String> {
        self.read_listed(taken, None, false)
    }

    /// [`ProjectFolder::read`] of the files `listed` when they were listed already; `on_disk`: the
    /// pages whose graphics file can stay on disk are put on disk (`drawn`), for an open that
    /// remembers its files in a folder of this layout.
    fn read_listed(&self, taken: Option<std::time::SystemTime>, listed: Option<Vec<stamps::Listed>>, on_disk: bool) -> Result<((Loaded, Seen), Option<sections::Encoded>), String> {
        let (dir, fs) = (self.dir(), &*self.fs);
        let (mut files, mut seen) = (Files::new(), Seen::default());
        let recorded = integrity::read_hashes(fs, dir);
        // The files the open cache checks (`listed_files`): the rows, then the library items.
        let mut items = Files::new();
        let listed = match listed {
            Some(listed) => listed,
            None => phases::time("list", || listed_files(fs, dir))?,
        };
        phases::time("read", || -> Result<(), String> {
            for file in listed {
                let content = fs.read(&file.path).map_err(|e| cannot_read(&file.path, &e))?;
                seen.insert(file.name.clone(), file.stamp(fs, stamps::hash(&content), taken), &content, recorded.as_ref());
                match file.name {
                    rel if rel == INDEX_FILE => files.insert(storage::INDEX.to_string(), content),
                    rel if rel.starts_with(&format!("{LIBRARY}/")) => items.insert(rel, content),
                    rel => files.insert(rel, content),
                };
            }
            Ok(())
        })?;
        // Files this app did not write as they are now (all of them without a record): a
        // merge may have left both versions in one, a disk or a copy may have damaged it.
        let changed = integrity::changed(recorded.as_ref(), &seen.folded());
        // The markers here; the JSON is parsed once, by the reader, and a file is named
        // only when that fails.
        let mut json = Vec::new();
        for (rel, content) in files.iter().map(|(n, c)| (disk_name(n), c)).chain(items.iter().map(|(n, c)| (n.clone(), c))).filter(|(rel, _)| rel.ends_with(".json")) {
            if recorded.is_none() || changed.binary_search(&rel).is_ok() {
                integrity::check_markers(&rel, content).map_err(|e| integrity::with_backup(fs, dir, e))?;
            }
            json.push(rel);
        }
        let name_damaged = |e: String| match json.iter().find_map(|rel| fs.read(&dir.join(rel)).ok().and_then(|c| integrity::check_file(rel, &c).err())) {
            Some(damaged) => integrity::with_backup(fs, dir, damaged),
            None => e,
        };
        library::restore(&mut files, &items).map_err(name_damaged)?;
        // The graphics files that can stay on disk are not joined into the project, nor are the
        // embedded files only they name read (`drawn`).
        let mut drawn = if on_disk && self.manifest.layout == FOLDER_LAYOUT { drawn::take_apart(&mut files) } else { BTreeMap::new() };
        let wanted: BTreeSet<String> = files.values().flat_map(|content| storage::named_embedded(content)).collect();
        // The open cache reads embedded files only by the names this version gives them (those
        // of the drawings on disk too, when it checks them).
        let named_by_drawings: Vec<String> = drawn.values().flat_map(|content| storage::named_embedded(content)).collect();
        let named_as_now = wanted.iter().chain(&named_by_drawings).all(|path| storage::is_embedded_name(&path[EMBEDDED.len()..]));
        for path in wanted {
            let name = &path[EMBEDDED.len()..];
            // A missing file is reported by the reader (`storage::join`).
            if let Ok(content) = fs.read(&dir.join(DOCUMENTS).join(name)) {
                seen.name(format!("{DOCUMENTS}/{name}"));
                files.insert(path, content);
            }
        }
        // An embedded file a drawing on disk names and the folder lacks fails the open as it
        // fails the join of the drawing.
        if let Some(path) = named_by_drawings.iter().find(|path| !fs.is_file(&dir.join(DOCUMENTS).join(&path[EMBEDDED.len()..]))) {
            return Err(name_damaged(storage::missing_file(path)));
        }
        let (mut project, mut conversion) = storage::join(&files).map_err(name_damaged)?;
        // A project converted on reading takes its drawings in: the conversion may change them.
        if !drawn.is_empty() && (conversion.converted() || !conversion.steps.is_empty()) {
            for (id, content) in std::mem::take(&mut drawn) {
                for path in storage::named_embedded(&content) {
                    let name = &path[EMBEDDED.len()..];
                    if let Ok(document) = fs.read(&dir.join(DOCUMENTS).join(name)) {
                        seen.name(format!("{DOCUMENTS}/{name}"));
                        files.insert(path, document);
                    }
                }
                files.insert(storage::graphics::path(id), content);
            }
            (project, conversion) = storage::join(&files).map_err(name_damaged)?;
        }
        let drawn = cache::Drawn::all_of(drawn.into_iter().map(|(id, content)| (id, (seen.stamps.get(&storage::graphics::path(id)).map(|s| s.hash.clone()).unwrap_or_default(), content))).collect());
        self.put_on_disk(&mut project, &drawn);
        let encoded = if taken.is_some() && named_as_now { sections::of_files(files, &project) } else { None };
        Ok(((Loaded { project, conversion, changed }, seen), encoded))
    }

    /// Takes the daily backup ([`integrity::backup_due`]) from the files of the folder as
    /// they are, before a save or commit of the day changes them. A folder with a damaged
    /// file keeps the backup it has. Returns whether a backup was written.
    /// shortcut: on the calling thread, from the disk; the target writes it from memory while people keep working
    fn backup_at(&self, now: u64) -> Result<bool, String> {
        if !self.backup {
            return Ok(false);
        }
        let today = openecraft_parts::date_from_unix(now);
        let looked = BACKED.lock().ok().and_then(|b| b.get(&self.key()).cloned());
        if looked.is_some_and(|(day, retry)| day == today && now < retry) || !self.fs.is_file(&self.manifest_path) {
            return Ok(false);
        }
        let done = self.backup_due_at(now, &today);
        // A backup that failed is tried again a little later the same day.
        let retry = if done.is_ok() { u64::MAX } else { now + BACKUP_RETRY };
        if let Ok(mut b) = BACKED.lock() {
            b.insert(self.key(), (today, retry));
        }
        done
    }

    fn backup_due_at(&self, now: u64, today: &str) -> Result<bool, String> {
        let (dir, fs) = (self.dir(), &*self.fs);
        let _ = ignore_own_files(fs, dir);
        let path = dir.join(BACKUP);
        let existing = fs.read(&path).ok().and_then(|b| archive::manifest(&b).ok());
        let unrecorded = !fs.is_file(&dir.join(integrity::HASHES));
        let Some(held) = integrity::backup_due(existing.as_ref(), today, &integrity::generator(), unrecorded) else { return Ok(false) };
        let keep_until = if held { openecraft_parts::date_from_unix(now + integrity::KEEP_DAYS * 86_400) } else { String::new() };
        write_atomic(fs, &path, &self.backup_archive(today, keep_until, zip::MAX_UNPACKED)?)?;
        Ok(true)
    }

    /// The archive (`.oecz`) of the files of the project in the folder as they are, as
    /// [`ProjectFolder::unpack`] reads it: the manifest, `project.json`, `.gitattributes`,
    /// `.gitignore` and the files below `pages/`, `data/`, `documents/`, `models/`,
    /// `library/` and `history/`, the files [`ProjectFolder::archive_with`] takes, and the
    /// snapshots below `revisions/` the records name. A
    /// folder larger than an archive can be read back with (`limit` bytes,
    /// `zip::MAX_UNPACKED`) gets no backup.
    fn backup_archive(&self, today: &str, keep_until: String, limit: usize) -> Result<Vec<u8>, String> {
        let (dir, fs) = (self.dir(), &*self.fs);
        let manifest_name = self.manifest_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut paths: Vec<PathBuf> = [manifest_name.as_str(), INDEX_FILE, ".gitattributes", ".gitignore"].iter().map(|n| dir.join(n)).filter(|p| fs.is_file(p)).collect();
        for sub in ["pages", "data", DOCUMENTS, MODELS, LIBRARY, "history", snapshots::DIR] {
            paths.extend(walk(fs, &dir.join(sub)));
        }
        let (mut entries, mut size) = (Vec::new(), 0);
        for path in paths {
            let rel = rel_path(dir, &path);
            // Names the reader of an archive refuses (`archive::folder_files`) stay out.
            if volatile(&rel) || rel.contains([':', '\\']) {
                continue;
            }
            let content = fs.read(&path).map_err(|e| cannot_read(&path, &e))?;
            let rows = rel == INDEX_FILE || rel.starts_with("pages/") || rel.starts_with("data/") || library::is_file(&rel);
            if rel == manifest_name || rows && rel.ends_with(".json") {
                integrity::check_file(&rel, &content)?;
            }
            size += content.len();
            if size > limit || entries.len() + 2 > usize::from(u16::MAX) {
                return Err(tr_fmt!("The project folder is too large for the daily backup (more than {} MB)", limit >> 20));
            }
            entries.push((rel, content));
        }
        let mut zip = ZipWriter::new(today);
        let (mut files, mut pages) = (Vec::new(), 0);
        for (rel, content) in entries {
            if rel.starts_with("pages/") && !rel.ends_with(storage::graphics::EXT) {
                pages += 1;
            }
            zip.add(&rel, &content);
            files.push(rel);
        }
        let info = archive::Manifest {
            generator: integrity::generator(),
            version: archive::ARCHIVE_VERSION,
            format: fs.read(&dir.join(INDEX_FILE)).ok().and_then(|index| storage::index_format(&index)).unwrap_or(self.manifest.format),
            name: self.manifest.name.clone(),
            archived: today.into(),
            pages,
            files,
            keep_until,
            ..Default::default()
        };
        zip.add(MANIFEST_FILE, serde_json::to_string_pretty(&info).unwrap_or_default().as_bytes());
        Ok(zip.finish())
    }

    /// Records the hashes of the files as this save or commit left them; a record that
    /// did not change is not written (nor read) again.
    fn record(&self, seen: &Seen) -> Result<(), String> {
        let path = self.dir().join(integrity::HASHES);
        let json = integrity::hashes_json(&seen.folded());
        let hash = stamps::hash(json.as_bytes());
        let key = (self.fs.id(), path);
        let last = RECORDED.lock().ok().and_then(|r| r.get(&key).cloned());
        if last.as_ref() == Some(&hash) {
            return Ok(());
        }
        if last.is_some() || self.fs.read(&key.1).map_or(true, |old| old != json.as_bytes()) {
            write_atomic(&*self.fs, &key.1, json.as_bytes())?;
        }
        if let Ok(mut r) = RECORDED.lock() {
            r.insert(key, hash);
        }
        Ok(())
    }

    /// The record of the hashes of the files `seen` with its key, when it is to be written:
    /// none when this process last wrote or found the same record ([`ProjectFolder::record`]).
    fn record_change(&self, seen: &Seen) -> Option<(Key, String)> {
        let path = self.dir().join(integrity::HASHES);
        let json = integrity::hashes_json(&seen.folded());
        let key = (self.fs.id(), path);
        let last = RECORDED.lock().ok().and_then(|r| r.get(&key).cloned());
        if last.as_ref() == Some(&stamps::hash(json.as_bytes())) {
            return None;
        }
        (last.is_some() || self.fs.read(&key.1).map_or(true, |old| old != json.as_bytes())).then_some((key, json))
    }

    /// Makes the folder hold `prj`. A file another program changed since the project
    /// was read stays as it is (counted in `foreign`): the project lacks its changes
    /// until it is read again.
    pub fn save(&self, prj: &Project) -> Result<Saved, String> {
        self.save_with(prj, None)
    }

    /// [`ProjectFolder::save`] that gives the library items it added, changed, renamed or
    /// removed to `writer` as a revision line (`store::history`); none writes no line.
    /// A save that fails after writing item files still gives their line, kept pending.
    pub fn save_with(&self, prj: &Project, writer: Option<&mut Writer>) -> Result<Saved, String> {
        let mut touched = Touched::new(writer.is_some());
        let result = self.save_touching(prj, &mut touched);
        if let Some(writer) = writer {
            writer.client = prj.client;
            self.give(writer, &touched, result.is_ok());
        }
        result
    }

    /// Gives the library items a save or commit touched to `writer`: written at once after a
    /// save that `succeeded`, else kept pending for the next one.
    fn give(&self, writer: &mut Writer, touched: &Touched, succeeded: bool) {
        let entries = touched.entries();
        if succeeded {
            writer.record(&self.fs, self.dir(), &self.manifest.id, entries);
        } else if !entries.is_empty() {
            writer.hold(&self.fs, self.dir(), &self.manifest.id, entries);
        }
    }

    fn save_touching(&self, prj: &Project, touched: &mut Touched) -> Result<Saved, String> {
        // A step a crash or a refused rename stopped is finished first: later it would take its
        // files over those of this save.
        let theirs = self.finish_step(&fold::Retry::default())?;
        storage::refuse_newer_index(self.fs.read(&self.dir().join(INDEX_FILE)).ok().as_deref())?;
        let mut prj = prj.clone();
        prj.sync_device_ids();
        prj.format = prj.file_format();
        let (dir, fs) = (self.dir(), &*self.fs);
        // A large record keeps the file of its own it has (`storage::split_in`).
        // The graphics of the pages on disk of this folder stay as their files are (`drawn`).
        let drawing = self.graphics();
        let source: std::sync::Arc<dyn GraphicsSource> = drawing.clone();
        let stay_drawn: BTreeSet<String> = prj.pages.iter().filter(|pg| drawn::stays(pg, &source)).map(|pg| storage::graphics::path(pg.id)).collect();
        let mut files = graphics_left_on(&source, || storage::split_in(&prj, &|name| fs.is_file(&dir.join(disk_name(name)))))?;
        library::extract(&mut files)?;
        // The revisions name their snapshots (`storage::snapshots`).
        let snapshots = snapshots::fold(&prj, &mut files, &|| models_of(fs, dir), &|name| fs.is_file(&dir.join(name)))?;
        // A backup that fails (a damaged file, a full disk) does not stop the save.
        let _ = self.backup_at(now(&*self.fs));
        make_dir(fs, &dir.join(MODELS))?;
        // The graphics file of a page that stays stays too (`storage::graphics::stay`).
        let pages: Vec<String> = walk(fs, &dir.join("pages")).iter().map(|path| rel_path(dir, path)).collect();
        let stay = storage::graphics::stay(pages.iter().filter(|name| !stay_drawn.contains(*name)), &files);
        files.extend(stay);
        // A group file whose last record went stays, empty (`storage::emptied_groups`).
        let data: Vec<String> = walk(fs, &dir.join("data")).iter().map(|path| rel_path(dir, path)).collect();
        let emptied = storage::emptied_groups(&data, &files);
        files.extend(emptied);
        let items: Vec<String> = walk(fs, &dir.join(LIBRARY)).iter().map(|path| rel_path(dir, path)).collect();
        // shortcut: a folder this process did not read is taken as it is now, so a save over it keeps nothing of others
        let mut seen = SEEN.lock().ok().and_then(|all| all.get(&self.key()).cloned()).unwrap_or_else(|| hash_disk(fs, dir));
        let mut saved = Saved { foreign: theirs, ..Saved::default() };
        let (held, same) = ungrouped_foreign(fs, dir, &seen, data.iter().chain(&items), &files, &mut saved);
        files.retain(|name, _| !held_kind(name).is_some_and(|kind| held.contains(kind)));
        let marked = index_marked(fs, dir);
        if FOLDER_LAYOUT > self.manifest.layout {
            self.stamp(FOLDER_LAYOUT)?;
        }
        // The snapshots before the records that name them, each list after its files: a list on disk
        // names files that are there. Named by their content, never changed.
        for (name, content) in snapshots::in_write_order(&snapshots) {
            write_atomic(fs, &dir.join(name), content)?;
            saved.changed += 1;
        }
        // The library files first (the record files lose their items), the index last.
        for (name, content) in write_order(files.iter()) {
            drawing.before_change(name);
            if beside_their_page(fs, dir, name, &seen, |page| files.get(page)) {
                saved.foreign += 1;
                continue;
            }
            match index_as_written(name, content, marked, saved.foreign == 0)? {
                Some(index) => write_file(fs, dir, name, &index, &mut seen, &mut saved, touched)?,
                None => write_file(fs, dir, name, content, &mut seen, &mut saved, touched)?,
            }
        }
        // Pages and records the project dropped, and embedded files it replaced: only
        // those it read itself; the others came from elsewhere.
        let mut stayed = false;
        for top in ["pages", "data", DOCUMENTS, LIBRARY] {
            // The embedded files of pages on disk are not in `files`: none goes while there are any.
            if top == DOCUMENTS && !stay_drawn.is_empty() {
                continue;
            }
            for path in walk(fs, &dir.join(top)) {
                let rel = rel_path(dir, &path);
                if top == LIBRARY && !library::is_file(&rel) {
                    continue;
                }
                let named = if top == DOCUMENTS { format!("{EMBEDDED}{}", &rel[DOCUMENTS.len() + 1..]) } else { rel.clone() };
                if held_kind(&rel).is_some_and(|kind| held.contains(kind)) {
                    continue;
                }
                if (top == DOCUMENTS || rel.ends_with(".json")) && !files.contains_key(&named) && !stay_drawn.contains(&rel) {
                    let mut old = None;
                    let known = same.contains(&rel)
                        || match seen.stamps.get(&rel) {
                            Some(s) if top == DOCUMENTS => s.hash.is_empty(),
                            Some(_) => {
                                old = fs.read(&path).ok();
                                old.as_ref().is_some_and(|old| seen.holds(&rel, old))
                            }
                            None => false,
                        };
                    if known && old.is_none() && touched.wants(&rel) {
                        old = fs.read(&path).ok();
                    }
                    // A damaged graphics file of a page still held stays (`drawn`).
                    let removable = known && drawing.before_change(&rel);
                    if removable && fs.remove_file(&path).is_ok() {
                        if top == LIBRARY {
                            touched.file(&rel, old.as_deref(), None);
                        }
                        seen.remove(&rel);
                        saved.changed += 1;
                    } else if known {
                        stayed = true;
                    } else if top != DOCUMENTS {
                        saved.foreign += 1;
                    }
                }
            }
        }
        attribute_own_files(fs, dir, self.manifest.layout)?;
        ignore_own_files(fs, dir)?;
        // The ID and the standards may have been changed on disk meanwhile; a manifest
        // left damaged or half-merged is kept for the user to resolve.
        match self.disk_manifest() {
            Err(_) => saved.foreign += 1,
            Ok(base) => {
                let manifest = Manifest { name: prj.info.name.clone(), format: prj.file_format(), layout: FOLDER_LAYOUT, ..base.unwrap_or_else(|| self.manifest.clone()) };
                let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n";
                if fs.read(&self.manifest_path).map_or(true, |old| old != json.as_bytes()) {
                    write_atomic(fs, &self.manifest_path, json.as_bytes())?;
                    saved.changed += 1;
                }
            }
        }
        // The record is a cache: a failure to write it does not fail the save.
        let _ = self.record(&seen);
        // The open cache shows the folder as this save left it: not when files of another
        // program stayed, nor a file of the project that could not be removed.
        if let Some(ctx) = self.cache.context().filter(|_| saved.foreign == 0 && !stayed) {
            let (fs, dir, seen, source) = (self.fs.clone(), dir.to_path_buf(), seen.clone(), self.graphics());
            self.hand_over(move |stop| write_saved(&*fs, &dir, &ctx, prj, seen, &source, stop));
        }
        remember(self.key(), seen);
        Ok(saved)
    }

    /// Applies the changes of one operation: only the files of the changeset are written
    /// (the index last) and removed, with the rules of [`ProjectFolder::save`]: what
    /// another program changed is kept and counted. The manifest is raised to
    /// [`FOLDER_LAYOUT`] before the first write; the first commit after reading files of an
    /// older layout holds every file (`storage::pages_stale`). Needs the project read
    /// through [`ProjectFolder::load`] in this process (otherwise the files are taken as
    /// they are now). The files and the record of their hashes take their places as one
    /// step ([`fold`]).
    pub fn commit(&self, changes: &Changeset) -> Result<Saved, String> {
        self.commit_with(changes, None)
    }

    /// [`ProjectFolder::commit`] that gives the library items it added, changed, renamed or
    /// removed to `writer` as a revision line (`store::history`), under the client number the
    /// writer has; none writes no line.
    pub fn commit_with(&self, changes: &Changeset, writer: Option<&mut Writer>) -> Result<Saved, String> {
        self.commit_folded(changes, None, &fold::Retry::default(), writer).map_err(|stopped| stopped.error)
    }

    /// [`ProjectFolder::commit_with`] of a fold of the operation journal: with `seq`, the last
    /// folded sequence number goes into `journal/seq.json` in the same step, after the files.
    /// After an error with [`fold::Stopped::journaled`] the next commit or save finishes the
    /// step first: its changes count from the project of this one. The revision line follows
    /// the step: one that did not begin gives none, one to be finished keeps its line pending.
    pub fn commit_folded(&self, changes: &Changeset, seq: Option<u64>, retry: &fold::Retry, writer: Option<&mut Writer>) -> Result<Saved, fold::Stopped> {
        let mut touched = Touched::new(writer.is_some());
        let result = self.commit_touching(changes, seq, retry, &mut touched);
        if let Some(writer) = writer {
            match &result {
                Ok(_) => self.give(writer, &touched, true),
                Err(stopped) if stopped.journaled => self.give(writer, &touched, false),
                Err(_) => {}
            }
        }
        result
    }

    fn commit_touching(&self, changes: &Changeset, seq: Option<u64>, retry: &fold::Retry, touched: &mut Touched) -> Result<Saved, fold::Stopped> {
        let (dir, fs) = (self.dir(), &*self.fs);
        // A step a crash stopped is finished first; files another program changed since stay.
        let theirs = self.finish_step(retry)?;
        storage::refuse_newer_index(self.fs.read(&dir.join(INDEX_FILE)).ok().as_deref())?;
        let _ = self.backup_at(now(fs));
        let mut seen = SEEN.lock().ok().and_then(|all| all.get(&self.key()).cloned()).unwrap_or_else(|| hash_disk(fs, dir));
        let mut saved = Saved { foreign: theirs, ..Saved::default() };
        // The items of the library go to their own files; their record files in `data/`
        // (a folder written before) go with them.
        let mut records = changes.records.clone();
        let mut removed = changes.removed.clone();
        let on_disk = |dir: &str| seen.stamps.range(dir.to_string()..).next().is_some_and(|(rel, _)| rel.starts_with(dir));
        removed.extend(library::extract_with(&mut records, on_disk)?);
        removed.extend(library::removals(&changes.removed));
        // The baselines of an older layout went into the revisions (#1178): they go with the revisions written.
        if records.contains_key("data/revisions.json") {
            removed.extend(seen.stamps.keys().filter(|rel| rel.starts_with("data/baselines/")).cloned());
        }
        removed.extend(library::stale(&records, &changes.records, &changes.removed, seen.stamps.keys()));
        // The empty group files of a kind that has no records left go with its order.
        removed.extend(storage::groups_of_emptied_kinds(seen.stamps.keys(), &changes.removed, &records));
        // Record files of an older layout another program changed (`ungrouped_foreign`).
        let (held, same) = ungrouped_foreign(fs, dir, &seen, removed.iter(), &records, &mut saved);
        let grouped_held = |name: &str| held_kind(name).is_some_and(|kind| held.contains(kind));
        records.retain(|name, _| !grouped_held(name));
        removed.retain(|name| !grouped_held(name));
        let all = [&changes.pages, &records, &changes.files];
        // The record files of an older layout with items of the library: all written, or the index stays unmarked.
        let complete = library::record_files().into_iter().all(|name| records.contains_key(name) || removed.contains(name) || !fs.is_file(&dir.join(name)));
        let marked = index_marked(fs, dir);
        if FOLDER_LAYOUT > self.manifest.layout {
            self.stamp(FOLDER_LAYOUT)?;
        }
        if self.manifest.layout < FOLDER_LAYOUT {
            attribute_own_files(fs, dir, self.manifest.layout)?;
        }
        let drawing = self.graphics();
        let mut staged = Staged { writes: Vec::new(), written: Vec::new(), touched };
        // The snapshots before the records that name them; named by their content, never changed.
        for (name, content) in snapshots::in_write_order(&changes.snapshots).into_iter().filter(|(name, _)| !fs.is_file(&dir.join(name))) {
            staged.writes.push((name.clone(), content.clone()));
            saved.changed += 1;
        }
        for (name, content) in write_order(all.iter().flat_map(|set| set.iter())) {
            drawing.before_change(name);
            if beside_their_page(fs, dir, name, &seen, |page| changes.pages.get(page)) {
                saved.foreign += 1;
                continue;
            }
            // A group file another program changed: merged record by record.
            if let Some(merged) = merged_group(fs, dir, name, content, &seen, changes.bases.get(name)) {
                staged.writes.push((disk_name(name), merged));
                saved.changed += 1;
                continue;
            }
            let index = index_as_written(name, content, marked, complete && saved.foreign == 0)?;
            stage_file(fs, dir, name, index.as_deref().unwrap_or(content), &mut seen, &mut saved, &mut staged);
        }
        let mut gone = Vec::new();
        for name in &removed {
            let rel = disk_name(name);
            let path = dir.join(&rel);
            // The old content is read for the writer only (a library file).
            let old = if staged.touched.wants(&rel) { fs.read(&path).ok() } else { None };
            let known = same.contains(&rel) || old.as_ref().map_or_else(|| fs.read(&path).is_ok_and(|old| seen.holds(&rel, &old)), |old| seen.holds(&rel, old));
            if known {
                // A damaged graphics file of a page still held stays (`drawn`).
                if !drawing.before_change(&rel) {
                    continue;
                }
                staged.touched.file(&rel, old.as_deref(), None);
                gone.push(rel);
            } else if fs.is_file(&path) {
                saved.foreign += 1;
            }
        }
        for rel in &gone {
            seen.remove(rel);
        }
        // A change of the file format (standards that gained or lost their items) goes to the
        // manifest too, which older versions read before the project: in the same step.
        // A manifest left damaged or half-merged is kept for the user to resolve, as by `save`.
        if let Some(format) = changes.records.get(storage::INDEX).and_then(|index| storage::index_format(index)) {
            match self.disk_manifest() {
                Err(_) => saved.foreign += 1,
                Ok(base) => {
                    let base = base.unwrap_or_else(|| self.manifest.clone());
                    if base.format != format {
                        let json = serde_json::to_string_pretty(&Manifest { format, ..base }).map_err(|e| e.to_string())? + "\n";
                        let name = self.manifest_path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        staged.writes.push((name, json.into_bytes()));
                        saved.changed += 1;
                    }
                }
            }
        }
        // The record of the hashes, and the folded number, after the files: in the same step. The
        // record is a cache: a folder of the journal that cannot be made (a file in its place) leaves
        // both out instead of failing the step.
        let journal_dir = fs.create_dir_all(&dir.join(super::journal::DIR)).is_ok();
        let record = self.record_change(&seen).filter(|_| journal_dir);
        let seq = seq.filter(|_| journal_dir);
        if let Some((_, json)) = &record {
            staged.writes.push((integrity::HASHES.to_string(), json.clone().into_bytes()));
        }
        if let Some(seq) = seq {
            staged.writes.push((format!("{}/{}", super::journal::DIR, super::journal::SEQ_FILE), super::journal::seq_json(seq)));
        }
        let done = fold::apply(fs, dir, &staged.writes, &gone, retry);
        if done.as_ref().err().is_none_or(|stopped| stopped.journaled) {
            if let (Some((key, json)), Ok(mut r)) = (&record, RECORDED.lock()) {
                r.insert(key.clone(), stamps::hash(json.as_bytes()));
            }
        }
        if let Err(stopped) = done {
            // The next commit or save finishes a step with a journal before it looks at the
            // files: they are known as the step leaves them, not as another program's.
            if stopped.journaled {
                remember(self.key(), seen);
                drawing.set_stopped(true);
            }
            return Err(stopped);
        }
        saved.changed += gone.len();
        // The stamps of the files written, with the times they have now.
        for (rel, hash, content) in staged.written {
            let stamp = fs.stat(&dir.join(&rel)).map_or_else(|_| Stamp { hash: hash.clone(), ..Stamp::default() }, |stat| Stamp::written(&stat, hash.clone()));
            seen.insert(rel, stamp, &content, None);
        }
        remember(self.key(), seen);
        Ok(saved)
    }

    /// Turns a project file (`.oec`), an archive (`.oecz`) or a split project (`.oecp`
    /// index) into the new project folder `dir`. The original stays; when opening it
    /// converted it, a backup of it is made beside it (`archive::backup_original`).
    /// Returns the folder, what was converted and the backup.
    pub fn import(source: &Path, dir: &Path) -> Result<(ProjectFolder, Conversion, Option<PathBuf>), String> {
        ProjectFolder::import_in(&fsys::native(), source, dir)
    }

    /// [`ProjectFolder::import`] on the file system `fs`.
    pub fn import_in(fs: &Fs, source: &Path, dir: &Path) -> Result<(ProjectFolder, Conversion, Option<PathBuf>), String> {
        let packed = fs.read(source).ok().filter(|b| archive::is_archive(b));
        if let Some(bytes) = packed.filter(|b| archive::manifest(b).is_ok_and(|m| m.version >= archive::FOLDER_ARCHIVE)) {
            let (folder, conv) = ProjectFolder::unpack_in(fs, &bytes, dir)?;
            return Ok((folder, conv, None));
        }
        let (prj, conv, backup) = if split_folder::is_index(source) {
            let (prj, conv) = split_folder::open_in(&**fs, source)?;
            (prj, conv, None)
        } else {
            let bytes = fs.read(source).map_err(|e| cannot_read(source, &e))?;
            let (prj, conv) = archive::read_project(&bytes)?;
            let backup = archive::backup_original_in(&**fs, source, &bytes, &conv)?;
            (prj, conv, backup)
        };
        Ok((ProjectFolder::create_in(fs, dir, &prj)?, conv, backup))
    }

    /// The archive (`.oecz`, version 3) of this folder with `prj` as its project: the
    /// files the folder would hold after a save (the manifest with the project's name,
    /// `project.json`, `pages/`, `data/`, `documents/`) and the `models/`, `library/` and
    /// `history/` files of the disk, never locks, temporary files, journals, `.cache/` or `output/`. The `manifest.json` and the optional PDF are those of other archives.
    /// The PDF is drawn with the reports of a registry (built-in and of plugins), as
    /// `archive::archive_with`.
    pub fn archive_with(&self, prj: &Project, opts: &ArchiveOptions, reports: archive::Reports) -> Result<Vec<u8>, String> {
        let beside = self.beside_project()?;
        self.archive_beside(prj, opts, reports, beside)
    }

    /// The `models/`, `library/` and `history/` files of the disk an archive of this folder takes
    /// ([`ProjectFolder::archive_with`]), read at once: an archive written beside the window (a job)
    /// takes them as they were when it started, while the window's saves go on.
    pub fn beside_project(&self) -> Result<Beside, String> {
        let mut files = Vec::new();
        for top in [MODELS, LIBRARY, "history"] {
            for path in walk(&*self.fs, &self.dir().join(top)) {
                let rel = rel_path(self.dir(), &path);
                if !volatile(&rel) && !library::is_file(&rel) {
                    files.push((rel, self.fs.read(&path).map_err(|e| cannot_read(&path, &e))?));
                }
            }
        }
        Ok(Beside(files))
    }

    /// [`ProjectFolder::archive_with`] with the files `beside` read before.
    pub fn archive_beside(&self, prj: &Project, opts: &ArchiveOptions, reports: archive::Reports, beside: Beside) -> Result<Vec<u8>, String> {
        let mut prj = prj.clone();
        prj.sync_device_ids();
        prj.format = prj.file_format();
        if opts.compact {
            prj.leave_out_kept_states();
            prj.wiring_marks.clear();
        }
        // The files as the folder has them: a large record in the file of its own it has there.
        let mut split = storage::split_in(&prj, &|name| self.fs.is_file(&self.dir().join(disk_name(name))))?;
        library::extract(&mut split)?;
        let manifest = Manifest { name: prj.info.name.clone(), format: prj.file_format(), layout: FOLDER_LAYOUT, ..self.manifest.clone() };
        let manifest_name = self.manifest_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| format!("{}.{EXT}", file_stem(&prj.info.name)));
        let mut entries: Vec<(String, Vec<u8>)> = vec![(manifest_name, (serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n").into_bytes())];
        entries.extend(split.get_key_value(storage::INDEX).into_iter().chain(split.iter().filter(|(n, _)| *n != storage::INDEX)).map(|(n, c)| (disk_name(n), c.clone())));
        entries.extend([(".gitattributes".to_string(), ATTRIBUTES.as_bytes().to_vec()), (".gitignore".to_string(), IGNORE.as_bytes().to_vec())]);
        entries.extend(beside.0);
        let mut zip = ZipWriter::new(&opts.date);
        for (name, content) in &entries {
            zip.add(name, content);
        }
        let mut files: Vec<String> = entries.into_iter().map(|(n, _)| n).collect();
        if let Some(pdf) = opts.pdf {
            zip.add(PDF_FILE, archive::pdf_with(pdf, &prj, reports).as_bytes());
            files.push(PDF_FILE.into());
        }
        let info = archive::Manifest {
            generator: format!("OpenECraft {}", env!("CARGO_PKG_VERSION")),
            version: archive::ARCHIVE_VERSION,
            format: prj.file_format(),
            name: prj.info.name.clone(),
            description: prj.info.description.clone(),
            revision: prj.info.revision.clone(),
            archived: opts.date.clone(),
            comment: opts.comment.clone(),
            pages: prj.pages.len(),
            files,
            keep_until: String::new(),
        };
        zip.add(MANIFEST_FILE, serde_json::to_string_pretty(&info).unwrap_or_default().as_bytes());
        Ok(zip.finish())
    }

    /// Copies the files of this folder that are not the project ([`is_beside_project`]:
    /// `models/`, the `library/` files that are no records and, with `history`,
    /// `history/`) into the folder of the manifest `to`: a copy of the project keeps them.
    fn copy_beside_project(&self, to: &Path, history: bool) -> Result<(), String> {
        let fs = &*self.fs;
        for top in [MODELS, LIBRARY, "history"] {
            for path in walk(fs, &self.dir().join(top)) {
                let rel = rel_path(self.dir(), &path);
                if is_beside_project(&rel, history) {
                    write_atomic(fs, &folder_of(to).join(&rel), &fs.read(&path).map_err(|e| cannot_read(&path, &e))?)?;
                }
            }
        }
        Ok(())
    }

    /// The archive of a new project folder (a project ID of its own) holding `prj` and,
    /// of the `entries` of the archive of another project folder, the files that are not
    /// the project ([`is_beside_project`]): the copy of a folder archive. Built in memory.
    fn archive_copy(prj: &Project, entries: &[(String, Vec<u8>)], history: bool, opts: &ArchiveOptions, reports: archive::Reports) -> Result<Vec<u8>, String> {
        let fs: Fs = std::sync::Arc::new(fsys::MemoryFs::new());
        let folder = ProjectFolder::create_in(&fs, Path::new("/copy"), prj)?;
        for (rel, content) in entries.iter().filter(|(rel, _)| is_beside_project(rel, history)) {
            write_atomic(&*fs, &folder.dir().join(rel), content)?;
        }
        folder.archive_with(prj, opts, reports)
    }

    /// Unpacks an archive of a project folder into the new or empty folder `dir` (every
    /// file through a temporary file and a rename) and opens it. The project is read
    /// before anything is written, so a damaged archive leaves the folder as it was.
    pub fn unpack(bytes: &[u8], dir: &Path) -> Result<(ProjectFolder, Conversion), String> {
        ProjectFolder::unpack_in(&fsys::native(), bytes, dir)
    }

    /// [`ProjectFolder::unpack`] on the file system `fs`.
    pub(crate) fn unpack_in(fs: &Fs, bytes: &[u8], dir: &Path) -> Result<(ProjectFolder, Conversion), String> {
        let version = archive::manifest(bytes).map_or(0, |m| m.version);
        if version > archive::ARCHIVE_VERSION {
            return Err(crate::error_kind::coded(crate::error_kind::ErrorKind::NeedsUpgrade, tr_fmt!("The archive was written by a newer version (archive version {})", version)));
        }
        let entries = zip::read_zip(bytes)?;
        let (manifest, files) = archive::folder_files(&entries)?.ok_or_else(|| tr("The archive contains no project folder").to_string())?;
        let (_, conv) = storage::join(&files)?;
        if fs.list(dir).is_ok_and(|found| !found.is_empty()) {
            return Err(tr_fmt!("The folder {} is not empty: a project folder needs a folder of its own", dir.display()));
        }
        make_dir(&**fs, dir)?;
        let manifest_path = dir.join(&manifest);
        // The manifest last: a folder without one is no project yet.
        for (name, content) in entries.iter().filter(|(n, _)| *n != manifest && in_folder(n)) {
            write_atomic(&**fs, &dir.join(name), content)?;
        }
        if let Some((_, content)) = entries.iter().find(|(n, _)| *n == manifest) {
            write_atomic(&**fs, &manifest_path, content)?;
        }
        Ok((ProjectFolder::open_in(fs, &manifest_path)?, conv))
    }

    /// Writes the project as a project file (`.oec`), the exchange and git format.
    pub fn export(&self, file: &Path) -> Result<(), String> {
        let json = self.peek()?.project.checked_json()?;
        self.fs.write(file, json.as_bytes()).map_err(|e| tr_fmt!("Cannot write {}: {}", file.display(), io_error(&e)))
    }
}

/// Writes the whole `.gitattributes` when the folder has none; for a folder of the older layout
/// `from` adds the lines of [`LATER_ATTRIBUTES`] of the layouts after it that the one it has lacks
/// (the other lines stay as the user has them); one that is no text stays as it is.
fn attribute_own_files(fs: &dyn FileSystem, dir: &Path, from: u32) -> Result<(), String> {
    let path = dir.join(".gitattributes");
    if !fs.exists(&path) {
        return write_atomic(fs, &path, ATTRIBUTES.as_bytes());
    }
    if from >= FOLDER_LAYOUT {
        return Ok(());
    }
    let Ok(mut text) = fs.read(&path).map_err(drop).and_then(|b| String::from_utf8(b).map_err(drop)) else { return Ok(()) };
    let missing: Vec<&str> = LATER_ATTRIBUTES.iter().filter(|(layout, own)| *layout > from && !text.lines().any(|l| l.trim() == *own)).map(|(_, own)| *own).collect();
    if missing.is_empty() {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for own in missing {
        text.push_str(own);
        text.push('\n');
    }
    write_atomic(fs, &path, text.as_bytes())
}

/// Stamps the files of `seen` again at `taken`, a time of the file system after a save wrote
/// them, so that the next check finds them clean instead of hashing them: the stamps a save
/// takes have the time of the write (racily clean) or none (a file left as it was). A stamp
/// clean on its size and times alone keeps its hash; a racily clean one or one without a
/// time is read and hashed again first, since another program may have written the file
/// in the time step of the save with the same size, and keeps its stamp when the hash
/// differs. A file whose size or times changed since its stamp keeps it too, as does a link.
fn restamp(fs: &dyn FileSystem, dir: &Path, seen: &mut Seen, taken: std::time::SystemTime) {
    let due: Vec<(String, PathBuf, Stat)> = seen
        .stamps
        .iter()
        .filter(|(_, s)| !s.hash.is_empty() && s.modified.is_some() && s.taken.is_none_or(|t| t < taken))
        .filter_map(|(rel, _)| {
            // A link is hashed at every check (`storage::stamps::stamp`): it gets no time.
            let path = dir.join(rel);
            let stat = fs.stat(&path).ok().filter(|_| fs.link_target(&path).is_none())?;
            Some((rel.clone(), path, stat))
        })
        .collect();
    let resolution = stamps::resolution(due.iter().map(|(_, _, stat)| stat));
    let stamped = crate::parallel::par_map(&due, |(rel, path, stat)| -> Option<Stamp> {
        let stamp = seen.stamps.get(rel)?;
        if (stamp.len, stamp.modified, stamp.changed, stamp.inode) != (stat.len, stat.modified, stat.changed, stat.inode) {
            return None;
        }
        if stamp.racy(resolution) && fs.read(path).ok().is_none_or(|content| stamps::hash(&content) != stamp.hash) {
            return None;
        }
        Some(Stamp::new(stat, stamp.hash.clone(), Some(taken)))
    });
    for ((rel, _, _), stamp) in due.iter().zip(stamped) {
        if let Some(stamp) = stamp {
            seen.stamps.insert(rel.clone(), stamp);
        }
    }
}

/// Adds the lines of [`OWN_FILES`] a `.gitignore` of the folder lacks, or writes the
/// whole `.gitignore` when there is none; one that is no text stays as it is.
fn ignore_own_files(fs: &dyn FileSystem, dir: &Path) -> Result<(), String> {
    let path = dir.join(".gitignore");
    if !fs.exists(&path) {
        return write_atomic(fs, &path, IGNORE.as_bytes());
    }
    let Ok(mut text) = fs.read(&path).map_err(drop).and_then(|b| String::from_utf8(b).map_err(drop)) else { return Ok(()) };
    let listed = |own: &str| text.lines().any(|l| l.trim() == own || l.trim() == own.trim_start_matches('/'));
    let missing: Vec<&str> = OWN_FILES.iter().copied().filter(|own| !listed(own)).collect();
    if missing.is_empty() {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    for own in missing {
        text.push_str(own);
        text.push('\n');
    }
    write_atomic(fs, &path, text.as_bytes())
}

/// Files of an archive that belong into a project folder.
fn in_folder(name: &str) -> bool {
    let top = ["pages/", "data/", "documents/", "models/", "library/", "history/", "revisions/"].iter().any(|t| name.starts_with(t));
    !name.ends_with('/') && !volatile(name) && (top || (!name.contains('/') && name != MANIFEST_FILE && name != PDF_FILE))
}

/// Where a new project chosen at `chosen` goes: a split project or project folder chosen
/// among other files in a folder of its own ([`split_folder::place`], [`place`]), any other
/// file as chosen.
pub fn place_new(chosen: &Path) -> PathBuf {
    if crate::store::is_split_index(chosen) {
        split_folder::place(chosen)
    } else if is_manifest(chosen) {
        place(chosen)
    } else {
        chosen.to_path_buf()
    }
}

/// Copies the files beside the project of the folder of the manifest `from` (`models/`,
/// the `library/` files that are no records and, with `history`, `history/`) into the
/// folder of the manifest `to`, the copy of that project.
pub fn copy_beside_project(from: &Path, to: &Path, history: bool) -> Result<(), String> {
    ProjectFolder::open(from)?.copy_beside_project(to, history)
}

/// The copy holding `prj` of the archive `bytes` if it is the archive of a project folder:
/// the archive of a new folder (a project ID of its own) with the files beside the project
/// of the original (`history/` with `history`). None for another archive.
pub fn archive_copy(prj: &Project, bytes: &[u8], history: bool, opts: &ArchiveOptions, reports: archive::Reports) -> Option<Result<Vec<u8>, String>> {
    let entries = zip::read_zip(bytes).ok()?;
    entries.iter().any(|(n, _)| !n.contains('/') && is_manifest(Path::new(n))).then(|| ProjectFolder::archive_copy(prj, &entries, history, opts, reports))
}

/// A file of a project folder (path in the folder) that a copy of the project takes beside
/// the project itself: below `models/`, below `library/` if no record and, with
/// `history`, below `history/`.
fn is_beside_project(rel: &str, history: bool) -> bool {
    let below = |top: &str| rel.strip_prefix(top).is_some_and(|r| r.starts_with('/') && r.len() > 1);
    !volatile(rel) && !rel.contains(['\\', ':']) && !rel.split('/').any(|c| c == "..") && (below(MODELS) || (below(LIBRARY) && !library::is_file(rel)) || (history && below("history")))
}

/// Files that are no part of a project: locks, files of a save in progress, journals and
/// caches of the folder.
fn volatile(rel: &str) -> bool {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    rel.split('/').next().is_some_and(|c| NON_PROJECT_DIRS.contains(&c)) || rel == NON_PROJECT_FILE || [".tmp", ".lock", ".journal", "-journal", "-wal", "-shm"].iter().any(|e| file.ends_with(e))
}

/// The files an open reads, as the listing gives them (`storage::stamps::Listed`): the index,
/// the files below `pages/` and `data/`, and the library files; the open of the files reads
/// these and the open cache checks these.
fn listed_files(fs: &dyn FileSystem, dir: &Path) -> Result<Vec<stamps::Listed>, String> {
    let index = dir.join(INDEX_FILE);
    let stat = fs.stat(&index).map_err(|e| cannot_read(&index, &e))?;
    let mut files = vec![(index, stat)];
    for top in ["pages", "data"] {
        files.extend(walk_listed(fs, &dir.join(top)));
    }
    files.extend(walk_listed(fs, &dir.join(LIBRARY)).into_iter().filter(|(path, _)| library::is_file(&rel_path(dir, path))));
    Ok(files.into_iter().map(|(path, stat)| stamps::Listed { name: rel_path(dir, &path), path, stat }).collect())
}

/// The time an open took and the files it listed then.
type Looked = (std::time::SystemTime, Vec<stamps::Listed>);

/// Why the open cache was not taken, with what its check looked at when it got that far.
type Miss = (String, Option<Looked>);

/// Where an open of a folder took its project from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    /// The files: no cache, or one that did not fit.
    Files,
    /// The files, after which the open cache was written.
    Written,
    /// The open cache.
    Cache,
    /// The open cache with the files changed since read alone.
    Patched,
}

/// The files of the project folder of `manifest` as its reader lists them (the index as
/// [`storage::INDEX`], the pages, the data and the items of the library, [`listed_files`], and the
/// lists of the snapshots),
/// read without the checks of the reader: for tools that check the files themselves.
pub fn files_of(manifest: &Path) -> Result<Files, String> {
    let fs = fsys::native();
    let dir = folder_of(manifest);
    let mut files = Files::new();
    for file in listed_files(&*fs, dir)? {
        let content = fs.read(&file.path).map_err(|e| cannot_read(&file.path, &e))?;
        files.insert(if file.name == INDEX_FILE { storage::INDEX.to_string() } else { file.name }, content);
    }
    // The lists of the snapshots the records name (`storage::snapshots`).
    for path in walk(&*fs, &dir.join(snapshots::DIR)) {
        let rel = rel_path(dir, &path);
        if snapshots::is_list(&rel) {
            files.insert(rel, fs.read(&path).map_err(|e| cannot_read(&path, &e))?);
        }
    }
    Ok(files)
}

/// Version of the folder format. 1 was the split layout 1 without library files; 2 the
/// split layout 1 with library files, or the split layout 2 (`storage::LAYOUT`) without
/// them; 3 is [`DB_LAYOUT`]; 4 the library files with the split layout 2 (roadmap 3.28);
/// 5 the files of `storage::canonical` (split layout 3, plan 3.25), with or without
/// library files; 6 the library files of the twelve kinds with their hidden IDs
/// (roadmap 3.4); 7 the graphics of a page in a file of its own (split layout 4); 8 cables
/// and harnesses in group files by id (split layout 5); 9 one file per part named by its
/// number, `library/general/part/<prefix>/<rest>.json` (split layout 6); 10 the library files
/// of the forms of the report kinds, the rule sets, the plot style table and the dictionary
/// (roadmap 3.4); 11 the library files of the labeling schemes (roadmap 3.4); 12 those of the page
/// types (roadmap 2.38); 13 those of the report definitions (roadmap 3.20); 14 those of the check
/// schemes (roadmap 2.34); 15 those of the view definitions (roadmap 2.41); 16 the snapshots of the
/// revisions and baselines in `revisions/`, their records naming them (`storage::snapshots`, plan
/// 3.19); 17 the library files of the revision styles (roadmap 3.19); 18 a released revision and the
/// baseline of its release as one snapshot of the whole project, both records naming it (plan 3.19
/// PR 2); 19 no baselines: a release or a checkpoint keeps the whole
/// project in its revision, whose record names the snapshot of the project (#1178); 20 the library
/// files of the import schemes and export profiles (plan 3.22 follow-ups PR 2); 21 the property
/// values of an object in a record of its own in group files by its id (split layout 7, #1211); 22 the
/// library files of the numbering schemes of the revision index (roadmap F19.4); 23 the foreign keys
/// of each system in a file of their own (split layout 8, 3.22 follow-ups PR 4); 24 the library files
/// of the segment definitions (roadmap 2.28 PR 3). A save or
/// commit of an older folder raises it and writes every file: the versions before do not take
/// the files of this one.
pub const FOLDER_LAYOUT: u32 = 24;

/// Library files first, the index last, the rest between: the record files lose their
/// items, so a failure after them must not leave the items nowhere.
fn write_order<'a>(files: impl Iterator<Item = (&'a String, &'a Vec<u8>)>) -> Vec<(&'a String, &'a Vec<u8>)> {
    let mut files: Vec<_> = files.collect();
    files.sort_by_key(|(name, _)| if name.starts_with("library/") { 0 } else if *name == storage::INDEX { 2 } else { 1 });
    files
}

/// The version of the library files the index of the folder names (`library::restore`); none: 0.
fn index_marked(fs: &dyn FileSystem, dir: &Path) -> u32 {
    fs.read(&dir.join(INDEX_FILE)).ok().and_then(|index| storage::index_library(&index).ok()).unwrap_or_default()
}

/// The file `name` with `content` as a write leaves it, if otherwise: the index names the version
/// of the library files only if it named it before (`marked`) or the write left no record of an
/// older layout with items of the library (`complete`: every one written, none another program
/// changed); otherwise it keeps the version it had, and reading takes such a record of a kind filed
/// since for that of an interrupted save, the files win.
fn index_as_written(name: &str, content: &[u8], marked: u32, complete: bool) -> Result<Option<Vec<u8>>, String> {
    if name != storage::INDEX || marked >= library::INDEX_LIBRARY || complete {
        return Ok(None);
    }
    storage::index_unmarked(content, marked).map(Some)
}

/// A link whose target is gone: another program's, as in the split format; a write would make
/// its target and folders again wherever it points (a share not mounted).
fn gone_link(fs: &dyn FileSystem, path: &Path) -> bool {
    fs.link_target(path).is_some() && fs.stat(path).is_err()
}

/// Writes one file of the split format into the folder unless it holds the content
/// already; a file another program changed since it was read is kept and counted, also a
/// link whose target is gone.
fn write_file(fs: &dyn FileSystem, dir: &Path, name: &str, content: &[u8], seen: &mut Seen, saved: &mut Saved, touched: &mut Touched) -> Result<(), String> {
    let rel = disk_name(name);
    let path = dir.join(&rel);
    if name.starts_with(EMBEDDED) {
        // Named by their content.
        if gone_link(fs, &path) {
            saved.foreign += 1;
            return Ok(());
        }
        if !fs.is_file(&path) {
            write_atomic(fs, &path, content)?;
            saved.changed += 1;
        }
        seen.name(rel);
        return Ok(());
    }
    let hash = stamps::hash(content);
    let stamp = match fs.read(&path) {
        Err(_) if gone_link(fs, &path) => {
            saved.foreign += 1;
            return Ok(());
        }
        // Unchanged: the stamp it has, or one without a time (hashed at the next check).
        Ok(old) if old == content => match seen.stamps.get(&rel) {
            Some(kept) if kept.hash == hash => kept.clone(),
            _ => Stamp { hash, ..Stamp::default() },
        },
        Ok(old) if !seen.holds(&rel, &old) => {
            saved.foreign += 1;
            return Ok(());
        }
        old => {
            write_atomic(fs, &path, content)?;
            saved.changed += 1;
            touched.file(&rel, old.ok().as_deref(), Some(content));
            match fs.stat(&path) {
                Ok(stat) => Stamp::written(&stat, hash),
                Err(_) => Stamp { hash, ..Stamp::default() },
            }
        }
    };
    seen.insert(rel, stamp, content, None);
    Ok(())
}

/// The files of one commit to write ([`fold::apply`]), by their path in the folder, and those
/// of them with a hash, with their content, whose stamps are taken once they are in place.
struct Staged<'a> {
    writes: Vec<(String, Vec<u8>)>,
    written: Vec<(String, String, Vec<u8>)>,
    /// The library files among them and among those that go, for the revision line of the commit.
    touched: &'a mut Touched,
}

/// [`write_file`] for a commit: a file to write is staged instead of written.
fn stage_file(fs: &dyn FileSystem, dir: &Path, name: &str, content: &[u8], seen: &mut Seen, saved: &mut Saved, staged: &mut Staged) {
    let rel = disk_name(name);
    let path = dir.join(&rel);
    if name.starts_with(EMBEDDED) {
        // Named by their content.
        if gone_link(fs, &path) {
            saved.foreign += 1;
            return;
        }
        if !fs.is_file(&path) {
            staged.writes.push((rel.clone(), content.to_vec()));
            saved.changed += 1;
        }
        seen.name(rel);
        return;
    }
    let hash = stamps::hash(content);
    match fs.read(&path) {
        Err(_) if gone_link(fs, &path) => saved.foreign += 1,
        // Unchanged: the stamp it has, or one without a time (hashed at the next check).
        Ok(old) if old == content => {
            let stamp = match seen.stamps.get(&rel) {
                Some(kept) if kept.hash == hash => kept.clone(),
                _ => Stamp { hash, ..Stamp::default() },
            };
            seen.insert(rel, stamp, content, None);
        }
        Ok(old) if !seen.holds(&rel, &old) => saved.foreign += 1,
        old => {
            staged.touched.file(&rel, old.ok().as_deref(), Some(content));
            staged.writes.push((rel.clone(), content.to_vec()));
            saved.changed += 1;
            // Known by its hash for the record now, by its stamp once it is in place.
            seen.insert(rel.clone(), Stamp { hash: hash.clone(), ..Stamp::default() }, content, None);
            staged.written.push((rel, hash, content.to_vec()));
        }
    }
}

/// The record files of an older layout (`data/cables/<x>/<id>.json`, and the part files of a
/// folder before layout 9, `library/general/part/<name>~<hash>.json`) among `names` that another
/// program changed or wrote since this process saw the folder, measured against the files `files`
/// a write puts there (`storage::ungrouped`, `library::old_part`): the kinds whose files the write
/// leaves as they are, as one such file holds a record with other values than its group file (or
/// the part file of its number) would (removing the old file would lose them, keeping it beside
/// the new file would leave the record in two files), and the files that hold what their new
/// file holds (removed as if they were known). The files of the kinds held back count as foreign
/// in `saved`.
fn ungrouped_foreign<'a>(fs: &dyn FileSystem, dir: &Path, seen: &Seen, names: impl Iterator<Item = &'a String>, files: &Files, saved: &mut Saved) -> (BTreeSet<&'static str>, BTreeSet<String>) {
    let (mut held, mut same) = (BTreeSet::new(), BTreeSet::new());
    for name in names.filter(|name| storage::ungrouped_file(name) || storage::old_part_file(name) || library::old_part_file(name)) {
        let Ok(content) = fs.read(&dir.join(disk_name(name))) else { continue };
        if seen.holds(name, &content) {
            continue;
        }
        match storage::ungrouped(name, &content, files).or_else(|| library::old_part(name, &content, files)) {
            Some(storage::Ungrouped::Same) => {
                same.insert(name.clone());
            }
            Some(storage::Ungrouped::Other) => {
                held.extend(held_kind(name));
                saved.foreign += 1;
            }
            _ => {}
        }
    }
    (held, same)
}

/// The kind [`ungrouped_foreign`] holds back that the file `name` belongs to: a grouped kind, or
/// the parts (their record files and their library files).
fn held_kind(name: &str) -> Option<&'static str> {
    storage::older_kind(name).or_else(|| library::part_file(name).then_some("parts"))
}

/// The group file `name` merged record by record (`storage::merge`) when another program changed
/// it since this process saw it: ours (`content`) and theirs (on disk) from `base` (the file as
/// the store held it). None: not changed by another program, or one record changed on both sides
/// (the file is kept as theirs and counted, as every file of another program).
fn merged_group(fs: &dyn FileSystem, dir: &Path, name: &str, content: &[u8], seen: &Seen, base: Option<&Vec<u8>>) -> Option<Vec<u8>> {
    storage::group_kind(name)?;
    let rel = disk_name(name);
    let theirs = fs.read(&dir.join(&rel)).ok()?;
    if theirs == content || seen.holds(&rel, &theirs) {
        return None;
    }
    let merged = storage::merge::merge_file(name, base.map(Vec::as_slice).unwrap_or_default(), content, &theirs).ok()?;
    merged.conflicts.is_empty().then_some(merged.content)
}

/// Whether `name` is the graphics file of a page whose file another program changed (and the
/// project does not write as they did): that page file stays theirs, and one of an older layout
/// holds the graphics of the page too, so its graphics file is not written beside it.
fn beside_their_page<'a>(fs: &dyn FileSystem, dir: &Path, name: &str, seen: &Seen, ours: impl Fn(&str) -> Option<&'a Vec<u8>>) -> bool {
    let Some(page) = storage::graphics::page_file(name) else { return false };
    let rel = disk_name(&page);
    fs.read(&dir.join(&rel)).is_ok_and(|old| ours(&page) != Some(&old) && !seen.holds(&rel, &old))
}

/// `files/<hash>.<ext>` is `documents/<hash>.<ext>` on disk, the index is `project.json`.
fn disk_name(name: &str) -> String {
    if name == storage::INDEX {
        INDEX_FILE.into()
    } else if let Some(file) = name.strip_prefix(EMBEDDED) {
        format!("{DOCUMENTS}/{file}")
    } else {
        name.into()
    }
}

pub(super) fn rel_path(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default()
}

fn folder_of(manifest: &Path) -> &Path {
    match manifest.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

fn remember(manifest: Key, seen: Seen) {
    if let Ok(mut all) = SEEN.lock() {
        all.insert(manifest, seen);
    }
}

/// The stamps (with their BLAKE3 hashes) of the library files of the folder of `manifest` on `fs`
/// by path, as this process last read or wrote them; none when it did neither (`store::library_watch`).
pub(super) fn seen_library(fs: &Fs, manifest: &Path) -> Option<BTreeMap<String, Stamp>> {
    let all = SEEN.lock().ok()?;
    let seen = all.get(&(fs.id(), manifest.to_path_buf()))?;
    Some(seen.stamps.iter().filter(|(rel, _)| library::is_file(rel)).map(|(rel, s)| (rel.clone(), s.clone())).collect())
}

/// The library files `files` of the folder of `manifest` seen as they hold now and those of
/// `gone` seen removed: a save takes them as the project's, not as changes of another program
/// it keeps. `forget`: `files` are no longer known instead, so that a save keeps them.
pub(super) fn see_library(fs: &Fs, manifest: &Path, files: &Files, gone: &BTreeSet<String>, forget: bool) {
    let dir = folder_of(manifest);
    let Ok(mut all) = SEEN.lock() else { return };
    let Some(seen) = all.get_mut(&(fs.id(), manifest.to_path_buf())) else { return };
    for (rel, content) in files {
        let path = dir.join(rel);
        match fs.stat(&path) {
            Ok(stat) if !forget => seen.insert(rel.clone(), stamps::stamp(&**fs, &path, &stat, stamps::hash(content), None), content, None),
            _ => seen.remove(rel),
        }
    }
    for rel in gone {
        seen.remove(rel);
    }
}

/// Writes the open cache of `prj`, which a save just wrote into the folder `dir`
/// with the files `seen`: the time of the file system is taken now and the files are
/// stamped again with it ([`restamp`]), so that a file another program changed since keeps
/// the stamp of the save and is read by the next open. `.cache/` made for it goes again when
/// no cache is written.
fn write_saved(fs: &dyn FileSystem, dir: &Path, ctx: &Context, mut prj: Project, mut seen: Seen, source: &std::sync::Arc<FolderGraphics>, stop: &dyn Fn() -> bool) -> Result<bool, String> {
    let clock = cache::clock(fs, dir);
    if let Some((taken, _)) = clock {
        restamp(fs, dir, &mut seen, taken);
    }
    let drawings = source.drawings(&prj, &seen.stamps);
    let files = cache::Files { stamps: seen.stamps, sha256: seen.sha256, documents: BTreeSet::new(), drawings };
    // The files were written from this project: its sections are theirs, and so are its
    // open-time indexes.
    let written = sections::encode(&mut prj, cache::CODEC).and_then(|encoded| encoded.map_or(Ok(false), |encoded| cache::write(fs, dir, ctx, FOLDER_LAYOUT, encoded, storage::indexes::build(&prj), files, stop)));
    cache::log(dir, &format!("written after a save: {written:?}"));
    if written != Ok(true) && clock.is_some_and(|(_, made)| made) && !stop() {
        cache::unmake(fs, dir);
    }
    written
}

/// The files of the folder as they are now. A damaged or half-merged file is left out:
/// it counts as another program's and a save keeps it (a project the folder failed to
/// open never writes over the file someone has to resolve).
fn hash_disk(fs: &dyn FileSystem, dir: &Path) -> Seen {
    let mut seen = Seen::default();
    let recorded = integrity::read_hashes(fs, dir);
    let sound = |rel: &str, content: &[u8]| !rel.ends_with(".json") || integrity::check_file(rel, content).is_ok();
    let mut files: Vec<(PathBuf, Stat)> = fs.stat(&dir.join(INDEX_FILE)).map(|stat| (dir.join(INDEX_FILE), stat)).into_iter().collect();
    for top in ["pages", "data", DOCUMENTS, LIBRARY] {
        files.extend(walk_listed(fs, &dir.join(top)));
    }
    for (path, stat) in files {
        let rel = rel_path(dir, &path);
        if rel.starts_with(&format!("{LIBRARY}/")) && !library::is_file(&rel) {
            continue;
        }
        if rel.starts_with(&format!("{DOCUMENTS}/")) {
            seen.name(rel);
        } else if let Ok(content) = fs.read(&path).map_err(|_| ()).and_then(|c| if sound(&rel, &c) { Ok(c) } else { Err(()) }) {
            seen.insert(rel, stamps::stamp(fs, &path, &stat, stamps::hash(&content), None), &content, recorded.as_ref());
        }
    }
    seen
}

/// The files below `models/` by their paths in the folder: they go into every snapshot taken
/// (`storage::snapshots`).
fn models_of(fs: &dyn FileSystem, dir: &Path) -> Files {
    walk(fs, &dir.join(MODELS)).into_iter().filter_map(|path| Some((rel_path(dir, &path), fs.read(&path).ok()?))).filter(|(rel, _)| !volatile(rel)).collect()
}

/// All files below `dir`, without the temporary files of a save.
fn walk(fs: &dyn FileSystem, dir: &Path) -> Vec<PathBuf> {
    walk_listed(fs, dir).into_iter().map(|(path, _)| path).collect()
}

/// [`walk`] with the files as the listings give them.
pub(super) fn walk_listed(fs: &dyn FileSystem, dir: &Path) -> Vec<(PathBuf, Stat)> {
    let mut found = Vec::new();
    for entry in fs.list(dir).unwrap_or_default() {
        if entry.stat.is_dir {
            found.extend(walk_listed(fs, &entry.path));
        } else if entry.path.extension().is_none_or(|e| e != "tmp") {
            found.push((entry.path, entry.stat));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Writes `path` through a temporary file and a rename; a link keeps its place, its target
/// is written.
fn write_atomic(fs: &dyn FileSystem, path: &Path, content: &[u8]) -> Result<(), String> {
    let path = &fsys::written_path(fs, path);
    if let Some(parent) = path.parent() {
        make_dir(fs, parent)?;
    }
    fs.write_atomic(path, content).map_err(|e| cannot_write(path, &e))
}

fn make_dir(fs: &dyn FileSystem, dir: &Path) -> Result<(), String> {
    fs.create_dir_all(dir).map_err(|e| cannot_write(dir, &e))
}

fn cannot_read(path: &Path, e: &std::io::Error) -> String {
    tr_fmt!("Cannot read {}: {}", path.display(), io_error(e))
}

fn cannot_write(path: &Path, e: &std::io::Error) -> String {
    tr_fmt!("Cannot write {}: {}", path.display(), io_error(e))
}

/// Characters a project name must not hold where a file or folder is named after it: the
/// file systems refuse them, and `;` separates the files of a list on the command line
/// (`copy_project --files`).
pub const FORBIDDEN: &str = "\\/:*?\"<>|;";

/// Names the file systems keep for devices (Windows): no project file can be named so.
const RESERVED: [&str; 32] = [
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "COM\u{b9}", "COM\u{b2}", "COM\u{b3}", "LPT0", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT\u{b9}", "LPT\u{b2}", "LPT\u{b3}",
];

/// Whether `stem` (a file name without its extension) is a name the file systems keep
/// for a device.
pub(crate) fn is_reserved(stem: &str) -> bool {
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem))
}

/// A file name made from the project name `name` (a display name may hold any
/// character), the one rule for every file or folder named after a project: the
/// characters [`FORBIDDEN`] and control characters become `_`, no dot or space at the
/// start or the end (a file starting with a dot is hidden), no device name.
pub fn file_stem(name: &str) -> String {
    let stem: String = name.chars().map(|c| if c.is_control() || FORBIDDEN.contains(c) { '_' } else { c }).collect();
    let stem = stem.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let stem = if stem.is_empty() { "project".to_string() } else { stem.to_string() };
    if is_reserved(stem.split('.').next().unwrap_or_default().trim()) {
        format!("_{stem}")
    } else {
        stem
    }
}

/// Seconds since 1970 by the clock of the file system (the day of the daily backup): std
/// has none in the browser.
fn now(fs: &dyn FileSystem) -> u64 {
    fs.now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// IDs made by this process, so that two of one moment and file system differ.
static NEW_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// shortcut: a hash of name, folder, time and random numbers, no UUID; the ID of 2.1 replaces it.
/// The time and a number of its own come from the file system: std has neither a clock nor a
/// process in the browser.
fn new_id(fs: &dyn FileSystem, dir: &Path, name: &str) -> String {
    let nanos = fs.now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let count = NEW_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    storage::sha256(format!("{name}|{}|{nanos}|{}|{count}|{}", dir.display(), fs.nonce(), working_copy::random()).as_bytes())[..32].to_string()
}

/// The folder of a [`ProjectFolderStore`], kept to hand over the write of its open cache later
/// ([`ProjectFolder::refresh_cache`]).
#[derive(Clone, Debug)]
pub struct CacheRefresh(ProjectFolder);

impl CacheRefresh {
    /// The write of the open cache of the folder as its commits left it, made now.
    pub fn write(&self) -> Option<cache::Write> {
        self.0.refresh_cache()
    }
}

/// A project folder as a [`ProjectStore`]: the same trait the memory and split folder
/// stores implement, so the engine and the conformance suite reach a folder like any
/// store. Reads go to the files of the folder.
pub struct ProjectFolderStore {
    folder: ProjectFolder,
    revision: Revision,
    last: Saved,
}

impl ProjectFolderStore {
    /// Opens the folder of a manifest; the project is read with [`ProjectStore::load`].
    pub fn open(manifest: &Path) -> Result<ProjectFolderStore, String> {
        ProjectFolderStore::open_in(&fsys::native(), manifest)
    }

    /// [`ProjectFolderStore::open`] on the file system `fs`.
    pub fn open_in(fs: &Fs, manifest: &Path) -> Result<ProjectFolderStore, String> {
        Ok(ProjectFolderStore { folder: ProjectFolder::open_in(fs, manifest)?, revision: 0, last: Saved::default() })
    }

    /// The folder without the daily backup and the open cache: one nobody opens by hand, which
    /// must not keep the project of before (the autosave of the web editor).
    pub fn without_copies(mut self) -> ProjectFolderStore {
        self.folder.backup = false;
        self.folder.cache = CacheFor::None;
        self
    }

    /// The source of the drawings of the pages this folder keeps on disk ([`FolderGraphics`]).
    pub fn graphics(&self) -> std::sync::Arc<FolderGraphics> {
        self.folder.graphics()
    }

    /// Writes `prj` into the new or empty folder of `manifest` and opens it.
    pub fn create(manifest: &Path, prj: &Project) -> Result<ProjectFolderStore, String> {
        ProjectFolderStore::create_in(&fsys::native(), manifest, prj)
    }

    /// [`ProjectFolderStore::create`] on the file system `fs`.
    pub fn create_in(fs: &Fs, manifest: &Path, prj: &Project) -> Result<ProjectFolderStore, String> {
        Ok(ProjectFolderStore { folder: ProjectFolder::create_at_in(fs, manifest, prj)?, revision: 0, last: Saved::default() })
    }

    /// Saves `prj` as the project of `manifest`: a new folder is created, an existing one
    /// is saved over. Files another program changed are kept and counted in [`Saved::foreign`].
    /// An existing folder gives its library revisions to `writer` (`store::history`); a new
    /// folder starts without history.
    pub fn save_to(manifest: &Path, prj: &Project, writer: Option<&mut Writer>) -> Result<Saved, String> {
        if fsys::Native.is_file(manifest) {
            ProjectFolderStore::open(manifest)?.save_with(prj, writer)
        } else {
            ProjectFolderStore::create(manifest, prj).map(|_| Saved::default())
        }
    }

    /// [`ProjectStore::commit_counted`] that gives the library revisions to `writer`
    /// ([`ProjectFolder::commit_with`]).
    pub fn commit_with(&mut self, changes: &Changeset, writer: Option<&mut Writer>) -> Result<Saved, String> {
        self.commit_folded(changes, None, &fold::Retry::default(), writer).map_err(|stopped| stopped.error)
    }

    /// [`ProjectStore::save_counted`] that gives the library revisions to `writer`
    /// ([`ProjectFolder::save_with`]).
    pub fn save_with(&mut self, prj: &Project, writer: Option<&mut Writer>) -> Result<Saved, String> {
        self.last = Saved::default();
        let result = self.folder.save_with(prj, writer).and_then(|saved| {
            self.last = saved;
            self.finished()
        });
        super::counted(result, self.saved())
    }

    /// The project as [`ProjectStore::load`] reads it, without remembering its files for the
    /// saves of the folder: for tools that only read ([`ProjectFolder::peek`]).
    pub fn peek(&self) -> Result<Loaded, String> {
        self.folder.peek()
    }

    /// The project for a save over the folder that follows at once
    /// ([`ProjectFolder::load_to_save`]).
    pub fn load_to_save(&self) -> Result<Loaded, String> {
        self.folder.load_to_save()
    }

    /// Whether the folder is of the layout this version writes.
    pub fn is_current(&self) -> bool {
        self.folder.is_current()
    }

    /// [`ProjectFolder::changed_since_fold`].
    pub fn changed_since_fold(&self) -> Option<Vec<String>> {
        self.folder.changed_since_fold()
    }

    /// The write of the open cache of the folder as the commits left it
    /// ([`ProjectFolder::refresh_cache`]), for `cache::submit` or to run at once.
    pub fn cache_write(&self) -> Option<cache::Write> {
        self.folder.refresh_cache()
    }

    /// What gives the write of [`ProjectFolderStore::cache_write`] later, without reading the
    /// manifest again: kept by a session for the close.
    pub fn cache_refresh(&self) -> CacheRefresh {
        CacheRefresh(self.folder.clone())
    }

    /// [`ProjectStore::commit_counted`] of a fold of the operation journal: the files and
    /// `journal/seq.json` with the last folded number `seq` as one step
    /// ([`ProjectFolder::commit_folded`]); the library revisions go to `writer`.
    pub fn commit_folded(&mut self, changes: &Changeset, seq: Option<u64>, retry: &fold::Retry, writer: Option<&mut Writer>) -> Result<Saved, fold::Stopped> {
        self.last = Saved::default();
        self.last = self.folder.commit_folded(changes, seq, retry, writer)?;
        self.folder.manifest.layout = self.folder.manifest.layout.max(FOLDER_LAYOUT);
        let result = self.finished();
        super::counted(result, self.last).map_err(fold::Stopped::from)
    }

    /// The search index of the parts of the folder (`.cache/parts-index.json`), brought up
    /// to date with the part files ([`parts_index::open`]); none when the folder cannot hold it.
    pub fn parts_index(&self) -> Option<(PartsIndex, parts_index::Refresh)> {
        parts_index::open(&*self.folder.fs, self.folder.dir())
    }

    /// `set` of `new` with the records of the revisions naming their snapshots, and
    /// the files of the snapshots the folder lacks (`storage::snapshots`).
    fn with_snapshots(&self, new: &Project, mut set: Changeset) -> Result<Changeset, String> {
        let (fs, dir) = (&*self.folder.fs, self.folder.dir());
        set.snapshots = snapshots::fold(new, &mut set.records, &|| models_of(fs, dir), &|name| fs.is_file(&dir.join(name)))?;
        Ok(set)
    }

    /// A save or commit that kept files of another program is refused as the trait says:
    /// the other files are written, the caller reads the project again and saves what is left.
    fn finished(&mut self) -> Result<Revision, String> {
        if self.last.foreign > 0 {
            return Err(tr_fmt!("{} files were changed by another program and kept as they are", self.last.foreign));
        }
        self.revision += 1;
        Ok(self.revision)
    }
}

impl ProjectStore for ProjectFolderStore {
    fn load(&self) -> Result<Loaded, String> {
        self.folder.load()
    }
    fn commit(&mut self, changes: &Changeset) -> Result<Revision, String> {
        self.last = Saved::default();
        self.last = self.folder.commit(changes)?;
        self.folder.manifest.layout = self.folder.manifest.layout.max(FOLDER_LAYOUT);
        self.finished()
    }
    fn save(&mut self, prj: &Project) -> Result<Revision, String> {
        self.last = Saved::default();
        self.last = self.folder.save(prj)?;
        self.finished()
    }
    fn saved(&self) -> Saved {
        self.last
    }
    // The graphics of the pages on disk of this folder stay as their files are (`drawn`).
    fn changes(&self, old: Option<&Project>, new: &Project, upgrade: bool) -> Result<Changeset, String> {
        let source: std::sync::Arc<dyn GraphicsSource> = self.folder.graphics();
        let set = graphics_left_on(&source, || Changeset::between_in(old, new, upgrade, &|path| self.read_file(path).is_ok_and(|file| file.is_some())))?;
        self.with_snapshots(new, set)
    }
    fn touched(&self, old: &Project, new: &Project, set: &ChangeSet) -> Result<Changeset, String> {
        let source: std::sync::Arc<dyn GraphicsSource> = self.folder.graphics();
        let set = graphics_left_on(&source, || Changeset::touched_in(old, new, set, &|path| self.read_file(path).is_ok_and(|file| file.is_some())))?;
        self.with_snapshots(new, set)
    }
    // A folder of an older layout gets the files of this one with the first commit.
    fn pages_stale(&self, base: &Project) -> Result<bool, String> {
        let (index, structures) = (self.read_file(storage::INDEX)?, self.read_file("data/structures.json")?);
        // An index without the version of the library files: a save stopped, or left a record of an older layout.
        let unmarked = index.as_deref().is_some_and(|index| storage::index_library(index).map_or(true, |library| library < library::INDEX_LIBRARY));
        Ok(self.folder.manifest.layout < FOLDER_LAYOUT || unmarked || storage::pages_stale(index.as_deref(), structures.as_deref(), base))
    }
    // shortcut: loads the whole project for one page, until pages are read on demand (roadmap 3.3)
    fn read_page(&self, id: u64) -> Result<Option<Page>, String> {
        Ok(self.load()?.project.pages.into_iter().find(|pg| pg.id == id))
    }
    fn put_file(&mut self, ext: &str, bytes: &[u8]) -> Result<String, String> {
        let (hash, path) = storage::embedded_path(ext, bytes);
        if self.get_file(&hash)?.is_none() {
            let mut set = Changeset::default();
            set.files.insert(path, bytes.to_vec());
            self.commit(&set)?;
        }
        Ok(hash)
    }
    fn get_file(&self, hash: &str) -> Result<Option<Vec<u8>>, String> {
        let prefix = format!("{hash}.");
        let found = walk(&*self.folder.fs, &self.folder.dir().join(DOCUMENTS)).into_iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix)));
        found.map(|p| self.folder.fs.read(&p).map_err(|e| cannot_read(&p, &e))).transpose()
    }
    fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let file = self.folder.dir().join(disk_name(path));
        match self.folder.fs.read(&file) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(cannot_read(&file, &e)),
        }
    }
    // shortcut: `files` counts only `documents/`, until the metadata counts every file
    fn meta(&self) -> Meta {
        Meta { revision: self.revision, layout: storage::LAYOUT, files: walk(&*self.folder.fs, &self.folder.dir().join(DOCUMENTS)).len() }
    }
}

#[cfg(test)]
mod tests;
