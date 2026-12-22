//! Extension API of OpenECraft. A [`Plugin`] adds commands, checks, reports,
//! exporters, importers, letter code schemes, views, prompts for AI assistants and device
//! models of the simulation to a [`Registry`]; the front ends (editor, command line, MCP server) take
//! them from [`Plugins`], so every extension is available everywhere.
//!
//! Plugins are Rust types compiled in (the built-in ones: [`builtin`]) or external
//! programs that answer JSON requests on stdin / stdout ([`external`], see
//! `docs/plugins.md`). The extension vocabulary itself (registry kinds, parameters,
//! tables) lives in `openecraft_core::{ext, params, table}` and is re-exported here.

pub mod builtin;
pub mod external;
mod host;
pub mod output;
pub mod prevent;

/// Typed parameters of commands (`openecraft_core::params`).
pub mod params {
    pub use openecraft_core::params::*;
}

pub use host::{accepted_check, run_check, run_checks, Batch, DynamicBatch, run_checks_in, run_checks_until, tell, Loaded, Origin, Plugins, ReportList, Told, PLUGIN_PATH_VAR, START_REVISION};
pub use openecraft_core::ext::{title, PlcBackend, PlcKind, Check, CheckRun, Command, Effect, EventHandler, EventStep, Export, Exported, Exporter, Imported, Importer, LetterScheme, Merger, PluginPane, ProjectEvent, Prompt, Reads, Registry, Report, ReportStep, ReportSteps, RibbonButton, RunScope, Scope, StepReads, Subscription, Translator};
pub use openecraft_core::charset::{Changed, Charset};
pub use openecraft_core::engine::Ctx;
/// The kinds of the errors of commands (`locked`, `not_found`, …): a command names one with [`coded`], a front end reads it with [`kind_of`].
pub use openecraft_core::error_kind::{coded, kind_of, ErrorKind};
pub use openecraft_core::simulation::models::{Declared as DeclaredDeviceModel, Model as DeviceModel};
pub use openecraft_core::table::Table;
pub use params::{optional, optional_values, param, param_values, Args, Kind, Param, Text, Values};

use serde::{Deserialize, Serialize};

/// Version of the API; external plugins declare the one they were written for.
pub const API_VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Info {
    /// Unique, snake_case.
    pub id: String,
    pub name: Text,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: Text,
}

pub trait Plugin {
    fn info(&self) -> Info;

    /// Adds the plugin's extensions.
    fn register(&self, reg: &mut Registry) -> Result<(), String>;
}

/// Names the creator of a project a command makes new, as the editor does without a
/// project server: the override identity, else the account name (`settings::sign_new`).
/// Every command that makes a new project calls it.
pub fn sign_new_project(prj: &mut openecraft_core::model::Project) {
    openecraft_core::settings::sign_new(prj, &[]);
}

/// Name rule of plugin ids, commands, checks, reports and exporters.
pub fn is_snake_case(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
