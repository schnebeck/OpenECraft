//! The tables of the project that hold data by device (roadmap 2.2b PR 2, `docs/architecture.md`):
//! [`ByDevice<T>`] for `Project::{devices, strips, plugs, plc_cards}`.
//!
//! A row is kept under the hidden id of its device ([`crate::objectid`]), so a rename moves
//! the tag and nothing else ([`ByDevice::rename`]). The references of the project still hold
//! the tag as text, so the table answers calls by tag, as a `BTreeMap<String, T>` did, and
//! walks its rows in the order of the tags: reports and exports keep their order. The tag
//! index is the text of the name of each id; the store form and the exchange form write the
//! same map by tag as before, so no file changes.
//!
//! A row put in by its tag alone (the callers know no id) gets a pending id of its own until
//! [`crate::Project::sync_device_ids`] gives it the id the project has for the tag
//! ([`ByDevice::set_id`]). Ids take no part in `==`: two tables are equal when they hold the
//! same values under the same tags; that the ids are the project's is the check of
//! [`ByDevice::ids_agree`] (`verify`).

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;
use std::ops::Index;

/// The first pending id: above every client number a project hands out.
const PENDING: u64 = 1 << 63;

/// Whether `id` is one a table made for a row without an id.
pub fn is_pending(id: u64) -> bool {
    id & PENDING != 0
}

/// Rows by the id of their device, with the calls and the order of the tags.
#[derive(Clone, Debug)]
pub struct ByDevice<T> {
    rows: HashMap<u64, T>,
    tags: BTreeMap<String, u64>,
    pending: u64,
}

impl<T> Default for ByDevice<T> {
    fn default() -> Self {
        ByDevice { rows: HashMap::new(), tags: BTreeMap::new(), pending: 0 }
    }
}

impl<T: PartialEq> PartialEq for ByDevice<T> {
    fn eq(&self, other: &Self) -> bool {
        self.tags.len() == other.tags.len() && self.iter().zip(other.iter()).all(|(a, b)| a.0 == b.0 && a.1 == b.1)
    }
}

impl<T: Eq> Eq for ByDevice<T> {}

impl<T> ByDevice<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.tags.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    pub fn clear(&mut self) {
        self.rows.clear();
        self.tags.clear();
    }

    fn fresh(&mut self) -> u64 {
        self.pending += 1;
        PENDING | self.pending
    }

    pub fn get<Q: ?Sized + Ord>(&self, tag: &Q) -> Option<&T>
    where
        String: Borrow<Q>,
    {
        self.tags.get(tag).and_then(|id| self.rows.get(id))
    }

    pub fn get_mut<Q: ?Sized + Ord>(&mut self, tag: &Q) -> Option<&mut T>
    where
        String: Borrow<Q>,
    {
        let id = self.tags.get(tag)?;
        self.rows.get_mut(id)
    }

    pub fn get_key_value<Q: ?Sized + Ord>(&self, tag: &Q) -> Option<(&String, &T)>
    where
        String: Borrow<Q>,
    {
        let (tag, id) = self.tags.get_key_value(tag)?;
        Some((tag, self.rows.get(id)?))
    }

    pub fn contains_key<Q: ?Sized + Ord>(&self, tag: &Q) -> bool
    where
        String: Borrow<Q>,
    {
        self.tags.contains_key(tag)
    }

    /// The id the row of `tag` is kept under.
    pub fn id_of<Q: ?Sized + Ord>(&self, tag: &Q) -> Option<u64>
    where
        String: Borrow<Q>,
    {
        self.tags.get(tag).copied()
    }

    /// The tag of the row kept under `id`.
    pub fn tag_of(&self, id: u64) -> Option<&String> {
        self.tags.iter().find(|(_, i)| **i == id).map(|(t, _)| t)
    }

    /// Puts a row under `tag`; the row of that tag, if there was one, is returned.
    pub fn insert(&mut self, tag: String, row: T) -> Option<T> {
        if let Some(id) = self.tags.get(&tag) {
            return self.rows.insert(*id, row);
        }
        let id = self.fresh();
        self.tags.insert(tag, id);
        self.rows.insert(id, row);
        None
    }

    /// Puts a row under `tag` and `id`. A row the tag had before goes, and so does the row of
    /// another tag that holds `id`: an id names one device.
    pub fn insert_with_id(&mut self, tag: String, id: u64, row: T) -> Option<T> {
        let old = self.remove(&tag);
        if self.rows.contains_key(&id) {
            if let Some(other) = self.tag_of(id).cloned() {
                self.remove(&other);
            }
        }
        self.tags.insert(tag, id);
        self.rows.insert(id, row);
        old
    }

    pub fn remove<Q: ?Sized + Ord>(&mut self, tag: &Q) -> Option<T>
    where
        String: Borrow<Q>,
    {
        let id = self.tags.remove(tag)?;
        self.rows.remove(&id)
    }

    /// Takes the row of `tag` out with its id.
    pub fn remove_with_id(&mut self, tag: &str) -> Option<(u64, T)> {
        let id = self.tags.remove(tag)?;
        Some((id, self.rows.remove(&id)?))
    }

    /// Moves the row of the tag `from` to the tag `to`, keeping its id. Refused (`false`) when
    /// `from` has no row or `to` has one, unless both are the same.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        if from == to {
            return self.tags.contains_key(from);
        }
        if self.tags.contains_key(to) {
            return false;
        }
        match self.tags.remove(from) {
            Some(id) => {
                self.tags.insert(to.to_string(), id);
                true
            }
            None => false,
        }
    }

    /// Moves the rows read under the key of the id of their device (`~17`, read as `?17`:
    /// [`super::device_ref::read_key`]) to the tag `tag_of` gives the id; a row of an id without
    /// one keeps its `?17`.
    pub fn resolve_keys<'a>(&mut self, tag_of: impl Fn(u64) -> Option<&'a str>) {
        let waiting: Vec<(String, u64)> = self.tags.keys().filter_map(|t| Some((t.clone(), t.strip_prefix('?')?.parse().ok()?))).collect();
        for (text, id) in waiting {
            if let Some(tag) = tag_of(id) {
                self.rename(&text, tag);
            }
        }
    }

    /// Keeps every row under a pending id, in the order of the tags: the table as reading
    /// it gives it.
    pub fn forget_ids(&mut self) {
        let mut rows = std::mem::take(&mut self.rows);
        self.pending = 0;
        for id in self.tags.values_mut() {
            self.pending += 1;
            let pending = PENDING | self.pending;
            if let Some(row) = rows.remove(id) {
                self.rows.insert(pending, row);
            }
            *id = pending;
        }
    }

    /// Keeps the row of `tag` under `id` (a pending id becomes the id of the device).
    pub fn set_id(&mut self, tag: &str, id: u64) {
        let Some(old) = self.tags.get(tag).copied() else { return };
        if old == id {
            return;
        }
        // The id is taken by the row of another tag: that row goes to a pending id.
        if self.rows.contains_key(&id) {
            if let Some(other) = self.tag_of(id).cloned() {
                let spare = self.fresh();
                if let Some(row) = self.rows.remove(&id) {
                    self.rows.insert(spare, row);
                }
                self.tags.insert(other, spare);
            }
        }
        if let Some(row) = self.rows.remove(&old) {
            self.rows.insert(id, row);
        }
        self.tags.insert(tag.to_string(), id);
    }

    /// Whether every row is kept under the id `id_of` gives its tag (`None`: no id yet).
    pub fn ids_agree(&self, id_of: impl Fn(&str) -> Option<u64>) -> bool {
        self.tags.iter().all(|(tag, id)| id_of(tag).is_none_or(|x| x == *id))
    }

    pub fn keys(&self) -> std::collections::btree_map::Keys<'_, String, u64> {
        self.tags.keys()
    }

    /// The rows in the order of their tags.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { tags: self.tags.iter(), rows: &self.rows }
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &T> + ExactSizeIterator {
        self.iter().map(|(_, row)| row)
    }

    /// The rows in the order of their tags, to change.
    pub fn iter_mut(&mut self) -> std::vec::IntoIter<(&String, &mut T)> {
        let mut rows: HashMap<u64, &mut T> = self.rows.iter_mut().map(|(id, row)| (*id, row)).collect();
        let sorted: Vec<(&String, &mut T)> = self.tags.iter().filter_map(|(tag, id)| rows.remove(id).map(|row| (tag, row))).collect();
        sorted.into_iter()
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.iter_mut().map(|(_, row)| row)
    }

    /// Keeps the rows `keep` says yes to, called in the order of the tags.
    pub fn retain(&mut self, mut keep: impl FnMut(&String, &mut T) -> bool) {
        let gone: Vec<String> = self.iter_mut().filter_map(|(tag, row)| (!keep(tag, row)).then(|| tag.clone())).collect();
        for tag in gone {
            self.remove(&tag);
        }
    }

    pub fn entry(&mut self, tag: String) -> Entry<'_, T> {
        match self.tags.get(&tag) {
            Some(id) => Entry::Occupied(OccupiedEntry { id: *id, tag, table: self }),
            None => Entry::Vacant(VacantEntry { tag, table: self }),
        }
    }
}

/// The rows in the order of their tags.
pub struct Iter<'a, T> {
    tags: std::collections::btree_map::Iter<'a, String, u64>,
    rows: &'a HashMap<u64, T>,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = (&'a String, &'a T);

    fn next(&mut self) -> Option<Self::Item> {
        let (tag, id) = self.tags.next()?;
        Some((tag, &self.rows[id]))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.tags.size_hint()
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let (tag, id) = self.tags.next_back()?;
        Some((tag, &self.rows[id]))
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}

impl<'a, T> IntoIterator for &'a ByDevice<T> {
    type Item = (&'a String, &'a T);
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut ByDevice<T> {
    type Item = (&'a String, &'a mut T);
    type IntoIter = std::vec::IntoIter<(&'a String, &'a mut T)>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T> IntoIterator for ByDevice<T> {
    type Item = (String, T);
    type IntoIter = std::vec::IntoIter<(String, T)>;

    fn into_iter(mut self) -> Self::IntoIter {
        let rows = &mut self.rows;
        let all: Vec<(String, T)> = std::mem::take(&mut self.tags).into_iter().filter_map(|(tag, id)| rows.remove(&id).map(|row| (tag, row))).collect();
        all.into_iter()
    }
}

impl<T> FromIterator<(String, T)> for ByDevice<T> {
    fn from_iter<I: IntoIterator<Item = (String, T)>>(rows: I) -> Self {
        let mut table = ByDevice::new();
        table.extend(rows);
        table
    }
}

impl<T> Extend<(String, T)> for ByDevice<T> {
    fn extend<I: IntoIterator<Item = (String, T)>>(&mut self, rows: I) {
        for (tag, row) in rows {
            self.insert(tag, row);
        }
    }
}

impl<T, Q: ?Sized + Ord> Index<&Q> for ByDevice<T>
where
    String: Borrow<Q>,
{
    type Output = T;

    fn index(&self, tag: &Q) -> &T {
        self.get(tag).expect("no row for this device tag")
    }
}

/// A place of a table, as `BTreeMap::entry` gives it.
pub enum Entry<'a, T> {
    Occupied(OccupiedEntry<'a, T>),
    Vacant(VacantEntry<'a, T>),
}

pub struct OccupiedEntry<'a, T> {
    id: u64,
    tag: String,
    table: &'a mut ByDevice<T>,
}

pub struct VacantEntry<'a, T> {
    tag: String,
    table: &'a mut ByDevice<T>,
}

impl<'a, T> OccupiedEntry<'a, T> {
    pub fn key(&self) -> &String {
        &self.tag
    }

    pub fn get(&self) -> &T {
        &self.table.rows[&self.id]
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.table.rows.get_mut(&self.id).expect("row of an occupied entry")
    }

    pub fn into_mut(self) -> &'a mut T {
        self.table.rows.get_mut(&self.id).expect("row of an occupied entry")
    }

    pub fn insert(&mut self, row: T) -> T {
        std::mem::replace(self.get_mut(), row)
    }

    pub fn remove(self) -> T {
        self.table.remove(&self.tag).expect("row of an occupied entry")
    }
}

impl<'a, T> VacantEntry<'a, T> {
    pub fn key(&self) -> &String {
        &self.tag
    }

    pub fn insert(self, row: T) -> &'a mut T {
        let id = self.table.fresh();
        self.table.tags.insert(self.tag, id);
        self.table.rows.entry(id).or_insert(row)
    }
}

impl<'a, T> Entry<'a, T> {
    pub fn or_insert(self, row: T) -> &'a mut T {
        self.or_insert_with(|| row)
    }

    pub fn or_insert_with(self, make: impl FnOnce() -> T) -> &'a mut T {
        match self {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(make()),
        }
    }

    pub fn or_default(self) -> &'a mut T
    where
        T: Default,
    {
        self.or_insert_with(T::default)
    }

    pub fn and_modify(self, change: impl FnOnce(&mut T)) -> Self {
        match self {
            Entry::Occupied(mut e) => {
                change(e.get_mut());
                Entry::Occupied(e)
            }
            vacant => vacant,
        }
    }
}

impl<T: Serialize> Serialize for ByDevice<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.len()))?;
        for (tag, row) in self.iter() {
            map.serialize_entry(tag, row)?;
        }
        map.end()
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for ByDevice<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Rows<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Rows<T> {
            type Value = ByDevice<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("rows by device tag")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut table = ByDevice::new();
                while let Some((tag, row)) = map.next_entry::<String, T>()? {
                    table.insert(super::device_ref::read_key(tag), row);
                }
                Ok(table)
            }
        }

        d.deserialize_map(Rows(PhantomData))
    }
}

#[cfg(test)]
mod tests;
