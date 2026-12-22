use super::*;
use crate::macros::{from_page, MacroKind};
use crate::sample::demo_project;

fn device(tag: &str, power: f32) -> PlannedDevice {
    PlannedDevice { tag: tag.into(), kind: "Motor".into(), description: format!("Drive {tag}"), power, voltage: "400 V".into(), ..Default::default() }
}

#[test]
fn segments_form_a_tree_with_inherited_structure() {
    let mut prj = demo_project();
    let plant = add_segment(&mut prj, 0, "Plant");
    let area = add_segment(&mut prj, plant, "Area 1");
    let unit = add_segment(&mut prj, area, "Conveyor");
    segment_mut(&mut prj, plant).unwrap().location = "L1".into();
    segment_mut(&mut prj, area).unwrap().function = "A7".into();
    segment_mut(&mut prj, unit).unwrap().devices.push(device("-M9", 1.5));
    segment_mut(&mut prj, area).unwrap().devices.push(device("-M8", 4.0));
    assert_eq!(path(&prj, unit), "Plant/Area 1/Conveyor");
    assert_eq!(structure(&prj, unit), ("A7".to_string(), "L1".to_string()));
    let d = segment(&prj, unit).unwrap().devices[0].clone();
    assert_eq!(full_tag(&prj, unit, &d), "=A7+L1-M9");
    assert!((power(&prj, plant) - 5.5).abs() < 1e-4);
    let t: Vec<(usize, String)> = tree(&prj).into_iter().map(|(d, s)| (d, s.name.clone())).collect();
    assert_eq!(t, vec![(0, "Plant".into()), (1, "Area 1".into()), (2, "Conveyor".into())]);
    assert!(!move_segment(&mut prj, plant, unit), "not below its own child");
    assert_eq!(remove_segment(&mut prj, area), 2);
    assert_eq!(prj.preplanning.segments.len(), 1);
}

#[test]
fn planned_devices_are_compared_with_the_schematic() {
    let mut prj = demo_project();
    let idx = Index::build(&prj);
    let existing = idx.sorted_tags().into_iter().find(|t| prj.devices.get(*t).is_some_and(|d| !d.parts.is_empty())).unwrap().clone();
    let seg = add_segment(&mut prj, 0, "Plant");
    let dt = Dt::parse(&existing);
    {
        let s = segment_mut(&mut prj, seg).unwrap();
        s.function = dt.function.clone();
        s.location = dt.location.clone();
        s.devices.push(PlannedDevice { tag: dt.name.clone(), part: "OTHER.PART".into(), ..Default::default() });
        s.devices.push(device("-M77", 2.0));
        s.devices.push(device("-M77", 2.0));
    }
    let idx = Index::build(&prj);
    let r = rows(&prj, &idx);
    assert_eq!(r[0].tag, existing);
    assert_eq!(r[0].state, State::PartDiffers);
    assert_eq!(r[1].state, State::Planned);
    let issues = issues(&prj, &idx, 3);
    assert!(issues.iter().any(|i| i.severity == Severity::Warning));
    assert!(issues.iter().any(|i| i.severity == Severity::Error), "planned twice");
    assert!(issues.iter().any(|i| i.severity == Severity::Info));
}

#[test]
fn templates_add_their_devices_once() {
    let mut prj = demo_project();
    let a = add_segment(&mut prj, 0, "A");
    let b = add_segment(&mut prj, 0, "B");
    segment_mut(&mut prj, a).unwrap().devices = vec![device("-M1", 1.0), device("-B1", 0.0)];
    save_template(&mut prj, a, "Drive").unwrap();
    assert_eq!(apply_template(&mut prj, b, "Drive").unwrap(), 2);
    assert_eq!(apply_template(&mut prj, b, "Drive").unwrap(), 0);
    assert!(apply_template(&mut prj, b, "Nope").is_err());
}

#[test]
fn csv_round_trip_creates_segments_and_devices() {
    let mut prj = demo_project();
    let unit = {
        let p = add_segment(&mut prj, 0, "Plant");
        add_segment(&mut prj, p, "Pump station")
    };
    segment_mut(&mut prj, unit).unwrap().devices.push(PlannedDevice { macro_name: "Motor DOL".into(), part: "GEN.M".into(), ..device("-M3", 7.5) });
    let rows = sheet(&prj);
    let mut other = demo_project();
    assert_eq!(import_rows(&mut other, &rows).unwrap(), (2, 1, 0));
    assert_eq!(import_rows(&mut other, &rows).unwrap(), (0, 0, 0), "nothing changes the second time");
    assert_eq!(csv(&other), csv(&prj));
    let csv_rows = crate::xlsx::rows_of_csv(&csv(&prj));
    let mut third = demo_project();
    assert_eq!(import_rows(&mut third, &csv_rows).unwrap().1, 1);
    assert!(import_rows(&mut third, &[vec!["Tag".into()]]).is_err());
}

#[test]
fn pages_are_generated_from_page_macros() {
    let mut prj = demo_project();
    let mut m = from_page(&prj.pages[1], "Motor DOL");
    m.kind = MacroKind::Page;
    let lib = MacroLibrary { macros: vec![m] };
    let seg = add_segment(&mut prj, 0, "Plant");
    {
        let s = segment_mut(&mut prj, seg).unwrap();
        s.function = "A9".into();
        s.devices.push(PlannedDevice { macro_name: "Motor DOL".into(), ..device("-M50", 3.0) });
        s.devices.push(PlannedDevice { macro_name: "Missing".into(), ..device("-M51", 3.0) });
        s.devices.push(device("-M52", 1.0));
    }
    let pages = prj.pages.len();
    let (new, missing) = generate(&mut prj, seg, &lib);
    assert_eq!(new.len(), 1);
    assert_eq!(missing, vec!["Missing".to_string()]);
    assert_eq!(prj.pages.len(), pages + 1);
    let pg = prj.pages.iter().find(|p| p.name == new[0]).unwrap();
    assert_eq!(pg.function, "A9");
}

#[test]
fn segments_of_a_missing_parent_are_listed_once() {
    let mut prj = demo_project();
    add_segment(&mut prj, 4242, "A");
    add_segment(&mut prj, 4242, "B");
    let names: Vec<String> = tree(&prj).into_iter().map(|(_, s)| s.name.clone()).collect();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn a_segment_of_id_0_is_not_the_parent_of_the_top_level() {
    let mut prj = demo_project();
    prj.preplanning.segments.push(Segment { id: 0, name: "Zero".into(), ..Default::default() });
    let plant = add_segment(&mut prj, 0, "Plant");
    let unit = add_segment(&mut prj, plant, "Unit");
    prj.preplanning.segments.iter_mut().find(|s| s.id == 0).unwrap().location = "Z9".into();
    segment_mut(&mut prj, plant).unwrap().function = "A1".into();
    let d = device("-M1", 1.0);
    assert_eq!((path(&prj, 0), path(&prj, unit)), ("Zero".to_string(), "Plant/Unit".to_string()));
    assert_eq!(structure(&prj, unit), ("A1".to_string(), String::new()), "nothing inherited from the segment of id 0");
    assert_eq!(full_tag(&prj, unit, &d), full_tag(&prj, plant, &d));
}

#[test]
fn a_power_that_is_no_number_is_imported_as_0() {
    let mut prj = demo_project();
    let row = |tag: &str, power: &str| ["Plant", tag, "", "", power, "", "", ""].map(String::from).to_vec();
    let rows = vec![HEADER.map(String::from).to_vec(), row("-M1", "nan"), row("-M2", "inf"), row("-M3", "-2"), row("-M4", "1,5")];
    assert_eq!(import_rows(&mut prj, &rows), Ok((1, 4, 0)));
    let powers: Vec<f32> = prj.preplanning.segments[0].devices.iter().map(|d| d.power).collect();
    assert_eq!(powers, [0.0, 0.0, 0.0, 1.5]);
}

#[test]
fn a_planned_device_is_refined_into_a_device_and_keeps_its_id_and_data() {
    let mut prj = demo_project();
    let mut m = from_page(&prj.pages[1], "Motor DOL");
    let first = m.clip.symbols.iter().map(|s| s.tag.clone()).find(|t| !t.is_empty()).unwrap();
    for s in m.clip.symbols.iter_mut().filter(|s| s.tag == first) {
        s.set_tag("{TAG}".to_string());
    }
    let lib = MacroLibrary { macros: vec![m] };
    let seg = add_segment(&mut prj, 0, "Plant");
    {
        let s = segment_mut(&mut prj, seg).unwrap();
        s.function = "A9".into();
        s.devices.push(PlannedDevice { macro_name: "Motor DOL".into(), part: "PLAN.M60".into(), ..device("-M60", 3.0) });
    }
    let (new, _) = generate(&mut prj, seg, &lib);
    assert_eq!(new.len(), 1);
    let d = segment(&prj, seg).unwrap().devices[0].clone();
    assert_ne!(d.id, 0, "the planned device got its id");
    assert_eq!(Some(d.refined), prj.device_id("=A9-M60"), "linked to the device by id");
    let data = prj.devices.get("=A9-M60").unwrap();
    assert_eq!(data.description, "Drive -M60");
    assert_eq!(data.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["PLAN.M60"]);
    assert!(prj.object_ids().contains(&d.id));
    assert_eq!(generate(&mut prj, seg, &lib).0.len(), 0, "a refined device is not generated again");
    crate::ops::rename_device(&mut prj, "=A9-M60", "=A9-M61");
    let idx = Index::build(&prj);
    let d2 = segment(&prj, seg).unwrap().devices[0].clone();
    assert_eq!(d2.id, d.id, "the planned device keeps its id");
    assert_eq!(refined_tag(&prj, &d2), Some("=A9-M61"));
    assert_eq!(rows(&prj, &idx)[0].state, State::Engineered, "found by id after the rename");
    assert_eq!(generate(&mut prj, seg, &lib).0.len(), 0);
}

#[test]
fn templates_and_imports_do_not_copy_or_drop_the_ids() {
    let mut prj = demo_project();
    let a = add_segment(&mut prj, 0, "A");
    let b = add_segment(&mut prj, 0, "B");
    segment_mut(&mut prj, a).unwrap().devices = vec![PlannedDevice { id: 77, refined: 78, ..device("-M1", 1.0) }];
    save_template(&mut prj, a, "Drive").unwrap();
    assert_eq!(prj.preplanning.templates[0].devices[0].id, 0);
    apply_template(&mut prj, b, "Drive").unwrap();
    assert_eq!((segment(&prj, b).unwrap().devices[0].id, segment(&prj, b).unwrap().devices[0].refined), (0, 0));
    let rows = sheet(&prj);
    assert_eq!(import_rows(&mut prj, &rows).unwrap(), (0, 0, 0));
    assert_eq!(segment(&prj, a).unwrap().devices[0].id, 77);
}

#[test]
fn a_refined_planned_device_needs_the_newest_file_format() {
    let mut prj = Project::default();
    let plain = prj.file_format();
    assert!(plain < crate::model::DATED_FORMAT);
    let seg = add_segment(&mut prj, 0, "Plant");
    segment_mut(&mut prj, seg).unwrap().devices.push(device("-M1", 1.0));
    assert_eq!(prj.file_format(), plain, "a planned device that was not refined");
    let d = &mut segment_mut(&mut prj, seg).unwrap().devices[0];
    (d.id, d.refined) = (7, 8);
    // The builds before would drop the link: a renamed device would be generated again.
    assert_eq!(prj.file_format(), crate::model::DATED_FORMAT);
}

#[test]
fn planning_objects_go_below_a_segment_or_a_container_at_a_level() {
    let mut prj = demo_project();
    let plant = create_object(&mut prj, PlanningKind::Segment, 0, 0, "Plant", 0).unwrap();
    let pump = create_object(&mut prj, PlanningKind::Function, plant, 0, "-M1", 1).unwrap();
    let skid = create_object(&mut prj, PlanningKind::Container, plant, 0, "-U1", 1).unwrap();
    let flow = create_object(&mut prj, PlanningKind::Loop, plant, skid, "FIC1", 2).unwrap();
    let s = segment(&prj, plant).unwrap();
    let d = |id: u64| s.devices.iter().find(|d| d.id == id).unwrap();
    assert_eq!((d(pump).object, d(pump).parent, d(pump).level), (PlanningKind::Function, 0, 1));
    assert_eq!((d(flow).object, d(flow).parent, d(flow).level), (PlanningKind::Loop, skid, 2));
    assert!(create_object(&mut prj, PlanningKind::Function, plant, pump, "-M2", 1).is_err(), "a function is no parent");
    assert!(create_object(&mut prj, PlanningKind::Segment, plant, skid, "Area", 0).is_err(), "a segment is not in a container");
    assert!(create_object(&mut prj, PlanningKind::Function, plant, 0, "-M1", 0).is_err(), "planned twice");
    assert!(prj.object_ids().contains(&flow));
    assert!(prj.preplanning.newest_format());

    let idx = Index::build(&prj);
    let too_deep = |most: usize| issues(&prj, &idx, most).iter().filter(|i| i.severity == Severity::Warning && i.message().contains("FIC1")).count();
    assert_eq!(too_deep(3), 0, "level 2 is within the default 3");
    assert_eq!(too_deep(1), 1);
}

#[test]
fn templates_and_imports_keep_the_kind_and_level_but_no_container() {
    let mut prj = demo_project();
    let a = add_segment(&mut prj, 0, "A");
    let b = add_segment(&mut prj, 0, "B");
    let skid = create_object(&mut prj, PlanningKind::Container, a, 0, "-U1", 1).unwrap();
    create_object(&mut prj, PlanningKind::Loop, a, skid, "FIC1", 2).unwrap();
    let rows = sheet(&prj);
    import_rows(&mut prj, &rows).unwrap();
    let kept = segment(&prj, a).unwrap().devices[1].clone();
    assert_eq!((kept.object, kept.parent, kept.level), (PlanningKind::Loop, skid, 2), "the exchange keeps what it does not hold");
    save_template(&mut prj, a, "Skid").unwrap();
    apply_template(&mut prj, b, "Skid").unwrap();
    let copy = segment(&prj, b).unwrap().devices[1].clone();
    assert_eq!((copy.object, copy.parent, copy.level), (PlanningKind::Loop, 0, 2));
}

#[test]
fn a_parent_without_an_id_is_a_container_or_refused() {
    let mut prj = demo_project();
    let a = add_segment(&mut prj, 0, "A");
    let b = add_segment(&mut prj, 0, "B");
    // A planned device of `plan_device` or the import has no id: it is no parent either.
    segment_mut(&mut prj, a).unwrap().devices.push(device("-M1", 1.0));
    assert!(container_id(&mut prj, a, "-M1").is_err(), "a function is no parent");
    assert!(container_id(&mut prj, a, "-NONE").is_err());
    create_object(&mut prj, PlanningKind::Container, a, 0, "-U1", 0).unwrap();
    save_template(&mut prj, a, "Skid").unwrap();
    apply_template(&mut prj, b, "Skid").unwrap();
    // The copy of the container has no id until it becomes a parent.
    let skid = container_id(&mut prj, b, "-U1").unwrap();
    assert_ne!(skid, 0);
    assert_eq!(container_id(&mut prj, b, "-U1"), Ok(skid));
    let flow = create_object(&mut prj, PlanningKind::Loop, b, skid, "FIC1", 1).unwrap();
    assert_eq!(segment(&prj, b).unwrap().devices.iter().find(|d| d.id == flow).unwrap().parent, skid);
    assert!(prj.object_ids().contains(&skid));
}

/// A project with the planned device `-M60` of segment `Plant` refined into the device `=A9-M60`
/// made from a page macro.
fn refined() -> (Project, u64) {
    let mut prj = demo_project();
    let mut m = from_page(&prj.pages[1], "Motor DOL");
    let first = m.clip.symbols.iter().map(|s| s.tag.clone()).find(|t| !t.is_empty()).unwrap();
    for s in m.clip.symbols.iter_mut().filter(|s| s.tag == first) {
        s.set_tag("{TAG}".to_string());
    }
    let lib = MacroLibrary { macros: vec![m] };
    let seg = add_segment(&mut prj, 0, "Plant");
    {
        let s = segment_mut(&mut prj, seg).unwrap();
        s.function = "A9".into();
        s.devices.push(PlannedDevice { macro_name: "Motor DOL".into(), part: "PLAN.M60".into(), ..device("-M60", 3.0) });
    }
    assert_eq!(generate(&mut prj, seg, &lib).0.len(), 1);
    (prj, seg)
}

#[test]
fn the_refines_link_records_the_transfer_the_macro_and_the_hashes() {
    let (prj, seg) = refined();
    let d = &segment(&prj, seg).unwrap().devices[0];
    assert_eq!((d.transfer, d.macro_key.as_str()), (1, "Motor DOL"));
    assert_eq!(d.hash.keys().map(String::as_str).collect::<Vec<_>>(), ["description", "part"]);
    assert!(refinement_diff(&prj, seg, 0).is_empty(), "nothing changed since the transfer");
    assert!(prj.preplanning.holds_newest());
    assert_eq!(prj.file_format(), crate::model::NEWEST_FORMAT, "0.1.7 would drop the hashes");
}

#[test]
fn a_changed_planning_value_is_proposed_and_a_value_changed_by_hand_is_a_conflict_that_is_kept() {
    let (mut prj, seg) = refined();
    segment_mut(&mut prj, seg).unwrap().devices[0].description = "Main drive".into();
    segment_mut(&mut prj, seg).unwrap().devices[0].part = "PLAN.M61".into();
    prj.devices.get_mut("=A9-M60").unwrap().parts[0].number = "HAND.1".into();
    let diff = refinement_diff(&prj, seg, 0);
    assert_eq!(
        diff,
        [
            Proposal::Set { property: "description", from: "Drive -M60".into(), to: "Main drive".into(), conflict: false },
            Proposal::Set { property: "part", from: "HAND.1".into(), to: "PLAN.M61".into(), conflict: true },
        ]
    );
    assert_eq!(apply_refinement_update(&mut prj, seg, 0), Ok((1, 1)));
    let data = prj.devices.get("=A9-M60").unwrap();
    assert_eq!(data.description, "Main drive");
    assert_eq!(data.parts[0].number, "HAND.1", "the value changed by hand is kept");
    assert_eq!(segment(&prj, seg).unwrap().devices[0].transfer, 2);
    assert_eq!(refinement_diff(&prj, seg, 0).len(), 1, "the conflict stays proposed");
    // The device follows a rename.
    crate::ops::rename_device(&mut prj, "=A9-M60", "=A9-M61");
    segment_mut(&mut prj, seg).unwrap().devices[0].description = "Drive 2".into();
    assert_eq!(apply_refinement_update(&mut prj, seg, 0), Ok((1, 1)));
    assert_eq!(prj.devices.get("=A9-M61").unwrap().description, "Drive 2");
}

#[test]
fn a_deleted_device_is_reported_and_not_made_again() {
    let (mut prj, seg) = refined();
    crate::cross_select::delete_device(&mut prj, "=A9-M60");
    prj.devices.remove("=A9-M60");
    prj.sync_device_ids();
    assert_eq!(refinement_diff(&prj, seg, 0), [Proposal::Gone]);
    assert!(apply_refinement_update(&mut prj, seg, 0).is_err());
    let idx = Index::build(&prj);
    assert_eq!(rows(&prj, &idx)[0].state, State::Gone);
    assert!(issues(&prj, &idx, 3).iter().any(|i| i.severity == Severity::Warning && i.message().contains("=A9-M60")));
    let lib = MacroLibrary { macros: Vec::new() };
    assert_eq!(generate(&mut prj, seg, &lib), (Vec::new(), Vec::new()), "not made again, not even looked up");
}

#[test]
fn a_planning_object_from_a_segment_definition_gets_its_values_and_nested_children() {
    let mut prj = demo_project();
    let child = |key: &str, count| DefinitionChild { key: key.into(), count, sort_key: String::new() };
    let def = |key: &str, name: &str, kind, props: &[(&str, &str)], children| SegmentDefinition {
        key: key.into(),
        name: name.into(),
        kind,
        properties: props.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        children,
        user_defined: true,
    };
    prj.preplanning.definitions = vec![
        def("segment.1", "Line", PlanningKind::Segment, &[("location", "+L3")], vec![child("segment.2", 2)]),
        def("segment.2", "Skid", PlanningKind::Container, &[("description", "Pump skid")], vec![child("segment.3", 1)]),
        def("segment.3", "-M", PlanningKind::Function, &[("kind", "Motor"), ("power", "5,5")], vec![]),
        def("segment.4", "-K", PlanningKind::Function, &[], vec![child("segment.3", 1)]),
    ];
    let line = create_from_definition(&mut prj, "segment.1", 0, 0, "", 1).unwrap();
    let s = segment(&prj, line).unwrap();
    assert_eq!((s.name.as_str(), s.location.as_str(), s.definition.as_str(), s.level), ("Line", "L3", "segment.1", 1));
    let made: Vec<(&str, PlanningKind, &str, f32)> = s.devices.iter().map(|d| (d.tag.as_str(), d.object, d.definition.as_str(), d.power)).collect();
    let (skid, motor) = ((PlanningKind::Container, "segment.2", 0.0), (PlanningKind::Function, "segment.3", 5.5));
    let with = |tag, (kind, key, power)| (tag, kind, key, power);
    assert_eq!(made, [with("Skid1", skid), with("-M", motor), with("Skid2", skid), with("-M1", motor)], "a tag taken gets the next free number");
    let skids: Vec<u64> = s.devices.iter().filter(|d| d.object == PlanningKind::Container).map(|d| d.id).collect();
    assert_eq!(skids.len(), 2);
    assert_eq!(s.devices.iter().filter(|d| d.object == PlanningKind::Function && skids.contains(&d.parent)).count(), 2, "a motor in each skid");
    assert!(s.devices.iter().all(|d| d.level == 1));
    assert_eq!(s.devices.iter().find(|d| d.object == PlanningKind::Container).unwrap().description, "Pump skid");
    assert!(create_from_definition(&mut prj, "segment.4", line, 0, "-K1", 0).is_err(), "a function is no parent of its children");
    assert!(create_from_definition(&mut prj, "nothing", line, 0, "-X", 0).is_err());
    // The built-in definitions are what objects without one are.
    let plain = create_from_definition(&mut prj, "segment", 0, 0, "Plant", 0).unwrap();
    assert_eq!(segment(&prj, plain).unwrap().definition, "segment");
    assert_eq!(definitions(&prj).len(), 4 + PlanningKind::ALL.len());
}

#[test]
fn a_part_cleared_in_the_planning_leaves_no_blank_part_reference() {
    let (mut prj, seg) = refined();
    let data = prj.devices.get_mut("=A9-M60").unwrap();
    data.parts = vec![crate::model::PartRef { number: "PLAN.M60".into(), ..Default::default() }];
    data.part.clear();
    segment_mut(&mut prj, seg).unwrap().devices[0].part.clear();
    assert_eq!(apply_refinement_update(&mut prj, seg, 0), Ok((1, 0)));
    assert!(prj.devices.get("=A9-M60").unwrap().parts.is_empty(), "no part reference without a number");
    assert!(refinement_diff(&prj, seg, 0).is_empty());
}

#[test]
fn a_template_with_an_object_of_a_definition_needs_the_newest_format() {
    let mut prj = demo_project();
    assert!(!prj.preplanning.holds_newest());
    let d = PlannedDevice { definition: "segment.3".into(), ..device("-M1", 1.0) };
    prj.preplanning.templates.push(SegmentTemplate { name: "Pumps".into(), devices: vec![d], ..Default::default() });
    assert!(prj.preplanning.holds_newest(), "0.1.7 would drop the key of the definition");
}
