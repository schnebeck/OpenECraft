# Domain model

The kinds of object that electrical, fluid, PLC and planning work is made of, built on the platform of [object-model.md](object-model.md): hidden IDs, names, sort keys and operations. Each section gives the tables, the IDs and names, the relations, the operations that change them, the queries that derive the rest, and the invariants.

**Conventions.** The words table and row are kept for brevity; there is no database. A table is a record kind in the project's files and a row is one record: records grouped by ID into files with one property per line, the objects of a page too ([storage.md](storage.md#storage)). Every row has an `id` ([IDs](ids-and-names.md#ids)) and, where a name is shown, a `name` that is editable and not unique by itself. A column `x_id` points to an ID, a column `x_key` to the project's library key of a library item (a record of the kind `library_keys` in `data/`, [storage.md](storage.md#storage)). `sort_key` is a [manual order](object-model.md#manual-order). Rows that join two objects are rows of the `links` table: `id`, `kind`, `a`, `b`, `props`, `sort_key`. Every change is an operation ([operations.md](operations.md#operations-and-history)); an invariant marked *checked* is reported by the project check, an invariant marked *rejected* stops the operation. Derived values are incremental queries ([queries.md](queries.md)) and are never stored, unless a section says so.

| Section | Gap |
| --- | --- |
| [Functions, placements and representations](#functions-placements-and-representations) | [AG-01](coverage.md#ag-01-representation-types-and-several-placements-of-one-function) |
| [Connection points](#connection-points) | [AG-27](coverage.md#ag-27-connection-point-logic) |
| [Compound devices](#compound-devices) | [AG-03](coverage.md#ag-03-compound-devices-terminal-strips-multi-level-and-distributed-terminals-jumpers-plugs) |
| [Part references and function templates](#part-references-and-function-templates) | [AG-04](coverage.md#ag-04-part-references-function-templates-accessories-assemblies-and-part-variants) |
| [Bundles of connections](#bundles-of-connections) | [AG-11](coverage.md#ag-11-cables-shields-cores-conduits-pipe-and-hose-lines-harness-units) |
| [PLC structure](#plc-structure) | [AG-12](coverage.md#ag-12-plc-and-bus-racks-channels-addresses-networks) |
| [Pre-planning objects](#pre-planning-objects) | [AG-10](coverage.md#ag-10-pre-planning-objects-and-refinement-to-detail) |
| [Regions](#regions) | [AG-19](coverage.md#ag-19-regions-that-assign-structure-and-names-by-geometry) |
| [Page kinds](#page-kinds) | [AG-20](coverage.md#ag-20-page-kinds-and-page-level-analysis) |

## Functions, placements and representations

Resolves [AG-01](coverage.md#ag-01-representation-types-and-several-placements-of-one-function).

A **function** is a logical row of a device. A **placement** is a row that draws or locates it in one representation. The function keeps the data; placements keep only where and how it appears, so a function placed in a multi-line page, a single-line page, a panel layout and a 3D space is still one function with one set of properties ([representation types in EPLAN](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/structure.md#4-representation-types), [E-07-012](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/07-cross-references.md), [E-07-013](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/07-cross-references.md)).

```text
device 1 ── n function 1 ── n placement n ── 1 representation type
                                  └── 1 container (page, layout space, planning page)
```

**`functions`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id`, `name` | ID, text | `name` is empty; the tag of a function is its device's name plus the function's own designation |
| `device_id` | ID | The device it belongs to ([object-model.md](object-model.md#object-model)) |
| `definition_key` | library key | Function definition; a placed function may differ from its symbol's default ([object-model.md](object-model.md#object-model)) |
| `is_main` | bool | The main function of the device; at most one per device |
| `level` | int, 0 if none | Level of a multi-level terminal ([Compound devices](#compound-devices)) |
| `template_id` | ID, null | The function template slot it fills ([Part references and function templates](#part-references-and-function-templates)) |
| `sort_key` | text | Order among the functions of the device |

Step 1 of [plan 2.19](../roadmap/plans/2-19-placements.md) has no function row yet: a symbol of a main function that is not the main one of its device carries the flag `auxiliary` (`SymbolInst::auxiliary`), which `set_main_function` sets and clears. A device without the flag keeps its main function as before.

**`representation_types`** is a library kind ([library items](ids-and-names.md#ids), default item number `representation.<n>`): built-in types plus types of a company, a standard or a plugin.

| Field | Type | Meaning |
| --- | --- | --- |
| `key`, `name` | text | `multi_line`, `single_line`, `pair_cross_reference`, `overview`, `graphics`, `panel_2d`, `layout_3d`, `pid`, `fluid`, `topology`, `functional`, `preplanning`; names are translated |
| `surface` | enum | The kind of container the type draws on: `page`, `layout_space`, `planning_page` |
| `analysed` | bool | Placements of this type take part in the net and connection queries |
| `main_allowed` | bool | A function placed in this type may be the main function. False for overview and pair types, which repeat a function placed elsewhere |
| `counts_for_cross_reference` | bool | Placements of this type appear in cross references |
| `repeatable` | bool | A function may have several placements of this type (distributed terminals, overview symbols); otherwise at most one |
| `has_function` | bool | False for graphics, which place drawing items without a function |

A project setting `active_representation_types` lists the types that are enabled; an inactive type is hidden from the editor's commands, and its existing placements are reported by a check.

**`placements`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id` | ID | Identity of this appearance; cross references and selections point to it |
| `function_id` | ID | The function |
| `type_key` | library key | Representation type |
| `container_id` | ID | The page, layout space or planning page it sits on |
| `x`, `y`, `rotation`, `mirror` | number, number, deg, bool | Position in the container; a 3D placement carries a transform instead (depends on [AG-08](coverage.md#ag-08-3d-layout-space-assemblies-mates-mounting-logic-drilling-and-nc-data-adr)) |
| `symbol_key` | library key | The drawing; chosen from the symbol's variants for the type |
| `piece` | int | Position among the pieces of a distributed function, 0 for the first |
| `sort_key` | text | Order among the placements of one type, used for "first reference" |

**Names and IDs.** A placement has no name; it is shown by its function's tag and its position. Its ID is stable when the symbol is swapped or the placement is moved to another page. Deleting a function deletes its placements; deleting the last placement does not delete the function when it is kept as an unplaced function ([Part references and function templates](#part-references-and-function-templates)).

**Operations**

| Operation | Effect | Rejected when |
| --- | --- | --- |
| `place_function(function, type, container, position, symbol)` | Adds a placement | Type inactive; type not allowed on the container's page kind ([Page kinds](#page-kinds)); function already placed in a non-repeatable type |
| `move_placement(placement, container, position)` | Moves it, possibly to another container | Same checks as `place_function` |
| `replace_symbol(placement, symbol)` | Changes the drawing only; the function definition stays unless it does not fit the new symbol, then it is cleared | The symbol has a different number of connection points than the function's connection points ([Connection points](#connection-points)) |
| `remove_placement(placement)` | Deletes it | It carries the main role and the function is placed nowhere else; the device keeps the role until it is moved |
| `set_main_function(device, function)` | Moves the role in one operation | The function has no placement of a type with `main_allowed` |
| `set_function_definition(function, definition)` | Changes the logic; the drawing stays | The definition does not fit the symbol ([object-model.md](object-model.md#object-model)) |

Until functions have connection points of their own, `replace_symbol` compares the number of connection points of the new symbol with that of the symbol drawn now.

**Queries**

- `placements_of(function)`, `functions_on(container)`, `placements_of_type(function, type)`.
- **Cross references.** For a function, its placements of types with `counts_for_cross_reference`, ordered by `sort_key`. "First reference per type" is the first row of each type; a pair reference ([E-07-015](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/07-cross-references.md)) is a placement of the pair type that shows the placements of the other type. They are queries, so moving a placement updates every display.
- **Analysis.** Net, connection and device queries read only placements whose type is `analysed` on pages that are analysed ([Page kinds](#page-kinds)).
- **Content per type.** A symbol or macro that holds a drawing for several types is a library item with one drawing per type key; `place_function` picks the drawing of the type. Parameterised macros follow [ADR 0017](../adr/0017-macros-as-component-classes.md) (proposed): a macro is a component class with parameters, and a symbol declares the parameters it reads and shows each element by a condition on them.

**Invariants**

- *Rejected:* at most one placement per (function, type) unless the type is `repeatable`.
- *Rejected:* a placement's container kind equals the type's `surface`.
- *Checked:* every device has exactly one main function and it has a placement of a type with `main_allowed` ([E-04-036](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md)).
- *Checked:* a function with no placement and no template slot (an orphan).

## Connection points

Resolves [AG-27](coverage.md#ag-27-connection-point-logic).

A function has **connection points**. A point is a row with a permanent ID, so that connections, jumpers and designations refer to it and keep working when the symbol is replaced or the function is moved.

**`connection_points`**: `id`, `function_id`, `index` (int, position in the definition), `sort_key`. The rows are created with the function from its definition and follow the definition's count ([points level](ids-and-names.md#ids)). Placements show the points of their function; a placement has no points of its own, so two placements of one function share them.

**Attributes** are property definitions of the kind `connection-point` ([properties.md](properties.md#property-definitions)). The function definition holds a default for each point index; a placed point can carry an override, using the existing override levels, so a definition change reaches every point without an override.

| Attribute | Type | Meaning |
| --- | --- | --- |
| `designation` | text | Short designation of the point, such as `13`, `A1`, `PE` |
| `description` | text, translated | Long text |
| `type` | enum | `electrical`, `fluid`, `internal`, `direct`. Derived from the symbol and the definition, not set by the user ([E-17-023](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/17-fluid-process.md)); not overridable |
| `signal_type` | standards list | Kind of signal ([standards.md](standards.md#standards)) |
| `potential_type` | standards list | Kind of potential; a level of a multi-level terminal has its own |
| `direction` | enum | `in`, `out`, `both`, `none` |
| `termination` | standards list | How a conductor ends here (screw, spring, plug and so on) |
| `max_targets` | int, null | How many connections the point accepts; null for any |
| `jumper_kinds` | list of text | Jumper kinds the point accepts ([Compound devices](#compound-devices)) |
| `potential_transfer` | point | The point of the same function the potential continues to (EPLAN's "Transfer potential to", 1 to 2 on a pole); empty: it ends here. Replaces the pairs (`through`) and the switch (`pass_potential`) of the function definition |
| `fluid_port_type` | standards list | Kind of port, for `type = fluid` |

**Operations:** `set_property(point, attribute, value)` and `reset_property(point, attribute)` (drops the override), like any property edit.

**Queries.** The connection queries read `max_targets`, `direction` and `jumper_kinds` to produce issues; the net query reads `potential_transfer` and `potential_type`.

**Invariants.** *Rejected:* a function's number of points equals its definition's, except for a definition that takes any number. *On a standard switch:* points are matched by `designation`; a point the new symbol lacks stays with the old symbol and is reported ([ids-and-names.md](ids-and-names.md#ids)).

**As built (roadmap 2.43).** A point's ID is composite: the hidden ID of its function's symbol and a point number unique within that function (`SymbolInst::point_ids`, empty for 1, 2, 3 … in pin order; `point_max`, the highest number given out, so a dropped number is never given again). Old files load and save unchanged, and two clients that open the same old file agree on every ID without a merge. Overrides are kept per point number (`point_values`); defaults come from the symbol, not yet from the function definition. Matching: a library symbol that gains or loses pins (at open, paste and at the commit of a symbol edit) keeps each point on the pin of its designation where both are unique, the others by place; a symbol replaced by another keeps its points by place, as its wire ends and designations follow by place, and reports the points it drops. Library changes drop points without a report.

## Connections and definition points

Resolves [AG-02](../roadmap/decisions.md#d-ag02): as in EPLAN, a connection is generated from the drawing, and the data a user enters on it is stored on a definition point placed on the line ([E-06-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md), [E-06-021](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)).

**There is no `connections` table.** The connection query (nets as incremental queries, [queries.md](queries.md#computation-and-extensibility)) yields connections from lines and connection points. Nothing stores a connection row, so a redraw cannot leave stale rows.

**`definition_point`** is an object kind with a permanent ID ([ids-and-names.md](ids-and-names.md#ids)).

| Field | Meaning |
| --- | --- |
| `id` | Object ID |
| `line_id`, `t` | The line it sits on and its position along it (0 to 1). Null `line_id` for an unplaced connection |
| `from_point`, `to_point` | Only with a null line: the two connection point IDs of an unplaced (pre-planned) connection ([E-06-098](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)) |
| `targets` | `this` (the connection under it, the default) or `bundle` (every connection of the line, for single-line display and bundles) |
| property values | `number`, `colour`, `cross_section`, `cable`, `core`, `description`, manual designation and so on, as properties with the usual override levels ([properties.md](properties.md#property-definitions)); an empty value means "not set here" |

**Derived key.** A generated connection has no ID of its own. Its key is the pair of connection point IDs it joins, ordered by the source and target rule ([E-06-005](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)). Reports, routing, numbering and cable cores refer to a connection by this key (`connection_key`), and `core.connection_id` of [Bundles of connections](#bundles-of-connections) holds it. The key changes only when an endpoint point is replaced, and a standard switch keeps point IDs ([ids-and-names.md](ids-and-names.md#ids)). A net with more than two points gives one connection per source and target pair.

**Which values a connection has.** From strongest to weakest: the definition point on its line, the cable definition line it crosses, the potential, the project setting ([E-06-021](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)). Edits in a navigator or a report write to the definition points of that connection; if there is none, one is placed at a unique place ([E-06-015](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)).

**Split and merge.** When a device or interruption splits a line, the definition point stays with the end whose line carries it; the other end is a new connection with no special properties ([E-06-028](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md)). When a removal joins two lines, both points apply; for a property both set, the point nearer the source end wins and the check `conflicting_definition_points` reports it. A point left with no line (line deleted) is reported by the check `orphan_definition_point`, not silently deleted. Macros store definition points, not connections; on insertion connections are generated again with their values.

**Operations:** `place_definition_point(line, t, values)`, `move_definition_point`, `set_property`, `delete`; numbering runs place points and write `number` on them ([operations.md](operations.md)).

**Queries.** `connections()`, `connection_key(from, to)`, `values_of(connection)` (with the source of each value), `definition_points_of(connection)`.

**Invariants.** *Rejected:* `t` outside 0 to 1; a point on a line that does not exist. *Checked:* a point beside no line, two points setting the same property on one connection, a bundle point with no connection below it.

## Compound devices

Resolves [AG-03](coverage.md#ag-03-compound-devices-terminal-strips-multi-level-and-distributed-terminals-jumpers-plugs).

A **strip** and a **plug** are devices; a **terminal** is a function of its strip device and a **pin** a function of its plug device, as in EPLAN ([E-08-030](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/08-terminals-plugs.md)). A strip exists without terminals ([E-08-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/08-terminals-plugs.md)). A terminal block (EPLAN's terminal device, E-08-035) is a group of level functions, not a device row of its own (plan 2.21, decision A).

**`devices`** gets a `class`: `strip`, `plug`, `cable` ([Bundles of connections](#bundles-of-connections)), `plc_card` ([PLC structure](#plc-structure)) and so on; the class decides which of the columns below apply.

| Kind (class) | Extra columns | Children |
| --- | --- | --- |
| `strip` | `definition` properties: orientation, label rules, forms | Terminals: functions of the strip device, by `sort_key` |
| `plug` | `mate_id` (null, the counterpart plug) | Pins: functions of the plug device, by `sort_key` |

A terminal function has `level` (1 to n), `block` (the function its block stands on; null: it starts a block or stands alone), `role` (`main`, `accessory`) and `area_start` (bool).

**Names.** A strip's name is its tag (`-X1`). A terminal is named by the tag of its strip plus its designation (`-X1:3`). Renaming a strip renames its terminals' tags in one operation. A pin's name is the plug's tag plus the pin designation.

**Multi-level terminals.** A block of terminal functions of the strip, one per level, joined by `block`. Each has its own connection points with their own `potential_type`. A level is part of the block, not a separate device.

**Distributed terminals.** One function with several placements in a `repeatable` type and a `piece` index per placement ([Functions, placements and representations](#functions-placements-and-representations)), for example one piece per page. The pieces share the function's connection points; a check compares the pieces' points with the definition ([E-18-024](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md) allows several placements of one function).

**Accessory terminals.** A terminal function with `role = accessory` and a link `accessory_of` to the terminal it belongs to (end covers, partitions, bridges built in). It is ordered with the strip's terminals by `sort_key`.

**Jumpers.** A row of `links` with `kind = jumper`.

| `props` field | Type | Meaning |
| --- | --- | --- |
| `jumper_kind` | text | `plug_in`, `saddle`, `wire`, `busbar` (`JumperKind`; plan 2.21, decision 3) |
| `part_ref_id` | ID, null | The jumper part ([Part references and function templates](#part-references-and-function-templates)) |

`a` and `b` are connection point IDs. A jumper over several terminals is a chain of two-point jumpers, so the pieces can be removed one by one; the chain is a query. Both points must accept the kind (`jumper_kinds`, [Connection points](#connection-points)) and lie in one strip.

**Independent areas.** A derived grouping: a strip's terminals in `sort_key` order, cut before each terminal with `area_start = true` ([E-08-031](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/08-terminals-plugs.md)); the terminals before the first start form the first area. Areas have no ID of their own; a query returns `(strip, area index)`.

**Operations**

| Operation | Effect |
| --- | --- |
| `create_strip(name)`, `delete_strip(strip)` | Deleting a strip deletes its terminal functions |
| `add_to_strip(terminal, strip, before)` | Makes the terminal a function of the strip with a `sort_key` between the neighbours |
| `move_in_strip(terminal, before)` | Changes only `sort_key` ([manual order](object-model.md#manual-order)) |
| `set_area_start(terminal, bool)` | Cuts or joins areas |
| `add_level(terminal)`, `remove_level(terminal, level)` | Adds or removes the function of a level |
| `add_jumper(a, b, kind)`, `remove_jumper(jumper)` | Adds or removes the link |
| `delete(terminal)` | Deletes its jumper links in the same step; in a chain `a-b`, `b-c`, deleting `b` leaves `a-c` |
| `couple_plugs(plug, mate)`, `uncouple_plugs(plug)` | Sets or clears `mate_id` on both |
| `sort_strip(strip, rule)` | Applies a sort rule once, as new sort keys; an automatic order stays a rule |

**Invariants**

- *Checked:* the levels of a block are numbered 1 to n with no gap; a member stands in the strip next to its block. The levels need not share a designation ([E-08-043](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/08-terminals-plugs.md)).
- *Checked:* a jumper joins points of one strip; a chain has no cycle.
- *Checked:* the pieces of a distributed terminal number 0 to n without gap.
- *Rejected:* `mate_id` pairs two plugs of different classes of mating (the counterpart must be a plug).
- Strip-level output switches and forms are properties of the strip and library forms; the reports that print a strip read the derived areas and jumper chains ([queries.md](queries.md)).

## Part references and function templates

Resolves [AG-04](coverage.md#ag-04-part-references-function-templates-accessories-assemblies-and-part-variants).

A **part reference** says which part a device (or terminal, cable, plug) is made of. A **function template** is a slot in a part that says which functions the part brings, so that device selection can assign them to the device's functions ([E-04-102](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md): part selection and device selection differ).

**`part_refs`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id` | ID | Stable; reports and orders point to it |
| `owner_id` | ID | The device the part is used for |
| `part_key` | library key | The part item |
| `quantity` | decimal | Number or length (the unit comes from the part) |
| `role` | enum | `main` (the part the device's data comes from), `accessory`, `member` (of an assembly) |
| `accessory_of` | ID, null | The `part_refs` row it accompanies |
| `sort_key` | text | Order in lists |

A device has any number of part references and at most one with `role = main`. Replacing the main part is one operation that keeps the ID. A reference has no name; a part's name is its part number.

**The part item** (a library item, one JSON file, [storage.md](storage.md#storage)). Besides technical, commercial and mounting data it has these sections, described here so that storage.md can list them:

| Section | Content |
| --- | --- |
| `templates` | Function templates, ordered by `sort_key` |
| `accessories` | Rows of `part_key`, `quantity`, `required` (bool), `placement` (`none`, `beside`, `within`) |
| `assembly` | Rows of `part_key`, `quantity`, and for a module the `position` it fills ([E-13-026](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/13-parts.md)) |
| `variants` | in the part file of the base: a variant ID, a part key and the fields that differ; in memory a whole part with `variant_of` and `variant` |
| `patterns` | Connection point patterns and mounting data ([AG-08](coverage.md#ag-08-3d-layout-space-assemblies-mates-mounting-logic-drilling-and-nc-data-adr)) |

**Function templates.** Each has `definition_key` (exact), an optional `designation`, an optional `level`, `is_main` and a `sort_key`.

**Matching on device selection.** `select_part(device, part)` pairs the part's templates with the device's functions, in order of `sort_key`:

1. For each template, take the first function of the device that is not yet paired, whose definition equals the template's, or is the general definition of the same group ([general and exact definitions](ids-and-names.md#ids)), and whose connection point designations fit the template's when it names any.
2. Set `functions.template_id` on the function. A template that finds no function is not turned into a function; it stays **open**.
3. A function that finds no template stays unpaired and is reported.

**Open templates** are listed as spare items: the query `open_templates(device)` returns them. Placing one creates the function, with its `template_id`, in one operation, so the device is not complete by the part alone and the main function can be placed later.

**Operations**

| Operation | Effect | Rejected when |
| --- | --- | --- |
| `add_part_ref(owner, part, quantity, role)` | Adds a row | A second `main` |
| `set_quantity(part_ref, quantity)` | Edits the quantity | |
| `replace_part(part_ref, part)` | Keeps the ID; for a variant change, keeps the template pairing where definitions still fit | |
| `remove_part_ref(part_ref)` | Deletes it and its accessories | |
| `select_part(device, part)` | Sets the main part, pairs templates, optionally adds required accessories | |
| `add_accessories(device)` | Adds the rows of the part's `accessories` with `required = true` | |
| `place_open_template(device, template, container, position)` | Creates function and placement | Template already filled |

**Queries.** `bill_of_parts(scope)` expands assemblies and accessories recursively into rows `(part, quantity)` per owner and totals them ([queries.md](queries.md)); `open_templates(device)`; `unpaired_functions(device)`.

**Invariants.** *Checked:* a required accessory is missing; a part's templates have a main template when the device has a main function; an assembly refers to itself (cycle). *Rejected:* `accessory_of` points to a row of another owner.

## Bundles of connections

Resolves [AG-11](coverage.md#ag-11-cables-shields-cores-conduits-pipe-and-hose-lines-harness-units).

A **line** is a device of class `line` that bundles connections of one medium. One kind serves cables, conduits, pipe lines, hose lines and phase busbars ([E-09-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/09-cables.md), [E-17-034](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/17-fluid-process.md)).

**`lines`** (a device row with `class = line`): `media` (`cable`, `conduit`, `pipe`, `hose`, `busbar`; a plugin may add a kind), `part_refs` as for any device. Its name is its tag (`-W3`), unique by the same rule as device names.

**`cores`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id` | ID | Stable; data entered on the core stays with it |
| `line_id` | ID | The line |
| `name` | text | The core's designation (`1`, `BN`, `GNYE`), unique within the line (checked) |
| `sort_key` | text | Order in the line |
| `connection_id` | ID, null | The connection the core carries; null for a spare core or a predefined line |
| `spare` | bool | Reserved, not used |
| `properties` | | Colour, cross-section, length and other data as properties ([properties.md](properties.md#property-definitions)) |

For the other media, a core is a **channel** of the line (a pipe has one, a multi-hose line several); the same table serves.

**`shields`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id`, `name` | ID, text | A shield may be named |
| `line_id` | ID | Its line |
| `extent` | enum | `all` (covers every core), `group` (covers the cores in links), `external` (is not part of the line's own build) |

A shield with `extent = group` covers the cores joined to it by links of `kind = shields`. An external shield is attached with a link of `kind = shields` from the shield to the line and has no cores of its own. A shield has connection points ([Connection points](#connection-points)) so that it can be connected like a core, for example to earth.

**Source and target** of a core are derived: the endpoints of its connection, queried, never stored. A line's source and target are those of its cores.

**Predefined and unplaced lines.** A line with no cores connected, or whose cores have `connection_id = null`, is predefined: it exists with its part and tag and waits for connections.

**Operations**

| Operation | Effect |
| --- | --- |
| `create_line(media, name, part)` | Creates the line and, from the part's core count, its cores |
| `add_core(line, name)`, `remove_core(core)` | Edits cores; removing a connected core is rejected |
| `assign_core(core, connection)` | Sets `connection_id`; rejected if the connection is already on another core |
| `release_core(core)` | Clears it |
| `set_core_spare(core, bool)` | Marks spare |
| `generate_lines(connections, rule)` | Makes lines from connections that have no line, named by a numbering rule ([AG-13](coverage.md#ag-13-numbering-and-allocation)), cores by connection; one transaction, with a dry run ([Agents and automation](automation.md#agents-and-automation)) |
| `select_line(line, part)` | Picks the part from a preselection list; keeps the cores that still fit |
| `add_shield(line, extent)`, `cover_cores(shield, cores)` | Edits shields |

**Queries.** `line_of(connection)`, `unused_cores(line)`, `core_count_mismatch(line)` (cores against the part's), lengths from routing ([AG-09](coverage.md#ag-09-routing-networks-and-routes-as-derived-data)).

**Invariants.** *Rejected:* a core is on one connection and a connection on at most one core. *Checked:* core names unique within the line; a core's connection ends at points of devices (not of the line itself); the number of cores equals the part's.

**Connection key.** `connection_id` holds the derived connection key ([Connections and definition points](#connections-and-definition-points)). Fabrication data per wire are properties of the core and queries (AG-08, AG-22); the scope of harness units depends on [AG-26](coverage.md#ag-26-scope-of-harness-and-cable-design-adr).

## PLC structure

Resolves [AG-12](coverage.md#ag-12-plc-and-bus-racks-channels-addresses-networks).

A PLC is an ordered structure of racks, cards, channels and points, plus bus ports and networks ([E-10-004](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md), [E-10-029](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md)).

| Table | Columns | Notes |
| --- | --- | --- |
| `racks` (device, `class = plc_rack`) | `name` | Optional; cards may stand alone |
| `cards` (device, `class = plc_card`) | `rack_id` (null), `slot` (`sort_key`), `part_refs` | CPU, I/O card, power supply, communication module: all are cards |
| `channels` | `id`, `card_id`, `sort_key`, `io` (`in`, `out`, `both`), `data_type` (`bit`, `byte`, `word`, ...), `width` (bits), `symbolic_address` (text), `properties` | Ordered by `sort_key` |
| `points` | `id`, `channel_id`, `sort_key`, `designation` | A connection point of a channel |
| `ports` | `id`, `device_id`, `bus_key` (library `bus-systems`), `role`, `sort_key` | A bus port of any device (converter, drive, valve terminal), not only cards |
| `networks` | `id`, `name`, `bus_key`, `properties` | A physical network |

**Names.** A card's name is its device tag. A channel's name is its address text (derived, below), or its `symbolic_address` when set; the ID stays. A port's name is its designation; a network's name is editable.

**Functions on channels.** A point is assigned a function by a link `kind = assigned` (point to the function whose connection point is wired). **Multi-function points** have several such links; a point may carry more than one only when its channel template allows it (`multi_use` in the part's template).

**Addresses.** An address is an **allocated value**, not typed text.

- `address_areas`: `id`, `card_id`, `space` (library key: input, output, memory), `start` (int), `size` (bits).
- The address of a channel is derived: card `start` plus the offsets of the channels before it. A format scheme (library item `scheme.address`, [AG-13](coverage.md#ag-13-numbering-and-allocation)) turns it into text (`I0.0`, `%IW4`); the text is never stored.
- `symbolic_address` is stored and edited as a property of the channel.
- **Consolidation:** an address scheme may state that the areas of consecutive cards follow each other. `allocate_addresses(rack, scheme)` computes the start values as a dry run and applies them as one transaction; it never changes values set by hand with `lock`.

**Networks.** A port joins a network with a link `kind = on_network` whose `props` hold the node address. A physical connection between ports is a link `kind = physical` that may name a `line_id` ([Bundles of connections](#bundles-of-connections)).

**Operations**

| Operation | Effect |
| --- | --- |
| `create_card(part, rack, before)`, `move_card(card, rack, before)` | Cards and slots |
| `set_channel(channel, io, data_type, width)` | Channel data; rejected if it breaks the card's template |
| `assign_point(point, function)`, `release_point(point)` | Links |
| `set_address_area(card, space, start, size)`, `allocate_addresses(rack, scheme)` | Address allocation |
| `create_network(name, bus)`, `join_network(port, network, address)`, `leave_network(port)` | Networks |
| `connect_ports(a, b, line)` | Physical link |

**Queries.** `io_list(scope)` (channel, address, symbolic address, assigned function), `address_conflicts(rack)`, `ports_of(network)`.

**Invariants.** *Checked:* every device with I/O channels is a card; a card with ports and no channels is a bus device; two channels of one address space do not overlap; two points do not hold one function unless `multi_use`; a network's ports share its `bus_key`.

**Depends on.** The exchange of assignment lists with an external list depends on [AG-22](coverage.md#ag-22-exchange-foreign-ids-import-mapping-external-editing-export-profiles) and matches rows by the channel ID kept in the exchange file. A schematic generated from a PLC configuration depends on [AG-06](coverage.md#ag-06-rule-based-configuration-component-classes-instances-generation-adr) for its provenance rule.

## Pre-planning objects

Resolves [AG-10](coverage.md#ag-10-pre-planning-objects-and-refinement-to-detail).

Pre-planning describes a system before devices exist and then turns it into detail. A **planning object** is a device-like row with a level of detail, so everything that works for devices (names, IDs, properties, placement, part references) works for it ([E-18-004](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md), [E-18-011](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md)).

**`planning_objects`** (a device row with `class = planning`)

| Column | Type | Meaning |
| --- | --- | --- |
| `id`, `name` | ID, text | The name is the planning tag |
| `parent_id` | ID, null | Containment: segments contain functions and loops |
| `kind` | enum | `segment`, `function`, `loop`, `container`, `connection_plan` |
| `segment_key` | library key, null | The segment definition it was made from |
| `level` | int | Level of detail, 0 for the roughest |
| `sort_key` | text | Order among siblings |

Properties at the planning level (description, power, drive type and so on) are ordinary properties. A planning object is placed on a planning page in a type with `surface = planning_page` ([Functions, placements and representations](#functions-placements-and-representations)); a connection plan object has two ends in `links` of `kind = plans`, joining planning objects.

**Segment definitions** are a library kind (`segment-definitions`, default item number `segment.<n>`): `kind`, default properties, a `children` list (each a segment definition key with a count and a `sort_key`, so templates nest), and a flag `user_defined`. A company or a plugin adds definitions.

**Refinement link.** A transfer to detail makes devices, functions and connections from planning objects. Each made object is recorded: a row of `links` with `kind = refines`, `a` the planning object, `b` the made object, `props` `{transfer, macro_key, hash}` (`hash` is a hash of the planning data the object was made from).

**Operations**

| Operation | Effect |
| --- | --- |
| `create_planning_object(kind, parent, segment, level)` | From a definition, creating its nested children |
| `set_level(object, level)` | Detail level |
| `transfer_to_detail(objects, macro)` | One transaction: inserts the macro, writes `refines` links |
| `apply_refinement_update(object, changes)` | Applies a proposed update |

**Update after changes.** The query `refinement_diff(object)` compares the planning object (and its children) with the objects its `refines` links point to, by `hash`, and returns proposed operations: create (a new child), set property (a changed value), delete (a removed child). It never writes; the proposal is the dry run of a batch that the user or an agent applies or discards ([Agents and automation](automation.md#agents-and-automation)). Values the user changed in the detail objects are kept: where the detail value differs from the value at transfer, the proposal marks a conflict instead of overwriting.

**Invariants.** *Checked:* a planning object's level is within the project's `max_planning_level` (setting; [AG-16](coverage.md#ag-16-checks-findings-acceptance-state-schemes-scoped-runs)); a `refines` link points to an existing object (a deleted detail object is reported, not recreated); a function planning object has at most one set of detail objects per transfer. *Rejected:* a parent that is not a `segment` or `container`.

**Connections.** A planning link that becomes a connection becomes a line with its definition point ([Connections and definition points](#connections-and-definition-points)); an unplaced planned connection is a definition point with a null line.

## Regions

Resolves [AG-19](coverage.md#ag-19-regions-that-assign-structure-and-names-by-geometry).

A **region** is an object with a polygon that gives the objects inside it a structure identifier or a tag prefix: structure box, device box, macro box or mounting panel ([E-03-019](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/03-structure.md), [E-04-028](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md)). This section defines only the object. Which objects lie inside a region is the containment query, and how its values reach those objects is the inheritance source; both are in [queries.md](queries.md#regions) and [properties.md](properties.md#property-definitions).

**`regions`**

| Column | Type | Meaning |
| --- | --- | --- |
| `id`, `name` | ID, text | The name is shown; it need not be unique |
| `kind` | library key | A region type (`structure_box`, `device_box`, `macro_box`, `mounting_panel`, or a company type) |
| `container_id` | ID | The page or layout space it lies on |
| `polygon` | list of points | At least 3 points, in container coordinates, not self-intersecting |
| `scale` | number | Box scale, 1 by default |
| `assigns` | map | Structure identifier kind to value; empty for none |
| `tag_prefix` | text, null | A prefix for the tags of the objects inside |
| `adopt` | enum | `none`, `prefix` (tags get the prefix), `adopt` (tags take the region's tag) |
| `sort_key` | text | Order among regions of one container |

A region is a **placed object** with a position in its container, not a device: it has no function, part or main role. Regions may nest; nesting is the geometry of the polygons, not a stored parent.

**Operations**

| Operation | Effect | Rejected when |
| --- | --- | --- |
| `create_region(kind, container, polygon)` | Makes a region | The polygon is invalid |
| `set_region_polygon(region, polygon)` | Edits the shape | Invalid polygon |
| `set_region_assigns(region, assigns, tag_prefix, adopt)` | Edits what it gives | |
| `delete_region(region)` | Deletes it; inherited values of the objects inside change | |

Moving an object into or out of a region needs no operation on the region: the object's position changes, and the derived values follow. A value the user sets on an object is a stored override and wins over the inherited one.

**Invariants.** *Rejected:* an invalid polygon. *Checked:* two regions of one kind whose polygons overlap without nesting; a `device_box` with `adopt = adopt` that contains more than one main function of different devices.

## Page kinds

Resolves [AG-20](coverage.md#ag-20-page-kinds-and-page-level-analysis).

Every page has one **page kind**, a library item that decides how the page is analysed. The kind is a registry entry, not code, so a standard or a plugin can add kinds ([E-02-011](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/02-pages.md)).

**`page-types`** is a library kind (default item number `pagetype.<n>`)

| Field | Type | Meaning |
| --- | --- | --- |
| `key`, `name` | text | `multi_line`, `single_line`, `panel`, `overview`, `preplanning`, `graphic`, `report`, and so on; names are translated |
| `analysed` | bool | The page's placements enter the net, connection and device queries |
| `autoconnect` | bool | Connections are made from the geometry (needs `analysed`) |
| `report` | bool | The page is generated from a report ([queries.md](queries.md)) |
| `graphic` | bool | The page holds drawing items without function; no function placements |
| `planning` | bool | A planning page; takes planning objects |
| `topology` | bool | A topology page |
| `origin` | enum | `interactive` (drawn by people), `automatic` (generated; regenerated by comparison, keeping its ID) |
| `document_kind` | text | The kind of document (schematic, parts list, sequence sheet and so on), for the page tree |
| `allowed_types` | list of text | Representation type keys that may be placed ([Functions, placements and representations](#functions-placements-and-representations)) |
| `default_form_key`, `default_frame_key` | library keys | The form of a generated page and the plot frame of a new page |

The page row gets `type_key`. How the page tree groups pages by `document_kind` is a project setting (a scheme), not a stored tree.

**Queries.** Every net, connection and device query takes its pages from `pages_where(type.analysed)`, so a page without analysis never enters them and costs nothing in them; the flags are read once per kind and cached.

**Operations**

| Operation | Effect | Rejected when |
| --- | --- | --- |
| `create_page(type, structure, name)` | Creates a page | |
| `set_page_type(page, type)` | Changes the kind | A placement on the page has a representation type the new kind does not allow, or a graphic kind receives function placements; the operation lists them |

A page of `origin = automatic` is regenerated by comparison with its stored state: the generator computes the page, and only what differs becomes operations, so the page and the objects on it keep their IDs ([queries.md](queries.md#report-blocks)). Hand edits of generated content are rejected; additions by hand (notes, mark-ups, extra graphics) live on the page's edit layer, which regeneration never touches. The generator's provenance ([AG-06](coverage.md#ag-06-rule-based-configuration-component-classes-instances-generation-adr)) names the report.

**Invariants.** *Rejected:* `autoconnect` without `analysed`; a placement whose type is not in the page kind's `allowed_types`. *Checked:* a page whose kind is missing from the library (it falls back to a graphic kind, so nothing is analysed by accident).
