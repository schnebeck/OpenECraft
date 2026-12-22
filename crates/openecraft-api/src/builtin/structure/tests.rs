use super::*;
use crate::builtin::step_testing::{changes, setup, step};
use crate::builtin::TYPED;
use openecraft_core::changes::Input;
use openecraft_core::sample::demo_project;

/// A project with a defined function identifier, a code and a work area.
fn with_structure() -> Project {
    let mut prj = demo_project();
    prj.structures.define(Aspect::Function, "ZZ", "Zed");
    prj.structures.set_work_area(WorkArea { name: "Area".into(), filter: Dt::default() });
    prj
}

/// The commands of this file that never set the pages, device rows or parts whole.
const TYPED_HERE: [&str; 8] = ["define_structure", "remove_structure", "move_structure", "tidy_structure", "set_structure_aspects", "set_page_tree", "set_work_area", "delete_work_area"];

#[test]
fn the_typed_structure_commands_are_listed_and_have_a_context_body() {
    let (p, _) = setup();
    for name in TYPED_HERE {
        assert!(TYPED.contains(&name), "{name}");
        assert!(p.command(name).unwrap().ctx.is_some(), "{name}");
    }
    for name in ["rename_structure", "add_structure_box", "update_structure_box", "set_letter_code"] {
        assert!(TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

#[test]
fn the_structure_definitions_are_typed_field_ops() {
    let (p, _) = setup();
    let prj = with_structure();
    let touched = |name: &str, args: serde_json::Value| {
        let after = step(&p, &prj, name, args.clone(), true, &[]);
        assert!(changes(&p, &prj, name, args).contains(Input::Area("structures")), "{name}");
        after
    };
    let after = touched("define_structure", json!({ "aspect": "location", "id": "L1", "description": "Hall" }));
    assert_eq!(after.structures.entry(Aspect::Location, "L1").unwrap().description, "Hall");
    let after = touched("remove_structure", json!({ "aspect": "function", "id": "ZZ" }));
    assert!(after.structures.entry(Aspect::Function, "ZZ").is_none());
    touched("set_work_area", json!({ "name": "Area", "location": "L1" }));
    touched("set_work_area", json!({ "name": "Other" }));
    touched("delete_work_area", json!({ "name": "Area" }));
    touched("set_page_tree", json!({ "levels": "location,function", "numbers": "per_designation" }));
    touched("set_structure_aspects", json!({ "aspects": "function,location" }));
}

#[test]
fn tidy_structure_defines_the_identifiers_in_use() {
    let (p, _) = setup();
    let mut prj = demo_project();
    prj.pages[0].function = "QQ".into();
    let after = step(&p, &prj, "tidy_structure", json!({ "remove_unused": true }), true, &[]);
    assert!(after.structures.entry(Aspect::Function, "QQ").is_some());
}

#[test]
fn renaming_an_identifier_is_one_undoable_step() {
    let (p, _) = setup();
    let mut prj = demo_project();
    prj.pages[0].function = "QQ".into();
    let id = prj.pages[0].id;
    let after = step(&p, &prj, "rename_structure", json!({ "aspect": "function", "id": "QQ", "new_id": "YY" }), true, &[id]);
    assert_eq!(after.pages[0].function, "YY");
}

/// An identifier with a reserved character from an import is listed by the check and can be renamed or removed.
#[test]
fn stored_identifiers_with_reserved_characters_can_be_renamed_and_removed() {
    let (p, _) = setup();
    let mut prj = demo_project();
    prj.pages[0].function = "QQ?".into();
    let id = prj.pages[0].id;
    let after = step(&p, &prj, "rename_structure", json!({ "aspect": "function", "id": "QQ?", "new_id": "YY" }), true, &[id]);
    assert_eq!(after.pages[0].function, "YY");
    prj.structures.define_code("document", "E\\S", "", None);
    let after = step(&p, &prj, "remove_structure", json!({ "aspect": "document", "id": "E\\S" }), false, &[]);
    assert!(after.structures.code("document", "E\\S").is_none());
}

#[test]
fn structure_boxes_are_undone_with_the_devices_that_follow() {
    let (p, _) = setup();
    let prj = demo_project();
    let page = prj.pages.iter().find(|pg| pg.is_editable()).unwrap();
    let args = json!({ "page": page.name, "x1": 10, "y1": 10, "x2": 80, "y2": 60, "function": "ZZ" });
    step(&p, &prj, "add_structure_box", args, true, &[page.id]);
}

#[test]
fn letter_codes_and_structure_box_edits_are_typed_steps_that_undo() {
    let (p, prj) = setup();
    step(&p, &prj, "set_letter_code", json!({ "class": "relay", "code": "KF" }), true, &[]);
    let page = prj.pages.iter().find(|pg| pg.is_editable()).unwrap();
    let args = json!({ "page": page.name, "x1": 10, "y1": 10, "x2": 80, "y2": 60, "function": "ZZ" });
    let boxed = step(&p, &prj, "add_structure_box", args, true, &[page.id]);
    let id = boxed.pages.iter().find(|pg| pg.id == page.id).unwrap().structure_boxes.last().unwrap().id;
    step(&p, &boxed, "update_structure_box", json!({ "page": page.name, "id": id, "x2": 120, "function": "YY" }), true, &[page.id]);
}

#[test]
fn the_rows_of_the_levels_follow_a_command_in_its_own_step_and_a_rename_keeps_their_ids() {
    let (p, prj) = setup();
    let row = |prj: &Project, aspect: Aspect, id: &str| prj.structures.segment(aspect, id).map(|s| s.id);
    let mut current = prj.clone();
    current.sync_device_ids();
    assert_eq!(current, prj, "the project is current");
    let page = prj.pages.iter().find(|pg| pg.is_editable()).unwrap();
    // A new identifier gets its rows (and those of the levels above) with the command, and the undo takes them away.
    let args = json!({ "page": page.name, "function": "QQ.7", "location": "NEWPLACE" });
    let after = step(&p, &prj, "set_page", args, true, &[page.id]);
    let (above, level) = (row(&after, Aspect::Function, "QQ"), row(&after, Aspect::Function, "QQ.7"));
    assert!(above.is_some() && level.is_some() && above != level);
    assert!(row(&after, Aspect::Location, "NEWPLACE").is_some() && row(&prj, Aspect::Function, "QQ.7").is_none());
    // A rename moves the row: the id stays, and the level above is not touched.
    let renamed = step(&p, &after, "rename_structure", json!({ "aspect": "function", "id": "QQ.7", "new_id": "QQ.8" }), true, &[page.id]);
    assert_eq!((row(&renamed, Aspect::Function, "QQ"), row(&renamed, Aspect::Function, "QQ.8")), (above, level));
    assert!(row(&renamed, Aspect::Function, "QQ.7").is_none());
    // A definition keeps the id of the identifier in use.
    let defined = step(&p, &renamed, "define_structure", json!({ "aspect": "function", "id": "QQ.8", "description": "Eight" }), true, &[]);
    assert_eq!(row(&defined, Aspect::Function, "QQ.8"), level);
    assert!(defined.structures.entry(Aspect::Function, "QQ.8").is_some());
}

#[test]
fn deleting_a_structure_box_drops_the_rows_only_its_devices_needed_in_the_same_step() {
    let (p, prj) = setup();
    let symbols = prj.symbol_table();
    let is_main = |sym: &str| matches!(symbols.get(sym).map(|d| d.func), Some(openecraft_core::symbols::Func::Main { .. }));
    let page = prj.pages.iter().find(|pg| pg.is_editable() && pg.symbols.iter().any(|s| is_main(&s.sym) && !s.tag.is_empty())).unwrap();
    let pos = page.symbols.iter().find(|s| is_main(&s.sym) && !s.tag.is_empty()).unwrap().pos;
    let args = json!({ "page": page.name, "x1": pos.x - 10.0, "y1": pos.y - 10.0, "x2": pos.x + 10.0, "y2": pos.y + 10.0, "function": "ZZ" });
    let boxed = step(&p, &prj, "add_structure_box", args, true, &[page.id]);
    assert!(boxed.structures.segment(Aspect::Function, "ZZ").is_some());
    let id = boxed.pages.iter().find(|pg| pg.id == page.id).unwrap().structure_boxes.last().unwrap().id;
    let after = step(&p, &boxed, "delete_items", json!({ "page": page.name, "ids": [id] }), true, &[page.id]);
    assert!(openecraft_core::structure::device_tags(&after).iter().all(|t| !t.contains("ZZ")), "the devices followed");
    assert!(after.structures.segment(Aspect::Function, "ZZ").is_none());
}

#[test]
fn the_devices_that_follow_a_structure_change_are_renamed_by_id() {
    use crate::builtin::step_testing::assert_renames_by_id;
    use crate::builtin::step_testing::typed_ops;
    let (p, mut prj) = setup();
    prj.normalize();
    let page = prj.pages.iter().find(|pg| pg.is_editable() && pg.symbols.iter().any(|s| prj.names.contains_key(&s.tag))).unwrap();
    let name = page.name.clone();
    let args = json!({ "page": name, "function": "QQ", "location": "NEWPLACE" });
    let moved = assert_renames_by_id(&p, &prj, "set_page", args.clone());
    assert!(moved > 0, "the devices of the page take the new identifiers");
    // The devices now carry the identifier, so renaming it renames them again.
    let (_, named) = typed_ops(&p, &prj, "set_page", args);
    let renamed = assert_renames_by_id(&p, &named, "rename_structure", json!({ "aspect": "function", "id": "QQ", "new_id": "YY" }));
    assert!(renamed > 0, "the devices of the identifier follow its rename");
    // A box around a device gives the device its identifier.
    let symbols = prj.symbol_table();
    let is_main = |sym: &str| matches!(symbols.get(sym).map(|d| d.func), Some(openecraft_core::symbols::Func::Main { .. }));
    let page = prj.pages.iter().find(|pg| pg.is_editable() && pg.symbols.iter().any(|s| is_main(&s.sym) && !s.tag.is_empty())).unwrap();
    let pos = page.symbols.iter().find(|s| is_main(&s.sym) && !s.tag.is_empty()).unwrap().pos;
    let boxed = json!({ "page": page.name, "x1": pos.x - 10.0, "y1": pos.y - 10.0, "x2": pos.x + 10.0, "y2": pos.y + 10.0, "function": "ZZ" });
    assert!(assert_renames_by_id(&p, &prj, "add_structure_box", boxed) > 0, "the devices in the box follow it");
}

/// What a `rename_structure` step did: the project after, and the ops of the step.
struct Renamed {
    after: Project,
    ops: Vec<openecraft_core::engine::Op>,
}

/// Runs `rename_structure` as a step and takes it back and makes it again through the history: undo gives the project
/// before and redo the one after, exactly. `None` when the command refuses (a tag that exists already).
fn rename_step(p: &crate::Plugins, prj: &Project, aspect: Aspect, old: &str, new: &str, merge: bool) -> Option<Renamed> {
    let done = rename_exact(p, prj, aspect, old, new, merge)?;
    assert!(done.ops.iter().all(|o| matches!(o, openecraft_core::engine::Op::Typed(t) if !t.is_whole_objects())), "{old} -> {new}: the objects were set whole: {:?}", done.ops);
    Some(done)
}

/// Like [`rename_step`] without the demand that no object is set whole: a rename to another parent adds or drops the
/// rows of the parents with the sync after the command.
fn rename_exact(p: &crate::Plugins, prj: &Project, aspect: Aspect, old: &str, new: &str, merge: bool) -> Option<Renamed> {
    use openecraft_core::engine::Origin;
    use openecraft_core::history::History;
    let mut work = prj.clone();
    let mut h = History::new(&work);
    let args = json!({ "aspect": aspect.key(), "id": old, "new_id": new, "merge": merge });
    p.run_txn(p.command("rename_structure").unwrap(), &mut h, &mut work, Origin::Cli, true, args.as_object().unwrap()).ok()?;
    let ops = h.log().entries().last().unwrap().txn.ops.clone();
    let after = work.clone();
    for _ in 0..2 {
        h.undo(&mut work);
        assert!(work == *prj, "{old} -> {new}: undo restores the project");
        h.redo(&mut work);
        assert!(work == after, "{old} -> {new}: redo makes the change again");
    }
    Some(Renamed { after, ops })
}

fn segment_ops(ops: &[openecraft_core::engine::Op]) -> Vec<&openecraft_core::engine::TypedOp> {
    ops.iter().filter_map(|o| if let openecraft_core::engine::Op::Typed(t @ openecraft_core::engine::TypedOp::RenameSegment { .. }) = o { Some(t) } else { None }).collect()
}

/// The projects of the rename tests: the demo and every example, with their rows.
fn rename_projects() -> Vec<(String, Project)> {
    let mut all = vec![("demo".to_string(), demo_project())];
    all.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    all.into_iter()
        .map(|(name, mut prj)| {
            prj.normalize();
            (name, prj)
        })
        .collect()
}

fn free_name(prj: &Project, aspect: Aspect, id: &str) -> Option<String> {
    let new = match openecraft_core::model::structure::split_level(aspect, id) {
        Some((up, join, _)) => format!("{up}{join}ZQ9"),
        None => "ZQ9".to_string(),
    };
    prj.structures.segment(aspect, &new).is_none().then_some(new)
}

#[test]
fn the_structure_part_of_a_rename_is_one_op_that_undoes_and_redoes_exactly_for_every_level_of_every_example() {
    let (p, _) = setup();
    let (mut steps, mut with_devices) = (0, 0);
    for (name, prj) in rename_projects() {
        for seg in &prj.structures.segments {
            let Some(new) = free_name(&prj, seg.aspect, &seg.identifier) else { continue };
            let Some(done) = rename_step(&p, &prj, seg.aspect, &seg.identifier, &new, false) else { continue };
            let ops = segment_ops(&done.ops);
            assert_eq!(ops.len(), 1, "{name}: {} -> {new}: {:?}", seg.identifier, done.ops);
            assert!(matches!(ops[0], openecraft_core::engine::TypedOp::RenameSegment { id, before, after } if *id == seg.id && *before == seg.identifier && *after == new));
            // No page and no row is set by an op of its own: the one op does it.
            assert!(!done.ops.iter().any(|o| matches!(o, openecraft_core::engine::Op::Typed(openecraft_core::engine::TypedOp::SetProp { prop, .. }) if matches!(prop, openecraft_core::engine::PropRef::PageFunction | openecraft_core::engine::PropRef::PageLocation))), "{name}: {} -> {new}", seg.identifier);
            assert!(!done.ops.iter().any(|o| matches!(o, openecraft_core::engine::Op::Typed(openecraft_core::engine::TypedOp::SetField { after, .. }) if matches!(after.name(), "structures" | "report_blocks" | "preplanning"))), "{name}: {} -> {new}: {:?}", seg.identifier, done.ops);
            with_devices += usize::from(done.ops.len() > 1);
            steps += 1;
        }
    }
    assert!(steps > 100 && with_devices > 10, "{steps} steps, {with_devices} with devices");
}

#[test]
fn a_rename_to_another_parent_adds_or_drops_parent_rows_and_undoes_and_redoes_exactly() {
    let (p, _) = setup();
    let mut prj = demo_project();
    for (i, (function, location)) in [("A1.P2", "CAB1.L"), ("A1.P3.M", "CAB1"), ("B7.2.1", "FLD.S1"), ("A1", "FLD")].into_iter().enumerate() {
        prj.pages[i].function = function.into();
        prj.pages[i].location = location.into();
    }
    prj.normalize();
    let (mut added, mut dropped, mut tried) = (0, 0, 0);
    for seg in &prj.structures.segments {
        let Some((up, join, last)) = openecraft_core::model::structure::split_level(seg.aspect, &seg.identifier) else { continue };
        for new in [format!("ZQ8{join}{last}"), "ZQ9".to_string(), format!("A1{join}{last}X")] {
            if prj.structures.segment(seg.aspect, &new).is_some() {
                continue;
            }
            let Some(done) = rename_exact(&p, &prj, seg.aspect, &seg.identifier, &new, false) else { continue };
            tried += 1;
            assert!(done.after.structures.segment(seg.aspect, &seg.identifier).is_none(), "{} -> {new}", seg.identifier);
            assert_eq!(segment_ops(&done.ops).len(), 1, "{} -> {new}", seg.identifier);
            let has = |q: &Project, id: &str| q.structures.segment(seg.aspect, id).is_some();
            added += usize::from(has(&done.after, "ZQ8") && !has(&prj, "ZQ8"));
            dropped += usize::from(has(&prj, up) && !has(&done.after, up));
        }
    }
    assert!(tried > 5 && added > 0 && dropped > 0, "{tried} tried, {added} with an added parent, {dropped} with a dropped parent");
}

#[test]
fn a_rename_to_an_identifier_that_exists_is_no_segment_op_and_undoes_exactly() {
    let (p, _) = setup();
    let mut merged = 0;
    for (name, prj) in rename_projects() {
        for aspect in [Aspect::Function, Aspect::Location] {
            let ids: Vec<&str> = prj.structures.segments.iter().filter(|s| s.aspect == aspect && !s.identifier.contains('.')).map(|s| s.identifier.as_str()).collect();
            for pair in ids.windows(2) {
                let Some(done) = rename_step(&p, &prj, aspect, pair[0], pair[1], true) else { continue };
                assert!(segment_ops(&done.ops).is_empty(), "{name}: {} -> {}: a merge is no segment op", pair[0], pair[1]);
                assert!(done.after.structures.segment(aspect, pair[0]).is_none(), "{name}: the old row is gone");
                merged += 1;
            }
        }
    }
    assert!(merged > 5, "{merged}");
    // Without the flag the command still refuses, with the same message.
    let prj = with_two_functions();
    let mut work = prj.clone();
    let mut h = openecraft_core::history::History::new(&work);
    let args = json!({ "aspect": "function", "id": "QQ", "new_id": "YY" });
    let e = p.run_txn(p.command("rename_structure").unwrap(), &mut h, &mut work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap()).unwrap_err();
    assert_eq!(e, "=YY exists already: pass merge to make both one identifier");
    assert!(work == prj);
}

fn with_two_functions() -> Project {
    let mut prj = demo_project();
    prj.pages[0].function = "QQ".into();
    prj.pages[1].function = "YY".into();
    prj.normalize();
    prj
}

#[test]
fn the_answer_of_a_rename_is_that_of_the_whole_rename() {
    let (p, _) = setup();
    let prj = with_two_functions();
    let run = |args: serde_json::Value| {
        let mut work = prj.clone();
        let mut h = openecraft_core::history::History::new(&work);
        p.run_txn(p.command("rename_structure").unwrap(), &mut h, &mut work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap())
    };
    let (answer, _) = run(json!({ "aspect": "function", "id": "QQ", "new_id": "ZZ" })).unwrap();
    assert_eq!(answer, json!({ "renamed": 1, "identifier": "=ZZ" }));
    let (answer, _) = run(json!({ "aspect": "function", "id": "QQ", "new_id": "QQ" })).unwrap();
    assert_eq!(answer, json!({ "renamed": 0, "identifier": "=QQ" }));
    let (answer, _) = run(json!({ "aspect": "function", "id": "QQ", "new_id": "YY", "merge": true })).unwrap();
    assert_eq!(answer["identifier"], "=YY");
    assert_eq!(run(json!({ "aspect": "function", "id": "NOSUCH", "new_id": "ZZ" })).unwrap_err(), "No identifier =NOSUCH in the project");
}

#[test]
fn the_change_set_of_a_rename_names_the_pages_it_changed_as_it_did_before() {
    use openecraft_core::changes::ChangeSet;
    let (p, _) = setup();
    let mut compared = 0;
    for (name, prj) in rename_projects() {
        for seg in &prj.structures.segments {
            let Some(new) = free_name(&prj, seg.aspect, &seg.identifier) else { continue };
            let Some(done) = rename_step(&p, &prj, seg.aspect, &seg.identifier, &new, false) else { continue };
            // What the same rename gave before: the ops of the difference of the two projects.
            let before = ChangeSet::of_ops(&openecraft_core::engine::diff(&prj, &done.after).into_iter().map(openecraft_core::engine::Op::Typed).collect::<Vec<_>>());
            let now = ChangeSet::of_ops_in(&done.ops, &done.after);
            for input in before.iter().filter(|i| !matches!(i, Input::Area("names" | "structures"))) {
                assert!(now.contains(input), "{name}: {} -> {new}: {input:?} is missing in {now:?}", seg.identifier);
            }
            // Not more than the pages with a holder of the level, the areas it touches and what the devices touch.
            assert!(!now.contains(Input::Pages) && !now.contains(Input::All), "{name}: {} -> {new}: {now:?}", seg.identifier);
            assert!(now.contains(Input::Area("structures")));
            for input in now.iter().filter(|i| matches!(i, Input::Page(_))) {
                assert!(before.contains(input), "{name}: {} -> {new}: {input:?} is no change", seg.identifier);
            }
            compared += 1;
        }
    }
    assert!(compared > 100);
}

#[test]
fn queries_after_a_rename_its_undo_and_its_redo_equal_a_full_rebuild() {
    use openecraft_core::analysis::{Analysis, QueryDb};
    use openecraft_core::engine::Origin;
    use openecraft_core::history::History;
    let (p, _) = setup();
    let same = |prj: &Project, kept: &mut Analysis, what: &str| {
        let mut fresh = Analysis::build(prj);
        assert!(kept.netlist == fresh.netlist, "netlist after {what}");
        assert!(kept.index == fresh.index, "index after {what}");
        assert!(kept.connections == fresh.connections, "connections after {what}");
        assert!(kept.wiring == fresh.wiring, "wiring after {what}");
        assert!(kept.changes == fresh.changes, "revision changes after {what}");
        let all = openecraft_analysis::reports::builtin();
        kept.set_reports(all.iter().cloned());
        fresh.set_reports(all.iter().cloned());
        for r in &all {
            let id = openecraft_core::model::ReportId::new(&r.name);
            assert!(kept.report(prj, id) == fresh.report(prj, id), "report {} after {what}", r.name);
        }
    };
    let mut tried = 0;
    // The smallest project whose structure has two aspects at least.
    let aspects = |prj: &Project| Aspect::ALL.iter().filter(|a| prj.structures.segments.iter().any(|s| s.aspect == **a)).count();
    let mut projects: Vec<_> = rename_projects().into_iter().filter(|(_, prj)| aspects(prj) >= 2).collect();
    projects.sort_by_key(|(_, prj)| prj.pages.len());
    for (name, prj) in projects.into_iter().take(1) {
        // The first and the deepest level of each aspect.
        let mut levels: Vec<(Aspect, String)> = Vec::new();
        for aspect in Aspect::ALL {
            let of: Vec<&str> = prj.structures.segments.iter().filter(|s| s.aspect == aspect).map(|s| s.identifier.as_str()).collect();
            levels.extend(of.first().into_iter().chain(of.iter().max_by_key(|s| s.len())).map(|s| (aspect, s.to_string())));
        }
        for (aspect, old) in levels {
            let Some(new) = free_name(&prj, aspect, &old) else { continue };
            let mut work = prj.clone();
            let mut db = QueryDb::default();
            drop(db.analyse(&work));
            let mut h = History::new(&work);
            let args = json!({ "aspect": aspect.key(), "id": old, "new_id": new });
            let rev = h.rev;
            if p.run_txn(p.command("rename_structure").unwrap(), &mut h, &mut work, Origin::Cli, true, args.as_object().unwrap()).is_err() {
                continue;
            }
            let what = format!("{name}: {old} -> {new}");

            db.set_changes(h.changes_since(rev));
            let mut kept = db.analyse(&work);
            same(&work, &mut kept, &what);
            let rev = h.rev;
            h.undo(&mut work);
            db.set_changes(h.changes_since(rev));
            let mut kept = db.analyse(&work);
            same(&work, &mut kept, &format!("undo of {what}"));
            assert!(work == prj);
            let rev = h.rev;
            h.redo(&mut work);
            db.set_changes(h.changes_since(rev));
            let mut kept = db.analyse(&work);
            same(&work, &mut kept, &format!("redo of {what}"));
            tried += 1;
        }
    }
    assert!(tried >= 4, "{tried}");
}

/// A project with the function identifiers M1, M2 and M3 and the document kinds EFS and EMA.
fn with_levels() -> Project {
    let mut prj = demo_project();
    for id in ["M1", "M2", "M3"] {
        prj.structures.define(Aspect::Function, id, "");
    }
    for code in ["EFS", "EMA"] {
        prj.structures.define_code("document", code, "", None);
    }
    prj.normalize();
    prj
}

fn functions(prj: &Project) -> Vec<&str> {
    prj.structures.segments.iter().filter(|s| s.aspect == Aspect::Function && s.identifier.starts_with('M')).map(|s| s.identifier.as_str()).collect()
}

#[test]
fn move_structure_is_a_typed_field_step() {
    let (p, _) = setup();
    let prj = with_levels();
    let args = json!({ "aspect": "function", "id": "M3", "before": "M1" });
    let after = step(&p, &prj, "move_structure", args.clone(), true, &[]);
    assert_eq!(functions(&after), ["M3", "M1", "M2"]);
    assert!(changes(&p, &prj, "move_structure", args).contains(Input::Area("structures")));
    let after = step(&p, &after, "move_structure", json!({ "aspect": "function", "id": "M3" }), true, &[]);
    assert_eq!(functions(&after), ["M1", "M2", "M3"], "no before: at the end");
}

#[test]
fn undo_restores_the_order() {
    use openecraft_core::history::History;
    let (p, _) = setup();
    let prj = with_levels();
    let mut work = prj.clone();
    let mut h = History::new(&work);
    let args = json!({ "aspect": "function", "id": "M2", "before": "M1" });
    p.run_txn(p.command("move_structure").unwrap(), &mut h, &mut work, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap()).unwrap();
    assert_eq!(functions(&work), ["M2", "M1", "M3"]);
    h.undo(&mut work);
    assert_eq!(functions(&work), ["M1", "M2", "M3"]);
    assert!(work.structures.segments.iter().all(|s| s.sort_key.is_empty()), "the keys of the first move are undone too");
    let mut refused = prj.clone();
    let args = json!({ "aspect": "function", "id": "M2", "before": "NONE" });
    assert!(p.run(p.command("move_structure").unwrap(), &mut refused, args.as_object().unwrap()).is_err());
}

#[test]
fn move_structure_moves_page_aspect_codes() {
    let (p, _) = setup();
    let prj = with_levels();
    let after = step(&p, &prj, "move_structure", json!({ "aspect": "document", "id": "EMA", "before": "EFS" }), true, &[]);
    let codes: Vec<&str> = after.structures.page_aspect("document").unwrap().entries.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(codes, ["EMA", "EFS"]);
    let mut refused = prj.clone();
    let args = json!({ "aspect": "document", "id": "EMA", "before": "XYZ" });
    assert!(p.run(p.command("move_structure").unwrap(), &mut refused, args.as_object().unwrap()).is_err(), "before must be defined");
}

#[test]
fn list_structure_shows_the_manual_order() {
    let (p, _) = setup();
    let mut prj = step(&p, &with_levels(), "move_structure", json!({ "aspect": "function", "id": "M3", "before": "M1" }), true, &[]);
    let list = p.run(p.command("list_structure").unwrap(), &mut prj, json!({}).as_object().unwrap()).unwrap();
    let ids: Vec<&str> = list["identifiers"].as_array().unwrap().iter().filter_map(|r| r["id"].as_str()).filter(|id| id.starts_with('M')).collect();
    assert_eq!(ids, ["M3", "M1", "M2"]);
}

#[test]
fn moving_a_code_before_itself_changes_nothing() {
    let (p, _) = setup();
    let prj = with_levels();
    let mut work = prj.clone();
    let args = json!({ "aspect": "document", "id": "EFS", "before": "EFS" });
    p.run(p.command("move_structure").unwrap(), &mut work, args.as_object().unwrap()).unwrap();
    assert_eq!(work.structures.page_aspects, prj.structures.page_aspects);
}

/// A notation is set in one step of the structure settings, refused when a tag would read two ways, and
/// read back with the defaults.
#[test]
fn the_structure_notation_is_one_step_and_refuses_a_broken_one() {
    let (p, prj) = setup();
    let args = json!({ "aspect": "function", "separator": "=" });
    assert!(changes(&p, &prj, "set_structure_notation", args.clone()).contains(Input::Area("structures")));
    let after = step(&p, &prj, "set_structure_notation", args, true, &[]);
    assert_eq!(after.structures.notation.separator(Aspect::Function), "=");
    assert_eq!(after.pages, prj.pages, "tags stay stored in the default notation");
    let mut work = after.clone();
    let read = p.run(p.command("structure_notation").unwrap(), &mut work, json!({}).as_object().unwrap()).unwrap();
    assert_eq!(read[1], json!({ "aspect": "function", "title": "Function", "prefix": "=", "separator": "=" }));
    assert_eq!(read[5]["separator"], ".");
    assert_eq!(work, after);
    let broken = json!({ "aspect": "function", "separator": "+" });
    let e = p.run(p.command("set_structure_notation").unwrap(), &mut work, broken.as_object().unwrap()).unwrap_err();
    assert!(e.contains("=A1+B2"), "{e}");
    assert_eq!(work, after);
    // Back to the default: the notation is empty again, so the file does not change.
    step(&p, &after, "set_structure_notation", json!({ "aspect": "function", "separator": "" }), true, &[]);
    let restored = step(&p, &after, "set_structure_notation", json!({ "aspect": "=", "separator": "." }), true, &[]);
    assert!(restored.structures.notation.is_empty());
}

/// The signs of the notation are reserved where an identifier is typed (plan 4.6 PR 3).
#[test]
fn an_identifier_with_a_sign_of_the_notation_is_refused() {
    let (p, prj) = setup();
    let mut work = step(&p, &prj, "set_structure_notation", json!({ "aspect": "location", "prefix": "@" }), true, &[]);
    let run = |work: &mut Project, id: &str| p.run(p.command("define_structure").unwrap(), work, json!({ "aspect": "location", "id": id }).as_object().unwrap());
    assert!(run(&mut work, "CAB@1").unwrap_err().contains('@'));
    assert!(run(&mut work, "CAB1").is_ok());
}
