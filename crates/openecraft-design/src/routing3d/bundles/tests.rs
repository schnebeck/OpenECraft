use super::*;
use crate::routing3d::{End, RouteKind, RouteLeg, Status};

fn item(key: &str, class: Class, diameter: f32, points: Vec<V3>) -> RoutedItem {
    RoutedItem {
        kind: RouteKind::Cable,
        key: key.into(),
        label: key.into(),
        class,
        ends: [End::default(), End::default()],
        enclosures: vec![0],
        points,
        radii: Vec::new(),
        legs: Vec::new(),
        length: 0.0,
        cut: 0.0,
        diameter,
        bend_radius: 0.0,
        free: 0.0,
        bends: 0,
        shielded: false,
        status: Status::Routed,
        wire: None,
        laying: crate::routing3d::Laying::Surface,
        controls: Vec::new(),
        control_error: None,
        automatic: Vec::new(),
        missed: Vec::new(),
        follows: None, also_follows: Vec::new(), core: None, ruled: Default::default(), stripped: [0.0; 2],
    }
}

#[test]
fn shared_stretches_become_bundles_with_branches() {
    let items = vec![
        // A and B run together from x 0 to 500, then A goes up and B down.
        item("A", Class::Power, 6.0, vec![[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, -300.0, 0.0]]),
        item("B", Class::Signal, 8.0, vec![[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 300.0, 0.0]]),
        // C joins them from x 250 on.
        item("C", Class::Control, 6.0, vec![[250.0, 200.0, 0.0], [250.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 300.0, 0.0]]),
        // D runs on its own.
        item("D", Class::Control, 6.0, vec![[0.0, 1000.0, 0.0], [500.0, 1000.0, 0.0]]),
    ];
    let (bundles, branches) = find(&items, 25.0);
    let find_b = |members: &[usize]| bundles.iter().find(|b| b.items == members).unwrap_or_else(|| panic!("{members:?} in {bundles:?}"));
    let ab = find_b(&[0, 1]);
    assert_eq!(ab.length, 250.0);
    assert!((ab.diameter - 1.15 * 10.0).abs() < 0.01);
    assert_eq!(ab.classes, vec![Class::Power, Class::Signal]);
    let abc = find_b(&[0, 1, 2]);
    assert_eq!(abc.length, 250.0);
    // B and C go on downwards together.
    assert_eq!(find_b(&[1, 2]).length, 300.0);
    assert_eq!(bundles.len(), 3);
    assert!(!bundles.iter().any(|b| b.items.contains(&3)));
    // Branches where C joins and where A leaves.
    let at = |q: V3| branches.iter().find(|b| (0..3).all(|i| (b.at[i] - q[i]).abs() < 1e-3));
    assert_eq!(at([250.0, 0.0, 0.0]).map(|b| b.items), Some(3));
    let split = at([500.0, 0.0, 0.0]).expect("branch at x 500");
    assert_eq!((split.items, split.bundles.len()), (3, 2));
    assert_eq!(branches.len(), 2);
    // Unrouted items take no part.
    let mut unrouted = items.clone();
    unrouted[1].status = Status::Unrouted("x".into());
    assert!(find(&unrouted, 25.0).0.iter().all(|b| !b.items.contains(&1)));
    assert!((diameter([3.0, 4.0].into_iter()) - 5.75).abs() < 1e-4);
}

#[test]
fn legs_are_bundled_on_their_own() {
    // Two routes leave a cabinet (x 0 – 100) through the same gland and go on in a room
    // elsewhere in the layout (x 5000 – 5100): the jump between the legs is no stretch.
    let leg = |item: &mut RoutedItem, legs: [Vec<V3>; 2]| {
        item.points = legs.concat();
        item.legs = legs.into_iter().enumerate().map(|(k, points)| RouteLeg { enclosure: k, points, radii: Vec::new() }).collect();
    };
    let mut a = item("A", Class::Control, 6.0, Vec::new());
    leg(&mut a, [vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]], vec![[5000.0, 0.0, 0.0], [5100.0, 0.0, 0.0]]]);
    let mut b = item("B", Class::Control, 6.0, Vec::new());
    leg(&mut b, [vec![[0.0, 50.0, 0.0], [100.0, 0.0, 0.0]], vec![[5000.0, 0.0, 0.0], [5000.0, 300.0, 0.0]]]);
    assert_eq!(a.stretches().len(), 2);
    let (bundles, _) = find(&[a, b], 25.0);
    assert!(bundles.iter().all(|x| x.length < 200.0), "{bundles:?}");
}

#[test]
fn items_of_a_bundle_lie_side_by_side_and_do_not_cross() {
    // A and B run the same way round two corners; C on its own.
    let route = vec![[0.0, -300.0, 0.0], [0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 500.0, 0.0], [900.0, 500.0, 0.0]];
    let items = [
        item("A", Class::Power, 10.0, route.clone()),
        item("B", Class::Power, 10.0, route.clone()),
        item("C", Class::Power, 10.0, vec![[0.0, 2000.0, 0.0], [500.0, 2000.0, 0.0], [500.0, 2500.0, 0.0]]),
    ];
    let ways: Vec<Way> = items.iter().map(|it| Way { points: &it.points, radii: &it.radii, diameter: it.diameter, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let laid = spread_ways(&ways, 25.0, &[], &[], &[]);
    let (a, b) = (&laid[0].0, &laid[1].0);
    assert_eq!(laid[2].0, items[2].points, "alone it stays as it is");
    // The ends stay where they are; the stretches at the ends lie side by side too and
    // run from their lanes to the end points.
    assert_eq!((a[0], a[a.len() - 1], b[0], b[b.len() - 1]), (route[0], route[4], route[0], route[4]));
    assert!(crate::parts::vec3::dist(a[1], b[1]) > 10.0, "{a:?} {b:?}");
    // Along the shared stretches (x 0 .. 500, then y 0 .. 500) they run a lane apart (the
    // thickest item and 1 mm), parallel: side by side, never crossing.
    let middle = |p: &[V3], axis: usize| {
        let s = p.windows(2).find(|s| (s[1][axis] - s[0][axis]).abs() > 400.0).unwrap_or_else(|| panic!("{p:?}"));
        assert_eq!((0..3).filter(|&k| (s[0][k] - s[1][k]).abs() > 1e-3).count(), 1, "{p:?}");
        [0, 1, 2].map(|k| (s[0][k] + s[1][k]) / 2.0)
    };
    for axis in [0, 1] {
        let d = crate::parts::vec3::dist(middle(a, axis), middle(b, axis));
        assert!((d - 11.0).abs() < 0.01, "{axis}: {a:?} {b:?}");
    }
}

#[test]
fn lanes_keep_off_the_surface_the_ways_run_along() {
    // Five wires lying 5 mm in front of a plate (z 0) that may come 3 mm nearer to it:
    // two rows away from it, side by side along it.
    let line = vec![[0.0, 0.0, 5.0], [500.0, 0.0, 5.0], [500.0, 300.0, 5.0], [800.0, 300.0, 5.0]];
    let ways: Vec<Way> = (0..5).map(|_| Way { points: &line, radii: &[], diameter: 3.0, rest: [0.0, 0.0, 1.0], below: 3.0, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let laid = spread_ways(&ways, 8.0, &[], &[], &[]);
    for (points, _) in &laid {
        assert!(points.iter().all(|q| q[2] >= 2.0 - 0.01), "{points:?}");
    }
    // Along the middle stretch apart from each other.
    let middles: Vec<V3> = laid
        .iter()
        .map(|(p, _)| {
            let s = p.windows(2).find(|s| (s[1][1] - s[0][1]).abs() > 250.0).unwrap_or_else(|| panic!("{p:?}"));
            [0, 1, 2].map(|k| (s[0][k] + s[1][k]) / 2.0)
        })
        .collect();
    for (i, a) in middles.iter().enumerate() {
        assert!(middles[i + 1..].iter().all(|b| crate::parts::vec3::dist(*a, *b) >= 3.99), "{middles:?}");
    }
    let rows: std::collections::BTreeSet<i32> = middles.iter().map(|q| (q[2] * 10.0).round() as i32).collect();
    assert_eq!(rows.len(), 2, "{middles:?}");
}

#[test]
fn lanes_keep_out_of_devices_beside_them() {
    // Three cables run together along x; a device lies right beside them on one side
    // (y below -6): centred, a lane would run through it, so they go to the other side.
    let line = vec![[0.0, -300.0, 0.0], [0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 300.0, 0.0]];
    let ways: Vec<Way> = (0..3).map(|_| Way { points: &line, radii: &[], diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let device = ([100.0, -100.0, -50.0], [400.0, -6.0, 50.0]);
    let middle = |p: &[V3]| p.windows(2).find(|s| (s[1][0] - s[0][0]).abs() > 400.0).map(|s| [0, 1, 2].map(|k| (s[0][k] + s[1][k]) / 2.0)).unwrap();
    let free = spread_ways(&ways, 25.0, &[], &[], &[]);
    let kept = spread_ways(&ways, 25.0, &[device], &[], &[]);
    let inside = |q: V3| (0..3).all(|k| q[k] > device.0[k] - 5.0 && q[k] < device.1[k] + 5.0);
    assert!(free.iter().any(|(p, _)| inside(middle(p))), "centred one lane runs through it");
    assert!(kept.iter().all(|(p, _)| !inside(middle(p))), "{kept:?}");
    // Still apart from each other.
    let middles: Vec<V3> = kept.iter().map(|(p, _)| middle(p)).collect();
    for (i, a) in middles.iter().enumerate() {
        assert!(middles[i + 1..].iter().all(|b| crate::parts::vec3::dist(*a, *b) >= 10.99), "{middles:?}");
    }
    // Hemmed in on both sides they stay as they are.
    let other = ([100.0, 6.0, -50.0], [400.0, 100.0, 50.0]);
    let below = ([100.0, -100.0, -100.0], [400.0, 100.0, -6.0]);
    let above = ([100.0, -100.0, 6.0], [400.0, 100.0, 100.0]);
    let stuck = spread_ways(&ways, 25.0, &[device, other, below, above], &[], &[]);
    assert!(stuck.iter().all(|(p, _)| middle(p)[1..] == middle(&line)[1..]), "{stuck:?}");
}

#[test]
fn ways_along_a_duct_lie_inside_it() {
    // Six wires along a duct (x 0 .. 500), inside 40 wide (y) and 30 deep (z) on a
    // plate at z 0; all on the duct's middle line.
    let line = vec![[-50.0, 20.0, -100.0], [-50.0, 20.0, 15.0], [550.0, 20.0, 15.0], [550.0, 200.0, 15.0]];
    let ways: Vec<Way> = (0..6).map(|_| Way { points: &line, radii: &[], diameter: 8.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [500.0, 40.0, 30.0]), floor: [0.0, 0.0, 1.0], rim: 0.0, wall: 0.0, from_floor: true };
    let laid = spread_ways(&ways, 8.0, &[], &[duct], &[]);
    let middles: Vec<V3> = laid.iter().map(|(p, _)| p.windows(2).find(|s| (s[1][0] - s[0][0]).abs() > 500.0).map(|s| [0, 1, 2].map(|k| (s[0][k] + s[1][k]) / 2.0)).unwrap()).collect();
    for q in &middles {
        assert!(q[1] >= 4.0 - 0.01 && q[1] <= 36.0 + 0.01 && q[2] >= 4.0 - 0.01 && q[2] <= 26.0 + 0.01, "{middles:?}");
    }
    for (i, a) in middles.iter().enumerate() {
        assert!(middles[i + 1..].iter().all(|b| crate::parts::vec3::dist(*a, *b) >= 8.0), "{middles:?}");
    }
}

#[test]
fn many_ways_along_a_duct_stay_inside_it_apart_and_inside_when_it_is_over_full() {
    // Wires into a duct (x 0 .. 420, inside 40 wide (y) and 30 deep (z) on a plate at
    // z 0) across its wall, along its middle line and out across the other wall.
    let line = vec![[10.0, -50.0, 15.0], [10.0, 20.0, 15.0], [410.0, 20.0, 15.0], [410.0, 90.0, 15.0]];
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [420.0, 40.0, 30.0]), floor: [0.0, 0.0, 1.0], rim: 0.0, wall: 0.0, from_floor: true };
    let ways = |n: usize, diameter: f32| -> Vec<Way> { (0..n).map(|_| Way { points: &line, radii: &[], diameter, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect() };
    let inside = |q: V3, r: f32| q[1] >= r - 0.05 && q[1] <= 40.0 - r + 0.05 && q[2] >= r - 0.05 && q[2] <= 30.0 - r + 0.05;
    // Where a way is half way along the duct.
    let middle = |p: &[V3]| -> V3 {
        let s = p.windows(2).find(|s| (s[0][0] - 210.0) * (s[1][0] - 210.0) <= 0.0 && (s[1][0] - s[0][0]).abs() > 1e-3).unwrap();
        let t = (210.0 - s[0][0]) / (s[1][0] - s[0][0]);
        [0, 1, 2].map(|k| s[0][k] + (s[1][k] - s[0][k]) * t)
    };
    // Wires 4 mm thick: as many as fill it (9 a row, 7 rows) lie inside it and apart;
    // half as many again (over-full, as its fill says) still lie inside it.
    for (n, full) in [(63, false), (95, true)] {
        let laid = spread_ways(&ways(n, 4.0), 8.0, &[], &[duct], &[]);
        let middles: Vec<V3> = laid.iter().map(|(p, _)| middle(p)).collect();
        assert!(middles.iter().all(|q| inside(*q, 2.0)), "{n}: {middles:?}");
        if !full {
            for (i, a) in middles.iter().enumerate() {
                assert!(middles[i + 1..].iter().all(|b| crate::parts::vec3::dist(*a, *b) >= 4.0), "{n}: {middles:?}");
            }
        }
        assert_eq!(crate::panel::duct_lanes(40.0, 30.0, &vec![4.0; n]).1, !full);
    }
    // As the 3D view draws them, pushed apart: wires 8 mm thick, as many as fit (4 a row,
    // 3 rows) and an over-full duct of 20, stay inside it along its length.
    for n in [12, 20] {
        let drawn = lay_out(&ways(n, 8.0), 8.0, &[], &[duct], &[], &|_, _| true).unwrap();
        let along = |p: &[V3]| -> Vec<V3> { p.iter().copied().filter(|q| q[0] > 150.0 && q[0] < 270.0).collect() };
        assert!(drawn.iter().all(|p| along(p).into_iter().all(|q| inside(q, 4.0))), "{n}: drawn out of the duct");
        assert!(drawn.iter().all(|p| inside(middle(p), 4.0)), "{n}");
    }
}

#[test]
fn ways_of_different_thickness_that_fit_a_duct_lie_apart_in_it() {
    // A duct along x, 12 wide (y) and 14 deep (z): a wire of 10 mm with one of 1.5 beside
    // it and another one of 1.5 in the row above fit, so their rows are not drawn
    // together: none lies in another, all inside the duct.
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [100.0, 12.0, 14.0]), floor: [0.0, 0.0, 1.0], rim: 0.0, wall: 0.0, from_floor: true };
    let ways: [(V3, f32); 3] = [([50.0, 6.0, 7.0], 10.0), ([50.0, 6.0, 7.0], 1.5), ([50.0, 6.0, 7.0], 1.5)];
    assert!(crate::panel::duct_lanes_in_order(12.0, 14.0, &[10.0, 1.5, 1.5], &[0, 1, 2]).1);
    let laid: Vec<(V3, f32)> = ways.iter().zip(packed(&duct, 0, &ways, &[0, 1, 2], &[])).map(|(&(at, d), to)| (add(at, to), d)).collect();
    for (i, &(a, da)) in laid.iter().enumerate() {
        let r = da / 2.0;
        assert!(a[1] >= r - 0.01 && a[1] <= 12.0 - r + 0.01 && a[2] >= r - 0.01 && a[2] <= 14.0 - r + 0.01, "{laid:?}");
        assert!(laid[i + 1..].iter().all(|&(b, db)| dist(a, b) >= (da + db) / 2.0 - 0.01), "{laid:?}");
    }
}

#[test]
fn a_stretch_lifted_onto_its_lane_takes_the_one_coming_down_from_it_into_no_obstacle() {
    // Six wires from connection points beside a cable duct: out of their openings, along
    // the plate at their height to just before the duct, down to its middle and into it.
    // Over the duct its cover and what is above it (x up to 905, from z 97.5) is in the
    // way. On their lanes some run higher along the plate and some come down nearer to
    // the duct: none comes down where the one lifted along the plate would reach the
    // cover.
    let line = vec![[955.8, 579.0, 87.5], [955.8, 579.0, 95.5], [908.2, 579.0, 95.5], [908.2, 579.0, 50.0], [865.0, 579.0, 50.0], [865.0, 745.0, 50.0]];
    let lid = ([825.0, 105.0, 97.5], [905.0, 1895.0, 600.0]);
    let duct = Channel { inside: ([827.0, 105.0, 2.0], [903.0, 1895.0, 97.5]), floor: [0.0, 0.0, 1.0], rim: 23.0, wall: 2.0, from_floor: true };
    let ways: Vec<Way> = (0..6).map(|_| Way { points: &line, radii: &[], diameter: 2.4, rest: [0.0, 0.0, 1.0], below: 40.0, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0, 0.0, 1.0], [0.0; 3]], straight: [14.0, 0.0] }).collect();
    let grown = (lid.0.map(|v| v - 1.2), lid.1.map(|v| v + 1.2));
    let clear = |p: &[V3]| p.windows(2).all(|s| segment_in_box(s[0], s[1], grown).is_none());
    assert!(clear(&line));
    for (p, _) in spread_ways(&ways, 8.0, &[lid], &[duct], &[]) {
        assert!(clear(&p), "{p:?}");
    }
    for p in lay_out(&ways, 8.0, &[lid], &[duct], &[], &|_, _| true).unwrap() {
        assert!(clear(&p), "{p:?}");
    }
}

#[test]
fn a_moved_stretch_meets_a_slanting_one_where_their_lines_cross() {
    // The first stretch (along x) moved down by 20 meets the second one, slanting up at
    // 45 degrees, 20 earlier along x: no step back and forth at the corner.
    let points = [[0.0, 0.0, 50.0], [100.0, 0.0, 50.0], [200.0, 0.0, 150.0]];
    let (laid, _) = lay(&points, &[0.0; 3], &[[0.0, 0.0, -20.0], [0.0; 3]], &[], [[0.0; 3]; 2], [0.0; 2]);
    assert_eq!(laid.len(), 3, "{laid:?}");
    assert!(crate::parts::vec3::dist(laid[1], [80.0, 0.0, 30.0]) < 0.01, "{laid:?}");
}

#[test]
fn strands_through_each_other_are_pushed_apart() {
    // Least distance between the two, but within 30 mm of the ends (x 0 and 400).
    let gap = |a: &[V3], b: &[V3]| {
        let mut least = f32::INFINITY;
        for s in a.windows(2) {
            for t in b.windows(2) {
                for k in 0..=20 {
                    let p = crate::parts::vec3::add(s[0], crate::parts::vec3::sub(s[1], s[0]).map(|v| v * k as f32 / 20.0));
                    if p[0] < 30.0 || p[0] > 370.0 {
                        continue;
                    }
                    let ab = crate::parts::vec3::sub(t[1], t[0]);
                    let u = (dot(crate::parts::vec3::sub(p, t[0]), ab) / dot(ab, ab)).clamp(0.0, 1.0);
                    least = least.min(crate::parts::vec3::dist(p, crate::parts::vec3::add(t[0], ab.map(|v| v * u))));
                }
            }
        }
        least
    };
    // Two wires 6 mm thick lying on a plate (z 0, may not come nearer): one along x,
    // one across it, both at z 3.
    fn strand(points: &[V3], rest: V3, below: f32) -> Strand<'_> {
        Strand { points, diameter: 6.0, rest, below, tails: [0.0; 2], held: false }
    }
    let along = [[0.0, 0.0, 3.0], [400.0, 0.0, 3.0]];
    let across = [[200.0, -200.0, 3.0], [200.0, 200.0, 3.0]];
    let on_plate = ([0.0, 0.0, 1.0], 0.0);
    let apart = separate(&[strand(&along, on_plate.0, on_plate.1), strand(&across, on_plate.0, on_plate.1)], &[], &[], &[]);
    assert!(gap(&apart[0], &apart[1]) >= 6.0 - 0.1, "{apart:?}");
    // One goes over the other, none into the plate; the ends stay.
    assert!(apart.iter().flatten().all(|q| q[2] >= 3.0 - 1e-3));
    assert_eq!((apart[0][0], *apart[0].last().unwrap()), (along[0], along[1]));
    // Where they did not move they stay straight.
    assert!(apart[0].len() < 20 && apart[1].len() < 20, "{apart:?}");

    // Two lying on each other in a channel (60 wide, 20 deep) move apart inside it.
    let same = [[0.0, 30.0, 10.0], [400.0, 30.0, 10.0]];
    let channel = || Channel { inside: ([-10.0, 0.0, 0.0], [410.0, 60.0, 20.0]), floor: [0.0, 0.0, 1.0], rim: 0.0, wall: 0.0, from_floor: true };
    let free = [strand(&same, [0.0; 3], f32::INFINITY), strand(&same, [0.0; 3], f32::INFINITY)];
    let apart = separate(&free, &[], &[channel()], &[]);
    assert!(gap(&apart[0], &apart[1]) >= 6.0 - 0.1, "{apart:?}");
    assert!(apart.iter().flatten().all(|q| q[1] >= 3.0 - 1e-3 && q[1] <= 57.0 + 1e-3 && q[2] >= 3.0 - 1e-3 && q[2] <= 17.0 + 1e-3), "{apart:?}");

    // A device in the way is kept out of.
    let device = ([150.0, 33.5, 0.0], [250.0, 100.0, 50.0]);
    let apart = separate(&free, &[device], &[channel()], &[]);
    for q in apart.iter().flatten() {
        assert!(!(q[0] > 150.0 && q[0] < 250.0 && q[1] + 3.0 > 33.5 + 1e-3), "{q:?}");
    }
}

#[test]
fn wires_on_terminals_closer_than_they_are_thick_leave_them_straight() {
    // Three wires 10 mm thick on terminals 6 mm apart at the front (z 100): straight back
    // to z 20, along y to 400 and forward to terminals as close at the other end.
    let lines: Vec<Vec<V3>> = (0..3)
        .map(|i| {
            let x = 6.0 * i as f32;
            vec![[x, 0.0, 100.0], [x, 0.0, 20.0], [x, 400.0, 20.0], [x, 400.0, 100.0]]
        })
        .collect();
    let radii = [0.0, 20.0, 20.0, 0.0];
    let ways: Vec<Way> = lines.iter().map(|l| Way { points: l, radii: &radii, diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 4, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let rounds = std::cell::Cell::new(0);
    let laid = lay_out(&ways, 8.0, &[], &[], &[], &|n, total| {
        assert_eq!(total, ROUNDS);
        rounds.set(n + 1);
        true
    })
    .expect("not stopped");
    assert!(rounds.get() < ROUNDS, "pushed apart until the end: {}", rounds.get());
    for (l, p) in lines.iter().zip(&laid) {
        assert_eq!((p[0], p[p.len() - 1]), (l[0], l[3]));
        // From each terminal straight down to its lane: no hook where they come together.
        let n = p.len();
        assert!(p[1][2] < 60.0 && p[n - 2][2] < 60.0, "{p:?}");
    }
    // Along y apart from each other.
    let at = |p: &[V3]| p.iter().copied().find(|q| (q[1] - 200.0).abs() < 1.0).or_else(|| p.windows(2).find(|s| s[0][1] < 200.0 && s[1][1] > 200.0).map(|s| s[0]));
    let middles: Vec<V3> = laid.iter().map(|p| at(p).unwrap_or_else(|| panic!("{p:?}"))).collect();
    for (i, a) in middles.iter().enumerate() {
        for b in &middles[i + 1..] {
            let across = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            assert!(across >= 10.0 - 0.1, "{middles:?}");
        }
    }
    // Stopped, there is none.
    assert!(lay_out(&ways, 8.0, &[], &[], &[], &|_, _| false).is_none());
}

#[test]
fn strands_are_pushed_no_further_than_a_few_times_their_thickness() {
    // Three strands 30 mm thick lying on each other in free air, with an obstacle round
    // them they started in (so nothing holds them): none goes far from where it was.
    let same = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
    let strand = || Strand { points: &same, diameter: 30.0, rest: [0.0; 3], below: f32::INFINITY, tails: [0.0; 2], held: false };
    let apart = separate(&[strand(), strand(), strand()], &[], &[], &[]);
    let most = MOST_MOVE * 30.0 + MOST_MOVE_EXTRA + 0.01;
    for q in apart.iter().flatten() {
        assert!(q[1].hypot(q[2]) <= most, "{q:?}");
    }
}

#[test]
fn ways_cross_the_walls_of_a_duct_above_their_rim() {
    // A duct along x (inside y 0 .. 40, z 0 .. 70 on the plate z 0) with its walls closed
    // up to 20 above its floor; a wire 10 mm thick lying on it (z 5.5) leaves it across
    // the wall at y 40.
    let line = vec![[100.0, 20.0, 5.5], [300.0, 20.0, 5.5], [300.0, 200.0, 5.5]];
    let way = Way { points: &line, radii: &[0.0, 30.0, 0.0], diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [500.0, 40.0, 70.0]), floor: [0.0, 0.0, 1.0], rim: 20.0, wall: 0.0, from_floor: true };
    let (points, _) = spread_ways(&[way], 8.0, &[], &[duct], &[]).remove(0);
    // Where it crosses y 40 it lies 25 above the floor at least; its ends stay.
    let crossing = points.windows(2).find(|s| s[0][1] != s[1][1] && (s[0][1] - 40.0) * (s[1][1] - 40.0) <= 0.0).expect("crosses the wall");
    let t = (40.0 - crossing[0][1]) / (crossing[1][1] - crossing[0][1]);
    let z = crossing[0][2] + (crossing[1][2] - crossing[0][2]) * t;
    assert!(z >= 25.0 - 0.01, "{points:?}");
    assert_eq!((points[0], *points.last().unwrap()), (line[0], line[2]));
    // Without a rim it stays as it is.
    let open = Channel { rim: 0.0, ..duct };
    let way = Way { points: &line, radii: &[0.0, 30.0, 0.0], diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    assert_eq!(spread_ways(&[way], 8.0, &[], &[open], &[]).remove(0).0, line);
}

#[test]
fn strands_over_the_rim_of_a_duct_stay_over_it() {
    // Two wires 10 mm thick lying on each other in a duct (floor z 0, walls closed up to
    // 20), both up over the rim and out across the wall at y 40: pushed apart, the parts
    // inside the duct before the wall stay 25 above the floor at least.
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [500.0, 40.0, 70.0]), floor: [0.0, 0.0, 1.0], rim: 20.0, wall: 0.0, from_floor: true };
    let line = vec![[100.0, 20.0, 5.0], [300.0, 20.0, 5.0], [300.0, 20.0, 25.0], [300.0, 46.0, 25.0], [300.0, 200.0, 25.0]];
    fn strand(points: &[V3]) -> Strand<'_> {
        Strand { points, diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, tails: [0.0; 2], held: false }
    }
    let apart = separate(&[strand(&line), strand(&line)], &[], &[duct], &[]);
    for s in &apart {
        let crossing = s.windows(2).find(|w| w[0][1] < 40.0 && w[1][1] >= 40.0).expect("crosses the wall");
        let t = (40.0 - crossing[0][1]) / (crossing[1][1] - crossing[0][1]);
        assert!(crossing[0][2] + (crossing[1][2] - crossing[0][2]) * t >= 25.0 - 0.01, "{apart:?}");
    }
    // A way through a duct from wall to wall (across y) low in it rises over both rims.
    let through = vec![[200.0, -100.0, 5.0], [200.0, 150.0, 5.0]];
    let way = Way { points: &through, radii: &[0.0, 0.0], diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let (points, _) = spread_ways(&[way], 8.0, &[], &[duct], &[]).remove(0);
    for wall in [0.0, 40.0] {
        let crossing = points.windows(2).find(|s| s[0][1] != s[1][1] && (s[0][1] - wall) * (s[1][1] - wall) <= 0.0).expect("crosses the wall");
        let t = (wall - crossing[0][1]) / (crossing[1][1] - crossing[0][1]);
        assert!(crossing[0][2] + (crossing[1][2] - crossing[0][2]) * t >= 25.0 - 0.01, "{points:?}");
    }
}

#[test]
fn strands_crossing_in_an_open_tray_pass_one_over_the_other() {
    // A tray under the ceiling (inside y 2910 .. 2990, open downwards: its floor is the
    // ceiling, away from it is -y), two cables 8 mm thick in it at y 2925: one along x,
    // one coming across (along z) and turning into x beside the first.
    let tray = Channel { inside: ([0.0, 2910.0, 875.0], [5000.0, 2990.0, 975.0]), floor: [0.0, -1.0, 0.0], rim: 0.0, wall: 0.0, from_floor: true };
    let along = vec![[1000.0, 2925.0, 896.0], [4000.0, 2925.0, 896.0]];
    let across = vec![[1725.0, 2925.0, 375.0], [1725.0, 2925.0, 904.0], [3500.0, 2925.0, 904.0]];
    fn strand(points: &[V3]) -> Strand<'_> {
        Strand { points, diameter: 8.2, rest: [0.0; 3], below: f32::INFINITY, tails: [0.0; 2], held: false }
    }
    let insides = [([10.0, 10.0, 10.0], [6990.0, 2990.0, 4990.0])];
    let apart = separate(&[strand(&along), strand(&across)], &[], &[tray], &insides);
    let mut least = f32::INFINITY;
    for s in apart[0].windows(2) {
        for t in apart[1].windows(2) {
            least = least.min(super::segment_gap_for_test(s[0], s[1], t[0], t[1]));
        }
    }
    assert!(least >= 8.2 - 0.5, "{least}: {apart:?}");
}

#[test]
fn a_way_from_one_duct_into_the_next_keeps_under_the_cover_of_the_first() {
    // A duct along x, 70 deep, ends at x 500 where a deeper one along y begins. A cable
    // 26 mm thick lies in the first as high as it can (z 56: a millimetre under the
    // cover) and turns in the second at z 60: it rises behind the end of the first,
    // not along it into its cover.
    let line = vec![[100.0, 20.0, 56.0], [550.0, 20.0, 60.0], [550.0, 400.0, 60.0]];
    let way = Way { points: &line, radii: &[0.0, 100.0, 0.0], diameter: 26.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let first = Channel { inside: ([0.0, 0.0, 0.0], [500.0, 40.0, 70.0]), floor: [0.0, 0.0, 1.0], rim: 20.0, wall: 0.0, from_floor: true };
    let next = Channel { inside: ([502.0, -500.0, 0.0], [600.0, 500.0, 130.0]), floor: [0.0, 0.0, 1.0], rim: 20.0, wall: 0.0, from_floor: true };
    for channels in [[next, first], [first, next]] {
        let (points, _) = spread_ways(&[Way { points: &line, ..way }], 8.0, &[], &channels, &[]).remove(0);
        for s in points.windows(2) {
            // The height where the stretch leaves the first duct (or its end in it).
            let at = |x: f32| s[0][2] + (s[1][2] - s[0][2]) * ((x - s[0][0]) / (s[1][0] - s[0][0])).clamp(0.0, 1.0);
            if s[0][0] <= 500.0 && s[0][0] != s[1][0] {
                assert!(at(500.0) <= 56.0 + 0.01 && s[0][2] <= 56.0 + 0.01, "{points:?}");
            }
        }
    }
}

#[test]
fn lanes_are_changed_on_a_slanting_piece_not_in_a_step_at_the_corner() {
    use crate::parts::vec3::dist;
    // Along x, along y, along x, along y; the two stretches in the middle are moved
    // differently across both of them: 5 towards z 0 and 5 away from it.
    let points = [[0.0, 0.0, 50.0], [300.0, 0.0, 50.0], [300.0, 400.0, 50.0], [600.0, 400.0, 50.0], [600.0, 800.0, 50.0]];
    let radii = [0.0, 30.0, 30.0, 30.0, 0.0];
    let offsets = [[0.0; 3], [0.0, 0.0, -5.0], [0.0, 0.0, 5.0], [0.0; 3]];
    let (laid, bends) = lay(&points, &radii, &offsets, &[], [[0.0; 3]; 2], [0.0; 2]);
    // The corner between them lies midway between their lanes; each comes onto its
    // lane behind the bend of that corner, 5.5 mm along for each mm aside.
    assert!(laid.iter().any(|q| dist(*q, [300.0, 400.0, 50.0]) < 0.01), "{laid:?}");
    assert!(laid.iter().any(|q| dist(*q, [300.0, 342.5, 45.0]) < 0.01) && laid.iter().any(|q| dist(*q, [357.5, 400.0, 55.0]) < 0.01), "{laid:?}");
    assert!(laid.windows(2).all(|s| dist(s[0], s[1]) > 50.0), "no step: {laid:?}");
    assert_eq!((laid[0], laid[laid.len() - 1]), (points[0], points[4]));
    // Bent round its corners it keeps its radius everywhere; stepping from lane to lane
    // at the corner it would not.
    assert_eq!(tight_bends(&fillet_each(&laid, &bends, 12), 30.0), Vec::new());
    let stepped = [[0.0, 0.0, 45.0], [300.0, 0.0, 45.0], [300.0, 0.0, 55.0], [300.0, 400.0, 55.0]];
    assert!(!tight_bends(&fillet_each(&stepped, &[0.0, 30.0, 30.0, 0.0], 12), 30.0).is_empty());
}

#[test]
fn a_way_leaves_its_end_point_straight_on() {
    use crate::parts::vec3::dist;
    // From a connection point 6 and 8 beside the cells its way out runs along (x 100,
    // z 50, 25 wide): routed from the point onto the grid, along y, then along x.
    let points = [[106.0, 0.0, 58.0], [100.0, 12.5, 50.0], [100.0, 200.0, 50.0], [400.0, 200.0, 50.0], [400.0, 600.0, 50.0]];
    let radii = [0.0, 20.0, 20.0, 20.0, 0.0];
    let (laid, _) = lay(&points, &radii, &[[0.0; 3]; 4], &[], [[0.0, 25.0, 0.0], [0.0; 3]], [0.0; 2]);
    // Straight out along y to its first corner, which lies on that line; the stretch
    // after it comes back onto the grid behind the bend; from there as it was routed.
    assert_eq!(laid[0], points[0]);
    assert!(dist(laid[1], [106.0, 200.0, 58.0]) < 0.01 && dist(laid[2], [170.0, 200.0, 50.0]) < 0.01, "{laid:?}");
    assert_eq!(laid[3..], points[3..]);
    // Without its direction it runs out the way the stretch after the slanting one does.
    assert_eq!(lay(&points, &radii, &[[0.0; 3]; 4], &[], [[0.0; 3]; 2], [0.0; 2]).0, laid);
    // A stretch too short to take that up is moved with the corner: the turn back in
    // 40 mm stays as wide as it was routed, the long stretch after it leans over.
    let back = [[106.0, 0.0, 58.0], [100.0, 12.5, 50.0], [100.0, 100.0, 50.0], [140.0, 100.0, 50.0], [140.0, -300.0, 50.0], [500.0, -300.0, 50.0]];
    let (laid, _) = lay(&back, &[0.0, 20.0, 20.0, 20.0, 20.0, 0.0], &[[0.0; 3]; 5], &[], [[0.0, 25.0, 0.0], [0.0; 3]], [0.0; 2]);
    assert!(dist(laid[1], [106.0, 100.0, 58.0]) < 0.01 && dist(laid[2], [146.0, 100.0, 58.0]) < 0.01, "{laid:?}");
    assert_eq!(laid[laid.len() - 2..], back[4..]);
}

#[test]
fn an_end_beside_its_way_out_comes_onto_it_as_the_routing_left_room() {
    use crate::parts::vec3::dist;
    // The way out runs a cell (25) beside the end point, along y.
    let lane = ([25.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    // A thin wire turns across onto it and on: an S-bend of two quarter turns.
    let s = onto_lane([0.0; 3], lane, [25.0, 300.0, 0.0], 10.0, 10.0, 0.0);
    assert!(dist(s[0], [0.0, 10.0, 0.0]) < 0.01 && dist(s[1], [25.0, 10.0, 0.0]) < 0.01, "{s:?}");
    // A stiff one leans over to it, which takes it no longer.
    let s = onto_lane([0.0; 3], lane, [25.0, 300.0, 0.0], 60.0, 60.0, 0.0);
    assert!(s[0] == s[1] && dist(s[0], [25.0, 25.0 / super::super::grid::LEAN, 0.0]) < 0.01, "{s:?}");
    // Without room before its first corner it runs straight to it; on the line there is
    // nothing to do.
    assert_eq!(onto_lane([0.0; 3], lane, [25.0, 20.0, 0.0], 10.0, 10.0, 0.0), [[0.0; 3]; 2]);
    assert_eq!(onto_lane([25.0, 0.0, 0.0], lane, [25.0, 300.0, 0.0], 10.0, 10.0, 0.0), [[25.0, 0.0, 0.0]; 2]);
    // With a 14 mm ferrule at the end it runs straight out first: the S-bend begins
    // behind it, and the stiff one does not lean over.
    let s = onto_lane([0.0; 3], lane, [25.0, 300.0, 0.0], 10.0, 10.0, 14.0);
    assert!(dist(s[0], [0.0, 24.0, 0.0]) < 0.01 && dist(s[1], [25.0, 24.0, 0.0]) < 0.01, "{s:?}");
    let s = onto_lane([0.0; 3], lane, [25.0, 300.0, 0.0], 60.0, 60.0, 14.0);
    assert!(s[0][0] == 0.0 && s[1][0] == 25.0 && s[0][1] - 12.5 > 14.0, "{s:?}");
}

#[test]
fn drawn_bends_tighter_than_the_radius_are_found() {
    use crate::parts::vec3::{dist, fillet};
    let corner = [[0.0, 0.0, 0.0], [300.0, 0.0, 0.0], [300.0, 300.0, 0.0]];
    assert_eq!(tight_bends(&fillet(&corner, 50.0, 8), 50.0), Vec::new());
    // Bent with half the radius, or not at all.
    let tight = tight_bends(&fillet(&corner, 25.0, 8), 50.0);
    assert!(!tight.is_empty() && tight[0].1 < 35.0 && dist(tight[0].0, corner[1]) < 30.0, "{tight:?}");
    let sharp = tight_bends(&corner, 50.0);
    assert!(sharp.len() == 1 && sharp[0].1 < 1.0, "{sharp:?}");
    // Ripples of a tenth of a millimetre are none.
    let ripple: Vec<V3> = (0..=60).map(|i| [10.0 * i as f32, if i % 2 == 0 { 0.1 } else { -0.1 }, 0.0]).collect();
    assert_eq!(tight_bends(&ripple, 50.0), Vec::new());
}

#[test]
fn the_ways_out_of_ends_with_a_direction_take_no_lanes() {
    // Three wires on terminals 6 mm apart, as far back, along y and forward again.
    let lines: Vec<Vec<V3>> = (0..3)
        .map(|i| {
            let x = 6.0 * i as f32;
            vec![[x, 0.0, 100.0], [x, 0.0, 20.0], [x, 400.0, 20.0], [x, 400.0, 100.0]]
        })
        .collect();
    let radii = [0.0, 20.0, 20.0, 0.0];
    let ways = |leave: [V3; 2]| -> Vec<Way> { lines.iter().map(|l| Way { points: l, radii: &radii, diameter: 10.0, rest: [0.0; 3], below: f32::INFINITY, steps: 4, held: false, tied: false, layer: 0, leave, straight: [0.0; 2] }).collect() };
    // Leaving their terminals straight back, they run to their lanes along y where
    // those begin; laid side by side there too, some would start along y earlier or later.
    let straight = spread_ways(&ways([[0.0, 0.0, -25.0]; 2]), 8.0, &[], &[], &[]);
    assert!(straight.iter().all(|(p, _)| p[1][1].abs() < 1e-3 && (p[p.len() - 2][1] - 400.0).abs() < 1e-3), "{straight:?}");
    let lanes = spread_ways(&ways([[0.0; 3]; 2]), 8.0, &[], &[], &[]);
    assert!(lanes.iter().any(|(p, _)| p[1][1].abs() > 1.0), "{lanes:?}");
}

#[test]
fn a_way_runs_straight_out_of_its_end_as_far_as_its_ferrule() {
    // Out of the terminal 20 mm along y, down to the plate and on along x: with a 14 mm
    // ferrule and a bend radius of 12 the bend at the first corner is tightened, so that
    // it begins behind the ferrule.
    let way = vec![[0.0, 0.0, 50.0], [0.0, 20.0, 50.0], [0.0, 20.0, 10.0], [300.0, 20.0, 10.0]];
    let (mut points, mut radii) = (way.clone(), vec![0.0, 12.0, 12.0, 0.0]);
    straight_out(&mut points, &mut radii, 14.0, false);
    assert_eq!(points, way);
    assert!((radii[1] - 6.0).abs() < 1e-3, "{radii:?}");
    let drawn = fillet_each(&points, &radii, 8);
    let (head, _) = crate::parts::vec3::split_at(&drawn, 14.0);
    assert!(head.iter().all(|q| q[0] == 0.0 && (q[2] - 50.0).abs() < 1e-4), "{head:?}");
    // Where the corner may move, it moves on behind the ferrule and the bend, the one
    // below it as far: the way on along x begins beside where it began.
    let (mut points, mut radii) = (way.clone(), vec![0.0, 12.0, 12.0, 0.0]);
    straight_out(&mut points, &mut radii, 14.0, true);
    assert_eq!(&points[1..], [[0.0, 26.0, 50.0], [0.0, 26.0, 10.0], [300.0, 20.0, 10.0]]);
    assert_eq!(radii[1], 12.0);
    // Without bend radii: just behind the ferrule.
    let mut points = vec![[0.0, 0.0, 50.0], [0.0, 8.0, 50.0], [0.0, 8.0, 10.0], [300.0, 8.0, 10.0]];
    straight_out(&mut points, &mut [], 14.0, true);
    assert_eq!(points[1], [0.0, 14.5, 50.0]);
    // Long enough, or nothing that does not bend: as it was.
    let long = vec![[0.0, 0.0, 50.0], [0.0, 40.0, 50.0], [0.0, 40.0, 10.0]];
    let (mut points, mut radii) = (long.clone(), vec![0.0, 12.0, 0.0]);
    straight_out(&mut points, &mut radii, 14.0, true);
    assert_eq!((points, radii), (long.clone(), vec![0.0, 12.0, 0.0]));
    let (mut points, mut radii) = (way.clone(), vec![0.0, 12.0, 12.0, 0.0]);
    straight_out(&mut points, &mut radii, 0.0, true);
    assert_eq!((points, radii), (way, vec![0.0, 12.0, 12.0, 0.0]));
}

#[test]
fn a_way_laid_out_moves_its_corner_behind_its_ferrule_only_into_free_space() {
    // Planned out of the terminal along y: the corner moves on behind the ferrule, but
    // not into a box in front of it nor into a cable duct; there the bend is tightened
    // instead.
    let way = vec![[0.0, 0.0, 50.0], [0.0, 20.0, 50.0], [0.0, 20.0, 10.0], [300.0, 20.0, 10.0]];
    let radii = [0.0, 12.0, 12.0, 0.0];
    let ways = [Way { points: &way, radii: &radii, diameter: 2.0, rest: [0.0; 3], below: f32::INFINITY, steps: 4, held: false, tied: false, layer: 0, leave: [[0.0, 1.0, 0.0], [0.0; 3]], straight: [14.0, 0.0] }];
    let furthest = |obstacles: &[(V3, V3)], channels: &[Channel]| {
        let laid = lay_out(&ways, 8.0, obstacles, channels, &[], &|_, _| true).expect("not stopped");
        laid[0].iter().filter(|q| q[0].abs() < 1.0 && q[2] > 12.0).map(|q| q[1]).fold(0.0, f32::max)
    };
    assert!(furthest(&[], &[]) > 25.0);
    let in_front = ([-5.0, 22.0, 0.0], [5.0, 40.0, 60.0]);
    assert!(furthest(&[in_front], &[]) <= 20.0 + 1e-3);
    // Moved on, the corner would stand at y 26: inside a duct whose inside begins at 24,
    // and in the wall (2 thick) of one whose inside begins at 28.
    let duct = |y: f32| Channel { inside: ([-20.0, y, 0.0], [20.0, y + 60.0, 60.0]), floor: [0.0, 0.0, 1.0], rim: 18.0, wall: 2.0, from_floor: true };
    assert!(furthest(&[], &[duct(24.0)]) <= 20.0 + 1e-3);
    assert!(furthest(&[], &[duct(28.0)]) <= 20.0 + 1e-3);
}

#[test]
fn cable_ties_sit_on_the_straight_stretches_of_a_bundle() {
    // 400 mm, a corner, 60 mm, a corner, 40 mm: clear of the bends by 30 mm, no further
    // apart than 150 mm.
    let way = [[0.0, 0.0, 0.0], [400.0, 0.0, 0.0], [400.0, 60.0, 0.0], [400.0, 60.0, 40.0]];
    let ties = tie_points(&way, 30.0, 150.0);
    let along: Vec<f32> = ties.iter().filter(|q| q[1] == 0.0).map(|q| q[0]).collect();
    assert_eq!(along.len(), 4, "{ties:?}");
    assert!((along[0] - 30.0).abs() < 1e-3 && (along[3] - 370.0).abs() < 1e-3 && along.windows(2).all(|w| w[1] - w[0] <= 150.0), "{along:?}");
    // One in the middle of the stretch just long enough, none on the one too short.
    assert_eq!(ties.len(), 5, "{ties:?}");
    assert!(dist(ties[4], [400.0, 30.0, 0.0]) < 1e-3, "{ties:?}");
    assert!(tie_points(&way[2..], 30.0, 150.0).is_empty());
}

#[test]
fn the_way_of_a_bundle_follows_its_routes() {
    // Two routes share the stretch along x at y = 37.5: the bundle is traced through
    // cells of 25 mm (its points lie on their corners), its way lies on the routes.
    let a = item("A", Class::Control, 3.0, vec![[12.5, 37.5, 0.0], [312.5, 37.5, 0.0], [312.5, 237.5, 0.0]]);
    let b = item("B", Class::Control, 3.0, vec![[112.5, 137.5, 0.0], [112.5, 37.5, 0.0], [312.5, 37.5, 0.0], [312.5, -62.5, 0.0]]);
    let items = [a, b];
    let (bundles, _) = find(&items, 25.0);
    assert_eq!(bundles.len(), 1);
    assert!(bundles[0].points.iter().all(|q| q[1] == 50.0), "{:?}", bundles[0].points);
    let (enclosure, way) = way_of(&bundles[0], &items, 25.0);
    assert_eq!(enclosure, Some(0));
    assert_eq!(way[..2], [[112.5, 37.5, 0.0], [312.5, 37.5, 0.0]], "{way:?}");
    // (No further on round the corner than half a cell.)
    assert!(way.len() <= 3 && way.iter().all(|q| (q[1] - 37.5).abs() <= 12.5), "{way:?}");
}

/// Where the polyline passes the plane `at` across `axis`.
fn passing(points: &[V3], axis: usize, at: f32) -> V3 {
    let s = points.windows(2).find(|s| (s[0][axis] - at) * (s[1][axis] - at) <= 0.0 && s[0][axis] != s[1][axis]).expect("passes");
    add(s[0], scale(sub(s[1], s[0]), (at - s[0][axis]) / (s[1][axis] - s[0][axis])))
}

#[test]
fn ways_tied_into_a_bundle_lie_in_a_square() {
    // Four ways along the plate (z up from it), 60 mm in front of it: side by side in
    // rows away from the plate as deep as they lie in front of it, in one stack; tied
    // into a bundle, in a square of two by two.
    let line = [[0.0, -50.0, 60.0], [0.0, 0.0, 60.0], [300.0, 0.0, 60.0], [300.0, -50.0, 60.0]];
    let places = |tied: bool| -> (Vec<i32>, Vec<i32>) {
        let ways: Vec<Way> = (0..4).map(|_| Way { points: &line, radii: &[], diameter: 3.0, rest: [0.0, 0.0, 1.0], below: 40.0, steps: 2, held: false, tied, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
        let laid = spread_ways(&ways, 25.0, &[], &[], &[]);
        let at: Vec<V3> = laid.iter().map(|(p, _)| passing(p, 0, 150.0)).collect();
        let distinct = |k: usize| {
            let mut v: Vec<i32> = at.iter().map(|q| (q[k] * 10.0).round() as i32).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        (distinct(1), distinct(2))
    };
    let (across, away) = places(false);
    assert_eq!((across.len(), away.len()), (1, 4));
    let (across, away) = places(true);
    assert_eq!((across.len(), away.len()), (2, 2));
    assert_eq!((across[1] - across[0], away[1] - away[0]), (40, 40));
}

#[test]
fn ways_that_follow_one_another_in_a_bundle_share_a_lane() {
    // One way all along, one with it over its first third and one over its last: two
    // lanes, the short ones on the same one.
    let long = [[-100.0, -50.0, 0.0], [-100.0, 0.0, 0.0], [700.0, 0.0, 0.0], [700.0, -50.0, 0.0]];
    let first = [[0.0, -50.0, 0.0], [0.0, 0.0, 0.0], [200.0, 0.0, 0.0], [200.0, 100.0, 0.0]];
    let last = [[400.0, 100.0, 0.0], [400.0, 0.0, 0.0], [600.0, 0.0, 0.0], [600.0, -50.0, 0.0]];
    let radii = [0.0, 10.0, 10.0, 0.0];
    let lines: [&[V3]; 3] = [&long, &first, &last];
    let ways: Vec<Way> = lines.iter().map(|l| Way { points: l, radii: &radii, diameter: 4.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: true, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let laid = spread_ways(&ways, 25.0, &[], &[], &[]);
    let at = [passing(&laid[0].0, 0, 100.0), passing(&laid[1].0, 0, 100.0), passing(&laid[0].0, 0, 500.0), passing(&laid[2].0, 0, 500.0)];
    // Apart by their thickness and a millimetre where two run together.
    assert!((dist(at[0], at[1]) - 5.0).abs() < 0.01 && (dist(at[2], at[3]) - 5.0).abs() < 0.01, "{at:?}");
    // The two short ones lie on one lane: the same place across the bundle, on the
    // side they turn to (+y).
    assert!((at[1][1] - at[3][1]).abs() < 0.01 && (at[1][2] - at[3][2]).abs() < 0.01, "{at:?}");
    assert!(at[1][1] > at[0][1] + 4.9, "{at:?}");
}

#[test]
fn a_bundle_of_ways_tied_together_turns_as_one() {
    // Three ways along x, round a corner and on along y, all on one line: on their
    // lanes none crosses another, the one inside the bend stays inside.
    let line = [[0.0, -100.0, 0.0], [0.0, 0.0, 0.0], [300.0, 0.0, 0.0], [300.0, 300.0, 0.0], [600.0, 300.0, 0.0]];
    let radii = [0.0, 12.0, 12.0, 12.0, 0.0];
    let ways: Vec<Way> = (0..3).map(|_| Way { points: &line, radii: &radii, diameter: 3.0, rest: [0.0, 0.0, 1.0], below: 0.0, steps: 2, held: false, tied: true, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let laid = spread_ways(&ways, 25.0, &[], &[], &[]);
    let before: Vec<f32> = laid.iter().map(|(p, _)| passing(p, 0, 150.0)[1]).collect();
    let after: Vec<f32> = laid.iter().map(|(p, _)| passing(p, 1, 150.0)[0]).collect();
    for i in 0..3 {
        for j in 0..3 {
            // Further inside the bend (towards +y) before it: further inside (towards
            // -x) after it.
            if before[i] > before[j] + 0.1 {
                assert!(after[i] < after[j] - 0.1, "{before:?} {after:?}");
            }
        }
    }
    let mut lanes = before.clone();
    lanes.sort_by(f32::total_cmp);
    assert!(lanes.windows(2).all(|w| w[1] - w[0] > 3.9), "{before:?}");
}

#[test]
fn a_way_comes_onto_its_lane_in_a_bundle_on_a_slanting_piece() {
    // Out of its connection point straight on in line with it (its ferrule: 12 mm),
    // then over to the lane of the bundle 10 mm aside, where the stretch is long
    // enough; on a short one the lane is moved with the end point as for a way alone.
    let points = [[10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 400.0, 0.0], [200.0, 400.0, 0.0]];
    let radii = [0.0, 10.0, 10.0, 0.0];
    let leave = [[0.0, 25.0, 0.0], [0.0; 3]];
    let (laid, _) = lay(&points, &radii, &[[0.0; 3]; 3], &[false, true, false], leave, [12.0, 0.0]);
    assert_eq!(laid[0], points[0]);
    assert!(laid[1][0] == 10.0 && laid[1][1] >= 12.0, "{laid:?}");
    assert!(laid[2][0] == 0.0 && (laid[2][1] - laid[1][1] - LANE_CHANGE * 10.0).abs() < 0.01, "{laid:?}");
    assert_eq!(laid[laid.len() - 2], [0.0, 400.0, 0.0]);
    // Alone, the lane is moved with the end point.
    let (alone, _) = lay(&points, &radii, &[[0.0; 3]; 3], &[], leave, [12.0, 0.0]);
    assert!(alone[1][0] == 10.0 && alone[1][1] > 300.0, "{alone:?}");
    let short = [[10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 60.0, 0.0], [200.0, 60.0, 0.0]];
    let (laid, _) = lay(&short, &radii, &[[0.0; 3]; 3], &[false, true, false], leave, [12.0, 0.0]);
    assert!(laid.iter().all(|q| q[0] >= 9.99), "{laid:?}");
}

#[test]
fn a_way_laid_by_hand_goes_over_the_walls_of_a_duct_only() {
    // A duct along x, 40 mm wide, closed up to 15 mm above its floor.
    let c = Channel { inside: ([0.0, 0.0, 2.0], [400.0, 40.0, 60.0]), floor: [0.0, 0.0, 1.0], rim: 15.0, wall: 2.0, from_floor: true };
    let over = 2.0 + 15.0 + 3.0 + 1.0;
    // In at its open end along the floor, out through a side wall.
    let way = [[-100.0, 20.0, 6.0], [300.0, 20.0, 6.0], [300.0, 200.0, 6.0]];
    let (points, radii) = over_walls(&way, &[10.0; 3], 3.0, &[c]);
    assert_eq!(points.len(), radii.len());
    assert_eq!((points[0], points[points.len() - 1]), (way[0], way[2]));
    let height = |x: f32, y: f32| {
        let s = points.windows(2).find(|s| (0..2).all(|k| [x, y][k] >= s[0][k].min(s[1][k]) - 0.01 && [x, y][k] <= s[0][k].max(s[1][k]) + 0.01)).unwrap();
        let (t, l) = (dist([x, y, 0.0], [s[0][0], s[0][1], 0.0]), dist([s[0][0], s[0][1], 0.0], [s[1][0], s[1][1], 0.0]));
        s[0][2] + (s[1][2] - s[0][2]) * t / l.max(1e-3)
    };
    assert_eq!((height(0.0, 20.0), height(200.0, 20.0)), (6.0, 6.0));
    assert!((height(300.0, 40.0) - over).abs() < 0.01 && (height(300.0, 42.0) - over).abs() < 0.01);
    // Across it from wall to wall, and above its rim as it is.
    let (across, _) = over_walls(&[[100.0, -100.0, 6.0], [100.0, 150.0, 6.0]], &[0.0; 2], 3.0, &[c]);
    assert!(across.len() == 4 && (across[1][2] - over).abs() < 0.01 && (across[2][2] - over).abs() < 0.01, "{across:?}");
    let high = [[100.0, 20.0, 30.0], [100.0, 150.0, 30.0]];
    assert_eq!(over_walls(&high, &[0.0; 2], 3.0, &[c]).0, high);
}

#[test]
fn a_way_lies_on_the_floor_of_a_duct_between_its_walls() {
    // Two ducts meeting in a T, closed up to 18 above their floor: in through the side of
    // the first one, along it, out of its open end through the side of the second one,
    // along that and out of its side.
    let line = vec![[535.0, 625.0, 57.5], [535.0, 745.0, 57.5], [745.0, 745.0, 57.5], [745.0, 1200.0, 57.5], [900.0, 1200.0, 57.5]];
    let first = Channel { inside: ([107.0, 707.0, 22.0], [695.0, 783.0, 97.0]), floor: [0.0, 0.0, 1.0], rim: 18.0, wall: 2.0, from_floor: true };
    let second = Channel { inside: ([707.0, 107.0, 22.0], [783.0, 1800.0, 97.0]), floor: [0.0, 0.0, 1.0], rim: 18.0, wall: 2.0, from_floor: true };
    let way = Way { points: &line, radii: &[0.0, 25.0, 25.0, 25.0, 0.0], diameter: 4.8, rest: [0.0, 0.0, 1.0], below: 30.0, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let laid = lay_out(&[way], 8.0, &[], &[first, second], &[], &|_, _| true).unwrap().remove(0);
    let height = |k: usize, at: f32, from: f32| laid.windows(2).filter(|s| s[0][1 - k] > from && (s[0][k] - at) * (s[1][k] - at) <= 0.0).map(|s| s[0][2].min(s[1][2])).fold(f32::INFINITY, f32::min);
    let lane = 22.0 + 2.4 + FLOOR_GAP;
    assert!(laid.iter().all(|q| q[2] > lane - 0.1), "{laid:?}");
    // On the floor in the middle of both, over the rim in the walls.
    assert!((height(0, 621.0, 0.0) - lane).abs() < 1.0 && (height(1, 1000.0, 700.0) - lane).abs() < 0.2, "{laid:?}");
    assert!(height(0, 706.0, 0.0) > 42.4 && height(1, 706.0, 500.0) > 42.4 && height(0, 784.0, 0.0) > 42.4, "{laid:?}");
}

#[test]
fn a_way_of_a_lower_layer_lies_under_the_others_in_a_duct() {
    // Four wires with room for all of them side by side: on the floor. The third one put
    // under the others alone in the lowest row, over them alone in the highest one.
    let line = vec![[50.0, 200.0, 30.0], [50.0, 20.0, 30.0], [450.0, 20.0, 30.0], [450.0, 200.0, 30.0]];
    let duct = Channel { inside: ([0.0, 0.0, 2.0], [500.0, 40.0, 60.0]), floor: [0.0, 0.0, 1.0], rim: 15.0, wall: 2.0, from_floor: true };
    let heights = |layer: i32| -> Vec<f32> {
        let ways: Vec<Way> = (0..4).map(|i| Way { points: &line, radii: &[0.0, 10.0, 10.0, 0.0], diameter: 4.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: if i == 2 { layer } else { 0 }, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
        spread_ways(&ways, 8.0, &[], &[duct], &[]).iter().map(|(p, _)| p.windows(2).find(|s| s[0][0] <= 250.0 && s[1][0] > 250.0).map(|s| s[0][2] + (s[1][2] - s[0][2]) * (250.0 - s[0][0]) / (s[1][0] - s[0][0])).unwrap()).collect()
    };
    let low = heights(0)[0];
    assert!(heights(0).iter().all(|h| (h - low).abs() < 0.01), "{:?}", heights(0));
    let (under, over) = (heights(-1), heights(1));
    assert!([0, 1, 3].iter().all(|&i| under[i] >= under[2] + 4.0 && over[i] <= over[2] - 4.0), "{under:?} {over:?}");
}

#[test]
fn ways_that_cross_at_the_wall_of_a_duct_pass_over_one_another() {
    // Out of a duct along y through its side into one along x: the thick way lies beyond
    // the thin one in the first duct and on the near side in the second one, so they cross
    // at the walls.
    let thin = vec![[60.0, 300.0, 30.0], [10.0, 300.0, 30.0], [10.0, 20.0, 30.0], [400.0, 20.0, 30.0], [400.0, -60.0, 30.0]];
    let thick = vec![[-60.0, 300.0, 30.0], [30.0, 300.0, 30.0], [30.0, 10.0, 30.0], [420.0, 10.0, 30.0], [420.0, 90.0, 30.0]];
    let first = Channel { inside: ([0.0, -20.0, 2.0], [40.0, 400.0, 80.0]), floor: [0.0, 0.0, 1.0], rim: 15.0, wall: 2.0, from_floor: true };
    let second = Channel { inside: ([44.0, 0.0, 2.0], [500.0, 40.0, 80.0]), floor: [0.0, 0.0, 1.0], rim: 15.0, wall: 2.0, from_floor: true };
    let way = |line, diameter| Way { points: line, radii: &[0.0, 8.0, 8.0, 8.0, 0.0], diameter, rest: [0.0, 0.0, 1.0], below: 30.0, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let laid = spread_ways(&[way(&thin, 2.4), way(&thick, 6.0)], 8.0, &[], &[first, second], &[]);
    let least = laid[0].0.windows(2).flat_map(|s| laid[1].0.windows(2).map(move |t| segment_gap_for_test(s[0], s[1], t[0], t[1]))).fold(f32::INFINITY, f32::min);
    let crossed = laid[0].0.windows(2).any(|s| laid[1].0.windows(2).any(|t| crossing(s, t, [0.0, 0.0, 1.0])));
    assert!(crossed && least >= 4.2, "{least}: {laid:?}");
}

#[test]
fn ways_apart_from_each_other_in_a_duct_do_not_share_a_lane() {
    let duct = Channel { inside: ([0.0, 0.0, 2.0], [500.0, 40.0, 60.0]), floor: [0.0, 0.0, 1.0], rim: 15.0, wall: 2.0, from_floor: true };
    let lines = [8.0, 32.0].map(|y| vec![[50.0, 200.0, 30.0], [50.0, y, 30.0], [450.0, y, 30.0], [450.0, 200.0, 30.0]]);
    let ways: Vec<Way> = lines.iter().map(|line| Way { points: line, radii: &[0.0, 10.0, 10.0, 0.0], diameter: 4.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
    let at: Vec<V3> = spread_ways(&ways, 8.0, &[], &[duct], &[]).iter().map(|(p, _)| passing(p, 0, 250.0)).collect();
    assert!(dist(at[0], at[1]) >= 4.0 && at.iter().all(|q| (q[2] - 4.5).abs() < 0.1), "{at:?}");
}

#[test]
fn a_way_that_turns_back_on_itself_stays_where_it_was_routed() {
    // Down a duct to its end and back up a little on the same line, another way beside it.
    let line = |y: f32| vec![[y, -100.0, 0.0], [y, y, 0.0], [300.0, y, 0.0], [252.0, y, 0.0], [252.0, 100.0, 0.0]];
    let lines = [line(0.0), line(1.0)];
    let way = |line| Way { points: line, radii: &[0.0, 9.5, 9.5, 9.5, 0.0], diameter: 2.4, rest: [0.0, 0.0, 1.0], below: 30.0, steps: 2, held: false, tied: false, layer: 0, leave: [[0.0; 3]; 2], straight: [0.0; 2] };
    let ways: Vec<Way> = lines.iter().map(|l| way(l)).collect();
    for (p, _) in spread_ways(&ways, 8.0, &[], &[], &[]) {
        assert!(p.iter().flatten().all(|v| v.abs() < 350.0), "{p:?}");
    }
    let mut points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [-50.0, 0.0, 0.0], [-50.0, 80.0, 0.0]];
    let mut radii = vec![0.0, 9.5, 9.5, 0.0];
    straight_out(&mut points, &mut radii, 14.0, true);
    assert!(points.iter().flatten().all(|v| v.abs() < 100.0) && radii.iter().all(|r| (0.0..=9.5).contains(r)), "{points:?} {radii:?}");
}

#[test]
fn ways_lie_as_high_as_they_were_routed_in_a_duct_not_filled_from_its_floor() {
    // In through the side of a duct closed up to 20 above its floor, along it at 40 and out: alone, two together, and
    // two of them with a layer, which fills the duct from its floor up.
    let line = vec![[50.0, -50.0, 40.0], [50.0, 20.0, 40.0], [450.0, 20.0, 40.0], [450.0, 90.0, 40.0]];
    let duct = Channel { inside: ([0.0, 0.0, 0.0], [500.0, 40.0, 70.0]), floor: [0.0, 0.0, 1.0], rim: 20.0, wall: 0.0, from_floor: false };
    let heights = |layers: &[i32], duct: Channel| -> Vec<f32> {
        let ways: Vec<Way> = layers.iter().map(|&layer| Way { points: &line, radii: &[0.0; 4], diameter: 4.0, rest: [0.0; 3], below: f32::INFINITY, steps: 2, held: false, tied: false, layer, leave: [[0.0; 3]; 2], straight: [0.0; 2] }).collect();
        spread_ways(&ways, 8.0, &[], &[duct], &[]).iter().map(|(p, _)| passing(p, 0, 250.0)[2]).collect()
    };
    assert_eq!(heights(&[0], duct), [40.0]);
    assert!(heights(&[0, 0], duct).iter().all(|z| (z - 40.0).abs() < 0.1), "{:?}", heights(&[0, 0], duct));
    let low = 2.0 + FLOOR_GAP + 0.1;
    for floor in [heights(&[0, 0], Channel { from_floor: true, ..duct }), heights(&[0, 1], duct)] {
        assert!(floor[0] < low, "{floor:?}");
    }
}

/// Cores out of one sheath, beside each other in it: one that begins a little lower than the
/// corner above it is no way back.
#[test]
fn every_core_of_a_cable_bends_into_its_terminal_with_its_radius() {
    let (duct, block) = (([319.5, 386.0, 24.5], [595.3, 413.0, 103.0]), ([330.0, 302.9, 37.5], [377.2, 375.1, 72.8]));
    let duct = Channel { inside: duct, floor: [0.0, 0.0, 1.0], rim: 20.8, wall: 2.0, from_floor: false };
    let points: Vec<Vec<V3>> = [(342.1, 400.0), (347.3, 402.9), (352.5, 401.8), (357.7, 398.2), (362.9, 397.1)]
        .iter()
        .map(|&(x, y)| vec![[354.0, y, 30.5], [x, 400.0, 87.0], [x, 367.7, 87.0], [x, 367.7, 72.8]])
        .collect();
    let radii = [0.0, 14.0, 14.0, 0.0];
    let ways: Vec<Way> = points
        .iter()
        .map(|p| Way { points: p, radii: &radii, diameter: 3.5, rest: [0.0, 0.0, 1.0], below: 60.0, steps: 6, held: false, tied: false, layer: 0, leave: [[0.0; 3], [0.0, 0.0, 5.0]], straight: [0.0, 14.1] })
        .collect();
    for (k, w) in lay_out(&ways, 5.0, &[block], &[duct], &[([0.0; 3], [1600.0, 700.0, 400.0])], &|_, _| true).unwrap().iter().enumerate() {
        let top = w.iter().map(|q| q[2]).fold(0.0, f32::max);
        assert!(top > 100.0, "core {k} lies at {top}: {w:?}");
        assert!(tight_bends(&w[w.len() / 2..], 13.0).is_empty(), "core {k}: {:?}", tight_bends(w, 13.0));
    }
}
