use super::*;
use crate::engine::object::{Object, Place, PropRef, Value, PROJECT};
use crate::engine::{diff, ClientId, FieldValue, Origin, Txn};
use crate::geom::P;
use crate::model::{Page, SymbolInst, TextItem};

const PAGE: u64 = 100;

fn line(seq: u64, ops: Vec<TypedOp>) -> Line {
    let txn = Txn::new(ClientId(1), Origin::Editor, "test", 0, ops.into_iter().map(Op::Typed).collect());
    Line::at(seq, 1, "a1b2", &txn, 0)
}

fn symbol(id: u64, x: f32) -> SymbolInst {
    SymbolInst { id, pos: P { x, y: 0.0 }, ..Default::default() }
}

fn text(id: u64, text: &str, size: f32) -> TextItem {
    TextItem { id, text: text.into(), size, ..Default::default() }
}

fn project() -> Project {
    let mut page = Page::default();
    page.id = PAGE;
    page.symbols = vec![symbol(11, 10.0), symbol(12, 20.0), symbol(13, 30.0)];
    page.texts = vec![text(17, "Pump", 3.5)];
    Project { pages: vec![page], ..Default::default() }
}

/// Replays `lines` over `p` and gives the report.
fn replay_all(p: &mut Project, lines: &[Line]) -> Report {
    let mut report = Report::default();
    lines.iter().for_each(|l| replay(p, l, &mut report));
    report
}

/// The line of the ops that make `after` of `before` (as the engine records an edit).
fn line_between(seq: u64, before: &Project, after: &Project) -> Line {
    line(seq, diff(before, after))
}

#[test]
fn a_line_replayed_twice_gives_the_same_project() {
    let before = project();
    let mut after = before.clone();
    after.pages[0].symbols[1].pos = P { x: 25.0, y: 5.0 };
    after.pages[0].texts[0].text = "Pump 2".into();
    let line = line_between(1, &before, &after);
    let mut p = before.clone();
    let first = replay_all(&mut p, std::slice::from_ref(&line));
    assert_eq!(p, after);
    assert_eq!((first.applied, first.already, first.conflicts.len()), (2, 0, 0));
    let again = replay_all(&mut p, &[line]);
    assert_eq!(p, after, "the second replay changes nothing");
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 2, 0));
    assert!(!again.changed());
}

#[test]
fn a_create_delete_and_reorder_replayed_twice_give_the_same_project() {
    let before = project();
    let created = TypedOp::Create { at: Place { parent: PAGE, index: 3 }, object: Object::Symbol(Box::new(symbol(14, 40.0))) };
    let deleted = TypedOp::Delete { at: Place { parent: PAGE, index: 0 }, object: Object::Symbol(Box::new(symbol(11, 10.0))) };
    // After the delete: 12, 13, 14; 14 to the front.
    let reordered = TypedOp::Reorder { object: 14, parent: PAGE, from: 2, to: 0 };
    let lines = [line(1, vec![created]), line(2, vec![deleted]), line(3, vec![reordered])];
    let mut p = before.clone();
    let first = replay_all(&mut p, &lines);
    let ids: Vec<u64> = p.pages[0].symbols.iter().map(|s| s.id).collect();
    assert_eq!(ids, [14, 12, 13]);
    assert_eq!(first.applied, 3);
    let once = p.clone();
    let again = replay_all(&mut p, &lines);
    assert_eq!(p, once);
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 3, 0));
}

#[test]
fn a_page_created_with_its_objects_is_applied_once() {
    let before = Project::default();
    let mut after = before.clone();
    after.pages.push(project().pages.remove(0));
    let line = line_between(1, &before, &after);
    let mut p = before;
    replay_all(&mut p, std::slice::from_ref(&line));
    replay_all(&mut p, &[line]);
    assert_eq!(p, after);
}

#[test]
fn a_property_changed_by_both_is_a_conflict_and_keeps_the_project_value() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].symbols[0].pos = P { x: 11.0, y: 0.0 };
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    // Another program moved the same symbol elsewhere.
    p.pages[0].symbols[0].pos = P { x: 50.0, y: 0.0 };
    let theirs = p.clone();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(p, theirs, "the files' value stays");
    assert_eq!(report.conflicts.len(), 1);
    let conflict = &report.conflicts[0];
    assert_eq!((conflict.seq, conflict.target.as_str(), conflict.property.as_str()), (1, "11", "SymbolPos"));
    // The user takes the line's value.
    conflict.ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].symbols[0].pos, P { x: 11.0, y: 0.0 });
}

#[test]
fn different_properties_of_an_object_are_merged() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].texts[0].text = "Pump 2".into();
    let line = line_between(1, &before, &ours);
    assert!(matches!(&line.ops[..], [LineOp::Typed(TypedOp::Update { .. })]), "{:?}", line.ops);
    let mut p = before.clone();
    p.pages[0].texts[0].size = 5.0;
    let report = replay_all(&mut p, std::slice::from_ref(&line));
    assert_eq!((report.merged, report.conflicts.len()), (1, 0), "{:?}", report.conflicts);
    assert_eq!(p.pages[0].texts[0], text(17, "Pump 2", 5.0));
    // Replayed again: applied already.
    let again = replay_all(&mut p, &[line]);
    assert_eq!((again.already, again.merged), (1, 0));
}

#[test]
fn the_same_property_of_an_object_is_a_conflict_with_the_line_value_to_take() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].texts[0].text = "Pump 2".into();
    ours.pages[0].texts[0].size = 4.0;
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    p.pages[0].texts[0].text = "Valve".into();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(p.pages[0].texts[0], text(17, "Valve", 3.5), "nothing of a conflicting op is put");
    assert_eq!(report.conflicts[0].property, "/text/text", "the kind of the object, then the property");
    report.conflicts[0].ours.as_ref().unwrap().apply(&mut p).unwrap();
    assert_eq!(p.pages[0].texts[0], text(17, "Pump 2", 4.0));
}

#[test]
fn an_object_another_program_deleted_is_a_conflict_without_an_op() {
    let before = project();
    let mut ours = before.clone();
    ours.pages[0].symbols[2].pos = P { x: 31.0, y: 0.0 };
    let line = line_between(1, &before, &ours);
    let mut p = before.clone();
    p.pages[0].symbols.pop();
    let report = replay_all(&mut p, &[line]);
    assert_eq!(report.conflicts.len(), 1);
    assert!(report.conflicts[0].ours.is_none());
}

#[test]
fn a_setting_is_merged_by_its_properties() {
    let mut before = project();
    before.pages[0].name = "1".into();
    let rename = TypedOp::SetProp { object: PAGE, page: PROJECT, prop: PropRef::PageName, before: Value::Text("1".into()), after: Value::Text("2".into()) };
    let colors = TypedOp::set_field(FieldValue::wire_colors(false), FieldValue::wire_colors(true));
    let mut p = before.clone();
    let report = replay_all(&mut p, &[line(1, vec![rename, colors])]);
    assert_eq!((report.applied, p.pages[0].name.as_str(), p.wire_colors), (2, "2", true));
}

#[test]
fn whole_fields_without_values_are_counted_lost() {
    let mut l = line(1, Vec::new());
    l.ops = vec![LineOp::Fields(vec!["pages".into()]), LineOp::ReplaceProject];
    let mut p = project();
    let report = replay_all(&mut p, &[l]);
    assert_eq!((report.lost, report.applied), (1, 0));
    assert_eq!(p, project());
}

#[test]
fn merge_takes_the_change_of_each_side() {
    let base = text(7, "a", 1.0);
    assert_eq!(merge(&base, &text(7, "b", 1.0), &text(7, "a", 2.0)), Ok(text(7, "b", 2.0)));
    assert_eq!(merge(&base, &text(7, "b", 1.0), &text(7, "b", 2.0)), Ok(text(7, "b", 2.0)), "the same change on both sides");
    let Err((paths, ours)) = merge(&base, &text(7, "b", 1.0), &text(7, "c", 2.0)) else { panic!("a conflict") };
    assert_eq!(paths, ["/text"]);
    assert_eq!(ours, Some(text(7, "b", 2.0)));
}

#[test]
fn a_counter_is_raised_once_and_never_taken_back() {
    let allocate = |before, after| TypedOp::Allocate { group: "device".into(), scope: "K".into(), value: "-K3".into(), before, after };
    let counter = |p: &Project| p.numbering.counter("device", "K");
    let mut p = project();
    p.numbering.set_counter("device", "K", Some(2));
    let first = replay_all(&mut p, &[line(1, vec![allocate(Some(2), Some(3))])]);
    assert_eq!((counter(&p), first.applied), (Some(3), 1));
    let again = replay_all(&mut p, &[line(1, vec![allocate(Some(2), Some(3))])]);
    assert_eq!((counter(&p), again.already), (Some(3), 1), "replayed twice: raised once");
    // The files gave further numbers meanwhile: the counter stays where they left it.
    p.numbering.set_counter("device", "K", Some(5));
    let past = replay_all(&mut p, &[line(2, vec![allocate(Some(3), Some(4))])]);
    assert_eq!((counter(&p), past.already, past.conflicts.len()), (Some(5), 1, 0));
    // Behind the line's value: raised to it, from where the files have it.
    p.numbering.set_counter("device", "K", Some(1));
    let behind = replay_all(&mut p, &[line(3, vec![allocate(Some(3), Some(4))])]);
    assert_eq!((counter(&p), behind.merged), (Some(4), 1));
}

/// A line of version 2 names devices by id: the replay names them by the tags the project has
/// for them, after the ops before them; an id the project lacks is a conflict (roadmap 2.2b PR 5).
#[test]
fn devices_named_by_id_are_replayed_by_their_tags() {
    let mut p = project();
    p.names.insert("-K1".into(), 77);
    p.names.insert("-K2".into(), 78);
    p.pages[0].symbols[0].set_tag("-K1");
    let row = crate::model::DeviceData { description: "Pump".into(), ..Default::default() };
    let text = line(1, vec![
        TypedOp::Device { tag: "-K1".into(), id: None, before: None, after: Some(Box::new(row.clone())) },
        TypedOp::SetProp { object: 11, page: PAGE, prop: PropRef::SymbolTag, before: Value::Text("-K1".into()), after: Value::Text("-K2".into()) },
        TypedOp::Device { tag: "-K9".into(), id: None, before: None, after: Some(Box::new(row.clone())) },
    ])
    .to_json();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["v"] = 2.into();
    v["ops"][0]["typed"]["device"]["tag"] = 77.into();
    v["ops"][1]["typed"]["set_prop"]["after"]["text"] = 78.into();
    v["ops"][2]["typed"]["device"]["tag"] = 99.into();
    let read: Line = serde_json::from_value(v).unwrap();
    let report = replay_all(&mut p, std::slice::from_ref(&read));
    assert_eq!(p.devices.get("-K1"), Some(&row));
    assert_eq!(p.pages[0].symbols[0].tag, "-K2");
    assert_eq!((report.applied, report.conflicts.len()), (2, 1));
    assert_eq!((report.conflicts[0].target.as_str(), report.conflicts[0].property.as_str()), ("device:?99", "id"));
    assert!(p.devices.get("?99").is_none() && p.devices.len() == 1, "no row under an id the project lacks");
    let again = replay_all(&mut p, &[read]);
    assert_eq!((again.applied, again.already), (0, 2), "replayed twice, the same project");
}

/// A project with the device -K1 (id 77) and its row.
fn with_device() -> Project {
    let mut p = project();
    p.names.insert("-K1".into(), 77);
    p.devices.insert("-K1".into(), crate::model::DeviceData { description: "Pump".into(), ..Default::default() });
    p.adopt_device_id("-K1");
    p
}

/// A line of version 1 names the device row by its tag only: it replays as before the id form.
#[test]
fn a_device_row_of_a_line_of_version_1_is_replayed_by_its_tag() {
    let mut p = with_device();
    let v1 = r#"{"v":1,"seq":1,"client":"1","session":"a1b2","time":"2026-12-03T14:05:09.120Z","front_end":"editor","command":"test","ops":[{"typed":{"device":{"tag":"-K1","before":{"description":"Pump"},"after":{"description":"Fan"}}}}]}"#;
    let read: Line = serde_json::from_str(v1).unwrap();
    assert!(matches!(&read.ops[0], LineOp::Typed(TypedOp::Device { id: None, .. })));
    let report = replay_all(&mut p, std::slice::from_ref(&read));
    assert_eq!((report.applied, report.conflicts.len()), (1, 0));
    assert_eq!(p.devices.get("-K1").unwrap().description, "Fan");
}

/// A line of version 2 carries the id of the device of a row op: a device renamed between the
/// write and the replay is still the one changed, deleted or given back by an undo, and a second
/// replay finds all done (roadmap 2.2b PR 5).
#[test]
fn a_device_row_of_version_2_follows_its_id_to_a_renamed_device() {
    let base = with_device();
    let mut changed = base.clone();
    changed.devices.get_mut("-K1").unwrap().description = "Fan".into();
    let edit = line_between(1, &base, &changed);
    assert!(edit.to_json().contains(r#""tag":"-K1","id":77"#), "{}", edit.to_json());
    let mut gone = changed.clone();
    gone.devices.remove("-K1");
    gone.names.remove("-K1");
    let delete = line_between(2, &changed, &gone);
    let undo = line(3, delete.ops.iter().rev().map(|op| match op {
        LineOp::Typed(op) => op.inverse(),
        _ => unreachable!(),
    }).collect());
    let read = |l: &Line| serde_json::from_str::<Line>(&l.to_json()).unwrap();
    let (edit, delete, undo) = (read(&edit), read(&delete), read(&undo));

    let mut p = base.clone();
    TypedOp::RenameDevice { id: 77, before: "-K1".into(), after: "-K2".into() }.apply(&mut p).unwrap();
    let report = replay_all(&mut p, std::slice::from_ref(&edit));
    assert_eq!((report.applied, report.conflicts.len()), (1, 0), "{:?}", report.conflicts);
    assert_eq!((p.devices.get("-K2").unwrap().description.as_str(), p.devices.get("-K1")), ("Fan", None));
    assert_eq!(replay_all(&mut p, std::slice::from_ref(&edit)).already, 1, "replayed twice, the same project");

    let report = replay_all(&mut p, std::slice::from_ref(&delete));
    assert_eq!((report.applied, report.conflicts.len()), (2, 0), "{:?}", report.conflicts);
    assert!(p.devices.get("-K2").is_none() && p.names.get("-K2").is_none());
    let again = replay_all(&mut p, std::slice::from_ref(&delete));
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 2, 0), "{:?}", again.conflicts);

    // The undo gives the device back under the tag of the line: its id is free again.
    let report = replay_all(&mut p, std::slice::from_ref(&undo));
    assert_eq!((report.applied, report.conflicts.len()), (2, 0), "{:?}", report.conflicts);
    assert_eq!((p.names.get("-K1"), p.devices.get("-K1").map(|d| d.description.as_str())), (Some(&77), Some("Fan")));
}

/// A row op of version 2 whose device is gone while another device holds its tag is a conflict,
/// not a change of that other device.
#[test]
fn a_device_row_of_version_2_never_changes_another_device_of_its_tag() {
    let base = with_device();
    let mut changed = base.clone();
    changed.devices.get_mut("-K1").unwrap().description = "Fan".into();
    let edit = line_between(1, &base, &changed);
    let mut p = base.clone();
    p.names.insert("-K1".into(), 88);
    p.adopt_device_id("-K1");
    let report = replay_all(&mut p, &[edit]);
    assert_eq!((report.applied, report.conflicts.len()), (0, 1));
    assert_eq!(p.devices.get("-K1").unwrap().description, "Pump");
}

/// A row created in a step carries the id the step binds to its tag: the create line replayed again
/// after the device was renamed finds it done, rather than creating a second row under the old tag.
#[test]
fn a_created_device_row_replayed_after_a_rename_is_not_created_again() {
    let base = project();
    let create = line_between(1, &base, &with_device());
    assert!(create.to_json().contains(r#""tag":"-K1","id":77"#), "{}", create.to_json());
    let create: Line = serde_json::from_str(&create.to_json()).unwrap();
    let mut p = base.clone();
    let report = replay_all(&mut p, std::slice::from_ref(&create));
    assert_eq!((report.applied, report.conflicts.len()), (2, 0), "{:?}", report.conflicts);
    TypedOp::RenameDevice { id: 77, before: "-K1".into(), after: "-K2".into() }.apply(&mut p).unwrap();
    let again = replay_all(&mut p, std::slice::from_ref(&create));
    assert_eq!((again.applied, again.already, again.conflicts.len()), (0, 2, 0), "{:?}", again.conflicts);
    assert!(p.devices.get("-K1").is_none() && p.names.get("-K1").is_none());
    assert_eq!(p.devices.get("-K2").map(|d| d.description.as_str()), Some("Pump"));
}

/// Only the tag of a symbol may name a device by id: an id read for the text of another property
/// is a conflict, never a text with the mark of an id in the project.
#[test]
fn an_id_in_the_text_of_another_property_is_a_conflict() {
    let mut p = project();
    p.names.insert("-K1".into(), 77);
    let text = line(1, vec![TypedOp::SetProp { object: 11, page: PAGE, prop: PropRef::SymbolLabel, before: Value::Text(String::new()), after: Value::Text("-K1".into()) }]).to_json();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["v"] = 2.into();
    v["ops"][0]["typed"]["set_prop"]["after"]["text"] = 77.into();
    let read: Line = serde_json::from_value(v).unwrap();
    let report = replay_all(&mut p, &[read]);
    assert_eq!((report.applied, report.conflicts.len()), (0, 1));
    assert_eq!(report.conflicts[0].target, "device:?77");
    assert_eq!(p.pages[0].symbols[0].label, "");
}
