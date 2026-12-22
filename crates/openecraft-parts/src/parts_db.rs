//! The parts database of an application: its parts, each read when it is used (plan 3.10,
//! decision 11; #1185). A database opened from the index of a parts folder
//! ([`PartsDb::on_demand`]) holds a summary of every part (the fields its tree and search read)
//! and reads the whole part through its [`Loader`] the first time [`PartsDb::get`] or
//! [`PartsDb::iter`] asks for it. A clone shares what was read. A database of parts in memory
//! ([`PartsDb::new`]) holds them whole.

use crate::{natural_cmp, Part};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};

/// Reads the whole part of a number: from its part file, with the files beside it.
pub type Loader = Arc<dyn Fn(&str) -> Option<Part> + Send + Sync>;

/// The global parts database.
#[derive(Clone)]
pub struct PartsDb {
    /// The parts: whole, or the summary of one not read yet (a number of `unread`).
    parts: Vec<Part>,
    /// The parts known by their summary only, by number: the part once read.
    unread: HashMap<String, Arc<OnceLock<Part>>>,
    loader: Option<Loader>,
}

impl Default for PartsDb {
    fn default() -> Self {
        PartsDb::new(crate::default_catalog())
    }
}

impl std::fmt::Debug for PartsDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartsDb").field("parts", &self.parts).field("unread", &self.unread.len()).finish()
    }
}

/// Equal when they hold the same parts: a part both know by the same summary and not read
/// since (or read once for both) is not read to tell.
impl PartialEq for PartsDb {
    fn eq(&self, other: &Self) -> bool {
        self.parts.len() == other.parts.len() && self.parts.iter().zip(&other.parts).all(|(a, b)| a.number == b.number && (self.shares(a, other) || self.whole(a) == other.whole(b)))
    }
}

/// The parts database as the applications store it: `{ "parts": [ … ] }`, every part whole.
#[derive(Serialize)]
struct Out<'a> {
    parts: Vec<&'a Part>,
}

#[derive(Deserialize)]
#[serde(default)]
struct In {
    parts: Vec<Part>,
}

impl Default for In {
    fn default() -> Self {
        In { parts: crate::default_catalog() }
    }
}

impl Serialize for PartsDb {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Out { parts: self.iter().collect() }.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PartsDb {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        In::deserialize(deserializer).map(|db| PartsDb::new(db.parts))
    }
}

impl From<Vec<Part>> for PartsDb {
    fn from(parts: Vec<Part>) -> Self {
        PartsDb::new(parts)
    }
}

impl PartsDb {
    /// A database of `parts`, held whole.
    pub fn new(parts: Vec<Part>) -> PartsDb {
        PartsDb { parts, unread: HashMap::new(), loader: None }
    }

    /// A database of the parts of `summaries` (number and the fields of the tree and the
    /// search), each read by `loader` when it is used. A number given twice is taken once.
    pub fn on_demand(summaries: Vec<Part>, loader: Loader) -> PartsDb {
        let mut unread = HashMap::with_capacity(summaries.len());
        let parts = summaries.into_iter().filter(|p| unread.insert(p.number.clone(), Arc::new(OnceLock::new())).is_none()).collect();
        PartsDb { parts, unread, loader: Some(loader) }
    }

    /// The database as the applications store it between sessions.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The database of [`PartsDb::to_json`]; none for something else.
    pub fn from_json(text: &str) -> Option<PartsDb> {
        serde_json::from_str(text).ok()
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The part of `part`, a summary of this database ([`PartsDb::summaries`]), whole: read now
    /// if it was not.
    pub fn whole<'a>(&'a self, part: &'a Part) -> &'a Part {
        match self.unread.get(&part.number) {
            Some(cell) => cell.get_or_init(|| self.loader.as_ref().and_then(|load| load(&part.number)).unwrap_or_else(|| part.clone())),
            None => part,
        }
    }

    /// The part `number`, read now if it was not.
    pub fn get(&self, number: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.number == number).map(|p| self.whole(p))
    }

    /// Whether the part `number` was read (or never needed to be).
    pub fn is_read(&self, number: &str) -> bool {
        self.unread.get(number).is_none_or(|cell| cell.get().is_some())
    }

    /// The parts whole, each read in turn when it was not.
    pub fn iter(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().map(|p| self.whole(p))
    }

    /// The parts as far as they are known without reading them: whole, or the summary of a part
    /// not read yet, which holds its number and the fields of [`Part::text_fields`], the supplier,
    /// the top group, the accessory flag, whether it is mounted on a wall or the floor, the
    /// revision, the id on the data portal, the parts an accessory fits, the function templates
    /// and the symbol key and PLC channel of each EPLAN representation. Enough for a part tree,
    /// its filter, the search, the update check, finding accessories and the insert center;
    /// anything else reads the part.
    pub fn summaries(&self) -> &[Part] {
        &self.parts
    }

    /// The parts whose summary `keep` takes ([`PartsDb::summaries`]), whole: only they are read.
    pub fn matching<'a>(&'a self, keep: impl Fn(&Part) -> bool + 'a) -> impl Iterator<Item = &'a Part> + 'a {
        self.parts.iter().filter(move |p| keep(p)).map(|p| self.whole(p))
    }

    /// The numbers of the parts.
    pub fn numbers(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|p| p.number.as_str())
    }

    /// The parts whole, to change: every part not read yet is read.
    pub fn parts_mut(&mut self) -> &mut Vec<Part> {
        for part in &mut self.parts {
            if let Some(cell) = self.unread.remove(&part.number) {
                let loaded = cell.get_or_init(|| self.loader.as_ref().and_then(|load| load(&part.number)).unwrap_or_else(|| part.clone()));
                *part = loaded.clone();
            }
        }
        &mut self.parts
    }

    /// The part `number` to change, read now if it was not.
    pub fn get_mut(&mut self, number: &str) -> Option<&mut Part> {
        let at = self.parts.iter().position(|p| p.number == number)?;
        if let Some(cell) = self.unread.remove(number) {
            let part = &mut self.parts[at];
            let loaded = cell.get_or_init(|| self.loader.as_ref().and_then(|load| load(number)).unwrap_or_else(|| part.clone()));
            *part = loaded.clone();
        }
        Some(&mut self.parts[at])
    }

    /// The parts whole.
    pub fn to_vec(&self) -> Vec<Part> {
        self.iter().cloned().collect()
    }

    /// The parts whole.
    pub fn into_parts(mut self) -> Vec<Part> {
        std::mem::take(self.parts_mut())
    }

    /// Adds a part as the last one, read: it replaces nothing (see [`PartsDb::upsert`]).
    pub fn push(&mut self, part: Part) {
        self.unread.remove(&part.number);
        self.parts.push(part);
    }

    /// Inserts or replaces a part (by part number); its variants follow it ([`PartsDb::follow`]).
    pub fn upsert(&mut self, part: Part) {
        let old = self.has_variants(&part.number).then(|| self.get(&part.number).cloned()).flatten();
        self.unread.remove(&part.number);
        if let Some(old) = &old {
            self.follow(old, &part);
        }
        crate::upsert(&mut self.parts, part);
    }

    /// Whether a whole variant of the part `number` is in the database.
    pub fn has_variants(&self, number: &str) -> bool {
        self.parts.iter().any(|p| p.is_variant() && p.variant_of == number)
    }

    /// The part `old` became `new` (also under another number): its variants take the fields they
    /// had from it ([`crate::variant::follow`]). Not while another part has one of the two
    /// numbers: whose variants they are is then not known.
    pub fn follow(&mut self, old: &Part, new: &Part) {
        self.follow_except(old, new, &Default::default());
    }

    /// [`PartsDb::follow`] without the variants whose numbers are in `given`.
    pub fn follow_except(&mut self, old: &Part, new: &Part, given: &std::collections::HashSet<String>) {
        let renamed = old.number != new.number;
        if renamed && (self.has_variants(&new.number) || self.parts.iter().filter(|p| p.number == old.number || p.number == new.number).count() > 1) {
            return;
        }
        for i in 0..self.parts.len() {
            if self.parts[i].is_variant() && self.parts[i].variant_of == old.number && !given.contains(&self.parts[i].number) {
                let variant = crate::variant::follow(old, new, self.whole(&self.parts[i]), &|_| false);
                self.unread.remove(&variant.number);
                self.parts[i] = variant;
            }
        }
    }

    /// Changes the part `number` by `f`; its variants follow it ([`PartsDb::follow`]). None when it is
    /// not in the database.
    pub fn change<R>(&mut self, number: &str, f: impl FnOnce(&mut Part) -> R) -> Option<R> {
        let old = self.has_variants(number).then(|| self.get(number).cloned()).flatten();
        let part = self.get_mut(number)?;
        let out = f(part);
        if let Some(old) = old {
            let new = part.clone();
            self.follow(&old, &new);
        }
        Some(out)
    }

    /// Makes the part `number` that takes fields from a base of the database a whole variant of it
    /// ([`crate::variant::adopt`]). Whether it was one to make.
    pub fn adopt(&mut self, number: &str) -> bool {
        let find = |n: &str| self.get(n);
        let Some(whole) = self.parts.iter().find(|p| p.number == number).filter(|p| p.inherits()).and_then(|p| crate::variant::adopt(self.whole(p), &find)) else { return false };
        self.unread.remove(number);
        crate::upsert(&mut self.parts, whole);
        true
    }

    /// [`PartsDb::adopt`] for every part.
    pub fn adopt_all(&mut self) {
        let numbers: Vec<String> = self.parts.iter().filter(|p| p.inherits()).map(|p| p.number.clone()).collect();
        for number in numbers {
            self.adopt(&number);
        }
    }

    /// Back to the example catalog a fresh database starts with: every imported or
    /// edited part is dropped. Returns how many parts the database held before.
    pub fn reset(&mut self) -> usize {
        let before = self.parts.len();
        *self = PartsDb::default();
        before
    }

    /// Keeps the parts whose summary `keep` takes (see [`PartsDb::summaries`]).
    pub fn retain(&mut self, mut keep: impl FnMut(&Part) -> bool) {
        let unread = &mut self.unread;
        self.parts.retain(|p| {
            let kept = keep(p);
            if !kept {
                unread.remove(&p.number);
            }
            kept
        });
    }

    /// Removes every part whose number is in `numbers`. Returns how many were removed.
    pub fn remove_parts(&mut self, numbers: &BTreeSet<String>) -> usize {
        let before = self.parts.len();
        self.retain(|p| !numbers.contains(&p.number));
        before - self.parts.len()
    }

    pub fn sort(&mut self) {
        self.parts.sort_by(|a, b| natural_cmp(&a.number, &b.number));
    }

    /// Adds / replaces parts (e.g. downloaded from a parts server). A variant of a replaced part
    /// that is not among `parts` follows it. Returns (added, updated).
    pub fn merge(&mut self, parts: Vec<Part>) -> (usize, usize) {
        let (mut added, mut updated) = (0, 0);
        let bases: std::collections::HashSet<String> = self.parts.iter().filter(|p| p.is_variant()).map(|p| p.variant_of.clone()).collect();
        let given: std::collections::HashSet<String> = if bases.is_empty() { Default::default() } else { parts.iter().map(|p| p.number.clone()).collect() };
        let mut replaced = Vec::new();
        let mut at: HashMap<String, usize> = self.parts.iter().enumerate().map(|(i, p)| (p.number.clone(), i)).collect();
        for part in parts {
            match at.get(&part.number) {
                Some(&i) if self.whole(&self.parts[i]) != &part => {
                    if bases.contains(&part.number) {
                        replaced.push((self.whole(&self.parts[i]).clone(), part.clone()));
                    }
                    self.unread.remove(&part.number);
                    self.parts[i] = part;
                    updated += 1;
                }
                Some(_) => {}
                None => {
                    at.insert(part.number.clone(), self.parts.len());
                    self.push(part);
                    added += 1;
                }
            }
        }
        for (old, new) in replaced {
            self.follow_except(&old, &new, &given);
        }
        self.adopt_all();
        self.sort();
        (added, updated)
    }

    /// Whether `part` is known unread by the same summary in `other`, read once for both.
    fn shares(&self, part: &Part, other: &PartsDb) -> bool {
        self.unread.get(&part.number).zip(other.unread.get(&part.number)).is_some_and(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// The parts that are new or changed since `base` (an earlier clone of this database) and the
    /// numbers of those removed since. A part not read since `base` is not read to tell.
    pub fn changes_since(&self, base: &PartsDb) -> (Vec<Part>, Vec<String>) {
        let before: HashMap<&str, &Part> = base.parts.iter().map(|p| (p.number.as_str(), p)).collect();
        let now: std::collections::HashSet<&str> = self.numbers().collect();
        let changed = self
            .parts
            .iter()
            .filter(|p| !self.shares(p, base) && before.get(p.number.as_str()).is_none_or(|old| base.whole(old) != self.whole(p)))
            .map(|p| self.whole(p).clone())
            .collect();
        let removed = base.numbers().filter(|n| !now.contains(n)).map(String::from).collect();
        (changed, removed)
    }
}

#[cfg(test)]
mod tests;
