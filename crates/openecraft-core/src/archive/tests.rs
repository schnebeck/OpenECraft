use super::*;
use crate::model::DATED_FORMAT;
use crate::document::Document;
use crate::model::{Page, PageKind};
use crate::sample::demo_project;

#[test]
fn crc_and_dates() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(dos_date("2026-10-24"), (46 << 9) | (10 << 5) | 24);
    assert_eq!(dos_date("yesterday"), (1 << 5) | 1);
}

#[test]
fn zip_files_round_trip() {
    let mut z = ZipWriter::new("2026-01-02");
    z.add("a.txt", b"hello hello hello hello hello hello");
    z.add("b.bin", &[1, 2, 3]);
    z.add("dir/ü.txt", b"");
    let bytes = z.finish();
    assert!(is_archive(&bytes));
    let files = read_zip(&bytes).unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0], ("a.txt".to_string(), b"hello hello hello hello hello hello".to_vec()));
    assert_eq!(files[1].1, vec![1, 2, 3]);
    assert_eq!(files[2].0, "dir/ü.txt");

    let mut broken = bytes.clone();
    broken[40] ^= 0xff;
    assert!(read_zip(&broken).is_err());
    assert!(read_zip(b"PK").is_err());
}

#[test]
fn archive_contains_project_files_and_manifest() {
    let mut prj = demo_project();
    let id = prj.new_id();
    let mut doc = Page::new(id, "8", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    prj.pages.push(doc);
    crate::revision::create(&mut prj, "A", "2026-10-23", "anna", "", false);
    crate::revision::add_checkpoint(&mut prj, "Before handover", "2026-10-24", "anna", "").unwrap();
    let opts = ArchiveOptions { comment: "Handover".into(), date: "2026-10-24".into(), pdf: Some(|_, _| "%PDF-1.4 test".into()), compact: true };
    let bytes = archive_with(&prj, &opts, Vec::new()).unwrap();
    let m = manifest(&bytes).unwrap();
    assert_eq!((m.name.as_str(), m.archived.as_str(), m.comment.as_str(), m.format), ("Demo conveyor", "2026-10-24", "Handover", DATED_FORMAT));
    assert_eq!(m.version, SPLIT_VERSION);
    // The files of a split project, its index first, and the PDF.
    assert_eq!((m.files.first().map(String::as_str), m.files.last().map(String::as_str)), (Some(storage::INDEX), Some("project.pdf")));
    let embedded: Vec<&String> = m.files.iter().filter(|f| f.starts_with("files/")).collect();
    assert_eq!(embedded.len(), 1);
    assert!(embedded[0].ends_with(".pdf"));
    assert!(m.files.contains(&format!("pages/{}.json", prj.pages[0].id)));
    let files = read_zip(&bytes).unwrap();
    assert_eq!(files.len(), m.files.len() + 1);
    assert_eq!(files.iter().find(|f| &f.0 == embedded[0]).unwrap().1, b"%PDF-1.4 test");
    assert!(!files.iter().any(|f| f.0 == "project.oec"));

    let (back, m2, conv) = restore(&bytes).unwrap();
    assert_eq!(m2, m);
    assert!(conv.message().is_none());
    // Compact: the revisions stay, without the checkpoints and the projects of the releases.
    assert_eq!(back.revisions.len(), 1);
    assert!(back.revisions[0].project.is_default() && back.revisions[0].pages == prj.revisions[0].pages);
    assert_eq!(back.pages, prj.pages);
    let (again, _) = read_project(&bytes).unwrap();
    assert_eq!(again.pages.len(), prj.pages.len());
    // Without the compact option the archive holds the whole project.
    let (whole, _, _) = restore(&archive_with(&prj, &ArchiveOptions::default(), Vec::new()).unwrap()).unwrap();
    assert!(whole == prj);
}

#[test]
fn archives_of_version_1_are_still_read() {
    let prj = demo_project();
    let mut zip = ZipWriter::new("2026-01-02");
    zip.add("project.oec", prj.to_json().as_bytes());
    zip.add("files/8 sheet.pdf", b"%PDF-1.4 test");
    zip.add("manifest.json", br#"{ "generator": "OpenECraft 0.1.1", "format": 2, "name": "Demo conveyor", "comment": "Old", "files": ["project.oec"] }"#);
    let bytes = zip.finish();
    let (back, m, conv) = restore(&bytes).unwrap();
    assert!(back == prj);
    assert_eq!((m.version, m.comment.as_str()), (0, "Old"));
    assert!(conv.message().is_none());

    let mut zip = ZipWriter::new("2026-01-02");
    zip.add("manifest.json", br#"{ "version": 99 }"#);
    zip.add("project.oecp", b"{}");
    assert!(restore(&zip.finish()).unwrap_err().contains("99"));
    let mut zip = ZipWriter::new("2026-01-02");
    zip.add("readme.txt", b"x");
    assert!(restore(&zip.finish()).is_err());
}

#[test]
fn old_files_are_converted() {
    let old = r#"{ "info": { "name": "Old" },
        "devices": { "-K1": { "part": "CT-9A-24DC" } },
        "pages": [ { "id": 1, "name": "1", "kind": "Schematic",
            "symbols": [ { "id": 2, "sym": "coil", "tag": "-K1", "props": [ { "kind": "Description" } ] } ] } ],
        "next_id": 3 }"#;
    let (prj, conv) = convert(old).unwrap();
    assert_eq!(conv.from, 0);
    assert!(conv.converted());
    assert_eq!(conv.steps.len(), 5);
    assert!(conv.message().unwrap().contains("1"));
    // Its part references have ids now, which only the newest format keeps (roadmap 2.22).
    assert_eq!(prj.format, DATED_FORMAT);
    assert_eq!(prj.devices["-K1"].parts.len(), 1);
    let written = format!("\"format\": {}", DATED_FORMAT.number());
    assert!(prj.to_json().contains(&written));

    let (_, current) = read_project(prj.to_json().as_bytes()).unwrap();
    assert_eq!(current, Conversion { from: DATED_FORMAT, steps: Vec::new() });
    let newer = prj.to_json().replace(&written, &format!("\"format\": {}", (NEWEST_FORMAT + 1).number()));
    let err = convert(&newer).unwrap_err();
    assert!(err.contains(&format!("format {}", NEWEST_FORMAT + 1)), "{err}");
    assert!(convert("{ nope").is_err());
}

#[test]
fn report_names_replace_the_variant_names_of_format_1() {
    use crate::model::{PageKind, ReportKind};
    let old = r#"{ "format": 1, "info": { "name": "Old" },
        "pages": [ { "id": 1, "name": "5", "kind": { "Report": "DeviceList" } } ],
        "report_blocks": [ { "name": "b", "kind": "TerminalDiagram" } ],
        "forms": { "reports": { "BillOfMaterials": { "title": "BOM" } } },
        "next_id": 2 }"#;
    let (prj, conv) = convert(old).unwrap();
    assert_eq!(conv.from, 1);
    assert!(conv.steps.iter().any(|s| s.starts_with("3 report references")), "{:?}", conv.steps);
    assert_eq!(prj.pages[0].kind, PageKind::Report(ReportKind::DeviceList.into()));
    assert_eq!(prj.report_blocks[0].kind.as_str(), "terminal_diagram");
    assert_eq!(prj.forms.reports.keys().map(|k| k.as_str()).collect::<Vec<_>>(), ["bill_of_materials"]);
    let json = prj.to_json();
    assert!(json.contains("\"Report\": \"device_list\"") && json.contains("\"bill_of_materials\""), "{json}");
    // Reports of plugins keep their names.
    let (again, _) = convert(&json.replace("device_list", "my_plugin_report")).unwrap();
    assert_eq!(again.pages[0].kind, PageKind::Report(crate::model::ReportId::new("my_plugin_report")));
}

#[test]
fn packed_projects_are_small_and_read_back() {
    let prj = crate::sample::demo_project();
    let packed = pack(&prj);
    assert!(packed.len() * 4 < prj.to_json().len(), "{} vs {}", packed.len(), prj.to_json().len());
    assert_eq!(unpack(&packed).unwrap().pages.len(), prj.pages.len());
    assert!(unpack("{}").is_err());
    assert!(unpack("oec-deflate-base64:!!").is_err());
}

#[test]
fn user_properties_of_older_files_get_ids_when_converted() {
    let old = r#"{ "format": 2, "info": { "name": "Old" },
        "property_db": { "properties": [ { "key": "user.a", "name": "A" }, { "key": "user.b" } ] } }"#;
    let (prj, conv) = convert(old).unwrap();
    assert_eq!(prj.property_db.properties[1].name, "user.b", "an empty name is filled from the key");
    assert!(conv.steps.iter().any(|s| s.contains("2 user properties")), "{:?}", conv.steps);
    let ids: Vec<u64> = prj.property_db.properties.iter().map(|d| d.id.0).collect();
    assert_eq!(ids, vec![1 << 16, (1 << 16) + 1]);
    let (again, conv) = convert(&prj.to_json()).unwrap();
    assert!(conv.steps.is_empty());
    assert_eq!(again.property_db, prj.property_db);
}

/// Format 2026.12.20 wrote property ids as numbers, a custom one of client `c` as `(c + 1) << 16`
/// plus its place; they are read as the same properties and written `"client.counter"` in 2026.12.21.
#[test]
fn property_ids_of_format_2026_12_20_are_upgraded() {
    use crate::model::properties::PropId;

    let old = r#"{ "format": 20261220, "info": { "name": "Old" },
        "clients": [ { "number": 0, "name": "local" }, { "number": 2, "name": "working copy" } ],
        "property_db": { "properties": [
            { "id": 65536, "key": "user.a", "name": "A" },
            { "id": 196609, "key": "user.b", "name": "B", "format": { "text": "{user.a}", "bindings": [ { "start": 1, "end": 7, "id": 65536 } ] } } ] },
        "property_rows": [
            { "object": 0, "prop": 196609, "value": { "text": "b" } },
            { "object": 0, "prop": 65536, "value": { "text": "a" } },
            { "object": 0, "prop": 196610, "value": { "text": "kept" } } ] }"#;
    let (prj, _) = convert(old).unwrap();
    let (a, b) = (PropId(65536), PropId::make(2, PropId::FIRST_CUSTOM + 1));
    let ids: Vec<PropId> = prj.property_db.properties.iter().map(|d| d.id).collect();
    assert_eq!(ids, [a, b]);
    assert_eq!(prj.property_db.properties[1].format.bindings[0].id, a);
    assert_eq!(prj.property_rows.get(0, a, 0).map(|v| v.to_text()).as_deref(), Some("a"));
    assert_eq!(prj.property_rows.get(0, b, 0).map(|v| v.to_text()).as_deref(), Some("b"));
    assert_eq!(prj.property_rows.len(), 3, "the row of a removed property is kept");
    // A new property of client 2 comes after the ids of its rows.
    let mut grown = prj.clone();
    grown.client = 2;
    crate::properties::define(&mut grown, crate::properties::PropDef { key: "user.c".into(), name: "C".into(), ..Default::default() }).unwrap();
    assert_eq!(grown.property_db.properties[2].id.to_string(), "2.65539");
    assert_eq!(prj.file_format(), NEWEST_FORMAT);
    let text = prj.to_json();
    assert!(text.contains(r#""id": "2.65537""#) && text.contains(r#""prop": "0.65536""#) && text.contains(r#""prop": "2.65538""#), "{text}");
    let (again, conv) = convert(&text).unwrap();
    assert!(conv.steps.is_empty());
    assert_eq!((again.property_db, again.property_rows), (prj.property_db, prj.property_rows));
    // Without property ids a project stays in the format 0.1.7 reads.
    assert!(crate::sample::demo_project().file_format() <= DATED_FORMAT);
}

/// One fixture per format version `convert` still reads (see `fixtures/`).
const FIXTURES: [(u32, &str); 8] = [
    (0, include_str!("fixtures/format0.oec")),
    (1, include_str!("fixtures/format1.oec")),
    (2, include_str!("fixtures/format2.oec")),
    (3, include_str!("fixtures/format3.oec")),
    (4, include_str!("fixtures/format4.oec")),
    (5, include_str!("fixtures/format5.oec")),
    (6, include_str!("fixtures/format6.oec")),
    (7, include_str!("fixtures/format7.oec")),
];

/// One fixture per format this version reads without a conversion: from [`FORMAT`] to
/// [`NEWEST_FORMAT`], the project of `format7.oec` with what each format holds first (a
/// standard, a region, a keyed accepted message, a property row). `format11.oec` is the
/// file of 2026.12.20 as the development builds of that format numbered it.
const CURRENT_FIXTURES: [(FileFormat, &str); 6] = [
    (FileFormat::counted(8), include_str!("fixtures/format8.oec")),
    (FileFormat::counted(9), include_str!("fixtures/format9.oec")),
    (FileFormat::counted(10), include_str!("fixtures/format10.oec")),
    (FileFormat::counted(11), include_str!("fixtures/format11.oec")),
    (FileFormat::dated(2026, 12, 20), include_str!("fixtures/format2026.12.20.oec")),
    (FileFormat::dated(2026, 12, 21), include_str!("fixtures/format2026.12.21.oec")),
];

/// The project file in an archive of version 1.
fn archive_of_version_1(text: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new("2026-01-02");
    zip.add(PROJECT_FILE, text.as_bytes());
    zip.add(MANIFEST_FILE, br#"{ "generator": "OpenECraft 0.1.1", "format": 1, "files": ["project.oec"] }"#);
    zip.finish()
}

#[test]
fn every_old_fixture_upgrades_on_open() {
    for (from, text) in FIXTURES {
        for bytes in [text.as_bytes().to_vec(), archive_of_version_1(text)] {
            let (prj, conv) = read_project(&bytes).unwrap_or_else(|e| panic!("format {from}: {e}"));
            assert_eq!(conv.from, from);
            assert!(conv.converted() && !conv.steps.is_empty(), "format {from}: {:?}", conv.steps);
            // The newest format for a fixture with part references (roadmap 2.22).
            assert_eq!(prj.format, prj.file_format());
            assert!(prj.format == FORMAT || prj.format == DATED_FORMAT || prj.format == NEWEST_FORMAT, "format {from}");
            // Only the current format is written, and it is read without a step.
            let (again, conv) = read_project(prj.to_json().as_bytes()).unwrap();
            assert_eq!(conv, Conversion { from: prj.format, steps: Vec::new() });
            assert!(again == prj, "format {from}");
        }
    }
}

/// The formats from [`FORMAT`] on are this version's own: read without a conversion, kept as
/// they are (11 as the 2026.12.20 it stands for) and written back the same.
#[test]
fn every_current_fixture_opens_without_a_conversion() {
    for (from, text) in CURRENT_FIXTURES {
        for bytes in [text.as_bytes().to_vec(), archive_of_version_1(text)] {
            let (prj, conv) = read_project(&bytes).unwrap_or_else(|e| panic!("format {from}: {e}"));
            assert_eq!(conv, Conversion { from, steps: Vec::new() }, "format {from}");
            assert!(!conv.converted() && conv.message().is_none(), "format {from}");
            let kept = if from == FileFormat::counted(11) { DATED_FORMAT } else { from };
            assert_eq!((prj.format, prj.file_format()), (kept, kept), "format {from}");
            let (again, conv) = read_project(prj.to_json().as_bytes()).unwrap();
            assert_eq!(conv, Conversion { from: kept, steps: Vec::new() });
            assert!(again == prj, "format {from}");
        }
    }
    assert_eq!(CURRENT_FIXTURES[0].0, FORMAT);
    assert_eq!(CURRENT_FIXTURES[5].0, NEWEST_FORMAT);
}

#[test]
fn the_steps_of_each_fixture_are_reported() {
    let all = |from: usize| convert(FIXTURES[from].1).unwrap().1.steps;
    let steps = |from: usize| all(from).into_iter().filter(|s| !s.contains("names saved as rows")).collect::<Vec<_>>();
    // Every format before 8 gets its names as rows; the fixture of format 7 has four devices.
    assert_eq!(all(7), vec!["4 device, cable and harness names saved as rows".to_string()]);
    assert!(all(3).last().is_some_and(|s| s.ends_with("names saved as rows")));
    let has = |from: usize, text: &str| assert!(steps(from).iter().any(|s| s.contains(text)), "format {from}: {:?}", steps(from));
    has(0, "single part assignments");
    has(0, "placed properties converted");
    has(0, "file format version added");
    has(0, "hidden ids added to 1 devices");
    has(1, "3 report references");
    has(2, "2 user properties");
    assert_eq!(steps(3), vec!["2 custom property values moved to property rows".to_string()]);
    assert_eq!(steps(4), vec!["hidden ids added to 13 structure identifiers".to_string(), "7 structure identifiers of pages and structure boxes saved as row ids".to_string()]);
    assert_eq!(steps(5), vec!["23 structure identifiers of pages and structure boxes saved as row ids".to_string()]);
    assert_eq!(steps(6), vec!["13 structure identifiers of report blocks and pre-planning saved as row ids".to_string()]);
    let (prj, _) = convert(FIXTURES[3].1).unwrap();
    // The built-in value is a row too since format 11 (#1211).
    assert!(prj.devices.get("-M1").is_none_or(|d| d.values.is_empty()));
    assert!(!crate::properties::get(&prj, &crate::properties::Object::Device("-M1".into()), "device.technical").is_empty());
}

/// A file of a build before 2.20 has definition points without `line` / `t`: they are
/// bound by their place when it is read, a point on no wire stays unbound, and the
/// file written again keeps `pos` beside the binding for such a build.
#[test]
fn definition_points_without_a_line_are_bound_on_open() {
    let (prj, conv) = read_project(include_bytes!("fixtures/unbound-points.oec")).unwrap();
    assert!(conv.steps.is_empty(), "{:?}", conv.steps);
    let points = &prj.pages[0].conn_defs;
    assert_eq!((points[0].line, points[0].t), (2, 0.25));
    assert_eq!(points[1].line, 0);
    let text = prj.to_json();
    assert!(text.contains("\"line\": 2") && text.contains("\"pos\""), "{text}");
    let (again, conv) = read_project(text.as_bytes()).unwrap();
    assert!(conv.steps.is_empty() && again == prj);
    // An older build drops the binding: the next open binds the point again.
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old["pages"][0]["conn_defs"][0].as_object_mut().unwrap().retain(|k, _| k != "line" && k != "t");
    let (rebound, _) = read_project(old.to_string().as_bytes()).unwrap();
    assert_eq!(rebound.pages[0].conn_defs, prj.pages[0].conn_defs);
}

/// The JSON of a project with a field no version knows at every level that keeps
/// them: the project, a page, a placed symbol, a wire, a text, a device, a cable and
/// a property definition.
fn with_unknown_fields() -> (Project, serde_json::Value) {
    use serde_json::json;
    let mut prj = demo_project();
    let note = crate::model::properties::PropDef { key: "user.note".into(), name: "Note".into(), class: crate::model::properties::ObjectClass::Device, ..Default::default() };
    crate::properties::define(&mut prj, note).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    let future = |level: &str| json!({ "level": level, "nested": { "list": [1, 2.5, "x", null, true] } });
    let filled = |p: &serde_json::Value, list: &str| p[list].as_array().is_some_and(|l| !l.is_empty());
    v["x_project"] = future("project");
    let page = v["pages"].as_array_mut().unwrap().iter_mut().find(|p| filled(p, "symbols") && filled(p, "wires") && filled(p, "texts")).expect("a page with symbols, wires and texts");
    page["x_page"] = future("page");
    page["symbols"][0]["x_symbol"] = future("symbol");
    page["wires"][0]["x_wire"] = future("wire");
    page["texts"][0]["x_text"] = future("text");
    let device = v["devices"].as_object_mut().unwrap().values_mut().next().expect("a device");
    device["x_device"] = future("device");
    v["cables"][0]["x_cable"] = future("cable");
    v["property_db"]["properties"][0]["x_definition"] = future("definition");
    (Project::from_json(&v.to_string()).unwrap(), v)
}

fn json_of(prj: &Project) -> serde_json::Value {
    serde_json::from_str(&prj.to_json()).unwrap()
}

#[test]
fn unknown_fields_survive_the_split_into_files() {
    let (prj, original) = with_unknown_fields();
    let files = storage::split(&prj).unwrap();
    let holds = |folder: &str, text: &str| files.iter().any(|(n, c)| n.starts_with(folder) && String::from_utf8_lossy(c).contains(text));
    // The project's own go to the index, the others to the files of their records.
    assert!(holds(storage::INDEX, "x_project"));
    assert!(holds("pages/", "x_symbol") && holds("pages/", "x_wire") && holds("pages/", "x_text") && holds("pages/", "x_page"));
    assert!(holds("data/devices/", "x_device"));
    assert!(holds("data/cables/", "x_cable"));
    assert!(holds("data/property_db", "x_definition"));
    let (back, conv) = storage::join(&files).unwrap();
    assert!(conv.steps.is_empty());
    assert_eq!(json_of(&back), original, "split project");
    // Saving again changes no file, and a change to a page writes only that page.
    assert_eq!(storage::split(&back).unwrap(), files);
    let mut edited = back.clone();
    edited.pages[0].name = "renamed".into();
    let (changed, _) = storage::split_since(&edited, Some(&back)).unwrap();
    assert!(!changed.is_empty() && changed.len() < files.len() / 2, "{} of {}", changed.len(), files.len());
}

#[test]
fn unknown_fields_survive_the_conversion_of_an_old_file() {
    let mut old: serde_json::Value = serde_json::from_str(FIXTURES[3].1).unwrap();
    old["x_project"] = serde_json::json!({ "a": 1 });
    old["pages"][0]["x_page"] = serde_json::json!("p");
    old["devices"]["-M1"]["x_device"] = serde_json::json!([1, 2]);
    old["property_db"]["properties"][0]["x_definition"] = serde_json::json!(true);
    let (prj, conv) = convert(&old.to_string()).unwrap();
    assert_eq!(conv.from, 3);
    let saved = json_of(&prj);
    for (path, value) in [
        ("/x_project", old["x_project"].clone()),
        ("/pages/0/x_page", old["pages"][0]["x_page"].clone()),
        ("/devices/-M1/x_device", old["devices"]["-M1"]["x_device"].clone()),
        ("/property_db/properties/0/x_definition", true.into()),
    ] {
        assert_eq!(saved.pointer(path), Some(&value), "{path}");
    }
}

#[test]
fn a_file_with_unknown_fields_keeps_them_when_opened_and_saved() {
    let (_, mut original) = with_unknown_fields();
    original["format"] = serde_json::json!(NEWEST_FORMAT);
    let (read, conv) = convert(&original.to_string()).unwrap();
    assert_eq!(conv, Conversion { from: NEWEST_FORMAT, steps: vec![] });
    assert_eq!(json_of(&read), original);
}

#[test]
fn the_identifiers_of_a_format_4_file_get_rows_with_ids_and_keep_their_texts() {
    use crate::model::structure::Aspect::{self, Assignment, Function, Location, Other, Product};
    let (prj, conv) = convert(FIXTURES[4].1).unwrap();
    assert_eq!(conv.from, 4);
    let s = &prj.structures;
    assert_eq!(s.segments.len(), 13);
    assert!(s.segments.iter().all(|x| x.id != 0));
    let defined: Vec<(Aspect, &str, &str)> = s.entries().map(|e| (e.aspect, e.identifier.as_str(), e.description.as_str())).collect();
    assert_eq!(
        defined,
        [(Assignment, "PRD", "Production"), (Function, "A1", "Conveyor"), (Function, "A1.P2", "Pump 2"), (Location, "CAB1", "Main cabinet"), (Other, "S1", "Safety"), (Product, "U1-A3", "Drive")]
    );
    // Used but not defined, the levels above them too; the texts of the pages did not change.
    for (aspect, id) in [(Function, "B7"), (Function, "B7.2"), (Function, "B7.2.1"), (Function, "C4"), (Function, "C4.1"), (Location, "FIELD"), (Product, "U1")] {
        assert!(s.segment(aspect, id).is_some_and(|x| !x.defined), "{id}");
    }
    assert_eq!((prj.pages[1].function.as_str(), prj.pages[1].product.as_str(), prj.pages[0].assignment.as_str()), ("B7.2.1", "U1-A3", "PRD"));
    assert_eq!(prj.object_ids().len(), prj.object_ids().iter().collect::<std::collections::BTreeSet<_>>().len());
    // Written as rows, one per level, and read back without a step.
    let text = prj.to_json();
    assert!(text.contains("\"segments\"") && !text.contains("\"entries\"") && !text.contains("more_aspects"));
    let (again, conv) = convert(&text).unwrap();
    assert_eq!(conv, Conversion { from: FORMAT, steps: Vec::new() });
    assert_eq!(again.structures, prj.structures);
    // The same in an archive and in the files of a folder.
    let (restored, _, _) = restore(&archive_with(&prj, &Default::default(), Vec::new()).unwrap()).unwrap();
    assert_eq!(restored.structures, prj.structures);
    let (joined, _) = storage::join(&storage::split(&prj).unwrap()).unwrap();
    assert_eq!(joined.structures, prj.structures);
}

#[test]
fn a_file_of_a_newer_format_is_refused_before_it_is_read() {
    // A face a later version might know, on an item of a cabinet.
    let mut prj = Project::default();
    prj.layout.enclosures.push(crate::panel::Enclosure { id: 1, ..Default::default() });
    prj.layout.enclosures[0].items.push(crate::panel::PanelItem { id: 2, face: crate::panel::Face::Door, ..Default::default() });
    let text = prj.to_json().replace("\"Door\"", "{ \"Hatch\": [7, 0] }");
    let newer = text.replacen(&format!("\"format\": {},", prj.file_format().number()), &format!("\"format\": {},", (NEWEST_FORMAT + 1).number()), 1);
    let err = convert(&newer).unwrap_err();
    assert!(err.contains("newer version") && err.contains(&format!("format {}", NEWEST_FORMAT + 1)) && !err.contains("Hatch"), "{err}");
    // So is a recovery copy.
    let packed = format!("{PACKED}{}", crate::document::base64_encode(&miniz_oxide::deflate::compress_to_vec(newer.as_bytes(), 6)));
    let err = unpack(&packed).unwrap_err();
    assert!(err.contains("newer version") && !err.contains("Hatch"), "{err}");
    // In a file of a known format it is a broken file.
    let err = convert(&text).unwrap_err();
    assert!(!err.contains("newer version") && err.contains("Hatch"), "{err}");
}

#[test]
fn every_reader_refuses_a_newer_format() {
    let prj = demo_project();
    let newer = |text: &str| text.replacen(&format!("\"format\": {},", prj.file_format().number()), &format!("\"format\": {},", (NEWEST_FORMAT + 1).number()), 1);
    let refused = |err: String| assert!(err.contains("newer version") && err.contains(&format!("format {}", NEWEST_FORMAT + 1)), "{err}");
    let text = newer(&prj.to_json());
    refused(convert(&text).unwrap_err());
    refused(read_project(text.as_bytes()).unwrap_err());
    refused(read_project(&archive_of_version_1(&text)).unwrap_err());
    // The files of a split project: the index names the format.
    let mut files = storage::split(&prj).unwrap();
    let mut index: Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
    index["project"]["format"] = (NEWEST_FORMAT + 1).into();
    files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
    refused(storage::join(&files).map(|_| ()).unwrap_err());
    // A recovery copy.
    let packed = format!("{PACKED}{}", crate::document::base64_encode(&miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 6)));
    refused(unpack(&packed).unwrap_err());
    assert_eq!(unpack(&pack(&prj)).unwrap().format, prj.file_format());
}

#[test]
fn a_project_with_mounting_planes_is_written_in_the_newest_format() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(crate::panel::Enclosure { id: 1, ..Default::default() });
    // This version writes only the newest format (upstream writes its base format without mounting planes).
    assert_eq!(prj.file_format(), FORMAT);
    crate::panel::add_plane(&mut prj, 0, crate::panel::MountingPlane { w: 200.0, h: 200.0, distance: 50.0, ..Default::default() }).unwrap();
    assert_eq!(prj.file_format(), FORMAT);
    assert!(prj.to_json().contains(&format!("\"format\": {FORMAT},")));
    // This version reads it back without a note.
    let (back, conv) = convert(&prj.to_json()).unwrap();
    assert_eq!(back.layout.enclosures[0].planes.len(), 1);
    assert!(conv.message().is_none());
}

/// A file written by the upstream line (its format 3; it writes its base format 2 without
/// the newer data) with what came in with it: mounting planes, a simulation, the place of
/// contact images, a PE rail and busbar jumpers. It loads as a project file and from a
/// split folder (as the web editor opens one).
#[test]
fn an_upstream_format_file_with_its_new_data_loads() {
    use crate::model::{ContactImagePlace, JumperKind};
    let upstream = r#"{ "format": 3, "info": { "name": "Upstream" },
        "pages": [ { "id": 1, "name": "1", "symbols": [
            { "id": 10, "sym": "coil", "tag": "-K1", "pos": { "x": 200.0, "y": 100.0 }, "pins": ["A1", "A2"],
              "contact_image_place": "symbol", "contact_image_offset": { "x": 20.0, "y": 30.0 } },
            { "id": 11, "sym": "term", "tag": "-X1", "label": "1", "pos": { "x": 100.0, "y": 200.0 } },
            { "id": 12, "sym": "term", "tag": "-X1", "label": "2", "pos": { "x": 120.0, "y": 200.0 } } ] } ],
        "xref": { "contact_image_place": "page_bottom" },
        "strips": { "-X1": { "jumpers": { "1": 1, "2": 1 }, "jumper_kinds": { "1": "Busbar" }, "pe_rail": true } },
        "layout": { "enclosures": [ { "id": 5, "name": "+A1", "width": 600.0, "height": 800.0, "depth": 250.0,
            "planes": [ { "id": 6, "name": "Plate 2", "x": 50.0, "y": 100.0, "w": 300.0, "h": 400.0, "distance": 60.0, "thickness": 2.0 },
                        { "id": 7, "name": "Frame", "kind": "swing_frame", "w": 200.0, "h": 300.0 } ] } ] },
        "simulation": { "program": "Valve := Part_present;", "cycle_ms": 20,
            "scenarios": [ { "name": "Start", "steps": [ { "Set": { "device": "-S1", "on": true } } ] } ] },
        "next_id": 13 }"#;
    let check = |prj: &Project| {
        let planes = &prj.layout.enclosures[0].planes;
        assert_eq!(planes.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Plate 2", "Frame"]);
        assert_eq!((planes[0].distance, planes[1].kind), (60.0, crate::model::panel::PlaneKind::SwingFrame));
        assert_eq!((prj.simulation.program.as_str(), prj.simulation.cycle_ms, prj.simulation.scenarios.len()), ("Valve := Part_present;", 20, 1));
        assert_eq!(prj.xref.contact_image_place, ContactImagePlace::PageBottom);
        let coil = &prj.pages[0].symbols[0];
        assert_eq!((coil.contact_image_place, coil.contact_image_offset), (Some(ContactImagePlace::Symbol), Some(crate::geom::p(20.0, 30.0))));
        let strip = &prj.strips["-X1"];
        // The jumper by number is a link between the two terminals now (roadmap 2.21 PR 4).
        assert!(strip.pe_rail && strip.jumpers.is_empty() && strip.links == [crate::model::JumperLink::new(11, 12, JumperKind::Busbar)]);
    };
    let (prj, conv) = convert(upstream).unwrap();
    assert_eq!(conv.from, 3);
    check(&prj);
    // Written again in this version's format, it reads back the same.
    let (again, conv) = convert(&prj.to_json()).unwrap();
    assert!(conv.steps.is_empty());
    check(&again);
    // A split folder of the upstream line: the project data of its index names the format.
    let mut files = crate::storage::split(&prj).unwrap();
    let index = files.get_mut(crate::storage::INDEX).unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(index).unwrap();
    // Its jumpers are links now, which only the newest format holds.
    assert_eq!(v["project"]["format"], crate::model::DATED_FORMAT);
    v["project"]["format"] = 3.into();
    *index = serde_json::to_vec(&v).unwrap();
    let (joined, conv) = crate::storage::join(&files).unwrap();
    assert_eq!(conv.from, 3);
    check(&joined);
}

#[test]
fn file_format_reads_the_top_level_format() {
    assert_eq!(file_format(br#"{ "info": { "name": "Old" }, "pages": [], "next_id": 1 }"#), 0);
    assert_eq!(file_format(crate::model::Project::default().to_json().as_bytes()), crate::model::FORMAT);
    assert_eq!(file_format(b"PK not json"), 0);
    assert!(refuse_newer_file(format!("{{ \"format\": {} }}", (crate::model::NEWEST_FORMAT + 1).number()).as_bytes()).is_err());
}

#[test]
fn a_project_with_regions_is_written_in_the_format_that_holds_them() {
    use crate::model::{REGIONS_FORMAT, STANDARDS_FORMAT};
    let region = || crate::model::region::Region { id: 900_001, polygon: vec![crate::geom::p(0.0, 0.0), crate::geom::p(10.0, 0.0), crate::geom::p(10.0, 10.0)], ..Default::default() };
    // Without regions: the format before, opened without a conversion.
    let mut prj = crate::model::Project::default();
    assert_eq!(prj.file_format(), FORMAT);
    let (_, conv) = convert(&prj.to_json()).unwrap();
    assert!(!conv.converted());
    // With a region: format 10, which a version of the format before refuses instead of
    // dropping the rows of the region; read back by this one.
    prj.pages[0].regions.push(region());
    let text = prj.to_json();
    assert!(text.contains(&format!("\"format\": {REGIONS_FORMAT},")), "{}", &text[..200]);
    let (back, conv) = convert(&text).unwrap();
    assert!(!conv.converted());
    assert_eq!(back.pages[0].regions.len(), 1);
    assert!(refuse_newer(NEWEST_FORMAT).is_ok() && refuse_newer(NEWEST_FORMAT + 1).is_err());
    // The region gone, the format before again; a region on a parked page keeps format 10.
    prj.pages[0].regions.clear();
    assert_eq!(prj.file_format(), FORMAT);
    let mut parked = prj.clone();
    let mut page = parked.pages[0].clone();
    page.regions.push(region());
    parked.model_options.options.push(crate::model::options::ModelOption { name: "Off".into(), parked: vec![crate::model::options::Parked { page: page.id, index: 0, item: crate::model::options::Item::Page(Box::new(page)), order: Vec::new() }], ..Default::default() });
    assert_eq!(parked.file_format(), REGIONS_FORMAT);
    // Standards alone keep format 9, which the builds of that format open and this one reads;
    // with a region besides, format 10.
    let mut standards = prj.clone();
    standards.standards.libraries.entry("iec".into()).or_default().plot_frame.push(Default::default());
    assert_eq!(standards.file_format(), STANDARDS_FORMAT);
    let (back, conv) = convert(&standards.to_json()).unwrap();
    assert!(!conv.converted() && !back.standards.libraries.is_empty());
    standards.pages[0].regions.push(region());
    assert_eq!(standards.file_format(), REGIONS_FORMAT);
}

/// Format 10 is read by 0.1.6, which knows no point placed for a number and no pre-planned
/// connection: a project that holds one, wherever it is kept, is written in format 11.
#[test]
fn a_project_with_number_points_or_planned_connections_is_written_in_the_newest_format() {
    use crate::model::connection::PinKey;
    use crate::model::{compare, options, page_templates::PageTemplate, revision, ConnDef, REGIONS_FORMAT};
    use std::sync::Arc;
    assert!(DATED_FORMAT > REGIONS_FORMAT && refuse_newer(DATED_FORMAT).is_ok());
    let number = ConnDef { id: 900_001, line: 900_000, t: 0.5, hidden: true, number: "5".into(), ..Default::default() };
    let planned = ConnDef { id: 900_002, from: Some(PinKey(12, 0)), to: Some(PinKey(7, 1)), ..Default::default() };
    // A point placed by hand is known to the older versions.
    let mut plain = Project::default();
    plain.pages[0].conn_defs.push(ConnDef { id: 900_003, number: "W1".into(), ..Default::default() });
    assert_eq!(plain.file_format(), FORMAT);
    for point in [number, planned] {
        let mut page = plain.pages[0].clone();
        page.conn_defs.push(point.clone());
        let parked = |item: options::Item| options::ModelOption { name: "Off".into(), parked: vec![options::Parked { page: page.id, index: 0, item, order: Vec::new() }], ..Default::default() };
        let mut held: Vec<(&str, Project)> = ["page", "parked page", "parked point", "revision", "checkpoint", "page template"].into_iter().map(|at| (at, plain.clone())).collect();
        held[0].1.pages = vec![page.clone()];
        held[1].1.model_options.options.push(parked(options::Item::Page(Box::new(page.clone()))));
        held[2].1.model_options.options.push(parked(options::Item::ConnDef(point.clone())));
        held[3].1.revisions.push(revision::Revision { name: "A".into(), pages: revision::Snapshot(Arc::new(vec![page.clone()])), ..Default::default() });
        let whole = Arc::new(held[0].1.clone());
        held[4].1.revisions.push(revision::Revision { name: "B1".into(), state: revision::State::Checkpoint, project: compare::Stored(whole), ..Default::default() });
        let mut template = PageTemplate { name: "T".into(), ..Default::default() };
        template.content.conn_defs.push(point);
        held[5].1.page_templates.push(template);
        for (at, prj) in held {
            assert_eq!(prj.file_format(), DATED_FORMAT, "{at}");
            assert!(prj.to_json().contains(&format!("\"format\": {},", DATED_FORMAT.number())), "{at}");
        }
    }
}

/// So is one with a further placement or an auxiliary function: 0.1.6 would take the placement
/// for a function of its own.
#[test]
fn a_project_with_further_placements_is_written_in_the_newest_format() {
    use crate::model::{options, page_templates::PageTemplate, revision, SymbolInst};
    use std::sync::Arc;
    let symbol = SymbolInst { id: 900_001, sym: "coil".into(), tag: "-K1".into(), ..Default::default() };
    let mut plain = Project::default();
    plain.pages[0].symbols.push(symbol.clone());
    assert_eq!(plain.file_format(), FORMAT);
    for symbol in [SymbolInst { id: 900_002, function: 900_001, ..symbol.clone() }, SymbolInst { id: 900_002, auxiliary: true, ..symbol }] {
        let mut held = vec![("page", plain.clone()), ("parked symbol", plain.clone()), ("revision", plain.clone()), ("page template", plain.clone())];
        held[0].1.pages[0].symbols.push(symbol.clone());
        let pages = held[0].1.pages.clone();
        held[1].1.model_options.options.push(options::ModelOption { name: "Off".into(), parked: vec![options::Parked { page: pages[0].id, index: 0, item: options::Item::Symbol(Box::new(symbol.clone())), order: Vec::new() }], ..Default::default() });
        held[2].1.revisions.push(revision::Revision { name: "A".into(), pages: revision::Snapshot(Arc::new(pages)), ..Default::default() });
        let mut template = PageTemplate { name: "T".into(), ..Default::default() };
        template.content.symbols.push(symbol);
        held[3].1.page_templates.push(template);
        for (at, prj) in held {
            assert_eq!(prj.file_format(), DATED_FORMAT, "{at}");
        }
    }
}

/// The wire numbers of an older file are on points once it is open: the project is stamped with
/// the format it is then written in.
#[test]
#[allow(deprecated)]
fn an_older_file_with_wire_numbers_is_stamped_with_the_newest_format() {
    use crate::geom::p;
    let mut prj = Project::default();
    prj.pages[0].wires.push(crate::model::Wire { id: 10, a: p(20.0, 20.0), b: p(60.0, 20.0), number: "5".into(), ..Default::default() });
    prj.fix_next_id();
    assert_eq!(prj.file_format(), FORMAT);
    let (read, conv) = convert(&prj.to_json()).unwrap();
    assert_eq!((conv.from, read.format, read.file_format()), (FORMAT, DATED_FORMAT, DATED_FORMAT));
    let (again, _) = convert(&read.to_json()).unwrap();
    assert!(again == read);
}

/// A folder whose graphics files cannot be read.
struct Damaged;

impl crate::model::page_graphics::GraphicsSource for Damaged {
    fn load(&self, _page: u64, _hash: &str) -> Result<(crate::model::page_graphics::Drawing, String), String> {
        Err("damaged".into())
    }
}

#[test]
fn a_project_with_a_drawing_that_cannot_be_read_is_not_packed_or_archived_without_it() {
    let mut prj = demo_project();
    assert!(!not_packed(&pack(&prj)));
    let summary = prj.pages[0].graphics().summary();
    prj.pages[0].put_on_disk(std::sync::Arc::new(Damaged), "h".into(), summary);
    let packed = pack(&prj);
    assert!(not_packed(&packed));
    assert!(unpack(&packed).is_err_and(|e| e.contains("damaged")), "the reason is told");
    assert!(archive_with(&prj, &ArchiveOptions::default(), Vec::new()).is_err_and(|e| e.contains("damaged")));
}

/// In a file written before points had a line the wires held the number shown: a point that
/// says otherwise (renumbered or typed since) gives way, in the revisions too.
#[test]
#[allow(deprecated)]
fn points_of_an_older_file_take_the_number_shown() {
    use crate::geom::p;
    use crate::model::{revision::{Revision, Snapshot}, ConnDef, Project, Wire};
    let mut prj = Project::default();
    // Wire number, set by hand, number of the point, number it has to give.
    let cases = [("5", true, "W7", "5"), ("6", false, "W8", ""), ("", false, "W9", "W9"), ("W4", true, "W4", "W4")];
    for (i, (wire, fixed, point, _)) in cases.into_iter().enumerate() {
        let (id, y) = (10 + i as u64, 20.0 + 20.0 * i as f32);
        prj.pages[0].wires.push(Wire { id, a: p(20.0, y), b: p(60.0, y), number: wire.into(), number_fixed: fixed, ..Default::default() });
        prj.pages[0].conn_defs.push(ConnDef { id: 20 + i as u64, pos: p(40.0, y), number: point.into(), ..Default::default() });
    }
    prj.revisions.push(Revision { name: "A".into(), pages: Snapshot(std::sync::Arc::new(prj.pages.clone())), ..Default::default() });
    let (read, _) = read_project(prj.to_json().as_bytes()).unwrap();
    let want = cases.map(|c| c.3);
    for page in [&read.pages[0], &read.revisions[0].pages.0[0]] {
        assert_eq!(page.conn_defs.iter().filter(|c| !c.hidden).map(|c| c.number.as_str()).collect::<Vec<_>>(), want);
    }
    let open = crate::netlist::Netlist::build(&read, false);
    let shown = crate::wirenum::wire_numbers(&read, &open, None);
    assert_eq!([10, 11, 12, 13].map(|id| shown[&id].as_str()), ["5", "6", "W9", "W4"]);
    // A bound point is read before its wire and stays as it is.
    let mut bound = read.clone();
    bound.pages[0].conn_defs[0].number = "W7".into();
    let (again, _) = read_project(bound.to_json().as_bytes()).unwrap();
    assert_eq!(again.pages[0].conn_defs[0].number, "W7");
}

/// A file names its format by number (`11`, `20261218`) or as a text (`"2026.12.18"`).
#[test]
fn reads_a_format_named_by_number_or_by_date() {
    let prj = demo_project();
    let text = prj.to_json();
    let stored = format!("\"format\": {},", prj.file_format().number());
    let named = |f: &str| text.replacen(&stored, &format!("\"format\": {f},"), 1);
    assert_eq!(convert(&named(&NEWEST_FORMAT.number().to_string())).unwrap().1.from, NEWEST_FORMAT);
    assert_eq!(convert(&named(&format!("\"{NEWEST_FORMAT}\""))).unwrap().1.from, NEWEST_FORMAT);
    assert_eq!(file_format(named("\"10\"").as_bytes()), FileFormat::counted(10));
    // A text that names no format is not taken for format 0.
    let err = convert(&named("\"soon\"")).unwrap_err();
    assert!(err.contains("Not a valid project file"), "{err}");
    assert!(refuse_newer_file(named("\"soon\"").as_bytes()).is_err());
}

#[test]
fn a_newer_dated_format_is_refused_and_names_its_release() {
    let dated = FileFormat::dated(2099, 1, 15);
    assert!(dated > NEWEST_FORMAT);
    let prj = demo_project();
    let text = prj.to_json().replacen(&format!("\"format\": {},", prj.file_format().number()), "\"format\": 20990115,", 1);
    let err = convert(&text).unwrap_err();
    assert!(err.contains("newer version") && err.contains("file format 2099.01.15") && err.contains("release of 2099.01.15"), "{err}");
    assert_eq!(file_format(text.as_bytes()), dated);
    assert!(refuse_newer_file(text.as_bytes()).is_err());
    assert!(refuse_newer_file(prj.to_json().replacen(&format!("\"format\": {},", prj.file_format().number()), "\"format\": \"2099.01.15\",", 1).as_bytes()).is_err());
    // A build whose newest format is dated opens every counted one and refuses a later date.
    let newest = FileFormat::dated(2027, 1, 15);
    assert!(refuse_newer_than(FileFormat::counted(11), newest).is_ok() && refuse_newer_than(newest, newest).is_ok());
    let err = refuse_newer_than(FileFormat::dated(2027, 1, 16), newest).unwrap_err();
    assert!(err.contains("up to 2027.01.15") && err.contains("release of 2027.01.16"), "{err}");
    let err = refuse_newer_than(FileFormat::counted(11), FileFormat::counted(10)).unwrap_err();
    assert!(err.contains("file format 11") && !err.contains("release of"), "{err}");
}

#[test]
fn the_backup_of_a_dated_format_is_named_by_its_date() {
    let dir = std::env::temp_dir().join(format!("oec-dated-backup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plant.oec");
    assert_eq!(backup_path(&file, FileFormat::dated(2026, 12, 18), b"x").file_name().unwrap(), "plant.oec.format2026.12.18.bak");
    assert_eq!(backup_path(&file, FileFormat::counted(11), b"x").file_name().unwrap(), "plant.oec.format11.bak");
    std::fs::write(dir.join("plant.oec.format2026.12.18.bak"), b"other").unwrap();
    assert_eq!(backup_path(&file, FileFormat::dated(2026, 12, 18), b"x").file_name().unwrap(), "plant.oec.format2026.12.18.1.bak");
    std::fs::remove_dir_all(&dir).unwrap();
}
