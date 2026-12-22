//! The running simulation of the open project ([`Simulator`]): started and stopped by
//! the user, advanced with the clock of the application and operated by clicks on the
//! page. It is not part of the project and not saved. No UI code; the editor and the
//! website draw what `live` returns.

use openecraft_api::builtin::simulation::STRUCTURED_TEXT;
use openecraft_api::{Args, PlcKind, Plugins};
use openecraft_core::analysis::Analysis;
use openecraft_core::model::simulation::{Fault, Motion};
use openecraft_core::model::Project;
use openecraft_core::simulation::live::{self, Live};
use openecraft_core::simulation::models::Model;
use openecraft_core::ext::PlcLinkFn;
use openecraft_core::simulation::plc::{Mode, PlcError, PlcLink, PlcSetup, ScanRequest, Variable, Watch};
use openecraft_core::simulation::st::Value;
use openecraft_core::simulation::probe::{self, Reading};
use openecraft_core::simulation::scenario::{self, Played};
use openecraft_core::simulation::trace::{Recorder, Signal};
use openecraft_core::simulation::{Advance, Circuit, Drive, Kind, Run};
use openecraft_i18n::tr_fmt;
use openecraft_jobs::{Handle, Outcome as JobOutcome, Runner};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

mod driver;

/// How long a push button stays pressed after a click (s of the simulation): longer
/// than a relay needs to pick up.
pub const TAP: f64 = 0.2;
/// What a single step lets pass (s of the simulation).
pub const STEP: f64 = 0.01;
/// The speeds offered: seconds of the simulation per second.
pub const SPEEDS: [f64; 4] = [1.0, 0.5, 0.1, 0.01];

/// What a click on the page meets while the simulation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// An input or output of the PLC, to set by hand.
    Point(usize),
    /// A device, to operate.
    Device(usize),
}

/// What a click on a device did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operated {
    /// Switched on or off and staying there.
    Set(bool),
    /// Pressed, to be released after `TAP`.
    Tapped,
    /// Nothing but its coil moves the device, or nothing moves it at all.
    Fixed,
}

/// A motion of the running simulation as a list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionRow {
    pub motion: usize,
    pub name: String,
    /// Where it is on its way, 0 to 1.
    pub position: f64,
    /// 1: it moves forward, -1 back, 0: it rests.
    pub direction: i8,
    /// Made for a cylinder of the project, not stored.
    pub derived: bool,
}

/// A device of the running simulation as a list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRow {
    pub device: usize,
    pub tag: String,
    /// The device has left its rest position; one nothing moves: its loads work.
    pub on: bool,
    /// A click operates it.
    pub operable: bool,
    /// It has a load (a lamp, a motor, a coil): something that works or does not.
    pub load: bool,
    /// It is a motor: its rotor can be blocked.
    pub motor: bool,
    /// Largest voltage (V), largest current (A) and power taken (W).
    pub voltage: f64,
    pub current: f64,
    pub power: f64,
    /// Its first symbol: page and id.
    pub place: Option<(usize, u64)>,
    /// What is wrong with it.
    pub fault: Option<Fault>,
    /// A motor that runs: it turns forward.
    pub forward: Option<bool>,
}

/// The PLC the simulation runs with: a backend of the plugins with its settings. The
/// editor keeps it per computer: a PLC gateway's settings (an AMS Net ID) are not the
/// project's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlcChoice {
    /// Name of the backend (`list_plc_backends`); empty: the built-in program.
    pub backend: String,
    pub args: Map<String, Json>,
    pub mode: Mode,
}

impl PlcChoice {
    pub fn name(&self) -> &str {
        if self.backend.is_empty() { STRUCTURED_TEXT } else { &self.backend }
    }
}

/// What the PLC of the running simulation does.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum PlcStatus {
    /// The simulation runs the program itself.
    #[default]
    Program,
    /// A PLC outside is being reached.
    Connecting,
    /// A PLC outside answers the cycles.
    Running,
    /// A PLC outside stopped, with the reason.
    Stopped(String),
}

/// The PLC of the running simulation as the window shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlcInfo {
    pub backend: String,
    pub mode: Mode,
    pub status: PlcStatus,
    /// Names of points the PLC outside does not know.
    pub missing: Vec<String>,
    /// Time of the exchange of a cycle with the PLC outside, ms (a running mean).
    pub round_trip_ms: f64,
    /// A cycle has been waiting for the PLC outside so long, s.
    pub waiting: Option<f64>,
    /// How far the time of the simulation is behind where the clock asks it to be, s.
    pub behind: f64,
}

/// The longest the time of a simulation with a PLC outside may fall behind the clock
/// before it gives up catching up, s.
pub const MAX_BEHIND: f64 = 1.0;

/// What the running simulation shares with the job that drives a PLC outside beside the
/// window ([`driver`]): the window locks it only for short reads and changes, the job
/// only while the circuit moves, never while it waits for the PLC.
#[derive(Default)]
pub(crate) struct State {
    run: Option<Run>,
    /// What happened since the start: the states of the devices and the values at
    /// the probes.
    recorder: Recorder,
    /// Push buttons to release: time and device.
    releases: Vec<(f64, usize)>,
    /// Where the time of a simulation with a PLC outside is to go (s of the simulation).
    target: f64,
    plc: PlcInfo,
    /// Since when a cycle waits for the PLC outside.
    asked: Option<std::time::Instant>,
}

impl State {
    /// Lets the time pass up to `end`, releasing the push buttons on the way; the cycle of
    /// a PLC outside it stopped at.
    fn advance_to(&mut self, end: f64) -> Option<ScanRequest> {
        let State { run: Some(run), recorder, releases, .. } = self else { return None };
        releases.sort_by(|a, b| a.0.total_cmp(&b.0));
        loop {
            let release = releases.first().map(|r| r.0).filter(|at| *at <= end);
            if let Advance::Scan(request) = run.advance_until_scan(release.unwrap_or(end), &mut |r| recorder.sample(r)) {
                return Some(request);
            }
            release?;
            let (_, device) = releases.remove(0);
            run.operate(device, false);
            recorder.sample(run);
        }
    }

    /// The outputs of the cycle `advance_to` stopped at.
    fn complete(&mut self, outputs: Result<Vec<Value>, PlcError>) {
        if let State { run: Some(run), recorder, .. } = self {
            run.complete_scan(outputs, &mut |r| recorder.sample(r));
        }
    }

    /// The PLC outside cannot be reached or stopped: the run goes on without it.
    fn stop_plc(&mut self, error: PlcError) {
        self.plc.status = PlcStatus::Stopped(error.message.clone());
        if let Some(run) = &mut self.run {
            run.stop_plc(error);
            self.recorder.sample(run);
        }
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    state: Mutex<State>,
    /// Wakes the job when the window moved the target or stopped.
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The running simulation as the window reads it, locked while it is held: do not call
/// the simulator while holding one.
pub struct RunRef<'a>(MutexGuard<'a, State>);

impl std::ops::Deref for RunRef<'_> {
    type Target = Run;
    fn deref(&self) -> &Run {
        self.0.run.as_ref().expect("a run")
    }
}

/// What was recorded, locked while it is held.
pub struct RecorderRef<'a>(MutexGuard<'a, State>);

impl std::ops::Deref for RecorderRef<'_> {
    type Target = Recorder;
    fn deref(&self) -> &Recorder {
        &self.0.recorder
    }
}

/// What a scenario played with a PLC outside gives: the run at its end, what was recorded,
/// and the link to keep running with.
pub(crate) struct PlayedLinked {
    outcome: scenario::Outcome,
    recorder: Recorder,
    link: Option<Box<dyn PlcLink>>,
    missing: Vec<String>,
}

#[derive(Default)]
pub struct Simulator {
    shared: Arc<Shared>,
    /// The time stands still until a single step or until the pause ends.
    pub paused: bool,
    /// Index into `SPEEDS`.
    speed: usize,
    /// The analysis the circuit was built from.
    analysis: u64,
    /// The scenario played last: its name and what each of its steps found.
    pub played: Option<(String, Vec<Played>)>,
    /// The live pages of the state `shown` (analysis, changes of the run).
    pages: HashMap<usize, Live>,
    shown: (u64, u64),
    /// The trips of protective devices and the short circuits already told.
    told: usize,
    told_shorts: usize,
    /// The PLC the next start runs with.
    pub plc: PlcChoice,
    /// Where the jobs of a PLC outside run; a thread of their own without.
    runner: Option<Runner>,
    /// The PLC is outside: a job drives the run ([`driver::drive`]), the clock only moves
    /// its target.
    linked: bool,
    drive: Option<Handle<()>>,
    /// A scenario being played with a PLC outside, its name.
    playing: Option<(String, Handle<PlayedLinked>)>,
}

impl Drop for Simulator {
    fn drop(&mut self) {
        self.cancel_jobs();
    }
}

fn circuit(prj: &Project, an: &Analysis, plugins: &Plugins) -> Circuit {
    let mut models: Vec<Model> = plugins.device_models().cloned().collect();
    // Without the plugin of the simulation the built-in models still apply.
    if models.is_empty() {
        models = openecraft_core::simulation::models::builtin();
    }
    Circuit::build_with(prj, &an.netlist, &models)
}

/// A runner that gives each job a thread of its own.
fn threads() -> Runner {
    Runner::new(
        |work| {
            std::thread::spawn(work);
        },
        || {},
    )
}

impl Simulator {
    /// Runs the jobs of a PLC outside with `runner` (the editor's: a repaint for every report).
    pub fn set_runner(&mut self, runner: Runner) {
        self.runner = Some(runner);
    }

    fn runner(&self) -> Runner {
        self.runner.clone().unwrap_or_else(threads)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    /// Asks the jobs to stop; they end beside the window, which does not wait for them.
    fn cancel_jobs(&mut self) {
        if let Some(job) = self.drive.take() {
            job.cancel();
        }
        if let Some((_, job)) = self.playing.take() {
            job.cancel();
        }
        self.shared.wake.notify_all();
    }

    pub fn running(&self) -> bool {
        self.state().run.is_some() || self.playing.is_some()
    }

    /// The running simulation; locked while held.
    pub fn run(&self) -> Option<RunRef<'_>> {
        let state = self.state();
        state.run.is_some().then(|| RunRef(state))
    }

    /// Reads the running simulation.
    pub fn with_run<T>(&self, read: impl FnOnce(&Run) -> T) -> Option<T> {
        self.state().run.as_ref().map(read)
    }

    /// Seconds of the simulation per second; a PLC outside on its own clock runs at 1.
    pub fn speed(&self) -> f64 {
        if self.linked && self.plc.mode == Mode::Free {
            return 1.0;
        }
        SPEEDS[self.speed.min(SPEEDS.len() - 1)]
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = SPEEDS.iter().position(|s| *s == speed).unwrap_or(0);
    }

    /// The speed can be chosen: not with a PLC outside on its own clock.
    pub fn speed_free(&self) -> bool {
        !(self.linked && self.plc.mode == Mode::Free)
    }

    /// What the PLC does: the program of the simulation or a PLC outside.
    pub fn plc_info(&self) -> PlcInfo {
        let state = self.state();
        let mut info = state.plc.clone();
        info.waiting = state.asked.map(|t| t.elapsed().as_secs_f64());
        if self.linked && !matches!(info.status, PlcStatus::Stopped(_)) {
            info.behind = state.run.as_ref().map_or(0.0, |r| (state.target - r.time()).max(0.0));
        }
        info
    }

    /// The scenario being played with a PLC outside: its name and how far it is (0 to 1).
    pub fn playing(&self) -> Option<(String, f32)> {
        self.playing.as_ref().map(|(name, job)| (name.clone(), job.progress().fraction))
    }

    /// Stops playing a scenario with a PLC outside.
    pub fn cancel_play(&mut self) {
        if let Some((_, job)) = self.playing.take() {
            job.cancel();
        }
    }

    /// Builds the circuit of the project with the device models of the plugins and
    /// starts at rest; a running simulation starts anew. A PLC outside is reached beside
    /// the window: the circuit is shown at once, the PLC answers when it is there.
    pub fn start(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins) {
        self.cancel_jobs();
        self.shared = Arc::new(Shared::default());
        let circuit = circuit(prj, an, plugins);
        let (run, link) = self.make_run(circuit, plugins);
        self.begin(run, None);
        self.analysis = an.id;
        self.pages.clear();
        self.played = None;
        self.paused = false;
        self.told = 0;
        self.told_shorts = 0;
        if let Some((open, setup)) = link {
            self.drive(Opening::Open(open, setup));
        }
    }

    /// The run of the circuit with the chosen PLC, and what links the PLC outside.
    fn make_run(&mut self, circuit: Circuit, plugins: &Plugins) -> (Run, Option<(Arc<PlcLinkFn>, PlcSetup)>) {
        let name = self.plc.name().to_string();
        let setup = PlcSetup::of(&circuit, self.plc.mode);
        self.linked = false;
        let plc = PlcInfo { backend: name.clone(), mode: self.plc.mode, ..Default::default() };
        let (run, link, plc) = match plugins.plc_backend(&name).map(|b| b.kind.clone()) {
            None => (Run::with_program(circuit, Err(PlcError::new(tr_fmt!("No PLC named {}", name)))), None, plc),
            Some(PlcKind::Program(make)) => (Run::with_program(circuit, make(&setup, &Args(&self.plc.args))), None, plc),
            Some(PlcKind::Link(open)) => {
                self.linked = true;
                (Run::linked(circuit), Some((open, setup)), PlcInfo { status: PlcStatus::Connecting, ..plc })
            }
        };
        self.state().plc = plc;
        (run, link)
    }

    /// Shows a run from its start (or with what was recorded of it).
    fn begin(&mut self, run: Run, recorder: Option<Recorder>) {
        let mut state = self.state();
        state.recorder = recorder.unwrap_or_else(|| Recorder::states(&run));
        state.target = run.time();
        state.releases.clear();
        state.asked = None;
        state.run = Some(run);
    }

    /// Shows nothing while a scenario plays beside the window.
    fn begin_empty(&mut self) {
        let mut state = self.state();
        state.run = None;
        state.recorder = Recorder::default();
        state.releases.clear();
    }

    /// Starts the job that drives the run with a PLC outside.
    fn drive(&mut self, opening: Opening) {
        self.linked = true;
        let (shared, args) = (self.shared.clone(), self.plc.args.clone());
        let label = tr_fmt!("Simulation with the PLC {}", self.plc.name());
        self.drive = Some(self.runner().start(label, move |ctx| driver::drive(&shared, opening, &args, ctx)));
    }

    pub fn stop(&mut self) {
        let mut fresh = Simulator::default();
        (fresh.speed, fresh.plc, fresh.runner) = (self.speed, std::mem::take(&mut self.plc), self.runner.take());
        *self = fresh;
    }

    /// Follows a changed project: the circuit is built anew and starts at rest. True
    /// when it did.
    pub fn follow(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins) -> bool {
        let changed = self.state().run.is_some() && self.analysis != an.id;
        if changed {
            let paused = self.paused;
            self.start(prj, an, plugins);
            self.paused = paused;
        }
        changed
    }

    /// Lets seconds of the simulation pass; push buttons clicked before are released
    /// at their time. With a PLC outside it moves the time the job is to reach.
    pub fn advance(&mut self, seconds: f64) {
        let mut state = self.state();
        let Some(now) = state.run.as_ref().map(Run::time) else { return };
        if self.linked && !matches!(state.plc.status, PlcStatus::Stopped(_)) {
            state.target = (state.target.max(now) + seconds.max(0.0)).min(now + MAX_BEHIND);
            drop(state);
            self.shared.wake.notify_all();
            return;
        }
        state.advance_to(now + seconds.max(0.0));
    }

    /// Lets the time of a frame pass (seconds of the clock) unless paused; takes what a
    /// scenario played beside the window gave.
    pub fn tick(&mut self, seconds: f64) {
        self.poll();
        if !self.paused {
            self.advance(seconds * self.speed());
        }
    }

    /// A single step while paused.
    pub fn step(&mut self) {
        self.advance(STEP);
    }

    /// Takes the end of a scenario played with a PLC outside. True when one ended.
    pub fn poll(&mut self) -> bool {
        let Some(outcome) = self.playing.as_ref().and_then(|(_, job)| job.take()) else { return false };
        let (name, _) = self.playing.take().expect("playing");
        if let JobOutcome::Done(played) = outcome {
            let PlayedLinked { outcome, recorder, link, missing } = played;
            let status = match (&link, outcome.run.plc().error()) {
                (Some(_), _) => PlcStatus::Running,
                (None, Some(e)) => PlcStatus::Stopped(e.message.clone()),
                (None, None) => PlcStatus::Stopped(openecraft_i18n::tr("No PLC is linked to the simulation").to_string()),
            };
            let steps = outcome.steps;
            self.begin(outcome.run, Some(recorder));
            {
                let mut state = self.state();
                state.plc.missing = missing;
                state.plc.status = status;
            }
            self.played = Some((name, steps));
            self.paused = true;
            self.pages.clear();
            self.told = 0;
            // The PLC goes on from where the scenario left it.
            if let Some(link) = link {
                self.drive(Opening::Linked(link));
            }
        }
        true
    }

    /// The device of a symbol of the page, if it takes part in the simulation.
    pub fn device_of(&self, symbol: u64) -> Option<usize> {
        let state = self.state();
        let c = state.run.as_ref()?.circuit();
        c.element(symbol).map(|e| c.elements[e].device)
    }

    /// A click on a device: a switch, a protective device or a sensor changes over
    /// and stays; a push button is pressed and released after `TAP`, or stays as it
    /// is put with `hold`.
    pub fn operate(&mut self, device: usize, hold: bool) -> Operated {
        let mut state = self.state();
        let State { run: Some(run), recorder, releases, .. } = &mut *state else { return Operated::Fixed };
        let d = &run.circuit().devices[device];
        if matches!(d.drive, Drive::Coil | Drive::None) {
            return Operated::Fixed;
        }
        let stays = d.latching || d.drive != Drive::Hand || hold;
        releases.retain(|r| r.1 != device);
        let done = if stays {
            let on = !run.is_on(device);
            run.operate(device, on);
            Operated::Set(on)
        } else {
            run.operate(device, true);
            releases.push((run.time() + TAP, device));
            Operated::Tapped
        };
        recorder.sample(run);
        done
    }

    /// Puts a fault into a device, or repairs it.
    pub fn set_fault(&mut self, device: usize, fault: Option<Fault>) {
        let mut state = self.state();
        let State { run: Some(run), recorder, .. } = &mut *state else { return };
        run.set_fault(device, fault);
        recorder.sample(run);
    }

    /// The protective devices that tripped since this was asked last: tag, time (s)
    /// and current (A).
    pub fn tripped(&mut self) -> Vec<(String, f64, f64)> {
        let shared = self.shared.clone();
        let state = shared.lock();
        let Some(run) = &state.run else { return Vec::new() };
        let new = run.trips().get(self.told..).unwrap_or_default();
        self.told = run.trips().len();
        new.iter().map(|t| (run.circuit().devices[t.device].tag.clone(), t.time, t.current)).collect()
    }

    /// The short circuits that began since this was asked last, in words.
    pub fn shorted(&mut self) -> Vec<String> {
        let shared = self.shared.clone();
        let state = shared.lock();
        let Some(run) = &state.run else { return Vec::new() };
        let new = run.shorts().get(self.told_shorts..).unwrap_or_default();
        self.told_shorts = run.shorts().len();
        new.iter().map(|s| s.message(run.circuit())).collect()
    }

    /// The devices with a tag, in the order of the circuit.
    pub fn devices(&self) -> Vec<DeviceRow> {
        let state = self.state();
        let Some(run) = &state.run else { return Vec::new() };
        let c = run.circuit();
        let row = |(i, d): (usize, &openecraft_core::simulation::Device)| DeviceRow {
            device: i,
            tag: d.tag.clone(),
            on: if d.drive == Drive::None { run.device_works(i) } else { run.is_on(i) },
            operable: !matches!(d.drive, Drive::Coil | Drive::None),
            load: d.elements.iter().any(|&e| c.elements[e].branches.clone().any(|b| matches!(c.branches[b].kind, Kind::Load { .. }))),
            motor: d.elements.iter().any(|&e| c.machine(e).is_some()),
            voltage: run.device_voltage(i),
            current: run.device_current(i),
            power: run.device_power(i),
            place: d.elements.first().map(|&e| (c.elements[e].page, c.elements[e].id)),
            fault: run.fault(i),
            forward: run.device_rotation(i),
        };
        c.devices.iter().enumerate().filter(|(_, d)| !d.tag.is_empty()).map(row).collect()
    }

    /// What the page shows of the running simulation (nothing of a project that
    /// changed since: `follow`). Kept until the circuit changes.
    pub fn live(&mut self, prj: &Project, an: &Analysis, page: usize) -> Option<Live> {
        let shared = self.shared.clone();
        let state = shared.lock();
        let run = state.run.as_ref().filter(|_| self.analysis == an.id)?;
        let shown = (an.id, run.changes());
        if self.shown != shown {
            self.pages.clear();
            self.shown = shown;
        }
        Some(self.pages.entry(page).or_insert_with(|| live::page(run, prj, &an.netlist, page)).clone())
    }

    /// What a measuring instrument shows at a wire or a symbol of a page.
    pub fn reading(&mut self, prj: &Project, an: &Analysis, page: usize, id: u64) -> Option<Reading> {
        let flows = self.live(prj, an, page)?.flows;
        let state = self.state();
        let run = state.run.as_ref()?;
        probe::at(run, &an.netlist, &flows, id).or_else(|| {
            let s = prj.pages.get(page)?.symbols.iter().find(|s| s.id == id)?;
            probe::motion(run, &s.tag)
        })
    }

    /// What the circuit moves.
    pub fn motions(&self) -> Vec<MotionRow> {
        let state = self.state();
        let Some(run) = &state.run else { return Vec::new() };
        let motions = run.circuit().motions.iter().enumerate();
        motions.map(|(m, motion)| MotionRow { motion: m, name: motion.name.clone(), position: run.position(m), direction: run.direction(m), derived: motion.derived }).collect()
    }

    /// A motion as the project stores it, or would.
    pub fn motion_model(&self, prj: &Project, motion: usize) -> Option<Motion> {
        let state = self.state();
        let c = state.run.as_ref()?.circuit();
        Some(openecraft_core::simulation::motion::stored(prj, c, c.motions.get(motion)?))
    }

    /// Puts a motion to a place of its way by hand (0 to 1).
    pub fn set_position(&mut self, motion: usize, position: f64) {
        let mut state = self.state();
        let State { run: Some(run), recorder, .. } = &mut *state else { return };
        if motion < run.circuit().motions.len() {
            run.set_position(motion, position);
            recorder.sample(run);
        }
    }

    /// What was recorded since the start; locked while held.
    pub fn recorder(&self) -> RecorderRef<'_> {
        RecorderRef(self.state())
    }

    /// The traces worth a row in the timing diagram: the devices that changed their
    /// state and the probes.
    pub fn diagram(&self) -> Recorder {
        let state = self.state();
        Recorder { traces: state.recorder.traces.iter().filter(|t| !t.signal.digital() || t.points.len() > 1).cloned().collect() }
    }

    /// Puts a probe at a wire (its voltage) or a symbol (the current through its
    /// device), or takes the one there away. True when a probe was put, none where
    /// nothing is measured.
    pub fn probe(&mut self, an: &Analysis, id: u64) -> Option<bool> {
        let mut state = self.state();
        let State { run: Some(run), recorder, .. } = &mut *state else { return None };
        if self.analysis != an.id {
            return None;
        }
        let signal = probe::signal(run, &an.netlist, id)?;
        if recorder.has(signal) {
            recorder.remove(signal);
            Some(false)
        } else {
            Some(recorder.add(run, signal))
        }
    }

    /// The input or output of the PLC at a symbol: of a card with several the one
    /// whose connection point is nearest to `at`.
    pub fn point_at(&self, prj: &Project, symbol: u64, at: openecraft_core::geom::P) -> Option<usize> {
        let state = self.state();
        let c = state.run.as_ref()?.circuit();
        let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == symbol)?;
        let def = prj.symbol(&s.sym)?;
        let far = |pin: usize| def.pins.get(pin).map_or(f32::MAX, |_| (def.pin_world(pin, s.pos, s.rot, s.mirror) - at).len());
        (0..c.points.len()).filter(|&i| c.points[i].symbol == symbol).min_by(|&a, &b| far(c.points[a].pin).total_cmp(&far(c.points[b].pin)))
    }

    /// What a click on a symbol at `at` meets: an input or output of the PLC before
    /// the device of the symbol.
    pub fn target(&self, prj: &Project, symbol: u64, at: openecraft_core::geom::P) -> Option<Target> {
        self.point_at(prj, symbol, at).map(Target::Point).or_else(|| self.device_of(symbol).map(Target::Device))
    }

    /// A click on an input or output of the PLC: forces the opposite of what it is,
    /// or lets a forced one go. What it is forced to now.
    pub fn force_point(&mut self, point: usize) -> Option<Value> {
        let mut state = self.state();
        let State { run: Some(run), recorder, .. } = &mut *state else { return None };
        let forced = match run.plc().forced(point) {
            Some(_) => None,
            None => Some(Value::Bool(!run.point_value(point).truth())),
        };
        run.force(point, forced);
        recorder.sample(run);
        forced
    }

    /// The watch table of the PLC: its inputs and outputs, then the variables of its
    /// program.
    pub fn watch(&self) -> Vec<Watch> {
        self.state().run.as_ref().map(Run::watch).unwrap_or_default()
    }

    /// Sets a variable of the PLC by hand (an input or output is forced), or lets a
    /// forced one go.
    pub fn set_variable(&mut self, variable: Variable, value: Option<Value>) {
        let mut state = self.state();
        let State { run: Some(run), recorder, .. } = &mut *state else { return };
        match (variable, value) {
            (_, Some(value)) => run.set_variable(variable, value),
            (Variable::Point(point), None) => run.force(point, None),
            (Variable::Slot(_), None) => {}
        }
        recorder.sample(run);
    }

    /// Takes a probe away.
    pub fn remove_probe(&mut self, signal: Signal) {
        if !signal.digital() {
            self.state().recorder.remove(signal);
        }
    }

    /// Plays a scenario of the project from rest and stays in the state it ends in,
    /// paused. False for an unknown scenario. With a PLC outside it plays beside the
    /// window ([`Simulator::playing`]) and shows the end when it is there.
    pub fn play(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins, name: &str) -> bool {
        let Some(s) = prj.simulation.scenario(name) else { return false };
        // The probes stay where they are while the circuit is the same.
        let probes: Vec<Signal> = {
            let state = self.state();
            let kept = state.run.is_some() && self.analysis == an.id;
            state.recorder.traces.iter().map(|t| t.signal).filter(|s| kept && !s.digital()).collect()
        };
        self.cancel_jobs();
        self.shared = Arc::new(Shared::default());
        let circuit = circuit(prj, an, plugins);
        let (run, link) = self.make_run(circuit, plugins);
        self.analysis = an.id;
        self.pages.clear();
        self.told = 0;
        if let Some((open, setup)) = link {
            self.begin_empty();
            let from = PlayFrom { run, open, setup, args: self.plc.args.clone() };
            let steps = s.steps.clone();
            let label = tr_fmt!("Scenario {} with the PLC {}", s.name, self.plc.name());
            let job = self.runner().start(label, move |ctx| driver::play(from, steps, probes, ctx));
            self.playing = Some((s.name.clone(), job));
            self.played = None;
            self.paused = true;
            return true;
        }
        let mut recorded: Option<Recorder> = None;
        let unlinked = &mut |_: &ScanRequest| Err(PlcError::new(openecraft_i18n::tr("No PLC is linked to the simulation")));
        let outcome = scenario::play_on(run, &s.steps, unlinked, &mut |run| match recorded.as_mut() {
            Some(rec) => rec.sample(run),
            None => recorded = Some(recording(run, &probes)),
        });
        let steps = outcome.steps;
        self.begin(outcome.run, Some(recorded.unwrap_or_default()));
        self.played = Some((s.name.clone(), steps));
        self.paused = true;
        true
    }
}

/// A recorder of the states of the devices and the probes.
fn recording(run: &Run, probes: &[Signal]) -> Recorder {
    let mut rec = Recorder::states(run);
    for signal in probes {
        rec.add(run, *signal);
    }
    rec
}

/// What links a PLC outside to the run.
pub(crate) enum Opening {
    /// To be opened beside the window.
    Open(Arc<PlcLinkFn>, PlcSetup),
    /// Open already (after a scenario played with it).
    Linked(Box<dyn PlcLink>),
}

/// What a scenario played with a PLC outside starts from.
pub(crate) struct PlayFrom {
    run: Run,
    open: Arc<PlcLinkFn>,
    setup: PlcSetup,
    args: Map<String, Json>,
}

#[cfg(test)]
mod tests;
