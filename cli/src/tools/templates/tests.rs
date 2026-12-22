use super::*;
use crate::testing::*;

#[test]
fn projects_start_from_a_parametric_template() {
    let mut s = session();
    let list = run(&mut s, "list_project_templates", json!({})).unwrap();
    let names: Vec<&str> = list["templates"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Motor starter direct on line") && names.contains(&"Machine"), "{names:?}");
    let dol = list["templates"].as_array().unwrap().iter().find(|t| t["name"] == "Motor starter direct on line").unwrap();
    assert_eq!(dol["parameters"][1]["name"], "POWER_KW");
    assert_eq!(dol["optional_pages"].as_array().unwrap().len(), 4);

    let v = run(&mut s, "template_values", json!({ "template": "motor starter direct on line", "values": { "POWER_KW": 7.5 } })).unwrap();
    let value = |n: &str| v["values"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap()["value"].clone();
    assert_eq!((value("CURRENT"), value("PROTECTION")), (json!("14.6"), json!("10 - 16 A")));
    assert!(s.project().is_err(), "nothing started");

    let info = run(&mut s, "new_project", json!({ "template": "Motor starter direct on line", "values": { "POWER_KW": 7.5, "REPORTS": false }, "name": "Line 3" })).unwrap();
    assert_eq!((info["name"].as_str(), info["pages"].as_u64(), info["errors"].as_u64(), info["warnings"].as_u64()), (Some("Line 3"), Some(3), Some(0), Some(0)));
    assert_eq!(s.project().unwrap().devices["-K1"].parts[0].number, "GEN.CT-18A-24DC");
    let err = run(&mut s, "new_project", json!({ "template": "Motor starter direct on line", "values": { "SPEED": 3 }, "discard": true })).unwrap_err();
    assert!(err.contains("no parameter SPEED"), "{err}");
    assert!(run(&mut s, "new_project", json!({ "template": "Nothing", "discard": true })).unwrap_err().contains("Unknown template Nothing"));
}

#[test]
fn templates_of_the_user_are_saved_in_the_folder() {
    let dir = temp_dir("templates-folder");
    let mut s = session();
    run(&mut s, "new_project", json!({ "template": "Motor starter reversing", "edit": true })).unwrap();
    assert!(s.project().unwrap().pages.iter().any(|p| p.condition == "REPORTS=yes"), "the template itself");
    assert!(run(&mut s, "save_project_template", json!({})).unwrap_err().contains("No templates folder"));
    s.templates = Some(dir.clone());
    run(&mut s, "set_template_parameter", json!({ "name": "MOTOR", "default": "Gate" })).unwrap();
    let saved = run(&mut s, "save_project_template", json!({ "description": "Our gates" })).unwrap();
    assert_eq!(saved["name"], "Motor starter reversing");
    assert!(run(&mut s, "save_project_template", json!({})).unwrap_err().contains("exists already"));
    run(&mut s, "save_project_template", json!({ "name": "Gate drive", "overwrite": true })).unwrap();

    let list = run(&mut s, "list_project_templates", json!({})).unwrap();
    let own: Vec<&Value> = list["templates"].as_array().unwrap().iter().filter(|t| t["own"] == true).collect();
    assert_eq!(own.iter().map(|t| t["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Motor starter reversing", "Gate drive"]);
    assert_eq!(own[0]["description"], "Our gates");
    run(&mut s, "new_project", json!({ "template": "Motor starter reversing", "discard": true })).unwrap();
    assert_eq!(s.project().unwrap().info.name, "Gate", "the changed default of the user's copy");

    run(&mut s, "delete_project_template", json!({ "name": "Motor starter reversing" })).unwrap();
    run(&mut s, "new_project", json!({ "template": "Motor starter reversing", "discard": true })).unwrap();
    assert_eq!(s.project().unwrap().info.name, "Conveyor", "the bundled one is back");
    assert!(run(&mut s, "delete_project_template", json!({ "name": "Motor starter reversing" })).unwrap_err().contains("No template"));
}

#[test]
fn a_template_of_the_user_keeps_its_revision_and_date() {
    // #832: drawing sets counting revisions 0, 1, 2.
    let dir = temp_dir("templates-revision");
    let mut s = session();
    s.templates = Some(dir.clone());
    run(&mut s, "new_project", json!({})).unwrap();
    run(&mut s, "set_project_info", json!({ "revision": "0", "date": "2026-12-11" })).unwrap();
    run(&mut s, "save_project_template", json!({ "name": "Rev test" })).unwrap();
    let file = Project::from_json(&std::fs::read_to_string(dir.join("Rev test.oec")).unwrap()).unwrap();
    assert_eq!((file.info.revision.as_str(), file.info.date.as_str()), ("0", "2026-12-11"));
    run(&mut s, "new_project", json!({ "template": "Rev test", "discard": true })).unwrap();
    let info = &s.project().unwrap().info;
    assert_eq!((info.revision.as_str(), info.date.clone()), ("0", crate::tools::today()), "a new project is dated today");
    run(&mut s, "new_project", json!({ "template": "Rev test", "edit": true, "discard": true })).unwrap();
    let info = &s.project().unwrap().info;
    assert_eq!((info.revision.as_str(), info.date.as_str()), ("0", "2026-12-11"), "the template itself");
}

#[test]
fn a_template_of_the_user_passes_its_letter_codes_on() {
    let dir = temp_dir("templates-letter-codes");
    let mut s = session();
    s.templates = Some(dir);
    run(&mut s, "new_project", json!({ "template": "Empty (IEC 60204-1)", "edit": true })).unwrap();
    for (class, code) in [("relay", "QA"), ("contactor", "QA"), ("manual_switch", "SJ")] {
        run(&mut s, "set_letter_code", json!({ "class": class, "code": code })).unwrap();
    }
    run(&mut s, "save_project_template", json!({ "name": "Company A3" })).unwrap();
    run(&mut s, "new_project", json!({ "template": "Company A3", "discard": true })).unwrap();
    let page = s.project().unwrap().pages.iter().find(|p| p.kind == openecraft_core::model::PageKind::Schematic).unwrap().name.clone();
    let coil = run(&mut s, "place_symbol", json!({ "page": page, "symbol": "coil", "x": 40, "y": 40 })).unwrap();
    let pb = run(&mut s, "place_symbol", json!({ "page": page, "symbol": "pb_no", "x": 80, "y": 40 })).unwrap();
    assert_eq!((coil["tag"].as_str(), pb["tag"].as_str()), (Some("-QA1"), Some("-SJ1")));
}

#[test]
fn a_specification_file_replaces_the_project() {
    let dir = temp_dir("design-spec");
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    let sheet = dir.join("line3.csv");
    std::fs::write(&sheet, openecraft_core::design_spec::SAMPLE_SHEET).unwrap();
    let r = run(&mut s, "generate_from_specification_file", json!({ "path": sheet.to_str().unwrap() })).unwrap();
    assert_eq!(r["name"], "Conveyor line 3");
    assert!(s.project().unwrap().devices.contains_key("=PLC-A2"));
    run(&mut s, "undo", json!({})).unwrap();
    assert!(!s.project().unwrap().devices.contains_key("=PLC-A2"), "one step to undo");
    let bad = dir.join("bad.csv");
    std::fs::write(&bad, "tag;kind\nM1;pump\n").unwrap();
    assert!(run(&mut s, "generate_from_specification_file", json!({ "path": bad.to_str().unwrap() })).unwrap_err().contains("pump"));
}
