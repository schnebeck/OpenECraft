use super::*;
use crate::builtin::testing::{new_session, run, with_project};
use openecraft_core::project_templates::builtin;

#[test]
fn the_open_project_becomes_a_template() {
    let mut s = new_session();
    let t = run(&mut s, "set_template", json!({ "name": "Pump", "description": "One pump" })).unwrap();
    assert_eq!(t["name"], "Pump");
    run(&mut s, "set_template_parameter", json!({ "name": "POWER_KW", "label": "Rated power", "unit": "kW", "default": "2.2", "number": true })).unwrap();
    run(&mut s, "set_template_parameter", json!({ "name": "REPORTS", "default": "yes", "choices": "yes, no" })).unwrap();
    let t = run(&mut s, "set_template_formula", json!({ "name": "CURRENT", "formula": "round(POWER_KW * 2, 1)", "unit": "A" })).unwrap();
    assert_eq!(t["formulas"][0]["value"], "4.4");
    assert_eq!(t["parameters"][1]["choices"], json!(["yes", "no"]));
    let pg = run(&mut s, "set_page", json!({ "page": "1", "condition": "REPORTS=yes" })).unwrap();
    assert_eq!(pg["condition"], "REPORTS=yes");
    assert_eq!(run(&mut s, "get_template", json!({})).unwrap()["pages"], json!([{ "page": "1", "condition": "REPORTS=yes" }]));

    // Mistakes are refused and leave the template as it was.
    assert!(run(&mut s, "set_page", json!({ "page": "1", "condition": "SIZE=big" })).unwrap_err().contains("SIZE"));
    assert!(run(&mut s, "set_template_formula", json!({ "name": "LOSS", "formula": "CURRENT *" })).unwrap_err().starts_with("LOSS: "));
    assert!(run(&mut s, "set_template_formula", json!({ "name": "EMPTY" })).unwrap_err().contains("needs its formula"));
    assert!(run(&mut s, "set_template_parameter", json!({ "name": "2X" })).unwrap_err().contains("no valid name"));
    assert!(run(&mut s, "remove_template_parameter", json!({ "name": "POWER_KW" })).unwrap_err().contains("POWER_KW"), "still used by CURRENT");
    run(&mut s, "remove_template_parameter", json!({ "name": "CURRENT" })).unwrap();
    let t = run(&mut s, "remove_template_parameter", json!({ "name": "POWER_KW" })).unwrap();
    assert_eq!(t["parameters"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "remove_template_parameter", json!({ "name": "POWER_KW" })).unwrap_err().contains("no parameter POWER_KW"));
    assert_eq!(s.project().unwrap().pages[0].condition, "REPORTS=yes");
}

#[test]
fn a_bundled_template_shows_its_sizing() {
    let mut s = with_project(builtin("Motor starter direct on line").unwrap());
    let t = run(&mut s, "get_template", json!({})).unwrap();
    assert_eq!(t["problems"], json!([]));
    let current = t["formulas"].as_array().unwrap().iter().find(|f| f["name"] == "CURRENT").unwrap();
    assert_eq!(current["value"], "14.6");
    assert_eq!(t["pages"].as_array().unwrap().len(), 4, "the report pages");
}

#[test]
fn the_template_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "set_template", json!({ "name": "Pump", "description": "One pump" }), true, &[]);
    let prj = step(&p, &prj, "set_template_parameter", json!({ "name": "POWER_KW", "default": "2.2", "number": true }), true, &[]);
    let prj = step(&p, &prj, "set_template_formula", json!({ "name": "CURRENT", "formula": "round(POWER_KW * 2, 1)" }), true, &[]);
    step(&p, &prj, "remove_template_parameter", json!({ "name": "CURRENT" }), true, &[]);
}

#[test]
fn a_design_specification_replaces_the_project_in_one_step() {
    let spec: Value = serde_json::from_str(openecraft_core::design_spec::SAMPLE).unwrap();
    let mut s = new_session();
    let r = run(&mut s, "generate_from_specification", json!({ "specification": spec })).unwrap();
    assert_eq!(r["name"], "Conveyor line 3");
    assert!(r["devices"].as_u64().unwrap() > 20);
    assert!(r["pages"].as_array().unwrap().iter().any(|p| p["description"] == "Supply"));

    let mut c = crate::builtin::step_testing::Chain::new(openecraft_core::sample::demo_project());
    c.step("generate_from_specification", json!({ "specification": spec }));
    assert_eq!(c.prj.info.name, "Conveyor line 3");

    let before = s.project().unwrap().clone();
    let e = run(&mut s, "generate_from_specification", json!({ "specification": { "loads": [{ "tag": "M1", "power_kw": 0 }] } })).unwrap_err();
    assert!(e.contains("M1"), "{e}");
    assert!(run(&mut s, "generate_from_specification", json!({ "specification": { "loads": [], "colour": 1 } })).unwrap_err().contains("colour"));
    assert_eq!(s.project().unwrap(), &before);
}

#[test]
fn a_design_specification_comes_as_a_sheet_too() {
    let mut s = new_session();
    let r = run(&mut s, "generate_from_specification", json!({ "sheet": openecraft_core::design_spec::SAMPLE_SHEET })).unwrap();
    assert_eq!(r["name"], "Conveyor line 3");
    assert!(r["pages"].as_array().unwrap().iter().any(|p| p["description"] == "Valve Air blast"));
    let both = json!({ "sheet": "tag\nM1\n", "specification": { "loads": [] } });
    assert!(run(&mut s, "generate_from_specification", both).unwrap_err().contains("either"));
    assert!(run(&mut s, "generate_from_specification", json!({})).unwrap_err().contains("either"));
}

#[test]
fn the_template_commands_are_typed() {
    let (p, _) = crate::builtin::step_testing::setup();
    for c in CTX_COMMANDS {
        assert!(p.command(c.name).unwrap().ctx.is_some(), "{}", c.name);
        assert!(crate::builtin::TYPED.contains(&c.name), "{} is not typed", c.name);
    }
}
