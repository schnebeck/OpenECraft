# Command line, MCP server and plugins

Projects and the parts server without a window, for scripts and AI agents.

`openecraft-cli` edits projects and maintains the parts server without a window. The same
commands are offered to AI agents over the [Model Context Protocol](https://modelcontextprotocol.io)
(`openecraft-cli mcp`, JSON-RPC on stdin / stdout), so an agent can create projects, place
symbols, draw wires between connection points, assign parts, run the check, generate
reports and export PDF / SVG / DXF / DWG.

```bash
cargo run --release -p openecraft-cli -- help                 # all commands
cargo run --release -p openecraft-cli -- help connect         # parameters of a command
cargo run --release -p openecraft-cli -- --version             # also -V or version
openecraft-cli new_project --name "Pump control" --path pump.oec
openecraft-cli new_project --example star_delta_starter --path star_delta.oec   # see list_examples
openecraft-cli -p pump.oec place_symbol --page 1 --symbol pb_no --x 200 --y 100   # -S1
openecraft-cli -p pump.oec place_symbol --page 1 --symbol coil --x 200 --y 160    # -K1
openecraft-cli -p pump.oec place_part --page 1 --part GEN.LMP-GN-24 --x 240 --y 160   # -P1 with its part
openecraft-cli -p pump.oec connect --page 1 --from -S1:14 --to -K1:A1
openecraft-cli -p pump.oec check
openecraft-cli -p pump.oec check --pages 1 --scheme strict.json   # one page, another check scheme
openecraft-cli -p pump.oec check --scheme Commissioning   # a check scheme of the project by its name or ID
openecraft-cli -p pump.oec export --format pdf --path pump.pdf
openecraft-cli --server http://127.0.0.1:8090 --token <secret> parts_import --path parts.csv
openecraft-cli --server http://127.0.0.1:8090 --token <secret> parts_import --path 6ED1052-1CC08-0BA3.edz
openecraft-cli --project drawing.oec import_eplan_symbols --path drive.edz
openecraft-cli --project drawing.oec import_eplan_symbols --path Beckhoff --part BEC.EK1100
openecraft-cli --project drawing.oec import_eplan_symbols --path Macros
openecraft-cli --project drawing.oec import_eplan_symbols --path relay_3D.ema --part ACME.RELAY
```

- On the command line every change is written back to `--project` at once. In an MCP
  session the project stays open in memory: `save_project` writes it, `undo` / `redo`
  revert single tool calls (`help mcp`); the command line refuses `undo` / `redo`, as it
  opens the project anew for every command. A save that gives devices their hidden ids is
  an undo step of its own: `undo` right after `save_project` takes back only those ids. An archive given as `--project` stays
  unchanged: save the project as a project file (`save_project --path <file>.oec`) or
  convert the archive (`convert_project`).
- **Batches:** `batch` runs commands of the plugins one after another as one change, given
  as `--steps '[{"command": "set_page", "args": {"page": "1", "description": "Power"}}, …]'`: one undo step, and what
  follows a change (report pages that follow the project, the files of a project folder, in
  the editor the analysis and the drawing) follows once, after the last command. When a
  command fails, the whole batch is taken back and the error names the step, counted from 0.
  `--dry_run` changes nothing: the commands run on a copy, and the answer adds `changes`, the
  changes of every object as `compare_projects` lists them (added, removed, changed with the
  property and its old and new value), and `ops`, the typed operations of the undo step the batch
  would record, as the operation journal writes them (`op_count` counts them). Beyond 1,000
  changes or ops a list is left out and only the counts stay (`changes_limited`, `ops_limited`).
- **Programs:** `run_code` runs a short JavaScript program, given as `--code`, that calls the
  commands as `oec.<command>(args)` and reads their answers, for loops and decisions over many
  objects: all its changes are one undo step, and when a command fails or is refused the whole
  program is taken back. The program has no access to files, the network or the clock; every call
  is checked like a call of its own (`OPENECRAFT_MCP_TOOLS`, `OPENECRAFT_MCP_ROOT`). The value of
  its last expression is the answer, with what it wrote with `console.log`. `--dry_run` takes the
  changes back and answers with them, as for `batch`. `describe_tool` shows the TypeScript
  signature of each command (`tsSignature`).
- **Unattended runs:** `run_script` runs the same steps on several projects one after
  another: `--files "a.oec;b.oecproj"` or `--folder <folder>` (with its subfolders) chooses
  them, `--steps '[{"command": "set_project_info", "args": {"company": "ACME"}}, {"command": "check"}]'`
  or `--script <file>.json` (a list of steps, or an object with `steps`) gives the steps. A
  step may be any command or tool of this list, `save_project` and `export` too; `{project}`
  in a value is the file name of the project without its extension (`"path": "out/{project}.pdf"`).
  Each project is opened in a session of its own, the steps run on it and it is written back;
  `--dry_run` writes no project (not a project folder either), refuses `save_project` and lists
  in the result of each project what the steps would change (`changes`, as for `batch`). The
  answer has a result for each project (`ok`, the answers of the steps, and for a failure the
  error, its `code` and the `step`, counted from 0, `write` for writing the project back, or
  none when the project did not open) and its log, which `--output <folder>` also writes as
  `<project file>.log`, under its path in `--folder`. After a step that fails the project is
  not written back; what a step before it wrote itself, such as `save_project`, stays. A folder
  leaves out archives, hidden folders and the kept originals of upgraded projects (`.bak`). The run stops at the
  first project that fails and lists the others as `skipped`, unless `--on_error continue`.
  When a project failed, the command line ends with exit status 1 and writes the answer,
  after a line that counts the failures, to stderr.
- **Older file formats:** a project of an older file format opens and is read like any
  other, converted in memory; nothing is written. It is written over only with consent:
  `open_project --upgrade`, or `save_project --upgrade`, which keeps the changes made
  since opening it. Before that the answer of `open_project` says so (`not_written`) and
  a change of a project folder that is not written says so too (`warning`). The first
  write keeps the original as `<file>.format<N>.bak` (`<folder>.format<N>.bak`, a copy of
  the whole folder without `.git`, for a project folder or split project) and then writes
  the current format. `--project` reads it but refuses to write it without `--upgrade`
  (`run_script` too): pass that, or upgrade it with `convert_project`, which keeps the original the same way and converts a project folder
  in place. `vault_open --path` asks for `upgrade` when the local project at `path` is of
  an older format, and keeps it the same way. `batch_project_properties` does not rewrite
  such a file and says how to upgrade it (`upgrade`; a dry run lists its changes).
  The same consent is needed when a project of the file formats 8 to 10 comes to need
  format 2026.12.20 (connection numbers, planned connections, further placements or auxiliary
  functions of a device, messages accepted by the objects of their finding), which OpenECraft
  0.1.6 and older cannot open. A project this session saved first is written without it.
  The formats after 11 are named after the date of their release: answers give a counted
  format as a number and a dated one as its date (`"from": "2026.12.18"`), and its original
  is kept as `<file>.format2026.12.18.bak`.
- **Copying projects**: `copy_project --folder <folder> --files "a.oec;b.oecproj"` copies
  several projects (project files, project folders, split projects or archives) into a
  folder, each stored as its original; without `--files` it copies the open project
  under the file name of the original (a project without a file is named after the
  project). `--scope` chooses what the copy holds: `full` (default), `without_reports`,
  `header` (header data only) or `interactive` (header data and interactive pages);
  `--name` renames the copy of one project and its file (a project extension such as
  `.oec` at its end is left out). The copy of a project folder keeps its `models/` and
  `library/` files, and an entire copy its `history/` too. The copy of an archive is
  dated today and keeps the original's PDF; its comment says that it is a copy (of which
  scope, of the archive of which day) followed by the original comment. Nothing is
  written over.
- **Names of files made from a project name**: the name of a project (`new_project`,
  `set_project_info`) may hold any character. A file or folder named after a project
  (Save as, exports, the vault, new project folders and copies) gets `_` in place of the
  characters file systems refuse and of `;`, which separates the files of a list
  (`\ / : * ? " < > | ;` and control characters), loses dots and spaces at its start and
  end, and a name the file systems keep for a device (`CON`, `NUL`, …) gets a `_` in
  front. A dot in a name is no extension: `Line 4.2` is saved as `Line 4.2.oecproj`.
  Only `copy_project --name` refuses such a name, with a list of the characters.
- **Creator and date of a new project**: `new_project` now also takes `--creator` and
  `--date`; left empty, those of the template stay.
- **Project templates**: `list_project_templates` lists the bundled templates and those of
  the templates folder (`--templates <folder>`, `OPENECRAFT_TEMPLATES`, otherwise
  `OpenECraft/data/templates` in the data folder of the user, which the editor uses
  too). `new_project --template "Motor starter direct on line" --values '{"POWER_KW":
  7.5}'` starts a project with the values of its parameters, `template_values` shows
  what the formulas work out without starting one, `save_project_template` saves the
  open project into the folder and `delete_project_template` removes one there; a
  template of the folder with the name of a bundled one takes its place. `new_project
  --edit` opens a template itself, `get_template`, `set_template_parameter`,
  `set_template_formula` and `set_page --condition` change it
  ([project templates](features/schematic.md#project-templates)).
- **Design specification**: `generate_from_specification --specification '{"name":
  "Line 3", "loads": [{"tag": "M1", "description": "Conveyor", "starter":
  "direct_on_line", "power_kw": 2.2}]}'` replaces the open project with the project the
  specification yields: a cover sheet, a supply page with the mains and the 24 V DC,
  the power and control pages of each motor under its own function (`=M1`), drawn by
  the motor starter templates and sized from its power (`direct_on_line`, `star_delta`,
  `reversing`, up to 15 kW), and the report pages; one step to undo. A load's `kind` is
  `motor` (the default), `outlet` or `lighting` (a 230 V circuit with its circuit
  breaker, the phases in turn) or `valve` (24 V DC, switched by an output of a PLC card
  `=PLC-A2`); the motor protection switch of each motor reports to an input of `=PLC-A1`.
  `--sheet` takes the specification as CSV instead: rows `name`, `description`,
  `company`, `date`, then the header `tag;description;kind;starter;power_kw` and one
  load per row; `generate_from_specification_file --path line3.xlsx` reads it from a
  JSON, CSV or Excel file.
- **Settings of the user**: `project.identity` is the name written as creator of a new
  project, as author of a new revision and of comments, markups and approvals, and the
  name checked against the approvers, while no name is known from the project server:
  a name the server knows (the user of the open shared project, the caller a server behind Cloudflare Access names, the
  signed-in user, a user name typed for the server) signs first, then `project.identity`,
  then the account name or the project's creator. A template opened to be edited is
  signed by no one. `project.undo_steps` are the undo steps kept (200 without a value,
  1 to 10,000, also per project): a new limit applies at the next change and when the
  setting is changed, undo and redo drop no step. `project.recent_projects` are the
  unpinned entries of the list of recent projects (12 without a value, 0 to 100); while
  a settings file cannot be read the list is not shortened. Values outside the range are
  refused when set (also by `import_settings`); in a settings file they are kept within
  the range, with a note, and a whole number written as `50.0` is read as `50`. They
  are settings of the levels below: `set_setting_level --level user --key identity
  --value "J. Doe"` keeps one for every project, and *Settings › General* of the editor
  writes the same file. `project.identity` and `project.recent_projects` are settings of
  this computer: `set_setting` refuses them for the project and `set_project_defaults`
  names them under `skipped` with the reason. `project.identity` is read from the
  settings file of the user alone: a company or workstation file that holds it gets a
  note, and `set_setting_level` refuses it there. The notes of reading the settings files
  are shown by the editor at start.
- **Environment of the user**: `project.handle_size` is the size of the grips of a
  selected item in the flat views and of the control points of the 3D view (7 px without
  a value, 3 to 30), `project.key_point_radius` how near the pointer snaps to a key point
  of the object snap (10 px, 2 to 50) and `project.key_point_time` how long its marker
  stays after the pointer left it (0 ms, 0 to 10,000). `project.selection_color`,
  `project.highlight_color` and `project.new_object_color` (written `#rrggbb`) paint
  what is selected, what is highlighted and the preview of what is placed in the page
  editor, the panel layout and the 3D view in place of the colours of the theme;
  `project.hide_axis_triad` hides the axis triad of the 3D view. They are settings of
  this computer, like `project.recent_projects`: `set_setting_level --level user --key
  handle_size --value 12` keeps one, and *Settings › 2D and 3D environment* of the editor
  writes the same file.
- **Paths, category tree and backup of the user**: `project.projects_folder`,
  `project.templates_folder` and `project.libraries_folder` are the folders the editor's
  dialogs start in: projects (open, Save as, compare, subprojects), templates (project,
  page and structure templates, title blocks) and libraries (parts, macros, symbols, rule
  sets, property libraries). `project.part_categories` is the category tree of the part
  browser: top groups, manufacturers, suppliers, product groups or subgroups, one a line
  or separated by `;`, that the part trees show first, in this order.
  `project.auto_backup` keeps a project file as `<file>.bak` before Save writes over it
  (not project folders or split projects). They are settings of this computer:
  `set_setting_level --level user --key auto_backup --value true` keeps one, and
  *Settings › Paths, categories and backup* of the editor writes the same file.
- **Import of 3D data of the user**: `project.import_tessellation` (`coarse`, `normal`,
  `fine`) sets how finely the curved faces of STEP, IGES, Parasolid and SolidCraft models
  are divided into triangles; `project.import_unit` (`mm`, `cm`, `m`, `in`) is the unit
  of STEP files without a length unit and of STL and OBJ files;
  `project.import_bodies` (`all`, `largest`) keeps every body of a model or only its
  largest one (the parts that do not touch it are left out); `project.import_up_axis`
  (`y`, `z`, `x`) names the axis the file points up and turns the model so that its
  height lies along Y, as the 3D views have it; `y`, the default, keeps it as it is.
  They apply to the 3D models of parts and the STEP models of enclosure packages (ZIP)
  read afterwards; the 3D macros of EDZ archives keep their own geometry. They are
  settings of this computer: `set_setting_level --level user --key import_up_axis
  --value z` keeps one, and *Settings › Import of 3D data* of the editor writes the same
  file.
- **Settings levels**: a setting resolves through the program default, the company, the
  workstation, the user and the project; the most specific level wins. `list_settings`
  lists the settings with their value and the level it comes from (`--level user`),
  `get_setting --key warn_moved` shows the value at each level, `set_setting --key
  warn_moved --value true` sets the project's value and `reset_setting` removes it, so
  the level above counts again. `set_setting_level --level user|workstation|company`
  writes a file of this computer: `settings/user.json` in the data folder of the user,
  `settings/workstation.json` in its local data folder, and for the company the file
  `OPENECRAFT_COMPANY_SETTINGS` names; the editor and the command line read them at
  start, the project never stores them. The settings are `project.warn_moved`
  (a warning per line instead of reconnecting moved devices), `project.reopen_last_project`,
  `project.reopen_last_page` and `project.reopen_dialogs`, which make the editor reopen the
  project of the last session at start, on the page shown last with the dialogs open
  then (only the levels of this computer count for them: no
  project is open yet, and `set_setting` refuses them), and the settings of the user
  above; further ones of the settings dialog follow. `project.min_text_height_floor`,
  `project.min_text_height` and `project.text_clearance` are the limits of the check
  `readability` in mm (0 to 20): the least height of the capitals (1 without a value, below it
  an error), the minimum (1.8 without a value, below it a warning) and the space between the
  texts of two items (0); `check_settings` shows them.
  `upgrade_text_heights` takes over the text sizes of a project made before they were heights
  of the capitals (`open_project` says so). `project.active_representation_types` lists the representation types the project uses, their
  keys separated by commas (`multi_line,single_line`; empty: all): a symbol of another type cannot be
  placed with `place_function` or `move_placement`, and a check reports those already drawn.
  In the browser only the program default and the project count.
- **Workspaces**: the saved workspaces of the editor go to a file with *View ›
  Workspaces › Export workspaces…* and come back on another computer with *Import
  workspaces…* (a name in use gets a number). The command line works on such a file
  without a project: `list_workspaces --path ws.json` lists them with their built-in
  workspace and description, `workspace_save --path ws.json --name PLC --builtin panel
  --description "PLC work"` saves a workspace in the arrangement of a built-in one (also
  over one of the file, its description kept), `copy_workspace`, `delete_workspace`,
  `import_workspaces --workspaces other.json --conflict refuse|rename` and `export_workspaces
  --output out.json --names "PLC, Review"` copy, remove, merge and pick them, and
  `workspace_open --path ws.json --name PLC` hands one to the editor of this computer,
  which opens it at its next start and keeps it as a saved workspace. In the editor,
  `workspace_open` and `workspace_save` are commands of the command line in the status
  bar as well.
- **Item numbers**: every shipped library item has a number by the numbering scheme of
  its kind (trade, area, category, group, connection points, definition, symbol and variant for a
  symbol, `1.10.20.10.2.0.1.A` for the NO contact). `list_numbering_schemes` lists the
  schemes with their segments, `library_items --kind symbol --prefix 1.10` the shipped
  items of a kind with their numbers in number order; a symbol also names its symbol set
  (`set`), as its copies in the other sets share its number. Both run without a project.
  `list_macros` gives the number of every macro of a macro library file (its category
  levels, then its name). The numbers of the shipped items are derived. A symbol or
  function definition of the project keeps a number of its own:
  `set_item_number --kind symbol --key user:relay --number 1.10.10.10.2.10.1.A` gives it
  (an empty `--number` takes it back), `list_item_numbers` lists them. A number that does
  not fit the scheme of its kind, that another item of the kind (or, for a function
  definition, a shipped one) has, or whose connection points segment differs from the
  item's connection points is refused, and the check `item_numbers` reports such a number
  written into the files by hand.
- **Standards**: a project lists its standards in order, and the plot frames, 3D macros,
  page templates and the plot style table are looked up by their key in the first standard
  that has it, down to General (the other library items are General's alone for now).
  `set_standards --order "acme, nfpa"` sets the list (`--kind plot_frame` a list of one kind
  of its own, `--order general` General alone for it), `list_standards` shows it with the
  pinned items and how many items each standard holds, `copy_library_item --kind plot_frame
  --key "Client A3" --standard acme` copies an item into a standard (the key is its name,
  `project` for the plot style table) and `remove_library_item` takes it out again,
  `pin_library_item` keeps an item with a standard of its list whatever stands in front of
  it and `resolve_library_item` tells where a key comes from. An item a standard shadows is
  not edited in the project: the edit is refused. The check `standards` lists the plot frames
  of the pages taken from a standard further down the list than the first that has their
  kind. Names of standards are folder names: letters, digits, `_`, `-` and `.`, in lower case
  (`ACME` becomes `acme`, also in a file); an item is copied only into a standard of its
  kind's list. A project without a list has General alone; one whose standards
  hold items is written in file format 9, which older versions refuse.
- A **project folder** `Name.oecproj` keeps the project as readable files: the file
  `Name.oecproj` (name, file format, project ID, standards), `project.json`, and the
  folders `pages`, `data`, `documents`, `models` and `library` (one file per part, symbol, title block, plot frame, report scheme, macro, property arrangement, function definition, property definition, global replacement table, page template, layer, report form, rule set, labeling scheme and report definition, and one each for the plot style table and the dictionary, in `library/general/<kind>/`; a part in the folder of its manufacturer prefix, named by its part number, `library/general/part/SIE/3RT2015-1BB41.json`). Give a `.oecproj` file as
  `--project` or `path`: every command that changes the project writes the changed files
  at once, so there is nothing to save. `convert_project --format oecproj` writes one,
  `--format oecz` packs it with its `library` files, `--format oec` exports it. A
  `new_project` with a path without extension makes a project folder. `save_project --path` with a new `.oecproj` writes a project of its own with a new project ID. A folder copied by hand keeps the ID of its original: while the original is still where this computer last opened it, `open_project` and a command run with `--project` name the original in `copy_of` with a note (`copy_note`); `new_project_id` gives the folder a project ID of its own, `new_project_id --keep` keeps the ID and ends the note. A moved folder goes on as the same project, and a folder inside a git work tree is never named, since a copy there cannot be told from a clone; the folder this computer opened first counts as the original. An MCP server confined to a folder (`OPENECRAFT_MCP_ROOT`) does not name an original outside it. A save writes a `.gitattributes` and a `.gitignore` into the folder unless they exist: the `.gitignore` leaves out `/journal/`, `/.cache/`, `/.session/`, `/.save/`, `.lock`, `*.tmp`, `/output/` and `/backup.oecz` (`history/` is committed), and the merge driver applies to `project.json`, `pages/`, `data/` and the part files, the dictionary and the order files of the kinds in `library/`; the first save of a folder of an earlier version adds the lines of the part files, the dictionary and the order files (`library/*/part/**/*.json merge=openecraft`, `library/*/dictionary/*.json merge=openecraft`, `library/*/*.order.json merge=openecraft`) to the `.gitattributes` it has and keeps its other lines. A `.gitignore` already in the folder gains those of `/journal/` and `/backup.oecz` it lacks and keeps its other lines; `.cache/` holds a `.gitignore` of its own that leaves out everything in it. A change that adds, changes, renames or removes a library item appends a revision line to `history/<client>/<date>-<copy>-<session>.jsonl` (committed): the item's ID, key and new hash, the hash it replaced (`prev`; for a removal the new hash is `null`), the time (UTC), the author (the setting `project.identity`, else the login name; `--author` for a run), the front end and the command. `<copy>` is a random name of the working copy, kept in this computer's record by project and folder with the number of its last line; the editor writes a segment per session, the command line and MCP one per working copy, day and git branch (`cli-<branch>`, read at every write, so that a server left open follows a `git switch`), so that merges of `history/` never conflict. The item files stay as they are. A new folder of `save_project --path` and of `convert_project` starts without history. `library_history` shows every library item with its hash, changed date (the time of its latest revision with its hash now) and number of revisions, or with `--kind` and `--key` the revisions of one item, in the order of their chain (the previous hashes, then the number within a working copy, the time only between unlinked revisions of two working copies); an item whose hash is that of none of its revisions is named as changed outside the history (by an older version, the merge driver or a hand edit) until its next change links it again, and `check` of a project folder warns of such items and of lines of `history/` that could not be read or come from a newer version, which are skipped. `sync_library --source <folder>` synchronizes the library items from another project folder or a folder holding `library/`: an item matched by ID, else by kind and key, is taken when it is newer in the source (the project's hash is in the chain of the source's revisions) or new; one the project changed later (`older_in_source`), removed (`removed_in_project`) or that changed on both sides (`both_changed`, `no_history` without revisions: the dates of the files) is kept and listed with both dates, and one the source removed (`removed_in_source`) is kept. `--take <kind>:<key>,…` takes (or removes) those despite their case, `--dry_run` changes nothing. An item pinned by `pin_library_revision` is listed as `pinned` and never replaced or removed, and a `--take` of it is refused. The save of a take writes the source's revisions of the item that the project's history lacks, then one revision of the command `sync_library`; an item matched by key keeps the project's ID. The editor's MCP endpoint offers `library_history` and `sync_library` for a project folder too. `apply_library_files` reads every library file of the project folder and applies those another program changed, added or removed since the project read them (a text editor, a copy, a `git checkout`) as one undo step `library_files`: the answer lists the items in `applied` (`<kind>:<key>`) and in `invalid` a message for every file that is no library item of its folder or that the project cannot read, which stays in the folder as it is. The editor looks every 2 seconds and has the command *Check library files*; the editor's MCP endpoint offers `apply_library_files` too. Limits: the files
  of one change are written one after the other and not journaled across files yet (a
  crash in between can leave a mix, unlike a split project).
- **Integrity and backups of a project folder:** every write records the hashes of the
  files in `journal/folded.json` (kept out of git, as is `journal/history.lock`, held while a revision line is written; a lock older than 30 s was left by a program that stopped and is taken over, which the answer names in its `warning`). `open_project` checks the files that
  differ from them: a file git merged as text with both versions in it, or one that is
  no valid JSON, is named and the project is not opened. So is an item a merge with a
  branch of an earlier version left in two places with different content: a labeling
  scheme in `project.json`, a rule set in `data/electrical.json`, a report form or a report definition in
  `data/forms.json`, beside its file in `library/general/<kind>/`. The message names both
  files; remove the copy in the record or make it match the file, then commit. When files changed since this
  app last wrote the folder (a merge, a pull), the answer of `open_project`, of
  `save_project` that read them in and of a command run with `--project` lists them
  (`changed_files`) and holds the data check of `check_project_data` (`data_check`: ids,
  references, options, subprojects, without the other checks; nothing is written); they
  are listed on every open until the folder is written again. `--repair` renumbers ids
  used twice. Before the first change of a day the folder gets one backup of its project
  files, `backup.oecz`, replaced at the first change of a later day; the backup taken when
  another version (an upgrade or a step back) or the first version with backups changes
  the project is kept for seven days. A folder larger than 1 GB gets no backup. It opens
  like any archive (`open_project`). The published builds (built with a build ID, `OPENECRAFT_BUILD_ID`) also keep the project as read in `.cache/` (a file per user) when they open a folder to edit it and when they write it whole (`save_project` of the command line, a conversion in place), so that the next open of a folder left unchanged since is faster. The editor keeps it beside its window, so that neither the open nor a change waits for it: after the changes written to the folder at most once a minute and when it closes, always the project as the files hold it, never a change not written yet; it also reads a folder beside its window. The first open after a git checkout or pull, or after changes the editor did not keep, reads only the files changed since (all files but the pages when one of the other files changed) and keeps them again. The open of an older format and a tool that only reads a folder (the project management, `show_file`, `find_device`, a project read from a folder for a comparison, a project template or a subproject, a conversion into another file) keep none; an export runs on the open project, whose open keeps one. The cache files of other users not written for 30 days are removed. That folder may be deleted at any time and never goes into an archive or backup.
- **History of a project folder:** `project_history` lists the operations kept in
  `history/` in the order they were made, each change with its time (UTC), client,
  session, front end, author, command and operations (a small operation whole, a
  created, deleted or replaced object by its kind and the IDs it touches). The author is
  the setting `project.identity` of the editor, else the login name, or `--author` of a
  run; changes made before the version that keeps it have none. `--object <id>`,
  `--client`, `--session`, `--author`, `--front_end`, `--command`, `--since` and `--until` (UTC,
  `2026-12-03` or `2026-12-03T14:05`, the end included) filter it; `--limit` gives the
  latest changes that match (200, `0` for all), `matched` how many matched. `broken`
  names the segments that are missing, were changed after another followed them or
  cannot be read, and `check` warns of them. The editor's MCP endpoint offers it too.
- **Project maintenance:** `compress_project` lists what the project no longer uses:
  parts nothing names, structure identifiers and page codes nothing uses, dictionary
  entries of texts that are gone, property arrangements nothing takes and property values
  no definition explains (also those of a newer version and of removed properties); `--dry_run false` removes them in one undo step, and `--parts`,
  `--structure`, `--translations`, `--schemes` and `--unknown false` leave a kind out. What
  the pages of a revision show stays and is listed (`kept_for_revisions`).
  `remove_resolved_state` drops the accepted check messages that no finding of the
  built-in checks matches any more (those of checks switched off or of plugins stay).
  `reorganize_project` keeps a copy of a project folder beside it
  (`<folder>.reorganized-<date>.bak`), writes every file again in the current layout and
  format, removes the files of pages and records the project no longer has and runs the
  data check of `check_project_data`. In the editor: Project data › Project maintenance.
- A **split project** keeps the project as many small files for version control (git):
  the index `<name>.oecp` with a folder `pages` (one file per page, and a second one,
  `<id>.graphics.json`, for the lines, shapes, dimensions and pictures and the document
  of a document page, once the page has any), `data` (one file per device, part … and per area of the project-wide data; the files of a kind other than the parts
  are spread over 16 folders, so that none grows too large; cables and harnesses in files by ranges of 16 IDs,
  `data/cables/0.16-31.json`, which hold few cables while every kind takes its IDs from one counter, and one larger than 64 KB in a file of its own; a part in the folder of its manufacturer prefix, named by its part number, `data/parts/SIE/3RT2015-1BB41.json`: the file holds the exact number, the name is ASCII: every character other than letters, digits and a few signs is written as `%` and two hex digits per byte, and a number with lower-case letters gets a short hash in its name, so that two numbers that differ only in case get two files) and `files` (embedded
  documents and images as plain files) next to it. It holds the same project as the
  `.oec` file: `convert_project --path plant.oec --format oecp` writes
  `plant/plant.oecp`, `--format oec` or `--format oecz` convert back, and `--project
  plant/plant.oecp` works on it like on a project file – a change rewrites only the
  files it concerns. Every file is JSON with one property per line (a point stays on
  one line) and depends only on the content of the project, so saving an unchanged project changes nothing. The first save or commit after
  opening a project folder or split project of an earlier version writes every file
  again in this form, and earlier versions cannot open the result: upgrade every copy
  at once, for example in one commit on the main branch. A split project needs a
  folder of its own; other files in it (a README, `.gitattributes`) are left alone. A
  folder that has no index but already holds JSON files in `pages`, `data` or `files`
  is refused: they are someone else's and would be replaced or removed.
- Saving a large split project costs what changed, not what the project holds: only
  the pages and data that differ from the last save are written (a project of 500
  pages and 20 000 devices saves a changed page in well under a second). A save is
  one step: the changed files are written next to the old ones, a journal
  (`.oecp-save`) names them, and only then they take their places; after a crash the
  project is as it was before the save, or the next access finishes it.
- **Git** needs two things for a split project. The `.gitattributes` that saving writes
  into the folder (unless there is one) keeps git from converting line ends, which
  would change every file and damage the embedded ones; a `.gitignore` written with it
  leaves out the journal and the temporary files of a save in progress. And the merge driver merges
  the JSON files record by record, so that changes to different symbols of a page, or
  to different fields of one, or to different cables of one file, do not conflict; set it up once per clone:

  ```bash
  git config merge.openecraft.name "OpenECraft split project"
  git config merge.openecraft.driver "openecraft-cli merge_project_file --base %O --ours %A --theirs %B --name %P"
  ```

  Where both sides changed the same value, the file keeps the value of the current
  branch, the command names the places and git marks the file as conflicted: open the
  project, set what is right and `git add` the file. The first lines drawn on one page
  on two branches are such a conflict: each adds the page's `<id>.graphics.json`. Without the driver git merges
  the files as text, line by line: changes on lines apart merge without a word, also
  when together they are wrong (two objects with the same id), and changes on the same
  or neighbouring lines leave both versions in the file; such a file is named when the
  project is opened: take one version (`git checkout --ours` or `--theirs`) and set
  up the driver.
  Two working copies of a project folder or split project that took the same client
  number before either pushed clash: the driver fails on its client file
  (`data/clients/<n>.json`), names both computers and `resolve_client_clash`, which a copy
  of one of the two branches runs; a client file git merged as text (without the driver)
  is named with the same advice when the project is opened.
  Run it before the merge, after `git fetch` (`git merge --abort` first if one started;
  it refuses while a merge, rebase, cherry-pick, squash merge or revert is under way
  or files are not merged yet):
  `openecraft-cli --project P.oecproj resolve_client_clash --theirs origin/main`
  (default: the upstream branch) gives this copy a new client number and renumbers its
  objects and custom properties that were not pushed, with every reference to them, also
  the page ids of connector exports and the objects of accepted check messages; texts and
  property values stay as they are, and the result lists the ids that changed. Commit the
  changed files and merge again with a merge, not a rebase (`git pull --no-rebase`): a
  rebase replays the commits from before the renumbering. Pushed means what the merge
  base with the revision given has: objects pushed only to another branch are renumbered
  too, so resolve against the branch the copy shares before others build on it. A
  subproject taken out with ids to renumber has to be inserted first. The number given up
  is recorded on the computer: an editor or MCP session still open on the project folder
  stops saving at its next save, and edits made there after the resolve are lost: close
  it before resolving, or open the project there again. Split projects share one key in
  that record, so their open sessions are not stopped: close them first. Limits: all
  programs on the computer have to be of this version (an older one writes the record
  without the numbers given up); the command has to run with the record the copy was
  edited with (not from WSL or another account for an editor on Windows), otherwise it
  names the two computers instead of resolving; other clones of the project on this
  computer take a number of their own when they are opened next (one number per open
  session is left to a later pull request of 3.28).
- **File tools** for files edited by hand or by an agent, on the command line and over
  MCP: `fmt` writes every file of a project folder or split project (`--path`: the index,
  `pages/`, `data/` and `library/`), or the files of `--files` (separated by `;`), in the
  form the editor writes them without changing what they hold: one property per line and,
  in the files the merge driver reads by their type (pages, devices, cables, ...), the keys
  in the writer's order and the values at their default left out; other files keep the
  order of their keys. Running it again changes nothing; `--check` writes nothing, lists
  the files that are not in this form and fails if there are any. A typed file that does
  not read as its type (a value of another kind, for example) is listed
  (`not_typed`) and left as it is, and `--check` fails on it. `fmt` takes only the files
  of a project of this version: open a project of an older version with the editor or the
  command line and save it once first. `show_file` prints a file of a project with the
  name after every object ID (device and cable tag, page name, wire number, structure
  identifier), `find_device` the file, the line and the record of a device by its full
  tag (`=PLANT+CAB1-K1`) or of every device of a name (`-K1`). `check_files` checks the
  files of a project (`--path`) and names each problem with its file and line
  (`file:line: message (kind)`): files that do not parse, hold both sides of a merge
  conflict, start with a byte order mark or are not of the form the reader takes (an
  order that is no list of texts, for example), a key written twice in an object, a save
  of a split project that was stopped, and a project that does not open from them, named
  at its index (`parse`),
  IDs that are no whole number of a client and a counter (also IDs written as a text of digits),
  pages without an ID and keys of a group file that do not name their record
  (`malformed_id`), IDs used more than once and a record key written twice in a map or group
  file (`duplicate_id`), references to sections, enclosures, panel items, building levels,
  structure identifier rows, pages and records the files do not have
  (`missing_object`), IDs of a client number without its file in `data/clients/`
  (`client_without_file`) and records in another file than the one their key or ID
  names (`wrong_file`). It fails if there are any, with the findings as JSON on the last
  line (`file`, `line`, `problem`, `message`), and, like `fmt`, takes the files of a
  project of this version; a manifest or an index that does not parse is named before
  its version is read. The parts and symbols of a project folder's library are only
  parsed. While a file does not parse, IDs used more than once in different files are not
  checked, and
  neither are they while a problem it names keeps the project from opening; while the
  manifest or the index does not parse, or for a project of an older version, only the
  files that do not parse are named: run it again after fixing them. IDs are checked where
  the project's own objects are: not in the properties, nor in the records importers keep
  in the form of their source (`data/import_sources/`, `source_data`), nor where a kind
  of object has IDs that are texts (checks, rules). A finding has no column: in a file
  written on one line all findings are at line 1, and the same finding twice on a line
  is named once. Checking the files against their schemas and a pre-commit
  hook come later. `file_schemas` writes a JSON Schema (draft 2020-12) for each kind of
  file into a folder (`--path`), `<kind>.schema.json`: the frame of the file (the one key
  of a map file, the ID keys of a group file, the envelope of a library item) around the
  record, learnt from the demo and every example project; an editor checks and completes a
  file with it. The agent skill set holds them in `skill/schemas/`. The values of the
  property rows are described by the built-in property definitions: each by its ID with its
  key, type, choices and unit. `--project` instead of `--path` writes the schemas of a
  project, with its own property definitions too, into its `.cache/schemas/`, and a
  `.vscode/settings.json` that gives each file its schema if the folder has none.

  ```bash
  openecraft-cli fmt --path plant --check
  openecraft-cli show_file --path plant/pages/12.json
  openecraft-cli find_device --path plant --tag -K1
  openecraft-cli check_files --path plant
  openecraft-cli file_schemas --path schemas
  openecraft-cli file_schemas --project plant
  ```

- **Ids of new objects.** Every computer that edits a split project or project folder
  creates its objects under a client number of its own, so two people who add objects
  on their branches do not give them the same ids. The number is picked at random among
  the unused ones of 1 to 63 the first time a computer edits the project and is
  registered in `data/clients/<n>.json` with an ID made from a random ID of the computer
  and the project, so a new clone on the same computer takes it again. The counter of
  the ids of a working copy is not part of the project files: each computer keeps it in
  `computer.json` in its local data folder (on Windows `%LOCALAPPDATA%`, which a roaming
  profile does not take along), which the editor and the command line share, so an id
  is not given twice after a branch switch or an undo either. Where that file cannot be
  written (no data folder, a browser that keeps no storage), a run takes an unused
  number for itself and registers none.
  - Two computers that picked the same number before either pushed (about 1 in 63 for
    two copies) clash in a merge: the merge driver fails on `data/clients/<n>.json` and
    names `resolve_client_clash`, which renumbers the local copy before the merge (see
    the merge driver above).
  - Two copies of one project edited at the same time on one computer (two clones or
    worktrees open in two editors, or the editor and an MCP session) share its number
    and can give the same ids. Run `openecraft-cli -p plant/plant.oecp check_project_data`
    after merging them: it reports ids used more than once and `--repair` renumbers
    them.
  - Only the session that edits a project takes a number; reading one (the comparison,
    a template, the project database) does not. A project made from a template counts
    on as client 0 until it is saved as a project folder or split project; then it takes
    the computer's number like any working copy. A single project file stays client 0.
- **Changes of another program while the project is open** (a `git pull`, a second
  editor): saving writes only the files this side changed and keeps the others; the
  editor and an MCP session then read the project again, so that it shows both. A
  file changed on both sides is not overwritten: the save fails and names the files.
  Save under another name, or open the project again and repeat the changes. The
  editor keeps the undo steps (undo does not take back what the other program
  changed) and remembers the files between runs, so a pull made while it was closed
  is treated the same way.
- Parameters are `--name value` (also `--name=value`, or all at once with `--json '{…}'`);
  lists as `--ids 3,4` and points as `--points "0,0 40,0"`; lists of codes, tags or
  languages are separated by commas or blanks. Values outside their range are refused
  with the allowed range, not clamped, and a command that fails leaves the project
  unchanged. Numbers in answers are rounded to the precision they are stored with.
- A command that changes the project takes the parameter `start_revision` (`--start_revision true`):
  when the change would edit released pages, the next revision is started in the same step (it
  keeps what the released pages look like, as a draft; only the pages the refusal names are
  unlocked) and the command runs again, one undo step. Without it the command is refused with
  the names of the pages and the parameter. Pages a subproject holds are never unlocked.
- Parameters renamed since earlier versions are still taken under their old names:
  `rename_device` `old` / `new` (now `tag` / `new_tag`), `rename` of `set_potential`,
  `set_fluid_group` and `set_pct_loop` (now `new_name`), `replace_text` `text` / `with`
  (now `find` / `replace`).
- Parts server: `--server` / `--token`, the `OPENECRAFT_SERVER` / `OPENECRAFT_TOKEN`
  environment variables or the `parts_connect` tool (also with `user` / `password`);
  default the public parts server `https://parts-server.openecraft.org`
  ([public parts server](parts-server.md#public-parts-server)), for reading only: changes
  (`parts_import`, `parts_save`, `parts_attach`, …) go only to a server named with
  `--server`, `OPENECRAFT_SERVER` or `parts_connect` / `parts_sign_in_access` with its `url`, so that a company's
  parts file never ends up on the public server by mistake. Sign-in data (`--token`,
  `parts_connect` with `user` or `token`) go there only too. `parts_connect` with `kind: Eplan` reads the EPLAN
  Data Portal instead (the token is the personal access token; searching, `parts_get`,
  `parts_file` and `parts_check_updates` only). The data portal tools search with facets
  (`parts_search`), manage catalogs, files, favorites and users (`parts_catalog_save`,
  `parts_attach`, `parts_favorites`, `parts_user_save`, …), compare the project parts
  with the server (`parts_check_updates`) and share the company's forms
  (`parts_company_forms` (`publish`)). Behind Cloudflare Access,
  `parts_sign_in_access` signs in with the web browser and saves the sign-in for the
  Windows user, which later requests use; `parts_sign_out_access` removes it.
- Help and messages follow `--lang` or the system language; the MCP server answers in
  English unless `--lang` is given.

- `OPENECRAFT_MCP_ROOT` is the folder the files of the MCP tools must be in (`path`,
  `output`, `folder`, `database`, `target` and template files); default the working
  folder of the server, `*` allows every folder. An agent misled by text it reads (a
  project, a part, a web page) cannot read or overwrite files elsewhere, such as other
  projects or plugin folders. Relative paths are in `OPENECRAFT_MCP_ROOT`, also when the
  client starts the server in a folder of its own (Claude Desktop); the instructions of
  the server name the folder to the agent.
- `OPENECRAFT_MCP_TOOLS` chooses the tools the MCP server offers. By default it offers
  the core tools for schematics (`core`, about 50: projects, pages, symbols, wires,
  cables, parts, check, reports, exports; about 30 kB) and reaches the others (all of
  them together describe themselves in about 260 kB) through three tools of its own:
  `find_tools` (names, or the tools whose name or description has the words of a
  query), `describe_tool` (description and parameters) and `call_tool` (calls any tool
  by its name). Names separated by commas choose other tools, `parts_*` all tools
  starting with `parts_`, `*` all of them (e.g. `core,panel*,parts_*`). Naming tools
  restricts the server to them: `find_tools`, `describe_tool` and `call_tool` then
  find, describe and call only the named tools. The server speaks the stateless MCP
  revision `2026-07-28` (`server/discover`, no handshake) and the handshake revisions
  `2025-11-25`, `2025-06-18`, `2025-03-26` and `2024-11-05`.
- Every tool of the MCP server has a title (its name as words) and annotations, by which
  a client decides whether to ask its user before a call: `readOnlyHint` for a tool that
  changes nothing of the project (`list_…`, `get_…`, `check`, `parts_search` and others),
  `destructiveHint` for one that may change, replace or remove what is there (a tool
  that can write a file is one of them), `openWorldHint` for one that reaches the parts
  server, Autodesk Vault or the program of an external plugin.
- Without a parts server `parts_search` and `parts_get` use the parts of the project and
  the built-in catalog (`parts_search --local` always), and `assign_part` names similar
  parts for a number it does not know. A search with words in a project folder goes
  through the search cache `.cache/parts-index.json`, which it makes or brings up to date
  (with a `.cache/.gitignore`): the only files it writes, no part of the project and
  rebuilt from the part files when missing.
- `check_parts --path` checks parts with the quality gate of the parts server: a parts
  folder (one file per part below `parts/`, as a project folder writes its parts) or a
  catalog file in the form of the bundled catalogs. Errors are files that are no part
  (`read`), named or written otherwise than a project writes them (`file_name`,
  `canonical`), a picture or 3D model inside a part file instead of beside it (`beside`),
  a part file in the place of a 3D model (`clash`), a variant entry that does not read or an ID used twice (`variant`), files that belong to no part
  (`stray`), parts the parts server would refuse (`part`) and part numbers given twice or
  in another case (`duplicate`, `number_case`); it fails if there are any, with the
  findings as JSON on the last line. Warnings are values that do not fit together, a
  current far above power over voltage (`current_power`). `--check` shows the findings of
  one check alone. A missing licence is an error only with `--shared true`, for parts
  meant for the shared parts of OpenECraft.
- `new_project --path` does not replace an existing file unless `overwrite` is given.
  `search_projects` searches the current folder unless a database or folder is given.
- **Simulation**: `simulate` plays steps (`--steps "press -S3; wait 0.5; expect -M1 forward"`)
  or a scenario of the project (`--scenario`) on the circuit at rest and answers with
  what the expectations found and the state of the devices; `simulation_step` goes on
  from where the call before ended ([circuit simulation](features/simulation.md)).
- **Lighting**: `set_room_lighting` gives a room its use, `arrange_luminaires` the field
  of luminaires that reaches what the use asks for, `calculate_lighting` the illuminance,
  `add_furniture` and `add_task_area` put furniture and task areas into a room,
  `add_observer` an observer whose glare is rated (UGR), `add_escape_route` an escape
  route, which `calculate_emergency_lighting` calculates with the rest of the emergency
  lighting, `calculate_daylight` the daylight factor of the rooms through their windows,
  whose glass `set_glazing` sets, `calculate_with_daylight` the rooms with their
  luminaires and the daylight together at the illuminance outside `set_daylight` sets,
  `calculate_daylight_at_moment` the rooms under the sun and the sky of the moment
  `set_daylight` sets, with the blinds `set_blind` gives the windows,
  `sun_position` tells where the sun stands, and `calculate_daylight_year` gives the
  daylight autonomy and the hours of sun of the rooms over the year of weather that
  `import_weather` reads from a weather file (EPW) or `set_weather` makes up;
  `report --kind lighting` lists the rooms and `export --format lighting_report_pdf`
  writes a page per room with the map; `export --format lighting_stf` and
  `--format lighting_ifc` write the rooms and their luminaires for DIALux and Relux
  ([lighting calculation](features/lighting.md)).
- **Reference drawings**: `add_reference_drawing --path ../architect/ground.dwg --page 3`
  puts a DXF or DWG of another trade under a page (`--building`, `--level`: under a
  level), linked to the file and kept as an embedded copy; `reload_reference_drawings`
  (`--changed`: only those whose file changed) reads the linked files again,
  `set_reference_drawing` moves, scales and turns one and switches its layers. `export
  --format dxf --options "reference=ground"` writes the page in the coordinates of that
  drawing ([reference drawings](features/data-exchange.md#output--data-exchange)).
- **Revision marks per export**: `export --format pdf --options "since=A"` marks the
  changes since revision A in this file only, `style=Red` draws them in that revision
  style of the project; an empty value (`since=`, `style=`) takes the last released
  revision or the built-in style. The PDF, SVG, PNG, HTML, DXF and DWG exports take both;
  without them an export follows the choice of the project (`set_revision_marking`),
  which stays as it is ([revisions](features/revisions-and-review.md)).
- **Report blocks by structure level**: `list_report_tree` shows the report blocks as a
  tree by function and location with their pages, fixed pages output from another
  project marked `frozen`; `update_report_level --function A1` generates the pages of
  the blocks at `=A1` and below it (`=A1.P2`, not `=A10`) again, `--location CAB1`
  narrows the level, and the other blocks and fixed pages stay as they are;
  `delete_report_level` deletes the blocks of a level with the pages they generated.
  Each is one undo step.

The MCP server is `openecraft-cli` of the packages: on Windows the setup component
*Command line and MCP server* (installation type *Full*, not part of *Editor*), in
`%LOCALAPPDATA%\Programs\OpenECraft\` (or `C:\Program Files\OpenECraft\` for all
users); on macOS `/Applications/OpenECraft.app/Contents/MacOS/openecraft-cli`; on Linux
`/usr/bin/openecraft-cli` (deb, rpm), `~/.local/bin` (tar.gz), `<AppImage> cli`,
`flatpak run --command=openecraft-cli io.github.nilres.OpenECraft` or `openecraft.cli`
(snap). Register it with an agent, e.g. Claude Code (started in the folder of the
projects):

```bash
claude mcp add openecraft -- /path/to/openecraft-cli mcp
claude mcp add --scope user -e OPENECRAFT_MCP_ROOT=/home/me/projects openecraft -- openecraft-cli mcp
```

or in the `mcpServers` configuration of other clients (Claude Desktop:
`claude_desktop_config.json` in `%APPDATA%\Claude\`, `~/Library/Application Support/Claude/`
or `~/.config/Claude/`; Cursor: `~/.cursor/mcp.json`; VS Code: `.vscode/mcp.json` with
`servers` instead of `mcpServers`):

```json
{ "mcpServers": { "openecraft": { "command": "openecraft-cli", "args": ["mcp"],
    "env": { "OPENECRAFT_MCP_ROOT": "/home/me/projects" } } } }
```

Without an installation the server comes as an MCP bundle of the release
(`OpenECraft-MCP-<version>-windows-x86_64.mcpb`, `-linux-x86_64.mcpb`,
`-macos-universal.mcpb`): Claude Desktop and other clients that know the format install
it with a double click and ask for the project folder (`OPENECRAFT_MCP_ROOT`) and the
tools (`OPENECRAFT_MCP_TOOLS`). Every release enters these bundles in the official MCP
Registry as `io.github.nilres/openecraft`.

The server also offers the prompts of the plugins (`prompts/list`, `prompts/get`; on the
command line `list_prompts` and `get_prompt`): frequent tasks such as `review_project`,
`fix_errors`, `explain_page` and `draw_circuit`, written for the project.

An agent can also work on the project open in the editor instead of a file: *Settings ›
AI assistant › Let AI agents use the open project* starts an MCP endpoint of the editor
on this computer (`http://127.0.0.1:8767/mcp`, only for requests with its token; the
settings show the lines below with the address and the token filled in). Changes of the
agent wait in the *AI assistant* pane until you allow them, unless *Changes of agents
run without asking* is on; each is one undo step. The editor offers the tools
of the project, here and to its built-in *AI assistant*, also `undo` and `redo` of the agent's
own steps in the editor's history (never over a step of the user or an edit still open), `assign_part` (parts of the project
and the built-in catalog), `table_get`, `project_info`, `set_project_info` and
`add_title_block_image`, and `batch`, one undo step of the agent that waits until the commands in it are allowed (with `dry_run` it changes nothing, needs no approval and answers with the changes the commands would make), and `run_code`, a program of the agent as one undo step, which waits for the user each time, with `dry_run` too; it reads and writes no files for the agent. It also steers the editor:
`open_page` opens a page by name, by device (the page of its main function) or by position,
`close_page` closes the tab of a page (by default the page shown; `others` closes every other tab
instead, the last tab stays open), `save_project` saves the project to its own file as *File › Save*
does once you allow it (a project without a file you save first with *Save as*),
`set_selection` selects items or the functions of a device on it instead of the selection (nothing: none), `get_selection` and `show_items`
tell and show what the user looks at, and `preview` draws the page as SVG with the options
`black_white`, `centre_view` (around the selection), `invisible_objects` (layers that are not
printed) and `cross_references` (`false` leaves them out); the server on a project file offers
`preview` too, with `page`. The tools it leaves to the
server on a project file (`new_project`, `open_project`, the `parts_…` and
`vault_…` tools and those that read files) are named by `find_tools` and `describe_tool` with
why: the project is opened in the editor. `mcp --attach` passes the messages of
an agent that starts a program (Claude Desktop) on to the editor;
`OPENECRAFT_EDITOR_URL` and `OPENECRAFT_EDITOR_TOKEN` can replace its options.

```bash
claude mcp add --transport http openecraft http://127.0.0.1:8767/mcp --header "Authorization: Bearer <token>"
openecraft-cli mcp --attach http://127.0.0.1:8767/mcp --token <token>
```

The agent can read and write any file the server process can access; start it in a
working directory (and with a parts server token) you are fine with the agent using.
[Let an AI agent draw your schematic](launch/ai/README.md) has a worked example with
its transcript, example prompts and the setup of more clients.

## Error codes and the log file

A command that fails names the kind of its error with a code, for scripts and agents; the
message stays as it was and follows the language, the code is not translated. The command
line ends with the exit status of the code (the message on stderr as before), the MCP
server gives the code in the structured content of the failed tool call
(`"structuredContent": {"code": "not_found", "message": "…"}`, beside the text), and a
plugin names it in its answer (`"code"`, see [plugins](plugins.md#protocol)).

| Code | Exit status | Meaning |
| --- | --- | --- |
| `failed` | 1 | any other error |
| `locked` | 10 | released, protected or generated pages and objects, a page locked by another user |
| `name_conflict` | 11 | the name is taken |
| `not_found` | 12 | no object, item, command or tool of that name or id, or an unknown parameter or value of one |
| `refused` | 13 | not allowed: the rights of the user (a server answered 401 or 403), a file outside the folder of the MCP server, a change in the editor's *Ask* mode, a call the user of the editor did not allow |
| `out_of_range` | 14 | a value outside its range |
| `needs_upgrade` | 15 | the file or plugin was written for a newer version |
| `cancelled` | 16 | stopped before it was done: a plugin that did not answer in time, a request the user of the editor stopped |
| `conflict` | 17 | the change makes a message of a kind the check scheme sets to prevent errors (`set_message_type`) |

`OPENECRAFT_LOG` names a log file of the command line and the MCP server: it gets the
name and code of every failed command and the panics (failed debug asserts too), one line
each with the time (UTC), level, module and message. `OPENECRAFT_TRACE` adds the traces of
the modules of OpenECraft it lists, separated by commas (`tools`: every tool call with the
names of its parameters and the message of a failure, `session`: projects opened, `mcp`:
the messages; `*` all of them). The traces name parameters, not their values, but the
message of an error may repeat a value it refuses; other crates (such as the HTTP client,
which would write tokens) are never traced. A log file of 10 MB is moved to `<file>.old`
(replacing the one before) and started again.

```bash
OPENECRAFT_LOG=cli.log OPENECRAFT_TRACE=tools,session openecraft-cli -p pump.oec rename_device --tag -K9 --new_tag -K10
echo $?   # 12: not_found
```

## Plugins

Plugins add commands, checks, reports and exports to the editor (*Plugins* tab: *Plugin
commands* lists every command by plugin with a search, the star pins one to the tab; *Check*
tab), the command line and the MCP server at the same time. Built-in plugins are Rust
code in `crates/openecraft-api`; external plugins are programs in any language that
answer JSON requests on stdin / stdout:

```bash
OPENECRAFT_PLUGINS=examples/plugins openecraft-cli -p pump.oec plugins
openecraft-cli --plugins examples/plugins -p pump.oec report --kind page_notes
```

See [docs/plugins.md](plugins.md) for the API and the protocol.
