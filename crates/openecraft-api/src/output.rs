//! Tools of every front end that need the plugins besides the project: the project
//! check, reports, exports, new pages (of report kinds of plugins too) and the prompts
//! of the plugins, offered by the command line, the MCP server and the AI assistant
//! of the editor alike. Where a result goes to a file the
//! front end writes it ([`Files`]): the command line to disk, the editor not at all.

use crate::builtin::common::{enclosure_index, page_index, page_json, report_id, report_named, section_id};
use crate::builtin::tables::{kind, KIND};
use crate::params::{self, optional, param, text, Args, Kind, Param};
use crate::{CheckRun, Effect, Exported, Plugins, RunScope};
use openecraft_core::analysis::Analysis;
use openecraft_core::forms::{ReportRoot, ViewDef};
use openecraft_core::fsys::FileSystem;
use openecraft_core::issue::Severity;
use openecraft_core::model::{Page, PageKind, Project, ReportKind};
use openecraft_core::netlist::Netlist;
use openecraft_core::{frame, interchange, ops, page_templates, sections, structure, tables};
use openecraft_core::translation;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Map, Value};

/// Where the tools write files.
pub trait Files {
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String>;

    /// A file a tool reads (the check scheme of a run); a front end without files has none.
    fn read(&mut self, _path: &str) -> Result<Vec<u8>, String> {
        Err(tr("Files cannot be read here: give the content instead").to_string())
    }

    /// The file system a tool reads the company library of the project from (`export` with a
    /// profile the project lacks); a front end without files, or one that reads a master library
    /// only when its user trusts it (the editor), has none.
    fn file_system(&self) -> Option<&dyn FileSystem> {
        None
    }
}

/// A front end that writes no files: the tools return the content instead.
pub struct NoFiles;

impl Files for NoFiles {
    fn write(&mut self, _: &str, _: &[u8]) -> Result<(), String> {
        Err(tr("Files cannot be written here: leave out the path to get the content").to_string())
    }
}

pub type Run = fn(&Plugins, Option<&mut Project>, &Args, &mut dyn Files) -> Result<Value, String>;

pub struct Tool {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    pub needs_project: bool,
    /// What the tool may do; a tool with a `path` only reads when it is called without
    /// one ([`effect_of`]).
    pub effect: Effect,
    pub run: Run,
}

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "check",
        help: tr_const!("Checks the project (errors, warnings, hints), or a part of it: pages, a structure node, a device or objects"),
        params: &[
            optional("pages", Kind::Str, tr_const!("Only these pages (names separated by commas)")),
            optional("structure", Kind::Str, tr_const!("Only the pages of this structure node, e.g. =A1, +L1 or =A1+L1")),
            optional("device", Kind::Str, tr_const!("Only the symbols of this device or the cable definitions of this cable (its tag)")),
            optional("ids", Kind::Ids, tr_const!("Only these objects (ids of page items)")),
            optional("entire_project", Kind::Bool, tr_const!("Check the entire project whatever the scope says")),
            optional("completed_only", Kind::Bool, tr_const!("Check only the messages accepted as checked: those still found stay, the others are listed as resolved")),
            optional("scheme", Kind::Str, tr_const!("Check scheme for this run only: one of the project by its name or ID, a check scheme file, or its JSON")),
            optional("fail_on", Kind::Str, tr_const!("error or warning: the command fails when a message of this severity or a higher one is open, with the result as JSON on the last line (for scripts and CI)")),
        ],
        needs_project: true,
        effect: Effect::Read,
        run: check,
    },
    Tool {
        name: "list_checks",
        help: tr_const!("Lists the checks of the project check (built-in and of plugins) and whether they run"),
        params: &[],
        needs_project: true,
        effect: Effect::Read,
        run: list_checks,
    },
    Tool {
        name: "list_reports",
        help: tr_const!("Lists the reports (built-in and of plugins): name for report and title"),
        params: &[optional("search", Kind::Str, tr_const!("Words to find in the titles, names and search terms (standards such as VDE 0100-600) of the reports"))],
        needs_project: false,
        effect: Effect::Read,
        run: list_reports,
    },
    Tool {
        name: "list_report_steps",
        help: tr_const!("Lists the code steps of plugins a report definition can name (code): name and title"),
        params: &[],
        needs_project: false,
        effect: Effect::Read,
        run: list_report_steps,
    },
    Tool {
        name: "list_views",
        help: tr_const!("Lists the views (navigators and lists of objects, built-in, of plugins and of the project): name for run_view, title and inputs"),
        params: &[],
        needs_project: true,
        effect: Effect::Read,
        run: list_views,
    },
    Tool {
        name: "run_view",
        help: tr_const!("Shows one group of a view: the groups below it with their number of objects and the objects directly in it"),
        // The group is not named path: a path of a tool is a file (`effect_of`).
        params: &[
            optional("view", Kind::Str, tr_const!("View name as shown by list_views")),
            optional("definition", Kind::Str, tr_const!("A view definition as JSON instead of view, as define_view takes it; it is not stored")),
            optional("inputs", Kind::Object, tr_const!("The text typed into each input of the view, by its name, e.g. {\"text\": \"K1\"}")),
            optional("work_area", Kind::Str, tr_const!("Only the objects of this work area")),
            optional("group", Kind::List, tr_const!("The group to show: its path from an earlier answer (default: the outermost groups)")),
            optional("offset", Kind::Int, tr_const!("Number of objects of the group to skip (default 0)")),
            optional("limit", Kind::Int, tr_const!("Most objects to show (default 200)")),
        ],
        needs_project: true,
        effect: Effect::Read,
        run: run_view,
    },
    Tool {
        name: "report",
        help: tr_const!("Generates a report as table"),
        params: &[
            param("kind", Kind::Str, tr_const!("Report name as shown by list_reports")),
            optional("format", Kind::Str, tr_const!("json (default), csv or xlsx (Excel, needs path)")),
            optional("scheme", Kind::Str, tr_const!("Report scheme: its filter, sort order and columns")),
            optional("path", Kind::Str, tr_const!("File to write (xlsx)")),
        ],
        needs_project: true,
        effect: Effect::Change,
        run: report,
    },
    Tool {
        name: "list_exports",
        help: tr_const!("Lists the exports (built-in and of plugins): name for export, title, file extension and parameters"),
        params: &[],
        needs_project: false,
        effect: Effect::Read,
        run: list_exports,
    },
    Tool {
        name: "export",
        help: tr_const!("Exports the project in a format of list_exports; binary formats (dwg, jt) need an output file"),
        params: &[
            optional("format", Kind::Str, tr_const!("Export name as shown by list_exports (default: the export of the profile)")),
            optional("profile", Kind::Str, tr_const!("Export profile of the project, else of its master library (list_export_profiles): its export, language, parameters and the characters of the target; the other parameters given here win")),
            optional("language", Kind::Str, tr_const!("Language of the project texts and reports (a project language, default the source language)")),
            optional("path", Kind::Str, tr_const!("Output file; without it the content is returned")),
            optional("page", Kind::Str, tr_const!("Page (svg: required, dxf, dwg: default all pages)")),
            optional("options", Kind::Str, tr_const!("Further parameters of the export as name=value, separated by commas (see list_exports), e.g. harness=-WH1")),
        ],
        needs_project: true,
        effect: Effect::Change,
        run: export,
    },
    Tool {
        name: "preview",
        help: tr_const!("Draws a page as SVG as its preview shows it; options: in black and white, centred on items, with the items of layers that are not printed, without cross references (each off by default)"),
        params: &[
            optional("page", Kind::Str, tr_const!("Page (in the editor: default the page shown)")),
            optional("ids", Kind::Ids, tr_const!("Items drawn selected, which centre_view shows (in the editor: default the selection)")),
            optional("black_white", Kind::Bool, tr_const!("Black on white, as printed in black and white")),
            optional("centre_view", Kind::Bool, tr_const!("Only the area around the items, in the middle")),
            optional("invisible_objects", Kind::Bool, tr_const!("Also the items of layers that are not printed")),
            optional("cross_references", Kind::Bool, tr_const!("The cross references (default: shown)")),
        ],
        needs_project: true,
        effect: Effect::Read,
        run: preview,
    },
    Tool {
        name: "add_page",
        help: tr_const!("Adds a page"),
        params: &[
            optional("kind", Kind::Str, tr_const!("schematic, overview, graphic, cover, mounting, drilling or model_view (with enclosure), installation_plan (with building and level) or a report: table_of_contents, device_list, bill_of_materials, terminal_diagram, terminal_lineup, terminal_strip_overview, terminal_connections, plug_diagram, pin_connections, connection_list, device_connections, plc_assignment, potential_list, panel_wiring, cable_overview, cable_diagram, cable_connections, cable_sizing, revision_overview, harness_data, duct_fill, panel_legend, climate, marking, hose_list, pct_loops, fluid_netlist, hose_configuration, tubing_list, fluid_device_groups, electro_fluid")),
            optional("template", Kind::Str, tr_const!("Page template (list_page_templates) instead of kind")),
            optional("enclosure", Kind::Str, tr_const!("Enclosure of a mounting layout, drilling pattern or model view page")),
            optional("building", Kind::Str, tr_const!("Building of an installation plan page")),
            optional("level", Kind::Str, tr_const!("Level of an installation plan page: its name or number (1 = the lowest)")),
            optional("frame", Kind::Str, tr_const!("Plot frame (list_frames); default: the project's")),
            optional("after", Kind::Str, tr_const!("Insert after this page (default: at the end)")),
            optional("name", Kind::Str, tr_const!("Page name (default: next number)")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("section", Kind::Str, tr_const!("Section of the page (list_sections; default: that of the page before)")),
            optional("document", Kind::Str, tr_const!("Document kind (&) of the page, e.g. EFS (codes: list_structure); empty: none")),
        ],
        needs_project: true,
        effect: Effect::Change,
        run: add_page,
    },
    Tool {
        name: "table_get",
        help: tr_const!("Shows a table (devices, connections, terminals, cables, plugs, PLC, pages or parts) with its rows; the key of a row is used to change it"),
        params: &[KIND, optional("filter", Kind::Str, tr_const!("Only rows containing this text, or rows whose property satisfies a comparison such as power > 2 kW")), optional("path", Kind::Str, tr_const!("Write the table as CSV to this file")),
            optional("units", Kind::Object, tr_const!("Units of the quantity columns of defined properties, e.g. {\"user.drive_power\": \"W\"}")),
        ],
        needs_project: true,
        effect: Effect::Change,
        run: table_get,
    },
    Tool { name: "list_prompts", help: tr_const!("Lists the prompts of the plugins: tasks for an AI assistant with their parameters"), params: &[], needs_project: false, effect: Effect::Read, run: list_prompts },
    Tool {
        name: "get_prompt",
        help: tr_const!("Writes the text of a prompt of list_prompts for the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the prompt")), optional("arguments", Kind::Object, tr_const!("Parameters of the prompt"))],
        needs_project: true,
        effect: Effect::Read,
        run: get_prompt,
    },
];

/// A tool every front end with an open project offers but runs itself, since it needs
/// what only the front end has: its undo history, its file, the files and servers of
/// the machine. The front end reads files and asks servers first; what follows is
/// shared ([`project_json`], [`set_project_info`], `builtin::devices::assign_part`,
/// `builtin::sheets::add_title_block_image`).
pub struct Hosted {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    pub effect: Effect,
}

pub const UNDO: Hosted = Hosted { name: "undo", help: tr_const!("Undoes the last change"), params: &[], effect: Effect::Change };
pub const REDO: Hosted = Hosted { name: "redo", help: tr_const!("Redoes the last undone change"), params: &[], effect: Effect::Change };
pub const PROJECT_INFO: Hosted = Hosted { name: "project_info", help: tr_const!("Shows the project properties, file, number of pages and devices and the check result"), params: &[], effect: Effect::Read };
pub const SET_PROJECT_INFO: Hosted = Hosted {
    name: "set_project_info",
    help: tr_const!("Changes project properties"),
    params: &[
        optional("name", Kind::Str, tr_const!("Project name")),
        optional("description", Kind::Str, tr_const!("Description")),
        optional("company", Kind::Str, tr_const!("Company")),
        optional("creator", Kind::Str, tr_const!("Creator")),
        optional("date", Kind::Str, tr_const!("Date")),
        optional("revision", Kind::Str, tr_const!("Revision")),
        optional("properties", Kind::Object, tr_const!("User defined properties (name: value; an empty value removes it)")),
        optional("logo", Kind::Str, tr_const!("PNG or JPEG file of the project logo (cover page, title blocks); empty removes it")),
    ],
    effect: Effect::Change,
};
pub const ASSIGN_PART: Hosted = Hosted {
    name: "assign_part",
    help: tr_const!("Assigns a part to a device (from the project, the built-in catalog or the parts server)"),
    params: &[
        param("tag", Kind::Str, tr_const!("Device tag")),
        param("number", Kind::Str, tr_const!("Part number")),
        optional("count", Kind::Int, tr_const!("Quantity (default 1)")),
        optional("replace", Kind::Bool, tr_const!("Remove the parts assigned so far")),
    ],
    effect: Effect::Change,
};
pub const ADD_TITLE_BLOCK_IMAGE: Hosted = Hosted {
    name: "add_title_block_image",
    help: tr_const!("Adds an image (e.g. the company logo) to a title block of the project; without a file it shows the project logo"),
    params: &[
        param("title_block", Kind::Str, tr_const!("Title block of the project (list_title_blocks)")),
        optional("path", Kind::Str, tr_const!("PNG or JPEG file kept in the title block (default: the project logo)")),
        param("x", Kind::Num, tr_const!("Left edge in mm from the left of the title block area")),
        param("y", Kind::Num, tr_const!("Top edge in mm from the top of the title block area")),
        param("width", Kind::Num, tr_const!("Width in mm")),
        param("height", Kind::Num, tr_const!("Height in mm; the image keeps its aspect ratio inside")),
    ],
    effect: Effect::Change,
};

pub const BATCH: Hosted = Hosted {
    name: "batch",
    help: tr_const!("Runs commands one after another as one change: one undo step, with the checks, reports and drawing brought up to date once at the end. When a command fails, the whole batch is taken back and the error names the step (counted from 0). Only commands of the plugins can be steps, not tools of the session such as undo, save_project or add_page"),
    params: &[
        param("steps", Kind::List, tr_const!("The commands in their order: [{\"command\": \"set_page\", \"args\": {\"page\": \"1\", \"description\": \"Power\"}}, …]")),
        optional("dry_run", Kind::Bool, tr_const!("Change nothing: run the commands on a copy and answer with the changes they would make to each object")),
    ],
    effect: Effect::Change,
};

pub const RUN_CODE: Hosted = Hosted {
    name: "run_code",
    help: tr_const!("Preferred tool for AI agents running multi-step edits, loops, bulk updates or read-then-decide logic: executes one synchronous JavaScript program (no await) calling oec.<command>(args) on the command registry as a single batch and one undo step, keeping project data inside the engine. Use dry_run: true to preview the structured diff without applying. Every call is checked against the caller's rights and tool allowlist"),
    params: &[
        param("code", Kind::Str, tr_const!("Synchronous JavaScript program calling oec.<command>(args); the final expression is returned as JSON")),
        optional("dry_run", Kind::Bool, tr_const!("Preview changes as a structured diff without applying them (default: false)")),
    ],
    effect: Effect::Change,
};

/// The commands of the `steps` of a call of [`BATCH`] ([`Plugins::batch`]).
pub fn batch_steps(plugins: &Plugins, args: &Map<String, Value>) -> Result<crate::Batch, String> {
    plugins.batch(args.get("steps").and_then(Value::as_array).map_or(&[][..], Vec::as_slice))
}

/// The answer of [`BATCH`]: the answers of its commands.
pub fn batch_json(results: Vec<Value>) -> Value {
    json!({ "steps": results.len(), "results": results })
}

/// Most changes and ops a [`preview_batch`] lists one by one; beyond it the answer has their counts only.
pub const PREVIEW_LIMIT: usize = 1000;

/// The answer of a [`BATCH`] with `dry_run`, which changes neither `prj` nor its history: the commands run on a copy
/// with a history of its own, and besides their answers it lists the changes of every object (`compare_projects`)
/// and the typed ops of the step the batch would record (`ops`, as the operation journal writes them). Beyond
/// [`PREVIEW_LIMIT`] changes or ops the list is left out (`changes_limited`, `ops_limited`) and only the counts are kept.
pub fn preview_batch(plugins: &Plugins, prj: &Project, batch: &crate::Batch, origin: openecraft_core::engine::Origin, sync_ids: bool) -> Result<Value, String> {
    let mut copy = prj.clone();
    let mut history = openecraft_core::history::History::new(&copy);
    let (results, _) = plugins.run_batch(batch, &mut history, &mut copy, origin, sync_ids, false)?;
    let mut out = batch_json(results);
    out["dry_run"] = json!(true);
    let mut changes = changes_json(prj, &copy);
    let limited = changes["changes"].as_array().is_some_and(|l| l.len() > PREVIEW_LIMIT);
    if limited {
        changes["changes"] = json!([]);
    }
    out["changes"] = changes;
    out["changes_limited"] = json!(limited);
    let ops = history.next_undo().map_or(&[][..], |t| t.ops.as_slice());
    out["op_count"] = json!(ops.len());
    out["ops"] = if ops.len() > PREVIEW_LIMIT { json!([]) } else { ops_json(ops) };
    out["ops_limited"] = json!(ops.len() > PREVIEW_LIMIT);
    Ok(out)
}

/// `ops` as the lines of the operation journal write them (`engine::journal::LineOp`): typed ops with their values,
/// whole fields by their names.
pub fn ops_json(ops: &[openecraft_core::engine::Op]) -> Value {
    Value::Array(ops.iter().map(|op| serde_json::to_value(openecraft_core::engine::journal::LineOp::of(op)).unwrap_or(Value::Null)).collect())
}

/// The changes of every object that turn `before` into `after`, as `compare_projects` lists them.
pub fn changes_json(before: &Project, after: &Project) -> Value {
    crate::builtin::management::changes_json(after, before, &openecraft_core::compare::changes::changes(before, after))
}

/// The item of the `steps` of [`BATCH`] as JSON schema.
pub fn batch_step_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "command": { "type": "string" }, "args": { "type": "object" } },
        "required": ["command"],
        "additionalProperties": false
    })
}

/// The tools of [`Hosted`].
pub static HOSTED: &[Hosted] = &[UNDO, REDO, PROJECT_INFO, SET_PROJECT_INFO, ASSIGN_PART, ADD_TITLE_BLOCK_IMAGE, BATCH, RUN_CODE];

/// The project of `project_info` with the counts of `issues` (its check); the front end
/// adds its file and undo history.
pub fn project_json(prj: &Project, issues: &[openecraft_core::issue::Issue]) -> Map<String, Value> {
    let count = |sev| issues.iter().filter(|i| i.severity == sev && !i.accepted).count();
    let i = &prj.info;
    let value = json!({
        "name": i.name,
        "description": i.description,
        "company": i.company,
        "creator": i.creator,
        "date": i.date,
        "revision": i.revision,
        "properties": i.properties,
        "logo": i.logo.as_ref().map(|l| json!({ "name": l.file.name, "px": l.px })),
        "pages": prj.pages.len(),
        "devices": openecraft_core::index::Index::build(prj).devices.len(),
        "unknown_property_rows": openecraft_core::properties::unknown_rows(prj),
        "errors": count(Severity::Error),
        "warnings": count(Severity::Warning),
    });
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// `set_project_info` on `prj`; `logo` is the picture the front end read (`Some(None)`
/// removes the logo, `None` keeps it).
pub fn set_project_info(prj: &mut Project, a: &Args, logo: Option<Option<openecraft_core::forms::Picture>>) -> Result<(), String> {
    let info = &mut prj.info;
    for (name, field) in [
        ("name", &mut info.name),
        ("description", &mut info.description),
        ("company", &mut info.company),
        ("creator", &mut info.creator),
        ("date", &mut info.date),
        ("revision", &mut info.revision),
    ] {
        if let Some(v) = a.str(name) {
            *field = v.into();
        }
    }
    if let Some(Value::Object(props)) = a.value("properties") {
        let mut values = Vec::new();
        for (k, v) in props {
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Null => String::new(),
                _ => return Err(tr_fmt!("Property {} needs a text or a number", k)),
            };
            // A setting is checked as `set_setting` checks it, before a property is written.
            if let Some(d) = openecraft_core::settings::defs().find(|d| d.key == *k) {
                openecraft_core::settings::check_project(&d.key, &text)?;
                d.check(&text)?;
            }
            values.push((k.clone(), text));
        }
        for (k, v) in values {
            if openecraft_core::settings::defs().any(|d| d.key == k) {
                openecraft_core::settings::set(prj, &k, &v)?;
                continue;
            }
            // A property of the project is checked and kept as a row like every value of the API (a quantity in SI, #1211).
            if let Some(d) = openecraft_core::properties::valid_key(prj, &k) {
                let checked = if v.trim().is_empty() { String::new() } else { d.check(&v)? };
                openecraft_core::properties::put(prj, &openecraft_core::properties::Object::Project, &k, &checked);
                continue;
            }
            let info = &mut prj.info;
            match v.trim() {
                "" => info.properties.remove(&k),
                _ => info.properties.insert(k, v),
            };
        }
    }
    if let Some(logo) = logo {
        prj.info.logo = logo;
    }
    Ok(())
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

/// What a call does: a report or an export only reads unless it writes a file.
pub fn effect_of(tool: &Tool, args: &Map<String, Value>) -> Effect {
    let writes = args.get("path").and_then(Value::as_str).is_some_and(|p| !p.trim().is_empty());
    if tool.params.iter().any(|p| p.name == "path") && !writes {
        Effect::Read
    } else {
        tool.effect
    }
}

/// Whether a call puts the project, or a part of it, outside: an export, a picture of a page, or a file.
fn exports(tool: &Tool, args: &Map<String, Value>) -> bool {
    matches!(tool.name, "export" | "preview") || args.get("path").and_then(Value::as_str).is_some_and(|p| !p.trim().is_empty())
}

/// Runs `tool` for a front end under the rights of the user (roadmap 4.11): what leaves the project needs the right to
/// export; what a tool changes is checked with the step it makes.
pub fn run(tool: &Tool, plugins: &Plugins, prj: Option<&mut Project>, args: &Args, files: &mut dyn Files) -> Result<Value, String> {
    if exports(tool, args.0) {
        plugins.may_export()?;
    }
    (tool.run)(plugins, prj, args, files)
}

fn need(prj: Option<&mut Project>) -> Result<&mut Project, String> {
    prj.ok_or_else(|| tr("No project is open: use open_project or new_project first").to_string())
}

/// The issues of a check run ([`crate::run_check`]) with their counts; a completed-only run also
/// lists the accepted messages of its scope it no longer finds (`resolved`, [`resolved`]).
pub fn check_run_json(plugins: &Plugins, prj: &Project, run: &CheckRun) -> Value {
    let an = Analysis::build(prj);
    let mut issues = plugins.check_run(prj, &an, run, &[]);
    issues.sort_by_key(|i| (i.accepted, i.severity));
    let list: Vec<Value> = issues
        .iter()
        .map(|i| {
            json!({
                "severity": i.severity.key(),
                "message": i.message(),
                "check": i.check,
                "code": i.code(),
                "fingerprint": i.finding_key(),
                "content": i.content_key(),
                "accepted": i.accepted,
                "key": i.key(),
                "args": i.args(),
                "page": i.target.map(|(pg, _)| prj.pages[pg].name.clone()),
                "id": i.target.map(|(_, id)| id).filter(|id| *id != 0),
                "fix": i.fix.as_ref().map(|f| json!({ "title": f.title(), "command": f.command, "args": f.args })),
                "explanation": plugins.explanation(i),
            })
        })
        .collect();
    let count = |sev| issues.iter().filter(|i| i.severity == sev && !i.accepted).count();
    let accepted = issues.iter().filter(|i| i.accepted).count();
    let mut v = json!({ "errors": count(Severity::Error), "warnings": count(Severity::Warning), "accepted": accepted, "issues": list });
    if run.completed_only {
        v["resolved"] = json!(resolved(plugins, prj, run, &issues).iter().map(|a| json!({ "fingerprint": a.id, "message": a.message })).collect::<Vec<_>>());
    }
    v
}

/// The accepted messages a completed-only run no longer finds (`issues`, what it found): those of a
/// check that ran (switched on, its kind of message not off, not failed: a failed check found nothing) and, for a
/// part of the project, of an object in it (an accepted message without an object belongs to the whole project only).
pub fn resolved<'a>(plugins: &Plugins, prj: &'a Project, run: &CheckRun, issues: &[openecraft_core::issue::Issue]) -> Vec<&'a openecraft_core::model::checks::Accepted> {
    use openecraft_core::model::checks::Level;
    let failed: std::collections::BTreeSet<&str> = issues.iter().filter(|i| crate::host::is_failure(i)).map(|i| i.check.as_str()).collect();
    let ran = |id: &str| {
        let check = crate::accepted_check(id);
        let code = id.split(':').next().unwrap_or_default();
        plugins.checks().any(|c| c.name == check && c.runs(prj)) && !failed.contains(check) && prj.check_settings.level(code) != Some(Level::Off)
    };
    let objects = |id: &str| openecraft_core::issue::parse_key(id).map(|(_, _, ids)| ids).unwrap_or_default();
    let scope = run.object_ids(prj);
    // Every object in the scope: a run of a part covers a finding by any of its objects, but only one that holds them
    // all checked every object the finding is about.
    let in_scope = |id: &str| scope.as_ref().is_none_or(|scope| {
        let ids = objects(id);
        !ids.is_empty() && ids.iter().all(|id| scope.contains(id))
    });
    openecraft_core::checks::stale_accepted(prj, issues).into_iter().filter(|a| ran(&a.id) && in_scope(&a.id)).collect()
}

/// The check run of the parameters of the tool `check`: at most one of `pages`, `structure`,
/// `device` and `ids` gives the scope.
pub fn check_run_of(prj: &Project, a: &Args) -> Result<CheckRun, String> {
    let given: Vec<&str> = ["pages", "structure", "device"].into_iter().filter(|n| a.str(n).is_some_and(|v| !v.trim().is_empty())).chain((!a.ids("ids").is_empty()).then_some("ids")).collect();
    if given.len() > 1 {
        return Err(tr_fmt!("Give only one of {}", given.join(", ")));
    }
    let scope = match given.first().copied() {
        None => RunScope::Project,
        Some("pages") => {
            let pages: Vec<usize> = a.req("pages").split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| page_index(prj, n)).collect::<Result<_, _>>()?;
            if pages.is_empty() {
                return Err(tr("Name at least one page").to_string());
            }
            RunScope::Pages(pages)
        }
        Some("structure") => {
            let node = a.req("structure").trim();
            let pages: Vec<usize> = prj.pages.iter().enumerate().filter(|(_, pg)| in_structure_node(&structure::Dt::of_page(pg), node)).map(|(i, _)| i).collect();
            if pages.is_empty() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page belongs to the structure node {}", node)));
            }
            RunScope::Pages(pages)
        }
        Some("device") => {
            let tag = a.req("device").trim();
            // Its symbols and, of a cable, its cable definitions.
            let items: Vec<(usize, u64)> = prj
                .pages
                .iter()
                .enumerate()
                .flat_map(|(i, pg)| pg.symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).chain(pg.cable_defs.iter().filter(|d| d.cable == tag).map(|d| d.id)).map(move |id| (i, id)))
                .collect();
            if items.is_empty() {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No device {}", tag)));
            }
            RunScope::Items(items)
        }
        _ => {
            let ids = a.ids("ids");
            let items: Vec<(usize, u64)> = prj.pages.iter().enumerate().flat_map(|(i, pg)| openecraft_core::options::item_ids(pg).into_iter().filter(|id| ids.contains(id)).map(move |id| (i, id))).collect();
            if let Some(id) = ids.iter().find(|id| !items.iter().any(|i| i.1 == **id)) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page item with id {}", id)));
            }
            RunScope::Items(items)
        }
    };
    Ok(CheckRun { scope, entire_project: a.flag("entire_project"), completed_only: a.flag("completed_only") })
}

/// The page with the structure `page` lies in `node` (`=A1`, `+L1`, `==PRD=A1+L1-U1`): each aspect
/// the node names is the page's or a level above it (`=A1` above `=A1.2`, the product `U1` above `U1-A2`).
fn in_structure_node(page: &structure::Dt, node: &str) -> bool {
    use structure::Aspect;
    let node = structure::Dt::parse_structure(node);
    let named: Vec<Aspect> = Aspect::ALL.into_iter().filter(|a| !node.get(*a).is_empty()).collect();
    !named.is_empty()
        && named.into_iter().all(|a| {
            let (n, p) = (node.get(a), page.get(a));
            let below: &[char] = if a == Aspect::Product { &['.', '-'] } else { &['.'] };
            p == n || p.strip_prefix(n).is_some_and(|rest| rest.starts_with(below))
        })
}

fn check(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, files: &mut dyn Files) -> Result<Value, String> {
    let fail_on = match a.str("fail_on").map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some("error") => Some(false),
        Some("warning") => Some(true),
        Some(other) => return Err(tr_fmt!("Unknown severity {}: give error or warning", other)),
    };
    let v = check_scheme(plugins, need(prj)?, a, files)?;
    let count = |key: &str| v[key].as_u64().unwrap_or(0);
    let (errors, warnings) = (count("errors"), count("warnings"));
    match fail_on {
        Some(with_warnings) if errors > 0 || (with_warnings && warnings > 0) => Err(format!("{}\n{v}", tr_fmt!("The check found {} errors and {} warnings", errors, warnings))),
        _ => Ok(v),
    }
}

/// [`check`] without `fail_on`.
fn check_scheme(plugins: &Plugins, prj: &mut Project, a: &Args, files: &mut dyn Files) -> Result<Value, String> {
    let run = check_run_of(prj, a)?;
    let Some(scheme) = a.str("scheme").map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(check_run_json(plugins, prj, &run));
    };
    // The scheme applies to this run only: the project keeps its own.
    let mut with_scheme = prj.clone();
    let named = (!scheme.starts_with('{')).then(|| prj.check_settings.find(scheme)).flatten();
    if let Some(named) = named {
        // Checks switched off by a file of an earlier version stay with the scheme the project uses.
        with_scheme.check_settings.upgrade();
        with_scheme.check_settings.scheme_id = named.id.clone();
        return Ok(check_run_json(plugins, &with_scheme, &run));
    }
    let text = if scheme.starts_with('{') {
        scheme.to_string()
    } else {
        // A name no scheme of the project has is a file.
        let bytes = files.read(scheme).map_err(|e| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("The project has no check scheme {}, and it cannot be read as a file: {}", scheme, e)))?;
        String::from_utf8(bytes).map_err(|e| tr_fmt!("Not a check scheme: {}", e))?
    };
    openecraft_core::checks::apply_scheme(&mut with_scheme, &text)?;
    Ok(check_run_json(plugins, &with_scheme, &run))
}

fn list_checks(plugins: &Plugins, prj: Option<&mut Project>, _: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let prj = need(prj)?;
    let list: Vec<Value> = plugins.checks().map(|c| json!({ "name": c.name, "title": text(&c.title), "explanation": c.explanation.as_ref().map(text), "trade": c.trade, "enabled": c.runs(prj) })).collect();
    Ok(Value::Array(list))
}

fn list_reports(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let query = a.str("search").unwrap_or("");
    let reports = match prj {
        Some(prj) => plugins.reports_of(prj),
        None => plugins.reports().cloned().collect(),
    };
    Ok(Value::Array(
        reports
            .iter()
            .map(|r| (r, text(&r.title).to_string()))
            .filter(|(r, t)| r.matches(t, query))
            .map(|(r, t)| json!({ "name": r.name, "title": t, "keywords": r.keywords }))
            .collect(),
    ))
}

fn list_report_steps(plugins: &Plugins, _: Option<&mut Project>, _: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let step = |s: &crate::ReportStep| {
        let mut v = json!({ "name": s.name, "title": text(&s.title).to_string() });
        if let Some(reads) = step_reads(s) {
            v["reads"] = reads;
        }
        v
    };
    Ok(Value::Array(plugins.report_steps().map(step).collect()))
}

/// The areas a code step declares, by the names of the external protocol (lower case); None: it reads everything.
pub fn step_reads(s: &crate::ReportStep) -> Option<Value> {
    s.reads.as_ref().map(|r| r.areas.iter().map(|a| format!("{a:?}").to_lowercase()).collect())
}

fn list_views(plugins: &Plugins, prj: Option<&mut Project>, _: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let prj = need(prj)?;
    let titled = |title: &crate::Text, name: &str| if title.is_empty() { name.to_string() } else { text(title).to_string() };
    let view = |v: &ViewDef| {
        json!({
            "name": v.name,
            "title": titled(&v.title, &v.name),
            "root": v.root,
            "project": !plugins.views().any(|r| r.name == v.name),
            "inputs": v.inputs.iter().map(|i| json!({ "name": i.name, "label": titled(&i.label, &i.name) })).collect::<Vec<_>>(),
        })
    };
    Ok(Value::Array(plugins.views_of(prj).iter().map(view).collect()))
}

fn run_view(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let prj = &*need(prj)?;
    let (Ok(offset), Ok(limit @ 1..)) = (usize::try_from(a.int("offset").unwrap_or(0)), usize::try_from(a.int("limit").unwrap_or(200))) else {
        return Err(tr("limit must be at least 1 and offset at least 0").to_string());
    };
    let given = |name: &str| a.str(name).map(str::trim).filter(|v| !v.is_empty());
    let def = match (given("view"), given("definition")) {
        (Some(name), None) => plugins.view_of(prj, name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown view: {}", name)))?,
        (None, Some(json)) => crate::builtin::views::definition(json)?,
        _ => return Err(tr("Give either view or definition").to_string()),
    };
    let area = given("work_area").map(|name| prj.structures.work_area(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No work area named {}", name)))).transpose()?;
    let mut params = openecraft_view::ViewParams { area, ..Default::default() };
    for (name, value) in a.value("inputs").and_then(Value::as_object).into_iter().flatten() {
        let typed = value.as_str().ok_or_else(|| tr_fmt!("The value of the input {} must be a text", name))?;
        params.inputs.insert(name.clone(), typed.to_string());
    }
    let idx = openecraft_core::index::Index::build(prj);
    let an = openecraft_view::needs_analysis(&def).then(|| {
        let mut an = Analysis::build(prj);
        if def.root == ReportRoot::Issue {
            // As the editor lists them: by severity.
            an.issues = plugins.check(prj, &an);
            an.issues.sort_by_key(|i| i.severity);
        }
        an
    });
    let checks = plugins.checks().map(|c| (c.name.clone(), text(&c.title).to_string())).collect();
    let found = openecraft_view::rows_with(prj, &idx, an.as_ref(), &checks, &def)?;
    let root = openecraft_view::tree(prj, &def, &found, &params)?;
    let path: Vec<String> = a.value("group").and_then(Value::as_array).into_iter().flatten().map(|k| k.as_str().map_or_else(|| k.to_string(), str::to_string)).collect();
    let group = root.at(&path).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("The view {} has no group {}", def.name, path.join(" / "))))?;
    let below = |c: &openecraft_view::TreeNode| json!({ "path": path.iter().chain([&c.key]).collect::<Vec<_>>(), "title": c.title, "count": c.count });
    let row = |&i: &usize| {
        let r = &found.rows[i];
        let target = openecraft_view::target(&idx, r);
        json!({
            "object": openecraft_core::schema::path::reference(prj, &r.object),
            "title": openecraft_view::row_title(prj, &def, r, group.structured),
            "page": target.and_then(|(page, _)| prj.pages.get(page)).map(|p| &p.name),
            "item": target.map(|(_, id)| id),
            "cells": openecraft_view::cells(prj, &def, r),
        })
    };
    Ok(json!({
        "title": group.title,
        "groups": group.children.iter().map(below).collect::<Vec<_>>(),
        "rows": group.rows.iter().skip(offset).take(limit).map(row).collect::<Vec<_>>(),
        "total": group.rows.len(),
        "error": found.error,
    }))
}

fn report(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, files: &mut dyn Files) -> Result<Value, String> {
    let prj = need(prj)?;
    let reports = plugins.reports_of(prj);
    let r = report_named(&reports, a.req("kind"))?;
    let (id, title) = (openecraft_core::model::ReportId::new(&r.name), text(&r.title).to_string());
    let mut an = Analysis::build(prj);
    an.set_reports(reports);
    let mut table = an.report(prj, id).map(|t| (*t).clone()).unwrap_or_default();
    if table.failed {
        return Err(table.rows.into_iter().flatten().collect::<Vec<_>>().join(" "));
    }
    let mut unknown: Vec<String> = Vec::new();
    let form = a.str("scheme").map(|name| prj.forms.schemes.iter().find(|s| s.kind == id && s.name == name).map(|s| &s.form).ok_or_else(|| tr_fmt!("Unknown report scheme: {}", name))).transpose()?;
    // Without a scheme: the report's columns, without the part data only schemes show.
    if form.is_some() || !table.on_demand.is_empty() {
        if let Some(form) = form {
            unknown = openecraft_core::forms::unknown_columns(form, &table).into_iter().map(String::from).collect();
        }
        let t = openecraft_core::report_blocks::scheme_table(&table, form);
        let cols = openecraft_core::forms::report_columns(form, &t);
        let mut rows: Vec<Vec<String>> = t.rows.iter().map(|r| cols.iter().map(|&c| r.get(c).cloned().unwrap_or_default()).collect()).collect();
        let mut targets = t.targets.clone();
        // The total row of the scheme in place of the report's own.
        let summed = form.map(|f| openecraft_core::report_blocks::form_totals(&table, f)).unwrap_or_default();
        let total = openecraft_core::report_blocks::total_row(&t, &(0..t.rows.len()).collect::<Vec<_>>(), &cols, &summed);
        let sum_rows = usize::from(form.is_some() && !t.rows.is_empty() && total.iter().any(|c| !c.is_empty()));
        if sum_rows > 0 {
            rows.push(total);
            targets.push(None);
        }
        table = openecraft_core::table::Table {
            headers: cols.iter().map(|&c| t.headers[c].clone()).collect(),
            widths: cols.iter().map(|&c| t.widths[c]).collect(),
            rows,
            targets,
            sum_rows,
            ..Default::default()
        };
    }
    match a.str("format").unwrap_or("json") {
        "csv" => Ok(Value::String(table.to_csv())),
        "json" => {
            let mut out = json!({ "report": id.as_str(), "title": title, "headers": table.header_texts(), "rows": table.rows });
            // Names of the scheme that are no column of the report: misspelt, or part data that does not exist.
            if !unknown.is_empty() {
                out["warnings"] = json!([tr_fmt!("The scheme names columns the report does not have: {}", unknown.join(", "))]);
                out["unknown_columns"] = json!(unknown);
            }
            Ok(out)
        }
        "xlsx" => {
            let path = a.str("path").ok_or_else(|| tr("The format xlsx needs a path").to_string())?;
            let bytes = openecraft_core::xlsx::write(&[(title, table.sheet_rows())]);
            files.write(path, &bytes)?;
            Ok(json!({ "path": path, "rows": table.rows.len() }))
        }
        other => Err(tr_fmt!("Unknown format: {}", other)),
    }
}

fn table_get(_: &Plugins, prj: Option<&mut Project>, a: &Args, files: &mut dyn Files) -> Result<Value, String> {
    let prj = need(prj)?;
    let kind = kind(a)?;
    let units: tables::ViewUnits = a.value("units").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
    let all = tables::rows_in(prj, &Netlist::build(prj, true), &Netlist::build(prj, false), kind, &units);
    let rows: Vec<tables::Row> = tables::filter_rows(prj, kind, &all, a.str("filter").unwrap_or(""))?.into_iter().cloned().collect();
    if let Some(path) = a.str("path").filter(|p| !p.trim().is_empty()) {
        files.write(path, tables::to_csv(prj, kind, &rows).as_bytes())?;
        return Ok(json!({ "path": path, "rows": rows.len() }));
    }
    let columns = kind.columns();
    let extra = tables::property_columns(prj, kind, &units);
    let names: Vec<&str> = columns.iter().map(|c| c.name).chain(extra.iter().map(|c| c.name.as_str())).collect();
    let rows: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut m = Map::new();
            m.insert("key".into(), json!(r.key));
            for (name, cell) in names.iter().zip(&r.cells) {
                m.insert((*name).into(), json!(cell));
            }
            if r.locked {
                m.insert("locked".into(), json!(true));
            }
            Value::Object(m)
        })
        .collect();
    Ok(json!({ "columns": columns.iter().map(|c| json!({ "name": c.name, "editable": c.editable })).chain(extra.iter().map(|c| json!({ "name": c.name, "editable": true, "property": c.key, "unit": c.unit }))).collect::<Vec<_>>(), "rows": rows }))
}

fn list_exports(plugins: &Plugins, _: Option<&mut Project>, _: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let list: Vec<Value> = plugins
        .exporters()
        .map(|e| json!({ "name": e.name, "title": text(&e.title), "extension": e.extension, "binary": e.binary, "params": e.params.iter().map(|p| p.name.as_ref()).collect::<Vec<_>>(), "accepts": e.accepts }))
        .collect();
    Ok(Value::Array(list))
}

/// `name=value` pairs separated by commas; a part without `=` continues the value
/// before it, so page lists keep their commas (`pages=1-3, 5`).
pub fn split_options(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for part in text.split(',').filter(|p| !p.trim().is_empty()) {
        let pair = part.split_once('=').filter(|(k, _)| !k.trim().is_empty() && !k.trim().contains(char::is_whitespace));
        match (pair, out.last_mut()) {
            (Some((k, v)), _) => out.push((k.trim().to_string(), v.to_string())),
            (None, Some((_, v))) => {
                v.push(',');
                v.push_str(part);
            }
            (None, None) => return Err(tr_fmt!("Option {} needs the form name=value", part.trim())),
        }
    }
    Ok(out.into_iter().map(|(k, v)| (k, v.trim().to_string())).collect())
}

fn preview(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let prj = need(prj)?;
    let page = page_index(prj, a.str("page").ok_or_else(|| tr_fmt!("Missing parameter: {}", "page"))?)?;
    Ok(preview_page(plugins, prj, page, a))
}

/// The page `page` as SVG as the `preview` tool draws it with the options of `a`; a host
/// that knows the page shown gives it by its index.
pub fn preview_page(plugins: &Plugins, prj: &Project, page: usize, a: &Args) -> Value {
    let shown = openecraft_core::svg::Preview {
        black_white: a.flag("black_white"),
        centre_view: a.flag("centre_view"),
        invisible_objects: a.flag("invisible_objects"),
        cross_references: a.0.get("cross_references").and_then(Value::as_bool).unwrap_or(true),
        selected: a.ids("ids"),
    };
    let mut an = Analysis::build(prj);
    an.set_reports(plugins.reports_of(prj));
    Value::String(openecraft_core::svg::page_preview(prj, &an, page, &shown))
}

/// Runs an exporter of the registry: `page` and the file name of `path` are passed
/// on if the exporter takes them; the texts are generated in `language`.
fn export(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, files: &mut dyn Files) -> Result<Value, String> {
    let out = export_content(plugins, files.file_system(), need(prj)?, a, a.str("path"))?;
    let changed = serde_json::to_value(&out.changed).unwrap_or_default();
    match a.str("path") {
        Some(path) => {
            let content = out.into_bytes();
            files.write(path, &content)?;
            Ok(json!({ "path": path, "bytes": content.len(), "changed": changed }))
        }
        None if out.changed.is_empty() => out.text().map(Value::String).ok_or_else(|| tr("This format needs an output file (path)").to_string()),
        None => {
            let content = out.text().ok_or_else(|| tr("This format needs an output file (path)").to_string())?;
            Ok(json!({ "content": content, "changed": changed }))
        }
    }
}

/// Runs the exporter `format` with `language`, `page` and `options` of `a`, or those of
/// the export profile `profile` (the others given win): the project's, else that of its company
/// library on `fs` (none: the project's only); `file` is the name of the file it goes to.
pub fn export_content(plugins: &Plugins, fs: Option<&dyn FileSystem>, prj: &Project, a: &Args, file: Option<&str>) -> Result<Exported, String> {
    plugins.may_export()?;
    let profile = match (a.str("profile"), fs) {
        (Some(p), Some(fs)) => Some(crate::builtin::integration::export_profile(fs, prj, p)?),
        (Some(p), None) => Some(interchange::profile(prj, p)?.clone()),
        (None, _) => None,
    };
    let profile = profile.as_ref();
    let name = a.str("format").or(profile.map(|p| p.exporter.as_str())).ok_or_else(|| tr_fmt!("Missing parameter: {}", "format"))?;
    let e = plugins.exporter(name).cloned().ok_or_else(|| tr_fmt!("Unknown format: {}", name))?;
    let language = a.str("language").or(profile.map(|p| p.language.as_str()).filter(|l| !l.is_empty()));
    let lang = match language {
        Some(l) => {
            let code = translation::normalize_code(l).filter(|c| prj.languages.all().contains(c));
            code.ok_or_else(|| tr_fmt!("{} is not a language of the project", l))?
        }
        None => prj.languages.source.clone(),
    };
    let takes = |n: &str| e.params.iter().any(|p| p.name == n);
    let mut args = match profile {
        Some(p) => interchange::profile_args(p, &e.params)?,
        None => Map::new(),
    };
    let charset = args.remove(interchange::CHARSET);
    if let Some(page) = a.str("page").filter(|_| takes("page")) {
        args.insert("page".into(), page.into());
    }
    if let Some(path) = file.filter(|_| takes("file")) {
        args.insert("file".into(), path.rsplit(['/', '\\']).next().unwrap_or(path).into());
    }
    for (k, v) in split_options(a.str("options").unwrap_or_default())? {
        let p = e.params.iter().find(|p| p.name == k).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let value = p.kind.parse(&v).ok_or_else(|| tr_fmt!("Parameter {} has the wrong type", k))?;
        args.insert(k, value);
    }
    params::check(&e.params, &args)?;
    // Only an exporter that writes names in the characters of its target reads them.
    if let Some(c) = charset.filter(|_| e.accepts.is_some()) {
        args.insert(interchange::CHARSET.into(), c);
    }
    translation::with_language(prj, &lang, |prj| {
        let mut an = Analysis::build(prj);
        an.set_reports(plugins.reports_of(prj));
        (e.run)(prj, &an, &Args(&args))
    })
}

fn add_page(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let report = match a.str("kind").map(|k| k.trim().to_ascii_lowercase()) {
        Some(k) if !matches!(k.as_str(), "schematic" | "overview" | "graphic" | "graphics" | "cover" | "mounting" | "drilling" | "installation_plan" | "model_view") => {
            Some(report_id(plugins, prj.as_deref(), &k).map_err(|_| tr_fmt!("Unknown page type: {} (schematic, overview, graphic, cover, mounting, drilling, installation_plan, model_view or a report of list_reports)", k))?)
        }
        _ => None,
    };
    let prj = need(prj)?;
    let template = match a.str("template") {
        Some(name) => Some(page_templates::find(prj, name).ok_or_else(|| tr_fmt!("No page template named {}", name))?),
        None => None,
    };
    let kind = match (a.str("kind").map(|k| k.trim().to_ascii_lowercase()), &template) {
        (Some(k), _) => match k.as_str() {
            "schematic" => PageKind::Schematic,
            "overview" => PageKind::Overview,
            "graphic" | "graphics" => PageKind::Graphic,
            "cover" => PageKind::Cover,
            "mounting" | "drilling" | "model_view" => {
                let name = a.str("enclosure").ok_or_else(|| tr("A mounting layout, drilling pattern or model view page needs its enclosure").to_string())?;
                let id = prj.layout.enclosures.get(enclosure_index(prj, name)?).map(|e| e.id).unwrap_or_default();
                match k.as_str() { "mounting" => PageKind::Mounting(id), "drilling" => PageKind::Drilling(id), _ => PageKind::Model(id) }
            }
            "installation_plan" => PageKind::InstallationPlan(plan_level(prj, a)?),
            _ => PageKind::Report(report.unwrap_or(ReportKind::DeviceList.into())),
        },
        (None, Some(t)) => t.kind,
        (None, None) => PageKind::Schematic,
    };
    if let Some(f) = a.str("frame") {
        if !frame::names(prj).iter().any(|n| n == f) {
            return Err(tr_fmt!("No plot frame named {}", f));
        }
    }
    let at = match a.str("after") {
        Some(after) => page_index(prj, after)? + 1,
        None => prj.pages.len(),
    };
    let section = a.str("section").map(|s| section_id(prj, s)).transpose()?;
    let mut codes = Vec::new();
    for kind in structure::PAGE_ASPECTS {
        if let Some(v) = a.str(kind.key) {
            codes.push((kind, structure::check_code(kind, v)?));
        }
    }
    let name = match a.str("name") {
        Some(name) => {
            let mut like = Page::default();
            like.designation.extend(codes.iter().filter(|(_, c)| !c.is_empty()).map(|(k, c)| (k.key.to_string(), c.clone())));
            Some(structure::page_name::check(prj, None, name, &structure::page_designation(&like))?)
        }
        None => None,
    };
    let mut i = match template {
        Some(mut t) => {
            t.kind = kind;
            page_templates::insert(prj, &t, at)
        }
        None => ops::add_page(prj, kind, at),
    };
    if let Some(section) = section {
        i = sections::place_new_page(prj, i, section);
    }
    for (kind, code) in &codes {
        structure::set_page_aspect(prj, i, kind, code);
    }
    if !codes.is_empty() && prj.structures.page_numbers == structure::PageNumbers::PerDesignation {
        prj.pages[i].name = sections::next_name_like(prj, i);
    }
    let pg = &mut prj.pages[i];
    if let Some(f) = a.str("frame") {
        pg.frame = f.into();
    }
    if let Some(name) = name {
        pg.name = name;
    }
    if let Some(d) = a.str("description") {
        pg.description = d.into();
    }
    Ok(page_json(pg))
}

/// The level of an installation plan page: `building` and `level`; the only building
/// may be left out.
fn plan_level(prj: &Project, a: &Args) -> Result<u64, String> {
    use openecraft_core::panel::buildings as bld;
    let bi = match a.str("building") {
        Some(name) => bld::building_index(&prj.layout, name).ok_or_else(|| tr_fmt!("No building named {}", name))?,
        None if prj.layout.buildings.len() == 1 => 0,
        None => return Err(tr("An installation plan page needs its building and level").into()),
    };
    let b = &prj.layout.buildings[bi];
    let key = a.str("level").ok_or_else(|| tr("An installation plan page needs its building and level").to_string())?;
    bld::level_index(b, key).map(|li| b.levels[li].id).ok_or_else(|| tr_fmt!("No level {} in {}", key, b.name))
}

/// The prompts of the plugins as a list (MCP `prompts/list`, `list_prompts`).
pub fn prompts_json(plugins: &Plugins) -> Value {
    let list: Vec<Value> = plugins
        .prompts()
        .map(|p| {
            let params: Vec<Value> = p.params.iter().map(|a| json!({ "name": a.name, "description": a.help, "required": a.required })).collect();
            json!({ "name": p.name, "title": p.title, "description": p.help, "arguments": params })
        })
        .collect();
    Value::Array(list)
}

fn list_prompts(plugins: &Plugins, _: Option<&mut Project>, _: &Args, _: &mut dyn Files) -> Result<Value, String> {
    Ok(prompts_json(plugins))
}

/// The text of the prompt `name` for the project; arguments given as text (MCP sends
/// strings) take the type of their parameter.
pub fn prompt_text(plugins: &Plugins, prj: &Project, name: &str, args: &Map<String, Value>) -> Result<String, String> {
    let prompt = plugins.prompt(name).ok_or_else(|| tr_fmt!("Unknown prompt: {}", name))?;
    let mut typed = Map::new();
    for (k, v) in args {
        let kind = prompt.params.iter().find(|p| p.name == k.as_str()).map(|p| p.kind);
        let value = match (kind, v) {
            (Some(kind), Value::String(s)) if kind != Kind::Str => kind.parse(s).unwrap_or_else(|| v.clone()),
            _ => v.clone(),
        };
        typed.insert(k.clone(), value);
    }
    plugins.prompt_text(prompt, prj, &typed)
}

fn get_prompt(plugins: &Plugins, prj: Option<&mut Project>, a: &Args, _: &mut dyn Files) -> Result<Value, String> {
    let args = a.value("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
    prompt_text(plugins, need(prj)?, a.req("name"), &args).map(Value::String)
}

#[cfg(test)]
mod tests;
