use super::*;
// uses of the module
use super::super::App;
use crate::session::Session;
use openecraft_core::frame::{Paper, PlotFrame};
use openecraft_core::model::{PageKind, Project};
use egui::{Context, Pos2, RawInput, Rect};

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// Runs `f`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

/// Runs `f` and checks that it neither changed the project nor wrote a step (compared as text: a measure that is not a
/// number is never `==` to itself).
fn no_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let (before, rev) = (format!("{:?}", project(session)), session.history.rev);
    let r = f(session);
    assert_eq!(format!("{:?}", project(session)), before);
    assert_eq!(session.history.rev, rev);
    r
}

fn frame(name: &str, columns: usize) -> PlotFrame {
    PlotFrame { name: name.into(), columns, ..Default::default() }
}

fn with_frames(frames: Vec<PlotFrame>) -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    prj.forms.frames = frames;
    Session::new(prj, None)
}

/// Draws the plot frame tab of `app` a few times, as the forms window does.
fn draw_frame_tab(app: &mut App, ctx: &Context) {
    for n in 0..3 {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 900.0))), time: Some(f64::from(n) * 0.1), ..Default::default() };
        ctx.run_ui(input, |ui| app.frame_tab(ui)).drop_without_applying_deltas();
    }
}

#[test]
fn showing_a_frame_keeps_values_outside_the_ranges_of_its_fields() {
    // An imported frame with values the fields do not offer: shown, it stays as it is.
    let frame = PlotFrame {
        name: "Imported".into(),
        paper: Paper::Custom,
        custom: [6000.0, 30.0],
        margin: 60.0,
        strip: 25.0,
        columns: 80,
        rows: 45,
        title_height: 120.0,
        ..Default::default()
    };
    let ctx = Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = Project::clone(&app.session.prj);
    prj.forms.frames = vec![frame.clone()];
    app.session = Session::new(prj, None);
    app.pages_ui.frame = frame.name.clone();
    app.pages_ui.rename = frame.name.clone();
    let rev = app.session.history.rev;
    draw_frame_tab(&mut app, &ctx);
    assert_eq!(app.session.prj.forms.frames, vec![frame]);
    assert_eq!(app.session.history.rev, rev);
    assert!(!app.session.has_open_ops());
}

#[test]
fn showing_a_frame_with_a_measure_that_is_not_a_number_writes_nothing() {
    let ctx = Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = Project::clone(&app.session.prj);
    prj.forms.frames = vec![PlotFrame { name: "Odd".into(), title_height: f32::NAN, ..Default::default() }];
    app.session = Session::new(prj, None);
    app.pages_ui.frame = "Odd".into();
    app.pages_ui.rename = "Odd".into();
    let rev = app.session.history.rev;
    draw_frame_tab(&mut app, &ctx);
    assert!(app.session.prj.forms.frames[0].title_height.is_nan());
    assert_eq!(app.session.history.rev, rev);
    assert!(!app.session.has_open_ops());
}

#[test]
fn changed_frame_values_are_one_step_when_the_typing_ends() {
    let mut session = with_frames(vec![frame("Mine", 8)]);
    let rev = session.history.rev;
    for columns in [9, 10, 11] {
        open_frame(&mut session, 0, frame("Mine", columns)).unwrap();
    }
    assert!(session.has_open_ops());
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.prj.forms.frames[0].columns, 11);
    session.undo();
    assert_eq!(session.prj.forms.frames[0].columns, 8);
    // The values as they are, and a row that is gone, are no edit.
    no_step(&mut session, |s| {
        open_frame(s, 0, frame("Mine", 8)).unwrap();
        open_frame(s, 5, frame("Mine", 3)).unwrap();
        assert!(!s.has_open_ops());
    });
}

#[test]
fn a_frame_with_a_measure_that_is_not_a_number_can_still_be_edited() {
    let odd = PlotFrame { margin: f32::NAN, ..frame("Odd", 8) };
    let mut session = with_frames(vec![odd.clone()]);
    no_step(&mut session, |s| open_frame(s, 0, odd.clone()).unwrap());
    open_frame(&mut session, 0, PlotFrame { columns: 9, ..odd.clone() }).unwrap();
    session.commit(true);
    assert_eq!(session.prj.forms.frames[0].columns, 9);
    // A step that changes nothing does not carry the forms.
    no_step(&mut session, |s| pages_step(s, Step::DeleteFrame(3, "Gone".into())).unwrap());
}

#[test]
fn copying_a_frame_and_making_it_the_default_are_one_step_each() {
    let mut session = with_frames(Vec::new());
    one_step(&mut session, |s| pages_step(s, Step::CopyFrame { from: "A4 portrait".into(), name: "A4 (copy)".into() })).unwrap();
    let copy = &session.prj.forms.frames[0];
    assert_eq!((copy.name.as_str(), copy.landscape), ("A4 (copy)", false));
    one_step(&mut session, |s| pages_step(s, Step::DefaultFrame("A4 (copy)".into()))).unwrap();
    assert_eq!(session.prj.forms.default_frame, "A4 (copy)");
}

#[test]
fn deleting_a_frame_removes_the_row_clicked_where_names_repeat() {
    let mut session = with_frames(vec![frame("Twin", 1), frame("Twin", 2), frame("Other", 3)]);
    one_step(&mut session, |s| pages_step(s, Step::DeleteFrame(1, "Twin".into()))).unwrap();
    assert_eq!(session.prj.forms.frames.iter().map(|f| f.columns).collect::<Vec<_>>(), [1, 3]);
    // The frames changed since the click: the frame of the name.
    one_step(&mut session, |s| pages_step(s, Step::DeleteFrame(0, "Other".into()))).unwrap();
    assert_eq!(session.prj.forms.frames.iter().map(|f| f.columns).collect::<Vec<_>>(), [1]);
    no_step(&mut session, |s| pages_step(s, Step::DeleteFrame(0, "Gone".into())).unwrap());
}

#[test]
fn renaming_a_frame_takes_its_pages_templates_and_the_default_along_in_old_files() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.forms.frames = vec![frame("Twin", 1), frame("Twin", 2)];
    prj.forms.default_frame = "Twin".into();
    // An old file: every page id 0.
    for pg in &mut prj.pages {
        pg.id = 0;
    }
    prj.pages[0].frame = "Twin".into();
    prj.page_templates.push(openecraft_core::page_templates::PageTemplate { name: "T".into(), frame: "Twin".into(), ..Default::default() });
    // A page template of a standard and a pin to General follow too.
    prj.standards.order = vec!["iec".into()];
    prj.standards.libraries.entry("iec".into()).or_default().page_template.push(openecraft_core::page_templates::PageTemplate { name: "I".into(), frame: "Twin".into(), ..Default::default() });
    prj.standards.pins.entry("plot_frame".into()).or_default().insert("Twin".into(), "general".into());
    // A stored standard outside the list with a frame Twin of its own keeps its template as it is.
    let nfpa = prj.standards.libraries.entry("nfpa".into()).or_default();
    nfpa.plot_frame.push(frame("Twin", 3));
    nfpa.page_template.push(openecraft_core::page_templates::PageTemplate { name: "N".into(), frame: "Twin".into(), ..Default::default() });
    let mut session = Session::new(prj, None);
    one_step(&mut session, |s| pages_step(s, Step::RenameFrame { index: 1, old: "Twin".into(), new: "Single".into() })).unwrap();
    let prj = &session.prj;
    assert_eq!(prj.forms.frames.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Twin", "Single"]);
    assert_eq!((prj.pages[0].frame.as_str(), prj.page_templates[0].frame.as_str(), prj.forms.default_frame.as_str()), ("Single", "Single", "Single"));
    assert_eq!(prj.standards.libraries["iec"].page_template[0].frame, "Single");
    assert_eq!(prj.standards.pins["plot_frame"].get("Single").map(String::as_str), Some("general"));
    assert!(!prj.standards.pins["plot_frame"].contains_key("Twin"));
    assert_eq!(prj.standards.libraries["nfpa"].page_template[0].frame, "Twin");
}

#[test]
fn the_tab_follows_the_frame_a_step_made_or_deleted() {
    let ctx = Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.frame_step(&ctx, Some(Step::CopyFrame { from: "A3 landscape".into(), name: "Mine".into() }));
    assert_eq!((app.pages_ui.frame.as_str(), app.pages_ui.rename.as_str()), ("Mine", "Mine"));
    let i = app.session.prj.forms.frames.iter().position(|f| f.name == "Mine").unwrap();
    app.frame_step(&ctx, Some(Step::RenameFrame { index: i, old: "Mine".into(), new: "Ours".into() }));
    assert_eq!(app.pages_ui.frame, "Ours");
    app.frame_step(&ctx, Some(Step::DeleteFrame(i, "Ours".into())));
    assert!(app.pages_ui.frame.is_empty());
    assert!(app.session.prj.forms.frames.iter().all(|f| f.name != "Ours"));
}

#[test]
fn page_templates_are_saved_inserted_and_deleted_in_one_step_each() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let pages = session.prj.pages.len();
    let t = openecraft_core::page_templates::from_page(&session.prj, 0, " Mine ");
    one_step(&mut session, |s| pages_step(s, Step::SaveTemplate(Box::new(t.clone())))).unwrap();
    assert!(session.prj.page_templates.iter().any(|t| t.name == "Mine"));
    let added = one_step(&mut session, |s| pages_step(s, Step::InsertTemplate(Box::new(t.clone()), 1))).unwrap();
    assert_eq!(added, Some(1));
    assert_eq!(session.prj.pages.len(), pages + 1);
    assert_eq!(session.prj.pages[1].kind, t.kind);
    one_step(&mut session, |s| pages_step(s, Step::DeleteTemplate("Mine".into()))).unwrap();
    assert!(session.prj.page_templates.iter().all(|t| t.name != "Mine"));
    no_step(&mut session, |s| pages_step(s, Step::DeleteTemplate("Mine".into())).unwrap());
}

#[test]
fn a_file_replaces_the_document_of_its_page_or_becomes_a_new_page() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let pages = session.prj.pages.len();
    let new = |replace| Step::Document { replace, after: 0, name: "a.txt".into(), bytes: b"one".to_vec() };
    let added = one_step(&mut session, |s| pages_step(s, new(None))).unwrap();
    assert_eq!(added, Some(1));
    assert_eq!(session.prj.pages.len(), pages + 1);
    assert_eq!(session.prj.pages[1].kind, PageKind::Document);
    let replaced = one_step(&mut session, |s| pages_step(s, Step::Document { replace: Some(1), after: 0, name: "b.txt".into(), bytes: b"two".to_vec() })).unwrap();
    assert_eq!(replaced, None);
    assert_eq!(session.prj.pages.len(), pages + 1);
    assert_eq!(session.prj.pages[1].graphics().document().map(|d| d.name.as_str()), Some("b.txt"));
    // The page waiting for the file is no document page (any more): a new page.
    assert_ne!(session.prj.pages[0].kind, PageKind::Document);
    assert_eq!(one_step(&mut session, |s| pages_step(s, new(Some(0)))).unwrap(), Some(1));
    assert_eq!(session.prj.pages.len(), pages + 2);
}

#[test]
fn path_areas_set_in_the_dialog_are_one_step_and_drawn_in_the_preview() {
    let mut session = with_frames(vec![frame("Mine", 4)]);
    let even = session.prj.forms.frames[0].clone();
    assert!(area_rects(&even).is_empty());
    // One by one: the even columns and rows as areas, naming every position the same.
    let mut f = even.clone();
    edit_areas(&mut f, Areas::Free);
    assert_eq!((f.column_areas.len(), f.row_areas.len()), (4, 6));
    for x in [30.0, 120.0, 250.0, 400.0] {
        let at = openecraft_core::geom::p(x, 100.0);
        assert_eq!((f.column_index(at), f.row_index(at)), (even.column_index(at), even.row_index(at)));
    }
    f.column_areas[1][1] = 30.0;
    edit_areas(&mut f, Areas::Add(true));
    edit_areas(&mut f, Areas::Remove(false, 0));
    assert_eq!(f.column_areas[4], [f.column_areas[3][0] + f.column_areas[3][1], f.column_areas[3][1]]);
    assert_eq!(f.row_areas.len(), 5);
    let rects = area_rects(&f);
    assert_eq!(rects.len(), 10);
    assert_eq!((rects[1].min.x, rects[1].width()), (f.column_areas[1][0], 30.0));
    assert_eq!(rects[0].height(), f.area().height());
    one_step(&mut session, |s| {
        open_frame(s, 0, f.clone()).unwrap();
        s.commit(true);
    });
    assert_eq!(session.prj.forms.frames[0].column_areas, f.column_areas);
    // Even again: one step back to the grid.
    let mut g = f.clone();
    edit_areas(&mut g, Areas::Even);
    assert!(g.same(&PlotFrame { column_areas: Vec::new(), row_areas: Vec::new(), ..f }));
    one_step(&mut session, |s| {
        open_frame(s, 0, g).unwrap();
        s.commit(true);
    });
    assert!(session.prj.forms.frames[0].column_areas.is_empty());
}

#[test]
fn the_frame_tab_shows_path_areas_without_writing() {
    let frame = PlotFrame { name: "Free".into(), column_areas: vec![[20.0, 200.0], [220.0, 40.0]], row_areas: vec![[20.0, 100.0]], ..Default::default() };
    let ctx = Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = Project::clone(&app.session.prj);
    prj.forms.frames = vec![frame.clone()];
    app.session = Session::new(prj, None);
    app.pages_ui.frame = frame.name.clone();
    app.pages_ui.rename = frame.name.clone();
    let rev = app.session.history.rev;
    draw_frame_tab(&mut app, &ctx);
    assert_eq!(app.session.prj.forms.frames, vec![frame]);
    assert_eq!(app.session.history.rev, rev);
}

/// #1362: copying the built-in cover sheet and laying a cover sheet out as items are one undo
/// step each; a failed copy writes nothing.
#[test]
fn copying_the_cover_template_and_laying_out_a_cover_sheet_are_one_step_each() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    one_step(&mut session, |s| pages_step(s, Step::CopyTemplate { from: "Cover sheet".into(), name: "ACME cover".into() })).unwrap();
    assert!(session.prj.page_templates.iter().any(|t| t.name == "ACME cover" && !t.content.texts.is_empty()));
    no_step(&mut session, |s| assert!(pages_step(s, Step::CopyTemplate { from: "Cover sheet".into(), name: "ACME cover".into() }).is_err()));
    assert_eq!(session.prj.pages[0].kind, PageKind::Cover);
    one_step(&mut session, |s| pages_step(s, Step::EditCover(0))).unwrap();
    assert!(openecraft_core::cover::own_layout(&session.prj, &session.prj.pages[0]));
    no_step(&mut session, |s| assert!(pages_step(s, Step::EditCover(0)).is_err()));
}
