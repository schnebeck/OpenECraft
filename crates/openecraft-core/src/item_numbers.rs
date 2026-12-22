//! The item numbers of the shipped library items (roadmap 3.7): each kind by the default
//! scheme of `item_schemes`. Symbols have frozen numbers, function definitions a column of
//! their table, the counted kinds (title blocks, plot frames, …) frozen numbers of their own
//! ([`COUNTED`]); the numbers of the other kinds follow from what an item is (report of a
//! report form, product groups of a part, name of a property). The numbers of the shipped
//! items are derived and never stored; the project's own symbols and function definitions
//! may carry one ([`STORED`], slice 2 of plan 3.7), checked by [`problems`].

use crate::issue::{Issue, Severity};
use crate::item_number::ItemNumber;
use crate::model::{Project, ReportKind};
use crate::{forms, frame, functions, item_schemes, letter_codes, page_templates, panel, properties, props, symbols};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The kinds whose numbers count the items of a group (`<kind>.<n>`, a plot frame's
/// `<paper>.<orientation>.<n>`): frozen in `item_numbers/frozen.tsv` (`kind<TAB>key<TAB>number`),
/// so a shipped item keeps its number when another one is inserted before it. An item not in
/// the file yet takes the next free count of its group; `UPDATE_GOLDEN=1` of the test
/// `frozen_numbers_cover_shipped_items` appends it and never changes a line. The frozen symbol
/// numbers (`item_schemes::SYMBOLS_TSV`) follow the same rule but are appended by the example
/// `number_items` of `openecraft-model`: a symbol's number needs the filing table of that
/// example, which this crate does not see; each failing test names its own procedure.
pub const COUNTED: &[&str] = &["plot_frame", "title_block", "page_template", "property_scheme", "letter_scheme", "numbering_scheme"];

/// The frozen numbers of the counted kinds.
pub const FROZEN_TSV: &str = include_str!("item_numbers/frozen.tsv");

fn frozen_numbers() -> &'static HashMap<(&'static str, &'static str), ItemNumber> {
    static NUMBERS: OnceLock<HashMap<(&'static str, &'static str), ItemNumber>> = OnceLock::new();
    NUMBERS.get_or_init(|| {
        FROZEN_TSV
            .lines()
            .filter_map(|l| {
                let mut cells = l.split('\t');
                let (kind, key, number) = (cells.next()?, cells.next()?, cells.next()?);
                Some(((kind, key), ItemNumber::parse(number)?))
            })
            .collect()
    })
}

/// The numbers of the items of a counted kind, each given with the group it is counted in:
/// the frozen number, else the next free count of the group in the step of the scheme's last
/// segment (counts of removed items stay taken).
fn counted(kind: &str, items: impl IntoIterator<Item = (String, ItemNumber)>) -> Vec<(String, ItemNumber)> {
    counted_by(kind, step_of(kind), items)
}

/// The step of new numbers of a kind: that of the last segment of its scheme.
fn step_of(kind: &str) -> u64 {
    item_schemes::scheme(kind).and_then(|s| s.segments.last()).map_or(1, |g| u64::from(g.step))
}

fn counted_by(kind: &str, step: u64, items: impl IntoIterator<Item = (String, ItemNumber)>) -> Vec<(String, ItemNumber)> {
    let table = frozen_numbers();
    let mut taken: Vec<ItemNumber> = table.iter().filter(|((k, _), _)| *k == kind).map(|(_, n)| n.clone()).collect();
    let mut out = Vec::new();
    let mut new = Vec::new();
    for (key, group) in items {
        match table.get(&(kind, key.as_str())).cloned() {
            Some(n) => out.push((key, n)),
            None => new.push((key, group)),
        }
    }
    for (key, group) in new {
        let n = group.next_child(step, &taken);
        taken.push(n.clone());
        out.push((key, n));
    }
    out
}

/// The group of the items of a kind numbered `<kind>.<n>`.
fn by_kind(kind: &str, names: impl IntoIterator<Item = String>) -> Vec<(String, ItemNumber)> {
    let group = ItemNumber::from_segments([kind]).expect("a kind is no empty text");
    counted(kind, names.into_iter().map(|name| (name, group.clone())))
}

/// The separator of the levels of a macro category path: a slash with blanks around it, so
/// that a category such as `I/O modules` or `AC/DC converters` stays one level.
pub const CATEGORY_SEPARATOR: &str = " / ";

/// The number of a macro: the levels of its category path ([`CATEGORY_SEPARATOR`] between
/// them), then its name as one segment, dots and all; `None` for a macro without a name.
/// The name, blanks and all, is the key of a macro in its library, so two macros never have the same number;
/// a name with dots can print like a deeper path (`A` › `B.C` and `A` › `B` › `C` both print
/// `A.B.C`), which is why lists give the name beside the number.
pub fn macro_number(category: &str, name: &str) -> Option<ItemNumber> {
    // The name as it is, blanks and all: it is the key (`Motor` and `Motor ` are two macros).
    if name.trim().is_empty() {
        return None;
    }
    ItemNumber::from_segments(category.split(CATEGORY_SEPARATOR).map(str::trim).filter(|s| !s.is_empty()).chain([name]))
}

/// The number of a part: top group, product group and subgroup (EPLAN's numbers,
/// `openecraft_parts::productgroups`, `0` for none), then the part number.
pub fn part_number(part: &openecraft_parts::Part) -> Option<ItemNumber> {
    let c = openecraft_parts::productgroups::classify(part);
    ItemNumber::from_segments([c.top_group.to_string(), c.group.to_string(), c.subgroup.to_string(), part.number.clone()])
}

/// The shipped items of a kind with their numbers, by key (name, key or part number) in
/// number order (symbols of one number in the order of their sets, `item_schemes::SYMBOL_SETS`);
/// an unknown kind has none. No macro of the macro library is shipped (`macro`: the user's
/// library, numbered by [`macro_number`]); the 3D macros of the panel layout are `panel_macro`.
pub fn shipped(kind: &str) -> Vec<(String, ItemNumber)> {
    let mut out: Vec<(String, ItemNumber)> = match kind {
        "symbol" => symbols::library().iter().filter_map(|d| Some((d.key.to_string(), item_schemes::symbol_number(d.key)?.clone()))).collect(),
        "function_definition" => functions::builtin().iter().filter_map(|d| Some((d.key.clone(), ItemNumber::parse(functions::number(&d.key)?)?))).collect(),
        "part" => openecraft_parts::bundled::default_parts().iter().filter_map(|p| Some((p.number.clone(), part_number(p)?))).collect(),
        "plot_frame" => counted(
            kind,
            frame::builtin().iter().filter_map(|f| {
                let orientation = if f.landscape { "landscape" } else { "portrait" };
                Some((f.name.clone(), ItemNumber::from_segments([format!("{:?}", f.paper), orientation.to_string()])?))
            }),
        ),
        "report_form" => ReportKind::ALL.iter().filter_map(|k| Some((k.name().to_string(), ItemNumber::from_segments([k.name(), "1"])?))).collect(),
        "panel_macro" => panel::macros::BUILTIN.iter().filter_map(|name| Some((name.to_string(), ItemNumber::from_segments([*name])?))).collect(),
        "property" => properties::builtin().iter().filter_map(|p| Some((p.key.clone(), ItemNumber::parse(&p.key).or_else(|| ItemNumber::from_segments([p.key.as_str()]))?))).collect(),
        "title_block" => by_kind(kind, forms::builtin().into_iter().map(|f| f.name)),
        "page_template" => by_kind(kind, page_templates::builtin().into_iter().map(|t| t.name)),
        "property_scheme" => by_kind(kind, props::builtin_schemes().iter().map(|s| s.name.clone())),
        "letter_scheme" => by_kind(kind, letter_codes::BUILTIN.iter().map(|s| s.0.to_string())),
        "numbering_scheme" => by_kind(kind, item_schemes::builtin().iter().map(|s| s.kind.to_string())),
        _ => Vec::new(),
    };
    if kind == "symbol" {
        // The order of the sets, worked out once per symbol.
        let rank: HashMap<&str, usize> = symbols::library().iter().map(|d| (d.key, item_schemes::SYMBOL_SETS.iter().position(|s| *s == item_schemes::symbol_set(d.category)).unwrap_or(usize::MAX))).collect();
        out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| rank.get(a.0.as_str()).cmp(&rank.get(b.0.as_str()))));
    } else {
        out.sort_by(|a, b| a.1.cmp(&b.1));
    }
    out
}

/// The kinds whose items of the project keep an item number of their own: the project's
/// symbols and function definitions.
pub const STORED: &[&str] = &["symbol", "function_definition"];

/// An item of the project with the number it keeps, as [`stored`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    /// `symbol` or `function_definition` ([`STORED`]).
    pub kind: &'static str,
    pub key: String,
    pub number: String,
    /// The connection points of the item, `None` where they do not count (a single-line
    /// symbol, a definition without designations or symbol).
    pub points: Option<usize>,
}

/// The project's symbols and function definitions that keep an item number, each kind in the
/// order of the project.
pub fn stored(prj: &Project) -> Vec<Stored> {
    let symbols = prj.symbols.iter().map(|u| ("symbol", &u.key, &u.number));
    let defs = prj.property_db.functions.iter().map(|d| ("function_definition", &d.key, &d.number));
    symbols.chain(defs).filter(|(_, _, number)| !number.trim().is_empty()).filter_map(|(kind, key, _)| item(prj, kind, key)).collect()
}

/// The symbol (`kind` `symbol`) or function definition of the project with the key, with the
/// number it keeps (empty: none).
pub fn item(prj: &Project, kind: &str, key: &str) -> Option<Stored> {
    match kind {
        "symbol" => prj.symbols.iter().find(|u| u.key == key).map(|u| Stored { kind: "symbol", key: u.key.clone(), number: u.number.clone(), points: (!u.single_line).then_some(u.pins.len()) }),
        "function_definition" => prj.property_db.functions.iter().find(|d| d.key == key).map(|d| {
            let points = if d.pins.trim().is_empty() { prj.symbol(&d.symbol).map(|s| s.pins.len()) } else { Some(d.pins.split_whitespace().count()) };
            Stored { kind: "function_definition", key: d.key.clone(), number: d.number.clone(), points }
        }),
        _ => None,
    }
}

/// The number of an item of `kind` from its text, as the scheme of the kind reads it and with
/// its segments; the error names what is wrong.
pub fn parse_stored(kind: &str, text: &str) -> Result<ItemNumber, String> {
    use openecraft_i18n::tr_fmt;
    let scheme = item_schemes::scheme(kind).ok_or_else(|| tr_fmt!("Unknown kind of library item: {}", kind))?;
    let trimmed = text.split('.').map(str::trim).collect::<Vec<_>>().join(".");
    let n = scheme.parse(&trimmed).ok_or_else(|| tr_fmt!("Invalid item number: {}", text))?;
    if !scheme.fits(&n) {
        return Err(tr_fmt!("Item number {} has {} segments, the numbering scheme of its kind has {}", n, n.len(), scheme.segments.len()));
    }
    Ok(n)
}

/// What is wrong with the numbers of `items` ([`stored`]): a number that does not fit the
/// scheme of its kind, one given to two items of a kind, a function definition's number that
/// a built-in definition has, and a connection points segment that differs from the points of
/// the item.
pub fn problems(items: &[Stored]) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut seen: HashMap<(&str, String), &str> = HashMap::new();
    let builtin: HashMap<String, &str> = functions::builtin().iter().filter_map(|d| Some((ItemNumber::parse(functions::number(&d.key)?)?.to_string(), d.key.as_str()))).collect();
    for it in items {
        let symbol = it.kind == "symbol";
        let Ok(n) = parse_stored(it.kind, &it.number) else {
            out.push(if symbol {
                crate::issue!(Severity::Warning, None, "Item number {} of symbol {} does not fit the numbering scheme of symbols", it.number, it.key)
            } else {
                crate::issue!(Severity::Warning, None, "Item number {} of function definition {} does not fit the numbering scheme of function definitions", it.number, it.key)
            });
            continue;
        };
        let text = n.to_string();
        match seen.get(&(it.kind, text.clone())) {
            Some(first) if symbol => out.push(crate::issue!(Severity::Warning, None, "Symbols {} and {} have the same item number {}", first, it.key, text)),
            Some(first) => out.push(crate::issue!(Severity::Warning, None, "Function definitions {} and {} have the same item number {}", first, it.key, text)),
            None => {
                seen.insert((it.kind, text.clone()), it.key.as_str());
            }
        }
        if let Some(other) = builtin.get(&text).filter(|_| !symbol) {
            out.push(crate::issue!(Severity::Warning, None, "Function definition {} has the item number {} of the built-in definition {}", it.key, text, other));
        }
        let named = n.segments().get(POINTS).and_then(|p| p.parse::<usize>().ok());
        if let (Some(named), Some(points)) = (named, it.points) {
            if named != points {
                out.push(if symbol {
                    crate::issue!(Severity::Warning, None, "Item number {} of symbol {} names {} connection points, the symbol has {}", text, it.key, named, points)
                } else {
                    crate::issue!(Severity::Warning, None, "Item number {} of function definition {} names {} connection points, the definition has {}", text, it.key, named, points)
                });
            }
        }
    }
    out
}

/// The connection points segment of the numbers of symbols and function definitions; `n` (any
/// number) and other text are not compared.
const POINTS: usize = 4;

#[cfg(test)]
mod tests;
