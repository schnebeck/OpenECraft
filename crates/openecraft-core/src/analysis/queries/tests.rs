use super::*;
use crate::analysis::Analysis;
use crate::field::{Node, Place, Segment, SegmentKind};

fn conns_of(prj: &Project) -> Vec<Connection> {
    let (nl, open) = (crate::netlist::Netlist::build(prj, true), crate::netlist::Netlist::build(prj, false));
    crate::netlist::connections(prj, &nl, &open)
}

fn all() -> Vec<(String, Project)> {
    let mut all = vec![("demo".to_string(), crate::sample::demo_project())];
    all.extend(crate::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    all
}

fn example(key: &str) -> Project {
    (crate::sample::EXAMPLES.iter().find(|e| e.key == key).unwrap().build)()
}

/// What the queries give for `prj`, against what the legacy functions give.
fn assert_same(q: &mut PanelQueries, prj: &Project, what: &str) {
    assert_queries(q, prj, what);
    assert_analysis(q, prj, what);
}

fn assert_queries(q: &mut PanelQueries, prj: &Project, what: &str) {
    let conns = conns_of(prj);
    q.sync(prj, &conns);
    let (wiring, open) = panel::virtual_wiring(prj, &conns);
    let (qw, qo) = q.wiring(prj, &conns);
    assert!(qw == wiring, "{what}: wiring");
    assert!(qo == open, "{what}: open wires");
    assert!(q.ends(prj, &conns) == Ends::new(prj, &conns), "{what}: ends");
    assert!(q.field(prj, &conns) == field::plan(prj, &conns), "{what}: field plan");
    assert!(q.changes(prj) == crate::revision::pending(prj), "{what}: revision changes");
    let weights: Vec<_> = prj.layout.enclosures.iter().map(|e| panel::enclosure_weight(prj, e)).collect();
    assert!(q.weights(prj) == weights, "{what}: weights");
}

/// The ducts as the analysis gives them, after the 3D routing changed the wires (slow).
fn assert_analysis(q: &mut PanelQueries, prj: &Project, what: &str) {
    let a = Analysis::build(prj);
    let contents = crate::routing3d::duct_contents(prj, &a.routing);
    assert!(q.duct_fill(prj, &a.wiring, &contents) == panel::duct_fill(prj, &a.wiring, &contents), "{what}: duct fill");
    assert!(a.duct_fill == panel::duct_fill(prj, &a.wiring, &contents), "{what}: analysis duct fill");
    assert!(a.ends == Ends::new(prj, &a.connections), "{what}: analysis ends");
}

#[test]
fn the_queries_give_what_the_legacy_functions_give() {
    for (key, prj) in all() {
        assert_same(&mut PanelQueries::default(), &prj, &key);
    }
}

#[test]
fn overfull_ducts_send_every_line_up_through_the_second_pass() {
    for key in ["cabinet_lineup", "electrical_room", "plant_buildings"] {
        let mut prj = example(key);
        prj.layout.duct_fill_limit = 0.001;
        let conns = conns_of(&prj);
        assert!(panel::virtual_wiring(&prj, &conns).0.iter().any(|_| true));
        let mut q = PanelQueries::default();
        assert_queries(&mut q, &prj, key);
        assert!(q.recomputed("rerouted") > 0, "{key}: the second pass ran");
    }
}

#[test]
fn a_field_network_is_planned_as_the_legacy_function_does() {
    let mut prj = crate::sample::demo_project();
    let node = |prj: &mut Project, name: &str, x: f32, z: f32| {
        let id = prj.new_id();
        prj.field.nodes.push(Node { id, name: name.into(), x, y: 0.0, z });
        id
    };
    let (cab, motor) = (node(&mut prj, "CAB", 0.0, 0.0), node(&mut prj, "M", 10.0, 2.0));
    let id = prj.new_id();
    prj.field.segments.push(Segment { id, name: "T1".into(), a: cab, b: motor, kind: SegmentKind::Tray, ..Default::default() });
    prj.field.places.push(Place { tag: "+CAB1".into(), node: cab, drop: 0.0, ..Default::default() });
    prj.field.places.push(Place { tag: "-M1".into(), node: motor, drop: 1.0, ..Default::default() });
    let mut q = PanelQueries::default();
    assert_queries(&mut q, &prj, "field");
    let conns = conns_of(&prj);
    assert!(q.field(&prj, &conns).cable("-W1").is_some_and(|c| c.routed()));
}

#[test]
fn an_edit_that_leaves_the_connections_and_symbols_alone_computes_nothing_again() {
    let mut prj = example("electrical_room");
    let mut q = PanelQueries::default();
    assert_queries(&mut q, &prj, "before");
    let names = ["wiring_of", "wiring", "ends", "field_plan", "pending", "placed"];
    let before = names.map(|n| q.recomputed(n));

    prj.pages[0].name.push_str(" (edited)");
    assert_queries(&mut q, &prj, "renamed page");
    assert_eq!(names.map(|n| q.recomputed(n)), before, "nothing computed again");

    // A symbol moved: its geometry is not an input of the wiring.
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    prj.pages[page].symbols[0].pos.x += 10.0;
    assert_queries(&mut q, &prj, "moved symbol");
    assert_eq!(names.map(|n| q.recomputed(n)), before, "nothing computed again");

    // A new object bumps `next_id` and nothing else the wiring reads.
    prj.new_id();
    assert_queries(&mut q, &prj, "new id");
    assert_eq!(names.map(|n| q.recomputed(n)), before, "nothing computed again");
}

#[test]
fn moving_an_item_runs_the_wiring_and_ducts_of_its_line_up_only() {
    let mut prj = example("building_services");
    let mut q = PanelQueries::default();
    let ducts_of = |q: &mut PanelQueries, prj: &Project| {
        assert_queries(q, prj, "ducts");
        let wiring = panel::virtual_wiring(prj, &conns_of(prj)).0;
        assert!(q.duct_fill(prj, &wiring, &[]) == panel::duct_fill(prj, &wiring, &[]));
        wiring
    };
    let routed = ducts_of(&mut q, &prj);
    let (wiring, ducts) = (q.recomputed("wiring_of"), q.recomputed("duct_fill"));
    assert!(wiring > 2 && ducts > 2, "{wiring} line-ups, {ducts} enclosures");

    let ei = routed[0].enclosure;
    let item = prj.layout.enclosures[ei].items.iter().position(|i| i.kind == ItemKind::Device).unwrap();
    prj.layout.enclosures[ei].items[item].x += 20.0;
    ducts_of(&mut q, &prj);
    let (moved_wiring, moved_ducts) = (q.recomputed("wiring_of") - wiring, q.recomputed("duct_fill") - ducts);
    assert!(moved_wiring >= 1, "the wiring of the enclosure runs again");
    assert_eq!(moved_wiring, 1, "{moved_wiring} of {wiring}: the wiring of its line-up only");
    assert!(moved_ducts <= 1, "{moved_ducts} of {ducts}: the ducts of its enclosure only");
}

#[test]
fn swapping_a_part_weighs_its_enclosure_again() {
    let mut prj = example("cabinet_lineup");
    let mut q = PanelQueries::default();
    assert_queries(&mut q, &prj, "before");
    let (ei, tag) = prj.layout.enclosures.iter().enumerate().find_map(|(ei, e)| e.items.iter().find(|i| i.kind == ItemKind::Device && prj.devices.get(&i.tag).is_some_and(|d| d.parts.len() == 1)).map(|i| (ei, i.tag.clone()))).unwrap();
    let before = q.weights(&prj)[ei].total();
    let runs = q.recomputed("enclosure_weight");

    prj.pages[0].name.push_str(" (edited)");
    assert_queries(&mut q, &prj, "renamed page");
    assert_eq!(q.recomputed("enclosure_weight"), runs, "nothing weighed again");

    let old = panel::part_by_number(&prj, &prj.devices[&tag].parts[0].number).map_or(0.0, |p| p.weight);
    prj.parts.push(crate::parts::Part { number: "HEAVY".into(), weight: old + 25.0, ..Default::default() });
    prj.devices.get_mut(&tag).unwrap().parts[0].number = "HEAVY".into();
    assert_queries(&mut q, &prj, "swapped part");
    assert!(q.recomputed("enclosure_weight") > runs, "weighed again");
    let after = q.weights(&prj)[ei].total();
    assert!((after - before - 25.0).abs() < 1e-3, "{before} kg, then {after} kg");
}

#[test]
fn a_released_revision_makes_the_changes_depend_on_the_pages() {
    let mut prj = example("engineering_workflow");
    let mut q = PanelQueries::default();
    assert_queries(&mut q, &prj, "workflow");
    assert!(!q.changes(&prj).is_empty());
    prj.pages[2].name.push('x');
    assert_queries(&mut q, &prj, "edited");
}

#[test]
fn changes_marked_since_a_draft_follow_the_pages_without_a_released_revision() {
    let mut prj = crate::sample::demo_project();
    crate::revision::create(&mut prj, "A", "2026-12-18", "ann", "first", false);
    let mut q = PanelQueries::default();
    assert_queries(&mut q, &prj, "released");
    // The release of A undone: no revision is released, the changes are marked since the draft A.
    prj.revisions[0].state = crate::revision::State::Draft;
    prj.revision_marking.since = "A".into();
    prj.pages[0].name.push('x');
    assert!(!crate::revision::pending(&prj).is_empty());
    assert_queries(&mut q, &prj, "since the draft");
}
