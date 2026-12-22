//! Data of `crate::symlib` that the project file holds (see `docs/architecture.md`).

use crate::geom::P;
use crate::symbols::{Func, LabelSide, Prim, SymbolDomain, PortKind};
use openecraft_parts::Shared;
use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};
use std::collections::BTreeMap;
use crate::sort_key;
use openecraft_i18n::tr_fmt;

/// Snapshots share the symbol drawings until an editor changes the library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SymbolList(Shared<Vec<UserSymbol>>);

impl SymbolList {
    pub fn same_snapshot(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

impl Deref for SymbolList {
    type Target = Vec<UserSymbol>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl SymbolList {
    /// The symbols of `library` in the order the Insert center shows them: those with a sort key
    /// by key, then the others by name.
    pub fn library_order(&self, library: &str) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.len()).filter(|&i| self[i].library == library).collect();
        order.sort_by(|&a, &b| order_cmp(&self[a], &self[b]));
        order
    }

    /// Moves the symbol `key` before `before`, another symbol of its library (None: to the end of
    /// it). Only sort keys change: the first move in a library keys its symbols in their order.
    pub fn move_symbol(&mut self, key: &str, before: Option<&str>) -> Result<(), String> {
        let find = |k: &str| self.iter().position(|s| s.key == k).ok_or_else(|| tr_fmt!("No symbol {} in the project", k));
        let me = find(key)?;
        let library = self[me].library.clone();
        let before = match before {
            Some(b) => {
                let i = find(b)?;
                if self[i].library != library {
                    return Err(tr_fmt!("{} is not in the library {} of {}", b, library, key));
                }
                Some(i)
            }
            None => None,
        };
        let order = self.library_order(&library);
        let mut keys: Vec<String> = order.iter().map(|&i| self[i].sort_key.clone()).collect();
        let at = |i: usize| order.iter().position(|&o| o == i);
        sort_key::place(&mut keys, at(me).unwrap_or_default(), before.and_then(at));
        let list: &mut Vec<UserSymbol> = self;
        for (&i, k) in order.iter().zip(keys) {
            list[i].sort_key = k;
        }
        Ok(())
    }

    /// Where Move up and Move down put the symbol `key` among the `shown` ones of its library, which
    /// may lack some (a search): right before the one shown above it, right after the one below.
    /// The symbol and the one to put it before (None: the end); None when it cannot move that way.
    pub fn move_step(&self, key: &str, shown: &[&str], up: bool) -> Option<(String, Option<String>)> {
        let at = shown.iter().position(|k| *k == key)?;
        if up {
            let above = *shown.get(at.checked_sub(1)?)?;
            return Some((key.to_string(), Some(above.to_string())));
        }
        let below = *shown.get(at + 1)?;
        let order = self.library_order(&self.iter().find(|s| s.key == below)?.library);
        let next = order.iter().position(|&i| self[i].key == below)? + 1;
        Some((key.to_string(), order.get(next).map(|&i| self[i].key.clone())))
    }
}

impl UserSymbol {
    /// Becomes `new`, its definition read again, and keeps its place in the library it stays in
    /// and the item number the project gave it when `new` brings none (roadmap 3.7).
    pub fn replace_with(&mut self, mut new: UserSymbol) {
        if new.library == self.library {
            new.sort_key = std::mem::take(&mut self.sort_key);
        }
        if new.number.is_empty() {
            new.number = std::mem::take(&mut self.number);
        }
        *self = new;
    }
}

/// Whether the shipped symbol file of `key` in the standard `standard` has the ID a project file of
/// the key gets (roadmap 3.32): in `iec` and `general`, unless the other of the two draws the key.
pub fn shipped_file_has_project_id(standard: &str, key: &str) -> bool {
    let plain = |s: &str| s == "general" || s == "iec";
    plain(standard) && !crate::symbols::standards_of(key).into_iter().any(|other| other != standard && plain(other))
}

/// The order of two symbols of a library: by sort key, those without one after, by name.
pub fn order_cmp(a: &UserSymbol, b: &UserSymbol) -> std::cmp::Ordering {
    (a.sort_key.is_empty(), &a.sort_key).cmp(&(b.sort_key.is_empty(), &b.sort_key)).then_with(|| crate::model::natural_cmp(&a.name, &b.name)).then_with(|| a.key.cmp(&b.key))
}

impl DerefMut for SymbolList {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.make_mut()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSymbol {
    pub key: String,
    /// Fingerprint of the last imported EMA definition; used to preserve local edits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ema_revision: Option<String>,
    /// Stable source identifiers and vendor properties retained by importers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_data: Option<Shared<serde_json::Value>>,
    /// The key of the built-in symbol this one is a copy of (empty: none): the Insert center lists it beside that one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub based_on: String,
    pub name: String,
    /// Library (group in the symbol list), e.g. the company name.
    pub library: String,
    /// Place among the symbols of its library, a key of `sort_key`; empty: after the keyed
    /// ones, by name (roadmap 2.15).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sort_key: String,
    /// Item number given in the project (roadmap 3.7, `crate::item_schemes`); empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// Identifying letter(s) for new device tags.
    pub letter: String,
    /// Letter-code class of its devices (`crate::letter_codes`); empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    pub func: Func,
    pub domain: SymbolDomain,
    /// A single-line representation: one drawn point stands for the conductors of all
    /// poles (`crate::singleline`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub single_line: bool,
    /// Direction and signal of a PLC connection point without channels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plc_point: Option<crate::symbols::PlcPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plc_channel: Option<crate::symbols::PlcChannel>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plc_channels: Vec<crate::symbols::PlcChannelDef>,
    pub default_label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default_function_text: String,
    /// Initial editable instance properties for new placements.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub default_values: BTreeMap<String, String>,
    pub auto_number: bool,
    pub show_tag: bool,
    pub show_pin_labels: bool,
    pub prims: Vec<Prim>,
    pub pins: Vec<UserPin>,
    /// Explicit fluid port functions by zero-based pin index; absent = infer from designation.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fluid_ports: BTreeMap<usize, PortKind>,
    /// Allowed side contacts in local coordinates: up 1, right 2, down 4, left 8.
    /// Absent entries accept every direction; saved wire endpoints always attach.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pin_directions: BTreeMap<usize, u8>,
    /// Side the automatic placement tries first for a connection point designation,
    /// by zero-based pin index, in the symbol's own orientation; absent: the usual order.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pin_label_sides: BTreeMap<usize, LabelSide>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub directed_junction: bool,
    /// Pins that are connected inside the symbol (terminals).
    pub bridges: Vec<(usize, usize)>,
    /// Category of the Insert center; absent: from `domain` and `single_line` (shipped symbols
    /// name theirs, roadmap 3.32).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<crate::symbols::Category>,
    /// Kind of function it stands for (parts and function templates).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function_kind: Option<openecraft_parts::FnKind>,
    /// A hand-operated switch that stays in its position ([`crate::symbols::latching`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub latching: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPin {
    pub pos: P,
    /// Default connection point designation.
    pub label: String,
    /// Internal bridge attachment rather than a physical device connection point.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
}

impl super::Project {
    /// Resolve the single Insert center entry for a standalone channel macro.
    /// Its individual definitions still supply the distinct pin locations and graphics.
    pub fn next_picker_symbol(&self, key: &str) -> Option<&'static str> {
        let def = self.symbol(key)?;
        let Some(c) = &def.plc_channel else { return Some(def.key) };
        let card = self.latest_imported_card(&c.family, None);
        let used: std::collections::HashSet<_> = self
            .pages
            .iter()
            .flat_map(|page| &page.symbols)
            .filter(|s| Some(s.tag.as_str()) == card)
            .filter_map(|s| {
                let d = self.symbol(&s.sym)?;
                let point = d.plc_channel.as_ref().filter(|point| point.family == c.family)?;
                Some((point.input, point.index))
            })
            .collect();
        let next = self
            .symbols
            .iter()
            .filter_map(|s| {
                let point = s.plc_channel.as_ref().filter(|point| point.family == c.family)?;
                Some(((used.contains(&(point.input, point.index)), point.index), s))
            })
            .min_by_key(|(order, _)| *order)?
            .1;
        self.symbol(&next.key).map(|d| d.key)
    }

    pub fn latest_imported_card(&self, family: &str, article: Option<&str>) -> Option<&str> {
        self.pages
            .iter()
            .flat_map(|pg| &pg.symbols)
            .filter(|s| article.is_none_or(|number| self.devices.get(&s.tag).is_some_and(|d| d.parts.iter().any(|p| p.number == number))))
            .filter(|s| self.symbol(&s.sym).is_some_and(|d| d.plc_channel.as_ref().is_some_and(|c| c.family == family)))
            .max_by_key(|s| s.id)
            .map(|s| s.tag.as_str())
    }

    pub fn channel_placed(&self, card: &str, family: &str, input: bool, index: u16) -> bool {
        self.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| s.tag == card).any(|s| {
            self.symbol(&s.sym).is_some_and(|d| d.plc_channel.as_ref().is_some_and(|c| c.family == family && c.input == input && c.index == index))
        })
    }
}

#[cfg(test)]
mod tests;
