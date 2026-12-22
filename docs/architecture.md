# Architecture

How the crates fit together, where a new feature goes, and which rules are enforced
by tests. The analysis that led to the current structure, with the refactoring plan,
is in [archive/architecture-analysis.md](archive/architecture-analysis.md). The architecture the code is moving to is in
[architecture/](architecture/README.md), the plan in [roadmap/](roadmap/README.md).

## Crates and their direction

```
openecraft-query (generic engine, no dependencies) ─► openecraft-core (`changes`: input keys of a change)
openecraft-jobs (cancellable jobs, progress, partial results; no dependencies) ─► openecraft-core (`store::cache`: writes of the open cache), openecraft-canvas (`jobs`), openecraft-session (analysis and checks beside the window)
openecraft-i18n ──┐
openecraft-fonts ─┤
openecraft-parts ─┼─► openecraft-jt / openecraft-xt / openecraft-step / openecraft-edz / openecraft-scan
                  ├─► openecraft-base (foundations of the model; i18n, parts)
                  │     └─► openecraft-model (the data of a project) ─► openecraft-design (netlist, edits, electrical, PLC, fluid, harness, panel, routing)
                  └─► openecraft-core (re-exports base, model and design) ─► openecraft-formats (3D exports; + jt, xt), openecraft-pdf, openecraft-dwg
                           │                                  └─► openecraft-dxf, -epr, -epj, -kicad, -freecad, -aml, -harness-formats, -integration (exchange formats)
                           │                                  └─► openecraft-analysis (built-in check and report registries, the analysis with them and the exports that need it)
                           │                                  └─► openecraft-api ─► editor, cli
                           └─► project-server, view, session, ... (no acadrust, no fonts)
                           │                 ▲
openecraft-client ─► openecraft-ui ──────────┘ (editor, parts-manager)
openecraft-core ─► openecraft-view (read-only project views, view definitions) ─► openecraft-api, openecraft-session, editor, project-server
openecraft-core ─► openecraft-step (SolidCraft designs), openecraft-edz (ZIP packages)
openecraft-ui ─► openecraft-shell (commands, ribbon, panes, keys, gestures, colours) ─┐
openecraft-api ─► openecraft-session (project, undo, analysis) ─────────────────────────┼─► editor, website
openecraft-shell, openecraft-core, openecraft-ui ─► openecraft-canvas (page editor, panel views) ─┘
openecraft-session ─► openecraft-remote (project server link, start-up projects) ─► openecraft-panes (panes, dialogs and tools outside App) ─► editor
openecraft-auth (parts) ─► parts-server (core, parts, i18n), project-server (core, parts)
openecraft-web (parts, i18n; the servers' web pages) ─► parts-server, project-server
openecraft-api, openecraft-i18n ─► openecraft-site (the pages the build of the website writes) ─► website (its build and tests)
openecraft-api ─► openecraft-assistant (AI providers, agent loop, tools for agents, MCP) ─► editor, cli
```

- Library crates live under `crates/`; executables are `openecraft/` (editor),
  `cli/`, `parts-server/`, `project-server/`, `parts-manager/` and `website/`.
- A crate depends only on crates to its left. No library depends on an executable.
  `openecraft-api` has no UI dependency and no `cfg(target_arch)` branch.
- Platform code (`wasm32` versus native) exists only in `crates/openecraft-ui/src/io.rs`
  and the `main.rs` files.
- Protocol types sit beside the logic that both sides share: parts server API in
  `openecraft_parts::api` / `portal`, project server API and merge rules in
  `openecraft_core::collab`, roles, grants and their evaluation for both servers in
  `openecraft_parts::access` (the servers check, the clients offer what is allowed).
- `openecraft-auth` is native only and used by the servers alone: password hashes,
  session tokens, sign-in with directories (Active Directory, LDAP), the access
  settings file and reading the configuration files of the servers (`--config`,
  `server_config`). See [access-control.md](access-control.md).
- `openecraft-shell`, `openecraft-session` and `openecraft-canvas` are the parts of the
  editor that another application can run: the tables of the shell, the document
  state and the drawing views (see [The editor](#the-editor)). The website
  ([website.md](website.md)) builds its live demos from them, with the plugins of
  `openecraft-api` for checks, reports, commands and exports; the editor binary adds
  the windows, files, servers and settings around them.
- `openecraft-assistant` is the AI assistant without UI and without input / output of
  its own: the wire formats of the AI services, the loop of a request with its
  approvals, the tools a host offers agents (`Host`: the editor's open project, the
  command line's project file) and the MCP protocol both serve. The editor sends its
  requests and keeps keys and chats; the command line serves MCP on stdin / stdout.
  The agent program of a subscription (Claude Code, Codex, Gemini CLI) runs a request
  itself (`program`): the editor starts it with an MCP endpoint of its own and reads
  its JSON lines into the chat.
- `openecraft-site` writes the pages of the website that come from the library crates
  and the repository instead of from a hand: the symbol library, the example
  projects, the documentation, the release notes and the content files of
  `website/content`. No UI and no browser code; a hook of the website's `Trunk.toml`
  runs it (`docs/website.md`).
- `openecraft-view` holds the read-only views of a project that the editor and the
  project server's web page both show: the pages grouped by structure, the devices
  grouped by structure with their places, the icons of the page kinds and the
  serializable `ProjectView` the web page reads (its devices from the shipped view
  `devices_by_structure`). The editor's navigator draws them with egui; nothing in it
  depends on a window. It also evaluates view definitions
  (`forms::ViewDef`: built-in, of plugins, of the project) to rows and trees and holds the
  built-in ones (`shipped`); `openecraft-api` registers these and runs views for the
  command line and the MCP server.
- `openecraft-web` holds what the web pages of the two servers share: `common.js`
  (texts, requests, language, sign-in, the rights of the session), `access.js` (the
  administration of roles, grants, directories and the grants on one scope),
  `web.css`, the logo, the page policy (`PAGE_CSP`) and `WebTexts` (the translations a
  page loads from `/api/v1/texts`). The servers add their own pages and scripts; the
  handlers of the directories live in `openecraft_auth::admin`.
- Autodesk Vault is a server of another vendor: its requests, answer types and the
  operations of several requests (`Job`: uploads with checkout and check-in, the item
  lookup) live in `openecraft_client::vault`. The editor (`crates/openecraft-panes/src/vault.rs`) runs
  the jobs in the background, the command line (`cli/src/vault.rs`) blocking; item
  links reach the project through the PLM connector of `openecraft_core::integration`.

## Model and design below `openecraft-core`

`openecraft-model` holds the data of a project: the project, its pages, symbols and symbol
libraries, the representation types (`representation`), object ids, the operation engine
and the undo history, structure, identity and names of devices, graphics, documents, properties with their schema, block formats,
translation and the working copy. `openecraft-design` holds the design functions on it:
netlist and device index, potentials and wire numbers, the edits (`ops`, `placement_ops`,
macros, wire routing, the boxes), electrical sizing, protection and short circuit, PLC, fluid, plugs and
terminal strips, harnesses, panel layout, production and manufacturing, 3D routing,
climate and building installation. `openecraft-core` re-exports the modules of both, so
`openecraft_core::panel` and `openecraft_core::model` keep their paths; inside each crate
a root `use` of the crates below keeps the paths `crate::model`, so the layer table below
pins the modules wherever they live (`CORE_FAMILY` in `openecraft/src/conventions.rs`).

A data type, its `Default` and its integrity methods (identity, names, structure) live in
`openecraft-model`. A method of a feature on a model type is an extension trait in the
crate of the feature (`panel::LayoutExt`, `panel::EnclosureExt`), imported where it is
called. Code that needs the analysis reaches it through a trait the analysis implements
(`harness::Wired`) or a hook core installs (`properties::set_cross_reference_text`).
Tests that need the sample projects or the analysis are integration tests of
`openecraft-analysis` (`tests/it/model_crate`, `tests/it/design_crate`), named like the
module they test.

## Analysis outside `openecraft-core`

`openecraft-analysis` depends on core (and the i18n and parts crates core takes too). It
holds the built-in check registry (`checks::builtin`, the implementations only it uses and
`run_builtin`), the built-in report registry (`reports::builtin` with the report tables),
the analysis built with them (`builtin_analysis`, `checked_analysis`) and the exports that
need an analysis (`page_svg`, `pages_dxf`, `archive`, `verify`, and `incoming::verify_incoming`, the
verification of an incoming project against a reference with `compare::changes`). Core code takes the
analysis and the reports from its callers and never names the built-in registries (a
convention test enforces it); the tests of core that need them live in the unit tests
of the moved modules or in `crates/openecraft-analysis/tests/it`, which may use core's
`testkit` through its feature of the same name. Core keeps what the registries share
with the rest of the project: the check settings (`checks`: levels, switched off checks,
accepted messages, scheme files), the registry types (`ext`), `Analysis` with its
query databases (`CheckQueries` in `QueryDb`, `ReportDb` in `Analysis`: the analysis owns
the caches of the reports and checks a host registers, so they cannot leave core) and the
production wire list, which a core exporter writes.

## Formats outside `openecraft-core`

`openecraft-formats` holds the output and exchange formats with heavy dependencies:
`pdf` (with the fonts it embeds and the PNG decoder), `dwg` (`acadrust`), `export3d` (glTF,
STEP, IGES, IFC, JT, Parasolid XT; the 3D scene they write stays in core as
`openecraft_core::export3d`) and `exporters` (their registry entries; `exporters::builtin()`
is the list of core with these inserted at their places in File › Export, and the plugin
`project_exports` of `openecraft-api` registers it). It reads core (project, analysis,
drawing code) and core never refers back, so a crate that draws nothing (the servers, the
view and the session) builds without `acadrust`, the font crates, `openecraft-jt` and
`openecraft-xt`; `core_does_not_depend_on_the_heavy_formats` pins that. Where core needs
a PDF it takes the writer from its caller (`ArchiveOptions::pdf`, `Batch::apply_to_file`).
`FORMATS_RULES` pins what each module takes from core, `BASE_RULES` the rules among the
modules of `openecraft-base` (both in `openecraft/src/conventions/tests.rs`).

## Layers inside `openecraft-core`

The crate is one compilation unit, so the compiler does not stop a module from
reaching upwards. `openecraft/src/conventions/tests.rs` (`core_modules_respect_the_layer_rules`)
does: `CORE_RULES` lists every module with the modules it may refer to (`crate::…`
paths outside comments; the foundations of `openecraft-base` are not listed, they cannot refer to core). The table pins the current graph: a new edge fails the test,
removing an edge means shortening a list. Entries that point upwards are the known
exceptions, to be removed over time.

Layers, bottom up (a module may use its own layer and the layers below):

1. Foundations without dependencies (the crate `openecraft-base`, which `openecraft-core` re-exports module by module, so the paths stay `openecraft_core::geom`; the compiler keeps it free of core): `geom`, `xml`, `zip`, `sexpr` (S-expressions of KiCad's files), `xlsx` (Excel workbooks), `qr`
   (QR codes), `units` (physical units: conversion, parsing, formatting), `uuid` (UUIDv7, the hidden IDs of library items), `raster` (grey images, PNG, morphology), `wallscan` (walls, doors,
   windows and rooms found in a floor plan on paper; uses `raster`), `charset` (the characters an export target accepts in
   names, the mapping into them and the list of changed names, roadmap 4.16),
   `error_kind` (the machine readable kinds of the errors of commands, `locked`, `not_found`, …, kept beside the text of the error, roadmap F24.5),
   `fsys` (the file system layer, roadmap 3.30: `FileSystem` with read, write, create
   exclusively, rename, list, flush, an operating system lock (`hold`) and `Lock`; `Native` for the desktop, `MemoryFs` in memory,
   `mirror::MirrorFs` for the browser (files in memory, their changes logged in order for the worker that writes them to OPFS);
   the project store modules call no `std::fs`, a convention test),
   `ttf` (TrueType reader and
   subsetter for PDF fonts), `params` (typed parameters and
   `Text`), `table` (report tables), `parallel` (work spread over the threads), `phases` (the time an open takes in each of its
   phases, measured only when a caller asks: plan 3.27 PR 5), `text_height` (text sizes as
   ISO 3098 heights of the capitals: the height of the capitals per em of each font drawn), `sort_key` (keys of a
   manual order: base-62 texts, a key between two others), `item_number` (structured item numbers of
   library items: segments, compared segment by segment, numerically where both are digits), `format_lang`
   (the format language of block properties: lexer, parser, printer, values with units,
   tree evaluator (the test oracle), compiler to a flat program (`compile`) with constant folding and a cost estimate (`cost`), step budget, `libm` mathematics, the elements of a format for the visual editor (`elements`: its `let` variables and the parts of its result, edited and given back as text with the unchanged spans copied); knows no model, see "Format
   language on the web target") and `formula`
   (the formulas of project templates, a dialect of `format_lang`: numbers, texts, names,
   operators, functions such as `step`), `tag_format` (the device tag formats, a dialect of `format_lang` with
   the names `letter`, `page`, `column`, `row` and the counter `n`; reads and converts the `{letter}{n}` syntax of
   older versions), `import_conversion` (the conversions of the columns of import schemes, a dialect of
   `format_lang` with the name `value`; converts the `trim|prefix:-` steps of older versions), `issue` (`Issue`, `Severity`; a built-in check's
   message is an English template with its arguments, `issue!(severity, target, "…",
   args)`, translated by `Issue::message()` where it is shown, so that the analysis
   survives a language change and MCP clients get a stable `key`; plugin and generated
   texts are `Issue::plain`), `keywords` (abbreviations and synonyms of device names
   for searches: "RCD" finds the residual current device).
2. `symbols`, `symlib`: symbol definitions. The 2D PXF decoder lives in
   `symlib::ema`. The macro module uses its device definitions to construct
   native multi-device window macros. Macro resolution also visits primitive text
   and literal attribute-block rows in these lower-layer definitions. The built-in library is static
   (`symbols::builtin`), read once from the shipped symbol files of `openecraft-model/library/` as the
   symbol files of a project are read (`symbols::shipped` through `symlib::to_def`, roadmap 3.32; the old keys
   of the national sets and of NFPA from the alias files beside them, `symbols::alias`); the user symbols of a project are resolved through
   `Project::symbol` / `Project::symbol_table()` (`symlib::Symbols`, a snapshot the
   editing functions take as a parameter), never through process-wide state.
3. `model` with its data submodules (`model/panel.rs`, `model/forms.rs`, …): the
   project file format. Data only, serde, no evaluation. The feature modules re-export
   their data types from here and keep the logic.
4. Evaluation of the model that everything else builds on: `index`, `references` (live function and discipline links), `netlist` (with
   `netlist::junctions`, the target tracing of directed T-junctions),
   `structure` (with `structure::segments`, the hidden id of every level of every structure identifier: `Structures::segments` holds one row per identifier with the full text, the file one row per level with its own text and the id of the level above, so a rename of `A1` changes one row; a row may carry a `sort_key`, its manual place among the identifiers of its level (`Structures::move_segment` keys a level at its first move, `Structures::sort` puts keyed rows first, `Structures::identifier_order` gives the page sorting (and so the page tree, whose groups follow the pages) and the device groups the same order; after the first move a move keys only the rows added to the level since, after the last key, so that later moves of different rows merge without conflict; `Structures::merge` takes the keys of a structure file only for a level the project does not have yet; a key read from a file that `sort_key::valid` refuses makes the next move key its level anew; a rename onto another level drops the key, and the typed rename refuses that case so that it stays an exact inverse; a file without keys reads and writes as before; known limit: two branches that each make the first move in one level holding different rows conflict in the merge driver); `Project::sync_structure_ids` keeps the rows in step with what pages, boxes, regions, report blocks, pre-planning, tags and further designations use and runs inside `sync_device_ids`; in the store form (file format 7: `Project::to_json`, `storage::split_since`, so archives, project folders and what the project server saves) a page, a structure box, a region, a report block and a pre-planning segment name their identifiers by the id of the row, `"function": {"id": 17}` (format 6 did it for pages and boxes, format 7 added blocks and segments, format 10 regions, written only for a project that holds them; older files keep their texts), so a rename changes one row and none of the structure fields of a page file (the device tags of the level are texts until a later step), while in memory they stay texts, the only copy, and the exchange form (clips, macros, templates, revision snapshots, baselines, what external plugins get) keeps texts too: `model::structure_refs` switches the form with thread-locals like `model::document`, a baseline or snapshot inside a store-form write keeps the texts of its time, both forms are read everywhere and the ids are resolved at the end of `Project::read_json`, an id without a row becomes the text `?<id>` that `verify` reports (pages with their structure boxes and regions, parked pages, report blocks and pre-planning segments); the base a commit compares with is checked against the files once after opening (`ProjectStore::pages_stale`: an older layout or format, rows that loading joined) and the first commit then writes every file; the merge driver restores rows a page names, as undefined rows; `take_over` renames the identifiers of the kept pages, report blocks and pre-planning segments by the rows of the other program; the structure part of a rename is one typed op, `TypedOp::RenameSegment { id, before, after }` (an exact inverse: Stale when the row does not hold `before`, Missing without the row, Invalid when a row or a text outside the renamed subtree is or lies under `after`; a merge is no such op; rows of parents a rename adds or drops are not part of it but come from the `sync_structure_ids` after the command, and undo and redo restore them exactly), implemented once in `model::structure_levels` (the one list of holders of level texts, `Project::rename_level`) because `engine` may only see `model`, and named in change sets by `ChangeSet::of_ops_in`; and with `structure::tag_fields`, the one list of the fields that hold a device or cable tag, a `tag:pin`, a route key or a structure identifier, which the renames of devices and structure levels go through; with the page aspects of a page designation such as the document
   kind), `sections` (page sections: tree, numbers in the page names), `page_tree`
   (the pages grouped by the levels of their designation, sorting by designation), `frame`, `wirenum`, `history`, `translation`, `options`,
   `allocation` (roadmap 2.31: the counters of automatic values per group and scope key in `Project::numbering`, their preview, reuse of freed values when the counter fills gaps, and the values given in a step, which the engine turns into `TypedOp::Allocate`, the mark of a value given automatically; the tag formats of new devices in `Project::device_tags`, expressions of the format language (`openecraft_base::tag_format`) such as `letter & pad_digits(page, 2) & "." & column & row`, given by `Project::allocate_device_tag`), `objectid` (hidden object ids: client number and counter, the client table) and `identity` (all ids of a project, the ids of its devices and of the levels of its structure identifiers), `working_copy` (roadmap 3.28: the client number a working copy of a project folder takes, registered in `data/clients/<n>.json` with an ID made from a random computer ID and the project, and the computer's record of each client's counter outside git, `computer.json` in the local data folder of the computer, which the editor and the command line put in place at start, and where it opened each project folder, so that `store::layout::recognise` tells a folder copied by hand, roadmap 3.18), `names` (file format 8: the names of devices, cables and harnesses as rows `{ id, structure, name, verbatim }`, the store form of `Project::names` and the tags of cables and harnesses: `structure` holds the ids of the rows of the structure identifiers the tag names, `name` the own part such as `-K1`, stored once, and `verbatim` the whole tag when it cannot be rebuilt from the two, an aspect twice, the aspects in another order, a level without a row or blanks around it, which the check `irregular_tags` lists; in memory `Project::names` is a `model::name_table::NameTable` (roadmap 2.2b PR 2, decision 9): the rows `ObjectName` of the devices by hidden id, with the index by tag made from them, so the calls of the former map by tag (`get`, `entry`, `iter` in the order of the tags) work as before, and a rename moves the name of an id; the row holds the whole tag as written, the split into structure and own name is still made when a project is written (`Project::names()`, which makes the store rows, kept in `Project::stored_names` while a file is read, `Project::resolve_names` reads them back and joins equal names with two ids to the lower one, decision 10; `collab::merge` takes theirs), so undo, redo and merges of devices work on the table and the exchange form keeps the map `device_ids` by tag; deriving the tag text from the structure rows waits for the references to refer to ids (PR 3 and 4); the references of the project still hold text until the following steps of plan 2.2b), `model::region` (roadmap 2.37: regions, outlines of any shape on a page that give the objects inside structure identifiers and property values; the containment query `Page::regions_at`, innermost first, read by `structure::scope` with the structure boxes and by the level `Region` of the property chain; structure boxes become regions in a later step), `model::connection` (roadmap 2.20: `ConnectionKey`, the key of a point-to-point connection, its two connection points sorted so that exchanging the ends keeps it; `netlist::connections` derives it, nothing stores it with the connection; its text form `<symbol id>:<pin>-<symbol id>:<pin>` names the object `properties::Object::Connection`; beside it the read funnel of the connection definition points, so that `netlist` and `wirenum` read them without `conndef`, which re-exports it: `Index`, the points bound to their line by (page, line), built once per query run, `definition_points_of`, `values_of`, `effective` and `set_number`), `model::line` (roadmap 2.29, plan `docs/roadmap/plans/2-29-lines.md`: the rows of the cores of a cable that carry data, `Cable::core_rows` with an id, the designation, the `ConnectionKey` of the connection the core carries and a spare mark, and its shields, `Cable::shields` with an extent `all`, `group` over core ids or `external`; a designation of `Cable::cores` without a row is a core without data; a rename keeps a row at its place (also through the property `cable.cores`), a pasted cable gets new ids and carries no connection, copied pages give the rows of their cables new ids and point the keys at the copied symbols, and where symbols get new ids (subproject insert, Compare, window macro boxes, a resolved client clash) the keys follow them (`Cable::remap_connections`); the row and shield ids are object ids (`Project::ids_off_pages`); written through the commands `assign_core`, `set_core_spare`, `add_shield`, `remove_shield` and checked by `cable_cores`; until the readers move to the rows (plan 2.29, PR 3) the cable and core of a wire are written into the rows as well: `line` of `openecraft-design` syncs them with the keys of `netlist::connections` in the step of every edit that changes them (`line::follow`, a fixup of the editor, the command line and the plugin host) and once for a project read from files (`line::migrate`)), `model::by_device` (`ByDevice<T>`, roadmap 2.2b PR 2: `Project::devices`, `strips`, `plugs` and `plc_cards` keep their rows under the hidden id of their device and answer the calls of a map by tag, `get`, `entry`, `insert`, `remove`, `keys`, `iter`, in the order of the tags, so no report or export changes its order; a rename moves the tag and keeps the id and the row (`ByDevice::rename`), the written forms are the maps by tag as before, so no file format changes; a row put in by its tag alone has a pending id until `sync_device_ids` gives it the id `names` has, the engine ops do the same for the row they touch (`Project::adopt_device_id`), ids take no part in `==` and `Project::device_tables_agree` is the check that rows sit under the ids of their names, which `verify` reports and repairs, and a whole-table `SetField` re-adopts after it put the table),
   `representation` (roadmap 2.19: the representation types, the type of a symbol on a page, the types active in the project and where a symbol may stand), `potentials`, `points` (roadmap 2.43: the stable numbers of the connection points of a placed function, which a symbol replace and a library change keep, and their logic attributes, read by formats through `connection_points`), `functions`, `item_schemes` (roadmap 3.7: the numbering schemes of the kinds of library items, the frozen numbers of the built-in symbols in `item_schemes/symbols.tsv` and the tree of numbered items the Insert center shows), `properties`, `settings` (roadmap 3.23: settings as built-in properties of the project resolved through the program default and the company, workstation and user levels of this computer, which the front ends install at start, then the project), `text_sizes` (every text size a project stores and the upgrade of a project made before sizes were heights of the capitals: scaled, scaled and rounded or kept, one step; the mark `project.iso_text_heights` of a new project is part of `ProjectInfo::default`), `schema` (the registry of property definitions: by id, full and short name; `model::prop_value` / `model::prop_rows`: the values and the property rows of a project), `block_format` (block properties, with the replacement tables of `block_format::tables`: the project's and the property library's, `Library::project_replacements` / `Library::replacements`: the format of a definition, `model::properties::FormatDef`, bound to property ids when the definition is saved, evaluated through `format_lang` over `schema::path` with one shared step budget, a cycle check and a nesting limit; a rename rewrites only the spans of the renamed name; `block_format::queries`, roadmap 2.7 PR 7: the values kept between edits as the query `block_value` over one `block_read` per dependency a format read, so an edit computes again only the block properties whose dependencies changed; `block_format::queries::Reader`, 2.7 PR 7b: how a front end reads values, through the values a session keeps, `Session::values`, or computed on every read without one), `props`, `numbering` (device and page
   renumbering), `text` (free texts: lines,
   wrapping, rotation, path function texts), `engine` (owns a project, changes it by
   transactions of typed operations with a log and per-client undo: the `Rebase` marker and `Op::Typed` (`engine/object.rs`: `TypedOp` Create, Delete, SetProp, Update, Move, Reorder over hidden object ids, Device, DeviceId, RenameDevice and PartRow over the device and part tables (a device whose id sits at another tag is one `RenameDevice { id, before, after }`: the id and the row move, undo restores both; the id of a created or deleted device is a `DeviceId`), ForeignKey over the IDs other systems gave the objects (`Project::foreign_keys`, plan 3.22: one key per object and system, kept when the object goes) and SetField over a project field, `PropRef`, `page_ops`); `engine::diff` (`engine/ctx.rs`) finds the typed ops between two states of a project: the objects of the pages by id (created, deleted, reordered, set by property where one exists, else updated whole; a page field without a property updates the page), the device rows by tag, the device ids, the parts by index, the foreign keys key by key (`ForeignKey`, `engine::op::beside_ops`), and every other changed field as one `SetField`; only where ids repeat are the pages, device rows or parts set whole (`TypedOp::is_whole_objects`). `engine::Ctx` is what a built-in command works on: `ctx.project()` reads, `ctx.set` / `create` / `delete` make typed ops, `ctx.edit(|p| ..)` runs a core function that takes a `&mut Project` and records what it did as the ops of `diff`. `engine::CopyOnWrite` (`engine/cow.rs`) is how a view drawn every frame (the page editor, the panel layout) reads the project in place and writes a copy made at its first `write()`, whose `ops()` are the ops of `diff` the host applies as an open edit; a frame that writes nothing copies nothing (`CopyOnWrite::direct` writes in place for a host that owns its project). A command registered with `Registry::command_ctx` / a `CtxSpec` table (`builtin::add_ctx_commands`) is run by `Plugins::run_txn` through a `Ctx`, and its ops are the step; one listed in `builtin::TYPED` (one line per area) must never set the objects whole: `Engine::apply` and `apply_over` panic in debug and test builds when its step does. The fixups that follow a command in `apply_over` and the project an external plugin returns are the ops of `diff` too, so no step holds anything but typed ops (2.3 PR 16 removed `Op::Legacy`, its last pull request `History::track` and `Prj::legacy_mut`); `ops::emit` turns the edits of `ops` into typed ops, so `ops` uses `engine` and `engine` uses `geom`; `history` is a thin wrapper over it: `docs/roadmap/plans/2-3-operations.md`; `engine::journal` is the line of the operation journal, roadmap 3.26: a transaction with the writer's sequence number, client, session, UTC time, front end and command, its ops as they are except those that hold whole fields (`Op::Rebase`, `TypedOp::is_whole_objects`), which are written as the names of their fields; only a last line without its newline or that is no JSON is torn and ignored, any other line that cannot be read (a newer format, an unknown op) is an error, and the highest number counts every line but a torn one); `engine::replay` replays a line over a project: an op whose target holds its new value counts as applied, one that holds its old value is applied, a stale one is merged by property (a three-way merge of the values as JSON) or is a conflict that keeps the project value with the op that takes the line's, `changes` (the input keys of the query engine that a transaction changed, from the engine's patches).
5. Feature logic and page editing: `ops`, `placement_ops` (roadmap 2.19: drawing a function once more, also in the panel layout, moving and removing a placement, choosing the main function of a device, exchanging a symbol), `letter_codes` (the letters of device tags after IEC 81346-2: object classes of devices from their own class, symbol or part, schemes with classes of their own, the letters of new devices, conversion), `routing` (schematic wires: routes, wires that follow a move), `arrange` (align, distribute, multiple copy), `device_boxes` (freely drawn device boxes and their device connection points; `ops` uses it for new points), `grips` (the grips of a selected shape, image, dimension, structure or device box: what dragging one changes; turning shapes, images and texts; `grips::symbol`: the same for the elements of a symbol in the symbol editor), `panel`, `electrical`, `installation` (outlets, switches and lights in the rooms and the final circuits feeding them: cable lengths, voltage drops, spare protective devices), `lighting` (plan 6.5: what the lighting calculation knows of rooms and luminaires: the uses of rooms and the light they ask for, the luminaires of a room with their place and light distribution, the check of these inputs; the calculation: a room as a `scene`, the points of its working plane (`grid`), the light of the luminaires at them point by point (`direct`), the figures of a room (`result`)), `interchange` (imports into the open project, plan 3.22: the records of another system matched by foreign key, then by device tag, listed as a proposal before they are applied; what cannot be matched for sure is listed, never guessed), `fluid`, `plc`,
   `plc_hw`, `field`, `routing3d`, `bill` (roadmap 2.22: the bill of parts, `bill_of_parts(scope)`, the parts of the devices as the bill of materials counts them, one row per part reference with its device by id, and the components of an assembly at any depth below it; `reports::bom` takes its device material from it), `strips`, `plugs` (the manual order of terminals and plug pins is the list `order` of designations in `StripData` / `PlugData`: `strips::move_before` and `plugs::move_pin` put one before another and write the whole list, a designation not listed takes its place by designation among the listed ones of its kind (the text before the first digit), after them all when its kind is not listed, `model::manual_rank`, so a new terminal or pin writes no order; known limit: two branches that each move a terminal of one strip, or a pin of one plug, conflict in the merge driver at `order`, ours kept; layers and cable cores keep their order by position, the list `Project::layers` (for display only: it does not change what draws on top) and the string `Cable::cores` (the next wire takes the first free core in that order), moved by `graphics::move_layer` and `ops::move_cable_core` with `model::move_in_list`; known limit: layers have no ids, so two branches that each change the layer list conflict on the whole list, and two that each move a core of one cable conflict at `cores`, ours kept; the columns of a labeling scheme keep theirs by position in `Scheme::columns` (`marking::move_column`), the shown columns of a report form in `ReportForm::columns` (`forms::move_report_column`: hidden columns have no stored place, a form that shows all in header order stores no list; the command `move_report_column` reaches the headers of the built-in reports only, so the editor moves a column of a plugin's report inside its whole-form edit, recorded by comparison, until commands can see the report registry), and the favorites of the Insert center and of the plugin commands, stored per user and not in the project, in their lists, all moved through `model::move_before_by`; the symbols of a project library keep theirs by sort key, `UserSymbol::sort_key` (`sort_key::place` keys the library on its first move, then changes only the moved key; symbols without a key follow by name), moved by `SymbolList::move_symbol` and shown in that order by the Insert center; a definition read again keeps its place, one copied or moved to another library or project has none; known limit: two branches that each make the first move in a library conflict at the keys of the symbols they moved, ours kept), `pinout` (connector faces, flat cables), `harness`, `marking`, `forms`,
   `inspection` (the inspection and test report: its data, visual inspection and
   signature, the circuits with their limits and results, the verdicts; shared projects
   merge the header and the results of each circuit as records, like the review),
   `report_blocks`, `item_numbers` (roadmap 3.7: the item numbers of the shipped library items of every kind, derived and never stored), `revision`, `review`, `compare`, `transfer` (pages and objects copied
   into another project with new ids, drawn in the target's standard: its library items
   of the same key are used, only those it lacks are copied), `simulation` (the circuits of the
   project simulated: `Circuit` with the nets as nodes and the paths through the symbols
   as branches, `Run` with the states of the devices, the time, and the voltages and
   currents of the present switching state; `simulation::models` are the device models
   that tell what a symbol is, the built-in ones of `simulation::devices` and those of
   plugins, `simulation::ratings` reads the data of the devices, `simulation::scenario`
   plays the scenarios stored in the project (`model::simulation`: steps that operate
   devices, let time pass and say what is expected), `simulation::reports` makes the
   tables and the issues of the project check of them and `simulation::live` is what a
   page shows of a run: the colours of its wires and symbols, the conducting paths and
   the currents of its wires (`simulation::flow`), drawn through `render::Draw`;
   `simulation::probe` is what an instrument reads at a wire or a symbol,
   `simulation::trace` records states and values over the time and draws the timing
   diagram, `simulation::snapshot` makes pages in the simulated state and the timing
   diagram as SVG and PDF; `simulation::st` reads and runs Structured Text and
   `simulation::plc` is the PLC of a run: its inputs and outputs as points of the
   circuit, the cycles of its program and the values set by hand; `simulation::trip`
   is how the protective devices of a run trip by their characteristics of
   `protection`; `simulation::motion` is what the circuit moves: the cylinders of
   the fluid plan (`electrofluid`) and the motions of the project with the position
   switches they actuate; `simulation::leads` are the cores of the cables with a
   length, whose resistance parts a net into the nodes they join, and
   `simulation::pressure` are the pressures and flows of the fluid power plans
   (`fluid`): the hose lines as nodes with the valves, fittings and cylinders between
   them, solved like the circuit (`simulation::solve`)), …
6. Derived data and the registry: `analysis` (`Analysis`: index, netlists,
   connections, wire ends, panel wiring, routing, field plan, report tables on demand), `checks`
   (the built-in checks as `Check` entries), `maintenance` (what the project no longer uses and accepted check messages no finding matches, listed and removed by `compress_project` and `remove_resolved_state`), `reports` (the built-in tables as `Report`
   entries), `exporters` (the built-in exports as `Exporter` entries), `importers` (the
   built-in importers of project files of other programs as `Importer` entries), `ext`
   (the registry kinds), `cross_select` (what a selection on a page is in the panel layout
   and back: cross-select mode, Show in schematic; `cross_select::probe`: the function
   selected in any view, found in the others by its hidden ID and its placements;
   `cross_select::placements`: the placements of a device, roadmap 2.19).
7. Output and exchange formats: `render`, `svg`, `dxf`, `dxf_import`,
   `ref_drawing` (reference drawings: a DXF of another trade under a page or a level,
   its embedded copy, its decoded geometry cached per copy, its placement; drawn by
   `render::ref_drawing`, the DXF / DWG export in its coordinates by `dxf`),
   `export3d` (the 3D scene of the panel layout; its files are in `openecraft-formats`),
   `solidcraft` (designs of the CAD SolidCraft: read, the meshes of `export3d` written),
   `aml`, `integration`, `kbl` (harness data as KBL / VDA 4964),
   `harness_export` (harness interface: JSON, wire processing list, 3D bundle), `wire_machines`
   (the processing list as Komax, Schleuniger and Rittal Wire Terminal files), `kicad`
   (netlists, boards as devices and symbol libraries of KiCad), `symbol_image` (user
   symbols from a picture or an SVG drawing with named connection points), `freecad` (the panel
   layout as a FreeCAD macro, device positions from a FreeCAD document), `epr` (projects
   of Elektroplanung read as a project: the container, its records, the drawing of a
   symbol for a placed symbol, the conversion, the rooms and doors in the drawing of a
   floor plan and their building in the layout; `docs/epr-format.md`), `epj` (the pages of an EPLAN
   project export read as a project: schematic pages with their devices, drawn with the symbols
   the export defines).
8. Project files, sharing, verification: `archive`, `storage` (the project as a set of
   files: the split format for version control; `storage::canonical` is the one writer of
   its files, one property per line, defaults left out, the same bytes for the same project
   (split layout 6, plan 3.25; the first commit after reading files of an older layout writes
   every file); cables and harnesses are `Rule::Group`: 16 records per file by the counter
   of their ID, a record above 64 KB in a file of its own until it shrinks below 48 KB
   (`storage::split_in`, `ProjectStore::changes`); a part is `Rule::Part`, one file per part
   named by its number (`storage::part_file`: `data/parts/SIE/3RT2015-1BB41.json`); `storage::graphics` puts what a page only draws (lines and shapes, dimensions,
   pictures, reference drawings, the document of a document page) in `pages/<id>.graphics.json` beside the page
   file ([storage.md](architecture/storage.md)); `storage/library` writes the items of a project's library, one file each in
   the same form; `storage::merge` is the merge driver, record by record; `storage::file_check` checks the files
   themselves, each problem with its file and line (the `check_files` tool, plan 3.25 PR 7); `storage::schema` is the JSON Schema of each kind of file, its records learnt from sample files and the values of the property rows from the registry of definitions (the `file_schemas` tool, `skill/schemas/`, the `.cache/schemas/` of a project, plan 3.21 PR 2 and 3); `storage::stamps` is the one table of file
   stamps, size, times and BLAKE3 hash, that `.oecp` tracking and the project folder check the disk with;
   `storage::snapshots` keeps the pages and the projects of the revisions of a project folder as lists of
   file hashes in `revisions/` (plan 3.19), a release or a checkpoint whose pages are those of its project as one
   snapshot of the whole project (#1178), whose pages it reads with their rows (`properties::pages_with_rows`, the one use of `properties` by
   `storage`);
   `storage::sections` is the project in sections, the engineering of each page file and the rest of the project
   in the store form as the files hold them, in JSON and decoded on all threads), `store` (`ProjectStore`: a project
   as a store of changesets, with a memory and a split folder backend and the conformance
   suite every backend runs; `store/cache` is the open cache of a project folder, `.cache/open-<key>.bin` (a file per user, `.cache/` ignoring itself): a header
   with the cache format, program version, build ID (`OPENECRAFT_BUILD_ID`), layouts, codec and folder, a hash keyed
   by a secret of the user, the stamps of the files and the sections, read when every file holds its stamp, with
   the changed files read alone into their sections when they can be (`ProjectFolder::patched`), and written anew
   otherwise, never an error; `store/parts_index` is the search index of the part files of a project folder in
   `.cache/parts-index.json`, a cache rebuilt from them, opened by
   `ProjectFolderStore::parts_index` and read by `parts_search` and the parts pane's text filter of the project's
   parts ([storage.md](architecture/storage.md)); `store/parts_folder` is a parts folder (the part files of a
   project folder's library below `parts/`, #1071) with its quality gate `check`; `store/parts_zip` packs a parts
   folder into a ZIP archive and unpacks one into memory (the catalog export and import of the parts server); `store/layout` is the project folder `Name.oecproj`:
   manifest with name, format, layout, project ID and standards, `project.json`,
   `pages/`, `data/`, `documents/`, `models/` and `library/general/<kind>/<stem>.json` (a part in
   the folder of its prefix, `library/general/part/SIE/3RT2015-1BB41.json`)
   for parts, symbols, title blocks, plot frames, report schemes, macros, property arrangements, function and
   property definitions, global replacement tables, page templates, layers, the forms of the report kinds (keyed
   by their report), rule sets, the plot style table and the dictionary (one item each, keyed `project`), labeling schemes, page types, report definitions, check schemes, view definitions, revision styles, import schemes, export profiles and numbering schemes of the revision index, each
   with its hidden UUIDv7 (`Project::library_ids`), `FOLDER_LAYOUT` 22, the files of `storage::canonical`, with or without library
   files; it saves every committed change, only the files that changed, and packs the
   folder as an `.oecz` archive of version 16, versions 1 to 15 still read; the files of
   a commit take their places as one step of the save journal `store/fold`
   (`.save/fold.json`, flushed before the renames, finished by the next open; a full save
   is not journaled across files yet, unlike the split project's `.oecp-save`);
   there is no database store: the files are the project, ADR 0015; `store/journal` is the
   writer of the operation journal, roadmap 3.26: a thread appends every transaction as a
   line of `engine::journal` to `journal/<client>-<date>-<session>.jsonl`, with its own
   sequence number continued on open (after the segments and `journal/seq.json`; a
   journal whose files cannot all be read is not opened), and keeps the lines it cannot
   write in memory; one writer per folder; the session of a project folder feeds it and
   folds it into the files of the pages the transactions touched, `Changeset::touched_in`,
   writing `journal/seq.json` with them, roadmap 3.26 PR 2; `store/replay` replays the lines
   the files lack on opening, through `engine::replay`, roadmap 3.26 PR 3; `store/journal_history` keeps
   the folded lines in `history/<client>/<date>-<session>.jsonl` before their segments go, each
   segment headed by the hashes of the segments it follows, roadmap 3.26 PR 4);
   `store/history` writes the
   revision lines of the library items, roadmap 3.13: a save or commit with a `Writer` (one per open
   project, kept by the editor's and the command line's sessions) appends the entries of the item files
   it added, changed, renamed or removed (ID, key, hash, previous hash) to
   `history/<client>/<date>-<copy>-<session>.jsonl` under `journal/history.lock`, the working copy's
   ID and number kept in the computer's record (`working_copy::Computer::copies`); `history::library` reads
   the entries back on demand, each item's in the order of their hash chain, with its changed date and
   whether it was changed outside the history; `store/library_sync` is the rule of a library sync from another
   folder, roadmap 3.13 PR 4: the items matched by ID, else by kind and key, compared by the chains of
   both histories, so that an older copy or an item one side removed is reported, not taken; a take goes
   through the library files (`storage::library::with_files`) and leaves its notes on the writer),
   `share` (share links: the project in
   the address of the web editor), `collab`, `projects` (also the project name rules, the
   project of a file dropped onto the window), `project_copy` (copies of a project by scope:
   whole, without reports, header data only, header data and interactive pages), `verify`, `sample`,
   `project_templates` (bundled and user templates, their parameters, formulas and page
   conditions, the templates folder, read through `archive::convert`; the bundled motor starters are drawn with the
   page builder of `sample`).

Known upward edges (listed in `CORE_RULES`, to be removed): `structure`, `macros`,
`page_templates` and `document` use `ops` (`macros` also `device_boxes`, for the points
of a saved device box); `field`, `document` and `review` draw with
`render` (and `field` with `svg`); `production` writes DXF; `panel` uses `analysis`
(routed wiring), `plc_hw` uses `ops`; `model` and `symlib` refer to each other
(`Project` carries the `symlib::SymbolCache` of its user symbols). `analysis` and `ext`
refer to each other (the registry kinds take an `&Analysis`).

## The editor

- The editor binary holds `App`, the `impl App` items of its panes and the composition of
  the crates: `openecraft-panes` keeps each pane's state, drawing and helpers in
  `app::<pane>` (beside the editor's `app/<pane>.rs`, which imports them), the file io
  (`io`) and the windows and tools that need no `App`; `openecraft-remote` keeps the
  link to a project server. A new pane is written in `openecraft-panes` against the
  session and its own state (roadmap 2.46); only the joint to the window is `impl App`.
- `crates/openecraft-session/src/session.rs` holds the document state: the open project, its undo
  history, the analysis (rebuilt after committed changes and language changes, with the
  reports and checks of the registry), the device index, the saved revision and the
  file name. It has no UI code and is unit tested; `App` adds the windows. The
  analysis is incremental: it owns a `analysis::QueryDb`, the query databases of the
  index, the netlists, the panel wiring, the routing, the reports and the checks
  (`openecraft-query`; there is no other path: a one-off `Analysis::build` runs the
  same queries on a fresh `QueryDb`), so a change recomputes only the queries that
  read it, and a page is scanned again only when its own page scan query is out of
  date; the property test `crates/openecraft-analysis/tests/it/incremental.rs` compares
  the kept results after random edits with a fresh recompute; the checks run on several threads where
  the platform has them (`analysis::par_map`, sequential in the browser).
- `crates/openecraft-session/src/simulator.rs` holds the running simulation of the open
  project (`Simulator`): built from the analysis with the device models of the plugins,
  advanced with the clock, operated by clicks (a push button is released by itself) and
  started anew when the project changes; it records the states of the devices and the
  values at the probes (`Simulator::diagram`). It is not part of the project and not
  saved. `openecraft/src/app/simulation_ui.rs` adds the Simulation workspace: the page
  shows `Simulator::live` through `Editor::live` and cannot be edited meanwhile, the
  pointer reads `Simulator::reading`, the pane *Timing diagram* draws the recorded
  values and the pane *PLC program* edits the program of the project
  (`Project::simulation`, written by the command `set_plc_program`) and lists
  `Simulator::watch`.
- `crates/openecraft-panes/src/autosave.rs` keeps the autosaved project and parts database in the
  app's `openecraft_ui::io::Store` (a file per key on the desktop, IndexedDB in the
  browser) and decides when a value read back at start-up may replace the start-up
  one; once the store works, it packs and writes on another thread. In the browser the
  project goes to a project folder on the private file system instead
  (`autosave::folder`: a `MirrorFs` the worker `opfs.js` writes, read in under the Web
  Lock of the folder before the store opens it; a project of IndexedDB moves there, and of
  the folder and IndexedDB the copy written last is restored: `project_where`).
- `crates/openecraft-canvas/src/simulation.rs` is what the page editor shows of a running
  simulation (the live page, the reading under the pointer); the simulation itself is
  `openecraft_session::simulator`, so the editor and the website run the same one.
- The lighting area (roadmap 6.5) is four layers: `openecraft_core::lighting` calculates a room
  (`Scene`, `Calculation`, `isolines`; the light the surfaces reflect is `indirect`, a radiosity that gives
  a result before every round; `arrange` finds the regular field of luminaires a room needs by calculating
  fields; `furniture` holds the boxes and the task areas of a room and what changes them, `glare` the observers and
  the glare rating (UGR) of a room at them or at assumed seats, from the luminaires and the reflected light
  of `indirect`, `emergency` the escape routes of a level, the luminaires that shine when the mains fail and
  what routes, open areas and high-risk task areas get from them (the scene `scene::emergency`: the direct
  light on the floor, on a scale of its own), `daylight` the overcast sky, the windows of a room with their
  glass and the daylight factor they give (the scene `scene::daylight`: the luminaires off, the values in
  percent), `outside` what stands around a room by day (the faces of the buildings and roofs of the plot
  and the ground they shade, which hide the sky and send light back; a line of sight through a window ends
  at one of them), `result::with_daylight` the sum of a room under its luminaires and by day at an
  illuminance outside (`scene::Kind` names the five scenes; the fourth is this sum and no scene that is
  calculated), `sun` where the sun stands over the plot at a day and a time (its place from the reference
  point), the beam it sends through a window, the patches of sunlight it casts and the hours it shines into
  a room, `sky` the clear, partly cloudy and overcast sky of that height of the sun (the scene
  `scene::moment`: the daylight in lux at the moment of the plot), `blind` what the blind of a window –
  a fabric or slats, lowered as far as it is – passes straight on and scatters up and down, and the blinds
  of the project with their common kinds (the scene of a moment and the year have them), `weather` the
  year of weather of the plot (`Layout.weather`: 8760 hours read from an EPW file or made up of typical
  days), `perez` the sky of an hour of it (the all-weather model and the luminous efficacies of Perez),
  `dome` the 145 patches the sky is cut into, `year` the daylight of a room over the year by daylight
  coefficients – the room calculated once per patch of the sky (`year::Run`, a step per patch), every hour
  put together from them with the sun at its place (`Year`: daylight autonomy, hours too dark and too
  bright, hours of sun, the rule of the blinds, the maps of the kinds `Autonomy` and `SunHours`) –,
  `visibility` the one
  test of whether two points see each other past walls and boxes, which `direct` and `indirect` both ask), `openecraft_core::render::lighting_plan` draws the rooms of a level
  with the map of their results through `Draw` (bands, isolines, values, legend), so a report page can
  print what the view shows; `crates/openecraft-session/src/lighting.rs` keeps one result per room
  (`Results`): calculated as a job beside the window, kept by the key of the scene (`Scene::key`) and shown
  as the earlier one while a room is calculated again, then round by round as the job gives its partial
  results (`Ctx::partial`), the sums of both lights (`Both`) and the years of the rooms (`Years`: a job
  beside the window with its progress, or a step with each frame where there are no threads, kept by
  `Run::key`, which the luminaires do not change); `crates/openecraft-canvas/src/lighting_ui.rs` is the
  view (`LightingUi`: pan, zoom, pick, drag a luminaire, a piece of furniture, a task area, an observer or a point of an escape route, the value under the pointer; all levels beside each
  other; the rooms in 3D with the pieces of their surfaces, `Calculation::patches`, as coloured faces on the
  scene, the camera and the renderers of the layout space: `panel_ui::faces3d`), which writes nothing
  and reports what was asked for. `crates/openecraft-panes/src/app/lighting_ui.rs` joins them in the panes of
  the Lighting workspace: they take the session and `LightingPanes`, and write with the commands of the
  plugin `lighting` (`set_luminaire`, `set_room_lighting`, `add_furniture`, `set_task_area`, …). What is said of a room on paper is one place too:
  `lighting::report` (the verdict, the table of the report kind `lighting`, the lists of inputs and results,
  the luminaires part by part, the notes), drawn as a sheet per room by `render::lighting_report` through
  `Draw`; the export `lighting_report` of core stacks the sheets in one SVG, `lighting_report_pdf` of
  `openecraft-formats` writes them as pages with `openecraft_pdf::pdf::drawings`, which makes a PDF of free
  drawings with a size and a bookmark each (no project pages). Rooms and luminaires go to other lighting
  programs through `lighting::handover` (the plan such a file is written on, doors and windows, what a kind
  of luminaire is): `lighting::stf` writes the STF file of the export `lighting_stf` of core,
  `export3d::ifc_rooms` of `openecraft-formats` the IFC 2x3 of `lighting_ifc` (storeys, spaces, luminaires).
- `openecraft-jobs` (roadmap 2.5, no dependencies, no UI code) is the jobs API: a job is a closure that gets a
  `Ctx` (`cancelled()` / `check()`, `progress(fraction, label)`, `partial(item)`); the caller keeps the `Handle`
  (`cancel()`, `progress()`, `take_partials()`, `take()` giving an `Outcome`: done, cancelled, or failed by a
  panic). Cancelling is cooperative: the job stops at its next check. A `Runner` is the injected spawn and
  notify (repaint); `Runner::inline()` runs the work at once, the path without threads, with the same results.
  `Slots` keeps one job per key, so a newer job of the key (a revision) cancels the older one; the writes of the
  open cache of project folders (`openecraft_core::store::cache::Writer`, plan 3.27) are such jobs, one per folder. Analysis on
  workers (1.3) is built on it; jobs on a server are 5.7. A page has one thread, so a job for another instance of
  the module (1.6) cannot be a closure: `openecraft_jobs::remote::{Kind, run}` names it, with a text input and a
  text output (`openecraft_session::worker` has the check).
- Analysis beside the window (roadmap 1.3): a `Session` with a runner (`Session::set_runner`, given by the editor
  where there are threads) builds the structure of the analysis (netlists, index, wiring, panels) as a job under
  one `Slots` key on a copy of the project and of the queries (with the change set since their last build). The
  job reports each step and stops at the next one once a newer revision cancelled it (`Step` progress, an unwind
  the job catches). It also makes the tables of the reports the views asked for (`Session::report`; a report not
  made yet is a job of its own and gives `None`, or the table before, until it is ready). Its result is adopted
  when it is of the revision and language of the frame; the checks, which read everything, then run as a second
  job (`run_checks_until` asks for a cancel before each check). The analysis shown is the last finished one
  (`Session::checking` is true meanwhile), and only while the places it names (pages, symbols and pins by index)
  still hold the same objects: `shape::of` hashes the ids and counts the analysis addresses by position, a
  move, a text or a property edit keeps it, adding, deleting or reordering pages, devices, wires, junctions or
  enclosures changes it and the session shows an empty analysis until the new one is adopted, so that no reader
  looks up a place that is gone. A command that writes to the project from the analysis or exports from it
  calls `Session::analysis_now`, which builds it at once. Without a runner (command line, MCP, the website,
  tests) everything runs in `refresh`, except in the web editor (roadmap 1.6): there `Session::check_elsewhere`
  builds the analysis without its checks, `Session::check_request` gives the job (`worker::check_input`) that
  `openecraft_ui::io::JobWorker` posts to a worker of the page (`worker.js`, a second instance of the module),
  and `Session::checks_found` takes its answer; Cancel stops the worker (`Worker::terminate`).
- `crates/openecraft-canvas/src/jobs.rs` puts the thread of the editor and the repaint under it and runs work
  that would hold up the window on another thread
  (exports with an analysis of their own from `Session::snapshot`, with progress and a Cancel button in the
  status bar; the layout of the 3D view; reading model and
  parts files); `App` applies the results when they are there. After an edit that
  changes routes the session searches the 3D routing on another thread as well
  (`QueryDb::analyse_kept`, `routes_pending`). Without threads (the browser) the work
  is done at once.
- `crates/openecraft-panes/src/updater.rs` updates the installed editor from the GitHub releases on a
  thread of its own (`openecraft_client::update`: the latest release, versions, the file
  of an installation, the check against `SHA256SUMS`); `App` only shows its state
  (`app/update_ui.rs`). Nothing in the window waits for the network.
- The shell (see `docs/archive/ux-workplan.md`) is described by four modules without UI code,
  each unit tested: `crates/openecraft-shell/src/commands.rs` is the table of every command of the
  editor (id, title, tooltip, icon, kind, default keys, the pane it shows);
  `crates/openecraft-shell/src/ribbon.rs` places the commands in the tabs and groups of the ribbon,
  the backstage pages and the quick access row, assigns key tips and holds the user's
  customisation; `crates/openecraft-shell/src/dock.rs` lists the panes (page, navigators, Insert
  center, properties, panel layout and wiring panes, and every tool as a `ToolPane`)
  with the default arrangement of each workspace (`egui_tiles`, one tree per
  workspace); `crates/openecraft-shell/src/workspaces.rs` the built-in and saved workspaces.
  `crates/openecraft-panes/src/insert_center.rs` holds the search, favorites and recently used
  entries of the Insert center, `crates/openecraft-shell/src/shortcuts.rs` the keys of every command,
  `crates/openecraft-shell/src/gestures.rs` the mouse gestures and modifier keys of the views,
  `crates/openecraft-ui/src/style.rs` (re-exported by the shell) the state colours and the tones of the
  surfaces (light and dark, tested for contrast), `crates/openecraft-ui/src/ui_kit.rs` the cards, chips
  and segmented tabs drawn with them.
  The tests check that every command has a place in the shell and every pane a
  command, so a new feature cannot be unreachable. Icons are vector paths in
  `openecraft_ui::icons`.
- `openecraft/src/app.rs` is the composition root: the `App` struct, start-up, the frame
  loop and the handful of helpers every pane needs (`notify`, `goto`, `show_pane`,
  `set_workspace`, `replace_project`, `add_page`). The ribbon and quick access row
  (`app/ribbon_ui.rs`), the backstage (`app/backstage.rs`), the status bar, the command
  search, the settings dialog, the welcome page, the help pane, the Insert center and
  the running of commands (`app/commands_ui.rs`) are `impl App` blocks in modules of
  their own; `app/dock_ui.rs` draws the panes, the page tabs and the panes floating
  as windows (tools open floating unless the user docked them: `dock::Placement`);
  `app/pane_windows_ui.rs` draws the windows of their own with panes, for another
  monitor, as egui viewports (`openecraft_shell::pane_windows`: a tile tree per window,
  each pane in one place, the page in the main window); `app/page_views_ui.rs` keeps the
  second pages (`openecraft_shell::page_views`): the page pane clicked last is in
  `session.page` and `editor`, the others wait with their own page, view and tabs and
  are swapped in while drawn, and `goto` sends reference jumps of a frozen page to
  another one (`goto_page` moves the page worked in); `app/window_frame_ui.rs` makes
  the quick access row the title bar of the main window, which has no frame of the
  system on Windows and Linux. Each tool is a pane function (`fn …_pane(&mut self, ui)`) in its module
  under `app/` with a state struct; its `open` flag asks for the pane to be shown.
  Small one-shot dialogs (rename, move by, save as macro, part selection, export
  parameters) stay windows (`app/windows.rs`).
- Rules that change the project (page order, deleting pages, renaming devices) live
  in `openecraft_core::ops`, so the command line and the MCP server share them.
- The editor names core modules as `openecraft_core::…`; `main.rs` re-exports
  nothing (checked by `conventions/tests.rs`).

## Where a new feature goes

1. Data that is stored in the project: a type in the model layer, a field of
   `Project` (with `#[serde(skip_serializing_if)]` for empty values), a conversion
   step in `archive::convert` if an existing field changes meaning.
2. Logic: a module in the feature layer with its tests in `<module>/tests.rs`.
3. Checks, reports, exports, commands: registry entries (`openecraft_api::Registry`,
   see `docs/plugins.md`), so that the editor, the command line and the MCP server
   offer them at once. A built-in check goes into `openecraft_analysis::checks::builtin`,
   a built-in report into `openecraft_analysis::reports::builtin` (one `ReportKind` with a name and title
   key), a built-in export into `exporters::builtin`; the built-in plugins of
   `openecraft-api` publish these lists. A command on the project is an entry of the
   `CTX_COMMANDS` table of its area in `crates/openecraft-api/src/builtin/<area>.rs`
   (a `CtxSpec`: `fn(&mut Ctx, &Args) -> Result<Value, String>` that reads through
   `ctx.project()` and writes through `ctx.set` / `create` / `delete` / `ctx.edit`, its
   name in `builtin::TYPED`, tested through the `builtin::testing` session and
   `step_testing`). Only tools that need the session or the machine
   (project files, undo, exports to files, the parts server) stay `Tool`s in
   `cli/src/tools/`. Front ends never special-case one of them: they enumerate
   `Plugins`.
4. UI: a module under `openecraft/src/app/` that draws and sends actions; rules that
   change the project go to core (`ops` or the feature module) so the command line can
   use them. A new tool is a pane: a `ToolPane` variant, a command in
   `crates/openecraft-shell/src/commands.rs` that shows it and a place in a group of
   `crates/openecraft-shell/src/ribbon.rs` (the tests fail otherwise).
5. Texts: English in the code, through `tr` / `tr_fmt!` / `tr_const!`, with catalog
   entries in the four required languages and, where possible, the further ones (see
   AGENTS.md).

## Format language on the web target

`openecraft_base::format_lang` (roadmap 2.7, ADR 0007) is the expression language of block
properties: lexer, parser, printer, values with units, a tree evaluator with a step budget (the oracle of the tests), a compiler to a flat instruction list (`compile.rs`: constants folded, `let` values computed once; every format runs compiled, programs of block properties are cached by the hash of their bound text in `block_format`), a cost estimate (`cost.rs`: the steps of the longest way through a program, set reads weighted by the largest size of the set in the project; the instruction of a filtered path or a set function counts each element it visits and weights its filter and element arguments by the elements they run over), sets (`sets.rs`: paths with a filter `[kind = "PE"]` and the functions `filter`, `map`, `sort`, `distinct`, `first`, `last`, `nth`, `any`, `all`, `none`, built as one `Node` that the tree evaluator and the compiled program run alike; the aggregates `count`, `sum`, `avg`, `min`, `max`, `median`, `mode`, `stddev`, `distinct_count` are rows of the function table; the model answers `Resolve::members` and `Resolve::value_at`; the set hops `device_functions`, `connection_points`, `target`, `device_parts`, `page` and `project` are `schema::path::hop`, and `block_format` binds, checks and renames the names read at the elements of a set),
mathematics on `libm`. The functions that take evaluated values are tables by area in
`format_lang/functions/{text,math,dates,units}.rs` (the core ones in `eval.rs`): name, number of
values, a cost in steps (a fixed share and a share by the size of the texts it looks at, charged the
same by the tree and by a program and counted in the estimate of `cost.rs`) and pure code, so a call of
constant numbers, dates or quantities is folded by the compiler; the template dialect only has the
functions of the core. The functions that evaluate what they need (`if`, `coalesce`, `default`, `join`,
`sep`, `on_error`) are the evaluators' own (`on_error` has an instruction that catches a failed value but
not the step budget). Dates are whole days of the proleptic Gregorian calendar and no function reads a
clock. The regular expressions (`regex.rs`, on `fancy-regex` without its default features and with
only the Unicode tables `\w`, case folding and the general categories need) and `replace` (`replace.rs`)
are rows of the table for their arity and cost, but `Eval::apply` runs them, since they need what a pure
function cannot have: the steps left (the backtrack limit of a pattern with a backreference or look-around is
the steps left times 64, rounded down to a power of two, and exceeding it is the error of a format over its
budget) and the model (`Resolve::replacement`: the replacement tables of the project and of the property library,
`block_format/tables.rs`). A literal pattern is compiled when the format is parsed (a bad one is an error of the
format); computed ones go through a cache of 64. A new function is a row of a table, a case in `suite.txt` (a test fails for a function without
one) and, for its messages, entries in the catalog. It knows no model (names and paths come from a `Resolve`), and
`tag_format` (device tag formats) is a dialect of it in the full syntax, and
`formula` (the formulas of project templates) is its template dialect (`Dialect::Template`:
no comments, no escapes in texts, no keywords, units, paths or blocks, no constants `pi` and
`e`, an `if` that evaluates all its values, no trailing comma, so that stored formulas read as
they always did). A tree is at most `MAX_DEPTH` levels deep (`TEMPLATE_MAX_DEPTH`, 80, in a
template) and a value at most `MAX_SIZE` long; copying, comparing and making values is paid for
in steps by their weight, so that no text of a format can use up the stack, the memory or the time.
Its data-driven suite
`crates/openecraft-base/src/format_lang/suite.txt` runs with `cargo test -p openecraft-base
format_lang` and, unchanged, on `wasm32-wasip1`, so that results are the same bits natively and
on the web:

```bash
rustup target add wasm32-wasip1
CARGO_TARGET_WASM32_WASIP1_RUNNER="node $PWD/crates/openecraft-base/tests-wasi-runner.mjs" \
  cargo test -p openecraft-base --target wasm32-wasip1 format_lang
```

Cargo runs the program from the package folder, so the path to the runner is absolute; in Git
Bash on Windows write `$(pwd -W)` instead of `$PWD` (Node cannot read `/c/Users/...`). The
runner (`crates/openecraft-base/tests-wasi-runner.mjs`) starts the test program with
`node:wasi`; with `wasmtime` installed use `CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime` instead.
`cargo test -p openecraft-base --target wasm32-wasip1 --no-run` only builds it.

## Benchmarks

The speed budgets of the target architecture (open a project < 1 s, own edit and refreshed
analysis < 100 ms, a page drawn < 16 ms) are measured on two generated projects of 1,000 and
5,000 pages: `openecraft_core::sample::bench_project(pages, seed)`
(`crates/openecraft-core/src/sample/bench.rs`). A page is a cover sheet, a schematic page
(fuse, two or three push button / contactor / lamp branches, a PLC input and output,
every fourth with a terminal and a cable with its core) or, every 50th page, a report; all
tags are unique and the seed only varies the number of branches, so a project is the same
on every machine.

    cargo bench -p openecraft-analysis --bench speed             # 1,000 pages
    cargo bench -p openecraft-analysis --bench speed -- all      # 1,000 and 5,000 pages
    cargo bench -p openecraft-analysis --bench speed -- 5000     # one size

`crates/openecraft-analysis/benches/speed.rs` (no benchmark crate: the median of a few runs of a
closure) measures opening (read the JSON, build the analysis; and a project folder of the
project opened as the published builds open it, with the open cache: from its files, which
writes the cache, from the cache, a copy with a line drawn on every page from the cache with one page shown, which asserts that the open
reads no page or graphics file and the page shown one, and prints the memory the open project holds (a
global allocator that counts only while the project is dropped), and saved whole, which writes it
again; the benchmark is
built without a build ID and gives the cache with `store::layout::with_open_cache`), an edit of a symbol with the
analysis refreshed from the cache, a page drawn to the `Draw` trait (counting back end),
all built-in checks and the device view of roadmap 2.41 on the same project with structure in its tags
(`sample::structured_bench_project`): opened (index, rows and tree), after the edit of one symbol
(`Session::view`: the index patched, the rows of the devices of that page evaluated, which it asserts) and on a
keystroke in its filter (no row evaluated), each beside the grouping of today's navigator. Apart from the benchmark project it imports a device list of 100,000 rows again by the foreign keys of its system, as `import_into` applies it, and writes the list with those keys (3.22 follow-ups PR 4: each key found by the index by object of `ForeignKeys`). Each result has a *target*, the budget above, which is only reported,
and a *limit* that makes the benchmark exit with an error. The editor does not reach the
targets yet, so the limits are the measurements with a wide margin for slower and noisy CI
machines; they are lowered towards the targets as the architecture lands, and a limit never
goes up without a reason in its commit.

    cargo bench -p openecraft-analysis --bench speed -- block    # the block properties only

Before the projects it measures 10,000 block properties of devices that read their device and the project (roadmap
2.7 PR 7, `block_format::queries`): all computed, brought up to date after an edit of one device (all asked for) and
after an edit of the project value all of them read (the values of one page asked for: the budget of
[speed.md](architecture/speed.md), and all of them); then the devices table of the tables pane with a block property
column on the 500-page project drawn again, every value computed and read through the session (2.7 PR 7b), and after
an edit of one device.

    cargo bench -p openecraft-analysis --bench reads             # 2,000 pages
    cargo bench -p openecraft-analysis --bench reads -- 1000     # another size

`crates/openecraft-analysis/benches/reads.rs` times every built-in check and report that still
reads everything (median of three runs) and prints the lines of
`openecraft/src/conventions/reads_everything.txt` (`kind name milliseconds`, slowest first), the
order in which their reads are declared; then the reports that declare their reads, asked for the
first time and again after an edit of what they do not read. It has no limits.

CI (`bench` in `.github/workflows/ci.yml`) runs the 1,000-page project on every push and pull
request (not in a release). `.github/workflows/bench.yml` also runs the 5,000-page project
nightly, by hand (workflow dispatch) and when a pull request gets the label `bench-5000`; it
takes minutes and many GB of memory (more than 12 GB at the time of writing, never measured to
completion on a runner: the first dispatch run sets its limits, and a runner with less memory
needs a larger one).

Deliberate deviation from "CI fails a pull request over a budget": the limits of `speed.rs` are 2
to 40 times the targets, because the editor is not at the targets yet (open and edit cost about as
much as a full analysis; the incremental queries of the architecture change that). A pull
request that makes a measured step noticeably slower still fails once it crosses a limit, and
each limit is lowered towards its target as the architecture lands. The 5,000-page project
is checked nightly and on request, not on every pull request. Switching to another page
(target 50 ms) is measured as drawing a page not drawn before, without a view cache.

    cargo bench -p openecraft-canvas --bench frame             # a page of 1,000 pages
    cargo bench -p openecraft-canvas --bench frame -- big      # one size: 1000, 5000, big
    cargo bench -p openecraft-canvas --bench frame -- all      # all three
    cargo bench -p openecraft-canvas --bench frame -- big drag # one scenario: pan, zoom, scale, drag

`crates/openecraft-canvas/benches/frame.rs` measures a frame of the page editor (roadmap 1.4): `Editor::ui` in a
headless `egui::Context` of 1920 × 1080 points on the middle page of the 1,000- or 5,000-page project or on a page of
100,000 entities (`sample::big_page_project`: 10,000 symbols, 50,000 wires, 20,000 texts and a reference drawing of
20,000 elements on an A0 page), then egui's tessellation. Its scenarios are 120 frames panning, 60 zooming, 120
dragging a symbol one grid step each (the session's refresh after each frame, as the app runs it, reported apart) and
60 alternating between 1.0 and 1.5 pixels per point; a frame of the big page takes seconds with today's painter, so
there each scenario runs a twelfth of these frames and its times are checked by their median, not a 95th percentile
of ten frames. The drag zooms in until a grid step is 16 points (as a user would on a page fitted to the window), and
its session part is the commit of finished edits and the refresh, the release included. Per frame it takes the
processor time of the canvas (median and 95th percentile), the bytes the glow painter would upload (vertices, indices, texture updates), its draw calls (the
tessellated meshes) and the rebuilds of the font atlas. The target is 16 ms per frame (60 fps) and no geometry
uploaded while panning; the limits are the first measurements on a desktop about × 2 for the 1,000 pages, which CI enforces on every push on
slower runners, and × 1.5 for the big page (seconds per frame: a thousand times the target until the retained scene
lands); the 5,000 pages take the canvas limits of the 1,000 until the nightly run measures them. They are lowered as
the retained scene lands. The time of the graphics card is not measured: runners have none; the frame statistics of
the editor (`frame_stats`) are to show it, from timer queries, for a run by hand (a later step of 1.4). The `bench`
job of CI runs the 1,000-page page, `bench.yml` all three nightly. The picture tests of the same plan draw pages
through `Editor::ui` and egui's tessellation into a processor rasteriser (`crates/openecraft-canvas/src/raster.rs`,
test-only) that blends as egui_glow does. Two drawings of a page by the same path must be identical; the painter and
the retained scene are to be compared with a tolerance (at most 0.5 % of the pixels off by more than 24 of 255, no
3 × 3 block off by more than 64). A failure writes both pictures and their difference as PNG under `pictures/` in
cargo's target folder (`CARGO_TARGET_DIR` when set). The sweep over every scale, theme and page of the demo and the
examples takes many minutes in a debug build: it is `#[ignore]`d and runs nightly in release in `bench.yml`
(`cargo test -p openecraft-canvas --release -- --ignored every_page_draws_the_same_twice`), which keeps its pictures
as an artifact when it fails. The retained scene (`crates/openecraft-canvas/src/scene2d.rs`, not used by the editor
yet) records a page through `Draw` into chunks, one per item (`Draw::item`, `Draw::begin_symbol`) and one per run of
the page between them, each with the hash of its calls and its geometry in page millimetres; recording the page again
tessellates only the chunks whose hash changed. Reference drawings tell the size of each item (`Draw::detail`), which
the scene drops under half a pixel as `Draw::view` does for the painter. `Scene::expand` is the twin of the vertex
shader: it places the vertices at a view as egui places the painter's (widths, feathering, miters, dashes, pixel
snapping of vertical and horizontal lines), which the scene's tests compare vertex by vertex and the picture tests
pixel by pixel (`the_scene_draws_every_page_as_the_painter` in the nightly sweep); texts and pictures still go to the
painter.

    cargo bench -p openecraft-canvas --bench view3d            # the panel layout of 500 pages
    cargo bench -p openecraft-canvas --bench view3d -- 2000    # of another number of pages

`crates/openecraft-canvas/benches/view3d.rs` measures the 3D view of a large panel layout (roadmap 1.18):
`sample::layout_bench_project` places every device of the benchmark project of that many pages on the rails of
enclosures of 1200 × 2000 mm with ducts, a new enclosure where one is full, five to a line-up; `PanelUi` shows all of
them in 3D, drawn by the graphics card, in a headless `egui::Context` of 1920 × 1080 points. It times the build of the
scene (the first frame), a frame while the camera orbits (95th percentile of 120; the UI pass and tessellation, not the
graphics card), `PanelUi::item_at_3d`, the pick of the item under the pointer, at 1,000 places of the view (95th
percentile), and clicks on items with the frame that shows them selected: one in the current enclosure, one in another
enclosure that switches to it and fits the camera again, one that meets a wire in front of the item and selects the
wire; all only change the colours of the selection, the scene stays (`Scene3d::tints`; a wire, cable, tube or earthing
line selected also takes other widths and comes on top through `scene3d::Highlight` and `Scene3d::ways`). It prints the bytes of the vertices the graphics card gets (`PanelUi::vertex_bytes_3d`), with the
models of the same shape drawn as instances of one mesh (`panel_ui::instancing`) and without. The scene of such a
layout holds millions of faces: a face (`SceneFace`) is kept to 96 bytes and a face of the tubes, which only the
graphics card draws, to 56 (`TubeFace`); a round wire or tube is kept as its way (`RoundTube`) and meshed only for the
graphics card, the vertex buffers are made at their size, and the old scene is dropped before a new one is built. The
bench counts the memory the scene holds, the most taken while it is built and while clicking. The targets are 16 ms per frame and picking under 1 ms; the
limits, about twice the first measurements on a desktop, hold for the 500 pages (other sizes are only reported). It
is not yet a step of the `bench` jobs of CI.

`cargo bench -p openecraft-core --bench storage -- 500 2000 5000` (`crates/openecraft-core/benches/storage.rs`)
measures the files of the same project on disk: today's split format, a prototype of the line format and kind blocks
of 1, 16, 64 and 256 records, each saved, opened, saved after a macro and, with git on the path, committed, packed
(`git gc`), cloned and its `git status` taken. It writes up to 70,000 files per form into the temporary folder, or into
`OEC_STORAGE_DIR` (a network share), removes them afterwards and takes over an hour at all three sizes; it only
prints and has no limits, and CI does not run it. Results and what follows from them:
[storage.md](architecture/storage.md#the-line-format-and-kind-blocks-plan-325-pr-6).

## Decisions

- **Formatting (2026-10-24).** The sources are not in rustfmt's shape: `cargo fmt
  --check` with `max_width = 160` reports 2 884 differing hunks (5 188 at the default
  width). A one-time reformat would conflict with every branch in flight, so there is no
  `rustfmt.toml` and `cargo fmt` is not run. Match the surrounding code by hand. Revisit
  when the branches are quiet; the reformat is then one commit of its own.
- **Long functions.** `clippy.toml` sets `too-many-lines-threshold = 150` and the editor
  and core enable `clippy::too_many_lines` outside tests. Existing offenders carry an
  explicit `#[allow(clippy::too_many_lines)]`; remove the allow when you split one.
- **Undo** is read from the operations ([ADR 0002](adr/0002-operations-write-path.md), roadmap
  item 2.3): every feature defines its operations and their inverses, and the history
  (`history.rs`, a thin wrapper over `engine`) applies them as steps. Nothing finds a change by
  comparing the open project afterwards (2.3's last pull request removed `History::track`,
  `track_as`, `amend` and `Prj::legacy_mut`). Heavy payloads (part models, embedded documents) are shared
  with `Arc` so that copies stay cheap. Derived state is written in one of four places, each
  before the history starts or inside a step: `Project::normalize` and the working copy of a
  project folder run on the project before `History::new` / `History::replace`; the client
  number a project takes when it becomes a working copy later (`Session::work_on_copy`) is
  rebased into the committed project and every undo step (`History::rebase`); the fixups of a
  commit (device ids, library ids, structure boxes, cable glands) join the step of the ops
  they follow (`History::track_ops`, `Engine::apply_over`); the pages of report blocks that
  follow the project are typed ops joined to the step that moved their rows (`History::join_last`).
  The write guard (`conventions/tests.rs`) fails any real bypass, a write to the open project
  that only a comparison of the whole project would find: `legacy_mut()`,
  `plugins_and_project()`, `edit_in_next_revision`, commands without a context body
  (`Registry::command`, `Spec`) and the comparisons (`track`, `track_as`, `amend`).
  `&mut Project` parameters and `Ctx::edit` are not bypasses ([D-R3](roadmap/decisions.md#d-r3)).
  The session's project (`Session.prj`, `Prj`) is read through `Deref` and written through
  typed ops (`Session::edit_ops`, `edit_typed`, `apply_typed`) or a command; tests write
  through `Prj::test_edit()` and `Session::edit` (feature `test-support`), which record what
  they change as typed ops.
- **No crate split (2026-10-24).** After the layering, `cargo check -p openecraft-core`
  from a clean build of the crate takes 16 s on the development machine, and the
  longest module files are `model.rs` (1 260 lines) and `reports.rs` (1 005 lines).
  That does not justify splitting the crate; the layer table gives the boundaries a
  split would follow if build time ever demands it (`model` + foundations, `analysis`
  with checks and reports, the output formats with `acadrust` and `jt` behind
  features). Roadmap 2.45 did split it: foundations (`openecraft-base`) and the formats
  with `acadrust`, the PDF fonts, `jt` and `xt` (`openecraft-formats`); clean
  `cargo check -p openecraft-core` fell from 21.7 s to the time in the pull request.
  It then moved the data model (`openecraft-model`), the design functions
  (`openecraft-design`) and each exchange format into crates of their own, and the
  editor's panes into `openecraft-panes` and `openecraft-remote`. A debug build of the
  editor after a one-line change takes 31 s instead of 38 s in the panel layout and
  37 s instead of 38 s in the model or a pane; the link of the editor takes most of
  the rest.
- **Report names.** Since file format 2 pages, report blocks and forms name reports
  by their snake_case name (`ReportId`), so reports of plugins can be report pages.
  `ReportKind` stays the enum of the built-in kinds; files of format 1 are converted
  when opened.

Page property evaluation uses `sections` for local sheet numbers and section counts.
Symbol property blocks take their page/project context from the rendering caller;
part fields keep the selected function assignment. Page template property defaults
remain data in `model/page_templates.rs`, applied by the shared template insertion.
