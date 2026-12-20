#![allow(unused_imports)]
use openecraft_core::strips::*;
// uses of the module
use openecraft_i18n::{tr, tr_fmt};
use openecraft_core::model::*;
use openecraft_core::netlist::{pin_designation, Netlist};
use openecraft_core::parts::FnKind;
use openecraft_core::symbols::Func;

#[test]
fn terminal_layout_uses_each_functions_explicitly_selected_part() {
    let mut prj=openecraft_core::sample::demo_project();
    let terms=terminals(&prj,"-X1");let term=&terms[0];
    let mut part=terminal_part(&prj,"-X1",false).unwrap().clone();
    part.number="CUSTOM.TERMINAL".into();part.width=12.;prj.parts.push(part);
    prj.devices.get_mut("-X1").unwrap().parts.push(openecraft_core::parts::PartRef {number:"CUSTOM.TERMINAL".into(),count:1, total:false, ..Default::default() });
    prj.pages[term.page].symbols[term.sym].values.insert("function.part_number".into(),"CUSTOM.TERMINAL".into());
    let layout=strip_layout(&prj,"-X1");
    let chosen=layout.iter().find(|e|e.kind==ElementKind::Terminal(term.label.clone())).unwrap();
    assert_eq!((&*chosen.part,chosen.width),("CUSTOM.TERMINAL",12.));
    assert!(layout.iter().any(|e|matches!(e.kind,ElementKind::Terminal(_)) && e.part!="CUSTOM.TERMINAL"));
}
use openecraft_core::sample::demo_project;

/// Terminal `index` of -X1 one place up or down, as the buttons of the strip window move it.
fn move_by_buttons(prj: &mut Project, index: usize, up: bool) {
    if let Some((terminal, before)) = step(prj, "-X1", index, up) {
        move_before(prj, "-X1", &terminal, before.as_deref()).unwrap();
    }
}

fn labels(prj: &Project) -> Vec<String> {
    terminals(prj, "-X1").into_iter().map(|t| t.label).collect()
}

#[test]
fn order_moves_and_renumbering() {
    let mut prj = demo_project();
    assert_eq!(strip_tags(&prj), vec!["-X1".to_string()]);
    assert_eq!(labels(&prj), ["1", "2", "3", "PE"]);
    move_by_buttons(&mut prj, 2, true);
    assert_eq!(labels(&prj), ["1", "3", "2", "PE"]);
    move_by_buttons(&mut prj, 0, true); // already first
    assert_eq!(labels(&prj), ["1", "3", "2", "PE"]);
    // Renumbering follows the strip order, PE keeps its designation; jumpers stay on their terminals.
    set_jumper(&mut prj, "-X1", "3", 1);
    assert_eq!(renumber(&mut prj, "-X1"), 2);
    assert_eq!(labels(&prj), ["1", "2", "3", "PE"]);
    assert_eq!(numbers(&prj), [("2".to_string(), 1)]);
}

#[test]
fn jumpers_join_potentials() {
    let mut prj = demo_project();
    let pot = |prj: &Project, label: &str| {
        let nl = Netlist::build(prj, true);
        let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.tag == "-X1" && s.label == label).unwrap();
        nl.nets[nl.pin_net[&(s.id, 0)]].name.clone()
    };
    assert_ne!(pot(&prj, "1"), pot(&prj, "2"));
    jumper(&mut prj, 1, &["1", "2"]);
    assert_eq!(pot(&prj, "1"), pot(&prj, "2"));
    assert_eq!(jumper_groups(&prj), vec![("-X1".to_string(), vec!["1".to_string(), "2".to_string()])]);
    // The physical connections (wire numbers) stay apart.
    let open = Netlist::build(&prj, false);
    let id = |l: &str| prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.tag == "-X1" && s.label == l).unwrap().id;
    assert_ne!(open.pin_net[&(id("1"), 0)], open.pin_net[&(id("2"), 0)]);
}

#[test]
fn every_terminal_gets_its_part() {
    let prj = demo_project();
    assert_eq!(terminal_part(&prj, "-X1", false).unwrap().number, "GEN.TB-2.5");
    assert_eq!(terminal_part(&prj, "-X1", true).unwrap().number, "GEN.TB-PE-2.5");
    // Without a PE part, PE terminals fall back to the strip's terminal part.
    let mut only_grey = prj.clone();
    only_grey.devices.get_mut("-X1").unwrap().parts.retain(|r| r.number == "GEN.TB-2.5");
    assert_eq!(terminal_part(&only_grey, "-X1", true).unwrap().number, "GEN.TB-2.5");
    // Unknown strips have none.
    assert!(terminal_part(&prj, "-X9", false).is_none());
}

#[test]
fn strip_layout_lists_terminals_and_spares() {
    let mut prj = demo_project();
    prj.strips.entry("-X1".into()).or_default().spares = 1;
    prj.strips.entry("-X1".into()).or_default().manual_accessories = true;
    let layout = strip_layout(&prj, "-X1");
    let kinds: Vec<(ElementKind, &str)> = layout.iter().map(|e| (e.kind.clone(), e.part.as_str())).collect();
    assert_eq!(
        kinds,
        [
            (ElementKind::Terminal("1".into()), "GEN.TB-2.5"),
            (ElementKind::Terminal("2".into()), "GEN.TB-2.5"),
            (ElementKind::Terminal("3".into()), "GEN.TB-2.5"),
            (ElementKind::Terminal("PE".into()), "GEN.TB-PE-2.5"),
            (ElementKind::Spare("4".into()), "GEN.TB-2.5"),
        ]
    );
    assert!(layout.iter().all(|e| e.width == 5.2));
    // A strip without parts still has its terminals, in the default width.
    prj.devices.remove("-X1");
    let bare = strip_layout(&prj, "-X1");
    assert_eq!(bare.len(), 5);
    assert!(bare.iter().all(|e| e.part.is_empty() && e.width == TERMINAL_WIDTH));
}

#[test]
fn strips_are_as_long_as_their_layout() {
    let mut prj = demo_project();
    let terminal = |prj: &Project| openecraft_core::panel::device_size(prj, "-X1").unwrap().w;
    // 4 terminals, end plates after the grey ones and after PE, 2 end brackets.
    assert!((terminal(&prj) - (4.0 * 5.2 + 2.0 * 2.2 + 2.0 * 9.5)).abs() < 0.01);
    // A wider PE terminal and a spare (with its own end plate) make the strip longer.
    prj.parts.iter_mut().find(|p| p.number == "GEN.TB-PE-2.5").unwrap().width = 10.4;
    prj.strips.entry("-X1".into()).or_default().spares = 1;
    assert!((terminal(&prj) - (4.0 * 5.2 + 10.4 + 3.0 * 2.2 + 2.0 * 9.5)).abs() < 0.01);
}

fn kinds(prj: &Project) -> Vec<ElementKind> {
    strip_layout(prj, "-X1").into_iter().map(|e| e.kind).collect()
}

#[test]
fn accessories_follow_the_terminal_parts() {
    let mut prj = demo_project();
    use openecraft_core::strips::ElementKind::*;
    assert_eq!(
        kinds(&prj),
        [EndBracket, Terminal("1".into()), Terminal("2".into()), Terminal("3".into()), EndPlate, Terminal("PE".into()), EndPlate, EndBracket]
    );
    // Same part throughout: one end plate at the end.
    prj.devices.get_mut("-X1").unwrap().parts.retain(|r| r.number == "GEN.TB-2.5");
    assert_eq!(kinds(&prj).iter().filter(|k| **k == EndPlate).count(), 1);
    assert_eq!(kinds(&prj).last(), Some(&EndBracket));
    // Parts without accessory data: none.
    prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap().tech_data.clear();
    assert!(kinds(&prj).iter().all(|k| matches!(k, Terminal(_))));
    // Unknown accessory parts still get placed in their default width.
    prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap().tech_data = "End bracket: OWN.BRACKET".into();
    let layout = strip_layout(&prj, "-X1");
    assert_eq!((layout[0].part.as_str(), layout[0].width), ("OWN.BRACKET", END_BRACKET_WIDTH));
}

fn jumper(prj: &mut Project, number: u32, labels: &[&str]) {
    for l in labels {
        set_jumper(prj, "-X1", l, number);
    }
}

/// The jumper numbers of the terminals of -X1 by key.
fn numbers(prj: &Project) -> Vec<(String, u32)> {
    jumper_numbers(prj, "-X1").into_iter().collect()
}

#[test]
fn texts_for_lists() {
    assert_eq!(ElementKind::EndBracket.title(), "End bracket");
    assert_eq!(ElementKind::Spare("7".into()).title(), "7");
    let mut prj = demo_project();
    jumper(&mut prj, 1, &["1", "2"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.length_text().as_str(), j.broken_text().as_str(), j.span_text().as_str()), ("2 poles", "", "terminals 1 – 2"));
    assert_eq!(j.problem_text("-X1"), None);
    let cut = Jumper { poles: 10, ..j.clone() };
    assert_eq!(cut.length_text(), "cut from 10 to 2 poles");
}

/// Levels by designation of -X1 as older files had them (`StripData::levels`), turned into
/// blocks as opening the file does.
fn legacy_levels(prj: &mut Project, levels: &[(&str, u8)]) {
    let data = prj.strips.entry("-X1".into()).or_default();
    for (label, level) in levels {
        data.levels.insert(label.to_string(), *level);
    }
    prj.normalize();
}

/// The demo strip with terminal 2 on level 2 of terminal 1's block, 3 on level 1 of the
/// next block, and the terminal part declared as a double-level terminal.
fn two_levels(levels: u8) -> Project {
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
    p.tech_data.push_str(&format!("\nLevels: {levels}"));
    prj
}

#[test]
fn jumper_kinds() {
    let mut prj = two_levels(2);
    jumper(&mut prj, 1, &["1", "3"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.kind, j.level), (JumperKind::PlugIn, 1));
    assert_eq!(j.span, ["1", "3"], "the plug-in jumper bridges level 1 of both blocks");
    assert_eq!(j.problem, None);

    // Across levels only a wire jumper fits.
    jumper(&mut prj, 1, &["2"]);
    assert_eq!(strip_jumpers(&prj, "-X1")[0].problem, Some(JumperProblem::DifferentLevels));
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Wire).unwrap();
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.as_ref(), j.part.as_str(), j.length_text()), (None, "", "2 wires".to_string()));
    assert!(j.broken.is_empty());

    // Saddle jumpers take the parts of the tech data `Saddle jumper`.
    let mut prj = demo_project();
    jumper(&mut prj, 2, &["1", "2"]);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Saddle).unwrap();
    assert_eq!(strip_jumpers(&prj, "-X1")[0].problem, Some(JumperProblem::NoPart));
    let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
    p.tech_data.push_str("\nSaddle jumper: GEN.JMP-2.5-2");
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.as_ref(), j.part.as_str()), (None, "GEN.JMP-2.5-2"));
    assert_eq!(jumper_kind_title(JumperKind::Saddle), "Saddle jumper");
}

#[test]
fn only_a_jumper_that_fits_is_ordered() {
    let ordered = |prj: &Project| device_parts(prj, "-X1", true, &|_| false).iter().any(|(part, _)| part.starts_with("GEN.JMP"));
    // Terminals 1 and 3 on level 1 of two blocks: the jumper fits and is in the bill of materials.
    let mut prj = two_levels(2);
    jumper(&mut prj, 1, &["1", "3"]);
    assert!(ordered(&prj));
    // Terminal 2 on level 2: no plug-in jumper reaches it, none is ordered.
    let mut prj = two_levels(2);
    jumper(&mut prj, 1, &["1", "2"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.as_ref(), j.part.as_str()), (Some(&JumperProblem::OneBlock), ""));
    assert!(!ordered(&prj));
}

/// -X1:1 three times: levels 1, 2 and 3 of one block, the levels set on the symbols.
fn stacked() -> Project {
    let mut prj = demo_project();
    let first = terminals(&prj, "-X1")[0].clone();
    for (dx, level) in [(200.0, 2), (240.0, 3)] {
        let id = prj.new_id();
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = id;
        sym.pos.x += dx;
        sym.level = Some(level);
        prj.pages[first.page].symbols.push(sym);
    }
    prj
}

#[test]
fn jumpers_know_the_level_of_their_terminals() {
    let mut prj = stacked();
    // A jumper between the second and third level bridges exactly those two.
    jumper(&mut prj, 7, &["1@2", "1@3"]);
    let list = terminals(&prj, "-X1");
    let nl = Netlist::build(&prj, true);
    let net = |i: usize| nl.pin_net[&(list[i].id, 0)];
    assert_eq!(net(1), net(2));
    assert!(net(0) != net(1));
    let open = Netlist::build(&prj, false);
    assert!(open.pin_net[&(list[1].id, 0)] != open.pin_net[&(list[2].id, 0)]);
    let rows = rows(&prj, "-X1", &nl, &open);
    assert_eq!(rows.iter().map(|r| r.jumper).collect::<Vec<_>>(), [0, 1, 1, 0, 0, 0]);
    // Levels 2 and 3 are different levels: of one block they take a level bridge.
    let jumper = strip_jumpers(&prj, "-X1").into_iter().find(|j| j.number == 1).unwrap();
    assert_eq!(jumper.problem, Some(JumperProblem::OneBlock));
}

#[test]
fn the_level_of_a_symbol_is_saved_and_older_projects_are_unchanged() {
    let prj = stacked();
    let stored = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(terminals(&stored, "-X1").iter().map(|t| t.level).collect::<Vec<_>>(), [1, 2, 3, 1, 1, 1]);
    let plain = demo_project();
    assert!(!plain.to_json().contains("\"level\""), "nothing stored without levels");
}

/// Gives the symbol of terminal `label` of -X1 the level `level` and adds copies of it
/// on the levels `more`.
fn on_levels(prj: &mut Project, label: &str, level: Option<u8>, more: &[u8]) {
    let t = terminals(prj, "-X1").into_iter().find(|t| t.label == label).unwrap();
    prj.pages[t.page].symbols[t.sym].level = level;
    for (k, &l) in more.iter().enumerate() {
        let id = prj.new_id();
        let mut sym = prj.pages[t.page].symbols[t.sym].clone();
        sym.id = id;
        sym.pos.x += 200.0 + 40.0 * k as f32;
        sym.level = Some(l).filter(|l| *l > 1);
        prj.pages[t.page].symbols.push(sym);
    }
}

fn blocks(prj: &Project) -> Vec<Vec<String>> {
    strip_layout(prj, "-X1")
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Terminal(_)))
        .map(|e| e.designations().into_iter().map(String::from).collect())
        .collect()
}

#[test]
fn renumbering_keeps_each_designation_on_its_block() {
    let mut prj = demo_project();
    // Designations 4, 6 (levels 2 and 3 only) and 9: renumbered 1, 2, 3.
    for (old, new) in [("1", "4"), ("2", "6"), ("3", "9")] {
        let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == old).unwrap();
        prj.pages[t.page].symbols[t.sym].label = new.into();
    }
    on_levels(&mut prj, "6", Some(2), &[3]);
    jumper(&mut prj, 3, &["6@2", "6@3"]);
    renumber(&mut prj, "-X1");
    let keys: Vec<String> = terminals(&prj, "-X1").into_iter().map(|t| t.key).collect();
    assert_eq!(keys, ["1", "2@2", "2@3", "3", "PE"]);
    assert_eq!(blocks(&prj), [vec!["1"], vec!["2@2", "2@3"], vec!["3"], vec!["PE"]]);
    assert_eq!(numbers(&prj), [("2@2".to_string(), 1), ("2@3".to_string(), 1)]);
}

#[test]
fn jumpers_on_one_level_across_blocks() {
    // A plug-in jumper on level 2 of the blocks 1 and 2 bridges those two terminals only.
    let mut prj = stacked();
    on_levels(&mut prj, "2", None, &[2]);
    jumper(&mut prj, 8, &["1@2", "2@2"]);
    let j = strip_jumpers(&prj, "-X1").into_iter().find(|j| j.number == 1).unwrap();
    assert_eq!((j.level, j.span.clone(), j.broken.clone()), (2, vec!["1@2".to_string(), "2@2".to_string()], Vec::<String>::new()));
    assert_ne!(j.problem, Some(JumperProblem::DifferentLevels));
    let nl = Netlist::build(&prj, true);
    let id = |key: &str| terminals(&prj, "-X1").into_iter().find(|t| t.key == key).unwrap().id;
    assert_eq!(nl.pin_net[&(id("1@2"), 0)], nl.pin_net[&(id("2@2"), 0)]);
    assert_ne!(nl.pin_net[&(id("1"), 0)], nl.pin_net[&(id("2"), 0)]);
    // The check knows the terminals by their level: no jumper on a missing terminal.
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let messages: Vec<String> = an.issues.iter().map(|i| i.message()).collect();
    assert!(!messages.iter().any(|m| m.contains("which is not placed")), "{messages:?}");
}

#[test]
fn older_projects_load_and_lay_out_as_before() {
    // A project file without any level lays its strip out as before levels on symbols
    // existed: the blocks, their parts and widths, the placed strip and the points of
    // its terminals are those the same project had then (taken from that version).
    let json = demo_project().to_json();
    assert!(!json.contains("\"level\""));
    let loaded = Project::from_json(&json).unwrap();
    let layout: Vec<(String, String, String, usize)> =
        strip_layout(&loaded, "-X1").into_iter().map(|e| (e.kind.title(), e.part, format!("{:.2}", e.width), e.levels.len())).collect();
    let expected = [
        ("End bracket", "GEN.EB-35", "9.50"),
        ("1", "GEN.TB-2.5", "5.20"),
        ("2", "GEN.TB-2.5", "5.20"),
        ("3", "GEN.TB-2.5", "5.20"),
        ("End plate", "GEN.TB-END", "2.20"),
        ("PE", "GEN.TB-PE-2.5", "5.20"),
        ("End plate", "GEN.TB-END", "2.20"),
        ("End bracket", "GEN.EB-35", "9.50"),
    ];
    assert_eq!(layout, expected.map(|(k, p, w)| (k.to_string(), p.to_string(), w.to_string(), 0)));
    assert_eq!(terminals(&loaded, "-X1").iter().map(|t| t.key.clone()).collect::<Vec<_>>(), ["1", "2", "3", "PE"]);
    let (_, it) = loaded.layout.find_device("-X1").unwrap();
    assert_eq!(format!("{:.2} {:.2} {:.2} {:.2}", it.x, it.y, it.w, it.h), "70.00 590.70 44.20 48.60");
    let points: Vec<String> =
        openecraft_core::panel::device_points(&loaded, it).iter().map(|p| format!("{}:{} {:.2} {:.2} {:.2}", p.terminal, p.pin, p.pos[0], p.pos[1], p.pos[2])).collect();
    assert_eq!(
        points,
        [
            "1:1 82.10 590.70 19.22",
            "1:2 82.10 639.30 19.22",
            "2:1 87.30 590.70 19.22",
            "2:2 87.30 639.30 19.22",
            "3:1 92.50 590.70 19.22",
            "3:2 92.50 639.30 19.22",
            "PE:1 99.90 590.70 19.22",
            "PE:2 99.90 639.30 19.22",
        ]
    );
}

#[test]
fn placed_strips_take_the_length_of_their_blocks() {
    // Terminal 1 drawn three times on level 1: six blocks, and the placed strip as long.
    let mut prj = demo_project();
    on_levels(&mut prj, "1", None, &[1, 1]);
    let six = strip_length(&prj, "-X1");
    let (ei, id) = prj.layout.find_device("-X1").map(|(e, it)| (e, it.id)).unwrap();
    let item = |prj: &Project| prj.layout.enclosures[ei].item(id).unwrap().clone();
    let (x0, w0) = (item(&prj).x, item(&prj).w);
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = six;
    // Levels 2 and 3 for the copies: four blocks, two terminal widths shorter.
    let ones: Vec<Terminal> = terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").collect();
    prj.pages[ones[1].page].symbols[ones[1].sym].level = Some(2);
    prj.pages[ones[2].page].symbols[ones[2].sym].level = Some(3);
    let four = strip_length(&prj, "-X1");
    assert!((six - four - 2.0 * 5.2).abs() < 0.01, "{six} {four}");
    assert_eq!(openecraft_core::panel::refit_strip(&mut prj, "-X1", six), 1);
    let it = item(&prj);
    assert!((it.w - four).abs() < 0.01 && (it.x - x0).abs() < 0.01, "{} {}", it.w, it.x);
    // Every block keeps its width: the points of terminals 1 and 2 are a terminal apart.
    let points = openecraft_core::panel::device_points(&prj, &it);
    let x = |t: &str| points.iter().find(|p| p.terminal == t && p.pin == "1").map(|p| p.pos[0]).unwrap();
    assert!((x("2") - x("1") - 5.2).abs() < 0.01, "{} {}", x("1"), x("2"));
    // A strip made longer by hand keeps its length.
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = w0 + 50.0;
    assert_eq!(openecraft_core::panel::refit_strip(&mut prj, "-X1", four + 5.2), 0);
    assert!((item(&prj).w - (w0 + 50.0)).abs() < 0.01);
}

#[test]
fn the_strip_window_edits_terminals_by_their_key() {
    // -X1:1 on levels 1, 2 and 3 by its symbols, edited row by row.
    let mut prj = stacked();
    let row = |prj: &Project, key: &str| terminals(prj, "-X1").into_iter().find(|t| t.key == key).unwrap();
    let second = row(&prj, "1@2");
    set_jumper(&mut prj, "-X1", &second.key, 4);
    let nl = Netlist::build(&prj, true);
    assert_eq!(rows(&prj, "-X1", &nl, &nl).iter().map(|r| r.jumper).collect::<Vec<_>>(), [0, 1, 0, 0, 0, 0]);
    // The level goes to the symbol, and its jumper with it.
    set_level(&mut prj, "-X1", &second, 4).unwrap();
    let data = &prj.strips["-X1"];
    assert!(data.levels.is_empty(), "{:?}", data.levels);
    assert_eq!(numbers(&prj), [("1@4".to_string(), 1)]);
    assert_eq!(terminals(&prj, "-X1").iter().map(|t| t.key.as_str()).collect::<Vec<_>>(), ["1", "1@3", "1@4", "2", "3", "PE"]);
    // Renamed, the terminal takes its jumper along and stays on its block, where another
    // designation names it alone.
    let fourth = row(&prj, "1@4");
    set_key(&mut prj, "-X1", fourth.id, "7@4").unwrap();
    assert_eq!(numbers(&prj), [("7".to_string(), 1)]);
    assert_eq!(blocks(&prj)[0], ["1", "1@3", "7"]);
    set_jumper(&mut prj, "-X1", "7", 0);
    assert!(prj.strips["-X1"].links.is_empty());

    // A single terminal on level 2 goes on the block of the terminal before it, by its symbol.
    let mut prj = demo_project();
    let two = row(&prj, "2");
    set_level(&mut prj, "-X1", &two, 2).unwrap();
    let s = &prj.pages[two.page].symbols[two.sym];
    assert_eq!((s.level, s.block, row(&prj, "2").key.as_str()), (Some(2), terminals(&prj, "-X1")[0].id, "2"));
    // The window's rename keeps it there.
    relabel(&mut prj, "-X1", two.page, two.sym, "5").unwrap();
    assert_eq!(blocks(&prj), [vec!["1", "5"], vec!["3"], vec!["PE"]]);
}

#[test]
fn edits_of_the_strip_window_refit_the_placed_strip() {
    let mut prj = demo_project();
    let (ei, id) = prj.layout.find_device("-X1").map(|(e, it)| (e, it.id)).unwrap();
    let length = strip_length(&prj, "-X1");
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = length;
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.key == "2").unwrap();
    // Terminal 2 on level 2 of the block of 1: one block less, the strip one terminal shorter.
    openecraft_core::panel::refitting(&mut prj, "-X1", |prj| set_level(prj, "-X1", &two, 2)).unwrap();
    let w = prj.layout.enclosures[ei].item(id).unwrap().w;
    assert!((length - w - TERMINAL_WIDTH).abs() < 0.01, "{w} {length}");
}

#[test]
fn a_block_moves_up_and_down_as_a_whole() {
    let mut prj = stacked();
    let keys = |prj: &Project| terminals(prj, "-X1").into_iter().map(|t| t.key).collect::<Vec<_>>();
    // Terminal 2, after the three levels of 1, one place up: before the whole block.
    move_by_buttons(&mut prj, 3, true);
    assert_eq!(keys(&prj), ["2", "1", "1@2", "1@3", "3", "PE"]);
    // Any level of block 1 moves it down past 3.
    move_by_buttons(&mut prj, 2, false);
    assert_eq!(keys(&prj), ["2", "3", "1", "1@2", "1@3", "PE"]);
}

#[test]
fn a_level_taken_by_another_symbol_is_refused() {
    let mut prj = stacked();
    jumper(&mut prj, 5, &["1"]);
    jumper(&mut prj, 4, &["1@2"]);
    let before = prj.clone();
    let second = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@2").unwrap();
    // Level 1 is terminal 1 already: refused, nothing changes, no jumper is lost.
    let err = set_symbol_level(&mut prj, "-X1", second.page, second.sym, 1).unwrap_err();
    assert!(err.contains("terminal 1 exists already"), "{err}");
    assert_eq!(prj, before);
    assert_eq!(blocks(&prj), [vec!["1", "1@2", "1@3"], vec!["2"], vec!["3"], vec!["PE"]]);
    // A free level is fine, and the jumper goes along.
    set_symbol_level(&mut prj, "-X1", second.page, second.sym, 4).unwrap();
    assert_eq!(numbers(&prj), [("1".to_string(), 1), ("1@4".to_string(), 2)]);
}

#[test]
fn a_designation_with_an_at_sign_is_no_level() {
    // Terminal 3 is called L@2: a designation, not level 2 of L.
    let mut prj = demo_project();
    let three = terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    prj.pages[three.page].symbols[three.sym].label = "L@2".into();
    jumper(&mut prj, 6, &["1", "L@2"]);
    let j = strip_jumpers(&prj, "-X1").into_iter().find(|j| j.number == 1).unwrap();
    assert_eq!(j.level, 1);
    assert_ne!(j.problem, Some(JumperProblem::DifferentLevels));
    // Renumbering leaves it as it is.
    renumber(&mut prj, "-X1");
    assert_eq!(numbers(&prj), [("1".to_string(), 1), ("L@2".to_string(), 1)]);
}

/// The demo with a second symbol of terminal 2 of -X1; returns its place.
fn second_two(prj: &mut Project) -> (usize, usize) {
    let t = terminals(prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let mut b = prj.pages[t.page].symbols[t.sym].clone();
    b.id = prj.new_id();
    b.pos.x += 200.0;
    prj.pages[t.page].symbols.push(b);
    (t.page, prj.pages[t.page].symbols.len() - 1)
}

#[test]
fn the_strip_window_and_the_properties_set_a_level_alike() {
    // Terminal 2 on level 2 of the block of 1: both front ends call `set_level`, which
    // keeps it on its block; one of a designation drawn twice gets it on its symbol alone.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    set_level(&mut prj, "-X1", &two, 2).unwrap();
    set_level(&mut prj, "-X1", &two, 3).unwrap();
    let s = &prj.pages[two.page].symbols[two.sym];
    assert_eq!((s.level, s.block), (Some(3), terminals(&prj, "-X1")[0].id));
    // A designation drawn twice without levels: the level goes on that symbol alone.
    let mut prj = demo_project();
    let (page, b) = second_two(&mut prj);
    let copy = terminals(&prj, "-X1").into_iter().find(|t| (t.page, t.sym) == (page, b)).unwrap();
    set_level(&mut prj, "-X1", &copy, 2).unwrap();
    assert_eq!(prj.pages[page].symbols[b].level, Some(2));
    assert_eq!(terminals(&prj, "-X1").iter().filter(|t| t.label == "2").map(|t| t.level).collect::<Vec<_>>(), [1, 2]);
    // With a level on one of its symbols, the next one goes on the symbol too.
    let mut prj = demo_project();
    let (page, b) = second_two(&mut prj);
    let first = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2" && (t.page, t.sym) != (page, b)).unwrap();
    set_symbol_level(&mut prj, "-X1", first.page, first.sym, 3).unwrap();
    let copy = terminals(&prj, "-X1").into_iter().find(|t| (t.page, t.sym) == (page, b)).unwrap();
    set_level(&mut prj, "-X1", &copy, 2).unwrap();
    assert_eq!(prj.pages[page].symbols[b].level, Some(2));
}

#[test]
fn the_levels_of_a_block_are_set_one_by_one() {
    // #1047: a block of three levels, every terminal placed as 1 and then given its level.
    let mut prj = stacked();
    let ones: Vec<u64> = terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").map(|t| t.id).collect();
    for s in prj.pages.iter_mut().flat_map(|p| &mut p.symbols).filter(|s| ones.contains(&s.id)) {
        s.level = None;
    }
    set_jumper(&mut prj, "-X1", "1", 5);
    let set = |prj: &mut Project, id: u64, level: u8| {
        let t = terminals(prj, "-X1").into_iter().find(|t| t.id == id).unwrap();
        set_level(prj, "-X1", &t, level)
    };
    let key = |prj: &Project, id: u64| terminals(prj, "-X1").into_iter().find(|t| t.id == id).unwrap().key;
    set(&mut prj, ones[2], 3).unwrap();
    assert_eq!(ones.iter().map(|id| key(&prj, *id)).collect::<Vec<_>>(), ["1", "1", "1@3"]);
    set(&mut prj, ones[1], 2).unwrap();
    assert_eq!(ones.iter().map(|id| key(&prj, *id)).collect::<Vec<_>>(), ["1", "1@2", "1@3"]);
    assert_eq!(blocks(&prj), [vec!["1", "1@2", "1@3"], vec!["2"], vec!["3"], vec!["PE"]]);
    let problems = level_problems(&prj, "-X1");
    assert!(!problems.iter().any(|p| p.contains("two terminals") || p.contains("both from")), "{problems:?}");
    // The jumper stays with its terminal, which keeps the key.
    assert_eq!(numbers(&prj), [("1".to_string(), 1)]);
    // A level another terminal of the block has is refused.
    let before = prj.clone();
    assert!(set(&mut prj, ones[0], 2).is_err());
    assert_eq!(prj, before);
}

#[test]
fn a_further_placement_of_a_terminal_follows_its_level() {
    // A further placement of terminal 2 is the same terminal: the level goes on its
    // function, as that of a terminal drawn once.
    let mut prj = demo_project();
    let (page, b) = second_two(&mut prj);
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    prj.pages[page].symbols[b].function = two.id;
    set_level(&mut prj, "-X1", &two, 2).unwrap();
    assert_eq!((prj.pages[two.page].symbols[two.sym].level, prj.pages[page].symbols[b].level), (Some(2), None));
}

#[test]
fn a_key_change_is_one_step() {
    // Terminal 2 with jumper 5 becomes 3@2 while 3 exists: the jumper goes with it to 3@2.
    let mut prj = demo_project();
    set_jumper(&mut prj, "-X1", "2", 5);
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    assert!(set_key(&mut prj, "-X1", two.id, "3@2").unwrap());
    assert_eq!(numbers(&prj), [("3@2".to_string(), 1)]);
    // A key another symbol has is refused before anything changes.
    let mut prj = demo_project();
    let (page, b) = second_two(&mut prj);
    prj.pages[page].symbols[b].label = "3".into();
    prj.pages[page].symbols[b].level = Some(2);
    set_jumper(&mut prj, "-X1", "2", 5);
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.key == "2").unwrap();
    let before = prj.clone();
    assert!(set_key(&mut prj, "-X1", two.id, "3@2").is_err());
    assert_eq!(prj, before);
}

#[test]
fn one_level_of_a_block_taken_twice_is_reported() {
    // Terminal 2 on level 2 of its own block by its symbol, 3 on level 2 by the strip of
    // an older file, which puts it on the block before it: block 2 has two terminals on level 2.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    prj.pages[two.page].symbols[two.sym].level = Some(2);
    legacy_levels(&mut prj, &[("3", 2)]);
    let problems = level_problems(&prj, "-X1");
    assert!(problems.iter().any(|p| p == "-X1: block 2 has two terminals on level 2"), "{problems:?}");
}

#[test]
fn levels_out_of_range_are_reported_and_not_split() {
    // A level of 12 in a project file is reported.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    prj.pages[two.page].symbols[two.sym].level = Some(12);
    assert!(level_problems(&prj, "-X1").iter().any(|p| p == "-X1: terminal 2 has a level in the project file that is not 1 to 9; it counts as no level"));
    let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    assert_eq!((t.key.as_str(), t.level), ("2", 1), "it counts as no level");
}

#[test]
fn keys_typed_by_hand() {
    assert_eq!(parse_key("3@2"), ("3", Some(2)));
    assert_eq!(parse_key("3@9"), ("3", Some(9)));
    assert_eq!(parse_key("3"), ("3", None));
    assert_eq!(parse_key("3@1"), ("3", Some(1)), "level 1: no level of its own");
    // Only @1 to @9 right after a designation is a level; the rest is a designation.
    for literal in ["L@A", "X@0", "1@0", "3@", "@2", "3@12", "3@02", "3@300"] {
        assert_eq!(parse_key(literal), (literal, None), "{literal}");
    }
}

#[test]
fn a_level_of_the_strip_of_an_older_file_moves_with_its_block() {
    // Terminal 2 on level 2 by the strip stands on the block of 1 by its ID: moving 3 up
    // moves it before that block, which stays as it is (it used to take 2 along).
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let three = terminals(&prj, "-X1").iter().position(|t| t.label == "3").unwrap();
    move_by_buttons(&mut prj, three, true);
    assert_eq!(blocks(&prj), [vec!["3"], vec!["1", "2"], vec!["PE"]]);
}

#[test]
fn the_project_of_a_revision_turns_its_levels_into_blocks() {
    // The project of a revision (the baseline of an older file since #1178) still has terminal 2 on
    // level 2 by the strip: opening the file puts it on the block of 1 there too.
    let mut old = demo_project();
    old.strips.entry("-X1".into()).or_default().levels.insert("2".into(), 2);
    let mut prj = demo_project();
    prj.revisions.push(openecraft_core::model::revision::Revision { name: "A".into(), project: openecraft_core::model::compare::Stored(old.into()), ..Default::default() });
    prj.normalize();
    let held = &prj.revisions.last().unwrap().project.0;
    assert!(!openecraft_core::model::terminal_blocks::pending(held));
    assert_eq!(blocks(held), [vec!["1", "2"], vec!["3"], vec!["PE"]]);
}

#[test]
fn a_jumper_on_a_key_no_terminal_has_takes_the_level_of_the_strip() {
    // 9@3 is placed nowhere: as before, its level comes from the strip (1), so a
    // jumper with terminal 1 is no jumper across levels.
    let mut prj = demo_project();
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("1".into(), 6);
    data.jumpers.insert("2".into(), 6);
    data.jumpers.insert("9@3".into(), 6);
    prj.normalize();
    let j = strip_jumpers(&prj, "-X1").into_iter().find(|j| j.number == 1).unwrap();
    assert_eq!(j.span, ["1", "2"], "the key no terminal has is left out");
    assert_ne!(j.problem, Some(JumperProblem::DifferentLevels));
}

#[test]
fn level_zero_or_one_in_a_project_file_is_no_level() {
    let mut prj = demo_project();
    prj.strips.entry("-X1".into()).or_default().levels.insert("2".into(), 2);
    let json = prj.to_json();
    let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let id = prj.pages[t.page].symbols[t.sym].id;
    // Write `"level": 0` into the symbol of terminal 2.
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    for s in v["pages"].as_array_mut().unwrap().iter_mut().flat_map(|p| p.get_mut("symbols").and_then(|s| s.as_array_mut()).into_iter().flatten()) {
        if s["id"] == id {
            s["level"] = serde_json::json!(1);
        }
    }
    let loaded = Project::from_json(&v.to_string()).unwrap();
    let t = terminals(&loaded, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    // Level 1 on the symbol is none: the level of the strip of the file is taken.
    assert_eq!((loaded.pages[t.page].symbols[t.sym].level, t.level), (Some(2), 2));
}

#[test]
fn labels_that_are_no_keys_stay_as_they_are() {
    // An older label such as X@0 or 1@0 is a designation as it is, also through set_key.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    for label in ["X@0", "1@0", "3@"] {
        assert!(set_key(&mut prj, "-X1", two.id, label).unwrap());
        let s = &prj.pages[two.page].symbols[two.sym];
        assert_eq!((s.label.as_str(), s.level, s.terminal_key()), (label, None, label.to_string()));
    }
}

#[test]
fn a_bare_designation_is_the_label_alone() {
    // A bare number of a terminal without a level of its own sets the designation as it
    // always did: its jumper and the strip stay as they are.
    let mut prj = demo_project();
    set_jumper(&mut prj, "-X1", "3", 4);
    let three = terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let data = prj.strips["-X1"].clone();
    assert!(set_key(&mut prj, "-X1", three.id, "7").unwrap());
    assert_eq!(prj.pages[three.page].symbols[three.sym].label, "7");
    assert_eq!(prj.strips["-X1"], data);
}

#[test]
fn a_bare_designation_takes_a_level_of_its_own_back_to_one() {
    // What is shown is the key: 1@3 written as 7 is 7 on level 1, its jumper with it.
    let mut prj = stacked();
    set_jumper(&mut prj, "-X1", "1@3", 4);
    let top = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@3").unwrap();
    assert!(set_key(&mut prj, "-X1", top.id, "7").unwrap());
    let s = &prj.pages[top.page].symbols[top.sym];
    assert_eq!((s.label.as_str(), s.level), ("7", None));
    assert_eq!(numbers(&prj), [("7".to_string(), 1)]);
}

#[test]
fn a_level_a_terminal_has_already_is_nothing_to_do() {
    // Terminal 2 on level 2: level 2 asked for its symbol changes nothing and is no
    // error; level 1 takes it off its block.
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let before = prj.clone();
    set_symbol_level(&mut prj, "-X1", two.page, two.sym, 2).unwrap();
    assert_eq!(prj, before);
    set_symbol_level(&mut prj, "-X1", two.page, two.sym, 1).unwrap();
    let s = &prj.pages[two.page].symbols[two.sym];
    assert_eq!((s.level, s.block), (None, 0));
    assert_eq!(blocks(&prj), [vec!["1"], vec!["2"], vec!["3"], vec!["PE"]]);
}

#[test]
fn renaming_in_older_projects_keeps_the_blocks() {
    // p7: terminal 2 on level 2 by the strip of an older file renamed to 3 through the
    // front ends' call: the label alone, the terminal stays on its block.
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let two = terminals(&prj, "-X1")[1].clone();
    assert!(openecraft_core::panel::set_terminal_key(&mut prj, "-X1", two.id, "3").unwrap());
    assert_eq!(prj.pages[two.page].symbols[two.sym].label, "3");
    assert_eq!(blocks(&prj)[0], ["1", "3"]);
    // p8: 1 and 2 swapped the same way, 2 first: the level stays with the terminal, not the
    // designation. (1 first shows 2 as 2@2 in between, and a bare 1 then takes that shown
    // level back to 1, as for any key that shows its level.)
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let list = terminals(&prj, "-X1");
    openecraft_core::panel::set_terminal_key(&mut prj, "-X1", list[1].id, "1").unwrap();
    openecraft_core::panel::set_terminal_key(&mut prj, "-X1", list[0].id, "2").unwrap();
    let level_of = |id: u64| terminals(&prj, "-X1").into_iter().find(|t| t.id == id).unwrap().level;
    assert_eq!((level_of(list[0].id), level_of(list[1].id)), (1, 2), "the level stays with the terminal");
}

#[test]
fn levels_out_of_range_in_a_file_load_as_no_level() {
    // A level of -3, 1000 or 2.5 in a project file loads, counts as no level and is reported.
    for raw in ["-3", "1000", "2.5", "\"x\""] {
        let mut v: serde_json::Value = serde_json::from_str(&demo_project().to_json()).unwrap();
        let prj = demo_project();
        let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
        let id = prj.pages[t.page].symbols[t.sym].id;
        for s in v["pages"].as_array_mut().unwrap().iter_mut().flat_map(|p| p.get_mut("symbols").and_then(|s| s.as_array_mut()).into_iter().flatten()) {
            if s["id"] == id {
                s["level"] = serde_json::from_str(raw).unwrap();
            }
        }
        let loaded = Project::from_json(&v.to_string()).unwrap_or_else(|e| panic!("{raw}: {e}"));
        let t = terminals(&loaded, "-X1").into_iter().find(|t| t.label == "2").unwrap();
        assert_eq!((t.key.as_str(), t.level), ("2", 1), "{raw}");
        assert!(level_problems(&loaded, "-X1").iter().any(|p| p.contains("terminal 2 has a level in the project file")), "{raw}");
    }
}

#[test]
fn an_older_strip_with_two_levels_on_one_block_is_reported() {
    // p5: 2 and 3 both on level 2 by the strip: both join the block of 1, a warning that
    // older projects get too.
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2), ("3", 2)]);
    assert!(level_problems(&prj, "-X1").iter().any(|p| p == "-X1: block 1 has two terminals on level 2"));
}

#[test]
fn a_level_of_the_strip_after_a_block_drawn_only_on_upper_levels() {
    // p6: 2 only on level 2 by its symbol, 3 on level 3 by the strip: 3 joins block 2,
    // whose levels 2 and 3 are taken once each, and moving 3 moves that block.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    set_key(&mut prj, "-X1", two.id, "2@2").unwrap();
    legacy_levels(&mut prj, &[("3", 3)]);
    assert_eq!(blocks(&prj), [vec!["1"], vec!["2@2", "3"], vec!["PE"]]);
    assert!(!level_problems(&prj, "-X1").iter().any(|p| p.contains("two terminals")), "{:?}", level_problems(&prj, "-X1"));
    let i = terminals(&prj, "-X1").iter().position(|t| t.label == "3").unwrap();
    move_by_buttons(&mut prj, i, true);
    assert_eq!(blocks(&prj), [vec!["2@2", "3"], vec!["1"], vec!["PE"]]);
}

#[test]
fn odd_levels_in_a_file_load_and_save() {
    // p8: what a project file may hold as the level of a terminal symbol.
    let prj = demo_project();
    let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == "1").unwrap();
    let json = prj.to_json();
    // (raw, level after loading, own level, reported, level after saving and loading again)
    type Case = (&'static str, Option<u8>, Option<u8>, bool, Option<u8>);
    let cases: [Case; 10] = [
        ("0", None, None, false, None),
        ("1", None, None, false, None),
        ("null", None, None, false, None),
        ("2.0", Some(2), Some(2), false, Some(2)),
        ("10", Some(10), None, true, Some(10)),
        ("-3", Some(255), None, true, None),
        ("300", Some(255), None, true, None),
        ("2.5", Some(255), None, true, None),
        ("\"2\"", Some(255), None, true, None),
        ("true", Some(255), None, true, None),
    ];
    for (raw, level, own, reported, again) in cases {
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v["pages"][t.page]["symbols"][t.sym]["level"] = serde_json::from_str(raw).unwrap();
        let loaded = Project::from_json(&v.to_string()).unwrap_or_else(|e| panic!("{raw}: {e}"));
        let s = &loaded.pages[t.page].symbols[t.sym];
        assert_eq!((s.level, s.own_level()), (level, own), "{raw}");
        assert_eq!(level_problems(&loaded, "-X1").iter().any(|p| p.contains("in the project file")), reported, "{raw}");
        let back = Project::from_json(&loaded.to_json()).unwrap();
        assert_eq!(back.pages[t.page].symbols[t.sym].level, again, "{raw}");
    }
}

#[test]
fn a_key_for_a_symbol_not_on_the_strip_says_why() {
    let mut prj = demo_project();
    let err = set_key(&mut prj, "-X1", 999_999, "3@2").unwrap_err();
    assert!(err.contains("No terminal 999999 on strip -X1"), "{err}");
}

#[test]
fn the_window_rename_leaves_what_other_symbols_keep() {
    // probe c: 3 and a copy on level 2, the order 3, 1, 2, PE. Renaming the copy to 9
    // keeps both where they are and on one block, where 9 is named by its designation.
    let mut prj = demo_project();
    let t3 = terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let mut up = prj.pages[t3.page].symbols[t3.sym].clone();
    up.id = prj.new_id();
    up.pos.x += 200.0;
    up.level = Some(2);
    let id = up.id;
    prj.pages[t3.page].symbols.push(up);
    set_order(&mut prj, "-X1", &["3", "1", "2", "PE"].map(String::from));
    set_jumper(&mut prj, "-X1", "3@2", 6);
    let t = terminals(&prj, "-X1").into_iter().find(|t| t.id == id).unwrap();
    relabel(&mut prj, "-X1", t.page, t.sym, "9").unwrap();
    assert_eq!(terminals(&prj, "-X1").iter().map(|t| t.key.clone()).collect::<Vec<_>>(), ["3", "9", "1", "2", "PE"]);
    assert_eq!(blocks(&prj)[0], ["3", "9"]);
    assert_eq!(numbers(&prj), [("9".to_string(), 1)]);
}

#[test]
fn the_window_sets_one_symbol_of_a_key_drawn_twice() {
    // 1 drawn twice and 1@3: level 2 for a row of 1 goes to the symbol of that row, for
    // the key to both its symbols.
    let mut prj = stacked();
    let second = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@2").unwrap();
    prj.pages[second.page].symbols[second.sym].level = None;
    let first = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1").unwrap();
    let keys = |prj: &Project| terminals(prj, "-X1").into_iter().filter(|t| t.label == "1").map(|t| t.key).collect::<Vec<_>>();
    let mut window = prj.clone();
    set_level(&mut window, "-X1", &first, 2).unwrap();
    assert_eq!(keys(&window), ["1", "1@2", "1@3"]);
    set_key_level(&mut prj, "-X1", "1", 2).unwrap();
    assert_eq!(keys(&prj), ["1@2", "1@2", "1@3"]);
}

#[test]
fn moving_a_block_with_a_level_of_the_strip_on_it() {
    // probe k: 1 with a copy on level 2 by its symbol, 3 on level 2 by the strip, which
    // puts it on block 2. Moving 3 up moves block 2 past block 1 whole.
    let mut prj = demo_project();
    let t1 = terminals(&prj, "-X1").into_iter().find(|t| t.label == "1").unwrap();
    let mut up = prj.pages[t1.page].symbols[t1.sym].clone();
    up.id = prj.new_id();
    up.pos.x += 200.0;
    up.level = Some(2);
    prj.pages[t1.page].symbols.push(up);
    legacy_levels(&mut prj, &[("3", 2)]);
    assert_eq!(blocks(&prj), [vec!["1", "1@2"], vec!["2", "3"], vec!["PE"]]);
    let i = terminals(&prj, "-X1").iter().position(|t| t.label == "3").unwrap();
    move_by_buttons(&mut prj, i, true);
    assert_eq!(blocks(&prj), [vec!["2", "3"], vec!["1", "1@2"], vec!["PE"]]);
}

#[test]
fn renumbering_a_block_drawn_only_on_upper_levels() {
    // probe r: 10, 20 only on level 2, 30; jumpers on 20@2 and 30. Renumbered 1, 2@2, 3,
    // the jumpers with them.
    let mut prj = demo_project();
    let t2 = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    prj.pages[t2.page].symbols[t2.sym].level = Some(2);
    for t in terminals(&prj, "-X1") {
        let s = &mut prj.pages[t.page].symbols[t.sym];
        if s.label != "PE" {
            s.label = (s.label.parse::<u32>().unwrap() * 10).to_string();
        }
    }
    jumper(&mut prj, 3, &["20@2", "30"]);
    renumber(&mut prj, "-X1");
    assert_eq!(terminals(&prj, "-X1").iter().map(|t| t.key.clone()).collect::<Vec<_>>(), ["1", "2@2", "3", "PE"]);
    assert_eq!(numbers(&prj), [("2@2".to_string(), 1), ("3".to_string(), 1)]);
}

#[test]
fn the_window_renames_a_terminal_without_a_level_as_it_always_did() {
    // Terminal 3 drawn twice with a jumper: renaming one 3 to 7 leaves the jumper on its terminal.
    let mut prj = demo_project();
    let t3 = terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let mut twin = prj.pages[t3.page].symbols[t3.sym].clone();
    twin.id = prj.new_id();
    prj.pages[t3.page].symbols.push(twin);
    jumper(&mut prj, 5, &["3"]);
    relabel(&mut prj, "-X1", t3.page, t3.sym, "7").unwrap();
    assert_eq!(numbers(&prj), [("7".to_string(), 1)]);
}

#[test]
fn the_window_rename_leaves_the_place_of_a_designation_another_symbol_keeps() {
    // 1 and 1@2 with the order stored: renaming the lower 1 to 77 leaves both where they
    // were (each keeps its key), instead of sending 1@2 behind PE.
    let mut prj = demo_project();
    on_levels(&mut prj, "1", None, &[2]);
    let mut order: Vec<String> = terminals(&prj, "-X1").into_iter().map(|t| t.label).collect();
    order.dedup();
    set_order(&mut prj, "-X1", &order);
    let bottom = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1").unwrap();
    relabel(&mut prj, "-X1", bottom.page, bottom.sym, "77").unwrap();
    assert_eq!(terminals(&prj, "-X1").into_iter().map(|t| t.key).collect::<Vec<_>>(), ["77", "1@2", "2", "3", "PE"]);
}

#[test]
fn a_terminal_with_a_level_of_its_own_moves_to_a_strip_only_where_it_fits() {
    // 1@2 of -X1 to strip -X2, which has a terminal 1@2: refused.
    let mut prj = stacked();
    let up = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@2").unwrap();
    let mut other = prj.pages[up.page].symbols[up.sym].clone();
    other.id = prj.new_id();
    other.tag = "-X2".into();
    prj.pages[up.page].symbols.push(other);
    assert!(check_strip_change(&prj, up.page, up.sym, "-X2").is_err());
    assert!(check_strip_change(&prj, up.page, up.sym, "-X3").is_ok());
    let plain = terminals(&prj, "-X1").into_iter().find(|t| t.key == "2").unwrap();
    assert!(check_strip_change(&prj, plain.page, plain.sym, "-X2").is_ok(), "without a level of its own as before");
}

/// Jumpers are numbered 1 … n in strip order of their first terminal by themselves; their kinds
/// are on their links, and renumbering them changes nothing.
#[test]
fn jumpers_are_numbered_in_strip_order() {
    let mut prj = demo_project();
    jumper(&mut prj, 7, &["2", "3"]);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Wire).unwrap();
    jumper(&mut prj, 4, &["1", "PE"]);
    assert_eq!(numbers(&prj), [("1", 1), ("2", 2), ("3", 2), ("PE", 1)].map(|(k, n)| (k.to_string(), n)));
    assert_eq!(strip_jumpers(&prj, "-X1").iter().map(|j| (j.number, j.kind)).collect::<Vec<_>>(), [(1, JumperKind::PlugIn), (2, JumperKind::Wire)]);
    let before = prj.clone();
    assert_eq!(renumber_jumpers(&mut prj, "-X1"), 0);
    assert_eq!(prj, before);
}

#[test]
fn a_terminal_moves_before_another_or_to_the_end() {
    let mut prj = demo_project();
    move_before(&mut prj, "-X1", "3", Some("1")).unwrap();
    assert_eq!(labels(&prj), ["3", "1", "2", "PE"]);
    move_before(&mut prj, "-X1", "1", None).unwrap();
    assert_eq!(labels(&prj), ["3", "2", "PE", "1"]);
    // Before itself, or already last: nothing changes.
    let before = prj.pages.clone();
    move_before(&mut prj, "-X1", "2", Some("2")).unwrap();
    move_before(&mut prj, "-X1", "1", None).unwrap();
    assert_eq!(prj.pages, before);
    assert!(move_before(&mut prj, "-X1", "9", Some("1")).unwrap_err().contains("No terminal 9"));
    assert!(move_before(&mut prj, "-X1", "1", Some("9")).unwrap_err().contains("No terminal 9"));
    assert_eq!(prj.pages, before);
}

#[test]
fn a_terminal_moves_with_its_block_and_stays_before_its_own_block() {
    let mut prj = stacked();
    let keys = |prj: &Project| terminals(prj, "-X1").into_iter().map(|t| t.key).collect::<Vec<_>>();
    // By its key, a level of block 1 moves the whole block before PE.
    move_before(&mut prj, "-X1", "1@2", Some("PE")).unwrap();
    assert_eq!(keys(&prj), ["2", "3", "1", "1@2", "1@3", "PE"]);
    // Before a level of its own block: it stays.
    let before = prj.pages.clone();
    move_before(&mut prj, "-X1", "1", Some("1@3")).unwrap();
    assert_eq!(prj.pages, before);
    // The buttons: up before the first of the block before, down before the block after next.
    let i = keys(&prj).iter().position(|k| k == "1@3").unwrap();
    assert_eq!(step(&prj, "-X1", i, true), Some(("1".into(), Some("3".into()))));
    assert_eq!(step(&prj, "-X1", i, false), Some(("1".into(), None)));
    assert_eq!(step(&prj, "-X1", 0, true), None);
    assert_eq!(step(&prj, "-X1", 5, false), None);
}

#[test]
fn a_new_terminal_takes_its_place_by_designation() {
    let place = |prj: &mut Project, label: &str| {
        let t = terminals(prj, "-X1")[0].clone();
        let mut sym = prj.pages[t.page].symbols[t.sym].clone();
        sym.id = prj.new_id();
        sym.label = label.into();
        sym.sort_key.clear();
        sym.pos.x += 300.0;
        prj.pages[t.page].symbols.push(sym);
    };
    let order = |list: &[&str]| list.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    // Stored 1, 2, 3, 7, 8 and a new 5: between 3 and 7.
    let mut prj = demo_project();
    for l in ["7", "8"] {
        place(&mut prj, l);
    }
    set_order(&mut prj, "-X1", &order(&["1", "2", "3", "7", "8", "PE"]));
    place(&mut prj, "5");
    assert_eq!(labels(&prj), ["1", "2", "3", "5", "7", "8", "PE"]);
    // Stored 3, 1, 2: a new 4 after 3 (the last before it by designation), a new 0 first.
    let mut prj = demo_project();
    set_order(&mut prj, "-X1", &order(&["3", "1", "2", "PE"]));
    place(&mut prj, "4");
    place(&mut prj, "0");
    assert_eq!(labels(&prj), ["0", "3", "4", "1", "2", "PE"]);
}

/// #561 review: a PE drawn after the numbers were reordered went after the highest
/// number, into the middle of the strip; a designation of a kind the order does not list
/// goes after it.
#[test]
fn a_new_terminal_of_a_kind_not_listed_goes_last() {
    let mut prj = demo_project();
    set_order(&mut prj, "-X1", &["3", "1", "2"].map(String::from));
    assert_eq!(labels(&prj), ["3", "1", "2", "PE"]);
}

/// #561 review: a new designation before every listed one of its kind went in front of the
/// whole order; it goes right before the first listed one of its kind.
#[test]
fn a_new_terminal_before_all_of_its_kind_stays_with_its_kind() {
    let mut prj = demo_project();
    set_order(&mut prj, "-X1", &["PE", "2", "3"].map(String::from));
    assert_eq!(labels(&prj), ["PE", "1", "2", "3"]);
    assert_eq!(manual_rank(&["PE", "2", "3"].map(String::from), "1"), 2);
}

#[test]
fn a_new_strip_has_no_terminals_and_takes_spare_terminals() {
    let mut prj = Project::default();
    assert_eq!(openecraft_core::ops::add_strip(&mut prj, " -X1 ").unwrap(), "-X1");
    assert_eq!(strip_tags(&prj), ["-X1"]);
    assert!(terminals(&prj, "-X1").is_empty());
    assert_eq!(openecraft_core::ops::next_strip_tag(&prj), "-X2");
    assert_eq!(add_spare(&mut prj, "-X1").unwrap(), "1");
    assert_eq!(add_spare(&mut prj, "-X1").unwrap(), "2");
    assert_eq!(prj.strips["-X1"].spares, 2);
    assert!(add_spare(&mut prj, "-X2").is_err());
}

#[test]
fn spare_terminals_follow_the_highest_designation_up_to_the_limit() {
    let mut prj = demo_project();
    let last = terminals(&prj, "-X1").iter().filter_map(|t| t.label.parse::<u32>().ok()).max().unwrap();
    assert_eq!(add_spare(&mut prj, "-X1").unwrap(), (last + 1).to_string());
    prj.strips.get_mut("-X1").unwrap().spares = MAX_SPARES;
    assert!(add_spare(&mut prj, "-X1").is_err());
    assert_eq!(prj.strips["-X1"].spares, MAX_SPARES);
}

#[test]
fn a_new_strip_needs_a_valid_tag_no_device_has() {
    let mut prj = demo_project();
    let before = prj.clone();
    for tag in ["", "X2", "-X 2", "-X2;X3", "-X1", "-K1", "-W1"] {
        assert!(openecraft_core::ops::new_strip_problem(&prj, tag).is_some(), "{tag}");
        assert!(openecraft_core::ops::add_strip(&mut prj, tag).is_err(), "{tag}");
    }
    assert_eq!(prj, before);
    assert_eq!(openecraft_core::ops::new_strip_problem(&prj, "-X9"), None);
}

#[test]
fn a_terminal_strip_weighs_each_terminal_and_its_end_pieces() {
    let mut prj = demo_project();
    let ei = prj.layout.find_device("-X1").unwrap().0;
    let weight = |prj: &Project| openecraft_core::panel::enclosure_weight(prj, &prj.layout.enclosures[ei]).total();
    // One kg more on a part of the strip: the strip weighs that much more as often as it uses the part.
    let heavier = |prj: &Project, number: &str| {
        let mut p = prj.clone();
        let mut part = openecraft_core::panel::part_by_number(prj, number).unwrap().clone();
        part.weight += 1.0;
        p.parts.retain(|x| x.number != number);
        p.parts.push(part);
        weight(&p) - weight(prj)
    };
    let layout = strip_layout(&prj, "-X1");
    let uses = |number: &str| layout.iter().filter(|e| e.part == number).count() as f32;
    assert_eq!(uses("GEN.TB-2.5"), 3.0);
    assert!((heavier(&prj, "GEN.TB-2.5") - 3.0).abs() < 1e-3);
    assert!((heavier(&prj, "GEN.TB-PE-2.5") - 1.0).abs() < 1e-3);
    for end in layout.iter().filter(|e| matches!(e.kind, ElementKind::EndPlate | ElementKind::EndBracket)) {
        assert!((heavier(&prj, &end.part) - uses(&end.part)).abs() < 1e-3, "{}", end.part);
    }
    // Spare terminals are terminals too: a strip of five.
    prj.strips.entry("-X1".into()).or_default().spares = 2;
    assert!((heavier(&prj, "GEN.TB-2.5") - 5.0).abs() < 1e-3);
}

#[test]
fn terminals_on_a_page_that_is_not_analysed_leave_the_strip() {
    let mut prj = demo_project();
    let first = terminals(&prj, "-X1")[0].clone();
    prj.page_types.push(openecraft_core::model::page_types::PageType { key: "draft".into(), base: "schematic".into(), ..Default::default() });
    for p in prj.pages.iter_mut().filter(|p| p.kind == PageKind::Schematic) {
        p.type_key = "draft".into();
    }
    assert!(terminals(&prj, "-X1").is_empty());
    assert_eq!(terminal_at(&prj, first.page, first.sym), Some(first), "its level can still be set");
}

/// Roadmap 2.21 PR 1: the order by designations of an older file becomes keys on the terminals and
/// pins when it is opened, and stays so after a save and a reload.
#[test]
fn an_old_files_strip_and_plug_keep_their_order_after_opening_and_after_saving() {
    let mut prj = demo_project();
    let page = terminals(&prj, "-X1")[0].page;
    for (i, label) in ["1", "2", "3"].into_iter().enumerate() {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, sym: "plug_pair".into(), pos: openecraft_core::geom::p(300.0 + 40.0 * i as f32, 300.0), tag: "-X10".into(), label: label.into(), ..Default::default() });
    }
    prj.strips.entry("-X1".into()).or_default().order = vec!["3".into(), "1".into(), "2".into()];
    prj.plugs.entry("-X10".into()).or_default().order = vec!["2".into(), "3".into(), "1".into()];
    let old = prj.to_json();
    assert!(old.contains("\"order\""));
    let pins = |prj: &Project| openecraft_core::plugs::designations(prj, "-X10");
    let opened = Project::from_json(&old).unwrap();
    assert_eq!((labels(&opened), pins(&opened)), (["3", "1", "2", "PE"].map(String::from).to_vec(), ["2", "3", "1"].map(String::from).to_vec()));
    assert!(opened.strips.values().all(|d| d.order.is_empty()) && opened.plugs.values().all(|d| d.order.is_empty()));
    assert_eq!(opened.file_format(), NEWEST_FORMAT);
    let saved = opened.to_json();
    assert!(!saved.contains("\"order\"") && saved.contains("\"sort_key\""));
    let reloaded = Project::from_json(&saved).unwrap();
    assert_eq!((labels(&reloaded), pins(&reloaded)), (labels(&opened), pins(&opened)));
    assert_eq!(reloaded.pages, opened.pages);
}

/// Roadmap 2.21 PR 1: a move changes the key of the moved terminal alone.
#[test]
fn a_move_changes_one_key() {
    let mut prj = demo_project();
    set_order(&mut prj, "-X1", &["1", "2", "3", "PE"].map(String::from));
    let keys = |prj: &Project| terminals(prj, "-X1").into_iter().map(|t| (t.id, prj.pages[t.page].symbols[t.sym].sort_key.clone())).collect::<std::collections::BTreeMap<_, _>>();
    let before = keys(&prj);
    move_before(&mut prj, "-X1", "PE", Some("2")).unwrap();
    assert_eq!(labels(&prj), ["1", "PE", "2", "3"]);
    let after = keys(&prj);
    assert_eq!(before.iter().filter(|(id, k)| after[*id] != **k).count(), 1);
}

/// Roadmap 2.21 PR 1: renumbering writes designations only; the order stays.
#[test]
fn renumbering_keeps_the_order() {
    let mut prj = demo_project();
    set_order(&mut prj, "-X1", &["3", "1", "2", "PE"].map(String::from));
    let ids = |prj: &Project| terminals(prj, "-X1").into_iter().map(|t| t.id).collect::<Vec<_>>();
    let order = ids(&prj);
    assert_eq!(renumber(&mut prj, "-X1"), 3);
    assert_eq!(labels(&prj), ["1", "2", "3", "PE"]);
    assert_eq!(ids(&prj), order);
    // A terminal without a key in a keyed strip is keyed where it stands, so it does not move.
    let t = terminals(&prj, "-X1")[1].clone();
    prj.pages[t.page].symbols[t.sym].sort_key.clear();
    let order = ids(&prj);
    renumber(&mut prj, "-X1");
    assert_eq!(ids(&prj), order);
}

/// Roadmap 2.21 PR 4: the nets of every example with jumpers by number (two terminals each,
/// in strip order) are those of the same terminals joined by hand, after the upgrade to links.
#[test]
fn the_nets_of_every_example_are_the_same_before_and_after_the_upgrade() {
    // Every pin by the first pin of its net: equal partitions give equal lists.
    fn partition(nl: &Netlist, joined: &[Vec<(u64, usize)>]) -> Vec<((u64, usize), (u64, usize))> {
        let mut first: std::collections::HashMap<usize, (u64, usize)> = Default::default();
        let mut pins: Vec<_> = nl.pin_net.iter().map(|(p, n)| (*p, *n)).collect();
        pins.sort();
        let mut parent: Vec<usize> = (0..nl.nets.len()).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                i = parent[i];
            }
            i
        }
        for group in joined {
            let nets: Vec<usize> = group.iter().filter_map(|p| nl.pin_net.get(p).copied()).collect();
            for w in nets.windows(2) {
                let (x, y) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
                parent[x] = y;
            }
        }
        pins.iter().map(|(p, n)| (*p, *first.entry(root(&mut parent, *n)).or_insert(*p))).collect()
    }
    let mut jumpered = 0;
    for example in openecraft_core::sample::EXAMPLES {
        let prj = (example.build)();
        let mut old = prj.clone();
        let mut joined = Vec::new();
        for strip in strip_tags(&prj) {
            let list = terminals(&prj, &strip);
            let mut keys: Vec<&str> = Vec::new();
            for t in &list {
                if !keys.contains(&t.key.as_str()) {
                    keys.push(&t.key);
                }
            }
            let data = old.strips.entry(strip.clone()).or_default();
            for (n, pair) in keys.as_chunks::<2>().0.iter().enumerate() {
                let number = n as u32 + 1;
                for key in pair {
                    data.jumpers.insert(key.to_string(), number);
                }
                data.jumper_kinds.insert(number, JumperKind::Wire);
                // Before: the number joins every symbol of the two keys.
                joined.push(list.iter().filter(|t| pair.contains(&t.key.as_str())).map(|t| (t.id, 0)).collect());
                jumpered += 1;
            }
        }
        old.normalize();
        assert!(old.strips.values().all(|d| d.jumpers.is_empty() && d.jumper_kinds.is_empty()), "{}", example.key);
        let before = partition(&Netlist::build(&prj, true), &joined);
        let after = partition(&Netlist::build(&old, true), &[]);
        assert_eq!(before, after, "{}", example.key);
    }
    assert!(jumpered > 0, "the examples have strips to jumper");
}

#[test]
fn removing_a_middle_link_splits_a_chain_into_two_numbers() {
    let mut prj = openecraft_core::sample::demo_project();
    let keys: Vec<String> = terminals(&prj, "-X1").into_iter().map(|t| t.key).collect();
    for k in &keys {
        set_jumper(&mut prj, "-X1", k, 1);
    }
    let numbers = |prj: &Project| keys.iter().map(|k| jumper_numbers(prj, "-X1").get(k).copied().unwrap_or(0)).collect::<Vec<_>>();
    assert_eq!(numbers(&prj), [1, 1, 1, 1]);
    assert_eq!(prj.strips["-X1"].links.len(), 3);
    prj.strips.get_mut("-X1").unwrap().links.remove(1);
    assert_eq!(numbers(&prj), [1, 1, 2, 2]);
    // Through the command: 0 takes the second terminal off, its neighbours stay joined.
    let mut prj = openecraft_core::sample::demo_project();
    for k in &keys[..3] {
        set_jumper(&mut prj, "-X1", k, 1);
    }
    set_jumper(&mut prj, "-X1", &keys[1], 0);
    assert_eq!(numbers(&prj), [1, 0, 1, 0]);
}

#[test]
fn a_cycle_a_deleted_end_and_a_refused_kind_are_reported() {
    let mut prj = openecraft_core::sample::demo_project();
    let list = terminals(&prj, "-X1");
    let (a, b, c) = (list[0].id, list[1].id, list[2].id);
    prj.strips.entry("-X1".into()).or_default().links = vec![JumperLink::new(a, b, JumperKind::Saddle), JumperLink::new(b, c, JumperKind::Saddle), JumperLink::new(c, a, JumperKind::Saddle), JumperLink::new(c, 999_999, JumperKind::Saddle)];
    let t = &list[1];
    prj.pages[t.page].symbols[t.sym].set_point_value(0, "jumper_kinds", "plug_in").unwrap();
    let problems = link_problems(&prj, "-X1");
    assert!(problems.contains(&LinkProblem::Loose { key: Some(list[2].key.clone()), ids: vec![c] }), "{problems:?}");
    assert!(problems.contains(&LinkProblem::Cycle { number: 1, ids: vec![a, b, c] }), "{problems:?}");
    assert!(problems.contains(&LinkProblem::Refused { key: t.key.clone(), kind: JumperKind::Saddle, id: b }), "{problems:?}");
    assert_eq!(problems.len(), 3, "{problems:?}");
    let an = openecraft_analysis::checked_analysis(&prj);
    let messages: Vec<String> = an.issues.iter().map(|i| i.message()).collect();
    for text in ["ends at a terminal that is not on the strip", "run in a circle", "does not take jumpers of kind saddle"] {
        assert!(messages.iter().any(|m| m.contains(text)), "{text}: {messages:?}");
    }
}

/// The ID of the block each terminal of -X1 stands on, by key (0: none).
fn block_ids(prj: &Project) -> Vec<(String, u64)> {
    terminals(prj, "-X1").into_iter().map(|t| (t.key, prj.pages[t.page].symbols[t.sym].block)).collect()
}

#[test]
fn opening_an_older_file_keeps_its_strip_layout() {
    // The demo strip with 2 on level 2 by the strip, as older files stored it: the blocks
    // and the layout are those the strip had before blocks by ID.
    let mut prj = demo_project();
    legacy_levels(&mut prj, &[("2", 2)]);
    let one = terminals(&prj, "-X1")[0].id;
    assert!(prj.strips["-X1"].levels.is_empty());
    assert_eq!(blocks(&prj), [vec!["1", "2"], vec!["3"], vec!["PE"]]);
    assert_eq!(block_ids(&prj), [("1".to_string(), 0), ("2".to_string(), one), ("3".to_string(), 0), ("PE".to_string(), 0)]);
    let again = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(strip_layout(&again, "-X1"), strip_layout(&prj, "-X1"));

    // #1047: 1, 1@2 and 1@3 by their symbols lay out the same before and after the upgrade.
    let mut prj = stacked();
    let before = strip_layout(&prj, "-X1");
    let keys = terminals(&prj, "-X1").into_iter().map(|t| t.key).collect::<Vec<_>>();
    prj.normalize();
    assert_eq!(strip_layout(&prj, "-X1"), before);
    assert_eq!(terminals(&prj, "-X1").into_iter().map(|t| t.key).collect::<Vec<_>>(), keys);
    let one = terminals(&prj, "-X1")[0].id;
    assert_eq!(block_ids(&prj)[..3], [("1".to_string(), 0), ("1@2".to_string(), one), ("1@3".to_string(), one)]);

    // A block by levels of the strip, 1, 1+ and 1- with a jumper on 1+: its keys and its
    // jumper stay.
    let mut prj = demo_project();
    for (old, new) in [("2", "1+"), ("3", "1-")] {
        let t = terminals(&prj, "-X1").into_iter().find(|t| t.label == old).unwrap();
        prj.pages[t.page].symbols[t.sym].label = new.into();
    }
    prj.strips.entry("-X1".into()).or_default().jumpers.insert("1+".into(), 4);
    prj.strips.get_mut("-X1").unwrap().jumpers.insert("1".into(), 4);
    legacy_levels(&mut prj, &[("1+", 2), ("1-", 3)]);
    prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap().tech_data.push_str("\nLevels: 3");
    assert_eq!(blocks(&prj), [vec!["1", "1+", "1-"], vec!["PE"]]);
    assert_eq!(terminals(&prj, "-X1").into_iter().map(|t| (t.key, t.level)).collect::<Vec<_>>(), [("1".into(), 1), ("1+".into(), 2), ("1-".into(), 3), ("PE".into(), 1)]);
    // The jumper by number became a link: 1+ is named by its designation alone, as before.
    assert_eq!(numbers(&prj), [("1".to_string(), 1), ("1+".to_string(), 1)]);
    assert!(level_problems(&prj, "-X1").is_empty(), "{:?}", level_problems(&prj, "-X1"));
    // The keys of the strip are those of the project, which looks the bases up itself.
    for t in terminals(&prj, "-X1") {
        assert_eq!(t.key, prj.terminal_key(&prj.pages[t.page].symbols[t.sym]));
    }
}

#[test]
fn sorting_and_renumbering_keep_the_blocks() {
    let mut prj = stacked();
    prj.normalize();
    let ids = block_ids(&prj);
    set_order(&mut prj, "-X1", &["3", "2", "1", "PE"].map(String::from));
    assert_eq!(blocks(&prj), [vec!["3"], vec!["2"], vec!["1", "1@2", "1@3"], vec!["PE"]]);
    renumber(&mut prj, "-X1");
    assert_eq!(blocks(&prj), [vec!["1"], vec!["2"], vec!["3", "3@2", "3@3"], vec!["PE"]]);
    let mut now = block_ids(&prj).into_iter().map(|(_, b)| b).collect::<Vec<_>>();
    let mut was = ids.into_iter().map(|(_, b)| b).collect::<Vec<_>>();
    now.sort();
    was.sort();
    assert_eq!(now, was, "every terminal stands on the block it stood on");
}

#[test]
fn a_gap_in_the_levels_and_a_terminal_away_from_its_block_are_reported() {
    // 1 and 1@3 with nothing on level 2.
    let mut prj = stacked();
    prj.normalize();
    let second = terminals(&prj, "-X1").into_iter().find(|t| t.key == "1@2").unwrap();
    prj.pages[second.page].symbols.remove(second.sym);
    let problems = level_problems(&prj, "-X1");
    assert!(problems.iter().any(|p| p == "-X1: block 1 has no terminal on level 2"), "{problems:?}");
    // 3 on level 2 of the block of 1, with 2 between them.
    let mut prj = demo_project();
    let list = terminals(&prj, "-X1");
    let s = &mut prj.pages[list[2].page].symbols[list[2].sym];
    (s.level, s.block) = (Some(2), list[0].id);
    let problems = level_problems(&prj, "-X1");
    assert!(problems.iter().any(|p| p == "-X1: terminal 3 does not stand next to its block 1"), "{problems:?}");
}

#[test]
fn a_jumper_of_a_terminal_parked_in_an_option_is_kept_and_is_no_loose_end() {
    let mut prj = demo_project();
    let three = terminals(&prj, "-X1").into_iter().find(|t| t.key == "3").unwrap().id;
    prj.model_options.options.push(openecraft_core::options::ModelOption { name: "A".into(), active: true, ..Default::default() });
    openecraft_core::options::assign(&mut prj, "A", &[three]).unwrap();
    openecraft_core::options::set_active(&mut prj, "A", false).unwrap();
    // An older file: 2 and 3 on jumper 5 by number, 3 parked in the option.
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("2".into(), 5);
    data.jumpers.insert("3".into(), 5);
    prj.normalize();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.key == "2").unwrap().id;
    let links = &prj.strips["-X1"].links;
    assert!(links.len() == 1 && links[0].joins(two, three), "{links:?}");
    assert!(link_problems(&prj, "-X1").is_empty(), "{:?}", link_problems(&prj, "-X1"));
    openecraft_core::options::set_active(&mut prj, "A", true).unwrap();
    assert_eq!(numbers(&prj), [("2".to_string(), 1), ("3".to_string(), 1)]);
}

/// Terminals -X1:1 … 3 and the devices -K1 and -K2 in a row (1, K1, 2, K2, 3), their upper connection
/// points on one line, so that the wires are chained from left to right.
fn on_one_line() -> Project {
    let mut prj = Project::default();
    let mut points = Vec::new();
    for (i, (sym, tag, label)) in [("term", "-X1", "1"), ("coil", "-K1", ""), ("term", "-X1", "2"), ("coil", "-K2", ""), ("term", "-X1", "3")].into_iter().enumerate() {
        let (pos, def) = (openecraft_core::geom::p(40.0 + 20.0 * i as f32, 60.0), prj.symbol(sym).expect("symbol"));
        points.push(def.pin_world(0, pos, 0, false));
        prj.pages[0].symbols.push(SymbolInst { id: 1 + i as u64, sym: sym.into(), tag: tag.into(), label: label.into(), pos, ..Default::default() });
    }
    for (i, w) in points.windows(2).enumerate() {
        prj.pages[0].wires.push(Wire { id: 100 + i as u64, a: w[0], b: w[1], ..Default::default() });
    }
    prj
}

/// The connections of `prj`: from, to, what joins them.
fn joined(prj: &Project) -> Vec<(String, String, &'static str)> {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let mut v: Vec<_> = openecraft_core::netlist::connections(prj, &nl, &open)
        .iter()
        .map(|c| {
            let mut ends = [pin_designation(prj, c.a), pin_designation(prj, c.b)].map(|e| e.trim_end_matches(":A1").to_string());
            ends.sort();
            let [a, b] = ends;
            (a, b, c.joint)
        })
        .collect();
    v.sort();
    v
}

fn links(v: &[(&str, &str, &'static str)]) -> Vec<(String, String, &'static str)> {
    v.iter().map(|(a, b, j)| (a.to_string(), b.to_string(), *j)).collect()
}

#[test]
fn a_chain_takes_no_second_wire_to_jumpered_terminals() {
    let mut prj = on_one_line();
    let all = [("-K1", "-X1:1", ""), ("-K1", "-X1:2", ""), ("-K2", "-X1:2", ""), ("-K2", "-X1:3", "")];
    assert_eq!(joined(&prj), links(&all), "without a jumper every device is wired to the next");
    jumper(&mut prj, 1, &["1", "2", "3"]);
    assert_eq!(joined(&prj), links(&[("-K1", "-X1:1", ""), ("-K2", "-X1:2", "")]), "one wire to each device");
    // A wire jumper is a wire: nothing is saved.
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Wire).unwrap();
    assert_eq!(joined(&prj), links(&all));
}

#[test]
fn a_line_between_jumpered_terminals_is_the_jumper() {
    let mut prj = on_one_line();
    // Without the devices the line runs from terminal to terminal.
    prj.pages[0].symbols.retain(|s| s.sym == "term");
    prj.pages[0].wires.iter_mut().for_each(|w| w.cross_section = "1.5 mm²".into());
    assert_eq!(joined(&prj), links(&[("-X1:1", "-X1:2", ""), ("-X1:2", "-X1:3", "")]));
    jumper(&mut prj, 1, &["1", "2"]);
    assert_eq!(joined(&prj), links(&[("-X1:1", "-X1:2", "plug_in"), ("-X1:2", "-X1:3", "")]), "terminal 3 is not on the jumper");
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let drawn = an.connections.iter().find(|c| c.joint == "plug_in").expect("the jumper");
    assert_eq!((drawn.cross_section.as_str(), drawn.color.as_str()), ("", ""), "a jumper has no conductor");
    let open: Vec<_> = an.open_wires.iter().map(|w| w.to.as_str()).collect();
    assert_eq!(open.len(), 1, "only the wire to terminal 3 is wired in the cabinet: {open:?}");
    // A core of a cable stays a core, whatever else joins its ends.
    prj.pages[0].wires.iter_mut().for_each(|w| w.set_cable("-W1"));
    assert!(joined(&prj).iter().all(|c| c.2.is_empty()));
}

/// -X1 of two blocks of the built-in double-level terminal: `1`, `1@2`, `2`, `2@2`.
fn double_level() -> Project {
    let mut prj = Project::default();
    for (i, (label, level)) in [("1", None), ("1", Some(2)), ("2", None), ("2", Some(2))].into_iter().enumerate() {
        let pos = openecraft_core::geom::p(40.0 + 20.0 * i as f32, 60.0);
        prj.pages[0].symbols.push(SymbolInst { id: 1 + i as u64, sym: "term".into(), tag: "-X1".into(), label: label.into(), level, pos, ..Default::default() });
    }
    let part = openecraft_core::parts::catalog().iter().find(|p| p.number == "GEN.TB-2L-2.5").expect("part").clone();
    prj.parts.push(part);
    prj.devices.entry("-X1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: "GEN.TB-2L-2.5".into(), ..Default::default() });
    prj.normalize();
    prj
}

/// The jumper parts -X1 orders.
fn jumper_parts(prj: &Project) -> Vec<(String, f32)> {
    device_parts(prj, "-X1", true, &|_| false).into_iter().filter(|(part, _)| part.starts_with("GEN.JMP")).collect()
}

#[test]
fn a_level_bridge_joins_the_levels_of_one_block() {
    let mut prj = double_level();
    let net = |prj: &Project, id: u64| Netlist::build(prj, true).pin_net[&(id, 0)];
    assert_ne!(net(&prj, 1), net(&prj, 2), "the levels of a block are apart");
    jumper(&mut prj, 1, &["1", "1@2"]);
    // A plug-in jumper lies on one level: the check names the level bridge, nothing is ordered.
    assert_eq!(strip_jumpers(&prj, "-X1")[0].problem, Some(JumperProblem::OneBlock));
    assert_eq!(jumper_parts(&prj), []);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Level).unwrap();
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.as_ref(), j.part.as_str(), j.poles, j.length_text().as_str()), (None, "GEN.JMP-LEVEL-2", 2, "2 poles"));
    assert_eq!(j.span, ["1", "1@2"]);
    assert_eq!(jumper_parts(&prj), [("GEN.JMP-LEVEL-2".to_string(), 1.0)]);
    assert_eq!(net(&prj, 1), net(&prj, 2));
    assert_ne!(net(&prj, 1), net(&prj, 3), "the other block stays apart");
}

#[test]
fn a_level_bridge_stays_on_its_block() {
    let mut prj = double_level();
    jumper(&mut prj, 1, &["1", "2"]);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Level).unwrap();
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.as_ref(), j.part.as_str()), (Some(&JumperProblem::TwoBlocks), ""));
    // Without level bridges in the tech data of the terminal there is no part to order.
    let mut prj = double_level();
    prj.parts.iter_mut().filter(|p| p.number == "GEN.TB-2L-2.5").for_each(|p| p.tech_data = "Levels: 2".into());
    jumper(&mut prj, 1, &["1", "1@2"]);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Level).unwrap();
    assert_eq!(strip_jumpers(&prj, "-X1")[0].problem, Some(JumperProblem::NoLevelPart));
    assert_eq!(jumper_parts(&prj), []);
}

#[test]
fn a_level_bridge_passes_the_level_between() {
    let mut prj = stacked();
    jumper(&mut prj, 1, &["1", "1@3"]);
    set_jumper_kind(&mut prj, "-X1", 1, JumperKind::Level).unwrap();
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.span.len(), j.broken.clone()), (3, vec!["1@2".to_string()]), "level 2 is passed, its tooth broken off");
}
