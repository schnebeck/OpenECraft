use super::*;
use crate::session::Session;
use openecraft_core::model::simulation::Scenario;
use openecraft_core::render::Ink;

fn relay() -> (Session, Plugins) {
    example("self_holding_relay")
}

fn example(name: &str) -> (Session, Plugins) {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut s = Session::new(openecraft_core::sample::example(name).unwrap(), None);
    s.refresh(&plugins, false);
    // The analysis of an opened project is built in the background.
    let start = std::time::Instant::now();
    while s.opening().is_some() {
        assert!(start.elapsed().as_secs() < 120, "the analysis is not ready");
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.refresh(&plugins, false);
    }
    (s, plugins)
}

fn device(sim: &Simulator, tag: &str) -> usize {
    sim.run().unwrap().circuit().find_device(tag).unwrap()
}

#[test]
fn a_clicked_push_button_is_released_by_itself() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    assert!(!sim.running() && sim.live(&s.prj, &s.analysis, s.page).is_none());
    sim.start(&s.prj, &s.analysis, &plugins);
    let (start, k1) = (device(&sim, "-S2"), device(&sim, "-K1"));
    assert_eq!(sim.operate(start, false), Operated::Tapped);
    assert!(sim.run().unwrap().is_on(start));
    sim.tick(0.1);
    assert!(sim.with_run(|r| r.is_on(start) && r.is_on(k1)).unwrap());
    sim.tick(0.5);
    assert!(!sim.run().unwrap().is_on(start), "released after the tap");
    assert!(sim.run().unwrap().is_on(k1), "the relay holds itself");
    assert_eq!(sim.operate(k1, false), Operated::Fixed);
}

#[test]
fn switches_and_held_buttons_stay_where_they_are_put() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    sim.start(&s.prj, &s.analysis, &plugins);
    let (breaker, start) = (device(&sim, "-F1"), device(&sim, "-S2"));
    assert_eq!(sim.operate(breaker, false), Operated::Set(false));
    assert_eq!(sim.operate(breaker, false), Operated::Set(true));
    assert_eq!(sim.operate(start, true), Operated::Set(true));
    sim.tick(2.0);
    assert!(sim.run().unwrap().is_on(start));
    assert_eq!(sim.operate(start, true), Operated::Set(false));
}

#[test]
fn the_time_stands_still_while_paused_and_runs_slower_at_a_lower_speed() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    sim.tick(1.0);
    sim.start(&s.prj, &s.analysis, &plugins);
    sim.paused = true;
    sim.tick(1.0);
    assert_eq!(sim.run().unwrap().time(), 0.0);
    sim.step();
    assert!((sim.run().unwrap().time() - STEP).abs() < 1e-9);
    sim.paused = false;
    sim.set_speed(0.1);
    assert_eq!(sim.speed(), 0.1);
    sim.tick(1.0);
    assert!((sim.run().unwrap().time() - STEP - 0.1).abs() < 1e-9);
    sim.set_speed(3.0);
    assert_eq!(sim.speed(), 1.0, "an unknown speed is the real one");
    sim.stop();
    assert!(!sim.running());
}

#[test]
fn the_page_shows_the_state_and_a_changed_project_starts_at_rest_again() {
    let (mut s, plugins) = relay();
    let mut sim = Simulator::default();
    sim.start(&s.prj, &s.analysis, &plugins);
    let before = sim.live(&s.prj, &s.analysis, s.page).unwrap();
    assert!(!before.wires.is_empty());
    let start = device(&sim, "-S2");
    sim.operate(start, true);
    sim.tick(0.5);
    let after = sim.live(&s.prj, &s.analysis, s.page).unwrap();
    assert_ne!(before, after);
    assert!(after.symbols.values().any(|i| *i == Ink::Color(openecraft_core::simulation::live::WORKING)));
    let symbol = s.prj.pages[s.page].symbols.iter().find(|x| x.tag.ends_with("-S2")).unwrap().id;
    assert_eq!(sim.device_of(symbol), Some(start));
    assert!(!sim.follow(&s.prj, &s.analysis, &plugins), "nothing changed");
    s.prj.test_edit().info.name = "Changed".into();
    s.commit(true);
    s.refresh(&plugins, false);
    assert!(sim.follow(&s.prj, &s.analysis, &plugins));
    assert_eq!(sim.live(&s.prj, &s.analysis, s.page).unwrap(), before);
}

#[test]
fn a_scenario_is_played_from_rest_and_its_end_stays_shown() {
    let (mut s, plugins) = relay();
    let steps = openecraft_core::simulation::scenario::parse("press -S2; wait 0.2; release -S2; wait 0.5; expect -K1 on; expect -P2 works").unwrap();
    s.prj.test_edit().simulation.scenarios.push(Scenario { name: "Start".into(), steps, ..Default::default() });
    let mut sim = Simulator::default();
    assert!(!sim.play(&s.prj, &s.analysis, &plugins, "Stop"));
    assert!(sim.play(&s.prj, &s.analysis, &plugins, "Start"));
    assert!(sim.running() && sim.paused);
    let (name, played) = sim.played.clone().unwrap();
    assert_eq!((name.as_str(), played.len()), ("Start", 6));
    assert!(played[4].failure.is_none() && played[5].failure.is_some());
    let k1 = device(&sim, "-K1");
    assert!(sim.run().unwrap().is_on(k1));
}

#[test]
fn the_states_of_the_devices_are_recorded_at_the_time_they_change() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    sim.start(&s.prj, &s.analysis, &plugins);
    let (start, k1) = (device(&sim, "-S2"), device(&sim, "-K1"));
    assert!(sim.recorder().has(Signal::State(k1)));
    assert!(sim.diagram().traces.is_empty(), "nothing has changed yet");
    sim.tick(1.0);
    sim.operate(start, false);
    sim.tick(1.0);
    let points = |sim: &Simulator, d: usize| sim.recorder().traces.iter().find(|t| t.signal == Signal::State(d)).unwrap().points.clone();
    let pressed = points(&sim, start);
    assert_eq!(pressed.len(), 3, "pressed and released: {pressed:?}");
    assert!((pressed[1].0 - 1.0).abs() < 1e-9 && (pressed[2].0 - 1.0 - TAP).abs() < 1e-9, "{pressed:?}");
    let relay = points(&sim, k1);
    assert!(relay.len() == 2 && relay[1].0 > 1.0 && relay[1].0 < 1.0 + TAP, "picked up while the button was pressed: {relay:?}");
    let shown = sim.diagram();
    assert!(shown.traces.iter().any(|t| t.signal == Signal::State(k1)) && shown.traces.len() < sim.recorder().traces.len());
}

#[test]
fn probes_follow_voltages_and_currents_and_survive_a_scenario() {
    let (mut s, plugins) = relay();
    let steps = openecraft_core::simulation::scenario::parse("press -S2; wait 0.5; release -S2; wait 0.5").unwrap();
    s.prj.test_edit().simulation.scenarios.push(Scenario { name: "Start".into(), steps, ..Default::default() });
    let mut sim = Simulator::default();
    let coil = s.prj.pages[s.page].symbols.iter().find(|x| x.tag.ends_with("-K1")).unwrap().id;
    assert_eq!(sim.probe(&s.analysis, coil), None, "not running");
    sim.start(&s.prj, &s.analysis, &plugins);
    let k1 = device(&sim, "-K1");
    assert_eq!(sim.probe(&s.analysis, coil), Some(true));
    assert_eq!(sim.probe(&s.analysis, 987_654), None);
    assert!(sim.diagram().traces.iter().any(|t| t.signal == Signal::Current(k1)), "a probe is shown before anything changes");
    assert!(sim.play(&s.prj, &s.analysis, &plugins, "Start"));
    let current = sim.recorder().traces.iter().find(|t| t.signal == Signal::Current(k1)).expect("the probe is still there").clone();
    assert!(current.points.len() >= 2 && current.max() > 0.0, "{:?}", current.points);
    let state = sim.recorder().traces.iter().find(|t| t.signal == Signal::State(k1)).unwrap().clone();
    assert!(state.points.len() == 2 && state.points[1].0 < 0.5, "recorded while the scenario waited: {:?}", state.points);
    sim.remove_probe(Signal::State(k1));
    assert!(sim.recorder().has(Signal::State(k1)), "the states of the devices are no probes");
    assert_eq!(sim.probe(&s.analysis, coil), Some(false));
    assert!(!sim.recorder().has(Signal::Current(k1)));
}

#[test]
fn a_wire_and_a_symbol_are_read_like_with_an_instrument() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    let lamp = s.prj.pages[s.page].symbols.iter().find(|x| x.tag.ends_with("-P2")).unwrap().id;
    assert!(sim.reading(&s.prj, &s.analysis, s.page, lamp).is_none());
    sim.start(&s.prj, &s.analysis, &plugins);
    let reading = sim.reading(&s.prj, &s.analysis, s.page, lamp).unwrap();
    assert!(reading.name.ends_with("-P2") && reading.works == Some(true) && reading.voltage.unwrap() > 20.0, "{reading:?}");
    let live = sim.live(&s.prj, &s.analysis, s.page).unwrap();
    let wire = live.flows.first().expect("the lamp is lit at rest: a current flows").wire;
    let reading = sim.reading(&s.prj, &s.analysis, s.page, wire).unwrap();
    assert!(reading.current.unwrap() > 0.0 && reading.power.is_none(), "{reading:?}");
}

#[test]
fn the_devices_are_listed_with_their_state_and_values() {
    // What works is told apart from what switches and what only takes part.
    let (s, plugins) = example("conveyor");
    let mut sim = Simulator::default();
    sim.start(&s.prj, &s.analysis, &plugins);
    let rows = sim.devices();
    let row = |tag: &str| rows.iter().find(|d| d.tag.ends_with(tag)).unwrap_or_else(|| panic!("no device {tag}"));
    assert_eq!([row("-P1").load, row("-M1").load, row("-K1").load, row("-S3").load, row("-T1").load], [true, true, true, false, false]);
    assert!(row("-S3").operable && !row("-P1").operable);
    assert_eq!([row("-M1").motor, row("-P1").motor, row("-K1").motor], [true, false, false], "only the rotor of a motor can be blocked");
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    assert!(sim.devices().is_empty());
    sim.start(&s.prj, &s.analysis, &plugins);
    let row = |sim: &Simulator, tag: &str| sim.devices().into_iter().find(|d| d.tag.ends_with(tag)).unwrap();
    let (k1, s2, p2) = (row(&sim, "-K1"), row(&sim, "-S2"), row(&sim, "-P2"));
    assert!(!k1.on && !k1.operable && k1.voltage < 0.5, "the coil has no voltage: {k1:?}");
    assert!(!s2.on && s2.operable);
    assert!(p2.on && !p2.operable && p2.voltage > 20.0 && p2.power > 0.0, "{p2:?}");
    let (page, id) = k1.place.unwrap();
    assert!(s.prj.pages[page].symbols.iter().any(|x| x.id == id && x.tag.ends_with("-K1")));
    sim.operate(s2.device, true);
    sim.tick(0.5);
    let k1 = row(&sim, "-K1");
    assert!(k1.on && k1.current > 0.0 && k1.voltage > 20.0, "{k1:?}");
    assert!(!row(&sim, "-P2").on && row(&sim, "-P1").on);
}

#[test]
fn the_points_of_the_plc_are_forced_by_clicks_and_from_the_watch_table() {
    let plugins = Plugins::new(Vec::<String>::new());
    // Without the program of the demo: the outputs are what is set by hand.
    let mut prj = openecraft_core::sample::demo_project();
    prj.simulation.program.clear();
    let mut s = Session::new(prj, None);
    s.refresh(&plugins, false);
    while s.opening().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
        s.refresh(&plugins, false);
    }
    let mut sim = Simulator::default();
    assert!(sim.watch().is_empty());
    sim.start(&s.prj, &s.analysis, &plugins);
    let names: Vec<String> = sim.watch().into_iter().map(|w| w.name).collect();
    assert_eq!(names, ["Part_present", "Reset", "Motor_running", "Valve", "Fault"]);
    let lamp = device(&sim, "-P2");
    let fault = sim.run().unwrap().circuit().points.iter().position(|p| p.name == "Fault").unwrap();
    let symbol = sim.run().unwrap().circuit().points[fault].symbol;
    let at = s.prj.pages.iter().flat_map(|p| &p.symbols).find(|x| x.id == symbol).unwrap().pos;
    assert_eq!(sim.point_at(&s.prj, symbol, at), Some(fault));
    assert_eq!(sim.point_at(&s.prj, 0, at), None);
    // A click on the card meets the output, one on the lamp the lamp.
    assert_eq!(sim.target(&s.prj, symbol, at), Some(Target::Point(fault)));
    let lamp_symbol = sim.devices().iter().find(|d| d.device == lamp).and_then(|d| d.place).unwrap().1;
    assert_eq!(sim.target(&s.prj, lamp_symbol, at), Some(Target::Device(lamp)));
    assert_eq!(sim.target(&s.prj, 0, at), None);
    // A click forces the output on, the next one lets it go.
    assert_eq!(sim.force_point(fault), Some(Value::Bool(true)));
    assert!(sim.with_run(|r| r.device_works(lamp)).unwrap() && sim.watch()[fault].forced);
    assert_eq!(sim.force_point(fault), None);
    assert!(!sim.with_run(|r| r.device_works(lamp)).unwrap() && !sim.watch()[fault].forced);
    sim.advance(0.1);
    sim.set_variable(Variable::Point(fault), Some(Value::Bool(true)));
    assert!(sim.run().unwrap().device_works(lamp));
    sim.advance(0.1);
    sim.set_variable(Variable::Point(fault), None);
    assert!(!sim.run().unwrap().device_works(lamp));
    // The forced output is a row of the timing diagram.
    assert!(sim.diagram().traces.iter().any(|t| t.name.contains("Fault") && t.points.len() > 1));
}

#[test]
fn a_fault_is_put_into_a_device_and_the_short_circuit_and_the_trip_of_the_breaker_are_told_once() {
    let (s, plugins) = relay();
    let mut sim = Simulator::default();
    sim.set_fault(0, Some(Fault::Short));
    assert!(sim.tripped().is_empty(), "nothing runs");
    sim.start(&s.prj, &s.analysis, &plugins);
    let row = |sim: &Simulator, tag: &str| sim.devices().into_iter().find(|d| d.tag.ends_with(tag)).unwrap();
    let (f1, p2) = (row(&sim, "-F1"), row(&sim, "-K1"));
    assert!(f1.on && p2.fault.is_none() && p2.forward.is_none());
    sim.set_fault(p2.device, Some(Fault::Short));
    assert_eq!(row(&sim, "-K1").fault, Some(Fault::Short));
    let (page, id) = p2.place.unwrap();
    assert_eq!(sim.live(&s.prj, &s.analysis, page).unwrap().symbols.get(&id), Some(&Ink::Color(openecraft_core::simulation::live::FAULT)));
    assert_eq!(sim.reading(&s.prj, &s.analysis, page, id).unwrap().fault, Some(Fault::Short));
    sim.tick(0.1);
    assert!(!row(&sim, "-F1").on);
    let trips = sim.tripped();
    assert_eq!(trips.len(), 1);
    assert!(trips[0].0.ends_with("-F1") && trips[0].2 > 60.0, "{trips:?}");
    assert!(sim.tripped().is_empty(), "told once");
    // The short circuit is told once too, with the device that makes it.
    let shorts = sim.shorted();
    assert!(shorts.len() == 1 && shorts[0].contains("-K1"), "{shorts:?}");
    assert!(sim.shorted().is_empty(), "told once");
    // The trip is in the timing diagram: the breaker went off.
    let f1 = row(&sim, "-F1").device;
    assert!(sim.recorder().traces.iter().any(|t| t.signal == Signal::State(f1) && t.points.last().is_some_and(|p| p.1 == 0.0)));
    sim.set_fault(p2.device, None);
    assert_eq!(row(&sim, "-K1").fault, None);
    // From rest again nothing has tripped.
    sim.start(&s.prj, &s.analysis, &plugins);
    assert!(sim.tripped().is_empty() && sim.shorted().is_empty() && row(&sim, "-F1").on);
}

#[test]
fn the_motions_are_listed_put_by_hand_and_read_at_the_cylinder() {
    let (s, plugins) = example("pneumatic_press");
    let mut sim = Simulator::default();
    assert!(sim.motions().is_empty() && sim.motion_model(&s.prj, 0).is_none());
    sim.set_position(0, 1.0);
    sim.start(&s.prj, &s.analysis, &plugins);
    let rows = sim.motions();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].name.ends_with("-MM1") && rows[0].derived && rows[0].position == 0.0 && rows[0].direction == 0);
    let model = sim.motion_model(&s.prj, 1).unwrap();
    assert!(model.name == rows[1].name && model.returns && model.forward.len() == 1 && model.forward[0].ends_with("-MB2") && model.switches.len() == 2, "{model:?}");
    assert!(sim.motion_model(&s.prj, 7).is_none());
    sim.operate(device(&sim, "-S2"), false);
    sim.tick(0.5);
    let row = sim.motions().remove(0);
    assert!(row.position > 0.3 && row.position < 0.6 && row.direction == 1, "{row:?}");
    let bg1 = device(&sim, "-BG1");
    assert!(!sim.run().unwrap().is_on(bg1));
    sim.set_position(0, 1.0);
    sim.set_position(9, 1.0);
    assert!(sim.motions()[0].position == 1.0 && sim.run().unwrap().is_on(bg1));
    let (page, id) = s.prj.pages.iter().enumerate().find_map(|(p, page)| page.symbols.iter().find(|x| x.tag == row.name).map(|x| (p, x.id))).unwrap();
    let reading = sim.reading(&s.prj, &s.analysis, page, id).unwrap();
    assert_eq!((reading.name.as_str(), reading.position), (row.name.as_str(), Some(100.0)));
    let recorder = sim.recorder();
    let trace = recorder.traces.iter().find(|t| t.signal == Signal::Position(0)).unwrap();
    assert_eq!(trace.points.last().unwrap().1, 100.0);
}

mod outside {
    //! A PLC outside the simulation, played by a plugin in the test: the program of the
    //! project answers from the job beside the window, as fast or as slow as asked.

    use super::*;
    use openecraft_api::{Info, Origin, PlcBackend, PlcKind, Plugin, Registry, Text};
    use openecraft_base::timing;
    use openecraft_core::simulation::plc::{PlcProgram, StProgram};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    /// How the PLC of the test answers.
    #[derive(Clone, Copy)]
    enum Answer {
        At(Duration),
        Unreachable,
    }

    struct Link {
        program: Option<StProgram>,
        delay: Duration,
        closed: Arc<AtomicBool>,
    }

    impl Drop for Link {
        fn drop(&mut self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    impl PlcLink for Link {
        fn modes(&self) -> Vec<Mode> {
            Mode::ALL.to_vec()
        }

        fn missing(&self) -> Vec<String> {
            vec!["GVL_IO.Spare".into()]
        }

        fn scan(&mut self, request: &ScanRequest) -> Result<Vec<Value>, PlcError> {
            std::thread::sleep(self.delay);
            match &mut self.program {
                Some(p) => p.scan(&request.inputs, request.time),
                None => Ok(vec![Value::Bool(false); request.inputs.len()]),
            }
        }
    }

    struct Outside(Answer, Arc<AtomicBool>);

    impl Plugin for Outside {
        fn info(&self) -> Info {
            Info { id: "outside".into(), name: Text::Owned("Outside".into()), version: "1".into(), description: Text::Owned(String::new()) }
        }

        fn register(&self, reg: &mut Registry) -> Result<(), String> {
            let (answer, closed) = (self.0, self.1.clone());
            let open = move |setup: &PlcSetup, _: &Args| -> Result<Box<dyn PlcLink>, PlcError> {
                match answer {
                    Answer::Unreachable => Err(PlcError::new("No route to 192.168.0.10.1.1")),
                    Answer::At(delay) => Ok(Box::new(Link { program: StProgram::compile(&setup.points, &setup.program)?, delay, closed: closed.clone() })),
                }
            };
            reg.plc_backend(PlcBackend { name: "outside".into(), title: Text::Owned("Outside".into()), params: Vec::new(), kind: PlcKind::Link(Arc::new(open)), starts: None });
            Ok(())
        }
    }

    fn demo(answer: Answer) -> (Session, Plugins, Simulator, Arc<AtomicBool>) {
        let mut plugins = Plugins::new(Vec::<String>::new());
        let closed = Arc::new(AtomicBool::new(false));
        plugins.add(&Outside(answer, closed.clone()), Origin::External("outside".into())).unwrap();
        let mut s = Session::new(openecraft_core::sample::demo_project(), None);
        s.refresh(&plugins, false);
        let start = Instant::now();
        while s.opening().is_some() {
            assert!(start.elapsed().as_secs() < 120, "the analysis is not ready");
            std::thread::sleep(Duration::from_millis(5));
            s.refresh(&plugins, false);
        }
        let mut sim = Simulator::default();
        sim.plc = PlcChoice { backend: "outside".into(), ..Default::default() };
        (s, plugins, sim, closed)
    }

    /// Waits for what the job beside the window is to bring.
    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn fast(f: impl FnOnce()) {
        let start = Instant::now();
        f();
        assert!(start.elapsed() < timing::limit(Duration::from_millis(50)), "the window waited {:?}", start.elapsed());
    }

    #[test]
    fn a_plc_that_answers_slowly_never_holds_up_the_window() {
        let (s, plugins, mut sim, closed) = demo(Answer::At(Duration::from_secs(2)));
        let start = Instant::now();
        sim.start(&s.prj, &s.analysis, &plugins);
        assert!(start.elapsed() < timing::limit(Duration::from_millis(500)), "start waited {:?}", start.elapsed());
        let s3 = device(&sim, "-S3");
        until("the first cycle waits for the PLC", || sim.plc_info().waiting.is_some());
        for _ in 0..10 {
            fast(|| sim.tick(0.1));
        }
        fast(|| {
            sim.operate(s3, true);
        });
        fast(|| {
            sim.force_point(0);
        });
        fast(|| assert!(!sim.watch().is_empty()));
        fast(|| assert!(!sim.devices().is_empty()));
        fast(|| assert!(sim.live(&s.prj, &s.analysis, 0).is_some()));
        let info = sim.plc_info();
        assert_eq!(info.status, PlcStatus::Running);
        assert!(info.waiting.is_some() && info.behind <= MAX_BEHIND + 1e-9, "{info:?}");
        assert_eq!(info.missing, ["GVL_IO.Spare"]);
        // The time of the simulation waits for the PLC.
        assert_eq!(sim.with_run(|r| r.time()), Some(0.0));
        fast(|| sim.stop());
        assert!(!sim.running());
        until("the link ends with the job once the PLC answered", || closed.load(Ordering::SeqCst));
    }

    #[test]
    fn a_plc_that_answers_drives_the_simulation() {
        let (s, plugins, mut sim, closed) = demo(Answer::At(Duration::ZERO));
        sim.start(&s.prj, &s.analysis, &plugins);
        let (s3, k1) = (device(&sim, "-S3"), device(&sim, "-K1"));
        sim.operate(s3, false);
        until("the time reaches the target", || {
            sim.tick(0.05);
            sim.with_run(|r| r.time()).unwrap() > 0.5
        });
        assert!(sim.with_run(|r| r.is_on(k1) && r.plc().scans() > 10 && r.plc().error().is_none()).unwrap());
        assert_eq!(sim.plc_info().status, PlcStatus::Running);
        drop(sim);
        until("the link ends when the simulator goes", || closed.load(Ordering::SeqCst));
    }

    #[test]
    fn a_plc_that_cannot_be_reached_stops_and_the_time_runs_on() {
        let (s, plugins, mut sim, _) = demo(Answer::Unreachable);
        sim.start(&s.prj, &s.analysis, &plugins);
        until("the PLC is given up", || matches!(sim.plc_info().status, PlcStatus::Stopped(_)));
        assert_eq!(sim.plc_info().status, PlcStatus::Stopped("No route to 192.168.0.10.1.1".into()));
        assert_eq!(sim.with_run(|r| r.plc().error().map(|e| e.message.clone())).unwrap().as_deref(), Some("No route to 192.168.0.10.1.1"));
        sim.tick(0.5);
        assert_eq!(sim.with_run(|r| r.time()), Some(0.5));
    }

    #[test]
    fn a_scenario_played_with_a_plc_outside_plays_beside_the_window() {
        let (s, plugins, mut sim, _) = demo(Answer::At(Duration::ZERO));
        let start = Instant::now();
        assert!(sim.play(&s.prj, &s.analysis, &plugins, "Part ejected"));
        assert!(start.elapsed() < timing::limit(Duration::from_millis(500)), "play waited {:?}", start.elapsed());
        assert!(sim.running() && sim.played.is_none());
        assert_eq!(sim.playing().map(|p| p.0), Some("Part ejected".into()));
        until("the scenario ends", || sim.poll());
        let (name, steps) = sim.played.clone().unwrap();
        assert_eq!(name, "Part ejected");
        assert!(steps.iter().all(|p| p.failure.is_none()), "{steps:?}");
        assert!(sim.paused && sim.playing().is_none() && sim.with_run(|r| r.time()).unwrap() > 5.0);
        assert_eq!(sim.plc_info().status, PlcStatus::Running);
        // A scenario played again while one plays replaces it.
        assert!(sim.play(&s.prj, &s.analysis, &plugins, "Start and stop"));
        sim.cancel_play();
        assert!(sim.playing().is_none());
    }
}
