use crate::builtin::step_testing::{read, refused, setup, step};
use serde_json::{json, Value};

/// The demo project with the page of `-K1` first, its name and the id of `-K1`.
fn k1() -> (crate::Plugins, openecraft_core::model::Project, String, u64) {
    let (p, mut prj) = setup();
    let i = prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    prj.pages.swap(0, i);
    let s = prj.pages[0].symbols.iter().find(|s| s.tag == "-K1").unwrap().id;
    (p, prj.clone(), prj.pages[0].name.clone(), s)
}

fn field<'a>(list: &'a Value, id: u64, name: &str) -> &'a Value {
    list["fields"].as_array().unwrap().iter().find(|f| f["id"] == id && f["field"] == name).unwrap_or_else(|| panic!("{name} of {id} in {list}"))
}

#[test]
fn the_texts_of_a_page_are_listed_by_their_symbol_or_wire_and_field() {
    let (p, prj, page, k1) = k1();
    let all = read(&p, &prj, "list_text_fields", json!({"page": page})).unwrap();
    assert_eq!(all["fields"].as_array().unwrap().len(), openecraft_core::text_fields::page_fields(&prj, 0, None).len(), "every text of the page");
    let only = read(&p, &prj, "list_text_fields", json!({"page": page, "id": k1})).unwrap();
    assert!(only["fields"].as_array().unwrap().iter().all(|f| f["id"] == k1));
    let tag = field(&only, k1, "tag");
    assert_eq!(tag["text"], "-K1");
    assert!(tag["width"].as_f64().unwrap() > 0.0 && tag["format"].is_object(), "{tag}");
    assert!(refused(&p, &prj, "list_text_fields", json!({"page": page, "id": 999_999})).contains("999999"));
}

#[test]
fn a_text_is_moved_formatted_and_reset_as_one_step_each() {
    let (p, prj, page, k1) = k1();
    let page_id = prj.pages[0].id;
    let before = field(&read(&p, &prj, "list_text_fields", json!({"page": page, "id": k1})).unwrap(), k1, "tag").clone();
    let moved = step(&p, &prj, "move_text", json!({"page": page, "id": k1, "field": "tag", "dx": 8, "dy": -4}), true, &[page_id]);
    let after = field(&read(&p, &moved, "list_text_fields", json!({"page": page, "id": k1})).unwrap(), k1, "tag").clone();
    let d = |k: &str| after[k].as_f64().unwrap() - before[k].as_f64().unwrap();
    assert!((d("x") - 8.0).abs() < 0.02 && (d("y") + 4.0).abs() < 0.02, "{before} -> {after}");
    let formatted = step(&p, &moved, "format_text", json!({"page": page, "id": k1, "field": "tag", "size": 5, "bold": true, "angle": 90}), true, &[page_id]);
    let tag = field(&read(&p, &formatted, "list_text_fields", json!({"page": page, "id": k1})).unwrap(), k1, "tag").clone();
    assert_eq!((tag["format"]["size"].as_f64(), tag["format"]["bold"].as_bool(), tag["format"]["angle"].as_f64()), (Some(5.0), Some(true), Some(90.0)), "{tag}");
    let reset = step(&p, &formatted, "reset_text", json!({"page": page, "id": k1, "field": "tag"}), true, &[page_id]);
    let s = reset.pages[0].symbols.iter().find(|s| s.id == k1).unwrap();
    assert_eq!(s.tag_offset, prj.pages[0].symbols.iter().find(|s| s.id == k1).unwrap().tag_offset, "back to its automatic place");
}

#[test]
fn unknown_fields_and_settings_are_refused() {
    let (p, prj, page, k1) = k1();
    assert!(refused(&p, &prj, "move_text", json!({"page": page, "id": k1, "field": "tags", "dx": 4})).contains("tags"));
    assert!(refused(&p, &prj, "move_text", json!({"page": page, "id": k1, "field": "label:0", "dx": 4})).contains("label:0"), "a symbol has no wire labels");
    refused(&p, &prj, "format_text", json!({"page": page, "id": k1, "field": "tag"}));
    refused(&p, &prj, "format_text", json!({"page": page, "id": k1, "field": "tag", "size": 0.1}));
    refused(&p, &prj, "format_text", json!({"page": page, "id": k1, "field": "tag", "align": "middle"}));
    refused(&p, &prj, "format_text", json!({"page": page, "id": k1, "field": "tag", "layer": "No such layer"}));
}

#[test]
fn the_settings_of_the_texts_of_a_symbol_are_copied_as_one_step() {
    let (p, mut prj, page, k1) = k1();
    let page_id = prj.pages[0].id;
    let mut twin = prj.pages[0].symbols.iter().find(|s| s.id == k1).unwrap().clone();
    (twin.id, twin.pos.x) = (900_001, twin.pos.x + 80.0);
    prj.pages[0].symbols.push(twin);
    prj.fix_next_id();
    let formatted = step(&p, &prj, "format_text", json!({"page": page, "id": k1, "field": "tag", "size": 5}), true, &[page_id]);
    let copied = step(&p, &formatted, "copy_text_settings", json!({"page": page, "id": k1, "ids": [900_001]}), true, &[page_id]);
    let size = |id| field(&read(&p, &copied, "list_text_fields", json!({"page": page, "id": id})).unwrap(), id, "tag")["format"]["size"].as_f64();
    assert_eq!(size(900_001), Some(5.0));
    assert!(refused(&p, &prj, "copy_text_settings", json!({"page": page, "id": k1, "ids": [999_999]})).contains("999999"));
}
