use super::*;
use crate::engine::{Engine, Origin, Value};
use crate::history::History;
use crate::model::{Page, PageKind};

const A: ClientId = ClientId(1);
const B: ClientId = ClientId(2);

/// A project of two pages, ids 1 and 2.
fn project() -> Project {
    let mut p = Project { next_id: 3, ..Project::default() };
    p.pages = vec![Page::new(1, "1", "", PageKind::Schematic), Page::new(2, "2", "", PageKind::Schematic)];
    p
}

/// A step of `client` that names page `page` `name`.
fn rename(e: &Engine, client: ClientId, page: u64, name: &str) -> Txn {
    let op = TypedOp::set(e.project(), page, PropRef::PageName, Value::Text(name.into())).expect("page");
    Txn::new(client, Origin::Editor, "rename", 0, vec![Op::Typed(op)])
}

fn name(e: &Engine, page: u64) -> &str {
    &e.project().pages.iter().find(|p| p.id == page).expect("page").name
}

#[test]
fn an_own_step_is_undone() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 2, "B")).unwrap();
    assert!(e.undo_conflicts(A).is_empty());
    assert!(e.undo(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("1", "B"));
}

#[test]
fn undo_after_another_client_changed_the_property_is_refused_with_a_notice() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    let conflicts = e.undo_conflicts(A);
    assert_eq!(conflicts, vec![Conflict { target: Target::Object(1), prop: Some(PropRef::PageName), by: B, who: None }]);
    let before = e.project().clone();
    assert!(e.undo(A, 0).is_err());
    assert_eq!(*e.project(), before);
    assert_eq!(e.undo_steps(A), 1);
    let notice = notice(&conflicts, e.project());
    assert!(notice.contains("Not undone") && notice.contains("#1 PageName") && notice.contains('2'), "{notice}");
}

#[test]
fn a_change_of_the_same_value_by_another_client_still_refuses_the_undo() {
    // The values alone (the `Stale` check) cannot see it: B wrote what A wrote.
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    let mut t = rename(&e, B, 1, "B");
    e.apply(t.clone()).unwrap();
    t = rename(&e, B, 1, "A");
    e.apply(t).unwrap();
    assert!(e.undo(A, 0).is_err());
}

#[test]
fn undo_after_another_client_changed_another_object_succeeds() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 2, "B")).unwrap();
    e.apply(rename(&e, B, 2, "C")).unwrap();
    assert!(e.undo(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("1", "C"));
}

#[test]
fn undo_is_allowed_again_once_the_other_client_undid_its_change() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    assert!(e.undo(A, 0).is_err());
    e.undo(B, 0).unwrap();
    assert!(e.undo(A, 0).unwrap().is_some());
    assert_eq!(name(&e, 1), "1");
}

#[test]
fn a_change_of_another_client_under_an_own_later_step_still_refuses_the_older_one() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A1")).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    e.apply(rename(&e, A, 1, "A2")).unwrap();
    // The newer step of A is undone; it brings back B's name, which A's older step would overwrite.
    assert!(e.undo(A, 0).unwrap().is_some());
    assert_eq!(name(&e, 1), "B");
    assert_eq!(e.undo_conflicts(A).len(), 1);
}

#[test]
fn a_whole_object_write_meets_every_property_of_it() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    let page = e.project().pages[0].clone();
    let at = crate::engine::find(e.project(), 1).unwrap().0;
    let gone = Txn::new(B, Origin::Editor, "delete", 0, vec![Op::Typed(TypedOp::Delete { at, object: crate::engine::Object::Page(Box::new(page)) })]);
    e.apply(gone).unwrap();
    assert_eq!(e.undo_conflicts(A), vec![Conflict { target: Target::Object(1), prop: Some(PropRef::PageName), by: B, who: None }]);
}

#[test]
fn a_solo_session_undoes_and_redoes_as_before() {
    let mut e = Engine::new(project());
    for n in ["a", "b", "c"] {
        e.apply(rename(&e, A, 1, n)).unwrap();
    }
    e.undo(A, 0).unwrap();
    e.undo(A, 0).unwrap();
    e.redo(A, 0).unwrap();
    assert_eq!(name(&e, 1), "b");
    assert!(e.undo_conflicts(A).is_empty());
    e.undo(A, 0).unwrap();
    e.undo(A, 0).unwrap();
    assert_eq!(name(&e, 1), "1");
}

#[test]
fn the_history_of_a_solo_session_never_refuses_an_undo() {
    let mut prj = project();
    let mut h = History::new(&prj);
    for n in ["a", "b"] {
        let op = TypedOp::set(&prj, 1, PropRef::PageName, Value::Text(n.into())).unwrap();
        op.apply(&mut prj).unwrap();
        assert!(h.track_ops(&prj, vec![Op::Typed(op)], "rename"));
    }
    assert_eq!(h.undo(&mut prj), None);
    assert_eq!(h.undo(&mut prj), None);
    assert_eq!(prj.pages[0].name, "1");
}

#[test]
fn a_rebase_or_replace_forgets_the_writers() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    e.rebase(A, Origin::Editor, 0, Clone::clone);
    assert!(e.undo_conflicts(A).is_empty());
}

#[test]
fn a_rebase_keeps_the_steps_of_its_client_below_later_writes_of_another() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.rebase(A, Origin::Editor, 0, Clone::clone);
    // The first write after the rebase is another client's.
    e.apply(rename(&e, B, 1, "B")).unwrap();
    assert_eq!(e.undo_conflicts(A).len(), 1);
}

#[test]
fn the_writes_of_one_client_alone_are_not_kept() {
    let e = Engine::new(project());
    let (a, b) = (rename(&e, A, 1, "A"), rename(&e, B, 1, "B"));
    let mut w = Writers::default();
    for _ in 0..3 {
        w.record(&a);
    }
    assert!(w.by.is_empty());
    w.record(&b);
    assert_eq!(w.conflicts(&a).len(), 1, "a write not noted lies under the other's");
    assert!(w.conflicts(&b).is_empty());
    w.record(&a);
    assert_eq!(w.conflicts(&b).len(), 1);
    w.take_back(&a);
    w.take_back(&b);
    assert!(w.by.is_empty() && w.conflicts(&a).is_empty());
}

#[test]
fn writes_of_device_ops_name_tags_and_ids() {
    let op = Op::Typed(TypedOp::RenameDevice { id: 7, before: "-K1".into(), after: "-K2".into() });
    let targets: Vec<Target> = writes(&op).into_iter().map(|w| w.target).collect();
    assert_eq!(targets, vec![Target::DeviceId(7), Target::Device("-K1".into()), Target::Device("-K2".into())]);
    assert!(writes(&Op::ReplaceProject).is_empty());
}

/// A step of `client` that names page 1 `a` and page 2 `b`.
fn rename_both(e: &Engine, client: ClientId, a: &str, b: &str) -> Txn {
    let mut t = rename(e, client, 1, a);
    t.ops.extend(rename(e, client, 2, b).ops);
    t
}

#[test]
fn redo_after_another_client_changed_the_property_since_the_undo_is_refused_with_a_notice() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.undo(A, 0).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    let conflicts = e.redo_conflicts(A);
    assert_eq!(conflicts, vec![Conflict { target: Target::Object(1), prop: Some(PropRef::PageName), by: B, who: None }]);
    let before = e.project().clone();
    assert!(e.redo(A, 0).is_err());
    assert_eq!(*e.project(), before);
    assert_eq!(e.redo_steps(A), 1);
    let notice = redo_notice(&conflicts, e.project());
    assert!(notice.contains("Not redone") && notice.contains("#1 PageName"), "{notice}");
    // Once B takes its change back, the redo goes through.
    e.undo(B, 0).unwrap();
    assert!(e.redo(A, 0).unwrap().is_some());
    assert_eq!(name(&e, 1), "A");
}

#[test]
fn redo_after_another_client_changed_another_object_or_before_the_undo_succeeds() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 2, "B")).unwrap();
    e.undo(A, 0).unwrap();
    e.apply(rename(&e, B, 2, "C")).unwrap();
    assert!(e.redo_conflicts(A).is_empty());
    assert!(e.redo(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("A", "C"));
}

#[test]
fn a_redo_step_kept_by_a_rebase_is_refused_over_later_writes_of_another() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 2, "B")).unwrap();
    e.undo(A, 0).unwrap();
    e.rebase(A, Origin::Editor, 0, Clone::clone);
    assert_eq!(e.redo_steps(A), 1);
    e.apply(rename(&e, B, 1, "C")).unwrap();
    assert_eq!(e.redo_conflicts(A).len(), 1);
}

#[test]
fn undo_the_rest_takes_back_what_the_others_left_and_redo_does_it_again() {
    let mut e = Engine::new(project());
    e.apply(rename_both(&e, A, "A1", "A2")).unwrap();
    e.apply(rename(&e, B, 2, "B")).unwrap();
    assert!(e.undo(A, 0).is_err());
    assert!(e.undo_rest(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("1", "B"));
    assert_eq!((e.undo_steps(A), e.redo_steps(A)), (0, 1));
    assert!(e.redo(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("A1", "B"));
}

#[test]
fn undo_the_rest_is_refused_when_the_others_changed_all_of_the_step() {
    let mut e = Engine::new(project());
    e.apply(rename(&e, A, 1, "A")).unwrap();
    e.apply(rename(&e, B, 1, "B")).unwrap();
    let before = e.project().clone();
    assert!(e.undo_rest(A, 0).is_err());
    assert_eq!(*e.project(), before);
    assert_eq!(e.undo_steps(A), 1);
}

#[test]
fn undo_the_rest_of_an_unchanged_step_is_an_undo() {
    let mut e = Engine::new(project());
    e.apply(rename_both(&e, A, "A1", "A2")).unwrap();
    assert!(e.undo_rest(A, 0).unwrap().is_some());
    assert_eq!((name(&e, 1), name(&e, 2)), ("1", "2"));
    e.redo(A, 0).unwrap();
    assert_eq!((name(&e, 1), name(&e, 2)), ("A1", "A2"));
}

#[test]
fn the_history_of_a_solo_session_never_refuses_a_redo() {
    let mut prj = project();
    let mut h = History::new(&prj);
    let op = TypedOp::set(&prj, 1, PropRef::PageName, Value::Text("a".into())).unwrap();
    op.apply(&mut prj).unwrap();
    assert!(h.track_ops(&prj, vec![Op::Typed(op)], "rename"));
    assert_eq!(h.undo(&mut prj), None);
    assert_eq!(h.redo(&mut prj), None);
    assert_eq!(prj.pages[0].name, "a");
    assert_eq!(h.undo_rest(&mut prj), None);
    assert_eq!(prj.pages[0].name, "1");
}
