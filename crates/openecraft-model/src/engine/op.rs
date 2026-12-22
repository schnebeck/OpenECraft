//! Operations: typed ones (`object.rs`), and the changes of the whole project (rebase, replace).

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::model::*;

use super::object::{PropRef, TypedOp, PROJECT};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// A change made to the project and to every step of the history alike (what other
    /// users of a shared project did): the steps are rewritten, none is undone across it.
    Rebase(Box<Patch>),
    /// The whole project was replaced (opened, loaded again): nothing is undone across it,
    /// so the log holds it as the first entry. It carries no patch (a diff of two whole
    /// projects would cost time and keep the old one alive); nothing applies or undoes it.
    ReplaceProject,
    /// A typed operation over objects addressed by their hidden id.
    Typed(TypedOp),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EngineError {
    /// The field is not what the op expects (changed by someone else).
    Stale(String),
    /// No object has this id.
    Missing(u64),
    /// The op cannot be applied to this project whatever it holds (a clash of ids, a place that is not there, a value of the wrong type).
    Invalid(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            EngineError::Stale(n) => write!(f, "project field {n} changed meanwhile"),
            EngineError::Missing(id) => write!(f, "object {id} does not exist"),
            EngineError::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for EngineError {}

/// One changed top-level field of the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Shared, so that a transaction, its inverse and its log entries hold each value once.
    pub before: Arc<FieldValue>,
    pub after: Arc<FieldValue>,
}

impl Change {
    /// Name of the changed project field.
    pub fn field(&self) -> &'static str {
        self.after.name()
    }
}

/// The changed top-level fields of a project, with their old and new values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub changes: Vec<Change>,
}

/// The one list of the fields of `Project` with their types (all but `id_floor` and
/// `symbol_cache`, whose `PartialEq` is always true, as `history.rs` relies on). It makes
/// `FieldValue`, a field's value with its own type: nothing passes through serde on the
/// way, so runtime data such as `PageTable::targets` survives. The destructuring has no
/// `..`, so a new model field does not compile until it is listed here.
macro_rules! project_fields {
    ($($f:ident: $t:ty),* $(,)?) => {
        // Variants are the project's own fields, sized as they are; each value lives in a patch only.
        #[allow(non_camel_case_types, clippy::large_enum_variant)]
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub enum FieldValue {
            $($f($t)),*
        }

        impl FieldValue {
            pub fn name(&self) -> &'static str {
                match self { $(FieldValue::$f(_) => stringify!($f)),* }
            }

            /// The value of the same field of `p` now.
            pub fn current(&self, p: &Project) -> FieldValue {
                match self { $(FieldValue::$f(_) => FieldValue::$f(p.$f.clone())),* }
            }

            /// Whether `self` and `other` hold the same value, a cable length, a number of a harness, a frame measure or a
            /// value of the buildings that is not a number too (`==` never finds such a value equal to itself).
            pub fn same(&self, other: &FieldValue) -> bool {
                match (self, other) {
                    (FieldValue::cables(a), FieldValue::cables(b)) => Cable::same_list(a, b),
                    (FieldValue::harnesses(a), FieldValue::harnesses(b)) => harness::Harness::same_list(a, b),
                    (FieldValue::forms(a), FieldValue::forms(b)) => a.same(b),
                    (FieldValue::layout(a), FieldValue::layout(b)) => a.same(b),
                    (FieldValue::review(a), FieldValue::review(b)) => a.same(b),
                    (FieldValue::property_db(a), FieldValue::property_db(b)) => a.same(b),
                    (FieldValue::field(a), FieldValue::field(b)) => a.same(b),
                    _ => self == other,
                }
            }

            pub(super) fn is_in(&self, p: &Project) -> bool {
                // A cable length, a number of a harness, a frame measure or a value of the buildings that is not a number is
                // never `==` to itself.
                if let FieldValue::cables(v) = self {
                    return Cable::same_list(&p.cables, v);
                }
                if let FieldValue::harnesses(v) = self {
                    return harness::Harness::same_list(&p.harnesses, v);
                }
                if let FieldValue::forms(v) = self {
                    return p.forms.same(v);
                }
                if let FieldValue::layout(v) = self {
                    return p.layout.same(v);
                }
                if let FieldValue::review(v) = self {
                    return p.review.same(v);
                }
                if let FieldValue::property_db(v) = self {
                    return p.property_db.same(v);
                }
                if let FieldValue::field(v) = self {
                    return p.field.same(v);
                }
                match self { $(FieldValue::$f(v) => p.$f == *v),* }
            }

            pub(super) fn put(&self, p: &mut Project) {
                match self { $(FieldValue::$f(v) => p.$f = v.clone()),* }
            }
        }

        /// The changed fields of `b` against `a`, in the order of the list.
        fn changed(a: &Project, b: &Project) -> Vec<Change> {
            let Project { $($f: _,)* id_floor: _, symbol_cache: _, function_places: _, stored_names: _ } = a;
            let mut out = Vec::new();
            $(if a.$f != b.$f && !same_floats(stringify!($f), a, b) {
                out.push(Change { before: Arc::new(FieldValue::$f(a.$f.clone())), after: Arc::new(FieldValue::$f(b.$f.clone())) });
            })*
            out
        }

        /// [`changed`] without the pages, device rows, device ids and parts (which [`TypedOp`] has ops of its own for):
        /// their values are not cloned.
        pub fn changed_beside_objects(a: &Project, b: &Project) -> Vec<Change> {
            let mut out = Vec::new();
            $(if !matches!(stringify!($f), "pages" | "devices" | "names" | "parts") && (a.$f != b.$f || given(stringify!($f), a, b)) && !same_floats(stringify!($f), a, b) {
                out.push(Change { before: Arc::new(FieldValue::$f(a.$f.clone())), after: Arc::new(FieldValue::$f(b.$f.clone())) });
            })*
            out
        }
    };
}

/// Whether the field named `f` is the counters and `b` gave values automatically that `a` did not (the counters may
/// stay where they were: a gap filled, a tag of its own).
fn given(f: &str, a: &Project, b: &Project) -> bool {
    f == "numbering" && a.numbering.given != b.numbering.given
}

/// Whether the field named `f` is the cables, the harnesses, the forms, the field wiring, the layout, the review or the
/// property library and `a` and `b` hold the same ones: a cable length, a harness length or topology position, a measure
/// of a plot frame or the route network, a value of the buildings, a position of the review or a placement that is not
/// a number is never `==` to itself.
fn same_floats(f: &str, a: &Project, b: &Project) -> bool {
    match f {
        "cables" => Cable::same_list(&a.cables, &b.cables),
        "harnesses" => harness::Harness::same_list(&a.harnesses, &b.harnesses),
        "forms" => a.forms.same(&b.forms),
        "field" => a.field.same(&b.field),
        "layout" => a.layout.same(&b.layout),
        "review" => a.review.same(&b.review),
        "property_db" => a.property_db.same(&b.property_db),
        _ => false,
    }
}

project_fields!(
    format: crate::model::FileFormat,
    info: ProjectInfo,
    pages: Vec<Page>,
    sections: Vec<Section>,
    parts: Vec<Part>,
    import_sources: BTreeMap<String, openecraft_parts::Shared<serde_json::Value>>,
    foreign_keys: foreign_keys::ForeignKeys,
    devices: ByDevice<DeviceData>,
    layout: Layout,
    cables: Vec<Cable>,
    wire_numbering: WireNumbering,
    device_tags: crate::model::allocation::DeviceTags,
    numbering: crate::model::allocation::Numbering,
    potentials: Vec<potentials::PotentialDef>,
    wire_defaults: potentials::WireDefaults,
    connection_classes: Vec<potentials::ConnectionClass>,
    wire_colors: bool,
    wire_settings: WireSettings,
    strips: ByDevice<StripData>,
    plugs: ByDevice<plugs::PlugData>,
    plc_cards: ByDevice<PlcCard>,
    plc: plc_hw::Hardware,
    revisions: Vec<revision::Revision>,
    harnesses: Vec<harness::Harness>,
    symbols: symlib::SymbolList,
    forms: forms::Forms,
    report_blocks: Vec<report_blocks::ReportBlock>,
    configuration: config::Configuration,
    template: project_template::TemplateDefinition,
    marking: marking::Settings,
    fluid: fluid::FluidSettings,
    pct_loops: Vec<process::PctLoop>,
    languages: translation::Languages,
    wiring_marks: Vec<wiring::WiringMark>,
    mounting_marks: Vec<mounting::MountingMark>,
    preplanning: preplanning::Preplanning,
    structures: structure::Structures,
    page_templates: Vec<page_templates::PageTemplate>,
    page_types: Vec<crate::model::page_types::PageType>,
    layers: Vec<graphics::Layer>,
    line_types: Vec<graphics::LineTypeDef>,
    plot_table: Option<graphics::PlotTable>,
    default_layers: graphics::DefaultLayers,
    workflow: revision::Workflow,
    baselines: Vec<compare::Baseline>,
    review: review::Review,
    inspection: inspection::Inspection,
    electrical: electrical::Electrical,
    grid: grid::Grid,
    property_db: properties::Library,
    accept_properties_from_macros: properties::AcceptProperties,
    field: field::Field,
    subprojects: subproject::Subprojects,
    model_options: options::ModelOptions,
    xref: CrossRefs,
    check_settings: checks::CheckSettings,
    revision_marking: revision_style::RevisionMarking,
    protection: crate::model::protection::Protections,
    integration: integration::Integration,
    clients: crate::objectid::Clients,
    names: crate::model::name_table::NameTable,
    library_ids: BTreeMap<String, BTreeMap<String, String>>,
    standards: crate::model::standards::Standards,
    property_rows: crate::model::prop_rows::PropRows,
    simulation: crate::model::simulation::Simulation,
    extra: crate::model::extra::Extra,
    next_id: u64,
    client: u16,
);

/// The typed ops of the changed fields beside the objects: the foreign keys key by key
/// ([`TypedOp::ForeignKey`]), the counters by value given ([`TypedOp::Allocate`]), every other field whole ([`TypedOp::SetField`]).
pub(super) fn beside_ops(changes: Vec<Change>) -> impl Iterator<Item = TypedOp> {
    changes.into_iter().flat_map(|c| match (&*c.before, &*c.after) {
        (FieldValue::foreign_keys(a), FieldValue::foreign_keys(b)) => super::tables::foreign_key_ops(a, b),
        (FieldValue::numbering(a), FieldValue::numbering(b)) => super::tables::numbering_ops(a, b),
        _ => vec![TypedOp::SetField { before: c.before, after: c.after }],
    })
}

impl Patch {
    /// The patch from `before` to `after`; `None` exactly when the projects are equal.
    pub fn between(before: &Project, after: &Project) -> Option<Patch> {
        let changes = changed(before, after);
        (!changes.is_empty()).then_some(Patch { changes })
    }

    pub fn inverse(&self) -> Patch {
        Patch { changes: self.changes.iter().rev().map(|c| Change { before: Arc::clone(&c.after), after: Arc::clone(&c.before) }).collect() }
    }

    fn apply(&self, p: &mut Project) -> Result<(), EngineError> {
        // Every field once (as `between` makes them): all are checked first, so a failure changes nothing.
        if let Some(c) = self.changes.iter().find(|c| !c.before.is_in(p)) {
            return Err(EngineError::Stale(c.field().into()));
        }
        self.changes.iter().for_each(|c| c.after.put(p));
        if self.changes.iter().any(|c| matches!(c.field(), "pages" | "layout" | "harnesses" | "field" | "names" | "cables" | "pct_loops" | "electrical" | "review" | "inspection" | "fluid" | "plc" | "simulation" | "wiring_marks")) {
            p.settle_device_refs();
        }
        Ok(())
    }
}

/// What the end of a step binds again: the tags a names op of `ops` gave another id ([`TypedOp::DeviceId`],
/// [`TypedOp::RenameDevice`], the names field) and the symbols whose text an op of `ops` set (`None`: every
/// symbol, the pages were set whole). A text set binds against the names as they are then, and the names
/// ops of the step may come after it (two tags swapped through a third). A symbol whose text the step did
/// not set keeps its id: the row decides its text ([`Project::settle_device_refs`]).
pub fn renamed(ops: &[Op]) -> (HashSet<&str>, Option<HashSet<u64>>) {
    let (mut tags, mut symbols) = (HashSet::new(), Some(HashSet::new()));
    for op in ops {
        match op {
            Op::Typed(TypedOp::DeviceId { tag, after: Some(_), .. } | TypedOp::RenameDevice { after: tag, .. }) => {
                tags.insert(tag.as_str());
            }
            Op::Typed(TypedOp::SetProp { object, prop: PropRef::SymbolTag, .. }) => {
                if let Some(ids) = &mut symbols {
                    ids.insert(*object);
                }
            }
            Op::Typed(TypedOp::SetField { before, after }) => match (&**before, &**after) {
                (FieldValue::names(old), FieldValue::names(new)) => tags.extend(new.into_iter().filter(|(t, id)| old.get(t.as_str()) != Some(*id)).map(|(t, _)| t.as_str())),
                (_, FieldValue::pages(_)) => symbols = None,
                _ => {}
            },
            _ => {}
        }
    }
    (tags, symbols)
}

/// Whether `op` changes what pages hold, or their properties, and nothing beside them (no page added, removed or moved).
pub fn on_page(op: &Op) -> bool {
    match op {
        Op::Typed(TypedOp::Create { at, .. } | TypedOp::Delete { at, .. }) => at.parent != PROJECT,
        Op::Typed(TypedOp::SetProp { .. } | TypedOp::Update { .. }) => true,
        Op::Typed(TypedOp::Move { from, to, .. }) => from.parent != PROJECT && to.parent != PROJECT,
        Op::Typed(TypedOp::Reorder { parent, .. }) => *parent != PROJECT,
        _ => false,
    }
}

impl Project {
    /// Binds the symbols whose text the ops `ops` of a step set and that show a tag they gave another id
    /// to the device it names now ([`renamed`]): one walk over the symbols, however many devices the step renamed.
    pub(crate) fn bind_step(&mut self, ops: &[Op]) {
        let (tags, symbols) = renamed(ops);
        self.bind_shown(&tags, symbols.as_ref());
    }

    /// Applies the ops of a step in order; when one fails, takes back the earlier ones (an op that
    /// fails has changed nothing). Either way the symbols are then bound ([`Project::bind_step`]) and,
    /// where an op reached beyond the pages, settled: whole fields that came back one by one agree on
    /// the texts of the devices only now.
    pub fn apply_step(&mut self, ops: &[Op]) -> Result<(), EngineError> {
        let failed = ops.iter().enumerate().find_map(|(i, op)| op.apply(self).err().map(|e| (i, e)));
        let back: Vec<Op> = failed.as_ref().map_or_else(Vec::new, |(i, _)| ops[..*i].iter().rev().map(Op::inverse).collect());
        back.iter().for_each(|o| _ = o.apply(self));
        let done = if failed.is_some() { &back[..] } else { ops };
        self.bind_step(done);
        if !done.iter().all(on_page) {
            self.settle_device_refs();
        }
        failed.map_or(Ok(()), |(_, e)| Err(e))
    }
}

impl Op {
    pub fn inverse(&self) -> Op {
        match self {
            Op::Rebase(p) => Op::Rebase(Box::new(p.inverse())),
            Op::ReplaceProject => Op::ReplaceProject,
            Op::Typed(t) => Op::Typed(t.inverse()),
        }
    }

    pub fn apply(&self, p: &mut Project) -> Result<(), EngineError> {
        match self {
            Op::Rebase(patch) => patch.apply(p),
            Op::ReplaceProject => Ok(()),
            Op::Typed(t) => t.apply(p),
        }
    }
}

#[cfg(test)]
mod tests;
