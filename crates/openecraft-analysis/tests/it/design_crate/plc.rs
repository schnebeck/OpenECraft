#![allow(unused_imports)]
use openecraft_core::plc::*;
use openecraft_core::charset::Changed;
// uses of the module
use openecraft_core::model::*;
use openecraft_core::netlist::{pin_designation, Netlist};
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, HashMap, HashSet};
use openecraft_core::sample::demo_project;

fn nl(prj: &Project) -> Netlist {
    Netlist::build(prj, true)
}

#[test]
fn points_of_the_demo() {
    let prj = demo_project();
    assert_eq!(cards(&prj), vec!["-A1".to_string(), "-A2".to_string()]);
    let pts = points(&prj, &nl(&prj));
    let addrs: Vec<&str> = pts.iter().map(|p| p.address.as_str()).collect();
    assert_eq!(addrs, ["I0.0", "I0.1", "I0.2", "Q0.0", "Q0.1"]);
    assert!(pts[0].input && !pts[3].input);
    assert!(pts[0].connected.contains("-B1"), "{}", pts[0].connected);
    assert_eq!(address_key("%I10.7"), ("I".into(), 10, 7));
}

#[test]
fn addresses_that_are_not_byte_and_bit_compare_as_text() {
    assert_eq!(address_key("E1"), ("E".into(), 1, 0));
    for (a, b) in [("A1.2.1", "A1.3.1"), ("A1_3.1", "A1_4.1"), ("1.11.1", "1.12.1"), ("Pump on", "Pump off")] {
        assert_ne!(address_key(a), address_key(b), "{a} and {b}");
    }
    assert_eq!(address_key("%a1_3.1"), address_key("A1_3.1"));
}

#[test]
fn readdressing_uses_the_card_start_byte() {
    let mut prj = demo_project();
    prj.plc_cards.insert("-A2".into(), PlcCard { start_byte: 4, ..Default::default() });
    assert_eq!(readdress(&mut prj, "-A2"), 2);
    let pts = points(&prj, &nl(&prj));
    let a2: Vec<&str> = pts.iter().filter(|p| p.card == "-A2").map(|p| p.address.as_str()).collect();
    assert_eq!(a2, ["Q4.0", "Q4.1"]);
    assert_eq!(readdress(&mut prj, "-A2"), 0, "nothing left to change");
}

#[test]
fn symbol_table_round_trip() {
    let mut prj = demo_project();
    let table = symbol_table(&prj, &nl(&prj));
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines[0], "Name;Data Type;Logical Address;Comment");
    assert_eq!(lines.len(), 6);
    assert!(lines.contains(&"Part_present;Bool;%I0.0;-A1 Part present"), "{table}");
    // Names stay unique ("Motor running" is not used twice here, but the rule holds).
    let names: HashSet<&str> = lines[1..].iter().map(|l| l.split(';').next().unwrap()).collect();
    assert_eq!(names.len(), 5);

    let import = "\"Name\",\"Data Type\",\"Logical Address\",\"Comment\"\nX,Bool,%I0.1,Reset button\nY,Bool,%Q0.1,\n";
    assert_eq!(import_symbol_table(&mut prj, import).unwrap(), 2);
    let pts = points(&prj, &nl(&prj));
    let text = |a: &str| pts.iter().find(|p| p.address == a).unwrap().function_text.clone();
    assert_eq!(text("I0.1"), "Reset button");
    assert_eq!(text("Q0.1"), "Y", "name when there is no comment");
    assert!(import_symbol_table(&mut prj, "Name;Comment\nx;y\n").is_err());
}

#[test]
fn iec_global_variables_per_address_space() {
    let mut prj = demo_project();
    let gvl = global_variables(&prj, &nl(&prj));
    assert!(gvl.starts_with("VAR_GLOBAL\n"), "{gvl}");
    assert!(gvl.contains("    Part_present AT %IX0.0 : BOOL; (* -A1 Part present *)\n"), "{gvl}");
    assert!(gvl.contains("    Valve AT %QX0.0 : BOOL;"), "{gvl}");
    openecraft_core::plc_hw::auto_configure(&mut prj, false);
    let gvl = global_variables(&prj, &nl(&prj));
    assert!(gvl.starts_with("(* PLC1 *)\nVAR_GLOBAL\n") && gvl.ends_with("END_VAR\n\n"), "{gvl}");
    // Exported comments carry the card; importing them gives the plain text again.
    let table = symbol_table(&prj, &nl(&prj));
    assert_eq!(import_symbol_table(&mut prj, &table).unwrap(), 0);
}

#[test]
fn vendor_tag_formats() {
    let prj = openecraft_core::sample::demo_project();
    let nl = Netlist::build(&prj, true);
    let n = tags(&prj, &nl).len();
    assert!(n > 0);
    let tia = tia_tags(&prj, &nl);
    assert_eq!(tia[0][..5], ["Name", "Path", "Data Type", "Logical Address", "Comment"]);
    assert_eq!(tia.len(), n + 1);
    assert!(tia[1..].iter().all(|r| r[2] == "Bool" && (r[3].starts_with("%I") || r[3].starts_with("%Q"))), "{tia:?}");
    let rw = rockwell_tags(&prj, &nl);
    let lines: Vec<&str> = rw.lines().collect();
    assert_eq!(lines[3], "TYPE,SCOPE,NAME,DESCRIPTION,DATATYPE,SPECIFIER,ATTRIBUTES");
    assert_eq!(lines.len(), 4 + n);
    assert!(lines[4].starts_with("ALIAS,,\"") && lines[4].contains("\"Local:"), "{}", lines[4]);
    // The workbook for TIA Portal reads back.
    let ex = openecraft_core::exporters::builtin().into_iter().find(|e| e.name == "plc_tia").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let bytes = (ex.run)(&prj, &an, &openecraft_core::params::Args(&serde_json::Map::new())).unwrap().into_bytes();
    let sheets = openecraft_core::xlsx::read(&bytes).unwrap();
    assert_eq!(sheets[0].0, "PLC Tags");
    assert_eq!(sheets[0].1.len(), n + 1);
}

/// The global variable list of example 4 as TwinCAT 3.1.4024 took it with *Add › Existing Item*
/// (#847): its program ran over ADS by these names. A change of the export has to be tried in
/// TwinCAT again before this file changes.
#[test]
fn twincat_export_of_the_conveyor_is_the_one_tried_in_twincat() {
    let prj = demo_project();
    let ex = openecraft_core::exporters::builtin().into_iter().find(|e| e.name == "plc_twincat").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let exported = (ex.run)(&prj, &an, &openecraft_core::params::Args(&serde_json::Map::new())).unwrap();
    assert!(exported.changed.is_empty(), "{:?}", exported.changed);
    let gvl = String::from_utf8(exported.content.into_bytes()).unwrap();
    let tried = include_str!("conveyor.TcGVL").replace("\r\n", "\n");
    assert_eq!(gvl.replace("\r\n", "\n"), tried);
}

#[test]
fn large_nets_list_twenty_targets() {
    use openecraft_core::geom::p;
    use openecraft_core::model::{SymbolInst, Wire};
    let mut prj = Project::default();
    // A PLC input on a potential with many other connection points.
    let add = |prj: &mut Project, sym: &str, tag: &str, label: &str, x: f32| {
        let id = prj.new_id();
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(x, 100.0), tag: tag.into(), label: label.into(), ..Default::default() });
    };
    add(&mut prj, "plc_in", "-A1", "I0.0", 20.0);
    for i in 0..30 {
        add(&mut prj, "term", "-X1", &(i + 1).to_string(), 40.0 + 8.0 * i as f32);
    }
    let symbols = prj.symbol_table();
    let pins: Vec<openecraft_core::geom::P> = prj.pages[0].symbols.iter().map(|s| symbols.get(&s.sym).unwrap().pin_world(0, s.pos, 0, false)).collect();
    for w in pins.windows(2) {
        let id = prj.new_id();
        prj.pages[0].wires.push(Wire { id, a: w[0], b: p(w[0].x, w[0].y - 8.0), ..Default::default() });
        let id = prj.new_id();
        prj.pages[0].wires.push(Wire { id, a: p(w[0].x, w[0].y - 8.0), b: p(w[1].x, w[1].y - 8.0), ..Default::default() });
        let id = prj.new_id();
        prj.pages[0].wires.push(Wire { id, a: p(w[1].x, w[1].y - 8.0), b: w[1], ..Default::default() });
    }
    let point = points(&prj, &nl(&prj)).into_iter().next().unwrap();
    assert!(point.connected.ends_with(", … (+10)"), "{}", point.connected);
    assert_eq!(point.connected.matches("-X1:").count(), 20);
}

#[test]
fn step7_twincat_and_schneider_exports() {
    let prj = openecraft_core::sample::demo_project();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let nl = &an.netlist;
    let n = tags(&prj, nl).iter().filter(|(_, p)| absolute(&prj, p).is_some()).count();
    assert!(n > 0);
    let sdf = step7_sdf(&prj, nl);
    assert_eq!(sdf.lines().count(), n);
    let first = sdf.lines().next().unwrap();
    let fields: Vec<&str> = first.split("\",\"").collect();
    assert_eq!(fields.len(), 4, "{first}");
    assert_eq!(fields[0].trim_start_matches('"').len(), 24);
    assert_eq!(fields[1].len(), 12);
    assert!(fields[1].starts_with('I') || fields[1].starts_with('Q'));
    assert_eq!(fields[2], "BOOL      ");
    let gvl = twincat_gvl(&prj, nl);
    assert!(gvl.contains("<TcPlcObject") && gvl.contains("VAR_GLOBAL") && gvl.contains("END_VAR"));
    assert_eq!(gvl.matches(" AT %").count(), n);
    let xsy = schneider_xsy(&prj, nl);
    assert!(xsy.starts_with("<?xml") && xsy.contains("<VariablesExchangeFile>"));
    assert!(xsy.matches("<variables ").count() >= 1);
    assert!(xsy.contains("typeName=\"EBOOL\" topologicalAddress=\"%"));
}

#[test]
fn mitsubishi_devices_are_octal() {
    let prj = openecraft_core::sample::demo_project();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let csv = mitsubishi_comments(&prj, &an.netlist);
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("\"Device Name\",\"Comment\""));
    let devices: Vec<&str> = lines.map(|l| l.split(',').next().unwrap().trim_matches('"')).collect();
    assert!(!devices.is_empty());
    assert!(devices.iter().all(|d| (d.starts_with('X') || d.starts_with('Y')) && d[1..].chars().all(|c| ('0'..='7').contains(&c))), "{devices:?}");
}

#[test]
fn readdressing_keeps_the_addresses_of_analog_points() {
    let mut prj = Project::default();
    for (i, (sym, label)) in [("plc_in", "I9.9"), ("plc_ai", "IW64"), ("plc_out", "Q9.9"), ("plc_ao", "QW80"), ("plc_out", "Q9.8")].into_iter().enumerate() {
        let id = prj.new_id();
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), tag: "-A1".into(), label: label.into(), pos: openecraft_core::geom::p(40.0 + 40.0 * i as f32, 100.0), ..Default::default() });
    }
    assert_eq!(readdress(&mut prj, "-A1"), 3);
    let labels: Vec<&str> = prj.pages[0].symbols.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["I0.0", "IW64", "Q0.0", "QW80", "Q0.1"]);
}

/// Places `key` like a click in the editor: on `card`, or on a new card.
fn place(prj: &mut Project, key: &str, card: Option<&str>) -> SymbolInst {
    let mut ctx = openecraft_core::ops::PlaceCtx::default();
    if let Some(card) = card {
        ctx.last_plc.insert(key.into(), card.into());
    }
    let def = prj.symbol(key).unwrap();
    let x = 40.0 + 20.0 * prj.pages[0].symbols.len() as f32;
    let s = openecraft_core::ops::new_symbol(prj, 0, &ctx, &def, openecraft_core::geom::p(x, 100.0), 0, false);
    prj.pages[0].symbols.push(s.clone());
    s
}

fn labels(prj: &Project, card: &str) -> Vec<String> {
    prj.pages[0].symbols.iter().filter(|s| s.tag == card).map(|s| s.label.clone()).collect()
}

#[test]
fn analog_points_are_words_and_continue_their_prefix() {
    let mut prj = Project::default();
    let card = place(&mut prj, "plc_ai", None).tag;
    place(&mut prj, "plc_ai", Some(&card));
    assert_eq!(labels(&prj, &card), ["IW0", "IW2"], "words, not bits (I0.0, I0.1)");
    let pts = points(&prj, &nl(&prj));
    assert!(pts.iter().all(|p| p.io_kind() == "AI" && p.analog_type.as_deref() == Some("Int") && p.input), "{pts:?}");
    // The prefix and size of the card's own addresses go on.
    prj.pages[0].symbols[1].label = "AIW0".into();
    prj.pages[0].symbols.remove(0);
    assert_eq!(place(&mut prj, "plc_ai", Some(&card)).label, "AIW2");
    for s in &mut prj.pages[0].symbols {
        s.label = s.label.replace("AIW", "AID");
    }
    prj.pages[0].symbols[1].label = "AID4".into();
    assert_eq!(place(&mut prj, "plc_ai", Some(&card)).label, "AID8");
    assert_eq!(points(&prj, &nl(&prj))[0].data_type, "DInt");
    let out = place(&mut prj, "plc_ao", None);
    assert_eq!((out.label.as_str(), points(&prj, &nl(&prj)).iter().find(|p| p.id == out.id).unwrap().io_kind()), ("QW0", "AO"));
    // Beside digital inputs of the card, the first word follows their bytes.
    let mut prj = Project::default();
    let di = place(&mut prj, "plc_in", None).tag;
    for _ in 0..8 {
        place(&mut prj, "plc_in", Some(&di));
    }
    let mut ctx = openecraft_core::ops::PlaceCtx::default();
    ctx.last_plc.insert("plc_ai".into(), di.clone());
    let def = prj.symbol("plc_ai").unwrap();
    assert_eq!(openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, &def, openecraft_core::geom::p(0.0, 0.0), 0, false).label, "IW2");
}

#[test]
fn copies_of_the_builtin_points_keep_their_signal() {
    for (key, function, label, io) in [("plc_in", "fn.plc_di", "I0.0", "DI"), ("plc_out", "fn.plc_do", "Q0.0", "DO"), ("plc_ai", "fn.plc_ai", "IW0", "AI"), ("plc_ao", "fn.plc_ao", "QW0", "AO")] {
        let mut prj = Project::default();
        let copy = openecraft_core::symlib::from_def(&prj.symbol(key).unwrap(), &prj.symbols);
        assert_ne!(copy.key, key);
        let copy: openecraft_core::symlib::UserSymbol = serde_json::from_str(&serde_json::to_string(&copy).unwrap()).unwrap();
        prj.symbols.push(copy.clone());
        let s = place(&mut prj, &copy.key, None);
        assert_eq!(openecraft_core::functions::of_symbol(&prj, &s).unwrap().key, function, "{key}");
        assert_eq!(s.label, label, "{key}");
        assert_eq!(points(&prj, &nl(&prj))[0].io_kind(), io, "{key}");
    }
}

#[test]
fn new_cards_start_after_the_bytes_of_the_others() {
    let mut prj = Project::default();
    let a = place(&mut prj, "plc_in", None).tag;
    place(&mut prj, "plc_in", Some(&a));
    let q = place(&mut prj, "plc_out", None);
    assert_eq!(q.label, "Q0.0", "outputs are an address area of their own");
    let b = place(&mut prj, "plc_in", None);
    assert_ne!(b.tag, a);
    assert_eq!(b.label, "I1.0");
    let ai = place(&mut prj, "plc_ai", None);
    assert_eq!(ai.label, "IW2");
    assert_eq!(place(&mut prj, "plc_out", None).label, "Q1.0");
    let issues = openecraft_core::analysis::Analysis::build(&prj).issues;
    assert!(!issues.iter().any(|i| i.message().starts_with("PLC address")), "{:#?}", issues.iter().map(|i| i.message()).collect::<Vec<_>>());
    // Readdressing keeps a card where it was placed.
    assert_eq!(readdress(&mut prj, &b.tag), 0);
    assert_eq!(readdress(&mut prj, &ai.tag), 0);
    // Analog cards start on a word.
    let mut prj = Project::default();
    place(&mut prj, "plc_in", None);
    let ai = place(&mut prj, "plc_ai", None);
    assert_eq!(ai.label, "IW2", "not IW1");
    assert_eq!(place(&mut prj, "plc_ai", Some(&ai.tag)).label, "IW4");
}

#[test]
fn readdressing_gives_analog_cards_consecutive_words() {
    let mut prj = Project::default();
    let card = place(&mut prj, "plc_ai", None).tag;
    for label in ["IW80", "IW70"] {
        place(&mut prj, "plc_ai", Some(&card));
        prj.pages[0].symbols.last_mut().unwrap().label = label.into();
    }
    assert_eq!(set_card(&mut prj, &card, PlcCard { start_byte: 64, ..Default::default() }), 3);
    assert_eq!(labels(&prj, &card), ["IW64", "IW66", "IW68"]);
    assert_eq!(set_card(&mut prj, &card, PlcCard { start_byte: 64, description: "AI 4x".into(), ..Default::default() }), 0, "only addresses move a card");
    // A prefix of their own stays, with its size.
    prj.pages[0].symbols[0].label = "AID0".into();
    assert_eq!(readdress(&mut prj, &card), 3);
    assert_eq!(labels(&prj, &card), ["AID64", "AID68", "AID72"]);
    let m = openecraft_core::plc_hw::modules(&prj, 0).into_iter().find(|m| m.card == card).unwrap();
    assert_eq!((m.inputs_used, m.input_bytes, m.input_start), (3, 12, 64));
}

#[test]
fn analog_addresses_follow_the_scheme_of_the_station() {
    let mut prj = Project::default();
    let card = place(&mut prj, "plc_ai", None).tag;
    place(&mut prj, "plc_ai", Some(&card));
    openecraft_core::plc_hw::auto_configure(&mut prj, false);
    let module = openecraft_core::plc_hw::modules(&prj, prj.plc.station_id("PLC1")).into_iter().find(|m| m.card == card).unwrap();
    assert_eq!((module.inputs_used, module.input_bytes), (2, 4));
    assert!(plcnext_xml(&prj, &nl(&prj)).contains("<globalVars name=\"PLC1\">"));
    prj.plc.stations[0].scheme = openecraft_core::plc_hw::Scheme::Iec;
    openecraft_core::plc_hw::convert_addresses(&mut prj);
    assert_eq!(labels(&prj, &card), ["%IW0", "%IW2"]);
    prj.plc.stations[0].scheme = openecraft_core::plc_hw::Scheme::Rockwell;
    openecraft_core::plc_hw::convert_addresses(&mut prj);
    let slot = prj.plc_cards[&card].slot.clone();
    assert_eq!(labels(&prj, &card), [format!("Local:{slot}:I.Ch0Data"), format!("Local:{slot}:I.Ch1Data")]);
    assert_eq!(place(&mut prj, "plc_ai", Some(&card)).label, format!("Local:{slot}:I.Ch2Data"));
    prj.plc.stations[0].scheme = openecraft_core::plc_hw::Scheme::Siemens;
    openecraft_core::plc_hw::convert_addresses(&mut prj);
    assert_eq!(labels(&prj, &card), ["IW0", "IW2", "IW4"]);
}

#[test]
fn analog_points_in_the_exports() {
    let mut prj = Project::default();
    let card = place(&mut prj, "plc_ai", None).tag;
    prj.pages[0].symbols[0].label = "IW64".into();
    prj.pages[0].symbols[0].function_text = "Pressure".into();
    let table = symbol_table(&prj, &nl(&prj));
    assert!(table.contains("Pressure;Int;%IW64;"), "{table}");
    let gvl = global_variables(&prj, &nl(&prj));
    assert!(gvl.contains("    Pressure AT %IW64 : Int;"), "{gvl}");
    let tia = tia_tags(&prj, &nl(&prj));
    assert_eq!(tia[1][2..4], ["Int", "%IW64"]);
    let nx = plcnext_xml(&prj, &nl(&prj));
    assert!(nx.contains("<variable name=\"Pressure\" address=\"%IW64\">") && nx.contains("<INT/>"), "{nx}");
    // Other forms keep their address but get no direct address.
    prj.pages[0].symbols[0].label = "AIW0".into();
    assert!(symbol_table(&prj, &nl(&prj)).contains("Pressure;Int;AIW0;"));
    assert!(global_variables(&prj, &nl(&prj)).contains("    Pressure : Int;"));
    assert_eq!(tia_tags(&prj, &nl(&prj)).len(), 1);
    assert!(!card.is_empty());
}

/// Element names must nest; no XML parser is a dependency of the crate.
fn well_formed(xml: &str) -> bool {
    let mut stack = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        let Some(j) = rest.find('>') else { return false };
        let tag = &rest[..j];
        rest = &rest[j + 1..];
        if tag.starts_with('?') || tag.starts_with('!') || tag.ends_with('/') { continue; }
        if let Some(name) = tag.strip_prefix('/') {
            if stack.pop() != Some(name.to_string()) { return false; }
        } else {
            let Some(n) = tag.split_whitespace().next() else { return false };
            stack.push(n.to_string());
        }
    }
    stack.is_empty() && !rest.contains('>')
}

#[test]
fn plcnext_export_matches_the_expected_file() {
    let prj = demo_project();
    let xml = plcnext_xml(&prj, &nl(&prj));
    assert!(well_formed(&xml), "{xml}");
    assert_eq!(xml, include_str!("../../../../openecraft-design/src/plc/testdata/plcnext_demo.xml").replace("\r\n", "\n"));
}

#[test]
fn plcnext_data_types_are_plcopen_elements() {
    assert_eq!(plcopen_type("Int"), "<INT/>");
    assert_eq!(plcopen_type(" real "), "<REAL/>");
    assert_eq!(plcopen_type("String"), "<string/>");
    assert_eq!(plcopen_type("WString"), "<wstring/>");
    assert_eq!(plcopen_type("Time_of_day"), "<TOD/>");
    assert_eq!(plcopen_type("Int 16"), "<derived name=\"Int 16\"/>");
    assert_eq!(plcopen_type("ARRAY[0..3] OF INT"), "<derived name=\"ARRAY[0..3] OF INT\"/>");
    assert_eq!(plcopen_type("Int<16>"), "<derived name=\"Int&lt;16&gt;\"/>");
    // A free-text data type of a channel (the PLC table's Data type column).
    let mut prj = Project::default();
    prj.symbols.push(openecraft_core::symlib::UserSymbol {
        key: "user:ai".into(),
        func: openecraft_core::symbols::Func::Plc,
        plc_channels: vec![openecraft_core::symbols::PlcChannelDef {
            key: "ai".into(),
            input: Some(true),
            analog: true,
            data_type: "Int".into(),
            designation: "0".into(),
            pins: vec![0],
            signal_pin: Some(0),
            ..Default::default()
        }],
        pins: vec![openecraft_core::symlib::UserPin { pos: openecraft_core::geom::p(0.0, 0.0), label: "1".into(), internal: false }],
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:ai".into(), tag: "-A1".into(), pos: openecraft_core::geom::p(40.0, 20.0), pins: vec!["1".into()], ..Default::default() });
    channels::set(&mut prj, 1, 0, "address", "%IW64").unwrap();
    channels::set(&mut prj, 1, 0, "symbol", "Pressure").unwrap();
    for (ty, element) in [("Int", "<INT/>"), ("Int 16", "<derived name=\"Int 16\"/>"), ("Int<16>", "<derived name=\"Int&lt;16&gt;\"/>"), ("String", "<string/>")] {
        channels::set(&mut prj, 1, 0, "data_type", ty).unwrap();
        let xml = plcnext_xml(&prj, &nl(&prj));
        assert!(well_formed(&xml), "{xml}");
        assert!(xml.contains(&format!("address=\"%IW64\">
            <type>{element}</type>
")), "{ty}: {xml}");
    }
}

#[test]
fn plcnext_registered_as_exporter() {
    assert!(openecraft_core::exporters::builtin().iter().any(|e| e.name == "plc_plcnext"));
}

/// The demo with the symbolic names `names` on its first points.
fn with_symbolic(names: &[&str]) -> Project {
    let mut prj = demo_project();
    let pts = points(&prj, &nl(&prj));
    for (p, name) in pts.iter().zip(names) {
        assert!(edit_point(&mut prj, p, &p.address, name, &p.function_text).unwrap());
    }
    prj
}

#[test]
fn symbolic_names_a_tool_does_not_accept_are_mapped_and_listed() {
    let long = "Störung Hauptschalter Schrank 1 offen";
    let prj = with_symbolic(&[long, long, "Reset_ok"]);
    let net = nl(&prj);
    // STEP 7 classic takes 24 characters: both are cut and told apart, not cut alike.
    let (tags7, changed) = tags_in(&prj, &net, &step7_charset());
    assert_eq!(tags7[0].0, "Stoerung_Hauptschalter_S");
    assert_eq!(tags7[1].0, "Stoerung_Hauptschalter_2");
    assert_eq!(tags7[2].0, "Reset_ok");
    assert_eq!(
        changed,
        [Changed { from: long.into(), to: "Stoerung_Hauptschalter_S".into() }, Changed { from: long.into(), to: "Stoerung_Hauptschalter_2".into() }]
    );
    let sdf = step7_sdf(&prj, &net);
    assert!(sdf.contains("\"Stoerung_Hauptschalter_S\"") && sdf.contains("\"Stoerung_Hauptschalter_2\""), "{sdf}");
    // Rockwell takes 40: the whole name in its characters.
    let rockwell = changed_tags(&prj, &net, &rockwell_charset());
    assert_eq!(rockwell[0].to, "Stoerung_Hauptschalter_Schrank_1_offen");
    assert_eq!(rockwell[1].to, "Stoerung_Hauptschalter_Schrank_1_offen_2");
    assert!(rockwell_tags(&prj, &net).contains("\"Stoerung_Hauptschalter_Schrank_1_offen_2\""));
}

#[test]
fn names_from_function_texts_are_not_listed() {
    let prj = demo_project();
    let net = nl(&prj);
    assert!(changed_tags(&prj, &net, &step7_charset()).is_empty());
    assert_eq!(tags(&prj, &net)[0].0, "Part_present");
}

#[test]
fn the_plc_exporters_declare_their_characters_and_return_the_changes() {
    let prj = with_symbolic(&["Motor 1 ein"]);
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let none = serde_json::Map::new();
    for e in openecraft_core::exporters::builtin().into_iter().filter(|e| e.name.starts_with("plc_") && e.name != "plc_mitsubishi") {
        let accepts = e.accepts.clone().unwrap_or_else(|| panic!("{} declares no characters", e.name));
        assert!(accepts.accepts_name("Motor_1_ein") && !accepts.accepts_name("Motor 1 ein"));
        let out = (e.run)(&prj, &an, &openecraft_core::params::Args(&none)).unwrap();
        assert_eq!(out.changed, [Changed { from: "Motor 1 ein".into(), to: "Motor_1_ein".into() }], "{}", e.name);
    }
    let svg = openecraft_core::exporters::builtin().into_iter().find(|e| e.name == "svg").unwrap();
    assert!(svg.accepts.is_none());
}

#[test]
fn points_on_a_page_that_is_not_analysed_are_left_out() {
    let mut prj = demo_project();
    assert!(!points(&prj, &nl(&prj)).is_empty());
    prj.page_types.push(openecraft_core::model::page_types::PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    for p in prj.pages.iter_mut().filter(|p| p.kind == PageKind::Schematic) {
        p.type_key = "draft".into();
    }
    assert!(points(&prj, &nl(&prj)).is_empty());
}

#[test]
fn the_channels_of_a_module_count_by_the_type_of_their_page() {
    use openecraft_core::model::page_types::PageType;
    let mut prj = Project::default();
    let channel = |index: u16, pin: usize| openecraft_core::symbols::PlcChannelDef { key: format!("di{index}"), input: Some(true), index, designation: index.to_string(), pins: vec![pin], signal_pin: Some(pin), ..Default::default() };
    prj.symbols.push(openecraft_core::symlib::UserSymbol {
        key: "user:di".into(),
        func: Func::Plc,
        plc_channels: vec![channel(0, 0), channel(1, 1)],
        pins: (0..2).map(|i| openecraft_core::symlib::UserPin { pos: openecraft_core::geom::p(8.0 * i as f32, 0.0), label: (i + 1).to_string(), internal: false }).collect(),
        ..Default::default()
    });
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    prj.page_types.push(PageType { key: "wired".into(), base: "overview".into(), analysed: true, ..Default::default() });
    for (id, kind, ty, card) in [(10, PageKind::Schematic, "draft", "-A1"), (20, PageKind::Overview, "wired", "-A2")] {
        let mut page = Page::new(id, &id.to_string(), "", kind);
        page.type_key = ty.into();
        page.symbols.push(SymbolInst { id: id + 1, sym: "user:di".into(), tag: card.into(), pos: openecraft_core::geom::p(40.0, 20.0), pins: vec!["1".into(), "2".into()], ..Default::default() });
        prj.pages.push(page);
    }
    let used = |prj: &Project| ["-A1", "-A2"].map(|card| openecraft_core::plc_hw::used(prj, card).0);
    assert_eq!(used(&prj), [0, 2]);
    assert_eq!(points(&prj, &nl(&prj)).iter().map(|p| p.card.as_str()).collect::<Vec<_>>(), ["-A2", "-A2"]);
    assert_eq!(openecraft_core::model::plc_hw::bindings::placed(&prj).iter().map(|at| at.0).collect::<Vec<_>>(), [2, 2]);
    assert_eq!((readdress(&mut prj, "-A1"), readdress(&mut prj, "-A2")), (0, 2));
    // With the flag of both types turned round the cards change places.
    prj.page_types[0].analysed = true;
    prj.page_types[1].analysed = false;
    assert_eq!(used(&prj), [2, 0]);
}
