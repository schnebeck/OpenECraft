use super::*;
// uses of the module
use openecraft_core::model::simulation::Fault;
use openecraft_canvas::simulation::reading_ui;
use openecraft_core::simulation::st::Value;
use openecraft_core::simulation::{live, scenario};

/// The editor with the self-holding relay open and analysed.
fn app() -> (App, egui::Context) {
    opened(openecraft_core::sample::example("self_holding_relay").expect("example"))
}

/// The editor with a project open and analysed.
fn opened(prj: Project) -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(prj, None);
    analysed(&mut app);
    (app, ctx)
}

fn analysed(app: &mut App) {
    app.session.refresh(&app.plugins, false);
    while app.session.opening().is_some() {
        app.session.opening_shown();
        app.session.refresh(&app.plugins, false);
    }
}

fn symbol_at(app: &App, tag: &str) -> (usize, openecraft_core::geom::P) {
    let page = app.session.page;
    let s = app.session.prj.pages[page].symbols.iter().find(|s| s.tag.ends_with(tag)).expect("symbol");
    (page, s.pos)
}

fn on(app: &App, tag: &str) -> bool {
    app.simulation.sim.devices().into_iter().find(|d| d.tag.ends_with(tag)).expect("device").on
}

#[test]
fn the_simulation_starts_with_its_workspace_and_ends_when_it_is_left() {
    let (mut app, ctx) = app();
    assert_eq!(app.cmd_checked(Cmd::SimulationRun), Some(false));
    assert!(!app.cmd_enabled(Cmd::SimulationPause) && !app.cmd_enabled(Cmd::SimulationStep));
    app.run(&ctx, Cmd::SimulationRun);
    assert_eq!(app.workspace, Workspace::Simulation);
    assert!(app.simulation.sim.running());
    assert_eq!(app.cmd_checked(Cmd::SimulationRun), Some(true));
    assert_eq!(app.cmd_checked(Cmd::WorkspaceSimulation), Some(true));
    assert_eq!(app.ribbon.tab, crate::ribbon::TabId::Simulation);
    // The page cannot be edited while the simulation runs.
    assert!(!app.page_editable() && !app.cmd_enabled(Cmd::WireTool));
    app.run(&ctx, Cmd::SimulationRun);
    assert!(!app.simulation.sim.running() && app.page_editable());
    assert_eq!(app.workspace, Workspace::Simulation, "stopped to change the circuit and run again");
    app.run(&ctx, Cmd::SimulationRun);
    app.run(&ctx, Cmd::WorkspaceSchematic);
    assert!(!app.simulation.sim.running());
    app.run(&ctx, Cmd::WorkspaceSimulation);
    assert!(app.simulation.sim.running());
}

#[test]
fn a_click_on_the_page_operates_the_device_there() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::SimulationRun);
    let (page, start) = symbol_at(&app, "-S2");
    app.simulation_click(&ctx, page, start);
    app.simulation.sim.tick(0.1);
    assert!(on(&app, "-S2") && on(&app, "-K1"));
    app.simulation.sim.tick(0.5);
    assert!(!on(&app, "-S2") && on(&app, "-K1"), "released, the relay holds itself");
    // The coil of the relay is not operated by hand; a click beside everything does nothing.
    let (_, relay) = symbol_at(&app, "-K1");
    app.simulation_click(&ctx, page, relay);
    app.simulation_click(&ctx, page, openecraft_core::geom::p(-500.0, -500.0));
    app.simulation.sim.tick(0.5);
    assert!(on(&app, "-K1"));
    assert!(app.editor.selection.is_empty());
}

#[test]
fn pause_step_reset_and_speed_act_on_the_running_simulation() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::SimulationRun);
    let time = |app: &App| app.simulation.sim.run().expect("running").time();
    app.run(&ctx, Cmd::SimulationPause);
    assert_eq!(app.cmd_checked(Cmd::SimulationPause), Some(true));
    app.simulation.sim.tick(1.0);
    assert_eq!(time(&app), 0.0);
    app.run(&ctx, Cmd::SimulationStep);
    assert!(time(&app) > 0.0);
    let (page, start) = symbol_at(&app, "-S2");
    app.simulation_click(&ctx, page, start);
    assert!(on(&app, "-S2"));
    app.run(&ctx, Cmd::SimulationReset);
    assert!(!on(&app, "-S2") && time(&app) == 0.0);
    assert!(app.simulation.sim.paused, "a reset keeps the pause");
    app.run(&ctx, Cmd::SimulationPause);
    assert!(!app.simulation.sim.paused);
}

#[test]
fn the_page_is_drawn_live_and_the_pane_lists_devices_and_scenarios() {
    let (mut app, ctx) = app();
    let steps = scenario::parse("press -S2; wait 0.2; release -S2; wait 0.5; expect -K1 on").expect("steps");
    app.session.prj.test_edit().simulation.scenarios.push(openecraft_core::model::simulation::Scenario { name: "Start".into(), steps, ..Default::default() });
    app.run(&ctx, Cmd::SimulationRun);
    app.simulation_play("Start");
    assert!(on(&app, "-K1") && app.simulation.sim.paused);
    let page = app.session.page;
    app.simulation_on_page(page);
    assert!(app.editor.read_only && app.editor.live.as_ref().is_some_and(|l| !l.wires.is_empty() && !l.paths.is_empty()));
    let mut texts = Vec::new();
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 900.0))), ..Default::default() }, |ui| {
        app.simulation_pane(ui);
    });
    out.textures_delta.clear();
    for s in &out.shapes {
        if let egui::Shape::Text(t) = &s.shape {
            texts.push(t.galley.text().to_string());
        }
    }
    for expected in ["Start", "expect -K1 on", "Passed", "Scenarios"] {
        assert!(texts.iter().any(|t| t.contains(expected)), "{expected}: {texts:?}");
    }
    assert!(texts.iter().any(|t| t.ends_with("-K1")), "{texts:?}");
    app.simulation.sim.stop();
    app.simulation_on_page(page);
    assert!(app.editor.live.is_none());
}

#[test]
fn a_project_just_opened_is_simulated_as_soon_as_its_analysis_is_there() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(openecraft_core::sample::example("self_holding_relay").expect("example"), None);
    app.session.refresh(&app.plugins, false);
    assert!(app.session.opening().is_some(), "the analysis is built in the background");
    app.run(&ctx, Cmd::SimulationRun);
    app.simulation_frame(&ctx);
    assert!(!app.simulation.sim.running() && app.cmd_checked(Cmd::SimulationRun) == Some(true), "started, waiting for the circuit");
    while app.session.opening().is_some() {
        app.session.opening_shown();
        app.session.refresh(&app.plugins, false);
    }
    app.simulation_frame(&ctx);
    assert!(app.simulation.sim.running());
    assert!(on(&app, "-P2"), "the circuit is the one of the project");
    // Another project opened in the workspace of the simulation is simulated too.
    assert_eq!(app.workspace, Workspace::Simulation);
    app.replace_project(openecraft_core::sample::example("lamp_circuit").expect("example"), None);
    assert!(!app.simulation.sim.running() && app.cmd_checked(Cmd::SimulationRun) == Some(true));
    app.session.refresh(&app.plugins, false);
    while app.session.opening().is_some() {
        app.session.opening_shown();
        app.session.refresh(&app.plugins, false);
    }
    app.simulation_frame(&ctx);
    assert!(app.simulation.sim.running() && !app.simulation.sim.devices().is_empty());
    // In another workspace a project is opened without its simulation.
    app.run(&ctx, Cmd::WorkspaceSchematic);
    app.replace_project(openecraft_core::sample::example("self_holding_relay").expect("example"), None);
    assert_eq!(app.cmd_checked(Cmd::SimulationRun), Some(false));
}

#[test]
fn the_workspace_restored_at_startup_does_not_start_the_simulation() {
    // #713: the app was closed in the workspace of the simulation.
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.workspace = Workspace::Simulation;
    app.replace_project(openecraft_core::sample::example("self_holding_relay").expect("example"), None);
    analysed(&mut app);
    app.simulation_frame(&ctx);
    assert!(!app.simulation.sim.running());
    assert_eq!(app.cmd_checked(Cmd::SimulationRun), Some(false));
    app.run(&ctx, Cmd::SimulationRun);
    app.simulation_frame(&ctx);
    assert!(app.simulation.sim.running());
    assert_eq!(app.workspace, Workspace::Simulation);
}

/// The texts a pane draws.
fn drawn(ctx: &egui::Context, pane: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    drawn_in(ctx, 500.0, pane)
}

/// The texts a pane of this height shows.
fn drawn_in(ctx: &egui::Context, height: f32, mut pane: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, height))), ..Default::default() }, |ui| pane(ui));
    out.textures_delta.clear();
    out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect()
}

#[test]
fn an_alt_click_follows_a_value_in_the_timing_diagram() {
    let (mut app, ctx) = app();
    let texts = drawn(&ctx, |ui| simulation_timing_pane(&mut app.simulation, ui));
    assert!(texts.iter().any(|t| t.contains("Run the simulation")), "{texts:?}");
    app.run(&ctx, Cmd::SimulationRun);
    let texts = drawn(&ctx, |ui| simulation_timing_pane(&mut app.simulation, ui));
    assert!(texts.iter().any(|t| t.contains("Nothing has changed yet")), "{texts:?}");
    // A click changes states, an Alt+click puts a probe at the lamp.
    let (page, start) = symbol_at(&app, "-S2");
    app.simulation_click(&ctx, page, start);
    app.simulation.sim.tick(0.5);
    let (_, lamp) = symbol_at(&app, "-P1");
    ctx.input_mut(|i| i.modifiers.alt = true);
    app.simulation_click(&ctx, page, lamp);
    let rows = |app: &App| app.simulation.sim.diagram().traces.len();
    let with_probe = rows(&app);
    assert!(with_probe >= 3, "-S2, -K1 and the probe");
    let texts = drawn(&ctx, |ui| simulation_timing_pane(&mut app.simulation, ui));
    for expected in ["-S2", "-K1", "-P1"] {
        assert!(texts.iter().any(|t| t.contains(expected)), "{expected}: {texts:?}");
    }
    // The same click takes the probe away, a click beside everything measures nothing.
    app.simulation_click(&ctx, page, lamp);
    assert_eq!(rows(&app), with_probe - 1);
    app.simulation_click(&ctx, page, openecraft_core::geom::p(-500.0, -500.0));
    assert_eq!(rows(&app), with_probe - 1);
    ctx.input_mut(|i| i.modifiers.alt = false);
}

#[test]
fn the_running_simulation_is_exported_and_its_currents_move() {
    let (mut app, ctx) = app();
    assert!(!app.cmd_enabled(Cmd::SimulationExport));
    app.run(&ctx, Cmd::SimulationRun);
    assert!(app.cmd_enabled(Cmd::SimulationExport));
    let texts = drawn(&ctx, |ui| app.simulation_export_menu(ui));
    for expected in ["SVG", "PDF", "CSV"] {
        assert!(texts.iter().any(|t| t.contains(expected)), "{expected}: {texts:?}");
    }
    let page = app.session.page;
    app.simulation_on_page(page);
    assert!(app.editor.live_phase.is_some() && app.editor.live.as_ref().is_some_and(|l| !l.flows.is_empty()), "the lamp is lit at rest");
    let (_, lamp) = symbol_at(&app, "-P2");
    let id = app.editor.hit(&app.session.prj, page, lamp).expect("the lamp");
    let reading = app.simulation.sim.reading(&app.session.prj, &app.session.analysis, page, id).expect("a reading");
    assert!(reading.name.ends_with("-P2") && reading.current.is_some_and(|i| i > 0.0) && reading.works == Some(true));
}

#[test]
fn the_plc_program_is_written_in_its_pane_and_its_points_are_set_on_the_page() {
    let (mut app, ctx) = opened(openecraft_core::sample::demo_project());
    assert!(app.cmd_enabled(Cmd::SimulationPlc));
    let texts = drawn(&ctx, |ui| {
        simulation_plc_pane(&app.session, &app.plugins, &mut app.simulation, ui);
    });
    assert!(texts.iter().any(|t| t.contains("Run the simulation")), "{texts:?}");
    // Apply writes the program into the project; one that cannot be read says where.
    app.simulation.program.text = "Fault := Nothing;".into();
    app.simulation_apply_program(&ctx);
    assert_eq!(app.session.prj.simulation.program, "Fault := Nothing;");
    let texts = drawn(&ctx, |ui| {
        simulation_plc_pane(&app.session, &app.plugins, &mut app.simulation, ui);
    });
    assert!(texts.iter().any(|t| t.contains("NOTHING")), "{texts:?}");
    app.simulation.program.text = "Fault := Reset;".into();
    app.simulation.program.cycle_ms = 20;
    app.simulation_apply_program(&ctx);
    assert_eq!((app.session.prj.simulation.program.as_str(), app.session.prj.simulation.cycle_ms), ("Fault := Reset;", 20));
    analysed(&mut app);
    // The running PLC lists its inputs, outputs and variables.
    app.run(&ctx, Cmd::SimulationRun);
    app.simulation.sim.tick(0.1);
    let texts = drawn(&ctx, |ui| {
        simulation_plc_pane(&app.session, &app.plugins, &mut app.simulation, ui);
    });
    for expected in ["Part_present", "Fault", "I0.1", "BOOL", "The PLC runs", "20 ms"] {
        assert!(texts.iter().any(|t| t.contains(expected)), "{expected}: {texts:?}");
    }
    // A click on the output on the page sets it by hand and lights the lamp, the
    // next one lets it go.
    let c = app.simulation.sim.with_run(|r| r.circuit().clone()).unwrap();
    let fault = c.points.iter().position(|p| p.name == "Fault").unwrap();
    let (symbol, pin) = (c.points[fault].symbol, c.points[fault].pin);
    let prj = &app.session.prj;
    let (page, s) = prj.pages.iter().enumerate().find_map(|(i, p)| p.symbols.iter().find(|s| s.id == symbol).map(|s| (i, s))).expect("the symbol of the output");
    let at = prj.symbol(&s.sym).expect("its definition").pin_world(pin, s.pos, s.rot, s.mirror);
    let at = openecraft_core::geom::p(at.x + (s.pos.x - at.x) * 0.1, at.y + (s.pos.y - at.y) * 0.1);
    assert!(!on(&app, "-P2"));
    app.simulation_click(&ctx, page, at);
    assert!(on(&app, "-P2") && app.simulation.sim.watch()[fault].forced);
    app.simulation_click(&ctx, page, at);
    assert!(!on(&app, "-P2") && !app.simulation.sim.watch()[fault].forced);
    // The page shows an output that is on as working.
    app.simulation.sim.set_variable(openecraft_core::simulation::plc::Variable::Point(fault), Some(Value::Bool(true)));
    let live = app.simulation.sim.live(&app.session.prj, &app.session.analysis, page).expect("the live page");
    assert_eq!(live.symbols.get(&symbol), Some(&openecraft_core::render::Ink::Color(live::WORKING)));
}

#[test]
fn a_fault_is_shown_in_the_pane_and_its_short_circuit_and_the_tripped_breaker_are_reported() {
    let (mut app, ctx) = app();
    app.run(&ctx, Cmd::SimulationRun);
    let p2 = app.simulation.sim.devices().into_iter().find(|d| d.tag.ends_with("-K1")).expect("device");
    app.simulation.sim.set_fault(p2.device, Some(Fault::Short));
    let texts = drawn(&ctx, |ui| app.simulation_pane(ui));
    for expected in ["Short circuit", "Fault"] {
        assert!(texts.iter().any(|t| t == expected), "{expected}: {texts:?}");
    }
    let (page, id) = p2.place.expect("place");
    let reading = app.simulation.sim.reading(&app.session.prj, &app.session.analysis, page, id).expect("reading");
    let texts = drawn(&ctx, |ui| reading_ui(ui, &reading));
    assert!(texts.iter().any(|t| t == "Short circuit"), "{texts:?}");
    app.simulation.sim.tick(0.1);
    assert!(!on(&app, "-F1"));
    app.simulation.sim.paused = true;
    let before = app.messages.len();
    app.simulation_frame(&ctx);
    let told: Vec<&str> = app.messages[before..].iter().map(|m| m.text.as_str()).collect();
    assert!(told.len() == 2 && told[0].starts_with("Short circuit between ") && told[0].contains("-K1") && told[1].contains("-F1 has tripped at "), "{told:?}");
    let count = app.messages.len();
    app.simulation_frame(&ctx);
    assert_eq!(app.messages.len(), count, "told once");
}

#[test]
fn a_running_motor_shows_the_direction_it_turns_in() {
    let (mut app, ctx) = opened(openecraft_core::sample::demo_project());
    app.run(&ctx, Cmd::SimulationRun);
    let start = app.simulation.sim.devices().into_iter().find(|d| d.tag.ends_with("-S3")).expect("device").device;
    app.simulation.sim.operate(start, true);
    app.simulation.sim.tick(0.5);
    let texts = drawn(&ctx, |ui| app.simulation_pane(ui));
    assert!(texts.iter().any(|t| t == "Forward"), "{texts:?}");
}

#[test]
fn the_pane_lists_the_motions_and_its_form_stores_one_in_the_project() {
    let (mut app, ctx) = opened(openecraft_core::sample::example("pneumatic_press").expect("example"));
    app.run(&ctx, Cmd::SimulationRun);
    let texts = drawn_in(&ctx, 4000.0, |ui| app.simulation_pane(ui));
    assert!(texts.iter().any(|t| t == "Motions") && texts.iter().any(|t| t == "New motion"), "{texts:?}");
    let rows = app.simulation.sim.motions();
    assert!(rows.iter().all(|r| texts.contains(&r.name)), "{texts:?}");
    // The motion made for the press cylinder, slower, becomes one of the project.
    let model = app.simulation.sim.motion_model(&app.session.prj, 1).expect("model");
    app.simulation.motion = Some(MotionEdit::of(&model, None));
    let texts = drawn_in(&ctx, 4000.0, |ui| app.simulation_pane(ui));
    for expected in ["Moved forward by", "Moved back by", "Time for the way", "Position switches", "Save"] {
        assert!(texts.iter().any(|t| t == expected), "{expected}: {texts:?}");
    }
    app.simulation.motion.as_mut().expect("form").time = 3.0;
    app.simulation_motion_save();
    assert!(app.simulation.motion.is_none());
    let stored = app.session.prj.simulation.motion(&rows[1].name).expect("stored");
    assert!(stored.time == 3.0 && stored.returns && stored.switches.len() == 2 && stored.forward == model.forward, "{stored:?}");
    // A second one of that name is refused; what is wrong stays in the form.
    app.simulation.motion = Some(MotionEdit::of(&model, None));
    app.simulation_motion_save();
    assert!(app.simulation.motion.as_ref().is_some_and(|m| m.error.contains("already exists")));
    let form = app.simulation.motion.as_mut().expect("form");
    (form.original, form.switches) = (Some(model.name.clone()), "-BG2".into());
    app.simulation_motion_save();
    assert!(app.simulation.motion.as_ref().is_some_and(|m| m.error.contains("Cannot read the position switch")));
    assert_eq!(app.session.prj.simulation.motions.len(), 1);
}


#[test]
fn the_timing_and_plc_panes_draw_without_the_app_and_write_nothing() {
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let mut session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    session.refresh(&plugins, false);
    while session.opening().is_some() {
        session.opening_shown();
        session.refresh(&plugins, false);
    }
    let (before, rev) = (Project::clone(&session.prj), session.history.rev);
    let mut st = SimulationUi::default();
    let ctx = egui::Context::default();
    // Stopped: the timing diagram asks for a run, the program of the project is taken into the pane.
    let texts = drawn(&ctx, |ui| simulation_timing_pane(&mut st, ui));
    assert!(texts.iter().any(|t| t.contains("Run the simulation")), "{texts:?}");
    let mut apply = true;
    drawn(&ctx, |ui| apply = simulation_plc_pane(&session, &plugins, &mut st, ui));
    assert!(!apply);
    assert_eq!((st.program.text.as_str(), st.program.checked), (session.prj.simulation.program.as_str(), session.analysis.id));
    // Running: the PLC lists its variables, the diagram its rows once a value was set by hand.
    st.sim.start(&session.prj, &session.analysis, &plugins);
    st.sim.tick(0.1);
    let texts = drawn(&ctx, |ui| {
        apply = simulation_plc_pane(&session, &plugins, &mut st, ui);
    });
    assert!(!apply && texts.iter().any(|t| t == "Fault"), "{texts:?}");
    let fault = st.sim.watch().iter().position(|w| w.name == "Fault").expect("the output Fault");
    st.sim.set_variable(openecraft_core::simulation::plc::Variable::Point(fault), Some(Value::Bool(true)));
    st.sim.tick(0.1);
    let texts = drawn(&ctx, |ui| simulation_timing_pane(&mut st, ui));
    assert!(!texts.iter().any(|t| t.contains("Run the simulation")), "{texts:?}");
    assert_eq!((Project::clone(&session.prj), session.history.rev), (before, rev));
    session.commit(true);
    assert_eq!(session.history.rev, rev);
}

mod outside {
    //! A PLC outside the simulation in the editor, played by a plugin of the test whose PLC answers in 2 s.

    use super::*;
    use openecraft_api::{Info, Origin, PlcBackend, PlcKind, Plugin, Registry, Text};
    use openecraft_core::simulation::plc::{Mode, PlcError, PlcLink, PlcProgram, PlcSetup, ScanRequest, StProgram};
    use openecraft_session::simulator::PlcChoice;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct Slow(Option<StProgram>);

    impl PlcLink for Slow {
        fn modes(&self) -> Vec<Mode> {
            vec![Mode::Lockstep]
        }

        fn scan(&mut self, request: &ScanRequest) -> Result<Vec<Value>, PlcError> {
            std::thread::sleep(Duration::from_secs(2));
            self.0.as_mut().map_or(Ok(Vec::new()), |p| p.scan(&request.inputs, request.time))
        }
    }

    /// A plugin with a slow PLC; with `starts` it is a gateway that starts a program.
    struct Outside(Option<String>);

    impl Plugin for Outside {
        fn info(&self) -> Info {
            Info { id: "outside".into(), name: Text::Owned("Outside".into()), version: "1".into(), description: Text::Owned(String::new()) }
        }

        fn register(&self, reg: &mut Registry) -> Result<(), String> {
            let open = |setup: &PlcSetup, _: &openecraft_api::Args| -> Result<Box<dyn PlcLink>, PlcError> { Ok(Box::new(Slow(StProgram::compile(&setup.points, &setup.program)?))) };
            reg.plc_backend(PlcBackend { name: "slow_plc".into(), title: Text::Owned("Slow PLC".into()), params: Vec::new(), kind: PlcKind::Link(Arc::new(open)), starts: self.0.clone() });
            Ok(())
        }
    }

    fn conveyor(starts: Option<&str>) -> (App, egui::Context) {
        let (mut app, ctx) = opened(openecraft_core::sample::demo_project());
        app.plugins.add(&Outside(starts.map(str::to_string)), Origin::External("outside".into())).unwrap();
        app.simulation.sim.plc = PlcChoice { backend: "slow_plc".into(), ..Default::default() };
        (app, ctx)
    }

    fn fast<T>(what: &str, f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let t = f();
        assert!(start.elapsed() < openecraft_base::timing::limit(Duration::from_millis(500)), "{what} waited {:?}", start.elapsed());
        t
    }

    #[test]
    fn a_plc_that_answers_slowly_never_holds_up_the_editor() {
        let (mut app, ctx) = conveyor(None);
        fast("start", || app.run(&ctx, Cmd::SimulationRun));
        assert!(app.simulation.sim.running() && app.simulation.asking.is_none());
        for _ in 0..5 {
            fast("a frame", || app.simulation_frame(&ctx));
            fast("a tick", || app.simulation.sim.tick(0.1));
        }
        let (page, start) = app.session.prj.pages.iter().enumerate().find_map(|(i, p)| p.symbols.iter().find(|s| s.tag.ends_with("-S3")).map(|s| (i, s.pos))).expect("-S3");
        fast("a click", || app.simulation_click(&ctx, page, start));
        fast("play", || app.simulation_play("Part ejected"));
        assert_eq!(app.simulation.sim.playing().map(|p| p.0), Some("Part ejected".to_string()));
        fast("a frame while it plays", || app.simulation_frame(&ctx));
        fast("stop", || app.run(&ctx, Cmd::SimulationRun));
        assert!(!app.simulation.sim.running());
    }

    #[test]
    fn a_gateway_program_starts_only_once_the_user_allowed_it() {
        let (mut app, ctx) = conveyor(Some("python gateway.py (plugins/outside)"));
        app.run(&ctx, Cmd::SimulationRun);
        assert!(!app.simulation.sim.running(), "nothing starts before the user says so");
        let ask = app.simulation.asking.clone().expect("the user is asked");
        assert_eq!((ask.starts.as_str(), &ask.then), ("python gateway.py (plugins/outside)", &PlcThen::Start));
        // What Start in the window does.
        app.simulation.asking = None;
        app.simulation.allowed.push(ask.key.clone());
        app.simulation_start();
        assert!(app.simulation.sim.running());
        app.run(&ctx, Cmd::SimulationRun);
        app.run(&ctx, Cmd::SimulationRun);
        assert!(app.simulation.sim.running() && app.simulation.asking.is_none(), "asked once");
        // Kept with the computer, not the project.
        let stored = StoredPlc { choice: app.simulation.sim.plc.clone(), allowed: app.simulation.allowed.clone() };
        let back: StoredPlc = serde_json::from_str(&serde_json::to_string(&stored).unwrap()).unwrap();
        assert_eq!((back.choice.backend.as_str(), back.allowed), ("slow_plc", vec![ask.key]));
        app.run(&ctx, Cmd::SimulationRun);
    }
}
