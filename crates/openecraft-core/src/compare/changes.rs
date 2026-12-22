//! The changes between two states of a project as records by object id (queries.md,
//! "Comparison"): added, removed, changed and moved objects, one record per changed
//! property. Within one history every object with an id pairs by it, devices by the id of
//! their name, so a renamed device is changed, not removed and added. Objects without an
//! id (parts, potentials, connection classes) pair by their name.

use super::{page_name, Section};
use crate::model::{ByDevice, Page, Project};
use crate::revision::{ChangeKind, Detail};
use openecraft_i18n::tr_const;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What happened to an object from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Only in `b`.
    Added,
    /// Only in `a`.
    Removed,
    Changed,
    /// On another page in `b`.
    Moved,
}

impl Kind {
    /// The name in machine readable answers.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Added => "added",
            Kind::Removed => "removed",
            Kind::Changed => "changed",
            Kind::Moved => "moved",
        }
    }
}

/// A change of one object, or of one property of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectChange {
    pub kind: Kind,
    /// Kind of object in English: "Page", "Symbol", "Wire", …, "Device", "Cable", "Settings".
    pub object: &'static str,
    /// The id of the object, the same in `a` and `b`; `None` for an object paired by its name.
    pub id: Option<u64>,
    /// The name of the object in `b` (in `a` when removed).
    pub name: String,
    /// The page the object is on in `b` (in `a` when removed), by id.
    pub page: Option<u64>,
    /// The changed property (English), empty for an added or removed object or a change
    /// whose property is not named.
    pub property: String,
    pub old: String,
    pub new: String,
}

impl ObjectChange {
    fn whole(kind: Kind, object: &'static str, id: Option<u64>, name: String, page: Option<u64>) -> ObjectChange {
        ObjectChange { kind, object, id, name, page, property: String::new(), old: String::new(), new: String::new() }
    }
}

/// The changes that turn `a` into `b`: pages and their items, devices, terminal strips, plugs and
/// PLC cards by id, cables, harnesses and enclosures by id, parts, potentials and connection
/// classes by name, and the settings by section.
pub fn changes(a: &Project, b: &Project) -> Vec<ObjectChange> {
    (0..STEPS.len()).flat_map(|i| step(a, b, i)).collect()
}

/// The steps of [`changes`], one kind of object after the other, by what they compare (English,
/// translated where shown): a job runs them one by one and gives the records of each as it goes.
pub const STEPS: [&str; 6] = [
    tr_const!("Pages"),
    tr_const!("Devices"),
    tr_const!("Terminal strips, plugs and PLC cards"),
    tr_const!("Cables, harnesses and enclosures"),
    tr_const!("Parts, potentials and connection classes"),
    tr_const!("Settings"),
];

/// The records of step `i` of [`STEPS`]; none past the last.
pub fn step(a: &Project, b: &Project, i: usize) -> Vec<ObjectChange> {
    let mut out = Vec::new();
    match i {
        0 => pages(a, b, &mut out),
        1 => by_device("Device", a, b, &crate::properties::devices_with_rows(a), &crate::properties::devices_with_rows(b), true, &mut out),
        2 => {
            by_device("Terminal strip", a, b, &a.strips, &b.strips, false, &mut out);
            by_device("Plug", a, b, &a.plugs, &b.plugs, false, &mut out);
            // The station by name, as the list shows it.
            by_device("PLC card", a, b, &a.plc.cards_named(&a.plc_cards), &b.plc.cards_named(&b.plc_cards), false, &mut out);
        }
        3 => {
            listed("Cable", &crate::properties::cables_with_rows(a), &crate::properties::cables_with_rows(b), |c| (Some(c.id), c.tag.clone()), &mut out);
            listed("Harness", &a.harnesses, &b.harnesses, |h| (Some(h.id), h.tag.clone()), &mut out);
            listed("Enclosure", &a.layout.enclosures, &b.layout.enclosures, |e| (Some(e.id), e.name.clone()), &mut out);
        }
        4 => {
            listed("Part", &a.parts, &b.parts, |p| (None, p.number.clone()), &mut out);
            listed("Potential", &a.potentials, &b.potentials, |p| (None, p.name.clone()), &mut out);
            listed("Connection class", &a.connection_classes, &b.connection_classes, |c| (None, c.name.clone()), &mut out);
        }
        5 => {
            for s in Section::ALL {
                if !s.same(a, b) {
                    out.push(ObjectChange { property: s.title().into(), ..ObjectChange::whole(Kind::Changed, "Settings", None, s.title().into(), None) });
                }
            }
        }
        _ => {}
    }
    out
}

/// Kind and id of an item of a page.
type Item = (&'static str, u64);

/// The items of `page` with their labels, as the comparison with a page without any names them.
fn items_of(page: &Page) -> Vec<(Item, String)> {
    let blank = Page::new(page.id, "", "", page.kind);
    let found = crate::revision::compare(std::slice::from_ref(&blank), std::slice::from_ref(page));
    found.into_iter().flat_map(|pc| pc.changes).filter(|c| c.kind == ChangeKind::Added).map(|c| ((c.what, c.id), c.label)).collect()
}

/// The records of a changed item: one per detail, one without a property when none is named.
fn changed_item(object: &'static str, id: u64, name: &str, page: Option<u64>, details: &[Detail], out: &mut Vec<ObjectChange>) {
    let whole = ObjectChange::whole(Kind::Changed, object, Some(id), name.into(), page);
    if details.is_empty() {
        out.push(whole);
        return;
    }
    out.extend(details.iter().map(|d| ObjectChange { property: d.field.into(), old: d.old.clone(), new: d.new.clone(), ..whole.clone() }));
}

/// Pages and their items by id; an item that is on another page in `b` is moved, also from or to a
/// page only one side has, and its changed properties follow.
fn pages(a: &Project, b: &Project, out: &mut Vec<ObjectChange>) {
    let name_in = |prj: &Project, id: u64| prj.pages.iter().find(|p| p.id == id).map(page_name).unwrap_or_default();
    let (pa, pb) = (crate::properties::pages_with_rows(a), crate::properties::pages_with_rows(b));
    let found = crate::revision::compare(&pa, &pb);
    // Where the items that are no longer, or newly, on a page are. Of a page only one side has the
    // comparison names the page alone.
    let (mut gone, mut come) = (BTreeMap::new(), BTreeMap::new());
    for pc in &found {
        for c in &pc.changes {
            match (c.kind, c.what) {
                (ChangeKind::Removed, "Page") => gone.extend(pa.iter().filter(|p| p.id == c.id).flat_map(items_of).map(|(item, _)| (item, c.id))),
                (ChangeKind::Added, "Page") => come.extend(pb.iter().filter(|p| p.id == c.id).flat_map(items_of).map(|(item, label)| (item, (c.id, label)))),
                (ChangeKind::Removed, what) => {
                    gone.insert((what, c.id), pc.page_id);
                }
                (ChangeKind::Added, what) => {
                    come.insert((what, c.id), (pc.page_id, c.label.clone()));
                }
                (ChangeKind::Modified, _) => {}
            }
        }
    }
    let is_moved = |item: &Item| gone.contains_key(item) && come.contains_key(item);
    for pc in found {
        for c in pc.changes {
            let name = if c.what == "Page" { Some(name_in(b, pc.page_id)).filter(|n| !n.is_empty()).unwrap_or_else(|| name_in(a, pc.page_id)) } else { c.label };
            let page = (c.what != "Page").then_some(pc.page_id);
            match c.kind {
                ChangeKind::Modified => changed_item(c.what, c.id, &name, page, &c.details, out),
                _ if is_moved(&(c.what, c.id)) => {}
                ChangeKind::Added => out.push(ObjectChange::whole(Kind::Added, c.what, Some(c.id), name, page)),
                ChangeKind::Removed => out.push(ObjectChange::whole(Kind::Removed, c.what, Some(c.id), name, page)),
            }
        }
    }
    let mut moved: BTreeMap<(u64, u64), Vec<(Item, &str)>> = BTreeMap::new();
    for (item, from) in &gone {
        if let Some((to, label)) = come.get(item) {
            moved.entry((*from, *to)).or_default().push((*item, label.as_str()));
        }
    }
    for ((from, to), items) in moved {
        // The two pages compared as one: the properties of the items that went from one to the other.
        let mut details: BTreeMap<Item, Vec<Detail>> = BTreeMap::new();
        if let (Some(old), Some(new)) = (pa.iter().find(|p| p.id == from), pb.iter().find(|p| p.id == to)) {
            let mut old = old.clone();
            old.id = to;
            let both = crate::revision::compare(std::slice::from_ref(&old), std::slice::from_ref(new));
            details.extend(both.into_iter().flat_map(|pc| pc.changes).filter(|c| c.kind == ChangeKind::Modified).map(|c| ((c.what, c.id), c.details)));
        }
        let (old_page, new_page) = (name_in(a, from), name_in(b, to));
        for ((object, id), label) in items {
            let whole = ObjectChange::whole(Kind::Moved, object, Some(id), label.into(), Some(to));
            out.push(ObjectChange { property: "Page".into(), old: old_page.clone(), new: new_page.clone(), ..whole });
            if let Some(details) = details.get(&(object, id)) {
                changed_item(object, id, label, Some(to), details, out);
            }
        }
    }
}

/// The fields of a record that differ, by their names in the file; a record that is no JSON
/// object compares whole.
fn fields<T: Serialize>(old: &T, new: &T) -> Vec<(String, String, String)> {
    let (o, n) = (serde_json::to_value(old).unwrap_or(Value::Null), serde_json::to_value(new).unwrap_or(Value::Null));
    let text = |v: Option<&Value>| match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    };
    match (&o, &n) {
        (Value::Object(om), Value::Object(nm)) => {
            let keys: std::collections::BTreeSet<&String> = om.keys().chain(nm.keys()).filter(|k| *k != "id").collect();
            keys.into_iter().filter(|k| om.get(*k) != nm.get(*k)).map(|k| (k.clone(), text(om.get(k)), text(nm.get(k)))).collect()
        }
        _ if o != n => vec![(String::new(), text(Some(&o)), text(Some(&n)))],
        _ => Vec::new(),
    }
}

fn changed<T: Serialize>(object: &'static str, id: Option<u64>, name: &str, old: &T, new: &T, out: &mut Vec<ObjectChange>) {
    for (property, o, n) in fields(old, new) {
        out.push(ObjectChange { kind: Kind::Changed, object, id, name: name.into(), page: None, property, old: o, new: n });
    }
}

/// The key of a row: its id, or its name where it has none.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Id(u64),
    Name(String),
}

fn key(id: Option<u64>, name: &str) -> Key {
    id.map_or_else(|| Key::Name(name.into()), Key::Id)
}

/// Rows of a table by device, paired by the id of the device's name (the tag where it has none);
/// a renamed device is a changed tag. With `placed`, the devices without a row (only placed
/// symbols) are objects too, with an empty row.
fn by_device<T: Serialize + Default>(object: &'static str, a: &Project, b: &Project, ra: &ByDevice<T>, rb: &ByDevice<T>, placed: bool, out: &mut Vec<ObjectChange>) {
    let rows = |prj: &Project, rows: &ByDevice<T>| -> BTreeMap<Key, (Option<u64>, String)> {
        let tags: BTreeSet<&str> = rows.keys().map(String::as_str).chain(placed.then(|| prj.device_tags()).into_iter().flatten()).collect();
        tags.into_iter().map(|t| {
            let i = prj.device_id(t);
            (key(i, t), (i, t.to_string()))
        }).collect()
    };
    let (ka, kb) = (rows(a, ra), rows(b, rb));
    let empty = T::default();
    for (k, (i, tag)) in &kb {
        match ka.get(k) {
            None => out.push(ObjectChange::whole(Kind::Added, object, *i, tag.clone(), None)),
            Some((_, old)) => {
                if old != tag {
                    out.push(ObjectChange { property: "Device tag".into(), old: old.clone(), new: tag.clone(), ..ObjectChange::whole(Kind::Changed, object, *i, tag.clone(), None) });
                }
                changed(object, *i, tag, ra.get(old.as_str()).unwrap_or(&empty), rb.get(tag.as_str()).unwrap_or(&empty), out);
            }
        }
    }
    for (k, (i, tag)) in &ka {
        if !kb.contains_key(k) {
            out.push(ObjectChange::whole(Kind::Removed, object, *i, tag.clone(), None));
        }
    }
}

/// Rows of a list, paired by id or, without one, by name (a hash join: linear in the rows).
fn listed<T: Serialize + PartialEq>(object: &'static str, a: &[T], b: &[T], id: impl Fn(&T) -> (Option<u64>, String), out: &mut Vec<ObjectChange>) {
    let rows = |list: &[T]| -> BTreeMap<Key, (Option<u64>, String, usize)> {
        list.iter().enumerate().map(|(at, x)| {
            let (id, name) = id(x);
            (key(id, &name), (id, name, at))
        }).collect()
    };
    let (ka, kb) = (rows(a), rows(b));
    for (k, (i, name, at)) in &kb {
        match ka.get(k) {
            None => out.push(ObjectChange::whole(Kind::Added, object, *i, name.clone(), None)),
            Some((_, _, old)) if a[*old] != b[*at] => changed(object, *i, name, &a[*old], &b[*at], out),
            Some(_) => {}
        }
    }
    for (k, (i, name, _)) in &ka {
        if !kb.contains_key(k) {
            out.push(ObjectChange::whole(Kind::Removed, object, *i, name.clone(), None));
        }
    }
}

#[cfg(test)]
mod tests;
