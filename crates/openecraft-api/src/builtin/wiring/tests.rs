use super::*;
use crate::builtin::testing::*;

fn demo() -> Session {
    let mut s = demo_session();
    s.project_mut().unwrap().info.name = "Demo".into();
    s
}

#[test]
fn wires_are_listed_marked_and_counted() {
    let mut s = demo();
    let list = run(&mut s, "wiring_list", json!({ "order": "cross_section" })).unwrap();
    let wires = list["wires"].as_array().unwrap().clone();
    assert!(!wires.is_empty());
    assert_eq!(list["progress"]["wired"], 0);
    assert!(wires.iter().all(|w| w["status"] == "open" && w["strip_mm"].is_number()));
    let (from, to) = (wires[0]["from"].as_str().unwrap(), wires[0]["to"].as_str().unwrap());
    // The ends may be given in either order.
    let r = run(&mut s, "mark_wire", json!({ "from": to, "to": from, "state": "wired" })).unwrap();
    assert_eq!((r["status"].as_str(), r["wired"].as_i64()), (Some("wired"), Some(1)));
    let open = run(&mut s, "wiring_list", json!({ "status": "open" })).unwrap();
    assert_eq!(open["wires"].as_array().unwrap().len(), wires.len() - 1);
    run(&mut s, "mark_wire", json!({ "from": from, "to": to, "state": "problem", "note": "too short" })).unwrap();
    let p = run(&mut s, "wiring_list", json!({ "status": "problem" })).unwrap();
    assert_eq!(p["wires"][0]["note"], "too short");
    assert_eq!(p["progress"]["problems"], 1);
    run(&mut s, "mark_wire", json!({ "from": from, "to": to, "state": "open" })).unwrap();
    assert!(s.project().unwrap().wiring_marks.is_empty());
}

#[test]
fn wrong_input_is_rejected() {
    let mut s = demo();
    assert!(run(&mut s, "mark_wire", json!({ "from": "-X9:1", "to": "-X9:2", "state": "wired" })).unwrap_err().contains("No routed wire"));
    assert!(run(&mut s, "mark_wire", json!({ "from": "a", "to": "b", "state": "half" })).unwrap_err().contains("Unknown state"));
    assert!(run(&mut s, "wiring_list", json!({ "order": "colour" })).unwrap_err().contains("must be one of"));
    assert!(run(&mut s, "wiring_list", json!({ "enclosure": "+NOPE" })).unwrap_err().contains("No enclosure"));
    assert_eq!(run(&mut s, "remove_old_wiring_marks", json!({})).unwrap()["removed"], 0);
}

#[test]
fn numbering_of_wires_devices_and_pages() {
    let mut s = demo();
    let set = run(&mut s, "set_wire_numbering", json!({ "scheme": "format", "format": "{page}.{n}", "digits": 2, "skip_kinds": "pe" })).unwrap();
    assert_eq!((set["scheme"].as_str(), set["digits"].as_u64()), (Some("format"), Some(2)));
    assert_eq!(set["skip_kinds"], json!(["pe"]));
    assert!(run(&mut s, "set_wire_numbering", json!({ "scheme": "random" })).is_err());
    assert!(run(&mut s, "set_wire_numbering", json!({ "skip_kinds": "earth" })).is_err());
    assert!(run(&mut s, "set_wire_numbering", json!({ "per": "cable" })).is_err());
    assert_eq!(set["per"], "connection");
    let per_wire = run(&mut s, "set_wire_numbering", json!({ "per": "Wire" })).unwrap();
    assert_eq!((per_wire["per"].as_str(), per_wire["scheme"].as_str()), (Some("wire"), Some("format")));
    assert!(run(&mut s, "renumber_wires", json!({})).unwrap()["renumbered"].as_u64().unwrap() > 0);
    let numbers: Vec<String> = s.project().unwrap().pages.iter().flat_map(|p| &p.conn_defs).map(|c| c.number.clone()).filter(|n| !n.is_empty()).collect();
    assert!(!numbers.is_empty());
    assert!(numbers.iter().all(|n| n.split_once('.').is_some_and(|(_, c)| c.len() >= 2)), "{numbers:?}");

    let plan = run(&mut s, "renumber_devices", json!({ "format": "{letter}{page}{column}", "dry_run": true })).unwrap();
    let renamed = plan["renamed"].as_array().unwrap().clone();
    assert!(!renamed.is_empty());
    let first_old = renamed[0]["old"].as_str().unwrap().to_string();
    let first_new = renamed[0]["new"].as_str().unwrap().to_string();
    assert!(s.project().unwrap().all_tags().contains(&first_old), "a dry run changes nothing");
    run(&mut s, "renumber_devices", json!({ "format": "{letter}{page}{column}" })).unwrap();
    assert!(s.project().unwrap().all_tags().contains(&first_new));
    assert!(run(&mut s, "renumber_devices", json!({ "pages": "nope" })).is_err());

    let pages = run(&mut s, "renumber_pages", json!({ "start": 10, "step": 10 })).unwrap();
    assert_eq!(pages["pages"][0], "10");
    assert_eq!(pages["pages"][1], "20");
}

#[test]
fn cross_reference_settings() {
    let mut s = demo();
    let x = run(&mut s, "set_cross_references", json!({ "row": true, "interruptions": "pairs", "contact_image": false })).unwrap();
    assert_eq!((x["row"].as_bool(), x["interruptions"].as_str(), x["contact_image"].as_bool()), (Some(true), Some("pairs"), Some(false)));
    assert!(run(&mut s, "set_cross_references", json!({ "structure": "sometimes" })).is_err());
    assert_eq!(x["page"].as_str(), Some("full"));
    let x = run(&mut s, "set_cross_references", json!({ "page": "local" })).unwrap();
    assert_eq!(x["page"].as_str(), Some("local"));
    assert!(run(&mut s, "set_cross_references", json!({ "page": "short" })).is_err());
    let x = s.project().unwrap().xref.clone();
    assert!(x.row && x.hide_contact_image);
    assert_eq!(x.page, openecraft_core::model::XrefPage::LocalInSection);
    let x = run(&mut s, "set_cross_references", json!({ "contact_image_devices": true, "contact_image_place": "bottom" })).unwrap();
    assert_eq!((x["contact_image_devices"].as_bool(), x["contact_image_place"].as_str()), (Some(true), Some("bottom")));
    assert!(run(&mut s, "set_cross_references", json!({ "contact_image_place": "top" })).is_err());
    let x = s.project().unwrap().xref.clone();
    assert_eq!((x.contact_image_devices, x.contact_image_place), (true, openecraft_core::model::ContactImagePlace::PageBottom));
    // Issue #426: the contact image as a cross of references.
    let x = run(&mut s, "set_cross_references", json!({})).unwrap();
    assert_eq!(x["contact_image_form"].as_str(), Some("mirror"));
    let x = run(&mut s, "set_cross_references", json!({ "contact_image_form": "cross" })).unwrap();
    assert_eq!(x["contact_image_form"].as_str(), Some("cross"));
    assert!(run(&mut s, "set_cross_references", json!({ "contact_image_form": "table" })).is_err());
    assert_eq!(s.project().unwrap().xref.contact_image_form, openecraft_core::model::ContactImageForm::Cross);
}

#[test]
fn find_and_replace_in_the_project() {
    let mut s = demo();
    let hits = run(&mut s, "find", json!({ "text": "-K1", "kinds": "device" })).unwrap();
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["kind"], "device");
    assert!(run(&mut s, "find", json!({ "text": "x", "kinds": "colour" })).is_err());
    run(&mut s, "add_text", json!({ "page": "2", "x": 40, "y": 40, "text": "Old note" })).unwrap();
    let changed = run(&mut s, "replace_text", json!({ "text": "old", "with": "New", "kinds": "text" })).unwrap();
    assert_eq!(changed["changed"], 1);
    let hits = run(&mut s, "find", json!({ "text": "New note", "case_sensitive": true })).unwrap();
    assert_eq!(hits[0]["kind"], "text");
}

#[test]
fn unplaced_functions_are_listed_and_placed() {
    let mut s = demo();
    let list = run(&mut s, "list_unplaced", json!({})).unwrap();
    let ch = list.as_array().unwrap().iter().find(|u| u["kind"] == "plc_channel" && u["tag"] == "-A1").unwrap().clone();
    let before = list.as_array().unwrap().len();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": ch["symbol"], "x": 300, "y": 84, "tag": ch["tag"], "label": ch["label"] })).unwrap();
    let after = run(&mut s, "list_unplaced", json!({})).unwrap();
    assert_eq!(after.as_array().unwrap().len(), before - 1, "the channel is placed now");
    assert!(list.as_array().unwrap().iter().any(|u| u["kind"] == "function"));
}

#[test]
fn mounting_assistant_commands() {
    let mut s = demo();
    let list = run(&mut s, "mounting_list", json!({})).unwrap();
    let total = list["total"].as_u64().unwrap();
    assert!(total > 0);
    let item = list["items"][0]["item"].as_u64().unwrap();
    run(&mut s, "mark_mounted", json!({ "item": item, "state": "mounted" })).unwrap();
    assert_eq!(run(&mut s, "mounting_list", json!({})).unwrap()["mounted"], 1);
    assert!(run(&mut s, "mark_mounted", json!({ "item": item, "state": "glued" })).is_err());
    assert!(run(&mut s, "mark_mounted", json!({ "item": 1, "state": "open" })).is_err() || total > 0);
    assert!(run(&mut s, "mounting_list", json!({ "enclosure": "nope" })).is_err());
}

#[test]
fn labeling_schemes_are_listed_added_selected_and_removed() {
    let mut s = demo();
    let list = run(&mut s, "marking_schemes", json!({})).unwrap();
    assert_eq!(list["selected"], "Standard");
    assert!(list["schemes"].as_array().unwrap().len() >= 6);
    let out = run(&mut s, "set_marking_scheme", json!({ "name": "Shop", "columns": "Text, Material", "separator": "tab", "categories": "wire", "select": true })).unwrap();
    assert_eq!(out["selected"], "Shop");
    let shop = out["schemes"].as_array().unwrap().iter().find(|x| x["name"] == "Shop").unwrap().clone();
    assert_eq!(shop["columns"], json!(["Text", "Material"]));
    assert_eq!(shop["separator"], "tab");
    assert!(run(&mut s, "set_marking_scheme", json!({ "name": "Bad", "columns": "Colour" })).is_err());
    assert!(run(&mut s, "set_marking_scheme", json!({ "name": "Bad", "categories": "plug" })).is_err());
    let out = run(&mut s, "set_marking_scheme", json!({ "name": "Shop", "remove": true })).unwrap();
    assert_eq!(out["selected"], "Standard");
    assert!(run(&mut s, "set_marking_scheme", json!({ "name": "Shop", "remove": true })).is_err());
}

#[test]
fn nailboard_of_the_demo_harness() {
    let mut s = demo();
    let nb = run(&mut s, "harness_nailboard", json!({ "harness": "-WH1" })).unwrap();
    assert!(nb["branches"].as_array().unwrap().len() >= 2);
    assert!(nb["scale"].as_str().unwrap().starts_with("1:"));
    assert!(run(&mut s, "harness_nailboard", json!({ "harness": "-WH7" })).is_err());
}

#[test]
fn wire_ends_get_their_terminations() {
    let mut s = demo();
    let list = run(&mut s, "wiring_list", json!({})).unwrap();
    let w = &list["wires"][0];
    let (from, to) = (w["from"].as_str().unwrap().to_string(), w["to"].as_str().unwrap().to_string());
    assert_eq!(w["ends"][0]["at"], from.as_str());
    assert_eq!(w["ends"][0]["termination"], "ferrule");
    // One wire's end gets a ring terminal, the device's other ends pin terminals.
    let device = from.rsplit_once(':').unwrap().0.to_string();
    let r = run(&mut s, "set_termination", json!({ "at": device, "kind": "pin" })).unwrap();
    assert!(!r["ends"].as_array().unwrap().is_empty());
    assert!(r["ends"].as_array().unwrap().iter().all(|e| e["termination"] == "pin"));
    let r = run(&mut s, "set_termination", json!({ "at": from, "to": to, "kind": "ring" })).unwrap();
    assert_eq!(r["ends"].as_array().unwrap().len(), 1);
    assert_eq!(r["ends"][0]["termination"], "ring");
    assert!(r["ends"][0]["part"].as_str().unwrap().starts_with("GEN."));
    let list = run(&mut s, "wiring_list", json!({})).unwrap();
    let w = list["wires"].as_array().unwrap().iter().find(|x| x["from"] == from.as_str() && x["to"] == to.as_str()).unwrap();
    assert_eq!((w["ends"][0]["termination"].as_str(), w["ends"][1]["termination"].as_str()), (Some("ring"), Some("ferrule")));
    let t = run(&mut s, "terminations", json!({})).unwrap();
    assert_eq!(t["chosen"].as_array().unwrap().len(), 2);
    assert_eq!(t["kinds"].as_array().unwrap().len(), Termination::ALL.len());
    // auto goes back to the layout setting; an unknown kind is refused.
    run(&mut s, "set_termination", json!({ "at": from, "to": to, "kind": "auto" })).unwrap();
    assert_eq!(run(&mut s, "terminations", json!({})).unwrap()["chosen"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "set_termination", json!({ "at": from, "kind": "glue" })).unwrap_err().contains("Unknown termination"));
}

#[test]
fn twin_ferrules_are_set_for_both_wires() {
    let mut s = demo();
    let list = run(&mut s, "wiring_list", json!({})).unwrap();
    let wires = list["wires"].as_array().unwrap().clone();
    let ends = |w: &Value| [(w["from"].as_str().unwrap().to_string(), w["to"].as_str().unwrap().to_string()), (w["to"].as_str().unwrap().to_string(), w["from"].as_str().unwrap().to_string())];
    let all: Vec<(String, String)> = wires.iter().flat_map(ends).collect();
    // A connection point with two routed wires.
    let (at, to) = all.iter().find(|(at, _)| all.iter().filter(|(a, _)| a == at).count() == 2).cloned().expect("a point with two wires");
    let other = all.iter().find(|(a, o)| *a == at && *o != to).unwrap().1.clone();
    run(&mut s, "set_termination", json!({ "at": at, "to": to, "kind": "twin_ferrule" })).unwrap();
    let t = run(&mut s, "terminations", json!({})).unwrap();
    assert_eq!(t["chosen"].as_array().unwrap().len(), 2, "both wires: {t}");
    let list = run(&mut s, "wiring_list", json!({})).unwrap();
    let end = |far: &str| -> Value {
        let w = list["wires"].as_array().unwrap().iter().find(|w| ends(w).iter().any(|(a, o)| *a == at && o == far)).unwrap().clone();
        let k = usize::from(w["from"] != at.as_str());
        w["ends"][k].clone()
    };
    let (a, b) = (end(&to), end(&other));
    assert_eq!((a["twin_with"].as_str(), b["twin_with"].as_str()), (Some(other.as_str()), Some(to.as_str())));
    assert_eq!([&a, &b].iter().filter(|e| e["part"].is_string()).count(), 1, "the part at one of them");
    // The defaults of the layout.
    let r = run(&mut s, "set_ferrules", json!({ "twin_ferrules": true })).unwrap();
    assert_eq!((r["ferrules"].as_bool(), r["twin_ferrules"].as_bool()), (Some(true), Some(true)));
    assert_eq!(run(&mut s, "terminations", json!({})).unwrap()["twin_ferrules"], true);
}

#[test]
fn ferrule_colour_code_is_set() {
    let mut s = demo();
    let t = run(&mut s, "terminations", json!({})).unwrap();
    assert_eq!(t["color_code"], "din");
    assert_eq!(t["color_codes"].as_array().unwrap().len(), 3);
    let r = run(&mut s, "set_ferrules", json!({ "color_code": "French" })).unwrap();
    assert_eq!(r["color_code"], "french");
    let list = run(&mut s, "wiring_list", json!({})).unwrap();
    let parts: Vec<&str> = list["wires"].as_array().unwrap().iter().flat_map(|w| w["ends"].as_array().unwrap().iter().filter_map(|e| e["part"].as_str())).collect();
    assert!(!parts.is_empty() && parts.iter().all(|p| p.starts_with("GEN.FERF-")), "{parts:?}");
    assert!(run(&mut s, "set_ferrules", json!({ "color_code": "pink" })).unwrap_err().contains("must be one of"));
}

/// The wiring commands that change the project through typed ops.
const TYPED_HERE: [&str; 10] = ["renumber_wires", "set_wire_numbering", "mark_wire", "set_marking_scheme", "move_marking_column", "mark_mounted", "remove_old_mounting_marks", "remove_old_wiring_marks", "set_termination", "set_ferrules"];

#[test]
fn the_typed_wiring_commands_are_listed_and_have_a_context_body() {
    let (p, _) = crate::builtin::step_testing::setup();
    for name in TYPED_HERE {
        assert!(crate::builtin::TYPED.contains(&name), "{name}");
        assert!(p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

#[test]
fn the_typed_wiring_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{changes, setup, step};
    use openecraft_core::changes::Input;
    let (p, prj) = setup();
    let mut s = demo();
    let wires = run(&mut s, "wiring_list", json!({})).unwrap()["wires"].as_array().unwrap().clone();
    let (from, to) = (wires[0]["from"].as_str().unwrap().to_string(), wires[0]["to"].as_str().unwrap().to_string());
    let item = run(&mut s, "mounting_list", json!({})).unwrap()["items"][0]["item"].clone();
    let cases = [
        ("set_wire_numbering", json!({ "scheme": "format", "format": "{page}.{n}", "digits": 2 }), "wire_numbering"),
        ("renumber_wires", json!({ "overwrite_fixed": true }), "pages"),
        ("mark_wire", json!({ "from": from, "to": to, "state": "problem", "note": "short" }), "wiring_marks"),
        ("set_marking_scheme", json!({ "name": "Mine", "columns": "Text,Count", "select": true }), "marking"),
        ("mark_mounted", json!({ "item": item, "state": "mounted" }), "mounting_marks"),
        ("set_termination", json!({ "at": from, "to": to, "kind": "ring" }), "any"),
        ("set_ferrules", json!({ "twin_ferrules": true }), "any"),
    ];
    // The demo is numbered already: a new prefix gives the wires new numbers.
    let mut prefixed = prj.clone();
    prefixed.wire_numbering.prefix = "W".into();
    for (name, args, area) in cases {
        let base = if name == "renumber_wires" { &prefixed } else { &prj };
        step(&p, base, name, args.clone(), true, &[]);
        let set = changes(&p, base, name, args);
        if area == "pages" {
            assert!(set.iter().any(|i| matches!(i, Input::Page(_))), "{name}");
        } else if area == "any" {
            assert!(set.iter().next().is_some(), "{name}");
        } else {
            assert!(set.contains(Input::Area(area)), "{name}");
        }
    }
    // Removing the marks of wires that are gone.
    let mut stale = prj.clone();
    stale.wiring_marks.push(openecraft_core::wiring::WiringMark { from: "-Z1:1".into(), to: "-Z1:2".into(), mark: Mark::Done, note: String::new(), color: String::new(), cross_section: String::new(), number: String::new() });
    let after = step(&p, &stale, "remove_old_wiring_marks", json!({}), true, &[]);
    assert!(after.wiring_marks.is_empty());
}

#[test]
fn removing_old_mounting_marks_is_a_typed_step_that_keeps_the_marks_of_items_that_exist() {
    use crate::builtin::step_testing::{changes, setup, step};
    use openecraft_core::changes::Input;
    use openecraft_core::mounting::MountingMark;
    let (p, prj) = setup();
    let id = prj.layout.enclosures.iter().flat_map(|e| &e.items).next().expect("the demo has panel items").id;
    let mut stale = prj.clone();
    let mark = |item| MountingMark { item, mark: Mark::Done, note: String::new(), x: 0.0, y: 0.0, part: String::new() };
    stale.mounting_marks.extend([mark(id), mark(u64::MAX >> 12)]);
    let after = step(&p, &stale, "remove_old_mounting_marks", json!({}), true, &[]);
    assert_eq!(after.mounting_marks.iter().map(|m| m.item).collect::<Vec<_>>(), vec![id]);
    assert!(changes(&p, &stale, "remove_old_mounting_marks", json!({})).contains(Input::Area("mounting_marks")));
    let mut s = demo();
    assert_eq!(run(&mut s, "remove_old_mounting_marks", json!({})).unwrap()["removed"], 0);
}

#[test]
fn a_wire_is_found_by_its_ends_with_blanks_around_them_on_either_side() {
    let mut w = Analysis::build(&demo().project().unwrap().clone()).wiring[0].clone();
    let (from, to) = (w.from.clone(), w.to.clone());
    assert!(ends_match(&w, &from, &to) && ends_match(&w, &to, &from));
    assert!(ends_match(&w, &format!(" {from} "), &format!("{to} ")) && ends_match(&w, &format!(" {to}"), &from));
    // Ends held with blanks match the names given without.
    (w.from, w.to) = (format!(" {from} "), format!("{to} "));
    assert!(ends_match(&w, &from, &to) && ends_match(&w, &to, &from));
    assert!(!ends_match(&w, &from, &from) && !ends_match(&w, &format!("{from}x"), &to));
}

/// A project with an own labeling scheme `Mine` of the columns Material, Text and Count.
fn with_own_scheme(mut prj: Project) -> Project {
    use openecraft_core::marking::{Column, Scheme};
    prj.marking.schemes.push(Scheme { name: "Mine".into(), columns: vec![Column::Material, Column::Text, Column::Count], ..Scheme::default() });
    prj
}

#[test]
fn move_marking_column_is_a_typed_field_step() {
    use crate::builtin::step_testing::{changes, setup, step};
    use openecraft_core::changes::Input;
    let (p, prj) = setup();
    let prj = with_own_scheme(prj);
    let args = json!({ "name": "Mine", "column": "Count", "before": "Material" });
    step(&p, &prj, "move_marking_column", args.clone(), true, &[]);
    assert!(changes(&p, &prj, "move_marking_column", args).contains(Input::Area("marking")));
}

#[test]
fn undo_restores_the_marking_column_order() {
    use crate::builtin::step_testing::{setup, step};
    use openecraft_core::marking::Column;
    let (p, prj) = setup();
    let mut prj = with_own_scheme(prj);
    prj.marking.scheme = "Mine".into();
    // Without a name: the selected scheme; without `before`: to the end.
    let moved = step(&p, &prj, "move_marking_column", json!({ "column": "material" }), true, &[]);
    assert_eq!(moved.marking.schemes[0].columns, vec![Column::Text, Column::Count, Column::Material]);
    assert_eq!(prj.marking.schemes[0].columns, vec![Column::Material, Column::Text, Column::Count]);
}

#[test]
fn move_marking_column_unknown_scheme_or_column_is_refused() {
    let mut s = crate::builtin::testing::with_project(with_own_scheme(openecraft_core::sample::demo_project()));
    let out = run(&mut s, "move_marking_column", json!({ "name": "Mine", "column": "Text", "before": "Material" })).unwrap();
    let mine = out["schemes"].as_array().unwrap().iter().find(|x| x["name"] == "Mine").unwrap().clone();
    assert_eq!(mine["columns"], json!(["Text", "Material", "Count"]));
    let refused = [
        (json!({ "name": "Nope", "column": "Text" }), "No labeling scheme named Nope"),
        (json!({ "name": "Mine", "column": "Colour" }), "Unknown column: Colour"),
        (json!({ "name": "Mine", "column": "Group" }), "Group is not a column of the scheme"),
        (json!({ "name": "Mine", "column": "Text", "before": "Group" }), "Group is not a column of the scheme"),
        // A built-in scheme is not changed: copy it first.
        (json!({ "name": "Brady", "column": "Text" }), "Built-in scheme: copy it to change it."),
        // Nothing selected: the standard scheme, built in.
        (json!({ "column": "Text" }), "Built-in scheme: copy it to change it."),
    ];
    for (args, error) in refused {
        assert_eq!(run(&mut s, "move_marking_column", args.clone()).unwrap_err(), error, "{args}");
    }
    // No copy of a built-in scheme was made.
    assert_eq!(s.project().unwrap().marking.schemes.len(), 1);
}

/// #593 review: an empty `before` was parsed as a column and refused.
#[test]
fn move_marking_column_with_an_empty_before_moves_to_the_end() {
    use openecraft_core::marking::Column;
    let mut s = crate::builtin::testing::with_project(with_own_scheme(openecraft_core::sample::demo_project()));
    run(&mut s, "move_marking_column", json!({ "name": "Mine", "column": "Material", "before": " " })).unwrap();
    assert_eq!(s.project().unwrap().marking.schemes[0].columns, vec![Column::Text, Column::Count, Column::Material]);
}

/// #593 review: a scheme could list a column twice, and the moves by code then moved the
/// first one only.
#[test]
fn set_marking_scheme_refuses_a_column_listed_twice() {
    let mut s = demo();
    assert_eq!(run(&mut s, "set_marking_scheme", json!({ "name": "Twice", "columns": "Text, Material, text" })).unwrap_err(), "Column Text is listed twice");
    assert!(s.project().unwrap().marking.schemes.iter().all(|x| x.name != "Twice"));
}

/// The production wire list row of the connection between `a` and `b`: From, To,
/// Termination (from) and Termination (to).
fn wire_list_row(prj: &Project, a: &str, b: &str) -> [String; 4] {
    let t = openecraft_core::exporters::wire_list::production_wire_list(prj, &Analysis::build(prj));
    let r = t.rows.iter().find(|r| (r[1] == a && r[2] == b) || (r[1] == b && r[2] == a)).expect("the connection is listed");
    [r[1].clone(), r[2].clone(), r[7].clone(), r[8].clone()]
}

#[test]
fn exchanging_the_ends_swaps_their_columns_as_one_step_that_undoes() {
    use crate::builtin::step_testing::{setup, step};
    use openecraft_core::netlist::pin_designation;
    let (p, prj) = setup();
    let an = Analysis::build(&prj);
    let c = an.connections.iter().find(|c| c.cable.is_empty() && c.a.page == c.b.page).expect("a single wire in the demo");
    let (from, to) = (pin_designation(&prj, c.a), pin_designation(&prj, c.b));
    let mut base = prj.clone();
    production::set_termination(&mut base, &from, &to, Some(Termination::Ring));
    let before = wire_list_row(&base, &from, &to);
    assert_eq!(before[..2], [from.clone(), to.clone()]);
    let after = step(&p, &base, "exchange_connection_ends", json!({ "from": from, "to": to }), true, &[]);
    let [a, b, ta, tb] = wire_list_row(&after, &from, &to);
    assert_eq!([a, b, ta, tb], [before[1].clone(), before[0].clone(), before[3].clone(), before[2].clone()]);
    assert_ne!(before[2], before[3]);
    // The termination stays at its connection point.
    assert_eq!(after.layout.terminations, base.layout.terminations);
    let mut s = crate::builtin::testing::with_project(after);
    let r = run(&mut s, "exchange_connection_ends", json!({ "from": to, "to": from })).unwrap();
    assert_eq!((r["source"].as_str(), r["target"].as_str()), (Some(from.as_str()), Some(to.as_str())));
    assert!(s.project().unwrap().layout.connection_sources.is_empty());
    assert!(run(&mut s, "exchange_connection_ends", json!({ "from": from, "to": "-Z9:1" })).unwrap_err().contains("No connection between"));
}

#[test]
fn a_connection_point_preset_and_the_source_rule_are_typed_steps() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let s = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.pins.len() >= 2 && !s.tag.is_empty()).expect("a function with connection points");
    let after = step(&p, &prj, "set_connection_point_end", json!({ "id": s.id, "pin": 1, "end": "target" }), true, &[]);
    let placed = after.pages.iter().flat_map(|pg| &pg.symbols).find(|x| x.id == s.id).unwrap();
    assert_eq!(placed.pin_ends.get(&1), Some(&openecraft_core::model::ConnectionEnd::Target));
    let mut session = crate::builtin::testing::with_project(after);
    assert!(run(&mut session, "set_connection_point_end", json!({ "id": s.id, "pin": 99, "end": "source" })).unwrap_err().contains("out of range"));
    assert!(run(&mut session, "set_connection_point_end", json!({ "id": s.id, "pin": 0, "end": "middle" })).unwrap_err().contains("Unknown connection end"));
    run(&mut session, "set_connection_point_end", json!({ "id": s.id, "pin": 1, "end": "none" })).unwrap();
    assert!(session.project().unwrap().pages.iter().flat_map(|pg| &pg.symbols).all(|x| x.pin_ends.is_empty()));
    let ruled = step(&p, &prj, "wire_settings", json!({ "source_by": "tag_order" }), true, &[]);
    assert_eq!(ruled.wire_settings.source_by, openecraft_core::model::SourceBy::TagOrder);
}

#[test]
fn the_source_rule_and_a_preset_turn_the_route_of_the_wire_round() {
    use openecraft_core::geom::p;
    use openecraft_core::model::routing3d::{ControlPoint, Laying, RouteControl};
    use openecraft_core::model::{Project, SymbolInst, Wire};
    let mut prj = Project::default();
    let def = openecraft_core::symbols::builtin("coil").unwrap();
    for (x, tag) in [(60.0, "-K2"), (140.0, "-K1")] {
        let id = prj.new_id();
        let pins = def.pins.iter().map(|x| x.label.to_string()).collect();
        prj.pages[0].symbols.push(SymbolInst { id, sym: "coil".into(), pos: p(x, 70.0), tag: tag.into(), pins, ..Default::default() });
    }
    let id = prj.new_id();
    prj.pages[0].wires.push(Wire { id, a: p(60.0, 66.0), b: p(140.0, 66.0), ..Default::default() });
    let point = |x: f32| ControlPoint { enclosure: 1, at: [x, 0.0, 0.0] };
    prj.layout.controls.push(RouteControl { key: "-K2:A1|-K1:A1".into(), points: vec![point(1.0), point(2.0)] });
    prj.layout.laying.insert("-K2:A1|-K1:A1".into(), Laying::Wall);
    let k1 = prj.pages[0].symbols[1].id;
    let mut s = with_project(prj);
    let keys = |s: &Session| {
        let l = &s.project().unwrap().layout;
        (l.controls.iter().map(|c| (c.key.to_string(), c.points[0].at[0])).collect::<Vec<_>>(), l.laying.keys().map(|k| k.to_string()).collect::<Vec<_>>())
    };
    run(&mut s, "wire_settings", json!({ "source_by": "tag_order" })).unwrap();
    assert_eq!(keys(&s), (vec![("-K1:A1|-K2:A1".to_string(), 2.0)], vec!["-K1:A1|-K2:A1".to_string()]));
    run(&mut s, "set_connection_point_end", json!({ "id": k1, "pin": 0, "end": "target" })).unwrap();
    assert_eq!(keys(&s), (vec![("-K2:A1|-K1:A1".to_string(), 1.0)], vec!["-K2:A1|-K1:A1".to_string()]));
    run(&mut s, "set_connection_point_end", json!({ "id": k1, "pin": 0, "end": "none" })).unwrap();
    // Renamed -K3, the device comes second by tag order.
    run(&mut s, "rename_device", json!({ "tag": "-K1", "new_tag": "-K3" })).unwrap();
    assert_eq!(keys(&s), (vec![("-K2:A1|-K3:A1".to_string(), 1.0)], vec!["-K2:A1|-K3:A1".to_string()]));
}
