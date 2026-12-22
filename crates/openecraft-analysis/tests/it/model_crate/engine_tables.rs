#![allow(unused_imports)]
use openecraft_core::engine::tables::*;
// uses of the module
use std::collections::BTreeSet;
use openecraft_core::model::name_table::NameTable;
use openecraft_core::model::{ByDevice, DeviceData, Project};
use openecraft_parts::Part;
use openecraft_core::engine::object::TypedOp;
use openecraft_core::engine::op::EngineError;
use openecraft_core::engine::stats;
use openecraft_core::engine::diff;

fn part(n: &str) -> Part {
    Part { number: n.into(), ..Default::default() }
}

fn roundtrip(before: &Project, after: &Project) -> Vec<TypedOp> {
    let ops = table_ops(before, after);
    let mut p = before.clone();
    for op in &ops {
        op.apply(&mut p).unwrap();
    }
    assert_eq!(p, *after);
    for op in ops.iter().rev() {
        op.inverse().apply(&mut p).unwrap();
    }
    assert_eq!(p, *before);
    ops
}

#[test]
fn device_rows_and_parts_round_trip() {
    let mut a = Project { parts: vec![part("A"), part("B"), part("C")], ..Default::default() };
    a.devices.insert("K1".into(), DeviceData { description: "x".into(), ..Default::default() });
    a.devices.insert("K2".into(), DeviceData::default());
    let mut b = a.clone();
    b.devices.remove("K2");
    b.devices.get_mut("K1").unwrap().description = "y".into();
    b.devices.insert("K3".into(), DeviceData::default());
    b.parts = vec![part("A"), part("D"), part("E"), part("C"), part("F")];
    let ops = roundtrip(&a, &b);
    assert_eq!(ops.iter().filter(|o| matches!(o, TypedOp::Device { .. })).count(), 3);
    roundtrip(&b, &a);
    assert!(table_ops(&a, &a).is_empty());
}

#[test]
fn stale_rows_are_refused() {
    let mut p = Project::default();
    let op = TypedOp::Device { tag: "K1".into(), id: None, before: Some(Box::default()), after: None };
    assert!(op.apply(&mut p).is_err());
    let op = TypedOp::PartRow { at: 0, before: Some(Box::new(part("A"))), after: None };
    assert!(op.apply(&mut p).is_err());
}

fn with_devices(tags: &[(&str, u64)]) -> Project {
    let mut p = Project::default();
    for (tag, id) in tags {
        p.names.insert((*tag).into(), *id);
        p.devices.insert((*tag).into(), DeviceData { description: format!("row {tag}"), ..Default::default() });
    }
    p
}

#[test]
fn a_rename_is_one_op_that_keeps_the_id_and_the_row() {
    let a = with_devices(&[("K1", 11), ("K2", 12)]);
    let mut b = a.clone();
    let row = b.devices.remove("K1").unwrap();
    b.devices.insert("K9".into(), row);
    b.names.remove("K1");
    b.names.insert("K9".into(), 11);
    let ops = roundtrip(&a, &b);
    assert_eq!(ops, [TypedOp::RenameDevice { id: 11, before: "K1".into(), after: "K9".into() }]);
    roundtrip(&b, &a);
    // The row changes as well: the rename comes first, the row op names the new tag.
    let mut c = b.clone();
    c.devices.get_mut("K9").unwrap().description = "changed".into();
    let ops = roundtrip(&a, &c);
    assert!(matches!(&ops[..], [TypedOp::RenameDevice { .. }, TypedOp::Device { tag, .. }] if tag == "K9"), "{ops:?}");
}

#[test]
fn a_rename_without_a_row_moves_the_id_alone() {
    let mut a = with_devices(&[("K1", 11)]);
    a.devices.clear();
    let mut b = a.clone();
    b.names.remove("K1");
    b.names.insert("K2".into(), 11);
    assert_eq!(roundtrip(&a, &b), [TypedOp::RenameDevice { id: 11, before: "K1".into(), after: "K2".into() }]);
}

#[test]
fn a_join_a_swap_and_a_new_device_are_no_rename() {
    // K1 joins K2: the id of K1 is gone, K2 keeps its own.
    let a = with_devices(&[("K1", 11), ("K2", 12)]);
    let mut joined = a.clone();
    joined.devices.remove("K1");
    joined.names.remove("K1");
    let ops = roundtrip(&a, &joined);
    assert!(!ops.iter().any(|o| matches!(o, TypedOp::RenameDevice { .. })), "{ops:?}");
    assert!(ops.contains(&TypedOp::DeviceId { tag: "K1".into(), before: Some(11), after: None }));
    // A swap cannot be done by renames in turn: the rows and ids are set, and still exact.
    let mut swapped = a.clone();
    swapped.names.insert("K1".into(), 12);
    swapped.names.insert("K2".into(), 11);
    swapped.devices.insert("K1".into(), a.devices["K2"].clone());
    swapped.devices.insert("K2".into(), a.devices["K1"].clone());
    let ops = roundtrip(&a, &swapped);
    assert!(!ops.iter().any(|o| matches!(o, TypedOp::RenameDevice { .. })), "{ops:?}");
    // A device created with its id and deleted again.
    let mut made = a.clone();
    made.names.insert("K3".into(), 13);
    let ops = roundtrip(&a, &made);
    assert_eq!(ops, [TypedOp::DeviceId { tag: "K3".into(), before: None, after: Some(13) }]);
    roundtrip(&made, &a);
}

#[test]
fn a_rename_refuses_what_does_not_fit_and_changes_nothing() {
    let p = with_devices(&[("K1", 11), ("K2", 12)]);
    let refused = |op: TypedOp| {
        let mut work = p.clone();
        let e = op.apply(&mut work).unwrap_err();
        assert_eq!(work, p);
        e
    };
    let rename = |id: u64, before: &str, after: &str| TypedOp::RenameDevice { id, before: before.into(), after: after.into() };
    assert!(matches!(refused(rename(11, "K1", "K2")), EngineError::Invalid(_)));
    assert!(matches!(refused(rename(11, "K1", "K1")), EngineError::Invalid(_)));
    assert!(matches!(refused(rename(12, "K1", "K3")), EngineError::Stale(_)));
    assert_eq!(refused(rename(99, "K1", "K3")), EngineError::Missing(99));
    let mut row_only = p.clone();
    row_only.devices.insert("K3".into(), DeviceData::default());
    assert!(rename(11, "K1", "K3").apply(&mut row_only).is_err());
    assert!(matches!(refused(TypedOp::DeviceId { tag: "K1".into(), before: Some(5), after: None }), EngineError::Stale(_)));
    assert!(matches!(refused(TypedOp::DeviceId { tag: "K3".into(), before: None, after: None }), EngineError::Stale(_)));
}

#[test]
fn a_chain_of_renames_is_one_op_per_device() {
    // K1 becomes K2 while K2 becomes K3 (what a renumbering does).
    let a = with_devices(&[("K1", 11), ("K2", 12)]);
    let mut b = Project::default();
    for (tag, id, row) in [("K2", 11, "K1"), ("K3", 12, "K2")] {
        b.names.insert(tag.into(), id);
        b.devices.insert(tag.into(), a.devices[row].clone());
    }
    let ops = roundtrip(&a, &b);
    assert_eq!(ops, [TypedOp::RenameDevice { id: 12, before: "K2".into(), after: "K3".into() }, TypedOp::RenameDevice { id: 11, before: "K1".into(), after: "K2".into() }]);
    roundtrip(&b, &a);
}

fn complete(mut prj: Project) -> Project {
    prj.sync_device_ids();
    prj
}

/// The names are right after the ops of `before` to `after`, their undo and their redo.
fn ops_keep_names(before: &Project, after: &Project) {
    let (before, after) = (complete(before.clone()), complete(after.clone()));
    let ops = diff(&before, &after);
    assert!(!ops.is_empty());
    let mut p = before.clone();
    for op in &ops {
        op.apply(&mut p).unwrap();
    }
    assert_eq!(p.names(), after.names());
    assert!(p.device_tables_agree() && p.devices == after.devices, "after the ops the rows sit under the ids of the names");
    for op in ops.iter().rev() {
        op.inverse().apply(&mut p).unwrap();
    }
    assert_eq!(p.names(), before.names());
    assert_eq!(p.names, before.names);
    assert!(p.device_tables_agree() && p.devices == before.devices, "after the undo");
    for op in &ops {
        op.apply(&mut p).unwrap();
    }
    assert_eq!(p.names(), after.names());
    assert!(p.device_tables_agree() && p.devices == after.devices, "after the redo");
}

#[test]
fn a_join_keeps_the_maps_and_names_exact_under_undo_and_redo() {
    let base = complete(openecraft_core::sample::demo_project());
    let mut tags = base.devices.keys().cloned();
    let (from, into) = (tags.next().unwrap(), tags.next().unwrap());
    let mut joined = base.clone();
    openecraft_core::ops::rename_device(&mut joined, &from, &into);
    assert!(!joined.devices.contains_key(&from) && joined.devices.contains_key(&into));
    ops_keep_names(&base, &joined);
}

#[test]
fn rename_create_and_delete_keep_the_names_exact_under_undo_and_redo() {
    let base = complete(openecraft_core::sample::demo_project());
    let tag = base.names.keys().next().cloned().unwrap();
    let mut renamed = base.clone();
    openecraft_core::ops::rename_device(&mut renamed, &tag, "-ZZ99");
    assert!(diff(&complete(base.clone()), &complete(renamed.clone())).iter().any(|o| matches!(o, TypedOp::RenameDevice { .. })));
    ops_keep_names(&base, &renamed);
    // Into a structure that has no row yet.
    let mut moved = base.clone();
    openecraft_core::ops::rename_device(&mut moved, &tag, "=NEW1+NEWLOC-ZZ99");
    ops_keep_names(&base, &moved);
    // Created and deleted.
    let mut created = base.clone();
    created.devices.insert("=NEW2-K77".into(), Default::default());
    ops_keep_names(&base, &created);
    ops_keep_names(&created, &base);
}

