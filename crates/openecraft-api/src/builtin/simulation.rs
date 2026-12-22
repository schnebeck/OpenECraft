//! Simulation: the scenarios of the project, a simulation played from steps, the
//! devices of the circuit, the check of the scenarios, the reports and the exports
//! (pages with the live state, the timing diagram, the recorded values) and the
//! program of the PLC. The circuit is built with the device models of all plugins of
//! the host.

use super::{add_ctx_commands, info, CtxSpec};
use crate::params::{optional, optional_values, param, Args, Kind, Param};
use crate::{Info, Plugin, Registry};
use openecraft_core::analysis::Analysis;
use openecraft_core::ext::{Export, PlcBackend, PlcKind, PlcLinkFn};
use openecraft_core::model::simulation::{Motion, Scenario, Step};
use openecraft_core::model::Project;
use openecraft_core::netlist::Netlist;
use openecraft_core::simulation::models::{self, Model};
use openecraft_core::simulation::plc::{Mode, PlcError, PlcLink, PlcProgram, PlcSetup, StProgram};
use openecraft_core::simulation::scenario::{self, Failure, Outcome, Played};
use openecraft_core::simulation::trace::Recorder;
use openecraft_core::simulation::{motion, reports, snapshot, Circuit, Drive, Run};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Map, Value};
use std::sync::{Arc, RwLock};

/// The device models of the enabled plugins of a host, kept current by `Plugins`.
pub type Models = Arc<RwLock<ModelSet>>;

/// The models a host set and how often it set them: the generation is the identity of the models for the queries.
/// Beside them the PLCs of the plugins, and whether a command may link one outside the simulation.
#[derive(Default)]
pub struct ModelSet {
    pub generation: u64,
    pub list: Vec<Model>,
    pub plc_backends: Vec<PlcBackend>,
    /// The PLCs outside the simulation `simulate` may link (`*`: all): the command line's; the editor runs those
    /// beside its window instead, never in a command.
    pub links: Vec<String>,
}

impl ModelSet {
    /// Replaces the models; the generation counts up even when the new ones look like the old.
    pub fn set(&mut self, list: Vec<Model>) {
        self.generation += 1;
        self.list = list;
    }
}

pub struct Simulation {
    models: Models,
}

impl Simulation {
    pub fn new(models: Models) -> Simulation {
        Simulation { models }
    }
}

/// The models of the host; the built-in ones while it has set none.
fn current(models: &Models) -> Vec<Model> {
    let set = models.read().map(|m| m.list.clone()).unwrap_or_default();
    if set.is_empty() { models::builtin() } else { set }
}

/// A number that differs when the host set other models: its generation (the built-in fallback has
/// none of its own, so it stays the same until the host sets models).
fn models_stamp(models: &Models) -> u64 {
    models.read().map_or(0, |m| m.generation)
}

/// A report of the simulation: a table of the project, its netlist and the models. It declares that it reads the
/// pages and the rest of the project, the netlist and the models ([`models_stamp`]), so its table is kept until
/// one of them changes.
fn report(reg: &mut Registry, models: &Models, name: &str, title: &'static str, table: fn(&Project, &Netlist, &[Model]) -> openecraft_core::table::Table) {
    use openecraft_core::report_queries::Area;
    let m = models.clone();
    reg.report(name, title, move |prj, an| Ok(table(prj, &an.netlist, &current(&m))));
    let (m, stamp) = (models.clone(), models.clone());
    reg.reads(&[Area::Pages, Area::Rest, Area::Netlist], Some(Arc::new(move || models_stamp(&stamp))), move |rd| Ok(table(&rd.view(&[Area::Pages, Area::Rest]), rd.netlist(), &current(&m))));
}

pub const STEPS: &str = tr_const!("Steps separated by ; or line breaks: press <tag>, release <tag>, set <tag> on|off, wait <seconds>, expect <tag> on|off|works|idle, expect <tag> voltage|current|power >|< <value>; for a variable of the PLC (name or address) also set <variable> on|off|<number>, free <variable>, expect <variable> on|off, expect <variable> =|>|< <number>; fault <tag> short|open|earth, repair <tag>, expect <tag> forward|reverse; for a motion (its name) set <motion> on|off|<percent>, expect <motion> on|off|forward|reverse, expect <motion> =|>|< <percent>");

const SIMULATE: &[Param] = &[optional("scenario", Kind::Str, tr_const!("Name of a scenario of the project to play")), optional("steps", Kind::Str, STEPS)];
const PLC: &[Param] = &[
    optional("plc", Kind::Str, tr_const!("The PLC to run with (list_plc_backends): the built-in program of the project, or a PLC outside the simulation through a PLC gateway of a plugin")),
    optional("plc_args", Kind::Object, tr_const!("The settings of the PLC (list_plc_backends), e.g. its AMS Net ID")),
    optional_values("plc_mode", tr_const!("How a PLC outside the simulation keeps time: lockstep (each cycle of the simulation is one of the PLC; the default) or free (it runs on its own clock, the simulation follows the clock of the computer)"), &["lockstep", "free"]),
    optional("all_scenarios", Kind::Bool, tr_const!("Plays every scenario of the project; passed is false when one fails")),
];

/// The name of the built-in PLC backend: the program of the project in Structured Text.
pub const STRUCTURED_TEXT: &str = "structured_text";
const PAGE: Param = param("page", Kind::Str, tr_const!("Page name as shown by list_pages"));
const PAGES: Param = optional("pages", Kind::Str, tr_const!("Pages: names and ranges, e.g. 1-3, 5 (default: all pages)"));

impl Plugin for Simulation {
    fn info(&self) -> Info {
        info("simulation", tr_const!("Simulation"), tr_const!("The circuits simulated: buttons, relays, lamps and motors with their voltages and currents, scenarios with expectations"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        for model in models::builtin() {
            reg.device_model(model);
        }
        reg.plc_backend(structured_text());
        add_ctx_commands(reg, CTX_COMMANDS)?;
        let m = self.models.clone();
        reg.command_ctx(
            "simulate",
            tr_const!("Simulates the circuits of the project: plays a scenario or steps on the circuit at rest and returns what the expectations found and the state after the last step (devices with voltage, current and power, potentials, events)"),
            [SIMULATE, PLC].concat(),
            move |c, a| simulate(c.project(), a, &m),
        );
        let m = self.models.clone();
        reg.command_ctx("list_plc_backends", tr_const!("Lists the PLCs the simulation can run with: the built-in program and the PLC gateways of plugins, with their settings"), vec![], move |_, _| Ok(plc_backends_json(&m)));
        reg.without_project();
        let m = self.models.clone();
        reg.command_ctx("list_simulation_devices", tr_const!("Lists the devices of the simulated circuit: what moves them, whether they can be operated by hand, and the values assumed without data"), vec![], move |c, _| {
            Ok(devices(&circuit(c.project(), &current(&m))))
        });
        let m = self.models.clone();
        reg.check("simulation_scenarios", tr_const!("Simulation scenarios"), move |prj, an| Ok(reports::scenario_issues(prj, &an.netlist, &current(&m))));
        let m = self.models.clone();
        reg.check("simulation_program", tr_const!("PLC program of the simulation"), move |prj, an| Ok(reports::program_issues(prj, &an.netlist, &current(&m))));
        let m = self.models.clone();
        reg.check("simulation_motions", tr_const!("Motions of the simulation"), move |prj, an| Ok(reports::motion_issues(prj, &an.netlist, &current(&m))));
        let m = &self.models;
        report(reg, m, "simulation_operating_point", tr_const!("Simulation: voltages and currents"), reports::operating_point);
        report(reg, m, "simulation_assumptions", tr_const!("Simulation: assumed values"), reports::assumptions);
        report(reg, m, "simulation_scenarios", tr_const!("Simulation: scenarios"), reports::scenarios);
        report(reg, m, "simulation_voltage_drop", tr_const!("Simulation: voltage drop of the cables"), reports::voltage_drop);
        report(reg, m, "simulation_pressures", tr_const!("Simulation: pressures and flows"), reports::pressures);
        self.exporters(reg);
        Ok(())
    }
}

impl Simulation {
    /// The exports show the circuit after a scenario or steps, at rest without.
    fn exporters(&self, reg: &mut Registry) {
        let with = |first: Param| [&[first][..], SIMULATE].concat();
        let m = self.models.clone();
        reg.exporter_with("simulation_svg", tr_const!("Simulation: page in the simulated state (SVG)"), "svg", false, with(PAGE), move |prj, an, a| {
            let name = a.req("page");
            let page = openecraft_core::page_select::find_page(prj, name)?.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page named {}", name)))?;
            let (run, _) = recorded(prj, an, a, &current(&m))?;
            Ok(Export::Text(snapshot::page_svg(&run, prj, an, page)))
        });
        let m = self.models.clone();
        reg.exporter_with("simulation_pdf", tr_const!("Simulation: pages in the simulated state (PDF)"), "pdf", false, with(PAGES), move |prj, an, a| {
            let pages = openecraft_core::page_select::parse(prj, a.str("pages").unwrap_or_default())?;
            let (run, _) = recorded(prj, an, a, &current(&m))?;
            Ok(Export::Text(openecraft_formats::simulation::pages_pdf(&run, prj, an, &pages)))
        });
        let m = self.models.clone();
        reg.exporter_with("simulation_timing", tr_const!("Simulation: timing diagram (SVG)"), "svg", false, SIMULATE.to_vec(), move |prj, an, a| {
            let (run, rec) = recorded(prj, an, a, &current(&m))?;
            Ok(Export::Text(snapshot::timing_svg(&changed(rec), run.time())))
        });
        let m = self.models.clone();
        reg.exporter_with("simulation_traces", tr_const!("Simulation: recorded values (CSV)"), "csv", false, SIMULATE.to_vec(), move |prj, an, a| {
            let (run, rec) = recorded(prj, an, a, &current(&m))?;
            Ok(Export::Text(changed(rec).csv(run.time())))
        });
    }
}

/// The devices that changed their state: the rows worth showing.
fn changed(rec: Recorder) -> Recorder {
    Recorder { traces: rec.traces.into_iter().filter(|t| t.points.len() > 1).collect() }
}

/// The steps the parameters ask for: a scenario of the project or steps as text.
fn steps_of(prj: &Project, a: &Args) -> Result<Vec<Step>, String> {
    Ok(match (a.str("scenario"), a.str("steps")) {
        (Some(name), _) => prj.simulation.scenario(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No scenario named {}", name)))?.steps.clone(),
        (None, Some(text)) => scenario::parse(text)?,
        (None, None) => Vec::new(),
    })
}

/// Plays what the parameters ask for and records the states of the devices.
fn recorded(prj: &Project, an: &Analysis, a: &Args, models: &[Model]) -> Result<(Run, Recorder), String> {
    let steps = steps_of(prj, a)?;
    let mut rec: Option<Recorder> = None;
    let outcome = scenario::play_with(Circuit::build_with(prj, &an.netlist, models), &steps, &mut |run| match rec.as_mut() {
        Some(rec) => rec.sample(run),
        None => rec = Some(Recorder::states(run)),
    });
    Ok((outcome.run, rec.unwrap_or_default()))
}

/// The commands of the area, run through a [`Ctx`](crate::Ctx): those that read take `ctx.project()`, the
/// others change the project in one `Ctx::edit`, so each is one named step of typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec { name: "list_simulation_scenarios", help: tr_const!("Lists the simulation scenarios of the project with their steps"), params: &[], run: |c, a| list_scenarios(c.project(), a) },
    CtxSpec {
        name: "set_simulation_scenario",
        help: tr_const!("Creates or changes a simulation scenario: steps that operate devices, let time pass and say what is expected; the project check plays the scenarios and reports what they did not expect"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the scenario")),
            optional("steps", Kind::Str, STEPS),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("new_name", Kind::Str, tr_const!("New name")),
        ],
        run: |c, a| c.edit(|prj| set_scenario(prj, a)),
    },
    CtxSpec { name: "delete_simulation_scenario", help: tr_const!("Deletes a simulation scenario"), params: &[param("name", Kind::Str, tr_const!("Name of the scenario"))], run: |c, a| c.edit(|prj| delete_scenario(prj, a)) },
    CtxSpec {
        name: "get_plc_program",
        help: tr_const!("Returns the program the PLC runs in the simulation (Structured Text), its cycle time, the inputs and outputs it can name and what is wrong with it"),
        params: &[],
        run: |c, a| get_program(c.project(), a),
    },
    CtxSpec {
        name: "set_plc_program",
        help: tr_const!("Sets the program the PLC runs in the simulation: Structured Text (IEC 61131-3) with the inputs and outputs of the project by name or address, timers, counters and edges; an empty program leaves the outputs to what is forced. Returns what is wrong with it"),
        params: &[optional("program", Kind::Str, tr_const!("The program as Structured Text")), optional("cycle_ms", Kind::Num, tr_const!("Cycle time in ms (default: 10)"))],
        run: |c, a| c.edit(|prj| set_program(prj, a)),
    },
    CtxSpec {
        name: "set_simulation_options",
        help: tr_const!("Sets the options of the simulation: whether the contacts bounce when they close. Returns the options"),
        params: &[optional("contact_bounce", Kind::Bool, tr_const!("Contacts bounce when they close"))],
        run: |c, a| c.edit(|prj| set_options(prj, a)),
    },
    CtxSpec {
        name: "list_simulation_motions",
        help: tr_const!("Lists what the circuit moves in the simulation: the motions of the project and those made for the cylinders of the fluid plan, with the devices that move them and their position switches"),
        params: &[],
        run: |c, a| list_motions(c.project(), a),
    },
    CtxSpec {
        name: "set_simulation_motion",
        help: tr_const!("Creates or changes a motion of the simulation: something the circuit moves (a cylinder, a slide, a part on a conveyor, a level), the devices that move it and the position switches actuated on a part of the way; a motion with the tag of a cylinder replaces the one made for it"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the motion")),
            optional("forward", Kind::Str, tr_const!("Tags of the devices that move it forward while they are on or work, separated by spaces; a motor that turns in reverse moves it back")),
            optional("back", Kind::Str, tr_const!("Tags of the devices that move it back")),
            optional("returns", Kind::Bool, tr_const!("It goes back by itself while nothing moves it forward")),
            optional("time", Kind::Num, tr_const!("Seconds for the whole way (default: 1)")),
            optional("switches", Kind::Str, tr_const!("Position switches: tag and the part of the way in percent, e.g. -BG1 95-100, -BG2 0-5")),
            optional("new_name", Kind::Str, tr_const!("New name")),
        ],
        run: |c, a| c.edit(|prj| set_motion(prj, a)),
    },
    CtxSpec { name: "delete_simulation_motion", help: tr_const!("Deletes a motion of the simulation"), params: &[param("name", Kind::Str, tr_const!("Name of the motion"))], run: |c, a| c.edit(|prj| delete_motion(prj, a)) },
];

fn motion_json(m: &Motion) -> Value {
    let switches: Vec<Value> = m.switches.iter().map(|s| json!({ "device": s.device, "from": round(s.from), "to": round(s.to) })).collect();
    json!({ "name": m.name, "forward": m.forward, "back": m.back, "returns": m.returns, "time": round(if m.time > 0.0 { m.time } else { motion::STROKE }), "switches": switches })
}

fn list_motions(prj: &Project, _: &Args) -> Result<Value, String> {
    let c = Circuit::build(prj, &Netlist::build(prj, true));
    let list: Vec<Value> = c
        .motions
        .iter()
        .map(|m| {
            let mut v = motion_json(&motion::stored(prj, &c, m));
            v["derived"] = m.derived.into();
            v
        })
        .collect();
    Ok(json!({ "motions": list }))
}

fn set_motion(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name").trim();
    if name.is_empty() {
        return Err(tr_fmt!("Missing parameter: {}", "name"));
    }
    let switches = a.str("switches").map(motion::parse_switches).transpose()?;
    let time = a.real("time");
    if time.is_some_and(|t| !(0.01..=3600.0).contains(&t)) {
        return Err(tr_fmt!("The time of a motion has to be between 0.01 and 3600 s"));
    }
    let list = &mut prj.simulation.motions;
    let new = a.str("new_name").map(str::trim).filter(|n| !n.is_empty() && *n != name);
    if let Some(new) = new.filter(|new| list.iter().any(|m| m.name == *new)) {
        return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("A motion named {} already exists", new)));
    }
    let i = list.iter().position(|m| m.name == name).unwrap_or_else(|| {
        list.push(Motion { name: name.into(), ..Default::default() });
        list.len() - 1
    });
    if let Some(tags) = a.str("forward") {
        openecraft_core::model::device_ref::set_texts(&mut list[i].forward, motion::tags(tags));
    }
    if let Some(tags) = a.str("back") {
        openecraft_core::model::device_ref::set_texts(&mut list[i].back, motion::tags(tags));
    }
    if let Some(returns) = a.value("returns").and_then(Value::as_bool) {
        list[i].returns = returns;
    }
    if let Some(time) = time {
        list[i].time = time;
    }
    if let Some(switches) = switches {
        list[i].switches = switches;
    }
    if let Some(new) = new {
        list[i].name = new.into();
    }
    Ok(motion_json(&list[i]))
}

fn delete_motion(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name");
    let list = &mut prj.simulation.motions;
    let i = list.iter().position(|m| m.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No motion named {}", name)))?;
    list.remove(i);
    Ok(json!({ "deleted": name }))
}

/// The program of the PLC with what it can name and what is wrong with it.
fn program_json(prj: &Project) -> Value {
    let run = Run::new(Circuit::build(prj, &Netlist::build(prj, true)));
    let points: Vec<Value> = run.circuit().points.iter().map(|p| json!({ "name": p.name, "address": p.address, "type": p.ty.name(), "input": p.input, "card": p.card })).collect();
    let mut v = json!({ "program": prj.simulation.program, "cycle_ms": round(run.plc().cycle() * 1000.0), "points": points, "ok": run.plc().error().is_none() });
    if let Some(e) = run.plc().error() {
        v["error"] = json!({ "line": e.line, "message": e.message });
    }
    v
}

fn get_program(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(program_json(prj))
}

fn set_options(prj: &mut Project, a: &Args) -> Result<Value, String> {
    if let Some(bounce) = a.value("contact_bounce").and_then(Value::as_bool) {
        prj.simulation.bounce = bounce;
    }
    Ok(json!({ "contact_bounce": prj.simulation.bounce }))
}

fn set_program(prj: &mut Project, a: &Args) -> Result<Value, String> {
    if let Some(program) = a.str("program") {
        prj.simulation.program = program.replace("\r\n", "\n").trim_end().to_string();
    }
    if let Some(ms) = a.num("cycle_ms") {
        if !(1.0..=10_000.0).contains(&ms) {
            return Err(tr_fmt!("The cycle time has to be between 1 and 10000 ms"));
        }
        prj.simulation.cycle_ms = ms.round() as u32;
    }
    Ok(program_json(prj))
}

fn scenario_json(s: &Scenario) -> Value {
    json!({ "name": s.name, "description": s.description, "steps": s.steps.iter().map(scenario::step_text).collect::<Vec<_>>() })
}

fn list_scenarios(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(json!({ "scenarios": prj.simulation.scenarios.iter().map(scenario_json).collect::<Vec<_>>() }))
}

fn set_scenario(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name").trim();
    if name.is_empty() {
        return Err(tr_fmt!("Missing parameter: {}", "name"));
    }
    let list = &mut prj.simulation.scenarios;
    let i = list.iter().position(|s| s.name == name).unwrap_or_else(|| {
        list.push(Scenario { name: name.into(), ..Default::default() });
        list.len() - 1
    });
    if let Some(steps) = a.str("steps") {
        list[i].steps = scenario::parse(steps)?;
    }
    if let Some(description) = a.str("description") {
        list[i].description = description.into();
    }
    if let Some(new) = a.str("new_name").map(str::trim).filter(|n| !n.is_empty() && *n != name) {
        if list.iter().any(|s| s.name == new) {
            return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("A scenario named {} already exists", new)));
        }
        list[i].name = new.into();
    }
    Ok(scenario_json(&list[i]))
}

fn delete_scenario(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let name = a.req("name");
    let list = &mut prj.simulation.scenarios;
    let i = list.iter().position(|s| s.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No scenario named {}", name)))?;
    list.remove(i);
    Ok(json!({ "deleted": name }))
}

/// The circuit of the project with the device models of a host.
pub fn circuit(prj: &Project, models: &[Model]) -> Circuit {
    Circuit::build_with(prj, &Netlist::build(prj, true), models)
}

fn simulate(prj: &Project, a: &Args, m: &Models) -> Result<Value, String> {
    let models = current(m);
    let plc = PlcChoice::of(m, a)?;
    if a.flag("all_scenarios") {
        let mut passed = true;
        let mut list = Vec::new();
        for s in &prj.simulation.scenarios {
            let (outcome, missing) = play(circuit(prj, &models), &s.steps, plc.as_ref())?;
            let ok = outcome.passed() && outcome.run.plc().error().is_none();
            passed &= ok;
            list.push(json!({ "name": s.name, "passed": ok, "steps": steps_json(&s.steps, &outcome.steps), "plc": linked_plc_json(&outcome.run, &missing) }));
        }
        return Ok(json!({ "passed": passed, "scenarios": list }));
    }
    let steps = steps_of(prj, a)?;
    let (outcome, missing) = play(circuit(prj, &models), &steps, plc.as_ref())?;
    let mut v = json!({ "passed": outcome.passed(), "steps": steps_json(&steps, &outcome.steps), "state": state_json(&outcome.run) });
    if plc.is_some() {
        v["passed"] = (outcome.passed() && outcome.run.plc().error().is_none()).into();
        v["plc"] = linked_plc_json(&outcome.run, &missing);
    }
    Ok(v)
}

/// The PLC `simulate` was asked to run with.
struct PlcChoice {
    backend: PlcBackend,
    args: Map<String, Value>,
    mode: Mode,
}

impl PlcChoice {
    fn of(m: &Models, a: &Args) -> Result<Option<PlcChoice>, String> {
        let Some(name) = a.str("plc") else { return Ok(None) };
        let (backend, links) = {
            let set = m.read().map_err(|_| tr("The plugins could not be read"))?;
            (set.plc_backends.iter().find(|b| b.name == name).cloned(), set.links.iter().any(|l| l == "*" || l == name))
        };
        let backend = backend.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No PLC named {}", name)))?;
        if backend.is_link() && !links {
            return Err(tr_fmt!("The PLC {} is outside the simulation: it runs from the Simulation control of the editor or the command line, not from a command here", name));
        }
        let args = a.value("plc_args").and_then(Value::as_object).cloned().unwrap_or_default();
        crate::params::check(&backend.params, &args)?;
        let mode = a.str("plc_mode").and_then(Mode::parse).unwrap_or_default();
        Ok(Some(PlcChoice { backend, args, mode }))
    }
}

/// The built-in PLC: the program of the project in Structured Text, run by the simulation.
pub fn structured_text() -> PlcBackend {
    let make = |setup: &PlcSetup, _: &Args| -> Result<Option<Box<dyn PlcProgram>>, PlcError> {
        Ok(StProgram::compile(&setup.points, &setup.program)?.map(|p| Box::new(p) as Box<dyn PlcProgram>))
    };
    PlcBackend { name: STRUCTURED_TEXT.into(), title: tr_const!("Built-in program").into(), params: Vec::new(), kind: PlcKind::Program(Arc::new(make)), starts: None }
}

/// Links a PLC outside the simulation and checks that it keeps time as the setup asks.
pub fn open_link(open: &PlcLinkFn, setup: &PlcSetup, args: &Map<String, Value>) -> Result<Box<dyn PlcLink>, PlcError> {
    let link = open(setup, &Args(args))?;
    if !link.modes().contains(&setup.mode) {
        let text = match setup.mode {
            Mode::Lockstep => tr("The PLC cannot run in lockstep with the simulation, only on its own clock"),
            Mode::Free => tr("The PLC cannot run on its own clock, only in lockstep with the simulation"),
        };
        return Err(PlcError::new(text));
    }
    Ok(link)
}

/// Plays the steps with the PLC asked for, the program of the project without; the names the PLC does not know.
fn play(circuit: Circuit, steps: &[Step], plc: Option<&PlcChoice>) -> Result<(Outcome, Vec<String>), String> {
    let Some(plc) = plc else { return Ok((scenario::play(circuit, steps), Vec::new())) };
    let setup = PlcSetup::of(&circuit, plc.mode);
    let unlinked = |_: &openecraft_core::simulation::plc::ScanRequest| Err(PlcError::new(tr("No PLC is linked to the simulation")));
    match &plc.backend.kind {
        PlcKind::Program(make) => {
            let run = Run::with_program(circuit, make(&setup, &Args(&plc.args)));
            Ok((scenario::play_on(run, steps, &mut unlinked.clone(), &mut |_| {}), Vec::new()))
        }
        PlcKind::Link(open) => {
            let mut link = open_link(open.as_ref(), &setup, &plc.args).map_err(|e| e.message)?;
            let missing = link.missing();
            let started = std::time::Instant::now();
            let outcome = scenario::play_on(
                Run::linked(circuit),
                steps,
                &mut |request| {
                    // A PLC on its own clock gets its cycles when the clock of the computer is there.
                    if plc.mode == Mode::Free {
                        let due = started + std::time::Duration::from_secs_f64(request.time.max(0.0));
                        std::thread::sleep(due.saturating_duration_since(std::time::Instant::now()));
                    }
                    link.scan(request)
                },
                &mut |_| {},
            );
            Ok((outcome, missing))
        }
    }
}

/// What the PLC did: its cycles, the names it does not know and why it stopped.
fn linked_plc_json(run: &Run, missing: &[String]) -> Value {
    let plc = run.plc();
    let mut v = json!({ "cycles": plc.scans(), "missing": missing });
    if let Some(e) = plc.error() {
        v["error"] = json!({ "line": e.line, "message": e.message });
    }
    v
}

fn plc_backends_json(m: &Models) -> Value {
    let list = m.read().map(|set| set.plc_backends.clone()).unwrap_or_default();
    let list: Vec<Value> = list
        .iter()
        .map(|b| json!({ "name": b.name, "title": crate::params::text(&b.title), "kind": if b.is_link() { "link" } else { "program" }, "params": b.params }))
        .collect();
    json!({ "plc_backends": list })
}

/// Four decimals are enough for volts, amperes, watts and seconds.
fn round(v: f64) -> f64 {
    let r = (v * 10_000.0).round() / 10_000.0;
    if r == 0.0 { 0.0 } else { r }
}

/// The steps with the time they ended at and what they found: `error` for a device
/// that is unknown or cannot be operated, `found` for a value other than expected.
pub fn steps_json(steps: &[Step], played: &[Played]) -> Value {
    steps
        .iter()
        .zip(played)
        .map(|(step, p)| {
            let mut v = json!({ "step": scenario::step_text(step), "time": round(p.time), "passed": p.failure.is_none() });
            match p.failure {
                Some(Failure::Unknown) => v["error"] = "unknown_device".into(),
                Some(Failure::Fixed) => v["error"] = "not_operable".into(),
                Some(Failure::Value(found)) => v["found"] = round(found).into(),
                Some(Failure::State) | None => {}
            }
            v
        })
        .collect()
}

fn operable(drive: Drive) -> bool {
    !matches!(drive, Drive::None | Drive::Coil)
}

/// The devices of a circuit and the values it assumes.
pub fn devices(c: &Circuit) -> Value {
    let list: Vec<Value> = c
        .devices
        .iter()
        .filter(|d| !d.tag.is_empty())
        .map(|d| {
            let functions: Vec<&str> = d.elements.iter().map(|&e| c.elements[e].kind.title()).collect();
            json!({ "tag": d.tag, "drive": d.drive, "operable": operable(d.drive), "latching": d.latching, "functions": functions })
        })
        .collect();
    let assumed: Vec<Value> = c.assumptions.iter().map(|a| json!({ "device": a.device, "what": a.what.name(), "value": round(a.value), "unit": a.what.unit() })).collect();
    json!({ "devices": list, "assumptions": assumed })
}

/// The state of a running simulation: its devices with what is measured at them, the
/// voltages of the potentials and the changes of state so far.
pub fn state_json(run: &Run) -> Value {
    let c = run.circuit();
    let devices: Vec<Value> = c
        .devices
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.tag.is_empty())
        .map(|(i, d)| {
            let mut device = json!({
                "tag": d.tag,
                "on": run.is_on(i),
                "works": run.device_works(i),
                "voltage": round(run.device_voltage(i)),
                "current": round(run.device_current(i)),
                "power": round(run.device_power(i)),
            });
            if let Some(fault) = run.fault(i) {
                device["fault"] = json!(scenario::fault_name(fault));
            }
            if let Some(forward) = run.device_rotation(i) {
                device["turns"] = json!(if forward { "forward" } else { "reverse" });
            }
            // A motor: its speed in percent of the one it runs at.
            if let Some(machine) = d.elements.iter().find_map(|&e| c.machine(e)) {
                device["speed"] = round(run.speed(machine) * 100.0).into();
            }
            device
        })
        .collect();
    let potentials: Vec<Value> = c
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.named)
        .map(|(i, n)| {
            let v = run.voltage(i);
            json!({ "name": n.name, "voltage": round(v.abs()), "angle": round(v.angle()), "alternating": run.alternating(i), "fed": run.fed(i) })
        })
        .collect();
    let events: Vec<Value> = run.events().iter().map(|e| json!({ "time": round(e.time), "device": c.devices[e.device].tag, "on": e.on })).collect();
    let mut state = json!({ "time": round(run.time()), "devices": devices, "potentials": potentials, "events": events });
    if !c.points.is_empty() {
        state["plc"] = plc_json(run);
    }
    if !c.motions.is_empty() {
        let moves = |m: usize| match run.direction(m) {
            1 => "forward",
            -1 => "back",
            _ => "rest",
        };
        state["motions"] = c.motions.iter().enumerate().map(|(m, motion)| json!({ "name": motion.name, "position": round(run.position(m) * 100.0), "moves": moves(m) })).collect();
    }
    if !c.leads.is_empty() {
        let core = |(i, l): (usize, &openecraft_core::simulation::leads::Lead)| json!({ "cable": l.cable, "core": l.core, "current": round(run.lead_current(i).abs()), "voltage_drop": round(run.lead_drop(i).0) });
        state["cables"] = c.leads.iter().enumerate().map(core).collect();
    }
    if !c.fluid.is_empty() {
        let fluid = run.fluid();
        state["hoses"] = c.fluid.lines.iter().enumerate().map(|(i, l)| json!({ "name": l.name, "pressure": round(fluid.pressure[i]), "flow": round(fluid.flow[i]) })).collect();
        state["cylinders"] = c.fluid.cylinders.iter().enumerate().map(|(i, cylinder)| json!({ "tag": cylinder.tag, "speed": round(fluid.speed[i]) })).collect();
    }
    if !run.trips().is_empty() {
        state["trips"] = run.trips().iter().map(|t| json!({ "time": round(t.time), "device": c.devices[t.device].tag, "current": round(t.current) })).collect();
    }
    if !run.shorts().is_empty() {
        let short = |s: &openecraft_core::simulation::Short| {
            let mut v = json!({ "time": round(s.time), "between": [c.nodes[s.nodes.0].name, c.nodes[s.nodes.1].name], "through": s.through(c), "present": run.shorted().iter().any(|o| o.key() == s.key()) });
            if let Some(e) = s.source {
                v["source"] = c.elements[e].tag.clone().into();
            }
            v
        };
        state["shorts"] = run.shorts().iter().map(short).collect();
    }
    state
}

/// The PLC of a running simulation: whether its program runs and its variables.
fn plc_json(run: &Run) -> Value {
    let variables: Vec<Value> = run
        .watch()
        .into_iter()
        .map(|w| {
            let value = match w.value {
                openecraft_core::simulation::st::Value::Bool(b) => json!(b),
                other => json!(round(other.number())),
            };
            let mut v = json!({ "name": w.name, "type": w.type_name, "value": value });
            if !w.address.is_empty() {
                v["address"] = w.address.into();
            }
            if let Some(input) = w.input {
                v["io"] = if input { "input" } else { "output" }.into();
                v["forced"] = w.forced.into();
            }
            if !w.block.is_empty() {
                v["block"] = w.block.into();
            }
            v
        })
        .collect();
    let plc = run.plc();
    let mut v = json!({ "running": plc.running(), "cycles": plc.scans(), "variables": variables });
    if let Some(e) = plc.error() {
        v["error"] = json!({ "line": e.line, "message": e.message });
    }
    v
}

#[cfg(test)]
mod tests;
