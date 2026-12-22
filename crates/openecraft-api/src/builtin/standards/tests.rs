use super::*;
use crate::builtin::testing::*;
use openecraft_core::analysis::Analysis;

fn standards_issues(s: &Session) -> Vec<openecraft_core::issue::Issue> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.check == "standards").collect()
}

fn frame_names(s: &mut Session) -> Vec<String> {
    let listed = run(s, "list_frames", json!({})).unwrap();
    listed["frames"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_list_pins_and_items_of_standards_are_commands() {
    let mut s = demo_session();
    assert_eq!(run(&mut s, "list_standards", json!({})).unwrap()["order"], json!(["general"]));
    run(&mut s, "set_frame", json!({ "name": "Client" })).unwrap();
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap()["standard"], "general");

    // Only into a standard of the list: a name no list has would hold the item unused.
    let refused = run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "IEC" })).unwrap_err();
    assert!(refused.contains("iec") && refused.contains("general"), "{refused}");
    assert!(s.project().unwrap().standards.libraries.is_empty());
    let shown = run(&mut s, "set_standards", json!({ "order": "IEC, iec, general" })).unwrap();
    assert_eq!(shown["order"], json!(["iec", "general"]));
    run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "IEC" })).unwrap();
    let shown = run(&mut s, "list_standards", json!({})).unwrap();
    assert_eq!(shown["items"], json!({ "iec": { "plot_frame": 1 } }));
    let resolved = run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap();
    assert_eq!((resolved["standard"].clone(), resolved["in"].clone()), (json!("iec"), json!(["iec", "general"])));
    assert_eq!(frame_names(&mut s).iter().filter(|n| *n == "Client").count(), 1);
    // General's copy is shadowed: editing or deleting it is refused, naming the standard.
    let refused = run(&mut s, "set_frame", json!({ "name": "Client", "paper": "A2" })).unwrap_err();
    assert!(refused.contains("iec"), "{refused}");
    assert!(run(&mut s, "delete_frame", json!({ "name": "Client" })).is_err());

    // Pinned to General, it stays there; unpinned, it follows the list again.
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "general" })).unwrap();
    let resolved = run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap();
    assert_eq!((resolved["standard"].clone(), resolved["pinned"].clone()), (json!("general"), json!(true)));
    run(&mut s, "set_frame", json!({ "name": "Client", "paper": "A2" })).unwrap();
    let shown = run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "" })).unwrap();
    assert_eq!(shown["pins"], json!({}));
    // Only to a standard of the kind's list that has the item.
    assert!(run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "nfpa" })).unwrap_err().contains("nfpa"));
    assert!(run(&mut s, "pin_library_item", json!({ "kind": "macro", "key": "Client", "standard": "iec" })).is_err());

    // A kind with a list of its own; General alone; back to the project's list.
    let shown = run(&mut s, "set_standards", json!({ "order": "acme", "kind": "plot_frame" })).unwrap();
    assert_eq!(shown["kinds"], json!({ "plot_frame": ["acme", "general"] }));
    let shown = run(&mut s, "set_standards", json!({ "order": "general", "kind": "plot_frame" })).unwrap();
    assert_eq!(shown["kinds"], json!({ "plot_frame": ["general"] }));
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap()["standard"], "general");
    let shown = run(&mut s, "set_standards", json!({ "order": " ", "kind": "plot_frame" })).unwrap();
    assert_eq!(shown["kinds"], json!({}));

    // Removed from IEC, the frame resolves from General again, its pin goes, and IEC, empty, too.
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "iec" })).unwrap();
    run(&mut s, "remove_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "iec" })).unwrap();
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap()["standard"], "general");
    let prj = s.project().unwrap();
    assert!(prj.standards.libraries.is_empty() && prj.standards.pins.is_empty());

    // Refused: General anywhere but last, kinds a standard cannot hold yet, unknown kinds,
    // names that are no folder names, the items of General, items that are nowhere.
    assert!(run(&mut s, "set_standards", json!({ "order": "acme, general, nfpa" })).unwrap_err().contains("General"));
    for kind in ["part", "dictionary", "report_scheme", "property"] {
        let refused = run(&mut s, "copy_library_item", json!({ "kind": kind, "key": "x", "standard": "iec" })).unwrap_err();
        assert!(refused.contains("plot_frame"), "{kind}: {refused}");
        assert!(run(&mut s, "set_standards", json!({ "order": "iec", "kind": kind })).is_err(), "{kind}");
    }
    assert!(run(&mut s, "resolve_library_item", json!({ "kind": "gadget", "key": "Client" })).is_err());
    assert!(run(&mut s, "set_standards", json!({ "order": "a/b" })).is_err());
    assert!(run(&mut s, "set_standards", json!({ "order": "con" })).is_err());
    assert!(run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "general" })).is_err());
    assert!(run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "no such frame", "standard": "iec" })).is_err());
    assert!(run(&mut s, "remove_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "iec" })).is_err());
}

#[test]
fn macros_and_templates_of_a_standard_are_used_and_not_edited_in_general() {
    let mut s = demo_session();
    let page = s.project().unwrap().pages[0].name.clone();
    run(&mut s, "save_page_template", json!({ "page": page, "name": "Motor page" })).unwrap();
    run(&mut s, "set_standards", json!({ "order": "acme" })).unwrap();
    run(&mut s, "copy_library_item", json!({ "kind": "page_template", "key": "Motor page", "standard": "acme" })).unwrap();
    let listed = run(&mut s, "list_page_templates", json!({})).unwrap();
    let motor = listed.as_array().unwrap().iter().find(|t| t["name"] == "Motor page").unwrap().clone();
    assert_eq!((motor["standard"].clone(), motor["builtin"].clone()), (json!("acme"), json!(false)));
    assert!(run(&mut s, "save_page_template", json!({ "page": page, "name": "Motor page" })).is_err());
    assert!(run(&mut s, "delete_page_template", json!({ "name": "Motor page" })).is_err());

    // A macro only ACME has is offered with the project's.
    let mut acme = s.project().unwrap().standards.libraries["acme"].clone();
    acme.macros.push(serde_json::from_value(json!({ "name": "ACME rail", "description": "acme" })).unwrap());
    s.project_mut().unwrap().standards.libraries.insert("acme".into(), acme);
    let macros = run(&mut s, "list_panel_macros", json!({})).unwrap();
    assert!(macros.as_array().unwrap().iter().any(|m| m["name"] == "ACME rail"));
    let prj = s.project_mut().unwrap();
    assert!(openecraft_core::panel::save_macro(prj, serde_json::from_value(json!({ "name": "ACME rail" })).unwrap()).is_err());
    assert!(openecraft_core::panel::remove_macro(prj, "ACME rail").is_err());
    assert!(openecraft_core::panel::save_macro(prj, serde_json::from_value(json!({ "name": "Own rail" })).unwrap()).is_ok());
}

#[test]
fn the_check_lists_used_items_from_standards_further_down() {
    let mut s = demo_session();
    for name in ["F1", "F2"] {
        run(&mut s, "set_frame", json!({ "name": name })).unwrap();
    }
    assert!(standards_issues(&s).is_empty());
    run(&mut s, "set_standards", json!({ "order": "nfpa, iec" })).unwrap();
    // The symbols keep General alone, so that only the frames are named.
    run(&mut s, "set_standards", json!({ "order": "general", "kind": "symbol" })).unwrap();
    run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "F1", "standard": "nfpa" })).unwrap();
    run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "F2", "standard": "iec" })).unwrap();
    // F2 of IEC comes from further down the list than NFPA, but no page uses it.
    assert!(standards_issues(&s).is_empty());
    run(&mut s, "set_default_frame", json!({ "name": "F2" })).unwrap();
    let found = standards_issues(&s);
    assert_eq!(found.len(), 1, "{found:?}");
    let message = found[0].message();
    assert!(message.contains("F2") && message.contains("iec") && message.contains("nfpa") && message.contains("Plot frame"), "{message}");
    assert_eq!(found[0].severity, openecraft_core::issue::Severity::Warning);
    // Pinned on purpose, or with IEC first: quiet about it.
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "F2", "standard": "iec" })).unwrap();
    assert!(standards_issues(&s).is_empty());
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "F2", "standard": "" })).unwrap();
    run(&mut s, "set_standards", json!({ "order": "iec, nfpa" })).unwrap();
    assert!(standards_issues(&s).is_empty());
    run(&mut s, "set_default_frame", json!({ "name": "F1" })).unwrap();
    let found = standards_issues(&s);
    assert_eq!(found.len(), 1);
    assert!(found[0].message().contains("F1"));
}

#[test]
fn changes_that_leave_pages_without_their_frame_are_refused_naming_the_pages() {
    let mut s = demo_session();
    // A frame only IEC has, used by a page.
    let mut prj = s.project().unwrap().clone();
    let mut frame = openecraft_core::frame::find(&prj, openecraft_core::frame::DEFAULT);
    frame.name = "Iec frame".into();
    prj.standards.libraries.entry("iec".into()).or_default().plot_frame.push(frame);
    prj.standards.order = vec!["iec".into()];
    prj.pages[1].frame = "Iec frame".into();
    let page = prj.pages[1].name.clone();
    *s.project_mut().unwrap() = prj;
    let before = s.project().unwrap().standards.clone();
    for (command, args) in [
        ("remove_library_item", json!({ "kind": "plot_frame", "key": "Iec frame", "standard": "iec" })),
        ("set_standards", json!({ "order": "general" })),
        ("set_standards", json!({ "order": "nfpa", "kind": "plot_frame" })),
    ] {
        let refused = run(&mut s, command, args).unwrap_err();
        assert!(refused.contains("Iec frame") && refused.contains(&page), "{command}: {refused}");
        assert_eq!(s.project().unwrap().standards, before, "{command} changed nothing");
    }
    // A change that keeps the frame found is taken.
    run(&mut s, "set_standards", json!({ "order": "nfpa, iec" })).unwrap();
}

#[test]
fn keys_are_trimmed_unpins_need_a_pin_and_an_order_of_commas_is_none() {
    let mut s = demo_session();
    run(&mut s, "set_frame", json!({ "name": "Client" })).unwrap();
    run(&mut s, "set_standards", json!({ "order": "iec" })).unwrap();
    run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": " Client ", "standard": "iec" })).unwrap();
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": " Client " })).unwrap()["standard"], "iec");
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": " Client ", "standard": "general" })).unwrap();
    assert_eq!(s.project().unwrap().standards.pins["plot_frame"]["Client"], "general");
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client ", "standard": "" })).unwrap();
    let refused = run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "" })).unwrap_err();
    assert!(refused.contains("Client"), "{refused}");
    run(&mut s, "remove_library_item", json!({ "kind": "plot_frame", "key": " Client ", "standard": "iec" })).unwrap();
    assert!(s.project().unwrap().standards.libraries.is_empty());
    // An order of commas alone is General alone, as an empty one.
    let shown = run(&mut s, "set_standards", json!({ "order": " , ,", "kind": "plot_frame" })).unwrap();
    assert_eq!(shown["kinds"], json!({}));
    let shown = run(&mut s, "set_standards", json!({ "order": "," })).unwrap();
    assert_eq!(shown["order"], json!(["general"]));
}

#[test]
fn names_read_from_a_file_are_those_the_commands_use() {
    let mut prj = openecraft_core::sample::demo_project();
    let frame = openecraft_core::frame::PlotFrame { name: "Client".into(), ..Default::default() };
    prj.standards.libraries.entry("ACME".into()).or_default().plot_frame.push(frame.clone());
    prj.standards.libraries.entry(" acme ".into()).or_default().plot_frame.push(openecraft_core::frame::PlotFrame { name: "Other".into(), ..frame.clone() });
    prj.standards.libraries.entry("general".into()).or_default().plot_frame.push(frame);
    prj.standards.order = vec!["ACME".into(), "a/b".into(), "acme".into()];
    prj.standards.pins.entry("plot_frame".into()).or_default().insert("Client".into(), "ACME".into());
    let mut s = with_project(prj);
    let shown = run(&mut s, "list_standards", json!({})).unwrap();
    assert_eq!(shown["order"], json!(["acme", "general"]));
    assert_eq!(shown["pins"], json!({ "plot_frame": { "Client": "acme" } }));
    assert_eq!(shown["items"]["acme"], json!({ "plot_frame": 2 }));
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap()["standard"], "acme");
    run(&mut s, "remove_library_item", json!({ "kind": "plot_frame", "key": "Other", "standard": "ACME" })).unwrap();
}

#[test]
fn deleting_generals_item_drops_its_pin_to_general() {
    let mut s = demo_session();
    run(&mut s, "set_frame", json!({ "name": "Client" })).unwrap();
    run(&mut s, "set_standards", json!({ "order": "iec" })).unwrap();
    run(&mut s, "copy_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "iec" })).unwrap();
    run(&mut s, "pin_library_item", json!({ "kind": "plot_frame", "key": "Client", "standard": "general" })).unwrap();
    run(&mut s, "delete_frame", json!({ "name": "Client" })).unwrap();
    assert!(s.project().unwrap().standards.pins.is_empty());
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "plot_frame", "key": "Client" })).unwrap()["standard"], "iec");
}

#[test]
fn generals_master_library_is_set_and_taken_back() {
    let mut s = demo_session();
    assert_eq!(run(&mut s, "list_standards", json!({})).unwrap()["masters"], json!({}));
    let shown = run(&mut s, "set_library_master", json!({ "folder": " //share/company/library " })).unwrap();
    assert_eq!(shown["masters"], json!({ "general": "//share/company/library" }));
    assert_eq!(s.project().unwrap().standards.master(GENERAL), Some("//share/company/library"));
    run(&mut s, "set_library_master", json!({ "folder": "" })).unwrap();
    assert!(s.project().unwrap().standards.masters.is_empty());
}

#[test]
fn setting_the_master_library_is_a_typed_step() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    assert!(crate::builtin::TYPED.contains(&"set_library_master") && p.command("set_library_master").unwrap().ctx.is_some());
    let set = step(&p, &prj, "set_library_master", json!({ "folder": "//share/company/library" }), true, &[]);
    assert_eq!(set.standards.master(GENERAL), Some("//share/company/library"));
    step(&p, &set, "set_library_master", json!({ "folder": "" }), true, &[]);
}

#[test]
fn symbols_are_listed_pinned_and_resolved_through_the_standards() {
    let mut s = demo_session();
    let shown = run(&mut s, "set_standards", json!({ "order": "nfpa", "kind": "symbol" })).unwrap();
    assert_eq!(shown["kinds"], json!({ "symbol": ["nfpa", "general"] }));
    let resolved = run(&mut s, "resolve_library_item", json!({ "kind": "symbol", "key": "coil" })).unwrap();
    assert_eq!((resolved["standard"].clone(), resolved["in"].clone()), (json!("nfpa"), json!(["iec", "nfpa"])));
    assert_eq!(run(&mut s, "resolve_library_item", json!({ "kind": "symbol", "key": "term" })).unwrap()["standard"], "iec");
    // An IEC symbol in a project of NFPA is named by the check.
    let prj = s.project().unwrap();
    if prj.pages.iter().flat_map(|p| &p.symbols).any(|x| x.sym == "term") {
        assert!(standards_issues(&s).iter().any(|i| i.message().contains("term")), "{:?}", standards_issues(&s));
    }
    // Pinned only to a standard of the list that draws it.
    assert!(run(&mut s, "pin_library_item", json!({ "kind": "symbol", "key": "coil", "standard": "iec" })).unwrap_err().contains("iec"));
    run(&mut s, "set_standards", json!({ "order": "nfpa, iec", "kind": "symbol" })).unwrap();
    assert!(run(&mut s, "pin_library_item", json!({ "kind": "symbol", "key": "term", "standard": "nfpa" })).is_err());
    run(&mut s, "pin_library_item", json!({ "kind": "symbol", "key": "coil", "standard": "iec" })).unwrap();
    let resolved = run(&mut s, "resolve_library_item", json!({ "kind": "symbol", "key": "coil" })).unwrap();
    assert_eq!((resolved["standard"].clone(), resolved["pinned"].clone()), (json!("iec"), json!(true)));
    // The shipped drawings cannot be copied or removed.
    assert!(run(&mut s, "copy_library_item", json!({ "kind": "symbol", "key": "coil", "standard": "nfpa" })).is_err());
    assert!(run(&mut s, "remove_library_item", json!({ "kind": "symbol", "key": "coil", "standard": "nfpa" })).is_err());
    assert!(run(&mut s, "pin_library_item", json!({ "kind": "part", "key": "x", "standard": "iec" })).is_err());
}

#[test]
fn adopting_the_keys_of_a_standard_is_a_command() {
    let (p, _) = crate::builtin::step_testing::setup();
    assert!(crate::builtin::TYPED.contains(&"adopt_standard_keys") && p.command("adopt_standard_keys").unwrap().ctx.is_some());
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "ch_term", "x": 380, "y": 240 })).unwrap();
    let plain = s.project().unwrap().pages.iter().flat_map(|p| &p.symbols).any(|x| x.sym == "term");
    let done = run(&mut s, "adopt_standard_keys", json!({}));
    if plain {
        assert!(done.unwrap_err().contains("ch"), "a plain terminal of the demo would turn square");
    } else {
        let done = done.unwrap();
        assert_eq!(done["rewritten"], json!({ "ch_term": 1 }));
        assert_eq!(done["standards"]["kinds"], json!({ "symbol": ["ch", "general"] }));
    }
}

#[test]
fn the_master_library_is_followed_only_while_it_is_set() {
    let mut s = demo_session();
    assert!(run(&mut s, "set_library_follow", json!({ "mode": "apply" })).unwrap_err().contains("set_library_master"), "nothing to follow");
    assert!(run(&mut s, "set_library_follow", json!({ "mode": "always" })).is_err());
    run(&mut s, "set_library_master", json!({ "folder": "//share/company/library" })).unwrap();
    assert!(!s.project().unwrap().standards.follows(GENERAL), "offered by default");
    let shown = run(&mut s, "set_library_follow", json!({ "mode": "apply" })).unwrap();
    assert_eq!(shown["followed"], json!(["general"]));
    assert!(s.project().unwrap().standards.follows(GENERAL));
    run(&mut s, "set_library_follow", json!({ "mode": "offer" })).unwrap();
    assert!(!s.project().unwrap().standards.follows(GENERAL));
    // Taking the master back takes the follow mode with it.
    run(&mut s, "set_library_follow", json!({ "mode": "apply" })).unwrap();
    run(&mut s, "set_library_master", json!({ "folder": "" })).unwrap();
    assert!(s.project().unwrap().standards.followed.is_empty());
}

#[test]
fn setting_the_follow_mode_is_a_typed_step() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    assert!(crate::builtin::TYPED.contains(&"set_library_follow") && p.command("set_library_follow").unwrap().ctx.is_some());
    let set = step(&p, &prj, "set_library_master", json!({ "folder": "//share/company/library" }), true, &[]);
    let followed = step(&p, &set, "set_library_follow", json!({ "mode": "apply" }), true, &[]);
    assert!(followed.standards.follows(GENERAL));
    step(&p, &followed, "set_library_follow", json!({ "mode": "offer" }), true, &[]);
}

#[test]
fn the_us_conventions_are_a_command() {
    let mut s = demo_session();
    assert!(!openecraft_core::us::inches(s.project().unwrap()));
    let shown = run(&mut s, "adopt_us_conventions", json!({})).unwrap();
    assert_eq!((shown["units"].as_str(), shown["standards"]["order"][0].as_str()), (Some("in"), Some("nfpa")));
    let prj = s.project().unwrap();
    assert!(openecraft_core::us::inches(prj));
    assert_eq!(prj.forms.default_frame, openecraft_core::frame::LADDER);
    assert!(frame_names(&mut s).iter().any(|n| n == openecraft_core::frame::LADDER), "the ladder frame is a built-in one");
}
