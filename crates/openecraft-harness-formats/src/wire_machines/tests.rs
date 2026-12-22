use super::*;
use crate::sample::demo_project;

/// Two wires as `processing_rows_with_ids` gives them (harness, wire, cable, core, colour,
/// mm2, length, cut, from, strip, terminal, seal, to, strip, terminal, seal, marking, ID).
fn raw() -> Vec<Vec<String>> {
    let r = |wire: &str, to: &str, id: &str| {
        ["-WH1", wire, "", "", "BK", "0.75", "98.2", "100", "-K1:A1", "8", "E0508", "", to, "6", "E0506", "S1", wire, id].iter().map(|s| s.to_string()).collect()
    };
    vec![r("W1", "-X1:1", "id-1"), r("W;\"2\"", "-X1:<2>", "id-2")]
}

/// The rows of [`raw`] as the formats write them without an export profile.
fn rows() -> Vec<Vec<String>> {
    named(raw(), None).0
}

#[test]
fn komax_matches_the_reference() {
    let want = "Nr;Wire;Harness;From;To;Color;CrossSection;Length;StripLeft;TerminalLeft;SealLeft;StripRight;TerminalRight;SealRight;Marking;WireId\n\
                1;-WH1-1;-WH1;-K1:A1;-X1:1;BK;0.75;100;8;E0508;;6;E0506;S1;W1;id-1\n\
                2;-WH1-2;-WH1;-K1:A1;-X1:<2>;BK;0.75;100;8;E0508;;6;E0506;S1;\"W;\"\"2\"\"\";id-2\n";
    assert_eq!(komax_rows(&rows()), want);
}

#[test]
fn rittal_matches_the_reference() {
    let want = "Nr;Wire;Color;CrossSection;Length;From;FerruleFrom;To;FerruleTo;Marking;WireId\n\
                1;W1;BK;0.75;100;-K1:A1;E0508;-X1:1;E0506;W1;id-1\n\
                2;\"W;\"\"2\"\"\";BK;0.75;100;-K1:A1;E0508;-X1:<2>;E0506;\"W;\"\"2\"\"\";id-2\n";
    assert_eq!(rittal_rows(&rows()), want);
}

#[test]
fn schleuniger_matches_the_reference_and_escapes() {
    let wire = |nr: &str, to: &str, marking: &str| {
        format!("  <Wire Nr=\"{nr}\" Name=\"-WH1-{nr}\" Harness=\"-WH1\" From=\"-K1:A1\" To=\"{to}\" Color=\"BK\" CrossSection=\"0.75\" Length=\"100\" Marking=\"{marking}\" WireId=\"id-{nr}\">
    <Left Strip=\"8\" Terminal=\"E0508\" Seal=\"\"/>
    <Right Strip=\"6\" Terminal=\"E0506\" Seal=\"S1\"/>
  </Wire>
")
    };
    let want = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<WireProcessingList>
{}{}</WireProcessingList>
", wire("1", "-X1:1", "W1"), wire("2", "-X1:&lt;2&gt;", "W;&quot;2&quot;"));
    assert_eq!(schleuniger_rows(&rows()), want);
    crate::xml::parse(&schleuniger_rows(&rows())).unwrap();
}

#[test]
fn wires_that_share_a_number_stay_apart() {
    // -K1:13 -> -K2:13 -> -X1:1: one connection, two wires numbered 12; a second
    // harness reuses the number, a third wire has none.
    let r = |harness: &str, wire: &str, from: &str, to: &str| {
        [harness, wire, "", "", "BK", "0.75", "98.2", "100", from, "8", "", "", to, "8", "", "", wire, ""].iter().map(|s| s.to_string()).collect::<Vec<_>>()
    };
    let rows = named(vec![r("-WH1", "12", "-K1:13", "-K2:13"), r("-WH1", "12", "-K2:13", "-X1:1"), r("-WH2", "12", "-K3:1", "-X2:1"), r("", "", "-K4:1", "-X3:1")], None).0;
    let komax = komax_rows(&rows);
    let lines: Vec<Vec<&str>> = komax.lines().skip(1).map(|l| l.split(';').collect()).collect();
    let names: Vec<&str> = lines.iter().map(|l| l[1]).collect();
    assert_eq!(names, ["-WH1-1", "-WH1-2", "-WH2-3", "4"]);
    assert_eq!(lines.iter().map(|l| (l[2], l[3], l[4], l[14])).collect::<Vec<_>>(), [
        ("-WH1", "-K1:13", "-K2:13", "12"),
        ("-WH1", "-K2:13", "-X1:1", "12"),
        ("-WH2", "-K3:1", "-X2:1", "12"),
        ("", "-K4:1", "-X3:1", ""),
    ]);
    let xml = schleuniger_rows(&rows);
    for name in names {
        assert_eq!(xml.matches(&format!("Name=\"{name}\"")).count(), 1, "{xml}");
    }
    assert!(xml.contains("Harness=\"-WH1\" From=\"-K2:13\" To=\"-X1:1\""), "{xml}");
}

#[test]
fn the_formats_have_one_entry_per_wire_of_the_project() {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    let n = processing_rows_with_ids(&prj, &an, None).unwrap().len();
    assert!(n > 0);
    assert_eq!(komax(&prj, &an, None).unwrap().lines().count(), n + 1);
    assert_eq!(rittal(&prj, &an, None).unwrap().lines().count(), n + 1);
    assert_eq!(schleuniger(&prj, &an, None).unwrap().matches("<Wire ").count(), n);
    assert_eq!(komax(&prj, &an, Some("-X9")).err().as_deref(), Some("No harness -X9"));
}

#[test]
fn a_profile_charset_replaces_what_the_machine_does_not_take_in_every_format() {
    let charset = Charset { extra: "-_:".into(), ..Charset::iec_identifier() };
    let (rows, changed) = named(raw(), Some(&charset));
    let change = |from: &str, to: &str| Changed { from: from.into(), to: to.into() };
    assert_eq!(changed, [change("W;\"2\"", "W_2"), change("-X1:<2>", "-X1:_2")]);
    let komax = komax_rows(&rows);
    assert!(komax.lines().nth(2).unwrap().ends_with(";S1;W_2;id-2"), "{komax}");
    assert_eq!(komax.lines().nth(2).unwrap().split(';').nth(1), Some("-WH1-2"));
    let rittal = rittal_rows(&rows);
    assert_eq!(rittal.lines().nth(2), Some("2;W_2;BK;0.75;100;-K1:A1;E0508;-X1:_2;E0506;W_2;id-2"));
    let xml = schleuniger_rows(&rows);
    assert!(xml.contains("Marking=\"W_2\" WireId=\"id-2\""), "{xml}");
    assert!(xml.contains("To=\"-X1:_2\""), "{xml}");
    assert!(!xml.contains("&quot;") && !xml.contains("&lt;"), "{xml}");
    // Without a profile the texts stay as the project has them.
    assert!(named(raw(), None).1.is_empty());
}

#[test]
fn the_machines_declare_printable_ascii_without_the_separators_of_their_csv() {
    for c in [komax_charset(), rittal_charset()] {
        assert!(c.accepts_name("-K1:A1 (x)") && !c.accepts_name("W;1") && !c.accepts_name("\"W1\"") && !c.accepts_name("Ölpumpe"));
    }
    assert!(schleuniger_charset().accepts_name("W;\"<1>\"") && !schleuniger_charset().accepts_name("Ölpumpe"));
}

#[test]
fn a_renumbered_wire_keeps_its_id() {
    let mut prj = demo_project();
    prj.info.id = "0190a8b4-7c1e-7d2a-9f00-123456789abc".into();
    let an = Analysis::build(&prj);
    let ends = |r: &Vec<String>| (r[FROM].clone(), r[TO].clone());
    let before = processing_rows_with_ids(&prj, &an, None).unwrap();
    let first = before[0].clone();
    assert!(!first[ID].is_empty());
    let ids: std::collections::HashSet<&String> = before.iter().map(|r| &r[ID]).collect();
    assert_eq!(ids.len(), before.len(), "one ID per wire");
    let joined = crate::harness::joined;
    let w = crate::harness::wires(&prj, &an, &first[HARNESS]).into_iter().find(|w| joined(&w.from) == first[FROM] && joined(&w.to) == first[TO]).unwrap();
    let c = an.connections.iter().find(|c| c.key == w.key && c.cable == w.cable && c.core == w.core).unwrap();
    let wires = c.wires.to_vec();
    openecraft_core::model::connection::set_number(&mut prj, &wires, "W999", true);
    let an = Analysis::build(&prj);
    let after = processing_rows_with_ids(&prj, &an, None).unwrap();
    let row = after.iter().find(|r| ends(r) == ends(&first)).unwrap();
    assert_eq!(row[MARKING], "W999");
    assert_eq!(row[ID], first[ID]);
    let (komax, _) = komax_in(&prj, &an, None, None).unwrap();
    assert!(komax.lines().any(|l| l.ends_with(&format!(";W999;{}", first[ID]))), "{komax}");
    // A project without an ID writes none.
    prj.info.id.clear();
    assert!(processing_rows_with_ids(&prj, &Analysis::build(&prj), None).unwrap().iter().all(|r| r[ID].is_empty()));
}

#[test]
fn renaming_the_cable_of_a_core_keeps_its_id() {
    let mut prj = demo_project();
    prj.info.id = "0190a8b4-7c1e-7d2a-9f00-123456789abc".into();
    prj.cables.push(crate::model::Cable { id: 987_654, tag: "-W77".into(), ..Default::default() });
    let mut w = crate::harness::HarnessWire { cable: "-W77".into(), core: "1".into(), key: crate::netlist::ConnectionKey::new((1, 0), (2, 0)), ..Default::default() };
    let id = crate::harness_export::wire_id(&prj, &w);
    assert!(!id.is_empty());
    prj.cables.last_mut().unwrap().tag = "-W78".into();
    w.cable = "-W78".into();
    assert_eq!(crate::harness_export::wire_id(&prj, &w), id, "renamed cable");
    w.core = "2".into();
    assert_ne!(crate::harness_export::wire_id(&prj, &w), id, "another core");
}
