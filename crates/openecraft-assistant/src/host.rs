//! The tools a host offers AI agents: the command line and its MCP server on a project
//! file, the editor on the open project. A host lists every tool it has; an agent sees
//! the core tools ([`CORE`]) and reaches the others through the meta tools
//! `find_tools`, `describe_tool` and `call_tool`, since the list of all of them is too
//! long for its context. Texts for agents are English.

use openecraft_api::output::{self, Hosted, NoFiles};
use openecraft_api::params::{self, optional, param, Args, Kind, Param};
use openecraft_api::{coded, Batch, Command, Effect, ErrorKind, Origin, Plugins};
use openecraft_api::builtin::devices;
use openecraft_api::builtin::history as history_tools;
use openecraft_api::builtin::languages::MACHINE_TRANSLATE;
use openecraft_api::builtin::library::{self as library_tools, FolderTool};
use openecraft_core::analysis::Analysis;
use openecraft_core::fsys::Fs;
use openecraft_core::model::Project;
use openecraft_core::store::history::{self, Synced};
use openecraft_core::store::library_watch::LibraryFiles;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// What the tools of a project draw and how: the same for every host.
macro_rules! drawing {
    () => {
        "Pages are A3 (420 x 297 mm, y downwards, 10 columns, 6 rows); positions snap to a 4 mm grid. Use \
list_symbols for symbol keys and connection points, get_page for positions and item ids, connect to draw wires \
between connection points (TAG:PIN, e.g. -K1:A1), check to find errors and report / export for the results. Device \
tags follow IEC 81346 (-K1 contactor, -S1 switch, -X1 terminal strip). Cables: add_cable_definition draws a line \
across wires, which become cores of the cable it names (created when new); apply_cable_part takes type and cores \
from a cable part, set_cable sets length and description. Parts come from the project, the built-in catalog or the \
parts server (parts_search, parts_get; without a server they search the project and the built-in catalog). For any \
multi-step edit, loop, bulk update (tens or hundreds of items), or read-then-branch workflow, prefer run_code: write \
one short synchronous JavaScript program calling oec.<command>(args) (no await) so project data stays in the engine, \
commits as one undo step, and can be previewed with dry_run: true; describe_tool shows each tool's tsSignature. Use \
single tool calls for simple one-off actions or external connectors, and batch only for static step lists without logic."
    };
}

pub const INSTRUCTIONS: &str = concat!(
    "OpenECraft is an electrical CAE (schematic) editor. Open or create a project first (open_project, new_project); \
the tools change it in memory until save_project writes it, undo / redo revert single tool calls. ",
    drawing!()
);

/// The instructions of the assistant in the editor.
pub const EDITOR_INSTRUCTIONS: &str = concat!(
    "You are the AI assistant of OpenECraft, an electrical CAE (schematic) editor. The user has a project open in \
the editor and sees every change of the tools at once; get_selection tells which page the user looks at and what is \
selected there, show_items shows pages and items to the user, open_page opens a page by name, device or position, \
close_page closes page tabs, set_selection selects items or a device on it and preview draws it as SVG (by default in \
colour, the whole page, without the layers that are not printed and with cross references; options change each). \
save_project saves the project to its file once the user allows it. ",
    drawing!()
);

/// The tools offered by default: what an agent needs to draw, check and export
/// schematics. The others stay reachable through the meta tools.
pub const CORE: &[&str] = &[
    "new_project", "list_project_templates", "template_values", "open_project", "import_project", "save_project", "convert_project", "list_examples", "project_info", "set_project_info", "undo", "redo", "batch", "run_code",
    "list_pages", "get_page", "add_page", "set_page", "renumber_pages",
    "list_symbols", "place_symbol", "place_part", "update_symbol", "move_items", "delete_items",
    "add_wire", "connect", "route", "update_wire", "add_text", "list_potentials", "set_wire_colors", "set_wire_numbering", "renumber_wires",
    "list_devices", "assign_part", "parts_search", "parts_get",
    "list_cables", "add_cable", "set_cable", "rename_cable", "list_cable_parts", "add_cable_definition", "apply_cable_part",
    "table_get", "table_set", "check", "list_reports", "report", "list_exports", "export",
];

/// Tools of the host itself that reach the tools not offered.
pub const META: [(&str, &str, &[Param], Effect); 3] = [
    (
        "find_tools",
        "Finds the tools beyond those offered (panel layout in 3D, PLC, terminals, harnesses, fluid power, buildings, \
parts server, imports, revisions and more): without a query the names of all tools, with one the tools whose name or \
description has every word, with their description. limit and offset page through the result (default limit 100)",
        &[
            optional("query", Kind::Str, "Words in the name or description of the tool"),
            optional("limit", Kind::Int, "Most tools to return, 1 to 500 (default 100)").range(1, 500),
            optional("offset", Kind::Int, "Tools to skip before the returned ones (default 0)").range(0, 1000000),
        ],
        Effect::Read,
    ),
    ("describe_tool", "Shows the description and the parameters (JSON schema) of any tool", &[param("name", Kind::Str, "Name of the tool")], Effect::Read),
    (
        "call_tool",
        "Calls any tool by its name, also one not offered in the list of tools; the result is that of the tool",
        &[param("name", Kind::Str, "Name of the tool"), optional("arguments", Kind::Object, "Parameters of the tool")],
        Effect::Change,
    ),
];

/// A tool as a host offers it.
#[derive(Clone, Debug)]
pub struct ToolInfo {
    pub name: String,
    /// English, for agents.
    pub help: String,
    pub params: Vec<Param>,
    pub effect: Effect,
    /// It reaches beyond the project and its files: a server, the program of a plugin.
    pub open_world: bool,
}

impl ToolInfo {
    pub fn schema(&self) -> Value {
        let mut schema = params::schema(&self.params);
        if self.name == output::BATCH.name {
            schema["properties"]["steps"]["items"] = output::batch_step_schema();
        }
        schema
    }

    /// The tool as MCP lists it. The title and the annotations tell the client what to
    /// show and when to ask its user.
    pub fn describe(&self) -> Value {
        let title = openecraft_api::title(&self.name);
        json!({
            "name": self.name,
            "title": title,
            "description": self.help,
            "inputSchema": self.schema(),
            "outputSchema": { "type": "object", "additionalProperties": true },
            "annotations": { "title": title, "readOnlyHint": self.effect == Effect::Read, "destructiveHint": self.effect == Effect::Change, "idempotentHint": self.effect == Effect::Read, "openWorldHint": self.open_world },
        })
    }
}

fn meta_info((name, help, params, effect): &(&str, &str, &[Param], Effect)) -> ToolInfo {
    // call_tool reaches every tool, also those that ask a server.
    ToolInfo { name: name.to_string(), help: help.to_string(), params: params.to_vec(), effect: *effect, open_world: *name == "call_tool" }
}

/// What the tools work on.
pub trait Host {
    /// Every tool of the host.
    fn tools(&self) -> Vec<ToolInfo>;

    /// Runs a tool. Changes of the project are the host's to record (undo).
    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String>;

    /// What a call does; by default what its tool may do.
    fn effect(&self, name: &str, _args: &Map<String, Value>) -> Option<Effect> {
        self.tools().into_iter().find(|t| t.name == name).map(|t| t.effect)
    }

    /// Tools the host leaves to another server: names or prefixes ending in `*`, each
    /// with why ([`HEADLESS_ONLY`] for the editor).
    fn elsewhere(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// What an agent should know about the host.
    fn instructions(&self) -> String {
        INSTRUCTIONS.to_string()
    }

    /// The prompts of the plugins (`openecraft_api::output::prompts_json`).
    fn prompts(&self) -> Value {
        Value::Array(Vec::new())
    }

    /// The text of a prompt.
    fn prompt(&self, name: &str, _args: &Map<String, Value>) -> Result<String, String> {
        Err(format!("unknown prompt: {name}"))
    }
}

/// The tools listed to an agent: names or prefixes ending in `*`, `core` for [`CORE`],
/// `*` (or nothing) for all of them. A restricted offer is a security boundary: the
/// meta tools only find, describe and call the tools it offers. An unrestricted one
/// only shortens the list, and the meta tools reach every tool of the host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub patterns: Vec<String>,
    pub restricted: bool,
}

impl Offer {
    /// An offer that restricts the agent to the tools it names.
    pub fn new(patterns: Vec<String>) -> Offer {
        Offer { patterns, restricted: true }
    }

    /// An offer that only shortens the list; the meta tools reach the rest.
    pub fn listing(patterns: Vec<String>) -> Offer {
        Offer { patterns, restricted: false }
    }

    pub fn core() -> Offer {
        Offer::listing(vec!["core".into()])
    }

    /// Whether a tool may be reached at all, also through `call_tool`.
    pub fn reaches(&self, name: &str) -> bool {
        !self.restricted || self.offers(name)
    }

    /// Every tool is listed, so that no meta tools are needed.
    pub fn all(&self) -> bool {
        !self.restricted && self.patterns.is_empty() || self.patterns.iter().any(|p| p == "*")
    }

    pub fn offers(&self, name: &str) -> bool {
        (!self.restricted && self.patterns.is_empty())
            || self.patterns.iter().any(|p| match p.strip_suffix('*') {
                Some(prefix) => name.starts_with(prefix),
                None if p == "core" => CORE.contains(&name),
                None => p == name,
            })
    }
}

/// The offered tools of the host, followed by the meta tools when not all are offered.
pub fn listed(host: &dyn Host, offer: &Offer) -> Vec<ToolInfo> {
    let mut list: Vec<ToolInfo> = host.tools().into_iter().filter(|t| offer.offers(&t.name)).collect();
    if !offer.all() {
        list.extend(META.iter().map(meta_info));
    }
    list
}

/// Whether `name` is a meta tool of a host with this offer.
pub fn is_meta(offer: &Offer, name: &str) -> bool {
    !offer.all() && META.iter().any(|(m, ..)| *m == name)
}

/// The tool a call runs: `call_tool` runs the tool it names.
pub fn target(name: &str, args: &Map<String, Value>) -> Result<(String, Map<String, Value>), String> {
    if name != "call_tool" {
        return Ok((name.to_string(), args.clone()));
    }
    let inner = args.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    let inner_args = match args.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err("arguments must be an object".into()),
    };
    Ok((inner.to_string(), inner_args))
}

/// `find_tools` and `describe_tool`; `None` for other tools. A restricted offer
/// bounds them to the tools it offers, like every other call.
pub fn meta(host: &dyn Host, offer: &Offer, name: &str, args: &Map<String, Value>) -> Option<Result<Value, String>> {
    let (_, _, params, _) = META.iter().find(|(m, ..)| *m == name && *m != "call_tool")?;
    if let Err(e) = params::check(params, args) {
        return Some(Err(e));
    }
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    match name {
        "find_tools" => {
            let a = Args(args);
            let limit = a.int("limit").unwrap_or(100);
            let offset = a.int("offset").unwrap_or(0);
            if !(1..=500).contains(&limit) || offset < 0 {
                return Some(Err(openecraft_api::coded(
                    openecraft_api::ErrorKind::OutOfRange,
                    format!("limit must be 1 to 500 and offset at least 0 (got limit {limit}, offset {offset})"),
                )));
            }
            let (limit, offset) = (limit as usize, offset as usize);
            let words: Vec<String> = text("query").split_whitespace().map(|w| w.to_lowercase().replace('_', " ")).collect();
            let tools: Vec<ToolInfo> = host.tools().into_iter().filter(|t| offer.reaches(&t.name)).collect();
            // Tools of another server are named with why, so that an agent does not look for them.
            let elsewhere: Vec<Value> = if offer.restricted {
                Vec::new()
            } else {
                host.elsewhere()
                    .iter()
                    .filter(|(name, _)| words.iter().all(|w| name.replace('_', " ").contains(w.as_str())))
                    .map(|(name, why)| json!({ "name": name, "why": why }))
                    .collect()
            };
            let elsewhere = (!elsewhere.is_empty()).then(|| json!(elsewhere));
            let page = |total: usize, tools: Vec<Value>| {
                let next = offset + tools.len();
                let mut out = json!({ "total": total, "offset": offset, "tools": tools });
                if next < total {
                    out["next_offset"] = json!(next);
                }
                with_elsewhere(out, elsewhere)
            };
            if words.is_empty() {
                let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
                let total = names.len();
                let shown: Vec<Value> = names.into_iter().skip(offset).take(limit).map(Value::from).collect();
                return Some(Ok(page(total, shown)));
            }
            let hits: Vec<Value> = tools
                .iter()
                .filter(|t| {
                    let hay = format!("{} {}", t.name, t.help).to_lowercase().replace('_', " ");
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .map(|t| json!({ "name": t.name, "description": t.help, "offered": offer.offers(&t.name) }))
                .collect();
            let total = hits.len();
            Some(Ok(page(total, hits.into_iter().skip(offset).take(limit).collect())))
        }
        "describe_tool" => {
            let tool = text("name");
            if !offer.reaches(&tool) {
                return Some(Err(openecraft_api::coded(
                    openecraft_api::ErrorKind::Refused,
                    format!("{tool} is not among the tools this MCP server offers (OPENECRAFT_MCP_TOOLS)"),
                )));
            }
            Some(
                host.tools()
                    .into_iter()
                    .find(|t| t.name == tool)
                    .map(|t| {
                        let mut desc = t.describe();
                        if !openecraft_codemode::is_forbidden(&t.name) {
                            let spec = openecraft_codemode::CommandSpec {
                                name: t.name.clone(),
                                help: t.help.clone(),
                                params: t.params.clone(),
                            };
                            desc["tsSignature"] = json!(openecraft_codemode::render_command_ts(&spec));
                        }
                        desc
                    })
                    .ok_or_else(|| missing(host, &tool)),
            )
        }
        _ => None,
    }
}

fn with_elsewhere(mut found: Value, elsewhere: Option<Value>) -> Value {
    if let Some(list) = elsewhere {
        found["headless_only"] = list;
    }
    found
}

/// Why the host has no tool `name`: one of another server ([`Host::elsewhere`]), or an unknown one.
pub fn missing(host: &dyn Host, name: &str) -> String {
    let text = match elsewhere(host.elsewhere(), name) {
        Some(why) => format!("{name} is a tool of the headless MCP server (openecraft-cli mcp) only: {why}"),
        None => format!("unknown tool: {name}"),
    };
    openecraft_api::coded(openecraft_api::ErrorKind::NotFound, text)
}

/// Why `name` is one of the tools `list` leaves to another server.
pub fn elsewhere(list: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    list.iter().find(|(n, _)| n.strip_suffix('*').map_or(*n == name, |prefix| name.starts_with(prefix))).map(|(_, why)| *why)
}

const PROJECT_FILES: &str = "the editor opens and creates its project itself (the user does it in the File menu), so that no agent \
closes the open project or writes over another file; the editor's save_project saves the open project to its own file; the headless \
server works on project files";
const MACHINE: &str = "it reads or writes files of the computer or needs the session of the command line, which the editor's MCP \
server does not give agents; the headless server runs it on a project file";
const PARTS_SERVER: &str = "it works on the parts server, which the editor's MCP server does not reach for agents; assign_part takes \
parts of the project and the built-in catalog";
const VAULT: &str = "it works on Autodesk Vault, which the editor's MCP server does not reach for agents";

/// The tools of the headless MCP server the editor leaves out, with why.
pub const HEADLESS_ONLY: &[(&str, &str)] = &[
    ("new_project", PROJECT_FILES), ("open_project", PROJECT_FILES), ("open_shared_project", PROJECT_FILES), ("import_project", PROJECT_FILES),
    ("new_project_id", PROJECT_FILES), ("convert_project", PROJECT_FILES), ("copy_project", PROJECT_FILES), ("archive_project", PROJECT_FILES),
    ("reorganize_project", PROJECT_FILES), ("merge_project_file", PROJECT_FILES), ("resolve_client_clash", PROJECT_FILES),
    ("parts_*", PARTS_SERVER), ("vault_*", VAULT),
    ("list_examples", MACHINE), ("import_into", MACHINE), ("generate_pages", MACHINE), ("export_settings", MACHINE), ("import_settings", MACHINE),
    ("set_setting_level", MACHINE), ("import_plot_styles", MACHINE), ("export_check_scheme", MACHINE), ("import_check_scheme", MACHINE),
    ("update_macro_boxes", MACHINE), ("save_macro", MACHINE), ("list_macros", MACHINE), ("delete_macro", MACHINE), ("insert_library_macro", MACHINE),
    ("import_preplanning", MACHINE), ("generate_preplanning_pages", MACHINE), ("fmt", MACHINE), ("check_files", MACHINE), ("file_schemas", MACHINE), ("check_parts", MACHINE), ("show_file", MACHINE),
    ("find_device", MACHINE), ("integration_connectors", MACHINE), ("integration_export", MACHINE), ("integration_import", MACHINE),
    ("import_kicad", MACHINE), ("import_dictionary", MACHINE), ("index_projects", MACHINE), ("search_projects", MACHINE),
    ("batch_project_properties", MACHINE), ("run_script", MACHINE), ("archive_info", MACHINE), ("extract_subproject", MACHINE), ("insert_subproject", MACHINE),
    ("copy_pages_from_project", MACHINE), ("import_dxf", MACHINE), ("import_dwg", MACHINE), ("add_reference_drawing", MACHINE),
    ("reload_reference_drawings", MACHINE), ("import_pdf_comments", MACHINE), ("enclosure_systems", MACHINE), ("import_floor_plan", MACHINE),
    ("import_eplan_symbols", MACHINE), ("import_device_descriptions", MACHINE), ("import_aml", MACHINE), ("plugins", MACHINE),
    ("export_property_library", MACHINE), ("import_property_library", MACHINE),
    ("output_reports", MACHINE), ("add_document_page", MACHINE), ("export_document", MACHINE),
    ("title_block_from_file", MACHINE), ("simulation_step", MACHINE), ("get_simulation_state", MACHINE), ("stop_simulation", MACHINE),
    ("letter_schemes", MACHINE), ("list_structure_templates", MACHINE), ("apply_structure_template", MACHINE), ("export_structure_template", MACHINE),
    ("table_import", MACHINE), ("list_project_templates", MACHINE), ("template_values", MACHINE), ("save_project_template", MACHINE),
    ("delete_project_template", MACHINE), ("import_photometry", MACHINE), ("import_weather", MACHINE), ("list_workspaces", MACHINE),
    ("workspace_save", MACHINE), ("workspace_open", MACHINE), ("copy_workspace", MACHINE), ("delete_workspace", MACHINE),
    ("import_workspaces", MACHINE), ("export_workspaces", MACHINE), ("import_system_dictionary", MACHINE), ("system_dictionary", MACHINE),
    ("plugin_pane", MACHINE), ("export_symbol_file", MACHINE), ("generate_from_specification_file", MACHINE),
];

/// The project the tools of a [`ProjectHost`] work on and how their changes are kept: a
/// project of its own, or the open project of an application, where each change is an
/// undo step named after its tool.
pub trait Workspace {
    fn project(&self) -> &Project;

    /// Runs a tool that only reads.
    fn read(&mut self, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String>;

    /// Runs a command of `plugins` that changes the project; when it fails nothing changed.
    fn run_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String>;

    /// Runs the commands of `batch` as one change (`batch`, [`Plugins::run_batch`]); when one fails nothing changed.
    fn run_batch(&mut self, plugins: &Plugins, batch: &Batch) -> Result<Vec<Value>, String>;

    /// Runs a sandboxed JavaScript program (`run_code`) as one dynamic batch; `dry_run` returns the diff without applying.
    fn run_code(&mut self, _plugins: &Plugins, _code: &str, _dry_run: bool, _offer: &Offer, _read_only: bool) -> Result<Value, String> {
        Err(coded(ErrorKind::Refused, "run_code is not supported by this workspace".to_string()))
    }

    /// Runs the tool `name`, no command, that changes the project by `f`; when it fails nothing changed.
    fn change(&mut self, name: &str, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String>;

    /// The project folder of the open project and its file system, for the tools on the folder
    /// (`library_history`, `sync_library`, `project_history`); none for a project that is not in one.
    fn folder(&self) -> Option<(Fs, PathBuf)> {
        None
    }

    /// Writes the committed changes the project folder lacks yet into it, before a tool reads its
    /// history; an error, told to the agent, when the folder still lacks some.
    fn fold(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Leaves the notes of a library sync on the writer of the revision lines of the open project
    /// (`Writer::note_sync`) before the take is made: the save of the take records them.
    fn note_sync(&mut self, _notes: Vec<Synced>) {}

    /// Reads the library files of the project folder another program changed, added or removed
    /// back into the project as one undo step (`apply_library_files`, roadmap 3.5 PR 3).
    fn library_files(&mut self) -> Result<LibraryFiles, String> {
        Err(coded(ErrorKind::Refused, "apply_library_files is not supported by this workspace".to_string()))
    }

    /// Takes back the last step of the undo history: `undo` with whether there was one.
    fn undo(&mut self) -> Result<Value, String> {
        Err(NO_HISTORY.into())
    }

    /// Applies the step taken back last again: `redo`.
    fn redo(&mut self) -> Result<Value, String> {
        Err(NO_HISTORY.into())
    }

    /// What `project_info` tells beside the project: its file, unsaved changes and undo history.
    fn about(&self) -> Map<String, Value> {
        Map::new()
    }

    /// The user is in the middle of an edit (a drag, a field typed in), which showing another
    /// page or selection would throw away.
    fn editing(&self) -> bool {
        false
    }

    /// Whether `save_project` of the editor may save the project, which its application does after the call: the
    /// answer tells the file it goes to. An error when the project has no file of its own to go to.
    fn saving(&self) -> Result<Value, String> {
        Err(NO_FILE.into())
    }
}

const NO_HISTORY: &str = "This project has no undo history";
/// Why `save_project` of the editor saves no project without a file.
pub const NO_FILE: &str = "The project has no file yet: the user saves it the first time with File > Save as, which asks where (an agent writes over no file)";
const EDITING: &str = "The user is editing in the editor right now: try again once the edit is done";

impl Workspace for Project {
    fn project(&self) -> &Project {
        self
    }

    fn read(&mut self, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        f(self)
    }

    fn run_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String> {
        plugins.run(command, self, args)
    }

    fn run_batch(&mut self, plugins: &Plugins, batch: &Batch) -> Result<Vec<Value>, String> {
        let before = self.clone();
        let ran = batch.iter().enumerate().map(|(i, (command, args))| plugins.run(command, self, args).map_err(|e| (i, command, e))).collect::<Result<Vec<_>, _>>();
        ran.map_err(|(i, command, e)| {
            *self = before;
            openecraft_api::coded(openecraft_api::kind_of(&e), openecraft_i18n::tr_fmt!("Step {} of the batch ({}) failed, the batch was taken back: {}", i, command.name, e))
        })
    }

    fn run_code(&mut self, plugins: &Plugins, code: &str, dry_run: bool, offer: &Offer, read_only: bool) -> Result<Value, String> {
        let tools = project_tools(plugins);
        let mut no_files = |_: &Project, name: &str, args: &mut Map<String, Value>| -> Result<(), String> {
            if names_file(name, args) {
                return Err(coded(ErrorKind::Refused, format!("{name} reads and writes no files here")));
            }
            Ok(())
        };
        crate::codemode::run_on_project(code, dry_run, plugins, &tools, offer, self, read_only, &mut no_files, &|| false)
    }

    fn change(&mut self, _: &str, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        let before = self.clone();
        let result = f(self);
        if result.is_err() {
            *self = before;
        }
        result
    }
}

/// The tools of an open project: the commands of the plugins and the project check,
/// reports, exports and prompts (`openecraft_api::output`), whose files it does not
/// write. The editor adds its own tools around it.
pub struct ProjectHost<'a> {
    pub plugins: &'a Plugins,
    pub work: &'a mut dyn Workspace,
    /// A tool changed the project.
    pub changed: bool,
    /// A tool moved in the undo history (`undo`, `redo`).
    pub undone: bool,
}

impl<'a> ProjectHost<'a> {
    pub fn new(plugins: &'a Plugins, work: &'a mut dyn Workspace) -> ProjectHost<'a> {
        ProjectHost { plugins, work, changed: false, undone: false }
    }

    /// The tools of [`output::HOSTED`] on the workspace.
    fn hosted(&mut self, tool: &Hosted, args: &Map<String, Value>) -> Result<Value, String> {
        params::check(tool.params, args)?;
        let a = Args(args);
        let result = match tool.name {
            "undo" | "redo" => {
                let result = if tool.name == "undo" { self.work.undo() } else { self.work.redo() };
                self.undone |= result.is_ok();
                result
            }
            "project_info" => return Ok(self.project_info()),
            "set_project_info" => {
                let logo = a.str("logo").map(|_| None);
                self.work.change(tool.name, &mut |prj| output::set_project_info(prj, &a, logo.clone()).map(|_| Value::Null)).map(|_| self.project_info())
            }
            "assign_part" => {
                let (prj, number) = (self.work.project(), a.req("number"));
                devices::check_tag(prj, a.req("tag"))?;
                let part = devices::find_part(prj, number).ok_or_else(|| devices::unknown_part(Some(prj), number, None))?;
                self.work.change(tool.name, &mut |prj| devices::assign_part(prj, part.clone(), &a))
            }
            "add_title_block_image" => {
                self.work.change(tool.name, &mut |prj| openecraft_api::builtin::sheets::add_title_block_image(prj, &a, None))
            }
            "batch" => {
                let batch = output::batch_steps(self.plugins, args)?;
                if a.flag("dry_run") {
                    return output::preview_batch(self.plugins, self.work.project(), &batch, openecraft_core::engine::Origin::Mcp, true);
                }
                self.work.run_batch(self.plugins, &batch).map(output::batch_json)
            }
            "run_code" => {
                let dry_run = a.flag("dry_run");
                let res = self.work.run_code(self.plugins, a.req("code"), dry_run, &Offer::core(), false);
                if dry_run {
                    return res;
                }
                res
            }
            other => Err(openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {other}"))),
        };
        self.changed |= result.is_ok();
        result
    }

    fn project_info(&self) -> Value {
        let prj = self.work.project();
        let mut an = Analysis::build(prj);
        an.issues = self.plugins.check(prj, &an);
        let mut out = output::project_json(prj, &an.issues);
        out.extend(self.work.about());
        Value::Object(out)
    }
}

/// The tools of a project with the commands of `plugins` ([`ProjectHost`]).
pub fn project_tools(plugins: &Plugins) -> Vec<ToolInfo> {
    let external: Vec<&str> = plugins.list().iter().filter(|l| l.origin != Origin::BuiltIn).flat_map(|l| l.registry.commands.iter().map(|c| c.name.as_str())).collect();
    let outputs = output::TOOLS.iter().map(|t| ToolInfo { name: t.name.into(), help: t.help.into(), params: host_params(t.name, t.params), effect: t.effect, open_world: false });
    // A batch runs the commands of external plugins too.
    let hosted = output::HOSTED.iter().map(|t| ToolInfo { name: t.name.into(), help: hosted_help(t).into(), params: host_params(t.name, t.params), effect: t.effect, open_world: t.name == output::BATCH.name && !external.is_empty() });
    let commands = plugins.commands().map(|c| ToolInfo { name: c.name.clone(), help: c.help.to_string(), params: c.params.clone(), effect: c.effect, open_world: external.contains(&c.name.as_str()) });
    outputs.chain(hosted).chain(commands).collect()
}

/// The help of a tool of [`output::HOSTED`] as this host runs it.
fn hosted_help(tool: &Hosted) -> &'static str {
    match tool.name {
        "assign_part" => "Assigns a part to a device (from the project or the built-in catalog)",
        "add_title_block_image" => "Adds the project logo to a title block of the project (files are read by the headless server only)",
        _ => tool.help,
    }
}

/// The parameters of a tool as this host runs it: it reads and writes no files.
fn host_params(tool: &str, params: &[Param]) -> Vec<Param> {
    let help = |name: &str| match (tool, name) {
        ("set_project_info", "logo") => Some("Only empty, which removes the project logo: files are read by the headless server only"),
        ("add_title_block_image", "path") => Some("Leave out: the image is the project logo (files are read by the headless server only)"),
        (_, "path") if output::find(tool).is_some() => Some("Leave out: files are written by the headless server only"),
        ("check", "scheme") => Some("A check scheme of the project by its name or ID, or the JSON of a check scheme: files are read by the headless server only"),
        _ => None,
    };
    params.iter().map(|p| Param { help: help(&p.name).map_or_else(|| p.help.clone(), Into::into), ..p.clone() }).collect()
}

/// A call that names a file, which a host without files refuses (and so changes nothing): the `path` of a tool of
/// [`output::TOOLS`] that writes it, a picture of a tool of [`output::HOSTED`]. An empty logo removes the logo; the
/// check scheme of `check` is one of the project or JSON, a name of neither fails in the tool.
pub fn names_file(name: &str, args: &Map<String, Value>) -> bool {
    let given = |key: &str| args.get(key).and_then(Value::as_str).is_some_and(|v| !v.is_empty());
    match name {
        "set_project_info" => given("logo"),
        "add_title_block_image" => given("path"),
        _ => output::find(name).is_some_and(|t| t.params.iter().any(|p| p.name == "path")) && given("path"),
    }
}

/// The names an approval of a call of `tool` covers, `effect` telling what a tool does: the tool itself, or for
/// `batch` the commands of its steps that change the project, so that allowing one batch never allows another with
/// other commands. `batch` itself is never one of them; none: nothing to allow.
pub fn approval_names(tool: &str, args: &Map<String, Value>, effect: impl Fn(&str, &Map<String, Value>) -> Option<Effect>) -> Vec<String> {
    if tool != output::BATCH.name {
        return vec![tool.to_string()];
    }
    // A dry run changes nothing.
    if args.get("dry_run").and_then(Value::as_bool) == Some(true) {
        return Vec::new();
    }
    let mut names: Vec<String> = Vec::new();
    for step in args.get("steps").and_then(Value::as_array).into_iter().flatten() {
        let name = step.get("command").and_then(Value::as_str).unwrap_or_default();
        let step_args = step.get("args").and_then(Value::as_object).cloned().unwrap_or_default();
        if name != tool && effect(name, &step_args) != Some(Effect::Read) && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// What a call of a tool of [`project_tools`] does.
pub fn project_effect(plugins: &Plugins, name: &str, args: &Map<String, Value>) -> Option<Effect> {
    // Refused at once without changing anything: nothing for the user to allow.
    if names_file(name, args) {
        return Some(Effect::Read);
    }
    // A batch reads when all its commands read.
    if name == output::BATCH.name {
        let changes = !approval_names(name, args, |n, a| project_effect(plugins, n, a)).is_empty();
        return Some(if changes { Effect::Change } else { Effect::Read });
    }
    // A program waits for the user even as a dry run: it runs on the open project, without a limit of time or memory.
    if name == output::RUN_CODE.name {
        return Some(Effect::Change);
    }
    match output::find(name) {
        Some(t) => Some(output::effect_of(t, args)),
        None => output::HOSTED.iter().find(|t| t.name == name).map(|t| t.effect).or_else(|| plugins.command(name).map(|c| c.effect)),
    }
}

impl Host for ProjectHost<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        project_tools(self.plugins)
    }

    fn effect(&self, name: &str, args: &Map<String, Value>) -> Option<Effect> {
        project_effect(self.plugins, name, args)
    }

    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        let plugins = self.plugins;
        // Files of the computer are the headless server's: an agent cannot reach them through the editor.
        if names_file(name, args) {
            return Err(format!("{name} reads and writes no files here: leave out the file or use the headless MCP server (openecraft-cli mcp)"));
        }
        if let Some(t) = output::find(name) {
            params::check(t.params, args)?;
            let mut run = |prj: &mut Project| output::run(t, plugins, Some(prj), &Args(args), &mut NoFiles);
            if output::effect_of(t, args) == Effect::Read {
                return self.work.read(&mut run);
            }
            let result = self.work.change(t.name, &mut run);
            self.changed |= result.is_ok();
            return result;
        }
        if let Some(t) = output::HOSTED.iter().find(|t| t.name == name) {
            return self.hosted(t, args);
        }
        let command = plugins.command(name).ok_or_else(|| format!("unknown tool: {name}"))?;
        if command.effect == Effect::Read {
            return plugins.run_read(command, self.work.project(), args);
        }
        let result = self.work.run_command(plugins, command, args);
        self.changed |= result.is_ok();
        result
    }

    fn prompts(&self) -> Value {
        output::prompts_json(self.plugins)
    }

    fn prompt(&self, name: &str, args: &Map<String, Value>) -> Result<String, String> {
        output::prompt_text(self.plugins, self.work.project(), name, args)
    }
}

/// Tools of the editor around those of the project: what the user looks at.
const EDITOR_TOOLS: [(&str, &str, &[Param]); 5] = [
    ("get_selection", "The page the user looks at in the editor and the items selected on it (ids, symbols, device tags)", &[]),
    (
        "show_items",
        "Shows a page in the editor and selects items on it, so that the user sees them",
        &[param("page", Kind::Str, "Page as list_pages names it (full name or name)"), optional("ids", Kind::Ids, "Items to select (ids of get_page)")],
    ),
    (
        "open_page",
        "Opens a page in the editor, named by one of page, device or position; the selection is cleared",
        &[
            optional("page", Kind::Str, "Page as list_pages names it (full name or name)"),
            optional("device", Kind::Str, "Device tag (e.g. -K1): the page of its main function"),
            optional("position", Kind::Int, "Number of the page in the order of list_pages, from 1"),
        ],
    ),
    (
        "close_page",
        "Closes the tab of a page in the editor (by default the page shown), or with others every page tab but it; when the page \
shown closes, the next tab is shown. The last tab stays open",
        &[
            optional("page", Kind::Str, "Page as list_pages names it (full name or name); default: the page shown"),
            optional("others", Kind::Bool, "Close every other page tab instead and keep this one open (default: false)"),
        ],
    ),
    (
        "set_selection",
        "Replaces the selection on the page open in the editor: by ids, or every function of a device there; without either it clears the selection",
        &[optional("ids", Kind::Ids, "Items to select (ids of get_page)"), optional("tag", Kind::Str, "Device tag (e.g. -K1)")],
    ),
];

/// `save_project` of the editor: saves the open project to its file, as the user's Save does; no other file.
const SAVE_PROJECT: (&str, &str) = (
    "save_project",
    "Saves the project open in the editor to its file, as File > Save does (a project folder takes every change at once and is \
written once more); the editor saves it after the call, project_info tells whether changes are left unsaved. A project without a \
file is saved the first time by the user (File > Save as)",
);

/// Tools of the editor on the project folder, offered when the open project is in one.
const FOLDER_TOOLS: [&FolderTool; 4] = [&library_tools::HISTORY, &library_tools::SYNC, &library_tools::FILES, &history_tools::QUERY];

/// The tools offered by the assistant of the editor.
pub fn editor_offer() -> Offer {
    Offer::listing(["core", "get_selection", "show_items", "open_page", "close_page", "set_selection", "preview", library_tools::HISTORY.name, library_tools::SYNC.name, library_tools::FILES.name, history_tools::QUERY.name].map(String::from).to_vec())
}

/// A tool on the project folder as a host offers it.
fn folder_info(t: &FolderTool) -> ToolInfo {
    let effect = if t.name == library_tools::SYNC.name || t.name == library_tools::FILES.name { Effect::Change } else { Effect::Read };
    ToolInfo { name: t.name.to_string(), help: t.help.to_string(), params: t.params.to_vec(), effect, open_world: false }
}

/// The tools of the open project in the editor: those of [`ProjectHost`] and what the
/// user looks at. Pages and items to show are left in `show` for the editor.
pub struct EditorHost<'a> {
    pub project: ProjectHost<'a>,
    /// The page shown.
    pub page: usize,
    pub selection: Vec<u64>,
    /// Page and items to show and select.
    pub show: Option<(usize, Vec<u64>)>,
    /// The ids of the pages open as tabs, in the order of their tabs; `close_page` takes them out.
    pub tabs: Vec<u64>,
    /// The ids of the page tabs `close_page` closed, for the editor to close.
    pub closed: Vec<u64>,
    /// `save_project` asked the editor to save the project.
    pub save: bool,
}

impl<'a> EditorHost<'a> {
    pub fn new(plugins: &'a Plugins, work: &'a mut dyn Workspace, page: usize, selection: Vec<u64>) -> EditorHost<'a> {
        EditorHost { project: ProjectHost::new(plugins, work), page, selection, show: None, tabs: Vec::new(), closed: Vec::new(), save: false }
    }

    /// The pages open as tabs in the editor (their ids, in the order of the tabs).
    pub fn with_tabs(mut self, tabs: Vec<u64>) -> Self {
        self.tabs = tabs;
        self
    }

    /// `close_page`: closes the tab of the page named (or shown), or with `others` the other tabs; the next tab is shown
    /// when the page shown closes. Refused while the user is in the middle of an edit, as showing a page is.
    fn close_page(&mut self, a: &Args) -> Result<Value, String> {
        if self.project.work.editing() {
            return Err(EDITING.into());
        }
        let prj = self.project.work.project();
        let page = match a.str("page") {
            Some(name) => openecraft_api::builtin::common::page_index(prj, name)?,
            None if self.page < prj.pages.len() => self.page,
            None => return Err(coded(ErrorKind::NotFound, "No page is open".into())),
        };
        let id = prj.pages[page].id;
        let name = |id: &u64| prj.pages.iter().find(|p| p.id == *id).map(openecraft_core::structure::page_full_name);
        if !self.tabs.contains(&id) {
            return Err(coded(ErrorKind::NotFound, format!("Page {} has no open tab in the editor", openecraft_core::structure::page_full_name(&prj.pages[page]))));
        }
        let close: Vec<u64> = if a.flag("others") { self.tabs.iter().copied().filter(|t| *t != id).collect() } else { vec![id] };
        if close.is_empty() || close.len() == self.tabs.len() {
            return Err(coded(ErrorKind::Refused, format!("The tab of page {} is the only one open: the editor keeps one page tab open", openecraft_core::structure::page_full_name(&prj.pages[page]))));
        }
        let closed: Vec<String> = close.iter().filter_map(name).collect();
        let shown = prj.pages.get(self.page).map(|p| p.id).filter(|s| close.contains(s));
        let at = shown.and_then(|s| self.tabs.iter().position(|t| *t == s));
        self.tabs.retain(|t| !close.contains(t));
        self.closed.extend(close);
        if let Some(at) = at {
            let next = self.tabs[at.min(self.tabs.len() - 1)];
            if let Some(next) = self.project.work.project().pages.iter().position(|p| p.id == next) {
                self.show(next, Vec::new())?;
            }
        }
        let prj = self.project.work.project();
        let open: Vec<String> = self.tabs.iter().filter_map(|id| prj.pages.iter().find(|p| p.id == *id).map(openecraft_core::structure::page_full_name)).collect();
        let page = prj.pages.get(self.page).map(openecraft_core::structure::page_full_name);
        Ok(json!({ "closed": closed, "open": open, "page": page }))
    }

    /// Shows `page` with `ids` selected; the next calls see them. Refused while the user is in
    /// the middle of an edit, which the editor would cancel for it.
    fn show(&mut self, page: usize, ids: Vec<u64>) -> Result<Value, String> {
        if self.project.work.editing() {
            return Err(EDITING.into());
        }
        let result = selection_json(self.project.work.project(), page, &ids);
        (self.page, self.selection) = (page, ids.clone());
        self.show = Some((page, ids));
        Ok(result)
    }
}

fn editor_params(name: &str) -> &'static [Param] {
    EDITOR_TOOLS.iter().find(|(n, ..)| *n == name).map_or(&[], |t| t.2)
}

/// The argument `key` unless it is left out or null, as `params::check` takes it.
fn given<'v>(args: &'v Map<String, Value>, key: &str) -> Option<&'v Value> {
    args.get(key).filter(|v| !v.is_null())
}

/// The page `open_page` opens: by name, by the main function of a device or by position.
fn page_to_open(prj: &Project, a: &Args) -> Result<usize, String> {
    match (a.str("page"), a.str("device"), a.int("position")) {
        (Some(page), None, None) => openecraft_api::builtin::common::page_index(prj, page),
        (None, Some(tag), None) => {
            let index = openecraft_core::index::Index::build(prj);
            let main = index.devices.get(tag).and_then(|d| d.mains.first()).map(|l| l.page);
            main.or_else(|| prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == tag))).ok_or_else(|| coded(ErrorKind::NotFound, format!("No device {tag} is placed")))
        }
        (None, None, Some(n)) => usize::try_from(n).ok().filter(|n| (1..=prj.pages.len()).contains(n)).map(|n| n - 1).ok_or_else(|| coded(ErrorKind::OutOfRange, format!("No page at position {n}: the project has {} pages", prj.pages.len()))),
        _ => Err("open_page needs one of page, device or position".into()),
    }
}

/// The items `set_selection` selects on the page `page`: `ids`, or every function of the device `tag`.
fn items_to_select(prj: &Project, page: usize, a: &Args) -> Result<Vec<u64>, String> {
    let pg = prj.pages.get(page).ok_or_else(|| coded(ErrorKind::NotFound, "No page is open".into()))?;
    match a.str("tag") {
        Some(_) if given(a.0, "ids").is_some() => Err("set_selection takes ids or tag, not both".into()),
        Some(tag) => {
            let ids: Vec<u64> = pg.symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect();
            if ids.is_empty() {
                return Err(coded(ErrorKind::NotFound, format!("Device {tag} has no function on page {}: open_page with device opens the page of its main function", openecraft_core::structure::page_full_name(pg))));
            }
            Ok(ids)
        }
        None => {
            let all = openecraft_core::ops::all_ids(pg);
            let ids = a.ids("ids");
            match ids.iter().find(|id| !all.contains(id)) {
                Some(id) => Err(coded(ErrorKind::NotFound, format!("No item with id {id} on page {}", openecraft_core::structure::page_full_name(pg)))),
                None => Ok(ids),
            }
        }
    }
}

/// The tools of the editor's assistant ([`EditorHost`]) with the commands of `plugins`; the tools
/// of a project folder ([`FOLDER_TOOLS`]) are among them, offered while the project is in one.
pub fn editor_tools(plugins: &Plugins) -> Vec<ToolInfo> {
    let editor = EDITOR_TOOLS.iter().map(|(name, help, params)| ToolInfo { name: name.to_string(), help: help.to_string(), params: params.to_vec(), effect: Effect::Read, open_world: false });
    let save = ToolInfo { name: SAVE_PROJECT.0.to_string(), help: SAVE_PROJECT.1.to_string(), params: Vec::new(), effect: Effect::Change, open_world: false };
    project_tools(plugins).into_iter().filter(|t| t.name != MACHINE_TRANSLATE).chain(editor).chain([save]).chain(FOLDER_TOOLS.iter().map(|t| folder_info(t))).collect()
}

/// What a call of a tool of [`editor_tools`] does; it needs no project.
pub fn editor_effect(plugins: &Plugins, name: &str, args: &Map<String, Value>) -> Option<Effect> {
    if EDITOR_TOOLS.iter().any(|(n, ..)| *n == name) || name == library_tools::HISTORY.name || name == history_tools::QUERY.name {
        return Some(Effect::Read);
    }
    // It writes the file of the project: allowed by the user as a change is.
    if name == SAVE_PROJECT.0 || name == library_tools::FILES.name {
        return Some(Effect::Change);
    }
    if name == library_tools::SYNC.name {
        let dry = args.get("dry_run").is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"));
        return Some(if dry { Effect::Read } else { Effect::Change });
    }
    project_effect(plugins, name, args)
}

const TRANSLATOR_IN_THE_EDITOR: &str = "machine_translate waits for the translation service of a plugin, which the editor does not \
do on its window's thread: the user starts it in the Languages pane (Machine translation), or translate the lines of missing_words \
yourself and fill them in with fill_translations";

/// Whether a call runs a translator of a plugin (`machine_translate`), also as a step of a batch.
fn runs_a_translator(name: &str, args: &Map<String, Value>) -> bool {
    name == MACHINE_TRANSLATE
        || (name == output::BATCH.name
            && args.get("steps").and_then(Value::as_array).into_iter().flatten().any(|s| s.get("command").and_then(Value::as_str) == Some(MACHINE_TRANSLATE)))
}

/// The page `page` and the items `ids` on it, as the model reads them.
pub fn selection_json(prj: &Project, page: usize, ids: &[u64]) -> Value {
    let Some(pg) = prj.pages.get(page) else { return json!({ "page": Value::Null }) };
    let items: Vec<Value> = ids
        .iter()
        .map(|id| match pg.symbols.iter().find(|s| s.id == *id) {
            Some(s) => json!({ "id": id, "kind": "symbol", "symbol": s.sym, "tag": s.tag, "label": s.label }),
            None if pg.wires.iter().any(|w| w.id == *id) => json!({ "id": id, "kind": "wire" }),
            None if pg.texts.iter().any(|t| t.id == *id) => json!({ "id": id, "kind": "text" }),
            None => json!({ "id": id }),
        })
        .collect();
    json!({ "page": openecraft_core::structure::page_full_name(pg), "description": pg.description, "selected": items })
}

impl Host for EditorHost<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        let in_folder = self.project.work.folder().is_some();
        editor_tools(self.project.plugins).into_iter().filter(|t| in_folder || !FOLDER_TOOLS.iter().any(|f| f.name == t.name)).collect()
    }

    fn effect(&self, name: &str, args: &Map<String, Value>) -> Option<Effect> {
        editor_effect(self.project.plugins, name, args)
    }

    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        if let Some(tool) = FOLDER_TOOLS.iter().find(|t| t.name == name) {
            let Some((fs, dir)) = self.project.work.folder() else { return Err(format!("unknown tool: {name}")) };
            params::check(tool.params, args)?;
            let a = Args(args);
            let work = &mut *self.project.work;
            work.fold()?;
            if tool.name == history_tools::QUERY.name {
                return history_tools::query(&*fs, &dir, &a);
            }
            if tool.name == library_tools::HISTORY.name {
                return library_tools::history(work.project(), Some(&history::library(&*fs, &dir)), &a);
            }
            if tool.name == library_tools::FILES.name {
                let looked = work.library_files()?;
                self.project.changed |= !looked.applied.is_empty();
                return Ok(library_tools::files_answer(&looked));
            }
            let outcome = library_tools::sync(&*fs, work.project(), Some(&dir), &a)?;
            if let Some((next, notes)) = outcome.taken {
                // The notes before the take: the editor writes its folder with the edit.
                work.note_sync(notes);
                let made = work.change(library_tools::SYNC.name, &mut |prj| {
                    *prj = next.clone();
                    Ok(Value::Null)
                });
                if let Err(e) = made {
                    work.note_sync(Vec::new());
                    return Err(e);
                }
                self.project.changed = true;
            }
            return Ok(outcome.answer);
        }
        match name {
            "get_selection" => Ok(selection_json(self.project.work.project(), self.page, &self.selection)),
            "show_items" => {
                params::check(editor_params(name), args)?;
                let a = Args(args);
                let page = openecraft_api::builtin::common::page_index(self.project.work.project(), a.req("page"))?;
                self.show(page, a.ids("ids"))
            }
            "open_page" => {
                params::check(editor_params(name), args)?;
                let page = page_to_open(self.project.work.project(), &Args(args))?;
                self.show(page, Vec::new())
            }
            "close_page" => {
                params::check(editor_params(name), args)?;
                self.close_page(&Args(args))
            }
            "save_project" => {
                params::check(&[], args)?;
                let answer = self.project.work.saving()?;
                self.save = true;
                Ok(answer)
            }
            "set_selection" => {
                params::check(editor_params(name), args)?;
                let ids = items_to_select(self.project.work.project(), self.page, &Args(args))?;
                self.show(self.page, ids)
            }
            // The page shown (by its index, not its name) and its selection unless others are named.
            "preview" => {
                let tool = output::find(name).ok_or_else(|| missing(self, name))?;
                params::check(tool.params, args)?;
                self.project.plugins.may_export()?;
                let prj = self.project.work.project();
                let page = match given(args, "page") {
                    Some(p) => openecraft_api::builtin::common::page_index(prj, p.as_str().unwrap_or_default())?,
                    None if self.page < prj.pages.len() => self.page,
                    None => return Err(coded(ErrorKind::NotFound, "No page is open".into())),
                };
                let mut args = args.clone();
                if given(&args, "ids").is_none() {
                    args.insert("ids".into(), json!(if page == self.page { self.selection.clone() } else { Vec::new() }));
                }
                Ok(output::preview_page(self.project.plugins, prj, page, &Args(&args)))
            }
            _ if runs_a_translator(name, args) => Err(coded(ErrorKind::Refused, TRANSLATOR_IN_THE_EDITOR.into())),
            _ if !self.tools().iter().any(|t| t.name == name) => Err(missing(self, name)),
            _ => self.project.call(name, args),
        }
    }

    fn elsewhere(&self) -> &'static [(&'static str, &'static str)] {
        HEADLESS_ONLY
    }

    fn instructions(&self) -> String {
        EDITOR_INSTRUCTIONS.to_string()
    }

    fn prompts(&self) -> Value {
        self.project.prompts()
    }

    fn prompt(&self, name: &str, args: &Map<String, Value>) -> Result<String, String> {
        self.project.prompt(name, args)
    }
}

/// Numbers of the project are `f32`: as JSON they would show the binary noise of the
/// conversion (`41.79999923706055`). Numbers that are exactly an `f32` are written
/// as the shortest decimal of that `f32` (`41.8`); other numbers stay as they are.
pub fn tidy(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            if let Some(f) = n.as_f64().filter(|f| f.is_finite() && (*f as f32) as f64 == *f) {
                if let Some(short) = format!("{}", f as f32).parse::<f64>().ok().and_then(serde_json::Number::from_f64) {
                    *n = short;
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(tidy),
        Value::Object(map) => map.values_mut().for_each(tidy),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
