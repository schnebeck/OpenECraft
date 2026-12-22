use super::*;
use crate::testing::*;
use openecraft_core::store::{layout, ProjectFolder};
use serde_json::json;

fn folder_session(name: &str) -> (Session, std::path::PathBuf) {
    let dir = temp_dir(name);
    let mut prj = openecraft_core::sample::demo_project();
    prj.symbols.push(openecraft_core::model::symlib::UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let file = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut s = session();
    s.open(file.to_str().unwrap()).unwrap();
    (s, dir.join("plant"))
}

#[test]
fn library_history_lists_the_revisions_of_an_item_with_the_author_given() {
    let (mut s, _) = folder_session("library-history");
    s.set_author(Some("Ann Smith".into()));
    for name in ["X 1", "X 2"] {
        s.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        s.commit();
    }
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    let revisions = one["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 2, "{one}");
    assert!(revisions.iter().all(|r| r["author"] == "Ann Smith" && r["front_end"] == "cli" && r["command"] == "rename_symbol"));
    assert_eq!(one["changed"], revisions[1]["time"]);
    assert_eq!(one["hash"], revisions[1]["hash"]);
    assert_eq!(revisions[1]["prev"][0], revisions[0]["hash"]);
    assert_eq!((one["history"].as_bool(), one["outside_history"].as_bool()), (Some(true), Some(false)));
    let all = run(&mut s, "library_history", json!({ "kind": "symbol" })).unwrap();
    assert!(all["items"].as_array().unwrap().iter().all(|i| i["kind"] == "symbol"));
    assert_eq!(all["items"].as_array().unwrap().iter().find(|i| i["key"] == "user:x").unwrap()["revisions"], 2);
    assert!(run(&mut s, "library_history", json!({ "key": "user:x" })).is_err(), "a key needs its kind");
    assert!(run(&mut s, "library_history", json!({ "kind": "nothing" })).is_err());
}

#[test]
fn a_project_not_in_a_folder_has_no_history() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let all = run(&mut s, "library_history", json!({})).unwrap();
    assert_eq!(all["history"], false);
    assert!(all["items"].as_array().unwrap().iter().all(|i| i["revisions"] == 0));
}

#[test]
fn the_check_of_a_project_folder_names_damaged_lines_of_its_history() {
    let (mut s, dir) = folder_session("library-history-check");
    let check = run(&mut s, "check", json!({})).unwrap();
    assert!(check.get("warning").is_none(), "{check}");
    std::fs::create_dir_all(dir.join("history/0")).unwrap();
    std::fs::write(dir.join("history/0/2026-12-07-aaaa0000-cli.jsonl"), "not a line\n").unwrap();
    let check = run(&mut s, "check", json!({})).unwrap();
    assert!(check["warning"].as_str().is_some_and(|w| w.contains("could not be read") && w.contains("hash chain")), "{check}");
    assert_eq!(run(&mut s, "library_history", json!({})).unwrap()["skipped_lines"], 1);
}

#[test]
fn sync_library_keeps_the_newer_item_and_takes_it_the_other_way() {
    let (mut s, dir) = folder_session("library-sync");
    // A copy of the folder made by hand, edited twice by another session.
    let copy = dir.parent().unwrap().join("copy");
    for entry in walk(&dir) {
        let target = copy.join(entry.strip_prefix(&dir).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &target).unwrap();
    }
    let manifest = std::fs::read_dir(&copy).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut other = session();
    other.open(manifest.to_str().unwrap()).unwrap();
    for name in ["X 1", "X 2"] {
        other.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        other.commit();
    }
    // The copy from the original: the older revision is kept and reported.
    let kept = run(&mut other, "sync_library", json!({ "source": dir.to_str().unwrap() })).unwrap();
    let row = kept["items"].as_array().unwrap().iter().find(|r| r["key"] == "user:x").unwrap().clone();
    assert_eq!((row["case"].as_str(), row["taken"].as_bool()), (Some("older_in_source"), Some(false)), "{kept}");
    // The original from the copy: a dry run changes nothing, the sync takes it as one step.
    let dry = run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap(), "dry_run": true })).unwrap();
    assert_eq!(dry["taken"], 1, "{dry}");
    // Without a source: the master library of the project, refused while it has none.
    assert!(run(&mut s, "sync_library", json!({ "dry_run": true })).unwrap_err().contains("set_library_master"));
    run(&mut s, "set_library_master", json!({ "folder": copy.to_str().unwrap() })).unwrap();
    let from_master = run(&mut s, "sync_library", json!({ "dry_run": true })).unwrap();
    assert_eq!((from_master["taken"].clone(), from_master["source"].clone()), (dry["taken"].clone(), dry["source"].clone()), "{from_master}");
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "X");
    run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap() })).unwrap();
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "X 2");
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    let revisions = one["revisions"].as_array().unwrap();
    assert_eq!(revisions.iter().filter(|r| r["command"] == "sync_library").count(), 1, "{one}");
    assert_eq!(revisions.last().unwrap()["command"], "sync_library");
    assert!(run(&mut s, "undo", json!({})).unwrap() != json!(null));
    let again = run(&mut s, "sync_library", json!({ "source": copy.to_str().unwrap(), "dry_run": true })).unwrap();
    assert_eq!(again["items"].as_array().unwrap().iter().find(|r| r["key"] == "user:x").unwrap()["case"], "older_in_source", "{again}");
}

#[test]
fn sync_library_offers_and_updates_the_placements_of_a_changed_panel_macro() {
    let (mut s, dir) = folder_session("library-sync-panel-macro");
    let r = run(&mut s, "insert_panel_macro", json!({ "enclosure": "+CAB1", "macro": "Cable entry 5 x M25", "x": 100, "y": 60 })).unwrap();
    let ids: Vec<u64> = r["items"].as_array().unwrap().iter().map(|i| i["id"].as_u64().unwrap()).collect();
    run(&mut s, "save_panel_macro", json!({ "enclosure": "+CAB1", "ids": &ids[..2], "name": "Two glands" })).unwrap();
    for x in [300, 400] {
        run(&mut s, "insert_panel_macro", json!({ "enclosure": "+CAB1", "macro": "Two glands", "x": x, "y": 60 })).unwrap();
    }
    s.commit();
    // Another session changes the macro in a copy of the folder.
    let copy = dir.parent().unwrap().join("copy");
    for entry in walk(&dir) {
        let target = copy.join(entry.strip_prefix(&dir).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &target).unwrap();
    }
    let manifest = std::fs::read_dir(&copy).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut other = session();
    other.open(manifest.to_str().unwrap()).unwrap();
    run(&mut other, "save_panel_macro", json!({ "enclosure": "+CAB1", "ids": &ids[..3], "name": "Two glands" })).unwrap();
    other.commit();
    let members = |s: &Session| {
        let e = &s.project().unwrap().layout.enclosures[0];
        e.groups.iter().filter(|g| g.source == "Two glands").map(|g| e.items.iter().filter(|i| i.group == g.id).count()).collect::<Vec<_>>()
    };
    let source = copy.to_str().unwrap();
    let offered = run(&mut s, "sync_library", json!({ "source": source })).unwrap();
    assert_eq!(offered["panel_macros"], json!([{ "macro": "Two glands", "placements": 2, "updated": 0, "enclosures": [] }]), "{offered}");
    assert_eq!(members(&s), [2, 2]);
    // The undo makes the project's revision the newer one: taken by name.
    run(&mut s, "undo", json!({})).unwrap();
    let taken = run(&mut s, "sync_library", json!({ "source": source, "take": "macro:Two glands", "update_placements": true })).unwrap();
    assert_eq!(taken["panel_macros"], json!([{ "macro": "Two glands", "placements": 2, "updated": 2, "enclosures": ["+CAB1"] }]), "{taken}");
    assert_eq!(members(&s), [3, 3]);
    // One undo step takes back the macro and its placements.
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(members(&s), [2, 2]);
    assert_eq!(s.project().unwrap().layout.macros.iter().find(|m| m.name == "Two glands").unwrap().items.len(), 2);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_dir() {
            found.extend(walk(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

#[test]
fn an_edit_the_folder_does_not_hold_yet_is_no_change_outside_the_history() {
    let (mut s, _) = folder_session("library-history-unsaved");
    let rename = |s: &mut Session, name: &str| {
        s.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = name.into()).unwrap();
        s.commit();
    };
    rename(&mut s, "X 1");
    s.dry_run = true;
    rename(&mut s, "X 2");
    let one = run(&mut s, "library_history", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    assert_eq!((one["revisions"].as_array().map(Vec::len), one["outside_history"].as_bool()), (Some(1), Some(false)), "{one}");
    assert!(s.history_check().is_empty());
}

#[test]
fn a_pinned_item_stays_through_sync_library_until_the_pin_is_undone() {
    let (mut s, dir) = folder_session("library-pin");
    let master = dir.parent().unwrap().join("master");
    for entry in walk(&dir) {
        let target = master.join(entry.strip_prefix(&dir).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &target).unwrap();
    }
    let manifest = std::fs::read_dir(&master).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut m = session();
    m.open(manifest.to_str().unwrap()).unwrap();
    m.edit("rename_symbol", |p| p.symbols.iter_mut().find(|u| u.key == "user:x").unwrap().name = "Master".into()).unwrap();
    m.commit();
    let name = |s: &Session| s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name.clone();
    assert!(run(&mut s, "pin_library_revision", json!({ "kind": "symbol", "key": "user:nothing" })).is_err());
    let pinned = run(&mut s, "pin_library_revision", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    assert_eq!(pinned["revision_pins"]["symbol"].as_array().map(Vec::len), Some(1), "{pinned}");
    let kept = run(&mut s, "sync_library", json!({ "source": master.to_str().unwrap() })).unwrap();
    let row = kept["items"].as_array().unwrap().iter().find(|r| r["key"] == "user:x").unwrap().clone();
    assert_eq!((row["case"].as_str(), row["taken"].as_bool()), (Some("pinned"), Some(false)), "{kept}");
    assert_eq!(name(&s), "X");
    assert!(run(&mut s, "sync_library", json!({ "source": master.to_str().unwrap(), "take": "symbol:user:x" })).is_err());
    // The pin is a step of its own: undone, the master's change reaches the project.
    assert!(run(&mut s, "undo", json!({})).unwrap() != json!(null));
    assert!(s.project().unwrap().standards.revision_pins.is_empty());
    run(&mut s, "sync_library", json!({ "source": master.to_str().unwrap() })).unwrap();
    assert_eq!(name(&s), "Master");
    // Pinned again and unpinned by the command.
    run(&mut s, "pin_library_revision", json!({ "kind": "symbol", "key": "user:x" })).unwrap();
    run(&mut s, "pin_library_revision", json!({ "kind": "symbol", "key": "user:x", "unpin": true })).unwrap();
    assert!(s.project().unwrap().standards.revision_pins.is_empty());
    assert!(run(&mut s, "pin_library_revision", json!({ "kind": "symbol", "key": "user:x", "unpin": true })).is_err());
}

#[test]
fn export_symbol_file_writes_the_shipped_file_into_the_folder_of_its_standard() {
    let dir = temp_dir("export-symbol-file");
    let mut s = new_session();
    let lamp = openecraft_core::symlib::from_def(openecraft_core::symbols::builtin("lamp").unwrap(), &[]);
    s.edit("", |p| p.symbols.push(openecraft_core::symlib::UserSymbol { key: "user:acme_lamp".into(), name: "ACME lamp".into(), based_on: String::new(), ..lamp })).unwrap();
    let out = run(&mut s, "export_symbol_file", json!({ "key": "user:acme_lamp", "folder": dir.to_str().unwrap(), "standard": "iec", "category": "loads", "function_kind": "Signal" })).unwrap();
    let (rel, bytes) = openecraft_core::storage::library::shipped_symbol_file(&openecraft_core::symlib::shipped_symbol(s.project().unwrap(), "user:acme_lamp", None, "iec", Some(Category::Loads), Some(FnKind::Signal)).unwrap(), "iec").unwrap();
    assert_eq!(out["file"], rel.as_str());
    assert!(rel.starts_with("iec/symbol/acme_lamp~"), "{rel}");
    assert_eq!(std::fs::read(dir.join(&rel)).unwrap(), bytes);
    assert!(refused(&mut s, "export_symbol_file", json!({ "key": "user:acme_lamp", "folder": dir.to_str().unwrap(), "category": "lamps" })).contains("coils"));
    assert!(refused(&mut s, "export_symbol_file", json!({ "key": "user:acme_lamp", "folder": dir.to_str().unwrap(), "shipped_key": "lamp", "standard": "iec", "category": "loads" })).contains("lamp"));
    // Another drawing of a key a shipped symbol has in other standards.
    let term = openecraft_core::symlib::from_def(openecraft_core::symbols::builtin("term").unwrap(), &[]);
    s.edit("", |p| p.symbols.push(openecraft_core::symlib::UserSymbol { key: "user:term".into(), name: "Terminal".into(), based_on: String::new(), ..term })).unwrap();
    let out = run(&mut s, "export_symbol_file", json!({ "key": "user:term", "folder": dir.to_str().unwrap(), "standard": "nfpa", "category": "nfpa" })).unwrap();
    assert!(out["file"].as_str().unwrap().starts_with("nfpa/symbol/term~"), "{out}");
    assert!(refused(&mut s, "export_symbol_file", json!({ "key": "user:term", "folder": dir.to_str().unwrap(), "standard": "ch", "category": "ch" })).contains("ch"));
    assert!(refused(&mut s, "export_symbol_file", json!({ "key": "user:acme_lamp", "folder": dir.to_str().unwrap(), "category": "loads", "function_kind": "lamp" })).contains("Signal"));
    assert!(refused(&mut s, "export_symbol_file", json!({ "key": "user:acme_lamp", "folder": dir.to_str().unwrap(), "category": "loads" })).contains("function"), "a device symbol without a function kind");
}

#[test]
fn project_history_answers_the_operations_of_the_folder_by_object() {
    let (mut s, _) = folder_session("project-history");
    s.set_author(Some("Ann".into()));
    let page = s.project().unwrap().pages[0].id;
    s.edit("rename_page", |p| p.pages[0].name = "Renamed".into()).unwrap();
    s.write_back().unwrap();
    let all = run(&mut s, "project_history", json!({})).unwrap();
    let lines = all["lines"].as_array().unwrap();
    assert!(lines.iter().any(|l| l["command"] == "rename_page" && l["front_end"] == "cli"), "{all}");
    assert_eq!((all["broken"].clone(), all["unsaved"].clone()), (json!([]), json!(false)));
    let by_page = run(&mut s, "project_history", json!({ "object": page })).unwrap();
    assert!(by_page["matched"].as_u64().unwrap() >= 1, "{by_page}");
    assert_eq!(run(&mut s, "project_history", json!({ "object": 1 })).unwrap()["matched"], 0);
    // The run names its author (`--author`).
    let by_ann = run(&mut s, "project_history", json!({ "author": "Ann" })).unwrap();
    assert!(by_ann["lines"].as_array().unwrap().iter().any(|l| l["command"] == "rename_page" && l["author"] == "Ann"), "{by_ann}");
    assert_eq!(run(&mut s, "project_history", json!({ "author": "Bob" })).unwrap()["matched"], 0);
}

#[test]
fn project_history_needs_a_project_folder() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    assert!(run(&mut s, "project_history", json!({})).is_err());
}

/// The file of the symbol `user:x` in the project folder `dir`.
fn symbol_file(dir: &std::path::Path) -> std::path::PathBuf {
    let mut stack = vec![dir.join("library/general/symbol")];
    while let Some(at) = stack.pop() {
        for e in std::fs::read_dir(&at).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if std::fs::read_to_string(&path).unwrap().contains("\"user:x\"") {
                return path;
            }
        }
    }
    panic!("no file of user:x");
}

#[test]
fn apply_library_files_reads_back_a_file_edited_between_two_calls() {
    let (mut s, dir) = folder_session("library-files");
    assert_eq!(run(&mut s, "apply_library_files", json!({})).unwrap(), json!({ "applied": [], "invalid": [] }));
    let path = symbol_file(&dir);
    let mut envelope: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    envelope["item"]["name"] = json!("Edited");
    std::fs::write(&path, serde_json::to_vec_pretty(&envelope).unwrap()).unwrap();
    let bad = dir.join("library/general/symbol/broken.json");
    std::fs::write(&bad, b"{ not json").unwrap();
    let answer = run(&mut s, "apply_library_files", json!({})).unwrap();
    assert_eq!(answer["applied"], json!(["symbol:user:x"]), "{answer}");
    assert_eq!(answer["invalid"].as_array().map(Vec::len), Some(1), "{answer}");
    assert!(answer["invalid"][0].as_str().unwrap().contains("broken.json"), "{answer}");
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "Edited");
    s.commit();
    assert_eq!(std::fs::read(&bad).unwrap(), b"{ not json", "an invalid file stays as it is");
    let again = run(&mut s, "apply_library_files", json!({})).unwrap();
    assert_eq!(again["applied"], json!([]), "applied once: {again}");
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(s.project().unwrap().symbols.iter().find(|u| u.key == "user:x").unwrap().name, "X");
}

#[test]
fn apply_library_files_needs_a_project_folder() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    assert!(run(&mut s, "apply_library_files", json!({})).is_err());
}
