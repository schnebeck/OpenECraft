#![allow(unused_imports)]
use openecraft_core::plc_hw::*;
// uses of the module
use openecraft_core::devdesc::{BusKind, DescPort, DeviceDescription, ModuleKind};

use openecraft_core::model::*;

use openecraft_core::issue::{Issue, Severity};

use openecraft_i18n::tr_fmt;

use std::collections::{BTreeMap, HashMap};

use openecraft_core::model::plc_hw::{Address, BusConnection, BusSystem, Hardware, PortRef, Scheme, Station, StationKind};

use openecraft_core::model::plc_hw::card_address;

use openecraft_core::model::plc_hw::{card_word_address, parse_word_address, word_width};
use openecraft_core::netlist::Netlist;
use openecraft_core::sample::demo_project;

#[test]
fn an_imported_cpu_without_network_data_does_not_gain_profinet_ports() {
    let mut prj=Project::default();
    prj.plc.descriptions.push(DeviceDescription {id:"SourceCPU".into(),kind:ModuleKind::Cpu,..Default::default()});
    let mut station=Station {name:"Source".into(),device:"SourceCPU".into(),..Default::default()};
    assert!(ports(&prj,&station).is_empty());
    prj.plc.networks.push(BusSystem {id:7,name:"Configured".into(),kind:BusKind::EtherCat,..Default::default()});
    station.bus=7;
    assert_eq!(ports(&prj,&station).iter().map(|p|p.name.as_str()).collect::<Vec<_>>(),["IN","OUT"]);
    assert!(ports(&prj,&station).iter().all(|p|p.bus==BusKind::EtherCat));
}

fn addresses(prj: &Project) -> Vec<(String, String)> {
    openecraft_core::plc::points(prj, &Netlist::build(prj, true)).into_iter().map(|p| (p.card, p.address)).collect()
}

fn messages(prj: &Project) -> Vec<String> {
    problems(prj).into_iter().map(|i| i.message()).collect()
}

#[test]
fn schemes_format_and_parse_addresses() {
    assert_eq!(Scheme::Siemens.format(true, 2, 9, 0), "I3.1");
    assert_eq!(Scheme::Iec.format(false, 0, 3, 0), "%QX0.3");
    assert_eq!(Scheme::Rockwell.format(true, 4, 9, 3), "Local:3:I.Data.9");
    assert_eq!(parse_address("%IX3.1"), Some(Address { input: true, byte: 3, bit: 1, slot: None }));
    assert_eq!(parse_address("A1.0"), Some(Address { input: false, byte: 1, bit: 0, slot: None }));
    assert_eq!(parse_address("Local:3:O.Data.9"), Some(Address { input: false, byte: 1, bit: 1, slot: Some(3) }));
    assert_eq!(parse_address("I1.8"), None);
    assert_eq!(parse_address("M0.0"), None);
}

#[test]
fn automatic_configuration_of_the_demo() {
    let mut prj = demo_project();
    assert!(messages(&prj).is_empty(), "no checks without hardware");
    let res = auto_configure(&mut prj, false);
    assert_eq!((res.stations, res.networks, res.assigned), (1, 1, 2));
    let st = &prj.plc.stations[0];
    assert_eq!((st.name.as_str(), st.kind, st.device.as_str(), prj.plc.bus_name(st.bus)), ("PLC1", StationKind::Controller, "GEN.CPU-PN", "BUS_1"));
    assert_eq!(st.address, "192.168.0.1");
    let mods = modules(&prj, prj.plc.station_id("PLC1"));
    assert_eq!(mods.iter().map(|m| (m.card.as_str(), m.slot)).collect::<Vec<_>>(), [("-A1", 2), ("-A2", 3)]);
    // DI16 takes input bytes 0 and 1, DO16 output bytes 0 and 1.
    assert_eq!((mods[0].input_start, mods[0].input_bytes, mods[1].output_start, mods[1].output_bytes), (0, 2, 0, 2));
    assert!(messages(&prj).is_empty(), "{:?}", messages(&prj));
    assert!(openecraft_core::analysis::Analysis::build(&prj).issues.iter().all(|i| i.severity != Severity::Error));
    // Nothing left to do.
    assert_eq!(auto_configure(&mut prj, false), AutoResult::default());
}

#[test]
fn remote_io_shares_the_controller_address_space() {
    let mut prj = demo_project();
    prj.plc.stations.push(Station { name: "CPU".into(), device: "GEN.CPU-PN".into(), ..Default::default() });
    prj.plc.stations.push(Station { name: "ET1".into(), kind: StationKind::IoDevice, device: "GEN.IM-PN".into(), ..Default::default() });
    prj.plc_cards.insert("-A1".into(), PlcCard { station_name: "CPU".into(), ..Default::default() });
    prj.plc_cards.insert("-A2".into(), PlcCard { station_name: "ET1".into(), output_byte: Some(7), ..Default::default() });
    prj.upgrade_plc_ids();
    let res = auto_configure(&mut prj, false);
    assert_eq!((res.stations, res.networks, res.assigned, res.connections), (0, 1, 0, 1));
    let et = prj.plc.station("ET1").unwrap();
    assert_eq!((prj.plc.station_name(et.controller), et.device_number, et.address.as_str()), ("CPU", 1, "192.168.0.2"));
    assert_eq!(prj.plc_cards["-A2"].slot, "1", "remote I/O: modules from slot 1");
    let c = &prj.plc.connections[0];
    assert_eq!((prj.plc.port_text(&c.a), prj.plc.port_text(&c.b)), ("CPU:X1 P2".to_string(), "ET1:X1 P1".to_string()));
    assert_eq!(card_domain(&prj, "-A2"), "CPU");
    let a = addresses(&prj);
    assert!(a.contains(&("-A2".into(), "Q0.0".into())), "{a:?}");

    // Overlapping ranges in one address space are found, also by the address check.
    prj.plc_cards.get_mut("-A2").unwrap().start_byte = 0;
    prj.plc_cards.get_mut("-A1").unwrap().output_byte = Some(1);
    prj.plc_cards.get_mut("-A1").unwrap().start_byte = 0;
    let mut prj2 = prj.clone();
    prj2.plc_cards.get_mut("-A1").unwrap().device = "GEN.PLC-DIO16".into();
    prj2.plc_cards.get_mut("-A1").unwrap().output_byte = Some(0);
    assert!(messages(&prj2).iter().any(|m| m == "Address ranges of -A1 and -A2 overlap"), "{:?}", messages(&prj2));
}

#[test]
fn schemes_change_the_addresses_of_the_points() {
    let mut prj = demo_project();
    auto_configure(&mut prj, false);
    prj.plc.stations[0].scheme = Scheme::Iec;
    assert_eq!(convert_addresses(&mut prj), 5);
    let a = addresses(&prj);
    assert!(a.contains(&("-A1".into(), "%IX0.2".into())) && a.contains(&("-A2".into(), "%QX0.1".into())), "{a:?}");
    prj.plc.stations[0].scheme = Scheme::Rockwell;
    convert_addresses(&mut prj);
    let a = addresses(&prj);
    assert!(a.contains(&("-A2".into(), "Local:3:O.Data.1".into())), "{a:?}");
    prj.plc.stations[0].scheme = Scheme::Siemens;
    convert_addresses(&mut prj);
    assert!(addresses(&prj).contains(&("-A1".into(), "I0.1".into())));
    // New points continue in the scheme of the station.
    prj.plc.stations[0].scheme = Scheme::Iec;
    convert_addresses(&mut prj);
    let mut ctx = openecraft_core::ops::PlaceCtx::default();
    ctx.last_plc.insert("plc_in".into(), "-A1".into());
    let def = prj.symbol("plc_in").unwrap();
    let s = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, &def, openecraft_core::geom::p(200.0, 200.0), 0, false);
    assert_eq!((s.tag.as_str(), s.label.as_str()), ("-A1", "%IX0.3"));
}

#[test]
fn checks_of_the_hardware() {
    let mut prj = demo_project();
    auto_configure(&mut prj, false);
    prj.plc_cards.get_mut("-A2").unwrap().slot = "2".into();
    prj.plc_cards.get_mut("-A1").unwrap().device = "GEN.PLC-DI8".into();
    prj.plc.stations.push(Station { name: "HMI".into(), kind: StationKind::Hmi, bus: prj.plc.bus_id("BUS_1"), address: "192.168.0.1".into(), ..Default::default() });
    prj.plc.connections.push(BusConnection { bus: prj.plc.bus_id("BUS_1"), a: PortRef::named("PLC1", "X1 P1"), b: PortRef::named("PLC1", "X9"), ..Default::default() });
    prj.plc.connections.push(BusConnection { bus: prj.plc.bus_id("BUS_1"), a: PortRef::named("PLC1", "X1 P1"), b: PortRef::named("NONE", "P1"), ..Default::default() });
    prj.upgrade_plc_ids();
    let m = messages(&prj);
    for expected in [
        "PLC1: slot 2 of rack 0 is used by -A1 and -A2",
        "Address 192.168.0.1 is used by PLC1 and HMI",
        "Station HMI is not connected to bus BUS_1",
        "PLC1: the station has no port X9",
        "Bus connection to NONE:P1: the station does not exist",
        "Port PLC1:X1 P1 is connected more than once",
    ] {
        assert!(m.iter().any(|x| x == expected), "{expected}: {m:#?}");
    }
    // 3 inputs on an 8 channel module are fine; 9 are not.
    assert!(!m.iter().any(|x| x.contains("inputs used")));
    prj.plc_cards.insert("-A9".into(), PlcCard { station_name: "GONE".into(), ..Default::default() });
    assert!(messages(&prj).iter().any(|x| x == "PLC card -A9: station GONE does not exist"));
}

#[test]
fn renaming_stations_and_devices() {
    let mut prj = demo_project();
    auto_configure(&mut prj, false);
    prj.plc.stations[0].tag = "-A0".into();
    let id = prj.plc.station_id("PLC1");
    // Cards refer to the ID: a rename changes the name only.
    prj.plc.stations[0].name = "Main".into();
    assert_eq!(prj.plc.card_station(&prj.plc_cards["-A1"]), "Main");
    openecraft_core::ops::rename_device(&mut prj, "-A0", "-A10");
    assert_eq!(prj.plc.stations[0].tag, "-A10");
    connect(&mut prj, PortRef::new(id, "X1 P1"), PortRef::new(id, "X1 P2"), "-W1").unwrap();
    assert!(connect(&mut prj, PortRef::new(id, "X1 P1"), PortRef::new(id + 1000, "X1 P2"), "").is_err());
    remove_station(&mut prj, "Main");
    assert!(prj.plc.connections.is_empty() && prj.plc_cards["-A1"].station == 0);
}

/// Controller and two remote I/O stations on one bus system of `kind`.
fn line(kind: BusKind) -> Project {
    let mut prj = demo_project();
    let bus = prj.new_id();
    prj.plc.networks.push(BusSystem { id: bus, name: "NET".into(), kind, subnet: String::new() });
    prj.plc.stations.push(Station { name: "CPU".into(), tag: "-A0".into(), bus, ..Default::default() });
    for n in ["ET1", "ET2"] {
        prj.plc.stations.push(Station { name: n.into(), kind: StationKind::IoDevice, controller_name: "CPU".into(), bus, ..Default::default() });
    }
    prj.upgrade_plc_ids();
    prj
}

/// A port of the station `station` of `prj`.
fn port(prj: &Project, station: &str, port: &str) -> PortRef {
    PortRef::new(prj.plc.station_id(station), port)
}

#[test]
fn line_buses_take_two_cables_per_port() {
    let mut prj = line(BusKind::ProfibusDp);
    let res = auto_configure(&mut prj, false);
    assert_eq!(res.connections, 2);
    // The middle station has its incoming and outgoing cable on X1.
    let on_et1: Vec<String> = prj.plc.connections.iter().flat_map(|c| [&c.a, &c.b]).filter(|p| p.station == prj.plc.station_id("ET1")).map(|p| p.port.clone()).collect();
    assert_eq!(on_et1, ["X1", "X1"]);
    assert!(messages(&prj).is_empty(), "{:?}", messages(&prj));
    // A third cable on a full port replaces its oldest one.
    let (et1, et2, cpu) = (port(&prj, "ET1", "X1"), port(&prj, "ET2", "X1"), port(&prj, "CPU", "X1"));
    connect(&mut prj, et1.clone(), et2, "").unwrap();
    connect(&mut prj, cpu, et1, "").unwrap();
    assert!(messages(&prj).iter().all(|m| !m.contains("more than")), "{:?}", messages(&prj));
    prj.plc.connections.push(BusConnection { bus: prj.plc.bus_id("NET"), a: port(&prj, "ET1", "X1"), b: port(&prj, "CPU", "X1"), ..Default::default() });
    prj.plc.connections.push(BusConnection { bus: prj.plc.bus_id("NET"), a: port(&prj, "ET1", "X1"), b: port(&prj, "ET2", "X1"), ..Default::default() });
    assert!(messages(&prj).iter().any(|m| m == "Port ET1:X1 has more than 2 cables"), "{:?}", messages(&prj));

    // Ethernet ports take one cable.
    let mut prj = line(BusKind::Profinet);
    auto_configure(&mut prj, false);
    prj.plc.connections.push(BusConnection { bus: prj.plc.bus_id("NET"), a: port(&prj, "ET1", "X1 P1"), b: port(&prj, "ET2", "X1 P2"), ..Default::default() });
    assert!(messages(&prj).iter().any(|m| m == "Port ET1:X1 P1 is connected more than once"));
}

#[test]
fn bus_systems_named_by_older_files_are_referred_to_by_id() {
    let mut prj = line(BusKind::Profinet);
    auto_configure(&mut prj, false);
    assert_eq!(prj.plc.connections.len(), 2);
    // As files before roadmap 2.30 PR 1: bus systems without ID, which stations and connections name.
    let mut v = serde_json::to_value(&prj).unwrap();
    for n in v["plc"]["networks"].as_array_mut().unwrap() {
        n.as_object_mut().unwrap().remove("id");
    }
    for key in ["stations", "connections"] {
        for r in v["plc"][key].as_array_mut().unwrap() {
            let r = r.as_object_mut().unwrap();
            r.remove("bus");
            r.insert("network".into(), "NET".into());
        }
    }
    let mut old: Project = serde_json::from_value(v).unwrap();
    old.normalize();
    let id = old.plc.bus_id("NET");
    assert_ne!(id, 0);
    assert!(old.plc.stations.iter().all(|s| s.bus == id && s.network_name.is_empty()));
    assert!(old.plc.connections.iter().all(|c| c.bus == id && c.network_name.is_empty()));
    assert_eq!(messages(&old), messages(&prj));
    let again: Project = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    assert_eq!(again.plc, old.plc, "saved and reloaded");
    // A name without a bus system stays and is reported.
    let mut v = serde_json::to_value(&old).unwrap();
    v["plc"]["stations"][0].as_object_mut().unwrap().insert("network".into(), "GONE".into());
    let mut gone: Project = serde_json::from_value(v).unwrap();
    gone.normalize();
    assert_eq!(gone.plc.stations[0].network_name, "GONE");
    assert!(messages(&gone).iter().any(|m| m == "Station CPU: bus system GONE does not exist"), "{:?}", messages(&gone));
}

#[test]
fn stations_named_by_older_files_are_referred_to_by_id() {
    let mut prj = line(BusKind::Profinet);
    for tag in ["-A1", "-A2"] {
        prj.plc_cards.insert(tag.into(), PlcCard { station: prj.plc.station_id("ET1"), ..Default::default() });
    }
    auto_configure(&mut prj, false);
    let named = prj.plc.by_name();
    // As files before roadmap 2.30 PR 2: stations without ID, which cards, remote I/O and connections name.
    let mut v = serde_json::to_value(&prj).unwrap();
    let name = |id: &serde_json::Value| prj.plc.station_name(id.as_u64().unwrap()).to_string();
    for s in v["plc"]["stations"].as_array_mut().unwrap() {
        let s = s.as_object_mut().unwrap();
        s.remove("id");
        if let Some(c) = s.remove("controller_id") {
            s.insert("controller".into(), name(&c).into());
        }
    }
    for c in v["plc"]["connections"].as_array_mut().unwrap() {
        for end in ["a", "b"] {
            let p = c[end].as_object_mut().unwrap();
            let id = p.remove("station_id").unwrap();
            p.insert("station".into(), name(&id).into());
        }
    }
    for (_, c) in v["plc_cards"].as_object_mut().unwrap() {
        let c = c.as_object_mut().unwrap();
        let id = c.remove("station_id").unwrap();
        c.insert("station".into(), name(&id).into());
    }
    let mut old: Project = serde_json::from_value(v).unwrap();
    old.normalize();
    assert!(old.plc.stations.iter().all(|s| s.id != 0), "every station has an ID");
    let et1 = old.plc.station_id("ET1");
    assert_ne!(et1, 0);
    assert!(old.plc_cards.values().all(|c| c.station == et1 && c.station_name.is_empty()));
    assert_eq!(old.plc.station("ET2").unwrap().controller, old.plc.station_id("CPU"));
    assert!(old.plc.connections.iter().flat_map(|c| [&c.a, &c.b]).all(|p| p.station != 0 && p.station_name.is_empty()));
    assert_eq!(old.plc.by_name(), named);
    assert_eq!(messages(&old), messages(&prj));
    let again: Project = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    assert_eq!((&again.plc, &again.plc_cards), (&old.plc, &old.plc_cards), "saved and reloaded");
    // A renamed station keeps its cards, remote I/O and connections without a change of any other row.
    let mut renamed = old.clone();
    renamed.plc.stations.iter_mut().find(|s| s.name == "CPU").unwrap().name = "Main".into();
    assert_eq!(renamed.plc.station("ET1").unwrap().controller, old.plc.station_id("CPU"));
    assert_eq!(renamed.plc_cards, old.plc_cards);
    assert_eq!(messages(&renamed).len(), messages(&old).len());
    // A name without a station stays and is reported.
    let mut v = serde_json::to_value(&old).unwrap();
    let card = v["plc_cards"]["-A1"].as_object_mut().unwrap();
    card.remove("station_id");
    card.insert("station".into(), "GONE".into());
    let mut gone: Project = serde_json::from_value(v).unwrap();
    gone.normalize();
    assert_eq!(gone.plc_cards["-A1"].station_name, "GONE");
    assert!(messages(&gone).iter().any(|m| m == "PLC card -A1: station GONE does not exist"), "{:?}", messages(&gone));
}

#[test]
fn the_ids_of_stations_and_bus_systems_are_object_ids_the_counter_passes() {
    let mut prj = line(BusKind::Profinet);
    prj.plc_cards.insert("-A1".into(), PlcCard { station: prj.plc.station_id("ET1"), ..Default::default() });
    let ids: Vec<u64> = prj.plc.networks.iter().map(|n| n.id).chain(prj.plc.stations.iter().map(|s| s.id)).collect();
    let all = prj.object_ids();
    assert!(ids.iter().all(|id| *id != 0 && all.contains(id)), "{ids:?}");
    // As after a git merge of two branches of one project folder: the counter stored is below the IDs.
    prj.next_id = 1;
    prj.normalize();
    let fresh = prj.new_id();
    assert!(!ids.contains(&fresh), "a new object gets the ID of a station or bus system");
    assert!(ids.iter().all(|id| openecraft_core::objectid::counter_of(*id) < openecraft_core::objectid::counter_of(fresh)));
    // A card and a station whose station and bus system were deleted (by ID) say so instead of naming the hidden ID.
    prj.plc.stations.retain(|s| s.name != "ET1");
    prj.plc.networks.clear();
    let found = messages(&prj);
    assert!(found.iter().any(|m| m == "PLC card -A1: its station was deleted"), "{found:?}");
    assert!(found.iter().any(|m| m == "Station CPU: its bus system was deleted"), "{found:?}");
}

#[test]
fn a_baseline_with_plc_stations_is_written_in_the_newest_format() {
    use openecraft_core::model::compare::{Baseline, Stored};
    let mut prj = Project::default();
    let before = prj.file_format();
    assert!(before < NEWEST_FORMAT, "{before:?}");
    let mut kept = Project::default();
    let id = kept.new_id();
    kept.plc.stations.push(Station { id, name: "CPU".into(), ..Default::default() });
    prj.baselines.push(Baseline { name: "B1".into(), project: Stored(std::sync::Arc::new(kept)), ..Default::default() });
    assert_eq!(prj.file_format(), NEWEST_FORMAT, "0.1.7 reads the stations of the baseline only by name");
}

#[test]
fn a_card_that_is_a_variant_has_the_description_of_its_base() {
    use openecraft_core::parts::{FnKind, FunctionTemplate, Part, PartRef};
    let mut prj = Project::default();
    let functions = (0..8).map(|i| FunctionTemplate::new(FnKind::PlcInput, &format!("{}", i + 1))).collect();
    prj.parts.push(Part { number: "DI8".into(), group: "PLC".into(), functions, ..Default::default() });
    prj.parts.push(Part { number: "DI8.SPRING".into(), variant_of: "DI8".into(), description: "Spring terminals".into(), ..Default::default() });
    prj.devices.insert("-A2".into(), DeviceData { parts: vec![PartRef { number: "DI8.SPRING".into(), count: 1, ..Default::default() }], ..Default::default() });
    let d = description_of(&prj, "-A2").expect("the variant is a PLC card");
    assert_eq!((d.kind, d.inputs), (ModuleKind::DigitalInput, 8));
    assert_eq!(find_description(&prj, "DI8.SPRING").map(|d| d.inputs), Some(8));
}

#[test]
fn racks_of_older_files_become_rows_of_their_station() {
    let mut prj = line(BusKind::Profinet);
    let et1 = prj.plc.station_id("ET1");
    for (tag, rack, slot) in [("-A1", "0", "1"), ("-A2", "1", "1"), ("-A3", "1", "3")] {
        prj.plc_cards.insert(tag.into(), PlcCard { station: et1, rack_number: rack.into(), slot: slot.into(), ..Default::default() });
    }
    // As files before roadmap 2.30 PR 3: the cards hold the rack number, the stations no racks.
    let text = serde_json::to_string(&prj).unwrap();
    assert!(text.contains(r#""rack":"1""#) && !text.contains("racks"), "{text}");
    let mut old: Project = serde_json::from_str(&text).unwrap();
    old.normalize();
    let st = old.plc.station("ET1").unwrap();
    assert_eq!(st.racks.iter().map(|r| r.number.as_str()).collect::<Vec<_>>(), ["0", "1"]);
    let ids = old.object_ids();
    assert!(st.racks.iter().all(|r| r.id != 0 && ids.contains(&r.id)), "rack IDs are object IDs");
    assert!(old.plc_cards.values().all(|c| c.rack != 0 && c.rack_number.is_empty()));
    assert_eq!(old.plc_cards["-A2"].rack, old.plc_cards["-A3"].rack);
    assert_eq!(old.plc.card_rack(&old.plc_cards["-A2"]), "1");
    assert_eq!(old.plc.card_named(&old.plc_cards["-A2"]), prj.plc.card_named(&prj.plc_cards["-A2"]), "the same by name");
    let again: Project = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
    assert_eq!((&again.plc, &again.plc_cards), (&old.plc, &old.plc_cards), "saved and reloaded");
    // A slot beyond the rack's slot count, a card on a removed rack, on a rack number its station lacks.
    let mut checked = old.clone();
    let st = checked.plc.stations.iter_mut().find(|s| s.name == "ET1").unwrap();
    st.racks[1].slots = 3;
    st.racks.remove(0);
    checked.plc_cards.get_mut("-A2").unwrap().rack_number = "7".into();
    let found = messages(&checked);
    assert!(found.iter().any(|m| m == "PLC card -A3: slot 3 is beyond the 3 slots of rack 1 of ET1"), "{found:?}");
    assert!(found.iter().any(|m| m == "PLC card -A1: its rack was deleted"), "{found:?}");
    assert!(found.iter().any(|m| m == "PLC card -A2: rack 7 of station ET1 does not exist"), "{found:?}");
    // A card taken off its station keeps the number of its rack, also when the rack goes.
    let mut off = old.clone();
    let mut card = off.plc_cards["-A2"].clone();
    off.plc.leave_station(&mut card);
    assert_eq!((card.station, card.rack, card.rack_number.as_str()), (0, 0, "1"));
    off.plc_cards.insert("-A2".into(), card);
    off.plc.stations.iter_mut().for_each(|s| s.racks.clear());
    assert_eq!(off.plc.card_rack(&off.plc_cards["-A2"]), "1");
    // A removed station leaves its cards their rack number, which they take to the next station.
    remove_station(&mut old, "ET1");
    assert_eq!(old.plc_cards["-A3"].rack_number, "1");
    old.plc_cards.get_mut("-A3").unwrap().station = old.plc.station_id("ET2");
    old.settle_racks();
    assert_eq!(old.plc.station("ET2").unwrap().racks.iter().map(|r| r.number.as_str()).collect::<Vec<_>>(), ["1"]);
}
