//! The commands of the editor: every function the ribbon, the backstage, the quick
//! access row, the context menus, the command search and the shortcut editor offer comes
//! from this table, so a function exists once and has a place in the shell (the tests
//! check that every command and every pane can be reached). No UI code:
//! `app/commands_ui.rs` runs the commands, `app/ribbon_ui.rs` draws them.

use crate::dock::{LeftTab, Pane, ToolPane};
use crate::shortcuts::Shortcut;
use openecraft_i18n::tr_const;
use openecraft_ui::icons::Icon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cmd {
    // File and backstage
    Backstage,
    StartPage,
    NewProject,
    ProjectWizard,
    NewFromTemplateFile,
    OpenDemo,
    OpenExample,
    Open,
    Save,
    SaveAs,
    SaveAsSplit,
    SaveAsProjectTemplate,
    CopyProject,
    ShareLink,
    CloseProject,
    CheckInVault,
    ImportProject,
    ImportInto,
    ImportDrawing,
    InsertRefDrawing,
    ReloadRefDrawings,
    ImportKicadBoard,
    ImportSettings,
    ImportPlotStyles,
    ExportSettings,
    ImportParts,
    ImportMacros,
    ImportSymbols,
    ImportPageTemplates,
    PrintAll,
    PrintPage,
    ProjectProperties,
    ProjectMaintenance,
    NewProjectId,
    ReplayConflicts,
    Settings,
    Quit,
    // Home
    Cut,
    Copy,
    Paste,
    MultipleCopy,
    CopyToProject,
    NewSchematicPage,
    NewPage,
    NewSubPage,
    NewSection,
    NewDocumentPage,
    PageProperties,
    RenumberPages,
    SortPages,
    MovePageUp,
    MovePageDown,
    DeletePage,
    DuplicatePage,
    CopyPages,
    PastePages,
    SavePageAsTemplate,
    Undo,
    Redo,
    UndoRest,
    Delete,
    DeleteCompletely,
    Rotate,
    Mirror,
    BringToFront,
    SendToBack,
    Align,
    Distribute,
    AlignCoreLabels,
    MoveBy,
    Find,
    CommandSearch,
    CommandLine,
    SelectAll,
    SelectTool,
    // Insert
    SpecialText,
    PathFunctionText,
    WireTool,
    TextTool,
    ConnDefTool,
    CableDefTool,
    StructureBoxTool,
    RegionTool,
    JunctionTool,
    CornerTool,
    CrossingTool,
    BridgeTool,
    InterruptionPoint,
    PotentialPoint,
    DeviceBoxTool,
    DeviceConnectionTool,
    InsertMacro,
    SaveSelectionAsMacro,
    SavePageAsMacro,
    LineTool,
    RectTool,
    CircleTool,
    EllipseTool,
    ArcTool,
    SectorTool,
    SplineTool,
    PolylineTool,
    PolygonTool,
    InsertImage,
    DimAligned,
    DimHorizontal,
    DimVertical,
    CommentTool,
    Markup,
    // Edit
    AutoConnect,
    KeepConnections,
    Route,
    SnapEndpoint,
    SnapMidpoint,
    SnapIntersection,
    SnapPerpendicular,
    SnapTangent,
    SnapCentre,
    EnterCoordinates,
    SetBasePoint,
    ResetBasePoint,
    Increment,
    GridUnits,
    KeyboardCursor,
    TextMode,
    AutoConnectSelection,
    JoinCollinear,
    ApplyConnDefs,
    ActiveLayer,
    Properties,
    RenameDevice,
    RenameCable,
    PartSelection,
    ShowInLayout,
    ShowIn3d,
    ShowInSchematic,
    CrossSelect,
    // View
    FitPage,
    ZoomActual,
    ZoomIn,
    ZoomOut,
    ViewBack,
    ViewForward,
    PreviousPage,
    NextPage,
    NextPane,
    PreviousPane,
    HidePane,
    DockPane,
    NextOpenPane,
    PreviousOpenPane,
    NextTab,
    PreviousTab,
    NextPageTab,
    PreviousPageTab,
    ClosePageTab,
    FreezePage,
    Grid,
    GridSize,
    ConnectionPoints,
    RevisionMarks,
    MacroBoxes,
    SwitchedOffOptions,
    WireColours,
    HighlightDevice,
    Panes,
    WorkspaceSchematic,
    WorkspacePanel,
    WorkspaceWiring,
    WorkspaceMounting,
    WorkspaceReview,
    WorkspacePreplanning,
    WorkspaceSimulation,
    WorkspaceLighting,
    SavedWorkspaces,
    SaveWorkspace,
    ManageWorkspaces,
    ImportWorkspaces,
    ExportWorkspaces,
    ResetLayout,
    PaneInWindow,
    View3dInWindow,
    PageInWindow,
    PageToMainWindow,
    MainWorkingWindow,
    OpenInNewWindow,
    NewInNewWindow,
    PageBeside3d,
    SecondPageRight,
    SecondPageBelow,
    SecondPageInWindow,
    GatherWindows,
    FullScreen,
    Theme,
    UiScale,
    TextContrast,
    Language,
    MinimizeRibbon,
    // Devices, connections, project data, tools, master data
    DeviceNumbering,
    DeviceTags,
    WireNumbering,
    UpdateReportBlocks,
    PdfInLanguage,
    CheckSettings,
    CheckAgain,
    CrossReferences,
    WireCrossings,
    ExchangeConnectionEnds,
    Marking,
    Shortcuts,
    CustomizeRibbon,
    // Panes
    PagesPane,
    DevicesPane,
    ConnectionsPane,
    CablesPane,
    LayersPane,
    MessagesPane,
    ReviewPane,
    UnplacedPane,
    PlcPane,
    StripsPane,
    InsertCenter,
    PropertiesPane,
    ReportsPane,
    TablesPane,
    FindPane,
    CableEditor,
    Potentials,
    ConnectionClasses,
    TerminalStrips,
    NewTerminalStrip,
    Plugs,
    PlcOverview,
    PlcHardware,
    Macros,
    Harnesses,
    FieldWiring,
    Buildings,
    Revisions,
    Compare,
    ChangeRequests,
    Branches,
    Preplanning,
    SingleLine,
    Process,
    Electrical,
    Inspection,
    Integration,
    ProjectLanguages,
    Configurator,
    ProjectTemplate,
    ProjectManagement,
    Structure,
    PropertyDatabase,
    EditFormat,
    SymbolEditor,
    EditSymbol,
    ReplaceSymbol,
    BulkReplaceSymbols,
    PlaceInAnotherRepresentation,
    CopySymbolToProject,
    Forms,
    LibraryItems,
    SyncLibrary,
    CheckLibraryFiles,
    ReportBlocks,
    ReportDesigner,
    PartsManagement,
    PartsFolders,
    DataPortal,
    ProjectServer,
    KnownComputers,
    Vault,
    ManagePlugins,
    PluginCommands,
    PluginPanes,
    AddPluginSymbols,
    Assistant,
    SimulationPane,
    SimulationTiming,
    SimulationPlc,
    LightingPane,
    LightingResults,
    LightingYear,
    Help,
    Tutorial,
    About,
    VersionHistory,
    Legal,
    ReportBug,
    CheckForUpdates,
    InstallUpdate,
    DownloadUpdate,
    SkipUpdate,
    PostponeUpdate,
    LayoutSpaces,
    LayoutView,
    LayoutProperties,
    WiringChecklist,
    WiringWorkbench,
    LightingView,
    // Layout space (panel layout)
    NewEnclosure,
    NewRoom,
    LayoutSelect,
    LayoutRail,
    LayoutDuct,
    LayoutBusbar,
    LayoutCutout,
    LayoutPlatePlane,
    LayoutPartition,
    LayoutBarrier,
    LayoutSwingFrame,
    LayoutRoutingPath,
    LayoutReservation,
    LayoutRouteByHand,
    LayoutFollowRoute,
    LayoutSlantRoute,
    LayoutAutomaticStretch,
    LayoutRouteAutomatically,
    LayoutAccessory,
    Layout3dMacro,
    LayoutWallPart,
    LayoutInstallation,
    LayoutRackPart,
    LayoutFloorPart,
    LayoutPipeRun,
    LayoutFloorPlan,
    LayoutDrawWalls,
    LayoutInnerWalls,
    LayoutRoomDoor,
    LayoutRoomWindow,
    LayoutRoomPenetration,
    LayoutRoomEntry,
    LayoutFront,
    LayoutDoor,
    LayoutDoorInside,
    LayoutWalls,
    LayoutPlanes,
    Layout3d,
    LayoutWires,
    LayoutDuctFill,
    LayoutNetwork,
    LayoutHeat,
    LayoutLineup,
    LayoutDoorOpen,
    LayoutFramesOpen,
    LayoutSite,
    LayoutBuilding,
    LayoutPlotBoundary,
    LayoutReferencePoint,
    LayoutMeasure,
    LayoutMoveBuildings,
    LayoutEarthing,
    LayoutZones,
    LayoutPaperPlan,
    LayoutOpenWalls,
    LayoutHideFrontWalls,
    LayoutHideCeiling,
    LayoutHidePvModules,
    LayoutSeeThroughPv,
    LayoutOpenDucts,
    LayoutCoversOff,
    LayoutFit,
    LayoutNcData,
    LayoutReports,
    LayoutMountingPage,
    LayoutDrillingPage,
    LayoutModelViewPage,
    ModelViewSection,
    ModelViewExplode,
    // Wiring and mounting assistants
    WiringMode,
    MountingMode,
    WiringExport,
    TabletMode,
    // Simulation
    SimulationRun,
    SimulationPause,
    SimulationStep,
    SimulationReset,
    SimulationSpeed,
    SimulationExport,
    // Lighting
    LightingCalculate,
    LightingArrange,
    LightingFurniture,
    LightingTaskArea,
    LightingObserver,
    LightingEscapeRoute,
    LightingEmergency,
    LightingDaylight,
    LightingWithDaylight,
    LightingMoment,
    LightingMomentSet,
    LightingBlinds,
    LightingAutonomy,
    LightingSunHours,
    LightingWeather,
    LightingLevel,
    LightingFit,
    Lighting3d,
    LightingColours,
    LightingIsolines,
    LightingValues,
    LightingGlare,
}

/// Commands that need no open project: after File › Close project and at the start only
/// they run (the panes of the project stay in their places, empty, with the welcome page in
/// front); the others wait for a project.
const WITHOUT_PROJECT: &[Cmd] = &[
    Cmd::Backstage,
    Cmd::StartPage,
    Cmd::NewProject,
    Cmd::ProjectWizard,
    Cmd::NewFromTemplateFile,
    Cmd::OpenDemo,
    Cmd::OpenExample,
    Cmd::Open,
    Cmd::ImportProject,
    Cmd::Settings,
    Cmd::Quit,
    Cmd::CommandSearch,
    Cmd::CommandLine,
    Cmd::Theme,
    Cmd::UiScale,
    Cmd::TextContrast,
    Cmd::Language,
    Cmd::MinimizeRibbon,
    Cmd::Shortcuts,
    Cmd::CustomizeRibbon,
    Cmd::ManageWorkspaces,
    Cmd::ImportWorkspaces,
    Cmd::ExportWorkspaces,
    Cmd::ProjectManagement,
    Cmd::PartsManagement,
    Cmd::PartsFolders,
    Cmd::DataPortal,
    Cmd::ProjectServer,
    Cmd::KnownComputers,
    Cmd::Vault,
    Cmd::ManagePlugins,
    Cmd::Help,
    Cmd::Tutorial,
    Cmd::About,
    Cmd::VersionHistory,
    Cmd::Legal,
    Cmd::ReportBug,
    Cmd::CheckForUpdates,
    Cmd::InstallUpdate,
    Cmd::DownloadUpdate,
    Cmd::SkipUpdate,
    Cmd::PostponeUpdate,
];

/// The command acts on the open project (disabled while none is open).
pub fn needs_project(cmd: Cmd) -> bool {
    !WITHOUT_PROJECT.contains(&cmd)
}

/// The pane shows the open project (hidden while none is open).
pub fn pane_needs_project(pane: Pane) -> bool {
    ALL.iter().find(|d| d.pane == Some(pane)).is_none_or(|d| needs_project(d.cmd))
}

/// Commands that change the items of the current page: disabled on a page that
/// cannot be edited (released, generated, locked by another user).
pub fn changes_page(cmd: Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Cut
            | Cmd::Paste
            | Cmd::ReplaceSymbol
            | Cmd::CopySymbolToProject
            | Cmd::Delete
            | Cmd::Rotate
            | Cmd::Mirror
            | Cmd::BringToFront
            | Cmd::SendToBack
            | Cmd::MoveBy
            | Cmd::MultipleCopy
            | Cmd::Align
            | Cmd::Distribute
            | Cmd::AlignCoreLabels
            | Cmd::AutoConnectSelection
            | Cmd::JoinCollinear
            | Cmd::SpecialText
            | Cmd::PathFunctionText
            | Cmd::WireTool
            | Cmd::TextTool
            | Cmd::TextMode
            | Cmd::ConnDefTool
            | Cmd::CableDefTool
            | Cmd::StructureBoxTool
            | Cmd::RegionTool
            | Cmd::JunctionTool
            | Cmd::CornerTool
            | Cmd::CrossingTool
            | Cmd::BridgeTool
            | Cmd::InterruptionPoint
            | Cmd::PotentialPoint
            | Cmd::DeviceBoxTool
            | Cmd::DeviceConnectionTool
            | Cmd::LineTool
            | Cmd::RectTool
            | Cmd::CircleTool
            | Cmd::EllipseTool
            | Cmd::ArcTool
            | Cmd::SectorTool
            | Cmd::SplineTool
            | Cmd::PolylineTool
            | Cmd::PolygonTool
            | Cmd::InsertImage
            | Cmd::DimAligned
            | Cmd::DimHorizontal
            | Cmd::DimVertical
            | Cmd::ModelViewSection
            | Cmd::ModelViewExplode
    )
}

/// Keys of a command that cannot be changed (the clipboard keys of the system).
pub fn fixed_keys(cmd: Cmd) -> Option<&'static str> {
    match cmd {
        Cmd::Cut => Some("Ctrl+X"),
        Cmd::Copy => Some("Ctrl+C"),
        Cmd::Paste => Some("Ctrl+V"),
        _ => None,
    }
}

/// How a command is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Runs when clicked.
    Button,
    /// Switches something on or off (drawn pressed while on).
    Toggle,
    /// Opens a menu whose entries the application fills (lists that change).
    Menu,
}

pub struct Def {
    pub cmd: Cmd,
    /// Stable name: shortcuts, ribbon customisation, command search.
    pub id: &'static str,
    /// English title, translated where shown.
    pub title: &'static str,
    /// English tooltip, empty if the title says enough.
    pub tip: &'static str,
    pub icon: Icon,
    pub kind: Kind,
    /// Default shortcuts: `Ctrl+Y|Ctrl+Shift+Z`.
    pub keys: &'static str,
    /// The pane the command shows.
    pub pane: Option<Pane>,
    /// The page editor handles the keys itself (rotate the symbol being placed, …).
    pub canvas_keys: bool,
}

const fn d(cmd: Cmd, id: &'static str, title: &'static str, icon: Icon) -> Def {
    Def { cmd, id, title, tip: "", icon, kind: Kind::Button, keys: "", pane: None, canvas_keys: false }
}

impl Def {
    const fn tip(mut self, tip: &'static str) -> Def {
        self.tip = tip;
        self
    }
    const fn keys(mut self, keys: &'static str) -> Def {
        self.keys = keys;
        self
    }
    const fn toggle(mut self) -> Def {
        self.kind = Kind::Toggle;
        self
    }
    const fn menu(mut self) -> Def {
        self.kind = Kind::Menu;
        self
    }
    const fn pane(mut self, pane: Pane) -> Def {
        self.pane = Some(pane);
        self
    }
    const fn nav(self, tab: LeftTab) -> Def {
        self.pane(Pane::Navigator(tab))
    }
    const fn tool(self, tool: ToolPane) -> Def {
        self.pane(Pane::Tool(tool))
    }
    const fn canvas(mut self) -> Def {
        self.canvas_keys = true;
        self
    }

    /// The default shortcuts.
    pub fn default_keys(&self) -> Vec<Shortcut> {
        self.keys.split('|').filter(|k| !k.is_empty()).filter_map(Shortcut::parse).collect()
    }
}

use Cmd as C;
use Icon as I;

pub static ALL: &[Def] = &[
    // ---------------------------------------------------------------- file
    d(C::Backstage, "file", tr_const!("File"), I::File).tip(tr_const!("Open, save, import, export, print and the settings")),
    d(C::StartPage, "start_page", tr_const!("Welcome page"), I::Home).tool(ToolPane::Start).tip(tr_const!("New and recent projects, the demo and example projects, the tutorial and what is new")),
    d(C::NewProject, "new_project", tr_const!("New project"), I::FileNew).keys("Ctrl+N"),
    d(C::ProjectWizard, "project_wizard", tr_const!("Meter cabinet wizard…"), I::Template)
        .tip(tr_const!("A meter cabinet and its distribution from a few answers: site and grid operator, building and loads, the manufacturers of the parts")),
    d(C::NewFromTemplateFile, "new_from_template_file", tr_const!("From a template file…"), I::Template)
        .tip(tr_const!("Any project file: its settings, forms, structure, potentials and pages start the new project")),
    d(C::OpenDemo, "open_demo", tr_const!("Open demo project"), I::Book),
    d(C::OpenExample, "open_example", tr_const!("Example projects"), I::Book)
        .tip(tr_const!("Projects from a first circuit to a whole plant, each showing more of the features")),
    d(C::Open, "open", tr_const!("Open…"), I::FolderOpen).keys("Ctrl+O"),
    d(C::Save, "save", tr_const!("Save"), I::Save).keys("Ctrl+S"),
    d(C::SaveAs, "save_as", tr_const!("Save as…"), I::SaveAs).keys("Ctrl+Shift+S"),
    d(C::SaveAsSplit, "save_as_split", tr_const!("Save as split project…"), I::SaveAs)
        .tip(tr_const!("A folder with one small file per page, device and part instead of one project file, for version control such as git")),
    d(C::SaveAsProjectTemplate, "save_as_project_template", tr_const!("Save as project template…"), I::Template)
        .tip(tr_const!("Saves the project without revisions, checkpoints, review and wiring marks as a template for new projects, in the templates folder beside the bundled ones")),
    d(C::CopyProject, "copy_project", tr_const!("Copy project…"), I::Copy)
        .tip(tr_const!("Saves a copy of the project under another name: the whole project, without reports, the header data only or the header data with the interactive pages")),
    d(C::ShareLink, "share_link", tr_const!("Copy share link"), I::Copy)
        .tip(tr_const!("Copies an address of the web editor that holds the whole project: whoever opens it sees the project in the browser, without a server or an account")),
    d(C::CloseProject, "close_project", tr_const!("Close project"), I::Close).keys("Ctrl+Shift+F4")
        .tip(tr_const!("Closes the project, asking to save unsaved changes, and shows the welcome page")),
    d(C::ProjectTemplate, "project_template", tr_const!("Template parameters"), I::Template).tool(ToolPane::ProjectTemplate)
        .tip(tr_const!("Name, parameters, formulas and page conditions of the project as a template")),
    d(C::CheckInVault, "check_in_vault", tr_const!("Check in to Vault"), I::Upload),
    d(C::ImportProject, "import_project", tr_const!("Import project of another program…"), I::Download)
        .tip(tr_const!("Opens the project file of another program, such as Elektroplanung (.epr), as a new project")),
    d(C::ImportInto, "import_into", tr_const!("Import into open project"), I::Download).tool(ToolPane::ImportPreview)
        .tip(tr_const!("Reads a file of another system, such as a device list, and shows what it would add and change in the open project before anything is imported")),
    d(C::ImportDrawing, "import_drawing", tr_const!("Import DXF / DWG as page…"), I::Download)
        .tip(tr_const!("An old drawing as graphics on a new schematic page (lines, arcs, texts, blocks)")),
    d(C::InsertRefDrawing, "insert_ref_drawing", tr_const!("Reference drawing…"), I::Layer)
        .tip(tr_const!("Puts the DXF / DWG drawing of another trade under the page, linked to its file and placed by its origin at the page's scale; its elements cannot be edited")),
    d(C::ReloadRefDrawings, "reload_ref_drawings", tr_const!("Reload reference drawings"), I::Download)
        .tip(tr_const!("Reads the linked files of the reference drawings again; placement and the layers switched stay")),
    d(C::ImportKicadBoard, "import_kicad_board", tr_const!("Import KiCad board as device…"), I::Download)
        .tip(tr_const!("A board designed in KiCad as a device box with a connection point for every pin of its connectors, from its netlist")),
    d(C::ImportSettings, "import_settings", tr_const!("Import settings…"), I::Download),
    d(C::ImportPlotStyles, "import_plot_styles", tr_const!("Import plot styles…"), I::Download),
    d(C::ExportSettings, "export_settings", tr_const!("Export settings…"), I::Upload)
        .tip(tr_const!("Wire numbering, potentials, wire defaults and colours, marking, hose defaults, cross references and the check scheme as one file")),
    d(C::ImportParts, "import_parts", tr_const!("Import parts…"), I::Parts),
    d(C::ImportMacros, "import_macros", tr_const!("Import macros…"), I::Macro),
    d(C::ImportSymbols, "import_symbols", tr_const!("Import symbol library…"), I::Symbol),
    d(C::ImportPageTemplates, "import_page_templates", tr_const!("Import page templates…"), I::Template),
    d(C::PrintAll, "print_all", tr_const!("Print all pages…"), I::Print).keys("Ctrl+P").tip(tr_const!("Opens the print dialog of the system with the pages; in the browser, the browser's")),
    d(C::PrintPage, "print_page", tr_const!("Print current page…"), I::Print),
    d(C::ProjectProperties, "project_properties", tr_const!("Project properties…"), I::Info),
    d(C::ProjectMaintenance, "project_maintenance", tr_const!("Project maintenance…"), I::Settings)
        .tip(tr_const!("Removes what the project no longer uses and the accepted check messages no finding matches any more")),
    d(C::NewProjectId, "new_project_id", tr_const!("New project ID"), I::Info)
        .tip(tr_const!("Gives the project folder a new project ID, e.g. a folder copied by hand that is to be a project of its own")),
    d(C::ReplayConflicts, "replay_conflicts", tr_const!("Conflicts of the operation journal"), I::Warning).tool(ToolPane::ReplayConflicts)
        .tip(tr_const!("Changes of the operation journal that conflict with changes made to the files meanwhile, such as a git pull: keep the files' value or take the journal's, property by property")),
    d(C::Settings, "settings", tr_const!("Settings…"), I::Settings).tip(tr_const!("Project and user settings in one dialog")),
    d(C::Quit, "quit", tr_const!("Quit"), I::Quit),
    // ---------------------------------------------------------------- home
    d(C::Cut, "cut", tr_const!("Cut"), I::Cut),
    d(C::Copy, "copy", tr_const!("Copy"), I::Copy),
    d(C::Paste, "paste", tr_const!("Paste"), I::Paste).tip(tr_const!("Copy / cut / paste (devices get new tags)")),
    d(C::MultipleCopy, "multiple_copy", tr_const!("Multiple copy…"), I::MultiCopy),
    d(C::CopyToProject, "copy_to_project", tr_const!("Copy to project"), I::Copy).menu()
        .tip(tr_const!("Copies the selection of the page, or the current page without one, into another open project with new ids, drawn in that project's standard; the selection goes onto the page shown in the other project's window (a schematic, overview or graphics page), where it was on its own page; a page can also be dragged from the page list onto the window of the other project. Needs a second project in a window of its own (View › Windows › Open project in new window…)")),
    d(C::NewSchematicPage, "new_schematic_page", tr_const!("New schematic page"), I::SchematicPage),
    d(C::NewPage, "new_page", tr_const!("New page"), I::FileNew).menu().tip(tr_const!("Cover sheet, overview, graphics, report, mounting layout or a page template")),
    d(C::NewSubPage, "new_sub_page", tr_const!("New sub-page"), I::FileNew)
        .tip(tr_const!("A schematic page 3.1, 3.2, … after the current page, kept as sub-page when renumbering")),
    d(C::NewSection, "new_section", tr_const!("New section"), I::FolderOpen)
        .tip(tr_const!("A numbered section that holds pages like a directory; the page names start with its number (2.3.1)")),
    d(C::NewDocumentPage, "new_document_page", tr_const!("New document page…"), I::File).tip(tr_const!("Embeds a file (PDF, Word, Excel, image …) as a page")),
    d(C::PageProperties, "page_properties", tr_const!("Page properties"), I::PageProperties).tool(ToolPane::PageProperties),
    d(C::RenumberPages, "renumber_pages", tr_const!("Renumber pages…"), I::Renumber),
    d(C::SortPages, "sort_pages", tr_const!("Sort pages by designation"), I::Structure)
        .tip(tr_const!("Sorts the pages within their sections by their designation: the levels of the page tree and the order of the document kinds (structure management)")),
    d(C::MovePageUp, "move_page_up", tr_const!("Move page up"), I::ChevronUp),
    d(C::MovePageDown, "move_page_down", tr_const!("Move page down"), I::ChevronDown),
    d(C::DeletePage, "delete_page", tr_const!("Delete page"), I::Delete),
    d(C::DuplicatePage, "duplicate_page", tr_const!("Duplicate page"), I::Copy)
        .tip(tr_const!("Copies the selected pages of the page list after them: the copies get free page names and their devices new tags (Ctrl+click and Shift+click select several pages)")),
    d(C::CopyPages, "copy_pages", tr_const!("Copy pages"), I::Copy).tip(tr_const!("Copies the selected pages of the page list (Ctrl+C there)")),
    d(C::PastePages, "paste_pages", tr_const!("Paste pages"), I::Paste)
        .tip(tr_const!("Inserts the copied pages after the current page (Ctrl+V in the page list): the copies get free page names and their devices new tags")),
    d(C::SavePageAsTemplate, "save_page_as_template", tr_const!("Save page as template…"), I::Template),
    d(C::Undo, "undo", tr_const!("Undo"), I::Undo).keys("Ctrl+Z"),
    d(C::Redo, "redo", tr_const!("Redo"), I::Redo).keys("Ctrl+Y|Ctrl+Shift+Z"),
    d(C::UndoRest, "undo_rest", tr_const!("Undo the rest"), I::Undo).tip(tr_const!("When another user changed a part of the last step: takes back what nobody else changed")),
    d(C::Delete, "delete", tr_const!("Delete"), I::Delete).keys("Delete|Backspace").canvas(),
    d(C::DeleteCompletely, "delete_completely", tr_const!("Delete completely"), I::Delete)
        .keys("Ctrl+Delete")
        .tip(tr_const!("Deletes the selected devices from the whole project: their functions on all pages, their places in the panel layout and the 3D view, their device data; a selected terminal goes alone")),
    d(C::Rotate, "rotate", tr_const!("Rotate"), I::Rotate).keys("R").canvas().tip(tr_const!("Rotate (selection or symbol being placed)")),
    d(C::Mirror, "mirror", tr_const!("Mirror"), I::Mirror).keys("M").canvas().tip(tr_const!("Mirror (selection or symbol being placed)")),
    d(C::BringToFront, "bring_to_front", tr_const!("Bring to front"), I::ChevronUp)
        .tip(tr_const!("Draws the selected symbols, texts, pictures and shapes over the others of their kind")),
    d(C::SendToBack, "send_to_back", tr_const!("Send to back"), I::ChevronDown)
        .tip(tr_const!("Draws the selected symbols, texts, pictures and shapes under the others of their kind")),
    d(C::Align, "align", tr_const!("Align"), I::Align).menu(),
    d(C::Distribute, "distribute", tr_const!("Distribute"), I::Distribute).menu(),
    d(C::AlignCoreLabels, "align_core_labels", tr_const!("Align core labels…"), I::Align),
    d(C::MoveBy, "move_by", tr_const!("Move selection by…"), I::Move),
    d(C::Find, "find", tr_const!("Find…"), I::Find).keys("Ctrl+F").tip(tr_const!("Find and replace in the whole project")),
    d(C::CommandSearch, "command_search", tr_const!("Find a command…"), I::Find).keys("Ctrl+Shift+P|F3").tip(tr_const!("Every command of the editor and of the plugins by name")),
    d(C::CommandLine, "command_line", tr_const!("Command line"), I::Keyboard).keys("Ctrl+Shift+K").tip(tr_const!("Type a command of the editor or of a plugin by its name or a short alias (l line, rec rectangle, sa save) in the status bar and press Enter")),
    d(C::SelectAll, "select_all", tr_const!("Select all"), I::SelectAll).keys("Ctrl+A").canvas(),
    d(C::SelectTool, "select_tool", tr_const!("Select"), I::Select).tip(tr_const!("Select / move (Esc)")),
    // ---------------------------------------------------------------- insert
    d(C::SpecialText, "special_text", tr_const!("Special text"), I::SpecialText)
        .menu()
        .tip(tr_const!("Special text: project and page properties such as {page} or {prop:Name} are filled in when the page is drawn")),
    d(C::PathFunctionText, "path_function_text", tr_const!("Path function text"), I::PathText)
        .tip(tr_const!("Function text of the functions in this column that have none of their own (device list, terminal, plug and PLC diagrams)")),
    d(C::WireTool, "wire_tool", tr_const!("Wire"), I::Wire).keys("W").tip(tr_const!("Draw connections")),
    d(C::TextTool, "text_tool", tr_const!("Text"), I::Text).keys("T").tip(tr_const!("Place text")),
    d(C::ConnDefTool, "connection_definition", tr_const!("Connection definition point"), I::ConnDef)
        .tip(tr_const!("Connection definition point: defines number, colour, cross-section and cable core of a connection")),
    d(C::CableDefTool, "cable_definition", tr_const!("Cable definition"), I::CableDef)
        .tip(tr_const!("Cable definition: draw a line across the wires that are cores of a cable")),
    d(C::StructureBoxTool, "structure_box", tr_const!("Structure box"), I::StructureBox)
        .tip(tr_const!("Structure box: draw a rectangle around an area whose devices take other function (=) or location (+) identifiers than the page")),
    d(C::RegionTool, "region_tool", tr_const!("Region"), I::Region)
        .tip(tr_const!("Region: draw an outline of any shape whose devices take its structure identifiers and property values")),
    d(C::JunctionTool, "t_junction", tr_const!("T-junction"), I::Junction)
        .tip(tr_const!("Directed T-junction: where three wires meet, names the device the two wires of the connection start from and the order of their targets")),
    d(C::CornerTool, "corner", tr_const!("Corner"), I::Corner)
        .tip(tr_const!("Corner: two wires at a right angle; with Auto-connect on, connection points facing its arms are wired to it")),
    d(C::CrossingTool, "crossing", tr_const!("Crossing"), I::Crossing)
        .tip(tr_const!("Directed crossing: connects the two wires crossing there; each end of its line is wired straight on first and across second")),
    d(C::BridgeTool, "bridge", tr_const!("Bridge"), I::Bridge)
        .tip(tr_const!("Bridge: four wires; the connection comes in at one side and goes to the three others, the opposite side first")),
    d(C::InterruptionPoint, "interruption_point", tr_const!("Interruption point"), I::Interruption),
    d(C::PotentialPoint, "potential_point", tr_const!("Potential"), I::Potential),
    d(C::DeviceBoxTool, "device_box", tr_const!("Device box"), I::DeviceBox)
        .tip(tr_const!("Device box: draw a box of any size as a device (power supply, measuring instrument, control module)")),
    d(C::DeviceConnectionTool, "device_connection_point", tr_const!("Device connection point"), I::DeviceConnection)
        .tip(tr_const!("Device connection point: placed on a device box it is a connection of its device, numbered on")),
    d(C::InsertMacro, "insert_macro", tr_const!("Macro…"), I::Macro),
    d(C::SaveSelectionAsMacro, "save_selection_as_macro", tr_const!("Save selection as macro…"), I::Save),
    d(C::SavePageAsMacro, "save_page_as_macro", tr_const!("Save page as macro…"), I::Save),
    d(C::LineTool, "line_tool", tr_const!("Line"), I::Line),
    d(C::RectTool, "rectangle_tool", tr_const!("Rectangle"), I::Rect),
    d(C::CircleTool, "circle_tool", tr_const!("Circle"), I::Circle),
    d(C::EllipseTool, "ellipse_tool", tr_const!("Ellipse"), I::Ellipse),
    d(C::ArcTool, "arc_tool", tr_const!("Arc"), I::Arc),
    d(C::SectorTool, "sector_tool", tr_const!("Sector"), I::Sector).tip(tr_const!("Pie of a circle: centre, start point and end point")),
    d(C::SplineTool, "spline_tool", tr_const!("Spline"), I::Spline).tip(tr_const!("Smooth curve through the clicked points")),
    d(C::PolylineTool, "polyline_tool", tr_const!("Polyline"), I::Polyline),
    d(C::PolygonTool, "polygon_tool", tr_const!("Polygon"), I::Polygon),
    d(C::InsertImage, "image", tr_const!("Image…"), I::Image).tip(tr_const!("PNG or JPEG bitmap, e.g. a logo or a photo")),
    d(C::DimAligned, "dimension_aligned", tr_const!("Aligned"), I::Dimension),
    d(C::DimHorizontal, "dimension_horizontal", tr_const!("Horizontal"), I::Dimension),
    d(C::DimVertical, "dimension_vertical", tr_const!("Vertical"), I::Dimension),
    d(C::CommentTool, "comment_tool", tr_const!("Comment"), I::Comment).tip(tr_const!("Place a comment on the page")),
    d(C::Markup, "markup", tr_const!("Markup"), I::Markup).menu().tip(tr_const!("Redline: to be changed · Greenline: changed as built")),
    // ---------------------------------------------------------------- edit
    d(C::AutoConnect, "auto_connect", tr_const!("Auto-connect"), I::AutoConnect)
        .toggle()
        .tip(tr_const!("Draw connections between facing connection points when symbols are placed or moved")),
    d(C::KeepConnections, "keep_connections", tr_const!("Keep connections"), I::KeepConnections)
        .toggle()
        .tip(tr_const!("Moved symbols pull their wires along and moved wires stay on the connection points they end at. Alt held while dragging reverses it; drag an end of a selected wire to disconnect it")),
    d(C::Route, "route", tr_const!("Route"), I::Route).toggle().tip(tr_const!("The wire tool routes around symbols and other wires")),
    d(C::SnapEndpoint, "snap_endpoint", tr_const!("Endpoint"), I::SnapEndpoint).toggle().tip(tr_const!("Snap to the ends of wires, lines and arcs and to connection points")),
    d(C::SnapMidpoint, "snap_midpoint", tr_const!("Midpoint"), I::SnapMidpoint).toggle().tip(tr_const!("Snap to the middle of wires, lines and arcs")),
    d(C::SnapIntersection, "snap_intersection", tr_const!("Intersection"), I::SnapIntersection).toggle().tip(tr_const!("Snap to where wires, lines, circles and arcs cross")),
    d(C::SnapPerpendicular, "snap_perpendicular", tr_const!("Perpendicular"), I::SnapPerpendicular).toggle().tip(tr_const!("Snap to the point where a line from the last point meets a wire or line at a right angle")),
    d(C::SnapTangent, "snap_tangent", tr_const!("Tangent"), I::SnapTangent).toggle().tip(tr_const!("Snap to the point where a line from the last point touches a circle or arc")),
    d(C::SnapCentre, "snap_centre", tr_const!("Centre point"), I::SnapCentre).toggle().tip(tr_const!("Snap to the centre of circles, arcs and ellipses")),
    d(C::EnterCoordinates, "enter_coordinates", tr_const!("Enter coordinates…"), I::Keyboard)
        .keys("F8")
        .tip(tr_const!("While a tool waits for a point: type it in mm as x y from the base point, @dx dy or @length<angle from the last point, or !x y on the page; it acts like a click")),
    d(C::SetBasePoint, "set_base_point", tr_const!("Set base point"), I::Pin)
        .toggle()
        .tip(tr_const!("The next click or typed point becomes the base point of this page: the status bar shows the coordinates relative to it and typed x y start from it; !x y types a page point")),
    d(C::ResetBasePoint, "reset_base_point", tr_const!("Reset base point"), I::Home).tip(tr_const!("The coordinates start from the page origin again")),
    d(C::Increment, "increment", tr_const!("Increment"), I::Move).menu().tip(tr_const!("The step of the arrow keys that move the selection or the keyboard cursor: the grid size or a step of its own")),
    d(C::GridUnits, "grid_units", tr_const!("Coordinates in grid units"), I::Grid).toggle().tip(tr_const!("The status bar counts the coordinates in steps of the grid instead of mm")),
    d(C::KeyboardCursor, "keyboard_cursor", tr_const!("Keyboard cursor"), I::Select)
        .toggle()
        .keys("F9")
        .tip(tr_const!("A cursor on the page for the keys: the arrow keys move it by the increment, Shift with an arrow jumps to the next insertion or connection point, Enter clicks there with the tool; the arrow keys also show it when nothing is selected, moving the mouse hides it")),
    d(C::TextMode, "text_mode", tr_const!("Text mode"), I::Text)
        .toggle()
        .keys("Shift+T")
        .tip(tr_const!("Switches text mode on or off: every text of the selected symbol or wire, and then of the one clicked, is shown with a frame, empty ones too; drag a text to move it, turn it by its handle, make its box narrower or wider by its side grips and format it in the bar below it. Text mode stays on until Esc or this command ends it")),
    d(C::AutoConnectSelection, "auto_connect_selection", tr_const!("Auto-connect selection"), I::AutoConnect)
        .tip(tr_const!("Connects free connection points of the selected symbols with facing ones")),
    d(C::JoinCollinear, "join_collinear", tr_const!("Join collinear wires"), I::Join).tip(tr_const!("Joins wire pieces in a line where nothing else connects (current page)")),
    d(C::ApplyConnDefs, "apply_connection_definitions", tr_const!("Apply connection definitions"), I::ConnDef)
        .tip(tr_const!("All connections take the values of their connection definition points")),
    d(C::ActiveLayer, "active_layer", tr_const!("Layer"), I::Layer).menu(),
    d(C::Properties, "properties", tr_const!("Properties…"), I::Properties).keys("F2").tip(tr_const!("The properties of the selection in a window beside the page")),
    d(C::RenameDevice, "rename_device", tr_const!("Rename device…"), I::Device),
    d(C::RenameCable, "rename_cable", tr_const!("Rename cable…"), I::CableDef),
    d(C::PartSelection, "part_selection", tr_const!("Part selection…"), I::Parts),
    d(C::ShowInLayout, "show_in_layout", tr_const!("Show in panel layout"), I::Enclosure).tip(tr_const!("The selected device in the layout of its cabinet or room")),
    d(C::ShowIn3d, "show_in_3d", tr_const!("Show in 3D view"), I::Cube).keys("Ctrl+Shift+D").tip(tr_const!("The selected device in the 3D view of its cabinet or room, seen from close by")),
    d(C::ShowInSchematic, "show_in_schematic", tr_const!("Show in schematic"), I::Symbol)
        .keys("Ctrl+Shift+E")
        .tip(tr_const!("What is selected in the panel layout or the 3D view on its page of the schematic: the main function of a device, the wires of a connection, the cores of a cable")),
    d(C::CrossSelect, "cross_select", tr_const!("Cross-select mode"), I::CrossRef)
        .toggle()
        .keys("Ctrl+Shift+X")
        .tip(tr_const!("What is selected in the schematic is selected in the panel layout and the 3D view too, and the other way round: devices, terminals, wires and cables")),
    // ---------------------------------------------------------------- view
    d(C::FitPage, "fit_page", tr_const!("Fit page"), I::Fit).keys("F|Home").canvas(),
    d(C::ZoomActual, "zoom_actual", tr_const!("Zoom 100 %"), I::Scale).tip(tr_const!("Real size on a 96 dpi screen")),
    d(C::ZoomIn, "zoom_in", tr_const!("Zoom in"), I::ZoomIn),
    d(C::ZoomOut, "zoom_out", tr_const!("Zoom out"), I::ZoomOut),
    d(C::ViewBack, "view_back", tr_const!("View back"), I::ChevronLeft)
        .keys("Alt+Left")
        .tip(tr_const!("Goes back to the view before: the page and the zoom shown before a fit, a jump to another page or item, or zooming and panning")),
    d(C::ViewForward, "view_forward", tr_const!("View forward"), I::ChevronRight).keys("Alt+Right").tip(tr_const!("Goes forward to the view left by View back")),
    d(C::PreviousPage, "previous_page", tr_const!("Previous page"), I::Previous).keys("PageUp"),
    d(C::NextPage, "next_page", tr_const!("Next page"), I::Next).keys("PageDown"),
    d(C::NextPane, "next_pane", tr_const!("Next pane"), I::Panes).keys("F6"),
    d(C::PreviousPane, "previous_pane", tr_const!("Previous pane"), I::Panes).keys("Shift+F6"),
    d(C::HidePane, "hide_pane", tr_const!("Hide pane to edge"), I::ChevronLeft).tip(tr_const!("Hides the active pane to a tab on its edge of the window; the pane shows while the pointer is over the tab")),
    d(C::DockPane, "dock_pane", tr_const!("Dock pane"), I::Pin).tip(tr_const!("Puts a pane hidden to an edge back into the workspace")),
    d(C::NextOpenPane, "next_open_pane", tr_const!("Next open pane"), I::Panes)
        .keys("Ctrl+F6")
        .tip(tr_const!("Goes to the next of all open panes: tabs behind others, floating panes, panes in windows of their own and panes hidden to an edge")),
    d(C::PreviousOpenPane, "previous_open_pane", tr_const!("Previous open pane"), I::Panes).keys("Ctrl+Shift+F6"),
    d(C::NextTab, "next_tab", tr_const!("Next tab"), I::Next).keys("Ctrl+PageDown|Alt+PageDown").tip(tr_const!("Shows the next tab of the tabs the pane in use is one of")),
    d(C::PreviousTab, "previous_tab", tr_const!("Previous tab"), I::Previous).keys("Ctrl+PageUp|Alt+PageUp"),
    d(C::NextPageTab, "next_page_tab", tr_const!("Next page tab"), I::Next).keys("Ctrl+Tab"),
    d(C::PreviousPageTab, "previous_page_tab", tr_const!("Previous page tab"), I::Previous).keys("Ctrl+Shift+Tab"),
    d(C::ClosePageTab, "close_page_tab", tr_const!("Close page tab"), I::Close).keys("Ctrl+W"),
    d(C::FreezePage, "freeze_page", tr_const!("Freeze page"), I::Pin)
        .toggle()
        .tip(tr_const!("Keeps the page where it is: cross references and jumps from the navigators open their target in a second page")),
    d(C::Grid, "grid", tr_const!("Grid"), I::Grid).toggle(),
    d(C::GridSize, "grid_size", tr_const!("Grid size"), I::Grid).menu(),
    d(C::ConnectionPoints, "connection_points", tr_const!("Connection points"), I::Pins).toggle(),
    d(C::RevisionMarks, "revision_marks", tr_const!("Revision marks"), I::RevisionMarks).toggle(),
    d(C::MacroBoxes, "macro_boxes", tr_const!("Macro boxes"), I::MacroBoxes).toggle().tip(tr_const!("Window macros placed on the pages (not printed)")),
    d(C::SwitchedOffOptions, "switched_off_options", tr_const!("Switched-off options"), I::SwitchedOffOptions)
        .toggle()
        .tip(tr_const!("Draws what switched-off options keep on the pages faint, else it is hidden; it is never printed")),
    d(C::WireColours, "wire_colours", tr_const!("Wire colours"), I::WireColours)
        .toggle()
        .tip(tr_const!("Draw wires in their colour (also in PDF and SVG); saved with the project")),
    d(C::HighlightDevice, "highlight_device", tr_const!("Highlight device"), I::Eye)
        .toggle()
        .tip(tr_const!("The selected device is highlighted on every page: a coil with all its contacts, the other functions of the device")),
    d(C::Panes, "panes", tr_const!("Panes"), I::Panes).menu().tip(tr_const!("Show or hide panes; drag a tab to dock it elsewhere")),
    d(C::WorkspaceSchematic, "workspace_schematic", tr_const!("Schematic"), I::File).toggle(),
    d(C::WorkspacePanel, "workspace_panel", tr_const!("Panel layout"), I::Enclosure).toggle(),
    d(C::WorkspaceWiring, "workspace_wiring", tr_const!("Wiring"), I::Wiring)
        .toggle()
        .tip(tr_const!("Wiring assistant: checklist of the wires with 3D view and progress (tablet: open the web app with #wiring)")),
    d(C::WorkspaceMounting, "workspace_mounting", tr_const!("Mounting"), I::Mounting).toggle(),
    d(C::WorkspaceReview, "workspace_review", tr_const!("Review"), I::Comment).toggle(),
    d(C::WorkspacePreplanning, "workspace_preplanning", tr_const!("Pre-planning"), I::Preplanning).toggle(),
    d(C::WorkspaceSimulation, "workspace_simulation", tr_const!("Simulation"), I::Simulation)
        .toggle()
        .tip(tr_const!("Simulate the circuits of the project: operate the buttons and switches on the page and watch the wires, lamps and relays")),
    d(C::WorkspaceLighting, "workspace_lighting", tr_const!("Lighting"), I::Lighting)
        .toggle()
        .tip(tr_const!("Lighting calculation: the rooms of a level with their luminaires and the calculated illuminance as a map")),
    d(C::SavedWorkspaces, "workspace_open", tr_const!("Workspaces"), I::Workspace).menu(),
    d(C::SaveWorkspace, "workspace_save", tr_const!("Save workspace…"), I::Save)
        .tip(tr_const!("Saves the workspace, the arrangement of the panels and the open windows")),
    d(C::ManageWorkspaces, "workspace_manage", tr_const!("Manage workspaces…"), I::Settings)
        .tip(tr_const!("Copies the saved workspaces, describes them, exports them one by one or puts a built-in workspace in their place")),
    d(C::ImportWorkspaces, "workspace_import", tr_const!("Import workspaces…"), I::Download)
        .tip(tr_const!("Adds the workspaces of a file exported on this or another computer; a name in use gets a number")),
    d(C::ExportWorkspaces, "workspace_export", tr_const!("Export workspaces…"), I::Upload).tip(tr_const!("Writes the saved workspaces to a file for another computer")),
    d(C::ResetLayout, "reset_layout", tr_const!("Reset pane layout"), I::Panes).tip(tr_const!("Puts the panes of this workspace back at their default places and closes its floating panes")),
    d(C::PaneInWindow, "pane_in_window", tr_const!("Pane in new window"), I::Float)
        .tip(tr_const!("Shows the pane clicked last (properties, a navigator, a tool, …) in a window of its own, to move to another monitor; dragging its tab out of the window does the same")),
    d(C::View3dInWindow, "view_3d_in_window", tr_const!("3D view in new window"), I::Float)
        .tip(tr_const!("Shows the 3D view of the panel layout in a window of its own, to move to another monitor and maximize")),
    d(C::PageInWindow, "page_in_window", tr_const!("Page in new window"), I::Float)
        .tip(tr_const!("Shows the page in a window of its own with the ribbon, to move to another monitor; edits stay in step with the main window")),
    d(C::OpenInNewWindow, "open_in_new_window", tr_const!("Open project in new window…"), I::FolderOpen)
        .tip(tr_const!("Opens a project in a window of its own beside the open ones; the panes follow the window in front")),
    d(C::NewInNewWindow, "new_in_new_window", tr_const!("New project in new window"), I::FileNew)
        .tip(tr_const!("Starts a project in a window of its own beside the open ones; the panes follow the window in front")),
    d(C::PageToMainWindow, "page_to_main_window", tr_const!("Page back to main window"), I::Panes).tip(tr_const!("Puts the page back into the main window")),
    d(C::MainWorkingWindow, "main_working_window", tr_const!("Main working window"), I::Pin)
        .toggle()
        .tip(tr_const!("Marks the window in use as the main working window, where the pages you open go; when a window of panes is marked, Page in new window puts the page there too")),
    d(C::PageBeside3d, "page_beside_3d", tr_const!("Page beside the 3D view"), I::SplitRight).tip(tr_const!("Shows the page and the 3D view side by side in this workspace")),
    d(C::SecondPageRight, "second_page_right", tr_const!("Second page on the right"), I::SplitRight)
        .tip(tr_const!("Shows a second page of the project on the right of the page, with its own zoom; the page clicked last is the one the ribbon works on")),
    d(C::SecondPageBelow, "second_page_below", tr_const!("Second page below"), I::SplitDown)
        .tip(tr_const!("Shows a second page of the project below the page, with its own zoom; the page clicked last is the one the ribbon works on")),
    d(C::SecondPageInWindow, "second_page_in_window", tr_const!("Second page in new window"), I::Float)
        .tip(tr_const!("Shows a second page of the project in a window of its own, to move to another monitor")),
    d(C::GatherWindows, "gather_windows", tr_const!("Gather windows"), I::Windows)
        .tip(tr_const!("Brings the windows of the panes onto the monitor of the main window (after a monitor was disconnected)")),
    d(C::FullScreen, "full_screen", tr_const!("Full screen"), I::FullScreen).keys("F11").tip(tr_const!("Shows the window in use full screen; F11 again ends it")),
    d(C::Theme, "theme", tr_const!("Theme"), I::Theme).menu(),
    d(C::UiScale, "ui_scale", tr_const!("UI scale"), I::Scale).menu(),
    d(C::TextContrast, "text_contrast", tr_const!("Text contrast"), I::Theme)
        .menu()
        .tip(tr_const!("Makes the text of the user interface lighter in the dark theme and darker in the light theme")),
    d(C::Language, "language", tr_const!("Language"), I::Language).menu(),
    d(C::MinimizeRibbon, "minimize_ribbon", tr_const!("Minimize the ribbon"), I::ChevronUp).keys("Ctrl+F1"),
    // ---------------------------------------------------------------- engineering
    d(C::DeviceNumbering, "device_numbering", tr_const!("Device numbering…"), I::Numbering)
        .tip(tr_const!("Numbers the device tags per structure and identifying letter in schematic order (page, column, top to bottom)")),
    d(C::DeviceTags, "device_tags", tr_const!("Device tags…"), I::Numbering)
        .tip(tr_const!("How new devices get their tags: by a format with the page, column and row where they are placed, or by identifying letters and a counter")),
    d(C::WireNumbering, "wire_numbering", tr_const!("Wire numbering…"), I::Numbering),
    d(C::UpdateReportBlocks, "update_report_blocks", tr_const!("Update report blocks"), I::Report),
    d(C::PdfInLanguage, "pdf_in_language", tr_const!("Export as PDF in language"), I::Languages).menu(),
    d(C::CheckSettings, "check_settings", tr_const!("Check settings…"), I::Settings).tip(tr_const!("Check settings: checks, message levels, accepted messages")),
    d(C::CheckAgain, "check_again", tr_const!("Check again"), I::Check).tip(tr_const!("Check the project as it is now")),
    d(C::CrossReferences, "cross_references", tr_const!("Cross references…"), I::CrossRef)
        .tip(tr_const!("Format of cross references, structure of the target page, interruption points, contact images")),
    d(C::WireCrossings, "wire_crossings", tr_const!("Wire crossings…"), I::Wire)
        .tip(tr_const!("How wires jump over the wires they cross, how T-connections are marked, which end of a connection is its source and whether moved items route their connections anew")),
    d(C::ExchangeConnectionEnds, "exchange_source_target", tr_const!("Exchange source and target"), I::Mirror)
        .tip(tr_const!("Turns the connection of the selected wire round: its source becomes the target; the terminations stay at their connection points")),
    d(C::Marking, "marking", tr_const!("Marking…"), I::Marking),
    d(C::Shortcuts, "shortcuts", tr_const!("Keyboard shortcuts…"), I::Keyboard),
    d(C::CustomizeRibbon, "customize_ribbon", tr_const!("Customize the ribbon…"), I::Settings),
    // ---------------------------------------------------------------- panes
    d(C::PagesPane, "pages_pane", tr_const!("Pages"), I::File).nav(LeftTab::Pages),
    d(C::DevicesPane, "devices_pane", tr_const!("Devices"), I::Device).nav(LeftTab::Devices),
    d(C::ConnectionsPane, "connections_pane", tr_const!("Connections"), I::Wire).nav(LeftTab::Connections),
    d(C::CablesPane, "cables_pane", tr_const!("Cables"), I::Cable).nav(LeftTab::Cables),
    d(C::LayersPane, "layers_pane", tr_const!("Layers"), I::Layer).nav(LeftTab::Layers),
    d(C::MessagesPane, "messages_pane", tr_const!("Messages"), I::Warning).nav(LeftTab::Check).keys("F4").tip(tr_const!("Results of the project check")),
    d(C::ReviewPane, "review_pane", tr_const!("Review"), I::Comment).nav(LeftTab::Review).tip(tr_const!("Comments and markup")),
    d(C::UnplacedPane, "unplaced_pane", tr_const!("Unplaced"), I::Unplaced).nav(LeftTab::Unplaced).tip(tr_const!("Functions of the project data not placed yet")),
    d(C::PlcPane, "plc_pane", tr_const!("PLC"), I::Plc).nav(LeftTab::Plc),
    d(C::StripsPane, "strips_pane", tr_const!("Strips / plugs"), I::Terminal).nav(LeftTab::Strips),
    d(C::InsertCenter, "insert_center", tr_const!("Insert center"), I::InsertCenter)
        .pane(Pane::Library)
        .keys("Insert")
        .tip(tr_const!("Symbols, macros, devices and unplaced functions: search, favorites, recently used")),
    d(C::PropertiesPane, "properties_pane", tr_const!("Properties pane"), I::Properties).pane(Pane::Properties),
    d(C::ReportsPane, "reports", tr_const!("Reports"), I::Report).tool(ToolPane::Reports),
    d(C::TablesPane, "edit_in_table", tr_const!("Edit in table"), I::Table)
        .tool(ToolPane::Tables)
        .tip(tr_const!("Devices, connections and terminals: filter, fill, find and replace, CSV")),
    d(C::FindPane, "find_results", tr_const!("Find results"), I::Find).tool(ToolPane::Find),
    d(C::CableEditor, "cables", tr_const!("Cables"), I::Cable).tool(ToolPane::Cables),
    d(C::Potentials, "potentials", tr_const!("Potentials"), I::Potential).tool(ToolPane::Potentials),
    d(C::ConnectionClasses, "connection_classes", tr_const!("Connection classes"), I::Wire)
        .tool(ToolPane::ConnectionClasses)
        .tip(tr_const!("Colour, cross-section and wire type that wires take by class, without joining their nets")),
    d(C::TerminalStrips, "terminal_strips", tr_const!("Terminal strips"), I::Terminal).tool(ToolPane::TerminalStrips),
    d(C::NewTerminalStrip, "new_terminal_strip", tr_const!("New terminal strip…"), I::Terminal).tip(tr_const!("A terminal strip without terminals: add spare terminals to it, or place terminals with its tag")),
    d(C::Plugs, "plugs", tr_const!("Plugs"), I::Plug).tool(ToolPane::Plugs),
    d(C::PlcOverview, "plc_overview", tr_const!("PLC overview"), I::Plc).tool(ToolPane::PlcOverview),
    d(C::PlcHardware, "plc_hardware", tr_const!("PLC hardware and bus topology"), I::Plc)
        .tool(ToolPane::PlcHardware)
        .tip(tr_const!("Stations, racks, modules, bus systems, AutomationML exchange with PLC tools")),
    d(C::Macros, "macros", tr_const!("Macros"), I::Macro).tool(ToolPane::Macros),
    d(C::Harnesses, "harnesses", tr_const!("Harnesses"), I::Harness).tool(ToolPane::Harnesses),
    d(C::FieldWiring, "field_wiring", tr_const!("Field wiring"), I::Field)
        .tool(ToolPane::FieldWiring)
        .tip(tr_const!("Plant layout, route network, field cable planning, equipotential bonding and cable accessories")),
    d(C::Revisions, "revisions", tr_const!("Revisions"), I::Clock).tool(ToolPane::Revisions).tip(tr_const!("Revisions, approval and release")),
    d(C::Compare, "compare", tr_const!("Compare and checkpoints"), I::Compare)
        .tool(ToolPane::Compare)
        .tip(tr_const!("Compare with a revision, a checkpoint or another project file and take differences over")),
    d(C::ChangeRequests, "change_requests", tr_const!("Change requests"), I::ChangeRequest).tool(ToolPane::ChangeRequests),
    d(C::Branches, "branches", tr_const!("Project branches"), I::Compare)
        .tool(ToolPane::Branches)
        .tip(tr_const!("Branches of the project folder: changes kept apart, reviewed and merged")),
    d(C::Preplanning, "preplanning", tr_const!("Pre-planning"), I::Preplanning)
        .tool(ToolPane::Preplanning)
        .tip(tr_const!("Plant segments with planned devices before the schematic")),
    d(C::SingleLine, "single_line", tr_const!("Single-line / multi-line"), I::SingleLine)
        .tool(ToolPane::SingleLine)
        .tip(tr_const!("Plan devices in the single-line diagram, generate the schematic and keep both in sync")),
    d(C::Process, "fluid_and_process", tr_const!("Fluid and process"), I::Fluid).tool(ToolPane::Process).tip(tr_const!("Hose defaults and PCT loops of the pre-planning")),
    d(C::Electrical, "electrical_calculations", tr_const!("Electrical calculations"), I::Calculator)
        .tool(ToolPane::Electrical)
        .tip(tr_const!("Short circuit, selectivity, loads, EMC, functional safety and verification against rule sets")),
    d(C::Inspection, "inspection_pane", tr_const!("Inspection and test report"), I::Check)
        .tool(ToolPane::Inspection)
        .tip(tr_const!("Initial verification (IEC 60364-6, DIN VDE 0100-600): filled in from the schematic, the results entered here")),
    d(C::Integration, "enterprise_integration", tr_const!("Enterprise integration"), I::Integration)
        .tool(ToolPane::Integration)
        .tip(tr_const!("Exchange with ERP, PDM, PLM, ECAD, MCAD, procurement and wiring machines")),
    d(C::ProjectLanguages, "project_languages", tr_const!("Project languages"), I::Languages)
        .tool(ToolPane::Languages)
        .tip(tr_const!("Translate the project texts; documentation per language")),
    d(C::Configurator, "configurator", tr_const!("Configurator"), I::Configurator).tool(ToolPane::Configurator).tip(tr_const!("Generate pages from page macros by options and rules")),
    d(C::ProjectManagement, "project_management", tr_const!("Project management"), I::Management)
        .tool(ToolPane::Projects)
        .tip(tr_const!("Project database, batch changes of project properties, subprojects, options, archives and verification")),
    d(C::Structure, "structure_management", tr_const!("Structure management"), I::Structure)
        .tool(ToolPane::Structure)
        .tip(tr_const!("Structure identifiers (IEC 81346), templates and work areas")),
    d(C::PropertyDatabase, "property_database", tr_const!("Property database"), I::Database)
        .tool(ToolPane::PropertyDatabase)
        .tip(tr_const!("Property definitions, function definitions, placement schemes and the values of all objects")),
    d(C::EditFormat, "edit_format", tr_const!("Format…"), I::Calculator).tip(tr_const!("Edits the format of a block property as text or as a list of elements")),
    d(C::SymbolEditor, "symbol_editor", tr_const!("Symbol editor"), I::SymbolEditor).tool(ToolPane::SymbolEditor),
    d(C::EditSymbol, "edit_symbol", tr_const!("Edit symbol"), I::SymbolEditor)
        .tip(tr_const!("Edits the definition of the symbol the selection is placed with")),
    d(C::ReplaceSymbol, "replace_symbol", tr_const!("Replace symbol…"), I::ReplaceSymbol)
        .tip(tr_const!("Draws the selected symbols with another symbol: their data stay and their wires follow the connection points")),
    d(C::BulkReplaceSymbols, "bulk_replace_symbols", tr_const!("Bulk replace symbols"), I::ReplaceSymbol)
        .tool(ToolPane::BulkReplace)
        .tip(tr_const!("Draws chosen placements of a symbol throughout the project with another symbol in one undo step, without selecting them on the pages")),
    d(C::PlaceInAnotherRepresentation, "place_in_another_representation", tr_const!("Place in another representation"), I::SingleLine)
        .tip(tr_const!("Draws the function of the selected symbol once more, e.g. on a single-line or overview page: the new symbol shows its data")),
    d(C::CopySymbolToProject, "copy_symbol_to_project", tr_const!("Copy symbol into project and edit"), I::SymbolEditor)
        .tip(tr_const!("Copies the built-in symbol of the selection into the symbols of the project, draws the selected symbols with the copy and opens it in the symbol editor")),
    d(C::Forms, "forms", tr_const!("Forms and frames"), I::Forms).tool(ToolPane::Forms).tip(tr_const!("Title blocks, plot frames and page templates")),
    d(C::LibraryItems, "library_items", tr_const!("Library items"), I::Clock)
        .tool(ToolPane::LibraryItems)
        .tip(tr_const!("The library items of the project with their hashes, changed dates and revisions")),
    d(C::SyncLibrary, "sync_library", tr_const!("Synchronize library…"), I::Compare)
        .tip(tr_const!("Synchronizes the library items of the project from its master library or another project folder by their hashes and histories, with the fields each item changes: newer items are taken, older ones kept (desktop only)")),
    d(C::CheckLibraryFiles, "check_library_files", tr_const!("Check library files"), I::Check)
        .tip(tr_const!("Reads every library file of the project folder and applies those another program changed, added or removed as one undo step; the editor also looks every 2 seconds, this check finds every change (desktop only)")),
    d(C::ReportBlocks, "report_blocks", tr_const!("Report blocks"), I::Report).tool(ToolPane::ReportBlocks).tip(tr_const!("Generate report pages per strip, plug, cable or device")),
    d(C::ReportDesigner, "report_designer", tr_const!("Report designer"), I::Table).tool(ToolPane::ReportDesigner).tip(tr_const!("Make reports of your own from formats: the objects, filter, groups, sorts and columns, with a preview")),
    d(C::PartsManagement, "parts_management", tr_const!("Parts management"), I::Parts).tool(ToolPane::Parts),
    d(C::PartsFolders, "parts_folders", tr_const!("Parts folders…"), I::Database)
        .tip(tr_const!("The parts folders the parts database is kept in: switch, add a folder, start a new database")),
    d(C::DataPortal, "data_portal", tr_const!("Data portal"), I::Database)
        .tool(ToolPane::DataPortal)
        .tip(tr_const!("Search the parts server by catalog, product group and technical data, add parts and check the database for updates")),
    d(C::ProjectServer, "project_server", tr_const!("Project server"), I::Server).tool(ToolPane::ProjectServer).tip(tr_const!("Open and save shared projects, lock pages")),
    d(C::KnownComputers, "known_computers", tr_const!("Known computers"), I::Lock)
        .tip(tr_const!("The users and computers met over a project folder on a share, with their keys, and the readers this computer lets in without asking: remove a key, a user or a reader")),
    d(C::Vault, "vault", tr_const!("Autodesk Vault"), I::Vault)
        .tool(ToolPane::Vault)
        .tip(tr_const!("Open projects and files from Autodesk Vault, put the project, exports and 3D models into the vault")),
    d(C::ManagePlugins, "manage_plugins", tr_const!("Manage plugins"), I::Plugin).tool(ToolPane::Plugins),
    d(C::PluginCommands, "plugin_commands", tr_const!("Plugin commands"), I::Plugin)
        .tool(ToolPane::PluginCommands)
        .tip(tr_const!("The commands of all plugins by plugin, with a search; the star pins a command to the Plugins tab")),
    d(C::PluginPanes, "plugin_panes", tr_const!("Plugin panes"), I::Plugin)
        .tool(ToolPane::PluginPanes)
        .tip(tr_const!("The tables the plugins show of the open project, up to date after every change")),
    d(C::AddPluginSymbols, "add_plugin_symbols", tr_const!("Add plugin symbols"), I::Plugin)
        .tip(tr_const!("Copies the symbols of the plugins into the project library, where the Insert center offers them; the project then draws them without the plugins")),
    d(C::Assistant, "ai_assistant", tr_const!("AI assistant"), I::Assistant)
        .tool(ToolPane::Assistant)
        .keys("Ctrl+Alt+I")
        .tip(tr_const!("Chat with an AI model of your choice that reads the project and changes it with your approval")),
    d(C::SimulationPane, "simulation_pane", tr_const!("Simulation control"), I::Simulation)
        .tool(ToolPane::Simulation)
        .tip(tr_const!("The devices of the simulation with their state, voltage and current, and the scenarios of the project")),
    d(C::SimulationTiming, "simulation_timing", tr_const!("Timing diagram"), I::Timing)
        .tool(ToolPane::Timing)
        .tip(tr_const!("The states of the devices and the values at the probes over the time of the simulation")),
    d(C::SimulationPlc, "simulation_plc", tr_const!("PLC program"), I::Plc)
        .tool(ToolPane::PlcProgram)
        .tip(tr_const!("The program the PLC runs in the simulation (Structured Text) and its inputs, outputs and variables to watch and to set by hand")),
    d(C::Help, "help", tr_const!("Help"), I::Help).tool(ToolPane::Help).keys("F1").tip(tr_const!("Quick guide, tutorial and shortcuts; F1 opens the help of the pane in use")),
    d(C::Tutorial, "tutorial", tr_const!("Tutorial"), I::Book).tip(tr_const!("The tutorial in 13 chapters, from the first project to the automation")),
    d(C::About, "about", tr_const!("About OpenECraft"), I::Info).tip(tr_const!("Version and project page")),
    d(C::VersionHistory, "version_history", tr_const!("Version history"), I::Clock).tip(tr_const!("The new features of every version of OpenECraft, one page per version")),
    d(C::Legal, "legal", tr_const!("Legal and privacy"), I::Info).tip(tr_const!("Legal notice of the operator, disclaimer and privacy notice")),
    d(C::ReportBug, "report_bug", tr_const!("Report a bug…"), I::Bug)
        .tip(tr_const!("Describe a problem with a screenshot and the technical details and open it as a new issue on GitHub")),
    d(C::CheckForUpdates, "check_for_updates", tr_const!("Check for updates"), I::Download)
        .tip(tr_const!("Looks for a new release of OpenECraft on GitHub; Settings › Updates decides whether it is installed in the background")),
    d(C::InstallUpdate, "install_update", tr_const!("Restart and update"), I::Download)
        .tip(tr_const!("Closes OpenECraft, installs the downloaded update and starts it again")),
    d(C::DownloadUpdate, "download_update", tr_const!("Install update"), I::Download)
        .tip(tr_const!("Downloads the new release of OpenECraft, checks it and installs it")),
    d(C::SkipUpdate, "skip_update", tr_const!("Skip this version"), I::Close)
        .tip(tr_const!("Does not offer this release of OpenECraft again; a newer one is offered as before")),
    d(C::PostponeUpdate, "postpone_update", tr_const!("Not this time"), I::Clock)
        .tip(tr_const!("Does not install the downloaded update when you close OpenECraft this time; it is offered again at the next start")),
    d(C::LayoutSpaces, "layout_spaces", tr_const!("Layout spaces"), I::Enclosure).pane(Pane::LayoutSpaces).tip(tr_const!("Enclosures, devices to place and placed devices")),
    d(C::LayoutView, "layout_view", tr_const!("Panel layout"), I::Front).pane(Pane::LayoutView),
    d(C::LayoutProperties, "layout_properties", tr_const!("Layout properties"), I::Properties).pane(Pane::LayoutProperties),
    d(C::WiringChecklist, "wiring_checklist", tr_const!("Checklist"), I::Wiring).pane(Pane::WiringChecklist),
    d(C::WiringWorkbench, "wiring_workbench", tr_const!("Workbench"), I::Cube).pane(Pane::WiringWorkbench),
    d(C::LightingView, "lighting_view", tr_const!("Lighting view"), I::Lighting)
        .pane(Pane::LightingView)
        .tip(tr_const!("The rooms of a level with their luminaires and the calculated illuminance as a map; luminaires on the ceiling are moved here")),
    // ---------------------------------------------------------------- layout space
    d(C::NewEnclosure, "new_enclosure", tr_const!("New enclosure"), I::Enclosure),
    d(C::NewRoom, "new_room", tr_const!("New room"), I::Wall).tip(tr_const!("A room in which cabinets stand; rails, cable ducts and wall-mounted devices go on its walls and ceiling")),
    d(C::Buildings, "buildings", tr_const!("Buildings"), I::Building)
        .tool(ToolPane::Buildings)
        .tip(tr_const!("Buildings of the plant: levels with their rooms, shafts through the levels, links between buildings and the site plan")),
    d(C::LayoutSelect, "layout_select", tr_const!("Select"), I::Select).toggle().tip(tr_const!("Select / move (Esc)")),
    d(C::LayoutRail, "layout_rail", tr_const!("Mounting rail"), I::Rail).toggle().tip(tr_const!("Click start and end point")),
    d(C::LayoutDuct, "layout_duct", tr_const!("Cable duct"), I::Duct).toggle().tip(tr_const!("Click start and end point")),
    d(C::LayoutBusbar, "layout_busbar", tr_const!("Busbar"), I::Busbar).toggle().tip(tr_const!("Copper busbar system: click start and end point")),
    d(C::LayoutCutout, "layout_cutout", tr_const!("Cutout"), I::Cutout)
        .toggle()
        .tip(tr_const!("Opening in the mounting plate / door: click two corners (round: in the properties)")),
    d(C::LayoutPlatePlane, "layout_plate_plane", tr_const!("Plate on stand-offs"), I::PlatePlane)
        .toggle()
        .tip(tr_const!("A mounting plane on stand-offs: click the mounting plate or a wall of the cabinet in the 3D view (or the face shown) to put it in front of it, then drag its grips to move it")),
    d(C::LayoutPartition, "layout_partition", tr_const!("Partition"), I::Partition)
        .toggle()
        .tip(tr_const!("A sheet that divides the cabinet: click a wall, the roof or the bottom in the 3D view (or the face shown) to put it parallel to it, then drag its grips to move it")),
    d(C::LayoutBarrier, "layout_barrier", tr_const!("Barrier"), I::Barrier)
        .toggle()
        .tip(tr_const!("A cover of insulating material that separates like a partition (internal separation): click the mounting plate, a wall, the roof or the bottom in the 3D view (or the face shown) to put it parallel to it, then drag its grips to move it")),
    d(C::LayoutSwingFrame, "layout_swing_frame", tr_const!("Swing frame"), I::SwingFrame)
        .toggle()
        .tip(tr_const!("A frame behind the door that swings out on its hinges: click the cabinet in the 3D view (or the face shown) to put it in, then drag its grips to move it")),
    d(C::LayoutRoutingPath, "layout_routing_path", tr_const!("Routing path"), I::RoutingPath)
        .toggle()
        .tip(tr_const!("Path for cables, tubes or wires over the plate: click the corners, double-click or Enter to finish")),
    d(C::LayoutRouteByHand, "layout_route_by_hand", tr_const!("Route by hand"), I::RouteByHand)
        .toggle()
        .tip(tr_const!("Lay a wire, cable, hose or pipe by hand: select it (or click it first), then click the surfaces it passes, one after the other. From one control point to the next it runs with two bends at most, keeping its bend radius and clear of everything")),
    d(C::LayoutFollowRoute, "layout_follow_route", tr_const!("Follow a route"), I::FollowRoute)
        .toggle()
        .tip(tr_const!("Lay a wire, cable, hose or pipe beside another one: select it (or click it first), then click the one it follows. It goes along when that one changes")),
    d(C::LayoutSlantRoute, "layout_slant_route", tr_const!("Slanted"), I::SlantRoute)
        .toggle()
        .tip(tr_const!("While a route is laid by hand the next stretches run straight at any angle instead of in right angles, otherwise the stretch to the control point selected does")),
    d(C::LayoutAutomaticStretch, "layout_automatic_stretch", tr_const!("Automatic stretch"), I::AutomaticStretch)
        .toggle()
        .tip(tr_const!("While a route is laid by hand the automatic routing lays the next stretches, through the cable ducts where that is best, otherwise the stretch to the control point selected: the route is laid by hand before and after it")),
    d(C::LayoutRouteAutomatically, "layout_route_automatically", tr_const!("Route automatically"), I::RouteAutomatically)
        .tip(tr_const!("Remove the control points of the wire, cable, hose or pipe selected and what it follows: the automatic routing lays it again")),
    d(C::LayoutReservation, "layout_reservation", tr_const!("Reservation"), I::Reservation)
        .toggle()
        .tip(tr_const!("Space kept free of routes, or for one class only: click two corners")),
    d(C::LayoutAccessory, "layout_accessory", tr_const!("Accessory"), I::Accessory)
        .menu()
        .tip(tr_const!("Fans, filters, cable glands, lights, handles: choose one, then click where it goes")),
    d(C::Layout3dMacro, "layout_3d_macro", tr_const!("3D macro"), I::Macro)
        .menu()
        .tip(tr_const!("Insert a group of items (anchored items go to their place, the others where you click)")),
    d(C::LayoutFloorPlan, "layout_floor_plan", tr_const!("Floor plan"), I::Grid)
        .toggle()
        .tip(tr_const!("Floor plan of the room: drag walls to move them, drag cabinets to their places")),
    d(C::LayoutPlotBoundary, "layout_plot_boundary", tr_const!("Plot boundary"), I::Polygon)
        .toggle()
        .tip(tr_const!("Draw the boundary of the plot in the site plan: click its corners, click the first one or press Enter to close; all buildings have to stay inside it")),
    d(C::LayoutReferencePoint, "layout_reference_point", tr_const!("Reference point"), I::Pin)
        .toggle()
        .tip(tr_const!("Place the georeferenced point of the plant in the site plan; its coordinates go into the Buildings pane, every point is then measured from it")),
    d(C::LayoutMeasure, "layout_measure", tr_const!("Measure"), I::Dimension)
        .toggle()
        .tip(tr_const!("Measure in the site plan: click two points for the distance, how far east and north and the direction from north")),
    d(C::LayoutMoveBuildings, "layout_move_buildings", tr_const!("Move buildings"), I::Move)
        .toggle()
        .tip(tr_const!("Edit mode: drag the buildings to their places in the site plan and turn them; a click on a room no longer opens it")),
    d(C::LayoutEarthing, "layout_earthing", tr_const!("Earthing and lightning protection"), I::Building)
        .menu()
        .tip(tr_const!("Earth electrodes of a building (foundation and ring earth electrodes, earth rods clicked into the site plan) and its lightning protection with the air-termination rods clicked onto its roofs")),
    d(C::LayoutDrawWalls, "layout_draw_walls", tr_const!("Draw walls"), I::Polyline)
        .toggle()
        .tip(tr_const!("Draw the walls of the room: click the corners, walls run at right angles; click the first corner or press Enter to close")),
    d(C::LayoutInnerWalls, "layout_inner_walls", tr_const!("Inner walls"), I::Line)
        .toggle()
        .tip(tr_const!("Walls inside the room: click their ends in the floor plan, every click starts the next one; both sides carry rails, ducts, devices, doors and windows")),
    d(C::LayoutRoomDoor, "layout_room_door", tr_const!("Door"), I::Door)
        .toggle()
        .tip(tr_const!("Door in a wall of the room: click on the wall in the floor plan or in the view of the wall")),
    d(C::LayoutRoomWindow, "layout_room_window", tr_const!("Window"), I::Rect)
        .toggle()
        .tip(tr_const!("Window in a wall of the room: click on the wall in the floor plan or in the view of the wall")),
    d(C::LayoutRoomPenetration, "layout_room_penetration", tr_const!("Wall penetration"), I::Circle)
        .toggle()
        .tip(tr_const!("Wall penetration: cables, tubes and pipes pass through it into the room behind the wall; click on an outer wall in the floor plan or in the view of the wall")),
    d(C::LayoutRoomEntry, "layout_room_entry", tr_const!("Building entry"), I::Download)
        .toggle()
        .tip(tr_const!("Building entry: the supply cable, the water main and other lines from outside come into the building through it; click on an outer wall in the floor plan or in the view of the wall")),
    d(C::LayoutRackPart, "layout_rack_part", tr_const!("19-inch part"), I::Device)
        .menu()
        .tip(tr_const!("19-inch parts (switches, patch panels, servers, blank panels, …) for the rack shown: choose one, it goes into the highest free rack units; dragged, it snaps onto whole units")),
    d(C::LayoutWallPart, "layout_wall_part", tr_const!("Wall-mounted part"), I::Device)
        .menu()
        .tip(tr_const!("Parts marked for wall mounting (inverters, charge controllers, …): choose one, then click where it goes on the wall of the room")),
    d(C::LayoutInstallation, "layout_installation", tr_const!("Outlets, switches, heating"), I::Device)
        .menu()
        .tip(tr_const!("Socket outlets, data and antenna outlets, switches, push buttons and room thermostats, heating circuit manifolds and control boxes: generic ones or from the catalogs (Gira, MDT, COSMO, …); choose one, then click on the wall: it goes at its mounting height")),
    d(C::LayoutFloorPart, "layout_floor_part", tr_const!("Floor-standing part"), I::Cube)
        .menu()
        .tip(tr_const!("Parts marked for floor mounting (pumps, tanks, compressors): choose one, then click where it stands on the floor of the room")),
    d(C::LayoutPipeRun, "layout_pipe_run", tr_const!("Pipe run"), I::RoutingPath)
        .toggle()
        .tip(tr_const!("Pipe run on a wall, the ceiling or the floor of the room, along which hoses, tubes and pipes are routed: click the corners, double-click or Enter to finish")),
    d(C::LayoutFront, "layout_plate", tr_const!("Mounting plate"), I::Front).toggle(),
    d(C::LayoutDoor, "layout_door", tr_const!("Door (front)"), I::Door).toggle().tip(tr_const!("The door seen from the front: door devices and cutouts")),
    d(C::LayoutDoorInside, "layout_door_inside", tr_const!("Door (inside)"), I::Door)
        .toggle()
        .tip(tr_const!("The door seen from the inside (mirrored): cable ducts and the wiring behind the door")),
    d(C::LayoutWalls, "layout_walls", tr_const!("Walls"), I::Wall)
        .menu()
        .tip(tr_const!("Side walls, rear wall, roof and bottom seen from the outside: fans, cable glands, cutouts")),
    d(C::LayoutPlanes, "layout_planes", tr_const!("Mounting planes"), I::Planes)
        .menu()
        .tip(tr_const!("Plates on stand-offs, partitions and swing frames inside the cabinet: show one of their sides or add a new one")),
    d(C::Layout3d, "layout_3d", tr_const!("3D view"), I::Cube).toggle(),
    d(C::LayoutWires, "layout_wires", tr_const!("Wires"), I::Wire).toggle(),
    d(C::LayoutDuctFill, "layout_duct_fill", tr_const!("Duct fill"), I::Duct).toggle().tip(tr_const!("Colour the cable ducts by their fill level")),
    d(C::LayoutNetwork, "layout_network", tr_const!("Routing network"), I::RoutingPath).toggle().tip(tr_const!("Show the cable ducts and routing paths as a network: junctions, load and closed paths")),
    d(C::LayoutHeat, "layout_heat_map", tr_const!("Heat map"), I::Heat)
        .toggle()
        .tip(tr_const!("Estimated air temperature in front of the mounting plate (power loss of the devices, climate)")),
    d(C::LayoutLineup, "layout_lineup", tr_const!("Line-up"), I::Workspace).toggle().tip(tr_const!("Show the enclosures bayed to this one as well")),
    d(C::LayoutDoorOpen, "layout_door_open", tr_const!("Door open"), I::Door)
        .toggle()
        .tip(tr_const!("Swing the enclosure door open or shut (door devices and their wires move with it); the angle is in the menu of a right click")),
    d(C::LayoutFramesOpen, "layout_frames_open", tr_const!("Swing frames out"), I::Planes)
        .toggle()
        .tip(tr_const!("Swing the swing frames out of the open cabinet or back in: what is mounted on a frame turns with it, its wires up to the hinge")),
    d(C::LayoutSite, "layout_all_enclosures", tr_const!("All enclosures"), I::Eye)
        .toggle()
        .tip(tr_const!("Show all enclosures side by side at their places in the room")),
    d(C::LayoutBuilding, "layout_building", tr_const!("Whole building"), I::Building)
        .toggle()
        .tip(tr_const!("Show the whole building of the room in the 3D view: all its levels and rooms, the floor slabs, stairs and roofs")),
    d(C::LayoutHideFrontWalls, "layout_hide_front_walls", tr_const!("Hide walls in front"), I::Wall)
        .toggle()
        .tip(tr_const!("Leave out the walls between the eye and the inside of the room or enclosure in the 3D view")),
    d(C::LayoutHideCeiling, "layout_hide_ceiling", tr_const!("Hide ceiling"), I::Enclosure).toggle().tip(tr_const!("Leave out the ceilings of the rooms and the roofs in the 3D view")),
    d(C::LayoutHidePvModules, "layout_hide_pv_modules", tr_const!("Hide PV modules"), I::Grid)
        .toggle()
        .tip(tr_const!("Leave out the modules of the PV arrays in the 3D view: their rails, roof hooks, mounting bases, earthing and cabling are seen")),
    d(C::LayoutSeeThroughPv, "layout_see_through_pv", tr_const!("See-through PV modules"), I::Eye)
        .toggle()
        .tip(tr_const!("Show the modules of the PV arrays see-through in the 3D view: the wiring of the modules to each other under them is seen")),
    d(C::LayoutZones, "layout_zones", tr_const!("Installation zones"), I::Grid)
        .toggle()
        .tip(tr_const!("Show the installation zones of the rooms see-through: on the walls in the 3D view and the views of the walls, in the floor in the floor plan")),
    d(C::LayoutPaperPlan, "layout_paper_plan", tr_const!("Floor plan on paper"), I::Image)
        .toggle()
        .tip(tr_const!("Show the floor plan on paper (scan or drawing) of the room's level under the floor plan of the room")),
    d(C::LayoutOpenWalls, "layout_open_walls", tr_const!("Open walls and floors"), I::Wall)
        .toggle()
        .tip(tr_const!("See through the walls and floors of the rooms in the 3D view: the flush-mounted lines in them are seen")),
    d(C::LayoutOpenDucts, "layout_open_ducts", tr_const!("Open cable ducts"), I::Duct).toggle().tip(tr_const!("Leave out the covers of all cable ducts in the 3D view: the wires in them are seen")),
    d(C::LayoutCoversOff, "layout_covers_off", tr_const!("Plastic covers off"), I::Accessory)
        .toggle()
        .tip(tr_const!("Take off the plastic covers of all panels of the field grids of every enclosure: the frames, the rails and the wiring behind them are seen; again to fit them all")),
    d(C::LayoutFit, "layout_fit", tr_const!("Fit"), I::Fit),
    d(C::LayoutNcData, "layout_nc_data", tr_const!("NC data"), I::Drill).menu().tip(tr_const!("Drilling pattern of the face shown as DXF, DWG or CSV")),
    d(C::LayoutReports, "layout_reports", tr_const!("Panel wiring report"), I::Report),
    d(C::LayoutMountingPage, "layout_mounting_page", tr_const!("New mounting layout page"), I::FileNew),
    d(C::LayoutDrillingPage, "layout_drilling_page", tr_const!("New drilling pattern page"), I::FileNew),
    d(C::LayoutModelViewPage, "layout_model_view_page", tr_const!("New model view page"), I::FileNew),
    d(C::ModelViewSection, "model_view_section", tr_const!("Section view on or off"), I::Cut).toggle(),
    d(C::ModelViewExplode, "model_view_explode", tr_const!("Exploded view on or off"), I::Distribute).toggle(),
    // ---------------------------------------------------------------- wiring
    d(C::WiringMode, "wiring_mode", tr_const!("Wiring"), I::Wiring).toggle(),
    d(C::MountingMode, "mounting_mode", tr_const!("Mounting"), I::Mounting).toggle(),
    d(C::WiringExport, "wiring_export", tr_const!("Export CSV"), I::Download),
    d(C::TabletMode, "tablet_mode", tr_const!("Tablet mode"), I::Tablet).toggle().tip(tr_const!("Larger texts and buttons for a touch screen at the workbench")),
    // ---------------------------------------------------------------- simulation
    d(C::SimulationRun, "simulation_run", tr_const!("Run"), I::Play)
        .toggle()
        .keys("F5")
        .tip(tr_const!("Starts the simulation of the project at rest, again ends it; while it runs the pages cannot be edited")),
    d(C::SimulationPause, "simulation_pause", tr_const!("Pause"), I::Pause).toggle().tip(tr_const!("Holds the time of the simulation; devices can still be operated")),
    d(C::SimulationStep, "simulation_step", tr_const!("Single step"), I::StepForward).tip(tr_const!("Lets 10 ms of the simulation pass while it is paused")),
    d(C::SimulationReset, "simulation_reset", tr_const!("Reset"), I::Undo).tip(tr_const!("Puts every device of the simulation back to rest and its time to zero")),
    d(C::SimulationSpeed, "simulation_speed", tr_const!("Simulation speed"), I::Clock)
        .menu()
        .tip(tr_const!("How fast the time of the simulation runs: slower to watch relays and timers")),
    // ---------------------------------------------------------------- lighting
    d(C::LightingPane, "lighting_pane", tr_const!("Lighting data"), I::Properties)
        .tool(ToolPane::Lighting)
        .tip(tr_const!("The room or luminaire picked in the lighting view: use, required illuminance, working plane and reflectances of a room; place, suspension, turn and light of a luminaire")),
    d(C::LightingResults, "lighting_results", tr_const!("Lighting results"), I::Table)
        .tool(ToolPane::LightingResults)
        .tip(tr_const!("The rooms with the illuminance and uniformity asked for and reached; a click shows the room")),
    d(C::LightingYear, "lighting_year", tr_const!("Daylight over the year"), I::Report)
        .tool(ToolPane::LightingYear)
        .tip(tr_const!("The daylight of the rooms over the year of weather of the plot: the share of the hours of use in which it alone reaches the required illuminance, the hours too dark and too bright, the hours of sun, and every hour of the year of the room picked")),
    d(C::LightingCalculate, "lighting_calculate", tr_const!("Calculate"), I::Play)
        .toggle()
        .tip(tr_const!("The light of the rooms is calculated whenever they change; while it is calculated this stops it, and starts it again for the rooms left out")),
    d(C::LightingArrange, "lighting_arrange", tr_const!("Arrange"), I::Grid)
        .tip(tr_const!("Puts a regular field of the luminaire chosen in the pane Lighting data on the ceiling of the room picked: the smallest one that reaches the required illuminance")),
    d(C::LightingFurniture, "lighting_furniture", tr_const!("Furniture"), I::DeviceBox)
        .menu()
        .tip(tr_const!("Puts a desk, a shelf, a partition or a machine into the room picked in the lighting view: a box that shades the light and reflects it")),
    d(C::LightingTaskArea, "lighting_task_area", tr_const!("Task area"), I::Rect)
        .tip(tr_const!("Adds a task area to the room picked in the lighting view, on top of the piece of furniture picked: a rectangle where the light is calculated on its own and has to reach the values of its use")),
    d(C::LightingObserver, "lighting_observer", tr_const!("Observer"), I::Eye)
        .tip(tr_const!("Puts an observer into the room picked in the lighting view: someone at a place who looks one way, where the glare of the luminaires is rated (UGR); a room without observers is rated at assumed seats")),
    d(C::LightingEscapeRoute, "lighting_escape_route", tr_const!("Escape route"), I::Route)
        .tip(tr_const!("Adds an escape route to the level of the room picked in the lighting view, from the middle of the room to its door: its points are dragged from there, a double click on it adds one. Its light in emergency operation is calculated on its centre line")),
    d(C::LightingEmergency, "lighting_emergency", tr_const!("Emergency"), I::Warning)
        .toggle()
        .tip(tr_const!("Shows the rooms in emergency operation: the light on their floors straight from the luminaires that shine then, on a scale of its own")),
    d(C::LightingDaylight, "lighting_daylight", tr_const!("Daylight factor"), I::Lighting)
        .toggle()
        .tip(tr_const!("Shows the rooms by day, the luminaires off: the daylight factor on their working planes, the share in percent of the light under an overcast sky that comes in through the windows")),
    d(C::LightingWithDaylight, "lighting_with_daylight", tr_const!("With daylight"), I::Lighting)
        .toggle()
        .tip(tr_const!("Shows the rooms with their luminaires and the daylight together: the illuminance on their working planes at the illuminance outside of the plot under an overcast sky")),
    d(C::LightingMoment, "lighting_moment", tr_const!("At a moment"), I::Lighting)
        .toggle()
        .tip(tr_const!("Shows the rooms by day at the moment of the plot, the luminaires off: the illuminance on their working planes under the sun where it stands then and the sky of that hour, with the patches of sunlight on floors and walls")),
    d(C::LightingMomentSet, "lighting_moment_set", tr_const!("Moment"), I::Clock)
        .menu()
        .tip(tr_const!("The day, the time and the sky the daylight at a moment is shown at, and where the sun stands then")),
    d(C::LightingBlinds, "lighting_blinds", tr_const!("Blinds"), I::Planes)
        .menu()
        .tip(tr_const!("Gives the windows of the room picked a common blind, lowers or raises their blinds or takes them away; the daylight at a moment is calculated with them")),
    d(C::LightingAutonomy, "lighting_autonomy", tr_const!("Daylight autonomy"), I::Lighting)
        .toggle()
        .tip(tr_const!("Shows the rooms over the year of weather of the plot: at each point of their working planes the share in percent of the hours of use in which the daylight alone reaches the required illuminance")),
    d(C::LightingSunHours, "lighting_sun_hours", tr_const!("Hours of sun"), I::Lighting)
        .toggle()
        .tip(tr_const!("Shows the rooms over the year of weather of the plot: at each point of their working planes the hours of the year in which the sun shines on it, the blinds raised")),
    d(C::LightingWeather, "lighting_weather", tr_const!("Weather"), I::Database)
        .menu()
        .tip(tr_const!("The year of weather of the plot: read from a weather file (EPW), made up of typical days for its place, or taken away again")),
    d(C::LightingLevel, "lighting_level", tr_const!("Level"), I::Building).menu().tip(tr_const!("The level whose rooms the lighting view shows, or all levels beside each other")),
    d(C::LightingFit, "lighting_fit", tr_const!("Fit level"), I::Fit).tip(tr_const!("Shows all rooms of the level in the lighting view")),
    d(C::Lighting3d, "lighting_3d", tr_const!("3D"), I::Cube).toggle().tip(tr_const!("Shows the rooms in 3D with the illuminance of their ceilings, walls and floors as colours")),
    d(C::LightingColours, "lighting_colours", tr_const!("Colours"), I::Heat).toggle().tip(tr_const!("Shows the illuminance on the working plane as bands of colour")),
    d(C::LightingIsolines, "lighting_isolines", tr_const!("Isolines"), I::Layer).toggle().tip(tr_const!("Shows the lines of equal illuminance between the bands")),
    d(C::LightingValues, "lighting_values", tr_const!("Values"), I::Numbering).toggle().tip(tr_const!("Shows the illuminance at the points of the calculation, lx")),
    d(C::LightingGlare, "lighting_glare", tr_const!("Glare"), I::Dots)
        .toggle()
        .tip(tr_const!("Shows the glare rating (UGR) at the assumed seats of the rooms without observers, each looking the way the luminaires glare most")),
    d(C::SimulationExport, "simulation_export", tr_const!("Export"), I::Download)
        .menu()
        .tip(tr_const!("Saves the pages in the simulated state, the timing diagram or the recorded values")),
];

/// Commands that change what the panel layout view shows or does: they bring it to the
/// front, otherwise they would change a view hidden behind the page (the commands
/// that create enclosures and rooms or work in the site plan switch to the panel layout).
pub fn acts_in_layout_view(cmd: Cmd) -> bool {
    use Cmd as C;
    matches!(
        cmd,
        C::LayoutSelect
            | C::LayoutRail
            | C::LayoutDuct
            | C::LayoutBusbar
            | C::LayoutCutout
            | C::LayoutPlatePlane
            | C::LayoutPartition
            | C::LayoutBarrier
            | C::LayoutSwingFrame
            | C::LayoutRoutingPath
            | C::LayoutReservation
            | C::LayoutRouteByHand
            | C::LayoutFollowRoute
            | C::LayoutSlantRoute
            | C::LayoutAutomaticStretch
            | C::LayoutRouteAutomatically
            | C::LayoutFloorPlan
            | C::LayoutDrawWalls
            | C::LayoutInnerWalls
            | C::LayoutRoomDoor
            | C::LayoutRoomWindow
            | C::LayoutRoomPenetration
            | C::LayoutRoomEntry
            | C::LayoutPipeRun
            | C::LayoutFront
            | C::LayoutDoor
            | C::LayoutDoorInside
            | C::Layout3d
            | C::LayoutWires
            | C::LayoutDuctFill
            | C::LayoutNetwork
            | C::LayoutHeat
            | C::LayoutLineup
            | C::LayoutDoorOpen
            | C::LayoutFramesOpen
            | C::LayoutSite
            | C::LayoutBuilding
            | C::LayoutHideFrontWalls
            | C::LayoutHideCeiling
            | C::LayoutHidePvModules
            | C::LayoutSeeThroughPv
            | C::LayoutZones
            | C::LayoutPaperPlan
            | C::LayoutOpenWalls
            | C::LayoutOpenDucts
            | C::LayoutCoversOff
            | C::LayoutFit
    )
}

/// Menu commands whose menu stays open while it is used (its tabs, filters and
/// fields are clicked); it closes when a choice is made or on a click outside it.
pub fn stays_open(cmd: Cmd) -> bool {
    matches!(cmd, Cmd::LayoutInstallation | Cmd::LayoutEarthing | Cmd::LightingMomentSet)
}

/// The definition of a command.
pub fn def(cmd: Cmd) -> &'static Def {
    ALL.iter().find(|d| d.cmd == cmd).expect("every command has a definition")
}

/// Ids commands had before, which stored shortcuts and ribbon customisations may still
/// name.
const FORMER_IDS: &[(&str, Cmd)] = &[("saved_workspaces", Cmd::SavedWorkspaces), ("save_workspace", Cmd::SaveWorkspace)];

pub fn by_id(id: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.id == id).or_else(|| FORMER_IDS.iter().find(|(f, _)| *f == id).map(|(_, c)| def(*c)))
}

/// The command that shows a pane.
pub fn for_pane(pane: Pane) -> Option<Cmd> {
    ALL.iter().find(|d| d.pane == Some(pane)).map(|d| d.cmd)
}

/// `pattern` matches `text` ignoring case: `*` stands for any text, `?` for one
/// character; without wildcards the pattern may appear anywhere in the text.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.trim().to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    if p.is_empty() {
        return true;
    }
    if !p.iter().any(|c| *c == '*' || *c == '?') {
        let p: String = p.into_iter().collect();
        let t: String = t.into_iter().collect();
        return t.contains(&p);
    }
    // Wildcards match the whole text, with an implicit `*` on both ends.
    let mut full = vec!['*'];
    full.extend(p);
    full.push('*');
    glob(&full, &t)
}

fn glob(p: &[char], t: &[char]) -> bool {
    // Iterative matching with backtracking to the last star.
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// A hit of the command search: the command (or entry) and how well it matched.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<T> {
    pub item: T,
    pub score: u32,
}

/// Ranks `items` (each with the texts it can be found by, the title first) for the
/// query: words of the query must all appear; a title starting with the query comes
/// first, then a word of the title starting with it, then any match.
pub fn rank<T: Clone>(query: &str, items: &[(T, Vec<String>)]) -> Vec<Hit<T>> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut out: Vec<Hit<T>> = items
        .iter()
        .filter_map(|(item, texts)| {
            let all = texts.join(" ").to_lowercase();
            if !words.iter().all(|w| all.contains(w) || wildcard_match(w, &all)) {
                return None;
            }
            let title = texts.first().map(|t| t.to_lowercase()).unwrap_or_default();
            let score = if q.is_empty() {
                0
            } else if title.starts_with(&q) {
                300
            } else if title.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(words[0])) {
                200
            } else if title.contains(&q) {
                100
            } else {
                10
            };
            Some(Hit { item: item.clone(), score })
        })
        .collect();
    out.sort_by_key(|h| std::cmp::Reverse(h.score));
    out
}

#[cfg(test)]
mod tests;
