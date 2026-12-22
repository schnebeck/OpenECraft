#![allow(unused_imports)]
use openecraft_core::engine::object::*;
// uses of the module
use serde::{Deserialize, Serialize};
use openecraft_core::geom::P;
use openecraft_core::model::structure_levels::RenameError;
use openecraft_core::model::*;
use openecraft_core::engine::op::{EngineError, FieldValue};
use openecraft_core::engine::Op;
use openecraft_core::geom::p;
use openecraft_core::testkit::Kit;

/// Small deterministic generator (the core has no `rand`).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// A project of two pages with symbols, wires and a text.
fn project(seed: u64) -> Project {
    let mut k = Kit::new();
    let mut rng = Rng(seed | 1);
    let mut ids = Vec::new();
    for i in 0..4 + rng.below(4) {
        ids.push(k.sym("cb1", 20.0 * i as f32, 40.0, &format!("-F{i}"), ""));
    }
    for w in ids.windows(2) {
        k.wire((w[0], "2"), (w[1], "1"));
    }
    openecraft_core::ops::add_page(&mut k.prj, PageKind::Schematic, 1);
    let id = k.prj.new_id();
    k.prj.pages[0].texts.push(TextItem { id, text: "note".into(), ..Default::default() });
    k.prj
}

fn ids_of(prj: &Project) -> Vec<u64> {
    prj.pages.iter().flat_map(|pg| std::iter::once(pg.id).chain(pg.symbols.iter().map(|s| s.id)).chain(pg.wires.iter().map(|w| w.id)).chain(pg.texts.iter().map(|t| t.id))).collect()
}

/// A random op that applies to `prj`.
fn random_op(prj: &mut Project, rng: &mut Rng) -> TypedOp {
    let ids = ids_of(prj);
    let some = |rng: &mut Rng| ids[rng.below(ids.len())];
    let symbols: Vec<u64> = prj.pages.iter().flat_map(|pg| pg.symbols.iter().map(|s| s.id)).collect();
    loop {
        let op = match rng.below(14) {
            0 => {
                let id = prj.new_id();
                let pg = prj.pages[rng.below(prj.pages.len())].id;
                Some(TypedOp::create(prj, pg, Object::Text(Box::new(TextItem { id, text: "x".into(), ..Default::default() }))))
            }
            1 => {
                let id = prj.new_id();
                let sym = SymbolInst { id, sym: "cb1".into(), tag: "-Z".into(), ..Default::default() };
                let (pg, n) = (rng.below(prj.pages.len()), rng.below(3));
                let at = Place { parent: prj.pages[pg].id, index: n.min(prj.pages[pg].symbols.len()) };
                Some(TypedOp::Create { at, object: Object::Symbol(Box::new(sym)) })
            }
            2 => {
                let id = prj.new_id();
                let page = Page::new(id, "new", "", PageKind::Schematic);
                Some(TypedOp::Create { at: Place { parent: PROJECT, index: rng.below(prj.pages.len() + 1) }, object: Object::Page(Box::new(page)) })
            }
            3 => TypedOp::delete(prj, some(rng)),
            4 if !symbols.is_empty() => {
                let id = symbols[rng.below(symbols.len())];
                let (prop, v) = match rng.below(6) {
                    0 => (PropRef::SymbolTag, Value::Text(format!("-T{}", rng.below(99)))),
                    1 => (PropRef::SymbolLabel, Value::Text("L".into())),
                    2 => (PropRef::SymbolFunctionText, Value::Text("f".into())),
                    3 => (PropRef::SymbolPos, Value::Pos(p(rng.below(50) as f32, 3.0))),
                    4 => (PropRef::SymbolRot, Value::Quarters(rng.below(4) as u8)),
                    _ => (PropRef::SymbolMirror, Value::Flag(rng.below(2) == 1)),
                };
                TypedOp::set(prj, id, prop, v)
            }
            5 => {
                let id = prj.pages[rng.below(prj.pages.len())].id;
                TypedOp::set(prj, id, PropRef::PageName, Value::Text(format!("P{}", rng.below(9))))
            }
            6 if !symbols.is_empty() => {
                let id = symbols[rng.below(symbols.len())];
                let (from, _) = find(prj, id).unwrap();
                // Pages may have been deleted: then there is nowhere to move to.
                prj.pages.iter().find(|pg| pg.id != from.parent).map(|to_page| TypedOp::Move { object: id, from, to: Place { parent: to_page.id, index: to_page.symbols.len().min(rng.below(3)) } })
            }
            7 => {
                let pg = &prj.pages[rng.below(prj.pages.len())];
                if pg.symbols.len() < 2 {
                    None
                } else {
                    let (from, to) = (rng.below(pg.symbols.len()), rng.below(pg.symbols.len()));
                    (from != to).then_some(TypedOp::Reorder { object: pg.symbols[from].id, parent: pg.id, from, to })
                }
            }
            9 => {
                let tags: Vec<String> = prj.devices.keys().cloned().collect();
                let (tag, row) = if tags.is_empty() || rng.below(3) == 0 { (format!("-D{}", rng.below(99)), None) } else { let t = tags[rng.below(tags.len())].clone(); let r = prj.devices.get(&t).cloned(); (t, r) };
                let changed = DeviceData { description: format!("d{}", rng.below(5)), ..Default::default() };
                let after = if row.is_some() && rng.below(3) == 0 { None } else { Some(Box::new(changed)) };
                (row.as_ref() != after.as_deref()).then(|| TypedOp::Device { tag, id: None, before: row.map(Box::new), after })
            }
            10 => {
                let n = prj.parts.len();
                let part = Part { number: format!("P{}", rng.below(5)), ..Default::default() };
                match rng.below(3) {
                    0 => Some(TypedOp::PartRow { at: rng.below(n + 1), before: None, after: Some(Box::new(part)) }),
                    _ if n == 0 => None,
                    1 => {
                        let at = rng.below(n);
                        Some(TypedOp::PartRow { at, before: Some(Box::new(prj.parts[at].clone())), after: None })
                    }
                    _ => {
                        let at = rng.below(n);
                        (prj.parts[at] != part).then(|| TypedOp::PartRow { at, before: Some(Box::new(prj.parts[at].clone())), after: Some(Box::new(part)) })
                    }
                }
            }
            11 => {
                let mut xref = prj.xref.clone();
                xref.prefix = format!("/{}", rng.below(5));
                (xref != prj.xref).then(|| TypedOp::SetField { before: std::sync::Arc::new(FieldValue::xref(prj.xref.clone())), after: std::sync::Arc::new(FieldValue::xref(xref)) })
            }
            12 => {
                let tag = format!("-D{}", rng.below(30));
                match (prj.names.get(&tag).copied(), rng.below(2)) {
                    (None, _) => Some(TypedOp::DeviceId { tag, before: None, after: Some(prj.new_id()) }),
                    (Some(id), 0) => Some(TypedOp::DeviceId { tag, before: Some(id), after: None }),
                    (Some(id), _) => Some(TypedOp::DeviceId { tag, before: Some(id), after: Some(prj.new_id()) }),
                }
            }
            13 => {
                let ids: Vec<(String, u64)> = prj.names.iter().map(|(t, i)| (t.clone(), *i)).collect();
                let new = format!("-D{}", rng.below(60));
                let free = !prj.names.contains_key(&new) && !prj.devices.contains_key(&new);
                (!ids.is_empty() && free).then(|| {
                    let (tag, id) = ids[rng.below(ids.len())].clone();
                    TypedOp::RenameDevice { id, before: tag, after: new }
                })
            }
            _ => {
                let id = some(rng);
                find(prj, id).and_then(|(at, o)| match o {
                    Object::Text(t) => Some(TypedOp::Update { object: id, page: at.parent, before: Object::Text(t.clone()), after: Object::Text(Box::new(TextItem { text: "changed".into(), ..*t })) }),
                    _ => None,
                })
            }
        };
        // An op that sets what is there already changes nothing: not a case for this test.
        let last_page = |o: &TypedOp| matches!(o, TypedOp::Delete { object: Object::Page(_), .. }) && prj.pages.len() < 2;
        if let Some(op) = op.filter(|o| !matches!(o, TypedOp::SetProp { before, after, .. } if before == after) && !matches!(o, TypedOp::Update { before, after, .. } if before == after) && !last_page(o)) {
            return op;
        }
    }
}

#[test]
fn every_op_has_an_inverse_that_restores_the_project() {
    for seed in 1..40u64 {
        let mut prj = project(seed);
        let mut rng = Rng(seed * 7919);
        for _ in 0..30 {
            let op = random_op(&mut prj, &mut rng);
            let before = prj.clone();
            op.apply(&mut prj).unwrap_or_else(|e| panic!("seed {seed}: {op:?}: {e}"));
            assert_ne!(prj, before, "seed {seed}: {op:?} changed nothing");
            op.inverse().apply(&mut prj).unwrap();
            assert_eq!(prj, before, "seed {seed}: inverse of {op:?}");
            // Take the step for real, so that the next ops see more states.
            op.apply(&mut prj).unwrap();
        }
    }
}

#[test]
fn a_deleted_object_comes_back_under_its_id() {
    let mut prj = project(3);
    let id = prj.pages[0].symbols[1].id;
    let del = TypedOp::delete(&prj, id).unwrap();
    del.apply(&mut prj).unwrap();
    assert!(find(&prj, id).is_none());
    del.inverse().apply(&mut prj).unwrap();
    assert_eq!(prj.pages[0].symbols[1].id, id);
}

#[test]
fn ops_refuse_what_does_not_fit_and_change_nothing() {
    let mut prj = project(5);
    let before = prj.clone();
    let sym = prj.pages[0].symbols[0].id;
    let set = TypedOp::set(&prj, sym, PropRef::SymbolTag, Value::Text("-A".into())).unwrap();
    // Somebody else changed the tag meanwhile.
    prj.pages[0].symbols[0].tag = "-B".into();
    assert!(matches!(set.apply(&mut prj), Err(EngineError::Stale(_))));
    prj.pages[0].symbols[0].tag = before.pages[0].symbols[0].tag.clone();
    let wrong = TypedOp::SetProp { object: sym, page: prj.pages[0].id, prop: PropRef::SymbolRot, before: Value::Quarters(0), after: Value::Flag(true) };
    assert!(matches!(wrong.apply(&mut prj), Err(EngineError::Invalid(_))));
    let again = TypedOp::Create { at: Place { parent: prj.pages[1].id, index: 0 }, object: find(&prj, sym).unwrap().1 };
    assert!(matches!(again.apply(&mut prj), Err(EngineError::Invalid(_))));
    let nowhere = TypedOp::Create { at: Place { parent: 999_999, index: 0 }, object: Object::Text(Box::new(TextItem { id: 777, ..Default::default() })) };
    assert_eq!(nowhere.apply(&mut prj), Err(EngineError::Missing(999_999)));
    assert_eq!(prj, before);
}

#[test]
fn page_ops_turn_a_page_into_another_and_reorder() {
    let prj = project(9);
    let mut after = prj.pages[0].clone();
    let gone = after.symbols.remove(1).id;
    after.texts.push(TextItem { id: 4242, ..Default::default() });
    after.symbols[0].pos = p(500.0, 5.0);
    after.symbols[0].size = Some(p(1.0, 1.0));
    let ops = page_ops(&prj.pages[0], &after).unwrap();
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Delete { object, .. } if object.id() == gone)));
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Create { object, .. } if object.id() == 4242)));
    // A field without a property reference makes the symbol an `Update`.
    assert!(ops.iter().any(|o| matches!(o, TypedOp::Update { .. })));
    let mut done = prj.clone();
    ops.iter().for_each(|o| o.apply(&mut done).unwrap());
    assert_eq!(done.pages[0], after);
    // Another order of the same objects is a reorder.
    let mut swapped = prj.pages[0].clone();
    swapped.symbols.swap(0, 1);
    let ops = page_ops(&prj.pages[0], &swapped).unwrap();
    assert!(matches!(ops[..], [TypedOp::Reorder { .. }]), "{ops:?}");
    let mut done = prj.clone();
    ops.iter().for_each(|o| o.apply(&mut done).unwrap());
    assert_eq!(done.pages[0], swapped);
    // Ids that repeat cannot be told apart.
    let mut twins = prj.pages[0].clone();
    twins.symbols.push(twins.symbols[0].clone());
    assert!(page_ops(&prj.pages[0], &twins).is_none());
}

#[test]
fn ops_serialise_by_name_and_read_back() {
    // Pins the names: a log written by this version has to be read by later ones.
    let ops = [
        TypedOp::Create { at: Place { parent: 1, index: 2 }, object: Object::Text(Box::new(TextItem { id: 5, ..Default::default() })) },
        TypedOp::Delete { at: Place { parent: PROJECT, index: 0 }, object: Object::Page(Box::default()) },
        TypedOp::SetProp { object: 3, page: 1, prop: PropRef::SymbolPos, before: Value::Pos(p(1.0, 2.0)), after: Value::Pos(p(3.0, 4.0)) },
        TypedOp::Move { object: 3, from: Place { parent: 1, index: 0 }, to: Place { parent: 2, index: 0 } },
        TypedOp::Reorder { object: 3, parent: 1, from: 0, to: 2 },
        TypedOp::Update { object: 5, page: 1, before: Object::Text(Box::default()), after: Object::Text(Box::default()) },
        TypedOp::Device { tag: "-K1".into(), id: None, before: None, after: Some(Box::default()) },
        TypedOp::DeviceId { tag: "-K1".into(), before: None, after: Some(4) },
        TypedOp::RenameDevice { id: 4, before: "-K1".into(), after: "-K2".into() },
        TypedOp::PartRow { at: 0, before: None, after: Some(Box::default()) },
        TypedOp::SetField { before: std::sync::Arc::new(FieldValue::wire_colors(false)), after: std::sync::Arc::new(FieldValue::wire_colors(true)) },
        TypedOp::RenameSegment { id: 17, before: "A1".into(), after: "B1".into() },
    ];
    let names: Vec<String> = ops.iter().map(|o| serde_json::to_value(o).unwrap().as_object().unwrap().keys().next().unwrap().clone()).collect();
    assert_eq!(names, ["create", "delete", "set_prop", "move", "reorder", "update", "device", "device_id", "rename_device", "part_row", "set_field", "rename_segment"]);
    let json = serde_json::to_value(&ops[2]).unwrap();
    assert_eq!(json["set_prop"]["prop"], "symbol_pos");
    assert!(json["set_prop"]["before"].get("pos").is_some());
    for op in ops {
        let back: TypedOp = serde_json::from_value(serde_json::to_value(&op).unwrap()).unwrap();
        assert_eq!(back, op);
    }
    let op = Op::Typed(TypedOp::Reorder { object: 3, parent: 1, from: 0, to: 2 });
    assert_eq!(serde_json::from_str::<Op>(&serde_json::to_string(&op).unwrap()).unwrap(), op);
}

#[test]
fn a_page_with_ids_of_another_page_is_refused() {
    let mut prj = project(3);
    let before = prj.clone();
    let mut page = prj.pages[0].clone();
    page.id = 888_888;
    let create = TypedOp::Create { at: Place { parent: PROJECT, index: 0 }, object: Object::Page(Box::new(page)) };
    assert!(matches!(create.apply(&mut prj), Err(EngineError::Invalid(_))));
    assert_eq!(prj, before);
}

/// The projects the rename tests run over: the demo and every example, with their rows.
fn rename_projects() -> Vec<(String, Project)> {
    let mut all = vec![("demo".to_string(), openecraft_core::sample::demo_project())];
    all.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    all.into_iter()
        .map(|(name, mut prj)| {
            prj.normalize();
            (name, prj)
        })
        .collect()
}

/// A free name for the level `id` of `aspect`: the same level above, another last level.
fn free_name(prj: &Project, aspect: openecraft_core::model::structure::Aspect, id: &str) -> Option<String> {
    let new = match openecraft_core::model::structure::split_level(aspect, id) {
        Some((up, join, _)) => format!("{up}{join}ZQ9"),
        None => "ZQ9".to_string(),
    };
    prj.structures.segment(aspect, &new).is_none().then_some(new)
}

#[test]
fn the_inverse_of_a_segment_rename_restores_every_level_of_every_example_exactly() {
    let mut renamed = 0;
    let mut aspects = std::collections::BTreeSet::new();
    for (name, prj) in rename_projects() {
        for seg in &prj.structures.segments {
            let Some(new) = free_name(&prj, seg.aspect, &seg.identifier) else { continue };
            let op = TypedOp::RenameSegment { id: seg.id, before: seg.identifier.clone(), after: new.clone() };
            let mut work = prj.clone();
            op.apply(&mut work).unwrap_or_else(|e| panic!("{name}: {} -> {new}: {e}", seg.identifier));
            assert_ne!(work, prj, "{name}: {} -> {new} changed nothing", seg.identifier);
            // The row keeps its id and holds the new text; nothing else of the rows moved.
            assert_eq!(work.structures.segments.len(), prj.structures.segments.len());
            assert_eq!(work.structures.segments.iter().find(|s| s.id == seg.id).map(|s| s.identifier.as_str()), Some(new.as_str()));
            let after = work.clone();
            op.inverse().apply(&mut work).unwrap_or_else(|e| panic!("{name}: inverse of {} -> {new}: {e}", seg.identifier));
            assert!(work == prj, "{name}: inverse of {} -> {new}", seg.identifier);
            op.apply(&mut work).unwrap();
            assert!(work == after, "{name}: redo of {} -> {new}", seg.identifier);
            aspects.insert(seg.aspect);
            renamed += 1;
        }
    }
    assert!(renamed > 100 && aspects.len() >= 2, "{renamed} levels of {aspects:?}");
}

#[test]
fn a_segment_rename_with_the_devices_is_what_structure_rename_does() {
    use openecraft_core::structure::plan_rename;
    use openecraft_core::ops::rename_level as rename;
    for (name, prj) in rename_projects() {
        for seg in &prj.structures.segments {
            let Some(new) = free_name(&prj, seg.aspect, &seg.identifier) else { continue };
            let mut whole = prj.clone();
            if rename(&mut whole, seg.aspect, &seg.identifier, &new).is_err() {
                continue;
            }
            // One op for the structure, the rest for the devices: the same project.
            let plan = plan_rename(&prj, seg.aspect, &seg.identifier, &new).unwrap();
            let mut parts = prj.clone();
            TypedOp::RenameSegment { id: seg.id, before: seg.identifier.clone(), after: new.clone() }.apply(&mut parts).unwrap();
            openecraft_core::ops::rename_level_devices(&mut parts, seg.aspect, &seg.identifier, &new, &plan);
            assert!(parts == whole, "{name}: {} -> {new}", seg.identifier);
        }
    }
}

#[test]
fn a_segment_rename_refuses_what_it_cannot_undo_and_changes_nothing() {
    use openecraft_core::model::structure::{Aspect, Dt, WorkArea};
    let mut prj = openecraft_core::sample::demo_project();
    prj.pages[0].function = "A1.P2".into();
    prj.pages[1].function = "B7".into();
    prj.normalize();
    let row = |prj: &Project, id: &str| prj.structures.segment(Aspect::Function, id).map(|s| s.id).unwrap();
    let (a1, p2, b7) = (row(&prj, "A1"), row(&prj, "A1.P2"), row(&prj, "B7"));
    let op = |id: u64, before: &str, after: &str| TypedOp::RenameSegment { id, before: before.into(), after: after.into() };
    let refused = |prj: &Project, op: &TypedOp| {
        let mut work = prj.clone();
        let e = op.apply(&mut work).unwrap_err();
        assert_eq!(&work, prj, "{op:?} changed the project that it refused");
        e
    };
    // The row is not what the op expects, or there is none.
    assert!(matches!(refused(&prj, &op(a1, "B1", "C1")), EngineError::Stale(_)));
    assert_eq!(refused(&prj, &op(987_654, "A1", "C1")), EngineError::Missing(987_654));
    // A row of the new name exists, or one below it: that joins two levels (a merge).
    assert!(matches!(refused(&prj, &op(a1, "A1", "B7")), EngineError::Invalid(_)));
    assert!(matches!(refused(&prj, &op(p2, "A1.P2", "A1")), EngineError::Invalid(_)));
    assert!(matches!(refused(&prj, &op(a1, "A1", "A1")), EngineError::Invalid(_)));
    let mut below = prj.clone();
    below.pages[2].function = "NEW.X".into();
    below.normalize();
    assert!(matches!(refused(&below, &op(a1, "A1", "NEW")), EngineError::Invalid(_)));
    // A text without a row (a pattern of a work area) that is the new name.
    let mut pattern = prj.clone();
    pattern.structures.work_areas.push(WorkArea { name: "W".into(), filter: Dt { function: "ZQ".into(), ..Default::default() } });
    assert!(matches!(refused(&pattern, &op(a1, "A1", "ZQ")), EngineError::Invalid(_)));
    pattern.structures.work_areas[0].filter.function = "ZQ.5".into();
    assert!(matches!(refused(&pattern, &op(a1, "A1", "ZQ")), EngineError::Invalid(_)));
    pattern.structures.work_areas[0].filter.function = "ZQ*".into();
    let mut done = pattern.clone();
    op(a1, "A1", "ZQ").apply(&mut done).unwrap();
    op(a1, "A1", "ZQ").inverse().apply(&mut done).unwrap();
    assert!(done == pattern, "a pattern that is not under the new name stays");
    // Rows out of order cannot be put back exactly.
    let mut unsorted = prj.clone();
    unsorted.structures.segments.reverse();
    assert!(matches!(refused(&unsorted, &op(b7, "B7", "ZQ")), EngineError::Invalid(_)));
}

#[test]
fn a_level_can_move_below_itself_and_the_inverse_still_restores() {
    use openecraft_core::model::structure::{Aspect, Dt, WorkArea};
    let mut prj = openecraft_core::sample::demo_project();
    prj.pages[0].function = "A1".into();
    prj.pages[1].function = "A1.P2".into();
    prj.pages[2].function = "A1.P2.M".into();
    prj.structures.work_areas.push(WorkArea { name: "W".into(), filter: Dt { function: "A1".into(), location: "A1".into(), ..Default::default() } });
    prj.normalize();
    let id = prj.structures.segment(Aspect::Function, "A1").unwrap().id;
    for new in ["A1.Z", "A1.P2.Z", "A1.A1", "ZZ"] {
        let op = TypedOp::RenameSegment { id, before: "A1".into(), after: new.into() };
        let mut work = prj.clone();
        op.apply(&mut work).unwrap_or_else(|e| panic!("{new}: {e}"));
        assert_eq!(work.pages[0].function, new);
        assert_eq!(work.pages[1].function, format!("{new}.P2"));
        assert_eq!(work.structures.work_areas[0].filter.function, new);
        assert_eq!(work.structures.work_areas[0].filter.location, "A1", "an aspect of its own");
        op.inverse().apply(&mut work).unwrap_or_else(|e| panic!("inverse of {new}: {e}"));
        assert!(work == prj, "inverse of {new}");
    }
}

#[test]
fn the_inverse_restores_every_level_of_every_aspect_with_every_kind_of_holder() {
    use openecraft_core::model::preplanning::Segment;
    use openecraft_core::model::report_blocks::ReportBlock;
    use openecraft_core::model::structure::{Aspect, Dt, StructureBox, WorkArea};
    let mut prj = openecraft_core::sample::demo_project();
    let data = [("PRD", "A1.P2", "SITE", "CAB1", "S1", "U1-A3"), ("PRD.L2", "A1.P3.M", "SITE.N", "CAB1.L", "S1.2", "U1"), ("PRD", "B7.2.1", "", "FIELD", "", "")];
    for (pg, (ass, func, inst, loc, other, prod)) in prj.pages.iter_mut().zip(data) {
        (pg.assignment, pg.function, pg.installation, pg.location, pg.other, pg.product) = (ass.into(), func.into(), inst.into(), loc.into(), other.into(), prod.into());
        let structure = Dt { assignment: ass.into(), function: func.into(), installation: inst.into(), location: loc.into(), other: other.into(), product: prod.into(), ..Default::default() };
        pg.structure_boxes.push(StructureBox { id: 0, structure, ..Default::default() });
    }
    let ids: Vec<u64> = (0..3).map(|_| prj.new_id()).collect();
    prj.pages.iter_mut().zip(ids).for_each(|(pg, id)| pg.structure_boxes[0].id = id);
    prj.report_blocks.push(ReportBlock { name: "b".into(), function: "A1.P3.M".into(), location: "CAB1.L".into(), ..Default::default() });
    prj.preplanning.segments.push(Segment { id: 7, name: "s".into(), function: "A1".into(), location: "CAB1".into(), ..Default::default() });
    let pattern = Dt { assignment: "PRD".into(), function: "A1".into(), installation: "SITE".into(), location: "CAB1".into(), other: "S1".into(), product: "U1".into(), ..Default::default() };
    prj.structures.work_areas.push(WorkArea { name: "W".into(), filter: pattern });
    prj.normalize();
    let mut by_aspect = std::collections::BTreeSet::new();
    for seg in prj.structures.segments.clone() {
        let Some(new) = free_name(&prj, seg.aspect, &seg.identifier) else { continue };
        let op = TypedOp::RenameSegment { id: seg.id, before: seg.identifier.clone(), after: new.clone() };
        let mut work = prj.clone();
        op.apply(&mut work).unwrap_or_else(|e| panic!("{} -> {new}: {e}", seg.identifier));
        assert_ne!(work, prj);
        op.inverse().apply(&mut work).unwrap();
        assert!(work == prj, "{:?} {} -> {new}", seg.aspect, seg.identifier);
        by_aspect.insert(seg.aspect);
    }
    assert_eq!(by_aspect.len(), Aspect::ALL.len(), "every aspect: {by_aspect:?}");
    // The holders beside the pages follow.
    let id = prj.structures.segment(Aspect::Function, "A1").unwrap().id;
    let mut work = prj.clone();
    TypedOp::RenameSegment { id, before: "A1".into(), after: "C1".into() }.apply(&mut work).unwrap();
    assert_eq!((work.report_blocks[0].function.as_str(), work.preplanning.segments[0].function.as_str()), ("C1.P3.M", "C1"));
    assert_eq!((work.structures.work_areas[0].filter.function.as_str(), work.pages[0].structure_boxes[0].structure.function.as_str()), ("C1", "C1.P2"));
}

#[test]
fn whole_field_ops_leave_no_old_device_text_behind() {
    let before = openecraft_core::sample::demo_project();
    let mut after = before.clone();
    let tag = after.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.clone()).find(|t| after.names.contains_key(t.as_str())).unwrap();
    openecraft_core::ops::rename_device(&mut after, &tag, &format!("{tag}9"));
    let set = |pages: bool| {
        let (b, a) = if pages { (FieldValue::pages(before.pages.clone()), FieldValue::pages(after.pages.clone())) } else { (FieldValue::names(before.names.clone()), FieldValue::names(after.names.clone())) };
        TypedOp::SetField { before: std::sync::Arc::new(b), after: std::sync::Arc::new(a) }
    };
    let shows = |prj: &Project, tag: &str| prj.pages.iter().flat_map(|p| &p.symbols).any(|s| s.tag == tag);
    // The pages first and then the names, and the other way round, forward and back.
    for order in [[true, false], [false, true]] {
        let mut prj = before.clone();
        let ops: Vec<TypedOp> = order.iter().map(|p| set(*p)).collect();
        for op in &ops {
            op.apply(&mut prj).unwrap();
        }
        assert!(prj.refs_agree().0, "forward {order:?}");
        assert!(!shows(&prj, &tag) && shows(&prj, &format!("{tag}9")));
        for op in ops.iter().rev() {
            op.inverse().apply(&mut prj).unwrap();
        }
        assert!(prj.refs_agree().0, "back {order:?}");
        assert!(shows(&prj, &tag) && !shows(&prj, &format!("{tag}9")));
    }
}

#[test]
fn a_names_only_patch_or_field_op_decides_the_text_forward_and_back_and_loses_no_binding() {
    use openecraft_core::engine::{Op, Patch};
    let before = openecraft_core::sample::demo_project();
    let tag = before.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.clone()).find(|t| before.names.contains_key(t.as_str())).unwrap();
    let new = format!("{tag}9");
    let id = before.names[tag.as_str()];
    // Only the row is renamed: no page holds the new text.
    let mut after = before.clone();
    after.names.rename(&tag, &new);
    let bound = |prj: &Project, tag: &str| prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag && s.device.id() == Some(id)).count();
    let n = bound(&before, &tag);
    assert!(n > 0);
    let check = |prj: &Project, shows: &str, gone: &str, what: &str| {
        assert!(prj.refs_agree().0, "{what}");
        assert_eq!((bound(prj, shows), bound(prj, gone)), (n, 0), "{what}: the row decides the text and the binding stays");
    };
    // A patch of the names alone, forward and back.
    let patch = Patch::between(&before, &after).unwrap();
    let mut prj = before.clone();
    Op::Rebase(Box::new(patch.clone())).apply(&mut prj).unwrap();
    check(&prj, &new, &tag, "patch forward");
    Op::Rebase(Box::new(patch.inverse())).apply(&mut prj).unwrap();
    check(&prj, &tag, &new, "patch back");
    // A field op of the names alone, settled at the end of the step like the engine does.
    let op = TypedOp::SetField { before: std::sync::Arc::new(FieldValue::names(before.names.clone())), after: std::sync::Arc::new(FieldValue::names(after.names.clone())) };
    let mut prj = before.clone();
    op.apply(&mut prj).unwrap();
    assert_eq!(bound(&prj, &tag), n, "the op alone keeps the binding");
    prj.settle_device_refs();
    check(&prj, &new, &tag, "op forward");
    op.inverse().apply(&mut prj).unwrap();
    prj.settle_device_refs();
    check(&prj, &tag, &new, "op back");
}

#[test]
fn a_swap_of_two_tags_set_as_whole_fields_binds_by_the_new_names_forward_and_back() {
    let before = openecraft_core::sample::demo_project();
    let mut after = before.clone();
    openecraft_core::ops::rename_device(&mut after, "-K1", "-TMP");
    openecraft_core::ops::rename_device(&mut after, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut after, "-TMP", "-F1");
    let field = |b: FieldValue, a: FieldValue| TypedOp::SetField { before: std::sync::Arc::new(b), after: std::sync::Arc::new(a) };
    // The order of `engine::diff` where it sets the objects whole.
    let ops = [
        field(FieldValue::pages(before.pages.clone()), FieldValue::pages(after.pages.clone())),
        field(FieldValue::devices(before.devices.clone()), FieldValue::devices(after.devices.clone())),
        field(FieldValue::names(before.names.clone()), FieldValue::names(after.names.clone())),
    ];
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    let client = openecraft_core::engine::ClientId(1);
    let mut e = openecraft_core::engine::Engine::new(before.clone());
    e.apply(openecraft_core::engine::Txn::new(client, openecraft_core::engine::Origin::Editor, "swap", 1, ops.map(Op::Typed).to_vec())).unwrap();
    assert_eq!(tags(e.project()), tags(&after));
    e.undo(client, 2).unwrap();
    assert_eq!(tags(e.project()), tags(&before));
    e.redo(client, 3).unwrap();
    assert_eq!(tags(e.project()), tags(&after));
}

#[test]
fn a_names_only_chain_of_renames_keeps_every_binding_as_a_typed_field_or_patch_step() {
    use openecraft_core::engine::Patch;
    let before = openecraft_core::sample::demo_project();
    let (k1, f1) = (before.names["-K1"], before.names["-F1"]);
    // Only the rows move: -F1 to -F9, then -K1 to -F1; no page text is part of the step.
    let mut after = before.clone();
    after.names.rename("-F1", "-F9");
    after.names.rename("-K1", "-F1");
    let bound = |prj: &Project, id: u64| prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.device.id() == Some(id)).map(|s| (s.id, s.tag.clone())).collect::<Vec<_>>();
    let shows = |prj: &Project, id: u64, tag: &str| bound(prj, id).into_iter().map(|(s, _)| (s, tag.to_string())).collect::<Vec<_>>();
    let (on_k1, on_f1) = (shows(&before, k1, "-F1"), shows(&before, f1, "-F9"));
    assert!(!on_k1.is_empty() && !on_f1.is_empty());
    let field = |b: &Project, a: &Project| TypedOp::SetField { before: std::sync::Arc::new(FieldValue::names(b.names.clone())), after: std::sync::Arc::new(FieldValue::names(a.names.clone())) };
    let steps: [(&str, Vec<Op>); 3] = [
        ("typed", openecraft_core::engine::table_ops(&before, &after).into_iter().map(Op::Typed).collect()),
        ("field", vec![Op::Typed(field(&before, &after))]),
        ("patch", vec![Op::Rebase(Box::new(Patch::between(&before, &after).unwrap()))]),
    ];
    for (what, ops) in steps {
        let mut prj = before.clone();
        prj.apply_step(&ops).unwrap();
        // The row decides the text: each device keeps its symbols, which show its new tag.
        assert!(prj.refs_agree().0, "{what}");
        assert_eq!((bound(&prj, k1), bound(&prj, f1)), (on_k1.clone(), on_f1.clone()), "{what} forward");
        prj.apply_step(&ops.iter().rev().map(Op::inverse).collect::<Vec<_>>()).unwrap();
        assert_eq!((bound(&prj, k1), bound(&prj, f1)), (bound(&before, k1), bound(&before, f1)), "{what} back");
    }
}

#[test]
fn an_update_whose_id_is_held_twice_fails_and_puts_the_object_back() {
    let mut prj = project(3);
    let (pi, text) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.texts.first().map(|t| (i, t.clone()))).expect("a text");
    // A second page holds an object of the same id: the insert of the update cannot succeed.
    let other = (pi + 1) % prj.pages.len();
    prj.pages[other].symbols.push(SymbolInst { id: text.id, ..Default::default() });
    let before = prj.clone();
    let mut p = prj;
    let after = TextItem { text: "changed".into(), ..text.clone() };
    let op = TypedOp::Update { object: text.id, page: p.pages[pi].id, before: Object::Text(Box::new(text)), after: Object::Text(Box::new(after)) };
    assert!(op.apply(&mut p).is_err());
    assert_eq!(p, before);
}

#[test]
fn a_foreign_key_is_set_moved_and_taken_away() {
    let mut prj = Project::default();
    let op = |before, after| TypedOp::ForeignKey { system: "eplan".into(), foreign: "O17".into(), before, after };
    op(None, Some(5)).apply(&mut prj).unwrap();
    assert_eq!(prj.foreign_keys.object("eplan", "O17"), Some(5));
    assert!(matches!(op(None, Some(6)).apply(&mut prj), Err(EngineError::Stale(_))), "the key is at 5");
    op(Some(5), Some(6)).apply(&mut prj).unwrap();
    op(Some(6), Some(5)).inverse().apply(&mut prj).unwrap_err();
    op(Some(5), Some(6)).inverse().apply(&mut prj).unwrap();
    assert_eq!(prj.foreign_keys.foreign("eplan", 5), Some("O17"));
    // One key per object and system.
    let other = TypedOp::ForeignKey { system: "eplan".into(), foreign: "O18".into(), before: None, after: Some(5) };
    assert!(matches!(other.apply(&mut prj), Err(EngineError::Invalid(_))));
    op(Some(5), None).apply(&mut prj).unwrap();
    assert!(prj.foreign_keys.is_empty());
    let json = serde_json::to_string(&op(None, Some(1))).unwrap();
    assert_eq!(serde_json::from_str::<TypedOp>(&json).unwrap(), op(None, Some(1)));
}
