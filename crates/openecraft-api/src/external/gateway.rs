//! PLC gateways of external plugins: a program the host starts once per simulation run
//! and talks to in JSON lines over its stdin and stdout (`docs/plugins.md`, "PLC
//! gateways"). Every call may wait for the program, so the editor makes them on a thread
//! beside its window ([`openecraft_core::simulation::plc::PlcLink`]).

use super::{alternative, command};
use crate::params::{Args, Param};
use crate::{PlcBackend, PlcKind, Text};
use openecraft_core::simulation::plc::{Mode, PlcError, PlcLink, PlcSetup, Point, ScanRequest};
use openecraft_core::simulation::st::{Type, Value};
use openecraft_i18n::{tr, tr_fmt};
use serde::Deserialize;
use serde_json::{json, Map, Value as Json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest a gateway may take to start and reach its PLC (`hello` to `ready`).
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// Longest it may take for one cycle (`scan` to `outputs`).
pub const SCAN_TIMEOUT: Duration = Duration::from_secs(2);

/// The environment variable the host sets for a gateway program: the name of the
/// gateway, so that a program can serve the requests of the plugin and be its gateway.
pub const ENV: &str = "OPENECRAFT_PLC_GATEWAY";

/// The protocol of the gateways.
pub const PROTOCOL: u32 = 1;

/// How much of what the program writes to stderr is kept for the message that stops the run.
const STDERR_KEPT: usize = 4000;

/// A gateway as `describe` declares it.
#[derive(Deserialize)]
pub(super) struct GatewayDesc {
    name: String,
    #[serde(default)]
    title: String,
    run: Vec<String>,
    #[serde(default)]
    params: Vec<Param>,
}

/// The longest waits of a gateway.
#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    pub hello: Duration,
    pub scan: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts { hello: HELLO_TIMEOUT, scan: SCAN_TIMEOUT }
    }
}

/// The PLC backend of a gateway of the plugin in `dir`.
pub(super) fn backend(dir: &Path, d: GatewayDesc) -> PlcBackend {
    let starts = Some(format!("{} ({})", d.run.join(" "), dir.display()));
    let (dir, run, name) = (dir.to_path_buf(), d.run, d.name.clone());
    let open = move |setup: &PlcSetup, args: &Args| -> Result<Box<dyn PlcLink>, PlcError> {
        Ok(Box::new(Gateway::open(&dir, &run, &name, setup, args.0, Timeouts::default())?))
    };
    let title = if d.title.is_empty() { d.name.clone() } else { d.title };
    PlcBackend { name: d.name, title: Text::Owned(title), params: d.params, kind: PlcKind::Link(Arc::new(open)), starts }
}

/// A running gateway program; dropping it stops the program.
pub struct Gateway {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stderr: Arc<Mutex<String>>,
    points: Vec<Point>,
    modes: Vec<Mode>,
    missing: Vec<String>,
    /// The outputs as the gateway set them last: an output it leaves out keeps its value.
    outputs: Vec<Value>,
    timeouts: Timeouts,
}

/// What the gateway answers.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    Ready {
        #[serde(default)]
        modes: Vec<String>,
        #[serde(default)]
        missing: Vec<String>,
    },
    Outputs(Map<String, Json>),
    Error(String),
}

impl Gateway {
    /// Starts the program `run` in `dir` and says hello: the points, the cycle and how it is to keep time.
    pub fn open(dir: &Path, run: &[String], name: &str, setup: &PlcSetup, args: &Map<String, Json>, timeouts: Timeouts) -> Result<Gateway, PlcError> {
        let first = run.first().ok_or_else(|| PlcError::new(tr("The program of the PLC gateway is missing")))?;
        let program = if first.contains(['/', '\\']) && dir.join(first).exists() { dir.join(first) } else { PathBuf::from(first) };
        let spawn = |program: &Path| {
            let mut c = command(dir, program, &run[1..]);
            c.env(ENV, name);
            c.spawn()
        };
        let started = match spawn(&program) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => match alternative(&program) {
                Some(other) => spawn(&other),
                None => Err(e),
            },
            other => other,
        };
        let mut child = started.map_err(|e| PlcError::new(tr_fmt!("Cannot start {}: {}", program.display(), openecraft_i18n::io_error(&e))))?;
        let (send, lines) = mpsc::channel();
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                // Lines that are no JSON object (a banner of a library) are left out.
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if line.trim_start().starts_with('{') && send.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(mut err) = child.stderr.take() {
            let kept = stderr.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 1024];
                while let Ok(n @ 1..) = err.read(&mut buf) {
                    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
                    kept.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if kept.len() > STDERR_KEPT {
                        let cut = kept.len() - STDERR_KEPT;
                        let cut = (cut..kept.len()).find(|&i| kept.is_char_boundary(i)).unwrap_or(kept.len());
                        kept.drain(..cut);
                    }
                }
            });
        }
        let stdin = child.stdin.take();
        let outputs = setup.points.iter().map(|p| Value::zero(p.ty)).collect();
        let mut g = Gateway { child, stdin, lines, stderr, points: setup.points.clone(), modes: Vec::new(), missing: Vec::new(), outputs, timeouts };
        let points: Vec<Json> = setup.points.iter().map(|p| json!({ "name": p.name, "address": p.address, "type": p.ty.name(), "input": p.input })).collect();
        let hello = json!({ "hello": { "api": PROTOCOL, "cycle": setup.cycle, "mode": setup.mode.name(), "args": args, "points": points, "program": setup.program } });
        match g.ask(&hello, timeouts.hello)? {
            Answer::Ready { modes, missing } => {
                g.modes = modes.iter().filter_map(|m| Mode::parse(m)).collect();
                g.missing = missing;
                Ok(g)
            }
            _ => Err(g.broken(tr("The PLC gateway did not answer the hello"))),
        }
    }

    /// Sends a line and waits for the answer.
    fn ask(&mut self, message: &Json, timeout: Duration) -> Result<Answer, PlcError> {
        let sent = self.stdin.as_mut().is_some_and(|s| writeln!(s, "{message}").and_then(|_| s.flush()).is_ok());
        if !sent {
            return Err(self.ended());
        }
        let line = match self.lines.recv_timeout(timeout) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => return Err(self.broken(tr_fmt!("The PLC gateway did not answer within {} s", format!("{:.1}", timeout.as_secs_f64())))),
            Err(RecvTimeoutError::Disconnected) => return Err(self.ended()),
        };
        match serde_json::from_str(&line) {
            Ok(Answer::Error(message)) => Err(PlcError::new(message)),
            Ok(answer) => Ok(answer),
            Err(e) => Err(self.broken(tr_fmt!("Invalid answer of the PLC gateway: {}", e))),
        }
    }

    /// The gateway ended: what it wrote to stderr says why.
    fn ended(&mut self) -> PlcError {
        // The program has a moment to finish writing it.
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(20));
        self.broken(tr("The PLC gateway ended"))
    }

    /// An error with what the program wrote to stderr.
    fn broken(&self, message: impl Into<String>) -> PlcError {
        let message = message.into();
        let err = self.stderr.lock().map(|s| s.trim().to_string()).unwrap_or_default();
        PlcError::new(if err.is_empty() { message } else { format!("{message}: {err}") })
    }

    /// A value as the protocol sends it.
    fn json(value: Value) -> Json {
        match value {
            Value::Bool(b) => b.into(),
            Value::Int(i) => i.into(),
            Value::Real(r) | Value::Time(r) => r.into(),
        }
    }

    /// A value the gateway sent, for a point of type `ty`.
    fn value(ty: Type, v: &Json) -> Option<Value> {
        let number = v.as_f64().or_else(|| v.as_bool().map(|b| if b { 1.0 } else { 0.0 }))?;
        Some(match ty {
            Type::Bool => Value::Bool(v.as_bool().unwrap_or(number != 0.0)),
            Type::Int => Value::Int(number.round() as i64),
            Type::Real => Value::Real(number),
            Type::Time => Value::Time(number),
        })
    }
}

impl PlcLink for Gateway {
    fn modes(&self) -> Vec<Mode> {
        self.modes.clone()
    }

    fn missing(&self) -> Vec<String> {
        self.missing.clone()
    }

    fn scan(&mut self, request: &ScanRequest) -> Result<Vec<Value>, PlcError> {
        let inputs: Map<String, Json> = self.points.iter().zip(&request.inputs).filter(|(p, _)| p.input).map(|(p, v)| (p.name.clone(), Gateway::json(*v))).collect();
        match self.ask(&json!({ "scan": { "time": request.time, "inputs": inputs } }), self.timeouts.scan)? {
            Answer::Outputs(values) => {
                for (i, p) in self.points.iter().enumerate().filter(|(_, p)| !p.input) {
                    if let Some(v) = values.get(&p.name).and_then(|v| Gateway::value(p.ty, v)) {
                        self.outputs[i] = v;
                    }
                }
                Ok(self.outputs.clone())
            }
            _ => Err(self.broken(tr("The PLC gateway did not answer the cycle"))),
        }
    }
}

impl Drop for Gateway {
    fn drop(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "{}", json!({ "stop": {} })).and_then(|_| stdin.flush());
        }
        // A moment to end by itself (to let go of the PLC), then it is stopped.
        let until = Instant::now() + Duration::from_millis(300);
        while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests;
