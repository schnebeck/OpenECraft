//! Property paths: `device.rated_power`, `rated_power`, `supplementary[2]`,
//! `device.part.manufacturer`. A path names a property of an object and, through
//! `.part.` and `.device.` hops, of an object related to it. It is resolved to a typed
//! [`PropValue`] with `properties::get_value`; the queries of the plugin API and the
//! format language build on it.
//!
//! A path is dotted names, the last with an optional `[index]`. At each object the rest
//! of the path is first read as a full name (`device.rated_power`), then, when it is a
//! single name, as a short name within the kinds of the object (`rated_power`); only
//! when no property fits, its first name is taken as a hop to a related object. A
//! relation that is missing (a device without a part) gives no value, not an error;
//! a name no property has is an error.

use crate::model::properties::{DataType, ObjectClass, PropDef};
use crate::model::Project;
use crate::properties::{self, Object, PropValue};
use crate::schema::{applies, Schema};
use crate::units::{Unit, UnitGroup};
use openecraft_i18n::tr_fmt;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    names: Vec<String>,
    index: Option<u16>,
}

impl Path {
    pub fn parse(text: &str) -> Result<Path, String> {
        let text = text.trim();
        let bad = || tr_fmt!("Not a property path: {}", text);
        let (body, index) = match text.strip_suffix(']') {
            Some(rest) => {
                let (body, i) = rest.rsplit_once('[').ok_or_else(bad)?;
                (body, Some(i.trim().parse::<u16>().map_err(|_| bad())?))
            }
            None => (text, None),
        };
        let names: Vec<String> = body.split('.').map(|n| n.trim().to_string()).collect();
        let name_ok = |n: &String| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-');
        if !names.iter().all(name_ok) {
            return Err(bad());
        }
        Ok(Path { names, index })
    }

    /// A path of names already split (the steps of a format); only the last name may have an index.
    pub fn from_names(names: Vec<String>, index: Option<u16>) -> Result<Path, String> {
        if names.is_empty() || names.iter().any(|n| n.is_empty()) {
            return Err(tr_fmt!("Not a property path: {}", names.join(".")));
        }
        Ok(Path { names, index })
    }

    /// The first name when it is an object kind (`device` of `device.rated_power`).
    pub fn kind(&self) -> Option<ObjectClass> {
        ObjectClass::from_key(self.names.first()?)
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.names.join("."))?;
        match self.index {
            Some(i) => write!(f, "[{i}]"),
            None => Ok(()),
        }
    }
}

/// A relation a path follows from one object to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hop {
    Part,
    Device,
}

impl Hop {
    fn from_name(name: &str) -> Option<Hop> {
        match name {
            "part" => Some(Hop::Part),
            "device" => Some(Hop::Device),
            _ => None,
        }
    }

    /// The related object; an object that does not exist when there is none, which has no values.
    fn apply(self, prj: &Project, obj: &Object) -> Object {
        match (self, obj) {
            (Hop::Part, Object::Part(_)) | (Hop::Device, Object::Device(_)) => obj.clone(),
            (Hop::Part, Object::Function(id)) => {
                let number = properties::find_symbol(prj, *id).and_then(|(_, s)| properties::selected_part_number(prj, s));
                Object::Part(number.unwrap_or_default().into())
            }
            (Hop::Part, Object::Device(tag)) => {
                let number = prj.devices.get(tag).and_then(|d| d.parts.first()).map(|p| p.number.clone());
                Object::Part(number.unwrap_or_default())
            }
            (Hop::Device, Object::Function(id)) => Object::Device(properties::find_symbol(prj, *id).map(|(_, s)| s.tag.clone()).unwrap_or_default()),
            (Hop::Part, _) => Object::Part(String::new()),
            (Hop::Device, _) => Object::Device(String::new()),
        }
    }
}

/// The key (with index) of the property the names denote at this object, if there is one.
fn key_at<'a>(prj: &'a Project, obj: &Object, names: &[String], index: Option<u16>) -> Result<Option<(String, &'a PropDef)>, String> {
    let Some(def) = def_for(prj, &obj.classes(prj), names)? else { return Ok(None) };
    let key = match index {
        Some(i) => format!("{}[{i}]", def.key),
        None => def.key.clone(),
    };
    properties::valid_key(prj, &key).ok_or_else(|| tr_fmt!("Unknown property: {}", key))?;
    Ok(Some((key, def)))
}

/// The definition the names denote at an object of these classes, if there is one.
fn def_for<'a>(prj: &'a Project, classes: &[ObjectClass], names: &[String]) -> Result<Option<&'a PropDef>, String> {
    let schema = Schema::of(prj);
    let name = names.join(".");
    let mut def: Option<&PropDef> = schema.by_name(&name).filter(|d| classes.iter().any(|c| applies(d, *c)));
    if def.is_none() && names.len() == 1 {
        for class in classes {
            if let Some(d) = schema.by_short_name(*class, &name)? {
                def = Some(d);
                break;
            }
        }
    }
    if def.is_none() && names.len() == 2 {
        if let Some(kind) = ObjectClass::from_key(&names[0]).filter(|k| classes.contains(k)) {
            def = schema.by_short_name(kind, &names[1])?;
        }
    }
    Ok(def)
}

/// The value of the path at an object (`PropValue::None` when it has none).
pub fn resolve(prj: &Project, start: &Object, path: &Path) -> Result<PropValue, String> {
    resolve_with_unit(prj, start, path).map(|(value, _)| value)
}

/// The unit group and unit a plain number of a property is in (`rated_power` is a real in kW).
pub type NumberUnit = (UnitGroup, &'static Unit);

fn number_unit(d: &PropDef) -> Option<NumberUnit> {
    if d.unit.is_empty() {
        return None;
    }
    let groups = UnitGroup::from_key(&d.unit_group).into_iter().chain(UnitGroup::ALL.iter().copied());
    groups.into_iter().find_map(|g| g.unit(&d.unit).map(|u| (g, u)))
}

/// Like [`resolve`], with the unit of a numeric property, to compare it with `5 kW`.
pub fn resolve_with_unit(prj: &Project, start: &Object, path: &Path) -> Result<(PropValue, Option<NumberUnit>), String> {
    let mut obj = start.clone();
    let mut names = &path.names[..];
    loop {
        if let Some((key, def)) = key_at(prj, &obj, names, path.index)? {
            return Ok((properties::get_value(prj, &obj, &key), number_unit(def)));
        }
        match names.split_first() {
            Some((first, rest)) if !rest.is_empty() && Hop::from_name(first).is_some() => {
                obj = Hop::from_name(first).unwrap().apply(prj, &obj);
                names = rest;
            }
            _ => return Err(tr_fmt!("Unknown property: {}", path)),
        }
    }
}

/// The property a path names, with the object it is read at (after the hops).
pub struct Located<'a> {
    pub object: Object,
    /// The key with its index (`user.tap[2]`).
    pub key: String,
    pub def: &'a PropDef,
    /// The unit a plain number of the property is in.
    pub unit: Option<NumberUnit>,
}

/// Where a path leads, without reading the value: `Ok(None)` when no property fits the
/// path (what [`resolve`] reports as unknown).
pub fn locate<'a>(prj: &'a Project, start: &Object, path: &Path) -> Result<Option<Located<'a>>, String> {
    let mut obj = start.clone();
    let mut names = &path.names[..];
    loop {
        if let Some((key, def)) = key_at(prj, &obj, names, path.index)? {
            return Ok(Some(Located { object: obj, key, def, unit: number_unit(def) }));
        }
        match names.split_first() {
            Some((first, rest)) if !rest.is_empty() && Hop::from_name(first).is_some() => {
                obj = Hop::from_name(first).unwrap().apply(prj, &obj);
                names = rest;
            }
            _ => return Ok(None),
        }
    }
}

/// Where the property `def` is read at the object the hops lead to: the way a path leads
/// there, but with the property known (a name of a format that is bound to it), so that what
/// the text says no longer matters. `Ok(None)` when the object has no such property.
pub fn locate_def<'a>(prj: &'a Project, start: &Object, hops: &[String], def: &'a PropDef, index: Option<u16>) -> Result<Option<Located<'a>>, String> {
    let mut obj = start.clone();
    for name in hops {
        let hop = Hop::from_name(name).ok_or_else(|| tr_fmt!("Not a property path: {}", name))?;
        obj = hop.apply(prj, &obj);
    }
    // No check of the class: a name with a kind in front (`device.code` read at a function)
    // reads the property at the object itself, where it is inherited.
    let key = match index {
        Some(i) => format!("{}[{i}]", def.key),
        None => def.key.clone(),
    };
    properties::valid_key(prj, &key).ok_or_else(|| tr_fmt!("Unknown property: {}", key))?;
    Ok(Some(Located { object: obj, key, def, unit: number_unit(def) }))
}

/// The property the names denote for objects of these classes, found as [`locate`] finds it
/// but without an object: the number of leading names that are hops (`device.` of
/// `device.part.manufacturer`), then the definition, whose name the rest is written in.
pub fn naming<'a>(prj: &'a Project, classes: &[ObjectClass], names: &[String]) -> Result<Option<(usize, &'a PropDef)>, String> {
    let mut classes = classes.to_vec();
    let mut skipped = 0;
    loop {
        if let Some(def) = def_for(prj, &classes, &names[skipped..])? {
            return Ok(Some((skipped, def)));
        }
        match names[skipped..].split_first() {
            Some((first, rest)) if !rest.is_empty() && HOPS.contains(&first.as_str()) => {
                classes = hop_classes(first).unwrap_or_default();
                skipped += 1;
            }
            _ => return Ok(None),
        }
    }
}

/// Every object of a kind: the project, the pages, the devices, the symbols that are
/// functions (terminals, PLC points), the cables, the project's parts.
pub fn objects(prj: &Project, kind: ObjectClass) -> Vec<Object> {
    match kind {
        ObjectClass::Project => vec![Object::Project],
        ObjectClass::Page => prj.pages.iter().map(|p| Object::Page(p.id)).collect(),
        ObjectClass::Device => {
            let mut tags = prj.all_tags();
            tags.extend(prj.devices.keys().cloned());
            tags.sort();
            tags.dedup();
            tags.into_iter().map(Object::Device).collect()
        }
        ObjectClass::Function | ObjectClass::Terminal | ObjectClass::PlcPoint => prj
            .pages
            .iter()
            .flat_map(|p| p.symbols.iter())
            .filter(|s| !s.is_placement())
            .map(|s| Object::Function(s.id))
            .filter(|o| o.classes(prj).contains(&kind))
            .collect(),
        ObjectClass::Cable => prj.cables.iter().map(|c| Object::Cable(c.tag.clone())).collect(),
        ObjectClass::Part => prj.parts.iter().map(|p| Object::Part(p.number.clone())).collect(),
    }
}

// ------------------------------------------------------------------------------ sets

/// A place a path leads to: an object, or one connection point of a function (which is no
/// object of its own: it has no properties of the schema, only the few of [`PIN_PROPERTIES`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Object(Object),
    /// The connection point `pin` (an index into the pins of the symbol) of the function (symbol) with this id.
    Pin { symbol: u64, pin: usize },
    /// The part reference `index` of a device: its part, with the few of [`REFERENCE_PROPERTIES`].
    PartReference { device: String, index: usize },
}

impl Node {
    /// The object whose properties are read here; none for a connection point.
    pub fn object(&self, prj: &Project) -> Option<Object> {
        match self {
            Node::Object(o) => Some(o.clone()),
            Node::Pin { .. } => None,
            Node::PartReference { device, index } => {
                let number = prj.devices.get(device).and_then(|d| d.parts.get(*index)).map(|r| r.number.clone());
                Some(Object::Part(number.unwrap_or_default()))
            }
        }
    }
}

/// Where a hop leads from a node: the nodes, and whether the hop is a set (a list when read
/// through, however many it has) or one relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hopped {
    pub nodes: Vec<Node>,
    pub set: bool,
}

/// The names of the relations a path follows, besides `part` and `device`: the functions of
/// a device (`device_functions`), the connection points of a function or a device
/// (`connection_points`), what a connection point is wired to (`target`: the functions at
/// the other ends of its wires, through junctions), the parts of a device or of the device of
/// a function, one per part reference (`device_parts`), the function of a connection point
/// (`function`), the page of a function (`page`) and the project (`project`).
pub const HOPS: &[&str] = &["part", "device", "device_functions", "connection_points", "target", "device_parts", "function", "page", "project"];

/// The properties a connection point has: its designation, its number (the position of its
/// pin), its kind (`PE`, `N` or `L` by its designation, empty for any other), its stable id
/// ([`SymbolInst::point_id`](crate::model::SymbolInst::point_id)) and its logic attributes
/// ([`crate::points::ATTRIBUTES`]).
pub const PIN_PROPERTIES: &[&str] = &["name", "number", "kind", "id"];

/// What a part reference has besides the properties of its part: the quantity entered at it.
pub const REFERENCE_PROPERTIES: &[&str] = &["quantity"];

/// Whether `name` is read at the elements of the set `hop` themselves, where no definition of the schema stands for it.
pub fn is_element_property(hop: &str, name: &str) -> bool {
    match hop {
        "connection_points" => PIN_PROPERTIES.contains(&name) || crate::points::kind(name).is_some(),
        "device_parts" => REFERENCE_PROPERTIES.contains(&name),
        _ => false,
    }
}

/// The relations that lead to a set. `device_functions` is not called `functions`: that is
/// the built-in property `device.functions` (the number of functions), which stays what it is.
pub const SET_HOPS: &[&str] = &["device_functions", "connection_points", "target", "device_parts"];

/// The classes of the objects a hop leads to (none for a connection point).
pub fn hop_classes(name: &str) -> Option<Vec<ObjectClass>> {
    use ObjectClass::*;
    Some(match name {
        "part" | "device_parts" => vec![Part],
        "device" => vec![Device, Part],
        "device_functions" | "function" | "target" => vec![Function, Terminal, PlcPoint, Part],
        "page" => vec![Page],
        "project" => vec![Project],
        "connection_points" => Vec::new(),
        _ => return None,
    })
}

/// Whether the names are only relations, with a property of a connection point or a part reference at the end
/// (`connection_points`, `device_functions.connection_points.target`, `connection_points.name`):
/// what a path of a format may be besides a property.
pub fn navigates(names: &[String]) -> bool {
    let Some((last, hops)) = names.split_last() else { return false };
    let is_hop = |n: &String| HOPS.contains(&n.as_str());
    hops.iter().all(is_hop) && (is_hop(last) || hops.last().is_some_and(|h| is_element_property(h, last)))
}

fn function_symbols(prj: &Project, tag: &str) -> Vec<Node> {
    if tag.is_empty() {
        return Vec::new();
    }
    properties::placed_symbols(prj, tag)
        .into_iter()
        .filter(|s| prj.symbol(&s.sym).is_some_and(|d| s.func(&d).has_tag()))
        .map(|s| Node::Object(Object::Function(s.id)))
        .collect()
}

/// The connection points of the symbol: the pins that are not inside it.
fn pins_of(prj: &Project, symbol: u64) -> Vec<Node> {
    let Some((_, s)) = properties::find_symbol(prj, symbol) else { return Vec::new() };
    let Some(def) = prj.symbol(&s.sym) else { return Vec::new() };
    (0..def.pins.len()).filter(|i| !def.pins[*i].internal).map(|pin| Node::Pin { symbol, pin }).collect()
}

/// The functions at the other ends of the wires of a connection point: along the wires of
/// its page, through the points where wires meet, to the first connection points of devices.
fn targets(prj: &Project, symbol: u64, pin: usize) -> Vec<Node> {
    use std::collections::{HashMap, HashSet};
    let Some((pi, s)) = properties::find_symbol(prj, symbol) else { return Vec::new() };
    let Some(def) = prj.symbol(&s.sym) else { return Vec::new() };
    if pin >= def.pins.len() {
        return Vec::new();
    }
    let page = &prj.pages[pi];
    let start = def.pin_world(pin, s.pos, s.rot, s.mirror).key();
    let mut landed: HashMap<(i64, i64), Vec<(u64, usize)>> = HashMap::new();
    for t in &page.symbols {
        let Some(d) = prj.symbol(&t.sym).filter(|d| t.func(d).has_tag() && !t.tag.is_empty()) else { continue };
        for j in (0..d.pins.len()).filter(|j| !d.pins[*j].internal) {
            landed.entry(d.pin_world(j, t.pos, t.rot, t.mirror).key()).or_default().push((t.id, j));
        }
    }
    let mut next: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
    for w in &page.wires {
        let (a, b) = (w.a.key(), w.b.key());
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    }
    let (mut seen, mut queue, mut found) = (HashSet::from([start]), vec![start], Vec::<u64>::new());
    while let Some(at) = queue.pop() {
        for q in next.get(&at).into_iter().flatten() {
            if !seen.insert(*q) {
                continue;
            }
            match landed.get(q) {
                // A connection point of a device ends the way.
                Some(ends) => {
                    for (id, _) in ends.iter().filter(|e| **e != (symbol, pin)) {
                        if !found.contains(id) {
                            found.push(*id);
                        }
                    }
                }
                None => queue.push(*q),
            }
        }
    }
    found.sort_unstable();
    found.into_iter().map(|id| Node::Object(Object::Function(id))).collect()
}

/// The part references of a device in their order.
fn parts_of(prj: &Project, tag: &str) -> Vec<Node> {
    prj.devices.get(tag).map(|d| (0..d.parts.len()).map(|index| Node::PartReference { device: tag.to_string(), index }).collect()).unwrap_or_default()
}

fn page_of(prj: &Project, symbol: u64) -> Vec<Node> {
    properties::find_symbol(prj, symbol).map(|(pi, _)| Node::Object(Object::Page(prj.pages[pi].id))).into_iter().collect()
}

/// The nodes a relation leads to from a node, `None` when the node has no such relation (the
/// name may be a property there). A relation that is missing (a device without a part) leads
/// to an object that does not exist, which has no values.
pub fn hop(prj: &Project, node: &Node, name: &str) -> Option<Hopped> {
    let one = |n: Node| Some(Hopped { nodes: vec![n], set: false });
    let many = |nodes: Vec<Node>| Some(Hopped { nodes, set: true });
    match (node, name) {
        (Node::Object(o), "part" | "device") => {
            let hop = Hop::from_name(name)?;
            one(Node::Object(hop.apply(prj, o)))
        }
        (Node::PartReference { .. }, "part") => node.object(prj).and_then(|o| one(Node::Object(o))),
        (Node::PartReference { device, .. }, "device") => one(Node::Object(Object::Device(device.clone()))),
        (_, "project") => one(Node::Object(Object::Project)),
        (Node::Object(Object::Device(tag)), "device_functions") => many(function_symbols(prj, tag)),
        (Node::Object(Object::Function(id)), "device_functions") => match properties::find_symbol(prj, *id) {
            Some((_, s)) if !s.tag.is_empty() => many(function_symbols(prj, &s.tag)),
            _ => many(vec![Node::Object(Object::Function(*id))]),
        },
        (Node::Object(Object::Function(id)), "connection_points") => many(pins_of(prj, *id)),
        (Node::Object(Object::Device(tag)), "device_parts") => many(parts_of(prj, tag)),
        (Node::Object(Object::Function(id)), "device_parts") => many(properties::find_symbol(prj, *id).map(|(_, s)| parts_of(prj, &s.tag)).unwrap_or_default()),
        (Node::Object(Object::Device(tag)), "connection_points") => {
            let ids = function_symbols(prj, tag);
            many(ids.iter().flat_map(|n| if let Node::Object(Object::Function(id)) = n { pins_of(prj, *id) } else { Vec::new() }).collect())
        }
        (Node::Object(Object::Function(id)), "page") => Some(Hopped { nodes: page_of(prj, *id), set: false }),
        (Node::Object(Object::Device(tag)), "page") => {
            let first = function_symbols(prj, tag).into_iter().next();
            Some(Hopped { nodes: first.and_then(|n| if let Node::Object(Object::Function(id)) = n { page_of(prj, id).into_iter().next() } else { None }).into_iter().collect(), set: false })
        }
        (Node::Object(Object::Page(_)), "page") => one(node.clone()),
        (Node::Pin { symbol, .. }, "function") => one(Node::Object(Object::Function(*symbol))),
        (Node::Pin { symbol, .. }, "device") => one(Node::Object(Hop::Device.apply(prj, &Object::Function(*symbol)))),
        (Node::Pin { symbol, .. }, "page") => Some(Hopped { nodes: page_of(prj, *symbol), set: false }),
        (Node::Pin { symbol, pin }, "target") => many(targets(prj, *symbol, *pin)),
        _ => None,
    }
}

/// A property a place of a set has itself ([`is_element_property`]).
pub fn element_value(prj: &Project, node: &Node, name: &str) -> Option<PropValue> {
    match node {
        Node::Object(_) => None,
        Node::Pin { symbol, pin } => pin_value(prj, *symbol, *pin, name),
        Node::PartReference { device, index } if name == "quantity" => {
            prj.devices.get(device).and_then(|d| d.parts.get(*index)).map(|r| PropValue::Int(i64::from(r.quantity())))
        }
        Node::PartReference { .. } => None,
    }
}

/// A property of a connection point: its designation (the one the symbol shows, else the
/// one of its pin), its number and its kind.
pub fn pin_value(prj: &Project, symbol: u64, pin: usize, name: &str) -> Option<PropValue> {
    let (_, s) = properties::find_symbol(prj, symbol)?;
    let def = prj.symbol(&s.sym)?;
    let designation = s.pins.get(pin).filter(|d| !d.is_empty()).cloned().unwrap_or_else(|| def.pins.get(pin).map(|p| p.label.to_string()).unwrap_or_default());
    match name {
        "name" => Some(PropValue::Text(designation)),
        "number" => Some(PropValue::Int(pin as i64 + 1)),
        "id" => Some(PropValue::Int(i64::from(s.point_id(pin)))),
        "kind" => {
            let d = designation.trim().to_uppercase();
            let phase = d.strip_prefix('L').is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit() || c == '+' || c == '-'));
            Some(PropValue::Text(match d.as_str() {
                "PE" => "PE".into(),
                "N" => "N".into(),
                _ if phase => "L".into(),
                _ => String::new(),
            }))
        }
        _ => {
            let text = s.point_value(&def, pin, name)?;
            Some(match crate::points::kind(name) {
                Some(crate::points::Kind::Count) => text.parse().map_or(PropValue::None, PropValue::Int),
                Some(crate::points::Kind::Flag) => PropValue::Bool(text == "true"),
                _ => PropValue::Text(text),
            })
        }
    }
}

/// The property a path of names denotes at an object, if there is one (no hop is followed).
pub fn property_at<'a>(prj: &'a Project, obj: &Object, names: &[String], index: Option<u16>) -> Result<Option<Located<'a>>, String> {
    Ok(key_at(prj, obj, names, index)?.map(|(key, def)| Located { object: obj.clone(), key, def, unit: number_unit(def) }))
}

/// The node as text: the object as [`reference`] writes it, a connection point as `pin:<symbol id>:<pin>`,
/// a part reference as `part_reference:<position>:<device>`.
pub fn node_reference(prj: &Project, node: &Node) -> String {
    match node {
        Node::Object(o) => reference(prj, o),
        Node::Pin { symbol, pin } => format!("pin:{symbol}:{pin}"),
        Node::PartReference { device, index } => format!("part_reference:{index}:{device}"),
    }
}

/// The object as `Object::parse` reads it (`device:-Q1`).
pub fn reference(prj: &Project, obj: &Object) -> String {
    match obj {
        Object::Project => "project".into(),
        Object::Page(id) => prj.pages.iter().find(|p| p.id == *id).map(|p| format!("page:{}", p.name)).unwrap_or_default(),
        Object::Device(tag) => format!("device:{tag}"),
        Object::Function(id) => format!("function:{id}"),
        Object::Cable(tag) => format!("cable:{tag}"),
        Object::Part(number) => format!("part:{number}"),
        Object::Connection(key) => format!("connection:{key}"),
        Object::Wire(id) => format!("wire:{id}"),
        Object::Issue(key) => format!("issue:{key}"),
        Object::Comment(id) => format!("comment:{id}"),
        Object::Derived(kind, i) => format!("{}:{i}", kind.key()),
    }
}

// ---------------------------------------------------------------------- comparison

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
}

/// Whether a path names a property of the objects of a class: a full name, a short
/// name (also `device.rated_power`) or a hop to a part or device and a name there.
/// Two definitions with one short name are an error.
pub fn defined_for(prj: &Project, class: ObjectClass, path: &Path) -> Result<bool, String> {
    let schema = Schema::of(prj);
    let name = path.names.join(".");
    if schema.by_name(&name).is_some_and(|d| applies(d, class)) {
        return Ok(true);
    }
    match path.names.as_slice() {
        [short] => Ok(schema.by_short_name(class, short)?.is_some()),
        [first, rest @ ..] => {
            if ObjectClass::from_key(first) == Some(class) && rest.len() == 1 && schema.by_short_name(class, &rest[0])?.is_some() {
                return Ok(true);
            }
            let target = match Hop::from_name(first) {
                Some(Hop::Part) => ObjectClass::Part,
                Some(Hop::Device) => ObjectClass::Device,
                None => return Ok(false),
            };
            defined_for(prj, target, &Path { names: rest.to_vec(), index: path.index })
        }
        [] => Ok(false),
    }
}

/// `power > 2 kW` as (`power`, `> 2 kW`): a property path before the first operator
/// character and the comparison after it; `None` for a text without an operator or
/// whose first part is no path (`=A1`, `motor 2`).
pub fn split_comparison(text: &str) -> Option<(&str, &str)> {
    let at = text.find(['=', '<', '>', '!', '~'])?;
    let name = text[..at].trim();
    Path::parse(name).ok()?;
    Some((name, &text[at..]))
}

/// `> 5 kW`, `= true`, `<= 2024-06-01`, `~ motor`: an operator (none means `=`) and an
/// operand, read in the type of the value it is compared with. A quantity operand
/// without a unit is in the SI base unit of the group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    op: Op,
    operand: String,
}

impl Comparison {
    pub fn parse(text: &str) -> Result<Comparison, String> {
        let text = text.trim();
        const OPS: [(&str, Op); 9] = [
            ("==", Op::Eq),
            ("!=", Op::Ne),
            ("<>", Op::Ne),
            ("<=", Op::Le),
            (">=", Op::Ge),
            ("=", Op::Eq),
            ("<", Op::Lt),
            (">", Op::Gt),
            ("~", Op::Contains),
        ];
        let (op, rest) = OPS.iter().find_map(|(s, op)| text.strip_prefix(s).map(|r| (*op, r))).unwrap_or((Op::Eq, text));
        let operand = rest.trim();
        if operand.is_empty() {
            return Err(tr_fmt!("Not a comparison: {}", text));
        }
        Ok(Comparison { op, operand: operand.into() })
    }

    /// Whether the operand reads in the unit group of a definition (`1 m` does not for a
    /// power); only quantities have a unit to refuse.
    pub fn fits(&self, d: &PropDef) -> Result<(), String> {
        if let (DataType::Quantity, Some(group)) = (d.ty, d.unit_group()) {
            if self.op != Op::Contains {
                crate::units::parse(&self.operand, group).map_err(|_| tr_fmt!("Cannot compare {} with {}", d.title(), self.operand))?;
            }
        }
        Ok(())
    }

    /// Whether the value satisfies it; no value never does. An operand that does not fit the value's type or unit group is an error.
    pub fn matches(&self, value: &PropValue, unit: Option<NumberUnit>) -> Result<bool, String> {
        use std::cmp::Ordering;
        let bad = || tr_fmt!("Cannot compare {} with {}", value.to_text(), self.operand);
        let order = |o: Ordering| -> Result<bool, String> {
            Ok(match self.op {
                Op::Eq => o == Ordering::Equal,
                Op::Ne => o != Ordering::Equal,
                Op::Lt => o == Ordering::Less,
                Op::Le => o != Ordering::Greater,
                Op::Gt => o == Ordering::Greater,
                Op::Ge => o != Ordering::Less,
                Op::Contains => return Err(bad()),
            })
        };
        let number = |a: f64, b: f64| order(if (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0) { Ordering::Equal } else { a.total_cmp(&b) });
        match value {
            PropValue::None => Ok(false),
            PropValue::Quantity { si, group } => number(*si, crate::units::parse(&self.operand, *group).map_err(|_| bad())?),
            PropValue::Int(_) | PropValue::Real(_) if self.op != Op::Contains && unit.is_some() => {
                let (group, unit) = unit.unwrap();
                let operand = crate::units::parse_in(&self.operand, group, unit).map_err(|_| bad())?;
                number(unit.to_si(value.number().unwrap_or_default()), operand)
            }
            PropValue::Int(_) | PropValue::Real(_) if self.op != Op::Contains => {
                number(value.number().unwrap_or_default(), self.operand.replace(',', ".").parse().map_err(|_| bad())?)
            }
            PropValue::Bool(b) => {
                let operand = match self.operand.to_lowercase().as_str() {
                    "true" | "yes" | "1" => true,
                    "false" | "no" | "0" => false,
                    _ => return Err(bad()),
                };
                match self.op {
                    Op::Eq => Ok(*b == operand),
                    Op::Ne => Ok(*b != operand),
                    _ => Err(bad()),
                }
            }
            _ => {
                let (text, operand) = (value.to_text().to_lowercase(), self.operand.to_lowercase());
                if self.op == Op::Contains {
                    Ok(text.contains(&operand))
                } else {
                    order(text.cmp(&operand))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
