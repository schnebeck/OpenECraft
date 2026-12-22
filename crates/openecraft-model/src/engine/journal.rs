//! The lines of the operation journal (roadmap 3.26, `docs/roadmap/plans/3-26-operation-journal.md`):
//! one transaction per line, JSON, with the sequence number of the writer, the client and the
//! editing session. Ops that hold whole top-level fields ([`Op::Rebase`],
//! [`TypedOp::is_whole_objects`]) are written as the names of the fields they changed only.
//! The writer that appends them is `openecraft_core::store::journal`.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::object::TypedOp;
use super::op::Op;
use super::txn::{Origin, Txn};

/// The version of the line format (`v`) this version writes. Version 2 gives a device row op the
/// id of its device beside the tag (roadmap 2.2b PR 5, `TypedOp::Device`); version 1 has the tag only.
pub const VERSION: u32 = 2;

/// The newest version of the line format this version reads; a line of a newer one is refused
/// (an error when read). Version 2 may also name a device by its id where version 1 has its tag
/// (`object::device_key`).
pub const READ_VERSION: u32 = 2;

/// One transaction of the journal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub v: u32,
    /// The writer's own sequence number, never restarted (not the undo log's number).
    pub seq: u64,
    /// The client number of the working copy (`Project::client`).
    pub client: String,
    /// The editing session that wrote the line.
    pub session: String,
    /// UTC, `2026-12-03T14:05:09.120Z`.
    pub time: String,
    pub front_end: Origin,
    /// Who made the change: the identity of the editor or `--author` of the command line
    /// (roadmap 3.15). Left out when empty: lines written before it read, readers before it skip it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    pub command: String,
    pub ops: Vec<LineOp>,
}

/// An op of a line: a typed op with its values, or the names of the whole fields an op set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineOp {
    Typed(TypedOp),
    ReplaceProject,
    /// The top-level fields an op set whole, without their values (a fold writes their files).
    Fields(Vec<String>),
}

impl LineOp {
    pub fn of(op: &Op) -> LineOp {
        match op {
            Op::Typed(t @ TypedOp::SetField { after, .. }) if t.is_whole_objects() => LineOp::Fields(vec![after.name().to_string()]),
            Op::Typed(t) => LineOp::Typed(t.clone()),
            Op::Rebase(patch) => LineOp::Fields(patch.changes.iter().map(|c| c.field().to_string()).collect()),
            Op::ReplaceProject => LineOp::ReplaceProject,
        }
    }
}

impl Line {
    /// The line of `txn` with the sequence number `seq`, written by `client` in `session` at
    /// the time `time_ms` (milliseconds since 1970, UTC).
    pub fn at(seq: u64, client: u16, session: &str, txn: &Txn, time_ms: u64) -> Line {
        Line {
            v: VERSION,
            seq,
            client: client.to_string(),
            session: session.to_string(),
            time: utc_time(time_ms),
            front_end: txn.origin,
            author: String::new(),
            command: txn.command.clone(),
            ops: txn.ops.iter().map(LineOp::of).collect(),
        }
    }

    /// The line as JSON with its newline. Panics for an op with a page whose drawing cannot be
    /// read: what is written goes through [`Line::encode`].
    pub fn to_json(&self) -> String {
        self.json().expect("a line is plain data")
    }

    fn json(&self) -> Result<String, String> {
        serde_json::to_string(self).map(|json| json + "\n").map_err(|e| e.to_string())
    }

    /// [`Line::to_json`], or an error when the text would not read back to the same text:
    /// JSON has no numbers that are not finite (written as `null`), so a line holding one in
    /// a number field is refused; so is one with a page whose drawing cannot be read
    /// (`Page::graphics_checked`).
    pub fn encode(&self) -> Result<String, String> {
        let json = self.json()?;
        match serde_json::from_str::<Line>(&json) {
            Ok(back) if back.json().as_ref() == Ok(&json) => Ok(json),
            Ok(_) => Err(format!("line {} does not read back as written", self.seq)),
            Err(e) => Err(format!("line {} does not read back: {e}", self.seq)),
        }
    }

    /// The line naming `author` as who made it.
    pub fn by(mut self, author: &str) -> Line {
        self.author = author.to_string();
        self
    }

    /// The day of the line, `YYYY-MM-DD` (UTC).
    pub fn date(&self) -> &str {
        self.time.get(..10).unwrap_or(&self.time)
    }
}

/// `2026-12-03T14:05:09.120Z` of milliseconds since 1970 (UTC).
pub fn utc_time(ms: u64) -> String {
    let secs = ms / 1000;
    let day = secs % 86_400;
    format!("{}T{:02}:{:02}:{:02}.{:03}Z", openecraft_parts::date_from_unix(secs), day / 3600, day % 3600 / 60, day % 60, ms % 1000)
}

/// A line of a segment that cannot be read: its number (from 1) and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineError {
    pub line: usize,
    pub message: String,
}

/// What a segment holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    /// The lines that can be read, in the order of the segment.
    pub lines: Vec<Line>,
    /// The first line that cannot be read, before a torn last line.
    pub error: Option<LineError>,
    /// The highest sequence number of every line but a torn last one, lines that cannot be
    /// read in full included (a newer format, an op this version does not know): a writer
    /// goes on after it, so that no number is given twice.
    pub max_seq: u64,
}

/// The lines of a segment. Only a last line without its newline, or one that is not JSON,
/// is from a crash and is left out without an error; any other line that cannot be read
/// (not JSON before the end, a newer format, an unknown op) is the error. Empty lines are
/// skipped. A line is parsed once; only one that cannot be read is looked at again for its
/// number and version.
pub fn lines(bytes: &[u8]) -> Read {
    let mut read = Read::default();
    for (n, text, is_last) in complete(bytes) {
        let message = match serde_json::from_slice::<Line>(text) {
            Ok(line) => {
                read.max_seq = read.max_seq.max(line.seq);
                if line.v <= READ_VERSION {
                    read.lines.push(line);
                    continue;
                }
                newer(line.v)
            }
            Err(e) => match serde_json::from_slice::<Head>(text) {
                Ok(head) => {
                    read.max_seq = read.max_seq.max(head.seq.unwrap_or(0));
                    head.v.filter(|v| *v > READ_VERSION).map_or_else(|| e.to_string(), newer)
                }
                Err(_) if is_last && serde_json::from_slice::<IgnoredAny>(text).is_err() => break,
                Err(_) => e.to_string(),
            },
        };
        read.error.get_or_insert(LineError { line: n, message });
    }
    read
}

/// The highest sequence number of a segment as [`lines`] counts it, without reading the ops.
pub fn max_seq(bytes: &[u8]) -> u64 {
    complete(bytes).filter_map(|(_, text, _)| serde_json::from_slice::<Head>(text).ok()?.seq).max().unwrap_or(0)
}

/// The number and version of a line, whatever else it holds.
#[derive(Deserialize)]
struct Head {
    #[serde(default)]
    seq: Option<u64>,
    #[serde(default)]
    v: Option<u32>,
}

fn newer(v: u32) -> String {
    format!("line format {v} is newer than {READ_VERSION}")
}

/// The lines of a segment that are not empty and have their newline: number (from 1), text
/// without the line end, and whether it is the last of them.
fn complete(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8], bool)> {
    // A last piece without its newline was not finished: torn.
    let done = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1);
    let parts: Vec<(usize, &[u8])> = bytes[..done]
        .split(|b| *b == b'\n')
        .enumerate()
        .map(|(i, p)| (i + 1, p.strip_suffix(b"\r").unwrap_or(p)))
        .filter(|(_, p)| !p.iter().all(u8::is_ascii_whitespace))
        .collect();
    let count = parts.len();
    parts.into_iter().enumerate().map(move |(i, (n, p))| (n, p, i + 1 == count))
}

#[cfg(test)]
mod tests;
