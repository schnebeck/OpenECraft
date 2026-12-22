use super::*;
use crate::model::manufacturing::BarHole;
use crate::model::panel::ClassRule;
use crate::panel::{validate, Finding};

fn bar(id: u64, name: &str, segments: Vec<f32>, bends: Vec<Bend>) -> CopperBar {
    CopperBar { id, enclosure: "+B1".into(), name: name.into(), width: 20.0, thickness: 5.0, count: 1, segments, bends, ..Default::default() }
}

fn up90() -> Vec<Bend> {
    vec![Bend { angle: 90.0, ..Default::default() }]
}

fn close(a: V3, b: V3) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3)
}

/// Volume of triangles wound like a placed model, after turning y up as the exports do.
fn volume(tris: &[Tri]) -> f32 {
    tris.iter()
        .map(|t| {
            let [a, b, c] = t.map(|q| [q[0], -q[1], q[2]]);
            dot(a, cross(b, c)) / 6.0
        })
        .sum()
}

fn enclosure() -> Enclosure {
    Enclosure { name: "+B1".into(), width: 800.0, height: 1000.0, depth: 400.0, ..Default::default() }
}

#[test]
fn bars_turn_about_their_bends_to_their_outer_dimensions() {
    let rules = BarRules::default();
    // Flat-wise up: inner radius 5 (the thickness), setback 10, centre line at 7.5.
    let s = sections(&bar(1, "L1", vec![100.0, 100.0], up90()), &rules);
    assert_eq!(s.len(), 3);
    assert_eq!(s[1].len(), 7, "90° in steps of 15°");
    assert!(close(s[0][1].at, [90.0, 0.0, 0.0]));
    let end = s[2][1];
    assert!(close(end.at, [97.5, 0.0, 97.5]), "{:?}", end.at);
    assert!(close(end.along, [0.0, 0.0, 1.0]) && close(end.up, [-1.0, 0.0, 0.0]) && close(end.across, [0.0, 1.0, 0.0]));
    // Edgewise to the lower edge with a radius of 20 mm: setback 40, centre line at 30.
    let edge = bar(2, "N", vec![100.0, 100.0], vec![Bend { angle: -90.0, edgewise: true, radius: 20.0 }]);
    let end = *sections(&edge, &rules).last().unwrap().last().unwrap();
    assert!(close(end.at, [90.0, -90.0, 0.0]), "{:?}", end.at);
    assert!(close(end.along, [0.0, -1.0, 0.0]) && close(end.up, [0.0, 0.0, 1.0]));
    // The flat pattern is developed with the same setbacks.
    assert_eq!(crate::manufacturing::bars::bend_allowance(5.0, 5.0, 90.0, 0.0).1, setback(5.0, 5.0, 90.0));
}

#[test]
fn a_placed_bar_is_a_closed_solid_bent_towards_the_door() {
    let (e, rules) = (enclosure(), BarRules::default());
    let mut straight = bar(1, "L1", vec![100.0], Vec::new());
    assert!(mesh(&e, &straight, &rules).is_empty(), "not placed");
    let place = BarPlace { at: [100.0, 200.0, 2.5], ..Default::default() };
    straight.place = Some(place.clone());
    let tris = mesh(&e, &straight, &rules);
    assert_eq!(tris.len(), 12);
    assert!((volume(&tris) - 10_000.0).abs() < 1.0, "{}", volume(&tris));
    // Across upwards on the plate: a bend up turns the bar towards the door.
    let mut l = bar(2, "L2", vec![100.0, 100.0], up90());
    l.place = Some(place);
    let start = face_point(&e, Face::Plate, [100.0, 200.0, 2.5]);
    let end = placed(&e, &l, &rules)[0].last().unwrap().last().unwrap().at;
    assert!(close(end, add(start, [97.5, 0.0, 97.5])), "{end:?}");
    let exact = 100.0 * (180.0 + 7.5 * std::f32::consts::FRAC_PI_2);
    let v = volume(&mesh(&e, &l, &rules));
    assert!(v > 0.99 * exact && v < exact + 1.0, "{v} of {exact}");
    // The bars of a count one pitch apart.
    l.count = 3;
    l.place.as_mut().unwrap().pitch = [0.0, 60.0, 0.0];
    let all = placed(&e, &l, &rules);
    assert_eq!(all.len(), 3);
    assert!(close(all[2][0][0].at, add(start, [0.0, 120.0, 0.0])));
}

fn device(id: u64, tag: &str, x: f32, y: f32, w: f32, h: f32) -> PanelItem {
    PanelItem { id, kind: ItemKind::Device, tag: tag.into(), x, y, w, h, d: 80.0, ..Default::default() }
}

fn findings(prj: &Project, kind: CheckKind) -> Vec<Finding> {
    validate(prj, &prj.layout.enclosures[0]).into_iter().filter(|f| f.kind == kind).collect()
}

#[test]
fn placed_bars_are_checked_against_the_items_and_each_other() {
    let mut prj = Project::default();
    let mut e = enclosure();
    // Crossed by L1; at L1's end (above and below its middle); under L1, needing air above.
    e.items = vec![
        device(9001, "-Q1", 300.0, 150.0, 60.0, 100.0),
        device(9002, "-Q2", 485.0, 170.0, 60.0, 30.0),
        PanelItem { part: "X.AIR".into(), ..device(9003, "-T1", 380.0, 230.0, 40.0, 40.0) },
        device(9004, "-Q3", 485.0, 200.0, 60.0, 30.0),
    ];
    prj.parts.push(crate::parts::Part { number: "X.AIR".into(), tech_data: "Clearance: 50".into(), ..Default::default() });
    prj.layout.enclosures.push(e);
    let at = |x: f32, y: f32, along: [f32; 3]| Some(BarPlace { at: [x, y, 2.5], along, across: if along[0] != 0.0 { [0.0, -1.0, 0.0] } else { [1.0, 0.0, 0.0] }, ..Default::default() });
    // L1 from x 100 to 500 at y 200; L2 down across it at x 200; L3 not placed.
    let mut l1 = bar(7001, "L1", vec![400.0], Vec::new());
    l1.place = at(100.0, 200.0, [1.0, 0.0, 0.0]);
    let mut l2 = bar(7002, "L2", vec![300.0], Vec::new());
    l2.place = at(200.0, 50.0, [0.0, 1.0, 0.0]);
    // L4 has no segments (a file may hold one).
    let l4 = CopperBar { place: at(300.0, 600.0, [1.0, 0.0, 0.0]), ..bar(7004, "L4", Vec::new(), Vec::new()) };
    prj.layout.manufacturing.bars = vec![l1, l2, bar(7003, "L3", vec![300.0], Vec::new()), l4];
    let hits = |prj: &Project| -> Vec<Vec<u64>> { findings(prj, CheckKind::Collision).into_iter().map(|f| f.items).collect() };
    assert_eq!(hits(&prj), [vec![7001, 9001], vec![7001, 9002], vec![7001, 9004], vec![7001, 7002]]);
    let collision = findings(&prj, CheckKind::Collision).into_iter().map(|f| f.message).collect::<Vec<_>>();
    assert_eq!((collision[0].as_str(), collision[3].as_str()), ("+B1: copper bar L1 collides with -Q1", "+B1: copper bar L1 collides with copper bar L2"));
    let air: Vec<Vec<u64>> = findings(&prj, CheckKind::Ventilation).into_iter().map(|f| f.items).collect();
    assert_eq!(air, [vec![9003, 7001]]);
    // L1 joined to -T1 at its start and to -Q2 at its end: its joint at -Q2 is not
    // checked against -Q2 (but against -Q3), and it may run through the clearance of -T1.
    // L2 joined to L1 on top of it.
    {
        let pl = prj.layout.manufacturing.bars[0].place.as_mut().unwrap();
        (pl.start_joint, pl.end_joint) = ("-T1".into(), "-Q2".into());
        prj.layout.manufacturing.bars[1].place = Some(BarPlace { start_joint: "L1".into(), ..at(200.0, 205.0, [0.0, 1.0, 0.0]).unwrap() });
    }
    assert_eq!(hits(&prj), [vec![7001, 9001], vec![7001, 9004]]);
    assert!(findings(&prj, CheckKind::Ventilation).is_empty());
    // Nor to the distances of the class rules to what they are joined to, only to others.
    prj.layout.checks.classes = vec![ClassRule::distance(CLASS, "control", 30.0), ClassRule::distance(CLASS, CLASS, 100.0)];
    assert!(findings(&prj, CheckKind::ClassDistance).is_empty());
    prj.layout.manufacturing.bars[0].place.as_mut().unwrap().start_joint.set("");
    let near: Vec<Vec<u64>> = findings(&prj, CheckKind::ClassDistance).into_iter().map(|f| f.items).collect();
    assert_eq!(near, [vec![7001, 9003]]);
    // A class rule that lets bars and devices overlap; distances between the bars.
    prj.layout.manufacturing.bars[1].place = at(200.0, 260.0, [0.0, 1.0, 0.0]);
    prj.layout.checks.classes = vec![ClassRule { a: CLASS.into(), b: "control".into(), ignore: true, distance: 0.0 }, ClassRule::distance(CLASS, CLASS, 100.0)];
    assert!(findings(&prj, CheckKind::Collision).is_empty());
    let apart: Vec<String> = findings(&prj, CheckKind::ClassDistance).into_iter().map(|f| f.message).collect();
    assert_eq!(apart, ["+B1: L1 (Busbar system) and L2 (Busbar system) are 50 mm apart, at least 100 mm required"]);
}

#[test]
fn joints_reach_over_the_end_holes_and_on_into_a_bend() {
    let rules = BarRules::default();
    let mut b = bar(1, "L1", vec![100.0, 100.0], up90());
    assert_eq!([0, 1].map(|k| joint_length(&b, &rules, k)), [20.0, 20.0], "the bar's width without holes");
    b.end_holes = 9.0;
    assert_eq!(joint_length(&b, &rules, 0), 24.5);
    // A second hole of the joint at the start; one of the end segment too far from its end.
    b.holes = vec![BarHole { segment: 0, at: 40.0, diameter: 9.0, ..Default::default() }, BarHole { segment: 1, at: 20.0, diameter: 9.0, ..Default::default() }];
    assert_eq!([0, 1].map(|k| joint_length(&b, &rules, k)), [44.5, 24.5]);
    // A joint longer than the first stretch (90 mm) reaches into the bend.
    let c = chain(&sections(&b, &rules));
    let length = |c: &[Section]| c.windows(2).map(|w| dot(sub(w[1].at, w[0].at), sub(w[1].at, w[0].at)).sqrt()).sum::<f32>();
    let rest = trim(&c, [95.0, 0.0]);
    assert!((length(&c) - length(&rest) - 95.0).abs() < 1e-3, "{} {}", length(&c), length(&rest));
    assert!(rest[0].at[0] > 90.0 && rest[0].at[2] > 0.0, "{:?}", rest[0].at);
    assert!(close(rest.last().unwrap().at, c.last().unwrap().at));
    assert!(trim(&c, [150.0, 100.0]).is_empty());
}

#[test]
fn on_the_door_a_bend_up_turns_into_the_enclosure() {
    let (e, rules) = (enclosure(), BarRules::default());
    assert_eq!(default_across(&e, Face::Plate, [1.0, 0.0, 0.0]), [0.0, -1.0, 0.0]);
    assert_eq!(default_across(&e, Face::Plate, [0.0, 1.0, 0.0]), [1.0, 0.0, 0.0]);
    let across = default_across(&e, Face::Door, [1.0, 0.0, 0.0]);
    assert_eq!(across, [0.0, 1.0, 0.0]);
    let mut l = bar(1, "L1", vec![100.0, 100.0], up90());
    l.place = Some(BarPlace { face: Face::Door, at: [100.0, 200.0, 2.5], across, ..Default::default() });
    let start = face_point(&e, Face::Door, [100.0, 200.0, 2.5]);
    let end = placed(&e, &l, &rules)[0].last().unwrap().last().unwrap().at;
    assert!(close(end, add(start, [97.5, 0.0, -97.5])), "{start:?} {end:?}");
}

fn placed_project(bars: Vec<CopperBar>) -> Project {
    let mut prj = Project::default();
    prj.layout.enclosures.push(enclosure());
    prj.layout.manufacturing.bars = bars;
    prj
}

#[test]
fn a_diagonal_bar_collides_only_with_what_it_runs_through() {
    // 400 mm from (100, 100) at 45° on the plate: its box around both ends would reach
    // over -Q1, which is 110 mm away from it.
    let mut l1 = bar(7001, "L1", vec![400.0], Vec::new());
    l1.place = Some(BarPlace { at: [100.0, 100.0, 2.5], along: [1.0, 1.0, 0.0], across: [1.0, -1.0, 0.0], ..Default::default() });
    let mut prj = placed_project(vec![l1]);
    prj.layout.enclosures[0].items = vec![device(9001, "-Q1", 330.0, 120.0, 50.0, 50.0), device(9002, "-Q2", 240.0, 240.0, 20.0, 20.0)];
    prj.layout.checks.classes = vec![ClassRule::distance(CLASS, "control", 30.0)];
    let hits: Vec<Vec<u64>> = findings(&prj, CheckKind::Collision).into_iter().map(|f| f.items).collect();
    assert_eq!(hits, [vec![7001, 9002]]);
    assert!(findings(&prj, CheckKind::ClassDistance).is_empty());
    // The middle stretch between two bends of 45° too.
    let offset = vec![Bend { angle: 45.0, edgewise: true, ..Default::default() }, Bend { angle: -45.0, edgewise: true, ..Default::default() }];
    let mut l2 = bar(7002, "L2", vec![100.0, 300.0, 100.0], offset);
    l2.place = Some(BarPlace { at: [100.0, 600.0, 2.5], ..Default::default() });
    prj.layout.manufacturing.bars = vec![l2];
    prj.layout.enclosures[0].items = vec![device(9003, "-Q3", 300.0, 560.0, 50.0, 30.0)];
    assert!(findings(&prj, CheckKind::Collision).is_empty(), "{:?}", findings(&prj, CheckKind::Collision));
    let pieces = chain(&placed(&prj.layout.enclosures[0], &prj.layout.manufacturing.bars[0], &BarRules::default())[0]);
    // The straight stretches along x at both ends are one box each; the bends and the
    // diagonal stretch between them are cut into small ones.
    let bx = boxes(&pieces, 20.0, 5.0);
    let long = |b: &(V3, V3)| (b.1[0] - b.0[0]) >= 50.0 || (b.1[1] - b.0[1]) >= 50.0;
    assert!(bx.len() > 10 && long(&bx[0]) && long(&bx[bx.len() - 1]), "{bx:?}");
    assert!(!bx[1..bx.len() - 1].iter().any(long), "{bx:?}");
}

#[test]
fn the_equal_bars_of_a_count_are_side_by_side_and_checked_against_each_other() {
    let mut rules = PanelRules::default();
    let l1 = CopperBar { count: 3, ..bar(7001, "L1", vec![300.0], Vec::new()) };
    assert_eq!(default_pitch(&rules, &l1, [0.0, -1.0, 0.0]), [0.0, -40.0, 0.0], "a width apart without a rule");
    rules.classes = vec![ClassRule::distance(CLASS, CLASS, 15.0)];
    assert_eq!(default_pitch(&rules, &l1, [0.0, -2.0, 0.0]), [0.0, -35.0, 0.0]);
    let mut prj = placed_project(vec![CopperBar { place: Some(BarPlace { at: [100.0, 300.0, 2.5], ..Default::default() }), ..l1 }]);
    let messages = |prj: &Project, kind| findings(prj, kind).into_iter().map(|f| f.message).collect::<Vec<_>>();
    assert_eq!(messages(&prj, CheckKind::Collision), ["+B1: the 3 bars of copper bar L1 collide with each other"]);
    prj.layout.checks.classes = vec![ClassRule::distance(CLASS, CLASS, 10.0)];
    prj.layout.manufacturing.bars[0].place.as_mut().unwrap().pitch = [0.0, 25.0, 0.0];
    assert!(findings(&prj, CheckKind::Collision).is_empty());
    assert_eq!(messages(&prj, CheckKind::ClassDistance), ["+B1: the 3 bars of copper bar L1 are 5 mm apart, at least 10 mm required"]);
    prj.layout.manufacturing.bars[0].place.as_mut().unwrap().pitch = default_pitch(&prj.layout.checks, &prj.layout.manufacturing.bars[0], [0.0, -1.0, 0.0]);
    assert!(findings(&prj, CheckKind::ClassDistance).is_empty());
    // A production count is not placed bar by bar.
    prj.layout.manufacturing.bars[0].count = 100_000;
    assert_eq!(placed(&prj.layout.enclosures[0], &prj.layout.manufacturing.bars[0], &BarRules::default()).len(), MAX_PLACED as usize);
}

#[test]
fn bars_stay_inside_the_enclosure_and_clear_of_its_sheets() {
    let on_plate = |segments: Vec<f32>, angle: f32| {
        let mut b = bar(7001, "L1", segments, vec![Bend { angle, ..Default::default() }]);
        b.place = Some(BarPlace { at: [100.0, 200.0, 2.5], ..Default::default() });
        b
    };
    let messages = |prj: &Project, kind| findings(prj, kind).into_iter().map(|f| f.message).collect::<Vec<_>>();
    // 400 mm deep: bent up, 500 mm run through the door.
    let mut prj = placed_project(vec![on_plate(vec![100.0, 500.0], 90.0)]);
    assert_eq!(messages(&prj, CheckKind::Outside), ["+B1: copper bar L1 reaches out of the enclosure or into the door clearance"]);
    prj.layout.manufacturing.bars[0] = on_plate(vec![100.0, 200.0], 90.0);
    assert!(findings(&prj, CheckKind::Outside).is_empty());
    // Into the door clearance.
    prj.layout.enclosures[0].door_clearance = 200.0;
    assert_eq!(findings(&prj, CheckKind::Outside).len(), 1);
    prj.layout.enclosures[0].door_clearance = 0.0;
    // Bent down through the mounting plate.
    prj.layout.manufacturing.bars[0] = on_plate(vec![100.0, 15.0], -90.0);
    assert_eq!(messages(&prj, CheckKind::Collision), ["+B1: copper bar L1 runs through the mounting plate"]);
    // Bent up through a mounting plane 150 mm in front of the plate.
    prj.layout.manufacturing.bars[0] = on_plate(vec![100.0, 200.0], 90.0);
    let e = &prj.layout.enclosures[0];
    let shelf = crate::panel::MountingPlane { name: "Shelf".into(), distance: 150.0, ..crate::panel::default_plane(e, crate::panel::PlaneKind::Plate, Face::Plate) };
    crate::panel::add_plane(&mut prj, 0, shelf).unwrap();
    assert_eq!(messages(&prj, CheckKind::Collision), ["+B1: copper bar L1 runs through mounting plane Shelf"]);
}
