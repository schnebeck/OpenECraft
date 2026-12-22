use super::*;
use crate::builtin::step_testing::{refused, setup, step};
use crate::Plugins;
use openecraft_core::model::Project;

fn by_location() -> Value {
    json!({
        "name": "by_location",
        "title": "By location",
        "root": "device",
        "levels": [{ "by": { "format": "device.location" } }],
        "columns": [{ "header": "Tag", "format": "device.tag" }],
        "inputs": [{ "name": "text", "label": "Search", "of": ["device.tag"] }]
    })
}

fn text(def: &Value) -> Value {
    json!({ "definition": def.to_string() })
}

/// The answer of a tool of [`crate::output`] about `prj`, which it leaves as it is.
fn tool(p: &Plugins, prj: &Project, name: &str, args: Value) -> Value {
    let tool = crate::output::find(name).unwrap();
    let args = args.as_object().unwrap();
    crate::params::check(tool.params, args).unwrap();
    assert_eq!(crate::output::effect_of(tool, args), crate::Effect::Read, "{name}");
    let mut work = prj.clone();
    let v = (tool.run)(p, Some(&mut work), &Args(args), &mut crate::output::NoFiles).unwrap();
    assert!(&work == prj, "{name} changed the project");
    v
}

#[test]
fn a_defined_view_is_stored_listed_run_and_undone() {
    let (p, prj) = setup();
    let names = |prj: &Project| tool(&p, prj, "list_views", json!({})).as_array().unwrap().iter().map(|v| (v["name"].as_str().unwrap().to_string(), v["project"] == true)).collect::<Vec<_>>();
    let shipped = ["devices_by_structure", "devices_by_type", "pages", "pages_by_structure", "connections", "cables", "messages", "comments"].map(|n| (n.to_string(), false));
    assert_eq!(names(&prj), shipped);

    // `step` also undoes and redoes the command.
    let stored = step(&p, &prj, "define_view", text(&by_location()), true, &[]);
    assert_eq!(stored.forms.view_defs.len(), 1);
    assert_eq!(names(&stored), [&shipped[..], &[("by_location".to_string(), true)]].concat());
    let listed = tool(&p, &stored, "list_views", json!({}))[shipped.len()].clone();
    assert_eq!(listed, json!({ "name": "by_location", "title": "By location", "root": "device", "project": true, "inputs": [{ "name": "text", "label": "Search" }] }));
    let ran = tool(&p, &stored, "run_view", json!({ "view": "by_location" }));
    assert!(!ran["groups"].as_array().unwrap().is_empty(), "{ran}");
    assert_eq!(ran, tool(&p, &prj, "run_view", text(&by_location())), "a definition runs without being stored");

    let mut renamed = by_location();
    renamed["title"] = json!("");
    let replaced = step(&p, &stored, "define_view", text(&renamed), true, &[]);
    assert_eq!(replaced.forms.view_defs.len(), 1);
    assert_eq!(tool(&p, &replaced, "list_views", json!({}))[shipped.len()]["title"], "by_location", "the name stands for a missing title");
    let gone = step(&p, &replaced, "delete_view", json!({ "name": "by_location" }), true, &[]);
    assert!(gone.forms.view_defs.is_empty());
}

#[test]
fn a_format_that_fails_at_an_object_is_named_and_the_view_is_stored() {
    let (p, mut prj) = setup();
    let command = p.command("define_view").unwrap();
    let mut run = |def: &Value| p.run(command, &mut prj, text(def).as_object().unwrap()).unwrap();
    assert_eq!(run(&by_location()), json!({ "name": "by_location", "definitions": 1, "error": null }));
    let mut failing = by_location();
    failing["levels"] = json!([{ "by": { "format": "device.no_such_property" } }]);
    let answer = run(&failing);
    assert!(answer["error"].as_str().is_some_and(|e| e.contains("no_such_property")), "{answer}");
    assert_eq!(prj.forms.view_defs[0].levels.len(), 1);
}

#[test]
fn define_view_refuses_bad_names_shipped_names_and_broken_formats_without_a_step() {
    let (p, prj) = setup();
    let with = |key: &str, v: Value| {
        let mut def = by_location();
        def[key] = v;
        refused(&p, &prj, "define_view", text(&def))
    };
    assert_eq!(with("name", json!("By location")), "The name of a view definition must be snake_case: By location");
    assert_eq!(with("name", json!("")), "The name of a view definition must be snake_case: ");
    assert_eq!(with("name", json!("devices_by_type")), "devices_by_type is the name of a built-in view");
    assert_eq!(with("root", json!("function")), "A view cannot list this kind of object yet");
    let mut pages = by_location();
    (pages["root"], pages["levels"]) = (json!("page"), json!([{ "by": "type" }]));
    assert_eq!(refused(&p, &prj, "define_view", text(&pages)), "A level of the view does not group this kind of object");
    assert!(with("filter", json!("device.parts &")).contains("The formula ends too early"));
    assert!(with("levels", json!([{ "by": { "format": "" } }])).contains("need a format"));
    assert!(refused(&p, &prj, "define_view", json!({ "definition": "{" })).starts_with("Invalid view definition: "));
}

#[test]
fn delete_view_refuses_an_unknown_name() {
    let (p, prj) = setup();
    let e = refused(&p, &prj, "delete_view", json!({ "name": "nope" }));
    assert_eq!(e, "No view definition named nope");
    assert_eq!(crate::kind_of(&e), crate::ErrorKind::NotFound);
    assert!(refused(&p, &prj, "delete_view", json!({ "name": "devices_by_type" })).contains("devices_by_type"), "a shipped view is none of the project");
}

#[test]
fn the_context_commands_of_the_area_are_typed() {
    for c in CTX_COMMANDS {
        assert!(crate::builtin::TYPED.contains(&c.name), "{}", c.name);
    }
}
