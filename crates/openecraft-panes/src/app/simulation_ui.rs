//! The simulation in the editor: the running simulation follows the project and the
//! clock, the page shows its state, reads the values under the pointer and operates
//! the devices clicked, the Simulation pane lists the devices and the scenarios of
//! the project, the timing diagram shows what happened and the PLC program pane holds
//! the program of the PLC with its variables. The rules are in
//! `openecraft_session::simulator` and `openecraft_core::simulation`.

use super::*;
use openecraft_canvas::simulation::rgb;
use openecraft_core::simulation::st::{Type, Value};
use openecraft_core::simulation::{live, motion, reports, scenario, trace};
use openecraft_session::simulator::{PlcChoice, Simulator};

/// The time spans the timing diagram offers, s; 0: everything since the start.
pub const SPANS: [f64; 4] = [0.0, 60.0, 10.0, 1.0];
/// Points of the screen per millimetre of the timing diagram.
pub const DIAGRAM_ZOOM: f32 = 4.0;

/// Example shown in the empty program of the PLC.
pub const PROGRAM_EXAMPLE: &str = "Lamp := Start AND NOT Stop;";
/// Cycle time shown for a PLC that has none set, ms.
pub const CYCLE_MS: u32 = 10;

/// Example shown in the empty steps of a scenario.
pub const STEPS_EXAMPLE: &str = "press -S1; wait 0.2; release -S1; expect -K1 on";

#[derive(Default)]
pub struct SimulationUi {
    pub sim: Simulator,
    /// To be started when the analysis of the project just opened is there.
    pub wanted: bool,
    /// Started in this session: the workspace restored at startup does not start it.
    pub started: bool,
    /// Where the beads that mark the currents are on their way; stands still while
    /// the simulation is paused.
    pub phase: f32,
    /// Index into `SPANS`.
    pub span: usize,
    pub edit: Option<Edit>,
    pub program: ProgramEdit,
    pub motion: Option<MotionEdit>,
    /// The PLC gateway programs the user allowed (`PlcAsk::key`).
    pub allowed: Vec<String>,
    /// A PLC gateway program the user is asked to allow.
    pub asking: Option<PlcAsk>,
}

/// A motion in the form of the pane.
pub struct MotionEdit {
    /// Its name in the project; none: a new one, or one made for a cylinder.
    pub original: Option<String>,
    pub name: String,
    pub forward: String,
    pub back: String,
    pub time: f64,
    pub returns: bool,
    pub switches: String,
    pub error: String,
}

impl MotionEdit {
    pub fn of(m: &openecraft_core::model::simulation::Motion, original: Option<String>) -> MotionEdit {
        MotionEdit {
            original,
            name: m.name.clone(),
            forward: m.forward.join(" "),
            back: m.back.join(" "),
            time: if m.time > 0.0 { m.time } else { motion::STROKE },
            returns: m.returns,
            switches: motion::switches_text(&m.switches),
            error: String::new(),
        }
    }
}

/// Example shown in the empty position switches of a motion.
pub const SWITCHES_EXAMPLE: &str = "-BG1 95-100, -BG2 0-5";

/// The program of the PLC in the editor of its pane.
#[derive(Default)]
pub struct ProgramEdit {
    pub text: String,
    pub cycle_ms: u32,
    /// What the project had when the text was taken from it.
    pub of: Option<(String, u32)>,
    /// What is wrong with the program of the project, as the analysis `checked` has it.
    pub problem: String,
    pub checked: u64,
}

/// The scenario in the form of the pane.
pub struct Edit {
    /// Its name in the project; none: a new one.
    pub original: Option<String>,
    pub name: String,
    pub description: String,
    pub steps: String,
    pub error: String,
}

/// What was clicked in the list of scenarios.
pub enum Chosen {
    Play(String),
    Edit(usize),
    Delete(String),
    New,
}

/// The key of the editor's storage with the PLC of the simulation: of the computer, not of the project.
pub const PLC_KEY: &str = "simulation_plc";

/// The PLC of the simulation as the editor stores it: the choice and the gateway programs the user allowed.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StoredPlc {
    pub choice: PlcChoice,
    pub allowed: Vec<String>,
}

/// What follows when the user allows a PLC gateway program.
#[derive(Clone, Debug, PartialEq)]
pub enum PlcThen {
    Start,
    Play(String),
}

/// A PLC gateway program the user is asked to allow.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcAsk {
    /// Name of the gateway and the program it starts: asked again when either changes.
    pub key: String,
    pub starts: String,
    pub then: PlcThen,
}

/// The program the chosen PLC starts, unless the user allowed it before.
pub fn plc_to_allow(plugins: &openecraft_api::Plugins, st: &SimulationUi, then: PlcThen) -> Option<PlcAsk> {
    let b = plugins.plc_backend(st.sim.plc.name())?;
    let starts = b.starts.clone()?;
    let key = format!("{}\n{}", b.name, starts);
    (!st.allowed.contains(&key)).then_some(PlcAsk { key, starts, then })
}

/// The window that asks the user to allow a PLC gateway program: true when allowed, false when not.
pub fn plc_ask_window(ask: &PlcAsk, ctx: &egui::Context) -> Option<bool> {
    let mut answer = None;
    egui::Window::new(tr("Start a PLC gateway?")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
        ui.label(tr("The simulation is to start this program to reach a PLC outside it:"));
        ui.monospace(&ask.starts);
        ui.label(tr("It runs with your rights and may reach machines on the network. Start it only if you trust its plugin."));
        ui.horizontal(|ui| {
            if ui.button(tr("Start the program")).clicked() {
                answer = Some(true);
            }
            if ui.button(tr("Cancel")).clicked() {
                answer = Some(false);
            }
        });
    });
    answer
}

/// The PLC card of the Simulation pane: the PLC the simulation runs with, its settings and what it does. True when
/// the choice changed, so that a running simulation starts again with it.
pub fn plc_card(plugins: &openecraft_api::Plugins, sim: &mut Simulator, ui: &mut egui::Ui) -> bool {
    ui.label(RichText::new(tr("PLC")).strong());
    let backends: Vec<&openecraft_api::PlcBackend> = plugins.plc_backends().collect();
    let chosen = sim.plc.name().to_string();
    let title = |b: &openecraft_api::PlcBackend| openecraft_api::params::text(&b.title).to_string();
    let shown = backends.iter().find(|b| b.name == chosen).map_or(chosen.clone(), |b| title(b));
    let mut changed = false;
    egui::ComboBox::from_id_salt("simulation_plc").selected_text(shown).show_ui(ui, |ui| {
        for b in &backends {
            if ui.selectable_label(b.name == chosen, title(b)).clicked() && b.name != chosen {
                sim.plc.backend = if b.name == openecraft_api::builtin::simulation::STRUCTURED_TEXT { String::new() } else { b.name.clone() };
                sim.plc.args.clear();
                changed = true;
            }
        }
    });
    let Some(backend) = backends.iter().find(|b| b.name == sim.plc.name()) else {
        ui.colored_label(crate::style::error(), tr_fmt!("No PLC named {}", sim.plc.name()));
        return changed;
    };
    if backend.is_link() {
        for p in &backend.params {
            changed |= plc_param(ui, &mut sim.plc.args, p);
        }
        ui.horizontal_wrapped(|ui| {
            use openecraft_core::simulation::plc::Mode;
            for (mode, label, help) in [
                (Mode::Lockstep, tr("In step"), tr("Each cycle of the simulation is one cycle of the PLC: the simulation waits for it")),
                (Mode::Free, tr("On its own clock"), tr("The PLC runs on its own; the simulation follows the clock of the computer in real time")),
            ] {
                if ui.selectable_label(sim.plc.mode == mode, label).on_hover_text(help).clicked() && sim.plc.mode != mode {
                    sim.plc.mode = mode;
                    changed = true;
                }
            }
        });
    }
    if sim.running() {
        plc_status(ui, sim);
    }
    changed
}

/// A setting of a PLC gateway. True when it changed.
fn plc_param(ui: &mut egui::Ui, args: &mut Map<String, serde_json::Value>, p: &openecraft_core::params::Param) -> bool {
    use openecraft_core::params::Kind;
    let name = p.name.to_string();
    let mut changed = false;
    ui.horizontal(|ui| {
        let label = ui.label(name.as_str());
        if !p.help.is_empty() {
            label.on_hover_text(openecraft_api::params::text(&p.help));
        }
        match p.kind {
            Kind::Bool => {
                let mut on = args.get(&name).and_then(serde_json::Value::as_bool).unwrap_or(false);
                if ui.checkbox(&mut on, "").changed() {
                    args.insert(name.clone(), on.into());
                    changed = true;
                }
            }
            Kind::Int | Kind::Num => {
                let mut n = args.get(&name).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
                let speed = if p.kind == Kind::Int { 1.0 } else { 0.1 };
                if ui.add(egui::DragValue::new(&mut n).speed(speed)).changed() {
                    let v = if p.kind == Kind::Int { serde_json::Value::from(n.round() as i64) } else { serde_json::Value::from(n) };
                    args.insert(name.clone(), v);
                    changed = true;
                }
            }
            _ => {
                let mut s = args.get(&name).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).unwrap_or_default();
                if ui.text_edit_singleline(&mut s).changed() {
                    let v = if p.kind == Kind::Str { Some(s.clone().into()) } else { serde_json::from_str(&s).ok() };
                    match v {
                        _ if s.is_empty() => args.remove(&name),
                        Some(v) => args.insert(name.clone(), v),
                        None => None,
                    };
                    changed = true;
                }
            }
        }
    });
    changed
}

/// What the PLC of the running simulation does: connecting, answering, waiting, stopped, names it does not know.
fn plc_status(ui: &mut egui::Ui, sim: &Simulator) {
    use openecraft_session::simulator::PlcStatus;
    let info = sim.plc_info();
    match &info.status {
        PlcStatus::Program => return,
        PlcStatus::Connecting => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Connecting to the PLC"));
            });
        }
        PlcStatus::Running => {
            let cycles = sim.with_run(|r| r.plc().scans()).unwrap_or(0);
            ui.colored_label(crate::style::ok(), tr_fmt!("The PLC answers: {} cycles, {} ms each", cycles, scenario::rounded(info.round_trip_ms)));
            if let Some(waiting) = info.waiting.filter(|w| *w >= 0.5) {
                ui.colored_label(crate::style::warning(), tr_fmt!("Waiting for the PLC for {} s", scenario::rounded(waiting)));
            } else if info.behind >= 0.05 {
                ui.weak(tr_fmt!("The simulation is {} ms behind the clock", scenario::rounded(info.behind * 1000.0)));
            }
            if info.mode == openecraft_core::simulation::plc::Mode::Free && sim.paused {
                ui.weak(tr("The PLC keeps running on its own while the simulation is paused."));
            }
        }
        PlcStatus::Stopped(message) => {
            ui.colored_label(crate::style::error(), tr_fmt!("The PLC stopped: {}", message));
        }
    }
    if !info.missing.is_empty() {
        ui.colored_label(crate::style::warning(), tr_fmt!("The PLC does not know: {}", info.missing.join(", ")));
    }
}

/// While a scenario plays with a PLC outside: how far it is, and Cancel. True when cancelled.
pub fn playing_row(ui: &mut egui::Ui, sim: &Simulator) -> bool {
    let Some((name, fraction)) = sim.playing() else { return false };
    let mut cancel = false;
    ui.horizontal(|ui| {
        ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).desired_width(120.0));
        ui.label(tr_fmt!("Playing {} with the PLC", name));
        cancel = ui.button(tr("Cancel")).clicked();
    });
    cancel
}

/// What the colours on the page mean.
pub fn legend(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        for (color, text) in [
            (live::LIVE, tr("Live")),
            (live::RETURN, tr("Return path")),
            (live::DEAD, tr("Dead")),
            (live::WORKING, tr("Working")),
            (live::ACTUATED, tr("Actuated")),
            (live::FAULT, tr("Fault")),
        ] {
            // One piece, so that a line never ends between the colour and its name.
            let ink = ui.visuals().text_color();
            let galley = ui.painter().layout_no_wrap(text.to_string(), egui::TextStyle::Body.resolve(ui.style()), ink);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0 + galley.size().x, galley.size().y.max(10.0)), egui::Sense::hover());
            let mark = egui::Rect::from_center_size(egui::pos2(rect.left() + 5.0, rect.center().y), egui::vec2(10.0, 10.0));
            ui.painter().rect_filled(mark, 2.0, rgb(color));
            ui.painter().galley(egui::pos2(rect.left() + 14.0, rect.top()), galley, ink);
        }
    });
}

/// What is wrong with the program of the PLC in the project.
pub fn program_problem(session: &Session, plugins: &openecraft_api::Plugins) -> String {
    let models: Vec<_> = plugins.device_models().cloned().collect();
    reports::program_issues(&session.prj, &session.analysis.netlist, &models).first().map(|i| i.message()).unwrap_or_default()
}

/// The program of the PLC (Structured Text) and, while the simulation runs, its inputs, outputs and variables to watch
/// and to set by hand. It changes only its own state and the simulation; it writes nothing into the project: it
/// answers whether the program typed is to be applied.
pub fn simulation_plc_pane(session: &Session, plugins: &openecraft_api::Plugins, st: &mut SimulationUi, ui: &mut egui::Ui) -> bool {
    let stored = (session.prj.simulation.program.clone(), session.prj.simulation.cycle_ms);
    let shown = (stored.0.clone(), if stored.1 == 0 { CYCLE_MS } else { stored.1 });
    let taken = st.program.of.as_ref() == Some(&stored);
    if !taken || st.program.checked != session.analysis.id {
        let problem = program_problem(session, plugins);
        let edit = &mut st.program;
        if !taken {
            (edit.text, edit.cycle_ms) = shown.clone();
            edit.of = Some(stored);
        }
        edit.problem = problem;
        edit.checked = session.analysis.id;
    }
    let (mut apply, mut discard, mut set) = (false, false, None);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let edit = &mut st.program;
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.weak(tr("Structured Text (IEC 61131-3): the inputs and outputs of the PLC by their name or address, timers, counters and edges declared between VAR and END_VAR."));
            ui.add(egui::TextEdit::multiline(&mut edit.text).code_editor().desired_rows(12).desired_width(f32::INFINITY).hint_text(PROGRAM_EXAMPLE));
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Cycle time"));
                ui.add(egui::DragValue::new(&mut edit.cycle_ms).range(1..=10_000).clamp_existing_to_range(false).suffix(" ms"));
                let changed = (edit.text.as_str(), edit.cycle_ms) != (shown.0.as_str(), shown.1);
                apply = ui.add_enabled(changed, egui::Button::new(tr("Apply"))).on_hover_text(tr("Writes the program into the project; a running simulation starts at rest with it")).clicked();
                discard = ui.add_enabled(changed, egui::Button::new(tr("Discard"))).clicked();
            });
            if st.sim.running() && st.sim.plc_info().status != openecraft_session::simulator::PlcStatus::Program {
                ui.weak(tr("A PLC outside the simulation runs it: the program shown here is not the one running."));
            }
            let run = st.sim.run();
            let plc = run.as_deref().map(|r| r.plc());
            match (plc, plc.and_then(|p| p.error())) {
                (_, Some(e)) => {
                    let text = match e.line {
                        Some(line) => tr_fmt!("The PLC stopped in line {}: {}", line, e.message),
                        None => tr_fmt!("The PLC stopped: {}", e.message),
                    };
                    ui.colored_label(crate::style::error(), text);
                }
                (Some(p), None) if p.running() => {
                    ui.colored_label(crate::style::ok(), tr_fmt!("The PLC runs: {} cycles of {} ms", p.scans(), scenario::rounded(p.cycle() * 1000.0)));
                }
                (Some(_), None) => {
                    ui.weak(tr("No program: the outputs are what is set by hand."));
                }
                (None, None) if !edit.problem.is_empty() => {
                    ui.colored_label(crate::style::error(), &edit.problem);
                }
                (None, None) => {
                    ui.weak(tr("Run the simulation to watch the inputs, outputs and variables of the PLC and to set them by hand."));
                }
            }
        });
        set = watch_card(ui, &st.sim);
    });
    if discard {
        st.program.of = None;
    }
    if let Some((variable, value)) = set {
        st.sim.set_variable(variable, value);
        ui.ctx().request_repaint();
    }
    apply && !discard
}

/// The inputs, outputs and variables of the running PLC; answers the one set or let go by hand.
fn watch_card(ui: &mut egui::Ui, sim: &openecraft_session::simulator::Simulator) -> Option<(openecraft_core::simulation::plc::Variable, Option<Value>)> {
    let rows = sim.watch();
    if rows.is_empty() {
        return None;
    }
    let mut set = None;
    ui.add_space(6.0);
    openecraft_ui::ui_kit::card(ui, |ui| {
        egui::ScrollArea::horizontal().id_salt("simulation_watch_scroll").auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("simulation_watch").striped(true).num_columns(5).spacing([10.0, 3.0]).show(ui, |ui| {
                for h in [tr("Variable"), tr("Address"), tr("Type"), tr("Value"), tr("Set by hand")] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for w in &rows {
                    ui.label(&w.name).on_hover_text(match w.input {
                        Some(true) => tr("Input of the PLC"),
                        Some(false) => tr("Output of the PLC"),
                        None => tr("Variable of the program"),
                    });
                    ui.label(&w.address);
                    ui.weak(w.type_name);
                    let value = if w.block.is_empty() { w.value.text() } else { w.block.clone() };
                    if w.forced {
                        ui.colored_label(rgb(live::ACTUATED), value).on_hover_text(tr("This value is set by hand"));
                    } else if w.ty == Type::Bool && w.value.truth() {
                        ui.colored_label(crate::style::ok(), value);
                    } else {
                        ui.label(value);
                    }
                    ui.horizontal(|ui| {
                        // What a function block holds is its own.
                        if !w.block.is_empty() {
                            return;
                        }
                        if w.ty == Type::Bool {
                            for value in [Value::Bool(true), Value::Bool(false)] {
                                if ui.selectable_label(w.forced && w.value == value, value.text()).clicked() {
                                    set = Some((w.variable, Some(value)));
                                }
                            }
                        } else {
                            let mut number = w.value.number();
                            if ui.add(egui::DragValue::new(&mut number).speed(if w.ty == Type::Int { 1.0 } else { 0.1 })).changed() {
                                set = Some((w.variable, Some(Value::Real(number))));
                            }
                        }
                        if w.forced && ui.small_button(tr("Let go")).on_hover_text(tr("The input reads its connection again, the output follows the program")).clicked() {
                            set = Some((w.variable, None));
                        }
                    });
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("An input or output stays as it is set until it is let go, also with a click on its symbol on the page; a variable of the program is written once."));
    });
    set
}

/// The timing diagram: a row for every device that changed its state and for every probe. It changes only its own
/// state and the probes of the simulation.
pub fn simulation_timing_pane(st: &mut SimulationUi, ui: &mut egui::Ui) {
    let Some(now) = st.sim.run().map(|r| r.time()) else {
        ui.weak(tr("Run the simulation to record its timing diagram."));
        return;
    };
    openecraft_ui::ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Time span"));
            let name = |span: f64| if span == 0.0 { tr("Everything").to_string() } else { tr_fmt!("Last {} s", span) };
            egui::ComboBox::from_id_salt("simulation_span").selected_text(name(SPANS[st.span])).show_ui(ui, |ui| {
                for (i, span) in SPANS.into_iter().enumerate() {
                    ui.selectable_value(&mut st.span, i, name(span));
                }
            });
            ui.label(tr_fmt!("Time: {} s", format!("{now:.2}")));
        });
    });
    let rec = st.sim.diagram();
    if rec.traces.is_empty() {
        ui.weak(tr("Nothing has changed yet. Operate a device, or Alt+click a wire or a symbol on the page to follow its voltage or current."));
        return;
    }
    let span = SPANS[st.span];
    let (from, to) = (if span > 0.0 { (now - span).max(0.0) } else { 0.0 }, now.max(1e-3));
    let mut removed = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let width = ui.available_width().max(200.0);
        let size = egui::vec2(width, trace::height(rec.traces.len()) * DIAGRAM_ZOOM);
        let (resp, painter) = ui.allocate_painter(size, egui::Sense::click());
        let pal = crate::editor::Palette::new(ui.visuals().dark_mode);
        let mut d = crate::editor::EguiDraw { painter: &painter, origin: resp.rect.min, zoom: DIAGRAM_ZOOM, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        trace::draw(&mut d, &rec, from, to, width / DIAGRAM_ZOOM);
        // The name of a probe takes it away.
        let probe = resp.hover_pos().and_then(|pos| {
            let (x, y) = ((pos.x - resp.rect.min.x) / DIAGRAM_ZOOM, (pos.y - resp.rect.min.y) / DIAGRAM_ZOOM);
            rec.traces.get((y / trace::ROW) as usize).filter(|t| x < trace::NAMES && !t.signal.digital()).map(|t| t.signal)
        });
        if probe.is_some() && resp.clicked() {
            removed = probe;
        } else if probe.is_some() {
            resp.on_hover_text(tr("Click to take this probe away"));
        }
    });
    if let Some(signal) = removed {
        st.sim.remove_probe(signal);
    }
}
