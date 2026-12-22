//! The tools of the command line and the MCP server that need the session or the
//! machine (files, parts server, Autodesk Vault, undo); the operations on the project are commands
//! of the built-in plugins (`openecraft_api::builtin`). A tool has typed parameters
//! (from which the JSON schema and the command line parsing follow) and returns JSON.
//! Help texts are English (`tr_const!`); the command line shows them translated, MCP
//! clients get them as they are. The commands of plugins (`openecraft_api`) follow the
//! built-in tools. The project check, reports, exports and prompts are shared with the
//! editor's AI assistant (`openecraft_api::output`).

mod config;
mod devices;
mod files;
mod integration;
mod languages;
mod library;
mod lighting;
mod management;
pub(crate) use management::today;
mod output;
mod pages;
mod panel;
mod parts;
mod plc;
mod plugins;
mod reports;
pub(crate) mod project;
mod properties;
mod sheets;
mod simulation;
mod structure;
mod tables;
mod templates;
mod vault;
mod workspaces;
#[cfg(test)]
mod workflows;

use crate::session::Session;
use openecraft_api::builtin::common;
use openecraft_api::params;
pub use openecraft_api::params::{optional, param, Args, Kind, Param};
use openecraft_api::{Command, Effect, Origin};
use openecraft_i18n::tr;
use serde_json::{Map, Value};

pub type Run = fn(&mut Session, &Args) -> Result<Value, String>;

pub struct Tool {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    /// Works on the open project (the command line opens `--project` first).
    pub needs_project: bool,
    pub run: Run,
}

pub fn all() -> impl Iterator<Item = &'static Tool> {
    [project::TOOLS, management::TOOLS, pages::TOOLS, sheets::TOOLS, devices::TOOLS, plc::TOOLS, tables::TOOLS, panel::TOOLS, lighting::TOOLS, integration::TOOLS, languages::TOOLS, library::TOOLS, structure::TOOLS, templates::TOOLS, properties::TOOLS, files::TOOLS, config::TOOLS, reports::TOOLS, simulation::TOOLS, parts::TOOLS, vault::TOOLS, plugins::TOOLS, workspaces::TOOLS].into_iter().flatten()
}

/// Names of the tools of the command line, which plugins must not take.
pub fn names() -> impl Iterator<Item = &'static str> {
    all().map(|t| t.name).chain(openecraft_api::output::TOOLS.iter().map(|t| t.name))
}

/// Tools of this crate that only read (the project, files, the parts server, the
/// vault) and whose name does not start with `list_` or `get_`. A tool that can write
/// a file (`report`, `table_get`) is not one of them.
const READ: &[&str] = &["plugin_pane", "project_info", "check_files", "check_parts", "show_file", "find_device", "template_values", "archive_info", "library_history", "project_history", "enclosure_systems", "integration_connectors", "parts_search", "parts_history", "parts_catalogs", "parts_users", "parts_get", "vault_browse", "vault_items", "simulation_step", "stop_simulation"];

/// Tools outside the areas `parts_…` and `vault_…` that ask the parts server or the project server.
const SERVER: &[&str] = &["assign_part", "open_shared_project"];

/// Runs `f` on a copy of the open project and makes what it changed one undo step named `command`
/// ([`Session::edit_typed`]); a failure changes nothing.
pub fn edit_copy<R>(s: &mut Session, command: &str, f: impl FnOnce(&mut openecraft_core::model::Project) -> Result<R, String>) -> Result<R, String> {
    s.edit_typed(command, |prj| {
        let mut next = prj.clone();
        let r = f(&mut next)?;
        Ok((next, r))
    })
}

pub fn find(name: &str) -> Option<&'static Tool> {
    all().find(|t| t.name == name)
}

/// A built-in tool or a command of a plugin: both are commands of the command line and
/// tools of the MCP server.
#[derive(Clone)]
pub enum Entry {
    Tool(&'static Tool),
    /// Check, reports, exports and prompts (shared with the editor).
    Output(&'static openecraft_api::output::Tool),
    Plugin(Command),
}

impl From<&'static Tool> for Entry {
    fn from(t: &'static Tool) -> Entry {
        Entry::Tool(t)
    }
}

impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Entry::Tool(t) => t.name,
            Entry::Output(t) => t.name,
            Entry::Plugin(c) => &c.name,
        }
    }

    /// Help text in English (MCP clients).
    pub fn help(&self) -> &str {
        match self {
            Entry::Tool(t) => t.help,
            Entry::Output(t) => t.help,
            Entry::Plugin(c) => &c.help,
        }
    }

    /// Help text in the current language.
    pub fn help_text(&self) -> &str {
        match self {
            Entry::Tool(t) => tr(t.help),
            Entry::Output(t) => tr(t.help),
            Entry::Plugin(c) => params::text(&c.help),
        }
    }

    pub fn params(&self) -> &[Param] {
        match self {
            Entry::Tool(t) => t.params,
            Entry::Output(t) => t.params,
            Entry::Plugin(c) => &c.params,
        }
    }

    /// What the tool does (the annotations of the MCP tools).
    pub fn effect(&self) -> Effect {
        match self {
            Entry::Tool(t) if READ.contains(&t.name) => Effect::Read,
            Entry::Tool(t) => openecraft_api::builtin::effect(t.name),
            Entry::Output(t) => t.effect,
            Entry::Plugin(c) => c.effect,
        }
    }

    /// The tool reaches beyond the project and its files: a server, or the program of
    /// an external plugin.
    pub fn open_world(&self, session: &Session) -> bool {
        match self {
            // A batch runs the commands of external plugins too.
            Entry::Tool(t) if t.name == openecraft_api::output::BATCH.name => session.plugins.list().iter().any(|l| l.origin != Origin::BuiltIn),
            Entry::Tool(t) => t.name.starts_with("parts_") || t.name.starts_with("vault_") || SERVER.contains(&t.name),
            Entry::Output(_) => false,
            Entry::Plugin(c) => !session.plugins.list().iter().any(|l| l.origin == Origin::BuiltIn && l.registry.commands.iter().any(|b| b.name == c.name)),
        }
    }

    pub fn needs_project(&self) -> bool {
        match self {
            Entry::Tool(t) => t.needs_project,
            Entry::Output(t) => t.needs_project,
            Entry::Plugin(c) => c.needs_project,
        }
    }
}

/// The built-in tools followed by the commands of the enabled plugins.
pub fn entries(session: &Session) -> Vec<Entry> {
    let output = openecraft_api::output::TOOLS.iter().map(Entry::Output);
    all().map(Entry::Tool).chain(output).chain(session.plugins.commands().cloned().map(Entry::Plugin)).collect()
}

pub fn lookup(session: &Session, name: &str) -> Option<Entry> {
    find(name)
        .map(Entry::Tool)
        .or_else(|| openecraft_api::output::find(name).map(Entry::Output))
        .or_else(|| session.plugins.command(name).cloned().map(Entry::Plugin))
}

/// Checks the parameters against the tool and runs it. Changes of the project become
/// one undo step. The trace of this module in the log file (`log_file`) has the call with
/// the names of its parameters (not their values: tokens).
pub fn call(session: &mut Session, entry: impl Into<Entry>, values: &Map<String, Value>) -> Result<Value, String> {
    let entry = entry.into();
    let name = entry.name().to_string();
    log::debug!("call {name} ({})", values.keys().map(String::as_str).collect::<Vec<_>>().join(", "));
    let result = run_entry(session, entry, values);
    if result.is_ok() {
        log::debug!("{name} done");
    }
    result
}

fn run_entry(session: &mut Session, entry: Entry, values: &Map<String, Value>) -> Result<Value, String> {
    let values = &openecraft_api::builtin::current_names(entry.name(), values);
    params::check(entry.params(), values)?;
    session.take_warnings();
    let before = match &entry {
        Entry::Tool(t) if t.needs_project => Some((session.state(), session.project()?.clone())),
        _ => None,
    };
    let result = match &entry {
        // What a tool changes is checked with its step ([`Session::edit_typed`]), its right per function here.
        Entry::Tool(t) => openecraft_api::builtin::right(t.name).map_or(Ok(()), |r| session.plugins.may(r)).and_then(|()| (t.run)(session, &Args(values))),
        Entry::Output(t) => session.run_output(t, &Args(values), &mut output::Disk),
        // A transaction of the history: undone together with the fixups after it.
        Entry::Plugin(c) => session.run_command(c, values),
    };
    // A tool that fails leaves the project as it was, also halfway through: the steps it made are undone.
    if let (Err(_), Some((state, prj))) = (&result, before) {
        session.take_back(state, prj);
    }
    session.commit();
    // The check of a project folder reads its history too: lines skipped, library items changed outside it.
    if entry.name() == "check" && result.is_ok() {
        for note in session.history_check() {
            session.warn(note);
        }
    }
    // A change of a project folder that may not be written yet is no silent loss, nor is a change that could not be
    // recorded after a file was written or report pages that could not follow.
    let warnings: Vec<String> = session.take_warnings().into_iter().chain(session.unwritten()).collect();
    match (result, (!warnings.is_empty()).then(|| warnings.join("\n"))) {
        (Ok(Value::Object(mut out)), Some(warning)) => {
            out.insert("warning".into(), warning.into());
            Ok(Value::Object(out))
        }
        // A list or a plain value goes under `result`, so that the warning is not dropped.
        (Ok(value), Some(warning)) => {
            let mut out = Map::new();
            out.insert("result".into(), value);
            out.insert("warning".into(), warning.into());
            Ok(Value::Object(out))
        }
        (result, _) => result,
    }
}

pub use openecraft_assistant::host::tidy;

/// Parameters from the command line: `--json` first, then `--name value` pairs
/// converted to the parameter's type.
pub fn from_cli(entry: impl Into<Entry>, json: Option<&str>, pairs: &[(String, Option<String>)]) -> Result<Map<String, Value>, String> {
    let entry = entry.into();
    let pairs: Vec<(String, Option<String>)> = pairs.iter().map(|(k, v)| (openecraft_api::builtin::renamed_param(entry.name(), k).map_or_else(|| k.clone(), String::from), v.clone())).collect();
    let mut values = params::from_cli(entry.params(), None, &pairs)?;
    if let Some(text) = json {
        // Parameters of --json may use the old names as well; pairs win.
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else { return Err(openecraft_i18n::tr("--json needs a JSON object").to_string()) };
        for (k, v) in openecraft_api::builtin::current_names(entry.name(), &map) {
            values.entry(k).or_insert(v);
        }
    }
    Ok(values)
}

/// Command line help of a tool.
pub fn help(entry: impl Into<Entry>) -> String {
    let entry = entry.into();
    let mut out = format!("openecraft-cli {}{}\n\n{}\n", entry.name(), if entry.needs_project() { " --project <file>" } else { "" }, entry.help_text());
    if !entry.params().is_empty() {
        out.push('\n');
        for p in entry.params() {
            let arg = format!("--{} {}", p.name, p.kind.hint());
            let mark = if p.required { String::new() } else { format!("{} ", tr("(optional)")) };
            out.push_str(&format!("  {arg:<28} {mark}{}\n", params::text(&p.help)));
        }
    }
    out
}

#[cfg(test)]
mod tests;
