use super::*;

fn field() -> Field {
    Field {
        nodes: vec![Node { id: 1, x: 1.0, ..Default::default() }],
        segments: vec![Segment { id: 2, length: 3.0, ..Default::default() }],
        places: vec![Place { tag: "+CAB1".into(), node: 1, drop: 0.5, ..Default::default() }],
        outlines: vec![Outline { id: 3, points: vec![[0.0, 0.0], [1.0, 2.0]], ..Default::default() }],
        bonds: vec![Bond { id: 4, length: 2.0, ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn a_measure_that_is_not_a_number_is_the_same_as_itself() {
    let mut a = field();
    a.nodes[0].y = f32::NAN;
    a.outlines[0].points[1][0] = f32::NAN;
    a.rules.cut = f32::NAN;
    let b = a.clone();
    assert_ne!(a, b);
    assert!(a.same(&b));
}

#[test]
fn every_measure_and_everything_else_tells_fields_apart() {
    let a = field();
    assert!(a.same(&field()));
    let edits: [fn(&mut Field); 9] = [
        |f| f.nodes[0].x = 2.0,
        |f| f.nodes[0].z = 2.0,
        |f| f.segments[0].bend_radius = 2.0,
        |f| f.places[0].drop = 0.25,
        |f| f.outlines[0].points[1][1] = 9.0,
        |f| f.bonds[0].length = 7.0,
        |f| f.rules.bend_factor = 7.0,
        |f| f.nodes[0].name = "N".into(),
        |f| f.rules.continuity = false,
    ];
    for edit in edits {
        let mut b = field();
        edit(&mut b);
        assert!(!a.same(&b));
        // The other measure being not a number does not hide a difference.
        let (mut c, mut d) = (b.clone(), field());
        c.segments[0].width = f32::NAN;
        d.segments[0].width = f32::NAN;
        assert!(!c.same(&d));
    }
}

#[test]
fn a_measure_that_becomes_a_number_is_a_difference() {
    let mut a = field();
    a.nodes[0].x = f32::NAN;
    assert!(!a.same(&field()));
    assert!(!field().same(&a));
}
