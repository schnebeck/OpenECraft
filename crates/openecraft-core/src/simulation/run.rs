//! A running simulation: the states of the devices, the time, and the voltages and
//! currents of the circuit in its present switching state.

use super::circuit::{Circuit, Kind, CLOSED, EARTH};
use super::short::{self, Short};
use super::trip::{self, Trip};
use crate::model::simulation::Fault;
use crate::parts::FnKind;
use super::devices::{Drive, Follow};
use super::phasor::Phasor;
use super::plc::{self, Controller, PlcError, PlcProgram, ScanRequest, Variable, Watch};
use super::pressure::{self, Piston};
use super::solve::System;
use super::st::Value;
use super::Uf;

/// A coil picks up at this part of its rated voltage and holds down to the other.
const PICK_UP: f64 = 0.8;
const DROP_OUT: f64 = 0.5;
/// A load works from this part of its rated voltage: a lamp is lit, a motor runs.
const WORKS: f64 = 0.5;
/// A power supply works from this part of its rated input voltage.
const SUPPLY_ON: f64 = 0.7;
/// Leakage of every node to earth, S: keeps nodes nothing feeds at zero.
const LEAK: f64 = 1e-9;
/// What a power supply takes without load, W.
const STANDBY: f64 = 1.0;
const EPS: f64 = 1e-9;
/// The steps the starting current of a motor falls in while it comes to its speed.
const STEPS: f64 = 10.0;
/// A contact that closes is closed, open, closed, open and closed for good, each for
/// this part of its bounce time.
const BOUNCES: f64 = 5.0;
/// The least resistance of a cable core, Ω.
const MIN_OHMS: f64 = 1e-6;
/// A short circuit that begins again within this time is the one before: its contact
/// bounces, s.
const AGAIN: f64 = 0.05;
/// Changes of state one call of [`Run::advance`] follows at most.
const MAX_EVENTS: usize = 10_000;

/// Where [`Run::advance_until_scan`] stopped.
#[derive(Clone, Debug, PartialEq)]
pub enum Advance {
    /// At the end of the time asked for.
    Done,
    /// At a cycle of a PLC outside the simulation: its outputs are given with
    /// [`Run::complete_scan`].
    Scan(ScanRequest),
}

/// A device changed its state.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub time: f64,
    pub device: usize,
    pub on: bool,
}

pub struct Run {
    circuit: Circuit,
    time: f64,
    /// Per device.
    on: Vec<bool>,
    /// When each device changed last.
    since: Vec<f64>,
    /// When the coil of a device has moved its contacts.
    due: Vec<Option<f64>>,
    /// Per converter: working, and the conductance of its input.
    supplying: Vec<bool>,
    input: Vec<f64>,
    volts: Vec<Phasor>,
    /// Current through each branch from `a` to `b`.
    amps: Vec<Phasor>,
    /// Current out of the secondary of each transformer.
    secondary: Vec<Phasor>,
    /// Current through each cable core from `a` to `b`.
    leads: Vec<Phasor>,
    /// Nodes with a connection to a source or a given voltage.
    fed: Vec<bool>,
    ac: Vec<bool>,
    events: Vec<Event>,
    /// Per device: what is wrong with it.
    faults: Vec<Option<Fault>>,
    /// Per protective device with data: what it has taken of the heat that trips it.
    heat: Vec<f64>,
    trips: Vec<Trip>,
    /// The short circuits so far, and those of the present switching state.
    shorts: Vec<Short>,
    shorted: Vec<Short>,
    /// Per branch: a diode conducts.
    diodes: Vec<bool>,
    /// Per motion: where it is on its way, 0 to 1.
    position: Vec<f64>,
    /// Per motion and position switch of it: the motion actuates the switch. A switch
    /// follows when this changes, so one put by hand stays until the motion passes.
    actuated: Vec<Vec<bool>>,
    /// Per motor: its speed, 0 to 1.
    speed: Vec<f64>,
    /// Per element: the motor it is.
    machine: Vec<Option<usize>>,
    /// Per valve of the fluid power plans: it is actuated.
    valves: Vec<bool>,
    /// The pressures and flows of the fluid power plans.
    fluid: pressure::State,
    /// Per motion: the cylinder whose pressures move it.
    pistons: Vec<Option<usize>>,
    /// Counts the times the circuit was solved anew.
    changes: u64,
    plc: Controller,
}

impl Run {
    /// The circuit at rest, as if it had been on for long: protective devices and
    /// disconnectors closed, nothing operated, the relays that are fed picked up and
    /// their delayed contacts followed.
    pub fn new(circuit: Circuit) -> Run {
        let plc = Controller::new(&circuit.points, &circuit.program, circuit.cycle);
        Run::with_controller(circuit, plc)
    }

    /// [`Run::new`] with another program in the PLC than the one of the project; none:
    /// the outputs are what is forced; an error: the PLC is stopped with it.
    pub fn with_program(circuit: Circuit, program: Result<Option<Box<dyn PlcProgram>>, PlcError>) -> Run {
        let plc = Controller::with_program(&circuit.points, program, circuit.cycle);
        Run::with_controller(circuit, plc)
    }

    /// [`Run::new`] with a PLC outside the simulation: [`Run::advance_until_scan`] stops
    /// at each of its cycles, [`Run::complete_scan`] takes its outputs.
    pub fn linked(circuit: Circuit) -> Run {
        let plc = Controller::linked(&circuit.points, circuit.cycle);
        Run::with_controller(circuit, plc)
    }

    fn with_controller(circuit: Circuit, plc: Controller) -> Run {
        let on: Vec<bool> = circuit.devices.iter().map(|d| d.drive == Drive::Protection).collect();
        let (devices, nodes, branches) = (circuit.devices.len(), circuit.nodes.len(), circuit.branches.len());
        let mut run = Run {
            on,
            since: vec![f64::NEG_INFINITY; devices],
            due: vec![None; devices],
            supplying: vec![false; circuit.converters.len()],
            input: vec![0.0; circuit.converters.len()],
            volts: vec![Phasor::ZERO; nodes],
            amps: vec![Phasor::ZERO; branches],
            secondary: vec![Phasor::ZERO; circuit.transformers.len()],
            leads: vec![Phasor::ZERO; circuit.leads.len()],
            fed: vec![false; nodes],
            ac: vec![false; nodes],
            events: Vec::new(),
            faults: vec![None; devices],
            heat: vec![0.0; circuit.guards.len()],
            trips: Vec::new(),
            shorts: Vec::new(),
            shorted: Vec::new(),
            diodes: vec![false; branches],
            position: vec![0.0; circuit.motions.len()],
            actuated: circuit.motions.iter().map(|m| vec![false; m.cams.len()]).collect(),
            speed: vec![0.0; circuit.machines.len()],
            machine: (0..circuit.elements.len()).map(|e| circuit.machine(e)).collect(),
            valves: vec![false; circuit.fluid.valves.len()],
            fluid: pressure::State::default(),
            pistons: (0..circuit.motions.len()).map(|m| circuit.fluid.cylinders.iter().position(|c| c.motion == Some(m) && c.driven && circuit.motions[m].derived)).collect(),
            changes: 0,
            plc,
            time: 0.0,
            circuit,
        };
        run.cams(false);
        run.settle();
        run.rest();
        run
    }

    /// Lets the relays move that the circuit at rest feeds; no time passes. A circuit
    /// that never comes to rest (a relay that interrupts itself) goes on in time.
    fn rest(&mut self) {
        for _ in 0..100 {
            let moving: Vec<usize> = (0..self.due.len()).filter(|&d| self.due[d].is_some()).collect();
            if moving.is_empty() {
                // What the circuit at rest moves has arrived, its motors run.
                let mut changed = false;
                for m in 0..self.speed.len() {
                    let rate = self.spin(m);
                    let end = if rate > 0.0 { 1.0 } else { 0.0 };
                    if rate != 0.0 && self.speed[m] != end {
                        (self.speed[m], changed) = (end, true);
                    }
                }
                if let Some(seconds) = (0..self.position.len()).filter_map(|m| self.travel_time(m)).min_by(f64::total_cmp) {
                    self.travel(seconds);
                    self.cams(false);
                    changed = true;
                }
                if !changed {
                    break;
                }
            }
            for d in moving {
                self.due[d] = None;
                self.on[d] = !self.on[d];
            }
            self.settle();
        }
    }

    pub fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    /// Seconds since the start.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The changes of state so far, oldest first.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Counts up whenever the voltages and currents were solved anew: what was read
    /// before stays true while it stands still.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn is_on(&self, device: usize) -> bool {
        self.on[device]
    }

    /// Operates a device by hand: presses or releases a button, turns a switch,
    /// actuates a sensor, switches a protective device, trips an overload relay.
    /// False for devices nothing but their coil moves.
    pub fn operate(&mut self, device: usize, on: bool) -> bool {
        if matches!(self.circuit.devices[device].drive, Drive::Coil | Drive::None) {
            return false;
        }
        if self.on[device] != on {
            self.switch(device, on);
            self.settle();
        }
        true
    }

    /// What is wrong with a device.
    pub fn fault(&self, device: usize) -> Option<Fault> {
        self.faults[device]
    }

    /// Puts a fault into a device, or repairs it.
    pub fn set_fault(&mut self, device: usize, fault: Option<Fault>) {
        if self.faults[device] != fault {
            self.faults[device] = fault;
            self.settle();
        }
    }

    /// The protective devices that have tripped so far, oldest first.
    pub fn trips(&self) -> &[Trip] {
        &self.trips
    }

    /// The short circuits so far, oldest first: each when it began.
    pub fn shorts(&self) -> &[Short] {
        &self.shorts
    }

    /// The short circuits of the present switching state.
    pub fn shorted(&self) -> &[Short] {
        &self.shorted
    }

    /// A protective device lets the current pass: a breaker is closed, an overload
    /// relay has not tripped.
    fn armed(&self, device: usize) -> bool {
        self.on[device] == (self.circuit.devices[device].drive == Drive::Protection)
    }

    /// How long a protective device carries its present current, s.
    fn trip_time(&self, guard: usize) -> Option<f64> {
        let g = &self.circuit.guards[guard];
        self.armed(g.device).then(|| trip::time(&g.protection, self.device_current(g.device))).flatten()
    }

    /// What a protective device has taken of the heat that trips it: 0 cold, 1 it
    /// trips.
    pub fn heat(&self, device: usize) -> Option<f64> {
        self.circuit.guards.iter().position(|g| g.device == device).map(|g| self.heat[g])
    }

    /// Lets the protective devices carry their currents for `seconds`.
    fn pass(&mut self, seconds: f64) {
        if seconds <= 0.0 {
            return;
        }
        for g in 0..self.heat.len() {
            self.heat[g] = trip::heated(self.heat[g], self.trip_time(g), seconds);
        }
        for m in 0..self.speed.len() {
            let s = (self.speed[m] + self.spin(m) * seconds).clamp(0.0, 1.0);
            // The step it was on its way to.
            let step = (s * STEPS).round() / STEPS;
            self.speed[m] = if (s - step).abs() < 1e-7 { step } else { s };
        }
        self.travel(seconds);
    }

    /// The speed of a motor: 0 at rest, 1 at its speed.
    pub fn speed(&self, machine: usize) -> f64 {
        self.speed[machine]
    }

    /// The part of its rated voltage a motor has.
    fn fed_with(&self, machine: usize) -> f64 {
        let c = &self.circuit;
        let mut parts = c.elements[c.machines[machine].element].branches.clone().filter_map(|i| match c.branches[i].kind {
            Kind::Load { rated, .. } if rated > 0.0 => Some(self.across(i).abs() / rated),
            _ => None,
        });
        let first = parts.next().unwrap_or(0.0);
        parts.fold(first, f64::min)
    }

    /// What the speed of a motor changes by in a second: it comes to its speed with
    /// the square of its voltage and runs down without it, or blocked.
    fn spin(&self, machine: usize) -> f64 {
        let m = &self.circuit.machines[machine];
        let (u, s) = (self.fed_with(machine), self.speed[machine]);
        let stands = matches!(self.faults[self.circuit.elements[m.element].device], Some(Fault::Blocked | Fault::Open));
        if !stands && u >= WORKS {
            if s < 1.0 { u * u / m.runup } else { 0.0 }
        } else if s > 0.0 {
            -1.0 / m.runup
        } else {
            0.0
        }
    }

    /// Seconds until a motor that comes to its speed takes less current.
    fn spin_time(&self, machine: usize) -> Option<f64> {
        let rate = self.spin(machine);
        if rate <= 0.0 {
            return None;
        }
        let s = self.speed[machine];
        let next = (((s * STEPS + 1e-6).floor() + 1.0) / STEPS).min(1.0);
        Some((next - s) / rate)
    }

    /// The impedance of a load now: that of a motor rises with its speed from the
    /// one that takes its starting current.
    fn impedance(&self, branch: usize, z: Phasor) -> Phasor {
        let Some(machine) = self.machine[self.circuit.branches[branch].element] else { return z };
        let m = &self.circuit.machines[machine];
        let s = ((self.speed[machine] * STEPS + 1e-6).floor() / STEPS).min(1.0);
        let factor = 1.0 + (m.ratio - 1.0) * (1.0 - s * s);
        Phasor::polar(z.abs() / factor, m.angle + (z.angle() - m.angle) * s)
    }

    /// Where a motion is on its way: 0 at its start, 1 at its end.
    pub fn position(&self, motion: usize) -> f64 {
        self.position[motion]
    }

    /// A device moves a motion: forward (`true`), or back as a motor that turns in
    /// reverse.
    fn moves(&self, device: usize) -> Option<bool> {
        if let Some(forward) = self.device_rotation(device) {
            return Some(forward);
        }
        self.active(device).then_some(true)
    }

    /// A device does what it is there for: one nothing moves works, another is on.
    fn active(&self, device: usize) -> bool {
        if self.circuit.devices[device].drive == Drive::None { self.device_works(device) } else { self.on[device] }
    }

    /// The direction a motion moves in now: 1 forward, -1 back, 0 while it rests.
    pub fn direction(&self, motion: usize) -> i8 {
        let m = &self.circuit.motions[motion];
        let wanted = if let Some(cylinder) = self.pistons[motion] {
            // The pressures of its plan move the cylinder.
            let v = self.fluid.speed.get(cylinder).copied().unwrap_or(0.0);
            i8::from(v > EPS) - i8::from(v < -EPS)
        } else {
            let any = |devices: &[usize], forward: bool| devices.iter().any(|&d| self.moves(d) == Some(forward));
            let (forward, back) = (any(&m.forward, true) || any(&m.back, false), any(&m.back, true) || any(&m.forward, false));
            match (forward, back) {
                (true, false) => 1,
                (false, true) => -1,
                (true, true) => 0,
                (false, false) => -i8::from(m.returns),
            }
        };
        let p = self.position[motion];
        if (wanted == 1 && p >= 1.0 - EPS) || (wanted == -1 && p <= EPS) { 0 } else { wanted }
    }

    /// Puts a motion to a place of its way by hand.
    pub fn set_position(&mut self, motion: usize, position: f64) {
        self.position[motion] = position.clamp(0.0, 1.0);
        self.cams(true);
        self.settle();
    }

    /// How much faster than in its time a motion moves now: a cylinder the pressures
    /// move takes the speed they give it.
    fn pace(&self, motion: usize) -> f64 {
        let Some(cylinder) = self.pistons[motion] else { return 1.0 };
        let v = self.fluid.speed.get(cylinder).copied().unwrap_or(0.0).abs();
        v * self.circuit.motions[motion].time / self.circuit.fluid.cylinders[cylinder].stroke
    }

    /// Seconds until a motion actuates a position switch or arrives.
    fn travel_time(&self, motion: usize) -> Option<f64> {
        let seconds = self.circuit.motions[motion].next(self.position[motion], self.direction(motion), |c| self.actuated[motion][c])?;
        Some(seconds / self.pace(motion).max(1e-9))
    }

    fn travel(&mut self, seconds: f64) {
        for m in 0..self.position.len() {
            let p = self.circuit.motions[m].moved(self.position[m], self.direction(m), seconds * self.pace(m));
            // At an end of the way it has arrived.
            self.position[m] = if p > 1.0 - EPS { 1.0 } else if p < EPS { 0.0 } else { p };
        }
    }

    /// The pressures and flows of the fluid power plans.
    pub fn fluid(&self) -> &pressure::State {
        &self.fluid
    }

    /// A valve of the fluid power plans is actuated.
    pub fn valve(&self, valve: usize) -> bool {
        self.valves[valve]
    }

    /// Lets the valves follow their coils and the pressures and flows follow the
    /// valves, the sources and the places of the cylinders.
    fn flow(&mut self) {
        let plan = &self.circuit.fluid;
        if plan.is_empty() {
            return;
        }
        for (i, valve) in plan.valves.iter().enumerate() {
            let on = |k: usize| valve.coils.get(k).is_some_and(|&d| self.on[d]);
            self.valves[i] = match valve.coils.len() {
                0 => false,
                1 => on(0),
                // It stays where the coil that was on last has put it.
                _ if on(0) != on(1) => on(0),
                _ => self.valves[i],
            };
        }
        let running: Vec<bool> = plan.sources.iter().map(|s| s.drives.is_empty() || s.drives.iter().any(|&d| self.active(d))).collect();
        let pistons: Vec<Piston> = plan
            .cylinders
            .iter()
            .map(|c| match c.motion {
                Some(m) => Piston { position: self.position[m], held: self.pistons[m].is_none() },
                None => Piston { position: 0.0, held: true },
            })
            .collect();
        self.fluid = plan.solve(&self.valves, &running, &pistons);
    }

    /// Puts the position switches where the motions are; `noted`: as events. True if
    /// one changed.
    fn cams(&mut self, noted: bool) -> bool {
        let mut changed = false;
        for m in 0..self.position.len() {
            for c in 0..self.circuit.motions[m].cams.len() {
                let cam = &self.circuit.motions[m].cams[c];
                let (device, wanted) = (cam.device, cam.actuated(self.position[m], self.actuated[m][c]));
                if self.actuated[m][c] == wanted {
                    continue;
                }
                self.actuated[m][c] = wanted;
                if self.on[device] != wanted {
                    if noted {
                        self.switch(device, wanted);
                    } else {
                        self.on[device] = wanted;
                    }
                    changed = true;
                }
            }
        }
        changed
    }

    /// Opens the protective devices that have taken all they carry. True if one did.
    fn trip(&mut self) -> bool {
        let mut tripped = false;
        for g in 0..self.heat.len() {
            let device = self.circuit.guards[g].device;
            if self.heat[g] >= 1.0 - EPS && self.armed(device) {
                self.trips.push(Trip { time: self.time, device, current: self.device_current(device) });
                self.switch(device, !self.on[device]);
                self.heat[g] = 0.0;
                tripped = true;
            }
        }
        tripped
    }

    fn switch(&mut self, device: usize, on: bool) {
        self.on[device] = on;
        self.since[device] = self.time;
        self.events.push(Event { time: self.time, device, on });
    }

    /// Lets the time pass: relays pick up and drop out, timers run down.
    pub fn advance(&mut self, seconds: f64) {
        self.advance_observed(seconds, &mut |_| {});
    }

    /// Lets the time pass and shows `seen` the circuit after every change on the way,
    /// at the time of the change. A PLC outside the simulation stops: nothing answers its
    /// cycles here ([`Run::advance_until_scan`]).
    pub fn advance_observed(&mut self, seconds: f64, seen: &mut dyn FnMut(&Run)) {
        let end = self.time + seconds.max(0.0);
        while let Advance::Scan(_) = self.advance_until_scan(end, seen) {
            self.complete_scan(Err(PlcError::new(openecraft_i18n::tr("No PLC is linked to the simulation"))), seen);
        }
    }

    /// Lets the time pass up to the time `end`, like [`Run::advance_observed`], and stops at
    /// a cycle of a PLC outside the simulation with what it reads. The time stays there
    /// until [`Run::complete_scan`] gives its outputs; a further call without them lets
    /// the outputs stay as they were.
    pub fn advance_until_scan(&mut self, end: f64, seen: &mut dyn FnMut(&Run)) -> Advance {
        let end = end.max(self.time);
        let mut budget = MAX_EVENTS;
        while budget > 0 {
            let event = self.next_event().filter(|t| *t <= end + EPS);
            let cycle = self.plc.next_scan().filter(|t| *t <= end + EPS);
            let Some(next) = [event, cycle].into_iter().flatten().min_by(f64::total_cmp) else { break };
            self.pass(next - self.time);
            self.time = next.max(self.time);
            let mut changed = event.is_some_and(|t| t <= self.time + EPS);
            if changed {
                budget -= 1;
                for d in 0..self.due.len() {
                    if self.due[d].is_some_and(|t| t <= self.time + EPS) {
                        self.due[d] = None;
                        self.switch(d, !self.on[d]);
                    }
                }
                self.trip();
                self.cams(true);
                self.settle();
            }
            // The PLC reads what the relays just did.
            if cycle.is_some_and(|t| t <= self.time + EPS) {
                if self.plc.is_linked() {
                    if changed {
                        seen(self);
                    }
                    let inputs = self.inputs();
                    return Advance::Scan(self.plc.begin(&self.circuit.points, &inputs, self.time));
                }
                if self.scan() {
                    self.settle();
                    changed = true;
                }
            }
            if changed {
                seen(self);
            }
        }
        self.pass(end - self.time);
        self.time = self.time.max(end);
        Advance::Done
    }

    /// Stops the PLC with an error (a PLC outside that cannot be reached): its outputs go
    /// off unless forced.
    pub fn stop_plc(&mut self, error: PlcError) {
        if self.plc.stop(&self.circuit.points, error) {
            self.settle();
        }
    }

    /// The outputs of the cycle [`Run::advance_until_scan`] stopped at, or why the PLC
    /// outside the simulation stopped; the circuit follows them.
    pub fn complete_scan(&mut self, outputs: Result<Vec<Value>, PlcError>, seen: &mut dyn FnMut(&Run)) {
        if self.plc.finish(&self.circuit.points, outputs) {
            self.settle();
            seen(self);
        }
    }

    /// The PLC of the circuit.
    pub fn plc(&self) -> &Controller {
        &self.plc
    }

    /// What an input of the PLC measures at its connection point.
    fn measured(&self, point: usize) -> Value {
        let p = &self.circuit.points[point];
        p.reads(self.volts[p.node].abs(), self.fed[p.node])
    }

    /// One cycle of the PLC. True if an output changed.
    fn scan(&mut self) -> bool {
        let inputs = self.inputs();
        self.plc.scan(&self.circuit.points, &inputs, self.time)
    }

    /// What every input of the PLC measures.
    fn inputs(&self) -> Vec<Value> {
        (0..self.circuit.points.len()).map(|i| self.measured(i)).collect()
    }

    /// The value of an input or output of the PLC now.
    pub fn point_value(&self, point: usize) -> Value {
        if self.circuit.points[point].input {
            self.plc.forced(point).unwrap_or_else(|| self.measured(point))
        } else {
            self.plc.value(point)
        }
    }

    /// Forces an input or output of the PLC to a value, or lets it go.
    pub fn force(&mut self, point: usize, value: Option<Value>) {
        if self.plc.force(&self.circuit.points, point, value) {
            self.settle();
        }
    }

    /// The variable of the PLC with a name or an address.
    pub fn variable(&self, name: &str) -> Option<Variable> {
        self.plc.find(&self.circuit.points, name)
    }

    pub fn variable_value(&self, variable: Variable) -> Value {
        match variable {
            Variable::Point(i) => self.point_value(i),
            Variable::Slot(slot) => self.plc.get(slot).unwrap_or(Value::Bool(false)),
        }
    }

    /// Sets a variable by hand: an input or output is forced, a variable of the
    /// program written.
    pub fn set_variable(&mut self, variable: Variable, value: Value) {
        match variable {
            Variable::Point(i) => self.force(i, Some(value)),
            Variable::Slot(slot) => self.plc.set(slot, value),
        }
    }

    /// The watch table: the inputs and outputs, then the variables of the program.
    pub fn watch(&self) -> Vec<Watch> {
        let points = &self.circuit.points;
        let point = |(i, p): (usize, &plc::Point)| Watch {
            variable: Variable::Point(i),
            name: p.name.clone(),
            address: p.address.clone(),
            ty: p.ty,
            type_name: p.ty.name(),
            value: self.point_value(i),
            input: Some(p.input),
            forced: self.plc.forced(i).is_some(),
            block: String::new(),
        };
        let mut rows: Vec<Watch> = points.iter().enumerate().map(point).collect();
        rows.extend(self.plc.variables(points.len()));
        rows
    }

    /// The voltage a branch gives behind its resistance: a source, or an output of
    /// the PLC that is on.
    fn source(&self, branch: usize) -> Option<(Phasor, f64, bool)> {
        match self.circuit.branches[branch].kind {
            Kind::Source { e, r, ac } => Some((e, r, ac)),
            Kind::Output { point } => {
                let u = self.plc.drive(&self.circuit.points, point);
                (u != 0.0).then_some((Phasor::real(u), plc::OUTPUT_R, false))
            }
            _ => None,
        }
    }

    /// When the next relay moves, the next delayed contact follows or the next
    /// protective device trips.
    fn next_event(&self) -> Option<f64> {
        let relays = self.due.iter().flatten().copied();
        let timers = self.circuit.devices.iter().enumerate().filter(|(_, d)| d.delay > 0.0).map(|(i, d)| self.since[i] + d.delay).filter(|t| *t > self.time + EPS);
        let trips = (0..self.heat.len()).filter_map(|g| trip::remaining(self.heat[g], self.trip_time(g))).map(|t| self.time + t);
        let moves = (0..self.position.len()).filter_map(|m| self.travel_time(m)).map(|t| self.time + t);
        let spins = (0..self.speed.len()).filter_map(|m| self.spin_time(m)).map(|t| self.time + t);
        let bounces = (0..self.since.len()).filter_map(|d| self.bounce_time(d));
        relays.chain(timers).chain(trips).chain(moves).chain(spins).chain(bounces).min_by(f64::total_cmp)
    }

    /// The part of its bounce time a device that has just switched is in: 0 to 4.
    fn bounce(&self, device: usize) -> Option<usize> {
        let t = self.circuit.devices[device].bounce;
        let since = self.time - self.since[device];
        (t > 0.0 && since < t - EPS).then(|| (since * BOUNCES / t + 1e-6).floor() as usize)
    }

    /// When the contacts of a device bounce next.
    fn bounce_time(&self, device: usize) -> Option<f64> {
        let part = self.bounce(device)?;
        let t = self.circuit.devices[device].bounce;
        (part + 1 < BOUNCES as usize).then(|| self.since[device] + (part + 1) as f64 * t / BOUNCES)
    }

    /// The direction a motor turns in: forward (`true`) with the phases in their
    /// order at its connections, or with the positive pole at its first one; none
    /// while it stands.
    pub fn rotation(&self, element: usize) -> Option<bool> {
        let c = &self.circuit;
        let e = &c.elements[element];
        if !matches!(e.kind, FnKind::Motor3 | FnKind::MotorDc) || !self.works(element) {
            return None;
        }
        let loads: Vec<usize> = e.branches.clone().filter(|&i| matches!(c.branches[i].kind, Kind::Load { .. })).collect();
        match loads[..] {
            [one] if e.kind == FnKind::MotorDc => Some(self.across(one).re >= 0.0),
            [u, v, w] => {
                let (u, v, w) = (self.across(u), self.across(v), self.across(w));
                Some((u * v.conj() + v * w.conj() + w * u.conj()).im >= 0.0)
            }
            _ => None,
        }
    }

    /// The direction the motor of a device turns in.
    pub fn device_rotation(&self, device: usize) -> Option<bool> {
        self.circuit.devices[device].elements.iter().find_map(|&e| self.rotation(e))
    }

    /// The function of an element is actuated: its contacts have left their rest
    /// position.
    pub fn actuated(&self, element: usize) -> bool {
        let e = &self.circuit.elements[element];
        let (on, d) = (self.on[e.device], &self.circuit.devices[e.device]);
        let elapsed = self.time + EPS >= self.since[e.device] + d.delay;
        match e.follow {
            Follow::Direct => on,
            Follow::Inverse => !on,
            Follow::OnDelay => on && elapsed,
            Follow::OffDelay => on || !elapsed,
        }
    }

    /// A branch conducts in the present state.
    pub fn conducts(&self, branch: usize) -> bool {
        self.admittance(branch).is_some()
    }

    fn admittance(&self, branch: usize) -> Option<Phasor> {
        let b = &self.circuit.branches[branch];
        match (self.faults[self.circuit.elements[b.element].device], b.kind) {
            (Some(Fault::Open), _) => return None,
            (Some(Fault::Short), Kind::Pole { .. } | Kind::Load { .. } | Kind::Diode) => return Some(Phasor::real(CLOSED)),
            _ => {}
        }
        match b.kind {
            Kind::Diode => self.diodes[branch].then_some(Phasor::real(CLOSED)),
            Kind::Pole { closes } => {
                let e = &self.circuit.elements[b.element];
                // A contact that has just closed is open while it bounces back.
                let back = matches!(e.follow, Follow::Direct | Follow::Inverse) && self.bounce(e.device).is_some_and(|part| part % 2 == 1);
                (self.actuated(b.element) == closes && !back).then_some(Phasor::real(CLOSED))
            }
            Kind::Link => Some(Phasor::real(CLOSED)),
            Kind::Load { z, .. } => Some(self.impedance(branch, z).recip()),
            Kind::Source { r, .. } => self.converter_of(branch).is_none_or(|c| self.supplying[c]).then_some(Phasor::real(1.0 / r)),
            Kind::Input { .. } => {
                let g = self.circuit.converters.iter().position(|c| c.input == branch).map_or(0.0, |c| self.input[c]);
                (g > 0.0).then_some(Phasor::real(g))
            }
            Kind::Output { .. } => self.source(branch).map(|(_, r, _)| Phasor::real(1.0 / r)),
        }
    }

    fn converter_of(&self, output: usize) -> Option<usize> {
        self.circuit.converters.iter().position(|c| c.output == output)
    }

    /// Solves until the power supplies agree with their inputs, then lets the coils
    /// note what their voltage asks for.
    fn settle(&mut self) {
        self.changes += 1;
        for _ in 0..32 {
            self.solve();
            let supplies = self.update_converters();
            if !self.update_diodes() && !supplies {
                break;
            }
        }
        self.find_shorts();
        for d in 0..self.circuit.devices.len() {
            if self.circuit.devices[d].drive != Drive::Coil {
                continue;
            }
            let wanted = self.energised(d);
            if wanted == self.on[d] {
                self.due[d] = None;
            } else if self.due[d].is_none() {
                let dev = &self.circuit.devices[d];
                self.due[d] = Some(self.time + if wanted { dev.pickup } else { dev.dropout });
            }
        }
        self.flow();
    }

    /// Notes the short circuits that the present switching state begins.
    fn find_shorts(&mut self) {
        let found = short::find(self);
        for s in &found {
            let again = self.shorts.iter().any(|o| o.key() == s.key() && self.time - o.time < AGAIN);
            if !again && !self.shorted.iter().any(|o| o.key() == s.key()) {
                self.shorts.push(s.clone());
            }
        }
        self.shorted = found;
    }

    /// Lets the diodes conduct in their forward direction; in a circuit of
    /// alternating voltage they conduct. True if one changed.
    fn update_diodes(&mut self) -> bool {
        let mut changed = false;
        for (i, b) in self.circuit.branches.iter().enumerate() {
            if !matches!(b.kind, Kind::Diode) {
                continue;
            }
            let conducts = if self.ac[b.a] || self.ac[b.b] {
                true
            } else if self.diodes[i] {
                self.amps[i].re >= -EPS
            } else {
                (self.volts[b.a] - self.volts[b.b]).re > EPS
            };
            changed |= conducts != self.diodes[i];
            self.diodes[i] = conducts;
        }
        changed
    }

    /// The coil of a device has the voltage to pick up, or to hold once it is on.
    fn energised(&self, device: usize) -> bool {
        let limit = if self.on[device] { DROP_OUT } else { PICK_UP };
        let c = &self.circuit;
        c.devices[device].elements.iter().filter(|&&e| c.elements[e].drive == Drive::Coil).flat_map(|&e| c.elements[e].branches.clone()).any(|i| match c.branches[i].kind {
            Kind::Load { rated, .. } => rated > 0.0 && self.across(i).abs() >= limit * rated,
            _ => false,
        })
    }

    /// Switches the power supplies with their input voltage and lets their inputs take
    /// what the outputs deliver. True if something changed.
    fn update_converters(&mut self) -> bool {
        let mut changed = false;
        for (i, c) in self.circuit.converters.iter().enumerate() {
            let Kind::Input { rated } = self.circuit.branches[c.input].kind else { continue };
            let u = self.across(c.input).abs();
            let works = u >= SUPPLY_ON * rated && u > 1.0;
            // Power into the circuit: the voltage across the output times the current out of it.
            let delivered = if self.supplying[i] { -(self.across(c.output) * self.amps[c.output].conj()).re } else { 0.0 };
            let g = if works { (delivered.max(0.0) / c.efficiency + STANDBY) / (u * u) } else { STANDBY / (rated * rated).max(1.0) };
            if works != self.supplying[i] || (g - self.input[i]).abs() > 0.01 * g {
                changed = true;
            }
            self.supplying[i] = works;
            self.input[i] = g;
        }
        changed
    }

    /// Voltage of a node against earth, or against the reference of its circuit.
    pub fn voltage(&self, node: usize) -> Phasor {
        self.volts[node]
    }

    /// Voltage across a branch, from `a` to `b`.
    pub fn across(&self, branch: usize) -> Phasor {
        let b = &self.circuit.branches[branch];
        self.volts[b.a] - self.volts[b.b]
    }

    /// Current through a branch, from `a` to `b`.
    pub fn current(&self, branch: usize) -> Phasor {
        self.amps[branch]
    }

    /// Current out of the secondary of a transformer.
    pub fn secondary_current(&self, transformer: usize) -> Phasor {
        self.secondary[transformer]
    }

    /// Current through a cable core, from `a` to `b`.
    pub fn lead_current(&self, lead: usize) -> Phasor {
        self.leads[lead]
    }

    /// The voltage a cable core loses, V, and the voltage at the end that feeds it.
    pub fn lead_drop(&self, lead: usize) -> (f64, f64) {
        let l = &self.circuit.leads[lead];
        ((self.volts[l.a] - self.volts[l.b]).abs(), self.volts[l.a].abs().max(self.volts[l.b].abs()))
    }

    /// A node is connected to a source or a given voltage, through whatever conducts.
    pub fn fed(&self, node: usize) -> bool {
        self.fed[node]
    }

    /// The voltage of a node alternates.
    pub fn alternating(&self, node: usize) -> bool {
        self.ac[node]
    }

    /// Active power taken by the loads of an element, W.
    pub fn power(&self, element: usize) -> f64 {
        self.circuit.elements[element].branches.clone().filter(|&i| matches!(self.circuit.branches[i].kind, Kind::Load { .. } | Kind::Input { .. })).map(|i| (self.across(i) * self.amps[i].conj()).re).sum()
    }

    /// The loads of an element have the voltage to work: the lamp is lit, the motor
    /// runs, the coil is energised.
    pub fn works(&self, element: usize) -> bool {
        let c = &self.circuit;
        // An interrupted load has the voltage and does nothing with it.
        if self.faults[c.elements[element].device] == Some(Fault::Open) {
            return false;
        }
        let mut loads = c.elements[element].branches.clone().filter_map(|i| match c.branches[i].kind {
            Kind::Load { rated, .. } => Some((i, rated)),
            _ => None,
        });
        let mut any = false;
        loads.all(|(i, rated)| {
            any = true;
            rated > 0.0 && self.across(i).abs() >= WORKS * rated
        }) && any
    }

    /// The largest current through the branches of an element, A.
    pub fn element_current(&self, element: usize) -> f64 {
        self.circuit.elements[element].branches.clone().map(|i| self.amps[i].abs()).fold(0.0, f64::max)
    }

    /// The largest voltage across the branches of an element, V.
    pub fn element_voltage(&self, element: usize) -> f64 {
        self.circuit.elements[element].branches.clone().map(|i| self.across(i).abs()).fold(0.0, f64::max)
    }

    /// The largest voltage across the loads of a device, V; of a device without
    /// loads, across its contacts.
    pub fn device_voltage(&self, device: usize) -> f64 {
        let c = &self.circuit;
        let branches = || c.devices[device].elements.iter().flat_map(|&e| c.elements[e].branches.clone());
        let mut loads = branches().filter(|&i| matches!(c.branches[i].kind, Kind::Load { .. } | Kind::Input { .. })).peekable();
        if loads.peek().is_some() {
            loads.map(|i| self.across(i).abs()).fold(0.0, f64::max)
        } else {
            branches().map(|i| self.across(i).abs()).fold(0.0, f64::max)
        }
    }

    /// The largest current through a device, A.
    pub fn device_current(&self, device: usize) -> f64 {
        self.circuit.devices[device].elements.iter().map(|&e| self.element_current(e)).fold(0.0, f64::max)
    }

    /// Active power taken by the loads of a device, W.
    pub fn device_power(&self, device: usize) -> f64 {
        self.circuit.devices[device].elements.iter().map(|&e| self.power(e)).sum()
    }

    /// A load of the device has the voltage to work.
    pub fn device_works(&self, device: usize) -> bool {
        self.circuit.devices[device].elements.iter().any(|&e| self.works(e))
    }

    fn solve(&mut self) {
        let c = &self.circuit;
        let n = c.nodes.len();
        let y: Vec<Option<Phasor>> = (0..c.branches.len()).map(|i| self.admittance(i)).collect();
        // A voltage given behind a resistance is solved like the others.
        let free: Vec<bool> = c.nodes.iter().map(|node| node.fixed.is_none() || node.r > 0.0).collect();
        let mut volts: Vec<Phasor> = c.nodes.iter().map(|node| node.fixed.unwrap_or(Phasor::ZERO)).collect();
        // Nodes that conduct to each other are solved together.
        let mut uf = Uf::new(n);
        for (i, b) in c.branches.iter().enumerate() {
            if y[i].is_some() && free[b.a] && free[b.b] {
                uf.union(b.a, b.b);
            }
        }
        for l in c.leads.iter().filter(|l| free[l.a] && free[l.b]) {
            uf.union(l.a, l.b);
        }
        for t in &c.transformers {
            let nodes = [t.primary.0, t.primary.1, t.secondary.0, t.secondary.1];
            let mut first = None;
            for node in nodes.into_iter().filter(|&m| free[m]) {
                match first {
                    Some(f) => uf.union(f, node),
                    None => first = Some(node),
                }
            }
        }
        let mut groups = Groups::new(&mut uf, &free);
        let mut fed = vec![false; groups.sizes.len()];
        let mut ac = vec![false; groups.sizes.len()];
        for (i, b) in c.branches.iter().enumerate() {
            let Some(g) = y[i] else { continue };
            groups.conductance(&volts, b.a, b.b, g);
            for (m, other) in [(b.a, b.b), (b.b, b.a)] {
                if free[m] && !free[other] {
                    fed[groups.group[m]] = true;
                    ac[groups.group[m]] |= c.nodes[other].ac;
                }
            }
            if let Some((e, r, alternating)) = self.source(i) {
                groups.feed(b.a, e * (1.0 / r));
                groups.feed(b.b, -(e * (1.0 / r)));
                for m in [b.a, b.b].into_iter().filter(|&m| free[m]) {
                    fed[groups.group[m]] = true;
                    ac[groups.group[m]] |= alternating;
                }
            }
        }
        for l in &c.leads {
            groups.conductance(&volts, l.a, l.b, Phasor::real(1.0 / l.ohms.max(MIN_OHMS)));
            for (m, other) in [(l.a, l.b), (l.b, l.a)] {
                if free[m] && !free[other] {
                    fed[groups.group[m]] = true;
                    ac[groups.group[m]] |= c.nodes[other].ac;
                }
            }
        }
        for (m, node) in c.nodes.iter().enumerate() {
            if let (Some(v), true) = (node.fixed, node.r > 0.0) {
                let group = groups.group[m];
                groups.systems[group].add(groups.local[m], groups.local[m], Phasor::real(1.0 / node.r));
                groups.feed(m, v * (1.0 / node.r));
                fed[group] = true;
                ac[group] |= node.ac;
            }
        }
        // An earth fault ties the first connection of its device to earth.
        for (d, _) in self.faults.iter().enumerate().filter(|(_, f)| **f == Some(Fault::Earth)) {
            let Some(node) = c.devices[d].elements.first().and_then(|&e| c.elements[e].branches.clone().next()).map(|i| c.branches[i].a) else { continue };
            groups.conductance(&volts, node, EARTH, Phasor::real(CLOSED));
            if free[node] {
                fed[groups.group[node]] = true;
            }
        }
        for t in &c.transformers {
            groups.transformer(&volts, t.primary, t.secondary, t.ratio, 1.0 / t.r);
            // The secondary is fed and alternates as the primary does.
            let of = |m: usize, flags: &[bool], given: bool| if free[m] { flags[groups.group[m]] } else { given };
            let primary_fed = [t.primary.0, t.primary.1].into_iter().any(|m| of(m, &fed, true));
            let primary_ac = [t.primary.0, t.primary.1].into_iter().any(|m| of(m, &ac, c.nodes[m].ac));
            for m in [t.secondary.0, t.secondary.1].into_iter().filter(|&m| free[m]) {
                fed[groups.group[m]] |= primary_fed;
                ac[groups.group[m]] |= primary_ac;
            }
        }
        for (m, is_free) in free.iter().enumerate() {
            if *is_free {
                groups.systems[groups.group[m]].add(groups.local[m], groups.local[m], Phasor::real(LEAK));
            }
        }
        let solved: Vec<Vec<Phasor>> = groups.systems.drain(..).map(System::solve).collect();
        for m in 0..n {
            if free[m] {
                volts[m] = solved[groups.group[m]][groups.local[m]];
            }
        }
        self.fed = (0..n).map(|m| !free[m] || fed[groups.group[m]]).collect();
        self.ac = (0..n).map(|m| if free[m] { ac[groups.group[m]] } else { c.nodes[m].ac }).collect();
        self.amps = c.branches.iter().enumerate().map(|(i, b)| match (y[i], self.source(i)) {
            (Some(g), Some((e, ..))) => (volts[b.a] - volts[b.b] - e) * g,
            (Some(g), None) => (volts[b.a] - volts[b.b]) * g,
            (None, _) => Phasor::ZERO,
        }).collect();
        self.leads = c.leads.iter().map(|l| (volts[l.a] - volts[l.b]) * (1.0 / l.ohms.max(MIN_OHMS))).collect();
        self.secondary = c.transformers.iter().map(|t| ((volts[t.primary.0] - volts[t.primary.1]) * t.ratio - (volts[t.secondary.0] - volts[t.secondary.1])) * (1.0 / t.r)).collect();
        self.volts = volts;
    }
}

/// The free nodes in groups that conduct to each other, each with its equations.
struct Groups {
    /// Group and index inside it of every free node.
    group: Vec<usize>,
    local: Vec<usize>,
    sizes: Vec<usize>,
    systems: Vec<System>,
    free: Vec<bool>,
}

impl Groups {
    fn new(uf: &mut Uf, free: &[bool]) -> Groups {
        let n = free.len();
        let mut of_root = vec![usize::MAX; n];
        let (mut group, mut local, mut sizes) = (vec![usize::MAX; n], vec![usize::MAX; n], Vec::new());
        for m in (0..n).filter(|&m| free[m]) {
            let root = uf.find(m);
            if of_root[root] == usize::MAX {
                of_root[root] = sizes.len();
                sizes.push(0);
            }
            group[m] = of_root[root];
            local[m] = sizes[group[m]];
            sizes[group[m]] += 1;
        }
        let systems = sizes.iter().map(|&s| System::new(s)).collect();
        Groups { group, local, sizes, systems, free: free.to_vec() }
    }

    /// Adds `y · V(col)` to the currents leaving node `row`.
    fn stamp(&mut self, volts: &[Phasor], row: usize, col: usize, y: Phasor) {
        if !self.free[row] {
            return;
        }
        let system = &mut self.systems[self.group[row]];
        if self.free[col] {
            system.add(self.local[row], self.local[col], y);
        } else {
            system.feed(self.local[row], -(y * volts[col]));
        }
    }

    fn conductance(&mut self, volts: &[Phasor], a: usize, b: usize, y: Phasor) {
        self.stamp(volts, a, a, y);
        self.stamp(volts, a, b, -y);
        self.stamp(volts, b, b, y);
        self.stamp(volts, b, a, -y);
    }

    fn feed(&mut self, node: usize, i: Phasor) {
        if self.free[node] {
            self.systems[self.group[node]].feed(self.local[node], i);
        }
    }

    /// An ideal transformer with the resistance of its windings in the secondary: the
    /// secondary is a source of `ratio` times the primary voltage, the primary takes
    /// `ratio` times the secondary current.
    fn transformer(&mut self, volts: &[Phasor], p: (usize, usize), s: (usize, usize), ratio: f64, g: f64) {
        let (kg, kkg, g) = (Phasor::real(ratio * g), Phasor::real(ratio * ratio * g), Phasor::real(g));
        for (row, sign) in [(s.0, 1.0), (s.1, -1.0)] {
            self.stamp(volts, row, p.0, -kg * sign);
            self.stamp(volts, row, p.1, kg * sign);
            self.stamp(volts, row, s.0, g * sign);
            self.stamp(volts, row, s.1, -g * sign);
        }
        for (row, sign) in [(p.0, 1.0), (p.1, -1.0)] {
            self.stamp(volts, row, p.0, kkg * sign);
            self.stamp(volts, row, p.1, -kkg * sign);
            self.stamp(volts, row, s.0, -kg * sign);
            self.stamp(volts, row, s.1, kg * sign);
        }
    }
}
