use super::*;
use crate::builtin::testing::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::issue::{Issue, Severity};

fn issues(s: &Session) -> Vec<Issue> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj))
}

/// The demo with a coil without part, which the check `devices` reports.
fn with_findings() -> Session {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    s
}

#[test]
fn a_scheme_switches_a_check_off_and_changes_a_severity_in_a_run() {
    let mut s = with_findings();
    run(&mut s, "define_check_scheme", json!({ "name": "strict", "description": "For the release" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "set_check", json!({ "name": "devices", "severity": "error", "category": "Devices" })).unwrap();
    let found = issues(&s);
    assert!(found.iter().filter(|i| i.check == "devices").all(|i| i.severity == Severity::Error));
    let listed = run(&mut s, "list_check_schemes", json!({})).unwrap();
    assert_eq!(listed["scheme"], "strict");
    assert_eq!(listed["scheme_id"], listed["schemes"][0]["id"], "the project names the scheme by its ID");
    assert!(run(&mut s, "use_check_scheme", json!({ "name": listed["scheme_id"] })).is_ok(), "an ID names it too");
    assert_eq!(listed["schemes"][0]["checks"]["devices"], json!({ "enabled": true, "severity": "error", "category": "Devices" }));
    assert_eq!(s.project().unwrap().check_settings.category("devices"), "Devices");

    run(&mut s, "set_check", json!({ "name": "devices", "enabled": false })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.check == "devices"));
    // Another scheme, or none, runs the check again.
    run(&mut s, "define_check_scheme", json!({ "name": "loose" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "loose" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.check == "devices"));
    run(&mut s, "use_check_scheme", json!({ "name": "" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "devices"));
    assert!(run(&mut s, "use_check_scheme", json!({ "name": "missing" })).is_err());
}

#[test]
fn the_scheme_the_project_names_stays_after_a_save_and_reload() {
    let mut s = with_findings();
    run(&mut s, "define_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "strict" })).unwrap();
    run(&mut s, "set_check", json!({ "name": "devices", "enabled": false })).unwrap();
    let reloaded = Project::from_json(&s.project().unwrap().to_json()).unwrap();
    assert_eq!(reloaded.check_settings, s.project().unwrap().check_settings);
    assert_eq!(reloaded.check_settings.active().map(|a| a.name.as_str()), Some("strict"));
    assert!(!s.plugins.check(&reloaded, &Analysis::build(&reloaded)).iter().any(|i| i.check == "devices"));
}

#[test]
fn a_scheme_file_of_an_earlier_version_imports_into_a_scheme() {
    let mut s = with_findings();
    let code = issues(&s).into_iter().find(|i| i.check == "devices").unwrap().code();
    let old = json!({ "disabled": ["cables"], "levels": { code.clone(): "Info" } }).to_string();
    openecraft_core::checks::import_scheme(s.project_mut().unwrap(), "from file", &old).unwrap();
    let cs = &s.project().unwrap().check_settings;
    let scheme = cs.active().unwrap();
    assert_eq!(scheme.name, "from file");
    assert_eq!(scheme.disabled(), ["cables"]);
    assert_eq!(scheme.levels.get(&code), Some(&openecraft_core::model::checks::Level::Info));
    assert!(issues(&s).iter().filter(|i| i.code() == code).all(|i| i.severity == Severity::Info));
    // Exported again in the form every version reads.
    let back: Value = serde_json::from_str(&openecraft_core::checks::scheme_json(s.project().unwrap())).unwrap();
    assert_eq!(back, json!({ "disabled": ["cables"], "levels": { code: "Info" } }));
}

#[test]
fn copies_deletes_and_refuses() {
    let mut s = demo_session();
    run(&mut s, "set_check", json!({ "name": "cables", "enabled": false })).unwrap();
    // A change without a scheme makes the project's own.
    assert_eq!(run(&mut s, "list_check_schemes", json!({})).unwrap()["scheme"], openecraft_core::model::checks::OWN);
    let copy = run(&mut s, "define_check_scheme", json!({ "name": "copy", "copy_of": openecraft_core::model::checks::OWN })).unwrap();
    assert_eq!(copy["checks"]["cables"]["enabled"], false);
    assert!(run(&mut s, "define_check_scheme", json!({ "name": "copy", "copy_of": "project" })).is_err(), "the name is taken");
    assert!(run(&mut s, "define_check_scheme", json!({ "name": "other", "copy_of": "missing" })).is_err());
    assert!(run(&mut s, "define_check_scheme", json!({ "name": " " })).is_err());
    let left = run(&mut s, "delete_check_scheme", json!({ "name": openecraft_core::model::checks::OWN })).unwrap();
    assert_eq!(left["scheme"], "", "the project uses none");
    assert_eq!(left["schemes"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "delete_check_scheme", json!({ "name": "missing" })).is_err());
}

#[test]
fn the_scheme_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "define_check_scheme", json!({ "name": "strict" }), true, &[]);
    let prj = step(&p, &prj, "use_check_scheme", json!({ "name": "strict" }), true, &[]);
    let prj = step(&p, &prj, "set_check", json!({ "name": "wires", "severity": "warning" }), true, &[]);
    step(&p, &prj, "delete_check_scheme", json!({ "name": "strict" }), true, &[]);
}

/// A check of the trade `fluid` that always finds one message.
struct Leaks;

impl crate::Plugin for Leaks {
    fn info(&self) -> crate::Info {
        crate::Info { id: "leaks".into(), name: crate::Text::Borrowed("Leaks"), version: "1".into(), description: crate::Text::Borrowed("") }
    }

    fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
        reg.check("leaks", "Leaks", |_, _| Ok(vec![Issue::plain(Severity::Warning, "A hose leaks", None)])).check_trade("fluid");
        Ok(())
    }
}

#[test]
fn a_scheme_keeping_only_electrical_drops_the_findings_of_a_fluid_check() {
    let mut s = with_findings();
    s.plugins.add(&Leaks, crate::Origin::BuiltIn).unwrap();
    let listed = s.plugins.checks().map(|c| (c.name.clone(), c.trade.clone())).collect::<Vec<_>>();
    assert!(listed.contains(&("leaks".into(), "fluid".into())) && listed.contains(&("devices".into(), "electrical".into())));
    let found = issues(&s);
    assert!(found.iter().any(|i| i.check == "leaks") && found.iter().any(|i| i.check == "devices"));

    run(&mut s, "define_check_scheme", json!({ "name": "electrical" })).unwrap();
    run(&mut s, "use_check_scheme", json!({ "name": "electrical" })).unwrap();
    let shown = run(&mut s, "set_check_scheme_trades", json!({ "name": "electrical", "trades": "Electrical, electrical" })).unwrap();
    assert_eq!(shown["trades"], json!(["electrical"]));
    let found = issues(&s);
    assert!(!found.iter().any(|i| i.check == "leaks"), "the fluid check runs no more");
    assert!(found.iter().any(|i| i.check == "devices"), "the electrical one does");
    let reloaded = Project::from_json(&s.project().unwrap().to_json()).unwrap();
    assert!(!s.plugins.check(&reloaded, &Analysis::build(&reloaded)).iter().any(|i| i.check == "leaks"), "the trades are saved with the scheme");

    // A check of no trade runs under every scheme; empty keeps every trade again.
    assert!(s.plugins.checks().any(|c| c.trade.is_empty() && c.runs(s.project().unwrap())));
    run(&mut s, "set_check_scheme_trades", json!({ "name": "electrical", "trades": "" })).unwrap();
    assert!(issues(&s).iter().any(|i| i.check == "leaks"));
    assert!(run(&mut s, "set_check_scheme_trades", json!({ "name": "electrical", "trades": "fluid power" })).is_err());
    assert!(run(&mut s, "set_check_scheme_trades", json!({ "name": "missing", "trades": "fluid" })).is_err());
}

#[test]
fn the_checks_of_the_built_in_plugins_have_their_trades() {
    let s = demo_session();
    let trade = |name: &str| s.plugins.checks().find(|c| c.name == name).expect("registered").trade.clone();
    let names = ["panel_layout", "panel_manufacturing", "duct_fill", "lighting", "emergency_lighting", "daylight", "buildings"];
    assert_eq!(names.map(trade), ["mechanical", "mechanical", "mechanical", "installation", "installation", "installation", "installation"]);
}

#[test]
fn a_scheme_with_trades_is_written_in_the_newest_format() {
    let mut prj = Project::default();
    let id = prj.check_settings.add(CheckScheme { name: "electrical".into(), ..CheckScheme::default() });
    assert!(prj.file_format() < openecraft_core::model::NEWEST_FORMAT, "0.1.7 reads a scheme without trades as it is");
    prj.check_settings.schemes.iter_mut().find(|s| s.id == id).unwrap().trades = vec!["electrical".into()];
    assert_eq!(prj.file_format(), openecraft_core::model::NEWEST_FORMAT, "0.1.7 would drop the trades on a save");
}
