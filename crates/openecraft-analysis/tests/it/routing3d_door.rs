//! Cables and wires on the door: they are led there as in the cabinet.

use openecraft_core::analysis::Analysis;
use openecraft_core::geom::p;
use openecraft_core::model::connection::ConnectionKey;
use openecraft_core::model::line::Core;
use openecraft_core::model::routing3d::{ControlPoint, Joint, RouteControl, Surface};
use openecraft_core::model::{Cable, Project};
use openecraft_core::panel::{self, doors, Face, ItemKind, PanelItem};
use openecraft_core::parts::vec3::{dist, V3};
use openecraft_core::routing3d::{grid, manual, wire_key, RoutedItem};
use openecraft_core::sample::demo_project;

const CABLE: &str = "-W9";
/// Wires of the demo from a push button on the door to the cabinet.
const LEAD: &str = "-S3:14|-Q1:21";
const OTHER: &str = "-S3:13|-K1:13";

/// The demo with the connections between two of its devices in a cable.
fn with_cable(from: &str, to: &str) -> Project {
    let mut prj = demo_project();
    let an = Analysis::build(&prj);
    let tag = |p: openecraft_core::netlist::PinRef| prj.pages[p.page].symbols[p.sym].tag.to_string();
    let pin = |p: openecraft_core::netlist::PinRef| (prj.pages[p.page].symbols[p.sym].id, p.pin);
    let keys: Vec<ConnectionKey> = an.connections.iter().filter(|c| [tag(c.a), tag(c.b)] == [from, to] || [tag(c.b), tag(c.a)] == [from, to]).map(|c| ConnectionKey::new(pin(c.a), pin(c.b))).collect();
    assert!(!keys.is_empty(), "no connection {from} – {to}");
    let names = ["BN", "BU", "BK", "GY"];
    let core_rows = keys.into_iter().zip(names).enumerate().map(|(n, (key, name))| Core { id: 987_001 + n as u64, name: name.into(), connection: Some(key), ..Default::default() }).collect();
    prj.cables.push(Cable { id: 987_000, tag: CABLE.into(), cores: names.join(" "), cross_section: "0.75 mm²".into(), core_rows, ..Default::default() });
    prj
}

fn door(prj: &Project, x: f32, y: f32) -> ControlPoint {
    ControlPoint { enclosure: prj.layout.enclosures[0].id, at: [x, y, 0.0], on: Some(Surface::Face(Face::Door)), ..Default::default() }
}

fn lay(prj: &mut Project, key: &str, points: Vec<ControlPoint>) -> Analysis {
    let an = Analysis::build(prj);
    manual::lay(prj, &an.routing, key, points, false).unwrap();
    Analysis::build(prj)
}

fn way(prj: &Project, it: &RoutedItem) -> Vec<V3> {
    it.ways(&prj.layout, &panel::positions(&prj.layout)).into_iter().flat_map(|w| w.points).collect()
}

/// What of its way lies on the door.
fn on_door(prj: &Project, it: &RoutedItem) -> Vec<V3> {
    it.ways(&prj.layout, &panel::positions(&prj.layout)).into_iter().filter(|w| w.door.is_some()).flat_map(|w| w.points).collect()
}

fn off(way: &[V3], q: V3) -> f32 {
    way.windows(2).map(|s| grid::dist_to_segment(q, s[0], s[1])).fold(f32::INFINITY, f32::min)
}

fn passes_its_points(prj: &Project, it: &RoutedItem, count: usize) {
    assert!(it.control_error.is_none() && it.missed.is_empty(), "{:?}", it.control_error);
    assert_eq!(it.controls.len(), count);
    let way = way(prj, it);
    // (Seen from the front: how deep it lies on the door the points do not say.)
    let flat = |q: &V3| [q[0], q[1], 0.0];
    let seen: Vec<V3> = way.iter().map(flat).collect();
    assert!(it.controls.iter().all(|q| off(&seen, flat(q)) < 0.6), "{:?} {way:?}", it.controls);
}

fn duct(prj: &Project, of: impl Fn(&PanelItem) -> bool) -> &PanelItem {
    prj.layout.enclosures[0].items.iter().find(|i| i.kind == ItemKind::Duct && i.face == Face::Door && of(i)).unwrap()
}

#[test]
fn a_cable_runs_along_the_door_and_over_its_hinge() {
    let prj = with_cable("-K1", "-P1");
    let an = Analysis::build(&prj);
    let it = an.routing.item(CABLE).unwrap();
    assert!(it.routed(), "{:?}", it.status);
    let e = &prj.layout.enclosures[0];
    let along = on_door(&prj, it);
    let device = e.items.iter().find(|i| i.tag == "-P1").unwrap();
    let ends = it.whole_ends(&prj.layout, &panel::positions(&prj.layout)).unwrap();
    let at = usize::from(it.ends[1].tag == "-P1");
    assert!((device.x - 5.0..=device.x + device.w + 5.0).contains(&ends[at][0]), "it ends at the device: {ends:?}");
    // From the hinge on it runs in the cabinet, and nowhere through its air to the device.
    assert!(along.len() > 2 && along.iter().any(|q| q[0] <= panel::HINGE_RADIUS + 0.1), "{along:?}");
    let inside = if at == 1 { it.points[it.points.len() - 1] } else { it.points[0] };
    assert!(inside[0] < e.width / 4.0, "behind the hinge: {inside:?}");
    assert!(it.length > grid::length(&it.points) + grid::length(&along), "with its way there");
    // It fills the cable ducts there as the wires do.
    let fill = |an: &Analysis| an.duct_fill.iter().filter(|f| e.item(f.duct).is_some_and(|i| i.face == Face::Door)).map(|f| f.percent).fold(0.0, f32::max);
    let runs = openecraft_core::routing3d::duct_contents(&prj, &an.routing);
    assert!(runs.iter().any(|r| r.runs.iter().any(|r| e.item(r.duct).is_some_and(|d| d.face == Face::Door))));
    assert!(fill(&an) > 0.0);
}

#[test]
fn a_cable_and_a_wire_are_led_through_points_on_the_door() {
    for key in [CABLE, LEAD] {
        let mut prj = with_cable("-K1", "-P1");
        let points = [door(&prj, 120.0, 520.0), door(&prj, 300.0, 600.0)];
        let last = Analysis::build(&prj).routing.item(key).unwrap().ends[1].tag == "-P1";
        let points = if last { points.to_vec() } else { vec![points[1], points[0]] };
        let an = lay(&mut prj, key, points);
        let it = an.routing.item(key).unwrap();
        passes_its_points(&prj, it, 2);
        // One more where it runs between them goes there, on the door.
        let at = manual::shown_at(&prj, &door(&prj, 120.0, 560.0), 0.0).unwrap();
        let n = manual::insert_near(&mut prj, &an.routing, key, at).unwrap();
        let c = manual::control(&prj.layout, key).unwrap();
        assert!(n == 1 && c.points.len() == 3 && c.points[1].on_door(), "{key}: {n} {:?}", c.points);
        let an = Analysis::build(&prj);
        passes_its_points(&prj, an.routing.item(key).unwrap(), 3);
        // Moved it stays on the door.
        manual::insert_near(&mut prj, &an.routing, key, at).unwrap();
        openecraft_core::routing3d::move_control(&mut prj, key, 1, [200.0, 400.0, at[2]]).unwrap();
        assert!(manual::control(&prj.layout, key).unwrap().points[1].on_door());
    }
}

#[test]
fn the_way_between_two_points_on_the_door_does_not_turn_back() {
    use openecraft_core::panel::{DoorStep, Face, ItemKind};
    let mut e = demo_project().layout.enclosures[0].clone();
    // A cable duct along the door.
    let mut duct = e.items.iter().find(|i| i.kind == ItemKind::Duct && i.w > i.h).unwrap().clone();
    (duct.id, duct.face, duct.x, duct.y) = (9999, Face::Door, 100.0, 380.0);
    e.items.push(duct);
    let p = openecraft_core::geom::p;
    let hand: &[(f32, f32, bool)] = &[(300.0, 600.0, false), (300.0, 640.0, false), (200.0, 500.0, false)];
    // Straight back from the first one, and from one the automatic routing comes to.
    let back: &[(f32, f32, bool)] = &[(300.0, 160.0, false), (300.0, 500.0, false)];
    let auto: &[(f32, f32, bool)] = &[(150.0, 600.0, false), (300.0, 600.0, true), (300.0, 300.0, false)];
    for through in [hand, back, auto] {
        let steps: Vec<DoorStep> = through.iter().map(|&(x, y, auto)| DoorStep { to: p(x, y), slant: false, auto }).collect();
        let r = panel::route_door_through(&e, p(400.0, 200.0), false, &steps);
        for w in r.points.windows(3) {
            let (a, b) = ((w[1].x - w[0].x, w[1].y - w[0].y), (w[2].x - w[1].x, w[2].y - w[1].y));
            assert!(a.0 * b.0 + a.1 * b.1 > -0.1, "{:?}", r.points);
        }
    }
}

#[test]
fn a_stretch_on_the_door_is_handed_to_the_automatic_routing() {
    for key in [LEAD, CABLE] {
        let mut prj = with_cable("-K1", "-P1");
        let points = vec![door(&prj, 300.0, 560.0), door(&prj, 120.0, 560.0)];
        let last = Analysis::build(&prj).routing.item(key).unwrap().ends[1].tag == "-P1";
        let an = lay(&mut prj, key, if last { points.into_iter().rev().collect() } else { points });
        assert!(manual::asked_ways(&prj.layout, an.routing.item(key).unwrap()).is_empty());
        manual::set_auto(&mut prj, &an.routing, key, 1, true).unwrap();
        let an = Analysis::build(&prj);
        let it = an.routing.item(key).unwrap();
        passes_its_points(&prj, it, 2);
        // It is marked where it lies on the door, from the one point to the other.
        let asked = manual::asked_ways(&prj.layout, it);
        assert!(asked.len() == 1 && asked[0].door == Some((0, 0)), "{key}: {asked:?}");
        let x = asked[0].points.iter().map(|q| q[0]);
        assert!(x.clone().fold(f32::INFINITY, f32::min) < 121.0 && x.fold(0.0, f32::max) > 299.0, "{key}: {asked:?}");
    }
}

#[test]
fn what_follows_on_the_door_runs_beside_it() {
    for (leader, key) in [(LEAD, OTHER), (LEAD, CABLE), (CABLE, OTHER)] {
        let mut prj = with_cable("-K1", "-P1");
        let points = vec![door(&prj, 300.0, 560.0), door(&prj, 120.0, 560.0)];
        let last = Analysis::build(&prj).routing.item(leader).unwrap().ends[1].tag == "-P1";
        let an = lay(&mut prj, leader, if last { points.into_iter().rev().collect() } else { points });
        manual::follow(&mut prj, &an.routing, &an.wiring, key, leader).unwrap();
        let an = Analysis::build(&prj);
        let [a, b] = [leader, key].map(|k| an.routing.item(k).unwrap());
        let middle = manual::shown_at(&prj, &door(&prj, 200.0, 560.0), 0.0).unwrap();
        let level = |it: &RoutedItem| on_door(&prj, it).windows(2).filter(|s| (s[0][1] - s[1][1]).abs() < 0.1 && s[0][0].min(s[1][0]) < 200.0 && s[0][0].max(s[1][0]) > 200.0).map(|s| s[0][1]).min_by(|a, b| (a - middle[1]).abs().total_cmp(&(b - middle[1]).abs())).unwrap();
        let apart = (level(a) - level(b)).abs();
        let touch = (a.diameter + b.diameter) / 2.0;
        assert!(apart > touch - 0.1 && apart < touch + 12.0, "{key} beside {leader}: {apart} mm, {touch}");
        // Let go it keeps its way on the door as points of its own.
        assert!(manual::settle(&mut prj, &an.routing, key));
        let c = manual::control(&prj.layout, key).unwrap();
        assert!(c.follow.is_none() && c.points.iter().filter(|p| p.on_door()).count() >= 2, "{key}: {:?}", c.points);
    }
}

#[test]
fn a_cable_is_stripped_on_the_door() {
    let mut prj = with_cable("-K1", "-P1");
    let an = Analysis::build(&prj);
    let end = usize::from(an.routing.item(CABLE).unwrap().ends[1].tag == "-P1");
    let mark = door(&prj, 300.0, 400.0);
    manual::strip(&mut prj, &an.routing, CABLE, end, Some(mark)).unwrap();
    let an = Analysis::build(&prj);
    let e = &prj.layout.enclosures[0];
    let cores: Vec<&RoutedItem> = an.routing.items.iter().filter(|i| i.core.is_some()).collect();
    assert_eq!(cores.len(), 2);
    let from = manual::shown_at(&prj, &mark, 0.0).unwrap();
    for c in &cores {
        assert!(c.routed() && c.points.iter().all(|q| q[2] > e.depth / 2.0), "on the door: {:?}", c.points);
        assert!(dist([c.points[0][0], c.points[0][1], 0.0], [from[0], from[1], 0.0]) < 10.0, "{:?}", c.points);
    }
    assert!(an.routing.item(CABLE).unwrap().stripped[end] > 0.0);
    // Its cores are nearest to that end of it.
    assert_eq!(manual::end_near(&prj, an.routing.item(CABLE).unwrap(), from), end);
}

#[test]
fn a_slot_of_a_duct_on_the_door_goes_along_with_its_device_and_the_duct() {
    let mut prj = with_cable("-K1", "-P1");
    let d = duct(&prj, |d| d.w > d.h && d.y > 250.0).clone();
    let e = prj.layout.enclosures[0].clone();
    let step = panel::duct_fingers(d.w).1;
    let slot = manual::in_door_duct(&e, &d, 0, 300.0);
    // At the wall it is caught by the slot and leaves it by no grid.
    let near = manual::shown_at(&prj, &door(&prj, slot.at[0] + 1.0, slot.at[1] + 1.5), 0.0).unwrap();
    assert_eq!(manual::door_point(&prj, 0, near), slot);
    // The arrow keys move it from slot to slot and across to the other wall.
    let next = manual::nudged(&prj, &slot, [1.0, 0.0]);
    assert!((next.at[0] - slot.at[0] - step).abs() < 0.1 && next.at[1] == slot.at[1], "{next:?}");
    assert_eq!(manual::nudged(&prj, &slot, [0.0, 1.0]).at, [slot.at[0], d.y + d.h, 0.0]);
    let an = lay(&mut prj, CABLE, vec![slot]);
    let at = |prj: &Project| manual::control(&prj.layout, CABLE).unwrap().points[0].at;
    let before = manual::Before::of(&prj, 0).unwrap();
    let shift = |prj: &mut Project, id: u64, x: f32, y: f32| {
        let i = prj.layout.enclosures[0].items.iter_mut().find(|i| i.id == id).unwrap();
        (i.x, i.y) = (i.x + x, i.y + y);
    };
    let device = e.items.iter().find(|i| i.tag == "-P1").unwrap().id;
    shift(&mut prj, device, -3.0 * step, 0.0);
    manual::go_along(&mut prj, &an.routing, &before);
    assert!((at(&prj)[0] - slot.at[0] + 3.0 * step).abs() < 0.1 && at(&prj)[1] == slot.at[1], "{:?} {:?}", slot.at, at(&prj));
    let before = manual::Before::of(&prj, 0).unwrap();
    let was = at(&prj);
    shift(&mut prj, d.id, 0.0, 12.0);
    manual::go_along(&mut prj, &an.routing, &before);
    assert!((at(&prj)[1] - was[1] - 12.0).abs() < 0.1 && at(&prj)[0] == was[0], "{was:?} {:?}", at(&prj));
}

#[test]
fn a_cable_between_two_devices_on_a_leaf_stays_on_it() {
    let mut prj = with_cable("-S2", "-S3");
    let an = Analysis::build(&prj);
    let it = an.routing.item(CABLE).unwrap();
    let e = prj.layout.enclosures[0].clone();
    assert!(it.routed() && it.points.iter().all(|q| q[2] > e.depth / 2.0), "{:?}", it.points);
    let point = door(&prj, 220.0, 400.0);
    let an = lay(&mut prj, CABLE, vec![point]);
    passes_its_points(&prj, an.routing.item(CABLE).unwrap(), 1);
    // The wire does too, and takes points where it runs.
    let mut prj = demo_project();
    let an = Analysis::build(&prj);
    let w = an.wiring.iter().find(|w| w.on_door()).unwrap();
    let key = openecraft_core::routing3d::wire_key(w);
    let line = way(&prj, an.routing.item(&key).unwrap());
    let q = line[line.len() / 2];
    manual::insert_near(&mut prj, &an.routing, &key, q).unwrap();
    let an = Analysis::build(&prj);
    passes_its_points(&prj, an.routing.item(&key).unwrap(), 1);
}

/// Over a double door each leaf has its own hinge.
#[test]
fn a_cable_crosses_the_hinge_of_the_leaf_its_device_is_on() {
    let mut prj = with_cable("-K1", "-P1");
    let e = &mut prj.layout.enclosures[0];
    let half = e.width / 2.0;
    e.door_leaves = vec![panel::DoorLeaf { x: 0.0, w: half, hinge: panel::DoorHinge::Left }, panel::DoorLeaf { x: half, w: half, hinge: panel::DoorHinge::Right }];
    let device = e.items.iter().find(|i| i.tag == "-P1").unwrap();
    assert_eq!(doors::leaf_of(e, device), 1);
    let width = e.width;
    let an = Analysis::build(&prj);
    let it = an.routing.item(CABLE).unwrap();
    let along = on_door(&prj, it);
    assert!(it.routed() && along.iter().all(|q| q[0] > half) && along.iter().any(|q| q[0] > width - panel::HINGE_RADIUS - 0.1), "{along:?}");
    // A point on the other leaf leads it nowhere.
    let point = door(&prj, 100.0, 500.0);
    let an = lay(&mut prj, CABLE, vec![point]);
    assert_eq!(an.routing.item(CABLE).unwrap().missed, vec![0]);
}

#[test]
fn a_wire_and_a_cable_between_two_leaves_run_through_the_cabinet() {
    let plain = demo_project();
    let an = Analysis::build(&plain);
    let w = an.wiring.iter().find(|w| w.on_door()).unwrap();
    let middle = |id: u64| plain.layout.enclosures[0].item(id).unwrap().center().x;
    let between = (middle(w.items.0) + middle(w.items.1)) / 2.0;
    let tag = |id: u64| plain.layout.enclosures[0].item(id).unwrap().tag.to_string();
    let (key, tags) = (openecraft_core::routing3d::wire_key(w), (tag(w.items.0), tag(w.items.1)));
    for (mut prj, key) in [(plain.clone(), key.as_str()), (with_cable(&tags.0, &tags.1), CABLE)] {
        let e = &mut prj.layout.enclosures[0];
        let width = e.width;
        e.door_leaves = vec![panel::DoorLeaf { x: 0.0, w: between, hinge: panel::DoorHinge::Left }, panel::DoorLeaf { x: between, w: width - between, hinge: panel::DoorHinge::Right }];
        let an = Analysis::build(&prj);
        let it = an.routing.item(key).unwrap();
        let ways = it.ways(&prj.layout, &panel::positions(&prj.layout));
        let leaves: Vec<usize> = ways.iter().filter_map(|w| w.door.map(|d| d.1)).collect();
        assert!(it.routed() && !it.points.is_empty(), "{key}: {:?}", it.status);
        assert!(leaves.len() == 2 && leaves[0] != leaves[1], "{key}: {ways:?}");
        for w in &ways {
            let Some((_, leaf)) = w.door else { continue };
            assert!(w.points.iter().all(|q| (q[0] < between) == (leaf == 0)), "{key}: {ways:?}");
        }
        assert!(it.length > width, "{key}: {}", it.length);
    }
}

/// Where every short way is too tight for its bends the long one is told too.
#[test]
fn a_long_way_round_beside_the_hinge_is_told() {
    let mut prj = with_cable("-K1", "-P1");
    prj.layout.enclosures[0].depth = 400.0;
    let cable = prj.cables.iter_mut().find(|c| c.tag == CABLE).unwrap();
    (cable.cores, cable.cross_section) = ("BN BU".into(), "1 mm²".into());
    let side = |x: f32| ControlPoint { on: Some(Surface::Face(Face::Left)), ..door(&prj, x, 668.0) };
    let (points, last) = ([side(80.0), side(376.0), door(&prj, 30.0, 668.0)], Analysis::build(&prj).routing.item(CABLE).unwrap().ends[1].tag == "-P1");
    let laid = |mut points: Vec<ControlPoint>| {
        if !last {
            points.reverse();
        }
        let it = lay(&mut prj.clone(), CABLE, points).routing.item(CABLE).unwrap().clone();
        (it.length, it.control_error.unwrap_or_default())
    };
    let (short, none) = laid(vec![points[0], points[2]]);
    let (long, told) = laid(points.to_vec());
    assert!(none.is_empty(), "{none}");
    assert!(long > short + 200.0 && told.contains("goes a long way round"), "{short} {long} {told}");
}

/// The third wire of the demo from a push button on the door to the cabinet.
const THIRD: &str = "-K1:83|-S4:13";

fn beside(prj: &mut Project, key: &str, leader: &str, ends: [(f32, f32); 2]) {
    let an = Analysis::build(prj);
    let ends = ends.map(|(x, y)| door(prj, x, y));
    manual::follow_between(prj, &an.routing, &an.wiring, key, leader, ends).unwrap();
}

/// The last stretch on the door, over the hinge, is laid through the cable ducts there where it
/// is automatic: after control points and after the route it runs beside.
#[test]
fn an_automatic_stretch_over_the_hinge_takes_the_ducts_on_the_door() {
    let level = 295.0;
    let in_duct = |prj: &Project, key: &str| {
        let an = Analysis::build(prj);
        on_door(prj, an.routing.item(key).unwrap()).windows(2).any(|s| s.iter().all(|q| (q[1] - level).abs() < 13.0) && (s[0][0] - s[1][0]).abs() > 80.0 && s[0][0].max(s[1][0]) < 230.0)
    };
    for key in [LEAD, CABLE] {
        let mut prj = with_cable("-K1", "-P1");
        assert!(duct(&prj, |d| d.w > 400.0 && d.y < level && d.y + d.h > level).x < 200.0);
        let last = Analysis::build(&prj).routing.item(key).unwrap().ends[1].tag == "-P1";
        let points = vec![door(&prj, 300.0, 420.0), door(&prj, 200.0, 420.0)];
        let an = lay(&mut prj, key, if last { points.into_iter().rev().collect() } else { points });
        assert!(!in_duct(&prj, key), "{key}");
        manual::set_auto(&mut prj, &an.routing, key, if last { 0 } else { 2 }, true).unwrap();
        assert!(in_duct(&prj, key), "{key}");
    }
    let mut prj = demo_project();
    let points = vec![door(&prj, 300.0, 420.0), door(&prj, 120.0, 420.0)];
    lay(&mut prj, LEAD, points);
    beside(&mut prj, OTHER, LEAD, [(290.0, 420.0), (200.0, 420.0)]);
    assert!(!in_duct(&prj, OTHER));
    let an = Analysis::build(&prj);
    manual::set_auto(&mut prj, &an.routing, OTHER, 2, true).unwrap();
    assert!(in_duct(&prj, OTHER));
}

/// One that follows a cable, too, is laid again after the wires beside the wire it follows: on a
/// lane none of them has.
#[test]
fn wires_beside_the_same_wire_on_the_door_keep_lanes_of_their_own() {
    let mut prj = with_cable("-K1", "-P1");
    let points = vec![door(&prj, 300.0, 420.0), door(&prj, 120.0, 420.0)];
    lay(&mut prj, LEAD, points);
    let points = vec![door(&prj, 120.0, 520.0), door(&prj, 400.0, 520.0)];
    lay(&mut prj, CABLE, points);
    beside(&mut prj, THIRD, LEAD, [(290.0, 420.0), (130.0, 420.0)]);
    beside(&mut prj, OTHER, LEAD, [(290.0, 420.0), (220.0, 420.0)]);
    beside(&mut prj, OTHER, CABLE, [(200.0, 520.0), (140.0, 520.0)]);
    let an = Analysis::build(&prj);
    let level = |key: &str| {
        let way = on_door(&prj, an.routing.item(key).unwrap());
        way.windows(2).filter(|s| (s[0][1] - s[1][1]).abs() < 0.1 && s[0][0].min(s[1][0]) < 250.0 && s[0][0].max(s[1][0]) > 250.0).map(|s| s[0][1]).min_by(|a, b| (a - 420.0).abs().total_cmp(&(b - 420.0).abs())).unwrap()
    };
    let levels = [LEAD, THIRD, OTHER].map(level);
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        assert!((levels[a] - levels[b]).abs() > 2.0 && (levels[a] - levels[b]).abs() < 20.0, "{levels:?}");
    }
}

/// Beside one on the door and beside another one over the hinge: the ducts of that one.
#[test]
fn a_wire_takes_the_ducts_of_the_route_it_follows_into_the_cabinet() {
    let mut prj = demo_project();
    let joint = |x: f32, joint: Joint| ControlPoint { joint: Some(joint), ..door(&prj, x, 295.0) };
    let points = vec![joint(280.0, Joint::From), joint(220.0, Joint::To), joint(120.0, Joint::From)];
    prj.layout.controls.push(RouteControl { key: OTHER.into(), points, follow: Some(LEAD.into()), further: vec![THIRD.into()], ..Default::default() });
    let conns = Analysis::build(&prj).connections;
    let panel::Wired { mut routed, mut ends, .. } = panel::wire_connections(&prj, &conns);
    let at = |routed: &[panel::RoutedWire], key: &str| routed.iter().position(|w| wire_key(w) == key).unwrap();
    let (other, third) = (at(&routed, OTHER), at(&routed, THIRD));
    // From the left to the right, a little nearer to the duct below than to the one above.
    let ducts = || prj.layout.enclosures[0].items.iter().filter(|i| i.kind == ItemKind::Duct && i.face == Face::Plate);
    let mut across: Vec<&PanelItem> = ducts().filter(|d| d.w > d.h).collect();
    across.sort_by(|a, b| a.y.total_cmp(&b.y));
    let (below, above) = (across[1], across[2]);
    let y = (below.y + above.y) / 2.0 - 20.0;
    let mut sides: Vec<&PanelItem> = ducts().filter(|d| d.h > d.w).collect();
    sides.sort_by(|a, b| a.x.total_cmp(&b.x));
    ends[other] = (panel::WireEnd::at(p(sides[0].x + 20.0, y)), panel::WireEnd::at(p(sides[1].x + 20.0, y)));
    let mut takes = |duct: u64| {
        routed[third].route.runs = vec![panel::DuctRun { duct, from: 0.0, to: 1000.0 }];
        manual::follow_ducts(&prj, &mut routed, &ends);
        routed[other].route.runs.iter().any(|r| r.duct == duct)
    };
    assert!(takes(below.id) && takes(above.id));
}
