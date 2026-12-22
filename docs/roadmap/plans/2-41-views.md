# Plan 2.41: Views as stored query definitions

Roadmap item [2.41](../phase-2-object-model.md#2-41) (M, needs 2.4). Design: [queries.md](../../architecture/queries.md#views) ("Views", AG-25). Cited code is `feat/view-definitions` at `daded512b`, on the report definition stack of 3.20, read and not run. **No time in this plan is measured**; the targets are for PR 2 to check. "Map" marks a claim taken from the preparatory reading and not re-read.

**Status.** PR 1 merged (#1115). PR 2 (deltas) built: `Input::Device`, `IndexDb::changed_tags` with a patched merge, `Session::view`, the property test (`crates/openecraft-session/src/views/tests.rs`) and the view rows of `speed.rs` on `sample::structured_bench_project`. A local view sorts by nothing of its own (`ViewDef::sorts` empty): a sort makes it evaluate all rows after a change. PR 3 (Devices pane) built: `openecraft_panes::app::devices_pane` draws the shipped views from `Session::view` as lines of one height, only those on screen, asked again only when the project, the filter, the work area or the language changed; the project server's page groups its devices with the same view (further designations included). PR 4 (Pages pane) built: root `page` with the levels `page_tree`, `section` and `panel_layout` (`TreeNode::among` places the panel layout among the pages), the shipped views `pages` and `pages_by_structure`, `ViewParams::current` for the page open outside the work area, the pane drawn from `Session::view`, a parity test against the pane's former page list on every sample (`crates/openecraft-view/src/tree/tests.rs`). A view of pages is not local: it evaluates all its rows (no format, one per page) once per change; its levels read the project when the tree is built. PR 5 (Connections, Cables) built: root `wire_unit` (`ReportRoot::WireUnit`, rows keyed by `Object::Wire` of the first wire, names `wire.number`, `wire.points`, `wire.name`), root `cable`, shipped views `connections` and `cables`, `Session::view` builds a view of the analysis once per `Analysis::id`; the panes in `openecraft-panes` (`connections_pane`, `cables_pane`) with parity and counter tests. PR 8 (Messages, Review list) built: roots `issue` (rows keyed by `Object::Issue` of the finding key, names `issue.*` read without the interpreter, check titles from the plugins) and `comment` (`Object::Comment`, names `comment.*`), shipped views `messages` (level `issue.category`, four columns, a text input) and `comments` (five columns); `Session::view` makes a view of messages again when the messages, the project or the language changed; the Messages pane keeps its severity, accepted and page switches and its column sort over the rows of the view, the Review pane its page and done switches; parity tests against the former pane code over every combination of switches, filters and sorts.

Short names:

- VIEW = `crates/openecraft-view/src/project.rs`
- NAV = `openecraft/src/app/navigator.rs`
- FORMS = `crates/openecraft-model/src/model/forms.rs`
- PROPS = `crates/openecraft-model/src/properties.rs`
- IDX = `crates/openecraft-design/src/index/query.rs`
- LIB = `crates/openecraft-core/src/storage/library.rs`

## Goal and done-when

Roadmap: "The navigators of the editor are stored query definitions and update after an edit without a rebuild." Concretely:

1. **Stored.** Each list navigator draws a `ViewDef`. Shipped ones are registry entries that can be listed and copied; a project stores its own as library files.
2. **No rebuild.** After an edit of one page, the device view evaluates only the devices that page adds, removes or changes. A frame without an edit evaluates no row. Counters test this, not times.
3. **Views of analysed objects** (connections, PLC, strips) are built once per analysis, never per frame.
4. **Lazy.** Titles and the places under a device are made only for rows on screen.
5. **No visible change in the editor:** same groups, order, titles, menus and drag and drop. Parity tests compare with today's functions on the demo and every `sample::EXAMPLES` project.

In scope: Pages, Devices, Connections, Cables, PLC, Strips / plugs, Unplaced, Messages and the list of Review. Exempt: Layers, which is an editor grid (question 1).

Targets at 5,000 pages:

| Step | Target |
| --- | --- |
| First device tree | 100 ms |
| One-symbol edit to updated tree, index included | 10 ms |
| One frame | 4 ms |
| One keystroke in the filter | 16 ms |

## Current state

- **Devices and Pages are filtered, grouped and laid out while drawing,** so on every frame (NAV:41-62, 128-184).
- **The grouping functions are pure and reusable.** `sort_groups` and `structure_tree` are generic over the item (VIEW:98, 143). `device_groups_in` (VIEW:108) and `structure::type_groups` (`crates/openecraft-model/src/structure.rs:298`) are the parity oracles.
- **The index is only partly incremental.** `page_index` runs per page, but `project_index` merges all pages (IDX:87-114) and the whole `Index` is cloned (IDX:164).
- **A change of a device record loses its tag.** `TypedOp::Device` carries it (`crates/openecraft-model/src/engine/object.rs:436`); the change set keeps only `Area("devices")` (`crates/openecraft-model/src/changes.rs:140-142`).
- **`ReportDef` has the right parts and the wrong result.** Root, filter, sorts and columns fit (FORMS:463-555). `report_def::table` gives a flat table, merges all `groups` into one key and drops the object (`crates/openecraft-analysis/src/report_def.rs:212-226, 259-263`).
- **Device properties scan the project.** `computed` collects the symbols of the device before it looks at the key (PROPS:1912, 1219-1223).
- **Formats in definitions are not bound to property IDs** (`crates/openecraft-model/src/block_format.rs:671-672`), so renaming a property breaks them. Report definitions share this gap.
- **No benchmark covers a navigator** (`crates/openecraft-analysis/benches/speed.rs:42-62`).

## Design decisions

1. **`ViewDef` is its own type beside `ReportDef`** and shares `ReportRoot`, `ReportSort` and `ReportColumn`. One type with a `view` flag would leave `groups`, `each`, `total` and `code` to be refused in every view. "A report is a view with an output" holds for the shared parts, not for the file.
2. **A library kind of its own, `view_definition`,** as the architecture plans (`views/` in storage.md). It costs a table entry and a layout number, for which the report definitions are the pattern.
3. **The evaluator goes into `openecraft-view`.** The grouping functions are there, and the editor, the website and the project server already depend on it. `openecraft-analysis` may not depend on it (`openecraft/src/conventions/tests.rs:577-581`), so an evaluator there would copy them. `openecraft-api` gains the dependency.
4. **A level is a built-in key or a format.** `structure` nests to any depth, lists a device under its further designations and follows the structure management. `type` follows `type_designation`. Anything else is `{"format": "…"}`. Built-in keys never run the interpreter. Later keys: `page_tree`, `section`, `panel_layout`.
5. **Two stages.** `rows` runs the formats once per object. `tree` filters by inputs and work area and groups, running none. Typing in the filter box evaluates nothing.
6. **Inputs and the work area are arguments,** not stored values. A definition names its inputs and the formats each looks in. `run_view` takes both, and the group to show as `group`: the front ends treat a parameter named `path` as a file.
7. **A row carries its `Object`,** never `Object::Derived`, which is valid only within one run (PROPS:1078-1080). A root is added only with a stable key. Devices stay keyed by tag, as today.
8. **Actions stay in code,** bound to the kind of object: menus, drag, marks, locks. A project's own device view gets the device menu.
9. **No query per device.** A memo's dependencies are cloned and checked one by one (`crates/openecraft-query/src/db.rs:291-323`). The query engine stays at page level; the view takes the changed tags.
10. **Only views without other formats take the fast path.** A view is *local* when it uses only built-in levels and the names `device.tag` and `device.designations`. Any other view evaluates all its rows once per commit until PR 9.
11. **Registry first.** Shipped, plugin and external views are the same kind of entry from PR 1 on, as AGENTS.md asks.

## Pull requests

| PR | Size | Content | Done when |
| --- | --- | --- | --- |
| **1. Views headless** | M | `ViewDef`, library kind, evaluator for devices, two shipped views, `Registry::view`, external `views`, commands and tools | The shipped trees equal today's grouping on all samples; a view survives save, reload and undo |
| **2. Deltas** | M | `IndexDb` patches its merged index and names the changed tags; device keys in `ChangeSet`; views kept in `Session`; benchmark | An edit of one page evaluates only its devices; the budgets are in CI |
| **3. Devices pane** | M | Draws the view, visible rows only; the project server's page uses the same view | Parity holds; an idle frame evaluates no row |
| **4. Pages pane** | M | Root page; levels `page_tree`, `section`, `panel_layout` | The three modes equal today's; drag, marks and locks work |
| **5. Connections, Cables** | M | Root `wire_unit` for `wirenum::units`; cores from `Index::cable_cores` | Same rows as today; one build per analysis |
| **6. PLC, Strips / plugs** | M | Lookups per card and strip; rows for free channels, spares and unused pins with stable keys | Same rows; no project walk per card or strip |
| **7. Unplaced** | M | Placed functions per device in one pass; the parts database as an input | Same rows; one pass over the symbols per build |
| **8. Messages, Review list** | S | Roots `issue` and `comment`, flat views with columns | Filters and sorts equal today's |
| **9. Formats at scale** | M | Evaluator lookups (id to symbol, tag to symbols); formats of views and reports bound to property IDs; deltas from recorded reads | Renaming a property keeps a view; no device property walks the project |
| **10. Choosing a view** | S | Each pane offers the views of its root; copy a shipped view; the choice is kept per user | A project's device view shows in the Devices pane after a restart |

**Order.** 1, 2, 3 prove the model on the hardest tree. Then 4 to 8 are independent, except that 7 follows 6. By the map's counts Unplaced and PLC are the most expensive panes, so 6 and 7 may go before 4. 9 lands before 10, so that the editor does not offer slow or rename-fragile formats. The item closes with 10.

**What PR 2 builds**

- `Input::Device(u64)`, a hash of the tag, recorded beside `Area("devices")`; 0 means any device, for patches that name none.
- `IndexDb` compares the parts of a page before and after and gives the changed tags, or "all" when the page list or the symbols changed. `Loc::page` is a position, so moving a page shifts the later ones and merges in full.
- `Session::view(name, params)` updates a view only when asked, so a hidden pane costs nothing.
- Property test: an updated view equals a fresh one after random edits, undo and redo (pattern: `crates/openecraft-analysis/tests/it/incremental.rs`).
- `speed.rs` gains "open device tree", "edit, view updated" and "filter keystroke", with today's grouping timed beside them. `bench_project` has no structure in its tags (`crates/openecraft-core/src/sample/bench.rs:53-70`), so it gets a structured variant.

**What PR 9 has to respect.** "All recorded reads are at the own object" does not prove that a row depends on its own page only. `function.cross_references` reads other pages under its own name (PROPS:1972), as do `page.section_pages`, `page.section_last_number`, `page.previous_local_name` and `page.next_local_name` (PROPS:1879-1893). Set relations are recorded as one read of the set.

Left to other items: a designer pane, user-level storage (3.23), criteria lines (F23.5), row states and actions that place or assign, a title format and direction per level (additive fields, when a pane needs them).

## Risks

- **Unknown variants.** A build that does not know a `LevelKey` or `ReportRoot` cannot read the definition. Once a release has folder layout 15, each PR that adds a variant raises the layout.
- **Layout number.** `master` has layout 14 (12 page types, 13 report definitions, 14 check schemes); PR 1 takes 15 and archive version 10.
- **Order of further designations.** They come after a group's own devices (VIEW:108-126). A test pins it.
- **Slow formats until PR 9.** A view with formats of its own walks all symbols per device property. Only `run_view` and `define_view` reach it before PR 10.
- **Virtual rows need one height.** PR 3 must keep scrolling to the selected device working.
- **The server's page changes.** It leaves out further designations today (VIEW:354); with PR 3 it lists them as the editor does.

## Open questions

| # | Question | Default |
| --- | --- | --- |
| 1 | Is Layers exempt? | Yes; say so in the roadmap row |
| 2 | Does Connections keep listing numbering units, not point-to-point connections? | Yes, as a root of its own |
| 3 | May a project view take the name of a shipped one? | No; PR 10 lets a pane choose |
| 4 | Do work areas become views? | No; an argument until 2.39 |
| 5 | Are the page tree levels copied into the view? | No; the level reads `Structures::page_tree` |
| 6 | Does 2.33 need 2.41? | Propose that it depend on 3.20 instead |
