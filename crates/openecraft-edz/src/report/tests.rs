use super::*;
use openecraft_parts::{Mesh3d, Model2d, Prim2d};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
use std::io::Cursor;

/// A 7-Zip archive with these files.
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    for (name, data) in files {
        w.push_archive_entry(ArchiveEntry::new_file(name), Some(*data)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

const MACRO_3D: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<EplanPxfRoot Name="Drive_3D" Type="WindowMacro" Version="2.8.12713" PxfVersion="1.23">
 <MacroVariant MacroFuncType="10" VariantId="0">
  <O161 A1="161/2"><Stream Id="62491"><![CDATA[#,1,1{33,2,16,1>{}{}9,4,0/0/0,1/0/0}]]></Stream></O161>
 </MacroVariant>
</EplanPxfRoot>"#;

fn no_front_views() -> FrontViews {
    Box::new(|_| None)
}

#[test]
fn the_kind_of_a_file_is_told_by_its_content() {
    assert_eq!(Kind::of(&archive(&[("manifest.xml", b"<manifest/>")])), Kind::Edz);
    assert_eq!(Kind::of(b"PK\x03\x04 a package"), Kind::Package);
    assert_eq!(Kind::of(b"<partsmanagement><part P_ARTICLE_PARTNR=\"A.1\"/></partsmanagement>"), Kind::EplanXml);
    assert_eq!(Kind::of(b"<?xml version=\"1.0\"?><BMECAT version=\"2005\"/>"), Kind::Bmecat);
    assert_eq!(Kind::of(b" [{\"number\":\"A.1\"}]"), Kind::Json);
    assert_eq!(Kind::of(b"number;description\nA.1;Relay"), Kind::Csv);
    // UTF-16 with a byte order mark is text.
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("number;description".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    assert_eq!(Kind::of(&utf16), Kind::Csv);
    assert_eq!(Kind::of(&[0x89, b'P', b'N', b'G', 0xFF, 0x00]), Kind::Unknown);
    assert_eq!(Kind::of(b""), Kind::Unknown);
}

#[test]
fn the_facts_of_a_part_list_what_it_got() {
    let mut part = Part { number: "A.1".into(), description: "Drive".into(), manufacturer: "A".into(), width: 90.0, height: 250.0, depth: 230.0, ..Default::default() };
    part.picture = "data".into();
    part.mounting_data.holes = vec![[6.0, 249.0], [6.0, 5.0]];
    part.model_3d = Some(Mesh3d { vertices: vec![[0.0; 3], [90.0, 0.0, 0.0], [0.0, 250.0, 230.0]], triangles: vec![[0, 1, 2]], colors: Vec::new() }.into());
    part.eplan_variants = vec![
        serde_json::json!({"function_type": 1, "symbol": {"key": "a"}, "unresolved": [{}, {}]}).into(),
        serde_json::json!({"function_type": 6, "symbol": {"key": "b"}}).into(),
        serde_json::json!({"source": "Drive_3D.ema", "error": "1 bodies of the 3D macro have no mesh this version reads"}).into(),
    ];
    let drawn: FrontViews = Box::new(|_| Some(Model2d { width: 90.0, height: 250.0, prims: vec![Prim2d::Line { a: [0.0, 0.0], b: [90.0, 250.0] }] }.into()));
    let facts = PartFacts::of(&part, Kind::Edz, &drawn);
    assert_eq!((facts.number.as_str(), facts.description.as_str()), ("A.1", "Drive"));
    assert_eq!(
        facts.items,
        [
            Item::Manufacturer("A".into()),
            Item::Size([90.0, 250.0, 230.0]),
            Item::Holes(2),
            Item::Picture,
            Item::Macro { representations: 2, schematic: 1 },
            Item::FrontView { elements: 1, from_macro: true },
            Item::Model { triangles: 1, size: [90.0, 250.0, 230.0] },
        ]
    );
    assert_eq!(
        facts.problems,
        [Problem::Macro { file: "Drive_3D.ema".into(), error: "1 bodies of the 3D macro have no mesh this version reads".into() }, Problem::Unresolved(2)]
    );
    assert_eq!(facts.items[1].text(), "Size: 90.0 × 250.0 × 230.0 mm");
    assert_eq!(facts.problems[1].text(), "2 connections of the EPLAN macro are missing in its symbols");

    // A front view of its own counts as that; a part without models says so.
    part.model_2d = Some(Model2d { width: 90.0, height: 250.0, prims: vec![Prim2d::Line { a: [0.0, 0.0], b: [1.0, 1.0] }; 3] }.into());
    assert!(PartFacts::of(&part, Kind::Edz, &drawn).items.contains(&Item::FrontView { elements: 3, from_macro: false }));
    let plain = PartFacts::of(&Part { number: "B.1".into(), ..Default::default() }, Kind::Csv, &no_front_views());
    assert_eq!(plain.items, [Item::NoFrontView, Item::NoModel]);
    assert!(plain.items.iter().all(Item::missing) && plain.problems.is_empty());
}

#[test]
fn the_facts_count_accessories_required_ones_and_components() {
    let part = Part {
        number: "A.2".into(),
        accessories: vec!["A.SUP".into(), "A.AUX".into()],
        required_accessories: vec!["A.SUP".into()],
        components: vec![openecraft_parts::Component { number: "A.C".into(), quantity: 2.0 }],
        ..Default::default()
    };
    let facts = PartFacts::of(&part, Kind::EplanXml, &no_front_views());
    assert_eq!(facts.items[2..], [Item::Accessories(2), Item::RequiredAccessories(1), Item::Components(1)]);
    assert_eq!(Item::RequiredAccessories(1).text(), "Required accessories: 1");
    // Without required ones there is no line for them.
    let optional = Part { required_accessories: Vec::new(), ..part };
    assert!(!PartFacts::of(&optional, Kind::EplanXml, &no_front_views()).items.iter().any(|i| matches!(i, Item::RequiredAccessories(_))));
}

#[test]
fn a_macro_the_file_lacks_is_a_problem_of_eplan_data_only() {
    let part = Part { number: "A.1".into(), eplan_macro: r"$(MD_MACROS)\Vendor\A1.ema".into(), ..Default::default() };
    assert_eq!(PartFacts::of(&part, Kind::EplanXml, &no_front_views()).problems, [Problem::MacroMissing("A1.ema".into())]);
    assert!(PartFacts::of(&part, Kind::Json, &no_front_views()).problems.is_empty());
}

#[test]
fn the_details_of_an_archive_list_its_files_and_macros() {
    let manifest = b"<manifest version=\"2.0\"><packages><package type=\"part\" key=\"A.1\"/></packages></manifest>";
    let bytes = archive(&[("manifest.xml", manifest), ("items/macro/Vendor/Drive_3D.ema", MACRO_3D.as_bytes()), ("items/partxml/A.1.part.xml", b"<partsmanagement/>")]);
    let source = Source::read(r"C:\Users\someone\Downloads\Drive.edz", &bytes);
    assert_eq!((source.name.as_str(), source.size, source.kind), ("Drive.edz", bytes.len(), Kind::Edz));
    let d = &source.details;
    assert!(!d.contains("someone"), "the folders of the file are not told: {d}");
    assert!(d.contains(&format!("- File: `Drive.edz`, {} bytes, EDZ archive (7-Zip)", bytes.len())), "{d}");
    assert!(d.contains("#### Archive: 3 files"), "{d}");
    // The macro: who wrote it, its representations and how its mesh begins.
    assert!(d.contains("`items/macro/Vendor/Drive_3D.ema`") && d.contains("WindowMacro, EPLAN 2.8.12713, representations 10, meshes `#,1,1{33,2,16,1`"), "{d}");
    assert!(d.contains("#### manifest.xml\n```xml\n<manifest version=\"2.0\">"), "{d}");
}

#[test]
fn the_details_of_other_files_tell_how_they_begin() {
    let csv = Source::read("parts.csv", "number;description\nA.1;Relay `K1`\n".as_bytes());
    assert!(csv.details.contains("- File: `parts.csv`, 34 bytes, CSV\n- Lines: 2\n- Starts with: `number;description A.1;Relay 'K1' `"), "{}", csv.details);
    let unknown = Source::read("", &[0x89, b'P', b'N', b'G', 0xFF]);
    assert!(unknown.details.contains("`(no name)`") && unknown.details.contains("- Starts with the bytes: 89 50 4E 47 FF"), "{}", unknown.details);
    // An archive that cannot be unpacked says why.
    let mut broken = archive(&[("manifest.xml", b"<manifest/>")]);
    broken.truncate(20);
    assert!(Source::read("broken.edz", &broken).details.contains("- Archive: not a readable EDZ archive"));
}

#[test]
fn a_failed_import_becomes_a_bug_report() {
    let source = Source::read("parts.csv", b"number\nA.1");
    let report = Report::failed(source, "the file has no column with part numbers".into());
    assert!(report.reportable() && report.with_problems() == 0);
    let issue = report.issue();
    assert_eq!(issue.title, "Parts import failed: the file has no column with part numbers");
    assert_eq!(issue.what, "Importing `parts.csv` as parts failed: the file has no column with part numbers");
    assert!(issue.steps.contains("Choose `parts.csv`"));
    assert!(issue.details.starts_with("\n### Parts import\n") && issue.details.ends_with("- Result: failed: the file has no column with part numbers\n"), "{}", issue.details);
}

#[test]
fn an_incomplete_import_reports_its_problems_in_english() {
    let problem = Problem::Macro { file: "Drive_3D.ema".into(), error: "no mesh".into() };
    let parts = vec![
        PartFacts { number: "A.1".into(), items: vec![Item::Picture], ..Default::default() },
        PartFacts { number: "A.2".into(), items: vec![Item::NoModel], problems: vec![problem], ..Default::default() },
    ];
    let report = Report { source: Source::read("", b"number\nA.1"), outcome: Ok(parts), merged: 1 };
    assert_eq!(report.with_problems(), 1);
    assert!(report.reportable());
    // Also when the user works in another language.
    let issue = with_lang(Lang::De, || report.issue());
    assert_eq!(issue.title, "Parts import incomplete: The macro Drive_3D.ema was not read completely: no mesh");
    assert!(issue.what.starts_with("Importing a parts file as parts left something out"));
    let d = &issue.details;
    assert!(d.contains("- Result: 2 parts, 1 merged into known parts, 1 with problems"), "{d}");
    // The part with the problem comes first.
    let (second, first) = (d.find("#### Part `A.1`").unwrap(), d.find("#### Part `A.2`").unwrap());
    assert!(first < second && d.contains("- No 3D model: a box of the mounting dimensions is drawn\n- Problem: The macro Drive_3D.ema"), "{d}");

    // Nothing to report when all was read.
    let fine = Report { source: Source::read("", b"x"), outcome: Ok(vec![PartFacts::default()]), merged: 0 };
    assert!(!fine.reportable());
}
