//! Data of `crate::functions` that the project file holds (see `docs/architecture.md`).


use openecraft_parts::FnKind;
use super::properties::Values;
use serde::{Deserialize, Serialize};

/// A function definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct FunctionDef {
    pub key: String,
    /// English name of a built-in definition, the name of a project one.
    pub name: String,
    pub category: FnCategory,
    /// Kind in the function templates of parts.
    pub kind: FnKind,
    /// Identifying letter of new devices (IEC 81346-2).
    pub letter: String,
    /// Default symbol (library key).
    pub symbol: String,
    /// Connection point designations separated by blanks; empty: the symbol's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pins: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Item number given in the project (roadmap 3.7); empty: none, a built-in definition's is
    /// derived (`crate::functions::number`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// Default property values of objects with this definition.
    #[serde(skip_serializing_if = "Values::is_empty")]
    pub defaults: Values,
    /// Placement scheme applied when the definition is assigned.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme: String,
    /// Pairs of connection points the current passes through, separated by blanks, the
    /// two designations of a pair joined by `:` (a direct energy meter: `1:2 3:4 5:6 N:N'`);
    /// the trace of the electrical calculations follows those of meters and generic functions,
    /// the potential those of every function that passes it on (the poles of a circuit breaker:
    /// `pass_potential`). Empty: none; `None`: a built-in
    /// definition other than the energy meters (which carry theirs), a copy of one, or one
    /// stored before the field: it takes those of the built-in definition of the symbol it is
    /// placed on, which name the labels of that symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
    /// The potential continues through the poles of the function (1 → 2, 3 → 4 …, N → N',
    /// the pairs the current passes through of a meter): a connection without a potential
    /// of its own takes the one on the other side of the pole, with its wire colour and
    /// cross-section. `None`: as the kind has it (`functions::passes_potential_by_default`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_potential: Option<bool>,
    /// A circuit breaker with a residual current release (RCBO): the residual current device of
    /// its own circuit (`functions::residual_release`). `None`: as the built-in definition of
    /// its symbol has it, also in a definition stored before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residual_release: Option<bool>,
    #[serde(skip)]
    pub builtin: bool,
}

impl FunctionDef {
    /// Tells a 4-pole main switch from a 3-pole one by the connection points of the definition,
    /// else of its symbol: both are stored under one name ([`FnKind::for_points`]).
    pub fn settle_kind(&mut self, symbols: &crate::symlib::Symbols) {
        self.kind = self.settled_kind(symbols);
    }

    /// The kind [`FunctionDef::settle_kind`] gives, also for a definition of a project read
    /// without [`crate::model::Project::normalize`] (the checks of a web page's worker).
    pub fn settled_kind(&self, symbols: &crate::symlib::Symbols) -> FnKind {
        if self.kind != FnKind::Disconnector3 {
            return self.kind;
        }
        let symbol = if self.pins.trim().is_empty() { symbols.get(&self.symbol) } else { None };
        match symbol {
            Some(sym) => self.kind.for_points(sym.pins.iter().map(|p| p.label)),
            None => self.kind.for_points(self.pins.split_whitespace()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FnCategory {
    Relays,
    Contacts,
    Switches,
    Sensors,
    Protection,
    Motors,
    Drives,
    Signal,
    Measuring,
    PowerSupply,
    Installation,
    Terminals,
    Plugs,
    Plc,
    Passive,
    Semiconductors,
    BlackBox,
    Potentials,
    Fluid,
    Process,
    #[default]
    General,
}
