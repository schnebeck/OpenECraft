use super::*;
use crate::builtin::testing::*;
use crate::Effect;
use openecraft_core::item_number::ItemNumber;

#[test]
fn numbering_commands_run_through_plugins() {
    let mut s = new_session();
    for name in ["list_numbering_schemes", "library_items"] {
        assert!(crate::builtin::TYPED.contains(&name) && s.plugins.command(name).unwrap().ctx.is_some(), "{name}");
        assert_eq!(crate::builtin::effect(name), Effect::Read, "{name}");
        assert!(!s.plugins.command(name).unwrap().needs_project, "{name} reads only shipped data");
    }
    let schemes = run(&mut s, "list_numbering_schemes", json!({})).unwrap();
    let symbol = schemes["schemes"].as_array().unwrap().iter().find(|v| v["kind"] == "symbol").unwrap().clone();
    assert_eq!(symbol["segments"].as_array().unwrap().len(), 8);
    assert_eq!(symbol["tree_depth"], 3);
    let contacts = run(&mut s, "library_items", json!({ "kind": "function_definition", "prefix": "1.10.20" })).unwrap();
    let items = contacts["items"].as_array().unwrap();
    assert!(items.iter().any(|v| v["key"] == "fn.no" && v["number"] == "1.10.20.10.2.0"));
    assert!(items.iter().all(|v| v["number"].as_str().unwrap().starts_with("1.10.20.")));
    let numbers: Vec<ItemNumber> = items.iter().map(|v| ItemNumber::parse(v["number"].as_str().unwrap()).unwrap()).collect();
    assert!(numbers.windows(2).all(|w| w[0] <= w[1]), "in number order");
    let frames = run(&mut s, "library_items", json!({ "kind": "plot_frame" })).unwrap();
    assert_eq!(frames["count"].as_u64().unwrap() as usize, frames["items"].as_array().unwrap().len());
    assert!(run(&mut s, "library_items", json!({ "kind": "rocket" })).is_err());
    assert!(run(&mut s, "library_items", json!({ "kind": "symbol", "prefix": "1..2" })).is_err());
}

#[test]
fn part_numbers_with_dots_are_found_by_their_prefix() {
    let mut s = new_session();
    let all = run(&mut s, "library_items", json!({ "kind": "part" })).unwrap();
    let part = all["items"].as_array().unwrap().iter().find(|v| v["key"].as_str().unwrap().contains('.')).unwrap().clone();
    let (key, number) = (part["key"].as_str().unwrap(), part["number"].as_str().unwrap());
    // The number printed for a part finds it again.
    let found = run(&mut s, "library_items", json!({ "kind": "part", "prefix": number })).unwrap();
    assert!(found["items"].as_array().unwrap().iter().any(|v| v["key"] == key), "{number}");
    // Product groups and the manufacturer prefix of the part number.
    let manufacturer = key.split('.').next().unwrap();
    let groups = number.strip_suffix(key).unwrap();
    let found = run(&mut s, "library_items", json!({ "kind": "part", "prefix": format!("{groups}{manufacturer}") })).unwrap();
    let items = found["items"].as_array().unwrap();
    assert!(items.iter().any(|v| v["key"] == key) && items.iter().all(|v| v["key"].as_str().unwrap().starts_with(&format!("{manufacturer}."))));
    // A prefix ends at a dot: `1.1` is not the start of `1.10`.
    let one = run(&mut s, "library_items", json!({ "kind": "function_definition", "prefix": "1.1" })).unwrap();
    assert_eq!(one["count"], 0);
}

/// A symbol and its copies in the other sets share a number; each record names its set, in
/// the order of the sets.
#[test]
fn symbol_records_name_their_set() {
    let mut s = new_session();
    let found = run(&mut s, "library_items", json!({ "kind": "symbol", "prefix": "1.10.20.10.2.0.1.A" })).unwrap();
    let items = found["items"].as_array().unwrap();
    let sets: Vec<&str> = items.iter().map(|v| v["set"].as_str().unwrap()).collect();
    assert!(items.len() > 1 && items[0]["key"] == "no" && sets[0] == "iec", "{items:?}");
    let order: Vec<usize> = sets.iter().map(|s| item_schemes::SYMBOL_SETS.iter().position(|x| x == s).unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{sets:?}");
    let defs = run(&mut s, "library_items", json!({ "kind": "function_definition", "prefix": "1.10.20" })).unwrap();
    assert!(defs["items"].as_array().unwrap().iter().all(|v| v.get("set").is_none()));
    // The macro library is the user's: no shipped macro; the panel's 3D macros are a kind of their own.
    assert_eq!(run(&mut s, "library_items", json!({ "kind": "macro" })).unwrap()["count"], 0);
    assert!(run(&mut s, "library_items", json!({ "kind": "panel_macro" })).unwrap()["count"].as_u64().unwrap() > 0);
}

/// In a registry shared with other plugins only the commands of the shipped numbers need no project.
#[test]
fn only_the_commands_of_shipped_numbers_need_no_project_in_a_shared_registry() {
    let mut reg = Registry::default();
    crate::builtin::management::Management.register(&mut reg).unwrap();
    let before = reg.commands.len();
    Numbering.register(&mut reg).unwrap();
    assert!(before > 0 && reg.commands[..before].iter().all(|c| c.needs_project), "the commands of the plugin before stay as they were");
    let free: Vec<&str> = reg.commands[before..].iter().filter(|c| !c.needs_project).map(|c| c.name.as_str()).collect();
    assert_eq!(free, ["list_numbering_schemes", "library_items"]);
    assert_eq!(reg.commands.len() - before, 4, "the numbers of the project's items need it");
}

/// Blanks around a segment, leading zeros and the case of a letter do not hide an item.
#[test]
fn a_prefix_is_compared_without_blanks_zeros_and_case() {
    let mut s = new_session();
    let count = |s: &mut crate::builtin::testing::Session, prefix: &str| run(s, "library_items", json!({ "kind": "symbol", "prefix": prefix })).unwrap()["count"].as_u64().unwrap();
    let all = count(&mut s, "1.10");
    assert!(all > 0);
    assert_eq!(count(&mut s, "1. 10"), all);
    assert_eq!(count(&mut s, "01.10"), all);
    assert!(count(&mut s, "1.10.20.10.2.0.1.a") > 0, "the NO contact");
}

/// A session whose project has a symbol of two connection points and a definition placed on it.
fn session_with_items() -> Session {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = openecraft_core::model::Project::new_default();
    prj.symbols.push(UserSymbol { key: "user:relay".into(), name: "Relay".into(), pins: vec![UserPin::default(); 2], ..Default::default() });
    prj.symbols.push(UserSymbol { key: "user:lamp".into(), name: "Lamp".into(), pins: vec![UserPin::default(); 2], ..Default::default() });
    let mut s = with_project(prj);
    run(&mut s, "define_function", json!({ "key": "fn.own", "name": "Own", "symbol": "user:relay" })).unwrap();
    s
}

#[test]
fn item_numbers_of_the_project_are_set_listed_and_taken_back() {
    let mut s = session_with_items();
    for name in ["list_item_numbers", "set_item_number"] {
        let cmd = s.plugins.command(name).unwrap();
        assert!(crate::builtin::TYPED.contains(&name) && cmd.ctx.is_some() && cmd.needs_project, "{name}");
    }
    assert_eq!(crate::builtin::effect("set_item_number"), Effect::Change);
    let set = run(&mut s, "set_item_number", json!({ "kind": "symbol", "key": "user:relay", "number": "1. 10.10.10.2.10.1.A" })).unwrap();
    assert_eq!(set, json!({ "kind": "symbol", "key": "user:relay", "number": "1.10.10.10.2.10.1.A" }));
    run(&mut s, "set_item_number", json!({ "kind": "function_definition", "key": "fn.own", "number": "1.10.10.10.2.990" })).unwrap();
    assert_eq!(s.project().unwrap().symbols[0].number, "1.10.10.10.2.10.1.A");
    let listed = run(&mut s, "list_item_numbers", json!({})).unwrap();
    let items = listed["items"].as_array().unwrap();
    assert!(items.contains(&json!({ "kind": "symbol", "key": "user:relay", "name": "Relay", "number": "1.10.10.10.2.10.1.A" })), "{items:?}");
    assert!(items.contains(&json!({ "kind": "symbol", "key": "user:lamp", "name": "Lamp", "number": null })), "{items:?}");
    let defs = run(&mut s, "list_item_numbers", json!({ "kind": "function_definition" })).unwrap();
    assert_eq!(defs["items"], json!([{ "kind": "function_definition", "key": "fn.own", "name": "Own", "number": "1.10.10.10.2.990" }]));
    assert_eq!(run(&mut s, "list_function_definitions", json!({})).unwrap().as_array().map(|a| a.iter().any(|d| d["key"] == "fn.no" && d["number"] == "1.10.20.10.2.0")), Some(true), "a built-in definition shows its derived number");
    // A copy under another key leaves the number to its base.
    let copy = run(&mut s, "define_function", json!({ "key": "fn.copy", "from": "fn.own" })).unwrap();
    assert_eq!(copy["number"], Value::Null);
    // Empty takes it back.
    let cleared = run(&mut s, "set_item_number", json!({ "kind": "symbol", "key": "user:relay", "number": " " })).unwrap();
    assert_eq!(cleared["number"], Value::Null);
    assert!(s.project().unwrap().symbols[0].number.is_empty());
}

#[test]
fn a_number_the_check_would_report_is_refused() {
    let mut s = session_with_items();
    run(&mut s, "set_item_number", json!({ "kind": "symbol", "key": "user:relay", "number": "1.10.10.10.2.10.1.A" })).unwrap();
    let refused = |s: &mut Session, args: Value| run(s, "set_item_number", args).unwrap_err();
    assert_eq!(refused(&mut s, json!({ "kind": "symbol", "key": "user:lamp", "number": "1.10.10.10.2.10.1.A" })), "Symbols user:relay and user:lamp have the same item number 1.10.10.10.2.10.1.A");
    assert_eq!(refused(&mut s, json!({ "kind": "symbol", "key": "user:lamp", "number": "1.10.10.10.4.10.1.A" })), "Item number 1.10.10.10.4.10.1.A of symbol user:lamp names 4 connection points, the symbol has 2");
    assert_eq!(refused(&mut s, json!({ "kind": "function_definition", "key": "fn.own", "number": "1.10.20.10.2.0" })), "Function definition fn.own has the item number 1.10.20.10.2.0 of the built-in definition fn.no");
    assert!(refused(&mut s, json!({ "kind": "symbol", "key": "user:lamp", "number": "1.10" })).contains("2 segments"));
    assert!(refused(&mut s, json!({ "kind": "part", "key": "user:lamp", "number": "1" })).contains("not by part"));
    assert!(refused(&mut s, json!({ "kind": "symbol", "key": "user:none", "number": "1" })).contains("No project symbol user:none"));
    // Refused numbers change nothing; the symbol keeps the number it had again.
    assert!(s.project().unwrap().symbols[1].number.is_empty());
    run(&mut s, "set_item_number", json!({ "kind": "symbol", "key": "user:relay", "number": "1.10.10.10.2.10.1.A" })).unwrap();
    // The check reports what was stored by hand, through the plugins.
    let prj = s.project_mut().unwrap();
    prj.symbols[1].number = "1.10.10.10.2.10.1.A".into();
    let check = s.plugins.checks().find(|c| c.name == "item_numbers").expect("a built-in check").clone();
    let issues = (check.run)(s.project().unwrap(), &openecraft_core::analysis::Analysis::build(s.project().unwrap())).unwrap();
    assert_eq!(issues.iter().map(|i| i.message()).collect::<Vec<_>>(), ["Symbols user:relay and user:lamp have the same item number 1.10.10.10.2.10.1.A"]);
}
