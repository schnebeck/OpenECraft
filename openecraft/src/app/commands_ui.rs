use openecraft_core::production::SheetExt;
use super::*;
use crate::commands::{self, Kind};
use openecraft_core::arrange::Align;
use openecraft_core::lighting::SceneKind;
use openecraft_core::review::{MarkupKind, Pen};
use openecraft_core::{conndef, graphics, routing};
use openecraft_core::model::page_graphics::drawings_read;
use openecraft_core::model::{Axis3, SectionPlane};
use openecraft_core::spatial::SnapKind;
use openecraft_core::symlib;
pub(crate) use openecraft_panes::app::commands_ui::*;
use super::plugins_ui::run_named;
use serde_json::json;

/// Changes the open project by `f` as one undo step named `command` ([`edit_copy`]) and gives what `f` gave. When `f`
/// fails nothing changes and no step is made.
fn step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Project) -> Result<R, String>) -> Result<R, String> {
    let mut out = None;
    edit_copy(session, command, |prj| {
        out = Some(f(prj)?);
        Ok(())
    })?;
    Ok(out.expect("the change ran"))
}

/// Runs the command `name` of a plugin with `args` as one undo step; refused, saying why, when its plugin is switched
/// off. When it fails nothing changes.
pub(super) fn command_step(session: &mut Session, plugins: &openecraft_api::Plugins, name: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
    if plugins.command(name).is_none() {
        return Err(tr("The plugin of this command is switched off").to_string());
    }
    run_named(session, plugins, name, args)
}

/// The key of the open state of the window of [`Cmd::KnownComputers`] in egui's memory.
pub(super) const KNOWN_COMPUTERS: &str = "known_computers";

impl App {
    /// The ends of the connection of the selected wire on the current page, as (source, target).
    pub(super) fn selected_connection(&self) -> Option<[String; 2]> {
        let prj = &self.session.prj;
        let page = self.session.page;
        let wire = self.editor.selection.iter().find(|id| prj.pages.get(page).is_some_and(|p| p.wires.iter().any(|w| w.id == **id)))?;
        let c = openecraft_core::netlist::ends::of_wire(prj, self.session.analysis.connections.as_slice(), page, *wire)?;
        Some([openecraft_core::netlist::pin_designation(prj, c.a), openecraft_core::netlist::pin_designation(prj, c.b)])
    }

    /// The right the user lacks for a command on the open project (roadmap 4.11), as text.
    pub(super) fn cmd_refusal(&self, cmd: Cmd) -> Option<String> {
        let layout = matches!(self.active_doc, Pane::LayoutView | Pane::LightingView);
        missing_right(cmd, layout, self.plugins.rights()).map(openecraft_core::collab::needs)
    }

    /// Whether a command can run now.
    pub(super) fn cmd_enabled(&self, cmd: Cmd) -> bool {
        if self.cmd_refusal(cmd).is_some() {
            return false;
        }
        let has_sel = !self.editor.selection.is_empty();
        let pages = self.session.prj.pages.len();
        let page = self.session.page;
        // Cut, copy and paste act on the panel layout while it is the document worked in.
        if self.active_doc == Pane::LayoutView && matches!(cmd, Cmd::Cut | Cmd::Copy | Cmd::Paste) {
            return if cmd == Cmd::Paste { self.panel_ui.can_paste() } else { !self.panel_ui.selection.is_empty() };
        }
        if commands::changes_page(cmd) && !self.page_editable() {
            return false;
        }
        if self.closed && commands::needs_project(cmd) {
            return false;
        }
        match cmd {
            Cmd::Undo => self.session.can_undo(),
            Cmd::UndoRest => self.session.can_undo_rest(),
            Cmd::AddPluginSymbols => self.plugins.symbols().any(|s| self.session.prj.symbol(&s.key).is_none()),
            Cmd::Redo => self.session.history.can_redo(),
            // Rotate turns the symbol to place while a placing tool is active.
            Cmd::Rotate => has_sel || matches!(self.editor.tool, Tool::Place(_) | Tool::Junction(_)),
            // In the lighting view Delete takes the furniture or the task area picked.
            Cmd::Delete if self.active_doc == Pane::LightingView => self.lighting.can_delete(),
            Cmd::Cut | Cmd::Copy | Cmd::Delete | Cmd::Mirror | Cmd::BringToFront | Cmd::SendToBack | Cmd::MoveBy | Cmd::MultipleCopy | Cmd::SaveSelectionAsMacro | Cmd::AutoConnectSelection => has_sel,
            Cmd::Paste => self.editor.clip.is_some(),
            Cmd::CopyToProject => self.active_doc != Pane::LayoutView && !self.copy_targets().is_empty() && self.copy_source_ok(),
            Cmd::AlignCoreLabels => self.core_label_definition().is_some(),
            Cmd::Align => self.editor.selection.len() >= 2,
            Cmd::Distribute => self.editor.selection.len() >= 3,
            // The views of the page editor, while it is the document worked in.
            Cmd::ViewBack | Cmd::ViewForward => matches!(self.active_doc, Pane::Page | Pane::PageView(_) | Pane::Project(_)) && self.can_step_view(cmd == Cmd::ViewForward),
            Cmd::PreviousPage => page > 0,
            Cmd::NextPage => page + 1 < pages,
            Cmd::MovePageUp => page > 0 && openecraft_core::sections::of_page(&self.session.prj, page - 1) == openecraft_core::sections::of_page(&self.session.prj, page),
            Cmd::MovePageDown => page + 1 < pages && openecraft_core::sections::of_page(&self.session.prj, page + 1) == openecraft_core::sections::of_page(&self.session.prj, page),
            Cmd::DeletePage => self.session.may_delete_page(page, self.page_held_by_other(page)),
            Cmd::DuplicatePage | Cmd::CopyPages => !self.chosen_pages().is_empty(),
            Cmd::PastePages => self.page_clip.is_some(),
            Cmd::CheckInVault => self.vault.origin.is_some() && self.vault.signed_in && !self.vault.busy() && self.session_of(crate::projects::MAIN).is_some_and(|s| s.branch_name().is_none()),
            Cmd::PdfInLanguage => !self.session.prj.languages.targets.is_empty(),
            Cmd::UpdateReportBlocks => !self.session.prj.report_blocks.is_empty(),
            Cmd::RenameDevice | Cmd::PartSelection => self.selected_tag().is_some(),
            Cmd::EditSymbol => self.selected_symbol().is_some(),
            Cmd::ReplaceSymbol => !self.view_only() && self.plugins.command("update_symbol").is_some() && !self.replace_targets().is_empty(),
            Cmd::PlaceInAnotherRepresentation => !self.view_only() && !self.simulation.sim.running() && self.plugins.command("place_function").is_some() && self.another_representation().is_some(),
            Cmd::CopySymbolToProject => !self.view_only() && self.plugins.command("copy_symbol_to_project").is_some() && self.selected_builtin_symbol().is_some(),
            Cmd::ExchangeConnectionEnds => !self.view_only() && self.plugins.command("exchange_connection_ends").is_some() && self.selected_connection().is_some(),
            Cmd::RenameCable => self.selected_cable().is_some() && self.page_editable() && !self.view_only() && self.can_rename_cable(),
            Cmd::NewTerminalStrip => !self.view_only(),
            Cmd::SyncLibrary => openecraft_ui::io::has_file_system() && !self.view_only(),
            Cmd::CheckLibraryFiles => !self.view_only() && self.session.saves_per_operation() && !self.session.on_own_file_system(),
            Cmd::EditFormat => !self.view_only() && format_ui::formattable(&self.session.prj).next().is_some(),
            Cmd::ShowInLayout | Cmd::ShowIn3d => self.page_pick_shown() || self.selected_tag().is_some_and(|t| openecraft_core::panel::locate(&self.session.prj, &t).is_some()),
            Cmd::ShowInSchematic => !self.panel_ui.pick().is_empty(),
            Cmd::LightingArrange => self.lighting.can_arrange(),
            Cmd::LightingFurniture | Cmd::LightingTaskArea | Cmd::LightingObserver | Cmd::LightingEscapeRoute => self.lighting.can_furnish(),
            Cmd::DeleteCompletely if self.active_doc == Pane::LayoutView => !self.panel_ui.selection.is_empty(),
            Cmd::DeleteCompletely => has_sel && !self.view_only(),
            Cmd::Quit | Cmd::FullScreen => FileIo::has_own_window(),
            Cmd::View3dInWindow => self.own_windows,
            Cmd::PaneInWindow => self.own_windows && !self.closed && self.pane_for_window().is_some(),
            Cmd::PageInWindow => {
                self.own_windows
                    && match self.shell.windows.main_window() {
                        Some(id) => self.shell.windows.find(Pane::Page) != Some(id),
                        None => self.shell.windows.find(Pane::Page).is_none(),
                    }
            }
            Cmd::MainWorkingWindow => self.can_mark_window(),
            Cmd::NextOpenPane | Cmd::PreviousOpenPane => !self.closed,
            Cmd::NextTab | Cmd::PreviousTab => self.tab_group_pane().is_some_and(|(p, id)| self.pane_tree(id).and_then(|t| crate::dock::next_tab(t, p, true)).is_some()),
            Cmd::PageToMainWindow => self.shell.windows.find(Pane::Page).is_some(),
            Cmd::OpenInNewWindow | Cmd::NewInNewWindow => self.own_windows && !self.closed,
            // The second pages are pages of the main project.
            Cmd::SecondPageRight | Cmd::SecondPageBelow | Cmd::FreezePage => self.current == crate::projects::MAIN && pages > 0,
            Cmd::SecondPageInWindow => self.own_windows && self.current == crate::projects::MAIN && pages > 0,
            Cmd::GatherWindows => self.own_windows && !self.shell.windows.is_empty(),
            Cmd::CheckForUpdates => crate::updater::supported() && !self.updater.busy(),
            Cmd::InstallUpdate => matches!(self.updater.state(), crate::updater::State::Ready { .. }),
            Cmd::DownloadUpdate => matches!(self.updater.state(), crate::updater::State::Offered { .. } | crate::updater::State::Downloaded { .. }),
            Cmd::SkipUpdate => self.updater.skippable().is_some(),
            Cmd::InsertRefDrawing => pages > 0,
            Cmd::ReloadRefDrawings => openecraft_core::ref_drawing::any(&self.session.prj),
            Cmd::PostponeUpdate => self.updater.postponable(),
            Cmd::SaveAs | Cmd::SaveAsSplit => FileIo::can_save_in_place(),
            Cmd::NewProjectId => self.session.saves_per_operation(),
            Cmd::NextPageTab | Cmd::PreviousPageTab | Cmd::ClosePageTab => self.page_tabs.len() > 1,
            Cmd::HidePane => self.hide_target().is_some(),
            Cmd::DockPane => self.dock_target().is_some(),
            Cmd::LayoutDoorInside | Cmd::LayoutDoor | Cmd::LayoutFront => self.panel_ui.view == crate::panel_ui::View::Front && !self.panel_ui.in_room,
            Cmd::LayoutWalls => self.panel_ui.view != crate::panel_ui::View::ThreeD,
            Cmd::LayoutPlanes => self.panel_ui.view != crate::panel_ui::View::ThreeD && !self.panel_ui.in_room,
            Cmd::LayoutBusbar | Cmd::LayoutCutout | Cmd::LayoutRoutingPath | Cmd::LayoutReservation | Cmd::LayoutHeat | Cmd::LayoutNcData => !self.panel_ui.in_room,
            Cmd::LayoutPlatePlane | Cmd::LayoutPartition | Cmd::LayoutBarrier | Cmd::LayoutSwingFrame => !self.panel_ui.in_room,
            Cmd::LayoutRouteAutomatically => self.panel_ui.route_selected() && self.panel_ui.view != crate::panel_ui::View::Plan,
            Cmd::LayoutSlantRoute | Cmd::LayoutAutomaticStretch => self.panel_ui.view != crate::panel_ui::View::Plan,
            Cmd::LayoutWallPart | Cmd::LayoutInstallation | Cmd::LayoutFloorPart | Cmd::LayoutPipeRun | Cmd::LayoutDrawWalls | Cmd::LayoutInnerWalls | Cmd::LayoutRoomDoor | Cmd::LayoutRoomWindow | Cmd::LayoutRoomPenetration | Cmd::LayoutRoomEntry => self.panel_ui.in_room,
            Cmd::LayoutFloorPlan => self.panel_ui.in_room || self.panel_ui.site,
            Cmd::LayoutRackPart => self.session.prj.layout.enclosures.get(self.panel_ui.enclosure).is_some_and(openecraft_core::panel::is_rack),
            Cmd::LayoutBuilding => self.panel_ui.view == crate::panel_ui::View::ThreeD && self.panel_ui.in_room,
            Cmd::LayoutZones | Cmd::LayoutPaperPlan => self.panel_ui.in_room,
            Cmd::LayoutOpenWalls => self.panel_ui.view == crate::panel_ui::View::ThreeD && self.panel_ui.in_room,
            Cmd::LayoutCoversOff => openecraft_core::panel::fit::covers(&self.session.prj, None) != (0, 0),
            Cmd::LayoutDoorOpen | Cmd::LayoutFramesOpen => self.panel_ui.view == crate::panel_ui::View::ThreeD && !self.panel_ui.in_room,
            Cmd::LayoutLineup | Cmd::LayoutSite | Cmd::LayoutHideFrontWalls | Cmd::LayoutHideCeiling | Cmd::LayoutHidePvModules | Cmd::LayoutSeeThroughPv | Cmd::LayoutOpenDucts => self.panel_ui.view == crate::panel_ui::View::ThreeD,
            Cmd::SimulationPause | Cmd::SimulationReset | Cmd::SimulationExport => self.simulation.sim.running(),
            Cmd::SimulationStep => self.simulation.sim.running() && self.simulation.sim.paused,
            // A point is typed while a tool waits for one (or for the base point), on a page
            // in the main window: the window opens there, where the keys reach it.
            Cmd::EnterCoordinates => self.cmd_enabled(Cmd::SetBasePoint) && self.shell.windows.find(self.active_doc).is_none() && (self.editor.tool != Tool::Select || self.editor.coords.picking_base),
            Cmd::SetBasePoint => pages > 0 && self.active_doc.is_page() && !self.closed,
            Cmd::ResetBasePoint => self.page_id().is_some_and(|id| self.editor.coords.base_on(id).is_some()),
            // The keys reach the page of the main window, as for Enter coordinates.
            Cmd::KeyboardCursor => self.cmd_enabled(Cmd::SetBasePoint) && self.shell.windows.find(self.active_doc).is_none(),
            Cmd::TextMode if self.active_doc == Pane::LayoutView => {
                let view = self.panel_ui.view;
                ((view == crate::panel_ui::View::Front && !self.panel_ui.in_room) || (view == crate::panel_ui::View::Plan && self.panel_ui.in_room)) && !self.closed
            }
            Cmd::TextMode => pages > 0 && self.active_doc.is_page() && !self.closed,
            _ => true,
        }
    }

    /// The project in front may only be viewed here: a viewer of a shared project, or a folder of
    /// the browser another tab edits.
    pub(super) fn view_only(&self) -> bool {
        self.remote.viewer() || self.edited_in_another_tab()
    }

    /// The main project is a folder of the browser another tab edits.
    pub(super) fn main_view_only(&self) -> bool {
        self.remote.viewer() || self.browser_read_only
    }

    /// The project in front is the main one, a folder of the browser another tab edits; the project
    /// of another window is not.
    pub(super) fn edited_in_another_tab(&self) -> bool {
        self.browser_read_only && self.current == crate::projects::MAIN
    }

    /// Whether the current page can be edited by this user (no page while the
    /// simulation runs).
    pub(super) fn page_editable(&self) -> bool {
        let page = self.session.page;
        !self.simulation.sim.running() && self.session.may_edit_page(page, self.page_held_by_other(page) || self.view_only())
    }

    /// The grid size of the session's page: its own or the user's. Worked out from the session, not
    /// read from the editor, which follows the page only while it draws it.
    pub(super) fn page_grid(&self) -> f32 {
        self.editor.grid_for(self.session.prj.pages.get(self.session.page).and_then(Page::own_grid))
    }

    /// Sets the grid size the page worked on keeps (0: none of its own) as one undo step.
    fn set_page_grid(&mut self, grid: f32) {
        use openecraft_core::engine::{Origin, PropRef, TypedOp, Value, PROJECT};
        let page = self.session.page;
        // Made from the page's own field: the op fits, only a protected page refuses it (shown once).
        let done = self.session.edit_typed(Origin::Editor, "set_page", |prj| {
            let pg = &prj.pages[page];
            Ok(if pg.grid == grid { Vec::new() } else { vec![TypedOp::SetProp { object: pg.id, page: PROJECT, prop: PropRef::PageGrid, before: Value::Num(pg.grid), after: Value::Num(grid) }] })
        });
        if let Err(e) = done {
            self.session.refused.push(e);
        }
    }

    /// Whether a toggle is on; `None` for commands that are no toggles.
    pub(super) fn cmd_checked(&self, cmd: Cmd) -> Option<bool> {
        use crate::panel_ui::View;
        if let Some(on) = self.panel_ui.view_setting(cmd) {
            return Some(on);
        }
        let tool = &self.editor.tool;
        let on = match cmd {
            Cmd::AutoConnect => self.editor.autoconnect,
            Cmd::KeepConnections => self.editor.keep_connections,
            Cmd::Route => self.editor.autoroute,
            Cmd::SnapEndpoint => self.editor.snap_kinds.has(SnapKind::Endpoint),
            Cmd::SnapMidpoint => self.editor.snap_kinds.has(SnapKind::Midpoint),
            Cmd::SnapIntersection => self.editor.snap_kinds.has(SnapKind::Intersection),
            Cmd::SnapPerpendicular => self.editor.snap_kinds.has(SnapKind::Perpendicular),
            Cmd::SnapTangent => self.editor.snap_kinds.has(SnapKind::Tangent),
            Cmd::SnapCentre => self.editor.snap_kinds.has(SnapKind::Centre),
            Cmd::GridUnits => self.editor.coords.grid_units,
            Cmd::KeyboardCursor => self.editor.key_cursor.active(),
            Cmd::TextMode if self.active_doc == Pane::LayoutView => self.panel_ui.text_mode(),
            Cmd::TextMode => self.editor.text_mode,
            Cmd::SetBasePoint => self.editor.coords.picking_base,
            Cmd::Grid => self.editor.show_grid,
            Cmd::FreezePage => self.page_frozen(),
            Cmd::ConnectionPoints => self.editor.show_pins,
            Cmd::RevisionMarks => self.editor.show_revision_marks,
            Cmd::MacroBoxes => self.editor.show_macro_boxes,
            Cmd::SwitchedOffOptions => !self.shell.hide_switched_off,
            Cmd::WireColours => self.session.prj.wire_colors,
            Cmd::HighlightDevice => self.shell.highlight_device,
            Cmd::WorkspaceSchematic => self.workspace == Workspace::Schematic,
            Cmd::WorkspacePanel => self.workspace == Workspace::Panel,
            Cmd::WorkspaceWiring => self.workspace == Workspace::Wiring,
            Cmd::WorkspaceMounting => self.workspace == Workspace::Mounting,
            Cmd::WorkspaceReview => self.workspace == Workspace::Review,
            Cmd::WorkspacePreplanning => self.workspace == Workspace::Preplanning,
            Cmd::WorkspaceSimulation => self.workspace == Workspace::Simulation,
            Cmd::WorkspaceLighting => self.workspace == Workspace::Lighting,
            Cmd::LightingCalculate => self.lighting.calculating(),
            Cmd::Lighting3d => self.lighting.view.space,
            Cmd::LightingColours => self.lighting.view.show.colours,
            Cmd::LightingIsolines => self.lighting.view.show.isolines,
            Cmd::LightingValues => self.lighting.view.show.values,
            Cmd::LightingGlare => self.lighting.view.show.glare,
            Cmd::LightingEmergency => self.lighting.view.show.scene == SceneKind::Emergency,
            Cmd::LightingDaylight => self.lighting.view.show.scene == SceneKind::Daylight,
            Cmd::LightingWithDaylight => self.lighting.view.show.scene == SceneKind::WithDaylight,
            Cmd::LightingMoment => self.lighting.view.show.scene == SceneKind::Moment,
            Cmd::LightingAutonomy => self.lighting.view.show.scene == SceneKind::Autonomy,
            Cmd::LightingSunHours => self.lighting.view.show.scene == SceneKind::SunHours,
            Cmd::SimulationRun => self.simulation_wanted(),
            Cmd::SimulationPause => self.simulation.sim.running() && self.simulation.sim.paused,
            Cmd::SelectTool => *tool == Tool::Select,
            Cmd::WireTool => *tool == Tool::Wire,
            Cmd::TextTool => *tool == Tool::Text && self.editor.text_proto.is_none(),
            Cmd::ConnDefTool => *tool == Tool::ConnDef,
            Cmd::CableDefTool => *tool == Tool::CableDef,
            Cmd::StructureBoxTool => *tool == Tool::StructureBox,
            Cmd::RegionTool => *tool == Tool::Region,
            Cmd::JunctionTool => *tool == Tool::Junction(JunctionKind::Tee),
            Cmd::CornerTool => *tool == Tool::Junction(JunctionKind::Corner),
            Cmd::CrossingTool => *tool == Tool::Junction(JunctionKind::Crossing),
            Cmd::BridgeTool => *tool == Tool::Junction(JunctionKind::Bridge),
            Cmd::LineTool => *tool == Tool::Line,
            Cmd::RectTool => *tool == Tool::Rect,
            Cmd::DeviceBoxTool => *tool == Tool::DeviceBox,
            Cmd::DeviceConnectionTool => *tool == Tool::Place(openecraft_core::symbols::DEVICE_POINT),
            Cmd::CircleTool => *tool == Tool::Circle,
            Cmd::EllipseTool => *tool == Tool::Ellipse,
            Cmd::ArcTool => *tool == Tool::Arc,
            Cmd::SectorTool => *tool == Tool::Sector,
            Cmd::SplineTool => *tool == Tool::Spline,
            Cmd::PolylineTool => *tool == Tool::Polyline,
            Cmd::PolygonTool => *tool == Tool::Polygon,
            Cmd::CommentTool => *tool == Tool::Comment,
            Cmd::DimAligned => *tool == Tool::Dimension(DimKind::Aligned),
            Cmd::DimHorizontal => *tool == Tool::Dimension(DimKind::Horizontal),
            Cmd::DimVertical => *tool == Tool::Dimension(DimKind::Vertical),
            Cmd::LayoutSelect => self.panel_ui.tool == crate::panel_ui::Tool::Select,
            Cmd::LayoutRail => self.panel_ui.tool == crate::panel_ui::Tool::Rail,
            Cmd::LayoutDuct => self.panel_ui.tool == crate::panel_ui::Tool::Duct,
            Cmd::LayoutBusbar => self.panel_ui.tool == crate::panel_ui::Tool::Busbar,
            Cmd::LayoutCutout => self.panel_ui.tool == crate::panel_ui::Tool::Cutout,
            Cmd::LayoutPlatePlane => self.panel_ui.tool == crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Plate),
            Cmd::LayoutPartition => self.panel_ui.tool == crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Partition),
            Cmd::LayoutBarrier => self.panel_ui.tool == crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Barrier),
            Cmd::LayoutSwingFrame => self.panel_ui.tool == crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::SwingFrame),
            Cmd::LayoutRoutingPath => self.panel_ui.tool == crate::panel_ui::Tool::RoutingPath,
            Cmd::LayoutReservation => self.panel_ui.tool == crate::panel_ui::Tool::Reservation,
            Cmd::LayoutRouteByHand => self.panel_ui.tool == crate::panel_ui::Tool::RouteByHand,
            Cmd::LayoutFollowRoute => self.panel_ui.tool == crate::panel_ui::Tool::FollowRoute,
            Cmd::LayoutSlantRoute => self.panel_ui.slanting(),
            Cmd::LayoutAutomaticStretch => self.panel_ui.stretching(),
            Cmd::LayoutPipeRun => self.panel_ui.tool == crate::panel_ui::Tool::PipeRun,
            Cmd::LayoutFront => self.panel_ui.view == View::Front && self.panel_ui.face == openecraft_core::panel::Face::Plate,
            Cmd::LayoutDoor => self.panel_ui.view == View::Front && self.panel_ui.face == openecraft_core::panel::Face::Door && !self.panel_ui.door_inside,
            Cmd::LayoutDoorInside => self.panel_ui.view == View::Front && self.panel_ui.face == openecraft_core::panel::Face::Door && self.panel_ui.door_inside,
            Cmd::Layout3d => self.panel_ui.view == View::ThreeD,
            Cmd::LayoutFloorPlan => self.panel_ui.view == View::Plan,
            Cmd::LayoutDrawWalls => self.panel_ui.tool == crate::panel_ui::Tool::Walls,
            Cmd::LayoutPlotBoundary => self.panel_ui.site && self.panel_ui.site_tool == crate::panel_ui::SiteTool::Boundary,
            Cmd::LayoutReferencePoint => self.panel_ui.site && self.panel_ui.site_tool == crate::panel_ui::SiteTool::Reference,
            Cmd::LayoutMeasure => self.panel_ui.site && self.panel_ui.site_tool == crate::panel_ui::SiteTool::Measure,
            Cmd::LayoutMoveBuildings => self.panel_ui.site && self.panel_ui.site_tool == crate::panel_ui::SiteTool::Move,
            Cmd::LayoutInnerWalls => self.panel_ui.tool == crate::panel_ui::Tool::InnerWalls,
            Cmd::LayoutRoomDoor => self.panel_ui.tool == crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Door),
            Cmd::LayoutRoomWindow => self.panel_ui.tool == crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Window),
            Cmd::LayoutRoomPenetration => self.panel_ui.tool == crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Penetration),
            Cmd::LayoutRoomEntry => self.panel_ui.tool == crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Entry),
            Cmd::LayoutCoversOff => matches!(openecraft_core::panel::fit::covers(&self.session.prj, None), (0, off) if off > 0),
            Cmd::WiringMode => !self.mounting_ui.active,
            Cmd::MountingMode => self.mounting_ui.active,
            Cmd::TabletMode => self.shell.tablet(),
            Cmd::CrossSelect => self.shell.cross_select,
            Cmd::MainWorkingWindow => self.shell.windows.is_main(self.window_in_use()),
            Cmd::ModelViewSection => self.session.prj.pages.get(self.session.page).is_some_and(|pg| matches!(pg.kind, PageKind::Model(_)) && pg.model.section.is_some()),
            Cmd::ModelViewExplode => self.session.prj.pages.get(self.session.page).is_some_and(|pg| matches!(pg.kind, PageKind::Model(_)) && pg.model.explode != 0.0),
            _ => return None,
        };
        Some(on)
    }

    /// The device tag of the selected symbol.
    pub(super) fn selected_tag(&self) -> Option<String> {
        let page = self.session.prj.pages.get(self.session.page)?;
        page.symbols.iter().find(|s| self.editor.selection.contains(&s.id) && !s.tag.is_empty()).map(|s| s.tag.clone())
    }

    /// Draws a function once more as the canvas asks (Place in another representation), through the command
    /// `place_function`, so that its refusals and its plugin apply as on the command line.
    pub(super) fn place_function(&mut self, ctx: &egui::Context, req: crate::editor::PlaceFunction) {
        let Some(page) = self.session.prj.pages.get(req.page).map(openecraft_core::structure::page_full_name) else { return };
        if let Some(user) = self.function_held_by(&req) {
            return self.notify_error(ctx, tr_fmt!("Locked by {} on the project server – read only", user));
        }
        // Where the pointer snapped, also off the grid of 4 mm.
        let args = json!({ "id": req.function, "page": page, "symbol": req.symbol, "x": req.at.x, "y": req.at.y, "rotation": u32::from(req.rot) * 90, "mirror": req.mirror, "exact": true });
        match command_step(&mut self.session, &self.plugins, "place_function", args) {
            Ok(v) => {
                if let Some(id) = v["id"].as_u64() {
                    self.editor.selection = [id].into();
                }
                if let Some(n) = v["wires_cut"].as_u64().filter(|n| *n > 0) {
                    self.notify(ctx, tr_fmt!("The new symbol cuts {} wires", n));
                }
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// The other user of a shared project who holds a page `req` would change beside the one clicked: a function drawn
    /// only in single-line passes to its multi-line symbol, which changes its other symbols too.
    fn function_held_by(&self, req: &crate::editor::PlaceFunction) -> Option<String> {
        use openecraft_core::symbols::Func;
        let prj = &self.session.prj;
        let function = prj.function_id(req.function).ok()?;
        let (_, s) = openecraft_core::properties::find_symbol(prj, function)?;
        let drawn = prj.symbol(&s.sym).is_some_and(|def| s.func(&def) == Func::Overview);
        let placed = prj.symbol(&req.symbol).is_some_and(|symbol| symbol.func == Func::Overview);
        if !drawn || placed || prj.pages[req.page].kind == PageKind::Overview {
            return None;
        }
        (0..prj.pages.len()).filter(|i| prj.pages[*i].symbols.iter().any(|s| s.id == function || s.function == function)).find_map(|i| self.page_holder(i))
    }

    /// The one selected symbol of a function and the symbol that draws it once more:
    /// its single-line or multi-line counterpart, otherwise its own (overview pages).
    pub(super) fn another_representation(&self) -> Option<(u64, &'static str)> {
        let page = self.session.prj.pages.get(self.session.page)?;
        let mut selected = page.symbols.iter().filter(|s| self.editor.selection.contains(&s.id));
        let s = selected.next().filter(|_| self.editor.selection.len() == 1)?;
        let prj = &self.session.prj;
        // The same rule as the operation: a symbol of a device, not of a cable.
        openecraft_core::placement_ops::drawn(prj, s.id).ok()?;
        let own = prj.symbol(&s.sym)?;
        let other = openecraft_core::singleline::single_of(&s.sym).or_else(|| openecraft_core::singleline::multi_of(&s.sym));
        Some((s.id, other.and_then(|k| prj.symbol(k)).map_or(own.key, |d| d.key)))
    }

    /// The user symbol of the project the selection is placed with, if any: its
    /// definition is what the symbol editor edits.
    pub(super) fn selected_symbol(&self) -> Option<String> {
        symlib::selected(&self.session.prj, self.session.page, &self.editor.selection)
    }

    /// Undoes `k` steps and refreshes the analysis: the panes drawn later in this frame
    /// (the circuits of the buildings pane) must not read the netlist of the state
    /// before, whose symbols may be gone; where the analysis is built beside the window
    /// the session shows an empty one meanwhile (`Session::refresh_analysis`). The device
    /// index is built by the next frame: `ui` holds it meanwhile and puts it back at the
    /// end of this one.
    pub(super) fn undo(&mut self, k: usize) {
        self.editor.cancel();
        for _ in 0..k {
            self.session.undo();
        }
        self.session.refresh_analysis(&self.plugins);
    }

    /// Redoes a step, analysed like [`Self::undo`].
    pub(super) fn redo(&mut self) {
        self.editor.cancel();
        self.session.redo();
        self.session.refresh_analysis(&self.plugins);
    }

    /// Runs a command.
    #[allow(clippy::too_many_lines)]
    pub(super) fn run(&mut self, ctx: &egui::Context, cmd: Cmd) {
        if !self.cmd_enabled(cmd) {
            return;
        }
        // The mark goes on the window whose ribbon or keys ran it, also while it is drawn.
        if cmd == Cmd::MainWorkingWindow {
            let id = self.window_in_use();
            self.shell.windows.toggle_main(id);
            return;
        }
        // From a docked pane (a context menu): once the panes are back in the dock.
        if self.in_dock {
            self.deferred.push(super::Deferred::Cmd(cmd));
            return;
        }
        let def = commands::def(cmd);
        if let Some(pane) = def.pane {
            self.backstage = None;
            if matches!(pane, Pane::LayoutSpaces | Pane::LayoutView | Pane::LayoutProperties) && self.workspace.is_workshop() {
                self.set_workspace(Workspace::Panel);
            }
            self.show_pane(pane);
            if cmd == Cmd::ImportInto && self.import_preview.source.is_none() {
                self.io.open(ctx, Purpose::ImportInto);
            }
            return;
        }
        if commands::acts_in_layout_view(cmd) && !self.workspace.is_workshop() {
            if self.pane_shown(Pane::LayoutView) {
                self.show_pane(Pane::LayoutView);
            } else {
                self.set_workspace(Workspace::Panel);
            }
        }
        if def.kind == Kind::Menu {
            // Menus open in the ribbon; from the command search, a key or a key tip
            // their entries open in a small window.
            self.search.menu = Some(cmd);
            return;
        }
        if self.replaces(cmd) {
            self.request_replace(ctx, Replace::Cmd(cmd));
        } else {
            self.exec(ctx, cmd);
        }
    }

    /// Whether `cmd` replaces the project, so `run` asks about unsaved changes first. A
    /// template file is asked about when its Start dialog replaces the project
    /// (`Replace::Template`), once, as a template of the library.
    pub(super) fn replaces(&self, cmd: Cmd) -> bool {
        matches!(cmd, Cmd::NewProject | Cmd::CloseProject | Cmd::OpenDemo | Cmd::Open | Cmd::ImportProject) || (cmd == Cmd::OpenExample && self.pending_example.is_some())
    }

    /// Runs a command without asking (`run` asked before one that replaces the project).
    #[allow(clippy::too_many_lines)]
    pub(super) fn exec(&mut self, ctx: &egui::Context, cmd: Cmd) {
        if self.panel_ui.toggle_view_setting(cmd) {
            return;
        }
        let page = self.session.page;
        match cmd {
            // ------------------------------------------------------------ file
            Cmd::Backstage => self.backstage = if self.backstage.is_some() { None } else { Some(self.file_first_page()) },
            Cmd::NewProject => self.replace_project(self.new_project(), None),
            Cmd::CloseProject => self.close_project(),
            Cmd::ProjectWizard => {
                self.backstage = None;
                self.wizard_ui.open(self.session.prj.grid.profiles.clone());
            }
            Cmd::NewFromTemplateFile => self.io.open(ctx, Purpose::ProjectTemplate),
            Cmd::OpenDemo => self.replace_project(sample::demo_project(), None),
            Cmd::OpenExample => match self.pending_example.take().and_then(|key| sample::example(key).map(|prj| (key, prj))) {
                Some((key, prj)) => {
                    self.replace_project(prj, None);
                    self.example = Some(key);
                }
                // Without a chosen example: the welcome page lists them.
                None => self.show_pane(Pane::Tool(ToolPane::Start)),
            },
            Cmd::Open => {
                self.io.open(ctx, Purpose::Project);
            }
            Cmd::ImportProject => self.io.open(ctx, Purpose::ImportProject),
            Cmd::Save => self.save(ctx, false),
            Cmd::SaveAs => self.save(ctx, true),
            Cmd::SaveAsSplit => self.save_split(ctx),
            Cmd::SaveAsProjectTemplate => self.save_as_template(),
            Cmd::CopyProject => self.copy_project = Some((self.current, files::CopyProject::new(&self.session.prj))),
            Cmd::NewProjectId => self.new_project_id(ctx),
            Cmd::ShareLink => self.copy_share_link(ctx),
            Cmd::KnownComputers => {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique(KNOWN_COMPUTERS), true));
            }
            Cmd::CheckInVault => {
                if let Err(e) = self.check_in_project() {
                    self.notify_error(ctx, tr_fmt!("Saving failed: {}", e));
                }
            }
            Cmd::ImportDrawing => self.io.open(ctx, Purpose::Drawing),
            Cmd::InsertRefDrawing => self.io.open(ctx, Purpose::RefDrawing(crate::io::RefTarget::New(openecraft_core::ref_drawing::Owner::Page(self.session.page)))),
            Cmd::ReloadRefDrawings => self.reload_ref_drawings(ctx, None),
            Cmd::ImportKicadBoard => self.io.open(ctx, Purpose::KicadBoard),
            Cmd::ImportSettings => self.io.open(ctx, Purpose::SettingsScheme),
            Cmd::ImportPlotStyles => self.io.open(ctx, Purpose::PlotStyles),
            Cmd::ExportSettings => {
                let json = openecraft_core::settings_scheme::export(&self.session.prj);
                self.export(ctx, "settings_scheme.json".into(), (tr("Settings scheme (JSON)"), "json"), json);
            }
            Cmd::ImportParts => self.io.open(ctx, Purpose::Parts),
            Cmd::ImportMacros => self.io.open(ctx, Purpose::Macros),
            Cmd::ImportSymbols => self.io.open(ctx, Purpose::Symbols),
            Cmd::ImportPageTemplates => self.io.open(ctx, Purpose::PageTemplates),
            Cmd::PrintAll | Cmd::PrintPage => {
                if !self.may_export(ctx) {
                    return;
                }
                let sel: Vec<usize> = if cmd == Cmd::PrintAll { (0..self.session.prj.pages.len()).collect() } else { vec![page] };
                self.session.analysis_now(&self.plugins);
                let (prj, an) = (&self.session.prj, &self.session.analysis);
                let svg = |i: usize| drawings_read(|| (openecraft_core::svg::page_svg_with(prj, an, i), openecraft_core::frame::of_page(prj, i).size()));
                let pdf = || drawings_read(|| openecraft_pdf::pdf::document_pages_with(prj, an, &sel, Default::default()).into_bytes());
                let html = || drawings_read(|| openecraft_core::svg::print_document_pages(prj, an, &sel, Default::default()));
                let current = sel.iter().position(|&i| i == page).unwrap_or(0);
                let title = if prj.info.name.is_empty() { "OpenECraft".to_string() } else { prj.info.name.clone() };
                let job = openecraft_ui::io::PrintJob { title, pages: sel.clone(), current, svg: &svg, pdf: &pdf, html: &html };
                if let Err(e) = self.io.print(ctx, &job) {
                    self.notify_error(ctx, tr_fmt!("Printing failed: {}", e));
                }
            }
            Cmd::ProjectProperties => self.show_project = true,
            Cmd::ProjectMaintenance => self.open_maintenance(),
            Cmd::Settings => self.settings.open(),
            Cmd::PartsFolders => self.settings.open_at(settings_ui::Node::PartsFolders),
            Cmd::SyncLibrary => self.start_library_sync(ctx, false),
            Cmd::CheckLibraryFiles => self.check_library_files(ctx),
            Cmd::Tutorial => self.help_chapter(1),
            Cmd::About => self.help_about(),
            Cmd::VersionHistory => self.help_version(None),
            Cmd::Legal => self.help_legal(),
            Cmd::ReportBug => self.report_bug(),
            Cmd::CheckForUpdates => self.check_for_updates(ctx),
            Cmd::InstallUpdate => self.restart_to_update(ctx),
            Cmd::DownloadUpdate => self.download_update(ctx),
            Cmd::SkipUpdate => self.skip_update(ctx),
            Cmd::PostponeUpdate => self.postpone_update(ctx),
            Cmd::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            // ------------------------------------------------------------ home
            Cmd::Cut if self.active_doc == Pane::LayoutView => self.cut_in_layout(ctx),
            Cmd::Copy if self.active_doc == Pane::LayoutView => self.panel_ui.copy_selection(ctx, &self.session.prj),
            Cmd::Paste if self.active_doc == Pane::LayoutView => self.panel_ui.paste(),
            Cmd::Cut | Cmd::Copy => {
                let items = self.editor.items(&self.session.prj, page);
                let clip = if cmd == Cmd::Cut { ops::cut_with_data(&self.session.prj, page, &items) } else { ops::copy_with_data(&self.session.prj, page, &items) };
                let text = clip.to_text();
                ctx.copy_text(text.clone());
                self.editor.copied(clip, text, self.session.prj.pages[page].id);
                if cmd == Cmd::Cut {
                    self.delete_items(page, &items, "cut");
                }
            }
            Cmd::Paste => {
                if let Some(clip) = self.editor.clip.clone() {
                    let text = self.editor.clip_text.clone();
                    let at = self.editor.paste_at(&self.session.prj, page, &clip, &text);
                    self.editor.selection = self.paste_items(page, &clip, at);
                    self.editor.set_tool(Tool::Select);
                    let n = self.editor.selection.len();
                    self.notify(ctx, super::counted(n, tr("1 object pasted"), tr_fmt!("{} objects pasted", n)));
                }
            }
            Cmd::MultipleCopy => self.arrange_ui.show_copy = true,
            Cmd::AddPluginSymbols => match super::plugins_ui::add_plugin_symbols(&mut self.session, &self.plugins) {
                Ok(n) => self.notify(ctx, super::counted(n, tr("1 symbol of the plugins added to the project library"), tr_fmt!("{} symbols of the plugins added to the project library", n))),
                Err(e) => self.notify_error(ctx, e),
            },
            Cmd::MoveBy => self.arrange_ui.show_move = true,
            Cmd::AlignCoreLabels => self.start_core_label_alignment(),
            Cmd::NewSchematicPage => self.add_page(PageKind::Schematic),
            Cmd::NewSubPage => match step(&mut self.session, "add_subpage", |prj| Ok(ops::add_subpage(prj, page))) {
                Ok(at) => self.goto_page(at, 0),
                Err(e) => self.notify_error(ctx, e),
            },
            Cmd::NewDocumentPage => {
                self.pages_ui.replace_document = None;
                self.io.open(ctx, Purpose::Document);
            }
            Cmd::NewSection => self.new_section(ctx),
            Cmd::NewTerminalStrip => self.eng.new_strip = Some(openecraft_core::ops::next_strip_tag(&self.session.prj)),
            Cmd::RenumberPages => self.numbering_ui.show_pages = true,
            Cmd::DuplicatePage => self.duplicate_pages(ctx),
            Cmd::CopyPages => self.copy_pages(ctx),
            Cmd::PastePages => self.paste_pages(ctx),
            Cmd::SortPages => {
                let id = self.session.prj.pages[page].id;
                // A step on the pages by their place, as the command `sort_pages` does it: also for pages whose names or
                // ids repeat, which the command cannot address.
                match step(&mut self.session, "sort_pages", |prj| Ok(openecraft_core::page_tree::sort_pages(prj))) {
                    Ok(true) => {
                        self.session.page = self.session.prj.pages.iter().position(|p| p.id == id).unwrap_or(0);
                        self.notify(ctx, tr("Pages sorted by designation"));
                    }
                    Ok(false) => self.notify(ctx, tr("The pages are already in the order of their designation")),
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Cmd::MovePageUp | Cmd::MovePageDown => {
                let to = if cmd == Cmd::MovePageUp { page - 1 } else { page + 1 };
                match step(&mut self.session, "move_page", |prj| Ok(ops::move_page(prj, page, to))) {
                    Ok(at) => self.session.page = at,
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            // A page with contents is deleted after the confirmation (`delete_page_window`).
            Cmd::DeletePage => match self.session.page_items(page) {
                0 => self.delete_page(ctx, page),
                items => self.confirm_delete_page = Some((self.session.prj.pages[page].id, items)),
            },
            Cmd::SavePageAsTemplate => self.open_save_template(),
            Cmd::Undo => self.undo(1),
            Cmd::Redo => self.redo(),
            Cmd::UndoRest => {
                self.editor.cancel();
                self.session.undo_rest();
                self.session.refresh_analysis(&self.plugins);
            }
            Cmd::Delete if self.active_doc == Pane::LightingView => {
                if let Some(e) = self.lighting.delete_picked(&mut self.session, &self.plugins) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::Delete => {
                let items = self.editor.items(&self.session.prj, page);
                self.delete_items(page, &items, "delete");
            }
            Cmd::DeleteCompletely => self.delete_completely(ctx),
            Cmd::Rotate => {
                if matches!(self.editor.tool, Tool::Place(_)) {
                    self.editor.place_rot = (self.editor.place_rot + 1) % 4;
                } else if matches!(self.editor.tool, Tool::Junction(_)) {
                    self.editor.symbol_proto.turn();
                } else {
                    let items = self.editor.items(&self.session.prj, page);
                    if let Err(e) = step(&mut self.session, "rotate", |prj| {
                        routing::rotate(prj, page, &items);
                        Ok(())
                    }) {
                        self.notify_error(ctx, e);
                    }
                }
            }
            Cmd::Mirror => {
                if matches!(self.editor.tool, Tool::Place(_)) {
                    self.editor.place_mirror = !self.editor.place_mirror;
                } else {
                    let items = self.editor.items(&self.session.prj, page);
                    if let Err(e) = step(&mut self.session, "mirror", |prj| {
                        routing::mirror(prj, page, &items);
                        Ok(())
                    }) {
                        self.notify_error(ctx, e);
                    }
                }
            }
            Cmd::BringToFront | Cmd::SendToBack => {
                let (front, name) = if cmd == Cmd::BringToFront { (true, "bring_to_front") } else { (false, "send_to_back") };
                let sel = self.editor.selection.clone();
                if let Err(e) = step(&mut self.session, name, |prj| {
                    ops::restack(&mut prj.pages[page], &sel, front);
                    Ok(())
                }) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::Find => {
                self.find_ui.open = true;
                // Also a Find pane hidden to an edge or in a tab behind another.
                self.show_pane(Pane::Tool(ToolPane::Find));
            }
            Cmd::CommandSearch => self.search.open(),
            Cmd::CommandLine => self.search.line_focus = true,
            Cmd::SelectAll if self.editor.text_mode => self.editor.select_all_texts(),
            Cmd::SelectAll => {
                let pg = &self.session.prj.pages[page];
                self.editor.selection = ops::all_ids(pg).into_iter().filter(|id| graphics::item_layer(pg, *id).is_none_or(|l| !graphics::locked(&self.session.prj, l))).collect();
            }
            Cmd::SelectTool => self.set_tool(Tool::Select),
            // ------------------------------------------------------------ insert
            Cmd::PathFunctionText => {
                self.set_tool(Tool::Text);
                self.editor.text_proto = Some(TextItem { text: "Function text".into(), path_function: true, ..Default::default() });
            }
            Cmd::WireTool => self.set_tool(Tool::Wire),
            Cmd::TextTool => self.set_tool(Tool::Text),
            Cmd::ConnDefTool => self.set_tool(Tool::ConnDef),
            Cmd::CableDefTool => self.set_tool(Tool::CableDef),
            Cmd::StructureBoxTool => self.set_tool(Tool::StructureBox),
            Cmd::RegionTool => self.set_tool(Tool::Region),
            Cmd::JunctionTool => self.set_tool(Tool::Junction(JunctionKind::Tee)),
            Cmd::CornerTool => self.set_tool(Tool::Junction(JunctionKind::Corner)),
            Cmd::CrossingTool => self.set_tool(Tool::Junction(JunctionKind::Crossing)),
            Cmd::BridgeTool => self.set_tool(Tool::Junction(JunctionKind::Bridge)),
            Cmd::InterruptionPoint => self.set_tool(Tool::Place("intr")),
            Cmd::PotentialPoint => self.set_tool(Tool::Place("pot")),
            Cmd::DeviceBoxTool => self.set_tool(Tool::DeviceBox),
            Cmd::DeviceConnectionTool => self.set_tool(Tool::Place(openecraft_core::symbols::DEVICE_POINT)),
            Cmd::InsertMacro => self.show_pane(Pane::Tool(ToolPane::Macros)),
            Cmd::SaveSelectionAsMacro => self.save_as_macro(false),
            Cmd::SavePageAsMacro => self.save_as_macro(true),
            Cmd::LineTool => self.set_tool(Tool::Line),
            Cmd::RectTool => self.set_tool(Tool::Rect),
            Cmd::CircleTool => self.set_tool(Tool::Circle),
            Cmd::EllipseTool => self.set_tool(Tool::Ellipse),
            Cmd::ArcTool => self.set_tool(Tool::Arc),
            Cmd::SectorTool => self.set_tool(Tool::Sector),
            Cmd::SplineTool => self.set_tool(Tool::Spline),
            Cmd::PolylineTool => self.set_tool(Tool::Polyline),
            Cmd::PolygonTool => self.set_tool(Tool::Polygon),
            Cmd::InsertImage => self.io.open(ctx, Purpose::Image),
            Cmd::DimAligned => self.set_tool(Tool::Dimension(DimKind::Aligned)),
            Cmd::DimHorizontal => self.set_tool(Tool::Dimension(DimKind::Horizontal)),
            Cmd::DimVertical => self.set_tool(Tool::Dimension(DimKind::Vertical)),
            Cmd::CommentTool => self.set_tool(Tool::Comment),
            // ------------------------------------------------------------ edit
            Cmd::AutoConnect => self.editor.autoconnect = !self.editor.autoconnect,
            Cmd::SnapEndpoint => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Endpoint),
            Cmd::SnapMidpoint => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Midpoint),
            Cmd::SnapIntersection => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Intersection),
            Cmd::SnapPerpendicular => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Perpendicular),
            Cmd::SnapTangent => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Tangent),
            Cmd::SnapCentre => self.editor.snap_kinds = self.editor.snap_kinds.toggled(SnapKind::Centre),
            Cmd::EnterCoordinates => self.editor.coords.open_entry(),
            Cmd::SetBasePoint => self.editor.coords.picking_base = !self.editor.coords.picking_base,
            Cmd::ResetBasePoint => {
                self.editor.coords.base = None;
                self.editor.coords.picking_base = false;
            }
            Cmd::GridUnits => self.editor.coords.grid_units = !self.editor.coords.grid_units,
            Cmd::KeyboardCursor => self.editor.key_cursor.toggle(),
            Cmd::TextMode if self.active_doc == Pane::LayoutView => {
                let on = !self.panel_ui.text_mode();
                if !self.panel_ui.set_text_mode(&self.session.prj, on) {
                    self.notify(ctx, tr("Text mode works in the front view of an enclosure and in the floor plan of a room"));
                }
            }
            Cmd::TextMode => {
                self.editor.set_text_mode(!self.editor.text_mode);
            }
            Cmd::KeepConnections => self.editor.keep_connections = !self.editor.keep_connections,
            Cmd::Route => {
                self.editor.autoroute = !self.editor.autoroute;
                self.editor.cancel();
            }
            Cmd::AutoConnectSelection => {
                let ids = self.editor.selection.clone();
                match step(&mut self.session, "autoconnect", |prj| Ok(routing::apply_autoconnect(prj, page, &ids))) {
                    Ok(n) => {
                        self.notify(ctx, super::counted(n, tr("1 connection drawn automatically"), tr_fmt!("{} connections drawn automatically", n)));
                    }
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Cmd::JoinCollinear => {
                let symbols = self.session.prj.symbol_table();
                match step(&mut self.session, "join_collinear", |prj| Ok(routing::merge_collinear(&symbols, &mut prj.pages[page]))) {
                    Ok(n) => {
                        self.editor.selection.clear();
                        self.notify(ctx, tr_fmt!("{} wire pieces joined", n));
                    }
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Cmd::ApplyConnDefs => match step(&mut self.session, "apply_connection_definitions", |prj| Ok(conndef::apply_all(prj))) {
                Ok(n) => self.notify(ctx, tr_fmt!("{} wires changed", n)),
                Err(e) => self.notify_error(ctx, e),
            },
            Cmd::ExchangeConnectionEnds => {
                if let Some([from, to]) = self.selected_connection() {
                    match command_step(&mut self.session, &self.plugins, "exchange_connection_ends", json!({ "from": from, "to": to })) {
                        Ok(v) => {
                            let end = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                            self.notify(ctx, tr_fmt!("The connection runs from {} to {} now", end("source"), end("target")));
                        }
                        Err(e) => self.notify_error(ctx, e),
                    }
                }
            }
            Cmd::Properties => self.open_properties(ctx),
            Cmd::EditFormat => self.open_format_any(),
            Cmd::RenameCable => {
                if let Some(id) = self.selected_cable() { self.open_cable_rename(id); }
            }
            Cmd::RenameDevice => {
                if let Some(tag) = self.selected_tag() {
                    self.rename_device = Some((tag.clone(), tag));
                }
            }
            // On a device with a main part the selection replaces it; the dialog can add the part instead.
            Cmd::PartSelection => {
                if let Some(tag) = self.selected_tag() {
                    match openecraft_core::parts::main_part(&self.session.prj, Some(&self.parts_db), &tag) {
                        Some(main) => self.parts_ui.replace_for(&tag, main),
                        None => self.parts_ui.select_for(&tag),
                    }
                }
            }
            Cmd::EditSymbol => {
                if let Some(key) = self.selected_symbol() {
                    self.edit_symbol(key);
                }
            }
            Cmd::ReplaceSymbol => self.open_replace_symbol(ctx),
            Cmd::PlaceInAnotherRepresentation => {
                if let Some((id, key)) = self.another_representation() {
                    self.set_tool(Tool::Place(key));
                    self.editor.place_function = Some(id);
                }
            }
            Cmd::CopySymbolToProject => self.copy_symbol_to_project(ctx),
            Cmd::ShowInLayout | Cmd::ShowIn3d => {
                if self.page_pick().is_empty() {
                    if let Some(tag) = self.selected_tag() {
                        self.focus_device(&tag, cmd == Cmd::ShowIn3d);
                    }
                } else {
                    self.show_selection_in_layout(cmd == Cmd::ShowIn3d);
                }
            }
            Cmd::ShowInSchematic => self.show_selection_in_schematic(ctx),
            Cmd::CrossSelect => {
                self.shell.cross_select = !self.shell.cross_select;
                self.notify(ctx, if self.shell.cross_select { tr("Cross-select mode on: the schematic and the panel layout select the same") } else { tr("Cross-select mode off") });
            }
            // ------------------------------------------------------------ view
            Cmd::FitPage => self.editor.fit_pending = true,
            Cmd::ZoomActual => self.editor.zoom_center(crate::editor::ZOOM_ACTUAL / self.editor.zoom),
            Cmd::ZoomIn => self.editor.zoom_center(1.25),
            Cmd::ZoomOut => self.editor.zoom_center(0.8),
            Cmd::ViewBack | Cmd::ViewForward => self.step_view(cmd == Cmd::ViewForward),
            Cmd::PreviousPage => self.turn_page(page - 1, 0),
            Cmd::NextPage => self.turn_page(page + 1, 0),
            Cmd::NextPane | Cmd::PreviousPane => self.cycle_pane(cmd == Cmd::NextPane),
            Cmd::NextOpenPane | Cmd::PreviousOpenPane => self.cycle_open_panes(cmd == Cmd::NextOpenPane),
            Cmd::NextTab | Cmd::PreviousTab => self.switch_tab(cmd == Cmd::NextTab),
            Cmd::HidePane => {
                if let Some(p) = self.hide_target() {
                    self.hide_pane(p);
                }
            }
            Cmd::DockPane => {
                if let Some(p) = self.dock_target() {
                    self.dock_hidden(p);
                }
            }
            Cmd::NextPageTab | Cmd::PreviousPageTab => self.cycle_page_tab(cmd == Cmd::NextPageTab),
            Cmd::ClosePageTab => {
                if let Some(id) = self.session.prj.pages.get(page).map(|p| p.id) {
                    self.close_page_tab(id);
                }
            }
            Cmd::FreezePage => self.toggle_freeze(),
            Cmd::Grid => self.editor.show_grid = !self.editor.show_grid,
            Cmd::ConnectionPoints => self.editor.show_pins = !self.editor.show_pins,
            Cmd::RevisionMarks => self.editor.show_revision_marks = !self.editor.show_revision_marks,
            Cmd::MacroBoxes => self.editor.show_macro_boxes = !self.editor.show_macro_boxes,
            Cmd::SwitchedOffOptions => self.shell.hide_switched_off = !self.shell.hide_switched_off,
            Cmd::WireColours => {
                let args = json!({ "enabled": !self.session.prj.wire_colors });
                if let Err(e) = command_step(&mut self.session, &self.plugins, "set_wire_colors", args) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::HighlightDevice => self.shell.highlight_device = !self.shell.highlight_device,
            Cmd::WorkspaceSchematic => self.set_workspace(Workspace::Schematic),
            Cmd::WorkspacePanel => self.set_workspace(Workspace::Panel),
            Cmd::WorkspaceWiring => self.set_workspace(Workspace::Wiring),
            Cmd::WorkspaceMounting => self.set_workspace(Workspace::Mounting),
            Cmd::WorkspaceReview => self.set_workspace(Workspace::Review),
            Cmd::WorkspacePreplanning => self.set_workspace(Workspace::Preplanning),
            Cmd::WorkspaceSimulation => self.set_workspace(Workspace::Simulation),
            Cmd::WorkspaceLighting => self.set_workspace(Workspace::Lighting),
            Cmd::SaveWorkspace => {
                self.layout_name = Some(String::new());
                self.layout_description.clear();
            }
            Cmd::ManageWorkspaces => self.manage_layouts(),
            Cmd::ImportWorkspaces => self.io.open(ctx, Purpose::Workspaces),
            Cmd::ExportWorkspaces => self.export_layouts(ctx, &[]),
            Cmd::ResetLayout => self.reset_layout(),
            Cmd::View3dInWindow => {
                if self.workspace.is_workshop() {
                    self.set_workspace(Workspace::Panel);
                }
                self.panel_ui.view = crate::panel_ui::View::ThreeD;
                self.open_in_window(Pane::LayoutView);
            }
            Cmd::PaneInWindow => {
                if let Some(p) = self.pane_for_window() {
                    self.open_in_window(p);
                }
            }
            Cmd::PageInWindow => self.open_in_window(Pane::Page),
            Cmd::OpenInNewWindow => self.project_in_new_window(ctx, true),
            Cmd::NewInNewWindow => self.project_in_new_window(ctx, false),
            Cmd::PageToMainWindow => {
                self.shell.windows.back(&mut self.dock, Pane::Page);
                self.show_pane(Pane::Page);
            }
            Cmd::PageBeside3d => {
                if self.workspace.is_workshop() {
                    self.set_workspace(Workspace::Panel);
                }
                self.panel_ui.view = crate::panel_ui::View::ThreeD;
                self.floating.retain(|p| !matches!(p, Pane::Page | Pane::LayoutView));
                self.shell.windows.back(&mut self.dock, Pane::LayoutView);
                crate::dock::side_by_side(&mut self.dock, Pane::Page, Pane::LayoutView);
                self.active_doc = Pane::Page;
            }
            Cmd::SecondPageRight => self.second_page_command(crate::page_views::Place::Right),
            Cmd::SecondPageBelow => self.second_page_command(crate::page_views::Place::Below),
            Cmd::SecondPageInWindow => self.second_page_command(crate::page_views::Place::Window),
            Cmd::GatherWindows => self.gather_windows(ctx),
            Cmd::FullScreen => self.toggle_full_screen(ctx),
            Cmd::MinimizeRibbon => self.shell.ribbon_minimized = !self.shell.ribbon_minimized,
            // ------------------------------------------------------------ engineering
            Cmd::DeviceNumbering => self.open_device_numbering(),
            Cmd::DeviceTags => self.settings.open_at(settings_ui::Node::DeviceTags),
            Cmd::WireNumbering => self.settings.open_at(settings_ui::Node::WireNumbering),
            Cmd::UpdateReportBlocks => self.generate_report_blocks(ctx),
            Cmd::CheckSettings => self.settings.open_at(settings_ui::Node::Checks),
            // Also after a cancelled check (the status bar and the Messages pane offer it then).
            Cmd::CheckAgain => self.session.plugins_changed(),
            Cmd::CrossReferences => self.settings.open_at(settings_ui::Node::CrossReferences),
            Cmd::WireCrossings => self.settings.open_at(settings_ui::Node::Wires),
            Cmd::Marking => self.settings.open_at(settings_ui::Node::Marking),
            Cmd::Shortcuts => self.settings.open_at(settings_ui::Node::Shortcuts),
            Cmd::CustomizeRibbon => self.settings.open_at(settings_ui::Node::Ribbon),
            // ------------------------------------------------------------ layout space
            Cmd::NewEnclosure => {
                self.set_workspace(Workspace::Panel);
                self.panel_ui.new_enclosure_dialog(&self.session.prj, &self.parts_db);
            }
            Cmd::LayoutFloorPlan => self.panel_ui.floor_plan(),
            Cmd::LayoutDrawWalls => self.panel_ui.choose_tool(crate::panel_ui::Tool::Walls),
            Cmd::LayoutPlotBoundary | Cmd::LayoutReferencePoint | Cmd::LayoutMeasure | Cmd::LayoutMoveBuildings => {
                self.set_workspace(Workspace::Panel);
                let tool = match cmd {
                    Cmd::LayoutPlotBoundary => crate::panel_ui::SiteTool::Boundary,
                    Cmd::LayoutReferencePoint => crate::panel_ui::SiteTool::Reference,
                    Cmd::LayoutMoveBuildings => crate::panel_ui::SiteTool::Move,
                    _ => crate::panel_ui::SiteTool::Measure,
                };
                self.panel_ui.choose_site_tool(tool);
            }
            Cmd::LayoutInnerWalls => self.panel_ui.choose_tool(crate::panel_ui::Tool::InnerWalls),
            Cmd::LayoutRoomDoor => self.panel_ui.choose_tool(crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Door)),
            Cmd::LayoutRoomWindow => self.panel_ui.choose_tool(crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Window)),
            Cmd::LayoutRoomPenetration => self.panel_ui.choose_tool(crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Penetration)),
            Cmd::LayoutRoomEntry => self.panel_ui.choose_tool(crate::panel_ui::Tool::Opening(openecraft_core::panel::Opening::Entry)),
            Cmd::NewRoom => {
                self.set_workspace(Workspace::Panel);
                let panel_ui = &self.panel_ui;
                match step(&mut self.session, "add_room", |prj| panel_ui.add_new_room(prj)) {
                    Ok(ri) => self.panel_ui.room_added(&self.session.prj, ri),
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Cmd::LayoutSelect => self.panel_ui.choose_tool(crate::panel_ui::Tool::Select),
            Cmd::LayoutRail => self.panel_ui.choose_tool(crate::panel_ui::Tool::Rail),
            Cmd::LayoutDuct => self.panel_ui.choose_tool(crate::panel_ui::Tool::Duct),
            Cmd::LayoutBusbar => self.panel_ui.choose_tool(crate::panel_ui::Tool::Busbar),
            Cmd::LayoutCutout => self.panel_ui.choose_tool(crate::panel_ui::Tool::Cutout),
            Cmd::LayoutPlatePlane => self.panel_ui.choose_tool(crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Plate)),
            Cmd::LayoutPartition => self.panel_ui.choose_tool(crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Partition)),
            Cmd::LayoutBarrier => self.panel_ui.choose_tool(crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::Barrier)),
            Cmd::LayoutSwingFrame => self.panel_ui.choose_tool(crate::panel_ui::Tool::Plane(openecraft_core::panel::PlaneKind::SwingFrame)),
            Cmd::LayoutRoutingPath => self.panel_ui.choose_tool(crate::panel_ui::Tool::RoutingPath),
            Cmd::LayoutReservation => self.panel_ui.choose_tool(crate::panel_ui::Tool::Reservation),
            Cmd::LayoutRouteByHand => self.panel_ui.choose_tool(crate::panel_ui::Tool::RouteByHand),
            Cmd::LayoutFollowRoute => self.panel_ui.choose_tool(crate::panel_ui::Tool::FollowRoute),
            Cmd::LayoutSlantRoute => self.panel_ui.slant_route(),
            Cmd::LayoutAutomaticStretch => self.panel_ui.automatic_stretch(),
            Cmd::LayoutRouteAutomatically => self.panel_ui.route_automatically(),
            Cmd::LayoutPipeRun => self.panel_ui.choose_tool(crate::panel_ui::Tool::PipeRun),
            Cmd::LayoutFront => self.panel_ui.front_face(openecraft_core::panel::Face::Plate, false),
            Cmd::LayoutDoor => self.panel_ui.front_face(openecraft_core::panel::Face::Door, false),
            Cmd::LayoutDoorInside => self.panel_ui.front_face(openecraft_core::panel::Face::Door, true),
            Cmd::Layout3d => {
                use crate::panel_ui::View;
                self.panel_ui.view = if self.panel_ui.view == View::ThreeD { View::Front } else { View::ThreeD };
            }
            Cmd::LayoutCoversOff => {
                // All off while one is fitted, otherwise all fitted again.
                let (on, _) = openecraft_core::panel::fit::covers(&self.session.prj, None);
                match command_step(&mut self.session, &self.plugins, "set_covers", json!({ "cover": on == 0 })) {
                    Ok(answer) => {
                        let n = answer["changed"].as_u64().unwrap_or_default();
                        self.notify(ctx, if on == 0 { tr_fmt!("{} plastic covers fitted", n) } else { tr_fmt!("{} plastic covers taken off", n) });
                    }
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Cmd::LayoutFit => self.panel_ui.fit(),
            Cmd::LayoutReports => {
                self.report_kind = ReportKind::PanelWiring.into();
                self.show_pane(Pane::Tool(ToolPane::Reports));
            }
            Cmd::LayoutMountingPage | Cmd::LayoutDrillingPage | Cmd::LayoutModelViewPage => {
                if let Some(e) = self.session.prj.layout.enclosures.get(self.panel_ui.enclosure) {
                    let id = e.id;
                    self.add_page(match cmd {
                        Cmd::LayoutMountingPage => PageKind::Mounting(id),
                        Cmd::LayoutDrillingPage => PageKind::Drilling(id),
                        _ => PageKind::Model(id),
                    });
                    self.set_workspace(Workspace::Schematic);
                }
            }
            Cmd::ModelViewSection | Cmd::ModelViewExplode => {
                let enc = self.session.prj.pages.get(page).and_then(|pg| match pg.kind {
                    PageKind::Model(id) => self.session.prj.layout.enclosures.iter().find(|e| e.id == id).cloned(),
                    _ => None,
                });
                match enc {
                    Some(e) => {
                        let changed = step(&mut self.session, "set_model_view", |prj| {
                            let view = &mut prj.pages[page].model;
                            if cmd == Cmd::ModelViewSection {
                                // Cut through the middle and look at the inside from the right.
                                view.section = if view.section.is_some() { None } else { Some(SectionPlane::through_middle(Axis3::X, &e)) };
                            } else {
                                view.explode = if view.explode == 0.0 { 0.5 } else { 0.0 };
                                view.explode_axis = Axis3::Z;
                            }
                            Ok(())
                        });
                        if let Err(e) = changed {
                            self.notify_error(ctx, e);
                        }
                    }
                    None => self.notify(ctx, tr("Open a model view page first")),
                }
            }
            // ------------------------------------------------------------ wiring
            Cmd::WiringMode => {
                self.mounting_ui.active = false;
                if self.workspace == Workspace::Mounting {
                    self.set_workspace(Workspace::Wiring);
                }
            }
            Cmd::MountingMode => {
                self.mounting_ui.active = true;
                if self.workspace == Workspace::Wiring {
                    self.set_workspace(Workspace::Mounting);
                }
            }
            Cmd::WiringExport => {
                if self.mounting_ui.active {
                    self.mounting_ui.export = true;
                } else {
                    self.wiring_ui.export = true;
                }
            }
            Cmd::TabletMode => {
                let on = !self.shell.tablet();
                self.shell.set_tablet(on);
            }
            // ------------------------------------------------------------ simulation
            Cmd::SimulationRun => self.simulation_toggle(),
            Cmd::SimulationPause => self.simulation.sim.paused = !self.simulation.sim.paused,
            Cmd::SimulationStep => self.simulation.sim.step(),
            // ------------------------------------------------------------ lighting
            Cmd::LightingCalculate => self.lighting.toggle_calculation(),
            Cmd::LightingFit => self.lighting.view.fit_pending = true,
            Cmd::LightingArrange => {
                self.show_pane(Pane::Tool(ToolPane::Lighting));
                if let Some(e) = self.lighting.arrange(&mut self.session, &self.plugins) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::LightingTaskArea => {
                self.show_pane(Pane::Tool(ToolPane::Lighting));
                if let Some(e) = self.lighting.add_task_area(&mut self.session, &self.plugins) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::LightingObserver => {
                self.show_pane(Pane::Tool(ToolPane::Lighting));
                if let Some(e) = self.lighting.add_observer(&mut self.session, &self.plugins) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::LightingEscapeRoute => {
                self.show_pane(Pane::Tool(ToolPane::Lighting));
                if let Some(e) = self.lighting.add_escape_route(&mut self.session, &self.plugins) {
                    self.notify_error(ctx, e);
                }
            }
            Cmd::LightingEmergency => self.lighting.toggle_scene(SceneKind::Emergency),
            Cmd::LightingDaylight => self.lighting.toggle_scene(SceneKind::Daylight),
            Cmd::LightingWithDaylight => self.lighting.toggle_scene(SceneKind::WithDaylight),
            Cmd::LightingMoment => self.lighting.toggle_scene(SceneKind::Moment),
            Cmd::LightingAutonomy => self.lighting.toggle_scene(SceneKind::Autonomy),
            Cmd::LightingSunHours => self.lighting.toggle_scene(SceneKind::SunHours),
            Cmd::Lighting3d => self.lighting.view.set_space(!self.lighting.view.space),
            Cmd::LightingColours => self.lighting.view.show.colours = !self.lighting.view.show.colours,
            Cmd::LightingIsolines => self.lighting.view.show.isolines = !self.lighting.view.show.isolines,
            Cmd::LightingValues => self.lighting.view.show.values = !self.lighting.view.show.values,
            Cmd::LightingGlare => self.lighting.view.show.glare = !self.lighting.view.show.glare,
            Cmd::SimulationReset => {
                let paused = self.simulation.sim.paused;
                self.simulation_start();
                self.simulation.sim.paused = paused;
            }
            _ => {}
        }
    }

    /// Deletes the items of page `page` as one undo step of typed ops (undo brings back the
    /// same objects under their ids), and clears the selection.
    fn delete_items(&mut self, page: usize, items: &std::collections::BTreeSet<u64>, command: &str) {
        if let Some(ops) = ops::delete_ops(&self.session.prj, page, items) {
            // The ops were made from this very project: they fit, only a protected object refuses them (shown once).
            if let Err(e) = self.session.edit_ops(openecraft_core::engine::Origin::Editor, command, ops) {
                self.session.refused.push(e.to_string());
            }
        }
        self.editor.selection.clear();
    }

    /// Pastes `clip` into page `page` as one undo step of typed ops; the ids of the new items.
    fn paste_items(&mut self, page: usize, clip: &ops::Clip, at: openecraft_core::geom::P) -> std::collections::BTreeSet<u64> {
        let Some((ids, ops)) = ops::paste_ops(&self.session.prj, page, clip, at) else { return Default::default() };
        // A protected page refuses the paste (shown once): nothing new to select then.
        if let Err(e) = self.session.edit_ops(openecraft_core::engine::Origin::Editor, "paste", ops) {
            self.session.refused.push(e.to_string());
            return Default::default();
        }
        ids
    }

    /// Deletes page `page` as the step `delete_page`, the page addressed by its place (undo brings it back).
    pub(super) fn delete_page(&mut self, ctx: &egui::Context, page: usize) {
        match step(&mut self.session, "delete_page", |prj| ops::delete_page(prj, page).map_err(|e| tr(e).to_string())) {
            Ok(_) => {
                self.session.page = page.min(self.session.prj.pages.len().saturating_sub(1));
                self.editor.selection.clear();
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// What a click in a menu of the layout space changes, written as one undo step named after its command.
    pub(super) fn layout_menu_write(&mut self, ctx: &egui::Context, write: Option<crate::panel_ui::MenuWrite>) {
        let Some(write) = write else { return };
        let db = &self.parts_db;
        match step(&mut self.session, write.command(), |prj| write.write(prj, db)) {
            Ok(added) => self.panel_ui.menu_written(&self.session.prj, write, added),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Cuts the items selected in the panel layout as one undo step; copied as by Copy.
    fn cut_in_layout(&mut self, ctx: &egui::Context) {
        let panel_ui = &self.panel_ui;
        match step(&mut self.session, "cut", |prj| Ok(panel_ui.cut_items(prj))) {
            Ok(Some(cut)) => self.panel_ui.cut_done(ctx, cut),
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Sets a tool of the page editor and brings the page to the front.
    pub(super) fn set_tool(&mut self, tool: Tool) {
        let symbol_tool = matches!(tool, Tool::Junction(_));
        self.editor.set_tool(tool);
        if self.pane_shown(Pane::Page) || self.workspace.is_workshop() {
            self.show_pane(Pane::Page);
        } else {
            self.set_workspace(Workspace::Schematic);
        }
        if symbol_tool {
            self.show_symbol_tool_properties();
        }
        self.backstage = None;
    }

    /// The menu of a menu command (ribbon, context menus).
    #[allow(clippy::too_many_lines)]
    pub(super) fn cmd_menu(&mut self, ui: &mut egui::Ui, cmd: Cmd) {
        let ctx = ui.ctx().clone();
        let page = self.session.page;
        if commands::changes_page(cmd) && !self.page_editable() {
            ui.weak(tr("The page is read only"));
            return;
        }
        match cmd {
            Cmd::SimulationSpeed => self.simulation_speed_menu(ui),
            Cmd::LightingLevel => super::lighting_ui::lighting_level_menu(&self.session.prj, &mut self.lighting.view, ui),
            Cmd::LightingFurniture => {
                if let Some(e) = super::lighting_ui::lighting_furniture_menu(&mut self.session, &self.plugins, &mut self.lighting, ui) {
                    self.notify_error(&ctx, e);
                }
            }
            Cmd::LightingMomentSet => {
                if let Some(e) = super::lighting_ui::lighting_moment_menu(&mut self.session, &self.plugins, &mut self.lighting, ui) {
                    self.notify_error(&ctx, e);
                }
            }
            Cmd::LightingBlinds => {
                if let Some(e) = super::lighting_ui::lighting_blinds_menu(&mut self.session, &self.plugins, &mut self.lighting, ui) {
                    self.notify_error(&ctx, e);
                }
            }
            Cmd::LightingWeather => {
                let ask = super::lighting_ui::lighting_weather_menu(&mut self.session, &self.plugins, &mut self.lighting, ui);
                self.lighting_year_asked(&ctx, ask);
            }
            Cmd::CopyToProject => self.copy_to_project_menu(ui),
            Cmd::SimulationExport => self.simulation_export_menu(ui),
            Cmd::NewPage => {
                for (label, kind) in [
                    (tr("New schematic page"), PageKind::Schematic),
                    (tr("New cover sheet"), PageKind::Cover),
                    (tr("New overview page"), PageKind::Overview),
                    (tr("New graphics page"), PageKind::Graphic),
                ] {
                    if ui.button(label).clicked() {
                        self.add_page(kind);
                        ui.close();
                    }
                }
                for c in [Cmd::NewSubPage, Cmd::NewDocumentPage] {
                    self.cmd_button(ui, c);
                }
                ui.menu_button(tr("New page from template"), |ui| {
                    for t in openecraft_core::page_templates::all(&self.session.prj) {
                        if ui.button(openecraft_core::page_templates::display_name(&t.name)).on_hover_text(t.kind.label()).clicked() {
                            self.insert_template(ui.ctx(), &t);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(tr("New report page"), |ui| {
                    for (k, title) in self.report_list("") {
                        if ui.button(title).clicked() {
                            self.add_page(PageKind::Report(k));
                            ui.close();
                        }
                    }
                });
                for (menu, kind) in [(tr("New mounting layout page"), PageKind::Mounting as fn(u64) -> PageKind), (tr("New drilling pattern page"), PageKind::Drilling), (tr("New model view page"), PageKind::Model)] {
                    ui.menu_button(menu, |ui| {
                        let encs: Vec<(u64, String)> = self.session.prj.layout.enclosures.iter().map(|e| (e.id, e.name.clone())).collect();
                        for (id, name) in encs {
                            if ui.button(name).clicked() {
                                self.add_page(kind(id));
                                ui.close();
                            }
                        }
                        if self.session.prj.layout.enclosures.is_empty() {
                            ui.weak(tr("Create an enclosure in the panel layout first."));
                        }
                    });
                }
                // The floor plan of a level of a building as a page: drawn from its rooms,
                // and what is dragged on the page moves in the layout.
                ui.menu_button(tr("New installation plan page"), |ui| {
                    let levels = openecraft_core::installation::plan_levels(&self.session.prj);
                    let mut buildings: Vec<String> = levels.iter().map(|l| l.building.clone()).collect();
                    buildings.dedup();
                    for building in &buildings {
                        let of: Vec<_> = levels.iter().filter(|l| &l.building == building).collect();
                        for l in &of {
                            if ui.button(format!("{} {}", l.building, l.level)).clicked() {
                                self.add_page(PageKind::InstallationPlan(l.id));
                                ui.close();
                            }
                        }
                        if of.len() > 1 && ui.button(tr_fmt!("All levels of {}", building)).on_hover_text(tr("A page for every level that has none yet")).clicked() {
                            self.add_plan_pages(&ctx, building);
                            ui.close();
                        }
                    }
                    if levels.is_empty() {
                        ui.weak(tr("Create a building with rooms in the layout first."));
                    }
                });
            }
            Cmd::Align => {
                let runs = self.plugins.command("align_items").is_some();
                for a in Align::ALL {
                    let button = ui.add_enabled(runs, egui::Button::new(super::arrange_ui::align_title(a)));
                    if (if runs { button } else { button.on_disabled_hover_text(tr_fmt!("The plugin {} is switched off", tr("Drawing"))) }).clicked() {
                        if let Err(e) = openecraft_panes::app::command_search::align_selection(&mut self.session, &self.plugins, page, &self.editor.selection, a) {
                            self.notify_error(&ctx, e);
                        }
                        ui.close();
                    }
                }
            }
            Cmd::Distribute => {
                let runs = self.plugins.command("distribute_items").is_some();
                for (label, horizontal) in [(tr("Horizontally"), true), (tr("Vertically"), false)] {
                    let button = ui.add_enabled(runs, egui::Button::new(label));
                    if (if runs { button } else { button.on_disabled_hover_text(tr_fmt!("The plugin {} is switched off", tr("Drawing"))) }).clicked() {
                        if let Err(e) = openecraft_panes::app::command_search::distribute_selection(&mut self.session, &self.plugins, page, &self.editor.selection, horizontal) {
                            self.notify_error(&ctx, e);
                        }
                        ui.close();
                    }
                }
            }
            Cmd::SpecialText => {
                ui.label(RichText::new(tr("Special text: project and page properties such as {page} or {prop:Name} are filled in when the page is drawn")).weak());
                for (ph, meaning) in openecraft_core::forms::PLACEHOLDERS.iter().filter(|(ph, _)| *ph != "{{ }}") {
                    if ui.button(format!("{}  {}", tr(meaning), ph)).clicked() {
                        self.set_tool(Tool::Text);
                        self.editor.text_proto = Some(TextItem { text: (*ph).to_string(), ..Default::default() });
                        ui.close();
                    }
                }
            }
            Cmd::Markup => {
                let tool = self.editor.tool.clone();
                for pen in [Pen::Red, Pen::Green] {
                    ui.label(RichText::new(pen.title()).color(super::review_ui::pen_color(pen)).strong());
                    for kind in MarkupKind::ALL {
                        let t = Tool::Markup(kind, pen);
                        if ui.selectable_label(tool == t, RichText::new(kind.title()).color(super::review_ui::pen_color(pen))).clicked() {
                            self.review_ui.pen = pen;
                            self.set_tool(t);
                            ui.close();
                        }
                    }
                }
            }
            Cmd::Increment => {
                let grid = self.page_grid();
                ui.selectable_value(&mut self.editor.coords.increment, None, tr_fmt!("Grid size ({} mm)", grid));
                for i in openecraft_canvas::coords::INCREMENTS {
                    ui.selectable_value(&mut self.editor.coords.increment, Some(i), format!("{i} mm"));
                }
            }
            Cmd::ActiveLayer => {
                ui.selectable_value(&mut self.editor.active_layer, String::new(), tr("(default)"));
                for n in graphics::layer_names(&self.session.prj).into_iter().filter(|n| !n.is_empty()) {
                    let usable = crate::editor::layer_usable(&self.session.prj, &n);
                    ui.add_enabled_ui(usable, |ui| ui.selectable_value(&mut self.editor.active_layer, n.clone(), n))
                        .inner
                        .on_disabled_hover_text(tr("A hidden or locked layer cannot take new items"));
                }
                ui.separator();
                self.cmd_button(ui, Cmd::LayersPane);
            }
            Cmd::GridSize => {
                // A page that keeps a grid size of its own changes it; any other page the user's.
                let own = self.session.prj.pages.get(page).and_then(Page::own_grid);
                let shown = self.page_grid();
                let editable = self.page_editable();
                for g in Page::GRIDS {
                    let r = ui.add_enabled(editable || own.is_none(), egui::Button::selectable(shown == g, format!("{g:.0} mm")));
                    if r.clicked() {
                        if own.is_some() {
                            self.set_page_grid(g);
                        } else {
                            self.editor.set_user_grid(g);
                        }
                    }
                }
                ui.separator();
                let mut keep = own.is_some();
                let r = ui.add_enabled(editable, egui::Checkbox::new(&mut keep, tr("Keep on this page")))
                    .on_hover_text(tr("The page keeps this grid size; the other pages use yours"));
                if r.changed() {
                    self.set_page_grid(if keep { shown } else { 0.0 });
                }
            }
            Cmd::Panes => {
                // One submenu per area keeps the menu short.
                for (title, panes) in crate::dock::menu_groups() {
                    ui.menu_button(tr(title), |ui| {
                        for pane in panes {
                            let mut shown = self.pane_shown(pane);
                            let title = self.pane_title(pane).text().to_string();
                            // The page is never hidden: its entry only brings it back.
                            let can_hide = pane != Pane::Page;
                            let tip = commands::for_pane(pane).map(|c| tr(commands::def(c).tip)).unwrap_or("");
                            let r = ui.add_enabled(can_hide || !shown, egui::Checkbox::new(&mut shown, title));
                            let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                            if r.changed() {
                                if shown {
                                    self.show_pane(pane);
                                } else {
                                    self.floating.retain(|p| *p != pane);
                                    self.shell.windows.remove(pane);
                                    self.shell.hidden.remove(pane);
                                    crate::dock::close(&mut self.dock, pane);
                                }
                            }
                        }
                    });
                }
                ui.separator();
                self.cmd_button(ui, Cmd::ResetLayout);
            }
            Cmd::SavedWorkspaces => self.workspaces_menu(ui),
            Cmd::Theme => {
                let mut pref = ctx.options(|o| o.theme_preference);
                for (p, label) in [(egui::ThemePreference::System, tr("System")), (egui::ThemePreference::Light, tr("Light")), (egui::ThemePreference::Dark, tr("Dark"))] {
                    ui.selectable_value(&mut pref, p, label);
                }
                if pref != ctx.options(|o| o.theme_preference) {
                    ctx.set_theme(pref);
                }
            }
            Cmd::UiScale => {
                for s in settings_ui::SCALES {
                    ui.selectable_value(&mut self.shell.ui_scale, s, format!("{:.0} %", s * 100.0));
                }
            }
            Cmd::TextContrast => {
                ui.add(egui::Slider::new(&mut self.shell.text_contrast, 0.0..=1.0).show_value(false));
                let ratio = crate::style::text_ratio(ui.visuals().dark_mode, self.shell.text_contrast);
                ui.label(format!("{ratio:.1} : 1"));
            }
            Cmd::Language => {
                for l in openecraft_i18n::Lang::ALL {
                    if ui.selectable_label(openecraft_i18n::lang() == l, l.native_name()).clicked() {
                        openecraft_i18n::set_lang(l);
                        openecraft_ui::fonts::follow_language(&ctx);
                    }
                }
            }
            Cmd::PdfInLanguage => {
                for l in self.session.prj.languages.all() {
                    if ui.button(translation::language_name(&l)).clicked() {
                        self.export_pdf_in(&ctx, &l);
                        ui.close();
                    }
                }
            }
            Cmd::LayoutAccessory => self.panel_ui.accessory_menu(ui, &self.session.prj, &self.parts_db),
            Cmd::Layout3dMacro => {
                let write = self.panel_ui.macro_menu(ui, &self.session.prj);
                self.layout_menu_write(&ctx, write);
            }
            Cmd::LayoutWallPart => self.panel_ui.wall_part_menu(ui, &self.session.prj, &self.parts_db),
            Cmd::LayoutInstallation => {
                let write = self.panel_ui.installation_menu(ui, &self.session.prj, &self.parts_db);
                self.layout_menu_write(&ctx, write);
            }
            Cmd::LayoutEarthing => {
                self.set_workspace(Workspace::Panel);
                let write = self.panel_ui.earthing_menu(ui, &self.session.prj);
                self.layout_menu_write(&ctx, write);
            }
            Cmd::LayoutRackPart => {
                let write = self.panel_ui.rack_part_menu(ui, &self.session.prj, &self.parts_db);
                self.layout_menu_write(&ctx, write);
            }
            Cmd::LayoutFloorPart => self.panel_ui.floor_part_menu(ui, &self.session.prj, &self.parts_db),
            Cmd::LayoutWalls => self.panel_ui.walls_menu(ui, &self.session.prj),
            Cmd::LayoutPlanes => {
                let write = self.panel_ui.planes_menu(ui, &self.session.prj);
                self.layout_menu_write(&ctx, write);
            }
            Cmd::LayoutNcData => {
                let ei = self.panel_ui.enclosure;
                let face = self.panel_ui.face;
                let formats = [(tr("DXF drawing"), NcFormat::Dxf), ("DWG", NcFormat::Dwg), (tr("Drilling list (CSV)"), NcFormat::Csv)];
                // A door of several leaves: the NC data of each leaf.
                let leaves: Vec<_> = self.session.prj.layout.enclosures.get(ei).map(|e| openecraft_core::production::sheets(e).into_iter().filter(|s| s.face == face && s.leaf.is_some()).map(|s| (s, s.title(e))).collect()).unwrap_or_default();
                if leaves.is_empty() {
                    for (label, format) in formats {
                        if ui.button(label).clicked() {
                            self.panel_ui.export = Some((ei, face.into(), format));
                            ui.close();
                        }
                    }
                }
                for (sheet, title) in leaves {
                    ui.menu_button(title, |ui| {
                        for (label, format) in formats {
                            if ui.button(label).clicked() {
                                self.panel_ui.export = Some((ei, sheet, format));
                                ui.close();
                            }
                        }
                    });
                }
            }
            _ => {}
        }
    }

    /// The tooltip of a command greyed out for a missing right: which one.
    pub(super) fn refusal_tip(&self, r: egui::Response, cmd: Cmd) -> egui::Response {
        match self.cmd_refusal(cmd) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r,
        }
    }

    /// A button that runs a command (with its shortcut and tooltip).
    pub(super) fn cmd_button(&mut self, ui: &mut egui::Ui, cmd: Cmd) {
        let def = commands::def(cmd);
        let keys = self.editor.shortcuts.cmd_text(cmd);
        let enabled = self.cmd_enabled(cmd);
        let title = tr(def.title);
        let r = match self.cmd_checked(cmd) {
            Some(on) => ui.add_enabled(enabled, egui::Button::selectable(on, title).shortcut_text(keys)),
            None => ui.add_enabled(enabled, egui::Button::new(title).shortcut_text(keys)),
        };
        let tip = self.cmd_tip(cmd);
        let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
        let r = self.refusal_tip(r, cmd);
        if r.clicked() {
            let ctx = ui.ctx().clone();
            self.run(&ctx, cmd);
            close_command_menu(ui);
        }
    }

    /// The shortcuts of the commands (outside text fields); keys of the page editor go
    /// to it while it is the active document.
    pub(super) fn command_keys(&mut self, ctx: &egui::Context) {
        // Esc closes the dialog on top first (not while a key is recorded, the key tips
        // are shown or a modal question waits).
        let esc = self.recording.is_none()
            && !self.settings.recording()
            && self.ribbon.tips.is_none()
            && !self.search.is_open()
            && ctx.memory(|m| m.top_modal_layer().is_none())
            && ctx.input(|i| i.key_pressed(Key::Escape) && i.modifiers.is_none());
        let order: Vec<egui::Id> = ctx.memory(|m| m.layer_ids().filter(|l| l.order == egui::Order::Middle).map(|l| l.id).collect());
        // The hidden pane shown over the dock is on top of the dialogs while it is shown.
        let peek = esc && self.peek_escape(&order);
        if peek {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        }
        if self.dialogs.begin(esc && !peek, &order) {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        }
        self.dialogs.tab(ctx);
        // Ctrl+Tab goes to the tabs in front before Next page tab: taken only when there
        // are some (not `zip`, which would take it always).
        self.tab_step = match self.tabbed_front() {
            Some(front) => openecraft_ui::tabs::take(ctx).map(|back| (front, back)),
            None => None,
        };
        if self.recording.is_some() {
            self.record_shortcut(ctx);
            return;
        }
        if self.ribbon.tips.is_some() {
            return;
        }
        self.backstage_keys(ctx);
        let page_active = self.active_doc.is_page() && self.backstage.is_none();
        self.editor.keys_active = page_active && !self.search.is_open();
        self.panel_ui.keys_active = self.active_doc == Pane::LayoutView;
        self.lighting.view.keys_active = self.active_doc == Pane::LightingView && self.backstage.is_none();
        self.shortcut_commands(ctx, page_active);
        if self.page_list_worked_in() && !ctx.text_edit_focused() {
            self.page_list_clipboard(ctx);
        }
        if self.backstage.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.backstage = None;
        }
    }

    /// The tabs Ctrl+Tab switches: those of the dialog on top, or of the Properties pane
    /// worked in while no dialog is open.
    fn tabbed_front(&self) -> Option<Tabbed> {
        let top = |source: &str| self.dialogs.top == Some(dialog::dialog_id(source));
        if top("settings") {
            Some(Tabbed::Settings)
        } else if top("properties") || (self.dialogs.top.is_none() && self.active_pane == Some(Pane::Properties)) {
            Some(Tabbed::Properties)
        } else if top("format") {
            Some(Tabbed::Format)
        } else {
            None
        }
    }

    /// Ctrl+Tab for the tabs `t`: whether it goes back. Taken once.
    pub(super) fn tab_step(&mut self, t: Tabbed) -> Option<bool> {
        let (front, back) = self.tab_step?;
        (front == t).then(|| {
            self.tab_step = None;
            back
        })
    }

    /// The page list is the pane clicked last and is shown in the main window (docked or
    /// floating there).
    fn page_list_worked_in(&self) -> bool {
        let list = Pane::Navigator(LeftTab::Pages);
        self.active_pane == Some(list) && self.backstage.is_none() && (crate::dock::find(&self.dock, list).is_some() || self.floating.contains(&list))
    }

    /// Ctrl+C and Ctrl+V while the page list is worked in copy and paste its pages. A
    /// Ctrl+V pastes pages only when the clipboard still holds what Copy pages put there;
    /// otherwise it stays with the page (objects copied since).
    fn page_list_clipboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let copy = events.iter().any(|e| matches!(e, egui::Event::Copy));
        let paste = events.iter().any(|e| matches!(e, egui::Event::Paste(t) if self.pastes_pages(t)));
        ctx.input_mut(|i| i.events.retain(|e| !(matches!(e, egui::Event::Copy) || matches!(e, egui::Event::Paste(t) if self.pastes_pages(t)))));
        if copy {
            self.run(ctx, Cmd::CopyPages);
        }
        if paste {
            self.run(ctx, Cmd::PastePages);
        }
    }

    /// The keys of the commands pressed in a window of panes (its own input).
    pub(super) fn window_keys(&mut self, ctx: &egui::Context) {
        if self.recording.is_none() && self.ribbon.tips.is_none() {
            self.shortcut_commands(ctx, false);
        }
    }

    /// Runs the commands whose keys were pressed; plain keys act on the page only
    /// (`page_active`).
    fn shortcut_commands(&mut self, ctx: &egui::Context, page_active: bool) {
        let typing = ctx.egui_wants_keyboard_input();
        let text = ctx.text_edit_focused();
        let sc = self.editor.shortcuts.clone();
        let mut hit = Vec::new();
        ctx.input_mut(|i| {
            for d in commands::ALL.iter().filter(|d| !d.canvas_keys) {
                let keys = sc.keys(d.id);
                if keys.is_empty() {
                    continue;
                }
                // Plain keys only act on the page (and never while typing).
                let plain = keys.iter().all(crate::shortcuts::Shortcut::page_only);
                // Alt+arrow moves the texts of text mode in small steps.
                if (self.editor.text_mode || self.panel_ui.text_mode()) && matches!(d.cmd, Cmd::ViewBack | Cmd::ViewForward) {
                    continue;
                }
                // Text mode also in the front view of the panel layout.
                let layout_text = d.cmd == Cmd::TextMode && self.active_doc == Pane::LayoutView;
                if (typing && !keys.iter().any(|k| k.command || k.alt)) || (plain && !page_active && !layout_text) {
                    continue;
                }
                // The keys a text field edits with stay with it (Alt+Left, Ctrl+Delete).
                if let Some(k) = keys.iter().find(|k| k.pressed(i) && !(text && k.edits_text())) {
                    i.consume_key(k.modifiers(), k.key);
                    hit.push(d.cmd);
                }
            }
        });
        for cmd in hit {
            // F1 opens the help of the pane in use; the Help button the general help.
            if cmd == Cmd::Help {
                match super::help_pane::key_help(self.active_pane, self.active_doc) {
                    Some(chapter) => self.help_chapter(chapter),
                    None => self.show_pane(Pane::Tool(ToolPane::Help)),
                }
            } else {
                self.run(ctx, cmd);
            }
        }
    }

    /// F6: the next pane of the workspace becomes the active one.
    fn cycle_pane(&mut self, forward: bool) {
        let panes = crate::dock::visible(&self.dock);
        if panes.is_empty() {
            return;
        }
        let at = self.active_pane.and_then(|p| panes.iter().position(|q| *q == p)).unwrap_or(0);
        let next = if forward { (at + 1) % panes.len() } else { (at + panes.len() - 1) % panes.len() };
        let pane = panes[next];
        self.show_pane(pane);
        self.focus_pane = Some(pane);
    }

    /// Ctrl+F6: the next of all open panes becomes the active one, wherever it is: a
    /// tab behind others, a floating pane, a pane in a window of its own, a hidden one.
    fn cycle_open_panes(&mut self, forward: bool) {
        if self.closed {
            return;
        }
        let order = crate::dock::cycle_order(&self.dock, &self.floating, &self.shell.windows, &self.shell.hidden);
        let Some(pane) = crate::dock::step(&order, self.active_pane, forward) else { return };
        // A hidden pane shown by the key goes when the key moves on.
        if self.peek.pane().is_some_and(|p| p != pane) {
            self.peek.close();
        }
        // A pane of the main window reached from a window of panes: the main window comes
        // to the front (`show_pane` raises only windows of panes).
        let main = crate::pane_windows::MAIN_WINDOW;
        if self.shell.windows.find(pane).is_none() && self.window_in_use() != main {
            self.raise_main = true;
        }
        self.show_pane(pane);
        self.focus_pane = Some(pane);
    }

    /// The pane whose tabs the tab keys switch, and the window it is in (`MAIN_WINDOW`
    /// for the main one): the pane in use, else (none in use, or it closed) the document
    /// worked in. A floating pane or one hidden to an edge has no tabs.
    pub(super) fn tab_group_pane(&self) -> Option<(Pane, u32)> {
        let place = |p: Pane| match self.shell.windows.find(p) {
            Some(id) => Some((p, id)),
            None => crate::dock::find(&self.dock, p).map(|_| (p, crate::pane_windows::MAIN_WINDOW)),
        };
        match self.active_pane {
            Some(p) if self.floating.contains(&p) || self.shell.hidden.contains(p) => None,
            Some(p) => place(p).or_else(|| place(self.active_doc)),
            None => place(self.active_doc),
        }
    }

    /// The tree of the main window or of a window of panes.
    pub(super) fn pane_tree(&self, window: u32) -> Option<&egui_tiles::Tree<Pane>> {
        if window == crate::pane_windows::MAIN_WINDOW {
            Some(&self.dock)
        } else {
            self.shell.windows.get(window).map(|w| &w.tree)
        }
    }

    /// Ctrl+PageDown: the next tab of the tabs the pane in use is one of.
    fn switch_tab(&mut self, forward: bool) {
        let Some((pane, window)) = self.tab_group_pane() else { return };
        let Some(next) = self.pane_tree(window).and_then(|t| crate::dock::next_tab(t, pane, forward)) else { return };
        self.show_pane(next);
        self.focus_pane = Some(next);
    }

    /// Ctrl+Tab: the next page tab.
    fn cycle_page_tab(&mut self, forward: bool) {
        let Some(cur) = self.session.prj.pages.get(self.session.page).map(|p| p.id) else { return };
        let tabs = self.ordered_page_tabs();
        let Some(at) = tabs.iter().position(|id| *id == cur) else { return };
        let n = tabs.len();
        let next = tabs[if forward { (at + 1) % n } else { (at + n - 1) % n }];
        if let Some(i) = self.session.prj.pages.iter().position(|p| p.id == next) {
            self.turn_page(i, 0);
        }
    }

    pub(super) fn close_page_tab(&mut self, id: u64) {
        if self.page_tabs.len() < 2 {
            return;
        }
        let mut tabs = self.ordered_page_tabs();
        let at = tabs.iter().position(|t| *t == id).unwrap_or(0);
        tabs.retain(|t| *t != id);
        self.page_tabs.retain(|t| *t != id);
        if self.session.prj.pages.get(self.session.page).map(|p| p.id) == Some(id) {
            let next = tabs[at.min(tabs.len() - 1)];
            if let Some(i) = self.session.prj.pages.iter().position(|p| p.id == next) {
                self.turn_page(i, 0);
            }
        }
    }
}

/// The tabs Ctrl+Tab switches in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tabbed {
    Settings,
    Properties,
    Format,
}

#[cfg(test)]
mod tests;
