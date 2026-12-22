use super::*;

#[test]
fn folder_names_and_paths_are_checked() {
    assert!(valid_folder("Customers"));
    assert!(valid_folder("Customers/Customer A/Building 1"));
    assert!(valid_folder("Kunden/Müller & Söhne (2026)"), "any printable character but the separator");
    for bad in ["", "/", "Customers/", "/Customers", "Customers//A", " Customers", "Customers /A", "a\tb"] {
        assert!(!valid_folder(bad), "{bad:?}");
    }
    assert!(!valid_folder_name(&"x".repeat(MAX_NAME + 1)));
    let deep = vec!["a"; MAX_DEPTH].join("/");
    assert!(valid_folder(&deep));
    assert!(!valid_folder(&format!("{deep}/a")), "not deeper than {MAX_DEPTH}");
}

#[test]
fn paths_are_taken_apart_and_joined() {
    assert_eq!((parent("Customers/Customer A"), folder_name("Customers/Customer A")), ("Customers", "Customer A"));
    assert_eq!((parent("Templates"), folder_name("Templates")), ("", "Templates"));
    assert_eq!(join("", "Archive"), "Archive");
    assert_eq!(join("Customers", "Customer B"), "Customers/Customer B");
    assert_eq!((depth(""), depth("Archive"), depth("Customers/Customer A/Building 1")), (0, 1, 3));
    assert_eq!(ancestors("Customers/Customer A/Building 1").collect::<Vec<_>>(), ["Customers", "Customers/Customer A", "Customers/Customer A/Building 1"]);
    assert_eq!(ancestors("").count(), 0);
}

#[test]
fn a_renamed_folder_takes_what_lies_in_it_along() {
    assert!(within("Customers/Customer A", "Customers"));
    assert!(within("Customers", "Customers"));
    assert!(within("Archive", ""), "everything lies in the top level");
    assert!(!within("Customers 2", "Customers"), "a name that only starts the same lies beside it");
    assert_eq!(moved("Customers/Customer A/Building 1", "Customers/Customer A", "Archive/Customer A").as_deref(), Some("Archive/Customer A/Building 1"));
    assert_eq!(moved("Customers", "Customers", "Clients").as_deref(), Some("Clients"));
    assert_eq!(moved("Customers 2", "Customers", "Clients"), None);
    assert_eq!(moved("Customers", "", "Clients"), None, "the top level is not renamed");
}

#[test]
fn the_requests_have_their_paths() {
    assert_eq!(folders_path(), "/api/v1/folders");
    assert_eq!(folder_path("Plant 1"), "/api/v1/projects/Plant%201/folder");
    let list: FolderList = serde_json::from_str("{}").unwrap();
    assert!(list.folders.is_empty());
}
