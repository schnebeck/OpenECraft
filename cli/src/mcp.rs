//! Model Context Protocol server of the command line: JSON-RPC 2.0, one message per
//! line on stdin / stdout (`openecraft_assistant::mcp`, shared with the editor). Offers
//! the core tools of [`crate::tools`] for schematics and reaches the others through
//! `find_tools`, `describe_tool` and `call_tool` (all of them with
//! `OPENECRAFT_MCP_TOOLS=*`); the session (open project, undo history, parts server)
//! lives as long as the connection. Texts for the agent are English like the rest of
//! the protocol. With `--attach` it passes the messages on to the running editor.

use crate::session::Session;
use crate::tools;
use openecraft_api::Effect;
use openecraft_assistant::host::{Host, Offer, ToolInfo, INSTRUCTIONS};
use openecraft_assistant::mcp;
use serde_json::{Map, Value};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
pub use mcp::PROTOCOL_VERSION;
#[cfg(test)]
pub use openecraft_assistant::host::{CORE, META};

/// Names of the tools to offer, from `OPENECRAFT_MCP_TOOLS` (comma separated; `parts_*`
/// for all tools starting with `parts_`, `core` for [`CORE`], `*` for all), and whether
/// they restrict the agent: naming tools is a boundary the meta tools cannot cross.
/// Without it the core tools are listed (the list of all of them is too long for the
/// context of an agent) and the meta tools reach the rest.
pub fn tools_from_env() -> (Vec<String>, bool) {
    // Unset or empty (the bundle default): core listed, the rest through the meta
    // tools. Set to anything else it restricts, even when it names no tool at all
    // (only commas, or not UTF-8): a boundary the user asked for fails closed.
    let Some(value) = std::env::var_os("OPENECRAFT_MCP_TOOLS") else {
        return (vec!["core".into()], false);
    };
    let Some(value) = value.to_str() else {
        return (Vec::new(), true);
    };
    if value.trim().is_empty() {
        return (vec!["core".into()], false);
    }
    let names: Vec<String> = value.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    (names, true)
}

/// Longest message of one line, as on the HTTP endpoint of the editor.
const MAX_LINE: usize = 16 << 20;

/// The next line of `input`, bounded: `Ok(None)` at the end, `Err` for a line that
/// is too long or not UTF-8, which is skipped so the server keeps serving.
fn next_line(input: &mut impl BufRead) -> Result<Option<Result<String, String>>, String> {
    let mut bytes = Vec::new();
    let mut too_long = false;
    loop {
        let chunk = input.fill_buf().map_err(|e| e.to_string())?;
        if chunk.is_empty() {
            if bytes.is_empty() && !too_long {
                return Ok(None);
            }
            break;
        }
        let end = chunk.iter().position(|b| *b == b'\n').map_or(chunk.len(), |i| i + 1);
        // The bound is the message; its newline is not part of it.
        if bytes.len() + end > MAX_LINE + 1 {
            too_long = true;
        } else if !too_long {
            bytes.extend_from_slice(&chunk[..end]);
        }
        let done = chunk[end - 1] == b'\n';
        input.consume(end);
        if done {
            break;
        }
    }
    if too_long || bytes.strip_suffix(b"\n").unwrap_or(&bytes).len() > MAX_LINE {
        return Ok(Some(Err(format!("message too long: one line may have at most {MAX_LINE} bytes"))));
    }
    Ok(Some(String::from_utf8(bytes).map_err(|_| "message is not UTF-8".to_string())))
}

/// Folder the files of the MCP tools must be in, from `OPENECRAFT_MCP_ROOT` (`*`:
/// anywhere); default the working folder. An agent misled by text it reads cannot
/// read or overwrite files elsewhere (other projects, settings, plugin folders).
pub fn root_from_env() -> Option<PathBuf> {
    match std::env::var("OPENECRAFT_MCP_ROOT").unwrap_or_default().trim() {
        "*" => None,
        "" => std::env::current_dir().ok(),
        dir => Some(PathBuf::from(dir)),
    }
}

/// Parameters of the tools that name files or folders.
const PATH_PARAMS: [&str; 14] = ["path", "output", "folder", "database", "target", "template", "macros", "logo", "base", "ours", "theirs", "board", "workspaces", "master_data"];

/// Parameters of one tool that name a file unless they hold its content (JSON, starting with `{`), where the
/// same name is no file in other tools (the check scheme of `check`, the report scheme of `report`).
const TOOL_PATH_PARAMS: [(&str, &str); 2] = [("check", "scheme"), ("run_script", "script")];

/// Parameters that name a file or folder in one tool only, where the name means something else in others
/// (tool, parameter).
const TOOL_PATHS: [(&str, &str); 2] = [("sync_library", "source"), ("file_schemas", "project")];

/// Parameters of the tools that name several files, separated by `;`.
const PATH_LIST_PARAMS: [&str; 1] = ["files"];

/// Parameters that are ids of the vault, a format, the content of a file or a git revision, not files
/// (tool, parameter).
const NOT_PATHS: [(&str, &str); 6] = [("check_parts", "check"), ("vault_browse", "folder"), ("vault_upload", "folder"), ("convert_project", "format"), ("create_symbol_from_image", "data"), ("resolve_client_clash", "theirs")];

/// A path as people write it: without the `\\?\` prefix of a canonical Windows path.
fn shown(path: &Path) -> String {
    openecraft_core::fsys::display_path(path)
}

/// The values of the file and folder parameters of a call of the tool `tool`, each
/// with its parameter name.
fn path_values<'a>(tool: &str, args: &'a Map<String, Value>) -> Vec<(&'a str, &'a str)> {
    let named = args.iter().filter(|(name, _)| !NOT_PATHS.contains(&(tool, name.as_str())));
    named
        .filter_map(|(name, value)| Some((name.as_str(), value.as_str()?)))
        .flat_map(|(name, value)| {
            let list = PATH_LIST_PARAMS.contains(&name);
            let own = TOOL_PATH_PARAMS.contains(&(tool, name)) && !value.trim_start().starts_with('{');
            let values: Vec<&str> = if list { value.split(';').collect() } else if PATH_PARAMS.contains(&name) || own || TOOL_PATHS.contains(&(tool, name)) { vec![value] } else { Vec::new() };
            values.into_iter().map(move |v| (name, v.trim()))
        })
        // Built-in templates are names, not files.
        .filter(|(name, path)| !path.is_empty() && (*name != "template" || path.contains(['/', '\\']) || [".oec", ".oecp", ".oecz"].iter().any(|e| path.to_lowercase().ends_with(e))))
        .collect()
}

/// Relative file and folder parameters of a call are relative to `root`, not to the
/// folder the client started the server in (Claude Desktop and others choose it).
fn anchor(root: &Path, tool: &str, args: &mut Map<String, Value>) {
    let relative: Vec<(String, String)> = path_values(tool, args).into_iter().filter(|(_, p)| Path::new(p).is_relative()).map(|(n, p)| (n.to_string(), p.to_string())).collect();
    for (name, path) in relative {
        let Some(Value::String(value)) = args.get_mut(&name) else {
            continue;
        };
        let full = root.join(&path).display().to_string();
        *value = if PATH_LIST_PARAMS.contains(&name.as_str()) {
            value.split(';').map(|v| if v.trim() == path { full.clone() } else { v.trim().to_string() }).collect::<Vec<_>>().join("; ")
        } else {
            full
        };
    }
}

/// The absolute path without `.` and `..`, its existing part with symbolic links
/// resolved.
pub(crate) fn resolve(path: &Path) -> PathBuf {
    let full = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    let mut missing = Vec::new();
    let mut existing = out.as_path();
    while !existing.exists() {
        let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
            break;
        };
        missing.push(name.to_owned());
        existing = parent;
    }
    let mut resolved = existing.canonicalize().unwrap_or_else(|_| existing.to_path_buf());
    resolved.extend(missing.iter().rev());
    resolved
}

/// The file and folder parameters of a call of the tool `tool` lie in `root`.
fn confine(root: &Path, tool: &str, args: &Map<String, Value>) -> Result<(), String> {
    let root = resolve(root);
    for (_, path) in path_values(tool, args) {
        if !resolve(Path::new(path)).starts_with(&root) {
            return Err(openecraft_api::coded(openecraft_api::ErrorKind::Refused, format!("{} is outside {}, the folder this MCP server may use (OPENECRAFT_MCP_ROOT)", shown(Path::new(path)), shown(&root))));
        }
    }
    Ok(())
}

/// Relative file and folder parameters of a call of `tool` in `root` ([`anchor`]), files outside it refused
/// ([`confine`]): for a call and the steps of `batch` and `run_script`, which name their files as they would alone. The
/// scheme of `check` that names a check scheme of the open project `prj` is a name, not a file, and stays as it is.
pub(crate) fn confine_call(root: &Path, prj: Option<&openecraft_core::model::Project>, tool: &str, args: &mut Map<String, Value>) -> Result<(), String> {
    let named = project_scheme(prj, tool, args);
    anchor(root, tool, args);
    let confined = confine(root, tool, args);
    args.extend(named);
    confined
}

/// The `scheme` of a call of `check` that names a check scheme of the open project `prj`, taken out of `args`.
fn project_scheme(prj: Option<&openecraft_core::model::Project>, tool: &str, args: &mut Map<String, Value>) -> Option<(String, Value)> {
    let key = args.get("scheme").and_then(Value::as_str).map(str::trim).filter(|_| tool == "check")?;
    prj?.check_settings.find(key)?;
    args.remove_entry("scheme")
}

/// The offer of the session: restricted when `OPENECRAFT_MCP_TOOLS` named tools.
pub(crate) fn offer_of(session: &Session) -> Offer {
    if session.mcp_tools_restricted {
        Offer::new(session.mcp_tools.clone())
    } else {
        Offer::listing(session.mcp_tools.clone())
    }
}

/// One step of `batch` or `run_script` under a restricted offer: the command it
/// names must be offered, and so must the steps of a nested `batch`, so the
/// composite tools are no way around the boundary.
pub(crate) fn check_step(session: &Session, name: &str, args: &Map<String, Value>) -> Result<(), String> {
    if !session.mcp_tools_restricted {
        return Ok(());
    }
    if !offer_of(session).offers(name) {
        return Err(openecraft_api::coded(
            openecraft_api::ErrorKind::Refused,
            format!("{name} is not among the tools this MCP server offers (OPENECRAFT_MCP_TOOLS)"),
        ));
    }
    if matches!(name, "batch" | "run_script") {
        for step in args.get("steps").and_then(Value::as_array).into_iter().flatten() {
            let command = step.get("command").and_then(Value::as_str).unwrap_or_default();
            let step_args = step.get("args").and_then(Value::as_object).cloned().unwrap_or_default();
            check_step(session, command, &step_args)?;
        }
    }
    Ok(())
}

/// The tools of the session for the protocol: relative files are in the root folder,
/// files outside it are refused.
struct Cli<'a>(&'a mut Session);

impl Cli<'_> {
    fn run(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        let tool = tools::lookup(self.0, name).ok_or_else(|| openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {name}")))?;
        let mut args = args.clone();
        if let Some(root) = self.0.mcp_root.clone() {
            let prj = self.0.project().ok();
            confine_call(&root, prj, name, &mut args)?;
            // The commands of a batch name their files as they would alone.
            if name == openecraft_api::output::BATCH.name {
                for step in args.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
                    let command = step.get("command").and_then(Value::as_str).unwrap_or_default().to_string();
                    if let Some(step_args) = step.get_mut("args").and_then(Value::as_object_mut) {
                        confine_call(&root, prj, &command, step_args)?;
                    }
                }
            }
        }
        // The steps of the composite tools stay inside a restricted offer.
        if matches!(name, "batch" | "run_script") {
            check_step(self.0, name, &args)?;
        }
        tools::call(self.0, tool, &args)
    }
}

impl Host for Cli<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        let info = |e: &tools::Entry| ToolInfo { name: e.name().into(), help: e.help().into(), params: e.params().to_vec(), effect: e.effect(), open_world: e.open_world(self.0) };
        tools::entries(self.0).iter().map(info).collect()
    }

    fn effect(&self, name: &str, _: &Map<String, Value>) -> Option<Effect> {
        tools::lookup(self.0, name).map(|e| e.effect())
    }

    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        let result = self.run(name, args);
        if let Err(e) = &result {
            crate::log_file::failed(name, e);
        }
        result
    }

    fn instructions(&self) -> String {
        let mut instructions = INSTRUCTIONS.to_string();
        if let Some(root) = &self.0.mcp_root {
            instructions += &format!(" Files: relative paths are in {}; paths outside this folder are refused.", shown(&resolve(root)));
        }
        instructions
    }

    fn prompts(&self) -> Value {
        openecraft_api::output::prompts_json(&self.0.plugins)
    }

    fn prompt(&self, name: &str, args: &Map<String, Value>) -> Result<String, String> {
        openecraft_api::output::prompt_text(&self.0.plugins, self.0.project()?, name, args)
    }
}

pub fn serve(session: &mut Session, mut input: impl BufRead, mut output: impl Write) -> Result<(), String> {
    session.origin = openecraft_core::engine::Origin::Mcp;
    while let Some(line) = next_line(&mut input)? {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                writeln!(output, "{}", mcp::error(Value::Null, -32700, &format!("parse error: {e}")))
                    .and_then(|_| output.flush())
                    .map_err(|e| e.to_string())?;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(session, &msg),
            Err(e) => Some(mcp::error(Value::Null, -32700, &format!("parse error: {e}"))),
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}").and_then(|_| output.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Answer to one message; `None` for notifications and responses.
pub fn handle(session: &mut Session, msg: &Value) -> Option<Value> {
    let offer = offer_of(session);
    log::trace!("{}", mcp::method(msg).unwrap_or("response"));
    mcp::handle(&mut Cli(session), &offer, msg)
}

/// The address and token of the editor to attach to: the options, otherwise
/// `OPENECRAFT_EDITOR_URL` and `OPENECRAFT_EDITOR_TOKEN`.
pub fn editor_from(url: Option<&str>, token: Option<&str>) -> Result<(String, String), String> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.trim().is_empty());
    let url = url.map(str::to_string).or_else(|| env("OPENECRAFT_EDITOR_URL"));
    let token = token.map(str::to_string).or_else(|| env("OPENECRAFT_EDITOR_TOKEN"));
    match (url, token) {
        (Some(url), Some(token)) => Ok((url.trim().to_string(), token.trim().to_string())),
        _ => Err(openecraft_i18n::tr("mcp --attach needs the address and the token of the editor (AI assistant settings): --attach <url> --token <token> or OPENECRAFT_EDITOR_URL and OPENECRAFT_EDITOR_TOKEN").to_string()),
    }
}

/// A name for the `Mcp-Name` header: as it is when plain ASCII, Base64-wrapped
/// (`=?base64?…?=`) when it is not, as the endpoint reads it.
fn header_name(name: &str) -> String {
    if name.is_ascii() && !name.starts_with("=?base64?") {
        return name.to_string();
    }
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::from("=?base64?");
    for chunk in name.as_bytes().chunks(3) {
        let n = chunk.iter().fold(0u32, |acc, b| (acc << 8) | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..4 {
            out.push(if i <= chunk.len() { DIGITS[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out.push_str("?=");
    out
}

/// Passes the messages of stdin to the MCP server of the running editor and its
/// answers to stdout: for agents that start their servers as programs. The MCP
/// headers of the message (protocol version, method, tool or prompt name) go with
/// it, as the endpoint checks them.
pub fn attach(
    url: &str,
    token: &str,
    mut input: impl BufRead,
    mut output: impl Write,
    send: impl Fn(openecraft_client::ehttp::Request) -> Result<openecraft_client::ehttp::Response, String>,
) -> Result<(), String> {
    // The version negotiated with `initialize`, for the messages after it.
    let mut negotiated: Option<String> = None;
    while let Some(line) = next_line(&mut input)? {
        let line = match line {
            Ok(line) => line,
            Err(e) => {
                writeln!(output, "{}", mcp::error(Value::Null, -32700, &format!("parse error: {e}")))
                    .and_then(|_| output.flush())
                    .map_err(|e| e.to_string())?;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let message = serde_json::from_str::<Value>(&line).ok();
        let id = message.as_ref().and_then(|v| v.get("id")).cloned();
        // Only a stateless request or the negotiated revision names the header:
        // the version an `initialize` asks for is negotiated, not asserted, so a
        // client asking for a revision the editor does not speak still gets the
        // handshake answer instead of a refusal.
        let version = message
            .as_ref()
            .and_then(|v| v.pointer("/params/_meta/io.modelcontextprotocol~1protocolVersion").and_then(Value::as_str).map(str::to_string))
            .or_else(|| negotiated.clone());
        let mut request = openecraft_client::ehttp::Request::post(url, line.into_bytes());
        request.headers.insert("Content-Type", "application/json");
        request.headers.insert("Accept", "application/json, text/event-stream");
        request.headers.insert("Authorization", format!("Bearer {token}"));
        if let Some(version) = &version {
            request.headers.insert("MCP-Protocol-Version", version.clone());
        }
        if let Some(method) = message.as_ref().and_then(mcp::method) {
            request.headers.insert("Mcp-Method", method.to_string());
            if matches!(method, "tools/call" | "prompts/get" | "resources/read") {
                let key = if method == "resources/read" { "/params/uri" } else { "/params/name" };
                if let Some(name) = message.as_ref().and_then(|v| v.pointer(key)).and_then(Value::as_str) {
                    request.headers.insert("Mcp-Name", header_name(name));
                }
            }
        }
        request.timeout = None;
        let reply = match send(request) {
            Ok(r) if r.status == 200 => {
                let text = String::from_utf8_lossy(&r.bytes).trim().to_string();
                if let Some(version) = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|v| v.pointer("/result/protocolVersion").and_then(Value::as_str).map(str::to_string))
                {
                    negotiated = Some(version);
                }
                Some(text)
            }
            Ok(r) if r.status == 202 => None,
            Ok(r) => id.map(|id| {
                let body = String::from_utf8_lossy(&r.bytes).trim().to_string();
                if body.starts_with('{') {
                    body
                } else {
                    mcp::error(id, -32000, &format!("the editor answered {} {}", r.status, r.status_text)).to_string()
                }
            }),
            Err(e) => id.map(|id| mcp::error(id, -32000, &format!("the editor cannot be reached: {e}")).to_string()),
        };
        if let Some(reply) = reply.filter(|r| !r.is_empty()) {
            writeln!(output, "{reply}").and_then(|_| output.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
