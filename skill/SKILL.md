---
name: openecraft-project-files
description: Read and edit the files of an OpenECraft project folder (.oecproj) or split project (.oecp) by hand, and validate them with the engine before handing them over. Use when an agent changes pages, devices, cables, parts, clients or library items as files instead of through the command line or MCP.
---

# OpenECraft project files

An OpenECraft project folder is a set of readable JSON files: one per page, one per
device, groups of cables, one per part and per library item. The engine reads them; this
skill says what each file holds and how to change one without breaking the project.

Prefer the commands. Every change the editor makes is a command of the command line
(`openecraft-cli <command>`) and the MCP server (`openecraft-cli mcp`), and a command keeps
the IDs, references and undo history right. Edit a file by hand only when no command does
what you need, or when you resolve a merge conflict of git.

## Steps

1. **Read the context file** of every kind of file you change (table below): what it
   holds, how it is named, what refers to it.
2. **Close the project** in the editor, or edit a branch of it in git. While a project is
   open, the editor changes its files only through operations; a file changed beside it is
   read again and refused with the place of the error if it does not validate.
3. **Edit** the file. Keep IDs: never renumber or reuse one; a new object takes the next
   counter of your client (`client.md`).
4. **Validate** with the engine:
   `bash skill/scripts/validate.sh <project>` or
   `powershell -File skill/scripts/validate.ps1 <project>`, where `<project>` is the
   `.oecproj` file of a project folder or the `.oecp` index of a split project. It runs
   `check_files` (each problem with its file and line), `fmt --check true` (the files in
   the form the editor writes) and `check --fail_on error` (the engineering checks). Set
   `OPENECRAFT_CLI` to the program if `openecraft-cli` is not on the path and
   `OPENECRAFT_FAIL_ON=warning` to fail on warnings too.
5. **Fix and repeat** until it passes. `openecraft-cli fmt --path <project>` writes the
   files in the canonical form for you.
6. **Hand over** only a project that passes.

## Kinds of file

| File | Context |
| --- | --- |
| `<name>.oecproj`, `project.json`, `project.oecp`, `files/` | [project.md](files/project.md) |
| `pages/<id>.json` | [page.md](files/page.md) |
| `pages/<id>.graphics.json` | [graphics.md](files/graphics.md) |
| `data/<field>/…`, `data/<field>.json`, `order.json` | [record.md](files/record.md) |
| `data/cables/<c>.<a>-<b>.json`, `data/harnesses/…` | [record-group.md](files/record-group.md) |
| `library/<standard>/part/<prefix>/<rest>.json`, `data/parts/…` | [part.md](files/part.md) |
| `data/clients/<number>.json` | [client.md](files/client.md) |
| `library/<standard>/<kind>/<stem>.json` | [library-item.md](files/library-item.md) |

## Schemas

`schemas/<kind>.schema.json` is a JSON Schema (draft 2020-12) of each kind of file:
`manifest`, `index`, `page`, `graphics`, `order`, `data.<field>` (the folder or file
under `data/`) and `library.<kind>` (the folder under `library/general/`). Each holds
the frame of its file (the one key of a map file, the `client.counter` keys of a group
file, the envelope of a library item) around the record, whose keys and types are learnt
from the demo and the example projects: a key they never write is allowed, so a schema
catches a wrong type or frame, not every mistake. The values of
`data.property_rows` are keyed by property ID: the schema names each built-in one with
its key, type, choices and unit. For a project with its own properties run
`file_schemas --project <folder>`: it writes the schemas with them into
`<folder>/.cache/schemas/` and, if the folder has none, a `.vscode/settings.json` that
maps every file to its schema, so VS Code checks and completes a file while you edit it.

## Commands

- `check_files`: problems of the files with file and line
- `fmt`: write or check the canonical form
- `check`: the engineering checks of the project
- `show_file`: a file with the name of every ID in it
- `find_device`: the files and lines of a device tag
- `list_examples`: example projects to learn the files from
- `file_schemas`: write the schemas of the kinds of file (`--path <dir>`, or `--project <folder>` with its own properties)
- `new_project`: write an example as a project folder (`--example <name> --path <dir>/<name>.oecproj`)
