#![allow(unused_imports)]
use openecraft_core::structure::tag_fields::*;
// uses of the module
use openecraft_core::structure::{Aspect, FURTHER_DESIGNATIONS};
use openecraft_core::model::options::Item;
use openecraft_core::model::structure_levels::Held;
use openecraft_core::model::{Page, Project, SymbolInst};
use std::collections::BTreeMap;
use openecraft_core::history::History;
use openecraft_core::model::harness::{End, Harness, Node};
use openecraft_core::model::inspection::{SourceResult, TestResult};
use openecraft_core::model::panel::{Building, Electrode, PvArray, PvString, Roof};
use openecraft_core::model::routing3d::{FrozenRoute, Laying, RouteControl};
use openecraft_core::model::wiring::WiringMark;
use openecraft_core::model::preplanning::Segment;
use openecraft_core::model::report_blocks::ReportBlock;
use openecraft_core::model::structure::{StructureBox, WorkArea};
use openecraft_core::model::Cable;
use openecraft_core::structure::Dt;
use serde_json::Value;

/// Fields that look like a tag by their name and are none (or are text on purpose).
const NOT_VISITED: &[(&str, &str)] = &[
    ("ObjectName.name", "the own part of a tag in the store form only: rows made when a project is written, never in memory"),
    ("ObjectName.verbatim", "a tag in the store form only: rows made when a project is written, never in memory"),
    ("PlcCard.device", "description of the module, not a device tag"),
    ("Station.device", "description of the head, not a device tag"),
    ("Dock.to", "property key of a placed text"),
    ("ClassRule.a", "name of a collision class"),
    ("ClassRule.b", "name of a collision class"),
    ("Clip.devices", "the clipboard, not the project"),
    ("UserSymbol.letter", "letters of new tags, not a tag"),
    ("Feedback.item", "record of the workshop as it came in"),
    ("PageTable.tag_pages", "pages of the devices a report graphic names, made again with the report and never stored"),
    ("PageTable.mains", "main functions of the devices a report table links, made again with the report and never stored"),
    ("Bond.a", "bonding point by name (earth terminal, enclosure, outline, carrier), not a device"),
    ("Bond.b", "bonding point by name (earth terminal, enclosure, outline, carrier), not a device"),
    ("PlannedDevice.tag", "tag within the structure of a planned segment, not a device of the project (roadmap 2.2a PR 4)"),
];

/// The fields [`visit`] reaches that the guard test looks for by name.
const VISITED: &[&str] = &[
    "Project.devices",
    "BarPlace.start_joint",
    "Cam.device",
    "Project.strips",
    "Project.plugs",
    "Project.plc_cards",
    "Project.names",
    "FluidSettings.links",
    "SymbolInst.tag",
    "Wire.cable",
    "ConnDef.cable",
    "CableDef.cable",
    "Cable.tag",
    "Harness.tag",
    "End.device",
    "DeviceGroup.tag",
    "DeviceGroup.members",
    "Place.tag",
    "Accessory.cable",
    "Accessory.at",
    "RouteDef.cable",
    "TestResult.circuit",
    "SourceResult.device",
    "WireTermination.at",
    "WireTermination.to",
    "PvArray.device",
    "PvArray.earthing",
    "PvArray.combiner",
    "PvString.inverter",
    "Electrode.busbar",
    "Node.connectors",
    "Harness.connections",
    "Enclosure.device_tag",
    "Enclosure.owner_device",
    "PanelItem.tag",
    "PanelItem.owner_device",
    "Station.tag",
    "BusConnection.cable",
    "PctLoop.devices",
    "ChangeRequest.devices",
    "Subsystem.devices",
    "Subsystem.channel2",
    "WiringMark.from",
    "WiringMark.to",
];

/// Names that are looked at whatever their comment says.
const WATCHED: &[&str] = &["inverter", "busbar", "connectors", "tag", "cable", "device", "device_tag", "owner_device", "circuit", "earthing", "combiner", "devices", "channel2", "members", "at", "from", "to", "a", "b"];

/// The demo project with every kind of field that names the device `-K1`.
fn project() -> Project {
    let mut prj = openecraft_core::sample::demo_project();
    assert!(prj.pages.iter().any(|p| p.symbols.iter().any(|s| s.tag == "-K1")));
    prj.layout.frozen.push(FrozenRoute { key: "-K1:13|-X1:1".into(), ..Default::default() });
    prj.layout.controls.push(RouteControl { key: "hose:-X1:2|-K1:14".into(), ..Default::default() });
    prj.layout.laying.insert("-X1:5|-K1:A1".into(), Laying::Wall);
    {
        use openecraft_core::model::simulation::{Cam, Motion, Scenario, Step};
        prj.simulation.motions.push(Motion { name: "Slide".into(), forward: vec!["-K1".into()], switches: vec![Cam { device: "-K1".into(), from: 0.0, to: 10.0 }], ..Default::default() });
        prj.simulation.scenarios.push(Scenario { name: "Start".into(), steps: vec![Step::Set { device: "-K1".into(), on: true }], ..Default::default() });
    }
    let place = openecraft_core::manufacturing::BarPlace { start_joint: "-K1".into(), end_joint: "-K1".into(), ..Default::default() };
    prj.layout.manufacturing.bars.push(openecraft_core::manufacturing::bars::CopperBar { name: "L9".into(), place: Some(place), ..Default::default() });
    prj.wiring_marks.push(WiringMark { from: "-K1:13".into(), to: "-X1:1".into(), ..Default::default() });
    prj.inspection.results.push(TestResult { circuit: "-K1".into(), ..Default::default() });
    prj.inspection.sources.push(SourceResult { device: "-K1".into(), ..Default::default() });
    prj.layout.plot.solar.push(PvArray { device: "-K1".into(), earthing: "-K1".into(), combiner: "-K1".into(), strings: vec![PvString { inverter: "-K1".into(), ..Default::default() }], ..Default::default() });
    prj.layout.buildings.push(Building { electrodes: vec![Electrode { busbar: "-K1".into(), ..Default::default() }], roofs: vec![Roof { solar: vec![PvArray { device: "-K1".into(), ..Default::default() }], ..Default::default() }], ..Default::default() });
    prj.devices.entry("-X1".into()).or_default().values.insert(openecraft_core::panel::DRIVEN_BY.into(), "-K1".into());
    let values = [("cable.source".to_string(), "-K1".to_string()), ("cable.target".to_string(), "-K1".to_string())];
    prj.cables.push(Cable { id: 91, tag: "-W91".into(), values: values.into_iter().collect(), ..Default::default() });
    prj.layout.frozen.insert(0, FrozenRoute { key: "-W91".into(), ..Default::default() });
    prj.layout.controls.insert(0, RouteControl { key: "-W91".into(), ..Default::default() });
    prj.layout.laying.insert("-W91".into(), Laying::Wall);
    prj.harnesses.push(Harness {
        id: 90,
        tag: "-WH9".into(),
        connections: vec![["-K1:13".into(), "-X1:1".into()]],
        nodes: vec![Node { connectors: vec!["-K1".into()], ..Default::default() }],
        ends: vec![End { device: "-K1".into(), pin: "13".into(), ..Default::default() }],
        ..Default::default()
    });
    prj
}

fn tags_of(kind: Kind, s: &str) -> Vec<String> {
    let tag = |s: &str| s.split(':').next().unwrap_or("").to_string();
    match kind {
        Kind::Device | Kind::Cable | Kind::Place => vec![s.to_string()],
        Kind::Pin => vec![tag(s)],
        Kind::Route => s.trim_start_matches("hose:").split('|').map(tag).collect(),
        Kind::Tags | Kind::Designations | Kind::Level(_) | Kind::Entry(_) | Kind::Pattern(_) => Vec::new(),
    }
}

/// The texts of the project that still name `tag`.
fn naming(prj: &Project, tag: &str) -> Vec<String> {
    texts(prj).into_iter().filter(|(k, s)| tags_of(*k, s).iter().any(|t| t == tag)).map(|(_, s)| s).collect()
}

/// Every text [`visit`] reaches, with its kind.
fn texts(prj: &Project) -> Vec<(Kind, String)> {
    let mut all = Vec::new();
    visit(&mut prj.clone(), &mut |k, s| all.push((k, s.clone())));
    all
}

/// Where the stored project still names a tag of `old` (alone, as `tag:pin` or as an end
/// of a route): paths and texts, also of fields [`visit`] does not know.
fn stored(prj: &Project, old: &dyn Fn(&str) -> bool) -> Vec<String> {
    fn walk(v: &Value, path: &str, f: &mut dyn FnMut(&str, &str)) {
        match v {
            Value::String(s) => f(path, s),
            Value::Array(a) => a.iter().for_each(|v| walk(v, path, f)),
            Value::Object(o) => o.iter().for_each(|(k, v)| {
                f(path, k);
                walk(v, &format!("{path}/{k}"), f);
            }),
            _ => {}
        }
    }
    // Texts people typed and the project as it was.
    const KEPT: [&str; 4] = ["/pages/texts/text", "/baselines/", "/revisions/", "/import_sources"];
    let mut left = Vec::new();
    walk(&serde_json::to_value(prj).unwrap(), "", &mut |path, s| {
        if KEPT.iter().any(|k| path.starts_with(k)) {
            return;
        }
        if s.strip_prefix("hose:").unwrap_or(s).split('|').any(|end| old(end) || end.rsplit_once(':').is_some_and(|(tag, _)| old(tag))) {
            left.push(format!("{path}: {s}"));
        }
    });
    left
}

#[test]
fn renaming_every_device_of_every_example_leaves_no_old_tag_in_the_file() {
    let examples = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key, (e.build)()));
    for (name, mut prj) in examples.chain([("every kind", project())]) {
        let old: std::collections::BTreeSet<String> = openecraft_core::structure::device_tags(&prj).into_iter().filter(|t| t.starts_with(['-', '=', '+', '#'])).collect();
        for tag in &old {
            let new = format!("{tag}Z9");
            openecraft_core::ops::rename_device(&mut prj, tag, &new);
            prj.harnesses.iter_mut().filter(|h| h.tag == *tag).for_each(|h| h.tag = new.clone());
        }
        let left = stored(&prj, &|s| old.contains(s));
        assert!(left.is_empty(), "{name}: {} texts with an old tag: {:#?}", left.len(), &left[..left.len().min(40)]);
    }
}

#[test]
fn rename_device_leaves_no_field_with_the_old_tag() {
    let mut prj = project();
    let before = naming(&prj, "-K1");
    for field in ["-K1:13|-X1:1", "hose:-X1:2|-K1:14", "-X1:5|-K1:A1", "-K1:13", "-K1"] {
        assert!(before.iter().any(|s| s == field), "the test project has no {field}");
    }
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K10");
    let left = naming(&prj, "-K1");
    assert!(left.is_empty(), "texts that still name -K1: {left:?}");
    for field in ["-K10:13|-X1:1", "hose:-X1:2|-K10:14", "-X1:5|-K10:A1"] {
        assert!(naming(&prj, "-K10").iter().any(|s| s == field), "no {field} after the rename");
    }
    assert_eq!(prj.layout.laying.get("-X1:5|-K10:A1"), Some(&Laying::Wall));
    assert_eq!(prj.harnesses.last().unwrap().connections, vec![["-K10:13".to_string(), "-X1:1".to_string()]]);
}

#[test]
fn each_missed_field_is_renamed() {
    let mut prj = project();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K10");
    let m = prj.wiring_marks.last().unwrap();
    assert_eq!((m.from.as_str(), m.to.as_str()), ("-K10:13", "-X1:1"));
    assert_eq!(prj.layout.frozen.last().unwrap().key, "-K10:13|-X1:1");
    assert_eq!(prj.layout.controls.last().unwrap().key, "hose:-X1:2|-K10:14");
    assert_eq!(prj.inspection.results.last().unwrap().circuit, "-K10");
    assert_eq!(prj.inspection.sources.last().unwrap().device, "-K10");
    let a = prj.layout.plot.solar.last().unwrap();
    assert_eq!((a.device.as_str(), a.earthing.as_str(), a.combiner.as_str()), ("-K10", "-K10", "-K10"));
    assert_eq!(prj.harnesses.last().unwrap().ends[0].device, "-K10");
    let pl = prj.layout.manufacturing.bars.last().unwrap().place.as_ref().unwrap();
    assert_eq!((pl.start_joint.as_str(), pl.end_joint.as_str()), ("-K10", "-K10"));
}

#[test]
fn a_longer_tag_with_the_same_start_stays() {
    let mut prj = project();
    prj.wiring_marks.push(WiringMark { from: "-K12:1".into(), to: "-K1:2".into(), ..Default::default() });
    prj.layout.frozen.push(FrozenRoute { key: "-K11:1|-K1:2".into(), ..Default::default() });
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K7");
    let m = prj.wiring_marks.last().unwrap();
    assert_eq!((m.from.as_str(), m.to.as_str()), ("-K12:1", "-K7:2"));
    assert_eq!(prj.layout.frozen.last().unwrap().key, "-K11:1|-K7:2");
}

#[test]
fn rename_and_undo_restore_every_field() {
    let mut prj = project();
    let original = prj.clone();
    let mut history = History::new(&prj);
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-K10");
    assert!(super::commit(&mut history, &prj));
    assert!(naming(&prj, "-K1").is_empty());
    history.undo(&mut prj);
    assert_eq!(texts(&prj), texts(&original));
    assert!(prj == original, "undo of a device rename must restore the project");
    history.redo(&mut prj);
    assert!(naming(&prj, "-K1").is_empty());
}

/// The identifiers of a project, also the ones in its tags. A place of the route network
/// may be a location alone and keeps it.
fn identifiers(prj: &Project) -> std::collections::BTreeSet<(Aspect, String)> {
    let mut all = std::collections::BTreeSet::new();
    for (kind, text) in texts(prj) {
        match kind {
            Kind::Level(a) | Kind::Entry(a) | Kind::Pattern(a) => {
                all.insert((a, text));
            }
            Kind::Place if !text.contains('-') => {}
            _ => {
                let tags = if kind == Kind::Designations { text.lines().map(String::from).collect() } else { tags_of(kind, &text) };
                for dt in tags.iter().map(|t| Dt::parse(t)) {
                    all.extend(Aspect::ALL.map(|a| (a, dt.get(a).to_string())));
                }
            }
        }
    }
    all.retain(|(_, id)| !id.is_empty());
    all
}

fn rename_each_level(name: &str, prj: &Project) {
    for (aspect, level) in identifiers(prj) {
        let mut renamed = prj.clone();
        openecraft_core::ops::rename_level(&mut renamed, aspect, &level, "Z9").unwrap_or_else(|e| panic!("{name}: {level}: {e}"));
        let left: Vec<_> = identifiers(&renamed).into_iter().filter(|(a, id)| *a == aspect && openecraft_core::structure::renamed(aspect, id, &level, "Z9").is_some()).collect();
        assert!(left.is_empty(), "{name}: {left:?} left after {level} -> Z9");
    }
}

#[test]
fn renaming_each_level_leaves_no_field_with_the_old_one() {
    for example in openecraft_core::sample::EXAMPLES {
        rename_each_level(example.key, &(example.build)());
    }
    // Every kind of field, in a structure.
    let mut prj = project();
    openecraft_core::ops::rename_device(&mut prj, "-K1", "=A1.P2+CAB7#S1-U1-K1");
    openecraft_core::ops::rename_device(&mut prj, "-W91", "=A1.P2-W91");
    prj.harnesses.last_mut().unwrap().tag = "=A1.P2-WH9".into();
    prj.devices.get_mut("-X1").unwrap().values.insert(FURTHER_DESIGNATIONS.into(), "=A1+CAB7-X9".into());
    prj.report_blocks.push(ReportBlock { function: "A1".into(), location: "CAB7".into(), ..Default::default() });
    prj.preplanning.segments.push(Segment { function: "A1".into(), location: "CAB7".into(), ..Default::default() });
    prj.structures.define(Aspect::Function, "A1", "Press");
    let dt = Dt { function: "A1".into(), ..Default::default() };
    prj.structures.work_areas.push(WorkArea { name: "Press".into(), filter: dt.clone() });
    dt.apply_to(&mut prj.pages[0]);
    prj.pages[0].structure_boxes.push(StructureBox { structure: dt, ..Default::default() });
    rename_each_level("every kind", &prj);
    openecraft_core::ops::rename_level(&mut prj, Aspect::Function, "A1", "B1").unwrap();
    assert!(prj.layout.frozen.iter().any(|r| r.key == "=B1.P2-W91"));
    assert!(prj.layout.controls.iter().any(|r| r.key == "=B1.P2-W91"));
    assert_eq!(prj.layout.laying.get("=B1.P2-W91"), Some(&Laying::Wall));
    assert_eq!((prj.report_blocks.last().unwrap().function.as_str(), prj.preplanning.segments.last().unwrap().function.as_str()), ("B1", "B1"));
    assert_eq!(prj.structures.entry(Aspect::Function, "B1").map(|e| e.description.as_str()), Some("Press"));
}

#[test]
fn a_bond_end_is_no_device_and_stays_when_a_device_has_its_text() {
    use openecraft_core::model::field::{Bond, BondKind};
    let mut prj = project();
    prj.devices.entry("MET".into()).or_default();
    prj.field.bonds.push(Bond { id: 1, a: "MET".into(), b: "+CAB1".into(), kind: BondKind::Main, ..Default::default() });
    openecraft_core::ops::rename_device(&mut prj, "MET", "-K92");
    assert!(prj.devices.contains_key("-K92"));
    assert_eq!((prj.field.bonds[0].a.as_str(), prj.field.bonds[0].b.as_str()), ("MET", "+CAB1"));
}

#[test]
fn a_cable_route_stays_with_the_cable_when_a_device_has_its_tag() {
    let mut prj = project();
    prj.devices.entry("-W91".into()).or_default();
    openecraft_core::ops::rename_device(&mut prj, "-W91", "-K91");
    assert!(prj.cable("-W91").is_some());
    assert!(prj.layout.frozen.iter().any(|r| r.key == "-W91"));
    assert!(prj.layout.laying.contains_key("-W91"));
}

#[test]
fn an_imported_prefix_with_a_blank_may_start_with_hash() {
    assert_eq!(openecraft_core::ops::rename_problem(&project(), "#S 1-K1", "#S 1-K99"), None);
}

#[test]
fn hash_is_an_aspect_of_a_tag_and_a_designation() {
    assert!(openecraft_core::ops::check_tag("#S1-K1").is_ok(), "{:?}", openecraft_core::ops::check_tag("#S1-K1"));
    assert!(openecraft_core::ops::check_tag("=A1#S1-K1").is_ok());
    let (dt, codes) = openecraft_core::structure::parse_designation("#S1").expect("a designation");
    assert_eq!(dt.other, "S1");
    assert!(codes.is_empty());
    let (dt, codes) = openecraft_core::structure::parse_designation("=A1#S1&EFS").expect("a designation");
    assert_eq!((dt.function.as_str(), dt.other.as_str(), codes.get("document").map(String::as_str)), ("A1", "S1", Some("EFS")));
}

#[test]
fn a_repeated_aspect_keeps_the_last_one_today() {
    // Recorded, not wanted: `=A1=B2` cannot be written back from its parts (roadmap 2.2b).
    let dt = Dt::parse("=A1=B2-K1");
    assert_eq!(dt.function, "B2");
    assert_eq!(dt.tag(), "=B2-K1");
}

/// `Struct.field` of every text field, list or map of texts of `model.rs` and `model/`
/// with a name of [`WATCHED`] or a comment that speaks of a tag or a device.
fn candidates() -> Vec<(String, String)> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../openecraft-model/src");
    let mut files = vec![format!("{root}/model.rs")];
    for entry in std::fs::read_dir(format!("{root}/model")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
            files.push(path.to_string_lossy().into_owned());
        }
    }
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let (mut current, mut comment) = (String::new(), String::new());
        for line in text.lines() {
            let line = line.trim();
            if let Some(text) = line.strip_prefix("///") {
                comment.push_str(text);
                continue;
            }
            if line.starts_with("#[") {
                continue;
            }
            let comment = std::mem::take(&mut comment);
            if let Some(rest) = line.strip_prefix("pub struct ") {
                current = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("").to_string();
            } else if let Some(rest) = line.strip_prefix("pub ") {
                let Some((name, ty)) = rest.split_once(':') else { continue };
                let speaks = comment.split(|c: char| !c.is_alphanumeric()).any(|w| w == "tag" || w == "tags") || comment.contains("Device (");
                if (ty.contains("String") || ty.contains("DeviceText") || ty.contains("CableText") || ty.contains("ByDevice") || ty.contains("NameTable")) && !name.contains('(') && (WATCHED.contains(&name) || speaks) {
                    found.push((file.rsplit(['/', '\\']).next().unwrap().to_string(), format!("{current}.{name}")));
                }
            }
        }
    }
    found
}

#[test]
fn every_field_that_looks_like_a_tag_is_visited_or_named() {
    let found = candidates();
    assert!(found.len() > 25, "the scan found only {}", found.len());
    let unknown: Vec<_> = found.iter().filter(|(_, field)| !VISITED.contains(&field.as_str()) && NOT_VISITED.iter().all(|(f, _)| f != field)).collect();
    assert!(unknown.is_empty(), "{unknown:?} look like fields with a tag. Visit each in structure/tag_fields.rs and add it to VISITED, or add it to NOT_VISITED with the reason");
    for field in VISITED.iter().chain(NOT_VISITED.iter().map(|(f, _)| f)) {
        assert!(found.iter().any(|(_, f)| f == field), "{field} is listed in the test but no such field exists any more");
    }
}

#[test]
fn changes_tells_an_edit_from_none_for_short_and_long_texts() {
    for text in ["-W1".to_string(), "=A".repeat(40), String::new()] {
        let mut t = text.clone();
        assert!(!changes(&mut t, |_| {}), "{text}");
        assert!(!changes(&mut t, |t| *t = text.clone()), "{text}: the same text again");
        assert!(changes(&mut t, |t| t.push('9')), "{text}");
        // The same length, another text.
        assert!(changes(&mut t, |t| *t = t.replace('9', "8")), "{text}");
    }
}

#[test]
fn a_visit_unbinds_exactly_the_cable_holders_whose_text_it_changed() {
    let mut prj = openecraft_core::sample::demo_project();
    for tag in ["-WV1", "-WV2"] {
        let id = prj.new_id();
        prj.cables.push(Cable { id, tag: tag.into(), ..Default::default() });
    }
    let page = prj.pages.iter().position(|pg| pg.wires.len() >= 2).unwrap();
    prj.pages[page].wires[0].set_cable("-WV1");
    prj.pages[page].wires[1].set_cable("-WV2");
    let mut s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| !s.tag.is_empty()).unwrap().clone();
    s.id = prj.new_id();
    s.set_tag("-WV1");
    s.values.insert("function.cable".into(), "-WV1".into());
    prj.pages[page].symbols.push(s);
    prj.sync_device_ids();
    let bound = |prj: &Project| {
        let pg = &prj.pages[page];
        (pg.wires[0].cable_ref.id().is_some(), pg.wires[1].cable_ref.id().is_some(), pg.symbols.last().unwrap().cable_ref.id().is_some())
    };
    assert_eq!(bound(&prj), (true, true, true));
    // A visitor that leaves the cables alone keeps every binding.
    visit(&mut prj, &mut openecraft_core::structure::tag_fields::renamer("-WV1", "-WV9"));
    assert_eq!(bound(&prj), (true, true, true));
    // One that renames the cable texts of -WV1 unbinds those holders only.
    visit(&mut prj, &mut |kind, s| if kind == Kind::Cable && s == "-WV1" { *s = "-WV9".into() });
    assert_eq!(bound(&prj), (false, true, false));
    assert_eq!((prj.pages[page].wires[0].cable.as_str(), prj.pages[page].symbols.last().unwrap().tag.as_str()), ("-WV9", "-WV9"));
}
