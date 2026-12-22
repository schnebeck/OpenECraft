use openecraft_core::ops::ClipExt;
use super::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::sample::demo_project;
use egui::{Event, Modifiers, RawInput};

#[test]
fn context_menu_stays_present_while_pressing_its_command() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor::default();
    let mut frame = |events: Vec<Event>, open: bool| {
        let mut response = false;
        let mut button = Rect::NOTHING;
        let mut clicked = false;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))), events, ..Default::default() };
        ctx.run_ui(input, |ui| {
            let out = ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
            response = out.response.is_some();
            if let Some(resp) = out.response {
                let mut popup = egui::Popup::context_menu(&resp);
                if open { popup = popup.open_memory(egui::SetOpenCommand::Bool(true)); }
                popup.show(|ui| {
                    let r = ui.button(tr("Rename cable…"));
                    button = r.rect;
                    if r.clicked() { clicked = true; ui.close(); }
                });
            }
        }).drop_without_applying_deltas();
        (response, button, clicked)
    };
    frame(vec![Event::PointerMoved(pos2(200., 200.))], true);
    let (_, bounds, _) = frame(vec![], false);
    assert!(bounds.is_finite());
    let at = bounds.center();
    frame(vec![Event::PointerMoved(at)], false);
    let (present, _, clicked) = frame(vec![button(at, true)], false);
    assert!(present, "the menu must still be drawn while its command is pressed");
    assert!(!clicked);
    assert!(frame(vec![button(at, false)], false).2, "releasing activates the menu command");
}

#[test]
fn cable_definition_labels_are_selectable_in_both_directions_and_orientations() {
    let mut prj = Project::default();
    prj.cables.push(Cable { id: 10, tag: "=A+CC-W1".into(), cores: "BN BU GNYE".into(), cable_type: "NYM-J".into(), cross_section: "1.5".into(), ..Default::default() });
    let ed = Editor { zoom: 8., ..Default::default() };
    for (a, b) in [(p(40., 60.), p(80., 60.)), (p(80., 60.), p(40., 60.)), (p(60., 40.), p(60., 80.)), (p(60., 80.), p(60., 40.))] {
        prj.pages[0].cable_defs = vec![CableDef { id: 30, a, b, cable: "=A+CC-W1".into(), shield: false, ..Default::default() }];
        let bounds = render::cable_def_text_bounds(&prj, &prj.pages[0], &prj.pages[0].cable_defs[0]);
        assert_eq!(bounds.len(), 3);
        for r in bounds { assert_eq!(ed.hit(&prj, 0, r.center()), Some(30)); }
        assert_eq!(ed.hit(&prj, 0, p(200., 200.)), None);
    }
}

#[test]
fn cable_definition_tool_reports_all_crossings_and_leaves_shortage_unassigned() {
    let mut prj = Project::default();
    for i in 0..5 {
        prj.pages[0].wires.push(Wire { id: 100 + i, a: p(40. + i as f32 * 8., 40.), b: p(40. + i as f32 * 8., 100.), ..Default::default() });
    }
    prj.cables.push(Cable { id: 90, tag: "-W1".into(), cores: "BN BK GY GNYE".into(), ..Default::default() });
    prj.fix_next_id();
    let wires = prj.pages[0].wires.clone();
    let mut ed = Editor { tool: Tool::CableDef, cable_target: "-W1".into(), pts: vec![p(36., 60.), p(76., 60.)], ..Default::default() };
    let mut out = CanvasOutput::default();
    ed.complete(&mut prj, 0, &mut out);
    assert!(out.open_properties);
    assert_eq!(prj.pages[0].wires, wires);
    let def = &prj.pages[0].cable_defs[0];
    assert_eq!(out.message, Some(cabledef::plan(&prj, 0, def.a, def.b, "-W1").summary()));
    assert_eq!(ed.selection, BTreeSet::from([def.id]));
}

#[test]
fn electrical_items_remain_selectable_inside_page_graphics() {
    use openecraft_core::{symbols::{Func, Prim}, symlib::UserSymbol};
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol {
        key: "user:frame".into(), func: Func::Graphic,
        prims: vec![Prim::Line { a: p(0., 0.), b: p(300., 200.), dashed: false }],
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:frame".into(), ..Default::default() });
    prj.pages[0].symbols.push(coil(2, p(100., 100.), "-K1"));
    prj.pages[0].wires.push(Wire { id: 3, a: p(80., 100.), b: p(80., 160.), ..Default::default() });
    prj.pages[0].junctions.push(Junction { id: 4, pos: p(80., 120.), ..Default::default() });
    let ed = Editor { zoom: 8., ..Default::default() };
    assert_eq!(ed.hit(&prj, 0, p(80., 145.)), Some(3), "wire inside the frame");
    assert_eq!(ed.hit(&prj, 0, p(80., 120.)), Some(4), "junction inside the frame");
    assert_eq!(ed.hit(&prj, 0, p(100., 100.)), Some(2), "device keeps priority");
    assert_eq!(ed.hit(&prj, 0, p(200., 150.)), Some(1), "artwork remains selectable");
}

#[test]
fn full_crosshair_spans_the_canvas_at_the_snapped_working_point() {
    let mut prj = Project::default();
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor {
        tool: Tool::Text,
        full_crosshair: true,
        show_grid: false,
        zoom: 1.0,
        offset: Vec2::ZERO,
        fit_pending: false,
        ..Default::default()
    };
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
    let mut canvas_rect = Rect::NOTHING;
    let input = RawInput {
        screen_rect: Some(screen),
        events: vec![Event::PointerMoved(pos2(101.0, 107.0))],
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        canvas_rect = ui.available_rect_before_wrap();
        ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
    });
    let guides: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke } if (stroke.width - 0.8).abs() < 0.01 => Some(*points),
            _ => None,
        })
        .collect();
    output.textures_delta.clear();
    let center = pos2(canvas_rect.min.x + 100.0, canvas_rect.min.y + 108.0);
    assert_eq!(
        guides,
        vec![
            [pos2(canvas_rect.left(), center.y), pos2(canvas_rect.right(), center.y)],
            [pos2(center.x, canvas_rect.top()), pos2(center.x, canvas_rect.bottom())],
        ]
    );
}

#[test]
fn select_tool_uses_a_crosshair_cursor_and_shows_full_guides() {
    let mut prj = Project::default();
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor {
        full_crosshair: true,
        show_grid: false,
        zoom: 1.0,
        offset: Vec2::ZERO,
        fit_pending: false,
        ..Default::default()
    };
    let ctx = egui::Context::default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
        events: vec![Event::PointerMoved(pos2(101.0, 107.0))],
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
    });
    let guides = output
        .shapes
        .iter()
        .filter(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if (stroke.width - 0.8).abs() < 0.01))
        .count();
    assert_eq!(guides, 2);
    assert_eq!(output.platform_output.cursor_icon, egui::CursorIcon::None);
    assert!(ed.snap_cache.is_none(), "idle selection should not rebuild page snap lines");
    output.textures_delta.clear();
}

#[test]
fn pointer_snapping_reuses_and_refreshes_cached_page_lines() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire {
        id: 1,
        a: p(0.0, 103.0),
        b: p(500.0, 103.0),
        ..Default::default()
    });
    let mut ed = Editor { grid: 4.0, ..Default::default() };
    assert_eq!(ed.snap_pointer(&prj, 0, 42, p(100.0, 102.0), None), p(100.0, 103.0));
    let xs = ed.snap_cache.as_ref().unwrap().lines.xs.as_ptr();
    assert_eq!(ed.snap_pointer(&prj, 0, 42, p(100.0, 102.0), None), p(100.0, 103.0));
    assert_eq!(ed.snap_cache.as_ref().unwrap().lines.xs.as_ptr(), xs);

    prj.pages[0].wires.push(Wire {
        id: 2,
        a: p(0.0, 206.0),
        b: p(500.0, 206.0),
        ..Default::default()
    });
    assert_eq!(ed.snap_pointer(&prj, 0, 42, p(100.0, 205.8), None), p(100.0, 206.0));
    assert_eq!(ed.snap_cache.as_ref().unwrap().wires, 2);
}

#[test]
fn full_crosshair_follows_a_connection_definition_point_on_a_wire() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire {
        id: 1,
        a: p(0.0, 103.0),
        b: p(500.0, 103.0),
        ..Default::default()
    });
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor {
        tool: Tool::ConnDef,
        full_crosshair: true,
        show_grid: false,
        grid: 4.0,
        zoom: 1.0,
        offset: Vec2::ZERO,
        fit_pending: false,
        ..Default::default()
    };
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
    let mut canvas_rect = Rect::NOTHING;
    let input = RawInput {
        screen_rect: Some(screen),
        events: vec![Event::PointerMoved(pos2(101.0, 107.0))],
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        canvas_rect = ui.available_rect_before_wrap();
        ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
    });
    let guides: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::LineSegment { points, stroke } if (stroke.width - 0.8).abs() < 0.01 => {
                Some(*points)
            }
            _ => None,
        })
        .collect();
    output.textures_delta.clear();
    let center = pos2(canvas_rect.min.x + 101.0, canvas_rect.min.y + 103.0);
    assert_eq!(
        guides,
        vec![
            [
                pos2(canvas_rect.left(), center.y),
                pos2(canvas_rect.right(), center.y)
            ],
            [
                pos2(center.x, canvas_rect.top()),
                pos2(center.x, canvas_rect.bottom())
            ],
        ]
    );
}

#[test]
fn a_window_over_the_canvas_hides_the_crosshair() {
    let mut prj = Project::default();
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor { tool: Tool::Text, full_crosshair: true, show_grid: false, zoom: 1.0, offset: Vec2::ZERO, fit_pending: false, ..Default::default() };
    let ctx = egui::Context::default();
    let title = String::from("covering");
    let mut run = |covered: bool| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            events: vec![Event::PointerMoved(pos2(101.0, 107.0))],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            if covered {
                egui::Window::new(title.as_str()).fixed_pos(pos2(40.0, 40.0)).fixed_size(vec2(200.0, 200.0)).show(ui.ctx(), |ui| {
                    ui.allocate_space(vec2(200.0, 200.0));
                });
            }
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
        });
        output.textures_delta.clear();
        let guides = output.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if (stroke.width - 0.8).abs() < 0.01)).count();
        (guides, output.platform_output.cursor_icon)
    };
    assert_eq!(run(false).0, 2);
    // egui hit-tests against the layers of the previous frame: the window counts from
    // its second frame on.
    run(true);
    let (guides, cursor) = run(true);
    assert_eq!(guides, 0, "no crosshair through the window");
    assert_ne!(cursor, egui::CursorIcon::None, "the window keeps the normal pointer");
    run(false);
    assert_eq!(run(false).0, 2);
}

/// Runs one editor frame on page `page` with the given input events.
fn frame(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, events: Vec<Event>) -> CanvasOutput {
    frame_with(ed, ctx, prj, page, events, Modifiers::default())
}

/// A frame with the modifier keys `modifiers` held.
fn frame_with(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, events: Vec<Event>, modifiers: Modifiers) -> CanvasOutput {
    let idx = Index::build(prj);
    let an = Analysis::build(prj);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))),
        events: std::iter::once(Event::ModifiersChanged(modifiers)).chain(events).collect(),
        ..Default::default()
    };
    let mut canvas = CanvasOutput::default();
    let mut out = ctx.run_ui(input, |ui| {
        canvas = ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, &idx, &an);
    });
    out.textures_delta.clear();
    canvas
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() }
}

fn secondary_button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers }
}

/// Replay a drag over the sheet using a local vendor sample without checking it into the repository.
#[test]
#[ignore = "requires OPENECRAFT_DRAG_EDZ pointing to a schematic part archive"]
fn drag_imported_edz_part_onto_sheet() {
    use openecraft_core::symlib::ema;
    let bytes = std::fs::read(std::env::var("OPENECRAFT_DRAG_EDZ").unwrap()).unwrap();
    let part = openecraft_edz::read(&bytes).unwrap().parts.remove(0);
    let variants: Vec<ema::Variant> = part.eplan_variants.iter().map(|v| serde::Deserialize::deserialize(v.as_ref()).unwrap()).collect();
    let mut prj = Project::new_default();
    ema::import_project(&mut prj, &variants);
    let (ctx, mut ed) = (egui::Context::default(), Editor::default());
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut paint = |events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))),
            events,
            ..Default::default()
        };
        let mut drop = None;
        let mut output = ctx.run_ui(input, |ui| drop = ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an).dropped_part);
        output.textures_delta.clear();
        drop
    };
    let start = pos2(240., 200.);
    paint(vec![Event::PointerMoved(start), button(start, true)]);
    egui::DragAndDrop::set_payload(&ctx, PartDrag { number: part.number.clone() });
    let now = std::time::Instant::now();
    for i in 1..=100 {
        assert!(paint(vec![Event::PointerMoved(start + vec2(i as f32, 0.))]).is_none());
    }
    println!("100 schematic pointer frames: {:?}", now.elapsed());
    let (number, at) = paint(vec![button(start + vec2(100., 0.), false)]).expect("part released over schematic");
    assert_eq!(number, part.number);
    let (key, pins) = ema::part_symbol(&mut prj, &part, None).expect("schematic representation");
    assert!(!pins.is_empty());
    assert!(ed.place_part_at(&mut prj, 0, key, pins, &number, at).placed.is_some());
}

#[test]
fn macro_insertion_waits_for_the_click() {
    let mut prj = demo_project();
    let page = 1;
    let sel: BTreeSet<u64> = prj.pages[page].symbols.iter().filter(|s| s.tag == "-K1").map(|s| s.id).collect();
    let clip = ops::copy(&prj.pages[page], &sel);
    let before = prj.pages[page].symbols.len();
    let ctx = egui::Context::default();
    let mut ed = Editor { insert: Some(clip), ..Default::default() };
    ed.set_tool(Tool::Insert);
    // Frames without a click keep the macro (regression: it was taken on the first frame).
    let at = pos2(600.0, 400.0);
    frame(&mut ed, &ctx, &mut prj, page, vec![]);
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(at)]);
    assert!(ed.insert.is_some());
    assert_eq!(prj.pages[page].symbols.len(), before);
    // A click inserts it once and returns to the select tool.
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![]);
    assert!(ed.insert.is_none());
    assert_eq!(ed.tool, Tool::Select);
    assert_eq!(prj.pages[page].symbols.len(), before + sel.len());
    assert_eq!(ed.selection.len(), sel.len());
}

#[test]
fn released_pages_are_not_edited() {
    let mut prj = demo_project();
    let page = 1;
    prj.pages[page].locked = true;
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ed.set_tool(Tool::Place("coil"));
    let before = prj.pages[page].symbols.len();
    let at = pos2(600.0, 400.0);
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(at)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert_eq!(prj.pages[page].symbols.len(), before);
    // Unlocked, the same click places the coil.
    prj.pages[page].locked = false;
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert_eq!(prj.pages[page].symbols.len(), before + 1);
}

#[test]
fn pages_locked_by_other_users_are_not_edited() {
    let mut prj = demo_project();
    let page = 1;
    let ctx = egui::Context::default();
    let mut ed = Editor { read_only: true, ..Editor::default() };
    ed.set_tool(Tool::Place("coil"));
    let before = prj.pages[page].symbols.len();
    let at = pos2(600.0, 400.0);
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(at)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert_eq!(prj.pages[page].symbols.len(), before);
    ed.read_only = false;
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert_eq!(prj.pages[page].symbols.len(), before + 1);
}

#[test]
fn review_tools_work_on_released_pages() {
    let mut prj = demo_project();
    let page = 1;
    prj.pages[page].locked = true;
    let ctx = egui::Context::default();
    let mut ed = Editor { read_only: true, ..Editor::default() };
    ed.set_tool(Tool::Comment);
    let at = pos2(600.0, 400.0);
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(at)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    let out = frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert!(matches!(out.review, Some(ReviewInput::Comment(_))));

    // Markup rectangles take two clicks.
    ed.set_tool(Tool::Markup(MarkupKind::Rect, Pen::Green));
    let b = pos2(700.0, 450.0);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(at, true)]);
    let out = frame(&mut ed, &ctx, &mut prj, page, vec![button(at, false)]);
    assert!(out.review.is_none());
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(b), button(b, true)]);
    let out = frame(&mut ed, &ctx, &mut prj, page, vec![button(b, false)]);
    match out.review {
        Some(ReviewInput::Markup(MarkupKind::Rect, Pen::Green, a, b)) => assert!(b.x > a.x && b.y > a.y),
        other => panic!("{other:?}"),
    }
}

const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1200.0, 800.0) };

/// Clicks at the page point `q`.
fn click(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, q: P) {
    let at = ed.w2s(SCREEN, q);
    frame(ed, ctx, prj, page, vec![Event::PointerMoved(at)]);
    frame(ed, ctx, prj, page, vec![button(at, true)]);
    frame(ed, ctx, prj, page, vec![button(at, false)]);
    // Moving away avoids double clicks with the next click.
    frame(ed, ctx, prj, page, vec![Event::PointerMoved(at + vec2(300.0, 0.0))]);
}

fn ready(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project) {
    frame(ed, ctx, prj, 0, vec![]);
    frame(ed, ctx, prj, 0, vec![]);
}

#[test]
fn dimension_tool_takes_three_clicks() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Dimension(DimKind::Horizontal));
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 48.0));
    assert!(prj.pages[0].graphics().dimensions().is_empty());
    click(&mut ed, &ctx, &mut prj, 0, p(60.0, 28.0));
    let d = &prj.pages[0].graphics().dimensions()[0];
    assert_eq!((d.a, d.b), (p(40.0, 40.0), p(80.0, 48.0)));
    assert!((d.offset - 12.0).abs() < 1e-4);
    assert_eq!(openecraft_core::graphics::dim_text(d), "40");
}

#[test]
fn cable_definition_tool_makes_a_new_cable_for_every_line() {
    let mut prj = Project::default();
    for (i, x) in [40.0, 48.0, 80.0, 88.0, 96.0].into_iter().enumerate() {
        prj.pages[0].wires.push(Wire { id: 100 + i as u64, a: p(x, 40.0), b: p(x, 100.0), ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::CableDef);
    click(&mut ed, &ctx, &mut prj, 0, p(36.0, 60.0));
    click(&mut ed, &ctx, &mut prj, 0, p(52.0, 60.0));
    assert_eq!(prj.cables.len(), 1);
    assert_eq!(prj.pages[0].cable_defs.len(), 1);
    assert!(prj.pages[0].wires[..2].iter().all(|w| w.cable == prj.cables[0].tag && !w.core.is_empty()));
    // The new cable has no free core left, so the tool stays for a new cable (#373).
    assert_eq!(ed.tool, Tool::CableDef);
    assert_eq!(ed.cable_target, "");
    click(&mut ed, &ctx, &mut prj, 0, p(76.0, 60.0));
    click(&mut ed, &ctx, &mut prj, 0, p(100.0, 60.0));
    assert_eq!(prj.cables.len(), 2);
    assert_ne!(prj.cables[0].tag, prj.cables[1].tag);
    let defs: Vec<&str> = prj.pages[0].cable_defs.iter().map(|d| d.cable.as_str()).collect();
    assert_eq!(defs, [prj.cables[0].tag.as_str(), prj.cables[1].tag.as_str()]);
    assert!(prj.pages[0].wires[2..].iter().all(|w| w.cable == prj.cables[1].tag && !w.core.is_empty()));
    assert!(cabledef::problems(&prj).is_empty(), "{:?}", cabledef::problems(&prj));
}

#[test]
fn cable_definition_tool_continues_a_cable_with_free_cores() {
    let mut prj = Project::default();
    for (i, x) in [40.0, 48.0, 80.0, 88.0].into_iter().enumerate() {
        prj.pages[0].wires.push(Wire { id: 100 + i as u64, a: p(x, 40.0), b: p(x, 100.0), ..Default::default() });
    }
    prj.cables.push(Cable { id: 90, tag: "-W1".into(), cores: "1 2 3".into(), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::CableDef);
    ed.cable_target = "-W1".into();
    click(&mut ed, &ctx, &mut prj, 0, p(36.0, 60.0));
    click(&mut ed, &ctx, &mut prj, 0, p(52.0, 60.0));
    // Core 3 is free: the next line extends the same cable.
    assert_eq!(ed.cable_target, "-W1");
    assert!(ed.hint().contains("-W1"), "{}", ed.hint());
    click(&mut ed, &ctx, &mut prj, 0, p(76.0, 60.0));
    click(&mut ed, &ctx, &mut prj, 0, p(84.0, 60.0));
    assert_eq!(prj.cables.len(), 1);
    assert_eq!(prj.pages[0].wires[2].core, "3");
    // All cores are used now: the line after it makes a new cable.
    assert_eq!(ed.cable_target, "");
}

#[test]
fn polygon_ends_with_enter() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Polygon);
    for q in [p(40.0, 40.0), p(80.0, 40.0), p(60.0, 80.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    let enter = Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![enter]);
    let s = &prj.pages[0].graphics().shapes()[0];
    assert_eq!((s.kind, s.pts.len()), (ShapeKind::Polygon, 3));
}

#[test]
fn the_sector_tool_draws_a_pie_from_its_centre_start_and_end() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Sector);
    for q in [p(60.0, 60.0), p(80.0, 60.0), p(60.0, 40.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    let s = &prj.pages[0].graphics().shapes()[0];
    assert_eq!((s.kind, s.pie, s.a, s.b), (ShapeKind::Arc, true, p(60.0, 60.0), p(80.0, 60.0)));
    assert!((s.sweep - 90.0).abs() < 0.01, "{}", s.sweep);
}

#[test]
fn tag_block_is_dragged_into_place() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), pos: p(100.0, 100.0), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let def = prj.symbol("coil").unwrap();
    let block = render::tag_block_bounds(&prj, &Index::build(&prj), 0, &def, &prj.pages[0].symbols[0]).unwrap();
    let from = ed.w2s(SCREEN, block.center());
    let to = ed.w2s(SCREEN, block.center() + p(-20.0, 10.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let s = &prj.pages[0].symbols[0];
    assert_eq!(s.pos, p(100.0, 100.0), "the symbol stays");
    let o = s.tag_offset.expect("tag placed");
    let expect = block.min - s.pos + p(-20.0, 10.0);
    assert!(o.dist(expect) < 0.6, "{o:?} {expect:?}");
}

#[test]
fn contact_image_is_dragged_into_place() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), pos: p(100.0, 100.0), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: "no".into(), pos: p(300.0, 60.0), tag: "-K1".into(), pins: vec!["13".into(), "14".into()], ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let def = prj.symbol("coil").unwrap();
    let image = render::contact_image(&prj, &Index::build(&prj), 0, &def, &prj.pages[0].symbols[0]).unwrap();
    let grab = image.row_at(0) + p(1.0, 0.0);
    let (from, to) = (ed.w2s(SCREEN, grab), ed.w2s(SCREEN, grab + p(-40.0, 20.0)));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let s = &prj.pages[0].symbols[0];
    assert_eq!((s.pos, s.tag_offset), (p(100.0, 100.0), None), "the symbol and its tag stay");
    let o = s.contact_image_offset.expect("contact image placed");
    let expect = image.origin - s.pos + p(-40.0, 20.0);
    assert!(o.dist(expect) < 0.6, "{o:?} {expect:?}");
}

#[test]
fn connection_point_designation_is_dragged_into_place() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), pos: p(100.0, 100.0), rot: 1, tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    prj.fix_next_id();
    let before = prj.pages[0].symbols[0].clone();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let def = prj.symbol("coil").unwrap();
    let label = render::pin_label_places(&prj, &Index::build(&prj), 0, &def, &prj.pages[0].symbols[0])[1].clone();
    let from = ed.w2s(SCREEN, label.bounds.center());
    let to = ed.w2s(SCREEN, label.bounds.center() + p(3.0, -2.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let s = &prj.pages[0].symbols[0];
    assert_eq!((s.pos, &s.pins, s.tag_offset), (before.pos, &before.pins, None), "symbol, designations and tag stay");
    assert!(s.pin_placement(0).is_auto());
    let placed = s.pin_placement(1);
    assert_eq!(placed.side, Some(label.side), "the side it had");
    // Stored in the symbol's orientation: the quarter turn maps it back to the drag.
    assert!((placed.offset - label.shift).transform(1, false).dist(p(3.0, -2.0)) < 0.6, "{placed:?}");
    let moved = render::pin_label_places(&prj, &Index::build(&prj), 0, &def, s)[1].clone();
    assert!((moved.pos - label.pos).dist(p(3.0, -2.0)) < 0.6);
}

#[test]
fn designation_of_poles_on_one_point_is_dragged_together() {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    let (top, bottom) = (p(0.0, -4.0), p(0.0, 4.0));
    prj.symbols.push(UserSymbol {
        key: "user:poles".into(),
        prims: vec![openecraft_core::symbols::Prim::Line { a: top, b: bottom, dashed: false }],
        pins: [top, bottom, top, bottom, top, bottom].iter().enumerate().map(|(i, q)| UserPin { pos: *q, label: (i + 1).to_string(), internal: false }).collect(),
        ..Default::default()
    });
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "user:poles".into(), pos: p(100.0, 100.0), tag: "-Q1".into(), pins: (1..=6).map(|i| i.to_string()).collect(), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let def = prj.symbol("user:poles").unwrap();
    let idx = Index::build(&prj);
    // Every pin of the point leads to the one place drawn for it.
    let head = render::stack_head(&def, &prj.pages[0].symbols[0], 5);
    let label = render::pin_label_places(&prj, &idx, 0, &def, &prj.pages[0].symbols[0]).into_iter().find(|l| l.pin == head).unwrap();
    assert_eq!((label.pin, label.text.as_str()), (1, "2/4/6"));
    let from = ed.w2s(SCREEN, label.bounds.center());
    let to = ed.w2s(SCREEN, label.bounds.center() + p(3.0, -2.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * t)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let s = &prj.pages[0].symbols[0];
    assert_eq!(s.pin_placement(1).side, Some(label.side), "stored on the first pin of the point");
    assert!([0, 2, 3, 4, 5].iter().all(|&i| s.pin_placement(i).is_auto()));
    let moved = render::pin_label_places(&prj, &Index::build(&prj), 0, &def, s).into_iter().find(|l| l.pin == 1).unwrap();
    assert!((moved.pos - label.pos).dist(p(3.0, -2.0)) < 0.6, "{moved:?}");
}

#[test]
fn interruption_name_and_cross_reference_are_dragged_on_their_own() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    for (page, id) in [(0, 7), (1, 8)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(100.0, 100.0), rot: 3, label: "L1_OUT".into(), ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let def = prj.symbol("intr").unwrap();
    for (text, moved) in [(render::IntrText::Xref, p(8.0, 12.0)), (render::IntrText::Label, p(-12.0, -8.0))] {
        let s = prj.pages[0].symbols[0].clone();
        let idx = Index::build(&prj);
        let area = render::interruption_text_bounds(&prj, &idx, 0, &def, &s).into_iter().find(|t| t.0 == text).unwrap().1;
        let before = render::interruption_places(&def, &s);
        let from = ed.w2s(SCREEN, area.center());
        let to = ed.w2s(SCREEN, area.center() + moved);
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
        for i in 1..=5 {
            let t = i as f32 / 5.0;
            frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * t)]);
        }
        frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
        let s = &prj.pages[0].symbols[0];
        assert_eq!((s.pos, s.rot), (p(100.0, 100.0), 3), "the symbol stays");
        let (old, new, other) = match text {
            render::IntrText::Label => (before.0, s.label_place.expect("name placed"), (before.1, s.xref_place)),
            render::IntrText::Xref => (before.1, s.xref_place.expect("cross reference placed"), (before.0, s.label_place)),
        };
        assert_eq!(new.anchor, old.anchor);
        assert!(new.offset.dist(old.offset + moved) < 0.6, "{text:?}: {new:?} {old:?}");
        if text == render::IntrText::Xref {
            assert_eq!(other.1, None, "the name stays automatic");
        } else {
            assert_eq!(other.1.map(|t| t.offset), Some(other.0.offset), "the cross reference stays where it was dragged");
        }
    }
}

fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }
}

/// Drags with the primary button from page point `a` to `b`.
fn drag(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, a: P, b: P) {
    drag_with(ed, ctx, prj, page, a, b, Modifiers::default());
}

/// Drags from `a` to `b` with the modifier keys `m` held.
fn drag_with(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, a: P, b: P, m: Modifiers) {
    let (from, to) = (ed.w2s(SCREEN, a), ed.w2s(SCREEN, b));
    frame_with(ed, ctx, prj, page, vec![Event::PointerMoved(from)], m);
    frame_with(ed, ctx, prj, page, vec![Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: m }], m);
    for i in 1..=5 {
        let t = i as f32 / 5.0;
        frame_with(ed, ctx, prj, page, vec![Event::PointerMoved(from + (to - from) * t)], m);
    }
    frame_with(ed, ctx, prj, page, vec![Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: m }], m);
    frame_with(ed, ctx, prj, page, vec![], m);
}

fn coil(id: u64, pos: P, tag: &str) -> SymbolInst {
    SymbolInst { id, sym: "coil".into(), pos, tag: tag.into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() }
}

#[test]
fn window_from_the_right_selects_what_it_crosses() {
    let window = R::from_points(p(10.0, 10.0), p(50.0, 50.0));
    let inside = R::from_points(p(20.0, 20.0), p(30.0, 30.0));
    let across = R::from_points(p(40.0, 20.0), p(90.0, 20.0));
    let outside = R::from_points(p(60.0, 20.0), p(90.0, 30.0));
    assert!(box_selects(window, false, inside) && box_selects(window, true, inside));
    assert!(!box_selects(window, false, across) && box_selects(window, true, across));
    assert!(!box_selects(window, false, outside) && !box_selects(window, true, outside));

    // On the page: a long wire is caught by a crossing window over its middle.
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(200.0, 60.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    drag(&mut ed, &ctx, &mut prj, 0, p(100.0, 40.0), p(120.0, 80.0));
    assert!(ed.selection.is_empty(), "left to right needs the whole wire");
    drag(&mut ed, &ctx, &mut prj, 0, p(120.0, 40.0), p(100.0, 80.0));
    assert_eq!(ed.selection, BTreeSet::from([5]));
}

#[test]
fn window_and_crossing_selection_edge_cases() {
    let window = R::from_points(p(10.0, 10.0), p(50.0, 50.0));
    // A window larger than the item contains it; an item larger than the window is only crossed.
    let big = R::from_points(p(0.0, 0.0), p(100.0, 100.0));
    assert!(!box_selects(window, false, big) && box_selects(window, true, big));
    assert!(box_selects(big, false, window));
    // An item touching the edge counts as crossed, and an item above the window is not.
    let touching = R::from_points(p(50.0, 20.0), p(70.0, 30.0));
    assert!(box_selects(window, true, touching) && !box_selects(window, false, touching));
    let above = R::from_points(p(20.0, 0.0), p(30.0, 9.0));
    assert!(!box_selects(window, true, above));

    // Shift adds the window to the selection, otherwise it replaces it.
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(60.0, 60.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 6, a: p(40.0, 160.0), b: p(60.0, 160.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    drag(&mut ed, &ctx, &mut prj, 0, p(30.0, 40.0), p(70.0, 80.0));
    assert_eq!(ed.selection, BTreeSet::from([5]));
    drag(&mut ed, &ctx, &mut prj, 0, p(30.0, 140.0), p(70.0, 180.0));
    assert_eq!(ed.selection, BTreeSet::from([6]));
    drag_with(&mut ed, &ctx, &mut prj, 0, p(30.0, 40.0), p(70.0, 80.0), Modifiers::SHIFT);
    assert_eq!(ed.selection, BTreeSet::from([5, 6]));
}

#[test]
fn a_crossing_window_selects_structure_boxes_and_regions_only_across_their_outline() {
    use openecraft_core::model::region::Region;
    use openecraft_core::structure::StructureBox;
    let mut prj = Project::default();
    prj.pages[0].structure_boxes.push(StructureBox { id: 7, a: p(20.0, 20.0), b: p(80.0, 80.0), ..Default::default() });
    // An L with the bottom right cut away.
    let l = vec![p(100.0, 100.0), p(200.0, 100.0), p(200.0, 150.0), p(150.0, 150.0), p(150.0, 200.0), p(100.0, 200.0)];
    prj.pages[0].regions.push(Region { id: 8, polygon: l, ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    // From the right inside the box and inside the region: neither is selected.
    drag(&mut ed, &ctx, &mut prj, 0, p(60.0, 40.0), p(40.0, 60.0));
    assert!(ed.selection.is_empty(), "{:?}", ed.selection);
    drag(&mut ed, &ctx, &mut prj, 0, p(130.0, 110.0), p(110.0, 130.0));
    assert!(ed.selection.is_empty(), "{:?}", ed.selection);
    // In the cut-away corner of the region: inside its bounds, outside its outline.
    drag(&mut ed, &ctx, &mut prj, 0, p(190.0, 170.0), p(170.0, 190.0));
    assert!(ed.selection.is_empty(), "{:?}", ed.selection);
    // Across the outlines: selected.
    drag(&mut ed, &ctx, &mut prj, 0, p(90.0, 40.0), p(70.0, 60.0));
    assert_eq!(ed.selection, BTreeSet::from([7]));
    drag(&mut ed, &ctx, &mut prj, 0, p(160.0, 90.0), p(140.0, 110.0));
    assert_eq!(ed.selection, BTreeSet::from([8]));
}

#[test]
fn hints_name_the_device_and_the_users_keys() {
    let mut ed = Editor::default();
    ed.set_tool(Tool::Place("coil"));
    assert!(ed.hint().contains("R rotate"), "{}", ed.hint());
    ed.place_tag = Some("-K7".into());
    assert!(ed.hint().contains("-K7"), "{}", ed.hint());
    ed.shortcuts.set("rotate", vec![crate::shortcuts::Shortcut::parse("Ctrl+R").unwrap()]);
    assert!(ed.hint().contains("Ctrl+R rotate"), "{}", ed.hint());
    ed.set_tool(Tool::Wire);
    assert!(ed.hint().contains("Space") && ed.hint().contains("Enter"), "{}", ed.hint());
}

#[test]
fn the_device_and_part_of_a_placement_end_with_the_place_tool() {
    let mut ed = Editor::default();
    ed.set_tool(Tool::Place("coil"));
    ed.place_tag = Some("-K1".into());
    ed.place_part = Some("3RT2016".into());
    // Another symbol keeps the device, but not the part.
    ed.set_tool(Tool::Place("no"));
    assert_eq!(ed.place_tag.as_deref(), Some("-K1"));
    assert_eq!(ed.place_part, None);
    ed.set_tool(Tool::Select);
    assert_eq!(ed.place_tag, None);

    // Esc on the page ends the placement too.
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Place("coil"));
    ed.place_tag = Some("-K1".into());
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Escape)]);
    assert_eq!((ed.tool.clone(), ed.place_tag.clone()), (Tool::Select, None));
}

#[test]
fn read_only_pages_can_be_selected_but_not_changed() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.pages[0].locked = true;
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    click(&mut ed, &ctx, &mut prj, 0, p(100.0, 100.0));
    assert_eq!(ed.selection, BTreeSet::from([7]));
    drag(&mut ed, &ctx, &mut prj, 0, p(100.0, 100.0), p(140.0, 100.0));
    assert_eq!(prj.pages[0].symbols[0].pos, p(100.0, 100.0), "no moves");
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Delete)]);
    assert_eq!(prj.pages[0].symbols.len(), 1, "no deletes");
    // A typed point selects too.
    ed.selection.clear();
    ed.typed = Some(p(100.0, 100.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(ed.selection, BTreeSet::from([7]));
}

#[test]
fn dragged_symbols_keep_their_wires_square() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    let top = prj.symbol("coil").unwrap().pin_world(0, p(100.0, 100.0), 0, false);
    prj.pages[0].wires.push(Wire { id: 8, a: p(20.0, 40.0), b: p(300.0, 40.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 9, a: p(100.0, 40.0), b: top, ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    drag(&mut ed, &ctx, &mut prj, 0, p(100.0, 100.0), p(140.0, 108.0));
    assert_eq!(prj.pages[0].symbols[0].pos, p(140.0, 108.0));
    let w = prj.pages[0].wires.iter().find(|w| w.id == 9).unwrap();
    assert_eq!((w.a, w.b), (p(140.0, 40.0), top + p(40.0, 8.0)), "still vertical, still on the rail");
    assert_eq!(prj.pages[0].wires.len(), 2);
}

#[test]
fn right_click_rotates_a_component_while_its_drag_continues() {
    for (shift, rotation) in [(false, 1), (true, 3)] {
        let mut prj = Project::default();
        prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
        prj.fix_next_id();
        let ctx = egui::Context::default();
        let mut ed = Editor::default();
        ready(&mut ed, &ctx, &mut prj);
        let (from, intermediate, to) = (
            ed.w2s(SCREEN, p(100.0, 100.0)),
            ed.w2s(SCREEN, p(140.0, 100.0)),
            ed.w2s(SCREEN, p(160.0, 100.0)),
        );

        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(intermediate)]);
        let out = frame(
            &mut ed,
            &ctx,
            &mut prj,
            0,
            vec![secondary_button(intermediate, true, Modifiers { shift, ..Default::default() })],
        );
        assert!(out.response.is_none(), "no context popover while the primary button is held");
        let out = frame(&mut ed, &ctx, &mut prj, 0, vec![secondary_button(intermediate, false, Modifiers::default())]);
        assert!(out.response.is_none(), "no context popover on right-click release during a drag");
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(to)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);

        let symbol = &prj.pages[0].symbols[0];
        assert_eq!(symbol.rot, rotation, "Shift={shift}");
        assert_eq!(symbol.pos, p(160.0, 100.0), "the component follows the cursor through rotation");
    }
}

#[test]
fn dragging_one_of_several_selected_symbols_moves_them_all() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.pages[0].symbols.push(coil(8, p(200.0, 100.0), "-K2"));
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection = BTreeSet::from([7, 8]);
    let def = prj.symbol("coil").unwrap();
    let block = render::tag_block_bounds(&prj, &Index::build(&prj), 0, &def, &prj.pages[0].symbols[0]).unwrap();
    drag(&mut ed, &ctx, &mut prj, 0, block.center(), block.center() + p(0.0, 20.0));
    let s = &prj.pages[0].symbols;
    assert_eq!((s[0].pos, s[1].pos), (p(100.0, 120.0), p(200.0, 120.0)));
    assert_eq!(s[0].tag_offset, None);
}

#[test]
fn enter_ends_the_wire() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Wire);
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 40.0));
    assert!(ed.busy(), "the wire goes on from the corner");
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert!(!ed.busy());
    assert_eq!(ed.tool, Tool::Wire);
    assert_eq!(prj.pages[0].wires.len(), 1);
}

#[test]
fn a_second_click_on_the_start_of_a_markup_line_keeps_it() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Markup(MarkupKind::Line, Pen::Red));
    let mut clicks = Vec::new();
    for q in [p(40.0, 40.0), p(40.0, 40.0), p(80.0, 40.0)] {
        let at = ed.w2s(SCREEN, q);
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![button(at, true)]);
        clicks.push(frame(&mut ed, &ctx, &mut prj, 0, vec![button(at, false)]).review);
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at + vec2(0.0, 300.0))]);
    }
    assert_eq!(clicks[..2], [None, None]);
    match clicks[2] {
        Some(ReviewInput::Markup(MarkupKind::Line, Pen::Red, a, b)) => assert!(a.dist(p(40.0, 40.0)) < 0.5 && b.dist(p(80.0, 40.0)) < 0.5, "{a:?} {b:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn typed_points_place_connection_definitions() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(200.0, 60.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::ConnDef);
    ed.typed = Some(p(100.0, 60.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(prj.pages[0].conn_defs.len(), 1);
    assert_eq!(prj.pages[0].conn_defs[0].pos, p(100.0, 60.0));
    assert_eq!((prj.pages[0].conn_defs[0].line, prj.pages[0].conn_defs[0].t), (5, 0.375), "bound to the wire clicked");
    assert_eq!(ed.tool, Tool::ConnDef, "the tool stays for the next point");
}

#[test]
fn texts_are_placed_one_after_the_other() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Text);
    ed.text_proto = Some(TextItem { text: "{page}".into(), ..Default::default() });
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 40.0));
    assert_eq!(ed.tool, Tool::Text);
    assert_eq!(prj.pages[0].texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["{page}", "{page}"]);
    assert_eq!(ed.selection, BTreeSet::from([prj.pages[0].texts[1].id]));
}

#[test]
fn paste_goes_to_the_cursor_then_to_the_last_click() {
    let mut ed = Editor::default();
    let corner = ed.paste_point();
    ed.last_point = Some(p(40.0, 40.0));
    assert_eq!(ed.paste_point(), p(40.0, 40.0));
    ed.hover = Some(p(101.0, 99.0));
    assert_eq!(ed.paste_point(), p(100.0, 100.0), "snapped to the grid");
    ed.last_point = None;
    ed.hover = None;
    assert_eq!(ed.paste_point(), corner);
}

#[test]
fn new_items_never_go_onto_a_hidden_or_locked_layer() {
    let mut prj = Project::default();
    let mut hidden = openecraft_core::graphics::Layer::new("Hidden");
    hidden.visible = false;
    prj.layers.push(hidden);
    prj.layers.push(openecraft_core::graphics::Layer::new("Notes"));
    assert!(!layer_usable(&prj, "Hidden"));
    assert!(layer_usable(&prj, "Notes") && layer_usable(&prj, ""));
    let ctx = egui::Context::default();
    let mut ed = Editor { active_layer: "Hidden".into(), ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    assert_eq!(ed.active_layer, "");
    ed.set_tool(Tool::Line);
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 40.0));
    assert_eq!(prj.pages[0].graphics().shapes()[0].layer, "");
}

#[test]
fn arrow_keys_connect_facing_points_like_a_drag() {
    let mut prj = Project::default();
    // A2 of -K1 at (100, 104) faces A1 of -K2 at (104, 136) once -K2 moves left.
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.pages[0].symbols.push(coil(8, p(104.0, 140.0), "-K2"));
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection = BTreeSet::from([8]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowLeft)]);
    assert_eq!(prj.pages[0].symbols[1].pos, p(100.0, 140.0));
    assert_eq!(prj.pages[0].wires.len(), 1, "connected");
}

#[test]
fn zoom_commands_keep_the_middle_of_the_canvas() {
    let mut ed = Editor { zoom: 2.0, ..Editor::default() };
    let rect = Rect::from_min_size(Pos2::ZERO, ed.canvas_size);
    let middle = ed.s2w(rect, rect.center());
    ed.zoom_center(1.25);
    assert!((ed.zoom - 2.5).abs() < 1e-4);
    let after = ed.s2w(rect, rect.center());
    assert!((after.x - middle.x).abs() < 1e-3 && (after.y - middle.y).abs() < 1e-3);
    ed.zoom_center(ZOOM_ACTUAL / ed.zoom);
    assert!((ed.zoom - ZOOM_ACTUAL).abs() < 1e-4, "Zoom 100 %");
}

#[test]
fn black_is_black_on_paper_and_the_line_colour_on_a_dark_canvas() {
    let black = Ink::Color([20, 20, 20]);
    let light = Palette::new(false);
    assert_eq!(light.ink(black), Color32::from_rgb(20, 20, 20), "a black wire is not drawn blue");
    let dark = Palette::with_sheet(true, true);
    assert_eq!(dark.ink(black), dark.line, "visible on a dark canvas");
    assert_eq!(dark.ink(Ink::Color([200, 0, 0])), Color32::from_rgb(200, 0, 0), "other colours stay");
}

#[test]
fn the_dark_theme_keeps_the_sheets_white_on_its_dark_canvas() {
    let white = Palette::with_sheet(true, false);
    assert_eq!((white.paper, white.line, white.dark), (Color32::WHITE, Color32::BLACK, false), "a white sheet as in the light theme");
    assert_eq!(white.canvas, Palette::with_sheet(true, true).canvas, "the canvas around it stays dark");
    assert_eq!(white.ink(Ink::Color([20, 20, 20])), Color32::from_rgb(20, 20, 20), "black stays black on white paper");
    assert_eq!(Palette::with_sheet(false, false).canvas, Palette::new(false).canvas, "the light theme is unchanged");
    assert!(!crate::env::dark_sheets(), "white sheets are the default");
}

#[test]
fn the_junction_tool_takes_its_direction_from_the_wires() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(40.0, 60.0), b: p(200.0, 60.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 6, a: p(100.0, 60.0), b: p(100.0, 20.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Junction(JunctionKind::Tee));
    // Where the three wires meet the stem is found; elsewhere the tool's direction
    // (turned by R) is used.
    ed.typed = Some(p(100.0, 60.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    ed.symbol_proto.turn();
    ed.typed = Some(p(160.0, 100.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    let js = &prj.pages[0].junctions;
    assert_eq!(js.len(), 2);
    assert_eq!((js[0].pos, js[0].dir, js[0].variant), (p(100.0, 60.0), TeeDir::Up, 3));
    assert_eq!((js[1].pos, js[1].dir), (p(160.0, 100.0), TeeDir::Left));
    assert_eq!(ed.tool, Tool::Junction(JunctionKind::Tee), "the tool stays for the next junction");
    assert!(ed.selection.is_empty(), "the placed junction is not selected, so changes go to the next one");
    // The same point takes no second junction.
    ed.typed = Some(p(100.0, 60.0));
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(prj.pages[0].junctions.len(), 2);
    assert!(out.message.is_some());
    // The select tool picks it.
    ed.set_tool(Tool::Select);
    assert_eq!(ed.hit(&prj, 0, p(100.4, 60.0)), Some(prj.pages[0].junctions[0].id));
}

#[test]
fn the_tee_tool_turns_to_a_rail_and_the_pin_facing_it() {
    // Regression (#395): on a rail the T-junction kept its stem down, so a contact
    // above got no wire and the T did not fit the rail.
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(20.0, 80.0), b: p(120.0, 80.0), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "no".into(), pos: p(60.0, 40.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Junction(JunctionKind::Tee));
    assert_eq!(ed.symbol_proto.dir, TeeDir::Down);
    ed.typed = Some(p(60.0, 80.0));
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    let j = &prj.pages[0].junctions[0];
    assert_eq!((j.dir, j.variant), (TeeDir::Up, 3), "the stem turns to the contact, the routing stays");
    assert_eq!(out.message.as_deref(), Some("1 connection drawn automatically"));
    assert!(junctions::fits(&prj, &prj.pages[0], j));
    assert_eq!(ed.symbol_proto.dir, TeeDir::Down, "the tool keeps its direction");
    // Nothing faces a T on a vertical wire: it still turns across the wire, and the
    // message says Auto-connect found nothing.
    prj.pages[0].wires.push(Wire { id: 6, a: p(200.0, 20.0), b: p(200.0, 140.0), ..Default::default() });
    ed.typed = Some(p(200.0, 100.0));
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(prj.pages[0].junctions[1].dir, TeeDir::Left);
    assert!(out.message.is_some_and(|m| m.starts_with("Auto-connect found no free connection point")));
}

#[test]
fn the_corner_tool_wires_facing_pins_in_with_autoconnect() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "no".into(), pos: p(60.0, 40.0), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: "coil".into(), pos: p(120.0, 80.0), rot: 1, ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Junction(JunctionKind::Corner));
    // R turns the corner: down / right becomes down / left, then up / left.
    assert_eq!(ed.symbol_proto.arms(), [TeeDir::Down, TeeDir::Right]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Key { key: Key::R, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Key { key: Key::R, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }]);
    assert_eq!(ed.symbol_proto.arms(), [TeeDir::Up, TeeDir::Left]);
    ed.symbol_proto = Junction::corner(P::default(), TeeDir::Up, TeeDir::Right);
    ed.typed = Some(p(60.0, 80.0));
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(prj.pages[0].junctions.len(), 1);
    assert!(prj.pages[0].junctions[0].is_corner());
    assert_eq!(prj.pages[0].wires.len(), 2, "both facing pins are wired to the corner");
    assert_eq!(out.message.as_deref(), Some("2 connections drawn automatically"));
    assert_eq!(ed.tool, Tool::Junction(JunctionKind::Corner));
}

#[test]
fn the_crossing_tool_connects_crossing_wires_and_turns_with_r() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(100.0, 40.0), b: p(100.0, 80.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 6, a: p(80.0, 60.0), b: p(120.0, 60.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Junction(JunctionKind::Crossing));
    assert_eq!((ed.symbol_proto.kind, ed.symbol_proto.dir), (JunctionKind::Crossing, TeeDir::Up));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Key { key: Key::R, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }]);
    assert_eq!(ed.symbol_proto.dir, TeeDir::Left, "R turns the line");
    ed.typed = Some(p(100.0, 60.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    let j = &prj.pages[0].junctions[0];
    assert_eq!((j.kind, j.dir, j.pos), (JunctionKind::Crossing, TeeDir::Left, p(100.0, 60.0)));
    let nl = openecraft_core::netlist::Netlist::build(&prj, true);
    assert_eq!(nl.wire_net[&5], nl.wire_net[&6], "the crossing connects the wires");
    // The bridge tool starts from its own prototype.
    ed.set_tool(Tool::Junction(JunctionKind::Bridge));
    assert_eq!((ed.symbol_proto.kind, ed.symbol_proto.dir), (JunctionKind::Bridge, TeeDir::Up));
}

#[test]
fn a_placed_connection_symbol_keeps_its_routing_when_the_next_one_changes() {
    // Regression (#96): changing the orientation after a placement changed the
    // corner just placed instead of the next one.
    let mut prj = Project::new_default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ed.set_tool(Tool::Junction(JunctionKind::Corner));
    let click = |ed: &mut Editor, prj: &mut Project, at: Pos2| {
        frame(ed, &ctx, prj, 0, vec![Event::PointerMoved(at)]);
        frame(ed, &ctx, prj, 0, vec![button(at, true)]);
        frame(ed, &ctx, prj, 0, vec![button(at, false)]);
    };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(pos2(500.0, 400.0))]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(pos2(500.0, 400.0), true)]);
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![button(pos2(500.0, 400.0), false)]);
    assert!(out.open_properties, "the properties with the next symbol are shown again");
    let first = prj.pages[0].junctions.last().cloned().unwrap();
    assert!(ed.selection.is_empty(), "the placed symbol is not selected while the tool stays");
    ed.next_routing();
    ed.symbol_proto.turn();
    click(&mut ed, &mut prj, pos2(700.0, 400.0));
    let page = &prj.pages[0];
    assert_eq!(page.junctions.len(), 2);
    assert_eq!(page.junctions[0], first, "the first corner keeps its arms");
    assert_ne!(page.junctions[1].links(), first.links(), "the second one has the new arms");
    // The next routing only changes the tool's symbol.
    let before = ed.symbol_proto.clone();
    ed.next_routing();
    assert_ne!(ed.symbol_proto.links(), before.links());
    assert_eq!(prj.pages[0].junctions[0], first);
}

#[test]
fn device_boxes_are_drawn_and_take_their_points_along() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor { autoconnect: false, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::DeviceBox);
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 80.0));
    click(&mut ed, &ctx, &mut prj, 0, p(120.0, 104.0));
    let b = prj.pages[0].symbols[0].clone();
    assert_eq!((b.sym.as_str(), b.tag.as_str(), b.pos, b.size), ("devbox", "-A1", p(80.0, 80.0), Some(p(40.0, 24.0))));
    assert_eq!(ed.selection, BTreeSet::from([b.id]));
    // Points on the top and the right edge lead away from them and are numbered on.
    ed.set_tool(Tool::Place(openecraft_core::symbols::DEVICE_POINT));
    assert!(ed.hint().contains("device box"), "{}", ed.hint());
    click(&mut ed, &ctx, &mut prj, 0, p(88.0, 80.0));
    click(&mut ed, &ctx, &mut prj, 0, p(120.0, 92.0));
    let points: Vec<(String, String, u8)> = prj.pages[0].symbols[1..].iter().map(|s| (s.tag.clone(), s.pins[0].clone(), s.rot)).collect();
    assert_eq!(points, vec![("-A1".into(), "1".into(), 0), ("-A1".into(), "2".into(), 1)]);
    // Inside the box nothing is hit; its outline picks the box.
    ed.set_tool(Tool::Select);
    assert_eq!(ed.hit(&prj, 0, p(100.0, 96.0)), None);
    assert_eq!(ed.hit(&prj, 0, p(100.0, 104.0)), Some(b.id));
    // Dragging the box moves its points with it.
    drag(&mut ed, &ctx, &mut prj, 0, p(100.0, 104.0), p(140.0, 120.0));
    let pg = &prj.pages[0];
    assert_eq!(pg.symbols[0].pos, p(120.0, 96.0));
    assert_eq!((pg.symbols[1].pos, pg.symbols[2].pos), (p(128.0, 96.0), p(160.0, 108.0)));
    // Delete takes them too.
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Delete)]);
    assert!(prj.pages[0].symbols.is_empty());
}

#[test]
fn the_designation_of_a_device_connection_point_is_dragged_into_place() {
    let mut prj = Project::default();
    let b = openecraft_core::device_boxes::add_box(&mut prj, 0, p(80.0, 80.0), p(120.0, 104.0), "", "").unwrap();
    let id = openecraft_core::device_boxes::place_point(&mut prj, 0, p(88.0, 80.0), 0, "", "PE").unwrap();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(id);
    let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap().clone();
    let def = prj.symbol(&s.sym).unwrap();
    let label = render::pin_label_bounds(&def, &s).unwrap();
    drag(&mut ed, &ctx, &mut prj, 0, label.center(), label.center() + p(6.0, 10.0));
    let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
    assert_eq!(s.pos, p(88.0, 80.0), "the point stays");
    let l = s.pin_label.expect("designation placed");
    let (auto, anchor, _) = render::pin_label_at(&def, &SymbolInst { pin_label: None, ..s.clone() }, 0);
    assert!(l.offset.dist(auto - s.pos + p(6.0, 10.0)) < 0.6, "{l:?}");
    assert_eq!(l.anchor, anchor);
    assert_eq!(openecraft_core::device_boxes::box_of(&prj, &prj.pages[0], s), Some(b));
}

#[test]
fn placed_and_moved_symbols_snap_their_connection_points_to_lines_off_the_grid() {
    let mut prj = Project::default();
    // Wires off the grid at x = 120.5 and 133.5, away from where the coil goes.
    prj.pages[0].wires.push(Wire { id: 1, a: p(120.5, 20.0), b: p(120.5, 40.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 2, a: p(133.5, 20.0), b: p(133.5, 40.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { autoconnect: false, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    let def = prj.symbol("coil").unwrap();
    // Turned, its connection points lie beside the insertion point.
    let o = snap_lines::pins_at_origin(&def, &SymbolInst { rot: 1, ..Default::default() })[0];
    assert_ne!(o.x, 0.0);
    let pin_xs = |prj: &Project| -> Vec<f32> {
        let sel = prj.pages[0].symbols.iter().map(|s| s.id).collect();
        snap_lines::points_of(prj, &prj.pages[0], &sel).iter().map(|q| q.x).collect()
    };
    // Placed with its connection point 0.2 mm beside the wire, which is nearer than the grid.
    ed.set_tool(Tool::Place("coil"));
    ed.place_rot = 1;
    click(&mut ed, &ctx, &mut prj, 0, p(120.3, 80.2) - o);
    assert!(pin_xs(&prj).iter().any(|x| (x - 120.5).abs() < 0.01), "{:?}", pin_xs(&prj));
    assert_eq!(prj.pages[0].symbols[0].pos.y, 80.0 - o.y, "no line across: the grid");
    // Moved 12.8 mm right, the point lands on the other wire.
    ed.set_tool(Tool::Select);
    let s = prj.pages[0].symbols[0].clone();
    let c = s.bounds(&def).center();
    drag(&mut ed, &ctx, &mut prj, 0, c, c + p(12.8, 0.0));
    assert!(pin_xs(&prj).iter().any(|x| (x - 133.5).abs() < 0.01), "{:?}", pin_xs(&prj));
}

#[test]
fn cable_core_texts_of_a_selected_wire_are_dragged_into_place() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 7, a: p(100.0, 100.0), b: p(160.0, 100.0), ..Default::default() });
    prj.fix_next_id();
    cabledef::add(&mut prj, 0, p(120.0, 95.0), p(120.0, 105.0), "");
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection.insert(7);
    let before = prj.pages[0].wires[0].clone();
    for which in [render::CoreText::Core, render::CoreText::Cable] {
        let orig = render::core_labels(&prj, 0).into_iter().find(|l| l.wire == 7 && l.which == which).unwrap().offset;
        let at = render::core_text_bounds(&render::core_labels(&prj, 0), &prj.pages[0].wires[0], which).unwrap().center();
        drag(&mut ed, &ctx, &mut prj, 0, at, at + p(6.0, 4.0));
        let w = &prj.pages[0].wires[0];
        let o = which.offset(w).expect("text placed");
        assert!(o.dist(orig + p(6.0, 4.0)) < 0.6, "{which:?} {o:?}");
        assert_eq!((w.a, w.b, &w.cable, &w.core), (before.a, before.b, &before.cable, &before.core), "the wire and its core stay");
    }
}

#[test]
fn cable_core_texts_drag_directly_without_selecting_the_wire_first() {
    for which in [render::CoreText::Core, render::CoreText::Cable] {
        for multiple in [false,true] {
            let mut prj=Project::default();
            prj.pages[0].wires.push(Wire {id:7,a:p(100.,60.),b:p(100.,140.),..Default::default()});
            prj.fix_next_id(); cabledef::add(&mut prj,0,p(90.,100.),p(120.,100.),"");
            let ctx=egui::Context::default();
            let mut ed=Editor::default();ready(&mut ed,&ctx,&mut prj);
            if multiple { ed.selection=BTreeSet::from([999,998]); }
            let original=prj.pages[0].wires[0].clone();
            let label=render::core_labels(&prj,0).into_iter().find(|l|l.which==which).unwrap();
            let at=label.bounds.center();
            drag(&mut ed,&ctx,&mut prj,0,at,at+p(6.,4.));
            let w=&prj.pages[0].wires[0];
            assert!(which.offset(w).unwrap().dist(label.offset+p(6.,4.))<0.6);
            assert_eq!((w.a,w.b,&w.cable,&w.core),(original.a,original.b,&original.cable,&original.core));
            assert_eq!(ed.selection,BTreeSet::from([7]));
        }
    }
}

#[test]
fn cable_core_text_drag_respects_released_and_remote_read_only_pages() {
    for released in [true,false] {
        let mut prj=Project::default();
        prj.pages[0].wires.push(Wire{id:7,a:p(100.,60.),b:p(100.,140.),..Default::default()});
        prj.fix_next_id();cabledef::add(&mut prj,0,p(90.,100.),p(120.,100.),"");
        prj.pages[0].locked=released;
        let original=prj.clone();
        let ctx=egui::Context::default();
        let mut ed=Editor{read_only:!released,..Default::default()};ready(&mut ed,&ctx,&mut prj);
        let at=render::core_labels(&prj,0).into_iter().find(|l|l.which==render::CoreText::Core).unwrap().bounds.center();
        drag(&mut ed,&ctx,&mut prj,0,at,at+p(6.,4.));
        assert_eq!(prj,original);
    }
}

#[test]
fn cable_core_text_drag_targets_match_the_drawn_galley_at_different_scales() {
    for pixels in [1.,1.25,1.5,2.] {
        for which in [render::CoreText::Core,render::CoreText::Cable] {
            let mut prj=Project::default();
            prj.pages[0].wires.push(Wire{id:7,a:p(100.,60.),b:p(100.,140.),..Default::default()});
            prj.fix_next_id();cabledef::add(&mut prj,0,p(90.,100.),p(120.,100.),"");
            prj.pages[0].wires[0].core="BK-WWWW".into();
            let ctx=egui::Context::default();ctx.set_pixels_per_point(pixels);
            let mut ed=Editor{zoom:5.,fit_pending:false,..Default::default()};
            ready(&mut ed,&ctx,&mut prj);
            let r=ed.core_label_hits.iter().find(|(id,k,_)|*id==7&&*k==which).unwrap().2;
            // Grab near the end of the actual drawn text, with no selection.
            let at=p(r.max.x-0.05,r.center().y);
            let original=prj.pages[0].wires[0].clone();
            drag(&mut ed,&ctx,&mut prj,0,at,at+p(4.,-3.));
            let w=&prj.pages[0].wires[0];
            assert!(which.offset(w).is_some(),"{pixels} {which:?}");
            assert_eq!((w.a,w.b,&w.cable,&w.core),(original.a,original.b,&original.cable,&original.core));
        }
    }
}

#[test]
fn cable_core_text_clicks_and_drags_use_the_same_galley_without_covering_a_nearby_symbol() {
    for pixels in [1., 1.5, 2.] {
        for zoom in [3., 5., 10.] {
            let mut prj = Project::default();
            prj.pages[0].wires.push(Wire { id: 7, a: p(100., 60.), b: p(100., 140.), ..Default::default() });
            prj.fix_next_id();
            cabledef::add(&mut prj, 0, p(90., 100.), p(120., 100.), "");
            prj.pages[0].wires[0].core = "iiiiiiiiiiiiiiii".into();
            prj.pages[0].wires[0].core_offset = Some(p(20., -10.));
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(pixels);
            let mut ed = Editor { zoom, fit_pending: false, ..Default::default() };
            ready(&mut ed, &ctx, &mut prj);
            let label = ed.core_labels.iter().find(|l| l.which == render::CoreText::Core).unwrap();
            let r = ed.core_label_hits.iter().find(|(_, k, _)| *k == render::CoreText::Core).unwrap().2;
            let beside = p(label.bounds.max.x - 0.1, r.center().y);
            assert!(!r.expand((2. / zoom).max(0.3)).contains(beside), "fixture distinguishes estimate and galley");
            prj.pages[0].symbols.push(coil(900, beside, "-K1"));
            ready(&mut ed, &ctx, &mut prj);
            let idx = Index::build(&prj);
            assert_eq!(ed.hit(&prj, 0, r.center()), Some(7));
            assert!(matches!(ed.prop_hit(&prj, &idx, 0, r.center()), Some(PropHandle(7, FieldKey::Core(render::CoreText::Core)))));
            assert_eq!(ed.hit(&prj, 0, beside), Some(900), "the estimate must not steal the symbol click at {pixels}/{zoom}");
            assert!(!ed.prop_hit(&prj, &idx, 0, beside).is_some_and(PropHandle::is_wire));
        }
    }
}

#[test]
fn polylines_are_stroked_without_miter_spikes() {
    let q = |pts: &[(f32, f32)]| pts.iter().map(|&(x, y)| pos2(x, y)).collect::<Vec<_>>();
    // An outline without sharp turns stays one closed line.
    let square = q(&[(0., 0.), (10., 0.), (10., 10.), (0., 10.)]);
    assert_eq!(stroke_runs(square.clone(), true), Runs::Loop(square));
    // A line that turns back is split there; repeated points are dropped.
    let back = q(&[(0., 0.), (10., 0.), (10., 0.), (2., 0.5)]);
    assert_eq!(stroke_runs(back, false), Runs::Open(vec![q(&[(0., 0.), (10., 0.)]), q(&[(10., 0.), (2., 0.5)])]));
    // A closed outline along a line (an open polyline drawn closed) is no loop either.
    let flat = q(&[(0., 0.), (5., 0.), (10., 0.)]);
    assert_eq!(stroke_runs(flat, true), Runs::Open(vec![q(&[(0., 0.), (5., 0.), (10., 0.)]), q(&[(10., 0.), (0., 0.)])]));
}

/// A coil with a wire from its upper connection point straight up to a free end.
fn coil_with_wire() -> (Project, P) {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    let top = prj.symbol("coil").unwrap().pin_world(0, p(100.0, 100.0), 0, false);
    prj.pages[0].wires.push(Wire { id: 9, a: p(100.0, 40.0), b: top, ..Default::default() });
    prj.fix_next_id();
    (prj, top)
}

fn ends_at(prj: &Project, q: P) -> usize {
    prj.pages[0].wires.iter().filter(|w| w.a.same(q) || w.b.same(q)).count()
}

#[test]
fn a_dragged_wire_stays_on_its_connection_point_unless_alt_is_held() {
    let ctx = egui::Context::default();
    let (mut prj, top) = coil_with_wire();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    drag(&mut ed, &ctx, &mut prj, 0, p(100.0, 60.0), p(140.0, 60.0));
    let w = prj.pages[0].wires.iter().find(|w| w.id == 9).unwrap();
    assert_eq!((w.a, w.b), (p(140.0, 40.0), top + p(40.0, 0.0)), "where it was dragged to");
    assert_eq!(ends_at(&prj, top), 1, "a leg from the connection point");
    assert_eq!(prj.pages[0].wires.len(), 2);

    for alt in [true, false] {
        let (mut prj, top) = coil_with_wire();
        let mut ed = Editor::default();
        ready(&mut ed, &ctx, &mut prj);
        ed.keep_connections = alt;
        drag_with(&mut ed, &ctx, &mut prj, 0, p(100.0, 60.0), p(140.0, 60.0), if alt { Modifiers::ALT } else { Modifiers::default() });
        let w = prj.pages[0].wires.iter().find(|w| w.id == 9).unwrap();
        assert_eq!((w.a, w.b), (p(140.0, 40.0), top + p(40.0, 0.0)), "alt {alt}");
        assert_eq!(ends_at(&prj, top), 0, "alt {alt}: off the connection point");
        assert_eq!(prj.pages[0].wires.len(), 1, "alt {alt}");
    }
}

#[test]
fn the_end_of_a_selected_wire_is_dragged_alone() {
    let ctx = egui::Context::default();
    let (mut prj, top) = coil_with_wire();
    prj.pages[0].wires.push(Wire { id: 20, a: p(20.0, 40.0), b: p(300.0, 40.0), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    click(&mut ed, &ctx, &mut prj, 0, p(100.0, 60.0));
    assert_eq!(ed.selection, BTreeSet::from([9]));
    drag(&mut ed, &ctx, &mut prj, 0, top, top + p(-40.0, 0.0));
    assert_eq!(prj.pages[0].symbols[0].pos, p(100.0, 100.0), "the coil stays");
    assert_eq!(ends_at(&prj, top), 0, "disconnected");
    assert!(prj.pages[0].wires.iter().all(|w| w.a.x == w.b.x || w.a.y == w.b.y), "square: {:?}", prj.pages[0].wires);
    assert_eq!(ends_at(&prj, top + p(-40.0, 0.0)), 1);
    let w = prj.pages[0].wires.iter().find(|w| w.id == 9).unwrap();
    assert!(w.a.y == 40.0 || w.b.y == 40.0, "the other end stays on the rail: {w:?}");
}

#[test]
fn grips_show_the_direction_they_resize_in() {
    use egui::CursorIcon as C;
    assert_eq!(grip_cursor(Grip::Frame(-1, -1), 0.0, false), C::ResizeNwSe);
    assert_eq!(grip_cursor(Grip::Frame(1, -1), 0.0, false), C::ResizeNeSw);
    assert_eq!(grip_cursor(Grip::Frame(0, 1), 0.0, false), C::ResizeVertical);
    assert_eq!(grip_cursor(Grip::Frame(-1, 0), 0.0, false), C::ResizeHorizontal);
    assert_eq!(grip_cursor(Grip::Radius(0), 0.0, false), C::ResizeHorizontal);
    assert_eq!(grip_cursor(Grip::Radius(3), 0.0, false), C::ResizeVertical);
    // The arrows turn with the item.
    assert_eq!(grip_cursor(Grip::Frame(1, 0), 90.0, false), C::ResizeVertical);
    assert_eq!(grip_cursor(Grip::Frame(1, 0), 45.0, false), C::ResizeNeSw);
    assert_eq!(grip_cursor(Grip::Frame(1, 1), 45.0, false), C::ResizeHorizontal);
    // Points are grabbed, never the crosshair of the empty page.
    assert_eq!(grip_cursor(Grip::Point(2), 0.0, false), C::Grab);
    assert_eq!(grip_cursor(Grip::ArcEnd, 0.0, true), C::Grabbing);
}

#[test]
fn directions_are_counted_counter_clockwise_on_the_page() {
    assert_eq!(direction(p(0.0, 0.0), p(10.0, 0.0)), 0.0);
    assert_eq!(direction(p(0.0, 0.0), p(0.0, -10.0)), 90.0);
}

#[test]
fn concealed_wire_selected_and_bent_as_one_item() {
    let mut project = Project::default();
    let wire = Wire { id: 5, a: p(100., 52.), b: p(140., 52.), ..Default::default() };
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    project.pages[0].wires.push(wire.clone());
    ready(&mut ed, &ctx, &mut project);
    let mid = wire.point_at(0.5);
    let top = mid + p(0., -12.);
    drag_with(&mut ed, &ctx, &mut project, 0, mid, top, Modifiers::CTRL);
    assert!(project.pages[0].wires[0].point_at(0.5).dist(top) < 0.01);
    click(&mut ed, &ctx, &mut project, 0, top);
    assert_eq!(ed.selection, BTreeSet::from([wire.id]));
    let next = top + p(4., -4.);
    drag(&mut ed, &ctx, &mut project, 0, top, next);
    let saved = serde_json::to_vec(&project).unwrap();
    let mut reopened: Project = serde_json::from_slice(&saved).unwrap();
    let after = &reopened.pages[0].wires[0];
    assert_eq!(reopened.pages[0].wires.len(), 1);
    assert_eq!((after.a, after.b), (wire.a, wire.b));
    assert!(after.point_at(0.5).dist(next) < 0.01);
    assert_eq!(ed.hit(&reopened, 0, next), Some(wire.id));
    drag(&mut ed, &ctx, &mut reopened, 0, next, mid);
    assert_eq!(reopened.pages[0].wires[0].bend, None);
}

/// Drags a symbol from a list beside the page (Insert center, navigator) to `at` and
/// releases it there.
fn drop_symbol(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, page: usize, payload: PlacePayload, at: Pos2) -> CanvasOutput {
    let source = std::cell::Cell::new(Rect::NOTHING);
    let paint = |ed: &mut Editor, prj: &mut Project, events: Vec<Event>| {
        let idx = Index::build(prj);
        let an = Analysis::build(prj);
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.))), events, ..Default::default() };
        let mut canvas = CanvasOutput::default();
        let mut out = ctx.run_ui(input, |ui| {
            egui::Panel::left("list").show(ui, |ui| {
                source.set(ui.dnd_drag_source(ui.make_persistent_id("entry"), payload.clone(), |ui| ui.allocate_response(vec2(80., 20.), egui::Sense::click())).response.rect);
            });
            canvas = ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, &idx, &an);
        });
        out.textures_delta.clear();
        canvas
    };
    paint(ed, prj, vec![]);
    let start = source.get().center();
    paint(ed, prj, vec![Event::PointerMoved(start), button(start, true)]);
    for i in 1..=10 {
        paint(ed, prj, vec![Event::PointerMoved(start + (at - start) * i as f32 / 10.)]);
    }
    paint(ed, prj, vec![button(at, false)])
}

#[test]
fn a_dropped_symbol_is_placed_once_and_the_tool_stays() {
    let ctx = egui::Context::default();
    let mut prj = demo_project();
    let page = 1;
    let payload = || PlacePayload { symbol: "term", tag: String::new(), label: String::new(), pins: Vec::new() };
    let terminals = |prj: &Project| prj.pages[page].symbols.iter().filter(|s| s.sym == "term").count();
    // Regression: the snapping took the released payload, so the drop placed nothing.
    let mut ed = Editor::default();
    let before = terminals(&prj);
    let out = drop_symbol(&mut ed, &ctx, &mut prj, page, payload(), pos2(600., 400.));
    assert_eq!(terminals(&prj), before + 1);
    assert_eq!(ed.tool, Tool::Select);
    assert_eq!(ed.selection, out.placed.into_iter().collect());
    // Another tool stays in use with its settings; the drop is not turned like it.
    for tool in [Tool::Wire, Tool::Place("coil")] {
        let mut ed = Editor::default();
        ed.set_tool(tool.clone());
        ed.place_rot = 1;
        let before = terminals(&prj);
        let out = drop_symbol(&mut ed, &ctx, &mut prj, page, payload(), pos2(700., 300.));
        let placed = out.placed.expect("dropped symbol placed");
        assert_eq!(terminals(&prj), before + 1);
        assert_eq!(prj.pages[page].symbols.iter().find(|s| s.id == placed).map(|s| s.rot), Some(0));
        assert_eq!(ed.tool, tool);
        assert_eq!(ed.place_rot, 1);
        assert!(ed.place_once.is_none());
        assert!(ed.selection.is_empty());
    }
}

#[test]
fn ctrl_click_on_a_cross_reference_leads_to_the_counterpart() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    for (page, id) in [(0, 7), (1, 8)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(100.0, 100.0), label: "L1_OUT".into(), ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let def = prj.symbol("intr").unwrap();
    let idx = Index::build(&prj);
    let s = prj.pages[0].symbols[0].clone();
    let area = render::interruption_text_bounds(&prj, &idx, 0, &def, &s).into_iter().find(|t| t.0 == render::IntrText::Xref).unwrap().1;
    assert_eq!(ed.link_at(&prj, &idx, 0, area.center()), Some((1, 8)), "the reference names the counterpart on page 2");
    assert_eq!(ed.link_at(&prj, &idx, 0, p(300.0, 200.0)), None, "nothing beside it");

    let at = ed.w2s(SCREEN, area.center());
    let press = |ed: &mut Editor, prj: &mut Project, modifiers: Modifiers| {
        frame_with(ed, &ctx, prj, 0, vec![Event::PointerMoved(at)], modifiers);
        frame_with(ed, &ctx, prj, 0, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers }], modifiers);
        let out = frame_with(ed, &ctx, prj, 0, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers }], modifiers);
        frame_with(ed, &ctx, prj, 0, vec![Event::PointerMoved(at + vec2(300.0, 0.0))], Modifiers::default());
        out.goto
    };
    assert_eq!(press(&mut ed, &mut prj, Modifiers::default()), None, "a plain click only selects");
    assert_eq!(press(&mut ed, &mut prj, Modifiers::COMMAND | Modifiers::CTRL), Some((1, 8)));
}

#[test]
fn every_reference_of_a_multiple_interruption_point_leads_to_its_own_page() {
    let mut prj = Project::default();
    for name in ["2", "3", "4", "5"] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", PageKind::Schematic));
    }
    // Two of the counterparts are on the same page.
    for (page, id, y) in [(0, 7, 100.0), (1, 8, 100.0), (2, 9, 100.0), (2, 10, 160.0), (3, 11, 100.0)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "intr".into(), pos: p(100.0, y), label: "L1_OUT".into(), ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let idx = Index::build(&prj);
    let s = prj.pages[0].symbols[0].clone();
    let links = render::symbol_links(&prj, &idx, 0, &prj.symbol(&s.sym).unwrap(), &s);
    assert_eq!(links.iter().map(|l| l.1).collect::<Vec<_>>(), vec![1, 2, 2, 3], "one link per counterpart: {links:?}");
    let targets: Vec<_> = links.iter().map(|(r, _)| ed.link_at(&prj, &idx, 0, r.center())).collect();
    assert_eq!(targets, vec![Some((1, 8)), Some((2, 9)), Some((2, 10)), Some((3, 11))], "each reference leads to its own counterpart");
    // Also at its very edges, within the tolerance of its neighbours.
    for ((r, _), target) in links.iter().zip(&targets) {
        for x in [r.min.x + 0.05, r.max.x - 0.05] {
            assert_eq!(&ed.link_at(&prj, &idx, 0, p(x, r.center().y)), target);
        }
    }
}

#[test]
fn the_cross_references_of_a_coil_and_its_contacts_lead_to_each_other() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    for (id, x) in [(8, 60.0), (9, 200.0)] {
        prj.pages[1].symbols.push(SymbolInst { id, sym: "no".into(), pos: p(x, 100.0), tag: "-K1".into(), pins: vec!["13".into(), "14".into()], ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let idx = Index::build(&prj);
    let links = |prj: &Project, page: usize, id: u64| {
        let s = prj.pages[page].symbols.iter().find(|s| s.id == id).unwrap().clone();
        render::symbol_links(prj, &idx, page, &prj.symbol(&s.sym).unwrap(), &s)
    };
    let coil = links(&prj, 0, 7);
    assert_eq!(coil.iter().filter(|l| l.1 == 1).count(), 2, "{coil:?}");
    let targets: Vec<_> = coil.iter().map(|(r, _)| ed.link_at(&prj, &idx, 0, r.center())).collect();
    assert_eq!(targets, vec![Some((1, 8)), Some((1, 9))], "each reference names its contact");
    // Page 2 drawn: its contacts lead back to the coil.
    frame(&mut ed, &ctx, &mut prj, 1, vec![]);
    let contact = links(&prj, 1, 9);
    assert_eq!(ed.link_at(&prj, &idx, 1, contact[0].0.center()), Some((0, 7)));
}

#[test]
fn a_cross_reference_of_a_function_drawn_more_than_once_leads_to_the_symbol_it_names() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Overview));
    let symbol = |id: u64, sym: &str, tag: &str, x: f32, function: u64| SymbolInst { id, sym: sym.into(), pos: p(x, 100.0), tag: tag.into(), function, ..Default::default() };
    prj.pages[0].symbols.extend([coil(7, p(60.0, 100.0), "-K1"), symbol(8, "no", "-K1", 140.0, 0), symbol(9, "no", "-K1", 220.0, 0)]);
    prj.pages[1].symbols.extend([symbol(17, "coil", "-K1", 60.0, 7), symbol(19, "no", "-K1", 100.0, 9), symbol(18, "no", "-K1", 140.0, 8)]);
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let idx = Index::build(&prj);
    let targets = |ed: &Editor, page: usize, id: u64| -> Vec<_> {
        let s = prj.pages[page].symbols.iter().find(|s| s.id == id).unwrap();
        let links = render::symbol_links(&prj, &idx, page, &prj.symbol(&s.sym).unwrap(), s);
        links.iter().map(|(r, _)| ed.link_at(&prj, &idx, page, r.center())).collect()
    };
    assert_eq!(targets(&ed, 0, 7), [Some((1, 17)), Some((0, 8)), Some((0, 9))], "the tag block, then the contact image");
    assert_eq!(targets(&ed, 0, 8), [Some((0, 7)), Some((1, 18))]);
    assert_eq!(targets(&ed, 0, 9), [Some((0, 7)), Some((1, 19))]);
    let mut shown = prj.clone();
    frame(&mut ed, &ctx, &mut shown, 1, vec![]);
    assert_eq!(targets(&ed, 1, 19), [Some((0, 9))], "not the coil");
}

/// A building with one room of 4 × 3 m, a socket outlet on a wall of it and the
/// installation plan page of its level; the room, the socket and the page.
fn planned_room() -> (Project, usize, u64, usize) {
    use openecraft_core::panel::{self, buildings};
    let mut prj = demo_project();
    let bi = buildings::add_building(&mut prj, "+B9").unwrap();
    let level = prj.layout.buildings[bi].levels[0].id;
    let ri = buildings::add_room(&mut prj, "+R9", Some(level)).unwrap();
    let w = panel::walls(&prj.layout.enclosures[ri])[0];
    let before = panel::site_poses(&prj)[ri].apply([(w.a[0] + w.b[0]) / 2.0 + w.normal[0] * 200.0, 0.0, (w.a[1] + w.b[1]) / 2.0 + w.normal[1] * 200.0]);
    let socket = openecraft_core::installation::place(&mut prj, ri, "GEN.SOCKET-F-UP", [before[0], before[2]]).unwrap();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "IP1", "Plan", PageKind::InstallationPlan(level)));
    let page = prj.pages.len() - 1;
    (prj, ri, socket, page)
}

#[test]
fn devices_and_walls_are_dragged_on_an_installation_plan_page() {
    use openecraft_core::installation::items;
    use openecraft_core::panel::{self, Face};
    let (mut prj, ri, socket, page) = planned_room();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    frame(&mut ed, &ctx, &mut prj, page, vec![]);
    frame(&mut ed, &ctx, &mut prj, page, vec![]);
    let map = |prj: &Project| render::installation_plan::page_map(prj, &Analysis::build(prj), page).unwrap();
    let on_page = |prj: &Project, q: [f32; 2]| map(prj).at(q);
    let plant = |prj: &Project, q: [f32; 2]| { let v = panel::site_poses(prj)[ri].apply([q[0], 0.0, q[1]]); [v[0], v[2]] };
    let socket_at = |prj: &Project| items(prj, &panel::site_poses(prj)).into_iter().find(|i| i.item == socket).unwrap().at;

    // The socket goes from its wall to the wall it is dragged to.
    assert_eq!(prj.layout.enclosures[ri].item(socket).unwrap().face, Face::Wall(0));
    let w = panel::walls(&prj.layout.enclosures[ri])[1];
    let target = plant(&prj, [(w.a[0] + w.b[0]) / 2.0 + w.normal[0] * 100.0, (w.a[1] + w.b[1]) / 2.0 + w.normal[1] * 100.0]);
    // It is grabbed on its symbol, which stands on the wall into the room, not at the
    // wall: a few millimetres of the page beside the point it hangs at.
    let w0 = panel::walls(&prj.layout.enclosures[ri])[0];
    let into = { let (o, n) = (plant(&prj, [0.0, 0.0]), plant(&prj, w0.normal)); p(n[0] - o[0], n[1] - o[1]) };
    let symbol = render::installation_plan::symbol_radius(&prj.pages[page]);
    let (a, b) = (on_page(&prj, socket_at(&prj)) + into * (symbol * 1.5), on_page(&prj, target));
    // Under the pointer it is marked; a click keeps it marked.
    let over = ed.w2s(SCREEN, a);
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(over)]);
    assert_eq!(ed.plan_marks.len(), 1);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(over, true)]);
    frame(&mut ed, &ctx, &mut prj, page, vec![button(over, false)]);
    assert!(matches!(ed.plan_selected, Some(openecraft_core::installation::PlanHit::Item { item, .. }) if item == socket));
    frame(&mut ed, &ctx, &mut prj, page, vec![Event::PointerMoved(over + vec2(300.0, 300.0))]);
    frame(&mut ed, &ctx, &mut prj, page, vec![]);
    drag(&mut ed, &ctx, &mut prj, page, a, b);
    assert_eq!(prj.layout.enclosures[ri].item(socket).unwrap().face, Face::Wall(1));
    assert!(prj.pages[page].symbols.is_empty() && ed.selection.is_empty());

    // A wall follows the pointer across itself: the room gets smaller.
    let w = panel::walls(&prj.layout.enclosures[ri])[2];
    let third = [w.a[0] + (w.b[0] - w.a[0]) / 3.0, w.a[1] + (w.b[1] - w.a[1]) / 3.0];
    let (a, b) = (on_page(&prj, plant(&prj, third)), on_page(&prj, plant(&prj, [third[0] + w.normal[0] * 500.0, third[1] + w.normal[1] * 500.0])));
    let size = |prj: &Project| prj.layout.enclosures[ri].width + prj.layout.enclosures[ri].depth;
    let before = size(&prj);
    drag(&mut ed, &ctx, &mut prj, page, a, b);
    assert!((before - size(&prj) - 500.0).abs() <= 20.0, "{} {}", before, size(&prj));

    // A door is grabbed on the line of its swing, also with a device lying in the
    // swing, and follows the pointer by as much as the pointer moves.
    let door = panel::add_opening(&mut prj, ri, panel::Opening::Door, Face::Wall(3), Some(600.0), None, None).unwrap();
    let w = panel::walls(&prj.layout.enclosures[ri])[3];
    let width = prj.layout.enclosures[ri].item(door).unwrap().w;
    let hinged_left = !prj.layout.enclosures[ri].item(door).unwrap().swing.right();
    let (hinge, turn) = if hinged_left { (600.0, 1.0) } else { (600.0 + width, -1.0) };
    let at_wall = |along: f32, into: f32| { let (s, r, n) = (w.start(), w.right(), w.normal); [s[0] + r[0] * along + n[0] * into, s[1] + r[1] * along + n[1] * into] };
    let in_swing = plant(&prj, at_wall(600.0 + width * 0.4, width * 0.4));
    let alarm = openecraft_core::installation::place(&mut prj, ri, "GEN.SMOKE-ALARM", in_swing).unwrap();
    let alarm_at = |prj: &Project| items(prj, &panel::site_poses(prj)).into_iter().find(|i| i.item == alarm).unwrap().at;
    let before = alarm_at(&prj);
    let on_arc = at_wall(hinge + turn * width * 0.6, width * 0.8);
    let (a, b) = (on_page(&prj, plant(&prj, on_arc)), on_page(&prj, plant(&prj, [on_arc[0] + w.right()[0] * 500.0, on_arc[1] + w.right()[1] * 500.0])));
    drag(&mut ed, &ctx, &mut prj, page, a, b);
    assert!((prj.layout.enclosures[ri].item(door).unwrap().x - 1100.0).abs() <= 20.0, "{}", prj.layout.enclosures[ri].item(door).unwrap().x);
    assert_eq!(alarm_at(&prj), before);
    assert!(matches!(ed.plan_selected, Some(openecraft_core::installation::PlanHit::Opening { item, .. }) if item == door));

    // A locked page stays as it is.
    prj.pages[page].locked = true;
    let at = socket_at(&prj);
    let (a, b) = (on_page(&prj, at), on_page(&prj, plant(&prj, [2000.0, 1500.0])));
    drag(&mut ed, &ctx, &mut prj, page, a, b);
    assert_eq!(socket_at(&prj), at);
}

/// Horizontal extent (min, max) of the text mesh drawn for `style`, in screen pixels.
fn drawn_text_extent(style: &TextStyle) -> (f32, f32) {
    let ctx = egui::Context::default();
    let mut extent = (0.0, 0.0);
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))), ..Default::default() };
    let run = |extent: &mut (f32, f32)| {
        ctx.run_ui(input.clone(), |ui| {
            let pal = Palette::new(false);
            let painter = ui.painter().clone();
            let mut d = EguiDraw { painter: &painter, origin: Pos2::ZERO, zoom: 4.0, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
            d.styled_text(p(100., 50.), "WIDE LETTERS", style, Ink::Line);
            let layer = ui.layer_id();
            let shapes: Vec<EShape> = ui.ctx().graphics(|g| g.get(layer).map(|l| l.all_entries().map(|c| c.shape.clone()).collect()).unwrap_or_default());
            let mut bounds = Rect::NOTHING;
            for shape in shapes {
                if let EShape::Mesh(mesh) = shape {
                    bounds = bounds.union(mesh.calc_bounds());
                }
            }
            *extent = (bounds.min.x, bounds.max.x);
        }).drop_without_applying_deltas();
    };
    // The first frame loads the fonts.
    run(&mut extent);
    run(&mut extent);
    extent
}

#[test]
fn width_factor_narrows_the_text_on_screen_around_its_anchor() {
    for h in [Anchor::Left, Anchor::Center, Anchor::Right] {
        let plain = TextStyle { width: 1.0, ..TextStyle::plain(5.0, h, VAnchor::Middle) };
        let narrow = TextStyle { width: 0.5, ..plain };
        // A plain text takes the mesh path only for an italic one: shear by 0 keeps the same layout.
        let plain = TextStyle { italic: true, ..plain };
        let narrow = TextStyle { italic: true, ..narrow };
        let (a0, a1) = drawn_text_extent(&plain);
        let (b0, b1) = drawn_text_extent(&narrow);
        let anchor = 400.0;
        assert!(((b1 - b0) / (a1 - a0) - 0.5).abs() < 0.05, "{h:?}: width {} against {}", b1 - b0, a1 - a0);
        let at = |lo: f32, hi: f32| match h { Anchor::Left => lo, Anchor::Center => (lo + hi) / 2.0, Anchor::Right => hi };
        assert!((at(a0, a1) - anchor).abs() < 8.0, "{h:?}: plain text anchored at {}", at(a0, a1));
        assert!((at(b0, b1) - anchor).abs() < 8.0, "{h:?}: narrow text anchored at {}", at(b0, b1));
    }
}

#[test]
fn object_snaps_pull_the_pointer_onto_points_of_the_drawing_when_on() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 1, a: p(10.3, 20.7), b: p(50.3, 20.7), ..Default::default() });
    let mut ed = Editor::default();
    let grid_point = ed.snap_pointer(&prj, 0, 1, p(30.9, 40.1), None);
    assert_eq!(grid_point, p(32.0, 40.0), "off by default: the grid");
    assert_eq!(ed.snap_found, None);
    ed.snap_kinds = ed.snap_kinds.toggled(SnapKind::Endpoint).toggled(SnapKind::Midpoint);
    assert_eq!(ed.snap_pointer(&prj, 0, 1, p(10.9, 21.1), None), p(10.3, 20.7));
    assert_eq!(ed.snap_found.map(|s| s.kind), Some(SnapKind::Endpoint));
    assert_eq!(ed.snap_pointer(&prj, 0, 1, p(30.0, 21.0), None), p(30.3, 20.7));
    assert_eq!(ed.snap_found.map(|s| s.kind), Some(SnapKind::Midpoint));
    assert_eq!(ed.snap_pointer(&prj, 0, 1, p(100.0, 100.0), None), p(100.0, 100.0), "nothing near: the grid");
}

#[test]
fn hit_test_on_a_page_of_50000_objects_stays_under_1_ms() {
    let mut prj = Project::default();
    prj.pages[0].wires = (0..50_000u64).map(|i| {
        let a = p((i % 250) as f32 * 8.0, (i / 250) as f32 * 8.0);
        Wire { id: i + 1, a, b: a + p(4.0, 0.0), ..Default::default() }
    }).collect();
    let ed = Editor { index_analysis: Some(1), ..Default::default() };
    assert_eq!(ed.hit(&prj, 0, p(2.0, 0.0)), Some(1));
    let started = std::time::Instant::now();
    let mut hits = 0;
    for i in 0..1000u64 {
        hits += ed.hit(&prj, 0, p((i % 250) as f32 * 8.0 + 2.0, (i / 250) as f32 * 8.0 + 0.2)).is_some() as usize;
    }
    let each = started.elapsed().as_secs_f64(); // 1000 hits: seconds in total are ms each
    assert_eq!(hits, 1000);
    let limit = if cfg!(debug_assertions) { 25.0 } else { 1.0 };
    assert!(each < limit, "{each} ms per hit test");
}

#[test]
fn paste_on_another_page_keeps_the_coordinates() {
    let mut prj = Project::default();
    let b = ops::add_page(&mut prj, PageKind::Schematic, 1);
    let c = ops::add_page(&mut prj, PageKind::Schematic, 2);
    prj.pages[0].wires.push(Wire { id: 500, a: p(100.0, 100.0), b: p(100.0, 140.0), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor::default();
    let copied = ops::copy(&prj.pages[0], &BTreeSet::from([500]));
    let text = copied.to_text();
    ed.copied(copied, text.clone(), prj.pages[0].id);
    ed.hover = Some(p(200.0, 200.0));
    // What comes back from the clipboard: read from its text, with a line end added.
    let pasted_text = format!("{text}\r\n");
    let clip = Clip::from_text(&pasted_text).unwrap();
    let wire = |prj: &Project, page: usize, ids: &BTreeSet<u64>| prj.pages[page].wires.iter().find(|w| ids.contains(&w.id)).map(|w| (w.a, w.b)).unwrap();
    // On its own page at the pointer, as before.
    assert_eq!(ed.paste_at(&prj, 0, &clip, &pasted_text), p(200.0, 200.0));
    // On another page where it was on its own; there again at the pointer.
    let ids = ed.paste(&mut prj, b, &clip, &pasted_text);
    assert_eq!(wire(&prj, b, &ids), (p(100.0, 100.0), p(100.0, 140.0)));
    assert_eq!(ed.paste_at(&prj, b, &clip, &pasted_text), p(200.0, 200.0));
    // Back on the page it was copied from: at the pointer, not on top of the original.
    let ids = ed.paste(&mut prj, 0, &clip, &pasted_text);
    assert_eq!(wire(&prj, 0, &ids).0, p(200.0, 200.0));
    // A third page: its own coordinates again.
    assert_eq!(ed.paste_at(&prj, c, &clip, &pasted_text), p(100.0, 100.0));
    // A clip of another program keeps its coordinates on any page, but not beyond the
    // drawing area.
    let mut other = clip.clone();
    other.wires[0].b = p(100.0, 120.0);
    let other_text = other.to_text();
    assert_eq!(ed.paste_at(&prj, 0, &other, &other_text), p(100.0, 100.0));
    other.wires[0].b = p(100.0, 900.0);
    assert_eq!(ed.paste_at(&prj, 0, &other, &other.to_text()), p(200.0, 200.0));
    // Pasted, it lies there: on that page again at the pointer.
    other.wires[0].b = p(100.0, 120.0);
    ed.paste(&mut prj, c, &other, &other_text);
    assert_eq!(ed.paste_at(&prj, c, &other, &other_text), p(200.0, 200.0));
    assert_eq!(ed.paste_at(&prj, b, &other, &other_text), p(100.0, 100.0));
}

#[test]
fn paste_after_undo_goes_to_the_coordinates_again() {
    let mut prj = Project::default();
    let b = ops::add_page(&mut prj, PageKind::Schematic, 1);
    prj.pages[0].wires.push(Wire { id: 500, a: p(100.0, 100.0), b: p(100.0, 140.0), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor::default();
    let clip = ops::copy(&prj.pages[0], &BTreeSet::from([500]));
    let text = clip.to_text();
    ed.copied(clip.clone(), text.clone(), prj.pages[0].id);
    ed.hover = Some(p(200.0, 200.0));
    let before = prj.clone();
    ed.paste(&mut prj, b, &clip, &text);
    assert_eq!(ed.paste_at(&prj, b, &clip, &text), p(200.0, 200.0));
    // Undo restores the project as it was: the page holds no copy of the clip any more.
    prj = before;
    assert_eq!(ed.paste_at(&prj, b, &clip, &text), p(100.0, 100.0));
    let ids = ed.paste(&mut prj, b, &clip, &text);
    assert!(prj.pages[b].wires.iter().any(|w| ids.contains(&w.id) && w.a == p(100.0, 100.0)));
    // Deleted by hand: the same.
    ops::delete(&mut prj.pages[b], &ids);
    assert_eq!(ed.paste_at(&prj, b, &clip, &text), p(100.0, 100.0));
}

#[test]
fn the_page_copied_from_is_forgotten_with_its_project() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 500, a: p(100.0, 100.0), b: p(100.0, 140.0), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor::default();
    let clip = ops::copy(&prj.pages[0], &BTreeSet::from([500]));
    let text = clip.to_text();
    ed.copied(clip.clone(), text.clone(), prj.pages[0].id);
    ed.hover = Some(p(200.0, 200.0));
    assert_eq!(ed.paste_at(&prj, 0, &clip, &text), p(200.0, 200.0));
    // Another project, its first page with the same id.
    let other = Project::default();
    assert_eq!(other.pages[0].id, prj.pages[0].id);
    ed.project_replaced();
    assert_eq!(ed.paste_at(&other, 0, &clip, &text), p(100.0, 100.0));
}

#[test]
fn a_symbol_whose_graphic_leaves_the_drawing_area_is_pasted_at_the_pointer() {
    let mut prj = Project::default();
    let b = ops::add_page(&mut prj, PageKind::Schematic, 1);
    let area = openecraft_core::frame::of_page(&prj, b).area();
    let graphic = prj.symbol("coil").expect("coil").bounds;
    assert!(graphic.max.x > 1.0);
    let ed = Editor { hover: Some(p(200.0, 200.0)), ..Default::default() };
    let place = |prj: &mut Project, x: f32| {
        prj.pages[0].symbols = vec![coil(500, p(x, area.min.y + 100.0), "-K1")];
        ops::copy(&prj.pages[0], &BTreeSet::from([500]))
    };
    // Its insertion point lies in the drawing area, its graphic beyond the border.
    let over = place(&mut prj, area.max.x - graphic.max.x / 2.0);
    assert_eq!(ed.paste_at(&prj, b, &over, &over.to_text()), p(200.0, 200.0));
    let inside = place(&mut prj, area.max.x - graphic.max.x - 1.0);
    assert_eq!(ed.paste_at(&prj, b, &inside, &inside.to_text()), inside.bounds().min);
}

#[test]
fn ctrl_c_and_ctrl_v_paste_on_another_page_at_the_coordinates() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    let b = ops::add_page(&mut prj, PageKind::Schematic, 1);
    let (a, z) = (p(100.0, 100.0), p(100.0, 140.0));
    prj.pages[0].wires.push(Wire { id: 500, a, b: z, ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor { selection: BTreeSet::from([500]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Copy]);
    let text = ed.clip_text.clone();
    assert!(!text.is_empty());
    frame(&mut ed, &ctx, &mut prj, b, vec![Event::Paste(format!("{text}\r\n"))]);
    assert_eq!(prj.pages[b].wires.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>(), [(a, z)]);
    // Once more on that page: not on top of the first copy.
    frame(&mut ed, &ctx, &mut prj, b, vec![Event::Paste(text)]);
    assert_eq!(prj.pages[b].wires.len(), 2);
    assert_ne!((prj.pages[b].wires[1].a, prj.pages[b].wires[1].b), (a, z));
}

/// #850: Ctrl + C and Ctrl + V copy a device with all its parts, in the project and into
/// another project that lacks the parts.
#[test]
fn ctrl_c_and_ctrl_v_keep_the_parts_of_a_device() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 500, sym: "coil".into(), tag: "-K1".into(), pos: p(100.0, 100.0), ..Default::default() });
    prj.parts.extend(["X.1", "X.2"].map(|n| Part { number: n.into(), ..Default::default() }));
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false, ..Default::default() }, PartRef { number: "X.2".into(), count: 2, total: false, ..Default::default() }];
    prj.devices.insert("-K1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor { selection: BTreeSet::from([500]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Copy]);
    let text = ed.clip_text.clone();
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text.clone())]);
    assert_eq!(prj.devices.get("-K2").map(|d| PartRef::materials(&d.parts)), Some(PartRef::materials(&parts)));
    assert_eq!(PartRef::materials(&prj.devices["-K1"].parts), PartRef::materials(&parts));
    let mut other = Project::default();
    frame(&mut Editor::default(), &ctx, &mut other, 0, vec![Event::Paste(text)]);
    assert_eq!(other.devices.get("-K1").map(|d| PartRef::materials(&d.parts)), Some(PartRef::materials(&parts)));
    assert_eq!(other.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["X.1", "X.2"]);
}

/// Review of #863: a contact copied without its coil becomes a device of its own with no
/// parts; the bill of materials does not count the contactor again.
#[test]
fn a_contact_copied_without_its_coil_brings_no_parts() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 500, sym: "coil".into(), tag: "-K1".into(), pos: p(100.0, 100.0), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 501, sym: "no".into(), tag: "-K1".into(), pos: p(200.0, 100.0), ..Default::default() });
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false, ..Default::default() }];
    prj.devices.insert("-K1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor { selection: BTreeSet::from([501]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Copy]);
    let text = ed.clip_text.clone();
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text)]);
    let copy = prj.pages[0].symbols.iter().find(|s| ed.selection.contains(&s.id)).unwrap().tag.clone();
    assert_ne!(copy, "-K1");
    assert!(prj.devices.get(&copy).is_none_or(|d| d.parts.is_empty()));
    assert_eq!(PartRef::materials(&prj.devices["-K1"].parts), PartRef::materials(&parts));
}

/// Review of #863: Ctrl + X and Ctrl + V in one project move the items: the device keeps
/// its tag and parts and the wires their cable, with no second cable or device.
#[test]
fn ctrl_x_and_ctrl_v_move_a_device_and_the_wires_of_a_cable() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 500, sym: "coil".into(), tag: "-K1".into(), pos: p(100.0, 100.0), ..Default::default() });
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false, ..Default::default() }];
    prj.devices.insert("-K1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    prj.cables.push(Cable { id: 400, tag: "-W1".into(), part: "C.1".into(), length: 5.0, ..Default::default() });
    let mut w = Wire { id: 501, a: p(200.0, 100.0), b: p(200.0, 140.0), ..Default::default() };
    w.set_cable("-W1");
    prj.pages[0].wires.push(w);
    prj.fix_next_id();
    let mut ed = Editor { selection: BTreeSet::from([500, 501]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Cut]);
    assert!(prj.pages[0].symbols.is_empty());
    let text = ed.clip_text.clone();
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text)]);
    assert_eq!(prj.pages[0].symbols.iter().map(|s| s.tag.as_str()).collect::<Vec<_>>(), ["-K1"]);
    assert_eq!(prj.devices.keys().map(String::as_str).collect::<Vec<_>>(), ["-K1"]);
    assert_eq!(PartRef::materials(&prj.devices["-K1"].parts), PartRef::materials(&parts));
    assert_eq!(prj.cables.iter().map(|c| c.tag.as_str()).collect::<Vec<_>>(), ["-W1"]);
    assert_eq!(prj.pages[0].wires.iter().map(|w| w.cable.as_str()).collect::<Vec<_>>(), ["-W1"]);
}

/// Review of #863: a coil cut and pasted while its contacts stay placed is moved: it keeps
/// its tag, and no second device with the parts of the contactor appears.
#[test]
fn ctrl_x_and_ctrl_v_move_a_coil_whose_contacts_stay() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 500, sym: "coil".into(), tag: "-K1".into(), pos: p(100.0, 100.0), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 501, sym: "no".into(), tag: "-K1".into(), pos: p(200.0, 100.0), ..Default::default() });
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false, ..Default::default() }];
    prj.devices.insert("-K1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    prj.fix_next_id();
    let mut ed = Editor { selection: BTreeSet::from([500]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Cut]);
    let text = ed.clip_text.clone();
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text)]);
    assert_eq!(prj.pages[0].symbols.iter().map(|s| s.tag.as_str()).collect::<Vec<_>>(), ["-K1", "-K1"]);
    assert_eq!(prj.devices.keys().map(String::as_str).collect::<Vec<_>>(), ["-K1"]);
    assert_eq!(PartRef::materials(&prj.devices["-K1"].parts), PartRef::materials(&parts));
}

/// A main function cut beside an auxiliary one of its device comes back as the main function of the same device, though
/// the edit of the cut made the other one the main function meanwhile.
#[test]
fn ctrl_x_and_ctrl_v_move_a_main_function_beside_an_auxiliary_one() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    let coil = |id: u64, x: f32, auxiliary: bool| SymbolInst { id, sym: "coil".into(), tag: "-K1".into(), pos: p(x, 100.0), auxiliary, ..Default::default() };
    prj.pages[0].symbols.extend([coil(500, 100.0, false), coil(501, 200.0, true)]);
    prj.devices.insert("-K1".into(), DeviceData { parts: vec![PartRef { number: "X.1".into(), count: 1, total: false, ..Default::default() }], ..Default::default() });
    prj.fix_next_id();
    let before = prj.clone();
    let mut ed = Editor { selection: BTreeSet::from([500]), ..Default::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Cut]);
    openecraft_core::placements::changes(&prj, &before).apply(&mut prj, &before);
    assert!(!prj.pages[0].symbols[0].auxiliary);
    let text = ed.clip_text.clone();
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text.clone())]);
    let roles = |prj: &Project| prj.pages[0].symbols.iter().map(|s| (s.tag.clone(), s.auxiliary)).collect::<Vec<_>>();
    assert_eq!(roles(&prj), [("-K1".to_string(), true), ("-K1".to_string(), false)]);
    // Pasted again it is a copy.
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::Paste(text)]);
    assert_eq!(roles(&prj)[2], ("-K2".to_string(), false));
}

/// Review of #429: a symbol being placed snaps from its connection points (they land on
/// the grid and on the snap lines of wire ends); object snaps do not move its origin.
#[test]
fn object_snaps_leave_the_pin_snap_of_a_symbol_being_placed() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 1, a: p(10.3, 20.7), b: p(50.3, 20.7), ..Default::default() });
    let mut ed = Editor::default();
    let near_midpoint = p(30.0, 21.0);
    let by_pins = ed.snap_pointer(&prj, 0, 1, near_midpoint, Some(("coil", true)));
    ed.snap_kinds = SnapKinds::default().toggled(SnapKind::Midpoint).toggled(SnapKind::Endpoint).toggled(SnapKind::Intersection);
    for placing in [Some(("coil", true)), Some(("coil", false)), Some(("no", true))] {
        let off = { let mut plain = Editor::default(); plain.snap_pointer(&prj, 0, 1, near_midpoint, placing) };
        assert_eq!(ed.snap_pointer(&prj, 0, 1, near_midpoint, placing), off, "{placing:?}");
        assert_eq!(ed.snap_found, None, "no snap marker while placing");
    }
    assert_eq!(ed.snap_pointer(&prj, 0, 1, near_midpoint, Some(("coil", true))), by_pins);
    assert_ne!(by_pins, p(30.3, 20.7), "the origin is not pulled onto the midpoint");
    // Without a symbol the snap still applies.
    assert_eq!(ed.snap_pointer(&prj, 0, 1, near_midpoint, None), p(30.3, 20.7));
}

/// Review of #429: an edit that is not committed yet keeps the analysis (the pointer is
/// down or a field has the focus); hits still find the items where they are now.
#[test]
fn hits_follow_an_edit_not_committed_yet() {
    let ctx = egui::Context::default();
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 1, a: p(10.0, 10.0), b: p(50.0, 10.0), ..Default::default() });
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let mut ed = Editor::default();
    let run = |ed: &mut Editor, prj: &mut Project, events: Vec<Event>| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, &idx, &an);
        });
        out.textures_delta.clear();
    };
    run(&mut ed, &mut prj, vec![]);
    assert_eq!(ed.hit(&prj, 0, p(30.0, 10.0)), Some(1));
    // The pointer goes down; meanwhile the wire moves (as a field of the properties
    // would move it) without a new analysis.
    run(&mut ed, &mut prj, vec![Event::PointerMoved(pos2(1190.0, 790.0)), button(pos2(1190.0, 790.0), true)]);
    prj.pages[0].wires[0].a = p(10.0, 80.0);
    prj.pages[0].wires[0].b = p(50.0, 80.0);
    run(&mut ed, &mut prj, vec![]);
    assert_eq!(ed.hit(&prj, 0, p(30.0, 80.0)), Some(1), "found where it is now");
    assert_eq!(ed.hit(&prj, 0, p(30.0, 10.0)), None, "not where it was");
}

#[test]
fn a_running_simulation_colours_the_wires_and_draws_the_conducting_paths() {
    use openecraft_core::simulation::{live, Circuit, Run};
    let mut prj = openecraft_core::sample::example("self_holding_relay").unwrap();
    let page = prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    let idx = Index::build(&prj);
    let an = Analysis::build(&prj);
    let run = Run::new(Circuit::build(&prj, &an.netlist));
    let state = live::page(&run, &prj, &an.netlist, page);
    assert!(!state.paths.is_empty(), "the stop button conducts at rest");
    let (mut ed, ctx) = (Editor::default(), egui::Context::default());
    let color = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    let lines = |ed: &mut Editor, prj: &mut Project, c: [u8; 3], wide: bool| {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, &idx, &an);
        });
        out.textures_delta.clear();
        let width = render::WIRE_W * ed.zoom * 1.5;
        out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == color(c) && (stroke.width > width) == wide)).count()
    };
    assert_eq!(lines(&mut ed, &mut prj, live::LIVE, false), 0);
    ed.selection = prj.pages[page].wires.iter().map(|w| w.id).collect();
    ed.live = Some(state.clone());
    assert!(lines(&mut ed, &mut prj, live::LIVE, false) > 0, "live wires, also the selected ones");
    assert!(lines(&mut ed, &mut prj, live::RETURN, false) > 0);
    assert_eq!(lines(&mut ed, &mut prj, live::LIVE, true), state.paths.iter().filter(|p| p.2 == Ink::Color(live::LIVE)).count());
}

#[test]
fn a_second_page_gets_the_settings_and_takes_over_the_tool() {
    let mut main = Editor { show_grid: false, grid: 2.0, autoroute: true, active_layer: "EPLAN100".into(), ..Default::default() };
    main.zoom = 7.0;
    main.selection.insert(5);
    main.clip_text = "copied".into();
    let mut second = main.for_second_page();
    assert_eq!((second.show_grid, second.grid, second.autoroute), (false, 2.0, true));
    assert_eq!(second.active_layer, "EPLAN100");
    assert_eq!(second.clip_text, "copied", "copy on one page, paste on the other");
    assert!(second.selection.is_empty() && second.fit_pending, "a view and a selection of its own");

    // The wire tool chosen on the page goes along when the second page is clicked.
    main.set_tool(Tool::Wire);
    main.place_tag = Some("-K1".into());
    second.selection.insert(9);
    second.linked.insert(3);
    second.zoom = 1.5;
    main.hand_over(&mut second);
    assert_eq!(second.tool, Tool::Wire);
    assert_eq!(second.place_tag.as_deref(), Some("-K1"));
    assert!(second.selection.is_empty(), "a tool other than selecting starts without a selection");
    assert!(second.linked.is_empty(), "the page worked in shows its own selection");
    assert_eq!(second.zoom, 1.5, "the view stays");
    assert_eq!(main.tool, Tool::Select);
    assert_eq!(main.place_tag, None);
    assert_eq!(main.zoom, 7.0);

    // Selecting: the selection of the page clicked stays.
    second.set_tool(Tool::Select);
    second.selection.insert(9);
    second.hand_over(&mut main);
    assert_eq!(second.selection, BTreeSet::from([9]));

    // Picking the base point and the coordinate window go along like the tool.
    main.coords.picking_base = true;
    main.coords.open_entry();
    main.hand_over(&mut second);
    assert!(second.coords.picking_base && second.coords.entry.is_some());
    assert!(!main.coords.picking_base && main.coords.entry.is_none());
}

#[test]
fn the_arrow_keys_step_by_the_increment() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(8, p(104.0, 140.0), "-K2"));
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { autoconnect: false, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    ed.selection = BTreeSet::from([8]);
    ed.coords.increment = Some(0.5);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowRight)]);
    assert_eq!(prj.pages[0].symbols[0].pos, p(104.5, 140.0));
    ed.coords.increment = None;
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowLeft)]);
    assert_eq!(prj.pages[0].symbols[0].pos, p(100.5, 140.0), "the grid size without an increment");
}

#[test]
fn a_base_point_picked_while_placing_snaps_to_the_point_not_to_the_symbol() {
    let mut prj = Project::default();
    // A wire end off the grid: the pointer snaps onto it, a symbol to place by its pins.
    prj.pages[0].wires.push(Wire { id: 500, a: p(101.0, 99.0), b: p(101.0, 140.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Place("coil"));
    ed.coords.picking_base = true;
    click(&mut ed, &ctx, &mut prj, 0, p(101.0, 99.0));
    assert_eq!(ed.coords.base_on(prj.pages[0].id), Some(p(101.0, 99.0)));
    assert!(prj.pages[0].symbols.is_empty(), "nothing placed");
}

#[test]
fn cancel_step_cancels_picking_then_the_shape_then_nothing() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Wire);
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    ed.coords.picking_base = true;
    assert!(ed.cancel_step() && !ed.coords.picking_base);
    assert!(ed.busy(), "the wire stays started");
    assert!(ed.cancel_step() && !ed.busy(), "the wire is dropped");
    assert_eq!(ed.tool, Tool::Wire, "the tool stays");
    assert!(!ed.cancel_step(), "nothing left: the window closes");
}

#[test]
fn another_tool_or_cancel_ends_picking_the_base_point() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.coords.picking_base = true;
    ed.set_tool(Tool::Line);
    assert!(!ed.coords.picking_base);
    // The new tool gets the first click.
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    assert!(ed.busy() && ed.coords.base.is_none());
    ed.coords.picking_base = true;
    ed.cancel();
    assert!(!ed.coords.picking_base && !ed.busy());
}

#[test]
fn a_picked_base_point_belongs_to_its_page_and_no_tool_sees_the_click() {
    let mut prj = Project::default();
    ops::add_page(&mut prj, PageKind::Schematic, 1);
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Line);
    ed.coords.picking_base = true;
    click(&mut ed, &ctx, &mut prj, 0, p(40.0, 40.0));
    let (first, second) = (prj.pages[0].id, prj.pages[1].id);
    assert_eq!(ed.coords.base_on(first), Some(p(40.0, 40.0)));
    assert_eq!(ed.coords.base_on(second), None, "the origin on the other pages");
    assert!(!ed.coords.picking_base);
    // The line tool did not take the click as its start point.
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 40.0));
    assert!(prj.pages[0].graphics().shapes().is_empty());
    // A typed base point is one too, measured from the base point shown before.
    ed.coords.picking_base = true;
    ed.typed = ed.coords.parse(first, "10 0", None);
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(ed.coords.base_on(first), Some(p(50.0, 40.0)));
    assert!(prj.pages[0].graphics().shapes().is_empty());
    // Select tool: the click is no click for the application (simulation, review).
    ed.set_tool(Tool::Select);
    ed.coords.picking_base = true;
    let at = ed.w2s(SCREEN, p(60.0, 60.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(at, true)]);
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![button(at, false)]);
    assert_eq!(out.clicked, None);
    assert_eq!(ed.coords.base_on(first), Some(p(60.0, 60.0)));
}

#[test]
fn enter_on_the_empty_coordinate_field_ends_the_polyline() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Polyline);
    for q in [p(40.0, 40.0), p(80.0, 40.0), p(80.0, 80.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    ed.coords.finish = true;
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert!(!ed.coords.finish);
    assert_eq!(prj.pages[0].graphics().shapes().len(), 1);
}

#[test]
fn a_new_project_forgets_the_base_point() {
    let mut ed = Editor::default();
    ed.coords.set_base(1, p(40.0, 40.0));
    ed.coords.picking_base = true;
    ed.coords.open_entry();
    ed.coords.increment = Some(1.0);
    ed.project_replaced();
    assert_eq!((ed.coords.base, ed.coords.picking_base, ed.coords.entry.is_none()), (None, false, true));
    assert_eq!(ed.coords.increment, Some(1.0), "the user's setting stays");
}

#[test]
fn symbols_of_the_devices_selected_elsewhere_are_drawn_highlighted() {
    let ctx = egui::Context::default();
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let id = prj.pages[page].symbols[0].id;
    let mut ed = Editor::default();
    ed.linked.insert(id);
    frame(&mut ed, &ctx, &mut prj, page, Vec::new());
    assert!(ed.linked.contains(&id) && ed.selection.is_empty(), "drawn without selecting it");
}

#[test]
fn drawn_items_are_hit_framed_and_found_in_a_clip_through_the_graphics_accessors() {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.graphics_mut().shapes_mut().push(Shape { id: 1, kind: ShapeKind::Rect, a: p(10., 10.), b: p(30., 20.), ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 2, a: p(10., 60.), b: p(50., 60.), ..Default::default() });
    pg.graphics_mut().images_mut().push(ImageItem { id: 3, a: p(100., 100.), b: p(140., 130.), ..Default::default() });
    pg.texts.push(TextItem { id: 4, pos: p(200., 200.), text: "A".into(), ..Default::default() });
    pg.symbols.push(coil(5, p(250., 100.), "-K1"));
    let ed = Editor { zoom: 8., ..Default::default() };
    let line = graphics::dim_geom(&prj.pages[0].graphics().dimensions()[0]).line;
    for (at, id, what) in [(p(10., 15.), 1, "shape outline"), ((line.0 + line.1) * 0.5, 2, "dimension line"), (p(120., 115.), 3, "image"), (p(250., 100.), 5, "symbol")] {
        assert_eq!(ed.hit(&prj, 0, at), Some(id), "hover hit: {what}");
        assert_eq!(ed.hit_for_action(&prj, 0, at), Some(id), "action hit: {what}");
    }
    let symbols = prj.symbol_table();
    let page = &prj.pages[0];
    assert_eq!(ready_bounds(&symbols, page, 1), Some(R::from_points(p(10., 10.), p(30., 20.))), "frame of the shape");
    let dim = ready_bounds(&symbols, page, 2).expect("frame of the dimension");
    for q in [p(10., 60.), p(50., 60.), line.0, line.1] {
        assert!(dim.expand(0.001).contains(q), "the frame of the dimension holds its ends and its line");
    }
    assert_eq!(ready_bounds(&symbols, page, 3), Some(R::from_points(p(100., 100.), p(140., 130.))), "frame of the image");
    for id in [4, 5] {
        assert!(ready_bounds(&symbols, page, id).is_some(), "item {id} is framed");
        assert_eq!(ready_bounds(&symbols, page, id), ops::item_bounds(&symbols, page, id), "item {id} is framed as ops frames it");
    }
    assert_eq!(ready_bounds(&symbols, page, 99), None, "no item, no frame");
    let drawn = ops::copy(page, &BTreeSet::from([1, 3]));
    assert!(holds_copy(page, &drawn) && holds_drawn_copy(page, &drawn), "a clip of drawn items on the page holds a drawn copy");
    let text = ops::copy(page, &BTreeSet::from([4]));
    assert!(holds_copy(page, &text), "the text is on the page");
    assert!(!holds_drawn_copy(page, &text), "a clip without drawn items holds no drawn copy");
}

// While the drawn fields of a page are loaded (always, until a later part of PR 7 can keep
// them on disk), `ready_bounds` is `ops::item_bounds`; its branch for fields that are not
// loaded cannot be reached by a test yet, as `graphics_ready` never returns none. The hit
// test is covered for that state through `hit_with`.

/// Each kind of item known today, framed as ops frames it (a new kind is not seen here).
#[test]
fn ready_bounds_frames_each_kind_of_item_of_today_as_ops_does() {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.symbols.push(coil(1, p(250., 100.), "-K1"));
    pg.wires.push(Wire { id: 2, a: p(10., 150.), b: p(60., 150.), ..Default::default() });
    pg.texts.push(TextItem { id: 3, pos: p(200., 200.), text: "A".into(), ..Default::default() });
    pg.junctions.push(Junction { id: 4, pos: p(30., 150.), ..Default::default() });
    pg.conn_defs.push(ConnDef { id: 5, pos: p(50., 150.), ..Default::default() });
    pg.structure_boxes.push(StructureBox { id: 6, a: p(300., 10.), b: p(380., 60.), ..Default::default() });
    pg.cable_defs.push(CableDef { id: 7, a: p(100., 180.), b: p(140., 180.), ..Default::default() });
    pg.graphics_mut().shapes_mut().push(Shape { id: 8, kind: ShapeKind::Rect, a: p(10., 10.), b: p(30., 20.), ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 9, a: p(10., 60.), b: p(50., 60.), ..Default::default() });
    pg.graphics_mut().images_mut().push(ImageItem { id: 10, a: p(100., 100.), b: p(140., 130.), ..Default::default() });
    pg.regions.push(openecraft_core::model::region::Region { id: 11, polygon: vec![p(400., 10.), p(480., 10.), p(440., 70.)], ..Default::default() });
    let symbols = prj.symbol_table();
    let page = &prj.pages[0];
    let ids = ops::all_ids(page);
    assert_eq!(ids.iter().copied().collect::<BTreeSet<_>>(), (1..=11).collect(), "the page holds an item of every kind ops knows");
    for id in ids {
        let bounds = ops::item_bounds(&symbols, page, id);
        assert!(bounds.is_some(), "ops frames item {id}");
        assert_eq!(ready_bounds(&symbols, page, id), bounds, "item {id} is framed as ops frames it");
    }
}

#[test]
fn ready_bounds_frames_an_id_shared_by_a_shape_and_a_connection_definition_as_ops_does() {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.graphics_mut().shapes_mut().push(Shape { id: 5, kind: ShapeKind::Rect, a: p(10., 10.), b: p(30., 20.), ..Default::default() });
    pg.conn_defs.push(ConnDef { id: 5, pos: p(200., 150.), ..Default::default() });
    let symbols = prj.symbol_table();
    let page = &prj.pages[0];
    assert_eq!(ready_bounds(&symbols, page, 5), ops::item_bounds(&symbols, page, 5));
    assert_eq!(ready_bounds(&symbols, page, 5), Some(R::from_points(p(10., 10.), p(30., 20.))), "the shape is framed, as before Verify renumbers");
}

#[test]
fn without_the_drawn_fields_the_hit_test_skips_drawn_items_and_finds_the_others() {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.graphics_mut().shapes_mut().push(Shape { id: 1, kind: ShapeKind::Rect, a: p(10., 10.), b: p(30., 20.), ..Default::default() });
    pg.graphics_mut().images_mut().push(ImageItem { id: 3, a: p(100., 100.), b: p(140., 130.), ..Default::default() });
    pg.symbols.push(coil(5, p(250., 100.), "-K1"));
    let ed = Editor { zoom: 8., ..Default::default() };
    let drawn = Some(prj.pages[0].graphics());
    for (at, id) in [(p(10., 15.), 1), (p(120., 115.), 3)] {
        assert_eq!(ed.hit_with(&prj, 0, at, drawn), Some(id), "item {id} with the drawn fields");
        assert_eq!(ed.hit_with(&prj, 0, at, None), None, "item {id} without the drawn fields");
    }
    assert_eq!(ed.hit_with(&prj, 0, p(250., 100.), None), Some(5), "a symbol is hit without the drawn fields");
}

#[test]
fn leaving_the_page_ends_the_wire_begun_and_the_selection() {
    let mut ed = Editor { tool: Tool::Wire, wire_start: Some(p(10., 10.)), pts: vec![p(20., 20.)], ..Default::default() };
    ed.selection.insert(7);
    assert!(ed.busy());
    ed.leave_page();
    assert!(!ed.busy() && ed.selection.is_empty());
    assert_eq!(ed.tool, Tool::Wire, "the tool stays chosen");
}

#[test]
fn the_region_tool_draws_an_outline_of_any_shape_and_selects_it() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Region);
    assert!(ed.hint().contains("region"), "{}", ed.hint());
    // An L of six corners; clicking the first corner again closes the outline without a seventh.
    for q in [p(40.0, 40.0), p(120.0, 40.0), p(120.0, 80.0), p(80.0, 80.0), p(80.0, 120.0), p(40.0, 120.0), p(40.0, 40.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    let r = &prj.pages[0].regions[0];
    assert_eq!(r.polygon.len(), 6);
    assert_eq!(ed.selection, BTreeSet::from([r.id]));
    assert!(out.open_properties);
    // Two corners are no region: nothing is added and the reason is told.
    for q in [p(200.0, 40.0), p(240.0, 40.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(prj.pages[0].regions.len(), 1);
    assert_eq!(out.message, Some(openecraft_core::model::region::Fault::TooFewCorners.message()));
}

#[test]
fn a_region_is_picked_at_its_outline_and_reshaped_by_its_corners() {
    use openecraft_core::model::region::Region;
    let mut prj = Project::default();
    prj.pages[0].regions.push(Region { id: 8, polygon: vec![p(40.0, 40.0), p(120.0, 40.0), p(120.0, 100.0), p(40.0, 100.0)], ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    // Inside, away from the outline, a click picks nothing; on the outline the region.
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 70.0));
    assert!(ed.selection.is_empty(), "{:?}", ed.selection);
    click(&mut ed, &ctx, &mut prj, 0, p(80.0, 40.0));
    assert_eq!(ed.selection, BTreeSet::from([8]));
    // Its corner grip moves that corner only.
    drag(&mut ed, &ctx, &mut prj, 0, p(120.0, 100.0), p(140.0, 120.0));
    assert_eq!(prj.pages[0].regions[0].polygon, vec![p(40.0, 40.0), p(120.0, 40.0), p(140.0, 120.0), p(40.0, 100.0)]);
}

/// Regions review: the region drawn last stayed selected while the next one was drawn, and
/// Backspace there deleted it.
#[test]
fn keys_pressed_while_a_region_is_drawn_leave_the_one_before_alone() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Region);
    for q in [p(40.0, 40.0), p(120.0, 40.0), p(120.0, 120.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(ed.selection.len(), 1);
    click(&mut ed, &ctx, &mut prj, 0, p(200.0, 40.0));
    assert!(ed.selection.is_empty(), "{:?}", ed.selection);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Backspace)]);
    assert_eq!(prj.pages[0].regions.len(), 1);
}

/// Regions review: an outline whose closing edge crosses it was dropped with all its corners.
#[test]
fn a_refused_region_keeps_its_corners_to_be_continued() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Region);
    // The edge back from the last corner to the first crosses the one at x = 120.
    for q in [p(40.0, 40.0), p(120.0, 40.0), p(120.0, 120.0), p(200.0, 140.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert!(prj.pages[0].regions.is_empty());
    assert_eq!(out.message, Some(openecraft_core::model::region::Fault::Crosses.message()));
    // Led around below it the outline is a region.
    for q in [p(200.0, 160.0), p(40.0, 160.0)] {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(prj.pages[0].regions[0].polygon.len(), 6);
    assert!(!ed.busy());
}

#[test]
fn the_status_line_names_the_region_under_the_pointer() {
    use openecraft_core::model::region::Region;
    let mut prj = Project::default();
    prj.pages[0].regions.push(Region { id: 8, name: "Field".into(), polygon: vec![p(40.0, 40.0), p(120.0, 40.0), p(120.0, 100.0), p(40.0, 100.0)], ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let at = ed.w2s(SCREEN, p(80.0, 40.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
    assert!(ed.status.ends_with("Region Field"), "{}", ed.status);
}

#[test]
fn the_status_line_names_a_further_placement_with_the_number_of_its_terminal() {
    use openecraft_core::model::SymbolInst;
    let mut prj = Project::default();
    let symbol = |id: u64, x: f32| SymbolInst { id, sym: "term".into(), tag: "-X1".into(), pos: p(x, 60.0), ..Default::default() };
    prj.pages[0].symbols = vec![SymbolInst { label: "47".into(), ..symbol(8, 60.0) }, SymbolInst { function: 8, ..symbol(9, 120.0) }];
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    for x in [60.0, 120.0] {
        let at = ed.w2s(SCREEN, p(x, 60.0));
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(at)]);
        assert!(ed.status.contains("-X1") && ed.status.ends_with(" 47"), "{}", ed.status);
    }
}

#[test]
fn leaving_the_page_hides_the_keyboard_cursor_so_the_next_toggle_shows_it() {
    let mut ed = Editor::default();
    ed.key_cursor.toggle();
    ed.key_cursor.at = Some((1, p(10., 10.)));
    ed.leave_page();
    assert!(!ed.key_cursor.active(), "the command is not drawn as on over the next page");
    assert_eq!(ed.key_cursor.on(1), None, "coming back does not bring the old point");
    ed.key_cursor.toggle();
    assert!(ed.key_cursor.active(), "one toggle shows it on the next page");
}

fn shift_key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT }
}

/// The keyboard cursor of page 0 put at `q`.
fn cursor_at(ed: &mut Editor, prj: &Project, q: P) {
    ed.key_cursor.at = Some((prj.pages[0].id, q));
}

#[test]
fn arrows_without_a_selection_show_and_move_the_keyboard_cursor_by_the_increment() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let page = prj.pages[0].id;
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowRight)]);
    let first = ed.key_cursor.on(page).expect("the first arrow shows the cursor");
    assert_eq!(first, first.snap(ed.grid), "on the steps of the grid");
    assert_eq!(ed.hover, Some(first), "the status bar follows the cursor");
    ed.coords.increment = Some(1.0);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowRight)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowDown)]);
    assert_eq!(ed.key_cursor.on(page), Some(first + p(1.0, 1.0)));
    assert!(prj.pages[0].symbols.is_empty() && prj.pages[0].wires.is_empty());
}

#[test]
fn arrows_move_the_selection_until_the_keyboard_cursor_is_shown() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.selection = BTreeSet::from([7]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowLeft)]);
    assert_eq!(prj.pages[0].symbols[0].pos, p(96.0, 100.0), "the selection moves");
    assert!(ed.key_cursor.at.is_none());
    cursor_at(&mut ed, &prj, p(40.0, 40.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowLeft)]);
    assert_eq!(prj.pages[0].symbols[0].pos, p(96.0, 100.0), "the cursor takes the arrows");
    assert_eq!(ed.key_cursor.on(prj.pages[0].id), Some(p(36.0, 40.0)));
}

#[test]
fn shift_and_an_arrow_jump_to_the_next_point() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.pages[0].wires.push(Wire { id: 8, a: p(40.0, 60.0), b: p(40.0, 160.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let page = prj.pages[0].id;
    cursor_at(&mut ed, &prj, p(20.0, 100.0));
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![shift_key(Key::ArrowRight)], Modifiers::SHIFT);
    assert_eq!(ed.key_cursor.on(page), Some(p(100.0, 100.0)), "the insertion point of the coil");
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![shift_key(Key::ArrowLeft)], Modifiers::SHIFT);
    let left = ed.key_cursor.on(page).unwrap();
    assert!(left.x == 40.0 && (left.y == 60.0 || left.y == 160.0), "a wire end: {left:?}");
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![shift_key(Key::ArrowLeft)], Modifiers::SHIFT);
    assert_eq!(ed.key_cursor.on(page), Some(left), "nothing further left: it stays");
}

#[test]
fn enter_at_the_keyboard_cursor_draws_a_polygon_from_the_keyboard_alone() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Polygon);
    cursor_at(&mut ed, &prj, p(40.0, 40.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    for k in [Key::ArrowRight, Key::ArrowDown] {
        for _ in 0..5 {
            frame(&mut ed, &ctx, &mut prj, 0, vec![key(k)]);
        }
        frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    }
    assert!(prj.pages[0].graphics().shapes().is_empty(), "still drawn");
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    let s = &prj.pages[0].graphics().shapes()[0];
    assert_eq!((s.kind, s.pts.clone()), (ShapeKind::Polygon, vec![p(40.0, 40.0), p(60.0, 40.0), p(60.0, 60.0)]), "Enter again on the last point ends it");
}

#[test]
fn enter_at_the_keyboard_cursor_places_a_symbol_and_selects() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Place("coil"));
    cursor_at(&mut ed, &prj, p(80.0, 80.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(prj.pages[0].symbols.len(), 1);
    assert_eq!(prj.pages[0].symbols[0].pos, p(80.0, 80.0));
    let id = prj.pages[0].symbols[0].id;
    ed.set_tool(Tool::Select);
    ed.selection.clear();
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert_eq!(ed.selection, BTreeSet::from([id]), "Enter selects what is at the cursor");
}

#[test]
fn moving_the_mouse_gives_the_page_back_to_the_pointer() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(pos2(500.0, 400.0))]);
    cursor_at(&mut ed, &prj, p(40.0, 40.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![]);
    assert!(ed.key_cursor.at.is_some(), "a pointer that stays leaves the cursor");
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(pos2(520.0, 410.0))]);
    assert!(ed.key_cursor.at.is_none());
    assert_eq!(ed.hover, Some(ed.s2w(SCREEN, pos2(520.0, 410.0))));
}

#[test]
fn keys_of_the_keyboard_cursor_stay_with_a_text_field() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
    let mut text = String::new();
    for events in [vec![], vec![key(Key::ArrowRight), shift_key(Key::ArrowRight), key(Key::Enter)]] {
        let input = RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            let r = ui.text_edit_singleline(&mut text);
            r.request_focus();
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
        });
    }
    assert!(ed.key_cursor.at.is_none() && ed.typed.is_none());
}

/// Review of #848: a field drawn before the page gives up the keys in the frame of its Enter.
#[test]
fn enter_that_ends_a_field_drawn_before_the_page_does_not_click_at_the_cursor() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Place("coil"));
    cursor_at(&mut ed, &prj, p(80.0, 80.0));
    let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
    let mut text = String::new();
    let mut typing = Vec::new();
    for (n, events) in [vec![], vec![], vec![key(Key::Enter)], vec![]].into_iter().enumerate() {
        let input = RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            let r = ui.text_edit_singleline(&mut text);
            if n == 0 {
                r.request_focus();
            }
            typing.push(ui.ctx().egui_wants_keyboard_input());
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
        });
    }
    assert!(typing[0] && !typing[typing.len() - 1], "the field had the keys and gave them up: {typing:?}");
    assert!(prj.pages[0].symbols.is_empty() && ed.typed.is_none());
    // The next Enter is for the page.
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(prj.pages[0].symbols.len(), 1);
}

#[test]
fn a_jump_key_pressed_while_dragging_does_not_take_the_items_along() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(coil(7, p(100.0, 100.0), "-K1"));
    prj.pages[0].symbols.push(coil(8, p(200.0, 100.0), "-K2"));
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { autoconnect: false, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    let (a, b) = (ed.w2s(SCREEN, p(100.0, 100.0)), ed.w2s(SCREEN, p(120.0, 100.0)));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(a)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(a, true)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(b)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(b)]);
    let dragged = prj.pages[0].symbols[0].pos;
    assert_ne!(dragged, p(100.0, 100.0));
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![shift_key(Key::ArrowRight)], Modifiers::SHIFT);
    assert!(ed.key_cursor.at.is_none());
    assert_eq!(prj.pages[0].symbols[0].pos, dragged);
}

#[test]
fn the_shape_of_the_mouse_pointer_stays_outside_the_page() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor { full_crosshair: true, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    cursor_at(&mut ed, &prj, p(80.0, 80.0));
    let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
    let input = RawInput { screen_rect: Some(SCREEN), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &idx, &an);
    });
    out.textures_delta.clear();
    assert!(ed.key_cursor.at.is_some());
    assert_eq!(out.platform_output.cursor_icon, egui::CursorIcon::Default, "not hidden over the panes");
}

#[test]
fn enter_on_the_last_point_sets_the_base_point_while_it_is_picked() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Wire);
    cursor_at(&mut ed, &prj, p(40.0, 40.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert!(ed.wire_start.is_some());
    ed.coords.picking_base = true;
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(ed.coords.base_on(prj.pages[0].id), Some(p(40.0, 40.0)));
    assert!(ed.wire_start.is_some() && !ed.coords.picking_base, "the wire goes on");
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert!(ed.wire_start.is_none(), "Enter on its last point ends it");
}

#[test]
fn enter_with_the_select_tool_is_a_click_for_the_application() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor { read_only: true, ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    cursor_at(&mut ed, &prj, p(80.0, 80.0));
    let out = frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    assert_eq!(out.clicked, Some(p(80.0, 80.0)), "it operates a device of the simulation");
}

#[test]
fn enter_at_the_keyboard_cursor_draws_and_ends_a_region() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Region);
    let mut out = CanvasOutput::default();
    for q in [p(40.0, 40.0), p(80.0, 40.0), p(80.0, 80.0), p(80.0, 80.0)] {
        cursor_at(&mut ed, &prj, q);
        out = frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    }
    assert_eq!(prj.pages[0].regions[0].polygon, vec![p(40.0, 40.0), p(80.0, 40.0), p(80.0, 80.0)]);
    assert!(out.open_properties);
}

#[test]
fn the_spline_tool_draws_a_curve_through_the_clicked_points() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Spline);
    let pts = [p(40.0, 40.0), p(60.0, 60.0), p(80.0, 40.0), p(100.0, 60.0)];
    for q in pts {
        click(&mut ed, &ctx, &mut prj, 0, q);
    }
    assert!(prj.pages[0].graphics().shapes().is_empty(), "open ended until it is finished");
    let enter = Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() };
    frame(&mut ed, &ctx, &mut prj, 0, vec![enter]);
    let s = &prj.pages[0].graphics().shapes()[0];
    assert_eq!((s.kind, s.spline, s.pts.as_slice()), (ShapeKind::Polyline, true, pts.as_slice()));
    assert_eq!(ed.tool, Tool::Spline, "the tool stays for the next spline");
}

/// Review of #849: with the keyboard cursor (#848) Enter on the last point ended every other
/// drawing but the spline.
#[test]
fn enter_at_the_keyboard_cursor_draws_and_ends_a_spline() {
    let mut prj = Project::default();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    ed.set_tool(Tool::Spline);
    for q in [p(40.0, 40.0), p(80.0, 40.0), p(80.0, 80.0), p(80.0, 80.0)] {
        cursor_at(&mut ed, &prj, q);
        frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Enter)]);
    }
    let s = &prj.pages[0].graphics().shapes()[0];
    assert_eq!((s.kind, s.spline, s.pts.clone()), (ShapeKind::Polyline, true, vec![p(40.0, 40.0), p(80.0, 40.0), p(80.0, 80.0)]));
    assert!(!ed.busy());
}

/// Review of #849: a filled spline was cut into triangles from a point every half
/// millimetre, at any zoom and in every frame.
#[test]
fn a_filled_spline_takes_the_points_its_zoom_needs() {
    // A star of 20 points, so that the area is not convex.
    let star: Vec<P> = (0..20)
        .map(|i| {
            let (r, t) = (if i % 2 == 0 { 40.0 } else { 30.0 }, i as f32 * std::f32::consts::TAU / 20.0);
            p(60.0 + r * t.cos(), 60.0 + r * t.sin())
        })
        .collect();
    let pieces = openecraft_core::geom::catmull_rom(&star, true);
    let vertices = |zoom: f32| {
        let ctx = egui::Context::default();
        let mut n = 0usize;
        let input = RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        ctx.run_ui(input, |ui| {
            let pal = Palette::new(false);
            let painter = ui.painter().clone();
            let mut d = EguiDraw { painter: &painter, origin: Pos2::ZERO, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
            d.curve(&pieces, true, 0.0, Ink::Line, true);
            let layer = ui.layer_id();
            let shapes: Vec<EShape> = ui.ctx().graphics(|g| g.get(layer).map(|l| l.all_entries().map(|c| c.shape.clone()).collect()).unwrap_or_default());
            n = shapes.iter().map(|s| if let EShape::Mesh(m) = s { m.vertices.len() } else { 0 }).sum();
        })
        .drop_without_applying_deltas();
        n
    };
    let every_half = openecraft_core::geom::cubic_points(&pieces).len();
    let (near, far) = (vertices(40.0), vertices(1.0));
    assert!(far >= 40 && far * 2 < every_half, "{far} of {every_half}");
    assert!(near > far, "finer when zoomed in: {near} {far}");
}

#[test]
fn leaving_the_page_forgets_the_key_point_held() {
    let mut ed = Editor { tool: Tool::Wire, ..Default::default() };
    let found = Snap { point: p(10., 10.), kind: SnapKind::Endpoint };
    assert_eq!(crate::env::held_key_point(Some(found), &mut ed.snap_held, 1.0, 3.0), Some(found));
    ed.snap_found = Some(found);
    ed.leave_page();
    assert_eq!((ed.snap_found, ed.snap_held), (None, None));
    assert_eq!(crate::env::held_key_point(ed.snap_found, &mut ed.snap_held, 1.5, 3.0), None, "no marker of the page before");
}

#[test]
fn the_handle_size_of_the_user_sets_how_near_the_grips_take_the_pointer() {
    use openecraft_core::settings::{with_levels, Levels, HANDLE_SIZE};
    let mut prj = Project::default();
    prj.pages[0].graphics_mut().dimensions_mut().push(Dimension { id: 2, a: p(10., 60.), b: p(50., 60.), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 1, a: p(10., 20.), b: p(50., 20.), ..Default::default() });
    let mut ed = Editor { zoom: 1., ..Default::default() };
    // 8 px beside the grip and the wire end: beyond the default 5 px, within 9 px of 15 px grips.
    let (at_grip, at_end) = (p(2., 60.), p(2., 20.));
    ed.selection.insert(2);
    assert_eq!(ed.grip_hit(&prj, 0, at_grip), None);
    ed.selection = [1].into_iter().collect();
    assert_eq!(ed.wire_end_hit(&prj, 0, at_end), None);
    let large = Levels { user: [(HANDLE_SIZE.to_string(), "15".to_string())].into_iter().collect(), ..Default::default() };
    with_levels(large, || {
        assert_eq!(ed.wire_end_hit(&prj, 0, at_end).map(|(id, a, _)| (id, a)), Some((1, true)));
        ed.selection = [2].into_iter().collect();
        assert_eq!(ed.grip_hit(&prj, 0, at_grip), Some((2, Grip::Point(0))));
    });
}

#[test]
fn the_key_point_radius_of_the_user_sets_how_near_the_pointer_snaps() {
    use openecraft_core::settings::{with_levels, Levels, KEY_POINT_RADIUS};
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 1, a: p(10.3, 20.7), b: p(50.3, 20.7), ..Default::default() });
    let mut ed = Editor { snap_kinds: SnapKinds::default().toggled(SnapKind::Endpoint), ..Default::default() };
    // 20 px left of the end of the wire: beyond the default 10 px, within 30 px.
    let w = p(10.3 - 20.0 / ed.zoom, 20.7);
    ed.snap_pointer(&prj, 0, 1, w, None);
    assert_eq!(ed.snap_found, None);
    let levels = Levels { user: [(KEY_POINT_RADIUS.to_string(), "30".to_string())].into(), ..Default::default() };
    with_levels(levels, || assert_eq!(ed.snap_pointer(&prj, 0, 1, w, None), p(10.3, 20.7)));
    assert_eq!(ed.snap_found.map(|s| s.kind), Some(SnapKind::Endpoint));
}

#[test]
fn the_colours_of_the_user_paint_the_selection_the_highlight_and_new_objects() {
    use openecraft_core::settings::{with_levels, Levels, HIGHLIGHT_COLOR, NEW_OBJECT_COLOR, SELECTION_COLOR};
    let theme = Palette::new(false);
    let user = [(SELECTION_COLOR, "#00ff00"), (HIGHLIGHT_COLOR, "#0000ff"), (NEW_OBJECT_COLOR, "#ff0000")];
    let levels = Levels { user: user.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() };
    with_levels(levels, || {
        for dark in [false, true] {
            let pal = Palette::new(dark);
            assert_eq!(pal.ink(Ink::Selected), Color32::from_rgb(0, 255, 0));
            assert_eq!(pal.ink(Ink::Highlight), Color32::from_rgb(0, 0, 255));
            assert_eq!(pal.ink(Ink::Ghost), Color32::from_rgba_unmultiplied(255, 0, 0, theme.ghost.a()));
        }
    });
    assert_eq!(Palette::new(false).selected, theme.selected, "without a colour of the user: the theme's");
}

#[test]
fn delete_key_takes_everything_on_a_page_and_the_frame_after_draws_it() {
    // #1123 (and #1015): the key deletes in the middle of a frame, and the app draws with the
    // analysis of before until it has analysed the change: every frame here keeps that one.
    for (name, original) in [("demo", demo_project())] {
        let (idx, an) = (Index::build(&original), Analysis::build(&original));
        for page in (0..original.pages.len()).filter(|&pg| original.pages[pg].is_editable() && !ops::all_ids(&original.pages[pg]).is_empty()) {
            let mut prj = original.clone();
            let ctx = egui::Context::default();
            let mut ed = Editor::default();
            let run = |ed: &mut Editor, prj: &mut Project, events: Vec<Event>| {
                let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), events, ..Default::default() };
                ctx.run_ui(input, |ui| _ = ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, &idx, &an)).drop_without_applying_deltas();
            };
            run(&mut ed, &mut prj, vec![]);
            run(&mut ed, &mut prj, vec![]);
            ed.selection = ops::all_ids(&prj.pages[page]).into_iter().collect();
            run(&mut ed, &mut prj, vec![key(Key::Delete)]);
            assert!(ed.selection.is_empty(), "{name} page {page}");
            assert!(prj.pages[page].symbols.is_empty() && prj.pages[page].wires.is_empty(), "{name} page {page}: deleted");
            run(&mut ed, &mut prj, vec![]);
        }
    }
}

// ------------------------------------------------------------ text fields and text mode

/// A coil -K1 (id 7) at (100, 100) with a placed device description without a value, and a
/// wire (id 9) far from it with a colour label.
fn texts_sample() -> Project {
    use openecraft_core::model::wiring::{WireLabel, WireLabelKind};
    let mut prj = Project::default();
    let mut c = coil(7, p(100.0, 100.0), "-K1");
    openecraft_core::props::add(&prj.symbol_table(), &mut c, "device.description");
    prj.pages[0].symbols.push(c);
    let labels = vec![WireLabel { kind: WireLabelKind::Color, offset: p(0.0, -2.0), ..Default::default() }];
    prj.pages[0].wires.push(Wire { id: 9, a: p(200.0, 60.0), b: p(260.0, 60.0), color: "BU".into(), labels, ..Default::default() });
    prj.fix_next_id();
    prj
}

fn field(ed: &Editor, owner: u64, key: FieldKey) -> TextField {
    ed.text_fields.iter().find(|f| f.owner == owner && f.key == key).cloned().unwrap_or_else(|| panic!("{key:?} of {owner} not among {:?}", ed.text_fields.iter().map(|f| (f.owner, f.key)).collect::<Vec<_>>()))
}

fn click_with(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project, q: P, m: Modifiers) {
    let at = ed.w2s(SCREEN, q);
    frame_with(ed, ctx, prj, 0, vec![Event::PointerMoved(at)], m);
    frame_with(ed, ctx, prj, 0, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: m }], m);
    frame_with(ed, ctx, prj, 0, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: m }], m);
    frame_with(ed, ctx, prj, 0, vec![Event::PointerMoved(at + vec2(300.0, 300.0))], m);
}

#[test]
fn a_placed_wire_label_is_dragged_like_a_core_text() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ready(&mut ed, &ctx, &mut prj);
    let label = ed.wire_labels.iter().find(|l| l.wire == 9).cloned().expect("label drawn");
    let at = label.bounds().center();
    assert_eq!(ed.hit(&prj, 0, at), Some(9), "a click on the label selects its wire");
    let before = prj.pages[0].wires[0].clone();
    drag(&mut ed, &ctx, &mut prj, 0, at, at + p(6.0, 4.0));
    let w = &prj.pages[0].wires[0];
    assert!(w.labels[0].offset.dist(p(6.0, 2.0)) < 0.6, "{:?}", w.labels[0].offset);
    assert_eq!((w.a, w.b, &w.color), (before.a, before.b, &before.color), "the wire stays");
    assert_eq!(ed.selection, BTreeSet::from([9]));
}

#[test]
fn text_mode_shows_every_field_of_the_selection_also_the_empty_ones() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let desc = field(&ed, 7, FieldKey::Prop(0));
    assert!(desc.empty && !desc.name.is_empty());
    field(&ed, 7, FieldKey::Tag);
    field(&ed, 9, FieldKey::Label(0));
    // Only the selection: another symbol has no fields shown.
    prj.pages[0].symbols.push(coil(8, p(150.0, 150.0), "-K2"));
    ready(&mut ed, &ctx, &mut prj);
    assert!(ed.text_fields.iter().all(|f| f.owner != 8));
}

#[test]
fn text_mode_moves_one_field_on_the_grid_and_several_together() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let tag = field(&ed, 7, FieldKey::Tag);
    let label = field(&ed, 9, FieldKey::Label(0));
    click_with(&mut ed, &ctx, &mut prj, tag.bounds.center(), Modifiers::default());
    assert_eq!(ed.text_active, vec![PropHandle(7, FieldKey::Tag)], "a click gives the field the handle");
    assert!(ed.text_mode);
    click_with(&mut ed, &ctx, &mut prj, label.bounds.center(), Modifiers::COMMAND);
    assert_eq!(ed.text_active.len(), 2, "Ctrl-click adds a field");
    let tag_from = text_fields::origin(&prj, &Index::build(&prj), 0, 7, FieldKey::Tag, &[]).offset;
    let at = tag.bounds.center();
    drag(&mut ed, &ctx, &mut prj, 0, at, at + p(7.0, 3.0));
    let near = |a: P, b: P| assert!(a.dist(b) < 0.01, "{a:?} {b:?}");
    // The text taken hold of lands on the grid of the page, wherever it stood before.
    assert!(tag.baseline.dist(tag.baseline.snap(4.0)) > 0.1, "off the grid before: {:?}", tag.baseline);
    // Taken hold of, the tag is set down in its place first, left-aligned there.
    let down = {
        let mut prj = prj.clone();
        prj.pages[0].symbols[0].tag_offset = Some(tag_from);
        let def = prj.symbol("coil").unwrap();
        openecraft_core::render::tag_block_baseline(&prj, &Index::build(&prj), 0, &def, &prj.pages[0].symbols[0]).0
    };
    assert!((down.y - tag.baseline.y).abs() < 0.01 && down.x < tag.baseline.x - 3.0, "{down:?} {:?}", tag.baseline);
    let to = (down + p(7.0, 3.0)).snap(4.0);
    near(field(&ed, 7, FieldKey::Tag).baseline, to);
    let delta = prj.pages[0].symbols[0].tag_offset.unwrap() - tag_from;
    near(delta, to - down);
    near(prj.pages[0].wires[0].labels[0].offset, p(0.0, -2.0) + delta);
    assert_eq!(prj.pages[0].symbols[0].pos, p(100.0, 100.0), "the symbol stays");
    // Alt: free placement.
    let at = field(&ed, 9, FieldKey::Label(0)).bounds.center();
    let from = prj.pages[0].wires[0].labels[0].offset;
    ed.text_active.clear();
    ready(&mut ed, &ctx, &mut prj);
    drag_with(&mut ed, &ctx, &mut prj, 0, at, at + p(5.3, 0.0), Modifiers::ALT);
    let moved = prj.pages[0].wires[0].labels[0].offset - from;
    assert!((moved.x - 5.3).abs() < 0.05, "{moved:?}");
}

/// Texts of different objects, each off the grid by another amount, share the grid of the page.
#[test]
fn texts_of_different_objects_dragged_in_text_mode_line_up_on_the_page_grid() {
    let mut prj = texts_sample();
    prj.pages[0].symbols[0].tag_offset = Some(p(-13.3, -5.7));
    let mut other = coil(8, p(140.0, 100.0), "-K2");
    other.tag_offset = Some(p(-11.1, -4.2));
    prj.pages[0].symbols.push(other);
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 8]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    for id in [7, 8] {
        let f = field(&ed, id, FieldKey::Tag);
        let at = f.bounds.center();
        let to = p(f.baseline.x, 72.0) + p(1.0, 1.0);
        drag(&mut ed, &ctx, &mut prj, 0, at, at + (to - f.baseline));
        ed.text_active.clear();
    }
    let (a, b) = (field(&ed, 7, FieldKey::Tag).baseline, field(&ed, 8, FieldKey::Tag).baseline);
    for q in [a, b] {
        assert!(q.dist(q.snap(4.0)) < 0.01, "on the grid of 4 mm: {q:?}");
    }
    assert!((a.y - b.y).abs() < 0.01, "on one line: {a:?} {b:?}");
}

/// Texts at an angle share the grid of the page turned by it: separate texts dragged roughly
/// onto one slanted line stand on one baseline, also after an arrow key along it.
#[test]
fn slanted_texts_of_different_objects_line_up_on_the_turned_page_grid() {
    let mut prj = texts_sample();
    prj.pages[0].symbols[0].tag_offset = Some(p(-13.3, -5.7));
    let mut other = coil(8, p(140.0, 100.0), "-K2");
    other.tag_offset = Some(p(-11.1, -4.2));
    prj.pages[0].symbols.push(other);
    for id in [7, 8] {
        text_fields::set_format(&mut prj, 0, id, FieldKey::Tag, &text_fields::Format { angle: Some(30.0), ..Default::default() });
    }
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 8]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    // A line of the grid turned by 30°, along and across the text.
    let along = |t: f32| openecraft_core::text::rotate(p(t, 0.0), 30.0);
    // Far enough from where the text stands that the press becomes a drag.
    let start = crate::text_frames::snap_turned(field(&ed, 7, FieldKey::Tag).baseline + p(-12.0, -8.0), 4.0, 30.0);
    for (id, t, off) in [(7, 0.0, p(0.7, -0.6)), (8, 40.0, p(-0.5, 0.8))] {
        let f = field(&ed, id, FieldKey::Tag);
        let at = f.bounds.center();
        ed.text_active.clear();
        drag(&mut ed, &ctx, &mut prj, 0, at, at + (start + along(t) + off - f.baseline));
    }
    let across = |a: P, b: P| openecraft_core::text::rotate(b - a, -30.0);
    let ends = |ed: &Editor| (field(ed, 7, FieldKey::Tag).baseline, field(ed, 8, FieldKey::Tag).baseline);
    let (a, b) = ends(&ed);
    let d = across(a, b);
    assert!(d.y.abs() < 0.01 && (d.x - 40.0).abs() < 0.01, "on one slanted baseline: {d:?}");
    // The arrow key goes one step along the baseline.
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::ArrowRight)]);
    ready(&mut ed, &ctx, &mut prj);
    let step = across(b, ends(&ed).1);
    assert!(step.dist(p(4.0, 0.0)) < 0.01, "{step:?}");
}

#[test]
fn a_frame_in_text_mode_gives_the_fields_inside_a_handle() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let label = field(&ed, 9, FieldKey::Label(0));
    drag(&mut ed, &ctx, &mut prj, 0, label.bounds.min - p(3.0, 3.0), label.bounds.max + p(3.0, 3.0));
    assert_eq!(ed.text_active, vec![PropHandle(9, FieldKey::Label(0))]);
    assert_eq!(prj.pages[0].wires[0].labels[0].offset, p(0.0, -2.0), "nothing moved");
}

#[test]
fn only_esc_ends_text_mode_a_click_beside_the_fields_shows_none_a_click_on_another_field_moves_the_handle() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let (tag, label) = (field(&ed, 7, FieldKey::Tag), field(&ed, 9, FieldKey::Label(0)));
    click_with(&mut ed, &ctx, &mut prj, tag.bounds.center(), Modifiers::default());
    click_with(&mut ed, &ctx, &mut prj, label.bounds.center(), Modifiers::default());
    assert!(ed.text_mode);
    assert_eq!(ed.text_active, vec![PropHandle(9, FieldKey::Label(0))]);
    click_with(&mut ed, &ctx, &mut prj, p(30.0, 180.0), Modifiers::default());
    ready(&mut ed, &ctx, &mut prj);
    assert!(ed.text_mode, "a click on empty space keeps it on");
    assert!(ed.text_active.is_empty() && ed.selection.is_empty() && ed.text_fields.is_empty(), "and shows no fields");
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Escape)]);
    assert!(!ed.text_mode, "Esc ends it");
}

#[test]
fn tab_moves_the_handle_through_the_fields_in_reading_order() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let order: Vec<PropHandle> = ed.text_fields.iter().map(|f| PropHandle(f.owner, f.key)).collect();
    assert!(order.len() >= 3);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Tab)]);
    assert_eq!(ed.text_active, vec![order[0]]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![key(Key::Tab)]);
    assert_eq!(ed.text_active, vec![order[1]]);
    let back = Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT };
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![back], Modifiers::SHIFT);
    assert_eq!(ed.text_active, vec![order[0]]);
}

#[test]
fn the_turning_handle_turns_a_field_and_the_side_grip_makes_its_box_narrower() {
    let mut prj = texts_sample();
    prj.pages[0].wires[0].color = "BU GNYE BK".into();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    ed.text_active = vec![PropHandle(9, FieldKey::Label(0))];
    ready(&mut ed, &ctx, &mut prj);
    let h = ed.field_handles(&prj, 0, SCREEN).expect("handles");
    let (_, knob, pivot) = h.turn.expect("a wire label turns");
    // From above the middle to its left: a quarter turn counter-clockwise.
    let to = ed.w2s(SCREEN, pivot) + vec2(-80.0, 0.0);
    let path = [knob, knob + (to - knob) * 0.5, to];
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(knob)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(knob, true)]);
    for q in path {
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(q)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let angle = prj.pages[0].wires[0].labels[0].angle;
    assert!((angle - 90.0).abs() <= 2.0, "{angle}");
    // Back straight, then the grip at the end of the text makes the box narrower: it wraps.
    prj.pages[0].wires[0].labels[0].angle = 0.0;
    ready(&mut ed, &ctx, &mut prj);
    let h = ed.field_handles(&prj, 0, SCREEN).expect("handles");
    let (grip, _) = *h.grips.iter().find(|(_, right)| *right).expect("a side grip");
    let f = field(&ed, 9, FieldKey::Label(0));
    let to = ed.w2s(SCREEN, f.corners[0] + p(6.0, 0.0));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(grip)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(grip, true)]);
    for i in 1..=4 {
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(grip + (to - grip) * (i as f32 / 4.0))]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    let l = &prj.pages[0].wires[0].labels[0];
    assert_eq!(l.width, 6.0);
    assert_eq!(l.offset, p(0.0, -2.0), "the start of the text stays");
    ready(&mut ed, &ctx, &mut prj);
    let drawn = ed.wire_labels.iter().find(|l| l.wire == 9).unwrap();
    assert!(drawn.lines.len() > 1, "{:?}", drawn.lines);
}

#[test]
fn a_click_into_an_empty_field_types_its_text() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let desc = field(&ed, 7, FieldKey::Prop(0));
    click_with(&mut ed, &ctx, &mut prj, desc.bounds.center(), Modifiers::default());
    let tf = ed.text_frame.as_ref().expect("the frame opens");
    assert_eq!((tf.id, tf.field), (7, Some(FieldKey::Prop(0))));
    ed.text_frame.as_mut().unwrap().text = "Pump on".into();
    let mut cow = openecraft_core::engine::CopyOnWrite::direct(&mut prj);
    assert_eq!(ed.write_text_frame(&mut cow, 0), None);
    assert_eq!(text_fields::value_of(&prj, 0, 7, FieldKey::Prop(0)), "Pump on");
}

#[test]
fn a_dragged_text_shows_a_line_to_what_it_belongs_to_while_it_is_dragged() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let label = field(&ed, 9, FieldKey::Label(0));
    let (from, to) = (ed.w2s(SCREEN, label.bounds.center()), ed.w2s(SCREEN, label.bounds.center() + p(12.0, -12.0)));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=4 {
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
    }
    let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
    let lines = ed.drag_anchor_lines(&prj, &idx, &an, 0);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].1, p(230.0, 60.0), "to where the label hangs on the wire");
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    assert!(ed.drag_anchor_lines(&prj, &idx, &an, 0).is_empty(), "gone when the drag ends");
}

#[test]
fn a_wire_label_dropped_beside_another_wire_of_its_connection_goes_over_to_it() {
    use openecraft_core::model::wiring::{WireLabel, WireLabelKind};
    let mut prj = Project::default();
    let label = WireLabel { kind: WireLabelKind::Color, offset: p(0.0, -2.0), ..Default::default() };
    prj.pages[0].wires.push(Wire { id: 1, a: p(60.0, 40.0), b: p(140.0, 40.0), color: "BU".into(), labels: vec![label], ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 2, a: p(140.0, 40.0), b: p(140.0, 160.0), ..Default::default() });
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([1]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let f = field(&ed, 1, FieldKey::Label(0));
    let at = f.bounds.center();
    // Next to the middle of the vertical wire: the line during the drag leads there.
    let to = p(144.0, 100.0);
    let (from, end) = (ed.w2s(SCREEN, at), ed.w2s(SCREEN, to));
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(from, true)]);
    for i in 1..=5 {
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(from + (end - from) * (i as f32 / 5.0))]);
    }
    let lines = ed.drag_anchor_lines(&prj, &Index::build(&prj), &Analysis::build(&prj), 0);
    assert_eq!(lines.iter().map(|l| l.1).collect::<Vec<_>>(), vec![p(140.0, 100.0)]);
    let dropped = prj.pages[0].wires[0].labels[0].position(&prj.pages[0].wires[0]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(end, false)]);
    assert!(prj.pages[0].wires[0].labels.is_empty());
    let l = &prj.pages[0].wires[1].labels[0];
    assert_eq!(l.along, 0.5);
    assert!(l.position(&prj.pages[0].wires[1]).dist(dropped) < 1e-4, "the text stays where it was dropped");
    assert_eq!(ed.text_active, vec![PropHandle(2, FieldKey::Label(0))], "the handle follows it");
    assert!(ed.text_mode && ed.selection.contains(&2));
}

#[test]
fn text_mode_is_switched_on_with_or_without_a_selection_and_shows_the_object_clicked() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    assert!(ed.text_mode && ed.text_fields.is_empty(), "on without a selection, no fields yet");
    // A click on the coil's graphic, not on one of its texts: its fields are shown.
    let body = prj.pages[0].symbols[0].bounds(&prj.symbol("coil").unwrap()).center();
    click_with(&mut ed, &ctx, &mut prj, body, Modifiers::default());
    ready(&mut ed, &ctx, &mut prj);
    assert_eq!(ed.selection, BTreeSet::from([7]));
    assert!(!ed.text_fields.is_empty() && ed.text_fields.iter().all(|f| f.owner == 7), "the fields of the coil alone");
    ed.set_text_mode(false);
    ed.selection = BTreeSet::from([9]);
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    assert!(!ed.text_fields.is_empty() && ed.text_fields.iter().all(|f| f.owner == 9), "the fields of the selected wire alone");
}

#[test]
fn the_arrow_keys_bring_the_baseline_of_a_field_onto_the_grid_alt_by_a_tenth() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7, 9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    ed.text_active = vec![PropHandle(9, FieldKey::Label(0)), PropHandle(7, FieldKey::Tag)];
    let b0 = field(&ed, 9, FieldKey::Label(0)).baseline;
    let tag0 = prj.pages[0].symbols[0].tag_offset;
    let press = |ed: &mut Editor, prj: &mut Project, k: Key, m: Modifiers| {
        frame_with(ed, &ctx, prj, 0, vec![Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m }], m);
        frame(ed, &ctx, prj, 0, vec![]);
    };
    press(&mut ed, &mut prj, Key::ArrowRight, Modifiers::default());
    let b1 = field(&ed, 9, FieldKey::Label(0)).baseline;
    assert!(b1.x > b0.x && (b1.x / 4.0 - (b1.x / 4.0).round()).abs() < 1e-3, "{b0:?} -> {b1:?}");
    assert!((b1.y - b0.y).abs() < 1e-4);
    press(&mut ed, &mut prj, Key::ArrowRight, Modifiers::default());
    assert!((field(&ed, 9, FieldKey::Label(0)).baseline.x - b1.x - 4.0).abs() < 1e-3, "then one grid step");
    press(&mut ed, &mut prj, Key::ArrowDown, Modifiers::default());
    let b2 = field(&ed, 9, FieldKey::Label(0)).baseline;
    assert!(b2.y > b1.y && (b2.y / 4.0 - (b2.y / 4.0).round()).abs() < 1e-3, "{b2:?}");
    press(&mut ed, &mut prj, Key::ArrowLeft, Modifiers::ALT);
    let b3 = field(&ed, 9, FieldKey::Label(0)).baseline;
    assert!((b2.x - b3.x - 0.1).abs() < 1e-3, "{b2:?} -> {b3:?}");
    assert_ne!(prj.pages[0].symbols[0].tag_offset, tag0, "the other field with a handle moves too");
    assert_eq!(prj.pages[0].symbols[0].pos, p(100.0, 100.0));
}

#[test]
fn ctrl_click_on_another_object_in_text_mode_shows_its_fields_too() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([9]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    assert!(ed.text_fields.iter().all(|f| f.owner == 9));
    // On the coil's graphic, not on one of its texts.
    let body = prj.pages[0].symbols[0].bounds(&prj.symbol("coil").unwrap()).center();
    assert!(ed.text_field_at(body).is_none());
    click_with(&mut ed, &ctx, &mut prj, body, Modifiers::COMMAND);
    assert!(ed.text_mode && ed.selection.contains(&7));
    ready(&mut ed, &ctx, &mut prj);
    field(&ed, 7, FieldKey::Tag);
    field(&ed, 9, FieldKey::Label(0));
}

/// Frames enough for the next click not to count as a double click.
fn pause(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project) {
    for _ in 0..30 {
        frame(ed, ctx, prj, 0, vec![]);
    }
}

/// Text mode on the coil and the wire of [`texts_sample`] with the tag, the description and the
/// colour label given a handle by clicks as the user gives them: a click on the first, Ctrl
/// and a click on the others.
fn three_by_ctrl_click(ed: &mut Editor, ctx: &egui::Context, prj: &mut Project) -> [PropHandle; 3] {
    ed.selection = BTreeSet::from([7, 9]);
    ed.set_text_mode(true);
    ready(ed, ctx, prj);
    let hs = [PropHandle(7, FieldKey::Tag), PropHandle(7, FieldKey::Prop(0)), PropHandle(9, FieldKey::Label(0))];
    // The description is empty: give it a text, so that a click does not open it for typing.
    openecraft_core::text_fields::set_text(prj, 0, 7, FieldKey::Prop(0), "Pump").unwrap();
    ready(ed, ctx, prj);
    for (i, h) in hs.iter().enumerate() {
        let c = field(ed, h.0, h.1).bounds.center();
        click_with(ed, ctx, prj, c, if i == 0 { Modifiers::default() } else { Modifiers::COMMAND });
        pause(ed, ctx, prj);
    }
    assert_eq!(ed.text_active, hs.to_vec());
    hs
}

#[test]
fn several_fields_given_a_handle_by_ctrl_click_move_together_when_one_is_clicked_and_dragged() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    let hs = three_by_ctrl_click(&mut ed, &ctx, &mut prj);
    let before: Vec<P> = hs.iter().map(|h| field(&ed, h.0, h.1).bounds.center()).collect();
    // A click on one of them first (as one grabs it), then the drag: all of them move.
    let grab = before[1];
    click_with(&mut ed, &ctx, &mut prj, grab, Modifiers::default());
    assert_eq!(ed.text_active.len(), 3, "a click on one of several keeps the others");
    assert_eq!(ed.text_active.last(), Some(&hs[1]));
    drag(&mut ed, &ctx, &mut prj, 0, grab, grab + p(8.0, 4.0));
    ready(&mut ed, &ctx, &mut prj);
    // The baseline of the one taken hold of is on the grid, the others moved by as much.
    let base = field(&ed, hs[1].0, hs[1].1).baseline;
    assert!(base.dist(base.snap(4.0)) < 0.01, "{base:?}");
    let by = field(&ed, hs[1].0, hs[1].1).bounds.center() - before[1];
    assert!(by.dist(p(8.0, 4.0)) < 3.0, "{by:?}");
    for (h, b) in hs.iter().zip(&before) {
        let now = field(&ed, h.0, h.1).bounds.center();
        assert!((now - *b - by).len() < 0.6, "{h:?}: {b:?} -> {now:?}");
    }
}

#[test]
fn the_turning_handle_and_the_format_bar_act_on_every_field_with_a_handle() {
    let mut prj = texts_sample();
    let ctx = egui::Context::default();
    let mut ed = Editor::default();
    let hs = three_by_ctrl_click(&mut ed, &ctx, &mut prj);
    let h = ed.field_handles(&prj, 0, SCREEN).expect("handles on the field clicked last");
    assert_eq!(h.handle, hs[2]);
    let (_, knob, pivot) = h.turn.expect("a turning handle");
    let baselines = |ed: &Editor| hs.iter().map(|h| field(ed, h.0, h.1).baseline).collect::<Vec<P>>();
    let before = baselines(&ed);
    let to = ed.w2s(SCREEN, pivot) + vec2(-80.0, 0.0);
    frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(knob)]);
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(knob, true)]);
    for q in [knob, knob + (to - knob) * 0.5, to] {
        frame(&mut ed, &ctx, &mut prj, 0, vec![Event::PointerMoved(q)]);
    }
    frame(&mut ed, &ctx, &mut prj, 0, vec![button(to, false)]);
    for h in hs {
        let a = text_fields::format_of(&prj, 0, h.0, h.1).angle.unwrap();
        assert!((a - 90.0).abs() <= 2.0, "{h:?} turned to {a}");
    }
    // They turn as a group: each baseline goes round the middle of the frame around them, on the grid.
    ready(&mut ed, &ctx, &mut prj);
    for ((h, b), now) in hs.iter().zip(&before).zip(baselines(&ed)) {
        let to = crate::text_frames::turned(*b, pivot, 90.0);
        assert!(now.dist(to) < 0.05, "{h:?}: {b:?} -> {now:?}, not {to:?}");
    }
    // The format bar sets a value on all of them (each that has the setting).
    for h in hs {
        text_fields::set_format(&mut prj, 0, h.0, h.1, &text_fields::Format { size: Some(4.0), ..Default::default() });
    }
    let merged = crate::text_frames::merged(hs.iter().map(|h| text_fields::format_of(&prj, 0, h.0, h.1)));
    assert_eq!((merged.size, merged.anchor.is_some(), merged.layer.is_some()), (Some(4.0), true, true));
}

/// A text stands on the screen on the baseline the exports draw it on, straight and turned.
#[test]
fn a_text_stands_on_the_baseline_of_the_exports() {
    let ctx = egui::Context::default();
    openecraft_ui::fonts::install(&ctx, &[]);
    let input = RawInput { screen_rect: Some(SCREEN), ..Default::default() };
    let zoom = 20.0;
    let at = p(10.0, 15.0);
    for v in [VAnchor::Top, VAnchor::Middle, VAnchor::Bottom] {
        for angle in [0.0, 30.0] {
            let style = TextStyle { angle, ..TextStyle::plain(2.5, Anchor::Left, v) };
            let mut stands = None;
            // The first frame loads the fonts.
            for _ in 0..2 {
                ctx.run_ui(input.clone(), |ui| {
                    let pal = Palette::new(false);
                    let painter = ui.painter().clone();
                    let mut d = EguiDraw { painter: &painter, origin: Pos2::ZERO, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
                    d.styled_text(at, "HK1", &style, Ink::Line);
                    let layer = ui.layer_id();
                    let shapes: Vec<EShape> = ui.ctx().graphics(|g| g.get(layer).map(|l| l.all_entries().map(|c| c.shape.clone()).collect()).unwrap_or_default());
                    stands = shapes.iter().find_map(|s| {
                        let EShape::Text(t) = s else { return None };
                        let row = &t.galley.rows[0];
                        // The lower edge of the letters as they are drawn.
                        let foot = row.pos.y + row.visuals.mesh_bounds.max.y;
                        Some(t.pos + Rot2::from_angle(t.angle) * vec2(0.0, foot))
                    });
                })
                .drop_without_applying_deltas();
            }
            let (base, _) = render::readability::baseline_of(at, &style);
            let (stands, base) = (stands.expect("the text is drawn"), pos2(base.x * zoom, base.y * zoom));
            // Within the soft edge of the letters: 0.1 mm.
            assert!(stands.distance(base) <= 2.0, "{v:?} {angle}: {stands:?}, not {base:?}");
        }
    }
}

#[test]
fn select_all_in_text_mode_moves_every_text_by_the_first_one_of_the_object_selected_first() {
    let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
    let press = |key: Key, modifiers: Modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let mut prj = Project::default();
    for (id, at, offset) in [(7, p(100.0, 100.0), p(-13.3, -9.7)), (8, p(160.0, 120.0), p(-11.1, -7.2))] {
        prj.pages[0].symbols.push(SymbolInst { tag_offset: Some(offset), ..coil(id, at, &format!("-K{id}")) });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    // The lower one first, which comes last in reading order.
    let mut ed = Editor { selection: BTreeSet::from([8]), ..Default::default() };
    ready(&mut ed, &ctx, &mut prj);
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let tag = field(&ed, 8, FieldKey::Tag).bounds.center();
    click_with(&mut ed, &ctx, &mut prj, tag, Modifiers::default());
    pause(&mut ed, &ctx, &mut prj);
    click_with(&mut ed, &ctx, &mut prj, p(100.0, 100.0), ctrl);
    pause(&mut ed, &ctx, &mut prj);
    assert_eq!(ed.text_owners, BTreeSet::from([7, 8]));
    frame_with(&mut ed, &ctx, &mut prj, 0, vec![press(Key::A, ctrl)], ctrl);
    ready(&mut ed, &ctx, &mut prj);
    let shown: BTreeSet<_> = ed.text_fields.iter().filter(|f| !f.empty).map(|f| (f.owner, format!("{:?}", f.key))).collect();
    assert_eq!(ed.text_active.iter().map(|h| (h.0, format!("{:?}", h.1))).collect::<BTreeSet<_>>(), shown, "every text with a value");
    let lead = ed.text_lead.expect("a text that leads");
    let first = ed.text_fields.iter().find(|f| f.owner == 8 && !f.empty).unwrap();
    assert_eq!(lead, PropHandle(8, first.key), "the first text of the object selected first");

    // Taken hold of at a text of the other object.
    let places = |ed: &Editor| ed.text_active.iter().map(|h| (*h, field(ed, h.0, h.1).baseline)).collect::<Vec<_>>();
    let all_moved_with_lead = |ed: &Editor, before: &[(PropHandle, P)]| {
        let at = field(ed, lead.0, lead.1).baseline;
        assert!(at.dist(at.snap(4.0)) < 0.01, "{at:?} on the grid");
        let by = at - before.iter().find(|b| b.0 == lead).unwrap().1;
        assert!(by.len() > 1.0, "{by:?}");
        for (h, b) in before {
            let now = field(ed, h.0, h.1).baseline;
            assert!((now - *b).dist(by) < 0.05, "{h:?}: {b:?} -> {now:?}, not by {by:?}");
        }
    };
    let before = places(&ed);
    let grab = field(&ed, 7, FieldKey::Tag).bounds.center();
    drag(&mut ed, &ctx, &mut prj, 0, grab, grab + p(9.0, -13.0));
    ready(&mut ed, &ctx, &mut prj);
    all_moved_with_lead(&ed, &before);
    // The arrow keys go by the same text.
    let before = places(&ed);
    frame(&mut ed, &ctx, &mut prj, 0, vec![press(Key::ArrowRight, Modifiers::default())]);
    ready(&mut ed, &ctx, &mut prj);
    all_moved_with_lead(&ed, &before);
    // A click beside every object ends the group.
    click_with(&mut ed, &ctx, &mut prj, p(250.0, 200.0), Modifiers::default());
    ready(&mut ed, &ctx, &mut prj);
    assert_eq!((ed.text_active.len(), ed.text_lead), (0, None));
}

#[test]
fn text_mode_drags_the_number_of_one_terminal_onto_the_grid() {
    let mut prj = Project::default();
    for (id, x, label) in [(7, 100.0, "1"), (8, 180.0, "2")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: "term".into(), pos: p(x, 100.0), tag: "-X1".into(), label: label.into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([7]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    let number = |ed: &Editor| ed.text_fields.iter().find(|f| matches!(f.key, FieldKey::Symbol(_)) && f.text == "1").cloned().expect("the number of the terminal");
    let was = number(&ed);
    let grab = was.bounds.center();
    drag(&mut ed, &ctx, &mut prj, 0, grab, grab + p(11.0, -9.0));
    ready(&mut ed, &ctx, &mut prj);
    let now = number(&ed);
    assert!(now.baseline.dist(now.baseline.snap(4.0)) < 0.01 && now.baseline.dist(was.baseline) > 5.0, "{:?} -> {:?}", was.baseline, now.baseline);
    assert!(!prj.pages[0].symbols[0].user_defined.is_empty() && prj.pages[0].symbols[1].user_defined.is_empty());
}

#[test]
fn text_mode_applies_the_texts_of_the_object_selected_first_to_the_selection() {
    let mut prj = Project::default();
    for (id, x, sym) in [(6, 60.0, "lamp"), (7, 100.0, "term"), (8, 180.0, "term")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(x, 100.0), tag: "-X1".into(), label: format!("{id}"), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    prj.fix_next_id();
    let ctx = egui::Context::default();
    let mut ed = Editor { selection: BTreeSet::from([8]), ..Default::default() };
    ed.set_text_mode(true);
    ready(&mut ed, &ctx, &mut prj);
    assert_eq!(ed.text_template(&prj, 0), None, "nothing to apply it to");
    ed.selection.extend([6, 7]);
    ed.text_owners.extend([6, 7]);
    ready(&mut ed, &ctx, &mut prj);
    // The one selected first, wherever the handle is.
    ed.text_active = vec![PropHandle(7, FieldKey::Tag)];
    assert_eq!(ed.text_template(&prj, 0), Some((8, "-X1:8".to_string())));
    // Selected together: the one whose text has the handle.
    ed.first_selected = None;
    assert_eq!(ed.text_template(&prj, 0), Some((7, "-X1:7".to_string())));
}
