use super::*;
// uses of the module
use crate::session::Session;
use openecraft_core::model::Project;
use openecraft_core::translation;
use openecraft_i18n::tr_fmt;

fn frame(session: &mut Session, st: &mut LanguagesUi) -> LanguagesOut {
    let ctx = egui::Context::default();
    let mut out = LanguagesOut::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        out = languages_pane(session, st, &[], ui);
    })
    .drop_without_applying_deltas();
    out
}

#[test]
fn drawing_the_languages_of_a_session_asks_for_nothing_and_changes_nothing() {
    let mut prj = Project::default();
    prj.languages.targets.push("de".into());
    prj.languages.dictionary.insert("Motor".into(), [("de".to_string(), "Motor".to_string())].into());
    let mut session = Session::new(prj, None);
    let (rev, langs) = (session.history.rev, session.prj.languages.clone());
    let mut st = LanguagesUi::default();
    assert_eq!(frame(&mut session, &mut st), LanguagesOut::default());
    assert_eq!(session.history.rev, rev);
    assert_eq!(session.prj.languages, langs);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn session_with_dictionary() -> Session {
    let mut prj = openecraft_core::sample::demo_project();
    prj.languages.targets.push("de".into());
    prj.languages.dictionary.insert("Unused line".into(), [("de".to_string(), "Unbenutzt".to_string())].into());
    Session::new(prj, None)
}

/// Runs `f`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let (before, rev) = (project(session), session.history.rev);
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

#[test]
fn drawing_twice_writes_nothing() {
    let mut session = session_with_dictionary();
    let (rev, before) = (session.history.rev, project(&session));
    let mut st = LanguagesUi::default();
    frame(&mut session, &mut st);
    frame(&mut session, &mut st);
    assert_eq!((session.history.rev, session.prj.writes()), (rev, 0));
    assert_eq!(project(&session), before);
    assert!(!session.has_open_ops());
}

#[test]
fn a_target_language_is_added_and_removed_in_one_step_each() {
    let mut session = session_with_dictionary();
    let mut st = LanguagesUi { new_lang: "fr".into(), ..Default::default() };
    assert_eq!(one_step(&mut session, |s| languages_step(s, &mut st, Step::AddTarget("fr".into()))), Ok(None));
    assert_eq!(session.prj.languages.targets, ["de", "fr"]);
    assert!(st.new_lang.is_empty(), "the field is emptied once the language is in");
    one_step(&mut session, |s| languages_step(s, &mut st, Step::RemoveTarget("de".into()))).unwrap();
    assert_eq!(session.prj.languages.targets, ["fr"]);
    assert!(session.prj.languages.dictionary.contains_key("Unused line"), "the translations stay");
}

#[test]
fn a_language_added_or_removed_meanwhile_is_refused_and_keeps_the_field() {
    let mut session = session_with_dictionary();
    let (before, rev) = (project(&session), session.history.rev);
    let mut st = LanguagesUi { new_lang: "de".into(), ..Default::default() };
    for step in [Step::AddTarget("de".into()), Step::AddTarget(session.prj.languages.source.clone()), Step::RemoveTarget("it".into())] {
        assert!(languages_step(&mut session, &mut st, step).is_err());
        assert_eq!(project(&session), before);
        assert_eq!(session.history.rev, rev, "no step recorded");
    }
    assert_eq!(st.new_lang, "de");
}

#[test]
fn collecting_and_cleaning_the_dictionary_are_one_step_each_with_their_counts() {
    let mut session = session_with_dictionary();
    let mut st = LanguagesUi::default();
    let n = translation::source_lines(&session.prj).len();
    let new = one_step(&mut session, |s| languages_step(s, &mut st, Step::Collect)).unwrap();
    assert_eq!(new, Some(tr_fmt!("{} new texts in the dictionary", n)));
    assert!(n > 0 && session.prj.languages.dictionary.contains_key("Unused line"));
    let cleaned = one_step(&mut session, |s| languages_step(s, &mut st, Step::RemoveUnused)).unwrap();
    assert_eq!(cleaned, Some(tr_fmt!("{} unused entries removed", 1)));
    assert!(!session.prj.languages.dictionary.contains_key("Unused line"));
    // Nothing left to do: the message says so and no step is recorded.
    let rev = session.history.rev;
    assert_eq!(languages_step(&mut session, &mut st, Step::RemoveUnused), Ok(Some(tr_fmt!("{} unused entries removed", 0))));
    assert_eq!(session.history.rev, rev);
}

#[test]
fn typing_in_the_dictionary_is_one_step_when_the_typing_ends() {
    let mut session = session_with_dictionary();
    let (before, rev) = (project(&session), session.history.rev);
    for text in ["Un", "Unbenutzte Zeile"] {
        let mut langs = session.prj.languages.clone();
        langs.dictionary.get_mut("Unused line").unwrap().insert("de".into(), text.into());
        open_languages(&mut session, langs).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.prj.languages.dictionary["Unused line"]["de"], "Unbenutzte Zeile");
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn the_source_language_is_typed_letter_by_letter() {
    let mut session = Session::new(Project::default(), None);
    let mut st = LanguagesUi::default();
    let source = session.prj.languages.source.clone();
    assert_ne!(source, "fr");
    let ctx = egui::Context::default();
    let mut frame = |events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), events, ..Default::default() };
        ctx.run_ui(input, |ui| {
            languages_pane(&mut session, &mut st, &[], ui);
        })
        .drop_without_applying_deltas();
        session.prj.languages.source.clone()
    };
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("languages_source_edit")));
    frame(Vec::new());
    let back = egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for _ in 0..source.len() {
        // What is left is no language code: the project keeps its own.
        assert_eq!(frame(vec![back.clone()]), source);
    }
    assert_eq!(frame(vec![egui::Event::Text("f".into())]), source);
    assert_eq!(frame(vec![egui::Event::Text("r".into())]), "fr");
}

#[test]
fn a_machine_translation_is_filled_as_one_step_marked_for_review() {
    let mut session = session_with_dictionary();
    let before = project(&session);
    let (rev, line) = (session.history.rev, translation::missing(&session.prj, "de")[0].clone());
    let made: std::collections::BTreeMap<String, String> = [(line.clone(), "[de] Zeile".to_string()), ("Unused line".into(), "Maschine".into())].into();
    let source = session.prj.languages.source.clone();
    let notice = machine_fill(&mut session, "de", &source, &made).unwrap();
    assert!(notice.starts_with("1 "), "{notice}");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert!(session.prj.languages.is_machine(&line, "de"));
    assert_eq!(session.prj.languages.dictionary["Unused line"]["de"], "Unbenutzt", "a translation of a person stays");
    assert!(machine_fill(&mut session, "fr", &source, &made).is_err(), "not a target language");
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn the_pane_with_a_translator_draws_without_asking_it() {
    let translator = openecraft_api::Translator {
        name: "never".into(),
        title: "Never".into(),
        help: "".into(),
        run: std::sync::Arc::new(|_, _, _| panic!("asked without a click")),
    };
    let mut session = session_with_dictionary();
    let mut st = LanguagesUi::default();
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |ui| {
        assert_eq!(languages_pane(&mut session, &mut st, std::slice::from_ref(&translator), ui), LanguagesOut::default());
    })
    .drop_without_applying_deltas();
    assert!(st.machine.is_none());
}

/// The answers of a job reach the project only for its lines that are still open, in the source language they were
/// asked in: another project opened or the source language changed meanwhile take nothing.
#[test]
fn a_machine_translation_fills_only_the_open_lines_of_the_languages_it_was_asked_in() {
    let mut session = session_with_dictionary();
    let source = session.prj.languages.source.clone();
    let line = translation::missing(&session.prj, "de")[0].clone();
    let made: std::collections::BTreeMap<String, String> = [(line.clone(), "[de] Zeile".to_string()), ("A line of another project".into(), "Fremd".into())].into();
    let before = project(&session);
    assert!(machine_fill(&mut session, "de", "xx", &made).is_err(), "asked in another source language");
    assert_eq!(project(&session), before);
    machine_fill(&mut session, "de", &source, &made).unwrap();
    assert_eq!(session.prj.languages.lookup(&line, "de"), Some("[de] Zeile"));
    assert!(!session.prj.languages.dictionary.contains_key("A line of another project"), "not a line of this project");
}

/// The command `machine_translate` of the Plugin commands pane asks the pane, which checks the request before it runs it.
#[test]
fn a_machine_translation_asked_by_the_command_is_checked_by_the_pane() {
    let translator = openecraft_api::Translator {
        name: "never".into(),
        title: "Never".into(),
        help: "".into(),
        run: std::sync::Arc::new(|_, _, _| panic!("asked for a wrong request")),
    };
    let mut session = session_with_dictionary();
    let mut st = LanguagesUi::default();
    let ctx = egui::Context::default();
    for (lang, name, error) in [("fr", "", "fr"), ("de", "deepl", "deepl")] {
        st.asked = Some((lang.into(), name.into()));
        // egui may run the frame more than once (a discarded first pass): the request is taken in the first.
        let mut errors = Vec::new();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            errors.extend(languages_pane(&mut session, &mut st, std::slice::from_ref(&translator), ui).errors);
        })
        .drop_without_applying_deltas();
        assert!(errors.iter().any(|e| e.contains(error)), "{errors:?}");
        assert!(st.asked.is_none() && st.machine.is_none());
    }
}
