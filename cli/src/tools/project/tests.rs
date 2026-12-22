use super::*;
use crate::testing::*;

#[test]
fn new_project_saves_and_refuses_to_drop_changes() {
    let dir = temp_dir("project-new");
    let file = dir.join("p.oec");
    let mut s = session();
    let info = run(&mut s, "new_project", json!({ "name": "Plant", "path": file.to_str().unwrap() })).unwrap();
    assert_eq!(info["name"], "Plant");
    assert_eq!(info["unsaved"], false);
    assert!(file.exists());

    run(&mut s, "set_project_info", json!({ "company": "ACME", "properties": { "Line": "3" } })).unwrap();
    let err = run(&mut s, "open_project", json!({ "path": file.to_str().unwrap() })).unwrap_err();
    assert!(err.contains("unsaved changes"), "{err}");
    let info = run(&mut s, "open_project", json!({ "path": file.to_str().unwrap(), "discard": true })).unwrap();
    assert_eq!(info["company"], "");

    let demo = run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    assert!(demo["pages"].as_u64().unwrap() > 1);
    assert_eq!(demo["errors"], 0);

    // An existing file is only replaced on request.
    let err = run(&mut s, "new_project", json!({ "name": "Other", "path": file.to_str().unwrap(), "discard": true })).unwrap_err();
    assert!(err.contains("exists already"), "{err}");
    let info = run(&mut s, "new_project", json!({ "name": "Other", "path": file.to_str().unwrap(), "overwrite": true, "discard": true })).unwrap();
    assert_eq!(info["name"], "Other");
}

#[test]
fn renumbering_and_undo() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "renumber_wires", json!({ "overwrite_fixed": true })).unwrap();
    let before = s.project().unwrap().clone();
    run(&mut s, "add_text", json!({ "page": "2", "x": 0, "y": 0, "text": "x" })).unwrap();
    assert_eq!(run(&mut s, "undo", json!({})).unwrap()["undone"], true);
    assert_eq!(s.project().unwrap(), &before);
    assert_eq!(run(&mut s, "redo", json!({})).unwrap()["redone"], true);
    assert_ne!(s.project().unwrap(), &before);
}

#[test]
fn projects_from_templates() {
    let mut s = session();
    let out = run(&mut s, "new_project", json!({ "template": "Machine", "name": "Line 2" })).unwrap();
    assert_eq!(out["name"], "Line 2");
    assert!(s.project().unwrap().pages.len() > 5);
    assert!(run(&mut s, "new_project", json!({ "template": "no-such-template.oec", "discard": true })).is_err());
}

#[test]
fn examples_are_listed_and_opened() {
    let mut s = session();
    let list = run(&mut s, "list_examples", json!({})).unwrap();
    let names: Vec<&str> = list.as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names.first(), Some(&"lamp_circuit"));
    for name in names {
        let info = run(&mut s, "new_project", json!({ "example": name, "discard": true })).unwrap();
        assert_eq!((info["errors"].as_u64(), info["warnings"].as_u64()), (Some(0), Some(0)), "{name}");
    }
    let err = run(&mut s, "new_project", json!({ "example": "nothing", "discard": true })).unwrap_err();
    assert!(err.contains("list_examples"), "{err}");
}

#[test]
fn templates_by_name_in_any_case_and_properties_of_any_scalar() {
    let mut s = session();
    let info = run(&mut s, "new_project", json!({ "template": "machine" })).unwrap();
    assert!(info["pages"].as_u64().unwrap() > 1);
    let err = run(&mut s, "new_project", json!({ "template": "nosuch", "discard": true })).unwrap_err();
    assert!(err.contains("give a built-in one (") && err.contains("Machine"), "{err}");
    let info = run(&mut s, "set_project_info", json!({ "properties": { "Customer": 5, "Rated": true, "Line": "3" } })).unwrap();
    assert_eq!(info["properties"], json!({ "Customer": "5", "Line": "3", "Rated": "true", "project.iso_text_heights": "true" }));
    let info = run(&mut s, "set_project_info", json!({ "properties": { "Customer": null, "Line": "" } })).unwrap();
    assert_eq!(info["properties"], json!({ "Rated": "true", "project.iso_text_heights": "true" }));
    assert!(run(&mut s, "set_project_info", json!({ "properties": { "List": [1] } })).is_err());
    assert_eq!(s.project().unwrap().info.properties.len(), 2, "nothing is changed by a refused call");
}

/// The smallest project of Elektroplanung: a project chunk with a name and its end.
fn epr(name: &str) -> Vec<u8> {
    let mut payload = vec![0u8; 152];
    payload[..name.len()].copy_from_slice(name.as_bytes());
    let mut file = b"EP16\x99PRJ".to_vec();
    file.extend(152u16.to_le_bytes());
    file.extend((!152u16).to_le_bytes());
    file.extend(&payload);
    file.extend(payload.iter().map(|b| *b as i32).sum::<i32>().to_le_bytes());
    file.extend(b"\x99END");
    file
}

#[test]
fn projects_of_other_programs_are_imported() {
    let dir = temp_dir("project-import");
    let file = dir.join("Garage.EPR");
    std::fs::write(&file, epr("Garage")).unwrap();
    let mut s = session();
    let info = run(&mut s, "import_project", json!({ "path": file.to_str().unwrap() })).unwrap();
    assert_eq!((&info["name"], &info["importer"], &info["pages"]), (&json!("Garage"), &json!("epr"), &json!(1)));
    assert!(info["not_imported"].as_array().unwrap().is_empty());
    // The import has no file of its own: saving needs a path, and it counts as unsaved.
    assert_eq!(info["unsaved"], true);
    assert!(run(&mut s, "save_project", json!({})).is_err());
    let err = run(&mut s, "import_project", json!({ "path": file.to_str().unwrap() })).unwrap_err();
    assert!(err.contains("unsaved changes"), "{err}");
    let saved = dir.join("garage.oec");
    run(&mut s, "save_project", json!({ "path": saved.to_str().unwrap() })).unwrap();
    assert_eq!(run(&mut s, "open_project", json!({ "path": saved.to_str().unwrap() })).unwrap()["name"], "Garage");

    // Another file, an unknown importer, a file that is no project of the program.
    let other = dir.join("notes.txt");
    std::fs::write(&other, "EP16").unwrap();
    let err = run(&mut s, "import_project", json!({ "path": other.to_str().unwrap() })).unwrap_err();
    assert!(err.contains("epr (.epr)"), "{err}");
    let err = run(&mut s, "import_project", json!({ "path": other.to_str().unwrap(), "importer": "nope" })).unwrap_err();
    assert!(err.contains("nope") && err.contains("epr (.epr)"), "{err}");
    assert!(run(&mut s, "import_project", json!({ "path": other.to_str().unwrap(), "importer": "epr" })).is_err());
    assert_eq!(s.project().unwrap().info.name, "Garage");

    // The parameters of the importer are options.
    let fit = json!({ "path": file.to_str().unwrap(), "options": "fit=true", "discard": true });
    assert_eq!(run(&mut s, "import_project", fit).unwrap()["name"], "Garage");
    let err = run(&mut s, "import_project", json!({ "path": file.to_str().unwrap(), "options": "shrink=true", "discard": true })).unwrap_err();
    assert!(err.contains("shrink"), "{err}");

    // What to know before the import: nothing is imported, the open project stays.
    run(&mut s, "set_project_info", json!({ "name": "Changed" })).unwrap();
    let seen = run(&mut s, "import_project", json!({ "path": file.to_str().unwrap(), "inspect": true })).unwrap();
    assert_eq!((&seen["importer"], &seen["notes"], &seen["parameters"][0]["name"]), (&json!("epr"), &json!([]), &json!("fit")));
    assert_eq!(s.project().unwrap().info.name, "Changed");
}

#[test]
fn a_new_project_without_a_file_extension_is_a_project_folder() {
    let dir = temp_dir("project-new-folder");
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "path": dir.join("plant").to_str().unwrap() })).unwrap();
    assert!(dir.join("plant.oecproj").is_file() || dir.join("plant").join("plant.oecproj").is_file(), "{:?}", std::fs::read_dir(&dir).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()));
}

#[test]
fn new_project_from_the_wizard() {
    let mut s = session();
    let info = run(&mut s, "new_project", json!({ "wizard": { "building": "two_family", "units": 2, "general": true, "operator": "de-stromnetz-berlin", "site": { "street": "Unter den Linden 1" } } })).unwrap();
    assert_eq!(info["name"].as_str(), Some("Unter den Linden 1"));
    assert_eq!(s.project().unwrap().grid.operator, "de-stromnetz-berlin");
    assert_eq!(s.project().unwrap().layout.enclosures.len(), 1);
    assert!(run(&mut s, "new_project", json!({ "wizard": { "units": "many" }, "discard": true })).unwrap_err().contains("wizard"));
}

/// Roadmap 6.3 PR 2: a grid operator profile with a rule-set check, imported from a file,
/// flags the meter cabinet only while its operator is the project's.
#[test]
fn the_checks_of_a_grid_operator_profile_flag_the_cabinet_of_its_operator_only() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "wizard": { "building": "single_family", "mounting": "three_point", "general": true, "operator": "de-avacon" } })).unwrap();
    let message = "Plug-in meters (eHZ) only";
    let check = json!({ "scope": "Enclosure", "when": [{ "field": "meter_places", "op": "AtLeast", "value": "1" }], "require": { "field": "mountings", "op": "NotContains", "value": "three_point" }, "level": "Error", "message": message });
    let file = json!({ "id": "de-local", "name": "Local grid", "country": "DE", "checks": [check] });
    run(&mut s, "import_grid_profiles", json!({ "json": file.to_string() })).unwrap();
    let flagged = |s: &mut crate::session::Session| run(s, "check", json!({})).unwrap().to_string().contains(&format!("{message} (Local grid)"));
    assert!(!flagged(&mut s), "the profile of another operator");
    run(&mut s, "grid_settings", json!({ "operator": "de-local" })).unwrap();
    assert!(flagged(&mut s));
    assert_eq!(run(&mut s, "grid_requirements", json!({})).unwrap()["checks"][0]["check"]["message"], message);
    run(&mut s, "grid_settings", json!({ "operator": "de-avacon" })).unwrap();
    assert!(!flagged(&mut s));
}

/// Answers of the wizard too large for the project are refused as by generate_meter_cabinet; the open project stays.
#[test]
fn new_project_refuses_wizard_numbers_that_are_too_large() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let before = s.project().unwrap().clone();
    let e = run(&mut s, "new_project", json!({ "wizard": { "building": "single_family", "operator": "de-bs-netz", "pv_kwp": 1e39 }, "discard": true })).unwrap_err();
    assert_eq!(e, "pv_kwp: 1e+39 is too large");
    assert_eq!(s.project().unwrap(), &before);
}

#[test]
fn opening_a_merged_project_folder_checks_the_project_data() {
    let dir = temp_dir("project-merged");
    let mut s = session();
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.to_str().unwrap();
    run(&mut s, "new_project", json!({ "demo": true, "path": path })).unwrap();
    let quiet = run(&mut s, "open_project", json!({ "path": path })).unwrap();
    assert!(quiet.get("changed_files").is_none() && quiet.get("data_check").is_none(), "{quiet}");
    // A merge gives a page the id of another one.
    let mut pages: Vec<_> = walk_files(&dir.join("plant").join("pages"));
    pages.sort();
    let id = |text: &str| text.split(',').next().unwrap().to_string();
    let (first, second) = (std::fs::read_to_string(&pages[0]).unwrap(), std::fs::read_to_string(&pages[1]).unwrap());
    std::fs::write(&pages[1], second.replacen(&id(&second), &id(&first), 1)).unwrap();
    let before = folder_bytes(&dir.join("plant"));
    let out = run(&mut s, "open_project", json!({ "path": path })).unwrap();
    assert_eq!(folder_bytes(&dir.join("plant")), before, "the check on open writes nothing into the folder");
    assert_eq!(out["changed_files"].as_array().map(Vec::len), Some(1), "{out}");
    assert_eq!(out["data_check"]["passed"], false, "{out}");
    assert!(out["data_check"]["findings"].as_array().unwrap().iter().any(|f| f["repairable"] == true), "{out}");
    // The open project has no changes: the check repaired nothing.
    assert_eq!(run(&mut s, "project_info", json!({})).unwrap()["unsaved"], false);
    // A half-merged file is named and the project is not opened.
    std::fs::write(&pages[1], format!("<<<<<<< HEAD\n{first}\n=======\n{second}\n>>>>>>> theirs\n")).unwrap();
    let e = run(&mut s, "open_project", json!({ "path": path })).unwrap_err();
    assert!(e.contains("merge conflict"), "{e}");
}


#[test]
fn a_save_that_meets_changes_of_another_program_lists_them() {
    let dir = temp_dir("project-save-foreign");
    let mut s = session();
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.to_str().unwrap();
    run(&mut s, "new_project", json!({ "demo": true, "path": path })).unwrap();
    run(&mut s, "open_project", json!({ "path": path })).unwrap();
    // A pull changes a page while the session has the folder open.
    let mut pages: Vec<_> = walk_files(&dir.join("plant").join("pages"));
    pages.sort();
    let text = std::fs::read_to_string(&pages[0]).unwrap();
    let theirs = text.replacen("\"name\": \"", "\"name\": \"theirs ", 1);
    assert_ne!(theirs, text);
    std::fs::write(&pages[0], &theirs).unwrap();
    run(&mut s, "set_project_info", json!({ "description": "mine" })).unwrap();
    let out = run(&mut s, "save_project", json!({})).unwrap();
    let rel = pages[0].strip_prefix(dir.join("plant")).unwrap().to_string_lossy().replace('\\', "/");
    assert_eq!(out["changed_files"], json!([rel]), "{out}");
    assert_eq!(out["data_check"]["passed"], true, "{out}");
    assert_eq!(std::fs::read_to_string(&pages[0]).unwrap(), theirs);
}

#[test]
fn new_project_id_gives_a_folder_an_id_of_its_own_and_keeps_the_project() {
    let dir = temp_dir("project-new-id");
    let mut s = session();
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.to_str().unwrap();
    run(&mut s, "new_project", json!({ "demo": true, "path": path })).unwrap();
    let before = openecraft_core::store::layout::project_key(&manifest).unwrap();
    let project = s.project().unwrap().to_json();
    let out = run(&mut s, "new_project_id", json!({})).unwrap();
    let id = out["project_id"].as_str().unwrap();
    assert_ne!(id, before);
    assert_eq!(openecraft_core::store::layout::project_key(&manifest).as_deref(), Some(id));
    assert_eq!(s.project().unwrap().info.id, id, "the exchange GUIDs follow the new ID");
    let mut after = s.project().unwrap().clone();
    after.info.id = before.clone();
    assert_eq!(after.to_json(), project, "the project stays as it is");
    let reopened = run(&mut s, "open_project", json!({ "path": path })).unwrap();
    assert!(reopened.get("copy_of").is_none(), "{reopened}");
    assert_eq!(run(&mut s, "new_project_id", json!({ "keep": true })).unwrap()["kept"], false, "no copy: nothing to keep");
    // A project file has no project ID.
    run(&mut s, "new_project", json!({ "demo": true, "path": dir.join("p.oec").to_str().unwrap(), "discard": true })).unwrap();
    assert!(run(&mut s, "new_project_id", json!({})).unwrap_err().contains(".oecproj"));
}

#[test]
fn save_as_gives_the_project_an_id_of_its_own() {
    let dir = temp_dir("project-save-as-id");
    let (first, folder) = (dir.join("a.oec"), dir.join("b").join("b.oecproj"));
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true, "path": first.to_str().unwrap() })).unwrap();
    let id = s.project().unwrap().info.id.clone();
    assert!(!id.is_empty());
    // Saved again in place: the same project.
    run(&mut s, "save_project", json!({})).unwrap();
    assert_eq!(s.project().unwrap().info.id, id);
    // Saved as a folder: a project of its own, whose folder has the project's ID.
    run(&mut s, "save_project", json!({ "path": folder.to_str().unwrap() })).unwrap();
    let new = s.project().unwrap().info.id.clone();
    assert_ne!(new, id);
    assert_eq!(openecraft_core::store::layout::project_key(&folder), Some(new.clone()));
    assert_eq!(run(&mut s, "open_project", json!({ "path": first.to_str().unwrap() })).map(|_| s.project().unwrap().info.id.clone()).unwrap(), id);
    run(&mut s, "open_project", json!({ "path": folder.to_str().unwrap() })).unwrap();
    assert_eq!(s.project().unwrap().info.id, new);
}

#[test]
fn a_copy_names_its_original_only_inside_the_folder_of_the_mcp_server() {
    let dir = temp_dir("project-copy-answer");
    let inside = dir.join("work").join("Plant.oecproj");
    let outside = dir.join("clients").join("Plant.oecproj");
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let named = copy_answer(&inside, None);
    assert_eq!(named["copy_of"], json!(openecraft_core::fsys::display_path(&inside)));
    assert!(named["copy_note"].as_str().unwrap().contains("Plant.oecproj"));
    assert!(copy_answer(&inside, Some(&dir.join("work"))).contains_key("copy_of"));
    let hidden = copy_answer(&outside, Some(&dir.join("work")));
    assert!(!hidden.contains_key("copy_of"), "{hidden:?}");
    assert!(hidden["copy_note"].as_str().unwrap().contains("another folder on this computer"));
}

#[test]
fn a_project_file_of_an_older_format_is_read_freely_and_written_only_with_upgrade() {
    let dir = temp_dir("project-older");
    let file = dir.join("old.oec");
    std::fs::write(&file, OLD).unwrap();
    let path = file.to_str().unwrap();
    let backup = dir.join("old.oec.format0.bak");
    let mut s = session();
    // Opening and reading write nothing; the answer says that nothing will be written.
    let out = run(&mut s, "open_project", json!({ "path": path })).unwrap();
    assert_eq!((out["name"].as_str(), out["format"].as_u64()), (Some("Old"), Some(0)));
    assert!(out["conversion"].is_string());
    assert!(out["not_written"].as_str().unwrap().contains("upgrade"), "{out}");
    run(&mut s, "project_info", json!({})).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    assert!(!backup.exists());
    // Saving over it needs consent.
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    let e = run(&mut s, "save_project", json!({})).unwrap_err();
    assert!(e.contains("old.oec") && e.contains("upgrade") && !e.contains("convert_project"), "{e}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    assert!(!backup.exists());
    // Saved elsewhere, the original stays as it is.
    let other = dir.join("new.oec");
    run(&mut s, "save_project", json!({ "path": other.to_str().unwrap() })).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD);
    // With consent the original is kept first, then the file is written in this format.
    let out = run(&mut s, "open_project", json!({ "path": path, "upgrade": true })).unwrap();
    assert!(out.get("not_written").is_none(), "{out}");
    assert!(!backup.exists(), "opening writes nothing");
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    run(&mut s, "save_project", json!({})).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), OLD);
    assert_eq!(openecraft_core::archive::file_format(&std::fs::read(&file).unwrap()), FORMAT);
}

#[test]
fn save_project_with_upgrade_agrees_and_keeps_the_changes() {
    let dir = temp_dir("project-older-agree");
    let file = dir.join("old.oec");
    std::fs::write(&file, OLD).unwrap();
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": file.to_str().unwrap() })).unwrap();
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(run(&mut s, "save_project", json!({})).is_err());
    run(&mut s, "save_project", json!({ "upgrade": true })).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("old.oec.format0.bak")).unwrap(), OLD);
    assert!(std::fs::read_to_string(&file).unwrap().contains("ACME"));
}

#[test]
fn convert_project_on_the_open_file_lets_it_be_saved() {
    let dir = temp_dir("project-older-convert");
    let file = dir.join("old.oec");
    std::fs::write(&file, OLD).unwrap();
    let path = file.to_str().unwrap();
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": path })).unwrap();
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(run(&mut s, "save_project", json!({})).is_err());
    run(&mut s, "convert_project", json!({ "path": path })).unwrap();
    run(&mut s, "save_project", json!({})).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("ACME"));
}

#[test]
fn a_project_folder_of_an_older_format_is_read_freely_and_written_only_with_upgrade() {
    let dir = temp_dir("project-older-folder");
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "path": path })).unwrap();
    drop(s);
    make_older(&dir.join("plant").join("project.json"));
    let before = relative_bytes(&dir.join("plant"));
    let backup = dir.join(format!("plant.format{}.bak", FORMAT - 1));
    let mut s = session();
    let out = run(&mut s, "open_project", json!({ "path": path })).unwrap();
    assert_eq!(out["format"].as_u64(), Some(u64::from(FORMAT - 1)));
    // A change is not written into the folder without consent, and the answer says so.
    let out = run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(out["warning"].as_str().unwrap().contains("upgrade"), "{out}");
    assert_eq!(relative_bytes(&dir.join("plant")), before);
    let e = run(&mut s, "save_project", json!({})).unwrap_err();
    assert!(e.contains("upgrade"), "{e}");
    assert_eq!(relative_bytes(&dir.join("plant")), before);
    assert!(!backup.exists());
    // With consent the first change keeps the whole folder, then writes it.
    run(&mut s, "open_project", json!({ "path": path, "upgrade": true, "discard": true })).unwrap();
    assert!(!backup.exists());
    let out = run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(out.get("warning").is_none(), "{out}");
    assert_eq!(relative_bytes(&backup), before, "the backup is the old folder byte for byte");
    assert_ne!(relative_bytes(&dir.join("plant")), before);
}

#[test]
fn a_split_project_of_an_older_format_keeps_its_whole_folder_when_upgraded() {
    let dir = temp_dir("project-older-split");
    let index = dir.join("plant").join("plant.oecp");
    let path = index.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "demo": true, "path": path })).unwrap();
    drop(s);
    make_older(&index);
    let before = relative_bytes(&dir.join("plant"));
    let backup = dir.join(format!("plant.format{}.bak", FORMAT - 1));
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": path })).unwrap();
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(run(&mut s, "save_project", json!({})).unwrap_err().contains("upgrade"));
    assert_eq!(relative_bytes(&dir.join("plant")), before);
    assert!(!backup.exists());
    run(&mut s, "open_project", json!({ "path": path, "upgrade": true, "discard": true })).unwrap();
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    run(&mut s, "save_project", json!({})).unwrap();
    // Restoring from the backup gives the old files byte for byte: index, pages, data and files.
    assert_eq!(relative_bytes(&backup), before);
    assert!(before.iter().any(|(p, _)| p.starts_with("pages")));
    assert_ne!(relative_bytes(&dir.join("plant")), before);
}

#[test]
fn a_change_answered_by_a_list_still_says_that_it_is_not_written() {
    let dir = temp_dir("project-older-list");
    let manifest = dir.join("plant").join("plant.oecproj");
    let path = manifest.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "path": path })).unwrap();
    drop(s);
    make_older(&dir.join("plant").join("project.json"));
    let before = relative_bytes(&dir.join("plant"));
    let mut s = session();
    run(&mut s, "open_project", json!({ "path": path })).unwrap();
    // The command answers with a list: it goes under `result`, beside the warning.
    let out = run(&mut s, "safety_functions", json!({ "set": { "name": "SF1", "required": "C" } })).unwrap();
    assert!(out["warning"].as_str().unwrap().contains("upgrade"), "{out}");
    assert_eq!(out["result"][0]["name"], "SF1", "{out}");
    assert_eq!(relative_bytes(&dir.join("plant")), before);
}

#[test]
fn set_project_info_writes_a_setting_as_set_setting_does() {
    use openecraft_core::settings::{project_values, WARN_MOVED};
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Old" })).unwrap();
    assert!(run(&mut s, "set_project_info", json!({ "properties": { "project.warn_moved": "maybe" } })).is_err());
    assert!(project_values(s.project().unwrap()).is_empty(), "a value the setting refuses is not stored");
    // A project of an older file: the field goes with the value removed.
    s.edit("", |p| p.wire_settings.warn_moved = true).unwrap();
    run(&mut s, "set_project_info", json!({ "properties": { "project.warn_moved": "" } })).unwrap();
    assert!(!project_values(s.project().unwrap()).contains_key(WARN_MOVED));
}

#[test]
fn set_project_info_refuses_a_setting_of_this_computer_before_writing() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant" })).unwrap();
    let before = run(&mut s, "project_info", json!({})).unwrap();
    let e = run(&mut s, "set_project_info", json!({ "name": "Plant B", "properties": { "cabinet": "=A1", "project.reopen_last_project": "true" } })).unwrap_err();
    assert!(e.contains("set_setting_level"), "{e}");
    assert_eq!(run(&mut s, "project_info", json!({})).unwrap(), before, "nothing written");
}

#[test]
fn the_project_info_is_one_named_step() {
    let mut s = new_session();
    let dir = temp_dir("project-info-step");
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&120u32.to_be_bytes());
    png.extend_from_slice(&40u32.to_be_bytes());
    let logo = dir.join("company.png");
    std::fs::write(&logo, &png).unwrap();
    let v = one_step(&mut s, "set_project_info", json!({ "name": "Plant", "company": "ACME", "properties": { "order": "4711" }, "logo": logo.to_str().unwrap() }), "set_project_info");
    assert_eq!((v["name"].as_str(), v["logo"]["name"].as_str()), (Some("Plant"), Some("company.png")));
    one_step(&mut s, "set_project_info", json!({ "logo": "" }), "set_project_info");
    // A change that is refused is not made in part.
    refused(&mut s, "set_project_info", json!({ "name": "Other", "properties": { "order": [1] } }));
    refused(&mut s, "set_project_info", json!({ "name": "Other", "logo": dir.join("none.png").to_str().unwrap() }));
    // Changing nothing records no step.
    let steps = s.steps();
    run(&mut s, "set_project_info", json!({})).unwrap();
    assert_eq!(s.steps(), steps);
}

#[test]
fn a_template_opened_to_be_edited_keeps_its_creator_empty() {
    use openecraft_core::settings::{with_levels, Levels, IDENTITY};
    let levels = || Levels { user: [(IDENTITY.to_string(), "J. Doe".to_string())].into_iter().collect(), ..Levels::default() };
    let mut s = session();
    with_levels(levels(), || run(&mut s, "new_project", json!({ "template": "Machine", "edit": true }))).unwrap();
    assert_eq!(s.project().unwrap().info.creator, "");
    with_levels(levels(), || run(&mut s, "new_project", json!({ "template": "Machine", "name": "Line 3", "discard": true }))).unwrap();
    assert_eq!(s.project().unwrap().info.creator, "J. Doe");
}

#[test]
fn a_device_list_is_imported_twice_into_the_open_project() {
    let dir = temp_dir("project-import-into");
    let file = dir.join("devices.csv");
    std::fs::write(&file, "tag;id;description;part\n-K91;4711;Main contactor;3RT2015\n-F91;4712;Breaker;5SY6\n").unwrap();
    let path = file.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    let dry = run(&mut s, "import_into", json!({ "path": path, "options": "system=erp" })).unwrap();
    assert_eq!((dry["added"].as_u64(), dry["applied"].as_bool()), (Some(2), Some(false)));
    assert!(s.project().unwrap().devices.get("-K91").is_none(), "a dry run changes nothing");
    let one = run(&mut s, "import_into", json!({ "path": path, "options": "system=erp", "only": "-F91", "dry_run": false })).unwrap();
    assert_eq!(one["added"].as_u64(), Some(1));
    assert!(s.project().unwrap().devices.get("-K91").is_none(), "only the chosen record is imported");
    run(&mut s, "undo", json!({})).unwrap();
    let done = run(&mut s, "import_into", json!({ "path": path, "options": "system=erp", "dry_run": false })).unwrap();
    assert_eq!(done["applied"], true);
    let prj = s.project().unwrap();
    assert_eq!(prj.foreign_keys.object("erp", "4711"), prj.device_id("-K91"));

    std::fs::write(&file, "tag;id;description;part\n-K91;4711;Main contactor;3RT2016\n-F91;4712;Breaker;5SY6\n").unwrap();
    let again = run(&mut s, "import_into", json!({ "path": path, "options": "system=erp", "dry_run": false })).unwrap();
    assert_eq!((again["changed"].as_u64(), again["unchanged"].as_u64(), again["added"].as_u64()), (Some(1), Some(1), Some(0)));
    assert!(again["rows"].as_array().unwrap().iter().all(|r| r["matched"] == "foreign_key"), "{again}");
    assert_eq!(s.project().unwrap().devices.get("-K91").unwrap().parts[0].number, "3RT2016");
    // One undo step per import.
    run(&mut s, "undo", json!({})).unwrap();
    assert_eq!(s.project().unwrap().devices.get("-K91").unwrap().parts[0].number, "3RT2015");
    run(&mut s, "undo", json!({})).unwrap();
    assert!(s.project().unwrap().devices.get("-K91").is_none() && s.project().unwrap().foreign_keys.is_empty());
}

#[test]
fn a_file_with_other_column_names_is_imported_with_a_scheme_of_the_project() {
    let dir = temp_dir("project-import-scheme");
    let file = dir.join("erp.csv");
    std::fs::write(&file, "Kennzeichen;Materialnr;Artikel\nK91;100;3rt2015\nF91;101;5SY6\n").unwrap();
    let path = file.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    assert!(run(&mut s, "import_into", json!({ "path": path })).is_err(), "no tag column without a scheme");
    let scheme = json!({ "name": "ERP", "system": "erp", "key": { "column": "Kennzeichen", "convert": "prefix:-" }, "id": { "column": "Materialnr" }, "fields": [{ "field": "part", "column": "Artikel", "convert": "upper(value)" }], "missing": "delete" });
    run(&mut s, "set_import_scheme", json!({ "scheme": scheme })).unwrap();
    let done = run(&mut s, "import_into", json!({ "path": path, "scheme": "ERP", "dry_run": false })).unwrap();
    assert_eq!((done["added"].as_u64(), done["system"].as_str()), (Some(2), Some("erp")), "{done}");
    assert_eq!(s.project().unwrap().devices.get("-K91").unwrap().parts[0].number, "3RT2015");

    std::fs::write(&file, "Kennzeichen;Materialnr;Artikel\nK91;100;3RT2015\n").unwrap();
    let gone = run(&mut s, "import_into", json!({ "path": path, "scheme": "ERP", "dry_run": false })).unwrap();
    assert_eq!((gone["to_delete"].as_u64(), gone["deleted"].as_u64()), (Some(1), Some(0)), "a deletion only when named");
    assert!(s.project().unwrap().devices.get("-F91").is_some());
    let named = run(&mut s, "import_into", json!({ "path": path, "scheme": "ERP", "only": "-F91", "dry_run": false })).unwrap();
    assert_eq!(named["deleted"].as_u64(), Some(1));
    assert!(s.project().unwrap().devices.get("-F91").is_none());
}

#[test]
fn an_import_scheme_of_the_company_library_is_used_in_another_project() {
    let dir = temp_dir("project-import-company-scheme");
    let company = dir.join("company");
    std::fs::create_dir_all(&company).unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    let scheme = json!({ "name": "ERP", "system": "erp", "key": { "column": "Kennzeichen", "convert": "prefix:-" } });
    run(&mut s, "set_import_scheme", json!({ "scheme": scheme })).unwrap();
    run(&mut s, "save_project", json!({ "path": company.join("company.oecproj").to_str().unwrap() })).unwrap();
    assert_eq!(std::fs::read_dir(company.join("library/general/import_scheme")).unwrap().count(), 1, "the scheme is a library file");

    let file = dir.join("erp.csv");
    std::fs::write(&file, "Kennzeichen;Artikel\nK91;3RT2015\n").unwrap();
    let path = file.to_str().unwrap();
    let mut s = session();
    run(&mut s, "new_project", json!({})).unwrap();
    assert!(run(&mut s, "import_into", json!({ "path": path, "scheme": "ERP" })).is_err(), "no master library: no scheme");
    run(&mut s, "set_library_master", json!({ "folder": company.to_str().unwrap() })).unwrap();
    let done = run(&mut s, "import_into", json!({ "path": path, "scheme": "ERP", "dry_run": false })).unwrap();
    assert_eq!((done["added"].as_u64(), done["system"].as_str()), (Some(1), Some("erp")), "{done}");
    assert!(s.project().unwrap().devices.get("-K91").is_some());
    assert!(s.project().unwrap().integration.import_schemes.is_empty(), "the scheme stays in the company library");
}

#[test]
fn a_batch_of_a_thousand_commands_analyses_once_and_undoes_as_one_step() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "set_report_scheme", json!({ "name": "Short", "kind": "device_list", "form": { "rows": 2 } })).unwrap();
    run(&mut s, "set_report_block", json!({ "name": "Devices", "kind": "device_list", "scheme": "Short", "per_group": false })).unwrap();
    run(&mut s, "generate_report_blocks", json!({})).unwrap();
    run(&mut s, "add_page", json!({ "name": "S1" })).unwrap();
    let first = run(&mut s, "list_report_blocks", json!({})).unwrap()[0]["pages"][0].clone();
    run(&mut s, "set_report_page", json!({ "page": first, "follow": true })).unwrap();
    let text = |i: usize| json!({ "page": "S1", "x": 20 + (i % 90) * 4, "y": 20 + (i / 90) * 4, "text": format!("T{i}") });
    // The report pages follow every command run alone: an analysis each.
    let n = s.analyses;
    for i in 0..3 {
        run(&mut s, "add_text", text(i)).unwrap();
    }
    assert!(s.analyses - n >= 3);
    let before = s.project().unwrap().clone();
    let n = s.analyses;
    let steps_of_batch: Vec<Value> = (0..1000).map(|i| json!({ "command": "add_text", "args": text(i + 3) })).collect();
    let done = run(&mut s, "batch", json!({ "steps": steps_of_batch })).unwrap();
    assert_eq!(s.analyses - n, 1, "a batch analyses once");
    assert_eq!(done["steps"], 1000);
    let after = s.project().unwrap().clone();
    assert_eq!(after.pages.iter().find(|p| p.name == "S1").unwrap().texts.len(), 1003);
    run(&mut s, "undo", json!({})).unwrap();
    assert!(*s.project().unwrap() == before, "one undo takes the batch back");
    run(&mut s, "redo", json!({})).unwrap();
    assert!(*s.project().unwrap() == after, "one redo brings it again");
}

#[test]
fn a_batch_with_a_failing_command_changes_nothing_and_names_it() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    run(&mut s, "add_page", json!({ "name": "S1" })).unwrap();
    let (before, can_undo) = (s.project().unwrap().clone(), s.can_undo());
    let steps = json!([
        { "command": "add_text", "args": { "page": "S1", "x": 20, "y": 20, "text": "a" } },
        { "command": "set_page", "args": { "page": "S1", "description": "Power" } },
        { "command": "add_text", "args": { "page": "S9", "x": 20, "y": 20, "text": "b" } },
    ]);
    let e = run(&mut s, "batch", json!({ "steps": steps })).unwrap_err();
    assert!(e.contains("Step 2 ") && e.contains("add_text"), "{e}");
    assert!(*s.project().unwrap() == before);
    assert_eq!((s.can_undo(), s.can_redo()), (can_undo, false));
}

#[test]
fn a_project_from_before_iso_text_heights_names_the_command_that_takes_its_sizes_over() {
    let dir = temp_dir("project-text-heights");
    let file = dir.join("p.oec");
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Plant", "path": file.to_str().unwrap() })).unwrap();
    let opened = run(&mut s, "open_project", json!({ "path": file.to_str().unwrap() })).unwrap();
    assert!(opened.get("text_heights").is_none(), "a new project is marked: {opened}");
    let old = dir.join("old.oec");
    std::fs::write(&old, r#"{ "format": 8, "info": { "name": "Old" }, "pages": [{ "id": 1, "name": "1", "texts": [{ "id": 2, "text": "A", "size": 2.0 }] }], "next_id": 3 }"#).unwrap();
    let opened = run(&mut s, "open_project", json!({ "path": old.to_str().unwrap() })).unwrap();
    assert!(opened["text_heights"].as_str().unwrap().contains("upgrade_text_heights"), "{opened}");
    run(&mut s, "upgrade_text_heights", json!({ "mode": "scale" })).unwrap();
    let size = s.project().unwrap().pages[0].texts[0].size;
    assert!((size - 1.795).abs() < 1e-4, "{size}");
    assert!(openecraft_core::text_sizes::is_iso(s.project().unwrap()));
}

#[test]
fn a_dry_run_batch_answers_with_the_changes_and_changes_nothing() {
    let dir = temp_dir("project-dry-batch");
    let mut s = session();
    let manifest = dir.join("plant").join("plant.oecproj");
    run(&mut s, "new_project", json!({ "demo": true, "path": manifest.to_str().unwrap() })).unwrap();
    let page = s.project().unwrap().pages.iter().find(|p| p.kind == openecraft_core::model::PageKind::Schematic).unwrap().name.clone();
    let (before, state, files) = (s.project().unwrap().clone(), s.state(), folder_bytes(&dir.join("plant")));
    let steps = json!([
        { "command": "add_text", "args": { "page": page, "x": 20, "y": 20, "text": "dry" } },
        { "command": "set_page", "args": { "page": page, "description": "Dry run" } },
    ]);
    let out = run(&mut s, "batch", json!({ "steps": steps, "dry_run": true })).unwrap();
    assert_eq!((out["dry_run"].clone(), out["steps"].clone()), (json!(true), json!(2)), "{out}");
    assert!(*s.project().unwrap() == before, "the project stays");
    assert_eq!(s.state(), state, "the history stays");
    assert_eq!(folder_bytes(&dir.join("plant")), files, "the folder stays");
    assert_eq!(run(&mut s, "project_info", json!({})).unwrap()["unsaved"], false);
    let changes = out["changes"]["changes"].as_array().unwrap();
    assert!(changes.iter().any(|c| c["kind"] == "added" && c["object"] == "Text"), "{out}");
    assert!(changes.iter().any(|c| c["kind"] == "changed" && c["object"] == "Page" && c["new"] == "Dry run"), "{out}");
    // The same steps without dry_run make exactly these changes.
    run(&mut s, "batch", json!({ "steps": steps })).unwrap();
    assert_eq!(openecraft_api::output::changes_json(&before, s.project().unwrap()), out["changes"]);
}
