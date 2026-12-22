# Plan 3.10: Parts as files

Roadmap item [3.10](../phase-3-project-file.md#3-10): the parts database as one JSON file per part, with a rebuildable
search index in `.cache/`. Issue #1071 widens it to every place parts live (bundled catalogs, the editor's parts
database, the parts server's export) and adds one quality gate for every route parts come in by. Design:
[storage.md](../../architecture/storage.md) ("Part files"). Needs 3.2 and 3.4 (merged). Cited code is `master` at
`66a30c51e` unless a bullet says otherwise.

Written by lane A.

**Status.** PR 1 merged (#1214, `826464e21`): the gate (`quality::check_parts`, `store::parts_folder::check`), the
tool `check_parts`, the #414 data and a licence per bundled catalog; done-when 3 is met. PR 2 (#1232) and PR 3 (#1241)
are open. The parts server still runs only `quality::problems` until PR 6.

## Done-when

1. Bundled catalogs, the editor's parts database and the parts server's parts are one JSON file per part, with
   their files beside them.
2. One check program runs in CI, on approval of a suggestion on the parts server and on every import.
3. The data of #414 is corrected.
4. 3.10: deleting the index of a parts folder and opening it again rebuilds the index from the part files, and a
   search returns the same hits.

## What exists today

- **Part files of a project folder (built).** `crates/openecraft-core/src/storage/part_file.rs` names the file of a
  part number: `<prefix>/<rest>.json`, ASCII, reserved names escaped, a BLAKE3 suffix for lower case or long numbers.
  Readers take the number from the file, never from its name. Files are written by `storage::canonical` (one property
  per line). A split project keeps the bare part record in `data/parts/`; a project folder keeps the part in its
  library file of the same path below `library/general/part/` (`library::extract`), and only the order in
  `data/parts/order.json`.
- **Search index of a project folder (built, #668).** `crates/openecraft-core/src/store/parts_index.rs` keeps
  `.cache/parts-index.json` (number and searched text per file, with its stamp). It is rebuilt when missing or stale,
  and only narrows a search: the hits are those of the search without it.
- **Bundled catalogs.** 24 files `crates/openecraft-parts/catalogs/<id>.json` (927 KB, about 740 parts; Striebel &
  John alone 405 parts in 440 KB), each `{ catalog, part_links, parts }`. `bundled.rs` embeds them with
  `include_str!` and fills `catalog`, links and generated models on load. `bundled/tests.rs` checks numbers, groups,
  manufacturer and catalog fields.
- **The editor's parts database.** `openecraft_parts::PartsDb { parts: Vec<Part> }` (`part.rs:833`), kept whole as
  one JSON value under the key `parts_db` of the app's store (`openecraft-panes/src/autosave.rs`, `shutdown.rs`;
  IndexedDB in the browser). About 70 places read `.parts` directly, 400 lines name `PartsDb`.
- **Parts server.** SQLite or JSON backend (`parts-server/src/storage.rs`), an in-memory search index (#754), exports
  as CSV and JSON (`/export.csv`, `/export.json`).
- **Quality gate (PR 1, merged).** `openecraft_parts::quality::problems(part, manufacturers)` checks one part:
  required fields, licence, one manufacturer spelling, plausible sizes, units of voltage, current and power, and the
  datasheet. `quality::check_parts(parts)` checks a set: `problems` of each part (`part`), a number given twice
  (`duplicate`) or in another case (`number_case`), and the warning `current_power`. Its findings are
  `quality::Finding`s: severity, check, and the English text of `quality::TEXTS` with its values (`template`,
  `args`), translated where they are shown. `store::parts_folder::check` adds the checks of the files
  (`parts_folder::CHECKS`: `read`, `file_name`, `canonical`). The parts server's `check_suggestion` still runs only
  `problems`, on suggestion and on approval. The bundled catalogs pass (`Catalog::licence`, one per catalog).
- **Files of a part.** The 3D model (`model_3d: Mesh3d`), the 2D model and the picture (base64 JPEG) are inside the
  part. Datasheets and other files are server attachments (`Part::attachments`) or links.
- **#414 data (fixed by PR 1).** `schneider_electric.json` spelled the manufacturer `Schneider electric` (also in its catalog name);
  `SCH.TM251MESE` and its two siblings had `"current": "50 A"` (their inrush current; they draw about 1.5 A).
  `catalogs/logos/README.md` credited the Schneider logo to "Siemens AG", and four rows read "Unknown authorUnknown
  author".
- **#756.** `portal::series` (`portal.rs:529`) guesses a series from the type number, with a rule that fits only
  Siemens order numbers.

## Decisions

The project owner decided on 2026-12-19: decisions 1 and 2 (for 2.22), and for this plan the layout of decision 4,
the files beside the part (5), the licence (7), the two severities (8), imports (9), the parts folders of the editor
(10) and the parts server keeping its parts as parts folders (12). The others are lane A's, open to change.


1. The part rows of a device stay inside the device record and name parts by number. The part data is in the part
   files of this plan: a folder with one file per part.
2. The variants of a part are in the part file of the part, each with only the fields that differ, and whole parts in
   memory (2.22, decision 8). First built as `variant_of` in a part file of its own, which is still read.

3. **One part file shape everywhere.** A part file is the library file of a part as a project folder writes it
   (`library/general/part/<prefix>/<rest>.json`: the envelope of `kind` `part` with the `Part` as its `item`, written
   by `storage::canonical`, named by `part_file::stem`; not the bare record a split project keeps in `data/parts/`). Bundled catalogs, parts
   folders and server exports use exactly this shape, so a file moves between them unchanged. Fields 2.22 adds (`variant_of`,
   `required_accessories`) are left out when empty, so the files of parts without them do not change.
4. **A parts folder** is the unit for catalogs, the editor's database and exports:

   ```
   <folder>/
     catalog.json              { catalog, part_links }: the Catalog (id, name, manufacturer, version, licence, links)
     parts/<prefix>/<rest>.json one file per part, as in a project's library/general/part/
     parts/<prefix>/<rest>.jpg  its picture, when it has one
     parts/<prefix>/<rest>.mesh.json  its 3D model, when it has one
     files/<prefix>/<rest>/<name>     its other files (datasheets, manuals)
     .cache/parts-index.json   the search index (3.10), never in git
   ```

   `parts/` has the relative paths of a project's `library/general/part/`, so it can be copied in either direction
   as it is.
   A database without one catalog has no `catalog.json`.
5. **Files beside the part, one part in memory.** The reader fills `picture`, `model_3d` and attachments from the
   files beside the part; the writer splits them out. `Part` in memory does not change, so none of its readers
   change. A part file names no path: the files are found by its stem.
6. **Bundled catalogs are built in from their folders.** A `build.rs` of `openecraft-parts` lists
   `catalogs/<id>/` and writes the `include_str!` table into `OUT_DIR`. `bundled::load`, `ids` and `all` keep their
   signatures. No new dependency; the web build embeds the same text as today.
7. **The licence of a catalog** is set once in `catalog.json` and given to every part on load, as `catalog` is today.
   A part file may state its own. Only the shared parts of OpenECraft need one (owner, 2026-12-21): the bundled
   catalogs and what is offered to them, that is the CI test, a parts server with the setting `shared_parts` and
   `check_parts --shared true`. A server of one's own, an import, a user's folder and the editor need none.
8. **The gate is one function over a parts folder.** `openecraft_core::store::parts_folder::check(fs, dir)` reads
   every file and reports, per file:
   - errors (a part is refused where the route can refuse): the file does not read as a part (`read`), its name is
     not `part_file::stem` of its number (`file_name`), it is not in canonical form (`canonical`), a picture or model
     is inside the part file (`beside`), a part file has the name of a 3D model (`clash`), a file beside it belongs
     to no part (`stray`), a variant's base is missing or forms a cycle, and the errors of `quality::check_parts`
     on the resolved parts: every finding of `quality::problems` (`part`), a number given twice (`duplicate`) or
     differing only in case (`number_case`);
   - warnings (reported, never refused): a value that is plausible by its unit but not with the others, such as a
     current far above power over voltage (`current_power`, the `50 A` of `SCH.TM251MESE`).

   The gate has three levels: `quality::problems` checks one part (no file system), so the parts server keeps
   calling it for suggestions; `quality::check_parts` checks a set of parts (also without files); the file checks
   are in `parts_folder::check`. The server adds the set and file checks on approval and on import (PR 6). A new
   check goes into the lowest level that has what it reads, and its name into `quality::CHECKS` or
   `parts_folder::CHECKS`.
9. **Routes in:**
   - CI: a test of `openecraft-core` runs the gate over every bundled catalog folder; a failure names the file.
   - Command line and MCP: the tool `check_parts <path>` (`cli/src/tools/parts.rs`; a parts folder, or a catalog
     file in the one-file form of `bundled::parse`; on the headless MCP server only) prints the findings and exits
     with an error when there is one, so a manufacturer's own repository can run it in its CI (C.4).
   - Parts server: approval of a suggestion runs the gate (as today) plus the checks of the part's files.
   - Imports (CSV, JSON, BMEcat, EDZ, EPLAN parts) in the editor and the parts manager: the parts are imported, and
     the parts with findings are listed in the import report (#1071: "imports report what fails").
10. **The editor's parts database becomes a parts folder** (decision 4) chosen in the settings: a list of parts
    folders, one active. "Reset" creates and activates a new empty folder; the old one stays and can be switched back
    to (EPLAN E-13-157). The first start of a new version writes the stored `parts_db` value into a new folder and
    leaves the stored value until the next version. Desktop default: `parts/default/` in the app's data folder; any
    folder can be added (a git checkout, a share). Web: a folder of the private file system (OPFS). Platform code
    stays in `openecraft_ui::io`.
11. **Parts on demand (3.10).** The database opens from its index (`parts_index`, extended from a project folder to
    a parts folder) and reads a part file when the part is used. `PartsDb` keeps `get`, `search` and `upsert`; the
    direct `.parts` readers move to them or to an iterator that reads the files in turn.
12. **The parts server keeps its parts as parts folders**, as everywhere else, and only indexes them:
    - Its data folder holds one parts folder per catalog (`catalogs/<id>/`, as a bundled catalog; `catalogs/_/` for
      parts without one). Installing a bundled catalog copies its folder; moving a part to another catalog moves its
      file. Part numbers stay unique across the folders.
    - The search index (today in memory, #754) is built from the part files and can always be rebuilt from them.
    - The SQLite and JSON backends no longer hold parts and catalogs. They keep what is no part data: accounts and
      roles, history, favorites, libraries, submissions, notes and the revision counter.
    - A part's attachments are files beside it (decision 5). The database keeps the current ones too, besides those
      of older versions that the history refers to (owner, 2026-12-21), and serves them by their id: a file removed
      beside its part is not lost, one replaced there becomes the current version and the old one stays in the history.
    - A change writes the part file first (temporary file, then rename) and its history entry after. A part file
      changed outside the server (an edit, a `git pull`) is found at start and by a look at an interval set by
      `parts_check_interval` (owner, 2026-12-21; 0: only at start), and gets a history entry naming no user.
    - Export and import are a zip of the parts folders, or a folder through the server's command line.
    - An existing server's database is migrated once, on start: its parts and catalogs are written out as parts
      folders, then removed from the database, which keeps the rest.

## PRs

| PR | Content | Tests |
| --- | --- | --- |
| 1 | **The gate.** `parts_folder::check` (decision 8) with the warning of decision 8, `check_parts` tool (command line, MCP), CI test over the bundled catalogs in today's single files (part-level checks only until PR 2). #414 data: `Schneider Electric`, the three currents, the logo credits, a licence per catalog. | Each finding on a small folder in `MemoryFs`; the tool's exit code and MCP answer; every bundled catalog passes |
| 2 | **Bundled catalogs as part files.** Decision 4, 6, 7: `catalogs/<id>/catalog.json` and `parts/…`, `build.rs`, converter (run once through `store::parts_folder::write`, not kept: the CI test names any file to rewrite). The CI test checks names and canonical form. | `bundled::all()` equal before and after the move (run once, not kept: it needs the old files); `the_bundled_catalogs_are_parts_folders_that_pass`: the gate passes on every folder |
| 3 | **Files beside the part.** Decision 5 for parts folders: picture, 3D model and attachments as files, read by `parts_folder::read` and written by `write`; the checks `beside`, `clash` and `stray`. storage.md documents the parts folder for manufacturers (C.4). | A part with picture and model round-trips through a folder; a stray file is a finding |
| 4 | **The editor's parts database as a parts folder.** Decision 10: settings, switching, reset to a new folder, migration of `parts_db`, imports report the gate's findings. The parts manager's local imports alike. | Migration keeps every part; reset leaves the old folder; switching back finds its parts; an import with a bad part lists it |
| 5 | **Parts on demand (3.10 done-when).** Decision 11: the index of a parts folder, `PartsDb` reading parts as used, readers moved off `.parts`. | Deleting the index rebuilds it and a search returns the same hits; opening a folder of 50,000 parts reads no part file until one is used (benchmark) |
| 6 | **Parts server on parts folders.** Decision 12 for a new server: parts and catalogs in parts folders, the index built from them, the backends keeping the rest, attachments beside the part, changes outside the server found on refresh, export and import of parts folders, the gate's file checks on approval and import. | A new server installs the bundled catalogs as folders; a search returns the hits of today's search; deleting the index rebuilds it; a part file edited on disk gets a history entry; a suggestion with a missing file is refused |
| 7 | **Migration of an existing server.** Decision 12: on start, a database of SQLite or JSON with parts writes them and their catalogs and current attachments out as parts folders and removes them from it; the history keeps its files. | A database of today's tests migrates with every part, catalog, attachment and history entry; a second start does nothing; a failed write leaves the database unchanged |
| 8 | **#756.** Drop the Siemens-only series guess (`portal::series`) and list the pseudo attributes of the portal filters in F13.12's row, to be redone as properties. | Series of the remaining rules |
| 9 | **Changes outside the server on a timer; a licence only for the shared parts.** Decisions 7 and 12 as the owner decided on 2026-12-21. | A part changed, added and removed while the server runs; a file replaced beside a part; a file cut short; the server's own writes are no change; a server with and without `shared_parts` |

Each PR has its texts in the four languages and, where possible, the 16 further ones, a changelog fragment and the
documentation it changes (storage.md, `docs/features/parts.md` and its translations, `docs/command-line.md`).

## Coordination with 2.22

2.22 (#1077, another lane) changes the part data, this plan its files. They meet only in the part file shape
(decision 3): 2.22 adds fields to `Part`, this plan writes `Part` as it is. Two points to settle with 2.22 PR 5:

- The merge of a variant with its base (`variant_of`) belongs in `openecraft-parts` (a function on two `Part`s), so
  the gate resolves variants with the same rule as `parts::resolved` in the model.
- A variant's base may be in another folder (a company variant of a bundled part). The gate looks for it in the
  folder, then in the bundled catalogs; one found nowhere is an error.

## Left out

- Editing a parts folder through the 3.5 file watcher: a parts folder changed by another program is read again when
  the editor opens it or switches to it.
- Part pictures and models of projects (`models/`): project folders keep their layout.
