use super::*;
use crate::engine::{ClientId, FieldValue, Op, Origin, PropRef, TypedOp, Value};
use crate::fsys::mirror::{self, Batch, Change, MirrorFs};
use crate::fsys::MemoryFs;
use crate::model::Page;
use std::collections::HashSet;

/// 2026-12-03T14:05:09.120Z
const TIME: u64 = 1_796_306_709_120;
const DAY: u64 = 86_400_000;

fn txn(command: &str) -> Txn {
    txn_at(command, TIME)
}

fn txn_at(command: &str, time_ms: u64) -> Txn {
    Txn::new(ClientId(1), Origin::Editor, command, time_ms, vec![Op::Typed(TypedOp::DeviceId { tag: "-K1".into(), before: None, after: Some(7) })])
}

fn line(seq: u64, session: &str, command: &str) -> Line {
    Line::at(seq, 1, session, &txn(command), TIME)
}

thread_local! {
    /// The mirrors the folders of a test are on, while it runs on the mirror of the
    /// browser's private file system ([`the_journal_tests_pass_on_the_mirror_of_the_browser`]).
    static MIRRORS: std::cell::RefCell<Option<Vec<Arc<MirrorFs>>>> = const { std::cell::RefCell::new(None) };
}

fn folder() -> (Fs, PathBuf) {
    let mirror = MIRRORS.with_borrow_mut(|m| {
        let m = m.as_mut()?;
        m.push(Arc::new(MirrorFs::new(m.len() as u64 + 1)));
        m.last().cloned()
    });
    let fs: Fs = match mirror {
        Some(mirror) => mirror,
        None => MemoryFs::shared(),
    };
    let dir = PathBuf::from("/Plant A");
    fs.create_dir_all(&dir).unwrap();
    (fs, dir)
}

fn list(fs: &dyn FileSystem, dir: &Path) -> Vec<Segment> {
    segments(fs, dir).unwrap().segments
}

fn commands(fs: &dyn FileSystem, dir: &Path) -> Vec<(u64, String)> {
    let mut all: Vec<(u64, String)> = list(fs, dir).into_iter().flat_map(|s| s.lines).map(|l| (l.seq, l.command)).collect();
    all.sort();
    all
}

fn names(fs: &dyn FileSystem, dir: &Path) -> Vec<String> {
    list(fs, dir).into_iter().map(|s| s.name).collect()
}

/// The journal of a folder in memory that can be made slow or failing: a failing append to
/// a segment it appended to writes its first line whole and a part of the next before it
/// fails; a failing flush fails; a busy one fails as a file held by another program.
#[derive(Clone)]
struct Disk {
    fs: Fs,
    dir: PathBuf,
    sink: Arc<Mutex<FolderSink>>,
    full: Arc<Mutex<bool>>,
    sync_fails: Arc<Mutex<usize>>,
    busy: Arc<Mutex<usize>>,
    delay: Duration,
    appends: Arc<Mutex<usize>>,
    syncs: Arc<Mutex<usize>>,
    /// The segments appended to: a failed append leaves a part of a line only there (a new
    /// segment is made whole or not at all, as `create_new` does).
    written: Arc<Mutex<HashSet<String>>>,
}

impl Disk {
    fn new() -> Disk {
        let (fs, dir) = folder();
        let sink = Arc::new(Mutex::new(FolderSink::new(fs.clone(), &dir)));
        Disk { fs, dir, sink, full: Arc::default(), sync_fails: Arc::default(), busy: Arc::default(), delay: Duration::ZERO, appends: Arc::default(), syncs: Arc::default(), written: Arc::default() }
    }

    fn seqs(&self) -> Vec<u64> {
        let mut seqs: Vec<u64> = list(&*self.fs, &self.dir).into_iter().flat_map(|s| s.lines).map(|l| l.seq).collect();
        seqs.sort();
        seqs
    }
}

impl Sink for Disk {
    fn append(&mut self, segment: &str, bytes: &[u8]) -> io::Result<()> {
        std::thread::sleep(self.delay);
        *self.appends.lock().unwrap() += 1;
        let mut busy = self.busy.lock().unwrap();
        if *busy > 0 {
            *busy -= 1;
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "held by a scanner"));
        }
        drop(busy);
        let mut sink = self.sink.lock().unwrap();
        let started = self.written.lock().unwrap().contains(segment);
        if *self.full.lock().unwrap() {
            if started {
                let first = bytes.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1);
                let part = if first < bytes.len() { first + 10.min(bytes.len() - first) } else { 10.min(bytes.len()) };
                sink.append(segment, &bytes[..part])?;
            }
            return Err(io::Error::new(io::ErrorKind::StorageFull, "disk full"));
        }
        sink.append(segment, bytes)?;
        self.written.lock().unwrap().insert(segment.to_string());
        Ok(())
    }

    fn sync(&mut self, segment: &str) -> io::Result<()> {
        *self.syncs.lock().unwrap() += 1;
        let mut fails = self.sync_fails.lock().unwrap();
        if *fails > 0 {
            *fails -= 1;
            return Err(io::Error::new(io::ErrorKind::TimedOut, "share gone"));
        }
        self.sink.lock().unwrap().sync(segment)
    }
}

#[test]
fn lines_go_to_the_segment_of_client_day_and_session() {
    let (fs, dir) = folder();
    let mut journal = Journal::start(FolderSink::new(fs.clone(), &dir), 12, "a1b2", 0, Timing::default());
    assert_eq!((journal.record(&txn("one")).unwrap(), journal.record(&txn("two")).unwrap()), (1, 2));
    journal.flush().unwrap();
    assert_eq!(names(&*fs, &dir), vec!["12-2026-12-03-a1b2.jsonl"]);
    assert_eq!(commands(&*fs, &dir), vec![(1, "one".into()), (2, "two".into())]);
    let status = journal.status();
    assert_eq!((status.written, status.synced, status.unwritten, journal.is_read_only()), (2, 2, 0, false));
}

#[test]
fn the_sequence_goes_on_after_a_reopen() {
    let (fs, dir) = folder();
    let mut first = Journal::open(fs.clone(), &dir, 3).unwrap();
    first.record(&txn("one")).unwrap();
    first.record(&txn("two")).unwrap();
    drop(first);
    assert_eq!(last_seq(&*fs, &dir).unwrap(), 2);
    let mut second = Journal::open(fs.clone(), &dir, 3).unwrap();
    assert_eq!(second.record(&txn("three")).unwrap(), 3);
    drop(second);
    assert_eq!(commands(&*fs, &dir).len(), 3);
    assert_eq!(names(&*fs, &dir).len(), 2, "every opening is a session of its own");
}

#[test]
fn the_session_is_named_by_a_random_number() {
    assert_eq!(new_session(0xdead_beef_0000_00ab), "000000ab");
    let (fs, dir) = folder();
    assert_ne!(Journal::open(fs.clone(), &dir, 1).unwrap().session(), Journal::open(fs, &dir, 1).unwrap().session(), "uuid::random draws them");
}

#[test]
fn the_sequence_goes_on_after_the_folded_number() {
    let (fs, dir) = folder();
    write_seq(&*fs, &dir, 40).unwrap();
    assert_eq!(Journal::open(fs.clone(), &dir, 1).unwrap().record(&txn("x")).unwrap(), 41);
    fs.write(&dir.join(DIR).join("folded.json"), br#"{"hashes": {}, "seq": 900}"#).unwrap();
    assert_eq!(last_seq(&*fs, &dir).unwrap(), 41, "the integrity record holds no number of the journal");
}

#[test]
fn lines_of_a_newer_build_count_for_the_sequence() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    let known = line(3, "s", "x").to_json();
    let newer = r#"{"v":2,"seq":50,"ops":[]}"#.to_string() + "\n";
    let unknown_op = r#"{"v":1,"seq":60,"client":"1","session":"s","time":"2026-12-03T14:05:09.120Z","front_end":"editor","command":"x","ops":[{"typed":{"weld":{}}}]}"#.to_string() + "\n";
    fs.write(&dir.join(DIR).join("1-2026-12-03-s.jsonl"), (known + &newer + &unknown_op).as_bytes()).unwrap();
    assert_eq!(last_seq(&*fs, &dir).unwrap(), 60);
    assert_eq!(Journal::open(fs, &dir, 1).unwrap().record(&txn("y")).unwrap(), 61);
}

#[test]
fn an_unreadable_segment_refuses_the_journal() {
    let dir = PathBuf::from("/Plant A");
    let memory = MemoryFs::shared();
    memory.create_dir_all(&dir.join(DIR)).unwrap();
    memory.write(&dir.join(DIR).join("1-2026-12-03-a.jsonl"), line(300, "a", "x").to_json().as_bytes()).unwrap();
    memory.link(&dir.join(DIR).join("1-2026-12-03-b.jsonl"), &dir.join("gone.jsonl")).unwrap();
    let found = segments(&*memory, &dir).unwrap();
    assert_eq!((found.segments.len(), found.unreadable.len()), (1, 1), "the readable segment is still listed");
    assert!(last_seq(&*memory, &dir).is_err(), "the number is not known");
    let fs: Fs = memory;
    assert!(Journal::open(fs, &dir, 1).is_err(), "no journal that could give numbers twice");
}

#[test]
fn segments_are_ordered_by_client_day_session_and_part_as_numbers() {
    let mut names = ["10-2026-12-03-aa.jsonl", "2-2026-12-03-aa-10.jsonl", "2-2026-12-03-aa-2.jsonl", "2-2026-12-03-aa.jsonl", "2-2026-12-02-zz.jsonl", "notes.jsonl"];
    names.sort_by_key(|n| segment_key(n));
    assert_eq!(names, ["2-2026-12-02-zz.jsonl", "2-2026-12-03-aa.jsonl", "2-2026-12-03-aa-2.jsonl", "2-2026-12-03-aa-10.jsonl", "10-2026-12-03-aa.jsonl", "notes.jsonl"]);
}

#[test]
fn a_replacement_starts_a_new_segment_and_the_numbers_go_on() {
    let (fs, dir) = folder();
    let mut journal = Journal::start(FolderSink::new(fs.clone(), &dir), 12, "a1b2", 0, Timing::default());
    journal.record(&txn("before")).unwrap();
    journal.new_segment();
    assert_eq!(journal.record(&txn("open")).unwrap(), 2);
    journal.flush().unwrap();
    let found: Vec<(String, Vec<u64>)> = list(&*fs, &dir).into_iter().map(|s| (s.name, s.lines.iter().map(|l| l.seq).collect())).collect();
    assert_eq!(found, vec![("12-2026-12-03-a1b2.jsonl".to_string(), vec![1]), ("12-2026-12-03-a1b2-1.jsonl".to_string(), vec![2])]);
}

#[test]
fn whole_objects_are_journaled_as_field_names() {
    let (fs, dir) = folder();
    let mut journal = Journal::start(FolderSink::new(fs.clone(), &dir), 1, "s", 0, Timing::default());
    let pages = TypedOp::set_field(FieldValue::pages(Vec::new()), FieldValue::pages(vec![Page::default(); 50]));
    journal.record(&Txn::new(ClientId(1), Origin::Editor, "paste", TIME, vec![Op::Typed(pages)])).unwrap();
    journal.flush().unwrap();
    let segment = &list(&*fs, &dir)[0];
    assert_eq!(segment.lines[0].ops, vec![lines::LineOp::Fields(vec!["pages".into()])]);
    let bytes = fs.read(&dir.join(DIR).join(&segment.name)).unwrap();
    assert!(bytes.len() < 400, "no values: {}", String::from_utf8_lossy(&bytes));
}

#[test]
fn a_transaction_without_a_time_gets_the_time_of_the_clock() {
    let disk = Disk::new();
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing::default()).with_clock(|| TIME + DAY);
    journal.record(&txn_at("now", 0)).unwrap();
    journal.flush().unwrap();
    let segment = &list(&*disk.fs, &disk.dir)[0];
    assert_eq!((segment.name.as_str(), segment.lines[0].time.as_str()), ("1-2026-12-04-s.jsonl", "2026-12-04T14:05:09.120Z"));
}

#[test]
fn lines_name_the_author_set_from_then_on() {
    let disk = Disk::new();
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing::default());
    journal.record(&txn("before")).unwrap();
    journal.set_author("Ann");
    journal.record(&txn("after")).unwrap();
    journal.flush().unwrap();
    let authors: Vec<String> = list(&*disk.fs, &disk.dir)[0].lines.iter().map(|l| l.author.clone()).collect();
    assert_eq!(authors, ["", "Ann"]);
}

#[test]
fn a_clock_set_back_keeps_the_day_of_the_segment() {
    let disk = Disk::new();
    let mut journal = Journal::inline(disk.clone(), 1, "s", 0);
    journal.record(&txn_at("today", TIME)).unwrap();
    journal.record(&txn_at("tomorrow", TIME + DAY)).unwrap();
    journal.record(&txn_at("back", TIME)).unwrap();
    let found: Vec<(String, Vec<u64>)> = list(&*disk.fs, &disk.dir).into_iter().map(|s| (s.name, s.lines.iter().map(|l| l.seq).collect())).collect();
    assert_eq!(found, vec![("1-2026-12-03-s.jsonl".to_string(), vec![1]), ("1-2026-12-04-s.jsonl".to_string(), vec![2, 3])]);
}

#[test]
fn the_caller_never_waits_for_a_slow_writer() {
    let disk = Disk { delay: Duration::from_millis(300), ..Disk::new() };
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing::default());
    let started = Instant::now();
    for i in 0..20 {
        journal.record(&txn(&format!("edit {i}"))).unwrap();
    }
    assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_millis(200)), "recording took {:?}", started.elapsed());
    journal.flush().unwrap();
    assert_eq!(disk.seqs(), (1..=20).collect::<Vec<_>>());
}

#[test]
fn lines_that_arrive_together_are_appended_and_flushed_together() {
    let disk = Disk::new();
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { batch: Duration::from_millis(500), ..Timing::default() });
    for i in 0..10 {
        journal.record(&txn(&format!("edit {i}"))).unwrap();
    }
    journal.flush().unwrap();
    assert_eq!(disk.seqs().len(), 10);
    assert_eq!(*disk.appends.lock().unwrap(), 1, "one append for the batch");
    assert_eq!(*disk.syncs.lock().unwrap(), 1, "one flush for the batch");
}

#[test]
fn appended_lines_reach_the_disk_within_the_sync_time() {
    let disk = Disk::new();
    let timing = Timing { sync: Duration::from_millis(50), retry: Duration::from_secs(3600), ..Timing::default() };
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, timing);
    journal.record(&txn("one")).unwrap();
    let started = Instant::now();
    while journal.status().synced < 1 {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_millis(500)), "not flushed within the sync time");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_full_disk_keeps_the_lines_and_loses_nothing() {
    let disk = Disk::new();
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { retry: Duration::from_secs(3600), batch: Duration::from_millis(300), ..Timing::default() });
    journal.record(&txn("one")).unwrap();
    journal.flush().unwrap();
    *disk.full.lock().unwrap() = true;
    journal.record(&txn("two")).unwrap();
    journal.record(&txn("three")).unwrap();
    journal.record(&txn("four")).unwrap();
    let error = journal.flush().unwrap_err();
    assert!(journal.is_read_only());
    assert!(error.message().contains("1-2026-12-03-s.jsonl"), "{}", error.message());
    assert_eq!(journal.status().unwritten, 3, "the lines wait in memory");
    *disk.full.lock().unwrap() = false;
    journal.retry();
    journal.flush().unwrap();
    assert!(!journal.is_read_only());
    assert_eq!(journal.status().unwritten, 0);
    let found = list(&*disk.fs, &disk.dir);
    assert_eq!(found.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["1-2026-12-03-s.jsonl", "1-2026-12-03-s-1.jsonl"], "the lines after a failure go to a new segment");
    let raw = lines::lines(&disk.fs.read(&disk.dir.join(DIR).join("1-2026-12-03-s-1.jsonl")).unwrap());
    assert_eq!(raw.lines.iter().map(|l| l.seq).collect::<Vec<_>>(), vec![2, 3, 4], "the line written whole before the failure is written again");
    let read: Vec<Vec<u64>> = found.iter().map(|s| s.lines.iter().map(|l| l.seq).collect()).collect();
    assert_eq!(read, vec![vec![1, 2], vec![3, 4]], "read once, at its first place; the half line is a torn last line");
}

#[test]
fn a_failed_flush_writes_the_lines_again_and_a_retry_clears_it() {
    let disk = Disk::new();
    *disk.sync_fails.lock().unwrap() = 2;
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { retry: Duration::from_secs(3600), ..Timing::default() });
    journal.record(&txn("one")).unwrap();
    assert!(journal.flush().is_err(), "the flush and the one of the lines written again failed");
    journal.retry();
    let started = Instant::now();
    while journal.is_read_only() {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "retry() did not flush");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(journal.status().synced, 1);
    let raw = lines::lines(&disk.fs.read(&disk.dir.join(DIR).join("1-2026-12-03-s-2.jsonl")).unwrap());
    assert_eq!(raw.lines.iter().map(|l| l.seq).collect::<Vec<_>>(), vec![1], "written again after each failed flush, the data may be lost");
    journal.flush().unwrap();
}

#[test]
fn a_journal_folder_removed_before_its_flush_gets_the_lines_again() {
    let (fs, dir) = folder();
    let timing = Timing { sync: Duration::from_secs(3600), retry: Duration::from_secs(3600), ..Timing::default() };
    let mut journal = Journal::start(FolderSink::new(fs.clone(), &dir), 1, "s", 0, timing);
    journal.record(&txn("one")).unwrap();
    let started = Instant::now();
    while journal.status().written < 1 {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "never appended");
        std::thread::sleep(Duration::from_millis(5));
    }
    for file in fs.list(&dir.join(DIR)).unwrap() {
        fs.remove_file(&file.path).unwrap();
    }
    fs.remove_dir(&dir.join(DIR)).unwrap();
    journal.flush().unwrap();
    assert!(!journal.is_read_only());
    assert_eq!(names(&*fs, &dir), vec!["1-2026-12-03-s-1.jsonl"]);
    assert_eq!(commands(&*fs, &dir), vec![(1, "one".into())], "the line is not lost");
}

#[test]
fn the_writer_tries_failed_lines_again_by_itself() {
    let disk = Disk::new();
    *disk.full.lock().unwrap() = true;
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { retry: Duration::from_millis(20), ..Timing::default() });
    journal.record(&txn("one")).unwrap();
    assert!(journal.flush().is_err());
    *disk.full.lock().unwrap() = false;
    let started = Instant::now();
    while journal.is_read_only() {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "never retried");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(disk.seqs(), vec![1]);
}

#[test]
fn a_journal_folder_removed_meanwhile_is_made_again_and_flushed() {
    let flushed = Arc::new(Mutex::new(Vec::new()));
    let fs: Fs = Arc::new(Flushes(MemoryFs::new(), Arc::clone(&flushed), false));
    let dir = PathBuf::from("/Plant A");
    fs.create_dir_all(&dir).unwrap();
    let mut journal = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    for file in fs.list(&dir.join(DIR)).unwrap() {
        fs.remove_file(&file.path).unwrap();
    }
    fs.remove_dir(&dir.join(DIR)).unwrap();
    flushed.lock().unwrap().clear();
    journal.record(&txn("two")).unwrap();
    assert!(!journal.is_read_only(), "{:?}", journal.error().map(|e| e.message()));
    assert_eq!(commands(&*fs, &dir), vec![(2, "two".into())]);
    let segment = dir.join(DIR).join("1-2026-12-03-s.jsonl");
    assert_eq!(*flushed.lock().unwrap(), vec![segment, dir.join(DIR), dir.clone()], "the segment made again and its folders");
}

/// A file system in memory that lists what it flushes, and refuses to flush folders when
/// asked to (a network share).
#[derive(Debug)]
struct Flushes(MemoryFs, Arc<Mutex<Vec<PathBuf>>>, bool);

impl FileSystem for Flushes {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.0.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.0.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.0.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.0.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<crate::fsys::Entry>> {
        self.0.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<crate::fsys::Stat> {
        self.0.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.1.lock().unwrap().push(path.to_path_buf());
        if self.2 && self.0.stat(path)?.is_dir {
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.0.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.0.canonicalize(path)
    }
}

#[test]
fn a_new_segment_flushes_its_folder() {
    let flushed = Arc::new(Mutex::new(Vec::new()));
    let fs: Fs = Arc::new(Flushes(MemoryFs::new(), Arc::clone(&flushed), false));
    let dir = PathBuf::from("/Plant A");
    fs.create_dir_all(&dir).unwrap();
    let mut journal = Journal::inline(FolderSink::new(fs, &dir), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    journal.record(&txn("two")).unwrap();
    let segment = dir.join(DIR).join("1-2026-12-03-s.jsonl");
    assert_eq!(*flushed.lock().unwrap(), vec![segment.clone(), dir.join(DIR), dir.clone(), segment], "the folders once, when they are new");
}

#[test]
fn a_stopped_writer_has_a_message_of_its_own() {
    let error = WriteError { segment: DIR.into(), error: None };
    assert_eq!(error.message(), "The operation journal stopped: its lines are not written");
}

#[test]
fn an_inline_journal_writes_at_once() {
    let disk = Disk::new();
    let mut journal = Journal::inline(disk.clone(), 1, "s", 9);
    assert_eq!(journal.record(&txn("one")).unwrap(), 10);
    assert_eq!(disk.seqs(), vec![10]);
    *disk.full.lock().unwrap() = true;
    journal.record(&txn("two")).unwrap();
    assert!(journal.is_read_only());
    *disk.full.lock().unwrap() = false;
    journal.retry();
    assert!(!journal.is_read_only());
    assert_eq!(disk.seqs(), vec![10, 11]);
}

#[test]
fn a_bad_line_before_the_end_of_a_segment_is_reported() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    let json = |seq| line(seq, "s", "x").to_json();
    fs.write(&dir.join(DIR).join("1-2026-12-03-s.jsonl"), (json(1) + "{\"v\":1,\n" + &json(5)).as_bytes()).unwrap();
    fs.write(&dir.join(DIR).join("folded.json"), b"{}").unwrap();
    let found = list(&*fs, &dir);
    assert_eq!(found.len(), 1, "only segments");
    assert_eq!(found[0].error.as_ref().map(|e| e.line), Some(2));
    assert_eq!(last_seq(&*fs, &dir).unwrap(), 5, "the lines around it still count");
}

#[test]
fn an_unreadable_or_damaged_number_file_refuses_the_journal() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    fs.write(&dir.join(DIR).join(SEQ_FILE), b"{\"seq\": \"forty\"}").unwrap();
    assert_eq!(last_seq(&*fs, &dir).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert!(Journal::open(fs.clone(), &dir, 1).is_err(), "a damaged number");
    let held = MemoryFs::shared();
    held.create_dir_all(&dir.join(DIR).join(SEQ_FILE)).unwrap();
    assert!(last_seq(&*held, &dir).is_err(), "a number file that cannot be read");
    let missing = MemoryFs::shared();
    assert_eq!(last_seq(&*missing, &dir).unwrap(), 0, "no journal: 0");
}

#[test]
fn two_sessions_with_the_same_numbers_keep_all_their_lines() {
    let (fs, dir) = folder();
    let mut a = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "aaaa1111", 40);
    let mut b = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "bbbb2222", 40);
    for i in 0..3 {
        a.record(&txn(&format!("a{i}"))).unwrap();
        b.record(&txn(&format!("b{i}"))).unwrap();
    }
    a.record(&txn("a3")).unwrap();
    let found = segments(&*fs, &dir).unwrap();
    assert_eq!(found.segments.iter().map(|s| s.lines.len()).collect::<Vec<_>>(), vec![4, 3], "no line of either is dropped");
    let names = vec!["1-2026-12-03-aaaa1111.jsonl".to_string(), "1-2026-12-03-bbbb2222.jsonl".to_string()];
    assert_eq!(found.shared, vec![(41, names.clone()), (42, names.clone()), (43, names)], "the numbers both took are reported");
}

#[test]
fn a_writer_never_continues_a_segment_it_did_not_start() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    let torn = line(10, "s", "old").to_json() + "{\"v\":1,\"se";
    fs.write(&dir.join(DIR).join("1-2026-12-03-s.jsonl"), torn.as_bytes()).unwrap();
    let mut journal = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "s", 10);
    journal.record(&txn("new")).unwrap();
    assert!(!journal.is_read_only());
    let found = list(&*fs, &dir);
    assert_eq!(found.iter().map(|s| (s.name.as_str(), s.lines.len(), s.error.is_some())).collect::<Vec<_>>(), vec![("1-2026-12-03-s.jsonl", 1, false), ("1-2026-12-03-s-1.jsonl", 1, false)]);
}

#[test]
fn a_failed_append_keeps_the_boundary_of_a_replacement_and_adds_one_part() {
    let disk = Disk::new();
    let mut journal = Journal::inline(disk.clone(), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    *disk.full.lock().unwrap() = true;
    journal.record(&txn("before")).unwrap();
    journal.new_segment();
    journal.record(&txn("after")).unwrap();
    journal.retry();
    journal.retry();
    assert!(journal.is_read_only());
    *disk.full.lock().unwrap() = false;
    journal.retry();
    assert!(!journal.is_read_only());
    let found: Vec<(String, Vec<u64>)> = list(&*disk.fs, &disk.dir).into_iter().map(|s| (s.name, s.lines.iter().map(|l| l.seq).collect())).collect();
    assert_eq!(
        found,
        vec![("1-2026-12-03-s.jsonl".to_string(), vec![1]), ("1-2026-12-03-s-1.jsonl".to_string(), vec![2]), ("1-2026-12-03-s-2.jsonl".to_string(), vec![3])],
        "the line before the replacement and the one after stay apart; the retries add no parts"
    );
}

#[test]
fn a_file_system_that_cannot_flush_folders_does_not_stop_the_journal() {
    let fs: Fs = Arc::new(Flushes(MemoryFs::new(), Arc::default(), true));
    let dir = PathBuf::from("/Plant A");
    fs.create_dir_all(&dir).unwrap();
    let mut journal = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    assert!(!journal.is_read_only(), "{:?}", journal.error().map(|e| e.message()));
    assert_eq!(journal.status().synced, 1);
}

/// A sink whose every segment exists.
struct Exists;

impl Sink for Exists {
    fn append(&mut self, _: &str, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::AlreadyExists.into())
    }
    fn sync(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_journal_folder_that_is_a_file_is_an_error_not_an_endless_loop() {
    let (fs, dir) = folder();
    fs.write(&dir.join(DIR), b"not a folder").unwrap();
    let mut journal = Journal::start(FolderSink::new(fs.clone(), &dir), 1, "s", 0, Timing::default());
    journal.record(&txn("one")).unwrap();
    assert!(journal.flush().is_err(), "the flush returns");
    assert!(journal.is_read_only());
    drop(journal);
    let mut inline = Journal::inline(FolderSink::new(fs, &dir), 1, "t", 0);
    inline.record(&txn("one")).unwrap();
    assert!(inline.is_read_only());
    let mut skipping = Journal::inline(Exists, 1, "u", 0);
    skipping.record(&txn("one")).unwrap();
    assert!(skipping.is_read_only(), "the segments skipped are bounded");
}

#[test]
fn a_project_folder_moved_away_is_not_made_again() {
    let (fs, dir) = folder();
    let mut journal = Journal::inline(FolderSink::new(fs.clone(), &dir), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    for file in fs.list(&dir.join(DIR)).unwrap() {
        fs.remove_file(&file.path).unwrap();
    }
    fs.remove_dir(&dir.join(DIR)).unwrap();
    fs.remove_dir(&dir).unwrap();
    journal.record(&txn("two")).unwrap();
    assert!(journal.is_read_only(), "the lines wait");
    assert!(fs.stat(&dir).is_err(), "no project folder at the old place");
}

#[test]
fn a_number_that_is_not_finite_is_refused_and_takes_no_number() {
    let disk = Disk::new();
    let mut journal = Journal::inline(disk.clone(), 1, "s", 0);
    let scale = Op::Typed(TypedOp::SetProp { object: 1, page: 1, prop: PropRef::PageScale, before: Value::Num(1.0), after: Value::Num(f32::NAN) });
    let refused = journal.record(&Txn::new(ClientId(1), Origin::Editor, "scale", TIME, vec![scale])).unwrap_err();
    assert!(refused.message().contains("read back"), "{}", refused.message());
    assert_eq!(journal.record(&txn("next")).unwrap(), 1, "no number taken");
    assert!(!journal.is_read_only());
    assert_eq!(disk.seqs(), vec![1], "every line written reads back");
}

#[test]
fn a_file_held_for_a_moment_is_tried_again_in_the_same_part_without_an_error() {
    let disk = Disk::new();
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { retry: Duration::from_secs(3600), ..Timing::default() });
    journal.record(&txn("one")).unwrap();
    journal.flush().unwrap();
    *disk.busy.lock().unwrap() = 2;
    journal.record(&txn("two")).unwrap();
    let started = Instant::now();
    while journal.status().written < 2 {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "not tried again before the retry time");
        assert!(!journal.is_read_only(), "a held file is tried again before its error is shown");
        std::thread::sleep(Duration::from_millis(5));
    }
    journal.flush().unwrap();
    assert_eq!(names(&*disk.fs, &disk.dir), vec!["1-2026-12-03-s.jsonl"], "no new part: nothing was written");
}

#[test]
fn the_last_sequence_number_there_is_refuses_the_journal() {
    let (fs, dir) = folder();
    fs.create_dir_all(&dir.join(DIR)).unwrap();
    fs.write(&dir.join(DIR).join("1-2026-12-03-s.jsonl"), line(u64::MAX, "s", "x").to_json().as_bytes()).unwrap();
    assert_eq!(last_seq(&*fs, &dir).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert!(Journal::open(fs, &dir, 1).is_err());
    let disk = Disk::new();
    let mut journal = Journal::inline(disk.clone(), 1, "s", u64::MAX);
    assert!(journal.record(&txn("x")).is_err(), "no wrap to 0");
    assert_eq!(journal.seq(), u64::MAX);
    assert!(disk.seqs().is_empty());
}

#[test]
fn times_too_long_for_the_clock_mean_never() {
    let disk = Disk::new();
    *disk.full.lock().unwrap() = true;
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, Timing { batch: Duration::MAX, sync: Duration::MAX, retry: Duration::MAX });
    journal.record(&txn("one")).unwrap();
    assert!(journal.flush().is_err());
    *disk.full.lock().unwrap() = false;
    journal.flush().unwrap();
    assert_eq!(disk.seqs(), vec![1], "the thread lives on");
}

#[test]
fn lines_written_again_after_a_failed_flush_count_as_flushed_only_once_they_are() {
    let disk = Disk::new();
    let (mut w, status) = Journal::writer(Box::new(disk.clone()), 1, "s", 0);
    let one = line(1, "s", "one");
    w.push(1, one.date(), one.to_json());
    assert!(w.write());
    *disk.sync_fails.lock().unwrap() = 1;
    assert!(!w.sync(), "the flush fails: the line waits to be written again");
    *disk.full.lock().unwrap() = true;
    assert!(!w.write(), "and writing it again fails too");
    assert!(w.sync(), "nothing appended to flush");
    assert_eq!(status.lock().unwrap().synced, 0, "the line is not on the disk");
    *disk.full.lock().unwrap() = false;
    assert!(w.write());
    assert!(!w.unsynced.is_empty(), "written again, still to be flushed");
    assert!(w.sync());
    assert_eq!(status.lock().unwrap().synced, 1);
}

#[test]
fn lines_written_again_after_a_failed_flush_are_flushed_by_the_thread() {
    let disk = Disk::new();
    *disk.sync_fails.lock().unwrap() = 1;
    let timing = Timing { sync: Duration::from_millis(100), retry: Duration::from_millis(100), ..Timing::default() };
    let mut journal = Journal::start(disk.clone(), 1, "s", 0, timing);
    journal.record(&txn("one")).unwrap();
    let started = Instant::now();
    while journal.status().written < 1 {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "never appended");
        std::thread::sleep(Duration::from_millis(1));
    }
    // The first try to write the line again, after the flush failed, fails too.
    *disk.busy.lock().unwrap() = 1;
    while *disk.syncs.lock().unwrap() < 2 || journal.status().synced < 1 {
        assert!(started.elapsed() < openecraft_base::timing::limit(Duration::from_secs(5)), "the line written again was never flushed");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!journal.is_read_only());
    assert_eq!(names(&*disk.fs, &disk.dir), vec!["1-2026-12-03-s.jsonl", "1-2026-12-03-s-1.jsonl"]);
}

/// The journal on the mirror of the browser's private file system (`fsys::mirror`, plan
/// 3.30): the tests above with their folders on mirrors; the log of each, replayed through
/// its encoding on an empty disk as the worker makes it, ends as the mirror, and a mirror
/// that loads the disk reads the same journal.
#[test]
fn the_journal_tests_pass_on_the_mirror_of_the_browser() {
    let tests: [(&str, fn()); 31] = [
        ("lines_go_to_the_segment_of_client_day_and_session", lines_go_to_the_segment_of_client_day_and_session),
        ("the_sequence_goes_on_after_a_reopen", the_sequence_goes_on_after_a_reopen),
        ("the_session_is_named_by_a_random_number", the_session_is_named_by_a_random_number),
        ("the_sequence_goes_on_after_the_folded_number", the_sequence_goes_on_after_the_folded_number),
        ("lines_of_a_newer_build_count_for_the_sequence", lines_of_a_newer_build_count_for_the_sequence),
        ("a_replacement_starts_a_new_segment_and_the_numbers_go_on", a_replacement_starts_a_new_segment_and_the_numbers_go_on),
        ("whole_objects_are_journaled_as_field_names", whole_objects_are_journaled_as_field_names),
        ("a_transaction_without_a_time_gets_the_time_of_the_clock", a_transaction_without_a_time_gets_the_time_of_the_clock),
        ("lines_name_the_author_set_from_then_on", lines_name_the_author_set_from_then_on),
        ("a_clock_set_back_keeps_the_day_of_the_segment", a_clock_set_back_keeps_the_day_of_the_segment),
        ("the_caller_never_waits_for_a_slow_writer", the_caller_never_waits_for_a_slow_writer),
        ("lines_that_arrive_together_are_appended_and_flushed_together", lines_that_arrive_together_are_appended_and_flushed_together),
        ("appended_lines_reach_the_disk_within_the_sync_time", appended_lines_reach_the_disk_within_the_sync_time),
        ("a_full_disk_keeps_the_lines_and_loses_nothing", a_full_disk_keeps_the_lines_and_loses_nothing),
        ("a_failed_flush_writes_the_lines_again_and_a_retry_clears_it", a_failed_flush_writes_the_lines_again_and_a_retry_clears_it),
        ("a_journal_folder_removed_before_its_flush_gets_the_lines_again", a_journal_folder_removed_before_its_flush_gets_the_lines_again),
        ("the_writer_tries_failed_lines_again_by_itself", the_writer_tries_failed_lines_again_by_itself),
        ("an_inline_journal_writes_at_once", an_inline_journal_writes_at_once),
        ("a_bad_line_before_the_end_of_a_segment_is_reported", a_bad_line_before_the_end_of_a_segment_is_reported),
        ("an_unreadable_or_damaged_number_file_refuses_the_journal", an_unreadable_or_damaged_number_file_refuses_the_journal),
        ("two_sessions_with_the_same_numbers_keep_all_their_lines", two_sessions_with_the_same_numbers_keep_all_their_lines),
        ("a_writer_never_continues_a_segment_it_did_not_start", a_writer_never_continues_a_segment_it_did_not_start),
        ("a_failed_append_keeps_the_boundary_of_a_replacement_and_adds_one_part", a_failed_append_keeps_the_boundary_of_a_replacement_and_adds_one_part),
        ("a_journal_folder_that_is_a_file_is_an_error_not_an_endless_loop", a_journal_folder_that_is_a_file_is_an_error_not_an_endless_loop),
        ("a_project_folder_moved_away_is_not_made_again", a_project_folder_moved_away_is_not_made_again),
        ("a_number_that_is_not_finite_is_refused_and_takes_no_number", a_number_that_is_not_finite_is_refused_and_takes_no_number),
        ("a_file_held_for_a_moment_is_tried_again_in_the_same_part_without_an_error", a_file_held_for_a_moment_is_tried_again_in_the_same_part_without_an_error),
        ("the_last_sequence_number_there_is_refuses_the_journal", the_last_sequence_number_there_is_refuses_the_journal),
        ("times_too_long_for_the_clock_mean_never", times_too_long_for_the_clock_mean_never),
        ("lines_written_again_after_a_failed_flush_count_as_flushed_only_once_they_are", lines_written_again_after_a_failed_flush_count_as_flushed_only_once_they_are),
        ("lines_written_again_after_a_failed_flush_are_flushed_by_the_thread", lines_written_again_after_a_failed_flush_are_flushed_by_the_thread),
    ];
    // Every test of this file is above or named here with the reason, so that a new one
    // is not left out of the run on mirrors unnoticed.
    let not_on_a_mirror = [
        // A file system of its own: a fault, a link or the folders it flushed.
        "an_unreadable_segment_refuses_the_journal",
        "a_journal_folder_removed_meanwhile_is_made_again_and_flushed",
        "a_new_segment_flushes_its_folder",
        "a_file_system_that_cannot_flush_folders_does_not_stop_the_journal",
        // No file system.
        "segments_are_ordered_by_client_day_session_and_part_as_numbers",
        "a_stopped_writer_has_a_message_of_its_own",
        // On mirrors already.
        "the_journal_tests_pass_on_the_mirror_of_the_browser",
        "every_prefix_of_the_log_of_a_journal_on_the_mirror_is_a_journal",
        "a_failure_of_the_worker_turns_the_journal_read_only_and_keeps_its_lines",
        "a_line_on_the_mirror_is_durable_once_the_worker_confirmed_its_flush",
        "an_inline_journal_of_a_folder_goes_on_after_its_numbers",
    ];
    let source = include_str!("tests.rs").replace("\r\n", "\n");
    let mut all: Vec<&str> = source.split("#[test]\nfn ").skip(1).filter_map(|rest| rest.split('(').next()).collect();
    let mut listed: Vec<&str> = tests.iter().map(|(name, _)| *name).chain(not_on_a_mirror).collect();
    all.sort_unstable();
    listed.sort_unstable();
    assert_eq!(listed, all, "each test of the journal runs on mirrors or is named as one that does not");
    let root = Path::new("/");
    let journal = |fs: &dyn FileSystem, dir: &Path| segments(fs, dir).map(|s| s.segments).map_err(|e| e.kind());
    for (name, test) in tests {
        MIRRORS.set(Some(Vec::new()));
        test();
        let mirrors = MIRRORS.take().unwrap();
        assert!(!mirrors.is_empty(), "{name} made no folder");
        for mirror in mirrors {
            let batch = Batch::decode(&mirror.take().encode().unwrap()).unwrap();
            let disk = MemoryFs::new();
            for change in &batch.changes {
                mirror::apply(&disk, change).unwrap_or_else(|e| panic!("{name}: {change:?} fails on the disk: {e}"));
            }
            assert!(mirror.confirm(batch.mirror, batch.last()) || batch.changes.is_empty());
            let on_disk = mirror::snapshot(&disk, root).unwrap();
            assert_eq!(on_disk, mirror::snapshot(&*mirror, root).unwrap(), "{name}: the disk ends as the mirror");
            let fresh = MirrorFs::new(1);
            fresh.load(fresh.id(), 0, on_disk).unwrap();
            let dir = Path::new("/Plant A");
            assert_eq!(journal(&fresh, dir), journal(&*mirror, dir), "{name}: the reloaded mirror reads the journal");
        }
    }
}

/// A journal on a mirror and the changes it logged: five lines and a flush.
fn journal_on_a_mirror() -> (Arc<MirrorFs>, PathBuf, Journal) {
    let mirror = Arc::new(MirrorFs::new(1));
    let dir = PathBuf::from("/Plant A");
    mirror.create_dir_all(&dir).unwrap();
    let fs: Fs = mirror.clone();
    let mut journal = Journal::inline(FolderSink::new(fs, &dir), 1, "s", 0);
    for n in 1..=5 {
        journal.record(&txn(&format!("line {n}"))).unwrap();
    }
    journal.flush().unwrap();
    (mirror, dir, journal)
}

/// A page killed at any time leaves a prefix of the log on the disk: each is a journal
/// with the lines up to some number, and the lines are durable once the worker confirmed
/// the barrier of the journal's flush after them.
#[test]
fn every_prefix_of_the_log_of_a_journal_on_the_mirror_is_a_journal() {
    let (mirror, dir, _journal) = journal_on_a_mirror();
    let batch = mirror.take();
    for cut in 0..=batch.changes.len() {
        let disk = MemoryFs::new();
        for change in &batch.changes[..cut] {
            mirror::apply(&disk, change).unwrap();
        }
        let seqs: Vec<u64> = if disk.is_dir(&dir) { list(&disk, &dir).into_iter().flat_map(|s| s.lines).map(|l| l.seq).collect() } else { Vec::new() };
        assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>(), "after {cut} changes");
    }
    let barrier = batch.changes.iter().rposition(|c| matches!(c, Change::Flush { .. })).expect("the flush of the journal is a barrier");
    let last_write = batch.changes.iter().rposition(|c| matches!(c, Change::Write { .. } | Change::Append { .. })).unwrap();
    assert!(barrier > last_write, "the barrier follows the lines");
    assert!(mirror.confirm(batch.mirror, batch.first + barrier as u64));
    assert_eq!(mirror.confirmed(), batch.last());
}

/// The worker could not make a change (the quota of the browser is used up): the mirror
/// refuses every later change, so the journal turns read-only and keeps its lines.
#[test]
fn a_failure_of_the_worker_turns_the_journal_read_only_and_keeps_its_lines() {
    let (mirror, _dir, mut journal) = journal_on_a_mirror();
    let batch = mirror.take();
    assert!(mirror.fail(batch.mirror, batch.last(), "QuotaExceededError"));
    // The barrier of the last flush was the change that failed: the fifth line never became durable.
    assert!(journal.is_read_only());
    assert_eq!(journal.status().durable, 4, "each line was flushed: the barriers before were made");
    journal.record(&txn("six")).unwrap();
    assert!(journal.is_read_only());
    assert_eq!(journal.status().unwritten, 1, "the line waits in memory");
    journal.retry();
    assert!(journal.is_read_only(), "the mirror refuses for good");
    assert!(journal.flush().unwrap_err().message().contains("QuotaExceededError"));
}

/// A line flushed on the mirror is handed to the worker, not yet on the disk: it is durable
/// only once the worker confirmed the barrier of its flush (plan 3.26: the browser's
/// journal waits for the worker). In memory or on the desktop a flush waits for the disk.
#[test]
fn a_line_on_the_mirror_is_durable_once_the_worker_confirmed_its_flush() {
    let (mirror, _dir, journal) = journal_on_a_mirror();
    let status = journal.status();
    assert_eq!((status.synced, status.durable), (5, 0), "flushed on the mirror, not yet made by the worker");
    assert!(!journal.is_read_only());
    let batch = mirror.take();
    assert!(mirror.confirm(batch.mirror, batch.last() - 1));
    assert_eq!(journal.status().durable, 4, "the barrier of the last line is not confirmed yet");
    assert!(mirror.confirm(batch.mirror, batch.last()));
    assert_eq!(journal.status().durable, 5);
    let (fs, dir) = (MemoryFs::shared(), PathBuf::from("/Plant B"));
    fs.create_dir_all(&dir).unwrap();
    let mut journal = Journal::inline(FolderSink::new(fs, &dir), 1, "s", 0);
    journal.record(&txn("one")).unwrap();
    assert_eq!(journal.status().durable, 1, "in memory a flush waits for nothing");
}

/// The journal of a folder on the caller's thread (the browser has no threads): its numbers
/// go on after those of the folder, as [`Journal::open`]'s do.
#[test]
fn an_inline_journal_of_a_folder_goes_on_after_its_numbers() {
    let (mirror, dir, journal) = journal_on_a_mirror();
    drop(journal);
    let fs: Fs = mirror.clone();
    let mut again = Journal::open_inline(fs, &dir, 1).unwrap();
    assert_eq!(again.record(&txn("six")).unwrap(), 6);
    assert_eq!(again.status().synced, 6, "written and flushed before it returned");
    assert_eq!(commands(&*mirror, &dir).last().map(|(seq, _)| *seq), Some(6));
}
