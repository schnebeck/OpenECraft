//! The writer of the operation journal (roadmap 3.26 PR 1): every transaction is a line
//! ([`crate::engine::journal::Line`]) appended to a segment in `journal/` of the project
//! folder, `<client>-<YYYY-MM-DD>-<session>.jsonl` (a later segment of the same session and
//! day `…-<session>-<n>.jsonl`). A thread fed through a channel appends the lines, so the
//! caller never waits for the disk: lines that arrive within a few milliseconds are handed
//! to the operating system together, and flushed to the disk at least once a second
//! ([`Timing`]). The sequence number is the writer's own: it goes on after the highest one
//! in `journal/` and the folded number of `journal/seq.json` ([`write_seq`]), and a
//! replacement of the project starts a new segment ([`Journal::new_segment`]) with the
//! counter going on. The order of the lines is that of their numbers, never that of the
//! segments' names or times. A writer never continues a segment it did not start: one that
//! exists already is skipped for the next part.
//!
//! Lines that cannot be written (a full disk, a lost share) stay in memory, in order, and
//! are tried again; until they are written and flushed to the disk the journal reports an
//! error ([`Journal::is_read_only`]). Appended lines stay in memory too until their segment
//! is flushed. An append or a flush that failed may have written some of the lines whole
//! (or none, with the folder gone): the lines go on in the next part, where those are
//! written again, so a number can occur twice in one session, and [`segments`] keeps its
//! first line. A file held for a moment by another program (a virus scanner, a sync client)
//! is tried again a few times before the error is reported, in the same part.
//! [`Journal::inline`] writes on the caller's thread, for platforms without threads. The
//! clock and the random number of a session come from `uuid::now_ms` and `uuid::random`,
//! which a platform without them in std (the browser) installs once with `uuid::set_source`.
//!
//! Limit: one writer per folder is assumed. Two programs that open one folder at once (the
//! editor and the command line, two editors) each count from the same number; [`segments`]
//! keeps the lines of both and lists the numbers of more than one session
//! ([`Segments::shared`]). Local clients that join the first program are plan 3.26 PR 5.
//! A session of [`Journal::open`] holds the lock of the operating system on its file
//! `<client>-<session>.live` in `journal/` while it runs ([`is_live`]): a replay by another
//! program leaves its lines to it.
//!
//! The session of a project folder feeds it (`openecraft-session`) and folds it into the
//! files ([`crate::store::fold`]): the fold writes the last folded number into [`SEQ_FILE`]
//! with the files and then drops the folded segments of its session ([`drop_folded`]).
//! Opening the folder replays the lines after the folded number ([`crate::store::replay`]).
//! The lines of a segment that goes are kept in the history first ([`crate::store::journal_history`]).

use crate::engine::journal::{self as lines, Line, LineError};
use crate::engine::Txn;
use crate::fsys::{self, FileSystem, Fs};
use crate::uuid;
use openecraft_i18n::{io_error, tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The folder of the journal in a project folder.
pub const DIR: &str = "journal";
/// The extension of a segment.
pub const SEGMENT_EXT: &str = "jsonl";
/// The last folded sequence number, in the folder of the journal. A file of its own: the
/// integrity record `journal/folded.json` is rewritten by builds that know no number.
pub const SEQ_FILE: &str = "seq.json";
/// The extension of the file a running session holds locked ([`live_name`]).
pub const LIVE_EXT: &str = "live";

/// Where the segments go.
pub trait Sink: Send + 'static {
    /// Adds `bytes`, whole lines, to the end of `segment`. The first append of a sink to a
    /// segment makes it and fails with `AlreadyExists` when it exists: a writer never
    /// continues a segment it did not start (it goes on in the next part).
    fn append(&mut self, segment: &str, bytes: &[u8]) -> io::Result<()>;
    /// Hands what was appended to `segment` to the disk.
    fn sync(&mut self, segment: &str) -> io::Result<()>;
    /// The file system whose [`FileSystem::durable`] tells when a flush of the sink is on the
    /// disk (the browser's mirror); none: on the disk once [`Sink::sync`] returned.
    fn durability(&self) -> Option<Fs> {
        None
    }
}

/// The folder `journal/` of a project folder, through the file system layer.
pub struct FolderSink {
    fs: Fs,
    project: PathBuf,
    dir: PathBuf,
    /// The folder was made (or found); forgotten after a failure, since it may be gone (`git clean`).
    made: bool,
    /// The folder was made since its entry in the project folder was last flushed.
    dir_fresh: bool,
    /// The segments this sink made, since the folder was made.
    known: HashSet<String>,
    /// Segments made whose entry in the folder is not flushed yet.
    fresh: BTreeSet<String>,
}

impl FolderSink {
    /// The journal of the project folder `project_dir` (the folder of `Name.oecproj`).
    pub fn new(fs: Fs, project_dir: &Path) -> FolderSink {
        FolderSink { fs, project: project_dir.to_path_buf(), dir: project_dir.join(DIR), made: false, dir_fresh: false, known: HashSet::new(), fresh: BTreeSet::new() }
    }

    /// Makes the folder of the journal in the project folder, never the project folder: one
    /// moved or removed meanwhile is not made again at its old place.
    fn make_dir(&mut self) -> io::Result<()> {
        if !self.made {
            if !self.fs.stat(&self.project)?.is_dir {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, self.project.display().to_string()));
            }
            self.fs.create_dir_all(&self.dir).map_err(|e| match e.kind() {
                // `journal` is a file: not a segment that exists.
                io::ErrorKind::AlreadyExists => io::Error::new(io::ErrorKind::NotADirectory, format!("{DIR}: {e}")),
                _ => e,
            })?;
            // Made again: what this sink made may be gone with it.
            (self.made, self.dir_fresh) = (true, true);
            self.known.clear();
        }
        Ok(())
    }

    fn try_append(&mut self, segment: &str, bytes: &[u8]) -> io::Result<()> {
        self.make_dir()?;
        let path = self.dir.join(segment);
        if self.known.contains(segment) {
            return self.fs.append(&path, bytes);
        }
        self.fs.create_new(&path, bytes)?;
        self.known.insert(segment.to_string());
        self.fresh.insert(segment.to_string());
        Ok(())
    }
}

impl Sink for FolderSink {
    fn append(&mut self, segment: &str, bytes: &[u8]) -> io::Result<()> {
        let mut done = self.try_append(segment, bytes);
        if done.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            // The folder is gone: made again.
            self.made = false;
            done = self.try_append(segment, bytes);
        }
        if done.as_ref().is_err_and(|e| e.kind() != io::ErrorKind::AlreadyExists) {
            self.made = false;
        }
        done
    }

    /// Flushes the segment and, for a segment this sink made, the folder that names it (and
    /// the project folder when the journal folder was made); a folder as far as the file
    /// system can ([`fsys::flush_unsupported`]).
    fn sync(&mut self, segment: &str) -> io::Result<()> {
        self.fs.flush(&self.dir.join(segment))?;
        let folder = |done: io::Result<()>| done.or_else(|e| if fsys::flush_unsupported(&e) { Ok(()) } else { Err(e) });
        if self.fresh.contains(segment) {
            folder(self.fs.flush(&self.dir))?;
            if self.dir_fresh {
                folder(self.fs.flush(&self.project))?;
                self.dir_fresh = false;
            }
            self.fresh.remove(segment);
        }
        Ok(())
    }

    fn durability(&self) -> Option<Fs> {
        Some(Arc::clone(&self.fs))
    }
}

/// The times of the writer thread; a longer time than [`Timing::LONGEST`] counts as that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// Lines that arrive within this time after a first one are appended with it.
    pub batch: Duration,
    /// Appended lines reach the disk at most this long after they were appended.
    pub sync: Duration,
    /// Lines that could not be written are tried again after this time.
    pub retry: Duration,
}

impl Timing {
    /// The longest time of a [`Timing`], a year: "never" without an overflow of the clock.
    pub const LONGEST: Duration = Duration::from_secs(365 * 86_400);

    fn bounded(self) -> Timing {
        Timing { batch: self.batch.min(Timing::LONGEST), sync: self.sync.min(Timing::LONGEST), retry: self.retry.min(Timing::LONGEST) }
    }
}

impl Default for Timing {
    fn default() -> Timing {
        Timing { batch: Duration::from_millis(2), sync: Duration::from_secs(1), retry: Duration::from_secs(1) }
    }
}

/// Why lines could not be written: the segment and the error of the system, or none
/// when the writer thread stopped. Also why [`Journal::record`] refused a line.
#[derive(Clone, Debug)]
pub struct WriteError {
    pub segment: String,
    pub error: Option<Arc<io::Error>>,
}

impl WriteError {
    fn of(segment: String, error: io::Error) -> WriteError {
        WriteError { segment, error: Some(Arc::new(error)) }
    }

    /// The message for the user, in the language of the moment.
    pub fn message(&self) -> String {
        match &self.error {
            Some(e) => tr_fmt!("The operation journal cannot be written ({}): {}", self.segment, io_error(e)),
            None => tr("The operation journal stopped: its lines are not written").to_string(),
        }
    }
}

/// What the writer has done so far.
#[derive(Clone, Debug, Default)]
pub struct Status {
    /// The last error while lines wait to be written or flushed to the disk; none once all
    /// are written and flushed. The stop of the writer thread (an error without a system
    /// error) stays for the rest of the journal's life.
    pub error: Option<WriteError>,
    /// Lines handed to the writer and not yet appended.
    pub unwritten: usize,
    /// The highest sequence number appended (handed to the operating system).
    pub written: u64,
    /// The highest sequence number flushed to the disk.
    pub synced: u64,
    /// The highest sequence number on the disk for sure: [`Status::synced`] where a flush waits
    /// for the disk; on the browser's mirror once its worker confirmed the barrier of the flush
    /// ([`FileSystem::durable`]).
    pub durable: u64,
    /// The lines flushed to a file system that confirms later ([`Sink::durability`]): the
    /// highest sequence number of each flush and the mark of its barrier, oldest first.
    barriers: VecDeque<(u64, u64)>,
    /// The barrier of a flush that never reaches the disk: an error for good.
    lost: Option<WriteError>,
}

/// One segment of `journal/` ([`lines::lines`]): its lines, the first line before its end
/// that cannot be read, and the highest number of its lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub name: String,
    pub lines: Vec<Line>,
    pub error: Option<LineError>,
    pub max_seq: u64,
}

/// The segments of a journal, and those that could not be read.
#[derive(Debug, Default)]
pub struct Segments {
    /// In the order of their names' parts, client and part as numbers ([`segment_key`]).
    pub segments: Vec<Segment>,
    /// Segments that could not be read (a file held by another program, a link that leads nowhere), by name.
    pub unreadable: Vec<(String, io::Error)>,
    /// Numbers that lines of more than one session have (two programs wrote the folder at
    /// once), with the segments that hold them; all their lines are kept.
    pub shared: Vec<(u64, Vec<String>)>,
}

/// The segments of the journal of the project folder `project_dir`; none without a journal.
/// A line whose number an earlier line of the same client and session has (an append that
/// failed after writing it whole, then written again in the next part) is left out; lines
/// of different sessions are all kept and their numbers listed in [`Segments::shared`]. A
/// segment that cannot be read is listed apart; an error only when the folder cannot be listed.
pub fn segments(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<Segments> {
    let mut out = Segments::default();
    for (name, bytes) in segment_files(fs, project_dir)? {
        match bytes {
            Ok(bytes) => {
                let read = lines::lines(&bytes);
                out.segments.push(Segment { name, lines: read.lines, error: read.error, max_seq: read.max_seq });
            }
            Err(e) => out.unreadable.push((name, e)),
        }
    }
    out.segments.sort_by_cached_key(|s| segment_key(&s.name));
    let mut seen = HashSet::new();
    let mut holders: BTreeMap<u64, BTreeMap<(String, String), String>> = BTreeMap::new();
    for segment in &mut out.segments {
        segment.lines.retain(|l| seen.insert((l.client.clone(), l.session.clone(), l.seq)));
        for l in &segment.lines {
            holders.entry(l.seq).or_default().entry((l.client.clone(), l.session.clone())).or_insert_with(|| segment.name.clone());
        }
    }
    out.shared = holders.into_iter().filter(|(_, h)| h.len() > 1).map(|(seq, h)| (seq, h.into_values().collect())).collect();
    Ok(out)
}

/// The segment files of the journal by name, each with its bytes or the error of reading it.
fn segment_files(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<Vec<(String, io::Result<Vec<u8>>)>> {
    let entries = match fs.list(&project_dir.join(DIR)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let segments = entries.into_iter().filter(|e| !e.stat.is_dir && Path::new(&e.name).extension().is_some_and(|x| x == SEGMENT_EXT));
    Ok(segments.map(|e| (e.name, fs.read(&e.path))).collect())
}

/// The order of segment names: client, day, session and part, client and part as numbers;
/// a name of another form after them, by name.
pub fn segment_key(name: &str) -> (bool, u16, String, String, u32, String) {
    let parsed = || {
        let stem = name.strip_suffix(&format!(".{SEGMENT_EXT}"))?;
        let (client, rest) = stem.split_once('-')?;
        let (date, rest) = (rest.get(..10)?, rest.get(10..)?.strip_prefix('-')?);
        let (session, part) = match rest.split_once('-') {
            Some((session, part)) => (session, part.parse().ok()?),
            None => (rest, 0),
        };
        Some((false, client.parse().ok()?, date.to_string(), session.to_string(), part, String::new()))
    };
    parsed().unwrap_or_else(|| (true, 0, String::new(), String::new(), 0, name.to_string()))
}

/// The content of [`SEQ_FILE`].
#[derive(Serialize, Deserialize)]
struct FoldedSeq {
    seq: u64,
}

/// Records `seq` as the last folded sequence number of the journal of `project_dir`. A fold
/// writes [`seq_json`] in the step of its files instead ([`crate::store::fold`]).
pub fn write_seq(fs: &dyn FileSystem, project_dir: &Path, seq: u64) -> io::Result<()> {
    let dir = project_dir.join(DIR);
    fs.create_dir_all(&dir)?;
    fs.write_atomic(&dir.join(SEQ_FILE), &seq_json(seq))
}

/// The content of [`SEQ_FILE`] for the last folded sequence number `seq`.
pub fn seq_json(seq: u64) -> Vec<u8> {
    (serde_json::to_string(&FoldedSeq { seq }).expect("a number is JSON") + "\n").into_bytes()
}

/// Removes the segments of `session` of `client` whose lines are all folded (their numbers
/// are `seq` or lower), once the fold that holds them is on the disk with its number
/// ([`SEQ_FILE`]); their lines go to the history first ([`super::journal_history::keep`]). The
/// segments of other sessions stay. Returns how many went; a segment that cannot be read or
/// removed stays, and all stay when the history cannot be written.
pub fn drop_folded(fs: &dyn FileSystem, project_dir: &Path, client: u16, session: &str, seq: u64) -> usize {
    let Ok(files) = segment_files(fs, project_dir) else { return 0 };
    let ours = |name: &str| {
        let (other, number, _, named, _, _) = segment_key(name);
        !other && number == client && named == session
    };
    let folded: Vec<(String, Vec<u8>)> = files.into_iter().filter(|(name, _)| ours(name)).filter_map(|(name, bytes)| Some((name, bytes.ok()?))).filter(|(_, b)| lines::max_seq(b) <= seq).collect();
    remove_kept(fs, project_dir, &folded)
}

/// Keeps the lines of the folded segments `folded` (name and bytes) in the history, then
/// removes them; none goes when the history cannot be written. Returns how many went.
pub(crate) fn remove_kept(fs: &dyn FileSystem, project_dir: &Path, folded: &[(String, Vec<u8>)]) -> usize {
    let kept: Vec<Line> = folded.iter().flat_map(|(_, bytes)| lines::lines(bytes).lines).collect();
    if super::journal_history::keep(fs, project_dir, &kept).is_err() {
        return 0;
    }
    folded.iter().filter(|(name, _)| fs.remove_file(&project_dir.join(DIR).join(name)).is_ok()).count()
}

/// Removes the segments `goes` takes by name whose lines are all above `after`: the user
/// discarded them, so they are not replayed. A segment with an earlier line or one that
/// cannot be read in full stays. Returns the names of those that went.
pub fn discard(fs: &dyn FileSystem, project_dir: &Path, after: u64, goes: impl Fn(&str) -> bool) -> Vec<String> {
    let Ok(files) = segment_files(fs, project_dir) else { return Vec::new() };
    let above = |bytes: &[u8]| {
        let read = lines::lines(bytes);
        read.error.is_none() && read.lines.iter().all(|l| l.seq > after)
    };
    let discarded = files.into_iter().filter(|(name, bytes)| goes(name) && bytes.as_ref().is_ok_and(|b| above(b)));
    discarded.map(|(name, _)| name).filter(|name| fs.remove_file(&project_dir.join(DIR).join(name)).is_ok()).collect()
}

/// The highest sequence number of the journal of `project_dir`: of its segments (every line
/// but a torn last one, lines that cannot be read in full included; the ops are not read)
/// and of [`SEQ_FILE`]; 0 without either. An error when a segment, the folder or the number
/// file cannot be read or the number file does not parse: the number is not known then, and
/// a writer must not start (it would give numbers twice); also when it is `u64::MAX`.
pub fn last_seq(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<u64> {
    let mut max = folded_seq(fs, project_dir)?;
    for (name, bytes) in segment_files(fs, project_dir)? {
        let bytes = bytes.map_err(|e| io::Error::new(e.kind(), format!("{name}: {e}")))?;
        max = max.max(lines::max_seq(&bytes));
    }
    if max == u64::MAX {
        // No number to go on with: a writer would give numbers twice.
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{DIR}: sequence number {max}")));
    }
    Ok(max)
}

/// The last folded sequence number of the journal of `project_dir` ([`SEQ_FILE`]); 0 without
/// one. An error when the file cannot be read or does not parse.
pub fn folded_seq(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<u64> {
    let path = project_dir.join(DIR).join(SEQ_FILE);
    Ok(match fs.read(&path) {
        Ok(bytes) => serde_json::from_slice::<FoldedSeq>(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{SEQ_FILE}: {e}")))?.seq,
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
        Err(e) => return Err(io::Error::new(e.kind(), format!("{SEQ_FILE}: {e}"))),
    })
}

/// A new name of an editing session: 8 hexadecimal digits of `random`.
pub fn new_session(random: u64) -> String {
    format!("{:08x}", random as u32)
}

/// The name of segment `part` of `session` of `client` on `date`.
pub fn segment_name(client: u16, date: &str, session: &str, part: u32) -> String {
    match part {
        0 => format!("{client}-{date}-{session}.{SEGMENT_EXT}"),
        n => format!("{client}-{date}-{session}-{n}.{SEGMENT_EXT}"),
    }
}

/// A line waiting to be appended.
struct Queued {
    seq: u64,
    /// The day of its segment, which names it with the part.
    date: String,
    part: u32,
    json: String,
}

/// The writing itself, without a thread or a clock.
struct Writer {
    sink: Box<dyn Sink>,
    client: u16,
    session: String,
    /// The part of the segments now written; a replacement and a failed append start the next.
    part: u32,
    /// The day of the segment now written: the day of its first line, later when a line has a
    /// later day, never earlier (a clock set back keeps it).
    day: String,
    /// Lines not yet appended, oldest first.
    queue: VecDeque<Queued>,
    /// Segments this writer appended to: a failed append to one of them may have left a part of a line.
    started: HashSet<String>,
    /// Segments appended to since their last flush, with the lines appended to them.
    unsynced: BTreeMap<String, Vec<Queued>>,
    /// The highest sequence number appended.
    appended: u64,
    /// The errors of the last append and the last flush that failed, until one succeeds.
    write_error: Option<WriteError>,
    sync_error: Option<WriteError>,
    /// Appends that failed in a row on a file held by another program ([`held`]).
    held: u32,
    status: Arc<Mutex<Status>>,
}

/// The appends to a held file before its error is reported, and the time between them.
const HELD_TRIES: u32 = 3;
const HELD_RETRY: Duration = Duration::from_millis(50);
/// The segments one write skips at most because they exist (a safety net).
const MAX_SKIPS: u32 = 100;

/// An error of a file another program holds for a moment (a virus scanner, a sync client):
/// the file was not opened, so nothing was written. Windows: a sharing or lock violation.
pub(crate) fn held(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy) || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}

impl Writer {
    fn push(&mut self, seq: u64, date: &str, json: String) {
        if date > self.day.as_str() {
            self.day = date.to_string();
        }
        self.queue.push_back(Queued { seq, date: self.day.clone(), part: self.part, json });
    }

    fn new_segment(&mut self) {
        self.part += 1;
    }

    /// Moves the waiting lines to parts not yet written, the first after the part now
    /// written, and the lines to come with them, so that the boundaries between parts
    /// (replacements) stay.
    fn shift(&mut self) {
        let by = self.part + 1 - self.queue.front().map_or(self.part, |q| q.part);
        self.queue.iter_mut().for_each(|q| q.part += by);
        self.part += by;
    }

    /// The error of a held file is not reported yet: it is tried again soon.
    fn quiet(&self) -> bool {
        (1..=HELD_TRIES).contains(&self.held)
    }

    /// Appends the waiting lines in order, the lines of one segment at once. Stops at the
    /// first failure; the lines stay. A failed append to a segment this writer appended to
    /// may have left a part of a line there (a torn last line): the lines go on in the next
    /// part, unless the file was held ([`held`]: nothing written). A segment that exists
    /// though this writer did not start it is skipped the same way. Returns whether all
    /// were written.
    fn write(&mut self) -> bool {
        let mut skips = 0;
        while let Some(first) = self.queue.front() {
            let (date, part) = (first.date.clone(), first.part);
            let segment = segment_name(self.client, &date, &self.session, part);
            let run = self.queue.iter().take_while(|q| q.part == part && q.date == date).count();
            let bytes: String = self.queue.iter().take(run).map(|q| q.json.as_str()).collect();
            match self.sink.append(&segment, bytes.as_bytes()) {
                Ok(()) => {
                    let lines: Vec<Queued> = self.queue.drain(..run).collect();
                    self.appended = self.appended.max(lines.last().map_or(0, |q| q.seq));
                    self.unsynced.entry(segment.clone()).or_default().extend(lines);
                    self.started.insert(segment);
                    self.held = 0;
                    let written = self.appended;
                    self.report(|s| {
                        s.unwritten = s.unwritten.saturating_sub(run);
                        s.written = written;
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && !self.started.contains(&segment) && skips < MAX_SKIPS => {
                    skips += 1;
                    self.shift();
                }
                Err(e) => {
                    let held = held(&e);
                    if self.started.contains(&segment) && !held {
                        self.shift();
                    }
                    self.held = if held { self.held + 1 } else { 0 };
                    self.write_error = Some(WriteError::of(segment, e));
                    if !self.quiet() {
                        self.publish();
                    }
                    return false;
                }
            }
        }
        self.write_error = None;
        self.publish();
        true
    }

    /// Flushes the segments appended to since their last flush. When one fails, their
    /// lines may not be on the disk (the folder removed, an `EIO` whose pages the system
    /// dropped): they wait to be written again, in the next parts.
    fn sync(&mut self) -> bool {
        let segments: Vec<String> = self.unsynced.keys().cloned().collect();
        for segment in segments {
            if let Err(e) = self.sink.sync(&segment) {
                let mut lines: Vec<Queued> = std::mem::take(&mut self.unsynced).into_values().flatten().collect();
                lines.sort_by_key(|q| q.seq);
                let n = lines.len();
                lines.into_iter().rev().for_each(|q| self.queue.push_front(q));
                self.shift();
                self.report(|s| s.unwritten += n);
                self.sync_error = Some(WriteError::of(segment, e));
                self.publish();
                return false;
            }
            self.unsynced.remove(&segment);
        }
        self.sync_error = None;
        // Lines that wait to be written again after a failed flush have numbers appended before.
        let synced = self.queue.iter().map(|q| q.seq - 1).min().map_or(self.appended, |s| s.min(self.appended));
        // On a file system that confirms later the lines are durable once its barrier is.
        let mark = self.sink.durability().map(|fs| fs.barrier());
        self.report(|s| {
            s.synced = synced;
            match mark {
                Some(mark) if mark > 0 => s.barriers.push_back((synced, mark)),
                _ if s.barriers.is_empty() => s.durable = s.durable.max(synced),
                _ => s.barriers.push_back((synced, 0)),
            }
        });
        self.publish();
        true
    }

    /// Writes and flushes, once more after a flush that failed (the lines in the next part),
    /// and reports the error at once: on the caller's thread, and for a flush asked for.
    fn settle(&mut self) {
        if self.write() && !self.sync() && self.write() {
            self.sync();
        }
        self.publish();
    }

    /// Puts the error of the writer into the status: an append that failed, else a flush.
    fn publish(&self) {
        let error = self.write_error.clone().or_else(|| self.sync_error.clone());
        self.report(|s| s.error = error);
    }

    fn report(&self, f: impl FnOnce(&mut Status)) {
        if let Ok(mut status) = self.status.lock() {
            f(&mut status);
        }
    }
}

enum Msg {
    Line { seq: u64, date: String, json: String },
    NewSegment,
    /// Write and flush now, then answer.
    Flush(Sender<()>),
    Retry,
    Stop,
}

enum Mode {
    Thread { tx: Sender<Msg>, handle: Option<JoinHandle<()>> },
    Inline(Box<Writer>),
}

/// The journal of one editing session: hands every transaction to the writer.
pub struct Journal {
    client: u16,
    session: String,
    /// Who the next lines name as their author ([`Journal::set_author`]); none when empty.
    author: String,
    /// The sequence number of the last line handed to the writer.
    seq: u64,
    /// The time of a transaction that carries none, in milliseconds since 1970.
    clock: Box<dyn Fn() -> u64 + Send>,
    status: Arc<Mutex<Status>>,
    /// Where a flush is on the disk only once confirmed ([`Sink::durability`]).
    durability: Option<Fs>,
    mode: Mode,
    /// The lock that tells other programs the session runs ([`is_live`]); none for a journal not of a folder.
    live: Option<Live>,
}

/// The lock of the operating system on the file [`live_name`] of a running session, held
/// while its journal is open; the file goes with the journal.
struct Live {
    fs: Fs,
    path: PathBuf,
    guard: Option<Box<dyn Send>>,
}

impl Live {
    /// Taken in the folder of the journal of `project_dir` (made, never the project folder);
    /// none when it cannot be.
    fn take(fs: &Fs, project_dir: &Path, client: u16, session: &str) -> Option<Live> {
        if !fs.stat(project_dir).is_ok_and(|s| s.is_dir) {
            return None;
        }
        let dir = project_dir.join(DIR);
        fs.create_dir_all(&dir).ok()?;
        let path = dir.join(live_name(client, session));
        let guard = fs.hold(&path).ok()?;
        Some(Live { fs: fs.clone(), path, guard: Some(guard) })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        drop(self.guard.take());
        _ = self.fs.remove_file(&self.path);
    }
}

/// The file a running session of `client` holds locked ([`FileSystem::hold`]), in the folder of the journal.
pub fn live_name(client: u16, session: &str) -> String {
    format!("{client}-{session}.{LIVE_EXT}")
}

/// Whether the segment `name` of the journal of `project_dir` belongs to a session that runs
/// now: its program holds the lock of [`live_name`]. Its lines are that program's to fold;
/// the segment of a program that ended or was killed is not live.
pub fn is_live(fs: &dyn FileSystem, project_dir: &Path, name: &str) -> bool {
    let (other, client, _, session, _, _) = segment_key(name);
    !other && fs.is_held(&project_dir.join(DIR).join(live_name(client, &session)))
}

/// The lowest number above the folded one of the lines of the sessions that run now
/// ([`is_live`]) but `own` (client and session): a fold records no number at or above it,
/// or that line would count as folded before its program folded it. None without one.
pub fn live_floor(fs: &dyn FileSystem, project_dir: &Path, own: Option<(u16, &str)>) -> Option<u64> {
    let folded = folded_seq(fs, project_dir).unwrap_or(0);
    let other_live = |name: &str| {
        let (other, client, _, session, _, _) = segment_key(name);
        !other && own.is_none_or(|(c, s)| c != client || s != session) && is_live(fs, project_dir, name)
    };
    // Only the segments of others are read: a fold asks this every time.
    let entries = fs.list(&project_dir.join(DIR)).ok()?;
    let segments = entries.into_iter().filter(|e| !e.stat.is_dir && Path::new(&e.name).extension().is_some_and(|x| x == SEGMENT_EXT) && other_live(&e.name));
    let first = |bytes: Vec<u8>| lines::lines(&bytes).lines.into_iter().map(|l| l.seq).filter(|&seq| seq > folded).min();
    segments.filter_map(|e| first(fs.read(&e.path).ok()?)).min()
}

impl Journal {
    /// The journal of the project folder `project_dir` for `client`: a new session named by
    /// `uuid::random` ([`new_session`]) whose sequence numbers go on after those of the
    /// folder ([`last_seq`]), written by a thread. Refused when the numbers of the folder
    /// cannot be read in full (a segment or the number file held by another program): it
    /// would give numbers twice.
    pub fn open(fs: Fs, project_dir: &Path, client: u16) -> io::Result<Journal> {
        let after = last_seq(&*fs, project_dir)?;
        let session = new_session(uuid::random());
        // Held before the first line: a segment of the session is never seen without it.
        let live = Live::take(&fs, project_dir, client, &session);
        let mut journal = Journal::start(FolderSink::new(fs, project_dir), client, &session, after, Timing::default());
        journal.live = live;
        Ok(journal)
    }

    /// Lets go of the lock that tells other programs the session runs, as the operating
    /// system does for a program that was killed (tests of a kill keep the journal itself).
    pub fn release_live(&mut self) {
        if let Some(mut live) = self.live.take() {
            // The file stays, as a kill leaves it.
            drop(live.guard.take());
            std::mem::forget(live);
        }
    }

    /// [`Journal::open`] written on the caller's thread ([`Journal::inline`]): the browser has no threads.
    pub fn open_inline(fs: Fs, project_dir: &Path, client: u16) -> io::Result<Journal> {
        let after = last_seq(&*fs, project_dir)?;
        Ok(Journal::inline(FolderSink::new(fs, project_dir), client, &new_session(uuid::random()), after))
    }

    /// A journal written by a thread of its own to `sink`; its first line has the number `after + 1`.
    pub fn start(sink: impl Sink, client: u16, session: &str, after: u64, timing: Timing) -> Journal {
        let durability = sink.durability();
        let (writer, status) = Journal::writer(Box::new(sink), client, session, after);
        let (tx, rx) = mpsc::channel();
        let timing = timing.bounded();
        let handle = std::thread::Builder::new().name("journal".into()).spawn(move || run(writer, &rx, timing)).expect("the journal thread starts");
        Journal { client, session: session.to_string(), author: String::new(), seq: after, clock: Box::new(uuid::now_ms), status, durability, mode: Mode::Thread { tx, handle: Some(handle) }, live: None }
    }

    /// A journal written on the caller's thread, each line at once and flushed (no threads, as in the browser).
    pub fn inline(sink: impl Sink, client: u16, session: &str, after: u64) -> Journal {
        let durability = sink.durability();
        let (writer, status) = Journal::writer(Box::new(sink), client, session, after);
        Journal { client, session: session.to_string(), author: String::new(), seq: after, clock: Box::new(uuid::now_ms), status, durability, mode: Mode::Inline(Box::new(writer)), live: None }
    }

    /// Takes the time of a transaction that carries none (`Txn::time_ms` 0) from `clock`
    /// instead of `uuid::now_ms` (tests; a platform installs its clock with `uuid::set_source`).
    pub fn with_clock(mut self, clock: impl Fn() -> u64 + Send + 'static) -> Journal {
        self.clock = Box::new(clock);
        self
    }

    fn writer(sink: Box<dyn Sink>, client: u16, session: &str, after: u64) -> (Writer, Arc<Mutex<Status>>) {
        let status = Arc::new(Mutex::new(Status { written: after, synced: after, durable: after, ..Status::default() }));
        let writer = Writer {
            sink,
            client,
            session: session.to_string(),
            part: 0,
            day: String::new(),
            queue: VecDeque::new(),
            started: HashSet::new(),
            unsynced: BTreeMap::new(),
            appended: after,
            write_error: None,
            sync_error: None,
            held: 0,
            status: Arc::clone(&status),
        };
        (writer, status)
    }

    /// The lines recorded from now on name `author` as who made them (roadmap 3.15).
    pub fn set_author(&mut self, author: &str) {
        self.author = author.to_string();
    }

    /// Hands `txn` to the writer as the next line and returns its sequence number. With a
    /// thread ([`Journal::open`], [`Journal::start`]) it never waits for the disk; an inline
    /// journal writes and flushes the line before it returns. A transaction without a time
    /// is written at the time of the clock. The line keeps the command of `txn`: an undo or
    /// redo is told apart by the caller, which records it with the command `undo` or `redo`
    /// (the session that feeds the journal, a later pull request). Refused, without a
    /// number taken, when the line would not read back (a number that is not finite:
    /// [`Line::encode`]) or no number is left.
    pub fn record(&mut self, txn: &Txn) -> Result<u64, WriteError> {
        let refused = |why: String| WriteError { segment: DIR.into(), error: Some(Arc::new(io::Error::new(io::ErrorKind::InvalidData, why))) };
        let seq = self.seq.checked_add(1).ok_or_else(|| refused(format!("no sequence number after {}", self.seq)))?;
        let time = if txn.time_ms == 0 { (self.clock)() } else { txn.time_ms };
        let line = Line::at(seq, self.client, &self.session, txn, time).by(&self.author);
        let json = line.encode().map_err(refused)?;
        self.seq = seq;
        if let Ok(mut s) = self.status.lock() {
            s.unwritten += 1;
        }
        let date = line.date().to_string();
        match &mut self.mode {
            Mode::Thread { tx, .. } => {
                if tx.send(Msg::Line { seq, date, json }).is_err() {
                    self.stopped();
                }
            }
            Mode::Inline(w) => {
                w.push(seq, &date, json);
                w.settle();
            }
        }
        Ok(seq)
    }

    /// Starts a new segment for the lines that follow (a replacement of the project); the numbers go on.
    pub fn new_segment(&mut self) {
        match &mut self.mode {
            Mode::Thread { tx, .. } => {
                if tx.send(Msg::NewSegment).is_err() {
                    self.stopped();
                }
            }
            Mode::Inline(w) => w.new_segment(),
        }
    }

    /// Writes the waiting lines and flushes them to the disk, waiting for it (close, fold;
    /// never per edit). The error if lines are not all written and flushed, or the writer
    /// stopped.
    pub fn flush(&mut self) -> Result<(), WriteError> {
        match &mut self.mode {
            Mode::Thread { tx, .. } => {
                let (ack, done) = mpsc::channel();
                if tx.send(Msg::Flush(ack)).is_err() || done.recv().is_err() {
                    self.stopped();
                }
            }
            Mode::Inline(w) => w.settle(),
        }
        self.error().map_or(Ok(()), Err)
    }

    /// Asks the writer to write the waiting lines and flush again now, without waiting for it.
    pub fn retry(&mut self) {
        match &mut self.mode {
            Mode::Thread { tx, .. } => _ = tx.send(Msg::Retry),
            Mode::Inline(w) => w.settle(),
        }
    }

    /// The writer thread is gone (it panicked): the lines are not written.
    fn stopped(&self) {
        if let Ok(mut s) = self.status.lock() {
            s.error.get_or_insert(WriteError { segment: DIR.into(), error: None });
        }
    }

    /// What the writer has done; [`Status::durable`] as the file system confirmed it by now
    /// (never waits). A barrier that never reaches the disk is an error for good.
    pub fn status(&self) -> Status {
        let Ok(mut s) = self.status.lock() else { return Status::default() };
        if let Some(fs) = &self.durability {
            while let Some(&(seq, mark)) = s.barriers.front() {
                match fs.durable(mark) {
                    Ok(true) => {
                        s.durable = s.durable.max(seq);
                        s.barriers.pop_front();
                    }
                    Ok(false) => break,
                    Err(e) => {
                        s.lost.get_or_insert(WriteError::of(DIR.into(), e));
                        break;
                    }
                }
            }
        }
        let mut status = s.clone();
        if status.error.is_none() {
            status.error.clone_from(&s.lost);
        }
        status
    }

    /// Why lines wait to be written or flushed; none when all are written and flushed. The
    /// stop of the writer thread stays for good.
    pub fn error(&self) -> Option<WriteError> {
        self.status().error
    }

    /// Lines could not be written or flushed: the editor takes no edits until they are.
    pub fn is_read_only(&self) -> bool {
        self.error().is_some()
    }

    /// The sequence number of the last line recorded.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn client(&self) -> u16 {
        self.client
    }
}

impl Drop for Journal {
    /// Writes and flushes what waits, once more, and ends the thread.
    fn drop(&mut self) {
        match &mut self.mode {
            Mode::Thread { tx, handle } => {
                _ = tx.send(Msg::Stop);
                if let Some(handle) = handle.take() {
                    _ = handle.join();
                }
            }
            Mode::Inline(w) => w.settle(),
        }
    }
}

/// The writer thread: appends what arrives, flushes on time, retries what failed.
fn run(mut w: Writer, rx: &Receiver<Msg>, timing: Timing) {
    let (mut sync_at, mut retry_at): (Option<Instant>, Option<Instant>) = (None, None);
    loop {
        let wake = [sync_at, retry_at].into_iter().flatten().min();
        let first = match wake {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let (mut acks, mut stop, mut retry, mut lines, mut until) = (Vec::new(), false, false, false, None);
        let mut next = Some(first);
        while let Some(msg) = next.take() {
            match msg {
                Ok(Msg::Line { seq, date, json }) => {
                    w.push(seq, &date, json);
                    lines = true;
                }
                Ok(Msg::NewSegment) => w.new_segment(),
                Ok(Msg::Flush(ack)) => acks.push(ack),
                Ok(Msg::Retry) => retry = true,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => stop = true,
            }
            // Lines that arrive within a few milliseconds of a first one go with it.
            if lines && !stop && acks.is_empty() {
                let until = *until.get_or_insert_with(|| Instant::now() + timing.batch);
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Err(RecvTimeoutError::Timeout) => {}
                    msg => next = Some(msg),
                }
            }
        }
        let now = Instant::now();
        retry |= retry_at.is_some_and(|at| at <= now);
        if stop || !acks.is_empty() {
            sync_at = None;
            w.settle();
        } else {
            if !w.queue.is_empty() {
                w.write();
            }
            // Also lines written again after a failed flush, whose numbers were appended before.
            if !w.unsynced.is_empty() && sync_at.is_none() {
                sync_at = Some(now + timing.sync);
            }
            if sync_at.is_some_and(|at| at <= now) || (retry && w.sync_error.is_some()) {
                sync_at = None;
                w.sync();
            }
        }
        let waiting = !w.queue.is_empty() || w.sync_error.is_some();
        retry_at = waiting.then(|| now + if w.quiet() { HELD_RETRY.min(timing.retry) } else { timing.retry });
        acks.into_iter().for_each(|ack| _ = ack.send(()));
        if stop {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
