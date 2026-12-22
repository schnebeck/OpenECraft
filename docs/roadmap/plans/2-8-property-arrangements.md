# Plan 2.8: Property arrangements

Roadmap item [2.8](../phase-2-object-model.md#2-8) (M, needs 2.6). Issue #1162. Design:
[properties.md](../../architecture/properties.md#property-arrangements) ("Property arrangements", E-04-040), library
rules of #1126 (schemes and library items referenced by a stable ID, levels, project copy). Cited code is `master` at
`555e23083`, read and not run.

Short names:

- PROPS = `crates/openecraft-model/src/props.rs` (arrangements: built-in ones, capture, apply, define, remove)
- MPROPS = `crates/openecraft-model/src/model/props.rs` (the `Scheme` type, usage)
- ARR = `crates/openecraft-model/src/model/arrangement.rs` (the settings of a placed text)
- LAYOUT = `crates/openecraft-model/src/props/layout.rs` (where the texts of a symbol go)
- CMD = `crates/openecraft-api/src/builtin/properties.rs`, PLACE = its `properties/placement.rs`
- LIB = `crates/openecraft-core/src/storage/library.rs`
- TESTS = `crates/openecraft-analysis/tests/it/model_crate/props_layout.rs`

## Goal and done-when

Roadmap: "Each placement setting of an arrangement changes the drawn properties and is covered by a render test."
Concretely:

1. **Every setting is drawn and tested.** Each setting of a placed property text (text, format, text box, alignment
   box, value and unit, position, ARR) and of the entries for connection point designations and the contact image
   changes the drawing on screen, in SVG, PDF and DXF, and a test fails when a new setting has no render test.
2. **Referenced by ID** (#1126 rule 1). A placed symbol, a symbol variant's default and a function definition name an
   arrangement by its library ID. Renaming an arrangement changes nothing else.
3. **Resolution is one function.** A symbol shows the arrangement it chose; a new symbol gets the default of its
   variant, else the one of its function definition, else none, which is today's drawing (texts the symbol holds).
4. **Local changes survive.** A text changed at one symbol is not overwritten when its arrangement is edited and
   placed again, and the symbol shows that it differs ("user defined", as EPLAN).
5. **Levels and project copy** (#1126 rules 2 and 3). An arrangement of the company or standard library that a
   project uses is copied into the project, tagged with its ID and level, and a later library change shows up in
   sync (3.8), not silently.

## Current state

Most of the item is built under the name "placement scheme". What is missing is the ID, the local overrides, a
rule that every setting is tested, and the levels.

- **The type.** `Scheme` (MPROPS:30) holds a name, description, the entries (`PlacedProp`, one per property text) and
  the entries of connection point designations and contact image (`ArrangedText`, ARR:281). All settings of the
  architecture table exist (ARR:9-252) and are set by `place_property` with the parameters of PLACE:15.
- **Library kind.** `property_scheme` is a library kind keyed by **name** (LIB:126), stored in `data/properties.json`
  field `schemes`; its items have hidden IDs (`Project::library_keys`, `crates/openecraft-model/src/identity.rs:133`).
- **References are names.** `SymbolInst::scheme` (`crates/openecraft-model/src/model.rs:1677`), the variant defaults
  `Library::symbol_schemes` (`crates/openecraft-model/src/model/properties.rs:57`) and `FunctionDef::scheme`
  (`crates/openecraft-model/src/model/functions.rs:32`) hold the name. Nothing renames an arrangement today; a rename
  by hand would orphan every reference.
- **Built-in arrangements** are eight fixed lists in code (PROPS:133-171), translated where shown.
- **Copy on placement.** `apply_scheme` (PROPS:197) copies the entries into `SymbolInst::props`, moved by the symbol's
  reference point; the drawing reads only the symbol's own texts (`crates/openecraft-core/src/render.rs:1460`). The
  default comes from `default_scheme` (`crates/openecraft-model/src/properties.rs:631`: variant, then function
  definition), applied to a new symbol (`crates/openecraft-design/src/ops.rs:306`, `placement_ops.rs:97`) and on
  assigning a function definition (`crates/openecraft-model/src/functions.rs:704`).
- **Editing many.** `edit_many` (PROPS:254) changes several arrangements and places each again at every symbol that
  names it (`reapply`, PROPS:311), which **overwrites texts changed at a symbol** (`place_property`, CMD:922, keeps
  `SymbolInst::scheme`).
- **Render tests.** TESTS covers each setting one by one (lines 78-631: font, width factor, bold/italic/underline,
  colour, layer, hidden, name shown, both alignments, angle, line spacing, languages, text box, leader, alignment box,
  value and unit, offset, column and row, docking, DXF); the two `ArrangedText` entries are covered in
  `crates/openecraft-core/src/render/tests.rs:1201-1315`. No test ties the list of settings to the list of tests.
- **Unused arrangements** are a check (`crates/openecraft-analysis/src/checks.rs:114`) and a maintenance step
  (`crates/openecraft-model/src/maintenance.rs:113`).
- **Editor.** The Properties pane lists, creates, copies, deletes and edits arrangements
  (`crates/openecraft-panes/src/app/properties_ui.rs:700-800, 1251-1290`), by name.

## Design decisions

1. **Keep the name `Scheme` in code and the kind `property_scheme`.** The texts already say "placement scheme";
   "property arrangement" is the term of the docs. Renaming the type or the kind would change every file and the
   library layout for no behaviour. The editor's texts can move to "property arrangement" in PR 4 (question 1).
2. **A reference holds the library ID** of the arrangement (`Project::library_id("property_scheme", name)`). A
   built-in arrangement has the ID derived from its English name (`Project::derived_library_id`), which no project
   arrangement can have, since a project arrangement may not take a built-in name.
3. **Names stay readable on the way in.** Every lookup takes an ID or a name (`props::scheme`); IDs win. Files of
   earlier versions keep working without a conversion on load, so opening a project rewrites no page file. A rename
   turns the name references of the renamed arrangement into its ID first, so it never orphans one.
4. **A new arrangement gets its ID at once** (a UUIDv7 in `Project::library_ids`), so that a command that defines one
   and chooses it in the same step (`save_property_scheme`) stores the final ID; `follow_library_ids` keeps it.
5. **No new layout or archive version for PR 1.** No file is added or moved; a field changes what it holds. An older
   build reading an ID finds no arrangement of that name: the symbols keep the texts they hold and draw the same, only
   a new symbol of that variant gets no default there (risk 1).
6. **Copy on placement stays.** Drawing reads `SymbolInst::props`; resolving the arrangement at every frame would
   make every drawn symbol depend on the library. A change of an arrangement is placed again by an operation
   (`edit_many`), as today; the output of every existing project is byte for byte the same.
7. **Local overrides are per text, not per symbol** (PR 2): a placed text changed at the symbol is marked, and placing
   the arrangement again keeps it. A symbol with marked texts is shown as "user defined" beside its arrangement.
8. **Commands use the registry** (`CtxSpec` in CMD): the editor, command line and MCP share them. Every command that
   takes an arrangement accepts its name or ID and every listing gives both.

## Pull requests

| PR | Size | Content | Done when |
| --- | --- | --- | --- |
| **1. IDs and rename** | S | References by ID (symbol, variant default, function definition); lookups by ID or name; `rename_property_scheme`; listings give `id`; usage and unused check count by ID | A rename keeps every reference, undo takes it back, old files with names still resolve, the drawing of all samples is unchanged |
| **2. Local overrides** | M | A changed text at a symbol is marked; `reapply` keeps marked texts; `reset_placed_property` takes the arrangement's again; "user defined" in `get_symbol` | Editing an arrangement keeps a text moved at one symbol; resetting it takes the arrangement's place |
| **3. Every setting tested** | S | A table of the settings of PLACE and `ArrangedText`, each with the test that draws it; a test fails for a parameter missing from the table; the missing ones added (SVG and PDF for each group) | The table test passes and names every setting |
| **4. Editor** | M | Rename in the Properties pane; the arrangement of a symbol chosen in its property dialog, by ID, with "user defined"; texts "property arrangement" in four languages | Choosing and renaming in the editor go through the commands of PR 1 and 2 |
| **5. Levels and project copy** | M | Company and standard arrangements copied into the project with ID and level (#1126 rules 2, 3); sync shows changed arrangements (3.8) | A company arrangement used in a project opens without the library; a library change shows in sync |

**Order.** 1 first: everything after stores IDs. 2 before 4, so that the editor shows "user defined" from the
start. 3 is independent and closes the roadmap's done-when; it may go second. 5 follows the shared scheme storage of
#1126 (one pattern with check schemes, 2.34, and revision styles, #1154) and may be done there for all kinds at once.

**What PR 1 changes**

- `props::scheme(prj, r)`: an ID or a name; `props::scheme_id(prj, scheme)`; `props::rename_scheme(prj, old, new)`.
- `apply_scheme`, `set_default`, `define_function`'s `scheme`, `save_property_scheme` store the ID.
- `remove_scheme`, `reapply`, `apply_to`, `scheme_usage`, `unused_schemes` and the check `property_arrangements`
  match a reference by ID or name.
- `list_property_schemes` and `list_unused_property_schemes` give `id`; new command `rename_property_scheme`.
- Tests: resolution order (own choice, variant default, function definition, none); rename keeps the symbol's, the
  variant's and the function definition's reference; undo of a rename; a name reference of an older file resolves and
  is turned into the ID by a rename; SVG of the renamed project's pages equal before and after.

## Status

- PR 1: built (#1207).
- PR 3: built. The table of the settings is in `crates/openecraft-api/src/builtin/properties/placement/tests.rs`:
  every parameter of `place_property` and every setting of `arrange_symbol_text` (both targets), each with the test
  of TESTS or `crates/openecraft-core/src/render/tests.rs` that pins what it draws. A parameter without a row fails
  the table test; every row is run through its command and must change the SVG and the PDF of the page. The text
  height (`size`) got its own render test.

## Risks

1. **Older builds.** A build before PR 1 reads an ID where it expects a name: its symbols draw the same, but it
   does not find the default of a variant or a function definition, and `apply_property_scheme` without ids finds no
   symbol. Acceptable for a field nothing draws from; if not, PR 1 takes the next file format.
2. **Library merge by file.** `Library::merge` (`crates/openecraft-model/src/properties.rs:595-610`) keeps a variant
   default only when its arrangement is known by name. A default that holds an ID of another project is dropped, as an
   unknown name is today. Library sync of 3.8 carries the IDs and is not affected.
3. **Mixed references.** Until a rename, a reference may still be a name. Every comparison goes through one function
   (`props::refers`), so no caller compares strings itself; a test pins both forms.
4. **Same layout number as #1154.** PR 1 needs none; PR 5 may, and then follows whichever of the two lands first.

## Open questions

| # | Question | Default |
| --- | --- | --- |
| 1 | Do the editor's texts say "property arrangement" instead of "placement scheme"? | Yes, in PR 4, all four languages |
| 2 | Does an arrangement of a function definition also apply to 3D placements (architecture: "for 3D placements")? | Later: the panel layout has no property texts yet; a row of its own when it does |
| 3 | Should a reference by name be converted on load, so files hold IDs only? | No: it would rewrite every page file of an old project; a rename converts the ones it needs |
| 4 | Order of the defaults: variant before function definition (today) or the reverse? | Keep today's: variant first |
