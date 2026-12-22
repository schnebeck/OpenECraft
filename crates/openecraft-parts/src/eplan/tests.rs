use super::*;

#[test]
fn rail_offsets_follow_the_article_and_matching_beckhoff_housing() {
    let xml = r#"<partsmanagement><part P_ARTICLE_PARTNR="BEC.EL3174" P_ARTICLE_HEIGHT="100" P_ARTICLE_WIDTH="12" P_ARTICLE_DEPTH="68" P_ARTICLE_MIDDLEOFFSET="-4" P_ARTICLE_SNAPHEIGHT="2"/></partsmanagement>"#;
    let mut p = from_eplan_xml(xml).unwrap().remove(0);
    p.eplan_variants.push(
        serde_json::json!({"function_type":4,"symbol":{"pins":(1..=16).map(|i|serde_json::json!({"label":i.to_string()})).collect::<Vec<_>>()}})
            .into(),
    );
    assert_eq!(p.effective_rail_mount(), crate::RailMount { center_offset: -4., clip_on: 2. });
    let saved = from_eplan_xml(&to_eplan_xml(&[p.clone()])).unwrap();
    assert_eq!(saved[0].mounting_data.rail, p.mounting_data.rail);
    p.mounting_data.rail.center_offset = 0.;
    assert!((p.effective_rail_mount().center_offset - 13.8).abs() < 0.001);
    p.number = "BEC.EP3174".into();
    assert_eq!(p.effective_rail_mount().center_offset, 0.);
}

const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<partsmanagement>
  <part P_ARTICLE_PARTNR="SIE.3RT2015-1BB41" P_ARTICLE_TYPENR="3RT2015-1BB41" P_ARTICLE_MANUFACTURER="SIE"
        P_ARTICLE_DESCR1="de_DE@Leistungsschütz;en_US@Power contactor;" P_ARTICLE_NOTE="de_DE@Spule 24 V DC;"
        P_ARTICLE_SALESPRICE_1="42,50" P_ARTICLE_WIDTH="45" P_ARTICLE_HEIGHT="57.5" P_ARTICLE_DEPTH="73" P_ARTICLE_WEIGHT="0,2"
        P_ARTICLE_VOLTAGE="24 V DC" P_ARTICLE_PRODUCTTOPGROUP="1" P_ARTICLE_PRODUCTGROUP="1" P_ARTICLE_PRODUCTSUBGROUP="0" />
  <part P_ARTICLE_PARTNR="PXC.UT2,5" P_ARTICLE_DESCR1="Feed-through terminal">
    <variant P_ARTICLE_VARIANT="1" P_ARTICLE_PARTNR="PXC.UT2,5-BU" P_ARTICLE_DESCR1="Feed-through terminal, blue" />
    <variant P_ARTICLE_VARIANT="2" P_ARTICLE_PARTNR="PXC.UT2,5-GY" />
  </part>
  <part P_ARTICLE_TYPENR="no number" />
</partsmanagement>"#;

#[test]
fn language_entries_of_a_value() {
    assert_eq!(language_entries("??_??@{{LOGO!}};//??_??@LOGO!;"), [("??_??".to_string(), "LOGO!".to_string()), ("??_??".to_string(), "LOGO!".to_string())]);
    assert_eq!(language_entries("en_US@a;b;de_DE@c;"), [("en_US".to_string(), "a;b".to_string()), ("de_DE".to_string(), "c".to_string())]);
    assert_eq!(language_entries("de_DE@Eingang;en_US@In;put;??_??@Q;").len(), 3);
    assert!(language_entries("plain; text").is_empty());
    assert!(language_entries("").is_empty());
    assert!(language_entries("mail@example.org").is_empty());
}

#[test]
fn multi_language_texts() {
    assert_eq!(language_text("de_DE@Schütz;en_US@Contactor;"), "Contactor");
    assert_eq!(language_text("fr_FR@Contacteur;de_DE@Schütz;"), "Schütz");
    assert_eq!(language_text("fr_FR@Contacteur;"), "Contacteur");
    assert_eq!(language_text(" plain "), "plain");
    assert_eq!(language_text("mail@example.org"), "mail@example.org", "an @ without a language code is part of the text");
}

#[test]
fn parts_and_variants_are_read() {
    assert!(is_eplan_xml(SAMPLE) && !is_eplan_xml("Number;Description") && !is_eplan_xml("<BMECAT/>"));
    let parts = from_eplan_xml(SAMPLE).unwrap();
    assert_eq!(parts.len(), 3, "one part and two variants; the part without number is left out");
    let c = &parts[0];
    assert_eq!((c.number.as_str(), c.type_number.as_str(), c.manufacturer.as_str()), ("SIE.3RT2015-1BB41", "3RT2015-1BB41", "SIE"));
    assert_eq!((c.description.as_str(), c.note.as_str()), ("Power contactor", "Spule 24 V DC"));
    assert_eq!((c.price, c.width, c.height, c.depth, c.weight), (42.5, 45.0, 57.5, 73.0, 0.2));
    assert_eq!(c.voltage, "24 V DC");
    assert_eq!(c.top_group, crate::TopGroup::Electrical);
    assert_eq!(c.group, "General");
    assert_eq!(parts[1].number, "PXC.UT2,5-BU");
    assert_eq!(parts[1].description, "Feed-through terminal, blue");
    assert_eq!(parts[2].description, "Feed-through terminal", "variants take what they do not set from the part");
    assert!(parts.iter().all(|p| p.variant_of.is_empty()), "every variant is a whole part");
    assert!(from_eplan_xml("<partsmanagement/>").is_err());
    // The generic import recognises the format.
    assert_eq!(crate::import(SAMPLE).unwrap().len(), 3);
}

#[test]
fn round_trip_through_eplan_xml() {
    let mut parts = from_eplan_xml(SAMPLE).unwrap();
    parts[1].accessory = true;
    let xml = to_eplan_xml(&parts);
    assert!(xml.contains("P_ARTICLE_DESCR1=\"en_US@Power contactor;\""));
    assert!(xml.contains("P_ARTICLE_PRODUCTTOPGROUP=\"1\""));
    let back = from_eplan_xml(&xml).unwrap();
    assert_eq!(back.len(), parts.len());
    for (a, b) in parts.iter().zip(&back) {
        assert_eq!((&a.number, &a.description, a.price, a.width, &a.group, a.accessory), (&b.number, &b.description, b.price, b.width, &b.group, b.accessory));
    }
}

#[test]
fn external_documents_are_the_datasheet_and_the_links() {
    let xml = r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.1"
        P_ARTICLE_EXTERNAL_DOCUMENT_1="https://example.com/acme1.edz&#10;en_US@en@@EPLAN macro;"
        P_ARTICLE_EXTERNAL_DOCUMENT_2="https://example.com/acme1.pdf&#10;de_DE@de@@Datenblatt;en_US@en@@Datasheet;"
        P_ARTICLE_EXTERNAL_DOCUMENT_3="https://example.com/p/acme1&#10;en_US@@Product page;"
        P_ARTICLE_EXTERNAL_DOCUMENT_4="C:\docs\local.pdf&#10;en_US@@Local file;"/></partsmanagement>"#;
    let p = &from_eplan_xml(xml).unwrap()[0];
    assert_eq!(p.datasheet, "https://example.com/acme1.pdf");
    assert_eq!(p.links.len(), 2);
    assert_eq!(p.links[0], PartLink::new(LinkKind::Edz, "https://example.com/acme1.edz").titled("EPLAN macro"));
    // A name that only repeats the kind is left out.
    assert_eq!((p.links[1].url.as_str(), p.links[1].title.as_str()), ("https://example.com/p/acme1", "Product page"));
    let back = &from_eplan_xml(&to_eplan_xml(std::slice::from_ref(p))).unwrap()[0];
    assert_eq!((&back.datasheet, &back.links), (&p.datasheet, &p.links));
}

#[test]
fn language_neutral_texts() {
    assert_eq!(language_text("??_??@{{LOGO! 24 CE}};//??_??@LOGO! 24 CE;"), "LOGO! 24 CE");
    assert_eq!(language_text("??_??@{{Neutral}};de_DE@Deutsch;"), "Deutsch", "German comes before neutral texts");
}

const DEVICE: &str = r#"<partsmanagement>
 <part P_ARTICLE_PARTNR="SE.DRIVE" P_ARTICLE_HEIGHT="250" P_ARTICLE_WIDTH="90" P_ARTICLE_MOUNTINGSITE="0"
       P_ARTICLE_SPACING_ABOVE="50" P_ARTICLE_SPACING_BELOW="40" P_ARTICLE_SPACING_LEFT="1"
       P_ARTICLE_REF_TERMINAL_NAME="SE.DRIVE" P_ARTICLE_REF_CONSTRUCTION_NAME="SE.DRIVE">
  <variant P_ARTICLE_POWERDISSIPATION="240 W">
   <functiontemplate functiondefcategory="301" functiondefgroup="1" functiondefid="1"/>
   <functiontemplate connectionDesignation="L1C" functiondefcategory="1302" functiondefgroup="1" functiondefid="1"/>
   <functiontemplate connectionDesignation="1" connectiondescription="DO4+" functiondefcategory="300" functiondefgroup="1" functiondefid="3" terminalNr="CN1"/>
   <functiontemplate connectionDesignation="8" connectiondescription="DI4" functiondefcategory="300" functiondefgroup="1" functiondefid="2" terminalNr="CN1"/>
   <functiontemplate connectionDesignation="18" connectiondescription="AI2" functiondefcategory="300" functiondefgroup="1" functiondefid="4" terminalNr="CN1"/>
   <functiontemplate connectionDesignation="31" connectiondescription="AO1" functiondefcategory="300" functiondefgroup="1" functiondefid="5" terminalNr="CN1"/>
   <functiontemplate connectionDesignation="44" connectiondescription="OCZ" functiondefcategory="300" functiondefgroup="1" functiondefid="6" terminalNr="CN1"/>
  </variant>
 </part>
</partsmanagement>"#;

const DEVICE_POINTS: &str = r#"<partsmanagement>
 <terminal P_PART_TERMINAL_NAME="SE.DRIVE">
  <terminalPosition name="L1C" xdir="-1" xpos="18.75" ydir="0" ypos="226" zdir="0" zpos="215"/>
  <terminalPosition name="PE" xdir="0" xpos="56.75" ydir="0" ypos="9" zdir="1" zpos="232"/>
 </terminal>
 <construction P_PART_CONSTRUCTION_NAME="SE.DRIVE">
  <drillingPosition dimension1="5" xpos="6" ypos="4.75"/>
  <drillingPosition dimension1="5" xpos="84" ypos="245.25"/>
 </construction>
</partsmanagement>"#;

#[test]
fn function_templates_connection_points_and_holes() {
    let parts = from_eplan_documents(&[DEVICE, DEVICE_POINTS]).unwrap();
    let p = &parts[0];
    let f: Vec<(crate::FnKind, &str)> = p.functions.iter().map(|f| (f.kind, f.pins.as_str())).collect();
    use crate::FnKind::*;
    assert_eq!(f, [(Generic, "L1C"), (PlcOutput, "CN1.1"), (PlcInput, "CN1.8"), (PlcAnalogInput, "CN1.18"), (PlcAnalogOutput, "CN1.31"), (Generic, "CN1.44")]);
    assert_eq!(p.functions[1].description, "DO4+");
    let cp: Vec<(&str, [f32; 3], crate::Exit)> = p.connection_points.iter().map(|c| (c.pin.as_str(), c.pos, c.exit)).collect();
    assert_eq!(cp, [("L1C", [18.75, 24.0, 215.0], crate::Exit::Left), ("PE", [56.75, 241.0, 232.0], crate::Exit::Front)]);
    let md = &p.mounting_data;
    assert_eq!(md.holes, vec![[6.0, 245.25], [84.0, 4.75]], "y down from the upper edge");
    assert_eq!(md.hole_thread, "Ø5");
    assert_eq!((md.clearance_top, md.clearance_bottom, md.clearance_left), (50.0, 40.0, 1.0));
    assert!(p.mounting.is_empty());
    assert_eq!(p.tech_value("Power loss"), Some("240 W"));
    // In one file, and without the other documents.
    assert_eq!(from_eplan_xml(&format!("<root>{}{}</root>", &DEVICE[DEVICE.find("<part ").unwrap()..DEVICE.find("</partsmanagement>").unwrap()], &DEVICE_POINTS[DEVICE_POINTS.find("<terminal ").unwrap()..DEVICE_POINTS.find("</partsmanagement>").unwrap()])).unwrap()[0].connection_points.len(), 2);
    assert!(from_eplan_xml(DEVICE).unwrap()[0].connection_points.is_empty());
}

#[test]
fn semicolons_and_lines_survive_the_eplan_round_trip() {
    let p = Part { number: "X.1".into(), description: "Contactor; 3 poles".into(), tech_data: "Rated current: 9 A\nCoil: 24 V DC".into(), ..Default::default() };
    let back = from_eplan_xml(&to_eplan_xml(&[p])).unwrap();
    assert_eq!((back[0].description.as_str(), back[0].tech_data.as_str()), ("Contactor; 3 poles", "Rated current: 9 A\nCoil: 24 V DC"));
}

#[test]
fn a_semicolon_ends_an_entry_only_before_a_language_code() {
    assert_eq!(language_text("de_DE@Schütz; 3-polig;en_US@Contactor; 3 poles;"), "Contactor; 3 poles");
    assert_eq!(language_text("en_US@a;;"), "a;");
    assert_eq!(language_text("//??_??@{{LOGO!}};"), "LOGO!");
}

const PANEL: &str = r#"<partsmanagement>
 <part P_ARTICLE_PARTNR="SIE.HMI" P_ARTICLE_HEIGHT="158" P_ARTICLE_WIDTH="214" P_ARTICLE_DEPTH="36"
       P_ARTICLE_REF_TERMINAL_NAME="SIE.HMI" P_ARTICLE_REF_CONSTRUCTION_NAME="SIE.HMI">
  <constructionPosition offsetx="0" offsety="0" pos="1"/>
 </part>
 <terminal P_PART_TERMINAL_NAME="SIE.HMI">
  <terminalPosition devicetag="X80" maxcrosssection="1.5" maxcrosssectionawg="16" maxwirecount="1" mincrosssection="0.2" mincrosssectionawg="24" name="1" xpos="147.49" ydir="-1" ypos="8.02" zpos="19.71"/>
  <terminalPosition maxcrosssection="0" maxcrosssectionawg="12" maxwirecount="0" mincrosssection="0" mincrosssectionawg="0" name="FE" xpos="160" ydir="-1" ypos="16.4" zpos="12.68"/>
 </terminal>
 <construction P_PART_CONSTRUCTION_NAME="SIE.HMI" P_PART_CONSTRUCTION_DESCRIPTION="en_US@Rectangular;">
  <drillingPosition angle="0" dimension1="141" dimension2="197" subtype="1" type="3" xpos="107" ypos="85.5"/>
 </construction>
</partsmanagement>"#;

#[test]
fn wire_limits_and_cutouts_are_read() {
    let p = &from_eplan_xml(PANEL).unwrap()[0];
    let x80 = p.connection_points.iter().find(|c| c.pin == "X80.1").unwrap();
    assert_eq!((x80.min_cross_section, x80.max_cross_section, x80.max_wires), (0.2, 1.5, 1));
    // Without metric sizes the AWG size is converted: AWG 12 is 3.31 mm².
    let fe = p.connection_points.iter().find(|c| c.pin == "FE").unwrap();
    assert_eq!((fe.min_cross_section, fe.max_cross_section, fe.max_wires), (0.0, 3.31, 0));
    // The rectangular drilling position is the cutout of the panel, not a hole: 6.5 mm
    // above the middle of the front.
    let md = &p.mounting_data;
    assert_eq!(md.cutouts, [crate::PlacedCutout { shape: crate::Cutout::Rect { w: 197.0, h: 141.0 }, offset: [0.0, -6.5], angle: 0.0, radius: 0.0 }]);
    // The records stay as they are.
    let records = &p.source_data.as_ref().unwrap()["eplan_drilling"];
    assert_eq!((records[0]["subtype"].as_str(), records[0]["dimension2"].as_str()), (Some("1"), Some("197")));
    assert!(md.holes.is_empty() && md.hole_thread.is_empty());
    assert!(p.mounting.is_empty(), "not on a rail");
}

#[test]
fn tapped_and_through_holes() {
    let pattern = |kind: u32| {
        format!(
            r#"<r><part P_ARTICLE_PARTNR="X.1" P_ARTICLE_HEIGHT="268" P_ARTICLE_REF_CONSTRUCTION_NAME="C"/>
            <construction P_PART_CONSTRUCTION_NAME="C"><drillingPosition dimension1="4" type="{kind}" xpos="5.35" ypos="-12.3"/>
            <drillingPosition dimension1="4" type="{kind}" xpos="36.5" ypos="173.7"/><drillingPosition dimension1="22.5" type="1" xpos="36" ypos="100"/></construction></r>"#
        )
    };
    let tapped = from_eplan_xml(&pattern(2)).unwrap().remove(0).mounting_data;
    assert_eq!(tapped.hole_thread, "M4");
    assert_eq!(tapped.holes, vec![[5.35, 280.3], [36.5, 94.3]]);
    // A hole too large for a screw is the opening of the device.
    assert_eq!(tapped.cutouts, [crate::PlacedCutout { shape: crate::Cutout::Round { d: 22.5 }, offset: [36.0, 34.0], angle: 0.0, radius: 0.0 }], "the part has no width: from its left edge");
    let through = from_eplan_xml(&pattern(1)).unwrap().remove(0).mounting_data;
    assert_eq!((through.hole_thread.as_str(), through.holes.len()), ("Ø4", 2));
}

/// A circuit breaker of 90 × 150 mm with three drilling patterns: its fixing holes
/// (its own pattern), the same with three stud holes for rear connection, and the
/// cutout for its front in the door, at an offset of its own.
const BREAKER: &str = r#"<partsmanagement>
 <part P_ARTICLE_PARTNR="ACME.CB" P_ARTICLE_WIDTH="90" P_ARTICLE_HEIGHT="150" P_ARTICLE_REF_CONSTRUCTION_NAME="ACME-CB-FIX">
  <constructionPosition offsetx="0" offsety="0" pos="1"/>
  <constructionPosition name="ACME-CB-REAR" offsetx="0" offsety="0" pos="2"/>
  <constructionPosition name="ACME-CB-DOOR" offsetx="-1" offsety="2" pos="3"/>
 </part>
 <construction P_PART_CONSTRUCTION_NAME="ACME-CB-FIX"><drillingPosition dimension1="5.5" type="1" xpos="15" ypos="10"/><drillingPosition dimension1="5.5" type="1" xpos="75" ypos="140"/></construction>
 <construction P_PART_CONSTRUCTION_NAME="ACME-CB-REAR"><drillingPosition dimension1="5.5" type="1" xpos="15" ypos="10"/><drillingPosition dimension1="5.5" type="1" xpos="75" ypos="140"/>
  <drillingPosition dimension1="20" type="1" xpos="15" ypos="75"/><drillingPosition dimension1="20" type="1" xpos="45" ypos="75"/><drillingPosition dimension1="20" type="1" xpos="75" ypos="75"/></construction>
 <construction P_PART_CONSTRUCTION_NAME="ACME-CB-DOOR"><drillingPosition dimension1="45" dimension2="60" type="3" xpos="45" ypos="70"/></construction>
</partsmanagement>"#;

#[test]
fn every_drilling_pattern_of_a_part_is_read() {
    let md = from_eplan_xml(BREAKER).unwrap().remove(0).mounting_data;
    // Its own pattern stays the default.
    assert_eq!((md.holes.clone(), md.hole_thread.as_str()), (vec![[15.0, 140.0], [75.0, 10.0]], "Ø5.5"));
    assert!(md.cutouts.is_empty());
    // The pattern for rear connection: the fixing holes and the openings for the studs.
    let round = |x: f32| crate::PlacedCutout { shape: crate::Cutout::Round { d: 20.0 }, offset: [x, 0.0], angle: 0.0, radius: 0.0 };
    let rear = crate::DrillingPattern { name: "ACME-CB-REAR".into(), hole_thread: "Ø5.5".into(), holes: vec![[15.0, 140.0], [75.0, 10.0]], cutouts: vec![round(-30.0), round(0.0), round(30.0)] };
    assert_eq!(md.patterns, [rear]);
    // Cutouts only: the opening in the door in front of the breaker, at its offset; not
    // the cutout of the part mounted in the door.
    assert_eq!(md.front_cutouts, [crate::PlacedCutout { shape: crate::Cutout::Rect { w: 60.0, h: 45.0 }, offset: [-1.0, 3.0], angle: 0.0, radius: 0.0 }]);
    assert!(md.door_cutouts.is_empty());
}

#[test]
fn further_cutout_patterns_are_kept_and_empty_names_are_none() {
    // A second pattern of cutouts only (another cutout) is kept with the others; a
    // position with an empty name is the part's own.
    let text = BREAKER
        .replace(r#"<constructionPosition offsetx="0" offsety="0" pos="1"/>"#, r#"<constructionPosition name="" offsetx="0" offsety="0" pos="1"/>"#)
        .replace(r#"pos="3"/>"#, r#"pos="3"/><constructionPosition name="ACME-CB-ROUND" offsetx="0" offsety="0" pos="4"/>"#)
        .replace("</partsmanagement>", r#"<construction P_PART_CONSTRUCTION_NAME="ACME-CB-ROUND"><drillingPosition dimension1="22.5" type="1" xpos="45" ypos="75"/></construction></partsmanagement>"#);
    let md = from_eplan_xml(&text).unwrap().remove(0).mounting_data;
    assert_eq!(md.holes, [[15.0, 140.0], [75.0, 10.0]]);
    assert_eq!(md.front_cutouts.len(), 1);
    let names: Vec<&str> = md.patterns.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["ACME-CB-REAR", "ACME-CB-ROUND"]);
    assert_eq!(md.patterns[1].cutouts.len(), 1);
}

#[test]
fn rail_mounting_from_rail_data_and_texts() {
    let rail = |snap, offset, description: &str, other: &str| rail_mounting(snap, offset, description, &[other]);
    assert_eq!(rail(0.0, 0.0, "SIMATIC HMI MTP700", ""), None);
    assert_eq!(rail(7.5, 0.0, "", "").as_deref(), Some("Mounting rail 35 mm"));
    assert_eq!(rail(0.0, -4.0, "", "").as_deref(), Some("Mounting rail 35 mm"));
    assert_eq!(rail(0.0, 0.0, "Relay", "Snaps onto DIN rail TS 35 x 15").as_deref(), Some("Mounting rail 35 x 15 mm"));
    assert_eq!(rail(0.0, 0.0, "Relay", "Montage auf Hutschiene").as_deref(), Some("Mounting rail 35 mm"));
    assert_eq!(rail(0.0, 0.0, "Relay for mounting rail TS15", "").as_deref(), Some("Mounting rail 15 mm"));
    assert_eq!(rail(0.0, 0.0, "Junction box", "for G 32 rail, TS32").as_deref(), Some("Mounting rail G 32"));
    // Numbers that only look like rails, and rails themselves.
    assert_eq!(rail(0.0, 0.0, "Fuse holder for DIN rail, gG 32 A", "").as_deref(), Some("Mounting rail 35 mm"));
    assert_eq!(rail(0.0, 0.0, "Terminal for DIN rail", "Dimensions 35x150 mm").as_deref(), Some("Mounting rail 35 mm"));
    assert_eq!(rail(0.0, 0.0, "Mounting rail 35 x 7.5, 2 m", ""), None);
    assert_eq!(rail(0.0, 0.0, "TS 35 rail, perforated", ""), None);
    assert_eq!(rail_text("Mounting rail TS 35 x 15, G 32"), "mounting rail ts35x15, g32");
    // EPLAN's snap height makes an imported part one for the rail.
    let xml = r#"<r><part P_ARTICLE_PARTNR="X.2" P_ARTICLE_DESCR1="en_US@Relay;" P_ARTICLE_SNAPHEIGHT="7.5" P_ARTICLE_MOUNTINGSITE="0"/></r>"#;
    assert_eq!(from_eplan_xml(xml).unwrap()[0].mounting, "Mounting rail 35 mm");
}

#[test]
fn clearance_holes_of_large_screws_stay_holes() {
    let xml = r#"<r><part P_ARTICLE_PARTNR="X.3" P_ARTICLE_HEIGHT="200" P_ARTICLE_WIDTH="150" P_ARTICLE_REF_CONSTRUCTION_NAME="C"/>
        <construction P_PART_CONSTRUCTION_NAME="C"><drillingPosition dimension1="13.5" type="1" xpos="10" ypos="10"/><drillingPosition dimension1="13.5" type="1" xpos="140" ypos="190"/></construction></r>"#;
    let md = from_eplan_xml(xml).unwrap().remove(0).mounting_data;
    assert_eq!((md.holes.len(), md.hole_thread.as_str()), (2, "Ø13.5"), "M12 clearance holes");
    assert!(md.cutouts.is_empty());
}

#[test]
fn the_properties_of_a_project_export_record_give_a_part() {
    let props = BTreeMap::from([
        ("P22001".to_string(), "ACME.RELAY-1".to_string()),
        ("P22002".to_string(), "RELAY".to_string()),
        ("P22003".to_string(), "REL-1-24DC".to_string()),
        ("P22004".to_string(), "en_US@Relay 24 V DC;de_DE@Relais 24 V DC;".to_string()),
        ("P22007".to_string(), "ACME".to_string()),
        ("P22012".to_string(), "80".to_string()),
        ("P22013".to_string(), "16".to_string()),
        ("P22014".to_string(), "70".to_string()),
        ("P22145".to_string(), "$(MD_MACROS)\\ACME\\relay.ema".to_string()),
    ]);
    let part = from_project_properties(&props, &[]).unwrap();
    assert_eq!((part.number.as_str(), part.type_number.as_str(), part.order_number.as_str()), ("ACME.RELAY-1", "RELAY", "REL-1-24DC"));
    assert_eq!((part.manufacturer.as_str(), part.description.as_str()), ("ACME", "Relay 24 V DC"));
    assert_eq!((part.width, part.height, part.depth), (16.0, 80.0, 70.0));
    assert_eq!(part.eplan_macro, "$(MD_MACROS)\\ACME\\relay.ema");
    assert!(part.functions.is_empty());
    // A record without a part number gives no part.
    let mut no_number = props;
    no_number.remove("P22001");
    assert!(from_project_properties(&no_number, &[]).is_none());
}

#[test]
fn the_function_templates_of_an_export_record_become_functiontemplate_elements() {
    let record = xml::parse(r#"<O117 A1="117/901"><P11 P22001="ACME.RELAY-1"/><S99x5 A3="0"/><S99x5 A1381="200" A1382="1" A1383="1"><P11 P20030="X1" P21000_1="1" P21000_2="2" P21007_1="A1"/></S99x5></O117>"#).unwrap();
    let templates = function_templates_from_export(&record);
    // Every S99x5 becomes one element, in the order of the record; the first is the
    // main function of the part and names no connection point.
    assert_eq!(templates.len(), 2);
    assert_eq!(templates[0].attributes, vec![]);
    let t = &templates[1];
    assert_eq!(t.name, "functiontemplate");
    assert_eq!(t.attribute("functiondefcategory"), Some("200"));
    assert_eq!(t.attribute("functiondefgroup"), Some("1"));
    assert_eq!(t.attribute("functiondefid"), Some("1"));
    assert_eq!(t.attribute("terminalNr"), Some("X1"));
    assert_eq!(t.attribute("connectionDesignation"), Some("1\n2"));
    assert_eq!(t.attribute("connectiondescription"), Some("A1"));
    // A record without S99x5 children gives none.
    assert!(function_templates_from_export(&xml::parse("<O117/>").unwrap()).is_empty());
}

#[test]
fn an_export_record_and_the_parts_xml_give_the_same_function_templates() {
    let props = BTreeMap::from([
        ("P22001".to_string(), "ACME.RELAY-1".to_string()),
        ("P22007".to_string(), "ACME".to_string()),
    ]);
    let from_xml = from_eplan_xml(r#"<r><part P_ARTICLE_PARTNR="ACME.RELAY-1"><variant><functiontemplate connectionDesignation="1&#10;2" connectiondescription="A1&#10;A2" functiondefcategory="200" functiondefgroup="1" functiondefid="1" terminalNr="X1"/><functiontemplate functiondefcategory="1303" functiondefgroup="1" functiondefid="1" pos="1"/></variant></part></r>"#).unwrap().remove(0);
    let record = xml::parse(r#"<O117><P11 P22001="ACME.RELAY-1" P22007="ACME"/><S99x5 A1381="1303" A1382="1" A1383="1"/><S99x5 A1381="200" A1382="1" A1383="1"><P11 P20030="X1" P21000_1="1" P21000_2="2" P21007_2="A2" P21007_1="A1"/></S99x5></O117>"#).unwrap();
    let from_export = from_project_properties(&props, &function_templates_from_export(&record)).unwrap();
    // Both readers give the same templates: the main function (no connection point)
    // is left out on both sides.
    assert_eq!(from_export.functions, from_xml.functions);
    assert_eq!(from_export.functions.len(), 1);
    let f = &from_export.functions[0];
    assert_eq!((f.kind, f.pins.as_str(), f.description.as_str()), (FnKind::Generic, "X1.1 X1.2", "A1\nA2"));
    // Every connection point carries the plug, not only the first.
    assert_eq!(f.pin_list(), ["X1.1", "X1.2"]);
}

#[test]
fn every_field_of_a_project_export_record_is_read() {
    let asked = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let get = |name: &str| -> Option<&'static str> {
        asked.borrow_mut().insert(name.to_string());
        (name == "P_ARTICLE_PARTNR").then_some("ACME.RELAY-1")
    };
    assert!(part_from(&get, Vec::new()).is_some());
    let unread: Vec<&str> = PROJECT_FIELDS.iter().map(|(name, _)| *name).filter(|name| !asked.borrow().contains(*name)).collect();
    assert!(unread.is_empty(), "{unread:?}");
}

#[test]
fn eplan_numbers_that_are_not_finite_are_read_as_zero() {
    assert_eq!(num(Some("45,5")), 45.5);
    assert_eq!([num(Some("NaN")), num(Some("inf")), num(Some("-infinity")), num(None)], [0.0; 4]);
}

#[test]
fn a_part_is_read_tidied_with_its_series_ean_and_ul_certificate() {
    let xml = r#"<partsmanagement>
  <part P_ARTICLE_PARTNR="PILZ.300 150" P_ARTICLE_MANUFACTURER="PILZ" P_ARTICLE_SUPPLIER="Pilz" P_ARTICLE_VOLTAGE="24"
        P_ARTICLE_QUANTITYUNIT="??_??@Stück;" P_ARTICLE_GROUPNUMBER="PSS" P_ARTICLE_IDENTTYPE="EAN" P_ARTICLE_IDENTCODE="4046548012345"
        P_ARTICLE_CERTIFICATE="IEC/EN 62061" P_ARTICLE_CERTIFICATE_UL="E107778" />
  <part P_ARTICLE_PARTNR="SIE.1" P_ARTICLE_MANUFACTURER="Siemens" P_ARTICLE_IDENTTYPE="EAN" P_ARTICLE_IDENTCODE="A5E46471770" />
</partsmanagement>"#;
    let parts = from_eplan_xml(xml).unwrap();
    let p = &parts[0];
    assert_eq!((p.supplier.as_str(), p.voltage.as_str(), p.quantity_unit.as_str()), ("PILZ", "24 V", "Piece"));
    assert_eq!(p.tech_value("GTIN"), Some("4046548012345"));
    assert_eq!(p.tech_value(crate::portal::SERIES), Some("PSS"));
    assert_eq!(p.certificates, "IEC/EN 62061\nUL: E107778");
    // A code of the manufacturer's own is no EAN.
    assert_eq!((parts[1].manufacturer.as_str(), parts[1].tech_value("GTIN")), ("SIE", None));
}

#[test]
fn a_circuit_breaker_of_contacts_without_a_function_is_a_breaker_of_its_poles() {
    let part = |pins: &str| {
        let xml = format!(
            r#"<partsmanagement><part P_ARTICLE_PARTNR="SE.Q" P_ARTICLE_PRODUCTTOPGROUP="1" P_ARTICLE_PRODUCTGROUP="6" P_ARTICLE_PRODUCTSUBGROUP="194"><variant P_ARTICLE_VARIANT="1">
               <functiontemplate connectionDesignation="{pins}" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/></variant></part></partsmanagement>"#
        );
        let f = &from_eplan_xml(&xml).unwrap()[0].functions[0];
        (f.kind, f.pins.clone())
    };
    // As the data of a 3P+N breaker writes them: the 3 of the second pole as 2.
    assert_eq!(part("N1&#10;N2&#10;1&#10;2&#10;2&#10;4&#10;5&#10;6"), (FnKind::Breaker4, "N1 1 3 5 N2 2 4 6".to_string()));
    assert_eq!(part("1&#10;2"), (FnKind::Breaker1, "1 2".to_string()));
    // A function for each pole.
    let poles = r#"<partsmanagement><part P_ARTICLE_PARTNR="SE.Q3" P_ARTICLE_PRODUCTSUBGROUP="194"><variant P_ARTICLE_VARIANT="1">
        <functiontemplate connectionDesignation="1&#10;2" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/>
        <functiontemplate connectionDesignation="3&#10;4" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/>
        <functiontemplate connectionDesignation="5&#10;6" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/></variant></part>
      <part P_ARTICLE_PARTNR="SE.MX" P_ARTICLE_PRODUCTSUBGROUP="194"><variant P_ARTICLE_VARIANT="1">
        <functiontemplate connectionDesignation="C2" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/>
        <functiontemplate connectionDesignation="C1" functiondefcategory="501" functiondefgroup="4" functiondefid="1"/></variant></part></partsmanagement>"#;
    let parts = from_eplan_xml(poles).unwrap();
    assert_eq!(parts[0].functions, [FunctionTemplate::new(FnKind::Breaker3, "1 3 5 2 4 6")]);
    // A release of a breaker (a coil, one contact a function) stays as it is.
    assert_eq!(parts[1].functions.iter().map(|f| f.kind).collect::<Vec<_>>(), [FnKind::Generic, FnKind::Generic]);
    // Not pairs of contacts: left as they are.
    assert_eq!(part("1&#10;2&#10;3").0, FnKind::Generic);
    assert_eq!(part("1&#10;1&#10;1&#10;1").0, FnKind::Generic);
    // A pin 0 written twice has no odd number before it.
    assert_eq!(part("0&#10;0").0, FnKind::Generic);
    assert_eq!(part("1&#10;0&#10;1&#10;2").0, FnKind::Generic);
}

const VARIANTS: &str = r#"<partsmanagement>
 <accessorylist P_PART_ACCESSORYLIST_NAME="ACME.SET" P_ARTICLEACCESSORYLIST_INSERT_COMPLETE="1">
  <accessorylistposition partnr="ACME.CLIP" pos="2"/>
  <accessorylistposition partnr="ACME.LABEL" variant="2" pos="1"/>
 </accessorylist>
 <accessorylist P_PART_ACCESSORYLIST_NAME="ACME.CHOICE">
  <accessorylistposition partnr="ACME.BLUE" pos="1"/>
 </accessorylist>
 <part P_ARTICLE_PARTNR="ACME.K1" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_DESCR1="Contactor" P_ARTICLE_WIDTH="45">
  <accessoryposition partnr="ACME.SUP" necessary="1" pos="1"/>
  <variant P_ARTICLE_VARIANT="1" P_ARTICLE_VOLTAGE="24 V">
   <accessoryposition partnr="ACME.AUX" necessary="0" pos="3"/>
   <accessoryposition partnr="ACME.SUP" variant="1" necessary="1" pos="1"/>
   <accessoryposition partnr="ACME.SET" necessary="1" pos="4"/>
   <accessoryposition partnr="ACME.CHOICE" necessary="1" pos="5"/>
   <accessoryposition partnr="ACME.AUX" variant="2" necessary="true" pos="2"/>
  </variant>
  <variant P_ARTICLE_VARIANT="2" P_ARTICLE_VOLTAGE="230 V" />
 </part>
</partsmanagement>"#;

#[test]
fn variants_of_one_part_number_get_numbers_of_their_own() {
    let parts = from_eplan_xml(VARIANTS).unwrap();
    let numbers: Vec<&str> = parts.iter().map(|p| p.number.as_str()).collect();
    assert_eq!(numbers, ["ACME.K1", "ACME.K1-V2"], "EPLAN writes the part number on the part only");
    let (first, second) = (&parts[0], &parts[1]);
    assert_eq!((first.variant_of.as_str(), first.description.as_str(), first.voltage.as_str()), ("", "Contactor", "24 V"));
    // Each variant is a whole part: what it shares with the first is its own too.
    assert_eq!((second.variant_of.as_str(), second.voltage.as_str(), second.description.as_str(), second.manufacturer.as_str(), second.width), ("", "230 V", "Contactor", "ACME", 45.0));
    // So the parts database finds it by the text of its part (search, facets, part tree).
    assert!(second.matches_text("acme") && second.matches_text("contactor"));
    assert_eq!(variant_number("ACME.K1", "1"), "ACME.K1");
    assert_eq!(variant_number("ACME.K1", ""), "ACME.K1");
    assert_eq!(variant_number("ACME.K1", "2"), "ACME.K1-V2");
}

/// The numbers of the parts of a `<part>` with variants `variants` and an accessory naming
/// `ACME.K1` variant `2`, with the number that accessory got.
fn numbered(variants: &str) -> (Vec<String>, String) {
    let xml = format!(r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.K1" P_ARTICLE_DESCR1="Contactor">{variants}</part><part P_ARTICLE_PARTNR="ACME.T"><accessoryposition partnr="ACME.K1" variant="2" necessary="1" pos="1"/></part></partsmanagement>"#);
    let parts = from_eplan_xml(&xml).unwrap();
    let accessory = parts.last().unwrap().required_accessories[0].clone();
    (parts[..parts.len() - 1].iter().map(|p| p.number.clone()).collect(), accessory)
}

#[test]
fn a_variant_is_numbered_by_its_id_and_accessories_find_that_number() {
    // Listed 2 then 1: variant 1 keeps the part number wherever it is listed.
    let (numbers, accessory) = numbered(r#"<variant P_ARTICLE_VARIANT="2"/><variant P_ARTICLE_VARIANT="1"/>"#);
    assert_eq!((numbers, accessory.as_str()), (vec!["ACME.K1-V2".to_string(), "ACME.K1".to_string()], "ACME.K1-V2"));
    // Ids 2 and 3: the first listed takes the part number, and a reference to variant 2 finds it.
    let (numbers, accessory) = numbered(r#"<variant P_ARTICLE_VARIANT="2"/><variant P_ARTICLE_VARIANT="3"/>"#);
    assert_eq!((numbers, accessory.as_str()), (vec!["ACME.K1".to_string(), "ACME.K1-V3".to_string()], "ACME.K1"));
    // A variant with a number of its own keeps it; a reference by part and variant finds it.
    let (numbers, accessory) = numbered(r#"<variant P_ARTICLE_VARIANT="1"/><variant P_ARTICLE_VARIANT="2" P_ARTICLE_PARTNR="ACME.K1-BLUE"/>"#);
    assert_eq!((numbers, accessory.as_str()), (vec!["ACME.K1".to_string(), "ACME.K1-BLUE".to_string()], "ACME.K1-BLUE"));
    // Two variants of one id get two numbers; the reference names the first.
    let (numbers, accessory) = numbered(r#"<variant P_ARTICLE_VARIANT="1"/><variant P_ARTICLE_VARIANT="2"/><variant P_ARTICLE_VARIANT="2"/>"#);
    assert_eq!((numbers, accessory.as_str()), (vec!["ACME.K1".to_string(), "ACME.K1-V2".to_string(), "ACME.K1-V2-3".to_string()], "ACME.K1-V2"));
    // Variants without an id are counted from 1.
    let (numbers, _) = numbered(r#"<variant/><variant/>"#);
    assert_eq!(numbers, ["ACME.K1", "ACME.K1-V2"]);
}

#[test]
fn a_variant_without_a_value_the_first_has_stays_without_it() {
    let parts = from_eplan_xml(
        r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.K1">
  <variant P_ARTICLE_VARIANT="1" P_ARTICLE_WEIGHT="5" P_ARTICLE_DEPTH="40" P_ARTICLE_VOLTAGE="24 V"><accessoryposition partnr="ACME.SUP" necessary="1" pos="1"/></variant>
  <variant P_ARTICLE_VARIANT="2"/>
 </part></partsmanagement>"#,
    )
    .unwrap();
    let second = &parts[1];
    assert_eq!((second.weight, second.depth, second.voltage.as_str()), (0.0, 0.0, ""));
    assert!(second.accessories.is_empty() && second.required_accessories.is_empty(), "no accessories of the first variant");
    assert!(second.variant_of.is_empty());
}

#[test]
fn the_typed_lines_of_a_variant_leave_the_holes_of_its_pattern() {
    let construction = r#"<partsmanagement><construction P_PART_CONSTRUCTION_NAME="ACME.H"><drillingPosition xpos="5" ypos="5" dimension1="4" type="1"/></construction></partsmanagement>"#;
    let part = r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.K1" P_ARTICLE_WIDTH="45" P_ARTICLE_HEIGHT="90" P_ARTICLE_REF_CONSTRUCTION_NAME="ACME.H">
  <variant P_ARTICLE_VARIANT="1"/>
  <variant P_ARTICLE_VARIANT="2" P_ARTICLE_CHARACTERISTICS="Clearance top: 10"/>
 </part></partsmanagement>"#;
    let mut parts = from_eplan_documents(&[part, construction]).unwrap();
    let holes = parts[0].mounting_data.holes.clone();
    assert!(!holes.is_empty());
    for p in &mut parts {
        p.migrate_tech_data();
    }
    assert_eq!(parts[1].mounting_data.holes, holes, "the variant keeps the holes of the pattern");
    assert_eq!(parts[1].mounting_data.get("Clearance top").as_deref(), Some("10"));
}

#[test]
fn accessories_are_read_with_their_required_flag() {
    let parts = from_eplan_xml(VARIANTS).unwrap();
    let k1 = &parts[0];
    // In the order of their positions; an accessory names a variant of its part, a list gives its parts.
    assert_eq!(k1.accessories, ["ACME.SUP", "ACME.AUX-V2", "ACME.AUX", "ACME.LABEL-V2", "ACME.CLIP", "ACME.BLUE"]);
    // Necessary ones are required; a list only when it is inserted complete.
    assert_eq!(k1.required_accessories, ["ACME.SUP", "ACME.AUX-V2", "ACME.LABEL-V2", "ACME.CLIP"]);
    // A variant without positions of its own takes those of the part.
    let alone = from_eplan_xml(r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.K2"><accessoryposition partnr="ACME.SUP" necessary="1" pos="1"/><variant P_ARTICLE_VARIANT="1"/></part></partsmanagement>"#).unwrap();
    assert_eq!((alone[0].accessories.clone(), alone[0].required_accessories.clone()), (vec!["ACME.SUP".to_string()], vec!["ACME.SUP".to_string()]));
    assert_eq!((parts[1].accessories.clone(), parts[1].required_accessories.clone()), (vec!["ACME.SUP".to_string()], vec!["ACME.SUP".to_string()]));
    // An accessory of a variant read later in the import finds that variant's number.
    let later = from_eplan_xml(r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.T"><accessoryposition partnr="ACME.K1" variant="1" pos="1"/></part><part P_ARTICLE_PARTNR="ACME.K1"><variant P_ARTICLE_VARIANT="3"/><variant P_ARTICLE_VARIANT="1"/></part></partsmanagement>"#).unwrap();
    assert_eq!(later[0].accessories, ["ACME.K1"]);
    // Parts without positions have no accessories.
    assert!(from_eplan_xml(SAMPLE).unwrap().iter().all(|p| p.accessories.is_empty() && p.required_accessories.is_empty()));
}

const COMPONENTS: &str = r#"<partsmanagement>
 <part P_ARTICLE_PARTNR="ACME.SET" P_ARTICLE_DESCR1="Motor starter set">
  <assemblyposition partnr="ACME.K1" count="1" pos="2"/>
  <assemblyposition partnr="ACME.Q1" variant="2" count="2" pos="1"/>
  <moduleposition partnr="ACME.BRIDGE" pos="1"/>
  <assemblyposition partnr="ACME.K1" count="0,5" pos="3"/>
  <variant P_ARTICLE_VARIANT="1"/>
  <variant P_ARTICLE_VARIANT="2" P_ARTICLE_DESCR1="Motor starter set, large">
   <assemblyposition partnr="ACME.K2" count="3" pos="1"/>
  </variant>
 </part>
</partsmanagement>"#;

#[test]
fn assembly_and_module_positions_are_the_components() {
    let parts = from_eplan_xml(COMPONENTS).unwrap();
    let set = &parts[0];
    // Assembly positions by `pos`, then module positions; a part named twice adds up, a missing count is 1.
    let found: Vec<(&str, f32)> = set.components.iter().map(|c| (c.number.as_str(), c.quantity)).collect();
    assert_eq!(found, [("ACME.Q1-V2", 2.0), ("ACME.K1", 1.5), ("ACME.BRIDGE", 1.0)]);
    // A variant is a whole part with the positions of its own.
    assert_eq!((parts[1].number.as_str(), parts[1].components.len(), parts[1].components[0].number.as_str(), parts[1].components[0].quantity), ("ACME.SET-V2", 1, "ACME.K2", 3.0));
    assert!(from_eplan_xml(SAMPLE).unwrap().iter().all(|p| p.components.is_empty()));
}

#[test]
fn accessories_components_and_variants_survive_the_eplan_round_trip() {
    let mut parts = from_eplan_xml(VARIANTS).unwrap();
    parts.extend(from_eplan_xml(COMPONENTS).unwrap());
    parts.extend(from_eplan_xml(SAMPLE).unwrap());
    // A part variant that stores only what differs, named by an accessory and a component.
    parts.push(Part { number: "ACME.K1-V3".into(), variant_of: "ACME.K1".into(), voltage: "400 V".into(), accessories: vec!["ACME.CLIP".into()], required_accessories: vec!["ACME.CLIP".into()], ..Default::default() });
    parts[0].accessories.push("ACME.K1-V3".into());
    parts[2].components.push(Component { number: "ACME.K1-V2".into(), quantity: 2.0 });
    let xml = to_eplan_xml(&parts);
    assert!(xml.contains(r#"<accessoryposition partnr="ACME.K1-V3" necessary="0""#), "{xml}");
    assert!(xml.contains(r#"<assemblyposition partnr="ACME.K1-V2" count="2""#), "{xml}");
    assert!(xml.contains(r#"<assemblyposition partnr="ACME.Q1-V2" count="2" pos="1" />"#), "{xml}");
    assert!(!xml.contains("<variant"), "every part is a part of its own: {xml}");
    let back = from_eplan_xml(&xml).unwrap();
    // The part variant comes back whole: what it took from its base is its own.
    let k1 = &parts[0];
    let v3 = back.iter().find(|p| p.number == "ACME.K1-V3").unwrap();
    assert_eq!((v3.variant_of.as_str(), v3.description.as_str(), v3.width, v3.voltage.as_str()), ("", k1.description.as_str(), k1.width, "400 V"));
    let by_number: HashMap<&str, &Part> = parts.iter().map(|p| (p.number.as_str(), p)).collect();
    let key = |p: &Part| (p.number.clone(), p.description.clone(), p.voltage.clone(), p.accessories.clone(), p.required_accessories.clone(), p.components.clone());
    let want: Vec<_> = parts.iter().map(|p| key(&crate::variant::resolve(p, &|n| by_number.get(n).copied()))).collect();
    let got: Vec<_> = back.iter().map(key).collect();
    assert_eq!(got, want);
}
