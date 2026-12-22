use super::*;
use openecraft_parts::{Exit, FnKind};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter};

const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<manifest version="2.0">
 <packages>
  <package type="part" key="SIE.LOGO" name="SIE.LOGO">
   <items>
    <item type="partxml" name="part" locator="SIE.LOGO.part.xml"/>
    <item type="macro" name="graphicmacro" locator="Siemens\LOGO\LOGO_3D.ema"/>
    <item type="picture" name="picturefile" locator="Siemens\LOGO!\logo.png"/>
    <item type="partxml" name="connectionpoints" locator="SIE.LOGO.connectionpoints.xml"/>
   </items>
  </package>
  <package type="construction" key="SIE.LOGO_71.5x90" name="SIE.LOGO_71.5x90">
   <items>
    <item type="partxml" name="construction" locator="SIE.LOGO_71.5x90.construction.xml"/>
   </items>
  </package>
 </packages>
</manifest>"#;

const PART: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<partsmanagement>
 <part P_ARTICLE_PARTNR="SIE.LOGO" P_ARTICLE_TYPENR="6ED1052-1CC08-0BA3" P_ARTICLE_MANUFACTURER="SIE"
       P_ARTICLE_DESCR1="??_??@{{LOGO! 24 CE}};//??_??@LOGO! 24 CE;" P_ARTICLE_HEIGHT="90" P_ARTICLE_WIDTH="71.5" P_ARTICLE_DEPTH="58"
       P_ARTICLE_MOUNTINGSITE="0" P_ARTICLE_PRODUCTTOPGROUP="1" P_ARTICLE_PRODUCTGROUP="26" P_ARTICLE_PRODUCTSUBGROUP="1"
       P_ARTICLE_SPACING_ABOVE="50" P_ARTICLE_IDENTCODE="4034106036768" P_ARTICLE_IDENTTYPE="GTIN"
       P_ARTICLE_EXTERNAL_DOCUMENT_1="https://example.com/datasheet&#10;en_US@en@@datasheet;"
       P_ARTICLE_REF_CONSTRUCTION_NAME="SIE.LOGO_71.5x90" P_ARTICLE_REF_TERMINAL_NAME="SIE.LOGO.cp">
  <constructionPosition offsetx="0" offsety="-4" pos="1"/>
  <variant P_ARTICLE_VARIANT="1" P_ARTICLE_VOLTAGE="24 V" P_ARTICLE_POWERDISSIPATION="1.32 W">
   <functiontemplate functiondefcategory="301" functiondefgroup="1" functiondefid="1" pos="1"/>
   <functiontemplate connectionDesignation="1" connectiondescription="L+" functiondefcategory="300" functiondefgroup="2" functiondefid="5" pos="2" terminalNr="X10"/>
   <functiontemplate connectionDesignation="3" connectiondescription="I1" functiondefcategory="300" functiondefgroup="1" functiondefid="6" pos="3" terminalNr="X10"/>
   <functiontemplate connectionDesignation="5" connectiondescription="I3" functiondefcategory="300" functiondefgroup="1" functiondefid="2" pos="4" terminalNr="X10"/>
   <functiontemplate connectionDesignation="1" connectiondescription="Q1" functiondefcategory="300" functiondefgroup="1" functiondefid="3" pos="5" terminalNr="X11"/>
   <functiontemplate connectionDesignation="FE" functiondefcategory="300" functiondefgroup="2" functiondefid="4" pos="6"/>
  </variant>
 </part>
</partsmanagement>"#;

const POINTS: &str = r#"<partsmanagement>
 <terminal P_PART_TERMINAL_NAME="SIE.LOGO.cp">
  <terminalPosition devicetag="X10" name="1" xdir="0" xpos="10.35" ydir="1" ypos="85.47" zdir="0" zpos="14.9"/>
  <terminalPosition devicetag="X11" name="1" xdir="0" xpos="10.35" ydir="-1" ypos="4.53" zdir="0" zpos="14.9"/>
  <terminalPosition name="FE" xdir="-1" xpos="0" ydir="0" ypos="23.5" zdir="0" zpos="35"/>
 </terminal>
</partsmanagement>"#;

const CONSTRUCTION: &str = r#"<partsmanagement>
 <construction P_PART_CONSTRUCTION_NAME="SIE.LOGO_71.5x90">
  <drillingPosition dimension1="3.3" type="1" xpos="35.8" ypos="0"/>
  <drillingPosition dimension1="3.3" type="1" xpos="35.8" ypos="98"/>
 </construction>
</partsmanagement>"#;

/// A 7-Zip archive with these files.
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    for (name, data) in files {
        w.push_archive_entry(ArchiveEntry::new_file(name), Some(*data)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn logo() -> Vec<u8> {
    archive(&[
        ("manifest.xml", MANIFEST.as_bytes()),
        ("items/partxml/SIE.LOGO.part.xml", PART.as_bytes()),
        ("items/partxml/SIE.LOGO.connectionpoints.xml", POINTS.as_bytes()),
        ("items/partxml/SIE.LOGO_71.5x90.construction.xml", CONSTRUCTION.as_bytes()),
        ("items/partxml/SIE.manufacturer.xml", b"<partsmanagement><manufacturer P_MANUFACTURER_SHORTNAME=\"SIE\"/></partsmanagement>"),
        ("items/macro/Siemens/LOGO/LOGO_3D.ema", b"<EplanPxfRoot/>"),
        ("items/picture/Siemens/LOGO!/logo.png", b"PNG"),
    ])
}

#[test]
fn the_part_of_an_edz_file_is_read_with_its_data() {
    let bytes = logo();
    assert!(is_edz(&bytes) && !is_edz(b"Number;Description"));
    let edz = read(&bytes).unwrap();
    assert_eq!(edz.parts.len(), 1);
    let p = &edz.parts[0];
    assert_eq!((p.number.as_str(), p.type_number.as_str(), p.description.as_str()), ("SIE.LOGO", "6ED1052-1CC08-0BA3", "LOGO! 24 CE"), "the language neutral text without braces");
    assert_eq!((p.width, p.height, p.depth), (71.5, 90.0, 58.0));
    assert_eq!(p.voltage, "24 V");
    assert!(p.mounting.is_empty(), "mounting site 0 is none");
    assert_eq!(p.datasheet, "https://example.com/datasheet");
    assert_eq!(p.tech_value("GTIN"), Some("4034106036768"));
    assert_eq!(p.mounting_data.power_loss, 1.32);
    assert_eq!(p.mounting_data.clearance_top, 50.0);
    // Function templates: the PLC box has no connection point.
    let f: Vec<(FnKind, &str, &str)> = p.functions.iter().map(|f| (f.kind, f.pins.as_str(), f.description.as_str())).collect();
    assert_eq!(
        f,
        [
            (FnKind::Generic, "X10.1", "L+"),
            (FnKind::PlcInput, "X10.3", "I1"),
            (FnKind::PlcInput, "X10.5", "I3"),
            (FnKind::PlcOutput, "X11.1", "Q1"),
            (FnKind::Generic, "FE", ""),
        ]
    );
    // Connection points in the front view: y down from the upper edge.
    let cp: Vec<(&str, [f32; 3], Exit)> = p.connection_points.iter().map(|c| (c.pin.as_str(), c.pos, c.exit)).collect();
    assert_eq!(cp.len(), 3);
    assert_eq!(cp[0].0, "X10.1");
    assert!((cp[0].1[1] - 4.53).abs() < 1e-3 && cp[0].2 == Exit::Up);
    assert!((cp[1].1[1] - 85.47).abs() < 1e-3 && cp[1].2 == Exit::Down);
    assert_eq!((cp[2].0, cp[2].2), ("FE", Exit::Left));
    // Holes of the drilling pattern, moved by its offset: 4 mm below and above the part.
    assert_eq!(p.mounting_data.holes, vec![[35.8, 94.0], [35.8, -4.0]]);
    assert_eq!(p.mounting_data.hole_thread, "Ø3.3");
    // Picture and macro belong to the part; the parts XML files are not attached.
    let files: Vec<(&str, &str, AttachmentKind)> = edz.files.iter().map(|f| (f.part.as_str(), f.name.as_str(), f.kind)).collect();
    assert_eq!(files, [("SIE.LOGO", "LOGO_3D.ema", AttachmentKind::Other), ("SIE.LOGO", "logo.png", AttachmentKind::Image)]);
    assert_eq!(edz.files[1].data, b"PNG");
}

#[test]
fn the_3d_macro_gives_the_model() {
    assert!(read(&logo()).unwrap().parts[0].model_3d.is_none(), "a macro without bodies");
    // A device body from -10/-5/-36 to 61.5/85/8 (front bezel in front of z = 0).
    let stream = "#,1,1{20,2,16,1>{}{}9,4,-10/-5/-36,61.5/-5/-36,61.5/85/8,-10/85/8,0,1,84,2,16842751,*,2,0,3,1,4,2,5,0,3,2,5,3,6,2,0,0,0,0,0,0,0,0,0,0,0,0,0}";
    let ema = format!(r#"<EplanPxfRoot><MacroVariant MacroFuncType="10" VariantId="0"><O161 A1="161/1"><Stream Id="62491">{stream}</Stream></O161><O180 A1="180/2" R9="161/1" A2482="0/0/0" A2483="1/0/0" A2484="0/1/0"/></MacroVariant></EplanPxfRoot>"#);
    let bytes = archive(&[
        ("manifest.xml", MANIFEST.as_bytes()),
        ("items/partxml/SIE.LOGO.part.xml", PART.as_bytes()),
        ("items/macro/Siemens/LOGO/LOGO_3D.ema", ema.as_bytes()),
    ]);
    let mesh = read(&bytes).unwrap().parts.remove(0).model_3d.unwrap();
    // As it is (x across the front, y up, z towards the front), at the origin.
    assert_eq!(mesh.size(), [71.5, 90.0, 44.0]);
    assert_eq!(mesh.vertices[2], [71.5, 90.0, 44.0]);
    // A macro whose body is in a form not read says so.
    let ema = ema.replace(stream, "#,1,1{19,8,16,1>{}{}0}");
    let bytes = archive(&[("manifest.xml", MANIFEST.as_bytes()), ("items/partxml/SIE.LOGO.part.xml", PART.as_bytes()), ("items/macro/Siemens/LOGO/LOGO_3D.ema", ema.as_bytes())]);
    let p = read(&bytes).unwrap().parts.remove(0);
    assert!(p.model_3d.is_none());
    assert!(p.eplan_variants.iter().any(|v| v["error"] == crate::layout::unread(1)), "{:?}", p.eplan_variants);
}

#[test]
fn without_manifest_the_files_belong_to_the_only_part() {
    let bytes = archive(&[("items/partxml/p.part.xml", PART.as_bytes()), ("items/picture/x/logo.png", b"PNG")]);
    let edz = read(&bytes).unwrap();
    assert_eq!(edz.files.len(), 1);
    assert_eq!((edz.files[0].part.as_str(), edz.files[0].kind), ("SIE.LOGO", AttachmentKind::Image));
    assert!(edz.parts[0].connection_points.is_empty(), "the connection point file is missing");
}

#[test]
fn an_edz_file_gives_the_required_accessories_and_the_variants_of_its_parts() {
    let part = r#"<partsmanagement>
 <part P_ARTICLE_PARTNR="SIE.3RT2015" P_ARTICLE_DESCR1="Contactor" P_ARTICLE_MANUFACTURER="SIE">
  <variant P_ARTICLE_VARIANT="1" P_ARTICLE_VOLTAGE="24 V DC">
   <accessoryposition partnr="SIE.3RT2916-1BB00" necessary="1" pos="1"/>
   <accessoryposition partnr="SIE.3RH2911-1HA11" necessary="0" pos="2"/>
  </variant>
  <variant P_ARTICLE_VARIANT="2" P_ARTICLE_VOLTAGE="230 V AC"/>
 </part>
</partsmanagement>"#;
    let lists = r#"<partsmanagement><accessorylist P_PART_ACCESSORYLIST_NAME="SIE.SET" P_ARTICLEACCESSORYLIST_INSERT_COMPLETE="1"><accessorylistposition partnr="SIE.CLIP" pos="1"/></accessorylist></partsmanagement>"#;
    let with_list = part.replace(r#"necessary="0" pos="2"/>"#, r#"necessary="0" pos="2"/><accessoryposition partnr="SIE.SET" necessary="1" pos="3"/>"#);
    let edz = read(&archive(&[("items/partxml/p.part.xml", with_list.as_bytes()), ("items/partxml/lists.xml", lists.as_bytes())])).unwrap();
    let k = &edz.parts[0];
    assert_eq!(k.accessories, ["SIE.3RT2916-1BB00", "SIE.3RH2911-1HA11", "SIE.CLIP"]);
    assert_eq!(k.required_accessories, ["SIE.3RT2916-1BB00", "SIE.CLIP"], "the accessory list of another file of the archive");
    let v = &edz.parts[1];
    assert_eq!((v.number.as_str(), v.variant_of.as_str(), v.voltage.as_str(), v.description.as_str()), ("SIE.3RT2015-V2", "", "230 V AC", "Contactor"), "a whole part");
}

#[test]
fn the_files_of_a_package_belong_to_every_variant_of_its_part() {
    let manifest = r#"<manifest><packages><package type="part" key="SIE.3RT2015" name="SIE.3RT2015"><items>
        <item type="partxml" name="part" locator="SIE.3RT2015.part.xml"/>
        <item type="picture" name="picturefile" locator="SIE\3RT2015.png"/>
        </items></package></packages></manifest>"#;
    let part = r#"<partsmanagement><part P_ARTICLE_PARTNR="SIE.3RT2015" P_ARTICLE_MANUFACTURER="SIE"><variant P_ARTICLE_VARIANT="1"/><variant P_ARTICLE_VARIANT="2"/></part></partsmanagement>"#;
    let edz = read(&archive(&[("manifest.xml", manifest.as_bytes()), ("items/partxml/SIE.3RT2015.part.xml", part.as_bytes()), ("items/picture/SIE/3RT2015.png", b"PNG")])).unwrap();
    let numbers: Vec<&str> = edz.parts.iter().map(|p| p.number.as_str()).collect();
    assert_eq!(numbers, ["SIE.3RT2015", "SIE.3RT2015-V2"]);
    let owners: Vec<&str> = edz.files.iter().map(|f| f.part.as_str()).collect();
    assert_eq!(owners, ["SIE.3RT2015", "SIE.3RT2015-V2"], "the picture of the package is that of both variants");
}

#[test]
fn archives_without_parts_and_other_files_are_refused() {
    assert!(read(&archive(&[("items/picture/logo.png", b"PNG")])).is_err());
    assert!(read(b"7z\xBC\xAF\x27\x1Cbroken").is_err());
    assert!(read(b"no archive").is_err());
}

#[test]
fn import_reads_edz_and_text_files() {
    assert_eq!(import(&logo()).unwrap()[0].number, "SIE.LOGO");
    assert_eq!(import(PART.as_bytes()).unwrap()[0].number, "SIE.LOGO");
    assert_eq!(import(b"Part number;Description\nX.1;Test\n").unwrap()[0].number, "X.1");
}

#[test]
fn archives_unpacking_to_too_much_are_refused() {
    let zeros = vec![0u8; 1 << 16];
    let bytes = archive(&[("items/a.bin", &zeros), ("items/b.bin", &zeros)]);
    assert_eq!(unpack_with_limit(&bytes, 1 << 17).unwrap().len(), 2);
    assert!(unpack_with_limit(&bytes, (1 << 17) - 1).unwrap_err().contains("more than"));
}

/// Vendor archives that may not be checked in (Siemens EDZ files of issue #131): every
/// part with a schematic macro is placed with a symbol of its macro, none falls back to
/// the function templates.
#[test]
#[ignore = "requires OPENECRAFT_EDZ_DIR pointing to a folder of EDZ files"]
fn vendor_archives_place_their_parts_with_the_macro_symbol() {
    let dir = std::env::var("OPENECRAFT_EDZ_DIR").unwrap();
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("edz")) {
            continue;
        }
        for part in read(&std::fs::read(&path).unwrap()).unwrap().parts {
            let schematic = part.eplan_variants.iter().any(|v| v["function_type"] == 1 && v["symbol"]["pins"].as_array().is_some_and(|p| !p.is_empty()));
            if !schematic {
                continue;
            }
            let mut prj = openecraft_core::model::Project::default();
            let (key, pins) = openecraft_core::symlib::ema::part_symbol(&mut prj, &part, None).unwrap_or_else(|| panic!("{}: no symbol", part.number));
            assert!(key.starts_with("user:ema:"), "{}: {key}", part.number);
            assert!(!pins.is_empty(), "{}", part.number);
            checked += 1;
        }
    }
    assert!(checked > 0, "no EDZ file with a schematic macro");
}

/// The archives of issue #280 (a Schneider servo drive of EPLAN 2.8, an Omron PLC of
/// EPLAN 2.7 and a Siemens LOGO!; not part of the repository): each part gets the 3D
/// model of its macro and the front view of its mounting panel drawing, both of the
/// size of the part.
#[test]
#[ignore = "requires OPENECRAFT_ISSUE_280_DIR pointing to the folder of its EDZ files"]
fn archives_of_older_versions_give_the_model_and_the_front_view() {
    let dir = std::env::var("OPENECRAFT_ISSUE_280_DIR").unwrap();
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("edz")) {
            continue;
        }
        for part in read(&std::fs::read(&path).unwrap()).unwrap().parts {
            let size = part.model_3d.as_ref().unwrap_or_else(|| panic!("{}: no 3D model", part.number)).size();
            for (model, data) in size.into_iter().zip([part.width, part.height, part.depth]) {
                assert!((model - data).abs() < 1.0, "{}: model {size:?}", part.number);
            }
            let front = openecraft_core::symlib::front_views()(&part).unwrap_or_else(|| panic!("{}: no front view", part.number));
            assert!(front.prims.len() > 100 && (front.width, front.height) == (part.width, part.height), "{}", part.number);
            assert!(!part.eplan_variants.iter().any(|v| v["error"].is_string()), "{}", part.number);
            checked += 1;
        }
    }
    assert_eq!(checked, 3);
}

#[test]
fn an_edz_file_may_be_a_zip_archive() {
    // As ABB publishes them: the same items in a ZIP archive, with \ in the names.
    let mut zip = openecraft_core::zip::ZipWriter::new("2026-11-24");
    zip.add("manifest.xml", MANIFEST.as_bytes());
    zip.add("items\\partxml\\SIE.LOGO.part.xml", PART.as_bytes());
    zip.add("items\\picture\\Siemens\\LOGO!\\logo.png", b"PNG");
    let bytes = zip.finish();
    assert!(is_edz(&bytes) && !crate::package::is_zip(&bytes));
    let edz = read(&bytes).unwrap();
    assert_eq!(edz.parts[0].number, "SIE.LOGO");
    assert_eq!(edz.files.iter().map(|f| (f.part.as_str(), f.name.as_str())).collect::<Vec<_>>(), [("SIE.LOGO", "logo.png")]);
    // Another ZIP archive is no EDZ file.
    let mut other = openecraft_core::zip::ZipWriter::new("2026-11-24");
    other.add("CSV_article_list/bill-of-material.csv", b"1;1;Pc(s.);x;1");
    let other = other.finish();
    assert!(!is_edz(&other) && crate::package::is_zip(&other));
}

/// ABB's EDZ files of the Striebel & John ComfortLine A cabinets and distribution panels
/// (`ABB_9AAF603720.edz`, `ABB_9AAF618175.edz` of the ABB library), which may not be
/// checked in: their parts are merged into the shipped catalog by their order numbers,
/// a cabinet keeps its field grid and a distribution panel its rails.
#[test]
#[ignore = "requires OPENECRAFT_SJ_EDZ_DIR pointing to ABB's ComfortLine EDZ files"]
fn abb_comfortline_archives_merge_into_the_shipped_catalog() {
    use openecraft_core::panel::{self, fit};
    let dir = std::env::var("OPENECRAFT_SJ_EDZ_DIR").unwrap();
    let mut imported = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("edz")) {
            imported.extend(read(&std::fs::read(&path).unwrap()).unwrap().parts);
        }
    }
    // Every cabinet is an enclosure, also those the shipped catalog lacks (A13 … A54).
    assert_eq!(imported.iter().filter(|p| openecraft_parts::is_enclosure(p)).count(), 45);
    let shipped = openecraft_parts::bundled::load("striebel_john").unwrap().parts;
    let merged = openecraft_parts::merge::merge_imported(imported, &shipped);
    assert!(merged.merged >= 49, "{}", merged.merged);
    assert_eq!(merged.number_of("ABB.2CPX054002R9999"), "SJ.2CPX054002R9999");
    let mut parts = shipped.clone();
    for p in merged.parts {
        openecraft_parts::upsert(&mut parts, p);
    }
    let fv17 = parts.iter().find(|p| p.number == "SJ.2CPX054002R9999").unwrap().clone();
    assert!(fv17.model_3d.is_some() && fv17.tech_value("GTIN").is_some());
    let mut prj = openecraft_core::model::Project { parts, ..Default::default() };
    let e = panel::new_enclosure(&mut prj, "SJ.2CPX052032R9999", "+Z1");
    prj.layout.enclosures.push(e);
    assert_eq!(fit::field_grid(&prj, &prj.layout.enclosures[0]), Some((3, 7, 250.0, 150.0)));
    let places = fit::places(&prj, 0, &fv17);
    assert_eq!(places.len(), 3);
    let id = fit::put(&mut prj, &openecraft_parts::PartsDb::default(), 0, &fv17.number, &places[1], openecraft_core::geom::p(0.0, 0.0)).unwrap();
    let rails: Vec<f32> = prj.layout.enclosures[0].items.iter().filter(|i| i.mounted_on == id).map(|i| i.center().y).collect();
    assert_eq!(rails, [150.0, 275.0, 400.0, 525.0, 650.0, 775.0, 900.0]);
}

const FESTO_MANIFEST: &str = r#"<manifest version="2.0"><packages>
 <package type="part" key="FES.8143163" name="FES.8143163"><items>
  <item type="partxml" name="part" locator="FES.8143163.part.xml"/>
  <item type="macro" name="groupsymbolmacro" locator="Festo\CMMT-AS-C2-3A-MP-S1.ems"/>
 </items></package>
</packages></manifest>"#;

const FESTO_PART: &str = r#"<partsmanagement><part P_ARTICLE_PARTNR="FES.8143163" P_ARTICLE_TYPENR="CMMT-AS-C2-3A-MP-S1" P_ARTICLE_MANUFACTURER="FES"
 P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\Festo\CMMT-AS-C2-3A-MP-S1.ems">
 <variant P_ARTICLE_VARIANT="1"><functiontemplate connectionDesignation="1" functiondefcategory="300" functiondefgroup="1" functiondefid="1" pos="1" terminalNr="X9A"/></variant>
</part></partsmanagement>"#;

/// A window macro saved as `.ems`, as EPLAN 2025 names those of the Data Portal.
const FESTO_MACRO: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<EplanPxfRoot Name="CMMT-AS-C2-3A-MP-S1" Type="WindowMacro" Version="2025.0.23616">
 <MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0">
  <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
   <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="1" A185="1" A194="X9A"><S61x183 A1061="1"/></O17>
  </O26></O4>
 </MacroVariant>
</EplanPxfRoot>"#;

fn festo(macro_source: &[u8]) -> Vec<u8> {
    archive(&[
        ("manifest.xml", FESTO_MANIFEST.as_bytes()),
        ("items/partxml/FES.8143163.part.xml", FESTO_PART.as_bytes()),
        ("items/macro/Festo/CMMT-AS-C2-3A-MP-S1.ems", macro_source),
    ])
}

fn part_facts(part: &Part) -> crate::report::PartFacts {
    crate::report::PartFacts::of(part, crate::report::Kind::Edz, &(Box::new(|_: &Part| None) as openecraft_core::symlib::FrontViews))
}

#[test]
fn a_window_macro_named_ems_gives_the_representations() {
    let edz = read(&festo(FESTO_MACRO.as_bytes())).unwrap();
    let part = &edz.parts[0];
    assert!(part.eplan_variants.iter().any(|v| v["function_type"] == 1 && v["symbol"].is_object()), "{:?}", part.eplan_variants);
    assert!(part.eplan_variants.iter().all(|v| v["error"].is_null()), "{:?}", part.eplan_variants);
    let facts = part_facts(part);
    assert!(facts.problems.is_empty(), "{:?}", facts.problems);
}

#[test]
fn a_macro_item_that_is_no_window_macro_is_reported_as_unreadable() {
    let part = read(&festo(b"\x00\x01binary macro")).unwrap().parts.remove(0);
    let facts = part_facts(&part);
    assert_eq!(facts.problems, [crate::report::Problem::MacroUnreadable("CMMT-AS-C2-3A-MP-S1.ems".into())]);
    // A part whose macro is not in the archive still says that.
    let bytes = archive(&[("manifest.xml", FESTO_MANIFEST.as_bytes()), ("items/partxml/FES.8143163.part.xml", FESTO_PART.as_bytes())]);
    let part = read(&bytes).unwrap().parts.remove(0);
    let facts = part_facts(&part);
    assert_eq!(facts.problems, [crate::report::Problem::MacroMissing("CMMT-AS-C2-3A-MP-S1.ems".into())]);
}

#[test]
fn parts_written_in_windows_1252_keep_their_letters() {
    // Pilz writes its parts XML in the code page of Windows: "Stück", "60 °C".
    assert_eq!(text(b"<a>St\xfcck, 60\xb0C</a>"), "<a>St\u{fc}ck, 60\u{b0}C</a>");
    assert_eq!(text("<a>Stück</a>".as_bytes()), "<a>Stück</a>");
}

/// A new temporary folder for a test.
fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-edz-unpack-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_large_archive_is_unpacked_and_read_in_pieces_like_in_memory() {
    let dir = temp("pieces");
    let file = dir.join("logo.edz");
    std::fs::write(&file, logo()).unwrap();
    let root = dir.join("unpacked");
    assert!(unpack_to(&file, &root, MAX_UNPACKED).unwrap() > 0);
    let unpacked = crate::folder::Unpacked::new(&root).unwrap();
    let files = unpacked.files();
    assert_eq!(files.len(), 4, "parts, points, drilling pattern and manufacturer");
    let article = unpacked.article(&files).unwrap();
    assert_eq!(article.parts.len(), 1, "the files without parts are no parts");
    let all: Vec<usize> = (0..article.parts.len()).collect();
    let from_folder = article.load(&all, &[]).unwrap();
    let in_memory = read(&logo()).unwrap();
    let (a, b) = (&from_folder.parts[0], &in_memory.parts[0]);
    assert_eq!((&a.number, &a.voltage, &a.functions, &a.connection_points, &a.mounting_data), (&b.number, &b.voltage, &b.functions, &b.connection_points, &b.mounting_data));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unpacking_refuses_entries_outside_the_folder_and_too_much() {
    let dir = temp("refused");
    let file = dir.join("evil.edz");
    std::fs::write(&file, archive(&[("../evil.xml", b"<partsmanagement/>")])).unwrap();
    assert!(unpack_to(&file, &dir.join("out"), MAX_UNPACKED).unwrap_err().contains("outside"));
    assert!(!dir.join("evil.xml").exists());
    std::fs::write(&file, logo()).unwrap();
    assert!(unpack_to(&file, &dir.join("small"), 100).unwrap_err().contains("more than"));
    // A ZIP archive larger than it may unpack to is not read into memory.
    let mut zip = b"PK\x03\x04".to_vec();
    zip.resize(200, 0);
    std::fs::write(&file, zip).unwrap();
    assert!(unpack_to(&file, &dir.join("zip"), 100).unwrap_err().contains("larger than"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_large_archive_attaches_the_documents_and_3d_macros_of_its_parts_like_in_memory() {
    let manifest = r#"<?xml version="1.0" encoding="utf-8"?><manifest><packages><package type="part" key="SE.Q" name="SE.Q"><items>
        <item type="partxml" name="part" locator="SE.Q.part.xml"/>
        <item type="document" name="externalDocument2" locator="Docs\Sheet (web).pdf"/>
        <item type="macro" name="graphicmacro" locator="M\Q_3D.ema"/>
        </items></package></packages></manifest>"#;
    let part = r#"<?xml version="1.0" encoding="utf-8"?><partsmanagement><part P_ARTICLE_PARTNR="SE.Q" P_ARTICLE_MANUFACTURER="SE"
        P_ARTICLE_EXTERNAL_DOCUMENT_1="https://example.com/q&#10;" P_ARTICLE_EXTERNAL_DOCUMENT_2="$(MD_DOCUMENTS)\Docs\Sheet (web).pdf&#10;en_US@Catalogue sheet;"
        P_ARTICLE_MACRO="$(MD_MACROS)\M\Q_3D.ema"/></partsmanagement>"#;
    let model = r#"<?xml version="1.0" encoding="utf-8"?><EplanPxfRoot Name="Q_3D" Type="WindowMacro"></EplanPxfRoot>"#;
    let bytes = archive(&[
        ("manifest.xml", manifest.as_bytes()),
        ("items/partxml/SE.Q.part.xml", part.as_bytes()),
        ("items/document/Docs/Sheet (web).pdf", b"%PDF-1.4"),
        ("items/macro/M/Q_3D.ema", model.as_bytes()),
    ]);
    let dir = temp("documents");
    let file = dir.join("q.edz");
    std::fs::write(&file, &bytes).unwrap();
    let root = dir.join("unpacked");
    unpack_to(&file, &root, MAX_UNPACKED).unwrap();
    let unpacked = crate::folder::Unpacked::new(&root).unwrap();
    let article = unpacked.article(&unpacked.files()).unwrap();
    let names = |files: &[EdzFile]| {
        let mut names: Vec<(String, AttachmentKind)> = files.iter().map(|f| (f.name.clone(), f.kind)).collect();
        names.sort_by(|a, b| a.0.cmp(&b.0));
        names
    };
    let from_folder = names(&article.load(&[0], &[]).unwrap().files);
    assert_eq!(from_folder, [("Q_3D.ema".to_string(), AttachmentKind::Other), ("Sheet (web).pdf".to_string(), AttachmentKind::guess("Sheet (web).pdf"))]);
    assert_eq!(from_folder, names(&read(&bytes).unwrap().files));
    std::fs::remove_dir_all(dir).unwrap();
}
