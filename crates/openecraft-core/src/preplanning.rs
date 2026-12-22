//! Pre-planning (in the spirit of EPLAN Preplanning): the plant as a tree of segments
//! with the devices planned in them before the schematic exists, segment templates,
//! the power budget per segment, the state of every planned device against the
//! schematic, schematic pages generated from page macros, and the exchange as CSV /
//! Excel.

use crate::index::Index;
use crate::issue::{Issue, Severity};
use crate::macros::MacroLibrary;
use crate::model::Project;
use crate::structure::Dt;
pub use crate::model::preplanning::{DefinitionChild, PlannedDevice, PlanningKind, Preplanning, Segment, SegmentDefinition, SegmentTemplate};
use openecraft_i18n::tr;
use std::collections::{BTreeMap, HashSet};

/// Separator of segment paths in the exchange files.
pub const PATH_SEP: char = '/';

/// Adds a segment below `parent` (0: top level); returns its id.
pub fn add_segment(prj: &mut Project, parent: u64, name: &str) -> u64 {
    let id = prj.new_id();
    prj.preplanning.segments.push(Segment { id, parent, name: name.trim().to_string(), ..Default::default() });
    id
}

pub fn segment(prj: &Project, id: u64) -> Option<&Segment> {
    prj.preplanning.segments.iter().find(|s| s.id == id)
}

pub fn segment_mut(prj: &mut Project, id: u64) -> Option<&mut Segment> {
    prj.preplanning.segments.iter_mut().find(|s| s.id == id)
}

/// The segment and all segments below it.
pub fn subtree(prj: &Project, id: u64) -> Vec<u64> {
    let mut out = vec![id];
    let mut k = 0;
    while k < out.len() {
        let p = out[k];
        out.extend(prj.preplanning.segments.iter().filter(|s| s.parent == p && s.id != p).map(|s| s.id));
        k += 1;
    }
    out
}

/// Removes a segment with everything below it; returns the number of segments removed.
pub fn remove_segment(prj: &mut Project, id: u64) -> usize {
    let gone: HashSet<u64> = subtree(prj, id).into_iter().collect();
    let before = prj.preplanning.segments.len();
    prj.preplanning.segments.retain(|s| !gone.contains(&s.id));
    before - prj.preplanning.segments.len()
}

/// Moves a segment below another one (not below itself or its own children).
pub fn move_segment(prj: &mut Project, id: u64, parent: u64) -> bool {
    if subtree(prj, id).contains(&parent) {
        return false;
    }
    match segment_mut(prj, id) {
        Some(s) => {
            s.parent = parent;
            true
        }
        None => false,
    }
}

/// The segments in tree order with their depth.
pub fn tree(prj: &Project) -> Vec<(usize, &Segment)> {
    fn walk<'a>(all: &'a [Segment], parent: u64, depth: usize, out: &mut Vec<(usize, &'a Segment)>) {
        if depth > 32 {
            return;
        }
        let mut kids: Vec<&Segment> = all.iter().filter(|s| s.parent == parent && s.id != parent).collect();
        kids.sort_by(|a, b| crate::model::natural_cmp(&a.sort_key, &b.sort_key).then_with(|| crate::model::natural_cmp(&a.name, &b.name)));
        for k in kids {
            out.push((depth, k));
            walk(all, k.id, depth + 1, out);
        }
    }
    let all = &prj.preplanning.segments;
    let mut out = Vec::new();
    let ids: HashSet<u64> = all.iter().map(|s| s.id).collect();
    // Segments whose parent is gone count as top level.
    let mut roots: Vec<u64> = all.iter().filter(|s| s.parent != 0 && !ids.contains(&s.parent)).map(|s| s.parent).collect();
    roots.sort_unstable();
    roots.dedup();
    walk(all, 0, 0, &mut out);
    for r in roots {
        walk(all, r, 0, &mut out);
    }
    out
}

/// The path of a segment from the top (`Plant/Area/Unit`).
pub fn path(prj: &Project, id: u64) -> String {
    let mut names = Vec::new();
    let mut at = id;
    for _ in 0..32 {
        let Some(s) = segment(prj, at) else { break };
        names.push(s.name.clone());
        // Parent 0 is the top level, also in a file with a segment of id 0.
        if s.parent == 0 {
            break;
        }
        at = s.parent;
    }
    names.reverse();
    names.join(&PATH_SEP.to_string())
}

/// Function and location of a segment, inherited from its parents where empty.
pub fn structure(prj: &Project, id: u64) -> (String, String) {
    let (mut function, mut location) = (String::new(), String::new());
    let mut at = id;
    for _ in 0..32 {
        let Some(s) = segment(prj, at) else { break };
        if function.is_empty() {
            function = s.function.clone();
        }
        if location.is_empty() {
            location = s.location.clone();
        }
        if s.parent == 0 {
            break;
        }
        at = s.parent;
    }
    (function, location)
}

/// Complete device tag of a planned device (`=A1+L1-M1`).
pub fn full_tag(prj: &Project, seg: u64, d: &PlannedDevice) -> String {
    let (function, location) = structure(prj, seg);
    Dt { function, location, ..Default::default() }.complete(&d.tag)
}

/// Planned power of a segment with everything below it, kW.
pub fn power(prj: &Project, id: u64) -> f32 {
    subtree(prj, id).into_iter().filter_map(|s| segment(prj, s)).flat_map(|s| s.devices.iter()).map(|d| d.power).sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Not in the schematic yet.
    Planned,
    /// In the schematic.
    Engineered,
    /// In the schematic with another part than planned.
    PartDiffers,
    /// Refined into a device that is gone: not made again.
    Gone,
}

impl State {
    pub fn title(self) -> &'static str {
        match self {
            State::Planned => tr("Planned"),
            State::Engineered => tr("Engineered"),
            State::PartDiffers => tr("Part differs"),
            State::Gone => tr("Device gone"),
        }
    }
}

/// The tag of the device a planned device was refined into, while that device exists: it
/// follows a rename of the device.
pub fn refined_tag<'a>(prj: &'a Project, d: &PlannedDevice) -> Option<&'a str> {
    (d.refined != 0).then(|| prj.names.tag_of(d.refined)).flatten()
}

/// Whether the device a planned device was refined into is gone.
pub fn gone(prj: &Project, d: &PlannedDevice) -> bool {
    d.refined != 0 && refined_tag(prj, d).is_none()
}

pub fn state(prj: &Project, idx: &Index, tag: &str, d: &PlannedDevice) -> State {
    let tag = match refined_tag(prj, d) {
        Some(t) => t,
        None if d.refined != 0 => return State::Gone,
        None if idx.devices.contains_key(tag) => tag,
        None => return State::Planned,
    };
    let parts: Vec<&str> = prj.devices.get(tag).map(|dev| dev.parts.iter().map(|r| r.number.as_str()).collect()).unwrap_or_default();
    if !d.part.is_empty() && !parts.is_empty() && !parts.contains(&d.part.as_str()) {
        State::PartDiffers
    } else {
        State::Engineered
    }
}

/// One row of the pre-planning: segment, planned device, complete tag and state.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub segment: u64,
    pub path: String,
    pub device: PlannedDevice,
    pub tag: String,
    pub state: State,
}

pub fn rows(prj: &Project, idx: &Index) -> Vec<Row> {
    let mut out = Vec::new();
    for (_, s) in tree(prj) {
        let path = path(prj, s.id);
        for d in &s.devices {
            let tag = full_tag(prj, s.id, d);
            out.push(Row { segment: s.id, path: path.clone(), state: state(prj, idx, &tag, d), tag, device: d.clone() });
        }
    }
    out
}

/// Adds the devices of a template to a segment (devices with a tag the segment already
/// has are left out); returns the number added.
pub fn apply_template(prj: &mut Project, seg: u64, template: &str) -> Result<usize, String> {
    let t = prj.preplanning.templates.iter().find(|t| t.name == template).cloned().ok_or_else(|| openecraft_i18n::tr_fmt!("No segment template named {}", template))?;
    let s = segment_mut(prj, seg).ok_or_else(|| tr("Unknown segment").to_string())?;
    let mut n = 0;
    for d in t.devices {
        if !s.devices.iter().any(|x| x.tag == d.tag) {
            s.devices.push(unlinked(d));
            n += 1;
        }
    }
    Ok(n)
}

/// A copy of a planned device for a template: no id, no container, no `refines` link.
fn unlinked(d: PlannedDevice) -> PlannedDevice {
    PlannedDevice { id: 0, refined: 0, parent: 0, transfer: 0, macro_key: String::new(), hash: Default::default(), ..d }
}

/// Saves the devices of a segment as a template (replacing one of the same name).
pub fn save_template(prj: &mut Project, seg: u64, name: &str) -> Result<(), String> {
    let s = segment(prj, seg).ok_or_else(|| tr("Unknown segment").to_string())?;
    let devices = s.devices.iter().cloned().map(unlinked).collect();
    let t = SegmentTemplate { name: name.trim().to_string(), description: s.description.clone(), devices };
    prj.preplanning.templates.retain(|x| x.name != t.name);
    prj.preplanning.templates.push(t);
    Ok(())
}

/// Generates a schematic page per planned device of the segment (and below) that has a
/// page macro and is not in the schematic yet. The macro's placeholders get `TAG`,
/// `DESCRIPTION`, `POWER`, `VOLTAGE`, `PART` and `SEGMENT`; the pages get the
/// segment's function and location. A planned device whose tag the macro makes is refined
/// into that device ([`refine`]). Returns the names of the new pages and the macros not
/// found.
pub fn generate(prj: &mut Project, seg: u64, lib: &MacroLibrary) -> (Vec<String>, Vec<String>) {
    let idx = Index::build(prj);
    let mut todo = Vec::new();
    for s in subtree(prj, seg) {
        let Some(segm) = segment(prj, s) else { continue };
        for (i, d) in segm.devices.iter().enumerate().filter(|(_, d)| !d.macro_name.is_empty()) {
            let tag = full_tag(prj, s, d);
            // A refined device that is gone is reported by the check, not made again.
            if !idx.devices.contains_key(&tag) && d.refined == 0 {
                todo.push((s, i, d.clone(), tag));
            }
        }
    }
    let mut made = Vec::new();
    let (mut pages, mut missing) = (Vec::new(), Vec::new());
    for (s, i, d, tag) in todo {
        let Some(m) = lib.get(&d.macro_name).cloned() else {
            if !missing.contains(&d.macro_name) {
                missing.push(d.macro_name.clone());
            }
            continue;
        };
        let values: BTreeMap<String, String> = [
            // The complete tag: the page gets its structure only after the macro is pasted.
            ("TAG", tag.clone()),
            ("DESCRIPTION", d.description.clone()),
            ("POWER", if d.power > 0.0 { format!("{} kW", d.power) } else { String::new() }),
            ("VOLTAGE", d.voltage.clone()),
            ("PART", d.part.clone()),
            ("SEGMENT", path(prj, s)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        crate::macros::import_properties(prj, &m, false);
        let at = crate::macros::insert_page(prj, prj.pages.len().saturating_sub(1), &m, &values);
        let (function, location) = structure(prj, s);
        let pg = &mut prj.pages[at];
        if !function.is_empty() {
            pg.function = function;
        }
        if !location.is_empty() {
            pg.location = location;
        }
        if pg.description.trim().is_empty() {
            pg.description = if d.description.is_empty() { tag.clone() } else { d.description.clone() };
        }
        pages.push(pg.name.clone());
        made.push((s, i, tag, d.macro_name));
    }
    if !made.is_empty() {
        prj.sync_device_ids();
        for (s, i, tag, macro_key) in made {
            refine(prj, s, i, &tag, &macro_key);
        }
    }
    (pages, missing)
}

/// Refines the planned device `i` of segment `seg` into the device `tag` (roadmap 2.28): the
/// planned device keeps its id and records the device's id (`refined`), the transfer, the page
/// macro `macro_key` the device was made from and the hashes of the planning values; the device
/// takes the planned description and part where it has none. Returns false when there is no such
/// device.
pub fn refine(prj: &mut Project, seg: u64, i: usize, tag: &str, macro_key: &str) -> bool {
    let Some(device) = prj.device_id(tag) else { return false };
    let has_id = segment(prj, seg).and_then(|s| s.devices.get(i)).map(|d| d.id != 0);
    let id = match has_id {
        None => return false,
        Some(true) => 0,
        Some(false) => prj.new_id(),
    };
    let Some(d) = segment_mut(prj, seg).and_then(|s| s.devices.get_mut(i)) else { return false };
    if id != 0 {
        d.id = id;
    }
    d.refined = device;
    d.transfer += 1;
    d.macro_key = macro_key.to_string();
    d.hash = TRANSFERRED.iter().map(|p| (p.to_string(), hash(planned_value(d, p)))).collect();
    let (description, part) = (d.description.clone(), d.part.clone());
    let new_row = prj.devices.get(tag).is_none();
    let data = prj.devices.entry(tag.to_string()).or_default();
    if data.description.is_empty() {
        data.description = description;
    }
    if data.parts.is_empty() && data.part.is_empty() && !part.is_empty() {
        data.parts.push(crate::model::PartRef { number: part, ..Default::default() });
    }
    if new_row {
        prj.adopt_device_ids();
    }
    true
}

/// The planning values a refinement transfers to its device.
pub const TRANSFERRED: [&str; 2] = ["description", "part"];

/// FNV-1a hash of a value (stable across versions and platforms).
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn planned_value<'a>(d: &'a PlannedDevice, property: &str) -> &'a str {
    match property {
        "description" => &d.description,
        _ => &d.part,
    }
}

/// The value of a transferred property of the device `tag`: its description, or its first part.
fn device_value(prj: &Project, tag: &str, property: &str) -> String {
    let Some(data) = prj.devices.get(tag) else { return String::new() };
    match property {
        "description" => data.description.clone(),
        _ => data.parts.first().map(|p| p.number.clone()).unwrap_or_else(|| data.part.clone()),
    }
}

fn set_device_value(prj: &mut Project, tag: &str, property: &str, value: &str) {
    let new_row = prj.devices.get(tag).is_none();
    let data = prj.devices.entry(tag.to_string()).or_default();
    match property {
        "description" => data.description = value.to_string(),
        // A part cleared in the planning leaves no part reference without a number.
        _ if value.is_empty() => {
            if data.parts.is_empty() {
                data.part.clear();
            } else {
                data.parts.remove(0);
            }
        }
        _ => match data.parts.first_mut() {
            Some(p) => p.number = value.to_string(),
            None if data.part.is_empty() => data.parts.push(crate::model::PartRef { number: value.to_string(), ..Default::default() }),
            None => data.part = value.to_string(),
        },
    }
    if new_row {
        prj.adopt_device_ids();
    }
}

/// What [`refinement_diff`] proposes for the device of a refined planned device.
#[derive(Clone, Debug, PartialEq)]
pub enum Proposal {
    /// Set `property` of the device from `from` to the planned value `to`. `conflict`: the device's
    /// value was changed by hand since the last transfer; [`apply_refinement_update`] keeps it.
    Set { property: &'static str, from: String, to: String, conflict: bool },
    /// The device it was refined into is gone: reported, not made again.
    Gone,
}

/// The update the planned device `i` of segment `seg` proposes for its device (roadmap 2.28, the
/// query `refinement_diff`): a planning value changed since the last transfer is set where the
/// device still has the value of that transfer, and is a conflict where the device's value was
/// changed by hand. Writes nothing; empty for a planned device that is not refined.
pub fn refinement_diff(prj: &Project, seg: u64, i: usize) -> Vec<Proposal> {
    let Some(d) = segment(prj, seg).and_then(|s| s.devices.get(i)) else { return Vec::new() };
    if d.refined == 0 {
        return Vec::new();
    }
    let Some(tag) = refined_tag(prj, d) else { return vec![Proposal::Gone] };
    let mut out = Vec::new();
    for property in TRANSFERRED {
        let (planned, base) = (planned_value(d, property), d.hash.get(property).copied());
        let now = device_value(prj, tag, property);
        if base == Some(hash(planned)) || now == planned {
            continue;
        }
        // A link without the hash of this value (refined before 2.28 PR 3) cannot tell a value changed by hand.
        let conflict = base != Some(hash(&now));
        out.push(Proposal::Set { property, from: now, to: planned.to_string(), conflict });
    }
    out
}

/// Applies what [`refinement_diff`] proposes for the planned device `i` of segment `seg`, except
/// the conflicts, which are kept and stay proposed; the transfer counts one more and its hashes
/// take the values set. Returns the number of values set and of conflicts kept.
pub fn apply_refinement_update(prj: &mut Project, seg: u64, i: usize) -> Result<(usize, usize), String> {
    let proposals = refinement_diff(prj, seg, i);
    if proposals.contains(&Proposal::Gone) {
        return Err(tr("The device it was refined into is gone").into());
    }
    let d = segment(prj, seg).and_then(|s| s.devices.get(i)).ok_or_else(|| tr("Unknown segment").to_string())?;
    let Some(tag) = refined_tag(prj, d).map(str::to_string) else { return Ok((0, 0)) };
    let (mut set, mut kept) = (0, 0);
    for p in proposals {
        let Proposal::Set { property, to, conflict, .. } = p else { continue };
        if conflict {
            kept += 1;
            continue;
        }
        set_device_value(prj, &tag, property, &to);
        if let Some(d) = segment_mut(prj, seg).and_then(|s| s.devices.get_mut(i)) {
            d.hash.insert(property.to_string(), hash(&to));
        }
        set += 1;
    }
    if set > 0 {
        if let Some(d) = segment_mut(prj, seg).and_then(|s| s.devices.get_mut(i)) {
            d.transfer += 1;
        }
    }
    Ok((set, kept))
}

/// The name of a kind of planning object, translated.
pub fn kind_title(kind: PlanningKind) -> &'static str {
    match kind {
        PlanningKind::Segment => tr("Segment"),
        PlanningKind::Function => tr("Function"),
        PlanningKind::Loop => tr("Loop"),
        PlanningKind::Container => tr("Planning container"),
        PlanningKind::ConnectionPlan => tr("Connection plan"),
    }
}

/// Creates a planning object (roadmap 2.28): a segment below the segment `seg` (0: at the
/// top), or an object of another kind in the segment `seg`, below its container `container`
/// (0: the segment itself). The parent of an object must be a segment or a container; the
/// tag of a planned object is unique in its segment. Returns the new id.
pub fn create_object(prj: &mut Project, kind: PlanningKind, seg: u64, container: u64, name: &str, level: u32) -> Result<u64, String> {
    let name = name.trim();
    if kind == PlanningKind::Segment {
        if container != 0 {
            return Err(tr("A segment is placed below a segment, not in a container").into());
        }
        if name.is_empty() || name.contains(PATH_SEP) {
            return Err(openecraft_i18n::tr_fmt!("Invalid segment name: {}", name));
        }
        if seg != 0 && segment(prj, seg).is_none() {
            return Err(tr("Unknown segment").into());
        }
        if prj.preplanning.segments.iter().any(|s| s.parent == seg && s.name == name) {
            return Err(openecraft_i18n::tr_fmt!("Segment {} already exists", name));
        }
        let id = add_segment(prj, seg, name);
        if let Some(s) = segment_mut(prj, id) {
            s.level = level;
        }
        return Ok(id);
    }
    let s = segment(prj, seg).ok_or_else(|| tr("Unknown segment").to_string())?;
    if name.is_empty() {
        return Err(tr("A planning object needs a tag").into());
    }
    if s.devices.iter().any(|d| d.tag == name) {
        return Err(openecraft_i18n::tr_fmt!("{} is already planned in this segment", name));
    }
    if container != 0 && !s.devices.iter().any(|d| d.id == container && d.object == PlanningKind::Container) {
        return Err(tr("The parent of a planning object must be a segment or a container").into());
    }
    let id = prj.new_id();
    let d = PlannedDevice { id, tag: name.to_string(), object: kind, parent: container, level, ..Default::default() };
    segment_mut(prj, seg).ok_or_else(|| tr("Unknown segment").to_string())?.devices.push(d);
    Ok(id)
}

/// The id of the container `tag` in the segment `seg`, the parent for [`create_object`]: an
/// object of another kind is refused, and a container without an id (copied from a template)
/// gets one, so that its id never reads as "the segment itself".
pub fn container_id(prj: &mut Project, seg: u64, tag: &str) -> Result<u64, String> {
    let tag = tag.trim();
    let d = segment(prj, seg).and_then(|s| s.devices.iter().find(|d| d.tag == tag));
    let Some(d) = d.filter(|d| d.object == PlanningKind::Container) else {
        return Err(tr("The parent of a planning object must be a segment or a container").into());
    };
    if d.id != 0 {
        return Ok(d.id);
    }
    let id = prj.new_id();
    if let Some(d) = segment_mut(prj, seg).and_then(|s| s.devices.iter_mut().find(|d| d.tag == tag)) {
        d.id = id;
    }
    Ok(id)
}

/// The built-in segment definitions, one per kind of planning object, keyed by the kind: what the
/// objects of a project made without a definition are.
pub fn builtin_definitions() -> Vec<SegmentDefinition> {
    PlanningKind::ALL.into_iter().map(|kind| SegmentDefinition { key: kind.key().into(), name: kind_title(kind).into(), kind, ..Default::default() }).collect()
}

/// The segment definitions of the project: its own, then the built-in ones whose key it does not use.
pub fn definitions(prj: &Project) -> Vec<SegmentDefinition> {
    let own = &prj.preplanning.definitions;
    own.iter().cloned().chain(builtin_definitions().into_iter().filter(|b| !own.iter().any(|d| d.key == b.key))).collect()
}

pub fn definition(prj: &Project, key: &str) -> Option<SegmentDefinition> {
    let key = key.trim();
    prj.preplanning.definitions.iter().find(|d| d.key == key).cloned().or_else(|| builtin_definitions().into_iter().find(|d| d.key == key))
}

/// Creates a planning object from the segment definition `key` (roadmap 2.28) as
/// [`create_object`] does, with the definition's default values, and the nested children of the
/// definition below it: in a segment, or in a container. An empty `name` takes the definition's
/// name; children counted more than once are numbered (`-M1`, `-M2`). Returns the new id.
pub fn create_from_definition(prj: &mut Project, key: &str, seg: u64, container: u64, name: &str, level: u32) -> Result<u64, String> {
    create_defined(prj, key, seg, container, name, level, 0)
}

fn create_defined(prj: &mut Project, key: &str, seg: u64, container: u64, name: &str, level: u32, depth: usize) -> Result<u64, String> {
    if depth > 8 {
        return Err(openecraft_i18n::tr_fmt!("Segment definition {} nests too deep", key));
    }
    let def = definition(prj, key).ok_or_else(|| openecraft_i18n::tr_fmt!("No segment definition {}", key))?;
    let name = if name.trim().is_empty() { def.name.as_str() } else { name };
    let id = create_object(prj, def.kind, seg, container, name, level)?;
    let (in_seg, in_container) = if def.kind == PlanningKind::Segment { (id, 0) } else { (seg, id) };
    if def.kind == PlanningKind::Segment {
        let s = segment_mut(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
        s.definition = def.key.clone();
        for (key, field) in [("description", &mut s.description), ("function", &mut s.function), ("location", &mut s.location)] {
            if let Some(v) = def.properties.get(key) {
                *field = v.trim().trim_start_matches(['=', '+']).to_string();
            }
        }
    } else {
        let d = segment_mut(prj, seg).and_then(|s| s.devices.iter_mut().find(|d| d.id == id)).ok_or_else(|| tr("Unknown segment").to_string())?;
        d.definition = def.key.clone();
        for (key, field) in [("kind", &mut d.kind), ("description", &mut d.description), ("voltage", &mut d.voltage), ("part", &mut d.part), ("macro", &mut d.macro_name)] {
            if let Some(v) = def.properties.get(key) {
                *field = v.trim().to_string();
            }
        }
        if let Some(p) = def.properties.get("power").and_then(|p| p.trim().replace(',', ".").parse::<f32>().ok()).filter(|p| p.is_finite() && *p >= 0.0) {
            d.power = p;
        }
    }
    for child in &def.children {
        let n = child.count.max(1);
        let made_as = definition(prj, &child.key).ok_or_else(|| openecraft_i18n::tr_fmt!("No segment definition {}", child.key))?;
        let taken = |prj: &Project, name: &str| match made_as.kind {
            PlanningKind::Segment => prj.preplanning.segments.iter().any(|s| s.parent == in_seg && s.name == name),
            _ => segment(prj, in_seg).is_some_and(|s| s.devices.iter().any(|d| d.tag == name)),
        };
        let mut next = 1;
        for _ in 0..n {
            // Tags are unique in a segment: a name taken gets the next free number.
            let name = if n == 1 && !taken(prj, &made_as.name) {
                made_as.name.clone()
            } else {
                loop {
                    let name = format!("{}{next}", made_as.name);
                    next += 1;
                    if !taken(prj, &name) {
                        break name;
                    }
                }
            };
            let made = create_defined(prj, &child.key, in_seg, in_container, &name, level, depth + 1)?;
            if !child.sort_key.is_empty() {
                match segment_mut(prj, made) {
                    Some(s) => s.sort_key = child.sort_key.clone(),
                    None => {
                        if let Some(d) = segment_mut(prj, in_seg).and_then(|s| s.devices.iter_mut().find(|d| d.id == made)) {
                            d.sort_key = child.sort_key.clone();
                        }
                    }
                }
            }
        }
    }
    Ok(id)
}

const HEADER: [&str; 8] = ["Segment", "Tag", "Kind", "Description", "Power (kW)", "Voltage", "Part", "Macro"];

/// The planned devices as CSV (`;`, header [`HEADER`]); segments without devices get a
/// row without a tag.
pub fn csv(prj: &Project) -> String {
    let cell = |s: &str| if s.contains([';', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = HEADER.join(";");
    out.push('\n');
    for row in table_rows(prj) {
        out.push_str(&row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(";"));
        out.push('\n');
    }
    out
}

/// The exchange rows (header first) for Excel.
pub fn sheet(prj: &Project) -> Vec<Vec<String>> {
    let mut v = vec![HEADER.iter().map(|h| h.to_string()).collect()];
    v.extend(table_rows(prj));
    v
}

fn table_rows(prj: &Project) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for (_, s) in tree(prj) {
        let path = path(prj, s.id);
        if s.devices.is_empty() {
            out.push(vec![path.clone(), String::new(), String::new(), s.description.clone(), String::new(), String::new(), String::new(), String::new()]);
        }
        for d in &s.devices {
            let power = if d.power > 0.0 { d.power.to_string() } else { String::new() };
            out.push(vec![path.clone(), d.tag.clone(), d.kind.clone(), d.description.clone(), power, d.voltage.clone(), d.part.clone(), d.macro_name.clone()]);
        }
    }
    out
}

/// Imports rows (header first, columns found by their names as in [`HEADER`]):
/// segments are created along the paths, devices added or updated by tag. Returns
/// (segments created, devices added, devices updated).
pub fn import_rows(prj: &mut Project, rows: &[Vec<String>]) -> Result<(usize, usize, usize), String> {
    let Some((header, data)) = rows.split_first() else { return Err(tr("The file is empty").into()) };
    let col = |name: &str| header.iter().position(|h| h.trim().eq_ignore_ascii_case(name));
    let seg_col = col("Segment").ok_or_else(|| tr("Column Segment is missing").to_string())?;
    let cols: Vec<Option<usize>> = HEADER.iter().map(|h| col(h)).collect();
    let (mut created, mut added, mut updated) = (0, 0, 0);
    for r in data {
        let get = |i: usize| cols[i].and_then(|c| r.get(c)).map(|s| s.trim().to_string()).unwrap_or_default();
        let path = r.get(seg_col).map(|s| s.trim()).unwrap_or_default();
        if path.is_empty() {
            continue;
        }
        let mut parent = 0;
        for name in path.split(PATH_SEP).map(str::trim).filter(|n| !n.is_empty()) {
            parent = match prj.preplanning.segments.iter().find(|s| s.parent == parent && s.name == name) {
                Some(s) => s.id,
                None => {
                    created += 1;
                    add_segment(prj, parent, name)
                }
            };
        }
        let tag = get(1);
        let Some(s) = segment_mut(prj, parent) else { continue };
        if tag.is_empty() {
            if !get(3).is_empty() {
                s.description = get(3);
            }
            continue;
        }
        let d = PlannedDevice { tag: tag.clone(), kind: get(2), description: get(3), power: get(4).replace(',', ".").parse::<f32>().ok().filter(|p| p.is_finite() && *p >= 0.0).unwrap_or(0.0), voltage: get(5), part: get(6), macro_name: get(7), ..Default::default() };
        match s.devices.iter_mut().find(|x| x.tag == tag) {
            Some(x) => {
                // The columns the exchange does not hold are kept.
                let d = PlannedDevice { tag: d.tag, kind: d.kind, description: d.description, power: d.power, voltage: d.voltage, part: d.part, macro_name: d.macro_name, ..x.clone() };
                if *x != d {
                    *x = d;
                    updated += 1;
                }
            }
            None => {
                s.devices.push(d);
                added += 1;
            }
        }
    }
    Ok((created, added, updated))
}

/// Check: planned devices with another part in the schematic, tags planned twice, levels of
/// detail above `max_level` (the setting `project.max_planning_level`).
pub fn issues(prj: &Project, idx: &Index, max_level: usize) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for row in rows(prj, idx) {
        if row.state == State::Gone {
            out.push(crate::issue!(Severity::Warning, None, "{}: the device it was refined into is gone; it is not made again", row.tag));
        }
        if row.state == State::PartDiffers {
            out.push(crate::issue!(Severity::Warning, None, "{}: planned with part {}, the schematic uses another part", row.tag, row.device.part));
        }
        if let Some(first) = seen.insert(row.tag.clone(), row.path.clone()) {
            out.push(crate::issue!(Severity::Error, None, "{} is planned twice ({} and {})", row.tag, first, row.path));
        }
    }
    let most = max_level;
    for (_, s) in tree(prj) {
        if s.level as usize > most {
            out.push(crate::issue!(Severity::Warning, None, "{}: level of detail {} is above the highest level {}", path(prj, s.id), s.level, most));
        }
        for d in s.devices.iter().filter(|d| d.level as usize > most) {
            out.push(crate::issue!(Severity::Warning, None, "{}: level of detail {} is above the highest level {}", full_tag(prj, s.id, d), d.level, most));
        }
    }
    let open = rows(prj, idx).iter().filter(|r| r.state == State::Planned).count();
    if open > 0 {
        out.push(crate::issue!(Severity::Info, None, "{} planned devices are not in the schematic yet", open));
    }
    out
}

#[cfg(test)]
mod tests;
