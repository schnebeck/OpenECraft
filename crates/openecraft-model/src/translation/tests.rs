use super::*;
use crate::model::properties::{ObjectClass, PropDef};
use crate::model::{Page, PageKind, SymbolInst};

fn project() -> Project {
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.languages.targets = vec!["de".into(), "fr".into()];
    let mut pg = Page::new(7, "1", "Motor", PageKind::Schematic);
    pg.symbols.push(SymbolInst { id: 3, function_text: "Motor\nPump 1".into(), ..Default::default() });
    pg.symbols[0].values.insert("user.note".into(), "Keep dry".into());
    pg.symbols[0].values.insert("user.code".into(), "AB".into());
    prj.pages.push(pg);
    prj.property_db.properties.push(PropDef { key: "user.note".into(), name: "Note".into(), class: ObjectClass::Function, translate: true, ..Default::default() });
    prj.property_db.properties.push(PropDef { key: "user.code".into(), name: "Code".into(), class: ObjectClass::Function, ..Default::default() });
    set(&mut prj, "Motor", "de", "Motor");
    prj
}

#[test]
fn the_missing_words_of_each_language_are_the_lines_without_a_translation_with_their_places() {
    let prj = project();
    let de = missing_words(&prj, "de");
    assert_eq!(de.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Keep dry", "Pump 1"], "Motor has a German translation, a value without the Translate flag is no text");
    assert_eq!(de[0].places, [Place { kind: "symbol", page: Some(7), object: "3".into(), field: "user.note".into() }]);
    let fr = missing_words(&prj, "fr");
    let motor = fr.iter().find(|m| m.text == "Motor").unwrap();
    assert_eq!(motor.places.iter().map(|p| (p.kind, p.field.as_str())).collect::<Vec<_>>(), [("page", "description"), ("symbol", "function_text")]);
    assert!(missing_words(&prj, "en").is_empty(), "the source language misses nothing");
    assert_eq!(missing(&prj, "fr"), fr.iter().map(|m| m.text.clone()).collect::<Vec<_>>());
}

#[test]
fn the_missing_words_follow_an_edit_of_a_text_and_of_the_dictionary() {
    let mut prj = project();
    prj.pages[0].symbols[0].function_text = "Motor\nPump 2".into();
    assert!(missing_words(&prj, "de").iter().any(|m| m.text == "Pump 2"));
    assert!(!missing_words(&prj, "de").iter().any(|m| m.text == "Pump 1"));
    set(&mut prj, "Pump 2", "de", "Pumpe 2");
    assert!(!missing_words(&prj, "de").iter().any(|m| m.text == "Pump 2"));
}

#[test]
fn a_value_with_the_translate_flag_is_put_out_in_the_language() {
    let mut prj = project();
    set(&mut prj, "Keep dry", "de", "Trocken halten");
    assert_eq!(translated(&prj, "de").pages[0].symbols[0].values["user.note"], "Trocken halten");
    assert_eq!(translated(&prj, "de").pages[0].symbols[0].values["user.code"], "AB");
}

#[test]
fn the_missing_words_name_what_the_system_dictionary_has_and_take_system_copies_it() {
    let system = dictionary_from_csv("en\tde_DE\tfr_FR\nPump 1\tPumpe 1\t\nKeep dry\t\tGarder au sec\n").unwrap();
    assert_eq!(system["Pump 1"]["de-de"], "Pumpe 1", "codes with a region are read as such");
    let mut prj = project();
    with_system_dictionary(system.clone(), || {
        let de = missing_words(&prj, "de");
        assert_eq!(de.iter().map(|m| (m.text.as_str(), m.system.as_deref())).collect::<Vec<_>>(), [("Keep dry", None), ("Pump 1", Some("Pumpe 1"))], "a line stays missing until the project has it");
        assert_eq!(take_system(&mut prj), 2, "Pump 1 into German, Keep dry into French");
        assert_eq!(missing(&prj, "de"), ["Keep dry"]);
        assert_eq!(prj.languages.lookup("Keep dry", "fr"), Some("Garder au sec"));
    });
    assert!(missing_words(&prj, "de")[0].system.is_none(), "without the dictionary installed there is none");
    assert_eq!(dictionary_from_csv(&dictionary_to_csv(&system, "en")).unwrap(), system);
}

#[test]
fn the_system_dictionary_keeps_the_language_of_its_lines_and_serves_only_that_source() {
    let system = dictionary_from_csv("de;en;fr\nGift;Poison;Poison\nMotor;Motor;Moteur\n").unwrap();
    assert_eq!(system["Gift"]["de"], "Gift", "the language of the first column stays with the line");
    assert!(dictionary_to_csv(&system, "source").starts_with("source;de;en;fr\n"), "and in the file");
    assert_eq!(suggestion(&system, "Gift", "en", "fr"), None, "an English line spelt like a German one");
    assert_eq!(suggestion(&system, "Gift", "de", "fr").as_deref(), Some("Poison"));
    assert_eq!(suggestion(&system, "Motor", "en", "fr").as_deref(), Some("Moteur"), "the line is English too");
    let unnamed = dictionary_from_csv("source;fr\nGift;Cadeau\n").unwrap();
    assert_eq!(suggestion(&unnamed, "Gift", "en", "fr").as_deref(), Some("Cadeau"), "a file without the language of its lines serves every one");
    let mut dict = Dictionary::new();
    assert_eq!(merge(&mut dict, system), 2, "lines, not columns");
    assert_eq!(merge(&mut dict, dictionary_from_csv("en;de\nPump;\n").unwrap()), 0);
    assert!(!dict.contains_key("Pump"), "a line without a translation is left out");
}

#[test]
fn a_fill_takes_only_missing_lines_marks_them_machine_made_and_a_person_clears_the_mark() {
    let mut prj = project();
    set(&mut prj, "Motor", "de", "Motor");
    let made = BTreeMap::from([("Motor".to_string(), "Maschine".to_string()), ("Pump 1".to_string(), "Pumpe 1".to_string()), ("Keep dry".to_string(), " ".to_string())]);
    assert_eq!(fill(&mut prj, "de", &made), (1, 2), "a translation of a person and an empty one are skipped");
    assert_eq!(prj.languages.lookup("Motor", "de"), Some("Motor"));
    assert!(prj.languages.is_machine("Pump 1", "de") && !prj.languages.is_machine("Motor", "de"));
    let json = serde_json::to_value(&prj.languages).unwrap();
    assert_eq!(json["machine"], serde_json::json!({ "Pump 1": ["de"] }));
    assert_eq!(serde_json::from_value::<Languages>(json).unwrap(), prj.languages);
    set(&mut prj, "Pump 1", "de", "Pumpe 1");
    assert!(prj.languages.machine.is_empty(), "set again by a person");
    assert!(serde_json::to_value(&prj.languages).unwrap().get("machine").is_none(), "left out of the file when empty");
    fill(&mut prj, "fr", &BTreeMap::from([("Gone".to_string(), "Parti".to_string())]));
    remove_unused(&mut prj);
    assert!(prj.languages.machine.is_empty(), "the mark goes with its entry");
}

#[test]
fn suggestions_match_the_typed_text_in_both_dictionaries_beginnings_first() {
    let mut prj = project();
    set(&mut prj, "Main motor", "fr", "Moteur principal");
    set(&mut prj, "Pump 1", "de", "Pumpe 1");
    prj.languages.dictionary.insert("Motor brake".into(), BTreeMap::new());
    let system = dictionary_from_csv("en;de;fr;es\nMotor;Motor;Moteur;Motor\nMotor cover;Motorhaube;;\nValve;Ventil;Vanne;\n").unwrap();
    with_system_dictionary(system, || {
        let all = suggestions(&prj, " MOT", 10);
        let texts: Vec<&str> = all.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["Motor", "Motor cover", "Main motor"], "beginnings first, case ignored; a line without a translation is none");
        assert_eq!(all[0].translations, BTreeMap::from([("de".into(), "Motor".into()), ("fr".into(), "Moteur".into())]), "the project's German, the system's French, no Spanish target");
        assert!(!all[0].system && all[1].system && !all[2].system);
        assert_eq!(suggestions(&prj, "mot", 2).len(), 2, "the limit");
        assert!(suggestions(&prj, "  ", 10).is_empty());
        let mut taken = prj.languages.clone();
        assert_eq!(take(&mut taken, &all[0]), 1, "only the French one is new");
        assert_eq!(taken.lookup("Motor", "fr"), Some("Moteur"));
        assert_eq!(take(&mut taken, &all[0]), 0);
    });
}

#[test]
fn a_longer_typed_text_is_matched_among_the_lines_the_shorter_one_found() {
    let mut prj = project();
    set(&mut prj, "Main motor", "de", "Hauptmotor");
    set(&mut prj, "Pump 1", "de", "Pumpe 1");
    let system = dictionary_from_csv("en;de\nMotor cover;Motorhaube\nValve;Ventil\n").unwrap();
    with_system_dictionary(system, || {
        let (all, lines) = suggestions_within(&prj, "mo", 10, None);
        assert_eq!(lines, ["Main motor", "Motor", "Motor cover"], "the lines of both dictionaries that match, without the others");
        assert_eq!(all, suggestions(&prj, "mo", 10));
        let (narrow, fewer) = suggestions_within(&prj, "motor c", 10, Some(lines.as_slice()));
        assert_eq!(narrow, suggestions(&prj, "motor c", 10), "the same as a search of the whole dictionaries");
        assert_eq!(fewer, ["Motor cover"]);
        assert!(suggestions_within(&prj, "pump", 10, Some(lines.as_slice())).0.is_empty(), "only the lines given are read");
    });
}
