use super::*;

fn project(name: &str, title: &str, folder: &str) -> ProjectSummary {
    ProjectSummary { name: name.into(), title: title.into(), folder: folder.into(), ..Default::default() }
}

fn example() -> (Vec<String>, Vec<ProjectSummary>) {
    let folders = ["Customers", "Customers/Customer A", "Customers/Customer A/Building 1", "Customers/Customer A/Building 2", "Customers/Customer B", "Templates", "Archive"];
    let projects = vec![
        project("Plant 1", "Press line", "Customers/Customer A/Building 1"),
        project("Loose", "", ""),
        project("Line 7", "Production", "Customers/Customer B/Production"),
        project("IEC template", "", "Templates"),
    ];
    (folders.iter().map(|f| f.to_string()).collect(), projects)
}

/// The rows as text: a folder `+`/`-` (closed/open) with its count, a project by name, indented by depth.
fn texts(rows: &[Row], projects: &[ProjectSummary]) -> Vec<String> {
    rows.iter()
        .map(|r| match r {
            Row::Folder { path, depth, open, projects } => format!("{}{} {} ({projects})", "  ".repeat(*depth), if *open { "-" } else { "+" }, path),
            Row::Project { index, depth } => format!("{}{}", "  ".repeat(*depth), projects[*index].name),
        })
        .collect()
}

#[test]
fn closed_folders_hide_what_they_hold() {
    let (folders, projects) = example();
    let rows = rows(&folders, &projects, &BTreeSet::new(), "");
    assert_eq!(texts(&rows, &projects), ["+ Archive (0)", "+ Customers (2)", "+ Templates (1)", "Loose"], "folders first, then the projects at the top level");
}

#[test]
fn open_folders_show_their_folders_then_their_projects() {
    let (folders, projects) = example();
    let open: BTreeSet<String> = ["Customers", "Customers/Customer A", "Customers/Customer A/Building 1", "Customers/Customer B"].map(String::from).into();
    assert_eq!(
        texts(&rows(&folders, &projects, &open, ""), &projects),
        [
            "+ Archive (0)",
            "- Customers (2)",
            "  - Customers/Customer A (1)",
            "    - Customers/Customer A/Building 1 (1)",
            "      Plant 1",
            "    + Customers/Customer A/Building 2 (0)",
            "  - Customers/Customer B (1)",
            "    + Customers/Customer B/Production (1)",
            "+ Templates (1)",
            "Loose",
        ],
        "a folder only a project names (Production) is shown too"
    );
}

#[test]
fn the_search_finds_projects_in_every_folder() {
    let (folders, projects) = example();
    let closed = BTreeSet::new();
    assert_eq!(
        texts(&rows(&folders, &projects, &closed, "press"), &projects),
        ["- Customers (2)", "  - Customers/Customer A (1)", "    - Customers/Customer A/Building 1 (1)", "      Plant 1"],
        "by the title, with the folders above it open"
    );
    assert_eq!(texts(&rows(&folders, &projects, &closed, "TEMPLATES"), &projects), ["- Templates (1)", "  IEC template"], "by the folder, ignoring case");
    assert_eq!(texts(&rows(&folders, &projects, &closed, "archive"), &projects), ["- Archive (0)"], "an empty folder by its name");
    assert!(rows(&folders, &projects, &closed, "nothing like it").is_empty());
}

#[test]
fn servers_without_folders_list_the_projects() {
    let (_, mut projects) = example();
    for p in &mut projects {
        p.folder.clear();
    }
    assert_eq!(texts(&rows(&[], &projects, &BTreeSet::new(), ""), &projects), ["IEC template", "Line 7", "Loose", "Plant 1"]);
}
