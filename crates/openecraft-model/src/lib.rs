//! The data model of an OpenECraft project: pages, symbols, devices, structure, properties, the object engine and the undo history; no UI, no analysis
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

pub use openecraft_base::{format_lang, formula, fsys, geom, issue, item_number, keywords, parallel, params, phases, qr, raster, sexpr, sort_key, table, text_height, ttf, units, uuid, wallscan, xlsx, xml, zip};

pub mod allocation;
pub mod block_format;
pub mod changes;
pub mod checks;
pub mod devdesc;
pub mod document;
pub mod draw;
pub mod engine;
pub mod frame;
pub mod functions;
pub mod graphics;
pub mod history;
pub mod identity;
pub mod item_schemes;
pub mod maintenance;
pub mod model;
pub mod mounting;
pub mod names;
pub mod objectid;
pub mod options;
pub mod parts;
pub mod placements;
pub mod points;
pub mod properties;
pub mod props;
pub mod representation;
pub mod schema;
pub mod sections;
pub mod settings;
pub mod settings_scheme;
pub mod snap_lines;
pub mod solidcraft;
pub mod structure;
pub mod symbols;
pub mod symlib;
pub mod text;
pub mod text_sizes;
pub mod translation;
pub mod us;
pub mod working_copy;
