//! Block properties (roadmap 2.7): the value of a property whose definition has a format
//! ([`FormatDef`]) is computed by the format language of `format_lang`, reading other
//! properties through the same paths `schema::path` gives the API. This module binds the
//! names of a format to property ids when the definition is saved, evaluates it with a
//! bounded budget, finds cycles and keeps the text right when a property is renamed.
//!
//! A bound name is read by its id, whatever the text says now; a name without a binding is
//! looked up by name. One evaluation, however many block properties read each other, shares
//! one step budget ([`format_lang::DEFAULT_BUDGET`]), nests at most [`MAX_NESTING`] deep and
//! at most [`MAX_TOTAL_DEPTH`] levels of syntax tree in all, which keeps the stack small
//! whatever a project file holds; a cycle gives every property in it an error value. The
//! state of a running evaluation is thread local, so a read through `properties::get` from
//! inside a format sees the same budget and stack.

use crate::format_lang::{self, Dialect, Elem, Expr, FormatError, Options, Program, Resolve, ResolveError, Seg, Step, Value};
use crate::model::forms::ReportRoot;
use crate::model::properties::{Binding, FormatDef, ObjectClass, PropDef, PropId};
use crate::model::{natural_cmp, Project};
use crate::properties::{self, DerivedKind, Object, PropValue};
use crate::schema::path::{self, Located, Node};
use crate::schema::{self, Schema};
use openecraft_i18n::tr_fmt;
use openecraft_query::Fnv;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

pub mod queries;
pub mod tables;

/// How deep block properties may read each other.
pub const MAX_NESTING: usize = 16;

/// The levels of syntax tree all the evaluations that run inside each other may have
/// together (the first one up to `format_lang::MAX_DEPTH`; every one inside it also pays
/// [`LINK_COST`] for the calls between them). One evaluation of a deep tree nearly fills a
/// small stack in a debug build, so the sum is bounded, not each one.
pub const MAX_TOTAL_DEPTH: usize = format_lang::MAX_DEPTH;

/// The levels an evaluation inside another one pays on top of its tree.
const LINK_COST: usize = 2;

/// What a block property shows instead of a value that could not be computed; the message
/// is [`error`].
pub const ERROR_TEXT: &str = "#ERR";

/// A property read while a format was evaluated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The object as `schema::path::reference` writes it.
    pub object: String,
    /// The key with its index.
    pub key: String,
}

/// What the value of a format depends on besides the definitions (roadmap 2.7 PR 7): each is
/// looked at again after an edit, and only the block properties whose dependencies changed are
/// computed again ([`queries::BlockValues`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dep {
    /// The value of a property that is not computed (`properties::get`).
    Value(Object, String),
    /// The value that wins over the format of a block property; what its format reads are
    /// dependencies of their own.
    Own(Object, String),
    /// A property of a place of a set (`path::element_value`).
    Element(Node, String),
    /// Where a relation leads (`path::hop`) and the objects there.
    Hop(Node, String),
    /// The name a set shows of one of its elements.
    Label(Node),
    /// The classes of an object, which decide what its names mean.
    Classes(Object),
}

/// The result of evaluating a format.
#[derive(Clone, Debug, PartialEq)]
pub struct Computed {
    /// The value, or `Value::Error` with a translated message.
    pub value: Value,
    /// The steps taken, those of the block properties it read included.
    pub steps: u64,
    /// What was read, each once, in the order of the reads.
    pub reads: Vec<Read>,
    /// What the value depends on, those of the block properties it read included, each once.
    pub deps: Vec<Dep>,
}

// -------------------------------------------------------------------------- binding

/// A syntax error as a message with its place.
pub fn describe(text: &str, e: &FormatError) -> String {
    let at = text.get(..e.span.start).map_or(0, |t| t.chars().count()) + 1;
    tr_fmt!("{} (at character {})", e.message, at)
}

/// Parses the text of a format; an empty text is no format.
pub fn parse(text: &str) -> Result<Expr, FormatError> {
    format_lang::parse_dialect(text, Dialect::Format)
}

// -------------------------------------------------------------------------- programs

/// How many compiled programs are kept; the cache starts over when it is full.
const CACHE_SIZE: usize = 512;

/// A compiled format with what identifies it.
struct Cached {
    text: String,
    bindings: Vec<Binding>,
    program: Rc<Program>,
}

thread_local! {
    static PROGRAMS: RefCell<HashMap<u64, Cached>> = RefCell::new(HashMap::new());
    static COMPILED: Cell<usize> = const { Cell::new(0) };
}

/// What of a binding identifies a format in the cache: the one place that knows how a
/// binding names its property.
fn feed_binding(h: &mut Fnv, b: &Binding) {
    for n in [b.start as u64, b.end as u64, b.id.0] {
        h.bytes(&n.to_le_bytes());
    }
}

/// The key of the bound text of a format: the hash of its text and its bindings.
pub fn cache_key(text: &str, bindings: &[Binding]) -> u64 {
    let mut h = Fnv::new();
    h.bytes(text.as_bytes());
    for b in bindings {
        feed_binding(&mut h, b);
    }
    h.finish()
}

/// The program of a format text with its bindings: compiled the first time, the same one
/// after that (the key is [`cache_key`]; a hit also compares the text, so that a hash that
/// collides cannot give another format's program). A text that does not parse is no program.
pub fn program(text: &str, bindings: &[Binding]) -> Result<Rc<Program>, FormatError> {
    let key = cache_key(text, bindings);
    if let Some(p) = PROGRAMS.with(|c| c.borrow().get(&key).filter(|e| e.text == text && e.bindings == bindings).map(|e| e.program.clone())) {
        return Ok(p);
    }
    let program = Rc::new(format_lang::compile(&parse(text)?, &Options::default()));
    COMPILED.with(|n| n.set(n.get() + 1));
    PROGRAMS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CACHE_SIZE {
            c.clear();
        }
        c.insert(key, Cached { text: text.to_string(), bindings: bindings.to_vec(), program: program.clone() });
    });
    Ok(program)
}

/// How many programs this thread has compiled (the cache saves the rest).
pub fn compiled() -> usize {
    COMPILED.with(Cell::get)
}

// -------------------------------------------------------------------------- cost

/// The estimated steps above which a format is flagged as expensive by the check
/// `expensive_formats` and the property pane: a fifth of the budget a format has.
pub const EXPENSIVE_STEPS: u64 = format_lang::DEFAULT_BUDGET / 5;

/// The most elements the sets a step of a path names may have, by name: the set hops of
/// `schema::path` (the functions of a device, the connection points of a function or a
/// device, what a connection point is wired to). Every other name leads to one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetSizes {
    pub functions: u64,
    pub connection_points: u64,
    pub target: u64,
    pub device_parts: u64,
}

impl Default for SetSizes {
    /// What a definition alone is estimated with: a device of some functions with a few
    /// connection points each, each wired to a few others.
    fn default() -> SetSizes {
        SetSizes { functions: 8, connection_points: 16, target: 4, device_parts: 4 }
    }
}

/// The most connection points of devices one connected network of wires of a page lands on:
/// what `target` follows through any number of junctions reaches no more of them.
fn most_landed(prj: &Project, pg: &crate::model::Page) -> u64 {
    let mut index: HashMap<(i64, i64), usize> = HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    let mut slot = |key: (i64, i64), parent: &mut Vec<usize>| {
        *index.entry(key).or_insert_with(|| {
            parent.push(parent.len());
            parent.len() - 1
        })
    };
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for w in &pg.wires {
        let (a, b) = (slot(w.a.key(), &mut parent), slot(w.b.key(), &mut parent));
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[ra] = rb;
    }
    let mut landed: HashMap<usize, u64> = HashMap::new();
    for t in &pg.symbols {
        let Some(d) = prj.symbol(&t.sym).filter(|d| t.func(d).has_tag() && !t.tag.is_empty()) else { continue };
        for j in (0..d.pins.len()).filter(|j| !d.pins[*j].internal) {
            if let Some(at) = index.get(&d.pin_world(j, t.pos, t.rot, t.mirror).key()).copied() {
                *landed.entry(root(&mut parent, at)).or_default() += 1;
            }
        }
    }
    landed.into_values().max().unwrap_or(1).max(1)
}

impl SetSizes {
    /// The largest sets of the project: the functions of a device, the connection points of
    /// a function or a device, the wires that meet at one point of a page.
    pub fn of(prj: &Project) -> SetSizes {
        let mut by_device: HashMap<&str, (u64, u64)> = HashMap::new();
        let (mut most_pins, mut most_wires) = (1u64, 1u64);
        for pg in &prj.pages {
            for s in pg.symbols.iter().filter(|s| !s.tag.is_empty()) {
                let pins = prj.symbol(&s.sym).map_or(0, |d| d.pins.iter().filter(|p| !p.internal).count() as u64);
                let e = by_device.entry(&s.tag).or_default();
                (e.0, e.1) = (e.0 + 1, e.1 + pins);
                most_pins = most_pins.max(pins);
            }
            most_wires = most_wires.max(most_landed(prj, pg));
        }
        let functions = by_device.values().map(|e| e.0).max().unwrap_or(1).max(1);
        let device_pins = by_device.values().map(|e| e.1).max().unwrap_or(1).max(most_pins);
        let device_parts = prj.devices.values().map(|d| d.parts.len() as u64).max().unwrap_or(1).max(1);
        SetSizes { functions, connection_points: device_pins, target: most_wires, device_parts }
    }

    /// The most elements the set of a name may have, 1 for a name that is no set.
    fn of_name(&self, name: &str) -> u64 {
        match name {
            "device_functions" => self.functions,
            "connection_points" => self.connection_points,
            "target" => self.target,
            "device_parts" => self.device_parts,
            _ => 1,
        }
    }
}

/// The estimated steps of a compiled format in this project (its longest way through, each
/// set read weighted by the largest the set may be). What the block properties it reads
/// spend is not in it.
pub fn estimate(prj: &Project, program: &Program) -> u64 {
    estimate_sets(program, &SetSizes::of(prj))
}

pub fn estimate_sets(program: &Program, sizes: &SetSizes) -> u64 {
    format_lang::estimate(program, &|name| sizes.of_name(name))
}

/// The estimate for the format of a definition; `None` for a definition without a format or
/// whose text does not parse.
pub fn cost(prj: &Project, d: &PropDef) -> Option<u64> {
    cost_of(d, &SetSizes::of(prj))
}

/// [`cost`] with the sizes of the sets given, for a caller that shows it often and asks
/// [`SetSizes::of`] (a scan of the project) only now and then.
pub fn cost_with(d: &PropDef, sizes: &SetSizes) -> Option<u64> {
    cost_of(d, sizes)
}

fn cost_of(d: &PropDef, sizes: &SetSizes) -> Option<u64> {
    if d.format.is_empty() {
        return None;
    }
    program(&d.format.text, &d.format.bindings).ok().map(|p| estimate_sets(&p, sizes))
}

/// The definitions whose format is estimated above [`EXPENSIVE_STEPS`]: key and estimate.
pub fn expensive(prj: &Project) -> Vec<(String, u64)> {
    expensive_with(&prj.property_db, &SetSizes::of(prj))
}

/// [`expensive`] from the definitions alone, the reads of the declared check: the sets are
/// as large as [`SetSizes::default`] says.
pub fn expensive_in(db: &crate::properties::Library) -> Vec<(String, u64)> {
    expensive_with(db, &SetSizes::default())
}

fn expensive_with(db: &crate::properties::Library, sizes: &SetSizes) -> Vec<(String, u64)> {
    db.properties.iter().filter_map(|d| cost_of(d, sizes).filter(|c| *c > EXPENSIVE_STEPS).map(|c| (d.key.clone(), c))).collect()
}

/// What checking the text of a format found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// Why the format cannot work, translated: a syntax error with its place, a name no
    /// property has.
    pub errors: Vec<String>,
    /// The estimated steps (0 when the text does not parse).
    pub cost: u64,
    /// The properties the names of the format stand for, each once.
    pub reads: Vec<String>,
}

/// Checks the text of a format for a property of this class without evaluating it: it
/// parses, each name is a property of the project (or a constant), and the cost.
pub fn check(prj: &Project, class: ObjectClass, text: &str) -> Checked {
    check_def(prj, &PropDef { class, ..Default::default() }, text)
}

/// [`check`] for the objects of a definition: its class or the kinds it applies to.
pub fn check_def(prj: &Project, d: &PropDef, text: &str) -> Checked {
    check_def_with(prj, d, text, &SetSizes::of(prj))
}

/// [`check_def`] with the sizes of the sets given, for a caller that checks often and asks
/// [`SetSizes::of`] (a scan of the project) only when the project changed.
pub fn check_def_with(prj: &Project, d: &PropDef, text: &str, sizes: &SetSizes) -> Checked {
    check_names(prj, &classes_of(d), None, text, sizes)
}

/// [`check_def`] for a format of a report definition with this root, without the sizes of the sets: at the rows of an
/// analysis the names are those of their kind ([`DerivedKind::names`]) and the paths from the project.
pub fn check_report_format(prj: &Project, root: &ReportRoot, text: &str) -> Checked {
    check_names(prj, &root_classes(root), root.derived(), text, &SetSizes::default())
}

fn check_names(prj: &Project, classes: &[ObjectClass], derived: Option<DerivedKind>, text: &str, sizes: &SetSizes) -> Checked {
    let expr = match parse(text) {
        Ok(e) => e,
        Err(e) => return Checked { errors: vec![describe(text, &e)], cost: 0, reads: Vec::new() },
    };
    let (mut errors, mut reads) = (Vec::new(), Vec::new());
    for (scope, segs) in places(&expr) {
        let names: Vec<String> = segs.iter().map(|s| s.name.clone()).collect();
        // Read at the elements of a set: their properties first, then as everywhere.
        if !scope.is_empty() {
            if is_element_property(scope, &names) {
                continue;
            }
            if let Ok(Some((_, def))) = path::naming(prj, &scope_classes(scope, classes).unwrap_or_default(), &names) {
                if !reads.contains(&def.key) {
                    reads.push(def.key.clone());
                }
                continue;
            }
        }
        if derived.is_some_and(|k| k.property(&names).is_some()) {
            continue;
        }
        // A row of the analysis has no other relation than the project.
        let found = match derived {
            Some(_) if names[0] != "project" => Ok(None),
            _ => path::naming(prj, classes, &names),
        };
        match found {
            Ok(Some((_, def))) => {
                if !reads.contains(&def.key) {
                    reads.push(def.key.clone());
                }
            }
            Ok(None) if matches!(names.as_slice(), [n] if n == "pi" || n == "e") => {}
            // A set, a relation or a property of a connection point: no property of the schema.
            Ok(None) if path::navigates(&names) && (derived.is_none() || names[0] == "project") => {}
            Ok(None) => {
                let m = tr_fmt!("Unknown property {} in the format", names.join("."));
                if !errors.contains(&m) {
                    errors.push(m);
                }
            }
            Err(m) => {
                if !errors.contains(&m) {
                    errors.push(m);
                }
            }
        }
    }
    // A table the format names must exist, at some level: it is checked when the format is saved.
    for table in format_lang::replacement_tables(&expr) {
        if tables::Level::ALL.iter().all(|l| tables::find(&prj.property_db, *l, &table).is_none()) {
            errors.push(tr_fmt!("Unknown replacement table {} in the format", table));
        }
    }
    let cost = estimate_sets(&format_lang::compile(&expr, &Options::default()), sizes);
    Checked { errors, cost, reads }
}

/// The paths of a format with the name of the set whose elements read them (empty for the
/// object of the format). A scope that no relation names is left out: what a name stands
/// for is not known there.
fn places(expr: &Expr) -> Vec<(&str, &[Seg])> {
    let scoped = format_lang::scoped_paths(expr).into_iter().filter(|(scope, _)| path::hop_classes(scope).is_some());
    format_lang::paths(expr).into_iter().map(|s| ("", s)).chain(scoped).collect()
}

/// The classes the names read at the elements of a set are looked up in: those the relation
/// leads to, the classes of the format's object outside any set.
fn scope_classes(scope: &str, own: &[ObjectClass]) -> Option<Vec<ObjectClass>> {
    if scope.is_empty() {
        Some(own.to_vec())
    } else {
        path::hop_classes(scope)
    }
}

/// Whether the names are a property the elements of the set have themselves (`kind` at `connection_points`,
/// `quantity` at `device_parts`), which no definition of the schema stands for.
fn is_element_property(scope: &str, names: &[String]) -> bool {
    matches!(names, [n] if path::is_element_property(scope, n))
}

/// The classes of the objects a definition's value is computed for, with the classes such
/// an object has (a terminal also has the properties of functions and parts).
pub fn classes_of(d: &PropDef) -> Vec<ObjectClass> {
    use ObjectClass::*;
    let own = if d.kinds.is_empty() { vec![d.class] } else { d.kinds.clone() };
    let mut out: Vec<ObjectClass> = Vec::new();
    for c in own {
        let seen: &[ObjectClass] = match c {
            Device => &[Device, Part],
            Function => &[Function, Terminal, PlcPoint, Part],
            Terminal => &[Function, Terminal, Part],
            PlcPoint => &[Function, PlcPoint, Part],
            Part => &[Part],
            Project => &[Project],
            Page => &[Page],
            Cable => &[Cable],
        };
        for s in seen {
            if !out.contains(s) {
                out.push(*s);
            }
        }
    }
    out
}

/// The classes the formats of a report definition with this root read ([`classes_of`]); none for the rows of an
/// analysis, so that a name of theirs is never taken for a property of the project.
pub fn root_classes(root: &ReportRoot) -> Vec<ObjectClass> {
    root.class().map(|class| classes_of(&PropDef { class, ..Default::default() })).unwrap_or_default()
}

/// The format of a definition for a text: the text checked and its names bound to the ids of
/// the properties they stand for. `keep` are the bindings the definition had: those that
/// still stand for a name of the text are kept as they are, only the other names are bound.
/// A name no property has stays unbound: it is looked up by name when the format is
/// evaluated, and gives an error there. Built-in properties are not bound, their ids and
/// names never change.
pub fn bind(prj: &Project, d: &PropDef, text: &str, keep: &[Binding]) -> Result<FormatDef, String> {
    bind_in(prj, &classes_of(d), text, keep)
}

/// [`bind`] for a format read at objects of these classes.
pub(crate) fn bind_in(prj: &Project, classes: &[ObjectClass], text: &str, keep: &[Binding]) -> Result<FormatDef, String> {
    if text.trim().is_empty() {
        return Ok(FormatDef::default());
    }
    let expr = parse(text).map_err(|e| describe(text, &e))?;
    let mut bindings: Vec<Binding> = Vec::new();
    let mut add = |b: Binding| {
        if !bindings.contains(&b) {
            bindings.push(b);
        }
    };
    for (scope, segs) in places(&expr) {
        let last_end = segs[segs.len() - 1].span.end;
        if let Some(b) = keep.iter().find(|b| b.end == last_end && segs.iter().any(|s| s.span.start == b.start)) {
            add(*b);
            continue;
        }
        let names: Vec<String> = segs.iter().map(|s| s.name.clone()).collect();
        if is_element_property(scope, &names) {
            continue;
        }
        let Ok(Some((skipped, target))) = path::naming(prj, &scope_classes(scope, classes).unwrap_or_default(), &names) else { continue };
        if target.id.is_none() || target.id.is_builtin() {
            continue;
        }
        let (first, last): (&Seg, &Seg) = (&segs[skipped], &segs[segs.len() - 1]);
        add(Binding { start: first.span.start, end: last.span.end, id: target.id });
    }
    bindings.sort_by_key(|b| (b.start, b.end));
    Ok(FormatDef { version: format_lang::LANGUAGE_VERSION, text: text.to_string(), bindings })
}

/// Binds the names of every format that no binding covers yet (a property defined after a
/// format that reads it, a merge that dropped a binding).
/// Returns the formats that change, with the index of their definition; the caller stores them.
pub fn rebound(prj: &Project) -> Vec<(usize, FormatDef)> {
    prj.property_db
        .properties
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.format.is_empty())
        .filter_map(|(i, d)| bind(prj, d, &d.format.text, &d.format.bindings).ok().filter(|f| *f != d.format).map(|f| (i, f)))
        .collect()
}

/// Makes the text of every format name the properties its bindings stand for, as they are
/// called now (after a merge gave a property another key): the places whose text no longer
/// names the property get its full key, if the text can say so.
/// Returns the formats that change (also those [`rebound`] gives), with the index of their
/// definition; the caller stores them.
pub fn refreshed(prj: &Project) -> Vec<(usize, FormatDef)> {
    let schema = Schema::of(prj);
    let mut rebinds = rebound(prj);
    let mut out = Vec::new();
    for (i, d) in prj.property_db.properties.iter().enumerate().filter(|(_, d)| !d.format.is_empty()) {
        let bound = rebinds.iter().position(|(j, _)| *j == i).map(|at| rebinds.swap_remove(at).1);
        let mut f = bound.clone().unwrap_or_else(|| d.format.clone());
        let mut ids: Vec<PropId> = f.bindings.iter().map(|b| b.id).collect();
        ids.sort_by_key(|i| i.0);
        ids.dedup();
        let mut changed = bound.is_some();
        for id in ids {
            let Some(key) = schema.by_id(id).map(|x| x.key.clone()) else { continue };
            let (g, n) = rewrite(&f, |b, old| (b.id == id && !names_key(old, &key)).then(|| key.clone()));
            if n > 0 && fits(prj, &classes_of(d), &g, id) {
                f = g;
                changed = true;
            }
        }
        if changed {
            out.push((i, f));
        }
    }
    out
}

/// Whether the text a binding covers still names the property with this key.
fn names_key(text: &str, key: &str) -> bool {
    let text: String = text.split_whitespace().collect();
    let short = schema::short_name(key);
    text == key || text == short || text.ends_with(&format!(".{short}"))
}

/// Whether every place of `f` bound to `id` is a name of the text that means that property
/// where the format reads it: the text parses, the place is a whole path (or the tail of one
/// after its hops), and the names, looked up the way a read finds them, give the id.
fn fits(prj: &Project, classes: &[ObjectClass], f: &FormatDef, id: PropId) -> bool {
    let Ok(expr) = parse(&f.text) else { return false };
    let paths = places(&expr);
    f.bindings.iter().filter(|b| b.id == id).all(|b| {
        paths.iter().any(|(scope, segs)| {
            let Some(classes) = scope_classes(scope, classes) else { return false };
            let Some(k) = segs.iter().position(|s| s.span.start == b.start) else { return false };
            if segs[segs.len() - 1].span.end != b.end {
                return false;
            }
            let names: Vec<String> = segs.iter().map(|s| s.name.clone()).collect();
            matches!(path::naming(prj, &classes, &names), Ok(Some((skipped, def))) if skipped == k && def.id == id)
        })
    })
}

// -------------------------------------------------------------------------- rename

/// The format with the text of the bound places replaced as `edit` says (`None` keeps a
/// place), the other bindings moved with the text; and the number of places replaced.
fn rewrite(f: &FormatDef, mut edit: impl FnMut(&Binding, &str) -> Option<String>) -> (FormatDef, usize) {
    let mut out = String::with_capacity(f.text.len() + 16);
    let mut bindings = Vec::with_capacity(f.bindings.len());
    let mut at = 0;
    let mut changed = 0;
    let mut spans = f.bindings.clone();
    spans.sort_by_key(|b| (b.start, b.end));
    for b in spans {
        let Some(old) = f.text.get(b.start..b.end).filter(|_| b.start >= at) else { continue };
        let new = match edit(&b, old) {
            Some(new) if new != old => {
                changed += 1;
                new
            }
            _ => old.to_string(),
        };
        out.push_str(&f.text[at..b.start]);
        let start = out.len();
        out.push_str(&new);
        bindings.push(Binding { start, end: out.len(), id: b.id });
        at = b.end;
    }
    out.push_str(&f.text[at..]);
    (FormatDef { version: f.version, text: out, bindings }, changed)
}

/// Rewrites the places of a renamed property in the text of a format: only the spans bound
/// to `id` are replaced (in the form the text used: the full key, the short name or a class
/// prefix and the short name, when `short` allows it; else the full key), so comments and
/// layout stay and the other bindings move with the text. Returns the format and the number
/// of places changed.
pub fn rename_in(f: &FormatDef, id: PropId, old_key: &str, new_key: &str, short: bool) -> (FormatDef, usize) {
    let (old_short, new_short) = (schema::short_name(old_key), schema::short_name(new_key));
    rewrite(f, |b, old| {
        if b.id != id {
            return None;
        }
        let old: String = old.split_whitespace().collect();
        Some(if old == old_key {
            new_key.to_string()
        } else if short && old == old_short {
            new_short.to_string()
        } else if let Some(prefix) = old.strip_suffix(old_short).filter(|p| p.ends_with('.') && short) {
            format!("{prefix}{new_short}")
        } else {
            new_key.to_string()
        })
    })
}

/// The format of the definition `d` after the property `id` was renamed (the schema of `prj`
/// already has the new key): the short form where the text used it and it still means the
/// property, else the full key; an error when neither can be written in the text (a key
/// with a `-`, or a word of the language as a part).
pub(crate) fn renamed(prj: &Project, d: &PropDef, id: PropId, old_key: &str, new_key: &str) -> Result<FormatDef, String> {
    renamed_in(prj, &classes_of(d), d, id, old_key, new_key)
}

/// [`renamed`] for a format read at objects of these classes.
pub(crate) fn renamed_in(prj: &Project, classes: &[ObjectClass], d: &PropDef, id: PropId, old_key: &str, new_key: &str) -> Result<FormatDef, String> {
    for short in [true, false] {
        let (f, _) = rename_in(&d.format, id, old_key, new_key, short);
        if fits(prj, classes, &f, id) {
            return Ok(f);
        }
    }
    Err(tr_fmt!("The format of {} reads {}, which cannot be written there as {}", d.key, old_key, new_key))
}

// -------------------------------------------------------------------------- evaluation

/// One evaluation that is running.
struct Frame {
    /// The block property it computes (`None` for an ad hoc text).
    key: Option<(Object, String)>,
    /// The levels it and the call into it use of [`MAX_TOTAL_DEPTH`].
    depth: usize,
    /// The steps it had taken when it last called for a property (its nested ones come after).
    published: u64,
}

struct Ctx {
    /// The evaluations running, outermost first.
    stack: Vec<Frame>,
}

thread_local! {
    static CTX: RefCell<Ctx> = const { RefCell::new(Ctx { stack: Vec::new() }) };
}

/// Leaves the evaluation entered by [`enter`], also when the evaluation panics.
struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        CTX.with(|c| {
            if let Ok(mut c) = c.try_borrow_mut() {
                c.stack.pop();
            }
        });
    }
}

/// Enters an evaluation of the property `frame` of an object (`None` for a text without a
/// property) of a tree `levels` deep; returns the steps it may take (what the evaluations
/// running already took, beyond the one budget, is gone), or why it must not run.
fn enter(frame: Option<(&Object, &str)>, levels: usize) -> Result<(Guard, u64), String> {
    CTX.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((obj, key)) = frame {
            if let Some(at) = c.stack.iter().position(|f| f.key.as_ref().is_some_and(|(o, k)| o == obj && k == key)) {
                let chain: Vec<&str> = c.stack[at..].iter().filter_map(|f| f.key.as_ref().map(|(_, k)| k.as_str())).chain(std::iter::once(key)).collect();
                return Err(tr_fmt!("Block properties read each other in a cycle: {}", chain.join(" > ")));
            }
        }
        if c.stack.len() >= MAX_NESTING {
            return Err(tr_fmt!("Block properties are nested more than {} deep", MAX_NESTING));
        }
        let nested = !c.stack.is_empty();
        let depth = levels + if nested { LINK_COST } else { 0 };
        if nested && c.stack.iter().map(|f| f.depth).sum::<usize>() + depth > MAX_TOTAL_DEPTH {
            return Err(tr_fmt!("Block properties and their formats are nested more than {} levels deep", MAX_TOTAL_DEPTH));
        }
        let taken: u64 = c.stack.iter().map(|f| f.published).sum();
        c.stack.push(Frame { key: frame.map(|(o, k)| (o.clone(), k.to_string())), depth, published: 0 });
        Ok((Guard, format_lang::DEFAULT_BUDGET.saturating_sub(taken)))
    })
}

fn failed(message: String) -> Computed {
    Computed { value: Value::Error(message), steps: 0, reads: Vec::new(), deps: Vec::new() }
}

/// Evaluates the format of a definition for an object: `key` is the value key of the
/// property at `obj` (the one the format belongs to).
pub fn compute(prj: &Project, obj: &Object, d: &PropDef, key: &str) -> Computed {
    match program(&d.format.text, &d.format.bindings) {
        Ok(p) => run(prj, None, obj, None, Some(key), &p, &d.format.bindings),
        Err(e) => failed(describe(&d.format.text, &e)),
    }
}

/// The values of the rows an analysis gives ([`Object::Derived`]); a report run passes them in.
pub trait Derived {
    /// The value of the property `name`, one of [`DerivedKind::names`], of the row `row`; none when the run has no such row.
    fn value(&self, kind: DerivedKind, row: u32, name: &str) -> Option<Value>;
}

/// Evaluates a text as a format in the context of an object without a property of its own.
pub fn evaluate_text(prj: &Project, obj: &Object, text: &str) -> Result<Computed, FormatError> {
    evaluate_text_in(prj, None, obj, text)
}

/// [`evaluate_text`] with the properties of derived objects.
pub fn evaluate_text_in(prj: &Project, derived: Option<&dyn Derived>, obj: &Object, text: &str) -> Result<Computed, FormatError> {
    let program = program(text, &[])?;
    Ok(run(prj, derived, obj, None, None, &program, &[]))
}

/// [`evaluate_text`] at an element of a set of the object ([`elements`]): the names are read at the element first,
/// then at the object, as in `map`.
pub fn evaluate_at(prj: &Project, obj: &Object, element: &Node, text: &str) -> Result<Computed, FormatError> {
    let program = program(text, &[])?;
    Ok(run(prj, None, obj, Some(element), None, &program, &[]))
}

/// The elements of a set of an object (`connection_points[kind = "PE"]`); a text that gives no set is refused.
pub fn elements(prj: &Project, obj: &Object, text: &str) -> Result<Vec<Node>, String> {
    let expr = parse(text).map_err(|e| describe(text, &e))?;
    let (_guard, budget) = enter(None, format_lang::depth(&expr))?;
    let mut reader = Reader { prj, obj, at: None, derived: None, bindings: &[], reads: Vec::new(), deps: Vec::new(), pending: 0, nodes: Vec::new(), handles: HashMap::new() };
    let found = format_lang::members(&expr, &mut reader, budget)?.ok_or_else(|| tr_fmt!("{} does not lead to a set of objects", text))?;
    Ok(found.iter().filter_map(|e| reader.nodes.get(e.0 as usize).cloned()).collect())
}

fn run(prj: &Project, derived: Option<&dyn Derived>, obj: &Object, at: Option<&Node>, key: Option<&str>, program: &Program, bindings: &[Binding]) -> Computed {
    let (_guard, budget) = match enter(key.map(|k| (obj, k)), program.depth()) {
        Ok(g) => g,
        Err(message) => return failed(message),
    };
    let mut reader = Reader { prj, obj, at, derived, bindings, reads: Vec::new(), deps: Vec::new(), pending: 0, nodes: Vec::new(), handles: HashMap::new() };
    let outcome = program.run(&mut reader, budget);
    let mut value = outcome.value;
    // A nested evaluation runs out of what is left of the whole budget: say so in its terms.
    if matches!(&value, Value::Error(m) if *m == tr_fmt!("The format needs more than {} steps", budget)) {
        value = Value::Error(tr_fmt!("The format needs more than {} steps", format_lang::DEFAULT_BUDGET));
    }
    let mut deps = reader.deps;
    if !deps.contains(&Dep::Classes(obj.clone())) {
        deps.push(Dep::Classes(obj.clone()));
    }
    Computed { value, steps: outcome.steps, reads: reader.reads, deps }
}

/// The text a computed value is stored as in a definition of this type (a quantity in SI at
/// full precision), or why it is no value of that type.
pub fn text_of(d: &PropDef, v: &Value) -> Result<String, String> {
    use crate::model::properties::DataType;
    let si = |x: f64| if x.is_finite() { Ok(format!("{x}")) } else { Err(tr_fmt!("{}: invalid value \"{}\" ({})", d.title(), x, d.ty.title())) };
    match v {
        Value::Error(m) => Err(m.clone()),
        Value::Empty => Ok(String::new()),
        Value::Quantity { si: x, group, .. } if d.ty == DataType::Quantity && d.unit_group() == Some(*group) => si(*x),
        Value::Num(x) => match d.unit_group().filter(|_| d.ty == DataType::Quantity) {
            Some(g) => si(g.unit(&d.unit).unwrap_or(g.base()).to_si(*x)),
            None if x.is_finite() => d.check_type(&format!("{x}")),
            None => Err(tr_fmt!("{}: invalid value \"{}\" ({})", d.title(), x, d.ty.title())),
        },
        // A computed value is not held to the bounds and the pattern, which are for values entered.
        v => d.check_type(&v.text()),
    }
}

/// The text form of a computed value as the property stores it: a quantity in SI, a
/// failure ([`text_of`]) as [`ERROR_TEXT`].
pub fn stored_text(d: &PropDef, v: &Value) -> String {
    text_of(d, v).unwrap_or_else(|_| ERROR_TEXT.to_string())
}

/// Why a block property of an object has no value, if its format fails there.
pub fn error(prj: &Project, obj: &Object, key: &str) -> Option<String> {
    let d = properties::def(prj, key).filter(|d| !d.format.is_empty())?;
    if properties::block_own(prj, obj, d, key).is_some() {
        return None;
    }
    text_of(d, &compute(prj, obj, d, key).value).err()
}

/// The order of two values in a sort by formats: numbers by value, everything else by its
/// text in natural order.
pub fn compare(a: &Value, b: &Value) -> Ordering {
    match (a.num(), b.num()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => natural_cmp(&a.text(), &b.text()),
    }
}

// -------------------------------------------------------------------------- reading

/// What following the steps of a path from a place found.
enum Found {
    /// A value; a list when a set was on the way.
    Value(Value),
    /// The places the steps lead to, the steps ending in relations.
    Nodes(Vec<Node>),
}

pub struct Reader<'a> {
    pub prj: &'a Project,
    pub obj: &'a Object,
    /// The element of a set of the object whose names come first.
    pub at: Option<&'a Node>,
    /// The properties of derived objects, in a report run.
    pub derived: Option<&'a dyn Derived>,
    /// The names of the format that are bound to a property.
    pub bindings: &'a [Binding],
    pub reads: Vec<Read>,
    pub deps: Vec<Dep>,
    /// The steps the block properties read since the evaluator last asked.
    pub pending: u64,
    /// The places of sets the evaluator holds a handle of (its index), and the handle of each by its text.
    pub nodes: Vec<Node>,
    pub handles: HashMap<String, u32>,
}

impl<'a> Reader<'a> {
    fn note(&mut self, read: Read) {
        if !self.reads.contains(&read) {
            self.reads.push(read);
        }
    }

    fn depend(&mut self, dep: Dep) {
        if !self.deps.contains(&dep) {
            self.deps.push(dep);
        }
    }

    /// The handle of a place.
    fn elem(&mut self, node: Node) -> Elem {
        let key = path::node_reference(self.prj, &node);
        if let Some(i) = self.handles.get(&key) {
            return Elem(*i);
        }
        let i = self.nodes.len() as u32;
        self.nodes.push(node);
        self.handles.insert(key, i);
        Elem(i)
    }

    /// The name of a place as a value: what a set shows of its elements.
    fn label(&mut self, node: &Node) -> Value {
        self.depend(Dep::Label(node.clone()));
        label(self.prj, node)
    }

    /// The property a bound name of the steps stands for: the position of the name and the
    /// definition, `None` when no name of the steps is bound (it is looked up by name).
    fn bound(&self, steps: &[Step]) -> Option<Result<(usize, &'a PropDef), ResolveError>> {
        let (k, b) = steps.iter().enumerate().find_map(|(k, s)| self.bindings.iter().find(|b| b.start == s.start).map(|b| (k, b)))?;
        Some(match Schema::of(self.prj).by_id(b.id) {
            Some(def) => Ok((k, def)),
            None => {
                let names: Vec<&str> = steps[k..].iter().map(|s| s.name.as_str()).collect();
                Err(ResolveError::Message(tr_fmt!("The property {} that the format reads was removed", names.join("."))))
            }
        })
    }

    /// The index of the last step as the number of a value (`supplementary[2]`).
    fn index_of(steps: &[Step]) -> Result<Option<u16>, ResolveError> {
        match steps.last().and_then(|s| s.index.as_ref()) {
            None => Ok(None),
            Some(Value::Num(n)) if n.fract() == 0.0 && (0.0..=f64::from(u16::MAX)).contains(n) => Ok(Some(*n as u16)),
            Some(other) => {
                let dotted = steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
                Err(ResolveError::Message(tr_fmt!("{} is not an index of {}", other.text(), dotted)))
            }
        }
    }

    /// Follows the steps from a place. `at` is the position of the first step in the whole
    /// path, `bound` the bound name of it; `relations` whether steps that end in a relation
    /// give the places (a set always does, a single relation only then).
    fn walk(&mut self, node: &Node, steps: &[Step], at: usize, bound: Option<(usize, &'a PropDef)>, relations: bool) -> Result<Found, ResolveError> {
        let prj = self.prj;
        let first = &steps[0];
        if let Some((_, def)) = bound.filter(|(k, _)| *k == at) {
            let Some(o) = node.object(prj) else { return Err(ResolveError::Unknown) };
            let index = Self::index_of(steps)?;
            // Which properties an object has depends on its classes (a function's on its symbol).
            self.depend(Dep::Classes(o.clone()));
            let located = path::locate_def(prj, &o, &[], def, index).map_err(ResolveError::Message)?.ok_or(ResolveError::Unknown)?;
            self.note(Read { object: path::reference(prj, &located.object), key: located.key.clone() });
            return Ok(Found::Value(self.value_of(&located)));
        }
        if let Node::Object(o @ Object::Derived(kind, row)) = node {
            let names: Vec<String> = steps.iter().map(|s| s.name.clone()).collect();
            if let Some(name) = kind.property(&names) {
                if let Some(index) = steps.iter().find_map(|s| s.index.as_ref()) {
                    return Err(ResolveError::Message(tr_fmt!("{} is not an index of {}", index.text(), names.join("."))));
                }
                let v = self.derived.and_then(|d| d.value(*kind, *row, name)).ok_or(ResolveError::Unknown)?;
                self.note(Read { object: path::reference(prj, o), key: name.into() });
                return Ok(Found::Value(v));
            }
            // Besides its own properties a row has the project alone.
            if first.name != "project" {
                return Err(ResolveError::Unknown);
            }
        }
        // A relation that leads to a set wins over a property of the same name.
        let set_hop = path::SET_HOPS.contains(&first.name.as_str());
        if set_hop {
            self.depend(Dep::Hop(node.clone(), first.name.clone()));
        }
        let set_first = set_hop && path::hop(prj, node, &first.name).is_some();
        if !set_first {
            // Also when it has none: one set later changes the value.
            if steps.len() == 1 && !matches!(node, Node::Object(_)) {
                self.depend(Dep::Element(node.clone(), first.name.clone()));
            }
            if let Some(v) = path::element_value(prj, node, &first.name).filter(|_| steps.len() == 1) {
                self.note(Read { object: path::node_reference(prj, node), key: first.name.clone() });
                return Ok(Found::Value(match v {
                    PropValue::Int(n) => Value::Num(n as f64),
                    PropValue::Text(t) if t.is_empty() => Value::Empty,
                    other => Value::Text(other.to_text()),
                }));
            }
            if let Some(o) = node.object(prj).filter(|_| steps[..steps.len() - 1].iter().all(|s| s.index.is_none())) {
                let names: Vec<String> = steps.iter().map(|s| s.name.clone()).collect();
                let index = Self::index_of(steps)?;
                // Also when it has no such property: one a changed class gives later changes the value.
                self.depend(Dep::Classes(o.clone()));
                if let Some(located) = path::property_at(prj, &o, &names, index).map_err(ResolveError::Message)? {
                    self.note(Read { object: path::reference(prj, &located.object), key: located.key.clone() });
                    return Ok(Found::Value(self.value_of(&located)));
                }
            }
        }
        // Also where it leads nowhere: one added later changes the value.
        self.depend(Dep::Hop(node.clone(), first.name.clone()));
        let Some(hopped) = path::hop(prj, node, &first.name) else {
            if steps[..steps.len() - 1].iter().any(|s| s.index.is_some()) {
                let dotted = steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
                return Err(ResolveError::Message(tr_fmt!("Only the last name of {} may have an index", dotted)));
            }
            return Err(ResolveError::Unknown);
        };
        let mut nodes = hopped.nodes;
        if hopped.set {
            // A set is read as one: the set key is the read, each element costs a step.
            self.note(Read { object: path::node_reference(prj, node), key: first.name.clone() });
            self.pending = self.pending.saturating_add(nodes.len() as u64);
            if let Some(i) = &first.index {
                let n = match i {
                    Value::Num(n) if n.fract() == 0.0 && *n >= 1.0 => *n as usize,
                    other => return Err(ResolveError::Message(tr_fmt!("{} is not a position in {}", other.text(), first.name))),
                };
                nodes = nodes.into_iter().nth(n - 1).into_iter().collect();
            }
        }
        if steps.len() == 1 {
            return if hopped.set || relations { Ok(Found::Nodes(nodes)) } else { Err(ResolveError::Unknown) };
        }
        let rest = &steps[1..];
        if !hopped.set {
            return match nodes.first() {
                Some(n) => self.walk(n, rest, at + 1, bound, relations),
                None => Ok(Found::Value(Value::Empty)),
            };
        }
        // Through a set: each element goes on; an element without the name is empty, unless none has it.
        let (mut values, mut places, mut tails, mut missing) = (Vec::new(), Vec::new(), false, 0usize);
        for n in &nodes {
            match self.walk(n, rest, at + 1, bound, relations) {
                Ok(Found::Value(Value::Error(m))) => return Err(ResolveError::Message(m)),
                Ok(Found::Value(Value::List(items))) => values.extend(items),
                Ok(Found::Value(v)) => values.push(v),
                Ok(Found::Nodes(found)) => {
                    tails = true;
                    places.extend(found);
                }
                Err(ResolveError::Unknown) => {
                    missing += 1;
                    values.push(Value::Empty);
                }
                Err(e) => return Err(e),
            }
        }
        if !nodes.is_empty() && missing == nodes.len() {
            return Err(ResolveError::Unknown);
        }
        Ok(if tails { Found::Nodes(places) } else { Found::Value(Value::List(values)) })
    }

    /// The places as the texts that name them.
    fn names_of(&mut self, nodes: &[Node]) -> Value {
        Value::List(nodes.iter().map(|n| self.label(n)).collect())
    }

    /// The value a located property has, computed when it is a block property.
    fn value_of(&mut self, at: &Located) -> Value {
        let prj = self.prj;
        let def = at.def;
        if !def.format.is_empty() {
            self.depend(Dep::Own(at.object.clone(), at.key.clone()));
        } else {
            self.depend(Dep::Value(at.object.clone(), at.key.clone()));
        }
        if !def.format.is_empty() && properties::block_own(prj, &at.object, def, &at.key).is_none() {
            let c = compute(prj, &at.object, def, &at.key);
            self.pending = self.pending.saturating_add(c.steps);
            for r in c.reads {
                self.note(r);
            }
            for d in c.deps {
                self.depend(d);
            }
            return match text_of(def, &c.value) {
                Ok(text) => to_value(def.parse_value(&text), at),
                Err(m) => Value::Error(m),
            };
        }
        to_value(properties::get_value(prj, &at.object, &at.key), at)
    }

    /// Checks the steps for a path: indexes that are numbers, the bound name of them.
    fn start(&mut self, from: Option<Elem>) -> Option<Node> {
        match from {
            Some(e) => self.nodes.get(e.0 as usize).cloned(),
            None => Some(Node::Object(self.obj.clone())),
        }
    }

    fn read(&mut self, from: Option<Elem>, steps: &[Step], relations: bool) -> Result<Found, ResolveError> {
        let node = self.start(from).ok_or(ResolveError::Unknown)?;
        let bound = match self.bound(steps) {
            Some(b) => Some(b?),
            None => None,
        };
        if let Some(at) = self.at.filter(|_| from.is_none()) {
            match self.walk(at, steps, 0, bound, relations) {
                Err(ResolveError::Unknown) => {}
                found => return found,
            }
        }
        self.walk(&node, steps, 0, bound, relations)
    }
}

impl Resolve for Reader<'_> {
    fn progress(&mut self, steps: u64) {
        CTX.with(|c| {
            if let Ok(mut c) = c.try_borrow_mut() {
                if let Some(f) = c.stack.last_mut() {
                    f.published = steps;
                }
            }
        });
    }

    fn spent(&mut self) -> u64 {
        std::mem::take(&mut self.pending)
    }

    fn path(&mut self, steps: &[Step]) -> Result<Value, ResolveError> {
        match self.read(None, steps, false)? {
            Found::Value(v) => Ok(v),
            Found::Nodes(nodes) => Ok(self.names_of(&nodes)),
        }
    }

    fn replacement(&mut self, table: &str, key: &str) -> Result<Option<String>, ResolveError> {
        tables::lookup(&self.prj.property_db, table, key).map_err(|tables::NoTable| ResolveError::Unknown)
    }

    fn members(&mut self, from: Option<Elem>, steps: &[Step]) -> Result<Option<Vec<Elem>>, ResolveError> {
        let paid = self.pending;
        match self.read(from, steps, true) {
            Ok(Found::Nodes(nodes)) => Ok(Some(nodes.into_iter().map(|n| self.elem(n)).collect())),
            // The names end in a property: the evaluator reads it as a value and pays then.
            Ok(Found::Value(_)) => {
                self.pending = paid;
                Ok(None)
            }
            Err(e) => {
                self.pending = paid;
                Err(e)
            }
        }
    }

    fn value_at(&mut self, at: Elem, steps: &[Step]) -> Result<Value, ResolveError> {
        if steps.is_empty() {
            let node = self.start(Some(at)).ok_or(ResolveError::Unknown)?;
            return Ok(self.label(&node));
        }
        match self.read(Some(at), steps, false)? {
            Found::Value(v) => Ok(v),
            Found::Nodes(nodes) => Ok(self.names_of(&nodes)),
        }
    }
}

/// The name of a place as a value: what a set shows of its elements.
fn label(prj: &Project, node: &Node) -> Value {
    match node {
        // Never empty: `count` counts only what is set, and an element is always there.
        Node::Object(o) => {
            let title = o.title(prj);
            Value::Text(if title.is_empty() { path::reference(prj, o) } else { title })
        }
        Node::PartReference { .. } => Value::Text(node.object(prj).map(|o| o.title(prj)).unwrap_or_default()),
        Node::Pin { symbol, pin } => {
            let tag = properties::find_symbol(prj, *symbol).map(|(_, s)| s.tag.clone()).unwrap_or_default();
            let name = path::pin_value(prj, *symbol, *pin, "name").map(|v| v.to_text()).unwrap_or_default();
            let name = if name.is_empty() { (pin + 1).to_string() } else { name };
            Value::Text(if tag.is_empty() { name } else { format!("{tag}:{name}") })
        }
    }
}

/// A property value as a value of the language: a number with a unit is a quantity (in SI,
/// shown in the unit of the definition).
fn to_value(v: PropValue, at: &Located) -> Value {
    let with_unit = |x: f64| match at.unit {
        Some((_, unit)) => Value::quantity(x, unit),
        None => Value::Num(x),
    };
    match v {
        PropValue::None => Value::Empty,
        PropValue::Text(t) | PropValue::Date(t) | PropValue::DateTime(t) => Value::Text(t),
        PropValue::Int(n) => with_unit(n as f64),
        PropValue::Real(x) => with_unit(x),
        PropValue::Bool(b) => Value::Bool(b),
        PropValue::Quantity { si, group } => {
            let unit = at.def.view_unit("").filter(|u| u.group == group).unwrap_or(group.base());
            Value::Quantity { si, group, unit }
        }
    }
}
