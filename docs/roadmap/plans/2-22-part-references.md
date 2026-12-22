# Plan 2.22: Part references

Roadmap item [2.22](../phase-2-object-model.md#2-22) (M, needs [2.19](../phase-2-object-model.md#2-19)): part
references, function templates, accessories, assemblies and part variants. Design:
[domain-model.md](../../architecture/domain-model.md#part-references-and-function-templates) ("Part references and
function templates", AG-04). Issue #1077. Cited code is `master` at `f92c881e4`.

Written by lane A.

## Done-when

A device refers to a part with accessories and an assembly, and its function templates fill in the functions, covered
by a test.

## What exists today

- **#1092 (merged)** gives `parts::select_part(prj, db, tag, number)` and the command `select_part` (plugin `devices`).
  It makes a part the device's main part, and `parts::pair_templates` pairs the part's function templates with the
  placed functions. `Pairing` lists `pairs`, `open` templates and `unpaired` functions. The done-when test of #1092
  (`a_selected_part_fills_the_functions_and_brings_its_accessory_and_assembly`) passes on today's storage.
- **The parts of a device are rows without IDs.** `DeviceData::parts: Vec<PartRef>` holds `number`, `count` and
  `total`, under the device's ID (`ByDevice`, 2.2b). `DeviceData::part` is the single part number of older files.
  There is no role: an accessory is recognised from its part data (`Part::accessory`), and it attaches to the first
  main part it fits. About 150 files read or write `DeviceData::parts`.
- **Part data** (`openecraft_parts::Part`):
  - `accessories: Vec<String>` (part numbers), `accessory`, `accessory_mount` and `fits`;
  - `components: Vec<Component>` (assemblies and modules, with a quantity);
  - templates as `FunctionTemplate`.

  There is no `required` flag on an accessory and no `variant_of`.
- **Assemblies** are expanded in the bill of materials already: `parts::assembly_components` (`reports::bom`, test
  `assemblies_list_their_components_in_the_bom`). `ensure_in_project` brings the components, nested ones too. A part
  met before ends a cycle there, but no check reports the cycle.
- **Tag changes of a function** (`update_symbol --tag`, `placement_ops::retag`, issue #1132) already take the
  device's parts and its panel item along when the function is the main function. The scope note on #1077 names
  this case. #1053 derives a panel item's function from its tag (`placements::item_function`); it stores no ID.

## Decisions

The project owner decided these on 2026-12-19:

1. **A new `part_refs` table by ID replaces `DeviceData::parts`**, with a load migration.
2. **Variants now, model only**: `Part::variant_of`, resolved on read. The parts store does not change (that is
   3.10).
3. **`select_part` adds the required accessories itself**, as EPLAN does. A project setting turns this off.
4. **Panel items and BOM rows move to function IDs** as 2.22's first implementation PR.

Further design decisions (lane A, open to change):

5. **The row.** `Project::part_refs: Vec<PartRefRow>`:

   | Field | Type | Meaning |
   | --- | --- | --- |
   | `id` | u64 | Stable: from the project's ID counter, like symbol IDs |
   | `owner` | u64 | The hidden ID of the device (`ByDevice`), so a rename changes nothing here |
   | `part` | text | Part number |
   | `count`, `total` | u32, bool | As `PartRef` today: a total is not multiplied per terminal |
   | `role` | enum | `main`, `accessory`, `member` |
   | `accessory_of` | u64 | The row it accompanies, 0 for none |
   | `sort_key` | text | Manual order (`openecraft_base::sort_key`); empty keeps the order of the list |

   - The quantity stays an integer count. Metered material (cables) is not a part reference.
   - At most one `main` row per owner. An `accessory_of` row must have the same owner. Writes that break either rule
     are refused.
   - Readers ask `Project::parts_of(device)`, which returns the rows in `sort_key` order. There are no copies on
     `DeviceData`.
   - The engine records the table as one field (`SetField`), like the other tables beside pages and devices.
   - The split project files store it as one more file, merged as a list by `id`.
6. **The load migration.** When a file is read, the rows of `DeviceData::parts` and of `DeviceData::part` become
   `part_refs` rows in their order, and those fields are emptied. They stay readable, not written.
   - Role: a part whose data says `accessory` becomes `accessory`, with `accessory_of` set to the first main row it
     fits. A component of an assembly is not a row: the BOM expands it. Every other part becomes `main` (the first
     one) or `accessory`, as `select_part` sorts them today.
   - An older version must never open such a file: it would show the devices without parts, and a save would lose
     them. A project that holds `part_refs` is therefore written in `NEWEST_FORMAT` (`Project::file_format`,
     [versions.md](../../architecture/versions.md#file-formats-and-releases), #1158). Its project folder raises the
     folder layout (`storage::LAYOUT`) too. Older builds refuse both with their message to update OpenECraft. The
     row of the format in versions.md names `part_refs`.
7. **Panel items keep finding their function through the device** (decision 4). A panel item of a whole device
   already holds its device by ID (`PanelItem::device`), and `retag` moves it with the main function. PR 1 first adds
   the test of the scope note, then stores a function ID on the item only where that test shows a gap. Today's
   tests suggest none (`rename_device_updates_the_panel_layout`, `retag` above).
8. **Variants.** `Part::variant_of: String` names the base part. A variant stores only what differs: an empty text, a
   zero number or an empty list inherits from the base. `parts::resolved(prj, db, number)` gives the merged part, and
   every reader of part data goes through it. A chain of variants is resolved in order; a cycle ends at the part met
   before and is reported by a check.
   - **Decided (2026-12-21): all variants of a part are in the part's one file**, not in
     a folder of variant files. Each entry holds a variant ID, a part number and only the fields that differ; a field
     it names is its own, also empty or zero, so a variant can clear a field. In memory a variant is a whole part with
     `variant_of` and `variant` (`openecraft_parts::variant`, `docs/architecture/storage.md`). The rule above stays
     for parts without a variant ID.
   - `replace_part` from a part to its variant, or back, keeps the row's ID and the template pairing where the
     definitions still fit.
9. **Required accessories.** `Part::required_accessories: Vec<String>` is a subset of `accessories`; the old field
   keeps its meaning and format.
   - `select_part` adds the required ones as `accessory` rows of the new main row, unless the project setting
     `parts.add_required_accessories` (default on) is off.
   - The command `add_accessories(tag)` adds those still missing.
   - The check `required_accessory_missing` reports a main row without one of its required accessories.
10. **Function templates.** The function keeps the template it was paired with, `SymbolInst::template` (the index of
    the template in its part; 0 is none, as other ids). `pair_pass` 1 then reads it before designations. A function
    placed from an open template (`place_open_template`) gets it set.

## PRs

1. **Panel and BOM by ID (decision 4).** Test: give the only function of -K1 the tag -K5 with `update_symbol --tag`.
   The panel item, its part and the BOM line follow to -K5, and nothing stays under -K1. A second case: a device with
   two functions whose main function moves. Fix what fails. Store a function ID on `PanelItem` only if derivation
   cannot hold it.
2. **`part_refs` table.**
   - The row, the migration, `parts_of` and the writes through operations.
   - Commands in the plugin `devices`: `add_part_ref`, `set_part_quantity`, `replace_part`, `remove_part_ref` (removes
     its accessories too), `list_part_refs`.
   - `select_part` writes the `main` row.
   - Every reader moves to `parts_of`: BOM, reports, format language sets (`device_parts`), exports and imports
     (EDZ, EPJ, EPR, KiCad), the parts manager and the editor's device dialog.
   - Test: an older file opens with the same BOM. A rename keeps the row IDs. A second `main` is refused.
   - Raise the file format and the folder layout for projects with `part_refs` (decision 6). A test checks that such a
     project is written in `NEWEST_FORMAT`, and that a project without parts keeps its format.
3. **Required accessories.** Decision 9, the project setting, the check and `add_accessories`. The parts editor gets
   a "Required" column.
4. **Assemblies and the bill of parts.** A query `bill_of_parts(scope)` returns `(owner, part, quantity)` rows with
   assemblies and accessories expanded at any depth. `reports::bom` takes its rows from it instead of its own
   expansion. The check `assembly_cycle` reports a part that contains itself.
5. **Variants.** Decision 8: `variant_of`, `parts::resolved`, `replace_part` for a variant change, the check
   `variant_cycle`, and a "Variant of" field in the parts editor.
6. **Templates by function.** Decision 10: `SymbolInst::template`, the queries `open_templates(tag)` and
   `unpaired_functions(tag)`, and the command `place_open_template`. This PR also adds the done-when test, rebuilt on
   the rows: a device with a main part, a required accessory and an assembly, whose templates fill the functions.

Each PR has its texts in the four languages and, where possible, the 16 further ones. Each has a changelog fragment
and, from PR 2 on, an update of `docs/features/parts.md` and its translations. Each command is also documented in
`docs/plugins.md` when the external protocol sees it.

## Left out

- A parts server lookup in `select_part`: the project, the built-in catalog and the bundled catalogs stay the sources.
- Accessory placement (`none`, `beside`, `within`) in the panel layout belongs to 2.26. `accessory_mount` stays as
  it is.
- Quantities in decimals for part references.
- ~~Reading `required` flags and variants from EDZ and the CSV import~~: done in #1355 (EPLAN variants are imported as
  whole parts numbered `<part number>-V<variant>`, not as part variants). Next, now that a variant can clear a field:
  the EPLAN import groups the variants of a part under it (`variant_of` and `variant`), and the export writes them as
  the `<variant>`s of one `<part>`.
- ~~Components (`<assemblyposition>`, `<moduleposition>`) from EDZ and EPLAN parts XML, and accessory positions and
  components in the EPLAN parts XML export~~: done in #1381 (every part, a variant too, a `<part>` of its own). Still
  left out: `<variantx>`, writing accessory lists and the part type (assembly, module) to EPLAN.
