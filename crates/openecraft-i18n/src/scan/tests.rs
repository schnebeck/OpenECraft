use super::*;

#[test]
fn members_map_to_areas() {
    assert_eq!(area_of_member("openecraft"), "editor");
    assert_eq!(area_of_member("crates/openecraft-core"), "core");
    assert_eq!(area_of_member("crates/openecraft-api"), "plugins");
    assert_eq!(area_of_member("crates/openecraft-assistant"), "editor");
    assert_eq!(area_of_member("cli"), "cli");
    assert_eq!(area_of_member("crates/openecraft-ui"), "ui");
    assert_eq!(area_of_member("parts-server"), "parts");
    assert_eq!(area_of_member("parts-manager"), "parts");
    assert_eq!(area_of_member("crates/openecraft-design"), "core");
    assert_eq!(area_of_member("crates/openecraft-panes"), "editor");
    assert_eq!(area_of_member("crates/openecraft-unknown"), "");
    // Every member has an area of its own: a new crate is added to a list of `scan.rs`.
    for member in members(&workspace_root()) {
        assert!(AREAS.contains(&area_of_member(&member)), "{member} has no catalog area (add it to a list in scan.rs)");
    }
}

#[test]
fn texts_used_by_two_areas_are_common() {
    assert_eq!(area_for(&BTreeSet::new()), None);
    assert_eq!(area_for(&BTreeSet::from(["core"])), Some("core"));
    assert_eq!(area_for(&BTreeSet::from(["core", "editor"])), Some("common"));
}

#[test]
fn literals_are_found_and_unescaped() {
    let src = r#"
        ui.label(tr("Open"));
        let s = tr_fmt!("Saved {}", name);
        const T: &str = tr_const!("Say \"hi\"\n");
        issue!(Severity::Error, target, "Cable {} defined {} times", tag, n);
        other_tr("not this"); tr(variable); matr("nor this");
    "#;
    let texts = texts_in_source(src);
    assert_eq!(texts, ["Cable {} defined {} times", "Open", "Saved {}", "Say \"hi\"\n"]);
}

#[test]
fn symbol_names_are_found_in_library_files() {
    let src = "{\n  \"name\": \"Relay coil\",\n  \"item\": {\"name\" : \"Say \\\"hi\\\" \\u00b0C\", \"key\": \"name\"}\n}";
    assert_eq!(names_in_json(src), ["Relay coil", "Say \"hi\" \u{b0}C"]);
    assert!(names_in_json(r#"[{"alias": "gb_lamp", "key": "lamp"}]"#).is_empty());
    let used = used_texts(&workspace_root());
    assert!(used.contains_key("Relay / contactor coil"), "the names of the shipped symbol files");
    let gb = used.get("Contactor coil KM (GB)").expect("the names of the aliases");
    assert!(gb.files.iter().all(|f| f.ends_with("library/iec/symbol.aliases.json")), "{:?}", gb.files);
}

#[test]
fn unescapes_rust_escapes() {
    assert_eq!(unescape(r#"a\nb\t\"c\"\\"#), "a\nb\t\"c\"\\");
    assert_eq!(unescape("plain"), "plain");
    assert_eq!(unescape("a:\r\nb\rc"), "a:\nb\rc");
}

#[test]
fn the_workspace_is_scanned() {
    let used = used_texts(&workspace_root());
    assert!(used.len() > 500, "source scan found only {} texts – scanner broken?", used.len());
    let cancel = used.get("Cancel").expect("Cancel is translated somewhere");
    assert_eq!(area_for(&cancel.areas), Some("common"));
    assert_eq!(cancel.files.len(), cancel.areas.len());
}
