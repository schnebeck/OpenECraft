use super::*;
use openecraft_core::model::Project;

fn device_list() -> Merger {
    openecraft_formats::importers::mergers().into_iter().find(|m| m.name == "device_list").unwrap()
}

fn preview(session: &Session, csv: &str) -> ImportPreviewUi {
    let mut st = ImportPreviewUi::default();
    st.set_file(device_list(), "devices.csv", csv.as_bytes().to_vec());
    st.texts[0] = "erp".into();
    st.refresh(session);
    st
}

const LIST: &str = "tag;id;description\n-K1;4711;Main contactor\n-F1;4712;Breaker\n";

#[test]
fn new_and_changed_rows_are_ticked_and_applied_as_one_step() {
    let mut session = Session::new(Project::default(), None);
    let mut st = preview(&session, LIST);
    assert!(st.open);
    assert_eq!(st.checked, BTreeSet::from(["-F1".to_string(), "-K1".to_string()]));
    st.checked.remove("-F1");
    let rev = session.history.rev;
    let msg = st.apply(&mut session).unwrap();
    assert!(msg.contains("1 of 2"), "{msg}");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, "import_into");
    assert_eq!(session.prj.devices.get("-K1").unwrap().description, "Main contactor");
    assert!(session.prj.devices.get("-F1").is_none(), "an unticked row is not imported");
    session.undo();
    assert!(session.prj.devices.get("-K1").is_none() && session.prj.foreign_keys.is_empty());
}

#[test]
fn the_preview_follows_the_project_and_keeps_the_ticks() {
    let mut session = Session::new(Project::default(), None);
    let mut st = preview(&session, LIST);
    st.checked.remove("-F1");
    edit_copy(&mut session, "set_device", |prj| {
        prj.devices.entry("-K1".into()).or_default().description = "Main contactor".into();
        prj.sync_device_ids();
        Ok(())
    })
    .unwrap();
    assert!(st.apply(&mut session).is_err(), "a preview of an older project is not applied");
    st.refresh(&session);
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    let k1 = p.rows.iter().find(|r| r.key == "-K1").unwrap();
    assert_eq!((k1.action, k1.records_key), (Action::Unchanged, true), "found by its tag, it gets the ID");
    assert_eq!(st.checked, BTreeSet::from(["-K1".to_string()]), "the untick of -F1 stays");
}

#[test]
fn ambiguous_rows_cannot_be_ticked_and_a_bad_file_says_why() {
    let session = Session::new(Project::default(), None);
    let st = preview(&session, "tag;id\n-K1;1\n-K1;2\n");
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(p.rows[1].action, Action::Ambiguous);
    assert!(!selectable(&p.rows[1]));
    assert_eq!(st.checked.len(), 1);
    let bad = preview(&session, "name;id\nx;1\n");
    assert!(matches!(bad.proposal, Some(Err(_))));
}

#[test]
fn the_file_is_read_again_only_for_other_parameters() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let mut reg = openecraft_api::Registry::default();
    reg.merger("counted_list", "Counted list", &["csv"], device_list().params, move |bytes, a| {
        counted.fetch_add(1, Ordering::SeqCst);
        (device_list().run)(bytes, a)
    });
    let mut session = Session::new(Project::default(), None);
    let mut st = ImportPreviewUi::default();
    st.set_file(reg.mergers.pop().unwrap(), "devices.csv", LIST.as_bytes().to_vec());
    st.texts[0] = "erp".into();
    st.refresh(&session);
    for tag in ["-K1", "-K2"] {
        edit_copy(&mut session, "set_device", |prj| {
            prj.devices.entry(tag.into()).or_default();
            prj.sync_device_ids();
            Ok(())
        })
        .unwrap();
        st.refresh(&session);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1, "an edit of the project only matches the records again");
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(p.rows.iter().find(|r| r.key == "-K1").unwrap().matched, Some(interchange::Matched::Key), "matched against the edited project");
    st.dirty = true;
    st.refresh(&session);
    assert_eq!(calls.load(Ordering::SeqCst), 1, "a parameter committed with the same value reads nothing");
    st.texts[0] = "plm".into();
    assert!(st.apply(&mut session).is_err(), "a parameter typed but not read yet");
    st.dirty = true;
    st.refresh(&session);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(st.proposal.as_ref().unwrap().as_ref().unwrap().system, "plm");
}

#[test]
fn another_import_of_the_extension_reads_the_file_again() {
    let mut reg = openecraft_api::Registry::default();
    // Reads the second column as the tag.
    reg.merger("swapped_list", "Swapped list", &["csv"], vec![], |bytes, a| {
        let text = String::from_utf8_lossy(bytes).replacen("tag;id", "id;tag", 1);
        let mut args = a.0.clone();
        args.insert("system".into(), "swapped".into());
        (device_list().run)(text.as_bytes(), &Args(&args))
    });
    let session = Session::new(Project::default(), None);
    let mut st = ImportPreviewUi::default();
    st.set_file_of(vec![device_list(), reg.mergers.pop().unwrap()], "devices.csv", LIST.as_bytes().to_vec());
    st.texts[0] = "erp".into();
    st.refresh(&session);
    assert_eq!(st.merger_name(), Some("device_list"), "the first import reads the file");
    assert!(st.checked.contains("-K1"));
    st.choose_merger("swapped_list");
    assert_eq!(st.merger_name(), Some("swapped_list"));
    assert!(st.texts.is_empty() && st.checked.is_empty(), "the parameters are those of the import chosen");
    st.refresh(&session);
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(p.system, "swapped");
    assert_eq!(st.checked, BTreeSet::from(["4711".to_string(), "4712".to_string()]), "read again by the import chosen");
    assert_eq!(st.mergers.len(), 2, "both stay to choose from");
    st.choose_merger("device_list");
    st.texts[0] = "erp".into();
    st.refresh(&session);
    assert!(st.checked.contains("-K1"));
    // A file of an import chosen alone offers no choice.
    st.set_automationml("plc.aml", Vec::new());
    assert!(st.mergers.is_empty());
}

#[test]
fn discarding_closes_the_preview() {
    let session = Session::new(Project::default(), None);
    let mut st = preview(&session, LIST);
    st.discard();
    assert!(!st.open && st.source.is_none() && st.checked.is_empty());
}

const ERP: &str = "Kennzeichen;Materialnr;Bezeichnung\nK1;100;Main contactor\nF1;101;Breaker\n";

#[test]
fn a_scheme_is_edited_saved_as_one_step_and_reads_the_file() {
    let mut session = Session::new(Project::default(), None);
    let mut st = preview(&session, ERP);
    assert!(matches!(st.proposal, Some(Err(_))), "no tag column without a scheme");
    assert_eq!(st.file_columns(), ["Bezeichnung", "Kennzeichen", "Materialnr"]);
    st.edit_scheme(&session);
    let draft = st.draft.as_mut().unwrap();
    assert_eq!(draft.fields.len(), interchange::DEVICE_FIELDS.len(), "a row for every field");
    draft.name = "ERP".into();
    draft.key = ColumnMap { column: "Kennzeichen".into(), convert: "prefix:-".into() };
    draft.id.column = "Materialnr".into();
    draft.fields[0].from.column = "Bezeichnung".into();
    draft.missing = Missing::Delete;
    let rev = session.history.rev;
    st.save_draft(&mut session).unwrap();
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, "set_import_scheme");
    let saved = &session.prj.integration.import_schemes[0];
    assert_eq!(saved.fields.len(), 1, "fields without a column are left out");
    assert!(saved.key.convert.starts_with("if starts_with(value"), "steps typed as before are saved as an expression: {}", saved.key.convert);
    st.refresh(&session);
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    assert_eq!((p.scheme.as_str(), p.count(Action::Add)), ("ERP", 2), "{p:?}");
    assert_eq!(st.checked, BTreeSet::from(["-F1".to_string(), "-K1".to_string()]));
    st.apply(&mut session).unwrap();
    assert_eq!(session.prj.foreign_keys.object("erp", "100"), session.prj.device_id("-K1"));

    // The file no longer names -F1: its deletion is proposed, not ticked.
    let mut st2 = preview(&session, "Kennzeichen;Materialnr\nK1;100\n");
    st2.choose_scheme("ERP");
    st2.refresh(&session);
    let p = st2.proposal.as_ref().unwrap().as_ref().unwrap();
    let f1 = p.rows.iter().find(|r| r.key == "-F1").unwrap();
    assert_eq!(f1.action, Action::Delete);
    assert!(selectable(f1) && !ticked_first(f1) && !st2.checked.contains("-F1"));
    st2.checked.insert("-F1".into());
    st2.apply(&mut session).unwrap();
    assert!(session.prj.devices.get("-F1").is_none());

    st2.remove_scheme(&mut session, "ERP").unwrap();
    assert!(session.prj.integration.import_schemes.is_empty() && st2.scheme.is_empty());
}

#[test]
fn an_automationml_file_is_shown_first_and_imported_as_one_step() {
    use openecraft_core::model::PlcCard;
    use openecraft_core::plc_hw::{self, Station};
    let mut prj = openecraft_core::sample::demo_project();
    prj.plc.stations.push(Station { name: "CPU".into(), tag: "-A0".into(), device: "GEN.CPU-PN".into(), ..Default::default() });
    prj.plc_cards.insert("-A1".into(), PlcCard { station_name: "CPU".into(), ..Default::default() });
    prj.upgrade_plc_ids();
    plc_hw::auto_configure(&mut prj, false);
    let aml = openecraft_aml::aml::export(&prj, &openecraft_core::netlist::Netlist::build(&prj, true));
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let mut st = ImportPreviewUi::default();
    st.set_automationml("plc.aml", aml.into_bytes());
    st.refresh(&session);
    assert!(st.whole() && st.file_columns().is_empty());
    let p = st.proposal.as_ref().unwrap().as_ref().unwrap();
    assert!(p.whole && p.rows.iter().any(|r| r.kind == Kind::PlcStation && r.key == "CPU" && r.action == Action::Add), "{p:?}");
    assert!(!st.checked.is_empty() && session.prj.plc.stations.is_empty(), "shown, not imported");
    st.checked.clear();
    let rev = session.history.rev;
    st.apply(&mut session).unwrap();
    assert_eq!(session.history.rev, rev + 1, "one undo step, whatever is ticked");
    assert_eq!(session.history.log().entries().last().unwrap().txn.command, "import_automationml");
    assert_eq!(session.prj.plc.stations.len(), 1);
    session.undo();
    assert!(session.prj.plc.stations.is_empty());
}
