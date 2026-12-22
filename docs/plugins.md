# Plugins

OpenECraft is extended through the `openecraft-api` crate. A plugin adds

| Extension | What it is | Editor | Command line / MCP |
| --- | --- | --- | --- |
| Command | function on the project with typed parameters, returns JSON | *Plugin commands* pane (*Plugins* tab: every command by plugin with a search; favorites, in the order *Move up* / *Move down* in the pane give them, recently used commands and a menu per external plugin on the tab; a form for the parameters, whose required `page`, `id` and `ids` the page shown and its selection fill in; the properties of a symbol show its item id) and the command search | a command / tool of its own |
| Check | adds issues to the project check | *Messages* pane | `check` |
| Report | table generated from the project, or one that depends on the project (`reg.report_source(…)`), or a code step of report definitions (`reg.report_step(…)`) | *Reports* pane, report pages and report blocks | `report --kind <name>` |
| Exporter | file generated from the project | *File › Export* | `export --format <name>` |
| Importer | project file of another program, read as a new project | *File › Import › Import project of another program…* and *File › Open* | `import_project` |
| Merger | file of another system whose records are imported into the open project, shown as a proposal first | *File › Import › Import into open project* | `import_into` |
| Prompt | task for an AI assistant, written from the project and its parameters | `/name` in the *AI assistant* pane | `list_prompts`, `get_prompt`; MCP `prompts/list`, `prompts/get` |
| Ribbon button | button with a title in a group that starts a command of the same plugin (`Registry::ribbon_button`) | *Plugins* tab | listed by `plugins` |

An importer reads the bytes of a file and answers with a project of its own and, in
sentences, what the file holds and the project does not (`Registry::importer`, with the
file extensions it reads); the front ends choose it by the extension of the file. The
parameters of an importer (`Registry::importer_with`) are what the user may choose: the
editor asks for them before the import, the command line takes them as `--options`. An
importer can also say what to know about a file before it is imported
(`Registry::notes`): the editor shows these sentences above the parameters, the command
line with `import_project --inspect`. The built-in plugin `project_imports` reads the
projects of Elektroplanung (`.epr`) and the project exports of EPLAN (`.epj`); for `.epr` it
also names the sheets that do not fit their page.

A merger (`Registry::merger`) reads a file of another system into records (`interchange::Incoming`: the system, and per record its foreign ID, its key and its fields) and never writes. The host matches each record to an object of the open project, first by the foreign key of the system, then by its key (the device tag), else it is new; a record that matches in more than one way is listed as ambiguous, never guessed. `import_into` shows the proposal (added, changed with the old and the new value, unchanged, ambiguous) and with `dry_run` false makes it one undo step that also records the foreign keys of the new objects. The built-in plugin `project_imports` has `device_list`, a device list as CSV (columns `tag`, `id`, `description`, `part`). An import scheme of the project (`set_import_scheme`, `list_import_schemes`, `remove_import_scheme`; *Import scheme* in the preview) reads a file whose columns have other names: the column of the key, of the foreign ID and of each field, each with a conversion, an expression of the format language over the column's `value` (`upper(trim(value))`, `"-" & value`, `regex_replace(value, "^=A1", "")`; an empty value stays empty; steps of older versions such as `trim|upper|prefix:-` are converted into the expression when the scheme is read; a field whose conversion cannot be read or fails is listed with the status `invalid` and its `error` and left out, a key or ID column with such a conversion stops the import), and what happens to an object with a key of the system that the file no longer names (`leave`; `mark`: listed; `delete`: proposed for deletion, done only when chosen); `import_into` takes it as `scheme`. A merger keeps every column of a record as the file names it in `source`, which a scheme reads. The same rows describe two built-in imports that are no mergers: `import_integration` (ERP, PDM, PLM) answers with them in `rows` (a record that matches nothing is ambiguous) and remembers the document numbers of the pages it changes as foreign keys of the connector, so that a page renamed since is found by its number; `import_automationml` with `dry_run` answers with a proposal whose `whole` is true (it is applied as a whole: stations, bus systems, modules) and remembers the ID of each module as foreign key of the system `automationml`, so that a card whose device tag changed is found again. A project has an ID of its own (`ProjectInfo::id`, given to every new project; a project of an older version has none): the GUID of an object in exchange files is derived from it and the object's id (`objectid::guid`, `Project::guid`), so it stays when the object is renamed, and the import finds the object by it without storing a key (`objectid::object_of_guid`), also when it was deleted since (listed as ambiguous). A project folder has the ID of its project (a folder of an older version, whose project has another ID, leaves the project its own, so that exchange files written before keep their GUIDs); *Save as…* to another file, *Copy project* and *New project ID* give the project a new ID, so that the GUIDs of the copy are not those of the original, while a clone, a backup or a working copy keeps them. The system of these IDs is `openecraft` (`interchange::OWN`): the exporter `device_list` writes the device list with them by default (`system` names another system whose keys the file gets, also in an export profile), so that a list edited elsewhere comes back through the merger `device_list` with the system `openecraft`; the AutomationML export gives each module the GUID of its device.

A prompt (`Registry::prompt`) is a frequent task for an AI assistant: its text, for the
model and in English, is written from the project and the parameters the user gives.
The built-in plugin `assistant_prompts` has `review_project`, `fix_errors`,
`explain_page`, `draw_circuit` and `suggest_parts`.

Names are snake_case and unique among all plugins; commands must not take the name of
a built-in tool. Changes a command makes to the project are one undo step: every
front end runs a command as a transaction of the project's operation log (with the
command's name and the front end), a command that fails changes nothing, and the
fixups that follow it (devices following structure boxes and regions, cable glands) are part of
the same step. An external plugin's returned project is recorded as the difference to
the project it was given. A change that cannot be made one undo step (it does not fit the
project as last committed) is refused: the command fails and the project stays as it was. Commands of any plugin can
run as a batch (the tool `batch`, `Plugins::run_batch`): one step for all of them, with the analysis,
the report pages that follow and the writing of a project folder once at the end; when one fails
the whole batch is taken back and the error names its step, counted from 0. With `dry_run`
(`output::preview_batch`) the commands run on a copy with a history of its own: the project and
its history stay as they were, and the answer lists the changes of every object (`changes`) and the
typed ops of the step (`ops`, `output::ops_json`); beyond `output::PREVIEW_LIMIT` it gives the counts only.

A Rust plugin can register a command with `reg.command_ctx(name, help, params, body)`
instead of `reg.command(…)`: the body gets a `Ctx` (`project`, `set`, `create`,
`delete`, `edit`) instead of a `&mut Project`, and what it changes is recorded as typed
operations, so undo and redo keep the ids of what the command created, deleted and moved.
`Command` has a new public field `ctx` (`None` for commands registered by `reg.command`; the
commands of external plugins have one) and is
constructed by the registry; code that builds a `Command { … }` literal must add it.
The table type `builtin::Spec` and `builtin::add_commands` of `openecraft-api` are removed: a
built-in command is a `CtxSpec` entry (`add_ctx_commands`).
`openecraft-cli plugins` lists the loaded plugins, *Tools › Manage plugins* in the
editor enables and disables them (remembered by the editor).

In *Plugins › Manage plugins*, enter a plugin folder containing `plugin.json`, or
a parent folder whose subfolders contain plugins, and click *Load plugins*. The
editor loads them for the current session and remembers usable folders for later
launches. A failed sibling plugin does not prevent remembering plugins that loaded.
`OPENECRAFT_PLUGINS` remains available for environment-based configuration.

## Rust plugins

Built-in plugins live in `crates/openecraft-api/src/builtin.rs` and its submodules and
are compiled into every front end (also the web version): the project checks, reports
and exports of `openecraft-core`, project statistics, panel layout checks, panel
manufacturing, part lifecycle, and one plugin per area of project commands (pages,
sheets, drawing, device boxes, devices, plugs, PLC, potentials, process engineering, single-line
diagrams, tables, engineering, electrical engineering, panel layout, rooms, buildings, lighting, 19-inch racks, routing, field
wiring, wiring, harnesses, integration, languages, library items, structure, regions, properties, configurator, report
blocks, project management). An area lists its commands in a `CTX_COMMANDS` table of
`CtxSpec`s (`builtin/<area>.rs`), bodies that run through a `Ctx`; the command line and the MCP server offer them as tools
next to the session tools of `cli/`. The tools a front end with an open
project runs itself, since they need its undo history, its file or the machine (`undo`, `redo`,
`project_info`, `set_project_info`, `assign_part`, `add_title_block_image`, `batch`, `run_code`), are defined once in
`openecraft_api::output::HOSTED`, and what they change in the project is shared; the MCP server
and the AI assistant of the editor run them on the open project, each change one undo step there, and its
`find_tools` and `describe_tool` name the tools of the headless server it leaves out, with why. The project checks themselves are registry
entries of `openecraft_core::checks` (one `Check` per area, with a snake_case name),
and the registry kinds, parameters and tables are defined in
`openecraft_core::{ext, params, table}`. A plugin implements `Plugin`:

```rust
use openecraft_api::{param, Info, Kind, Plugin, Registry, Table, Text};
use openecraft_core::issue::{Issue, Severity};
use openecraft_i18n::tr_const;

pub struct Spares;

impl Plugin for Spares {
    fn info(&self) -> Info {
        Info { id: "spares".into(), name: Text::Borrowed(tr_const!("Spare parts")), version: "1.0".into(), description: Text::Borrowed("") }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.command("set_spares", tr_const!("Sets the spare quantity of a part"), vec![param("number", Kind::Str, tr_const!("Part number"))], |prj, args| {
            // change `prj`, return JSON
            Ok(serde_json::json!({ "part": args.req("number") }))
        })
        .check("spares_missing", tr_const!("Spare parts"), |prj, analysis| Ok(vec![Issue::plain(Severity::Info, "nothing missing", None)]))
        .report("spares", tr_const!("Spare parts"), |prj, analysis| Ok(Table::new([tr_const!("Part")])))
        .keywords(["IEC 60300-3-4", "Spares"])
        .exporter("spares_csv", tr_const!("Spare parts (CSV)"), "csv", |prj| Ok(String::new()));
        Ok(())
    }
}
```

`accepts` (after an `exporter_with`) declares the characters the target of the exporter
added last takes in names (`Charset`: `Charset::iec_identifier()` for PLC tags,
`with_max_len`). The exporter maps its names through `charset::Names` and returns them
with the file as `Exported { content, changed }`; the editor shows the changed names after
the export, `export` of the command line and MCP lists them under `changed`, and
`list_exports` names the `accepts` of every exporter.

An export profile of the project (`set_export_profile`, `list_export_profiles`,
`remove_export_profile`; under *Export profiles of the project* in File › Export) is an
export with its settings for one target: the exporter, the language, the values of its
parameters as text and the characters the target accepts. `export` takes it as `profile`
(the other parameters given win); an exporter with `accepts` then gets those characters
as the parameter `charset` (the JSON of `accepts`; `interchange::charset_of`) and writes
its names in them instead of its own. Import schemes and export
profiles are library items (`import_scheme`, `export_profile`; `library/general/`): a library
sync takes them from the company's master library (`set_library_master`, `sync_library`), and on
the command line `import_into` and `export` also find one of the master library that the project lacks (the
project's own of the same name wins). A folder of an older layout keeps them in its index until
the next save.

The drawing exports PDF, SVG, HTML, DXF and DWG take a revision marking of their own:
`style` (a revision style of the project by its name; empty: the built-in one) and `since`
(the revision the changes are marked since; empty: the last released one), the parameters
`openecraft_core::exporters::{REVISION_STYLE, REVISION_SINCE}`. An exporter of a Rust plugin
that draws pages adds the two to its parameters and draws through `exporters::marked`, which
gives it a copy of the project with that marking (`revision::set_marking`, which refuses a
name the project does not have) and an analysis with the changes of the copy
(`Analysis::with_changes`); without them it gets the project and the analysis as they are.
The project and the screen never change. The additions are backwards compatible;
`API_VERSION` is unchanged.

`keywords` are further search terms of the report added last, not translated: the
standards it follows and other names. The *Reports* pane, `list_reports` (`search`)
and the website find a report by every word of the search in its title as shown, its
name or one keyword, ignoring case, spaces and punctuation (`Report::matches`), so
`VDE 0100 600` finds the inspection and test report by `DIN VDE 0100-600`.

Reports that depend on the project come from `reg.report_source(|prj, _steps| …)`: a function that gives them for the project asked about, listed after the fixed reports by `Plugins::reports_of(&prj)` (and found by `Plugins::report_of`) in the *Reports* pane, `list_reports`, `report --kind`, report pages, report blocks and the website. A name a fixed report already has is left out. The built-in plugin `project_reports` publishes the report definitions of the project this way (`forms.report_defs`, roadmap 3.20): `define_report` stores one, `list_report_definitions` lists them and `delete_report` deletes one; a definition runs on the project it is asked for, so its table follows every change of the definition. An external plugin offers them with `"report_source": true` in its answer to `describe`: the host then asks `list_reports`.

A report definition can end in a code step (`ReportDef::code`): `reg.report_step(name, title, |prj, an, table| …)` gets the table of the definition and gives the table shown, for what formats cannot express (diagrams, calculations). The report source of `project_reports` gets the steps of all enabled plugins (`reg.report_source(|prj, steps| …)`), so a step of any plugin serves the definitions of every project; a definition that names a step no enabled plugin has, or whose step fails, gives a table that says so (`Table::failed`: its report blocks keep their pages), never the table without the step. A row with more values than there are columns is refused, a shorter one is filled up. `list_report_steps` lists the steps. An external plugin declares them with `report_steps` in its answer to `describe` and answers the request `report_step`.

A step registered with `reg.report_step` reads everything, so the definition naming it is computed again for every analysis. `reg.report_step_reads(name, title, &[Area::…], |rd, table| …)` declares what the step reads: it gets the table and a `Reader` of those areas (`Layout`, `Parts`, `Pages`, `Rest`, `Netlist`, `Open`, `Connections`, `Index`, `Ends`, `Forms`, `Template`, `Info`, `Printing`, `Routing`, `Field`), and the definition's table is kept while the areas of the definition, those of the step and the definition stay as they are. Each registration of a step is another for the queries, so a plugin loaded again never serves a table of its step before. `list_report_steps` gives the areas of such a step as `reads`. An external plugin declares them with `reads` of a step in `report_steps` (`layout`, `parts`, `pages`, `rest`, as for reports): the request `report_step` then carries the project with only those areas; without `reads`, or with a name the host does not know, the step reads everything.

The tables of the reports are queries (`openecraft_core::report_queries`): kept while the
project and the language are as they were. A report added with `reg.report(…)` reads
everything, so its table is computed again for every analysis, as before. A report can
declare what it reads: `reg.report(…).reads(&[Area::Pages, Area::Rest, Area::Netlist], stamp, |rd| …)`
(or `Report::reads` and `Report::areas` of a built-in one) gives a function of a
`Reader`, whose `view(&[Area::Pages, Area::Rest])` is the project with only those areas
(the rest is empty), and `netlist()`, `open()`, `connections()`, `index()`, `ends()`, `routing()` (the 3D routing) and `field()` (the field plan) are what the
analysis derived; its table is then kept while those areas, the language and the optional
`stamp` (a number for what the report reads beside them, such as the device models of the
simulation) do not change. A read of an area that was not declared is named by
`Analysis::reports_undeclared`, which the tests of the reports check to be empty. A report whose functions are made anew for every project (a report source) sets `Report::key`, a number for what it computes: the queries then tell it by that number instead of the addresses of its functions, so its table is kept across analyses. A report definition without a code step declares its reads this way: `Area::Pages`, `Area::Rest` and `Area::Info`, and the areas of the analysis its root takes (`Area::Netlist` for nets and PLC channels, `Area::Open` for hoses and tubing, `Area::Index` for PCT loops, `Area::Index` and `Area::Connections` for markers and connection points, `Area::Connections` for connections, terminals, plug pins and cable cores, `Area::Routing` for routes and bundles, `Area::Field` for field cables, `Area::Netlist` and `Area::Open` for terminal strips, none for strip elements; the bonding reads the project alone); its key is the definition itself, so an edit of another definition or of a title block keeps its table. Its `stamp` is that of the settings of this computer (`settings::stamp`), which a format can show. A definition with a code step that declares its reads adds its areas and its registration to the key; with one that does not it reads everything. A table that failed (a plugin without an answer in time, an error) is not kept: the next analysis asks again. The ported built-in reports of `project_reports` run from report definitions shipped with the program (`report_def::shipped`: the PLC assignment list, the tubing / piping list, the PCT loop overview, the terminal, pin, device and cable connection diagrams, the routing and bundle lists, the terminal strip overview and the terminal line-up), declare their reads as the definitions of a project do and keep their names: a definition of a project with one of them is refused, under another name it may show the same rows. Checks are queries the same way: `reg.check(…)` reads
everything and runs for every analysis; `reg.check(…).check_reads(&[Area::Pages, Area::Rest, Area::Netlist], |rd| …)`
(or `Check::reading` of a built-in one) finds the issues through the same `Reader`, and
`Check::declared` compares a slice of the project instead; their issues are kept in the
`CheckQueries` of the session's `QueryDb` while what they read and the language do not
change. `Area::Ends` (the wire ends of the analysis), `Area::Forms`, `Area::Template`, `Area::Info` (the project information) and `Area::Printing` (the layers and revisions a page is printed with) serve
reports and checks alike. A read of an area a check did not declare is named by
`CheckQueries::undeclared`. A registry
entry is the unit of the query; no front end keeps its own cache beside it. A report of an external plugin declares its reads with `reads` in its entry of `describe`: a list of
`layout`, `parts`, `pages` and `rest`. The `report` request then carries the project with only those
areas, and the table is kept while they stay; without `reads`, or with a name the host does not
know, the report reads everything. An external plugin has no `stamp`. A check of an external plugin
declares its reads the same way, with `reads` in its entry of `describe`: the `check` request then
carries the project with only those areas, and its issues are kept while they stay.

Texts given as `&'static str` are English catalog entries (`tr_const!`, see AGENTS.md)
and are shown translated. Issues of a check carry either a finished text
(`Issue::plain`) or, like the built-in checks, a catalog entry with its arguments
(`openecraft_core::issue!(Severity::Warning, target, "Cable {} defined {} times", tag, n)`),
which `Issue::message()` renders in the current language; the `check` tool reports the
template as `key` next to the message.

A **letter code scheme** says how the letters of device tags are written: the code of
every object class of `openecraft_core::letter_codes::CLASSES` (`relay`, `contactor`,
`fuse`, `motor`, `cable`, …), further accepted codes after `|`:

```rust
use openecraft_api::LetterScheme;

reg.letter_scheme(LetterScheme {
    name: "company_x".into(),
    title: "Company X".into(),
    description: "Two letters, contactors as KM".into(),
    codes: [("contactor".to_string(), "KM|QA".to_string()), ("relay".to_string(), "KA".to_string()), ("winch".to_string(), "MW".to_string())].into(),
    classes: [("winch".to_string(), "Winch".to_string())].into(),
    one_letter: false,
});
```

A project that chooses the scheme (*Structure management › Letter codes*,
`letter_schemes`) stores it with its codes, so it stays readable without the plugin:
new devices get the first code of their class, the check *Letter codes of the device
tags* reports tags whose letters fit none of the codes (a coarser or finer level counts,
`Q` and `QAA` fit `QA`), and the conversion renames them. A class without a code keeps
the letters of the symbol (only the first one with `one_letter`). The built-in schemes
(IEC 81346-2:2009 with one or two letters, IEC 81346-2:2019, DIN 40719-2) are entries of
the plugin `structure`; `letter_schemes` with `codes` lists the classes.

A scheme can bring classes of its own (`classes`, key → title) with their codes:
devices get them as they get the built-in ones, from the class set for them (property
`device.letter_class`), from a user symbol or from the product group of their part; the
check reports a device of a class the project does not know.

A **view** is a navigator or list of objects as a definition: the objects of one kind
(`root`, devices so far) that `filter` keeps, grouped level by level, with a text per
column. It is data only; the host evaluates it:

```rust
use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef, ViewLevel};

reg.view(ViewDef {
    name: "devices_by_location".into(),
    title: "Devices by location".into(),
    root: ReportRoot::Device,
    levels: vec![ViewLevel { by: LevelKey::Format("device.location".into()) }],
    ..Default::default()
});
```

A level groups by the structure (`LevelKey::Structure`, as JSON `{"by": "structure"}`), by
the type (`{"by": "type"}`) or by the value of a format (`{"by": {"format": "…"}}`); without
levels the view is a list. `leaf` is the title of an object as a format, `sorts` give the
order, and each of the `inputs` is a text that keeps the objects where one of its formats
(`of`) contains it. The built-in plugin `project_views` brings `devices_by_structure` and
`devices_by_type`, for the pages `pages` and `pages_by_structure` (levels `section`,
`page_tree` and `panel_layout`), and `connections` and `cables`. The root `wire_unit` lists the numbering units of the
connections, made from the analysis; a unit is the object `wire:<id>` of its first wire and its
formats read `wire.number`, `wire.points` and `wire.name`. The views `messages` (root `issue`: the messages of the check by the category of their
check, each the object `issue:<key>` of its finding; names `issue.severity`, `issue.check`, `issue.message`,
`issue.code`, `issue.page`, `issue.object`, `issue.category`, `issue.accepted`) and `comments` (root `comment`:
the comments of the review, `comment:<id>`; names `comment.number`, `comment.status`, `comment.page`,
`comment.author`, `comment.date`, `comment.text`, `comment.done`) are what the Messages pane and the list of the
Review pane show. A project keeps views of its own (`forms.view_defs`), which `define_view`
stores and `delete_view` deletes. `Plugins::views_of(&prj)` lists the views of the plugins,
then those of the project (`Plugins::view_of` finds one by name); a name already listed is
left out. `list_views` lists them and `run_view` shows one group of a view: the groups below
it, each with its `path` and its number of objects, and the objects directly in it (from
`offset`, at most `limit`). A `path` given as `group` shows that group. An external plugin
declares them with `views` in its answer to `describe`.

A **device model** tells the simulation what a placed symbol is in the circuit: the
paths between its connection points (contacts, loads, sources) and what moves its
device. It is a function from the placed symbol to its `Shape`, `None` for a symbol it
does not know:

```rust
use openecraft_api::DeviceModel;
use openecraft_core::parts::FnKind;
use openecraft_core::simulation::{Drive, Path, Shape};

reg.device_model(DeviceModel::new("beacons", "Beacons of company X", |_, symbol, _| {
    let lamp = Shape::new(FnKind::Signal, vec![Path::Load { a: 0, b: 1 }], Drive::None);
    (symbol.sym == "x_beacon").then(|| Shape { power: Some(12.0), voltage: Some(24.0), ..lamp })
}));
```

The simulation asks the model registered last first, so a plugin can replace what a
built-in model makes of a symbol (plugin `simulation`: `contacts`, `switches`,
`protective_devices`, `loads`, `sources`, `passing_devices`). `power` (W) and `voltage`
(V) stand in where the project has no data of the device. The command `simulate`, the
check *Simulation scenarios*, the reports of the simulation and the tool
`simulation_step` build the circuit with the models of all enabled plugins.

## External plugins

An external plugin is a program in any language in a folder of its own:

```
my_plugin/
  plugin.json
  main.py
```

```json
{
  "id": "my_plugin",
  "name": "My plugin",
  "version": "1.0",
  "description": "What it does",
  "api": 1,
  "run": ["python3", "main.py"]
}
```

`plugin.json` may also say `"graphics": false`: no entry of the plugin reads the drawings of the pages unless it says otherwise (`graphics` of `describe`, below).

The folders containing plugin folders are given in the environment variable
`OPENECRAFT_PLUGINS` (separated like `PATH`) for the editor and the command line, or
with `openecraft-cli --plugins <folder>`. External plugins need processes and are not
available in the browser.

### Protocol

For every request OpenECraft starts the program (`run`, in the plugin folder), writes
one JSON object to its stdin and reads one JSON object from its stdout, both in UTF-8
(Python is started with `PYTHONUTF8=1` and `PYTHONIOENCODING=utf-8`; where `python3` is
not installed, as on Windows, `python` is started instead). Every request
has `"api": 2`, a `method` and `lang`, the code of the language the host writes its texts in (`en`, `de`, `fr`, …), for texts a plugin writes in the language of the user. An answer `{"error": "message"}` (or a non-zero exit
code, with the message on stderr) is an error. An error answer may name its kind with an optional `code`, one of the codes of the [command line](command-line.md#error-codes-and-the-log-file) (`{"error": "No pump P9", "code": "not_found"}`); the host passes it on to the command line, the MCP server and the editor, and an unknown or missing code is `failed`. A Rust plugin names it with `openecraft_api::coded(ErrorKind::NotFound, message)`, a front end reads it with `openecraft_api::kind_of`; `API_VERSION` stays the same. `project` is the project as in a
`.oec` file. A program that has not answered after 5 minutes is stopped and the request
fails. Plugins run with the rights of the user: load only plugin folders you trust.

Requests also include `project_features`, an array advertising model support in the
running host (`PROJECT_FEATURES` in `openecraft-api`); each is described with the data
it concerns, for example `directional_pin_contacts`, `explicit_wire_junctions`,
`directed_junction_paths`, `fluid_port_roles`, `wire_hide_labels` and
`scoped_connections`; with `simulation_scenarios` the project keeps the scenarios of the
simulation (`simulation.scenarios`). Importers can require features before returning a changed
project; using a separate updated CLI does not give an older editor these features.

| Request | Answer |
| --- | --- |
| `{"method": "describe"}` | `{"commands": [{"name", "help", "params": [{"name", "kind", "required", "help"}], "effect", "needs_project", "graphics", "right"}], "checks": [{"name", "title", "explanation", "scope", "pages", "reads": ["…"], "graphics", "trade"}], "reports": [{"name", "title", "keywords": ["…"], "reads": ["…"], "graphics"}], "exporters": [{"name", "title", "extension", "params", "accepts", "graphics"}], "importers": [{"name", "title", "extensions": ["…"], "params", "notes"}], "mergers": [{"name", "title", "extensions": ["…"], "params"}], "letter_schemes": [{"name", "title", "description", "codes": {"<class>": "QA\|FC"}, "classes": {"<class>": "<title>"}, "one_letter"}], "views": [{"name", "title", "root": "device", "filter", "levels": [{"by"}], "leaf", "sorts": [{"format", "descending"}], "columns": [{"header", "format", "width"}], "inputs": [{"name", "label", "of": ["…"]}]}], "prompts": [{"name", "title", "help", "params", "graphics"}], "device_models": [{"name", "title", "symbols": ["…"], "kind", "drive", "latching", "paths": [{"type", "a", "b"}], "power", "voltage"}], "ribbon": [{"command", "title", "group"}], "panes": [{"name", "title", "help"}], "symbols": [<user symbol>], "events": ["changed", {"event": "changed", "areas": ["…"], "kinds": ["…"], "objects": ["…"], "interval"}], "report_source", "report_steps": [{"name", "title", "reads": ["…"]}], "translators": [{"name", "title", "help"}], "plc_gateways": [{"name", "title", "run": ["…"], "params"}]}` (`report_source`: the plugin answers `list_reports`; `report_steps`: code steps of report definitions, answered by `report_step`; a host that does not know them ignores them) (all lists optional, `params` of exporters, `keywords` of reports and `scope` of checks too: `"local"` when the findings depend only on the objects asked about and their neighbours, `"global"` (default) when they depend on the whole project, as duplicate names do; a host that does not know `scope` ignores it; `explanation` of a check says what its messages mean and how to fix them, shown with each message in the Messages pane and given by the tools `check` and `list_checks`; `notes` of an importer is `true` when the plugin answers `import_notes`; letter schemes and views are data only, no request follows; `graphics` of a command, check, report, exporter or prompt is `false` for one that reads no drawing, see below; a view the host cannot evaluate, such as one with a format that does not parse, refuses the plugin) |
| `{"method": "command", "name", "params": {…}, "project": {…}}` | `{"result": <any JSON>, "project": {…}}` – `project` only if the command changed it |
| `{"method": "check", "name", "project"}` | `{"issues": [{"severity": "error" \| "warning" \| "info", "message", "page": <page index>, "item": <item id>, "objects": [<id>, …], "discriminator", "fix": {"title", "command", "args"}}]}` – `page` / `item` / `objects` / `discriminator` / `fix` optional; `page` alone points at the page, a page the project does not have at nothing. `objects` names further objects of the message and `discriminator` tells messages about the same objects apart: both make its key, by which an accepted message is found again (without `discriminator` the text tells them apart). `fix` offers a quick fix: the command `command` of the plugins with its `args`, offered as `title` in the Messages pane and given by the tool `check`. A check that declares `"pages": true` in `describe` is local and is asked with `"pages": [<page index>, …]` by a run on some pages, in one request: it answers with the issues on those pages (the host keeps only those) |
| `{"method": "report", "name", "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page": <page index>, "item": <item id>}]}` – `targets` optional, one per row (`null`: none): where the row leads, a link on the report page and in the PDF; `item` optional, a page the project does not have leads nowhere |
| `{"method": "list_reports", "project"}` | `{"reports": [{"name", "title", "keywords": ["…"], "reads": ["…"]}]}` – asked only of a plugin with `"report_source": true`: the reports it offers for this project, each run with `report` like a fixed one; a name a fixed report already has, or one that is not snake_case, is left out, and an error lists none |
| `{"method": "report_step", "name", "headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths": [1.0], "sum_rows": 1, "not_summed": [<column>], "tag_columns": [<column>], "device_link_columns": [<column>], "project"}` | `{"headers": ["…"], "rows": [["…"]], "targets": [{"page", "item"}], "widths", "sum_rows", "not_summed", "tag_columns", "device_link_columns"}` – asked only of a plugin with `report_steps`: the table of a report definition that names the step, translated headers, `targets` one per row (`null`: none); the answer is the table shown, read like the answer to `report`; `widths` (relative column widths), `sum_rows` (how many of the last rows are totals, not data), `not_summed` (columns whose value there is no sum), `tag_columns` (columns of device tags) and `device_link_columns` (columns whose tags link to their devices) are optional: left out, those of the request stay when the headers are the same |
| `{"method": "pane", "name", "project"}` | like `report`: the table the pane shows |
| `{"method": "event", "event": "changed", "revision", "pages", "enclosures", "areas", "everything", "steps": [{"seq", "kind", "origin", "command"}], "objects": {"<change>": {"<object>": [<id>, …]}}}` | any answer; an `error` is shown, the change stays |
| `{"method": "events", "event": "changed", "since", "events": [{"revision", "pages", "enclosures", "areas", "everything", "steps", "objects"}]}` | any answer; an `error` comes with the next event, and the events are sent again with the next request |
| `{"method": "export", "name", "params": {…}, "project"}` | `{"content": "file content", "changed": [{"from", "to"}]}` (text; `changed` optional: the names the plugin changed because the target does not take them, as declared by `accepts` of `describe` (`{"extra": "_", "replacement": "_", "unicode", "max_len", "no_leading_digit", "collapse"}`); the front ends show them; `params` holds what the front end passed: by convention `page`, the name of one page, and `file`, the file name; `charset`, the characters of an export profile, to an exporter with `accepts`) |
| `{"method": "import", "name", "params": {…}, "data": "<base64>"}` | `{"project": {…}, "left_out": ["…"]}` – `data` is the content of the file, base64 encoded; `left_out` (optional) says in sentences what the file holds and the project does not |
| `{"method": "import_notes", "name", "data": "<base64>"}` | `{"notes": ["…"]}` – only asked of an importer described with `"notes": true`: what to know about the file before it is imported, in sentences; a sentence may be followed by lines of details (after `\n`), which the editor lists below it |
| `{"method": "merge", "name", "params": {…}, "data": "<base64>"}` | `{"system": "…", "records": [{"kind": "device", "foreign": "…", "key": "…", "fields": {"description": "…", "part": "…"}, "source": {"<column>": "…"}}], "left_out": ["…"]}` – only asked of a merger listed under `mergers`; `source` (optional): the columns of the record as the file names them, read by an import scheme; `left_out` (optional) as for `import` |
| `{"method": "prompt", "name", "params": {…}, "project"}` | `{"text": "the request for the model"}` – only asked of a prompt of `describe` |
| `{"method": "translate", "name", "lines": ["…"], "source", "target"}` | `{"translations": ["…", null]}` – only asked of a translator of `describe`: one translation per line, in the order of `lines` (`null`: none); the request holds the lines and the language codes, never the project |

A ribbon button of `ribbon` is data: the `command` of the plugin it starts (one the plugin
describes, or the plugin is not loaded), its `title` (default: the name of the command) and
its `group` (default: the name of the plugin). The editor shows the buttons in the Plugins
tab of the ribbon; `plugins` lists them. No request follows.

A pane of `panes` is a table of the open project: its `name`, `title` (default: the name)
and `help` (what it shows). The editor shows it in View › Panes › Plugin panes and asks for it
again after every change of the project (`pane`, answered like `report`); `plugin_pane` reads it
on the command line and in MCP. A built-in plugin adds one with `reg.pane(name, title, help, |prj| …)`.

A symbol of `symbols` is a user symbol as a project file stores it (`UserSymbol`: `key`,
`name`, `library`, `letter`, `prims`, …); its key starts with `user:` and no other plugin has
it. A command that names it as `symbol` (`place_symbol`) puts the definition into the project's
library in the same step, and Add plugin symbols in the Plugins tab adds all of them, so the
project draws them without the plugin. The project keeps its definition: neither a later version
of the plugin nor a symbol of the plugin under a key the project has replaces it, so choose keys
of your own (`user:<plugin>_…`). `plugins` lists their keys. A built-in plugin adds one
with `reg.symbol(…)`.

An event of `events` tells the plugin that the project changed: `changed` is the only one so
far (another name refuses the plugin). It comes after the change is committed, one for a
step, a batch or an undo, from the editor, the command line and MCP alike, and an opened
project is no change. It names what changed, never the values: the hidden ids of the `pages`
and `enclosures`, the other `areas` (`pages`, `layout` or a field of the project), or
`everything`. It carries no project, so that an event is cheap; the plugin reads the project
with its next command. An error the plugin answers is shown and the change stays. The editor
does not wait for the plugin: what changes while it runs is one event after it. The command
line and MCP wait. A program that has not answered an event after 30 seconds is stopped. A built-in
plugin adds a handler with `reg.on_change(name, |prj, event| …)`, which reads the project and
cannot change it.

An entry of `events` may also be an object, `{"event": "changed", "areas": ["layout"]}`: the
plugin is then told only of those areas, `pages` (the page ids and the list of pages), `layout`
(the enclosure ids and the panel layout) or the name of a field (`devices`, `parts`,
`structures` …), and gets no event for a change without them; an event of `everything` comes
to every plugin. `steps` lists the steps of the log that made the change, oldest first: `kind`
(`do`, `undo` or `redo`), `origin` (`editor`, `cli`, `mcp`, `plugin` or `import`) and
`command` (empty for an edit in the editor). A built-in plugin subscribes with
`reg.on_change_of(name, Subscription::areas(&["layout"]), |prj, event| …)`. A host before it does not know the object
form and refuses the whole `describe`: a plugin that uses it declares `"api": 2` in `plugin.json`,
so that a host before API 2 says it needs a newer OpenECraft. A host before it sends no `steps`;
`API_VERSION` stays the same.

`objects` holds the ids of the objects by kind of change, `created`, `changed`, `moved` (a symbol
placed elsewhere on its page, or an object moved to another page) or `deleted`, and by kind of
object: `page`, `symbol`, `wire`, `text`, `shape`, `dimension`, `image`, `ref_drawing`,
`conn_def`, `cable_def`, `junction`, `structure_box`, `macro_box`, `region` or `device`. A batch of
1,000 moves is one event with 1,000 ids. When the steps changed objects they do not name (a
merge of a shared project, a level of the structure renamed), the event says `everything`.
`kinds` and `objects` of an `events` entry subscribe to those kinds of change and of object
(each empty for all of them): the plugin is told only of their ids, and of the `areas` it names
beside them; a misspelled name refuses the plugin. Without `kinds` and `objects` the event keeps
all of its `objects`. A built-in plugin subscribes with
`reg.on_change_of(name, Subscription::objects(&["moved"], &["symbol"]), |prj, event| …)`. The objects
on a page created or deleted are listed with it.

An `events` entry with `"interval": 2` (seconds, 1 to 3,600) gathers the events: the plugin
gets one `events` request at most once in that time, with the events in order. Ten quick edits are
one request with ten events. Each step has `seq`, its number in the log; `since` is the last step
the plugin was sent before. A request that fails is sent again with the next events and the same
`since`, so none is lost; its error is shown with the next event. More than 200 events waiting
(the steps the log keeps) become one of `everything`. When the plugin is unloaded or the program
ends, what it gathered is sent at once. A host before it ignores `interval` and sends `event`
requests.

Parameter kinds: `str`, `int`, `num`, `bool`, `ids` (list of item ids), `points`
(list of `[x, y]` in mm), `object` (JSON object), `list` (JSON array; a host before it
does not know it). `required` defaults to `true`. A parameter may also declare
`values` (the fixed set a text may take), `minimum` and `maximum` (of a number)
and a `default`; the host checks them and shows them in the JSON Schema of the
tool (`enum`, `minimum`, `maximum`, `default`).

A device model of `device_models` is data: the `symbols` (keys) it stands for, the
`kind` of function as in the parts (`Coil`, `Signal`, `No`, …), the `drive` (`none`,
`hand`, `sensor`, `overload`, `protection` or `coil`: its loads are the coil that moves
the device), `latching` for a device operated by hand that stays where it was put, and
the `paths` between connection points, each given by its index or its designation:
`{"type": "pole", "a": "13", "b": "14", "closes": true}` (a contact, closed while the
device is on, with `"closes": false` while it is off), `{"type": "link", "a", "b"}`
(always conducting), `{"type": "load", "a", "b"}`, `{"type": "source", "plus",
"minus"}` and `{"type": "diode", "anode", "cathode"}` (conducting from the anode to
the cathode only). `power` (W) and `voltage` (V) are taken where the project has no
data of the device. A symbol whose connection points the model does not find is left to the other
models; no request follows.

A command that answers with an error leaves the project unchanged, also in the editor
and the MCP server.

The structure identifiers are in the text form in `project.structures` (`entries` per aspect, as in a structure template file), without the hidden ids of their levels. The host carries the ids over to the project a command answers with, by aspect and identifier; a project answered with `segments` rows works too. An entry may have a `sort_key`, the manual place of the identifier among those of its level (`move_structure`): optional, base-62 characters (`0-9A-Za-z`) not ending in `0`, compared in plain byte order (`"10"` comes before `"2"`); identifiers with a key come before those without, which follow by text, and a level with a key that breaks these rules gets new keys at its next move. A plugin that leaves the keys out keeps the order the host had. `API_VERSION` stays the same.

The number of a connection is on its definition points, `conn_defs[].number` (and `fixed`), the source. For plugins written before, the host also puts it on every wire of the connection in the project it sends, `wires[].number` (and `number_fixed: true` where it is set by hand): a mirror, not stored with the project. A wire number a command answers with as it got it changes nothing; a changed one becomes the number of its connection, whichever of its wires carries it (of several changed wires of one connection, the last); an empty one takes no number away. `API_VERSION` stays the same.

The order of the terminals of a strip and of the pins of a plug is on their symbols, `pages[].symbols[].sort_key` (roadmap 2.21): a key as those of `structures` are, a symbol without a key ranks by its designation among the keyed ones. `strips[].order` and `plugs[].order` are gone; a project a plugin written for API 1 answers with them has them turned into keys. `API_VERSION` is 2 from this change on. The level of a terminal of a multi-level block is `pages[].symbols[].level` (2 to 9; missing: 1), and `block` the hidden ID of the terminal whose block it stands on (missing: none); `strips[].levels` is gone too and is turned into levels and blocks the same way.

The jumpers of a strip are links between its terminals, `strips[].links` (roadmap 2.21): each has the ends `a` and `b` (`symbol`, the id of the terminal's symbol, and `point`, the id of its connection point, left out for the whole terminal) and `kind` (`PlugIn`, `Saddle`, `Wire` or `Busbar`, left out for `PlugIn`). Terminals joined by links are one jumper; the number `get_strip` shows is counted 1 … n in strip order and is not stored. `strips[].jumpers` and `strips[].jumper_kinds` (jumpers by number) are read from older projects and from a plugin's answer and turned into links. `API_VERSION` stays 2.

A revision keeps the whole project of its release in `revisions[].project` (without revisions and review), and a state of the project kept by hand is a revision with the `state` `checkpoint`, which locks no pages and takes no revision index (#1178). `baselines` is gone: a project a plugin answers with `baselines` has them turned into revisions. `API_VERSION` stays 2.

The numbering schemes of the revision index are `revision_marking.index_schemes` (roadmap F19.4), library items of the kind `revision_index_scheme`: each has a `name` and `elements`, a separator (`{"kind": "separator", "text": "Rev. "}`) or the one counter (`{"kind": "counter", "characters": "AKS", "width": 2, "filler": "0"}`, numeric without `characters`). `revision_marking.index_scheme` is the library ID of the scheme the project uses; empty, the index counts as before (A, B, ... Z, AA). `API_VERSION` stays 2.

The look of the revision markers is `revision_marking.marker` (#1362): `hidden` (true: no triangle with the revision index, also where the revision style puts one), `color` (`[r, g, b]`, absent: the colour of the style's mark) and `size` (the height in mm; 0 or absent: 3.8). `set_revision_marking` sets them with `marker` (bool), `marker_color` (`#rrggbb`, empty clears) and `marker_size` (1.5 to 20, 0 the default) and reports them as `marker` (`shown`, `color`, `size`). `edit_revision` (`revision`, `date`, `author`, `description`) corrects a revision or checkpoint in any state; `delete_revision` (`revision`) deletes one in any state: a released one takes back `info.revision` to the last released one left and `revision_marking.since` when it named it. A cover page with the page property `page.cover_layout` = `own` draws no built-in title, description and box: `edit_cover_layout` (`page`) puts them on the page as texts and a rectangle and sets the property, `copy_page_template` (`name`, `new_name`) copies any page template, a built-in one too, into the project (a cover sheet with the built-in layout gets the same items). The additions are backwards compatible; `API_VERSION` is unchanged.

Property values are SI (#1211): the built-in numbers with a unit (`device.rated_power` in kW, lengths in mm, times in ms, temperatures in °C …) are quantities, kept in `property_rows` in the SI unit of their group and no longer in the `values` of their object. `get_properties` gives `value` in SI (`"5500"` for 5.5 kW) and `unit`, that SI unit (`"W"`; `null` for a property that is no quantity); `display` stays in the unit of the property (`"5.5 kW"`). `set_properties`, `set_project_defaults` and the `values` of a region take a number in SI or a number with a unit (`"5.5 kW"`). Every other stored built-in value is a row of `property_rows` too (#1211, step a2) and no longer an entry of `values`: numbers and yes / no values typed, other values and a text that does not read as its type (`"007"`) as text. Only the values the model reads without the project stay in `values` (`page.explicit_wire_junctions`, `page.use_drawn_wire_targets`, `page.cable_per_connection`, `function.cable`, `function.connection_scope`, `function.unused_pins`, `function.plc_*`). `API_VERSION` stays 2.

Every page of `project` has a `kind`: `"Schematic"`, `"Cover"`, `"Overview"`,
`"Graphic"` or `"Document"`, and for a page that shows something of the project, what
it shows: `{"Report": "terminal_diagram"}` (a report by its name in `list_reports`,
also one of a plugin), `{"Mounting": 12}` and `{"Drilling": 12}` (the id of the
enclosure). A project OpenECraft cannot read is refused with the place of the mistake
(`pages[2].kind.Report: invalid type: unit variant, expected newtype variant`).

A report page of a plugin report is computed whenever it is drawn: in the editor and in
every export (PDF, SVG, DXF, DWG, the PDF of an archive) of a host that has loaded the
plugin. Where the plugin is not loaded, the page shows its frozen table (`report.frozen`
of the page) if it has one, otherwise a note that the report is not available. A frozen
table keeps where its rows lead in `links`: per row `[<page id>, <item id>]` (item 0:
the page) or `null`.

A command that builds a set of pages fills the start page of a new project (its only
page, a schematic page without content; `openecraft_core::ops::blank_page` in Rust)
and keeps its name, instead of adding a page beside it. The pages it adds take names
the project does not have yet: the check warns about a page name used twice.

`effect` of a command says what it does: `read` (it only reads: the project stays as it
is), `add` (it only adds to the project) or `change` (it may change, replace or remove
what is there; the default). The MCP server passes it on as the annotations of the
tool (`readOnlyHint`, `destructiveHint`), by which a client decides whether to ask its
user before a call; a plugin in Rust says it with `.effect(Effect::Read)` after
`reg.command(…)`; `.scope(Scope::Local)` after `reg.check(…)` says that a check reads
only what it is near, and `Check::declared(name, title, read, run)` makes a check that
runs again only when its slice of the project (what `read` returns) changes; `.check_reads(areas, run)`
after `reg.check(…)` makes one that runs again only when those areas change. The title of a tool is its name as words (`set_spares`: *Set spares*).

`needs_project` of a command is `false` for one that reads no project, only data of its own
(the shipped library, as `library_items` does): the editor (without an open project), the command line and
the MCP server run it before a project is open, on an empty project that is then thrown away;
the default is `true`. Only a command with the effect `read` may say so: a plugin that declares
it for another command is refused when it is loaded, so that no change is lost without a word.
A plugin in Rust says it with `.without_project()` after `reg.command(…)` and `.effect(Effect::Read)`.

`right` of a command names the right per function it needs besides the right to change what it changes
(roadmap 4.11): `edit_library`, `edit_parts`, `generate`, `release` or `export`; a plugin in Rust says it with
`.right("edit_library")` after `reg.command(…)`. Every command runs under the rights of the user on the open project
(`Plugins::set_rights`, a shared project: given by the project server): a missing right, or a step that changes a page
without `edit_pages` or project data without `edit_project`, is refused with the error kind `refused` and the project
stays as it was, in the editor, on the command line and in MCP alike. Reading needs no right per function, except
`export`. Review records and inspection results need `review` or a right to edit, and starting, releasing
or removing a revision (also with `start_revision`) needs `release`.

`graphics` of a command, check, report, export or prompt of `describe` is `false` for one that reads no drawing
(the `document`, `shapes`, `dimensions`, `images` and `ref_drawings` of a page): its requests then get `project`
in the engineering form, every page without these five fields, also the pages of `revisions` and of their `project` and
those parked by `model_options`, so that a project folder, which reads the drawing of a page only when it is needed,
reads none for it. `"graphics": false` in `plugin.json` is the default of every entry of the plugin,
also of its panes, report steps and report source, which have no `graphics` of their own; without either,
an entry gets the whole project, as before. A page of the project a command answers with keeps the drawing of the
page sent with its `id` (parked or not); a page answered under a new `id` is a new page and keeps none, while the page
of the old `id` is deleted with its drawing. A revision answered stands for the one sent with its `name`
(in their order where names repeat), else, when renamed, for the next one sent that no name took; its pages and those of its `project` keep the
drawings of that one's pages only. The pages of a revision the command adds keep those of the project.
With `"graphics": false` the command answers its pages without drawings, and a drawing answered for a page sent
without one is an error, since it would replace a drawing the plugin never saw: every page is sent without one, so
such a command cannot add a shape, dimension or image to a page that exists, even one with nothing drawn, only to a
page it adds; a command that draws on existing pages says `"graphics": true` or leaves the field out. Otherwise a
page keeps the drawing sent where its drawing is that one, compared by the hash of its graphics file, and a drawing
answered for a page replaces the one sent. A command that changes one field of a page of a project folder writes one
page file. `API_VERSION` stays the same.

Every built-in command with the effect `change` takes the parameter `start_revision` (`openecraft_api::START_REVISION`, in the
description of the command): when the change would edit released pages, the host starts the next revision for exactly
those pages and runs the command again, in the same undo step; without it the command fails with an error that names the
pages and the parameter. A command refuses released pages with `openecraft_core::model::released::Refusal` (its `refuse()`
is the error text); a plugin in Rust or an external plugin gets the parameter only when it declares it itself.

Scoped check runs (a page, the selection, a structure node, a device, only the accepted
messages; tool `check`) run a local check with an entry for some pages only on the pages of the
scope, in one call: `Check::on_pages(run)` or `.check_pages(|prj, analysis, pages| …)` after `reg.check(…)`
give that entry, `Plugins::check_run(prj, analysis, &CheckRun { … }, previous)` runs a scope.
Every other check runs whole, and only its issues on the pages or objects of the scope are
kept: an issue lies in the scope by its page or by any of its objects (its item and `objects`);
an issue without a page or objects lies in no scope but the whole project.

A check names its trade with `Check::of_trade("fluid")` or `.check_trade("fluid")` after `reg.check(…)`, an external
plugin with `"trade"` in `describe` (`electrical`, `fluid`, `process`, `installation`, `mechanical`; empty, the
default: every trade). A check scheme that keeps some trades only (`set_check_scheme_trades`) does not run the checks
of the others; a check of no trade runs under every scheme. `list_checks` names the trade of each check.

`describe` is asked once when the plugin is loaded; checks run after every change of
the project in the editor, so they should answer quickly. The project's check settings
apply to the issues of plugins as well: a check can be switched off by its name, and
its plain messages share the check's name as code (level changes then apply to all of
them) and can be accepted one by one.

Parts may set `symbol` to the key of a project symbol definition. The shared part
placement logic uses that definition in the editor, CLI and MCP. An empty key keeps
the existing template-based selection. `source_data` on parts and symbol
definitions can retain importer identifiers and vendor properties as JSON.
`Project.import_sources` maps stable source IDs to JSON datasets, including records
that have no native editing surface. These fields are optional for older files.

Portable native macro clips may carry `symbol_defs`, an array of project symbol
definitions. Inserting a clip installs missing definitions and renames conflicting
incoming keys, preserving local edits and updating the incoming instances. The
optional `devices` map and `parts` array carry device assignments and catalog records.
Insertion renames device assignments with their instances and installs missing parts
without overwriting local catalog records. `Part.symbol` follows renamed definitions.
Macro previews resolve bundled definitions before consulting the destination project.
The
`insert_macro` command accepts a native macro as a JSON string plus `page`, `x`
and `y`. A macro with `autoconnect` (an EPLAN window macro, which holds no wires)
draws the automatic connections between its own items, which belong to its macro box;
the result counts them in `wires`.
The editor, CLI and MCP expose the same command. Large CLI parameter
objects can be supplied as `--json @parameters.json` to avoid shell argument limits.
A macro may carry `properties`, the user defined property definitions its values use
(optional; older macros have none). When a macro is inserted, the project setting
`accept_properties_from_macros` (`ask`, `always`, `never`) decides whether definitions
the project lacks are merged into its property database (by id, then key, like
`import_property_library`). `insert_macro` follows the setting with `ask` treated as
`always`; only the editor asks. A definition whose id another definition of the project
already has gets a new id. `set_accept_properties_from_macros` (`value`: `ask`,
`always` or `never`; without `value` it reports the setting) changes the setting.
User symbol pins may set `internal: true` for jumper attachment nodes. They still
participate in local bridges but do not appear as physical device endpoints. A wire
passing through an internal pin connects to it; other pins need a wire end there.
`list_nets` exposes native membership by symbol ID and zero-based pin index;
its `pins` array contains physical device endpoints. The additional
`connection_points` array includes junction and internal bridge attachment points
that belong to a wired or physical net, without adding device endpoints or empty
nets. Importers can verify paths ending at these points through the same command
in the editor, CLI and MCP.
`bridge_terminals` defaults to true and can be disabled for individual wire runs.
`list_connections` returns physical pin-to-pin wire targets as `from` and `to`
objects containing a symbol ID and zero-based pin index, together with the
potential, conductor number, color, cross section, cable and core. Internal device
bridges retain electrical continuity without creating external manufacturing wires.
User junction symbols may set `directed_junction: true`: their `bridges` then also
describe physical target paths between spaced ports. `set_symbol_junction_paths`
accepts a symbol key and `paths: {"links": [[0, 1], [0, 2]], "directed": true}`;
the symbol editor exposes the same paths. The page property
`page.use_drawn_wire_targets` preserves explicit branches at device connection points
and traces wires through the internal bridges of devices. On such pages and on pages
with explicit junctions, pins of one symbol at the same position count as one attachment.
User symbols can supply `pin_directions`, a map from zero-based pin indices to local
direction masks (up 1, right 2, down 4, left 8). Omitted entries allow every side;
zero disables automatic side contacts. Directions follow instance rotation and
mirroring. Saved wire endpoints always connect. `set_pin_connection_directions`
accepts `symbol`, `pin` and `directions` (`"up,right"`, `"all"` or `"none"`); the
symbol editor exposes the same directions. New automatic wires use these directions.
User symbols can also supply `pin_label_sides`, a map from zero-based pin indices to the
side (`left`, `right`, `above`, `below`, in the symbol's own orientation) that the
automatic placement tries first for the designation of that connection point; other
sides follow where it is taken. `set_pin_designation_side` accepts `symbol`, `pin` and
`side` (one of these or `auto`); the symbol editor exposes the same sides.
The page property `page.explicit_wire_junctions` makes endpoint-to-interior crossings
nonconductive unless a junction connects them, and device ports connect only to
authored wire endpoints. Internal rail attachments and junction ports retain side
contacts. Junction dots and open-end checks use the same rules.
`device_box_roles` adds `SymbolInst.box_role` to device boxes: `extension` adds connection points to
the device of the box's tag, `view` shows connection points it already has and connects them across
pages by device and designation; the default `device` is left out of the file.
An interruption instance can store `function.connection_scope` in its `values`.
Points connect and cross-reference only others with the same scope and label;
an empty scope retains the existing project-wide behavior. The label stays the
displayed name. This property is editable through the property database in the
editor and the shared CLI/MCP property commands.
User symbols can supply `fluid_ports`, a map from zero-based pin indices to
`supply`, `pressure`, `working`, `exhaust`, `return`, `pilot`, `suction`, `leakage`,
`measuring` or `passage`. An omitted entry keeps designation-based inference.
These roles survive library copies, portable macros and project serialization;
`list_symbols` exposes them and `set_fluid_port_role` edits or clears an entry
(`role: "automatic"`) through the editor's Plugins pane, CLI and MCP. The symbol
editor also offers the role on the selected fluid connection point.
`FieldKind::TagName` displays the device name without inherited structure while
remaining linked to the instance tag. Plot frames can set `visible: false` when
imported artwork includes its own border and title block; paper geometry remains
available. `ZeroBasedNumbers` is supported for source drawing column labels.
PNG drawing images, including palette images and transparency, export to PDF with
an image soft mask.
`Func::Graphic` keeps decorative artwork outside device identification and netlist
evaluation while retaining editable symbol primitives.

Project symbol definitions can contain an `Image` drawing primitive. It carries a
file `name`, base64 encoded `data`, and four `corners` in
local symbol coordinates, ordered top left, top right, bottom right, bottom left.
The editor and SVG/PDF output apply the symbol's
rotation and mirror to these corners. Existing drawing primitive representations
are supported alongside images.

User symbols can specify a `domain` of `Electrical`, `Fluid`, or `Process`.
Older symbol files default to `Electrical`. Fluid and process connection points
participate in fluid nets, and connecting them to an electrical pin is reported as
a mixed net.

`Field` primitives accept an optional `angle` in degrees using the same convention
as symbol text. Omitting it keeps the historical horizontal-label behavior. Their
`kind` can also be `{"Pin": 0}` (zero-based pin index), which follows the placed
instance's connection designation. A terminal's displayed designation uses `Label`.

The `Auxiliary` function represents an additional device function with electrical
pins and a cross-reference to its main function, without inventing a contact type.
`Junction` has no device tag and connects only the paths listed in its bridges.
Its connection points are local routing nodes and are excluded from device
endpoints in the netlist.

Wires can set `hide_labels: true` when their wire numbers and cable/core labels
are already drawn as separate annotations. Electrical properties and reports stay
available. The wire properties panel and `update_wire` command can restore the
automatic labels; new wires show labels by default.

A complete example is in [`examples/plugins/page_notes`](../examples/plugins/page_notes).

### CAD drawing coordinates

The CLI/MCP `import_dxf` and `import_dwg` tools return `source_bounds` (`min` and
`max` points in decoded drawing millimetres, Y up) and `page_origin` (the page
position of the source top-left bound), alongside `scale`. For an imported page
point `p`, its source coordinates are `source_bounds.min.x +
(p.x - page_origin.x) / scale` and `source_bounds.max.y -
(p.y - page_origin.y) / scale`. This includes the drawing's unit conversion and
permits external importers to apply an authored viewport. Existing page placement
and parameter defaults remain unchanged.

### EPLAN window macros

The drawing plugin accepts PXF window macro XML with `import_ema` (parameter `xml`). Its result lists native symbol definitions, function types, variant IDs, multi-device macros, and unresolved references. Reimport preserves locally edited definitions. The `place_part` command accepts an optional `variant` symbol key: an imported variant of the part, or any symbol of the project (one drawn or imported from KiCad) whose connection points are those of a function of the part. The CLI and MCP file tool `import_eplan_symbols` reads an EMA, an EDZ, a companion article XML, or a vendor folder with a selected part number; without a part number it imports every window macro below the folder, with one report per file. The symbol library holds no 3D models: a 3D window macro on its own gives its model to the project part named with `part`, otherwise its size is only reported. A 2D window macro does not use `part`.

`import_eplan_symbol_definitions` (drawing plugin) reads the symbol definitions `user:eplan-lib:LIBRARY:NUMBER:VARIANT` of an EPLAN project export (parameter `xml`, the PXF text). `symbols` names them (`IEC_symbol/20/0`, `IEC_symbol/20` for all variants); without it the command reads the masters the project's parts' macros could not map that have no definition yet, and with `refresh` also the project's definitions. Its result lists the `keys` read, the `added` count, the `replaced` keys and the symbols `not_found`. `import_eplan_symbols` passes a project export file to it.

`product_designation_fields` advertises `Prim::Field` kind `{"Product":N}`. It displays the final N product designation levels of the current instance tag, excluding function and location aspects; zero behaves as one. The field updates after renaming and survives symbol-library and project serialization. The symbol editor exposes the level count; plugins use the same serialized primitive through symbol definitions. Hosts without this feature cannot load these field variants.

`function_text_fields` advertises `Prim::Field` kind `"FunctionText"` and the optional user-symbol `default_function_text`. Shared placement initializes the native instance function text from the library default. Fields render the current instance value, including transformed multiline text; the automatic tag block omits a duplicate function text when an explicit field exists. `list_symbols` returns the library default.

`function_part_selection` advertises function-specific assigned-part references. The `function.part_index` property selects a one-based position in the device parts and records its part number in `SymbolInst.values["function.part_number"]`. Removing earlier parts does not change this reference. A removed selected part yields an empty selection, position zero, and a project issue; setting an existing position repairs it, while clearing the position resets automatic first-part selection. `part.*` properties on a function read only its selected part; device properties retain their aggregate behavior. `function.manufacturer` supports an explicit editable override with selected-part fallback, and `function.selection_text` retains authored selection text independently of catalog type numbers. The registered `list_function_parts` command returns every function’s selected part and editable attribute values for batch inspection.

`part_pictures` lists the placeholders of part pictures (`Prim::PartPicture`): their `source` (`{"part": n}`, the n-th part of the device, 1 its main part, or `"function"`, the part of the function), their local `corners` and the file name of the `fallback` image drawn when the part has no picture (null: nothing). The renderer fits the part's picture into them keeping its aspect ratio, upright. `property_blocks` advertises `Prim::PropertyBlock` with ordered `Property(key)`, `Field(FieldKind)` and `Text(value)` rows, local `pos` and `step` vectors, font `size`, horizontal `anchor`, text `angle`, `align` (`Start`, `Middle`, `End`) and optional RGB `color`. The shared canvas/export renderer resolves properties on the original full-tagged function, skips empty values, and flows every line before applying symbol transforms. User-symbol `default_values` initializes editable instance properties during shared placement; `list_symbols` exposes defaults and blocks. The symbol editor supports creation and editing of blocks and default properties.

The `wire_type` project feature preserves conductor construction on `Wire.wire_type`.
`update_wire` accepts `wire_type`; `list_connections` returns it for each physical
connection. The editable connections table appends Wire type after its original
nine columns; connection reports include the same value. Empty means unspecified.

Connection classes (`Project.connection_classes`: `name`, `color`, `cross_section`,
`wire_type`, `description`) give wires shared values without joining their nets. A wire
refers to a class by name (`Wire.class`), a connection definition point gives its
connection the class it holds (`ConnDef.class`); both are empty and left out of the
file when no class is used. A wire's colour and cross-section come from the project
default, then the potential, then the class (the wire's own, else that of a wire joined
to it), then what is set on the wire, a wire joined to it or its definition point, the
nearest winning; renaming or removing a class whose wires lie on released pages is
refused unless `start_revision` is given; `get_page` (`resulting_color`,
`resulting_cross_section`), the wire list, the wire colours on the pages and the colour and cross-section wire labels read them the same way,
and `list_connections` takes the class's `wire_type` where the wire has none. Cable cores
keep the values of their cable. `list_connection_classes` lists the classes with their
number of wires, `set_connection_class` creates or changes one (`new_name` renames it
and its wires), `remove_connection_class` removes one: its wires and definition points
lose the class and take their values from the potential or the default again
(`wires_released`). `update_wire` and `add_connection_definition` take `class` (empty:
none; an unknown name is refused).

The `physical_wire_routes` feature advertises contact-aware conductor tracing.
`list_connections` includes `route_traced` and `wires` (native page ID and wire ID).
Each connection also has a `key`, its two connection points sorted, written
`<symbol id>:<pin>-<symbol id>:<pin>` (pin index from 0): exchanging the ends, a
rename and a move keep it, reconnecting an end changes it. The points of a net of three or
more without drawn routes (`route_traced` false) are chained in their order on the pages and
in the enclosures: another device in the net, another order of the pages or another place can
give other pairs, and so other keys. Parallel cable cores between the same two points are
connections with the same key. The object `connection:<key>` names the pair of points; it has
properties only in a report definition with `"root": "connection"` (`from`, `connection.from`, …).
A connection definition point (`ConnDef`) is bound to its line: `line` is the ID of its
wire and `t` the share of the wire's drawn length from its end `a` (0 to 1); `pos` stays beside
them for builds that do not know the binding, and a point without a line is bound by its
place when the project is opened. Moving, stretching, bending or rerouting the wire, splitting it
by an inserted symbol and joining it with a wire in line keep the point on its piece of
the line; a point on no line is reported by the check `orphan_definition_point`.
`targets` is kept in the file, nothing acts on it yet; `fixed` marks a number set by hand.
`place_definition_point` places a point by `line` and `t` (refused outside 0 to 1 or for a
wire not on the page); it takes the values of `add_connection_definition`. With `line` 0
it places a point on no line that pre-plans the connection between `from` and `to`, two
connection points written `<symbol id>:<pin>` (refused for an unknown one or the same one
twice): `list_connections` lists that connection with the values of the point and no
`wires` while no drawn connection has its key, and a point whose connection point is gone
is reported by `orphan_definition_point`. Planning the same connection again
changes its point; a planned point whose connection is drawn is reported by
`conflicting_definition_points`. Automatic numbering does not give its number to
another connection.
The cores of a cable carry connections by key (roadmap 2.29): `assign_core` (`cable`, `core`,
`connection` as the `key` of `list_connections`; without it the core is freed) refuses a
connection another core carries, `set_core_spare` marks a spare core, `add_shield` (`extent`
`all`, `group` with the `cores` it covers, or `external`) and `remove_shield` edit the shields,
and `list_cable_cores` lists cores and shields with their IDs. A pasted cable carries no
connection. The check `cable_cores` reports a core whose connection is not drawn, a connection
carried by two cores, and data or a group shield on a core the cable does not have. Wires keep
their `cable` and `core` until the cores are read instead.
The number of a connection is on its definition points (placed points first: on a
connection between two connection points the one nearer its source along the wires, else
the lowest ID), never on its wires; the check `conflicting_definition_points` reports a
connection whose placed points give different values (it replaces the check
`connection_definitions`). On its wires there is no number: placing or changing a point puts its other values onto the
wires (`wires_changed` counts them) but not its number. `update_wire number=` and wire
numbering write the number onto the points of the connection; a connection without one gets
a point placed for its number (`hidden: true`, drawn only as the wire number). The wire
numbers of an older file move onto such points when it is opened.
`get_page`, `trace_wire_routes` and `update_wire` answer the number of the points.
When `route_traced` is false, the wire list is the existing net-wide property scope,
not a demonstrated point-to-point path. Explicit-junction pages keep wire-local
vertices separate until a valid endpoint, junction or directional pin contact joins
them. These rules also apply when a crossing belongs to one net by another route.

`trace_wire_routes` accepts `routes: {"pairs": [{"from": {"symbol": 12, "pin": 0},
"to": {"symbol": 34, "pin": 0}}]}` and returns an ordered result for each pair.
It traces exact local drawn endpoints, including virtual interruption points,
without jumping between equal potential or interruption names. Each result has
`route_traced` and `wires` with native page/segment IDs and their conductor properties.
This verifies a particular branch even when the physical wiring list chooses another
valid path through a named net. An invalid or disconnected endpoint has no traced route.

### Complete PLC module channels

The `multi_channel_plc` project feature advertises `UserSymbol.plc_channels`, also exposed by `list_symbols`. Each channel definition contains a stable `key`, zero-based directional `index`, optional `input` direction, `analog`, `data_type`, `designation`, zero-based physical `pins`, and an optional `signal_pin`. Existing single-channel `plc_channel` metadata remains supported. A single PLC connection point without channels (`plc_in`, `plc_out`, `plc_ai`, `plc_ao` and their copies) states its direction and signal in `UserSymbol.plc_point`: `digital_input`, `digital_output`, `analog_input` or `analog_output`, also exposed by `list_symbols`.

Channel instance values use one-based property keys `function.plc_address[1]`, `function.plc_symbol[1]`, `function.plc_comment[1]`, and `function.plc_data_type[1]`. Library definitions should leave configured addresses and signal names empty. Property blocks can reference these keys to display current configuration. `get_plc_points` returns a row per channel with its physical pin indices; `set_plc_channel` edits one channel using a symbol ID and a zero-based channel index. PLC table row keys use `symbol_id:channel_index` for complete modules and retain numeric symbol IDs for legacy single points. Blank and directionless channels are excluded from PLC tag exports.

### Linked PLC channel representations

The `linked_plc_channels` feature adds `SymbolInst.plc_bindings`, a map from zero-based channel indices to `{group, primary}`. A nonempty group identifies the same logical channel across representations with the same full device tag. Set `primary` on the electrical representation whose physical pins and location should be used for I/O navigation. Different full device tags keep copied devices independent.

The PLC overview, hardware counts, tables and tag exports use logical channels. Channel edits, indexed channel property edits, card readdressing and symbol-table import update all linked views; a released view rejects the whole channel edit. Existing authored values remain stored on each view. Empty displayed fields can fall back to another linked view. `get_plc_points` returns logical I/O rows by default; `representations:true` returns all schematic representations with their own stored values, physical pin indices and binding metadata for lossless import verification.

The `plc_channel_indices` feature adds optional `ChannelBinding.index`, the card-relative hardware channel number. Store the module overview's hardware number on every linked view, even when an electrical view contains only one local channel. `get_plc_points.hardware_index` exposes this number separately from the symbol-local `channel` index used by `set_plc_channel`. Readdressing and the logical channel designation use the hardware number. Older bindings without an explicit number fall back to the most complete linked module definition, keeping continued projects usable after sheet reordering.

Parts representing complete PLC modules use one `FunctionTemplate` per channel, with `PlcInput`, `PlcOutput`, `PlcAnalogInput` or `PlcAnalogOutput` and that channel's physical pin designations. Leave reusable signal descriptions empty. Native function usage and reserve calculations count linked schematic channels once and exclude cabinet graphics. `list_device_descriptions` includes analog function capacities; `list_unplaced` recognizes occupied module channels by hardware identity independently of configured address text.

`set_plc_card` preserves authored channel addresses for metadata-only changes. Supplying `start_byte`, `output_byte`, `readdress:true`, or a Rockwell `slot` rebuilds addresses from configuration. An imported head description with empty ports and no configured bus keeps an empty port list; it does not acquire an inferred PROFINET interface.

Racks are rows of their station (`racks` of a station in `get_plc_hardware`: number, slots, part). `set_rack` creates or changes one, `remove_rack` removes it and leaves its cards on the station without rack. A card refers to its rack by a hidden ID; `set_plc_card` takes the rack number of the card's station and creates the rack when the station has none of that number. `plc_hardware` reports a card on a rack its station lacks and a slot beyond the slots of its rack.

Address areas (`areas` of a module in `get_plc_hardware`, as `I0:16`: inputs or outputs, start byte, size in bits) are derived from the start bytes and the description of a card. `set_plc_card` takes `areas` to store them, which sets the start bytes too; a new start byte moves stored areas with it, and an empty text goes back to the derived ones. `plc_hardware` reports two cards of one address space whose areas share a bit. `terminal_strips_and_plc` reports a symbolic address used by more than one point of an address space, without regard to case.

Station scheme conversion includes complete-module digital channels and their linked representations. It retains each configured address offset and signal name. Custom address text that is not a supported digital address remains unchanged.

The `explicit_panel_mounts` feature supports `EnclosureKind::Assembly`, an open mounting canvas without implicit shell or plate geometry, and `ItemKind::MountingPlate`, an explicit item with authored position, size and thickness. Explicit plate items also suppress the default plate of a cabinet. Coordinates remain in the enclosure's common frame. `PanelItem.mounted_on` references another item in the same enclosure; `mounting_explicit:true` distinguishes an explicitly free item from legacy inferred rail placement. `rail_mount_override:true` retains the instance datum through native loading and part refresh. `rail_vertical:true` measures the cross-rail datum along x instead of y.

Use `add_enclosure` / `set_enclosure` with `assembly:true`, `place_mounting_plate`, and `set_panel_item` with `mounted_on`, dimensions, `rail_offset`, `clip_on`, `rail_vertical` and `rail_mount_override`. Parent moves and depth changes carry descendants once, including nested supports. Explicitly detached items keep their position. Item lists expose the mounting fields. Portable and pattern copies remap internal mounting references; deleting a support detaches surviving children. Both horizontal and vertical rails support snapping and arrangement. Original project data without these optional fields retains legacy behavior.

The `individual_panel_terminals` feature adds `PanelItem.terminal`: a nonempty designation binds a footprint and its own part to one terminal of a strip. Empty retains whole-strip layout. Physical points, meshes, virtual wiring and 3D cable endpoints resolve each terminal separately; ambiguous repeated placements do not select an arbitrary item. Function-specific selected parts also drive terminal strip layout. `place_panel_device` creates an explicitly dimensioned device or terminal; `set_panel_item` can edit its terminal designation. `get_panel_points` exposes generated or exact physical points through the shared API.

The `explicit_panel_geometry` feature retains `PanelItem.single_part`: the footprint represents only its own catalog part even with no terminal designation. Missing catalog dimensions can generate non-exact connection points using the instance footprint, without rewriting the catalog. Multiple physical views resolve by selected article only when unique. `Enclosure.no_implicit_plate` suppresses the default plate, while `mounting_origin: [x,y,z]` gives an explicit mounting-face datum in enclosure coordinates. Open assemblies default to the zero datum and full canvas extent; their routing spaces have no cabinet walls. The add/set enclosure commands expose `implicit_plate`, `mounting_origin` (object with x/y/z; empty resets) `mounting_size` (object with width/height for a plate that is not centred; empty resets) and `door_hinge` (`left` or `right`, the edge the door is hinged at seen from the front), and device placement/edit commands expose `single_part`. Explicit plates contribute their own part to the material list.

The `mounting_planes` feature preserves `Enclosure.planes`, the mounting planes of a cabinet (`id`, `name`, `kind` `plate`, `partition` or `swing_frame`, the face `base` they are parallel to, `x`, `y`, `w`, `h`, `distance`, `thickness`, `part`, `standoff` (empty: the catalog stand-off as long as `distance`), `hinge`), and the face value `{"Plane":[id, side]}` of the items on side 0 or 1 of such a plane; their coordinates are measured on the sheet as that side is seen. Use `add_mounting_plane`, `set_mounting_plane`, `remove_mounting_plane` and `list_mounting_planes`, and the face keys `plane1a`, `plane1b`, … wherever a command takes a `face`; `mount_in_rack` takes `side` `rear` for the rear rails of a 19-inch rack. A host without the feature cannot read a project that uses mounting planes.

The `internal_separation` feature adds the plane kind `barrier` (a cover of insulating material that divides the cabinet like a `partition`) and `Enclosure.separation`, the form of internal separation of a cabinet to IEC 61439-2 (`Form1`, `Form2a`, `Form2b`, `Form3a`, `Form3b`, `Form4a`, `Form4b`; absent: not declared). Use `set_enclosure` with `separation` (`2b`, empty to clear) and `list_compartments`; the check `separation` reports what the form does not allow. A host without the feature cannot read a project with barriers.


The `cached_impossible_routes` feature adds `layout.routing.reuse_failed_searches` (default false), also exposed by the `routing_rules` command. A project can explicitly retain impossible ahead-search results after channel fill changes instead of repeating exhaustive searches. Ordinary projects keep the existing retry behavior. Successful cached routes still require capacity and clearance checks.

The `literal_part_quantities` feature adds `PartRef.total`. A true value makes `count`
the literal quantity for the whole device/strip (including an explicit zero), instead
of multiplying terminal articles by strip positions. The default false preserves
legacy counting, including the legacy zero-as-one default. Primary automatic and
additional literal references may use the same article number; their quantities
add, so newly drawn terminals still increase primary material without multiplying
spares. Literal material-only devices also appear in `list_devices` and the BOM.
The shared `add_device_part` and `set_device_part_quantity` commands expose both
count and mode; the latter uses a 1-based assignment index. The device parts editor
also exposes the total quantity flag. Zero literal references contribute no function
capacity, pieces, weight, heat loss or material quantity.

Every `PartRef` is a row of its device with an `id` of its own (roadmap 2.22), a `role`
(`main`, `further` or `accessory`; at most one `main` per device) and, for an accessory,
`accessory_of`, the id of the row it accompanies. A row written without an id gets one
when the project syncs its ids, with its role from the part data. `list_devices` gives
`id` and `role` for every row. `replace_device_part` gives a row another part and keeps
its id; `remove_device_part` removes a row with its accessories. A project with part
references is written in the newest file format. A part's `required_accessories` (a
subset of its `accessories`) come with it: `select_part` adds those its main row lacks as
accessory rows of it, unless the setting `project.skip_required_accessories` is on, and
lists them as `accessories`; `add_accessories` adds those a device still lacks; the check
`required_accessories` reports a part without one. `replace_part` and `replace_device_part`
add those of the new part in the same way.

A function keeps the function template it was paired with: `template` of its symbol, the
template's number among the templates of the device's parts (from 1; 0 or missing is none).
The pairing takes it before the connection point designations, and `select_part` sets it on
the functions it pairs. `open_templates` lists the templates no function fills, each with its
`template` number; `unpaired_functions` lists the functions no template provides;
`place_open_template` places a function from an open template (without `template` the first
one) at `page`, `x` and `y`, with the template's designations, and sets its `template`. A
project with such a function is written in the newest file format.

`Enclosure.device_tag` binds a physical body to its primary device assignment, like
the `tag` on a structural panel item. Their primary automatic article is counted by
the physical layout, with additional literal articles counted separately. Changing
the physical article through `set_enclosure`, `set_panel_item` or profile replacement
updates its primary assignment and function part bindings while retaining literal
spares. Add/set enclosure commands expose `device_tag`; item edits expose `part`.

The `material_ownership` feature adds `owner_device` and `bom_excluded` to panel items
and enclosures, exposed by the panel query and editing commands. Ownership records
the device accounting for an article and never changes `mounted_on`. A placement
exclusion suppresses only its physical material entry; the editable device properties
`device.material_owner` and `device.exclude_from_bom` retain material-only devices
and can suppress all material assigned to a device. Ownership references follow
device renaming. Reusable panel macros clear external owner tags and retain explicit
placement exclusion. Panel queries expose `mounting_height` above the explicit
support (null if unknown); generated standoffs of rails on an explicit support use
that height and require
`layout.hardware`, rather than treating the support thickness as a spacer.

Cabinet device bindings also participate in `list_devices` and the material list
when no schematic function is drawn, independently of any additional articles.
An individually placed terminal not yet represented in the schematic contributes
its primary part once per terminal designation. Repeated physical views and newly
drawing the same terminal do not add another piece. Existing whole-strip placement
keeps its schematic terminal expansion.

The `portable_macro_materials` feature guarantees that portable macro insertion
preserves device property values and distinct automatic
and literal references to the same article, including zero. When extending an
existing device, missing reference modes and properties are filled while local
quantities and property values remain unchanged. Articles the device does not use are
added only when it has none yet or when a function of the clip selects them, unless explicitly opted in below. Material owners within a clip
follow target page structure and collision renaming; external owners are cleared.
Incoming device tags are reserved before allocating replacements, including
material-only existing tags. Conductive auxiliary views follow their master tag.
Device property placeholders resolve together with macro tags and part numbers.

The `explicit_macro_part_additions` feature adds optional `Clip.device_part_additions`, a map of device tags to article-number arrays. It explicitly requests adding missing **literal** accessory references already present in the clip's matching `devices[tag].parts`. It cannot add an unassigned article or an automatic reference, replace an existing article, or overwrite a local quantity. Without this map, paste and macro insertion keep the existing-device rules above. Tags and numbers support macro parameters, target structure and collision renaming. This is insertion intent, not an instruction to change the project's ordinary copy/paste defaults.

The `per_wire_junctions` feature adds optional `Wire.explicit_junctions`: omitted
inherits `page.explicit_wire_junctions`, true requires authored junction contacts,
and false permits implicit T contacts. Implicit wire-to-interior joins require
both conductors to permit them; explicit junctions and saved endpoints still
connect. Pin-side attachments use the individual conductor policy. An explicit
wire also enables drawn physical targets on its electrical net.
The shared add_wire, connect, route and update_wire commands accept
`junction_policy: inherit|explicit|implicit`. update_wire returns that policy;
page queries and portable clips retain the optional native field. The editor
offers the same choices in wire properties. Inserting an explicit macro never
changes the page setting or other wires. Scan caching tracks policy edits, and
wire cleanup and collinear merging preserve different policies and properties.

`apply_cable_part` (`cable`, `part`) applies a project or built-in catalog part to
an existing cable. It uses the same operation as the editor, including type,
supplied core names and cross-section, and `Outer diameter` from technical data
in millimetres. Missing or invalid diameters reset the override to zero so routing
uses its estimate. It returns the configured cable fields and `diameter_mm` (zero
means estimated), and rejects unknown cable or part names without changing state.

`list_cable_parts` takes no parameters and returns the available cable articles
from project parts and the built-in catalog, sorted by number and without
duplicates. Project definitions take precedence, including a local change of
product group. Rows include number, type, description, manufacturer, supplied
cores and cross-section, and a positive declared `diameter_mm` or null. The
editor uses the same precedence with its configured parts database.

The `portable_cables` feature carries cable inventories and their referenced local
parts in `Clip.cables`. Copy/paste and macro insertion allocate fresh cable IDs
and collision-free tags in the destination structure, consistently remapping
marker symbols, wires, connection definitions and cable definition lines. Core
assignments are retained only for cables owned by the clip. Legacy clips without
cable definitions continue to clear wire/core references. Cable text fields also
support native macro placeholders. This behavior is shared by all frontends.

An explicit function article reference can resolve the matching cable article
when the same tag also has an ordinary device material record. The selected
article must match an actual assignment; unknown references remain invalid.
Cable material stays in the cable inventory rather than being duplicated in
the ordinary device bill of materials.

Physical connection results can contain the same endpoint pair more than once
when separate cable cores have distinct simple drawn routes. Each connection
retains its own wire IDs and cable/core properties for reports and routing. A
dangling spur is not treated as an additional complete connection. The existing
connection commands and report registry expose this behavior in every frontend.

The shared `apply_cable_part` command updates explicit placed-function references
that belonged only to the previous cable article. References to an ordinary
device article under the same tag, and invalid or unrelated explicit references,
are preserved. The cable editor uses the same core reference operation for
catalog selection and direct part-number edits. Length and conductor assignments
are retained when applying catalog cable data.

The `macro_definition_parameters` host feature extends native macro placeholders
to portable symbol definition letters, default labels/function texts/properties,
pin labels, text primitives and literal attribute-block rows. Symbol keys, property
keys, encoded images and raw source metadata retain their identity. Resolution
operates on a clip copy before installation and is shared by desktop, CLI and MCP.
Importers converting source template parameters should require this feature so
older hosts do not leave static graphics inconsistent with resolved instances.

`insert_macro` accepts optional `values`, an object mapping placeholder names to
strings. It resolves instance and portable definition fields together before paste;
unknown placeholders stay literal. Invalid non-string values fail before any edit.
Omitting the parameter preserves existing unresolved template text. This option is
available through the shared registry in every frontend.

`macro` may also be a macro library (the editor's JSON export): `name` picks the
macro, which may be left out when the library holds only one, and `variant` one of its
variants (default the first). A window macro is pasted at `x` / `y` and recorded as a
macro box (the answer's `macro_box`), as when placing it in the editor; a page macro is
inserted as a new page after `page` (the answer's `page`). `make_macro` returns the
macro of items of a page (`ids`) or of the whole page with the symbol definitions,
devices, cables and parts it uses, without changing the project.

The `parallel_cable_cores` host feature confirms that physical connection consumers
retain distinct authored parallel core routes. Importers must check the running
host as well as any separate verification CLI before accepting circuits containing
assigned cable cores; a newer verifier cannot update an older editor's report engine.

The `page_property_blocks` feature resolves project/page properties in symbol
attribute blocks using their placed drawing context. Other fields retain function
selection, including the selected part article. Read-only `page.local_name` returns
the page number without its section prefix; `page.section_pages` counts pages in
the same section (top-level pages form section zero). Both update after edits.

The `page_template_values` feature retains a page template's `values` map when
saving, exchanging and inserting it. Empty legacy maps remain compatible. The
shared list_page_templates command returns these defaults, and every frontend
applies them through the same insertion operation. Importers should check both
features before supplying reusable source frames with editable context fields.

The `page_frame_fields` feature adds computed `page.section_last_number`,
`page.previous_local_name` and `page.next_local_name` properties. The last number
uses natural ordering; adjacent pages follow the editable order of their section,
with empty values at either end. For sheets 11 through 23, the page count is 13
while the last number is 23. Insertions, deletions and renumbering update these
fields. `page.function_designation` and `page.location_designation` include the
`=` and `+` aspect signs, including bare signs for an unconfigured aspect.
These read-only properties are available through the shared property registry,
symbol attribute blocks, free-text placeholders and title-block forms.


The `function_cable_references` host feature provides the editable Function
property `function.cable`, containing the full cable tag for a placed marker.
Renaming the cable through the cable table or editor updates these references,
matching marker tags, wire assignments, connection points and definition lines,
including inactive model options. Ordinary device symbols sharing a tag remain
separate. Deleting the inventory entry clears its explicit marker association and
core assignments, removes its owned route and accessory definitions, and retains
ordinary device endpoint places. Portable macro/clipboard content carries the referenced cable
and maps the association to the fresh pasted cable tag. Use `set_properties` on
`function:<symbol id>` to edit the association; existing registry operations apply
equally to desktop, CLI and MCP.


Cable tag cells (`table_set`, table `cables`, column `Cable`) and the cable manager
use the same atomic `ops::rename_project_cable` operation. It trims the entered
tag, validates its designation, refuses duplicates and released drawing changes,
and updates references only after validation. The cable manager keeps draft text
outside the project until Enter or focus loss; Escape cancels the draft.

A function with an explicit `function.cable` reference resolves its selected and
assigned primary article through that cable inventory entry. A changed, cleared or
missing cable article is reflected immediately, including direct cable property
and table edits. Cached function part selections do not shadow this association.
Ordinary function article selection keeps its existing explicit-reference rules.


The `cable_property_blocks` feature resolves Cable-class rows in symbol attribute
blocks against the symbol's explicit `function.cable` reference. A missing explicit
target stays unresolved; symbols without that reference retain the legacy
same-tag cable context. This context also applies to placed cable properties and
is shared by the canvas and exports. The symbol editor offers Cable properties.
Placed Part-class properties resolve the function's selected catalog article,
including the current linked cable article and non-primary device assignments.

Hosts advertising `placed_wire_labels` retain `Wire.labels` even when
`hide_labels` suppresses automatic labels. Each layout contains `kind` (`Core`,
`Cable`, `Number`, `Color` or `CrossSection`), attachment fraction `along` (0..1 from a to b),
`offset` in drawing mm, `size`, `anchor`, `angle` and optional RGB `color`.
Text comes from the current owning wire; `Color` and `CrossSection` show the
resulting value, the `resulting_color` and `resulting_cross_section` of `get_page`:
the wire's own, else one set on another wire of its run, else a cable core's from its
cable and core designation, else the potential's, else the wire defaults (PE never
takes the default colour, and a defined potential without a colour does not fall back
to the defaults). Hosts advertising `wire_cross_section_labels` know the kind
`CrossSection` and draw these resulting values; hosts without it cannot load a project
with that kind. A kind the host does not know otherwise loads as `Unknown` and draws
nothing. `update_wire` accepts
`labels: {"items": [...]}` to replace the layouts, or an empty items array to
remove them. Invalid layouts reject the entire command. Labels follow their
wire during editing and are redistributed once when routing creates new legs.

Unattached core markers can retain independent editable text in the indexed
`function.cable_core[1]` through `[64]` properties. Importers should use placed
wire labels for markers that reference an actual physical wire, so wire core
edits change the displayed text automatically.

`rename_symbol_device` accepts a placed symbol `id` and `new_tag`. An explicit
`function.cable` reference matching its displayed tag selects the cable inventory;
ordinary shared-tag devices remain independent. Missing cable targets, duplicate
cable tags and released drawing references reject the operation. The editor's
selected-function rename uses the same operation. `rename_device` follows the
cable inventory when no ordinary device identity shares that tag. Material owner
references follow cable edits only while the old tag has no ordinary device identity.
Renaming a device or cable can retain an unchanged imported prefix containing
spaces; the new final device name still follows the normal tag validation rules.

A tag edit has two scopes (issue #1132). `update_symbol` with `tag` changes the
device of that function only: it leaves its device and joins the device of the new
tag, which is made when missing, with what is set on it (properties, connection
points, further placements and, as the main function, the parts of the device and its
panel item). A device left without functions is deleted in the same undo step; a
device whose only function moves to a free tag is renamed and keeps its id. Joining a
device that exists is one undo step, and the checks report what does not fit (two main
functions, auxiliary functions without main function). `rename_device` and
`rename_symbol_device` rename the device: every function, part, panel item and cable
end follows it.

`delete_device` takes a device `tag` and deletes the device from the whole project:
its functions on all pages, its places in the panel layout and its device data. Pages
that cannot be edited keep their functions (`kept`). Delete completely in the editor
(Ctrl+Delete) uses the same operation; a terminal selected there goes alone.

### Explicit cabinet orientation

Hosts advertising `explicit_panel_rotations` preserve optional numeric
`PanelItem.rotation` values 0, 90, 180 and 270 (clockwise in the face plane).
Negative multiples of 90 are accepted and normalized. Missing values preserve
legacy dimension inference; explicit zero suppresses that inference. The saved
`x`, `y`, `w`, `h` remain the already oriented footprint. Importers must not rotate
those dimensions a second time. Graphics, meshes, connection point positions and
exit directions, assembly accessories and exact drilling patterns follow the angle.

`set_panel_item(rotation: ...)` changes orientation without moving or resizing the
footprint. `infer_rotation: true` clears the explicit angle; supplying both is an
error. Item queries return `rotation` and `effective_rotation`.
`arrange_panel_items(action: "rotate")` turns selected items 90 degrees around their
centres and swaps width and height, matching the editor Rotate action.

Optional boolean parameters in the editor offer Use plugin default, Enabled and
Disabled. The first omits the argument so external plugins retain their documented
defaults; explicit false remains distinct from omission in every frontend.

### Symbol definition revisions

`merge_symbol_definitions` accepts `definitions: {"items": [<UserSymbol>, ...]}`.
The complete batch is deserialized and validated before any change. It returns
`keys`, one resolved key per input in source order, and `added`, the number of new
definitions. Identical typed definitions reuse their existing key. Conflicts try
`<original>_import_1`, `_import_2`, and so on, reusing an equal existing revision.
Existing definitions and page instances remain unchanged. Two inputs sharing an
original key can return different revision keys, so importers should map references
within each incoming clip rather than build one global map of original keys.

The editor, CLI, MCP and external plugins all use the same registered command.
Native typing normalizes default fields and numeric precision before comparison;
importers should use this operation instead of comparing raw saved JSON objects.
This is the same core operation used when pasting portable macro definitions.

### Authored plot frames

Hosts advertising `plot_frame_artwork` accept `forms.frames[].artwork`, an array
of symbol drawing primitives in paper millimetres. Nonempty artwork replaces the
generated border and title block; `visible` controls the complete frame drawing.
Property blocks resolve live project and page properties for each page using it.
Artwork belongs to the reusable frame and is not selectable circuit content. Primitives with a `color` (paths, circles, texts, property blocks: a coloured logo) keep it; the others are drawn in the frame colour.
The shared `set_frame` command accepts optional JSON `artwork: {"items": [...]}`; an empty items array
restores the generated frame. `list_frames` includes the artwork. Canvas, frame
preview and exports use the same renderer. Older project files keep generated frames.
Texts of the artwork fill the title block placeholders and `{frame.column}` /
`{frame.row}` (the column and row at the text). Hosts advertising `plot_frame_numbering`
accept `forms.frames[].column_numbering`:
`"page"` (left out), `"project"` or `{"structure": "Function"}` (an aspect: the columns
count on over the pages with the same identifiers of it and the aspects above it);
`set_frame` and `list_frames` take and give it as `page`, `project` or the key of an
aspect (`function`, `location` …). The field is optional; `API_VERSION` is unchanged.

### Title block images and text styles

Hosts advertising `title_block_images` accept `Image` elements in title blocks
(`forms.title_blocks[].items`) and in drawn report forms (`layout.header`, `layout.row`):
`{"type": "Image", "a": {…}, "b": {…}, "picture": {"file": {"name", "data"}, "px": [w, h]}}`
with a base64 PNG or JPEG fitted into the rectangle `a`..`b` keeping its aspect ratio.
Without `picture` the element shows `info.logo` (same shape as `picture`), the project
logo that the cover page also shows: above the project name, or fitted into
`info.cover_logo` (`x`, `y`, `width`, `height` in mm from the top left corner of the
drawing area; command `set_cover_logo`). `Text` elements take optional `bold`, `italic`,
`angle` (degrees, counter-clockwise) and `width_factor` (0.1 … 10, left out: 1). Placeholders `{page.previous}`, `{page.next}` and
`{rev.N.name|date|author|description}` (N-th last released revision) are filled like the
others. The shared commands `list_title_blocks`, `set_title_block` (elements as
`items: {"items": [...]}`), `rename_title_block` (the pages, page templates, plot frames and page types that
chose the title block follow), `delete_title_block` (they get the default),
`set_default_title_block`,
`title_block_from_dxf` (read from the `content` of a DXF drawing) and `set_page`
(`title_block`) edit them; the command line adds `add_title_block_image` and
`set_project_info` (`logo`) for image files and `title_block_from_file` for a title
block read from a DXF or DWG file.

### Form conditions, styles, QR codes and stamps

Hosts advertising `form_customization` accept these further fields of
`forms` (all optional, older files and plugins leave them out):

- Every element of a title block or drawn form takes `show: {"filled": "…",
  "page_types": [...]}`: it is drawn only when `filled` (with placeholders) is not empty
  and only on pages of the given types (`schematic`, `cover`, `report`, `mounting`,
  `drilling`, `overview`, `graphic`, `document`). `Line`, `Rect` and `Text` take `color: [r, g, b]`,
  `Line` and `Rect` `dashed`. `{"type": "Qr", "a": {…}, "size": mm, "text": "…"}` draws a
  QR code (byte mode, level M) of the filled text.
- `forms.page_type_title_blocks` maps page types to title block names and
  `forms.frames[].title_block` names the title block of a plot frame. A page uses its
  own title block, else the one of its type, of its frame, the project default, Standard.
  `forms.frames[].title_height` is the height the frame keeps for its title block in mm
  on a 400 mm wide border (left out or 0: 32 mm), e.g. 16 for a one-row title block.
  `forms.frames[].margin_y` is the distance of the border from the top and bottom
  paper edges (left out: `margin`, then the distance on all sides); `right_strip` and
  `bottom_strip` repeat the row labels right of the drawing area and the column labels
  below it (left out: false). `set_frame` stores no `margin_y` for null or the value of
  `margin`, and `list_frames` gives null for a frame without one.
- `forms.stamp` (`draft`, `review`, `approved`, `released`, `size`, `angle`, `color`)
  is a text drawn across every page by the state of the revision workflow; placeholders
  `{rev.status}`, `{rev.approved_by}`, `{rev.approved_date}` and
  `{rev.N.approved_by|approved_date}` give the state and who approved a revision.
- Report forms take `totals` (columns summed below the last row), `hide_sums` (leaves
  out the sums the report makes itself, the prices of the parts list per currency; a
  form otherwise adds them to its total row in place of the report's own sum rows),
  `shade_rows` and `align` (`{column: "Left" | "Center" | "Right"}`); frozen report pages keep them in
  `totals`, `shade_rows` and `align` of their table.

Commands: `set_stamp`, `set_default_title_block` (`page_type`), `set_frame`
(`title_block`, `title_height`, `margin_y`, `right_strip`, `bottom_strip`, `ladder`, `first_rung`,
`rungs_after_page`: the rows of a ladder frame are numbered rungs, one ladder per column, after NFPA 79;
`list_frames` gives `ladder` as null or `{first_rung, rungs_after_page}`); `set_title_block` takes the new element fields. The form library
(file and the parts server library `forms`, `GET` / `PUT /api/v1/libraries/forms`)
also carries `frames`; the command line loads and publishes it with
`parts_company_forms` (with `publish`).

### Live function reference fields

Hosts advertising `function_cross_references` resolve the read-only
`function.cross_references` property from the current native device/interruption
index and reference settings. Property-block rows retain authored placement and
flow while their text follows renamed pages, sections and changed device targets.
Their per-line target-page links survive PDF export; canvas and SVG text use the
same resolver. An explicit field replaces
the automatic reference text; ordinary symbols retain automatic annotations.
Library/ghost previews without project context leave the reference row empty.

The shared `list_cross_references` command returns each function's `id`, `page`,
`tag`, multiline `text` and `references` (`text`, target `page`, null for missing
targets, and `id`, the symbol it leads to, null for a linked fluid device). A function
drawn more than once lists its further placements after the other functions, by
representation type (one of each with `first_only`); a placement refers to its function. Optional `id` and `page` filters use native symbol IDs and page names.
The property is also available through `get_properties` and property pickers;
`set_properties` rejects attempts to freeze its computed value.

### Property paths and queries

A property path names a property of an object: `device.rated_power` (full name), `rated_power` (short name within the object's kind), `device.supplementary[2]` (index) or `device.part.manufacturer` (`.part.` and `.device.` hops to the related part or device). A missing relation has no value; a name no property has is an error.

`query_property` returns the objects of a `kind` (default: the first name of the `path`) whose property has a value or satisfies `compare`: an operator (`=`, `!=`, `<`, `<=`, `>`, `>=`, `~` for contains) and a value read in the type of the property. A quantity takes a unit of its group (`> 5 kW`; without a unit the SI base unit) and is compared in SI; a unit of another group is an error.

```json
{"path": "device.drive_power", "compare": "> 5 kW", "kind": "device"}
```

Each result has `object` (as `get_properties` reads it), `title` and `value`. `define_property` also takes `id` (change that property), `kinds` (object classes separated by commas), `unit_group` (e.g. `power`), `bounds` (`min..max`) and `pattern`, and the type `quantity`; `list_property_definitions` shows `id`, `kinds` and `unit_group`; `rename_property` gives a user property a new key and keeps its `id`, values and placements. Property IDs are written `"client.counter"` (format 2026.12.21): `list_property_definitions` also shows `id_text`, the ID in that form (`"0.65536"`), and `rename_property` takes it as `property`; `id` stays the whole number of the ID (a custom property of client `c` that had the number `(c + 1) × 65536 + k` has that of `"c.(65536 + k)"` now, the same number for client 0). The additions are backwards compatible; `API_VERSION` is unchanged. A later addition: `define_property` takes `overrides` (the levels at which a value may be set, separated by commas: `project`, `function`, `object`; all by default, `library` for none), `set_properties` and `define_function` refuse a value at a level the definition does not allow, `set_project_defaults` sets values for the whole project (the level between the part and the definition default; `get_properties` shows `origin` `project` and `overridden`), and `reset_property` removes the value of an object so that the inherited one shows again. A value stored at a level the definition no longer allows stays in the project but no longer applies, until the level is allowed again; `get_properties` shows the allowed `levels` and the `inherited` value (the one shown without the object's own) of each property, and `unapplied` the object's own value kept at a level the definition no longer allows (`reset_property` removes it). Block properties: `define_property` takes `format` (the text of a format that computes the value, in the format language; a redefinition without `format` keeps the format, an empty one removes it), `list_property_definitions` shows it, `get_properties` shows `error` where a format fails (the value is then `#ERR`), and the command `eval_format` (`object`, `text`) gives the value as `text`, its `type`, the `steps` taken, the properties it `reads` and the `errors`. The command `check_format` (`text`, `class` of the property, `device` by default) checks the text of a format without evaluating it: `ok`, the `errors` (a syntax error with its place, a name no property has), the properties it `reads` and its `cost`, the steps it is estimated to take (the longest way through the compiled format, a path that goes through a set weighted by the size the set may have in the project); `expensive` says that the cost is above the `limit` of 2000 steps, which the check `expensive_formats` reports for the formats of the property definitions. Every format runs compiled and its program is kept by the bound text. A value set at an override level the definition allows wins over the format; without one (`overrides` `library`) `set_properties` refuses it. Formats that read each other share one budget of 10000 steps and nest at most 16 deep; a cycle gives every property in it an error. Regular expressions and replacement tables: formats have `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split` and `regex_captures` (patterns with backreferences and look-arounds included; a pattern that backtracks beyond the steps left gives the error of a format over its budget) and `replace(value, table)`. The commands `define_replacement_table` (`name`, `entries` as an object of values and the texts that replace them, `level` `project` or `global`, `fallback`) and `remove_replacement_table` (`name`, `level`) keep the tables: the global ones are exported and imported with the property library, the project's own are not. A table a format names cannot be removed while it is the last of its name, and `check_format` reports a format that names a table no level has. The additions are backwards compatible. Format additions: address functions `address_byte`, `address_bit`, `address_add(a, bits[, startbit, bitsize])`, `address_byte_add`, `address_word_add` and `address_next_even_byte` work on PLC addresses written `byte.bit` (`2.3`, also after an operand such as `I0.6` or `%IX1.7`, which the result keeps; a number only when it is whole; the result is an address as text), `error(text)` ends a format with an error value (`#ERR`, the text as the error of the property: its tooltip in the property panel and `error` in `get_properties`; `on_error` catches it), and the command `freeze_property` (`object`, `keys`) writes the value a property's format computes as the object's own value in one undo step, where the definition allows a value of its own at an object and no value of the object or the project wins over the format (`reset_property` lets the format apply again). The additions are backwards compatible. `define_function` takes `through`, the pairs of connection points the current passes through (`1:2 3:4 5:6 N:N'`, separated by blanks, commas or semicolons; a pair that is not two designations joined by one `:` is refused), and the function definitions `list_function_definitions` lists and `define_function` returns show it; an empty value declares none. A pair naming a connection point the definition's designations, else its symbol, lack is refused (a connection point without a designation cannot be named: the definition needs designations of its own then), and so are a pair of one point, a point in two pairs and pairs of a definition whose function template is not a meter or a generic function (pairs it already has stay, unused, until its template passes the current again). Without `through` a definition keeps the pairs of its base, also pairs that no longer fit; a call that sets `symbol` or `pins` drops those (declares none), and refuses pairs given in `through` that do not fit; pairs that are the built-in ones of the base's symbol follow a new symbol with built-in pairs of its own or new connection points. `through_inherited` is `true` for a meter or generic definition without pairs of its own (a built-in one other than the energy meters `fn.energy_meter` and `fn.energy_meter_ct`, which have pairs of their own, a copy of one, or one stored before it declared pairs; it keeps inheriting when its symbol or connection points change): it takes those of the built-in definition of the symbol it is placed on, which name the connection points by the labels of that symbol whatever designations the definition has, and `through` shows those of its own symbol. Pairs of its own name the definition's designations: after the designations are written in another order, the pairs need to be written again. Transformer-operated meters (`kwh3_ct`) have a built-in definition of their own, `fn.energy_meter_ct`. The additions are backwards compatible. Validation: `set_properties` and `set_project_defaults` refuse a value outside the `bounds` of its definition (a quantity compared in SI) and one that does not match all of its `pattern`; `define_property` refuses a `pattern` that is no regular expression and takes `protection` (`none`, `read_only`: only imports, scripts and plugins change the values, the editor shows them as not editable; `locked`: every change of a value is refused; a redefinition without it keeps the protection), which `list_property_definitions` shows. The additions are backwards compatible. Protection: the command `set_protection` (`object`: `page:<name>`, `function:<id>` or `device:<tag>`; `off`; `source` `manual` or `automatic`) protects a page, a function or a device, or removes its protection; a command or an edit that changes or deletes a protected page (with what it holds) or function, changes the parts of a protected device or deletes one of its functions, is refused with the reason and changes nothing; only `set_protection` changes the protections, and an `automatic` one never removes a `manual` protection. The addition is backwards compatible. `define_function` takes `residual_release` (a circuit breaker with a residual current release, an RCBO; refused for a definition that is no circuit breaker; without it as the built-in definition of its symbol has it), and the function definitions `list_function_definitions` lists and `define_function` returns show it. The addition is backwards compatible. The check `values_at_disallowed_levels` lists, per property and level, the values kept at a level the definition of a user property no longer allows (roadmap 2.14); its quick fix, the command `remove_disallowed_values`, removes them in one undo step and returns `removed` and `values` (`key`, `level`, `count`). The addition is backwards compatible.

Regions (roadmap 2.37): the built-in plugin `regions` has the commands `add_region` (`page`, `points`, `name`, `kind`, the six aspects, `values`), `update_region`, `delete_region`, `list_regions` and `get_regions_at` (`x` and `y` or `symbol`). `define_property` takes `inherit_from_region`: an object without a value of its own takes the value of the innermost region around it that has one. Left out, a redefinition keeps the flag; asking for it is refused for classes other than device, function, terminal and PLC point, for a format and for a definition that allows no value per object, and a redefinition that keeps it where it can no longer apply drops it. `list_property_definitions` shows `inherit_from_region`, `get_properties` shows `origin` `region`, and `get_page` lists the page's `regions`. An empty value in `values` always removes the value; an array or object as a value is refused. `points` may repeat the first corner at the end (it is left out); a corner more than 1000000 mm from the origin is refused. `assign_model_option` leaves regions out (they follow their page) and answers `skipped_regions` with a `note`. The additions are backwards compatible; `API_VERSION` is unchanged.

Missing words (roadmap 2.35): the built-in plugin `languages` has the command `missing_words` (optional `language`): for each target language of the project (or the one given) `language` and `words`, the distinct lines of the project texts without a translation, each with its `places` (`kind`: `project`, `page`, `symbol`, `text`, `device`, `cable`, `plc_card`, `harness`, `potential`, `pct_loop` or `revision`; `page`; `object`, its id or tag; `field`). `define_property` takes `translate`: the values of a text or multi-line text property are texts in the source language, which the dictionary translates in output of another language and `missing_words` lists. Asking for it on another type is refused, a redefinition without it keeps the flag, and a definition changed to another type drops it. `list_property_definitions` shows `translate`. The check `translations` declares what it reads. The additions are backwards compatible; `API_VERSION` is unchanged.

System dictionary (roadmap 3.11): a dictionary shared by all projects of a computer, the CSV of the dictionary export (the first column the source line, one column per language code, semicolons or tabs) in the file `OPENECRAFT_DICTIONARY` names, otherwise `dictionary.csv` in the data folder of the editor; the editor and the command line read it on start. `OPENECRAFT_DICTIONARY` must name an absolute path; a write replaces the file whole by a rename, so that a program reading it meanwhile sees the old or the new dictionary. The language code heading the first column stays with every line (`import_system_dictionary` counts lines as `imported`): a line the dictionary has in another language and not in the source language of the project gets no translation. It changes no project by itself: `missing_words` gives each line the translation it has as `system` (a code with a region, `de-de`, serves `de` and the reverse), and the command `take_system_translations` of `languages` copies those into the project dictionary as one undo step (`taken`). The command line tools `import_system_dictionary` (`path` or `csv`, optional `file`) add the translations of a CSV to it, the new ones winning, and `system_dictionary` (optional `file`) shows its `file`, `entries` and `languages`; the editor's MCP server leaves both to the headless one. The additions are backwards compatible; `API_VERSION` is unchanged.

Machine translation (roadmap 4.13): the command `fill_translations` of `languages` (`language`, `translations`: an object of source line to translation) takes the translations of a machine, an MCP agent that read `missing_words` or a translation service, into the project dictionary as one undo step (`filled`, `skipped`). It fills only lines without a translation into that language: a translation a person made stays. The filled translations are marked as machine-made until a person sets them again (`set_translation`, a CSV import, the system dictionary or the Languages pane, which shows them in the warning colour). `list_dictionary` gives each line the languages of its machine-made translations as `machine` and takes `machine` (a language code) to list only those lines. The project file keeps the marks as `machine` in `data/languages.json`, left out when there are none. The additions are backwards compatible; `API_VERSION` is unchanged.

Translators (roadmap 4.13): `reg.translator(name, title, help, |lines, source, target| …)` adds a machine translation of the project texts that answers one translation per line (`None`: none); an external plugin lists it under `translators` of `describe` and answers the request `translate`. The command `machine_translate` of `languages` (`language`, optional `translator`: the first one when empty) sends the lines without a translation into that language to it and fills its answers like `fill_translations`, as one undo step (`filled`, `skipped`, `translator`). The Languages pane of the editor has a *Machine translation* button for each target language when a plugin offers a translator, and runs it beside the window. A translator gets only the lines and the language codes and runs only on such a command or click; a service it calls keeps its address and key in the settings of its plugin, never in the project. The additions are backwards compatible; `API_VERSION` is unchanged.

Suggestions while typing (roadmap 4.13): the command `suggest_translations` of `languages` (`text`, optional `limit`, 10 when not given) lists the lines of the project and system dictionaries that contain the text, case ignored, and have a translation into a target language: those that begin with it first. Each has `text`, `translations` (language code to translation, the project's winning over the system's) and `system` (true for a line only the system dictionary has). The function text, the page description and the free texts of the editor offer them in a popup under the field while it is typed; choosing one sets the text and copies the translations the project dictionary does not have into it, as one undo step. Only the dictionaries are read: nothing leaves the computer while typing. The additions are backwards compatible; `API_VERSION` is unchanged.

Placed property texts: the command `remove_placed_property` (`id`, `key`) of the built-in plugin `properties` removes the text of the key, every copy of it, and answers `removed` and `placed`; a key not placed at the symbol and a key another text of the symbol is docked to are refused. `get_page` lists the `placed_properties` of each symbol: `key`, `dx`, `dy`, `size`, `hidden` and `dock_to`. `place_property` and `remove_placed_property` ignore blanks around `key`. The additions are backwards compatible; `API_VERSION` is unchanged.

Further placements: a symbol that shows a function drawn elsewhere (roadmap 2.19) has `placement_of`, the item id of the symbol of that function, in `get_page`; its `label` and `function_text` are those of the function. `update_symbol` with `label` or `function_text` and the property commands change the function, and are refused where it is drawn on a released page.

Placement operations (roadmap 2.19): the built-in plugin `drawing` has five commands for the symbols of a device. `id` is the item id of a symbol; `list_placements` gives for each symbol also `function`, the id of the symbol that holds its function, and `main`, whether that function is the main function of the device or could be it. `place_function` (`id`, `page`, `symbol`, `x`, `y`, optional `rotation` and `mirror`) draws the function of `id`, a function or one of its placements, once more. The new symbol is a further placement and has to be a single-line or overview symbol; on an overview page any symbol but a P&ID one will do. A function drawn only in single-line takes its multi-line symbol on a schematic page: the new symbol is the function then and the old one its placement, and the answer says so in `function_moved` (`from`, `to`). It refuses this where another symbol has the main function of the device (an auxiliary function stays auxiliary beside it), where the only main function would become a contact, and for a P&ID symbol. `move_placement` (`id`, `x`, `y`, optional `page`) moves a symbol, also to another page; it keeps its id, its tag and its links, and the wires of the page it leaves stay there. Both refuse a graphics page, a representation type that is not active and a second placement of a type other than `overview`; `move_placement` also keeps the function itself off an overview page, unless its symbol is an overview symbol, and the only main function of a device, drawn in single-line. `replace_symbol` (`id`, `symbol`) exchanges the symbol for one with the same number of connection points and refuses another number, which `update_symbol` takes; a further placement stays one with both. An exchange that changes the representation type is checked like a move and refused where it would leave the device without a main function. These three answer with the symbol, its `page` and its representation type (`type`), the first two also with `wires_cut` when the symbol was put into wires. `remove_placement` (`id`) removes a symbol and answers with `removed`, `tag` and `function`, the symbol that holds the function now, or `null` when the function is gone with its only symbol. It refuses the only placement of the main function; an overview or an item of the panel layout does not count as another one. `set_main_function` (`id`) makes the function the main function of its device: its other symbols of a main function become auxiliary functions. It answers with `tag`, `main` and `auxiliary` (their ids), and refuses a function that is in no representation that can hold the main function and, beside other functions, a symbol that draws no main function, such as a contact. A device left with auxiliary functions alone (its main function deleted or given another tag, a copy) gets the first of them as its main function. All five refuse a symbol that belongs to no device, a rail, a duct or another panel item that is no device and a change on a released page. The representation type follows from the page and the symbol. The project setting `project.active_representation_types` lists the active types, their keys separated by commas (`multi_line`, `single_line`, `overview`, `pid`, `fluid`, …; empty: all), and refuses an unknown key; the check `representation_types` warns of symbols of devices drawn in another type. When a function passes to another symbol, by `remove_placement`, `place_function` or the deletion of its symbol, that symbol with its own item id is the function from then on: read the id from the answer or from `list_placements` again. The additions are backwards compatible; `API_VERSION` is unchanged. `link_placement` (`id`, `function`) makes the symbol `id` a further placement of the function `function` of its device drawn elsewhere: a single-line or overview symbol, or a drawing in multi-line on a schematic page with the same kind of function and the same connection point designations, which becomes its pair cross-reference (type `pair_cross_reference`, as in EPLAN). A pair cross-reference has no wires: `link_placement` refuses a drawing with wires and names its wired connection points. The wired function and its pair cross-reference refer to each other, and the main function of the device no longer lists that function. With `function` 0 the symbol is a function of its own again. It answers with `id`, `function` and the representation type (`type`). The project check reports connection point designations of a device used by two of its functions drawn the same way and offers `link_placement` as the quick fix.

Placements in the panel layout (roadmap 2.19): a panel item of a whole device is the placement `panel_2d` of the main function of its device. `list_placements` gives `function` and `main` for it too; `function` is `null` for one terminal or one article placed by itself and for a device without a main function. Nothing is stored for this: after `set_main_function` the item belongs to the new main function, and `rename_device` renames the item with the device. `place_function` with `enclosure` (optional `face`) instead of `page` and `symbol` places the device of the main function `id` there (`id` may also be a panel item of a whole device: it stands for its function), with the article and the size from its parts, and answers with the item, its `enclosure`, `type` and `function`. It refuses a function that is not the main one, a device already in the panel layout (also with its device group or its valve), a room, and `page`, `symbol`, `rotation` or `mirror` beside `enclosure`. `remove_placement` takes the item `id` of a device out of the panel layout; what is mounted on it stays. Its `function` is the function the item showed, which stays in the schematic, or `null` where `list_placements` gives `null`. `move_placement`, `set_main_function` and `replace_symbol` refuse a panel item: `set_panel_item` moves it. The additions are backwards compatible; `API_VERSION` is unchanged.

Plug counterparts (roadmap 2.21): a row of `project.plugs` may have `mate`, the hidden id of the device of its counterpart plug (its tag is the key of that id in `device_ids`); the pins of a plug and its counterpart of the same designation mate when both rows name each other. The built-in plugin `plugs` has the commands `couple_plugs` (`plug`, `counterpart`; a plug coupled before is uncoupled from its former counterpart, a tag that is no plug is refused) and `uncouple_plugs` (`plug`), each one undo step for both plugs, and `get_plug` shows `counterpart` (`id` and `plug`, `null` without one). The plug rows changed, so `API_VERSION` is 2; a plugin written for 1 still runs, and a project it answers with keeps `mate` as it got it.

### Ordered standards

Hosts advertising `library_standards` keep `standards` in the project: `order` (the standards in front of General, the first that has a key wins), `kinds` (lists of single kinds), `pins` (by kind and key, the standard an item stays with) and `libraries` (by standard, its `plot_frame`, `macro`, `page_template` and `plot_style_table`). A plot frame, 3D macro, page template or the plot style table is looked up by its key in the standards of the list down to General, the project's own items. A project whose standards hold items is written in file format 9, one without in format 8. A plugin that answers with a project keeps `standards` as it got it; fields and kinds the host does not know are kept too.

`adopt_us_conventions` (plugin `standards`) takes up the US conventions in one step: the project property `project.units` becomes `in` (lengths, coordinates and new dimensions in inches), `nfpa` goes in front of the standards and `Tabloid ladder (NFPA)` becomes the default frame of the pages that choose none; it answers with `units`, `default_frame` and `standards`.

The built-in plugin `standards` has the commands `list_standards`, `set_standards` (`order`, `kind`), `copy_library_item`, `remove_library_item`, `pin_library_item` (an empty `standard` takes the pin back; refused when there is none) and `resolve_library_item` (`kind`, `key`). `set_library_master` (`folder`; empty takes it back) sets the master library of General, a folder of the company that `sync_library` takes as its `source` when none is named and the editor compares with when the project is opened (`masters` of `list_standards`). `set_library_follow` (`mode`: `offer` or `apply`; `followed` of `list_standards`) sets how the project follows that master: with `apply` the editor takes the items newer in the master without asking, as one undo step, when the project is opened and on *Synchronize library…*, and offers only the rest (never a new item, one changed on both sides, a newer project copy or a pinned item); refused without a master library, and taking the master back takes the mode with it. `set_standards` and `remove_library_item` are refused, naming the pages, when a plot frame the pages use would no longer be found. Editing or deleting an item a standard shadows is refused by `set_frame`, `delete_frame`, `save_page_template`, `delete_page_template`, `save_panel_macro` and `import_plot_styles`; `list_page_templates` gives `standard` (the standard a template comes from) and counts a template as `builtin` only while no standard has it; `parts_company_forms` leaves out the plot frames a standard shadows and lists them in `shadowed`. The check `standards` lists the plot frames of the pages taken from a standard further down the list than the first that has their kind. Names of standards are lower-cased and hold letters, digits, `_`, `-` and `.` only; names in a project file are normalised the same way when it is read (`general` is General: its items in `libraries` are left out). `copy_library_item` copies only into a standard of the kind's list. A shared project goes to format 9 on the project server only while no other session has it open (the save is refused until they close), since sessions of older builds would not notice the change. The additions are backwards compatible; `API_VERSION` is unchanged.

### Item numbers of the project

The symbols and function definitions of the project keep an item number of their own (roadmap 3.7), by the numbering scheme of their kind (`list_numbering_schemes`): `number` of a symbol and of a function definition in the project file, left out when empty (a project that holds one is written in format 2026.12.21). `set_item_number` (plugin `numbering`; `kind` `symbol` or `function_definition`, `key`, `number`, empty takes it back) gives it in one undo step and refuses a number that does not fit the scheme, that another item of the kind has (for a function definition also a shipped one), or whose connection points segment (the fifth; `n` for any number) differs from the item's connection points; `list_item_numbers` (`kind`, optional) lists the items with their `number` (`null`: none). `list_function_definitions` and `define_function` show `number` (a shipped definition its derived one); a copy under another key (`from`) does not take the number of its base. The check `item_numbers` reports such numbers written into the files by hand. The additions are backwards compatible; `API_VERSION` is unchanged.

### Library item hashes

`list_library_items` (plugin `library`, read only) lists the library items of the project
(parts, symbols, title blocks, plot frames, macros, report schemes and the other kinds a
project folder writes as files of `library/`), each with `kind`, `key`, `id` and `hash`.
`kind` lists the items of one kind only: `part`, `symbol`, `title_block`, `plot_frame`, `macro`, `report_scheme`, `property_scheme`, `function_definition`, `property`, `table`, `page_template`, `layer`, `report_form`, `rule_set`, `plot_style_table`, `dictionary`, `labeling_scheme`, `page_type`, `report_definition`, `check_scheme`, `view_definition`, `revision_style`, `revision_index_scheme`, `segment_definition`; another name is an error that
lists these.

`pin_library_revision` (`kind`, `key`; `unpin` takes it back) pins a library item at the
project's revision: `sync_library` and the *Synchronize library* dialog list it with the case
`pinned` and neither replace nor remove it, also when the source is newer, and a `take` of it is
refused. The pins are kept in `standards.revision_pins` (by kind, the IDs of the items, so that a
pin follows a rename); `list_library_items` gives them as `revision_pins`. `unpin` also takes such an ID as `key`: the
pin of an item that is gone is found by no key.

The hash is the BLAKE3 hash, in 64 hex digits, of the item's content in a normal form: the
`item` of its file as JSON without blanks, the keys of every object sorted by their UTF-8
bytes. In strings only `"` and `\` are escaped (`\"`, `\\`) and the control characters,
U+0000 to U+001F, as `\b`, `\f`, `\n`, `\r`, `\t` or else `\u00xx` with lower-case hex
digits; every other character stays UTF-8. An integer of 64 bits (a number written without
`.` and exponent, from -2^63 to 2^64-1) is written exactly as its digits, also above 2^53. A
whole float within 2^53 is written as an integer (`60.0` as `60`), except -0.0, which keeps
its sign and is written `-0.0`. Every other float is written in the shortest form that reads
back as the same value, as serde_json 1.0.154 writes it (with zmij): with a decimal point when
its leading digit is from 10^-5 to 10^15 (`0.00001`, `123.456`), otherwise with an exponent
that has its sign and no leading zeros (`1e-7`, `1e+21`, `1.5e+300`).

The ID, the key and the name of the envelope are not hashed. Where the item holds its name
(`key` of a symbol, `number` of a part, `name` of a title block), a rename changes that field
and so the hash; the form of a report kind (`report_form`) does not hold the report it is for,
so renaming it keeps the hash. The ID says that two items are the same. The hash equals that
of the item in its file, and a save that changes nothing keeps it.

An entry is not listed when its key is empty, when another entry of its kind has the same key,
or when its key gives the file name of another entry; each such entry is named under `skipped`
with `kind`, `key` and `reason` (`empty_key`, `repeated_key`, `same_file`), so a repeated key
gives one entry for every entry that shares it. A repeated key or a shared file name keeps the
whole kind in its data file instead of one file per item, and so does an empty key in the
kinds kept in one data file; parts and symbols write an entry with an empty key to a file of
its own. The other entries of a kind kept in its data file are still listed, with the hash
their own file would have. The addition is backwards compatible; `API_VERSION` is unchanged.

```json
{"items": [{"kind": "symbol", "key": "user:x", "id": "0193a4c2-…", "hash": "9f2c…"}], "skipped": [{"kind": "title_block", "key": "A3", "reason": "repeated_key"}, {"kind": "title_block", "key": "A3", "reason": "repeated_key"}]}
```

### Page types

Every page has a page type, a library item (kind `page_type`) that decides how the page behaves: `list_page_types` lists the built-in types (one per page kind: `schematic`, `cover`, `report`, `mounting`, `drilling`, `overview`, `graphic`, `document`, `installation_plan`, `model_view`) and those of the project with `key`, `name`, `base`, `flags` (`analysed`, `autoconnect`, `report`, `graphic`, `planning`, `topology`), `origin` and `document_kind`. `define_page_type` (`key`, `name`, `base`, `flags`, `remove`) adds or changes a type of the project based on a built-in one (a new type starts with the flags of its base; a type with the key of a built-in one takes its place; a change that the pages of the type could not take is refused); `set_page_type` (`page`, `type`) gives a page a type based on the built-in type of its kind and refuses a graphic type for a page with functions. The netlist, the device index, the cross references and the numbering take only the pages of an `analysed` type; on other schematic and overview pages only the single-line and overview symbols belong to their devices. The additions are backwards compatible; `API_VERSION` is unchanged.

### Source and target of connections

Hosts advertising `connection_source_target` give each connection of `list_connections` its
source as `from` and its target as `to`. The first rule that decides wins: an exchange of
the ends (`layout.connection_sources`, pairs of `source` and `target` connection points such
as `-K1:13`), a preset on a connection point of a placed function (`pin_ends` of the symbol,
pin index to `Source` or `Target`; two ends with the same preset decide nothing), the source
a drawing states (directed T-junctions, drawn wire targets, the cables of a page with a
cable per connection), then the project option `wire_settings.source_by`: `Placement`
(default, the end placed first: page, then left to right, top to bottom) or `TagOrder` (the
end whose device tag with its structure identifiers comes first, then the connection point;
ends without a tag keep the placement). `wire_settings` takes `source_by` (`placement` or
`tag_order`). `exchange_connection_ends` (plugin `wiring`, `from`, `to`) exchanges the ends
of one connection as one step; terminations and the other data of each end are stored by
connection point, so they change roles with it. `set_connection_point_end` (`id`, `pin`,
`end`: `source`, `target` or `none`) sets the preset. Old files load unchanged; the
additions are backwards compatible and `API_VERSION` is unchanged.

```json
{"source": "-K2:A1", "target": "-K1:A1"}
```

### PLC gateways

A plugin can link the simulation to a PLC outside it: TwinCAT, PLCSIM Advanced, a soft PLC on another computer. It
lists **PLC gateways** under `plc_gateways` of `describe`: `name`, `title`, `run` (the program, started in the folder of
the plugin like its `run`) and `params` (its settings, such as an AMS Net ID). The host makes each one a PLC backend
beside the built-in program (`list_plc_backends`; a Rust plugin adds one with `reg.plc_backend(PlcBackend { … })` and
`PlcKind::Link`) and starts its program once per simulation run, with the environment variable
`OPENECRAFT_PLC_GATEWAY` set to the name of the gateway. Program and host then exchange one JSON object per line on its
stdin and stdout; lines of stdout that are no JSON object are left out, and the end of what it writes to stderr comes
with the error that stops the run.

```jsonc
// host -> gateway, once
{"hello": {"api": 1, "cycle": 0.01, "mode": "lockstep", "args": {"ams_net_id": "5.1.2.3.1.1"},
           "points": [{"name": "Start", "address": "%I0.0", "type": "BOOL", "input": true},
                      {"name": "Valve", "address": "%Q0.0", "type": "BOOL", "input": false}],
           "program": "Valve := Start;"}}
// gateway -> host, within 10 s
{"ready": {"modes": ["lockstep", "free"], "missing": []}}
// each cycle of the PLC, answered within 2 s
{"scan": {"time": 1.23, "inputs": {"Start": true}}}
{"outputs": {"Valve": true}}
// at the end; a program still running shortly after is stopped
{"stop": {}}
// instead of an answer: stops the run with the message
{"error": "ADS error 1861"}
```

- Values: `BOOL` as `true` / `false`, `INT` as the raw number (analog 0 to 27648), `REAL` as a number (volts). The
  names are those of the points; the gateway qualifies them as its PLC needs (`GVL_IO.Start`, like the export
  `plc_twincat`). An output the answer leaves out keeps its value.
- `program` is the PLC program of the project in Structured Text, for a gateway that runs it (a soft PLC); one that
  links a PLC with a program of its own leaves it aside.
- `mode`: `lockstep` (the default) is one cycle of the PLC per `scan`: the gateway writes the inputs, lets the PLC run
  one cycle and reads the outputs (TwinCAT with TC1701 External Control, PLCSIM Advanced). `free`: the PLC runs on its
  own clock, the gateway writes the inputs and reads the outputs, and the simulation follows the clock of the computer
  at speed 1. `ready.modes` says what the gateway can do; the host refuses a run in a mode it does not list.
- `ready.missing`: names the PLC does not know; the run starts without them and lists them.
- The editor talks to the gateway on a thread beside its window, so a PLC that answers slowly or not at all never holds
  it up; the command line waits for it. `simulate` takes `plc`, `plc_args`, `plc_mode` and `all_scenarios`; the MCP
  server starts a gateway only when it was started with `--allow-plc <names>`. The project check plays the scenarios
  with the built-in program. Gateways are not available in the browser. The addition is backwards compatible;
  `API_VERSION` is unchanged.
