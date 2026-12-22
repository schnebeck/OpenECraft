# Storage

The project folder, its JSON files, library items, hashes and master libraries, tables, backends, backups and the speed of the storage layer.

**In short:** a project is a folder of readable JSON files ([ADR 0015](../adr/0015-json-project-store.md)). It holds a
small project file that people open, the project data split into files per page and groups of records, and the
project's library items and documents as ordinary files. Copying the folder copies the whole project, and git can
diff, merge and review it.

```text
Plant A/
  Plant A.oecproj            the file people open: name, format version, state, the project's ID and the master
                             libraries it uses, in order
  project.json               the index: layout version, page order, small project-wide fields
  pages/                     per page its engineering file (`17.json`: symbols, wires, definition points, texts,
                             one object per line) and, when the page has drawn content, its graphics file
                             (`17.graphics.json`: lines and shapes, dimensions, pictures, reference
                             drawings, the document of a document page)
  data/                      records (devices, cables, terminal strips, …) grouped 16 of a kind per file by a key
                             that follows from the ID; one file per part, in a folder per manufacturer;
                             `clients/<n>.json`, one file per client number; one file per area of the project-wide
                             data
  journal/                   the operation journal: operations not yet folded into the files (not in git)
  revisions/                 revision snapshots: the list of file hashes at each revision and the files that
                             changed, once each by hash
  library/                   the library items the project uses, one folder per standard, one JSON file per item
    general/                   function definitions and items that are the same in every standard
      function-definitions/    one folder per trade
      symbols/
      macros/
        window/  page/  3d/  pre-planning/
      plot-frames/
      plot-styles/             colour-dependent and named plot style tables
      forms/                   one folder per report kind
      title-blocks/
      reports/                 report definitions (section [Reports](queries.md#reports))
      templates/
        pages/  projects/  structures/
      properties/              property definitions, with their formats
      arrangements/            property arrangements shared by several symbols
      tables/                  replacement and lookup tables
      schemes/
        numbering/  cross-references/  checks/  reports/  filters/  structure/  settings/  item-numbers/
        comparison/  import/  export/
      views/                   view definitions: navigators, trees, filters of lists (section [Views](queries.md#views))
      scripts/                 stored command sequences (section [Stored scripts](automation.md#stored-scripts))
      rules/                   rule sets
      dictionaries/
      layers/
      parts/                   one folder per manufacturer
    iec/                       the same folders, holding only what this standard has
    nfpa/
    acme/                      a client's standard
  documents/                 embedded documents: datasheets, PDFs, pictures, DWG pages
  models/                    3D models of the parts, one folder per manufacturer
  revisions/                 snapshots of the revisions: lists of file hashes, the files by hash
  output/                    exports made from the project: PDF, DXF, reports; can be deleted
  history/                   the full history: folded operations as JSON lines, one segment per client, editing
                             session and day (UTC); committed to git, like the rest of the project
  backup.oecz                one daily backup of the project (section [Backups and integrity](#backups-and-integrity))
  .cache/                    open cache, results cache and search indexes; can always be deleted and rebuilt
  .session/                  one file per session, the highest number is the host's lease (section [Collaboration on a network share](collaboration.md#collaboration-on-a-network-share))
  .lock                      held, with an exclusive lock of the operating system, by the program that writes the
                             project on a local disk (on a share the `.session/` lease is the only guard); a second program joins it as a client (section [Several programs on one computer](collaboration.md#several-programs-on-one-computer))
  .save/                     saves staged by the host of a shared session, per session number
  .gitignore                 `journal/`, `.cache/`, `.session/`, `.save/`, `.lock`, `output/`, `backup.oecz`
  .gitattributes             no line-end conversion of any project file (`history/**` and `*.jsonl` included, so the
                             hash chain of the history holds) and the merge driver for `project.json`, `pages/`, `data/`
```

Pictures and models that belong to one library item sit in a folder of the same name beside its JSON file.

The same folder serves local projects, server projects, client copies and archives. For sending by email, a project
is packed into one archive file (`.oecz`) and unpacked again; the archive holds `history/` unless it is exported
without history (3.15).

**The project file** ([EPLAN's link file](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-01-041](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-01-042](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)). Its benefits are kept here:

- It is the one item people double-click, with a file type and icon of its own, so a project looks like one file in
  the file manager and in file dialogs.
- It marks the folder as a project, so tools and searches find projects without reading their data.
- It holds what can be shown without opening the project: name, format version, state (open, read-only, archived).

It sits inside the folder, so copying the folder can never separate the project file from its data.

**One readable JSON file per item.** Every reusable item is a file of its own in the folder of its standard and
its kind, written as readable JSON. Every standard folder can hold every kind:

| Folder | One file per |
| --- | --- |
| `function-definitions/` | Function definition: category, connection points, identifying letter, default properties |
| `symbols/` | Symbol, with its graphics, connection points, variants and property arrangements |
| `macros/` | Window, page, 3D or pre-planning macro, with its value sets and representation types |
| `plot-frames/` | Plot frame |
| `plot-styles/` | Plot style table, colour-dependent or named (section [Layers and plot styles](drawing-output.md#layers-and-plot-styles)) |
| `forms/` | Report form |
| `title-blocks/` | Title block |
| `reports/` | Report definition |
| `templates/` | Page, project or structure template |
| `properties/` | Property definition, including its format for a block property |
| `arrangements/` | Property arrangement shared by several symbols |
| `tables/` | Replacement or lookup table |
| `schemes/` | Scheme: numbering, cross references, checks, reports, filters, structure, settings, item numbers, comparison, import, export |
| `views/` | View definition (navigator, tree, list filter, property overview) |
| `scripts/` | Stored script: a command sequence run as one batch |
| `rules/` | Rule set |
| `dictionaries/` | Translation dictionary |
| `layers/` | Layer definition: colour, line type, line weight, text style, plot style |
| `parts/` | Part, with its technical, commercial and mounting data |

- Every file has the same envelope: hidden ID, key (the item number, or the name of a macro), kind, standard,
  format version, displayed name and content. Keys are written in a fixed order with one value per line, so a change
  shows as a small diff in git.
- Built so far (3.4): the project folder writes parts, symbols, title blocks, plot frames, macros, report schemes,
  property arrangements, function definitions, property definitions, global replacement tables, page templates,
  layers, the forms of the report kinds (`report_form`), rule sets (`rule_set`), the plot style table
  (`plot_style_table`), the dictionary (`dictionary`), the labeling schemes (`labeling_scheme`), the page types
  (`page_type`), the report definitions (`report_definition`), the check schemes (`check_scheme`), the view
  definitions (`view_definition`), the revision styles (`revision_style`), the import schemes (`import_scheme`) and
  the export profiles (`export_profile`)
  as `library/general/<kind>/<stem>.json`, the order of a kind in `library/general/<kind>.order.json`. The hidden
  ID the project keeps by kind and key (`Project::library_ids`) follows a rename of the key, while the file name
  follows the key. An item added gets a UUIDv7; an item the project has no ID for (one of a folder of the first
  version) keeps the ID derived from standard, kind and key, also through a rename, so that the first edit does not
  rewrite the other files. The IDs of a kind whose items stay in their record (an empty or a repeated key) stay in
  `project.json`. A copied item file does not take over the ID of its original: the file of the key keeps it, the
  other item gets one of its own. The folder is of layout 6: older builds refuse it, and the first save or commit
  of a folder of layout 5 writes every file in the new form.
- Second slice (folder layout 10): a kind need not be a list keyed by a field of its items. The forms of the report
  kinds are a map (`Forms::reports`): an item per entry, keyed by its report (`parts_list`), which the item does
  not hold, so the envelope's key is read; no order file, the map is sorted by its keys. The plot style table
  (`Project::plot_table`) and the dictionary (`Languages::dictionary`) are one value each: one item keyed `project`
  (`library/general/dictionary/project~<hash>.json`), none while the value is absent or empty; its ID is always the
  one derived from kind and key (`Project::ONE_ITEM_KINDS`), so two branches that each add it write the same file
  head. Rule sets are a list keyed by name, like the other lists: a name repeated keeps the rule sets in
  `data/electrical.json` and their IDs in `project.json` until the names differ again, and the IDs of the names typed
  over stay for the next edit, so a rename that passes through another's name keeps its ID; the editor names a new rule set
  with the first free `Rule set <n>`. A copy of a file of a map or single item that names the key of its original
  loses to the file of that key; a copy given a new key in its envelope cannot be told from an item of its own and
  keeps the ID only if its path comes first, the other item gets the ID derived from its key. The dictionary is one
  file for all its entries, so its library file gets the merge driver (`library/*/dictionary/*.json
  merge=openecraft`, added to the `.gitattributes` of an older folder by its first save or commit); the files of
  the other new kinds merge as those of the first slice. Folders of layout 9 and before keep these items in
  `data/forms.json`, `data/electrical.json`, `data/languages.json` and `project.json`; they are read as before and
  the first save or commit moves them, with the IDs derived from their keys. A merge with a branch of such a layout
  can leave items in both places: reading takes the items of the record whose key has no file (a list's after
  those of the files, an entry of a map, what a single value holds beyond its file, such as further entries of the
  dictionary), and the next save moves them; a record item the file of its key holds as well is taken once, and an
  item or a single value that the record holds otherwise than its file (a translation both changed, an item both
  branches added under one key) refuses to open, naming both files. Items are compared as the model reads them, so
  a field written out at its default is no difference; and a differing item refuses only beside an index this
  version wrote (`"library"`, `library::INDEX_LIBRARY`: at least the version the kind is in files from, 1 for these kinds) whose record keys are unique and not empty, the keys it
  would have moved: otherwise the record may be one an interrupted save left before the index was written, and the
  files win (a single value takes what the record holds beyond its file, the file's value where both hold one). A
  write marks the index only if the folder's index was marked before or the write covers every record of
  `library::record_files` the folder has, none of them kept as another program's (a commit of the index alone after
  an interrupted upgrade leaves it unmarked); `ProjectFolderStore::pages_stale` holds an unmarked index stale, so the
  first commit after reading it writes every file. The page templates, a record kept as a whole file
  (`data/page_templates.json`), are removed after the index is written: such a file is never taken for a merge
  leftover, its files win. Older builds refuse a folder of layout 10 by its layout and an archive of it by the archive version 5
  (`ARCHIVE_VERSION`; 3 and 4 are still read): version 4 readers would take such an archive without these items.
- Third slice (folder layout 11): the labeling schemes of the marking export (`marking::Settings::schemes`) are a
  list keyed by name, held inside the marking settings of `project.json` (`marking.schemes`); a kind's list may be
  such a field of an object field (`marking/schemes`). The schemes leave the marking settings, which keep the rest,
  and come back after the other settings when read. A
  repeated name keeps them in the marking settings and their IDs in `project.json`, as for rule sets; their files
  merge as those of the first slice. Folders of layout 10 and before keep the schemes in `project.json`; they are
  read as before and the first save or commit moves them, with the IDs derived from their names; a scheme a merge
  with such a branch left in `project.json` without a file is kept, after those of the files, and moved by the next
  save. A save of layout 11 lists the names of the schemes it moved into files in `project.json`
  (`"filed": {"labeling_scheme": [<name>, …]}`, merged by name): the merge driver reports a scheme the base held in its
  record that one branch neither holds nor files, since it removed it, while the other branch filed it
  (`project.marking.schemes[<name>]`), since git would take the file of the other branch and bring it back. A
  branch that still holds a scheme in its record (a repeated name) or removed it as well is no conflict. Only the
  labeling schemes are traced so: their record is the index itself, which the driver merges with `filed` in one
  file; the record of another kind (`data/electrical.json`, `data/forms.json`) is merged apart from the index, so a
  removal on a branch of layout 9 or 10 while the other branch moved the item into a file still brings it back. The order files of every kind are merged by the driver as orders
  (`library/*/*.order.json merge=openecraft`, added to the `.gitattributes` of an older folder by its first save or
  commit), so two branches that each add an item of a kind merge without a conflict. Older builds refuse a folder of
  layout 11 by its layout and an archive of it by the archive version 6 (3 to 5 are still read).
- Page types (2.38, folder layout 12): the page types of the project (`Project::page_types`) are a list keyed by
  `key`, a field of `project.json` no version before had. Older builds refuse a folder of layout 12 by its layout and
  an archive of it by the archive version 7 (3 to 6 are still read), since they would skip the files and analyse the
  pages of a type that is not analysed.
- Fourth slice (folder layout 13): the report definitions of the project (`forms.report_defs`, made of formats,
  roadmap 3.20) are a kind of their own, `report_definition`, keyed by their name, as one file each in
  `library/general/report_definition/<stem>.json` with the order in `library/general/report_definition.order.json`.
  They leave `data/forms.json`, which keeps the rest of the forms. Folders of layout 12 and before keep the
  definitions in `data/forms.json`; they are read as before and the first save or commit moves them, with the IDs
  derived from their names. A write of layout 13 marks the index `"library": 2` (it was 1 from layout 11): beside an index of 1
  a definition of `data/forms.json` gives way to its file, the other kinds are compared as before. The forms library
  (`forms::FormLibrary`, also the company library of the parts server) carries the definitions. Unlike
  the labeling schemes, the report definitions are not traced in the index: their record is `data/forms.json`, as
  for the report forms, so the known limit of the kinds of `data/forms.json` applies (a removal on a branch of an
  earlier layout while the other branch moved the item into a file brings it back). Older builds refuse a folder of
  layout 13 by its layout and an archive of it by the archive version 8 (versions 1 to 7 are still read).
- Fifth slice (folder layout 14): the check schemes (`check_settings.schemes`, roadmap 2.34) are the kind
  `check_scheme`, keyed by their name, taken out of the check settings of the index (`check_settings/schemes`, as the
  labeling schemes are out of `marking/schemes`); the index keeps the name of the scheme the project uses. They are
  new, so no record of an earlier layout holds them: the checks switched off and the message levels of an earlier
  project become the scheme `project` on load. Older builds refuse a folder of layout 14 by its layout and an archive
  of it by the archive version 9.
  Since #1126 a check scheme holds a stable ID (`CheckScheme::id`), which is also the hidden ID of its library file;
  the index names the scheme the project uses by it (`check_settings/scheme_id`), so a rename changes nothing else,
  while the file stays keyed by the name as every other kind. A copy of a scheme of a master library keeps its ID
  and the level it came from (`origin`: `company` or a standard), so the project checks without the library and a
  library sync matches the copy by its ID. Folders of layouts 14 to 17 written before name the scheme by its name
  and hold no IDs in the items: the load gives each scheme the ID its library file has and resolves the name once
  (`CheckSettings::resolve_ids`). No release read check schemes, so the layout stays 17.
- Sixth slice (folder layout 15): the view definitions of the project (`forms.view_defs`, its navigators, trees and
  lists, roadmap 2.41) are a kind of their own, `view_definition`, keyed by their name, as one file each in
  `library/general/view_definition/<stem>.json` with the order in `library/general/view_definition.order.json`. No
  earlier version knew them, so a folder of layout 14 has nothing to move: the first save or commit only raises its
  layout, and the mark of the index stays `"library": 2`. Like the report definitions they are not traced in the
  index. Older builds refuse a folder of layout 15 by its layout and an archive of it by the archive version 10
  (versions 1 to 9 are still read).
- Snapshots (folder layout 16, plan 3.19 PR 1): the pages of each revision and the project of each baseline are a
  snapshot in `revisions/`: `revisions/<snapshot>.json` lists the files of what it keeps (as the split format names
  them, `models/` beside them) by their BLAKE3 hash, and the files are in `revisions/files/<h2>/<hash>.<ext>`, each
  written once, so a second release stores only the files that changed. The snapshot is named by the hash of its
  list. The records in `data/revisions.json` and `data/baselines/` name their snapshot (`snapshot`) instead of
  holding the pages or the project; reading fills them again, so in memory nothing changes, and a split project, an
  archive written from memory and the project server keep the pages in the records. `revisions/` is committed; no
  save removes a file of it (the history clean-up of 3.15 removes those no snapshot names). An older folder converts
  with its first save or commit. Older builds refuse a folder of layout 16 by its layout and its daily backup by the
  archive version 11.
- Seventh slice (folder layout 17): the revision styles (`revision_marking.styles`, roadmap 3.19: how the changes
  since a revision are marked, one rule per kind of change and marks per kind of object) are the kind
  `revision_style`, keyed by their name, taken out of the revision marking of the index (`revision_marking/styles`,
  as the check schemes are out of `check_settings/schemes`). The index keeps the style the project uses by its
  library ID (`revision_marking.style`, #1126), so that a rename keeps the choice; none, or an ID no style has, is the
  built-in default, which is never stored and draws the marks as before. No earlier version knew them: the first
  save or commit of a folder of layout 16 only raises its layout, and the mark of the index stays `"library": 2`.
  Older builds refuse a folder of layout 17 by its layout and an archive of it by the archive version 12 (versions 1
  to 11 are still read).
- Release snapshots (folder layout 18, plan 3.19 PR 2): releasing a revision still stores a baseline, which now
  names its revision (`Baseline::revision`). In a folder the two keep one snapshot, of the whole project at release:
  the records of both name it (a commit may write one of them only), and reading gives the baseline the project and
  the revision its pages with their rows. They part, the revision taking a snapshot of its pages, when the pages
  differ (a page `start_next` added to the released revision) or the names do not pair once each. Release baselines stored before name no revision and keep their own snapshots. Older builds refuse a folder
  of layout 18 by its layout and an archive of it by the archive version 13.
- One system of revisions (folder layout 19, #1178): no baselines. A release keeps the whole project in its revision
  (`Revision::project`), and a state kept by hand is a checkpoint, a revision of the state `checkpoint` that locks no
  pages and takes no revision index. The record of a revision names the snapshot of its project
  (`project_snapshot`) and, only where its pages differ from those of the project, one of its pages (`snapshot`).
  Reading turns the baselines of an older folder (`data/baselines/`) or file into revisions
  (`Project::take_baselines`, as part of `normalize`, before the snapshots are filled): the one a release stored
  (named by `Baseline::revision`, before layout 18 the one of the date, author and description of a revision whose
  name ends its own) becomes the project of its revision, one saved by hand a checkpoint placed by its date, its
  name made unique. The first save writes no baseline. Older builds refuse a folder of layout 19 by its layout and
  an archive of it by the archive version 14.
- Interchange items (folder layout 20, plan 3.22 follow-ups PR 2): the import schemes and export profiles
  (`Integration::import_schemes`, `export_profiles`) are the kinds `import_scheme` and `export_profile`, keyed by their
  name, taken out of the integration of the index (`integration/import_schemes`, `integration/export_profiles`), in
  `library/general/<kind>/` as every kind (not `schemes/import` and `schemes/export` as the section on interchange
  first placed them). A library sync takes them from the master library of the company, and `import_into` and
  `export` find one of the master library the project lacks (`builtin::integration::import_scheme`,
  `export_profile`, reading `store::library_sync::company_items`); the project's own of the same name wins. Only the command line reads the master for them
  (`output::Files::file_system`): the editor and its agents read a master only when its user trusts it. The
  first save or commit of a folder of layout 19 moves them out of its index; the mark of the index stays
  `"library": 2`. Older builds refuse a folder of layout 20 by its layout and an archive of it by the archive
  version 15.
- Eighth slice (folder layout 22): the numbering schemes of the revision index (`revision_marking.index_schemes`,
  roadmap F19.4: separators and one counter, numeric or through the characters given) are the kind
  `revision_index_scheme`, keyed by their name, taken out of the revision marking of the index
  (`revision_marking/index_schemes`), as the revision styles are. The index keeps the scheme the project uses by its
  library ID (`revision_marking.index_scheme`); none, or an ID no scheme has, is the built-in counting. No earlier
  version knew them: the first save or commit of a folder of layout 21 only raises its layout, and the mark of the
  index stays `"library": 2`. Older builds refuse a folder of layout 22 by its layout and an archive of it by the
  archive version 16.
- Ninth slice (folder layout 24): the segment definitions of the pre-planning (`Preplanning::definitions`, roadmap
  2.28) are the kind `segment_definition`, keyed by their key, taken out of the pre-planning record
  (`data/preplanning.json`, `definitions`). No earlier version knew them: the first save or commit of a folder of
  layout 23 only raises its layout, and the mark of the index stays `"library": 2`. Older builds refuse a folder of
  layout 24 by its layout and an archive of it by the archive version 17.
- Standards (3.6): the project's ordered list of standards, the lists of single kinds, the pinned items and
  the items of the standards other than General are the field `Project::standards`, kept in the index
  (`project.json`; none while General is alone, so the layout stays); General's items stay the project's own
  fields and files (`library/general/`). A project whose standards hold items is written in file format 9
  (`STANDARDS_FORMAT`, `Project::file_format`; a project with regions takes format 10, `REGIONS_FORMAT`, one with points placed for connection numbers or of planned connections, further placements, auxiliary functions or messages accepted by the objects of their finding format 2026.12.20, `NEWEST_FORMAT`, which 0.1.6 refuses): the builds of format 8 refuse it instead of drawing General's
  items in their place; every other project is written in format 8 as before. Writing the items of the other
  standards as `library/<standard>/<kind>/` files, with IDs of their own, is a later slice; until then those
  folders are kept as they are and not read, the manifest's `standards` stays `["general"]`, the whole field is
  written again with the index on every save of a folder project, and a merge of two branches that both
  changed it conflicts on it.
- Not library items: stored scripts, which the model has no kind for yet (their files come with the feature that makes
  them); the project template (`Project::template`), which is what makes this project a template (its name,
  parameters and formulas), one per project and part of no library a project could share.
- No hash, revision or changed date in the item file (decided 2026-12-03): two branches that edit an item in
  parallel would always conflict on those lines, and GitHub's merge button does not run the merge driver. The hash
  is computed from the content (and kept in the open cache); the revisions, with their previous hash, date and
  author, are entries of the history of the folder that holds the item (`history/`).
- Pictures and 3D models an item needs are files beside it, referred to by name and hash.
- Users can look into the folder, copy items from other projects into it, or replace items in bulk, for example
  every plot frame at once.
- The engine watches the folder. A new or changed file is validated and applied as an operation, so it is logged and
  can be undone, and the user sees a list of what changed. A file that is not valid is reported and not applied.
  File notifications are unreliable on network shares, so the engine also compares the hashes of the files when a
  project opens, every few minutes and on request.
  Built so far (3.5 PR 1, [plan](../roadmap/plans/3-5-library-watcher.md)): the editor looks at `library/general/`
  of the open folder every 2 seconds without file notifications (`store::library_watch`): a file whose size or
  times changed is read and compared with the hash the process last read or wrote it with, so the editor's own
  writes never count. The changes of one look are one undo step `library_files`; a file that is no valid item is
  reported once and kept as it is. The browser's folder is not watched: only the app writes it.
- In a shared session only the host writes the files; the others change items through operations, which the host
  writes.
- **Master libraries.** A company keeps its standards in master libraries: folders of the same layout anywhere, on
  a share, in git or on the parts server, one folder per standard. A project's list of standards names where each
  one comes from, and the project keeps a copy of each item it uses, so it opens and works without them.
- **Updating from them is the project's choice:** per library or per item, an item can follow the master (updates
  are offered with a diff, or applied automatically), stay pinned at its revision, or be changed in the project and
  sent back to the master.
- Library JSON files are always written to a temporary file first and then renamed over the old one, so a file is
  never left half written.

**Documents and models** are ordinary files with readable names. The project's records refer to each by its hidden ID.

**In the browser** the project folder lives in the browser's private file system (OPFS). It is opened from and saved
to a `.oecz` archive, or, in browsers that allow it, a folder on the computer. The first tab that opens a project is
its host and writes it; a second tab joins that tab as a client, as a guest joins a shared session, and takes over
when the host tab closes.

**One file system layer.** The stores, the operation journal and the caches reach files only through a small file
system interface (read, write, rename, list with size and time, flush, lock), with one implementation per platform:
the local disk on desktops and servers, OPFS through a worker in the browser, and later the app storage and document
providers of tablets and phones, which hand out handles rather than paths. Nothing else in the engine calls the
operating system's file functions.

**Hash and date together.** The hash says whether two copies differ. Every hash of the project is BLAKE3: library
items, `journal/folded.json`, the open cache, snapshots and the tracking of the split files (`journal/folded.json`
and the tracking since [3.27](../roadmap/phase-3-project-file.md#3-27) PR 1, which keeps the SHA-256 hashes beside them
for older builds). The item's history and its date say
which copy is newer, so an older version is never taken over a newer one.

- Every library item, document, model and cached result records the hash of its content.
- Every change of a library item is a history entry with the new hash, the hash of the revision it was made from
  (previous hash), the date and the author. The date comes from that entry; the file system's date is not used,
  because copying can keep it, change it or set it back.
- Comparing the project's copy with a library copy:

| Case | Result |
| --- | --- |
| Same hash | Same item; nothing to do |
| The project's hash is in the library copy's history | The library copy is newer; the update is offered with a diff |
| The library copy's hash is in the project's history | The project's copy is newer; nothing is taken, and the project's copy can be sent back to the library |
| Neither hash is in the other's history | Both were changed. The diff is shown with both dates, the newer date is proposed, and the user decides |
| No history, for example an item from outside | The date of the last git commit of the file, or else of the file, is proposed, with a warning, and the user decides |

- Hashing is fast enough to check every file on open: BLAKE3 reads several gigabytes per second, so a library of
  thousands of items takes milliseconds.
- A cached result is valid only while the hashes of its inputs match.

**Files.** The project data is split so that a change touches few files and shows as a small diff, and the files
of a project depend only on its content: saving an unchanged project changes nothing. Connections have no file: they
are generated, and their user data sits on definition points of the page ([domain-model.md](domain-model.md#connections-and-definition-points)).

| Part | Design |
| --- | --- |
| Pages | Engineering file `pages/<id>.json` (`pages/0.17.json`): the page's own properties, then its symbols, wires, texts, definition points, structure and macro boxes, one property per line; everything a check, report or connection reads. Graphics file `pages/<id>.graphics.json`, only when the page has any: lines and shapes, dimensions, pictures, reference drawings, the document of a document page, see "Engineering and graphics of a page" below |
| Records | Grouped 16 of a kind per file by default (a project setting per kind: 1, 16, 64 or 256), by kind blocks: aligned blocks of IDs reserved for the kind from the client's counter ([plan 3.25](../roadmap/plans/3-25-readable-files.md#grouping-key-open)); a file is named by its range (`data/devices/0.0-15.json`) and is a JSON object keyed by ID, one property per line. A record changes file only by the size rule (one above 64 KB gets a file of its own, named by its ID, and goes back below 48 KB) or a relayout of its kind. Parts have one file each, `data/parts/<prefix>/<rest of the number>.json`, the same file as in the parts library: the part number is written exactly in the file, and the file name is only a safe form of it |
| Project-wide data | One file per area (`data/<area>.json`): settings, numbering, forms in use |
| Properties | A JSON object per object, keyed by property ID, in a fixed order; empty means not set, so inherited values still apply |
| Multilingual values | A small JSON object per value, one entry per language |
| Large values | Long texts and notes as values of their own lines; embedded files in `documents/` by hash |
| Order | Lists keep their order in an `order.json` beside the records, so adding a record does not rewrite the others |

**Engineering and graphics of a page.** The rule of plan [3.25](../roadmap/plans/3-25-readable-files.md#2-engineering-and-graphics-apart):
what any check, report, connection or cross-reference reads is engineering, what is only drawn is graphics. The
readers of each `Page` field in `netlist`, `analysis`, the checks, the reports, `references`, `functions` and
`device_boxes` (directly or through the helpers they call: `text::function_text`, `frame::of_page`, `conndef`,
`cabledef`, `structure_boxes`, `properties`, `translation`):

| Field | Read by | Side |
| --- | --- | --- |
| `id`, `name`, `kind` | netlist, analysis, checks, reports, references, device boxes | Engineering |
| `description`, `designation`, structure (`assignment` to `product`), `section`, `values` | reports, properties, checks (translations), netlist (`values`) | Engineering |
| `frame` | references, checks and reports (`frame::of_page`: the columns of cross-references) | Engineering |
| `title_block`, `scale`, `grid`, `locked`, `generated`, `condition`, `plan`, `model`, `report` | none; page properties, kept with them | Engineering |
| `symbols`, `wires`, `junctions`, `conn_defs`, `cable_defs`, `structure_boxes`, `macro_boxes`, `moved_lines` | netlist, checks, reports, references, functions, device boxes | Engineering |
| `regions` | structure (identifiers), properties (region values), checks | Engineering |
| `texts` | reports (path function texts, `text::function_text`), checks (the translations check counts every text) | Engineering, against the plan's table |
| `extra` (fields of a newer version) | unknown | Engineering |
| `shapes`, `dimensions`, `images`, `ref_drawings`, `document` | none | Graphics |

Free texts stay in the page file: the check of the translations reads the text of every one, and a path function
text gives the functions of its column their function text. The revision marks (`revision::pending`, a query of the
analysis) compare whole pages with the released revision, drawing included: they are a comparison, not a reader of
fields, and read both files (with pages on demand they compare the graphics by hash, [plan 3.27](../roadmap/plans/3-27-open-cache.md#6-graphics-on-demand-33)). A test lists every field
with its side and does not compile for a new one (`storage::graphics`). The graphics files came with split layout 4
and folder layout 7: older builds refuse them, and the first save or commit of an older folder or split project writes
every page file in full, with the graphics files beside it. A page keeps its graphics file, empty once its drawing is
erased, until the page goes: git stops at a file one branch removed and the other changed. A page file that still holds
graphics (layout 3, or a git merge of one with a file of layout 4) is joined with the graphics file by id; a document
that differs between the two is reported and the project is not opened.

**Readers of the drawn fields (plan [3.27](../roadmap/plans/3-27-open-cache.md#6-graphics-on-demand-33), PR 7).**
Before the graphics of a page can stay on disk until it is shown, every read and write of `document`, `shapes`,
`dimensions`, `images` and `ref_drawings` goes through the accessors of `Page` (`openecraft_model::model::page_graphics`):
`graphics()` (loads; jobs, commands, exports), `graphics_mut()` (an edit), `graphics_ready()` (what drawing uses: none
and a load requested while on disk), `graphics_if_loaded()` (never loads), `has_graphics()` and `with_graphics(f)`
(whole-project readers: loads for one call). `PageGraphics::parts` is the one list of the five fields; comparison,
`assign` and the graphics file (`storage::graphics::Graphics`) are built on it, and the test of the sides of `Page`
fails for a drawn field that `PageGraphics::FIELDS` lacks. Since the last part of PR 7 the fields are private, still
loaded, and the accessors borrow them: only `model/page_graphics` names them, there also `Page::same_engineering`
(the engineering comparison of the split files, which names every field of `Page`). The readers moved crate by crate;
`openecraft/src/conventions/graphics_fields.txt` counts the direct uses per file and only lets them fall (it lists
`model/page_graphics` alone now): `.document`, `.shapes`, `.dimensions`, `.images` and
`.ref_drawings` that are not a method call, outside comments and strings, and the five names passed to a macro of the
same file (`take_list!` of `options` and `page_objects!` of the engine expanded to `pg.shapes` before they were given
the accessors; `verify` and
`subproject` renumber the drawn IDs through `graphics_mut()`). Fields of the same names of other types are not counted (`OTHER_HOLDERS`: the clipboard `Clip`
of copy, macros and page templates, the reference drawings of levels, `ModelView::dimensions`, import results, the PDF
writer's images, `self`). The uses of a page's fields when the accessors came:

| Crate | Uses | Kind: files |
| --- | --- | --- |
| `openecraft-core` | 0 | Moved to the accessors in #666, 49 uses: `graphics()` for reading, `graphics_mut()` for edits and fresh IDs, `with_graphics` for the whole-project readers `revision::compare`, `compare::used_ids` and `verify::ids` (through `options::item_ids_with`). Left for later: drawing (`render`, `spatial`) reads through `graphics()` until the canvas takes `graphics_ready()` (PR 8), and `ref_drawing::all` (references to the drawings of every page) through `graphics()` (the last part of PR 7 left it there: it returns references into the pages). Drawing and export: `render` (the `Draw` of a page: canvas, SVG, PDF, print, page pictures), `spatial` (the R-tree of hit tests and snaps), `dxf` (a reference drawing exported). Editing: `grips`, `ref_drawing`, `arrange` (IDs of the items). Comparison: `revision::compare` (`document` and the reference drawings named, the lists compared item by item; read by `revision::pending`, a query of the analysis), `compare` (project comparison, fresh IDs from `options::item_ids`). IDs: `verify` (the repair renumbers duplicate IDs), `subproject` (inserted pages renumbered) and `compare` (a page taken from another project), all three through `options::item_ids_mut`, which walks the lists of `item_ids` with `graphics_mut()`. Test helper: `store/conformance`. Never keeps loaded: `storage::graphics` (`file_of` and `same_drawing`, the save of the split files: graphics on disk of the folder saved keep their file, others are read for the call through `try_with_graphics`, PR 9); `combined` (a merge) through the accessors |
| `openecraft-model` | 5 | Accessors: `model/page_graphics` (5, the accessors themselves). Moved in the last part of PR 7 (31 uses): editing: `graphics` (layers of drawn objects: find, rename, count) through `graphics()` / `graphics_mut()`, `options` (`put` and `take_list!` of parked content, `take_list!` given the list itself) through `graphics_mut()`. IDs: `options::item_ids` (read by `verify`, `compare`, `subproject` and the options; through the accessors in #666: `item_ids_with` reads the drawn lists from the graphics passed in, `item_ids_mut` renumbers). Engine: `engine/object` (object counts; the lists of `page_objects!`, given as a read and a write path, the drawn ones `graphics().shapes()` and `graphics_mut().shapes_mut()`). `Page::is_empty` through the accessors |
| `openecraft-design` | 0 | Editing: `ops` (find, move, rotate, delete, copy to the clipboard, paste, insert a document), moved to `graphics()` / `graphics_mut()` (21 uses); a move, turn, delete or copy takes the drawn fields only when the selection holds a drawn item (`selects_drawn`) |
| `openecraft-canvas` | 0 | Drawing and editing: `editor` (hit tests, paste placement, draw tools, images under the cursor), moved (14 uses): the hit test of a frame (`hit`: hover, cursor, status line, simulation hover), the key of the spatial index, image textures, the status line (dimension text) and the hover frame (`ready_bounds`: `ops::item_bounds` while the drawn fields are loaded; while not, no frame for shapes, dimensions and images and the other items framed without them) through `graphics_ready()`; the hit test of a user action (`hit_for_action`: click, right click, drag start, simulation click) through `graphics()`; the draw tools through `graphics_mut()`; paste placement (`paste_at`: `holds_copy`) through `graphics()`, one user action, only when the clip holds drawn items; `show_item`, `select_items`, select all and the window selection through `ops::item_bounds` / `all_ids`, which read them through `graphics()` since #730 (one user action each); `ready_bounds` keeps its own list of the kinds not drawn by their own data until `item_bounds` takes the drawn fields as a parameter |
| `openecraft` (editor) | 0 | Editing: `app/pages_ui` (save the document of a page, moved to `graphics()` in the last part of PR 7; inserting the document moved to `openecraft-panes` `app/pages_ui`). `app/drawing_ui` (property panels of a shape, dimension, image) moved to `graphics_ready()`: the item is found in loaded fields only and edited as a copy, opened as an operation (`open_object`) only when it changed; `app/windows` (the document shown in the page properties) moved to `graphics_ready()` (4 uses) |
| `openecraft-session` | 0 | `Session::page_items` (what deleting a page loses), moved to `graphics()` for the command and `graphics_ready()` for its confirmation (4 uses); it counts every drawn field from `PageGraphics::parts`, reference drawings too |
| `openecraft-api` | 0 | Moved to the accessors in #666, 2 uses (`graphics()`). Commands: `builtin/common` (page JSON: name of the document), `builtin/pages` (shapes of a page as JSON) |
| `openecraft-pdf` | 0 | Export: the document of a document page attached, moved to `with_graphics` for document pages only (1 use) |
| `openecraft-dxf` | 0 | Import: shapes of a DXF / DWG drawing, moved to `graphics_mut()` (1 use) |
| `openecraft-cli` | 0 | Export: `tools/sheets` (the document of a page saved), moved to `graphics()` (1 use) |
| `openecraft-epr` | 0 | Import: shapes and pictures of an EPLAN page, moved to `graphics_mut()` (9 uses) |

No check and no report reads a drawn field: inside the analysis only `revision::pending` (through `revision::compare`)
reaches them, and the repair of `verify` renumbers the IDs of drawn objects through `graphics_mut()`. Since PR 8 the
check of duplicate IDs, `Project::object_ids` and `fix_next_id` take the drawn IDs from `Page::drawn_ids` (the
summary of a page on disk, no load), and the revision marks compare the drawing of a page on disk by hash. Tests read
the fields directly and are not counted.

**Graphics on demand (plan [3.27](../roadmap/plans/3-27-open-cache.md#6-graphics-on-demand-33), PR 8).** A project
folder opened by a session (`ProjectFolder::load`, from the files or the open cache, folder layout 11) keeps the
drawing of every page whose page file holds the engineering only on disk: `Page::put_on_disk` gives the page a
`DiskCell` (the page's graphics file through the folder's `FolderGraphics`, the BLAKE3 hash of its stamp and a
`Summary`: the drawn IDs and counts, the layers of the drawn items and whether it holds a document; a file that
cannot be parsed at the open is `Summary::unread`, not empty), shared by every clone of the page. An open of the
files still reads each graphics file once, for its stamp and the summary, but parses no drawing and reads no embedded
file it names; an open from the open cache reads none (PR 11): the cache keeps, by page, the hash, the summary and the
embedded files named of each graphics file (`cache::Drawn`), taken for a file whose stamp has that hash (one
changed since is read alone), and only the presence of those embedded files is checked. The highest drawn ID of
the summaries passes the ID counter as `fix_next_id` does for a project read whole.
`graphics()` loads (once, for all clones; `FolderGraphics::loaded` counts the loads), `graphics_mut()` takes
the drawing into the page, `with_graphics` loads for one call, `graphics_if_loaded`, `has_graphics`, `drawn_ids`,
`drawn_counts`, `drawn_layers` and `may_hold_drawn` never load; the layer lists (`layer_names`, `layer_count`,
`item_layer`, the renames) read `drawn_layers` and load only a page whose layers a rename changes. Two clones of a page on disk are equal without loading; the engine's
search by ID skips a page on disk whose summary lacks the ID, and its diff of two pages of the same file skips the drawn
lists. `Serialize` of a page on disk writes its drawing (loaded for the call), except in its engineering file; one whose
file cannot be read is an error (`Page::try_with_graphics`), as is its graphics file in the split files of any other
save (`Page::graphics_checked`): no copy is written without the drawing.

- **Saves:** inside `graphics_left_on(source)` (the whole save of the folder and `ProjectFolderStore::changes`) a
  page on disk not loaded, or whose file is damaged, keeps its graphics file (`Page::graphics_stay`); any other save
  (Save as into another folder, `.oec`, `.oecp`, archives) reads the drawing for the call and keeps nothing loaded
  (`storage::graphics::file_of` and `same_drawing` through `Page::try_with_graphics`, PR 9). Before a save removes or writes over a
  graphics file, the pages on disk of that file still held (undo steps) are loaded (`FolderGraphics::keep`), so an
  undo of a deleted page still has its drawing; a file such a page cannot read is not removed. While pages are on disk a whole save removes no embedded file.
- **Foreign changes:** a load whose file differs from the stamp, or finds no file beside its page file (a branch without the drawing),
  takes the file (no file: an empty drawing, editable), notes it once (`FolderGraphics::take_changed`, shown by the
  session as a note) and records the file as seen, so the next save writes over it without counting it foreign. A file that cannot be parsed marks the
  drawing failed (`Page::graphics_failed`, shown on the page by the editor), also when a whole-project reader met
  it (`with_graphics`); its graphics file is never written. An export that reads such a drawing fails naming the page
  (`page_graphics::drawings_read` around every exporter of `Plugins`, printing and the share link), every file of the whole
  project is written from `Project::checked_json` (`to_json` gives an empty text), an operation on a drawn object of the
  page is refused, and the revision marks mark no drawn change of
  it (what changed is not known). A file gone with its page or the whole folder (moved, a drive unplugged), or one
  with a field of a newer version, fails too. The session tries the file again when the page is shown anew
  (`Page::retry_graphics`). The recovery copy of such a project holds the reason instead of the project
  (`archive::not_packed`), or nothing when the folder has every change.
- **Unloading:** the session keeps the drawings of the 32 pages shown last (`model::RecentPages`) and drops the
  others' that are on disk in the folder it saves to, unchanged and still those of their files as the folder last read
  or wrote them (`GraphicsSource::holds`), in the project, the history's committed copy and the copy of the folder
  the session writes against (`Project::unload_graphics`); the pages a front end shows beside the one worked in
  (second pages, `Session::show_also`) count as shown. A drawing of another folder (a page copied from another project)
  stays loaded: it is not read again from a folder that may change or go. Drawings also go after many files were read
  without a page shown (an export), at most once a minute, and none goes while a step of a fold is stopped. The copies
  of a page take one cell again (`GraphicsSource::register`; a cell held already, rebound after Save as, is listed as
  it is), so that they read the file once. Edited drawings the folder's files hold
  again (saved) go back on disk when a page leaves the list (`FolderGraphics::binder`, `Project::bind_graphics`, in
  the project, the history and the copy of the folder alike).
- **Whole-project readers (PR 9):** `render::draw_page` (SVG, PDF, DXF, print, page pictures, the PDF of an archive)
  reads a drawing on disk through `with_graphics`, so an export of every page holds one drawing at a time and leaves
  loaded only the pages the editor shows (`draw_page_with_core_labels`, the canvas, keeps `graphics()`); the
  archives and the other saves read through `storage::graphics::file_of`; the project comparison
  (`revision::compare`) and the data check (`verify`: drawn IDs from the summaries) load none. The editor writes an
  archive on a job, as it does exports. `FolderGraphics::held` counts the drawings of a folder held loaded.
- **Save as:** a cell's file can change folder (`DiskCell::rebind`, for every clone). After a save into another
  folder the session (`Session::attach_store`) and the command line call `FolderGraphics::adopt`: every cell of the
  folders the pages were read from and of the folder saved to before (pages, undo steps, copies:
  `GraphicsSource::cells`) whose drawing the new folder's
  file holds (same hash, or read once and hashed) reads that file from now on, unloaded; one the new folder lacks
  (an undo step of a deleted page) is loaded, so the old folder may go. Drawings held in memory go on disk where the
  new files hold them (`binder`). Saved as `.oec` or `.oecp`, the drawings on disk are loaded
  (`layout::hold_drawings`): the file holds them all; a project detached from its folder keeps them on disk. A read
  that keeps nothing (`with_graphics`, on a job) and the load of a cell before a save writes its file take a lock of
  the cell in turn: the job reads the file as it was. Equality of a page on disk not loaded and one in memory
  compares the file's hash with that of the drawing in memory before it loads.
- **Revision marks:** `revision::compare_drawn` compares a pair where either page is on disk by the hash of the
  graphics file (`GraphicsSource::file_hash` of the folder: `storage::graphics_file`, as the split writes it;
  that of the released pages computed once per revision) and loads the drawings, for one call, only where they
  differ; the changes of the drawn lists are kept by the hashes of both sides (`revision::Drawn`), so a later
  refresh loads them again only when a side changed.
- **External plugins (PR 10):** an entry of an external plugin that declares `"graphics": false` (its own, or the
  plugin's in `plugin.json`) gets the project in the engineering form (`graphics_apart` around all of it: also the
  pages of revisions and of their projects, which share the cells of the pages they were taken of, and the pages parked by
  model options), so nothing is loaded for it. The pages of a command's answer keep the drawing of the page sent
  with their ID (`Project::keep_drawings_of`, `Page::keep_drawing_of`; pages and parked pages across both, the pages
  of a revision or its project with those of the one sent it stands for, by name in order, a renamed one by place
  among those no name took, and those of a revision the command adds with the pages): one answered without a drawing
  in the engineering form, or with the drawing of the page's graphics file by its hash (`DiskCell::hash_of`), takes
  the sent page's cell, so it stays on disk and is not written; a drawing answered in the engineering form for a page
  sent without one is refused. The engine's diff copies no drawn list of two pages of the same file (`copy_objects`).


**Group files (built so far).** Cables and harnesses, the kinds already keyed by ID, are in group files since
split layout 5 and folder layout 8 (`storage::Rule::Group`): `data/cables/0.16-31.json` holds the cables whose IDs
are counters 16 to 31 of client 0, a JSON object keyed by `"client.counter"` in the order of the IDs, each record
with its ID as its first line; `data/cables/order.json` keeps the order of the cable list. The path follows from
the ID alone, so a record never changes file when others are added or removed. A record above 64 KB in the
canonical form is in `data/cables/0.52.json`; it keeps that file down to 48 KB and goes back to its group below
(`storage::split_in`: the store says which files it has, `ProjectStore::changes`, and a folder or split project
saved without its stamps looks at the files on disk; the archive of a folder keeps the files the folder has; only
a split without any files, such as `storage::split` of a new archive, decides by the 64 KB alone). The merge
driver merges a group file record by record, and a group file new on both branches holds the records both added;
the same ID added on both is a conflict. A group file whose last record goes stays as `{}` while its kind has
records, so that a branch removing it and one adding to its range merge; it goes when the kind has none left. The property values of the objects are in group files of their own
since split layout 7 and folder layout 21 (`data/property_rows/0.256-511.json`, 256 objects a file, [#1211](https://github.com/nilres/OpenECraft/issues/1211)):
a record per object, `{"id": 17, "values": {"0.12": …, "3.65536[2]": …}}`, its values one JSON object keyed by
property ID (an index in brackets), without an order file; the index keeps only rows this version cannot place
(`property_rows_rest`). An edit of a value rewrites the group file of its object, not the index.

Stale files go by what the store holds, not by the project before: a commit that writes a kind removes every file
of the kind's records the new files do not hold (a record file of layout 4 a merge brought in, the second copy of a
record a merge left in a group and an own file). A group file another program changed (another editor, the
command line) is merged record by record into the commit (`ProjectFolder::commit`, `storage::save_tracked`); the
editor takes the result over when it reads the project again, and one record changed on both sides keeps their file
and counts it as foreign, as for every file. A whole save without the project saved before (`ProjectFolder::save`)
does not merge: it keeps the changed file and counts it. A record file of layout 4 another program changed holds
its kind back: the commit writes nothing of the kind (counted as foreign), so its records are neither lost nor read
twice; the first commit after the project was read again writes the kind. A record a branch of layout 4 removed is a
conflict of the order when merged with a branch of layout 5 (`[0.20]`): git cannot tell the merge driver that the
record file went, so the record stays in the group file and has to be deleted again. Not built yet:
the group size is fixed at 16 (the project setting of 1, 16, 64 or 256 comes with the relayout command), and the
ranges are plain aligned ranges of the client's counter, not kind blocks: every kind takes its IDs from one
counter, so a group file of cables holds few cables until `Project::new_id` reserves blocks per kind (with the
devices, plan 3.25 PR 5). The record files of layout 4 (`data/cables/<x>/<id>.json`, the order naming them by the
number of the ID) are read, and the first save or commit writes the group files and removes them; older builds
refuse the result by its index layout, archives included, so the archive version stays.

**Part files (built).** Since split layout 6 and folder layout 9 every part has a file named by its number
(`storage::Rule::Part`, `storage::part_file`): `data/parts/SIE/3RT2015-1BB41.json`, in the folder of the prefix (the
text before the first `.` of the number, in upper case; `_` for a number without one). The file holds the number
exactly as its second line; the name is only a safe form of it and readers never take the number from it. The name
is ASCII: every byte of the UTF-8 number outside letters, digits and `` -_+=.#()[]{},;'!@$&^`` is written `%` and two
hex digits (`%` and `~` too), so no file system normalizes a name (NFC, NFD), folds its case or counts it longer,
and the browser's file access takes every name; a leading dot, a leading or trailing space and a trailing dot are
written so as well (hidden files, names Windows trims). A reserved name of Windows (`CON`, `PRN`, `AUX`, `NUL`,
`COM0` to `COM9`, `LPT0` to `LPT9`, and `CONIN$`, `CONOUT$`, which git for Windows refuses, also with an extension)
gets a `%` before it. A prefix of one letter `A` to `F` is
written `%41` to `%46`, as the folders `a` to `f` of the part files before layout 6 are the same folders where case
is ignored. The prefix folder is cut to 16 characters and the file name to 60; a number with a lower-case letter,
or a name that was cut, gets `~` and 8 hex digits of the BLAKE3 hash of the exact number (within the 60), so two
numbers that differ only in case never share a file on Windows or macOS and a part path stays about as long as the
record names before it (`library/general/part/` and at most 82 characters). In a project folder the part is in its library file (3.4) of the same path below
`library/general/part/`, which holds the part file as its `item`; the order of the parts stays in
`data/parts/order.json` and `library/general/part.order.json`. The merge driver merges a part file and its library
file field by field as a part and the order by name; the first save or commit of a folder before layout 9 adds the
lines that give the library files of the parts the driver (`library/*/part/**/*.json merge=openecraft`, and
`library/*/*.order.json merge=openecraft` for the orders of every kind; folders of layout 9 and 10 have a line
`library/*/part.order.json merge=openecraft` of their own, which stays) to its `.gitattributes`, keeping the user's lines. Older part files
(`data/parts/<x>/<name>~<hash>.json`, the library file without the folder) are read, and the first save or commit
that writes the parts removes them; older builds refuse the result by its index layout, archives included, so the
archive version stays. A part in an old file and in its file of this layout (a merge of a branch of each layout,
which git sees as two files) is read once, from the file of this layout, and the next save of the parts removes the
old one. A part a branch of the older layout removed is a conflict of the merged order of the parts when the other
branch wrote the part files (the old name, a hash, does not say which part file is the same part), so that the
removal is not lost without a word, as for the cables of layout 4. An old file another program changed meanwhile (a pull) goes if its part equals the new file's; otherwise
a project folder writes no part file in that commit (the parts stay in their old files until they are read again,
counted as foreign) and a split project's save names it changed by both, as for the record files of layout 4. The check `part_number_case` warns
about part numbers of a project that differ only in case (3.10). `check_files`
(`storage::file_check`) names a part in a file its number does not name (`wrong_file`). Not built yet: the parts
database of the editor in the same files.

**Search index of the parts (built, 3.10).** `store::parts_index`: `.cache/parts-index.json` holds, for every
library file of a part, its stamp (`storage::stamps`), the number written in it and the
searched text (`Part::text_fields` in lower case, one per line), under a header with format, version, the names
of the searched fields and a fingerprint of the build (the Unicode version); a time before 1970 is left out of a stamp, so that file is
read again at every refresh. Opening it (`ProjectFolderStore::parts_index`) reads only the files whose stamps no longer
hold, each once, and writes the index back when it changed; a missing, damaged or other-version index is rebuilt
from the part files, and nothing about it is ever an error. A folder whose `.cache/` cannot be written, or whose
`.cache/` or index is a link, gets none; `.cache/` gets a `.gitignore` of `*` before anything else, and the index
is written through a new temporary file of a random name, then renamed. A search through it (`PartsIndex::narrowing` against the parts in memory at that
moment, by position, then `Narrowing::search` or `filter_text`) leaves out only the parts in memory whose searched text is that of their indexed file and lacks a word of
the query, and runs the query on the rest, so its hits equal those without it; a part edited in memory, or whose
file another program changed, is always searched, and parts that share a number are each judged by their own text; only the searched fields
are compared, never a model or picture. The editor keeps the index read from disk per history state, and the
narrowing too until an edit not committed yet changes the searched text of a part (`Narrowing::fits`). The command line and MCP (`parts_search` without a server) and
the text filter of the project's parts in the editor's parts pane use it.

**Parts folders (built, 3.10, #1071).** `store::parts_folder`: the parts of a manufacturer catalog, of a parts database
or of an export, outside a project, in the same part files. `catalog.json` holds the catalog (`catalog`: id, name,
manufacturer, version, licence, links) and the links every part gets (`part_links`); `parts/<prefix>/<rest>.json`
is the library file of a part as a project folder writes it below `library/general/part/`, so a part file moves
between a project and a parts folder as it is. Beside a part file are its picture (`<rest>.jpg`, the JPEG the part
holds in base64) and its 3D model (`<rest>.mesh.json`, the mesh written by `storage::canonical`); its other files
(datasheets, manuals) are in `files/<prefix>/<rest>/<name>`. `read` puts them into the part in memory (picture,
`model_3d`, an attachment per file of its folder with the path as its `id`), and `write` takes them out again, so
nothing that reads parts changes and a model or picture never makes a part file long. A part without a licence takes
the one of `catalog.json`. `check` is the quality gate over a folder: a file that is no part, picture or model
(`read`), a part file under another name than its number's (`file_name`) or not in the canonical form (`canonical`),
a picture or model inside a part file (`beside`), a part in a file named as a model (`clash`, which `write`
refuses: `ACME.K1.MESH` beside `ACME.K1` where case is ignored), a file of no part (`stray`), and `quality::check_parts` over the
parts as read (`part`, `duplicate`, `number_case`, the warning `current_power`). A missing licence is an error only for
the shared parts of OpenECraft (its argument `shared`: the bundled catalogs and what is offered to them). The command line runs it as
`check_parts`, and a test runs it over the bundled catalogs (`crates/openecraft-parts/catalogs/<id>/`, embedded by the
`build.rs` of `openecraft-parts`). `sync` makes a folder hold a list of parts and no other: it writes only the files
whose content differs (`\r\n` of a checkout counts as `\n`), through a temporary file, and removes the part files,
pictures and models of parts gone; `catalog.json`, `.cache/` and `files/` stay. `update` writes only the edits of a
list since a base (the parts changed, the numbers removed), so parts another program added or changed meanwhile stay.
The editor keeps its parts database in parts folders (`openecraft_panes::parts_folders`): a list in the settings, one
active, `parts/default/` of the app's data first (a folder of the private file system in the browser); the first
start moves the database of the app's store there, checks that every part reads back as it was and leaves the stored
value; *Reset* starts a new empty folder. A parts folder opens from its search index (`store::parts_index::open_in`
over `parts/`, which also keeps a summary of each part: the fields of the tree, its filter, the search, the update
check of the data portal, the choice of accessories and the insert center) and reads a part file when the part is used (`parts_folder::read_part`, `PartsDb::get`); a
save compares only the parts read since the last one (`PartsDb::changes_since`) and writes them with `update`. The
parts server keeps its parts and catalogs in parts folders too, one per catalog below `--parts`
(`parts-server/src/storage/catalog_folders.rs`), with an index of its own in `.cache/` (`parts_index::open_index`), and its
database the rest (users, history, files). The attached files of a part are written beside it as well; the database
keeps them too and serves them by their id. The server looks for changes other programs make to these folders at an
interval (`parts-server/src/storage/outside.rs`): a listing compared with the times and sizes it saw last, then the
changed parts read and stored like any change.

**Variants in the part file (built, 2.22).** The variants of a part are in its part file: a list `variants` beside
the `item`, in an envelope of format 2 (a file without variants stays in format 1, byte for byte):

```json
{
  "format": 2,
  "kind": "part",
  "key": "ACME.K1",
  "item": { "number": "ACME.K1", "description": "Contactor", "voltage": "24 V", "weight": 0.4 },
  "variants": [
    { "variant": "2", "number": "ACME.K1-V2", "voltage": "230 V" },
    { "variant": "3", "number": "ACME.K1-V3", "weight": 0, "description": null }
  ]
}
```

An entry names its ID, its part number and the fields that differ. A field it names is the variant's own, also when
it is empty or zero; `null` sets the default of the field; a field it does not name is the base's. `revision`,
`modified` and `portal_id` are never taken from the base. `openecraft_parts::variant::PartRecord` is the one place that
reads such a file: it gives every variant as a whole part with `variant_of` (the base) and `variant` (the ID), so the
index, the search, the tree, the server, the zip import and the bundled catalogs know no second rule. The files
beside a variant are named by its own number; without one of its own it has the picture, the model and the files of
its base, unless its entry names `picture`, `model_3d` or `attachments`. `update` writes the whole file of every part
it touches: a variant not among the changes keeps the fields its entry names and follows the base in the others
(`variant::follow`), one that would not come back as it is gets a file of its own, and nothing is removed before the
files written read back as they should. A file with variants that does not read, or of a newer format, is never
written over. Variants of a removed base, or of one in another folder, are whole parts in files of their own. The
gate finds an entry that does not read and an ID given twice (`variant`). A variant in a file of its own without an
ID (`variant_of` with only the fields that differ, as development builds wrote it) is made whole when the folder is
read (`variant::adopt`) and goes into the file of its base when it is saved next. A project folder keeps each part it
uses, a variant too, in a whole file of its own and refuses a file of format 2.

**One property per line, not one file per object.** Every property of a record, a page and each symbol or wire on
it is one line in a fixed key order, defaults left out; points and lists of numbers stay inline (`{"x": 120, "y": 80}`, `[12, 15, 18]`), a list of points has one
point per line, and length never changes the layout. Moving a symbol or renaming a device is a one-line diff and the merge
driver (`merge_project_file`) merges two branches by line and record. Splitting further, a file per symbol or per
device, would give the same diffs with hundreds of thousands of files in a large project, and git, sync tools and an open
without the cache would handle them all: a 2,000-page project with 80,000 devices is 84,000 files with one file per record and about 7,000 with
groups of 16. Files are written to a temporary file and renamed, through the save journal, so a save is all or nothing.
Plan [3.25](../roadmap/plans/3-25-readable-files.md) builds this form.

**Every object is keyed by a hidden ID.** No user-facing value is ever a key or a reference. In the files an ID is
written `"client.counter"` (`"3.17"`: object 17 of client 3); in memory it is a 64-bit number ([ADR 0001](../adr/0001-object-ids.md)).
The point placed for the number of a wire is not counted: its ID is that of the wire with the top bit of the counter
set, so that two computers or branches that place it give it the same one, and the counter does not follow it.

- Every object has a hidden ID: objects, geometry, connectivity, links, operations, snapshots, library items,
  documents and models. A record's file follows from its ID (its group's range, or the ID itself for a large record).
- Objects refer to each other only by these IDs. A function points to its device by the device's ID; a definition
  point points to its line, or for an unplaced connection to its two connection points, by their IDs.
- Device tags, page numbers, terminal numbers and other names are stored as properties. Renaming one changes a
  value, never a key or a file name, so no other object changes.
- Exports and interchange files keep the IDs, so an export can be imported again without breaking references.

**Backends**

- A small `ProjectStore` interface over the files: the project folder, the single `.oec` file, the `.oecz` archive
  and memory (tests, the website). They hold the same project and convert both ways, keeping their IDs.
- Features that look like a database's (history, revisions and comparisons, branches, queries on large projects)
  are built on the files, the operation journal and in-memory indexes; the rest of the engine knows no backend.
- One test suite runs on every backend. A database backend can be added behind the same interface if a measured need
  appears; none is planned. SQLite may serve only as a rebuildable index in `.cache/`.

## Interchange

- `.oec` (one file) and `.oecz` (an archive) hold the same project as the folder and convert both ways.
- A project folder can live on a network share. Only one app ever writes its files there, the host of the session
  (section [Collaboration on a network share](collaboration.md#collaboration-on-a-network-share)), because file
  locks are unreliable when several computers write to a share.
- A folder synchronised by a cloud service (OneDrive, Dropbox, Google Drive) serves one user at a time: the service
  copies files late and cannot create a session file exclusively, so two computers could each host and the service
  would make conflict copies. The editor recognises such a folder, warns, and offers the project server or git for
  a team.

Resolves [AG-22](coverage.md#ag-22-exchange-foreign-ids-import-mapping-external-editing-export-profiles).

Importers and exporters are plugins ([automation.md](automation.md#extension-points)); what follows is what the
engine gives them so that every format behaves alike.

**Foreign keys.** Records of the kind `foreign_keys` hold (object ID, system, foreign ID), unique on (system, foreign ID).
A system is a name such as a PLC exchange format, an automation markup language, a spreadsheet round trip or a
customer's ERP. A foreign key is data of the project: it is set by an operation, so it is logged, undone and shared,
and an object can have one per system. The keys of each system are a file of their own since split layout 8 and folder layout 23
(`data/foreign_keys/<x>/<system>~<hash>.json`, one entry per foreign ID; the index of layout 7 and before held them all),
so a re-import that changes the keys of one system rewrites only its file, and two branches that record different
keys of a system merge key by key. In memory the keys of a system are shared between copies of the project until one
of them changes them, with an index by object beside the map by foreign ID, built the first time an object is looked
up: an import or an export of 100,000 rows finds each key without a search through the system (part of the speed
benchmark).

**Import.** An importer reads a file and produces **proposed operations**, never writes:

1. *Match.* Each record is matched to an existing object first by foreign key, then by the key of the **import
   scheme** (library kind `import_scheme`) for its kind (a format expression such as the device tag, as for unrelated projects in
   [queries.md](queries.md#comparison)), else it is new. Ambiguous matches are listed, not guessed.
2. *Map.* The scheme's **field assignment** maps columns or elements of the file to property IDs, with a conversion
   expression of the format language over the column's `value` and a status per field (found, missing,
   invalid: the conversion cannot be read or fails, the column is left out; ignored) ([E-16-176](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/16-panel-layout.md),
   [E-18-111](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md)). The **import rules** of the scheme say what to do with an empty
   value (keep the filled one), an object in the project and not in the file (leave, mark, delete) and which
   property is the key ([E-10-068](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md), [E-16-177](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/16-panel-layout.md),
   [E-13-068](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/13-parts.md), [E-13-088](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/13-parts.md)).
3. *Preview.* The result is a diff of operations (added, changed, deleted, with old and new values) shown for
   acceptance; accepting applies it as one batch and one undo step, with validation in `report` mode
   ([properties.md](properties.md#validation-and-protection)). A rejected row changes nothing.
4. *Record.* New objects get their foreign key for the system.

**External editing** ([E-21-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md), [E-21-011](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md))
is an export with the object IDs as foreign keys of the system `openecraft`, followed by an import by that key: no
scheme key is needed, and a row whose object was deleted meanwhile is reported.

**Export profile.** One scheme per target (library kind `export_profile`): the exporter, the object set, columns or fields as
formats, the languages ([properties.md](properties.md#translation)), the characters the target accepts and which
foreign-key system to write. Profiles cover labels and signs, manufacturing and production files and the exchange
formats ([E-21-068](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md), [E-26-057](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/26-manufacturing.md),
[E-26-062](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/26-manufacturing.md)); the exporter only takes the profile as parameters. Shipped
profiles are library items that can be copied and changed.

**Open question 7** (which exports keep the IDs) is decided as follows. OpenECraft's own formats keep the IDs. An
interchange format that has a place for a globally unique identifier ([E-10-062](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md))
gets one **derived from the project ID and the object ID** (a name-based UUID), so nothing is stored and the same
object always gets the same GUID; the import maps it back by the system `openecraft`. Formats without such a place
get no ID and are matched by scheme key. `open-questions.md` item 7 can be closed with this.

Pictures, documents and master data of a format that are not project data (an archive of the data portal, a
catalog file) are read by importers into library items or parts, not into the project's objects
([E-21-080](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md), [E-13-088](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/13-parts.md)).

## Settings and maintenance

Resolves [AG-24](coverage.md#ag-24-settings-levels-and-project-maintenance).

**Levels.** A setting is a property with a definition, so the override levels of
[properties.md](properties.md#property-definitions) apply: program default, company (a master library's
`schemes/settings` item), workstation, user and project. The **project's settings are properties of the project
record**, stored with the project and shared in a session; the other levels are files outside the project (the user's
and the workstation's profile, the master library), never part of it. A setting shows the level it comes from and
can be reset to the level above ([E-01-010](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)).

**Built (3.23, part 1).** `openecraft_core::settings`: a setting is a built-in property of the project marked as one
(`PropDef::setting`); the project level is its own value (`info.properties`), the levels of this computer are JSON
files of key and value (user: `settings/user.json` in the data folder, workstation: `settings/workstation.json` in the
local data folder, company: the file `OPENECRAFT_COMPANY_SETTINGS` names, until master libraries bring the
`schemes/settings` item), read by the editor and the command line at start and never saved in the project. They
take the slot `Outer` of the resolution order ([properties.md](properties.md#property-definitions)); the browser has only
the program default and the project. Commands `list_settings`, `get_setting`, `set_setting`, `reset_setting`, the tool
`set_setting_level`. The first setting is `project.warn_moved` (1.25); its old field `wire_settings.warn_moved`
is read while the project has no value and cleared when the setting is written, nothing is written when a project
is opened. The other settings move by the same recipe: a row of `properties/builtin.rs` marked `.setting()`, a line
in `builtin_ids.tsv`, the old field read by `settings::legacy` and cleared by `settings::clear_legacy`. Still plain
fields of the project, to move by it: the page separator of `Structures` (`page_separator`,
[#854](https://github.com/nilres/OpenECraft/issues/854)) and the row separator of `CrossRefs` (`row_separator`,
[#1025](https://github.com/nilres/OpenECraft/issues/1025)).

- **Schemes.** A settings scheme is a `schemes/settings` item holding values for a set of settings; applying one is a
  batch that sets those properties. Comparison schemes for settings ([queries.md](queries.md#comparison)) read the
  same properties.
- **Export and import of settings** write and read a scheme item for the chosen levels and areas, including the
  user-level areas that are not properties (property configuration, dialog memory, layouts of panes) as items of
  their own kinds ([E-01-016](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-01-192](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)).

**Maintenance commands.** Each is a command of a built-in plugin, shown in the editor, the command line and MCP, and
is either an operation (undoable) or a job (not undoable, with a backup first, and recorded in the history as a
maintenance entry).

| Command | Kind | What it does |
| --- | --- | --- |
| Compress project | Batch of operations | Removes what a scheme names: unplaced functions and connections, unused data, completed-planning data, optionally limited by a filter of the structure ([E-01-110](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-01-111](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)); previewed as a list |
| Remove unused library items | Batch | Removes items nothing refers to, found through the index of links |
| Remove resolved state | Batch | Drops finding states and counters whose findings or scopes no longer exist ([queries.md](queries.md#checks)) |
| Reorganise | Job | Folds the operation journal into the files, rewrites every file in the current layout, removes files nothing refers to and rebuilds the caches; the integrity check runs after ([E-01-112](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)) |
| Synchronise from a master or another project | Batch | Offers layers, property definitions, arrangements, check schemes, report templates and settings from a source with the diff of the hash and date rules above; the same mechanism as updating a library ([E-01-120](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-01-121](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)) |
| Collect referenced files | Batch | Copies documents and pictures referenced by path into `documents/`, so a backup or archive holds them ([E-01-132](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)) |

Compress never touches what the checks or a released revision need; it refuses and lists the objects instead.

**Built (3.23, #600).** `compress_project` and `remove_resolved_state` are undoable commands of the built-in plugin
`management` (`openecraft_core::maintenance`); `compress_project` lists first (`dry_run`, default true) and removes
parts nothing names, unused structure identifiers and page codes, dictionary entries, property arrangements and
unknown property rows. What the pages of a revision show is kept and listed; the projects of revisions hold parts of their own.
`remove_resolved_state` judges the built-in checks that ran: messages of checks switched off, of message levels
switched off and of plugins stay. `reorganize_project` is a command line / MCP tool (it needs the folder): a copy of the
folder beside it, then a full read and save (`store::layout::reorganize`) and the data check. Not built yet: the
filter by structure and the planning data of compress, removing unused library items and synchronising (3.4),
collecting referenced files, the journal fold and the history entry (3.26); the editor's window offers compress and
resolved state, not reorganise.

## Backups and integrity

**Can a project be damaged?** A half-finished write cannot damage it. Every operation is appended to the operation
journal at once; the files are written through the save journal (changed files beside the old ones, a journal that
names them, then the renames), so after a crash or power cut the project is as it was before the save or after it,
and the operation journal replays what was not folded yet. For a power cut this needs the order of a durable fold:
the new files and the save journal are flushed to the disk before the renames, and the folder after them, before
any journal line is dropped (plan [3.26](../roadmap/plans/3-26-operation-journal.md#folding); built with 3.26 PR 2
for the commits of a project folder; the replay of lines not folded comes with PR 3). Library files are written to a temporary file and
renamed. What can still damage a project is outside the software: a failing disk, a share that reports a write as
done before it is, a bad text merge, or a project copied while it is open. Against these:

- **Integrity check on open:** the hashes of the files against the index, a parse of every file read, and the
  checks of `check_project_data` (IDs used twice, references to missing objects); a full check can be run by hand.
  Built (3.17a): every save and commit records the hashes of the files in `journal/folded.json`, the file the
  operation journal (3.26) takes over, out of git so two branches never conflict on it; opening parses the files
  whose hash differs (all of them without a record) for conflict markers and names the first file the reader
  cannot parse; a record that did not change is not written again, and one that cannot be written does not fail
  the write. Files that differ are listed on every open until this app writes the folder. The hashes are BLAKE3
  (`"blake3"`, 3.27 PR 1); the SHA-256 hashes of the builds before stay beside them (`"hashes"`, for every file the
  record names: taken over from the record for a file whose BLAKE3 hash it has, computed for the others), so that an
  older build still finds only the files really changed; they go with the first release after 3.26. No layout was
  raised: the hashes are not in the project files, and embedded files keep their SHA-256 names.
- **After a git merge** a file that git merged as text, with both versions in it, is named on open, and
  `check_project_data --repair` renumbers IDs used twice. Built (3.17a): the files that differ from the recorded
  hashes come with the loaded project (`Loaded::changed`); the command line answers `open_project`, a
  `save_project` that read changed files in and a command run with `--project` with them and the data check of
  `check_project_data` (`management::data_check`, read only), the editor runs the same check and warns when it
  finds errors. A folder that fails to open at the start is detached from the project the editor restored.
- **One daily backup:** once a day while the project is edited, `backup.oecz` is replaced by a fresh archive of the
  project, written from memory while people keep working. Only this one backup is kept in the project folder;
  keeping older copies is left to git or to the storage the project sits on. Built (3.17a): taken before the first
  save or commit of the day from the project files on disk (those `archive_with` takes), on the calling thread; a
  folder with a damaged file keeps the backup it has, a failed backup is tried again ten minutes later, and a
  folder larger than an archive can be read back with (1 GB) gets none. Reading the date of a backup unpacks its
  `manifest.json` alone.
- **Before an upgrade** the backup is refreshed, and it is then not replaced for seven days, so the state before the
  upgrade stays at hand. Built (3.17a): a backup written by another version of the app counts as an upgrade (also
  a step back), as does the first backup of a folder without a record (written by a version before 3.17a); a
  backup dated after today (a clock set wrong) is replaced; the
  new backup is taken before the new version writes anything and its `manifest.json` names the date it is kept
  until (`keep_until`).
- **Repair:** a damaged file is restored from the backup and the operations made since are replayed from the
  operation journal and `history/`, so at most the last moment of work is lost.
- **Copying safely:** copying or archiving a project from the app first folds the journal; the `.lock` file warns
  when a project is copied while it is open.
- **Write errors:** when the journal cannot be written (disk full, a lost share or USB drive), the editor keeps the
  operations in memory, turns read-only with a banner that says why, and writes them as soon as it can; a fold that
  fails, or a rename refused because another program holds the file (antivirus, search indexer, sync tools on
  Windows), is retried with backoff. Nothing confirmed is dropped.
  Built (3.26 PR 1): the writer `store::journal` appends each transaction as a line (`engine::journal`) to
  `journal/<client>-<date>-<session>.jsonl` on a thread of its own, flushes to the disk at least once a second,
  keeps lines it cannot write in memory, and appended lines until they are flushed, and reports read-only until
  they are written and flushed to the disk; a failed append or flush goes on in the next part of the segment, so a
  part of a line it left stays a torn last line (lines it wrote whole are written again there, and reading keeps
  the first line of each number of a session). A file held for a moment by another program is tried again in the
  same part before read-only is reported; a folder the file system cannot flush (a network share) is not an error;
  the project folder itself is never made again. A line that would not read back (a number that is not finite) is
  refused when recorded. A writer never continues a segment it did not start. The order of the lines is that of their numbers; the sequence goes on
  after the highest number of every line that is not torn (lines that cannot be parsed, a newer format or an
  unknown op, count too) and the folded number in `journal/seq.json`. That file is the journal's own (the plan
  is amended: it first put the number into `journal/folded.json`): builds before the journal rewrite the integrity record
  on every save and would drop it. A journal with a segment or a number file that cannot be read from the disk (a
  file held by another program) or a number file that does not parse is not opened. Limit: one writer per folder;
  two programs on one folder (the editor and the command line) count from the same number, and reading keeps the
  lines of both and lists the numbers they share (plan PR 5 makes the second program a client of the first).
  Built (3.26 PR 2): the session of a project folder hands every entry of its history's log to the journal (an undo
  or redo with the command `undo` or `redo`) and folds them into the files after 2 s without a commit, after at most
  10 s of commits that keep coming, and at once on Save, close and replacement (`Session::fold_now`, `fold_committed`, `FoldTimes`);
  the editor wakes for the next fold (`Session::fold_due_in`). A fold writes the files of the pages the folded
  transactions touched (the history's change sets, `Changeset::touched_in`: the other pages are neither compared
  nor split, the fields beside the pages are compared) and the record of the hashes and `journal/seq.json` after
  them, as one step of the save journal `store::fold` (`.save/fold.json`: every new file beside its place and
  flushed, then the journal, then the renames, the removals and the flushes of their folders; a rename or removal
  refused by another program is tried again with a growing wait; the next open or commit finishes a step a crash
  stopped after its journal, and the fold counts on from that step). The save journal names the BLAKE3 hashes of the
  new files and of those they replace: a file another program changed after the crash (a `git pull`) stays as it is,
  and the folded number stays with it, so the lines do not count as folded. Then the folded segments of the session go. The first fold after the folder was
  attached compares the whole project, as the commits before did. A journal that cannot be opened or written
  makes every commit fold at once, which keeps the changes instead of turning the editor read-only. A failed fold
  is tried again after 1 s, doubled up to 30 s, and at once after the next commit. The times are no settings of the
  editor yet.
  Built (3.26 PR 3): opening a project folder replays the lines of `journal/` after the folded number
  (`store::replay`, `engine::replay`), in the order of their numbers, over the project of the files. An op whose target
  holds its new value counts as applied (an object that exists for a create, one that is gone for a delete, the place
  taken for a move or reorder, a value equal to the new one), one that holds its old value is applied, and a stale one
  that sets an object, a device row or a setting whole is merged with the files where the two changed different
  properties (a three-way merge of the values as JSON, by key at any depth); anything else is a conflict: the files'
  value stays, the conflict is kept with the op that takes the journal's value (`Session::replay_conflicts`,
  `Session::take_replayed`, one undo step), and a note tells how many. A line therefore replays twice to the same
  project. The hash check (`ProjectFolder::changed_since_fold`: the files as read against `journal/folded.json`)
  tells whether the replay went over foreign changes (a `git pull`, another program). The session folds the replayed
  project at once and then drops the replayed segments; a kill before that replays them again. A run of the command
  line replays the same in memory and writes the changes with its next write, recording the number and dropping the
  segments then. The lines of a session that runs now (another editor, the editor beside a command line run) are
  left to it: a session holds the lock of the operating system on `journal/<client>-<session>.live` while its
  journal is open (`journal::is_live`), and a replay neither applies nor drops its segments and records no number
  at or above its first line, nor does a fold (`journal::live_floor`). Ops of whole fields (written as their names) cannot be replayed and are counted; a segment with a
  damaged line stays and is named. Limits: no dialog per property yet (the files' value is kept until
  `take_replayed`), and a project restored with unsaved changes does not replay. Changes the files lack that the user
  discards (they wait for the newest file format, or a fold failed) leave the journal when the project is closed or
  replaced (`Session::discard_unfolded`, `journal::discard`): the lines of the session and those this client replayed,
  never those of another client.
  Built (3.26 PR 4): before a fold or a replay drops a segment of `journal/`, its lines go to the history
  (`store::journal_history::keep`), `history/<client>/<date>-<session>.jsonl`, by the client, session and day (UTC) of
  each line, in the order of their numbers; a line at or below the highest number of its segment is there already
  (a repeat after a crash), and a torn last line is cut before the next lines. Each history segment is flushed
  before the journal segment goes; a history that cannot be written keeps the journal segment. The first line of a
  segment is its header: the segments of the same client it follows, those with lines no other segment follows
  (one, several after a merge of branches), each with the length of its whole lines then and their BLAKE3 hash, so
  a segment may grow after another followed it and the segments form a graph, as commits do. `journal_history::check`
  names a followed segment that is missing or changed (also by converted line ends), a header or a line that
  cannot be read; `journal_history::ordered` rebuilds the order of the lines of all clients (a segment after the lines it
  saw of those it follows, others by their numbers). A run of the command line keeps the steps it wrote in one
  segment per client, day and branch of git (`cli-<branch>`, `journal_history::run_session`, the branch read from
  `.git/HEAD`), numbered after the journal and that segment, and records the number as folded when no journal
  line waits. Limits: the newest segment of a branch is covered by the chain only once a later one follows it; a
  new segment reads the headers of all segments of its client; library revisions are no entries of their own yet,
  and nothing shows the history or its check yet (3.15).

## Speed of the storage layer

Measured on the synthetic project of `storage/folder/tests.rs` (`large_project_timings`, release, 4 cores, Linux
container on ext4), with today's split format (one file per record, single-line files). Ranges are the lowest and
highest of 2 to 3 runs on 2026-12-02 and 2026-12-03; the container's disk is noisy, so take them as orders of
magnitude, not budgets:

| Project | Files | First save | Save, one page changed | Save, one device changed | Save, nothing changed | Open split / single `.oec` | Netlist | Full analysis |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 500 pages, 20,000 devices | 22,561 | 0.7–2.5 s | 99–141 ms | 191–295 ms | 104–114 ms | 1.3–1.9 s / 0.45–0.66 s | 10–11 ms | 0.35–0.6 s |
| 2,000 pages, 80,000 devices | 84,065 | 7–28 s | 471–546 ms | 871–1,113 ms | 415–538 ms | 2.3–6.5 s / 0.64–0.72 s | 45–74 ms | 6.1–6.3 s |

- A save still compares the whole project to find what changed, so even a save with nothing changed grows with the
  project; the operation journal (3.26) and grouped files (3.25) make it depend only on what changed.
- Opening reads every file: the split files cost about 20 to 70 µs each over the single file at 2,000 pages.
- Full analysis is the steepest curve (4 times the pages, about 10 times the time, and the cache of a one-page change
  barely helps): incremental analysis (2.4) matters more for speed than anything in storage.
- Every file takes at least one 4 KB block: 80,000 device files of 95 bytes each used 315 MB on disk for 7.4 MB of
  data; the same records in 79 group files used 7.7 MB (measured 2026-12-03).
- The synthetic pages are light (57 MB of JSON at 2,000 pages against 49 MB at 500), so real projects will be slower
  to analyse and save. Plan 3.25 PR 6 repeats the measurements at 500, 2,000 and 5,000 pages (below).

### The line format and kind blocks (plan 3.25 PR 6)

`cargo bench -p openecraft-core --bench storage -- 500 2000 5000` (`crates/openecraft-core/benches/storage.rs`) writes
the benchmark plant of the speed budgets (`sample::bench_project`) in today's split format, in a prototype of the line
format (each file one property per line, points inline) and in kind blocks (the line format with the records of a
kind grouped 1, 16, 64 or 256 per file), and measures each. A kind block keeps its records as the project grows: the
records of the first save are grouped in the order of their keys (standing in for the order they were made), and a
record added later goes after all of them, into the last block or a new one.

What is timed:

- *First save* and *macro save* are `storage::folder::write` of all the files of the form: the first save writes them
  into an empty folder on all threads; the macro save lists the folder, reads every file whose size did not change to
  compare it, writes the changed files next to their places, writes the journal and renames them (the save of a
  project that was not opened from the folder; the editor's tracked save skips the comparison).
- *Open* is `storage::folder::read` (every file read on all threads) and every file parsed as JSON on all threads,
  with a warm cache.
- The *macro* moves 8 symbols of one page, changes 10 devices of that page (spread over the kind as their tags are)
  and adds 10 devices whose tags are spread over the range of the existing ones (the first before all of them).
- git runs without the user's hooks and signing and without its automatic gc (above 6,700 loose objects a commit
  packs the repository first, in the foreground on Windows, so it would time a gc in some forms and not in others);
  *commit* is after `git add -A`, *gc* is `git gc` after it, *status* is `git status --porcelain` on the clean tree /
  after the macro save, and *clone* is `git clone --no-local` of the packed repository.

One run on 2026-12-06, Windows 11 on NTFS with Defender on, 24 threads, git 2.56, recorded before the bench turned
off git's automatic gc and changed the devices of the macro's page: the commit of a form over 6,700 files (today's,
the line format and blocks of 1 at 2,000 and 5,000 pages, blocks of 16 at 5,000) includes a gc, its clone starts
from a pack and the others' from loose objects, and the ten changed devices of the macro were neighbours in one block.
A new run fills the *gc* column and corrects these numbers:

| Pages | Form | Files | MB | First save | Open | Macro save | git commit | git status clean / saved | git clone |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 500 | today | 6,996 | 3.7 | 2.7 s | 4.1 s | 23 files, 2.1 s | 0.62 s | 0.11 s / 0.12 s | 20 s |
| 500 | line format | 6,996 | 6.3 | 2.7 s | 3.5 s | 23 files, 1.9 s | 0.58 s | 0.10 s / 0.10 s | 16 s |
| 500 | blocks of 1 | 6,996 | 6.6 | 2.7 s | 4.4 s | 23 files, 2.0 s | 0.53 s | 0.17 s / 0.13 s | 17 s |
| 500 | blocks of 16 | 913 | 6.6 | 0.34 s | 0.48 s | 6 files, 0.27 s | 0.22 s | 0.09 s / 0.10 s | 3.0 s |
| 500 | blocks of 64 | 609 | 6.6 | 0.24 s | 0.37 s | 5 files, 0.17 s | 0.20 s | 0.09 s / 0.10 s | 2.5 s |
| 500 | blocks of 256 | 533 | 6.6 | 0.20 s | 0.29 s | 5 files, 0.18 s | 0.19 s | 0.11 s / 0.11 s | 2.4 s |
| 2,000 | today | 27,957 | 14.4 | 11 s | 14 s | 23 files, 13 s | 85 s | 0.12 s / 0.14 s | 26 s |
| 2,000 | line format | 27,957 | 24.3 | 10 s | 14 s | 23 files, 12 s | 70 s | 0.15 s / 0.14 s | 26 s |
| 2,000 | blocks of 1 | 27,957 | 25.5 | 10 s | 14 s | 23 files, 15 s | 74 s | 0.27 s / 0.28 s | 26 s |
| 2,000 | blocks of 16 | 3,629 | 25.5 | 1.3 s | 2.0 s | 7 files, 0.94 s | 0.37 s | 0.17 s / 0.11 s | 11 s |
| 2,000 | blocks of 64 | 2,413 | 25.4 | 0.86 s | 1.4 s | 6 files, 0.64 s | 0.31 s | 0.09 s / 0.10 s | 8.2 s |
| 2,000 | blocks of 256 | 2,109 | 25.4 | 0.86 s | 1.3 s | 5 files, 0.54 s | 0.35 s | 0.11 s / 0.09 s | 7.0 s |
| 5,000 | today | 69,888 | 36.0 | 26 s | 37 s | 23 files, 37 s | 381 s | 0.17 s / 0.18 s | 64 s |
| 5,000 | line format | 69,888 | 60.7 | 25 s | 37 s | 23 files, 34 s | 288 s | 0.21 s / 0.32 s | 64 s |
| 5,000 | blocks of 1 | 69,888 | 63.7 | 24 s | 35 s | 23 files, 37 s | 304 s | 0.60 s / 0.73 s | 63 s |
| 5,000 | blocks of 16 | 9,062 | 63.5 | 3.2 s | 4.7 s | 7 files, 3.2 s | 28 s | 0.12 s / 0.29 s | 9.8 s |
| 5,000 | blocks of 64 | 6,021 | 63.5 | 2.0 s | 3.1 s | 6 files, 1.6 s | 0.45 s | 0.15 s / 0.11 s | 20 s |
| 5,000 | blocks of 256 | 5,261 | 63.5 | 1.8 s | 2.8 s | 5 files, 1.4 s | 0.41 s | 0.10 s / 0.11 s | 18 s |

- The records of `bench_project` are light: 3.7 MB in 6,996 files at 500 pages, against 49 MB in 22,561 files of the
  synthetic project above. What follows about bytes holds for light records; records filled with properties are not
  measured yet.
- The cost is the number of files, not their bytes: the line format adds about 70 % to the bytes and changes no time,
  and blocks of 1 cost what the line format costs. Grouping cuts files, first save and open by about 8 times at
  blocks of 16, and by another 1.3 to 1.8 times at 64 or 256. With reads on all threads a file still costs about
  0.5 ms to open and parse on this machine (37 s for 69,888 files), presumably mostly the virus scanner's (the Linux
  container above: 20 to 70 µs).
- Blocks no longer shift: the ten new devices go into the last block of the kind, so a macro wrote 5 to 7 files in
  blocks against 23 files in one file per record; with the changed devices of the macro's own page, spread over the
  kind, a macro writes a few more blocks. The macro save above is dominated by comparing the unchanged files
  (it grows with the number of files: 37 s for today's format at 5,000 pages); the tracked save and the operation
  journal (3.26) leave only the writes.
- git: `status` stays below 0.35 s in every form but blocks of 1 at 5,000 pages (0.6 s clean, 0.7 s after the
  save). A commit of tens of thousands of files takes minutes on Windows (381 s for today's format at 5,000 pages,
  gc included), of a few thousand files under half a second. The 28 s of blocks of 16 at 5,000 pages (in the run of
  2026-12-05 too) is git's automatic gc: its 9,062 files are the only block form over the 6,700 loose objects of
  `gc.auto`, and `git commit` then packs the repository, in the foreground on Windows (9,062 small files: 11 s with
  the gc, 1.2 s without, git 2.45). The same gc made its clone faster (9.8 s from a pack) than those of blocks of 64
  and 256 (20 and 18 s from loose objects). Clones of blocks take 2 to 20 s against 16 to 64 s.
- The canonical writer (plan PR 1) goes ahead. Blocks of 16 still take about 95 % of the gain of blocks of 256 in
  files and open (4.7 s against 2.8 s at 5,000 pages, from 37 s) and stay small enough to read in a diff, so PR 3 keeps
  16 as planned: the 28 s commit was a gc, not a cost of the form. Cold opens (after a reboot), records filled with properties and a network share (`OEC_STORAGE_DIR`) are not
  measured yet.

| Decision | Why |
| --- | --- |
| Operation journal | An operation is applied in memory first, so the screen shows it at once; a writer thread appends it to the journal within milliseconds. The UI never waits for the disk |
| Batched folds | The changed files are written after 2 s without an edit, at most every 10 s, and at once on Save, close, a branch switch and before a commit, all in one save; a burst of edits writes each file once |
| Only changed files | The writer knows which pages and records an operation touched, so a save writes those files and compares nothing else |
| Bulk operations in one save | Inserting a macro or renaming a thousand devices is one journal entry and one save |
| Open cache | Planned: the cache holds the model, checked against the size and change time of each file from the folder listing (no file is read when they match) and the hash of any file whose size or time changed; changed files are read in parallel and the cache is updated. A file whose change time is within the file system's time resolution of the moment the cache was written (2 s on FAT and some shares) is hashed anyway, as git does, so an edit of the same size right after the cache was written is not missed. Built so far (3.27 PR 1): the stamps, one table for the split project's tracking (`Tracked`) and the project folder (`storage::stamps`): size, change time (on Unix also the inode's change time and number), BLAKE3 hash and the time of the file system at which the stamp was taken: the change time of the file a save wrote or of the file `.oecclock.tmp` a save writes into the folder and removes before it lists it, never the clock; reading a project writes nothing, so the stamps of a read have no time and the next check hashes their files. The racily clean rule is per stamp: a file whose change time is not older than its stamp's time minus the resolution (2 s when every listed time is a whole second, otherwise the coarsest of 100, 10 and 1 ms the times show) is hashed at every check until a later stamp of it is older, so a table written later cannot make it look clean. A link is stat'ed through to its target and hashed at every check (its target may lie on another file system, with another clock and resolution); one whose target is gone gets the hash `gone`, so a save counts it as changed by another program and keeps it; saves write into the target of a link. A `Tracked` keeps its stamps under `stamps`: those of a version before (SHA-256, under `files`) are compared once by SHA-256 at the next save, and a version before finds no `files` in the new form, so to it every file is unknown, never falsely its own. The project folder records its stamps in the same table. Built in 3.27 PR 2 (see "The open cache" below): JSON sections of the store form in `.cache/open-<key>.bin`; an open with every file at its stamp decodes them and still reads the graphics files and the embedded files; since 3.27 PR 3 the files changed since are read alone and replace their sections (a changed file other than a page's reads all of those files, never the pages), and since PR 4 the cache is written beside the window, also after the editor's commits (see "The open cache" below). Left open: Windows lists no inode, so a file restored with the size and time of its stamp is missed until its next change |
| Results cache | The same cache layer as the open cache, with the same staleness check: per-page results (the page's scan, its index entries, the findings of local checks) keyed by the BLAKE3 hashes of every input the query read (the page's engineering file and the records, parts, library items and standards it looked up, as the incremental queries record them), the engine version and the language, in `.cache/results/`; a reopen recomputes only changed pages, and project-wide results are rebuilt from the cached per-page ones |
| Indexes at open | The in-memory indexes the engine needs are named and kept in the open cache with the model, so an open does not scan every record: links back to their source, objects made by a generator, finding states by key, library keys, and the last change of each object and page (revision, author, time), derived from `history/` and the journal rather than stored in the files |
| Pages on demand | Opening reads the index, the records and the engineering file of every page (analysis needs them, from the open cache when valid); a page's graphics file is read when the page is shown or exported. On tablets and phones this is required, not only faster: memory, not time, is the limit there |
| Shared pages | Pages and record groups are shared, not copied (`Arc` with copy on write), between the project, the undo history, the inputs of the queries, snapshots and the writer, so a page is held once in memory and a snapshot costs no copy |
| Compact memory model | Objects sit in arrays indexed through their ID; property IDs are small integers; numbers are stored in SI units; repeated texts are stored once |
| Navigation indexes in memory | Device to functions, connection point to target, page to objects, cable to cores. Each operation updates them, so a path step is a lookup, not a search |
| Browser | The same files in the browser's private file system (OPFS), written by a worker through the file system layer; one tab hosts, others join it |

**Objects with hundreds of properties.** A placed function may have 600 to 1,000 properties. It stays fast because:

- A property that is not set is not written.
- Inherited values (from device, containing region, part, symbol, page or default) are resolved when read.
- Computed values live in the results cache.
- Files are decoded once into the in-memory model, so an edit is one update in memory and one journal line.
- Children are objects of their own, not arrays inside a line; geometry is separate; CI warns when a value exceeds its size budget.

### The open cache (plan 3.27 PR 2 to 4)

A project folder keeps the project it read in `.cache/open-<key>.bin` (`store/cache`), so the next open skips reading
and converting its files:

- The file: a magic, a BLAKE3 hash keyed by a secret of the user, a header (cache format, program version, build ID,
  split and folder layout, model format, codec, the canonical path of the folder, the names and lengths of the
  parts), then the parts: the stamps of the files read (size, times, BLAKE3 and SHA-256 hash, the embedded files
  named), the rest of the project and one section per page in the store form (`storage::sections`: the engineering of
  the page; the drawing stays in its graphics file, of which the cache keeps the hash, the drawn IDs and the embedded
  files named for an open that keeps the drawings on disk, PR 11, and which a read-only open reads with the sections,
  as it reads the embedded files). One file
  per user, named by a hash of the key, so users of a folder on a share keep a cache each; another build of the same
  user writes over it. A write removes the cache files of other keys (other users, other computers, records made
  anew) and the temporary files of writes that failed, when they were not written for 30 days by the time of the file
  system (the change time of the cache just written), so the caches of co-workers who open the folder stay.
- An open lists the folder and checks every file against its stamp (`storage::stamps`); when all match and the header
  is that of this build, user and folder, the sections are decoded on all threads and the project is resolved, and
  normalised as an open of the files does unless the cache's index of normalising holds (below). When files were added, changed or removed since (a checkout, a merge,
  another program, a commit of the editor), they are read alone and their sections taken from them (PR 3): a page
  file is the section of its page as it stands (the files and the sections share the store form in JSON), a graphics
  file the drawing of its page, the index gives the order of the pages, and any other file (the index, `data/`, the
  library) gives the section of the rest, read from all of those files (`storage::join_rest`) but never from the
  pages, since the rest is one section. Every section in the cache is what its own files hold, also the first time
  (`storage::sections::of_files`): the normalised project lacks what nothing uses at that moment (structure rows, ids,
  property values), which a file changed later may use again. The identifiers are resolved on the assembled project, so a structure row
  renamed in its file reaches every page without reading one. The changed files are checked for merge markers as the
  open of the files checks them. The cache is then written anew with the sections taken (not by a read-only open).
  A file that cannot be taken alone (an index of another layout or format or holding the pages, a page file with its
  graphics or not named after its page, a drawing with a field this version does not know, an embedded file under a
  name this version does not give) reads every file, as a miss does. Anything else, a cut or changed byte included, is a miss: the files are read as before and
  the cache is written anew, with the listing and the time the check took (the folder is listed once). A miss is never an error. A file hashed again with its hash unchanged gets its new stamp in the cache when
  that spares the next open the hash: its size or times changed, or it holds now and did not before. A stamp that
  differs only in its time (a file dated after the time taken, or without a time, hashed at every open) does not
  write the cache again.
- Written after an open of the files to edit, after a full save (`save`: the command line's `save_project`, a
  conversion in place) and, in the editor, after its commits (PR 4), through the file system layer (a temporary file
  of its own and a rename); errors are ignored (`OPENECRAFT_CACHE_LOG` prints them). An open or save hands a
  `cache::Write` of what the files held to the writer of the process (`cache::write_in_background`): the editor's
  jobs, one per folder, beside the window, so that neither an open nor a save waits for the disk; without one (the
  command line) it runs at once. The write takes the time of the file system when it runs and stamps the files again
  with it (a racily clean file is hashed again first: another program may have written it in the time step), so a
  file changed between the save and the write keeps the stamp of the save and is read by the next open; it writes
  no cache when a file of another program stayed or a file of the project could not be removed. It appends section by
  section to its temporary file and stops at the next section once it is cancelled or a newer write of the folder
  was handed out (the newest number per folder), removing its temporary file: the cache before stays valid, and only
  the newest write renames. A commit of the editor writes only the files that changed, so the project in memory
  is not what the cache takes: after the commits, at most once a minute, when another project replaces the one of
  the folder or Save as takes it to another folder, when the window of its project closes, and at the close for the
  project of every window (a step of the closing window, which waits for them at most three seconds and then
  asks them to stop), the editor hands over `ProjectFolder::refresh_cache`, which reads the files changed since the
  cache into their sections as an open does and writes the cache anew; an edit not committed is never in it. The
  write of that read runs inside the refresh, under its number and with its cancellation, so a save handed out
  while the refresh reads still wins; a write that stopped leaves `.cache/` it made to the newer one. The editor
  installs its writer before its window opens (`App::write_caches_beside`), never in `App::new`, so the writes of
  the editor's tests stay at once. It also
  reads a project folder as a job (`App::read_folder`), showing that it reads instead of the project until it is
  read. A read-only open (`peek`: the project management, `ProjectFolder::export`, the
  command line's `show_file`, `find_device`, `insert_subproject`, its templates and `convert_project` into another
  file, the editor's comparison, project template and subproject) reads a cache but never writes one, nor does a read
  for a save that follows at once (`load_to_save`: `convert_project` in place, `vault_open`; the save writes it), a
  folder of an older layout, one whose page
  files still hold their graphics (the merge of an older layout), whose pages are held in the index, whose page
  files are not named after their pages, or that names an embedded file as this version does not.
  `.cache/` is made only for a cache that is written (an open that writes none removes it again), and nothing is
  written through a link: `.cache` itself a link means no cache, its temporary files have a name of their own made
  anew (`create_new`), so another program writing the same cache has its own, and the clock is made anew after what
  is at its name was removed (under a name of its own while another program holds that one).
- **Open-time indexes** (PR 5, `storage::indexes`): what an open derives from the files beyond the model is kept
  after the sections as parts named by the index and its version (`index/<name>/<version>`; cache format 3). Each
  index says which files feed it (`Feeds`: the pages with `project.json`, which orders them, and `data/` and
  `documents/`, whose rows and files a page names and its read resolves; the rest; all); an open with changed files rebuilds the indexes
  they feed and the cache it writes keeps only the others; a part of another version or an unknown index is not
  taken. The first is `normalised`, what `Project::normalize` derives (the counter of ids, with the number of pages
  and device IDs that tell its sections): written by a save, only when normalising the project changes nothing (a project whose ids are
  out of step has none; an open of the files writes the files' sections as they stand, which need not be
  normalised, and no index), and taken by an open from the cache instead
  of normalising. The references of symbols, wires, layout and harnesses to devices and cables and the ids the rows
  of the device tables are kept under are not written and take no part in `==`: taking the index keeps the rows
  under the ids of their devices (`Project::adopt_device_ids`) and binds the references (`Project::bind_devices`),
  and the index is written only when that gives them as normalising does (`Project::bound_ids`,
  `Project::device_tables_agree`). Every file feeds it, so an open with changed files normalises, and so does every open after it
  until the cache is written whole again (a save; PR 4 writes it in the background). The symbol table has no index:
  it costs nothing measurable and is built only when used; the indexes of 3.14 and 3.15 join as they are built.
- **The open in phases** (`openecraft_base::phases`): the store marks list, read, join, convert (parse, resolve,
  normalise), cache, check, graphics, decode, resolve and indexes; `OPENECRAFT_CACHE_LOG` prints them for every open
  and the speed benchmark prints those of an open from the cache through the session and its analysis. Measured on
  the benchmark plant at 1,000 pages on the memory file system (release, Windows, 2026-12-12), before the index of
  normalising: an open from the cache took about 260 ms (read and check the cache 30 ms, list 65 ms, check the
  stamps 20 ms, decode 30 ms, resolve 25 ms, normalise 58 ms: the ids 32 ms, part assignments and rail mounts 24 ms,
  pins 2 ms, the symbol table 0 ms), the read of the files about 650 ms (list 80 ms, read 100 ms, join 72 ms,
  convert 400 ms, of it normalise 66 ms).
  Normalising was the largest phase that is a pure function of the files, so its index came first; the session
  normalises the project once more when it takes it (`Session::new`, `replace`), about 45 ms.
- An embedded file is read by the open of the files under any name of one plain component
  (`storage::is_document_name`), by the open of the cache only under a name `storage::embedded_path` gives
  (`storage::is_embedded_name`: a SHA-256 hash and an extension): a text that looks like a reference to another path
  is never read.
- The key is derived from the computer id of the user's working copy record (`computer.json`, readable by the user
  alone on Unix, also a record an older version wrote, when it is read), so a cache copied with the folder from
  another user is a miss; a computer without such a record
  writes no cache. The build ID is `OPENECRAFT_BUILD_ID`
  at compile time (the build jobs of CI, the Docker images and the installer scripts set the commit, with a hash of
  the changes and the untracked files of a changed work tree, `installer/build-id.sh`); a build without one, the
  tests of CI and the speed benchmark included, has no cache (tests of other crates give one with
  `layout::with_open_cache`),
  so a rebuilt model never reads a cache of the code before. The context is looked up when the project is read, not
  when the folder is opened (`recognise` opens folders while it holds the record).
- `.cache/` holds a `.gitignore` of its own that ignores all of it, so neither an open nor a save changes a file git
  tracks for it (only a new folder's `.gitignore` lists `/.cache/`), and it never goes into an archive or a backup.

The codec was measured on the benchmark plant at 5,000 pages (`sections::tests::codecs_measured`, release, 24 threads,
Windows, 2026-12-07; 68,765 files, 43 MB): converting the files read into memory took 1.91 s.

| Codec | Size | Encode | Decode (best / median of 3) |
| --- | --- | --- | --- |
| JSON | 34.1 MB | 171 ms | 552 / 562 ms |
| Named MessagePack (`rmp_serde::to_vec_named`) | 23.9 MB | 187 ms | 514 / 550 ms |

MessagePack decodes only about 7 % faster, far from the twice as fast the plan asked for, so the cache uses JSON.
Most of the decode is building the model (strings, maps, the store form), not the codec. The cache decodes about 3.5
times faster than the files convert, before counting the 68,765 reads it saves on disk.

The MessagePack codec stays behind the feature `msgpack` of `openecraft-core`, off by default, to measure it again
(`--features msgpack` on the command of `codecs_measured`): its copy of the project's serde code made core's tests
compile minutes longer.
