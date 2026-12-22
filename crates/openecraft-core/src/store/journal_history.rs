//! The history of a project folder (plan 3.26 PR 4): the folded lines of the operation
//! journal, kept in `history/`, which is committed to git. A segment holds the lines of one
//! client, editing session and day (UTC), `history/<client>/<YYYY-MM-DD>-<session>.jsonl`,
//! and is appended only by that session ([`keep`]), so two branches never append to the same
//! file and their merge never conflicts. The runs of the command line are no editing session
//! of their own: the runs of one client append to one segment per day and branch
//! ([`run_session`], [`record_run`]).
//!
//! The first line of a segment is its header: the segments of the same client it follows,
//! each with the length of what it held then (whole lines) and the BLAKE3 hash of those
//! bytes. A new segment follows the segments of its client that have lines no other segment
//! follows (one, several after a merge of branches), so the segments form a graph, as
//! commits do, and a segment that is missing or changed is found ([`check`]); the newest
//! segment of a branch is covered once a later one follows it. The lines are those of the
//! journal (`engine::journal::Line`), with the writer's sequence number and the session:
//! [`ordered`] rebuilds the order of the lines of all clients. `.gitattributes` turns off
//! the conversion of line ends for `history/**` and `*.jsonl`, which would break the hashes.
//!
//! [`query`] answers the tool `project_history` (roadmap 3.15): the lines in that order,
//! filtered by object, client, session, front end, command and time, with what [`check`] finds.
//! [`past`] gives undo after a reopen the steps of earlier sessions (roadmap 3.15, D-R4).
//! shortcut: a new segment reads the headers of all segments of its client; a record of the
//! heads in `journal/` when that is seen to cost (plan 3.26 PR 6)

use super::journal;
use crate::engine::journal::{Line, LineOp};
use crate::engine::resume::ELSEWHERE;
use crate::engine::{ClientId, Op, Origin, Past, Txn, TypedOp, Who};
use crate::fsys::FileSystem;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the history in a project folder.
pub const DIR: &str = "history";
/// The version of the header of a segment (`history`).
pub const VERSION: u32 = 1;
/// The session of the runs of the command line without a branch of git ([`run_session`]).
pub const RUN_SESSION: &str = "cli";

/// The first line of a segment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Header {
    history: u32,
    follows: Vec<Follow>,
}

/// A segment a segment follows: its name in the folder of the client, the length of what it
/// held then (whole lines, the header included) and the BLAKE3 hash of those bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    pub segment: String,
    pub bytes: u64,
    pub blake3: String,
}

/// A segment of the history as read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    /// The client, the name of its folder.
    pub client: String,
    /// The name of the file in the folder of the client.
    pub name: String,
    pub follows: Vec<Follow>,
    pub lines: Vec<Line>,
    /// The end of each line in the file (after its newline), for the lengths of [`Follow`].
    ends: Vec<u64>,
    /// The first line that cannot be read (from 1, the header is line 1), before a torn last line.
    pub error: Option<(usize, String)>,
}

/// What [`check`] finds wrong.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Broken {
    /// `by` follows `segment`, which is not there (`client/name`).
    Missing { segment: String, by: String },
    /// `by` follows `segment`, which no longer holds what it held then.
    Changed { segment: String, by: String },
    /// The first line of `segment` is no header.
    Header { segment: String },
    /// Line `line` of `segment` cannot be read.
    Line { segment: String, line: usize, message: String },
}

/// The path of the segment of `client`, `date` and `session` in the project folder.
pub fn segment_path(client: &str, date: &str, session: &str) -> String {
    format!("{DIR}/{}/{}-{}.{}", part(client), part(date), part(session), journal::SEGMENT_EXT)
}

/// A name a path can hold: letters, digits, `-`, `_` and `.` (not leading); others become `_`.
fn part(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect();
    match safe.trim_start_matches('.') {
        "" => "_".to_string(),
        s => s.to_string(),
    }
}

/// Appends the folded `lines` to the segments of their client, session and day, in the
/// order of their numbers; a line at or below the highest number its segment holds is there
/// already (a fold repeated after a crash) and is left out. A new segment gets its header
/// first ([`Header`]). Each segment written is flushed to the disk. Returns how many lines
/// were added; on an error some segments may be written, and a repeat adds the rest.
pub fn keep(fs: &dyn FileSystem, project_dir: &Path, lines: &[Line]) -> io::Result<usize> {
    let mut by_segment: BTreeMap<String, Vec<&Line>> = BTreeMap::new();
    for line in lines {
        by_segment.entry(segment_path(&line.client, line.date(), &line.session)).or_default().push(line);
    }
    let mut added = 0;
    for (rel, mut lines) in by_segment {
        lines.sort_by_key(|l| l.seq);
        lines.dedup_by_key(|l| l.seq);
        added += append(fs, project_dir, &rel, &lines)?;
    }
    Ok(added)
}

/// Appends `lines` (in order) to the segment `rel`, made with its header when missing.
fn append(fs: &dyn FileSystem, project_dir: &Path, rel: &str, lines: &[&Line]) -> io::Result<usize> {
    let path = project_dir.join(rel);
    let folder = path.parent().expect("a segment is in a folder").to_path_buf();
    let old = match fs.read(&path) {
        Ok(old) => Some(old),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    // A last line without its newline is from a crash: cut, so that the next line starts a line.
    let whole = old.as_deref().map(|b| &b[..complete_len(b)]).filter(|b| !b.is_empty());
    let after = whole.map_or(0, crate::engine::journal::max_seq);
    let fresh: Vec<&&Line> = lines.iter().filter(|l| l.seq > after).collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    let mut text = String::new();
    for line in &fresh {
        text.push_str(&line.encode().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?);
    }
    match whole {
        Some(whole) if Some(whole.len()) == old.as_ref().map(Vec::len) => fs.append(&path, text.as_bytes())?,
        Some(whole) => fs.write_atomic(&path, &[whole, text.as_bytes()].concat())?,
        None => {
            fs.create_dir_all(&folder)?;
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let header = Header { history: VERSION, follows: heads(fs, &folder, &name) };
            let header = serde_json::to_string(&header).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))? + "\n";
            fs.write_atomic(&path, (header + &text).as_bytes())?;
            flush_folder(fs, &folder);
            flush_folder(fs, &project_dir.join(DIR));
        }
    }
    fs.flush(&path)?;
    Ok(fresh.len())
}

fn flush_folder(fs: &dyn FileSystem, folder: &Path) {
    let _ = fs.flush(folder);
}

/// The length of the whole lines of `bytes`.
fn complete_len(bytes: &[u8]) -> usize {
    bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1)
}

/// The segments of the folder of a client that have lines no other segment follows, but
/// `name`: what a new segment `name` follows.
fn heads(fs: &dyn FileSystem, folder: &Path, name: &str) -> Vec<Follow> {
    let files: Vec<(String, Vec<u8>)> = segment_files(fs, folder).into_iter().filter(|(n, _)| n != name).filter_map(|(n, b)| Some((n, b.ok()?))).collect();
    let mut covered: HashMap<String, u64> = HashMap::new();
    for (_, bytes) in &files {
        for follow in header_of(bytes).map(|h| h.follows).unwrap_or_default() {
            let at = covered.entry(follow.segment).or_default();
            *at = (*at).max(follow.bytes);
        }
    }
    files
        .iter()
        .filter_map(|(n, bytes)| {
            let whole = &bytes[..complete_len(bytes)];
            (whole.len() as u64 > covered.get(n).copied().unwrap_or(0)).then(|| Follow { segment: n.clone(), bytes: whole.len() as u64, blake3: blake3::hash(whole).to_hex().to_string() })
        })
        .collect()
}

/// The header of a segment: its first line.
fn header_of(bytes: &[u8]) -> Option<Header> {
    let first = bytes.split(|b| *b == b'\n').next()?;
    serde_json::from_slice::<Header>(first.strip_suffix(b"\r").unwrap_or(first)).ok().filter(|h| h.history >= 1)
}

/// Whether `text` is a revision line of the library items ([`super::history::Line`]), or one a
/// sync copied from another folder.
fn is_library_line(text: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(text).is_ok_and(|v| v.get("library").is_some() || v.get("copied").is_some())
}

/// The segment files of a folder by name, sorted, each with its bytes or the error of reading it.
fn segment_files(fs: &dyn FileSystem, folder: &Path) -> Vec<(String, io::Result<Vec<u8>>)> {
    let mut files: Vec<(String, io::Result<Vec<u8>>)> = fs
        .list(folder)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.stat.is_dir && Path::new(&e.name).extension().is_some_and(|x| x == journal::SEGMENT_EXT))
        .map(|e| (e.name, fs.read(&e.path)))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// The segments of the history of `project_dir`, by client and name; none without a history.
/// A segment that cannot be read is left out ([`check`] names it as missing where one follows it).
pub fn read(fs: &dyn FileSystem, project_dir: &Path) -> Vec<Segment> {
    let mut clients: Vec<String> = fs.list(&project_dir.join(DIR)).unwrap_or_default().into_iter().filter(|e| e.stat.is_dir).map(|e| e.name).collect();
    clients.sort_by_cached_key(|c| (c.parse::<u64>().unwrap_or(u64::MAX), c.clone()));
    let mut out = Vec::new();
    for client in clients {
        for (name, bytes) in segment_files(fs, &project_dir.join(DIR).join(&client)) {
            if let Ok(bytes) = bytes {
                out.push(parse(&client, &name, &bytes));
            }
        }
    }
    out
}

/// A segment of its bytes.
fn parse(client: &str, name: &str, bytes: &[u8]) -> Segment {
    let mut segment = Segment { client: client.to_string(), name: name.to_string(), ..Segment::default() };
    let done = complete_len(bytes);
    let mut start = 0;
    for (n, piece) in bytes[..done].split_inclusive(|b| *b == b'\n').enumerate() {
        let end = start + piece.len();
        let text = piece.strip_suffix(b"\n").unwrap_or(piece);
        let text = text.strip_suffix(b"\r").unwrap_or(text);
        if n == 0 {
            match header_of(piece) {
                Some(header) => segment.follows = header.follows,
                // The revision lines of the library items (`store::history`, plan 3.13) have a segment of their own, read there.
                None if is_library_line(text) => return segment,
                None => segment.error = Some((1, "no header".to_string())),
            }
        } else if !text.iter().all(u8::is_ascii_whitespace) {
            match serde_json::from_slice::<Line>(text) {
                Ok(line) => {
                    segment.lines.push(line);
                    segment.ends.push(end as u64);
                }
                Err(e) => {
                    segment.error.get_or_insert((n + 1, e.to_string()));
                }
            }
        }
        start = end;
    }
    segment
}

impl Broken {
    /// The segment that is broken (`client/name`).
    pub fn segment(&self) -> &str {
        match self {
            Broken::Missing { segment, .. } | Broken::Changed { segment, .. } | Broken::Header { segment } | Broken::Line { segment, .. } => segment,
        }
    }
}

impl Segment {
    /// `client/name`.
    pub fn id(&self) -> String {
        format!("{}/{}", self.client, self.name)
    }

    /// How many lines end within the first `bytes` bytes.
    fn lines_within(&self, bytes: u64) -> usize {
        self.ends.partition_point(|&end| end <= bytes)
    }
}

/// What is wrong with the history of `project_dir`: segments that are missing or were
/// changed after another followed them, headers and lines that cannot be read. Empty for a
/// sound history (or none).
pub fn check(fs: &dyn FileSystem, project_dir: &Path) -> Vec<Broken> {
    let mut broken = Vec::new();
    let mut clients: Vec<String> = fs.list(&project_dir.join(DIR)).unwrap_or_default().into_iter().filter(|e| e.stat.is_dir).map(|e| e.name).collect();
    clients.sort();
    for client in clients {
        let folder = project_dir.join(DIR).join(&client);
        let files: BTreeMap<String, io::Result<Vec<u8>>> = segment_files(fs, &folder).into_iter().collect();
        for (name, bytes) in &files {
            let id = format!("{client}/{name}");
            let Ok(bytes) = bytes else { continue };
            let segment = parse(&client, name, bytes);
            match segment.error {
                Some((1, _)) => broken.push(Broken::Header { segment: id.clone() }),
                Some((line, message)) => broken.push(Broken::Line { segment: id.clone(), line, message }),
                None => {}
            }
            for follow in &segment.follows {
                let followed = format!("{client}/{}", follow.segment);
                let held = files.get(&follow.segment).and_then(|b| b.as_ref().ok());
                match held {
                    None => broken.push(Broken::Missing { segment: followed, by: id.clone() }),
                    Some(other) => {
                        let prefix = usize::try_from(follow.bytes).ok().and_then(|n| other.get(..n));
                        if prefix.is_none_or(|p| blake3::hash(p).to_hex().as_str() != follow.blake3) {
                            broken.push(Broken::Changed { segment: followed, by: id.clone() });
                        }
                    }
                }
            }
        }
    }
    broken
}

/// The lines of `segments` in the order they were made: a segment's lines after the lines of
/// the segments it follows that it saw, and lines of segments that do not follow each other
/// (two clients, two branches) in the order of their numbers. One writer gives all clients of
/// a session their numbers, so their lines come in the order the writer took them.
pub fn ordered(segments: &[Segment]) -> Vec<&Line> {
    let index: HashMap<(&str, &str), usize> = segments.iter().enumerate().map(|(i, s)| ((s.client.as_str(), s.name.as_str()), i)).collect();
    // Per segment: the segments it follows and how many of their lines it saw.
    let needs: Vec<Vec<(usize, usize)>> = segments
        .iter()
        .map(|s| s.follows.iter().filter_map(|f| index.get(&(s.client.as_str(), f.segment.as_str())).map(|&i| (i, segments[i].lines_within(f.bytes)))).collect())
        .collect();
    let mut next = vec![0usize; segments.len()];
    let total: usize = segments.iter().map(|s| s.lines.len()).sum();
    let mut out = Vec::with_capacity(total);
    while out.len() < total {
        let open = |i: &usize| next[*i] < segments[*i].lines.len();
        let key = |i: &usize| {
            let line = &segments[*i].lines[next[*i]];
            (line.seq, segments[*i].client.as_str(), segments[*i].name.as_str())
        };
        let ready = (0..segments.len()).filter(open).filter(|&i| needs[i].iter().all(|&(j, seen)| next[j] >= seen.min(segments[j].lines.len()))).min_by_key(key);
        // A cycle (never written so): the lowest number goes on.
        let Some(i) = ready.or_else(|| (0..segments.len()).filter(open).min_by_key(key)) else { break };
        out.push(&segments[i].lines[next[i]]);
        next[i] += 1;
    }
    out
}

/// The session of the runs of the command line in a project folder on the branch of git it
/// is checked out on: `cli`, or `cli-<branch>` (a branch whose name a path cannot hold gets a
/// part of its hash, so that two branches never share a segment).
pub fn run_session(branch: Option<&str>) -> String {
    match branch {
        None => RUN_SESSION.to_string(),
        Some(branch) => {
            let safe = part(branch);
            match safe == branch {
                true => format!("{RUN_SESSION}-{safe}"),
                false => format!("{RUN_SESSION}-{safe}-{}", &blake3::hash(branch.as_bytes()).to_hex()[..8]),
            }
        }
    }
}

/// The branch of git the folder `dir` is checked out on: the `HEAD` of the repository of the
/// nearest folder above with a `.git` (a folder, or a file naming it, as a worktree has);
/// none outside a repository or with a detached `HEAD`.
pub fn git_branch(fs: &dyn FileSystem, dir: &Path) -> Option<String> {
    let mut at = Some(dir);
    while let Some(folder) = at {
        let git = folder.join(".git");
        if let Ok(stat) = fs.stat(&git) {
            let git_dir = match stat.is_dir {
                true => git,
                false => {
                    let text = String::from_utf8(fs.read(&git).ok()?).ok()?;
                    let named = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
                    if named.is_absolute() { named } else { folder.join(named) }
                }
            };
            let head = String::from_utf8(fs.read(&git_dir.join("HEAD")).ok()?).ok()?;
            return head.trim().strip_prefix("ref:")?.trim().strip_prefix("refs/heads/").map(str::to_string);
        }
        at = folder.parent();
    }
    None
}

/// Keeps the transactions `txns` of a run of the command line, written to the files of
/// `project_dir` already, in the run's segment of today (`session` of [`run_session`]):
/// numbered after the journal and that segment. A run keeps no journal, so with no line of
/// the journal waiting to be folded the number is recorded as folded (`journal/seq.json`),
/// and a later writer goes on after it. The lines name `author` as who made them. Returns
/// how many lines were added.
/// shortcut: an editor that has the folder open counts on its own (plan 3.26 PR 5)
pub fn record_run(fs: &dyn FileSystem, project_dir: &Path, client: u16, session: &str, author: &str, txns: &[Txn], now_ms: u64) -> io::Result<usize> {
    if txns.is_empty() {
        return Ok(0);
    }
    let folded = journal::folded_seq(fs, project_dir)?;
    let last = journal::last_seq(fs, project_dir)?;
    let today = crate::engine::journal::utc_time(now_ms);
    let rel = segment_path(&client.to_string(), &today[..10], session);
    let before = fs.read(&project_dir.join(&rel)).map_or(0, |b| crate::engine::journal::max_seq(&b));
    let start = last.max(before);
    let lines: Vec<Line> = txns.iter().enumerate().map(|(i, txn)| Line::at(start + 1 + i as u64, client, session, txn, now_ms).by(author)).collect();
    let added = keep(fs, project_dir, &lines)?;
    if folded == last {
        journal::write_seq(fs, project_dir, start + txns.len() as u64)?;
    }
    Ok(added)
}

/// How many lines of its own client [`past`] reads back at least: twice the undo steps, for the
/// undos and redos among them.
const RECENT_LINES: usize = 2 * crate::history::MAX_STEPS;

/// The steps of the history and the journal of `project_dir` as undo reads them after a reopen
/// or a takeover ([`crate::engine::Engine::resume`]), oldest first: the lines of the history in
/// their order ([`ordered`]), then the lines of the journal it lacks, but those of a program that
/// has the folder open now (they are not in the files). Only the history of the newest days is
/// read ([`recent`]): undo reaches no further back. The lines of a session that runs now (another
/// window of this computer) are another client's: its steps are its own to undo. `own` is the
/// client number of the session, `me` its id in the engine.
/// shortcut: reads the lines of the newest days; the index of the open cache (3.27) when long days are seen
pub fn past(fs: &dyn FileSystem, project_dir: &Path, own: u16, me: ClientId) -> Vec<Past> {
    let own = own.to_string();
    let (segments, cut) = recent(fs, project_dir, &own, RECENT_LINES);
    let kept = ordered(&segments);
    let seen: HashSet<(&str, &str, u64)> = kept.iter().map(|l| (l.client.as_str(), l.session.as_str(), l.seq)).collect();
    // A journal line older than the lines read may be one of them left out (a segment the fold kept but did not remove).
    let floor = if cut { kept.iter().map(|l| l.seq).min().unwrap_or(0) } else { 0 };
    let journal = journal::segments(fs, project_dir).unwrap_or_default();
    let mut waiting: Vec<&Line> = journal
        .segments
        .iter()
        .filter(|s| !journal::is_live(fs, project_dir, &s.name))
        .flat_map(|s| &s.lines)
        .filter(|l| l.seq > floor && !seen.contains(&(l.client.as_str(), l.session.as_str(), l.seq)))
        .collect();
    waiting.sort_by_key(|l| l.seq);
    let running = running(fs, project_dir);
    let live = |l: &Line| running.iter().any(|(client, session)| *client == l.client && *session == l.session);
    kept.into_iter().chain(waiting).map(|l| past_of(l, &own, live(l), me)).collect()
}

/// The segments of the history of `project_dir` of the newest days, back to the day by which the
/// client `own` has `want` lines, and whether older ones were left out. A day is read whole (the
/// name of a segment starts with it), so every line left out is older than the lines read.
fn recent(fs: &dyn FileSystem, project_dir: &Path, own: &str, want: usize) -> (Vec<Segment>, bool) {
    let root = project_dir.join(DIR);
    let mut files: Vec<(String, String, PathBuf)> = Vec::new();
    for client in fs.list(&root).unwrap_or_default().into_iter().filter(|e| e.stat.is_dir) {
        for e in fs.list(&root.join(&client.name)).unwrap_or_default() {
            if !e.stat.is_dir && Path::new(&e.name).extension().is_some_and(|x| x == journal::SEGMENT_EXT) {
                files.push((client.name.clone(), e.name, e.path));
            }
        }
    }
    // Newest day first.
    files.sort_by(|a, b| b.1.get(..10).cmp(&a.1.get(..10)).then_with(|| (&a.0, &a.1).cmp(&(&b.0, &b.1))));
    let mut out = Vec::new();
    let mut lines = 0;
    let mut day: Option<&str> = None;
    for (client, name, path) in &files {
        if lines >= want && name.get(..10) != day {
            return (out, true);
        }
        day = name.get(..10);
        let Ok(bytes) = fs.read(path) else { continue };
        let segment = parse(client, name, &bytes);
        if *client == own {
            lines += segment.lines.len();
        }
        out.push(segment);
    }
    (out, false)
}

/// The sessions that run now ([`journal::is_live`]): client and session of each lock of the
/// journal a program holds.
fn running(fs: &dyn FileSystem, project_dir: &Path) -> Vec<(String, String)> {
    let suffix = format!(".{}", journal::LIVE_EXT);
    let entries = fs.list(&project_dir.join(journal::DIR)).unwrap_or_default();
    entries
        .into_iter()
        .filter(|e| !e.stat.is_dir)
        .filter_map(|e| {
            let (client, session) = e.name.strip_suffix(suffix.as_str())?.split_once('-')?;
            fs.is_held(&e.path).then(|| (client.to_string(), session.to_string()))
        })
        .collect()
}

/// A line as a step: an undo or redo by its command, a change of typed ops, or a barrier (fields
/// set whole, a project replaced: no values to take back). `live`: the line is of a session that
/// runs now.
fn past_of(line: &Line, own: &str, live: bool, me: ClientId) -> Past {
    let by = match line.client.parse::<u64>() {
        _ if line.client == own && !live => me,
        Ok(n) if n == me.0 || line.client == own => ClientId(n + ELSEWHERE),
        Ok(n) => ClientId(n),
        Err(_) => ClientId(u64::MAX),
    };
    let who = Who { author: line.author.clone(), time: line.time.clone() };
    match line.command.as_str() {
        "undo" => Past::Undo(by, line.ops.len()),
        "redo" => Past::Redo(by, line.ops.len(), who),
        // A line of a newer format, or one that names a device by id (roadmap 2.2b PR 5), which only the replay names by tag.
        _ if line.v > crate::engine::journal::VERSION || line.ops.iter().any(|op| matches!(op, LineOp::Typed(t) if t.names_device_by_id())) => Past::Barrier,
        command => {
            let ops: Option<Vec<Op>> = line.ops.iter().map(|op| if let LineOp::Typed(t) = op { Some(Op::Typed(t.clone())) } else { None }).collect();
            match ops {
                Some(ops) => Past::Do(Txn::new(by, line.front_end, command, 0, ops), who),
                None => Past::Barrier,
            }
        }
    }
}

/// A query of the history ([`query`]): a line is answered when every filter set holds.
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// An op of the line touches the object of this ID (`TypedOp::objects`, the ID of a device).
    pub object: Option<u64>,
    pub client: Option<String>,
    pub session: Option<String>,
    pub author: Option<String>,
    pub front_end: Option<Origin>,
    pub command: Option<String>,
    /// From this time on (UTC, `2026-12-03` or `2026-12-03T14:05`).
    pub since: Option<String>,
    /// Up to this time, its last moment included (UTC, as `since`).
    pub until: Option<String>,
    /// The latest lines that match, at most this many; 0: all.
    pub limit: usize,
}

impl Query {
    fn matches(&self, line: &Line, devices: &[Option<u64>]) -> bool {
        let is = |want: &Option<String>, have: &str| want.as_deref().is_none_or(|w| w == have);
        is(&self.client, &line.client)
            && is(&self.session, &line.session)
            && is(&self.author, &line.author)
            && is(&self.command, &line.command)
            && self.front_end.is_none_or(|f| f == line.front_end)
            && self.since.as_deref().is_none_or(|s| line.time.as_str() >= s)
            && self.until.as_deref().is_none_or(|u| line.time.get(..u.len()).unwrap_or(&line.time) <= u)
            && self.object.is_none_or(|id| line.ops.iter().zip(devices).any(|(op, device)| touches(op, id) || *device == Some(id)))
    }
}

/// The device id of each op of `line` that sets a device row, none for the others: the op's own
/// (line version 2), else the id an op of the line gives, takes or moves to its tag, else the id the
/// lines before bound to it (`ids`, tag to id). Then follows the ids of the line in `ids`. So a row
/// op of a line of version 1, which has the tag only, is answered by the id of its device too.
/// shortcut: a device bound before the first line of the history stays unknown to version 1 lines;
/// read `names` of the project at the first segment if that is asked for.
fn device_ids(line: &Line, ids: &mut HashMap<String, u64>) -> Vec<Option<u64>> {
    let of_line = |tag: &String| {
        line.ops.iter().find_map(|o| match o {
            LineOp::Typed(TypedOp::DeviceId { tag: t, before, after }) if t == tag => before.or(*after),
            LineOp::Typed(TypedOp::RenameDevice { id, after, .. }) if after == tag => Some(*id),
            _ => None,
        })
    };
    let devices = line
        .ops
        .iter()
        .map(|op| match op {
            LineOp::Typed(TypedOp::Device { tag, id, .. }) => id.or_else(|| of_line(tag)).or_else(|| ids.get(tag).copied()),
            _ => None,
        })
        .collect();
    for op in &line.ops {
        match op {
            LineOp::Typed(TypedOp::DeviceId { tag, after: Some(id), .. }) => {
                ids.insert(tag.clone(), *id);
            }
            LineOp::Typed(TypedOp::DeviceId { tag, after: None, .. }) => {
                ids.remove(tag);
            }
            LineOp::Typed(TypedOp::RenameDevice { id, before, after }) => {
                ids.remove(before);
                ids.insert(after.clone(), *id);
            }
            _ => {}
        }
    }
    devices
}

/// Whether `op` touches the object `id`.
fn touches(op: &LineOp, id: u64) -> bool {
    let LineOp::Typed(t) = op else { return false };
    match t {
        TypedOp::RenameDevice { id: device, .. } => *device == id,
        TypedOp::DeviceId { before, after, .. } | TypedOp::ForeignKey { before, after, .. } => [before, after].contains(&&Some(id)),
        t => t.objects().contains(&id),
    }
}

/// An op as the answer of [`query`] gives it: whole when small, else its kind and the objects
/// it touches (a created, deleted or replaced object, a device row, a field of the project).
fn op_json(op: &LineOp, device: Option<u64>) -> serde_json::Value {
    let LineOp::Typed(t) = op else { return serde_json::to_value(op).unwrap_or_default() };
    let (kind, about) = match t {
        TypedOp::Create { .. } => ("create", serde_json::Value::Null),
        TypedOp::Delete { .. } => ("delete", serde_json::Value::Null),
        TypedOp::Update { .. } => ("update", serde_json::Value::Null),
        TypedOp::Device { tag, .. } => ("device", tag.as_str().into()),
        TypedOp::PartRow { at, .. } => ("part_row", (*at).into()),
        TypedOp::SetField { after, .. } => ("set_field", after.name().into()),
        small => return serde_json::to_value(small).unwrap_or_default(),
    };
    let objects: Vec<u64> = t.objects().into_iter().chain(device).collect();
    serde_json::json!({ kind: { "objects": objects, "of": about } })
}

/// The answer of the tool `project_history` on the history of `project_dir`: the lines that
/// match `q` in the order they were made ([`ordered`]), how many matched, and what [`check`]
/// finds wrong with the segments.
pub fn query(fs: &dyn FileSystem, project_dir: &Path, q: &Query) -> serde_json::Value {
    let segments = read(fs, project_dir);
    let mut ids = HashMap::new();
    let matched: Vec<(&Line, Vec<Option<u64>>)> = ordered(&segments)
        .into_iter()
        .filter_map(|l| {
            let devices = device_ids(l, &mut ids);
            q.matches(l, &devices).then_some((l, devices))
        })
        .collect();
    let skip = if q.limit == 0 { 0 } else { matched.len().saturating_sub(q.limit) };
    let lines: Vec<serde_json::Value> = matched[skip..]
        .iter()
        .map(|(l, devices)| {
            serde_json::json!({
                "seq": l.seq, "client": l.client, "session": l.session, "time": l.time,
                "front_end": l.front_end, "author": l.author, "command": l.command, "ops": l.ops.iter().zip(devices).map(|(op, device)| op_json(op, *device)).collect::<Vec<_>>(),
            })
        })
        .collect();
    serde_json::json!({ "lines": lines, "matched": matched.len(), "broken": check(fs, project_dir) })
}

#[cfg(test)]
mod tests;
