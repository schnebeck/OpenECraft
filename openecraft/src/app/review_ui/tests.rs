use super::*;
use crate::session::Session;
use openecraft_core::geom::p;
use openecraft_core::model::Project;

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

fn session() -> Session {
    Session::new(openecraft_core::sample::demo_project(), None)
}

fn page(session: &Session) -> u64 {
    session.prj.pages[0].id
}

fn add_comment(session: &mut Session) -> Target {
    let page = page(session);
    let hit = review_step(session, Step::AddComment { page, at: p(12.0, 34.0), user: "nils".into(), date: "2026-12-07".into() }).unwrap();
    let Some(Hit::Comment(id)) = hit else { panic!("a comment was added") };
    Target::comment(&session.prj.review, id).unwrap()
}

fn add_markup(session: &mut Session, kind: MarkupKind, text: &str) -> Target {
    let page = page(session);
    let m = review::Markup { page, kind, a: p(1.0, 2.0), b: p(30.0, 40.0), text: text.into(), author: "nils".into(), date: "2026-12-07".into(), ..Default::default() };
    let Some(Hit::Markup(id)) = review_step(session, Step::AddMarkup(m)).unwrap() else { panic!("a markup was added") };
    let row = session.prj.review.markups.iter().position(|m| m.id == id).unwrap();
    Target::Markup { id, row }
}

fn app() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    (ctx, app)
}

#[test]
fn drawing_the_pane_writes_nothing() {
    let (ctx, mut app) = app();
    let mut session = session();
    let comment = add_comment(&mut session);
    let text = add_markup(&mut session, MarkupKind::Text, "move it");
    add_markup(&mut session, MarkupKind::Rect, "");
    // A position that is not a number never equals itself: nothing may compare it.
    session.prj.test_edit().review.comments[0].pos = p(f32::NAN, 1.0);
    session.commit(true);
    app.replace_project(Project::clone(&session.prj), None);
    app.editor.review_layer = true;
    let (before, rev) = (project(&app.session), app.session.history.rev);
    for selected in [Hit::Comment(match comment { Target::Comment { id, .. } => id, _ => 0 }), Hit::Markup(match text { Target::Markup { id, .. } => id, _ => 0 })] {
        app.review_ui.selected = Some(selected);
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 900.))), ..Default::default() }, |ui| app.review_tab(ui)).drop_without_applying_deltas();
            app.session.commit(true);
        }
    }
    assert_eq!(app.session.history.rev, rev);
    assert!(!app.session.has_open_ops());
    // Compared as text: a position that is not a number is not equal to itself.
    assert_eq!(format!("{:?}", app.session.prj.review), format!("{:?}", before.review));
}

#[test]
fn every_click_is_one_step_with_exact_undo_and_redo() {
    let mut session = session();
    let comment = one_step(&mut session, add_comment);
    let markup = one_step(&mut session, |s| add_markup(s, MarkupKind::Text, "a"));
    let request = session.edit(openecraft_core::engine::Origin::Editor, "add_request", |prj| review::add_request(prj, "Change", "nils", "2026-12-07"));
    let clicks = vec![
        Step::Status(comment, Status::Resolved),
        Step::Status(comment, Status::Open),
        Step::Request(comment, request),
        Step::Request(comment, 0),
        Step::Reply { target: comment, user: "anna".into(), date: "2026-12-08".into(), text: "  done  ".into() },
        Step::MarkupDone(markup, true),
        Step::MarkupDone(markup, false),
        Step::DeleteMarkup(markup),
        Step::DeleteComment(comment),
    ];
    for click in clicks {
        one_step(&mut session, |s| review_step(s, click)).unwrap();
    }
    let r = &session.prj.review;
    assert!(r.live_comments().next().is_none() && r.live_markups().next().is_none());
    let c = &r.comments[0];
    assert_eq!((c.replies.len(), c.replies[0].text.as_str(), c.replies[0].author.as_str()), (1, "done", "anna"));
}

#[test]
fn what_a_click_adds_is_given_back_and_keeps_who_and_when() {
    let mut session = session();
    let Target::Comment { id, row } = add_comment(&mut session) else { unreachable!() };
    let c = &session.prj.review.comments[row];
    assert_eq!((c.id, c.rev, c.author.as_str(), c.date.as_str(), c.pos, c.text.as_str()), (id, 1, "nils", "2026-12-07", p(12.0, 34.0), ""));
    let Target::Markup { id: mid, row } = add_markup(&mut session, MarkupKind::Line, "") else { unreachable!() };
    assert_ne!(mid, id);
    let m = &session.prj.review.markups[row];
    assert_eq!((m.rev, m.author.as_str(), m.a, m.b), (1, "nils", p(1.0, 2.0), p(30.0, 40.0)));
}

#[test]
fn typing_a_text_is_one_step_when_it_ends() {
    let mut session = session();
    let comment = add_comment(&mut session);
    let markup = add_markup(&mut session, MarkupKind::Text, "a");
    let (before, rev) = (project(&session), session.history.rev);
    for text in ["c", "ch", "check"] {
        open_text(&mut session, comment, text).unwrap();
    }
    for text in ["m", "mo", "move"] {
        open_text(&mut session, markup, text).unwrap();
    }
    assert_eq!(session.history.rev, rev, "nothing committed while typing");
    assert!(session.commit(true));
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!((session.prj.review.comments[0].text.as_str(), session.prj.review.markups[0].text.as_str()), ("check", "move"));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(session.prj.review.comments[0].text, "check");
    // The text it has opens nothing.
    open_text(&mut session, comment, "check").unwrap();
    assert!(!session.has_open_ops());
}

#[test]
fn a_click_commits_the_typing_before_it_as_a_step_of_its_own() {
    let mut session = session();
    let comment = add_comment(&mut session);
    open_text(&mut session, comment, "check").unwrap();
    let rev = session.history.rev;
    review_step(&mut session, Step::Status(comment, Status::Resolved)).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    session.undo();
    assert_eq!((session.prj.review.comments[0].text.as_str(), session.prj.review.comments[0].status), ("check", Status::Open));
}

#[test]
fn a_step_for_what_is_gone_changes_nothing() {
    let mut session = session();
    let comment = add_comment(&mut session);
    let markup = add_markup(&mut session, MarkupKind::Text, "a");
    review_step(&mut session, Step::DeleteComment(comment)).unwrap();
    let Target::Markup { id, row } = markup else { unreachable!() };
    let (before, rev) = (project(&session), session.history.rev);
    let missing = [
        Step::Status(comment, Status::Resolved),
        Step::DeleteComment(comment),
        Step::Reply { target: comment, user: "a".into(), date: "d".into(), text: "t".into() },
        Step::MarkupDone(Target::Markup { id, row: row + 5 }, true),
        Step::DeleteMarkup(Target::Markup { id: id + 1, row }),
        Step::DeleteMarkup(Target::Comment { id, row }),
    ];
    for step in missing {
        assert_eq!(review_step(&mut session, step), Err(gone()));
    }
    assert_eq!(open_text(&mut session, comment, "x"), Err(gone()));
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
}

#[test]
fn a_repeated_id_in_an_old_file_is_addressed_by_its_row() {
    let mut session = session();
    add_comment(&mut session);
    let mut twin = session.prj.review.comments[0].clone();
    twin.text = "second".into();
    session.edit(openecraft_core::engine::Origin::Editor, "twin", |prj| prj.review.comments.push(twin));
    let id = session.prj.review.comments[0].id;
    let second = Target::Comment { id, row: 1 };
    one_step(&mut session, |s| review_step(s, Step::Status(second, Status::Rejected))).unwrap();
    assert_eq!((session.prj.review.comments[0].status, session.prj.review.comments[1].status), (Status::Open, Status::Rejected));
    open_text(&mut session, second, "typed").unwrap();
    assert!(session.commit(true));
    assert_eq!((session.prj.review.comments[0].text.as_str(), session.prj.review.comments[1].text.as_str()), ("", "typed"));
    one_step(&mut session, |s| review_step(s, Step::DeleteComment(second))).unwrap();
    assert_eq!(session.prj.review.live_comments().count(), 1);
}

#[test]
fn the_review_tools_add_one_step_each_and_a_failing_step_keeps_the_state_of_the_pane() {
    let (ctx, mut app) = app();
    app.replace_project(openecraft_core::sample::demo_project(), None);
    let rev = app.session.history.rev;
    app.editor.set_tool(Tool::Comment);
    app.review_input(&ctx, ReviewInput::Comment(p(5.0, 6.0)));
    assert_eq!(app.session.history.rev, rev + 1);
    assert!(matches!(app.editor.tool, Tool::Select));
    let Some(Hit::Comment(id)) = app.review_ui.selected else { panic!("the new comment is selected") };
    assert_eq!(app.session.prj.review.comment(id).unwrap().pos, p(5.0, 6.0));
    // A text markup without a text takes the word Text; the typed text of the pane is kept for the next one.
    app.review_input(&ctx, ReviewInput::Markup(MarkupKind::Text, review::Pen::Red, p(1.0, 1.0), p(1.0, 1.0)));
    assert_eq!(app.session.history.rev, rev + 2);
    assert_eq!(app.session.prj.review.markups[0].text, tr("Text"));
    app.session.undo();
    assert!(app.session.prj.review.markups.is_empty());
    // The comment goes away under the pane: the reply is refused, stays typed and the comment stays selected.
    let target = Target::comment(&app.session.prj.review, id).unwrap();
    review_step(&mut app.session, Step::DeleteComment(target)).unwrap();
    app.review_ui.reply = "typed reply".into();
    app.review_ui.selected = Some(Hit::Comment(id));
    let (before, rev) = (project(&app.session), app.session.history.rev);
    assert!(!app.review_edit(&ctx, Step::Reply { target, user: "a".into(), date: "d".into(), text: "typed reply".into() }));
    assert_eq!((app.review_ui.reply.as_str(), app.review_ui.selected), ("typed reply", Some(Hit::Comment(id))));
    assert_eq!((project(&app.session), app.session.history.rev), (before, rev));
}

fn same_review(a: &review::Review, b: &review::Review) -> bool {
    // As text: a position that is not a number is not equal to itself.
    format!("{a:?}") == format!("{b:?}")
}

fn draw(ctx: &egui::Context, app: &mut App) {
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 900.))), ..Default::default() }, |ui| app.review_tab(ui)).drop_without_applying_deltas();
    app.session.commit(true);
}

#[test]
fn a_review_with_a_position_that_is_not_a_number_can_still_be_edited_in_one_step_each() {
    let mut session = session();
    let comment = add_comment(&mut session);
    let markup = add_markup(&mut session, MarkupKind::Text, "a");
    {
        let r = &mut session.prj.test_edit().review;
        r.comments[0].pos = p(f32::NAN, 1.0);
        r.markups[0].b = p(2.0, f32::NAN);
    }
    session.commit(true);
    let clicks = vec![
        Step::Status(comment, Status::Resolved),
        Step::Reply { target: comment, user: "a".into(), date: "d".into(), text: "t".into() },
        Step::MarkupDone(markup, true),
        Step::DeleteMarkup(markup),
        Step::AddComment { page: page(&session), at: p(1.0, 1.0), user: "a".into(), date: "d".into() },
    ];
    for click in clicks {
        let (before, rev) = (session.prj.review.clone(), session.history.rev);
        review_step(&mut session, click).unwrap();
        assert_eq!(session.history.rev, rev + 1, "one undo step");
        let after = session.prj.review.clone();
        session.undo();
        assert!(same_review(&session.prj.review, &before));
        session.redo();
        assert!(same_review(&session.prj.review, &after));
    }
    let (before, rev) = (session.prj.review.clone(), session.history.rev);
    open_text(&mut session, comment, "typed").unwrap();
    open_text(&mut session, comment, "typed more").unwrap();
    assert!(session.commit(true));
    assert_eq!((session.history.rev, session.prj.review.comments[0].text.as_str()), (rev + 1, "typed more"));
    session.undo();
    assert!(same_review(&session.prj.review, &before));
}

#[test]
fn a_comment_listed_in_a_later_row_of_a_repeated_id_is_the_one_selected_and_acted_on() {
    let (ctx, mut app) = app();
    let mut session = session();
    add_comment(&mut session);
    let mut twin = session.prj.review.comments[0].clone();
    twin.text = "second".into();
    session.edit(openecraft_core::engine::Origin::Editor, "twin", |prj| prj.review.comments.push(twin));
    let id = session.prj.review.comments[0].id;
    app.replace_project(Project::clone(&session.prj), None);
    app.review_ui.select_comment(id, 1);
    assert_eq!(app.review_ui.selected_comment(&app.session.prj.review), Some(Target::Comment { id, row: 1 }));
    let rev = app.session.history.rev;
    draw(&ctx, &mut app);
    assert_eq!(app.review_ui.reply_for, Some(Target::Comment { id, row: 1 }), "the details are those of the second one");
    assert_eq!(app.session.history.rev, rev);
    // What the canvas hit has no row: the first live one of its id.
    app.review_ui.select(Some(Hit::Comment(id)));
    assert_eq!(app.review_ui.selected_comment(&app.session.prj.review), Some(Target::Comment { id, row: 0 }));
    // A row that no longer holds the id is not followed.
    app.review_ui.select_comment(id, 7);
    assert_eq!(app.review_ui.selected_comment(&app.session.prj.review), Some(Target::Comment { id, row: 0 }));
    // The pane acts on the selected row.
    app.review_ui.select_comment(id, 1);
    let target = app.review_ui.selected_comment(&app.session.prj.review).unwrap();
    assert!(app.review_edit(&ctx, Step::Status(target, Status::Rejected)));
    assert_eq!((app.session.prj.review.comments[0].status, app.session.prj.review.comments[1].status), (Status::Open, Status::Rejected));
}

#[test]
fn a_reply_typed_for_one_comment_is_not_offered_to_another() {
    let (ctx, mut app) = app();
    let mut session = session();
    add_comment(&mut session);
    add_comment(&mut session);
    app.replace_project(Project::clone(&session.prj), None);
    let ids: Vec<u64> = app.session.prj.review.comments.iter().map(|c| c.id).collect();
    app.review_ui.select_comment(ids[0], 0);
    draw(&ctx, &mut app);
    app.review_ui.reply = "for the first".into();
    draw(&ctx, &mut app);
    assert_eq!(app.review_ui.reply, "for the first");
    app.review_ui.select_comment(ids[1], 1);
    draw(&ctx, &mut app);
    assert_eq!(app.review_ui.reply, "", "another comment starts with no reply");
    // The first one was deleted by someone else: the reply typed for it is gone with it.
    app.review_ui.select_comment(ids[0], 0);
    draw(&ctx, &mut app);
    app.review_ui.reply = "for the first".into();
    app.session.edit(openecraft_core::engine::Origin::Editor, "gone", |prj| prj.review.comments[0].deleted = true);
    draw(&ctx, &mut app);
    assert_eq!(app.review_ui.selected, None);
    app.review_ui.select_comment(ids[1], 1);
    draw(&ctx, &mut app);
    assert_eq!(app.review_ui.reply, "");
}

#[test]
fn the_selection_and_the_reply_belong_to_the_project_window() {
    let (_ctx, mut app) = app();
    app.replace_project(openecraft_core::sample::demo_project(), None);
    let mut other = session();
    let target = add_comment(&mut other);
    let Target::Comment { id, .. } = target else { unreachable!() };
    app.open_project_window(Project::clone(&other.prj), None);
    let n = app.parked[0].project;
    let main = app.current;
    app.activate(n);
    app.review_ui.select_comment(id, 0);
    app.review_ui.reply = "typed in the other".into();
    app.review_ui.all_pages = true;
    app.activate(main);
    assert_eq!((app.review_ui.selected, app.review_ui.reply.as_str()), (None, ""));
    assert!(app.review_ui.all_pages, "what the pane lists is the user's choice");
    app.activate(n);
    assert_eq!((app.review_ui.selected, app.review_ui.reply.as_str()), (Some(Hit::Comment(id)), "typed in the other"));
}

#[test]
fn another_project_in_the_window_starts_with_no_selection_and_no_reply() {
    let (ctx, mut app) = app();
    let mut session = session();
    let Target::Comment { id, row } = add_comment(&mut session) else { unreachable!() };
    app.replace_project(Project::clone(&session.prj), None);
    app.review_ui.select_comment(id, row);
    draw(&ctx, &mut app);
    app.review_ui.reply = "for the old project".into();
    // The next project holds a comment with the same id in the same row: it is another comment.
    app.replace_project(Project::clone(&session.prj), None);
    assert_eq!((app.review_ui.selected, app.review_ui.reply.as_str(), app.review_ui.reply_for), (None, "", None));
    assert_eq!(app.review_ui.selected_comment(&app.session.prj.review), None);
}

/// The lines of the comments the pane listed before it read the view `comments`, from the same
/// code: number, status, page, author, first line and row.
fn former_comments(prj: &Project, st: &ReviewUi, page: usize) -> Vec<(usize, Status, String, String, String, usize)> {
    let page_id = prj.pages[page].id;
    let selected = st.selected_comment(&prj.review);
    let mut n = 0;
    let mut out = Vec::new();
    for (row, c) in prj.review.comments.iter().enumerate().filter(|(_, c)| !c.deleted) {
        n += 1;
        let this = selected == Some(Target::Comment { id: c.id, row });
        if !st.all_pages && c.page != page_id || !st.show_done && c.status.is_done() && !this {
            continue;
        }
        let at = prj.pages.iter().position(|p| p.id == c.page);
        let page_name = at.map(|i| openecraft_core::structure::page_full_name(&prj.pages[i])).unwrap_or_default();
        out.push((n, c.status, page_name, c.author.clone(), c.text.lines().next().unwrap_or("").to_string(), row));
    }
    out
}

#[test]
fn the_switches_of_the_list_of_comments_equal_those_before_the_view() {
    let mut session = session();
    let pages: Vec<u64> = session.prj.pages.iter().take(3).map(|p| p.id).collect();
    session.edit(openecraft_core::engine::Origin::Editor, "comments", |prj| {
        for k in 0..12u32 {
            let page = if k % 5 == 4 { 0 } else { pages[k as usize % pages.len()] };
            let id = review::add_comment(prj, page, p(k as f32, 1.0), &format!("user {}", k % 3), "2026-12-21", &format!("Comment {k}\nmore"));
            let c = prj.review.comments.iter_mut().find(|c| c.id == id).unwrap();
            c.status = Status::ALL[k as usize % 4];
            c.deleted = k % 7 == 3;
        }
    });
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let mut st = ReviewUi::default();
    let ids: Vec<(u64, usize)> = session.prj.review.comments.iter().enumerate().map(|(row, c)| (c.id, row)).collect();
    let mut compared = 0;
    for page in 0..pages.len() {
        for switches in 0..4u32 {
            for &(id, row) in ids.iter().step_by(3) {
                (st.all_pages, st.show_done) = (switches & 1 != 0, switches & 2 != 0);
                st.select_comment(id, row);
                let selected = st.selected_comment(&session.prj.review);
                st.shown_comments(page, selected);
                st.update(&mut session, &plugins);
                assert!(st.is_current(&session));
                let now: Vec<_> = st.shown_comments(page, selected).into_iter().map(|c| (c.number, c.status, c.page_name.clone(), c.author.clone(), c.first_line().to_string(), c.row)).collect();
                assert_eq!(now, former_comments(&session.prj, &st, page), "page {page}, switches {switches:b}, selected {id}");
                compared += 1;
            }
        }
    }
    assert_eq!(compared, pages.len() * 4 * ids.len().div_ceil(3));
}
