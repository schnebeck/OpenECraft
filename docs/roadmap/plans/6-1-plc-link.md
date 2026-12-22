# Plan 6.1: The simulation against an external PLC (TwinCAT 3 over ADS)

Part of roadmap item [6.1](../phase-6-beyond.md#6-1), issue #847. Cited code is `master` at `f550550bc`.

State: built (2026-12-22), steps 1 to 7 in one pull request; the TwinCAT gateway of steps 6 and 7 is still to be run
against TwinCAT by hand. The answers to the open questions of #847 are
decisions [D-PLC1 to D-PLC5](../decisions.md#d-plc).

## Goal and done-when

The circuit simulation runs against the real PLC program instead of its own Structured Text interpreter: the circuit
stays the plant model, and each PLC cycle hands the inputs to an external PLC and takes its outputs back. The watch
table, forcing, the timing diagram and the scenarios work as before, and a scenario of the project replays against
the real program, so that it becomes a regression test of the PLC code and the schematic together. The first PLC is
Beckhoff TwinCAT 3 (Usermode Runtime) over ADS; OPC UA, PLCSIM Advanced, Modbus TCP or FMI follow as adapters of the
same kind, without a change of the editor.

Done when:

- example 4 "Conveyor with PLC" runs in the editor against a gateway (the mock gateway in CI, TwinCAT by hand), its
  scenario "Part ejected" passes in lockstep, and `simulate --scenario "Part ejected" --plc <gateway>` does the same on
  the command line;
- a gateway that answers slowly or not at all never holds up the window (the test of
  [Not blocking the editor](#not-blocking-the-editor));
- the project check gives the same result with and without a gateway installed.

## Current state (`master`)

- `simulation::plc::Controller` (`crates/openecraft-core/src/simulation/plc.rs`) is one concrete type doing two jobs:
  the process image of the PLC (values of the points, forcing, cycle time, next scan, scan count, watch rows) and the
  Structured Text program (`st::Program`, `st::Memory`, `st::Error { line, message }`).
- `Run` (`simulation/run.rs`) owns the controller and scans it inside `advance_observed`, between the events of the
  circuit: the PLC reads what the relays just did, its outputs are sources of the circuit (`Run::source`), and an
  output that changed settles the circuit again. `Run` is `Send` (no `Rc`, no `RefCell`; device models are
  `Send + Sync`) but not `Clone`.
- `Run::new` is called by `scenario::play_with`, by `reports::scenario_issues` (the project check `simulation_scenarios`),
  by the reports of `simulation/reports.rs` and by `Simulator::start` / `Simulator::play` of `openecraft-session`.
- The editor drives the simulation per frame: `Simulator::tick(seconds)` advances by the frame time times the speed
  (`SPEEDS`: 1, 0.5, 0.1, 0.01; never faster than real time). `Simulator::play` plays a whole scenario at once and
  shows the run paused. `openecraft/src/app/simulation_ui.rs` reads the run in six places (`sim.run()`).
- `Registry` (`crates/openecraft-core/src/ext.rs`) already has one simulation extension, `device_models`.
- External plugins (`crates/openecraft-api/src/external.rs`) start one process per request (timeout 300 s). The
  assistant's agent programs (`crates/openecraft-assistant/src/program.rs`) already keep a child process running and read
  its JSON lines on a thread of their own.
- The editor's jobs (`crates/openecraft-canvas/src/jobs.rs`, roadmap 2.5) run work on another thread, repaint the window
  when it reports, can be cancelled and report progress; `Runner::inline()` runs them at once (command line, tests).
- The `plc_twincat` export (`openecraft_design::plc::twincat_gvl_in`) writes a TcGVL `GVL_IO` (or the station's name)
  with `{attribute 'qualified_only'}`; the simulation names its points with the same IEC identifier rules
  (`plc::tags_in`), so a point maps to `<GVL>.<tag>`. #847 reports example 4 imported into TwinCAT 3.1.4024.68 and
  replayed over ADS by these names (16 of 16 checks).

## Decisions

Recorded in [decisions.md](../decisions.md#d-plc).

| # | Question of #847 | Decision |
| --- | --- | --- |
| [D-PLC1](../decisions.md#d-plc1) | Built-in backend in the session layer, or a new long-lived plugin kind? | A new `Registry` extension point, `plc_backends`. The Structured Text interpreter is its built-in entry; external plugins declare **PLC gateways**: programs the editor starts once per simulation run and talks to in JSON lines over stdin / stdout. Tier 1 of [ADR 0018](../../adr/0018-extensions-and-code-mode.md) (process plugins): the WASM plugins of 2.13 have no network. Vendor adapters live outside the editor's build. |
| [D-PLC2](../decisions.md#d-plc2) | Where do the connection settings live? | On the machine: the chosen gateway and its arguments (AmsNetId, endpoint, GVL name) are stored by the editor (like the dock and the ribbon) and given on the command line. The project stores nothing new in this plan. |
| [D-PLC3](../decisions.md#d-plc3) | An `ads` crate in the desktop build? | Not needed: ADS is in the TwinCAT adapter. |
| [D-PLC4](../decisions.md#d-plc4) | Lockstep scenarios in the project check? | No: the check keeps the built-in program, so it gives the same result on every machine and in CI. Playing the scenarios against a gateway is `simulate --plc` (command line, MCP) and *Play scenario* in the editor. |

## Design

### Core: the program behind the controller, a scan in two halves

`Controller` keeps the process image and the forcing; the program becomes one of two kinds:

```rust
/// A program the simulation runs itself, at once (the Structured Text interpreter).
pub trait PlcProgram: Send {
    /// One cycle: the inputs after forcing, indexed like `Circuit::points`; the outputs.
    fn scan(&mut self, inputs: &[Value], now: f64) -> Result<Vec<Value>, PlcError>;
    /// Its own variables after the points, for the watch table.
    fn variables(&self, points: usize) -> Vec<Watch> { Vec::new() }
    fn find(&self, name: &str) -> Option<usize> { None }
    fn set(&mut self, slot: usize, value: Value) {}
}

/// Why the PLC stopped: a line of the program, or a message of the gateway.
pub struct PlcError { pub line: Option<usize>, pub message: String }
```

`StProgram` wraps `st::Program` and `st::Memory`. An external PLC is not a `PlcProgram`: `Run` hands its scans out and
takes the outputs back, and never waits for them:

```rust
pub struct ScanRequest { pub time: f64, pub inputs: Vec<Value> }
pub enum Advance { Done, Scan(ScanRequest) }

impl Run {
    pub fn with_program(circuit: Circuit, program: Box<dyn PlcProgram>) -> Run;
    /// The PLC is outside: `advance_until_scan` stops at each of its cycles.
    pub fn linked(circuit: Circuit) -> Run;
    /// Runs until `end`, or until a scan of a linked PLC.
    pub fn advance_until_scan(&mut self, end: f64, seen: &mut dyn FnMut(&Run)) -> Advance;
    /// The outputs of that scan, or why the PLC stopped; the circuit settles.
    pub fn complete_scan(&mut self, outputs: Result<Vec<Value>, PlcError>, seen: &mut dyn FnMut(&Run));
}
```

`Run::new` keeps building the Structured Text program and `advance` / `advance_observed` keep their signatures, so no
caller changes. The simulated time moves past a scan of a linked PLC only once its outputs are in: a slow PLC slows the
simulation down but does not change its result. `scenario::play_with` gets a sibling `play_on(run, steps, scan, seen)`
that takes a `Run` and answers the scans of a linked one through `scan`. Core gets no networking, no threads and no
waiting; `PlcError` replaces `st::Error` where the PLC's state is read (`reports::scenario_issues`, the command
`get_plc_program`; the catalog text "PLC program, line {}: {}" stays for errors with a line).

### Registry: `plc_backends`

```rust
pub struct PlcBackend { pub name: String, pub title: Text, pub params: Vec<Param>, pub kind: PlcKind }

pub enum PlcKind {
    /// Runs in the simulation: built from the points, the program text and the cycle.
    Program(Arc<dyn Fn(&PlcSetup, &Args) -> Result<Box<dyn PlcProgram>, String> + Send + Sync>),
    /// Outside: opened on a background thread, scanned there.
    Link(Arc<dyn Fn(&PlcSetup, &Args) -> Result<Box<dyn PlcLink>, String> + Send + Sync>),
}

/// A PLC outside the simulation. Its calls may wait (for the network, for a process); it is only
/// ever called on a background thread or on the command line.
pub trait PlcLink: Send {
    fn modes(&self) -> &[Mode];            // Free, Lockstep
    fn missing(&self) -> &[String];        // names of points the PLC does not know
    fn scan(&mut self, request: &ScanRequest) -> Result<Vec<Value>, PlcError>;
}
```

`PlcSetup` carries the points (name, address, type, input), the cycle time and the mode asked for. The plugin
`simulation` registers `structured_text` (a `Program`); `Plugins::plc_backends()` lists all of them, and the front ends
offer what it lists without naming the built-in one. Parameters use `openecraft_api::params`; names are snake_case.

### PLC gateways: external plugins with a link

An external plugin declares gateways in its `describe` answer:

```json
{ "plc_gateways": [ { "name": "twincat_ads", "title": "TwinCAT 3 (ADS)", "run": ["python", "gateway.py"],
                      "params": [ { "name": "ams_net_id", "kind": "str" }, { "name": "gvl", "kind": "str" } ] } ] }
```

The host makes each one a `PlcBackend` with `PlcKind::Link`. Its link (`crates/openecraft-api/src/external/gateway.rs`)
starts the program in the plugin's folder, owns its stdin, reads stdout on a thread of its own and keeps the end of
stderr for the error that stops the run, waits for each answer with a timeout (`HELLO_TIMEOUT` 10 s for connecting, `SCAN_TIMEOUT` 2 s per cycle), and
kills the process when it is dropped. Not available in the browser (no processes), like the other external plugins.
The key is new and optional, so `API_VERSION` stays.

Protocol, one JSON object per line (documented in `docs/plugins.md`, "PLC gateways"):

```jsonc
// editor -> gateway, once
{"hello": {"api": 1, "cycle": 0.01, "mode": "lockstep", "args": {"ams_net_id": "…", "gvl": "GVL_IO"},
           "points": [{"name": "Start", "address": "%I0.0", "type": "BOOL", "input": true},
                      {"name": "Valve", "address": "%Q0.0", "type": "BOOL", "input": false}]}}
// gateway -> editor
{"ready": {"modes": ["free", "lockstep"], "missing": []}}
// each PLC cycle
{"scan": {"time": 1.23, "inputs": {"Start": true}}}
{"outputs": {"Valve": true}}
// end
{"stop": {}}
// any time, from the gateway: stops the run with the message
{"error": "…"}
```

- Values: `BOOL` as `true` / `false`, `INT` as the raw number (analog 0 to 27648), `REAL` as the number (volts), as
  `plc::Point` has them. Names are the points' names; the adapter qualifies them (`gvl` argument, `GVL_IO` like the
  `plc_twincat` export).
- `ready.modes`: what the adapter can do. **Free** (TC1700 Usermode Runtime, OPC UA, Modbus): `scan` writes the inputs
  and reads the outputs while the PLC runs on its own clock. **Lockstep** (TC1701 External Control, PLCSIM Advanced):
  `scan` writes the inputs, ticks the PLC once and reads the outputs. The editor refuses a lockstep run on a gateway
  that offers only free.
- `ready.missing`: names the PLC does not know. The run starts and lists them in the status line and as a warning of
  `simulate`; the PLC neither reads nor writes them. This is the "GVL names match" check of #847 for every vendor.

### Not blocking the editor

**Rule: the editor's thread never calls a `PlcLink`.** Starting the program, the handshake, every scan, the timeouts
and stopping happen on a background thread; the window only reads what that thread published.

The driver (`crates/openecraft-session/src/simulator/driver.rs`) runs a simulation with a linked PLC as a job of the
editor's `Runner` (roadmap 2.5):

```text
job thread                                         editor thread (every frame)
──────────                                         ───────────────────────────
open the link (spawn, hello, ready)  -- status ->  shows "Connecting to the PLC"
loop {
  lock; advance_until_scan(target); unlock
  link.scan(request)        (waits; no lock held)   lock briefly: live pages, watch
  lock; complete_scan(outputs); unlock              table, devices, timing diagram;
  notify (repaint)                                  operate, force, set the target
  ctx.check()?              (cancel = stop)         -- never touches the link
}
```

- The shared state `Arc<Mutex<Live>>` holds the `Run`, the `Recorder`, the push buttons to release, the target time and
  the status (connecting, running, waiting for the PLC, behind by n ms, stopped with an error). The job holds the lock
  only while the circuit advances or settles, never during the link's I/O, so a frame waits at most one settling of the
  circuit, which the editor does on its own thread today anyway.
- `Simulator::tick` only raises the target time (frame time times speed) and returns. Lockstep runs as fast as the PLC
  answers up to the target; when it falls behind, the status line says by how much, and the simulated time waits.
  Free runs at speed 1 only (the PLC keeps its own clock): the job waits between cycles so that the simulated time
  follows the wall clock, the speed menu is disabled, and pausing stops the exchange while the status line says that
  the PLC itself keeps running.
- `Simulator::stop` cancels the job and drops its handle without joining: a gateway that hangs ends at its timeout on
  the job's thread, which drops the link and so kills the process. `Simulator::follow` (the project changed) cancels and
  starts a new job, since the points changed.
- `Simulator` keeps today's inline `Run` for a `PlcKind::Program` (and in the browser, which has no gateways, and no
  threads: `openecraft_ui::io::background` runs work at once there). For a link it holds the job. The readers of the
  run move from `run()` to `with_run(|run| …)`, which locks for the call.
- *Play scenario* with a link is a job too: it builds its own `Run::linked`, opens its own link, plays the steps
  through `play_on` on its thread, reports "step i of n", can be cancelled, and hands back the `Run`, the recording and
  what the steps found; `Simulator` then shows them paused, as today.
- The command line and MCP run the same code with `Runner::inline()`: no window, so waiting there is fine.

### Editor

- *Simulation control* gets a PLC field: the backends of `Plugins::plc_backends()`, *Built-in program* first, and the
  parameters of the chosen one. Stored by the editor per machine (`simulation_plc` key of its storage).
- A status line under it: connecting, running (scans, round trip in ms), waiting for the PLC, behind by n ms, missing
  names, the error that stopped the run. F5 returns at once; the run starts when the gateway is ready.
- The first start of a gateway program asks the user (the program, its folder and that it may reach the network);
  the answer is stored per machine with the plugin's id and its `run` line, and asked again when either changes.
- The PLC program pane says that the program shown is not the one running while a gateway runs.
- Every text in English, German, French and Spanish (`tr`, catalog lines, `tidy`).

### Command line and MCP

- `simulate` gets `plc` (name of a backend) and `plc_args` (an object), and `all_scenarios` (plays every scenario,
  `passed` false when one fails, so that a test bench can use the exit code). `list_plc_backends` lists the backends
  with their parameters.
- Over MCP a gateway starts only when the MCP server was started with it allowed (`mcp --allow-plc <name>`), since
  starting a program is a step beyond the project.

### Project check

Unchanged: `simulation_scenarios` plays with the built-in program. A project whose PLC program lives only in TwinCAT
has no program in the project; its scenarios then expect what the outputs forced by hand give, as today, and are
played against the gateway by `simulate --plc … --all_scenarios`.

## Pull requests

| PR | What | Needs | Done when |
| --- | --- | --- | --- |
| 1 | **TwinCAT export verified**: a fixture test with example 4's TcGVL, a note in the docs "tested against TwinCAT 3.1.4024"; no export profile: the export already writes the names TwinCAT takes, and profiles are data of a project or its master library | – | The fixture test compares the export of example 4 with the file that ran in TwinCAT |
| 2 | **The program behind the controller**: `PlcProgram`, `StProgram`, `PlcError`, `Run::with_program`, `Run::linked`, `advance_until_scan`, `complete_scan`, `play_on`; no change of behaviour | – | The simulation tests pass unchanged; a test runs example 4 linked, answering the scans with a `StProgram` outside the run, and gets the same events and outcome as `Run::new` |
| 3 | **Extension point and driver**: `Registry::plc_backend`, `PlcLink`, `structured_text` registered, `Plugins::plc_backends`, the session driver as a job, `Simulator::with_run`, `simulate --plc` / `all_scenarios`, `list_plc_backends`; tests with in-process mock links run through `Plugins` | PR 2 | The test of [Not blocking the editor](#not-blocking-the-editor) passes, and example 4's scenario passes on a lockstep mock link through `simulate --plc` |
| 4 | **PLC gateways**: `plc_gateways` of external plugins, the process link (timeouts, kill on drop, stderr), the protocol in `docs/plugins.md`; the mock gateway is the test executable started as the child (no Python in CI) | PR 3 | Example 4 plays against the mock gateway process; a gateway that hangs, exits or answers an error stops the run with its message, in tests |
| 5 | **Editor**: the PLC field and its stored settings, the status line, the approval of a gateway program, *Play scenario* as a job with progress and Cancel, four languages | PR 4 | A test of the editor starts a slow mock gateway, plays a scenario and stops, each call returning within the limit; tried by hand in the desktop editor |
| 6 | **TwinCAT ADS adapter**, free mode: an example plugin (`examples/plugins/plc_gateway_twincat/`, beside `page_notes`, Python with pyads, from the script of #847), a tutorial in the docs and its three translations | PR 4 | Example 4 runs in the editor against the TwinCAT Usermode Runtime, by hand, recorded in the pull request |
| 7 | **Lockstep**: TC1701 External Control in the adapter (ticks over ADS port 200); a lockstep run refused on a free-only gateway | PRs 5, 6 | Example 4's "Part ejected" passes in lockstep against TwinCAT, by hand, and the refusal is tested with the mock |

The steps are built now, before the Needs of 6.1 are done, as one pull request with a commit per step
([D-PLC5](../decisions.md#d-plc5)). The pull request adds a `changelog.d` fragment.

### The test that keeps the window free (PR 3)

Two mock links: one sleeps 2 s per scan, one never answers. With each, the test starts the simulator with a
`Runner` that spawns threads and checks that `start`, ten `tick(0.1)`, `operate`, `force`, `with_run` reading the watch
table, and `stop` each return within `openecraft_base::timing::limit(50 ms)`; that the status says it waits for the
PLC; and that the mock's thread has ended within the scan timeout after `stop`. It guards the rule above: a change that
calls a link on the editor's thread fails it.

## Out of scope

- The PLC's own variables in the watch table (beyond the points): a later, optional `watch` message of the protocol.
- Storing the gateway in the project, and gateways run by the project server.
- Exporting the built-in program to the PLC tool (phase 4, F28B.7).
- Gateways in the browser.

## Risks and open points

- TwinCAT supports the Usermode Runtime from build 4026; #847 tested 4024.68. The adapter and the tutorial name 4026.
- Free mode is not deterministic: scenarios with tight timing may drift there. The editor says so instead of hiding
  it, and the command line plays free mode on the clock of the computer (a scenario of 10 s takes 10 s).
- The round trip per cycle bounds the speed of lockstep: below 1 ms over stdio, but ADS adds its own; the status line
  shows it, and a cycle shorter than the round trip runs slower than real time.
- A gateway is a program with the user's rights and network access: only enabled external plugins provide one, and
  the editor asks before it first starts it.
