use super::*;
use crate::builtin::testing::*;
use crate::{DeclaredDeviceModel, Origin, Text};
use openecraft_core::analysis::Analysis;
use openecraft_core::sample;

fn relay() -> Session {
    with_project(sample::example("self_holding_relay").unwrap())
}

fn device(list: &Value, tag: &str) -> Value {
    list.as_array().unwrap().iter().find(|d| d["tag"].as_str().unwrap().ends_with(tag)).unwrap_or_else(|| panic!("no device {tag}")).clone()
}

#[test]
fn scenarios_are_set_listed_renamed_and_deleted() {
    let mut s = relay();
    let v = run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "press -S2; wait 0.2; expect -K1 on" })).unwrap();
    assert_eq!(v["steps"], json!(["set -S2 on", "wait 0.2", "expect -K1 on"]));
    assert!(run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "jump" })).unwrap_err().contains("Cannot read the simulation step"));
    run(&mut s, "set_simulation_scenario", json!({ "name": "Stop", "description": "Stops the motor" })).unwrap();
    assert!(run(&mut s, "set_simulation_scenario", json!({ "name": "Stop", "new_name": "Start" })).unwrap_err().contains("already exists"));
    run(&mut s, "set_simulation_scenario", json!({ "name": "Stop", "new_name": "Halt" })).unwrap();
    let list = run(&mut s, "list_simulation_scenarios", json!({})).unwrap();
    let names: Vec<&str> = list["scenarios"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Start", "Halt"]);
    assert_eq!(list["scenarios"][1]["description"], "Stops the motor");
    // The scenarios are part of the project file.
    let prj = s.project().unwrap();
    assert_eq!(Project::from_json(&prj.to_json()).unwrap().simulation, prj.simulation);
    run(&mut s, "delete_simulation_scenario", json!({ "name": "Halt" })).unwrap();
    assert!(run(&mut s, "delete_simulation_scenario", json!({ "name": "Halt" })).unwrap_err().contains("No scenario named Halt"));
}

#[test]
fn simulate_plays_steps_and_returns_the_state() {
    let mut s = relay();
    let v = run(&mut s, "simulate", json!({ "steps": "press -S2; wait 0.2; release -S2; wait 0.5; expect -K1 on; expect -P2 works; expect -K1 current > 100; press -X9" })).unwrap();
    assert_eq!(v["passed"], false);
    let passed: Vec<bool> = v["steps"].as_array().unwrap().iter().map(|x| x["passed"].as_bool().unwrap()).collect();
    assert_eq!(passed, [true, true, true, true, true, false, false, false]);
    assert_eq!(v["steps"][4], json!({ "step": "expect -K1 on", "time": 0.7, "passed": true }));
    assert!(v["steps"][6]["found"].as_f64().unwrap() > 0.0);
    assert_eq!(v["steps"][7]["error"], "unknown_device");
    let k1 = device(&v["state"]["devices"], "-K1");
    assert_eq!(k1["on"], true);
    assert!(k1["current"].as_f64().unwrap() > 0.0 && k1["power"].as_f64().unwrap() > 0.0);
    assert_eq!(v["state"]["time"], 0.7);
    let events = v["state"]["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["device"].as_str().unwrap().ends_with("-K1") && e["on"] == true));
    assert!(v["state"]["potentials"].as_array().unwrap().iter().any(|p| p["fed"] == true && p["voltage"].as_f64().unwrap() > 0.0));
    // Without steps: the circuit at rest.
    let rest = run(&mut s, "simulate", json!({})).unwrap();
    assert_eq!((rest["passed"].clone(), rest["state"]["time"].clone()), (json!(true), json!(0.0)));
    assert_eq!(device(&rest["state"]["devices"], "-K1")["on"], false);
    // A scenario of the project.
    run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "press -S2; wait 0.2; expect -K1 on" })).unwrap();
    assert_eq!(run(&mut s, "simulate", json!({ "scenario": "Start" })).unwrap()["passed"], true);
    assert!(run(&mut s, "simulate", json!({ "scenario": "Nope" })).unwrap_err().contains("No scenario named Nope"));
}

#[test]
fn the_devices_of_the_circuit_are_listed() {
    let mut s = relay();
    let v = run(&mut s, "list_simulation_devices", json!({})).unwrap();
    let (start, k1) = (device(&v["devices"], "-S2"), device(&v["devices"], "-K1"));
    assert_eq!((start["drive"].as_str(), start["operable"].as_bool(), start["latching"].as_bool()), (Some("hand"), Some(true), Some(false)));
    assert_eq!((k1["drive"].as_str(), k1["operable"].as_bool()), (Some("coil"), Some(false)));
    assert!(k1["functions"].as_array().unwrap().contains(&json!("Coil")));
    assert!(v["assumptions"].is_array());
}

#[test]
fn the_check_plays_the_scenarios_and_the_reports_show_them() {
    let mut s = relay();
    run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "expect -K1 on" })).unwrap();
    let prj = s.project().unwrap();
    let an = Analysis::build(prj);
    let found = s.plugins.check(prj, &an);
    assert!(found.iter().any(|i| i.check == "simulation_scenarios" && i.message().ends_with("-K1 is off, expected on")));
    for (name, rows) in [("simulation_operating_point", true), ("simulation_assumptions", false), ("simulation_scenarios", true)] {
        let table = (s.plugins.report(name).unwrap().run)(prj, &an).unwrap();
        assert!(!rows || !table.rows.is_empty(), "{name}");
    }
}

/// A plugin whose model makes the start button of the example a normally closed one.
struct Opener(String);

impl Plugin for Opener {
    fn info(&self) -> Info {
        Info { id: "opener".into(), name: Text::Owned("Opener".into()), version: "1".into(), description: Text::Owned(String::new()) }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        let model: DeclaredDeviceModel = serde_json::from_value(json!({ "name": "opener", "symbols": [self.0], "kind": "PushbuttonNc", "drive": "hand", "paths": [{ "type": "pole", "a": 0, "b": 1, "closes": false }] })).map_err(|e| e.to_string())?;
        reg.device_model(model.model()?);
        Ok(())
    }
}

#[test]
fn a_simulation_is_exported_as_pictures_and_values() {
    let mut s = relay();
    run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "press -S2; wait 0.5; release -S2; wait 0.5" })).unwrap();
    let prj = s.project().unwrap();
    let an = Analysis::build(prj);
    let export = |name: &str, args: Value| {
        let e = s.plugins.exporter(name).unwrap_or_else(|| panic!("no export {name}"));
        (e.run)(prj, &an, &Args(args.as_object().unwrap())).map(|x| x.text().unwrap())
    };
    let page = openecraft_core::structure::page_full_name(prj.pages.iter().find(|p| p.symbols.iter().any(|x| x.tag.ends_with("-K1"))).unwrap());
    let rest = export("simulation_svg", json!({ "page": page })).unwrap();
    let on = export("simulation_svg", json!({ "page": page, "scenario": "Start" })).unwrap();
    assert!(rest.starts_with("<svg") && on.starts_with("<svg") && rest != on, "the scenario changes the picture");
    assert!(export("simulation_svg", json!({ "page": "no such page" })).is_err());
    assert!(export("simulation_svg", json!({ "page": page, "scenario": "Stop" })).unwrap_err().contains("Stop"));
    assert!(export("simulation_pdf", json!({ "steps": "press -S2" })).unwrap().starts_with("%PDF"));
    let csv = export("simulation_traces", json!({ "scenario": "Start" })).unwrap();
    let head = csv.lines().next().unwrap();
    assert!(head.starts_with("t [s];") && head.contains("-K1") && head.contains("-S2"), "{head}");
    assert!(csv.lines().count() >= 4 && csv.lines().last().unwrap().starts_with("1.0000;"), "{csv}");
    assert_eq!(export("simulation_traces", json!({})).unwrap(), "t [s]\n0.0000\n", "nothing changes at rest");
    let timing = export("simulation_timing", json!({ "scenario": "Start" })).unwrap();
    assert!(timing.starts_with("<svg") && timing.contains("-K1"));
}

#[test]
fn the_device_models_of_other_plugins_reach_the_simulation() {
    let mut s = relay();
    let k1_at_rest = |s: &mut Session| device(&run(s, "simulate", json!({})).unwrap()["state"]["devices"], "-K1")["on"].clone();
    assert_eq!(k1_at_rest(&mut s), false);
    let start = s.project().unwrap().pages.iter().flat_map(|p| &p.symbols).find(|x| x.tag.ends_with("-S2")).unwrap().sym.clone();
    s.plugins.add(&Opener(start), Origin::External("opener".into())).unwrap();
    assert!(s.plugins.device_models().any(|m| m.name == "opener") && s.plugins.device_models().next().unwrap().name == "contacts");
    assert_eq!(k1_at_rest(&mut s), true, "the start button is closed at rest");
    run(&mut s, "set_simulation_scenario", json!({ "name": "Rest", "steps": "expect -K1 off" })).unwrap();
    let issues = |s: &Session| {
        let prj = s.project().unwrap();
        s.plugins.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.check == "simulation_scenarios").count()
    };
    assert_eq!(issues(&s), 1);
    s.plugins.set_enabled("opener", false);
    assert_eq!(issues(&s), 0);
    assert_eq!(k1_at_rest(&mut s), false);
}

#[test]
fn the_program_of_the_plc_is_set_and_runs_in_the_simulation() {
    // The demo comes with a program.
    let mut prj = sample::demo_project();
    assert_eq!(run(&mut with_project(prj.clone()), "get_plc_program", json!({})).unwrap()["program"], sample::DEMO_PROGRAM);
    prj.simulation.program.clear();
    let mut s = with_project(prj);
    let empty = run(&mut s, "get_plc_program", json!({})).unwrap();
    assert_eq!((empty["program"].clone(), empty["cycle_ms"].clone(), empty["ok"].clone()), (json!(""), json!(10.0), json!(true)));
    let points: Vec<&str> = empty["points"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(points, ["Part_present", "Reset", "Motor_running", "Valve", "Fault"]);
    let bad = run(&mut s, "set_plc_program", json!({ "program": "Fault := Nothing;" })).unwrap();
    assert_eq!((bad["ok"].clone(), bad["error"]["line"].clone()), (json!(false), json!(1)));
    assert!(run(&mut s, "set_plc_program", json!({ "cycle_ms": 0 })).is_err());
    let set = run(&mut s, "set_plc_program", json!({ "program": "Fault := Reset;\r\n", "cycle_ms": 20 })).unwrap();
    assert_eq!((set["ok"].clone(), set["program"].clone(), set["cycle_ms"].clone()), (json!(true), json!("Fault := Reset;"), json!(20.0)));
    // The button -S4 at the input Reset lights the lamp at the output Fault.
    let v = run(&mut s, "simulate", json!({ "steps": "press -S4; wait 0.1; expect -P2 works; expect Fault on; set Reset off; wait 0.1; expect -P2 idle; free Reset; wait 0.1; expect Fault = 1" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    let plc = &v["state"]["plc"];
    assert_eq!(plc["running"], true);
    let fault = plc["variables"].as_array().unwrap().iter().find(|x| x["name"] == "Fault").unwrap();
    assert_eq!((fault["value"].clone(), fault["io"].clone(), fault["address"].clone(), fault["forced"].clone()), (json!(true), json!("output"), json!("Q0.1"), json!(false)));
}

#[test]
fn faults_trips_short_circuits_and_the_direction_of_motors_are_part_of_the_steps_and_the_state() {
    let mut s = relay();
    let v = run(&mut s, "simulate", json!({ "steps": "fault -K1 short; wait 0.1; expect -F1 off" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    assert_eq!(device(&v["state"]["devices"], "-K1")["fault"], "short");
    assert!(device(&v["state"]["devices"], "-F1").get("fault").is_none());
    let trips = v["state"]["trips"].as_array().unwrap();
    assert_eq!(trips.len(), 1);
    assert!(trips[0]["device"].as_str().unwrap().ends_with("-F1") && trips[0]["current"].as_f64().unwrap() > 60.0, "{trips:?}");
    assert_eq!(trips[0]["time"], 0.01);
    // The short circuit began with the fault and ended with the trip.
    let shorts = v["state"]["shorts"].as_array().unwrap();
    assert_eq!(shorts.len(), 1, "{shorts:?}");
    assert!(shorts[0]["through"].as_array().unwrap().iter().any(|t| t.as_str().unwrap().ends_with("-K1")), "{shorts:?}");
    assert_eq!((shorts[0]["time"].clone(), shorts[0]["present"].clone()), (json!(0.0), json!(false)));
    // At rest nothing has tripped.
    let rest = run(&mut s, "simulate", json!({})).unwrap();
    assert!(rest["state"].get("trips").is_none() && rest["state"].get("shorts").is_none());
    // A motor that runs says how it turns.
    let mut s = with_project(sample::demo_project());
    let v = run(&mut s, "simulate", json!({ "steps": "press -S3; wait 0.2; release -S3; wait 0.5; expect -M1 forward" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    assert_eq!(device(&v["state"]["devices"], "-M1")["turns"], "forward");
    assert!(device(&v["state"]["devices"], "-K1").get("turns").is_none());
}

#[test]
fn motions_are_listed_set_and_deleted_and_the_state_tells_where_they_are() {
    let mut s = with_project(sample::example("pneumatic_press").unwrap());
    let list = run(&mut s, "list_simulation_motions", json!({})).unwrap();
    let motions = list["motions"].as_array().unwrap();
    assert_eq!(motions.len(), 2);
    let names: Vec<String> = motions.iter().map(|m| m["name"].as_str().unwrap().to_string()).collect();
    let press = &motions[1];
    assert!(names[1].ends_with("-MM2") && press["derived"] == true && press["returns"] == true && press["time"] == 1.0, "{press}");
    assert!(press["forward"][0].as_str().unwrap().ends_with("-MB2") && press["switches"].as_array().unwrap().len() == 2, "{press}");
    let v = run(&mut s, "simulate", json!({ "steps": "set -S2 on; wait 0.5; expect -MM1 forward; wait 1.5; expect -MM1 on; expect -BG1 on" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    assert_eq!(v["state"]["motions"], json!([{ "name": names[0], "position": 100.0, "moves": "rest" }, { "name": names[1], "position": 0.0, "moves": "rest" }]));
    let v = run(&mut s, "simulate", json!({ "steps": "set -S2 on; wait 0.5" })).unwrap();
    assert_eq!(v["state"]["motions"][0]["moves"], "forward");
    // A motion of the project with the name of a cylinder takes the place of the one made for it.
    let set = run(&mut s, "set_simulation_motion", json!({ "name": names[1], "forward": "-MB2", "returns": true, "time": 4, "switches": "-BG3 0-5, -BG2 95-100" })).unwrap();
    assert_eq!(set, json!({ "name": names[1], "forward": ["-MB2"], "back": [], "returns": true, "time": 4.0, "switches": [{ "device": "-BG3", "from": 0.0, "to": 5.0 }, { "device": "-BG2", "from": 95.0, "to": 100.0 }] }));
    let list = run(&mut s, "list_simulation_motions", json!({})).unwrap();
    let stored = list["motions"].as_array().unwrap().iter().find(|m| m["name"] == names[1].as_str()).unwrap();
    assert!(stored["derived"] == false && stored["time"] == 4.0 && list["motions"].as_array().unwrap().len() == 2, "{list}");
    let v = run(&mut s, "simulate", json!({ "steps": "set -S2 on; wait 1.5; press -S3; wait 2; expect -MM2 > 40; expect -MM2 < 60; expect -MM2 forward" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    for (args, error) in [
        (json!({ "name": "Slide", "time": 0 }), "between 0.01 and 3600 s"),
        (json!({ "name": "Slide", "switches": "-BG1" }), "Cannot read the position switch: -BG1"),
        (json!({ "name": " " }), "name"),
    ] {
        assert!(run(&mut s, "set_simulation_motion", args).unwrap_err().contains(error), "{error}");
    }
    assert_eq!(s.project().unwrap().simulation.motions.len(), 1);
    // What the circuit lacks is told by the check.
    run(&mut s, "set_simulation_motion", json!({ "name": "Slide", "forward": "-MB9" })).unwrap();
    let prj = s.project().unwrap();
    let an = Analysis::build(prj);
    let found = s.plugins.check(prj, &an);
    let told: Vec<String> = found.iter().filter(|i| i.check == "simulation_motions").map(|i| i.message()).collect();
    assert_eq!(told, ["Motion Slide of the simulation: no device -MB9 in the circuit"]);
    assert_eq!(Project::from_json(&prj.to_json()).unwrap().simulation, prj.simulation);
    assert!(run(&mut s, "set_simulation_motion", json!({ "name": "Slide", "new_name": names[1] })).unwrap_err().contains("already exists"));
    assert_eq!(run(&mut s, "set_simulation_motion", json!({ "name": "Slide", "new_name": "Lift" })).unwrap()["name"], "Lift");
    run(&mut s, "delete_simulation_motion", json!({ "name": "Lift" })).unwrap();
    assert!(run(&mut s, "delete_simulation_motion", json!({ "name": "Lift" })).unwrap_err().contains("No motion named Lift"));
}

#[test]
fn the_options_are_set_and_the_state_tells_cables_motors_and_hoses() {
    let mut s = with_project(sample::example("pneumatic_press").unwrap());
    assert_eq!(run(&mut s, "set_simulation_options", json!({})).unwrap(), json!({ "contact_bounce": false }));
    assert_eq!(run(&mut s, "set_simulation_options", json!({ "contact_bounce": true })).unwrap(), json!({ "contact_bounce": true }));
    assert!(s.project().unwrap().simulation.bounce);
    assert_eq!(run(&mut s, "set_simulation_options", json!({ "contact_bounce": false })).unwrap(), json!({ "contact_bounce": false }));
    // The clamp on its way: its hoses carry a flow, the press stands.
    let v = run(&mut s, "simulate", json!({ "steps": "set -S2 on; wait 0.5" })).unwrap();
    let state = &v["state"];
    let hoses = state["hoses"].as_array().unwrap();
    assert!(hoses.iter().all(|h| h["name"].as_str().unwrap().starts_with('H')), "{hoses:?}");
    assert!(hoses.iter().any(|h| h["pressure"].as_f64().unwrap() > 5.0) && hoses.iter().any(|h| h["flow"].as_f64().unwrap() > 0.0), "{hoses:?}");
    let cylinders = state["cylinders"].as_array().unwrap();
    assert_eq!(cylinders.len(), 2);
    assert!(cylinders[0]["tag"].as_str().unwrap().ends_with("-MM1") && cylinders[0]["speed"].as_f64().unwrap() > 0.05 && cylinders[1]["speed"] == 0.0, "{cylinders:?}");
    let prj = s.project().unwrap();
    let an = Analysis::build(prj);
    let pressures = (s.plugins.report("simulation_pressures").unwrap().run)(prj, &an).unwrap();
    assert!(pressures.rows.len() >= hoses.len() && pressures.rows[0][0] == "At rest", "{:?}", pressures.rows.first());
    // The conveyor: its motor at its speed behind 15 m of cable.
    let mut s = with_project(sample::demo_project());
    let v = run(&mut s, "simulate", json!({ "steps": "press -S3; wait 0.2; release -S3; wait 2; expect -M1 forward" })).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    assert_eq!(device(&v["state"]["devices"], "-M1")["speed"], 100.0);
    assert!(device(&v["state"]["devices"], "-K1").get("speed").is_none());
    let cables = v["state"]["cables"].as_array().unwrap();
    assert!(cables.iter().all(|c| c["cable"].as_str().unwrap().ends_with("-W1")), "{cables:?}");
    let loaded: Vec<&Value> = cables.iter().filter(|c| c["current"].as_f64().unwrap() > 0.1).collect();
    assert!(loaded.len() >= 3 && loaded.iter().all(|c| c["voltage_drop"].as_f64().unwrap() > 0.0), "{cables:?}");
    let prj = s.project().unwrap();
    let an = Analysis::build(prj);
    let drop = (s.plugins.report("simulation_voltage_drop").unwrap().run)(prj, &an).unwrap();
    assert!(drop.rows.iter().any(|r| r[1].ends_with("-W1") && r[3] == "15 m"), "{:?}", drop.rows.first());
    assert!(run(&mut s, "simulate", json!({})).unwrap()["state"].get("hoses").is_none(), "no fluid power plan");
}

const SIMULATION_REPORTS: [&str; 5] = ["simulation_operating_point", "simulation_assumptions", "simulation_scenarios", "simulation_voltage_drop", "simulation_pressures"];

fn analysed(s: &Session, cache: &mut openecraft_core::analysis::QueryDb) -> Analysis {
    let mut an = cache.analyse(s.project().unwrap());
    an.set_reports(s.plugins.reports().cloned());
    an
}

fn tables(s: &Session, an: &Analysis) -> Vec<std::sync::Arc<openecraft_core::table::Table>> {
    SIMULATION_REPORTS.iter().map(|n| an.report(s.project().unwrap(), openecraft_core::model::ReportId::new(n)).unwrap()).collect()
}

#[test]
fn the_simulation_reports_declare_their_reads_and_follow_their_edits() {
    let mut s = relay();
    run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "press -S2; wait 0.5; expect -K1 on" })).unwrap();
    assert!(SIMULATION_REPORTS.iter().all(|n| s.plugins.report(n).unwrap().reads.is_some()), "declared, not wrapped");
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = analysed(&s, &mut cache);
    let before = tables(&s, &first);
    assert_eq!(first.reports_computed(), 5);
    for (name, table) in SIMULATION_REPORTS.iter().zip(&before) {
        let direct = (s.plugins.report(name).unwrap().run)(s.project().unwrap(), &first).unwrap();
        assert_eq!(**table, direct, "{name}: the query gives what the function gives");
    }
    assert!(!before[0].rows.is_empty() && !before[2].rows.is_empty());

    // What the reports do not read, and an analysis of the same project, compute nothing.
    {
        let prj = s.project_mut().unwrap();
        prj.info.name.push('x');
        prj.report_blocks.push(Default::default());
        prj.revisions.push(Default::default());
        prj.next_id += 10;
    }
    for an in [analysed(&s, &mut cache), analysed(&s, &mut cache)] {
        let now = tables(&s, &an);
        assert!(before.iter().zip(&now).all(|(a, b)| std::sync::Arc::ptr_eq(a, b)));
        assert_eq!(an.reports_computed(), 5);
        assert!(an.reports_undeclared().is_empty(), "{:?}", an.reports_undeclared());
    }

    // The scenarios (the rest of the project) and the pages are read.
    run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": "expect -K1 off" })).unwrap();
    let second = analysed(&s, &mut cache);
    let changed = tables(&s, &second);
    assert_eq!(second.reports_computed(), 10);
    assert_ne!(*before[2], *changed[2], "the scenarios table follows the scenario");
    s.project_mut().unwrap().pages[0].description.push('x');
    let third = analysed(&s, &mut cache);
    tables(&s, &third);
    assert_eq!(third.reports_computed(), 15);
    assert!(third.reports_undeclared().is_empty());
}

/// Every declared report of the plugins (the diagrams and the simulation) gives through its reader what its
/// function gives on the whole project: on every example, the demo and an example with strips on a frame of its own
/// (the cross references take the columns of the frame). The slowest test of this file (minutes in a debug build),
/// so the quick profile skips it.
#[test]
fn every_declared_report_gives_the_table_of_its_function_on_the_examples_the_demo_and_a_project_with_frames() {
    let mut projects: Vec<(String, Project)> = sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    projects.push(("demo".into(), sample::demo_project()));
    let (key, mut framed) = projects.iter().find(|(_, p)| !openecraft_core::strips::strip_tags(p).is_empty()).cloned().expect("an example with strips");
    let mut frame = openecraft_core::frame::find(&framed, openecraft_core::frame::DEFAULT);
    (frame.name, frame.columns, frame.rows) = ("Plant 3x2".into(), 3, 2);
    framed.forms.frames.push(frame);
    framed.forms.default_frame = "Plant 3x2".into();
    for pg in &mut framed.pages {
        pg.frame.clear();
    }
    projects.push((format!("{key} on its own frame"), framed));
    for (key, prj) in projects {
        let mut s = with_project(prj);
        let prj = s.project_mut().unwrap();
        prj.simulation.scenarios.push(Scenario { name: "Rest".into(), ..Default::default() });
        let an = analysed(&s, &mut openecraft_core::analysis::QueryDb::default());
        let prj = s.project().unwrap();
        let declared: Vec<_> = s.plugins.reports().filter(|r| r.reads.is_some()).collect();
        assert!(declared.len() >= 8, "the diagrams, the layout reports and the simulation");
        for r in declared {
            let direct = (r.run)(prj, &an).unwrap();
            assert_eq!(*an.report(prj, openecraft_core::model::ReportId::new(&r.name)).unwrap(), direct, "{} in {key}", r.name);
        }
        assert!(an.reports_undeclared().is_empty(), "{key}: {:?}", an.reports_undeclared());
    }
}

#[test]
fn the_simulation_reports_follow_the_device_models_of_the_plugins() {
    let mut s = relay();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = analysed(&s, &mut cache);
    let before = tables(&s, &first);
    let computed = first.reports_computed();
    let start = s.project().unwrap().pages.iter().flat_map(|p| &p.symbols).find(|x| x.tag.ends_with("-S2")).unwrap().sym.clone();
    s.plugins.add(&Opener(start), Origin::External("opener".into())).unwrap();
    let second = analysed(&s, &mut cache);
    let after = tables(&s, &second);
    assert_eq!(second.reports_computed(), computed + 5, "the models are an input of the reports");
    assert_ne!(*before[0], *after[0], "the start button is closed at rest: the voltages differ");
    s.plugins.set_enabled("opener", false);
    let third = analysed(&s, &mut cache);
    assert_eq!(*tables(&s, &third)[0], *before[0]);
}

#[test]
fn the_stamp_of_the_models_is_their_generation_and_does_not_depend_on_addresses() {
    let models = Models::default();
    let (a, b) = (models_stamp(&models), models_stamp(&models));
    assert_eq!(a, b, "the built-in fallback is a constant");
    models.write().unwrap().set(models::builtin());
    let set = models_stamp(&models);
    assert_ne!(a, set);
    assert_eq!(set, models_stamp(&models));
    // The same models set again are another generation: a freed address cannot make them look like the old ones.
    models.write().unwrap().set(models::builtin());
    assert_ne!(set, models_stamp(&models));
}

#[test]
fn the_simulation_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::Chain;
    let mut c = Chain::new(sample::example("pneumatic_press").unwrap());
    c.step("set_simulation_scenario", json!({ "name": "Start", "steps": "set -S2 on; wait 0.5; expect -MM1 forward" }));
    c.step("set_simulation_scenario", json!({ "name": "Start", "new_name": "Press", "description": "Presses once" }));
    c.step("delete_simulation_scenario", json!({ "name": "Press" }));
    c.step("set_plc_program", json!({ "program": "Fault := FALSE;", "cycle_ms": 20 }));
    c.step("set_simulation_options", json!({ "contact_bounce": true }));
    c.step("set_simulation_motion", json!({ "name": "Slide", "forward": "-MB2", "time": 2, "switches": "-BG2 95-100" }));
    c.step("delete_simulation_motion", json!({ "name": "Slide" }));
    // The commands that read make no step; `simulate` and `list_simulation_devices` read the models of the host and keep their own body.
    let reads = [
        ("list_simulation_scenarios", json!({})),
        ("get_plc_program", json!({})),
        ("list_simulation_motions", json!({})),
        ("simulate", json!({ "steps": "set -S2 on; wait 0.5" })),
        ("list_simulation_devices", json!({})),
    ];
    c.reads(CTX_COMMANDS, &reads);
    c.covers(CTX_COMMANDS);
}

#[test]
fn simulation_numbers_that_are_no_finite_number_are_refused() {
    let mut s = relay();
    let before = s.project().unwrap().clone();
    for bad in [json!({ "name": "Slide", "time": 1e300 }), json!({ "name": "Slide", "switches": "-BG1 0-inf" }), json!({ "name": "Slide", "switches": "-BG1 NaN-5" })] {
        assert!(run(&mut s, "set_simulation_motion", bad.clone()).is_err(), "{bad}");
    }
    assert!(run(&mut s, "set_plc_program", json!({ "cycle_ms": 1e39 })).is_err());
    for bad in ["wait inf", "wait NaN", "expect -K1 current > inf"] {
        assert!(run(&mut s, "set_simulation_scenario", json!({ "name": "Start", "steps": bad })).is_err(), "{bad}");
    }
    assert_eq!(s.project().unwrap(), &before);
}

#[test]
fn simulate_and_the_device_list_read_through_a_context_and_make_no_step() {
    use crate::builtin::step_testing::{read, refused, Chain};
    let mut c = Chain::new(sample::example("self_holding_relay").unwrap());
    let builtin = models::builtin();
    let host = Models::default();
    let steps = json!({ "steps": "press -S2; wait 0.2; release -S2; wait 0.5; expect -K1 on" });
    let got = read(&c.plugins, &c.prj, "simulate", steps.clone()).unwrap();
    assert_eq!(got, simulate(&c.prj, &crate::Args(steps.as_object().unwrap()), &host).unwrap());
    assert_eq!(got["passed"], true);
    let at_rest = read(&c.plugins, &c.prj, "simulate", json!({})).unwrap();
    assert_eq!(at_rest, simulate(&c.prj, &crate::Args(&serde_json::Map::new()), &host).unwrap());
    let list = read(&c.plugins, &c.prj, "list_simulation_devices", json!({})).unwrap();
    assert_eq!(list, devices(&circuit(&c.prj, &builtin)));
    c.prepare("set_simulation_scenario", json!({ "name": "Start", "steps": "press -S2; wait 0.2; expect -K1 on" }));
    let played = read(&c.plugins, &c.prj, "simulate", json!({ "scenario": "Start" })).unwrap();
    assert_eq!(played["passed"], true);
    assert!(refused(&c.plugins, &c.prj, "simulate", json!({ "scenario": "Nope" })).contains("Nope"));
    refused(&c.plugins, &c.prj, "simulate", json!({ "steps": "jump" }));
}

#[test]
fn the_context_commands_of_the_area_are_typed() {
    let p = crate::Plugins::new(Vec::<String>::new());
    for name in ["simulate", "list_simulation_devices", "list_plc_backends"] {
        assert!(crate::builtin::TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

/// A PLC gateway in the test: the program of the project answering from outside the
/// simulation, as a PLC on another computer would, with the modes it is given.
struct Gateway(Vec<Mode>);

struct InProcess {
    program: Option<StProgram>,
    modes: Vec<Mode>,
}

impl PlcLink for InProcess {
    fn modes(&self) -> Vec<Mode> {
        self.modes.clone()
    }

    fn missing(&self) -> Vec<String> {
        vec!["GVL_IO.Spare".into()]
    }

    fn scan(&mut self, request: &openecraft_core::simulation::plc::ScanRequest) -> Result<Vec<openecraft_core::simulation::st::Value>, PlcError> {
        match &mut self.program {
            Some(p) => p.scan(&request.inputs, request.time),
            None => Err(PlcError::new("ADS error 1861: timeout")),
        }
    }
}

impl Plugin for Gateway {
    fn info(&self) -> Info {
        Info { id: "gateway".into(), name: Text::Owned("Gateway".into()), version: "1".into(), description: Text::Owned(String::new()) }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        let modes = self.0.clone();
        let open = move |setup: &PlcSetup, a: &Args| -> Result<Box<dyn PlcLink>, PlcError> {
            let program = if a.flag("broken") { None } else { StProgram::compile(&setup.points, &setup.program)? };
            Ok(Box::new(InProcess { program, modes: modes.clone() }))
        };
        reg.plc_backend(PlcBackend {
            name: "test_gateway".into(),
            title: Text::Owned("Test gateway".into()),
            params: vec![optional("broken", Kind::Bool, "")],
            kind: PlcKind::Link(Arc::new(open)),
            starts: None,
        });
        Ok(())
    }
}

fn conveyor_with(gateway: Option<Vec<Mode>>) -> Session {
    let mut s = with_project(sample::demo_project());
    if let Some(modes) = gateway {
        s.plugins.add(&Gateway(modes), Origin::External("gateway".into())).unwrap();
    }
    s
}

#[test]
fn the_plc_backends_are_the_built_in_program_and_the_gateways_of_plugins() {
    let mut s = conveyor_with(Some(vec![Mode::Lockstep]));
    let v = run(&mut s, "list_plc_backends", json!({})).unwrap();
    let list = v["plc_backends"].as_array().unwrap();
    assert_eq!(list.iter().map(|b| (b["name"].as_str().unwrap(), b["kind"].as_str().unwrap())).collect::<Vec<_>>(), [("structured_text", "program"), ("test_gateway", "link")]);
    assert_eq!(list[1]["params"][0]["name"], "broken");
    assert_eq!(s.plugins.plc_backends().count(), 2);
    assert!(s.plugins.plc_backend("test_gateway").is_some_and(PlcBackend::is_link));
    // A second backend of the same name is refused.
    assert!(s.plugins.add(&Gateway(vec![Mode::Free]), Origin::External("other".into())).is_err());
}

#[test]
fn the_built_in_program_as_a_backend_plays_like_the_simulation_without_one() {
    let mut s = conveyor_with(None);
    let plain = run(&mut s, "simulate", json!({ "scenario": "Part ejected" })).unwrap();
    let with = run(&mut s, "simulate", json!({ "scenario": "Part ejected", "plc": "structured_text" })).unwrap();
    assert_eq!((&plain["passed"], &plain["steps"], &plain["state"]), (&with["passed"], &with["steps"], &with["state"]));
    assert_eq!(with["passed"], true);
    assert!(with["plc"]["cycles"].as_u64().unwrap() > 100, "{}", with["plc"]);
    assert!(run(&mut s, "simulate", json!({ "plc": "nope" })).unwrap_err().contains("No PLC named nope"));
}

#[test]
fn a_plc_outside_the_simulation_plays_the_scenarios_where_links_are_allowed() {
    let mut s = conveyor_with(Some(vec![Mode::Lockstep, Mode::Free]));
    let ask = json!({ "plc": "test_gateway", "all_scenarios": true });
    // Not in a host that runs commands beside its window (the editor).
    assert!(run(&mut s, "simulate", ask.clone()).unwrap_err().contains("outside the simulation"));
    s.plugins.allow_plc_links(&["other_gateway"]);
    assert!(run(&mut s, "simulate", ask.clone()).is_err());
    s.plugins.allow_plc_links(&["test_gateway"]);
    let v = run(&mut s, "simulate", ask).unwrap();
    assert_eq!(v["passed"], true, "{v}");
    let names: Vec<&str> = v["scenarios"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Start and stop", "Emergency stop", "Part ejected", "Part stuck"]);
    assert_eq!(v["scenarios"][2]["plc"]["missing"], json!(["GVL_IO.Spare"]));
    // A PLC that stops fails the run with its message.
    let v = run(&mut s, "simulate", json!({ "plc": "test_gateway", "plc_args": { "broken": true }, "scenario": "Part ejected" })).unwrap();
    assert_eq!(v["passed"], false);
    assert_eq!(v["plc"]["error"]["message"], "ADS error 1861: timeout");
    assert_eq!(v["plc"]["error"]["line"], Value::Null);
    assert!(run(&mut s, "simulate", json!({ "plc": "test_gateway", "plc_args": { "broken": "yes" } })).is_err());
}

#[test]
fn a_plc_that_cannot_keep_time_as_asked_is_refused() {
    let mut s = conveyor_with(Some(vec![Mode::Free]));
    s.plugins.allow_plc_links(&["*"]);
    let e = run(&mut s, "simulate", json!({ "plc": "test_gateway", "scenario": "Part ejected" })).unwrap_err();
    assert!(e.contains("cannot run in lockstep"), "{e}");
    let free = run(&mut s, "simulate", json!({ "plc": "test_gateway", "plc_mode": "free", "steps": "press -S3; wait 0.05" })).unwrap();
    assert_eq!(free["passed"], true, "{free}");
}
