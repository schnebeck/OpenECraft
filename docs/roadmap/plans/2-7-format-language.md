# Plan 2.7: Format language for block properties

Roadmap item [2.7](../phase-2-object-model.md#2-7) (size L, needs 0.14 and 2.6). Decision:
[ADR 0007](../../adr/0007-format-language.md). Design: [properties.md](../../architecture/properties.md#block-properties-and-formats),
[queries.md](../../architecture/queries.md#evaluating-block-properties).
Cited code is `arch/next` at `249fa02e`. Address functions, `error()` and freeze to literal are item
[2.32](../phase-2-object-model.md#2-32), not this plan.

## Goal and done-when

A block property's value is computed by a format: one readable expression with variables, nesting, `match`, sets,
separators, regular expressions, replacement tables, units and a portable math library. It is compiled once, bounded by
a step budget, bound to property IDs when saved and recomputed only when something it read changes. The format dialog
edits the same tree. Roadmap done-when, made concrete:

- **Suite on native and web:** the data-driven format suite runs with `cargo test` natively and, unchanged, on a
  wasm target (see decision 9).
- **Over budget:** a format that exceeds its step budget gives an error value with a translated message; the other
  block properties of the project are still computed. Test through `properties::get` and the API.
- **Rename:** a custom property read by a format is renamed with `rename_property`; the format still gives the same
  value, its text shows the new name, and both hold after save and reload.

## What exists today

**State on `arch/next` `0f05c9ad` (2026-12-03).** PR 1 is merged (#84): the language core is
`crates/openecraft-base/src/format_lang/` (`lex`, `parse`, `eval`, `print`, `value`, `suite.txt`, about 3,000 lines),
with the step budget, and `formula.rs` is now the template dialect on top of it (`Dialect`, `Resolve`). PR 2 (#90,
`FormatDef` on `PropDef`) is reviewed and waits to be merged. The list below is the state before PR 1 (`249fa02e`), kept
for the steps that still cite it.

- `crates/openecraft-base/src/formula.rs` (362 lines, tests in `formula/tests.rs`): the formulas of project templates.
  Recursive-descent parser straight to a value: numbers, quoted texts, names, `+ - * / ^`, `= != < <= > >=` (true is
  1), `&` (joins), `sqrt abs round ceil floor min max if step`. `Value` is `Num | Text`. `names()` lists the names.
  One caller: `project_templates.rs` (`formula::eval` with the template parameters). ADR 0007 says these formulas
  become a subset of the format language.
- No format is stored or evaluated anywhere. `PropDef` (`model/properties.rs`) has id, key, type, unit group, bounds,
  pattern, protection, override levels, `read_only`, `field`, `fallback`, but no format. Computed values are Rust
  (`properties.rs` `computed()`, `part_value`).
- Read path: `properties::resolve` (Model level: PLC binding, part, read-only/field; then `CHAIN` own, device, symbol,
  part, page, project, default, the order of
  [properties.md](../../architecture/properties.md#property-definitions)), `get`, `get_value` (typed `PropValue` in `model/prop_value.rs`, quantity in SI).
- `schema.rs`: `Schema::of(prj)` with `by_id`, `by_name`, `by_short_name`; `schema::rename` keeps the ID and rewrites
  values and placed property keys (custom properties only). `schema/path.rs`: `Path::parse`, `resolve`,
  `resolve_with_unit`, hops `part` and `device` only, `Comparison` for `query_property`.
- `crates/openecraft-base/src/units.rs`: unit groups, `parse`, `format`, `convert`. Used by `PropValue`.
- `symbols.rs` `PropertyBlock` / `BlockRow` (`Property(key)`, `Field`, `Text`): the attribute block of a symbol;
  rows are keys, no expressions. Report columns (`reports/`, `report_blocks.rs`), numbering (`numbering.rs`) and cable
  labels assemble text in Rust.
- `crates/openecraft-query`: `Db` with recorded reads, early cut-off, durability, `Cancel`, `Fnv` hashes. Inputs today
  are coarse (pages, enclosures, areas: `analysis/queries.rs`, `changes.rs`). Property-level keys are 2.4 PR D2, which
  waits on this item.
- Dependencies: `libm 0.2.16` is in `Cargo.lock` (through `num-traits`). `regex 1.13` is in the lockfile only through
  `env_logger`, which `openecraft/Cargo.toml` builds for native targets only: regex is not in any wasm graph yet. No
  `fancy-regex`.
- Editor: no format dialog. `symbol_editor.rs` edits block rows as keys; `numbering_ui.rs` and `cables_ui.rs` have
  their own small "Format" fields.

## Design decisions

1. **Grow `formula.rs`, no second language.** The language core lives in `openecraft-base` as module `format_lang`
   (named so it is not confused with the crate `openecraft-formats`): lexer, parser, AST, printer, values, compiler,
   evaluator, step counter. `formula::eval` and `formula::names` become thin wrappers with a template dialect: `!=`,
   `&` as join, comparisons printed `1`/`0`, numbers printed as today. `formula/tests.rs` stays unchanged as the gate.
2. **Base knows no model.** Names and paths are resolved through a trait `Resolve` (read a path, follow a set hop,
   look up a table, record a read). Core implements it in `block_format` over `Schema` and `schema::path`. The
   template dialect implements it over the parameter map.
3. **Syntax** as in properties.md: `let`, `if … else if … else` blocks and `if(c, a, b)`, `match` with values, ranges
   and `_`, comments `--`, operators `+ - * / ^ mod rem div & and or xor not`, comparisons `= <> != < <= > >=`, `in`,
   `between`. A unit is read only directly after a number and only when not followed by `(`: `10 A`, `2.5 mm²`,
   `5 min` and `90 deg` are quantities, `min(a, b)` and `deg(x)` are functions, `1e3` is a number and `e` alone is the
   constant; the suite pins each case. Paths are dotted names with `[index]` or `[filter]`. Keywords are English and never translated; function names are snake_case.
4. **Values:** `Empty`, `Bool`, `Num`, `Text`, `Quantity { si, group }` (from `units`), `Date`, `List`, `Error(text)`.
   Calculation in SI; the result keeps its unit. Conversion to `PropValue` and back sits in core.
5. **Compiled once.** PR 1 evaluates the AST directly; PR 3 compiles to a flat instruction list with constants folded
   and `let` values computed once, cached by the `Fnv` hash of the bound text. The suite runs both and compares.
6. **Names bound to IDs when saved.** A stored format is `FormatDef { text, bindings: Vec<(Span, PropId)> }`. On
   save the text is parsed and each property name bound; the lexer keeps token spans. Load resolves the bindings and
   leaves the text alone (opening a project changes nothing). A rename replaces only the spans of the renamed name, so
   comments and line layout stay. An unknown ID is an error, not a silent change. The printer is for new formats and
   the visual editor.
7. **Step budget and cost.** Every evaluation counts steps: one per instruction, one per set element, and for a
   regex call a cost from the input length and pattern size charged before it runs (`regex` exposes no step count). Over the budget (default 10,000, open question 4) the result is `Error`. The cost
   estimate (PR 3) is the step count of the program with each set hop weighted by an upper bound of that set in the
   project; the editor and a check flag expensive formats.
8. **Math:** `libm` directly from PR 1 on (already in the lockfile, pure Rust, same bits everywhere); no `powf` or
   `sin` from std in the language, not even for `^`. A golden-bits test pins results on native and wasm.
9. **Web run of the suite:** the suite is a data file (`format_lang/suite.txt`: format, inputs, expected) read with
   `include_str!`. Native: `cargo test -p openecraft-base format_lang`. Web: the same tests on `wasm32-wasip1` with
   `wasmtime` as runner (`CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime`), documented in `docs/architecture.md`. Base
   has small dependencies, so this is cheap. Testing is local (CI is off), so the train runs it.
10. **Regular expressions:** the `regex` crate (linear time, Unicode classes, named groups, flags), with
    `default-features = false` and only `std`, `unicode-perl`, `unicode-case`, `unicode-gencat` to limit the wasm
    size under the `web` profile; PR 6 measures the editor's `.wasm` before and after. Backreferences and
    look-arounds need backtracking; `regex` cannot do them. Default: leave them out of 2.7 and decide between
    `fancy-regex` (its backtrack limit maps to the step budget) and dropping the promise (open question 2).
    Literal patterns compile once with the format; computed patterns go through a small cache.
11. **Replacement tables at three levels:** global (a `Library` item, so it travels with the property library),
    project (`property_db`) and local (a table literal in the format). `replace(value, "colours")` looks local,
    project, global; a table may say it falls back to the next level.
12. **Incremental recompute uses `openecraft-query`,** not a second reverse index. The evaluator records reads as
    `(ObjectId, PropId, index)` and set keys from PR 2 on. PR 7 turns them into query inputs together with
    2.4 D2.
13. **Where formats live and what wins:** on the definition (library or project) in this item. For a property with
    a format, an own value wins only where its `override_levels` allow one at that object (2.32 freeze relies on
    that); otherwise the format gives the value and the device, symbol, part, page and default levels are not asked.
    Per category, symbol and object formats ride on 2.14 override levels (#62) in a follow-up; no PR here invents its
    own levels.
14. **Plugin functions** need a new extension point (`Registry`, `external.rs`, `docs/plugins.md`, `API_VERSION`
    review). Base keeps a function table from PR 1 so this is an addition later; the extension point is deferred to
    2.12 unless the maintainer wants it here (open question 3).

## Pull requests

Each PR is mergeable alone and keeps every existing test green.

### PR 1: Language core, suite and budget (M)
- Scope: `format_lang` in base: lexer, parser with positions in errors, AST, printer (text from AST, stable), values,
  tree evaluator with step counter and `Error` values, `let`, `if`, `match`, comments, operators, quantity literals,
  the core functions (`join`, `sep`, `coalesce`, `default`, `is_empty`, `hide_if`, `text`, `if`, `step`, `min`, `max`,
  `round`, `abs`, `sqrt`, `ceil`, `floor`), math on `libm`. `formula.rs` becomes the template dialect on top of it.
- Files: `crates/openecraft-base/src/format_lang.rs` and `format_lang/{lex,parse,print,value,eval}.rs`, each with
  `tests.rs`; `format_lang/suite.txt`; `formula.rs`; base `Cargo.toml` (`libm`); re-export in `crates/openecraft-core/src/lib.rs`;
  `docs/architecture.md` module list and the web test command.
- Tests: the suite (about 100 cases to start), printer round trip (parse, print, parse gives the same AST), a format
  over budget gives `Error` and stops, golden bits of `^` and `sqrt`, quantity-or-name cases, `formula/tests.rs`
  unchanged and green, the suite on `wasm32-wasip1`.
- Done when: suite passes natively and on wasm; the over-budget test passes; templates behave as before.

### PR 2: Block properties in the model, bound to IDs (M)
- Scope: `FormatDef` on `PropDef` (`serde(default)`, file compatible; unknown fields already kept by 2.10);
  `block_format` in core implements `Resolve` over `Schema`, `schema::path` and `get_value`, records reads; binding on
  save; `properties::resolve` evaluates a definition's format by decision 13, a cycle reported as an error value;
  `properties::set` refuses a block property unless an override is allowed; `schema::rename` replaces the spans of
  the renamed name in the formats that read it. API: `define_property` takes `format`; new command `eval_format`
  (object, text: value, steps, reads, errors) in `crates/openecraft-api/src/builtin/properties.rs`, so CLI and MCP get
  it. Definition level only.
- Files: `crates/openecraft-model/src/block_format.rs` (+ `tests.rs`), `model/properties.rs`, `properties.rs`,
  `schema.rs`, `builtin/properties.rs` (+ tests), `CORE_RULES` row.
- Tests: the rename done-when test (custom property, rename, value and text, save and reload); cycle A reads B reads A
  gives an error on both, not a hang; over-budget through `properties::get` and through `Plugins`; unknown ID after
  a removed property gives a clear error; an own value wins with an override allowed and a write without one is
  refused; a rename keeps the comments of the format.
- Done when: the rename and over-budget done-whens pass through the API.

### PR 3: Compiled form, cache and cost estimate (M)
- Scope: compiler from AST to a flat instruction list, constant folding, `let` computed once; a cache of programs by
  bound-text hash; cost estimate with set sizes from project counts; a check `expensive_formats` registered in
  `openecraft_core::checks::builtin` (plugin `project_checks`); command `check_format` (parse, binding errors, cost);
  the editor's property pane shows the estimate; one block property with a format in an example project.
- Files: `format_lang/{compile,cost}.rs` (+ tests), `block_format.rs`, `checks/`, `builtin/properties.rs`,
  `sample/<example>.rs` (+ `sample/tests.rs`).
- Tests: the suite runs on the tree evaluator and on the compiled program with equal results and equal step counts
  within a fixed ratio; folding removes constant work; the check fires above its limit.
- Done when: every format runs compiled; the tree evaluator stays only as the test oracle.

### PR 4: Function library (M)
- Scope: the text functions of properties.md (case, parts, padding, search, `split`, `format(value, pattern)`, `lang`);
  arithmetic and rounding (`mod`, `rem`, half up, half even, to a step, `clamp`, `gcd`, `lcm`, `exp`, `ln`, `log`,
  trigonometry, `deg`, `rad`, `pi`, `e`) on `libm`; logic (`nand`, `nor`, `xnor`, `implies`); tolerance and wildcard
  comparison; `lookup`, `step`; units (`convert`, `unit_of`, `value_of`); dates (differences, adding days, months and
  years, parts, formatting; civil-date arithmetic in base, no clock); `on_error`. Each function has a cost.
- Files: `format_lang/functions/{text,math,dates,units}.rs` (+ tests), `suite.txt`.
- Tests: suite cases per function, golden bits of `sin`, `exp`, `ln` added to the test of PR 1, a date never reads
  the clock.
- Done when: every function listed in properties.md except regex, sets and 2.32 has a suite case.

### PR 5: Sets, filters and aggregates (M)
- Scope: set-valued hops in `schema/path.rs`: functions of a device, connection points of a function, the target
  behind a connection point, page and project; filters `[kind = "PE"]`; `filter`, `map`, `sort`, `distinct`, `first`,
  `last`, `nth`, `any`, `all`, `none`; aggregates `count`, `sum`, `avg`, `min`, `max`, `median`, `mode`, `stddev`,
  `distinct_count`. A set read is recorded as one set key. Further navigation (representations, PLC card, bus port,
  pre-planning segment, superior device) is a follow-up item, listed in the PR.
- Files: `schema/path.rs` (+ tests), `block_format.rs`, `format_lang/sets.rs` (+ tests), `suite.txt`.
- Tests: the examples of properties.md on the demo project; one step per element counted; an empty set gives empty
  aggregates, not errors.
- Done when: `sum(connection_points.target.cross_section)` and the `match` example of properties.md work on a sample.

### PR 6: Regular expressions and replacement tables (M)
- Scope: `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split`, `regex_captures` on `regex`
  (decision 10); replacement tables at three levels and `replace`; table literals in formats; API commands
  `define_replacement_table` and `remove_replacement_table`; tables in the property library export and import.
- Files: base `Cargo.toml`, `format_lang/regex.rs` (+ tests), `model/properties.rs` (`Library.replacements`),
  `block_format.rs`, `builtin/properties.rs`.
- Tests: suite cases with Unicode classes, named groups, flags, `$1` replacements; a bad pattern gives an error at
  compile time; local, project and global lookup order and fall-through; size of the web build noted in the PR.
- Done when: regex and replacement suite cases pass on native and wasm.

### PR 7: Incremental recompute (M, with 2.4 D2)
**State 2026-12-21 (#1358).** Built as `openecraft-model::block_format::queries::BlockValues` (a `Db` of its own;
`Session::block_value` keeps one): `block_value(object, key)` reads one `block_read(dep)` per `block_format::Dep` its
evaluation noted (a property read, an own value that wins over a format, a property of a connection point, where a
relation leads, the name a set shows of an element, the classes of the object; a read that found nothing too), each
looked at again once after an edit and stopped there when unchanged.
No change set is needed: a dependency whose value is unchanged stops the chain. A block property read by another
one is evaluated inside it as before (budget, nesting and cycle messages unchanged), so it is not shared as a result
of its own. Visible first, jobs and cancelling wait for 1.3 and 2.5.
**State 2026-12-21 (#1371, PR 7b).** The properties pane (device and function grids, the Values tab) and the property
columns of the tables pane read through `Session::values` (`block_format::queries::Reader`), synced by the project's
generation (`BlockValues::get` syncs again for a changed language). Without a session the values are still computed on every read: the page canvas and title
blocks (`render`, `forms`), reports (built by the analysis, also in the background), search, and the built-in commands of
the command line and MCP server (`fn(&mut Project, &Args)`).
- Scope: a query `block_value(ObjectId, PropId)` in the session's `Db`; the reads recorded since PR 2 become
  property-level and set inputs; edits mark exactly the dependents; early cut-off when a value is unchanged; cancelled
  when a newer edit arrives. Visible-first and large changes as a job wait for 1.3 and 2.5.
- Needs: 2.4 C3 and the property-level change set of 2.3 (or 1.2). Not on the done-when path, so it may come last.
- Files: `crates/openecraft-core/src/block_format/queries.rs` (+ tests), `changes.rs`, `analysis/queries.rs`.
- Tests: after an edit only dependents recompute (counters of `openecraft-query`); incremental equals a full
  recompute on random edits; a benchmark case in `benches/speed.rs` for 10,000 affected block properties.
- Done when: the recompute counters show only dependents, and the benchmark stays within speed.md budgets.

### PR 8: Format dialog as visual editor (M)
- Scope: element view of the AST without UI code (`block_format/elements.rs`: list of paths, texts, functions,
  conditions, separators, each mapped to AST nodes, edits produce AST, printer gives the text); the dialog in the
  editor with a text tab and an element tab that always agree, errors while typing, cost shown; a shell command with
  a place in the ribbon; the symbol editor offers a format for a block row.
- Files: `crates/openecraft-core/src/block_format/elements.rs` (+ tests), `openecraft/src/app/format_ui.rs`,
  `crates/openecraft-shell/src/{commands,ribbon}.rs`, catalogs.
- Tests: element edits round trip for every suite case, compared as ASTs (the printer drops comments; an element
  edit replaces only the spans it changed, so untouched lines keep theirs); shell tests (command has a place);
  conventions test for widget texts.
- Done when: every suite format opens in the element tab and saves back to the same AST.

## Order and parallelism

PR 1, then PR 2 (the done-whens land here). PRs 3, 4, 5 and 6 can go in any order after 2, one at a time to avoid
conflicts in `suite.txt` and `block_format.rs`. PR 7 waits for 2.4 C3 and D1. PR 8 after 3 (cost shown) and
can start after 2. Per category, symbol and object formats follow once 2.14 (#62) is merged, as a small PR on
override levels. 2.32 (address functions, `error()`, freeze) follows PR 4. 2.24 and the report, numbering and
label consumers move to formats in their own items.

## Every PR

- `cargo test` and clippy for native and wasm (AGENTS.md); the suite also on `wasm32-wasip1` from PR 1 on.
- Unit tests only in `tests.rs` files; new modules get a row in `CORE_RULES` and in `docs/architecture.md`.
- New texts through `tr`, `tr_fmt!`, `tr_const!` or `issue!`, in all four languages, then
  `cargo run -p openecraft-i18n --example tidy`; function names and keywords are not translated.
- New `&mut Project` sites go into `legacy_writes.txt`; writes from the editor through `Session::edit`.
- New commands in a built-in plugin's `COMMANDS` table; `docs/plugins.md` when the API changes.
- User-visible changes add `changelog.d/<key>.md`; the documentation of formats goes into the translated documents
  with their `docs/de|fr|es` copies.

## Risks

- **Scope:** the function list is long. PR 4 may split by area if it grows past M; PR 2 is the most likely to reach
  L and then splits off the API command.
- **Hot files:** `properties.rs`, `schema.rs`, `model/properties.rs` are also touched by 2.8, 2.14 and 2.45 (which
  splits core). Rebase daily; take 2.45's moves before starting PR 2.
- **Speed:** evaluating formats inside `properties::get` before PR 7 recomputes on every read. Mitigate with the program
  cache of PR 3 and a per-analysis memo; measure with `cargo bench -p openecraft-core --bench speed`.
- **Wasm size:** `regex` with Unicode tables adds weight to the editor; features limited, size measured in PR 6.
- **Compatibility:** the language is versioned from PR 1 (a version number in `FormatDef`); later changes upgrade old
  formats through `archive::convert`.

## Open questions for the maintainer

1. Web run of the suite: `wasm32-wasip1` with `wasmtime` (plan default), or `wasm-bindgen-test` in a browser or Node on
   `wasm32-unknown-unknown`, the target the web editor uses?
2. Backreferences and look-arounds: add `fancy-regex` (one more dependency, backtracking counted in steps), or drop
   them from properties.md for now?
3. Plugin functions: build the extension point in 2.7, or leave it to 2.12 (plan default)?
4. Step budget: one fixed default (10,000), or a project setting with a maximum?
5. How an error value shows on a page and in tables: a fixed marker such as `#ERR` with the message in the tooltip
   and a check finding (plan default), or empty?
6. Template formulas: keep the template dialect for good (plan default), or upgrade stored template formulas to the
   format syntax once through `archive::convert`?
