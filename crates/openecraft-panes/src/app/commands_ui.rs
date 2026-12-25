//! Runs the commands of `crate::commands` for the ribbon, the backstage, the quick
//! access row, the context menus, the command search and the shortcuts: whether a
//! command can run now, whether a toggle is on, the entries of the menus that change
//! with the project, and the global shortcuts.

use crate::commands::{self, Cmd};
use openecraft_core::collab::{FunctionRight, ProjectRight, Right, Rights};

/// The right per function a command of the shell needs (roadmap 4.11).
fn function(cmd: Cmd) -> Option<FunctionRight> {
    use Cmd as C;
    Some(match cmd {
        C::SaveAs | C::SaveAsSplit | C::SaveAsProjectTemplate | C::CopyProject | C::ShareLink | C::CheckInVault | C::ExportSettings | C::PrintAll | C::PrintPage | C::PdfInLanguage | C::LayoutNcData | C::WiringExport | C::SimulationExport => FunctionRight::Export,
        C::EditSymbol | C::CopySymbolToProject | C::SyncLibrary | C::AddPluginSymbols | C::SavePageAsTemplate | C::ImportSymbols | C::ImportPageTemplates | C::ImportPlotStyles => FunctionRight::EditLibrary,
        C::ImportParts => FunctionRight::EditParts,
        C::UpdateReportBlocks => FunctionRight::Generate,
        _ => return None,
    })
}

/// Commands that change the project data, not the items of a page; a new page is one of them.
fn changes_data(cmd: Cmd) -> bool {
    use Cmd as C;
    matches!(
        cmd,
        C::EditSymbol | C::SyncLibrary | C::AddPluginSymbols | C::SavePageAsTemplate | C::ImportSymbols | C::ImportPageTemplates | C::ImportPlotStyles | C::ImportSettings | C::ImportKicadBoard | C::ImportParts
            | C::NewSchematicPage | C::NewPage | C::NewSubPage | C::NewSection | C::NewDocumentPage | C::DuplicatePage | C::PastePages | C::NewTerminalStrip | C::UpdateReportBlocks
            | C::LayoutMountingPage | C::LayoutDrillingPage | C::LayoutModelViewPage | C::NewEnclosure | C::NewRoom
            | C::LayoutRail | C::LayoutDuct | C::LayoutBusbar | C::LayoutCutout | C::LayoutPlatePlane | C::LayoutPartition | C::LayoutBarrier | C::LayoutSwingFrame | C::LayoutRoutingPath | C::LayoutReservation
            | C::LayoutRouteByHand | C::LayoutFollowRoute | C::LayoutSlantRoute | C::LayoutAutomaticStretch | C::LayoutRouteAutomatically
            | C::LayoutDrawWalls | C::LayoutInnerWalls | C::LayoutRoomDoor | C::LayoutRoomWindow | C::LayoutRoomPenetration | C::LayoutRoomEntry | C::LayoutPlotBoundary
    )
}

/// The right (its English title) `cmd` lacks on the open project: the command is greyed out and says so. `layout`: Cut,
/// Paste and Delete act on the panel layout, which is project data.
pub fn missing_right(cmd: Cmd, layout: bool, rights: &Rights) -> Option<&'static str> {
    if let Some(right) = function(cmd).filter(|r| !rights.may_function(*r)) {
        return Some(right.title());
    }
    let data = changes_data(cmd) || (layout && matches!(cmd, Cmd::Cut | Cmd::Paste | Cmd::Delete));
    let right = if data {
        ProjectRight::EditProject
    // It draws on another page than the current one, which may be released.
    } else if commands::changes_page(cmd) || cmd == Cmd::PlaceInAnotherRepresentation {
        ProjectRight::EditPages
    } else {
        return None;
    };
    (!rights.may(right)).then(|| right.title())
}

pub fn close_command_menu(ui: &egui::Ui) {
    // The same buttons appear in Settings, where close() would collapse the window.
    if egui::containers::menu::is_in_menu(ui) {
        ui.close();
    }
}

#[cfg(test)]
mod tests;
