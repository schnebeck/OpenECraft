use openecraft_core::field::*;
use openecraft_core::model::ReportKind;
use openecraft_core::sample::demo_project;

use openecraft_core::model::Project;

fn node(prj: &mut Project, name: &str, x: f32, y: f32, z: f32) -> u64 {
    let id = prj.new_id();
    prj.field.nodes.push(Node { id, name: name.into(), x, y, z });
    id
}

fn segment(prj: &mut Project, name: &str, a: u64, b: u64, kind: SegmentKind) -> u64 {
    let id = prj.new_id();
    prj.field.segments.push(Segment { id, name: name.into(), a, b, kind, ..Default::default() });
    id
}

/// Demo with a plant layout: +CAB1 at the origin, a tray to a junction 10 m away and
/// a free run up to the motor -M1 (2 m higher, drop 1 m); a detour over a ladder.
fn plant() -> (Project, [u64; 4], [u64; 4]) {
    let mut prj = demo_project();
    let cab = node(&mut prj, "CAB", 0.0, 0.0, 0.0);
    let j = node(&mut prj, "J1", 10.0, 0.0, 0.0);
    let m = node(&mut prj, "M", 10.0, 0.0, 2.0);
    let d = node(&mut prj, "D", 0.0, 10.0, 0.0);
    let t1 = segment(&mut prj, "T1", cab, j, SegmentKind::Tray);
    let f1 = segment(&mut prj, "F1", j, m, SegmentKind::Free);
    let l1 = segment(&mut prj, "L1", cab, d, SegmentKind::Ladder);
    let l2 = segment(&mut prj, "L2", d, j, SegmentKind::Ladder);
    prj.field.places.push(Place { tag: "+CAB1".into(), node: cab, drop: 0.0, ..Default::default() });
    prj.field.places.push(Place { tag: "-M1".into(), node: m, drop: 1.0, ..Default::default() });
    (prj, [cab, j, m, d], [t1, f1, l1, l2])
}

fn planned(prj: &Project) -> Plan {
    openecraft_analysis::checked_analysis(prj).field
}

#[test]
fn bonding_points_and_conductors() {
    let (mut prj, _, s) = plant();
    let outline = prj.new_id();
    prj.field.outlines.push(Outline { id: outline, name: "+M1".into(), points: vec![[8.0, -2.0], [12.0, -2.0], [12.0, 2.0], [8.0, 2.0]], conductive: true, ..Default::default() });
    let names: Vec<String> = bonding::names(&prj).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, vec!["MET", "+CAB1", "+M1", "T1", "L1", "L2"]);
    // Not checked before any bonding is planned.
    assert!(bonding::problems(&prj).is_empty());
    prj.field.bonds.push(Bond { id: 1, a: "MET".into(), b: "+CAB1".into(), kind: BondKind::Main, cross_section: "16".into(), length: 3.0, part: "H07V-K 16".into() });
    prj.field.bonds.push(Bond { id: 2, a: "+CAB1".into(), b: "T1".into(), kind: BondKind::Main, cross_section: "4".into(), ..Default::default() });
    let pts = bonding::points(&prj);
    // T1 meets L1 and L2 at nodes: tray continuity bonds the ladders.
    assert!(pts.iter().filter(|p| p.name != "+M1").all(|p| p.bonded));
    let msgs: Vec<String> = bonding::problems(&prj).into_iter().map(|i| i.message()).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("4 mm²") && m.contains("6 mm²")));
    assert!(msgs.iter().any(|m| m.contains("+M1")));
    prj.field.rules.continuity = false;
    assert!(!bonding::points(&prj).iter().find(|p| p.name == "L1").unwrap().bonded);
    prj.field.rules.continuity = true;
    prj.field.bonds.push(Bond { id: 3, a: "+M1".into(), b: "L9".into(), kind: BondKind::Supplementary, cross_section: "2.5".into(), ..Default::default() });
    assert!(bonding::problems(&prj).iter().any(|i| i.message().contains("L9")));
    let report = &openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::Bonding).unwrap();
    assert_eq!(report.rows.len(), 3 + names.len());
    assert!(material(&prj).iter().any(|(p, q, _)| p == "H07V-K 16" && *q == 3.0));
    let _ = s;
}

#[test]
fn empty_field_plans_nothing() {
    let prj = demo_project();
    let plan = planned(&prj);
    assert!(plan.cables.is_empty() && plan.issues.is_empty());
    assert!(openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::FieldRouting).unwrap().rows.is_empty());
}

#[test]
fn field_routing_report_lists_the_cables() {
    let (prj, _, _) = plant();
    let t = &openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::FieldRouting).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.rows[0][0], "-W1");
    assert!(t.rows[0][4].contains("T1") && t.rows[0][4].contains("F1"));
    assert_eq!(t.rows[0][7], "15.5");
}

#[test]
fn lengths_are_taken_over_and_material_counted() {
    let (mut prj, _, s) = plant();
    prj.field.segments.iter_mut().find(|x| x.id == s[0]).unwrap().part = "TRAY-100".into();
    let plan = planned(&prj);
    assert_eq!(apply_lengths(&mut prj, &plan), 1);
    assert_eq!(prj.cable("-W1").unwrap().length, 15.5);
    assert_eq!(apply_lengths(&mut prj, &plan), 0);
    let m = material(&prj);
    assert_eq!(m, vec![("TRAY-100".to_string(), 10.0, vec!["T1".to_string()])]);
    let bom = &openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::BillOfMaterials).unwrap();
    assert!(bom.rows.iter().any(|r| r[3] == "TRAY-100" && r[1] == "10"));
}
