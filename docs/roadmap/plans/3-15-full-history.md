# Plan 3.15: Full history

Roadmap item [3.15](../phase-3-project-file.md#3-15) (full history: history queries, undo across sessions, clean-up
command, exports without history). Design: [operations.md](../../architecture/operations.md#undo-across-sessions),
[D-R4](../decisions.md#d-r4) and the history of [plan 3.26](3-26-operation-journal.md#history). Cited code is `master`
at `2c1025d58`. Takes over the follow-up of 2.40 in #1131 (undo refusal on the saved history, user names, "undo the
rest").

## Done-when (roadmap)

A tampered segment fails the hash chain, two branches that both edited merge their history without a conflict, a
client undoes its own last change after reopening and after a takeover, an undo is refused with the reason when
another client changed that property since, a property both sides of a merge changed is not undone across it,
history queries answer on CLI and MCP, and an export carries no history.

## Current state (`master`)

- **Segments, chain and merge: built** by 3.26 PR 4 (#907) in `crates/openecraft-core/src/store/journal_history.rs`:
  `keep` appends the folded journal lines to `history/<client>/<YYYY-MM-DD>-<session>.jsonl`, each segment starts
  with a header naming the segments it follows with length and BLAKE3 hash; `check` finds missing and changed
  segments and unreadable lines; `ordered` rebuilds the order of all clients; `record_run` keeps the runs of the
  command line per client, day and branch. Tests cover a tampered segment and a git merge of two branches without a
  conflict (`journal_history/tests.rs`). Nothing outside tests called `read`, `ordered` or `check`.
- **Lines** (`engine::journal::Line`): sequence number, client, session, time (UTC), front end, author (PR 2), command
  and the ops. Before PR 2 they had **no author**; the revision lines of the library items (`store::history`, 3.13) carry one.
- **Undo** is the session log (`engine::Log`); the refusal over another client's later write is `engine::writes::Writers`,
  in memory and cleared on `rebase` (#1131).
- **Archives** (`ProjectFolder::archive_with`, `backup_archive`) always take `history/`; `archive_copy` and
  `copy_beside_project` take a `history` flag for copies, `ArchiveOptions` has none.
- **Clean-up**: `compress_project` (plugin `management`) removes unused data; nothing prunes `history/`.

## PRs

1. **History queries** (merged, #1287). `journal_history::query` answers the ordered lines filtered by object, client,
   session, front end, command and time, latest `limit` of them, with `check`'s findings; the tool
   `project_history` (`openecraft_api::builtin::history::QUERY`, a `FolderTool` as `library_history`) on the
   command line, the MCP server and the editor's MCP endpoint; `check` of a project folder warns of a broken chain.
   *Done when:* the query answers by object, client, front end, command and time on the command line and through the
   editor's host with the same answer, and a tampered segment is named by the answer and by `check`, in tests.
2. **Author on every line** (merged, #1411). `Line` gains `author` (left out when empty, so older lines read and older readers skip
   it), set from the identity of the editor and `--author` of the command line as the library revision lines are;
   `project_history --author`. *Done when:* a change of the editor and of a run names its author in the history, and
   a segment of the version before reads, in tests.
3. **Undo across sessions** ([D-R4](../decisions.md#d-r4)): the undo stack of a client rebuilt from its own groups in
   the history after a reopen or a takeover (an undo is a group marked as the undo of another); the refusal reads the
   lines after the group for the properties it wrote and names author and time of the later write; lines that came
   with a git merge are a barrier for properties both sides changed. `Writers` stays only as the in-session cache.
   "Undo the rest" gets its editor choice and command line flag (#1131). *Done when:* a client undoes its own last
   change after reopening and after a takeover, an undo is refused with the reason when another client changed that
   property since, and a property both sides of a merge changed is not undone across it, in tests.
   Split in two:
   - **3a** (this PR): `journal_history::past` reads the lines of the history in their order, then the lines of the
     journal it lacks (not those of a program that has the folder open), of the newest days only, as steps
     (`engine::Past`; the lines of a session that runs now are another client's): an undo line
     takes back the newest steps of its client up to its number of ops (steps joined into one), a redo applies them
     again, a line of fields set whole or a replaced project is a barrier. `Engine::resume` rebuilds the undo stack
     of the session's client from them, within the undo limit, and the writes of all clients (`Writers::record_by`,
     with author and time); `Session` does it on opening a folder. The notice of a refused undo names the author
     and the time of the later write. An undo of a step the files no longer hold is refused with its notice and
     drops the stack. The groups are found by replaying undo and redo, not by a mark on the line.
   - **3b**: the merge barrier, "undo the rest" in the editor and on the command line, the command line's own
     runs resumed, `Writers` only as the cache of the session.
4. **Clean-up command** `clean_history`: drops the segments before a date into a new base segment that names the
   hash of what it replaced, as one step that `check` accepts; undo before the cut is refused with that reason;
   `--dry_run` lists what would go. *Done when:* a cleaned history passes `check`, is smaller, and its queries still
   answer the lines after the cut, in tests.
5. **Exports without history.** `ArchiveOptions::history` (default true) and `archive_project --no_history`, a check
   box in the editor's archive dialog; `.oecz` archives carry `history/` by default. *Done when:* an archive made
   without history holds no `history/` file and opens, and one made by default holds all of it, in tests.

Each PR adds its texts in four languages, the tools' docs in `docs/command-line.md` and its translations, and a
`changelog.d` fragment.

## Risks

- PR 3 needs an index from object to history lines to stay fast on long histories (operations.md names the open
  cache of 3.27); without it the refusal reads the lines after the group, which is linear in their number.
- PR 4 rewrites committed files: a branch that still follows a dropped segment fails `check` until it merges the
  clean-up. The base segment keeps the hashes so that the failure names the clean-up as the reason.
