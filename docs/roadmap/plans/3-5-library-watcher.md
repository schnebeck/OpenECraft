# Plan 3.5: The engine watches the library folder

Roadmap item [3.5](../phase-3-project-file.md#3-5) (the engine watches the project's library folder and applies
changed item files as operations; company libraries offer updates with a diff). Design:
[storage.md](../../architecture/storage.md#storage) ("One readable JSON file per item": "The engine watches the
folder", "Master libraries", "Hash and date together"). Needs 3.4 (library folders, merged) and 2.3 (operations,
merged). Cited code is `master` at `555e23083`. Status: PR 1 (#1197) and PR 2 (#1275) merged; PR 3 in review.

## Goal and done-when

1. **Edited item file.** Changing, adding or removing a file below `library/general/` of an open project folder with
   another program (a text editor, a copy, `git checkout`) changes the open project as one undo step named
   `library_files`; the editor tells which items changed. Undo restores the project, and the fold that writes the
   restored item back is not seen as a change again (PR 1).
2. **Invalid file.** A file that is no library item of its kind folder, or one the project cannot read, is reported
   once and not applied; the folder keeps it as the other program left it (PR 1).
3. **Company update with a diff.** An item of a master library newer than the project's copy is offered with a diff
   of the item (field by field) before it is taken; the take is one undo step (PR 2).
4. **On request, command line and MCP.** The check runs on request in the editor and as the tool
   `apply_library_files` of the command line and MCP (PR 3).

## Current state (`master`)

- **Item files** `crates/openecraft-core/src/storage/library.rs`: `is_file` (179) names the files this version reads,
  `item_of_file` (902) reads the envelope of one, `with_files` (1040) gives the project with its library files
  changed by a closure, read back as an open reads them, only the kinds named taken.
- **Library sync** `crates/openecraft-core/src/store/library_sync.rs` (3.13 PR 4): `plan` (145) classifies the items
  of another folder by hash and history chain (`Case`), `apply` (227) takes chosen rows through `with_files`,
  `side_of` (312) reads a folder's items, history and file times. The editor's dialog
  `crates/openecraft-panes/src/app/library_sync_ui.rs` takes them as one undo step `sync_library`
  (`edit_copy`, `openecraft-panes/src/app.rs:401`); the tool is `cli/src/tools/library.rs`. No diff of an item.
- **What the process wrote** `crates/openecraft-core/src/store/layout.rs`: `SEEN` (118) keeps, per file system and
  manifest, the stamp (size, times, BLAKE3) of every file the process read or wrote (`hash_disk` 2093,
  `remember` 2062). A save writes only files that still hold what was seen; others are kept and counted as
  `Saved::foreign`, which the editor reports (`openecraft/src/app.rs:1245`, `tell_session_notes`).
- **File system** `crates/openecraft-base/src/fsys.rs`: `FileSystem` (63) has `list` with `Stat` (size, modified,
  changed, inode), `read`, `write`, `remove_file`; `MemoryFs` (400) moves its clock on every write; `mirror.rs` is
  the OPFS mirror of the browser, written only by this app. No file notifications anywhere; no `notify` crate in
  `Cargo.lock`.
- **Session** `crates/openecraft-session/src/session.rs`: `stored_at` / `stored` name the folder of the project,
  `edit_ops` (1601) applies ops as one named undo step (the fold of a folder follows in `commit_checked`), `fold`
  (1384) commits the touched files through `ProjectFolderStore::commit_folded`; `on_own_file_system` (956) is true
  for the browser's folder.
- **Editor loop** `openecraft/src/app.rs` `commit_frame` (1513): commits, folds when due, asks for a repaint when a
  fold is due, tells the notes. Background jobs (`openecraft-jobs`, `openecraft-canvas` `jobs`) run computations,
  not file polling.

## Design decisions

1. **Polling through `fsys`, no `notify` crate.** A look lists `library/` and compares stats; a file whose size or
   times changed since the last look is read and its BLAKE3 hash compared with `SEEN`. Reasons: storage.md already
   asks for hash comparisons because notifications are unreliable on network shares; `notify` adds a platform
   dependency tree for desktop only; polling through `FileSystem` runs on `MemoryFs` in tests and on any later
   file system. Cost: one listing of `library/` every 2 s and a read of the files whose stat changed (none when
   idle; a project of 2,000 items lists in a few ms).
2. **Own writes by hash, not by time.** A file is a change only when its content differs from what the process last
   read or wrote (`SEEN`), so the folds of the editor never trigger, also when they rewrite a file in its canonical
   form, and a write within the same time step as the last look is still seen by its hash at the next stat change.
   A file applied is marked seen before the step (`library_watch::see`), so the fold of the step writes over it
   instead of keeping it as another program's; a step refused forgets it again, so the next save keeps the file.
3. **Debounce.** The editor looks every 2 s (`LIBRARY_POLL`) and only on frames that may commit (no text input,
   no open gesture: `has_open_ops`). A file written in several steps by an editor is seen at most once per look;
   a half-written file is invalid, reported once and applied at the next look that finds it whole (its stat
   changed). No extra delay is added.
4. **Web.** The browser's folder (OPFS) is written only by this app, so the editor does not look there
   (`on_own_file_system`); the core works on any `FileSystem`, so its tests run on `MemoryFs`. No
   `cfg(target_arch)` is needed.
5. **One step per look.** All valid changes of a look become one undo step `library_files` (origin editor), made from
   `engine::diff` of the project before and after `with_files`, with `follow_library_ids` as every edit of a copy.
   The history of the folder (3.13) records the step's items under that command.
6. **Conflict with an edit in the editor.** A folder is saved per operation, so an edit not yet folded is the only
   unsaved state. The newer change wins: the file changed after the edit of its item replaces it, and the edit is
   one undo away; the notification names the items. A change while a gesture is open waits for its end.
7. **Removed files** remove their items (one undo step, like any change); checks then report what referred to them.
   A removal of an item still used is not refused: the file system is the truth of the library, and undo brings it
   back.
8. **Invalid files** (not JSON, no envelope, kind not that of the folder, or `with_files` refusing it) are reported
   and left out; the others of the look are applied (each file tried alone when the whole set fails). They are not
   marked seen, so the next save does not overwrite them.
9. **Only `library/general/`** (`library::is_file`): other standards, pictures beside an item and files of other
   versions are not watched (3.4 later slices).
10. **Company libraries (PR 2)** reuse the sync rule of 3.13 (`library_sync::plan`): the project's list of standards
    names a master folder; the editor looks at it on open and on request (not every 2 s: shares), and rows
    `SourceNewer` are offered in the *Synchronize library* dialog with a diff of the item (JSON field paths with old
    and new value), never applied without the dialog. "Applied automatically" per library is a setting of 3.8.

## Pull requests

| PR | Content | Tests |
| --- | --- | --- |
| 1 | `store::library_watch` (core): `Watch::scan`, `apply`, `see`; `layout::seen_library` / `see_library` over `SEEN`; `Session::poll_library` (one undo step `library_files`); the editor looks every 2 s in `commit_frame` and tells what was applied or refused; storage.md, changelog | Core on `MemoryFs`: changed file read once, own commit no change, invalid file reported once, valid beside invalid applied, removed file removes the item. Session on `MemoryFs`: one undo step, undo restores and the fold back is no change, editor edit does not come back, invalid file kept on disk through a fold, removal undone |
| 2 | Company update with a diff: `library_sync::diff` (field paths of two items), diff pane in the *Synchronize library* dialog, master folder of a standard in the project settings looked at on open and on request | Diff of changed, added, removed fields; dialog state (`SyncDialog`) offers `SourceNewer` with its diff; nothing taken without Apply |
| 3 | On request and headless: editor command *Check library files* (ribbon, View › Panes place), tool `apply_library_files` of the command line and MCP (`cli/src/tools/library.rs`, shared answer in `openecraft_api::builtin::library`), the editor's MCP endpoint answering alike | Tool on a folder edited between two calls; MCP answer lists applied and invalid files |

## Risks

- **Stat-equal edits.** A change that keeps size and all times within one step of the file system is missed until
  the file changes again (marked `shortcut:` in `Watch::scan`). Hashing every file every look would close it at the
  cost of reading the whole library every 2 s; the on-request check of PR 3 hashes everything.
- **Canonical rewrite.** After a file is applied, the fold of the step writes the item in its canonical form; an
  editor with the file open may ask to reload it. Accepted: the folder's form is the canonical one.
- **Many files at once** (`git checkout` of another branch) become one large step; pages and records that changed
  with them are not watched (only `library/`), so the project may mix both branches until reopened. The existing
  foreign-file warning still fires for those.
- **Removals of used items** leave references to a missing item until undone; the checks report them.
- **`SEEN` shared per process.** Two windows of the same folder in one process share it; the first that applies a
  change marks it seen, the other does not apply it. Several windows of one folder are not supported today.
