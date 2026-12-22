//! The editor's parts database as parts folders (plan 3.10, decision 10; #1071): one part file
//! per part (`openecraft_core::store::parts_folder`), in a folder of a list kept in the
//! settings, one of them active. The desktop keeps them in `parts/` of the app's data folder
//! (`parts/default/` first) and takes any other folder (a git checkout, a share); the browser in
//! folders of its private file system. The first start of this version writes the database an
//! earlier one kept as one value of the store into `default/`, and leaves that value. "Reset"
//! makes a new empty folder the active one and keeps the old. No UI code; the parts are a
//! [`PartsDb`] in memory, `Autosave` reads and writes them. A folder opens from its search index
//! (`parts_index`) and reads a part file only when the part is used (decision 11, #1185).

use crate::autosave::folder::Folder;
use openecraft_core::fsys::{FileSystem, Fs};
use openecraft_core::store::{parts_folder, parts_index};
use openecraft_parts::{Loader, PartsDb};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The key of the list of parts folders in the app's settings.
pub const KEY: &str = "parts_folders";
/// The first folder, which takes the database of an earlier version.
pub const DEFAULT: &str = "default";
/// The parts folders of the browser on its private file system.
pub const PRIVATE_ROOT: &str = "/openecraft/parts";
/// Written into a folder once a database of an earlier version moved there in full: a start
/// that did not keep the list of folders does not move it again over later edits.
const MOVED: &str = ".cache/moved-from-store";

/// The parts folders of the user, as the settings keep them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    /// The paths of the folders.
    pub list: Vec<String>,
    /// The one the parts database is read from and written to.
    pub active: usize,
}

impl Folders {
    /// The path of the active folder.
    pub fn active(&self) -> Option<&str> {
        self.list.get(self.active).map(String::as_str)
    }

    /// Adds `path` to the list (once): its place there.
    pub fn add(&mut self, path: &str) -> usize {
        match self.list.iter().position(|p| p == path) {
            Some(at) => at,
            None => {
                self.list.push(path.to_string());
                self.list.len() - 1
            }
        }
    }

    /// Takes the folder at `at` from the list, not the active one; its files stay.
    pub fn remove(&mut self, at: usize) -> bool {
        if at == self.active || at >= self.list.len() {
            return false;
        }
        self.list.remove(at);
        if at < self.active {
            self.active -= 1;
        }
        true
    }

    /// The name of a folder of the list: its last part.
    pub fn name(path: &str) -> &str {
        path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
    }
}

/// A folder below `root` named after the day `today`, one that `fs` does not have and the list
/// `taken` does not name.
pub fn fresh(fs: &dyn FileSystem, root: &Path, today: &str, taken: &[String]) -> PathBuf {
    (1..)
        .map(|n: u32| if n == 1 { root.join(today) } else { root.join(format!("{today}-{n}")) })
        .find(|path| !fs.exists(path) && !taken.iter().any(|t| Path::new(t) == path))
        .unwrap_or_else(|| root.join(today))
}

/// The parts of the parts folder `dir`, sorted by number: their summaries from the search index
/// of the folder (brought up to date with its files), each part read from its file when it is
/// used. A folder that cannot hold an index is read whole.
pub fn open(fs: &Fs, dir: &Path) -> PartsDb {
    let mut db = match parts_index::open_in(&**fs, dir, &format!("{}/", parts_folder::PARTS)) {
        Some((index, _)) => {
            let mut files: HashMap<String, String> = HashMap::with_capacity(index.files.len());
            let mut summaries = Vec::with_capacity(index.files.len());
            for (rel, entry) in index.files.into_iter().flat_map(|(rel, entries)| entries.into_iter().map(move |entry| (rel.clone(), entry))) {
                if let std::collections::hash_map::Entry::Vacant(slot) = files.entry(entry.number) {
                    summaries.push(entry.summary.part(slot.key()));
                    slot.insert(rel);
                }
            }
            let (fs, dir, licence) = (fs.clone(), dir.to_path_buf(), parts_folder::licence(&**fs, dir));
            let loader: Loader = Arc::new(move |number| files.get(number).and_then(|rel| parts_folder::read_part(&*fs, &dir, rel, number, &licence)));
            PartsDb::on_demand(summaries, loader)
        }
        None => PartsDb::new(parts_folder::read(&**fs, dir)),
    };
    // A variant in a file of its own that takes fields from its base becomes a whole one, which the
    // next save of it puts into the file of the base.
    db.adopt_all();
    db.sort();
    db
}

/// Writes the parts of `db` into the parts folder `dir` and reads them back. Gives the parts
/// as the folder holds them, or why not every part came back as it was: then `db` must stay
/// where it was kept.
pub fn migrate(fs: &Fs, dir: &Path, db: &PartsDb) -> Result<PartsDb, String> {
    fs.create_dir_all(&dir.join(parts_folder::PARTS)).map_err(|e| e.to_string())?;
    let mut wanted = db.clone();
    wanted.adopt_all();
    let parts = wanted.to_vec();
    parts_folder::update(&**fs, dir, &parts, &parts, &[], &|_| String::new())?;
    let back = open(fs, dir);
    wanted.sort();
    if back.len() != wanted.len() {
        return Err(format!("{} of {} parts came back from the folder", back.len(), wanted.len()));
    }
    if let Some((part, _)) = wanted.iter().zip(back.iter()).find(|(a, b)| a != b) {
        return Err(format!("the part '{}' did not come back from the folder as it was", part.number));
    }
    Ok(back)
}

/// Where the parts folders are: the disk of the desktop or the private file system of the browser.
pub trait Disk {
    /// Starts reading the folder `dir`, the one used from now on.
    fn open(&mut self, dir: &Path);
    /// Takes the answers of a worker; called every frame.
    fn pump(&mut self) {}
    /// The files of the folder once it can be read.
    fn fs(&self) -> Option<Fs>;
    /// Whether changes of the folder are kept (false: another tab holds it).
    fn writable(&self) -> bool;
    /// Why the folder cannot be read or written.
    fn failure(&self) -> Option<String>;
    /// Hands what was written to [`Disk::fs`] over; called after each write.
    fn hand_over(&mut self) {}
    /// Writes may run on another thread.
    fn background(&self) -> bool;
}

/// A disk read and written at once: the desktop's.
pub struct Native(pub Fs);

impl Disk for Native {
    fn open(&mut self, _dir: &Path) {}

    fn fs(&self) -> Option<Fs> {
        Some(self.0.clone())
    }

    fn writable(&self) -> bool {
        true
    }

    fn failure(&self) -> Option<String> {
        None
    }

    fn background(&self) -> bool {
        true
    }
}

/// Starts the folder of the private file system at a path; none where the worker cannot start.
pub type MakeFolder = Box<dyn Fn(&Path) -> Option<Folder>>;

/// The private file system of the browser: each folder read into the page by a worker of its
/// own, under its lock ([`Folder`]).
pub struct Private {
    make: MakeFolder,
    folder: Option<Folder>,
    failure: Option<String>,
}

impl Private {
    /// `make` starts the folder at a path; none where the worker cannot start.
    pub fn new(make: MakeFolder) -> Private {
        Private { make, folder: None, failure: None }
    }
}

impl Disk for Private {
    fn open(&mut self, dir: &Path) {
        if let Some(old) = &mut self.folder {
            old.close();
        }
        self.folder = (self.make)(dir);
        self.failure = self.folder.is_none().then(|| "the worker of the private file system did not start".to_string());
    }

    fn pump(&mut self) {
        if let Some(folder) = &mut self.folder {
            folder.pump();
        }
    }

    fn fs(&self) -> Option<Fs> {
        self.folder.as_ref().filter(|f| f.read()).map(Folder::fs)
    }

    fn writable(&self) -> bool {
        self.folder.as_ref().is_some_and(Folder::is_open)
    }

    fn failure(&self) -> Option<String> {
        self.failure.clone().or_else(|| self.folder.as_ref().and_then(Folder::failure))
    }

    fn hand_over(&mut self) {
        if let Some(folder) = &mut self.folder {
            folder.hand_over();
        }
    }

    fn background(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq)]
enum State {
    /// No list of folders yet: the database of the store is awaited to move into `default/`.
    Waiting,
    /// The active folder is being read; `moving`: the database that goes into it first.
    Opening { moving: Option<PartsDb> },
    /// The active folder holds the parts database.
    Open,
    /// The parts database stays in the store, as before this version: the folder failed.
    Off,
}

/// What a write on another thread has to tell: why, and the parts the folder held before it when
/// it failed (the next write starts from them again).
type Told = Arc<Mutex<Option<(String, Option<PartsDb>)>>>;

/// A write of the parts database into its folder, on any thread ([`PartsFolders::writer`]).
pub struct Write {
    fs: Fs,
    dir: PathBuf,
    /// The parts the folder holds as this editor wrote or read them last: only what differs
    /// from them is written, so parts another program added or changed meanwhile stay.
    base: PartsDb,
    told: Told,
}

impl Write {
    /// Writes the edits of `db` since the base into the folder; a failure is also told by
    /// [`PartsFolders::take_trouble`]. A part not read since the base is not read.
    pub fn run(&self, db: &PartsDb) -> Result<(), String> {
        let (changed, removed) = db.changes_since(&self.base);
        // A failure not taken yet keeps its base, which is older: the next write takes the edits of both.
        let tell = |why: String, base: Option<PartsDb>| {
            if let Ok(mut told) = self.told.lock() {
                let older = told.take().and_then(|(_, older)| older);
                *told = Some((why, older.or(base)));
            }
        };
        let bases: HashMap<&str, &str> = self.base.summaries().iter().filter(|p| p.is_variant()).map(|p| (p.number.as_str(), p.variant_of.as_str())).collect();
        let was = |number: &str| bases.get(number).copied().unwrap_or_default().to_string();
        match parts_folder::update(&*self.fs, &self.dir, db.summaries(), &changed, &removed, &was) {
            Ok(synced) => {
                if !synced.skipped.is_empty() {
                    tell(format!("the pictures of these parts are no pictures and were not written: {}", synced.skipped.join(", ")), None);
                }
                Ok(())
            }
            Err(e) => {
                tell(e.clone(), Some(self.base.clone()));
                Err(e)
            }
        }
    }
}

/// The parts folders of the editor and the state of the active one.
pub struct PartsFolders {
    pub folders: Folders,
    /// Where new folders go: `parts/` of the app's data folder, [`PRIVATE_ROOT`] in the browser.
    root: PathBuf,
    disk: Box<dyn Disk>,
    state: State,
    /// The parts as the active folder holds them: read, or handed to the last write.
    saved: Option<PartsDb>,
    /// What a write on another thread has to tell; a failed one gives back the parts before it.
    told: Told,
    trouble: Option<String>,
}

impl PartsFolders {
    /// The folders `folders` of the settings (none: the first start of this version, which
    /// moves the database of the store into `default/` below `root`) on `disk`.
    pub fn new(folders: Option<Folders>, root: PathBuf, mut disk: Box<dyn Disk>) -> PartsFolders {
        let folders = folders.filter(|f| f.active().is_some());
        let state = match folders.as_ref().and_then(Folders::active) {
            Some(dir) => {
                disk.open(Path::new(dir));
                State::Opening { moving: None }
            }
            None => State::Waiting,
        };
        PartsFolders { folders: folders.unwrap_or_default(), root, disk, state, saved: None, told: Arc::default(), trouble: None }
    }

    /// The folders of the app: on the desktop below `parts/` of its data folder, in the browser
    /// on the private file system.
    pub fn start(ctx: &egui::Context, folders: Option<Folders>) -> PartsFolders {
        // The tests of the editor get a disk in memory, never the user's parts.
        if cfg!(any(test, feature = "test-support")) {
            return PartsFolders::new(folders, PathBuf::from("/parts"), Box::new(Native(openecraft_core::fsys::MemoryFs::shared())));
        }
        match openecraft_ui::io::data_folder("parts") {
            Some(root) => PartsFolders::new(folders, PathBuf::from(root), Box::new(Native(openecraft_core::fsys::native()))),
            None => {
                let ctx = ctx.clone();
                let disk = Private::new(Box::new(move |dir| Folder::start_in(&ctx, dir)));
                PartsFolders::new(folders, PathBuf::from(PRIVATE_ROOT), Box::new(disk))
            }
        }
    }

    /// The database of an earlier version arrived (`db`: the store's, or the start-up one
    /// without it): it moves into `default/` unless the list of folders is known.
    pub fn arrived(&mut self, db: PartsDb) {
        if self.state == State::Waiting {
            let dir = self.root.join(DEFAULT);
            self.disk.open(&dir);
            self.folders = Folders { list: vec![dir.display().to_string()], active: 0 };
            self.state = State::Opening { moving: Some(db) };
        }
    }

    /// The list of folders is not known yet: the database of the store is awaited.
    pub fn waiting(&self) -> bool {
        self.state == State::Waiting
    }

    /// The parts database is not known yet: nothing is written.
    pub fn pending(&self) -> bool {
        matches!(self.state, State::Waiting | State::Opening { .. })
    }

    /// The parts database is kept in the active folder (not in the store).
    pub fn in_folder(&self) -> bool {
        self.state == State::Open
    }

    /// The parts database is kept in the store, as before (the folder failed).
    pub fn off(&self) -> bool {
        self.state == State::Off
    }

    /// The list of folders to keep in the settings; none while the store keeps the database.
    pub fn kept(&self) -> Option<&Folders> {
        (!matches!(self.state, State::Waiting | State::Off)).then_some(&self.folders)
    }

    /// What went wrong, once.
    pub fn take_trouble(&mut self) -> Option<String> {
        self.take_told();
        self.trouble.take()
    }

    /// Takes what the last write told: a failed one leaves the parts before it as those the folder
    /// holds, so that the next write takes its edits again.
    fn take_told(&mut self) {
        if let Some((why, base)) = self.told.lock().ok().and_then(|mut t| t.take()) {
            if let Some(base) = base {
                self.saved = Some(base);
            }
            self.trouble.get_or_insert(why);
        }
    }

    fn active_dir(&self) -> Option<PathBuf> {
        self.folders.active().map(PathBuf::from)
    }

    /// Takes the answers of the disk: the parts of the active folder once it is read.
    pub fn poll(&mut self) -> Option<PartsDb> {
        self.disk.pump();
        let State::Opening { moving } = self.state.clone() else { return None };
        if let Some(why) = self.disk.failure() {
            self.trouble = Some(why);
            self.state = State::Off;
            return None;
        }
        let (fs, dir) = (self.disk.fs()?, self.active_dir()?);
        let db = match moving {
            // A start that did not keep the list after the database moved finds it moved.
            Some(_) if fs.exists(&dir.join(MOVED)) => open(&fs, &dir),
            Some(_) if !self.disk.writable() => {
                self.trouble = Some("another tab holds the parts folder".into());
                self.state = State::Off;
                return None;
            }
            Some(db) => match migrate(&fs, &dir, &db) {
                Ok(back) => {
                    let marked = fs.create_dir_all(&dir.join(".cache")).and_then(|()| fs.write(&dir.join(MOVED), b"1"));
                    if let Err(e) = marked {
                        log::warn!("The parts folder is not marked as moved: {e}");
                    }
                    self.disk.hand_over();
                    back
                }
                Err(why) => {
                    self.trouble = Some(why);
                    self.state = State::Off;
                    return None;
                }
            },
            None => open(&fs, &dir),
        };
        // The index the opening wrote goes to the disk (the browser's private file system).
        if self.disk.writable() {
            self.disk.hand_over();
        }
        if !self.disk.writable() {
            self.trouble = Some("another tab holds the parts folder: changes of the parts in this tab are not kept".into());
        }
        self.saved = Some(db.clone());
        self.state = State::Open;
        Some(db)
    }

    /// The write of `db` into the active folder, if it changed since it was read or written
    /// last; called by every save. The caller runs it, then [`PartsFolders::written`].
    pub fn writer(&mut self, db: &PartsDb) -> Option<Write> {
        // A write that failed since gives back the parts before it.
        self.take_told();
        if self.state != State::Open || !self.disk.writable() || self.saved.as_ref() == Some(db) {
            return None;
        }
        let base = self.saved.replace(db.clone()).unwrap_or(PartsDb::new(Vec::new()));
        Some(Write { fs: self.disk.fs()?, dir: self.active_dir()?, base, told: self.told.clone() })
    }

    /// The write handed out last ran: what it wrote goes to the disk.
    pub fn written(&mut self) {
        self.disk.hand_over();
    }

    /// Writes may run on another thread.
    pub fn background(&self) -> bool {
        self.disk.background()
    }

    /// Writes `db` into the active folder now.
    fn keep(&mut self, db: &PartsDb) -> Result<(), String> {
        if self.state != State::Open || !self.disk.writable() {
            return Err(self.disk.failure().unwrap_or_else(|| "the parts folder is not open".into()));
        }
        if let Some(write) = self.writer(db) {
            let written = write.run(db);
            self.written();
            if let Err(e) = written {
                self.take_told();
                self.trouble = None;
                return Err(e);
            }
        }
        Ok(())
    }

    /// Makes the folder at `at` of the list the active one: `db`, the parts of the one before,
    /// is written there first. The parts of the new one come from [`PartsFolders::poll`].
    pub fn switch(&mut self, at: usize, db: &PartsDb) -> Result<(), String> {
        if at >= self.folders.list.len() || at == self.folders.active {
            return Ok(());
        }
        self.keep(db)?;
        self.folders.active = at;
        self.open_active(None);
        Ok(())
    }

    /// Makes a new empty folder the active one, named after the day `today`; the one before
    /// keeps `db` and stays in the list.
    pub fn reset(&mut self, db: &PartsDb, today: &str) -> Result<PathBuf, String> {
        self.keep(db)?;
        let fs = self.disk.fs().ok_or("the parts folder is not open")?;
        let dir = fresh(&*fs, &self.root, today, &self.folders.list);
        self.folders.active = self.folders.add(&dir.display().to_string());
        self.open_active(None);
        Ok(dir)
    }

    /// Adds the folder `path` to the list; it becomes active by [`PartsFolders::switch`].
    pub fn add(&mut self, path: &str) -> usize {
        self.folders.add(path)
    }

    fn open_active(&mut self, moving: Option<PartsDb>) {
        if let Some(dir) = self.active_dir() {
            self.disk.open(&dir);
        }
        self.saved = None;
        self.state = State::Opening { moving };
    }
}

#[cfg(test)]
mod tests;
