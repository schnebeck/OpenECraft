use super::*;

fn example() -> Folders {
    let mut f = Folders::default();
    f.create("Customers/Customer A/Building 1").unwrap();
    f.create("Customers/Customer A/Building 2").unwrap();
    f.create("Customers/Customer B/Production").unwrap();
    f.create("Templates").unwrap();
    f.create("Archive").unwrap();
    f.place("Plant 1", "Customers/Customer A/Building 1").unwrap();
    f.place("Line 7", "Customers/Customer B/Production").unwrap();
    f
}

#[test]
fn a_folder_is_created_with_the_folders_above_it() {
    let f = example();
    assert_eq!(
        f.list(),
        [
            "Archive",
            "Customers",
            "Customers/Customer A",
            "Customers/Customer A/Building 1",
            "Customers/Customer A/Building 2",
            "Customers/Customer B",
            "Customers/Customer B/Production",
            "Templates",
        ]
    );
    let mut f = f;
    assert_eq!(f.create("Archive"), Err(FolderError::Exists("Archive".into())));
    assert_eq!(f.create("Archive/"), Err(FolderError::Invalid("Archive/".into())));
}

#[test]
fn a_renamed_folder_keeps_its_folders_and_projects() {
    let mut f = example();
    f.rename("Customers/Customer A", "Archive/Customer A").unwrap();
    assert!(f.folders.contains("Archive/Customer A/Building 2"), "an empty folder in it moves along");
    assert!(!f.folders.iter().any(|p| p.starts_with("Customers/Customer A")));
    assert_eq!(f.of("Plant 1"), "Archive/Customer A/Building 1");
    assert_eq!(f.of("Line 7"), "Customers/Customer B/Production", "the folder beside it stays");
    assert_eq!(f.rename("Archive", "Archive/Old"), Err(FolderError::IntoItself("Archive".into())));
    assert_eq!(f.rename("Templates", "Customers"), Err(FolderError::Exists("Customers".into())));
    assert_eq!(f.rename("Missing", "Other"), Err(FolderError::NotFound("Missing".into())));
    let deep = vec!["d"; openecraft_core::collab::folders::MAX_DEPTH - 1].join("/");
    let before = f.clone();
    assert!(matches!(f.rename("Archive", &deep), Err(FolderError::Invalid(_))), "the folders in it would lie too deep");
    assert_eq!(f, before, "a refused rename changes nothing");
}

#[test]
fn only_a_folder_without_projects_is_deleted() {
    let mut f = example();
    assert_eq!(f.delete("Customers"), Err(FolderError::NotEmpty("Customers".into(), 2)));
    f.delete("Customers/Customer A/Building 2").unwrap();
    f.place("Plant 1", "").unwrap();
    f.delete("Customers/Customer A").unwrap();
    assert!(!f.folders.iter().any(|p| p.starts_with("Customers/Customer A")), "with the folders in it");
    assert_eq!(f.of("Plant 1"), "", "the project lies at the top level");
    assert_eq!(f.place("Line 7", "Missing"), Err(FolderError::NotFound("Missing".into())));
}

#[test]
fn a_file_written_by_hand_is_tidied() {
    let text = r#"{"folders": ["Archive", "bad/", "Old/2025"], "projects": {"Plant 1": "Customers/Customer A", "Gone": "Archive", "Line 7": "/x"}}"#;
    let f: Folders = serde_json::from_str(text).unwrap();
    let f = f.tidy(|name| name != "Gone");
    assert_eq!(f.list(), ["Archive", "Customers", "Customers/Customer A", "Old", "Old/2025"]);
    assert_eq!(f.of("Plant 1"), "Customers/Customer A");
    assert_eq!((f.of("Gone"), f.of("Line 7")), ("", ""), "a project that is gone or in an invalid folder lies at the top");
}
