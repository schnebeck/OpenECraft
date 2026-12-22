//! Project data model: project → pages → placed symbols, wires, texts and graphics.
//!
//! Devices are identified by their device tag (e.g. `-K1`). All symbols that share a
//! tag belong to the same device: one *main function* (e.g. the coil) and any number
//! of *auxiliary functions* (e.g. its contacts). Cross references are derived from that.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::geom::{p, P};
use crate::symbols::{Anchor, SymbolRef};
pub use crate::symbols::LabelSide;
pub use panel::Layout;
pub use openecraft_parts::natural_cmp;
pub use openecraft_parts::{Part, PartRef};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::{Mutex, OnceLock};

/// The project property that marks the text sizes of a project as heights of the capitals
/// (ISO 3098): set in every new project, missing in a file of an older version
/// (`text_sizes`).
pub const ISO_TEXT_HEIGHTS: &str = "project.iso_text_heights";

/// Version of the project file format written by this program (see
/// [`crate::archive::convert`]).
pub mod allocation;
pub mod translation;
pub mod wiring;
pub mod marking;
pub mod fluid;
pub mod process;
pub mod options;
pub mod page_templates;
pub mod page_types;
pub mod graphics;
pub mod potentials;
pub mod checks;
pub mod mounting;
pub mod preplanning;
pub mod macro_box;
pub mod plugs;
pub mod terminal_blocks;
pub mod terminal_order;
pub mod jumper_links;
pub mod part_refs;
pub mod harness;
pub mod config;
pub mod project_template;
pub mod structure;
pub mod structure_levels;
pub mod structure_refs;
pub mod region;
pub mod names;
pub mod by_device;
pub mod name_table;
pub mod foreign_keys;
pub mod device_ref;
pub use by_device::ByDevice;
pub mod subproject;
pub mod review;
pub mod inspection;
pub mod revision;
pub mod revision_style;
pub mod revision_index;
pub mod released;
pub mod protection;
pub mod compare;
pub mod connection;
pub mod line;
pub mod properties;
pub mod prop_value;
pub mod prop_rows;
pub mod electrical;
pub mod grid;
pub mod integration;
pub mod field;
pub mod plc_hw;
pub mod devdesc;
pub mod symlib;
pub mod forms;
pub mod report_blocks;
pub mod document;
pub mod routing3d;
pub mod panel;
pub mod ops;
pub mod functions;
pub mod safety;
pub mod simulation;
pub mod rules;
pub mod electrofluid;
pub mod frame;
pub mod manufacturing;
pub mod climate;
pub mod lighting;
pub mod props;
pub mod arrangement;
pub mod standards;
pub mod ref_drawing;
pub use ref_drawing::{RefDrawing, RefLayer};
pub use arrangement::*;
pub mod extra;
pub mod page_graphics;
pub mod file_format;
pub use file_format::FileFormat;
pub use jumper_links::{JumperEnd, JumperLink};
pub use page_graphics::{PageGraphics, PageGraphicsMut, RecentPages};
/// The file format this version writes and the newest it reads: 3 has the hidden
/// object ids with the client table ([`crate::objectid`]), 4 the property rows
/// ([`crate::properties::rows`]), 5 a row with a hidden id for each level of a
/// structure identifier ([`crate::structure::segments`]), 6 the identifiers of pages and
/// structure boxes by the id of their row ([`structure_refs`]), 7 those of report blocks and
/// pre-planning segments too, 8 the names of devices, cables and harnesses as rows
/// ([`crate::names`]). Files of the formats 0 to 7 are converted when opened
/// ([`crate::archive::convert`]). A project with data the builds of format 8 cannot read
/// is written in a newer format instead ([`Project::file_format`], up to [`NEWEST_FORMAT`]);
/// every other stays in this one.
pub const FORMAT: FileFormat = FileFormat::counted(8);
/// The file format 9: standards other than General ([`standards`]), which the builds of
/// format 8 would open as General alone (roadmap 3.6). Only a project that has them and no
/// regions is written in it, so that those builds refuse it and still open every other one.
pub const STANDARDS_FORMAT: FileFormat = FileFormat::counted(9);
/// The file format 10: regions ([`region`]), whose identifiers are written by row, so that a
/// version of an older format refuses the file instead of keeping the regions as unknown data
/// and dropping their rows.
pub const REGIONS_FORMAT: FileFormat = FileFormat::counted(10);
/// The file format 2026.12.20 (0.1.7, the counted format 11
/// of its development builds named after the release) holds connection numbers on points
/// placed for them ([`ConnDef::hidden`]) and points of pre-planned connections
/// ([`ConnDef::from`], [`ConnDef::to`]), and the further placements and auxiliary functions of a
/// device ([`SymbolInst::function`], [`SymbolInst::auxiliary`]), messages accepted by a key
/// that names the objects of the finding ([`checks::Accepted::keyed`]), the counterparts of
/// plugs ([`plugs::PlugData::mate`]) and the order of terminals and plug pins as keys on their
/// symbols ([`SymbolInst::sort_key`]), planned devices refined into a device
/// ([`preplanning::PlannedDevice::refined`]) and planning objects with a kind, container, level
/// of detail or order ([`preplanning::PlannedDevice::object`]). The builds of format 10 (0.1.6)
/// know none of them: they would draw every such point, find no number on the wires, drop the ends
/// of the planned connections, take a further placement for a function of its own, show the
/// accepted messages as open again, drop the couplings of plugs, sort strips by designation and
/// drop the IDs of planned devices and their links to the devices they were refined into, so
/// they refuse the file. Settings of device tags of their own
/// ([`allocation::DeviceTags`]) need it too: their formats are expressions of the format language,
/// which those builds cannot read. A project without them is still written in
/// [`REGIONS_FORMAT`], [`STANDARDS_FORMAT`] or [`FORMAT`].
pub const DATED_FORMAT: FileFormat = FileFormat::dated(2026, 12, 20);
/// The newest file format this version reads and writes: 2026.12.21 writes the ids of
/// properties as `"client.counter"` ([`crate::properties::PropId`]; #1211, step b), where
/// [`DATED_FORMAT`] wrote numbers. The builds of 2026.12.20 (0.1.7) would not find the values
/// of the rows, so they refuse the file. Only a project that holds a property id (a value
/// row, a property of its own), a part variant (`Part::variant_of`, which those builds would
/// show without the data of its base), a grid operator profile with checks ([`grid::Profile::checks`],
/// which those builds would drop on a save), a check scheme with trades ([`checks::CheckScheme::trades`],
/// dropped on a save too), an item number of a symbol or function definition of its own
/// (dropped on a save as well, roadmap 3.7), segment definitions or the hashes of a `refines` link
/// ([`preplanning::Preplanning::holds_newest`]) or a PLC station is written in it; every other stays in
/// [`DATED_FORMAT`] or older. Since 2026.12.21 the PLC cards, remote I/O and bus connections
/// refer to their station by its ID (roadmap 2.30 PR 2), which 0.1.7 would read as unassigned;
/// opening an older file gives its stations IDs ([`Project::upgrade_plc_ids`]).
///
/// The one place that names the format of the unreleased work: the format of the last release
/// until a change needs a new one, which is named after the date of that change until its own
/// release renames it after the release's date (`docs/releasing.md`). Development builds thus
/// write a format every later release reads (as older, upgraded with a backup) and no earlier
/// one does.
pub const NEWEST_FORMAT: FileFormat = FileFormat::dated(2026, 12, 21);
/// See [`Project::id_floor`]: equal to every other one, so that it is never compared. The
/// counter, and the drawn IDs the source of the pages on disk read after the open.
#[derive(Clone, Debug, Default)]
pub struct IdFloor(pub u64, pub page_graphics::DrawnIds);

impl PartialEq for IdFloor {
    fn eq(&self, _: &IdFloor) -> bool {
        true
    }
}

fn legacy_format() -> FileFormat {
    FileFormat::counted(0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// File format version; files of older versions have none (0).
    #[serde(default = "legacy_format")]
    pub format: FileFormat,
    pub info: ProjectInfo,
    #[serde(with = "structure_refs::pages")]
    pub pages: Vec<Page>,
    /// Page sections (a tree, siblings in this order); see [`crate::sections`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    pub parts: Vec<Part>,
    /// Source-format records retained by importers for data without a native field.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub import_sources: BTreeMap<String, openecraft_parts::Shared<serde_json::Value>>,
    /// The IDs other systems gave the objects ([`foreign_keys`]), set by `TypedOp::ForeignKey`.
    #[serde(default, skip_serializing_if = "foreign_keys::ForeignKeys::is_empty")]
    pub foreign_keys: foreign_keys::ForeignKeys,
    /// Device level data (article assignment etc.) by device; calls by tag ([`ByDevice`]).
    pub devices: ByDevice<DeviceData>,
    /// Panel layout (enclosures, mounting plates, rails, ducts, devices).
    pub layout: Layout,
    pub cables: Vec<Cable>,
    pub wire_numbering: WireNumbering,
    /// How the tags of new devices are made (roadmap 2.31, F25.7).
    #[serde(skip_serializing_if = "allocation::DeviceTags::is_default")]
    pub device_tags: allocation::DeviceTags,
    /// The counters of automatic values (roadmap 2.31).
    #[serde(skip_serializing_if = "allocation::Numbering::is_empty")]
    pub numbering: allocation::Numbering,
    /// Potential definitions (kind, voltage, wire colour and cross-section).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub potentials: Vec<potentials::PotentialDef>,
    /// Wire colour and cross-section of nets without a defined potential.
    #[serde(skip_serializing_if = "potentials::WireDefaults::is_default")]
    pub wire_defaults: potentials::WireDefaults,
    /// Connection classes: colour, cross-section and wire type that wires refer to by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connection_classes: Vec<potentials::ConnectionClass>,
    /// Wires are drawn in their colour (schematic, PDF, SVG).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wire_colors: bool,
    /// How wires cross and connect (jumps, T-connections) and follow a move.
    #[serde(skip_serializing_if = "WireSettings::is_default")]
    pub wire_settings: WireSettings,
    /// Terminal strip data (order, jumpers, spare terminals) keyed by strip tag.
    #[serde(skip_serializing_if = "ByDevice::is_empty")]
    pub strips: ByDevice<StripData>,
    /// Plug data (pin order) keyed by plug tag.
    #[serde(skip_serializing_if = "ByDevice::is_empty")]
    pub plugs: ByDevice<plugs::PlugData>,
    /// PLC card data (start address, rack / slot) keyed by card tag.
    #[serde(skip_serializing_if = "ByDevice::is_empty")]
    pub plc_cards: ByDevice<PlcCard>,
    /// PLC stations, bus systems, bus connections and device descriptions.
    #[serde(skip_serializing_if = "plc_hw::Hardware::is_empty")]
    pub plc: plc_hw::Hardware,
    /// Released revisions, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<revision::Revision>,
    /// Wire harnesses with the connections they contain.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub harnesses: Vec<harness::Harness>,
    /// Project symbol library (user symbols).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub symbols: symlib::SymbolList,
    /// Title blocks and report forms.
    pub forms: forms::Forms,
    /// Report blocks: report pages generated and updated together.
    #[serde(skip_serializing_if = "Vec::is_empty", with = "structure_refs::pages")]
    pub report_blocks: Vec<report_blocks::ReportBlock>,
    /// Options and generation rules of the configurator.
    #[serde(skip_serializing_if = "config::Configuration::is_empty")]
    pub configuration: config::Configuration,
    /// Name, parameters and formulas of a project template (`crate::project_templates`).
    #[serde(skip_serializing_if = "project_template::TemplateDefinition::is_empty")]
    pub template: project_template::TemplateDefinition,
    /// Marker texts and materials.
    #[serde(skip_serializing_if = "marking::Settings::is_default")]
    pub marking: marking::Settings,
    /// Defaults and numbering of hoses / pipes.
    #[serde(skip_serializing_if = "fluid::FluidSettings::is_default")]
    pub fluid: fluid::FluidSettings,
    /// PCT loops of the pre-planning.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pct_loops: Vec<process::PctLoop>,
    /// Source and target languages of the project texts with their dictionary.
    #[serde(skip_serializing_if = "translation::Languages::is_default")]
    pub languages: translation::Languages,
    /// Wired / problem marks of the wiring assistant.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wiring_marks: Vec<wiring::WiringMark>,
    /// Mounted / problem marks of the mounting assistant.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mounting_marks: Vec<mounting::MountingMark>,
    /// Pre-planning: segments with planned devices, segment templates.
    #[serde(skip_serializing_if = "preplanning::Preplanning::is_empty", with = "structure_refs::pages")]
    pub preplanning: preplanning::Preplanning,
    /// Structure management: defined identifiers, aspects of the pages, work areas.
    #[serde(skip_serializing_if = "structure::Structures::is_default")]
    pub structures: structure::Structures,
    /// Page templates defined for the project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_templates: Vec<page_templates::PageTemplate>,
    /// The page types of the project (roadmap 2.38): its own and those taking the place of a built-in one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_types: Vec<page_types::PageType>,
    /// Layers of graphics, texts, dimensions and images (visibility, locking, print).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<graphics::Layer>,
    /// The line-type table: line types beside the built-in ones (`graphics::find_line_type`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_types: Vec<graphics::LineTypeDef>,
    /// Layers that new graphics, texts, dimensions and images land on.
    #[serde(skip_serializing_if = "graphics::DefaultLayers::is_default")]
    pub default_layers: graphics::DefaultLayers,
    /// Plot style table (imported `.ctb` / `.stb`) applied to the printed output.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot_table: Option<graphics::PlotTable>,
    /// Approvers of revisions (release workflow).
    #[serde(skip_serializing_if = "revision::Workflow::is_default")]
    pub workflow: revision::Workflow,
    /// Stored states of the whole project of older files: read, never written. Reading turns them
    /// into revisions ([`Project::take_baselines`], #1178), so it is empty after it.
    #[serde(skip_serializing)]
    pub baselines: Vec<compare::Baseline>,
    /// Comments, redline / greenline markup, approvals and change requests.
    #[serde(skip_serializing_if = "review::Review::is_empty")]
    pub review: review::Review,
    /// Results of the inspection and test of the installation, per circuit.
    #[serde(skip_serializing_if = "inspection::Inspection::is_empty")]
    pub inspection: inspection::Inspection,
    /// Supply, installation conditions, safety functions and rule sets.
    #[serde(skip_serializing_if = "electrical::Electrical::is_default")]
    pub electrical: electrical::Electrical,
    /// Country, grid operator and site of the grid connection and the profiles of
    /// grid operators the project brings along (`crate::grid`).
    #[serde(skip_serializing_if = "grid::Grid::is_default")]
    pub grid: grid::Grid,
    /// User defined properties, function definitions and placement schemes.
    #[serde(skip_serializing_if = "properties::Library::is_empty")]
    pub property_db: properties::Library,
    /// Whether macros bring their property definitions along when inserted.
    #[serde(skip_serializing_if = "properties::AcceptProperties::is_default")]
    pub accept_properties_from_macros: properties::AcceptProperties,
    /// Field wiring: plant layout, route network, bonding and cable accessories.
    #[serde(skip_serializing_if = "field::Field::is_empty")]
    pub field: field::Field,
    /// Subprojects taken out of this project, or the project this one was taken from.
    #[serde(skip_serializing_if = "subproject::Subprojects::is_empty")]
    pub subprojects: subproject::Subprojects,
    /// Options that show or hide model content.
    #[serde(skip_serializing_if = "options::ModelOptions::is_empty")]
    pub model_options: options::ModelOptions,
    /// How cross references are shown (format, structure, interruption points).
    #[serde(skip_serializing_if = "CrossRefs::is_default")]
    pub xref: CrossRefs,
    /// Checks switched off, message levels and accepted messages of the project check.
    #[serde(skip_serializing_if = "checks::CheckSettings::is_default")]
    pub check_settings: checks::CheckSettings,
    /// The revision styles and the one the project marks its changes with (roadmap 3.19).
    #[serde(skip_serializing_if = "revision_style::RevisionMarking::is_default")]
    pub revision_marking: revision_style::RevisionMarking,
    /// Protected objects and devices (roadmap 2.36).
    #[serde(skip_serializing_if = "protection::Protections::is_empty")]
    pub protection: protection::Protections,
    /// Links to ERP, PDM, PLM, ECAD, MCAD, procurement and wiring machines.
    #[serde(skip_serializing_if = "integration::Integration::is_empty")]
    pub integration: integration::Integration,
    /// The clients that created objects ([`crate::objectid`]): who each client number
    /// of an object id stands for.
    pub clients: crate::objectid::Clients,
    /// The names of the devices by hidden id (roadmap 2.2b PR 2, [`name_table::NameTable`]):
    /// the id follows a rename. Written as the map `device_ids` by tag; the store form writes
    /// the rows of `stored_names` instead.
    #[serde(rename = "device_ids", skip_serializing_if = "name_table::NameTable::skip")]
    pub names: name_table::NameTable,
    /// The names of devices, cables and harnesses as rows: the store form only
    /// ([`crate::names`]); never filled in memory.
    #[serde(rename = "names", skip_serializing_if = "names::Stored::skip")]
    pub stored_names: names::Stored,
    /// The hidden IDs of the library items (UUIDv7, roadmap 3.4) by kind and key
    /// ([`Project::sync_library_ids`]): the ID follows a rename. An item without one has
    /// the ID derived from its key ([`Project::library_id`]). A project folder writes
    /// them into the library files (`storage::library`), not into `project.json`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub library_ids: BTreeMap<String, BTreeMap<String, String>>,
    /// The project's ordered standards, the pins and the items of the standards other than
    /// General (roadmap 3.6, [`standards`]); none: General alone.
    #[serde(skip_serializing_if = "standards::Standards::is_default")]
    pub standards: standards::Standards,
    /// Values of custom and unit properties by object and property id
    /// ([`crate::properties::rows`]), also rows this version cannot read.
    #[serde(skip_serializing_if = "crate::model::prop_rows::PropRows::is_empty")]
    pub property_rows: crate::model::prop_rows::PropRows,
    /// Scenarios of the simulation (`crate::simulation`).
    #[serde(skip_serializing_if = "simulation::Simulation::is_empty")]
    pub simulation: simulation::Simulation,
    pub next_id: u64,
    /// Client this working copy creates objects for (not stored; 0: a local install).
    #[serde(skip)]
    pub client: u16,
    /// Counter below which this working copy gives no new id (not stored, never
    /// compared): what the computer gave before ([`crate::working_copy`]) and, after an
    /// undo, what was given before it, so that neither undo nor a branch switch gives an
    /// id twice.
    #[serde(skip)]
    pub id_floor: IdFloor,
    /// Lookup table of the user symbols (not stored, never compared).
    #[serde(skip)]
    pub symbol_cache: crate::symlib::SymbolCache,
    /// Where the functions of further placements are drawn (not stored, never compared).
    #[serde(skip)]
    pub function_places: crate::placements::FunctionPlaces,
    /// Fields this version does not know, kept as they were read ([`extra::Extra`]).
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

impl Project {
    /// A copy without its pages, for the queries of the analysis that hold the pages apart.
    /// Lists every field, so a new one is a compile error here until it is copied.
    pub fn without_pages(&self) -> Project {
        let Project { format, info, pages: _, sections, parts, import_sources, foreign_keys, devices, layout, cables, wire_numbering, device_tags, numbering, potentials, wire_defaults, connection_classes, wire_colors, wire_settings, strips, plugs, plc_cards, plc, revisions, harnesses, symbols, forms, report_blocks, configuration, template, marking, fluid, pct_loops, languages, wiring_marks, mounting_marks, preplanning, structures, page_templates, page_types, layers, line_types, default_layers, plot_table, workflow, baselines, review, inspection, electrical, grid, property_db, accept_properties_from_macros, field, subprojects, model_options, xref, check_settings, revision_marking, protection, integration, clients, names, stored_names: _, library_ids, standards, property_rows, simulation, next_id, client, id_floor, symbol_cache, function_places, extra } = self;
        Project {
            format: *format,
            info: info.clone(),
            pages: Vec::new(),
            sections: sections.clone(),
            parts: parts.clone(),
            import_sources: import_sources.clone(),
            foreign_keys: foreign_keys.clone(),
            devices: devices.clone(),
            layout: layout.clone(),
            cables: cables.clone(),
            wire_numbering: wire_numbering.clone(),
            device_tags: device_tags.clone(),
            numbering: numbering.clone(),
            potentials: potentials.clone(),
            wire_defaults: wire_defaults.clone(),
            connection_classes: connection_classes.clone(),
            wire_colors: *wire_colors,
            wire_settings: wire_settings.clone(),
            strips: strips.clone(),
            plugs: plugs.clone(),
            plc_cards: plc_cards.clone(),
            plc: plc.clone(),
            revisions: revisions.clone(),
            harnesses: harnesses.clone(),
            symbols: symbols.clone(),
            forms: forms.clone(),
            report_blocks: report_blocks.clone(),
            configuration: configuration.clone(),
            template: template.clone(),
            marking: marking.clone(),
            fluid: fluid.clone(),
            pct_loops: pct_loops.clone(),
            languages: languages.clone(),
            wiring_marks: wiring_marks.clone(),
            mounting_marks: mounting_marks.clone(),
            preplanning: preplanning.clone(),
            structures: structures.clone(),
            page_templates: page_templates.clone(),
            page_types: page_types.clone(),
            layers: layers.clone(),
            line_types: line_types.clone(),
            default_layers: default_layers.clone(),
            plot_table: plot_table.clone(),
            workflow: workflow.clone(),
            baselines: baselines.clone(),
            review: review.clone(),
            inspection: inspection.clone(),
            electrical: electrical.clone(),
            grid: grid.clone(),
            property_db: property_db.clone(),
            accept_properties_from_macros: *accept_properties_from_macros,
            field: field.clone(),
            subprojects: subprojects.clone(),
            model_options: model_options.clone(),
            xref: xref.clone(),
            check_settings: check_settings.clone(),
            revision_marking: revision_marking.clone(),
            protection: protection.clone(),
            simulation: simulation.clone(),
            integration: integration.clone(),
            clients: clients.clone(),
            names: names.clone(),
            stored_names: Default::default(),
            library_ids: library_ids.clone(),
            standards: standards.clone(),
            property_rows: property_rows.clone(),
            next_id: *next_id,
            client: *client,
            id_floor: id_floor.clone(),
            symbol_cache: symbol_cache.clone(),
            function_places: function_places.clone(),
            extra: extra.clone(),
        }
    }
}

impl Default for Project {
    fn default() -> Self {
        let mut prj = Project {
            format: FORMAT,
            info: ProjectInfo::default(),
            pages: Vec::new(),
            sections: Vec::new(),
            parts: Vec::new(),
            import_sources: BTreeMap::new(),
            foreign_keys: Default::default(),
            devices: ByDevice::new(),
            layout: Layout::default(),
            cables: Vec::new(),
            wire_numbering: WireNumbering::default(),
            device_tags: Default::default(),
            numbering: Default::default(),
            potentials: Vec::new(),
            wire_defaults: Default::default(),
            connection_classes: Vec::new(),
            wire_colors: false,
            wire_settings: Default::default(),
            strips: ByDevice::new(),
            plugs: ByDevice::new(),
            plc_cards: ByDevice::new(),
            plc: Default::default(),
            revisions: Vec::new(),
            harnesses: Vec::new(),
            symbols: Default::default(),
            forms: Default::default(),
            report_blocks: Vec::new(),
            marking: Default::default(),
            configuration: Default::default(),
            template: Default::default(),
            fluid: Default::default(),
            pct_loops: Vec::new(),
            wiring_marks: Vec::new(),
            mounting_marks: Vec::new(),
            preplanning: Default::default(),
            languages: Default::default(),
            structures: Default::default(),
            page_templates: Vec::new(),
            page_types: Vec::new(),
            layers: Vec::new(),
            line_types: Vec::new(),
            default_layers: Default::default(),
            plot_table: None,
            workflow: Default::default(),
            baselines: Vec::new(),
            review: Default::default(),
            inspection: Default::default(),
            electrical: Default::default(),
            grid: Default::default(),
            property_db: Default::default(),
            field: Default::default(),
            subprojects: Default::default(),
            model_options: Default::default(),
            check_settings: Default::default(),
            revision_marking: Default::default(),
            protection: protection::Protections::default(),
            xref: Default::default(),
            accept_properties_from_macros: Default::default(),
            integration: Default::default(),
            clients: Default::default(),
            names: name_table::NameTable::new(),
            stored_names: Default::default(),
            library_ids: BTreeMap::new(),
            standards: Default::default(),
            property_rows: Default::default(),
            simulation: Default::default(),
            next_id: 1,
            client: 0,
            id_floor: IdFloor::default(),
            symbol_cache: Default::default(),
            function_places: Default::default(),
            extra: Default::default(),
        };
        let id = prj.new_id();
        prj.pages.push(Page::new(id, "1", "Schematic", PageKind::Schematic));
        prj
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInfo {
    /// The permanent ID of the project (a UUID, given when it is created; empty in older
    /// files): with the id of an object it makes the GUID of the object in exchange files
    /// ([`crate::objectid::guid`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub description: String,
    pub company: String,
    pub creator: String,
    pub date: String,
    pub revision: String,
    /// Project property values ([`crate::properties`]) and free project properties,
    /// shown in title blocks as `{prop:Name}`.
    /// Empty when a file has none, without the mark of a new project's [`ISO_TEXT_HEIGHTS`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, String>,
    /// Logo of the project (e.g. the customer's): shown on the cover page and by the
    /// image elements of title blocks and report forms that have no picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<forms::Picture>,
    /// Where the cover page shows the logo; none: above the project name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_logo: Option<CoverLogo>,
}

/// Area of the logo on the cover page in mm from the top left corner of the drawing
/// area; the logo is fitted into it keeping its aspect ratio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoverLogo {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for ProjectInfo {
    fn default() -> Self {
        ProjectInfo {
            id: String::new(),
            name: "New project".into(),
            description: String::new(),
            company: String::new(),
            creator: String::new(),
            date: String::new(),
            revision: "A".into(),
            // New: its text sizes are heights of the capitals (`text_sizes`).
            properties: BTreeMap::from([(ISO_TEXT_HEIGHTS.to_string(), "true".to_string())]),
            logo: None,
            cover_logo: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageKind {
    Schematic,
    Cover,
    Report(ReportId),
    /// 2D model view of the mounting plate of an enclosure (enclosure id).
    Mounting(u64),
    /// Drilling pattern of the faces of an enclosure (enclosure id): the holes and
    /// cutouts with their dimensions.
    Drilling(u64),
    /// Overview drawing (single-line, block diagram): symbols and wires are drawn
    /// but not evaluated.
    Overview,
    /// Free graphics (layout sketches, notes): not evaluated.
    Graphic,
    /// An embedded file (PDF, Office document, image).
    Document,
    /// Installation plan of a level of a building (level id): the rooms with their
    /// doors and windows and the installation devices with their symbols, tags and
    /// circuits; what it shows is [`Page::plan`].
    InstallationPlan(u64),
    /// 3D model view of an enclosure (enclosure id) in a parallel projection; what it
    /// shows is [`Page::model`].
    Model(u64),
}

impl PageKind {
    pub fn label(self) -> String {
        match self {
            PageKind::Schematic => tr("Schematic (multi-line)").into(),
            PageKind::Cover => tr("Cover sheet").into(),
            PageKind::Report(r) => tr_fmt!("Report: {}", r.title()),
            PageKind::Mounting(_) => tr("Mounting layout").into(),
            PageKind::Drilling(_) => tr("Drilling pattern").into(),
            PageKind::Overview => tr("Overview (not evaluated)").into(),
            PageKind::Graphic => tr("Graphics").into(),
            PageKind::Document => tr("Document (embedded file)").into(),
            PageKind::InstallationPlan(_) => tr("Installation plan").into(),
            PageKind::Model(_) => tr("Model view").into(),
        }
    }

    /// The enclosure a mounting layout, drilling pattern or model view page shows.
    pub fn enclosure(self) -> Option<u64> {
        match self {
            PageKind::Mounting(id) | PageKind::Drilling(id) | PageKind::Model(id) => Some(id),
            _ => None,
        }
    }

    /// Pages drawn by hand (symbols, wires, texts, graphics).
    pub fn is_drawing(self) -> bool {
        matches!(self, PageKind::Schematic | PageKind::Overview | PageKind::Graphic)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum ReportKind {
    TableOfContents,
    DeviceList,
    BillOfMaterials,
    TerminalDiagram,
    TerminalLineup,
    TerminalStripOverview,
    TerminalConnections,
    PlugDiagram,
    PinConnections,
    ConnectionList,
    DeviceConnections,
    PlcAssignment,
    PotentialList,
    PanelWiring,
    CableOverview,
    CableDiagram,
    CableConnections,
    CableSizing,
    RevisionOverview,
    HarnessData,
    DuctFill,
    PanelLegend,
    /// Holes and cutouts of the faces of the enclosures with their dimensions.
    DrillingPattern,
    Climate,
    /// Temperature-rise verification of the enclosures by calculation (IEC 61439-1,
    /// 10.10.4: permissible power loss, IEC/TR 60890).
    TemperatureRise,
    Marking,
    HoseList,
    PctLoops,
    FluidNetlist,
    HoseConfiguration,
    TubingList,
    FluidDeviceGroups,
    ElectroFluid,
    RoutingList,
    BundleList,
    ShortCircuit,
    Selectivity,
    LoadCalculation,
    PowerSupplyBudget,
    SafetyFunctions,
    Verification,
    /// Inspection and test report of the installation (`crate::inspection`): the circuits.
    Inspection,
    /// Its data, visual inspection and verdict.
    InspectionSummary,
    /// Its sources of SELV, PELV and separated circuits.
    InspectionSources,
    FieldRouting,
    Bonding,
    RackElevation,
    PvStrings,
    InstallationCircuits,
    /// The rooms with the light they ask for and the light their luminaires give.
    Lighting,
    /// The identifiers and codes of the structure with their descriptions.
    StructureOverview,
    /// Cable lengths summed per cable type.
    CableTotals,
    /// Wiring ducts and mounting rails summed per part, with the stock bars needed.
    DuctsRailsTotals,
    /// The devices of each distribution board the user operates (protective, residual
    /// current and surge protective devices, switches) as a tree.
    BoardOverview,
    /// The copper bars developed flat; its graphical form draws each bar.
    CopperBars,
    /// The ratings of each assembly (IEC 61439) with what it is built into.
    AssemblyRatings,
}

impl ReportKind {
    pub const ALL: [ReportKind; 56] = [
        ReportKind::TableOfContents,
        ReportKind::StructureOverview,
        ReportKind::DeviceList,
        ReportKind::BillOfMaterials,
        ReportKind::TerminalDiagram,
        ReportKind::TerminalLineup,
        ReportKind::TerminalStripOverview,
        ReportKind::TerminalConnections,
        ReportKind::PlugDiagram,
        ReportKind::PinConnections,
        ReportKind::ConnectionList,
        ReportKind::DeviceConnections,
        ReportKind::PlcAssignment,
        ReportKind::PotentialList,
        ReportKind::PanelWiring,
        ReportKind::CableOverview,
        ReportKind::CableTotals,
        ReportKind::CableDiagram,
        ReportKind::CableConnections,
        ReportKind::CableSizing,
        ReportKind::RevisionOverview,
        ReportKind::HarnessData,
        ReportKind::DuctFill,
        ReportKind::DuctsRailsTotals,
        ReportKind::CopperBars,
        ReportKind::PanelLegend,
        ReportKind::DrillingPattern,
        ReportKind::Climate,
        ReportKind::TemperatureRise,
        ReportKind::Marking,
        ReportKind::HoseList,
        ReportKind::PctLoops,
        ReportKind::FluidNetlist,
        ReportKind::HoseConfiguration,
        ReportKind::TubingList,
        ReportKind::FluidDeviceGroups,
        ReportKind::ElectroFluid,
        ReportKind::RoutingList,
        ReportKind::BundleList,
        ReportKind::ShortCircuit,
        ReportKind::Selectivity,
        ReportKind::LoadCalculation,
        ReportKind::PowerSupplyBudget,
        ReportKind::SafetyFunctions,
        ReportKind::Verification,
        ReportKind::Inspection,
        ReportKind::InspectionSummary,
        ReportKind::InspectionSources,
        ReportKind::FieldRouting,
        ReportKind::Bonding,
        ReportKind::RackElevation,
        ReportKind::PvStrings,
        ReportKind::InstallationCircuits,
        ReportKind::Lighting,
        ReportKind::BoardOverview,
        ReportKind::AssemblyRatings,
    ];

    /// English catalog key of the title.
    pub fn title_key(self) -> &'static str {
        match self {
            ReportKind::TableOfContents => tr_const!("Table of contents"),
            ReportKind::DeviceList => tr_const!("Device list"),
            ReportKind::BillOfMaterials => tr_const!("Bill of materials"),
            ReportKind::TerminalDiagram => tr_const!("Terminal diagram"),
            ReportKind::TerminalLineup => tr_const!("Terminal line-up"),
            ReportKind::TerminalStripOverview => tr_const!("Terminal strip overview"),
            ReportKind::TerminalConnections => tr_const!("Terminal connection diagram"),
            ReportKind::PlugDiagram => tr_const!("Plug diagram"),
            ReportKind::PinConnections => tr_const!("Pin connection diagram"),
            ReportKind::DeviceConnections => tr_const!("Device connection diagram"),
            ReportKind::ConnectionList => tr_const!("Connection list"),
            ReportKind::PlcAssignment => tr_const!("PLC assignment list"),
            ReportKind::PotentialList => tr_const!("Potential overview"),
            ReportKind::PanelWiring => tr_const!("Wire list (panel routing)"),
            ReportKind::CableOverview => tr_const!("Cable overview"),
            ReportKind::CableDiagram => tr_const!("Cable diagram"),
            ReportKind::CableConnections => tr_const!("Cable connection diagram"),
            ReportKind::PanelLegend => tr_const!("Panel legend"),
            ReportKind::CableSizing => tr_const!("Cable sizing (voltage drop)"),
            ReportKind::RevisionOverview => tr_const!("Revision overview (changes)"),
            ReportKind::HarnessData => tr_const!("Harness data"),
            ReportKind::DuctFill => tr_const!("Duct fill levels"),
            ReportKind::DrillingPattern => tr_const!("Drilling pattern"),
            ReportKind::Climate => tr_const!("Enclosure climate"),
            ReportKind::TemperatureRise => tr_const!("Temperature-rise verification (IEC 61439-1)"),
            ReportKind::Marking => tr_const!("Marking"),
            ReportKind::HoseList => tr_const!("Hose list"),
            ReportKind::PctLoops => tr_const!("PCT loop overview"),
            ReportKind::FluidNetlist => tr_const!("Fluid netlist"),
            ReportKind::HoseConfiguration => tr_const!("Hose configuration"),
            ReportKind::TubingList => tr_const!("Tubing / piping list"),
            ReportKind::FluidDeviceGroups => tr_const!("Fluid device groups"),
            ReportKind::ElectroFluid => tr_const!("Electro-fluid cross reference"),
            ReportKind::RoutingList => tr_const!("Routing list (3D)"),
            ReportKind::BundleList => tr_const!("Bundle list"),
            ReportKind::ShortCircuit => tr_const!("Short circuit and disconnection"),
            ReportKind::Selectivity => tr_const!("Selectivity"),
            ReportKind::LoadCalculation => tr_const!("Load calculation"),
            ReportKind::PowerSupplyBudget => tr_const!("Power supply load budget"),
            ReportKind::SafetyFunctions => tr_const!("Safety functions (ISO 13849-1)"),
            ReportKind::Verification => tr_const!("Rule set verification"),
            ReportKind::Inspection => tr_const!("Inspection and test report"),
            ReportKind::InspectionSummary => tr_const!("Inspection and test report: summary"),
            ReportKind::InspectionSources => tr_const!("Inspection and test report: SELV, PELV and separation"),
            ReportKind::FieldRouting => tr_const!("Field cable routing"),
            ReportKind::Bonding => tr_const!("Equipotential bonding"),
            ReportKind::RackElevation => tr_const!("19-inch rack elevation"),
            ReportKind::PvStrings => tr_const!("PV strings"),
            ReportKind::InstallationCircuits => tr_const!("Installation circuits (cable lengths, voltage drop)"),
            ReportKind::Lighting => tr_const!("Lighting of the rooms (illuminance)"),
            ReportKind::StructureOverview => tr_const!("Structure overview"),
            ReportKind::CableTotals => tr_const!("Cable totals per type"),
            ReportKind::DuctsRailsTotals => tr_const!("Duct and rail totals (stock bars)"),
            ReportKind::BoardOverview => tr_const!("Distribution board overview"),
            ReportKind::CopperBars => tr_const!("Copper bars"),
            ReportKind::AssemblyRatings => tr_const!("Assembly ratings (IEC 61439)"),
        }
    }

    /// Title in the current language.
    pub fn title(self) -> &'static str {
        tr(self.title_key())
    }

    /// Name of the report in files, on the command line and in the registry.
    pub fn name(self) -> &'static str {
        match self {
            ReportKind::TableOfContents => "table_of_contents",
            ReportKind::DeviceList => "device_list",
            ReportKind::BillOfMaterials => "bill_of_materials",
            ReportKind::TerminalDiagram => "terminal_diagram",
            ReportKind::TerminalLineup => "terminal_lineup",
            ReportKind::TerminalStripOverview => "terminal_strip_overview",
            ReportKind::TerminalConnections => "terminal_connections",
            ReportKind::PlugDiagram => "plug_diagram",
            ReportKind::PinConnections => "pin_connections",
            ReportKind::ConnectionList => "connection_list",
            ReportKind::DeviceConnections => "device_connections",
            ReportKind::PlcAssignment => "plc_assignment",
            ReportKind::PotentialList => "potential_list",
            ReportKind::PanelWiring => "panel_wiring",
            ReportKind::CableOverview => "cable_overview",
            ReportKind::CableDiagram => "cable_diagram",
            ReportKind::CableConnections => "cable_connections",
            ReportKind::CableSizing => "cable_sizing",
            ReportKind::RevisionOverview => "revision_overview",
            ReportKind::HarnessData => "harness_data",
            ReportKind::DuctFill => "duct_fill",
            ReportKind::PanelLegend => "panel_legend",
            ReportKind::DrillingPattern => "drilling_pattern",
            ReportKind::Climate => "climate",
            ReportKind::TemperatureRise => "temperature_rise",
            ReportKind::Marking => "marking",
            ReportKind::HoseList => "hose_list",
            ReportKind::PctLoops => "pct_loops",
            ReportKind::FluidNetlist => "fluid_netlist",
            ReportKind::HoseConfiguration => "hose_configuration",
            ReportKind::TubingList => "tubing_list",
            ReportKind::FluidDeviceGroups => "fluid_device_groups",
            ReportKind::ElectroFluid => "electro_fluid",
            ReportKind::RoutingList => "routing_list",
            ReportKind::BundleList => "bundle_list",
            ReportKind::ShortCircuit => "short_circuit",
            ReportKind::Selectivity => "selectivity",
            ReportKind::LoadCalculation => "load_calculation",
            ReportKind::PowerSupplyBudget => "power_supply_budget",
            ReportKind::SafetyFunctions => "safety_functions",
            ReportKind::Verification => "verification",
            ReportKind::Inspection => "inspection",
            ReportKind::InspectionSummary => "inspection_summary",
            ReportKind::InspectionSources => "inspection_sources",
            ReportKind::FieldRouting => "field_routing",
            ReportKind::Bonding => "bonding",
            ReportKind::RackElevation => "rack_elevation",
            ReportKind::PvStrings => "pv_strings",
            ReportKind::InstallationCircuits => "installation_circuits",
            ReportKind::Lighting => "lighting",
            ReportKind::StructureOverview => "structure_overview",
            ReportKind::CableTotals => "cable_totals",
            ReportKind::DuctsRailsTotals => "ducts_rails_totals",
            ReportKind::BoardOverview => "board_overview",
            ReportKind::CopperBars => "copper_bars",
            ReportKind::AssemblyRatings => "assembly_ratings",
        }
    }

    /// The built-in kind of a name ([`ReportKind::name`]) or of the variant name that
    /// files written before format 2 hold (`DeviceList`); `fuse_overview`, the report the
    /// import of Elektroplanung made its fuse overview sheets before, is the distribution
    /// board overview.
    pub fn from_name(name: &str) -> Option<ReportKind> {
        if name == "fuse_overview" {
            return Some(ReportKind::BoardOverview);
        }
        ReportKind::ALL.into_iter().find(|k| k.name() == name || format!("{k:?}") == name)
    }
}

/// Name of a report: a built-in kind ([`ReportKind::name`]) or a report of a plugin.
/// Interned, so that page kinds stay `Copy`; stored in files as the snake_case name
/// (files written before format 2 hold the variant names of the built-in kinds).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReportId(&'static str);

fn intern(name: &str) -> &'static str {
    if let Some(k) = ReportKind::from_name(name) {
        return k.name();
    }
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    match names.get(name) {
        Some(s) => s,
        None => {
            let s: &'static str = Box::leak(name.to_string().into_boxed_str());
            names.insert(s);
            s
        }
    }
}

impl ReportId {
    pub fn new(name: &str) -> ReportId {
        ReportId(intern(name.trim()))
    }

    pub fn as_str(&self) -> &'static str {
        self.0
    }

    /// The built-in kind, if it is one.
    pub fn builtin(&self) -> Option<ReportKind> {
        ReportKind::ALL.into_iter().find(|k| k.name() == self.0)
    }

    /// Title in the current language: of the built-in kind, otherwise the name (the
    /// front ends know the titles of plugin reports).
    pub fn title(&self) -> String {
        self.builtin().map(|k| k.title().to_string()).unwrap_or_else(|| self.0.to_string())
    }
}

impl From<ReportKind> for ReportId {
    fn from(k: ReportKind) -> ReportId {
        ReportId(k.name())
    }
}

impl fmt::Debug for ReportId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ReportId({:?})", self.0)
    }
}

impl fmt::Display for ReportId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Serialize for ReportId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for ReportId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<ReportId, D::Error> {
        let name = String::deserialize(d)?;
        Ok(ReportId::new(&name))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
// The derived forms are `Page::serialize` and `Page::deserialize`; the traits (`page_graphics`)
// load the drawn fields of a page on disk before they write it.
#[serde(default, remote = "Self")]
pub struct Page {
    pub id: u64,
    /// Page number / name as shown in cross references, e.g. "3".
    pub name: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub description: String,
    /// Section the page is in (its id); 0 = top level. The name starts with the
    /// section's number.
    #[serde(skip_serializing_if = "is_zero")]
    pub section: u64,
    /// Structure of the page (IEC 81346) without prefix signs: functional assignment
    /// (`==`), function (`=`), installation site (`++`), location (`+`), other aspect
    /// (`#`) and higher-level product (`-`). Devices placed on the page inherit it.
    #[serde(skip_serializing_if = "String::is_empty", with = "structure_refs::assignment")]
    pub assignment: String,
    #[serde(skip_serializing_if = "stored_default", with = "structure_refs::function")]
    pub function: String,
    #[serde(skip_serializing_if = "String::is_empty", with = "structure_refs::installation")]
    pub installation: String,
    #[serde(skip_serializing_if = "stored_default", with = "structure_refs::location")]
    pub location: String,
    #[serde(skip_serializing_if = "String::is_empty", with = "structure_refs::other")]
    pub other: String,
    #[serde(skip_serializing_if = "String::is_empty", with = "structure_refs::product")]
    pub product: String,
    /// Page aspects of the page designation (key → code, e.g. `document` → `EFS`),
    /// see `crate::structure::PAGE_ASPECTS`; devices do not inherit them. Keys this
    /// version does not know are kept.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub designation: BTreeMap<String, String>,
    /// Released page: no changes until it is unlocked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Inserted by the configurator: replaced when it generates again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
    /// On a page of a project template: `OPTION=value` (as in the configurator); a
    /// project started from the template leaves the page out when it does not hold.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// Title block of this page; empty = the project's default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title_block: String,
    /// Plot frame (paper format, columns, rows); empty = the project's default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub frame: String,
    /// Drawing scale: real length per millimetre on the page (50 for 1 : 50). The
    /// sizes of shapes are shown in it, new dimensions measure in it.
    #[serde(skip_serializing_if = "is_unit")]
    pub scale: f32,
    /// Grid size of the page in mm (EPLAN's page property): the editor snaps to it on this
    /// page; 0 = none of its own, the user's grid size applies.
    #[serde(skip_serializing_if = "no_grid_size", deserialize_with = "grid_size")]
    pub grid: f32,
    /// File of a document page.
    #[serde(skip_serializing_if = "document_left_out")]
    document: Option<document::Document>,
    #[serde(skip_serializing_if = "is_schematic")]
    pub kind: PageKind,
    /// The page type (roadmap 2.38, [`page_types`]); empty: the built-in type of its kind.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub type_key: String,
    /// What an installation plan page shows.
    #[serde(default, skip_serializing_if = "PlanView::is_default")]
    pub plan: PlanView,
    /// What a model view page shows: direction, section, explosion, dimensions.
    #[serde(default, skip_serializing_if = "ModelView::is_default")]
    pub model: ModelView,
    /// Mounting layout pages: the one face of the enclosure the page shows alone, at a
    /// larger scale and with the legend plates of its devices (`device.legend`); none:
    /// all faces that carry items side by side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounting_face: Option<panel::Face>,
    /// Report pages: what part of the report the page shows (report blocks, pages
    /// output from other projects); none: the first rows of the whole report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<report_blocks::ReportPart>,
    #[serde(skip_serializing_if = "stored_default")]
    pub symbols: Vec<SymbolInst>,
    #[serde(skip_serializing_if = "stored_default")]
    pub wires: Vec<Wire>,
    #[serde(skip_serializing_if = "stored_default")]
    pub texts: Vec<TextItem>,
    #[serde(skip_serializing_if = "graphics_left_out")]
    shapes: Vec<Shape>,
    #[serde(skip_serializing_if = "graphics_without")]
    dimensions: Vec<Dimension>,
    #[serde(skip_serializing_if = "graphics_without")]
    images: Vec<ImageItem>,
    /// Reference drawings under the page: drawings of other trades (DXF / DWG).
    #[serde(skip_serializing_if = "graphics_without")]
    ref_drawings: Vec<RefDrawing>,
    /// Connection definition points: define number, colour, cross-section and
    /// cable core of the connection they sit on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conn_defs: Vec<ConnDef>,
    /// Cable definition lines: the wires they cross are cores of the cable.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cable_defs: Vec<CableDef>,
    /// Directed T-junctions: where three wires meet, which wires are the targets of
    /// the connection (`netlist::junctions`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub junctions: Vec<Junction>,
    /// Page property values.
    #[serde(skip_serializing_if = "properties::PageValues::is_empty")]
    pub values: properties::PageValues,
    /// Window macros placed on the page (macro boxes).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub macro_boxes: Vec<macro_box::MacroBox>,
    /// Structure boxes: areas whose devices take other structure identifiers than
    /// the page's (`crate::structure::scope`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub structure_boxes: Vec<structure::StructureBox>,
    /// Regions: outlines whose objects take their structure identifiers and property
    /// values (`region::Region`, roadmap 2.37).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<region::Region>,
    /// Lines left open by a move of their device ([`WireSettings::warn_moved`]): the
    /// check "Lines left by a move" lists those that still end open.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moved_lines: Vec<MovedLine>,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
    /// The drawn fields while they are on disk (`page_graphics`): none while the fields above
    /// hold them.
    #[serde(skip)]
    disk: Option<std::sync::Arc<page_graphics::DiskCell>>,
}

/// An end of a wire that a move left where it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MovedLine {
    pub wire: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub at: P,
}

/// Axis of the 3D view of an enclosure: x to the right, y up, z towards the door.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis3 {
    X,
    #[default]
    Y,
    Z,
}

impl Axis3 {
    pub const ALL: [Axis3; 3] = [Axis3::X, Axis3::Y, Axis3::Z];

    pub fn key(self) -> &'static str {
        match self {
            Axis3::X => "x",
            Axis3::Y => "y",
            Axis3::Z => "z",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Direction a model view looks from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewDir {
    Front,
    Right,
    Top,
    #[default]
    Iso,
    Back,
    Left,
}

impl ViewDir {
    pub const ALL: [ViewDir; 6] = [ViewDir::Front, ViewDir::Back, ViewDir::Left, ViewDir::Right, ViewDir::Top, ViewDir::Iso];

    /// Name shown (English, translate with `tr`).
    pub fn title(self) -> &'static str {
        match self {
            ViewDir::Front => tr_const!("Front"),
            ViewDir::Back => tr_const!("Rear"),
            ViewDir::Left => tr_const!("Left side"),
            ViewDir::Right => tr_const!("Right side"),
            ViewDir::Top => tr_const!("Top"),
            ViewDir::Iso => tr_const!("Isometric"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ViewDir::Front => "front",
            ViewDir::Back => "back",
            ViewDir::Left => "left",
            ViewDir::Right => "right",
            ViewDir::Top => "top",
            ViewDir::Iso => "iso",
        }
    }

    /// The direction of a key (`front`, `back`, `left`, `right`, `top`, `iso`), any case.
    pub fn of_key(key: &str) -> Option<ViewDir> {
        ViewDir::ALL.into_iter().find(|d| d.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// One view of a model view page: the direction it looks from, the doors, the overall
/// dimensions and where it stands on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewPlace {
    pub dir: ViewDir,
    /// The doors shown closed; otherwise they are left out and the inside shows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub doors: bool,
    /// The overall width and height (depth in a top view) dimensioned; not in an
    /// isometric view.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overall: bool,
    /// The middle of the view on the page in mm from the top left corner of the drawing
    /// area; `None`: beside the other views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
}

/// The plane a model view is cut at: what lies beyond `at` (mm, along `axis`) is left
/// out, or what lies before it with `flip`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionPlane {
    pub axis: Axis3,
    pub at: f32,
    pub flip: bool,
}

impl SectionPlane {
    /// A plane through the middle of the enclosure along `axis`: a new section shows the
    /// inside instead of cutting everything away.
    pub fn through_middle(axis: Axis3, e: &panel::Enclosure) -> Self {
        Self { axis, at: [e.width, e.height, e.depth][axis.index()] / 2.0, flip: false }
    }
}

/// A dimension of a model view drawn by hand between two points of the model (mm, the
/// coordinates of the 3D view).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandDim {
    pub a: [f32; 3],
    pub b: [f32; 3],
}

/// What a 3D model view page ([`PageKind::Model`]) shows: its first view with the
/// section, the explosion and the hand dimensions, and further views beside it, all at
/// the scale of the page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelView {
    pub dir: ViewDir,
    /// A section view: the model cut open at a plane.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<SectionPlane>,
    /// Exploded view: how far the parts move apart (0: not exploded, 1: twice as far
    /// from the middle as they are) along `explode_axis`.
    #[serde(skip_serializing_if = "is_zero_f32")]
    pub explode: f32,
    pub explode_axis: Axis3,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dimensions: Vec<HandDim>,
    /// The first view: doors, overall dimensions and place as in [`ViewPlace`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub doors: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overall: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f32; 2]>,
    /// The views after the first one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<ViewPlace>,
    /// The whole line-up the enclosure is bayed in, not the enclosure alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lineup: bool,
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

/// A stored grid size (`Page::grid`) that is none of [`Page::GRIDS`]: not written, so a file never
/// gets one (a non-finite size would be written as `null`, which no `f32` reads).
fn no_grid_size(v: &f32) -> bool {
    !Page::GRIDS.contains(v)
}

/// Reads a stored grid size: one that is none of [`Page::GRIDS`] (too large for an `f32`, negative,
/// `null`, a size of a file edited by hand) is read as 0, none of its own.
fn grid_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let g = Option::<f64>::deserialize(d)?.unwrap_or(0.0) as f32;
    Ok(if Page::GRIDS.contains(&g) { g } else { 0.0 })
}

impl ModelView {
    pub fn is_default(&self) -> bool {
        *self == ModelView::default()
    }

    /// The views of the page, the first one first.
    pub fn places(&self) -> Vec<ViewPlace> {
        std::iter::once(self.first()).chain(self.views.iter().copied()).collect()
    }

    pub fn first(&self) -> ViewPlace {
        ViewPlace { dir: self.dir, doors: self.doors, overall: self.overall, at: self.at }
    }

    /// Changes view `i` (0: the first one).
    pub fn set_place(&mut self, i: usize, v: ViewPlace) {
        if i == 0 {
            (self.dir, self.doors, self.overall, self.at) = (v.dir, v.doors, v.overall, v.at);
        } else if let Some(x) = self.views.get_mut(i - 1) {
            *x = v;
        }
    }
}

/// What an installation plan page ([`PageKind::InstallationPlan`]) shows besides the
/// rooms and the symbols of the devices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanView {
    /// The device tags beside the symbols.
    pub tags: bool,
    /// Symbols and connections in the colour of their circuit, with a legend of the
    /// circuits.
    pub circuit_colors: bool,
    /// The connections of the circuits from device to device.
    pub connections: bool,
    /// The location identifiers of the rooms (`+KIT`).
    pub room_names: bool,
    /// The descriptions of the rooms (`Kitchen`): those of their location identifiers in
    /// the structure management.
    pub room_descriptions: bool,
    /// The legend of the circuits and where it stands.
    pub legend: bool,
    pub legend_at: LegendAt,
    /// Font sizes in pt as printed: device tags (and cabinet names), rooms, legend.
    pub tag_size: f32,
    pub room_size: f32,
    pub legend_size: f32,
    /// Size of the device symbols and of the cabinet symbols in % (100: the usual plan
    /// symbol of 2.4 mm, the cabinet at its footprint).
    pub symbol_scale: f32,
    pub cabinet_scale: f32,
    /// The aspects of the device tags shown (the device name always): the full tag,
    /// or e.g. only the product aspect with the name (`-X1.6` of `=SD1+F1-X1.6`).
    #[serde(skip_serializing_if = "TagParts::is_all")]
    pub tag_parts: TagParts,
    /// The rooms (by name) the page is about: the drawing is centred on them, or fitted
    /// to them, and cut off at the edge of the drawing area; none: the whole level.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<String>,
}

impl Default for PlanView {
    fn default() -> Self {
        PlanView {
            tags: true,
            circuit_colors: true,
            connections: true,
            room_names: true,
            room_descriptions: true,
            legend: true,
            legend_at: LegendAt::Right,
            tag_size: 6.5,
            room_size: 10.5,
            legend_size: 8.0,
            symbol_scale: 100.0,
            cabinet_scale: 100.0,
            tag_parts: TagParts::default(),
            rooms: Vec::new(),
        }
    }
}

/// Where the legend of an installation plan page stands: a column at a side, or a
/// band at the top or the bottom of the drawing area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegendAt {
    #[default]
    Right,
    Left,
    Top,
    Bottom,
}

impl LegendAt {
    pub const ALL: [LegendAt; 4] = [LegendAt::Right, LegendAt::Left, LegendAt::Top, LegendAt::Bottom];

    /// Name shown (English, translate with `tr`).
    pub fn title(self) -> &'static str {
        match self {
            LegendAt::Right => tr_const!("Right"),
            LegendAt::Left => tr_const!("Left"),
            LegendAt::Top => tr_const!("Top"),
            LegendAt::Bottom => tr_const!("Bottom"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            LegendAt::Right => "right",
            LegendAt::Left => "left",
            LegendAt::Top => "top",
            LegendAt::Bottom => "bottom",
        }
    }
}

/// Which aspects of a device tag (IEC 81346) are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TagParts {
    pub assignment: bool,
    pub function: bool,
    pub installation: bool,
    pub location: bool,
    pub other: bool,
    pub product: bool,
}

impl Default for TagParts {
    fn default() -> Self {
        TagParts { assignment: true, function: true, installation: true, location: true, other: true, product: true }
    }
}

impl TagParts {
    /// Only the device name (no aspect shown).
    pub const NONE: TagParts = TagParts { assignment: false, function: false, installation: false, location: false, other: false, product: false };

    const fn of(function: bool, installation: bool, location: bool, product: bool) -> TagParts {
        TagParts { assignment: function, function, installation, location, other: installation, product }
    }

    /// The usual choices: the full tag, location and device, function and device, the
    /// device alone.
    pub const PRESETS: [(&'static str, TagParts); 4] = [
        (tr_const!("Full tag"), TagParts::of(true, true, true, true)),
        (tr_const!("Location and device"), TagParts::of(false, false, true, true)),
        (tr_const!("Function and device"), TagParts::of(true, false, false, true)),
        (tr_const!("Device only"), TagParts::of(false, false, false, true)),
    ];

    pub fn is_all(&self) -> bool {
        *self == TagParts::default()
    }

    /// Tag `tag` with only these aspects (the device name always).
    pub fn apply(&self, tag: &str) -> String {
        if self.is_all() {
            tag.to_string()
        } else {
            structure::Dt::parse(tag).tag_with(|a| self.get(a))
        }
    }

    pub fn get_mut(&mut self, a: structure::Aspect) -> &mut bool {
        match a {
            structure::Aspect::Assignment => &mut self.assignment,
            structure::Aspect::Function => &mut self.function,
            structure::Aspect::Installation => &mut self.installation,
            structure::Aspect::Location => &mut self.location,
            structure::Aspect::Other => &mut self.other,
            structure::Aspect::Product => &mut self.product,
        }
    }

    pub fn get(&self, a: structure::Aspect) -> bool {
        let mut c = *self;
        *c.get_mut(a)
    }
}

impl PlanView {
    pub fn is_default(&self) -> bool {
        *self == PlanView::default()
    }
}

impl Default for Page {
    fn default() -> Self {
        Page::new(0, "1", "", PageKind::Schematic)
    }
}

impl Page {
    /// The own text of a property of the page ([`crate::properties::own`]).
    pub fn own<'a>(&'a self, prj: &'a Project, key: &str) -> Option<std::borrow::Cow<'a, str>> {
        crate::properties::own(prj, self.id, &self.values, key)
    }

    /// Its content can be changed: a schematic, overview or graphics page that is
    /// not released. Report, cover and mounting pages are generated.
    pub fn is_editable(&self) -> bool {
        self.kind.is_drawing() && !self.locked
    }

    /// The definition points of a file written before points had a line (plan 2.20) that give
    /// another number than their wire, with the number to give instead. There the number on
    /// the wires was the one shown, the point's only where it was applied last: the point
    /// takes one set by hand and gives none beside an automatic one.
    #[allow(deprecated)]
    fn outdated_numbers(&self) -> Vec<(usize, String)> {
        let of = |c: &ConnDef| {
            let w = self.wires.iter().find(|w| c.lies_on(w)).filter(|w| !w.number.is_empty() && w.number != c.number)?;
            Some(if w.number_fixed { w.number.clone() } else { String::new() })
        };
        let old = |c: &ConnDef| c.line == 0 && c.from.is_none() && !c.number.is_empty();
        self.conn_defs.iter().enumerate().filter(|(_, c)| old(c)).filter_map(|(i, c)| Some((i, of(c)?))).collect()
    }

    fn take_wire_numbers(&mut self) {
        for (i, number) in self.outdated_numbers() {
            self.conn_defs[i].number = number;
        }
    }

    /// [`bind_points`] for the points and wires of the page.
    pub fn bind_points(&mut self) {
        bind_points(&mut self.conn_defs, &self.wires);
    }

    /// The grid sizes in mm a page can keep, the editor offers and `set_page --grid` takes: EPLAN's
    /// sizes. On 8 and 16 mm some of the 4 mm connection points sit between grid points; the snap
    /// lines catch them.
    pub const GRIDS: [f32; 5] = [1.0, 2.0, 4.0, 8.0, 16.0];

    /// The grid size the page keeps, as shown and snapped to; none when the user's applies. A size
    /// that is none of [`Page::GRIDS`] (set in memory, NaN) or on a page that is no drawing gives
    /// none; files are read and written through `grid_size` and `no_grid_size`.
    pub fn own_grid(&self) -> Option<f32> {
        Some(self.grid).filter(|g| self.kind.is_drawing() && Page::GRIDS.contains(g))
    }

    /// Sets the type of the page; one that is no drawing keeps no grid size, which nothing could
    /// show or clear there and which would come back with a drawing type.
    pub fn set_kind(&mut self, kind: PageKind) {
        self.kind = kind;
        if !kind.is_drawing() {
            self.grid = 0.0;
        }
    }

    pub fn new(id: u64, name: &str, description: &str, kind: PageKind) -> Page {
        Page {
            id,
            name: name.into(),
            description: description.into(),
            section: 0,
            assignment: String::new(),
            function: String::new(),
            installation: String::new(),
            location: String::new(),
            other: String::new(),
            product: String::new(),
            designation: BTreeMap::new(),
            locked: false,
            generated: false,
            condition: String::new(),
            title_block: String::new(),
            frame: String::new(),
            scale: 1.0,
            grid: 0.0,
            document: None,
            kind,
            type_key: String::new(),
            plan: PlanView::default(),
            model: ModelView::default(),
            mounting_face: None,
            report: None,
            symbols: Vec::new(),
            wires: Vec::new(),
            texts: Vec::new(),
            shapes: Vec::new(),
            dimensions: Vec::new(),
            images: Vec::new(),
            ref_drawings: Vec::new(),
            conn_defs: Vec::new(),
            cable_defs: Vec::new(),
            junctions: Vec::new(),
            values: Default::default(),
            macro_boxes: Vec::new(),
            structure_boxes: Vec::new(),
            regions: Vec::new(),
            moved_lines: Vec::new(),
            extra: Default::default(),
            disk: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
            && self.wires.is_empty()
            && self.texts.is_empty()
            && self.drawn_counts()[..3].iter().all(|n| *n == 0)
            && !self.drawn_unread()
            && self.conn_defs.is_empty()
            && self.cable_defs.is_empty()
            && self.junctions.is_empty()
            && self.structure_boxes.is_empty()
            && self.regions.is_empty()
    }
}

/// A section of pages, like a directory: holds pages and subsections. Its full
/// number (`2.3`) is the numbers of its parents and its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub id: u64,
    /// Parent section; 0 = top level.
    #[serde(skip_serializing_if = "is_zero")]
    pub parent: u64,
    /// Number within the parent, e.g. `3` or `A`.
    pub number: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbolInst {
    pub id: u64,
    /// Key into the symbol library.
    #[serde(skip_serializing_if = "stored_default")]
    pub sym: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub pos: P,
    /// Quarter turns clockwise.
    #[serde(skip_serializing_if = "stored_default")]
    pub rot: u8,
    #[serde(skip_serializing_if = "stored_default")]
    pub mirror: bool,
    /// Device tag, e.g. `-K1`: the text of the name row of [`SymbolInst::device`] (derived;
    /// set it with [`SymbolInst::set_tag`]).
    #[serde(skip_serializing_if = "stored_default")]
    pub tag: String,
    /// The hidden id of the device of `tag`, in memory only (roadmap 2.2b PR 3).
    #[serde(skip)]
    pub device: device_ref::DeviceRef,
    /// The hidden id of the cable of a cable symbol ([`SymbolInst::is_cable_symbol`]), in memory
    /// only; a cable symbol has no device.
    #[serde(skip)]
    pub cable_ref: device_ref::CableRef,
    /// Symbol specific designation: terminal number, potential name, PLC address,
    /// interruption point name, ...
    #[serde(skip_serializing_if = "stored_default")]
    pub label: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub function_text: String,
    /// Connection point designations, one per symbol pin.
    #[serde(skip_serializing_if = "stored_default")]
    pub pins: Vec<String>,
    /// Stable numbers of the connection points, one per symbol pin (roadmap 2.43,
    /// module `points`); empty: 1, 2, 3 … in the order of the pins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub point_ids: Vec<u32>,
    /// The highest connection point number given out, so that the number of a dropped point
    /// is not given again; 0: none beyond the points there are.
    #[serde(skip_serializing_if = "is_zero")]
    pub point_max: u32,
    /// Logic attributes set on connection points, by point number (`points::ATTRIBUTES`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub point_values: BTreeMap<u32, properties::Values>,
    /// Tag block placed by hand: position of its top-left corner relative to `pos`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_offset: Option<P>,
    /// Place of the contact image of a coil or another main function; None: the one
    /// of the project ([`CrossRefs::contact_image_place`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_image_place: Option<ContactImagePlace>,
    /// Contact image placed by hand: middle of the contact of its first row (a mirror)
    /// or the point where its lines cross (a cross) relative to `pos`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_image_offset: Option<P>,
    /// Connection point designations placed by hand, one per symbol pin (missing or
    /// default ones are placed automatically).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pin_placements: Vec<PinPlacement>,
    /// Interruption points: side of the name and the cross reference.
    #[serde(skip_serializing_if = "TextSide::is_auto")]
    pub text_side: TextSide,
    /// Interruption points: name placed by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_place: Option<TextPlace>,
    /// Interruption points: cross reference placed by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xref_place: Option<TextPlace>,
    /// Interruption points: on a vertical conductor the name and the cross reference
    /// are turned along it (read from bottom to top), as they are on a horizontal one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_along: bool,
    /// Terminals: level of this terminal of a multi-level block (1 = bottom; missing: 1). Files
    /// before roadmap 2.21 PR 2 could give it by the designation in the strip
    /// (`StripData::levels`), which the load moves here ([`terminal_blocks`]).
    #[serde(default, skip_serializing_if = "level_not_saved", deserialize_with = "terminal_level")]
    pub level: Option<u8>,
    /// Terminals and plug pins: place among the terminals of the strip or the pins of the plug,
    /// a key of [`crate::sort_key`]; empty: by designation among the keyed ones
    /// ([`terminal_order`], roadmap 2.21).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sort_key: String,
    /// Terminals on an upper level: the hidden ID of the terminal whose block they stand on (0:
    /// it starts a block or stands alone), so that a sort, a renumbering or a new designation
    /// leaves the blocks as they are ([`terminal_blocks`], roadmap 2.21).
    #[serde(skip_serializing_if = "stored_default")]
    pub block: u64,
    /// The function template of its device's parts it was paired with: its place in the
    /// templates of the parts, from 1; 0 is none ([`crate::parts::pair_templates`], roadmap 2.22).
    #[serde(skip_serializing_if = "is_zero")]
    pub template: u32,
    /// Further properties shown beside the symbol (part number, description …).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<PlacedProp>,
    /// Placement scheme the placed properties were taken from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme: String,
    /// Arrangement entry of the connection point designations (from the scheme).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin_text: Option<ArrangedText>,
    /// Arrangement entry of the contact image (from the scheme).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contact_text: Option<ArrangedText>,
    /// Look of the tag block set by hand (height, angle, alignment, box width, bold,
    /// italic); None: as the page writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_text: Option<TagText>,
    /// What is set at this placed symbol in place of what its symbol gives.
    #[serde(skip_serializing_if = "UserDefined::is_empty")]
    pub user_defined: UserDefined,
    /// Function definition; empty = the symbol's built-in one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub function_def: String,
    /// The hidden id of the symbol that is the function of this further placement (roadmap
    /// 2.19, [`crate::placements`]); 0: the symbol is a function itself.
    #[serde(skip_serializing_if = "is_zero")]
    pub function: u64,
    /// A symbol of a main function that is not the main function of its device (roadmap 2.19,
    /// `set_main_function`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auxiliary: bool,
    /// Function, terminal and PLC connection point property values.
    #[serde(skip_serializing_if = "properties::SymbolValues::is_empty")]
    pub values: properties::SymbolValues,
    /// Shared logical channels shown by several representations of this device.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub plc_bindings: BTreeMap<usize,plc_hw::ChannelBinding>,
    /// Freely drawn device box: width and height of its outline, from `pos` towards
    /// +x / +y before the rotation (see [`crate::device_boxes`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<P>,
    /// Connection point designation placed by hand (symbols with one connection point,
    /// such as device connection points); None: beside the connection point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin_label: Option<PinLabel>,
    /// Connection points that preset the end of their connections, by pin index; it
    /// wins over [`WireSettings::source_by`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pin_ends: BTreeMap<usize, ConnectionEnd>,
    /// What a device box does for the device of its tag (see [`crate::device_boxes`]).
    #[serde(skip_serializing_if = "DeviceBoxRole::is_device")]
    pub box_role: DeviceBoxRole,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

/// What a device box does for the device of its tag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceBoxRole {
    /// The box is the device.
    #[default]
    Device,
    /// More connection points of a device placed elsewhere.
    Extension,
    /// Connection points a device placed elsewhere already has, shown again.
    View,
}

impl DeviceBoxRole {
    pub fn is_device(&self) -> bool {
        *self == DeviceBoxRole::Device
    }
}

/// Position of a connection point designation relative to the symbol position and
/// its alignment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinLabel {
    pub offset: P,
    pub anchor: crate::symbols::Anchor,
}

impl SymbolInst {
    /// Sets the device tag. The symbol is unbound until [`Project::bind_devices`] (which
    /// every commit runs) looks the tag up: a tag that exists joins that device.
    pub fn set_tag(&mut self, tag: impl Into<String>) {
        self.tag = tag.into();
        self.device = Default::default();
        self.cable_ref = Default::default();
    }

    /// Whether the symbol shows the tag of a cable (its `function.cable` value is its tag):
    /// a cable symbol belongs to the cable, not to a device.
    pub fn is_cable_symbol(&self) -> bool {
        !self.values.cable().is_empty() && self.values.cable() == self.tag
    }

    /// The own text of a property of the symbol ([`crate::properties::own`]).
    pub fn own<'a>(&'a self, prj: &'a Project, key: &str) -> Option<std::borrow::Cow<'a, str>> {
        crate::properties::own(prj, self.id, &self.values, key)
    }

    /// The key of the symbol this one places, without its scale factor
    /// ([`crate::symlib::scaled_key`]).
    pub fn library_key(&self) -> &str {
        crate::symlib::scale_of(&self.sym).0
    }

    /// Area of the symbol graphics in its own coordinates: the outline of a device box,
    /// else the symbol's.
    pub fn local_bounds(&self, def: &crate::symbols::SymbolDef) -> crate::geom::R {
        match self.size {
            Some(sz) => crate::geom::R::from_points(p(0.0, 0.0), sz),
            None => def.bounds,
        }
    }

    /// Area of the symbol graphics on the page (a device box is not mirrored).
    pub fn bounds(&self, def: &crate::symbols::SymbolDef) -> crate::geom::R {
        let b = self.local_bounds(def);
        let mirror = self.mirror && self.size.is_none();
        let mut r = crate::geom::R::nothing();
        for c in [b.min, p(b.max.x, b.min.y), b.max, p(b.min.x, b.max.y)] {
            r.extend(self.pos + c.transform(self.rot, mirror));
        }
        r
    }

    /// A cable marker follows its inventory; other explicit part references never fall back.
    pub fn selected_part_number<'a>(&self, prj: &'a Project) -> Option<&'a str> {
        if let Some(tag)=prj.function_of(self).own(prj, "function.cable") {
            return prj.cable(&tag).filter(|cable|!cable.part.is_empty()).map(|cable|cable.part.as_str())
        }
        if let Some(number) = prj.function_of(self).values.get("function.part_number") {
            if let Some(device) = prj.devices.get(&self.tag) {
                if let Some(part)=device.parts.iter().find(|p|p.number==*number) {return Some(part.number.as_str());}
            }
            return prj.cable(&self.tag).filter(|c| c.part == *number).map(|c| c.part.as_str());
        }
        self.assigned_part_number(prj, 1)
    }

    pub fn assigned_part_number<'a>(&self, prj: &'a Project, index: usize) -> Option<&'a str> {
        let index = index.checked_sub(1)?;
        if let Some(tag)=prj.function_of(self).own(prj, "function.cable") {
            return prj.cable(&tag).filter(|cable|index==0 && !cable.part.is_empty()).map(|cable|cable.part.as_str())
        }
        if let Some(device) = prj.devices.get(&self.tag) {
            return device.parts.get(index).map(|part| part.number.as_str());
        }
        prj.cable(&self.tag).filter(|c| index == 0 && !c.part.is_empty()).map(|c| c.part.as_str())
    }

    /// Electrical identity of an interruption point; its displayed name stays unchanged.
    pub fn interruption_key(&self) -> String {
        match Some(self.values.connection_scope()).filter(|scope| !scope.is_empty()) {
            Some(scope) => format!("\0{}\0{}", scope, self.label),
            None => self.label.clone(),
        }
    }
}

/// The level of a terminal symbol in a project file: 2 to 9 is a level of its own, 0 and
/// 1 none. Anything else loads all the same and counts as no level
/// ([`SymbolInst::own_level`]); the check reports it. A whole number up to 255 is kept and
/// saved as it was; one that does not fit (negative, larger, not a whole number) is held
/// as 255 and left out when the project is saved.
fn terminal_level<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Whole(i64),
        Number(f64),
        Other(serde::de::IgnoredAny),
    }
    let raw: Option<Raw> = serde::Deserialize::deserialize(d)?;
    let whole = |v: i64| match v {
        0 | 1 => None,
        2..=255 => Some(v as u8),
        _ => Some(u8::MAX),
    };
    Ok(match raw {
        None => None,
        Some(Raw::Whole(v)) => whole(v),
        Some(Raw::Number(v)) if v.fract() == 0.0 && v.abs() < 1e15 => whole(v as i64),
        Some(Raw::Number(_) | Raw::Other(_)) => Some(u8::MAX),
    })
}

/// Whether the level of a terminal symbol is left out of the project file: none, or one
/// that did not fit when it was read (see [`terminal_level`]).
fn level_not_saved(level: &Option<u8>) -> bool {
    level.is_none_or(|l| l == u8::MAX)
}

/// Levels of multi-level terminals: 1 (bottom) to 9.
pub const MAX_TERMINAL_LEVEL: u8 = 9;

/// Designation and level of a terminal key typed by hand (`3`, `3@2`): `@` and one digit
/// of 1 to 9 right after a designation is a level (`3@1` is level 1, no level of its own);
/// anything else, also `1@0`, `3@` or `3@12`, is a designation as it is.
pub fn parse_terminal_key(text: &str) -> (&str, Option<u8>) {
    match text.rsplit_once('@') {
        Some((base, n)) if !base.is_empty() && n.len() == 1 => match n.as_bytes()[0] {
            d @ b'1'..=b'9' => (base, Some(d - b'0')),
            _ => (text, None),
        },
        _ => (text, None),
    }
}

impl Default for SymbolInst {
    fn default() -> Self {
        SymbolInst {
            id: 0,
            sym: String::new(),
            pos: p(0.0, 0.0),
            rot: 0,
            mirror: false,
            tag: String::new(),
            device: Default::default(),
            cable_ref: Default::default(),
            label: String::new(),
            function_text: String::new(),
            pins: Vec::new(),
            point_ids: Vec::new(),
            point_max: 0,
            point_values: BTreeMap::new(),
            tag_offset: None,
            contact_image_place: None,
            contact_image_offset: None,
            pin_placements: Vec::new(),
            text_side: TextSide::Auto,
            label_place: None,
            xref_place: None,
            text_along: false,
            level: None,
            sort_key: String::new(),
            block: 0,
            template: 0,
            props: Vec::new(),
            scheme: String::new(),
            pin_text: None,
            contact_text: None,
            tag_text: None,
            user_defined: UserDefined::default(),
            function_def: String::new(),
            function: 0,
            auxiliary: false,
            values: Default::default(),
            plc_bindings: BTreeMap::new(),
            size: None,
            pin_label: None,
            pin_ends: BTreeMap::new(),
            box_role: DeviceBoxRole::Device,
            extra: Default::default(),
        }
    }
}

impl SymbolInst {
    /// Placement of the designation of pin `i` (default: automatic).
    pub fn pin_placement(&self, i: usize) -> PinPlacement {
        self.pin_placements.get(i).copied().unwrap_or_default()
    }

    /// Places the designation of pin `i`; trailing automatic ones are not stored.
    pub fn set_pin_placement(&mut self, i: usize, label: PinPlacement) {
        if self.pin_placements.len() <= i {
            self.pin_placements.resize(i + 1, PinPlacement::default());
        }
        self.pin_placements[i] = label;
        while self.pin_placements.last().is_some_and(|l| l.is_auto()) {
            self.pin_placements.pop();
        }
    }

    /// Key of a terminal in the strip's jumpers and in references as the symbol alone gives
    /// it: its designation, and for a terminal on an upper level `designation@level` (`3@2`).
    /// One on the block of a terminal with another designation is called by its designation
    /// alone ([`Project::terminal_key`]).
    pub fn terminal_key(&self) -> String {
        match self.own_level() {
            Some(l) => format!("{}@{}", self.label, l),
            None => self.label.clone(),
        }
    }

    /// The level of a terminal set on the symbol, if it is one (2 to 9).
    pub fn own_level(&self) -> Option<u8> {
        self.level.filter(|l| (2..=MAX_TERMINAL_LEVEL).contains(l))
    }

    /// Shows the name and the cross reference of an interruption point on `side`,
    /// dropping texts placed by hand.
    pub fn set_text_side(&mut self, side: TextSide) {
        self.text_side = side;
        self.label_place = None;
        self.xref_place = None;
        // Turned texts belong to the automatic placement.
        if !side.is_auto() {
            self.text_along = false;
        }
    }

    /// Turns the name and the cross reference of a vertical interruption point along its
    /// conductor, or sets them horizontal again. Turning puts the side on automatic and
    /// drops the texts placed by hand (the caller checks that the point is vertical:
    /// [`crate::render::is_vertical_point`]); turning back leaves the placement as it is.
    pub fn set_text_along(&mut self, along: bool) {
        self.text_along = along;
        if along {
            self.set_text_side(TextSide::Auto);
        }
    }

    /// Are the name or the cross reference not placed automatically?
    pub fn texts_placed(&self) -> bool {
        !self.text_side.is_auto() || self.label_place.is_some() || self.xref_place.is_some() || self.text_along
    }
}

/// Where the name and the cross reference of an interruption point are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextSide {
    /// Horizontal points: the name above and the cross reference below the conductor,
    /// ending at the connection point (inside the page for points at its edge);
    /// vertical points: beside the arrow.
    #[default]
    Auto,
    Above,
    Below,
    Left,
    Right,
}

impl TextSide {
    pub const ALL: [TextSide; 5] = [TextSide::Auto, TextSide::Above, TextSide::Below, TextSide::Left, TextSide::Right];

    pub fn is_auto(&self) -> bool {
        *self == TextSide::Auto
    }

    /// Name in commands and files.
    pub fn code(self) -> &'static str {
        match self {
            TextSide::Auto => "auto",
            TextSide::Above => "above",
            TextSide::Below => "below",
            TextSide::Left => "left",
            TextSide::Right => "right",
        }
    }

    pub fn from_code(code: &str) -> Option<TextSide> {
        TextSide::ALL.into_iter().find(|s| s.code() == code)
    }

    pub fn title(self) -> &'static str {
        match self {
            TextSide::Auto => tr("Automatic"),
            TextSide::Above => tr("Above"),
            TextSide::Below => tr("Below"),
            TextSide::Left => tr("Left"),
            TextSide::Right => tr("Right"),
        }
    }
}

/// A symbol text placed by hand: its anchor point (vertically centred) relative to the
/// symbol position, its horizontal alignment and its rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextPlace {
    pub offset: P,
    #[serde(skip_serializing_if = "is_left", default = "default_anchor")]
    pub anchor: Anchor,
    /// Rotation in degrees, counter-clockwise on the page (90: reads from bottom to
    /// top), about the anchor point; the symbol's own turns do not change it.
    #[serde(skip_serializing_if = "is_zero", default)]
    pub angle: f32,
}

/// Placement of a connection point designation set by hand. Side and offset are in
/// the symbol's own orientation; the default is automatic placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinPlacement {
    /// Side of the connection point; None = chosen automatically.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<LabelSide>,
    /// Shift from the position of the side in mm.
    #[serde(skip_serializing_if = "is_zero")]
    pub offset: P,
}

impl PinPlacement {
    pub fn is_auto(&self) -> bool {
        *self == PinPlacement::default()
    }
}

/// Fixed placeable properties of older files (now property keys, see
/// [`PropKind::key`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PropKind {
    #[default]
    Description,
    PartNumber,
    TypeNumber,
    Manufacturer,
    Label,
    Pins,
    Structure,
}

/// A property shown at a position relative to a symbol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacedProp {
    /// Property key (with index), see [`crate::properties`].
    pub key: String,
    /// Anchor point of the text relative to the symbol position.
    pub offset: P,
    pub size: f32,
    #[serde(skip_serializing_if = "is_left", default = "default_anchor")]
    pub anchor: crate::symbols::Anchor,
    /// Shown as `Name: value`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub name: bool,
    /// Fixed property of older files, converted on loading.
    #[serde(rename = "kind", skip_serializing)]
    pub legacy: Option<PropKind>,
    /// Font, width factor, style, colour, layer, visibility.
    #[serde(skip_serializing_if = "is_zero")]
    pub text: PropText,
    /// Vertical alignment, angle, line spacing, languages.
    #[serde(skip_serializing_if = "is_zero")]
    pub format: PropFormat,
    /// Frame, fill and leader line.
    #[serde(rename = "box", skip_serializing_if = "is_zero")]
    pub text_box: PropBox,
    /// Fixed width and height, line breaks, hyphenation, shrinking.
    #[serde(skip_serializing_if = "is_zero")]
    pub fit: PropFit,
    /// Unit, decimal places, zero as blank, date format.
    #[serde(skip_serializing_if = "is_zero")]
    pub value: PropValueFormat,
    /// Docking, centring, base point, column and row.
    #[serde(skip_serializing_if = "is_zero")]
    pub position: PropPosition,
}

impl Default for PlacedProp {
    fn default() -> Self {
        PlacedProp {
            key: String::new(),
            offset: p(4.0, 4.0),
            size: 2.0,
            anchor: crate::symbols::Anchor::Left,
            name: false,
            legacy: None,
            text: Default::default(),
            format: Default::default(),
            text_box: Default::default(),
            fit: Default::default(),
            value: Default::default(),
            position: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Wire {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub a: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub b: P,
    /// Cubic control offsets from the start and end terminals, in page millimetres.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<[P; 2]>,
    /// Wire colour set manually (e.g. "BK", "BU", "GNYE"); empty = from the
    /// potential definition or the project default.
    #[serde(skip_serializing_if = "stored_default")]
    pub color: String,
    /// Cross-section set manually (e.g. "1.5 mm²"); empty = automatic. Hoses and
    /// pipes (fluid nets): nominal size, e.g. "8 mm" or "DN25".
    #[serde(skip_serializing_if = "stored_default")]
    pub cross_section: String,
    /// Conductor construction/type, e.g. H07V-K or MKEM; empty = unspecified.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wire_type: String,
    /// Name of the connection class whose values the wire takes unless set on it; empty = none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// Medium of a hose / pipe; None = the project's default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub medium: Option<fluid::Medium>,
    /// Length of a hose / pipe in metres; 0 = not set.
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
    /// Hose / tube / pipe configuration (line type, part, fittings, rating).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hose: Option<fluid::HoseConfig>,
    /// Wire (connection) number of an older file: moved onto a definition point on load
    /// ([`Project::normalize`]), so empty in a project read; plan 2.20, PR 4.
    #[serde(skip_serializing_if = "String::is_empty")]
    #[deprecated(note = "the number of a connection is on its definition points (`connection::set_number`, `wirenum::number_of`)")]
    pub number: String,
    /// Set manually: automatic numbering keeps it (an older file, as `number`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[deprecated(note = "the number of a connection is on its definition points (`connection::set_number`, `wirenum::number_of`)")]
    pub number_fixed: bool,
    /// Suppress automatic number and cable/core labels when annotations are placed separately.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_labels: bool,
    /// Explicit live labels, retained independently of automatic label visibility.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<wiring::WireLabel>,
    /// Per-wire junction policy; None inherits the page's legacy setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explicit_junctions: Option<bool>,
    /// Tag of the cable this wire is a core of, and the core designation.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cable: String,
    /// The cable of `cable` by id, in memory only (set the text with [`Wire::set_cable`]).
    #[serde(skip)]
    pub cable_ref: device_ref::CableRef,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub core: String,
    /// Core designation placed by hand: offset from its automatic position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core_offset: Option<P>,
    /// Cable tag placed by hand (on the wire that shows it): offset from its
    /// automatic position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cable_offset: Option<P>,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

impl Wire {
    /// Sets the cable tag. The wire is unbound until [`Project::bind_devices`] (which every
    /// commit runs) looks the tag up: a tag that is a cable joins that cable.
    pub fn set_cable(&mut self, tag: impl Into<String>) {
        self.cable = tag.into();
        self.cable_ref = Default::default();
    }

    /// Cubic handle vectors relative to the corresponding sheet endpoints.
    pub fn bezier_offsets(&self) -> [P; 2] {
        self.bend.unwrap_or([(self.b - self.a) * (1.0 / 3.0), (self.a - self.b) * (1.0 / 3.0)])
    }

    /// Point on the sheet wire at Bézier parameter t, from start to end.
    pub fn point_at(&self, t: f32) -> P {
        if self.bend.is_none() { return self.a + (self.b - self.a) * t; }
        let [c, d] = self.bezier_offsets();
        let s = 1.0 - t;
        self.a * (s*s*s) + (self.a + c) * (3.0*s*s*t) + (self.b + d) * (3.0*s*t*t) + self.b * (t*t*t)
    }

    /// Polyline shared by rendering and sheet geometry queries.
    pub fn drawn_points(&self) -> Vec<P> {
        if self.bend.is_none() { return vec![self.a, self.b]; }
        (0..=64).map(|i| self.point_at(i as f32 / 64.0)).collect()
    }

    /// Consecutive line segments used to display the sheet path.
    pub fn sheet_segments(&self) -> impl Iterator<Item = (P, P)> + '_ {
        let count = if self.bend.is_some() { 64 } else { 1 };
        (0..count).map(move |i| (self.point_at(i as f32 / count as f32), self.point_at((i + 1) as f32 / count as f32)))
    }

    /// Point indicating the outgoing direction at an endpoint of a sheet wire.
    pub fn leaving_towards(&self, end: P, fallback: P) -> P {
        if let Some([first,last]) = self.bend {
            if end.same(self.a) && first.len() > 0.001 { return end + first; }
            if end.same(self.b) && last.len() > 0.001 { return end + last; }
        }
        fallback
    }

    /// Whether the interior accepts an electrical contact (bent wires use terminals only).
    pub fn contact_inside(&self, q: P) -> bool {
        self.bend.is_none() && crate::geom::on_segment_interior(q, self.a, self.b)
    }

    /// Distance in page millimetres to the drawn path.
    pub fn distance_to(&self, q: P) -> f32 {
        if self.bend.is_none() { return crate::geom::dist_to_segment(q, self.a, self.b); }
        self.drawn_points().windows(2).map(|s| crate::geom::dist_to_segment(q, s[0], s[1])).fold(f32::INFINITY, f32::min)
    }

    /// The share of its drawn length from its end `a` at the place nearest to `q`, 0 to 1.
    pub fn share_at(&self, q: P) -> f32 {
        if self.bend.is_none() {
            return (self.a.dist(q) / self.a.dist(self.b).max(1e-4)).clamp(0.0, 1.0);
        }
        let (mut nearest, mut at, mut length) = (f32::INFINITY, 0.0, 0.0);
        for s in self.drawn_points().windows(2) {
            let (len, off) = (s[0].dist(s[1]), crate::geom::dist_to_segment(q, s[0], s[1]));
            if off < nearest {
                let (ab, aq) = (s[1] - s[0], q - s[0]);
                let along = ((aq.x * ab.x + aq.y * ab.y) / len.max(1e-4)).clamp(0.0, len);
                (nearest, at) = (off, length + along);
            }
            length += len;
        }
        (at / length.max(1e-4)).clamp(0.0, 1.0)
    }

    /// The place on the drawn wire at the share `t` of its length ([`Wire::share_at`]).
    pub fn at_share(&self, t: f32) -> P {
        if self.bend.is_none() {
            return self.point_at(t);
        }
        let points = self.drawn_points();
        let mut rest = points.windows(2).map(|s| s[0].dist(s[1])).sum::<f32>() * t.clamp(0.0, 1.0);
        for s in points.windows(2) {
            let len = s[0].dist(s[1]);
            if rest <= len {
                return s[0] + (s[1] - s[0]) * (rest / len.max(1e-4));
            }
            rest -= len;
        }
        self.b
    }

    /// Parameter of the sampled point nearest the pointer.
    pub fn drag_parameter(&self, q: P) -> f32 {
        (1..64).map(|i| i as f32 / 64.0).min_by(|a,b| self.point_at(*a).dist(q).total_cmp(&self.point_at(*b).dist(q))).unwrap_or(0.5)
    }

    pub fn requires_explicit_junctions(&self,page:&Page)->bool {
        self.explicit_junctions.unwrap_or_else(||page.values.explicit_wire_junctions())
    }

    pub fn junction_policy(&self)->&'static str {
        match self.explicit_junctions {None=>"inherit",Some(true)=>"explicit",Some(false)=>"implicit"}
    }

    /// Whether it carries a number of an older file or clip ([`Wire::clear_legacy_number`]).
    #[allow(deprecated)]
    pub fn has_legacy_number(&self) -> bool {
        !self.number.is_empty() || self.number_fixed
    }

    /// Forgets a number a wire of an older file or clip carries, read nowhere once its
    /// connection is numbered on definition points ([`Project::normalize`]).
    #[allow(deprecated)]
    pub fn clear_legacy_number(&mut self) {
        self.number.clear();
        self.number_fixed = false;
    }

    pub fn same_properties(&self,other:&Self)->bool {
        self.bend.is_none() && other.bend.is_none() && self.color==other.color && self.cross_section==other.cross_section && self.wire_type==other.wire_type && self.class==other.class
            && self.medium==other.medium && self.length==other.length && self.hose==other.hose
            && self.hide_labels==other.hide_labels
            && self.cable==other.cable && self.core==other.core && self.explicit_junctions==other.explicit_junctions
    }
}

/// `skip_serializing_if` for numbers at their default.
pub(crate) fn is_zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// A cable; its cores are assigned to wires (`Wire::cable` / `Wire::core`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Cable {
    pub id: u64,
    /// Complete device tag, e.g. `=A1-W1`.
    pub tag: String,
    /// Cable type, e.g. "H07RN-F 4G1.5".
    #[serde(skip_serializing_if = "stored_default")]
    pub cable_type: String,
    /// Core designations separated by blanks, e.g. "BN BK GY GNYE" or "1 2 3 GNYE".
    #[serde(skip_serializing_if = "stored_default")]
    pub cores: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub cross_section: String,
    /// Length in metres.
    #[serde(skip_serializing_if = "stored_default")]
    pub length: f32,
    /// Part number (bill of materials: length × part).
    #[serde(skip_serializing_if = "stored_default")]
    pub part: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub description: String,
    /// Network / bus cable for this bus system (`None`: ordinary cable).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bus: Option<devdesc::BusKind>,
    /// The cable has an overall shield; `None`: from the cable type and the bus.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shielded: Option<bool>,
    /// Ends at which the shield is connected.
    #[serde(skip_serializing_if = "routing3d::ShieldEnds::is_both")]
    pub shield_ends: routing3d::ShieldEnds,
    /// Outer diameter in mm; 0 = estimated from cores and cross-section.
    #[serde(skip_serializing_if = "is_zero")]
    pub diameter: f32,
    /// Cable property values.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: properties::Values,
    /// The cores that carry data, by id (roadmap 2.29, [`line::Core`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub core_rows: Vec<line::Core>,
    /// The shields of the cable as rows ([`line::Shield`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shields: Vec<line::Shield>,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

impl Cable {
    /// The own text of a property of the cable ([`crate::properties::own`]).
    pub fn own<'a>(&'a self, prj: &'a Project, key: &str) -> Option<std::borrow::Cow<'a, str>> {
        crate::properties::own(prj, self.id, &self.values, key)
    }

    pub fn core_list(&self) -> Vec<String> {
        self.cores.split_whitespace().map(String::from).collect()
    }

    /// Whether `self` and `other` hold the same values, a length or diameter that is not a number too (`==` never
    /// finds such a cable equal to itself).
    pub fn same(&self, other: &Cable) -> bool {
        self == other || {
            let bare = |c: &Cable| Cable { length: 0.0, diameter: 0.0, ..c.clone() };
            self.length.to_bits() == other.length.to_bits() && self.diameter.to_bits() == other.diameter.to_bits() && bare(self) == bare(other)
        }
    }

    /// [`Cable::same`] for two lists of cables.
    pub fn same_list(a: &[Cable], b: &[Cable]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NumberScheme {
    /// 1, 2, 3 … in schematic order.
    #[default]
    Sequential,
    /// Page, column and counter: `3.4.1`.
    PageColumn,
    /// Named potentials (L1, +24V …) keep their name, other connections are counted.
    Potential,
    /// After the format of the numbering settings (`{page}.{column}.{n}` …).
    Format,
}

impl NumberScheme {
    pub const ALL: [NumberScheme; 4] = [NumberScheme::Sequential, NumberScheme::PageColumn, NumberScheme::Potential, NumberScheme::Format];

    pub const fn key(self) -> &'static str {
        match self {
            NumberScheme::Sequential => "sequential",
            NumberScheme::PageColumn => "page_column",
            NumberScheme::Potential => "potential",
            NumberScheme::Format => "format",
        }
    }

    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn title(self) -> &'static str {
        match self {
            NumberScheme::Sequential => tr("Sequential (1, 2, 3 …)"),
            NumberScheme::PageColumn => tr("Page / column (3.4.1)"),
            NumberScheme::Potential => tr("Potential name (L1, +24V, otherwise counted)"),
            NumberScheme::Format => tr("Format (placeholders)"),
        }
    }
}

/// What gets a wire number of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NumberPer {
    /// One number for all wires of a connection (its potential up to the next
    /// terminal), shared by the wires from device to device.
    #[default]
    Connection,
    /// Every wire between two device connection points its own number (pre-cut
    /// wires): a connection looped from A over B to C gets two.
    Wire,
}

impl NumberPer {
    pub const ALL: [NumberPer; 2] = [NumberPer::Connection, NumberPer::Wire];

    pub const fn key(self) -> &'static str {
        match self {
            NumberPer::Connection => "connection",
            NumberPer::Wire => "wire",
        }
    }

    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn title(self) -> &'static str {
        match self {
            NumberPer::Connection => tr("One number per connection (shared by its wires)"),
            NumberPer::Wire => tr("One number per wire (between two connection points)"),
        }
    }
}

/// Terminal strip data beyond the placed terminals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StripData {
    /// Terminal designations in strip order of an older file or clip: turned into the keys of
    /// the terminals on load ([`terminal_order::upgrade`]), so empty in a project read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// Terminal key -> jumper (bridge) number of an older file or clip: turned into
    /// [`StripData::links`] on load ([`jumper_links::upgrade`]), so empty in a project read.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub jumpers: BTreeMap<String, u32>,
    /// The jumpers: links between connection points of terminals of the strip; a jumper over n
    /// terminals is a chain of n-1 links (roadmap 2.21 PR 4).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<JumperLink>,
    /// Spare terminals (not in the schematic) at the end of the strip.
    #[serde(skip_serializing_if = "stored_default")]
    pub spares: u32,
    /// End brackets and end plates are not placed automatically.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub manual_accessories: bool,
    /// Terminal designation -> level of a multi-level terminal of an older file or clip (a
    /// terminal on level 2 or higher sat on the block of the terminal before it in strip
    /// order): turned into the levels and blocks of the terminals on load
    /// ([`terminal_blocks::upgrade`]), so empty in a project read.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, u8>,
    /// Jumper number -> kind of jumper (missing = plug-in jumper) of an older file or clip,
    /// which the upgrade puts on the links.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub jumper_kinds: BTreeMap<u32, JumperKind>,
    /// The PE terminals of the strip contact the mounting rail: they are connected with
    /// each other and with the PE terminals of the other such strips of the same board.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pe_rail: bool,
    /// Feed-through terminals for the wire numbers: the connections on both sides of a terminal
    /// of the strip carry one number (`wirenum::units`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub same_number: bool,
}

/// Rank of designation `label` in the manual order `order` of a strip or a plug: a listed
/// one at place i ranks 2i+1; one not listed ranks right after the listed designation of
/// its kind (the same text before the first digit: `PE`, `A3`; numbers are one kind) that
/// comes last by designation among those before it, so a new terminal or pin takes its
/// place among its neighbours by designation; right before the first listed one of its
/// kind when none of them comes before it, after the whole order when its kind is not
/// listed.
pub fn manual_rank(order: &[String], label: &str) -> usize {
    fn kind(l: &str) -> &str {
        l.find(|c: char| c.is_ascii_digit()).map_or(l, |i| &l[..i])
    }
    if let Some(i) = order.iter().position(|o| o == label) {
        return 2 * i + 1;
    }
    let own = kind(label);
    let same: Vec<(usize, &String)> = order.iter().enumerate().filter(|(_, o)| kind(o) == own).collect();
    let Some(&(first, _)) = same.first() else { return 2 * order.len() };
    same.into_iter().filter(|(_, o)| natural_cmp(o, label).is_lt()).max_by(|a, b| natural_cmp(a.1, b.1)).map_or(2 * first, |(j, _)| 2 * j + 2)
}

/// Sorts `items` in the manual order `order`: by the [`manual_rank`] of their designation,
/// worked out once per item, then by `then`.
pub fn sort_manually<T>(items: &mut Vec<T>, order: &[String], label: impl Fn(&T) -> &str, then: impl Fn(&T, &T) -> std::cmp::Ordering) {
    let mut ranked: Vec<(usize, T)> = items.drain(..).map(|t| (manual_rank(order, label(&t)), t)).collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| then(&a.1, &b.1)));
    items.extend(ranked.into_iter().map(|(_, t)| t));
}

/// Moves item `i` of `v` before item `before` (`None`: to the end), both indexes before the
/// move; whether the order changed.
pub fn move_in_list<T>(v: &mut Vec<T>, i: usize, before: Option<usize>) -> bool {
    let at = before.unwrap_or(v.len());
    if i >= v.len() || at == i || at == i + 1 {
        return false;
    }
    let item = v.remove(i);
    v.insert(if at > i { at - 1 } else { at }, item);
    true
}

/// Moves the item `item` names before the one `before` names (`None`: to the end), as
/// [`move_in_list`]; `position` finds an item or says why it is missing. Whether the
/// order changed.
pub fn move_before_by<T, Q, E>(v: &mut Vec<T>, item: Q, before: Option<Q>, position: impl Fn(&[T], Q) -> Result<usize, E>) -> Result<bool, E> {
    let i = position(v, item)?;
    let at = before.map(|b| position(v, b)).transpose()?;
    Ok(move_in_list(v, i, at))
}

/// Where the up and down buttons move item `i` of `items`: the item and the one to put it
/// before (`None`: the end); `None` when it cannot move that way.
pub fn list_step<T: Clone>(items: &[T], i: usize, up: bool) -> Option<(T, Option<T>)> {
    let item = items.get(i)?.clone();
    if up {
        Some((item, Some(items.get(i.checked_sub(1)?)?.clone())))
    } else {
        items.get(i + 1)?;
        Some((item, items.get(i + 2).cloned()))
    }
}

/// How the terminals of a jumper are bridged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum JumperKind {
    /// Plug-in (centre) jumper, cut to length (tech data `Jumper: …` of the terminal part).
    #[default]
    PlugIn,
    /// Saddle (screw) jumper (tech data `Saddle jumper: …`).
    Saddle,
    /// Wire jumper: a wire from terminal to terminal, any level, no jumper part.
    Wire,
    /// Busbar the terminals sit on (N or PE busbar of a distribution board): one level,
    /// PE terminals too, no jumper part. An interrupted busbar is two of them.
    Busbar,
}

impl JumperKind {
    pub const ALL: [JumperKind; 4] = [JumperKind::PlugIn, JumperKind::Saddle, JumperKind::Wire, JumperKind::Busbar];

    /// The name of the kind in the current language.
    pub fn title(self) -> &'static str {
        match self {
            JumperKind::PlugIn => tr("Plug-in jumper"),
            JumperKind::Saddle => tr("Saddle jumper"),
            JumperKind::Wire => tr("Wire jumper"),
            JumperKind::Busbar => tr("Busbar bridge"),
        }
    }

    /// The jumper kind of a PE terminal on the mounting rail in the terminal diagram: a
    /// code like [`JumperKind::code`], not translated.
    pub const RAIL: &'static str = "rail";

    /// Name in commands, files and the hidden columns of reports (not translated).
    pub const fn code(self) -> &'static str {
        match self {
            JumperKind::PlugIn => "plug_in",
            JumperKind::Saddle => "saddle",
            JumperKind::Wire => "wire",
            JumperKind::Busbar => "busbar",
        }
    }

    /// Alias of [`JumperKind::code`] for [`openecraft_base::enum_keys!`].
    pub const fn key(self) -> &'static str {
        self.code()
    }

    /// All jumper kind codes in [`JumperKind::ALL`] order, for parameter metadata.
    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn from_code(code: &str) -> Option<JumperKind> {
        JumperKind::ALL.into_iter().find(|k| k.code().eq_ignore_ascii_case(code.trim()))
    }
}

/// PLC card (I/O module) data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PlcCard {
    /// First byte of the card's inputs / outputs (I<start>.0, Q<start>.0).
    #[serde(skip_serializing_if = "stored_default")]
    pub start_byte: u32,
    /// First byte of the outputs when it differs from the inputs' (mixed modules).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_byte: Option<u32>,
    /// Hidden ID of the rack of its station the card is plugged into (0: none; roadmap 2.30 PR 3).
    #[serde(rename = "rack_id", skip_serializing_if = "is_zero")]
    pub rack: u64,
    /// The rack by its number, as older files, clips and cards without station hold it: put on
    /// the rack of that number of the card's station by [`Project::settle_racks`].
    #[serde(rename = "rack", skip_serializing_if = "String::is_empty")]
    pub rack_number: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub slot: String,
    #[serde(skip_serializing_if = "stored_default")]
    pub description: String,
    /// Hidden ID of the station of the hardware configuration the card is plugged into (0: none).
    #[serde(rename = "station_id", skip_serializing_if = "is_zero")]
    pub station: u64,
    /// The station by name, as older files, clips and macros hold it: resolved to `station`
    /// where a station has that name, otherwise kept and reported.
    #[serde(rename = "station", skip_serializing_if = "String::is_empty")]
    pub station_name: String,
    /// Device description (overrides the one from the parts).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// The address areas of the card (roadmap 2.30 PR 4); empty: derived from the start bytes and
    /// the description (`plc_hw::modules`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<plc_hw::AddressArea>,
}

impl PlcCard {
    /// First byte of the inputs (`input`) or outputs.
    pub fn start(&self, input: bool) -> u32 {
        if input { self.start_byte } else { self.output_byte.unwrap_or(self.start_byte) }
    }

    /// Moves the stored areas by as many bytes as the start bytes moved from those of `old`.
    pub fn follow_starts(&mut self, old: &PlcCard) {
        for input in [true, false] {
            let delta = i64::from(self.start(input)) - i64::from(old.start(input));
            for a in self.areas.iter_mut().filter(|a| a.input() == input) {
                a.start = (i64::from(a.start) + delta).clamp(0, u32::MAX.into()) as u32;
            }
        }
    }

    /// Sets the areas and the start bytes to their first input and output area.
    pub fn set_areas(&mut self, areas: Vec<plc_hw::AddressArea>) {
        let first = |input: bool| areas.iter().filter(|a| a.input() == input).map(|a| a.start).min();
        match (first(true), first(false)) {
            (Some(i), o) => (self.start_byte, self.output_byte) = (i, o.filter(|o| *o != i)),
            (None, Some(o)) => (self.start_byte, self.output_byte) = (o, None),
            (None, None) => {}
        }
        self.areas = areas;
    }
}

/// When a cross reference shows the structure of the page it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum XrefStructure {
    /// Only if it differs from the page the reference is on.
    #[default]
    Different,
    Always,
    Never,
}

/// How a cross reference names the page it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum XrefPage {
    /// The full page name (`/1.4.19.4`).
    #[default]
    Full,
    /// Only the number within the section if the target is in the section of the
    /// page the reference is on (`/19.4`), else the full name.
    LocalInSection,
}

/// Which counterparts an interruption point refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum InterruptionMode {
    /// Every other point of the same name.
    #[default]
    All,
    /// The first point (in schematic order) is the source: it refers to all others,
    /// the others to it.
    Star,
    /// In schematic order, the 1st and 2nd, 3rd and 4th … refer to each other.
    Pairs,
    /// From page to page: an outgoing point (arrow to the right or down, or the property
    /// `function.interruption_direction` `Outgoing`) refers to the incoming points of the
    /// next page with the name, an incoming point to the outgoing points of the previous
    /// one (`+24V` running over many pages).
    Chain,
}

/// How cross references are shown: `/3.4`, `/3.4.B`, `=A1/3.4` …
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrossRefs {
    /// In front of the page name (default `/`).
    pub prefix: String,
    /// Between page and column (default `.`).
    pub separator: String,
    /// The row follows the column (`/3.4.B`, or `/3.4B` with an empty `row_separator`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub row: bool,
    /// Between column and row when [`Self::row`] is set; `None` reuses [`Self::separator`] (`/3.4.B`),
    /// `Some("")` joins them directly (`/3.4B`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_separator: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub structure: XrefStructure,
    #[serde(skip_serializing_if = "is_zero")]
    pub page: XrefPage,
    #[serde(skip_serializing_if = "is_zero")]
    pub interruptions: InterruptionMode,
    /// Text of the cross references of interruption points, with placeholders
    /// (`{ref}`, `{device}:{pin}`, see [`crate::references::interruption_text`]);
    /// a point may have its own ([`crate::references::TEXT_PROPERTY`]).
    #[serde(skip_serializing_if = "is_default_interruption_text")]
    pub interruption_text: String,
    /// Coils draw no contact image.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_contact_image: bool,
    /// Main functions without a contact image of their own (motor protection switches,
    /// circuit breakers …) draw one too, listing their auxiliary contacts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub contact_image_devices: bool,
    /// Where contact images are drawn unless a symbol has its own place.
    #[serde(skip_serializing_if = "is_zero")]
    pub contact_image_place: ContactImagePlace,
    /// How contact images are drawn: rows of contacts or a cross of references.
    #[serde(skip_serializing_if = "is_zero")]
    pub contact_image_form: ContactImageForm,
    /// A function lists only the first cross reference to the functions of each
    /// representation type (the first main function, device box), not all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_only: bool,
}

impl Default for CrossRefs {
    fn default() -> Self {
        CrossRefs {
            prefix: "/".into(),
            separator: ".".into(),
            row: false,
            row_separator: None,
            structure: XrefStructure::Different,
            page: XrefPage::Full,
            interruptions: InterruptionMode::All,
            interruption_text: DEFAULT_INTERRUPTION_TEXT.into(),
            hide_contact_image: false,
            contact_image_devices: false,
            contact_image_place: ContactImagePlace::Symbol,
            contact_image_form: ContactImageForm::Mirror,
            first_only: false,
        }
    }
}

/// Where the contact image of a coil or another main function is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContactImagePlace {
    /// Below the symbol, right of its connection points.
    #[default]
    Symbol,
    /// At the bottom of the page, above the title block, in the column of the symbol.
    PageBottom,
}

impl ContactImagePlace {
    pub const ALL: [ContactImagePlace; 2] = [ContactImagePlace::Symbol, ContactImagePlace::PageBottom];

    /// Name in the command line and MCP.
    pub const fn code(self) -> &'static str {
        match self {
            ContactImagePlace::Symbol => "symbol",
            ContactImagePlace::PageBottom => "bottom",
        }
    }

    pub const fn key(self) -> &'static str {
        self.code()
    }

    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn from_code(code: &str) -> Option<ContactImagePlace> {
        Self::ALL.into_iter().find(|p| p.code().eq_ignore_ascii_case(code.trim()))
    }
}

/// How the contact image of a coil or another main function is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContactImageForm {
    /// A row per contact: a small contact symbol with its connection point designations
    /// and its cross reference.
    #[default]
    Mirror,
    /// A cross: the cross references below a normally open and a normally closed contact
    /// (and the main contacts, if there are any), without connection points.
    Cross,
}

impl ContactImageForm {
    pub const ALL: [ContactImageForm; 2] = [ContactImageForm::Mirror, ContactImageForm::Cross];

    /// Name in the command line and MCP.
    pub const fn code(self) -> &'static str {
        match self {
            ContactImageForm::Mirror => "mirror",
            ContactImageForm::Cross => "cross",
        }
    }

    pub const fn key(self) -> &'static str {
        self.code()
    }

    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn from_code(code: &str) -> Option<ContactImageForm> {
        Self::ALL.into_iter().find(|f| f.code().eq_ignore_ascii_case(code.trim()))
    }
}

/// The cross reference text of interruption points unless the project sets another.
pub const DEFAULT_INTERRUPTION_TEXT: &str = "{ref}";

fn is_default_interruption_text(text: &String) -> bool {
    text == DEFAULT_INTERRUPTION_TEXT
}

impl CrossRefs {
    pub fn is_default(&self) -> bool {
        *self == CrossRefs::default()
    }

    /// Separator placed between column and row when [`Self::row`] is set: [`Self::row_separator`]
    /// if chosen, else [`Self::separator`].
    pub fn effective_row_separator(&self) -> &str {
        self.row_separator.as_deref().unwrap_or(&self.separator)
    }
}

/// How a wire passes over another one it does not connect to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum JumpStyle {
    /// Plain crossing: only the dots tell connections.
    #[default]
    None,
    /// A semicircle over the other wire.
    Arc,
    /// A square bridge over the other wire.
    Bridge,
    /// The wire is broken off on both sides of the other wire.
    Gap,
}

/// Which wire of a crossing jumps over the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum JumpWire {
    #[default]
    Vertical,
    Horizontal,
}

/// Mark of a T-connection of wires (three wires meeting; four or more always get a
/// dot, so that they differ from a crossing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TeeStyle {
    #[default]
    Dot,
    LargeDot,
    /// A plain T without a mark.
    None,
}

/// How wires cross and connect on the pages, and whether moving rearranges them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WireSettings {
    #[serde(skip_serializing_if = "is_zero")]
    pub jump: JumpStyle,
    #[serde(skip_serializing_if = "is_zero")]
    pub jump_wire: JumpWire,
    #[serde(skip_serializing_if = "is_zero")]
    pub tee: TeeStyle,
    /// A moved item's connections are routed anew (shortest way with the fewest bends
    /// and crossings) instead of stretching the wires.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reroute: bool,
    /// Moving a device leaves its lines where they are and lists a warning per line
    /// to review ([`crate::checks`]) instead of reconnecting them with corners.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub warn_moved: bool,
    /// Which end of a connection is its source where neither an exchange, a preset on a
    /// connection point nor the drawing (directed T-junctions, drawn wire targets, cable
    /// sources) decides: the drawing overrides it (`netlist::ends`).
    #[serde(skip_serializing_if = "is_zero")]
    pub source_by: SourceBy,
}

/// How the source of a connection is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SourceBy {
    /// The end placed first (page, then left to right, top to bottom), as the
    /// connections are chained.
    #[default]
    Placement,
    /// The end whose device tag (with its structure identifiers) comes first.
    TagOrder,
}

/// The end of a connection a connection point presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionEnd {
    Source,
    Target,
}

impl WireSettings {
    pub fn is_default(&self) -> bool {
        *self == WireSettings::default()
    }
}

/// Keys of the wire settings (command line, MCP).
macro_rules! keyed {
    ($t:ident { $($v:ident => $k:literal),* $(,)? }) => {
        impl $t {
            pub const ALL: &'static [$t] = &[$($t::$v),*];

            pub fn key(self) -> &'static str {
                match self { $($t::$v => $k),* }
            }

            pub fn from_key(key: &str) -> Option<$t> {
                $t::ALL.iter().copied().find(|v| v.key() == key.trim().to_ascii_lowercase())
            }
        }
    };
}

keyed!(JumpStyle { None => "none", Arc => "arc", Bridge => "bridge", Gap => "gap" });
keyed!(JumpWire { Vertical => "vertical", Horizontal => "horizontal" });
keyed!(TeeStyle { Dot => "dot", LargeDot => "large_dot", None => "none" });
keyed!(SourceBy { Placement => "placement", TagOrder => "tag_order" });
keyed!(ConnectionEnd { Source => "source", Target => "target" });

/// Settings of the automatic wire numbering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WireNumbering {
    pub scheme: NumberScheme,
    /// Number every connection or every wire of it.
    #[serde(skip_serializing_if = "is_zero")]
    pub per: NumberPer,
    /// Put in front of counted numbers, e.g. "W".
    pub prefix: String,
    pub start: u32,
    /// Format of the scheme `Format`: `{n}` counter (counted per value of the rest of
    /// the format), `{page}`, `{column}`, `{row}`, `{potential}` (name of a named
    /// potential), `{kind}` (L, N, PE … of its definition), `{color}`,
    /// `{cross_section}`. Without `{n}`, connections with the same text share it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub format: String,
    /// Minimum digits of the counter (leading zeros).
    #[serde(skip_serializing_if = "is_zero")]
    pub digits: u8,
    /// Counting step.
    #[serde(skip_serializing_if = "is_one", default = "one")]
    pub step: u32,
    /// Connections of potentials of these kinds get no number (e.g. PE).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skip_kinds: Vec<potentials::PotentialKind>,
}

fn one() -> u32 {
    1
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

impl Default for WireNumbering {
    fn default() -> Self {
        WireNumbering { scheme: NumberScheme::Sequential, per: NumberPer::Connection, prefix: String::new(), start: 1, format: String::new(), digits: 0, step: 1, skip_kinds: Vec::new() }
    }
}

/// Vertical anchor of a text at its position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum VAnchor {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextItem {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub pos: P,
    /// Placeholders such as `{page}` or `{prop:Name}` are filled in when the text is
    /// drawn (special texts, see `forms::fill`).
    #[serde(skip_serializing_if = "stored_default")]
    pub text: String,
    #[serde(skip_serializing_if = "is_text_size")]
    pub size: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Rotation in degrees, counter-clockwise (90: reads from bottom to top).
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Horizontal alignment of the lines at `pos`.
    #[serde(skip_serializing_if = "is_left", default = "default_anchor")]
    pub align: crate::symbols::Anchor,
    /// Which line `pos` is on: the first, the middle of the block or the last.
    #[serde(skip_serializing_if = "is_zero")]
    pub valign: VAnchor,
    /// Lines are wrapped at this width in mm; 0 = no wrapping.
    #[serde(skip_serializing_if = "is_zero")]
    pub width: f32,
    /// Width of the letters to their usual width (0.8: narrow lettering); see
    /// [`TextItem::factor`].
    #[serde(skip_serializing_if = "is_unit", default = "unit")]
    pub width_factor: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    /// Border around the text.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub frame: bool,
    /// Opaque background in the paper colour (covers what is behind the text).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub background: bool,
    /// Hyperlink (URL) opened from the text.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// Path function text: the function text of the functions in its column that
    /// have none of their own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub path_function: bool,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

impl Default for TextItem {
    fn default() -> Self {
        TextItem {
            id: 0,
            pos: P::default(),
            text: String::new(),
            size: 3.0,
            layer: String::new(),
            color: None,
            angle: 0.0,
            align: crate::symbols::Anchor::Left,
            valign: VAnchor::Top,
            width: 0.0,
            width_factor: 1.0,
            bold: false,
            italic: false,
            underline: false,
            frame: false,
            background: false,
            link: String::new(),
            path_function: false,
            extra: Default::default(),
        }
    }
}

impl TextItem {
    /// The width factor of its letters, 1 when it is not one a text can have (see
    /// [`WIDTH_FACTOR`]).
    pub fn factor(&self) -> f32 {
        width_factor(self.width_factor)
    }
}

/// The width factors a text can have.
pub const WIDTH_FACTOR: std::ops::RangeInclusive<f32> = 0.1..=10.0;

/// The width factor `f` of letters, 1 when it is not one a text can have.
pub fn width_factor(f: f32) -> f32 {
    Some(f).filter(|f| WIDTH_FACTOR.contains(f)).unwrap_or(1.0)
}

fn is_unit(v: &f32) -> bool {
    *v == 1.0
}

thread_local! {
    /// Writing the split files ([`split_form`]): values at their default are left out.
    static SPLIT_FORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Writing the engineering file of a page ([`graphics_apart`]).
    static GRAPHICS_APART: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `work` with the graphics of a page left out of it (`storage::graphics`): a page is
/// written as its engineering file without a copy.
pub fn graphics_apart<R>(work: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            GRAPHICS_APART.with(|f| f.set(self.0));
        }
    }
    let _restore = Restore(GRAPHICS_APART.with(|f| f.replace(true)));
    work()
}

fn apart() -> bool {
    GRAPHICS_APART.with(|f| f.get())
}

/// `skip_serializing_if` of the graphics of a page: left out of its engineering file.
fn graphics_left_out<T>(list: &[T]) -> bool {
    apart() || (stored_default(&()) && list.is_empty())
}

fn graphics_without<T>(list: &[T]) -> bool {
    apart() || list.is_empty()
}

fn document_left_out(doc: &Option<document::Document>) -> bool {
    apart() || doc.is_none()
}

/// Runs `work` with the values at their default left out, as the split files write them
/// (plan 3.25). The project file (`.oec`) and the exchange form of plugins and tools
/// keep them; baselines in the split files leave them out too.
pub fn split_form<R>(work: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SPLIT_FORM.with(|f| f.set(self.0));
        }
    }
    let _restore = Restore(SPLIT_FORM.with(|f| f.replace(true)));
    work()
}

/// `skip_serializing_if` of a value at its default that the split files leave out
/// ([`split_form`]).
pub fn stored_default<T: Default + PartialEq>(v: &T) -> bool {
    SPLIT_FORM.with(|f| f.get()) && *v == T::default()
}

/// [`stored_default`] of a scale of 1.
fn is_stored_unit(v: &f32) -> bool {
    stored_default(&()) && *v == 1.0
}

/// [`stored_default`] of the size of a new text ([`TextItem::default`]).
fn is_text_size(v: &f32) -> bool {
    stored_default(&()) && *v == TextItem::default().size
}

/// [`stored_default`] of the offset of a new dimension ([`Dimension::default`]).
fn is_dimension_offset(v: &f32) -> bool {
    stored_default(&()) && *v == Dimension::default().offset
}

/// [`stored_default`] of the kind of a page read without one ([`Page::default`]).
fn is_schematic(kind: &PageKind) -> bool {
    stored_default(&()) && *kind == PageKind::Schematic
}

fn unit() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShapeKind {
    #[default]
    Line,
    Rect,
    /// Centre `a`, a point of the circle `b`.
    Circle,
    /// Inside the rectangle `a` – `b`.
    Ellipse,
    /// Centre `a`, start point `b`, `sweep` degrees counter-clockwise.
    Arc,
    /// Open line through `pts` (a curve with [`Shape::spline`]).
    Polyline,
    /// Closed area through `pts` (a curve with [`Shape::spline`]).
    Polygon,
    /// A kind of a later version, by its name: read, drawn as the line through `pts`
    /// and written back unchanged, so a save here keeps it.
    Other(&'static str),
}

impl ShapeKind {
    /// The kinds this version knows, by the names they are stored with.
    const KNOWN: [ShapeKind; 7] = [ShapeKind::Line, ShapeKind::Rect, ShapeKind::Circle, ShapeKind::Ellipse, ShapeKind::Arc, ShapeKind::Polyline, ShapeKind::Polygon];

    /// The name the kind is stored with.
    pub fn name(self) -> &'static str {
        match self {
            ShapeKind::Line => "Line",
            ShapeKind::Rect => "Rect",
            ShapeKind::Circle => "Circle",
            ShapeKind::Ellipse => "Ellipse",
            ShapeKind::Arc => "Arc",
            ShapeKind::Polyline => "Polyline",
            ShapeKind::Polygon => "Polygon",
            ShapeKind::Other(name) => name,
        }
    }

    /// The kind stored as `name`; [`ShapeKind::Other`] for a name this version does not
    /// know. Such names are kept for the life of the program, once each.
    pub fn named(name: &str) -> ShapeKind {
        if let Some(k) = Self::KNOWN.into_iter().find(|k| k.name() == name) {
            return k;
        }
        ShapeKind::Other(kept_name(name))
    }
}

/// `name` kept for the life of the program, once each: the names of kinds of a later
/// version ([`ShapeKind::Other`], [`LineEnd::Other`]).
fn kept_name(name: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = kept.iter().find(|n| **n == name) {
        return n;
    }
    let n: &'static str = Box::leak(name.into());
    kept.push(n);
    n
}

impl Serialize for ShapeKind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for ShapeKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = std::borrow::Cow::<'de, str>::deserialize(d)?;
        Ok(ShapeKind::named(&name))
    }
}

/// What the start or the end of an open shape (line, arc, polyline, open spline) ends
/// in: nothing or an arrow head (`graphics::arrows`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineEnd {
    #[default]
    None,
    /// Two strokes from the tip.
    Open,
    /// A triangle drawn as its outline; the line stops at its base.
    Closed,
    /// A filled triangle; the line stops at its base.
    Filled,
    /// An end of a later version, by its name: read, drawn as none and written back
    /// unchanged, so a save here keeps it.
    Other(&'static str),
}

impl LineEnd {
    /// The ends this version knows, by the names they are stored with.
    pub const KNOWN: [LineEnd; 4] = [LineEnd::None, LineEnd::Open, LineEnd::Closed, LineEnd::Filled];

    /// The name the end is stored with and given on the command line.
    pub fn name(self) -> &'static str {
        match self {
            LineEnd::None => "none",
            LineEnd::Open => "open",
            LineEnd::Closed => "closed",
            LineEnd::Filled => "filled",
            LineEnd::Other(name) => name,
        }
    }

    /// The end stored as `name`; [`LineEnd::Other`] for a name this version does not know.
    pub fn named(name: &str) -> LineEnd {
        Self::KNOWN.into_iter().find(|k| k.name() == name).unwrap_or_else(|| LineEnd::Other(kept_name(name)))
    }

    pub fn is_none(&self) -> bool {
        *self == LineEnd::None
    }
}

impl Serialize for LineEnd {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for LineEnd {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = std::borrow::Cow::<'de, str>::deserialize(d)?;
        Ok(LineEnd::named(&name))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shape {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub kind: ShapeKind,
    #[serde(skip_serializing_if = "stored_default")]
    pub a: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub b: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub dashed: bool,
    /// An entry of the line-type table (`graphics::find_line_type`) that replaces `dashed`
    /// and the line type of the layer; `dashed` then holds whether older versions draw
    /// it dashed. Empty = `dashed`, otherwise the line type of the layer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line_type: String,
    /// Length in mm of one pattern of the line type; 0 = the length of the line type.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pattern_length: f32,
    /// Corner points of polylines and polygons.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pts: Vec<P>,
    /// Arc angle in degrees.
    #[serde(skip_serializing_if = "is_zero")]
    pub sweep: f32,
    /// Arcs: closed by the two radii into a sector (pie of a circle). Stored beside
    /// the kind `Arc`: versions before this field show a sector as its arc and turn it
    /// into an arc for good when they save.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pie: bool,
    /// Polylines and polygons: the smooth curve through `pts` ([`crate::geom::catmull_rom`])
    /// instead of straight lines, a spline. Stored beside the kind `Polyline` or
    /// `Polygon`: versions before this field show a spline as the straight lines through
    /// its points.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spline: bool,
    /// Open shapes: the arrow head at the first point of the outline (the start of a
    /// line, an arc or a polyline); closed shapes draw none.
    #[serde(default, skip_serializing_if = "LineEnd::is_none")]
    pub start_arrow: LineEnd,
    /// Open shapes: the arrow head at the last point of the outline.
    #[serde(default, skip_serializing_if = "LineEnd::is_none")]
    pub end_arrow: LineEnd,
    /// Rectangles and ellipses: turned about the middle of `a` – `b` by this many
    /// degrees, counter-clockwise. Other shapes turn their points.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Line width in mm; 0 = the normal symbol line.
    #[serde(skip_serializing_if = "is_zero")]
    pub width: f32,
    /// Line (and fill) colour; none = the normal line colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Closed shapes are filled.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fill: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// Fields this version does not know, kept as they were read ([`extra::Extra`]).
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DimKind {
    /// Parallel to the measured points.
    #[default]
    Aligned,
    Horizontal,
    Vertical,
}

/// A dimension between the points `a` and `b`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dimension {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub kind: DimKind,
    #[serde(skip_serializing_if = "stored_default")]
    pub a: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub b: P,
    /// Distance of the dimension line from the measured points (along the normal
    /// of the measuring direction).
    #[serde(skip_serializing_if = "is_dimension_offset")]
    pub offset: f32,
    /// Shown instead of the measured value when not empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Real length per millimetre on the page (drawing scale).
    #[serde(skip_serializing_if = "is_stored_unit")]
    pub scale: f32,
    #[serde(skip_serializing_if = "stored_default")]
    pub decimals: u8,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
}

impl Default for Dimension {
    fn default() -> Self {
        Dimension {
            id: 0,
            kind: DimKind::Aligned,
            a: P::default(),
            b: P::default(),
            offset: 8.0,
            text: String::new(),
            scale: 1.0,
            decimals: 0,
            unit: String::new(),
            layer: String::new(),
        }
    }
}

/// A bitmap (PNG, JPEG) shown in the rectangle `a` – `b`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ImageItem {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub a: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub b: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub file: document::Document,
    /// Pixel size of the bitmap (keeps the aspect ratio when resized).
    #[serde(skip_serializing_if = "stored_default")]
    pub px: [u32; 2],
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// Turned about the middle of `a` – `b` by this many degrees, counter-clockwise.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
}

/// The connections a definition point applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PointTargets {
    /// The connection of its line.
    #[default]
    This,
    /// Every connection of the bundle its line belongs to (not acted on yet).
    Bundle,
}

/// Connection definition point on a wire. It is bound to its line (`line`, `t`); `pos`
/// is kept beside them, so that a build that does not know the binding draws the point
/// and the next open binds it again by its place ([`Page::bind_points`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConnDef {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub pos: P,
    /// The wire it sits on, 0 when it is on none (or names a pre-planned connection, `from` / `to`).
    #[serde(skip_serializing_if = "is_zero")]
    pub line: u64,
    /// Where on `line`: the share of its drawn length from its end `a`, 0 to 1.
    #[serde(skip_serializing_if = "is_zero")]
    pub t: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub targets: PointTargets,
    /// The source end of the connection of a point on no line (pre-planned, `line` 0,
    /// [`ConnDef::planned`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<connection::PinKey>,
    /// The target end of that connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<connection::PinKey>,
    /// The number is set by hand: automatic numbering keeps it.
    #[serde(skip_serializing_if = "is_zero")]
    pub fixed: bool,
    /// Placed for the number of its connection (numbering, a number typed for the
    /// connection), not by hand: drawn only as the number of its wire, never selected,
    /// and it goes with its wire ([`ConnDef::fixes_number`]).
    #[serde(skip_serializing_if = "is_zero")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cross_section: String,
    /// Connection class the wires of the connection take.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// Cable and core of the wire it sits on.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cable: String,
    /// The cable of `cable` by id, in memory only (set the text with [`ConnDef::set_cable`]).
    #[serde(skip)]
    pub cable_ref: device_ref::CableRef,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub core: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// Direction the stem of a directed T-junction points to (the bar lies across it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum TeeDir {
    Left,
    Right,
    Up,
    #[default]
    Down,
}

impl TeeDir {
    pub const ALL: [TeeDir; 4] = [TeeDir::Left, TeeDir::Right, TeeDir::Up, TeeDir::Down];

    /// Unit vector of the direction (y downwards).
    pub fn vector(self) -> P {
        match self {
            TeeDir::Left => p(-1.0, 0.0),
            TeeDir::Right => p(1.0, 0.0),
            TeeDir::Up => p(0.0, -1.0),
            TeeDir::Down => p(0.0, 1.0),
        }
    }

    pub fn opposite(self) -> TeeDir {
        match self {
            TeeDir::Left => TeeDir::Right,
            TeeDir::Right => TeeDir::Left,
            TeeDir::Up => TeeDir::Down,
            TeeDir::Down => TeeDir::Up,
        }
    }

    /// Turned by 90° clockwise.
    pub fn turned(self) -> TeeDir {
        match self {
            TeeDir::Left => TeeDir::Up,
            TeeDir::Up => TeeDir::Right,
            TeeDir::Right => TeeDir::Down,
            TeeDir::Down => TeeDir::Left,
        }
    }

    /// Directions of the two arms of the bar across a stem in this direction: the
    /// first arm is the left or upper one.
    pub fn arms(self) -> [TeeDir; 2] {
        match self {
            TeeDir::Up | TeeDir::Down => [TeeDir::Left, TeeDir::Right],
            TeeDir::Left | TeeDir::Right => [TeeDir::Up, TeeDir::Down],
        }
    }

    /// Name in commands and files: `left`, `right`, `up`, `down`.
    pub fn name(self) -> &'static str {
        match self {
            TeeDir::Left => "left",
            TeeDir::Right => "right",
            TeeDir::Up => "up",
            TeeDir::Down => "down",
        }
    }

    pub fn parse(name: &str) -> Option<TeeDir> {
        TeeDir::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// Kind of a connection symbol ([`Junction`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum JunctionKind {
    /// Three wires: a directed T-junction with target tracing.
    #[default]
    Tee,
    /// Two wires at a right angle: a corner that automatic connections wire into.
    Corner,
    /// Four wires: two T-junctions joined, the straight line through it is the first
    /// target of both its ends, the arms across it their second targets.
    Crossing,
    /// Four wires: a star from the side the connection comes from to the three others,
    /// the opposite side first, then the left / upper, then the right / lower.
    Bridge,
}

/// Connection symbol: a directed T-junction (target tracing) or a corner.
///
/// A T-junction at a point where three wires meet says which of the three devices
/// the two physical wires start from and the order of their targets. Its three ports
/// are the stem (in `dir`) and the two arms of the bar across it; `variant` picks the
/// source port and the order of the two targets (`netlist::junctions`). The semantics
/// stay when it is drawn as a dot.
///
/// A corner has two arms at a right angle: `dir` is its vertical arm (up or down),
/// `variant` 1 puts the horizontal one to the left, 2 to the right.
///
/// A crossing has four arms and connects the wires passing through it: `dir` (up or
/// left) is the straight line through it, `variant` 1 wires the first end of that
/// line (`dir`) to the right / lower arm and the other end to the left / upper one,
/// `variant` 2 the other way round. A bridge has four arms as well: `dir` is the side
/// the connection comes from, wired to the three others.
///
/// Automatic connections draw wires to connection points facing the free arms of
/// every kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Junction {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub pos: P,
    #[serde(skip_serializing_if = "is_zero")]
    pub kind: JunctionKind,
    #[serde(skip_serializing_if = "stored_default")]
    pub dir: TeeDir,
    /// T-junction: 1: from the first arm straight to the second arm, then to the stem;
    /// 2: from the second arm straight to the first arm, then to the stem;
    /// 3: from the stem to the first arm, then to the second arm;
    /// 4: from the stem to the second arm, then to the first arm.
    /// The first arm is the left or upper one. Corner: 1 left, 2 right.
    #[serde(skip_serializing_if = "stored_default")]
    pub variant: u8,
    /// Drawn as a connection dot instead of the directional symbol.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dot: bool,
}

impl Junction {
    /// The usual symbol of a kind at `pos`: a T-junction with its stem down and the
    /// source there, a corner down / right, a crossing with a vertical line, a bridge
    /// fed from above.
    pub fn new(kind: JunctionKind, pos: P) -> Junction {
        let (dir, variant) = match kind {
            JunctionKind::Tee => (TeeDir::Down, 3),
            JunctionKind::Corner => (TeeDir::Down, 2),
            JunctionKind::Crossing => (TeeDir::Up, 2),
            JunctionKind::Bridge => (TeeDir::Up, 1),
        };
        Junction { id: 0, pos, kind, dir, variant, dot: false }
    }

    /// A corner with the given vertical and horizontal arm.
    pub fn corner(pos: P, vertical: TeeDir, horizontal: TeeDir) -> Junction {
        let mut j = Junction { pos, kind: JunctionKind::Corner, ..Default::default() };
        j.set_corner_arms(vertical, horizontal);
        j
    }

    pub fn is_corner(&self) -> bool {
        self.kind == JunctionKind::Corner
    }

    /// Connects the wires that pass through its point (crossings and bridges).
    pub fn connects(&self) -> bool {
        matches!(self.kind, JunctionKind::Crossing | JunctionKind::Bridge)
    }

    /// The straight line of a crossing: `Up` (vertical) or `Left` (horizontal).
    pub fn line(&self) -> TeeDir {
        match self.dir {
            TeeDir::Up | TeeDir::Down => TeeDir::Up,
            TeeDir::Left | TeeDir::Right => TeeDir::Left,
        }
    }

    /// The directions its wires leave in: a T-junction's stem and two arms, a
    /// corner's vertical and horizontal arm, all four of a crossing and a bridge.
    pub fn arms(&self) -> Vec<TeeDir> {
        match self.kind {
            JunctionKind::Tee => vec![self.dir, self.dir.arms()[0], self.dir.arms()[1]],
            JunctionKind::Corner => {
                let vertical = if matches!(self.dir, TeeDir::Up | TeeDir::Down) { self.dir } else { TeeDir::Down };
                vec![vertical, if self.variant == 1 { TeeDir::Left } else { TeeDir::Right }]
            }
            JunctionKind::Crossing | JunctionKind::Bridge => TeeDir::ALL.to_vec(),
        }
    }

    /// The wires through the symbol as pairs of arms, in the order of their targets.
    pub fn links(&self) -> Vec<(TeeDir, TeeDir)> {
        match self.kind {
            JunctionKind::Tee => {
                let [a, b] = self.dir.arms();
                match self.variant {
                    1 => vec![(a, b), (a, self.dir)],
                    2 => vec![(b, a), (b, self.dir)],
                    4 => vec![(self.dir, b), (self.dir, a)],
                    _ => vec![(self.dir, a), (self.dir, b)],
                }
            }
            JunctionKind::Corner => {
                let arms = self.arms();
                vec![(arms[0], arms[1])]
            }
            JunctionKind::Crossing => {
                let line = self.line();
                let [s1, s2] = line.arms();
                if self.variant == 1 {
                    vec![(line, line.opposite()), (line, s2), (line.opposite(), s1)]
                } else {
                    vec![(line, line.opposite()), (line, s1), (line.opposite(), s2)]
                }
            }
            JunctionKind::Bridge => {
                let [a, b] = self.dir.arms();
                vec![(self.dir, self.dir.opposite()), (self.dir, a), (self.dir, b)]
            }
        }
    }

    fn set_corner_arms(&mut self, vertical: TeeDir, horizontal: TeeDir) {
        self.dir = if matches!(vertical, TeeDir::Up | TeeDir::Down) { vertical } else { TeeDir::Down };
        self.variant = if horizontal == TeeDir::Left { 1 } else { 2 };
    }

    /// The ports keep their wires when the directions change by `map`: the stem
    /// follows, and the arms of a T-junction swap when the first one is no longer the
    /// left or upper.
    fn remap(&mut self, map: impl Fn(TeeDir) -> TeeDir) {
        match self.kind {
            JunctionKind::Corner => {
                let arms: Vec<TeeDir> = self.arms().into_iter().map(map).collect();
                let vertical = arms.iter().copied().find(|d| matches!(d, TeeDir::Up | TeeDir::Down)).unwrap_or(TeeDir::Down);
                let horizontal = arms.iter().copied().find(|d| matches!(d, TeeDir::Left | TeeDir::Right)).unwrap_or(TeeDir::Right);
                self.set_corner_arms(vertical, horizontal);
                return;
            }
            JunctionKind::Bridge => {
                self.dir = map(self.dir);
                return;
            }
            JunctionKind::Crossing => {
                // The line and the end of it wired to the left / upper arm.
                let links: Vec<(TeeDir, TeeDir)> = self.links().into_iter().map(|(a, b)| (map(a), map(b))).collect();
                let line = links[0].0;
                self.dir = if matches!(line, TeeDir::Up | TeeDir::Down) { TeeDir::Up } else { TeeDir::Left };
                let first_side = self.dir.arms()[0];
                let to_first = links[1..].iter().find(|(_, s)| *s == first_side).map(|(end, _)| *end);
                self.variant = if to_first == Some(self.dir) { 2 } else { 1 };
                return;
            }
            JunctionKind::Tee => {}
        }
        let first = map(self.dir.arms()[0]);
        self.dir = map(self.dir);
        if self.dir.arms()[0] != first {
            self.variant = match self.variant {
                1 => 2,
                2 => 1,
                3 => 4,
                4 => 3,
                v => v,
            };
        }
    }

    /// Turned by 90° clockwise with its wires: the same devices stay source and targets.
    pub fn turn(&mut self) {
        self.remap(TeeDir::turned);
    }

    /// Mirrored at a vertical axis with its wires.
    pub fn mirror(&mut self) {
        self.remap(|d| match d {
            TeeDir::Left | TeeDir::Right => d.opposite(),
            d => d,
        });
    }
}

/// Cable definition line from `a` to `b`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CableDef {
    pub id: u64,
    #[serde(skip_serializing_if = "stored_default")]
    pub a: P,
    #[serde(skip_serializing_if = "stored_default")]
    pub b: P,
    /// Complete tag of the cable.
    #[serde(skip_serializing_if = "stored_default")]
    pub cable: String,
    /// The cable of `cable` by id, in memory only (set the text with [`CableDef::set_cable`]).
    #[serde(skip)]
    pub cable_ref: device_ref::CableRef,
    /// Draw a shield (ellipse around the crossing).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shield: bool,
}

impl ConnDef {
    /// Sets the cable tag (see [`Wire::set_cable`]).
    pub fn set_cable(&mut self, tag: impl Into<String>) {
        self.cable = tag.into();
        self.cable_ref = Default::default();
    }

    /// Binds the point to the wire of `wires` under its place: its own line while it lies
    /// on it, else the first wire there. A point on no wire keeps its line (an orphan); a
    /// wire of no length holds none.
    pub fn bind(&mut self, wires: &[Wire]) {
        if self.planned().is_some() {
            return;
        }
        let own = wires.iter().find(|w| w.id == self.line && self.lies_on(w));
        if let Some(w) = own.or_else(|| wires.iter().find(|w| self.lies_on(w))) {
            self.line = w.id;
            self.t = w.share_at(self.pos);
        }
    }

    /// The connection of a pre-planned point (on no line): its source and target ends.
    pub fn planned(&self) -> Option<(connection::PinKey, connection::PinKey)> {
        self.from.zip(self.to).filter(|_| self.line == 0)
    }

    /// Whether it lies on `w`.
    pub fn lies_on(&self, w: &Wire) -> bool {
        !w.a.same(w.b) && w.distance_to(self.pos) < ON_WIRE
    }

    /// Whether the builds of the file formats before [`NEWEST_FORMAT`] would read it wrongly: one
    /// placed for a number, or one with the ends of a pre-planned connection.
    pub fn newest_format(&self) -> bool {
        self.hidden || self.from.is_some() || self.to.is_some()
    }

    /// Whether it gives a number set by hand, which automatic numbering keeps: a point
    /// placed by hand always does, one placed for the number when `fixed`.
    pub fn fixes_number(&self) -> bool {
        !self.number.is_empty() && (self.fixed || !self.hidden)
    }
}

/// Brings the binding of `points` up to date with `wires`: a point on its line gets its share
/// there, one that is not (written by an older build, moved, its wire changed or gone) is bound
/// by its place ([`ConnDef::bind`]). One placed for a number ([`ConnDef::hidden`]) goes back onto its
/// line at its share, and goes when that is gone and no wire is at its place. Binding again changes
/// nothing.
pub fn bind_points(points: &mut Vec<ConnDef>, wires: &[Wire]) {
    if points.is_empty() {
        return;
    }
    let mut lines: BTreeMap<u64, &Wire> = BTreeMap::new();
    for w in wires {
        lines.entry(w.id).or_insert(w);
    }
    points.retain_mut(|c| {
        let line = lines.get(&c.line);
        match line {
            _ if c.planned().is_some() => {}
            Some(w) if c.lies_on(w) => c.t = w.share_at(c.pos),
            Some(w) if c.hidden => c.pos = w.at_share(c.t.clamp(0.0, 1.0)),
            _ => c.bind(wires),
        }
        !c.hidden || line.is_some() || lines.get(&c.line).is_some_and(|w| c.lies_on(w))
    });
}

/// The IDs of the points [`Project::migrate_wire_numbers`] places: that of each wire (page ID,
/// wire ID), and those in use.
#[derive(Default)]
struct PointIds {
    of_wire: std::collections::HashMap<(u64, u64), u64>,
    used: std::collections::HashSet<u64>,
}

/// How near to a wire a definition point lies on it, in millimetres.
pub const ON_WIRE: f32 = 0.01;

impl CableDef {
    /// Sets the cable tag (see [`Wire::set_cable`]).
    pub fn set_cable(&mut self, tag: impl Into<String>) {
        self.cable = tag.into();
        self.cable_ref = Default::default();
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DeviceData {
    /// Assigned parts (e.g. contactor + auxiliary contact block).
    #[serde(skip_serializing_if = "stored_default")]
    pub parts: Vec<PartRef>,
    #[serde(skip_serializing_if = "stored_default")]
    pub description: String,
    /// Single part number of files written by older versions.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Device property values.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: properties::Values,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "extra::Extra::is_empty")]
    pub extra: extra::Extra,
}

impl PropKind {
    pub const ALL: [PropKind; 7] =
        [PropKind::Description, PropKind::PartNumber, PropKind::TypeNumber, PropKind::Manufacturer, PropKind::Label, PropKind::Pins, PropKind::Structure];

    /// Property key of the fixed properties of older files.
    pub fn key(self) -> &'static str {
        match self {
            PropKind::Description => "device.description",
            PropKind::PartNumber => "device.parts",
            PropKind::TypeNumber => "device.type_numbers",
            PropKind::Manufacturer => "device.manufacturers",
            PropKind::Label => "function.label",
            PropKind::Pins => "function.pins",
            PropKind::Structure => "device.structure",
        }
    }
}

/// Converts the placed properties of older files (fixed kinds) to property keys.
pub fn migrate(s: &mut SymbolInst) {
    for pp in &mut s.props {
        if let Some(kind) = pp.legacy.take() {
            if pp.key.is_empty() {
                pp.key = kind.key().into();
            }
        }
    }
}

pub fn default_anchor() -> Anchor {
    Anchor::Left
}

pub fn is_left(a: &Anchor) -> bool {
    *a == Anchor::Left
}

impl Project {
    /// A symbol this project can place: a built-in one, drawn as the project's standards
    /// for symbols draw it, or one of its user symbols.
    pub fn symbol(&self, key: &str) -> Option<SymbolRef> {
        self.symbol_table().get(key)
    }

    /// The symbols this project can place, as a snapshot that does not borrow the
    /// project (for loops that change it).
    pub fn symbol_table(&self) -> crate::symlib::Symbols {
        self.symbol_cache.table(&self.symbols, &self.standards)
    }

    /// A new id of this working copy's client. The counter of client 0 starts at 1 (id 0
    /// stands for none), that of every other client at 0.
    pub fn new_id(&mut self) -> u64 {
        let (id, next) = self.peek_id();
        self.next_id = next;
        id
    }

    /// The ID [`Project::new_id`] gives next and the counter after it, for an edit that
    /// builds its ops from the project without changing it.
    pub fn peek_id(&self) -> (u64, u64) {
        let n = self.next_id.max(self.id_floor.0).max(self.id_floor.1.floor(self.client)).max(u64::from(self.client == 0));
        (crate::objectid::make(self.client, n), n + 1)
    }

    /// In a project template, a text holding a placeholder `{NAME}` of its parameters
    /// or formulas, filled when a project is started from it.
    pub fn placeholder(&self, text: &str) -> bool {
        let def = &self.template;
        def.parameters.iter().map(|p| &p.name).chain(def.formulas.iter().map(|f| &f.name)).any(|n| text.contains(&format!("{{{n}}}")))
    }

    /// Reads a project file and prepares it for editing ([`Project::normalize`]).
    pub fn from_json(text: &str) -> Result<Project, String> {
        let mut prj = Project::read_json(text)?;
        prj.normalize();
        Ok(prj)
    }

    /// The project of a file as it is written there, for a project handed on by the
    /// program itself. Read here, so that a crate reading projects does not get its
    /// own copy of the code for it.
    ///
    /// An error names the place in the file (`pages[2].kind: …`): read a second time
    /// with the path tracked, so that reading a valid file costs nothing more.
    pub fn read_json(text: &str) -> Result<Project, String> {
        device_ref::take_read_ids();
        // The pages of a file name their structure identifiers by row: resolved when the whole project is read.
        structure_refs::reading(
            || {
                crate::phases::time("parse", || serde_json::from_str(text)).map_err(|e| {
                    let mut de = serde_json::Deserializer::from_str(text);
                    let error = match serde_path_to_error::deserialize::<_, Project>(&mut de) {
                        Err(at) if at.path().iter().next().is_some() => format!("{}: {}", at.path(), e),
                        _ => e.to_string(),
                    };
                    tr_fmt!("Not a valid project file: {}", error)
                })
            },
            |prj: &mut Project| crate::phases::time("resolve", || prj.resolve_references()),
        )
    }

    /// What a file names by id, replaced by the texts of the rows: structure identifiers and device names.
    fn resolve_references(&mut self) {
        self.resolve_structure_refs();
        self.resolve_names();
        // shortcut: parts read on other threads (the open cache, `structure_refs::reading_part`) do not
        // report keys by id; nothing writes them before the store form switches (roadmap 2.2b PR 5c).
        if device_ref::take_read_ids() {
            self.resolve_device_keys();
        }
    }

    /// Content of a project file: the store form, the pages name their structure identifiers by row
    /// ([`structure_refs`]). Empty when the drawing of a page on disk cannot be read: a writer of
    /// a file takes [`Project::checked_json`].
    pub fn to_json(&self) -> String {
        self.checked_json().unwrap_or_default()
    }

    /// [`Project::to_json`] for whoever writes it to a file, a server or a vault: an error naming
    /// the page whose drawing cannot be read (`Page::graphics_checked`), never an empty text.
    pub fn checked_json(&self) -> Result<String, String> {
        let prj = self.complete();
        let text = structure_refs::store_form(&structure_refs::Rows::of_project(&prj), || serde_json::to_string_pretty(&*prj)).map_err(|e| e.to_string())?;
        let (stored, written) = (format!("\"format\": {},", prj.format.number()), format!("\"format\": {},", prj.file_format().number()));
        Ok(if stored == written { text } else { text.replacen(&stored, &written, 1) })
    }

    /// File format the project is written in: [`NEWEST_FORMAT`] while it holds a property id
    /// (a value row, a property of its own), a part variant or a PLC station, else [`DATED_FORMAT`] while it holds a definition
    /// point or a symbol the builds before do not know ([`ConnDef::newest_format`],
    /// [`SymbolInst::newest_format`]; those of parked options, revisions and page
    /// templates too), a checkpoint or the project of a release (#1178), a message accepted by a key of its objects ([`checks::Accepted::keyed`]),
    /// jumpers as links ([`StripData::links`]), refined planned devices ([`preplanning::Preplanning::newest_format`])
    /// or settings of device tags of its own (formats of the format language),
    /// else [`REGIONS_FORMAT`] while a page (parked
    /// pages of model options included) holds regions, else [`STANDARDS_FORMAT`] when a standard
    /// other than General holds items, else [`FORMAT`].
    pub fn file_format(&self) -> FileFormat {
        let parked = || self.model_options.options.iter().flat_map(|o| &o.parked).map(|p| &p.item);
        let holds = |points: &[ConnDef], symbols: &[SymbolInst]| points.iter().any(ConnDef::newest_format) || symbols.iter().any(SymbolInst::newest_format);
        let newest = |pg: &Page| holds(&pg.conn_defs, &pg.symbols);
        let parked_newest = parked().any(|item| match item {
            options::Item::Page(pg) => newest(pg),
            options::Item::ConnDef(c) => c.newest_format(),
            options::Item::Symbol(s) => s.newest_format(),
            _ => false,
        });
        // The builds before keep neither checkpoints nor the project of a release (#1178).
        let kept = || self.revisions.iter().any(|r| r.state == revision::State::Checkpoint || !r.project.is_default() || !r.project_snapshot.is_empty() || r.pages.0.iter().any(newest));
        let keyed = self.check_settings.accepted.iter().any(|a| a.keyed);
        // The builds before read device tag formats only in the syntax of #952 and would give plain tags.
        let tags = !self.device_tags.is_default();
        let coupled = self.plugs.values().any(|p| p.mate.is_some());
        // Older builds read the bus system of a station or connection only by name (roadmap 2.30 PR 1).
        let buses = self.plc.stations.iter().any(|s| s.bus != 0) || self.plc.connections.iter().any(|c| c.bus != 0);
        let linked = self.strips.values().any(|d| !d.links.is_empty());
        // The builds before drop the IDs and links of refined planned devices: a renamed device would be generated again.
        let refined = self.preplanning.newest_format();
        // The builds before read part references without their ids and roles and would lose them on a save (roadmap 2.22).
        let part_refs = self.devices.values().any(|d| !d.parts.is_empty());
        // The builds before read a variant without its base and would show it without the base's data.
        let variants = self.parts.iter().any(|p| !p.variant_of.is_empty());
        if variants || self.holds_newest() {
            return NEWEST_FORMAT;
        }
        if tags || linked || buses || refined || part_refs || self.pages.iter().any(newest) || parked_newest || kept() || keyed || coupled || self.page_templates.iter().any(|t| holds(&t.content.conn_defs, &t.content.symbols)) {
            return DATED_FORMAT;
        }
        let parked_regions = parked().any(|item| matches!(item, options::Item::Page(pg) if !pg.regions.is_empty()));
        if parked_regions || self.pages.iter().any(|pg| !pg.regions.is_empty()) {
            return REGIONS_FORMAT;
        }
        let held = self.standards.libraries.iter().any(|(name, l)| name != standards::GENERAL && !l.is_empty());
        if held { STANDARDS_FORMAT } else { FORMAT }
    }

    /// Whether the files of the project write what only [`NEWEST_FORMAT`] has: a property id (a value
    /// row or a property of its own), a grid operator profile with checks, a PLC station with its ID, a
    /// PLC card with address areas, a check scheme with trades or an item number of a symbol or function definition,
    /// also in the project kept by a revision or a baseline.
    fn holds_newest(&self) -> bool {
        let profile_checks = self.grid.profiles.iter().any(|p| !p.checks.is_empty());
        // 0.1.7 reads the station of a card, remote I/O or connection only by name (roadmap 2.30 PR 2).
        let stations = self.plc.stations.iter().any(|s| s.id != 0);
        // 0.1.7 drops the trades of a check scheme on a save, which then runs the checks of every trade (F15.2 PR 3).
        let trades = self.check_settings.schemes.iter().any(|s| !s.trades.is_empty());
        // 0.1.7 drops the address areas of a card on a save (roadmap 2.30 PR 4).
        let areas = self.plc_cards.values().any(|c| !c.areas.is_empty());
        // 0.1.7 drops the item numbers of symbols and function definitions on a save (roadmap 3.7).
        let numbers = self.symbols.iter().any(|u| !u.number.is_empty()) || self.property_db.functions.iter().any(|d| !d.number.is_empty());
        // 0.1.7 drops segment definitions and the transfer, macro and hashes of a `refines` link (roadmap 2.28 PR 3).
        let planning = self.preplanning.holds_newest();
        profile_checks || stations || trades || areas || numbers || planning || !self.property_rows.is_empty() || self.property_db.properties.iter().any(|d| !d.id.is_none()) || self.revisions.iter().any(|r| r.project.0.holds_newest()) || self.baselines.iter().any(|b| b.project.0.holds_newest())
    }

    /// Whether pages have page aspects (designations): their signs are then reserved
    /// in structure identifiers.
    pub fn uses_page_aspects(&self) -> bool {
        self.pages.iter().any(|p| !p.designation.is_empty()) || !self.structures.page_aspects.is_empty()
    }

    /// [`Page::outdated_numbers`] corrected on every page: those of the revisions, their projects
    /// and parked options too, so that a revision still equals the pages it was made of.
    fn take_wire_numbers(&mut self) {
        self.pages.iter_mut().for_each(Page::take_wire_numbers);
        for p in self.model_options.options.iter_mut().flat_map(|o| &mut o.parked) {
            if let options::Item::Page(pg) = &mut p.item {
                pg.take_wire_numbers();
            }
        }
        let outdated = |pages: &[Page]| pages.iter().any(|pg| !pg.outdated_numbers().is_empty());
        for r in self.revisions.iter_mut().filter(|r| outdated(&r.pages.0)) {
            std::sync::Arc::make_mut(&mut r.pages.0).iter_mut().for_each(Page::take_wire_numbers);
        }
        for r in self.revisions.iter_mut().filter(|r| outdated(&r.project.0.pages)) {
            std::sync::Arc::make_mut(&mut r.project.0).pages.iter_mut().for_each(Page::take_wire_numbers);
        }
    }

    /// Prepares a project read from files for editing: what it derives from them (the format,
    /// the counter of ids, the ids of devices and properties, the pins of symbols, the part
    /// assignments and rail mounts of older files) is a pure function of the files and the
    /// build. Its phases are measured ([`crate::phases`]).
    pub fn normalize(&mut self) {
        crate::phases::time("normalise", || {
            self.take_baselines();
            self.standards.normalize_names();
            crate::phases::time("ids", || {
                self.fix_next_id();
                self.take_wire_numbers();
                self.migrate_wire_numbers();
                // The check schemes of files before their IDs get the hidden ID of their library item, the scheme the project uses is named by it (#1126).
                let ids = self.library_ids.get("check_scheme").cloned().unwrap_or_default();
                self.check_settings.resolve_ids(|name| ids.get(name).cloned().unwrap_or_else(|| Project::derived_library_id("check_scheme", name)));
                self.check_settings.schemes.iter_mut().for_each(crate::model::checks::CheckScheme::fold_none);
                // The check `connection_definitions` became `conflicting_definition_points` (plan 2.20, PR 5).
                let cs = &mut self.check_settings;
                for name in cs.disabled.iter_mut().filter(|n| *n == "connection_definitions") {
                    *name = "conflicting_definition_points".into();
                }
                let renamed = |code: &str| code.strip_prefix("connection_definitions.").map(|rest| format!("conflicting_definition_points.{rest}"));
                cs.levels = std::mem::take(&mut cs.levels).into_iter().map(|(code, level)| (renamed(&code).unwrap_or(code), level)).collect();
                for a in &mut cs.accepted {
                    if let Some(id) = renamed(&a.id) {
                        a.id = id;
                    }
                }
                // The checks switched off and the message levels of earlier versions become a check scheme (plan 2.34, PR 4).
                cs.upgrade();
                if self.clients.get(0).is_none() {
                    self.clients.add(crate::objectid::Client { number: 0, name: "local".into(), computer: String::new() });
                }
                self.sync_device_ids();
                self.upgrade_plc_ids();
                let floor = self.property_rows.next_prop_of(self.client);
                self.property_db.assign_ids_above(self.client, floor);
                // Values of files before format 4, and of built-in quantities before #1211, become rows.
                self.move_values_to_rows();
            });
            let symbols = crate::phases::time("symbol table", || self.symbol_table());
            crate::phases::time("pins", || self.normalize_pins(&symbols));
            self.upgrade_terminal_order(&symbols);
            self.upgrade_terminal_blocks(&symbols);
            self.upgrade_jumpers(&symbols);
            self.property_db.functions.iter_mut().for_each(|d| d.settle_kind(&symbols));
            crate::phases::time("parts", || {
                self.migrate_part_assignments();
                // After the migration: its rows get their ids and roles too (roadmap 2.22).
                self.settle_part_refs();
                self.refresh_rail_mounts();
            });
            if self.pages.is_empty() {
                let id = self.new_id();
                self.pages.push(Page::new(id, "1", "Schematic", PageKind::Schematic));
            }
            // Last: the numbers of older files are on points now, which need the newest format.
            self.format = self.file_format();
        })
    }

    /// Gives each placed symbol a designation and a connection point for each pin of its symbol
    /// in `symbols`, and migrates what older files held on a symbol.
    fn normalize_pins(&mut self, symbols: &crate::symlib::Symbols) {
        self.fit_symbol_points_in(symbols);
        for pg in &mut self.pages {
            pg.bind_points();
            pg.symbols.iter_mut().for_each(migrate);
        }
    }

    /// Gives the bus systems and stations of older files their hidden IDs and resolves the names
    /// that stations, connections and cards refer to them by (roadmap 2.30 PR 1 and 2); a baseline
    /// takes the IDs of the bus systems and stations of the same name here, so that it still equals
    /// what it was taken of. Also for hardware built by name, as an import or a test builds it.
    pub fn upgrade_plc_ids(&mut self) {
        for i in 0..self.plc.networks.len() {
            if self.plc.networks[i].id == 0 {
                self.plc.networks[i].id = self.new_id();
            }
        }
        for i in 0..self.plc.stations.len() {
            if self.plc.stations[i].id == 0 {
                self.plc.stations[i].id = self.new_id();
            }
        }
        let ids: BTreeMap<String, u64> = self.plc.networks.iter().map(|n| (n.name.clone(), n.id)).collect();
        let stations = self.plc.station_ids();
        self.plc.resolve_own_names();
        self.plc.resolve_cards(&mut self.plc_cards);
        let mut baselines = std::mem::take(&mut self.baselines);
        let old = |p: &Project| p.plc.networks.iter().any(|n| n.id == 0) || p.plc.stations.iter().any(|s| s.id == 0);
        for b in baselines.iter_mut().filter(|b| old(&b.project.0)) {
            let prj = std::sync::Arc::make_mut(&mut b.project.0);
            for n in prj.plc.networks.iter_mut().filter(|n| n.id == 0) {
                n.id = ids.get(&n.name).copied().unwrap_or_else(|| self.new_id());
            }
            for s in prj.plc.stations.iter_mut().filter(|s| s.id == 0) {
                s.id = stations.get(&s.name).copied().unwrap_or_else(|| self.new_id());
            }
            prj.plc.resolve_own_names();
            prj.plc.resolve_cards(&mut prj.plc_cards);
        }
        // Racks (PR 3): one per number the cards of a station name; a baseline takes the IDs of the
        // racks of the same station and number here.
        self.settle_racks();
        let racks: BTreeMap<(String, String), u64> = self.plc.stations.iter().flat_map(|s| s.racks.iter().map(|r| ((s.name.clone(), r.number.clone()), r.id))).collect();
        let unsettled = |p: &Project| p.plc.stations.iter().flat_map(|s| &s.racks).any(|r| r.id == 0) || p.plc_cards.values().any(|c| c.station != 0 && !c.rack_number.is_empty());
        for b in baselines.iter_mut().filter(|b| unsettled(&b.project.0)) {
            let prj = std::sync::Arc::make_mut(&mut b.project.0);
            let (mut hw, mut cards) = (std::mem::take(&mut prj.plc), std::mem::take(&mut prj.plc_cards));
            hw.settle_racks(&mut cards, |st, n| racks.get(&(st.to_string(), n.to_string())).copied().unwrap_or_else(|| self.new_id()));
            (prj.plc, prj.plc_cards) = (hw, cards);
        }
        self.baselines = baselines;
    }

    /// Gives the racks of the PLC stations without ID one and puts the cards on the racks of their
    /// station by number, making the racks a station lacks ([`plc_hw::Hardware::settle_racks`]).
    pub fn settle_racks(&mut self) {
        let (mut hw, mut cards) = (std::mem::take(&mut self.plc), std::mem::take(&mut self.plc_cards));
        hw.settle_racks(&mut cards, |_, _| self.new_id());
        (self.plc, self.plc_cards) = (hw, cards);
    }

    /// Turns the orders by designation of strips and plugs in older files into keys on their
    /// terminals and pins ([`terminal_order::upgrade`], roadmap 2.21 PR 1); the keys go to the same
    /// symbols in the pages of revisions and parked options, so that a revision still equals the
    /// pages it was made of, and the project of a revision keys its own.
    fn upgrade_terminal_order(&mut self, symbols: &crate::symlib::Symbols) {
        for r in self.revisions.iter_mut() {
            let p = &r.project.0;
            if p.strips.values().any(|d| !d.order.is_empty()) || p.plugs.values().any(|d| !d.order.is_empty()) {
                std::sync::Arc::make_mut(&mut r.project.0).upgrade_terminal_order(symbols);
            }
        }
        if !self.strips.values().any(|d| !d.order.is_empty()) && !self.plugs.values().any(|d| !d.order.is_empty()) {
            return;
        }
        let mut all: Vec<&mut SymbolInst> = self.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).collect();
        let keys = terminal_order::upgrade(&mut all, self.strips.iter_mut(), self.plugs.iter_mut(), |s| terminal_order::member(symbols, s));
        for p in self.model_options.options.iter_mut().flat_map(|o| &mut o.parked) {
            match &mut p.item {
                options::Item::Page(pg) => {
                    terminal_order::follow(&mut pg.symbols, &keys);
                }
                options::Item::Symbol(s) => {
                    terminal_order::follow(std::slice::from_mut(&mut **s), &keys);
                }
                _ => {}
            }
        }
        for r in self.revisions.iter_mut().filter(|r| r.pages.0.iter().any(|pg| terminal_order::follows(&pg.symbols, &keys))) {
            for pg in std::sync::Arc::make_mut(&mut r.pages.0).iter_mut() {
                terminal_order::follow(&mut pg.symbols, &keys);
            }
        }
    }

    /// Turns the jumpers by number of older files into links between their terminals
    /// ([`jumper_links::upgrade`], roadmap 2.21 PR 4), after the order is on the keys; the project
    /// of a revision turns its own.
    fn upgrade_jumpers(&mut self, symbols: &crate::symlib::Symbols) {
        for r in self.revisions.iter_mut().filter(|r| r.project.0.strips.values().any(jumper_links::is_legacy)) {
            std::sync::Arc::make_mut(&mut r.project.0).upgrade_jumpers(symbols);
        }
        if !self.strips.values().any(jumper_links::is_legacy) {
            return;
        }
        // The terminals parked in options keep their jumpers too, after those of the pages (a key
        // on a page wins).
        let all: Vec<&SymbolInst> = self.pages.iter().flat_map(|p| &p.symbols).chain(jumper_links::parked_symbols(&self.model_options)).collect();
        // After the blocks are on the terminals: a terminal on the block of another designation is
        // named by its designation alone, as before.
        let keys: std::collections::HashMap<u64, String> = all.iter().filter(|s| terminal_order::member(symbols, s) == Some(true)).map(|s| (s.id, self.terminal_key(s))).collect();
        jumper_links::upgrade(&all, self.strips.iter_mut(), |s| terminal_order::member(symbols, s) == Some(true), |s| keys.get(&s.id).cloned().unwrap_or_default());
    }

    /// Turns the levels by designation of the strips of older files into levels and blocks on
    /// their terminals ([`terminal_blocks::upgrade`], roadmap 2.21 PR 2), after their order
    /// became keys; revisions and parked options as [`Project::upgrade_terminal_order`]: the project
    /// of a revision turns its own (since #1178 it holds the baselines of older files).
    fn upgrade_terminal_blocks(&mut self, symbols: &crate::symlib::Symbols) {
        for r in self.revisions.iter_mut().filter(|r| terminal_blocks::pending(&r.project.0)) {
            std::sync::Arc::make_mut(&mut r.project.0).upgrade_terminal_blocks(symbols);
        }
        if !terminal_blocks::pending(self) {
            return;
        }
        let analysed: Vec<bool> = self.pages.iter().map(|p| self.analysed(p)).collect();
        let mut all: Vec<(bool, &mut SymbolInst)> = self.pages.iter_mut().zip(&analysed).flat_map(|(p, a)| p.symbols.iter_mut().map(move |s| (*a, s))).collect();
        let blocks = terminal_blocks::upgrade(&mut all, self.strips.iter_mut(), |s| terminal_order::member(symbols, s));
        for p in self.model_options.options.iter_mut().flat_map(|o| &mut o.parked) {
            match &mut p.item {
                options::Item::Page(pg) => {
                    terminal_blocks::follow(&mut pg.symbols, &blocks);
                }
                options::Item::Symbol(s) => {
                    terminal_blocks::follow(std::slice::from_mut(&mut **s), &blocks);
                }
                _ => {}
            }
        }
        for r in self.revisions.iter_mut().filter(|r| r.pages.0.iter().any(|pg| terminal_blocks::follows(&pg.symbols, &blocks))) {
            for pg in std::sync::Arc::make_mut(&mut r.pages.0).iter_mut() {
                terminal_blocks::follow(&mut pg.symbols, &blocks);
            }
        }
    }

    /// The key of terminal symbol `s` in the jumpers of its strip and in references
    /// ([`SymbolInst::terminal_key`]): `designation@level` on an upper level, but the
    /// designation alone for one on the block of a terminal with another designation
    /// (`1`, `1+`, `1-`), which it names alone.
    pub fn terminal_key(&self, s: &SymbolInst) -> String {
        let base = if s.block != 0 && s.own_level().is_some() { terminal_blocks::base(self, s) } else { None };
        terminal_blocks::key(s, base.map(|b| b.label.as_str()))
    }

    /// Makes `next_id` larger than the counter of every id of `ids` of this client: ids in use
    /// that [`Project::fix_next_id`] did not see (the drawn ids of pages put on disk after it).
    pub fn pass_ids(&mut self, ids: impl IntoIterator<Item = u64>) {
        let max = ids.into_iter().filter(|id| crate::objectid::client_of(*id) == self.client).map(crate::objectid::counter_of).max();
        if let Some(max) = max {
            self.next_id = self.next_id.max(max + 1);
        }
    }

    /// Takes `ids` (those of the source of the pages on disk) as the drawn IDs of [`IdFloor`]:
    /// the IDs noted in the ones before stay passed.
    pub fn share_drawn_ids(&mut self, ids: &page_graphics::DrawnIds) {
        if !self.id_floor.1.is(ids) {
            self.next_id = self.next_id.max(self.id_floor.1.floor(self.client));
            self.id_floor.1 = ids.clone();
        }
    }

    /// Makes `next_id` larger than the counter of every id of this client in use (and,
    /// for client 0, than the ids reserved for subprojects).
    pub fn fix_next_id(&mut self) {
        // The targets of further placements too: a new object must not get the number of a missing one.
        let links = self.pages.iter().flat_map(|p| &p.symbols).map(|s| s.function).filter(|id| *id != 0);
        let max = self.object_ids().into_iter().chain(links).filter(|id| crate::objectid::client_of(*id) == self.client).filter_map(crate::objectid::given_counter).max();
        self.next_id = self.next_id.max(max.map_or(0, |m| m + 1));
        // Client 0 skips the ids reserved for subprojects: a working copy that took one
        // out keeps no counter of client 0 in the files.
        if self.client == 0 {
            self.next_id = self.next_id.max(self.subprojects.reserved_end());
        }
    }

    /// Moves the numbers older files keep on their wires onto points placed for them
    /// ([`ConnDef::hidden`]), one in the middle of each numbered wire; the next
    /// renumbering leaves one per connection (plan 2.20, PR 4). The pages of revisions,
    /// their projects and parked options too: the point of a wire has the same ID in all of
    /// them, so that a revision still equals the pages it was made of, and on every computer
    /// and in every branch that opens the file ([`crate::objectid::derived`]).
    fn migrate_wire_numbers(&mut self) {
        let legacy = |pg: &Page| pg.wires.iter().any(Wire::has_legacy_number);
        let parked = || self.model_options.options.iter().flat_map(|o| &o.parked).any(|p| matches!(&p.item, options::Item::Page(pg) if legacy(pg)));
        let kept = || self.revisions.iter().any(|r| r.pages.0.iter().any(legacy) || r.project.0.pages.iter().any(legacy));
        if !self.pages.iter().any(legacy) && !parked() && !kept() {
            return;
        }
        let mut ids = PointIds { used: self.object_ids().into_iter().collect(), ..Default::default() };
        let mut pages = std::mem::take(&mut self.pages);
        let mut options = std::mem::take(&mut self.model_options);
        let mut revisions = std::mem::take(&mut self.revisions);
        for pg in &mut pages {
            self.migrate_page_numbers(pg, &mut ids);
        }
        for o in &mut options.options {
            for p in &mut o.parked {
                if let options::Item::Page(pg) = &mut p.item {
                    self.migrate_page_numbers(pg, &mut ids);
                }
            }
        }
        for r in revisions.iter_mut().filter(|r| r.pages.0.iter().any(legacy)) {
            std::sync::Arc::make_mut(&mut r.pages.0).iter_mut().for_each(|pg| self.migrate_page_numbers(pg, &mut ids));
        }
        for r in revisions.iter_mut().filter(|r| r.project.0.pages.iter().any(legacy)) {
            std::sync::Arc::make_mut(&mut r.project.0).pages.iter_mut().for_each(|pg| self.migrate_page_numbers(pg, &mut ids));
        }
        (self.pages, self.model_options, self.revisions) = (pages, options, revisions);
    }

    /// [`Project::migrate_wire_numbers`] of one page. A wire whose line holds a point placed
    /// for its number already (a clip or file that kept the point and wrote the number on
    /// the wire) gives that point its number instead, and its ID to the revisions.
    #[allow(deprecated)]
    fn migrate_page_numbers(&mut self, pg: &mut Page, ids: &mut PointIds) {
        // The first point placed for a number on each line.
        let mut placed: BTreeMap<u64, usize> = BTreeMap::new();
        for (i, c) in pg.conn_defs.iter().enumerate().filter(|(_, c)| c.hidden) {
            let first = placed.entry(c.line).or_insert(i);
            if c.id < pg.conn_defs[*first].id {
                *first = i;
            }
        }
        for w in pg.wires.iter_mut().filter(|w| w.has_legacy_number()) {
            if !w.number.is_empty() {
                let number = std::mem::take(&mut w.number);
                match placed.get(&w.id) {
                    Some(&i) => {
                        let c = &mut pg.conn_defs[i];
                        (c.number, c.fixed) = (number, w.number_fixed);
                        ids.of_wire.entry((pg.id, w.id)).or_insert(c.id);
                    }
                    None => {
                        let PointIds { of_wire, used } = &mut *ids;
                        let id = *of_wire.entry((pg.id, w.id)).or_insert_with(|| crate::objectid::derived(w.id).filter(|id| used.insert(*id)).unwrap_or_else(|| self.new_id()));
                        pg.conn_defs.push(ConnDef { id, pos: w.at_share(0.5), line: w.id, t: 0.5, hidden: true, fixed: w.number_fixed, number, ..Default::default() });
                    }
                }
            }
            w.number_fixed = false;
        }
    }

    /// Converts single part assignments of older files to part lists; old generic
    /// part numbers are mapped onto the catalog ("CT-9A-24DC" → "GEN.CT-9A-24DC").
    fn migrate_part_assignments(&mut self) {
        let catalog = openecraft_parts::default_catalog();
        let mut remapped = Vec::new();
        for dev in self.devices.values_mut() {
            let legacy = std::mem::take(&mut dev.part);
            if legacy.is_empty() || !dev.parts.is_empty() {
                continue;
            }
            let gen = format!("GEN.{legacy}");
            let number = if catalog.iter().any(|p| p.number == gen) {
                remapped.push((legacy.clone(), gen.clone()));
                gen
            } else {
                legacy
            };
            dev.parts.push(PartRef { number, count: 1, total:false, ..Default::default() });
        }
        for (old, new) in remapped {
            self.parts.retain(|p| p.number != old);
            if !self.parts.iter().any(|p| p.number == new) {
                if let Some(p) = catalog.iter().find(|p| p.number == new) {
                    self.parts.push(p.clone());
                }
            }
        }
    }

    /// All device tags used in the project.
    pub fn all_tags(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .pages
            .iter()
            .flat_map(|pg| pg.symbols.iter())
            .filter(|s| !s.tag.is_empty())
            .map(|s| s.tag.clone())
            .collect();
        v.sort_by(|a, b| natural_cmp(a, b));
        v.dedup();
        v
    }

    /// Device tags in use apart from the placed symbols, cables and harnesses: devices
    /// of the device list, items of the cabinet layouts, terminal strips, plugs and PLC
    /// cards without placed functions and the symbols of inactive options. The row of a plug
    /// that holds only its counterpart (`PlugData::mate`) names no device: it is left when the
    /// plug is deleted, and the counterpart reports the plug as gone (`plugs::problems`).
    pub fn unplaced_tags(&self) -> impl Iterator<Item = &str> {
        let parked = self.model_options.options.iter().flat_map(|o| &o.parked).flat_map(|p| match &p.item {
            options::Item::Symbol(s) => vec![s.tag.as_str()],
            options::Item::Page(pg) => pg.symbols.iter().map(|s| s.tag.as_str()).collect(),
            _ => Vec::new(),
        });
        self.devices
            .keys()
            .chain(self.strips.keys())
            .chain(self.plugs.iter().filter(|(_, d)| !d.order.is_empty()).map(|(t, _)| t))
            .chain(self.plc_cards.keys())
            .map(String::as_str)
            .chain(self.layout.enclosures.iter().flat_map(|e| e.items.iter()).map(|i| i.tag.as_str()))
            .chain(self.layout.enclosures.iter().map(|e|e.device_tag.as_str()))
            .chain(parked)
            .filter(|t| !t.is_empty())
    }

    pub fn cable(&self, tag: &str) -> Option<&Cable> {
        self.cables.iter().find(|c| c.tag == tag)
    }
}

