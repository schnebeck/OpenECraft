# Schema evolution and versions

How the model changes without breaking files: forward-only upgrades, support window and the baseline format.

**In short:** files and versions only move forward. Old files always open after the user agrees to upgrade them; an
older app never opens a newer file ([D-R5](../roadmap/decisions.md#d-r5), as in EPLAN).

| Change | How it is done |
| --- | --- |
| Add a property or kind | A registry entry and a new version; values of a shipped property are moved into it by the upgrade step |
| Rename | A forward upgrade step |
| Remove | Move the data first |

Old operations are upgraded when read, never rewritten. Every line of the operation journal and of `history/` names
the version of its operation format (`"v"`), so a reader knows which upgrade steps to apply.

- **Forward only:** files are upgraded on open. This also fixes silent data loss: today's model drops unknown fields
  on save.
- **Old files always open:** upgrade steps are kept, plus a standalone converter for very old formats, because machine
  documentation must stay readable for years.
- **Baseline:** the format of the first release with this architecture is the start (`arch/next` writes format 4
  today). From then on every version
  only moves forward from the one before, and every later release can upgrade every file written since the
  baseline. Files from before the baseline are converted once, by the converter, on the way in.
- **Upgrade before opening:** a project in an older format asks the user to upgrade it to the current format. Yes
  makes a backup and upgrades it; no leaves it closed and the open project as it was. A backup that cannot be made
  does not open the project. The editor keeps a file or folder on the computer as `<file>.format<N>.bak` (a
  project folder or split project as a copy of its folder; `<file>.format<N>.<k>.bak` when that name holds another original); an archive, a file of the vault and a file the browser
  cannot write back stay as they are, and the question says that saving writes over a file or folder the browser
  writes back to. The editor's own recovery copy is exempt; when it is attached to a file or folder of an older
  format at start-up, the editor asks before it is written there, and no detaches it (Save asks for a new place).
  Share links, the projects of a server, compared projects, templates and the files importers read are not written
  over and are not asked about. The command line and MCP tools read one without asking
  and ask only before writing it over: `open_project` with `upgrade` agrees, `--project` refuses to write
  it without `--upgrade` (`convert_project` upgrades it) and batches of project properties skip it. A project in a newer format than the app is not opened at
  all, locally or on a server: the message names the file format of the project, the version of this app and the
  newest format it opens, and tells the user to update OpenECraft (the table below gives the release that first
  opens a format). The editor, the command line and MCP tools, the project server
  and the merge driver refuse it; a recovery copy of a newer format is not restored at start-up. Unknown fields of
  a newer file therefore never need to be kept.
- **Upgrade before saving:** a project in format 8 to 11 that comes to hold what only format 2026.12.20 keeps is asked
  about before the file or folder is first written in format 2026.12.20 (`store::raised_from`), with the same backup
  (`store::keep_original`). No writes nothing: the project stays unsaved, and a project folder takes no changes
  (`Session::hold_raise`) until the user agrees, at the next Save, or undoes what needs the format. A file the browser
  writes back to and a folder kept in the browser are asked about without a backup. The command line and MCP tools
  refuse to write it without `upgrade`. A project the running session saved first is not asked about, nor are the
  projects of a server, which have no original on the computer.
- **Git:** the upgrade is a commit of its own ("Upgrade project to format N"), so the diffs of real work stay small.
  Everyone on the team then needs an app that reads format N; the merge driver refuses a file in a format newer
  than its own and tells the user to update the app (it checks `project.format` of the index, `*.oecp` of a split
  project and `project.json` of a project folder; git runs the driver only on files both sides changed, so an
  upgrade on one side alone merges without it and is refused when the project is opened), and the merge analysis ([3.31](../roadmap/phase-3-project-file.md#3-31))
  warns before a pull that brings a newer format.
- **Same version on a server:** a server, and the host of a shared session, accept only clients of their own
  version, and upgrade every project to their format before anyone opens it. Updating a team means updating server
  and clients together.
- **Support window:** each release is supported for a fixed period. Local installations get a warning when theirs
  ends, not a lock. Usage counts are anonymous and opt-in.

## File formats and releases

Files name no writer version, so this table tells which release a format needs.

The formats 0 to 11 were counted. Every later format is named after the date of the release that introduces it
(`2026.12.18`, [#1152](https://github.com/nilres/OpenECraft/issues/1152)), so the name tells a user how old a
build must be to open the file. Dated formats order after every counted one and among themselves by date
(`FileFormat` in `crates/openecraft-model/src/model/file_format.rs`); upgrade steps stay keyed by the format they
upgrade from. A file holds a dated format as the number `20261218`: the builds of the counted formats read it as
a format far newer than theirs and refuse the file with their message to update (a text would be read as format 0
by their merge driver and by their check before a file is written over). The text form `"2026.12.18"` is read
too, and the command line, the MCP tools, the messages and the backup names (`<file>.format2026.12.18.bak`) show
the dated form.

**Unreleased work:** `NEWEST_FORMAT` in `crates/openecraft-model/src/model.rs` is the one place that names the
format of the work since the last release. Until a change needs a new one it is the format of the last release
(2026.12.20, written by 0.1.7, which named 11, the last counted format, after its date; [releasing](../releasing.md));
it is 2026.12.21 now. A format raised after a
release is named after the date of the change that raises it and renamed to its release's date at that release.
A development build therefore writes a format that every later release reads, as an older format upgraded with
a backup, and that no earlier release reads. The test `newest_format_is_named_where_the_release_names_it`
(`model/file_format/tests.rs`) checks this table, the step of the release and, for a release tag, that the
newest format is a released one.

| File format | First release that opens it |
| --- | --- |
| 0, 1 | 0.1.0 (written by development builds before it) |
| 2 | 0.1.0, which writes it up to 0.1.5 for projects without the data of format 3 |
| 3 | 0.1.5 writes its (upstream) format 3 for projects with designations, further aspects, letter codes or mounting planes; the format 3 with hidden object ids is opened from 0.1.6 |
| 4 to 7 | 0.1.6 (written by its development builds only) |
| 8 | 0.1.6, which writes it |
| 9 | 0.1.6: ordered standards (roadmap 3.6); only a project whose standards other than General hold items, and no regions, is written in it |
| 10 | 0.1.6: regions (roadmap 2.37), whose structure identifiers are written by row; only a project that holds regions is written in it, every other stays in format 8 or 9 |
| 11 | development builds before 0.1.7 only; 0.1.7 opens it as an older format and keeps the original before it writes the file in 2026.12.20 |
| 2026.12.20 | 0.1.7, which writes it: connection numbers on points placed for them and planned connections (roadmap 2.20), further placements and auxiliary functions (roadmap 2.19), messages accepted by a key that names the objects of the finding (roadmap 2.34), settings of device tags of its own, whose formats are expressions of the format language ([#1062](https://github.com/nilres/OpenECraft/issues/1062); 0.1.6 reads only the `{letter}{n}` syntax, which is converted when read), plugs coupled to a counterpart, the order of terminals and plug pins as keys on their symbols, multi-level terminal blocks by the ID of their bottom terminal and jumpers as links between terminals (roadmap 2.21), PLC stations and bus connections that refer to their bus system by ID (roadmap 2.30), part references with ids and roles (roadmap 2.22), the values of built-in properties as property rows, numbers with a unit in SI ([#1211](https://github.com/nilres/OpenECraft/issues/1211); 0.1.6 reads no rows of built-in properties; the values the model reads without the project, `properties::MODEL_KEYS`, stay in the maps); only a project that holds one of them is written in it. Opening an older project moves its wire numbers onto such points, its accepted messages onto such keys the order of its strips and plugs into keys, the levels of its strips into blocks, its jumpers by number into links and the names of its bus systems into IDs and gives its part references ids and roles, and moves the values of built-in properties into rows, numbers with a unit in SI, so its next save is in format 2026.12.20 |
| 2026.12.21 | development builds: the IDs of properties written as `"client.counter"` (`PropId`, [#1211](https://github.com/nilres/OpenECraft/issues/1211) step b), where 2026.12.20 wrote numbers; part variants (`Part::variant_of` and `Part::variant`, which 0.1.7 shows without the data of their base or drops); PLC cards, remote I/O and bus connections that refer to their station by ID (roadmap 2.30 PR 2), which 0.1.7 would read as unassigned; only a project that holds a property ID (a value row, a property of its own), a part variant, a check scheme with trades (`CheckScheme::trades`, which 0.1.7 would drop on a save), an item number of a symbol or function definition of the project (roadmap 3.7, dropped on a save too) or a PLC station is written in it, every other stays in 2026.12.20 or older. Opening an older file reads its numbers as the same IDs: a built-in property keeps its number, a custom one of client `c` numbered `(c + 1) × 65536 + k` becomes `"c.(65536 + k)"`; it gives its stations IDs and moves the names its cards, remote I/O and connections refer to them by into IDs, so its next save is in format 2026.12.21 |
