//! Main application window: the ribbon with the quick access row and the backstage,
//! the docked panes (page, navigators, Insert center, properties, panel layout, wiring
//! assistant, tools), the status bar and the dialogs.

use openecraft_i18n::{tr, tr_fmt};
use crate::commands::Cmd;
use crate::editor::Editor;
use crate::session::Session;
use crate::workspaces::Workspace;
use openecraft_core::index::Index;
use crate::io::{self, PROJECT_EXT};
use openecraft_core::parts::{self};
use openecraft_core::model::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::structure::{Aspect, Dt};
use openecraft_core::translation;
use openecraft_ui::icons::{self, Icon};
use egui::{Key, RichText};
use openecraft_api::params::Args;
use serde_json::Map;
use crate::dock::{LeftTab, Pane, ToolPane};
pub mod arrange_ui;
pub mod arrangement_ui;
pub mod assistant_ui;
pub mod backstage;
pub mod cables_pane;
pub mod cables_ui;
pub mod connections_pane;
pub mod cable_rename;
pub mod replace_symbol;
pub mod format_ui;
pub mod released_ui;
pub mod bug_report_ui;
pub mod parts_import_ui;
pub mod check_ui;
pub mod command_search;
pub mod commands_ui;
pub mod cross_select_ui;
pub mod dialog;
pub mod dock_ui;
pub mod edge_tabs_ui;
pub mod monitors_ui;
pub mod page_views_ui;
pub mod pane_windows_ui;
pub mod project_windows_ui;
pub mod files;
pub mod find_ui;
pub mod help_pane;
pub mod insert_center_ui;
pub mod navigator;
pub mod devices_pane;
pub mod numbering_ui;
pub mod properties_panel;
pub mod ribbon_ui;
pub mod settings_ui;
pub mod start_page;
pub mod status_bar;
pub mod windows;
pub mod xref_ui;
pub mod ref_drawings_ui;
pub mod wires_ui;
pub mod compare_ui;
pub mod import_preview_ui;
pub mod library_items_ui;
pub mod library_sync_ui;
pub mod engineering;
pub mod field_ui;
pub mod form_layout_ui;
pub mod forms_ui;
pub mod buildings_ui;
pub mod floor_plan_ui;
pub mod installation_ui;
pub mod harness_ui;
pub mod integration_ui;
pub mod languages_ui;
pub mod lighting_ui;
pub mod config_ui;
pub mod templates_ui;
pub mod wizard_ui;
pub mod drawing_ui;
pub mod electrical_ui;
pub mod inspection_ui;
pub mod plc_ui;
pub mod plugins_ui;
pub mod plugs_ui;
pub mod tables_ui;
pub mod pages_ui;
pub mod page_dnd;
pub mod sections_ui;
pub mod potentials_ui;
pub mod connection_classes_ui;
pub mod projects_ui;
pub mod properties_ui;
pub mod structure_ui;
pub mod preplanning_ui;
pub mod window_frame_ui;
pub mod process_ui;
pub mod typed_text;
pub mod simulation_ui;
pub mod singleline_ui;
pub mod remote_ui;
pub mod requests_ui;
pub mod review_ui;
pub mod revisions_ui;
pub mod report_blocks_ui;
pub mod report_designer_ui;
pub mod report_page_ui;
pub mod symbol_editor;
pub mod update_ui;
pub mod vault_ui;
pub mod whats_new;

/// Storage keys of the shell.
pub const RECENT_KEY: &str = "recent_projects";
/// The files of the open split project as they were read (`Session::tracked`).
pub const TRACKED_KEY: &str = "split_project_files";
pub const UI_KEY: &str = "shell";
/// The server project of the last session (open or as a local copy).
pub const SERVER_PROJECT_KEY: &str = "project_server_project";

/// What the shell remembers besides the panes: ribbon state, scale, first start.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ShellState {
    pub ribbon_minimized: bool,
    pub ui_scale: f32,
    /// Strength of the text of the user interface (0 the colours of egui, 1 the strongest).
    pub text_contrast: f32,
    /// The room given to rows and buttons; touch is tablet mode.
    pub density: openecraft_ui::style::Density,
    /// Tablet mode as stored before the densities (read once, see `migrate_density`).
    #[serde(skip_serializing)]
    pub tablet: bool,
    /// Tablet mode for this session only (`--wiring`, `#wiring`), not stored.
    #[serde(skip)]
    pub tablet_once: bool,
    /// The project had unsaved changes when the app was closed.
    pub dirty: bool,
    /// No project was open (File › Close project) when the app was closed.
    pub closed: bool,
    /// The unsaved changes were discarded when the app was closed: the autosaved
    /// project is not kept open behind the welcome page at the next start.
    pub discarded: bool,
    /// The editor was started once.
    pub started: bool,
    pub workspace: String,
    /// Arrangements of the workspaces not shown (key → dock JSON).
    pub docks: Vec<(String, String)>,
    /// Panes the user floated or docked against their default (current workspace).
    pub placement: crate::dock::Placement,
    /// The pages of the second pages (number, page id).
    pub page_views: Vec<(u32, u64)>,
    /// The id of the page shown when the editor ended (0: none), shown again at the start
    /// with the setting `project.reopen_last_page` on.
    pub last_page: u64,
    /// The dialogs open when the editor ended (`dialog::Kept::key`), opened again at the
    /// start with the setting `project.reopen_dialogs` on.
    pub open_dialogs: Vec<String>,
    /// Placement and floating panes of the other workspaces.
    pub sides: crate::dock::Sides,
    /// Windows of their own with panes (current workspace).
    pub windows: crate::pane_windows::PaneWindows,
    /// Panes hidden to an edge of the dock (current workspace).
    pub hidden: crate::dock::Hidden,
    /// The wiring and mounting assistants hide the details of the current step.
    pub workbench_details_hidden: bool,
    /// Opacity of the walls in front in the 3D view of the panel layout, 0 … 1.
    pub wall_opacity: f32,
    /// Opening angle of the door and orbit direction of the 3D view.
    pub view_3d: crate::panel_ui::Prefs3d,
    /// The title bar shows the frame time and the frames per second.
    pub frame_stats: bool,
    /// How cross references of new projects name the target page.
    pub xref_page: openecraft_core::model::XrefPage,
    /// Extend the schematic placement crosshair to the edges of the canvas.
    pub full_crosshair: bool,
    /// The dark theme draws the sheets white, as on paper (`openecraft_canvas::env::dark_sheets`).
    pub white_sheets: bool,
    /// Cross-select mode: the schematic and the panel layout select the same.
    pub cross_select: bool,
    /// The functions of the selected device are drawn highlighted on every page (View ›
    /// Highlight device).
    pub highlight_device: bool,
    /// A double-click on a device, a cable or a wire shows it in the other view (the
    /// panel layout or the schematic) instead of opening its properties.
    pub double_click_other: bool,
    /// The 3D view of the panel layout is drawn by the graphics card.
    pub gpu_3d: bool,
    /// The data portal shows the logos of the parts server's catalogs.
    pub catalog_logos: bool,
    /// Look for a new release when the editor starts: what was stored before
    /// `updates`, kept in step with it for older versions (`migrate_update_check`).
    pub update_check: bool,
    /// What the editor does about new releases (Settings › Updates).
    pub updates: crate::updater::Policy,
    /// The release the user skipped: a check at start passes it over.
    pub skipped_version: String,
    /// The title bar shows the button of the Discord server.
    pub discord_button: bool,
    /// The main window keeps the title bar of the system instead of the app's
    /// (`window_frame_ui`): some graphics drivers draw a window without it shifted
    /// against the mouse pointer.
    pub system_title_bar: bool,
    /// What the wheel, trackpads and touch screens do in the views.
    pub nav: openecraft_ui::nav::Settings,
    /// Whether the unknown wheel-source default has been migrated.
    pub wheel_source_policy_migrated: bool,
    /// What the editor opens when it starts.
    pub startup: crate::startup::Startup,
    /// The welcome page opens at the start and when the project is closed.
    pub welcome: bool,
    /// Reopen last project, the default of earlier versions, became the welcome page.
    pub startup_migrated: bool,
    /// The user picked a choice of Settings › On startup: it wins over a workstation or
    /// company value of `project.reopen_last_project`, also the start page. Stores of
    /// earlier versions have none; there a choice other than the start page counts as made.
    pub startup_chosen: bool,
    /// The version that was started last (What's new shows what came since).
    pub seen_version: String,
    /// Automatic saving of shared projects to the project server.
    pub server_autosave: crate::server_save::Settings,
}

impl Default for ShellState {
    fn default() -> Self {
        ShellState {
            ribbon_minimized: false,
            ui_scale: 1.0,
            text_contrast: 0.0,
            density: openecraft_ui::style::Density::default(),
            tablet: false,
            tablet_once: false,
            dirty: false,
            closed: false,
            discarded: false,
            started: false,
            workspace: "schematic".into(),
            docks: Vec::new(),
            placement: crate::dock::Placement::default(),
            page_views: Vec::new(),
            last_page: 0,
            open_dialogs: Vec::new(),
            sides: crate::dock::Sides::default(),
            windows: crate::pane_windows::PaneWindows::default(),
            hidden: crate::dock::Hidden::default(),
            workbench_details_hidden: false,
            wall_opacity: crate::panel_ui::WALL_OPACITY,
            view_3d: crate::panel_ui::Prefs3d::default(),
            frame_stats: false,
            xref_page: openecraft_core::model::XrefPage::Full,
            full_crosshair: false,
            white_sheets: true,
            cross_select: false,
            highlight_device: true,
            double_click_other: false,
            gpu_3d: true,
            catalog_logos: true,
            update_check: true,
            updates: crate::updater::Policy::default(),
            skipped_version: String::new(),
            discord_button: true,
            system_title_bar: false,
            nav: openecraft_ui::nav::Settings::default(),
            wheel_source_policy_migrated: false,
            startup: crate::startup::Startup::default(),
            welcome: true,
            startup_migrated: false,
            startup_chosen: false,
            seen_version: String::new(),
            server_autosave: crate::server_save::Settings::default(),
        }
    }
}

impl ShellState {
    /// The check at start switched off before the policies of updates: off it stays.
    pub fn migrate_update_check(&mut self) {
        if !self.update_check {
            self.updates = crate::updater::Policy::Off;
        }
    }

    /// Earlier versions reopened the last project by default and stored that choice:
    /// the editor starts on the welcome page now (Settings › On startup brings it back).
    pub fn migrate_startup(&mut self) {
        if !self.startup_migrated {
            if self.startup == crate::startup::Startup::ReopenLast {
                self.startup = crate::startup::Startup::ProjectManager;
            }
            self.startup_migrated = true;
        }
    }

    pub fn migrate_wheel_source_policy(&mut self) {
        if !self.wheel_source_policy_migrated {
            self.nav.wheel_source_policy =
                openecraft_ui::nav::WheelSourcePolicy::AssumeWindowsTrackpad;
            self.wheel_source_policy_migrated = true;
        }
    }

    /// The tablet mode stored before the densities becomes the touch density.
    pub fn migrate_density(&mut self) {
        if std::mem::take(&mut self.tablet) {
            self.density = openecraft_ui::style::Density::Touch;
        }
    }

    /// The density shown: the one chosen, touch for a session in tablet mode.
    pub fn density(&self) -> openecraft_ui::style::Density {
        if self.tablet_once { openecraft_ui::style::Density::Touch } else { self.density }
    }

    /// The touch sizes are shown: chosen in the settings or for this session.
    pub fn tablet(&self) -> bool {
        self.density() == openecraft_ui::style::Density::Touch
    }

    /// Tablet mode on is the touch density, off the compact one; off also ends the tablet
    /// mode of this session.
    pub fn set_tablet(&mut self, on: bool) {
        self.set_density(if on { openecraft_ui::style::Density::Touch } else { openecraft_ui::style::Density::Compact });
    }

    /// A density chosen ends the tablet mode of this session.
    pub fn set_density(&mut self, d: openecraft_ui::style::Density) {
        self.density = d;
        self.tablet_once = false;
    }
}

/// What a docked pane asked for while the panes were drawn (`App::in_dock`).
#[derive(Clone, Debug, PartialEq)]
pub enum Deferred {
    Cmd(Cmd),
    /// A device shown in the panel layout (`true`: in the 3D view).
    Focus(String, bool),
    /// A page shown (and an item on it selected) by a reference: where a frozen page sends it.
    Goto(usize, u64),
    /// A page shown in the page pane worked in, frozen or not; `true`: opened, not turned
    /// to (`App::show_page`).
    GotoPage(usize, u64, bool),
    /// A page (id) opened as a second page.
    SecondPage(crate::page_views::Place, u64),
    /// A page or a section of project `.0` moved in the page list, which changes the order of the pages.
    Section(u32, sections_ui::SectionAction),
    /// A page shown with items on it selected (the first one shown).
    Select(usize, Vec<u64>),
    Show(Pane),
    /// A pane opened in a window of its own.
    Window(Pane),
    Workspace(Workspace),
}

/// An action that replaces the project or ends the app: with unsaved changes it waits
/// for the answer of the discard dialog (`App::request_replace`).
#[derive(Clone, Debug)]
pub enum Replace {
    /// A command that replaces the project (New, Open, demo, example, template file).
    Cmd(Cmd),
    /// A project at hand (built-in template, wizard, link) and its file.
    Project(Box<Project>, Option<String>),
    /// A project started from a template and the name of the template, which counts as
    /// used lately once the project is replaced.
    Template(Box<Project>, String),
    /// A project file to load (recent list, file given at the start).
    Path(String),
    /// The manifest of a project folder kept on the browser's private file system
    /// (`browser_projects`).
    Browser(String),
    /// A project file or folder dropped onto a window: the number of the project it
    /// replaces (of the window it landed on), the file to open (on the desktop the one
    /// found in a dropped folder) and the dropped file (read in the browser).
    Dropped(u32, String, egui::DroppedFileHandle),
    /// A project of the project server.
    Shared(String),
    /// The copy of a project of the project server (`Remote::draft`), created and opened.
    Copy,
    /// A project file of the vault.
    Vault(Box<openecraft_client::vault::FileVersion>),
    /// The window closes; with `restart` the editor starts again, updated.
    Close { restart: bool },
}

/// A message of the status bar and of the message history.
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub text: String,
    /// Technical detail (shown on hover).
    pub detail: String,
    pub level: crate::style::Level,
}

/// The file of another program that is imported: what was chosen for the parameters
/// of its importer so far and what the importer says about the file.
pub struct ImportForm {
    pub importer: openecraft_api::Importer,
    pub name: String,
    pub bytes: Vec<u8>,
    pub texts: Vec<String>,
    pub notes: Vec<String>,
}

/// Changes the project by `f` on a copy of the committed one as one undo step named `command`, made of the typed ops of
/// what it did (`engine::diff`; where old files repeat page ids, the pages are set whole), the library items it added,
/// removed or renamed keeping their ids; an edit still open is committed first. When `f` fails or the ops do not fit
/// nothing changes and the error is given.
pub fn edit_copy(session: &mut Session, command: &str, f: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    edit_copy_as(session, openecraft_core::engine::Origin::Editor, command, f)
}

/// Changes the open project by `f` as one undo step named `command` ([`edit_copy`]) and gives what `f` gave. When `f`
/// fails nothing changes and no step is made.
pub fn edit_step<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Project) -> Result<R, String>) -> Result<R, String> {
    let mut out = None;
    edit_copy(session, command, |prj| {
        out = Some(f(prj)?);
        Ok(())
    })?;
    Ok(out.expect("the change ran"))
}

/// Like [`edit_copy`] for a change made by `origin` (an AI agent: `Origin::Mcp`).
pub fn edit_copy_as(session: &mut Session, origin: openecraft_core::engine::Origin, command: &str, f: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    session.edit_typed(origin, command, |prj| {
        let mut next = prj.clone();
        f(&mut next)?;
        next.follow_library_ids(prj);
        Ok(openecraft_core::engine::diff(prj, &next))
    })
}

/// Changes a copy of the project by `f` and keeps the ops of the difference open: they become
/// one undo step when the gesture ends, every call of the same gesture adding to them. What
/// `f` refuses changes nothing.
pub fn open_copy(session: &mut Session, f: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    let mut next = Project::clone(&session.prj);
    f(&mut next)?;
    open_changes(session, &next)
}

/// The difference of `next`, a changed copy of the project, as ops that stay open (see [`open_copy`]): for a view that
/// draws on the copy while it reads the rest of the session.
pub fn open_changes(session: &mut Session, next: &Project) -> Result<(), String> {
    let mut ops = openecraft_core::engine::diff(&session.prj, next);
    // A value that is not a number is never `==` to itself: an op that changes nothing by value (NaN for NaN) is dropped,
    // so that a project holding one is not changed, nor refused, every frame.
    ops.retain(|op| serde_json::to_value(op).ok() != serde_json::to_value(op.inverse()).ok());
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(openecraft_core::engine::Op::Typed).collect()).map_err(|e| e.to_string())
}

/// Whether the user may have changed something in this frame: input came (a key, the pointer moved or is down, a file
/// is dragged or dropped). A frame without it, a repaint, changes nothing.
pub fn frame_may_edit(ctx: &egui::Context) -> bool {
    ctx.input(|i| !i.events.is_empty() || i.pointer.any_down() || !i.raw.dropped_files.is_empty() || !i.raw.hovered_files.is_empty())
}

/// [`frame_may_edit`] for a view drawn in `rect`: the pointer is over it or was pressed in it (also in the frame that
/// releases it, wherever the drag ends), a key goes to a widget of it or a file is dragged. Moving the pointer over
/// another view, or clicking there, changes nothing in this one. While a popup is open (a menu, a context menu, a combo
/// box) any input counts: it is drawn beyond the view's rectangle, and a click on one of its entries may edit the view.
pub fn view_may_edit(ctx: &egui::Context, rect: egui::Rect) -> bool {
    let focused = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)).is_some_and(|r| rect.intersects(r.rect));
    // Read before the view draws: the popup an entry was clicked in this frame still counts as open.
    let popup = egui::Popup::is_any_open(ctx);
    // Where the last press began: the frame that releases the button no longer knows it.
    let pressed_at = egui::Id::unique("view_may_edit_press");
    if let Some(origin) = ctx.input(|i| i.pointer.press_origin()) {
        ctx.data_mut(|d| d.insert_temp(pressed_at, origin));
    }
    let pressed = ctx.data(|d| d.get_temp::<egui::Pos2>(pressed_at));
    ctx.input(|i| {
        let at = |p: Option<egui::Pos2>| p.is_some_and(|p| rect.contains(p));
        let keys = i.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Copy | egui::Event::Cut));
        let pointer = at(i.pointer.latest_pos()) && (!i.events.is_empty() || i.pointer.any_down());
        let released = i.pointer.any_released() && at(pressed);
        let in_popup = popup && (!i.events.is_empty() || i.pointer.any_down());
        pointer || at(i.pointer.press_origin()) || released || in_popup || (keys && focused) || !i.raw.dropped_files.is_empty() || !i.raw.hovered_files.is_empty()
    })
}

/// A copy of the project for the views that write through `&mut Project` (panel layout, parts management), kept while
/// the project's generation (`Prj::generation`) stays: it is cloned again only when the project changed.
/// A view that may edit in this frame makes what it changed on the copy an open edit ([`open_changes`]); the others
/// compare nothing. The generation is exact, so a copy is never compared once the project changed: no old data is written.
#[derive(Default)]
pub struct ViewCopy {
    /// The generation of the project the copy is.
    generation: Option<u64>,
    prj: Project,
}

impl ViewCopy {
    /// The copy to draw on, the project as it is now.
    pub fn get(&mut self, session: &Session) -> &mut Project {
        let generation = session.prj.generation();
        if self.generation != Some(generation) {
            openecraft_core::engine::stats::cloned_project();
            self.prj = Project::clone(&session.prj);
            self.generation = Some(generation);
        }
        &mut self.prj
    }

    /// After drawing on [`ViewCopy::get`]: what the view changed, when it `may_edit`, as an open edit. The copy is then
    /// the project again; a refused edit changes nothing and the next frame takes a fresh copy.
    pub fn finish(&mut self, session: &mut Session, may_edit: bool) -> Result<(), String> {
        if !may_edit || self.generation != Some(session.prj.generation()) {
            return Ok(());
        }
        let done = open_changes(session, &self.prj);
        self.generation = done.is_ok().then(|| session.prj.generation());
        done
    }
}

/// Why a click on a row that no longer holds what the pane showed does nothing.
pub fn stale_list() -> &'static str {
    tr("The list changed since it was shown; nothing was changed.")
}

/// Shows the refusal kept under `key` (see [`keep_refusal`]) on top of a pane.
pub fn show_refusal(ui: &mut egui::Ui, key: &str) {
    if let Some(error) = ui.data(|d| d.get_temp::<String>(egui::Id::unique(key))) {
        ui.colored_label(crate::style::error(), error);
    }
}

/// Keeps the refusal `error` of this frame under `key` for the next frames. It stays until the user does something
/// new (`acted`: a click ran or typing was applied), so an idle repaint does not erase it.
pub fn keep_refusal(ctx: &egui::Context, key: &str, error: Option<String>, acted: bool) {
    let id = egui::Id::unique(key);
    match error {
        Some(e) => {
            ctx.data_mut(|d| d.insert_temp(id, e));
        }
        None if acted => {
            ctx.data_mut(|d| d.remove_temp::<String>(id));
        }
        None => {}
    }
}

/// A count as a whole sentence of the catalog: `one` for 1, `many` (with the number)
/// otherwise.
pub fn counted(n: usize, one: &str, many: String) -> String {
    if n == 1 { one.to_string() } else { many }
}

/// "2 errors, 1 warning": the catalog has the sentence for one and several of each.
pub fn errors_warnings(errors: usize, warnings: usize) -> String {
    match (errors == 1, warnings == 1) {
        (true, true) => tr("1 error, 1 warning").to_string(),
        (true, false) => tr_fmt!("1 error, {} warnings", warnings),
        (false, true) => tr_fmt!("{} errors, 1 warning", errors),
        (false, false) => tr_fmt!("{} errors, {} warnings", errors, warnings),
    }
}

/// An entry dragged into the page or clicked: the drag source lies over the entry and
/// takes its clicks, so it senses them as well.
pub fn drag_source<P: std::any::Any + Send + Sync>(ui: &mut egui::Ui, id: egui::Id, payload: P, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let r = ui.dnd_drag_source(id, payload, add);
    r.inner.union(r.response.interact(egui::Sense::click()))
}
