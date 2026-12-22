use super::*;

fn app(prj: openecraft_core::model::Project) -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(prj, None);
    app.session.commit(true);
    app.session.page = 1;
    (ctx, app)
}

/// A frame of the page pane with `events`.
fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), events, ..Default::default() };
    ctx.run_ui(input, |ui| {
        let idx = std::mem::take(&mut app.session.index);
        app.page_pane(ui, &idx);
        app.session.index = idx;
    })
    .drop_without_applying_deltas();
}

fn right() -> egui::Event {
    egui::Event::Key { key: egui::Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

#[test]
fn drawing_the_page_writes_nothing() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    let (prj, rev, writes) = (app.session.prj.clone(), app.session.history.rev, app.session.prj.writes());
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(!app.session.has_open_ops());
    assert_eq!(app.session.prj.writes(), writes, "an idle frame copies and writes nothing");
    assert!(!app.session.commit(true));
    assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
}

/// Moves the first symbol of the page shown by the arrow key: one undo step, undone and redone exactly.
fn nudge_is_one_step(prj: openecraft_core::model::Project) {
    let ids: Vec<u64> = prj.pages.iter().map(|p| p.id).collect();
    let (ctx, mut app) = app(prj);
    assert_eq!(app.session.prj.pages.iter().map(|p| p.id).collect::<Vec<_>>(), ids, "opened as it was");
    let page = app.session.page;
    let sym = app.session.prj.pages[page].symbols[0].clone();
    app.editor.selection.insert(sym.id);
    app.editor.keys_active = true;
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    frame(&mut app, &ctx, vec![right()]);
    assert!(app.session.has_open_ops(), "the move stays open until the frame commits");
    assert!(app.session.commit(true));
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    let after = app.session.prj.clone();
    assert!(after.pages[page].symbols[0].pos.x > sym.pos.x, "moved right");
    app.session.undo();
    assert_eq!(app.session.prj, before, "undone");
    app.session.redo();
    assert_eq!(app.session.prj, after, "redone");
}

#[test]
fn a_move_on_the_page_is_one_step_with_exact_undo_and_redo() {
    nudge_is_one_step(openecraft_core::sample::demo_project());
}

#[test]
fn a_move_on_a_page_of_an_old_project_with_repeated_page_ids_and_names_is_one_step() {
    let mut prj = openecraft_core::sample::demo_project();
    for page in &mut prj.pages {
        page.id = 0;
        page.name = "1".into();
    }
    nudge_is_one_step(prj);
}

/// A whole frame of the application, as the window draws it.
fn app_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>, time: f64) {
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), events, time: Some(time), ..Default::default() };
    ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame)).drop_without_applying_deltas();
}

/// Whether the copy of the page drag is kept, as the next frame takes it; it stays kept.
fn copy_kept(app: &mut App) -> bool {
    let copy = app.page_copy.take(&app.session.prj);
    let kept = copy.is_some();
    app.page_copy.keep(&app.session.prj, copy);
    kept
}

#[test]
fn the_frames_of_a_drag_in_the_application_copy_the_project_once() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    app.session.wait_opened(&app.plugins);
    for i in 0..3 {
        app_frame(&mut app, &ctx, vec![], f64::from(i));
    }
    let page = app.session.page;
    let sym = app.session.prj.pages[page].symbols[0].clone();
    let at = openecraft_core::ops::item_bounds(&app.session.prj.symbol_table(), &app.session.prj.pages[page], sym.id).expect("drawn").center();
    let from = app.editor.to_screen(at);
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let mut time = 3.0;
    let mut next = |app: &mut App, events| {
        time += 0.1;
        app_frame(app, &ctx, events, time);
    };
    next(&mut app, vec![egui::Event::PointerMoved(from)]);
    next(&mut app, vec![button(from, true)]);
    for i in 1..=6 {
        next(&mut app, vec![egui::Event::PointerMoved(from + egui::vec2(15.0 * i as f32, 0.0))]);
        if i > 1 {
            assert!(copy_kept(&mut app), "frame {i} of the drag: the copy of the project is kept for the next one");
        }
    }
    let to = from + egui::vec2(90.0, 0.0);
    next(&mut app, vec![button(to, false)]);
    next(&mut app, vec![]);
    assert!(!copy_kept(&mut app), "the end of the drag drops the copy");
    assert_eq!(app.session.history.rev, rev + 1, "the drag is one undo step");
    let moved = app.session.prj.pages[page].symbols.iter().find(|s| s.id == sym.id).unwrap().pos;
    assert!(moved.x > sym.pos.x, "moved right");
    let after = app.session.prj.clone();
    app.session.undo();
    assert_eq!(app.session.prj, before);
    app.session.redo();
    assert_eq!(app.session.prj, after);
}

/// #1123: objects copied, pasted twice and deleted by the key on the page, in whole frames of the application.
#[test]
fn objects_pasted_and_deleted_by_the_key_go_in_one_step() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    app.session.wait_opened(&app.plugins);
    let mut time = 0.0;
    let mut next = |app: &mut App, events| {
        time += 0.1;
        app_frame(app, &ctx, events, time);
    };
    for _ in 0..3 {
        next(&mut app, vec![]);
    }
    let page = app.session.page;
    let all: std::collections::BTreeSet<u64> = openecraft_core::ops::all_ids(&app.session.prj.pages[page]).into_iter().collect();
    let text = openecraft_core::ops::copy_with_data(&app.session.prj, page, &all).to_text();
    let over = app.editor.to_screen(openecraft_core::geom::p(100.0, 100.0));
    next(&mut app, vec![egui::Event::PointerMoved(over)]);
    for _ in 0..2 {
        next(&mut app, vec![egui::Event::Paste(text.clone())]);
        next(&mut app, vec![]);
    }
    let pasted = app.editor.selection.clone();
    assert!(pasted.len() > 10, "pasted: {}", pasted.len());
    let rev = app.session.history.rev;
    let delete = egui::Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    next(&mut app, vec![delete]);
    for _ in 0..3 {
        next(&mut app, vec![]);
    }
    let left: Vec<u64> = openecraft_core::ops::all_ids(&app.session.prj.pages[page]);
    assert!(pasted.iter().all(|id| !left.contains(id)), "the pasted objects are gone");
    assert_eq!(left.len(), all.len() * 2, "the objects of before and of the first paste stay");
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
}

/// Moves the number of the terminal `id` on the page shown by `d`, as one undo step.
fn move_number(app: &mut App, id: u64, d: openecraft_core::geom::P) {
    let page = app.session.page;
    let key = text_fields::page_fields(&app.session.prj, page, Some(&BTreeSet::from([id]))).into_iter().find(|f| f.text == "71").expect("the number").key;
    app.session
        .edit_typed(Origin::Editor, "", |prj| {
            let mut copy = openecraft_core::engine::CopyOnWrite::new(prj);
            text_fields::move_by(copy.write(), page, id, key, d);
            Ok(copy.ops())
        })
        .unwrap();
}

#[test]
fn leaving_text_mode_drops_what_is_as_the_symbol_gives_it_without_a_step_of_its_own() {
    use openecraft_core::geom::p;
    let mut prj = openecraft_core::sample::demo_project();
    let id = prj.pages[1].symbols.iter().map(|s| s.id).max().unwrap() + 100_000;
    prj.pages[1].symbols.push(openecraft_core::model::SymbolInst { id, sym: "term".into(), pos: p(200.0, 240.0), tag: "-X71".into(), label: "71".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    prj.fix_next_id();
    let (ctx, mut app) = app(prj);
    let set = |app: &App| !app.session.prj.pages[1].symbols.iter().find(|s| s.id == id).unwrap().user_defined.is_empty();
    app.editor.selection = BTreeSet::from([id]);
    app.editor.set_text_mode(true);
    frame(&mut app, &ctx, vec![]);
    move_number(&mut app, id, p(8.0, 4.0));
    let moved = app.session.prj.clone();
    move_number(&mut app, id, p(-8.0, -4.0));
    frame(&mut app, &ctx, vec![]);
    assert!(set(&app), "kept while text mode is on");

    // Left with a step to redo, nothing is touched: the step stays.
    app.session.undo();
    app.editor.set_text_mode(false);
    frame(&mut app, &ctx, vec![]);
    assert!(app.session.history.can_redo());
    app.session.redo();
    assert!(set(&app));

    frame(&mut app, &ctx, vec![]);
    assert!(!set(&app), "dropped once text mode is left");
    let left = app.session.prj.clone();
    app.session.undo();
    assert_eq!(app.session.prj, moved, "one undo takes the last move back too");
    app.session.redo();
    assert_eq!(app.session.prj, left);
}
