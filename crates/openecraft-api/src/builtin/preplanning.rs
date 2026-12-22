//! Pre-planning ([`openecraft_core::preplanning`]): segments with planned devices,
//! segment templates, the comparison with the schematic as check and report, and the
//! exchange as CSV / Excel. Segments are named by their path (`Plant/Area 1`).

use crate::builtin::common::{int_in, num_in, NO_MAX};
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry, Table, Text};
use openecraft_core::ext::Export;
use openecraft_core::index::Index;
use openecraft_core::model::Project;
use openecraft_core::preplanning::{self as pp, PlannedDevice, PlanningKind};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

const SEGMENT: &str = tr_const!("Segment path, e.g. Plant/Area 1");
const LEVEL: &str = tr_const!("Level of detail, 0 for the roughest");
const TAG: &str = tr_const!("Device tag within the segment, e.g. -M1");
/// The levels a command takes; the check reports those above the setting `project.max_planning_level`.
const MAX_LEVEL: i64 = 99;

pub struct Preplanning;

impl Plugin for Preplanning {
    fn info(&self) -> Info {
        Info {
            id: "preplanning".into(),
            name: Text::Borrowed(tr_const!("Pre-planning")),
            version: env!("CARGO_PKG_VERSION").into(),
            description: Text::Borrowed(tr_const!("Plant segments with planned devices before the schematic: templates, power budget, state against the schematic, exchange as CSV / Excel")),
        }
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.report("preplanning", tr_const!("Pre-planning"), |prj, an| Ok(report(prj, &an.index)))
            .exporter_with("preplanning_csv", tr_const!("Pre-planning (CSV)"), "csv", false, vec![], |prj, _, _| Ok(Export::Text(pp::csv(prj))))
            .exporter_with("preplanning_xlsx", tr_const!("Pre-planning (Excel)"), "xlsx", true, vec![], |prj, _, _| {
                Ok(Export::Binary(openecraft_core::xlsx::write(&[("Preplanning".into(), pp::sheet(prj))])))
            })
            .command_ctx("preplanning", tr_const!("Lists the segments in tree order with structure, planned power and the planned devices with their state in the schematic"), vec![], |c, _| Ok(tree_json(c.project())))
            .command_ctx(
                "add_segment",
                tr_const!("Adds a segment below another one (or at the top)"),
                vec![param("name", Kind::Str, tr_const!("Name of the segment")), optional("parent", Kind::Str, SEGMENT)],
                add_segment,
            )
            .command_ctx(
                "set_segment",
                tr_const!("Changes name, description, function, location or parent of a segment"),
                vec![
                    param("segment", Kind::Str, SEGMENT),
                    optional("name", Kind::Str, tr_const!("Name of the segment")),
                    optional("description", Kind::Str, tr_const!("Description")),
                    optional("function", Kind::Str, tr_const!("Function (= without the sign; empty: the parent's)")),
                    optional("location", Kind::Str, tr_const!("Location (+ without the sign; empty: the parent's)")),
                    optional("parent", Kind::Str, tr_const!("New parent segment (empty: top level)")),
                ],
                set_segment,
            )
            .command_ctx("remove_segment", tr_const!("Removes a segment with everything below it"), vec![param("segment", Kind::Str, SEGMENT)], |ctx, a| {
                ctx.edit(|prj| {
                    let id = find(prj, a.req("segment"))?;
                    Ok(json!({ "removed": pp::remove_segment(prj, id) }))
                })
            })
            .command_ctx(
                "plan_device",
                tr_const!("Adds a planned device to a segment or changes it"),
                vec![
                    param("segment", Kind::Str, SEGMENT),
                    param("tag", Kind::Str, tr_const!("Device tag within the segment, e.g. -M1")),
                    optional("kind", Kind::Str, tr_const!("What it is: motor, valve, sensor, …")),
                    optional("description", Kind::Str, tr_const!("Description")),
                    optional("power", Kind::Num, tr_const!("Planned power in kW")),
                    optional("voltage", Kind::Str, tr_const!("Voltage")),
                    optional("part", Kind::Str, tr_const!("Planned part number")),
                    optional("macro", Kind::Str, tr_const!("Page macro that generates its schematic")),
                ],
                plan_device,
            )
            .command_ctx(
                "remove_planned_device",
                tr_const!("Removes a planned device from a segment"),
                vec![param("segment", Kind::Str, SEGMENT), param("tag", Kind::Str, tr_const!("Device tag within the segment, e.g. -M1"))],
                |ctx, a| {
                    ctx.edit(|prj| {
                        let id = find(prj, a.req("segment"))?;
                        let s = pp::segment_mut(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
                        let before = s.devices.len();
                        s.devices.retain(|d| d.tag != a.req("tag"));
                        if s.devices.len() == before {
                            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No planned device {}", a.req("tag"))));
                        }
                        Ok(json!({ "devices": s.devices.len() }))
                    })
                },
            )
            .command_ctx(
                "refine_planned_device",
                tr_const!("Refines a planned device into a device of the schematic: the planned device keeps its id and is linked to the device by id, the device takes the planned description and part where it has none"),
                vec![
                    param("segment", Kind::Str, SEGMENT),
                    param("tag", Kind::Str, tr_const!("Device tag within the segment, e.g. -M1")),
                    optional("device", Kind::Str, tr_const!("Complete tag of the device (default: the planned tag)")),
                ],
                refine_planned_device,
            )
            .command_ctx(
                "create_planning_object",
                tr_const!("Creates a planning object: a segment below a segment, or a function, loop, container or connection plan in a segment or in a container of it; from a segment definition with its default values and nested children"),
                vec![
                    optional("kind", Kind::Str, tr_const!("segment, function, loop, container or connection_plan (needed without a definition)")),
                    optional("definition", Kind::Str, tr_const!("Key of the segment definition to make it from")),
                    optional("name", Kind::Str, tr_const!("Name of a segment, tag of any other object (default: the name of the definition)")),
                    optional("segment", Kind::Str, tr_const!("Segment path: the parent of a segment (empty: top level), the segment of any other object")),
                    optional("container", Kind::Str, tr_const!("Tag of the container in the segment the object goes into")),
                    optional("level", Kind::Int, LEVEL),
                ],
                create_planning_object,
            )
            .command_ctx(
                "set_planning_level",
                tr_const!("Sets the level of detail of a segment or of a planning object in it"),
                vec![param("segment", Kind::Str, SEGMENT), optional("tag", Kind::Str, tr_const!("Tag of the planning object (empty: the segment)")), param("level", Kind::Int, LEVEL)],
                set_planning_level,
            )
            .command_ctx(
                "refinement_diff",
                tr_const!("Lists the update a refined planned device proposes for its device: planning values changed since the transfer, conflicts where the device's value was changed by hand, or that the device is gone"),
                vec![param("segment", Kind::Str, SEGMENT), param("tag", Kind::Str, TAG)],
                |c, a| {
                    let (id, i) = planned(c.project(), a)?;
                    Ok(json!({ "proposals": pp::refinement_diff(c.project(), id, i).iter().map(proposal_json).collect::<Vec<_>>() }))
                },
            )
            .command_ctx(
                "apply_refinement_update",
                tr_const!("Applies the update a refined planned device proposes for its device as one step; conflicts keep the device's value"),
                vec![param("segment", Kind::Str, SEGMENT), param("tag", Kind::Str, TAG)],
                |ctx, a| {
                    ctx.edit(|prj| {
                        let (id, i) = planned(prj, a)?;
                        let (set, kept) = pp::apply_refinement_update(prj, id, i)?;
                        Ok(json!({ "set": set, "conflicts": kept }))
                    })
                },
            )
            .command_ctx(
                "save_segment_template",
                tr_const!("Saves the planned devices of a segment as a template"),
                vec![param("segment", Kind::Str, SEGMENT), param("name", Kind::Str, tr_const!("Name of the template"))],
                |ctx, a| {
                    ctx.edit(|prj| {
                        let id = find(prj, a.req("segment"))?;
                        pp::save_template(prj, id, a.req("name"))?;
                        Ok(json!({ "templates": prj.preplanning.templates.iter().map(|t| t.name.clone()).collect::<Vec<_>>() }))
                    })
                },
            )
            .command_ctx(
                "apply_segment_template",
                tr_const!("Adds the devices of a template to a segment"),
                vec![param("segment", Kind::Str, SEGMENT), param("template", Kind::Str, tr_const!("Name of the template"))],
                |ctx, a| {
                    ctx.edit(|prj| {
                        let id = find(prj, a.req("segment"))?;
                        Ok(json!({ "added": pp::apply_template(prj, id, a.req("template"))? }))
                    })
                },
            );
        Ok(())
    }
}

/// The segment of a path.
pub fn find(prj: &Project, path: &str) -> Result<u64, String> {
    let want = path.trim().trim_matches(pp::PATH_SEP);
    prj.preplanning.segments.iter().map(|s| s.id).find(|id| pp::path(prj, *id) == want).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No segment {}", path)))
}

/// The segment and the index of the planned device `tag` in it.
fn planned(prj: &Project, a: &Args) -> Result<(u64, usize), String> {
    let id = find(prj, a.req("segment"))?;
    let s = pp::segment(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
    let i = s.devices.iter().position(|d| d.tag == a.req("tag").trim()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No planned device {}", a.req("tag"))))?;
    Ok((id, i))
}

fn proposal_json(p: &pp::Proposal) -> Value {
    match p {
        pp::Proposal::Set { property, from, to, conflict } => json!({ "op": "set", "property": property, "from": from, "to": to, "conflict": conflict }),
        pp::Proposal::Gone => json!({ "op": "gone" }),
    }
}

fn report(prj: &Project, idx: &Index) -> Table {
    let mut t = Table::new([tr_const!("Segment"), tr_const!("Device tag"), tr_const!("Kind"), tr_const!("Description"), tr_const!("Power (kW)"), tr_const!("Voltage"), tr_const!("Part"), tr_const!("State")]);
    for r in pp::rows(prj, idx) {
        let power = if r.device.power > 0.0 { r.device.power.to_string() } else { String::new() };
        t.push(vec![r.path, r.tag, r.device.kind, r.device.description, power, r.device.voltage, r.device.part, r.state.title().to_string()], None);
    }
    t
}

fn tree_json(prj: &Project) -> Value {
    let idx = Index::build(prj);
    let segments: Vec<Value> = pp::tree(prj)
        .into_iter()
        .map(|(depth, s)| {
            let (function, location) = pp::structure(prj, s.id);
            let devices: Vec<Value> = s
                .devices
                .iter()
                .map(|d| {
                    let tag = pp::full_tag(prj, s.id, d);
                    let state = match pp::state(prj, &idx, &tag, d) {
                        pp::State::Planned => "planned",
                        pp::State::Engineered => "engineered",
                        pp::State::PartDiffers => "part_differs",
                        pp::State::Gone => "gone",
                    };
                    let container = s.devices.iter().find(|c| d.parent != 0 && c.id == d.parent).map(|c| c.tag.clone());
                    json!({ "id": d.id, "refined": pp::refined_tag(prj, d), "definition": d.definition, "object": d.object.key(), "container": container, "level": d.level, "tag": tag, "kind": d.kind, "description": d.description, "power": d.power, "voltage": d.voltage, "part": d.part, "macro": d.macro_name, "state": state })
                })
                .collect();
            json!({ "path": pp::path(prj, s.id), "depth": depth, "definition": s.definition, "level": s.level, "description": s.description, "function": function, "location": location, "power": pp::power(prj, s.id), "devices": devices })
        })
        .collect();
    let templates: Vec<String> = prj.preplanning.templates.iter().map(|t| t.name.clone()).collect();
    let definitions: Vec<Value> = pp::definitions(prj)
        .into_iter()
        .map(|d| json!({ "key": d.key, "name": d.name, "kind": d.kind.key(), "properties": d.properties, "children": d.children.iter().map(|c| json!({ "key": c.key, "count": c.count.max(1) })).collect::<Vec<_>>(), "user_defined": d.user_defined }))
        .collect();
    json!({ "segments": segments, "templates": templates, "definitions": definitions })
}

fn add_segment(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let parent = match a.str("parent").filter(|p| !p.trim().is_empty()) {
            Some(p) => find(prj, p)?,
            None => 0,
        };
        let name = a.req("name").trim();
        if name.is_empty() || name.contains(pp::PATH_SEP) {
            return Err(tr_fmt!("Invalid segment name: {}", name));
        }
        if prj.preplanning.segments.iter().any(|s| s.parent == parent && s.name == name) {
            return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("Segment {} already exists", name)));
        }
        let id = pp::add_segment(prj, parent, name);
        Ok(json!({ "path": pp::path(prj, id) }))
    })
}

fn set_segment(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = find(prj, a.req("segment"))?;
        if let Some(parent) = a.str("parent") {
            let parent = if parent.trim().is_empty() { 0 } else { find(prj, parent)? };
            if !pp::move_segment(prj, id, parent) {
                return Err(tr("A segment cannot be moved below itself").into());
            }
        }
        let s = pp::segment_mut(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
        if let Some(n) = a.str("name") {
            if n.trim().is_empty() || n.contains(pp::PATH_SEP) {
                return Err(tr_fmt!("Invalid segment name: {}", n));
            }
            s.name = n.trim().to_string();
        }
        for (key, field) in [("description", &mut s.description), ("function", &mut s.function), ("location", &mut s.location)] {
            if let Some(v) = a.str(key) {
                *field = v.trim().trim_start_matches(['=', '+']).to_string();
            }
        }
        Ok(json!({ "path": pp::path(prj, id) }))
    })
}

fn plan_device(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = find(prj, a.req("segment"))?;
        let tag = a.req("tag").trim().to_string();
        let s = pp::segment_mut(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
        let at = match s.devices.iter().position(|d| d.tag == tag) {
            Some(i) => i,
            None => {
                s.devices.push(PlannedDevice { tag: tag.clone(), ..Default::default() });
                s.devices.len() - 1
            }
        };
        let d = &mut s.devices[at];
        for (key, field) in [("kind", &mut d.kind), ("description", &mut d.description), ("voltage", &mut d.voltage), ("part", &mut d.part), ("macro", &mut d.macro_name)] {
            if let Some(v) = a.str(key) {
                *field = v.trim().to_string();
            }
        }
        if let Some(p) = num_in(a, "power", 0.0, NO_MAX)? {
            d.power = p;
        }
        let d = d.clone();
        Ok(json!({ "tag": pp::full_tag(prj, id, &d), "segment_power": pp::power(prj, id) }))
    })
}

fn refine_planned_device(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (id, i) = planned(prj, a)?;
        let s = pp::segment(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
        let device = match a.str("device").map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => t.to_string(),
            None => pp::full_tag(prj, id, &s.devices[i]),
        };
        if !pp::refine(prj, id, i, &device, "") {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No device {}", device)));
        }
        let d = &pp::segment(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?.devices[i];
        Ok(json!({ "id": d.id, "refined": pp::refined_tag(prj, d) }))
    })
}

fn create_planning_object(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let definition = a.str("definition").map(str::trim).filter(|d| !d.is_empty());
    let kind = match a.str("kind").map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => Some(PlanningKind::parse(k).ok_or_else(|| tr_fmt!("Unknown kind of planning object: {}", k))?),
        None => None,
    };
    let level = int_in(a, "level", 0, MAX_LEVEL)?.unwrap_or(0) as u32;
    ctx.edit(|prj| {
        let seg = match a.str("segment").filter(|p| !p.trim().is_empty()) {
            Some(p) => find(prj, p)?,
            None => 0,
        };
        let container = match a.str("container").map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => {
                if !pp::segment(prj, seg).is_some_and(|s| s.devices.iter().any(|d| d.tag == t)) {
                    return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No planned device {}", t)));
                }
                pp::container_id(prj, seg, t)?
            }
            None => 0,
        };
        let name = a.str("name").unwrap_or_default();
        let id = match definition {
            Some(key) => {
                let def = pp::definition(prj, key).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No segment definition {}", key)))?;
                if kind.is_some_and(|k| k != def.kind) {
                    return Err(tr_fmt!("Segment definition {} makes another kind of planning object", key));
                }
                pp::create_from_definition(prj, key, seg, container, name, level)?
            }
            None => {
                let kind = kind.ok_or_else(|| tr("Give the kind of the planning object or its segment definition").to_string())?;
                pp::create_object(prj, kind, seg, container, name, level)?
            }
        };
        Ok(match pp::segment(prj, id) {
            Some(_) => json!({ "id": id, "path": pp::path(prj, id) }),
            None => json!({ "id": id }),
        })
    })
}

fn set_planning_level(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let level = int_in(a, "level", 0, MAX_LEVEL)?.unwrap_or(0) as u32;
    ctx.edit(|prj| {
        let id = find(prj, a.req("segment"))?;
        let s = pp::segment_mut(prj, id).ok_or_else(|| tr("Unknown segment").to_string())?;
        match a.str("tag").map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => s.devices.iter_mut().find(|d| d.tag == t).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No planned device {}", t)))?.level = level,
            None => s.level = level,
        }
        Ok(json!({ "level": level }))
    })
}

#[cfg(test)]
mod tests;
