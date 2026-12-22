//! Block properties as queries (roadmap 2.7 PR 7, `docs/architecture/queries.md`): the value of
//! a block property is the query `block_value(object, key)`, and every [`Dep`] its format read is
//! the query `block_read(dep)` under it. After an edit ([`BlockValues::sync`]) each dependency
//! asked for again is looked at once; one whose value is unchanged stops there (early cut-off),
//! so only the block properties whose dependencies changed are computed again. A change of the
//! definitions, the replacement tables or the language computes them all again.
//!
//! A value is the one `properties::get` gives: the evaluation is the same, only kept between
//! edits. A block property read by another one is evaluated inside it as before (same step
//! budget, nesting limits and cycle messages); its dependencies are those of the reader too.

use super::Dep;
use crate::model::properties::Library;
use crate::model::Project;
use crate::properties::{self, Object};
use crate::schema::path;
use openecraft_query::{Db, Durability, Error, Fnv, Query, StableKey};
use std::cell::{Cell, RefCell};

/// A block property of an object: the argument of `block_value`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct At(Object, String);

impl StableKey for At {
    fn feed(&self, h: &mut Fnv) {
        format!("{:?}", self.0).feed(h);
        self.1.feed(h);
    }
}

impl StableKey for Dep {
    fn feed(&self, h: &mut Fnv) {
        format!("{self:?}").feed(h);
    }
}

const BLOCK_VALUE: Query<At, String> = Query { name: "block_value", run: block_value };
const BLOCK_READ: Query<Dep, u64> = Query { name: "block_read", run: block_read };

thread_local! {
    /// The project of the running `BlockValues::get`.
    static CONTEXT: Cell<Option<*const Project>> = const { Cell::new(None) };
    /// The dependencies the evaluations note while `block_value` runs.
    static NOTED: RefCell<Option<Vec<Dep>>> = const { RefCell::new(None) };
}

/// Notes dependencies of the value being computed by `block_value`; nothing outside it.
pub(crate) fn note(deps: &[Dep]) {
    NOTED.with(|n| {
        if let Ok(mut n) = n.try_borrow_mut() {
            if let Some(noted) = n.as_mut() {
                noted.extend(deps.iter().cloned());
            }
        }
    });
}

fn project() -> &'static Project {
    let prj = CONTEXT.with(Cell::get).expect("a block query runs inside BlockValues::get");
    // SAFETY: `BlockValues::get` sets the context from a reference that outlives the call and
    // clears it before returning; the queries run only inside that call, on its thread.
    unsafe { &*prj }
}

fn block_value(db: &Db, at: At) -> Result<String, Error> {
    db.input::<_, u64>("block_definitions", &())?;
    let prj = project();
    let outer = NOTED.with(|n| n.replace(Some(Vec::new())));
    let text = properties::get(prj, &at.0, &at.1);
    let noted = NOTED.with(|n| n.replace(outer)).unwrap_or_default();
    if noted.is_empty() {
        // Not computed by a format (`BlockValues::get` asks only for those): looked at after every edit.
        db.input::<_, u64>("block_edit", &())?;
    }
    let mut seen: Vec<&Dep> = Vec::new();
    for dep in &noted {
        if !seen.contains(&dep) {
            seen.push(dep);
            db.get(&BLOCK_READ, dep.clone())?;
        }
    }
    Ok(text)
}

fn block_read(db: &Db, dep: Dep) -> Result<u64, Error> {
    db.input::<_, u64>("block_edit", &())?;
    let prj = project();
    // A value looked at here is no dependency of the block property being computed.
    let outer = NOTED.with(|n| n.replace(None));
    let found = fingerprint(prj, &dep);
    NOTED.with(|n| n.replace(outer));
    Ok(found)
}

/// What a dependency is now, as a hash.
fn fingerprint(prj: &Project, dep: &Dep) -> u64 {
    let text = match dep {
        Dep::Value(obj, key) => properties::get(prj, obj, key),
        // What `Reader::value_of` reads: whether there is an own value, and then the value `get` gives
        // (for a definition `get` does not compute by its format, such as a part's, not that own value).
        Dep::Own(obj, key) => match properties::def(prj, key) {
            Some(d) => match properties::block_own(prj, obj, d, key) {
                Some(own) => format!("own {own:?} {:?}", properties::get(prj, obj, key)),
                None => "none".to_string(),
            },
            None => properties::get(prj, obj, key),
        },
        Dep::Element(node, name) => format!("{:?}", path::element_value(prj, node, name)),
        Dep::Hop(node, name) => match path::hop(prj, node, name) {
            Some(h) => format!("{} {:?}", h.set, h.nodes.iter().map(|n| (n, n.object(prj))).collect::<Vec<_>>()),
            None => String::new(),
        },
        Dep::Classes(obj) => format!("{} {:?}", obj.exists(prj), obj.classes(prj)),
        Dep::Label(node) => format!("{:?}", super::label(prj, node)),
    };
    let mut h = Fnv::new();
    text.feed(&mut h);
    h.finish()
}

/// The values of the block properties of a project, kept between edits (roadmap 2.7 PR 7).
/// [`BlockValues::sync`] after every change of the project, then [`BlockValues::get`].
#[derive(Default)]
pub struct BlockValues {
    db: Db,
    /// The definitions and the language of the last sync.
    definitions: Option<(Library, String)>,
    edits: u64,
}

impl BlockValues {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the project as it is now: what each value read is looked at again when it is asked
    /// for, and everything is computed again when the definitions or the language changed.
    pub fn sync(&mut self, prj: &Project) {
        let lang = openecraft_i18n::lang().code();
        if self.definitions.as_ref().is_none_or(|(lib, l)| *lib != prj.property_db || l != lang) {
            self.definitions = Some((prj.property_db.clone(), lang.to_string()));
            let n = self.db.revision().0;
            self.db.set_input("block_definitions", &(), n, Durability::High);
        }
        self.edits += 1;
        self.db.set_input("block_edit", &(), self.edits, Durability::Low);
    }

    /// The value of a property as `properties::get` gives it, from the last computation where
    /// nothing it read changed since. `prj` must be the project of the last [`BlockValues::sync`].
    pub fn get(&mut self, prj: &Project, obj: &Object, key: &str) -> String {
        // A language chosen since the last sync is no edit of the project: sync for it here.
        if self.definitions.as_ref().is_none_or(|(_, l)| l != openecraft_i18n::lang().code()) {
            self.sync(prj);
        }
        if !properties::def(prj, key).is_some_and(|d| !d.format.is_empty()) {
            return properties::get(prj, obj, key);
        }
        struct Clear;
        impl Drop for Clear {
            fn drop(&mut self) {
                CONTEXT.with(|c| c.set(None));
            }
        }
        let outer = CONTEXT.with(|c| c.replace(Some(prj as *const Project)));
        if outer.is_some() {
            // Asked from inside a block query (a format that asks again): no cache there.
            CONTEXT.with(|c| c.set(outer));
            return properties::get(prj, obj, key);
        }
        let _clear = Clear;
        match self.db.get(&BLOCK_VALUE, At(obj.clone(), key.to_string())) {
            Ok(text) => (*text).clone(),
            Err(_) => properties::get(prj, obj, key),
        }
    }

    /// How often a block property was computed since this was made.
    pub fn computed(&self) -> usize {
        self.db.recomputed(BLOCK_VALUE.name)
    }

    /// How often a dependency was looked at since this was made.
    pub fn looked_at(&self) -> usize {
        self.db.recomputed(BLOCK_READ.name)
    }
}

/// How a front end reads the values of a project: through the values a session keeps
/// ([`Reader::kept`]), or computed on every read where there is none ([`Reader::plain`]).
/// Both give what `properties::get` gives.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub prj: &'a Project,
    values: Option<&'a RefCell<BlockValues>>,
}

impl<'a> Reader<'a> {
    /// Every value computed when it is read.
    pub fn plain(prj: &'a Project) -> Self {
        Reader { prj, values: None }
    }

    /// Values from `values`, which must be synced with `prj` ([`BlockValues::sync`]).
    pub fn kept(prj: &'a Project, values: &'a RefCell<BlockValues>) -> Self {
        Reader { prj, values: Some(values) }
    }

    /// The value of a property, as `properties::get` gives it.
    pub fn get(&self, obj: &Object, key: &str) -> String {
        match self.values.and_then(|v| v.try_borrow_mut().ok()) {
            Some(mut values) => values.get(self.prj, obj, key),
            None => properties::get(self.prj, obj, key),
        }
    }

    /// The value as shown, as `properties::display` gives it.
    pub fn display(&self, obj: &Object, key: &str) -> String {
        let v = self.get(obj, key);
        properties::def(self.prj, key).map(|d| d.format(&v)).unwrap_or(v)
    }
}

#[cfg(test)]
mod tests;
