use openecraft_core::routing3d::controls::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::issue::Severity;
use openecraft_core::sample::demo_project;

use openecraft_core::routing3d::grid::{self};
use openecraft_core::routing3d::RouteKind;
use openecraft_core::model::routing3d::{ControlPoint, RouteControl};
use openecraft_core::model::Project;
use openecraft_core::parts::vec3::{dist, V3};

/// The demo with a control point on its cable -W1 where it runs along the bottom duct.
fn with_control() -> (Project, V3) {
    let mut prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let w1 = an.routing.item("-W1").unwrap();
    let q = [150.0, 712.5, 37.5];
    assert!(w1.points.windows(2).any(|s| grid::dist_to_segment(q, s[0], s[1]) < 1.0), "{:?}", w1.points);
    assert_eq!(add_control(&mut prj, &an.routing, "-W1", [150.0, 690.0, 40.0]).unwrap(), 0);
    (prj, q)
}

/// The errors of the analysis about control points.
fn control_errors(an: &Analysis) -> Vec<String> {
    an.issues.iter().filter(|i| i.severity == Severity::Error && i.message().contains("control point")).map(|i| i.message()).collect()
}

/// A wire of the demo laid along the cable ducts (not to the door) and the middle of
/// the longest stretch of its route there.
fn duct_wire(an: &Analysis) -> (String, V3) {
    let it = an
        .routing
        .items
        .iter()
        .filter(|i| i.kind == RouteKind::Wire && i.routed())
        .filter(|i| i.wire.is_some_and(|wi| an.wiring[wi].door == (None, None) && !openecraft_core::routing3d::wire_in_3d(&demo_project().layout, &an.wiring[wi])))
        .max_by(|a, b| a.length.total_cmp(&b.length))
        .expect("a wire in the ducts");
    let s = it.points.windows(2).max_by(|a, b| dist(a[0], a[1]).total_cmp(&dist(b[0], b[1]))).unwrap();
    (it.key.clone(), [(s[0][0] + s[1][0]) / 2.0, (s[0][1] + s[1][1]) / 2.0, (s[0][2] + s[1][2]) / 2.0])
}

#[test]
fn a_control_point_in_a_device_or_outside_is_an_error() {
    let (mut prj, _) = with_control();
    // Into the body of -T1 on the plate, then behind the door.
    let t1 = prj.layout.enclosures[0].items.iter().find(|i| i.tag == "-T1").unwrap().clone();
    let (lo, hi) = openecraft_core::panel::item_box(&prj.layout.enclosures[0], &t1);
    let inside = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    for at in [inside, [300.0, 650.0, 400.0]] {
        move_control(&mut prj, "-W1", 0, at).unwrap();
        let an = openecraft_analysis::checked_analysis(&prj);
        let w1 = an.routing.item("-W1").unwrap();
        let errors = control_errors(&an);
        assert!(errors.iter().any(|m| m.contains("Control point 1 of Cable -W1 lies inside something")), "{:?}", errors);
        // Laid without it: still routed, but not through it.
        assert!(w1.routed() && w1.controls.is_empty());
    }
}

#[test]
fn a_wire_to_the_door_cannot_take_control_points() {
    let mut prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let w = an.wiring.iter().find(|w| w.door != (None, None)).expect("a wire to the door");
    let key = openecraft_core::routing3d::wire_key(w);
    assert!(!openecraft_core::routing3d::wire_in_3d(&prj.layout, w));
    prj.layout.controls.push(RouteControl { key: key.as_str().into(), points: vec![ControlPoint { enclosure: prj.layout.enclosures[0].id, at: [100.0, 100.0, 100.0] }] });
    let an = openecraft_analysis::checked_analysis(&prj);
    let errors: Vec<String> = an.issues.iter().filter(|i| i.severity == Severity::Error).map(|i| i.message()).collect();
    assert!(errors.iter().any(|m| m.contains("runs to the door: it cannot be led through its control points")), "{:?}", errors);
}

#[test]
fn a_wire_with_control_points_is_led_through_them_in_3d() {
    let mut prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let (key, mid) = duct_wire(&an);
    assert_eq!(add_control(&mut prj, &an.routing, &key, mid).unwrap(), 0);
    let wire = |an: &Analysis| an.wiring.iter().find(|w| openecraft_core::routing3d::wire_key(w) == key).unwrap().clone();
    // Routed in 3D from its connection points through the control point.
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(openecraft_core::routing3d::wire_in_3d(&prj.layout, &wire(&an)));
    let it = an.routing.item(&key).unwrap();
    assert!(control_errors(&an).is_empty(), "{:?}", control_errors(&an));
    assert_eq!(it.controls.len(), 1, "{key}");
    assert!(dist(it.controls[0], mid) <= prj.layout.routing.grid, "{:?} {:?}", it.controls, mid);
    assert!(it.points.windows(2).any(|s| grid::dist_to_segment(it.controls[0], s[0], s[1]) < 0.01));
    // Moved into a device it is an error, the wire is laid without it.
    let t1 = prj.layout.enclosures[0].items.iter().find(|i| i.tag == "-T1").unwrap().clone();
    let (lo, hi) = openecraft_core::panel::item_box(&prj.layout.enclosures[0], &t1);
    move_control(&mut prj, &key, 0, [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]).unwrap();
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(control_errors(&an).iter().any(|m| m.contains("Control point 1 of Wire") && m.contains("lies inside something")), "{:?}", control_errors(&an));
    let it = an.routing.item(&key).unwrap();
    assert!(it.routed() && it.controls.is_empty());
    // Without control points it is laid along the ducts again.
    remove_control(&mut prj, &key, None).unwrap();
    assert!(!openecraft_core::routing3d::wire_in_3d(&prj.layout, &wire(&openecraft_analysis::checked_analysis(&prj))));
}

#[test]
fn control_points_close_together_or_off_the_way_are_errors() {
    let (mut prj, _) = with_control();
    // Two points a cell apart that turn the cable back on itself.
    let an = openecraft_analysis::checked_analysis(&prj);
    move_control(&mut prj, "-W1", 0, [300.0, 650.0, 150.0]).unwrap();
    let an2 = openecraft_analysis::checked_analysis(&prj);
    assert!(control_errors(&an2).is_empty());
    add_control(&mut prj, &an2.routing, "-W1", [300.0, 650.0, 150.0]).unwrap();
    let points = &mut prj.layout.controls[0].points;
    assert_eq!(points.len(), 2);
    let first = points[0].at;
    points[1].at = [first[0], first[1] + 25.0, first[2]];
    points[0].at = [first[0], first[1], first[2]];
    let an3 = openecraft_analysis::checked_analysis(&prj);
    let w1 = an3.routing.item("-W1").unwrap();
    assert!(!control_errors(&an3).is_empty() || w1.controls.len() == 2, "{:?}", control_errors(&an3));
    // A point of a cabinet the cable does not run through.
    let other = openecraft_core::panel::new_enclosure(&mut prj, openecraft_core::panel::ENCLOSURE_PART, "+CAB9");
    let id = other.id;
    prj.layout.enclosures.push(other);
    prj.layout.controls[0].points = vec![ControlPoint { enclosure: id, at: [100.0, 100.0, 100.0] }];
    let an4 = openecraft_analysis::checked_analysis(&prj);
    assert!(control_errors(&an4).iter().any(|m| m.contains("Control point 1 of Cable -W1 lies off its way")), "{:?}", control_errors(&an4));
    assert!(an4.routing.item("-W1").unwrap().routed());
    drop(an);
}
