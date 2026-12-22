//! The typed operations over the objects of a project, addressed by their hidden id
//! ([`crate::objectid`]): pages and what a page holds. The variants of [`TypedOp`] are
//! serialised by name and must never be renamed (a log written later has to be read);
//! a new kind or property is a new variant.

use serde::{Deserialize, Serialize};

use crate::geom::P;
use crate::model::structure_levels::RenameError;
use crate::model::*;

use super::op::{EngineError, FieldValue};

/// The parent of a page: the project itself.
pub const PROJECT: u64 = 0;

/// Where an object sits: the id of its parent (a page, or [`PROJECT`] for a page) and
/// its index in the parent's list of objects of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub parent: u64,
    pub index: usize,
}

// Each kind with the paths of its list on a page, to read and to write: the drawn ones through
// the accessors of `Page` (`page_graphics`).
macro_rules! page_objects {
    ($($V:ident($T:ty) => ($($get:tt)+) ($($put:tt)+)),* $(,)?) => {
        /// An object with its data, as `Create` brings it and `Delete` takes it away.
        // Boxed, so that an op stays small whatever it carries.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Object {
            Page(Box<Page>),
            $($V(Box<$T>)),*
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum ObjectKind {
            Page,
            $($V),*
        }

        impl Object {
            pub fn id(&self) -> u64 {
                match self { Object::Page(o) => o.id, $(Object::$V(o) => o.id),* }
            }

            pub fn kind(&self) -> ObjectKind {
                match self { Object::Page(_) => ObjectKind::Page, $(Object::$V(_) => ObjectKind::$V),* }
            }
        }

        /// The object `id` of `p` with its place.
        pub fn find(p: &Project, id: u64) -> Option<(Place, Object)> {
            if let Some(i) = p.pages.iter().position(|x| x.id == id) {
                return Some((Place { parent: PROJECT, index: i }, Object::Page(Box::new(p.pages[i].clone()))));
            }
            for pg in &p.pages {
                $(if !drawn(ObjectKind::$V) || pg.may_hold_drawn(id) { if let Some(i) = pg.$($get)+.iter().position(|x| x.id == id) {
                    return Some((Place { parent: pg.id, index: i }, Object::$V(Box::new(pg.$($get)+[i].clone()))));
                }})*
            }
            None
        }

        /// The kind of the object `id` on the page `pg`, which does not load a drawing that does not hold it.
        pub fn kind_on(pg: &Page, id: u64) -> Option<ObjectKind> {
            $(if (!drawn(ObjectKind::$V) || pg.may_hold_drawn(id)) && pg.$($get)+.iter().any(|x| x.id == id) {
                return Some(ObjectKind::$V);
            })*
            None
        }

        /// Calls `f` with the kind and id of every object on the page `pg`; false, the drawn ones left out, when its
        /// drawing is on disk and not loaded (it is not loaded for this).
        pub fn objects_on(pg: &Page, mut f: impl FnMut(ObjectKind, u64)) -> bool {
            let loaded = pg.unloaded().is_none();
            $(if loaded || !drawn(ObjectKind::$V) {
                pg.$($get)+.iter().for_each(|x| f(ObjectKind::$V, x.id));
            })*
            loaded
        }

        /// How many objects (pages included) hold the id.
        pub fn id_count(p: &Project, id: u64) -> usize {
            p.pages.iter().map(|pg| usize::from(pg.id == id) $(+ if drawn(ObjectKind::$V) && !pg.may_hold_drawn(id) { 0 } else { pg.$($get)+.iter().filter(|x| x.id == id).count() })*).sum()
        }

        fn exists(p: &Project, id: u64) -> bool {
            p.pages.iter().any(|pg| pg.id == id $(|| ((!drawn(ObjectKind::$V) || pg.may_hold_drawn(id)) && pg.$($get)+.iter().any(|x| x.id == id)))*)
        }

        fn page_mut(p: &mut Project, id: u64) -> Result<&mut Page, EngineError> {
            p.pages.iter_mut().find(|x| x.id == id).ok_or_else(|| EngineError::Missing(id))
        }

        /// Puts `o` at `at`; the id must be new.
        pub(super) fn insert(p: &mut Project, at: Place, o: &Object) -> Result<(), EngineError> {
            if exists(p, o.id()) {
                return Err(EngineError::Invalid(format!("object {} exists already", o.id())));
            }
            let bad = || EngineError::Invalid(format!("no place {} in {} for object {}", at.index, at.parent, o.id()));
            match o {
                Object::Page(x) => {
                    if at.parent != PROJECT || at.index > p.pages.len() {
                        return Err(bad());
                    }
                    // The objects inside the page need new ids too.
                    if let Some(id) = [$(x.$($get)+.iter().map(|y| y.id).collect::<Vec<_>>()),*].concat().into_iter().find(|&id| exists(p, id)) {
                        return Err(EngineError::Invalid(format!("object {id} exists already")));
                    }
                    p.pages.insert(at.index, (**x).clone());
                }
                $(Object::$V(x) => {
                    let pg = page_mut(p, at.parent)?;
                    readable(pg, ObjectKind::$V)?;
                    if at.index > pg.$($get)+.len() {
                        return Err(bad());
                    }
                    pg.$($put)+.insert(at.index, (**x).clone());
                })*
            }
            Ok(())
        }

        /// Takes `o` away from `at`; what is there must equal it.
        pub(super) fn remove(p: &mut Project, at: Place, o: &Object) -> Result<(), EngineError> {
            let stale = || EngineError::Stale(format!("object {}", o.id()));
            match o {
                Object::Page(x) => {
                    if at.parent != PROJECT || p.pages.get(at.index) != Some(&**x) {
                        return Err(stale());
                    }
                    p.pages.remove(at.index);
                }
                $(Object::$V(x) => {
                    let pg = page_mut(p, at.parent)?;
                    readable(pg, ObjectKind::$V)?;
                    if pg.$($get)+.get(at.index) != Some(&**x) {
                        return Err(stale());
                    }
                    pg.$($put)+.remove(at.index);
                })*
            }
            Ok(())
        }

        /// Takes the object `id` of kind `kind` out of `at` and puts it at `to`; the
        /// object stays what it is (it is not compared, only found by its id).
        pub(super) fn relocate(p: &mut Project, id: u64, from: Place, to: Place) -> Result<(), EngineError> {
            let (at, o) = find(p, id).ok_or(EngineError::Missing(id))?;
            if at != from {
                return Err(EngineError::Stale(format!("place of object {id}")));
            }
            remove(p, at, &o)?;
            if let Err(e) = insert(p, to, &o) {
                insert(p, at, &o)?;
                return Err(e);
            }
            Ok(())
        }

        /// Gives `to` the objects of `from` (all that page_ops looks at); the drawn ones of a
        /// drawing of the same file on disk are equal: not loaded.
        pub fn copy_objects(from: &Page, to: &mut Page) {
            let same_drawing = from.same_drawing_on_disk(to);
            $(if !(drawn(ObjectKind::$V) && same_drawing) {
                to.$($put)+.clear();
                to.$($put)+.extend_from_slice(&from.$($get)+);
            })*
        }

        /// The ops that turn the objects of page `before` into those of `after` (the fields of
        /// the page itself are not looked at): deletes, then the new order of what stays, then
        /// creates, then the changes of what stays. `None` when ids repeat.
        pub fn page_ops(before: &Page, after: &Page) -> Option<Vec<TypedOp>> {
            let parent = before.id;
            let mut out = Vec::new();
            let mut changed = Vec::new();
            // The drawn lists of two pages with the drawing of the same file on disk are equal: not loaded.
            let same_drawing = before.same_drawing_on_disk(after);
            $(if !(drawn(ObjectKind::$V) && same_drawing) {
                diff_list(parent, &before.$($get)+[..], &after.$($get)+[..], |x| x.id, |x| Object::$V(Box::new(x.clone())), &mut out, &mut changed)?;
            })*
            for (a, b) in changed {
                out.extend(changed_ops(parent, a, b));
            }
            Some(out)
        }
    };
}

/// Reads the device key of an op (roadmap 2.2b PR 5): a tag, or the id of the device, which a
/// journal line of version 2 may give (`journal::READ_VERSION`). An id is kept as
/// [`PENDING_MARK`](crate::model::structure_refs::PENDING_MARK) and its digits until the replay
/// names it by the tag the project has for it ([`key_id`]). Written as the tag.
fn device_key<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum DeviceKey {
        Id(u64),
        Tag(String),
    }
    Ok(match DeviceKey::deserialize(d)? {
        DeviceKey::Id(id) => format!("{}{id}", crate::model::structure_refs::PENDING_MARK),
        DeviceKey::Tag(tag) => tag,
    })
}

/// The id of a device key read as an id ([`device_key`]); none for a tag.
pub(crate) fn key_id(key: &str) -> Option<u64> {
    key.strip_prefix(crate::model::structure_refs::PENDING_MARK)?.parse().ok()
}

/// Deletes (last first), reorders, then creates (first first) for one list of a page; the
/// pairs that stay but differ go to `changed`. `None` when ids repeat.
fn diff_list<T: PartialEq>(
    parent: u64,
    a: &[T],
    b: &[T],
    id: impl Fn(&T) -> u64,
    obj: impl Fn(&T) -> Object,
    out: &mut Vec<TypedOp>,
    changed: &mut Vec<(Object, Object)>,
) -> Option<()> {
    let before: std::collections::HashMap<u64, &T> = a.iter().map(|x| (id(x), x)).collect();
    let after: std::collections::HashMap<u64, &T> = b.iter().map(|x| (id(x), x)).collect();
    // Ids that repeat cannot be told apart: no ops.
    if before.len() != a.len() || after.len() != b.len() {
        return None;
    }
    for (index, x) in a.iter().enumerate().rev().filter(|(_, x)| !after.contains_key(&id(x))) {
        out.push(TypedOp::Delete { at: Place { parent, index }, object: obj(x) });
    }
    // The objects that stay, brought into their new order one by one.
    let mut order: Vec<u64> = a.iter().map(&id).filter(|i| after.contains_key(i)).collect();
    for (to, i) in b.iter().map(&id).filter(|i| before.contains_key(i)).enumerate() {
        let from = order.iter().position(|&x| x == i)?;
        if from != to {
            out.push(TypedOp::Reorder { object: i, parent, from, to });
            order.remove(from);
            order.insert(to, i);
        }
    }
    for (index, x) in b.iter().enumerate().filter(|(_, x)| !before.contains_key(&id(x))) {
        out.push(TypedOp::Create { at: Place { parent, index }, object: obj(x) });
    }
    changed.extend(b.iter().filter_map(|x| before.get(&id(x)).filter(|o| **o != x).map(|o| (obj(o), obj(x)))));
    Some(())
}

/// The ops for an object that stays and differs: property ops where its fields have a
/// [`PropRef`] (all that differ), else the object as a whole.
fn changed_ops(page: u64, a: Object, b: Object) -> Vec<TypedOp> {
    if let (Object::Symbol(x), Object::Symbol(y)) = (&a, &b) {
        let mut rest = (**x).clone();
        let mut ops = Vec::new();
        let id = x.id;
        macro_rules! prop {
            ($f:ident, $p:expr, $v:expr) => {
                if x.$f != y.$f {
                    ops.push(TypedOp::SetProp { object: id, page, prop: $p, before: $v(x.$f.clone()), after: $v(y.$f.clone()) });
                    rest.$f = y.$f.clone();
                }
            };
        }
        prop!(tag, PropRef::SymbolTag, Value::Text);
        prop!(label, PropRef::SymbolLabel, Value::Text);
        prop!(function_text, PropRef::SymbolFunctionText, Value::Text);
        prop!(pos, PropRef::SymbolPos, Value::Pos);
        prop!(rot, PropRef::SymbolRot, Value::Quarters);
        prop!(mirror, PropRef::SymbolMirror, Value::Flag);
        if rest == **y {
            return ops;
        }
    }
    vec![TypedOp::Update { object: a.id(), page, before: a, after: b }]
}

page_objects!(
    Symbol(SymbolInst) => (symbols) (symbols),
    Wire(Wire) => (wires) (wires),
    Text(TextItem) => (texts) (texts),
    Shape(Shape) => (graphics().shapes()) (graphics_mut().shapes_mut()),
    Dimension(Dimension) => (graphics().dimensions()) (graphics_mut().dimensions_mut()),
    Image(ImageItem) => (graphics().images()) (graphics_mut().images_mut()),
    RefDrawing(RefDrawing) => (graphics().ref_drawings()) (graphics_mut().ref_drawings_mut()),
    ConnDef(ConnDef) => (conn_defs) (conn_defs),
    CableDef(CableDef) => (cable_defs) (cable_defs),
    Junction(Junction) => (junctions) (junctions),
    StructureBox(structure::StructureBox) => (structure_boxes) (structure_boxes),
    MacroBox(macro_box::MacroBox) => (macro_boxes) (macro_boxes),
    Region(region::Region) => (regions) (regions),
);

/// A known field of a kind of object. Until the property paths of roadmap 2.6 exist, this
/// list is the address of a property; 2.6 replaces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropRef {
    PageName,
    PageDescription,
    PageSection,
    PageFunction,
    PageInstallation,
    PageLocation,
    PageProduct,
    PageDesignation,
    PageLocked,
    PageCondition,
    PageTitleBlock,
    PageFrame,
    PageScale,
    PageGrid,
    PagePlan,
    PageModel,
    /// The page type (roadmap 2.38); added after the fields above, so older logs read the same.
    PageType,
    /// The one face a mounting layout page shows; added after `PageType` for the same reason.
    PageMountingFace,
    SymbolTag,
    SymbolLabel,
    SymbolFunctionText,
    SymbolPos,
    SymbolRot,
    SymbolMirror,
}

/// The value of a property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// A text; for [`PropRef::SymbolTag`] a journal line of version 2 may give the id of the device ([`device_key`]).
    Text(#[serde(deserialize_with = "device_key")] String),
    Pos(P),
    /// Quarter turns.
    Quarters(u8),
    Flag(bool),
    /// The id of another object (the section of a page, 0: none).
    Id(u64),
    Num(f32),
    Map(std::collections::BTreeMap<String, String>),
    Plan(Box<PlanView>),
    Model(Box<ModelView>),
}

impl PropRef {
    /// The fields of a page.
    pub const PAGE: [PropRef; 18] = [
        PropRef::PageName,
        PropRef::PageDescription,
        PropRef::PageSection,
        PropRef::PageFunction,
        PropRef::PageInstallation,
        PropRef::PageLocation,
        PropRef::PageProduct,
        PropRef::PageDesignation,
        PropRef::PageLocked,
        PropRef::PageCondition,
        PropRef::PageTitleBlock,
        PropRef::PageFrame,
        PropRef::PageScale,
        PropRef::PageGrid,
        PropRef::PagePlan,
        PropRef::PageModel,
        PropRef::PageType,
        PropRef::PageMountingFace,
    ];

    pub(crate) fn kind(self) -> ObjectKind {
        if Self::PAGE.contains(&self) { ObjectKind::Page } else { ObjectKind::Symbol }
    }

    /// The value of a page field.
    pub(super) fn of_page(self, pg: &Page) -> Value {
        match self {
            PropRef::PageName => Value::Text(pg.name.clone()),
            PropRef::PageDescription => Value::Text(pg.description.clone()),
            PropRef::PageSection => Value::Id(pg.section),
            PropRef::PageFunction => Value::Text(pg.function.clone()),
            PropRef::PageInstallation => Value::Text(pg.installation.clone()),
            PropRef::PageLocation => Value::Text(pg.location.clone()),
            PropRef::PageProduct => Value::Text(pg.product.clone()),
            PropRef::PageDesignation => Value::Map(pg.designation.clone()),
            PropRef::PageLocked => Value::Flag(pg.locked),
            PropRef::PageCondition => Value::Text(pg.condition.clone()),
            PropRef::PageTitleBlock => Value::Text(pg.title_block.clone()),
            PropRef::PageFrame => Value::Text(pg.frame.clone()),
            PropRef::PageScale => Value::Num(pg.scale),
            PropRef::PageGrid => Value::Num(pg.grid),
            PropRef::PagePlan => Value::Plan(Box::new(pg.plan.clone())),
            PropRef::PageModel => Value::Model(Box::new(pg.model.clone())),
            PropRef::PageType => Value::Text(pg.type_key.clone()),
            PropRef::PageMountingFace => Value::Text(pg.mounting_face.map(|f| f.key().to_string()).unwrap_or_default()),
            _ => unreachable!("{self:?} is no page field"),
        }
    }

    /// The value now; `None` when there is no such object.
    pub fn get(self, p: &Project, id: u64) -> Option<Value> {
        if self.kind() == ObjectKind::Page {
            return Some(self.of_page(p.pages.iter().find(|x| x.id == id)?));
        }
        let s = p.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.id == id)?;
        Some(match self {
            PropRef::SymbolTag => Value::Text(s.tag.clone()),
            PropRef::SymbolLabel => Value::Text(s.label.clone()),
            PropRef::SymbolFunctionText => Value::Text(s.function_text.clone()),
            PropRef::SymbolPos => Value::Pos(s.pos),
            PropRef::SymbolRot => Value::Quarters(s.rot),
            _ => Value::Flag(s.mirror),
        })
    }

    /// Sets a page field; the kind of `v` must be the property's.
    pub(super) fn set_page(self, pg: &mut Page, v: &Value) -> Result<(), EngineError> {
        let wrong = || EngineError::Invalid(format!("{self:?} cannot hold {v:?}"));
        match (self, v) {
            (PropRef::PageName, Value::Text(t)) => pg.name = t.clone(),
            (PropRef::PageDescription, Value::Text(t)) => pg.description = t.clone(),
            (PropRef::PageSection, Value::Id(x)) => pg.section = *x,
            (PropRef::PageFunction, Value::Text(t)) => pg.function = t.clone(),
            (PropRef::PageInstallation, Value::Text(t)) => pg.installation = t.clone(),
            (PropRef::PageLocation, Value::Text(t)) => pg.location = t.clone(),
            (PropRef::PageProduct, Value::Text(t)) => pg.product = t.clone(),
            (PropRef::PageDesignation, Value::Map(m)) => pg.designation = m.clone(),
            (PropRef::PageLocked, Value::Flag(x)) => pg.locked = *x,
            (PropRef::PageCondition, Value::Text(t)) => pg.condition = t.clone(),
            (PropRef::PageTitleBlock, Value::Text(t)) => pg.title_block = t.clone(),
            (PropRef::PageFrame, Value::Text(t)) => pg.frame = t.clone(),
            (PropRef::PageScale, Value::Num(x)) => pg.scale = *x,
            (PropRef::PageGrid, Value::Num(x)) => pg.grid = *x,
            (PropRef::PagePlan, Value::Plan(x)) => pg.plan = (**x).clone(),
            (PropRef::PageModel, Value::Model(x)) => pg.model = (**x).clone(),
            (PropRef::PageType, Value::Text(t)) => pg.type_key = t.clone(),
            (PropRef::PageMountingFace, Value::Text(t)) if t.is_empty() => pg.mounting_face = None,
            (PropRef::PageMountingFace, Value::Text(t)) => pg.mounting_face = Some(crate::model::panel::Face::from_key(t).filter(|f| crate::model::panel::Face::ALL.contains(f)).ok_or_else(wrong)?),
            _ => return Err(wrong()),
        }
        Ok(())
    }

    /// Sets the value; the kind of `v` must be the property's.
    pub(super) fn set(self, p: &mut Project, id: u64, v: &Value) -> Result<(), EngineError> {
        let wrong = || EngineError::Invalid(format!("{self:?} cannot hold {v:?}"));
        if self.kind() == ObjectKind::Page {
            let pg = p.pages.iter_mut().find(|x| x.id == id).ok_or(EngineError::Missing(id))?;
            return self.set_page(pg, v);
        }
        let names = &p.names;
        let s = p.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| s.id == id).ok_or(EngineError::Missing(id))?;
        match (self, v) {
            (PropRef::SymbolTag, Value::Text(t)) => {
                s.set_tag(t.clone());
                s.device = crate::model::device_ref::DeviceRef(names.get(t.as_str()).copied().unwrap_or(0));
            }
            (PropRef::SymbolLabel, Value::Text(t)) => s.label = t.clone(),
            (PropRef::SymbolFunctionText, Value::Text(t)) => s.function_text = t.clone(),
            (PropRef::SymbolPos, Value::Pos(x)) => s.pos = *x,
            (PropRef::SymbolRot, Value::Quarters(x)) => s.rot = *x,
            (PropRef::SymbolMirror, Value::Flag(x)) => s.mirror = *x,
            _ => return Err(wrong()),
        }
        Ok(())
    }
}

/// The ops that set the fields of page `before` that differ in `after` (same id).
pub fn page_props(before: &Page, after: &Page) -> Vec<TypedOp> {
    PropRef::PAGE
        .into_iter()
        .filter_map(|prop| {
            let (a, b) = (prop.of_page(before), prop.of_page(after));
            (a != b).then_some(TypedOp::SetProp { object: before.id, page: PROJECT, prop, before: a, after: b })
        })
        .collect()
}

/// A typed operation. Everything in it is data, so that it can be logged and sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypedOp {
    /// Puts a new object (its id is its own) at a place.
    Create { at: Place, object: Object },
    /// Takes an object away; it carries what it removed, which makes the inverse.
    Delete { at: Place, object: Object },
    /// Changes one property of `object`, which is on `page` (the id of the page, [`PROJECT`] for a page itself); `before` is what it must be now (else another change came in between).
    SetProp { object: u64, page: u64, prop: PropRef, before: Value, after: Value },
    /// Replaces the data of an object as a whole: for the objects whose fields have no
    /// [`PropRef`] yet (2.6 replaces this by property paths).
    Update { object: u64, page: u64, before: Object, after: Object },
    /// Moves an object of a page to another page (symbols to the page of their sheet, ...).
    Move { object: u64, from: Place, to: Place },
    /// Moves an object within its parent.
    Reorder { object: u64, parent: u64, from: usize, to: usize },
    /// Sets the row of a device in the device table of the project (keyed by tag): created
    /// (`before` is `None`), deleted (`after` is `None`) or changed. Ids of devices live in
    /// `Project::names` and are set by [`TypedOp::DeviceId`] and [`TypedOp::RenameDevice`]; `id` is the id
    /// the tag has when the op applies, or the step gives it for a row it creates (none for a device without
    /// one, as in a line of version 1), which a replay follows to the device's tag then (roadmap 2.2b PR 5).
    Device {
        #[serde(deserialize_with = "device_key")]
        tag: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<u64>,
        before: Option<Box<DeviceData>>,
        after: Option<Box<DeviceData>>,
    },
    /// Gives the device `tag` its hidden id (`before` is `None`), takes it away (`after` is `None`)
    /// or sets another one: the entry of `Project::names`. A created or deleted device carries its
    /// id this way, so that undo and redo restore the same one.
    DeviceId {
        #[serde(deserialize_with = "device_key")]
        tag: String,
        before: Option<u64>,
        after: Option<u64>,
    },
    /// Renames the device `id` from the tag `before` to `after`: the entry of `Project::names` and
    /// the device row of the tag (if there is one) move, the id stays. Stale when the id is not at `before`,
    /// Invalid when `after` is in use (a join is not this op). The inverse has `before` and `after`
    /// exchanged and restores the tables exactly. The texts that name the device change by their own ops.
    RenameDevice { id: u64, before: String, after: String },
    /// Inserts, removes or replaces the project part at index `at`.
    PartRow { at: usize, before: Option<Box<Part>>, after: Option<Box<Part>> },
    /// Sets a top-level field of the project that is no object (the section table, the
    /// settings): `before` is what it must be now, both name the same field. The values are
    /// shared, so the op, its inverse and the log hold each once.
    SetField { before: std::sync::Arc<FieldValue>, after: std::sync::Arc<FieldValue> },
    /// Renames the level `before` of the row `id` of `Structures::segments` to `after`, and the
    /// levels below it: the row, the rows below it (each keeps its id) and the texts of every
    /// holder of an identifier or a pattern of the aspect (`Project::rename_level`). Stale when
    /// the row is not `before`, Missing when no row has the id, Invalid when it would join the
    /// level with one that exists (a merge is not this op). The inverse has `before` and `after`
    /// exchanged and restores the project exactly.
    RenameSegment { id: u64, before: String, after: String },
    /// Sets the object of the foreign ID `foreign` of `system` (`Project::foreign_keys`):
    /// created (`before` is `None`), taken away (`after` is `None`) or moved to another
    /// object. Stale when the key is not at `before`, Invalid when the object of `after`
    /// has another key of the system already.
    ForeignKey { system: String, foreign: String, before: Option<u64>, after: Option<u64> },
    /// Gives `value` automatically from the counter of `scope` in `group` (roadmap 2.31): the counter moves from `before`
    /// to `after` (`None`: it gave nothing yet). The op is the mark of the value in the history ([D-R1]); an empty
    /// `value` sets the counter alone. Stale when the counter is not at `before`.
    ///
    /// [D-R1]: https://github.com/nilres/OpenECraft/blob/master/docs/roadmap/decisions.md#d-r1
    Allocate { group: String, scope: String, value: String, before: Option<u64>, after: Option<u64> },
}

impl TypedOp {
    /// Whether the op names a device by its id where it applies by tag (a journal line of version 2,
    /// [`device_key`]): only the replay names it by the tag the project has for it.
    pub fn names_device_by_id(&self) -> bool {
        match self {
            TypedOp::Device { tag, .. } | TypedOp::DeviceId { tag, .. } => key_id(tag).is_some(),
            TypedOp::SetProp { before, after, .. } => [before, after].into_iter().any(|v| matches!(v, Value::Text(key) if key_id(key).is_some())),
            _ => false,
        }
    }

    /// Whether the op sets the pages, the device rows or the parts whole (what [`super::diff`]
    /// falls back to where ids repeat): a typed command never needs it.
    pub fn is_whole_objects(&self) -> bool {
        matches!(self, TypedOp::SetField { after, .. } if matches!(after.name(), "pages" | "devices" | "names" | "parts"))
    }

    /// The op that creates `object` as the last of its kind in `parent`.
    pub fn create(p: &Project, parent: u64, object: Object) -> TypedOp {
        let index = match &object {
            Object::Page(_) => p.pages.len(),
            o => p.pages.iter().find(|pg| pg.id == parent).map_or(0, |pg| count(pg, o.kind())),
        };
        TypedOp::Create { at: Place { parent, index }, object }
    }

    /// The op that deletes object `id`; `None` when there is none.
    pub fn delete(p: &Project, id: u64) -> Option<TypedOp> {
        find(p, id).map(|(at, object)| TypedOp::Delete { at, object })
    }

    /// The op that sets a field of the project, now `before`, to `after`.
    pub fn set_field(before: FieldValue, after: FieldValue) -> TypedOp {
        TypedOp::SetField { before: std::sync::Arc::new(before), after: std::sync::Arc::new(after) }
    }

    /// The op that sets a property to `after`; `None` when there is no such object.
    pub fn set(p: &Project, object: u64, prop: PropRef, after: Value) -> Option<TypedOp> {
        let before = prop.get(p, object)?;
        let page = if prop.kind() == ObjectKind::Page { PROJECT } else { p.pages.iter().find(|pg| pg.symbols.iter().any(|s| s.id == object))?.id };
        Some(TypedOp::SetProp { object, page, prop, before, after })
    }

    pub fn inverse(&self) -> TypedOp {
        match self {
            TypedOp::Create { at, object } => TypedOp::Delete { at: *at, object: object.clone() },
            TypedOp::Delete { at, object } => TypedOp::Create { at: *at, object: object.clone() },
            TypedOp::SetProp { object, page, prop, before, after } => TypedOp::SetProp { object: *object, page: *page, prop: *prop, before: after.clone(), after: before.clone() },
            TypedOp::Update { object, page, before, after } => TypedOp::Update { object: *object, page: *page, before: after.clone(), after: before.clone() },
            TypedOp::Move { object, from, to } => TypedOp::Move { object: *object, from: *to, to: *from },
            TypedOp::Reorder { object, parent, from, to } => TypedOp::Reorder { object: *object, parent: *parent, from: *to, to: *from },
            TypedOp::Device { tag, id, before, after } => TypedOp::Device { tag: tag.clone(), id: *id, before: after.clone(), after: before.clone() },
            TypedOp::DeviceId { tag, before, after } => TypedOp::DeviceId { tag: tag.clone(), before: *after, after: *before },
            TypedOp::RenameDevice { id, before, after } => TypedOp::RenameDevice { id: *id, before: after.clone(), after: before.clone() },
            TypedOp::PartRow { at, before, after } => TypedOp::PartRow { at: *at, before: after.clone(), after: before.clone() },
            TypedOp::SetField { before, after } => TypedOp::SetField { before: after.clone(), after: before.clone() },
            TypedOp::RenameSegment { id, before, after } => TypedOp::RenameSegment { id: *id, before: after.clone(), after: before.clone() },
            TypedOp::ForeignKey { system, foreign, before, after } => TypedOp::ForeignKey { system: system.clone(), foreign: foreign.clone(), before: *after, after: *before },
            TypedOp::Allocate { group, scope, value, before, after } => TypedOp::Allocate { group: group.clone(), scope: scope.clone(), value: value.clone(), before: *after, after: *before },
        }
    }

    pub fn apply(&self, p: &mut Project) -> Result<(), EngineError> {
        match self {
            TypedOp::Create { at, object } => insert(p, *at, object),
            TypedOp::Delete { at, object } => remove(p, *at, object),
            TypedOp::SetProp { object, prop, before, after, .. } => {
                match prop.get(p, *object) {
                    None => return Err(EngineError::Missing(*object)),
                    Some(now) if now != *before => return Err(EngineError::Stale(format!("{prop:?} of object {object}"))),
                    Some(_) => {}
                }
                prop.set(p, *object, after)
            }
            TypedOp::Update { object, before, after, .. } => {
                if before.id() != *object || after.id() != *object || before.kind() != after.kind() {
                    return Err(EngineError::Invalid(format!("update of object {object} must keep its id and kind")));
                }
                if let (Object::Page(b), Object::Page(a)) = (before, after) {
                    // The fields of a page (`engine::diff` keeps its objects as they are): swapped in place,
                    // without checking the ids of every object it holds against the project.
                    let pg = p.pages.iter_mut().find(|pg| pg.id == *object).ok_or(EngineError::Missing(*object))?;
                    if *pg != **b {
                        return Err(EngineError::Stale(format!("page {object}")));
                    }
                    *pg = (**a).clone();
                    return Ok(());
                }
                let (at, _) = find(p, *object).ok_or(EngineError::Missing(*object))?;
                // The insert after the remove fails only for an id held twice: refused before anything changes.
                if id_count(p, *object) != 1 {
                    return Err(EngineError::Invalid(format!("object {object} exists already")));
                }
                remove(p, at, before)?;
                insert(p, at, after)
            }
            TypedOp::Move { object, from, to } => {
                if from.parent == to.parent {
                    return Err(EngineError::Invalid("move within a parent is a reorder".into()));
                }
                relocate(p, *object, *from, *to)
            }
            TypedOp::Reorder { object, parent, from, to } => {
                let (at, _) = find(p, *object).ok_or(EngineError::Missing(*object))?;
                if at.parent != *parent || at.index != *from {
                    return Err(EngineError::Stale(format!("place of object {object}")));
                }
                // The target index counts after the object left its place.
                relocate(p, *object, at, Place { parent: *parent, index: *to })
            }
            TypedOp::Device { tag, before, after, .. } => super::tables::set_device(p, tag, before, after),
            TypedOp::DeviceId { tag, before, after } => super::tables::set_device_id(&mut p.names, tag, *before, *after).map(|()| p.adopt_device_id(tag)),
            TypedOp::ForeignKey { system, foreign, before, after } => super::tables::set_foreign_key(&mut p.foreign_keys, system, foreign, *before, *after),
            TypedOp::Allocate { group, scope, before, after, .. } => {
                // An op written while the counter was kept under the text of its structure names it so; the
                // counter may be under the ids of the rows now.
                let scope = &match crate::model::allocation::scope_by_ids(&p.structures, scope) {
                    Some(by_id) if p.numbering.counter(group, scope) != *before => by_id,
                    _ => scope.clone(),
                };
                if p.numbering.counter(group, scope) != *before {
                    return Err(EngineError::Stale(format!("counter {scope} of {group}")));
                }
                p.numbering.set_counter(group, scope, *after);
                Ok(())
            }
            TypedOp::RenameDevice { id, before, after } => super::tables::rename_device(&mut p.devices, &mut p.names, *id, before, after).map(|()| p.adopt_device_id(after)),
            TypedOp::PartRow { at, before, after } => super::tables::set_part(p, *at, before, after),
            TypedOp::SetField { before, after } => {
                if before.name() != after.name() {
                    return Err(EngineError::Invalid(format!("field {} cannot become field {}", before.name(), after.name())));
                }
                if !before.is_in(p) {
                    return Err(EngineError::Stale(before.name().into()));
                }
                after.put(p);
                // A whole table comes back with the ids it was captured under, which a row added by its tag alone does not have yet.
                // The texts of the pages are not touched by a names op (the ops of a step are checked one
                // after the other against the texts they captured): a symbol set by text binds to its row,
                // one bound to a row that changed keeps its id, and [`Project::settle_device_refs`] at the
                // end of the step makes the row decide the text. Only the holders of the pages put are bound by
                // text: those of another field whose texts are behind a names op of the step keep their ids. A
                // text the step set binds against the names it ends with ([`Project::bind_step`]): a later names
                // op may give its tag another id. The layout, the harnesses and the field come after the names in
                // a step, so on undo they are back before them: their ids are kept, not looked up by text against
                // names not yet restored.
                match after.name() {
                    "pages" => p.bind_devices_of("pages"),
                    "names" | "cables" | "layout" | "harnesses" | "field" | "pct_loops" | "electrical" | "review" | "inspection" | "fluid" | "plc" | "simulation" | "wiring_marks" => p.bind_unbound_devices(),
                    _ => {}
                }
                if matches!(after.name(), "devices" | "strips" | "plugs" | "plc_cards" | "names") {
                    p.adopt_device_ids();
                }
                Ok(())
            }
            TypedOp::RenameSegment { id, before, after } => p.rename_level(*id, before, after).map_err(|e| match e {
                RenameError::Missing => EngineError::Missing(*id),
                RenameError::Stale => EngineError::Stale(format!("segment {id}")),
                RenameError::Invalid => EngineError::Invalid(format!("segment {id} cannot be renamed to {after}: the name is in use or the rows are not in order")),
            }),
        }
    }

    /// Ids of the objects the op touches (and, for what it creates or deletes, the page or project it sits in).
    pub fn objects(&self) -> Vec<u64> {
        match self {
            TypedOp::Create { at, object } | TypedOp::Delete { at, object } => vec![object.id(), at.parent],
            TypedOp::SetProp { object, page, .. } => vec![*object, *page],
            TypedOp::Update { object, page, .. } => vec![*object, *page],
            TypedOp::Move { object, from, to } => vec![*object, from.parent, to.parent],
            TypedOp::Reorder { object, parent, .. } => vec![*object, *parent],
            TypedOp::Device { .. } | TypedOp::DeviceId { .. } | TypedOp::RenameDevice { .. } | TypedOp::PartRow { .. } | TypedOp::SetField { .. } | TypedOp::RenameSegment { .. } | TypedOp::ForeignKey { .. } | TypedOp::Allocate { .. } => Vec::new(),
        }
    }
}

/// The kinds drawn on a page (`page_graphics`): a search by id skips a page on disk whose
/// drawing does not hold the id ([`Page::may_hold_drawn`]) instead of loading it.
fn drawn(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Shape | ObjectKind::Dimension | ObjectKind::Image | ObjectKind::RefDrawing)
}

/// Refuses a change of an object drawn on a page whose graphics file cannot be read: the file is
/// never written, the change would be lost.
fn readable(pg: &Page, kind: ObjectKind) -> Result<(), EngineError> {
    if drawn(kind) {
        pg.graphics_checked().map_err(EngineError::Invalid)?;
    }
    Ok(())
}

fn count(pg: &Page, kind: ObjectKind) -> usize {
    match kind {
        ObjectKind::Page => 0,
        ObjectKind::Symbol => pg.symbols.len(),
        ObjectKind::Wire => pg.wires.len(),
        ObjectKind::Text => pg.texts.len(),
        ObjectKind::Shape => pg.drawn_counts()[0],
        ObjectKind::Dimension => pg.drawn_counts()[1],
        ObjectKind::Image => pg.drawn_counts()[2],
        ObjectKind::RefDrawing => pg.drawn_counts()[3],
        ObjectKind::ConnDef => pg.conn_defs.len(),
        ObjectKind::CableDef => pg.cable_defs.len(),
        ObjectKind::Junction => pg.junctions.len(),
        ObjectKind::StructureBox => pg.structure_boxes.len(),
        ObjectKind::MacroBox => pg.macro_boxes.len(),
        ObjectKind::Region => pg.regions.len(),
    }
}
