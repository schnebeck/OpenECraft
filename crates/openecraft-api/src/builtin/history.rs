//! The history of a project folder (roadmap 3.15): the tool `project_history`, which the
//! command line, the MCP server and the editor's host offer for a project in a folder and
//! answer alike (`openecraft_core::store::journal_history::query`).

use super::library::FolderTool;
use crate::params::{optional, optional_values, Args, Kind};
use openecraft_core::fsys::FileSystem;
use openecraft_core::store::journal_history::{self, Query};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::Value;
use std::path::Path;

/// The lines a query answers when it names no limit.
pub const DEFAULT_LIMIT: usize = 200;

/// The query of the operations kept in the history of the project folder (3.15).
pub const QUERY: FolderTool = FolderTool {
    name: "project_history",
    help: tr_const!("Shows the operations kept in the history of a project folder in the order they were made: the time, client, session, front end, author and command of each change with its operations, filtered by object, client, session, author, front end, command and time; segments that are missing or were changed are named in broken"),
    params: &[
        optional("object", Kind::Int, tr_const!("Only the changes that touch the object of this ID")),
        optional("client", Kind::Str, tr_const!("Only the changes of this client number")),
        optional("session", Kind::Str, tr_const!("Only the changes of this editing session")),
        optional("author", Kind::Str, tr_const!("Only the changes of this author (the identity set in the editor or --author of the command line)")),
        optional_values("front_end", tr_const!("Only the changes made with this front end"), &["editor", "cli", "mcp", "plugin", "import"]),
        optional("command", Kind::Str, tr_const!("Only the changes of this command")),
        optional("since", Kind::Str, tr_const!("Only the changes from this time on (UTC, e.g. 2026-12-03 or 2026-12-03T14:05)")),
        optional("until", Kind::Str, tr_const!("Only the changes up to this time, its end included (UTC, as since)")),
        optional("limit", Kind::Int, tr_const!("The latest changes that match, at most this many (200 when left out, 0 for all)")),
    ],
};

/// The answer of [`QUERY`] on the history of the project folder `dir` on the file system `fs`.
pub fn query(fs: &dyn FileSystem, dir: &Path, a: &Args) -> Result<Value, String> {
    let text = |name: &str| a.str(name).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let front_end = text("front_end").map(|f| serde_json::from_value(Value::String(f.clone())).map_err(|_| tr_fmt!("Unknown front end: {}", f))).transpose()?;
    let q = Query {
        object: a.int("object").map(|id| id.max(0) as u64),
        client: text("client"),
        session: text("session"),
        author: text("author"),
        front_end,
        command: text("command"),
        since: text("since"),
        until: text("until"),
        limit: a.int("limit").map_or(DEFAULT_LIMIT, |n| n.max(0) as usize),
    };
    Ok(journal_history::query(fs, dir, &q))
}

#[cfg(test)]
mod tests;
