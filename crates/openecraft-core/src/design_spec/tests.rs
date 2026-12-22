use super::*;

fn sample() -> DesignSpec {
    DesignSpec::from_json(SAMPLE).unwrap()
}

#[test]
fn the_sample_yields_a_supply_and_the_pages_of_each_load() {
    let prj = build(&sample()).unwrap();
    let functions: BTreeSet<&str> = prj.pages.iter().map(|p| p.function.as_str()).filter(|f| !f.is_empty()).collect();
    assert_eq!(functions, BTreeSet::from(["SUP", "M1", "M2", "M3", "V1", "SO1", "LT1"]));
    for tag in ["=SUP-F1", "=SUP-T1", "=M1-Q1", "=M1-K1", "=M2-K2", "=M3-K3", "=V1-Y1", "=SO1-F1", "=SO1-X1", "=LT1-F1", "=LT1-E1", "=PLC-A1", "=PLC-A2"] {
        assert!(prj.devices.contains_key(tag), "{tag}");
    }
    let motors: BTreeSet<&str> = prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.sym.starts_with("motor3")).map(|s| s.tag.as_str()).collect();
    assert_eq!(motors, BTreeSet::from(["=M1-M1", "=M2-M1", "=M3-M1"]));
    // Only the supply page has the power supply and the potentials of the mains.
    assert_eq!(prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.sym == "psu").count(), 1);
    assert_eq!(prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.sym == "pot_l1").count(), 1);
    let names: BTreeSet<&str> = prj.pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.len(), prj.pages.len(), "page names repeat");
}

#[test]
fn the_sample_passes_the_checks_of_core() {
    let prj = build(&sample()).unwrap();
    let an = crate::analysis::Analysis::build(&prj);
    let problems: Vec<String> = an.issues.iter().filter(|i| i.severity <= crate::issue::Severity::Warning).map(|i| format!("{:?}: {}", i.severity, i.message())).collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_parts_follow_the_power() {
    let prj = build(&sample()).unwrap();
    let part = |tag: &str| prj.devices[tag].parts.first().map(|p| p.number.clone()).unwrap_or_default();
    assert_eq!(part("=M1-Q1"), "GEN.MPS-4-6.3A");
    assert_eq!(part("=M2-Q1"), "GEN.MPS-2.5-4A");
    assert_eq!(part("=M3-Q1"), "GEN.MPS-20-25A");
}

#[test]
fn mistakes_are_named_and_nothing_is_built() {
    let mut s = sample();
    s.loads[1].tag = "m1".into();
    s.loads[2].power_kw = 90.0;
    s.loads.push(Load { tag: "SUP".into(), power_kw: 1.0, ..Default::default() });
    let e = build(&s).unwrap_err();
    assert!(e.contains("m1") && e.contains("90") && e.contains("SUP"), "{e}");
    assert!(build(&DesignSpec::default()).is_err());
    assert!(DesignSpec::from_json(r#"{ "loads": [{ "tag": "M1", "kw": 3 }] }"#).unwrap_err().contains("kw"));
}

#[test]
fn motors_report_to_plc_inputs_and_valves_follow_plc_outputs() {
    let prj = build(&sample()).unwrap();
    let points = |key: &str| -> Vec<(String, String, String)> {
        prj.pages.iter().flat_map(|p| p.symbols.iter().filter(|s| s.sym == key).map(move |s| (p.function.clone(), s.tag.clone(), s.label.clone()))).collect()
    };
    let inputs = points("plc_in");
    assert_eq!(inputs, ["M1", "M2", "M3"].iter().enumerate().map(|(i, f)| (f.to_string(), "=PLC-A1".to_string(), format!("I0.{i}"))).collect::<Vec<_>>());
    assert_eq!(points("plc_out"), vec![("V1".to_string(), "=PLC-A2".to_string(), "Q0.0".to_string())]);
    // The free contact 13-14 of each motor protection switch feeds the input.
    let contacts = prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.sym == "no" && s.tag.ends_with("-Q1")).count();
    assert_eq!(contacts, 3);
}

#[test]
fn more_points_than_a_card_has_take_the_next_card() {
    assert_eq!((card(1, 0), card(1, 15), card(1, 16), card(2, 16)), ("=PLC-A1".into(), "=PLC-A1".into(), "=PLC-A3".into(), "=PLC-A4".into()));
    assert_eq!((address('I', 0), address('Q', 17)), ("I0.0".into(), "Q2.1".into()));
}

#[test]
fn circuits_take_the_phases_in_turn_and_are_sized() {
    let mut s = sample();
    s.loads.retain(|l| l.kind == LoadKind::Lighting);
    for n in 2..=3 {
        s.loads.push(Load { tag: format!("LT{n}"), kind: LoadKind::Lighting, ..Default::default() });
    }
    let prj = build(&s).unwrap();
    let phases: Vec<String> = prj.pages.iter().filter(|p| p.function.starts_with("LT")).map(|p| p.symbols.iter().find(|s| s.sym == "intr").unwrap().label.clone()).collect();
    assert_eq!(phases, ["L1", "L2", "L3"]);
    assert_eq!(prj.devices["=LT1-F1"].parts[0].number, "GEN.MCB-1P-B10");
    let sized = prj.pages.iter().filter(|p| p.function == "LT1").flat_map(|p| &p.wires).filter(|w| w.cross_section == "1.5 mm²").count();
    assert_eq!(sized, 1);
    assert!(!prj.devices.contains_key("=PLC-A1"), "no PLC without motors and valves");
}

#[test]
fn the_sheet_and_the_json_are_the_same_specification() {
    let sheet = DesignSpec::from_rows(&crate::xlsx::rows_of_csv(SAMPLE_SHEET)).unwrap();
    assert_eq!(sheet, sample());
    assert_eq!(DesignSpec::from_file(SAMPLE_SHEET.as_bytes()).unwrap(), sample());
    assert_eq!(DesignSpec::from_file(SAMPLE.as_bytes()).unwrap(), sample());
    let rows = crate::xlsx::rows_of_csv(SAMPLE_SHEET);
    let workbook = crate::xlsx::write(&[("Specification".to_string(), rows)]);
    assert_eq!(DesignSpec::from_file(&workbook).unwrap(), sample());
    let (a, b) = (build(&sheet).unwrap(), build(&sample()).unwrap());
    assert_eq!(a.devices, b.devices);
    let pages = |p: &Project| p.pages.iter().map(|p| (p.name.clone(), p.description.clone(), p.symbols.len(), p.wires.len())).collect::<Vec<_>>();
    assert_eq!(pages(&a), pages(&b));
}

#[test]
fn blank_rows_of_a_sheet_are_skipped() {
    let mut rows = crate::xlsx::rows_of_csv(SAMPLE_SHEET);
    rows.insert(5, Vec::new());
    rows.push(vec![String::new(); 5]);
    assert_eq!(DesignSpec::from_rows(&rows).unwrap(), sample());
}

#[test]
fn the_plc_function_is_described_in_the_language_of_the_user() {
    let prj = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || build(&sample()).unwrap());
    assert_eq!(prj.structures.entry(Aspect::Function, "PLC").unwrap().description, "SPS");
}

#[test]
fn a_wrong_sheet_is_refused() {
    let rows = |t: &str| crate::xlsx::rows_of_csv(t);
    assert!(DesignSpec::from_rows(&rows("colour;red\n")).unwrap_err().contains("colour"));
    assert!(DesignSpec::from_rows(&rows("tag;kind\nM1;pump\n")).unwrap_err().contains("pump"));
    assert!(DesignSpec::from_rows(&rows("tag;power_kw\nM1;much\n")).unwrap_err().contains("much"));
    assert!(DesignSpec::from_rows(&rows("tag;volts\nM1;400\n")).unwrap_err().contains("volts"));
    // A valve needs no power; a motor does.
    let s = DesignSpec::from_rows(&rows("tag;kind\nV1;valve\nM1;motor\n")).unwrap();
    assert_eq!(s.problems().len(), 1);
}
