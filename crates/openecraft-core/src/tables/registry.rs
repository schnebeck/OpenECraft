//! Columns of the properties users defined: a table of devices, cables or pages shows
//! one column per property of the registry that applies to its objects, after the
//! columns of the table itself, in the unit the view asks for (the display unit of the
//! definition by default). They are edited and exported like the others; a quantity
//! reads `5.5 kW` as well as a bare number in the unit of its column.

use super::*;
use crate::properties::{self, Object, ObjectClass};
use crate::schema::path::{self, Comparison, Path};
use crate::schema::Schema;
use std::collections::BTreeMap;

/// The unit a view shows a quantity column in, by property key.
pub type ViewUnits = BTreeMap<String, String>;

/// The column of a property defined by the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropColumn {
    /// Key of the property.
    pub key: String,
    /// Shown name and CSV header.
    pub name: String,
    /// Unit symbol of a quantity column, else empty.
    pub unit: String,
    /// Symbols of the units a quantity column can be shown in (empty for other types).
    pub units: Vec<&'static str>,
    /// Whether the editor's table changes its values (`PropDef::editable`: not for a
    /// protected property, roadmap 2.36).
    pub editable: bool,
}

/// The object class a table's rows are objects of, if its rows can have properties.
pub fn class_of(kind: TableKind) -> Option<ObjectClass> {
    match kind {
        TableKind::Devices => Some(ObjectClass::Device),
        TableKind::Cables => Some(ObjectClass::Cable),
        TableKind::Pages => Some(ObjectClass::Page),
        _ => None,
    }
}

/// The property columns of a table: the definitions of the project that apply to its
/// objects and have a single value (not indexed or deprecated), in registry order.
pub fn property_columns(prj: &Project, kind: TableKind, units: &ViewUnits) -> Vec<PropColumn> {
    let Some(class) = class_of(kind) else { return Vec::new() };
    Schema::of(prj)
        .all(class)
        .filter(|d| !d.builtin && d.indices == 0 && !d.deprecated)
        .map(|d| {
            let shown = d.view_unit(units.get(&d.key).map_or("", String::as_str));
            PropColumn {
                key: d.key.clone(),
                name: d.title(),
                unit: shown.map(|u| u.symbol.to_string()).unwrap_or_default(),
                units: d.unit_group().map(|g| g.units().map(|u| u.symbol).collect()).unwrap_or_default(),
                editable: d.editable(),
            }
        })
        .collect()
}

/// Number of columns of a table with the property columns.
pub fn column_count(prj: &Project, kind: TableKind) -> usize {
    kind.columns().len() + property_columns(prj, kind, &ViewUnits::new()).len()
}

/// Index of a column by its English name or, for a property column, its key or name
/// (case-insensitive). A property key comes first, so that a property named like a
/// column of the table (or like another property) is still found by its key, which
/// is what [`to_csv`] writes as its header.
pub fn column_index(prj: &Project, kind: TableKind, name: &str) -> Option<usize> {
    let name = name.trim();
    let cols = property_columns(prj, kind, &ViewUnits::new());
    let at = |at: usize| Some(kind.columns().len() + at);
    if let Some(i) = cols.iter().position(|c| c.key.eq_ignore_ascii_case(name)) {
        return at(i);
    }
    kind.column(name).or_else(|| at(cols.iter().position(|c| c.name.eq_ignore_ascii_case(name))?))
}

/// The object of a row.
pub fn object_of(prj: &Project, kind: TableKind, key: &str) -> Option<Object> {
    let obj = match kind {
        TableKind::Devices => Object::Device(key.to_string()),
        TableKind::Cables => {
            // Cables are found by their tag: a tag that is empty or shared has no single cable.
            let tag = &prj.cables.iter().find(|c| c.id.to_string() == key)?.tag;
            if tag.is_empty() || prj.cables.iter().filter(|c| &c.tag == tag).count() > 1 {
                return None;
            }
            Object::Cable(tag.clone())
        }
        TableKind::Pages => Object::Page(key.parse().ok()?),
        _ => return None,
    };
    obj.exists(prj).then_some(obj)
}

/// A cell of a property column: a quantity as `5.5 kW` in the unit of the view, other
/// values as stored.
pub fn property_cell(prj: &Project, obj: &Object, col: &PropColumn) -> String {
    property_cell_with(prj, &|o, k| properties::get(prj, o, k), obj, col)
}

/// [`property_cell`] with the values read by `value` (a session's kept block values).
pub fn property_cell_with(prj: &Project, value: &dyn Fn(&Object, &str) -> String, obj: &Object, col: &PropColumn) -> String {
    let stored = value(obj, &col.key);
    match properties::def(prj, &col.key) {
        Some(d) if d.unit_group().is_some() => d.format_in(&stored, &col.unit),
        _ => stored,
    }
}

/// The rows with the property columns after the cells of the table, quantities in the
/// units of `units` (key of the property → unit symbol).
pub fn rows_in(prj: &Project, nl: &Netlist, open: &Netlist, kind: TableKind, units: &ViewUnits) -> Vec<Row> {
    rows_with(prj, &|o, k| properties::get(prj, o, k), nl, open, kind, units)
}

/// [`rows_in`] with the property columns read by `value` (a session's kept block values).
pub fn rows_with(prj: &Project, value: &dyn Fn(&Object, &str) -> String, nl: &Netlist, open: &Netlist, kind: TableKind, units: &ViewUnits) -> Vec<Row> {
    let mut out = rows(prj, nl, open, kind);
    let cols = property_columns(prj, kind, units);
    if !cols.is_empty() {
        let _kept = (kind == TableKind::Devices).then(|| properties::keep_device_symbols(prj));
        for r in &mut out {
            let obj = object_of(prj, kind, &r.key);
            r.cells.extend(cols.iter().map(|c| obj.as_ref().map(|o| property_cell_with(prj, value, o, c)).unwrap_or_default()));
        }
    }
    out
}

/// The released pages the object of a row lies on (empty: none).
fn locked(prj: &Project, obj: &Object) -> crate::model::released::Refusal {
    use crate::model::released::Refusal;
    match obj {
        Object::Page(id) => Refusal::of(prj, [*id]),
        Object::Device(tag) => Refusal::of(prj, prj.pages.iter().filter(|p| p.symbols.iter().any(|s| &s.tag == tag)).map(|p| p.id)),
        _ => Refusal::default(),
    }
}

/// Changes a cell of the property column `index` (counted after the columns of the
/// table). A quantity typed as a bare number is read in the unit of its column in `units`.
pub(super) fn set_property_cell(prj: &mut Project, kind: TableKind, key: &str, index: usize, value: &str, units: &ViewUnits) -> Result<bool, String> {
    let cols = property_columns(prj, kind, units);
    let Some(col) = cols.get(index) else { return Err(tr_fmt!("Unknown column: {}", kind.columns().len() + index)) };
    let obj = object_of(prj, kind, key).ok_or_else(|| tr_fmt!("Row {} not found", key))?;
    let d = properties::def(prj, &col.key).ok_or_else(|| tr_fmt!("Unknown property: {}", col.key))?;
    let value = d.entry_text(value, &col.unit);
    let before = properties::get(prj, &obj, &col.key);
    if d.check(&value).is_ok_and(|v| v == before) {
        return Ok(false);
    }
    let released = locked(prj, &obj);
    if !released.is_empty() {
        return Err(released.refuse());
    }
    if d.read_only || d.protection != properties::Protection::None {
        return Err(tr_fmt!("Column {} cannot be changed", col.name));
    }
    properties::set(prj, &obj, &col.key, &value)?;
    Ok(properties::get(prj, &obj, &col.key) != before)
}

/// The rows a filter keeps. On a table whose rows are objects, a filter of the form
/// `power > 2 kW` (a property by key or name, an operator, a value) compares that
/// property of the row's object in its units; a property no definition has is an
/// error, whatever the rows. Any other filter, and every filter of the other tables,
/// is the text the cells contain ([`matches`]).
pub fn filter_rows<'a>(prj: &Project, kind: TableKind, rows: &'a [Row], filter: &str) -> Result<Vec<&'a Row>, String> {
    let text = || Ok(rows.iter().filter(|r| matches(r, filter)).collect());
    let Some(class) = class_of(kind) else { return text() };
    let Some((name, compare)) = path::split_comparison(filter.trim()) else { return text() };
    let Ok(compare) = Comparison::parse(compare) else { return text() };
    let path = Path::parse(name)?;
    if !path::defined_for(prj, class, &path)? {
        return Err(tr_fmt!("Unknown property: {}", path));
    }
    let mut out = Vec::new();
    for r in rows {
        let Some(obj) = object_of(prj, kind, &r.key) else { continue };
        let (value, unit) = path::resolve_with_unit(prj, &obj, &path)?;
        if compare.matches(&value, unit)? {
            out.push(r);
        }
    }
    Ok(out)
}
