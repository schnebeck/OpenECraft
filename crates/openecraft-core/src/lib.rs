//! Headless project model of OpenECraft, shared by the editor and the command line /
//! MCP front end: pages, symbols, devices, netlist, checks, reports, panel layout and
//! the SVG / DXF export. Contains no UI code. PDF, DWG and the 3D exchange files are in
//! `openecraft-formats`.
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

// The tests run on many threads at once, which the allocator of Windows serialises:
// with mimalloc they run side by side.
#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub use openecraft_base::{
    charset, error_kind, format_lang, formula, fsys, geom, issue, item_number, keywords, parallel, params, phases, qr, raster, sexpr, sort_key, table, text_height, ttf, units, uuid, wallscan, xlsx, xml, zip,
};
pub use openecraft_design::{bill, cabledef, climate, conndef, device_boxes, dxf_header, electrical, electrofluid, fluid, harness, index, installation, interchange, letter_codes, lighting, line, loads, macro_boxes, macros, manufacturing, netlist, ops, panel, placement_ops, plc, plc_hw, plugs, potentials, production, protection, references, routing, routing3d, rules, shortcircuit, sizing, strips, structure_boxes, wirenum};
pub use openecraft_model::{allocation, block_format, changes, checks, devdesc, document, draw, engine, frame, functions, graphics, history, identity, item_schemes, maintenance, model, mounting, names, objectid, options, parts, placements, points, properties, props, representation, schema, sections, settings, settings_scheme, snap_lines, solidcraft, structure, symbols, symlib, text, text_sizes, translation, us, working_copy};

pub mod archive;
pub mod assembly;
pub mod arrange;
pub mod collab;
pub mod compare;
pub mod config;
pub mod cover;
pub mod cross_select;
pub mod analysis;
pub mod dxf;
pub mod emc;
pub mod ext;
pub mod field;
pub mod export3d;
pub mod exporters;
pub mod forms;
pub mod grid;
pub mod grips;
pub mod inspection;
pub mod item_numbers;
pub mod dxf_geometry;
pub mod ref_drawing;
pub mod design_spec;
pub mod marking;
pub mod modelview;
pub mod numbering;
pub mod page_templates;
pub mod nailboard;
pub mod page_select;
pub mod preplanning;
pub mod pinout;
pub mod plotstyle;
pub mod process;
pub mod project_copy;
pub mod project_templates;
pub mod project_wizard;
pub mod projects;
pub mod render;
pub mod report_blocks;
pub mod report_queries;
pub mod review;
pub mod revision;
pub mod safety;
pub mod search;
pub mod page_tree;
pub mod share;
pub mod sample;
pub mod simulation;
pub mod singleline;
pub mod spatial;
pub mod storage;
pub mod store;
pub mod subproject;
pub mod transfer;
pub mod svg;
pub mod symbol_image;
pub mod tables;
pub mod text_fields;
pub mod verify;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
pub mod unplaced;
pub mod wiring;
