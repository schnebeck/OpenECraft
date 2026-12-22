//! The shipped symbols (roadmap 3.32): one library file per symbol in
//! `library/<standard>/symbol/` of this crate, in the shape a project folder writes a symbol
//! (`openecraft_core::storage::library`: the envelope with the `UserSymbol` as its item), in
//! the order of `library/<standard>/symbol.order.json`. `build.rs` embeds them.
//!
//! A standard can hold another drawing of a key an earlier standard has (`nfpa/symbol/coil`,
//! `ch/symbol/term`): [`super::library`] has the first drawing of every key in the order of
//! [`STANDARDS`] and the aliases ([`Alias`]); every drawing is found by its standard and key
//! ([`drawing`]), which is how a project's list of standards resolves a key
//! (`symlib::SymbolStandards`).
//!
//! The old keys of the national sets and of NFPA stay readable as aliases, listed in
//! `library/<standard>/symbol.aliases.json` of the standard whose drawing they name:
//! - GB (GB/T 4728, letters of GB/T 7159), GOST (letters of GOST 2.710) and JIS (JIS C 0617,
//!   letters of JIS C 0401) adopt the IEC 60617 graphics: their aliases (`gb_coil_km`) are the
//!   IEC drawings with the device letter and the name of the national set. The proportions of
//!   the ESKD drawings (GOST 2.755, 2.756) are not reproduced. Their letters are letter-code
//!   schemes too (`letter_codes::BUILTIN`), so a project of these standards places the IEC keys.
//! - The Swiss set (CH) draws the IEC terminals with a square outline of the circle's size, as
//!   Swiss distribution-board documentation does; the standard `ch` holds these drawings under
//!   the IEC keys, and `ch_term` names them. Which item of a standard defines the square outline
//!   is not confirmed (`docs/architecture/standards.md`).
//! - The NFPA symbols whose drawing the standard `nfpa` holds under the key of their IEC twin
//!   (`nfpa_no`): twins with the same function and the same connection points (positions, order
//!   and designations), so that switching a project to NFPA keeps every wire and designation.
//!
//! A placement keeps its key, and an alias draws as if pinned to its standard ([`alias`]).

use super::{Category, SymbolDef};
use crate::symlib::{to_def, UserSymbol};
use openecraft_parts::FnKind;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Every standard folder: its name, its order file, its alias file and its symbol files (stem,
/// text).
type Folder = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

pub(super) const FILES: &[Folder] = include!(concat!(env!("OUT_DIR"), "/symbols.rs"));

/// The order of the shipped standards: a key without a list of standards resolves from the
/// first that has it. A folder not named comes last.
pub const STANDARDS: [&str; 4] = ["iec", "nfpa", "ch", "general"];

/// The fields of a library file the shipped symbols use.
#[derive(Deserialize)]
struct File {
    kind: String,
    standard: String,
    item: UserSymbol,
}

/// An entry of an alias file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AliasEntry {
    alias: String,
    key: String,
    #[serde(default)]
    category: Option<Category>,
    #[serde(default)]
    letter: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

/// An old key of a national set or of NFPA: it draws as the drawing of `key` in `standard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alias {
    pub alias: &'static str,
    /// The standard of the drawing: the folder of the alias file.
    pub standard: &'static str,
    pub key: &'static str,
    /// The national set (GB, GOST, JIS, CH): its symbols are drawn like the IEC symbols and
    /// stand for them wherever code asks for a symbol by its key ([`iec_equivalent`]). None
    /// for NFPA.
    pub category: Option<Category>,
    /// The device letter and the name of the alias; None: those of the drawing.
    pub letter: Option<&'static str>,
    pub name: Option<&'static str>,
}

pub(super) struct Shipped {
    pub(super) defs: Vec<SymbolDef>,
    /// The index of every key of `defs`.
    index: HashMap<&'static str, usize>,
    /// Every drawing by standard and key, the standards in the order of [`STANDARDS`].
    drawings: Vec<(&'static str, HashMap<&'static str, At>)>,
    /// The drawings that are not the first of their key.
    others: Vec<SymbolDef>,
    kinds: HashMap<&'static str, FnKind>,
    classes: HashMap<&'static str, &'static str>,
    latching: HashSet<&'static str>,
    /// The aliases of every alias file, by their old key.
    aliases: Vec<Alias>,
    alias_index: HashMap<&'static str, usize>,
}

/// Where a drawing is: in `defs`, as the first drawing of its key, or in `others`.
#[derive(Clone, Copy)]
enum At {
    First(usize),
    Other(usize),
}

impl Shipped {
    fn at(&self, at: At) -> &SymbolDef {
        match at {
            At::First(i) => &self.defs[i],
            At::Other(i) => &self.others[i],
        }
    }
}

pub(super) fn get() -> &'static Shipped {
    static SHIPPED: OnceLock<Shipped> = OnceLock::new();
    SHIPPED.get_or_init(|| load(FILES))
}

/// The symbol of a library file of the kind `symbol`, with its standard.
pub fn read_file(text: &str) -> Result<(String, UserSymbol), String> {
    let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.kind != "symbol" {
        return Err(format!("a library file of the kind {}, not symbol", file.kind));
    }
    Ok((file.standard, file.item))
}

/// The folders in the order of [`STANDARDS`], each with its files in the order of its order
/// file, the files it does not name after them by stem: a file added without an entry in the
/// order file (a contributed symbol) is read as well.
fn files(folders: &[&Folder]) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut out = Vec::new();
    for &&(standard, order, _, files) in folders {
        let order: Vec<String> = serde_json::from_str(order).unwrap_or_else(|e| panic!("library/{standard}/symbol.order.json: {e}"));
        let at = |stem: &str| order.iter().position(|o| o == stem).unwrap_or(order.len());
        let mut files: Vec<&(&str, &str)> = files.iter().collect();
        files.sort_by_key(|f| (at(f.0), f.0));
        out.extend(files.into_iter().map(|&(stem, text)| (standard, stem, text)));
    }
    out
}

/// The aliases of the folders, each folder's in the order of its alias file.
fn read_aliases(folders: &[&Folder]) -> Vec<Alias> {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let mut out = Vec::new();
    for &&(standard, _, aliases, _) in folders {
        let entries: Vec<AliasEntry> = serde_json::from_str(aliases).unwrap_or_else(|e| panic!("library/{standard}/symbol.aliases.json: {e}"));
        out.extend(entries.into_iter().map(|e| Alias { alias: leak(e.alias), standard, key: leak(e.key), category: e.category, letter: e.letter.map(leak), name: e.name.map(leak) }));
    }
    out
}

fn load(all: &[Folder]) -> Shipped {
    let mut folders: Vec<&Folder> = all.iter().collect();
    folders.sort_by_key(|f| STANDARDS.iter().position(|s| *s == f.0).unwrap_or(STANDARDS.len()));
    let aliases = read_aliases(&folders);
    let alias_index: HashMap<&'static str, usize> = aliases.iter().enumerate().map(|(i, a)| (a.alias, i)).collect();
    assert_eq!(alias_index.len(), aliases.len(), "an alias listed twice");
    // An NFPA alias is read where its drawing is; the aliases of a national set after the files.
    let inline: HashMap<(&str, &str), &'static str> = aliases.iter().filter(|a| a.category.is_none()).map(|a| ((a.standard, a.key), a.alias)).collect();
    let mut shipped = Shipped { defs: Vec::new(), index: HashMap::new(), drawings: Vec::new(), others: Vec::new(), kinds: HashMap::new(), classes: HashMap::new(), latching: HashSet::new(), aliases: Vec::new(), alias_index: HashMap::new() };
    for (folder, stem, text) in files(&folders) {
        let (standard, item) = read_file(text).unwrap_or_else(|e| panic!("library/{folder}/symbol/{stem}.json: {e}"));
        assert_eq!(standard, folder, "library/{folder}/symbol/{stem}.json names another standard");
        let def = to_def(&item);
        if shipped.drawings.last().is_none_or(|d| d.0 != folder) {
            shipped.drawings.push((folder, HashMap::new()));
        }
        let first = !shipped.index.contains_key(def.key);
        let at = if first { At::First(shipped.defs.len()) } else { At::Other(shipped.others.len()) };
        let previous = shipped.drawings.last_mut().expect("standard").1.insert(def.key, at);
        assert!(previous.is_none(), "library/{folder}/symbol/{stem}.json: a second drawing of {} in {folder}", def.key);
        // The first drawing of a key is the one without a list of standards; a later one is
        // found by its standard, and by its alias if it has one.
        let (key, def) = match first {
            true => (def.key, def),
            false => {
                let alias = inline.get(&(folder, def.key)).copied();
                // Another drawing of a key is still that key: the checks go by its category
                // (the solenoid coils of the electro-fluid links); an alias keeps its own.
                let category = shipped.defs[shipped.index[def.key]].category;
                shipped.others.push(SymbolDef { category, ..def.clone() });
                match alias {
                    Some(alias) => (alias, def),
                    None => continue,
                }
            }
        };
        if let Some(kind) = item.function_kind {
            // A 4-pole main switch is written as a 3-pole one and told by its connection points.
            shipped.kinds.insert(key, kind.for_points(item.pins.iter().map(|pin| pin.label.as_str())));
        }
        if !item.class.is_empty() {
            shipped.classes.insert(key, Box::leak(item.class.clone().into_boxed_str()));
        }
        if item.latching {
            shipped.latching.insert(key);
        }
        shipped.index.insert(key, shipped.defs.len());
        shipped.defs.push(SymbolDef { key, ..def });
    }
    for alias in &aliases {
        let at = shipped.drawings.iter().find(|d| d.0 == alias.standard).and_then(|d| d.1.get(alias.key)).copied();
        let Some(at) = at else { panic!("library/{}/symbol.aliases.json: {} names {}, which {} does not draw", alias.standard, alias.alias, alias.key, alias.standard) };
        assert!(alias.category.is_some() || shipped.index.contains_key(alias.alias), "library/{}/symbol.aliases.json: {} is no other drawing of a key", alias.standard, alias.alias);
        if alias.category.is_none() {
            continue;
        }
        assert!(!shipped.index.contains_key(alias.alias), "library/{}/symbol.aliases.json: {} is the key of a symbol", alias.standard, alias.alias);
        let def = shipped.at(at).clone();
        let def = SymbolDef { key: alias.alias, name: alias.name.unwrap_or(def.name), letter: alias.letter.unwrap_or(def.letter), category: alias.category.unwrap_or(def.category), ..def };
        shipped.index.insert(alias.alias, shipped.defs.len());
        shipped.defs.push(def);
    }
    shipped.aliases = aliases;
    shipped.alias_index = alias_index;
    shipped
}

/// The shipped symbol `key`: its first drawing in the order of [`STANDARDS`], or an alias.
pub(super) fn builtin(key: &str) -> Option<&'static SymbolDef> {
    let shipped = get();
    shipped.index.get(key).map(|&i| &shipped.defs[i])
}

/// The drawing of `key` in the shipped standard `standard`, with the standard's name.
pub fn drawing(standard: &str, key: &str) -> Option<(&'static str, &'static SymbolDef)> {
    let shipped = get();
    let (name, drawings) = shipped.drawings.iter().find(|d| d.0 == standard)?;
    drawings.get(key).map(|&at| (*name, shipped.at(at)))
}

/// The shipped standards with a drawing of `key`, in the order of [`STANDARDS`].
pub fn standards_of(key: &str) -> Vec<&'static str> {
    get().drawings.iter().filter(|d| d.1.contains_key(key)).map(|d| d.0).collect()
}

/// Whether the shipped standard `standard` holds any symbol.
pub fn holds(standard: &str) -> bool {
    get().drawings.iter().any(|d| d.0 == standard && !d.1.is_empty())
}

/// The alias `key`: an old key of a national set or of NFPA.
fn alias_of(key: &str) -> Option<&'static Alias> {
    let shipped = get();
    shipped.alias_index.get(key).map(|&i| &shipped.aliases[i])
}

/// The standard and the key an old key of a national set or of NFPA draws as
/// (`gb_coil_km`: `iec`, `coil`; `ch_term`: `ch`, `term`; `nfpa_no`: `nfpa`, `no`).
pub fn alias(key: &str) -> Option<(&'static str, &'static str)> {
    alias_of(key).map(|a| (a.standard, a.key))
}

/// The IEC symbol a symbol of a national set (GB, GOST, JIS, CH) is drawn like.
pub fn iec_equivalent(key: &str) -> Option<&'static str> {
    alias_of(key).filter(|a| a.category.is_some()).map(|a| a.key)
}

/// Every alias, the standards in the order of [`STANDARDS`], each in the order of its alias file.
pub fn aliases() -> &'static [Alias] {
    &get().aliases
}

/// Function kind of a shipped symbol (parts and function templates).
pub fn iec_kind(key: &str) -> Option<FnKind> {
    get().kinds.get(key).copied()
}

/// The letter-code class a shipped symbol names (`letter_codes`).
pub fn shipped_class(key: &str) -> Option<&'static str> {
    get().classes.get(key).copied()
}

/// A shipped switch with a detent: it stays where it was put.
pub(super) fn latching(key: &str) -> bool {
    get().latching.contains(key)
}

#[cfg(test)]
mod tests;
