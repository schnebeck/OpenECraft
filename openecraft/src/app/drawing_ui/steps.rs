//! What the drawing properties do to the project. The panes draw values on copies and collect [`Step`]s; [`drawing_step`]
//! runs them after the frame: typing, dragging, combos and checkboxes as an edit that stays open (one undo step when the
//! gesture ends), a click as one named undo step.

use super::super::{edit_copy, plugins_ui::run_named};
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{self, EngineError, FieldValue, Object, Op, TypedOp};
use openecraft_core::graphics::{self, DefaultLayers, Layer};
use openecraft_core::model::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::structure;
use openecraft_core::{cabledef, conndef, ops, props, references};
use openecraft_i18n::tr_fmt;
use serde_json::json;

/// A rule of a frame of a drawing property: what to change, as drawn. Rows come with their ids: a row whose id changed
/// since the frame is refused.
pub(in crate::app) enum Step {
    /// An object replaced by `after`, as an edit that stays open (`before` as drawn).
    OpenObject { page: usize, before: Object, after: Object },
    /// A connection definition point replaced; the wires of its connection take its values in the same edit.
    OpenConnDef { page: usize, before: Box<ConnDef>, after: Box<ConnDef> },
    /// The cables after the edit.
    OpenCables(Vec<Cable>),
    /// The layers (the ones only items name defined) after the edit.
    OpenLayers(Vec<Layer>),
    /// The line-type table after the edit.
    OpenLineTypes(Vec<graphics::LineTypeDef>),
    /// The layers new items go onto.
    OpenDefaultLayers(DefaultLayers),
    /// An object replaced by a click, under the name of the click.
    Replace { page: usize, name: &'static str, before: Object, after: Object },
    /// An object replaced by a suggestion of the dictionaries chosen under its text, the translations of `chosen` the
    /// project dictionary has not yet going into it in the same step.
    Suggestion { page: usize, before: Object, after: Object, chosen: openecraft_core::translation::Suggestion },
    /// A new layer with the next free name.
    AddLayer,
    /// The wires of the connection of the point at page row and id take its values again.
    ReapplyConnDef(usize, u64),
    /// A connection definition point in the middle of the wire at page row and id.
    NewConnDef(usize, u64),
    /// The cable definition at page row and id takes the cable (a tag), and its crossed wires get cores of it.
    PickCable(usize, u64, String),
    /// The cores of the cable of the definition at page row and id are numbered after its wires and assigned.
    NumberCores(usize, u64),
    /// The crossed wires of the cable definition at page row and id get cores.
    AssignCrossed(usize, u64),
    /// Side of the texts of interruption points (page row, symbol rows and ids), or with `true` reset to automatic.
    InterruptionSide(usize, Vec<(usize, u64)>, TextSide, bool),
    /// The texts of interruption points turned along their conductor, or horizontal again.
    InterruptionAlong(usize, Vec<(usize, u64)>, bool),
    /// Interruption points made incoming or outgoing in a chain (`Incoming`, `Outgoing`), or with an empty value taken
    /// from their arrows again (page row, symbol rows and ids).
    InterruptionDirection(usize, Vec<(usize, u64)>, String),
    /// The placement scheme (ID or name) placed again at the symbol with the id.
    ApplyScheme(u64, String),
    /// The properties placed at the symbol with the id saved as a scheme of the name.
    SaveScheme(u64, String),
    /// The scheme (empty: none) the default of the symbol kind.
    DefaultScheme(String, String),
    /// The unused scheme removed.
    DropScheme(String),
    /// The settings of a placed property taken over by every scheme that places it.
    TakeSettings(Box<PlacedProp>),
    /// A new cable in the structure.
    NewCable(String),
    /// The device renamed.
    RenameDevice(String, String),
    /// The value of a property (key, value; empty removes it) the region at page row and id gives, through `update_region`.
    RegionValue { page: usize, id: u64, key: String, value: String },
    /// The own value of a property of the symbol of that id (key, value; empty removes it).
    SymbolValue(u64, String, String),
}

/// What a step gives back.
#[derive(Debug, PartialEq)]
pub(in crate::app) enum Done {
    Nothing,
    /// The id of what it made.
    Id(u64),
    /// The tag of what it made.
    Tag(String),
    /// What the wires of a cable definition got (the plan after), a warning when wires stay without a core.
    Assigned(String, bool),
}

/// Whether two drawn values are the same: a number that is no number is never `==` to itself, so such a value is compared
/// by its text (it holds every digit of a float). Values that differ are told apart by `==` alone.
pub(in crate::app) fn same<T: PartialEq + std::fmt::Debug>(a: &T, b: &T) -> bool {
    fn equal<T: PartialEq>(a: &T, b: &T) -> bool {
        a == b
    }
    equal(a, b) || (!equal(a, a) || !equal(b, b)) && format!("{a:?}") == format!("{b:?}")
}

/// The op that replaces the object `before` of the project by `after`. The id must be held once only, by the page row
/// the object was drawn from: with ids that repeat, an edit could land on another object.
fn replace(prj: &Project, page: usize, before: Object, after: Object) -> Result<TypedOp, String> {
    let id = before.id();
    let (at, now) = engine::find(prj, id).ok_or_else(|| EngineError::Missing(id).to_string())?;
    if engine::id_count(prj, id) != 1 || prj.pages.get(page).map(|pg| pg.id) != Some(at.parent) {
        return Err(EngineError::Invalid(format!("object {id} is not the only one with its id on the page")).to_string());
    }
    if !same(&now, &before) {
        return Err(EngineError::Stale(format!("object {id}")).to_string());
    }
    Ok(TypedOp::Update { object: id, page: at.parent, before, after })
}

fn open(session: &mut Session, ops: Vec<TypedOp>) -> Result<(), String> {
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// The row of `page` with the object `id` of the list `list` picks, as drawn.
fn check<'a, T>(prj: &'a Project, page: usize, id: u64, list: impl Fn(&'a Page) -> &'a [T], of: impl Fn(&T) -> u64) -> Result<&'a T, String> {
    prj.pages.get(page).and_then(|pg| list(pg).iter().find(|x| of(x) == id)).ok_or_else(|| EngineError::Missing(id).to_string())
}

/// The symbols at the rows of the page, which must still hold the ids.
fn symbol_ids(prj: &Project, page: usize, rows: &[(usize, u64)]) -> Result<Vec<u64>, String> {
    let pg = prj.pages.get(page).ok_or_else(|| EngineError::Missing(0).to_string())?;
    rows.iter().map(|&(i, id)| pg.symbols.get(i).filter(|s| s.id == id).map(|s| s.id).ok_or_else(|| EngineError::Missing(id).to_string())).collect()
}

/// The full name of the page at the row `page`, as the commands take it: it must name that page and no other.
fn page_name(prj: &Project, page: usize) -> Result<String, String> {
    let pg = prj.pages.get(page).ok_or_else(|| EngineError::Missing(0).to_string())?;
    let full = structure::page_full_name(pg);
    if structure::find_page(prj, &full) != Ok(Some(page)) {
        return Err(tr_fmt!("Page name {} is used more than once: cross references are ambiguous", full));
    }
    Ok(full)
}

/// The point `before` as drawn replaced by `after`, and the wires of its connection take its values but the number (read from the point), as an open edit.
fn open_conn_def(session: &mut Session, page: usize, before: &ConnDef, after: &ConnDef) -> Result<(), String> {
    let prj: &Project = &session.prj;
    let now = check(prj, page, before.id, |pg| pg.conn_defs.as_slice(), |c| c.id)?;
    if !same(now, before) {
        return Err(EngineError::Stale(format!("connection definition {}", before.id)).to_string());
    }
    let mut next = prj.clone();
    if let Some(c) = next.pages[page].conn_defs.iter_mut().find(|c| c.id == before.id) {
        *c = after.clone();
    }
    let open_net = Netlist::build(&next, false);
    conndef::apply(&mut next, &open_net, page, after.id);
    let ops = engine::diff(prj, &next);
    open(session, ops)
}

/// The line-type table `after` as an open edit: each changed row is defined as by `set_line_type`, checked, and the
/// shapes and layers that use it take the look of older versions anew.
fn open_line_types(session: &mut Session, after: Vec<graphics::LineTypeDef>) -> Result<(), String> {
    let mut next = session.prj.clone();
    for def in after.into_iter().filter(|t| !session.prj.line_types.contains(t)) {
        graphics::define_line_type(&mut next, def)?;
    }
    let ops = engine::diff(&session.prj, &next);
    open(session, ops)
}

/// What the cable definition `id` assigned: the plan after, as the text to show and whether wires stay without a core.
fn assignment(prj: &Project, page: usize, id: u64) -> Done {
    let Some(def) = prj.pages[page].cable_defs.iter().find(|c| c.id == id) else { return Done::Nothing };
    let result = cabledef::plan(prj, page, def.a, def.b, &def.cable);
    Done::Assigned(result.summary(), result.unassigned() > 0)
}

/// The interruption points at the rows of the page made incoming or outgoing in a chain, or with an empty `direction`
/// taken from their arrows again, as one undo step.
fn set_interruption_direction(session: &mut Session, page: usize, rows: &[(usize, u64)], direction: &str) -> Result<(), String> {
    edit_copy(session, "set_interruption_direction", |prj| {
        for id in symbol_ids(prj, page, rows)? {
            openecraft_core::properties::put(prj, &openecraft_core::properties::Object::Function(id), references::DIRECTION_PROPERTY, direction);
        }
        Ok(())
    })
}

/// Runs the step of a frame. Open edits change nothing when what they ask is what the project holds already; a step
/// that fails changes nothing and gives the reason.
#[allow(clippy::too_many_lines)]
pub(in crate::app) fn drawing_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Done, String> {
    match step {
        Step::OpenObject { page, before, after } => {
            if !same(&before, &after) {
                let op = replace(&session.prj, page, before, after)?;
                open(session, vec![op])?;
            }
            Ok(Done::Nothing)
        }
        Step::OpenConnDef { page, before, after } => {
            if !same(&before, &after) {
                open_conn_def(session, page, &before, &after)?;
            }
            Ok(Done::Nothing)
        }
        Step::OpenCables(after) => {
            openecraft_panes::app::cables_ui::open_cables(session, after)?;
            Ok(Done::Nothing)
        }
        Step::OpenLayers(after) => {
            if !same(&session.prj.layers, &after) {
                let op = TypedOp::set_field(FieldValue::layers(session.prj.layers.clone()), FieldValue::layers(after));
                open(session, vec![op])?;
            }
            Ok(Done::Nothing)
        }
        Step::OpenLineTypes(after) => open_line_types(session, after).map(|_| Done::Nothing),
        Step::OpenDefaultLayers(after) => {
            if !same(&session.prj.default_layers, &after) {
                let op = TypedOp::set_field(FieldValue::default_layers(session.prj.default_layers.clone()), FieldValue::default_layers(after));
                open(session, vec![op])?;
            }
            Ok(Done::Nothing)
        }
        Step::Replace { page, name, before, after } => {
            session.edit_typed(engine::Origin::Editor, name, |prj| Ok(vec![replace(prj, page, before, after)?]))?;
            Ok(Done::Nothing)
        }
        Step::Suggestion { page, before, after, chosen } => {
            session.edit_typed(engine::Origin::Editor, "take_translation_suggestion", |prj| {
                let mut ops = vec![replace(prj, page, before, after)?];
                let mut taken = prj.languages.clone();
                if openecraft_core::translation::take(&mut taken, &chosen) > 0 {
                    ops.push(TypedOp::set_field(FieldValue::languages(prj.languages.clone()), FieldValue::languages(taken)));
                }
                Ok(ops)
            })?;
            Ok(Done::Nothing)
        }
        Step::AddLayer => {
            edit_copy(session, "add_layer", |prj| {
                let mut n = 1;
                while graphics::layer_names(prj).contains(&tr_fmt!("Layer {}", n)) {
                    n += 1;
                }
                prj.layers.push(Layer::new(&tr_fmt!("Layer {}", n)));
                Ok(())
            })?;
            Ok(Done::Nothing)
        }
        Step::ReapplyConnDef(page, id) => {
            edit_copy(session, "reapply_connection_definition", |prj| {
                check(prj, page, id, |pg| pg.conn_defs.as_slice(), |c| c.id)?;
                let open_net = Netlist::build(prj, false);
                conndef::apply(prj, &open_net, page, id);
                Ok(())
            })?;
            Ok(Done::Nothing)
        }
        Step::NewConnDef(page, wire) => {
            let pg = session.prj.pages.get(page).ok_or_else(|| EngineError::Missing(wire).to_string())?;
            let w = pg.wires.iter().find(|w| w.id == wire).ok_or_else(|| EngineError::Missing(wire).to_string())?;
            let args = json!({ "page": page_name(&session.prj, page)?, "x": (w.a.x + w.b.x) / 2.0, "y": (w.a.y + w.b.y) / 2.0 });
            let answer = run_named(session, plugins, "add_connection_definition", args)?;
            Ok(Done::Id(answer["id"].as_u64().unwrap_or_default()))
        }
        Step::PickCable(page, id, tag) => {
            edit_copy(session, "pick_cable_of_definition", |prj| {
                check(prj, page, id, |pg| pg.cable_defs.as_slice(), |c| c.id)?;
                if let Some(def) = prj.pages[page].cable_defs.iter_mut().find(|c| c.id == id) {
                    def.set_cable(tag);
                }
                cabledef::apply(prj, page, id);
                Ok(())
            })?;
            Ok(assignment(&session.prj, page, id))
        }
        Step::NumberCores(page, id) => {
            edit_copy(session, "number_cable_cores", |prj| {
                let def = check(prj, page, id, |pg| pg.cable_defs.as_slice(), |c| c.id)?.clone();
                let n = cabledef::crossed_wires(&prj.pages[page], def.a, def.b).len().max(1);
                let cable = prj.cables.iter_mut().find(|c| c.tag == def.cable).ok_or_else(|| tr_fmt!("No cable {}", def.cable))?;
                cable.cores = cabledef::numbered_cores(n, true);
                cabledef::apply(prj, page, id);
                Ok(())
            })?;
            Ok(assignment(&session.prj, page, id))
        }
        Step::AssignCrossed(page, id) => {
            check(&session.prj, page, id, |pg| pg.cable_defs.as_slice(), |c| c.id)?;
            let name = page_name(&session.prj, page)?;
            run_named(session, plugins, "apply_cable_definition", json!({ "page": name, "id": id }))?;
            Ok(assignment(&session.prj, page, id))
        }
        Step::InterruptionSide(page, rows, side, reset) => {
            let ids = symbol_ids(&session.prj, page, &rows)?;
            let mut args = json!({ "page": page_name(&session.prj, page)?, "ids": ids, "side": side.code() });
            if reset {
                args["along"] = false.into();
            }
            run_named(session, plugins, "place_interruption_texts", args)?;
            Ok(Done::Nothing)
        }
        Step::InterruptionAlong(page, rows, along) => {
            let ids = symbol_ids(&session.prj, page, &rows)?;
            run_named(session, plugins, "place_interruption_texts", json!({ "page": page_name(&session.prj, page)?, "ids": ids, "along": along }))?;
            Ok(Done::Nothing)
        }
        Step::InterruptionDirection(page, rows, direction) => {
            set_interruption_direction(session, page, &rows, &direction)?;
            Ok(Done::Nothing)
        }
        Step::ApplyScheme(id, name) => {
            run_named(session, plugins, "apply_property_scheme", json!({ "name": name, "ids": [id] }))?;
            Ok(Done::Nothing)
        }
        Step::SaveScheme(id, name) => {
            run_named(session, plugins, "save_property_scheme", json!({ "name": name, "id": id }))?;
            Ok(Done::Nothing)
        }
        Step::DefaultScheme(symbol, scheme) => {
            run_named(session, plugins, "set_default_property_scheme", json!({ "symbol": symbol, "scheme": scheme }))?;
            Ok(Done::Nothing)
        }
        Step::DropScheme(name) => {
            edit_copy(session, "remove_property_scheme", |prj| {
                props::remove_scheme(prj, &name);
                Ok(())
            })?;
            Ok(Done::Nothing)
        }
        Step::TakeSettings(from) => {
            edit_copy(session, "apply_settings_to_schemes", |prj| props::edit_many(prj, &[], |sc| Ok(props::take_settings(sc, &from))).map(|_| ()))?;
            Ok(Done::Nothing)
        }
        Step::NewCable(structure) => {
            let answer = run_named(session, plugins, "add_cable", json!({ "structure": structure }))?;
            Ok(Done::Tag(answer["cable"].as_str().unwrap_or_default().to_string()))
        }
        Step::RenameDevice(old, new) if old.trim() != old => {
            // A tag stored with spaces is not one the command finds.
            edit_copy(session, "rename_device", |prj| {
                ops::rename_device(prj, &old, &new);
                openecraft_core::netlist::ends::align_routes(prj);
                Ok(())
            })?;
            Ok(Done::Nothing)
        }
        Step::RenameDevice(old, new) => {
            run_named(session, plugins, "rename_device", json!({ "tag": old, "new_tag": new }))?;
            Ok(Done::Nothing)
        }
        Step::RegionValue { page, id, key, value } => region_value(session, plugins, page, id, key, value),
        Step::SymbolValue(id, key, value) => {
            edit_copy(session, "set_property_value", |prj| {
                openecraft_core::properties::put(prj, &openecraft_core::properties::Object::Function(id), &key, &value);
                Ok(())
            })?;
            Ok(Done::Nothing)
        }
    }
}

fn region_value(session: &mut Session, plugins: &Plugins, page: usize, id: u64, key: String, value: String) -> Result<Done, String> {
    check(&session.prj, page, id, |pg| pg.regions.as_slice(), |r| r.id)?;
    // A quantity typed as a bare number is in the unit of its property; the command reads SI (#1211).
    let value = openecraft_core::properties::valid_key(&session.prj, &key).map_or(value.clone(), |d| d.entry_text(&value, &d.unit));
    let args = json!({ "page": page_name(&session.prj, page)?, "id": id, "values": { (key): value } });
    run_named(session, plugins, "update_region", args)?;
    Ok(Done::Nothing)
}

#[cfg(test)]
mod tests;
