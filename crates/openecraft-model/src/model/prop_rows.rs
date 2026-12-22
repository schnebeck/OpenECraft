//! Property rows: the values of custom and unit properties as rows keyed by (object id,
//! property id, index) instead of text in the `values` map of each object
//! (`docs/roadmap/plans/2-6-schema-registry.md`, PR 5).
//!
//! The rows are read before the registry of definitions is known, so every row is
//! self-describing. A row this version cannot decode (a value shape of a newer file,
//! a record with fields it does not know) is kept as the JSON it was and written back
//! unchanged; so are rows of property ids the registry lacks. Nothing in a file is
//! lost by opening and saving it.

use super::prop_value::{self, PropValue};
use super::properties::PropId;
use crate::units::UnitGroup;
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The hidden id of an object (`crate::objectid`); the project itself is 0.
pub type ObjectId = u64;

/// Object, property and index (0 = a property without indices).
pub type RowKey = (ObjectId, PropId, u16);

#[derive(Clone, Debug, PartialEq)]
enum Cell {
    Value(PropValue),
    /// The record as read.
    Raw(Value),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropRows {
    rows: BTreeMap<RowKey, Cell>,
    /// Records without object or property: kept as they are.
    stray: Vec<Value>,
}

fn object_range(object: ObjectId) -> std::ops::RangeInclusive<RowKey> {
    (object, PropId(0), 0)..=(object, PropId(u64::MAX), u16::MAX)
}

impl PropRows {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.stray.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len() + self.stray.len()
    }

    /// The typed value of a row.
    pub fn get(&self, object: ObjectId, prop: PropId, index: u16) -> Option<&PropValue> {
        match self.rows.get(&(object, prop, index)) {
            Some(Cell::Value(v)) => Some(v),
            _ => None,
        }
    }

    /// Sets a row; `None` removes it.
    pub fn set(&mut self, object: ObjectId, prop: PropId, index: u16, value: Option<PropValue>) {
        match value {
            Some(v) if v != PropValue::None => {
                self.rows.insert((object, prop, index), Cell::Value(v));
            }
            _ => {
                self.rows.remove(&(object, prop, index));
            }
        }
    }

    /// The rows of an object with a value this version understands.
    pub fn of_object(&self, object: ObjectId) -> impl Iterator<Item = (PropId, u16, &PropValue)> {
        self.rows.range(object_range(object)).filter_map(|(k, c)| match c {
            Cell::Value(v) => Some((k.1, k.2, v)),
            Cell::Raw(_) => None,
        })
    }

    /// The rows of a property with a value this version understands: object, index and value.
    pub fn of_prop(&self, prop: PropId) -> impl Iterator<Item = (ObjectId, u16, &PropValue)> {
        self.rows.iter().filter(move |(k, _)| k.1 == prop).filter_map(|(k, c)| match c {
            Cell::Value(v) => Some((k.0, k.2, v)),
            Cell::Raw(_) => None,
        })
    }

    /// The text values of a property, to change in place.
    pub fn texts_mut(&mut self, prop: PropId) -> impl Iterator<Item = &mut String> {
        self.rows.iter_mut().filter(move |(k, _)| k.1 == prop).filter_map(|(_, c)| match c {
            Cell::Value(PropValue::Text(t)) => Some(t),
            _ => None,
        })
    }

    pub fn has_object(&self, object: ObjectId) -> bool {
        self.rows.range(object_range(object)).next().is_some()
    }

    /// Whether a record is kept as it was read (no row this version reads) or has a key for
    /// which `odd` holds.
    pub fn any_raw_or(&self, odd: impl Fn(RowKey) -> bool) -> bool {
        !self.stray.is_empty() || self.rows.iter().any(|(k, cell)| matches!(cell, Cell::Raw(_)) || odd(*k))
    }

    /// Whether any row has this property (also one this version cannot read).
    pub fn has_prop(&self, prop: PropId) -> bool {
        self.rows.keys().any(|k| k.1 == prop)
    }

    /// The number of rows of a property.
    pub fn count_prop(&self, prop: PropId) -> usize {
        self.rows.keys().filter(|k| k.1 == prop).count()
    }

    /// The properties that have rows.
    pub fn props(&self) -> std::collections::BTreeSet<PropId> {
        self.rows.keys().map(|k| k.1).collect()
    }

    /// The rows of the properties `pick` takes.
    pub fn count(&self, pick: impl Fn(PropId) -> bool) -> usize {
        self.rows.keys().filter(|k| pick(k.1)).count()
    }

    /// The number of rows of each property `pick` takes, in one scan.
    pub fn counts(&self, pick: impl Fn(PropId) -> bool) -> BTreeMap<PropId, usize> {
        let mut out = BTreeMap::new();
        self.rows.keys().filter(|k| pick(k.1)).for_each(|k| *out.entry(k.1).or_default() += 1);
        out
    }

    /// Whether a row has a property `pick` takes.
    pub fn any_prop(&self, pick: impl Fn(PropId) -> bool) -> bool {
        self.rows.keys().any(|k| pick(k.1))
    }

    /// The first counter of a custom property of `client` after those of rows.
    pub fn next_prop_of(&self, client: u16) -> u64 {
        self.rows.keys().map(|k| k.1).filter(|p| !p.is_builtin() && !p.is_none() && p.client() == client).map(|p| p.counter() + 1).max().unwrap_or(0)
    }

    /// Rows that no definition explains (`known` says whether the registry has the
    /// property), that this version cannot decode, or that have no key at all.
    pub fn unknown(&self, known: impl Fn(PropId) -> bool) -> usize {
        self.stray.len() + self.rows.iter().filter(|(k, c)| matches!(c, Cell::Raw(_)) || !known(k.1)).count()
    }

    /// Removes the rows [`PropRows::unknown`] counts. Returns how many.
    pub fn remove_unknown(&mut self, known: impl Fn(PropId) -> bool) -> usize {
        let before = self.len();
        self.stray.clear();
        self.rows.retain(|k, c| !matches!(c, Cell::Raw(_)) && known(k.1));
        before - self.len()
    }

    /// Removes the rows of the properties `pick` takes. Returns how many.
    pub fn remove_props(&mut self, pick: impl Fn(PropId) -> bool) -> usize {
        let before = self.rows.len();
        self.rows.retain(|k, _| !pick(k.1));
        before - self.rows.len()
    }

    /// Removes the rows of objects `live` does not hold, except those of properties
    /// `known` does not know and those that cannot be decoded (they stay, hidden).
    /// Returns the number removed.
    pub fn retain_objects(&mut self, live: impl Fn(ObjectId) -> bool, known: impl Fn(PropId) -> bool) -> usize {
        let before = self.rows.len();
        self.rows.retain(|k, c| live(k.0) || matches!(c, Cell::Raw(_)) || !known(k.1));
        before - self.rows.len()
    }

    /// Whether `retain_objects` would remove a row.
    pub fn has_dead(&self, live: impl Fn(ObjectId) -> bool, known: impl Fn(PropId) -> bool) -> bool {
        self.rows.iter().any(|(k, c)| !live(k.0) && !matches!(c, Cell::Raw(_)) && known(k.1))
    }

    /// The rows of the objects `pick` selects.
    pub fn extract(&self, pick: impl Fn(ObjectId) -> bool) -> PropRows {
        PropRows { rows: self.rows.iter().filter(|(k, _)| pick(k.0)).map(|(k, c)| (*k, c.clone())).collect(), stray: Vec::new() }
    }

    /// The rows grouped by `owner` of their object, in one pass (objects without an
    /// owner are left out).
    pub fn group_by(&self, owner: impl Fn(ObjectId) -> Option<u64>) -> BTreeMap<u64, PropRows> {
        let mut out: BTreeMap<u64, PropRows> = BTreeMap::new();
        for (k, c) in &self.rows {
            if let Some(o) = owner(k.0) {
                out.entry(o).or_default().rows.insert(*k, c.clone());
            }
        }
        out
    }

    /// Removes the rows of the objects `pick` selects.
    pub fn remove_where(&mut self, pick: impl Fn(ObjectId) -> bool) {
        self.rows.retain(|k, _| !pick(k.0));
    }

    /// Adds the rows of `other`; its rows win.
    pub fn absorb(&mut self, other: PropRows) {
        self.rows.extend(other.rows);
    }

    fn from_records(records: Vec<Value>) -> PropRows {
        let mut rows = PropRows::default();
        for record in records {
            match key_of(&record) {
                Some(key) => {
                    let cell = decode_record(&record).map_or_else(|| Cell::Raw(record), Cell::Value);
                    rows.rows.insert(key, cell);
                }
                None => rows.stray.push(record),
            }
        }
        rows
    }
}

/// Object, property and index of a record.
pub fn key_of(record: &Value) -> Option<RowKey> {
    let object = record.get("object")?.as_u64()?;
    let prop = match record.get("prop")? {
        Value::String(text) => PropId::parse(text).filter(|_| text.contains('.'))?,
        n => PropId::from_legacy(u32::try_from(n.as_u64()?).ok()?),
    };
    let index = match record.get("index") {
        None => 0,
        Some(i) => u16::try_from(i.as_u64()?).ok()?,
    };
    Some((object, prop, index))
}

/// The value of a record with exactly the fields this version writes; anything else
/// (a field or a value shape of a newer version) is not decoded.
fn decode_record(record: &Value) -> Option<PropValue> {
    let fields = record.as_object()?;
    if fields.keys().any(|k| !matches!(k.as_str(), "object" | "prop" | "index" | "value")) {
        return None;
    }
    decode(fields.get("value")?)
}

fn number_value(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or_else(|| Value::String(x.to_string()), Value::Number)
}

pub fn encode(v: &PropValue) -> Value {
    match v {
        PropValue::None => Value::Null,
        PropValue::Text(s) => json!({ "text": s }),
        PropValue::Int(n) => json!({ "int": n }),
        PropValue::Real(x) => json!({ "real": number_value(*x) }),
        PropValue::Bool(b) => json!({ "bool": b }),
        PropValue::Date(s) => json!({ "date": s }),
        PropValue::DateTime(s) => json!({ "datetime": s }),
        PropValue::Quantity { si, group } => json!({ "quantity": number_value(*si), "group": group.key() }),
    }
}

pub fn decode(v: &Value) -> Option<PropValue> {
    let fields = v.as_object()?;
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
    let text = |v: &Value| v.as_str().map(String::from);
    if fields.len() == 2 {
        let group = UnitGroup::from_key(fields.get("group")?.as_str()?)?;
        return Some(PropValue::Quantity { si: number(fields.get("quantity")?)?, group });
    }
    let (tag, value) = fields.iter().next().filter(|_| fields.len() == 1)?;
    match tag.as_str() {
        "text" => Some(PropValue::Text(text(value)?)),
        "int" => Some(PropValue::Int(value.as_i64()?)),
        "real" => Some(PropValue::Real(number(value)?)),
        "bool" => Some(PropValue::Bool(value.as_bool()?)),
        "date" => Some(PropValue::Date(text(value)?)),
        "datetime" => Some(PropValue::DateTime(text(value)?)),
        _ => None,
    }
}

/// A row as written, its fields in the order of a JSON object (`index` left out for 0).
struct Record<'a> {
    key: RowKey,
    value: &'a PropValue,
}

impl Serialize for Record<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (object, prop, index) = self.key;
        let mut m = s.serialize_map(Some(if index > 0 { 4 } else { 3 }))?;
        if index > 0 {
            m.serialize_entry("index", &index)?;
        }
        m.serialize_entry("object", &object)?;
        m.serialize_entry("prop", &prop)?;
        m.serialize_entry("value", &Encoded(self.value))?;
        m.end()
    }
}

/// [`encode`] written straight to a serializer.
struct Encoded<'a>(&'a PropValue);

fn one<S: Serializer, T: Serialize + ?Sized>(s: S, tag: &str, value: &T) -> Result<S::Ok, S::Error> {
    let mut m = s.serialize_map(Some(1))?;
    m.serialize_entry(tag, value)?;
    m.end()
}

impl Serialize for Encoded<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            PropValue::None => s.serialize_unit(),
            PropValue::Text(t) => one(s, "text", t),
            PropValue::Int(n) => one(s, "int", n),
            PropValue::Real(x) => one(s, "real", &number_value(*x)),
            PropValue::Bool(b) => one(s, "bool", b),
            PropValue::Date(t) => one(s, "date", t),
            PropValue::DateTime(t) => one(s, "datetime", t),
            PropValue::Quantity { si, group } => {
                let mut m = s.serialize_map(Some(2))?;
                m.serialize_entry("group", group.key())?;
                m.serialize_entry("quantity", &number_value(*si))?;
                m.end()
            }
        }
    }
}

impl Serialize for PropRows {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.len()))?;
        for (key, cell) in &self.rows {
            match cell {
                Cell::Raw(record) => seq.serialize_element(record)?,
                Cell::Value(value) => seq.serialize_element(&Record { key: *key, value })?,
            }
        }
        for record in &self.stray {
            seq.serialize_element(record)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for PropRows {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<PropRows, D::Error> {
        Ok(PropRows::from_records(Vec::<Value>::deserialize(d)?))
    }
}

/// The stored text of a row: what the text API reads and writes (a quantity as the
/// number of its SI value).
pub fn text_of(v: &PropValue) -> String {
    match v {
        PropValue::Quantity { si, .. } => prop_value::number_text(*si),
        v => v.to_text(),
    }
}
