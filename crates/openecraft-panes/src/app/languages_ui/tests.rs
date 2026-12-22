use super::*;

#[test]
fn a_chosen_suggestion_takes_the_place_of_the_last_line_with_its_indent() {
    assert_eq!(with_last_line("Mot", "Motor"), "Motor");
    assert_eq!(with_last_line("Pump 1\n  Mot", "Motor"), "Pump 1\n  Motor");
    assert_eq!(with_last_line("", "Motor"), "Motor");
}

#[test]
fn a_longer_typed_text_is_looked_up_among_the_lines_the_shorter_one_matched() {
    let mut prj = openecraft_core::model::Project::default();
    prj.languages.targets = vec!["de".into()];
    prj.languages.set("Main motor", "de", "Hauptmotor");
    prj.languages.set("Pump", "de", "Pumpe");
    let session = Session::new(prj, None);
    translation::with_system_dictionary(translation::Dictionary::new(), || {
        let sizes = (session.prj.languages.dictionary.len(), 0);
        let mo = found_now(&session.prj, "mo", sizes, None);
        assert_eq!(*mo.lines, ["Main motor"]);
        assert_eq!(found_now(&session.prj, "Main m", sizes, Some(mo)).found[0].text, "Main motor");
        let none = Found { typed: "mo".into(), generation: 0, sizes, lines: std::sync::Arc::new(Vec::new()), found: std::sync::Arc::new(Vec::new()) };
        assert!(found_now(&session.prj, "mot", sizes, Some(none.clone())).found.is_empty(), "only the lines the shorter text matched are read");
        assert_eq!(found_now(&session.prj, "mot", (sizes.0 + 1, 0), Some(none.clone())).found.len(), 1, "a dictionary of another size is read again");
        assert_eq!(found_now(&session.prj, "pu", sizes, Some(none)).found.len(), 1, "a text that does not contain the earlier one is looked up in full");
    });
}
