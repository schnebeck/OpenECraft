# Plan 2.2: Structure identifiers as aspects and segments

Roadmap item [2.2](../phase-2-object-model.md#2-2) (size M there, needs 2.1). Design:
[standards.md](../../architecture/standards.md#structure-identifiers), [object-model.md](../../architecture/object-model.md),
[versions.md](../../architecture/versions.md). Cited code is
`arch/next` at `2fb973b5`, read and not run. **Assumption** marks what was not verified in code.

## Result in short: split it

2.2 is not M. The structure part is M; the tag part is L to XL and collides with the running work on 2.3.

- **2.2a, now (4 pull requests):** the identifiers become rows with hidden IDs; pages, boxes and settings refer to them.
- **2.2b, after the last pull request of 2.3 (5 pull requests):** device tags become identifier IDs plus the own name.
- **The done-when of the roadmap is met only at the end of 2.2b.** 2.2a meets it for pages and structure boxes.

## Goal and done-when

"Stored" means every persisted form: project file, project folder, a persisted operation log (question 1); the
SQLite store is gone with decision [0.18](../decisions.md#d-0-18) and [D-R10](../decisions.md#d-r10), without a conversion.

1. **Rename:** for every example project, rename each level of each aspect. One segment row changes in the store form.
   Every tag, cable tag, page designation and report that showed the old level shows the new one.
2. **No tag stored as text:** a test walks the store form of every example and fails on a text that equals a tag,
   `tag:pin` or page designation of the project. Named exceptions only: texts people typed (descriptions, notes),
   accepted check messages, free-text property values, revision snapshots, baselines, records kept by importers
   (`import_sources`), values at the last export (`integration.baseline`).

Both tests run for pages, boxes and settings at the end of 2.2a, and for everything at the end of 2.2b.

Not in 2.2: user-defined aspects, custom prefixes and separators ([4.6](../phase-4-parity/README.md#4-6)), sort keys
(2.15), main functions and merged devices (2.16, 2.17), functions and placements (2.19).

## What exists today

Paths are in `crates/openecraft-core/src/` unless a crate is named.

- **Structure data** (`model/structure.rs`): `Aspect` is an enum of six. `Dt` is a split tag of seven texts.
  `Entry { aspect, id, description }` is a *defined* identifier; its `id` is the whole text `A1.P2`. Identifiers in use
  need no entry. `Structures` is stored through `Stored`, which keeps `==` and `#` in `more_aspects` and `more_entries`
  for older versions. `uses_newer_data` has no caller. `Structures` has no `extra`: unknown fields are dropped.
- **Logic** (`structure.rs`): parses and writes tags, `scope`, `sources`, levels computed from the text. `rename`
  rewrites pages, boxes, entries, work areas and, tag by tag through `ops::rename_device`, the devices.
- **Pages:** six texts each. Most helpers take `&Page` without the project (`page_structure`, `Dt::of_page`).
- **Devices:** tags are complete texts. `SymbolInst.tag`; `devices`, `strips`, `plugs`, `plc_cards` are maps by tag.
  `Project.device_ids` maps tag to hidden ID (`identity.rs`, `sync_device_ids`): a permanent ID exists, but nothing
  except property rows refers to it. Cables and harnesses have an `id` and a `tag`; wires name their cable by its tag.
- **Inheritance is an edit rule, not data:** an aspect equal to the place counts as inherited (`structure::sources`).
  `structure_boxes::follow` and `ops::set_page_structure` rename devices after a change.
- **Readers:** `index.rs` groups by `s.tag`; `netlist.rs` has tags in pin keys and fingerprints; `letter_codes.rs`
  classifies by tag; `device_boxes.rs` joins functions by equal tag; `page_tree.rs` reads `Dt::of_page`.
- **Operations:** `TypedOp::Device` is keyed by tag; `PropRef::SymbolTag` and the page aspects carry text; `Structures`
  goes through `SetField`. `rename_device`, `rename_structure`, `set_page` and structure boxes use `legacy_edit`.
  The last three wait on id-keyed device ops.
- **Stores:** in `RULES` of `storage.rs` `structures` is one file; `devices`, `strips`, `plugs`, `plc_cards` are
  `Rule::Map`, one record per tag. The SQLite store of 3.1 PR 10 holds the same records (`records(field, key, json)`)
  until 3.24 converts it back to files.
- **Versions:** `FORMAT = 4`, steps in `archive::convert`. A newer format opened read-only in the editor, the command
  line refused to save it and the project server to open it, until [2.10](../phase-2-object-model.md#2-10) refused it everywhere ([D-R5](../decisions.md#d-r5)). Five open feature branches looked at also have 4.
- **Plugins:** `openecraft-api/src/external.rs` sends the serde form of `Project` and reads a whole project back.

**Upstream #352 (`f473e39d`) brought:** letter code schemes, the aspects `==` and `#`, levels as a tree computed from the
text, a rename that takes the levels below along, type and further designations. **It did not bring:** rows or IDs for
levels, references instead of text, a device key other than the tag.

**Defects found while reading** (by reading only; PR 1 proves and fixes them):

- `ops::rename_device` does not touch `wiring_marks` (`from`, `to`), the route keys in `layout.frozen`, `controls` and
  `laying` (`wire_key` is `from|to`), `inspection.results.circuit`, `inspection.sources.device`, and `device`, `earthing`,
  `combiner` of the solar arrays. After a rename these point to a device that is gone.
- `ops::check_tag` refuses a tag starting with `#`, and `structure::parse_designation` such a designation.
- `PropRef::PAGE` (`engine/object.rs`) has no `==` and no `#`: a changed `Page.assignment` or `Page.other` falls back to
  a whole-field `SetField` (`Op::Legacy` is gone since 2.3 PR 16), or is an error in `Ctx::edit`. A file of 2.3: tell its author.
- `Dt::parse` keeps the last of a repeated aspect (`=A1=B2` gives `=B2`): such a tag cannot be rebuilt from its parts.

## Size: counts

Run in the repository with `R=origin/arch/next`; tests are left out; `-lE` in place of `-hE` counts files:

```bash
git grep -hE '<expression>' $R -- '*.rs' ':!*tests.rs' ':!*/tests/*' ':!*/benches/*' | wc -l
```

```text
lines files  expression
2.2a
   95    24  (page|pg|p|prj\.pages\[[a-z_]+\])\.(function|location|installation|assignment|product)\b
   63    23  Dt::parse|Dt::parse_structure|Dt::of_page
   65    42  structure::(complete|relative|complete_at|relative_at|scope|page_structure|page_designation|page_full_name)\(
2.2b
 1006   162  \.tag\b                        (core 758, editor 135, API 68, canvas 41, others 4)
   52    21  \.tag = |\.tag=[^=]            (assignments; a subset of the line above)
   45    33  \btag: String                  (fields and parameters)
  195    77  \btag: &str
  234    85  \.devices\.(get|entry|insert|remove|contains_key|keys|iter|values|get_mut|values_mut)
  131    29  \.(strips|plugs|plc_cards)\b
   34    10  \bdevice_ids\b|device_id\(
   26    14  rename_device\(
```

These are noisy upper bounds: `.tag` also matches report rows, `.devices` other lists. Test files add 478 lines with
`.tag` and 4,166 lines with a text that looks like a tag (`"(=|\+|-)[A-Z0-9][^" ]*"`, both over `'*tests.rs'`).
29 model fields hold a tag or tags by their name: expression
`pub (tag|cable|device|device_tag|owner_device|circuit|earthing|combiner): String|pub (devices|channel2): Vec<String>` over
`model.rs` and `model/`. Some are not tags (`PlcCard.device` is a device description). Maps keyed by tag and `tag:pin`
keys come on top. PR 1 writes the exact list.

## Design decisions

1. **Segment row.** `Structures.segments` holds `StructureSegment { id, aspect, parent, text, join, description, defined }`
   (`preplanning::Segment` exists). `id` is an ordinary object ID; `parent` 0 is the top level, so `A1.P2` is row `P2`
   under `A1`. `text` is the one place a level is written. `join` is kept only where it is not `.` (products use `-` and
   `.`), so every identifier is rebuilt exactly. 4.6 replaces it by the separator of the aspect.
2. **Aspect by ID.** Reserved IDs 1 to 6 in a number space of their own for the built-in aspects. 4.6 adds user aspects
   as rows with object IDs, without changing the references. Prefixes are never stored in a tag.
3. **Reference.** `StructureRef`: per aspect at most one ID, the deepest segment. Used by pages, boxes, report blocks,
   pre-planning and, in 2.2b, by device names.
4. **Used but undefined.** Every identifier in use gets a row with `defined: false`, so `structure::problems`, `overview`,
   `define_used` and `remove_unused` answer as today. Undefined rows nobody uses are dropped like dead device IDs.
5. **No "inherit" marker.** Every holder has its full reference, as tags are complete today. A marker would split a
   device whose functions sit on pages of different structure and change `move_devices = false`. 2.37 may revisit it.
6. **Readable text stays in memory as derived data.** `Page.function` and later `SymbolInst.tag` stay for readers, are
   filled from the rows and not written in the store form. One function fills them (`names::refresh`), only setters
   change them, a ratchet file counts other writes. They stay part of `PartialEq`: queries compare pages to cut off early.
7. **Two written forms.** *Store form* (files, folder, project server): IDs only. *Exchange form*: today's JSON
   with texts, for `Clip`, macros, templates, revision snapshots and external plugins. A thread-local switch chooses, as
   `with_writer` in `model/document.rs` does. Exchange is the default: a lost text would be silent there. Reading: an ID the
   project knows wins, else the text is looked up and gets a row (`names::adopt`). Plugins get no IDs in the holders, so
   their edits count, and `API_VERSION` stays 1. **Assumption:** the switch works for snapshots nested in a project.
8. **Upgrade** is `names::adopt` on the texts. Test: the exchange form of the result has the same texts as the source, for
   every fixture, every example and random tags.
9. **Device key (2.2b).** `device_ids` becomes `names: id -> ObjectName { structure, name, verbatim }` for devices, cables
   and harnesses. `name` is the own part (`-K1`), stored once. `verbatim` keeps an irregular tag that cannot be rebuilt
   (repeated or unordered aspects, imported blanks); a check lists these, a rename clears it. The four maps become
   `ByDevice<T>`: keyed by ID, with the calls by tag and the iteration in tag order of today, so no output changes its
   order. **Assumption:** most of the 234 and 131 lines then compile unchanged.
10. **Two scopes of a tag edit** (issue #1132). *At a placed function* (its properties, `update_symbol --tag`): only that
   function changes device. It leaves its device and joins the device of the new tag, made when missing, with what is set
   on it: its properties, connection point logic, further placements and, as the main function, the parts of the device
   (they sit on the main function, EPLAN E-04-045) and its panel item. What it inherited comes from the new device. A
   device left without functions is deleted in the same undo step; a device whose only function moves to a free tag is
   renamed instead, so that it keeps its ID. Joining an existing device is one undo step; the checks report what does not
   fit (two main functions, auxiliary functions without main function). *At the device* (navigator, `rename_device`, the
   rename of the Device tab): the device is renamed and every function, part, panel item, cable end and BOM line follows
   by ID; nothing leaves it. A rename onto a tag that exists is the merge of 2.17. Import and upgrade link IDs once by
   tag; after that only IDs count. Code: `placement_ops::retag`, `ops::rename_device`.
10. **Equal names, two IDs** (offline edits, merged branches): joined by text, references moved to the ID that stays: the
    server's in `collab::merge` (theirs win, as today), else the lower one. 2.17 makes the device case a logged operation.
11. **Rename is not merge.** Renaming to an identifier that exists is a merge (`merge` flag today): holders move to the
    other row, the old row goes. Refused when two devices would get one tag, as today.
12. **`tag:pin` keys** of wiring marks, terminations and routes become `id:pin` (2.2b PR 4). 2.43 gives connection points IDs.
13. **Text on purpose:** `WorkArea.filter` and report `groups` are patterns. Page codes (`&EFS`) stay text (question 3).
14. **Older versions.** Format 4 builds that know the read-only rule open the new file read-only and show **no
    structure**, after 2.2b no tags, because no text copy is written (question 2). Formats 0 to 4 upgrade on open with a
    `.format<N>.bak` backup. `more_aspects` is no longer written; its reader stays for the upgrade.
15. **History.** A revision snapshot holds pages only, so it keeps the texts of its time: a released revision never changes
    and a rename still shows as pending. Baselines hold a whole project with its own rows.
16. **Released pages.** `structure::rename` changes tags on locked pages without asking, unlike `rename_problem` for one
    device. 2.2 keeps that and lists the pages in the answer (question 6).

**2.3 operations.** A rename is one op `RenameSegment { id, before, after }`; a page gets another structure by `SetProp`
with a value `Structure`. Old `PropRef` variants stay readable. Apply and undo both end in `names::refresh`.
**2.4 queries.** The change set of a rename lists every page with a holder of the segment or a level below it, and the
areas it touches; else queries keep old texts. Index and netlist by ID come later and make a rename cheaper.
**Shared projects.** A user without the project lock may bring new segments with a page: `collab::merge` takes missing
rows over, joins equal ones and refreshes. Client numbers prevent ID clashes as for other objects (scattered IDs
give way to client numbers per working copy, item [3.28](../phase-3-project-file.md#3-28)).

**Performance.** Reading a tag costs what it costs today. Loading fills each text once, by one lookup. A rename walks the
project once, not once per device as `rename_device` does. Budget: `cargo bench -p openecraft-core --bench speed` stays
within its limits and opening 1,000 pages is at most 3 % slower; measured in PR 3 of both parts.

## Pull requests

Each merges alone, after the full checks. "With A" (2.3, 2.4) or "with C" (storage): the author of that work owns a
file named there and reviews that part.

### 2.2a: identifiers, now

**PR 1 (S). List of tag fields, missed renames.** `structure/tag_fields.rs` (new): one function visits every model field
that holds a tag, a `tag:pin` key, a structure identifier or a pattern of one. `rename_device` uses it. Files:
`structure.rs`, `ops.rs` (with A). Tests: rename every device and every level of every example, then no text outside the
exceptions names the old tag; `#` tags pass. Done when: the four defects are fixed or handed to the author of 2.3. No format change.

**PR 2 (M). Segment rows.** `model/structure.rs`, `structure/segments.rs` (new), `identity.rs`, `collab.rs`, `verify.rs`,
`archive.rs` (next free `FORMAT`, 5 today, fixture `format4.oec`). Rows replace `entries` and are synced from the texts as
`sync_device_ids` does; a rename keeps the ID. Template files stay text. Tests: IDs survive rename, save and reload; parse
and write of random identifiers; upgrade; two clients add one identifier. Done when: each level has a permanent ID, which
2.15 can give a sort key. The UI does not change.

**PR 3 (M). Pages and boxes refer to rows.** `model.rs`, `model/structure.rs`, `names.rs` (new), the two forms, `storage.rs`
(with C; no new rule), `engine/object.rs` and `changes.rs` (with A), `archive.rs` (next `FORMAT`), `external.rs`, ratchet
`openecraft/src/conventions/structure_text.txt`. Tests: the exchange form of every example is unchanged; texts equal rows
after every command and its undo, also with whole-field `SetField` ops (formerly `Legacy`); queries after a rename equal a full rebuild; `conformance.rs` on
every store; paste and macro into another project; a snapshot keeps its texts. Done when: both done-when tests pass for
pages and boxes and the bench holds.

**PR 4 (S). Other holders, the operations.** Report blocks, pre-planning segments, `RenameSegment` and `MergeSegment`
(with A), used by `structure::rename`. The device part stays, so the command `rename_structure` is not `TYPED` yet. Next
`FORMAT` unless it merges in one train with PR 3. Tests: op and inverse; the structure part of a rename is one op. Done
when: both tests pass for all structure holders.

### 2.2b: device tags, after 2.3

**PR 1 (M). Name table.** `ObjectName` and `names` from `device_ids`, cables and harnesses; check for irregular tags.
Files: `identity.rs`, `names.rs`, `model.rs`, `collab.rs`, `checks.rs`; next `FORMAT`. References still hold text.
Done when: the tag written from each row equals the old text for examples, import fixtures and random tags.

**PR 2 (M). `ByDevice<T>`** for the four maps, in memory only. Files: `model.rs`, `engine/tables.rs`, `engine/op.rs`
(with A), callers. Tests: order of reports and exports unchanged. Done when: no such map of `Project` is keyed by tag.

**PR 3 (L, split by area when over 2,000 lines). References on pages and in layouts.** `SymbolInst.device`, `Wire.cable`,
`CableDef`, `ConnDef`, `PanelItem`, enclosures, harness and field ends, parked content of options. The text becomes
derived; the 52 assignments become setters. Entering an existing tag still joins that device. A tag edit at a placed
function and a rename of the device keep their two scopes (decision 10). Done when: ID and text agree after every op and
the bench holds.

**PR 4 (M). Side tables and `tag:pin` keys:** loops, safety, review, inspection, solar arrays, fluid groups and links, PLC
stations, marks, terminations, routes, `function.cable`, `device.material_owner`, further designations. Done when: each
entry of the list of 2.2a PR 1 is an ID, a pattern or a named exception.

**State 2026-12-21: done in four parts** (side lists of devices; per-device records; cables of side tables; `tag:pin` keys
and routes). Every entry of `structure::tag_fields::visit` is bound to an ID in memory (`device_ref::DeviceText`,
`CableText`, `RouteText`, checked by `Project::refs_agree` and `side_refs_agree`), is a row itself (names, cables,
harnesses, the tables by device, segments), a pattern (report block groups, work area filters, structure patterns) or a
named exception: free-text property values (`device.material_owner`, `device.driven_by`, `cable.source`,
`cable.target`, further designations, a `function.cable` other than the tag of its cable symbol) and field places (a
device tag or a location). A `tag:pin` is bound by the device of its tag; the pin stays text, because a connection
point ID (2.43) belongs to a symbol, not to a device, and the netlist names ends by designation (with 2.19). Route keys
`a|b` and `hose:a|b` are bound by the devices of both ends, a cable route key by its cable; maps keyed by them
(`layout.laying`, `fluid.links`) are built again when a key changes. All of them are still written as text: PR 5.

**PR 5 (M). Switch the store form.** Next `FORMAT`; record keys change from tag to ID, so also the next `storage::LAYOUT`
(the ID-keyed groups of [plan 3.25](3-25-readable-files.md) PR 5 build on it) (no step in a SQLite conversion: [D-R10](../decisions.md#d-r10)). `TypedOp::Device` is keyed by ID and `rename_structure` becomes
`TYPED` (with A). Tests: both done-when tests, upgrades from every format, a kill during an upgrade. Docs:
`docs/architecture.md`, `docs/plugins.md` in four languages, changelog fragment. Done when: 2.2 is done.

## Order and what waits

- **Now:** 2.2a PR 1 and PR 2. The pushed branches of #85 and #86 do not touch `ops.rs`; PR 1 still tells the author of 2.3 first.
- **After #87** (2.4 C1b, change sets into the query databases): 2.2a PR 3, then PR 4.
- **After the last pull request of 2.3: all of 2.2b.** The area pull requests rewrite the same functions, and text and ID
  stay equal only when every write is an op. 2.2b PR 5 also needs 3.2 (one suite over every store).
- **Inside 2.3:** id-keyed device ops (`RenameDevice { id, before, after }`) over today's `device_ids`. They do not
  need 2.2, 2.3 waits for them, and 2.2b builds on them. Neither item may wait for the other here.
- **Before a persisted operation log** (3.26 journal, 3.15 history): a log with tag texts would break the done-when.
- **Before 2.19**, which needs the device ID on a function: 2.2b PR 3 is its first step. 2.2b is no item "from 2.19 on", so
  the spine rule does not block it; it runs beside 2.4 C2 and C3 only if the author of 2.4 agrees.

## Risks

- **Text and ID drift apart** while both are in memory. Guard: one `refresh`, setters, the ratchet, the test after every
  op; `verify` reports and repairs it.
- **An exchange file written in store form** loses its tags. Guard: exchange is the default; old and new JSON are compared.
- **Undo with whole-field patches** (formerly `Legacy`, now a `SetField` of whole fields or a `Rebase`) in 2.2a: a patch that has `structures` but not `pages` leaves old texts. PR 3 tests it.
- **Conflicts** in `model.rs`, `ops.rs` and `engine/`: both PR 3 merge right after a train.
- **Format numbers** clash with other lanes: take the next free one in the train. Several steps are cheap only while no
  release has format 4 (**assumption**).
- **Sizes** are estimates from reading; nothing was built.

## Open questions for the maintainer

The recommended option is first; the work goes on with it until answered.

1. "No tag stored as text": the persisted forms, with readable text derived in memory (keeps about 1,000 read sites), or
   also no text field in memory (much more work, and 2.19 changes the same readers again)?
2. Older versions: no text copy, so they open the file read-only without structure, or a copy for them, which breaks the
   done-when? Related: the open `BASE_FORMAT` question.
3. Page codes such as `&EFS`: text until 4.6, as they are no part of a device tag, or segments now?
4. 2.2b: a step of its own right after 2.3, or part of 2.19, with tags as text until then?
5. Roadmap: 2.2 stays for 2.2a (M) and 2.2b gets an item of its own (L), or one row with size L? This plan changes no row.
6. Renaming an identifier used on released pages: allowed and listed, as today, or refused as for a single device?
