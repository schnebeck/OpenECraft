use super::*;
use openecraft_core::structure::notation::Notation;
// uses of the module

#[test]
fn device_tag_field_applies_a_complete_tag_once() {
    let here = Dt { function: "A1".into(), ..Default::default() };
    // Typed relative to the page: the page structure completes it.
    assert_eq!(tag_edit("-K2", "=A1-K1", &here, false), TagEdit::Move("=A1-K2".into()));
    assert_eq!(tag_edit(" -K2 ", "=A1-K1", &here, false), TagEdit::Move("=A1-K2".into()));
    // The same device, Esc and an empty field change nothing.
    assert_eq!(tag_edit("-K1", "=A1-K1", &here, false), TagEdit::Keep);
    assert_eq!(tag_edit("-K2", "=A1-K1", &here, true), TagEdit::Keep);
    assert_eq!(tag_edit("", "=A1-K1", &here, false), TagEdit::Keep);
    assert_eq!(tag_edit("  ", "", &here, false), TagEdit::Keep);
    // Another structure typed in full is kept.
    assert_eq!(tag_edit("=B2-K1", "=A1-K1", &here, false), TagEdit::Move("=B2-K1".into()));
}

#[test]
fn device_tag_note_warns_of_an_empty_tag() {
    let here = Dt::default();
    let idx = Index::default();
    let n = Notation::default();
    assert!(tag_note_of(&n, "", "-K1", &here, &idx).is_some_and(|(_, error)| error));
    assert!(tag_note_of(&n, "-K1", "-K1", &here, &idx).is_none());
    assert!(tag_note_of(&n, "-K9", "-K1", &here, &idx).is_some_and(|(_, error)| !error));
}

#[test]
fn device_tag_note_reads_and_shows_the_project_notation() {
    let here = Dt { function: "A1".into(), ..Default::default() };
    let mut n = Notation::default();
    n.set(openecraft_core::structure::Aspect::Function, Some("!"), None);
    // The stored tag in the notation of the project is the same device.
    assert!(tag_note_of(&n, "!A1-K1", "=A1-K1", &here, &Index::default()).is_none());
    let (note, _) = tag_note_of(&n, "!B2-K1", "=A1-K1", &here, &Index::default()).unwrap();
    assert!(note.contains("!B2-K1"), "{note}");
}

/// A stored tag holding a sign of the notation (an import) reads back as another tag:
/// leaving the field without typing keeps it.
#[test]
fn the_device_tag_as_shown_keeps_a_tag_holding_a_sign_of_the_notation() {
    let here = Dt::default();
    let mut n = Notation::default();
    n.set(openecraft_core::structure::Aspect::Location, Some("@"), None);
    assert_eq!(n.read(&n.show("-K@1")), "-K+1");
    assert_eq!(typed_tag_edit(&n, "-K@1", "-K@1", &here, false), TagEdit::Keep);
    assert!(tag_note_of(&n, "-K@1", "-K@1", &here, &Index::default()).is_none());
    // Typed in the notation, it is read back.
    assert_eq!(typed_tag_edit(&n, "@CAB1-K2", "-K@1", &here, false), TagEdit::Move("+CAB1-K2".into()));
}

#[test]
fn connection_point_fields_fit_their_designations() {
    // One connection point (a device connection point): as wide as the other fields,
    // wider for a longer designation (padding 6: 12 points of frame, 2 for the cursor).
    assert_eq!(pin_column_widths(&[40.0], 6.0, 60.0), [120.0]);
    assert_eq!(pin_column_widths(&[150.0], 6.0, 60.0), [164.0]);
    // Several: short pins keep the narrow fields of the rows of four, longer ones
    // grow with their text up to a quarter of the row, never below two characters.
    assert_eq!(pin_column_widths(&[12.0, 45.0, 300.0], 6.0, 100.0), [32.0, 59.0, 100.0]);
    assert_eq!(pin_column_widths(&[45.0, 8.0], 6.0, 20.0), [32.0, 32.0]);
    // A larger padding (tablet mode) widens the fields by its frame.
    assert_eq!(pin_column_widths(&[45.0, 8.0], 12.0, 100.0), [71.0, 44.0]);
}

#[test]
fn connection_point_fields_line_up_in_columns() {
    // `1, 2, X2:15, 4 / 5, X4.24V, 7, 8`: one width per column, the widest of it.
    let widths = pin_column_widths(&[8.0, 8.0, 40.0, 8.0, 8.0, 50.0, 8.0, 8.0, 30.0], 6.0, 100.0);
    assert_eq!(widths, [44.0, 64.0, 54.0, 32.0]);
}

#[test]
fn a_long_designation_gets_a_field_wide_enough() {
    // `X4.24V` in the editor's body font is wider than the old fixed 32 points; its
    // text area (the field less the frame of the button padding on both sides) holds
    // it with the editor's spacing and with the larger one of tablet mode.
    let ctx = egui::Context::default();
    openecraft_shell::style::apply(&ctx);
    for tablet in [false, true] {
        openecraft_shell::style::density(&ctx, if tablet { openecraft_shell::style::Density::Touch } else { openecraft_shell::style::Density::Compact });
        let (mut width, mut padding) = (0.0, 0.0);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            width = ui.painter().layout_no_wrap("X4.24V".into(), font, egui::Color32::WHITE).size().x;
            padding = ui.spacing().button_padding.x;
        })
        .drop_without_applying_deltas();
        assert!(width > 20.0, "{width}");
        let fields = pin_column_widths(&[8.0, width], padding, 200.0);
        assert!(fields[1] - 2.0 * padding > width, "{tablet}: {fields:?} {width}");
        assert!(pin_column_widths(&[width], padding, 200.0)[0] >= 120.0);
    }
}

fn app() -> (App, egui::Context) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    app.set_workspace(crate::workspaces::Workspace::Schematic);
    (app, ctx)
}

/// One frame of the pane for the selection of the app.
fn draw(app: &mut App, ctx: &egui::Context) {
    // The pointer moves over the pane: a frame with input, as the user makes them.
    let events = vec![egui::Event::PointerMoved(egui::pos2(100., 100.))];
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500., 900.))), events, ..Default::default() }, |ui| {
        let idx = std::mem::take(&mut app.session.index);
        egui::ScrollArea::vertical().show(ui, |ui| app.properties(ui, &idx));
        app.session.index = idx;
    })
    .drop_without_applying_deltas();
}

/// The ids selected: the first symbol with the tag, the wires of the cable, ...
fn select(app: &mut App, ids: &[u64]) {
    app.editor.selection = ids.iter().copied().collect();
}

#[test]
fn showing_the_pane_writes_nothing() {
    let (mut app, ctx) = app();
    let prj = &app.session.prj;
    let page = prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == "-K1") && pg.wires.iter().any(|w| w.cable == "-W1")).unwrap_or(1);
    let symbols: Vec<u64> = prj.pages[page].symbols.iter().filter(|s| !s.tag.is_empty()).map(|s| s.id).collect();
    let wires: Vec<u64> = prj.pages[page].wires.iter().map(|w| w.id).collect();
    let cabled: Vec<u64> = prj.pages[page].wires.iter().filter(|w| !w.cable.is_empty()).map(|w| w.id).collect();
    let before = Project::clone(&app.session.prj);
    app.session.page = page;
    let mut selections: Vec<Vec<u64>> = vec![Vec::new(), cabled.clone(), wires.iter().copied().take(3).collect(), symbols.iter().copied().take(2).collect()];
    selections.extend(symbols.iter().map(|&id| vec![id]));
    selections.extend(wires.iter().take(8).map(|&id| vec![id]));
    for selection in selections {
        select(&mut app, &selection);
        for tab in [PropTab::Device, PropTab::Display, PropTab::Parts, PropTab::Properties, PropTab::Connections] {
            app.props_tab = tab;
            // Twice: the second frame sees what the first one left behind.
            draw(&mut app, &ctx);
            draw(&mut app, &ctx);
            assert!(!app.session.has_open_ops(), "{selection:?} {tab:?}");
        }
    }
    assert_eq!(Project::clone(&app.session.prj), before);
    assert!(!app.session.can_undo());
}

#[test]
fn showing_the_pane_writes_nothing_in_a_project_with_numbers_that_are_not_numbers() {
    let (mut app, ctx) = app();
    let mut prj = Project::clone(&app.session.prj);
    let page = 1;
    prj.pages[page].symbols[0].pos = openecraft_core::geom::p(f32::NAN, 0.0);
    let (wire, symbol) = (prj.pages[page].wires[0].id, prj.pages[page].symbols.iter().find(|s| !s.tag.is_empty()).unwrap().id);
    prj.pages[page].wires[0].core_offset = Some(openecraft_core::geom::p(f32::NAN, 1.0));
    app.session = crate::session::Session::new(prj, None);
    app.session.page = page;
    for id in [wire, symbol] {
        select(&mut app, &[id]);
        for tab in [PropTab::Device, PropTab::Properties] {
            app.props_tab = tab;
            draw(&mut app, &ctx);
            draw(&mut app, &ctx);
            assert!(!app.session.has_open_ops(), "{id} {tab:?}");
        }
    }
    assert!(!app.session.can_undo());
}

#[test]
fn the_pane_with_the_devices_and_properties_plugins_off_writes_nothing_and_draws() {
    let (mut app, ctx) = app();
    app.plugins.set_enabled("devices", false);
    app.plugins.set_enabled("properties", false);
    let prj = &app.session.prj;
    let (page, id) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.iter().find(|s| s.tag == "-K1").map(|s| (i, s.id))).unwrap();
    let before = Project::clone(prj);
    app.session.page = page;
    select(&mut app, &[id]);
    for tab in [PropTab::Device, PropTab::Properties] {
        app.props_tab = tab;
        draw(&mut app, &ctx);
        draw(&mut app, &ctx);
    }
    assert!(!app.session.has_open_ops() && !app.session.can_undo());
    assert_eq!(Project::clone(&app.session.prj), before);
}

#[test]
fn a_further_placement_is_listed_with_the_name_of_its_function() {
    let mut prj = Project::default();
    let mut page = Page::new(1, "1", "", PageKind::Schematic);
    page.symbols = vec![
        SymbolInst { id: 10, sym: "term".into(), tag: "-X1".into(), label: "7".into(), ..Default::default() },
        SymbolInst { id: 11, sym: "no".into(), tag: "-K1".into(), pins: vec!["13".into(), "14".into()], ..Default::default() },
        SymbolInst { id: 12, sym: "term".into(), tag: "-X1".into(), function: 10, ..Default::default() },
        SymbolInst { id: 13, sym: "no".into(), tag: "-K1".into(), function: 11, ..Default::default() },
        SymbolInst { id: 14, sym: "no".into(), tag: "-K1".into(), function: 11, pins: vec!["13".into()], ..Default::default() },
    ];
    prj.pages = vec![page];
    let names: Vec<String> = prj.pages[0].symbols.iter().map(|s| function_name(&prj, s)).collect();
    assert_eq!(names, ["7", "13-14", "7", "13-14", "13"]);
}

#[test]
#[allow(deprecated)]
fn the_number_says_where_it_comes_from() {
    use openecraft_core::geom::p;
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(200.0, 60.0), number: "7".into(), ..Default::default() });
    let unit = openecraft_core::netlist::Net { wires: vec![(0, 5)], ..Default::default() };
    assert_eq!(number_source(&prj, &unit).as_deref(), Some(tr("from the wire")));
    let mut cd = ConnDef { id: 9, pos: p(100.0, 60.0), number: "W7".into(), ..Default::default() };
    cd.bind(&prj.pages[0].wires);
    prj.pages[0].conn_defs.push(cd);
    assert_eq!(number_source(&prj, &unit), Some(tr_fmt!("from the definition point on page {}", prj.pages[0].name)));
    // A point placed for the number is the number itself.
    prj.pages[0].conn_defs[0].hidden = true;
    assert_eq!(number_source(&prj, &unit), None);
}

#[test]
fn the_values_of_points_placed_by_hand_say_where_they_come_from() {
    use openecraft_core::geom::p;
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(200.0, 60.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 6, a: p(200.0, 60.0), b: p(200.0, 120.0), ..Default::default() });
    let net = openecraft_core::netlist::Net { wires: vec![(0, 5), (0, 6)], ..Default::default() };
    for (id, pos, color, cable) in [(8, p(100.0, 60.0), "BU", "-W1"), (9, p(200.0, 100.0), "", "-W2")] {
        let mut cd = ConnDef { id, pos, color: color.into(), cable: cable.into(), ..Default::default() };
        cd.bind(&prj.pages[0].wires);
        prj.pages[0].conn_defs.push(cd);
    }
    let on_6 = point_values(&prj, &net, 6);
    assert_eq!((on_6.color.text.as_str(), on_6.cable.text.as_str()), ("BU", "-W2"), "the colour of the connection, the cable of the wire");
    let page = prj.pages[0].name.clone();
    assert_eq!(point_source(&prj, &net, on_6.color.source), Some(tr_fmt!("from the definition point on page {}", page)));
    assert_eq!(point_source(&prj, &net, on_6.cross_section.source), None);
}
