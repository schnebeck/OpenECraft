//! The PLC of the simulation: its inputs and outputs as points of the circuit, the
//! program it runs cycle by cycle (`super::st`) and the values forced by hand.
//!
//! A digital input reads the voltage at its connection point, an output is a source
//! of the control voltage while it is on; analog points take 0 to 10 V as 0 to 27648
//! (a real number: the volts). Without a program the outputs are what is forced.

use super::st::{self, Io, Memory, Program, Type, Value};
use super::Circuit;
use serde::{Deserialize, Serialize};

/// What a digital input takes at its rated voltage, W: about 3 mA at 24 V.
pub const INPUT_POWER: f64 = 0.07;
/// Resistance of an analog input, Ω.
pub const ANALOG_INPUT: f64 = 100_000.0;
/// Resistance of an output that is on, Ω.
pub const OUTPUT_R: f64 = 0.1;
/// A digital input is on from this part of its rated voltage.
pub const HIGH: f64 = 0.5;
/// The whole range of an analog point: its number and its voltage.
pub const RAW_FULL: f64 = 27648.0;
pub const VOLTS_FULL: f64 = 10.0;
/// Cycle time of a PLC that has none set, s.
pub const CYCLE: f64 = 0.01;

/// An input or output of the PLC in the circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Name of its variable in the program.
    pub name: String,
    pub address: String,
    pub card: String,
    pub input: bool,
    pub ty: Type,
    /// Id of its symbol and the connection point of the signal.
    pub symbol: u64,
    pub pin: usize,
    pub node: usize,
    pub branch: usize,
    /// Voltage of the signal: a digital point is on with it.
    pub rated: f64,
}

impl Point {
    pub fn analog(&self) -> bool {
        self.ty != Type::Bool
    }

    /// The voltage an output gives for a value.
    pub fn volts(&self, value: Value) -> f64 {
        match (self.ty, value) {
            (Type::Bool, v) => {
                if v.truth() {
                    self.rated
                } else {
                    0.0
                }
            }
            (Type::Real, v) => v.number(),
            (_, v) => v.number() / RAW_FULL * VOLTS_FULL,
        }
    }

    /// The value an input reads from a voltage; `fed`: a source reaches the point.
    pub fn reads(&self, volts: f64, fed: bool) -> Value {
        match self.ty {
            Type::Bool => Value::Bool(fed && volts >= HIGH * self.rated),
            Type::Real => Value::Real(volts),
            _ => Value::Int((volts / VOLTS_FULL * RAW_FULL).round() as i64),
        }
    }
}

/// The type of the variable of a point with the data type of a PLC tool.
pub fn type_of(analog: Option<&str>) -> Type {
    match analog.map(str::to_uppercase).as_deref() {
        None => Type::Bool,
        Some("REAL" | "LREAL" | "FLOAT") => Type::Real,
        Some(_) => Type::Int,
    }
}

/// A variable of the PLC: an input or output, or one of its program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variable {
    Point(usize),
    /// Index into the variables of the program.
    Slot(usize),
}

/// A row of the watch table.
#[derive(Clone, Debug, PartialEq)]
pub struct Watch {
    pub variable: Variable,
    pub name: String,
    pub address: String,
    pub ty: Type,
    /// What the type is called: `BOOL`, or `TON` for a function block.
    pub type_name: &'static str,
    pub value: Value,
    /// An input (`true`) or an output of the PLC; none: a variable of the program.
    pub input: Option<bool>,
    pub forced: bool,
    /// What a function block shows: `Q TRUE, ET T#0.5s`.
    pub block: String,
}

/// Why the PLC stopped: a line of its program, or what a PLC outside the simulation said.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcError {
    /// Line of the program; none for a PLC outside the simulation.
    pub line: Option<usize>,
    pub message: String,
}

impl PlcError {
    pub fn new(message: impl Into<String>) -> PlcError {
        PlcError { line: None, message: message.into() }
    }
}

impl From<st::Error> for PlcError {
    fn from(e: st::Error) -> PlcError {
        PlcError { line: Some(e.line), message: e.message }
    }
}

/// A program the simulation runs itself, at once, in its cycles: the Structured Text
/// interpreter ([`StProgram`]) or one of a plugin. A PLC outside the simulation is no
/// program of this kind: its scans are handed out ([`super::Run::advance_until_scan`]).
pub trait PlcProgram: Send {
    /// One cycle at the time `now`: the value of every point (the inputs after forcing,
    /// the outputs as they are), indexed like the points; the value of every point after
    /// it (those of the inputs are not read).
    fn scan(&mut self, inputs: &[Value], now: f64) -> Result<Vec<Value>, PlcError>;

    /// Its own variables, the slots after the `points`, as the watch table lists them.
    fn variables(&self, _points: usize) -> Vec<Watch> {
        Vec::new()
    }

    /// The slot of a variable of a name or an address; a slot below the number of the
    /// points is that point.
    fn find(&self, _name: &str) -> Option<usize> {
        None
    }

    fn get(&self, _slot: usize) -> Option<Value> {
        None
    }

    /// Writes a variable; the program may write it again.
    fn set(&mut self, _slot: usize, _value: Value) {}
}

/// A program in Structured Text ([`super::st`]) with its memory.
pub struct StProgram {
    program: Program,
    memory: Memory,
    /// Per point: it is an input.
    inputs: Vec<bool>,
    types: Vec<Type>,
}

impl StProgram {
    /// The program of the source for the points; none for an empty source.
    pub fn compile(points: &[Point], source: &str) -> Result<Option<StProgram>, st::Error> {
        if source.trim().is_empty() {
            return Ok(None);
        }
        let io: Vec<Io> = points.iter().map(|p| Io { name: p.name.clone(), address: p.address.clone(), ty: p.ty }).collect();
        let program = Program::compile(source, &io)?;
        let memory = program.memory();
        Ok(Some(StProgram { program, memory, inputs: points.iter().map(|p| p.input).collect(), types: points.iter().map(|p| p.ty).collect() }))
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    /// What a function block shows of itself.
    fn block(&self, slot: usize) -> String {
        ["Q", "Q1", "ET", "CV"].into_iter().filter_map(|f| self.memory.field(&self.program, slot, f).map(|v| format!("{f} {}", v.text()))).collect::<Vec<_>>().join(", ")
    }
}

impl PlcProgram for StProgram {
    fn scan(&mut self, inputs: &[Value], now: f64) -> Result<Vec<Value>, PlcError> {
        for (i, value) in inputs.iter().enumerate().filter(|(i, _)| self.inputs[*i]) {
            if let Some(slot) = self.memory.values.get_mut(i) {
                *slot = *value;
            }
        }
        self.program.scan(&mut self.memory, now)?;
        Ok(self.types.iter().enumerate().map(|(i, ty)| self.memory.values.get(i).map_or(Value::zero(*ty), |v| v.cast(*ty))).collect())
    }

    fn variables(&self, points: usize) -> Vec<Watch> {
        let program = &self.program;
        program
            .vars
            .iter()
            .enumerate()
            .skip(points)
            .map(|(slot, var)| Watch {
                variable: Variable::Slot(slot),
                name: var.name.clone(),
                address: var.address.clone().unwrap_or_default(),
                ty: var.ty,
                type_name: var.block.map_or(var.ty.name(), |kind| kind.name()),
                value: self.memory.values[slot],
                input: None,
                forced: false,
                block: if var.block.is_some() { self.block(slot) } else { String::new() },
            })
            .collect()
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.program.var(name)
    }

    fn get(&self, slot: usize) -> Option<Value> {
        (slot < self.program.vars.len()).then(|| self.memory.values[slot])
    }

    fn set(&mut self, slot: usize, value: Value) {
        if let Some(var) = self.program.vars.get(slot) {
            self.memory.values[slot] = value.cast(var.ty);
        }
    }
}

/// How a PLC outside the simulation keeps time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Each cycle of the simulation is one cycle of the PLC, which waits for it: a
    /// scenario plays the same every time.
    #[default]
    Lockstep,
    /// The PLC runs on its own clock; the simulation follows the clock of the computer.
    Free,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Lockstep, Mode::Free];

    /// Its name in the protocol and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Lockstep => "lockstep",
            Mode::Free => "free",
        }
    }

    pub fn parse(text: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(text.trim()))
    }
}

/// What a PLC of the simulation is made for: the inputs and outputs of the circuit, the
/// program of the project, the cycle time and, for one outside, how it keeps time.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcSetup {
    pub points: Vec<Point>,
    pub program: String,
    /// Cycle time, s.
    pub cycle: f64,
    pub mode: Mode,
}

impl PlcSetup {
    pub fn of(circuit: &Circuit, mode: Mode) -> PlcSetup {
        PlcSetup { points: circuit.points.clone(), program: circuit.program.clone(), cycle: if circuit.cycle > 0.0 { circuit.cycle.max(0.001) } else { CYCLE }, mode }
    }
}

/// A PLC outside the simulation, linked to it (a PLC gateway of a plugin): it answers
/// the cycles [`super::Run::advance_until_scan`] hands out. Its calls may wait for a
/// network or a process, so the editor calls them on a thread of their own, never on
/// the thread of its window.
pub trait PlcLink: Send {
    /// How it can keep time.
    fn modes(&self) -> Vec<Mode>;

    /// The names of points the PLC does not know: it neither reads nor writes them.
    fn missing(&self) -> Vec<String> {
        Vec::new()
    }

    /// One cycle: what it reads in, what it sets out, indexed like the points (those of
    /// the inputs are not read).
    fn scan(&mut self, request: &ScanRequest) -> Result<Vec<Value>, PlcError>;
}

/// What runs in the PLC.
enum Logic {
    /// Nothing: the outputs are what is forced.
    None,
    Program(Box<dyn PlcProgram>),
    /// A PLC outside the simulation: its scans are handed out and answered later.
    Linked,
}

/// The inputs of a cycle of a PLC outside the simulation ([`super::Run::advance_until_scan`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ScanRequest {
    /// The time of the simulation of the cycle, s.
    pub time: f64,
    /// The value of every point, indexed like the points: the inputs after forcing, the
    /// outputs as they are.
    pub inputs: Vec<Value>,
}

/// The PLC of a running simulation: its process image, what is forced by hand and what
/// runs in it.
pub struct Controller {
    logic: Logic,
    error: Option<PlcError>,
    /// Per point: its value, the one forced by hand and what the program set last.
    values: Vec<Value>,
    forced: Vec<Option<Value>>,
    outputs: Vec<Value>,
    cycle: f64,
    /// When the next cycle starts.
    next: f64,
    scans: u64,
}

impl Controller {
    /// The PLC before its first cycle; a program that cannot be read leaves it
    /// stopped with the error.
    pub fn new(points: &[Point], source: &str, cycle: f64) -> Controller {
        match StProgram::compile(points, source) {
            Ok(program) => Controller::with_program(points, Ok(program.map(|p| Box::new(p) as Box<dyn PlcProgram>)), cycle),
            Err(e) => Controller::with_program(points, Err(e.into()), cycle),
        }
    }

    /// The PLC running a program, nothing, or stopped by a program that could not be made.
    pub fn with_program(points: &[Point], program: Result<Option<Box<dyn PlcProgram>>, PlcError>, cycle: f64) -> Controller {
        let (logic, error) = match program {
            Ok(program) => (program.map_or(Logic::None, Logic::Program), None),
            Err(e) => (Logic::None, Some(e)),
        };
        Controller {
            logic,
            error,
            values: points.iter().map(|p| Value::zero(p.ty)).collect(),
            forced: vec![None; points.len()],
            outputs: points.iter().map(|p| Value::zero(p.ty)).collect(),
            cycle: if cycle > 0.0 { cycle.max(0.001) } else { CYCLE },
            next: 0.0,
            scans: 0,
        }
    }

    /// The PLC outside the simulation.
    pub fn linked(points: &[Point], cycle: f64) -> Controller {
        Controller { logic: Logic::Linked, ..Controller::with_program(points, Ok(None), cycle) }
    }

    /// The program runs: there is one and no error has stopped it.
    pub fn running(&self) -> bool {
        !matches!(self.logic, Logic::None) && self.error.is_none()
    }

    /// Something runs in the PLC: a program, or a PLC outside the simulation.
    pub fn has_program(&self) -> bool {
        !matches!(self.logic, Logic::None)
    }

    /// The PLC is outside the simulation.
    pub fn is_linked(&self) -> bool {
        matches!(self.logic, Logic::Linked)
    }

    /// Why the PLC is stopped.
    pub fn error(&self) -> Option<&PlcError> {
        self.error.as_ref()
    }

    /// Cycles so far.
    pub fn scans(&self) -> u64 {
        self.scans
    }

    /// Cycle time, s.
    pub fn cycle(&self) -> f64 {
        self.cycle
    }

    /// The value of a point after the last cycle.
    pub fn value(&self, point: usize) -> Value {
        self.values[point]
    }

    pub fn forced(&self, point: usize) -> Option<Value> {
        self.forced[point]
    }

    pub(super) fn next_scan(&self) -> Option<f64> {
        self.running().then_some(self.next)
    }

    /// The voltage an output gives now; 0: it is off.
    pub(super) fn drive(&self, points: &[Point], point: usize) -> f64 {
        points[point].volts(self.values[point])
    }

    fn output(&self, points: &[Point], point: usize) -> Value {
        let ty = points[point].ty;
        self.forced[point].unwrap_or_else(|| if self.running() { self.outputs[point].cast(ty) } else { Value::zero(ty) })
    }

    /// Sets the outputs from the program and what is forced. True if one changed.
    fn write(&mut self, points: &[Point]) -> bool {
        let mut changed = false;
        for i in (0..points.len()).filter(|&i| !points[i].input) {
            let value = self.output(points, i);
            changed |= value != self.values[i];
            self.values[i] = value;
        }
        changed
    }

    /// The first half of a cycle at the time `now`: the inputs are read (`inputs`: what
    /// each point measures) and forced; the values the program gets.
    pub(super) fn begin(&mut self, points: &[Point], inputs: &[Value], now: f64) -> ScanRequest {
        self.next = if self.next + self.cycle > now { self.next + self.cycle } else { now + self.cycle };
        self.scans += 1;
        for i in (0..points.len()).filter(|&i| points[i].input) {
            self.values[i] = self.forced[i].unwrap_or(inputs[i]);
        }
        ScanRequest { time: now, inputs: self.values.clone() }
    }

    /// The second half: what the program set, or why it stopped; the outputs are set.
    /// True if an output changed.
    pub(super) fn finish(&mut self, points: &[Point], outputs: Result<Vec<Value>, PlcError>) -> bool {
        match outputs {
            Ok(values) => {
                for (i, value) in values.into_iter().enumerate().take(points.len()) {
                    self.outputs[i] = value;
                }
            }
            Err(e) => self.error = Some(e),
        }
        self.write(points)
    }

    /// Stops the PLC with an error: its outputs go off unless forced. True if one changed.
    pub(super) fn stop(&mut self, points: &[Point], error: PlcError) -> bool {
        self.error = Some(error);
        self.write(points)
    }

    /// One cycle of a program that runs in the simulation. True if an output changed.
    pub(super) fn scan(&mut self, points: &[Point], inputs: &[Value], now: f64) -> bool {
        let request = self.begin(points, inputs, now);
        let outputs = match &mut self.logic {
            Logic::Program(program) => program.scan(&request.inputs, now),
            Logic::None => return self.write(points),
            Logic::Linked => Err(PlcError::new(openecraft_i18n::tr("No PLC is linked to the simulation"))),
        };
        self.finish(points, outputs)
    }

    /// Forces a point to a value, or lets it go. True if an output changed.
    pub(super) fn force(&mut self, points: &[Point], point: usize, value: Option<Value>) -> bool {
        self.forced[point] = value.map(|v| v.cast(points[point].ty));
        self.write(points)
    }

    fn program(&self) -> Option<&dyn PlcProgram> {
        match &self.logic {
            Logic::Program(p) => Some(p.as_ref()),
            _ => None,
        }
    }

    /// Writes a variable of the program; the program may write it again.
    pub(super) fn set(&mut self, slot: usize, value: Value) {
        if let Logic::Program(p) = &mut self.logic {
            p.set(slot, value);
        }
    }

    /// The value of a variable of the program.
    pub fn get(&self, slot: usize) -> Option<Value> {
        self.program()?.get(slot)
    }

    /// The variable of the program with a name or an address.
    pub fn find(&self, points: &[Point], name: &str) -> Option<Variable> {
        let (plain, key) = (name.trim(), st::address_key(name));
        if let Some(i) = points.iter().position(|p| p.name.eq_ignore_ascii_case(plain) || st::address_key(&p.address) == key) {
            return Some(Variable::Point(i));
        }
        let slot = self.program()?.find(name)?;
        Some(if slot < points.len() { Variable::Point(slot) } else { Variable::Slot(slot) })
    }

    /// The variables of the program after the points, as the watch table lists them.
    pub(super) fn variables(&self, points: usize) -> Vec<Watch> {
        self.program().map(|p| p.variables(points)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
