//! The MCP server of the running editor for agents on this computer (Claude Code,
//! Claude Desktop, VS Code, Cursor, `openecraft-cli mcp --attach`): the Streamable
//! HTTP transport of MCP with answers as JSON, on 127.0.0.1 only, for requests with
//! the token of the editor. Messages go to the UI thread ([`Endpoint::poll`]), which
//! answers them with the open project; the connection waits meanwhile (the user may
//! have to allow a change). Not in the browser: it has no sockets.

use crate::mcp;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// Path of the endpoint.
pub const PATH: &str = "/mcp";

/// Longest wait for an answer of the editor (the user may have to allow a change).
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(15 * 60);

const MAX_BODY: usize = 16 << 20;
/// Bounds of one request head, so a client cannot make the editor buffer without end.
const MAX_LINE: usize = 8 << 10;
const MAX_HEADERS: usize = 100;
const MAX_HEAD: usize = 64 << 10;

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A message of an agent waiting for its answer.
pub struct Incoming {
    pub message: Value,
    reply: Sender<Option<Value>>,
}

impl Incoming {
    /// Answers the message; `None` for a notification.
    pub fn answer(self, reply: Option<Value>) {
        let _ = self.reply.send(reply);
    }
}

pub struct Endpoint {
    port: u16,
    stop: Arc<AtomicBool>,
    incoming: Receiver<Incoming>,
    /// The thread that listens; it holds the port until it ends.
    listening: Option<std::thread::JoinHandle<()>>,
}

impl Endpoint {
    /// Listens on 127.0.0.1:`port` (0: a free port); `wake` is called for every
    /// message (to repaint the UI).
    pub fn start(port: u16, token: String, wake: Wake) -> Result<Endpoint, String> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (tx, incoming) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let listening = std::thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let (tx, token, wake, stopped) = (tx.clone(), token.clone(), wake.clone(), stopped.clone());
                        std::thread::spawn(move || serve(stream, port, &token, &tx, &wake, &stopped));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
        Ok(Endpoint { port, stop, incoming, listening: Some(listening) })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The address agents connect to.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}{PATH}", self.port)
    }

    /// The messages that arrived.
    pub fn poll(&self) -> Vec<Incoming> {
        self.incoming.try_iter().collect()
    }
}

/// Stops listening and waits until the port is free, so that an endpoint started right
/// after (a new token, the same port) can listen on it. Connections being served end on
/// their own.
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(listening) = self.listening.take() {
            let _ = listening.join();
        }
    }
}

struct Request {
    method: String,
    path: String,
    version: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// A request, a closed connection, or a refusal to answer before closing.
enum Head {
    Request(Request),
    Closed,
    Refuse(&'static str, &'static str),
}

/// One line of at most `MAX_LINE` bytes; `Some(None)`: the connection ended or waited too long
/// (an idle client gets no answer it did not ask for); `None`: past the bound or not UTF-8.
fn read_line(reader: &mut BufReader<TcpStream>) -> Option<Option<String>> {
    let mut bytes = Vec::new();
    let read = reader.by_ref().take((MAX_LINE + 1) as u64).read_until(b'\n', &mut bytes);
    if !matches!(read, Ok(n) if n > 0) {
        return Some(None);
    }
    if bytes.len() > MAX_LINE || !bytes.ends_with(b"\n") {
        return None;
    }
    String::from_utf8(bytes).ok().map(Some)
}

fn read_request(reader: &mut BufReader<TcpStream>) -> Head {
    let line = match read_line(reader) {
        Some(Some(line)) => line,
        Some(None) => return Head::Closed,
        None => return Head::Refuse("400 Bad Request", "request line too long or not UTF-8"),
    };
    let mut words = line.split_whitespace();
    let (Some(method), Some(target), Some(version), None) = (words.next(), words.next(), words.next(), words.next()) else {
        return Head::Refuse("400 Bad Request", "malformed request line");
    };
    if !matches!(version, "HTTP/1.0" | "HTTP/1.1") {
        return Head::Refuse("400 Bad Request", "unsupported HTTP version");
    }
    let (method, target, version) = (method.to_string(), target.to_string(), version.to_string());
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut head = line.len();
    loop {
        let h = match read_line(reader) {
            Some(Some(h)) => h,
            Some(None) => return Head::Closed,
            None => return Head::Refuse("400 Bad Request", "header line too long or not UTF-8"),
        };
        head += h.len();
        if head > MAX_HEAD || headers.len() > MAX_HEADERS {
            return Head::Refuse("431 Request Header Fields Too Large", "too many or too large headers");
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let Some((k, v)) = h.split_once(':') else {
            return Head::Refuse("400 Bad Request", "malformed header");
        };
        if k.trim().is_empty() || k.contains(char::is_whitespace) {
            return Head::Refuse("400 Bad Request", "malformed header");
        }
        headers.push((k.trim().to_string(), v.trim().to_string()));
    }
    // A second value of a header the checks read would be ambiguous: refuse it.
    for name in ["authorization", "host", "origin", "content-type", "accept", "mcp-protocol-version", "mcp-method", "mcp-name"] {
        if headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name)).count() > 1 {
            return Head::Refuse("400 Bad Request", "duplicate header");
        }
    }
    if headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("transfer-encoding")) {
        return Head::Refuse("400 Bad Request", "chunked requests are not accepted; send Content-Length");
    }
    let lengths: Vec<&str> = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, v)| v.as_str())
        .collect();
    if lengths.len() > 1 && lengths.iter().any(|l| *l != lengths[0]) {
        return Head::Refuse("400 Bad Request", "conflicting Content-Length headers");
    }
    let length: usize = match lengths.first() {
        None => 0,
        Some(v) => match v.parse() {
            Ok(length) => length,
            Err(_) => return Head::Refuse("400 Bad Request", "invalid Content-Length"),
        },
    };
    if length > MAX_BODY {
        return Head::Refuse("413 Payload Too Large", "request body too large");
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return Head::Closed;
    }
    let path = target.split('?').next().unwrap_or_default().to_string();
    Head::Request(Request { method, path, version, headers, body })
}

fn respond(stream: &mut TcpStream, status: &str, body: &[u8]) -> std::io::Result<()> {
    respond_with(stream, status, body, &[])
}

fn respond_with(stream: &mut TcpStream, status: &str, body: &[u8], extra: &[(&str, &str)]) -> std::io::Result<()> {
    let kind = if body.is_empty() { "" } else { "Content-Type: application/json\r\n" };
    write!(stream, "HTTP/1.1 {status}\r\n{kind}")?;
    for (name, value) in extra {
        write!(stream, "{name}: {value}\r\n")?;
    }
    write!(stream, "Content-Length: {}\r\n\r\n", body.len())?;
    stream.write_all(body)?;
    stream.flush()
}

/// An HTTP refusal as a JSON-RPC error, with the id of the message when it has one.
fn refuse(stream: &mut TcpStream, status: &str, code: i64, message: &str, id: Value) -> std::io::Result<()> {
    refuse_with(stream, status, code, message, id, &[])
}

fn refuse_with(stream: &mut TcpStream, status: &str, code: i64, message: &str, id: Value, extra: &[(&str, &str)]) -> std::io::Result<()> {
    respond_with(stream, status, mcp::error(id, code, message).to_string().as_bytes(), extra)
}

/// Same length and bytes, compared in constant time.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Only pages of the endpoint itself may send requests from a browser (DNS rebinding).
fn origin_allowed(origin: Option<&str>, port: u16) -> bool {
    origin.is_none_or(|o| {
        o.eq_ignore_ascii_case(&format!("http://127.0.0.1:{port}")) || o.eq_ignore_ascii_case(&format!("http://localhost:{port}"))
    })
}

/// The `Host` of a request must name this computer (DNS rebinding), with the port
/// of the endpoint when it names one.
fn host_allowed(host: Option<&str>, port: u16) -> bool {
    let Some(host) = host else { return false };
    let (name, named_port) = match host.rsplit_once(':') {
        Some((name, p)) if p.bytes().all(|b| b.is_ascii_digit()) && !p.is_empty() => (name, p.parse::<u16>().ok()),
        _ => (host, None),
    };
    (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost") || name == "[::1]") && named_port.is_none_or(|p| p == port)
}

/// A header value that may be Base64-wrapped (`=?base64?…?=`), as MCP names are.
fn header_name(value: &str) -> Option<String> {
    let Some(inner) = value.strip_prefix("=?base64?").and_then(|v| v.strip_suffix("?=")) else {
        return Some(value.to_string());
    };
    // Canonical Base64 only: whole groups of four, padding at the end alone.
    if inner.len() % 4 != 0 {
        return None;
    }
    let padding = inner.bytes().rev().take_while(|b| *b == b'=').count();
    if padding > 2 || inner[..inner.len() - padding].contains('=') {
        return None;
    }
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for b in inner.bytes() {
        let digit = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    String::from_utf8(out).ok()
}

/// Checks the MCP headers of a request against its message: the protocol version,
/// and since `2026-07-28` the method and the tool or prompt name, so a gateway
/// cannot be told one thing and the server another.
fn headers_match(req: &Request, message: &Value) -> Result<(), (i64, String)> {
    let version = req.header("mcp-protocol-version");
    if let Some(version) = version {
        if !mcp::SUPPORTED_VERSIONS.contains(&version) {
            return Err((-32022, format!("unsupported protocol version: {version}")));
        }
    }
    let meta_version = message.pointer("/params/_meta/io.modelcontextprotocol~1protocolVersion").and_then(Value::as_str);
    if let (Some(header), Some(meta)) = (version, meta_version) {
        if header != meta {
            return Err((-32020, format!("MCP-Protocol-Version {header} does not match the protocol version of the message {meta}")));
        }
    }
    let modern = version == Some(mcp::PROTOCOL_VERSION) || meta_version == Some(mcp::PROTOCOL_VERSION);
    let method = mcp::method(message).unwrap_or_default();
    match req.header("mcp-method") {
        Some(named) if named != method => return Err((-32020, format!("Mcp-Method {named} does not match the method of the message {method}"))),
        None if modern => return Err((-32020, "missing Mcp-Method header".into())),
        _ => {}
    }
    if matches!(method, "tools/call" | "prompts/get" | "resources/read") {
        let named = if method == "resources/read" {
            message.pointer("/params/uri").and_then(Value::as_str).unwrap_or_default()
        } else {
            message.pointer("/params/name").and_then(Value::as_str).unwrap_or_default()
        };
        match req.header("mcp-name").and_then(header_name) {
            Some(header) if header != named => {
                return Err((-32020, format!("Mcp-Name {header} does not match the name of the message {named}")));
            }
            None if modern => return Err((-32020, "missing Mcp-Name header".into())),
            _ => {}
        }
    }
    Ok(())
}

fn serve(stream: TcpStream, port: u16, token: &str, tx: &Sender<Incoming>, wake: &Wake, stopped: &AtomicBool) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(300)));
    let Ok(mut out) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    loop {
        let req = match read_request(&mut reader) {
            Head::Request(req) => req,
            Head::Closed => return,
            Head::Refuse(status, message) => {
                let _ = refuse(&mut out, status, -32600, message, Value::Null);
                return;
            }
        };
        if stopped.load(Ordering::Relaxed) {
            return;
        }
        let message = serde_json::from_slice::<Value>(&req.body).ok().filter(Value::is_object);
        let id = message.as_ref().and_then(|m| m.get("id")).cloned().unwrap_or(Value::Null);
        let authorized = req
            .header("authorization")
            .and_then(|a| a.split_once(' '))
            .is_some_and(|(scheme, t)| scheme.eq_ignore_ascii_case("bearer") && same(t.trim(), token));
        let result = if req.path != PATH {
            refuse(&mut out, "404 Not Found", -32601, "not found: the MCP endpoint is /mcp", id)
        } else if !host_allowed(req.header("host"), port) && !(req.version == "HTTP/1.0" && req.header("host").is_none()) {
            refuse(&mut out, "403 Forbidden", -32600, "forbidden: Host must name this computer", id)
        } else if !origin_allowed(req.header("origin"), port) {
            refuse(&mut out, "403 Forbidden", -32600, "forbidden: Origin must be the editor itself", id)
        } else if !authorized {
            refuse_with(
                &mut out,
                "401 Unauthorized",
                -32600,
                "the token of the editor is missing or wrong",
                id,
                &[("WWW-Authenticate", "Bearer realm=\"openecraft\"")],
            )
        } else if req.method != "POST" {
            // No stream of messages from the server: it sends none.
            refuse_with(&mut out, "405 Method Not Allowed", -32601, "method not allowed: POST one JSON-RPC message", id, &[("Allow", "POST")])
        } else if req
            .header("content-type")
            .is_some_and(|c| !c.split(';').next().is_some_and(|t| t.trim().eq_ignore_ascii_case("application/json")))
        {
            refuse(&mut out, "415 Unsupported Media Type", -32600, "Content-Type must be application/json", id)
        } else if req.header("accept").is_some_and(|a| { let a = a.to_ascii_lowercase(); !a.contains("application/json") && !a.contains("*/*") }) {
            refuse(&mut out, "406 Not Acceptable", -32600, "Accept must allow application/json", id)
        } else {
            match message {
                Some(message) => match headers_match(&req, &message) {
                    Err((-32022, why)) => {
                        let asked = req.header("mcp-protocol-version").unwrap_or_default();
                        let body = mcp::error_with(id, -32022, &why, serde_json::json!({ "supported": mcp::SUPPORTED_VERSIONS, "requested": asked }));
                        respond(&mut out, "400 Bad Request", body.to_string().as_bytes())
                    }
                    Err((code, why)) => refuse(&mut out, "400 Bad Request", code, &why, id),
                    // The stateless revision answers an unknown method with 404.
                    Ok(()) if message.get("id").is_some()
                        && (req.header("mcp-protocol-version") == Some(mcp::PROTOCOL_VERSION)
                        || message.pointer("/params/_meta/io.modelcontextprotocol~1protocolVersion").and_then(Value::as_str) == Some(mcp::PROTOCOL_VERSION))
                        && !matches!(mcp::method(&message), Some("server/discover" | "tools/list" | "tools/call" | "prompts/list" | "prompts/get")) =>
                    {
                        refuse(&mut out, "404 Not Found", -32601, &format!("method not found: {}", mcp::method(&message).unwrap_or_default()), id)
                    }
                    Ok(()) => {
                        let (reply, answer) = channel();
                        if tx.send(Incoming { message, reply }).is_err() {
                            return;
                        }
                        wake();
                        match answer.recv_timeout(ANSWER_TIMEOUT) {
                            Ok(Some(v)) => respond(&mut out, "200 OK", v.to_string().as_bytes()),
                            Ok(None) => respond(&mut out, "202 Accepted", b""),
                            Err(_) => refuse(&mut out, "503 Service Unavailable", -32603, "the editor did not answer in time", id),
                        }
                    }
                },
                None => refuse(&mut out, "400 Bad Request", -32700, "parse error: one JSON-RPC message object per request", Value::Null),
            }
        };
        let close = req.header("connection").is_some_and(|c| c.eq_ignore_ascii_case("close"));
        if result.is_err() || close {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
