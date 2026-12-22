use super::*;
use openecraft_core::collab::ProjectRole;

/// Roadmap 4.11: a command whose right is missing names it; without a limit none is missing.
#[test]
fn a_command_names_the_right_it_lacks() {
    let missing = |cmd, role| missing_right(cmd, false, &Rights::of_role(role));
    for d in commands::ALL {
        assert_eq!(missing_right(d.cmd, false, &Rights::default()), None, "{}", d.id);
        assert_eq!(missing(d.cmd, ProjectRole::Editor), None, "{}: an editor lacks only the right to release", d.id);
    }
    assert_eq!(missing(Cmd::WireTool, ProjectRole::Viewer), Some(ProjectRight::EditPages.title()));
    assert_eq!(missing(Cmd::NewPage, ProjectRole::Reviewer), Some(ProjectRight::EditProject.title()));
    assert_eq!(missing(Cmd::ImportSymbols, ProjectRole::Viewer), Some(FunctionRight::EditLibrary.title()));
    assert_eq!(missing(Cmd::PrintAll, ProjectRole::Viewer), None, "a viewer exports");
    assert_eq!(missing(Cmd::Copy, ProjectRole::Viewer), None);
    let no_export = Rights { functions: Some([FunctionRight::Generate].into()), project: None };
    for cmd in [Cmd::PrintAll, Cmd::PrintPage, Cmd::SaveAs, Cmd::CopyProject, Cmd::ShareLink, Cmd::PdfInLanguage, Cmd::WiringExport] {
        assert_eq!(missing_right(cmd, false, &no_export), Some(FunctionRight::Export.title()), "{cmd:?}");
    }
    let pages = Rights { project: Some([ProjectRight::EditPages].into()), functions: None };
    assert_eq!(missing_right(Cmd::Delete, false, &pages), None);
    assert_eq!(missing_right(Cmd::Delete, true, &pages), Some(ProjectRight::EditProject.title()), "the layout is project data");
}
