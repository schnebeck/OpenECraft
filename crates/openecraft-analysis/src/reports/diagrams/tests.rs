use super::*;
use openecraft_core::symbols::Func;
use openecraft_core::geom::p;
use openecraft_core::sample::demo_project;

fn rows<'a>(t: &'a Table, first: &str) -> Vec<&'a Vec<String>> {
    t.rows.iter().filter(|r| r[0] == first).collect()
}

#[test]
fn terminal_connections_list_both_sides() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::TerminalConnections).unwrap();
    let x1 = rows(t, "-X1");
    // Terminal 1: -K1 inside the cabinet, the motor through cable -W1 outside.
    let one: Vec<(&str, &str, &str)> = x1.iter().filter(|r| r[1] == "1").map(|r| (r[2].as_str(), r[3].as_str(), r[5].as_str())).collect();
    assert!(one.contains(&("External", "-M1:U1", "-W1")) || one.contains(&("Internal", "-M1:U1", "-W1")), "{one:?}");
    assert!(one.iter().any(|r| r.1.starts_with("-K1")), "{one:?}");
    assert!(x1.iter().all(|r| r.len() == t.headers.len()));
    assert!(t.targets.iter().all(|t| t.is_some()), "every row jumps to its terminal");
}

#[test]
fn cable_connections_show_every_core() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::CableConnections).unwrap();
    let w1 = rows(t, "-W1");
    let cores: Vec<(&str, &str, &str)> = w1.iter().map(|r| (r[3].as_str(), r[4].as_str(), r[5].as_str())).collect();
    assert_eq!(cores, vec![("-X1:1", "BN", "-M1:U1"), ("-X1:2", "BK", "-M1:V1"), ("-X1:3", "GY", "-M1:W1"), ("-X1:PE", "GNYE", "-M1:PE")]);
    assert!(w1.iter().all(|r| r[2] == "15"), "cable length");
}

#[test]
fn device_connections_list_every_connection_point() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::DeviceConnections).unwrap();
    let k1 = rows(t, "-K1");
    for point in ["A1", "A2", "13", "14", "53", "54", "83", "84"] {
        assert!(k1.iter().any(|r| r[1] == point), "{point} missing: {k1:?}");
    }
    assert!(!t.rows.iter().any(|r| r[0] == "-X1"), "no terminals");
    // Every connection appears once at each of its device ends.
    let device_ends = an.connections.iter().flat_map(|c| [c.a, c.b]).filter(|p| {
        let s = &prj.pages[p.page].symbols[p.sym];
        !matches!(prj.symbol(&s.sym).map(|d| d.func), Some(Func::Terminal | Func::Plug(_)))
    });
    assert_eq!(t.rows.iter().filter(|r| !r[3].is_empty()).count(), device_ends.count());
    assert!(t.rows.iter().all(|r| r.len() == t.headers.len()));
}

#[test]
fn pin_connections_follow_the_plug_sides() {
    let mut prj = Project::default();
    for (key, x, y, tag, label) in [("pot_24", 100.0, 76.0, "", "+24V"), ("plug_pair", 100.0, 100.0, "-X10", "1"), ("coil", 100.0, 120.0, "-K1", "")] {
        let def = prj.symbol(key).unwrap();
        let id = prj.new_id();
        let pins = def.pins.iter().map(|x| x.label.to_string()).collect();
        prj.pages[0].symbols.push(SymbolInst { id, sym: key.into(), pos: p(x, y), tag: tag.into(), label: label.into(), pins, ..Default::default() });
    }
    for (y1, y2) in [(80.0, 96.0), (104.0, 116.0)] {
        let id = prj.new_id();
        prj.pages[0].wires.push(Wire { id, a: p(100.0, y1), b: p(100.0, y2), ..Default::default() });
    }
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::PinConnections).unwrap();
    let x10 = rows(t, "-X10");
    assert_eq!(x10.len(), 1, "{x10:?}");
    assert_eq!((x10[0][1].as_str(), x10[0][3].as_str()), ("1", "-K1:A1"));
    assert!(["Socket side", "Pin side"].contains(&x10[0][2].as_str()));
}

#[test]
fn terminal_lineup_and_strip_overview() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let lineup_table = an.report(&prj, ReportKind::TerminalLineup).unwrap();
    let lineup = rows(&lineup_table, "-X1");
    let labels: Vec<&str> = lineup.iter().filter(|r| r[2] == "Terminal").map(|r| r[3].as_str()).collect();
    assert_eq!(labels, vec!["1", "2", "3", "PE"]);
    // Positions follow one another along the rail.
    let width: f32 = lineup.iter().map(|r| r[6].parse::<f32>().unwrap()).sum();
    assert!(lineup.last().unwrap()[7].ends_with(&format!("{width:.1}")), "{lineup:?}");

    let overview_table = an.report(&prj, ReportKind::TerminalStripOverview).unwrap();
    let overview = rows(&overview_table, "-X1");
    assert_eq!(overview.len(), 1);
    assert_eq!((overview[0][3].as_str(), overview[0][5].as_str()), ("4", "4"));
    assert_eq!(overview[0][7], format!("{width:.1}"));
}

#[test]
fn panel_legend_numbers_the_devices() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::PanelLegend).unwrap();
    let cab = rows(t, "+CAB1");
    let items = &prj.layout.enclosures[0].items;
    let placed = items.iter().filter(|i| i.kind == ItemKind::Device).count();
    let profiles = items.iter().filter(|i| i.kind.is_profile()).count();
    assert!(placed > 0 && profiles > 0);
    assert_eq!(cab.len(), placed + profiles);
    let numbers: Vec<String> = cab.iter().map(|r| r[1].clone()).collect();
    assert_eq!(numbers, (1..=placed + profiles).map(|n| n.to_string()).collect::<Vec<_>>());
    let length = t.column("Length (mm)").unwrap();
    assert!(cab.iter().any(|r| r[2] == "-K1" && !r[4].is_empty() && r[length].is_empty()));
}

#[test]
fn panel_legend_lists_profiles_with_section_and_cut_length() {
    let prj = demo_project();
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::PanelLegend).unwrap();
    let cab = rows(t, "+CAB1");
    // After the devices: rails, then ducts, each with its part, cross-section and length.
    let (size, length) = (t.column("Size (mm)").unwrap(), t.column("Length (mm)").unwrap());
    let first = cab.iter().position(|r| r[2].is_empty()).expect("profiles");
    assert!(cab[first..].iter().all(|r| r[2].is_empty() && !r[length].is_empty()));
    let duct = prj.layout.enclosures[0].items.iter().find(|i| i.kind == ItemKind::Duct).unwrap();
    let row = cab.iter().find(|r| r[4] == duct.part && r[length] == openecraft_core::panel::mm_text(duct.length())).expect("duct row");
    assert_eq!(row[size], format!("{} × {}", openecraft_core::panel::mm_text(duct.w.min(duct.h)), openecraft_core::panel::mm_text(duct.d)));
    let kinds: Vec<ItemKind> = cab[first..].iter().map(|r| prj.layout.enclosures[0].items.iter().find(|i| i.kind.is_profile() && i.part == r[4]).unwrap().kind).collect();
    assert!(kinds.windows(2).all(|w| w[0].layer() <= w[1].layer()), "{kinds:?}");
}

/// The terminal diagram names, beside every device of the potential, the devices wired
/// directly to each side with cable and core, the conductor and the kind of the jumper.
#[test]
fn terminal_diagram_names_wired_ends_conductor_and_jumper_kind() {
    let mut prj = demo_project();
    for t in ["1", "3"] {
        openecraft_core::strips::set_jumper(&mut prj, "-X1", t, 1);
    }
    let an = crate::checked_analysis(&prj);
    let t = &an.report(&prj, ReportKind::TerminalDiagram).unwrap();
    assert_eq!(t.headers.len(), 13);
    assert!(t.rows.iter().all(|r| r.len() == t.headers.len()));
    let x1 = rows(t, "-X1");
    let row = |label: &str| x1.iter().find(|r| r[1] == label).unwrap_or_else(|| panic!("{label}: {x1:?}"));
    // Terminal 1: the motor through cable -W1 on one side, -K1 on the other.
    let one = row("1");
    let wired = format!("{} | {}", one[11], one[12]);
    assert!(wired.contains("-M1:U1 -W1"), "{one:?}");
    assert!(wired.contains("-K1"), "{one:?}");
    assert!(!one[11].contains(',') && !one[12].contains(','), "one wire each: {one:?}");
    assert_eq!(one[9], "plug_in", "a code, not translated");
    assert_eq!(row("2")[9], "", "no jumper");
    assert_eq!(row("PE")[10], "PE", "the conductor of the PE terminal");
}

/// Two wires at one side of a terminal are both named, in one cell.
#[test]
fn terminal_diagram_names_several_wires_of_a_side() {
    use openecraft_core::testkit::Kit;
    let mut k = Kit::new();
    k.sym("term", 100.0, 100.0, "-X2", "1");
    for (tag, x, y) in [("-E1", 60.0, 140.0), ("-E2", 140.0, 140.0), ("-E3", 100.0, 40.0)] {
        k.sym("lamp", x, y, tag, "");
    }
    let at = |prj: &Project, tag: &str, i: usize| {
        let s = prj.pages[0].symbols.iter().find(|s| s.tag == tag).unwrap();
        prj.symbol(&s.sym).unwrap().pin_world(i, s.pos, s.rot, s.mirror)
    };
    for (a, b) in [(at(&k.prj, "-X2", 1), at(&k.prj, "-E1", 0)), (at(&k.prj, "-X2", 1), at(&k.prj, "-E2", 0)), (at(&k.prj, "-X2", 0), at(&k.prj, "-E3", 1))] {
        let id = k.prj.new_id();
        k.prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
    }
    let an = crate::checked_analysis(&k.prj);
    let t = &an.report(&k.prj, ReportKind::TerminalDiagram).unwrap();
    let x2 = rows(t, "-X2");
    assert_eq!(x2.len(), 1, "{x2:?}");
    assert!(x2[0][12].contains("-E1") && x2[0][12].contains("-E2"), "{x2:?}");
    assert!(x2[0][11].starts_with("-E3"), "{x2:?}");
}

/// Busbars and the PE terminals on the mounting rail are named as such.
#[test]
fn terminal_diagram_names_busbars_and_the_mounting_rail() {
    use openecraft_core::testkit::Kit;
    let mut k = Kit::new();
    for (i, n) in ["N1", "N2"].iter().enumerate() {
        k.sym("term_n", 100.0 + 10.0 * i as f32, 100.0, "=B+L-XN", n);
    }
    for (i, n) in ["PE1", "PE2"].iter().enumerate() {
        k.sym("term_pe", 100.0 + 10.0 * i as f32, 150.0, "=B+L-XPE", n);
    }
    k.sym("term_pe", 200.0, 150.0, "=B+L-X1", "PE");
    for t in ["N1", "N2"] {
        openecraft_core::strips::set_jumper(&mut k.prj, "=B+L-XN", t, 1);
    }
    openecraft_core::strips::set_jumper_kind(&mut k.prj, "=B+L-XN", 1, JumperKind::Busbar).unwrap();
    for strip in ["=B+L-XPE", "=B+L-X1"] {
        k.prj.strips.entry(strip.into()).or_default().pe_rail = true;
    }
    let an = crate::checked_analysis(&k.prj);
    let t = &an.report(&k.prj, ReportKind::TerminalDiagram).unwrap();
    let cell = |strip: &str, terminal: &str, col: usize| t.rows.iter().find(|r| r[0] == strip && r[1] == terminal).map(|r| r[col].clone()).unwrap_or_else(|| panic!("{strip}:{terminal} {:?}", t.rows));
    assert_eq!(cell("=B+L-XN", "N1", 9), "busbar");
    assert_eq!(cell("=B+L-XPE", "PE1", 9), "rail");
    assert_eq!(cell("=B+L-X1", "PE", 9), "rail");
    // The rail connects the PE terminals of both strips of the board.
    let pe = |strip: &str, label: &str| {
        let s = k.prj.pages[0].symbols.iter().find(|s| s.tag == strip && s.label == label).unwrap();
        an.netlist.pin_net.get(&(s.id, 0)).copied()
    };
    assert!(pe("=B+L-XPE", "PE1").is_some());
    assert_eq!(pe("=B+L-XPE", "PE1"), pe("=B+L-X1", "PE"));
}

/// A terminal with two connection points on a side takes one wire at each: the diagram
/// names both on their side, the check wants no other terminal (M-22).
#[test]
fn a_terminal_with_four_connection_points_has_two_clamps_a_side() {
    use openecraft_core::testkit::Kit;
    let wired = |sym: &str, pins: [usize; 3], twin: bool| {
        let mut k = Kit::new();
        k.sym(sym, 100.0, 100.0, "-X2", "1");
        if twin {
            k.prj.layout.terminations.push(openecraft_core::model::panel::WireTermination { at: "-X2:1".into(), to: Default::default(), kind: openecraft_core::production::Termination::TwinFerrule });
        }
        for (tag, x, y) in [("-E1", 60.0, 40.0), ("-E2", 140.0, 40.0), ("-E3", 100.0, 160.0)] {
            k.sym("lamp", x, y, tag, "");
        }
        let at = |prj: &Project, tag: &str, i: usize| {
            let s = prj.pages[0].symbols.iter().find(|s| s.tag == tag).unwrap();
            prj.symbol(&s.sym).unwrap().pin_world(i, s.pos, s.rot, s.mirror)
        };
        for (pin, (tag, i)) in pins.into_iter().zip([("-E1", 1), ("-E2", 1), ("-E3", 0)]) {
            let (a, b) = (at(&k.prj, "-X2", pin), at(&k.prj, tag, i));
            let id = k.prj.new_id();
            k.prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
        }
        let an = crate::checked_analysis(&k.prj);
        let t = an.report(&k.prj, ReportKind::TerminalDiagram).unwrap();
        let clamps = an.issues.iter().filter(|i| i.message().contains("wires at one clamp")).count();
        // The free clamp beside a wired one is no open connection point.
        assert!(!an.issues.iter().any(|i| i.message().contains("Open connection point -X2")), "{:?}", an.issues.iter().map(|i| i.message()).collect::<Vec<_>>());
        // No wire between the two clamps of one side.
        assert!(an.connections.iter().all(|c| (c.a.page, c.a.sym) != (c.b.page, c.b.sym)), "{:?}", an.connections);
        assert_eq!(an.connections.len(), 3, "{:?}", an.connections.iter().map(|c| (openecraft_core::netlist::pin_designation(&k.prj, c.a), openecraft_core::netlist::pin_designation(&k.prj, c.b))).collect::<Vec<_>>());
        (rows(&t, "-X2").into_iter().next().unwrap().to_vec(), clamps)
    };
    let (row, clamps) = wired("term_4", [0, 1, 2], false);
    assert!(row[4].contains("-E1") && row[4].contains("-E2") && !row[4].contains("-E3"), "external: {row:?}");
    assert!(row[5].contains("-E3") && !row[5].contains("-E1"), "internal: {row:?}");
    assert!(row[11].contains("-E1") && row[11].contains("-E2"), "{row:?}");
    assert!(row[12].starts_with("-E3"), "{row:?}");
    assert_eq!(clamps, 0, "one wire at each clamp");
    assert_eq!(row[4].matches("-E1").count(), 1, "each target once: {row:?}");
    // The same wires at a terminal with one connection point a side: a hint.
    let (_, clamps) = wired("term", [0, 0, 1], false);
    assert_eq!(clamps, 1);
    // Unless the two wires share a twin ferrule, as the hint suggests.
    let (_, clamps) = wired("term", [0, 0, 1], true);
    assert_eq!(clamps, 0, "twin ferrule");
}

/// Strips without a location in their tags share a mounting rail only in the same cabinet.
#[test]
fn the_mounting_rail_joins_only_strips_of_one_cabinet() {
    use openecraft_core::panel::{Enclosure, ItemKind, PanelItem};
    use openecraft_core::testkit::Kit;
    let mut k = Kit::new();
    for (i, strip) in ["-X1", "-X2", "-X3"].iter().enumerate() {
        k.sym("term_pe", 100.0 + 40.0 * i as f32, 150.0, strip, "PE");
        k.prj.strips.entry(strip.to_string()).or_default().pe_rail = true;
    }
    for (id, name, strips) in [(901, "+A", vec!["-X1", "-X3"]), (902, "+B", vec!["-X2"])] {
        let mut e = Enclosure { id, name: name.into(), ..Default::default() };
        for (j, s) in strips.into_iter().enumerate() {
            e.items.push(PanelItem { id: id * 10 + j as u64, kind: ItemKind::Device, tag: s.into(), terminal: "PE".into(), ..Default::default() });
        }
        k.prj.layout.enclosures.push(e);
    }
    let an = crate::checked_analysis(&k.prj);
    let pe = |strip: &str| {
        let s = k.prj.pages[0].symbols.iter().find(|s| s.tag == strip).unwrap();
        an.netlist.pin_net.get(&(s.id, 0)).copied()
    };
    assert!(pe("-X1").is_some());
    assert_eq!(pe("-X1"), pe("-X3"), "one cabinet");
    assert_ne!(pe("-X1"), pe("-X2"), "another cabinet");
    // Strips in no cabinet and without a structure are boards of their own.
    k.prj.layout.enclosures.clear();
    let an = crate::checked_analysis(&k.prj);
    let pe = |strip: &str| {
        let s = k.prj.pages[0].symbols.iter().find(|s| s.tag == strip).unwrap();
        an.netlist.pin_net.get(&(s.id, 0)).copied()
    };
    assert_ne!(pe("-X1"), pe("-X3"), "no board");
}

/// The square terminals of the Swiss set carry their conductor, lie on the mounting rail
/// and connect what is wired to both sides, as the IEC terminals do.
#[test]
fn terminal_diagram_treats_swiss_terminals_like_iec_ones() {
    use openecraft_core::testkit::Kit;
    let mut k = Kit::new();
    k.sym("ch_term_n", 100.0, 100.0, "=B+L-XN", "N1");
    k.sym("ch_term_pe", 100.0, 150.0, "=B+L-XPE", "PE1");
    k.sym("term_pe", 200.0, 150.0, "=B+L-X1", "PE");
    for strip in ["=B+L-XPE", "=B+L-X1"] {
        k.prj.strips.entry(strip.into()).or_default().pe_rail = true;
    }
    k.sym("ch_term", 300.0, 100.0, "-X2", "1");
    for (tag, x, y) in [("-E1", 300.0, 140.0), ("-E2", 300.0, 40.0)] {
        k.sym("lamp", x, y, tag, "");
    }
    let at = |prj: &Project, tag: &str, i: usize| {
        let s = prj.pages[0].symbols.iter().find(|s| s.tag == tag).unwrap();
        prj.symbol(&s.sym).unwrap().pin_world(i, s.pos, s.rot, s.mirror)
    };
    for (a, b) in [(at(&k.prj, "-X2", 1), at(&k.prj, "-E1", 0)), (at(&k.prj, "-X2", 0), at(&k.prj, "-E2", 1))] {
        let id = k.prj.new_id();
        k.prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
    }
    let an = crate::checked_analysis(&k.prj);
    let t = &an.report(&k.prj, ReportKind::TerminalDiagram).unwrap();
    let cell = |strip: &str, terminal: &str, col: usize| t.rows.iter().find(|r| r[0] == strip && r[1] == terminal).map(|r| r[col].clone()).unwrap_or_else(|| panic!("{strip}:{terminal} {:?}", t.rows));
    assert_eq!(cell("=B+L-XN", "N1", 10), "N");
    assert_eq!(cell("=B+L-XPE", "PE1", 10), "PE");
    assert_eq!(cell("=B+L-XPE", "PE1", 9), "rail");
    let pe = |strip: &str, label: &str| {
        let s = k.prj.pages[0].symbols.iter().find(|s| s.tag == strip && s.label == label).unwrap();
        an.netlist.pin_net.get(&(s.id, 0)).copied()
    };
    assert!(pe("=B+L-XPE", "PE1").is_some());
    assert_eq!(pe("=B+L-XPE", "PE1"), pe("=B+L-X1", "PE"));
    assert!(cell("-X2", "1", 12).starts_with("-E1") && cell("-X2", "1", 11).starts_with("-E2"), "{:?}", rows(t, "-X2"));
}
