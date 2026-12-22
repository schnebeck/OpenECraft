use super::*;
use crate::portal::Attachment;

fn good() -> Part {
    Part {
        number: "ACME.1".into(),
        description: "Contactor".into(),
        manufacturer: "ACME".into(),
        licence: "Datasheet of ACME".into(),
        voltage: "230V/400 V AC".into(),
        current: "9 A".into(),
        power: "4 kW".into(),
        width: 45.0,
        datasheet: "https://example.com/1.pdf".into(),
        ..Default::default()
    }
}

fn one(part: Part, text: &str) {
    let found = problems(&part, &["ACME".into()], true);
    assert!(found.len() == 1 && found[0].contains(text), "{text}: {found:?}");
}

#[test]
fn a_complete_part_passes() {
    assert_eq!(problems(&good(), &[], true), Vec::<String>::new());
    assert_eq!(problems(&good(), &["ACME".into(), "Acme".into()], true), Vec::<String>::new());
    // Texts without a number and values left empty are fine.
    let part = Part { voltage: String::new(), current: "see datasheet".into(), power: String::new(), datasheet: String::new(), ..good() };
    assert_eq!(problems(&part, &[], true), Vec::<String>::new());
}

#[test]
fn required_fields_are_missed() {
    one(Part { description: " ".into(), ..good() }, "description");
    one(Part { manufacturer: String::new(), ..good() }, "manufacturer");
    one(Part { licence: String::new(), ..good() }, "licence or source");
}

#[test]
fn only_shared_parts_need_a_licence() {
    let own = Part { licence: String::new(), ..good() };
    assert_eq!(problems(&own, &[], false), Vec::<String>::new());
    assert_eq!(check_parts(std::slice::from_ref(&own), false), Vec::new());
    assert_eq!(check_parts(&[own], true).len(), 1);
    // The other checks hold for every part.
    assert_eq!(problems(&Part { description: String::new(), ..good() }, &[], false).len(), 1);
}

#[test]
fn a_manufacturer_has_one_spelling() {
    one(Part { manufacturer: "Acme".into(), ..good() }, "spelled 'ACME'");
    one(Part { manufacturer: "ACME ".into(), ..good() }, "spelled 'ACME'");
}

#[test]
fn values_need_plausible_numbers_and_units() {
    one(Part { width: -1.0, ..good() }, "width");
    one(Part { height: f32::NAN, ..good() }, "height");
    one(Part { weight: 1e9, ..good() }, "weight");
    one(Part { price: f32::INFINITY, ..good() }, "price");
    one(Part { voltage: "24".into(), ..good() }, "voltage");
    one(Part { current: "AC 230 V".into(), ..good() }, "current");
    one(Part { power: "35 A".into(), ..good() }, "power");
    // Units of the bundled catalogs: a switch for inductive loads, a PV module, a storage.
    let part = Part { current: "10 AX".into(), power: "405 Wp".into(), ..good() };
    assert_eq!(problems(&part, &[], true), Vec::<String>::new());
    assert_eq!(problems(&Part { power: "4.8 kWh".into(), ..good() }, &[], true), Vec::<String>::new());
}

#[test]
fn a_datasheet_is_an_address_or_a_file_of_the_part() {
    let part = Part { datasheet: "1.pdf".into(), ..good() };
    one(part.clone(), "datasheet");
    let attached = Part { attachments: vec![Attachment { name: "1.pdf".into(), ..Default::default() }], ..part };
    assert_eq!(problems(&attached, &[], true), Vec::<String>::new());
}

fn checks(parts: &[Part]) -> Vec<(usize, &'static str, Severity)> {
    check_parts(parts, true).into_iter().map(|(i, f)| (i, f.check, f.severity)).collect()
}

#[test]
fn a_set_of_good_parts_passes() {
    assert_eq!(check_parts(&[good(), Part { number: "ACME.2".into(), ..good() }], true), Vec::new());
}

#[test]
fn numbers_given_twice_or_in_another_case_are_errors() {
    let parts = [good(), good(), Part { number: "acme.1".into(), ..good() }];
    assert_eq!(checks(&parts), vec![(1, "duplicate", Severity::Error), (2, "number_case", Severity::Error)]);
}

#[test]
fn a_manufacturer_is_spelled_as_its_code_or_as_most_parts_of_the_set() {
    // #1071: the bundled Schneider catalog wrote `Schneider electric`.
    let schneider = Part { number: "SCH.1".into(), manufacturer: "Schneider electric".into(), ..good() };
    let found = check_parts(&[schneider], true);
    assert!(found.len() == 1 && found[0].1.message.contains("'Schneider Electric'"), "{found:?}");
    // A name no code has: the spelling of most parts.
    let parts = [good(), Part { number: "ACME.2".into(), ..good() }, Part { number: "ACME.3".into(), manufacturer: "Acme".into(), ..good() }];
    assert_eq!(checks(&parts), vec![(2, "part", Severity::Error)]);
}

#[test]
fn a_finding_keeps_its_text_and_values_to_be_translated() {
    let found = check_parts(&[good(), Part { width: -1.0, ..good() }], true);
    let texts: Vec<(&str, Vec<String>, String)> = found.into_iter().map(|(_, f)| (f.template, f.args, f.message)).collect();
    assert_eq!(texts, vec![(WIDTH, vec!["-1".to_string()], "the width -1 is not plausible".to_string()), (TWICE, vec!["ACME.1".to_string()], "the part number 'ACME.1' is given twice".to_string())]);
    assert!(texts.iter().all(|(text, ..)| TEXTS.contains(text)));
}

#[test]
fn a_current_far_above_power_over_voltage_is_a_warning() {
    // #1071: the Modicon M251 with its inrush current as its current.
    let plc = Part { voltage: "20,4…28,8 V".into(), current: "50 A".into(), power: "32,6…40,4 W".into(), ..good() };
    let found = check_parts(std::slice::from_ref(&plc), true);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].1.check, found[0].1.severity), ("current_power", Severity::Warning));
    assert!(found[0].1.message.contains("about 2.0 A"), "{}", found[0].1.message);
    assert!(warnings(&Part { current: "1.7 A (inrush 50 A)".into(), ..plc.clone() }).is_empty());
    // Rated currents of contacts beside the power they switch, a power supply, an energy, units.
    for (voltage, current, power) in [
        ("24 V DC", "16 A (AC-3)", "7.5 kW / 400 V"),
        ("230 V AC / 24 V DC", "2.5 A", "60 W"),
        ("48 V DC (44.5 - 53.5 V)", "80 A", "4.8 kWh"),
        ("38.10 V (Voc)", "13.30 A (Isc)", "405 Wp"),
        ("24 V", "500 mA", "10 W"),
        ("24 V", "50 A", ""),
    ] {
        assert!(warnings(&Part { voltage: voltage.into(), current: current.into(), power: power.into(), ..good() }).is_empty(), "{current}");
    }
    assert_eq!(warnings(&Part { voltage: "24 V".into(), current: "5 kA".into(), power: "10 W".into(), ..good() }).len(), 1);
}
