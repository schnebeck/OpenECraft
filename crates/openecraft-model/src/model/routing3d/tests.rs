use super::*;

fn point(x: f32, slant: bool) -> ControlPoint {
    ControlPoint { enclosure: 1, at: [x, 0.0, 0.0], slant, ..Default::default() }
}

#[test]
fn a_turned_route_keeps_the_slant_of_each_stretch() {
    let mut c = RouteControl { points: vec![point(1.0, true), point(2.0, false)], slant_end: false, ..Default::default() };
    c.turn();
    assert_eq!(c.points.iter().map(|p| (p.at[0], p.slant)).collect::<Vec<_>>(), vec![(2.0, false), (1.0, false)]);
    assert!(c.slant_end, "the first stretch is the last one now");
    c.turn();
    assert_eq!((c.points[0].slant, c.points[1].slant, c.slant_end), (true, false, false));
}

/// A route with these joints (`<` it goes over to another one, `>` it leaves it, `.` its own
/// point) that runs beside the routes named, in this order.
fn joined(marks: &str, routes: &[&str]) -> RouteControl {
    let joint = |m| match m {
        '<' => Some(Joint::From),
        '>' => Some(Joint::To),
        _ => None,
    };
    let points = marks.chars().enumerate().map(|(n, m)| ControlPoint { joint: joint(m), ..point(n as f32, false) }).collect();
    let mut routes = routes.iter().map(|r| (*r).into());
    RouteControl { points, follow: routes.next(), further: routes.collect(), ..Default::default() }
}

fn sections(c: &RouteControl) -> Vec<(String, Option<usize>, Option<usize>)> {
    c.beside().into_iter().map(|b| (b.route.to_string(), b.from, b.to)).collect()
}

#[test]
fn a_route_runs_beside_several_others_one_after_the_other() {
    let at = |r: &str, from: Option<usize>, to: Option<usize>| (r.to_string(), from, to);
    assert_eq!(sections(&joined("", &["-A"])), [at("-A", None, None)], "all its way");
    assert_eq!(sections(&joined(".<>.<>", &["-A", "-B"])), [at("-A", Some(1), Some(2)), at("-B", Some(4), Some(5))]);
    assert_eq!(sections(&joined("><", &["-A", "-B"])), [at("-A", None, Some(0)), at("-B", Some(1), None)]);
    assert_eq!(sections(&joined("<<", &["-A", "-B"])), [at("-A", Some(0), Some(1)), at("-B", Some(1), None)], "one that is not ended ends where the next begins");
    let mut c = joined("><.<>", &["-A", "-B", "-C"]);
    c.points[3].auto = true;
    c.turn();
    assert_eq!(sections(&c), [at("-C", Some(0), Some(1)), at("-B", Some(1), Some(3)), at("-A", Some(4), None)]);
    assert!(c.points[2].auto && !c.points[3].auto, "the stretch between the same points");
}

#[test]
fn a_changed_route_stays_beside_the_same_others() {
    let mut c = joined("<>.<><>", &["-A", "-B", "-C"]);
    c.edit_points(|p| drop(p.drain(3..5)));
    assert_eq!(sections(&c), [("-A".to_string(), Some(0), Some(1)), ("-C".to_string(), Some(3), Some(4))]);
    let mut c = joined("<><>", &["-A", "-B"]);
    c.edit_points(|p| p.remove(0));
    assert_eq!(sections(&c), [("-A".to_string(), None, Some(0)), ("-B".to_string(), Some(1), Some(2))]);
}
