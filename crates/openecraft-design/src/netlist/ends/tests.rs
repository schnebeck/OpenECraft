use super::*;
use crate::geom::{p, P};
use crate::model::{SymbolInst, Wire};
use crate::production::{set_termination, termination_of, Termination};

/// A coil whose A1 lies 4 mm above `pos`.
fn coil(prj: &mut Project, x: f32, tag: &str) {
    let def = crate::symbols::builtin("coil").unwrap();
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst {
        id,
        sym: "coil".into(),
        pos: p(x, 70.0),
        tag: tag.into(),
        pins: def.pins.iter().map(|x| x.label.to_string()).collect(),
        ..Default::default()
    });
}

fn wire(prj: &mut Project, a: P, b: P) {
    let id = prj.new_id();
    prj.pages[0].wires.push(Wire { id, a, b, ..Default::default() });
}

/// Two coils joined at A1, drawn in the order of `tags`, the first on the left.
fn two(tags: [&str; 2], by: SourceBy) -> Project {
    let mut prj = Project::default();
    prj.wire_settings.source_by = by;
    coil(&mut prj, 60.0, tags[0]);
    coil(&mut prj, 140.0, tags[1]);
    wire(&mut prj, p(60.0, 66.0), p(140.0, 66.0));
    prj
}

/// The one connection as (source, target).
fn ends(prj: &Project) -> (String, String) {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let c = connections(prj, &nl, &open);
    assert_eq!(c.len(), 1);
    (pin_designation(prj, c[0].a), pin_designation(prj, c[0].b))
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

/// The same two functions drawn the other way round: placed on the other side and
/// drawn second.
fn mirrored(by: SourceBy) -> Project {
    let mut prj = Project::default();
    prj.wire_settings.source_by = by;
    coil(&mut prj, 140.0, "=A1-K1");
    coil(&mut prj, 60.0, "=A1-K2");
    wire(&mut prj, p(140.0, 66.0), p(60.0, 66.0));
    prj.pages[0].symbols.reverse();
    prj
}

#[test]
fn tag_order_gives_the_same_source_whichever_function_is_drawn_first() {
    let first = two(["=A1-K1", "=A1-K2"], SourceBy::TagOrder);
    let second = mirrored(SourceBy::TagOrder);
    assert_eq!(ends(&first), pair("=A1-K1:A1", "=A1-K2:A1"));
    assert_eq!(ends(&second), pair("=A1-K1:A1", "=A1-K2:A1"));
    // The structure identifiers count: =A1 before =A2.
    let structured = two(["=A2-K1", "=A1-K9"], SourceBy::TagOrder);
    assert_eq!(ends(&structured), pair("=A1-K9:A1", "=A2-K1:A1"));
}

#[test]
fn placement_takes_the_end_placed_first() {
    assert_eq!(SourceBy::default(), SourceBy::Placement);
    assert_eq!(ends(&two(["=A1-K1", "=A1-K2"], SourceBy::Placement)), pair("=A1-K1:A1", "=A1-K2:A1"));
    assert_eq!(ends(&mirrored(SourceBy::Placement)), pair("=A1-K2:A1", "=A1-K1:A1"));
}

#[test]
fn ends_without_a_tag_keep_the_placement() {
    assert_eq!(ends(&two(["-K2", ""], SourceBy::TagOrder)).0, "-K2:A1");
}

#[test]
fn a_preset_wins_over_the_option() {
    for by in [SourceBy::Placement, SourceBy::TagOrder] {
        let mut prj = two(["-K1", "-K2"], by);
        prj.pages[0].symbols[0].pin_ends.insert(0, ConnectionEnd::Target);
        assert_eq!(ends(&prj), pair("-K2:A1", "-K1:A1"), "{by:?}");
        let mut prj = two(["-K1", "-K2"], by);
        prj.pages[0].symbols[1].pin_ends.insert(0, ConnectionEnd::Source);
        assert_eq!(ends(&prj), pair("-K2:A1", "-K1:A1"), "{by:?}");
        // Both ends preset as source: the option decides.
        prj.pages[0].symbols[0].pin_ends.insert(0, ConnectionEnd::Source);
        assert_eq!(ends(&prj), pair("-K1:A1", "-K2:A1"), "{by:?}");
    }
}

#[test]
fn exchange_swaps_the_ends_and_their_data_stays_at_its_point() {
    let mut prj = two(["-K1", "-K2"], SourceBy::TagOrder);
    set_termination(&mut prj, "-K1:A1", "", Some(Termination::Ring));
    let terminations = prj.layout.terminations.clone();
    assert_eq!(exchange(&mut prj, "-K1:A1", "-K2:A1").unwrap(), ["-K2:A1".to_string(), "-K1:A1".to_string()]);
    assert_eq!(ends(&prj), pair("-K2:A1", "-K1:A1"));
    assert_eq!(prj.layout.connection_sources, vec![ConnectionSource { source: "-K2:A1".into(), target: "-K1:A1".into() }]);
    // The exchange wins over a preset too.
    prj.pages[0].symbols[0].pin_ends.insert(0, ConnectionEnd::Source);
    assert_eq!(ends(&prj), pair("-K2:A1", "-K1:A1"));
    prj.pages[0].symbols[0].pin_ends.clear();
    assert_eq!(prj.layout.terminations, terminations);
    assert_eq!(termination_of(&prj, "-K1:A1", "-K2:A1"), Some(Termination::Ring));
    // Exchanged back, nothing is stored.
    exchange(&mut prj, "-K2:A1", "-K1:A1").unwrap();
    assert_eq!(ends(&prj), pair("-K1:A1", "-K2:A1"));
    assert!(prj.layout.connection_sources.is_empty());
    assert!(exchange(&mut prj, "-K1:A1", "-K3:A1").is_err());
}

#[test]
fn a_renamed_device_keeps_its_exchanged_connection() {
    let mut prj = two(["-K1", "-K2"], SourceBy::TagOrder);
    exchange(&mut prj, "-K1:A1", "-K2:A1").unwrap();
    crate::ops::rename_device(&mut prj, "-K1", "-K7");
    assert_eq!(ends(&prj), pair("-K2:A1", "-K7:A1"));
}

#[test]
fn old_files_load_and_save_unchanged() {
    let prj = two(["-K1", "-K2"], SourceBy::Placement);
    let text = serde_json::to_string(&prj).unwrap();
    for key in ["source_by", "pin_ends", "connection_sources"] {
        assert!(!text.contains(key), "{key}");
    }
    let back: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(back.wire_settings.source_by, SourceBy::Placement);
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
}

#[test]
fn a_wire_finds_the_connection_that_ends_at_it() {
    // -K1, -K2 and -K3 chained: the wire from -K2 to -K3 belongs to the second connection.
    let mut prj = two(["-K1", "-K2"], SourceBy::Placement);
    coil(&mut prj, 220.0, "-K3");
    wire(&mut prj, p(140.0, 66.0), p(220.0, 66.0));
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let conns = connections(&prj, &nl, &open);
    assert_eq!(conns.len(), 2);
    let last = prj.pages[0].wires[1].id;
    let c = of_wire(&prj, &conns, 0, last).unwrap();
    assert_eq!((pin_designation(&prj, c.a), pin_designation(&prj, c.b)), pair("-K2:A1", "-K3:A1"));
    assert!(of_wire(&prj, &conns, 0, 999_999).is_none());
}

#[test]
fn exchange_turns_the_route_of_the_wire_round() {
    use crate::model::routing3d::{ControlPoint, FrozenRoute, RouteControl};
    let mut prj = two(["-K1", "-K2"], SourceBy::Placement);
    let point = |x: f32| ControlPoint { enclosure: 1, at: [x, 0.0, 0.0] };
    prj.layout.controls.push(RouteControl { key: "-K1:A1|-K2:A1".into(), points: vec![point(1.0), point(2.0)] });
    prj.layout.frozen.push(FrozenRoute { key: "-K1:A1|-K2:A1".into(), points: vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]], ..Default::default() });
    let before = prj.layout.clone();
    exchange(&mut prj, "-K1:A1", "-K2:A1").unwrap();
    assert_eq!(prj.layout.controls[0].key, "-K2:A1|-K1:A1");
    assert_eq!(prj.layout.controls[0].points, vec![point(2.0), point(1.0)]);
    assert_eq!(prj.layout.frozen[0].key, "-K2:A1|-K1:A1");
    assert_eq!(prj.layout.frozen[0].points[0], [2.0, 0.0, 0.0]);
    exchange(&mut prj, "-K1:A1", "-K2:A1").unwrap();
    assert_eq!(prj.layout, before);
}

/// Two coils `-K2` (left) and `-K1` placed in that order, their wire with a frozen route,
/// control points and a laying of its own under the key of the connection by placement.
fn routed() -> Project {
    use crate::model::routing3d::{ControlPoint, FrozenRoute, Laying, RouteControl};
    let mut prj = two(["-K2", "-K1"], SourceBy::Placement);
    let key = "-K2:A1|-K1:A1".to_string();
    let point = |x: f32| ControlPoint { enclosure: 1, at: [x, 0.0, 0.0] };
    prj.layout.controls.push(RouteControl { key: key.as_str().into(), points: vec![point(1.0), point(2.0)] });
    prj.layout.frozen.push(FrozenRoute { key: key.as_str().into(), points: vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]], ..Default::default() });
    prj.layout.laying.insert(key.into(), Laying::Wall);
    prj
}

/// The route data of `routed` under the key of the connection now, its first point at
/// `first`, and nothing left under another key.
fn turned(prj: &Project, key: &str, first: f32) {
    use crate::model::routing3d::Laying;
    let l = &prj.layout;
    assert_eq!(ends(prj), pair(key.split('|').next().unwrap(), key.split('|').nth(1).unwrap()));
    assert_eq!(l.controls.len(), 1);
    assert_eq!((l.controls[0].key.as_str(), l.controls[0].points[0].at[0]), (key, first));
    assert_eq!(l.frozen.len(), 1);
    assert_eq!((l.frozen[0].key.as_str(), l.frozen[0].points[0][0]), (key, first));
    assert_eq!(l.laying.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>(), vec![(key, Laying::Wall)]);
}

#[test]
fn a_changed_source_rule_keeps_the_route_of_the_wire() {
    let mut prj = routed();
    prj.wire_settings.source_by = SourceBy::TagOrder;
    align_routes(&mut prj);
    turned(&prj, "-K1:A1|-K2:A1", 2.0);
    // Aligned twice, nothing moves.
    let once = prj.layout.clone();
    align_routes(&mut prj);
    assert_eq!(prj.layout, once);
}

#[test]
fn a_preset_keeps_the_route_of_the_wire() {
    let mut prj = routed();
    prj.pages[0].symbols[0].pin_ends.insert(0, ConnectionEnd::Target);
    align_routes(&mut prj);
    turned(&prj, "-K1:A1|-K2:A1", 2.0);
}

#[test]
fn a_rename_under_tag_order_keeps_the_route_of_the_wire() {
    let mut prj = routed();
    prj.wire_settings.source_by = SourceBy::TagOrder;
    align_routes(&mut prj);
    // -K1 renamed -K3 comes second now: the renamed route turns round with the connection.
    crate::ops::rename_device(&mut prj, "-K1", "-K3");
    align_routes(&mut prj);
    turned(&prj, "-K2:A1|-K3:A1", 1.0);
}

#[test]
fn an_exchange_needs_connection_points_of_one_connection() {
    let mut prj = two(["-K1", "-K2"], SourceBy::Placement);
    assert!(exchange(&mut prj, "-K1", "-K2:A1").unwrap_err().contains("-K1"));
    assert!(exchange(&mut prj, ":A1", "-K2:A1").is_err());
    // A second pair of the same devices: the designations name two connections.
    let mut twice = two(["-K1", "-K2"], SourceBy::Placement);
    coil(&mut twice, 60.0, "-K1");
    twice.pages[0].symbols[2].pos = p(60.0, 170.0);
    coil(&mut twice, 140.0, "-K2");
    twice.pages[0].symbols[3].pos = p(140.0, 170.0);
    wire(&mut twice, p(60.0, 166.0), p(140.0, 166.0));
    assert!(exchange(&mut twice, "-K1:A1", "-K2:A1").unwrap_err().contains("more than one"));
    // An exchange of ends that no longer join goes with the next exchange.
    prj.layout.connection_sources.push(ConnectionSource { source: "-K8:A1".into(), target: "-K9:A1".into() });
    exchange(&mut prj, "-K1:A1", "-K2:A1").unwrap();
    assert_eq!(prj.layout.connection_sources, vec![ConnectionSource { source: "-K2:A1".into(), target: "-K1:A1".into() }]);
}
