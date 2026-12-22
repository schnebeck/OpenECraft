use super::*;
use crate::sample::demo_project;

fn setup() -> (Project, Analysis) {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    (prj, an)
}

#[test]
fn field_codes_are_unique_and_found_by_alias() {
    for (i, f) in Field::ALL.iter().enumerate() {
        assert!(Field::ALL[..i].iter().all(|o| o.code() != f.code()));
        assert_eq!(Field::from_code(f.code()), Some(*f));
        assert_eq!(column_field(f.code(), &BTreeMap::new()), Some(*f));
    }
    let none = BTreeMap::new();
    assert_eq!(column_field("Material", &none), Some(Field::PartNumber));
    assert_eq!(column_field("Lager-Bestand", &none), Some(Field::Stock));
    assert_eq!(column_field("Part No.", &none), Some(Field::PartNumber));
    let mapping = BTreeMap::from([("erp_number".to_string(), "Matnr".to_string())]);
    assert_eq!(column_field("MATNR", &mapping), Some(Field::ErpNumber));
}

#[test]
fn numbers_of_other_systems() {
    assert_eq!(number("12,5"), Some(12.5));
    assert_eq!(number("1.234,5"), Some(1234.5));
    assert_eq!(number("1,234.5"), Some(1234.5));
    assert_eq!(number("3 pcs"), Some(3.0));
    assert_eq!(number("abc"), None);
    assert_eq!(fmt_number(2.50), "2.5");
    assert_eq!(fmt_number(3.0), "3");
}

#[test]
fn pdm_documents_and_project() {
    let (mut prj, an) = setup();
    let c = connector("pdm").unwrap();
    let page = prj.pages[0].id;
    let mut v: Value = serde_json::from_str(&(c.export)(&prj, &an)).unwrap();
    v["project"]["document_number"] = "DOC-100".into();
    v["documents"][0]["state"] = "Released".into();
    let p = import(&prj, &an, c, &v.to_string(), &BTreeMap::new()).unwrap();
    assert_eq!(p.changes.len(), 2, "{:?}", p.changes);
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(prj.integration.project.number, "DOC-100");
    assert_eq!(prj.integration.page_links[&page].state, "Released");
}

/// Pages `=A1/1` and `=A2/1` and a page `5` without structure.
fn shared_names() -> Project {
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    for (function, name) in [("A1", "1"), ("A2", "1"), ("", "5")] {
        let id = prj.new_id();
        let mut pg = crate::model::Page::new(id, name, "", crate::model::PageKind::Schematic);
        pg.function = function.into();
        prj.pages.push(pg);
    }
    prj
}

#[test]
fn pdm_links_belong_to_the_page_id() {
    let mut prj = shared_names();
    let an = Analysis::build(&prj);
    let c = connector("pdm").unwrap();
    let mut v: Value = serde_json::from_str(&(c.export)(&prj, &an)).unwrap();
    let names: Vec<&str> = v["documents"].as_array().unwrap().iter().map(|d| d["document"].as_str().unwrap()).collect();
    assert_eq!(names, ["=A1/1", "=A2/1", "5"], "the exchange file names pages by their full name");
    v["documents"][1]["document_number"] = "DOC-A2".into();
    let p = import(&prj, &an, c, &v.to_string(), &BTreeMap::new()).unwrap();
    assert_eq!(p.changes.len(), 1, "{:?}", p.changes);
    apply(&mut prj, &an, c, &p.changes, false, "");
    let a2 = prj.pages[1].id;
    assert_eq!((prj.integration.page_links.len(), prj.integration.page_links[&a2].number.as_str()), (1, "DOC-A2"));
    // The link stays with the page when its structure changes.
    prj.pages[1].function = "A3".into();
    let again: Value = serde_json::from_str(&(c.export)(&prj, &Analysis::build(&prj))).unwrap();
    assert_eq!(again["documents"][1]["document"], "=A3/1");
    assert_eq!(again["documents"][1]["document_number"], "DOC-A2");
    // A bare name two pages share matches no page.
    let shared = r#"{"documents": [{"document": "1", "document_number": "DOC-X"}]}"#;
    let p = import(&prj, &an, c, shared, &BTreeMap::new()).unwrap();
    assert!(p.changes.is_empty() && p.unmatched == ["1"], "{p:?}");
    assert_eq!(prj.file_format(), crate::model::FORMAT, "older versions would lose the links");
    // Links of deleted pages are not kept.
    prj.pages.remove(1);

    export(&mut prj, &an, c, "");
    assert!(prj.integration.page_links.is_empty());
}

#[test]
fn imports_find_pages_moved_since_the_export() {
    let mut prj = shared_names();
    let an = Analysis::build(&prj);
    let c = connector("pdm").unwrap();
    let mut v: Value = serde_json::from_str(&export(&mut prj, &an, c, "")).unwrap();
    // The PDM system answers with the names of the export; =A2/1 is =A3/1 now.
    prj.pages[1].function = "A3".into();
    v["documents"][1]["document_number"] = "DOC-A2".into();
    let p = import(&prj, &an, c, &v.to_string(), &BTreeMap::new()).unwrap();
    assert!(p.unmatched.is_empty(), "{p:?}");
    assert_eq!(p.changes.iter().map(|ch| (ch.key.as_str(), ch.new.as_str())).collect::<Vec<_>>(), [("=A3/1", "DOC-A2")]);
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(prj.integration.page_links[&prj.pages[1].id].number, "DOC-A2");
}

#[test]
fn imports_find_renamed_pages_by_their_document_number() {
    let mut prj = shared_names();
    let an = Analysis::build(&prj);
    let c = connector("pdm").unwrap();
    // No export before: the PDM system gives =A2/1 its number.
    let first = r#"{"documents": [{"document": "=A2/1", "document_number": "DOC-A2"}]}"#;
    let p = import(&prj, &an, c, first, &BTreeMap::new()).unwrap();
    apply(&mut prj, &an, c, &p.changes, false, "");
    let a2 = prj.pages[1].id;
    assert_eq!(prj.foreign_keys.object("pdm", "DOC-A2"), Some(a2), "the number is remembered");
    // Renamed since; the PDM system still names the old page but its number.
    prj.pages[1].function = "A3".into();
    let an = Analysis::build(&prj);
    let later = r#"{"documents": [{"document": "=A2/1", "document_number": "DOC-A2", "state": "Released"}]}"#;
    let p = import(&prj, &an, c, later, &BTreeMap::new()).unwrap();
    assert!(p.unmatched.is_empty(), "{p:?}");
    assert_eq!(p.changes.iter().map(|ch| (ch.key.as_str(), ch.new.as_str())).collect::<Vec<_>>(), [("=A3/1", "Released")]);
    // As rows of a proposal: one row per page, unknown documents as rows that match nothing.
    let unknown = r#"{"documents": [{"document": "=A2/1", "document_number": "DOC-A2", "state": "Released"}, {"document": "=A9/1", "state": "Released"}]}"#;
    let rows = proposal(c, &import(&prj, &an, c, unknown, &BTreeMap::new()).unwrap()).rows;
    assert_eq!(rows.iter().map(|r| (r.kind, r.key.as_str(), r.action, r.changes.len())).collect::<Vec<_>>(), [(Kind::Document, "=A3/1", Action::Change, 1), (Kind::Document, "=A9/1", Action::Ambiguous, 0)]);
    // An export remembers the numbers of all pages too.
    prj.integration.page_link_mut(&prj.pages[2].clone(), &prj.pages.clone()).number = "DOC-5".into();
    export(&mut prj, &an, c, "");
    assert_eq!(prj.foreign_keys.object("pdm", "DOC-5"), Some(prj.pages[2].id));
}

#[test]
fn links_of_older_files_belong_to_the_one_page_with_their_name() {
    let mut v: Value = serde_json::from_str(&shared_names().to_json()).unwrap();
    v["integration"]["documents"] = serde_json::json!({
        "5": {"number": "DOC-5"},
        "1": {"number": "DOC-1"},
        "9": {"number": "DOC-9"}
    });
    let text = v.to_string();
    let mut prj = Project::from_json(&text).unwrap();
    // Opening the file changes nothing: the one page named 5 shows its link.
    assert!(prj.integration.page_links.is_empty() && prj.integration.documents.len() == 3);

    let an = Analysis::build(&prj);
    let c = connector("pdm").unwrap();
    assert_eq!(current(&prj, &an, Target::Document, "5", Field::DocumentNumber).as_deref(), Some("DOC-5"));
    assert_eq!(current(&prj, &an, Target::Document, "=A1/1", Field::DocumentNumber).as_deref(), Some(""));
    let messages: Vec<String> = problems(&prj).iter().map(|i| i.message()).collect();
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("names several pages: =A1/1, =A2/1")), "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("of page 9 names no page")), "{messages:?}");
    // An import moves the link to the page id.
    let file = r#"{"documents": [{"document": "5", "revision": "B"}]}"#;
    let p = import(&prj, &an, c, file, &BTreeMap::new()).unwrap();
    apply(&mut prj, &an, c, &p.changes, false, "");
    let five = prj.pages[2].id;
    assert_eq!((prj.integration.page_links[&five].number.as_str(), prj.integration.page_links[&five].revision.as_str()), ("DOC-5", "B"));
    assert_eq!(prj.integration.documents.keys().map(String::as_str).collect::<Vec<_>>(), ["1", "9"]);
    // Pages renamed since: the older links follow the names, no second link appears.
    prj.pages[0].name = "9".into();
    assert!(problems(&prj).is_empty(), "{:?}", problems(&prj).iter().map(|i| i.message()).collect::<Vec<_>>());
    assert_eq!(current(&prj, &an, Target::Document, "=A2/1", Field::DocumentNumber).as_deref(), Some("DOC-1"));
    assert_eq!(current(&prj, &an, Target::Document, "=A1/9", Field::DocumentNumber).as_deref(), Some("DOC-9"));
    // A page with a link by id keeps it; an older link by its name is reported.
    prj.integration.documents.insert("5".into(), DocLink { number: "OLD".into(), ..Default::default() });
    assert_eq!(current(&prj, &an, Target::Document, "5", Field::DocumentNumber).as_deref(), Some("DOC-5"));
    assert!(problems(&prj).iter().any(|i| i.message().contains("Page 5 has two PDM document links")));
}

#[test]
fn ecad_assigns_parts_to_devices() {
    let (mut prj, an) = setup();
    let c = connector("ecad").unwrap();
    let tag = prj.devices.keys().next().unwrap().clone();
    let text = format!("refdes;part;description\n{tag};GEN.NEW-PART;From PCB\n");
    let p = import(&prj, &an, c, &text, &BTreeMap::new()).unwrap();
    assert_eq!(p.changes.len(), 2);
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(prj.devices[&tag].parts[0].number, "GEN.NEW-PART");
    assert_eq!(prj.devices[&tag].description, "From PCB");
}

#[test]
fn mcad_moves_devices() {
    let (mut prj, an) = setup();
    let c = connector("mcad").unwrap();
    let text = (c.export)(&prj, &an);
    let rows = openecraft_parts::parse_csv(&text);
    let (tag, x) = (rows[1][1].clone(), number(&rows[1][4]).unwrap());
    let moved = format!("tag;x\n{tag};{}\n", x + 25.0);
    let p = import(&prj, &an, c, &moved, &BTreeMap::new()).unwrap();
    assert_eq!(p.changes.len(), 1);
    apply(&mut prj, &an, c, &p.changes, false, "");
    let (e, i) = placement(&prj, &tag).unwrap();
    assert_eq!(prj.layout.enclosures[e].items[i].x, x + 25.0);
}

#[test]
fn wiring_machine_feedback_sets_wiring_marks() {
    let (mut prj, an) = setup();
    assert!(!an.wiring.is_empty());
    let c = connector("wiring_machine").unwrap();
    let text = (c.export)(&prj, &an);
    assert!(text.lines().count() == an.wiring.len() + 1);
    let (a, b) = (an.wiring[0].from.clone(), an.wiring[1].from.clone());
    let (a_to, b_to) = (an.wiring[0].to.clone(), an.wiring[1].to.clone());
    let feedback = format!("from;to;result;comment\n{a};{a_to};OK;\n{b};{b_to};NOK;Crimp height\n");
    let p = import(&prj, &an, c, &feedback, &BTreeMap::new()).unwrap();
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(wiring::status(&prj, &an.wiring[0]), wiring::Status::Done);
    assert_eq!(wiring::status(&prj, &an.wiring[1]), wiring::Status::Problem);
    assert_eq!(wiring::mark_of(&prj, &an.wiring[1]).unwrap().note, "Crimp height");
}

#[test]
fn exchange_file_is_read_by_the_connectors() {
    let (prj, an) = setup();
    let text = exchange(&prj, &an);
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["format"], "openecraft.exchange/1");
    for c in CONNECTORS {
        let p = import(&prj, &an, c, &text, &BTreeMap::new()).unwrap();
        assert!(p.changes.is_empty(), "{}: {:?}", c.id, p.changes);
    }
}

#[test]
fn bad_files_are_reported() {
    let (prj, an) = setup();
    let c = connector("erp").unwrap();
    assert!(import(&prj, &an, c, "foo;bar\n1;2\n", &BTreeMap::new()).is_err());
    assert!(import(&prj, &an, c, "{ nope", &BTreeMap::new()).is_err());
}

#[test]
fn integration_data_survives_saving() {
    let (mut prj, an) = setup();
    let c = connector("erp").unwrap();
    export(&mut prj, &an, c, "2026-10-24");
    prj.integration.profiles.push(Profile { name: "SAP".into(), connector: "erp".into(), mapping: BTreeMap::from([("erp_number".into(), "MATNR".into())]) });
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.integration, prj.integration);
    assert!(Project::default().integration.is_empty());
}

#[test]
fn a_connector_names_its_file_after_the_project_with_its_dots() {
    let erp = CONNECTORS.iter().find(|c| c.id == "erp").unwrap();
    assert_eq!(erp.file_name("Plant 1.2"), "Plant 1.2_erp.csv");
}

/// The demo project with an ID, so that its objects have GUIDs in exchange files.
fn with_id() -> (Project, Analysis) {
    let (mut prj, _) = setup();
    prj.renew_id();
    let an = Analysis::build(&prj);
    (prj, an)
}

#[test]
fn exchange_files_carry_the_guids_of_devices_placements_and_pages() {
    let (prj, an) = with_id();
    let tag = prj.devices.keys().next().unwrap().clone();
    let guid = prj.guid(prj.device_id(&tag).unwrap());
    let ecad: Value = serde_json::from_str(&(connector("ecad").unwrap().export)(&prj, &an)).unwrap();
    let component = ecad["components"].as_array().unwrap().iter().find(|c| c["tag"] == tag.as_str()).unwrap();
    assert_eq!(component["guid"], guid.as_str());
    let pdm: Value = serde_json::from_str(&(connector("pdm").unwrap().export)(&prj, &an)).unwrap();
    assert_eq!(pdm["documents"][0]["guid"], prj.guid(prj.pages[0].id).as_str());
    let mcad = openecraft_parts::parse_csv(&(connector("mcad").unwrap().export)(&prj, &an));
    assert_eq!(mcad[0].last().map(String::as_str), Some("guid"));
    let placed = &mcad[1][1];
    assert_eq!(mcad[1].last().unwrap(), &prj.guid(prj.device_id(placed).unwrap()));
    // A project without an ID writes none: the GUIDs of all such projects would be alike.
    let (old, an) = setup();
    assert!(old.info.id.is_empty());
    let ecad: Value = serde_json::from_str(&(connector("ecad").unwrap().export)(&old, &an)).unwrap();
    assert!(ecad["components"].as_array().unwrap().iter().all(|c| c["guid"] == ""));
}

#[test]
fn ecad_finds_devices_renamed_since_the_export_by_their_guid() {
    let (mut prj, an) = with_id();
    let c = connector("ecad").unwrap();
    let tag = prj.devices.keys().next().unwrap().clone();
    let mut v: Value = serde_json::from_str(&export(&mut prj, &an, c, "")).unwrap();
    openecraft_core::ops::rename_device(&mut prj, &tag, "-RENAMED1");
    let an = Analysis::build(&prj);
    // The ECAD system answers with the tag of the export.
    let component = v["components"].as_array_mut().unwrap().iter_mut().find(|c| c["tag"] == tag.as_str()).unwrap();
    component["description"] = "From PCB".into();
    let p = import(&prj, &an, c, &v.to_string(), &BTreeMap::new()).unwrap();
    assert!(p.unmatched.is_empty(), "{p:?}");
    assert_eq!(p.changes.iter().map(|ch| (ch.key.as_str(), ch.field, ch.new.as_str())).collect::<Vec<_>>(), [("-RENAMED1", Field::Description, "From PCB")]);
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(prj.devices["-RENAMED1"].description, "From PCB");
}

#[test]
fn mcad_moves_devices_renamed_since_the_export() {
    let (mut prj, an) = with_id();
    let c = connector("mcad").unwrap();
    let rows = openecraft_parts::parse_csv(&export(&mut prj, &an, c, ""));
    let (tag, x, guid) = (rows[1][1].clone(), number(&rows[1][4]).unwrap(), rows[1].last().unwrap().clone());
    openecraft_core::ops::rename_device(&mut prj, &tag, "-RENAMED2");
    let an = Analysis::build(&prj);
    let moved = format!("tag;x;guid\n{tag};{};{guid}\n", x + 25.0);
    let p = import(&prj, &an, c, &moved, &BTreeMap::new()).unwrap();
    assert_eq!(p.changes.iter().map(|ch| ch.key.as_str()).collect::<Vec<_>>(), ["-RENAMED2"], "{p:?}");
    apply(&mut prj, &an, c, &p.changes, false, "");
    let (e, i) = placement(&prj, "-RENAMED2").unwrap();
    assert_eq!(prj.layout.enclosures[e].items[i].x, x + 25.0);
}

#[test]
fn pdm_finds_pages_renamed_since_the_export_by_their_guid() {
    let mut prj = shared_names();
    prj.renew_id();
    let an = Analysis::build(&prj);
    let c = connector("pdm").unwrap();
    // No export before and no document number: only the GUID names the page.
    let guid = prj.guid(prj.pages[1].id);
    prj.pages[1].function = "A3".into();
    let file = format!(r#"{{"documents": [{{"document": "=A2/1", "guid": "{guid}", "state": "Released"}}]}}"#);
    let p = import(&prj, &an, c, &file, &BTreeMap::new()).unwrap();
    assert!(p.unmatched.is_empty(), "{p:?}");
    assert_eq!(p.changes.iter().map(|ch| (ch.key.as_str(), ch.new.as_str())).collect::<Vec<_>>(), [("=A3/1", "Released")]);
    apply(&mut prj, &an, c, &p.changes, false, "");
    assert_eq!(prj.integration.page_links[&prj.pages[1].id].state, "Released");
}

#[test]
fn guids_of_another_project_or_of_deleted_objects_fall_back_to_the_tag() {
    let (prj, an) = with_id();
    let c = connector("ecad").unwrap();
    let tag = prj.devices.keys().next().unwrap().clone();
    let (other, _) = with_id();
    let foreign = other.guid(prj.device_id(&tag).unwrap());
    let deleted = prj.guid(prj.peek_id().0);
    for guid in [foreign, deleted] {
        let file = format!("tag;description;guid\n{tag};Other;{guid}\n");
        let p = import(&prj, &an, c, &file, &BTreeMap::new()).unwrap();
        assert_eq!(p.changes.iter().map(|ch| ch.key.as_str()).collect::<Vec<_>>(), [tag.as_str()], "{p:?}");
    }
}
