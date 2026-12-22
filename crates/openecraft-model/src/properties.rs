//! Property database: definitions of the properties of projects, pages, devices,
//! functions, terminals, PLC connection points, cables and parts – built-in and user
//! defined – and reading / changing their values.
//!
//! A property is addressed by its key (`device.rated_voltage`); indexed properties
//! by key and index (`device.supplementary[3]`). Values are stored as text with the
//! object (project, page, device, symbol, cable). Reading a property that has no
//! value falls back to the default of the function definition, then to the
//! property's fallback (usually part data), then to the definition's default.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::functions::{self, FunctionDef};
use crate::model::*;
use crate::model::page_types::DeviceScope;
use crate::symbols::{Func, SymbolDef};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
pub use crate::model::properties::{AcceptProperties, Binding, Bounds, DataType, FormatDef, Group, Library, ObjectClass, PropDef, PropId, PageValues, PlcField, Protection, Replacement, ReplacementTable, SymbolValues, ValueMap, Values};

mod builtin;
pub use crate::model::prop_rows as rows;
use crate::model::prop_value as value;
pub use crate::model::prop_value::PropValue;

impl ObjectClass {
    pub const ALL: [ObjectClass; 8] = [
        ObjectClass::Project,
        ObjectClass::Page,
        ObjectClass::Device,
        ObjectClass::Function,
        ObjectClass::Terminal,
        ObjectClass::PlcPoint,
        ObjectClass::Cable,
        ObjectClass::Part,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ObjectClass::Project => tr("Project"),
            ObjectClass::Page => tr("Page"),
            ObjectClass::Device => tr("Device"),
            ObjectClass::Function => tr("Function"),
            ObjectClass::Terminal => tr("Terminal"),
            ObjectClass::PlcPoint => tr("PLC connection point"),
            ObjectClass::Cable => tr("Cable"),
            ObjectClass::Part => tr("Part"),
        }
    }

    /// Name on the command line.
    pub fn key(self) -> &'static str {
        match self {
            ObjectClass::Project => "project",
            ObjectClass::Page => "page",
            ObjectClass::Device => "device",
            ObjectClass::Function => "function",
            ObjectClass::Terminal => "terminal",
            ObjectClass::PlcPoint => "plc",
            ObjectClass::Cable => "cable",
            ObjectClass::Part => "part",
        }
    }

    pub fn from_key(key: &str) -> Option<ObjectClass> {
        ObjectClass::ALL.into_iter().find(|c| c.key() == key.trim())
    }
}

impl Group {
    pub const ALL: [Group; 24] = [
        Group::General,
        Group::Customer,
        Group::Structure,
        Group::Commercial,
        Group::Electrical,
        Group::Control,
        Group::Contacts,
        Group::Protection,
        Group::Motor,
        Group::Drive,
        Group::Sensor,
        Group::Signal,
        Group::PowerSupply,
        Group::Plc,
        Group::Mechanical,
        Group::Environment,
        Group::Safety,
        Group::Communication,
        Group::Fluid,
        Group::Process,
        Group::Maintenance,
        Group::Documentation,
        Group::Supplementary,
        Group::User,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::General => tr("General"),
            Group::Customer => tr("Customer and plant"),
            Group::Structure => tr("Structure"),
            Group::Commercial => tr("Commercial data"),
            Group::Electrical => tr("Electrical data"),
            Group::Control => tr("Coil and timing"),
            Group::Contacts => tr("Contacts"),
            Group::Protection => tr("Protection"),
            Group::Motor => tr("Motor"),
            Group::Drive => tr("Drive"),
            Group::Sensor => tr("Sensor and measurement"),
            Group::Signal => tr("Signal and operating devices"),
            Group::PowerSupply => tr("Power supply and transformers"),
            Group::Plc => tr("PLC"),
            Group::Mechanical => tr("Mechanical data"),
            Group::Environment => tr("Environment"),
            Group::Safety => tr("Functional safety"),
            Group::Communication => tr("Communication"),
            Group::Fluid => tr("Fluid power"),
            Group::Process => tr("Process engineering"),
            Group::Maintenance => tr("Maintenance"),
            Group::Documentation => tr("Documentation"),
            Group::Supplementary => tr("Supplementary fields"),
            Group::User => tr("User defined"),
        }
    }

    /// Groups shown for every object, whatever its function definition.
    pub fn is_common(self) -> bool {
        matches!(
            self,
            Group::General | Group::Customer | Group::Structure | Group::Commercial | Group::Mechanical | Group::Environment | Group::Maintenance | Group::Documentation | Group::Supplementary | Group::User
        )
    }
}

impl DataType {
    pub const ALL: [DataType; 8] =
        [DataType::Text, DataType::MultiLine, DataType::Integer, DataType::Real, DataType::Bool, DataType::Choice, DataType::Date, DataType::Link];

    pub fn title(self) -> &'static str {
        match self {
            DataType::Text => tr("Text"),
            DataType::MultiLine => tr("Multi-line text"),
            DataType::Integer => tr("Integer"),
            DataType::Real => tr("Number"),
            DataType::Bool => tr("Yes / no"),
            DataType::Choice => tr("Selection list"),
            DataType::Date => tr("Date"),
            DataType::Link => tr("Link"),
            DataType::DateTime => tr("Date and time"),
            DataType::MultiText => tr("Multilingual text"),
            DataType::Quantity => tr("Quantity with unit"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            DataType::Text => "text",
            DataType::MultiLine => "multiline",
            DataType::Integer => "integer",
            DataType::Real => "number",
            DataType::Bool => "bool",
            DataType::Choice => "choice",
            DataType::Date => "date",
            DataType::Link => "link",
            DataType::DateTime => "datetime",
            DataType::MultiText => "multitext",
            DataType::Quantity => "quantity",
        }
    }

    /// Every type; the editor offers `ALL` only, `DateTime`, `MultiText` and
    /// `Quantity` are stored and shown as text until typed values arrive.
    pub const KNOWN: [DataType; 11] = [
        DataType::Text,
        DataType::MultiLine,
        DataType::Integer,
        DataType::Real,
        DataType::Bool,
        DataType::Choice,
        DataType::Date,
        DataType::Link,
        DataType::DateTime,
        DataType::MultiText,
        DataType::Quantity,
    ];

    pub fn from_key(key: &str) -> Option<DataType> {
        let key = key.trim();
        // "decimal" is the name other tools give a real number.
        let key = if key.eq_ignore_ascii_case("decimal") { "number" } else { key };
        DataType::KNOWN.into_iter().find(|t| t.key() == key)
    }
}

/// A level at which the value of a property may be set, from the most general to the
/// most specific (the library level is the definition's own default). The function
/// level stands for the defaults of function definitions, which cover their category
/// and symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverrideLevel {
    Project,
    Function,
    Object,
}

impl OverrideLevel {
    pub const ALL: [OverrideLevel; 3] = [OverrideLevel::Project, OverrideLevel::Function, OverrideLevel::Object];

    pub fn key(self) -> &'static str {
        match self {
            OverrideLevel::Project => "project",
            OverrideLevel::Function => "function",
            OverrideLevel::Object => "object",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            OverrideLevel::Project => tr_const!("Project"),
            OverrideLevel::Function => tr_const!("Function definition"),
            OverrideLevel::Object => tr_const!("Single object"),
        }
    }

    /// The level of a key; `Err` names an unknown one.
    pub fn parse(text: &str) -> Result<OverrideLevel, String> {
        OverrideLevel::ALL.into_iter().find(|l| l.key() == text.trim()).ok_or_else(|| tr_fmt!("Unknown override level: {}", text))
    }

    /// Levels of a comma separated list, as a definition stores them (see `stored`);
    /// `library` stands for the definition's own default and allows no override.
    pub fn parse_list(text: &str) -> Result<Vec<String>, String> {
        let mut out: Vec<String> = Vec::new();
        for t in text.split(',').map(str::trim).filter(|t| !t.is_empty() && *t != "library") {
            let key = OverrideLevel::parse(t)?.key().to_string();
            if !out.contains(&key) {
                out.push(key);
            }
        }
        Ok(OverrideLevel::stored(out))
    }

    /// The list a definition stores for these levels: all three are an empty list (the
    /// default of every file), none is `library` alone.
    pub fn stored(mut levels: Vec<String>) -> Vec<String> {
        levels.retain(|l| OverrideLevel::ALL.iter().any(|a| a.key() == l));
        match levels.len() {
            0 => vec!["library".to_string()],
            n if n == OverrideLevel::ALL.len() => Vec::new(),
            _ => levels,
        }
    }
}

impl PropDef {
    /// Shown name (built-in properties translated).
    pub fn title(&self) -> String {
        match self.builtin.then(|| builtin_name(&self.key)).flatten() {
            Some(name) => tr(name).to_string(),
            None => self.name.clone(),
        }
    }

    /// Shown title of a value of its selection list: a built-in property's translated where
    /// the catalog has it (the stored value stays as it is).
    pub fn choice_title(&self, value: &str) -> String {
        match self.builtin.then(|| openecraft_i18n::translation(value, openecraft_i18n::lang())).flatten() {
            Some(title) => title.to_string(),
            None => value.to_string(),
        }
    }

    /// Value keys of the property: the key itself or `key[1]` … `key[n]`.
    pub fn value_keys(&self) -> Vec<String> {
        if self.indices == 0 {
            vec![self.key.clone()]
        } else {
            (1..=self.indices).map(|i| format!("{}[{i}]", self.key)).collect()
        }
    }

    /// Name of a value key, e.g. "Supplementary field [3]".
    pub fn title_of(&self, value_key: &str) -> String {
        match split_key(value_key).1 {
            Some(i) => format!("{} [{i}]", self.title()),
            None => self.title(),
        }
    }

    /// The value may be set at `level` (a definition without levels allows all).
    pub fn allows(&self, level: OverrideLevel) -> bool {
        self.override_levels.is_empty() || self.override_levels.iter().any(|l| l == level.key())
    }

    /// The value can be changed in the editor (stored or written to its model field): not
    /// for a protected property, which only imports, scripts and plugins (`ReadOnly`) or no
    /// one (`Locked`) change.
    pub fn editable(&self) -> bool {
        self.settable() && self.protection.is_none()
    }

    /// The value can be changed by imports, scripts, plugins and the command line: also
    /// for a read only property, not for a locked one.
    pub fn settable(&self) -> bool {
        !self.read_only && !self.locked() && (self.format.is_empty() || self.allows(OverrideLevel::Object))
    }

    /// Checks and normalises a value for this property ("" = no value): its type, then its
    /// bounds and pattern (roadmap 2.36).
    pub fn check(&self, value: &str) -> Result<String, String> {
        let v = self.check_type(value)?;
        self.check_limits(&v)?;
        Ok(v)
    }

    /// Checks a value as stored (a quantity in SI) against the bounds and the pattern.
    pub fn check_limits(&self, v: &str) -> Result<(), String> {
        if v.is_empty() {
            return Ok(());
        }
        if let Some(b) = self.bounds {
            // A quantity is compared in SI, as it is stored and as its bounds are given.
            let number = match self.ty {
                DataType::Quantity | DataType::Integer | DataType::Real => v.parse::<f64>().ok(),
                _ => None,
            };
            if let Some(x) = number {
                if b.min.is_some_and(|m| x < m) {
                    return Err(tr_fmt!("{}: {} is below the lowest value {}", self.title(), v, value::number_text(b.min.unwrap_or_default())));
                }
                if b.max.is_some_and(|m| x > m) {
                    return Err(tr_fmt!("{}: {} is above the highest value {}", self.title(), v, value::number_text(b.max.unwrap_or_default())));
                }
            }
        }
        if !self.pattern.is_empty() && !crate::format_lang::matches_whole(&self.pattern, v)? {
            return Err(tr_fmt!("{}: \"{}\" does not match the pattern {}", self.title(), v, self.pattern));
        }
        Ok(())
    }

    /// The value can be changed by no one: a locked property (roadmap 2.36).
    pub fn locked(&self) -> bool {
        matches!(self.protection, Protection::Locked | Protection::Unknown)
    }

    /// Checks and normalises a value by the type of this property ("" = no value).
    pub fn check_type(&self, value: &str) -> Result<String, String> {
        let v = value.trim();
        if v.is_empty() {
            return Ok(String::new());
        }
        let bad = || tr_fmt!("{}: invalid value \"{}\" ({})", self.title(), v, self.ty.title());
        match self.ty {
            DataType::Quantity => match self.unit_group() {
                Some(g) => crate::units::parse_in(v, g, g.base()).ok().filter(|x| x.is_finite()).map(value::number_text).ok_or_else(bad),
                None => Ok(v.to_string()),
            },
            DataType::DateTime => value::date_time(v).ok_or_else(bad),
            DataType::Text | DataType::Link => Ok(v.to_string()),
            DataType::MultiLine | DataType::MultiText => Ok(value.trim_end().to_string()),
            DataType::Integer => v.parse::<i64>().map(|n| n.to_string()).map_err(|_| bad()),
            DataType::Real => v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).map(|_| v.replace(',', ".")).ok_or_else(bad),
            DataType::Bool => match v.to_lowercase().as_str() {
                "true" | "yes" | "1" | "x" => Ok("true".into()),
                "false" | "no" | "0" => Ok("false".into()),
                _ if v == tr("Yes") => Ok("true".into()),
                _ if v == tr("No") => Ok("false".into()),
                _ => Err(bad()),
            },
            DataType::Choice if self.choices.is_empty() => Ok(v.to_string()),
            DataType::Choice => self.choices.iter().find(|c| c.eq_ignore_ascii_case(v)).cloned().ok_or_else(|| tr_fmt!("{}: \"{}\" is not one of {}", self.title(), v, self.choices.join(", "))),
            DataType::Date => value::date(v).ok_or_else(bad),
        }
    }

    /// The unit group of a quantity property, if its name is known.
    pub fn unit_group(&self) -> Option<crate::units::UnitGroup> {
        crate::units::UnitGroup::from_key(&self.unit_group)
    }

    /// Value as shown: with unit, yes / no translated.
    pub fn format(&self, value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }
        match self.ty {
            DataType::Bool => match value {
                "true" => tr("Yes").into(),
                "false" => tr("No").into(),
                v => v.into(),
            },
            DataType::Quantity if self.unit_group().is_some() => match self.parse_value(value) {
                PropValue::Quantity { si, group } => {
                    let unit = group.unit(&self.unit).unwrap_or(group.base());
                    format!("{} {}", value::shown(unit.from_si(si)), unit.display)
                }
                _ => value.into(),
            },
            DataType::Real | DataType::Integer if !self.unit.is_empty() && value.parse::<f64>().is_ok() => format!("{value} {}", self.unit),
            _ => value.into(),
        }
    }
}

fn builtin_name(key: &str) -> Option<&'static str> {
    static NAMES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    NAMES.get_or_init(|| builtin::ROWS.iter().map(|r| (r.key, r.name)).collect()).get(key).copied()
}

/// The built-in property definitions.
/// The unit group of a built-in number with a unit that is stored in the project: such a
/// property is a quantity, stored in SI and shown in its unit (#1211). Computed values,
/// fields of the model, settings and part data keep their text.
fn stored_group(r: &builtin::Row) -> Option<crate::units::UnitGroup> {
    let stored = !r.read_only && !r.field && !r.setting && r.class != ObjectClass::Part;
    let number = matches!(r.ty, DataType::Real | DataType::Integer);
    (stored && number && !r.unit.is_empty()).then(|| crate::units::UnitGroup::ALL.iter().copied().find(|g| g.unit(r.unit).is_some())).flatten()
}

pub fn builtin() -> &'static [PropDef] {
    static DEFS: OnceLock<Vec<PropDef>> = OnceLock::new();
    DEFS.get_or_init(|| {
        builtin::ROWS
            .iter()
            .enumerate()
            .map(|(i, r)| PropDef {
                id: PropId(i as u64 + 1),
                key: r.key.into(),
                name: r.name.into(),
                class: r.class,
                group: r.group,
                ty: if stored_group(r).is_some() { DataType::Quantity } else { r.ty },
                unit_group: stored_group(r).map_or_else(String::new, |g| g.key().into()),
                unit: r.unit.into(),
                choices: r.choices.iter().map(|c| c.to_string()).collect(),
                indices: r.indices,
                default: String::new(),
                description: String::new(),
                builtin: true,
                read_only: r.read_only,
                field: r.field,
                fallback: r.fallback.into(),
                setting: r.setting,
                ..Default::default()
            })
            .collect()
    })
}

impl Library {
    /// Whether `self` and `other` hold the same library, a placement or a bound that is not a number too (`==` never
    /// finds such a library equal to itself): compared as printed, where NaN equals NaN and differs from infinity. Entry
    /// by entry, so that a real change prints only the entries that differ; every field is named, so a new one does not
    /// build until it is compared here.
    pub fn same(&self, other: &Library) -> bool {
        fn one<T: PartialEq + std::fmt::Debug>(a: &T, b: &T) -> bool {
            a == b || format!("{a:?}") == format!("{b:?}")
        }
        fn list<T: PartialEq + std::fmt::Debug>(a: &[T], b: &[T]) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| one(x, y))
        }
        let Library { properties, functions, schemes, symbol_schemes, project_defaults, replacements, project_replacements } = self;
        self == other
            || (list(properties, &other.properties)
                && list(functions, &other.functions)
                && list(schemes, &other.schemes)
                && one(symbol_schemes, &other.symbol_schemes)
                && one(project_defaults, &other.project_defaults)
                && list(replacements, &other.replacements)
                && list(project_replacements, &other.project_replacements))
    }

    pub fn is_empty(&self) -> bool {
        self.properties.is_empty() && self.functions.is_empty() && self.schemes.is_empty() && self.symbol_schemes.is_empty() && self.project_defaults.is_empty() && self.replacements.is_empty() && self.project_replacements.is_empty()
    }

    /// The library as a file shared between projects: what is the project's own (the
    /// values set for the whole project, its replacement tables) is left out.
    pub fn for_export(&self) -> Library {
        Library { project_defaults: Default::default(), project_replacements: Vec::new(), ..self.clone() }
    }

    /// Gives every property without an id the next free one of `client` ([`PropId`]), in
    /// the order of the list (so converting a file twice gives the same ids).
    /// Returns the number of ids assigned.
    pub fn assign_ids(&mut self, client: u16) -> usize {
        self.assign_ids_above(client, 0)
    }

    /// [`Library::assign_ids`] that skips the counters below `floor`: the rows of a removed
    /// definition must not come back as the values of another property.
    pub fn assign_ids_above(&mut self, client: u16, floor: u64) -> usize {
        let own = self.properties.iter().map(|d| d.id).filter(|id| !id.is_builtin() && !id.is_none() && id.client() == client);
        let next = own.map(|id| id.counter() + 1).max().unwrap_or(0).max(floor).max(PropId::FIRST_CUSTOM);
        let mut n = 0;
        for d in self.properties.iter_mut().filter(|d| d.id.is_none()) {
            d.id = PropId::make(client, next + n);
            n += 1;
        }
        for d in self.properties.iter_mut().filter(|d| d.name.is_empty()) {
            d.name = d.key.clone();
        }
        n as usize
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Library, String> {
        serde_json::from_str(text).map_err(|e| tr_fmt!("Not a valid property library: {}", e))
    }

    /// Adds or replaces the entries of `other` (properties by id, then key; the rest
    /// by key / name). Returns the number of entries taken over; built-in keys are
    /// skipped. A property whose id another one of this library has gets a new id
    /// with the next free one of `client`.
    pub fn merge(&mut self, other: Library, client: u16) -> usize {
        self.merge_above(other, client, 0)
    }

    /// [`Library::merge`] with new ids from `floor` on ([`Library::assign_ids_above`]).
    pub fn merge_above(&mut self, other: Library, client: u16, floor: u64) -> usize {
        let own = self.bound_formats();
        let bound = other.bound_formats();
        let n = self.merge_entries(other, client, floor);
        self.rebind_formats(own, true);
        self.rebind_formats(bound, false);
        n
    }

    /// The formats of the properties of this library with the keys of the properties their
    /// names are bound to: ids mean something only inside one library.
    pub fn bound_formats(&self) -> Vec<BoundFormat> {
        let key_of = |id: PropId| self.properties.iter().find(|d| d.id == id && !id.is_none()).map(|d| d.key.clone());
        self.properties
            .iter()
            .filter(|d| !d.format.bindings.is_empty())
            .map(|d| BoundFormat { owner: d.id, key: d.key.clone(), text: d.format.text.clone(), places: d.format.bindings.iter().map(|b| (*b, key_of(b.id))).collect() })
            .collect()
    }

    /// Binds the formats that were captured ([`Library::bound_formats`]) before an operation
    /// that may have given properties other ids to the ids their properties have now, by
    /// key. A place whose property has no key here keeps its id when `own` (the format was
    /// this library's and the property is still in it, maybe under another key) and else is
    /// dropped: an id of a foreign library means another property here, and the name is
    /// looked up in the text instead.
    pub(crate) fn rebind_formats(&mut self, bound: Vec<BoundFormat>, own: bool) {
        for f in bound {
            let ids: Vec<Option<PropId>> = f
                .places
                .iter()
                .map(|(b, key)| {
                    let by_key = key.as_ref().and_then(|k| self.properties.iter().find(|d| d.key == *k)).map(|d| d.id);
                    by_key.or_else(|| own.then(|| self.properties.iter().find(|d| d.id == b.id && !b.id.is_none()).map(|d| d.id)).flatten())
                })
                .collect();
            let Some(d) = self.properties.iter_mut().find(|d| (d.key == f.key || (own && !f.owner.is_none() && d.id == f.owner)) && d.format.text == f.text) else { continue };
            d.format.bindings = f.places.iter().zip(ids).filter_map(|((b, _), id)| id.map(|id| Binding { id, ..*b })).collect();
        }
    }

    fn merge_entries(&mut self, other: Library, client: u16, floor: u64) -> usize {
        let mut n = 0;
        for d in other.properties {
            if builtin_def(&d.key).is_some() || check_user_key(&d.key).is_err() {
                continue;
            }
            // The id wins (a renamed key), unless the key is another entry's.
            let by_id = self.properties.iter().position(|x| !d.id.is_none() && x.id == d.id).filter(|&i| !self.properties.iter().enumerate().any(|(j, x)| j != i && x.key == d.key));
            let at = by_id.or_else(|| self.properties.iter().position(|x| x.key == d.key));
            match at {
                Some(i) => {
                    let id = if d.id.is_none() { self.properties[i].id } else { d.id };
                    let taken = self.properties.iter().enumerate().any(|(j, x)| j != i && !id.is_none() && x.id == id);
                    self.properties[i] = PropDef { id: if taken { self.properties[i].id } else { id }, ..d };
                }
                None => {
                    let taken = self.properties.iter().any(|x| !d.id.is_none() && x.id == d.id);
                    self.properties.push(PropDef { id: if taken { PropId(0) } else { d.id }, ..d });
                }
            }
            n += 1;
        }
        self.assign_ids_above(client, floor);
        for f in other.functions {
            if functions::builtin_def(&f.key).is_some() {
                continue;
            }
            match self.functions.iter_mut().find(|x| x.key == f.key) {
                Some(x) => *x = f,
                None => self.functions.push(f),
            }
            n += 1;
        }
        for s in other.schemes {
            if crate::props::builtin_scheme(&s.name).is_some() {
                continue;
            }
            match self.schemes.iter_mut().find(|x| x.name == s.name) {
                Some(x) => *x = s,
                None => self.schemes.push(s),
            }
            n += 1;
        }
        // The default of a symbol variant is a choice of the project, like a project
        // default: a library only fills the variants without one, and only with a scheme
        // that exists.
        for (symbol, scheme) in other.symbol_schemes {
            // By name, or by the ID derived from it (`props::claim_ids`): the library holds no other IDs.
            let derived = |name: &str| Project::derived_library_id(crate::props::KIND, name) == scheme;
            let known = crate::props::builtin_schemes().iter().chain(&self.schemes).any(|x| x.name == scheme || derived(&x.name));
            if known && !self.symbol_schemes.contains_key(&symbol) {
                self.symbol_schemes.insert(symbol, scheme);
                n += 1;
            }
        }
        for (k, v) in other.project_defaults {
            self.project_defaults.entry(k).or_insert(v);
        }
        for t in other.replacements {
            match self.replacements.iter_mut().find(|x| x.name == t.name) {
                Some(x) => *x = t,
                None => self.replacements.push(t),
            }
            n += 1;
        }
        n
    }
}

pub fn builtin_def(key: &str) -> Option<&'static PropDef> {
    crate::schema::builtin_by_name(key)
}

/// The scheme a new symbol of the variant `symbol` (library key) gets, by ID or name: the default
/// of the variant, else the one of the first project function definition of that
/// symbol that names a scheme (built-in definitions have none).
pub fn default_scheme<'a>(prj: &'a Project, symbol: &str) -> Option<&'a crate::props::Scheme> {
    let named = prj.property_db.symbol_schemes.get(symbol).and_then(|n| crate::props::scheme(prj, n));
    let own = || prj.property_db.functions.iter().filter(|d| d.symbol == symbol && !d.scheme.is_empty()).find_map(|d| crate::props::scheme(prj, &d.scheme));
    named.or_else(own)
}

/// Places the default scheme of the variant at a symbol that was placed without one
/// (nothing placed and no scheme chosen yet). Returns whether a scheme was applied.
pub fn apply_default_scheme(prj: &Project, s: &mut SymbolInst) -> bool {
    if !s.scheme.is_empty() || !s.props.is_empty() {
        return false;
    }
    let Some(scheme) = default_scheme(prj, s.library_key()) else { return false };
    crate::props::apply_scheme(&prj.symbol_table(), s, scheme, &crate::props::scheme_id(prj, scheme));
    true
}

/// Places the scheme of a symbol again, for the size the symbol has now: its offsets
/// are relative to the lower right corner.
pub fn place_scheme_again(prj: &Project, s: &mut SymbolInst) {
    if let Some(scheme) = crate::props::scheme(prj, &s.scheme) {
        crate::props::apply_scheme(&prj.symbol_table(), s, scheme, &crate::props::scheme_id(prj, scheme));
    }
}

/// A user key must not look like a built-in one and must be usable in placeholders.
pub fn check_user_key(key: &str) -> Result<(), String> {
    let ok = !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-')) && !key.contains("..");
    if !ok {
        return Err(tr_fmt!("Invalid property key: {}", key));
    }
    if builtin_def(key).is_some() {
        return Err(tr_fmt!("{} is a built-in property", key));
    }
    Ok(())
}

/// Splits `key[3]` into `("key", Some(3))`.
pub fn split_key(key: &str) -> (&str, Option<u16>) {
    if let Some(open) = key.strip_suffix(']').and_then(|k| k.rfind('[')) {
        if let Ok(i) = key[open + 1..key.len() - 1].parse::<u16>() {
            return (&key[..open], Some(i));
        }
    }
    (key, None)
}

/// Definition of a property (built-in first, then the project's own), for a key
/// with or without index.
pub fn def<'a>(prj: &'a Project, key: &str) -> Option<&'a PropDef> {
    let base = split_key(key).0;
    crate::schema::Schema::of(prj).by_name(base)
}

/// A key with an index that the definition does not have is not a property.
pub fn valid_key<'a>(prj: &'a Project, key: &str) -> Option<&'a PropDef> {
    let d = def(prj, key)?;
    match split_key(key).1 {
        None if d.indices == 0 => Some(d),
        Some(i) if i >= 1 && i <= d.indices => Some(d),
        _ => None,
    }
}

/// All definitions: built-in, then the project's own.
pub fn all_defs(prj: &Project) -> impl Iterator<Item = &PropDef> {
    crate::schema::Schema::of(prj).iter()
}

/// Adds or replaces a user defined property.
pub fn define(prj: &mut Project, d: PropDef) -> Result<(), String> {
    check_user_key(&d.key)?;
    if d.name.trim().is_empty() {
        return Err(tr("The property needs a name").into());
    }
    if matches!(d.class, ObjectClass::Part) {
        return Err(tr("Part data is maintained in the parts management").into());
    }
    if !d.unit_group.is_empty() && d.unit_group().is_none() {
        return Err(tr_fmt!("Unknown unit group: {}", d.unit_group));
    }
    if !d.pattern.is_empty() {
        crate::format_lang::matches_whole(&d.pattern, "")?;
    }
    let mut d = PropDef { builtin: false, read_only: false, field: false, fallback: String::new(), ..d };
    // A format has one text for the whole definition; its names are bound below, once the
    // property has its id (it may read itself, which evaluation reports as a cycle).
    let format_text = d.format.text.clone();
    let d_key = d.key.clone();
    if !d.format.is_empty() {
        if d.indices > 0 {
            return Err(tr_fmt!("{} has several values: a format computes one", d.key));
        }
        crate::block_format::parse(&format_text).map_err(|e| crate::block_format::describe(&format_text, &e))?;
    }
    // The same text keeps the bindings it had; only the names without one are bound.
    // A text that differs (a draft opened before a rename) brings its own bindings: only those
    // that still fall on a name of the text are used.
    let stored = prj.property_db.properties.iter().find(|x| x.key == d.key).filter(|x| x.format.text == format_text).map(|x| x.format.bindings.clone());
    let kept: Vec<Binding> = stored.unwrap_or_else(|| d.format.bindings.clone());
    d.format = FormatDef::default();
    if !d.override_levels.is_empty() {
        d.override_levels = OverrideLevel::parse_list(&d.override_levels.join(","))?;
    }
    // A definition that can no longer take region values drops the flag instead of being refused,
    // so that a draft carrying it along (the editor shows no control for it) still saves.
    d.inherit_from_region &= inherits_from_regions(&d) && format_text.trim().is_empty();
    // Only texts are translated; a definition changed to another type drops the flag.
    d.translate &= matches!(d.ty, DataType::Text | DataType::MultiLine);
    // The default is stored like a value: a quantity in SI, so the text API never mixes units.
    // The stored default itself is not read again (a re-save would take SI as the display unit).
    let old = prj.property_db.properties.iter().find(|x| x.key == d.key);
    if old.is_none_or(|o| o.default != d.default || o.ty != d.ty || o.unit_group != d.unit_group) {
        d.default = d.check(&d.default)?;
    }
    // Bounds or a pattern given later hold for a default kept as it is too.
    d.check_limits(&d.default)?;
    if let Some(old) = old {
        // Values in SI of one group are not values of another: refuse instead of rereading them.
        if quantity_group(old) != quantity_group(&d) && has_values(prj, old) {
            return Err(tr_fmt!("{} has values: remove them before changing its unit group or type", d.key));
        }
    }
    if old.is_none() {
        // Values regions kept from an earlier definition of the key ([`undefine`]) stay where the
        // new definition accepts them.
        for r in prj.pages.iter_mut().flat_map(|pg| pg.regions.iter_mut()) {
            r.values.retain(|k, v| split_key(k).0 != d.key || d.check(v).map(|c| *v = c).is_ok());
        }
    }
    match prj.property_db.properties.iter_mut().find(|x| x.key == d.key) {
        // A redefinition keeps the identity.
        Some(x) => *x = PropDef { id: x.id, ..d },
        None => prj.property_db.properties.push(PropDef { id: PropId(0), ..d }),
    }
    let floor = prj.property_rows.next_prop_of(prj.client);
    prj.property_db.assign_ids_above(prj.client, floor);
    if !format_text.trim().is_empty() {
        let bound = def(prj, &d_key).map(|x| crate::block_format::bind(prj, x, &format_text, &kept)).transpose()?;
        if let (Some(f), Some(x)) = (bound, prj.property_db.properties.iter_mut().find(|x| x.key == d_key)) {
            x.format = f;
        }
        // The text names the properties as they are called now.
        for (i, f) in crate::block_format::refreshed(prj) {
            prj.property_db.properties[i].format = f;
        }
    }
    Ok(())
}

/// `min..max`, either side may be empty ("" = no bounds).
pub fn parse_bounds(text: &str) -> Result<Option<Bounds>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let bad = || tr_fmt!("Not bounds as min..max: {}", text);
    let (lo, hi) = text.split_once("..").ok_or_else(bad)?;
    let side = |s: &str| -> Result<Option<f64>, String> {
        let s = s.trim();
        if s.is_empty() { Ok(None) } else { s.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).map(Some).ok_or_else(bad) }
    };
    let b = Bounds { min: side(lo)?, max: side(hi)? };
    if b.min.zip(b.max).is_some_and(|(a, z)| a > z) {
        return Err(bad());
    }
    Ok(Some(b))
}

impl Bounds {
    /// As `parse_bounds` reads it.
    pub fn text(&self) -> String {
        format!("{}..{}", self.min.map(|x| x.to_string()).unwrap_or_default(), self.max.map(|x| x.to_string()).unwrap_or_default())
    }
}

/// Merges a library into the definitions of the project ([`Library::merge`]) the way
/// [`define`] would: a new id never is one whose rows are left, and a definition with
/// values keeps its quantity unit group (its entry is skipped, as the values are SI of
/// that group). Returns the number of entries taken over.
pub fn merge_library(prj: &mut Project, lib: Library) -> usize {
    let bound = lib.bound_formats();
    merge_library_bound(prj, lib, bound)
}

/// [`merge_library`] with the formats of the library as they were captured
/// ([`Library::bound_formats`]) before the caller changed the ids of its properties.
pub fn merge_library_bound(prj: &mut Project, mut lib: Library, bound: Vec<BoundFormat>) -> usize {
    lib.properties.retain(|d| {
        let old = prj.property_db.properties.iter().find(|x| x.key == d.key || (!d.id.is_none() && x.id == d.id));
        old.is_none_or(|o| quantity_group(o) == quantity_group(d) || !has_values(prj, o))
    });
    // A pattern that is no regular expression would refuse every value: it is not taken over.
    for d in &mut lib.properties {
        if !d.pattern.is_empty() && crate::format_lang::matches_whole(&d.pattern, "").is_err() {
            d.pattern.clear();
        }
    }
    // A function default at a level its property does not allow is not taken over.
    let own = lib.properties.clone();
    for f in &mut lib.functions {
        f.settle_kind(&prj.symbol_table());
        // Pairs written right are normalised; others stay as written, marked where shown.
        if let Ok(t) = crate::functions::refit_through(f, &crate::functions::through_points(prj, f)) {
            f.through = t;
        }
        f.defaults.retain(|k, v| {
            let name = split_key(k).0;
            let pd = own.iter().find(|d| d.key == name).or_else(|| valid_key(prj, k));
            v.trim().is_empty() || pd.is_none_or(|d| d.allows(OverrideLevel::Function))
        });
    }
    // An id with rows but no definition is a removed property's: its rows stay hidden.
    for d in &mut lib.properties {
        if !d.id.is_none() && prj.property_rows.has_prop(d.id) && !prj.property_db.properties.iter().any(|x| x.id == d.id) {
            d.id = PropId(0);
        }
    }
    let floor = prj.property_rows.next_prop_of(prj.client);
    let client = prj.client;
    let n = prj.property_db.merge_above(lib, client, floor);
    crate::props::claim_ids(prj);
    prj.property_db.rebind_formats(bound, false);
    for (i, f) in crate::block_format::refreshed(prj) {
        prj.property_db.properties[i].format = f;
    }
    n
}

/// The format of a property of a library with the keys of the properties it reads, to be
/// bound again after the library was merged ([`Library::merge_above`]).
pub struct BoundFormat {
    /// The id of the property the format belongs to.
    owner: PropId,
    key: String,
    text: String,
    /// The places of its bindings and the key of the property each stood for.
    places: Vec<(Binding, Option<String>)>,
}

fn quantity_group(p: &PropDef) -> Option<String> {
    (p.ty == DataType::Quantity).then(|| p.unit_group.trim().to_string())
}

/// Whether the definition can take values of regions ([`PropDef::inherit_from_region`]): a
/// property of devices, functions, terminals or PLC points without a format (a format is computed, not inherited) that
/// allows a value per object: a region gives its objects a value as if it was their own, so it
/// never wins over a value the definition keeps to the project or the function definitions.
pub fn inherits_from_regions(d: &PropDef) -> bool {
    let classes = if d.kinds.is_empty() { std::slice::from_ref(&d.class) } else { &d.kinds[..] };
    classes.iter().all(|c| matches!(c, ObjectClass::Device | ObjectClass::Function | ObjectClass::Terminal | ObjectClass::PlcPoint))
        && d.format.is_empty()
        && d.allows(OverrideLevel::Object)
}

/// Whether any object has a value of the user defined property, as a row or as text.
fn has_values(prj: &Project, d: &PropDef) -> bool {
    let has = |v: &Values| v.keys().any(|k| split_key(k).0 == d.key);
    prj.property_rows.has_prop(d.id)
        || has(&prj.property_db.project_defaults)
        || prj.property_db.functions.iter().any(|f| has(&f.defaults))
        || has(&prj.info.properties)
        || prj.pages.iter().any(|pg| has(pg.values.rest()) || pg.symbols.iter().any(|s| has(s.values.rest())) || pg.regions.iter().any(|r| has(&r.values)))
        || prj.devices.values().any(|x| has(&x.values))
        || prj.cables.iter().any(|c| has(&c.values))
}

impl Project {
    /// Moves the text values of custom and unit properties from the `values` maps of the
    /// project, pages, symbols, devices and cables into property rows (the upgrade to
    /// file format 4; built-in quantities since #1211, converted to SI by [`from_map`]). A value of an object that has a row already stays in its map, where
    /// the row hides it. Returns the number moved.
    pub fn move_values_to_rows(&mut self) -> usize {
        self.sync_device_ids();
        let backed: BTreeMap<String, PropDef> = crate::schema::Schema::of(self).iter().filter(|d| rows_backed(d)).map(|d| (d.key.clone(), d.clone())).collect();
        if backed.is_empty() {
            return 0;
        }
        let mut found: Vec<(rows::ObjectId, PropId, u16, PropValue)> = Vec::new();
        let mut collect = |object: rows::ObjectId, values: &Values| {
            for (key, text) in values {
                let (name, index) = split_key(key);
                if let Some(d) = backed.get(name).filter(|_| !text.is_empty()) {
                    let text = from_map(d, text);
                    // Text that would not come back the same (an unknown word, "007") stays text.
                    let value = Some(d.parse_value(&text)).filter(|v| d.ty == DataType::Quantity || rows::text_of(v) == *text).unwrap_or_else(|| PropValue::Text(text.to_string()));
                    found.push((object, d.id, index.unwrap_or(0), value));
                }
            }
        };
        collect(0, &self.info.properties);
        for pg in &self.pages {
            // The keys of the fields of a page or a symbol are no rows.
            collect(pg.id, pg.values.rest());
            pg.symbols.iter().for_each(|s| collect(s.id, s.values.rest()));
        }
        for (tag, d) in &self.devices {
            if let Some(id) = self.names.get(tag) {
                collect(*id, &d.values);
            }
        }
        self.cables.iter().for_each(|c| collect(c.id, &c.values));
        let moved = found.len();
        for (object, prop, index, value) in found {
            if self.property_rows.get(object, prop, index).is_none() {
                self.property_rows.set(object, prop, index, Some(value));
            }
        }
        let gone = |k: &str| backed.contains_key(split_key(k).0);
        self.info.properties.retain(|k, _| !gone(k));
        for pg in &mut self.pages {
            pg.values.retain(|k, _| !gone(k));
            pg.symbols.iter_mut().for_each(|s| s.values.retain(|k, _| !gone(k)));
        }
        self.devices.values_mut().for_each(|d| d.values.retain(|k, _| !gone(k)));
        self.cables.iter_mut().for_each(|c| c.values.retain(|k, _| !gone(k)));
        moved
    }
}

/// The rows of an object as key and text, the way the `values` of an object that is
/// copied hold them (clipboard, macros).
pub fn row_texts(prj: &Project, object: rows::ObjectId) -> Vec<(String, String)> {
    let schema = crate::schema::Schema::of(prj);
    prj.property_rows
        .of_object(object)
        .filter_map(|(prop, index, value)| {
            let key = &schema.by_id(prop)?.key;
            let d = schema.by_id(prop)?;
            Some((if index > 0 { format!("{key}[{index}]") } else { key.clone() }, to_map(d, &rows::text_of(value))))
        })
        .collect()
}

/// The `values` of an object with its rows as text (a row hides the text of its key):
/// what the object held before file format 4.
fn merged_values(prj: &Project, object: rows::ObjectId, values: &Values) -> Values {
    let mut out = values.clone();
    out.extend(row_texts(prj, object));
    out
}

/// The pages with the rows of their objects as text values. Revisions, baselines and the
/// comparison between projects read pages this way: a snapshot of an older file holds
/// its values in the maps, one of a newer file has them in its rows, and both look
/// the same.
pub fn pages_with_rows(prj: &Project) -> std::borrow::Cow<'_, [Page]> {
    let has = |pg: &Page| prj.property_rows.has_object(pg.id) || pg.symbols.iter().any(|s| prj.property_rows.has_object(s.id));
    if prj.property_rows.is_empty() || !prj.pages.iter().any(has) {
        return std::borrow::Cow::Borrowed(&prj.pages);
    }
    let mut pages = prj.pages.clone();
    for pg in pages.iter_mut().filter(|pg| has(pg)) {
        pg.values.extend(row_texts(prj, pg.id));
        for s in &mut pg.symbols {
            s.values.extend(row_texts(prj, s.id));
        }
    }
    std::borrow::Cow::Owned(pages)
}

/// The devices with their rows as text values ([`pages_with_rows`]).
pub fn devices_with_rows(prj: &Project) -> std::borrow::Cow<'_, ByDevice<DeviceData>> {
    let has = |tag: &String| prj.device_id(tag).is_some_and(|id| prj.property_rows.has_object(id));
    if prj.property_rows.is_empty() || !prj.devices.keys().any(has) {
        return std::borrow::Cow::Borrowed(&prj.devices);
    }
    let mut devices = prj.devices.clone();
    for (tag, d) in devices.iter_mut().filter(|(t, _)| has(t)) {
        d.values = merged_values(prj, prj.device_id(tag).unwrap_or(0), &d.values);
    }
    std::borrow::Cow::Owned(devices)
}

/// The cables with their rows as text values ([`pages_with_rows`]).
pub fn cables_with_rows(prj: &Project) -> std::borrow::Cow<'_, [Cable]> {
    if prj.property_rows.is_empty() || !prj.cables.iter().any(|c| prj.property_rows.has_object(c.id)) {
        return std::borrow::Cow::Borrowed(&prj.cables);
    }
    let mut cables = prj.cables.clone();
    for c in cables.iter_mut().filter(|c| prj.property_rows.has_object(c.id)) {
        c.values = merged_values(prj, c.id, &c.values);
    }
    std::borrow::Cow::Owned(cables)
}

/// The project information with its rows as text values ([`pages_with_rows`]).
pub fn info_with_rows(prj: &Project) -> std::borrow::Cow<'_, ProjectInfo> {
    if !prj.property_rows.has_object(0) {
        return std::borrow::Cow::Borrowed(&prj.info);
    }
    let mut info = prj.info.clone();
    info.properties = merged_values(prj, 0, &info.properties);
    std::borrow::Cow::Owned(info)
}

/// The number of rows no definition explains or this version cannot read: values of a
/// newer file, or of a property that was removed. They are kept and written back.
pub fn unknown_rows(prj: &Project) -> usize {
    let schema = crate::schema::Schema::of(prj);
    prj.property_rows.unknown(|id| schema.by_id(id).is_some())
}

/// Removes the rows [`unknown_rows`] counts. Returns how many.
pub fn remove_unknown_rows(prj: &mut Project) -> usize {
    let schema = crate::schema::Schema::of(prj);
    let known: std::collections::BTreeSet<_> = prj.property_rows.props().into_iter().filter(|id| schema.by_id(*id).is_some()).collect();
    prj.property_rows.remove_unknown(|id| known.contains(&id))
}

/// Values of user defined properties kept at a level their definition no longer allows (roadmap 2.14):
/// key, level and number of values. The walk does not read them ([`provide`]); they apply again when the
/// level is allowed again. Region values count as the object level, which they stand in for.
pub fn disallowed_values(prj: &Project) -> Vec<(String, OverrideLevel, usize)> {
    let narrowed: Vec<&PropDef> = prj.property_db.properties.iter().filter(|d| !d.override_levels.is_empty()).collect();
    if narrowed.is_empty() {
        return Vec::new();
    }
    // The slice of a check, read with every analysis: one walk per level for all definitions.
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for level in OverrideLevel::ALL {
        let keys: std::collections::BTreeSet<&str> = narrowed.iter().filter(|d| !d.allows(level)).map(|d| d.key.as_str()).collect();
        if keys.is_empty() {
            continue;
        }
        let mut count = |k: &str| {
            if let Some(key) = keys.get(split_key(k).0) {
                *counts.entry((*key, level.key())).or_default() += 1;
            }
        };
        match level {
            OverrideLevel::Project => prj.property_db.project_defaults.keys().for_each(|k| count(k)),
            OverrideLevel::Function => prj.property_db.functions.iter().flat_map(|f| f.defaults.keys()).for_each(|k| count(k)),
            OverrideLevel::Object => {
                prj.info.properties.keys().for_each(|k| count(k));
                for pg in &prj.pages {
                    pg.values.iter().for_each(|(k, _)| count(k.as_ref()));
                    pg.symbols.iter().flat_map(|s| s.values.iter()).for_each(|(k, _)| count(k.as_ref()));
                    pg.regions.iter().flat_map(|r| r.values.keys()).for_each(|k| count(k));
                }
                prj.devices.values().flat_map(|x| x.values.keys()).for_each(|k| count(k));
                prj.cables.iter().flat_map(|c| c.values.keys()).for_each(|k| count(k));
                let ids: HashMap<PropId, &str> = narrowed.iter().filter(|d| keys.contains(d.key.as_str())).map(|d| (d.id, d.key.as_str())).collect();
                for (id, n) in prj.property_rows.counts(|id| ids.contains_key(&id)) {
                    *counts.entry((ids[&id], level.key())).or_default() += n;
                }
            }
        }
    }
    let mut out = Vec::new();
    for d in &narrowed {
        for level in OverrideLevel::ALL {
            if let Some(n) = counts.get(&(d.key.as_str(), level.key())).filter(|n| **n > 0) {
                out.push((d.key.clone(), level, *n));
            }
        }
    }
    out
}

/// Removes the values [`disallowed_values`] lists. Returns how many.
pub fn remove_disallowed_values(prj: &mut Project) -> usize {
    let found = disallowed_values(prj);
    let at = |level: OverrideLevel| found.iter().filter(|(_, l, _)| *l == level).map(|(k, ..)| k.clone()).collect::<std::collections::BTreeSet<String>>();
    let (project, function, object) = (at(OverrideLevel::Project), at(OverrideLevel::Function), at(OverrideLevel::Object));
    prj.property_db.project_defaults.retain(|k, _| !project.contains(split_key(k).0));
    prj.property_db.functions.iter_mut().for_each(|f| f.defaults.retain(|k, _| !function.contains(split_key(k).0)));
    if !object.is_empty() {
        let ids: std::collections::BTreeSet<PropId> = object.iter().filter_map(|k| def(prj, k)).map(|d| d.id).collect();
        prj.property_rows.remove_props(|id| ids.contains(&id));
        let purge = |v: &mut Values| v.retain(|k, _| !object.contains(split_key(k).0));
        purge(&mut prj.info.properties);
        prj.pages.iter_mut().for_each(|pg| pg.values.edit(purge));
        prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).for_each(|s| s.values.edit(purge));
        prj.pages.iter_mut().flat_map(|pg| pg.regions.iter_mut()).for_each(|r| purge(&mut r.values));
        prj.devices.values_mut().for_each(|d| purge(&mut d.values));
        prj.cables.iter_mut().for_each(|c| purge(&mut c.values));
    }
    found.iter().map(|(.., n)| n).sum()
}

/// Removes a user defined property and its values in the `values` maps. Its rows stay,
/// hidden (their id is not given again, see [`define`]), so the values come back when
/// the definition is restored from a library; so do the values of regions, which nothing
/// reads without the definition (a definition of the key keeps those it accepts). Returns the
/// number of values removed or hidden.
pub fn undefine(prj: &mut Project, key: &str) -> Result<usize, String> {
    let Some(i) = prj.property_db.properties.iter().position(|d| d.key == key) else {
        return Err(tr_fmt!("No user defined property {}", key));
    };
    let in_regions = |k: &String| split_key(k).0 == key;
    let hidden = prj.property_rows.count_prop(prj.property_db.properties[i].id) + prj.pages.iter().flat_map(|pg| pg.regions.iter()).map(|r| r.values.keys().filter(|k| in_regions(k)).count()).sum::<usize>();
    prj.property_db.properties.remove(i);
    let mut n = 0;
    let mut purge = |v: &mut Values| {
        let before = v.len();
        v.retain(|k, _| split_key(k).0 != key);
        n += before - v.len();
    };
    purge(&mut prj.info.properties);
    purge(&mut prj.property_db.project_defaults);
    prj.pages.iter_mut().for_each(|pg| pg.values.edit(&mut purge));
    prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).for_each(|s| s.values.edit(&mut purge));
    prj.devices.values_mut().for_each(|d| purge(&mut d.values));
    prj.cables.iter_mut().for_each(|c| purge(&mut c.values));
    for s in prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()) {
        s.props.retain(|pp| split_key(&pp.key).0 != key);
    }
    Ok(n + hidden)
}

// ----------------------------------------------------------------------- objects

/// An object that has properties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Object {
    Project,
    /// Page id.
    Page(u64),
    /// Device tag.
    Device(String),
    /// Symbol id: function, terminal and PLC connection point properties.
    Function(u64),
    /// Cable tag.
    Cable(String),
    /// Part number.
    Part(String),
    /// A point-to-point connection, a lookup key like `Function`: its properties come
    /// from the analysis, where a report over the connections reads them
    /// ([`DerivedKind::Connection`]).
    Connection(crate::model::connection::ConnectionKey),
    /// A wire by its id; a view of the root `wire_unit` keys a numbering unit by its first wire. It
    /// has no properties.
    Wire(u64),
    /// A message of the project check by the key of its finding (`Issue::finding_key`); a view of
    /// the root `issue` keys its rows so. It has no properties and is known only to the check.
    Issue(String),
    /// A comment of the review by its id (root `comment` of a view). It has no properties.
    Comment(u64),
    /// An object of an analysis (a net, a PLC channel, a hose, a PCT loop, a marker, a connection, a terminal, a plug pin, a connection point, a core, a route, a bundle, a field cable, a bonding conductor or point): its kind and its index among the rows of one
    /// report run. Valid only within that run, never stored.
    Derived(DerivedKind, u32),
}

/// The kind of an [`Object::Derived`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DerivedKind {
    Net,
    PlcChannel,
    Hose,
    Tubing,
    Loop,
    Marker,
    /// A connection, by its place in the list: several can have one key.
    Connection,
    /// A connection at a terminal, or a terminal without one.
    Terminal,
    /// A connection at a pin of a plug, or a pin without one.
    PlugPin,
    /// A connection at a connection point of a device, or a point without one.
    ConnectionPoint,
    /// A connection on a core of a cable, or a core without one.
    CableCore,
    /// A terminal strip.
    TerminalStrip,
    /// An element of a terminal strip on the rail: a terminal, a spare terminal, an end bracket or an end plate.
    StripElement,
    /// A wire, cable or tube routed in 3D.
    Route,
    /// A bundle of the 3D routing.
    Bundle,
    /// A field cable planned through the route network.
    FieldCable,
    /// A bonding conductor or a bonding point.
    Bonding,
}

impl DerivedKind {
    /// The name of the kind in paths and object references (`net:3`).
    pub fn key(self) -> &'static str {
        match self {
            DerivedKind::Net => "net",
            DerivedKind::PlcChannel => "plc",
            DerivedKind::Hose => "hose",
            DerivedKind::Tubing => "tubing",
            DerivedKind::Loop => "loop",
            DerivedKind::Marker => "marker",
            DerivedKind::Connection => "connection",
            DerivedKind::Terminal => "terminal",
            DerivedKind::PlugPin => "plug_pin",
            DerivedKind::ConnectionPoint => "connection_point",
            DerivedKind::CableCore => "cable_core",
            DerivedKind::TerminalStrip => "terminal_strip",
            DerivedKind::StripElement => "strip_element",
            DerivedKind::Route => "route",
            DerivedKind::Bundle => "bundle",
            DerivedKind::FieldCable => "field_cable",
            DerivedKind::Bonding => "bonding",
        }
    }

    /// The properties of a row, in the order its values are given in; formats read them as `name` or `net.name`.
    /// A check of a definition takes the names from here.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            DerivedKind::Net => &["name", "named", "type", "kind", "voltage", "color", "cross_section", "connection_points", "pages"],
            DerivedKind::PlcChannel => &[
                "card", "address", "type", "function_text", "connected", "location", "symbolic", "data_type", "channel", "terminal", "station", "controller", "rack",
                "slot", "byte", "bit",
            ],
            DerivedKind::Hose => &[
                "number", "from", "to", "medium", "medium_code", "size", "color", "length", "page", "routed", "cut_length", "type", "kind", "part", "fitting_from",
                "fitting_to", "pressure", "bends", "length_text",
            ],
            DerivedKind::Tubing => &["type", "kind", "size", "medium", "medium_code", "part", "pieces", "length", "length_text", "bends", "fittings"],
            DerivedKind::Loop => &["name", "description", "functions", "variable", "range", "devices", "status", "status_code", "variable_code", "defined", "missing"],
            DerivedKind::Marker => &["material", "category", "category_code", "text", "count", "enclosure", "group"],
            DerivedKind::Connection => &[
                "number", "potential", "from", "to", "page", "color", "cross_section", "cable", "core", "wire_type", "key", "from_device", "to_device", "to_page",
                "harness", "route_traced",
            ],
            DerivedKind::Terminal => &["strip", "terminal", "side", "side_code", "target", "number", "cable", "core", "color", "cross_section", "page"],
            DerivedKind::PlugPin => &["plug", "pin", "side", "side_code", "target", "number", "cable", "core", "color", "cross_section", "page"],
            DerivedKind::ConnectionPoint => &["device", "point", "function", "symbol", "target", "number", "cable", "core", "color", "cross_section", "page"],
            DerivedKind::CableCore => &[
                "cable", "type", "length", "length_text", "source", "core", "target", "number", "potential", "cross_section", "reserve",
            ],
            DerivedKind::TerminalStrip => &["strip", "description", "enclosure", "terminals", "spares", "connected", "jumpers", "length", "length_text", "parts", "pages"],
            DerivedKind::StripElement => &["strip", "number", "element", "kind", "designation", "jumper", "part", "width", "width_text", "start", "end", "place"],
            DerivedKind::Route => &[
                "kind", "designation", "from", "to", "class", "enclosures", "length", "cut_length", "free_air", "length_text", "cut_length_text", "free_air_text",
                "bundles", "routed", "status",
            ],
            DerivedKind::Bundle => &["name", "items", "diameter", "diameter_text", "length", "length_text", "classes", "branches", "cable_ties", "contents"],
            DerivedKind::FieldCable => &[
                "cable", "from", "to", "class", "route", "network", "length", "cut_length", "network_text", "length_text", "cut_length_text", "routed", "status",
            ],
            DerivedKind::Bonding => &["from", "to", "kind", "cross_section", "length", "length_text", "part", "point", "bonded", "state"],
        }
    }

    /// The property of a row that the names of a path stand for.
    pub fn property(self, names: &[String]) -> Option<&'static str> {
        let name = match names {
            [name] => name,
            [kind, name] if kind == self.key() => name,
            _ => return None,
        };
        self.names().iter().find(|n| *n == name).copied()
    }
}

impl Object {
    pub fn title(&self, prj: &Project) -> String {
        match self {
            Object::Project => tr("Project").into(),
            Object::Page(id) => prj.pages.iter().find(|p| p.id == *id).map(|p| tr_fmt!("Page {}", p.name)).unwrap_or_default(),
            Object::Device(tag) => tr_fmt!("Device {}", tag),
            Object::Function(id) => match find_symbol(prj, *id) {
                Some((_, s)) => {
                    let name = prj.symbol(&s.sym).map(|d| tr(d.name)).unwrap_or("?");
                    format!("{} {name} {}", s.tag, if s.label.is_empty() { s.pins.join("-") } else { s.label.clone() }).trim().to_string()
                }
                None => String::new(),
            },
            Object::Cable(tag) => tr_fmt!("Cable {}", tag),
            Object::Part(number) => tr_fmt!("Part {}", number),
            Object::Connection(key) => tr_fmt!("Connection {}", key),
            Object::Wire(id) => tr_fmt!("Wire {}", id),
            Object::Issue(key) => tr_fmt!("Message {}", key),
            Object::Comment(id) => tr_fmt!("Comment {}", id),
            Object::Derived(DerivedKind::Net, i) => tr_fmt!("Net {}", i + 1),
            Object::Derived(DerivedKind::PlcChannel, i) => tr_fmt!("PLC channel {}", i + 1),
            Object::Derived(DerivedKind::Hose, i) => tr_fmt!("Hose {}", i + 1),
            Object::Derived(DerivedKind::Tubing, i) => tr_fmt!("Tubing {}", i + 1),
            Object::Derived(DerivedKind::Loop, i) => tr_fmt!("PCT loop {}", i + 1),
            Object::Derived(DerivedKind::Marker, i) => tr_fmt!("Marker {}", i + 1),
            Object::Derived(DerivedKind::Connection, i) => tr_fmt!("Connection {}", i + 1),
            Object::Derived(DerivedKind::Terminal, i) => tr_fmt!("Terminal {}", i + 1),
            Object::Derived(DerivedKind::PlugPin, i) => tr_fmt!("Plug pin {}", i + 1),
            Object::Derived(DerivedKind::ConnectionPoint, i) => tr_fmt!("Connection point {}", i + 1),
            Object::Derived(DerivedKind::CableCore, i) => tr_fmt!("Core {}", i + 1),
            Object::Derived(DerivedKind::TerminalStrip, i) => tr_fmt!("Terminal strip {}", i + 1),
            Object::Derived(DerivedKind::StripElement, i) => tr_fmt!("Strip element {}", i + 1),
            Object::Derived(DerivedKind::Route, i) => tr_fmt!("Route {}", i + 1),
            Object::Derived(DerivedKind::Bundle, i) => tr_fmt!("Bundle {}", i + 1),
            Object::Derived(DerivedKind::FieldCable, i) => tr_fmt!("Field cable {}", i + 1),
            Object::Derived(DerivedKind::Bonding, i) => tr_fmt!("Bonding {}", i + 1),
        }
    }

    /// The object exists in the project (parts: in the project parts).
    pub fn exists(&self, prj: &Project) -> bool {
        match self {
            Object::Project => true,
            Object::Page(id) => prj.pages.iter().any(|p| p.id == *id),
            Object::Device(tag) => !tag.is_empty() && (prj.devices.contains_key(tag) || prj.pages.iter().flat_map(|pg| pg.symbols.iter()).any(|s| s.tag == *tag)),
            Object::Function(id) => find_symbol(prj, *id).is_some(),
            Object::Cable(tag) => prj.cable(tag).is_some(),
            Object::Part(number) => prj.parts.iter().any(|p| p.number == *number),
            // Both connection points are placed; whether they are connected is the analysis's
            // to say (`Analysis::connection`).
            Object::Connection(key) => key.ends().iter().all(|&(id, pin)| find_symbol(prj, id).is_some_and(|(_, s)| prj.symbol(&s.sym).is_some_and(|d| pin < d.pins.len()))),
            Object::Wire(id) => prj.pages.iter().any(|p| p.wires.iter().any(|w| w.id == *id)),
            Object::Comment(id) => prj.review.live_comments().any(|c| c.id == *id),
            Object::Issue(_) | Object::Derived(..) => false,
        }
    }

    /// Classes of the properties this object has.
    pub fn classes(&self, prj: &Project) -> Vec<ObjectClass> {
        match self {
            Object::Project => vec![ObjectClass::Project],
            Object::Page(_) => vec![ObjectClass::Page],
            Object::Device(_) => vec![ObjectClass::Device, ObjectClass::Part],
            Object::Function(id) => {
                let func = function_at(prj, *id).and_then(|(_, s)| prj.symbol(&s.sym)).map(|d| d.func);
                match func {
                    Some(Func::Terminal) => vec![ObjectClass::Function, ObjectClass::Terminal, ObjectClass::Part],
                    Some(Func::Plc) => vec![ObjectClass::Function, ObjectClass::PlcPoint, ObjectClass::Part],
                    _ => vec![ObjectClass::Function, ObjectClass::Part],
                }
            }
            Object::Cable(_) => vec![ObjectClass::Cable],
            Object::Part(_) => vec![ObjectClass::Part],
            Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) => Vec::new(),
            Object::Derived(..) => vec![],
        }
    }

    /// Parses `project`, `page:<name>`, `device:<tag>`, `function:<symbol id>`,
    /// `cable:<tag>`, `part:<number>`, `connection:<symbol id>:<pin>-<symbol id>:<pin>`, `wire:<id>`,
    /// `comment:<id>` (command line).
    pub fn parse(prj: &Project, text: &str) -> Result<Object, String> {
        let (kind, arg) = text.split_once(':').map(|(k, a)| (k.trim(), a.trim())).unwrap_or((text.trim(), ""));
        let obj = match kind {
            "project" => Object::Project,
            "page" => Object::Page(crate::structure::find_page(prj, arg)?.map(|i| prj.pages[i].id).ok_or_else(|| tr_fmt!("No page {}", arg))?),
            "device" => Object::Device(arg.into()),
            "function" | "symbol" => Object::Function(arg.parse().map_err(|_| tr_fmt!("Not a symbol id: {}", arg))?),
            "cable" => Object::Cable(arg.into()),
            "part" => Object::Part(arg.into()),
            "connection" => Object::Connection(arg.parse().map_err(|()| tr_fmt!("No such object: {}", text))?),
            "wire" => Object::Wire(arg.parse().map_err(|_| tr_fmt!("No such object: {}", text))?),
            "comment" => Object::Comment(arg.parse().map_err(|_| tr_fmt!("No such object: {}", text))?),
            _ => return Err(tr_fmt!("Unknown object: {}", text)),
        };
        if !obj.exists(prj) {
            return Err(tr_fmt!("No such object: {}", text));
        }
        Ok(obj)
    }
}

pub fn find_symbol(prj: &Project, id: u64) -> Option<(usize, &SymbolInst)> {
    if let Some(place) = kept_symbols(prj, |k| k.by_id.get(&id).copied()) {
        return place.map(|(pi, i)| (pi, &prj.pages[pi].symbols[i]));
    }
    prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().find(|s| s.id == id).map(|s| (pi, s)))
}

fn find_symbol_mut(prj: &mut Project, id: u64) -> Option<&mut SymbolInst> {
    prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| s.id == id)
}

/// The symbol that holds the function data of symbol `id` and its page: the symbol itself, or
/// the function a further placement shows (roadmap 2.19).
fn function_at(prj: &Project, id: u64) -> Option<(usize, &SymbolInst)> {
    let (pi, s) = find_symbol(prj, id)?;
    Some(prj.function_place(s).unwrap_or((pi, s)))
}

/// The object the value of `key` is stored at: for a further placement its function, except
/// for what belongs to the placement.
fn data_object<'a>(prj: &Project, obj: &'a Object, key: &str) -> std::borrow::Cow<'a, Object> {
    match obj {
        // Found like every other read of a list (`keep_device_symbols`), not by a search for each function.
        Object::Function(id) if !crate::placements::PLACEMENT_KEYS.contains(&key) => match find_symbol(prj, *id).and_then(|(_, s)| prj.function_place(s)) {
            Some((_, f)) => std::borrow::Cow::Owned(Object::Function(f.id)),
            None => std::borrow::Cow::Borrowed(obj),
        },
        _ => std::borrow::Cow::Borrowed(obj),
    }
}

/// The symbols of one project (page, position on it): of every device by tag, main functions first and without
/// further placements, and by id;
/// the position of its parts by number.
struct DeviceSymbols {
    project: *const Project,
    places: HashMap<String, Vec<(usize, usize)>>,
    by_id: HashMap<u64, (usize, usize)>,
    parts: HashMap<String, usize>,
}

thread_local! {
    static DEVICE_SYMBOLS: std::cell::RefCell<Option<DeviceSymbols>> = const { std::cell::RefCell::new(None) };
}

/// Keeps the symbols of the devices while it lives ([`keep_device_symbols`]); it borrows the project, which
/// cannot change meanwhile.
#[must_use]
pub struct KeptDeviceSymbols<'a> {
    before: Option<DeviceSymbols>,
    _project: std::marker::PhantomData<&'a Project>,
}

impl Drop for KeptDeviceSymbols<'_> {
    fn drop(&mut self) {
        let before = self.before.take();
        DEVICE_SYMBOLS.with(|k| *k.borrow_mut() = before);
    }
}

/// What `read` gives of the symbols kept for this project ([`keep_device_symbols`]); none when they are not kept.
fn kept_symbols<T>(prj: &Project, read: impl FnOnce(&DeviceSymbols) -> T) -> Option<T> {
    DEVICE_SYMBOLS.with(|k| {
        let kept = k.borrow();
        kept.as_ref().filter(|k| std::ptr::eq(k.project, prj)).map(read)
    })
}

/// For a list that reads properties of every device or function of `prj`: until the result is dropped, they find
/// the symbols of a device, a symbol by its id and a part by its number (on this thread) without going through all
/// pages or parts for each.
pub fn keep_device_symbols(prj: &Project) -> KeptDeviceSymbols<'_> {
    let table = prj.symbol_table();
    let mut places: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    let mut by_id: HashMap<u64, (usize, usize)> = HashMap::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for (i, s) in pg.symbols.iter().enumerate() {
            if !s.is_placement() {
                places.entry(s.tag.clone()).or_default().push((pi, i));
            }
            by_id.entry(s.id).or_insert((pi, i));
        }
    }
    let mut parts: HashMap<String, usize> = HashMap::new();
    for (i, p) in prj.parts.iter().enumerate() {
        parts.entry(p.number.clone()).or_insert(i);
    }
    for v in places.values_mut() {
        v.sort_by_key(|&(pi, i)| {
            let s = &prj.pages[pi].symbols[i];
            !matches!(table.get(&s.sym).map(|d| s.func(&d)), Some(Func::Main { .. }))
        });
    }
    let kept = DeviceSymbols { project: prj, places, by_id, parts };
    KeptDeviceSymbols { before: DEVICE_SYMBOLS.with(|k| k.borrow_mut().replace(kept)), _project: std::marker::PhantomData }
}

/// The symbols of a device in the order of the project, without further placements of its functions.
pub(crate) fn placed_symbols<'a>(prj: &'a Project, tag: &str) -> Vec<&'a SymbolInst> {
    if let Some(mut places) = kept_symbols(prj, |k| k.places.get(tag).cloned().unwrap_or_default()) {
        places.sort_unstable();
        return places.into_iter().map(|(pi, i)| &prj.pages[pi].symbols[i]).collect();
    }
    prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(|s| s.tag == tag && !s.is_placement()).collect()
}

/// The symbols of a device, main functions first.
fn device_symbols<'a>(prj: &'a Project, tag: &str) -> Vec<(usize, &'a SymbolInst)> {
    if let Some(places) = kept_symbols(prj, |k| k.places.get(tag).cloned().unwrap_or_default()) {
        return places.into_iter().map(|(pi, i)| (pi, &prj.pages[pi].symbols[i])).collect();
    }
    let mut v: Vec<(usize, &SymbolInst)> = prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.symbols.iter().filter(|s| s.tag == tag && !s.is_placement()).map(move |s| (pi, s))).collect();
    v.sort_by_key(|(_, s)| !matches!(prj.symbol(&s.sym).map(|d| s.func(&d)), Some(Func::Main { .. })));
    v
}

/// The function definition that decides which properties an object shows and gives
/// their defaults: the symbol's own, a device's main function's.
pub fn function_def<'a>(prj: &'a Project, obj: &Object) -> Option<&'a FunctionDef> {
    match obj {
        Object::Function(id) => find_symbol(prj, *id).and_then(|(_, s)| functions::of_symbol(prj, s)),
        Object::Device(tag) => device_symbols(prj, tag).first().and_then(|(_, s)| functions::of_symbol(prj, s)),
        _ => None,
    }
}

/// The object a property of class `class` shown at a symbol belongs to.
pub fn object_at_symbol(prj: &Project, page_i: usize, s: &SymbolInst, class: ObjectClass) -> Option<Object> {
    Some(match class {
        ObjectClass::Project => Object::Project,
        ObjectClass::Page => Object::Page(prj.pages.get(page_i)?.id),
        ObjectClass::Device if !s.tag.is_empty() => Object::Device(s.tag.clone()),
        ObjectClass::Part => Object::Part(s.selected_part_number(prj)?.to_string()),
        ObjectClass::Function | ObjectClass::Terminal | ObjectClass::PlcPoint => Object::Function(s.id),
        ObjectClass::Cable => {
            let tag=Some(s.values.cable()).filter(|tag|!tag.is_empty()).unwrap_or(&s.tag);
            prj.cable(tag)?;Object::Cable(tag.into())
        }
        _ => return None,
    })
}

fn values<'a>(prj: &'a Project, obj: &Object) -> Option<&'a dyn ValueMap> {
    match obj {
        Object::Project => Some(&prj.info.properties),
        Object::Page(id) => prj.pages.iter().find(|p| p.id == *id).map(|p| &p.values as &dyn ValueMap),
        Object::Device(tag) => prj.devices.get(tag).map(|d| &d.values as &dyn ValueMap),
        Object::Function(id) => find_symbol(prj, *id).map(|(_, s)| &s.values as &dyn ValueMap),
        Object::Cable(tag) => prj.cable(tag).map(|c| &c.values as &dyn ValueMap),
        Object::Part(_) | Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) | Object::Derived(..) => None,
    }
}

fn values_mut<'a>(prj: &'a mut Project, obj: &Object) -> Option<&'a mut dyn ValueMap> {
    match obj {
        Object::Project => Some(&mut prj.info.properties),
        Object::Page(id) => prj.pages.iter_mut().find(|p| p.id == *id).map(|p| &mut p.values as &mut dyn ValueMap),
        Object::Device(tag) => Some(&mut prj.devices.entry(tag.clone()).or_default().values),
        Object::Function(id) => find_symbol_mut(prj, *id).map(|s| &mut s.values as &mut dyn ValueMap),
        Object::Cable(tag) => prj.cables.iter_mut().find(|c| c.tag == *tag).map(|c| &mut c.values as &mut dyn ValueMap),
        Object::Part(_) | Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) | Object::Derived(..) => None,
    }
}

/// Built-in properties the model reads where it has no project (the wiring of a page, the
/// cable of a symbol, the scope of an interruption point, the pins left free on purpose)
/// and the values the views of a PLC channel share (`plc_hw::bindings`): fields of the values
/// of a page or a symbol ([`PageValues`], [`SymbolValues`]), written under `values` as before.
pub const MODEL_KEYS: [&str; 10] = [
    "page.explicit_wire_junctions",
    "page.use_drawn_wire_targets",
    "page.cable_per_connection",
    "function.cable",
    "function.connection_scope",
    "function.unused_pins",
    "function.plc_address",
    "function.plc_symbol",
    "function.plc_comment",
    "function.plc_data_type",
];

/// Whether the values of a definition are rows ([`rows`]): every stored property. Fields of
/// the model, computed and read-only values, block formats, settings, part data and
/// [`MODEL_KEYS`] stay where they are.
pub fn rows_backed(d: &PropDef) -> bool {
    let kept = d.builtin && (d.field || d.read_only || d.setting || d.class == ObjectClass::Part || !d.format.is_empty() || MODEL_KEYS.contains(&d.key.as_str()));
    !kept && !d.id.is_none()
}

/// The unit the `values` maps hold a built-in quantity in: its display unit. Older files
/// wrote these values as numbers in that unit, and the maps that are no rows (regions,
/// project defaults, function definitions, macros, page templates) keep them so; the rows
/// hold SI (#1211). `None` for every other property: its text is the same in both.
fn map_unit(d: &PropDef) -> Option<&'static crate::units::Unit> {
    let group = d.unit_group().filter(|_| d.builtin && d.ty == DataType::Quantity)?;
    group.unit(&d.unit)
}

/// The text of a `values` map as the stored text of the property (a built-in quantity
/// in SI, [`map_unit`]); text that is no number stays.
pub fn from_map<'a>(d: &PropDef, text: &'a str) -> std::borrow::Cow<'a, str> {
    let Some(unit) = map_unit(d) else { return text.into() };
    let plain = text.trim().replace(',', ".").parse::<f64>().ok();
    match plain.or_else(|| crate::units::parse_in(text, unit.group, unit).ok().map(|si| unit.from_si(si))) {
        Some(x) if x.is_finite() => value::number_text(unit.to_si(x)).into(),
        _ => text.into(),
    }
}

/// The stored text of a property as a `values` map holds it ([`from_map`] reversed).
pub fn to_map(d: &PropDef, text: &str) -> String {
    match (map_unit(d), text.trim().parse::<f64>()) {
        (Some(unit), Ok(si)) => value::number_text(unit.from_si(si)),
        _ => text.to_string(),
    }
}

/// The number of a property of an object in its display unit (a built-in quantity is
/// stored in SI): for code that computes with the unit the property was always given in.
pub fn number_in_unit(prj: &Project, obj: &Object, key: &str) -> Option<f64> {
    let text = stored(prj, obj, key)?;
    let x = text.trim().replace(',', ".").parse::<f64>().ok()?;
    Some(match def(prj, key).and_then(map_unit) {
        Some(unit) => unit.from_si(x),
        None => x,
    })
}

/// The hidden id the rows of an object are keyed by; the project is 0, a part has none.
pub fn object_id(prj: &Project, obj: &Object) -> Option<rows::ObjectId> {
    match obj {
        Object::Project => Some(0),
        Object::Page(id) | Object::Function(id) => Some(*id),
        Object::Device(tag) => prj.device_id(tag),
        Object::Cable(tag) => prj.cable(tag).map(|c| c.id),
        Object::Part(_) | Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) | Object::Derived(..) => None,
    }
}

/// The row of a property of an object, as text.
fn row_text(prj: &Project, obj: &Object, d: &PropDef, key: &str) -> Option<String> {
    if prj.property_rows.is_empty() || !rows_backed(d) {
        return None;
    }
    let value = prj.property_rows.get(object_id(prj, obj)?, d.id, split_key(key).1.unwrap_or(0))?;
    Some(rows::text_of(value)).filter(|t| !t.is_empty())
}

/// Stored value of a property (no fallbacks): the row of a custom or unit property,
/// else the text in the object's `values`.
pub fn stored<'a>(prj: &'a Project, obj: &Object, key: &str) -> Option<std::borrow::Cow<'a, str>> {
    let obj = &*data_object(prj, obj, key);
    let d = def(prj, key);
    if let Some(text) = d.and_then(|d| row_text(prj, obj, d, key)) {
        return Some(text.into());
    }
    let text = values(prj, obj)?.text(key).map(String::as_str).filter(|v| !v.is_empty())?;
    Some(d.map_or(text.into(), |d| from_map(d, text)))
}

/// The own text of a property of an object of the project, without the chain and without a
/// check: its row, else the text of its map (`values`, which an importer or a builder may still
/// fill). `object` is the hidden id of the object whose map `values` is. Content outside the
/// project (clipboard, macros, templates) has no rows: read its map.
pub fn own<'a, V: ValueMap + ?Sized>(prj: &'a Project, object: rows::ObjectId, values: &'a V, key: &str) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(d) = def(prj, key).filter(|d| rows_backed(d)) {
        if let Some(value) = prj.property_rows.get(object, d.id, split_key(key).1.unwrap_or(0)) {
            return Some(rows::text_of(value).into()).filter(|t: &std::borrow::Cow<str>| !t.is_empty());
        }
    }
    map_text(prj, values, key)
}

/// The text of a property in a `values` map as its stored text, the way [`stored`] reads it: a
/// built-in quantity, which a map holds in the unit of the property, in SI ([`from_map`]).
pub fn map_text<'a, V: ValueMap + ?Sized>(prj: &Project, values: &'a V, key: &str) -> Option<std::borrow::Cow<'a, str>> {
    let text = values.text(key).filter(|t| !t.is_empty())?;
    Some(def(prj, key).map_or(text.as_str().into(), |d| from_map(d, text)))
}

/// An empty map, for an object that has none.
pub fn no_values() -> &'static Values {
    static NONE: OnceLock<Values> = OnceLock::new();
    NONE.get_or_init(Values::new)
}

/// Whether the own value of a yes / no property ([`own`]) is yes.
pub fn own_flag<V: ValueMap + ?Sized>(prj: &Project, object: rows::ObjectId, values: &V, key: &str) -> bool {
    own(prj, object, values, key).is_some_and(|v| v == "true")
}

/// Writes the own value of a property without the checks of [`set`], for the bookkeeping of
/// renames and links; "" removes it. A property kept in the maps is written there.
pub fn put(prj: &mut Project, obj: &Object, key: &str, value: &str) {
    match def(prj, key).filter(|d| rows_backed(d)).cloned() {
        Some(d) => {
            set_row(prj, obj, &d, key, value);
        }
        None => {
            if let Some(values) = values_mut(prj, obj) {
                if value.is_empty() {
                    values.take(key);
                } else {
                    values.put_text(key.to_string(), value.to_string());
                }
            }
        }
    }
}

/// The level of the resolution chain a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Computed, a field of the model or a PLC binding (not part of the chain).
    Model,
    /// Set for the object.
    Own,
    /// The device of a function.
    Device,
    /// The innermost region containing the object that has a value (roadmap 2.37), for
    /// properties that opt in ([`PropDef::inherit_from_region`]).
    Region,
    /// Default of the function definition.
    Symbol,
    /// The property's fallback (part data).
    Part,
    /// The page of an object.
    Page,
    /// Value set for the whole project.
    Project,
    /// A setting's value of the user, the workstation or the company (`crate::settings`).
    Outer,
    /// Default of the property definition.
    Default,
}

/// The order in which the levels are asked; fixed here, data cannot change it. The region
/// is placed by the user on the object's page, so it comes before the symbol and the part.
/// The symbol stays before the part, as the function definition's defaults always were. No
/// built-in property reads the device or the page level yet. Only a setting is asked at the
/// outer levels.
pub const CHAIN: [Level; 9] = [Level::Own, Level::Device, Level::Region, Level::Symbol, Level::Part, Level::Page, Level::Project, Level::Outer, Level::Default];

/// The value of `key` the innermost region containing the object gives: a function by the
/// insertion point of its symbol, a device by that of its main function.
fn region_value(prj: &Project, obj: &Object, key: &str) -> Option<String> {
    let (pi, s) = match obj {
        Object::Function(id) => function_at(prj, *id)?,
        Object::Device(tag) => device_symbols(prj, tag).first().copied()?,
        _ => return None,
    };
    prj.pages[pi].regions_at(s.pos).into_iter().find_map(|r| r.values.get(key).filter(|v| !v.is_empty()).cloned())
}

/// A value is read only at a level its definition allows (roadmap 2.14): one stored before the
/// definition was narrowed stays in the file, but no longer applies, until the level is allowed again.
fn provide(level: Level, prj: &Project, obj: &Object, d: &PropDef, key: &str) -> Option<String> {
    match level {
        Level::Own if d.setting => crate::settings::project_value(prj, key),
        Level::Own if !d.allows(OverrideLevel::Object) => None,
        Level::Own => stored(prj, obj, key).map(|v| v.into_owned()),
        Level::Region if d.inherit_from_region && d.allows(OverrideLevel::Object) => region_value(prj, obj, key).map(|v| from_map(d, &v).into_owned()),
        Level::Symbol if !d.allows(OverrideLevel::Function) => None,
        Level::Symbol => function_def(prj, obj).and_then(|f| f.defaults.get(key)).filter(|v| !v.is_empty()).map(|v| from_map(d, v).into_owned()),
        // Part data is text in the unit of the property (`part.power` "5.5" for kW).
        Level::Part if !d.fallback.is_empty() => Some(get(prj, obj, &d.fallback)).filter(|v| !v.is_empty()).map(|v| from_map(d, &v).into_owned()),
        // A setting of this computer has no project value, also not one stored by hand.
        Level::Project if d.setting && crate::settings::machine_only(&d.key) => None,
        Level::Project if !d.allows(OverrideLevel::Project) => None,
        Level::Project => prj.property_db.project_defaults.get(key).filter(|v| !v.is_empty()).map(|v| from_map(d, v).into_owned()),
        Level::Outer if d.setting => crate::settings::outer(key).map(|(v, _)| v),
        Level::Default => Some(d.default.clone()).filter(|v| !v.is_empty()),
        Level::Model | Level::Device | Level::Region | Level::Page | Level::Part | Level::Outer => None,
    }
}

/// The value a block property has instead of its format: the object's own value where the
/// definition allows one at the object, the project's where it allows that (a value set at a
/// level its definition allows is not lost). The levels between are not asked.
fn block_override(prj: &Project, obj: &Object, d: &PropDef, key: &str) -> Option<(String, Level)> {
    [Level::Own, Level::Project].into_iter().find_map(|l| Some((provide(l, prj, obj, d, key)?, l)))
}

/// The own value of a block property that wins over its format.
pub(crate) fn block_own(prj: &Project, obj: &Object, d: &PropDef, key: &str) -> Option<String> {
    block_override(prj, obj, d, key).map(|(v, _)| v)
}

/// A block property: a value that wins over the format, else the format's value (decision 13
/// of `docs/roadmap/plans/2-7-format-language.md`); a format that fails shows `#ERR`.
fn resolve_block(prj: &Project, obj: &Object, d: &PropDef, key: &str) -> (String, Level) {
    crate::block_format::queries::note(std::slice::from_ref(&crate::block_format::Dep::Own(obj.clone(), key.to_string())));
    if let Some(found) = block_override(prj, obj, d, key) {
        return found;
    }
    let computed = crate::block_format::compute(prj, obj, d, key);
    crate::block_format::queries::note(&computed.deps);
    (crate::block_format::stored_text(d, &computed.value), Level::Model)
}

/// A value and its level; "" = none. Never stored.
fn resolve(prj: &Project, obj: &Object, key: &str) -> (String, Level) {
    let Some(d) = def(prj, key) else { return (String::new(), Level::Model) };
    if let Object::Function(id)=&*data_object(prj,obj,key) {
        if let Some((field,index))=crate::model::plc_hw::bindings::property(key) {
            if let Some(value)=crate::model::plc_hw::bindings::value(prj,*id,index,field) {
                let level = if stored(prj, obj, key).is_some() { Level::Own } else { Level::Model };
                return (value, level);
            }
        }
    }
    if d.class == ObjectClass::Part {
        return (part_value(prj, obj, key), Level::Model);
    }
    if d.read_only || d.field {
        return (computed(prj, obj, key).unwrap_or_default(), Level::Model);
    }
    if !d.format.is_empty() {
        return resolve_block(prj, obj, d, key);
    }
    for level in CHAIN {
        if let Some(v) = provide(level, prj, obj, d, key) {
            return (v, level);
        }
    }
    (String::new(), Level::Default)
}

/// Value of a property ("" = none), resolved through `CHAIN`: own value, function
/// definition, the property's fallback (usually part data), definition default.
pub fn get(prj: &Project, obj: &Object, key: &str) -> String {
    resolve(prj, obj, key).0
}

/// The typed value of a property (`PropValue::None` = no value); a quantity is in SI.
pub fn get_value(prj: &Project, obj: &Object, key: &str) -> PropValue {
    let text = get(prj, obj, key);
    def(prj, key).map_or(PropValue::Text(text.clone()), |d| d.parse_value(&text))
}

/// Sets a typed value; checked like `set` (a quantity is a number in SI).
pub fn set_value(prj: &mut Project, obj: &Object, key: &str, value: &PropValue) -> Result<(), String> {
    set(prj, obj, key, &value.to_text())
}

/// Value as shown (unit, yes / no).
pub fn display(prj: &Project, obj: &Object, key: &str) -> String {
    let v = get(prj, obj, key);
    def(prj, key).map(|d| d.format(&v)).unwrap_or(v)
}

/// Where a shown value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    None,
    /// Set for this object.
    Stored,
    /// From the model (computed or a field).
    Model,
    /// From the default of the function definition (the symbol level).
    FunctionDefinition,
    /// From the device of the object.
    Device,
    /// From a region that contains the object.
    Region,
    /// From part data (the property's fallback).
    Part,
    /// From the page of the object.
    Page,
    /// From the value set for the project.
    Project,
    /// A setting from the levels of this computer (`crate::settings`).
    User,
    Workstation,
    Company,
    /// From the definition's default.
    Default,
}

pub fn origin(prj: &Project, obj: &Object, key: &str) -> Origin {
    get_origin(prj, obj, key).1
}

/// The value of a property ("" = none) and where it comes from, in one walk of the chain.
pub fn get_origin(prj: &Project, obj: &Object, key: &str) -> (String, Origin) {
    let (value, level) = resolve(prj, obj, key);
    if value.is_empty() {
        return (value, Origin::None);
    }
    let origin = origin_of(key, level);
    (value, origin)
}

fn origin_of(key: &str, level: Level) -> Origin {
    match level {
        Level::Model => Origin::Model,
        Level::Own => Origin::Stored,
        Level::Device => Origin::Device,
        Level::Region => Origin::Region,
        Level::Symbol => Origin::FunctionDefinition,
        Level::Part => Origin::Part,
        Level::Page => Origin::Page,
        Level::Project => Origin::Project,
        Level::Outer => match crate::settings::outer(key).map(|(_, l)| l) {
            Some(crate::settings::SettingLevel::Workstation) => Origin::Workstation,
            Some(crate::settings::SettingLevel::Company) => Origin::Company,
            _ => Origin::User,
        },
        Level::Default => Origin::Default,
    }
}

/// Sets a property ("" removes the value).
pub fn set(prj: &mut Project, obj: &Object, key: &str, value: &str) -> Result<(), String> {
    set_as(prj, obj, key, value, PropDef::check)
}

/// [`set`] with the check that turns the given text into the text stored.
fn set_as(prj: &mut Project, obj: &Object, key: &str, value: &str, check: fn(&PropDef, &str) -> Result<String, String>) -> Result<(), String> {
    let d = valid_key(prj, key).ok_or_else(|| tr_fmt!("Unknown property: {}", key))?.clone();
    let data;
    let obj = match obj {
        Object::Function(id) if !crate::placements::PLACEMENT_KEYS.contains(&key) => {
            data = Object::Function(prj.editable_function(*id)?);
            &data
        }
        _ => obj,
    };
    if !obj.classes(prj).iter().any(|c| crate::schema::applies(&d, *c)) {
        return Err(tr_fmt!("{} is not a property of {}", d.title(), obj.title(prj)));
    }
    if d.read_only {
        return Err(tr_fmt!("{} cannot be changed", d.title()));
    }
    if d.locked() {
        return Err(tr_fmt!("{} is locked and cannot be changed", d.title()));
    }
    if d.class == ObjectClass::Part {
        return set_part(prj, obj, &d, value);
    }
    if !value.trim().is_empty() && !d.allows(OverrideLevel::Object) {
        if !d.format.is_empty() {
            return Err(tr_fmt!("{} is computed by its format and cannot be changed for a single object", d.title()));
        }
        return Err(tr_fmt!("{} cannot be changed for a single object", d.title()));
    }
    if d.setting {
        crate::settings::check_project(&d.key, value)?;
    }
    let v = check(&d, value)?;
    if d.setting {
        crate::settings::check_range(&d.key, &v)?;
    }
    if let Object::Function(id)=obj {
        if let Some((field,index))=crate::model::plc_hw::bindings::property(key) {
            crate::model::plc_hw::bindings::set(prj,*id,index,field,&v)?;
            return Ok(());
        }
    }
    if d.field {
        return set_field(prj, obj, key, &v);
    }
    if d.setting {
        crate::settings::clear_legacy(prj, key);
    }
    let missing = tr_fmt!("No such object: {}", obj.title(prj));
    if rows_backed(&d) {
        return set_row(prj, obj, &d, key, &v).ok_or(missing);
    }
    let values = values_mut(prj, obj).ok_or(missing)?;
    if v.is_empty() {
        values.take(key);
    } else {
        values.put_text(key.to_string(), v);
    }
    if let Object::Device(tag) = obj {
        if prj.devices.get(tag).is_some_and(|d| *d == DeviceData::default()) {
            prj.devices.remove(tag);
        }
    }
    Ok(())
}

/// Freezes a block property of an object: its format's value becomes the object's own value
/// (an override at the most specific level; the format stays on the definition and applies
/// again when the value is removed). Refused for a property without a format, for a format that
/// fails, where a value of the object or the project already wins over the format (it is not
/// overwritten) and where [`set`] refuses a value of the object. The text is written as the
/// property stores it (a quantity in SI), not read again like a text entered in the display
/// unit. Returns the text written.
pub fn freeze(prj: &mut Project, obj: &Object, key: &str) -> Result<String, String> {
    let d = valid_key(prj, key).ok_or_else(|| tr_fmt!("Unknown property: {}", key))?.clone();
    if d.format.is_empty() {
        return Err(tr_fmt!("{} has no format to freeze", d.title()));
    }
    if !obj.classes(prj).iter().any(|c| crate::schema::applies(&d, *c)) {
        return Err(tr_fmt!("{} is not a property of {}", d.title(), obj.title(prj)));
    }
    if block_override(prj, obj, &d, key).is_some() {
        return Err(tr_fmt!("{} already has a value that wins over its format", d.title()));
    }
    let computed = crate::block_format::compute(prj, obj, &d, key);
    let text = crate::block_format::text_of(&d, &computed.value)?;
    if text.is_empty() {
        return Err(tr_fmt!("{} has no value to freeze", d.title()));
    }
    set_as(prj, obj, key, &text, |_, v| Ok(v.to_string()))?;
    Ok(text)
}

/// Whether a value for the whole project may be set for `key`: [`set_project_default`] refuses
/// it for a read only property, a field, a property of parts, a binding of a PLC channel, a
/// locked property and where the definition does not allow the project level.
pub fn project_value_allowed(d: &PropDef, key: &str) -> bool {
    let fixed = d.read_only || d.field || d.class == ObjectClass::Part || crate::model::plc_hw::bindings::property(key).is_some() || d.locked();
    !fixed && d.allows(OverrideLevel::Project)
}

/// Sets the value of a property for the whole project ("" removes it): every object of the
/// property's kinds shows it below the more specific levels. Refused where the definition
/// does not allow the project level, for a read only property and a property of parts.
pub fn set_project_default(prj: &mut Project, key: &str, value: &str) -> Result<(), String> {
    let d = valid_key(prj, key).ok_or_else(|| tr_fmt!("Unknown property: {}", key))?.clone();
    if d.read_only || d.field || d.class == ObjectClass::Part || crate::model::plc_hw::bindings::property(key).is_some() {
        return Err(tr_fmt!("{} cannot be changed", d.title()));
    }
    if d.locked() {
        return Err(tr_fmt!("{} is locked and cannot be changed", d.title()));
    }
    if !value.trim().is_empty() && !d.allows(OverrideLevel::Project) {
        return Err(tr_fmt!("{} cannot be changed for the project", d.title()));
    }
    if d.setting {
        crate::settings::check_project(&d.key, value)?;
    }
    let v = d.check(value)?;
    if d.setting {
        crate::settings::check_range(&d.key, &v)?;
    }
    if v.is_empty() {
        prj.property_db.project_defaults.remove(key);
    } else {
        prj.property_db.project_defaults.insert(key.to_string(), to_map(&d, &v));
    }
    Ok(())
}

/// The value set for the whole project, as stored ("" = none).
pub fn project_default<'a>(prj: &'a Project, key: &str) -> &'a str {
    prj.property_db.project_defaults.get(key).map_or("", String::as_str)
}

/// Whether the value of the object is its own and differs from the inherited one: what
/// the editor marks as overridden.
pub fn overridden(prj: &Project, obj: &Object, key: &str) -> bool {
    origin(prj, obj, key) == Origin::Stored && inherited(prj, obj, key).is_some_and(|v| !v.is_empty())
}

/// The value the object would show without a value of its own.
pub fn inherited(prj: &Project, obj: &Object, key: &str) -> Option<String> {
    inherited_origin(prj, obj, key).map(|(v, _)| v)
}

/// [`inherited`] with the level it comes from: the level an own value overrides.
pub fn inherited_origin(prj: &Project, obj: &Object, key: &str) -> Option<(String, Origin)> {
    let d = def(prj, key)?;
    if d.read_only || d.field || d.class == ObjectClass::Part {
        return None;
    }
    let (value, level) = if !d.format.is_empty() {
        match provide(Level::Project, prj, obj, d, key) {
            Some(v) => (v, Level::Project),
            None => (crate::block_format::stored_text(d, &crate::block_format::compute(prj, obj, d, key).value), Level::Model),
        }
    } else {
        CHAIN[1..].iter().find_map(|l| Some((provide(*l, prj, obj, d, key)?, *l)))?
    };
    Some((value, origin_of(key, level)))
}

/// The object's own value kept at a level its definition no longer allows (roadmap 2.14): it
/// stays in the file but does not apply. `None` where there is none or where it applies.
pub fn unapplied(prj: &Project, obj: &Object, key: &str) -> Option<String> {
    let d = def(prj, key)?;
    if d.setting || d.field || d.read_only || d.class == ObjectClass::Part || d.allows(OverrideLevel::Object) {
        return None;
    }
    stored(prj, obj, key).map(|v| v.into_owned())
}

/// The id rows of an existing object are written under; a device without a place yet
/// gets one (its entry in `devices` keeps it). `None`: the object does not exist.
fn row_object(prj: &mut Project, obj: &Object) -> Option<rows::ObjectId> {
    match obj {
        Object::Device(tag) if tag.is_empty() => None,
        Object::Device(tag) => {
            if let Some(id) = prj.device_id(tag) {
                return Some(id);
            }
            prj.devices.entry(tag.clone()).or_default();
            let id = prj.new_id();
            prj.names.insert(tag.clone(), id);
            Some(id)
        }
        _ => object_id(prj, obj).filter(|_| obj.exists(prj)),
    }
}

/// Writes the row of a custom or unit property (`checked` is its checked text, "" removes
/// it) and drops the text an older file may still hold in the object's `values`. `None`:
/// the object does not exist.
fn set_row(prj: &mut Project, obj: &Object, d: &PropDef, key: &str, checked: &str) -> Option<()> {
    let value = (!checked.is_empty()).then(|| d.parse_value(checked));
    let id = match (obj, &value) {
        (Object::Device(tag), None) => prj.device_id(tag),
        _ => Some(row_object(prj, obj)?),
    };
    let text = match obj {
        Object::Device(tag) => prj.devices.get_mut(tag).map(|d| &mut d.values as &mut dyn ValueMap),
        _ => values_mut(prj, obj),
    };
    if let Some(text) = text {
        text.take(key);
    }
    if let Some(id) = id {
        prj.property_rows.set(id, d.id, split_key(key).1.unwrap_or(0), value);
    }
    if let Object::Device(tag) = obj {
        let kept = prj.device_id(tag).is_some_and(|id| prj.property_rows.has_object(id));
        if !kept && prj.devices.get(tag).is_some_and(|d| *d == DeviceData::default()) {
            prj.devices.remove(tag);
        }
    }
    Some(())
}

/// Sets a property of a part in the project's parts list: the rated voltage and current,
/// which a part from a portal without technical data lacks (the parts table sets them
/// too). The other part properties come from the catalog and stay read only.
fn set_part(prj: &mut Project, obj: &Object, d: &PropDef, value: &str) -> Result<(), String> {
    let Object::Part(number) = obj else { return Err(tr_fmt!("{} cannot be changed", d.title())) };
    crate::units::check_rating(&d.key, value)?;
    let part = prj.parts.iter_mut().find(|p| p.number == *number).ok_or_else(|| tr_fmt!("No part {}", number))?;
    let field = match d.key.as_str() {
        "part.voltage" => &mut part.voltage,
        "part.current" => &mut part.current,
        _ => return Err(tr_fmt!("{} cannot be changed", d.title())),
    };
    *field = value.trim().to_string();
    Ok(())
}

/// Property keys of an object with their definitions: all value keys of the
/// definitions of its classes (`relevant`: only groups that fit its function
/// definition; `filled`: only keys with a value).
pub fn keys_of<'a>(prj: &'a Project, obj: &Object, relevant: bool, filled: bool) -> Vec<(String, &'a PropDef)> {
    let classes = obj.classes(prj);
    let groups = function_def(prj, obj).map(|f| f.category.groups());
    let channels=if let Object::Function(id)=obj {function_at(prj,*id).and_then(|(_,s)|prj.symbol(&s.sym)).map(|d|d.plc_channels.len()).unwrap_or(0)} else {0};
    let mut out = Vec::new();
    // A setting of this computer is no property of the project to show or pick.
    for d in all_defs(prj).filter(|d| classes.iter().any(|c| crate::schema::applies(d, *c)) && !(d.setting && crate::settings::machine_only(&d.key))) {
        if relevant && !d.group.is_common() && !(channels>0 && d.group==Group::Plc) && groups.is_some_and(|g| !g.contains(&d.group)) {
            continue;
        }
        let keys=if d.key.starts_with("function.plc_") {(1..=channels.min(usize::from(d.indices))).map(|i|format!("{}[{i}]",d.key)).collect()} else {d.value_keys()};
        for k in keys {
            if !filled || !get(prj, obj, &k).is_empty() {
                out.push((k, d));
            }
        }
    }
    out
}

/// Stored values of the object whose keys are not defined (e.g. from a library
/// that was removed).
pub fn undefined_values(prj: &Project, obj: &Object) -> Vec<(String, String)> {
    let obj = &*data_object(prj, obj, "");
    values(prj, obj).map(|v| v.entries().into_iter().filter(|(k, _)| valid_key(prj, k).is_none()).collect()).unwrap_or_default()
}

/// Copies all stored values of one object to others (of the same kind).
pub fn copy_values(prj: &mut Project, from: &Object, to: &[Object]) -> usize {
    let from = &data_object(prj, from, "").into_owned();
    let to: Vec<Object> = to.iter().map(|o| data_object(prj, o, "").into_owned()).collect();
    let src = values(prj, from).map(|v| v.entries()).unwrap_or_default();
    let src_rows: Vec<_> = object_id(prj, from).map(|id| prj.property_rows.of_object(id).map(|(p, i, v)| (p, i, v.clone())).collect()).unwrap_or_default();
    let mut n = 0;
    for obj in to.iter().filter(|o| *o != from) {
        if let Some(v) = values_mut(prj, obj) {
            src.iter().for_each(|(k, t)| v.put_text(k.clone(), t.clone()));
            n += 1;
            if let Some(id) = (!src_rows.is_empty()).then(|| row_object(prj, obj)).flatten() {
                for (p, i, v) in &src_rows {
                    prj.property_rows.set(id, *p, *i, Some(v.clone()));
                }
            }
        }
    }
    n
}

// --------------------------------------------------------------- model values

fn join(v: Vec<&str>) -> String {
    let mut v: Vec<&str> = v.into_iter().filter(|t| !t.is_empty()).collect();
    v.dedup();
    v.join(", ")
}

fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Number of the assigned part selected by this function.
pub fn selected_part_number<'a>(prj: &'a Project, s: &SymbolInst) -> Option<&'a str> {
    s.selected_part_number(prj)
}

fn set_function_part_index(prj: &mut Project, id: u64, value: &str) -> Result<(), String> {
    let (_, s) = find_symbol(prj, id).ok_or_else(|| tr_fmt!("No such object: {}", id))?;
    let selected = value.parse::<usize>().ok().and_then(|i| s.assigned_part_number(prj, i)).map(str::to_owned);
    if !value.is_empty() && selected.is_none() {
        return Err(tr_fmt!("Assigned part position {} does not exist on this device", value));
    }
    let s = find_symbol_mut(prj, id).ok_or_else(|| tr_fmt!("No such object: {}", id))?;
    if let Some(number) = selected { s.values.insert("function.part_number".into(), number); }
    else { s.values.remove("function.part_number"); }
    Ok(())
}

/// The key of the cross references of a function (`openecraft_core::references`).
pub const CROSS_REFERENCES: &str = "function.cross_references";

/// The text of the cross references of a symbol on a page. It needs the device index of
/// the netlist layer above the model, which installs it ([`set_cross_reference_text`]).
static CROSS_REFERENCE_TEXT: std::sync::OnceLock<fn(&Project, usize, &SymbolInst) -> String> = std::sync::OnceLock::new();

/// Installs the function [`CROSS_REFERENCES`] is read with; the first one stays.
pub fn set_cross_reference_text(f: fn(&Project, usize, &SymbolInst) -> String) {
    let _ = CROSS_REFERENCE_TEXT.set(f);
}

/// A part of the project by its number, a variant with the fields of its base (roadmap 2.22).
fn project_part<'a>(prj: &'a Project, number: &str) -> Option<std::borrow::Cow<'a, Part>> {
    let part = match kept_symbols(prj, |k| k.parts.get(number).copied()) {
        Some(i) => i.map(|i| &prj.parts[i]),
        None => crate::parts::lookup(prj, None, number),
    }?;
    Some(crate::parts::variant::resolve(part, &|n| crate::parts::stored_part(prj, None, n)))
}

/// Part data: of a part, the selected part of a function, or all parts of a device.
pub fn part_value(prj: &Project, obj: &Object, key: &str) -> String {
    // A part that is not in the project still has its number.
    if let (Object::Part(number), "part.number") = (obj, key) {
        return number.clone();
    }
    if let Object::Function(id) = obj {
        let number = find_symbol(prj, *id).and_then(|(_, s)| selected_part_number(prj, s));
        if key == "part.number" { return number.unwrap_or_default().to_string(); }
    }
    let parts: Vec<std::borrow::Cow<Part>> = match obj {
        Object::Part(number) => project_part(prj, number).into_iter().collect(),
        Object::Device(tag) => prj.devices.get(tag).map(|d| d.parts.iter().filter_map(|r| project_part(prj, &r.number)).collect()).unwrap_or_default(),
        Object::Function(id) => find_symbol(prj, *id).and_then(|(_, s)| selected_part_number(prj, s)).and_then(|number| project_part(prj, number)).into_iter().collect(),
        _ => Vec::new(),
    };
    let values: Vec<String> = parts.iter().map(|p| part_field(p, key)).collect();
    join(values.iter().map(String::as_str).collect())
}

/// The value of the built-in part property `key` (`part.identifier`) of a part; empty for another key.
pub fn part_field(p: &Part, key: &str) -> String {
    let n = |v: f32| if v == 0.0 { String::new() } else { num(v as f64) };
    match key {
        "part.number" => p.number.clone(),
        "part.type_number" => p.type_number.clone(),
        "part.order_number" => p.order_number.clone(),
        "part.manufacturer" => p.manufacturer.clone(),
        "part.supplier" => p.supplier.clone(),
        "part.description" => p.description.clone(),
        "part.note" => p.note.clone(),
        "part.group" => p.group.clone(),
        "part.subgroup" => p.subgroup.clone(),
        "part.identifier" => p.identifier.clone(),
        "part.price" => n(p.price),
        "part.currency" => p.currency.clone(),
        "part.price_unit" => p.price_unit.to_string(),
        "part.pack_quantity" => p.pack_quantity.to_string(),
        "part.quantity_unit" => p.quantity_unit.clone(),
        "part.voltage" => p.voltage.clone(),
        "part.current" => p.current.clone(),
        "part.power" => p.power.clone(),
        "part.tech_data" => p.tech_data.clone(),
        "part.width" => n(p.width),
        "part.height" => n(p.height),
        "part.depth" => n(p.depth),
        "part.weight" => n(p.weight),
        "part.mounting" => p.mounting.clone(),
        "part.functions" => p.template_summary(),
        "part.accessories" => p.accessories.join(", "),
        "part.fits" => p.fits.join(", "),
        "part.certificates" => p.certificates.clone(),
        "part.datasheet" => p.datasheet_url().to_string(),
        _ => String::new(),
    }
}

pub fn computed(prj: &Project, obj: &Object, key: &str) -> Option<String> {
    let yes_no = |b: bool| if b { "true".to_string() } else { "false".to_string() };
    match obj {
        Object::Project => {
            let i = &prj.info;
            Some(match key {
                "project.name" => i.name.clone(),
                "project.description" => i.description.clone(),
                "project.company" => i.company.clone(),
                "project.creator" => i.creator.clone(),
                "project.date" => i.date.clone(),
                "project.revision" => i.revision.clone(),
                "project.pages" => prj.pages.len().to_string(),
                "project.devices" => prj.all_tags().len().to_string(),
                "project.cables" => prj.cables.len().to_string(),
                _ => return None,
            })
        }
        Object::Page(id) => {
            let page_i=prj.pages.iter().position(|p|p.id==*id)?;
            let pg = &prj.pages[page_i];
            Some(match key {
                "page.name" => pg.name.clone(),
                "page.description" => pg.description.clone(),
                "page.full_name" => format!("{}/{}", crate::structure::page_designation(pg), pg.name),
                "page.designation" => crate::structure::page_designation(pg),
                "page.document" => pg.designation.get("document").cloned().unwrap_or_default(),
                "page.document.description" => prj.structures.code_description("document", pg.designation.get("document").map_or("", String::as_str)).to_string(),
                "page.local_name" => crate::sections::local_name(prj,page_i).to_owned(),
                "page.section_pages" => {
                    let section=crate::sections::of_page(prj,page_i);
                    prj.pages.iter().enumerate().filter(|(i,_)|crate::sections::of_page(prj,*i)==section).count().to_string()
                }
                "page.section_last_number" => {
                    let section=crate::sections::of_page(prj,page_i);
                    (0..prj.pages.len()).filter(|&i|crate::sections::of_page(prj,i)==section)
                        .map(|i|crate::sections::local_name(prj,i)).max_by(|a,b|crate::model::natural_cmp(a,b))
                        .unwrap_or_default().to_owned()
                }
                "page.previous_local_name"|"page.next_local_name" => {
                    let section=crate::sections::of_page(prj,page_i);
                    let same=|i:&usize|crate::sections::of_page(prj,*i)==section;
                    let other=if key=="page.previous_local_name" {(0..page_i).rev().find(same)} else {(page_i+1..prj.pages.len()).find(same)};
                    other.map(|i|crate::sections::local_name(prj,i).to_owned()).unwrap_or_default()
                }
                "page.function_designation"=>format!("={}",pg.function.trim_start_matches('=')),
                "page.location_designation"=>format!("+{}",pg.location.trim_start_matches('+')),
                "page.type" => pg.kind.label(),
                "page.symbols" => pg.symbols.len().to_string(),
                "page.released" => yes_no(pg.locked),
                "page.assignment" => pg.assignment.clone(),
                "page.function" => pg.function.clone(),
                "page.installation" => pg.installation.clone(),
                "page.location" => pg.location.clone(),
                "page.other" => pg.other.clone(),
                "page.product" => pg.product.clone(),
                _ => return None,
            })
        }
        Object::Device(tag) => {
            let dev = prj.devices.get(tag);
            let parts: Vec<(std::borrow::Cow<Part>, u32)> = dev.map(|d| d.parts.iter().filter_map(|r| project_part(prj, &r.number).map(|p| (p, r.count))).collect()).unwrap_or_default();
            let syms = device_symbols(prj, tag);
            let dt = crate::structure::Dt::parse(tag);
            Some(match key {
                "device.tag" => tag.clone(),
                "device.description" => dev.map(|d| d.description.clone()).unwrap_or_default(),
                "device.function_text" => syms.first().map(|(_, s)| s.function_text.clone()).unwrap_or_default(),
                "device.letter" => dt.name.trim_start_matches('-').chars().take_while(|c| c.is_alphabetic()).collect(),
                "device.structure" => dt.structure(),
                "device.assignment" => dt.assignment.clone(),
                "device.function" => dt.function.clone(),
                "device.installation" => dt.installation.clone(),
                "device.location" => dt.location.clone(),
                "device.other" => dt.other.clone(),
                "device.part_type" => crate::structure::part_type(prj, tag).unwrap_or_default(),
                "device.main_position" => syms.first().map(|(pi, s)| position(prj, *pi, s)).unwrap_or_default(),
                "device.functions" => syms.len().to_string(),
                "device.main_function" => {
                    let listed = listed_functions(prj, &syms);
                    let count = |rank: u8| listed.iter().filter(|f| f.0 == rank).count();
                    listed.first().map(|(_, _, s)| main_function_text(prj, s, count(0), count(1))).unwrap_or_default()
                }
                "device.shown_function_text" => listed_functions(prj, &syms).first().map(|(_, pi, s)| crate::text::function_text(prj, *pi, s).replace('\n', " ")).unwrap_or_default(),
                "device.main_reference" => listed_functions(prj, &syms).first().map(|(_, pi, s)| crate::frame::reference(prj, *pi, s.pos)).unwrap_or_default(),
                "device.aux_functions" => listed_functions(prj, &syms).iter().filter(|f| f.0 == 2).count().to_string(),
                "device.definition" => function_def(prj, obj).map(|f| f.title()).unwrap_or_default(),
                "device.parts" => join(dev.map(|d| d.parts.iter().map(|r| r.number.as_str()).collect()).unwrap_or_default()),
                "device.type_numbers" => join(parts.iter().map(|(p, _)| p.type_number.as_str()).collect()),
                "device.order_numbers" => join(parts.iter().map(|(p, _)| p.order_number.as_str()).collect()),
                "device.manufacturers" => join(parts.iter().map(|(p, _)| p.manufacturer.as_str()).collect()),
                "device.suppliers" => join(parts.iter().map(|(p, _)| p.supplier.as_str()).collect()),
                "device.part_count" => dev.map(|d| d.parts.iter().map(|r| r.count).sum::<u32>().to_string()).unwrap_or_else(|| "0".into()),
                "device.price" => num(parts.iter().map(|(p, n)| p.total_price(*n as f32) as f64).sum()),
                "device.total_weight" => num(parts.iter().map(|(p, n)| (p.weight * *n as f32) as f64).sum()),
                _ => return None,
            })
        }
        Object::Function(id) => {
            let (pi, s) = find_symbol(prj, *id)?;
            let sd = prj.symbol(&s.sym);
            // The data of the function; what is drawn here (symbol, place, pins, references) stays.
            let f = prj.function_of(s);
            Some(match key {
                "terminal.number" => prj.terminal_key(f),
                "function.label" | "plc.address" => f.label.clone(),
                "function.function_text" => f.function_text.clone(),
                "function.part_index" => match selected_part_number(prj, s) {
                    Some(number) => prj.devices.get(&s.tag).and_then(|d| d.parts.iter().position(|p| p.number == number)).map(|i| (i+1).to_string()).unwrap_or_else(|| "1".into()),
                    None if f.values.contains_key("function.part_number") => "0".into(),
                    None => "1".into(),
                },
                "function.part_number" => selected_part_number(prj, s).unwrap_or_default().to_string(),
                "function.pins" => s.pins.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" "),
                "function.symbol" => sd.map(|d| tr(d.name).to_string()).unwrap_or_default(),
                "function.symbol_key" => s.sym.clone(),
                "function.position" => position(prj, pi, s),
                "function.page" => prj.pages[pi].name.clone(),
                CROSS_REFERENCES => CROSS_REFERENCE_TEXT.get().map(|f| f(prj, pi, s)).unwrap_or_default(),
                "function.definition" => functions::of_symbol(prj, s).map(|f| f.title()).unwrap_or_default(),
                "function.category" => functions::of_symbol(prj, s).map(|f| f.category.title().to_string()).unwrap_or_default(),
                "function.main" => yes_no(matches!(prj.symbol(&f.sym).map(|d| f.func(&d)), Some(Func::Main { .. }))),
                "terminal.strip" | "plc.card" => s.tag.clone(),
                _ => return None,
            })
        }
        Object::Cable(tag) => {
            let c = prj.cable(tag)?;
            Some(match key {
                "cable.tag" => c.tag.clone(),
                "cable.type" => c.cable_type.clone(),
                "cable.description" => c.description.clone(),
                "cable.cores" => c.cores.clone(),
                "cable.core_count" => c.core_list().len().to_string(),
                "cable.cross_section" => c.cross_section.clone(),
                "cable.length" => if c.length == 0.0 { String::new() } else { num(c.length as f64) },
                "cable.part" => c.part.clone(),
                "cable.diameter" => if c.diameter == 0.0 { String::new() } else { num(c.diameter as f64) },
                _ => return None,
            })
        }
        Object::Part(_) | Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) | Object::Derived(..) => None,
    }
}

/// What a placed symbol is to its device in the project index, the device list and the cross references.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceRole {
    Main,
    Aux,
    Plc,
    /// A terminal, a plug pin or a device connection point: neither a main nor an auxiliary function.
    Other,
    Overview,
    /// A device box that extends the device or shows its connection points.
    Box,
}

/// The role of a symbol on a page of which the devices have `scope` ([`Project::device_scope`]); none without a device
/// tag, for a symbol that is no function of a device, and for one its page does not count.
pub fn device_role(scope: DeviceScope, def: &SymbolDef, s: &SymbolInst) -> Option<DeviceRole> {
    let func = s.func(def);
    let counts = match scope {
        DeviceScope::Functions => true,
        DeviceScope::Overviews => func == Func::Overview,
        DeviceScope::Nothing => false,
    };
    if s.tag.is_empty() || !counts {
        return None;
    }
    Some(match func {
        Func::Main { .. } if s.box_role != DeviceBoxRole::Device => DeviceRole::Box,
        Func::Main { .. } => DeviceRole::Main,
        Func::Aux(_) | Func::Auxiliary => DeviceRole::Aux,
        Func::Plc => DeviceRole::Plc,
        Func::Terminal | Func::Plug(_) | Func::Connection => DeviceRole::Other,
        Func::Overview => DeviceRole::Overview,
        Func::Interruption | Func::Potential | Func::Junction | Func::Graphic => return None,
    })
}

/// The order of the auxiliary functions and PLC points of a device: page, x, y.
pub fn by_place(a: (usize, f32, f32), b: (usize, f32, f32)) -> std::cmp::Ordering {
    a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))
}

/// The main function of a device as the device list names it: the symbol name of its first listed function `s`,
/// with their number for a device of `others` (terminals, PLC points, plug pins) without one of `mains`.
pub fn main_function_text(prj: &Project, s: &SymbolInst, mains: usize, others: usize) -> String {
    let name = prj.symbol(&s.sym).map(|d| tr(d.name)).unwrap_or("?");
    match (mains, others) {
        (0, 0) => tr("(missing main function)").to_string(),
        (0, n) => format!("{name} ×{n}"),
        _ => name.to_string(),
    }
}

/// Where a row about a device leads (page index, symbol): the function the device list and `device.main_function`
/// show, else its first symbol.
pub fn device_place(prj: &Project, tag: &str) -> Option<(usize, u64)> {
    let symbols = device_symbols(prj, tag);
    let listed = listed_functions(prj, &symbols).first().map(|(_, page, s)| (*page, s.id));
    listed.or_else(|| symbols.first().map(|(page, s)| (*page, s.id)))
}

/// The functions the device list counts among the `symbols` of a device, as the project index sorts them (rank,
/// page, symbol): rank 0 main functions, 1 PLC points, terminals, plug pins and connection points, 2 auxiliary
/// functions, 3 overview symbols; device boxes left out.
fn listed_functions<'a>(prj: &Project, symbols: &[(usize, &'a SymbolInst)]) -> Vec<(u8, usize, &'a SymbolInst)> {
    let mut v: Vec<(u8, usize, &'a SymbolInst)> = Vec::new();
    for &(pi, s) in symbols {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        let rank = match device_role(prj.device_scope(&prj.pages[pi]), &def, s) {
            Some(DeviceRole::Main) => 0,
            Some(DeviceRole::Plc | DeviceRole::Other) => 1,
            Some(DeviceRole::Aux) => 2,
            Some(DeviceRole::Overview) => 3,
            Some(DeviceRole::Box) | None => continue,
        };
        v.push((rank, pi, s));
    }
    v.sort_by(|a, b| {
        let place = |f: &(u8, usize, &SymbolInst)| (f.1, f.2.pos.x, f.2.pos.y);
        a.0.cmp(&b.0).then_with(|| if a.0 == 2 { by_place(place(a), place(b)) } else { std::cmp::Ordering::Equal })
    });
    v
}

fn position(prj: &Project, page_i: usize, s: &SymbolInst) -> String {
    format!("{}{}", crate::structure::page_designation(&prj.pages[page_i]), crate::frame::reference(prj, page_i, s.pos))
}

fn set_field(prj: &mut Project, obj: &Object, key: &str, v: &str) -> Result<(), String> {
    let missing = || tr_fmt!("No such object: {}", key);
    let v = v.to_string();
    match obj {
        Object::Project => {
            let i = &mut prj.info;
            match key {
                "project.name" => i.name = v,
                "project.description" => i.description = v,
                "project.company" => i.company = v,
                "project.creator" => i.creator = v,
                "project.date" => i.date = v,
                "project.revision" => i.revision = v,
                _ => return Err(missing()),
            }
        }
        Object::Page(id) => {
            let page_i = prj.pages.iter().position(|p| p.id == *id).ok_or_else(missing)?;
            if prj.pages[page_i].locked {
                return Err(crate::model::released::Refusal::of(prj, [*id]).refuse());
            }
            if let Some(kind) = key.strip_prefix("page.").and_then(crate::structure::page_aspect).filter(|k| key == format!("page.{}", k.key)) {
                let code = crate::structure::check_code(kind, &v)?;
                crate::structure::set_page_aspect(prj, page_i, kind, &code);
                return Ok(());
            }
            let pg = &mut prj.pages[page_i];
            match key {
                "page.name" if v.is_empty() => return Err(tr("The page needs a number").into()),
                "page.name" => pg.name = v,
                "page.description" => pg.description = v,
                "page.assignment" => pg.assignment = v,
                "page.function" => pg.function = v,
                "page.installation" => pg.installation = v,
                "page.location" => pg.location = v,
                "page.other" => pg.other = v,
                "page.product" => pg.product = v,
                _ => return Err(missing()),
            }
        }
        Object::Device(tag) => match key {
            "device.description" => {
                prj.devices.entry(tag.clone()).or_default().description = v;
            }
            "device.function_text" => {
                let id = device_symbols(prj, tag).first().map(|(_, s)| s.id).ok_or_else(missing)?;
                find_symbol_mut(prj, id).ok_or_else(missing)?.function_text = v;
            }
            _ => return Err(missing()),
        },
        Object::Function(id) => {
            if key == "function.part_index" { return set_function_part_index(prj, *id, &v); }
            let terminal = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == *id).and_then(|s| prj.symbol(&s.sym)).is_some_and(|d| d.func == Func::Terminal);
            // The key a terminal shows: its designation alone on the block of another designation.
            let key_shown = find_symbol(prj, *id).map(|(_, s)| prj.terminal_key(s));
            let s = find_symbol_mut(prj, *id).ok_or_else(missing)?;
            match key {
                // What touches the level of a terminal goes through the checked step of the
                // front ends (`set_properties`, the editor); here only what it shows already
                // and a designation that leaves the level alone.
                "terminal.number" | "function.label" if terminal => {
                    let key_shown = key_shown.unwrap_or_else(|| s.terminal_key());
                    let level_shown = key_shown != s.label;
                    let shown = if key == "terminal.number" { key_shown } else { s.label.clone() };
                    match crate::model::parse_terminal_key(&v) {
                        _ if v == shown => {}
                        (label, None) if !level_shown => s.label = label.to_string(),
                        _ => return Err(tr_fmt!("{}: a terminal number with a level is set by set_terminal, the terminals table or the properties of the editor", v)),
                    }
                }
                "function.label" | "terminal.number" | "plc.address" => s.label = v,
                "function.function_text" => s.function_text = v,
                _ => return Err(missing()),
            }
        }
        Object::Cable(tag) => {
            let c = prj.cables.iter_mut().find(|c| c.tag == *tag).ok_or_else(missing)?;
            let f = || v.parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(0.0);
            match key {
                "cable.type" => c.cable_type = v.clone(),
                "cable.description" => c.description = v.clone(),
                "cable.cores" => {
                    let old = c.core_list();
                    c.cores = v.clone();
                    c.rename_core_rows(&old);
                }
                "cable.cross_section" => c.cross_section = v.clone(),
                "cable.length" => c.length = f(),
                "cable.part" => c.part = v.clone(),
                "cable.diameter" => c.diameter = f(),
                _ => return Err(missing()),
            }
        }
        Object::Part(_) | Object::Connection(_) | Object::Wire(_) | Object::Issue(_) | Object::Comment(_) | Object::Derived(..) => return Err(missing()),
    }
    Ok(())
}

/// Number of property values stored in the project, per object class.
pub fn statistics(prj: &Project) -> BTreeMap<ObjectClass, usize> {
    let mut out = BTreeMap::new();
    let mut count = |v: &Values| {
        for k in v.keys() {
            if let Some(d) = valid_key(prj, k) {
                *out.entry(d.class).or_insert(0) += 1;
            }
        }
    };
    count(&prj.info.properties);
    prj.pages.iter().for_each(|p| count(&p.values.to_map()));
    prj.pages.iter().flat_map(|p| p.symbols.iter()).for_each(|s| count(&s.values.to_map()));
    prj.pages.iter().flat_map(|p| p.regions.iter()).for_each(|r| count(&r.values));
    prj.devices.values().for_each(|d| count(&d.values));
    prj.cables.iter().for_each(|c| count(&c.values));
    let schema = crate::schema::Schema::of(prj);
    for prop in prj.property_rows.props() {
        if let Some(d) = schema.by_id(prop) {
            *out.entry(d.class).or_insert(0) += prj.property_rows.count_prop(prop);
        }
    }
    out
}
