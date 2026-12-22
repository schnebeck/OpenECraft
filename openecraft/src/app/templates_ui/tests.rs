use super::*;
// uses of the module
use crate::session::Session;
use openecraft_panes::app::keep_refusal;
use openecraft_core::project_templates::{TemplateFormula, TemplateParameter};

#[test]
fn the_pane_asks_to_save_only_when_the_button_is_used() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut save = true;
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 900.))), ..Default::default() }, |ui| {
        save = template_pane(&mut session, ui);
    })
    .drop_without_applying_deltas();
    assert!(!save);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

/// The demo with two parameters and two formulas.
fn parametric() -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    prj.template.parameters = ["POWER_KW", "CURRENT"].map(|name| TemplateParameter { name: name.into(), ..Default::default() }).to_vec();
    prj.template.formulas = ["SIZE", "FUSE"].map(|name| TemplateFormula { name: name.into(), formula: "1".into(), ..Default::default() }).to_vec();
    Session::new(prj, None)
}

fn draft(session: &Session) -> Draft {
    Draft { template: session.prj.template.clone(), conditions: session.prj.pages.iter().map(|p| p.condition.clone()).collect() }
}

/// Runs `f`, checks that it wrote one undo step named `name` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, name: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_command(session), name);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

fn draw(session: &mut Session) -> bool {
    let ctx = egui::Context::default();
    let mut save = false;
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 900.))), ..Default::default() }, |ui| {
        save = template_pane(session, ui);
    })
    .drop_without_applying_deltas();
    save
}

#[test]
fn drawing_the_pane_twice_writes_nothing() {
    let mut session = parametric();
    let (rev, writes, before) = (session.history.rev, session.prj.writes(), project(&session));
    assert!(!draw(&mut session));
    assert!(!draw(&mut session));
    assert_eq!((session.history.rev, session.prj.writes(), session.has_open_ops()), (rev, writes, false));
    assert_eq!(project(&session), before);
}

#[test]
fn adding_and_removing_rows_are_one_named_step_each() {
    let mut session = parametric();
    one_step(&mut session, "add_template_parameter", |s| template_step(s, Step::AddParameter)).unwrap();
    assert_eq!(session.prj.template.parameters.len(), 3);
    assert_eq!(session.prj.template.parameters[2].name, "PARAMETER3");
    one_step(&mut session, "add_template_formula", |s| template_step(s, Step::AddFormula)).unwrap();
    assert_eq!(session.prj.template.formulas[2].name, "VALUE3");
    one_step(&mut session, "delete_template_parameter", |s| template_step(s, Step::DeleteParameter(1, "CURRENT".into()))).unwrap();
    assert!(session.prj.template.parameters.iter().all(|p| p.name != "CURRENT"));
    one_step(&mut session, "delete_template_formula", |s| template_step(s, Step::DeleteFormula(0, "SIZE".into()))).unwrap();
    assert!(session.prj.template.formulas.iter().all(|f| f.name != "SIZE"));
}

#[test]
fn removing_a_row_that_changed_is_refused_and_changes_nothing() {
    let mut session = parametric();
    let (before, rev) = (project(&session), session.history.rev);
    for step in [
        Step::DeleteParameter(0, "CURRENT".into()),
        Step::DeleteParameter(7, "POWER_KW".into()),
        Step::DeleteFormula(1, "SIZE".into()),
        Step::DeleteFormula(9, "FUSE".into()),
    ] {
        assert!(template_step(&mut session, step).is_err());
    }
    assert_eq!((project(&session), session.history.rev), (before, rev));
    assert!(!session.has_open_ops());
}

#[test]
fn typing_is_one_step_when_the_typing_ends_and_sets_the_page_conditions() {
    let mut session = parametric();
    let before = project(&session);
    let rev = session.history.rev;
    for text in ["Mo", "Motor"] {
        let mut d = draft(&session);
        d.template.name = text.into();
        d.template.parameters[0].label = text.into();
        d.conditions[0] = format!("REPORTS={text}");
        open_template(&mut session, d).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let after = project(&session);
    assert_eq!((after.template.name.as_str(), after.template.parameters[0].label.as_str(), after.pages[0].condition.as_str()), ("Motor", "Motor", "REPORTS=Motor"));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(project(&session), after);
}

#[test]
fn typing_that_changes_nothing_writes_nothing() {
    let mut session = parametric();
    let writes = session.prj.writes();
    let same = draft(&session);
    open_template(&mut session, same).unwrap();
    assert_eq!(session.prj.writes(), writes);
    assert!(!session.has_open_ops());
}

#[test]
fn a_click_commits_the_typing_before_it_as_a_step_of_its_own() {
    let mut session = parametric();
    let rev = session.history.rev;
    let mut d = draft(&session);
    d.template.description = "typed".into();
    open_template(&mut session, d).unwrap();
    template_step(&mut session, Step::AddFormula).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    session.undo();
    assert_eq!(session.prj.template.description, "typed");
}

#[test]
fn a_refusal_stays_on_top_of_the_pane_through_idle_frames_until_the_user_acts() {
    let mut session = parametric();
    let ctx = egui::Context::default();
    let shown = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<String>(egui::Id::unique(ERROR_KEY)));
    let refusal = template_step(&mut session, Step::DeleteParameter(0, "CURRENT".into())).unwrap_err();
    keep_refusal(&ctx, ERROR_KEY, Some(refusal.clone()), true);
    for n in 0..3 {
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 900.))), time: Some(f64::from(n) * 0.1), ..Default::default() }, |ui| {
            template_pane(&mut session, ui);
        })
        .drop_without_applying_deltas();
        assert_eq!(shown(&ctx), Some(refusal.clone()), "frame {n}");
    }
    keep_refusal(&ctx, ERROR_KEY, None, true);
    assert_eq!(shown(&ctx), None);
}

#[test]
fn typing_in_the_template_sets_the_template_field_and_not_the_pages() {
    let mut session = parametric();
    let mut d = draft(&session);
    d.template.name = "Only the name".into();
    open_template(&mut session, d).unwrap();
    session.commit(true);
    let entry = session.history.log().entries().last().unwrap();
    assert!(entry.txn.ops.iter().all(|op| matches!(op, openecraft_core::engine::Op::Typed(openecraft_core::engine::TypedOp::SetField { .. }))));
    assert_eq!(entry.txn.ops.len(), 1);
}

#[test]
fn a_project_from_a_template_takes_the_creator_and_date_chosen_and_the_template_comes_first() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let machine = templates::builtin("Machine").unwrap();
    app.ask_start(machine);
    let mut s = app.templates_ui.start.take().expect("the name, creator and date are asked for");
    assert_eq!(s.date, openecraft_ui::io::local_today());
    (s.name, s.creator, s.date) = ("Line 9".into(), "NS".into(), "2026-12-08".into());
    app.start_from_template(&ctx, &s);
    let info = &app.session.prj.info;
    assert_eq!((info.name.as_str(), info.creator.as_str(), info.date.as_str()), ("Line 9", "NS", "2026-12-08"));
    assert_eq!(app.templates_ui.recent, vec!["Machine".to_string()]);
    let lib = crate::recent::recent_first(app.template_library(), |(t, _)| templates::name(t), &app.templates_ui.recent);
    assert_eq!(templates::name(&lib[0].0), "Machine");
}

#[test]
fn a_name_and_creator_left_as_they_are_come_from_the_template() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session.prj.test_edit().info.creator = "J. Doe".into();
    // The name the template computes from its parameters.
    app.ask_start(templates::builtin("Motor starter direct on line").unwrap());
    let mut s = app.templates_ui.start.take().unwrap();
    s.values.insert("MOTOR".into(), "M7".into());
    app.start_from_template(&ctx, &s);
    assert_eq!(app.session.prj.info.name, "M7");
    // The template's own creator, though another project is open.
    let mut t = templates::builtin("Machine").unwrap();
    t.info.creator = "ACME Engineering".into();
    app.ask_start(t.clone());
    let s = app.templates_ui.start.take().unwrap();
    assert_eq!(s.creator, "ACME Engineering");
    app.start_from_template(&ctx, &s);
    assert_eq!((app.session.prj.info.name.as_str(), app.session.prj.info.creator.as_str()), (tr("New project"), "ACME Engineering"));
    // Fields left blank are not given: the template's creator, today.
    let mut s = { app.ask_start(t.clone()); app.templates_ui.start.take().unwrap() };
    (s.creator, s.date) = (String::new(), " ".into());
    app.start_from_template(&ctx, &s);
    assert_eq!((app.session.prj.info.creator.as_str(), app.session.prj.info.date.clone()), ("ACME Engineering", openecraft_ui::io::local_today()));
    // A display name may hold any character.
    app.ask_start(t);
    let mut s = app.templates_ui.start.take().unwrap();
    s.name = "Line 1/2".into();
    app.start_from_template(&ctx, &s);
    assert_eq!(app.session.prj.info.name, "Line 1/2");
}

#[test]
fn a_template_counts_as_used_only_once_its_project_is_started() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session.prj.test_edit().info.company = "Changed".into();
    app.session.commit(true);
    app.ask_start(templates::builtin("Machine").unwrap());
    let s = app.templates_ui.start.take().unwrap();
    app.start_from_template(&ctx, &s);
    assert!(app.discard.pending().is_some(), "the unsaved changes are asked about first");
    app.discard.cancel();
    assert!(app.templates_ui.recent.is_empty());
    assert_eq!(app.session.prj.info.company, "Changed");
    // A deleted template (or one that is gone) leaves those used lately.
    let gone = format!("Gone {}", std::process::id());
    app.templates_ui.recent = vec![gone.clone(), "Machine".into()];
    app.delete_template(&ctx, &gone);
    assert_eq!(app.templates_ui.recent, vec!["Machine".to_string()]);
}

#[test]
fn a_template_without_creator_offers_the_user_and_not_the_creator_of_the_open_project() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session.prj.test_edit().info.creator = "M. Weber".into();
    app.remote.user = "ns".into();
    let mut t = templates::builtin("Machine").unwrap();
    t.info.creator.clear();
    app.ask_start(t.clone());
    let s = app.templates_ui.start.take().unwrap();
    assert_eq!((s.creator.as_str(), s.date.clone()), ("ns", openecraft_ui::io::local_today()));
    // Without a user: the override identity, else the account name of this computer.
    use openecraft_core::settings::{account_name, with_levels, Levels, IDENTITY};
    app.remote.user.clear();
    with_levels(Levels::default(), || app.ask_start(t.clone()));
    assert_eq!(app.templates_ui.start.take().unwrap().creator, account_name().trim());
    let user = Levels { user: [(IDENTITY.to_string(), "J. Doe".to_string())].into_iter().collect(), ..Levels::default() };
    with_levels(user, || app.ask_start(t));
    assert_eq!(app.templates_ui.start.take().unwrap().creator, "J. Doe");
}

#[test]
fn a_template_file_is_started_through_the_same_questions() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let t = templates::builtin("Motor starter direct on line").unwrap();
    let file = std::env::temp_dir().join(format!("openecraft-template-file-{}.oec", std::process::id()));
    std::fs::write(&file, t.to_json()).unwrap();
    app.io.open_path(&file.display().to_string(), crate::io::Purpose::ProjectTemplate).unwrap();
    app.poll_loaded(&ctx);
    let _ = std::fs::remove_file(&file);
    let s = app.templates_ui.start.take().expect("the name, creator, date and parameters are asked for");
    assert!(s.values.contains_key("MOTOR"));
}

#[test]
fn a_template_file_asks_about_unsaved_changes_once() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session.prj.test_edit().info.company = "Changed".into();
    app.session.commit(true);
    // The file dialog opens without a question ...
    assert!(!app.replaces(crate::commands::Cmd::NewFromTemplateFile));
    assert!(app.replaces(crate::commands::Cmd::Open));
    let file = std::env::temp_dir().join(format!("openecraft-template-once-{}.oec", std::process::id()));
    std::fs::write(&file, templates::builtin("Machine").unwrap().to_json()).unwrap();
    app.io.open_path(&file.display().to_string(), crate::io::Purpose::ProjectTemplate).unwrap();
    app.poll_loaded(&ctx);
    let _ = std::fs::remove_file(&file);
    assert!(app.discard.pending().is_none());
    // ... and Create in the Start dialog asks, once.
    let s = app.templates_ui.start.take().unwrap();
    app.start_from_template(&ctx, &s);
    assert!(app.discard.pending().is_some());
}

#[test]
fn a_project_from_a_template_without_a_creator_is_by_the_order_of_signers_and_a_cleared_creator_stays() {
    use openecraft_core::settings::{account_name, with_levels, Levels, IDENTITY};
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.remote.user = account_name();
    let mut t = templates::builtin("Machine").unwrap();
    t.info.creator = String::new();
    let levels = || Levels { user: [(IDENTITY.to_string(), "J. Doe".to_string())].into_iter().collect(), ..Levels::default() };
    with_levels(levels(), || {
        app.ask_start(t.clone());
        let mut s = app.templates_ui.start.take().unwrap();
        assert_eq!(s.creator, "J. Doe");
        app.start_from_template(&ctx, &s);
        assert_eq!(app.session.prj.info.creator, "J. Doe");
        // A creator the user cleared stays cleared.
        s.creator = String::new();
        app.start_from_template(&ctx, &s);
        assert_eq!(app.session.prj.info.creator, "");
    });
    app.remote.user = "bob".into();
    app.remote.sign_in.signed_in = true;
    with_levels(levels(), || app.ask_start(t));
    assert_eq!(app.templates_ui.start.take().unwrap().creator, "bob");
}

#[test]
fn a_new_project_is_metric_unless_the_us_conventions_are_chosen() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.ask_start(templates::builtin("Machine").unwrap());
    let s = app.templates_ui.start.take().unwrap();
    assert!(!s.us, "metric by default");
    app.start_from_template(&ctx, &s);
    assert!(!openecraft_core::us::inches(&app.session.prj));
    assert!(app.session.prj.standards.order.is_empty());

    app.ask_start(templates::builtin("Machine").unwrap());
    let mut s = app.templates_ui.start.take().unwrap();
    s.us = true;
    app.start_from_template(&ctx, &s);
    let prj = &app.session.prj;
    assert!(openecraft_core::us::inches(prj));
    assert_eq!(prj.standards.order, ["nfpa"]);
    assert_eq!(prj.forms.default_frame, openecraft_core::frame::LADDER);
}
