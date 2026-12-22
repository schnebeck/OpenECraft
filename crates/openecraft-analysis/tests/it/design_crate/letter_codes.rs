#![allow(unused_imports)]
use openecraft_core::letter_codes::*;
// uses of the module
use openecraft_core::issue::{Issue, Severity};

use openecraft_core::model::{Project, SymbolInst};

use openecraft_core::parts::FnKind;

use openecraft_core::structure::{letters_of, Dt};

use openecraft_core::symbols::{Category, ContactKind, Func, SymbolDef};

use openecraft_i18n::{tr, tr_const, tr_fmt};

use std::collections::{BTreeMap, BTreeSet};

use openecraft_core::model::structure::LetterScheme;
use openecraft_core::geom::p;
use openecraft_core::model::{Cable, Page, PageKind};
use openecraft_core::symbols::builtin as sym;

fn project() -> Project {
    Project { pages: vec![Page::new(1, "1", "", PageKind::Schematic)], next_id: 10, ..Default::default() }
}

fn put(prj: &mut Project, key: &str, tag: &str) -> u64 {
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst { id, sym: key.into(), tag: tag.into(), pos: p(40.0, 40.0 + id as f32 * 8.0), ..Default::default() });
    id
}

fn with(name: &str) -> Project {
    let mut prj = project();
    prj.structures.letters = Some(LetterScheme { name: name.into(), ..Default::default() });
    prj
}

#[test]
fn every_scheme_has_a_code_for_every_class() {
    let schemes = builtin();
    assert_eq!(schemes.len(), BUILTIN.len());
    let mut names = BTreeSet::new();
    for s in &schemes {
        assert!(names.insert(s.name.clone()), "{} twice", s.name);
        assert!(s.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{}", s.name);
        for c in CLASSES {
            let code = code(s, c.0).unwrap_or_else(|| panic!("{} lacks {}", s.name, c.0));
            assert!(code.chars().all(|c| c.is_ascii_uppercase()), "{}: {code}", s.name);
            if s.one_letter {
                assert_eq!(code.len(), 1, "{}: {}", s.name, c.0);
            }
        }
    }
}

#[test]
fn every_class_a_shipped_symbol_names_is_a_class_of_the_schemes() {
    let classes: BTreeSet<&str> = CLASSES.iter().map(|c| c.0).collect();
    let mut named = BTreeSet::new();
    for d in openecraft_core::symbols::library() {
        if let Some(class) = class_of_symbol(d) {
            assert!(classes.contains(class), "{}: {class}", d.key);
            named.insert(class);
        }
    }
    assert!(named.len() > 40, "{named:?}");
    // The letters of a class in the overview are those of the shipped symbols of the class.
    let rows = code_rows(&Project::default());
    let letters = |class: &str| rows.iter().find(|r| r.class == class).map(|r| r.symbols.clone()).unwrap();
    assert_eq!((letters("relay"), letters("signal_lamp"), letters("terminal")), ("K".to_string(), "P".to_string(), "X".to_string()));
    assert_eq!(class_of_symbol(sym("nfpa_coil").unwrap()), Some("relay"), "an NFPA alias has the class of its drawing");
    // With NFPA first, the letters of its drawings: its valve is an M, its 1-pole breaker a Q.
    let mut nfpa = Project::default();
    nfpa.standards.order = vec!["nfpa".into()];
    let rows = code_rows(&nfpa);
    let letters = |class: &str| rows.iter().find(|r| r.class == class).map(|r| r.symbols.clone()).unwrap();
    assert_eq!(letters("valve"), "M");
    assert!(letters("miniature_circuit_breaker").split('|').any(|l| l == "Q"), "{}", letters("miniature_circuit_breaker"));
    assert_eq!(code_rows(&Project::default()).iter().find(|r| r.class == "valve").unwrap().symbols, "QM");
}

/// The letters of a list of standards are kept while the list stays the same (3.32 PR 5): every
/// change of the list or of its pins gives the letters of the new one.
#[test]
fn the_letters_of_a_list_of_standards_follow_its_changes() {
    let valve = |prj: &Project| code_rows(prj).into_iter().find(|r| r.class == "valve").unwrap().symbols;
    let mut prj = Project::default();
    prj.standards.order = vec!["nfpa".into(), "iec".into()];
    assert_eq!(valve(&prj), "M");
    assert_eq!(valve(&prj), "M", "kept");
    assert_eq!(valve(&Project::default()), "QM");
    assert_eq!(valve(&prj), "M");
    prj.standards.pins.entry("symbol".into()).or_default().insert("valve".into(), "iec".into());
    assert_eq!(valve(&prj), "QM", "pinned to IEC");
    prj.standards.pins.clear();
    assert_eq!(valve(&prj), "M");
    prj.standards.order = vec!["iec".into(), "nfpa".into()];
    assert_eq!(valve(&prj), "QM", "IEC first");
    let mut clone = prj.clone();
    clone.standards.order.reverse();
    assert_eq!((valve(&prj), valve(&clone), valve(&prj)), ("QM".to_string(), "M".to_string(), "QM".to_string()), "two projects in turn");
}

/// The letters are computed once for a list of standards, also while another list is asked in
/// between (a second window).
#[test]
fn the_letters_of_a_list_of_standards_are_kept_for_several_lists() {
    use openecraft_core::letter_codes::letters_of_standards;
    use std::sync::Arc;
    let mut a = Project::default();
    a.standards.order = vec!["nfpa".into(), "iec".into()];
    let mut b = a.clone();
    b.standards.order = vec!["iec".into(), "nfpa".into()];
    let (first_a, first_b) = (letters_of_standards(&a), letters_of_standards(&b));
    assert!(!Arc::ptr_eq(&first_a, &first_b));
    for _ in 0..3 {
        assert!(Arc::ptr_eq(&letters_of_standards(&a), &first_a), "list a kept");
        assert!(Arc::ptr_eq(&letters_of_standards(&b), &first_b), "list b kept");
    }
}

#[test]
fn the_default_letters_of_the_symbols_fit_the_edition_of_2009() {
    let s = resolve(&LetterScheme { name: "iec_81346_2009".into(), ..Default::default() });
    for d in openecraft_core::symbols::library() {
        // The single-line contactor shows the coil placed last, found by the coil's letter.
        if d.key == "sl_contactor" {
            continue;
        }
        if let Some(class) = class_of_symbol(d) {
            assert!(fits(&s.codes[class], d.letter), "{} ({}) has {}", d.key, class, d.letter);
        }
    }
}

#[test]
fn letters_fit_coarser_and_finer_levels_of_a_code() {
    assert!(fits("QA", "QA"));
    assert!(fits("QA", "Q"));
    assert!(fits("QA", "QAA"));
    assert!(!fits("QA", "QB"));
    assert!(fits("QA|FC", "F"));
    assert!(!fits("K", "Q"));
    assert!(!fits("K", ""));
}

#[test]
fn letters_are_replaced_in_the_device_name_only() {
    assert_eq!(with_letters("-K1", "QA"), "-QA1");
    assert_eq!(with_letters("=A1+CAB1-K12", "QA"), "=A1+CAB1-QA12");
    assert_eq!(with_letters("-1CR2", "KF"), "-1KF2");
    assert_eq!(with_letters("=K1-U1-K3", "Q"), "=K1-U1-Q3");
    assert_eq!(with_letters("-12", "Q"), "-12");
}

#[test]
fn new_devices_get_the_letters_of_the_scheme() {
    let prj = project();
    assert_eq!(letter(&prj, sym("coil").unwrap()), "K");
    assert_eq!(letter(&prj, sym("fl_valve52").unwrap()), "QM");
    let prj = with("iec_81346_2019");
    assert_eq!(letter(&prj, sym("coil").unwrap()), "KF");
    assert_eq!(letter(&prj, sym("pb_no").unwrap()), "SJ");
    assert_eq!(letter(&prj, sym("fl_valve52").unwrap()), "QM", "no class: the letters of the symbol");
    let prj = with("iec_81346_2009");
    assert_eq!(letter(&prj, sym("fl_valve52").unwrap()), "Q", "one letter");
    assert_eq!(letter(&prj, sym("lamp").unwrap()), "P");
    let prj = with("din_40719");
    assert_eq!(letter(&prj, sym("lamp").unwrap()), "H");
    assert_eq!(letter(&prj, sym("gb_coil_km").unwrap()), "KM", "national sets keep their letters");
}

#[test]
fn placed_symbols_and_cables_are_numbered_with_the_scheme() {
    let mut prj = with("iec_81346_2009_two_letters");
    let ctx = openecraft_core::ops::PlaceCtx::default();
    let s = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, sym("coil").unwrap(), p(40.0, 40.0), 0, false);
    assert_eq!(s.tag, "-KF1");
    prj.pages[0].symbols.push(s);
    let s = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, sym("coil").unwrap(), p(80.0, 40.0), 0, false);
    assert_eq!(s.tag, "-KF2");
    assert_eq!(openecraft_core::ops::add_cable(&mut prj, ""), "-WD1");
}

#[test]
fn a_relay_with_main_contacts_is_a_contactor() {
    let mut prj = project();
    let coil = put(&mut prj, "coil", "-K1");
    put(&mut prj, "main3", "-K1");
    put(&mut prj, "coil", "-K2");
    put(&mut prj, "no", "-K2");
    prj.cables.push(Cable { id: 99, tag: "-W1".into(), ..Default::default() });
    let c = device_classes(&prj);
    assert_eq!(c["-K1"], Classified { class: "contactor".into(), target: Some((0, coil)), source: Source::Symbol });
    assert_eq!(c["-K2"].class, "relay");
    assert_eq!(c["-W1"], Classified { class: "cable".into(), target: None, source: Source::Cable });
    assert_eq!(class_of_device(&prj, "-K1"), Some(c["-K1"].clone()));
    assert_eq!(class_of_device(&prj, "-X9"), None);
}

fn part(number: &str, group: &str, subgroup: &str) -> openecraft_parts::Part {
    openecraft_parts::Part { number: number.into(), group: group.into(), subgroup: subgroup.into(), ..Default::default() }
}

fn with_part(prj: &mut Project, tag: &str, part: openecraft_parts::Part) {
    prj.devices.entry(tag.into()).or_default().parts.push(openecraft_core::model::PartRef { number: part.number.clone(), count: 1, ..Default::default() });
    prj.parts.push(part);
}

#[test]
fn parts_give_their_class_by_product_group() {
    assert_eq!(class_of_part(&part("A", "Relays, contactors", "Power contactor")), Some("contactor"));
    assert_eq!(class_of_part(&part("A", "Motors", "")), Some("motor"));
    assert_eq!(class_of_part(&part("A", "relays, contactors", "")), None, "relays and contactors share the group");
    assert_eq!(class_of_part(&part("A", "", "frequency converter")), Some("frequency_converter"), "without case");
    for (_, class) in PART_GROUPS {
        assert!(CLASSES.iter().any(|c| c.0 == *class), "{class}");
    }
    for (group, subgroups) in openecraft_parts::PRODUCT_GROUPS {
        for name in std::iter::once(group).chain(subgroups.iter()) {
            if let Some((known, _)) = PART_GROUPS.iter().find(|g| g.0.eq_ignore_ascii_case(name)) {
                assert_eq!(known, name, "the spelling of the parts editor");
            }
        }
    }
}

#[test]
fn a_device_takes_its_own_class_then_its_symbol_then_its_part() {
    let mut prj = with("iec_81346_2019");
    let black_box = openecraft_core::symbols::library().iter().find(|d| d.category == Category::BlackBox && class_of_symbol(d).is_none()).unwrap();
    let box_id = put(&mut prj, black_box.key, "-A1");
    with_part(&mut prj, "-A1", part("VFD.1", "Converters", "Frequency converter"));
    put(&mut prj, "coil", "-K1");
    with_part(&mut prj, "-K1", part("CON.1", "Relays, contactors", "Power contactor"));
    with_part(&mut prj, "-P5", part("MOT.1", "Motors", "Three-phase motor"));
    let c = device_classes(&prj);
    assert_eq!(c["-A1"], Classified { class: "frequency_converter".into(), target: Some((0, box_id)), source: Source::Part });
    assert_eq!((c["-K1"].class.as_str(), c["-K1"].source), ("relay", Source::Symbol), "the symbol before the part");
    assert_eq!((c["-P5"].class.as_str(), c["-P5"].target), ("motor", None), "a device of the panel layout alone");
    let found: Vec<String> = problems(&prj).iter().map(Issue::message).collect();
    assert_eq!(found.len(), 2, "-A1 and -P5: {found:?}");
    assert!(found[0].starts_with("-A1: the class Frequency converter has the letter code TA"), "{found:?}");
    prj.devices.get_mut("-K1").unwrap().values.insert(DEVICE_CLASS.into(), "contactor".into());
    assert_eq!((class_of_device(&prj, "-K1").unwrap().class.as_str(), class_of_device(&prj, "-K1").unwrap().source), ("contactor", Source::Device));
    prj.devices.get_mut("-K1").unwrap().values.insert(DEVICE_CLASS.into(), "flux_capacitor".into());
    let found: Vec<String> = problems(&prj).iter().map(Issue::message).collect();
    assert!(found.contains(&"-K1: there is no letter-code class flux_capacitor".to_string()), "{found:?}");
}

#[test]
fn a_user_symbol_gives_its_class_to_its_devices() {
    let mut prj = with("iec_81346_2019");
    prj.symbols.push(openecraft_core::model::symlib::UserSymbol { key: "user:lamp".into(), letter: "H".into(), class: "signal_lamp".into(), ..Default::default() });
    let def = prj.symbol("user:lamp").unwrap();
    assert_eq!(symbol_class(&prj, &def).as_deref(), Some("signal_lamp"));
    assert_eq!(letter(&prj, &def), "PF", "new devices get the scheme's letters");
    put(&mut prj, "user:lamp", "-H1");
    assert_eq!(device_classes(&prj)["-H1"].class, "signal_lamp");
    assert_eq!(problems(&prj).len(), 1);
    let mut plain = project();
    assert_eq!(plain.file_format(), openecraft_core::model::FORMAT); // forward-only file versions: one format
    plain.symbols.push(openecraft_core::model::symlib::UserSymbol { key: "user:relay".into(), class: "relay".into(), ..Default::default() });
    assert_eq!(plain.file_format(), openecraft_core::model::FORMAT, "older versions would lose the class");
}

#[test]
fn a_scheme_can_bring_classes_of_its_own() {
    let mut prj = project();
    put(&mut prj, "coil", "-Q1");
    prj.devices.entry("-Q1".into()).or_default().values.insert(DEVICE_CLASS.into(), "grid_relay".into());
    assert_eq!(problems(&prj).len(), 1, "unknown without the scheme");
    let to = LetterScheme {
        name: "utility".into(),
        codes: [("grid_relay".to_string(), "KFG".to_string()), ("relay".to_string(), "KF".to_string())].into(),
        classes: [("grid_relay".to_string(), "Grid protection relay".to_string())].into(),
        ..Default::default()
    };
    assert_eq!(convert(&mut prj, &to).unwrap(), vec![("-Q1".to_string(), "-KFG1".to_string())]);
    assert!(classes(&prj).contains(&("grid_relay".to_string(), "Grid protection relay".to_string())));
    assert_eq!(class_title_in(&prj, "grid_relay"), "Grid protection relay");
    assert!(problems(&prj).is_empty());
    assert_eq!(prj.devices["-KFG1"].values[DEVICE_CLASS], "grid_relay", "the device keeps its class when renamed");
}

#[test]
fn the_check_reports_letters_that_do_not_fit() {
    let mut prj = project();
    put(&mut prj, "coil", "-K1");
    put(&mut prj, "main3", "-K1");
    put(&mut prj, "lamp", "-H1");
    put(&mut prj, "pb_no", "-S1");
    assert!(problems(&prj).is_empty(), "no scheme, no check");
    prj.structures.letters = Some(LetterScheme { name: "iec_81346_2009".into(), ..Default::default() });
    let found: Vec<String> = problems(&prj).iter().map(Issue::message).collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], "-H1: the class Signal lamp has the letter code P in IEC 81346-2:2009, one letter");
    assert!(found[1].starts_with("-K1: the class Contactor has the letter code Q"), "{found:?}");
    prj.structures.letters = Some(LetterScheme { name: "din_40719".into(), ..Default::default() });
    assert!(problems(&prj).is_empty());
}

#[test]
fn converting_renames_the_devices_with_all_their_functions() {
    let mut prj = with("din_40719");
    put(&mut prj, "coil", "-K1");
    put(&mut prj, "main3", "-K1");
    put(&mut prj, "cb3", "-Q1");
    put(&mut prj, "coil", "-K2");
    put(&mut prj, "lamp", "-H1");
    let renames = convert(&mut prj, &LetterScheme { name: "iec_81346_2009".into(), ..Default::default() }).unwrap();
    assert_eq!(renames, vec![("-H1".to_string(), "-P1".to_string()), ("-K1".to_string(), "-Q2".to_string())], "-Q1 is taken by the circuit breaker");
    let tags: Vec<&str> = prj.pages[0].symbols.iter().map(|s| s.tag.as_str()).collect();
    assert_eq!(tags, ["-Q2", "-Q2", "-Q1", "-K2", "-P1"]);
    assert_eq!(prj.structures.letters.as_ref().map(|l| (l.name.as_str(), l.codes.len())), Some(("iec_81346_2009", 0)), "a built-in scheme is stored by its name");
    assert!(problems(&prj).is_empty());
}

#[test]
fn converting_two_devices_into_each_others_tags_keeps_them_apart() {
    let mut prj = project();
    put(&mut prj, "coil", "-K1");
    put(&mut prj, "coil", "-Q1");
    put(&mut prj, "main3", "-Q1");
    let codes = [("relay".to_string(), "Q".to_string()), ("contactor".to_string(), "K".to_string())].into();
    let renames = convert(&mut prj, &LetterScheme { name: "swapped".into(), codes, ..Default::default() }).unwrap();
    assert_eq!(renames.len(), 2);
    let tags: Vec<&str> = prj.pages[0].symbols.iter().map(|s| s.tag.as_str()).collect();
    assert_eq!(tags, ["-Q1", "-K1", "-K1"]);
    assert_eq!(prj.structures.letters.as_ref().map(|l| l.codes.len()), Some(2), "a plugin's scheme is stored with its codes");
}

#[test]
fn a_taken_tag_gets_the_next_free_number() {
    let mut prj = with("iec_81346_2019");
    put(&mut prj, "pb_no", "-SF1");
    put(&mut prj, "sel", "-SJ1");
    let to = LetterScheme { name: "mine".into(), codes: [("manual_switch".to_string(), "SF".to_string())].into(), ..Default::default() };
    assert_eq!(convert(&mut prj, &to).unwrap(), vec![("-SJ1".to_string(), "-SF2".to_string())]);
}

#[test]
fn a_released_page_stops_the_conversion() {
    let mut prj = with("din_40719");
    put(&mut prj, "lamp", "-H1");
    prj.pages[0].locked = true;
    let before = prj.clone();
    assert!(convert(&mut prj, &LetterScheme { name: "iec_81346_2009".into(), ..Default::default() }).is_err());
    assert_eq!(prj, before);
}

#[test]
fn installation_items_take_the_letters_of_the_scheme() {
    use openecraft_core::installation::{code, Kind};
    let prj = project();
    assert_eq!(code(&prj, Kind::Socket), "XD");
    let prj = with("iec_81346_2009");
    assert_eq!(code(&prj, Kind::Light), "E");
    let prj = with("iec_81346_2019");
    assert_eq!(code(&prj, Kind::Switch), "SJ");
}

#[test]
fn codes_are_set_class_by_class_in_a_scheme_of_the_project() {
    let mut prj = project();
    assert_eq!(set_code(&mut prj, "relay", Some("qa")), Ok(Some("QA".into())));
    assert_eq!(prj.structures.letters.as_ref().map(|l| (l.name.as_str(), l.codes.len())), Some((OWN, 1)));
    assert_eq!(title(&scheme(&prj).unwrap()), "Letter codes of the project");
    assert_eq!(letter(&prj, sym("coil").unwrap()), "QA");
    assert_eq!(letter(&prj, sym("pb_no").unwrap()), "S", "a class without a code: the letters of the symbol");
    set_code(&mut prj, "manual_switch", Some("SJ, SF")).unwrap();
    assert_eq!(letter(&prj, sym("pb_no").unwrap()), "SJ");
    assert_eq!(code_rows(&prj).iter().find(|r| r.class == "manual_switch").map(|r| (r.symbols.as_str(), r.code.as_deref())), Some(("S", Some("SJ|SF"))));
    assert!(set_code(&mut prj, "teleporter", Some("TP")).unwrap_err().contains("Unknown letter-code class"));
    assert!(set_code(&mut prj, "relay", Some("K1")).unwrap_err().contains("A to Z"));
    set_code(&mut prj, "relay", Some("")).unwrap();
    assert_eq!(letter(&prj, sym("coil").unwrap()), "K");
    set_code(&mut prj, "manual_switch", None).unwrap();
    assert_eq!(prj.structures.letters, None, "no code left: the letters of the symbols again");
}

#[test]
fn a_changed_code_starts_from_the_scheme_chosen_before() {
    let mut prj = with("iec_81346_2019");
    set_code(&mut prj, "contactor", Some("QA")).unwrap();
    assert_eq!(prj.structures.letters.as_ref().map(|l| l.name.as_str()), Some("iec_81346_2019"), "the same code changes nothing");
    set_code(&mut prj, "relay", Some("QA")).unwrap();
    let s = scheme(&prj).unwrap();
    assert_eq!((s.name.as_str(), s.codes.len()), (OWN, CLASSES.len()));
    assert_eq!((code(&s, "relay"), code(&s, "manual_switch"), code(&s, "power_supply")), (Some("QA"), Some("SJ"), Some("TC")));
    let mut prj = with("iec_81346_2009");
    set_code(&mut prj, "relay", Some("KF")).unwrap();
    assert!(scheme(&prj).unwrap().one_letter, "a scheme of one letter stays one");
}

#[test]
fn a_project_template_passes_its_codes_on() {
    let mut prj = project();
    for (class, code) in [("relay", "QA"), ("manual_switch", "SJ")] {
        set_code(&mut prj, class, Some(code)).unwrap();
    }
    let template = openecraft_core::project_templates::save_as(&prj, "Company", "");
    let (template, _) = openecraft_core::storage::join(&openecraft_core::storage::split(&template).unwrap()).unwrap();
    let mut prj = openecraft_core::project_templates::from_template(&template, "Line 1", "2026-12-01");
    let ctx = openecraft_core::ops::PlaceCtx::default();
    let coil = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, sym("coil").unwrap(), p(40.0, 40.0), 0, false);
    assert_eq!(coil.tag, "-QA1");
    prj.pages[0].symbols.push(coil);
    let pb = openecraft_core::ops::new_symbol(&mut prj, 0, &ctx, sym("pb_no").unwrap(), p(80.0, 40.0), 0, false);
    assert_eq!(pb.tag, "-SJ1");
}
