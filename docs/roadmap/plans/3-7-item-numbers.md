# Plan 3.7: Structured item numbers

Roadmap item [3.7](../phase-3-project-file.md#3-7) (structured item numbers: numbering schemes per kind, the
default symbol scheme, default schemes for the other kinds, the Insert center tree by segments). Design:
[ids-and-names.md](../../architecture/ids-and-names.md) ("Structured item numbers").

## Done-when

Each shipped item gets its number from its scheme, and the Insert center tree is built from the number segments,
tested.

## Slice 1 (this pull request): numbers derived, nothing stored

1. **`openecraft-base::item_number`:** `ItemNumber` (segments joined by dots; `parse` refuses empty segments,
   `parse_with_rest` keeps the rest as one segment for part numbers with dots); compared segment by segment,
   numerically where both segments are digits, digits before text, text in natural order like the macro library;
   `prefix`, `parent`, `starts_with`, `next_child`.
2. **`openecraft-model::item_schemes`:** `NumberingScheme` (segments with names and steps, whether the last segment
   holds the rest, whether numbers may be longer, the levels of the tree, titles of the nodes by prefix), the shipped
   schemes of every kind, and `tree`: nodes down to the scheme's depth, levels with titles leave out the nodes without
   one, a node of a single node merges with it, items in number order, large or closed nodes start closed.
3. **Function definitions** get an explicit number column (trade, area, category, group, points, definition,
   `fn.no` = `1.10.20.10.2.0`); areas group the categories of `FnCategory` (`1.10` coils and contacts, `1.40`
   motors and drives).
4. **Symbols** get frozen numbers in `item_schemes/symbols.tsv` (the number of the definition they are filed under:
   their default one, or the one of the example's table `FILED` where the default does not fit; then the
   symbol and the variant `A`); the example `number_items` appends numbers for new keys and never rewrites a line.
   The frozen number owns the symbol's place: the tests check that it extends a definition's number and lies in the
   symbol's trade, not that it follows today's default definition. National copies and NFPA twins take the IEC
   symbol's number; numbers are unique per symbol set; the single-line symbols are a set of their own.
5. **`openecraft-core::item_numbers`:** `shipped(kind)` for symbols, function
   definitions, parts (EPLAN product groups, then the part number), plot frames (`A3.landscape.1`), report forms
   (`<report kind>.1`), macros (category path with ` / ` between the levels, then the name as one segment; no macro of
   the library is shipped, the panel's 3D macros are the kind `panel_macro`, numbered by their name), properties (dotted name), and `<kind>.<n>` for title blocks, page templates, property
   arrangements, letter schemes and numbering schemes. The counts of plot frames and `<kind>.<n>` are frozen in
   `item_numbers/frozen.tsv` (`UPDATE_GOLDEN=1` only appends new items; a new count takes the step of the scheme's last
   segment). The other derived numbers follow from the key (a property's name, `<report kind>.1`, a panel macro's
   name) or from a column of a table (function definitions), so the tests check that rule instead of a golden file
   that every new property would have to regenerate.
6. **Insert center** (`openecraft-panes::insert_center`, drawn by the editor): user libraries first (their symbols
   without a number), then one node per symbol set whenever more than one set has symbols to show (the standard
   symbols open, the single-line symbols, NFPA and the national sets closed; a search that finds one set shows its
   trades at the top), each by trade › area › category; the item number dim at the right of each row, the path of
   nodes as its tooltip; macros by their category path, a macro without a name at the top, and the macro library pane by
   the same tree and search. A search by text (also the titles of the nodes an entry lies in) or by the start of a
   number of two segments or more keeps only the nodes with matches, and the editor opens them. The trees are cached until the
   library, the search or the language changes. Favorites and recent entries keep their keys (`symbol:<key>`).
7. **Plugin `numbering`:** `list_numbering_schemes` and `library_items {kind, prefix?}`, both read only and without a
   project (`Command::needs_project`, `.without_project()`, `needs_project` of the external protocol); the prefix is
   parsed by the scheme (a part number's rest keeps its dots) and compared as text at a dot; symbols name their set,
   in the order of the sets. `list_macros` gives the number of each macro of a library file. No project feature: the project holds no
   numbers yet; slice 2 adds one with the stored field.

### Decisions

- Numbers are derived, not stored: no project field, no library kind, no format change, so project files are
  unchanged and old ones load as before.
- Symbol numbers have 8 segments: the points segment of ids-and-names.md is kept.
- OpenECraft's own numbers in steps of 10; refining the tree from EPLAN's structure is content item
  [C.8](../content.md#c-8).
- National and NFPA symbols share the IEC number and are told apart by their set until the standards of 3.6
  resolve a number.
- The tree is three levels deep (trade › area › category); deeper segments only sort the entries.
- No `Registry` extension point for numbering schemes yet (they are library data; plugins get them in slice 2); the
  only API addition is `Command::needs_project` / `Registry::without_project` with `needs_project` in the external
  protocol, default true, allowed only for commands with the effect `read` (`Plugins::add` refuses others), consumed
  by the editor (File › Start), the command line and the MCP server.
- `fn.installation_device` (`1.180.10.100`) is the filing place of the installation symbols no specific definition
  stands for (junction and connection boxes, thermostat, bell, smoke detector, …), so that they lie in the installation
  category instead of *General*. `functions::default_for_symbol` still gives these symbols, and the other symbols of
  the example's `FILED`, the definition they had before: listing them in `ROWS` would change the function of symbols
  already placed in projects, which belongs with the stored numbers of slice 2. Until then the first six segments of
  such a symbol's number name the definition it is filed under, not the one it is placed with.
- Known limit: a macro name with dots can print like a deeper category path; the name is the key, so the record stays
  unique, and lists give the name beside the number.

## Later slices

- **Slice 2, part 1 (3.7 PR 2):** optional `number` on the project's symbols and function definitions (left out
  when empty); a project that holds one is written in format 2026.12.21, since 0.1.7 would drop it on a save,
  every other project keeps its format;
  `set_item_number` and `list_item_numbers` (plugin `numbering`); the check `item_numbers` (fit, duplicates per
  kind, a function definition with a shipped definition's number, connection points); `define_function` and
  `list_function_definitions` show the number; the Insert center shows and finds the numbers of project symbols.
- **Slice 2, part 2:** a `numbering_scheme` library kind and `set_numbering_scheme`; a `Registry` field for
  schemes of plugins; numbers of macros (their library is the user's, not the project's); the project feature
  `item_numbers`; setting the number in the symbol editor and the function definition dialog.
- **Slice 3:** the device list by product group; the Forms pane by frame and form numbers.
- **Slice 4:** sort keys for drag-to-reorder in the tree; the item number as the key 3.6 resolves by.
- **Slice 5:** the website's symbol pages by segment, with redirects from the old addresses.
