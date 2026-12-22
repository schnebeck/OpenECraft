use super::*;

#[test]
fn cable_rename_is_available_through_the_registry_and_rejects_duplicates() {
    use openecraft_core::model::{Cable, Wire};
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    prj.cables = vec![Cable { id: 10, tag: "-W1".into(), ..Default::default() }, Cable { id: 11, tag: "-W2".into(), ..Default::default() }];
    prj.pages[0].wires.push(Wire { id: 20, cable: "-W1".into(), core: "BN".into(), ..Default::default() });
    let before = prj.clone();
    assert!(run(&mut s, "rename_cable", json!({"cable":"-W1","tag":"-W2"})).is_err());
    assert_eq!(s.project_mut().unwrap(), &before);
    let result = run(&mut s, "rename_cable", json!({"cable":"-W1","tag":" -4W1 "})).unwrap();
    assert_eq!(result["tag"], "-4W1"); assert_eq!(result["changed"], true);
    assert_eq!(s.project_mut().unwrap().pages[0].wires[0].cable, "-4W1");
    assert!(run(&mut s, "rename_cable", json!({"cable":"-Missing","tag":"-W9"})).is_err());
}

#[test]
fn cable_rename_by_id_reaches_the_second_of_two_cables_that_share_a_tag() {
    use openecraft_core::model::Cable;
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    prj.cables = vec![Cable { id: 10, tag: "-W1".into(), ..Default::default() }, Cable { id: 11, tag: "-W1".into(), ..Default::default() }];
    let before = prj.clone();
    // The id must carry the tag given.
    for id in [12, 10] {
        let tag = if id == 10 { "-W5" } else { "-W1" };
        assert!(run(&mut s, "rename_cable", json!({"cable":tag,"tag":"-W2","id":id})).is_err());
    }
    assert_eq!(s.project_mut().unwrap(), &before);
    run(&mut s, "rename_cable", json!({"cable":"-W1","tag":"-W2","id":11})).unwrap();
    let tags: Vec<&str> = s.project_mut().unwrap().cables.iter().map(|c| c.tag.as_str()).collect();
    assert_eq!(tags, ["-W1", "-W2"]);
}

#[test]
fn live_function_references_are_read_only_and_queryable_through_the_registry() {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({"page":"1","symbol":"coil","tag":"-K1","x":40,"y":40})).unwrap();
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(0, "2", "", openecraft_core::model::PageKind::Schematic));
    let aux = run(&mut s, "place_symbol", json!({"page":"2","symbol":"no","tag":"-K1","x":80,"y":40})).unwrap();
    let id = aux["id"].as_u64().unwrap();
    let before = run(&mut s, "list_cross_references", json!({"id":id})).unwrap();
    assert_eq!(before[0]["references"][0]["page"], "1");
    run(&mut s, "set_page", json!({"page":"1","name":"37a"})).unwrap();
    let after = run(&mut s, "list_cross_references", json!({"id":id,"page":"2"})).unwrap();
    assert_eq!(after[0]["references"][0]["page"], "37a");
    assert_ne!(before[0]["text"],after[0]["text"]);
    let properties = run(&mut s,"get_properties",json!({"object":format!("function:{id}"),"all":true})).unwrap();
    let row = properties["properties"].as_array().unwrap().iter().find(|r|r["key"]=="function.cross_references").unwrap();
    assert_eq!(row["display"],after[0]["text"]);
    assert!(run(&mut s,"set_properties",json!({"object":format!("function:{id}"),"values":{"function.cross_references":"old"}})).is_err());
}

#[test]
fn properties_are_defined_with_kinds_bounds_and_listed_with_their_ids() {
    let mut s = new_session();
    let d = run(&mut s, "define_property", json!({"key":"user.rating","name":"Rating","class":"device","kinds":"device, cable","type":"quantity","unit_group":"current","unit":"A","bounds":"0..630","pattern":"^[0-9.]+$"})).unwrap();
    assert_eq!(d["kinds"], json!(["device", "cable"]));
    assert_eq!(d["bounds"], json!({"min": 0.0, "max": 630.0}));
    assert_eq!(d["pattern"], "^[0-9.]+$");
    let id = d["id"].as_u64().unwrap();
    let list = run(&mut s, "list_property_definitions", json!({"filter":"user.rating","class":"cable"})).unwrap();
    assert_eq!(list[0]["id"], id);
    assert_eq!(list[0]["unit_group"], "current");
    for bad in [json!({"kinds":"part"}), json!({"kinds":"nothing"}), json!({"kinds":"cable"}), json!({"bounds":"5..1"}), json!({"bounds":"five"}), json!({"unit_group":"nope"}), json!({"id":id + 1})] {
        let mut args = json!({"key":"user.rating","name":"Rating","class":"device"});
        args.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());
        assert!(run(&mut s, "define_property", args).is_err(), "{bad}");
    }
    // The id names the property when it is changed; a different key is not a change.
    let again = run(&mut s, "define_property", json!({"id":id,"key":"user.rating","name":"Rated current","class":"device"})).unwrap();
    assert_eq!((again["id"].as_u64(), again["name"].as_str()), (Some(id), Some("Rated current")));
    assert!(run(&mut s, "define_property", json!({"id":id,"key":"user.other","name":"X","class":"device"})).is_err());
}

#[test]
fn a_renamed_property_keeps_its_id_and_values() {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({"page":"1","symbol":"coil","tag":"-K1","x":40,"y":40})).unwrap();
    let d = run(&mut s, "define_property", json!({"key":"user.code","name":"Code","class":"device"})).unwrap();
    run(&mut s, "set_properties", json!({"object":"device:-K1","values":{"user.code":"A7"}})).unwrap();
    let r = run(&mut s, "rename_property", json!({"property":"user.code","key":"user.customer_code"})).unwrap();
    assert_eq!(r["property"]["id"], d["id"]);
    assert_eq!(r["values_moved"], 0, "the value is a row of the id: it follows without moving");
    let by_id = run(&mut s, "rename_property", json!({"property":d["id"].to_string(),"key":"user.cc"})).unwrap();
    assert_eq!(by_id["property"]["key"], "user.cc");
    let q = run(&mut s, "query_property", json!({"path":"cc","kind":"device"})).unwrap();
    assert_eq!((q["count"].as_u64(), q["objects"][0]["value"].as_str()), (Some(1), Some("A7")));
    assert!(run(&mut s, "rename_property", json!({"property":"device.rated_power","key":"user.x"})).is_err());
    assert!(run(&mut s, "rename_property", json!({"property":"user.cc","key":"bad key"})).is_err());
}

#[test]
fn queries_find_objects_by_path_with_and_without_a_comparison() {
    let mut s = new_session();
    for tag in ["-Q1", "-Q2"] {
        run(&mut s, "place_symbol", json!({"page":"1","symbol":"coil","tag":tag,"x":40,"y":40})).unwrap();
    }
    run(&mut s, "set_properties", json!({"object":"device:-Q1","values":{"device.rated_voltage":"400"}})).unwrap();
    let has = run(&mut s, "query_property", json!({"path":"device.rated_voltage"})).unwrap();
    assert_eq!(has["count"], 1);
    assert_eq!(has["objects"][0]["object"], "device:-Q1");
    let none = run(&mut s, "query_property", json!({"path":"device.rated_voltage","compare":"< 400"})).unwrap();
    assert_eq!(none["count"], 0);
    assert!(run(&mut s, "query_property", json!({"path":"rated_voltage"})).is_err());
    assert!(run(&mut s, "query_property", json!({"path":"device.nothing"})).is_err());
    assert!(run(&mut s, "query_property", json!({"path":"device.rated_voltage","compare":">"})).is_err());
}

#[test]
fn live_sheet_frame_fields_are_available_through_the_shared_property_registry() {
    let mut s=new_session();
    run(&mut s,"set_page",json!({"page":"1","name":"16","function":"Site","location":"CC1"})).unwrap();
    let output=run(&mut s,"get_properties",json!({"object":"page:16","all":true})).unwrap();
    let rows=output["properties"].as_array().unwrap();
    for (key,value) in [("page.local_name","16"),("page.section_last_number","16"),
        ("page.function_designation","=Site"),("page.location_designation","+CC1")] {
        assert_eq!(rows.iter().find(|r|r["key"]==key).unwrap()["display"],value,"{key}");
    }
    assert!(run(&mut s,"set_properties",json!({"object":"page:16","values":{"page.section_last_number":"99"}})).is_err());
}
use crate::builtin::testing::*;

fn motor_session() -> (Session, u64) {
    let mut s = new_session();
    let m = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 100, "y": 100 })).unwrap();
    (s, m["id"].as_u64().unwrap())
}

#[test]
fn placing_another_part_on_a_device_binds_the_new_function_to_that_part() {
    use openecraft_core::parts::Part;
    let mut s = new_session();
    s.project_mut().unwrap().parts.extend([
        Part { number: "FIRST".into(), symbol: "coil".into(), ..Default::default() },
        Part { number: "SECOND".into(), symbol: "coil".into(), manufacturer: "Second maker".into(), ..Default::default() },
    ]);
    run(&mut s, "place_part", json!({"page":"1","part":"FIRST","tag":"-K1","x":40,"y":40})).unwrap();
    let second = run(&mut s, "place_part", json!({"page":"1","part":"SECOND","tag":"-K1","x":80,"y":40})).unwrap();
    let functions = run(&mut s, "list_function_parts", json!({})).unwrap();
    let function = functions.as_array().unwrap().iter().find(|f| f["symbol"] == second["id"]).unwrap();
    assert_eq!(function["part_number"], "SECOND");
    assert_eq!(function["manufacturer"], "Second maker");
}

#[test]
fn selected_function_parts_are_editable_and_batch_read_through_the_plugin_registry() {
    use openecraft_core::model::{PartRef, DeviceData};
    use openecraft_core::parts::Part;
    let (mut s, id) = motor_session();
    let prj = s.project_mut().unwrap();
    prj.parts.extend([Part { number: "FIRST".into(), ..Default::default() }, Part { number: "SECOND".into(), manufacturer: "Maker".into(), ..Default::default() }]);
    prj.devices.insert("-M1".into(), DeviceData { parts: vec![PartRef { number: "FIRST".into(), count: 1, total:false, ..Default::default() }, PartRef { number: "SECOND".into(), count: 1, total:false, ..Default::default() }], ..Default::default() });
    run(&mut s, "set_properties", json!({"object":format!("function:{id}"),"values":{"function.part_index":2,"function.selection_text":"Source variant*","function.supplementary[3]":"Additional note"}})).unwrap();
    let list = run(&mut s, "list_function_parts", json!({})).unwrap();
    let function = list.as_array().unwrap().iter().find(|v| v["symbol"] == id).unwrap();
    assert_eq!(function["part_number"], "SECOND");
    assert_eq!(function["manufacturer"], "Maker");
    assert_eq!(function["selection_text"], "Source variant*");
    assert_eq!(function["supplementary"][2], "Additional note");
    assert!(run(&mut s, "set_properties", json!({"object":format!("function:{id}"),"values":{"function.part_index":3}})).is_err());
}

#[test]
fn definitions_are_listed_and_defined() {
    let (mut s, _) = motor_session();
    let all = run(&mut s, "list_property_definitions", json!({})).unwrap();
    assert!(all.as_array().unwrap().len() > 300);
    let motor = run(&mut s, "list_property_definitions", json!({ "class": "device", "filter": "speed" })).unwrap();
    assert_eq!(motor[0]["key"], "device.speed");
    assert_eq!(motor[0]["unit"], "rpm");
    assert!(run(&mut s, "list_property_definitions", json!({ "class": "planet" })).is_err());

    let d = run(&mut s, "define_property", json!({ "key": "user.zone", "name": "Zone", "class": "device", "type": "choice", "choices": "A, B" })).unwrap();
    assert_eq!(d["choices"], json!(["A", "B"]));
    assert!(run(&mut s, "define_property", json!({ "key": "device.note", "name": "x", "class": "device" })).is_err());
    assert!(run(&mut s, "define_property", json!({ "key": "user.x", "name": "x", "class": "device", "type": "blob" })).is_err());
    run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "user.zone": "b" } })).unwrap();
    let r = run(&mut s, "remove_property_definition", json!({ "key": "user.zone" })).unwrap();
    assert_eq!(r["values_removed"], 1);
}

#[test]
fn values_are_set_and_read() {
    let (mut s, id) = motor_session();
    // A built-in quantity is given and read in SI (#1211).
    let out = run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": 5500, "device.description": "Pump", "device.sto": true } })).unwrap();
    assert_eq!(out["values"]["device.rated_power"], "5500");
    assert_eq!(out["values"]["device.sto"], "true");
    assert!(run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.poles": "many" } })).is_err());
    assert!(run(&mut s, "set_properties", json!({ "object": "device:-M9", "values": {} })).is_err());

    let v = run(&mut s, "get_properties", json!({ "object": "device:-M1" })).unwrap();
    assert_eq!(v["function_definition"], "fn.motor3");
    let props = v["properties"].as_array().unwrap();
    let power = props.iter().find(|p| p["key"] == "device.rated_power").unwrap();
    assert_eq!((power["display"].as_str(), power["origin"].as_str(), power["unit"].as_str()), (Some("5.5 kW"), Some("set"), Some("W")));
    assert!(props.iter().any(|p| p["key"] == "device.description" && p["origin"] == "model"));
    assert!(!props.iter().any(|p| p["key"] == "device.speed"));
    let all = run(&mut s, "get_properties", json!({ "object": "device:-M1", "all": true, "filter": "rated speed" })).unwrap();
    assert_eq!(all["properties"].as_array().unwrap().len(), 1);

    run(&mut s, "set_properties", json!({ "object": format!("function:{id}"), "values": { "function.note": "check" } })).unwrap();
    run(&mut s, "set_properties", json!({ "object": "page:1", "values": { "page.drawing_number": "D-1" } })).unwrap();
    run(&mut s, "set_properties", json!({ "object": "project", "values": { "project.customer": "ACME" } })).unwrap();
    assert_eq!(properties::get(s.project().unwrap(), &Object::Project, "project.customer"), "ACME");
}

#[test]
fn function_definitions_are_defined_and_assigned() {
    let (mut s, id) = motor_session();
    let list = run(&mut s, "list_function_definitions", json!({ "filter": "motor" })).unwrap();
    let m3 = list.as_array().unwrap().iter().find(|d| d["key"] == "fn.motor3").unwrap();
    assert_eq!(m3["used"], 1);
    let d = run(
        &mut s,
        "define_function",
        json!({ "key": "user.pump_motor", "from": "fn.motor3", "name": "Pump motor", "scheme": "Motor data", "defaults": { "device.rated_power": "7,5 kW", "device.efficiency_class": "IE3" } }),
    )
    .unwrap();
    assert_eq!(d["defaults"]["device.rated_power"], "7500");
    assert_eq!(d["letter"], "M");
    let e = run(&mut s, "define_function", json!({ "key": "user.pump_motor", "through": "1:2" })).unwrap_err();
    assert!(e.contains("Only meters"), "{e}");
    assert!(run(&mut s, "define_function", json!({ "key": "user.x", "scheme": "Nope" })).is_err());
    assert!(run(&mut s, "define_function", json!({ "key": "user.x", "defaults": { "device.ip": "IP99" } })).is_err());
    let m = run(&mut s, "define_function", json!({ "key": "user.meter", "from": "fn.energy_meter", "through": "1:2, 3:4;N:N'" })).unwrap();
    assert_eq!(m["through"], "1:2 3:4 N:N'");
    assert!(run(&mut s, "define_function", json!({ "key": "user.meter", "through": "1:2:3" })).is_err());
    // Another symbol without pairs passed: those of its built-in definition it has, stored as its own.
    let sl = run(&mut s, "define_function", json!({ "key": "user.sl", "from": "fn.energy_meter", "symbol": "sl_meter" })).unwrap();
    assert_eq!((sl["through"].as_str(), sl["through_inherited"].as_bool()), (Some(""), Some(false)), "{sl}");
    let wh = run(&mut s, "define_function", json!({ "key": "user.wh", "from": "fn.energy_meter", "symbol": "wh_meter" })).unwrap();
    assert_eq!((wh["through"].as_str(), wh["through_inherited"].as_bool()), (Some("1:2"), Some(false)), "{wh}");
    let wh = run(&mut s, "define_function", json!({ "key": "user.wh_generic", "name": "Watt-hour meter", "symbol": "wh_meter" })).unwrap();
    assert_eq!((wh["through"].as_str(), wh["through_inherited"].as_bool()), (Some("1:2"), Some(true)), "{wh}");
    let ct = run(&mut s, "define_function", json!({ "key": "user.ct", "from": "fn.energy_meter", "symbol": "kwh3_ct" })).unwrap();
    assert_eq!((ct["through"].as_str(), ct["through_inherited"].as_bool()), (Some(""), Some(false)), "{ct}");
    assert!(run(&mut s, "define_function", json!({ "key": "user.ct", "through": "1:2" })).is_err(), "kwh3_ct has no 1 and 2");
    // A new definition without a base inherits those of the symbol it is placed on.
    let fresh = run(&mut s, "define_function", json!({ "key": "user.fresh", "name": "Fresh" })).unwrap();
    assert_eq!((fresh["through"].as_str(), fresh["through_inherited"].as_bool()), (Some(""), Some(true)), "{fresh}");
    // Pairs of a project definition stay with another symbol: none too, refused where they no longer fit.
    run(&mut s, "define_function", json!({ "key": "user.none", "from": "fn.energy_meter", "through": "" })).unwrap();
    let none = run(&mut s, "define_function", json!({ "key": "user.none", "symbol": "kwh3_ct" })).unwrap();
    assert_eq!((none["through"].as_str(), none["through_inherited"].as_bool()), (Some(""), Some(false)), "{none}");
    // Pairs that stop fitting another symbol or other connection points are dropped; pairs
    // given that do not fit are refused.
    let moved = run(&mut s, "define_function", json!({ "key": "user.moved", "from": "user.meter", "symbol": "kwh3_ct" })).unwrap();
    assert_eq!(moved["through"], "", "{moved}");
    let e = run(&mut s, "define_function", json!({ "key": "user.moved", "symbol": "kwh3", "through": "1:9" })).unwrap_err();
    assert!(e.contains("passes through") && e.contains("connection point 9"), "{e}");
    let em = run(&mut s, "define_function", json!({ "key": "user.em", "from": "fn.energy_meter", "pins": "L1 L1' N N'" })).unwrap();
    assert_eq!(em["through"], "", "{em}");
    let prj = s.project_mut().unwrap();
    let mut lamp = openecraft_core::symlib::from_def(&prj.symbol("lamp").unwrap(), &prj.symbols);
    lamp.key = "user:my_meter".into();
    prj.symbols.push(lamp);
    let em = run(&mut s, "define_function", json!({ "key": "user.em2", "from": "fn.energy_meter", "symbol": "user:my_meter" })).unwrap();
    assert_eq!(em["through"], "", "{em}");
    // Pairs stored before that no longer fit stay through other edits and a copy.
    s.project_mut().unwrap().property_db.functions.iter_mut().find(|d| d.key == "user.meter").unwrap().pins = "L1 L1' N N'".into();
    run(&mut s, "define_function", json!({ "key": "user.meter", "description": "x" })).unwrap();
    let copy = run(&mut s, "define_function", json!({ "key": "user.meter_copy", "from": "user.meter" })).unwrap();
    assert_eq!(copy["through"], "1:2 3:4 N:N'");

    let a = run(&mut s, "assign_function_definition", json!({ "id": id, "function": "user.pump_motor" })).unwrap();
    assert_eq!((a["function"].as_str(), a["scheme"].as_str()), (Some("user.pump_motor"), Some("Motor data")));
    let v = run(&mut s, "get_properties", json!({ "object": "device:-M1", "filter": "efficiency class" })).unwrap();
    assert_eq!(v["properties"][0]["origin"], "function_definition");
    let r = run(&mut s, "remove_function_definition", json!({ "key": "user.pump_motor" })).unwrap();
    assert_eq!(r["symbols_reset"], 1);
    assert!(run(&mut s, "remove_function_definition", json!({ "key": "fn.motor3" })).is_err());
}

#[test]
fn properties_are_placed_and_schemes_reused() {
    let (mut s, id) = motor_session();
    run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": "4 kW", "device.speed": "1450" } })).unwrap();
    let p = run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "name": true })).unwrap();
    assert_eq!(p["text"], "Rated power: 4 kW");
    run(&mut s, "place_property", json!({ "id": id, "key": "device.supplementary[3]" })).unwrap();
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.supplementary[300]" })).is_err());
    let sc = run(&mut s, "save_property_scheme", json!({ "name": "Motor plate", "id": id })).unwrap();
    assert_eq!(sc["entries"].as_array().unwrap().len(), 2);

    let m2 = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap()["id"].as_u64().unwrap();
    let r = run(&mut s, "apply_property_scheme", json!({ "name": "Motor plate", "ids": [m2] })).unwrap();
    assert_eq!(r["symbols"], 1);
    let r = run(&mut s, "apply_property_scheme", json!({ "name": "Motor plate" })).unwrap();
    assert_eq!(r["symbols"], 2);
    let list = run(&mut s, "list_property_schemes", json!({})).unwrap();
    let mine = list.as_array().unwrap().iter().find(|x| x["name"] == "Motor plate").unwrap();
    assert_eq!(mine["used"], 2);
    assert!(run(&mut s, "apply_property_scheme", json!({ "name": "Nope" })).is_err());

    // A rename keeps the symbols using it; the listing gives the ID they hold.
    let renamed = run(&mut s, "rename_property_scheme", json!({ "name": mine["id"], "new_name": "Plate" })).unwrap();
    assert_eq!((renamed["id"].clone(), renamed["name"].clone(), renamed["used"].clone()), (mine["id"].clone(), json!("Plate"), json!(2)));
    let r = run(&mut s, "apply_property_scheme", json!({ "name": "Plate" })).unwrap();
    assert_eq!(r["symbols"], 2);
    assert!(run(&mut s, "rename_property_scheme", json!({ "name": "Description", "new_name": "Mine" })).is_err());
}

#[test]
fn the_settings_of_a_placed_property_are_set_and_kept_by_schemes() {
    let (mut s, id) = motor_session();
    run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": "4 kW", "device.speed": "1450" } })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power" })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.speed" })).unwrap();
    let r = run(&mut s, "place_property", json!({
        "id": id, "key": "device.rated_power", "font": "mono", "width_factor": 0.8, "bold": true, "color": "#ff0000", "valign": "top",
        "angle": 90, "languages": "stacked", "frame": true, "box_width": 20, "unit": "W", "decimals": 1, "centring": 2, "base": "centre",
    })).unwrap();
    // A built-in quantity is shown in the unit of the placement.
    assert_eq!(r["text"], "4000.0 W");
    assert_eq!(r["settings"]["text"]["font"], "Mono");
    assert_eq!(r["settings"]["position"]["base"], "Centre");
    let r = run(&mut s, "place_property", json!({ "id": id, "key": "device.speed", "dock_to": "device.rated_power", "dock_side": "above" })).unwrap();
    assert_eq!(r["settings"]["position"]["dock"]["side"], "Above");
    // What was not named stays.
    let r = run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "bold": false })).unwrap();
    assert_eq!(r["settings"]["text"].get("bold"), None);
    assert_eq!(r["settings"]["text"]["font"], "Mono");
    // The settings are part of a scheme.
    let sc = run(&mut s, "save_property_scheme", json!({ "name": "Arranged", "id": id })).unwrap();
    assert_eq!(sc["entries"][0]["settings"]["format"]["angle"], 90.0);
    let m2 = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "apply_property_scheme", json!({ "name": "Arranged", "ids": [m2] })).unwrap();
    let prj = s.project_mut().unwrap();
    let placed = &prj.pages[0].symbols.iter().find(|x| x.id == m2).unwrap().props[0];
    assert_eq!((placed.text.font, placed.format.angle, placed.value.decimals), (openecraft_core::model::PropFont::Mono, 90.0, Some(1)));
    // Wrong values and missing texts are refused.
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "valign": "sideways" })).is_err());
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "color": "red" })).is_err());
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "width_factor": 50 })).is_err());
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "dock_to": "device.nothing" })).is_err());
    assert!(run(&mut s, "place_property", json!({ "id": id, "key": "device.nothing", "bold": true })).is_err());
}

#[test]
fn arrangements_are_edited_together_defaulted_and_checked_for_use() {
    let (mut s, id) = motor_session();
    run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": "4 kW", "device.speed": "1450" } })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power" })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.speed" })).unwrap();
    // The texts a symbol draws itself get entries of their own, which a scheme keeps.
    let r = run(&mut s, "arrange_symbol_text", json!({ "id": id, "target": "pin_labels", "settings": { "bold": true, "size": 3, "dx": 1.5 } })).unwrap();
    assert_eq!((r["entry"]["size"].as_f64(), r["entry"]["text"]["bold"].as_bool()), (Some(3.0), Some(true)));
    assert!(run(&mut s, "arrange_symbol_text", json!({ "id": id, "target": "title", "settings": {} })).is_err());
    assert!(run(&mut s, "arrange_symbol_text", json!({ "id": id, "target": "pin_labels", "settings": { "size": 99 } })).is_err());
    let plate = run(&mut s, "save_property_scheme", json!({ "name": "Plate", "id": id })).unwrap();
    assert_eq!(plate["pin_labels"]["size"], 3.0);
    let m2 = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "apply_property_scheme", json!({ "name": "Plate", "ids": [m2] })).unwrap();
    run(&mut s, "save_property_scheme", json!({ "name": "Spare", "id": id })).unwrap();

    // One setting for several schemes at once.
    let r = run(&mut s, "edit_property_schemes", json!({ "settings": { "bold": true, "color": "#00ff00" } })).unwrap();
    assert_eq!((r["schemes"].clone(), r["symbols"].clone()), (json!(["Plate", "Spare"]), json!(2)));
    let r = run(&mut s, "edit_property_schemes", json!({ "schemes": "Plate", "key": "device.speed", "settings": { "italic": true } })).unwrap();
    assert_eq!(r["schemes"], json!(["Plate"]));
    let r = run(&mut s, "edit_property_schemes", json!({ "target": "contact_image", "settings": { "size": 4 } })).unwrap();
    assert_eq!(r["schemes"], json!(["Plate", "Spare"]));
    let list = run(&mut s, "list_property_schemes", json!({})).unwrap();
    let plate = list.as_array().unwrap().iter().find(|x| x["name"] == "Plate").unwrap();
    assert_eq!(plate["entries"][0]["settings"]["text"]["bold"], true);
    assert_eq!(plate["entries"][1]["settings"]["text"]["italic"], true);
    assert_eq!(plate["contact_image"]["size"], 4.0);
    let r = run(&mut s, "edit_property_schemes", json!({ "schemes": "Spare", "target": "contact_image", "remove": true })).unwrap();
    assert_eq!(r["schemes"], json!(["Spare"]));
    // A wrong setting or scheme changes nothing.
    let before = s.project_mut().unwrap().property_db.clone();
    assert!(run(&mut s, "edit_property_schemes", json!({ "settings": { "width_factor": 50 } })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "schemes": "Nope", "settings": { "bold": false } })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "schemes": "Description", "settings": { "bold": false } })).is_err());
    assert_eq!(s.project_mut().unwrap().property_db, before);

    // Nothing uses a scheme until a symbol is taken from it or it is a default.
    run(&mut s, "save_property_scheme", json!({ "name": "Idle", "id": m2 })).unwrap();
    run(&mut s, "save_property_scheme", json!({ "name": "Plate", "id": m2 })).unwrap();
    let unused = run(&mut s, "list_unused_property_schemes", json!({})).unwrap();
    assert_eq!(unused.as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Idle"]);
    run(&mut s, "set_default_property_scheme", json!({ "symbol": "motor3", "scheme": "Idle" })).unwrap();
    assert!(run(&mut s, "list_unused_property_schemes", json!({})).unwrap().as_array().unwrap().is_empty());
    assert!(run(&mut s, "set_default_property_scheme", json!({ "symbol": "motor3", "scheme": "Nope" })).is_err());
    run(&mut s, "set_default_property_scheme", json!({ "symbol": "motor3", "scheme": "Plate" })).unwrap();

    // A symbol placed now gets the default; the check lists what is left over.
    let m3 = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 240, "y": 100 })).unwrap()["id"].as_u64().unwrap();
    let prj = s.project_mut().unwrap();
    let placed = prj.pages[0].symbols.iter().find(|x| x.id == m3).unwrap();
    assert_eq!((placed.scheme.clone(), placed.props.len()), (prj.library_id(openecraft_core::props::KIND, "Plate"), 2));
    assert!(placed.pin_text.is_some() && placed.contact_text.is_some());
    let an = openecraft_analysis::builtin_analysis(prj);
    let issues = s.plugins.check(s.project().unwrap(), &an);
    let unused: Vec<String> = issues.iter().map(|i| i.message()).filter(|m| m.contains("arrangement")).collect();
    assert_eq!(unused.len(), 1, "{unused:?}");
    assert!(unused[0].contains("Idle"));
}

#[test]
fn editing_many_schemes_changes_only_what_differs_and_checks_what_place_property_checks() {
    let (mut s, id) = motor_session();
    run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": "4 kW", "device.speed": "1450" } })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power" })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.speed" })).unwrap();
    run(&mut s, "save_property_scheme", json!({ "name": "Plate", "id": id })).unwrap();
    run(&mut s, "save_property_scheme", json!({ "name": "Other", "id": id })).unwrap();
    let m2 = run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap()["id"].as_u64().unwrap();
    run(&mut s, "apply_property_scheme", json!({ "name": "Plate", "ids": [m2] })).unwrap();
    // A text moved by hand stays where it is when the setting is already what it is asked to be.
    run(&mut s, "edit_property_schemes", json!({ "settings": { "bold": true } })).unwrap();
    run(&mut s, "place_property", json!({ "id": m2, "key": "device.speed", "dx": 33 })).unwrap();
    let r = run(&mut s, "edit_property_schemes", json!({ "settings": { "bold": true } })).unwrap();
    assert!(r["schemes"].as_array().unwrap().is_empty() && r["symbols"] == 0, "{r}");
    let prj = s.project_mut().unwrap();
    assert_eq!(prj.pages[0].symbols.iter().find(|x| x.id == m2).unwrap().props[1].offset.x, 33.0);

    // No settings, a removal of placed properties, a docking to itself or to a text the scheme lacks.
    let before = prj.property_db.clone();
    assert!(run(&mut s, "edit_property_schemes", json!({})).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "settings": {} })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "remove": true })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "target": "pin_labels", "settings": {} })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "settings": { "dock_to": "device.speed" } })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "key": "device.speed", "settings": { "dock_to": "device.speed" } })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "key": "device.speed", "settings": { "dock_to": "device.nothing" } })).is_err());
    assert!(run(&mut s, "edit_property_schemes", json!({ "target": "contact_image", "settings": { "angle": 45 } })).is_err());
    assert!(run(&mut s, "arrange_symbol_text", json!({ "id": id, "target": "contact_image", "settings": { "angle": 45 } })).is_err());
    assert_eq!(s.project_mut().unwrap().property_db, before);
    let r = run(&mut s, "edit_property_schemes", json!({ "key": "device.speed", "settings": { "dock_to": "device.rated_power" } })).unwrap();
    assert_eq!(r["schemes"], json!(["Plate", "Other"]));
}

fn property_row(s: &mut Session, object: &str, key: &str) -> Value {
    let rows = run(s, "get_properties", json!({"object":object,"all":true,"filter":key})).unwrap();
    rows["properties"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap().clone()
}

#[test]
fn block_properties_are_defined_evaluated_renamed_and_bounded_through_the_registry() {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({"page":"1","symbol":"coil","tag":"-K1","x":40,"y":40})).unwrap();
    let code = run(&mut s, "define_property", json!({"key":"user.code","name":"Code","class":"device"})).unwrap();
    let label = run(&mut s, "define_property", json!({"key":"user.label","name":"Label","class":"device","overrides":"library","format":"-- the label\n\"K:\" & user.code"})).unwrap();
    assert_eq!(label["format"], "-- the label\n\"K:\" & user.code");
    run(&mut s, "set_properties", json!({"object":"device:-K1","values":{"user.code":"A7"}})).unwrap();
    let row = property_row(&mut s, "device:-K1", "user.label");
    assert_eq!((row["value"].as_str(), row["editable"].as_bool(), row["error"].is_null()), (Some("K:A7"), Some(false), true));
    assert!(run(&mut s, "set_properties", json!({"object":"device:-K1","values":{"user.label":"mine"}})).is_err());

    // eval_format shows the value, the steps and what was read.
    let e = run(&mut s, "eval_format", json!({"object":"device:-K1","text":"user.label & \"!\""})).unwrap();
    assert_eq!((e["text"].as_str(), e["type"].as_str(), e["errors"].as_array().unwrap().len()), (Some("K:A7!"), Some("text"), 0));
    assert!(e["steps"].as_u64().unwrap() > 0);
    let reads: Vec<&str> = e["reads"].as_array().unwrap().iter().map(|r| r["property"].as_str().unwrap()).collect();
    assert_eq!(reads, ["user.label", "user.code"]);
    let bad = run(&mut s, "eval_format", json!({"object":"device:-K1","text":"\"open"})).unwrap();
    assert!(bad["errors"][0].as_str().unwrap().contains("at character"), "{bad}");

    // check_format: a good format with its estimate, a syntax error, an unknown name, a dear one.
    let good = run(&mut s, "check_format", json!({"text":"user.label & \"!\""})).unwrap();
    assert_eq!((good["ok"].as_bool(), good["errors"].as_array().unwrap().len(), good["expensive"].as_bool()), (Some(true), 0, Some(false)));
    assert!(good["cost"].as_u64().unwrap() > 0, "{good}");
    assert_eq!(good["reads"], json!(["user.label"]));
    let syntax = run(&mut s, "check_format", json!({"text":"\"open"})).unwrap();
    assert_eq!((syntax["ok"].as_bool(), syntax["cost"].as_u64()), (Some(false), Some(0)));
    assert!(syntax["errors"][0].as_str().unwrap().contains("at character"), "{syntax}");
    let unknown = run(&mut s, "check_format", json!({"text":"user.label & user.nothing & pi","class":"device"})).unwrap();
    assert_eq!(unknown["ok"], false);
    assert_eq!(unknown["errors"].as_array().unwrap().len(), 1, "{unknown}");
    assert!(unknown["errors"][0].as_str().unwrap().contains("user.nothing"), "{unknown}");
    let dear = run(&mut s, "check_format", json!({"text":format!("join(\",\", {})", vec!["1"; 1500].join(", "))})).unwrap();
    assert_eq!((dear["ok"].as_bool(), dear["expensive"].as_bool()), (Some(true), Some(true)));
    assert!(dear["cost"].as_u64().unwrap() > dear["limit"].as_u64().unwrap());
    assert!(run(&mut s, "check_format", json!({"text":"1","class":"nonsense"})).is_err());

    // A rename shows the new name in the format; redefining without a format keeps it.
    run(&mut s, "rename_property", json!({"property":code["id"].as_u64().unwrap().to_string(),"key":"user.ident"})).unwrap();
    let listed = run(&mut s, "list_property_definitions", json!({"filter":"user.label"})).unwrap();
    assert_eq!(listed[0]["format"], "-- the label\n\"K:\" & user.ident");
    let again = run(&mut s, "define_property", json!({"key":"user.label","name":"Label 2","class":"device","overrides":"library"})).unwrap();
    assert_eq!(again["format"], "-- the label\n\"K:\" & user.ident");
    assert_eq!(property_row(&mut s, "device:-K1", "user.label")["value"], "K:A7");
    let cleared = run(&mut s, "define_property", json!({"key":"user.label","name":"Label 2","class":"device","format":""})).unwrap();
    assert_eq!(cleared["format"], "");
    assert_eq!(property_row(&mut s, "device:-K1", "user.label")["value"], "");
    assert!(run(&mut s, "define_property", json!({"key":"user.label","name":"x","class":"device","format":"(1 +"})).is_err());

    // Over budget: an error value with the message, the other block properties still computed.
    let long = format!("join(\",\", {})", vec!["1"; 6000].join(", "));
    run(&mut s, "define_property", json!({"key":"user.big","name":"Big","class":"device","overrides":"library","format":long})).unwrap();
    run(&mut s, "define_property", json!({"key":"user.small","name":"Small","class":"device","overrides":"library","format":"\"ok\""})).unwrap();
    let big = property_row(&mut s, "device:-K1", "user.big");
    assert_eq!(big["value"], "#ERR");
    assert!(big["error"].as_str().unwrap().contains("10000"), "{big}");
    assert_eq!(property_row(&mut s, "device:-K1", "user.small")["value"], "ok");
    let e = run(&mut s, "eval_format", json!({"object":"device:-K1","text":"user.big"})).unwrap();
    assert_eq!(e["text"], "#ERR");
    assert!(e["errors"][0].as_str().unwrap().contains("10000"), "{e}");
}

#[test]
fn the_expensive_formats_check_runs_through_the_plugins() {
    use openecraft_core::block_format::EXPENSIVE_STEPS;
    use openecraft_core::properties::{define, FormatDef, Group, ObjectClass, PropDef};
    let block = |key: &str, items: usize| PropDef {
        key: key.into(),
        name: key.into(),
        class: ObjectClass::Device,
        group: Group::User,
        override_levels: vec!["library".into()],
        format: FormatDef { text: format!("join(\",\", {})", vec!["1"; items].join(", ")), ..Default::default() },
        ..Default::default()
    };
    let found = |s: &Session| {
        let prj = s.project().unwrap();
        let an = openecraft_core::analysis::Analysis::build(prj);
        s.plugins.check(prj, &an).into_iter().filter(|i| i.check == "expensive_formats").count()
    };
    let mut s = new_session();
    define(s.project_mut().unwrap(), block("user.cheap", 100)).unwrap();
    assert_eq!(found(&s), 0);
    define(s.project_mut().unwrap(), block("user.dear", EXPENSIVE_STEPS as usize)).unwrap();
    assert_eq!(found(&s), 1);
}

fn colour_of(s: &mut Session, core: &str) -> String {
    run(s, "set_properties", json!({"object":"device:-K1","values":{"user.core":core}})).unwrap();
    run(s, "eval_format", json!({"object":"device:-K1","text":"replace(user.core, \"colours\")"})).unwrap()["text"].as_str().unwrap().to_string()
}

fn session_with_core() -> Session {
    let mut s = new_session();
    run(&mut s, "place_symbol", json!({"page":"1","symbol":"coil","tag":"-K1","x":40,"y":40})).unwrap();
    run(&mut s, "define_property", json!({"key":"user.core","name":"Core","class":"device"})).unwrap();
    s
}

#[test]
fn replacement_tables_are_defined_and_removed_through_the_registry_at_two_levels() {
    let mut s = session_with_core();
    let global = run(&mut s, "define_replacement_table", json!({"name":"colours","level":"global","entries":{"PE":"green-yellow","N":"blue"}})).unwrap();
    assert_eq!((global["level"].as_str(), global["entries"].as_u64()), (Some("global"), Some(2)));
    assert_eq!(colour_of(&mut s, "PE"), "green-yellow");
    // The project's table wins; without a fallback it does not ask the global one.
    run(&mut s, "define_replacement_table", json!({"name":"colours","entries":{"PE":"gn-ye"}})).unwrap();
    assert_eq!(colour_of(&mut s, "PE"), "gn-ye");
    assert_eq!(colour_of(&mut s, "N"), "N");
    let again = run(&mut s, "define_replacement_table", json!({"name":"colours","level":"project","entries":{"PE":"gn-ye"},"fallback":true})).unwrap();
    assert_eq!(again["fallback"], true);
    assert_eq!(colour_of(&mut s, "N"), "blue");
    // A number is read as its text.
    run(&mut s, "define_replacement_table", json!({"name":"sizes","entries":{"1":2}})).unwrap();
    assert_eq!(s.project_mut().unwrap().property_db.project_replacements[1].entries[0].text, "2");
    // Removal.
    let removed = run(&mut s, "remove_replacement_table", json!({"name":"colours"})).unwrap();
    assert_eq!((removed["level"].as_str(), removed["entries_removed"].as_u64()), (Some("project"), Some(1)));
    assert_eq!(colour_of(&mut s, "N"), "blue");
    assert!(run(&mut s, "remove_replacement_table", json!({"name":"colours"})).is_err(), "no project table of the name any more");
    run(&mut s, "remove_replacement_table", json!({"name":"colours","level":"global"})).unwrap();
}

#[test]
fn a_replacement_table_a_format_uses_cannot_be_removed_and_check_format_finds_one_that_is_missing() {
    let mut s = session_with_core();
    let colour = json!({"key":"user.colour","name":"Colour","class":"device","format":"replace(user.core, \"colours\")","overrides":"library"});
    // The format is saved before its table, as a format may read a property defined later; check_format says what is missing.
    let missing = run(&mut s, "check_format", json!({"text":"replace(user.core, \"colours\")"})).unwrap();
    assert_eq!(missing["ok"], false);
    assert!(missing["errors"][0].as_str().unwrap().contains("colours"), "{missing}");
    run(&mut s, "define_replacement_table", json!({"name":"colours","entries":{"PE":"green-yellow"}})).unwrap();
    run(&mut s, "define_property", colour).unwrap();
    let e = run(&mut s, "remove_replacement_table", json!({"name":"colours"})).unwrap_err();
    assert!(e.contains("user.colour"), "{e}");
    assert_eq!(s.project_mut().unwrap().property_db.project_replacements.len(), 1);
    let checked = run(&mut s, "check_format", json!({"text":"replace(user.core, \"colours\")"})).unwrap();
    assert_eq!(checked["ok"], true);
}

#[test]
fn bad_replacement_tables_and_levels_are_refused() {
    let mut s = new_session();
    assert!(run(&mut s, "define_replacement_table", json!({"name":"t","level":"local","entries":{}})).is_err());
    assert!(run(&mut s, "define_replacement_table", json!({"name":" ","entries":{}})).is_err());
    assert!(run(&mut s, "define_replacement_table", json!({"name":"t","level":"global","entries":{},"fallback":true})).is_err());
    assert!(run(&mut s, "remove_replacement_table", json!({"name":"t","level":"nowhere"})).is_err());
    assert!(run(&mut s, "remove_replacement_table", json!({"name":"t"})).is_err());
}

#[test]
fn regular_expressions_run_in_formats_through_the_registry() {
    let mut s = session_with_core();
    let eval = |s: &mut Session, text: &str| run(s, "eval_format", json!({"object":"device:-K1","text":text})).unwrap();
    assert_eq!(eval(&mut s, "regex_replace(\"K12\", \"^(\\\\D+)(\\\\d+)$\", \"$1-$2\")")["text"], "K-12");
    assert_eq!(eval(&mut s, "regex_match(\"abab\", \"^(ab)\\\\1$\")")["text"], "true");
    // A bad pattern does not parse; one that runs away stops at the steps.
    let bad = eval(&mut s, "regex_match(\"a\", \"(b\")");
    assert!(bad["errors"][0].as_str().unwrap().contains("Invalid regular expression"), "{bad}");
    let runaway = eval(&mut s, "regex_match(repeat(\"a\", 40) & \"c\", \"^(a|aa)+\\\\1$\")");
    assert!(runaway["errors"][0].as_str().unwrap().contains("10000 steps"), "{runaway}");
}

#[test]
fn the_property_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::Chain;
    let mut c = Chain::new(new_session().project().unwrap().clone());
    let id = c.prepare("place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 100, "y": 100 }))["id"].clone();
    c.prj.cables.push(openecraft_core::model::Cable { id: 900_000, tag: "-W1".into(), ..Default::default() });
    c.step("rename_cable", json!({ "cable": "-W1", "tag": "-W2" }));
    c.step("define_property", json!({ "key": "user.code", "name": "Code", "class": "device" }));
    c.step("set_properties", json!({ "object": "device:-M1", "values": { "user.code": "A7", "device.rated_power": "4 kW", "device.speed": "1450" } }));
    c.step("rename_property", json!({ "property": "user.code", "key": "user.customer_code" }));
    c.step("set_project_defaults", json!({ "values": { "user.customer_code": "Z1" } }));
    c.step("reset_property", json!({ "object": "device:-M1", "keys": "user.customer_code" }));
    // Narrowed to the object level, the project value stays until it is removed.
    c.prepare("define_property", json!({ "key": "user.customer_code", "name": "Code", "class": "device", "overrides": "object" }));
    c.step("remove_disallowed_values", json!({}));
    c.step("define_property", json!({ "key": "user.label", "name": "Label", "class": "device", "format": "\"K:\" & user.customer_code" }));
    c.step("freeze_property", json!({ "object": "device:-M1", "keys": "user.label" }));
    c.step("set_protection", json!({ "object": "device:-M1" }));
    c.step("remove_property_definition", json!({ "key": "user.customer_code" }));
    c.step("define_replacement_table", json!({ "name": "colours", "entries": { "PE": "green-yellow" } }));
    c.step("remove_replacement_table", json!({ "name": "colours" }));
    c.step("define_function", json!({ "key": "user.pump_motor", "from": "fn.motor3", "scheme": "Motor data", "defaults": { "device.rated_power": "7,5 kW" } }));
    c.step("define_function", json!({ "key": "user.rcbo", "from": "fn.cb2", "residual_release": true }));
    c.step("assign_function_definition", json!({ "id": id, "function": "user.pump_motor" }));
    c.step("remove_function_definition", json!({ "key": "user.pump_motor" }));
    c.step("place_property", json!({ "id": id, "key": "device.rated_power", "name": true }));
    c.step("place_property", json!({ "id": id, "key": "device.speed", "dx": 8, "dy": 0 }));
    c.step("place_property", json!({ "id": id, "key": "device.speed", "dx": 12, "dy": 4, "size": 3 }));
    c.step("remove_placed_property", json!({ "id": id, "key": "device.speed" }));
    c.step("arrange_symbol_text", json!({ "id": id, "target": "pin_labels", "settings": { "bold": true, "dx": 1.5 } }));
    c.step("save_property_scheme", json!({ "name": "Plate", "id": id }));
    let m2 = c.prepare("place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 }))["id"].clone();
    c.step("apply_property_scheme", json!({ "name": "Plate", "ids": [m2] }));
    c.step("edit_property_schemes", json!({ "schemes": "Plate", "settings": { "italic": true } }));
    c.step("set_default_property_scheme", json!({ "symbol": "motor3", "scheme": "Plate" }));
    c.step("rename_property_scheme", json!({ "name": "Plate", "new_name": "Motor plate" }));
    c.covers(CTX_COMMANDS);
    // The commands that read make no step.
    let reads = [
        ("list_function_parts", json!({})),
        ("list_property_definitions", json!({ "filter": "label" })),
        ("eval_format", json!({ "object": "device:-M1", "text": "user.label & \"!\"" })),
        ("check_format", json!({ "text": "user.label" })),
        ("query_property", json!({ "path": "device.rated_power" })),
        ("get_properties", json!({ "object": "device:-M1" })),
        ("list_function_definitions", json!({ "filter": "motor" })),
        ("list_property_schemes", json!({})),
        ("list_unused_property_schemes", json!({})),
    ];
    let read: Vec<&str> = CTX_COMMANDS.iter().map(|s| s.name).filter(|n| crate::builtin::effect(n) == crate::Effect::Read).collect();
    assert_eq!(read, reads.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    for (name, args) in reads {
        let mut work = c.prj.clone();
        let mut h = openecraft_core::history::History::new(&work);
        let command = c.plugins.command(name).unwrap();
        c.plugins.run_txn(command, &mut h, &mut work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(h.log().entries().is_empty() && work == c.prj, "{name} made a step");
    }
}

#[test]
fn property_values_bounds_and_offsets_that_are_no_finite_number_are_refused() {
    let (mut s, id) = motor_session();
    run(&mut s, "define_property", json!({ "key": "user.factor", "name": "Factor", "class": "device", "type": "number" })).unwrap();
    for bad in ["NaN", "inf", "-Infinity", "1e999"] {
        assert!(run(&mut s, "set_properties", json!({ "object": "device:-M1", "values": { "user.factor": bad } })).is_err(), "{bad}");
        assert!(run(&mut s, "set_project_defaults", json!({ "values": { "user.factor": bad } })).is_err(), "{bad}");
    }
    for bad in ["nan..1", "0..inf"] {
        assert!(run(&mut s, "define_property", json!({ "key": "user.factor", "name": "Factor", "class": "device", "type": "number", "bounds": bad })).is_err(), "{bad}");
    }
    let before = s.project().unwrap().clone();
    // The error names the value too large for an offset, not the lower end of the f32 range (`common::num_in`, #607).
    let err = run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "dx": 1e39 })).unwrap_err();
    assert!(err.contains("dx: 1e+39 is too large"), "{err}");
    assert!(run(&mut s, "arrange_symbol_text", json!({ "id": id, "target": "pin_labels", "settings": { "dy": -1e39 } })).is_err());
    assert_eq!(s.project().unwrap(), &before);
    run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power", "dx": 1e6 })).unwrap();
    run(&mut s, "save_property_scheme", json!({ "name": "Plate", "id": id })).unwrap();
    let before = s.project().unwrap().clone();
    assert!(run(&mut s, "edit_property_schemes", json!({ "schemes": "Plate", "settings": { "dx": 1e39 } })).is_err());
    assert_eq!(s.project().unwrap(), &before);
}

/// An old project whose pages or symbols repeat an id: a property command whose change reaches the objects refuses it as
/// every typed command does (`Ctx::edit`), changes nothing and makes no step; once `verify::repair` (the editor's Verify
/// project, `check_project_data` with `repair`) gave new ids, it works.
#[test]
fn ids_that_repeat_are_refused_without_a_change_until_they_are_repaired() {
    let (mut s, id) = motor_session();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap();
    let p = &s.plugins;
    let txn = |prj: &Project, name: &str, args: Value| {
        let mut work = prj.clone();
        let mut h = openecraft_core::history::History::new(&work);
        let r = p.run_txn(p.command(name).unwrap(), &mut h, &mut work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap());
        (r.map(|_| ()), work == *prj, h.log().entries().len())
    };
    let refused = |(r, same, steps): (Result<(), String>, bool, usize)| r.is_err_and(|e| e.contains("ids that repeat")) && same && steps == 0;
    // Two pages of one id: a device row changes, the pages are compared.
    let mut pages = s.project().unwrap().clone();
    let mut second = pages.pages[0].clone();
    second.name = "2".into();
    second.symbols.clear();
    pages.pages.push(second);
    assert!(refused(txn(&pages, "set_properties", json!({ "object": "device:-M1", "values": { "device.rated_power": "5.5" } }))));
    assert!(refused(txn(&pages, "place_property", json!({ "id": id, "key": "device.rated_power" }))));
    // Two symbols of id 0 on a page.
    let mut symbols = s.project().unwrap().clone();
    symbols.pages[0].symbols.iter_mut().for_each(|x| x.id = 0);
    assert!(refused(txn(&symbols, "place_property", json!({ "id": 0, "key": "device.rated_power" }))));
    for mut prj in [pages, symbols] {
        assert!(!openecraft_core::verify::repair(&mut prj).is_empty());
        let id = prj.pages[0].symbols[0].id;
        assert!(matches!(txn(&prj, "place_property", json!({ "id": id, "key": "device.rated_power" })), (Ok(()), false, 1)));
    }
}

#[test]
fn project_defaults_refuse_a_setting_of_this_computer_and_name_it_with_the_reason() {
    let mut s = demo_session();
    let r = run(&mut s, "set_project_defaults", json!({ "values": { "project.identity": "X", "device.rated_power": "5.5 kW" } })).unwrap();
    assert_eq!(r["skipped"][0]["key"], "project.identity");
    assert!(r["skipped"][0]["reason"].as_str().unwrap().contains("set_setting_level"), "{r}");
    assert_eq!(r["defaults"]["device.rated_power"], "5500");
    assert!(r["defaults"].get("project.identity").is_none());
}

#[test]
fn protected_pages_functions_and_devices_refuse_changes_until_their_protection_is_removed() {
    let (p, prj) = crate::builtin::step_testing::setup();
    let mut work = prj.clone();
    let mut h = openecraft_core::history::History::new(&work);
    let go = |work: &mut Project, h: &mut openecraft_core::history::History, name: &str, args: Value| {
        p.run_txn(p.command(name).unwrap(), h, work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap())
    };
    let page = prj.pages.last().unwrap().name.clone();
    assert_eq!(go(&mut work, &mut h, "set_protection", json!({"object": format!("page:{page}")})).unwrap().0["protected"], true);
    let protected = work.clone();
    let refused = go(&mut work, &mut h, "delete_page", json!({"page": page})).unwrap_err();
    assert!(refused.contains("protected"), "{refused}");
    assert_eq!(work, protected);
    go(&mut work, &mut h, "set_protection", json!({"object": format!("page:{page}"), "off": true})).unwrap();
    go(&mut work, &mut h, "delete_page", json!({"page": page})).unwrap();

    // A device: its functions stay, an automatic change does not lift the user's protection.
    let (pg, s) = work.pages.iter().find_map(|pg| pg.symbols.iter().find(|s| s.device.id().is_some()).map(|s| (pg.name.clone(), s.clone()))).unwrap();
    let tag = work.names.tag_of(s.device.id().unwrap()).unwrap().to_string();
    go(&mut work, &mut h, "set_protection", json!({"object": format!("device:{tag}")})).unwrap();
    let kept = go(&mut work, &mut h, "set_protection", json!({"object": format!("device:{tag}"), "off": true, "source": "automatic"})).unwrap();
    assert_eq!(kept.0["protected"], true);
    // An automatic protection set over the user's does not take its place, so it cannot lift it either.
    go(&mut work, &mut h, "set_protection", json!({"object": format!("device:{tag}"), "source": "automatic"})).unwrap();
    let kept = go(&mut work, &mut h, "set_protection", json!({"object": format!("device:{tag}"), "off": true, "source": "automatic"})).unwrap();
    assert_eq!(kept.0["protected"], true);
    let before = work.clone();
    assert!(go(&mut work, &mut h, "delete_items", json!({"page": pg, "ids": [s.id]})).is_err());
    assert!(go(&mut work, &mut h, "delete_device", json!({"tag": tag})).is_err());
    assert_eq!(work, before);
    assert!(go(&mut work, &mut h, "set_protection", json!({"object": format!("device:{tag}"), "source": "by_rule"})).is_err());
}

/// Roadmap 2.36: a value outside the bounds or not matching the pattern is refused, a
/// locked property refuses every value and a read only one is only for the editor.
#[test]
fn values_out_of_bounds_or_not_matching_the_pattern_and_locked_properties_are_refused() {
    let (mut s, _) = motor_session();
    let set = |s: &mut Session, key: &str, v: &str| run(s, "set_properties", json!({ "object": "device:-M1", "values": { key: v } }));
    run(&mut s, "define_property", json!({ "key": "user.factor", "name": "Factor", "class": "device", "type": "number", "bounds": "0..10" })).unwrap();
    set(&mut s, "user.factor", "10").unwrap();
    let err = set(&mut s, "user.factor", "10.5").unwrap_err();
    assert!(err.contains("above the highest value 10"), "{err}");
    assert!(set(&mut s, "user.factor", "-1").unwrap_err().contains("below the lowest value 0"));
    assert!(run(&mut s, "set_project_defaults", json!({ "values": { "user.factor": "11" } })).is_err());
    // A quantity is compared in SI: 2 kW is 2000 W.
    run(&mut s, "define_property", json!({ "key": "user.load", "name": "Load", "class": "device", "type": "quantity", "unit_group": "power", "unit": "kW", "bounds": "..1500" })).unwrap();
    set(&mut s, "user.load", "1.5 kW").unwrap();
    assert!(set(&mut s, "user.load", "2 kW").is_err());
    // The pattern matches the whole value.
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "pattern": "[A-Z]{2}[0-9]+" })).unwrap();
    set(&mut s, "user.code", "AB12").unwrap();
    for bad in ["ab12", "AB12x", "xAB12"] {
        assert!(set(&mut s, "user.code", bad).unwrap_err().contains("does not match the pattern"), "{bad}");
    }
    set(&mut s, "user.code", "").unwrap();
    assert!(run(&mut s, "define_property", json!({ "key": "user.bad", "name": "Bad", "class": "device", "pattern": "(" })).is_err());
    // Locked: nothing changes it; redefining without the parameter keeps the protection.
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "locked" })).unwrap();
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device" })).unwrap();
    let before = s.project().unwrap().clone();
    assert!(set(&mut s, "user.code", "CD34").unwrap_err().contains("is locked"));
    assert!(run(&mut s, "set_project_defaults", json!({ "values": { "user.code": "CD34" } })).is_err());
    assert_eq!(s.project().unwrap(), &before);
    // Read only: the command line changes it, the editor shows it as not editable.
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "read_only" })).unwrap();
    set(&mut s, "user.code", "CD34").unwrap();
    let d = properties::def(s.project().unwrap(), "user.code").unwrap();
    assert!(!d.editable());
    assert!(run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "sealed" })).is_err());
    // A default kept as it is must keep to bounds given later; the flag x is refused (its comment would reach the anchors).
    run(&mut s, "define_property", json!({ "key": "user.limit", "name": "Limit", "class": "device", "type": "number", "default": "20" })).unwrap();
    assert!(run(&mut s, "define_property", json!({ "key": "user.limit", "name": "Limit", "class": "device", "type": "number", "default": "20", "bounds": "0..10" })).is_err());
    assert!(run(&mut s, "define_property", json!({ "key": "user.x", "name": "X", "class": "device", "pattern": "(?x)[A-Z]+ # code" })).is_err());
    run(&mut s, "define_property", json!({ "key": "user.x", "name": "X", "class": "device", "pattern": "(?i)[a-z]+" })).unwrap();
    set(&mut s, "user.x", "Ab").unwrap();
    // Function definitions keep to the limits and do not set a locked property.
    let def = |d: Value| json!({ "key": "user.pump", "name": "Pump", "defaults": d });
    assert!(run(&mut s, "define_function", def(json!({ "user.factor": "11" }))).is_err());
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "locked" })).unwrap();
    assert!(openecraft_core::functions::define(&mut s.project().unwrap().clone(), FunctionDef { key: "user.pump".into(), name: "Pump".into(), defaults: [("user.code".to_string(), "AB1".to_string())].into(), ..Default::default() }).is_err());
}

/// Roadmap 2.36: a default kept as it is is no change, so a function definition stays
/// changeable after its property was locked or bounded; the command line sees a read only
/// property as editable, since it sets it.
#[test]
fn kept_defaults_of_locked_properties_and_read_only_properties_stay_changeable_outside_the_editor() {
    let (mut s, _) = motor_session();
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device" })).unwrap();
    run(&mut s, "define_property", json!({ "key": "user.size", "name": "Size", "class": "device", "type": "number" })).unwrap();
    run(&mut s, "define_function", json!({ "key": "user.pump", "name": "Pump", "defaults": { "user.code": "AB1", "user.size": "20" } })).unwrap();
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "locked" })).unwrap();
    run(&mut s, "define_property", json!({ "key": "user.size", "name": "Size", "class": "device", "type": "number", "bounds": "0..10" })).unwrap();
    run(&mut s, "define_function", json!({ "key": "user.pump", "name": "Pump", "description": "Water" })).unwrap();
    assert!(run(&mut s, "define_function", json!({ "key": "user.pump", "name": "Pump", "defaults": { "user.code": "CD2" } })).unwrap_err().contains("is locked"));
    assert!(run(&mut s, "define_function", json!({ "key": "user.pump", "name": "Pump", "defaults": { "user.size": "30" } })).is_err());
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "read_only" })).unwrap();
    assert_eq!(property_row(&mut s, "device:-M1", "user.code")["editable"], true);
    run(&mut s, "define_property", json!({ "key": "user.code", "name": "Code", "class": "device", "protection": "locked" })).unwrap();
    assert_eq!(property_row(&mut s, "device:-M1", "user.code")["editable"], false);
}

/// The texts placed at a symbol (key, offset, size), as `get_page` lists them.
fn placed_on_page(s: &mut Session, id: u64) -> Vec<(String, f64, f64, f64)> {
    let page = run(s, "get_page", json!({ "page": "1" })).unwrap();
    let sym = page["symbols"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    let row = |v: &Value| (v["key"].as_str().unwrap().to_string(), v["dx"].as_f64().unwrap(), v["dy"].as_f64().unwrap(), v["size"].as_f64().unwrap());
    sym["placed_properties"].as_array().unwrap().iter().map(row).collect()
}

/// #861: placing a key again moves the text placed, `get_page` lists it, `remove_placed_property` removes it.
#[test]
fn a_placed_property_is_moved_listed_and_removed() {
    let (mut s, id) = motor_session();
    let start = placed_on_page(&mut s, id);
    let first = run(&mut s, "place_property", json!({ "id": id, "key": "device.speed", "dx": 8, "dy": 0 })).unwrap();
    let again = run(&mut s, "place_property", json!({ "id": id, "key": " device.speed ", "dx": 12, "dy": 4, "size": 3, "bold": true })).unwrap();
    assert_eq!(first["placed"], again["placed"]);
    assert_eq!(again["placed"].as_u64().unwrap() as usize, start.len() + 1);
    let placed = placed_on_page(&mut s, id);
    assert_eq!(placed.iter().filter(|p| p.0 == "device.speed").collect::<Vec<_>>(), [&("device.speed".to_string(), 12.0, 4.0, 3.0)]);
    let sym = s.project().unwrap().pages[0].symbols.iter().find(|x| x.id == id).unwrap();
    assert!(sym.props.iter().find(|p| p.key == "device.speed").unwrap().text.bold);

    let r = run(&mut s, "remove_placed_property", json!({ "id": id, "key": "device.speed" })).unwrap();
    assert_eq!((r["removed"].as_u64(), r["placed"].as_u64()), (Some(1), Some(start.len() as u64)));
    assert_eq!(placed_on_page(&mut s, id), start);
}

#[test]
fn removing_a_placed_property_removes_every_copy_and_refuses_what_it_cannot_reach() {
    use crate::builtin::step_testing::refused;
    let (mut s, id) = motor_session();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.rated_power" })).unwrap();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.speed", "dock_to": "device.rated_power" })).unwrap();
    let p = &s.plugins;
    let prj = s.project().unwrap().clone();
    // An unknown symbol, a key not placed, a text docked to the one removed: no change, no step.
    assert!(refused(p, &prj, "remove_placed_property", json!({ "id": 999_999, "key": "device.speed" })).contains("999999"));
    assert!(refused(p, &prj, "remove_placed_property", json!({ "id": id, "key": "device.nothing" })).contains("device.nothing"));
    assert!(refused(p, &prj, "remove_placed_property", json!({ "id": id, "key": "device.rated_power" })).contains("device.speed"));
    assert!(refused(p, &prj, "place_property", json!({ "id": id, "key": "device.nothing", "dx": 1 })).contains("device.nothing"));
    assert!(refused(p, &prj, "place_property", json!({ "id": 999_999, "key": "device.speed", "dx": 1 })).contains("999999"));
    // Copies of a key (files of older versions) all go.
    let mut prj = prj;
    let sym = prj.pages[0].symbols.iter_mut().find(|x| x.id == id).unwrap();
    let copy = sym.props.iter().find(|q| q.key == "device.rated_power").unwrap().clone();
    sym.props.retain(|q| q.key != "device.speed");
    sym.props.push(copy);
    let n = sym.props.len();
    let after = crate::builtin::step_testing::step(p, &prj, "remove_placed_property", json!({ "id": id, "key": "device.rated_power" }), true, &[]);
    assert_eq!(after.pages[0].symbols.iter().find(|x| x.id == id).unwrap().props.len(), n - 2);
}

/// A page whose symbols all have id 0 (old files): get_page lists the placed properties of each symbol.
#[test]
fn get_page_lists_the_placed_properties_of_each_symbol_when_all_ids_are_0() {
    let (mut s, id) = motor_session();
    run(&mut s, "place_property", json!({ "id": id, "key": "device.speed", "dx": 5, "dy": 6 })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "motor3", "x": 200, "y": 100 })).unwrap();
    let mut prj = s.project().unwrap().clone();
    prj.pages[0].symbols.iter_mut().for_each(|x| x.id = 0);
    let page = crate::builtin::step_testing::attempt(&s.plugins, &prj, "get_page", json!({ "page": "1" })).0.unwrap();
    let symbols = page["symbols"].as_array().unwrap();
    assert_eq!(symbols.len(), 2);
    let speed = symbols[0]["placed_properties"].as_array().unwrap().iter().find(|v| v["key"] == "device.speed").unwrap();
    assert_eq!((speed["dx"].as_f64(), speed["dy"].as_f64(), speed["hidden"].as_bool()), (Some(5.0), Some(6.0), Some(false)));
    assert!(symbols[1]["placed_properties"].is_array());
}

#[test]
fn function_definitions_say_whether_the_potential_continues_through_their_poles() {
    let (mut s, _) = motor_session();
    let list = run(&mut s, "list_function_definitions", json!({ "filter": "fn." })).unwrap();
    let passes = |key: &str| list.as_array().unwrap().iter().find(|d| d["key"] == key).unwrap()["pass_potential"].as_bool();
    assert_eq!((passes("fn.cb1"), passes("fn.fuse"), passes("fn.motor3"), passes("fn.no")), (Some(true), Some(true), Some(false), Some(false)));
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "from": "fn.cb1" })).unwrap();
    assert_eq!(d["pass_potential"], true, "from its kind");
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "pass_potential": false })).unwrap();
    assert_eq!(d["pass_potential"], false);
    assert_eq!(s.project().unwrap().property_db.functions[0].pass_potential, Some(false));
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "name": "Breaker" })).unwrap();
    assert_eq!(d["pass_potential"], false, "kept by another change");
    // Its poles: those of its symbol, else its own.
    assert_eq!((d["through"].as_str(), d["through_inherited"].as_bool()), (Some("1:2"), Some(true)));
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "pins": "L1 T1", "through": "L1:T1" })).unwrap();
    assert_eq!((d["through"].as_str(), d["through_inherited"].as_bool()), (Some("L1:T1"), Some(false)));
}

#[test]
fn function_definitions_say_whether_a_circuit_breaker_has_a_residual_current_release() {
    let (mut s, _) = motor_session();
    let list = run(&mut s, "list_function_definitions", json!({ "filter": "fn." })).unwrap();
    let releases = |key: &str| list.as_array().unwrap().iter().find(|d| d["key"] == key).unwrap()["residual_release"].as_bool();
    assert_eq!((releases("fn.cb2"), releases("fn.rcbo2"), releases("fn.motor3")), (Some(false), Some(true), Some(false)));
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "from": "fn.cb2" })).unwrap();
    assert_eq!(d["residual_release"], false, "from its symbol");
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "residual_release": true })).unwrap();
    assert_eq!(d["residual_release"], true);
    assert_eq!(s.project().unwrap().property_db.functions[0].residual_release, Some(true));
    let d = run(&mut s, "define_function", json!({ "key": "user.cb", "name": "RCBO" })).unwrap();
    assert_eq!(d["residual_release"], true, "kept by another change");
    // Only a circuit breaker has one of its own.
    assert!(run(&mut s, "define_function", json!({ "key": "user.motor", "from": "fn.motor3", "residual_release": true })).is_err());
}
