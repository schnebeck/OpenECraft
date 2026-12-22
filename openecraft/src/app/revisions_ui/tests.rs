use super::*;
// uses of the module
use crate::session::Session;
use openecraft_core::model::revision_style::MarkerLook;
use openecraft_core::model::Project;
use openecraft_core::revision::{self, Status};
use openecraft_i18n::tr_fmt;

#[test]
fn the_pane_fills_the_new_revision_form_without_writing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let rev = session.history.rev;
    let mut st = RevisionsUi::default();
    let mut marks = false;
    let mut out = RevisionsOut::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = revisions_pane(&mut session, &mut st, "tester", &mut marks, ui);
    })
    .drop_without_applying_deltas();
    assert!(out.notice.is_none() && out.jump.is_none() && !out.overview);
    assert_eq!(st.name, revision::next_name(&session.prj));
    assert_eq!(session.history.rev, rev);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// The demo, and the demo as an old file has it, with the page ids 0.
fn projects() -> [Project; 2] {
    let mut old = openecraft_core::sample::demo_project();
    old.pages.iter_mut().for_each(|pg| pg.id = 0);
    [openecraft_core::sample::demo_project(), old]
}

/// Makes `name` the approver, as a finished edit.
fn approver(session: &mut Session, name: &str) {
    open_workflow(session, revision::Workflow { approvers: vec![name.into()], ..Default::default() });
    session.commit(true);
}

/// Runs `step`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, st: &mut RevisionsUi, user: &str, step: Step) -> Option<Result<String, String>> {
    let before = project(session);
    let rev = session.history.rev;
    let notice = revisions_step(session, st, user, step);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    notice
}

#[test]
fn a_revision_without_workflow_is_released_in_one_step() {
    for prj in projects() {
        let mut session = Session::new(prj, None);
        let mut st = RevisionsUi { name: "Z".into(), date: "2026-01-02".into(), author: "me".into(), description: "first".into(), lock: true, ..Default::default() };
        let notice = one_step(&mut session, &mut st, "tester", Step::Create);
        assert_eq!(notice, Some(Ok(tr_fmt!("Revision {} created", "Z"))));
        let r = session.prj.revisions.last().unwrap();
        assert_eq!((r.name.as_str(), r.state), ("Z", revision::State::Released));
        assert_eq!(session.prj.info.revision, "Z");
        assert!(!r.project.is_default());
        assert!(session.prj.pages.iter().all(|p| p.locked));
        assert!(st.name.is_empty() && st.description.is_empty());
    }
}

#[test]
fn the_approval_workflow_takes_one_step_per_action() {
    for prj in projects() {
        let mut session = Session::new(prj, None);
        let mut st = RevisionsUi { name: "Z".into(), ..Default::default() };
        let (start, rev) = (project(&session), session.history.rev);
        // Typing the approver is an open edit; the button commits it as a step of its own first.
        for typed in ["A", "An", "Ann"] {
            open_workflow(&mut session, revision::Workflow { approvers: vec![typed.into()], ..Default::default() });
        }
        assert_eq!(revisions_step(&mut session, &mut st, "Ann", Step::Create), Some(Ok(tr_fmt!("Draft of revision {} created", "Z"))));
        assert_eq!(session.history.rev, rev + 2);
        session.undo();
        assert!(revision::open_revision(&session.prj).is_none());
        assert_eq!(session.prj.workflow.approvers, ["Ann"]);
        session.undo();
        assert_eq!(project(&session), start);
        session.redo();
        session.redo();
        let i = revision::open_revision(&session.prj).unwrap();
        assert_eq!(revision::status(&session.prj, i), Status::Draft);
        one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Submit)).unwrap().unwrap();
        assert_eq!(revision::status(&session.prj, i), Status::InReview);
        one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Withdraw)).unwrap().unwrap();
        assert_eq!(revision::status(&session.prj, i), Status::Draft);
        one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Submit)).unwrap().unwrap();
        st.note = " fine ".into();
        let notice = one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Decide(true)));
        assert_eq!(notice, Some(Ok(tr_fmt!("Revision {} approved by {}", "Z", "Ann"))));
        assert_eq!(revision::decisions(&session.prj, i)[0].note, "fine");
        assert_eq!(revision::status(&session.prj, i), Status::Approved);
        st.lock = true;
        one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Release)).unwrap().unwrap();
        assert_eq!(revision::status(&session.prj, i), Status::Released);
        assert!(session.prj.pages.iter().all(|p| p.locked));
    }
}

#[test]
fn a_refused_step_changes_nothing() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = RevisionsUi { name: "Z".into(), ..Default::default() };
    approver(&mut session, "Ann");
    revisions_step(&mut session, &mut st, "Ann", Step::Create);
    let i = revision::open_revision(&session.prj).unwrap();
    revisions_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Submit));
    let (before, rev) = (project(&session), session.history.rev);
    st.note = "later".into();
    let notice = revisions_step(&mut session, &mut st, "Bob", Step::Revision(i, Action::Decide(true)));
    assert_eq!(notice, Some(Err(tr_fmt!("{} is not an approver of this project", "Bob"))));
    assert_eq!(st.note, "later", "the note stays for another try");
    assert!(matches!(revisions_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Release)), Some(Err(_))));
    assert_eq!((project(&session), session.history.rev), (before, rev));
    // Discarding the draft is one step that removes it.
    one_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Discard)).unwrap().unwrap();
    assert!(session.prj.revisions.get(i).is_none());
}

#[test]
fn locking_pages_is_one_step() {
    let mut repeated = false;
    for prj in projects() {
        let mut session = Session::new(prj, None);
        let ids: std::collections::BTreeSet<u64> = session.prj.pages.iter().map(|p| p.id).collect();
        repeated |= ids.len() < session.prj.pages.len();
        let mut st = RevisionsUi::default();
        assert!(session.prj.pages.len() > 1 && session.prj.pages.iter().all(|p| !p.locked));
        one_step(&mut session, &mut st, "tester", Step::LockPage(1, true));
        assert!(session.prj.pages[1].locked && !session.prj.pages[0].locked);
        one_step(&mut session, &mut st, "tester", Step::LockAll(true));
        assert!(session.prj.pages.iter().all(|p| p.locked));
        one_step(&mut session, &mut st, "tester", Step::LockAll(false));
        assert!(session.prj.pages.iter().all(|p| !p.locked));
        // Nothing to change: no step.
        let rev = session.history.rev;
        revisions_step(&mut session, &mut st, "tester", Step::LockAll(false));
        assert_eq!(session.history.rev, rev);
    }
    assert!(repeated, "the old file keeps its repeated page ids");
}

#[test]
fn a_decision_after_an_open_edit_is_recorded() {
    use openecraft_core::engine::{Op, PropRef, TypedOp, Value};
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = RevisionsUi { name: "Z".into(), ..Default::default() };
    approver(&mut session, "Ann");
    revisions_step(&mut session, &mut st, "Ann", Step::Create);
    let i = revision::open_revision(&session.prj).unwrap();
    revisions_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Submit));
    // An edit still open that names a new device: the commit before the decision gives it an id.
    let id = session.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|x| !x.tag.is_empty()).unwrap().id;
    let op = TypedOp::set(&session.prj, id, PropRef::SymbolTag, Value::Text("-QNEW99".into())).unwrap();
    session.apply_ops(vec![Op::Typed(op)]).unwrap();
    st.note = "fine".into();
    let notice = revisions_step(&mut session, &mut st, "Ann", Step::Revision(i, Action::Decide(true)));
    assert_eq!(notice, Some(Ok(tr_fmt!("Revision {} approved by {}", "Z", "Ann"))));
    assert_eq!(revision::decisions(&session.prj, i)[0].note, "fine");
    assert!(st.note.is_empty());
    // The decision is a step of its own after the edit.
    session.undo();
    assert!(revision::decisions(&session.prj, i).is_empty());
    assert!(session.prj.all_tags().iter().any(|t| t == "-QNEW99"));
}

#[test]
fn the_style_and_the_revision_the_changes_are_marked_since_are_chosen_in_one_step_each() {
    let mut prj = openecraft_core::sample::demo_project();
    revision::create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    revision::create(&mut prj, "B", "2026-12-19", "ann", "second", false);
    let was = prj.clone();
    prj.revision_marking.styles.push(openecraft_core::model::revision_style::RevisionStyle { name: "Red".into(), ..Default::default() });
    prj.sync_library_ids(&was);
    let mut session = Session::new(prj, None);
    let mut st = RevisionsUi::default();
    assert_eq!(one_step(&mut session, &mut st, "tester", Step::Style("Red".into())), None);
    assert_eq!(session.prj.revision_style().name, "Red");
    assert_eq!(one_step(&mut session, &mut st, "tester", Step::Since("A".into())), None);
    assert_eq!(revision::marked_index(&session.prj), Some(0));
    assert_eq!(one_step(&mut session, &mut st, "tester", Step::Style(String::new())), None);
    assert_eq!(session.prj.revision_style().name, "");
}

#[test]
fn the_numbering_scheme_is_chosen_in_one_step_and_a_typed_index_off_its_sequence_is_warned_about_once() {
    use openecraft_core::model::revision_index::{Element, IndexScheme};
    let mut prj = openecraft_core::sample::demo_project();
    let was = prj.clone();
    prj.revision_marking.index_schemes.push(IndexScheme { name: "AKS".into(), elements: vec![Element::Counter { characters: "AKS".into(), width: 0, filler: String::new() }], ..Default::default() });
    prj.sync_library_ids(&was);
    revision::create(&mut prj, "A", "2026-12-20", "ann", "", false);
    let mut session = Session::new(prj, None);
    let mut st = RevisionsUi { name: "typed".into(), ..Default::default() };
    assert_eq!(one_step(&mut session, &mut st, "tester", Step::IndexScheme("AKS".into())), None);
    assert_eq!(session.prj.revision_index_scheme().unwrap().name, "AKS");
    assert!(st.name.is_empty(), "the form takes the index the scheme suggests");
    assert_eq!(revision::next_name(&session.prj), "K");
    // S instead of K: warned the first time, created the second.
    st.name = "S".into();
    assert!(!confirm_index(&session.prj, &mut st));
    assert_eq!(st.warned, "S");
    assert!(confirm_index(&session.prj, &mut st));
    st.name = "K".into();
    assert!(confirm_index(&session.prj, &mut st), "the suggestion needs no warning");
    assert_eq!(one_step(&mut session, &mut st, "tester", Step::IndexScheme(String::new())), None);
    assert!(session.prj.revision_index_scheme().is_none());
    st.name = "S".into();
    assert!(confirm_index(&session.prj, &mut st), "no warning without a scheme");
}

/// #1362: a released revision is corrected and deleted in the pane, each as one undo step.
#[test]
fn a_released_revision_is_edited_and_deleted_in_one_step_each() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = RevisionsUi::default();
    for name in ["A", "B"] {
        st.name = name.into();
        one_step(&mut session, &mut st, "tester", Step::Create);
    }
    let edit = RevisionEdit { index: 1, date: "2026-12-21".into(), author: "Ann".into(), description: "Corrected".into() };
    st.editing = Some(edit.clone());
    let notice = one_step(&mut session, &mut st, "tester", Step::Edit(edit));
    assert_eq!(notice, Some(Ok(tr_fmt!("Revision {} changed", "B"))));
    assert!(st.editing.is_none());
    let b = &session.prj.revisions[1];
    assert_eq!((b.date.as_str(), b.author.as_str(), b.description.as_str()), ("2026-12-21", "Ann", "Corrected"));
    st.deleting = Some(1);
    let notice = one_step(&mut session, &mut st, "tester", Step::Delete(1));
    assert_eq!(notice, Some(Ok(tr_fmt!("Revision {} deleted", "B"))));
    assert_eq!(session.prj.revisions.len(), 1);
    assert_eq!(session.prj.info.revision, "A");
    assert!(st.deleting.is_none());
}

/// #1362: the look of the revision markers is one undo step once the gesture ends.
#[test]
fn the_marker_look_is_one_undo_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let before = project(&session);
    open_marker_look(&mut session, MarkerLook { size: 5.0, ..MarkerLook::default() });
    open_marker_look(&mut session, MarkerLook { size: 6.0, color: Some([0, 0, 255]), ..MarkerLook::default() });
    session.commit(true);
    assert_eq!(session.prj.revision_marking.marker, MarkerLook { size: 6.0, color: Some([0, 0, 255]), ..MarkerLook::default() });
    session.undo();
    assert_eq!(project(&session), before);
}
