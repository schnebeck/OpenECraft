use super::*;
use openecraft_core::checks::*;

#[test]
fn a_removed_function_part_is_reported_at_its_symbol() {
    let mut prj = Project::default();
    let mut s = openecraft_core::model::SymbolInst { id: 900, sym: "coil".into(), tag: "-K1".into(), ..Default::default() };
    s.values.insert("function.part_number".into(), "OLD.PART".into());
    prj.pages[0].symbols.push(s);
    let issues = check_function_parts(&prj);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Error);
    assert!(issues[0].message().contains("OLD.PART"));
    prj.devices.entry("-K1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: "OLD.PART".into(), count: 1, total:false, ..Default::default() });
    assert!(check_function_parts(&prj).is_empty());
}
use openecraft_core::sample::demo_project;

#[test]
fn part_numbers_that_differ_only_in_case_are_reported_once_per_group() {
    let part = |number: &str| openecraft_core::model::Part { number: number.into(), ..Default::default() };
    let mut prj = demo_project();
    let check = builtin().into_iter().find(|c| c.name == "part_number_case").expect("registered");
    let run = |prj: &Project| (check.run)(prj, &openecraft_core::analysis::Analysis::build(prj)).unwrap();
    assert!(run(&prj).is_empty());
    prj.parts.extend(["SIE.3RT2015", "Sie.3rt2015", "PX.A-1", "PX.A-2", "SIE.3RT2015", "px.a-1", "Ü.1", "ü.1", "STRASSE-1", "Straße-1"].map(part));
    let issues = run(&prj);
    let messages: Vec<String> = issues.iter().map(|i| i.message()).collect();
    assert_eq!(issues.len(), 4, "{messages:?}");
    assert!(issues.iter().all(|i| i.severity == Severity::Warning && i.target.is_none()));
    assert!(messages[0].contains("SIE.3RT2015, Sie.3rt2015") && !messages[0].contains("SIE.3RT2015, Sie.3rt2015, SIE"), "{}", messages[0]);
    assert!(messages[1].contains("PX.A-1, px.a-1") && !messages[1].contains("A-2"), "{}", messages[1]);
    assert!(messages[2].contains("Ü.1, ü.1"), "{}", messages[2]);
    assert!(messages[3].contains("STRASSE-1, Straße-1"), "{}", messages[3]);
    prj.parts.retain(|p| !["Sie.3rt2015", "px.a-1", "ü.1", "Straße-1"].contains(&p.number.as_str()));
    assert!(run(&prj).is_empty());
}

#[test]
fn values_at_levels_no_longer_allowed_are_reported_with_the_fix_that_removes_them() {
    use openecraft_core::properties::{define, set_project_default, ObjectClass, PropDef};
    let mut prj = Project::default();
    let d = PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Device, ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    set_project_default(&mut prj, "user.zone", "P").unwrap();
    let check = builtin().into_iter().find(|c| c.name == "values_at_disallowed_levels").expect("registered");
    assert_eq!(check.trade, "", "a check of the property definitions runs under a scheme of any trade");
    let run = |prj: &Project| (check.run)(prj, &openecraft_core::analysis::Analysis::build(prj)).unwrap();
    assert!(run(&prj).is_empty(), "the project level is allowed");
    define(&mut prj, PropDef { override_levels: vec!["object".into()], ..d }).unwrap();
    let issues = run(&prj);
    assert_eq!(issues.len(), 1);
    assert_eq!((issues[0].severity, issues[0].message()), (Severity::Warning, "user.zone keeps values for the project that its definition no longer allows (1 in all)".to_string()));
    let fix = issues[0].fix.as_ref().expect("a quick fix");
    assert_eq!((fix.command.as_str(), &fix.args), ("remove_disallowed_values", &serde_json::json!({})));
    openecraft_core::properties::remove_disallowed_values(&mut prj);
    assert!(run(&prj).is_empty());
}

#[test]
fn the_expensive_formats_check_fires_above_its_limit_only() {
    use openecraft_core::block_format::EXPENSIVE_STEPS;
    use openecraft_core::properties::{define, FormatDef, Group, ObjectClass, PropDef};
    let block = |key: &str, items: usize| PropDef {
        key: key.into(),
        name: key.into(),
        class: ObjectClass::Device,
        group: Group::User,
        override_levels: vec!["library".into()],
        format: FormatDef { text: format!("join(\",\", {})", vec!["1"; items].join(", ")), ..Default::default() },
        ..Default::default()
    };
    let mut prj = Project::default();
    define(&mut prj, block("user.cheap", 100)).unwrap();
    assert!(check_expensive_formats(&prj.property_db).is_empty());
    define(&mut prj, block("user.dear", EXPENSIVE_STEPS as usize)).unwrap();
    let issues = check_expensive_formats(&prj.property_db);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Warning);
    assert!(issues[0].message().contains("user.dear"), "{}", issues[0].message());
    // It is a registered check of the built-in list.
    let check = builtin().into_iter().find(|c| c.name == "expensive_formats").expect("registered");
    let an = openecraft_core::analysis::Analysis::build(&prj);
    assert_eq!((check.run)(&prj, &an).unwrap().len(), 1);
    // A format of a quarter of the limit is not flagged.
    let mut prj = Project::default();
    define(&mut prj, block("user.cheap", EXPENSIVE_STEPS as usize / 4)).unwrap();
    assert!(check_expensive_formats(&prj.property_db).is_empty());
}

#[test]
fn built_in_checks_have_unique_snake_case_names() {
    let checks = builtin();
    let mut names = std::collections::HashSet::new();
    for c in &checks {
        assert!(c.name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'), "{}", c.name);
        assert!(names.insert(c.name.clone()), "duplicate check {}", c.name);
        assert!(!c.title.is_empty());
    }
    assert!(checks.len() > 20);
}

#[test]
fn build_leaves_the_issues_to_the_checks() {
    let prj = demo_project();
    assert!(Analysis::build(&prj).issues.is_empty());
    let an = crate::checked_analysis(&prj);
    assert_eq!(an.issues.len(), run_builtin(&prj, &an).len());
    assert!(an.issues.windows(2).all(|w| w[0].severity <= w[1].severity), "sorted by severity");
}

#[test]
fn check_schemes_are_exchanged_without_the_accepted_messages() {
    let mut a = openecraft_core::sample::demo_project();
    a.check_settings.disabled.push("cables".into());
    a.check_settings.levels.insert("devices.abc123".into(), openecraft_core::model::checks::Level::Info);
    a.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "x".into(), message: "m".into(), ..Default::default() });
    let json = scheme_json(&a);
    assert!(!json.contains("accepted"));
    let mut b = openecraft_core::sample::demo_project();
    b.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "y".into(), ..Default::default() });
    apply_scheme(&mut b, &json).unwrap();
    assert_eq!(b.check_settings.disabled_checks(), vec!["cables".to_string()]);
    assert_eq!(b.check_settings.message_levels().len(), 1);
    assert_eq!(b.check_settings.accepted.len(), 1, "own acceptances stay");
    assert!(apply_scheme(&mut b, "[1, 2]").is_err());
}

/// Regression: a project file or any other JSON object was taken as an empty scheme
/// and switched every check on again.
#[test]
fn other_json_objects_are_no_check_scheme() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.check_settings.disabled.push("cables".into());
    let project_file = serde_json::to_string(&openecraft_core::sample::demo_project()).unwrap();
    for json in [project_file.as_str(), r#"{"name": "x"}"#, "5"] {
        let err = apply_scheme(&mut prj, json).unwrap_err();
        assert!(err.contains("Not a check scheme"), "{err}");
    }
    assert_eq!(prj.check_settings.disabled_checks(), vec!["cables".to_string()], "unchanged");
    apply_scheme(&mut prj, "{}").unwrap();
    assert!(prj.check_settings.disabled_checks().is_empty(), "an empty scheme switches every check on");
}

#[test]
fn a_wire_ending_in_empty_space_is_reported() {
    let mut prj = demo_project();
    let open = |prj: &Project| {
        let an = crate::checked_analysis(prj);
        run_builtin(prj, &an).iter().filter(|i| i.message().starts_with("Wire ends open")).count()
    };
    assert_eq!(open(&prj), 0);
    let pi = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.wires.is_empty()).unwrap();
    let id = prj.new_id();
    prj.pages[pi].wires.push(Wire { id, a: openecraft_core::geom::p(300.0, 200.0), b: openecraft_core::geom::p(320.0, 200.0), ..Default::default() });
    assert_eq!(open(&prj), 2, "both ends of a lone wire");
    let an = crate::checked_analysis(&prj);
    let issue = run_builtin(&prj, &an).into_iter().find(|i| i.message().starts_with("Wire ends open")).unwrap();
    assert_eq!(issue.severity, Severity::Warning);
    assert_eq!(issue.target, Some((pi, id)));
}

#[test]
fn poles_drawn_one_by_one_are_one_device() {
    let mut prj = demo_project();
    let twice = |prj: &Project| {
        let idx = openecraft_core::index::Index::build(prj);
        let nl = openecraft_core::netlist::Netlist::build(prj, true);
        check(prj, &idx, &nl).iter().filter(|i| i.message().starts_with("=") || i.message().contains("main function placed")).map(|i| i.message()).collect::<Vec<_>>()
    };
    assert!(twice(&prj).is_empty());
    // A second breaker -F1: its part has one breaker function.
    let pi = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-F1")).unwrap();
    let mut second = prj.pages[pi].symbols.iter().find(|s| s.tag == "-F1").unwrap().clone();
    second.id = prj.new_id();
    second.pos = openecraft_core::geom::p(360.0, 200.0);
    prj.pages[pi].symbols.push(second);
    assert_eq!(twice(&prj), ["-F1: main function placed 2 times"]);
    // Two breakers in the parts of -F1: two poles of one device.
    prj.devices.get_mut("-F1").unwrap().parts[0].count = 2;
    assert!(twice(&prj).is_empty());
    // Not when the second is of another kind.
    prj.pages[pi].symbols.last_mut().unwrap().sym = "fuse".into();
    assert_eq!(twice(&prj), ["-F1: main function placed 2 times"]);
}

#[test]
fn a_duct_too_small_for_its_wires_is_an_error() {
    let mut prj = Project::default();
    let mut e = openecraft_core::panel::Enclosure { name: "+A".into(), ..Default::default() };
    e.items.push(openecraft_core::panel::PanelItem { id: 7, kind: openecraft_core::panel::ItemKind::Duct, x: 0.0, y: 0.0, w: 400.0, h: 40.0, d: 60.0, ..Default::default() });
    prj.layout.enclosures.push(e);
    let fill = |diameters: Vec<f32>| openecraft_core::panel::DuctFill { enclosure: 0, duct: 7, capacity: 2400.0, percent: 10.0, from: 0.0, to: 100.0, wires: diameters.len(), total_wires: diameters.len(), diameters };
    // Two 28.7 mm wires on top of each other need 57.6 mm, the duct is 55.5 deep inside.
    let issues = check_duct_fill(&prj, &[fill(vec![28.7, 28.7])]);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Error);
    assert!(issues[0].message().starts_with("+A: cable duct at ") && issues[0].message().contains("its 2 wires cannot be routed"), "{}", issues[0].message());
    assert!(check_duct_fill(&prj, &[fill(vec![28.7])]).is_empty());
}

#[test]
fn wires_a_clamp_does_not_take_are_reported() {
    let mut prj = demo_project();
    let an = crate::checked_analysis(&prj);
    assert!(builtin().iter().any(|c| c.name == "clamp_wires"));
    assert!(check_clamp_wires(&prj, &an.connections).is_empty(), "the catalog parts give no limits");
    // A device end of a connection whose device has a part.
    let end = an
        .connections
        .iter()
        .flat_map(|c| [c.a, c.b])
        .find(|e| {
            let s = &prj.pages[e.page].symbols[e.sym];
            let named = s.pins.get(e.pin).is_some_and(|p| !p.is_empty());
            named && prj.symbol(&s.sym).is_some_and(|d| d.func.has_tag() && d.func != Func::Terminal) && !openecraft_core::parts::device_parts(&prj, None, &s.tag).is_empty()
        })
        .unwrap();
    let s = prj.pages[end.page].symbols[end.sym].clone();
    let pin = s.pins[end.pin].clone();
    let mut part = openecraft_core::parts::device_parts(&prj, None, &s.tag)[0].clone().into_owned();
    part.connection_points = vec![openecraft_parts::ConnectionPoint { pin: pin.clone(), min_cross_section: 0.5, max_cross_section: 2.5, max_wires: 1, ..Default::default() }];
    prj.parts.retain(|p| p.number != part.number);
    prj.parts.push(part);
    // Three wires at the point: one fits, one too thick, one too thin.
    let far = an.connections.iter().flat_map(|c| [c.a, c.b]).find(|e| clamp_at(&prj, *e).is_none()).unwrap();
    let wire = |cs: &str| openecraft_core::netlist::Connection { a: end, b: far, cross_section: cs.into(), ..an.connections[0].clone() };
    let issues: Vec<String> = check_clamp_wires(&prj, &[wire("1.5"), wire("4 mm²"), wire("0,25")]).iter().map(|i| i.message()).collect();
    let at = format!("{}:{pin}", s.tag);
    assert_eq!(
        issues,
        [
            format!("{at}: 3 wires end there, the connection point takes 1"),
            format!("{at}: a wire of 4 mm² is thicker than the connection point takes (at most 2.5 mm²)"),
            format!("{at}: a wire of 0.25 mm² is thinner than the connection point takes (at least 0.5 mm²)"),
        ]
    );
    assert!(check_clamp_wires(&prj, &[wire("1.5")]).is_empty());
}

#[test]
fn wire_ends_without_a_fitting_ferrule_are_reported() {
    let mut prj = openecraft_core::sample::demo_project();
    let an = crate::checked_analysis(&prj);
    assert!(!an.wiring.is_empty());
    assert!(check_ferrule_sizes(&prj, &an.ends, &an.wiring).is_empty());
    // AWG and in-between sizes take the next larger ferrule: nothing to report.
    let mut wiring = an.wiring.clone();
    wiring[0].cross_section = "14 AWG".into();
    wiring[1].cross_section = "2.08 mm²".into();
    assert!(check_ferrule_sizes(&prj, &an.ends, &wiring).is_empty());
    // Larger than the largest ferrule: both ends of the wire.
    wiring[0].cross_section = "185 mm²".into();
    let issues = check_ferrule_sizes(&prj, &an.ends, &wiring);
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(issues[0].message().contains("185 mm²") && issues[0].message().contains(&wiring[0].from), "{}", issues[0].message());
    // Without ferrules there is nothing missing.
    prj.layout.ferrules = false;
    assert!(check_ferrule_sizes(&prj, &an.ends, &wiring).is_empty());
}

/// -X1:1 drawn on levels 1, 2 and 3 of one block (levels on the symbols).
fn stacked_terminals() -> Project {
    let mut prj = demo_project();
    let first = openecraft_core::strips::terminals(&prj, "-X1")[0].clone();
    for (dx, level) in [(200.0, 2), (240.0, 3)] {
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = prj.new_id();
        sym.pos.x += dx;
        sym.level = Some(level);
        prj.pages[first.page].symbols.push(sym);
    }
    prj
}

#[test]
fn the_levels_of_one_block_are_no_designation_used_twice() {
    let prj = stacked_terminals();
    let an = crate::checked_analysis(&prj);
    // Only the copies' own connection points are open (they have no wires).
    let messages: Vec<String> = an.issues.iter().filter(|i| i.severity != Severity::Info).map(|i| i.message()).filter(|m| !m.starts_with("Open connection point -X1:1@")).collect();
    let plain: Vec<String> = crate::checked_analysis(&demo_project()).issues.iter().filter(|i| i.severity != Severity::Info).map(|i| i.message()).collect();
    assert_eq!(messages, plain, "a stacked block adds no warning");
    // The same key twice is reported.
    let mut twice = stacked_terminals();
    let top = openecraft_core::strips::terminals(&twice, "-X1").into_iter().find(|t| t.key == "1@3").unwrap();
    let mut copy = twice.pages[top.page].symbols[top.sym].clone();
    copy.id = twice.new_id();
    copy.pos.x += 40.0;
    twice.pages[top.page].symbols.push(copy);
    let an = crate::checked_analysis(&twice);
    assert!(an.issues.iter().any(|i| i.message().contains("designation '1@3' used more than once")));
}

#[test]
fn the_clamps_of_two_levels_are_apart() {
    let mut prj = stacked_terminals();
    let mut part = openecraft_core::strips::terminal_part(&prj, "-X1", false).unwrap().into_owned();
    part.connection_points = vec![openecraft_parts::ConnectionPoint { pin: "1".into(), min_cross_section: 0.5, max_cross_section: 2.5, max_wires: 1, ..Default::default() }];
    prj.parts.retain(|p| p.number != part.number);
    prj.parts.push(part);
    let an = crate::checked_analysis(&prj);
    let ends: Vec<PinRef> = openecraft_core::strips::terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").take(2).map(|t| PinRef { page: t.page, sym: t.sym, pin: 0 }).collect();
    let far = an.connections.iter().flat_map(|c| [c.a, c.b]).find(|e| clamp_at(&prj, *e).is_none()).unwrap();
    let wire = |a| openecraft_core::netlist::Connection { a, b: far, cross_section: "1.5".into(), ..an.connections[0].clone() };
    // One wire at level 1 and one at level 2: each clamp takes one.
    assert!(check_clamp_wires(&prj, &[wire(ends[0]), wire(ends[1])]).is_empty());
    assert_eq!(clamp_at(&prj, ends[1]).unwrap().0, "-X1:1@2 (1)");
}

/// The clamps of a terminal go by the place of their connection points: a terminal with
/// two clamps a side (term_4) has pins 0 and 1 at the top (side 1) and 2 and 3 at the
/// bottom (side 2), named 1.1, 1.2, 2.1, 2.2; a plain terminal has sides 1 and 2.
#[test]
fn terminal_clamps_go_by_the_place_of_their_pins() {
    let prj = openecraft_core::sample::demo_project();
    let four = prj.symbol("term_4").unwrap();
    assert_eq!((0..4).map(|p| terminal_side(&four, p)).collect::<Vec<_>>(), [1, 1, 2, 2]);
    assert_eq!((0..4).map(|p| clamp_name(&four, p)).collect::<Vec<_>>(), ["1.1", "1.2", "2.1", "2.2"]);
    let two = prj.symbol("term").unwrap();
    assert_eq!((0..2).map(|p| clamp_name(&two, p)).collect::<Vec<_>>(), ["1", "2"]);
}

/// A device with an accessory whose number holds a placeholder the template does not define: it fits none of the
/// device's parts.
fn with_a_loose_accessory(prj: &mut Project) {
    let number = "ZZ.ACC-{size}";
    prj.parts.push(openecraft_core::parts::Part { number: number.into(), accessory: true, ..Default::default() });
    prj.devices.entry("-ZZ-F1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: number.into(), count: 1, total: false, ..Default::default() });
}

/// A device whose part lacks the accessory it requires (roadmap 2.22).
fn with_a_missing_required_accessory(prj: &mut Project) {
    use openecraft_core::parts::Part;
    prj.parts.push(Part { number: "ZZ.K".into(), required_accessories: vec!["ZZ.AUX".into()], ..Default::default() });
    prj.parts.push(Part { number: "ZZ.AUX".into(), accessory: true, fits: vec!["ZZ.K".into()], ..Default::default() });
    let id = prj.new_id();
    prj.devices.entry("-ZZ-K1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: "ZZ.K".into(), id, ..Default::default() });
}

/// The template defines the placeholder of [`with_a_loose_accessory`]: the accessory is not reported.
fn with_the_placeholder_defined(prj: &mut Project) {
    prj.template.parameters.push(openecraft_core::model::project_template::TemplateParameter { name: "size".into(), ..Default::default() });
}

/// The pins of the plug `-X11`, as (page, symbol).
fn pins_of_x11(prj: &Project) -> Vec<(usize, usize)> {
    prj.pages.iter().enumerate().flat_map(|(pi, p)| p.symbols.iter().enumerate().filter(|(_, s)| s.tag == "-X11").map(move |(si, _)| (pi, si))).collect()
}

fn with_a_pin_placed_twice(prj: &mut Project) {
    let (pi, si) = pins_of_x11(prj)[0];
    let mut pin = prj.pages[pi].symbols[si].clone();
    pin.id = prj.new_id();
    prj.pages[pi].symbols.push(pin);
}

fn with_a_pin_the_part_lacks(prj: &mut Project) {
    let (pi, si) = pins_of_x11(prj)[1];
    prj.pages[pi].symbols[si].label = "99".into();
}

/// The first busbar system with the bars 30 mm apart instead of 60: the devices on it do not fit.
fn with_busbars_apart(prj: &mut Project) {
    let bar = prj.layout.enclosures.iter_mut().flat_map(|e| e.items.iter_mut()).find(|i| i.kind == openecraft_core::panel::ItemKind::Busbar).unwrap();
    (bar.y, bar.h) = (bar.y + 30.0, 90.0);
}

fn with_separated_cabinets(prj: &mut Project) {
    prj.layout.enclosures.iter_mut().for_each(|e| e.separation = Some(openecraft_core::model::panel::Separation::Form4b));
}

/// Four partitions in the cabinets: their temperature rise cannot be calculated.
fn with_partitioned_cabinets(prj: &mut Project) {
    prj.layout.enclosures.iter_mut().for_each(|e| e.climate.partitions = 4);
}

fn with_a_supply_that_is_too_small(prj: &mut Project) {
    prj.electrical.supply.rated_current = 0.1;
}

fn with_a_potential_defined_twice(prj: &mut Project) {
    let def = openecraft_core::model::potentials::PotentialDef { name: "ZZ".into(), ..Default::default() };
    prj.potentials.extend([def.clone(), def]);
}

/// Examples with what none has for the checks of the busbars, the separation, the temperature rise, the plugs, the
/// connectors and the accessories.
fn with_what_the_checks_of_the_layout_and_the_plugs_find() -> Vec<(String, Project)> {
    let mut cabinets = openecraft_core::sample::example("building_services").unwrap();
    [with_busbars_apart, with_separated_cabinets, with_partitioned_cabinets].iter().for_each(|edit| edit(&mut cabinets));
    let mut plugs = openecraft_core::sample::example("connector_handling").unwrap();
    [with_a_pin_placed_twice, with_a_pin_the_part_lacks, with_a_loose_accessory].iter().for_each(|edit| edit(&mut plugs));
    vec![("building services with busbars apart and separated, partitioned cabinets".into(), cabinets), ("connector handling with a pin twice, a pin the part lacks and a loose accessory".into(), plugs)]
}

#[test]
fn the_checks_of_the_layout_the_plugs_and_the_loads_are_kept_by_an_unrelated_edit_and_run_again_after_an_edit_of_what_they_read() {
    use openecraft_core::sample::{demo_project, example};
    // Each check with a project that has none of its issues and the edits of what it reads that make them, one after the
    // other. The cases run side by side: each analysis of building_services takes seconds.
    let cases: Vec<Case> = vec![
        ("accessories", demo_project, vec![with_a_loose_accessory, with_the_placeholder_defined]),
        ("required_accessories", demo_project, vec![with_a_missing_required_accessory]),
        ("busbars", || example("building_services").unwrap(), vec![with_busbars_apart]),
        ("potentials", demo_project, vec![with_a_potential_defined_twice]),
        ("plugs", || example("connector_handling").unwrap(), vec![with_a_pin_placed_twice]),
        ("connectors", || example("connector_handling").unwrap(), vec![with_a_pin_the_part_lacks]),
        ("temperature_rise", || example("building_services").unwrap(), vec![with_partitioned_cabinets]),
        ("separation", || example("building_services").unwrap(), vec![with_separated_cabinets]),
        ("loads", || example("star_delta_starter").unwrap(), vec![with_a_supply_that_is_too_small]),
    ];
    openecraft_core::parallel::par_map(&cases, |&(name, project, ref edits)| {
        let mut prj = project();
        let all = builtin();
        let check = all.iter().find(|c| c.name == name).unwrap();
        assert!(matches!(&check.reads, openecraft_core::ext::Reads::Declared(d) if !d.areas.is_empty()), "{name} declares its areas");
        let mut cache = openecraft_core::analysis::QueryDb::default();
        let first = ask(&mut cache, check, &prj);
        let ran = cache.checks_mut().recomputed();
        // The project info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        assert_eq!(ask(&mut cache, check, &prj), first, "{name}");
        assert_eq!(cache.checks_mut().recomputed(), ran, "{name}: nothing it reads changed");
        let (mut before, mut ran) = (first, ran);
        for edit in edits {
            edit(&mut prj);
            let found = ask(&mut cache, check, &prj);
            assert_ne!(found, before, "{name}: the edit changes its issues");
            assert_eq!(cache.checks_mut().recomputed(), ran + 1, "{name}: computed again");
            (before, ran) = (found, ran + 1);
        }
    });
}

/// The functions of the checks that declare their areas, on the whole project (as they ran when they read
/// everything).
fn on_the_whole_project(name: &str, prj: &Project, an: &Analysis) -> Vec<Issue> {
    match name {
        "devices" => check(prj, &an.index, &an.netlist),
        "jumpered_open_points" => open_points(prj, &an.netlist, true),
        "accessories" => check_accessories(prj, &an.index),
        "required_accessories" => check_required_accessories(prj, &an.index),
        "busbars" => openecraft_core::panel::busbars::problems(prj, &an.netlist),
        "potentials" => check_potentials(prj, &an.netlist, &an.open),
        "plugs" => openecraft_core::plugs::problems(prj).into_iter().map(|(message, target)| Issue::plain(Severity::Warning, message, target)).collect(),
        "connectors" => openecraft_core::pinout::problems(prj),
        "temperature_rise" => openecraft_core::climate::rise::problems(prj),
        "separation" => openecraft_core::panel::separation::problems(prj, &an.netlist),
        "loads" => openecraft_core::loads::problems(prj, &an.netlist),
        "single_line" => openecraft_core::singleline::problems(prj, &an.index, &an.netlist).into_iter().map(|(severity, message, target)| Issue::plain(severity, message, target)).collect(),
        "twin_ferrules" => check_twin_ferrules(prj, &an.ends),
        "open_wire_ends" => check_open_wire_ends(prj),
        "orphan_definition_point" => openecraft_core::conndef::orphans(prj),
        "cable_cores" => check_cable_cores(prj, &an.connections),
        "conflicting_definition_points" => [openecraft_core::conndef::conflicts(prj, &an.open), openecraft_core::conndef::drawn_plans(prj, &an.connections)].concat(),
        "fluid_and_process" => check_fluid_and_process(prj, &an.index, &an.open),
        "structure" => {
            let mut v: Vec<Issue> = openecraft_core::structure::problems(prj).into_iter().map(|message| Issue::plain(Severity::Warning, message, None)).collect();
            v.extend(openecraft_core::structure_boxes::problems(prj));
            v
        }
        "wires" => check_wires(prj, &an.netlist, &an.open),
        "terminal_strips_and_plc" => check_strips_and_plc(prj, &an.netlist),
        "letter_codes" => openecraft_core::letter_codes::problems(prj),
        "plc_hardware" => openecraft_core::plc_hw::problems(prj),
        "page_numbers" => check_page_numbers(prj),
        "interruption_directions" => check_interruption_directions(prj, &an.index),
        "readability" => check_readability(prj, &an.index, &an.netlist, &an.open),
        _ => unreachable!("{name}"),
    }
}

/// The demo with what no example has: twin ferrules chosen at a terminal with two wires, wires and cables too thin
/// and too long, an identifier of the structure management that is not defined, a PCT loop without an instrument, a
/// wire that ends open in the middle of a page whose frame is of the project, two notes on each other, a cable defined twice and a core of it that carries a connection not drawn, a jumper on a
/// terminal that is not placed, a device of a letter-code class that does not exist and a PLC station on a bus system
/// that does not exist (so the PLC cards on the pages are not assigned to a station), a page with the name of
/// another and interruption points running from page to page, the first of them set to incoming.
fn odd_demo() -> Project {
    let mut odd = demo_project();
    let an = Analysis::build(&odd);
    let at = an.ends.points().find(|p| an.ends.wires_at(p).len() == 2).expect("a point with two wires").to_string();
    odd.layout.ferrules = true;
    let to = an.ends.wires_at(&at)[0].0.clone();
    openecraft_core::production::set_termination(&mut odd, &at, &to, Some(openecraft_core::production::Termination::TwinFerrule));
    odd.pages.iter_mut().flat_map(|p| p.wires.iter_mut()).for_each(|w| w.cross_section = "0.5 mm²".into());
    odd.cables.iter_mut().for_each(|c| (c.cross_section, c.length) = ("0.5 mm²".into(), 5000.0));
    odd.structures.define(openecraft_core::model::structure::Aspect::Function, "ZZ", "Defined");
    let mut unknown_class = openecraft_core::model::DeviceData::default();
    unknown_class.values.insert(openecraft_core::letter_codes::DEVICE_CLASS.into(), "no_such_class".into());
    odd.devices.insert("=UNDEFINED-K99".into(), unknown_class);
    odd.pct_loops.push(openecraft_core::model::process::PctLoop { name: "999".into(), ..Default::default() });
    let page = odd.pages.iter().position(|p| p.kind == PageKind::Schematic).expect("a schematic");
    let id = odd.new_id();
    let open = openecraft_core::model::Wire { id, a: openecraft_core::geom::P { x: 200.0, y: 271.0 }, b: openecraft_core::geom::P { x: 208.0, y: 271.0 }, ..Default::default() };
    odd.pages[page].wires.push(open);
    // A definition point on no wire.
    let point = odd.new_id();
    odd.pages[page].conn_defs.push(openecraft_core::model::ConnDef { id: point, pos: openecraft_core::geom::P { x: 2.0, y: 2.0 }, ..Default::default() });
    // Two points on one wire that contradict each other.
    for (x, color) in [(202.0, "BU"), (206.0, "RD")] {
        let point = odd.new_id();
        odd.pages[page].conn_defs.push(openecraft_core::model::ConnDef { id: point, pos: openecraft_core::geom::P { x, y: 271.0 }, line: id, t: (x - 200.0) / 8.0, color: color.into(), ..Default::default() });
    }
    let mut frame = openecraft_core::frame::of_page(&odd, page);
    (frame.name, frame.columns) = ("Odd".into(), 4);
    openecraft_core::frame::set(&mut odd, frame).expect("the frame of the project");
    odd.pages[page].frame = "Odd".into();
    let twice = odd.cables[0].clone();
    odd.cables.push(twice);
    // A core that carries a connection not drawn.
    let core = odd.new_id();
    let name = odd.cables[0].core_list()[0].clone();
    odd.cables[0].core_rows.push(openecraft_core::model::line::Core { id: core, name, connection: "999999:0-999998:0".parse().ok(), spare: false });
    let strip = openecraft_core::strips::strip_tags(&odd).into_iter().next().expect("a terminal strip");
    odd.strips.entry(strip).or_default().links.push(openecraft_core::model::JumperLink::new(999_999, 999_998, Default::default()));
    odd.plc.stations.push(openecraft_core::model::plc_hw::Station { name: "ZZ-PLC".into(), network_name: "NO-SUCH-BUS".into(), ..Default::default() });
    let last = odd.pages.len() - 1;
    odd.pages[last].name = odd.pages[0].name.clone();
    odd.xref.interruptions = InterruptionMode::Chain;
    let first = odd.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.sym == "intr" && s.label == "24V").expect("an interruption point 24V");
    first.values.insert(openecraft_core::references::DIRECTION_PROPERTY.into(), "Incoming".into());
    for dx in [0.0, 4.0] {
        let id = odd.new_id();
        odd.pages[page].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: "Overlapping note".into(), ..Default::default() });
    }
    with_a_missing_required_accessory(&mut odd);
    odd
}

/// The examples, the projects of [`with_what_the_checks_of_the_layout_and_the_plugs_find`] (bars apart, separated and
/// partitioned cabinets, a pin placed twice, a pin the part lacks and a loose accessory), the demo, a small benchmark
/// project and the demo with what no example has.
fn projects() -> Vec<(String, Project)> {
    let mut all: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    all.extend(with_what_the_checks_of_the_layout_and_the_plugs_find());
    all.push(("demo".into(), demo_project()));
    all.push(("benchmark".into(), openecraft_core::sample::bench_project(30, 1)));
    all.push(("demo with what no example has".into(), odd_demo()));
    all
}

/// Plan 2.29, PR 2: synced, every sample holds core rows equal to the cores of its wires, and they are no finding.
#[test]
fn the_core_rows_of_the_samples_equal_the_cores_of_their_wires() {
    for (key, mut prj) in projects().into_iter().filter(|(key, _)| key != "demo with what no example has") {
        // The samples changed after they were built had no edit to sync their rows.
        openecraft_core::line::sync(&mut prj);
        let an = Analysis::build(&prj);
        let mut wires: BTreeMap<(String, String), BTreeSet<connection::ConnectionKey>> = BTreeMap::new();
        for c in an.connections.iter().filter(|c| prj.cable(&c.cable).is_some_and(|cable| cable.core_list().contains(&c.core))) {
            wires.entry((c.cable.clone(), c.core.clone())).or_default().insert(c.key);
        }
        let rows: BTreeMap<(String, String), connection::ConnectionKey> = prj.cables.iter().flat_map(|c| c.core_rows.iter().filter_map(move |r| r.connection.map(|k| ((c.tag.clone(), r.name.clone()), k)))).collect();
        assert_eq!(rows.keys().collect::<Vec<_>>(), wires.keys().collect::<Vec<_>>(), "{key}");
        for (core, k) in &rows {
            assert!(wires[core].contains(k), "{key}: {core:?}");
        }
        assert_eq!(check_cable_cores(&prj, &an.connections), [], "{key}");
    }
}

#[test]
fn the_checks_that_declare_their_areas_find_what_they_found_on_the_whole_project() {
    let declared: Vec<Check> = builtin().into_iter().filter(|c| matches!(&c.reads, openecraft_core::ext::Reads::Declared(d) if !d.areas.is_empty())).collect();
    let names: Vec<&str> = declared.iter().map(|c| c.name.as_str()).collect();
    for name in ["twin_ferrules", "structure", "devices", "single_line", "fluid_and_process", "open_wire_ends", "wires", "terminal_strips_and_plc", "letter_codes", "plc_hardware", "accessories", "required_accessories", "busbars", "potentials", "plugs", "connectors", "temperature_rise", "separation", "loads", "page_numbers", "interruption_directions", "readability", "orphan_definition_point", "conflicting_definition_points", "cable_cores"] {
        assert!(names.contains(&name), "{name} declares its areas");
    }
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for (key, prj) in projects() {
        let an = Analysis::build(&prj);
        let mut queries = openecraft_core::ext::CheckQueries::default();
        for c in &declared {
            let whole = on_the_whole_project(&c.name, &prj, &an);
            assert_eq!((c.run)(&prj, &an).unwrap(), whole, "{} on {key}", c.name);
            assert_eq!(queries.issues(c, &prj, &an).unwrap(), whole, "{} on {key}, as a query", c.name);
            *found.entry(c.name.clone()).or_default() += whole.len();
        }
        assert!(queries.undeclared().is_empty(), "{key}: {:?}", queries.undeclared());
    }
    // Equal because both found nothing would prove nothing.
    for c in &declared {
        assert!(found[&c.name] > 0, "{} finds something in one of the projects", c.name);
    }
}

/// An edit of a project.
type Edit = fn(&mut Project);
/// A check, the project it runs on and the edits of what it reads.
type Case = (&'static str, fn() -> Project, Vec<Edit>);

/// The issues of `check` in `prj` analysed with `cache`, through the queries of the cache, with no undeclared read.
fn ask(cache: &mut openecraft_core::analysis::QueryDb, check: &Check, prj: &Project) -> Vec<Issue> {
    let an = cache.analyse(prj);
    let found = cache.checks_mut().issues(check, prj, &an).unwrap();
    assert!(cache.checks_mut().undeclared().is_empty(), "{:?}", cache.checks_mut().undeclared());
    assert_eq!(found, on_the_whole_project(&check.name, prj, &an), "{}: as on the whole project", check.name);
    found
}

#[test]
fn the_wiring_checks_are_kept_by_an_unrelated_edit_and_run_again_after_an_edit_of_what_they_read() {
    // Each check with an edit of an area it reads that changes its issues.
    let edits: [(&str, Edit); 3] = [
        ("wires", |prj| {
            let twice = prj.cables[0].clone();
            prj.cables.push(twice);
        }),
        ("terminal_strips_and_plc", |prj| {
            let strip = openecraft_core::strips::strip_tags(prj).into_iter().next().expect("a terminal strip");
            prj.strips.entry(strip).or_default().links.push(openecraft_core::model::JumperLink::new(999_999, 999_998, Default::default()));
        }),
        ("letter_codes", |prj| {
            let tag = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| !s.tag.is_empty()).expect("a device").tag.clone();
            prj.devices.entry(tag).or_default().values.insert(openecraft_core::letter_codes::DEVICE_CLASS.into(), "no_such_class".into());
        }),
    ];
    for (name, edit) in edits {
        let check = builtin().into_iter().find(|c| c.name == name).unwrap();
        let mut prj = demo_project();
        let mut cache = openecraft_core::analysis::QueryDb::default();
        let first = ask(&mut cache, &check, &prj);
        let ran = cache.checks_mut().recomputed();
        // The project info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        assert_eq!(ask(&mut cache, &check, &prj), first, "{name}");
        assert_eq!(cache.checks_mut().recomputed(), ran, "{name}: nothing it reads changed");
        edit(&mut prj);
        assert_ne!(ask(&mut cache, &check, &prj), first, "{name}: the edit changes its issues");
        assert_eq!(cache.checks_mut().recomputed(), ran + 1, "{name}");
    }
}

/// A wire taken away changes the pages and the netlist at once (no edit changes the netlist alone): the checks
/// run again and find what they find on the whole project (`ask`).
#[test]
fn the_wiring_checks_run_again_after_a_wire_is_taken_away_and_find_what_the_whole_project_has() {
    let mut prj = demo_project();
    let checks: Vec<Check> = builtin().into_iter().filter(|c| ["wires", "terminal_strips_and_plc", "letter_codes"].contains(&c.name.as_str())).collect();
    assert_eq!(checks.len(), 3);
    let mut cache = openecraft_core::analysis::QueryDb::default();
    for c in &checks {
        ask(&mut cache, c, &prj);
    }
    let ran = cache.checks_mut().recomputed();
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    for c in &checks {
        ask(&mut cache, c, &prj);
    }
    assert_eq!(cache.checks_mut().recomputed(), ran + checks.len());
}

#[test]
fn the_plc_hardware_check_is_kept_by_an_unrelated_edit_and_runs_again_after_an_edit_of_the_plc() {
    let check = builtin().into_iter().find(|c| c.name == "plc_hardware").unwrap();
    let mut prj = demo_project();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    // The project info, the revisions, the report blocks and the counter of ids are not read.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.next_id += 10;
    assert_eq!(ask(&mut cache, &check, &prj), first);
    assert_eq!(cache.checks_mut().recomputed(), ran, "nothing it reads changed");
    // Two stations of one name.
    let station = openecraft_core::model::plc_hw::Station { name: "ZZ-PLC".into(), ..Default::default() };
    prj.plc.stations.extend([station.clone(), station]);
    assert_ne!(ask(&mut cache, &check, &prj), first, "the edit changes its issues");
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
}

#[test]
fn the_plc_hardware_check_follows_a_plc_card_placed_on_a_page() {
    // With a station, a PLC card on a page that is assigned to none is reported: the pages are read.
    let check = builtin().into_iter().find(|c| c.name == "plc_hardware").unwrap();
    let mut prj = demo_project();
    let id = prj.new_id();
    prj.plc.stations.push(openecraft_core::model::plc_hw::Station { id, name: "ZZ-PLC".into(), ..Default::default() });
    prj.plc_cards.values_mut().for_each(|c| c.station = id);
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    let cards = openecraft_core::plc::cards(&prj);
    let (page, at) = prj.pages.iter().enumerate().find_map(|(pi, p)| p.symbols.iter().position(|s| cards.contains(&s.tag)).map(|si| (pi, si))).expect("a PLC card on a page");
    let mut card = prj.pages[page].symbols[at].clone();
    (card.id, card.tag) = (prj.next_id + 1000, "=ZZ-A99".into());
    prj.pages[page].symbols.push(card);
    let found = ask(&mut cache, &check, &prj);
    assert_ne!(found, first);
    assert!(found.iter().any(|i| i.message().contains("=ZZ-A99")), "{found:?}");
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
}

#[test]
fn a_makers_enclosure_model_of_another_size_is_reported() {
    // A maker's enclosure of 400 × 500 × 200 mm whose 3D model is 600 mm high.
    let mut prj = Project::default();
    let mut part = openecraft_core::parts::Part { number: "MAKER.BOX".into(), width: 400.0, height: 500.0, depth: 200.0, ..Default::default() };
    part.tech_data = "Enclosure system: compact".into();
    let mut mesh = openecraft_core::parts::Mesh3d::default();
    for tri in openecraft_core::parts::vec3::box_triangles([0.0; 3], [400.0, 600.0, 200.0]) {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend(tri);
        mesh.triangles.push([base, base + 1, base + 2]);
    }
    part.model_3d = Some(mesh.into());
    prj.parts.push(part);
    let e = panel::new_enclosure(&mut prj, "MAKER.BOX", "+BOX");
    prj.layout.enclosures.push(e);
    let issues = check_enclosure_models(&prj);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Warning);
    assert_eq!(issues[0].message(), "+BOX: the 3D model of MAKER.BOX is 400 x 600 x 200 mm, the enclosure 400 x 500 x 200 mm: it is not used, the 3D view shows plain walls");
    prj.layout.enclosures[0].height = 600.0;
    assert!(check_enclosure_models(&prj).is_empty());
    assert!(builtin().iter().any(|c| c.name == "enclosure_models"));
}

#[test]
fn the_declared_fluid_and_process_check_gives_the_issues_of_the_full_project() {
    use openecraft_core::analysis::QueryDb;
    let check = builtin().into_iter().find(|c| c.name == "fluid_and_process").unwrap();
    let mut projects = vec![demo_project(), openecraft_core::sample::bench_project(30, 1)];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.build)()));
    let mut found = 0;
    for mut prj in projects {
        // A loop without an instrument and a link to a fluid device that is not drawn: issues in every project.
        prj.pct_loops.push(openecraft_core::model::process::PctLoop { name: "999".into(), ..Default::default() });
        prj.fluid.links.insert("-QM999".into(), vec!["-MB999".into()]);
        let mut cache = QueryDb::default();
        let an = cache.analyse(&prj);
        let full = check_fluid_and_process(&prj, &an.index, &an.open);
        assert_eq!(cache.checks_mut().issues(&check, &prj, &an).unwrap(), full, "{}", prj.info.name);
        assert!(cache.checks_mut().undeclared().is_empty(), "{:?}", cache.checks_mut().undeclared());
        found += full.len();
    }
    assert!(found > 0);
}

#[test]
fn a_foreign_key_of_a_deleted_object_is_reported() {
    let mut prj = Project::default();
    let page = prj.pages[0].id;
    prj.foreign_keys.put("eplan", "P1", Some(page));
    assert!(foreign_keys_without_object(&prj).is_empty());
    prj.foreign_keys.put("eplan", "P9", Some(999_999));
    let keys = foreign_keys_without_object(&prj);
    assert_eq!(keys, [("eplan".to_string(), "P9".to_string(), 999_999)]);
    let issues = check_foreign_keys(&keys);
    assert_eq!(issues.len(), 1);
    assert!(issues[0].message().contains("P9"));
}

#[test]
fn a_page_name_used_twice_is_reported_once_by_its_full_name() {
    use openecraft_core::model::structure::PageNumbers;
    let check = builtin().into_iter().find(|c| c.name == "page_numbers").expect("registered");
    let run = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap();
    let mut prj = demo_project();
    assert!(run(&prj).is_empty());
    prj.pages[2].name = prj.pages[1].name.clone();
    let issues = run(&prj);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!((issues[0].severity, issues[0].target), (Severity::Warning, Some((2, 0))));
    assert!(issues[0].message().contains(&prj.pages[1].name), "{}", issues[0].message());
    // Pages of different designations may share a number, whichever way the numbers count: cross references show
    // the designation where it differs.
    for numbers in [PageNumbers::PerSection, PageNumbers::PerDesignation] {
        prj.structures.page_numbers = numbers;
        prj.pages[2].designation.insert("document".into(), "EFS".into());
        prj.pages[1].designation.insert("document".into(), "EMA".into());
        assert!(run(&prj).is_empty(), "{numbers:?}");
        prj.pages[1].designation.insert("document".into(), "EFS".into());
        let issues = run(&prj);
        assert_eq!(issues.len(), 1, "{numbers:?}: {issues:?}");
        assert!(issues[0].message().contains("&EFS/"), "{}", issues[0].message());
    }
    // The verification leaves it to the check: one finding, and a project with it still passes.
    let found = openecraft_core::verify::verify_data(&prj);
    assert!(found.findings.iter().all(|f| !f.message.contains("used more than once")), "{:?}", found.findings);
    assert!(found.passed(), "{:?}", found.findings);
}

/// Pages `1`, `2`, … each with interruption points `24V` set to the directions given (`true` outgoing), from page to
/// page.
fn chain(pages: &[&[bool]]) -> Project {
    let mut prj = Project::default();
    prj.xref.interruptions = InterruptionMode::Chain;
    prj.pages.truncate(1);
    for (i, dirs) in pages.iter().enumerate() {
        if i > 0 {
            let id = prj.new_id();
            prj.pages.push(Page::new(id, "1", "", openecraft_core::model::PageKind::Schematic));
        }
        prj.pages[i].name = (i + 1).to_string();
        for (j, out) in dirs.iter().enumerate() {
            let id = prj.new_id();
            let mut s = SymbolInst { id, sym: "intr".into(), label: "24V".into(), pos: openecraft_core::geom::P { x: 40.0 + 40.0 * j as f32, y: 40.0 }, ..Default::default() };
            s.values.insert(openecraft_core::references::DIRECTION_PROPERTY.into(), if *out { "Outgoing" } else { "Incoming" }.into());
            prj.pages[i].symbols.push(s);
        }
    }
    prj
}

#[test]
fn interruption_points_against_their_direction_are_reported_from_page_to_page_only() {
    let check = builtin().into_iter().find(|c| c.name == "interruption_directions").expect("registered");
    let run = |prj: &Project| -> Vec<String> { (check.run)(prj, &Analysis::build(prj)).unwrap().iter().map(|i| i.message()).collect() };
    assert!(run(&chain(&[&[true], &[false, true], &[false]])).is_empty());
    let found = run(&chain(&[&[false], &[false]]));
    assert_eq!(found, ["Interruption point '24V' is set to incoming, but no earlier page has a point of its name"]);
    let found = run(&chain(&[&[true], &[true, true], &[false]]));
    assert_eq!(found, ["Interruption point '24V' goes on at page 2, where no point of its name comes in"]);
    let found = run(&chain(&[&[true], &[false, false], &[false]]));
    assert_eq!(found, ["Interruption point '24V' comes from page 2, where no point of its name goes out"]);
    let found = run(&chain(&[&[true], &[true]]));
    assert_eq!(found, ["Interruption point '24V' is set to outgoing, but no later page has a point of its name"]);
    // The first page goes on and the last comes in whatever their arrows, also as the page a point refers to: a first
    // point drawn incoming (its arrow to the left) without a direction set is no conflict for the next page.
    let mut drawn = chain(&[&[true], &[false, true], &[false]]);
    let first = &mut drawn.pages[0].symbols[0];
    first.values.clear();
    first.rot = 1;
    let at = openecraft_core::index::Loc { page: 0, sym_id: first.id, pos: first.pos };
    assert!(!openecraft_core::index::outgoing(&drawn, &at), "drawn incoming");
    assert!(run(&drawn).is_empty());
    // The directions count only from page to page; on one page the points refer to each other.
    let mut all = chain(&[&[false], &[false]]);
    all.xref.interruptions = InterruptionMode::All;
    assert!(run(&all).is_empty());
    assert!(run(&chain(&[&[false, false]])).is_empty());
    // The issues point at the interruption point.
    let prj = chain(&[&[false], &[false]]);
    let issues = (check.run)(&prj, &Analysis::build(&prj)).unwrap();
    assert!(!issues.is_empty() && issues.iter().all(|i| i.severity == Severity::Warning && i.target.is_some_and(|(p, id)| prj.pages[p].symbols.iter().any(|s| s.id == id))), "{issues:?}");
}

/// Roadmap F15.7, class 022: a placed symbol whose name resolves to no symbol is an error of the check `devices`.
#[test]
fn a_symbol_that_resolves_to_no_symbol_is_an_error() {
    let check = builtin().into_iter().find(|c| c.name == "devices").expect("registered");
    let unknown = |prj: &Project| -> Vec<Issue> { (check.run)(prj, &Analysis::build(prj)).unwrap().into_iter().filter(|i| i.message().starts_with("Unknown symbol")).collect() };
    let mut prj = demo_project();
    assert!(unknown(&prj).is_empty());
    let id = prj.new_id();
    prj.pages[1].symbols.push(SymbolInst { id, sym: "no_such_symbol".into(), ..Default::default() });
    let found = unknown(&prj);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].severity, found[0].target), (Severity::Error, Some((1, id))));
}

#[test]
fn the_examples_and_the_demo_are_readable() {
    let mut all: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    all.push(("demo".into(), demo_project()));
    let mut problems = Vec::new();
    for (key, prj) in all {
        let an = Analysis::build(&prj);
        for i in check_readability(&prj, &an.index, &an.netlist, &an.open) {
            problems.push(format!("{key} page {}: {}", i.target.map_or(0, |t| t.0 + 1), i.message()));
        }
    }
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn readability_finds_on_the_parts_it_declares_what_it_finds_on_the_whole_project() {
    // The examples with the texts of their interruption points in their automatic places
    // beside them, not along the conductor: names and cross references run into the next point.
    let check = builtin().into_iter().find(|c| c.name == "readability").unwrap();
    let mut found = 0;
    for e in openecraft_core::sample::EXAMPLES.iter().take(14) {
        let mut prj = (e.build)();
        prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).filter(|s| s.sym == "intr").for_each(|s| (s.text_along, s.label_place, s.xref_place) = (false, None, None));
        let an = Analysis::build(&prj);
        let whole = check_readability(&prj, &an.index, &an.netlist, &an.open);
        assert_eq!((check.run)(&prj, &an).unwrap(), whole, "{}", e.key);
        found += whole.len();
    }
    assert!(found > 0);
}

#[test]
fn readability_warns_once_per_item_and_message_on_each_page() {
    // Three notes in a row, each on the ones before: the third runs into two texts of the
    // same name and is warned once. The same row on a second page is warned there too.
    let mut prj = Project::default();
    for dx in [0.0, 2.0, 4.0] {
        let id = prj.new_id();
        prj.pages[0].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: "Note".into(), ..Default::default() });
    }
    let page = prj.pages[0].clone();
    prj.pages.push(page);
    let an = Analysis::build(&prj);
    let issues = check_readability(&prj, &an.index, &an.netlist, &an.open);
    let ids: Vec<u64> = prj.pages[0].texts.iter().map(|t| t.id).collect();
    let targets: Vec<Option<(usize, u64)>> = issues.iter().map(|i| i.target).collect();
    assert_eq!(targets, [Some((0, ids[1])), Some((0, ids[2])), Some((1, ids[1])), Some((1, ids[2]))], "{issues:?}");
    assert!(issues.iter().all(|i| i.message() == "A text of \"Note\" overlaps a text of \"Note\""), "{issues:?}");
}

#[test]
fn readability_warns_of_texts_off_the_drawing_area_too_small_or_too_close() {
    use openecraft_core::{geom::P, settings};
    let mut prj = Project::default();
    for (x, y, size, text) in [(200.0, 100.0, 3.0, "Read"), (200.0, 265.0, 3.0, "Low"), (200.0, 2.0, 3.0, "High"), (200.0, 150.0, 1.2, "Tiny"), (200.0, 103.5, 3.0, "Below")] {
        let id = prj.new_id();
        prj.pages[0].texts.push(TextItem { id, pos: P { x, y }, text: text.into(), size, ..Default::default() });
    }
    let messages = |prj: &Project| {
        let an = Analysis::build(prj);
        check_readability(prj, &an.index, &an.netlist, &an.open).iter().map(|i| i.message()).collect::<Vec<_>>()
    };
    let placed = ["A text of \"Low\" runs into the title block", "A text of \"High\" leaves the drawing area"];
    assert_eq!(messages(&prj), [placed[0], placed[1], "A text of \"Tiny\" is 1.2 mm high, less than 1.8 mm"]);
    settings::set(&mut prj, settings::MIN_TEXT_HEIGHT, "0").unwrap();
    settings::set(&mut prj, settings::TEXT_CLEARANCE, "1").unwrap();
    assert_eq!(messages(&prj), ["A text of \"Below\" is closer than 1 mm to a text of \"Read\"", placed[0], placed[1]]);
    // Below the least height an error, with the minimum switched off too.
    prj.pages[0].texts.iter_mut().find(|t| t.text == "Tiny").unwrap().size = 0.8;
    let an = Analysis::build(&prj);
    let tiny: Vec<Issue> = check_readability(&prj, &an.index, &an.netlist, &an.open).into_iter().filter(|i| i.message().contains("Tiny")).collect();
    assert_eq!(tiny.len(), 1, "{tiny:?}");
    assert_eq!((tiny[0].severity, tiny[0].message()), (Severity::Error, "A text of \"Tiny\" is 0.8 mm high, less than the least height of 1 mm".to_string()));
}

/// A check with an entry per page finds on each page what its whole run finds there (roadmap
/// F15.3): two texts on each other on a page of the demo.
#[test]
fn the_entries_per_page_find_what_the_whole_checks_find_on_each_page() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic).unwrap();
    for (dx, text) in [(0.0, "First note"), (4.0, "Second note")] {
        let id = prj.new_id();
        prj.pages[page].texts.push(TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: text.into(), ..Default::default() });
    }
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let paged: Vec<Check> = builtin().into_iter().filter(|c| c.pages.is_some()).collect();
    assert!(paged.iter().any(|c| c.name == "readability"));
    for c in paged {
        assert_eq!(c.scope, openecraft_core::ext::Scope::Local, "{}", c.name);
        let whole: Vec<Issue> = (c.run)(&prj, &an).unwrap().into_iter().filter(|i| i.target.is_some()).collect();
        let one = c.pages.as_ref().unwrap();
        let by_page: Vec<Issue> = (0..prj.pages.len()).flat_map(|p| one(&prj, &an, &[p]).unwrap()).collect();
        assert_eq!(by_page, whole, "{}", c.name);
        let all: Vec<usize> = (0..prj.pages.len()).collect();
        assert_eq!(one(&prj, &an, &all).unwrap(), whole, "{} on all pages at once", c.name);
        assert!(!whole.is_empty() || c.name != "readability");
    }
}

/// Roadmap 2.34 PR 2: the findings about a device name it by its object and a discriminator of their own, so a
/// finding accepted stays accepted after the device is renamed and moved, though its message names the new tag and place.
#[test]
fn an_accepted_finding_stays_accepted_after_its_device_is_renamed_and_moved() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), tag: "-K1".into(), pos: openecraft_core::geom::P { x: 100.0, y: 100.0 }, ..Default::default() });
    let about = |prj: &Project| run_builtin(prj, &Analysis::build(prj)).into_iter().filter(|i| i.target.is_some_and(|t| t.1 == id)).collect::<Vec<_>>();
    let found = about(&prj);
    assert!(found.iter().any(|i| i.key() == Some("Open connection point {} ({})")) && found.iter().any(|i| i.key() == Some("{}: no part assigned")), "{found:?}");
    for i in &found {
        accept(&mut prj, i, true, "", "", "");
    }
    let s = &mut prj.pages[0].symbols[0];
    (s.tag, s.pos) = ("-K2".into(), openecraft_core::geom::P { x: 160.0, y: 120.0 });
    let after = about(&prj);
    assert_eq!(after.len(), found.len());
    assert!(after.iter().all(|i| i.accepted), "{:?}", after.iter().filter(|i| !i.accepted).map(Issue::message).collect::<Vec<_>>());
    assert!(after.iter().any(|i| i.message().contains("-K2")), "the messages name the device as it is now");
}

/// #1150: with `reopen_changed` an accepted message comes back as open once its text changes (the device renamed),
/// and stays accepted while it says the same; switched off it stays accepted as before. The hover tells what it said.
#[test]
fn an_accepted_message_comes_back_when_its_text_changes_if_the_project_asks() {
    let mut prj = Project::default();
    prj.check_settings.reopen_changed = true;
    let id = prj.new_id();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: "coil".into(), tag: "-K1".into(), pos: openecraft_core::geom::P { x: 100.0, y: 100.0 }, ..Default::default() });
    let about = |prj: &Project| run_builtin(prj, &Analysis::build(prj)).into_iter().filter(|i| i.target.is_some_and(|t| t.1 == id) && i.key() == Some("{}: no part assigned")).collect::<Vec<_>>();
    let found = about(&prj);
    assert_eq!(found.len(), 1);
    accept(&mut prj, &found[0], true, "fed from outside", "nils", "2026-12-19");
    assert!(!prj.check_settings.accepted[0].content.is_empty(), "the acceptance records what the message said");
    prj.pages[0].symbols[0].pos = openecraft_core::geom::P { x: 160.0, y: 120.0 };
    assert!(about(&prj)[0].accepted, "moved: the message says the same");
    prj.pages[0].symbols[0].tag = "-K2".into();
    let renamed = about(&prj);
    assert!(!renamed[0].accepted, "renamed: the message comes back");
    let stored = acceptance(&prj.check_settings, &renamed[0]).expect("the acceptance is still found by its key");
    assert_eq!((stored.user.as_str(), stored.note.as_str()), ("nils", "fed from outside"));
    prj.check_settings.reopen_changed = false;
    assert!(about(&prj)[0].accepted, "switched off: the acceptance holds after the rename (2.34)");
    // An acceptance of an earlier version knows no text: it holds.
    prj.check_settings.reopen_changed = true;
    prj.check_settings.accepted[0].content.clear();
    assert!(about(&prj)[0].accepted);
}

/// The open ends of a wire are told apart by which end they are, not by their order: an accepted one stays accepted
/// when the other end of its wire gets connected.
#[test]
fn an_accepted_open_wire_end_stays_accepted_when_the_other_end_is_connected() {
    let mut prj = demo_project();
    let pi = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.wires.is_empty()).unwrap();
    let id = prj.new_id();
    prj.pages[pi].wires.push(Wire { id, a: openecraft_core::geom::p(300.0, 200.0), b: openecraft_core::geom::p(320.0, 200.0), ..Default::default() });
    let ends = |prj: &Project| check_open_wire_ends(prj).into_iter().filter(|i| i.target == Some((pi, id))).collect::<Vec<_>>();
    let found = ends(&prj);
    assert_eq!(found.len(), 2, "both ends of a lone wire");
    assert_ne!(found[0].finding_key(), found[1].finding_key());
    let b = found.iter().find(|i| i.discriminator.as_deref() == Some("b")).expect("end b");
    accept(&mut prj, b, true, "", "", "");
    let other = prj.new_id();
    prj.pages[pi].wires.push(Wire { id: other, a: openecraft_core::geom::p(300.0, 200.0), b: openecraft_core::geom::p(300.0, 220.0), ..Default::default() });
    let after = apply_settings(&prj, ends(&prj));
    assert_eq!(after.len(), 1, "end a is connected");
    assert!(after[0].accepted, "end b keeps its key");
}

/// The mounting marks, the climate and the harnesses name their objects instead of keying by their names and translated
/// texts: an accepted finding stays accepted after a rename and in another language.
#[test]
fn findings_of_enclosures_items_and_harnesses_stay_accepted_after_a_rename_and_in_another_language() {
    use openecraft_i18n::{with_lang, Lang};
    let mut prj = Project::default();
    let item = openecraft_core::panel::PanelItem { id: 2, kind: openecraft_core::panel::ItemKind::Device, tag: "-K1".into(), x: 10.0, ..Default::default() };
    prj.layout.enclosures.push(openecraft_core::panel::Enclosure { id: 1, name: "+A".into(), items: vec![item], ..Default::default() });
    prj.mounting_marks.push(openecraft_core::mounting::MountingMark { item: 2, mark: openecraft_core::model::wiring::Mark::Done, note: String::new(), x: 0.0, y: 0.0, part: String::new() });
    prj.harnesses.push(openecraft_core::model::harness::Harness { id: 3, tag: "=A1-WH1".into(), ..Default::default() });
    let found = |prj: &Project| {
        let an = Analysis::build(prj);
        let mut v = check_mounting_marks(prj);
        v.extend(check_harnesses(prj, &an).into_iter().filter(|i| i.key() == Some("Harness {} has no wires")));
        v
    };
    let before = with_lang(Lang::En, || found(&prj));
    assert_eq!(before.len(), 2, "{before:?}");
    for i in &before {
        accept(&mut prj, i, true, "", "", "");
    }
    prj.layout.enclosures[0].name = "+B".into();
    prj.layout.enclosures[0].items[0].tag = "-K2".into();
    prj.harnesses[0].tag = "=A1-WH2".into();
    for lang in [Lang::En, Lang::De] {
        let after = apply_settings(&prj, with_lang(lang, || found(&prj)));
        assert_eq!(after.len(), 2);
        assert!(after.iter().all(|i| i.accepted), "{lang:?}: {:?}", after.iter().filter(|i| !i.accepted).map(Issue::message).collect::<Vec<_>>());
    }
}

/// Roadmap 2.34 PR 2: every finding whose key changed with its discriminator or its objects is still accepted by the key
/// earlier versions stored, is not listed as stale, and gets its new key once; on every example, the demo and the demo
/// with what no example has.
#[test]
fn findings_accepted_by_their_former_keys_stay_accepted_and_get_their_new_keys() {
    let mut changed = 0;
    for (name, mut prj) in projects().into_iter().filter(|(name, _)| name != "benchmark") {
        // The accepted messages are no part of the analysis: one build serves every run.
        let an = Analysis::build(&prj);
        let issues = run_builtin(&prj, &an);
        let former: Vec<String> = issues.iter().filter_map(Issue::former_key).collect();
        changed += former.len();
        prj.check_settings.accepted = former.iter().map(|id| openecraft_core::model::checks::Accepted { id: id.clone(), ..Default::default() }).collect();
        let issues = run_builtin(&prj, &an);
        let missed: Vec<String> = issues.iter().filter(|i| i.former_key().is_some() && !i.accepted).map(Issue::message).collect();
        assert!(missed.is_empty(), "{name}: {missed:?}");
        assert!(stale_accepted(&prj, &issues).is_empty(), "{name}");
        follow_former_keys(&mut prj, &issues);
        let keys: BTreeSet<String> = issues.iter().filter(|i| i.former_key().is_some()).map(Issue::finding_key).collect();
        let stored: BTreeSet<String> = prj.check_settings.accepted.iter().map(|a| a.id.clone()).collect();
        assert_eq!(stored, keys, "{name}");
        assert!(former.is_empty() || prj.file_format() >= openecraft_core::model::DATED_FORMAT, "{name}");
        let again = run_builtin(&prj, &an);
        assert!(again.iter().filter(|i| i.former_key().is_some()).all(|i| i.accepted), "{name}");
        assert_eq!(follow_former_keys(&mut prj, &again), 0, "{name}: once");
    }
    assert!(changed > 10, "the projects have findings whose key changed: {changed}");
}

#[test]
fn cable_cores_report_stale_rows_keys_and_shields_and_a_connection_carried_twice() {
    let mut prj = demo_project();
    prj.normalize();
    // Without the rows the demo takes from its wires: the rows below are all there are.
    prj.cables.iter_mut().for_each(|c| c.core_rows.clear());
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let connections = openecraft_core::netlist::connections(&prj, &nl, &open);
    let key = connections[0].key;
    let c = prj.cables.iter_mut().find(|c| c.tag == "-W1").unwrap();
    let names = c.core_list();
    c.core_row_mut(&names[0], || 90001).unwrap().connection = Some(key);
    c.shields.push(line::Shield { id: 90002, extent: line::ShieldExtent::Group, cores: vec![90001], ..Default::default() });
    assert!(check_cable_cores(&prj, &connections).is_empty());
    let c = prj.cables.iter_mut().find(|c| c.tag == "-W1").unwrap();
    c.core_row_mut(&names[1], || 90003).unwrap().connection = Some(key);
    c.core_rows.push(line::Core { id: 90004, name: "ZZ".into(), connection: Some("999:0-998:0".parse().unwrap()), spare: false });
    c.shields[0].cores.push(90004);
    let found: Vec<String> = check_cable_cores(&prj, &connections).iter().map(|i| i.message()).collect();
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found.iter().any(|m| m.contains("is carried by 2 cores")) && found.iter().any(|m| m.contains("is not drawn")), "{found:?}");
}

#[test]
fn connection_points_used_by_two_functions_of_a_device_are_reported() {
    let mut prj = demo_project();
    let shared = |prj: &Project| {
        let idx = openecraft_core::index::Index::build(prj);
        let nl = openecraft_core::netlist::Netlist::build(prj, true);
        check(prj, &idx, &nl).into_iter().filter(|i| i.message().contains("connection points") || i.message().contains("main function placed")).collect::<Vec<_>>()
    };
    assert!(shared(&prj).is_empty(), "{:?}", shared(&prj).iter().map(Issue::message).collect::<Vec<_>>());
    // A contact of a device, and a schematic page it is not on.
    let idx = openecraft_core::index::Index::build(&prj);
    let (tag, at) = idx.sorted_tags().into_iter().find_map(|t| idx.devices[t].auxs.iter().find(|l| prj.pages[l.page].symbols.iter().any(|s| s.id == l.sym_id && s.pins.iter().all(|p| !p.is_empty()))).map(|l| (t.clone(), *l))).unwrap();
    let contact = prj.pages[at.page].symbols.iter().find(|s| s.id == at.sym_id).unwrap().clone();
    let other = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && prj.analysed(p) && !p.symbols.iter().any(|s| s.tag == tag)).unwrap();
    let mut second = SymbolInst { id: prj.new_id(), pos: openecraft_core::geom::p(380.0, 60.0), ..contact.clone() };
    // A further placement of the contact: no message.
    second.function = contact.id;
    second.label.clear();
    prj.pages[other].symbols.push(second.clone());
    assert!(shared(&prj).is_empty(), "{:?}", shared(&prj).iter().map(Issue::message).collect::<Vec<_>>());
    // A second function with the same connection points: one error at the later page.
    prj.pages[other].symbols.pop();
    second.function = 0;
    second.label = contact.label.clone();
    prj.pages[other].symbols.push(second.clone());
    let found = shared(&prj);
    let (first, last) = if other < at.page { (other, at.page) } else { (at.page, other) };
    let text = format!("{tag}: connection points {} used by 2 functions (pages {}, {})", contact.pins.join("/"), prj.pages[first].name, prj.pages[last].name);
    assert_eq!(found.iter().map(Issue::message).collect::<Vec<_>>(), [text]);
    assert_eq!(found[0].severity, Severity::Error);
    assert_eq!(found[0].target.map(|t| t.0), Some(last));
    // The quick fix makes the new drawing, the one without wires, the pair cross-reference of the contact.
    let fix = found[0].fix.clone().expect("a quick fix");
    assert_eq!((fix.command.as_str(), &fix.args), ("link_placement", &serde_json::json!({ "id": second.id, "function": contact.id })));
    assert_eq!(fix.title(), format!("Make the drawing on page {} a pair cross-reference of the function on page {}", prj.pages[other].name, prj.pages[at.page].name));
    let mut fixed = prj.clone();
    openecraft_core::placements::link(&mut fixed, second.id, contact.id).unwrap();
    assert!(shared(&fixed).is_empty(), "{:?}", shared(&fixed).iter().map(Issue::message).collect::<Vec<_>>());
    // Drawn single-line beside the multi-line contact: another representation, no message.
    let single = openecraft_core::symbols::library().iter().find(|d| d.category == openecraft_core::symbols::Category::SingleLine && d.func.has_tag()).unwrap().key.to_string();
    prj.pages[other].symbols.last_mut().unwrap().sym = single;
    assert!(shared(&prj).is_empty(), "{:?}", shared(&prj).iter().map(Issue::message).collect::<Vec<_>>());
    // A main function drawn twice keeps its own message only.
    prj.pages[other].symbols.pop();
    let pi = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-F1")).unwrap();
    let mut main = prj.pages[pi].symbols.iter().find(|s| s.tag == "-F1").unwrap().clone();
    main.id = prj.new_id();
    main.pos = openecraft_core::geom::p(360.0, 200.0);
    prj.pages[pi].symbols.push(main);
    let found = shared(&prj);
    assert_eq!(found.iter().map(Issue::message).collect::<Vec<_>>(), ["-F1: main function placed 2 times"]);
    assert_eq!(found[0].fix.as_ref().map(|f| f.command.as_str()), Some("link_placement"), "the same quick fix");
}

#[test]
fn two_kinds_of_contact_with_the_same_connection_points_get_no_quick_fix() {
    let mut prj = demo_project();
    let contact = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.sym == "no" && s.pins == ["13", "14"]).unwrap().clone();
    let other = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && prj.analysed(p) && !p.symbols.iter().any(|s| s.tag == contact.tag)).unwrap();
    // A normally closed contact with the designations of the normally open one: no pair cross-reference, no further placement.
    let nc = SymbolInst { id: prj.new_id(), sym: "nc".into(), pos: openecraft_core::geom::p(380.0, 60.0), ..contact.clone() };
    prj.pages[other].symbols.push(nc.clone());
    let idx = openecraft_core::index::Index::build(&prj);
    let nl = openecraft_core::netlist::Netlist::build(&prj, true);
    let found: Vec<Issue> = check(&prj, &idx, &nl).into_iter().filter(|i| i.message().contains("connection points 13/14")).collect();
    assert_eq!(found.len(), 1, "{:?}", found.iter().map(Issue::message).collect::<Vec<_>>());
    assert!(found[0].fix.is_none(), "link_placement refuses it: {:?}", found[0].fix);
    assert!(!openecraft_core::placements::can_link(&prj, nc.id, contact.id) && !openecraft_core::placements::can_link(&prj, contact.id, nc.id));
}

/// Roadmap 2.22, decision 9: a part without the accessory it requires is reported until the
/// accessory accompanies it.
#[test]
fn a_part_without_its_required_accessory_is_reported() {
    use openecraft_core::parts::PartRole;
    let mut prj = demo_project();
    let report = |prj: &Project| check_required_accessories(prj, &openecraft_core::index::Index::build(prj)).iter().map(Issue::message).collect::<Vec<_>>();
    assert!(report(&prj).is_empty(), "{:?}", report(&prj));
    with_a_missing_required_accessory(&mut prj);
    assert_eq!(report(&prj), ["-ZZ-K1: part ZZ.K lacks its required accessory ZZ.AUX"]);
    let id = prj.devices["-ZZ-K1"].parts[0].id;
    let aux = openecraft_core::model::PartRef { number: "ZZ.AUX".into(), id: prj.new_id(), role: PartRole::Accessory, accessory_of: id, ..Default::default() };
    prj.devices.entry("-ZZ-K1".into()).or_default().parts.push(aux);
    assert!(report(&prj).is_empty());
}

/// Roadmap 2.22 PR 4: every part on the way of an assembly that contains itself is reported; a
/// part that only leads into it is not.
#[test]
fn an_assembly_that_contains_itself_is_reported() {
    use openecraft_core::parts::{Component, Part};
    let mut prj = demo_project();
    let check = builtin().into_iter().find(|c| c.name == "assembly_cycle").unwrap();
    let report = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap().iter().map(Issue::message).collect::<Vec<_>>();
    assert!(report(&prj).is_empty(), "{:?}", report(&prj));
    let part = |number: &str, of: &str| Part { number: number.into(), components: vec![Component { number: of.into(), quantity: 1.0 }], ..Default::default() };
    prj.parts.extend([part("ZZ.A", "ZZ.B"), part("ZZ.B", "ZZ.A"), part("ZZ.LEAD", "ZZ.A")]);
    assert_eq!(report(&prj), ["Part ZZ.A contains itself: ZZ.A > ZZ.B > ZZ.A", "Part ZZ.B contains itself: ZZ.B > ZZ.A > ZZ.B"]);
}

/// Roadmap 2.22: a variant contains the components of its base.
#[test]
fn an_assembly_that_contains_itself_through_the_base_of_a_variant_is_reported() {
    use openecraft_core::parts::{Component, Part};
    let mut prj = demo_project();
    let check = builtin().into_iter().find(|c| c.name == "assembly_cycle").unwrap();
    let report = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap().iter().map(Issue::message).collect::<Vec<_>>();
    let part = |number: &str, of: &str| Part { number: number.into(), components: vec![Component { number: of.into(), quantity: 1.0 }], ..Default::default() };
    prj.parts.extend([part("ZZ.A", "ZZ.B"), part("ZZ.C", "ZZ.A"), Part { number: "ZZ.B".into(), variant_of: "ZZ.C".into(), ..Default::default() }]);
    assert_eq!(report(&prj), ["Part ZZ.A contains itself: ZZ.A > ZZ.B > ZZ.A", "Part ZZ.B contains itself: ZZ.B > ZZ.A > ZZ.B"]);
}

/// Roadmap 2.22 PR 5: every part on the way of a variant that is its own base is reported.
#[test]
fn a_variant_that_is_its_own_base_is_reported() {
    use openecraft_core::parts::Part;
    let mut prj = demo_project();
    let check = builtin().into_iter().find(|c| c.name == "variant_cycle").unwrap();
    let report = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap().iter().map(Issue::message).collect::<Vec<_>>();
    assert!(report(&prj).is_empty(), "{:?}", report(&prj));
    let part = |number: &str, of: &str| Part { number: number.into(), variant_of: of.into(), ..Default::default() };
    prj.parts.extend([part("ZZ.A", "ZZ.B"), part("ZZ.B", "ZZ.A"), part("ZZ.LEAD", "ZZ.A")]);
    assert_eq!(report(&prj), ["Part ZZ.A is a variant of itself: ZZ.A > ZZ.B > ZZ.A", "Part ZZ.B is a variant of itself: ZZ.B > ZZ.A > ZZ.B"]);
}

/// Plan 4.7, PR 3: path areas that overlap, lie outside the border or have no size are reported, on the first page
/// that uses the frame; the built-in frames and the examples have none.
#[test]
fn path_areas_of_a_plot_frame_that_overlap_lie_outside_or_have_no_size_are_reported() {
    let check = builtin().into_iter().find(|c| c.name == "plot_frame_areas").expect("registered");
    let run = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap();
    for (key, prj) in projects() {
        assert!(run(&prj).is_empty(), "{key}");
    }
    let mut prj = demo_project();
    let mut frame = openecraft_core::frame::of_page(&prj, 1);
    frame.name = "Free".into();
    // The even grid written as areas is no finding.
    frame.column_areas = (0..frame.column_count()).map(|i| { let (x, w) = frame.column_span(i); [x, w] }).collect();
    frame.row_areas = (0..frame.row_count()).map(|i| { let (y, h) = frame.row_span(i); [y, h] }).collect();
    openecraft_core::frame::set(&mut prj, frame.clone()).unwrap();
    prj.pages[1].frame = "Free".into();
    assert!(run(&prj).is_empty(), "{:?}", run(&prj));
    let b = frame.border();
    frame.column_areas[1][0] -= 5.0;
    frame.column_areas[2][1] = 0.0;
    frame.row_areas[0][0] = b.min.y - 10.0;
    openecraft_core::frame::set(&mut prj, frame).unwrap();
    let issues = run(&prj);
    let messages: Vec<String> = issues.iter().map(|i| i.message()).collect();
    assert_eq!(messages, ["Plot frame Free: columns 1 and 2 overlap", "Plot frame Free: column 3 has no width", "Plot frame Free: row A lies outside the border"], "{messages:?}");
    assert!(issues.iter().all(|i| (i.severity, i.target) == (Severity::Warning, Some((1, 0)))), "{issues:?}");
}

#[test]
fn every_built_in_check_has_its_trade_and_fluid_power_is_no_electrical_check() {
    let checks = builtin();
    let trade = |name: &str| checks.iter().find(|c| c.name == name).expect("registered").trade.as_str();
    assert_eq!((trade("devices"), trade("fluid_and_process"), trade("installation"), trade("duct_fill"), trade("page_numbers")), ("electrical", "fluid", "installation", "mechanical", ""));
    assert_eq!(trade("plot_frame_areas"), "", "plot frames are shared by all trades");
    assert!(checks.iter().all(|c| c.trade == trade_of(&c.name)));
}
