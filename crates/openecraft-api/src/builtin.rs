//! Built-in plugins, compiled into every front end. New features that add commands,
//! checks, reports or exports register them here (see AGENTS.md, extensibility).

use crate::params::{Args, Param};
use crate::{Ctx, Effect, Registry, Table};
use crate::{Info, Plugin, Text};
use openecraft_core::model::Project;
use openecraft_core::collab::FunctionRight;
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::report_queries::Area;
use openecraft_i18n::tr_const;
use serde_json::Value;

pub mod buildings;
pub mod installation;
pub mod check_settings;
pub mod common;
pub mod config;
pub mod device_boxes;
pub mod devices;
pub mod drawing;
pub mod electrical;
pub mod engineering;
pub mod field;
pub mod grid;
pub mod harnesses;
pub mod history;
pub mod integration;
pub mod languages;
pub mod library;
pub mod lighting;
pub mod management;
pub mod numbering;
pub mod pages;
pub mod panel;
pub mod plc;
pub mod plugs;
pub mod potentials;
pub mod process;
pub mod properties;
pub mod prompts;
pub mod racks;
pub mod records;
pub mod regions;
pub mod reports;
pub mod rooms;
pub mod routing;
pub mod scripts;
pub mod settings;
pub mod sheets;
pub mod simulation;
pub mod singleline;
pub mod standards;
pub mod structure;
pub mod tables;
pub mod templates;
pub mod terminals;
pub mod views;
pub mod wiring;
mod lifecycle;
pub mod preplanning;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod step_testing;
mod manufacturing;
mod panel_checks;
pub use lifecycle::PartLifecycle;
pub use manufacturing::PanelManufacturing;
pub use panel_checks::PanelChecks;

/// Parameters renamed so that all commands name alike (`tag` / `new_tag`, `name` /
/// `new_name`, `find` / `replace`): command, old name, current name. The command line
/// and the MCP server still take the old names.
pub const RENAMED_PARAMS: &[(&str, &str, &str)] = &[
    ("rename_device", "old", "tag"),
    ("rename_device", "new", "new_tag"),
    ("set_potential", "rename", "new_name"),
    ("set_fluid_group", "rename", "new_name"),
    ("set_pct_loop", "rename", "new_name"),
    ("replace_text", "text", "find"),
    ("replace_text", "with", "replace"),
];

/// The current name of the parameter `name` of `command` if it was renamed.
pub fn renamed_param(command: &str, name: &str) -> Option<&'static str> {
    RENAMED_PARAMS.iter().find(|(c, old, _)| *c == command && *old == name).map(|(_, _, new)| *new)
}

/// The arguments of `command` with renamed parameters under their current names
/// (an argument given under both names keeps the current one).
pub fn current_names(command: &str, args: &serde_json::Map<String, serde_json::Value>) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    for (k, v) in args {
        let name = renamed_param(command, k).filter(|new| !args.contains_key(*new)).unwrap_or(k);
        out.insert(name.to_string(), v.clone());
    }
    out
}

/// Built-in commands that only read the project and whose name does not start with
/// `list_` or `get_`. A command that shows something and changes it when given values
/// (`panel_rules`) is not one of them.
const READ: &[&str] = &[
    "show_route", "project_statistics", "share_link", "check_panel", "panel_thermal", "cnc_machines", "machining_plan", "copper_bars", "production_status", "calculate_lighting", "estimate_luminaires",
    "plot", "locate", "run_report_definition", "measure", "check_settings", "preview_core_labels", "preview_cable_definition",
    "short_circuit", "load_calculation", "emc_check", "electrical_sizing", "verify_project", "harness_data", "harness_topology",
    "integration_status", "preplanning", "refinement_diff", "find", "wiring_list", "harness_nailboard", "marking_schemes", "mounting_list", "terminations",
    "fitting_places", "enclosure_weight", "make_macro", "simulate", "temperature_rise", "plan_symbols", "trace_wire_routes",
    "grid_operators", "grid_requirements", "export_grid_profiles", "module_fill", "plan_meter_cabinet", "cnc_program", "copper_bar_program", "export_enclosure_configuration",
    "eval_format", "check_format", "query_property", "library_items", "resolve_library_item", "compare_projects", "revision_changes", "verify_incoming", "structure_notation",
    "open_templates", "unpaired_functions", "unused_cores",
];

/// What the built-in command or tool `name` does: `list_…`, `get_…` and the commands of
/// [`READ`] only read, all others may change what is there.
pub fn effect(name: &str) -> Effect {
    if name.starts_with("list_") || name.starts_with("get_") || READ.contains(&name) { Effect::Read } else { Effect::Change }
}

/// The right per function a built-in command, a tool ([`crate::output`], the command line) or a named edit of the editor
/// needs (roadmap 4.11); the others need only the right to change what they change.
pub fn right(name: &str) -> Option<FunctionRight> {
    use FunctionRight::*;
    Some(match name {
        "copy_library_item" | "copy_symbol_to_project" | "define_script" | "delete_script" | "create_symbol_from_image" | "import_eplan_symbol_definitions" | "import_kicad_symbols" | "make_macro" | "save_panel_macro" | "pin_library_item" | "remove_library_item" | "resolve_library_item" | "sync_library" | "save_property_scheme" | "edit_property_schemes" | "set_import_scheme" | "remove_import_scheme" | "set_export_profile" | "remove_export_profile" => EditLibrary,
        "pin_library_revision" | "set_library_follow" | "set_library_master" | "copy_symbol_for_all" | "update_macro" | "update_panel_macro" | "rename_property_scheme" | "save_page_template" | "copy_page_template" | "delete_page_template" | "set_revision_index_scheme" => EditLibrary,
        "set_title_block" | "title_block_from_dxf" | "rename_title_block" | "delete_title_block" | "set_default_title_block" => EditLibrary,
        "select_part" | "apply_cable_part" | "select_line" | "set_harness_part" | "set_part_photometry" | "add_device_part" | "set_device_part_quantity" | "add_accessory" | "add_accessories" | "replace_part" | "replace_device_part" | "remove_device_part" | "assign_part" => EditParts,
        "generate_meter_cabinet" | "generate_lines" | "generate_from_specification" | "run_report_definition" | "continue_report_page" => Generate,
        "set_revision_marking" | "edit_revision" | "delete_revision" | "lock_page" | "lock_pages" | openecraft_core::model::protection::SET_PROTECTION => Release,
        "import_symbols" | "edit_builtin_symbol" | "import_forms" | "import_page_templates" | "import_plot_styles" | "import_check_scheme" | "import_eplan_symbols" | "import_property_library" | "title_block_from_file" | "add_title_block_image" => EditLibrary,
        "import_parts" | "import_photometry" => EditParts,
        "generate_pages" | "generate_preplanning_pages" | "generate_from_specification_file" => Generate,
        "export_enclosure_configuration" | "export_grid_profiles" | "share_link" | "cnc_program" | "copper_bar_program" => Export,
        "export_settings" | "export_check_scheme" | "export_symbol_file" | "export_property_library" | "export_structure_template" | "export_document" | "output_reports" | "integration_export" => Export,
        "save_macro" | "copy_project" | "archive_project" | "extract_subproject" | "save_project_template" | "vault_upload" => Export,
        _ => return None,
    })
}

/// Names of the checks of the built-in plugins.
pub fn check_names() -> Vec<String> {
    let mut reg = Registry::default();
    for p in plugins() {
        let _ = p.register(&mut reg);
    }
    reg.checks.into_iter().map(|c| c.name).collect()
}

pub fn plugins() -> Vec<Box<dyn Plugin>> {
    plugins_with(simulation::Models::default(), reports::Reports::default(), languages::Translators::default(), scripts::Commands::default(), records::Kinds::default())
}

/// The built-in plugins of a host: the simulation reads the device models of all
/// its plugins from `models`, the report blocks their reports from `reports`, `machine_translate` their
/// translators from `translators`, the stored scripts the commands they may call from `commands`,
/// the records of plugins their kinds from `kinds`.
pub fn plugins_with(models: simulation::Models, reports: reports::Reports, translators: languages::Translators, commands: scripts::Commands, kinds: records::Kinds) -> Vec<Box<dyn Plugin>> {
    vec![Box::new(ProjectChecks), Box::new(ProjectReports), Box::new(ProjectExports), Box::new(ProjectImports), Box::new(Statistics), Box::new(PanelChecks), Box::new(PanelManufacturing), Box::new(PartLifecycle), Box::new(buildings::Buildings), Box::new(check_settings::CheckSettings), Box::new(config::Configurator), Box::new(device_boxes::DeviceBoxes), Box::new(devices::Devices), Box::new(drawing::Drawing), Box::new(electrical::Electrical), Box::new(engineering::Engineering), Box::new(field::FieldWiring), Box::new(grid::GridOperator), Box::new(harnesses::Harnesses), Box::new(installation::Installation), Box::new(integration::Integration), Box::new(languages::Languages::new(translators)), Box::new(library::Library), Box::new(lighting::Lighting), Box::new(management::Management), Box::new(numbering::Numbering), Box::new(pages::Pages), Box::new(panel::Panel), Box::new(plc::Plc), Box::new(plugs::Plugs), Box::new(potentials::Potentials), Box::new(preplanning::Preplanning), Box::new(process::Process), Box::new(properties::Properties), Box::new(prompts::Prompts), Box::new(racks::Racks), Box::new(records::Records::new(kinds)), Box::new(regions::Regions), Box::new(reports::ReportBlocks::new(reports)), Box::new(rooms::Rooms), Box::new(routing::Routing), Box::new(scripts::Scripts::new(commands)), Box::new(settings::Settings), Box::new(sheets::Sheets), Box::new(simulation::Simulation::new(models)), Box::new(singleline::SingleLine), Box::new(standards::StandardsPlugin), Box::new(structure::Structure), Box::new(tables::Tables), Box::new(templates::Templates), Box::new(terminals::Terminals), Box::new(views::ProjectViews), Box::new(wiring::Wiring)]
}

/// The built-in reports of `openecraft_analysis::reports` as a plugin, so that the Reports
/// menu, report pages and the `report` tool list them next to the reports of plugins.
pub struct ProjectReports;

impl Plugin for ProjectReports {
    fn info(&self) -> Info {
        Info {
            id: "project_reports".into(),
            name: Text::Borrowed(tr_const!("Project reports")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("Device list, bill of materials, terminal, plug, cable and connection diagrams, PLC, potentials, panel, fluid, electrical and field reports")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.reports.extend(openecraft_analysis::reports::builtin());
        // The definitions of a project can name the steps of the built-in reports too.
        reg.report_steps.extend(openecraft_analysis::reports::steps().values().cloned());
        reg.report_source(openecraft_analysis::report_def::reports);
        Ok(())
    }
}

/// The built-in exports of `openecraft_core::exporters` as a plugin, so that File ›
/// Export and the `export` tool list them next to the exports of plugins.
pub struct ProjectExports;

impl Plugin for ProjectExports {
    fn info(&self) -> Info {
        Info {
            id: "project_exports".into(),
            name: Text::Borrowed(tr_const!("Project exports")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("SVG, HTML, PDF, DXF and DWG of the pages, production and PLC lists, harness and PLC exchange files, the panel layout in 3D and the translation dictionary")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.exporters.extend(openecraft_formats::exporters::builtin());
        Ok(())
    }
}

/// The built-in importers of `openecraft_formats::importers` as a plugin, so that File ›
/// Open and the `import_project` tool list them next to the importers of plugins.
pub struct ProjectImports;

impl Plugin for ProjectImports {
    fn info(&self) -> Info {
        Info {
            id: "project_imports".into(),
            name: Text::Borrowed(tr_const!("Project imports")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("Projects of other programs opened as a project: Elektroplanung (.epr), EPLAN project exports (.epj)")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.importers.extend(openecraft_formats::importers::builtin());
        reg.mergers.extend(openecraft_formats::importers::mergers());
        Ok(())
    }
}

/// The built-in project checks of `openecraft_core::checks` as a plugin, so that the
/// front ends list and run them like every other check.
pub struct ProjectChecks;

impl Plugin for ProjectChecks {
    fn info(&self) -> Info {
        Info {
            id: "project_checks".into(),
            name: Text::Borrowed(tr_const!("Project checks")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("Devices, wires, potentials, cables, terminal strips, PLC, panel, fluid, electrical calculations, structure and translations")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.checks.extend(openecraft_analysis::checks::builtin());
        Ok(())
    }
}

/// Key figures of the project: as command, report and text export of the device tags.
pub struct Statistics;

impl Plugin for Statistics {
    fn info(&self) -> Info {
        Info {
            id: "statistics".into(),
            name: Text::Borrowed(tr_const!("Project statistics")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("Key figures of the project and a list of its device tags")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.command_ctx("project_statistics", tr_const!("Key figures of the project: pages, symbols, wires, devices, parts, cables and check results"), vec![], |c, _| {
            let prj = c.project();
            Ok(figures(prj, &openecraft_analysis::checked_analysis(prj).issues).into_iter().map(|(key, _, n)| (key.to_string(), Value::from(n))).collect::<serde_json::Map<_, _>>().into())
        })
        .report("project_statistics", tr_const!("Project statistics"), |prj, an| Ok(statistics_table(prj, &an.issues)))
        .reads(&[Area::Pages, Area::Rest, Area::Issues], None, |rd| Ok(statistics_table(rd.project(&[Area::Pages, Area::Rest]), rd.issues())))
        .exporter("device_tags", tr_const!("Device tags (text)"), "txt", |prj| Ok(openecraft_core::structure::device_tags(prj).into_iter().map(|t| t + "\n").collect()));
        Ok(())
    }
}

fn statistics_table(prj: &Project, issues: &[Issue]) -> Table {
    let mut table = Table::new([tr_const!("Figure"), tr_const!("Count")]);
    for (_, title, n) in figures(prj, issues) {
        table.push(vec![openecraft_i18n::tr(title).to_string(), n.to_string()], None);
    }
    table
}

/// (JSON key, title, value) of each figure.
fn figures(prj: &Project, issues: &[Issue]) -> Vec<(&'static str, &'static str, usize)> {
    let count = |s: Severity| issues.iter().filter(|i| i.severity == s).count();
    vec![
        ("pages", tr_const!("Pages"), prj.pages.len()),
        ("symbols", tr_const!("Symbols"), prj.pages.iter().map(|p| p.symbols.len()).sum()),
        ("wires", tr_const!("Wires"), prj.pages.iter().map(|p| p.wires.len()).sum()),
        ("devices", tr_const!("Devices"), openecraft_core::structure::device_tags(prj).len()),
        ("parts", tr_const!("Parts"), prj.parts.len()),
        ("cables", tr_const!("Cables"), prj.cables.len()),
        ("errors", tr_const!("Errors"), count(Severity::Error)),
        ("warnings", tr_const!("Warnings"), count(Severity::Warning)),
    ]
}

/// A built-in command whose body works through a [`Ctx`] and so makes typed ops only
/// (listed in [`TYPED`]): the data of one `Registry::command_ctx` call.
pub struct CtxSpec {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
    pub run: fn(&mut Ctx, &Args) -> Result<Value, String>,
}

/// Registers the commands of a table of [`CtxSpec`]s.
pub fn add_ctx_commands(reg: &mut Registry, specs: &[CtxSpec]) -> Result<(), String> {
    for s in specs {
        reg.command_ctx(s.name, s.help, s.params.to_vec(), s.run);
    }
    Ok(())
}

/// The built-in commands converted to typed operations, one line per area: each is a
/// [`CtxSpec`] of its area, and a step it makes in a history never sets the pages, device rows
/// or parts whole (debug and test builds panic; `Plugins::add` refuses a listed command without
/// a context body). A new command is a `CtxSpec` entry of its area: it changes the project
/// through the `Ctx`, and its name is added here (docs/architecture.md).
/// Commands that only read ([`effect`] `Read`) are listed too: they run through a context and
/// make no step.
pub const TYPED: &[&str] = &[
    // pages
    "list_pages", "get_page", "list_cross_references", "list_sections",
    "list_page_types", "define_page_type", "set_page_type", "delete_page", "duplicate_pages", "sort_pages", "renumber_pages", "add_section", "set_section", "delete_section", "set_section_separator", "set_cross_references",
    // devices
    "add_device_part", "set_device_part_quantity", "add_accessory", "select_part", "replace_part", "remove_device_part", "replace_device_part", "add_accessories",
    // structure
    "define_structure", "remove_structure", "move_structure", "tidy_structure", "set_structure_aspects", "structure_notation", "set_structure_notation", "set_page_tree", "set_work_area", "delete_work_area",
    // wiring
    "renumber_wires", "set_wire_numbering", "mark_wire", "set_marking_scheme", "move_marking_column", "mark_mounted", "remove_old_mounting_marks", "remove_old_wiring_marks",
    // drawing
    "merge_symbol_definitions", "set_pin_connection_directions", "set_pin_designation_side", "import_ema", "set_symbol_junction_paths", "wire_settings",
    "insert_macro", "update_macro", "create_symbol_from_image", "import_eplan_symbol_definitions", "make_macro", "list_symbols", "place_symbol", "place_function", "move_placement", "remove_placement", "link_placement", "set_main_function", "replace_symbol", "list_symbol_replacements", "list_symbol_types", "copy_symbol_to_project", "copy_symbol_for_all", "replace_symbol_for_all", "set_symbol_inputs", "define_symbol_inputs", "place_part", "update_symbol", "place_pin_label", "list_points", "set_point_property", "reset_point_property", "place_contact_image", "add_wire", "connect", "update_wire",
    "add_text", "update_text", "set_shape_arrows", "set_shape_line_type", "get_shape_segments", "set_shape_point", "set_shape_segment", "set_arc_angles", "insert_shape_point", "remove_shape_point", "list_line_types", "set_line_type", "remove_line_type", "set_layer_line_type", "add_shape", "update_shape", "move_layer", "move_symbol", "rename_layer", "remove_layer", "move_items", "move_wire_end", "align_items", "distribute_items", "bring_to_front", "send_to_back", "place_interruption_texts", "copy_items", "delete_items",
    "route", "autoconnect", "preview_core_labels", "align_core_labels", "list_text_fields", "move_text", "format_text", "reset_text", "copy_text_settings", "preview_cable_definition", "apply_cable_definition", "add_cable_definition",
    "add_connection_definition", "place_definition_point", "add_t_junction", "add_corner", "add_crossing", "add_bridge", "update_connection_symbol", "list_connection_symbols",
    // plugs, potentials, single line, languages, templates, check settings, integration, racks, pre-planning, engineering, reports, lifecycle
    "check_settings", "electrical_sizing", "temperature_rise", "integration_status", "list_project_languages", "list_dictionary", "list_do_not_translate", "suggest_translations", "list_plugs", "get_plug", "get_pinout", "list_potentials", "list_racks", "list_report_blocks", "list_report_schemes", "run_report_definition", "list_report_definitions", "list_single_line", "get_template",
    "connect_flat_cable", "move_plug_pin", "sort_plug_pins", "couple_plugs", "uncouple_plugs",
    "set_potential", "delete_potential", "set_wire_defaults", "set_wire_colors", "set_wire_color_code", "delete_wire_color_code", "load_potential_preset", "list_connection_classes", "set_connection_class", "remove_connection_class",
    "single_line_to_schematic", "schematic_to_single_line", "sync_single_line",
    "set_project_languages", "set_translation", "fill_translations", "machine_translate", "collect_texts", "add_do_not_translate", "remove_do_not_translate",
    "set_template", "set_template_parameter", "set_template_formula", "remove_template_parameter", "generate_from_specification",
    "set_check", "set_message_level", "set_message_type", "accept_message", "list_check_schemes", "define_check_scheme", "use_check_scheme", "set_check_scheme_trades", "delete_check_scheme",
    "list_settings", "get_setting", "set_setting", "reset_setting",
    "list_standards", "set_standards", "pin_library_item", "copy_library_item", "remove_library_item", "set_library_master", "set_library_follow", "resolve_library_item", "adopt_standard_keys", "adopt_us_conventions",
    "set_integration_profile", "list_foreign_keys", "set_foreign_key", "remove_foreign_key", "list_import_schemes", "set_import_scheme", "remove_import_scheme", "list_export_profiles", "set_export_profile", "remove_export_profile", "import_kicad_board", "import_kicad_symbols",
    "add_rack", "mount_in_rack",
    "preplanning", "add_segment", "set_segment", "remove_segment", "plan_device", "remove_planned_device", "refine_planned_device", "create_planning_object", "set_planning_level", "refinement_diff", "apply_refinement_update", "save_segment_template", "apply_segment_template",
    "enclosure_climate", "size_wires",
    "set_report_block", "generate_report_blocks", "set_report_scheme", "remove_report_block", "define_report", "delete_report", "move_report_column", "set_report_page", "continue_report_page", "list_report_tree", "update_report_level", "delete_report_level",
    "use_successor_parts",
    // numbering
    "list_numbering_schemes", "library_items", "list_item_numbers", "set_item_number",
    // buildings, panel layout, routing
    "list_buildings", "plot", "locate", "measure", "list_cable_parts", "list_routing", "list_cables",
    "add_building", "set_building", "add_level", "set_level", "set_floor_plan", "calibrate_floor_plan", "detect_floor_plan", "trace_floor_plan", "place_on_level",
    "add_shaft", "set_shaft", "add_stair", "set_stair", "add_roof", "set_roof", "add_roof_window", "set_roof_window", "add_pv_array", "set_pv_array",
    "add_pv_string", "set_pv_string", "pv_strings", "add_site_link", "set_site_link", "set_plot", "set_reference_point", "add_earth_electrode",
    "set_earth_electrode", "set_lightning_protection", "add_air_rod", "set_air_rod",
    "place_panel_device", "place_cabinet_device", "set_auto_glands", "add_cable_glands", "add_enclosure", "set_enclosure", "bay_enclosure", "move_enclosure",
    "attach_enclosure", "set_covers", "add_cable_passage", "place_accessory", "place_mounting_plate", "add_mounting_plane", "set_mounting_plane", "remove_mounting_plane", "set_panel_item", "mount_panel_item", "add_constraint", "edit_constraint", "delete_constraint", "arrange_panel_items",
    "copy_panel_items", "group_panel_items", "save_panel_macro", "update_panel_macro", "insert_panel_macro", "enclosure_weight",
    "get_panel_points", "list_enclosures", "list_compartments", "fitting_places", "list_panel_macros", "list_mounting_planes", "list_mounting_points", "list_constraints",
    "apply_cable_part", "routing_rules", "set_laying", "installation_zones", "add_routing_path", "edit_routing_path", "add_routing_reservation", "remove_routing_object",
    "list_route_rules", "add_route_rule", "edit_route_rule", "move_route_rule", "remove_route_rule",
    "list_door_crossings", "add_door_crossing", "edit_door_crossing", "remove_door_crossing",
    "freeze_routes", "show_route", "lay_route", "add_control_point", "move_control_point", "remove_control_point", "set_route_slant", "set_route_automatic", "follow_route", "stack_route", "strip_cable", "set_cable_shield", "add_cable", "set_cable", "move_cable_core", "list_cable_cores", "assign_core", "set_core_spare", "add_shield", "remove_shield", "set_core_values", "unused_cores", "select_line", "generate_lines",
    // process, rooms, harnesses, sheets, plc
    "get_plc_points", "get_plc_hardware", "list_device_descriptions", "list_hoses", "list_fluid_nets", "list_fluid_groups", "list_electro_fluid", "list_pct_loops", "list_rooms", "list_frames", "list_title_blocks", "list_page_templates", "list_reference_drawings",
    "set_fluid_port_role", "set_fluid_defaults", "configure_hose", "set_fluid_group", "delete_fluid_group", "link_fluid_device", "sync_electro_fluid",
    "set_pct_loop", "delete_pct_loop",
    "add_room", "set_room", "set_room_outline", "set_room_wall", "add_inner_wall", "set_inner_wall", "place_in_room", "add_wall_profile", "add_wall_opening",
    "set_wall_opening", "mount_on_wall", "add_pipe_run",
    "list_harnesses", "harness_data", "harness_topology", "store_harness_topology", "clear_harness_topology", "set_harness_node", "set_harness_segment", "set_harness_protection", "set_harness_fixing",
    "set_harness_end", "set_harness_part",
    "set_frame", "delete_frame", "set_reference_drawing", "delete_reference_drawing", "insert_reference_drawing", "update_reference_drawing", "set_default_frame", "set_title_block", "rename_title_block", "delete_title_block", "set_default_title_block", "set_cover_logo", "set_stamp",
    "save_page_template", "delete_page_template", "copy_page_template", "edit_cover_layout",
    "set_plc_channel", "configure_plc_hardware", "set_station", "remove_station", "set_plc_card", "set_rack", "remove_rack", "set_bus_system", "set_bus_port", "remove_bus_port", "connect_ports", "create_bus_cables",
    "disconnect_port", "import_automationml",
    // regions
    "list_regions", "get_regions_at", "add_region", "update_region", "delete_region",
    // terminals
    "list_strips", "add_strip", "add_spare_terminal", "get_strip", "set_terminal", "set_jumper_kind", "set_strip", "move_terminal", "renumber_strip", "renumber_jumpers",
    // config, device boxes, devices
    "list_macro_boxes", "get_configuration", "list_device_boxes", "list_devices", "list_placements", "list_accessories", "list_unplaced",
    "set_option", "delete_option", "add_rule", "delete_rule", "add_device_box", "update_device_box", "show_device_pins", "add_device_connections", "update_device_connection",
    "rename_device", "delete_device", "rename_symbol_device", "renumber_devices", "device_tags", "next_device_tag",
    "open_templates", "unpaired_functions", "place_open_template",
    // electrical, field, grid, installation
    "short_circuit", "load_calculation", "emc_check", "verify_project", "plan_symbols", "list_breakers", "list_circuits",
    "electrical_settings", "coordination_table", "inspection_report", "safety_functions", "rule_sets", "field_add_node", "field_add_segment", "field_edit_segment", "field_place", "field_add_outline", "field_route",
    "field_add_bond", "field_add_accessory", "field_remove", "field_rules", "field_plan", "grid_settings", "import_grid_profiles",
    "grid_operators", "grid_requirements", "export_grid_profiles", "module_fill", "plan_meter_cabinet", "generate_meter_cabinet",
    "add_installation_plan_pages", "place_circuit_device", "write_circuit_cables", "set_plan_symbol", "list_knx_devices", "number_knx_addresses",
    // management, manufacturing, pages, panel checks
    "share_link", "list_subprojects", "list_model_options", "check_project_data", "compare_projects", "revision_changes", "set_revision_marking", "edit_revision", "delete_revision", "revision_index", "set_revision_index_scheme", "checkpoint", "verify_incoming", "discard_subproject", "define_model_option", "remove_model_option", "assign_model_option", "unassign_model_option", "restore_lost_content", "set_model_option",
    "set_accept_properties_from_macros", "apply_model_options", "compress_project", "remove_resolved_state", "set_cnc_machine", "machining_strategy", "add_copper_bar", "remove_copper_bar", "copper_bar_rules",
    "import_enclosure_configuration", "configure_enclosure", "manufacturing_handoff", "production_feedback", "calibrate_machines", "set_page", "set_model_view",
    "cnc_machines", "machining_plan", "cnc_program", "copper_bars", "copper_bar_program", "export_enclosure_configuration", "production_status", "place_copper_bar",
    "check_panel", "panel_thermal", "panel_rules", "set_collision_rule", "set_item_class", "set_enclosure_elevation", "set_enclosure_site",
    // library
    "list_library_items", "pin_library_revision",
    // lighting
    "list_lighting", "list_lighting_uses", "set_room_lighting", "set_luminaire", "set_part_photometry", "calculate_lighting", "estimate_luminaires", "arrange_luminaires",
    "add_furniture", "set_furniture", "delete_furniture", "add_task_area", "set_task_area", "delete_task_area", "add_observer", "set_observer", "delete_observer",
    "add_escape_route", "set_escape_route", "delete_escape_route", "calculate_emergency_lighting", "set_glazing", "set_blind", "calculate_daylight", "set_daylight", "calculate_with_daylight",
    "sun_position", "calculate_daylight_at_moment", "set_weather", "calculate_daylight_year",
    // simulation
    "simulate", "list_simulation_devices", "list_plc_backends", "list_simulation_scenarios", "get_plc_program", "list_simulation_motions",
    "set_simulation_scenario", "delete_simulation_scenario", "set_plc_program", "set_simulation_options", "set_simulation_motion", "delete_simulation_motion",
    // properties
    "list_function_parts", "list_property_definitions", "eval_format", "check_format", "query_property", "get_properties", "list_function_definitions",
    "list_property_schemes", "list_unused_property_schemes",
    "rename_cable", "define_property", "define_replacement_table", "remove_replacement_table", "rename_property", "remove_property_definition",
    "set_properties", "reset_property", "freeze_property", "set_protection", "set_project_defaults", "remove_disallowed_values", "define_function", "remove_function_definition",
    "assign_function_definition", "save_property_scheme", "rename_property_scheme", "apply_property_scheme", "edit_property_schemes", "arrange_symbol_text",
    "set_default_property_scheme", "place_property", "remove_placed_property", "reset_placed_property",
    // structure, tables, wiring
    "list_structure", "list_structure_boxes", "list_type_designations", "list_letter_classes", "list_letter_codes", "trace_wire_routes", "list_connections", "list_nets", "find", "wiring_list", "harness_nailboard", "marking_schemes", "mounting_list", "terminations",
    "rename_structure", "set_letter_code", "add_structure_box", "update_structure_box", "replace_text", "table_set", "table_replace", "set_termination", "set_ferrule_length", "set_ferrules",
    "exchange_connection_ends", "set_connection_point_end",
    // views
    "define_view", "delete_view",
    // records of plugins
    "list_record_kinds", "list_records", "set_record", "delete_record",
    // stored scripts
    "list_scripts", "define_script", "delete_script",
    // statistics
    "project_statistics",
];

/// Info of a built-in plugin, with the version of this crate.
pub fn info(id: &str, name: &'static str, description: &'static str) -> Info {
    Info { id: id.into(), name: Text::Borrowed(name), version: env!("CARGO_PKG_VERSION").into(), description: Text::Borrowed(description) }
}

#[cfg(test)]
mod tests;
