# Computation and extensibility

How derived results are cached and recomputed incrementally, how block properties are evaluated, how reports are defined and which later features the foundations carry.

**In short:** derived results such as nets, checks and reports are cached, recomputed only when their inputs change,
and computed off the UI thread.

| Piece | What it does |
| --- | --- |
| Incremental queries | Compute nets, cross references, checks, reports, routing and computed properties, in the style of `salsa`. Each query depends on individual properties. Libraries are marked durable, so page edits skip them |
| Immutable snapshots | Let workers, plugins and servers read the project without copying or locking it: pages and record groups are shared (`Arc`, copied on write), so a snapshot costs one pointer per page and group, not a copy |
| Jobs | Run heavy work locally or on a server through one API. They can be cancelled and report progress and partial results |
| Results cache | `.cache/` in the project folder, one cache layer with the open cache ([storage.md](storage.md#storage)): the results of a page (its scan, index entries, local findings) are keyed by the hash of its engineering file, the engine version and the language, so a reopen recomputes only changed pages; global results are rebuilt from the cached page results. Filled in the background; can always be rebuilt. The visible page is always computed locally first |
| Determinism | Shared results are identical on native, WASM and server |
| Analyses and plugins | Incremental queries in Rust or sandboxed WASM. Units are part of the schema. New properties appear in tables, reports, filters and MCP without code |

## Evaluating block properties

Block properties are the largest computed workload: thousands of formats, each reading several objects. They are
evaluated like this:

1. **Compile once per format.** A format is parsed and type-checked into a small evaluation tree once. All objects
   that use the same format share it, found by the hash of its text.
2. **Record what was read.** Evaluating a format for an object records every property and every set (such as "all
   functions of this device") it read.
3. **Reverse index.** From each property and set to the block properties that read it. An operation marks exactly
   those as out of date, nothing else.
4. **Visible first.** Out-of-date block properties on the visible page are recomputed at once; the rest follow in the
   background, on several threads.
5. **Large changes as a job.** When one change makes more than a few thousand results out of date, for example a
   changed project property, they are recomputed as a background job with progress. The visible page still comes
   first.
6. **Kept across sessions.** Results are stored in the results cache with the hash of their inputs, so opening a
   project does not compute them again.
7. **Superseded work is dropped.** Being out of date is a mark, not a queue: changing a property ten times marks its
   dependents once. Every computation records the revision it started from; when a newer edit changes one of its
   inputs, it is cancelled and its result discarded, and only the latest state is computed.
8. **Early cut-off.** When a recomputed value equals the old one, the values that depend on it are not recomputed.

Budgets enforced by the benchmarks: an edit that affects 10,000 block properties brings the visible page up to date
in under 100 ms; opening a project with cached results computes no block property.

## Reports

Reports are not fixed in the software. Every report, built-in or custom, is a report definition: a library item that
says what is reported and how it is grouped, summed and laid out.

- **Data:** the kind of object (devices, functions, terminals, cables, connections, parts, pages …), a filter written
  in the format language, and the sort order.
- **Grouping and summing:** group by any property or format, such as part number for a parts list; sum, count or
  combine the rows of a group with the aggregates of the format language.
- **Columns:** each column is a format, so a column can compute, look up, replace and combine anything a block
  property can.
- **Layout:** a form (a table or a drawn form) and the pages it fills ([E-14-013](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)).
- **Code where it is needed:** a definition can call a plugin in Rust or sandboxed WASM for summaries the format
  language cannot express, and plugins can add report definitions of their own.
- **For every user:** a report designer in the editor shows the definition as a table of columns, groups and
  filters with a live preview, and writes the same file. The built-in reports are shipped as definitions, so any of
  them can be copied and changed.
- Reports are incremental queries like any other result, so open reports stay up to date as the project changes.
- A report definition is a view definition ([Views](#views)) plus an output: pages ([Report blocks](#report-blocks)), a
  file (labels, export profiles, [storage.md](storage.md#interchange)) or the screen.

## Views

Resolves [AG-25](coverage.md#ag-25-navigators-filters-and-trees-as-stored-query-definitions).

Navigators, filters, tree views and property overviews are one stored item, the **view definition**, a library kind
(`views/`). A report definition is a view definition with an output. A working section is a view definition too ([Working sections and subprojects](collaboration.md#working-sections-and-subprojects)).

| Field | Meaning |
| --- | --- |
| Root kind | The kind of object listed: pages, devices, functions, terminals, connections, parts and so on |
| Filter | A format expression over the root object, or a reference to a `schemes/filters` item. The editor shows it as lines of criteria (property, operator, value, active, negated, language), joined by AND with an OR line starting an alternative ([E-23-052](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)); lines and expression are the same parsed tree |
| Grouping | Ordered levels, each a built-in key (`structure`, nested by the identifiers of the structure, or `type`, the type designation, for devices; `page_tree`, `section` and `panel_layout` for pages), which runs no format, or a format that gives the group key, and a block format for the group node; a leaf format per object type ([E-23-063](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)). No levels is a list view |
| Sort | Formats with direction, per level |
| Columns | A format and a width each, in order; the property configuration scheme of the property overview is a view with columns only ([E-23-070](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)) |
| Quick inputs | Named parameters of the filter that the pane shows as input boxes; several may be used at once ([E-23-130](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)) |

- **Where a view lives.** In a library like every item; a user keeps private ones with the other user settings and a
  project can save views with itself ([E-23-130](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)), at the override levels of
  [properties.md](properties.md#property-definitions). The editor's navigator panes are views bound to a pane;
  nothing special-cases a navigator.
- **Evaluation.** A view is an incremental query like a report. A tree computes group keys from the indexes and
  expands lazily: only the groups on screen are built, so a project of 5,000 pages opens a tree in the time of one
  level. Filters run on indexes where the criterion is a plain property comparison, otherwise on the objects in view
  order, visible first.
- **Deltas.** A session keeps the rows of each view asked for and brings them up to date only when it is asked
  again, so a view no pane shows costs nothing (`Session::view`). The device index patches its merge with the pages
  that changed and names the tags whose entries differ (`IndexDb::changed_tags`; another list of pages or other
  symbols merge in full, as `Loc::page` is a position); a change set names the rows of the device table by the hash
  of their tag (`Input::Device`, beside `Area("devices")`). A *local* view, whose levels, filter and inputs read
  nothing but the device's tag, its row and the parts (`is_local`: the shipped ones), evaluates the rows of those
  tags only; any other view evaluates all its rows once after a change, until formats record their reads
  ([plan 2.41](../roadmap/plans/2-41-views.md), PR 9).
- **Drawing.** The Devices pane (`openecraft_panes::app::devices_pane`) asks for its view only when the project
  (`Prj::generation`), the filter, the work area or the language changed, and only when it was drawn the frame
  before; it flattens the tree into lines of one height (groups, devices, the places of an open device) and draws
  only those on screen, so an idle frame evaluates no row and makes no title. The project server's page groups its
  devices with the same view.
- **Views of the analysis.** The root `wire_unit` lists the numbering units of the connections (`wirenum::units`),
  each the object of its first wire (`wire:<id>`) with its number, connection points and net name read without the
  interpreter (`wire.number`, `wire.points`, `wire.name`). The session builds such a view once per analysis
  (`Analysis::id`), whatever else changed; the Connections pane draws the shipped view `connections`. The Cables
  pane draws the view `cables` (root `cable`) and takes the cores of a cable open from the device index
  (`Index::cable_cores`), not from the pages. The root `issue` lists the messages of the check (`Analysis::issues`),
  each the object of its finding (`issue:<key>`, `Issue::finding_key`) with the page, object, check title and
  category read without the interpreter; the session makes it again when the messages, the project or the language
  changed, since a check run of a part replaces the messages of the same analysis. The root `comment` lists the
  comments of the review (`comment:<id>`) and is made again after any change. The Messages pane draws the view
  `messages` and keeps its switches (severity, accepted, page) and the column sorted by; the Review pane lists the
  view `comments` and keeps its switches (all pages, done ones).
- **Written once.** Names in a view are bound to property IDs, as formats are, so renaming a property does not break
  a stored view.

## Comparison

Resolves [AG-07](coverage.md#ag-07-revision-data-project-comparison-and-verification-of-an-incoming-project).

`compare(a, b, scheme)` takes two states and returns a list of **changes**: (kind of change, kind of object, key in
a, key in b, property ID, old value, new value). Kinds of change are added, deleted, changed and moved.

- **Same history.** A project and its own snapshot or revision share IDs, so objects pair by ID. This is what
  [revision marking](drawing-output.md#revision-marking) reads.
- **Unrelated projects.** IDs differ, so pairing needs a **comparison scheme** (library `schemes/comparison`), which
  gives per kind of object a *matching key* as a format, tried in order and stepwise: pages by page name and type,
  then devices by tag within the paired page, terminals by device and designation, and so on
  ([E-19-044](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/19-revisions.md)). Objects with a foreign key
  ([storage.md](storage.md#interchange)) in both pair by that first. An unpaired object in a is deleted, in b added.
  Pairs of an ambiguous key are reported as such and not paired.
- **What is compared.** The same scheme lists per kind the properties compared and whether added and deleted
  objects of that kind count as changes ([E-19-043](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/19-revisions.md)). It may list project
  settings too: project settings are properties of the project record ([storage.md](storage.md#settings-and-maintenance)),
  so settings and data use one mechanism ([E-15-004](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md),
  [E-15-005](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)).
- **Deleted objects.** A deletion is in the operation log and the snapshots, so the comparison and the revision
  overview list deleted pages without a table of their own.
- **Cost.** Matching is a hash join on the keys, linear in objects; property comparison is per matched pair on the
  scheme's properties only. It runs as a job with partial results (one kind after the other), cancellable.

**Verification of an incoming project** ([E-15-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md),
[E-15-003](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)) is a named run of three things on the incoming project: the check
scheme ([Checks](#checks)), a comparison with the reference using the scheme's settings and data properties, and
the planning rules as a rule set. The reference is a revision snapshot or an archive (`.oecz`) opened read-only; no
object of its own is needed. The result is one report: changes by kind, new findings by check, and rule violations.
It makes no operation on either project.

## Checks

Resolves [AG-16](coverage.md#ag-16-checks-findings-acceptance-state-schemes-scoped-runs).

A check is an incremental query that returns **findings**. Built-in checks and the checks of plugins
(`openecraft_api` `Check`, [plugins.md](../plugins.md)) share this form.

- **Finding** = (check ID, severity, category, object IDs, discriminator, message template and arguments). The
  **finding key** is the hash of the check ID, the sorted object IDs and the discriminator (a small value that tells
  two findings of one object apart, such as the property ID or the conflicting value). IDs make the key stable under
  renames and moves. A plugin that supplies no discriminator gets the hash of its message template and arguments.
- **Derived and cached.** Findings are results in the results cache; a finding that no longer holds disappears on
  the next recompute without any operation.
- **Acceptance and completion** are records `finding_state` (finding key, state, author, date, comment), changed only
  by operations, so they travel with the project, can be undone and appear in the history. A state record whose
  finding is gone stays; one whose object is deleted is deleted with it; maintenance removes the rest
  ([storage.md](storage.md#settings-and-maintenance)). Filters such as "only completed" are filters on the key's
  state ([E-15-019](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)).
- **Check schemes** (library `schemes/checks`) list per check: enabled, severity, category and parameters. A
  check that takes parameters, such as the mandatory properties of a segment definition
  ([E-18-118](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md)), is one entry with its parameters in the scheme; the project
  and the parts library name their scheme in their settings ([E-15-012](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)).
- **Scoped runs.** A run takes a scheme and a scope, an object set (a selection, the pages chosen, a function, or
  the whole project; [E-15-016](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md), [E-15-023](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)). A
  check declares whether it is *local* (its findings depend only on the objects it is asked about and their
  neighbours) or *global* (duplicate names, completeness of a device). Local checks are queries per object, so a
  scoped run computes only those in scope; global ones are computed once and their findings filtered to those whose
  object IDs touch the scope.
- **Online checks.** Checks at input (tag syntax, bounds) are the validation of
  [properties.md](properties.md#validation-and-protection) run when an operation is made; they give the same
  finding as the project check.
- **System messages** (events of the program, not findings of the data) go to the session log with the history, not
  into the project ([E-15-028](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md)).

## Routing

Resolves [AG-09](coverage.md#ag-09-routing-networks-and-routes-as-derived-data). A connection here is identified by its
derived key ([Connections and definition points](domain-model.md#connections-and-definition-points)).

**Stored (records, changed by operations).**

| Record kind | Fields |
| --- | --- |
| `route_node` | ID, placement (page or layout space), position, elevation, kind (bend, opening, junction, entry, enclosure opening), optional connection point ([E-09-062](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/09-cables.md)) |
| `route_segment` | ID, node A, node B, medium class (wire, cable, tube, pipe), cross-section, length override (empty = geometric), closed flag |
| `route_pin` | Connection ID (or cable ID for a joint path), ordered segment IDs, kind (manual, joint) |

Nodes and segments are placed objects like others (a topology page or a layout space), so the network moves,
copies and undoes with the rest of the project ([E-09-058](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/09-cables.md),
[E-16-146](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/16-panel-layout.md)).

**Derived (results cache, keyed by the hash of their inputs).**

- `route(connection)`: the ordered segments, the length and the entry points, a shortest path in the network graph
  from source to target. A pin is followed first; a closed segment is never used; ties are broken by segment ID, so
  the result is the same everywhere. A pin that no longer fits the network (a segment deleted or no longer
  connected) is ignored and reported as a finding of the checks.
- `joint_path(cable)`: the paths most of its connections use, or the cable's pin; the connections are then routed
  again with it preferred, and the cable length follows ([E-09-079](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/09-cables.md)).
- `fill(segment)`: the sum of the cross-sections of the routes through it against its capacity; a check reports
  overfilled segments.
- Free routing of tubes outside a network ([E-17-040](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/17-fluid-process.md)) is a route whose
  control points are a stored pin of kind free; without edits it is derived.
- A route change onto a chosen track is a pin ([E-17-041](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/17-fluid-process.md)).

**Dependencies and speed.** A route depends on its end points and on the network component they are in. The
reverse index maps a segment to the routes through it and a node to its component, so moving a cabinet part
invalidates only the routes of its component and, with early cut-off, nothing downstream when the lengths are equal.
Length and route properties (`route.length`, `route.segments`) are read-only block properties that depend on the
result. Routing a whole project is a job with partial results (by component) and progress; the page on screen is
served from the cache first.

## Regions

Resolves [AG-19](coverage.md#ag-19-regions-that-assign-structure-and-names-by-geometry).

A **region** is a placed object with a closed outline on a page or in a layout space: a structure box, device box,
macro box or mounting panel (the objects themselves are in [domain-model.md](domain-model.md)). It carries
properties, such as a structure identifier or a device tag, that the objects inside it may take.

- **Containment query** `containing(object) -> [region]`, innermost first. Regions of a placement are in an R-tree
  (the page's, [speed.md](speed.md)); the test is the object's reference point (its insertion point; for a placed
  3D part its origin) inside the outline, with a per-kind rule "fully inside" for regions that need it. Connections
  and texts are contained through the object they belong to.
- **Derived and cached per placement.** The result depends on the region outlines and the object positions, so moving
  an object recomputes its own entry and invalidates only the block properties that read its region values;
  moving a region recomputes the objects inside the old and new outline. Many moved objects are a job.
- **Inheritance.** A property that opts in through its definition (`Inherit from region`) takes its value, when
  the object has none of its own, from the nearest containing region that has one. The place of this source in the
  order of resolution is in [properties.md](properties.md#property-definitions).
- **Tag adoption.** The name an object adopts from a region or from the object before it in the search direction
  ([E-04-028](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md), [E-03-047](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/03-structure.md)) is a derived value
  (`adopted_name`) with a stored override: the object's own entry. Nesting and the removal of repeated tag parts
  ([E-03-048](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/03-structure.md), [E-04-067](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md)) are a format over
  the chain `containing(object)`, not code. A new value is computed on every move, so moving an object into a box
  changes what it shows and nothing is stored.
- **Scale and layers.** A region scales its texts with the page on schematics only when its kind says so
  ([E-03-021](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/03-structure.md)); the region's outline layer is an ordinary layer property.
- **Macro boxes** ([E-12-032](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md)) use the same query as a selection: the objects the
  box contains are what a macro stores.

## Report blocks

Resolves [AG-15](coverage.md#ag-15-report-blocks-generated-pages-and-forms).

A report that produces pages is stored as a **report block**: a record with the report definition key, the form key,
the scope (an object set, such as a structure level), options and a state.

| Field | Meaning |
| --- | --- |
| Definition, form | Library keys, bound to IDs as for formats |
| Scope | The structure level or page set that the block belongs to and reports on |
| State | `live` (follows the project) or `frozen` |
| Options | Generate a page even when the result is empty; combine the results of several groups on one page with a minimum number of rows per group ([E-14-022](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)) |
| Result hash | The hash of the query result the pages were last made from |

- **Generated pages are project objects,** ordinary pages and placed elements, linked to their block (records of
  `links`); they are not cache. Sorting into the page structure uses the page kind and the sort keys
  ([E-14-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)).
- **Regenerating** is one operation per block: run the report query, lay the result out with the form, compare with
  the existing pages and emit operations only for what changed. Page *i* of the block keeps its ID; pages are added
  or removed at the end. An unchanged page therefore gets no operation, so the changed-pages filter is a filter on
  the page's last change, taken from the history index ([E-14-035](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)).
- **Out of date** is derived: the block's result hash differs from the current query result. The report overview
  lists out-of-date blocks; *Update* regenerates a selected level, always whole blocks
  ([E-14-033](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)); a setting regenerates stale blocks at the end of each batch.
  Regeneration never runs inside the operation that made it stale, so it cannot loop.
- **Frozen** blocks are not regenerated; their pages remain and can be detached to ordinary pages. Deleting a block
  deletes its pages (one undo step).
- **Forms** stay library items. A form has areas with placeholders bound to format expressions, a fill rule
  (by row or by column, and the direction), a row count per page, and aggregates over an area (page sum, carry-over,
  [E-14-048](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)). The revision overview and the page revision data are reports
  on the revision records ([operations.md](operations.md#revisions)).
- **Labels and files** are report definitions with a file output and an export profile
  ([E-14-066](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md)).

## Future capabilities

These foundations carry later features:

| Future capability | Relies on |
| --- | --- |
| Circuit and control-logic simulation (#263) | Queries, jobs, branches |
| Short-circuit and arc-flash studies across variants | Units, determinism, branches |
| Thermal and lighting calculation (#278) | Jobs, GPU compute, results cache |
| Layout and routing optimisation | Cancellable jobs with partial results |
| Cross-project analytics | Columnar export, search index across projects |
