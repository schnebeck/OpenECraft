use openecraft_i18n::{tr, tr_fmt};
use crate::commands::Cmd;
use crate::editor::{symbol_icon, Editor, Tool};
use crate::session::Session;
use crate::stored;
use crate::workspaces::Workspace;
use openecraft_core::index::Index;
use crate::io::{self, FileIo, Loaded, Purpose};
use openecraft_core::parts::{self, PartsDb};
use crate::panel_ui::{NcFormat, PanelUi};
use crate::mounting_ui::MountingUi;
use crate::wiring_ui::WiringUi;
use crate::parts_ui::{PartsAction, PartsUi};
use openecraft_core::model::*;
use openecraft_core::netlist::{pin_designation, PinRef};
use openecraft_core::ops;
use openecraft_core::issue::Severity;
use openecraft_core::structure::{self, Dt};
use openecraft_core::symbols::Func;
use openecraft_core::{potentials, properties, sample, translation, wirenum};
use openecraft_ui::icons::{self, Icon};
use openecraft_ui::logos;
use egui::{Key, RichText};
use openecraft_api::params::{text, Args};
use openecraft_client::PortalKind;
use serde_json::Map;
use std::collections::{BTreeSet, HashMap};
use crate::dock::{LeftTab, Pane, ToolPane};
pub(crate) use openecraft_panes::app::*;
mod arrange_ui;
mod assistant_ui;
mod backstage;
mod cables_ui;
mod cable_rename;
mod replace_symbol;
mod format_ui;
mod released_ui;
mod bug_report_ui;
mod parts_import_ui;
mod check_ui;
mod command_search;
mod commands_ui;
mod cross_select_ui;
mod dialog;
mod dock_ui;
mod edge_tabs_ui;
mod monitors_ui;
mod page_views_ui;
mod pane_windows_ui;
mod project_windows_ui;
mod files;
mod find_ui;
mod help_pane;
mod insert_center_ui;
mod layout_panes;
mod navigator;
mod maintenance_ui;
mod numbering_ui;
mod properties_panel;
mod ribbon_ui;
mod settings_ui;
mod start_page;
mod status_bar;
mod windows;
mod xref_ui;
mod ref_drawings_ui;
mod wires_ui;
mod compare_ui;
mod import_preview_ui;
mod library_items_ui;
mod library_sync_ui;
mod engineering;
mod field_ui;
mod forms_ui;
mod buildings_ui;
mod harness_ui;
mod integration_ui;
mod languages_ui;
mod config_ui;
mod templates_ui;
mod transfer_ui;
mod wizard_ui;
mod drawing_ui;
mod electrical_ui;
mod plc_ui;
mod plugins_ui;
mod plugs_ui;
mod tables_ui;
mod pages_ui;
mod page_dnd;
mod part_drop;
mod sections_ui;
mod potentials_ui;
mod projects_ui;
mod properties_ui;
mod structure_ui;
mod preplanning_ui;
mod workspaces_ui;
mod window_frame_ui;
mod process_ui;
mod typed_text;
mod simulation_ui;
mod lighting_ui;
mod singleline_ui;
mod remote_ui;
mod requests_ui;
mod review_ui;
mod revisions_ui;
mod report_blocks_ui;
use openecraft_panes::app::report_designer_ui;
mod report_page_ui;
mod symbol_editor;
mod update_ui;
mod vault_ui;
mod whats_new;

pub struct App {
    /// The open project with its history, analysis and saved state.
    session: Session,
    /// The open projects and the one in front; the state of the others is `parked`
    /// (`project_windows_ui`).
    projects: crate::projects::Projects,
    /// The projects whose state is not in `session` and `editor`, with their numbers.
    parked: Vec<project_windows_ui::Parked>,
    /// The number of the project whose state is in `session` and `editor`.
    current: u32,
    /// The files of the split project that was just read, until it becomes the open
    /// project (`replace_project`).
    opened: Option<openecraft_core::store::split_folder::Tracked>,
    editor: Editor,
    /// The copy of the project a drag on the page writes, kept between its frames.
    page_copy: crate::session::HeldCopy,
    io: FileIo,
    /// Arrangement of the panes of the current workspace.
    dock: egui_tiles::Tree<Pane>,
    /// Arrangements of the other workspaces.
    docks: HashMap<Workspace, egui_tiles::Tree<Pane>>,
    /// Panes shown as windows (tools, pane menu › Float).
    floating: Vec<Pane>,
    /// The floating pane to bring to the front.
    raise: Option<Pane>,
    /// The pane hidden to an edge shown over the dock (`edge_tabs_ui`).
    peek: crate::dock::Peek,
    /// The dock without the edge tabs, where a hidden pane shows.
    dock_rect: egui::Rect,
    /// The window of panes to bring to the front.
    raise_window: Option<u32>,
    /// The selections of the page and the panel layout, kept in step (`cross_select_ui`).
    cross: cross_select_ui::CrossState,
    /// Where the windows of panes opened (`pane_windows_ui`).
    window_placed: HashMap<u32, pane_windows_ui::Placed>,
    /// Where the main window opens next time (`pane_windows_ui::MainWindow`).
    main_window: pane_windows_ui::MainWindow,
    /// The file of the setup of the monitors (`monitors_ui`).
    monitor_setups: monitors_ui::MonitorSetups,
    /// Panes can have windows of their own (not in the browser).
    own_windows: bool,
    /// The main window has the title bar of the system (`window_frame_ui`), as last told.
    decorated: bool,
    /// Graphics card, driver and OpenGL version, for bug reports (read once).
    graphics: Option<String>,
    /// The graphics driver draws the main window shifted without the frame of the system:
    /// it keeps that frame (`window_frame_ui::frame_needed_by_driver`).
    driver_frame: bool,
    /// The document pane the user worked in last (keys go to it).
    active_doc: Pane,
    /// The pane last clicked (F6 cycles from it).
    active_pane: Option<Pane>,
    /// Pages shown as tabs above the page worked in (ids).
    page_tabs: Vec<u64>,
    /// The second pages and the page panes that wait (`page_views_ui`).
    views: page_views_ui::Views,
    lib_filter: String,
    /// The Devices pane (roadmap 2.41 PR 3).
    devices_pane: openecraft_panes::app::devices_pane::DevicesPane,
    /// The Connections pane (roadmap 2.41 PR 5).
    connections_pane: openecraft_panes::app::connections_pane::ConnectionsPane,
    /// The Cables pane (roadmap 2.41 PR 5).
    cables_pane: openecraft_panes::app::cables_pane::CablesPane,
    report_filter: String,
    /// Rename device dialog: old tag and the tag entered.
    rename_device: Option<(String, String)>,
    rename_cable: Option<cable_rename::Draft>,
    /// The picker of Replace symbol, while it is open.
    replace_symbol: Option<replace_symbol::Picker>,
    /// The format dialog of a block property.
    format: Option<format_ui::Draft>,
    /// An edit of released pages waits for the answer whether to start the next revision.
    released: Option<released_ui::Prompt>,
    /// Report a bug: the form and its screenshot.
    bug_report: openecraft_ui::bug_report::Report,
    /// Report a bug was chosen: the form opens when the frame's windows are drawn.
    bug_report_wanted: bool,
    /// What the report is about, when a dialog opened it: filled in for the user.
    bug_report_about: Option<openecraft_edz::report::Issue>,
    /// The dialog of the last import of parts.
    parts_import: Option<parts_import_ui::PartsImport>,
    /// The folder of the EPLAN symbol library exports imports take missing definitions from (desktop), and its
    /// index, locked by an import for as long as it reads.
    master_data: Option<(std::path::PathBuf, std::sync::Arc<std::sync::Mutex<openecraft_edz::master_data::MasterData>>)>,
    /// Active work area (name); empty = the whole project.
    work_area: String,
    structure_ui: structure_ui::StructureUi,
    properties_ui: properties_ui::PropertiesUi,
    projects_ui: projects_ui::ProjectsUi,
    pages_ui: pages_ui::PagesUi,
    show_reports: bool,
    report_kind: ReportId,
    show_project: bool,
    parts_db: PartsDb,
    parts_ui: PartsUi,
    workspace: Workspace,
    panel_ui: PanelUi,
    /// The copy of the project the panel layout views and the parts management draw on.
    view_copy: openecraft_panes::app::ViewCopy,
    wiring_ui: WiringUi,
    mounting_ui: MountingUi,
    /// The running simulation and the form of its pane.
    simulation: simulation_ui::SimulationUi,
    /// The lighting area: its view, the results of the rooms and the form of its pane.
    lighting: lighting_ui::LightingPanes,
    show_help: bool,
    show_shortcuts: bool,
    /// Saved workspaces (View › Workspaces) and the name typed for a new one.
    layouts: Vec<crate::workspaces::Layout>,
    /// Name of the workspace being saved (the window is open while it is set).
    layout_name: Option<String>,
    /// Description typed for the workspace being saved.
    layout_description: String,
    /// View › Workspaces › Manage workspaces, while open.
    manage_layouts: Option<workspaces_ui::ManageLayouts>,
    /// What waits for the user to keep or drop the unsaved changes.
    discard: crate::session::Guard<Replace>,
    /// A project of an older file format that waits for the user to agree to upgrade it.
    upgrade: crate::session::Guard<files::Upgrade>,
    /// Projects whose save waits for the user to agree to the newest file format.
    raised: Vec<files::Raised>,
    /// Recovery data is ready: the next close request is not cancelled.
    closing: bool,
    /// File › Close project: no project is open, the start page takes the place of the
    /// panes until a project is opened or started.
    closed: bool,
    shutdown: Option<crate::shutdown::Shutdown>,
    /// Page (id) whose deletion waits for the confirmation, with its items counted when the command ran.
    confirm_delete_page: Option<(u64, usize)>,
    /// The window Project maintenance, when open.
    maintenance: Option<maintenance_ui::Maintenance>,
    /// The index of a split project picked in the browser: its folder is asked for.
    pick_folder: Option<(String, Option<openecraft_ui::io::Handle>)>,
    /// The file or folder the browser opened the project from: Save writes there.
    web_target: Option<io::WebTarget>,
    /// A save to `web_target` in progress: the state of the project it saves and the
    /// files of a folder after it.
    web_saving: Option<(u64, Option<openecraft_core::storage::Files>)>,
    /// Saved workspace whose deletion waits for the confirmation.
    confirm_remove_layout: Option<String>,
    /// Example project chosen in a list, opened by `Cmd::OpenExample`.
    pending_example: Option<&'static str>,
    /// The example the open project was opened as (its routing may come with the page).
    example: Option<&'static str>,
    /// The worker of the web page that searches the 3D routing of an opened project
    /// (none on the desktop, which has threads), and the number of the last search.
    routing_worker: Option<openecraft_ui::io::RoutingWorker>,
    routing_search: u64,
    /// The worker of the web page that runs the checks of the project (none on the
    /// desktop, which runs them on its threads, and once it failed).
    job_worker: Option<openecraft_ui::io::JobWorker>,
    /// The docked panes are being drawn (their tree is taken out of `dock`): commands
    /// and device jumps wait in `deferred` until it is back.
    in_dock: bool,
    /// A window of panes had the mouse down or a focused field when it was last drawn:
    /// egui keeps pointer and focus per window, `input_busy` sees only the main one.
    windows_busy: bool,
    /// The ribbon of a window of panes is drawn: it has the system's title bar.
    ribbon_window: bool,
    deferred: Vec<Deferred>,
    /// Exports and imports running on another thread.
    jobs: Vec<crate::jobs::Job<files::Done>>,
    /// A project folder being read beside the window (its files or its open cache).
    reading: Option<files::Reading>,
    /// The folder of the last session whose read again a close stopped, and whether the
    /// project has unsaved changes ([`App::stop_reading`]).
    stopped_reopen: Option<(String, bool)>,
    /// Frame time and frames per second for the title bar.
    frame_stats: crate::frame_stats::FrameStats,
    /// Export whose parameters are being entered: exporter, language, text per parameter.
    export_form: Option<(openecraft_api::Exporter, Option<String>, Vec<String>)>,
    /// The file of another program whose import is being set up.
    import_form: Option<ImportForm>,
    /// Binding whose new shortcut is being recorded.
    recording: Option<&'static str>,
    show_cables: bool,
    show_numbering: bool,
    numbering_ui: numbering_ui::NumberingUi,
    check_ui: check_ui::CheckUi,
    arrange_ui: arrange_ui::ArrangeUi,
    show_xref: bool,
    find_ui: find_ui::FindUi,
    /// Pages tab grouped by structure.
    page_tree: bool,
    /// A page or section dragged in the Pages tab.
    page_drag: page_dnd::DragState,
    /// Macros, terminal strips, PLC overview, revisions.
    eng: engineering::EngineeringUi,
    macro_lib: openecraft_core::macros::MacroLibrary,
    symed: symbol_editor::SymbolEditor,
    forms_ui: forms_ui::FormsUi,
    report_blocks_ui: report_blocks_ui::ReportBlocksUi,
    report_designer_ui: report_designer_ui::ReportDesignerUi,
    harness_ui: harness_ui::HarnessUi,
    buildings_ui: buildings_ui::BuildingsUi,
    field_ui: field_ui::FieldUi,
    plugs_ui: plugs_ui::PlugsUi,
    plc_ui: plc_ui::PlcUi,
    integration_ui: integration_ui::IntegrationUi,
    process_ui: process_ui::ProcessUi,
    preplanning_ui: preplanning_ui::PreplanningUi,
    electrical_ui: electrical_ui::ElectricalUi,
    inspection_ui: inspection_ui::InspectionUi,
    singleline_ui: singleline_ui::SingleLineUi,
    languages_ui: languages_ui::LanguagesUi,
    tables_ui: tables_ui::TablesUi,
    config_ui: config_ui::ConfigUi,
    templates_ui: templates_ui::TemplatesUi,
    wizard_ui: wizard_ui::WizardUi,
    /// Wire numbering: also renumber / remove manually set numbers.
    numbering_overwrite: bool,
    page_props: Option<usize>,
    /// The pages marked in the page list with the current one.
    page_marks: navigator::PageMarks,
    /// The pages of the page list in the order of its rows, as last drawn (Shift+click).
    page_rows_shown: std::cell::RefCell<Vec<usize>>,
    /// The pages copied in the page list (Ctrl+C there).
    page_clip: Option<transfer_ui::PageClip>,
    /// Section whose properties are shown.
    section_props: Option<u64>,
    message: Option<(Message, f64)>,
    /// The messages of this session (status bar › messages).
    messages: Vec<Message>,
    title: String,
    /// Language the texts kept between frames were made in.
    shown_lang: openecraft_i18n::Lang,
    /// Project server: shared projects and locks.
    remote: crate::remote::Remote,
    /// The open project is a local copy of this server project (restored from the last
    /// session or closed on the server), not the shared project itself.
    recovery: Option<crate::startup::ServerProject>,
    /// A server project being opened at the start.
    reconnect: Option<crate::startup::Reconnect>,
    /// The server project of the address the editor was started with (`#server=…&open=…`),
    /// opened by [`App::start`] instead of what Settings › On startup says.
    link: Option<crate::startup::ServerProject>,
    /// Autodesk Vault: browsing, imports and check-ins.
    vault: crate::vault::Vault,
    vault_ui: vault_ui::VaultUi,
    /// Comments and markup.
    review_ui: review_ui::ReviewUi,
    revisions_ui: revisions_ui::RevisionsUi,
    compare_ui: compare_ui::CompareUi,
    import_preview: import_preview_ui::ImportPreviewUi,
    library_items: library_items_ui::LibraryItemsUi,
    library_sync: library_sync_ui::LibrarySyncUi,
    /// The time of the input at the last look at the library files of the project folder.
    library_polled: f64,
    /// The master library of the project just opened is to be looked at (roadmap 3.5 PR 2).
    library_master_due: bool,
    /// The master libraries read without asking (app settings, not the project).
    library_masters: library_sync_ui::MasterTrust,
    requests_ui: requests_ui::RequestsUi,
    /// Built-in and external plugins (`openecraft_api`).
    plugins: openecraft_api::Plugins,
    assistant: crate::assistant::Assistant,
    plugins_ui: plugins_ui::PluginsUi,
    /// The autosaved project and parts database (IndexedDB in the browser).
    autosave: crate::autosave::Autosave,
    /// The project folders kept on the browser's private file system (none on the desktop).
    browser: Option<crate::browser_projects::BrowserProjects>,
    /// The project is a folder of the browser's file system another tab edits: shown, not saved.
    browser_read_only: bool,
    /// The projects (their numbers) to ask what becomes of their text sizes: made before they
    /// were heights of the capitals (ISO 3098, `text_heights_window`).
    text_heights: BTreeSet<u32>,
    /// The project kept in the browser the user is asked about before it is removed.
    browser_remove: Option<crate::browser_projects::Kept>,
    /// The timer of the automatic save to the project server.
    server_auto: crate::server_save::Auto,
    /// Ribbon: active tab, customisation, key tips.
    ribbon: ribbon_ui::RibbonUi,
    /// Open page of the backstage (File tab).
    backstage: Option<crate::ribbon::Page>,
    /// File › Open lists the projects of the project server instead of the recent ones.
    open_server: bool,
    /// The recent project File › Open shows the properties of.
    open_preview: Option<String>,
    /// The entry of the backstage Up and Down moved to (index of `ribbon::backstage_entries`).
    backstage_cursor: Option<usize>,
    /// Ctrl+Tab (false) or Ctrl+Shift+Tab (true) of this frame for the tabs in front.
    tab_step: Option<(commands_ui::Tabbed, bool)>,
    /// Project files opened or saved lately (desktop), pinned ones first.
    recent: Vec<crate::recent::Recent>,
    /// File › Copy project: the number of the project it copies and the dialog.
    copy_project: Option<(u32, files::CopyProject)>,
    /// Files dropped onto a window of panes (none: the main window), opened after the frame
    /// (`App::open_dropped`), or once the project folder being read is read.
    window_drops: Vec<(Option<u32>, Vec<egui::DroppedFileHandle>)>,
    settings: settings_ui::SettingsUi,
    search: command_search::SearchUi,
    insert_center: crate::insert_center::InsertCenter,
    unplaced_cache: crate::insert_center::UnplacedCache,
    insert_catalog: crate::insert_center::CatalogCache,
    /// The symbols of a part put into the project to place it, while nothing is placed: the redo steps before them
    /// and the state of the history after them (`App::end_symbol_trial`).
    symbol_trial: Option<(openecraft_core::history::BatchMark, u64)>,
    /// Favorite and recently used plugin commands.
    plugin_cmds: crate::plugin_commands::PluginCommands,
    help: help_pane::HelpUi,
    /// The dialogs shown (Esc closes the one on top).
    dialogs: dialog::Dialogs,
    shell: ShellState,
    /// The properties of the selection in a window (F2, double click).
    props_window: bool,
    /// Where the properties window opens (top left corner).
    props_at: egui::Pos2,
    /// Tab of the symbol properties.
    props_tab: properties_panel::PropTab,
    /// Part to add to the device placed next (Insert center › Devices).
    /// The pane F6 moved to (drawn with a frame until the next click).
    focus_pane: Option<Pane>,
    /// The window that had the focus this frame (`App::window_in_use`).
    focused_window: Option<u32>,
    /// The window whose ribbon and keys are being drawn and read (`App::window_in_use`).
    drawing_window: Option<u32>,
    /// The main window comes to the front (a pane of it reached with Ctrl+F6).
    raise_main: bool,
    /// The dark theme is shown.
    dark: bool,
    /// The selection changed: navigators scroll to it (this frame).
    scroll_nav: bool,
    /// Selection and page of the last frame (to see a change).
    last_selection: (usize, Vec<u64>),
    /// The density whose sizes are applied.
    density_applied: Option<crate::style::Density>,
    contrast_applied: Option<f32>,
    /// A part dropped onto a page that is being downloaded from the parts server.
    pending_drop: Option<crate::parts_ui::PendingDrop>,
    /// A part dropped into the enclosures of the panel layout that is being downloaded
    /// from the parts server.
    pending_enclosure: Option<crate::panel_ui::PartDrop>,
    /// Updates from the releases on GitHub.
    updater: crate::updater::Updater,
    /// The versions What's new shows (indices of `whats_new::history`); empty: closed.
    whats_new: Vec<usize>,
    /// The page of the last session waiting for the project reopened at the start
    /// (`PendingPage`: that project and the page id); `None` once it is shown, another
    /// project opens, or nothing of the start is pending any more.
    pending_page: Option<crate::startup::PendingPage>,
    /// The file of the restored project when it is gone (`startup::gone`), asked once in
    /// `App::new` and told by the start.
    gone_at_start: Option<String>,
}

impl App {
    /// After the panes: what they asked for while they were drawn.
    fn run_deferred(&mut self, ctx: &egui::Context) {
        for d in std::mem::take(&mut self.deferred) {
            match d {
                Deferred::Cmd(cmd) => self.run(ctx, cmd),
                Deferred::Focus(tag, three_d) => self.focus_device(&tag, three_d),
                Deferred::Goto(page, id) => self.goto(page, id),
                Deferred::GotoPage(page, id, opened) => self.show_page(page, id, opened),
                Deferred::SecondPage(place, page) => {
                    self.open_second_page(place, page);
                }
                Deferred::Section(project, action) => self.with_project(project, |app| app.section_action(ctx, action)),
                Deferred::Select(page, ids) => self.goto_items(page, ids),
                Deferred::Show(pane) => self.show_pane(pane),
                Deferred::Window(pane) => self.open_in_window(pane),
                Deferred::Workspace(w) => self.set_workspace(w),
            }
        }
    }

    /// Has the open caches of project folders written beside the window (plan 3.27), as jobs
    /// of `ctx`: once for the process, by the program before its window opens. Never in
    /// [`App::new`]: the tests build many, and their writes stay at once.
    pub fn write_caches_beside(ctx: &egui::Context) {
        openecraft_core::store::cache::write_in_background(Some(openecraft_core::store::cache::Writer::jobs(crate::jobs::runner(ctx))));
    }

    #[allow(clippy::too_many_lines)]
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        // System fonts for scripts the bundled fonts lack, on screen and in PDF exports.
        let system_fonts = openecraft_ui::fonts::system_fallbacks();
        openecraft_ui::fonts::install(&cc.egui_ctx, &system_fonts);
        for (_, bytes) in system_fonts {
            if openecraft_pdf::pdf::set_fallback_font(bytes) {
                break;
            }
        }
        openecraft_ui::theme::follow_system(&cc.egui_ctx);
        let mut prj: Option<Project> = None;
        let mut file_name = None;
        let mut parts_db: Option<PartsDb> = None;
        let mut parts_folders: Option<crate::parts_folders::Folders> = None;
        // A web editor starts with the servers its operator set (config.js).
        let mut server_url: Option<String> = openecraft_ui::io::site_server("partsServer");
        let mut eplan_url: Option<String> = None;
        let mut server_kind: Option<PortalKind> = None;
        let mut remote = crate::remote::Remote::default();
        if let Some(url) = openecraft_ui::io::site_server("projectServer") {
            remote.url = url;
        }
        let mut vault = crate::vault::Vault::default();
        let mut master_data: Option<String> = None;
        let mut macro_lib = None;
        let mut stored_templates: Vec<Project> = Vec::new();
        let mut disabled_plugins: Vec<String> = Vec::new();
        let mut trusted_masters = std::collections::BTreeSet::new();
        let mut plugin_folders: Vec<String> = Vec::new();
        let mut language: Option<String> = None;
        let mut shortcuts = crate::shortcuts::Shortcuts::default();
        let mut gestures = crate::gestures::Gestures::default();
        let mut layouts: Vec<crate::workspaces::Layout> = Vec::new();
        let mut projects_ui = projects_ui::ProjectsUi::default();
        let mut dock = None;
        let mut recent: Vec<crate::recent::Recent> = Vec::new();
        let mut recent_templates: Vec<String> = Vec::new();
        let mut shell = ShellState::default();
        let mut ribbon = ribbon_ui::RibbonUi::default();
        let mut insert_center = crate::insert_center::InsertCenter::default();
        let mut plugin_cmds = crate::plugin_commands::PluginCommands::default();
        let mut assistant = crate::assistant::Settings::default();
        let mut plc = simulation_ui::StoredPlc::default();
        let mut stored = false;
        let mut recovery = None;
        let mut tracked = None;
        let mut foreign_copy = false;
        let mut refused = None;
        if let Some(storage) = cc.storage {
            stored = storage.get_string("file_name").is_some();
            language = stored::get(storage, openecraft_ui::language::STORAGE_KEY);
            // Packed; stores written before have the plain project.
            let packed = storage.get_string("project_packed").filter(|s| !s.is_empty());
            let unpacked = packed.as_deref().map(openecraft_core::archive::unpack);
            refused = unpacked.as_ref().and_then(|r| r.as_ref().err().cloned());
            prj = unpacked.and_then(Result::ok).or_else(|| stored::get_as(storage, "project", |text| Project::from_json(text).ok()));
            // A copy that cannot be read (a newer format) leaves the demo: saving it must not replace
            // the file, and the copy stays for the version that wrote it.
            foreign_copy = packed.is_some() && prj.is_none();
            file_name = stored::get(storage, "file_name").flatten().filter(|_| !foreign_copy);
            tracked = stored::get(storage, TRACKED_KEY).flatten();
            parts_db = stored::get_as(storage, "parts_db", PartsDb::from_json);
            parts_folders = stored::get(storage, crate::parts_folders::KEY);
            let default_parts = openecraft_client::Endpoint::default().url;
            server_url = openecraft_ui::io::site_or_stored(server_url, stored::get(storage, "parts_server_url"), &default_parts);
            eplan_url = stored::get(storage, "eplan_portal_url");
            server_kind = stored::get(storage, "parts_server_kind");
            macro_lib = stored::get_as(storage, "macros", |text| openecraft_core::macros::MacroLibrary::from_json(text).ok());
            stored_templates = stored::get_as(storage, templates_ui::STORAGE_KEY, |text| serde_json::from_str(text).ok()).unwrap_or_default();
            recent_templates = stored::get(storage, crate::recent::TEMPLATES_KEY).unwrap_or_default();
            if let Some(db) = stored::get_as(storage, "project_database", |text| openecraft_core::projects::Database::from_json(text).ok()) {
                projects_ui.db = db;
            }
            disabled_plugins = stored::get(storage, plugins_ui::STORAGE_KEY).unwrap_or_default();
            trusted_masters = stored::get(storage, library_sync_ui::TRUSTED_KEY).unwrap_or_default();
            plugin_folders = stored::get(storage, plugins_ui::FOLDERS_KEY).unwrap_or_default();
            if let Some(stored) = stored::get(storage, crate::shortcuts::STORAGE_KEY) {
                shortcuts = crate::shortcuts::Shortcuts::from_storage(&stored);
            }
            if let Some(stored) = stored::get(storage, crate::gestures::STORAGE_KEY) {
                gestures = crate::gestures::Gestures::from_storage(&stored);
            }
            layouts = stored::get(storage, crate::workspaces::STORAGE_KEY).unwrap_or_default();
            dock = storage.get_string(crate::dock::STORAGE_KEY).and_then(|s| crate::dock::from_json(&s));
            recent = crate::recent::load(stored::get(storage, crate::recent::KEY), stored::get(storage, RECENT_KEY));
            shell = stored::get(storage, UI_KEY).unwrap_or_default();
            if let Some(c) = storage.get_string(crate::ribbon::STORAGE_KEY).and_then(|s| crate::ribbon::Custom::from_json(&s).ok()) {
                ribbon.custom = c;
            }
            insert_center = stored::get(storage, crate::insert_center::STORAGE_KEY).unwrap_or_default();
            plugin_cmds = stored::get(storage, crate::plugin_commands::STORAGE_KEY).unwrap_or_default();
            assistant = stored::get(storage, crate::assistant::STORAGE_KEY).unwrap_or_default();
            plc = stored::get(storage, simulation_ui::PLC_KEY).unwrap_or_default();
            let default_projects = openecraft_client::ProjectEndpoint::default().url;
            let preset = openecraft_ui::io::site_server("projectServer");
            if let Some(url) = openecraft_ui::io::site_or_stored(preset, stored::get(storage, "project_server_url"), &default_projects) {
                remote.url = url;
            }
            if let Some(user) = stored::get::<String>(storage, "project_server_user").filter(|u| !u.is_empty()) {
                remote.user = user;
            }
            // The restored project is only a copy of the server project of the last session.
            recovery = stored::get::<Option<crate::startup::ServerProject>>(storage, SERVER_PROJECT_KEY).flatten().filter(|_| file_name.is_none());
            master_data = stored::get::<String>(storage, parts_import_ui::MASTER_DATA_KEY).filter(|d| !d.is_empty());
            if let Some(url) = stored::get(storage, "vault_url") {
                vault.url = url;
            }
            if let Some(name) = stored::get::<String>(storage, "vault_name").filter(|n| !n.is_empty()) {
                vault.vault_name = name;
            }
            if let Some(user) = stored::get(storage, "vault_user") {
                vault.user = user;
            }
        }
        shell.migrate_wheel_source_policy();
        shell.migrate_density();
        shell.migrate_update_check();
        shell.migrate_startup();
        openecraft_i18n::init(language.as_deref());
        openecraft_ui::fonts::follow_language(&cc.egui_ctx);
        let parts_db = parts_db.unwrap_or_default();
        // In the browser the project goes to a folder on its private file system (none on the desktop).
        let folder = crate::autosave::folder::Folder::start(&cc.egui_ctx);
        // The parts database in parts folders; the first start of this version moves the stored one there.
        let parts_folders = crate::parts_folders::PartsFolders::start(&cc.egui_ctx, parts_folders);
        let mut autosave = crate::autosave::Autosave::start(stored::app_store(), &cc.egui_ctx, &parts_db).with_folder(folder).with_parts_folders(parts_folders);
        let browser = crate::browser_projects::BrowserProjects::start(&cc.egui_ctx);
        autosave.foreign_copy = foreign_copy;
        autosave.refused = refused.filter(|_| foreign_copy);
        let mut parts_ui = PartsUi::default();
        if let Some(url) = server_url {
            parts_ui.server.set_url_of(PortalKind::OpenECraft, url);
        }
        if let Some(url) = eplan_url {
            parts_ui.server.set_url_of(PortalKind::Eplan, url);
        }
        parts_ui.server.set_kind(server_kind.unwrap_or_default());
        let prj = prj.unwrap_or_else(sample::demo_project);
        let unsaved = shell.dirty;
        let closed = shell.closed && !unsaved;
        let workspace = Workspace::from_key(&shell.workspace).unwrap_or(Workspace::Schematic);
        let dock = dock.unwrap_or_else(|| crate::dock::default_tree_for(workspace));
        let docks: HashMap<Workspace, egui_tiles::Tree<Pane>> =
            shell.docks.iter().filter_map(|(k, json)| Some((Workspace::from_key(k)?, crate::dock::from_json(json)?))).filter(|(w, _)| *w != workspace).collect();
        // The tools of the AI assistant beside the commands keep their names.
        let mut plugins = openecraft_session::worker::plugins(Some(openecraft_ui::io::today));
        plugins.load_env();
        for folder in &plugin_folders {
            plugins.load_dir(std::path::Path::new(folder));
        }
        for id in &disabled_plugins {
            plugins.set_enabled(id, false);
        }
        let first_start = !shell.started && !stored;
        let whats_new = whats_new::at_start(first_start, &shell.seen_version);
        let mut app = App {
            session: Session::new(prj, file_name),
            projects: Default::default(),
            parked: Vec::new(),
            current: crate::projects::MAIN,
            opened: None,
            editor: {
                let mut editor = Editor::default();
                editor.shortcuts = shortcuts;
                editor.gestures = gestures;
                editor
            },
            page_copy: Default::default(),
            io: FileIo::default(),
            dock,
            docks,
            floating: Vec::new(),
            raise: None,
            peek: crate::dock::Peek::default(),
            dock_rect: egui::Rect::NOTHING,
            raise_window: None,
            cross: cross_select_ui::CrossState::default(),
            window_placed: HashMap::new(),
            monitor_setups: Default::default(),
            main_window: pane_windows_ui::MainWindow::new(cc.storage),
            own_windows: false,
            decorated: !openecraft_ui::io::OWN_TITLE_BAR,
            graphics: None,
            driver_frame: false,
            active_doc: Pane::Page,
            active_pane: None,
            page_tabs: Vec::new(),
            views: Default::default(),
            lib_filter: String::new(),
            devices_pane: Default::default(),
            connections_pane: Default::default(),
            cables_pane: Default::default(),
            report_filter: String::new(),
            rename_device: None,
            rename_cable: None,
            replace_symbol: None,
            format: None,
            released: None,
            bug_report: Default::default(),
            bug_report_wanted: false,
            bug_report_about: None,
            parts_import: None,
            master_data: master_data.filter(|_| openecraft_ui::io::has_file_system()).map(|d| (std::path::PathBuf::from(&d), std::sync::Arc::new(std::sync::Mutex::new(openecraft_edz::master_data::MasterData::new(d))))),
            work_area: String::new(),
            structure_ui: Default::default(),
            properties_ui: Default::default(),
            projects_ui,
            pages_ui: Default::default(),
            show_reports: false,
            report_kind: ReportKind::DeviceList.into(),
            show_project: false,
            parts_db,
            parts_ui,
            workspace,
            panel_ui: PanelUi::default(),
            view_copy: Default::default(),
            wiring_ui: WiringUi::default(),
            simulation: Default::default(),
            lighting: Default::default(),
            mounting_ui: MountingUi::default(),
            show_help: false,
            show_shortcuts: false,
            layouts,
            layout_name: None,
            layout_description: String::new(),
            manage_layouts: None,
            discard: Default::default(),
            upgrade: Default::default(),
            raised: Vec::new(),
            closing: false,
            closed,
            shutdown: None,
            confirm_delete_page: None,
            maintenance: None,
            pick_folder: None,
            web_target: None,
            web_saving: None,
            confirm_remove_layout: None,
            pending_example: None,
            example: None,
            routing_worker: openecraft_ui::io::RoutingWorker::start(&cc.egui_ctx),
            routing_search: 0,
            job_worker: openecraft_ui::io::JobWorker::new(&cc.egui_ctx),
            in_dock: false,
            windows_busy: false,
            ribbon_window: false,
            deferred: Vec::new(),
            jobs: Vec::new(),
            reading: None,
            stopped_reopen: None,
            frame_stats: crate::frame_stats::FrameStats::default(),
            export_form: None,
            import_form: None,
            recording: None,
            show_cables: false,
            show_numbering: false,
            numbering_ui: Default::default(),
            check_ui: Default::default(),
            arrange_ui: Default::default(),
            show_xref: false,
            find_ui: Default::default(),
            page_tree: false,
            page_drag: Default::default(),
            eng: Default::default(),
            macro_lib: macro_lib.unwrap_or_default(),
            symed: Default::default(),
            forms_ui: Default::default(),
            report_blocks_ui: Default::default(),
            report_designer_ui: Default::default(),
            harness_ui: Default::default(),
            buildings_ui: Default::default(),
            field_ui: Default::default(),
            plugs_ui: Default::default(),
            plc_ui: Default::default(),
            integration_ui: Default::default(),
            process_ui: Default::default(),
            preplanning_ui: Default::default(),
            electrical_ui: Default::default(),
            inspection_ui: Default::default(),
            singleline_ui: Default::default(),
            languages_ui: Default::default(),
            tables_ui: Default::default(),
            config_ui: Default::default(),
            templates_ui: templates_ui::TemplatesUi { recent: recent_templates, ..templates_ui::TemplatesUi::new(stored_templates) },
            wizard_ui: Default::default(),
            numbering_overwrite: false,
            page_props: None,
            page_marks: Default::default(),
            page_rows_shown: Default::default(),
            page_clip: None,
            section_props: None,
            message: None,
            messages: Vec::new(),
            title: String::new(),
            shown_lang: openecraft_i18n::lang(),
            remote,
            recovery,
            reconnect: None,
            link: None,
            vault,
            vault_ui: Default::default(),
            review_ui: Default::default(),
            revisions_ui: Default::default(),
            compare_ui: Default::default(),
            import_preview: Default::default(),
            library_items: Default::default(),
            library_sync: Default::default(),
            library_polled: 0.0,
            library_master_due: false,
            library_masters: library_sync_ui::MasterTrust { trusted: trusted_masters, asking: None },
            requests_ui: Default::default(),
            plugins,
            assistant: crate::assistant::Assistant::new(assistant),
            plugins_ui: plugins_ui::PluginsUi::with_folders(plugin_folders),
            autosave,
            browser,
            browser_read_only: false,
            text_heights: BTreeSet::new(),
            browser_remove: None,
            server_auto: crate::server_save::Auto::default(),
            ribbon,
            backstage: None,
            open_server: false,
            open_preview: None,
            backstage_cursor: None,
            tab_step: None,
            recent,
            copy_project: None,
            window_drops: Vec::new(),
            settings: Default::default(),
            search: Default::default(),
            insert_center,
            unplaced_cache: Default::default(),
            insert_catalog: Default::default(),
            symbol_trial: None,
            plugin_cmds,
            help: Default::default(),
            dialogs: Default::default(),
            shell,
            props_window: false,
            props_at: egui::Pos2::ZERO,
            props_tab: Default::default(),
            focus_pane: None,
            focused_window: None,
            drawing_window: None,
            raise_main: false,
            scroll_nav: false,
            last_selection: (0, Vec::new()),
            density_applied: None,
            contrast_applied: None,
            pending_drop: None,
            pending_enclosure: None,
            updater: crate::updater::Updater::default(),
            whats_new,
            pending_page: None,
            gone_at_start: None,
            dark: cc.egui_ctx.theme() == egui::Theme::Dark,
        };
        app.panel_ui.prefs_3d = app.shell.view_3d;
        // A PLC outside the simulation is talked to beside the window.
        (app.simulation.sim.plc, app.simulation.allowed) = (plc.choice, plc.allowed);
        app.simulation.sim.set_runner(crate::jobs::runner(&cc.egui_ctx));
        crate::style::apply(&cc.egui_ctx);
        app.remote.attach(&cc.egui_ctx);
        // A split project: its files as the last run read them tell what another
        // program changed while the app was closed (a `git pull`). Without unsaved
        // changes the project is read again, so that it shows them.
        app.session.restore_tracked(tracked);
        // Asked once: on an offline network drive every question can take long.
        app.gone_at_start = app.restored_gone();
        let gone = app.gone_at_start.clone();
        let there = |f: &String| gone.as_deref() != Some(f.as_str());
        if unsaved {
            app.session.mark_unsaved();
            // The folder as it is on disk is what the recovered changes are written against.
            if let Some(path) = app.session.file_name.clone().filter(|f| openecraft_core::store::layout::is_manifest(std::path::Path::new(f)) && there(f)) {
                app.reopen_folder(&cc.egui_ctx, path, true);
            }
        } else if let Some(path) = app.session.file_name.clone().filter(|f| io::is_split(f) && there(f)) {
            match openecraft_core::store::split_folder::open_tracked(std::path::Path::new(&path)) {
                Ok((prj, conv, read)) => {
                    let (name, keep) = (path.clone(), files::Keep::Backup(path.clone(), Vec::new()));
                    let open = Box::new(move |app: &mut App, _: &egui::Context| app.session.replace(prj, Some(path), Some(read)));
                    app.ask_upgrade(&cc.egui_ctx, files::Upgrade { name, conv, keep, question: String::new(), note: None, handle: None, open, decline: App::detach });
                }
                // A newer format, say: the copy of the last session is not attached to it.
                Err(e) => {
                    app.session.file_name = None;
                    app.notify_failure(&cc.egui_ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&path)), e);
                }
            }
        } else if let Some(path) = app.session.file_name.clone().filter(|f| openecraft_core::store::layout::is_manifest(std::path::Path::new(f)) && there(f)) {
            // A project folder is read again, so that it is saved per operation from the start.
            app.reopen_folder(&cc.egui_ctx, path, false);
        }
        // The recovery copy is attached to a project file of an older format, or with unsaved
        // changes to a split project of one (a clean one was read again above): saving
        // writes over it.
        if let Some(path) = app.session.file_name.clone().filter(|f| (unsaved || !io::is_split(f)) && there(f)) {
            match older_file(&path) {
                Ok(Some((conv, read))) => {
                    let keep = files::Keep::Backup(path.clone(), read);
                    let up = files::Upgrade { name: path, conv, keep, question: String::new(), note: None, handle: None, open: Box::new(|_, _| {}), decline: App::detach };
                    app.ask_upgrade(&cc.egui_ctx, up);
                }
                Ok(None) => {}
                // Its format is not known: the copy is not attached to it.
                Err(e) => {
                    app.detach();
                    app.notify_failure(&cc.egui_ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&path)), e);
                }
            }
        }
        app.mounting_ui.active = workspace == Workspace::Mounting;
        app.assistant.load_secrets(&cc.egui_ctx);
        app.ribbon.follow_workspace(workspace);
        app.shell.windows.tidy(&app.dock);
        app.views.stored = app.shell.page_views.clone();
        // A stored tree that could not be read is the default one, which has them.
        app.shell.hidden.tidy(&app.dock);
        app.active_doc = crate::dock::panes(&app.dock).into_iter().find(|p| p.is_document()).unwrap_or(Pane::Page);
        app.shell.started = true;
        app.shell.seen_version = whats_new::VERSION.to_string();
        // In the background: without a connection nothing waits for it.
        if let Some(policy) = crate::updater::policy_at_start(app.shell.updates) {
            let wish = policy.wish(false, &app.shell.skipped_version);
            app.updater.start(&cc.egui_ctx, false, wish);
        }
        // On the desktop the stored values are there at once.
        app.autosave.poll(&mut app.session, &mut app.parts_db);
        app.tell_refused_copy(&cc.egui_ctx);
        let notes = openecraft_panes::io::take_settings_notes();
        if !notes.is_empty() {
            let text = tr("Not every setting of the settings files of this computer could be read").to_string();
            app.post(&cc.egui_ctx, Message { text, detail: notes.join("\n"), level: crate::style::Level::Warning });
        }
        app
    }

    /// Tells that the recovery copy of the last session could not be read (`Autosave::refused`).
    fn tell_refused_copy(&mut self, ctx: &egui::Context) {
        if let Some(error) = self.autosave.refused.take() {
            self.notify_failure(ctx, tr("The recovery copy of the last session could not be opened; it is kept until the open project changes."), error);
        }
    }

    /// The server project of the address the editor was started with
    /// (`openecraft_core::share::server_project_of`), which [`App::start`] opens, or the
    /// server address of the link that is not one the editor opens
    /// (`openecraft_core::share::server_address`), which is told.
    pub fn link(mut self, ctx: &egui::Context, link: Option<Result<crate::startup::ServerProject, String>>) -> Self {
        match link {
            Some(Ok(project)) => self.link = Some(project),
            Some(Err(server)) => self.notify_error(ctx, tr_fmt!("The project of the link could not be opened: {}", server)),
            None => {}
        }
        self
    }

    /// Opens the wiring assistant instead of the schematic and a project file, e.g. one
    /// double-clicked in the file manager (desktop), or the server project of a link
    /// ([`App::link`]); without either what Settings › On startup says. A link skips the
    /// startup settings: the project of the last session is not opened on the server
    /// first, so that only one project is being opened. `system_title_bar`: the main
    /// window was opened with the frame of the system (`--system-title-bar`).
    pub fn start(mut self, wiring: bool, system_title_bar: bool, file: Option<String>) -> Self {
        if wiring {
            self.set_workspace(Workspace::Wiring);
            self.shell.tablet_once = true;
        }
        if system_title_bar {
            self.keep_system_title_bar();
        }
        // Changes discarded when the app was closed are not unsaved work to keep.
        let discarded = std::mem::take(&mut self.shell.discarded);
        self.open_first(file, discarded);
        self.autosave.started(&self.session);
        self.remote.restore_sign_in();
        self
    }

    /// What the start opens: the file of the command line, the project of a link, else what
    /// Settings › On startup chose.
    fn open_first(&mut self, file: Option<String>, discarded: bool) {
        let unsaved = self.session.dirty() && !discarded;
        // A restored project whose file is gone is let go of whichever way the start goes
        // on, so that nothing is saved to where it was.
        let gone = self.let_go_gone(unsaved);
        match (file, self.link.take()) {
            (Some(path), _) => {
                self.tell_gone(gone.as_deref(), unsaved, false);
                self.open_at_start(crate::startup::Target::File(path));
            }
            (None, Some(project)) => {
                self.tell_gone(gone.as_deref(), unsaved, false);
                self.open_at_start(crate::startup::Target::Server(project));
            }
            (None, None) => self.apply_startup(unsaved, gone),
        }
    }

    fn apply_startup(&mut self, unsaved: bool, gone: Option<String>) {
        use crate::startup::{Action, PendingPage, Reopen, Startup, Target};
        // The user's value, the user's choice in Settings, then the workstation and the company.
        let startup = crate::startup::effective(&self.shell.startup, self.shell.startup_chosen, &Reopen::installed());
        let action = match crate::startup::plan(&startup, self.session.file_name.as_deref(), self.recovery.as_ref()) {
            // The specific project of the start is the restored one that is gone: it is not
            // opened again, its unsaved changes stay as they are.
            Action::Open(Target::File(p)) if gone.as_deref() == Some(p.as_str()) => Action::Keep,
            action => action,
        };
        // A restored copy that is gone without unsaved changes was closed (`let_go_gone`):
        // there is nothing to keep or to show behind the welcome page.
        let empty = gone.is_some() && !unsaved && matches!(action, Action::Keep | Action::ShowStart);
        self.tell_gone(gone.as_deref(), unsaved, empty);
        if empty {
            return;
        }
        // The page of the last session belongs to the project reopened now and to no other.
        if startup == Startup::ReopenLast && crate::startup::reopen_page_setting() && self.shell.last_page != 0 {
            let of = match &action {
                Action::Open(target) => target.clone(),
                _ => Target::File(self.session.file_name.clone().unwrap_or_default()),
            };
            self.pending_page = Some(PendingPage { of, page: self.shell.last_page });
        }
        // The restored copy shows its page now: kept, or while the server project is opened
        // (it has the page ids of the server project; the server's answer shows it again).
        if let Some(page) = self.pending_page.as_ref().map(|p| p.page) {
            self.show_last_page(page);
        }
        // The dialogs of the last session open again over the project reopened now, not over
        // the demo that stands in for a stored copy that could not be read.
        let stand_in = matches!(action, Action::Keep) && self.autosave.keeps_stored(&self.session);
        if startup == Startup::ReopenLast && !stand_in && crate::startup::reopen_dialogs_setting() {
            let kept = dialog::Kept::restored(&self.shell.open_dialogs);
            self.reopen_dialogs(&kept);
        }
        match action {
            Action::Keep => {}
            Action::ShowStart => {
                // Unsaved work of the last session stays open behind the welcome page;
                // otherwise no project is open until one is chosen there.
                if unsaved {
                    self.show_welcome();
                    self.remote.list();
                } else {
                    self.close_project();
                }
            }
            Action::ShowServer => {
                // Unsaved work of the last session stays; otherwise no project of it is open.
                if !unsaved {
                    self.replace_project(self.new_project(), None);
                }
                self.show_pane(Pane::Tool(ToolPane::ProjectServer));
                self.remote.list();
            }
            Action::Open(target) => {
                self.open_at_start(target);
                // The server project is known by the server it is opened on.
                if let (Some(PendingPage { of: Target::Server(of), .. }), Some(r)) = (&mut self.pending_page, &self.reconnect) {
                    of.url = r.project.url.clone();
                }
            }
        }
    }

    /// The file, folder or split project of the restored project when it is gone (only a
    /// file missing from a folder that is there, `startup::gone`).
    fn restored_gone(&self) -> Option<String> {
        crate::startup::gone(self.session.file_name.as_deref(), look_at).map(str::to_string)
    }

    /// Lets go of the restored project whose file is gone (`gone_at_start`): without unsaved
    /// changes it is closed, unsaved changes stay open detached from it (Save asks where
    /// to). Returns the file.
    fn let_go_gone(&mut self, unsaved: bool) -> Option<String> {
        let path = self.gone_at_start.take()?;
        // A question about upgrading the file that is gone has nothing to write over.
        self.upgrade.cancel();
        if unsaved {
            self.detach();
        } else {
            self.close_project();
        }
        Some(path)
    }

    /// Tells that the file `gone` of the restored project is gone, by what follows: its
    /// unsaved changes stay open, the editor starts without a project (`empty`), or another
    /// project opens.
    fn tell_gone(&mut self, gone: Option<&str>, unsaved: bool, empty: bool) {
        let Some(path) = gone else { return };
        let name = io::short_name(path);
        let text = match (unsaved, empty) {
            (true, _) => tr_fmt!("{} of the last session is gone; its unsaved changes stay open, Save asks where to keep them.", name),
            (false, true) => tr_fmt!("{} of the last session is gone; OpenECraft starts without a project.", name),
            (false, false) => tr_fmt!("{} of the last session is gone.", name),
        };
        self.post_at(0.0, Message { text, detail: path.to_string(), level: crate::style::Level::Warning });
    }

    /// The page of the last session waiting for the project `opened` (`pending_page`),
    /// taken; for any other project it is dropped.
    fn take_pending_page(&mut self, opened: &crate::startup::Target) -> Option<u64> {
        crate::startup::PendingPage::take_for(&mut self.pending_page, opened)
    }

    /// The dialogs open now that the next start can open again (`dialog::Kept`).
    fn kept_dialogs(&self) -> Vec<dialog::Kept> {
        use dialog::Kept;
        let mut out = Vec::new();
        if self.settings.open {
            out.push(Kept::Settings(self.settings.node));
        }
        if self.show_project {
            out.push(Kept::ProjectProperties);
        }
        if let Some(id) = self.section_props {
            out.push(Kept::SectionProperties(id));
        }
        if self.numbering_ui.show_devices {
            out.push(Kept::DeviceNumbering);
        }
        if self.numbering_ui.show_pages {
            out.push(Kept::RenumberPages);
        }
        if self.maintenance.is_some() {
            out.push(Kept::ProjectMaintenance);
        }
        out
    }

    /// Opens the dialogs `kept` of the last session; the properties of a section that is
    /// gone stay closed.
    fn reopen_dialogs(&mut self, kept: &[dialog::Kept]) {
        use dialog::Kept;
        for k in kept {
            match *k {
                Kept::Settings(node) => {
                    self.settings.open = true;
                    self.settings.node = node;
                }
                Kept::ProjectProperties => self.show_project = true,
                Kept::SectionProperties(id) => {
                    if openecraft_core::sections::get(&self.session.prj, id).is_some() {
                        self.section_props = Some(id);
                    }
                }
                Kept::DeviceNumbering => self.open_device_numbering(),
                Kept::RenumberPages => self.numbering_ui.show_pages = true,
                Kept::ProjectMaintenance => self.open_maintenance(),
            }
        }
    }

    /// Shows the page with the id `page` of the open project, when it has one. Not
    /// `goto_page`: the start keeps the workspace it chose (`--wiring`).
    fn show_last_page(&mut self, page: u64) {
        if let Some(i) = crate::startup::last_page(&self.session.prj, page) {
            self.session.page = i;
        }
    }

    /// Opens a project at the start; the project restored from the last session may
    /// have unsaved changes, the discard dialog asks first. A question about upgrading the
    /// restored project is dropped: another one is opened.
    fn open_at_start(&mut self, target: crate::startup::Target) {
        self.upgrade.cancel();
        match target {
            crate::startup::Target::File(path) => {
                if let Some(Replace::Path(path)) = self.discard.request(self.session.dirty(), Replace::Path(path)) {
                    // The start's choice does not wait for the folder of the last session
                    // read again, which a share that stopped answering holds up for ever.
                    self.let_go_reopen();
                    // As before the frame: a file that cannot be read is logged.
                    if let Err(e) = self.io.open_path(&path, Purpose::Project) {
                        log::error!("Could not read {path}: {e}");
                    }
                }
            }
            crate::startup::Target::Server(mut project) => {
                if !project.url.trim().is_empty() {
                    self.remote.select_server(&project.url);
                }
                project.url = self.remote.url.clone();
                let name = project.name.clone();
                self.reconnect = Some(crate::startup::Reconnect { project, state: crate::startup::ReconnectState::Connecting, ask_name: false });
                if let Some(Replace::Shared(name)) = self.discard.request(self.session.dirty(), Replace::Shared(name)) {
                    self.remote.open(&name);
                }
            }
        }
    }

    /// Where the open project comes from and where Save puts it.
    fn origin(&self) -> crate::startup::Origin<'_> {
        use crate::startup::Origin;
        if let Some(sh) = &self.remote.shared {
            Origin::Server { url: &self.remote.url, name: &sh.name, link: self.remote.link }
        } else if let Some(f) = &self.session.file_name {
            Origin::File(f)
        } else if let Some(p) = &self.recovery {
            Origin::Recovery(p)
        } else {
            Origin::New
        }
    }

    /// The reports of the registry (built-in and of plugins) and of the project: id and title.
    /// The reports a search finds (all for an empty one), with their titles. They are those of
    /// the analysis, which took them from `Plugins::reports_of` once: this is called every frame.
    fn report_list(&self, query: &str) -> Vec<(ReportId, String)> {
        self.session.analysis.reports().iter().map(|r| (r, text(&r.title).to_string())).filter(|(r, t)| r.matches(t, query)).map(|(r, t)| (ReportId::new(&r.name), t)).collect()
    }

    /// Title of a report: from the registry, otherwise of the built-in kind or the name.
    pub(super) fn report_title(&self, id: ReportId) -> String {
        self.session.analysis.reports().iter().find(|r| r.name == id.as_str()).or_else(|| self.plugins.report(id.as_str())).map(|r| text(&r.title).to_string()).unwrap_or_else(|| id.title())
    }

    /// The project folder of the last run read again at the start; `unsaved`: the project
    /// restored has changes the folder lacks, which the next commit writes. A folder that
    /// fails to open (a damaged or half-merged file) is named and the project is detached
    /// from it: it holds the folder as it was before, so a Save would write the stale copy
    /// over what the merge brought; Save asks for a new place.
    /// Read beside the window ([`App::read_folder`]), then [`App::reopened_folder`].
    fn reopen_folder(&mut self, ctx: &egui::Context, path: String, unsaved: bool) {
        self.read_folder(ctx, path, files::AfterReading::Reopened { unsaved });
    }

    /// The project folder `path` of [`App::reopen_folder`] was read: `result`.
    pub(super) fn reopened_folder(&mut self, ctx: &egui::Context, path: String, unsaved: bool, result: Result<io::Opened, String>) {
        match result {
            Ok(loaded) => {
                let merged = io::changed_note(&loaded.project, &loaded.changed);
                let (conv, project, name, keep) = (loaded.conversion, loaded.project, path.clone(), files::Keep::Backup(path.clone(), Vec::new()));
                let open = Box::new(move |app: &mut App, ctx: &egui::Context| {
                    if unsaved {
                        app.session.attach_store_to(project);
                    } else {
                        app.session.replace(project, Some(path), None);
                    }
                    if let Some(merged) = merged {
                        app.notify_warning(ctx, merged);
                    }
                });
                self.ask_upgrade(ctx, files::Upgrade { name, conv, keep, question: String::new(), note: None, handle: None, open, decline: App::detach });
            }
            Err(e) => {
                self.session.file_name = None;
                self.session.attach_store();
                self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&path)), e);
            }
        }
    }

    /// Reads the project file `path` to open it; a file that cannot be read is told.
    fn open_path(&mut self, ctx: &egui::Context, path: &str) {
        self.fold_projects();
        if let Err(e) = self.io.open_path(path, Purpose::Project) {
            self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(path)), e);
        }
    }

    /// The project restored at the start stays unsaved, detached from its file or folder
    /// of an older format that the user did not agree to upgrade: Save asks for a place.
    fn detach(&mut self) {
        self.session.file_name = None;
        self.session.attach_store();
        self.session.mark_unsaved();
    }

    fn notify(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.post(ctx, Message { text: msg.into(), ..Default::default() });
    }

    /// A message of something done (saved, opened, exported).
    fn notify_ok(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.post(ctx, Message { text: msg.into(), detail: String::new(), level: crate::style::Level::Ok });
    }

    /// A message of something done only in part.
    fn notify_warning(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.post(ctx, Message { text: msg.into(), detail: String::new(), level: crate::style::Level::Warning });
    }

    /// A message of something that failed.
    fn notify_error(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.post(ctx, Message { text: msg.into(), detail: String::new(), level: crate::style::Level::Error });
    }

    /// Tells the notes, the failed save and the files changed by another program of the
    /// last commit.
    fn tell_session_notes(&mut self, ctx: &egui::Context) {
        for note in self.session.take_notes() {
            self.notify_warning(ctx, note);
        }
        if let Some(e) = self.session.take_save_error() {
            self.notify_error(ctx, tr_fmt!("The changes could not be saved: {}", e));
        }
        let foreign = self.session.take_store_foreign();
        if foreign > 0 {
            self.notify_warning(ctx, tr_fmt!("Another program changed files of the project meanwhile ({}): they were kept and your changes to them are not written; open the project again to see them", foreign));
        }
    }

    /// A failure told in a plain sentence, the technical `detail` on hover.
    fn notify_failure(&mut self, ctx: &egui::Context, msg: impl Into<String>, detail: impl Into<String>) {
        self.post(ctx, Message { text: msg.into(), detail: detail.into(), level: crate::style::Level::Error });
    }

    fn post(&mut self, ctx: &egui::Context, msg: Message) {
        self.post_at(ctx.input(|i| i.time), msg);
    }

    /// [`App::post`] at the time `time` of the input (0 before the first frame).
    fn post_at(&mut self, time: f64, msg: Message) {
        self.messages.push(msg.clone());
        if self.messages.len() > 50 {
            self.messages.remove(0);
        }
        self.message = Some((msg, time));
    }

    /// Every action that replaces the project (or closes the window) comes here: with
    /// unsaved changes the discard dialog asks first.
    fn request_replace(&mut self, ctx: &egui::Context, r: Replace) {
        // A server or vault project replaces the main project: it comes to the front, so
        // the question about unsaved changes and a save before it are about that project.
        if matches!(r, Replace::Shared(_) | Replace::Copy | Replace::Vault(_)) {
            self.projects.focus(&self.shell.windows, None);
            self.activate(crate::projects::MAIN);
        }
        self.fold_projects();
        let close = matches!(r, Replace::Close { .. });
        let dirty = self.session.dirty() || (close && self.parked.iter().any(|p| p.session.dirty()));
        if let Some(r) = self.discard.request(dirty, r) {
            self.perform(ctx, r);
        } else if close {
            // The question is drawn in place of the window of a read, which may never end.
            self.stop_reading(ctx);
        }
    }

    /// Runs an action the user agreed to (or one that drops no changes).
    fn perform(&mut self, ctx: &egui::Context, r: Replace) {
        match r {
            Replace::Cmd(cmd) => self.exec(ctx, cmd),
            Replace::Project(prj, file) => self.replace_project(*prj, file),
            Replace::Template(prj, template) => {
                crate::recent::remember_template(&mut self.templates_ui.recent, &template);
                self.replace_project(*prj, None);
            }
            Replace::Path(path) => {
                self.open_path(ctx, &path);
                self.backstage = None;
            }
            Replace::Browser(manifest) => {
                if let Some(Err(e)) = self.browser.as_mut().map(|b| b.open(std::path::Path::new(&manifest))) {
                    self.notify_failure(ctx, tr("The project folder could not be opened in the browser."), e);
                }
                self.backstage = None;
            }
            Replace::Dropped(project, path, file) => {
                // The project of the window it was dropped onto, whichever is in front when
                // the file has been read.
                if let Err(e) = self.io.open_dropped(ctx, &path, file, Purpose::Dropped(project)) {
                    self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&path)), e);
                }
                self.backstage = None;
            }
            Replace::Shared(name) => self.remote.open(&name),
            Replace::Copy => self.remote.copy(),
            Replace::Vault(file) => self.vault.download(*file, crate::vault::Use::Project),
            Replace::Close { restart } => {
                self.activate(crate::projects::MAIN);
                self.updater.restart = restart;
                self.keep_reopen_folder();
                if self.shutdown.is_none() {
                    // Unsaved changes here were discarded in the dialog.
                    self.shell.discarded = self.session.dirty();
                    // The open caches of the projects of the other windows are written too.
                    let others: Vec<&crate::session::Session> = self.parked.iter().map(|p| &p.session).collect();
                    self.shutdown = Some(crate::shutdown::Shutdown::start(&mut self.autosave, &self.session, &others, &self.parts_db, &self.macro_lib, ctx));
                }
            }
        }
    }

    /// An empty project with the user's defaults for new projects.
    fn new_project(&self) -> Project {
        let mut prj = Project::new_with_id();
        prj.xref.page = self.shell.xref_page;
        self.signed(prj)
    }

    /// A project the editor makes (new, from the wizard, in a new window) with its creator
    /// by `settings::sign_new` while it names none: a name the project server knows, else
    /// the override identity, else the account name.
    fn signed(&self, mut prj: Project) -> Project {
        openecraft_core::settings::sign_new(&mut prj, &self.remote.known_names());
        prj
    }

    /// The ribbon, the status bar and between them File or the panes of the workspace.
    fn main_panels(&mut self, ui: &mut egui::Ui, idx: &Index) {
        self.drawing_window = Some(crate::pane_windows::MAIN_WINDOW);
        egui::Panel::top("ribbon").show_separator_line(false).show(ui, |ui| self.ribbon_bar(ui));
        self.drawing_window = None;
        let status = egui::Frame::side_top_panel(ui.style()).fill(crate::style::tones(ui.visuals()).header);
        egui::Panel::bottom("status").frame(status).show_separator_line(false).show(ui, |ui| self.status_bar(ui));
        match self.backstage_page() {
            Some(page) => {
                let fill = ui.visuals().panel_fill;
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fill)).show(ui, |ui| self.backstage_ui(ui, page));
            }
            None => {
                let fill = ui.visuals().panel_fill;
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fill)).show(ui, |ui| self.docked(ui, idx));
            }
        }
    }

    /// The page of the File tab shown; none: the workspace.
    fn backstage_page(&self) -> Option<crate::ribbon::Page> {
        self.backstage
    }

    /// The page File opens on: what the open project is, or where to open one.
    pub(super) fn file_first_page(&self) -> crate::ribbon::Page {
        if self.closed { crate::ribbon::Page::Open } else { crate::ribbon::Page::Info }
    }

    /// File › Close project and the start: no project stays open; the panes of the
    /// project stay in their places, empty (an empty project, saved nowhere, stays behind
    /// them until a project is opened), and the welcome page comes to the front.
    fn close_project(&mut self) {
        self.replace_project(self.new_project(), None);
        self.closed = true;
        self.floating.retain(|p| !crate::commands::pane_needs_project(*p));
        self.show_welcome();
        self.remote.list();
    }

    /// The welcome page in front, unless Settings › On startup switched it off. Not over a
    /// project opened at the start (the last one, a file opened from the file manager).
    fn show_welcome(&mut self) {
        if self.shell.welcome {
            self.show_pane(Pane::Tool(ToolPane::Start));
        }
    }

    /// A save of the main project is under way: the unsaved-changes question waits for it
    /// ([`crate::session::Guard::after_save`]).
    pub(super) fn saves_under_way(&self) -> bool {
        // A folder kept in the browser is saved once its worker confirmed the last write.
        !self.raised.is_empty() || self.remote.busy() || self.vault.busy() || self.session_of(crate::projects::MAIN).is_some_and(crate::session::Session::awaiting_disk)
    }

    fn replace_project(&mut self, prj: Project, file_name: Option<String>) {
        self.replace_project_in(None, false, prj, file_name);
    }

    /// [`App::replace_project`] with a project file on the file system `fs` (none: the computer's
    /// disk): a folder kept on the browser's private file system ([`crate::browser_projects`]).
    /// `read_only`: another tab of the browser edits the folder; it is shown, never written, and
    /// takes no edit on opening.
    fn replace_project_in(&mut self, fs: Option<openecraft_core::fsys::Fs>, read_only: bool, prj: Project, file_name: Option<String>) {
        self.rename_cable = None;
        self.replace_symbol = None;
        self.forms_ui.forget_typed(self.current);
        self.report_designer_ui.forget_project(self.current);
        self.review_ui.forget_project();
        self.close_format(self.current);
        self.views_reset();
        // The server, the vault and the reconnect offer belong to the main project.
        if self.current == crate::projects::MAIN {
            self.recovery = None;
            // The page of the last session waits for its project alone: another one came.
            self.pending_page = None;
            self.remote.close();
            // Another project must not be checked in as a version of the vault's file.
            self.vault.origin = None;
            self.forget_reopen();
        }
        // A folder of the browser's file system is listed on File › Open, not among the recent files.
        if let Some(path) = file_name.as_ref().filter(|_| fs.is_none()) {
            self.remember_recent(path);
        }
        // A question about the project of the start-up is no longer about the open one.
        self.upgrade.cancel();
        // Nor is one about saving the project replaced.
        let current = self.current;
        self.raised.retain(|r| r.project != current);
        // The files of a split project as they were just read, if this is that project.
        let tracked = self.opened.take();
        self.web_target = None;
        self.web_saving = None;
        // The copy dialog of the project replaced copies no other.
        if self.copy_project.as_ref().is_some_and(|(n, _)| *n == self.current) {
            self.copy_project = None;
        }
        let own = fs.is_some();
        if self.current == crate::projects::MAIN {
            self.browser_read_only = read_only;
        }
        self.session.replace_in(fs, prj, file_name, tracked);
        self.library_master_due = !own && !read_only;
        if read_only {
            // Before any edit: its step would be written to the folder the other tab holds.
            self.session.detach_store();
        }
        if !own && self.current == crate::projects::MAIN {
            if let Some(browser) = &mut self.browser {
                browser.close();
            }
        }
        if std::mem::take(&mut self.closed) {
            // Opened from the welcome page: the project comes to the front.
            self.show_pane(crate::dock::main_document(self.workspace));
        }
        self.example = None;
        self.find_ui.clear_results();
        // One step when it links something (then the project is unsaved and a project folder writes the links): `can_undo` tells callers that mark it saved afterwards.
        // Looked for first, so that opening a project with nothing to link copies and compares nothing.
        if !read_only && !parts::unassigned_plc_links(&self.session.prj, &self.parts_db, None).is_empty() {
            let parts_db = &self.parts_db;
            // A file the engine refuses to diff (a number that is no number, written by hand) opens as it is.
            let _ = edit_copy(&mut self.session, "link_unassigned_plc_parts", |prj| {
                parts::link_unassigned_plc_parts(prj, parts_db, None);
                Ok(())
            });
        }
        // Asked once, by whoever may edit it (a shared project too: the answer is an edit).
        if !read_only && !openecraft_core::text_sizes::is_iso(&self.session.prj) {
            self.text_heights.insert(self.current);
        } else {
            self.text_heights.remove(&self.current);
        }
        self.editor.selection.clear();
        self.editor.cancel();
        self.editor.project_replaced();
        self.editor.fit_pending = true;
        self.page_tabs.clear();
        self.backstage = None;
        self.simulation_follows_project();
        self.lighting.clear();
    }

    /// Folds the edits the project folders of all open projects lack into their files now:
    /// before a question about unsaved changes, before a folder is read and before the state of
    /// the app is stored, so that an edit of the last seconds does not count as unsaved.
    pub(super) fn fold_projects(&mut self) {
        self.session.fold_committed();
        for parked in &mut self.parked {
            parked.session.fold_committed();
        }
        self.send_to_browser();
    }

    /// Hands what was folded into a folder kept in the browser to its worker at once: the next
    /// frame may be long after.
    fn send_to_browser(&self) {
        if let Some(browser) = &self.browser {
            browser.send();
        }
    }

    /// Commits finished edits as one undo step and tells what the commit noted; returns
    /// whether edits could be committed (no input in progress).
    fn commit_frame(&mut self, ctx: &egui::Context) -> bool {
        let can_commit = !self.input_busy(ctx);
        if self.session.commit(can_commit) {
            // Undo, the title and the status bar show the change at once.
            ctx.request_repaint();
        }
        if can_commit {
            self.watch_library(ctx);
        }
        // The journal's transactions are folded into the project folders when it is time, also
        // those of projects in other windows and while a text field has the focus.
        if !can_commit {
            self.session.fold_when_due();
        }
        for parked in &mut self.parked {
            parked.session.fold_when_due();
        }
        let waits = std::iter::once(&self.session).chain(self.parked.iter().map(|p| &p.session)).filter_map(Session::fold_due_in);
        if let Some(wait) = waits.min() {
            ctx.request_repaint_after(wait);
        }
        self.send_to_browser();
        let mut raised: Vec<u32> = self.session.take_raise().then_some(self.current).into_iter().collect();
        raised.extend(self.parked.iter_mut().filter_map(|p| p.session.take_raise().then_some(p.project)));
        for project in raised {
            self.with_project(project, |app| app.ask_raised(ctx));
        }
        self.tell_session_notes(ctx);
        can_commit
    }

    /// The checks of the project run on a thread beside the window (where there are threads),
    /// the window repainting when they end: an edit never waits for them.
    pub(super) fn checks_beside(&mut self, ctx: &egui::Context) {
        if !self.session.has_runner() && openecraft_core::analysis::threads() >= 2 {
            self.session.set_runner(Some(crate::jobs::runner(ctx)));
        }
    }

    /// In the browser the checks of the project run in the worker of the page
    /// ([`openecraft_ui::io::JobWorker`]), so that the page goes on while they run and
    /// Cancel stops them at once; without a worker (or once it failed) and where the
    /// checks run on threads they run as before ([`App::checks_beside`], first).
    fn check_elsewhere(&mut self, ctx: &egui::Context) {
        self.checks_beside(ctx);
        let Some(worker) = &mut self.job_worker else { return };
        if worker.failed() || self.session.has_runner() {
            self.session.check_elsewhere(false);
            self.job_worker = None;
            return;
        }
        self.session.check_elsewhere(true);
        if let Some(job) = self.session.checks_asked() {
            match worker.take(job) {
                Some(answer) => self.session.checks_found(job, answer, &self.plugins),
                None if !worker.knows(job) => self.session.checks_lost(),
                None => {}
            }
        }
        worker.keep_only(self.session.checks_asked());
        if let Some((job, input)) = self.session.check_request(&self.plugins) {
            let replaced = self.session.checks_of_another_project();
            worker.run(job, openecraft_session::worker::CHECK, openecraft_i18n::lang().code(), &input, replaced);
        }
        // A job that waited for the one before goes once the worker answered it.
        worker.poll();
        if worker.waiting() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Builds what the edits changed: the routing and the checks go to the workers of the
    /// page where there are, the rest is built here.
    fn refresh_session(&mut self, ctx: &egui::Context, editing: bool) {
        self.route_elsewhere();
        self.check_elsewhere(ctx);
        // The second pages keep their drawings loaded like the page worked in.
        let views = if self.current == crate::projects::MAIN { self.views.slots.iter().map(|s| s.page).collect() } else { Vec::new() };
        self.session.show_also(views);
        self.session.refresh(&self.plugins, editing);
        // The routes searched in the background show as soon as they are ready; checks waiting for the worker are sent.
        if self.session.routing() || (self.session.checks_in_worker() && self.session.checks_asked().is_none()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Cancels the checks running in the worker of the page: it is stopped at once.
    pub(super) fn cancel_checks(&mut self, ctx: &egui::Context) {
        self.session.cancel_checks();
        if let Some(worker) = &mut self.job_worker {
            worker.cancel();
        }
        self.notify_warning(ctx, tr("Check cancelled: the results shown are those of an earlier state"));
    }

    /// In the browser the 3D routing of a project being opened, edited or shown in
    /// another language is searched by the worker of the page, so that the page goes
    /// on while it is searched; without a worker (or once it failed) the analysis
    /// searches it here.
    fn route_elsewhere(&mut self) {
        let Some(worker) = &self.routing_worker else { return };
        for (search, routing) in worker.answers() {
            if search == self.routing_search {
                self.session.routing_found(routing.as_deref());
            }
        }
        if worker.failed() {
            self.session.search_routing_elsewhere(false);
            self.session.routing_found(None);
            self.routing_worker = None;
            return;
        }
        self.session.search_routing_elsewhere(true);
        let opening = self.session.routes_here();
        if !opening && !self.session.routing_wanted() {
            return;
        }
        self.routing_search += 1;
        let example = self.example.filter(|_| !self.session.history.can_undo());
        worker.search(self.routing_search, &serde_json::to_string(&*self.session.prj).unwrap_or_default(), openecraft_i18n::lang().code(), example);
        if opening {
            self.session.await_routing();
        } else {
            self.session.routing_asked();
        }
    }

    /// Puts a project file at the top of the recent files, dated today.
    fn remember_recent(&mut self, path: &str) {
        crate::recent::remember(&mut self.recent, path, &openecraft_ui::io::local_today());
    }

    /// Shows item `id` (0: the page only) of page `page`, reached by a reference: in the
    /// page pane worked in, or in another one while it is frozen (`page_views_ui`).
    fn goto(&mut self, page: usize, id: u64) {
        self.jump(page, id, Vec::new());
    }

    /// Shows page `page` in the page pane worked in, also while it is frozen: the page
    /// navigator, a page just made, a reference shown there (`jump`); in the window
    /// marked as main working window.
    fn goto_page(&mut self, page: usize, id: u64) {
        self.show_page(page, id, true);
    }

    /// Turns to page `page` in the page pane worked in: the page tabs, Previous and Next
    /// page. The page pane stays in its window.
    fn turn_page(&mut self, page: usize, id: u64) {
        self.show_page(page, id, false);
    }

    /// Shows a page in the page pane worked in; `opened` (not turned to): in the window
    /// marked as main working window.
    fn show_page(&mut self, page: usize, id: u64, opened: bool) {
        if page >= self.session.prj.pages.len() {
            return;
        }
        // While the panes are drawn the tree is not in `dock`: the page would seem closed.
        if self.in_dock {
            self.deferred.push(Deferred::GotoPage(page, id, opened));
            return;
        }
        self.session.page = page;
        self.editor.leave_page();
        let pane = self.page_pane_id();
        if self.workspace.is_workshop() || !self.pane_shown(pane) {
            self.set_workspace(Workspace::Schematic);
        }
        // An opened page goes to the window marked as main working window; the page panes
        // are the main project's, a page of another project stays in its window.
        if opened && self.current == crate::projects::MAIN && self.shell.windows.page_to_main(&mut self.dock, pane) {
            self.floating.retain(|p| *p != pane);
        }
        self.show_pane(self.page_pane_id());
        self.editor.show_item(&self.session.prj, page, id);
    }

    // ------------------------------------------------------------------ pages

    fn add_page(&mut self, kind: PageKind) {
        let at = (self.session.page + 1).min(self.session.prj.pages.len());
        let mut page = at;
        match edit_copy(&mut self.session, "add_page", |prj| {
            page = ops::add_page(prj, kind, at);
            Ok(())
        }) {
            Ok(()) => {
                self.session.page = page;
                self.editor.selection.clear();
                self.show_pane(self.page_pane_id());
            }
            // The callers have no frame context: the refusal goes to the message log.
            Err(text) => self.messages.push(Message { text, detail: String::new(), level: crate::style::Level::Error }),
        }
    }

    /// The installation plan pages of the levels of a building that have none yet,
    /// after the page shown; the first of them is shown.
    fn add_plan_pages(&mut self, ctx: &egui::Context, building: &str) {
        let at = (self.session.page + 1).min(self.session.prj.pages.len());
        let mut added = Vec::new();
        match edit_copy(&mut self.session, "add_plan_pages", |prj| {
            added = openecraft_core::installation::add_plan_pages(prj, Some(building), Some(at))?;
            Ok(())
        })
        .map(|()| added)
        {
            Ok(pages) => {
                if let Some(first) = pages.first() {
                    self.session.page = *first;
                    self.editor.selection.clear();
                    self.show_pane(self.page_pane_id());
                }
                self.notify_ok(ctx, tr_fmt!("{} installation plan pages added", pages.len()));
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    // ------------------------------------------------------------------ panes and workspaces

    /// Shows a pane: the active tab where it is docked, otherwise a window (tools) or a
    /// tab of the area it belongs to. A floating pane comes to the front.
    pub(super) fn show_pane(&mut self, pane: Pane) {
        if self.in_dock {
            self.deferred.push(Deferred::Show(pane));
            return;
        }
        if self.closed {
            // The panes of the project stay empty in their places until one is open.
            if crate::commands::pane_needs_project(pane) {
                return;
            }
            // The windows of panes wait for a project: a pane kept there floats meanwhile.
            if self.shell.windows.find(pane).is_some() {
                if !self.floating.contains(&pane) {
                    self.floating.push(pane);
                }
                self.raise = Some(pane);
                self.active_pane = Some(pane);
                return;
            }
        }
        // A pane in a window of its own: its tab in front, the window too.
        if let Some(id) = self.shell.windows.find(pane) {
            if let Some(w) = self.shell.windows.get_mut(id) {
                w.tree.make_active(|_, tile| matches!(tile, egui_tiles::Tile::Pane(p) if *p == pane));
            }
            self.raise_window = Some(id);
            if pane.is_document() {
                self.active_doc = pane;
            }
            self.active_pane = Some(pane);
            return;
        }
        // A pane hidden to an edge shows over the dock.
        if self.shell.hidden.contains(pane) {
            self.peek.open(pane);
            self.active_pane = Some(pane);
            return;
        }
        let docked = crate::dock::find(&self.dock, pane).is_some();
        if self.floating.contains(&pane) || (!docked && self.shell.placement.floats(pane)) {
            if !self.floating.contains(&pane) {
                self.floating.push(pane);
            }
            self.raise = Some(pane);
            self.active_pane = Some(pane);
            return;
        }
        crate::dock::show(&mut self.dock, pane);
        if pane.is_document() {
            self.active_doc = pane;
        }
        self.active_pane = Some(pane);
    }

    pub(super) fn pane_shown(&self, pane: Pane) -> bool {
        crate::dock::find(&self.dock, pane).is_some() || self.floating.contains(&pane) || self.shell.windows.find(pane).is_some() || self.shell.hidden.contains(pane)
    }

    /// Shows a placed device in the panel layout (`three_d`: in the 3D view).
    pub(super) fn focus_device(&mut self, tag: &str, three_d: bool) {
        if self.in_dock {
            self.deferred.push(Deferred::Focus(tag.to_string(), three_d));
        } else if self.panel_ui.focus_device(&self.session.prj, tag, three_d) {
            self.bring_layout_view();
        }
    }

    /// Switches the workspace: its own arrangement of the panes comes back.
    pub(super) fn set_workspace(&mut self, w: Workspace) {
        // While the panes are drawn the tree of the workspace is not in `dock`.
        if self.in_dock {
            self.deferred.push(Deferred::Workspace(w));
            return;
        }
        match w {
            Workspace::Mounting => self.mounting_ui.active = true,
            Workspace::Wiring => self.mounting_ui.active = false,
            _ => {}
        }
        if w != self.workspace {
            let from = self.workspace;
            self.swap_workspace(w);
            self.simulation_follows_workspace(from, w);
        }
        // The workspace is chosen for its main document (the panel layout, the
        // workbench, …), even where another tab was left in front of it.
        self.show_pane(crate::dock::main_document(w));
    }

    fn swap_workspace(&mut self, w: Workspace) {
        let tree = self.docks.remove(&w).unwrap_or_else(|| crate::dock::default_tree_for(w));
        let old = std::mem::replace(&mut self.dock, tree);
        self.docks.insert(self.workspace, old);
        // Floating panes, windows and where panes open belong to the workspace.
        let mut side = self.take_side();
        // The windows of the projects stay open in every workspace.
        let projects = side.windows.take_projects();
        self.shell.sides.switch(self.workspace, w, &mut side);
        self.put_side(side);
        self.shell.windows.adopt(projects);
        // The windows got new ids: the focus orders them again.
        self.projects.forget_raised();
        self.workspace = w;
        self.ribbon.follow_workspace(w);
        self.active_doc = crate::dock::panes(&self.dock).into_iter().find(|p| p.is_document()).unwrap_or(Pane::Page);
    }

    /// Puts the panes of the current workspace back at their default places and closes
    /// its floating panes.
    pub(super) fn reset_layout(&mut self) {
        let mut side = self.take_side();
        // The windows of the projects stay open: closing one closes its project.
        let projects = side.windows.take_projects();
        crate::dock::reset(self.workspace, &mut self.dock, &mut side);
        self.put_side(side);
        self.shell.windows.adopt(projects);
        self.projects.forget_raised();
        self.active_doc = crate::dock::panes(&self.dock).into_iter().find(|p| p.is_document()).unwrap_or(Pane::Page);
    }

    fn take_side(&mut self) -> crate::dock::Side {
        crate::dock::Side {
            placement: std::mem::take(&mut self.shell.placement),
            floating: std::mem::take(&mut self.floating),
            windows: std::mem::take(&mut self.shell.windows),
            hidden: std::mem::take(&mut self.shell.hidden),
        }
    }

    /// The side of the workspace shown; its windows open where they were.
    fn put_side(&mut self, side: crate::dock::Side) {
        self.shell.placement = side.placement;
        self.floating = side.floating;
        self.shell.windows = side.windows;
        self.shell.windows.tidy(&self.dock);
        self.shell.hidden = side.hidden;
        self.shell.hidden.tidy(&self.dock);
        self.peek.close();
        self.window_placed.clear();
    }

    /// Tool windows asked for by a flag of the tools (`open = true`) become panes; a
    /// flag follows whether its pane is shown.
    fn open_requests(&mut self, before: bool) {
        let shown: Vec<Pane> = crate::dock::panes(&self.dock).into_iter().chain(self.floating.iter().copied()).chain(self.shell.windows.panes()).chain(self.shell.hidden.panes()).collect();
        let mut show = Vec::new();
        for (flag, pane) in self.request_flags() {
            let is = shown.contains(&pane);
            if before && *flag && !is {
                show.push(pane);
            } else {
                *flag = is;
            }
        }
        for p in show {
            self.show_pane(p);
        }
        // Settings shown as a node of the settings dialog.
        for (flag, node) in [
            (&mut self.show_numbering, settings_ui::Node::WireNumbering),
            (&mut self.show_xref, settings_ui::Node::CrossReferences),
            (&mut self.check_ui.show_settings, settings_ui::Node::Checks),
            (&mut self.eng.show_marking, settings_ui::Node::Marking),
            (&mut self.show_shortcuts, settings_ui::Node::Shortcuts),
        ] {
            if std::mem::take(flag) {
                self.settings.open_at(node);
            }
        }
    }

    /// The flags of the tools with the pane each opens.
    /// The texts of the chosen language and of the languages of the project, whose
    /// documents are generated in them: the web editor fetches those it lacks.
    fn load_languages(&self, ctx: &egui::Context) {
        openecraft_ui::io::load_language(openecraft_i18n::chosen_lang(), ctx);
        let languages = &self.session.prj.languages;
        for lang in std::iter::once(&languages.source).chain(&languages.targets).filter_map(|code| openecraft_i18n::Lang::from_code(code)) {
            openecraft_ui::io::load_language(lang, ctx);
        }
    }

    /// Status texts were made in the language before: they would stay in it.
    fn language_changed(&mut self) {
        self.shown_lang = openecraft_i18n::lang();
        self.remote.status.clear();
        self.parts_ui.server.status.clear();
        self.panel_ui.status.clear();
        self.vault.status.clear();
        self.message = None;
    }

    /// Clears the flag that asks for `pane` (the pane was closed).
    pub(super) fn forget_request(&mut self, pane: Pane) {
        for (flag, p) in self.request_flags() {
            if p == pane {
                *flag = false;
            }
        }
    }

    fn request_flags(&mut self) -> Vec<(&mut bool, Pane)> {
        use ToolPane as T;
        vec![
            (&mut self.show_reports, Pane::Tool(T::Reports)),
            (&mut self.show_cables, Pane::Tool(T::Cables)),
            (&mut self.show_help, Pane::Tool(T::Help)),
            (&mut self.eng.show_macros, Pane::Tool(T::Macros)),
            (&mut self.eng.show_strips, Pane::Tool(T::TerminalStrips)),
            (&mut self.eng.show_potentials, Pane::Tool(T::Potentials)),
            (&mut self.eng.show_plc, Pane::Tool(T::PlcOverview)),
            (&mut self.eng.show_revisions, Pane::Tool(T::Revisions)),
            (&mut self.find_ui.open, Pane::Tool(T::Find)),
            (&mut self.forms_ui.open, Pane::Tool(T::Forms)),
            (&mut self.report_blocks_ui.open, Pane::Tool(T::ReportBlocks)),
            (&mut self.harness_ui.open, Pane::Tool(T::Harnesses)),
            (&mut self.field_ui.open, Pane::Tool(T::FieldWiring)),
            (&mut self.buildings_ui.open, Pane::Tool(T::Buildings)),
            (&mut self.plugs_ui.open, Pane::Tool(T::Plugs)),
            (&mut self.plc_ui.open, Pane::Tool(T::PlcHardware)),
            (&mut self.integration_ui.open, Pane::Tool(T::Integration)),
            (&mut self.process_ui.open, Pane::Tool(T::Process)),
            (&mut self.preplanning_ui.open, Pane::Tool(T::Preplanning)),
            (&mut self.electrical_ui.open, Pane::Tool(T::Electrical)),
            (&mut self.singleline_ui.open, Pane::Tool(T::SingleLine)),
            (&mut self.languages_ui.open, Pane::Tool(T::Languages)),
            (&mut self.tables_ui.open, Pane::Tool(T::Tables)),
            (&mut self.config_ui.open, Pane::Tool(T::Configurator)),
            (&mut self.templates_ui.open, Pane::Tool(T::ProjectTemplate)),
            (&mut self.compare_ui.open, Pane::Tool(T::Compare)),
            (&mut self.import_preview.open, Pane::Tool(T::ImportPreview)),
            (&mut self.library_items.open, Pane::Tool(T::LibraryItems)),
            (&mut self.requests_ui.open, Pane::Tool(T::ChangeRequests)),
            (&mut self.structure_ui.open, Pane::Tool(T::Structure)),
            (&mut self.properties_ui.open, Pane::Tool(T::PropertyDatabase)),
            (&mut self.projects_ui.open, Pane::Tool(T::Projects)),
            (&mut self.parts_ui.open, Pane::Tool(T::Parts)),
            (&mut self.parts_ui.show_portal, Pane::Tool(T::DataPortal)),
            (&mut self.symed.open, Pane::Tool(T::SymbolEditor)),
            (&mut self.remote.window, Pane::Tool(T::ProjectServer)),
            (&mut self.vault.window, Pane::Tool(T::Vault)),
            (&mut self.plugins_ui.open, Pane::Tool(T::Plugins)),
        ]
    }

    /// Keeps the current page among the page tabs; drops tabs of deleted pages.
    fn sync_page_tabs(&mut self) {
        let ids: Vec<u64> = self.session.prj.pages.iter().map(|p| p.id).collect();
        self.page_tabs.retain(|id| ids.contains(id));
        if let Some(cur) = self.session.prj.pages.get(self.session.page).map(|p| p.id) {
            if !self.page_tabs.contains(&cur) {
                self.page_tabs.push(cur);
                while self.page_tabs.len() > 10 {
                    let drop = self.page_tabs.iter().position(|id| *id != cur).unwrap_or(0);
                    self.page_tabs.remove(drop);
                }
            }
        }
    }

    /// The page tabs as they are shown and stepped through: in the order of the pages.
    fn ordered_page_tabs(&self) -> Vec<u64> {
        ordered_page_tabs(&self.session.prj, &self.page_tabs)
    }

    /// UI scale, density, text contrast and theme of the shell (tablet mode enlarges everything).
    fn apply_scale(&mut self, ctx: &egui::Context) {
        let tablet = self.shell.tablet();
        let scale = if tablet { self.shell.ui_scale.max(1.4) } else { self.shell.ui_scale }.clamp(0.75, 2.0);
        if (ctx.zoom_factor() - scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale);
        }
        let density = self.shell.density();
        if self.density_applied != Some(density) {
            crate::style::density(ctx, density);
            self.density_applied = Some(density);
        }
        if self.contrast_applied != Some(self.shell.text_contrast) {
            crate::style::text_contrast(ctx, self.shell.text_contrast);
            self.contrast_applied = Some(self.shell.text_contrast);
        }
    }
}

impl App {
    /// The rights on the project in `session` (roadmap 4.11) given to the commands and the direct edits alike: the
    /// project server limits the main project only.
    pub(crate) fn follow_rights(&mut self) {
        let rights = if self.current == crate::projects::MAIN { self.remote.project_rights() } else { Default::default() };
        if *self.plugins.rights() != rights {
            self.plugins.set_rights(rights.clone());
        }
        // A project opened in between has a session of its own.
        if self.session.rights != rights {
            self.session.rights = rights;
        }
    }
}

impl eframe::App for App {
    /// Tab picks the next routing of the connection symbol tool while no widget has
    /// the keyboard focus, instead of moving the focus to the first widget.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if matches!(self.editor.tool, crate::editor::Tool::Junction(_)) && ctx.memory(|m| m.focused().is_none()) {
            for _ in 0..self.editor.shortcuts.take_tab(raw_input, crate::shortcuts::Action::NextRouting) {
                self.editor.next_routing();
            }
        }
    }

    /// Runs also while the main window is minimized, `ui` does not.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.main_window.watch(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The page waits for its project while it is reconnected, upgraded or read again.
        if self.pending_page.is_some() && self.reconnect.is_none() && self.upgrade.pending().is_none() && self.reading.is_none() {
            self.pending_page = None;
        }
        self.frame_stats.record(ctx.input(|i| i.time), frame.info().cpu_usage);
        self.follow_rights();
        self.end_symbol_trial();
        self.dark = ui.visuals().dark_mode;
        self.own_windows = !ctx.embed_viewports();
        self.read_graphics(frame.gl().map(|gl| gl.as_ref()));
        self.follow_title_bar(&ctx);
        self.follow_monitors(&ctx);
        crate::style::set_dark(self.dark);
        openecraft_canvas::env::set_dark_sheets(!self.shell.white_sheets);
        self.apply_scale(&ctx);
        self.panel_ui.wall_opacity = self.shell.wall_opacity;
        self.panel_ui.double_click_other = self.shell.double_click_other;
        self.panel_ui.gpu_3d = self.shell.gpu_3d && frame.gl().is_some();
        self.lighting.view.gpu_3d = self.panel_ui.gpu_3d;
        openecraft_ui::nav::set(&ctx, self.editor.gestures.nav(self.shell.nav));
        crate::shortcuts::set(&ctx, &self.editor.shortcuts);
        crate::gestures::set(&ctx, &self.editor.gestures);
        // Only the windows drawn this frame count; they are drawn after the refresh.
        let windows_were_busy = std::mem::take(&mut self.windows_busy);
        // Ask about unsaved changes, then keep the window until recovery is ready.
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.shutdown.is_none() {
                self.request_replace(&ctx, Replace::Close { restart: false });
            }
        }
        if self.shutdown.is_some() {
            self.closing_window(ui);
            return;
        }
        self.follow_focused_window(&ctx);
        self.follow_front_window(&ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        self.take_opens(&ctx, dropped);
        self.poll_browser_projects(&ctx);
        self.poll_written(&ctx);
        // While a project folder is read nothing changes the project it is to replace: the
        // question about unsaved changes was asked before the read. Jobs and agents wait.
        if self.reading.is_none() {
            self.poll_jobs(&ctx);
        }
        self.poll_reading(&ctx);
        self.with_main(|app| {
            app.poll_remote(&ctx);
            app.poll_vault(&ctx);
        });
        self.poll_update(&ctx);
        self.autosave.poll(&mut self.session, &mut self.parts_db);
        self.tell_refused_copy(&ctx);
        if self.autosave.take_moved() {
            self.notify_ok(&ctx, tr("The project of the last session is now kept in the browser's file system."));
        }
        match self.autosave.take_trouble() {
            Some(crate::autosave::Trouble::Unsaved(why)) => {
                // Not at the next autosave: the page may be closed before.
                self.with_main(|app| app.autosave.save(&app.session, &app.parts_db));
                self.notify_failure(&ctx, tr("The project can no longer be kept in the browser's file system; it is kept in the browser's database from now on."), why);
            }
            Some(crate::autosave::Trouble::Unread(why)) => {
                self.notify_failure(&ctx, tr("The project of the last session could not be read from the browser's file system. It stays there and is shown again at the next start that can read it; download what you draw until then."), why);
            }
            None => {}
        }
        self.parts_ui.in_folder = self.autosave.parts_folders().is_some_and(|f| f.in_folder());
        if let Some(why) = self.autosave.take_parts_trouble() {
            self.notify_failure(&ctx, tr("The parts database could not be kept in its parts folder."), why);
        }
        let actions = self.parts_ui.poll_server(&ctx, &mut self.parts_db);
        self.parts_actions(&ctx, actions);
        if self.reading.is_none() {
            self.assistant_frame(&ctx);
        }

        // The device index follows every committed change; while an edit may be in
        // progress (mouse down, text field focused, drag) it is rebuilt every frame.
        let editing = self.input_busy(&ctx) || windows_were_busy;
        self.refresh_session(&ctx, editing);
        self.simulation_frame(&ctx);
        // A project just opened shows once it is analysed; until then only what is
        // being done.
        if let Some(progress) = self.session.opening() {
            self.opening_window(ui, progress);
            return;
        }
        // A project folder being read: no edit of the project it replaces meanwhile.
        if let Some(name) = self.reading.as_ref().map(|r| r.name.clone()) {
            self.reading_window(ui, &name);
            return;
        }
        self.finish_part_drop(&ctx);
        self.key_tips(&ctx);
        self.command_keys(&ctx);
        self.views_frame();
        self.session.clamp_page();
        self.sync_page_tabs();
        let now = (self.session.page, self.editor.selection.iter().copied().collect::<Vec<u64>>());
        self.scroll_nav = now != self.last_selection;
        self.last_selection = now;
        // While the index is in the session: the panes drawn last frame ask for their views.
        self.devices_pane.update(&ctx, &mut self.session, &self.plugins, &self.work_area);
        self.connections_pane.update(&mut self.session, &self.plugins);
        self.cables_pane.update(&mut self.session, &self.plugins);
        self.check_ui.update(&mut self.session, &self.plugins);
        self.review_ui.update(&mut self.session, &self.plugins);
        let idx = std::mem::take(&mut self.session.index);

        self.load_languages(&ctx);
        if openecraft_i18n::lang() != self.shown_lang {
            // Chosen in a menu, or its texts arrived (`load_languages`).
            openecraft_ui::fonts::follow_language(&ctx);
            self.language_changed();
        }
        self.open_requests(true);
        self.layout_frame();
        // Show in panel layout and Show in 3D view in the ribbon follow the selection.
        self.page_pick();
        self.main_panels(ui, &idx);
        if !self.closed {
            self.pane_windows(&ctx, &idx);
        }
        self.resize_edges(&ctx);
        self.forms_typed_left(&ctx);
        self.run_deferred(&ctx);
        self.open_requests(false);
        self.layout_requests(&ctx, &idx);
        self.run_delete_request(&ctx);
        self.cross_select_frame();
        self.session.index = idx;
        self.windows(&ctx);
        self.probe_repaint(&ctx);

        let can_commit = self.commit_frame(&ctx);
        let close = matches!(self.discard.pending(), Some(Replace::Close { .. }));
        if let Some(r) = self.discard.after_save(!self.unsaved_projects(close).is_empty(), self.saves_under_way()) {
            self.perform(&ctx, r);
        }
        self.with_main(|app| {
            app.check_locks(&ctx);
            app.autosave_remote(&ctx, can_commit);
        });

        let mut title = if self.closed {
            "OpenECraft".to_string()
        } else {
            format!("OpenECraft – {}", self.project_label(crate::projects::MAIN))
        };
        if let Some(stats) = self.frame_stats.text().filter(|_| self.shell.frame_stats) {
            title = format!("{title}   ({stats})");
        }
        if title != self.title {
            openecraft_ui::io::set_title(&ctx, &title);
            self.title = title;
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // The autosave of the last `save` is written before the app ends.
        self.autosave.finish();
        // A downloaded Windows setup runs now that the files are free.
        self.updater.finish();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // The project of the main window is the one that is kept for the next start.
        self.activate(crate::projects::MAIN);
        // Changes stored as unsaved are written over the folder at the next start.
        if self.shutdown.is_none() {
            self.fold_projects();
        }
        self.main_window.keep(storage);
        // Large values go to the app's store, with eframe storage as a fallback.
        // During closing the worker prepares them and this callback only copies them.
        // A stored copy this version could not read stays, with its file (`Autosave::keeps_stored`).
        let keep = self.autosave.keeps_stored(&self.session);
        if let Some(shutdown) = &self.shutdown {
            let Some(prepared) = &shutdown.prepared else { return };
            prepared.apply(storage);
        } else if self.autosave.save(&self.session, &self.parts_db) {
            if !keep {
                storage.set_string("project_packed", String::new());
            }
            // The value of an earlier version stays beside the parts folder (plan 3.10, decision 10).
            if self.autosave.parts_in_store() {
                storage.set_string("parts_db", String::new());
            }
        } else {
            if !keep {
                storage.set_string("project_packed", crate::autosave::packed(&self.session.prj, crate::autosave::in_folder(&self.session)));
            }
            if self.autosave.parts_in_store() {
                storage.set_string("parts_db", self.parts_db.to_json());
            }
        }
        if let Some(folders) = self.autosave.parts_folders().and_then(|f| f.kept().cloned()) {
            stored::set(storage, crate::parts_folders::KEY, &folders);
        }
        if !keep {
            storage.set_string("project", String::new());
            stored::set(storage, "file_name", &self.session.file_name);
            stored::set(storage, TRACKED_KEY, &self.session.tracked);
        }
        stored::set(storage, "parts_server_url", &self.parts_ui.server.url_of(PortalKind::OpenECraft));
        stored::set(storage, "eplan_portal_url", &self.parts_ui.server.url_of(PortalKind::Eplan));
        stored::set(storage, "parts_server_kind", &self.parts_ui.server.kind);
        if self.shutdown.is_none() {
            storage.set_string("macros", self.macro_lib.to_json());
        }
        storage.set_string("project_database", self.projects_ui.db.to_json());
        stored::set(storage, templates_ui::STORAGE_KEY, &self.templates_ui.stored);
        stored::set(storage, "project_server_url", &self.remote.url);
        stored::set(storage, "project_server_user", &self.remote.user);
        stored::set(storage, SERVER_PROJECT_KEY, &self.remote.project().or_else(|| self.recovery.clone()));
        stored::set(storage, "vault_url", &self.vault.url);
        stored::set(storage, parts_import_ui::MASTER_DATA_KEY, &self.master_data_dir().map(|d| d.display().to_string()).unwrap_or_default());
        stored::set(storage, "vault_name", &self.vault.vault_name);
        stored::set(storage, "vault_user", &self.vault.user);
        stored::set(storage, plugins_ui::STORAGE_KEY, &self.plugins.disabled());
        stored::set(storage, library_sync_ui::TRUSTED_KEY, &self.library_masters.trusted);
        stored::set(storage, plugins_ui::FOLDERS_KEY, &self.plugins_ui.folders());
        stored::set(storage, crate::shortcuts::STORAGE_KEY, &self.editor.shortcuts.to_storage());
        stored::set(storage, crate::gestures::STORAGE_KEY, &self.editor.gestures.to_storage());
        stored::set(storage, crate::workspaces::STORAGE_KEY, &self.layouts);
        storage.set_string(crate::dock::STORAGE_KEY, crate::dock::to_json(&self.dock));
        storage.set_string(crate::ribbon::STORAGE_KEY, self.ribbon.custom.to_json());
        stored::set(storage, crate::insert_center::STORAGE_KEY, &self.insert_center);
        stored::set(storage, crate::plugin_commands::STORAGE_KEY, &self.plugin_cmds);
        stored::set(storage, crate::assistant::STORAGE_KEY, &self.assistant.settings);
        stored::set(storage, simulation_ui::PLC_KEY, &simulation_ui::StoredPlc { choice: self.simulation.sim.plc.clone(), allowed: self.simulation.allowed.clone() });
        stored::set(storage, crate::recent::KEY, &self.recent);
        stored::set(storage, RECENT_KEY, &crate::recent::plain_paths(&self.recent));
        stored::set(storage, crate::recent::TEMPLATES_KEY, &self.templates_ui.recent);
        let mut shell = self.shell.clone();
        shell.update_check = shell.updates.looks_at_start();
        shell.dirty = self.session.dirty();
        shell.closed = self.closed;
        shell.view_3d = self.panel_ui.prefs_3d;
        shell.workspace = self.workspace.key().to_string();
        shell.page_views = self.views_to_store();
        // The browser has no settings levels to turn the page on: it keeps none.
        // A kept stored copy (another project's page ids) and a start still waiting for its
        // project keep the page stored.
        shell.last_page = match (self.closed, openecraft_ui::io::has_file_system()) {
            _ if keep || self.pending_page.is_some() => self.shell.last_page,
            (false, true) => self.session.prj.pages.get(self.session.page).map_or(0, |p| p.id),
            _ => 0,
        };
        // As the page: a kept stored copy keeps them (its section ids), the browser keeps none.
        shell.open_dialogs = match (self.closed, openecraft_ui::io::has_file_system()) {
            _ if keep => self.shell.open_dialogs.clone(),
            (false, true) => self.kept_dialogs().into_iter().map(|k| k.key()).collect(),
            _ => Vec::new(),
        };
        shell.docks = self.docks.iter().map(|(w, t)| (w.key().to_string(), crate::dock::to_json(t))).collect();
        stored::set(storage, UI_KEY, &shell);
        stored::set(storage, openecraft_ui::language::STORAGE_KEY, &openecraft_i18n::chosen_lang().code());
    }
}

/// What the file system tells of `path` for `startup::gone`: an empty folder (a mount point
/// that is not mounted stays one) or a mount point tells nothing of what is below it. The
/// browser has none to ask and never tells "not there".
fn look_at(path: &std::path::Path) -> std::io::Result<crate::startup::Found> {
    use crate::startup::Found;
    if !openecraft_ui::io::has_file_system() {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    if !path.try_exists()? {
        return Ok(Found::No);
    }
    if path.is_dir() && (path.read_dir()?.next().is_none() || mount_point(path)) {
        return Ok(Found::Unsure);
    }
    Ok(Found::Yes)
}

/// `path` is on another device than its folder: a mount point.
#[cfg(unix)]
fn mount_point(path: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (path.metadata(), path.parent().map(std::path::Path::metadata)) {
        (Ok(here), Some(Ok(above))) => here.dev() != above.dev(),
        _ => false,
    }
}

/// Windows has no mount points in folders the start meets: a drive is a root.
#[cfg(not(unix))]
fn mount_point(_: &std::path::Path) -> bool {
    false
}

/// The restored project's file is definitely gone (`startup::gone`).
#[cfg(test)]
fn is_gone(path: &str) -> bool {
    crate::startup::gone(Some(path), look_at).is_some()
}

/// The conversion of the project `path` restored at the start when it is of an older
/// format, read on the desktop, with the bytes of a project file; none for an archive,
/// which is never written over, for a project folder (read again at the start) and for
/// a file that is not there. An error when it cannot be read.
fn older_file(path: &str) -> Result<Option<(openecraft_core::archive::Conversion, Vec<u8>)>, String> {
    use openecraft_core::archive;
    let p = std::path::Path::new(path);
    if !openecraft_ui::io::has_file_system() || openecraft_core::store::layout::is_manifest(p) || p.try_exists().is_ok_and(|there| !there) {
        return Ok(None);
    }
    if io::is_split(path) {
        let (_, conv, _) = openecraft_core::store::split_folder::open_tracked(p)?;
        return Ok(conv.converted().then_some((conv, Vec::new())));
    }
    let bytes = openecraft_ui::io::read_file(path)?;
    if archive::is_archive(&bytes) || archive::file_format(&bytes) >= FORMAT {
        return Ok(None);
    }
    archive::read_project(&bytes).map(|(_, conv)| Some((conv, bytes)))
}

/// The pages of `opened` in the order of the project's pages (the order Move page up /
/// down sets); `opened` keeps the order of opening, which decides the tab closed first.
fn ordered_page_tabs(prj: &Project, opened: &[u64]) -> Vec<u64> {
    prj.pages.iter().map(|p| p.id).filter(|id| opened.contains(id)).collect()
}

#[cfg(test)]
mod test_steps;
#[cfg(test)]
mod tests;
