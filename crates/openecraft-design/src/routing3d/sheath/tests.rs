use super::super::*;
use super::{aims, cables_first};
use crate::model::routing3d::{RouteControl, Take};
use crate::parts::vec3::{cross, dot, length, norm};

/// How the end of a sheath and a connection point lie to each other.
#[derive(Clone, Copy, Debug)]
struct Case {
    at: V3,
    /// The direction the cable comes in, and the way from its end to the connection point.
    along: V3,
    to: V3,
    /// The direction the core leaves the connection point in (none: zero).
    exit: V3,
    /// The cable laid by hand (at any angle), otherwise by the automatic routing.
    by_hand: bool,
}

/// A cable of 10 mm, or a core of one.
fn job(key: &str, core: Option<CoreOf>) -> Job {
    Job {
        kind: if core.is_some() { RouteKind::Wire } else { RouteKind::Cable },
        key: key.into(),
        label: key.into(),
        class: Class::Control,
        ends: Default::default(),
        diameter: if core.is_some() { 3.5 } else { 10.0 },
        shielded: false,
        wire: None,
        fixed: None,
        extra: 0.0,
        bend: 0.0,
        straight: [0.0; 2],
        set_length: 0.0,
        target: None,
        laying: Laying::Surface,
        core,
        steps: Vec::new(),
    }
}

/// An empty cabinet.
fn empty() -> Project {
    let mut prj = Project::default();
    let mut e = panel::new_enclosure(&mut prj, "", "+CAB1");
    (e.width, e.height, e.depth) = (1000.0, 1000.0, 1000.0);
    e.items.push(PanelItem { id: 99, kind: ItemKind::Duct, x: 0.0, y: 900.0, w: 40.0, h: 50.0, d: 60.0, ..Default::default() });
    prj.layout.enclosures.push(e);
    prj
}

/// The cable and its core, routed in an empty cabinet.
fn routed(c: &Case) -> (RoutedItem, RoutedItem) {
    let mut r = routing_of(empty(), c);
    let core = r.items.pop().unwrap();
    (r.items.pop().unwrap(), core)
}

fn routing_of(prj: Project, c: &Case) -> Routing {
    routing_by(prj, c, Vec::new())
}

/// The same with the cable led by `steps` of routing rules.
fn routing_by(mut prj: Project, c: &Case, steps: Vec<Step>) -> Routing {
    let from = add(c.at, scale(c.along, -200.0));
    if c.by_hand {
        let points = [150.0, 75.0].map(|by| manual::point_at(&prj, 0, add(c.at, scale(c.along, -by)), 5.0, 0.0)).map(|p| ControlPoint { slant: true, ..p });
        prj.layout.controls.push(RouteControl { key: "-W1".into(), points: points.to_vec(), slant_end: true, ..Default::default() });
    }
    let end = |point: V3, leave: V3| End { tag: "-W1".into(), enclosure: Some(0), point: Some(point), leave: (leave != [0.0; 3]).then_some(leave), ..Default::default() };
    let core = CoreOf { cable: "-W1".into(), core: "1".into(), color: String::new(), end: 1 };
    let jobs = vec![
        Job { ends: [end(from, [0.0; 3]), end(c.at, [0.0; 3])], steps, ..job("-W1", None) },
        Job { ends: [end(c.at, [0.0; 3]), end(add(c.at, c.to), c.exit)], ..job("-X1:1|-X2:1", Some(core)) },
    ];
    route(&prj, &mut [], jobs, Glands::default(), &|_, _| {}, 1, &[])
}

fn degrees(a: V3, b: V3) -> f32 {
    dot(norm(a), norm(b)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Four directions at right angles to `d`.
fn across(d: V3) -> [V3; 4] {
    let a = norm(cross(d, if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let b = cross(d, a);
    [a, b, scale(a, -1.0), scale(b, -1.0)]
}

const STRAIGHT: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
const FREE: [V3; 4] = [[1.0, 1.0, 0.0], [0.5, -1.0, 0.3], [-1.0, 0.2, 0.7], [0.3, 0.6, -1.0]];

/// The core runs on the way its cable comes, as far as its bend needs.
fn runs_on(c: &Case) {
    let (cable, core) = routed(c);
    let along = scale(cable.ends[1].leave.unwrap_or_else(|| panic!("{c:?}: the cable has no direction")), -1.0);
    // The automatic routing leads it towards the connection point.
    let turned = !c.by_hand && degrees(along, sub(norm(c.to), c.exit)) < 46.0;
    assert!(turned || degrees(along, c.along) < 1.0, "{c:?}: the cable ends along {along:?}, {:?}", cable.points);
    let [.., before, at] = cable.points[..] else { panic!("{c:?}: {:?}", cable.points) };
    assert!(degrees(sub(at, before), along) < 1.0 && dist(at, before) > 10.0, "{c:?}: the cable does not end straight, {:?}", cable.points);
    assert!(core.routed() && core.points.len() > 1, "{c:?}: {:?}", core.status);
    let first = sub(core.points[1], core.points[0]);
    assert!(degrees(first, along) < 1.0, "{c:?}: {:.0} degrees, {:?}", degrees(first, along), core.points);
    let radius = core.radii.get(1).copied().unwrap_or(0.0);
    assert!(length(first) > radius * 0.4 && grid::length(&core.points) < 4.0 * length(c.to) + 100.0, "{c:?}: {:?} {:?}", core.points, core.radii);
}

/// Ten of 1920 cases (ten directions of the cable, by hand and automatic, on and off the grid, the
/// connection point on each side at three distances and facing five ways): the fewest that find
/// each fault there was, in every direction it showed in.
#[test]
fn a_core_runs_on_the_way_its_cable_comes_whatever_way_that_is() {
    let mut cases = Vec::new();
    for (n, side) in [0, 2, 2, 0, 0, 0].into_iter().enumerate() {
        let along = STRAIGHT[n];
        cases.push(Case { at: [502.5; 3], along, to: scale(across(along)[side], 120.0), exit: scale(along, -1.0), by_hand: false });
    }
    for (n, free) in FREE.map(norm).into_iter().enumerate() {
        let side = across(free)[usize::from(n == 0)];
        let (far, exit) = if n == 0 { (30.0, scale(free, -1.0)) } else { (120.0, cross(free, side)) };
        cases.push(Case { at: [502.5; 3], along: free, to: scale(side, far), exit, by_hand: true });
    }
    cases.iter().for_each(runs_on);
}

/// A cable led by a routing rule ends straight too, and keeps the rule.
#[test]
fn a_cable_led_by_a_rule_ends_straight() {
    let mut prj = empty();
    prj.layout.enclosures[0].items.push(PanelItem { id: 98, kind: ItemKind::Duct, x: 300.0, y: 100.0, w: 60.0, h: 800.0, d: 80.0, ..Default::default() });
    let [right, _, down, up, ..] = STRAIGHT;
    for (take, object, directions) in [(Take::Avoid, 99, &STRAIGHT[..]), (Take::Through, 98, &[right, down, up])] {
        for &along in directions {
            let c = Case { at: [502.5; 3], along, to: scale(across(along)[0], 120.0), exit: scale(along, -1.0), by_hand: false };
            let r = routing_by(prj.clone(), &c, vec![Step { rule: 1, index: 0, take, object, at: 0.0 }]);
            let cable = &r.items[0];
            assert!(cable.ruled.led && cable.ruled.skipped.is_empty(), "{take:?} {along:?}: {:?}", cable.ruled);
            let [.., before, at] = cable.points[..] else { panic!("{:?}", cable.points) };
            let [first, second, ..] = r.items[1].points[..] else { panic!("{:?}", r.items[1].points) };
            assert!(dist(before, at) > 10.0 && degrees(sub(at, before), sub(second, first)) < 1.0, "{take:?} {along:?}: {:?} {:?}", cable.points, r.items[1].points);
        }
    }
}

/// An automatic cable ends towards the connection points of its cores.
#[test]
fn the_cores_of_a_cable_tell_where_it_ends_towards() {
    let core = CoreOf { cable: "-W1".into(), core: "1".into(), color: String::new(), end: 1 };
    let mut j = job("-X1:1|-X2:1", Some(core));
    (j.ends[0].point, j.ends[1].point, j.ends[1].leave) = (Some([126.0, 94.0, 25.0]), Some([107.0, 113.0, 39.0]), Some([0.0, -1.0, 0.0]));
    assert_eq!(aims(&[job("-W1", None), j], "-W1"), [None, Some([0.0, 1.0, 0.0])]);
}

/// What is laid by hand goes first, but no core before its cable.
#[test]
fn a_cable_is_laid_before_its_cores() {
    let core = CoreOf { cable: "-W1".into(), core: "1".into(), color: String::new(), end: 1 };
    let jobs = [job("-W2", None), job("-W1", None), job("-X1:1|-X2:1", Some(core.clone())), job("-X1:2|-X2:2", Some(core)), job("-W3", None)];
    let hand = |key: &str, leader: Option<&str>| (key.to_string(), manual::Hand { beside: leader.map(|l| manual::Follow { leader: l.into(), from: None, to: None }).into_iter().collect(), slant_end: true, ..Default::default() });
    let order = |hands: &[(String, manual::Hand)]| {
        let hands: BTreeMap<String, manual::Hand> = hands.iter().cloned().collect();
        cables_first(&jobs, &manual::order(&jobs.iter().map(|j| j.key.as_str()).collect::<Vec<_>>(), &hands), &hands)
    };
    assert_eq!(order(&[]), [0, 1, 2, 3, 4]);
    // The cable makes way for another one laid by hand, and only then its core follows.
    assert_eq!(order(&[hand("-X1:1|-X2:1", None), hand("-W3", None)]), [4, 1, 2, 0, 3]);
    // The cable follows another one, which is laid before it.
    assert_eq!(order(&[hand("-X1:1|-X2:1", None), hand("-W1", Some("-W3"))]), [4, 1, 2, 0, 3]);
    // It follows two others, the second of which follows the first.
    let both = ["-W2", "-W3"].map(|l| manual::Follow { leader: l.into(), from: None, to: None }).to_vec();
    let laid = order(&[hand("-X1:1|-X2:1", None), ("-W1".to_string(), manual::Hand { beside: both, ..Default::default() }), hand("-W3", Some("-W2"))]);
    let at = |i: usize| laid.iter().position(|n| *n == i).unwrap();
    let of = |key: &str| at(jobs.iter().position(|j| j.key == key).unwrap());
    assert!(of("-W2") < of("-W3") && of("-W3") < of("-W1") && of("-W1") < of("-X1:1|-X2:1"), "{laid:?}");
}

/// Where the cable ends heading into something its cores are laid all the same, and it is told.
#[test]
fn a_core_with_no_room_ahead_of_its_sheath_is_laid_all_the_same() {
    // Against the mounting plate, 4 mm in front of it.
    let mut prj = Project::default();
    prj.layout.enclosures.push(panel::new_enclosure(&mut Project::default(), "", "+CAB1"));
    let plate = prj.layout.enclosures[0].mounting_z();
    let at = [300.0, 400.0, plate + 4.0];
    for to in [[60.0, 0.0, 0.0], [0.0, -60.0, 30.0], [0.0, 0.0, 120.0]] {
        let c = Case { at, along: [0.0, 0.0, -1.0], to, exit: [0.0; 3], by_hand: true };
        let r = routing_of(prj.clone(), &c);
        let core = r.items.iter().find(|i| i.core.is_some()).unwrap();
        assert!(core.routed() && grid::length(&core.points) < 4.0 * length(to), "{to:?}: {:?} {:?}", core.status, core.points);
        assert!(r.problems.iter().any(|p| p.message.contains("to run straight out of -W1")), "{to:?}: {:?}", r.problems);
    }
}

/// A control point close behind the sheath and aside of the cable is kept: it leads the core.
#[test]
fn a_control_point_beside_the_end_of_the_sheath_leads_the_core() {
    let mut prj = empty();
    let c = Case { at: [502.5; 3], along: [1.0, 0.0, 0.0], to: [0.0, 120.0, 0.0], exit: [0.0; 3], by_hand: true };
    let q = [502.5, 510.5, 502.5];
    let point = ControlPoint { slant: true, ..manual::point_at(&prj, 0, q, 1.75, 0.0) };
    prj.layout.controls = vec![RouteControl { key: "-X1:1|-X2:1".into(), points: vec![point], slant_end: true, ..Default::default() }];
    let r = routing_of(prj, &c);
    let core = r.items.iter().find(|i| i.core.is_some()).unwrap();
    assert!(core.missed.is_empty() && core.points.windows(2).any(|s| grid::dist_to_segment(q, s[0], s[1]) < 0.5), "{:?} {:?}", core.missed, core.points);
}

/// Close to its connection point, where the way on and its bends have no room, a core leaves the
/// sheath aslant instead of going a long way round.
#[test]
fn a_core_close_to_its_connection_point_goes_no_long_way_round() {
    for to in [[-19.0, 19.0, 0.0], [-14.0, 19.0, 0.0], [0.0, 19.0, 0.0]] {
        let c = Case { at: [502.5; 3], along: [0.0, 1.0, 0.0], to, exit: [0.0, -1.0, 0.0], by_hand: true };
        let core = routed(&c).1;
        assert!(core.routed() && grid::length(&core.points) < 1.5 * length(to) + 60.0, "{to:?}: {:?}", core.points);
    }
}
