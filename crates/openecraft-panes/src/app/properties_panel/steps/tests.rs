use super::*;
// uses of the module
use openecraft_core::model::{DeviceBoxRole, PartRef, PinLabel};
use openecraft_core::model::harness::Harness;

fn session() -> Session {
    Session::new(openecraft_core::sample::demo_project(), None)
}

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn step(session: &mut Session, step: Step) -> Result<Option<String>, String> {
    properties_step(session, &plugins(), &PartsDb::default(), step)
}

/// Runs `f`, checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, command);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

/// Runs `f`, which is refused: nothing changed and no step was made.
fn refused<R: std::fmt::Debug>(session: &mut Session, f: impl FnOnce(&mut Session) -> Result<R, String>) -> String {
    let (before, rev) = (project(session), session.history.rev);
    let e = f(session).unwrap_err();
    assert_eq!(project(session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
    e
}

/// A page that is not there.
const GONE: PageRef = PageRef { index: 0, id: 999_999 };

/// The first page of the cable `-W1` and the ids of its wires there.
fn cable_wires(session: &Session) -> (PageRef, Vec<u64>) {
    let (index, pg) = session.prj.pages.iter().enumerate().find(|(_, pg)| pg.wires.iter().any(|w| w.cable == "-W1")).unwrap();
    (PageRef { index, id: pg.id }, pg.wires.iter().filter(|w| w.cable == "-W1").map(|w| w.id).collect())
}

fn symbol_of(session: &Session, tag: &str) -> (PageRef, u64) {
    let (index, pg) = session.prj.pages.iter().enumerate().find(|(_, pg)| pg.symbols.iter().any(|s| s.tag == tag)).unwrap();
    (PageRef { index, id: pg.id }, pg.symbols.iter().find(|s| s.tag == tag).unwrap().id)
}

fn find_symbol(session: &Session, page: PageRef, id: u64) -> &SymbolInst {
    session.prj.pages[page.index].symbols.iter().find(|s| s.id == id).unwrap()
}

fn find_wire(session: &Session, page: PageRef, id: u64) -> &Wire {
    session.prj.pages[page.index].wires.iter().find(|w| w.id == id).unwrap()
}

#[test]
fn wires_leave_their_cable_and_get_cores_again_in_one_step_each() {
    let mut session = session();
    let (page, wires) = cable_wires(&session);
    assert!(!wires.is_empty());
    one_step(&mut session, "remove_wires_from_cable", |s| step(s, Step::LeaveCable { page, wires: wires.clone() })).unwrap();
    assert!(wires.iter().all(|&w| find_wire(&session, page, w).cable.is_empty() && find_wire(&session, page, w).core.is_empty()));
    let message = one_step(&mut session, "assign_wires_to_cable", |s| step(s, Step::AssignCores { page, wires: wires.clone(), cable: "-W1".into() })).unwrap();
    assert!(message.unwrap().starts_with(&format!("{} of {}", wires.len(), wires.len())), "the count comes from the step");
    assert!(wires.iter().all(|&w| find_wire(&session, page, w).cable == "-W1"));
}

#[test]
fn a_cable_or_wire_that_is_gone_is_refused_and_changes_nothing() {
    let mut session = session();
    let (page, wires) = cable_wires(&session);
    let e = refused(&mut session, |s| step(s, Step::AssignCores { page, wires: wires.clone(), cable: "-W99".into() }));
    assert!(e.contains("-W99"), "{e}");
    let gone = wires.iter().max().unwrap() + 1000;
    let e = refused(&mut session, |s| step(s, Step::LeaveCable { page, wires: vec![wires[0], gone] }));
    assert!(e.contains(&gone.to_string()), "{e}");
    refused(&mut session, |s| step(s, Step::AssignCores { page: GONE, wires: wires.clone(), cable: "-W1".into() }));
    refused(&mut session, |s| step(s, Step::ResetCoreLabels { page, wire: gone }));
}

#[test]
fn placed_core_labels_go_back_in_one_step() {
    let mut prj = openecraft_core::sample::demo_project();
    let (page, wire) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.wires.iter().find(|w| w.cable == "-W1").map(|w| (PageRef { index: i, id: pg.id }, w.id))).unwrap();
    let w = prj.pages[page.index].wires.iter_mut().find(|w| w.id == wire).unwrap();
    w.core_offset = Some(openecraft_core::geom::p(1.0, 2.0));
    w.cable_offset = Some(openecraft_core::geom::p(3.0, 2.0));
    let mut session = Session::new(prj, None);
    one_step(&mut session, "reset_core_labels", |s| step(s, Step::ResetCoreLabels { page, wire })).unwrap();
    let w = find_wire(&session, page, wire);
    assert!(w.core_offset.is_none() && w.cable_offset.is_none());
}

#[test]
fn connections_go_to_a_harness_and_back() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.harnesses.push(Harness { tag: "-WH1".into(), ..Default::default() });
    let mut session = Session::new(prj, None);
    let ends = vec![("-K1:1".to_string(), "-X1:1".to_string())];
    let message = one_step(&mut session, "assign_connections_to_harness", |s| step(s, Step::Harness { ends: ends.clone(), tag: "-WH1".into() })).unwrap();
    assert_eq!(message.as_deref(), Some("1 connections assigned to -WH1"));
    assert_eq!(openecraft_core::harness::of(&session.prj, "-X1:1", "-K1:1"), "-WH1");
    let message = one_step(&mut session, "assign_connections_to_harness", |s| step(s, Step::Harness { ends: ends.clone(), tag: String::new() })).unwrap();
    assert_eq!(message.as_deref(), Some("1 connections removed from their harness"));
    refused(&mut session, |s| step(s, Step::Harness { ends: ends.clone(), tag: "-WH9".into() }));
}

#[test]
fn a_symbol_turns_with_its_wires_and_moves_to_another_device() {
    let mut session = session();
    let (page, id) = symbol_of(&session, "-K1");
    let rot = find_symbol(&session, page, id).rot;
    one_step(&mut session, "rotate_symbol", |s| step(s, Step::Rotate { page, symbol: id, rot: (rot + 1) % 4 })).unwrap();
    assert_eq!(find_symbol(&session, page, id).rot, (rot + 1) % 4);
    let other = session.prj.all_tags().into_iter().find(|t| t != "-K1" && t.starts_with("-K")).unwrap_or_else(|| "-K9".into());
    one_step(&mut session, "move_function_to_device", |s| step(s, Step::MoveToDevice { page, symbol: id, tag: other.clone() })).unwrap();
    assert_eq!(find_symbol(&session, page, id).tag, other);
    refused(&mut session, |s| step(s, Step::Rotate { page, symbol: 999_999, rot: 1 }));
    refused(&mut session, |s| step(s, Step::MoveToDevice { page: GONE, symbol: id, tag: "-K7".into() }));
}

/// Issue #1053: the main function moved to another device in the properties takes the parts and the panel item along.
#[test]
fn the_main_function_moved_to_another_device_takes_its_parts_and_panel_item() {
    use openecraft_core::placements::{item_function, main_candidates};
    let mut session = session();
    let prj = &session.prj;
    let shared = |t: &str| prj.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| s.tag == t).count() > 1;
    let item = prj.layout.enclosures.iter().flat_map(|e| &e.items).find(|it| prj.devices.get(&*it.tag).is_some_and(|d| !d.parts.is_empty()) && item_function(prj, it).is_some() && shared(&it.tag)).unwrap();
    let (tag, item) = (item.tag.to_string(), item.id);
    let main = main_candidates(prj, &tag)[0];
    let (index, pg) = prj.pages.iter().enumerate().find(|(_, pg)| pg.symbols.iter().any(|s| s.id == main)).unwrap();
    let page = PageRef { index, id: pg.id };
    let parts = prj.devices.get(&tag).unwrap().parts.clone();
    one_step(&mut session, "move_function_to_device", |s| step(s, Step::MoveToDevice { page, symbol: main, tag: "-Z99".into() })).unwrap();
    assert_eq!(session.prj.devices.get("-Z99").map(|d| d.parts.clone()), Some(parts));
    assert!(session.prj.devices.get(&tag).is_none_or(|d| d.parts.is_empty()));
    assert_eq!(session.prj.layout.enclosures.iter().flat_map(|e| &e.items).find(|it| it.id == item).unwrap().tag, "-Z99");
}

#[test]
fn contacts_are_renumbered_in_one_step() {
    let mut session = session();
    let (page, id) = session.prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.sym == "no" && s.tag == "-K1").map(|s| (PageRef { index: i, id: pg.id }, s.id))).unwrap();
    let mut prj = project(&session);
    prj.pages[page.index].symbols.iter_mut().find(|s| s.id == id).unwrap().pins = vec!["5".into(), "6".into()];
    session = Session::new(prj, None);
    one_step(&mut session, "renumber_contact", |s| step(s, Step::RenumberContact { page, symbol: id })).unwrap();
    assert_ne!(find_symbol(&session, page, id).pins, ["5", "6"]);
    refused(&mut session, |s| step(s, Step::RenumberContact { page, symbol: 999_999 }));
}

#[test]
fn parts_and_designations_are_steps_of_their_device() {
    let mut prj = openecraft_core::sample::demo_project();
    let part = prj.parts.first().map(|p| p.number.clone()).unwrap_or_else(|| "P1".into());
    prj.parts.push(openecraft_core::parts::Part { number: "X2".into(), accessories: vec!["X2.AUX".into()], ..Default::default() });
    prj.parts.push(openecraft_core::parts::Part { number: "X2.AUX".into(), accessory: true, fits: vec!["X2".into()], ..Default::default() });
    let row = |number: &str, id: u64| PartRef { number: number.into(), id, ..Default::default() };
    let mut aux = row("X2.AUX", 9_000_092);
    (aux.role, aux.accessory_of) = (openecraft_core::parts::PartRole::Accessory, 9_000_091);
    prj.devices.entry("-K1".into()).or_default().parts = vec![row(&part, 9_000_090), row("X2", 9_000_091), aux];
    let mut session = Session::new(prj, None);
    // A row that is not there any more is refused.
    refused(&mut session, |s| step(s, Step::RemovePart { tag: "-K1".into(), id: 999 }));
    refused(&mut session, |s| step(s, Step::RemovePart { tag: "-K9".into(), id: 9_000_091 }));
    // A row goes with its accessory, in one step: the accessory is not put under another part (roadmap 2.22).
    one_step(&mut session, "remove_device_part", |s| step(s, Step::RemovePart { tag: "-K1".into(), id: 9_000_091 })).unwrap();
    assert_eq!(session.prj.devices["-K1"].parts.iter().map(|r| r.id).collect::<Vec<_>>(), [9_000_090]);
    // An accessory that fits no part of the device says why and changes nothing.
    refused(&mut session, |s| step(s, Step::AddAccessory { tag: "-K1".into(), number: "NO-SUCH-PART".into() }));
}

#[test]
fn the_device_is_renamed_by_the_command_of_the_devices_plugin() {
    let mut session = session();
    let (_, id) = symbol_of(&session, "-K1");
    one_step(&mut session, "rename_symbol_device", |s| step(s, Step::RenameDevice { symbol: id, tag: "-K11".into() })).unwrap();
    assert!(session.prj.all_tags().contains(&"-K11".to_string()) && !session.prj.all_tags().contains(&"-K1".to_string()));
    refused(&mut session, |s| step(s, Step::RenameDevice { symbol: 999_999, tag: "-K12".into() }));
    let mut off = plugins();
    off.set_enabled("devices", false);
    let e = refused(&mut session, |s| properties_step(s, &off, &PartsDb::default(), Step::RenameDevice { symbol: id, tag: "-K12".into() }));
    assert!(e.contains("rename_symbol_device"), "{e}");
}

#[test]
fn a_function_definition_is_assigned_by_the_command_of_the_properties_plugin() {
    let mut session = session();
    let (_, id) = symbol_of(&session, "-K1");
    let before = project(&session);
    let e = refused(&mut session, |s| step(s, Step::FunctionDefinition { symbol: id, key: "no_such_definition".into() }));
    assert!(!e.is_empty());
    assert_eq!(project(&session), before);
    let mut off = plugins();
    off.set_enabled("properties", false);
    refused(&mut session, |s| properties_step(s, &off, &PartsDb::default(), Step::FunctionDefinition { symbol: id, key: "x".into() }));
}

#[test]
fn typing_is_one_undo_step_when_it_ends_and_a_click_commits_it_first() {
    let mut session = session();
    let page = PageRef::of(&session.prj, 1);
    let (before, rev) = (project(&session), session.history.rev);
    for text in ["P", "Po", "Power"] {
        open_edit(&mut session, Open::PageDescription { page, text: text.into() }).unwrap();
    }
    assert_eq!(session.history.rev, rev, "nothing committed while typing");
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.prj.pages[1].description, "Power");
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    // The same text again opens nothing.
    open_edit(&mut session, Open::PageDescription { page, text: "Power".into() }).unwrap();
    assert!(!session.has_open_ops());
    // Typing, then a click: the typing is a step of its own.
    open_edit(&mut session, Open::PageDescription { page, text: "Power supply".into() }).unwrap();
    let (page, wires) = cable_wires(&session);
    let rev = session.history.rev;
    step(&mut session, Step::LeaveCable { page, wires }).unwrap();
    assert_eq!(session.history.rev, rev + 2);
}

#[test]
fn a_page_symbol_or_wire_that_is_gone_refuses_the_edit() {
    let mut session = session();
    let (page, wires) = cable_wires(&session);
    let (spage, sid) = symbol_of(&session, "-K1");
    let w = find_wire(&session, page, wires[0]);
    let (wf, sf) = (WireFields::of(w), SymbolFields::of(find_symbol(&session, spage, sid)));
    for open in [
        Open::PageDescription { page: GONE, text: "x".into() },
        Open::FunctionText { page: spage, symbols: vec![sid, 999_999], text: "x".into() },
        Open::Mirror { page: spage, symbols: vec![999_999], mirror: true },
        Open::Wires { page, wires: vec![wires[0], 999_999], color: Some("RD".into()), cross_section: None, wire_type: None, class: None },
        Open::Wire { page, wire: 999_999, before: Box::new(wf.clone()), after: Box::new(wf.clone()) },
        Open::WireNumber { wires: vec![(page, wires[0]), (page, 999_999)], number: "7".into() },
        Open::Symbol { page: spage, symbol: 999_999, before: Box::new(sf.clone()), after: Box::new(sf.clone()) },
        Open::Orient { page: spage, symbol: 999_999, mirror: true },
        Open::Scale { page: spage, symbol: 999_999, factor: 2.0 },
        Open::TerminalKey { page: spage, tag: String::new(), symbol: 999_999, key: "1".into() },
        Open::TerminalLevel { page: spage, tag: String::new(), symbol: 999_999, level: 2 },
        Open::DeviceBox { page: GONE, id: 1, edit: BoxEdit::Role(DeviceBoxRole::Device) },
        Open::PointBox { page: GONE, id: 1, device_box: 2 },
    ] {
        refused(&mut session, |s| open_edit(s, open));
    }
}

#[test]
fn a_field_that_changed_since_it_was_drawn_is_refused() {
    let mut session = session();
    let (page, wires) = cable_wires(&session);
    let (spage, sid) = symbol_of(&session, "-K1");
    let wf = WireFields::of(find_wire(&session, page, wires[0]));
    let mut after = wf.clone();
    after.color = "RD".into();
    let mut stale = wf.clone();
    stale.wire_type = "not what the wire has".into();
    let e = refused(&mut session, |s| open_edit(s, Open::Wire { page, wire: wires[0], before: Box::new(stale), after: Box::new(after.clone()) }));
    assert_eq!(e, changed());
    open_edit(&mut session, Open::Wire { page, wire: wires[0], before: Box::new(wf), after: Box::new(after) }).unwrap();
    assert_eq!(find_wire(&session, page, wires[0]).color, "RD");
    session.commit(true);

    let sf = SymbolFields::of(find_symbol(&session, spage, sid));
    let mut typed = sf.clone();
    typed.function_text = "Main contactor".into();
    let mut stale = sf.clone();
    stale.label = "elsewhere".into();
    refused(&mut session, |s| open_edit(s, Open::Symbol { page: spage, symbol: sid, before: Box::new(stale), after: Box::new(typed.clone()) }));
    open_edit(&mut session, Open::Symbol { page: spage, symbol: sid, before: Box::new(sf), after: Box::new(typed) }).unwrap();
    assert_eq!(find_symbol(&session, spage, sid).function_text, "Main contactor");
    session.commit(true);

    let data = session.prj.devices.get("-K1").cloned().unwrap_or_default();
    let mut after = data.clone();
    after.description = "Contactor".into();
    let mut stale = data.clone();
    stale.description = "other".into();
    refused(&mut session, |s| open_edit(s, Open::DeviceData { tag: "-K1".into(), before: Box::new(stale), after: Box::new(after.clone()) }));
    open_edit(&mut session, Open::DeviceData { tag: "-K1".into(), before: Box::new(data), after: Box::new(after) }).unwrap();
    assert_eq!(session.prj.devices["-K1"].description, "Contactor");
}

#[test]
fn a_number_that_is_not_a_number_equals_itself() {
    let mut w = Wire { core_offset: Some(openecraft_core::geom::p(f32::NAN, 1.0)), ..Default::default() };
    w.labels.push(WireLabel { along: f32::NAN, ..Default::default() });
    let fields = WireFields::of(&w);
    assert!(fields.same(&WireFields::of(&w)));
    let mut other = fields.clone();
    other.labels[0].along = 0.5;
    assert!(!fields.same(&other));
    let s = SymbolInst { pin_label: Some(PinLabel { offset: openecraft_core::geom::p(f32::NAN, 0.0), anchor: openecraft_core::symbols::Anchor::Left }), ..Default::default() };
    assert!(SymbolFields::of(&s).same(&SymbolFields::of(&s.clone())));
}

#[test]
fn the_open_edits_of_a_frame_apply_one_by_one_and_the_refused_one_is_reported() {
    let mut session = session();
    let page = PageRef::of(&session.prj, 1);
    let rev = session.history.rev;
    let edits = Edits {
        opens: vec![Open::PageDescription { page: GONE, text: "x".into() }, Open::PageDescription { page, text: "Motor".into() }, Open::Scale { page, symbol: 999_999, factor: 2.0 }],
        steps: vec![Step::ResetCoreLabels { page, wire: 999_999 }, Step::Harness { ends: vec![("-K1:1".into(), "-X1:1".into())], tag: String::new() }],
    };
    let done = apply(&mut session, &plugins(), &PartsDb::default(), edits);
    assert_eq!(done.errors.len(), 2, "{:?}", done.errors);
    assert_eq!(done.notices.len(), 1);
    assert_eq!(session.prj.pages[1].description, "Motor");
    // The typing was committed by the click after it, as a step of its own.
    assert_eq!(session.history.rev, rev + 1);
}

/// Opens `open`, commits it and checks that it made one undo step that takes the project back exactly.
fn one_open(session: &mut Session, open: Open) {
    let (before, rev) = (project(session), session.history.rev);
    let name = format!("{open:?}");
    open_edit(session, open).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(session.has_open_ops(), "{name}");
    assert!(session.commit(true), "{name}");
    assert_eq!(session.history.rev, rev + 1, "{name}");
    let after = project(session);
    assert_ne!(after, before, "{name}");
    session.undo();
    assert_eq!(project(session), before, "{name}");
    session.redo();
    assert_eq!(project(session), after, "{name}");
}

#[test]
fn every_kind_of_open_edit_is_one_step_with_exact_undo_and_redo() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.harnesses.push(Harness { tag: "-WH1".into(), ..Default::default() });
    let mut session = Session::new(prj, None);
    let (page, wires) = cable_wires(&session);
    let (spage, sid) = symbol_of(&session, "-K1");
    let on_page: Vec<u64> = session.prj.pages[spage.index].symbols.iter().filter(|s| !s.tag.is_empty()).map(|s| s.id).take(2).collect();
    one_open(&mut session, Open::FunctionText { page: spage, symbols: on_page.clone(), text: "Both".into() });
    one_open(&mut session, Open::Mirror { page: spage, symbols: on_page, mirror: true });
    one_open(&mut session, Open::Wires { page, wires: wires.clone(), color: Some("RD".into()), cross_section: Some("2.5 mm²".into()), wire_type: Some("H07".into()), class: Some("Safety".into()) });
    let wf = WireFields::of(find_wire(&session, page, wires[0]));
    let after = WireFields { hide_labels: true, explicit_junctions: Some(true), core_offset: Some(openecraft_core::geom::p(1.0, 1.0)), labels: vec![WireLabel::default()], ..wf.clone() };
    one_open(&mut session, Open::Wire { page, wire: wires[0], before: Box::new(wf), after: Box::new(after) });
    one_open(&mut session, Open::WireNumber { wires: vec![(page, wires[0])], number: "77".into() });
    assert!(session.prj.pages[page.index].conn_defs.iter().any(|c| c.line == wires[0] && c.number == "77" && c.fixes_number()), "on a point placed for it");
    one_open(&mut session, Open::ConnectionHarness { a: "-K1:1".into(), b: "-X1:1".into(), tag: "-WH1".into() });
    let sf = SymbolFields::of(find_symbol(&session, spage, sid));
    one_open(&mut session, Open::Symbol { page: spage, symbol: sid, before: Box::new(sf.clone()), after: Box::new(SymbolFields { function_text: "Contactor".into(), pin_label: Some(PinLabel { offset: openecraft_core::geom::p(1.0, 2.0), anchor: openecraft_core::symbols::Anchor::Left }), ..sf }) });
    let flipped = !find_symbol(&session, spage, sid).mirror;
    one_open(&mut session, Open::Orient { page: spage, symbol: sid, mirror: flipped });
    let (tpage, term) = session.prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == "-X1" && s.label == "1").map(|s| (PageRef { index: i, id: pg.id }, s.id))).unwrap();
    one_open(&mut session, Open::TerminalKey { page: tpage, symbol: term, tag: "-X1".into(), key: "7".into() });
    one_open(&mut session, Open::Property { object: properties::Object::Device("-K1".into()), key: "device.board_overview".into(), value: "Show".into() });
    // The menu of a row sets the value for the whole project: a device without its own shows it.
    one_open(&mut session, Open::ProjectValue { key: "device.board_overview".into(), value: "Show".into() });
    assert_eq!(properties::get_origin(&session.prj, &properties::Object::Device("-X1".into()), "device.board_overview"), ("Show".to_string(), properties::Origin::Project));
    let data = session.prj.devices.get("-K1").cloned().unwrap_or_default();
    one_open(&mut session, Open::DeviceData { tag: "-K1".into(), before: Box::new(data.clone()), after: Box::new(DeviceData { description: "Main".into(), ..data }) });
    refused(&mut session, |s| open_edit(s, Open::Freeze { object: properties::Object::Device("-K1".into()), key: "device.board_overview".into() }));
}

#[test]
fn a_device_box_is_edited_by_id_in_open_edits() {
    let mut session = session();
    let page = 2;
    let name = openecraft_core::structure::page_full_name(&session.prj.pages[page]);
    let answer = run_named(&mut session, &plugins(), "add_device_box", serde_json::json!({ "page": name, "x": 100.0, "y": 100.0, "width": 40.0, "height": 30.0, "tag": "-A9" })).unwrap();
    let (page, id) = (PageRef::of(&session.prj, page), answer["id"].as_u64().unwrap());
    let r = device_boxes::rect(&session.prj, session.prj.pages[page.index].symbols.iter().find(|s| s.id == id).unwrap()).unwrap();
    one_open(&mut session, Open::DeviceBox { page, id, edit: BoxEdit::Resize(R::from_points(r.min, r.min + openecraft_core::geom::p(60.0, 30.0))) });
    refused(&mut session, |s| open_edit(s, Open::DeviceBox { page, id: 999_999, edit: BoxEdit::Resize(r) }));
}

#[test]
fn a_refused_change_of_a_device_box_reaches_the_messages_and_changes_nothing() {
    let mut session = session();
    let index = 2;
    let name = openecraft_core::structure::page_full_name(&session.prj.pages[index]);
    let answer = run_named(&mut session, &plugins(), "add_device_box", serde_json::json!({ "page": name, "x": 100.0, "y": 100.0, "width": 40.0, "height": 30.0, "tag": "-A9" })).unwrap();
    let (page, id) = (PageRef::of(&session.prj, index), answer["id"].as_u64().unwrap());
    // The box without a tag cannot extend or show a device, and a box that is no pin view shows no pins.
    one_open(&mut session, Open::DeviceBox { page, id, edit: BoxEdit::Tag(String::new()) });
    let (before, rev) = (project(&session), session.history.rev);
    let done = apply(
        &mut session,
        &plugins(),
        &PartsDb::default(),
        Edits {
            opens: vec![
                Open::DeviceBox { page, id, edit: BoxEdit::Role(DeviceBoxRole::View) },
                Open::DeviceBox { page, id, edit: BoxEdit::Pins(vec!["1".into()]) },
            ],
            steps: Vec::new(),
        },
    );
    assert_eq!(done.errors.len(), 2, "{:?}", done.errors);
    assert!(done.errors[0].contains("needs the tag"), "{:?}", done.errors);
    assert!(done.errors[1].contains("No pin view"), "{:?}", done.errors);
    assert!(!session.has_open_ops());
    assert_eq!((project(&session), session.history.rev), (before, rev));
}

/// A function of the project with a function definition besides its own that fits it.
fn symbol_with_another_definition(session: &Session) -> (PageRef, u64, String) {
    for (index, pg) in session.prj.pages.iter().enumerate() {
        for s in &pg.symbols {
            let current = openecraft_core::functions::of_symbol(&session.prj, s).map(|d| d.key.clone()).unwrap_or_default();
            if let Some(d) = openecraft_core::functions::fitting(&session.prj, s).into_iter().find(|d| d.key != current) {
                return (PageRef { index, id: pg.id }, s.id, d.key.clone());
            }
        }
    }
    panic!("no symbol of the demo has another fitting function definition");
}

#[test]
fn a_function_definition_is_picked_by_the_command_and_is_one_step() {
    let mut session = session();
    let (page, id, key) = symbol_with_another_definition(&session);
    one_step(&mut session, "assign_function_definition", |s| step(s, Step::FunctionDefinition { symbol: id, key: key.clone() })).unwrap();
    assert_eq!(openecraft_core::functions::of_symbol(&session.prj, find_symbol(&session, page, id)).unwrap().key, key);
}

/// The demo with a part on -K1 that gives its pins other designations.
fn project_with_a_main_part(db: &PartsDb) -> Project {
    let prj = project(&session());
    let main = db
        .iter()
        .filter(|p| !p.accessory && !p.functions.is_empty())
        .find(|p| {
            let mut trial = prj.clone();
            trial.devices.entry("-K1".into()).or_default().parts = vec![PartRef { number: p.number.clone(), count: 1, total: false, ..Default::default() }];
            parts::apply_designations(&mut trial, Some(db), "-K1") > 0
        })
        .expect("a part that renames the pins of -K1")
        .number
        .clone();
    let mut prj = prj;
    prj.devices.entry("-K1".into()).or_default().parts = vec![PartRef { number: main, count: 1, total: false, ..Default::default() }];
    prj
}

#[test]
fn designations_come_from_the_parts_of_the_device_in_one_step() {
    let db = PartsDb::new(parts::bundled::default_parts());
    let mut session = Session::new(project_with_a_main_part(&db), None);
    one_step(&mut session, "apply_part_designations", |s| properties_step(s, &plugins(), &db, Step::ApplyDesignations { tag: "-K1".into() })).unwrap();
}

#[test]
fn an_accessory_that_fits_the_part_is_added_in_one_step() {
    let db = PartsDb::new(parts::bundled::default_parts());
    let prj = project(&session());
    // A part of the database with an accessory that fits it.
    let (main, number) = db
        .iter()
        .filter(|p| !p.accessory)
        .find_map(|p| {
            let mut trial = prj.clone();
            trial.devices.entry("-K1".into()).or_default().parts = vec![PartRef { number: p.number.clone(), count: 1, total: false, ..Default::default() }];
            parts::accessory_choices(&trial, Some(&db), "-K1").into_iter().next().map(|(a, _)| (p.number.clone(), a.number.clone()))
        })
        .expect("a part of the bundled database with an accessory");
    let mut prj = prj;
    prj.devices.entry("-K1".into()).or_default().parts = vec![PartRef { number: main, count: 1, total: false, ..Default::default() }];
    let mut session = Session::new(prj, None);
    one_step(&mut session, "add_device_accessory", |s| properties_step(s, &plugins(), &db, Step::AddAccessory { tag: "-K1".into(), number: number.clone() })).unwrap();
    assert!(session.prj.devices["-K1"].parts.iter().any(|p| p.number == number));
}

#[test]
fn pages_are_addressed_by_position_so_a_repeated_page_id_edits_the_page_that_was_drawn() {
    let mut prj = openecraft_core::sample::demo_project();
    // Old files repeat page ids (0 in all of them).
    for pg in &mut prj.pages {
        pg.id = 0;
    }
    let mut session = Session::new(prj, None);
    let second = PageRef { index: 1, id: 0 };
    let first_text = session.prj.pages[0].description.clone();
    open_edit(&mut session, Open::PageDescription { page: second, text: "Second".into() }).unwrap();
    assert!(session.commit(true));
    assert_eq!(session.prj.pages[1].description, "Second");
    assert_eq!(session.prj.pages[0].description, first_text);
    // A position whose page has another id is refused, never moved to the first page of that id.
    let e = refused(&mut session, |s| open_edit(s, Open::PageDescription { page: PageRef { index: 1, id: 7 }, text: "x".into() }));
    assert!(!e.is_empty());
    // The wires of a connection are numbered on their own pages.
    let at = session.prj.pages.iter().position(|pg| pg.wires.len() > 1).unwrap();
    let wire = session.prj.pages[at].wires[1].id;
    one_open(&mut session, Open::WireNumber { wires: vec![(PageRef { index: at, id: 0 }, wire)], number: "88".into() });
    assert!(session.prj.pages[at].conn_defs.iter().any(|c| c.line == wire && c.number == "88" && c.fixes_number()));
    assert!(session.prj.pages.iter().enumerate().all(|(i, pg)| i == at || pg.conn_defs.iter().all(|c| c.number != "88")));
}

#[test]
fn a_terminal_is_edited_on_the_page_and_the_strip_it_was_drawn_with() {
    let mut session = session();
    let (page, term) = session
        .prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == "-X1" && s.label == "1").map(|s| (PageRef { index: i, id: pg.id }, s.id)))
        .unwrap();
    refused(&mut session, |s| open_edit(s, Open::TerminalKey { page, symbol: term, tag: "-X9".into(), key: "7".into() }));
    refused(&mut session, |s| open_edit(s, Open::TerminalLevel { page, symbol: term, tag: "-X9".into(), level: 2 }));
    refused(&mut session, |s| open_edit(s, Open::TerminalKey { page: GONE, symbol: term, tag: "-X1".into(), key: "7".into() }));
}


#[test]
fn an_edit_of_several_wires_changes_only_the_field_edited() {
    let mut session = session();
    let (page, wires) = cable_wires(&session);
    let pi = page.index;
    for (w, class) in wires.iter().take(2).zip(["Safety", "Analog"]) {
        let at = session.prj.pages[pi].wires.iter().position(|x| x.id == *w).unwrap();
        session.prj.test_edit().pages[pi].wires[at].class = class.into();
    }
    session.commit(true);
    let two = wires[..2].to_vec();
    one_open(&mut session, Open::Wires { page, wires: two.clone(), color: Some("RD".into()), cross_section: None, wire_type: None, class: None });
    let classes: Vec<&str> = two.iter().map(|&w| find_wire(&session, page, w).class.as_str()).collect();
    assert_eq!(classes, ["Safety", "Analog"], "each wire keeps its class");
    assert!(two.iter().all(|&w| find_wire(&session, page, w).color == "RD"));
}

#[test]
fn fields_of_a_further_placement_are_shown_and_written_at_its_function() {
    let mut prj = openecraft_core::sample::demo_project();
    let at = prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    let function = prj.pages[at].symbols.iter().find(|s| s.tag == "-K1").unwrap().id;
    let (page_id, id) = (prj.new_id(), prj.new_id());
    let mut overview = Page::new(page_id, "77", "Overview", PageKind::Schematic);
    overview.symbols.push(SymbolInst { id, sym: "sl_contactor".into(), tag: "-K1".into(), function, ..Default::default() });
    prj.pages.push(overview);
    let mut session = Session::new(prj, None);
    let page = PageRef { index: session.prj.pages.len() - 1, id: page_id };
    let of = |session: &Session, page: PageRef, id: u64| SymbolFields::shown(&session.prj, find_symbol(session, page, id));
    let before = of(&session, page, id);
    let after = SymbolFields { function_text: "Fan".into(), pin_label: Some(PinLabel { offset: openecraft_core::geom::p(1.0, 2.0), anchor: openecraft_core::symbols::Anchor::Left }), ..before.clone() };
    one_open(&mut session, Open::Symbol { page, symbol: id, before: Box::new(before), after: Box::new(after) });
    let home = PageRef { index: at, id: session.prj.pages[at].id };
    assert_eq!((find_symbol(&session, home, function).function_text.as_str(), find_symbol(&session, home, function).pin_label), ("Fan", None));
    assert!(find_symbol(&session, page, id).function_text.is_empty() && find_symbol(&session, page, id).pin_label.is_some());
    one_open(&mut session, Open::FunctionText { page, symbols: vec![id], text: "Pump".into() });
    assert_eq!(of(&session, page, id).function_text, "Pump");
}

#[test]
fn the_number_typed_at_a_placement_of_a_terminal_goes_to_the_terminal() {
    let mut prj = openecraft_core::sample::demo_project();
    let (at, terminal) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == "-X1" && s.label == "1").map(|s| (i, s.id))).unwrap();
    let (page_id, id) = (prj.new_id(), prj.new_id());
    let mut overview = Page::new(page_id, "77", "Overview", PageKind::Schematic);
    overview.symbols.push(SymbolInst { id, sym: "term".into(), tag: "-X1".into(), function: terminal, ..Default::default() });
    prj.pages.push(overview);
    let mut session = Session::new(prj, None);
    let page = PageRef { index: session.prj.pages.len() - 1, id: page_id };
    let home = PageRef { index: at, id: session.prj.pages[at].id };
    for (key, label, level) in [("93", "93", None), ("94@2", "94", Some(2))] {
        one_open(&mut session, Open::TerminalKey { page, symbol: id, tag: "-X1".into(), key: key.into() });
        let t = find_symbol(&session, home, terminal);
        assert_eq!((t.label.as_str(), t.own_level()), (label, level));
        assert!(find_symbol(&session, page, id).label.is_empty());
    }
}

#[test]
fn texts_go_to_the_symbol_of_the_page_where_an_id_is_there_twice() {
    let mut prj = openecraft_core::sample::demo_project();
    let (at, mut twin) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == "-K1").map(|s| (i, s.clone()))).unwrap();
    let id = twin.id;
    twin.set_tag("-K77");
    let page_id = prj.new_id();
    let mut second = Page::new(page_id, "77", "Copy", PageKind::Schematic);
    second.symbols.push(twin);
    prj.pages.push(second);
    let text = prj.pages[at].symbols.iter().find(|s| s.id == id).unwrap().function_text.clone();
    let page = PageRef { index: prj.pages.len() - 1, id: page_id };
    Open::FunctionText { page, symbols: vec![id], text: "Twin".into() }.write(&mut prj).unwrap();
    assert_eq!(prj.pages[page.index].symbols[0].function_text, "Twin");
    assert_eq!(prj.pages[at].symbols.iter().find(|s| s.id == id).unwrap().function_text, text);
}

#[test]
fn a_chosen_suggestion_sets_the_text_and_takes_its_new_translations_in_one_step() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.languages.targets = vec!["de".into(), "fr".into()];
    prj.languages.set("Main motor", "de", "Hauptmotor");
    let mut session = Session::new(prj, None);
    let (page, id) = symbol_of(&session, "-K1");
    let chosen = openecraft_core::translation::Suggestion {
        text: "Main motor".into(),
        translations: [("de".to_string(), "Motor".to_string()), ("fr".to_string(), "Moteur principal".to_string())].into(),
        system: true,
    };
    one_step(&mut session, "take_translation_suggestion", |s| step(s, Step::Suggestion { text: Open::FunctionText { page, symbols: vec![id], text: "Main motor".into() }, chosen: chosen.clone() })).unwrap();
    let langs = &session.prj.languages;
    assert_eq!((langs.lookup("Main motor", "de"), langs.lookup("Main motor", "fr")), (Some("Hauptmotor"), Some("Moteur principal")), "the project's own stays");
    assert_eq!(SymbolFields::shown(&session.prj, find_symbol(&session, page, id)).function_text, "Main motor");
    refused(&mut session, |s| step(s, Step::Suggestion { text: Open::FunctionText { page: GONE, symbols: vec![id], text: "x".into() }, chosen }));
}
