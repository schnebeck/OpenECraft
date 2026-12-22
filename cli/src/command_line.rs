//! One call of the command line: options, help, version and one command. Every
//! change is written back to `--project` at once; the MCP server (`mcp`) keeps the
//! project in memory instead.

use crate::session::{Session, Upgrade};
use crate::{args, mcp, parts_server, tools, vault};
use openecraft_i18n::{tr, tr_fmt, Lang};
use serde_json::json;

/// Tools that only make sense in an MCP session, which keeps the project in memory.
const SESSION_ONLY: [&str; 2] = ["undo", "redo"];

/// Runs the command line `argv` (without the program name); returns what it prints. A
/// failure is written to the log file (`log_file`) with its kind.
pub fn run(argv: &[String]) -> Result<String, String> {
    openecraft_core::error_kind::clear();
    let mut name = None;
    let result = run_named(argv, &mut name);
    if let Err(e) = &result {
        crate::log_file::failed(name.as_deref().unwrap_or("openecraft-cli"), e);
    }
    result
}

/// [`run`]; `name` is the command, once it is known.
fn run_named(argv: &[String], name: &mut Option<String>) -> Result<String, String> {
    let mut inv = args::parse(argv)?;
    let lang = inv.options.lang.clone();
    let lang = lang.as_deref();
    if let Some(code) = lang {
        let lang = Lang::from_code(code).ok_or_else(|| tr_fmt!("Unknown language: {}", code))?;
        openecraft_i18n::set_lang(lang);
    }
    if inv.options.version && inv.command.is_none() {
        return Ok(version());
    }
    let command = inv.command.clone().unwrap_or_else(|| "help".to_string());
    *name = Some(command.clone());
    let command = command.as_str();
    if lang.is_none() && command != "mcp" {
        openecraft_i18n::init(None);
    }
    let mut session = Session::new(parts_server::Server::from_options(&inv.options));
    session.vault = vault::Vault::from_env();
    session.plugins.load_env();
    session.templates = inv.options.templates.as_ref().map(std::path::PathBuf::from).or_else(openecraft_client::places::templates_dir);
    if let Some(dir) = &inv.options.plugins {
        session.plugins.load_dir(std::path::Path::new(dir));
    }
    for e in &session.plugins.errors {
        eprintln!("{e}");
    }
    // Read the words again knowing the command's parameters: `--token` or `--version`
    // after the name of a command that has a parameter of that name belongs to the
    // command (`parts_connect --token`, `vault_download --version 7`), so this comes
    // before `--version` is answered.
    let tool = match command {
        "help" | "mcp" | "version" => None,
        name => tools::lookup(&session, name),
    };
    if let Some(tool) = &tool {
        let names: Vec<String> = tool.params().iter().map(|p| p.name.to_string()).collect();
        inv = args::parse_for(argv, &names.iter().map(String::as_str).collect::<Vec<_>>())?;
        session.server = parts_server::Server::from_options(&inv.options);
    }
    if inv.options.version {
        return Ok(version());
    }
    session.set_author(inv.options.author.clone());
    if let Some(role) = &inv.options.role {
        let role = openecraft_core::collab::ProjectRole::ALL.into_iter().find(|r| r.name().eq_ignore_ascii_case(role.trim())).ok_or_else(|| tr_fmt!("Unknown role: {}", role))?;
        session.set_role(role);
    }
    session.project_server = crate::project_server::ProjectServer::from_settings(&inv.options, |k| std::env::var(k).ok());
    match command {
        "help" => match inv.words.first().map(String::as_str) {
            None | Some("help") => Ok(usage(&session)),
            Some("mcp") => Ok(tr("openecraft-cli mcp\n\nRuns a Model Context Protocol server on stdin / stdout: the tools of this list for AI agents, with the project kept in memory (save_project writes it, undo / redo revert single tool calls). It offers the tools for schematics and reaches the others through find_tools, describe_tool and call_tool; OPENECRAFT_MCP_TOOLS chooses the tools offered (* for all), OPENECRAFT_MCP_ROOT the folder of the files.\n").to_string() + "\n" + tr("openecraft-cli mcp --attach <url> --token <token>\n\nPasses the messages on to the MCP server of the running editor (address and token in its AI assistant settings, also OPENECRAFT_EDITOR_URL and OPENECRAFT_EDITOR_TOKEN): the agent works on the project open in the editor.\n") + "\n" + tr("openecraft-cli mcp --allow-plc <names>\n\nLets the agent simulate with these PLCs outside the simulation (comma separated names of list_plc_backends, * for all): they reach machines on the network.\n")),
            Some("version") => Ok(tr("openecraft-cli version\n\nShows the version of the command line (also --version or -V)\n").to_string()),
            Some(name) => Ok(tools::help(tools::lookup(&session, name).ok_or_else(|| unknown(name))?)),
        },
        "mcp" => {
            if let Some((_, url)) = inv.params.iter().find(|(k, _)| k == "attach") {
                let (url, token) = mcp::editor_from(url.as_deref(), inv.options.token.as_deref())?;
                mcp::attach(&url, &token, std::io::stdin().lock(), std::io::stdout().lock(), |r| openecraft_client::ehttp::fetch_blocking(&r))?;
                return Ok(String::new());
            }
            // A PLC outside the simulation reaches machines on the network: only the ones named.
            if let Some((_, Some(names))) = inv.params.iter().find(|(k, _)| k == "allow_plc") {
                session.plugins.allow_plc_links(&names.split(',').map(str::trim).collect::<Vec<_>>());
            }
            (session.mcp_tools, session.mcp_tools_restricted) = mcp::tools_from_env();
            session.mcp_root = mcp::root_from_env();
            mcp::serve(&mut session, std::io::stdin().lock(), std::io::stdout().lock())?;
            Ok(String::new())
        }
        "version" => Ok(version()),
        name => {
            let tool = tool.ok_or_else(|| unknown(name))?;
            if let Some(word) = inv.words.first() {
                return Err(tr_fmt!("Unexpected argument: {}", word));
            }
            if inv.options.help {
                return Ok(tools::help(tool));
            }
            if SESSION_ONLY.contains(&name) {
                return Err(tr("undo and redo work in an MCP session only: the command line opens the project anew for every command").to_string());
            }
            // One command waits for a PLC outside the simulation without holding up anything else.
            session.plugins.allow_plc_links(&["*"]);
            let json = read_json_argument(inv.options.json.as_deref())?;
            let params = tools::from_cli(tool.clone(), json.as_deref(), &inv.params)?;
            if tool.needs_project() {
                let path = inv.options.project.as_deref().ok_or_else(|| tr("This command needs a project: --project <file>").to_string())?;
                if inv.options.project_server.is_some() {
                    session.open_shared(path)?;
                } else {
                    session.open_as(path, if inv.options.upgrade { Upgrade::Agreed } else { Upgrade::Convert })?;
                }
            }
            // A folder changed since this app wrote it (a merge, a pull): the files and
            // the data check as read, before the command writes the folder.
            let mut changed = json!({});
            tools::project::add_changed(&session, &mut changed)?;
            let mut result = tools::call(&mut session, tool, &params)?;
            if name == "export" {
                result = file_content(result);
            }
            // An unattended run that a project failed in ends with a non-zero exit status: 1, whatever the errors of
            // its projects (their codes are in the answer, which goes along on stderr).
            if name == "run_script" && result["failed"].as_u64().is_some_and(|n| n > 0) {
                openecraft_core::error_kind::clear();
                let summary = tr_fmt!("{} of {} projects failed", result["failed"], result["projects"]);
                return Err(format!("{summary}\n{}", serde_json::to_string_pretty(&result).unwrap_or_default()));
            }
            // A folder copied by hand, unless the command gave it an ID or kept it.
            tools::project::add_copy(&session, &mut changed);
            session.write_back()?;
            add_found_changes(&mut result, changed);
            tools::tidy(&mut result);
            Ok(match result {
                serde_json::Value::String(text) => format!("{text}\n"),
                value => format!("{}\n", serde_json::to_string_pretty(&value).unwrap_or_default()),
            })
        }
    }
}

fn version() -> String {
    format!("openecraft-cli {}\n", env!("CARGO_PKG_VERSION"))
}

fn read_json_argument(value: Option<&str>) -> Result<Option<String>, String> {
    value.map(|value| match value.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e))),
        None => Ok(value.to_owned()),
    }).transpose()
}

fn unknown(name: &str) -> String {
    openecraft_api::coded(openecraft_api::ErrorKind::NotFound, tr_fmt!("Unknown command: {}. Run openecraft-cli help for a list.", name))
}

fn usage(session: &Session) -> String {
    let mut out = tr(
        "Usage: openecraft-cli [--project <file>] [--server <url>] [--token <token>] [--lang <code>] [--plugins <folder>] <command> [--<parameter> <value>]…\n\nopenecraft-cli mcp        runs a Model Context Protocol server on stdin / stdout\nopenecraft-cli <command> --help   shows the parameters of a command\n\nCommands:\n",
    )
    .to_string();
    let entries = tools::entries(session);
    // The descriptions start in one column, after the longest name.
    let width = entries.iter().map(|t| t.name().chars().count()).max().unwrap_or(0) + 2;
    for tool in entries {
        let mark = if SESSION_ONLY.contains(&tool.name()) { format!(" {}", tr("(MCP server only)")) } else { String::new() };
        out.push_str(&format!("  {:<width$}{}{mark}\n", tool.name(), tool.help_text()));
    }
    out.push_str(&format!("\n{}\n", tr("With --project, --upgrade agrees to write a project of an older file format in the newer one it needs; the original is kept beside it")));
    out
}

/// Adds the changed files and the data check found when the project was opened
/// (`changed`) to the answer of a one-shot command; an answer that holds them already
/// (`save_project` after it read changes in) keeps its own, the newer ones. An answer that
/// is no object gets them on stderr.
fn add_found_changes(result: &mut serde_json::Value, changed: serde_json::Value) {
    let serde_json::Value::Object(found) = changed else { return };
    if found.is_empty() {
        return;
    }
    match result {
        // The files and their check go together: the command's own pair stays whole.
        serde_json::Value::Object(out) if out.contains_key("changed_files") => {}
        serde_json::Value::Object(out) => out.extend(found),
        _ => eprintln!("{}", serde_json::Value::Object(found)),
    }
}

/// The answer of `export` without a path that lists changed names (`{content, changed}`)
/// as the file alone, so that the output can still be redirected into one; the names go
/// to stderr. Any other answer stays as it is.
fn file_content(result: serde_json::Value) -> serde_json::Value {
    let content = result.get("content").and_then(serde_json::Value::as_str).map(str::to_string);
    match content {
        Some(content) => {
            eprint!("{}", changed_names(&result["changed"]));
            serde_json::Value::String(content)
        }
        None => result,
    }
}

/// The lines that tell the names an export changed (`changed` of its answer).
fn changed_names(changed: &serde_json::Value) -> String {
    let list = changed.as_array().map_or(&[][..], Vec::as_slice);
    let mut out = format!("{}\n", tr_fmt!("Names changed because the target does not accept them: {}", list.len()));
    for c in list {
        out.push_str(&format!("{} -> {}\n", c["from"].as_str().unwrap_or_default(), c["to"].as_str().unwrap_or_default()));
    }
    out
}

#[cfg(test)]
mod tests;
