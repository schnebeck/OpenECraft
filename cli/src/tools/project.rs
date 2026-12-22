//! Project tools: files, project properties, undo / redo.

use super::{edit_copy, optional, param, Args, Kind, Param, Tool};
use crate::session::{Session, Upgrade};
use openecraft_core::model::*;
use openecraft_core::sample;
use openecraft_api::output::{BATCH, PROJECT_INFO, REDO, RUN_CODE, SET_PROJECT_INFO, UNDO};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

const DISCARD: Param = optional("discard", Kind::Bool, tr_const!("Discard unsaved changes of the open project"));
pub(super) const UPGRADE: Param = optional("upgrade", Kind::Bool, tr_const!("Upgrade a project of an older file format to the current one; the original is kept as <file>.format<N>.bak"));

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "new_project",
        help: tr_const!("Creates a new project (optionally the demo project) and saves it if a path is given"),
        params: &[
            optional("path", Kind::Str, tr_const!("File to save the project to (.oec; .oecproj: a project folder; .oecp: a split project in the folder of the file)")),
            optional("name", Kind::Str, tr_const!("Project name")),
            optional("creator", Kind::Str, tr_const!("Who creates the project (Created by)")),
            optional("date", Kind::Str, tr_const!("Date of the project")),
            optional("demo", Kind::Bool, tr_const!("Start from the demo project")),
            optional("example", Kind::Str, tr_const!("Start from an example project (names: list_examples)")),
            optional("template", Kind::Str, tr_const!("Start from a project template (list_project_templates: the bundled ones such as Machine or Motor starter direct on line, and those of the templates folder) or a template file")),
            optional("values", Kind::Object, tr_const!("Values of the parameters of the template (name: value, e.g. POWER_KW: 7.5); the others keep their default")),
            optional("wizard", Kind::Object, tr_const!("Start from the project wizard for meter cabinets with these answers (see plan_meter_cabinet)")),
            optional("edit", Kind::Bool, tr_const!("Open the template itself to change it: placeholders, parameters and page conditions stay (save_project_template saves it)")),
            optional("overwrite", Kind::Bool, tr_const!("Replace the file at path if it exists")),
            DISCARD,
        ],
        needs_project: false,
        run: new_project,
    },
    Tool {
        name: "list_examples",
        help: tr_const!("Lists the example projects, from a first circuit to a whole plant, with the features each one shows"),
        params: &[],
        needs_project: false,
        run: list_examples,
    },
    Tool {
        name: "open_project",
        help: tr_const!("Opens a project file or archive (one of an older file format is saved only with upgrade)"),
        params: &[param("path", Kind::Str, tr_const!("Project file (.oec), project folder (.oecproj), index of a split project (.oecp) or archive (.oecz)")), DISCARD, UPGRADE],
        needs_project: false,
        run: open_project,
    },
    Tool {
        name: "open_shared_project",
        help: tr_const!("Opens a project of the project server (--project-server, OPENECRAFT_PROJECT_SERVER) with the rights the server grants on it; changes are not sent back, save_project with a path writes a copy"),
        params: &[param("name", Kind::Str, tr_const!("Name of the project on the project server")), DISCARD],
        needs_project: false,
        run: open_shared_project,
    },
    Tool {
        name: "import_project",
        help: tr_const!("Opens the project file of another program, e.g. of Elektroplanung (.epr), as a new project; it has no file until save_project gets a path"),
        params: &[
            param("path", Kind::Str, tr_const!("File of the other program, e.g. a project of Elektroplanung (.epr)")),
            optional("importer", Kind::Str, tr_const!("Name of the importer (default: chosen by the extension)")),
            optional("options", Kind::Str, tr_const!("Parameters of the importer as name=value, separated by commas, e.g. fit=true")),
            optional("inspect", Kind::Bool, tr_const!("Imports nothing: says what to know before the import (e.g. how many sheets do not fit their page) and which parameters the importer has")),
            DISCARD,
        ],
        needs_project: false,
        run: import_project,
    },
    Tool {
        name: "import_into",
        help: tr_const!("Imports a file of another system into the open project, e.g. a device list: matches its records to the objects by their foreign key, else by device tag, and lists what would be added and changed; with dry_run false it makes the change as one undo step and records the foreign keys of the new devices"),
        params: &[
            param("path", Kind::Str, tr_const!("File of the other system, e.g. a device list (.csv)")),
            optional("merger", Kind::Str, tr_const!("Name of the import (default: chosen by the extension)")),
            optional("options", Kind::Str, tr_const!("Parameters of the import as name=value, separated by commas, e.g. system=erp")),
            optional("dry_run", Kind::Bool, tr_const!("Only list what the import would change (default: true)")),
            optional("only", Kind::Str, tr_const!("Imports only the records of these device tags, separated by commas (default: all but deletions; a device is deleted only when its tag is named here)")),
            optional("scheme", Kind::Str, tr_const!("Import scheme of the project, else of its master library, that says which columns hold the tag, the ID and the fields (list_import_schemes)")),
        ],
        needs_project: true,
        run: import_into,
    },
    Tool {
        name: "save_project",
        help: tr_const!("Saves the project to its file or to a new path"),
        params: &[optional("path", Kind::Str, tr_const!("New file name (save as)")), optional("upgrade", Kind::Bool, tr_const!("Agree that a project of an older file format is written over in the current one; the original is kept beside it"))],
        needs_project: true,
        run: save_project,
    },
    Tool {
        name: "new_project_id",
        help: tr_const!("Gives the open project folder a new project ID, e.g. a folder copied by hand that is to be a project of its own; the project stays as it is"),
        params: &[optional("keep", Kind::Bool, tr_const!("Keeps the ID instead: opening the folder copied by hand no longer says it is a copy"))],
        needs_project: true,
        run: new_project_id,
    },
    Tool { name: PROJECT_INFO.name, help: PROJECT_INFO.help, params: PROJECT_INFO.params, needs_project: true, run: project_info },
    Tool { name: SET_PROJECT_INFO.name, help: SET_PROJECT_INFO.help, params: SET_PROJECT_INFO.params, needs_project: true, run: set_project_info },
    Tool { name: UNDO.name, help: UNDO.help, params: UNDO.params, needs_project: true, run: undo },
    Tool { name: REDO.name, help: REDO.help, params: REDO.params, needs_project: true, run: redo },
    Tool { name: BATCH.name, help: BATCH.help, params: BATCH.params, needs_project: true, run: batch },
    Tool { name: RUN_CODE.name, help: RUN_CODE.help, params: RUN_CODE.params, needs_project: true, run: run_code },
];

fn ensure_unsaved_ok(s: &Session, a: &Args) -> Result<(), String> {
    if s.unsaved() && !a.flag("discard") {
        return Err(tr("The open project has unsaved changes: save it first or pass discard").to_string());
    }
    Ok(())
}

/// `project_info`: the project (`openecraft_api::output::project_json`, shared with the
/// editor) with its file and undo history.
fn summary(s: &mut Session) -> Result<Value, String> {
    let an = s.checked()?;
    let mut out = openecraft_api::output::project_json(s.project()?, &an.issues);
    out.insert("file".into(), json!(s.path.as_ref().map(|p| p.display().to_string())));
    out.insert("unsaved".into(), json!(s.unsaved()));
    out.insert("can_undo".into(), json!(s.can_undo()));
    out.insert("can_redo".into(), json!(s.can_redo()));
    Ok(Value::Object(out))
}

fn new_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    ensure_unsaved_ok(s, a)?;
    if let Some(path) = a.str("path").filter(|p| std::path::Path::new(p).exists() && !a.flag("overwrite")) {
        return Err(tr_fmt!("{} exists already: pass overwrite to replace it", path));
    }
    let mut prj = if a.flag("demo") {
        sample::demo_project()
    } else if let Some(key) = a.str("example") {
        sample::example(key).ok_or_else(|| tr_fmt!("Unknown example {}: see list_examples", key))?
    } else if let Some(answers) = a.value("wizard") {
        let w: openecraft_core::project_wizard::Wizard = serde_json::from_value(answers.clone()).map_err(|e| tr_fmt!("Not valid answers of the wizard: {}", e))?;
        w.check().map_err(|name| openecraft_api::builtin::common::too_large(name, answers.get(name)))?;
        openecraft_core::project_wizard::build(&w, &openecraft_core::project_wizard::catalog())?
    } else if let Some(t) = a.str("template") {
        let template = super::templates::find(s, t)?;
        if a.flag("edit") {
            openecraft_core::project_templates::from_template(&template, "", "")
        } else {
            openecraft_core::project_templates::instantiate(&template, a.str("name").unwrap_or_default(), &super::today(), &super::templates::given(a))?
        }
    } else {
        Project::new_with_id()
    };
    // A template opened to be edited keeps its own creator: no one signs it.
    if !(a.str("template").is_some() && a.flag("edit")) {
        openecraft_api::sign_new_project(&mut prj);
    }
    if let Some(name) = a.str("name") {
        prj.info.name = name.into();
    }
    // Empty values, as MCP clients send for those not given, keep the template's.
    if let Some(creator) = a.str("creator").filter(|v| !v.trim().is_empty()) {
        prj.info.creator = creator.into();
    }
    if let Some(date) = a.str("date").filter(|v| !v.trim().is_empty()) {
        prj.info.date = date.into();
    }
    s.replace(prj, None);
    if let Some(path) = a.str("path") {
        // A new project is a project folder unless the name asks for a file (a project
        // extension or `.json`); a dot in a name is no extension.
        let path = if path.to_lowercase().ends_with(".json") { path.to_string() } else { openecraft_core::projects::with_ext(path, openecraft_core::store::layout::EXT) };
        s.save(Some(&path))?;
    }
    summary(s)
}

fn list_examples(_: &mut Session, _: &Args) -> Result<Value, String> {
    let list: Vec<Value> = sample::EXAMPLES
        .iter()
        .map(|e| json!({ "name": e.key, "level": e.level, "title": tr(e.title), "description": tr(e.description) }))
        .collect();
    Ok(json!(list))
}

fn open_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    ensure_unsaved_ok(s, a)?;
    let conv = s.open_as(a.req("path"), if a.flag("upgrade") { Upgrade::Agreed } else { Upgrade::Ask })?;
    let mut out = summary(s)?;
    out["format"] = conv.from.shown();
    if let Some(note) = conv.message() {
        out["conversion"] = json!(note);
    }
    // Changes to a project of an older format stay in memory until the user agrees.
    if let Some(note) = s.not_written() {
        out["not_written"] = json!(note);
    }
    add_changed(s, &mut out)?;
    add_copy(s, &mut out);
    // Not asked here: the command that takes the sizes over is named.
    if !openecraft_core::text_sizes::is_iso(s.project()?) {
        out["text_heights"] = json!(tr("This project is from before text sizes were heights of the capitals (ISO 3098): its texts print about 11 % larger. upgrade_text_heights --mode scale keeps their printed height, scale_round rounds it to 0.1 mm, keep leaves the numbers"));
    }
    Ok(out)
}

fn open_shared_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    ensure_unsaved_ok(s, a)?;
    s.open_shared(a.req("name"))?;
    summary(s)
}

/// A project folder that looks like a copy made by hand of another one (`copy_of`, the
/// manifest of the other), added to an answer with what to do about it (`copy_note`);
/// an answer that is no object gets it on stderr. An MCP server confined to a folder
/// does not name another folder outside it.
pub(crate) fn add_copy(s: &Session, out: &mut Value) {
    let Some(of) = s.copy_of() else { return };
    let found = copy_answer(std::path::Path::new(of), s.mcp_root.as_deref());
    match out {
        Value::Object(map) => map.extend(found),
        _ => eprintln!("{}", Value::Object(found)),
    }
}

/// What [`add_copy`] adds for a copy of the folder of the manifest `of`, by an MCP server
/// confined to `root` if it is.
fn copy_answer(of: &std::path::Path, root: Option<&std::path::Path>) -> serde_json::Map<String, Value> {
    let visible = root.is_none_or(|root| crate::mcp::resolve(of).starts_with(crate::mcp::resolve(root)));
    let shown = openecraft_core::fsys::display_path(of);
    let note = match visible {
        true => tr_fmt!("This project folder looks like a copy of {}: new_project_id gives it a project ID of its own, new_project_id --keep keeps the ID", shown),
        false => tr("This project folder looks like a copy of another folder on this computer: new_project_id gives it a project ID of its own, new_project_id --keep keeps the ID").to_string(),
    };
    let mut found = serde_json::Map::new();
    if visible {
        found.insert("copy_of".into(), json!(shown));
    }
    found.insert("copy_note".into(), json!(note));
    found
}

/// Files of a project folder changed since this app last wrote it (a merge, a pull), as
/// the session read them: added to an answer (`changed_files`) with the data check of
/// `check_project_data` (`data_check`, read only: nothing is written into the folder).
/// An answer that is no object gets them on stderr.
pub(crate) fn add_changed(s: &Session, out: &mut Value) -> Result<(), String> {
    if s.changed.is_empty() {
        return Ok(());
    }
    let check = openecraft_api::builtin::management::data_check(s.project()?);
    match out {
        Value::Object(map) => {
            map.insert("changed_files".into(), json!(s.changed));
            map.insert("data_check".into(), check);
        }
        _ => eprintln!("{}", json!({ "changed_files": s.changed, "data_check": check })),
    }
    Ok(())
}

fn import_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    let inspect = a.flag("inspect");
    if !inspect {
        ensure_unsaved_ok(s, a)?;
    }
    let path = a.req("path");
    // What can be imported, for the answer to a file or a name no importer knows.
    let known = || s.plugins.importers().map(|i| format!("{} (.{})", i.name, i.extensions.join(", ."))).collect::<Vec<_>>().join("; ");
    let importer = match a.str("importer") {
        Some(name) => s.plugins.importer(name).ok_or_else(|| tr_fmt!("No importer named {} (importers: {})", name, known()))?,
        None => s.plugins.importer_for(path).ok_or_else(|| tr_fmt!("No importer reads {} (importers: {})", path, known()))?,
    }
    .clone();
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, e))?;
    if inspect {
        let parameters: Vec<Value> = importer.params.iter().map(|p| json!({ "name": p.name, "help": openecraft_api::params::text(&p.help) })).collect();
        return Ok(json!({ "importer": importer.name, "notes": importer.notes_of(&bytes)?, "parameters": parameters }));
    }
    let mut options = serde_json::Map::new();
    for (k, v) in super::output::split_options(a.str("options").unwrap_or_default())? {
        let p = importer.params.iter().find(|p| p.name == k).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let value = p.kind.parse(&v).ok_or_else(|| tr_fmt!("Parameter {} has the wrong type", k))?;
        options.insert(k, value);
    }
    let got = (importer.run)(&bytes, &openecraft_api::Args(&options))?;
    s.replace(got.project, None);
    let mut out = summary(s)?;
    out["importer"] = json!(importer.name);
    out["not_imported"] = json!(got.left_out);
    Ok(out)
}

fn import_into(s: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_core::interchange::{self, Action};
    let path = a.req("path");
    let known = || s.plugins.mergers().map(|m| format!("{} (.{})", m.name, m.extensions.join(", ."))).collect::<Vec<_>>().join("; ");
    let merger = match a.str("merger") {
        Some(name) => s.plugins.merger(name).ok_or_else(|| tr_fmt!("No import named {} (imports: {})", name, known()))?,
        None => s.plugins.merger_for(path).ok_or_else(|| tr_fmt!("No import reads {} (imports: {})", path, known()))?,
    }
    .clone();
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, e))?;
    let mut options = serde_json::Map::new();
    for (k, v) in super::output::split_options(a.str("options").unwrap_or_default())? {
        let p = merger.params.iter().find(|p| p.name == k).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let value = p.kind.parse(&v).ok_or_else(|| tr_fmt!("Parameter {} has the wrong type", k))?;
        options.insert(k, value);
    }
    let incoming = (merger.run)(&bytes, &openecraft_api::Args(&options))?;
    let prj = s.project()?;
    let scheme = a.str("scheme").filter(|n| !n.trim().is_empty()).map(|n| openecraft_api::builtin::integration::import_scheme(&openecraft_core::fsys::Native, prj, n.trim())).transpose()?;
    let mut proposal = interchange::propose_with(prj, &incoming, scheme.as_ref())?;
    // A deletion only when its tag is named.
    let chosen = match a.str("only") {
        Some(only) => only.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        None => proposal.rows.iter().filter(|r| r.action != Action::Delete).map(|r| r.key.clone()).collect(),
    };
    let apply = proposal.only(&chosen);
    if a.str("only").is_some() {
        proposal = apply.clone();
    }
    let dry_run = a.value("dry_run").and_then(Value::as_bool).unwrap_or(true);
    let applied = !dry_run && apply.changes_anything();
    if applied {
        edit_copy(s, "import_into", |prj| {
            interchange::apply(prj, &apply);
            Ok(())
        })?;
    }
    Ok(json!({
        "merger": merger.name,
        "system": proposal.system,
        "applied": applied,
        "added": proposal.count(Action::Add),
        "changed": proposal.count(Action::Change),
        "unchanged": proposal.count(Action::Unchanged),
        "ambiguous": proposal.count(Action::Ambiguous),
        "not_in_file": proposal.count(Action::Missing),
        "to_delete": proposal.count(Action::Delete),
        "deleted": if applied { apply.count(Action::Delete) } else { 0 },
        "scheme": proposal.scheme,
        "columns": proposal.columns,
        "rows": proposal.rows,
        "ignored_fields": proposal.ignored,
        "not_imported": proposal.left_out,
    }))
}

fn save_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    if a.flag("upgrade") {
        s.agree_upgrade();
    }
    // Another file than its own is a copy that leaves the project.
    if a.str("path").is_some_and(|p| s.path.as_deref() != Some(std::path::Path::new(p))) {
        s.plugins.may_export()?;
    }
    let path = s.save(a.str("path"))?;
    let mut out = json!({ "path": path.display().to_string() });
    // Files another program changed meanwhile were kept and read in.
    add_changed(s, &mut out)?;
    Ok(out)
}

fn new_project_id(s: &mut Session, a: &Args) -> Result<Value, String> {
    if a.flag("keep") {
        // False for a folder that was not told as a copy: nothing was recorded.
        return Ok(json!({ "kept": s.keep_project_id()? }));
    }
    let id = s.new_project_id()?;
    Ok(json!({ "project_id": id }))
}

fn project_info(s: &mut Session, _: &Args) -> Result<Value, String> {
    summary(s)
}

fn set_project_info(s: &mut Session, a: &Args) -> Result<Value, String> {
    let logo = match a.str("logo") {
        Some("") => Some(None),
        Some(path) => Some(Some(super::sheets::read_picture(path)?)),
        None => None,
    };
    edit_copy(s, "set_project_info", |prj| openecraft_api::output::set_project_info(prj, a, logo))?;
    summary(s)
}

fn undo(s: &mut Session, _: &Args) -> Result<Value, String> {
    let done = s.undo()?;
    Ok(json!({ "undone": done, "can_undo": s.can_undo(), "can_redo": s.can_redo() }))
}

fn redo(s: &mut Session, _: &Args) -> Result<Value, String> {
    let done = s.redo()?;
    Ok(json!({ "redone": done, "can_undo": s.can_undo(), "can_redo": s.can_redo() }))
}

fn batch(s: &mut Session, a: &Args) -> Result<Value, String> {
    let batch = openecraft_api::output::batch_steps(&s.plugins, a.0)?;
    if a.flag("dry_run") {
        return openecraft_api::output::preview_batch(&s.plugins, s.project()?, &batch, s.origin, s.is_folder());
    }
    s.run_batch(&batch).map(openecraft_api::output::batch_json)
}

fn run_code(s: &mut Session, a: &Args) -> Result<Value, String> {
    s.run_code(a.req("code"), a.flag("dry_run"))
}

#[cfg(test)]
mod tests;
