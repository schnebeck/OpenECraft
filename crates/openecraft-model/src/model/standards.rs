//! The standards of a project (roadmap 3.6, ADR 0006): an ordered list, first match wins
//! down to General. The project's own fields (`forms.frames`, `layout.macros`,
//! `page_templates`, `plot_table`) are the items of General; [`Standards::libraries`] holds
//! those of the other standards. Every lookup of an item of a kind a standard can hold
//! ([`HELD`]) walks the list ([`Project::resolve_with`]): the kind's own list if it has one,
//! else the project's, always ending at General. An item can be pinned to a standard of
//! that list: its key then resolves from that standard while it has the item, whatever
//! stands in front of it.
//!
//! Only the kinds of [`HELD`] can be held by a standard yet: each is read through the
//! standards on every path (lists, lookups, checks), and an edit of General's item refuses
//! one a standard shadows ([`Project::refuse_shadowed`]). Symbols ([`SHIPPED`]) are resolved
//! through the list as well, but the standards other than General that draw them are the
//! ones shipped with the program (`iec`, `nfpa`, `ch`, roadmap 3.32), not libraries of the
//! project ([`Project::symbol_standard`]). The other library kinds ([`KINDS`]) stay
//! General's alone.

use super::frame::PlotFrame;
use super::graphics::PlotTable;
use super::page_templates::PageTemplate;
use super::panel::PanelMacro;
use super::extra::Extra;
use super::{Page, Project, SymbolInst};
use crate::symlib::SymbolStandards;
use openecraft_i18n::tr_fmt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The standard that holds what is the same everywhere; it ends every list.
pub const GENERAL: &str = "general";
/// The key of a kind that is one item (the plot style table).
pub const ONE: &str = "project";

/// The kinds of library items, as `Project::library_keys` and the library files name them.
pub const KINDS: [&str; 26] = [
    "part",
    "symbol",
    "title_block",
    "plot_frame",
    "macro",
    "report_scheme",
    "property_scheme",
    "function_definition",
    "property",
    "table",
    "page_template",
    "layer",
    "report_form",
    "rule_set",
    "plot_style_table",
    "dictionary",
    "labeling_scheme",
    "page_type",
    "report_definition",
    "check_scheme",
    "view_definition",
    "revision_style",
    "import_scheme",
    "export_profile",
    "revision_index_scheme",
    "segment_definition",
];

/// The kinds a standard other than General can hold: every path reads them through the
/// standards. The other kinds of [`KINDS`] are General's alone for now.
pub const HELD: [&str; 4] = ["plot_frame", "macro", "page_template", "plot_style_table"];

/// The kinds a project's list resolves whose standards other than General are shipped with
/// the program, read only: the symbols (`symbols::drawing`).
pub const SHIPPED: [&str; 1] = ["symbol"];

/// The standards of a project and the items of those other than General.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Standards {
    /// The standards in front of General, first match wins (`["acme", "nfpa"]`); empty: General alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// Kinds with a list of their own (the client's plot frames before IEC), by kind; an
    /// empty list: General alone.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub kinds: BTreeMap<String, Vec<String>>,
    /// Items pinned to a standard of their kind's list, by kind and key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pins: BTreeMap<String, BTreeMap<String, String>>,
    /// Library items a library sync keeps at the project's revision (roadmap 3.8), by kind:
    /// their library IDs. Any library kind, not only [`HELD`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub revision_pins: BTreeMap<String, BTreeSet<String>>,
    /// The items of the standards other than General, by standard.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub libraries: BTreeMap<String, Library>,
    /// The master library of a standard, by standard: a folder of the company of the same
    /// layout whose newer items the editor offers to take (roadmap 3.5); General's only for now.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub masters: BTreeMap<String, String>,
    /// The standards whose master library the project follows (roadmap 3.8): the items newer in
    /// the master are taken without asking; the others' are offered.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub followed: BTreeSet<String>,
    /// Fields this version does not know, kept as they are.
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

/// Names Windows gives to devices, which no folder can have (also with an extension).
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

impl Standards {
    pub fn is_default(&self) -> bool {
        *self == Standards::default()
    }

    /// The folder of the master library of `standard`, if it has one.
    pub fn master(&self, standard: &str) -> Option<&str> {
        self.masters.get(standard).map(|m| m.trim()).filter(|m| !m.is_empty())
    }

    /// Whether the project follows the master library of `standard`: it has one, and its newer
    /// items are taken without asking ([`Standards::followed`]).
    pub fn follows(&self, standard: &str) -> bool {
        self.followed.contains(standard) && self.master(standard).is_some()
    }

    /// Whether a standard other than General can hold items of `kind` ([`HELD`]).
    pub fn holds_kind(kind: &str) -> bool {
        HELD.contains(&kind)
    }

    /// Whether the keys of `kind` resolve through a list of standards: the kinds of [`HELD`]
    /// and of [`SHIPPED`].
    pub fn lists_kind(kind: &str) -> bool {
        HELD.contains(&kind) || SHIPPED.contains(&kind)
    }

    /// The name of a standard as lists and folders hold it: trimmed and in lower case;
    /// `None` for an empty one or one no folder can have on every system: characters other
    /// than ASCII letters, digits, `_`, `-` and `.` (so that no two spellings of one name
    /// make two standards), a dot at either end, the device names of Windows.
    pub fn name(text: &str) -> Option<String> {
        let name = text.trim().to_ascii_lowercase();
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
        let stem = name.split('.').next().unwrap_or_default();
        let numbered = |d: &str| stem.strip_prefix(d).is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()));
        let device = DEVICES.contains(&stem) || numbered("com") || numbered("lpt");
        let dots = name.starts_with('.') || name.ends_with('.');
        (!name.is_empty() && !dots && !device && name.chars().all(fits)).then_some(name)
    }

    /// Brings the names of a file or a plugin (`ACME`, ` iec `) to the form the commands use
    /// ([`Standards::name`]): the lists keep each name once and drop names no folder can have,
    /// pins to such a name go, and libraries whose names meet are merged (the items of the first
    /// win). A library under a name no folder can have keeps it: no list names it, so it is not
    /// used, nor is one under `general` (General's items are the project's own fields).
    pub fn normalize_names(&mut self) {
        fn fix(list: &mut Vec<String>) {
            let mut out: Vec<String> = Vec::with_capacity(list.len());
            for name in list.iter().filter_map(|n| Standards::name(n)) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
            *list = out;
        }
        fix(&mut self.order);
        self.kinds.values_mut().for_each(fix);
        for pins in self.pins.values_mut() {
            pins.retain(|_, standard| Standards::name(standard).map(|name| *standard = name).is_some());
        }
        self.pins.retain(|_, pins| !pins.is_empty());
        if self.libraries.keys().any(|name| Standards::name(name).is_some_and(|n| n != *name)) {
            for (name, library) in std::mem::take(&mut self.libraries) {
                let name = Standards::name(&name).unwrap_or(name);
                match self.libraries.get_mut(&name) {
                    Some(first) => first.absorb(library),
                    None => {
                        self.libraries.insert(name, library);
                    }
                }
            }
        }
    }

    /// The list a lookup of `kind` walks: the kind's own, else the project's, each standard
    /// once and General last.
    pub fn list(&self, kind: &str) -> Vec<&str> {
        let own = self.kinds.get(kind).unwrap_or(&self.order);
        let mut out: Vec<&str> = Vec::with_capacity(own.len() + 1);
        for s in own.iter().map(String::as_str).filter(|s| *s != GENERAL) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out.push(GENERAL);
        out
    }

    /// The standard the item `key` of `kind` is pinned to, while that standard is in the
    /// kind's list: a pin to one outside it counts for nothing.
    pub fn pin(&self, kind: &str, key: &str) -> Option<&str> {
        let pin = self.pins.get(kind)?.get(key).map(String::as_str)?;
        self.list(kind).contains(&pin).then_some(pin)
    }
}

/// The items of one standard other than General, by kind; the fields have the names of
/// the kinds ([`HELD`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plot_frame: Vec<PlotFrame>,
    #[serde(rename = "macro", skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<PanelMacro>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_template: Vec<PageTemplate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot_style_table: Option<PlotTable>,
    /// Kinds and fields this version does not know (items of a kind a newer version lets a
    /// standard hold), kept as they are.
    #[serde(flatten, skip_serializing_if = "Extra::is_empty")]
    pub extra: Extra,
}

impl Library {
    /// Whether the standard holds no item (nor anything this version does not know).
    pub fn is_empty(&self) -> bool {
        let Library { plot_frame, macros, page_template, plot_style_table, extra } = self;
        plot_frame.is_empty() && macros.is_empty() && page_template.is_empty() && plot_style_table.is_none() && extra.is_empty()
    }

    /// Takes the items of `other` whose keys this library does not have.
    fn absorb(&mut self, other: Library) {
        fn add<T>(list: &mut Vec<T>, more: Vec<T>, key: impl Fn(&T) -> &str) {
            for item in more {
                if !list.iter().any(|x| key(x) == key(&item)) {
                    list.push(item);
                }
            }
        }
        add(&mut self.plot_frame, other.plot_frame, |f| &f.name);
        add(&mut self.macros, other.macros, |m| &m.name);
        add(&mut self.page_template, other.page_template, |t| &t.name);
        if self.plot_style_table.is_none() {
            self.plot_style_table = other.plot_style_table;
        }
        if self.extra.is_empty() {
            self.extra = other.extra;
        }
    }

    pub fn shelf(&self) -> Shelf<'_> {
        Shelf { plot_frame: &self.plot_frame, macros: &self.macros, page_template: &self.page_template, plot_style_table: self.plot_style_table.as_ref() }
    }
}

/// The items of one standard, borrowed: General's from the project's fields, the others'
/// from their [`Library`].
#[derive(Clone, Copy)]
pub struct Shelf<'a> {
    pub plot_frame: &'a [PlotFrame],
    pub macros: &'a [PanelMacro],
    pub page_template: &'a [PageTemplate],
    pub plot_style_table: Option<&'a PlotTable>,
}

impl<'a> Shelf<'a> {
    /// The keys of the items by kind ([`HELD`], in that order); an empty key is no item's.
    pub fn keys(&self) -> [(&'static str, Vec<&'a str>); 4] {
        fn names<T>(list: &[T], key: impl Fn(&T) -> &str) -> Vec<&str> {
            list.iter().map(key).filter(|k| !k.is_empty()).collect()
        }
        [
            ("plot_frame", names(self.plot_frame, |f| &f.name)),
            ("macro", names(self.macros, |m| &m.name)),
            ("page_template", names(self.page_template, |t| &t.name)),
            ("plot_style_table", self.plot_style_table.iter().map(|_| ONE).collect()),
        ]
    }

    /// Whether the standard has the item `key` of `kind`.
    pub fn has(&self, kind: &str, key: &str) -> bool {
        fn any<T>(list: &[T], key: &str, of: impl Fn(&T) -> &str) -> bool {
            !key.is_empty() && list.iter().any(|x| of(x) == key)
        }
        match kind {
            "plot_frame" => any(self.plot_frame, key, |f| &f.name),
            "macro" => any(self.macros, key, |m| &m.name),
            "page_template" => any(self.page_template, key, |t| &t.name),
            "plot_style_table" => key == ONE && self.plot_style_table.is_some(),
            _ => false,
        }
    }

    /// Whether the standard has any item of `kind`.
    pub fn holds(&self, kind: &str) -> bool {
        match kind {
            "plot_frame" => !self.plot_frame.is_empty(),
            "macro" => !self.macros.is_empty(),
            "page_template" => !self.page_template.is_empty(),
            "plot_style_table" => self.plot_style_table.is_some(),
            _ => false,
        }
    }
}

/// Where a key resolved from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved<'a> {
    pub standard: &'a str,
    /// The item is pinned to its standard.
    pub pinned: bool,
}

/// An item of a standard further down the list ([`Project::lower_standard_items`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lower<'a> {
    pub kind: &'static str,
    pub key: String,
    pub standard: &'a str,
    /// The first standard of the list that has items of the kind.
    pub first: &'a str,
}

impl Project {
    /// The items of General: the project's own fields.
    pub fn general_shelf(&self) -> Shelf<'_> {
        Shelf { plot_frame: &self.forms.frames, macros: &self.layout.macros, page_template: &self.page_templates, plot_style_table: self.plot_table.as_ref() }
    }

    /// Drops the pin of `key` of `kind` to General once General no longer has the item: deleting
    /// General's item ends the choice made for it, and the check sees the standards again.
    pub fn drop_general_pin(&mut self, kind: &str, key: &str) {
        if self.general_shelf().has(kind, key) {
            return;
        }
        let Some(pins) = self.standards.pins.get_mut(kind) else { return };
        if pins.get(key).is_some_and(|s| s == GENERAL) {
            pins.remove(key);
        }
        if pins.is_empty() {
            self.standards.pins.remove(kind);
        }
    }

    /// The items of the standard `standard` (`general`: the project's own fields).
    pub fn shelf(&self, standard: &str) -> Option<Shelf<'_>> {
        if standard == GENERAL {
            return Some(self.general_shelf());
        }
        self.standards.libraries.get(standard).map(Library::shelf)
    }

    /// Whether every key of `kind` resolves from General: no other standard holds an item of it.
    fn general_only(&self, kind: &str) -> bool {
        !Standards::holds_kind(kind) || self.standards.libraries.values().all(|l| !l.shelf().holds(kind))
    }

    /// The standard the item `key` of `kind` ([`HELD`]) resolves from: the one of its list it
    /// is pinned to while that has it, else the first of the kind's list that has it
    /// ([`Standards::list`]). `None` for a key no standard has, and for every kind outside
    /// [`HELD`]: those are General's own fields, which the shelves do not show.
    pub fn resolve(&self, kind: &str, key: &str) -> Option<Resolved<'_>> {
        if self.general_only(kind) {
            return self.general_shelf().has(kind, key).then_some(Resolved { standard: GENERAL, pinned: false });
        }
        let has = |s: &str| self.shelf(s).is_some_and(|shelf| shelf.has(kind, key));
        let list = self.standards.list(kind);
        if let Some(pin) = self.standards.pin(kind, key) {
            if let Some(standard) = list.iter().copied().find(|s| *s == pin && has(s)) {
                return Some(Resolved { standard, pinned: true });
            }
        }
        list.into_iter().find(|s| has(s)).map(|standard| Resolved { standard, pinned: false })
    }

    /// The standard other than General the item `key` of `kind` resolves from: General's
    /// own item of that key, if it has one, is not the one used.
    pub fn shadowed(&self, kind: &str, key: &str) -> Option<&str> {
        self.resolve(kind, key).map(|r| r.standard).filter(|s| *s != GENERAL)
    }

    /// An edit of General's item `key` of `kind` while a standard shadows it
    /// ([`Project::shadowed`]) is refused: it would change nothing the project shows.
    pub fn refuse_shadowed(&self, kind: &str, key: &str) -> Result<(), String> {
        let Some(standard) = self.shadowed(kind, key) else { return Ok(()) };
        Err(match kind {
            "plot_style_table" => tr_fmt!("The plot style table comes from the standard {}: to change the project's own, remove it from the standard or take the standard out of the list", standard),
            "macro" => tr_fmt!("The 3D macro {} comes from the standard {}: to change the project's own, remove it from the standard or take the standard out of the list", key, standard),
            "page_template" => tr_fmt!("The page template {} comes from the standard {}: to change the project's own, remove it from the standard or take the standard out of the list", key, standard),
            _ => tr_fmt!("The plot frame {} comes from the standard {}: to change the project's own, remove it from the standard or take the standard out of the list", key, standard),
        })
    }

    /// The item `pick` finds for `key` in the standard the key of `kind` resolves from
    /// ([`Project::resolve`]): the one lookup of every library item.
    pub fn resolve_with<'a, T: ?Sized>(&'a self, kind: &str, key: &str, pick: impl Fn(Shelf<'a>) -> Option<&'a T>) -> Option<&'a T> {
        if self.general_only(kind) {
            return pick(self.general_shelf());
        }
        let pinned = self.standards.pin(kind, key).and_then(|pin| self.shelf(pin)).and_then(&pick);
        pinned.or_else(|| self.standards.list(kind).into_iter().filter_map(|s| self.shelf(s)).find_map(&pick))
    }

    /// The items of `kind` the project resolves: General's in their order (each as it is
    /// while no other standard wins its key, else replaced, once, by the item the key
    /// resolves to), then the keys only other standards have, in the order of the list and
    /// of their items.
    pub fn resolved_items<'a, T>(&'a self, kind: &str, list: impl Fn(Shelf<'a>) -> &'a [T], key: impl Fn(&T) -> &str) -> Vec<&'a T> {
        let general = list(self.general_shelf());
        if self.general_only(kind) {
            return general.iter().collect();
        }
        // The item of every key the other standards have: the first standard of the list
        // wins, and in a standard its first item; a pin decides before.
        let mut found: HashMap<&str, &'a T> = HashMap::new();
        let mut order: Vec<&str> = Vec::new();
        for s in self.standards.list(kind).into_iter().filter(|s| *s != GENERAL) {
            for item in self.shelf(s).map(&list).unwrap_or_default() {
                let k = key(item);
                if !k.is_empty() && !found.contains_key(k) {
                    found.insert(k, item);
                    order.push(k);
                }
            }
        }
        for k in order.clone() {
            let Some(pin) = self.standards.pin(kind, k) else { continue };
            match self.shelf(pin).map(&list).unwrap_or_default().iter().find(|x| key(x) == k) {
                Some(_) if pin == GENERAL => {
                    found.remove(k);
                }
                Some(item) => {
                    found.insert(k, item);
                }
                None => {}
            }
        }
        let general_keys: BTreeSet<&str> = general.iter().map(&key).collect();
        let mut out: Vec<&'a T> = Vec::with_capacity(general.len() + order.len());
        let mut replaced: BTreeSet<&str> = BTreeSet::new();
        for item in general {
            let k = key(item);
            match found.get(k) {
                Some(other) if !k.is_empty() => {
                    if replaced.insert(k) {
                        out.push(other);
                    }
                }
                _ => out.push(item),
            }
        }
        out.extend(order.into_iter().filter(|k| !general_keys.contains(k)).filter_map(|k| found.get(k).copied()));
        out
    }

    /// Every key of every kind the project's standards hold, with the standard it resolves
    /// from, by kind ([`HELD`] order) and key.
    pub fn resolved_keys(&self) -> Vec<(&'static str, Vec<(String, Resolved<'_>)>)> {
        HELD.iter()
            .map(|kind| {
                let mut keys: Vec<&str> = Vec::new();
                for s in self.standards.list(kind) {
                    if let Some(shelf) = self.shelf(s) {
                        let found = shelf.keys().into_iter().find(|(k, _)| k == kind).map(|(_, keys)| keys).unwrap_or_default();
                        keys.extend(found);
                    }
                }
                keys.sort_unstable();
                keys.dedup();
                (*kind, keys.into_iter().filter_map(|k| self.resolve(kind, k).map(|r| (k.to_string(), r))).collect())
            })
            .collect()
    }

    /// Of the items `used` (by kind and key: the plot frames of the pages, the plot style
    /// table), those taken from a standard
    /// further down the list of their kind than the first standard that has the kind
    /// (General aside): kind, key, the standard it comes from and that first one. A pinned
    /// item is where it was pinned on purpose and is not listed (a pin to General too, even
    /// with General's shelf empty, as the check sees it), so what General holds decides
    /// nothing: the standards alone give the list.
    pub fn lower_standard_items(&self, used: &BTreeSet<(&'static str, String)>) -> Vec<Lower<'_>> {
        let mut out = self.lower_standard_symbols(used);
        for (kind, keys) in self.resolved_keys() {
            let list = self.standards.list(kind);
            let Some(first) = list.iter().position(|s| *s != GENERAL && self.shelf(s).is_some_and(|shelf| shelf.holds(kind))) else { continue };
            for (key, at) in keys {
                let below = list.iter().position(|s| *s == at.standard).is_some_and(|i| i > first);
                let pinned = at.pinned || self.standards.pin(kind, &key).is_some();
                if below && !pinned && at.standard != GENERAL && used.contains(&(kind, key.clone())) {
                    out.push(Lower { kind, key, standard: at.standard, first: list[first] });
                }
            }
        }
        out
    }

    /// The standard the shipped symbol `key` resolves from: the one of the list for symbols it
    /// is pinned to, else the first of the list that draws it, else the first shipped standard
    /// that draws it (`symbols::STANDARDS`, as without a list); an alias (`ch_term`) from its
    /// own standard, as if pinned. `None` for a user symbol and a key no standard draws.
    pub fn symbol_standard(&self, key: &str) -> Option<Resolved<'static>> {
        let list = (!SymbolStandards::is_default(&self.standards)).then(|| SymbolStandards::of(&self.standards));
        crate::symlib::resolve(list.as_ref(), key).map(|(standard, _, pinned)| Resolved { standard, pinned })
    }

    /// The symbols of `used` that resolve from a shipped standard further down the list for
    /// symbols than its first standard that draws symbols, or from one beyond the list (an IEC
    /// symbol in a project of NFPA). Pinned symbols, aliases and General's are not listed.
    fn lower_standard_symbols(&self, used: &BTreeSet<(&'static str, String)>) -> Vec<Lower<'_>> {
        let list = self.standards.list("symbol");
        let Some(first) = list.iter().position(|s| *s != GENERAL && crate::symbols::holds(s)) else { return Vec::new() };
        let mut out = Vec::new();
        for (_, key) in used.iter().filter(|(kind, _)| *kind == "symbol") {
            let Some(at) = self.symbol_standard(key) else { continue };
            let below = list.iter().position(|s| *s == at.standard).is_none_or(|i| i > first);
            if below && !at.pinned && at.standard != GENERAL {
                out.push(Lower { kind: "symbol", key: key.clone(), standard: at.standard, first: list[first] });
            }
        }
        out
    }

    /// Rewrites the aliases of placed symbols (`gb_coil_km`, `ch_term`, `nfpa_no`) to the keys
    /// they draw (`coil`, `term`, `no`) and puts their standard first in the list for symbols,
    /// when they are of one standard only: what the project shows stays as it was. Refused,
    /// naming the placements, for aliases of several standards and when a symbol would be
    /// drawn otherwise (a plain `term` of a project that also places `ch_term`). The rewritten
    /// placements by alias.
    pub fn adopt_standard_keys(&mut self) -> Result<BTreeMap<String, usize>, String> {
        let mut aliases: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
        for page in &self.pages {
            for s in &page.symbols {
                if let Some((standard, _)) = crate::symbols::alias(&s.sym) {
                    aliases.entry(standard).or_default().push(placement_name(page, s));
                }
            }
        }
        let standard = match aliases.len() {
            0 => return Ok(BTreeMap::new()),
            1 => *aliases.keys().next().expect("one standard"),
            _ => {
                let sets: Vec<String> = aliases.iter().map(|(s, at)| format!("{s} ({})", shortened(at))).collect();
                return Err(tr_fmt!("The project places old keys of several standards: {}", sets.join("; ")));
            }
        };
        let mut after = self.standards.clone();
        let mut list: Vec<String> = after.list("symbol").into_iter().filter(|s| *s != GENERAL && *s != standard).map(str::to_string).collect();
        let first = self.standards.list("symbol").first().copied() == Some(standard) || (standard == "iec" && SymbolStandards::is_default(&self.standards));
        if !first {
            list.insert(0, standard.to_string());
            after.kinds.insert("symbol".into(), list);
        }
        let before_list = (!SymbolStandards::is_default(&self.standards)).then(|| SymbolStandards::of(&self.standards));
        let after_list = (!SymbolStandards::is_default(&after)).then(|| SymbolStandards::of(&after));
        let drawn = |list: Option<&SymbolStandards>, key: &str| crate::symlib::resolve(list, key).map(|(_, def, _)| (&def.prims, def.pins.iter().map(|p| (p.pos, p.label)).collect::<Vec<_>>()));
        let mut changed: Vec<String> = Vec::new();
        for page in &self.pages {
            for s in page.symbols.iter().filter(|s| !s.sym.starts_with(crate::symlib::PREFIX)) {
                let key = crate::symbols::alias(&s.sym).map_or(s.sym.as_str(), |(_, key)| key);
                if drawn(before_list.as_ref(), &s.sym) != drawn(after_list.as_ref(), key) {
                    changed.push(placement_name(page, s));
                }
            }
        }
        if !changed.is_empty() {
            return Err(tr_fmt!("Taking the keys of the standard {} would change the drawing of {}", standard, shortened(&changed)));
        }
        let mut done: BTreeMap<String, usize> = BTreeMap::new();
        for s in self.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()) {
            if let Some((_, key)) = crate::symbols::alias(&s.sym) {
                *done.entry(std::mem::replace(&mut s.sym, key.to_string())).or_default() += 1;
            }
        }
        self.standards = after;
        Ok(done)
    }

    /// The plot frame `name` of the project's standards.
    pub fn library_plot_frame(&self, name: &str) -> Option<&PlotFrame> {
        self.resolve_with("plot_frame", name, |s| s.plot_frame.iter().find(|f| f.name == name))
    }

    /// The plot style table of the project's standards.
    pub fn library_plot_table(&self) -> Option<&PlotTable> {
        self.resolve_with("plot_style_table", ONE, |s| s.plot_style_table)
    }
}

/// A placement as the messages name it: page and tag, else page and key.
fn placement_name(page: &Page, s: &SymbolInst) -> String {
    let what = if s.tag.is_empty() { s.sym.as_str() } else { s.tag.as_str() };
    format!("{} {}", page.name, what)
}

/// At most five names, then `…`.
fn shortened(names: &[String]) -> String {
    if names.len() > 5 {
        format!("{}, …", names[..5].join(", "))
    } else {
        names.join(", ")
    }
}

#[cfg(test)]
mod tests;
