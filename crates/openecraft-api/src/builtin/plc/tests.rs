use super::*;
use crate::builtin::testing::*;

fn demo() -> Session {
    demo_session()
}

#[test]
fn module_channels_are_listed_and_edited_independently() {
    use openecraft_core::model::SymbolInst;
    use openecraft_core::symbols::{Func,PlcChannelDef};
    use openecraft_core::symlib::UserSymbol;
    let mut prj=Project::default();
    prj.symbols.push(UserSymbol {key:"user:module".into(),func:Func::Plc,
        plc_channels:(0..8).map(|i|PlcChannelDef {key:format!("c{i}"),index:i,input:Some(true),data_type:"Bool".into(),..Default::default()}).collect(),..Default::default()});
    prj.pages[0].symbols.push(SymbolInst {id:123,sym:"user:module".into(),tag:"-A1".into(),..Default::default()});
    let mut session=with_project(prj);
    let points=run(&mut session,"get_plc_points",json!({})).unwrap();
    assert_eq!(points.as_array().unwrap().len(),8);
    assert_eq!(points[3]["symbolic"],"");
    run(&mut session,"set_plc_channel",json!({"symbol":123,"channel":3,"address":"I12.3","symbolic":"Ready","comment":"Drive ready"})).unwrap();
    let points=run(&mut session,"get_plc_points",json!({})).unwrap();
    let edited=points.as_array().unwrap().iter().find(|p|p["channel"]==3).unwrap();
    assert_eq!(edited["address"],"I12.3");
    assert_eq!(edited["symbolic"],"Ready");
    let untouched=points.as_array().unwrap().iter().find(|p|p["channel"]==4).unwrap();
    assert_eq!(untouched["address"],"");
    assert!(run(&mut session,"set_plc_channel",json!({"symbol":123,"channel":8,"address":"I99.0"})).is_err());
    let hardware=run(&mut session,"set_plc_card",json!({"card":"-A1","rack":2})).unwrap();
    assert_eq!(hardware["addresses_changed"],0);
    let points=run(&mut session,"get_plc_points",json!({})).unwrap();
    assert_eq!(points.as_array().unwrap().iter().find(|p|p["channel"]==3).unwrap()["address"],"I12.3");
    assert_eq!(run(&mut session,"set_plc_card",json!({"card":"-A1","start_byte":42})).unwrap()["addresses_changed"],8);
}

#[test]
fn hardware_is_configured_and_changed() {
    let mut s = demo();
    let hw = run(&mut s, "get_plc_hardware", json!({})).unwrap();
    assert_eq!(hw["unassigned_cards"], json!(["-A1", "-A2"]));
    let hw = run(&mut s, "configure_plc_hardware", json!({ "cables": true })).unwrap();
    assert_eq!(hw["created"]["stations"], 1);
    assert_eq!(hw["created"]["cables"], 0, "a single station has no connections");
    assert_eq!(hw["stations"][0]["modules"][1]["card"], "-A2");
    assert_eq!(hw["stations"][0]["modules"][1]["slot"], 3);
    assert_eq!(hw["problems"], json!([]));

    let hw = run(&mut s, "set_station", json!({ "name": "PLC1", "scheme": "iec", "new_name": "Main" })).unwrap();
    assert_eq!(hw["addresses_changed"], 5);
    assert_eq!(hw["stations"][0]["name"], "Main");
    assert!(run(&mut s, "set_station", json!({ "name": "Main", "scheme": "x" })).unwrap_err().contains("Unknown address scheme"));

    run(&mut s, "set_station", json!({ "name": "ET1", "kind": "io_device", "device": "GEN.IM-PN", "network": "BUS_1", "controller": "Main", "address": "192.168.0.5" })).unwrap();
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "station": "ET1", "slot": 1, "start_byte": 4 })).unwrap();
    assert_eq!(hw["addresses_changed"], 2);
    assert!(run(&mut s, "set_plc_card", json!({ "card": "-A2", "station": "NONE" })).is_err());

    let hw = run(&mut s, "connect_ports", json!({ "a": "Main:X1 P2", "b": "ET1:X1 P1", "cable": "-W5" })).unwrap();
    assert_eq!(hw["connections"], json!([{ "network": "BUS_1", "a": "Main:X1 P2", "b": "ET1:X1 P1", "cable": "-W5" }]));
    assert!(hw["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("cable -W5 does not exist")));
    let hw = run(&mut s, "create_bus_cables", json!({})).unwrap();
    assert_eq!(hw["created"], 0, "the connection names a cable");
    run(&mut s, "connect_ports", json!({ "a": "Main:X1 P2", "b": "ET1:X1 P1", "create_cable": true })).unwrap();
    let hw = run(&mut s, "get_plc_hardware", json!({})).unwrap();
    let cable = hw["connections"][0]["cable"].as_str().unwrap().to_string();
    let bus = hw["bus_cables"].as_array().unwrap().iter().find(|c| c["cable"] == cable.as_str()).unwrap();
    assert_eq!((bus["bus"].as_str(), bus["connections"].as_u64()), (Some("profinet"), Some(1)));
    // Cards, remote I/O and connections refer to the station by ID: a rename changes only its name.
    let hw = run(&mut s, "set_station", json!({ "name": "Main", "new_name": "CPU" })).unwrap();
    assert_eq!((hw["stations"][1]["controller"].as_str(), hw["connections"][0]["a"].as_str()), (Some("CPU"), Some("CPU:X1 P2")));
    assert_eq!(hw["stations"][0]["modules"][0]["card"], "-A1");
    assert!(run(&mut s, "set_station", json!({ "name": "ET1", "controller": "NONE" })).unwrap_err().contains("No station"));
    // Stations and connections refer to the bus system by ID: a rename changes only its name.
    let hw = run(&mut s, "set_bus_system", json!({ "name": "BUS_1", "new_name": "PN/IE_1" })).unwrap();
    assert_eq!((hw["stations"][1]["network"].as_str(), hw["connections"][0]["network"].as_str()), (Some("PN/IE_1"), Some("PN/IE_1")));
    assert_eq!(hw["problems"], json!([]));
    run(&mut s, "set_bus_system", json!({ "name": "BUS_2" })).unwrap();
    assert!(run(&mut s, "set_bus_system", json!({ "name": "BUS_2", "new_name": "PN/IE_1" })).unwrap_err().contains("exists already"));
    assert!(run(&mut s, "set_station", json!({ "name": "ET1", "network": "NONE" })).unwrap_err().contains("No bus system"));
    run(&mut s, "set_bus_system", json!({ "name": "BUS_2", "remove": true })).unwrap();
    run(&mut s, "disconnect_port", json!({ "port": "ET1:X1 P1" })).unwrap();
    assert!(run(&mut s, "disconnect_port", json!({ "port": "ET1:X1 P1" })).is_err());
    let hw = run(&mut s, "set_bus_system", json!({ "name": "PN/IE_1", "remove": true })).unwrap();
    assert_eq!(hw["bus_systems"], json!([]));
    let hw = run(&mut s, "remove_station", json!({ "name": "ET1" })).unwrap();
    assert_eq!(hw["unassigned_cards"], json!(["-A2"]));
}

#[test]
fn stations_and_bus_systems_named_with_spaces_are_changed_not_duplicated() {
    use openecraft_core::plc_hw::{BusSystem, Station};
    let mut prj = Project::default();
    prj.plc.stations.push(Station { name: "PLC_1 ".into(), ..Default::default() });
    prj.plc.networks.push(BusSystem { name: "PN 1 ".into(), ..Default::default() });
    let mut s = with_project(prj);
    let hw = run(&mut s, "set_station", json!({ "name": "PLC_1 ", "scheme": "iec" })).unwrap();
    assert_eq!(hw["stations"].as_array().unwrap().len(), 1);
    assert_eq!((hw["stations"][0]["name"].as_str(), hw["stations"][0]["scheme"].as_str()), (Some("PLC_1 "), Some("iec")));
    let hw = run(&mut s, "set_station", json!({ "name": "PLC_1 ", "new_name": "PLC_1" })).unwrap();
    assert_eq!(hw["stations"][0]["name"], "PLC_1");
    let hw = run(&mut s, "set_bus_system", json!({ "name": "PN 1 ", "remove": true })).unwrap();
    assert_eq!(hw["bus_systems"], json!([]));
    assert!(run(&mut s, "set_station", json!({ "name": " " })).is_err(), "no new station without a name");
    assert!(run(&mut s, "set_bus_system", json!({ "name": " " })).is_err(), "no new bus system without a name");
    let mut prj = Project::default();
    prj.plc.stations.push(Station::default());
    let mut s = with_project(prj);
    let hw = run(&mut s, "set_station", json!({ "name": "", "scheme": "iec" })).unwrap();
    assert_eq!(hw["stations"].as_array().unwrap().len(), 1);
    assert_eq!((hw["stations"][0]["name"].as_str(), hw["stations"][0]["scheme"].as_str()), (Some(""), Some("iec")));
}

/// A station of an older file on a bus system that did not exist is on it once one of that name is made.
#[test]
fn a_bus_system_made_with_the_name_an_older_file_gave_takes_its_stations() {
    use openecraft_core::plc_hw::Station;
    let mut prj = Project::default();
    prj.plc.stations.push(Station { name: "PLC_1".into(), network_name: "PN1".into(), ..Default::default() });
    let mut s = with_project(prj);
    let missing = |hw: &Value| hw["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("bus system PN1 does not exist"));
    assert!(missing(&run(&mut s, "get_plc_hardware", json!({})).unwrap()));
    let hw = run(&mut s, "set_bus_system", json!({ "name": "PN1" })).unwrap();
    assert!(!missing(&hw), "{}", hw["problems"]);
    assert_eq!(hw["stations"][0]["network"], "PN1");
}

/// A card of an older file on a station that did not exist is on it once one of that name is made.
#[test]
fn a_station_made_with_the_name_an_older_file_gave_takes_its_cards() {
    use openecraft_core::model::PlcCard;
    let mut prj = Project::default();
    prj.plc_cards.insert("-A1".into(), PlcCard { station_name: "PLC_1".into(), ..Default::default() });
    let mut s = with_project(prj);
    let missing = |hw: &Value| hw["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("station PLC_1 does not exist"));
    assert!(missing(&run(&mut s, "get_plc_hardware", json!({})).unwrap()));
    let hw = run(&mut s, "set_station", json!({ "name": "PLC_1" })).unwrap();
    assert!(!missing(&hw), "{}", hw["problems"]);
    assert_eq!(hw["stations"][0]["modules"][0]["card"], "-A1");
}

#[test]
fn the_plc_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    use openecraft_core::model::SymbolInst;
    use openecraft_core::symbols::{Func, PlcChannelDef};
    use openecraft_core::symlib::UserSymbol;
    let (p, mut prj) = setup();
    prj.symbols.push(UserSymbol {
        key: "user:module".into(), func: Func::Plc,
        plc_channels: (0..8).map(|i| PlcChannelDef { key: format!("c{i}"), index: i, input: Some(true), data_type: "Bool".into(), ..Default::default() }).collect(),
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 123_456, sym: "user:module".into(), tag: "-A9".into(), ..Default::default() });
    let prj = step(&p, &prj, "set_plc_channel", json!({ "symbol": 123_456, "channel": 3, "address": "I12.3", "symbolic": "Ready" }), true, &[]);
    let prj = step(&p, &prj, "configure_plc_hardware", json!({ "cables": true }), true, &[]);
    let prj = step(&p, &prj, "set_station", json!({ "name": "PLC1", "scheme": "iec", "new_name": "Main" }), true, &[]);
    let prj = step(&p, &prj, "set_station", json!({ "name": "ET1", "kind": "io_device", "device": "GEN.IM-PN", "network": "BUS_1", "controller": "Main", "address": "192.168.0.5" }), true, &[]);
    let prj = step(&p, &prj, "set_plc_card", json!({ "card": "-A2", "station": "ET1", "slot": 1, "start_byte": 4 }), true, &[]);
    let prj = step(&p, &prj, "connect_ports", json!({ "a": "Main:X1 P2", "b": "ET1:X1 P1", "cable": "-W5" }), true, &[]);
    let prj = step(&p, &prj, "disconnect_port", json!({ "port": "ET1:X1 P1" }), true, &[]);
    let prj = step(&p, &prj, "connect_ports", json!({ "a": "Main:X1 P2", "b": "ET1:X1 P1" }), true, &[]);
    let prj = step(&p, &prj, "create_bus_cables", json!({}), true, &[]);
    let prj = step(&p, &prj, "set_bus_system", json!({ "name": "BUS_1", "remove": true }), true, &[]);
    step(&p, &prj, "remove_station", json!({ "name": "ET1" }), true, &[]);
}

#[test]
fn automationml_is_imported_as_a_typed_step_that_undoes() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let configured = step(&p, &prj, "configure_plc_hardware", json!({}), true, &[]);
    let aml = openecraft_aml::aml::export(&configured, &openecraft_core::netlist::Netlist::build(&configured, true));
    let after = step(&p, &prj, "import_automationml", json!({ "text": aml }), true, &[]);
    assert_eq!(after.plc.stations.len(), 1);
    let mut s = with_project(prj);
    let dry = run(&mut s, "import_automationml", json!({ "text": aml, "dry_run": true })).unwrap();
    assert_eq!((dry["system"].as_str(), dry["whole"].as_bool()), (Some("automationml"), Some(true)), "{dry}");
    assert!(dry["rows"].as_array().is_some_and(|r| !r.is_empty()));
    assert!(s.project().unwrap().plc.stations.is_empty(), "a dry run changes nothing");
    let hw = run(&mut s, "import_automationml", json!({ "text": aml })).unwrap();
    assert_eq!((hw["imported"]["stations"].as_u64(), hw["stations"][0]["modules"].as_array().map(Vec::len)), (Some(1), Some(2)));
    assert!(run(&mut s, "import_automationml", json!({ "text": "<x/>" })).is_err());
}

/// Roadmap 2.30 PR 3, done when: a rack with cards, channels and addresses is stored and reloaded,
/// and an address conflict of two of its cards is reported.
#[test]
fn a_rack_with_cards_is_stored_and_an_address_conflict_of_its_cards_is_reported() {
    let mut s = demo();
    run(&mut s, "configure_plc_hardware", json!({})).unwrap();
    let hw = run(&mut s, "set_rack", json!({ "station": "PLC1", "number": "0", "slots": 8, "part": "6ES7 390" })).unwrap();
    assert_eq!(hw["stations"][0]["racks"], json!([{ "number": "0", "slots": 8, "part": "6ES7 390" }]), "the configuration made rack 0, which is changed");
    for card in ["-A1", "-A2"] {
        run(&mut s, "set_plc_card", json!({ "card": card, "rack": 0, "device": "GEN.PLC-DIO16", "start_byte": 4, "output_byte": 4 })).unwrap();
    }
    let prj = s.project().unwrap();
    let rack = prj.plc.station("PLC1").unwrap().racks[0].id;
    assert!(rack != 0 && prj.plc_cards.values().all(|c| c.rack == rack));
    let hw = run(&mut s, "get_plc_hardware", json!({})).unwrap();
    assert_eq!(hw["stations"][0]["modules"][0]["rack"], 0);
    assert!(hw["problems"].as_array().unwrap().iter().any(|p| p == "Address ranges of -A1 and -A2 overlap"), "{}", hw["problems"]);
    // Saved and reloaded.
    let text = serde_json::to_string(s.project().unwrap()).unwrap();
    let mut again = with_project(serde_json::from_str(&text).unwrap());
    assert_eq!(run(&mut again, "get_plc_hardware", json!({})).unwrap(), hw);
    // A slot beyond the rack's, a rack the station lacks after it was removed.
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "slot": 8 })).unwrap();
    assert!(hw["problems"].as_array().unwrap().iter().any(|p| p == "PLC card -A2: slot 8 is beyond the 8 slots of rack 0 of PLC1"), "{}", hw["problems"]);
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "rack": 1 })).unwrap();
    assert_eq!(hw["stations"][0]["racks"][1]["number"], "1", "a rack number the station lacks makes the rack");
    let hw = run(&mut s, "remove_rack", json!({ "station": "PLC1", "number": "0" })).unwrap();
    assert_eq!(s.project().unwrap().plc_cards["-A1"].rack, 0, "its card stays on the station without rack");
    assert_eq!(hw["stations"][0]["racks"].as_array().unwrap().len(), 1);
    assert!(run(&mut s, "remove_rack", json!({ "station": "PLC1", "number": "0" })).unwrap_err().contains("No rack 0 in station PLC1"));
    assert!(run(&mut s, "set_rack", json!({ "station": "NONE", "number": "0" })).is_err());
}

/// Roadmap 2.30 PR 4, done when: two cards with overlapping output areas are reported.
#[test]
fn stored_address_areas_set_the_start_bytes_and_overlapping_ones_are_reported() {
    let mut s = demo();
    let hw = run(&mut s, "configure_plc_hardware", json!({})).unwrap();
    let areas = |hw: &Value, i: usize| hw["stations"][0]["modules"][i]["areas"].clone();
    assert_eq!((areas(&hw, 0), areas(&hw, 1)), (json!(["I0:16"]), json!(["Q0:16"])), "derived from the start bytes and the description");
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A1", "areas": "I0:16, Q2:8" })).unwrap();
    assert_eq!(areas(&hw, 0), json!(["I0:16", "Q2:8"]));
    assert_eq!(s.project().unwrap().plc_cards["-A1"].output_byte, Some(2), "the areas set the start bytes");
    assert!(hw["problems"].as_array().unwrap().is_empty(), "{}", hw["problems"]);
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "areas": "Q0:24" })).unwrap();
    assert!(hw["problems"].as_array().unwrap().iter().any(|p| p == "Address ranges of -A1 and -A2 overlap"), "{}", hw["problems"]);
    // A new start byte moves the stored areas with it.
    let mut hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "start_byte": 3 })).unwrap();
    hw.as_object_mut().unwrap().remove("addresses_changed");
    assert_eq!(areas(&hw, 1), json!(["Q3:24"]));
    assert!(hw["problems"].as_array().unwrap().is_empty(), "{}", hw["problems"]);
    // Saved and reloaded; empty text goes back to the derived areas.
    let text = serde_json::to_string(s.project().unwrap()).unwrap();
    let mut again = with_project(serde_json::from_str(&text).unwrap());
    assert_eq!(run(&mut again, "get_plc_hardware", json!({})).unwrap(), hw);
    let hw = run(&mut s, "set_plc_card", json!({ "card": "-A2", "areas": "" })).unwrap();
    assert!(s.project().unwrap().plc_cards["-A2"].areas.is_empty());
    assert_eq!(areas(&hw, 1), json!(["Q3:16"]));
    assert!(run(&mut s, "set_plc_card", json!({ "card": "-A2", "areas": "X1:8" })).unwrap_err().contains("Invalid address area X1:8"));
}

#[test]
fn address_areas_are_a_typed_step_that_undoes() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "configure_plc_hardware", json!({}), true, &[]);
    step(&p, &prj, "set_plc_card", json!({ "card": "-A1", "areas": "I4:16" }), true, &[]);
}
