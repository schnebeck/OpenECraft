use super::*;
use crate::model::panel::{MountingPlane, PanelItem};

/// The route it follows all its way.
fn leader(h: &Hand) -> Option<&str> {
    h.beside.first().map(|f| f.leader.as_str())
}

fn point(x: f32, slant: bool) -> ControlPoint {
    ControlPoint { enclosure: 1, at: [x, 0.0, 0.0], on: Some(Surface::Face(Face::Plate)), slant, ..Default::default() }
}

fn led(key: &str, xs: &[f32], follow: Option<&str>) -> RouteControl {
    RouteControl { key: key.into(), points: xs.iter().map(|x| point(*x, false)).collect(), follow: follow.map(Into::into), ..Default::default() }
}

fn layout(controls: Vec<RouteControl>) -> Layout {
    Layout { controls, ..Default::default() }
}

fn xs(h: &Hand) -> Vec<f32> {
    h.points.iter().map(|p| p.at[0]).collect()
}

/// A cabinet 600 x 800 x 250 with a cable duct 40 x 60 across its plate at y 300.
fn cabinet() -> Project {
    let mut prj = Project::default();
    let e = panel::new_enclosure(&mut prj, panel::ENCLOSURE_PART, "+CAB1");
    prj.layout.enclosures.push(e);
    let id = prj.new_id();
    prj.layout.enclosures[0].items.push(PanelItem { id, kind: ItemKind::Duct, face: Face::Plate, x: 20.0, y: 300.0, w: 400.0, h: 40.0, d: 60.0, ..Default::default() });
    prj
}

#[test]
fn the_first_follower_takes_over_the_points_of_a_route_that_is_gone() {
    let l = layout(vec![led("-A", &[1.0, 2.0], None), led("-B", &[9.0], Some("-A")), led("-C", &[], Some("-A")), led("-D", &[], Some("-C"))]);
    let all = hands(&l, &|_| true);
    assert_eq!((leader(&all["-B"]), leader(&all["-C"]), leader(&all["-D"])), (Some("-A"), Some("-A"), Some("-C")));
    // -A is deleted: its points lead -B, the others follow -B.
    let left = hands(&l, &|k| k != "-A");
    assert_eq!((xs(&left["-B"]), left["-B"].inherited, leader(&left["-B"])), (vec![1.0, 2.0], true, None));
    assert_eq!((leader(&left["-C"]), leader(&left["-D"])), (Some("-B"), Some("-C")));
    // With no points of -A left: those -B kept for it.
    let l = layout(vec![led("-B", &[9.0], Some("-A"))]);
    assert_eq!(xs(&hands(&l, &|k| k != "-A")["-B"]), vec![9.0]);
    // -C gone in the middle: -D follows the one -C followed.
    let l = layout(vec![led("-A", &[1.0], None), led("-C", &[], Some("-A")), led("-D", &[], Some("-C"))]);
    assert_eq!(hands(&l, &|k| k != "-C")["-D"].beside.first().map(|f| f.leader.as_str()), Some("-A"));
}

#[test]
fn routes_that_follow_each_other_in_a_circle_are_led_by_their_own_points() {
    let l = layout(vec![led("-A", &[1.0], Some("-B")), led("-B", &[2.0], Some("-A"))]);
    let h = hands(&l, &|_| true);
    // One of them is let go, the other one still follows it.
    let free: Vec<&String> = h.iter().filter(|(_, h)| h.beside.is_empty()).map(|(k, _)| k).collect();
    assert_eq!(free.len(), 1, "{h:?}");
}

#[test]
fn routes_are_laid_after_the_one_they_follow() {
    let l = layout(vec![led("-A", &[1.0], None), led("-B", &[], Some("-C")), led("-C", &[], Some("-A"))]);
    let h = hands(&l, &|_| true);
    let keys = ["-X", "-B", "-Y", "-C", "-A"];
    assert_eq!(order(&keys, &h).into_iter().map(|i| keys[i]).collect::<Vec<_>>(), ["-A", "-C", "-B", "-X", "-Y"]);
    // Nothing by hand: as given.
    assert_eq!(order(&keys, &BTreeMap::new()), [0, 1, 2, 3, 4]);
    // Points free in space alone are led as they always were.
    let free = RouteControl { key: "-A".into(), points: vec![ControlPoint::default()], ..Default::default() };
    assert_eq!(by_hand(&hands(&layout(vec![free]), &|_| true)).count(), 0);
}

#[test]
fn a_point_lies_in_front_of_what_is_there() {
    let mut prj = cabinet();
    let id = prj.new_id();
    prj.layout.enclosures[0].items.push(PanelItem { id, kind: ItemKind::Device, face: Face::Plate, x: 100.0, y: 100.0, w: 50.0, h: 80.0, z: 7.5, d: 90.0, ..Default::default() });
    let e = &prj.layout.enclosures[0];
    let depth = |x: f32, y: f32| rest_depth(e, Face::Plate, x, y, 2.0, 5.0);
    assert_eq!(depth(300.0, 500.0), 3.0);
    assert_eq!(depth(120.0, 140.0), 97.5 + 5.0 + 3.0);
    // On the floor of the cable duct (its base is 2 mm thick).
    assert_eq!(depth(200.0, 320.0), 2.0 + 3.0);
}

#[test]
fn a_point_goes_with_the_duct_and_is_gone_with_it() {
    let mut prj = cabinet();
    let duct = prj.layout.enclosures[0].items[0].id;
    let p = face_marker(&prj, 0, Face::Plate, [200.0, 303.0], 6.0);
    assert_eq!(p.on, Some(Surface::Duct(duct, 0)));
    let before = shown_at(&prj, &p, 2.0).unwrap();
    prj.layout.enclosures[0].items[0].y += 50.0;
    let after = shown_at(&prj, &p, 2.0).unwrap();
    assert!((after[1] - before[1] - 50.0).abs() < 1e-3 && (after[0] - before[0]).abs() < 1e-3);
    // Between the rim and the cover, whatever height is asked for.
    let low = ControlPoint { at: [p.at[0], 0.0, 0.0], ..p };
    let (rim, _, _) = panel::duct_walls(&prj.layout.enclosures[0].items[0]);
    let plate = shown_at(&prj, &point_in(&prj, [0.0, 0.0, 0.0]), 0.0).unwrap()[2];
    assert!((shown_at(&prj, &low, 2.0).unwrap()[2] - plate + LAID_GAP - rim - 2.0).abs() < 1e-3);
    prj.layout.enclosures[0].items.clear();
    assert_eq!(shown_at(&prj, &p, 2.0), None);
}

fn point_in(prj: &Project, at: V3) -> ControlPoint {
    ControlPoint { enclosure: prj.layout.enclosures[0].id, at, on: Some(Surface::Face(Face::Plate)), ..Default::default() }
}

#[test]
fn a_point_goes_with_its_mounting_plane() {
    let mut prj = cabinet();
    let id = panel::add_plane(&mut prj, 0, MountingPlane { x: 20.0, y: 20.0, w: 300.0, h: 300.0, distance: 80.0, ..Default::default() }).unwrap();
    let e = &prj.layout.enclosures[0];
    let face = panel::plane_faces(e).into_iter().find(|f| matches!(f, Face::Plane(p, _) if *p == id)).unwrap();
    let p = ControlPoint { on: Some(Surface::Face(face)), ..point_in(&prj, [50.0, 60.0, 0.0]) };
    assert!(shown_at(&prj, &p, 2.0).is_some());
    panel::remove_plane(&mut prj.layout.enclosures[0], id);
    assert_eq!(shown_at(&prj, &p, 2.0), None);
}

#[test]
fn a_moved_point_stays_on_its_face_and_a_nudged_one_too() {
    let prj = cabinet();
    let p = point_in(&prj, [300.0, 500.0, 0.0]);
    let at = shown_at(&prj, &p, 2.0).unwrap();
    // Along the face, and off it.
    assert_eq!(moved_to(&prj, &p, [at[0] + 10.0, at[1], at[2]], 2.0).at, [310.0, 500.0, 0.0]);
    let off = moved_to(&prj, &p, [at[0], at[1], at[2] + 40.0], 2.0);
    assert!((off.at[2] - 40.0).abs() < 1e-3 && off.on == p.on);
    // To the next line of the grid, which counts from the enclosure.
    assert_eq!(nudged(&prj, &p, [-1.0, 0.0]).at, [299.0, 500.0, 0.0]);
    // In the wall of a cable duct: from slot to slot, not past its end.
    let wall = face_marker(&prj, 0, Face::Plate, [200.0, 300.0], 6.0);
    let (_, step) = panel::duct_fingers(400.0);
    assert!((nudged(&prj, &wall, [5.0, 0.0]).at[0] - wall.at[0] - step).abs() < 1e-3);
    assert!(nudged(&prj, &wall, [9999.0, 0.0]).at[0] < 400.0);
    assert!(matches!(nudged(&prj, &wall, [0.0, 5.0]).on, Some(Surface::Duct(_, 1))));
}

#[test]
fn a_place_in_space_finds_the_surface_it_lies_on() {
    let prj = cabinet();
    let e = &prj.layout.enclosures[0];
    let on = |face, v| on_surface(e, panel::face_point(e, face, v)).on;
    assert_eq!(on(Face::Plate, [300.0, 500.0, 1.0]), Some(Surface::Face(Face::Plate)));
    assert_eq!(on(Face::Left, [100.0, 500.0, 1.0]), Some(Surface::Face(Face::Left)));
    // On the side wall of the cable duct.
    assert_eq!(on(Face::Plate, [200.0, 340.0, 40.0]), Some(Surface::Duct(e.items[0].id, 1)));
}

#[test]
fn from_point_to_point_there_are_two_bends_at_most() {
    let (p, q) = ([0.0, 0.0, 0.0], [200.0, 100.0, 80.0]);
    let ways = corners(p, q, 10.0);
    assert!(ways.len() >= 6);
    for w in &ways {
        assert!(w.len() <= 2, "{w:?}");
        let line: Vec<V3> = std::iter::once(p).chain(w.iter().copied()).chain([q]).collect();
        // Every stretch along one axis.
        assert!(line.windows(2).all(|s| (0..3).filter(|&k| (s[1][k] - s[0][k]).abs() > 1e-3).count() <= 1), "{line:?}");
    }
    assert!(corners(p, [200.0, 0.0, 0.0], 10.0).contains(&Vec::new()), "straight");
    // An offset too small for two bends leans the stretch instead.
    assert!(corners(p, [200.0, 6.0, 0.0], 10.0).contains(&Vec::new()));
    assert!(!corners(p, [200.0, 60.0, 0.0], 10.0).contains(&Vec::new()));
}

#[test]
fn a_lane_stays_beside_the_route_round_its_corners() {
    let line = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [100.0, 100.0, 80.0]];
    for aside in [[0.0, 5.0, 0.0], [0.0, -5.0, 0.0], [0.0, 0.0, 5.0], [0.0, 5.0, 5.0]] {
        let lane = offset(&line, aside).unwrap();
        let want = length(aside);
        for s in lane.windows(2) {
            let mid = scale(add(s[0], s[1]), 0.5);
            let d = line.windows(2).map(|l| grid::dist_to_segment(mid, l[0], l[1])).fold(f32::INFINITY, f32::min);
            assert!((d - want).abs() < 0.8 * want, "{aside:?}: {d}");
            assert!((0..3).filter(|&k| (s[1][k] - s[0][k]).abs() > 1e-2).count() == 1, "{lane:?}");
        }
        for (a, b) in lane.iter().zip(&line) {
            assert!(dist(*a, *b) >= want - 1e-3);
        }
    }
    // Back in itself: there is no lane.
    assert_eq!(offset(&[[0.0; 3], [100.0, 0.0, 0.0], [10.0, 1.0, 0.0]], [0.0, 0.0, 5.0]), None);
}

#[test]
fn parts_of_a_polyline_are_measured_along_it() {
    let line = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 50.0, 0.0]];
    assert_eq!(nearest_along(&line, [98.0, 20.0, 0.0]), 120.0);
    assert_eq!(between(&line, 50.0, 120.0), vec![[50.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 20.0, 0.0]]);
}

#[test]
fn a_slot_lies_between_two_fingers() {
    let (finger, step) = panel::duct_fingers(400.0);
    for along in [0.0, 3.0, 199.0, 400.0] {
        let s = slot_near(400.0, along);
        let k = ((s - finger) / step).floor();
        assert!((s - k * step - finger - (step - finger) / 2.0).abs() < 1e-2 && s > 0.0 && s < 400.0, "{along}: {s}");
    }
}

#[test]
fn small_jogs_are_no_corners_of_a_route() {
    let line = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 40.0, 0.0], [100.0, 45.0, 10.0], [100.0, 60.0, 10.0], [100.0, 65.0, 0.0], [100.0, 100.0, 0.0]];
    assert_eq!(main_corners(&line, 15.0), vec![line[0], line[1], line[6]]);
    assert_eq!(main_corners(&line, 0.01).len(), 7);
    assert!(main_corners(&[], 1.0).is_empty());
}

#[test]
fn all_faces_of_an_enclosure_have_the_same_grid() {
    let prj = cabinet();
    let e = &prj.layout.enclosures[0];
    let lines = |q: V3, k: usize| (q[k] / 2.0 - (q[k] / 2.0).round()).abs() < 1e-3;
    for face in faces(e) {
        let p = ControlPoint { on: Some(Surface::Face(face)), ..point_in(&prj, [101.3, 203.9, 7.0]) };
        let on = on_grid(&prj, p, [true; 2]);
        let q = panel::face_point(e, face, [on.at[0], on.at[1], 0.0]);
        assert!((0..3).filter(|k| lines(q, *k)).count() >= 2, "{face:?} {q:?}");
        assert!((on.at[0] - 101.3).abs() <= 1.01 && (on.at[1] - 203.9).abs() <= 1.01 && on.at[2] == 7.0);
        // On a ray only along it.
        assert_eq!(on_grid(&prj, p, [true, false]).at[1], 203.9);
    }
    // Beside the grid the first step goes to the next line (`x`: from the edge of the
    // enclosure, where the lines start).
    let edge = panel::face_point(e, Face::Plate, [0.0; 3])[0];
    let off = point_in(&prj, [321.0 - edge, 500.0, 0.0]);
    let x = |prj: &Project, by: f32| nudged(prj, &off, [by, 0.0]).at[0] + edge;
    let laid = |prj: &Project| on_grid(prj, off, [true; 2]).at[0] + edge;
    assert_eq!((x(&prj, 1.0), x(&prj, -1.0), x(&prj, 5.0)), (322.0, 320.0, 330.0));
    // Another grid holds for all routes at once; none leaves the points where they are.
    let mut prj = prj;
    prj.layout.routing.point_grid = 10.0;
    assert_eq!((laid(&prj), x(&prj, 1.0), x(&prj, -1.0)), (320.0, 330.0, 320.0));
    prj.layout.routing.point_grid = 0.0;
    assert_eq!((laid(&prj), x(&prj, 1.0)), (321.0, 322.0));
}

/// A cabinet 1600 x 700 x 400 with five cable ducts round a terminal block.
fn duct_frame() -> Project {
    let mut prj = Project::default();
    let mut e = panel::new_enclosure(&mut prj, "", "+CAB1");
    (e.width, e.height, e.depth) = (1600.0, 700.0, 400.0);
    (e.mounting_origin, e.mounting_size) = (Some([15.0, 36.0, 20.0]), Some([1570.0, 630.0]));
    let ducts = [(302.5, 348.0, 279.8, 31.0), (261.9, 217.5, 320.4, 31.0), (28.0, 523.5, 1520.0, 66.4), (256.3, 248.5, 46.2, 275.0), (582.3, 55.5, 46.2, 468.0)];
    for (n, (x, y, w, h)) in ducts.into_iter().enumerate() {
        e.items.push(PanelItem { id: 101 + n as u64, kind: ItemKind::Duct, x, y, z: 2.5, w, h, d: 83.2, ..Default::default() });
    }
    e.items.push(PanelItem { id: 200, kind: ItemKind::Device, tag: "-K1".into(), x: 315.0, y: 266.9, z: 17.5, w: 47.2, h: 72.2, d: 35.3, ..Default::default() });
    prj.layout.enclosures.push(e);
    prj
}

fn laid(ends: [V3; 2], leave: [V3; 2], straight: f32, half: f32, radius: f32, stops: &[V3]) -> (Led, f32) {
    laid_in(&duct_frame(), ends, leave, straight, half, radius, stops, None)
}

fn laid_beside(ends: [V3; 2], leave: [V3; 2], straight: f32, half: f32, radius: f32, stops: &[V3], beside: Option<&Beside>) -> (Led, f32) {
    let mut prj = duct_frame();
    if beside.is_some() {
        // Devices up to the door between the ducts.
        for (n, (x, y, w, h)) in [(80.0, 40.0, 170.0, 475.0), (310.0, 395.0, 130.0, 120.0), (482.0, 395.0, 90.0, 120.0), (310.0, 255.0, 260.0, 85.0)].into_iter().enumerate() {
            prj.layout.enclosures[0].items.push(PanelItem { id: 300 + n as u64, kind: ItemKind::Device, x, y, z: 2.5, w, h, d: 330.0, ..Default::default() });
        }
    }
    laid_in(&prj, ends, leave, straight, half, radius, stops, beside)
}

#[allow(clippy::too_many_arguments)]
fn laid_in(prj: &Project, ends: [V3; 2], leave: [V3; 2], straight: f32, half: f32, radius: f32, stops: &[V3], beside: Option<&Beside>) -> (Led, f32) {
    let rules = RoutingRules::default();
    let mut space = Space::build(prj, &[0], &panel::positions(&prj.layout), &rules);
    let req = Request { kind: RouteKind::Wire, class: Default::default(), ignore: &[200], at: ends, leave, out: [0.0; 2], straight: [0.0, straight], area: 9.6, turn: radius, half, avoid: &[] };
    space.keep_ways_out(ends[0], ends[1], &req);
    let stops: Vec<Stop> = stops.iter().enumerate().map(|(number, at)| Stop { number, at: *at, slant: false, auto: false }).collect();
    let others: Vec<Laid> = beside.iter().map(|b| Laid { points: b.line.clone(), half: b.half }).collect();
    Laying { space: &space, req: &req, radius, rules: &rules, others: &others }.best_through(ends[0], ends[1], &stops, [false; 2], beside.map_or(&[], std::slice::from_ref)).unwrap()
}

/// From a slot to a terminal beside it: where the bend has no room for its radius behind the
/// ferrule it is bent tighter, not led past the terminal and back.
#[test]
fn a_long_wire_goes_no_long_way_round_from_its_last_point_to_its_terminal() {
    for h in 66..82 {
        let (l, radius) = laid([[15.0, 277.9, 368.0], [582.5, 367.7, 72.8]], [[0.0; 3], [0.0, 0.0, 1.0]], 15.0, 1.5, 11.8, &[[535.0, 394.0, 85.0], [587.8, 384.0, 22.5 + h as f32]]);
        assert!(!l.round && l.way.points.iter().rev().take(4).all(|q| q[1] > 367.0), "{h}: {:?}", l.way.points);
        assert!(radius >= 0.75 * 11.8 - 0.01, "{h}: {radius}");
    }
}

/// The bend before a slot takes as much of the short stretch to it as the one behind leaves.
#[test]
fn a_wire_runs_straight_through_the_duct_to_a_slot_beside_its_terminal() {
    for z in [78.0, 82.0, 87.0, 88.0, 96.0] {
        let (l, _) = laid([[294.0, 346.0, 96.0], [347.3, 367.7, 72.8]], [[0.0; 3], [0.0, 0.0, 1.0]], 0.0, 1.75, 14.0, &[[299.0, 368.0, z], [299.0, 402.0, z], [354.0, 402.0, z], [353.1, 384.0, z]]);
        assert!(l.way.points.iter().all(|q| q[1] < 402.1), "z {z}: {:?}", l.way.points);
        assert!(l.tight.is_empty() && l.missed.is_empty(), "z {z}: {l:?}");
    }
}

/// The other one begins between the devices outside of the ducts: the wire comes to it in the
/// duct, not out of that to its start and back, and stays beside it up to its own end.
#[test]
fn a_wire_joins_the_one_it_follows_in_the_duct() {
    let line = [[472.0, 446.0, 68.0], [472.0, 420.0, 68.0], [470.0, 396.0, 68.0], [536.0, 396.0, 69.0], [624.0, 396.0, 70.0], [624.0, 101.0, 70.0], [597.0, 101.0, 70.0], [467.0, 100.0, 70.0]];
    for (half, leave) in [(1.0, [0.0; 3]), (1.25, [0.0; 3]), (1.25, [0.0, 0.0, 1.0]), (1.5, [0.0, 0.0, 1.0]), (2.0, [0.0; 3])] {
        let beside = Beside { number: 0, line: line.to_vec(), half, before: 0, from: None, to: None, auto: [false; 2] };
        let (l, r) = laid_beside([[68.0, 483.0, 168.0], [467.0, 100.0, 90.0]], [[0.0, 0.0, 1.0], leave], 0.0, half, 8.0 * half, &[], Some(&beside));
        let points = &l.way.points;
        assert!(l.beside == [0] && r == 8.0 * half, "{half}: {l:?}");
        let first = points.iter().position(|q| q[0] > 318.0 && q[1] > 384.0 && q[1] < 415.0).unwrap();
        assert!(points[first..].iter().all(|q| q[1] < 416.0), "{half}: {points:?}");
        assert!(points.windows(3).all(|p| angle(sub(p[1], p[0]), sub(p[2], p[1])) < 2.36), "{half}: {points:?}");
        let along = nearest_along(points, [624.0, 396.0, 70.0])..nearest_along(points, [624.0, 101.0, 70.0]);
        assert!(between(points, along.start, along.end).iter().all(|q| q[0] > 600.0), "{half}: {points:?}");
    }
}

/// A slot that goes along with a device to about the middle of two slots takes the one beside
/// the terminal, not the one a finger farther on.
#[test]
fn a_slot_between_two_goes_to_the_one_beside_the_connection_point() {
    let (len, step) = (279.8, panel::duct_fingers(279.8).1);
    let slot = |k: f32| slot_near(len, 35.6 + k * step);
    assert_eq!(slot_beside(len, 55.6, None), slot(2.0));
    assert_eq!(slot_beside(len, 55.6, Some(49.8)), slot(1.0));
    assert_eq!(slot_beside(len, 55.6, Some(62.0)), slot(2.0));
    // As near to the one as to the other.
    assert_eq!(slot_beside(len, 55.6, Some(55.0)), slot(2.0));
    // Near to a slot it stays that.
    assert_eq!(slot_beside(len, slot(2.0) - 1.0, Some(49.8)), slot(2.0));
}

/// Between two points in the same duct a wire stays in it: it does not go out through the wall
/// across from its slot and in again.
#[test]
fn a_wire_stays_in_the_duct_between_the_end_of_its_sheath_and_its_slot() {
    let bare = duct_frame();
    // A device beside the duct is nothing it has to get round.
    let mut with = duct_frame();
    with.layout.enclosures[0].items.push(PanelItem { id: 400, kind: ItemKind::Device, x: 310.0, y: 405.0, w: 130.0, h: 110.0, d: 100.0, ..Default::default() });
    for (prj, (slot, end)) in [&bare, &with].into_iter().flat_map(|prj| [(379.2, 372.5), (392.2, 382.9), (366.1, 362.1)].map(|x| (prj, x))) {
        let (l, r) = laid_in(prj, [[354.0, 400.0, 30.5], [end, 367.7, 72.8]], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], 0.0, 1.75, 14.1, &[[slot, 384.0, 88.0]], None);
        assert!(l.missed.is_empty() && l.way.points.iter().all(|q| q[1] < 415.0), "{slot}: {l:?}");
        assert_eq!(r, 14.1, "{slot}: {l:?}");
    }
}

/// Close beside a cable duct is not in it, though its first cells reach out to there.
#[test]
fn a_way_beside_a_duct_runs_outside_of_it() {
    let prj = duct_frame();
    let space = Space::build(&prj, &[0], &panel::positions(&prj.layout), &RoutingRules::default());
    let req = Request { kind: RouteKind::Wire, class: Default::default(), ignore: &[], at: [[0.0; 3]; 2], leave: [[0.0; 3]; 2], out: [0.0; 2], straight: [0.0; 2], area: 9.6, turn: 11.8, half: 1.5, avoid: &[] };
    let outside = |y: f32| space.way_along(vec![[62.5, y, 56.1], [262.5, y, 56.1]], &req).free;
    assert_eq!([540.0, 550.0, 558.0].map(outside), [200.0; 3]);
    assert_eq!([561.0, 592.7, 624.0].map(outside), [0.0; 3]);
}

/// To a point between the walls of a cable duct a wire runs in the duct, not close beside it to
/// where the point is.
#[test]
fn a_wire_to_a_point_in_a_duct_runs_in_the_duct() {
    let mut prj = duct_frame();
    prj.layout.enclosures[0].items.push(PanelItem { id: 200, kind: ItemKind::Device, x: 40.0, y: 331.0, z: 17.5, w: 210.0, h: 170.0, d: 136.0, ..Default::default() });
    for (x, y, z) in [(315.0, 592.7, 50.0), (250.0, 592.7, 80.0), (400.0, 580.0, 60.0)] {
        let start = [68.0, 482.7, 167.5];
        let (l, r) = laid_in(&prj, [start, [466.7, 100.0, 89.9]], [[0.0, 0.0, 1.0], [0.0; 3]], 0.0, 1.5, 11.8, &[[x, y, z]], None);
        let points = &l.way.points;
        let to = nearest_along(points, [x, y, z]);
        let beside: f32 = between(points, 0.0, to).windows(2).filter(|s| s.iter().all(|q| q[1] > 530.0 && q[1] < 559.5)).map(|s| (s[1][0] - s[0][0]).abs()).sum();
        assert!(l.missed.is_empty() && l.automatic.is_empty() && r == 11.8 && beside < 25.0, "{x} {y} {z}: {beside} {l:?}");
    }
}

/// From a point in a cable duct close to its open end a wire runs straight out of that to a
/// point behind it, not out and at once down beside the end.
#[test]
fn a_wire_runs_straight_out_of_the_end_of_a_duct() {
    let stops = [[304.0, 592.0, 60.0], [70.0, 592.0, 60.0], [4.0, 660.0, 80.0], [4.0, 660.0, 330.0]];
    let (l, _) = laid([[304.0, 396.0, 60.0], [110.0, 660.0, 330.0]], [[0.0; 3]; 2], 0.0, 1.5, 11.8, &stops);
    let bend = l.way.points.iter().find(|q| q[0] < 70.0).unwrap();
    assert!((bend[0] - 4.0).abs() < 0.1 && (bend[1] - 592.0).abs() < 0.1, "{:?}", l.way.points);
}

#[test]
fn a_way_that_comes_by_a_point_twice_is_there_the_first_time() {
    // Down 3 mm beside the point, round and back across it.
    let line = [[3.0, 0.0, 0.0], [3.0, 100.0, 0.0], [80.0, 100.0, 0.0], [80.0, 40.0, 0.0], [-50.0, 40.0, 0.0]];
    let q = [0.0, 40.0, 0.0];
    assert!((first_near(&line, q, BESIDE_REACH) - 40.0).abs() < 0.01);
    assert!((first_near(&line, q, 1.0) - 317.0).abs() < 0.01);
}

/// A route with these joints (`<` it goes over to another one, `>` it leaves it, `.` its own
/// point) at x = 0, 100, 200, … that runs beside the routes named, in this order.
fn joined(marks: &str, routes: &[&str]) -> RouteControl {
    let points = marks.chars().enumerate().map(|(n, m)| ControlPoint { joint: match m { '<' => Some(Joint::From), '>' => Some(Joint::To), _ => None }, ..point(100.0 * n as f32, false) });
    let mut leaders = routes.iter().map(|r| (*r).into());
    RouteControl { key: "-F".into(), points: points.collect(), follow: leaders.next(), further: leaders.collect(), ..Default::default() }
}

/// Its marks and what it runs beside.
fn marks(c: &RouteControl) -> (String, Vec<String>) {
    let marks = c.points.iter().map(|p| match p.joint { Some(Joint::From) => '<', Some(Joint::To) => '>', None => '.' });
    (marks.collect(), c.beside().iter().map(|b| b.route.to_string()).collect())
}

fn is(marks: &str, routes: &[&str]) -> (String, Vec<String>) {
    (marks.to_string(), routes.iter().map(|r| r.to_string()).collect())
}

#[test]
fn a_stretch_taken_out_leaves_the_ones_beside_it() {
    let out = |all: &str, routes: &[&str], index: usize| {
        let mut c = joined(all, routes);
        take_out(&mut c, index, Vec::new()).unwrap();
        marks(&c)
    };
    assert_eq!(out("<><>", &["-A", "-B"], 3), is("<>", &["-A"]));
    // -B begins where -A ends: that stays the end of -A, or becomes the begin of -B.
    assert_eq!(out("<>>", &["-A", "-B"], 2), is("<>", &["-A"]));
    assert_eq!(out("<>>", &["-A", "-B"], 1), is("<>", &["-B"]));
    assert_eq!(out(">>", &["-A", "-B"], 1), is(">", &["-A"]));
    // -A ends where -B begins.
    assert_eq!(out("<<>", &["-A", "-B"], 1), is("<>", &["-B"]));
    assert_eq!(out("<<>", &["-A", "-B"], 2), is("<>", &["-A"]));
    // Its own control points before the next one stay.
    assert_eq!(out("<.<>", &["-A", "-B"], 1), is(".<>", &["-B"]));
}

#[test]
fn a_stretch_that_is_not_ended_goes_on_to_the_own_points() {
    let c = joined("<.<>", &["-A", "-B"]);
    assert_eq!((0..5).map(|i| section_at(&c, i)).collect::<Vec<_>>(), [None, Some(0), None, Some(1), None]);
    let c = joined("<>.>", &["-A", "-B"]);
    assert_eq!((0..5).map(|i| section_at(&c, i)).collect::<Vec<_>>(), [None, Some(0), None, Some(1), None]);
    let hand = Hand { points: joined("<.<>", &["-A", "-B"]).points, beside: follows(&joined("<.<>", &["-A", "-B"])), slant_end: false, auto_end: false, inherited: false };
    let stops: Vec<Stop> = hand.points.iter().enumerate().map(|(number, p)| Stop { number, at: p.at, slant: false, auto: false }).collect();
    let lead = Laid { points: vec![[0.0; 3], [500.0, 0.0, 0.0]], half: 1.0 };
    let a = Beside::of(&lead, &hand, 0, &stops, [false; 2]).unwrap();
    assert_eq!((a.from, a.to, a.before), (Some([0.0; 3]), None, 1), "beside -A before its own point");
    let b = Beside::of(&lead, &hand, 1, &stops, [false; 2]).unwrap();
    assert_eq!((b.from, b.to, b.before), (Some([200.0, 0.0, 0.0]), Some([300.0, 0.0, 0.0]), 4));
}

#[test]
fn a_follower_of_one_of_two_parallel_wires_comes_after_what_it_follows() {
    let l = layout(vec![led("-A", &[1.0], None), led("-B", &[2.0], None), joined("<><>", &["-A", "-B"])]);
    let h = hands(&l, &|_| true);
    assert_eq!(order(&["-F", "-A", "-A", "-B"], &h).iter().map(|i| ["-F", "-A", "-A", "-B"][*i]).collect::<Vec<_>>().iter().rposition(|k| *k == "-F"), Some(3));
}

/// The way of a route that stops following another one: along the wall of a duct, inside or
/// beside it, it does not go through one of its slots, across the wall it does.
#[test]
fn a_way_along_the_wall_of_a_duct_is_kept_there() {
    let prj = cabinet();
    let e = &prj.layout.enclosures[0];
    let at = |v: [f32; 3]| add(panel::face_point(e, Face::Plate, v), panel::positions(&prj.layout)[0]);
    let slot = 20.0 + slot_near(400.0, 180.0);
    for (x, y) in [(slot + 5.0, 343.0), (slot, 343.0), (slot + 5.0, 297.0), (slot + 5.0, 337.7), (slot - 5.0, 302.3)] {
        let q = at([x, y, 40.0]);
        let p = passing(&prj, 0, q, 1.5);
        assert_eq!(p.on, Some(Surface::Face(Face::Plate)), "{x} {y}");
        assert!(dist(shown_at(&prj, &p, 1.5).unwrap(), q) < 0.1, "{p:?}");
    }
    assert!(matches!(passing(&prj, 0, at([slot, 339.0, 40.0]), 1.5).on, Some(Surface::Duct(_, 1))));
}
