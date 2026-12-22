# Plan 3.21: Agent skill set

Roadmap item [3.21](../phase-3-project-file.md#3-21) (size M, needs 2.3, 2.6, 3.25). Design:
[automation.md](../../architecture/automation.md) ("Skills that work like the software"). Claimed by Lane B in #1264.
Cited code is `master` at `2c1025d58`.

## Goal and done-when

An agent that edits the files of a project folder by hand gets what it needs to do it right: a context file per
kind of file, a JSON Schema per kind of project file so editors check and complete hand edits, validation scripts
that run the engine, and the steps to follow. Roadmap done-when: **CI runs the validation scripts on sample projects
and fails when a context file names a missing command, and every file of the example projects validates against its
schema.**

## Current state

- **File tools** (3.25a PR 7, #559, #720): `fmt` (canonical form, `--check true` lists what is not),
  `check_files` (`storage::file_check`: parse errors, malformed and duplicate IDs, missing references, clients
  without a file, records in the wrong file, each with file and line), `show_file`, `find_device`
  (`cli/src/tools/files.rs`). `file_check` says that matching against a schema is 3.21.
- **Engineering checks**: the tool `check` (`crates/openecraft-api/src/output.rs`) returns the messages with their
  counts but never fails, so a script could not stop on them.
- **Kinds of file**: `storage.rs` (`RULES`: map, list, whole, numbered, group, part), `storage/graphics.rs`,
  `storage/part_file.rs`, `storage/library.rs` (`KINDS`, 22 kinds in an envelope), the manifest of
  `store/layout.rs`.
- **Schema registry** (2.6): `openecraft_model::schema` (`Schema::of`, definitions with ID, name, kinds, type,
  unit group) for the properties; the structure of the files comes from the serde types of the model.
- **Examples**: `sample::EXAMPLES` and the demo, without errors or warnings (`sample/tests.rs`,
  `cli/src/tools/project/tests.rs`).
- **Agent guidance** today: `AGENTS.md` and `docs/agents/` are for contributors to the code; nothing tells an agent
  how a project's files are made. No JSON Schema exists anywhere.

## Pull requests

### PR 1: Context files, validation scripts, CI job

- `skill/SKILL.md`: the steps (read the context, close the project or work on a branch, edit, validate, fix, hand
  over) and a table of the kinds of file; `skill/files/<kind>.md`, one context file per kind (project and index,
  page, graphics, record, record group, part, client, library item): what it holds, how it is named, its rules, the
  code that defines it and the commands that change it.
- `skill/scripts/validate.sh` and `validate.ps1`: `check_files`, `fmt --check true` and `check --fail_on error`
  (`OPENECRAFT_FAIL_ON=warning` for warnings too) on a project; `validate-examples.sh` writes the demo and every
  example as a project folder and validates each, failing on warnings.
- `check` gains `fail_on` (`error`, `warning`): it fails with the result as JSON on the last line.
- CI job `skill` (needs `build-linux`) runs `validate-examples.sh` with the built command line.
- Test `the_skill_names_only_commands_that_exist` (`cli/src/tools/tests.rs`): every context file is in the table of
  `SKILL.md`, has a `## Commands` section, and every command named there exists.

**Done when:** CI runs the validation scripts on the demo and every example project and fails when a context file
names a missing command (first half of the roadmap's done-when).

### PR 2: JSON Schema per kind of file

- `openecraft_core::storage::schema`: a JSON Schema (draft 2020-12) per kind of file: manifest, index, page,
  graphics, record (per field of `RULES`), record group, part, client, library item (per kind of `KINDS`), each
  with the frame of its file (the key of a map file, the `"client.counter"` keys of a group, the envelope) and the
  record inside it.
- The record schemas from the serde types. Decision to take in the PR, after a spike on `Page` and `Cable`:
  `schemars` derives on the model types behind a feature `schema` of `openecraft-model`, `-design` and `-parts`
  (the editor and the web build without it), with hand-written schemas for the types with their own serde
  (`ObjectId`, `PropValue`, the canonical points), or a walker of sample values. Recommended: `schemars`, since a
  derive stays in step with the type.
- **Taken:** the walker of sample values. The records are learnt from the files of the demo and every example,
  written as a split project and as a project folder: the keys and types each place held, an object keyed by
  other than field names (tags, IDs, texts) as one schema of its values, every number a `number` (the files
  write a whole float as an integer). `schemars` would have needed a new dependency and derives on the model
  types of every lane; a key the samples never write is allowed, not described (PR 3 adds the properties).
- Tool `file_schemas --path <dir>` writes `<kind>.schema.json`; the schemas are committed in `skill/schemas/`, and a
  test fails when they differ from the generated ones (as `tidy` does for the catalog).

**Done when:** every kind of file of `SKILL.md` has a committed schema equal to the generated one, covered by a
test.

### PR 3: Properties from the schema registry

- The `properties` of each object kind in the schemas from `Schema::of(prj)`: built-in and the project's own
  definitions with their type, unit and choices, so an editor completes a property name and checks its value.
- `file_schemas` of a project writes its schemas (built-in plus its own definitions) into `.cache/schemas/` and a
  `.vscode/settings.json` mapping of `json.schemas` if the folder has none.

**Done when:** a custom property defined in a project appears in the schema of its object kind with its type and
unit, covered by a test.

- **Taken:** the values the registry describes are those of the property rows (`data/property_rows/`, every stored
  property: `properties::rows_backed`), keyed by property ID; a row names its object by ID alone, so the
  definitions of every object kind share the schema of `values` (in `$defs`), each with its key as title, its
  name and unit as description, its value in the form of its data type first (a choice as `enum`), then any form
  a row holds (`$defs/value`: a row keeps the form it was written in, a text that did not fit the type or a value
  from before the type or the choices changed), one with indices as `<id>[n]` (`patternProperties`). `skill/schemas/` holds
  the built-in definitions; `file_schemas --project` adds the project's own. The texts kept in the `values` maps
  of the objects (fields, settings, the model keys) are not described yet.

### PR 4: Files validated against their schemas

- `check_files` matches every file against the schema of its kind (problem `schema`, with file and line);
  `validate.sh` therefore validates the schemas too.
- A test validates every file of the demo and every example against its schema; the CI job of PR 1 runs it through
  the scripts.

**Done when:** every file of the example projects validates against its schema in CI (second half of the
roadmap's done-when).

### PR 5: Shipped with the release and checked examples

- The skill folder in the packages and the MCP bundle (`installer/`), and an `openecraft-cli skill --path <dir>`
  that writes it out of the program for an agent without the repository.
- Every context file gets an example file block; CI validates each block against its schema and runs the commands
  it names.

**Done when:** an installed program writes the skill folder, and CI fails on an example block of a context file
that does not validate.

## Risks

- Deriving schemas on the model types touches many files of other lanes' areas; PR 2 starts with the spike and
  keeps the derives behind a feature.
- Examples get slower to validate as they grow: the job runs the release build (a debug build on Windows took 10 minutes for the demo and all examples).
