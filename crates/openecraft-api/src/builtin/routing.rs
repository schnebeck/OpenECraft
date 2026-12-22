//! 3D routing commands: routing rules, routing paths and reservations, the routed wires,
//! cables and tubes with their bundles, branches and shields, freezing routes for
//! production, and how they are laid in rooms (surface- or flush-mounted, the
//! installation zones).

use openecraft_core::panel::EnclosureExt;
use crate::builtin::common::{enclosure_index, num_in, NO_MAX};
use crate::params::{optional, param, Args, Kind, Param};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::analysis::Analysis;
use openecraft_core::model::connection::ConnectionKey;
use openecraft_core::model::line::{Shield, ShieldExtent};
use openecraft_core::model::{Cable, Project};
use openecraft_core::netlist::Netlist;
use openecraft_core::parts::Part;
use openecraft_core::routing3d::{self, Class, InstallationZone, Laying, PathKind, ReserveMode, Reservation, RoutingPath, ShieldEnds, ZoneKind};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Routing;

impl Plugin for Routing {
    fn info(&self) -> Info {
        info("routing", tr_const!("Routing"), tr_const!("Routing rules, paths, reservations, frozen routes and cable shields"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_cable_parts",
        help: tr_const!("Lists cable parts available from the project and the built-in catalog"),
        params: &[],
        run: |c, a| list_cable_parts(c.project(), a),
    },
    CtxSpec {
        name: "list_routing",
        help: tr_const!("Lists the 3D routing: routed wires, cables and tubes with lengths and status, bundles, branches, shields, routing paths, changes and problems"),
        params: &[optional("kind", Kind::Str, tr_const!("Only wire, cable or tube"))],
        run: |c, a| list_routing(c.project(), a),
    },
    CtxSpec {
        name: "list_cables",
        help: tr_const!("Lists the cables of the project with type, cores, cross-section, length, part and the number of wires assigned to them"),
        params: &[],
        run: |c, a| list_cables(c.project(), a),
    },
    CtxSpec {
        name: "apply_cable_part",
        help: tr_const!("Applies a catalog part to a cable, including cores, cross-section and declared outer diameter"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            param("part", Kind::Str, tr_const!("Part number")),
        ],
        run: apply_cable_part,
    },
    CtxSpec {
        name: "routing_rules",
        help: tr_const!("Shows the rules of the 3D routing and changes those given: grid, clearance, free air factor, segregation, bend radii, cut lengths, reserves, how lines are laid in rooms and the depth of slots and of lines in the floor"),
        params: &[
            optional("reuse_failed_searches", Kind::Bool, tr_const!("Reuse failed searches during one routing calculation")),
            optional("wires_3d", Kind::Bool, tr_const!("Route the wires in 3D as well (otherwise through the cable ducts)")),
            optional("grid", Kind::Num, tr_const!("Edge length of the routing grid in mm")),
            optional("clearance", Kind::Num, tr_const!("Distance from devices, rails and busbars in mm")),
            optional("free_factor", Kind::Num, tr_const!("Cost of free air against ducts and routing paths")),
            optional("segregation", Kind::Num, tr_const!("Distance between power and signal or fluid in mm")),
            optional("segregation_factor", Kind::Num, tr_const!("Cost of running closer than the segregation distance")),
            optional("bend_wire", Kind::Num, tr_const!("Bend radius of wires as a multiple of the diameter")),
            optional("bend_cable", Kind::Num, tr_const!("Bend radius of cables as a multiple of the diameter")),
            optional("bend_tube", Kind::Num, tr_const!("Bend radius of tubes as a multiple of the diameter")),
            optional("cut_wire", Kind::Num, tr_const!("Cut lengths of wires rounded up to this step in mm")),
            optional("cut_cable", Kind::Num, tr_const!("Cut lengths of cables rounded up to this step in mm")),
            optional("cut_tube", Kind::Num, tr_const!("Cut lengths of tubes rounded up to this step in mm")),
            optional("cable_reserve", Kind::Num, tr_const!("Length added to each cable end in mm")),
            optional("pigtail", Kind::Num, tr_const!("Length of a shield pigtail in mm")),
            optional("laying", Kind::Str, LAYING),
            optional("slot_depth", Kind::Num, tr_const!("Depth of the slots in the walls for flush-mounted lines in mm")),
            optional("floor_depth", Kind::Num, tr_const!("Depth of the lines in the floor below its surface in mm")),
        ],
        run: routing_rules,
    },
    CtxSpec {
        name: "set_laying",
        help: tr_const!("Sets how a cable, wire or tube is laid in rooms: surface-mounted, flush-mounted in the walls along the installation zones, or in the floor; default: as the routing rules say"),
        params: &[
            param("item", Kind::Str, tr_const!("Key of the routed item: the cable tag, hose:from|to of a tube, from|to of a wire")),
            param("laying", Kind::Str, tr_const!("surface, wall, floor or default")),
        ],
        run: set_laying,
    },
    CtxSpec {
        name: "installation_zones",
        help: tr_const!("Lists the installation zones flush-mounted lines run in, changes, adds or removes one, or resets them to those of DIN 18015-3"),
        params: &[
            optional("name", Kind::Str, tr_const!("Name of the zone to change or add, e.g. ZW-m")),
            optional("kind", Kind::Str, tr_const!("above_floor, below_ceiling, beside_corners, beside_doors, beside_windows, floor or ceiling")),
            optional("from", Kind::Num, tr_const!("Start of the band in mm (above the floor, below the ceiling, beside the edge or away from the walls)")),
            optional("to", Kind::Num, tr_const!("End of the band in mm")),
            optional("on", Kind::Bool, tr_const!("Lines run in the zone")),
            optional("remove", Kind::Bool, tr_const!("Remove the zone")),
            optional("reset", Kind::Bool, tr_const!("Reset all zones to those of DIN 18015-3")),
        ],
        run: installation_zones,
    },
    CtxSpec {
        name: "add_routing_path",
        help: tr_const!("Adds a routing path (cable tray, tube guide) over the mounting plate that routes prefer"),
        params: &[
            param("enclosure", Kind::Str, ENCLOSURE),
            param("points", Kind::Points, tr_const!("Corner points on the mounting plate in mm")),
            optional("height", Kind::Num, tr_const!("Height above the mounting plate in mm (default 50)")),
            optional("width", Kind::Num, tr_const!("Width of the path in mm (default 50)")),
            optional("kind", Kind::Str, tr_const!("any, wires, cables or tubes")),
            optional("classes", Kind::Str, tr_const!("Allowed classes, comma separated: power, control, signal, fluid (default all)")),
            optional("reserve", Kind::Num, tr_const!("Share of the capacity kept free in percent")),
            optional("name", Kind::Str, tr_const!("Name")),
        ],
        run: add_routing_path,
    },
    CtxSpec {
        name: "add_routing_reservation",
        help: tr_const!("Reserves space over the mounting plate: kept free of routes, or for one class only"),
        params: &[
            param("enclosure", Kind::Str, ENCLOSURE),
            param("x", Kind::Num, tr_const!("Left edge on the mounting plate in mm")),
            param("y", Kind::Num, tr_const!("Top edge on the mounting plate in mm")),
            param("w", Kind::Num, tr_const!("Width in mm")),
            param("h", Kind::Num, tr_const!("Height in mm")),
            optional("mode", Kind::Str, tr_const!("keepout (default), power, control, signal or fluid")),
            optional("name", Kind::Str, tr_const!("Name")),
        ],
        run: add_routing_reservation,
    },
    CtxSpec {
        name: "remove_routing_object",
        help: tr_const!("Removes a routing path or reservation"),
        params: &[param("enclosure", Kind::Str, ENCLOSURE), param("id", Kind::Int, tr_const!("Id of the path or reservation"))],
        run: remove_routing_object,
    },
    CtxSpec {
        name: "freeze_routes",
        help: tr_const!("Freezes routes for production (kept by the recalculation while possible) or releases them"),
        params: &[
            optional("keys", Kind::Str, tr_const!("Keys of the routes, comma separated (all if missing)")),
            optional("release", Kind::Bool, tr_const!("Release instead of freeze")),
        ],
        run: freeze_routes,
    },
    CtxSpec {
        name: "add_control_point",
        help: tr_const!("Adds a control point to the route of a wire, cable or tube where it runs nearest to the point given: the route is led through its control points, keeping its bend radius and clear of everything"),
        params: &[
            param("key", Kind::Str, ROUTE_KEY),
            param("enclosure", Kind::Str, ENCLOSURE),
            param("x", Kind::Num, CONTROL_X),
            param("y", Kind::Num, CONTROL_Y),
            param("z", Kind::Num, CONTROL_Z),
        ],
        run: add_control_point,
    },
    CtxSpec {
        name: "move_control_point",
        help: tr_const!("Moves a control point of the route of a wire, cable or tube; the routing reports an error where the route cannot be led through it"),
        params: &[
            param("key", Kind::Str, ROUTE_KEY),
            param("index", Kind::Int, tr_const!("Number of the control point along the route, from 1")),
            param("enclosure", Kind::Str, ENCLOSURE),
            param("x", Kind::Num, CONTROL_X),
            param("y", Kind::Num, CONTROL_Y),
            param("z", Kind::Num, CONTROL_Z),
        ],
        run: move_control_point,
    },
    CtxSpec {
        name: "remove_control_point",
        help: tr_const!("Removes a control point of the route of a wire, cable or tube, or all of them"),
        params: &[
            param("key", Kind::Str, ROUTE_KEY),
            optional("index", Kind::Int, tr_const!("Number of the control point along the route, from 1 (all if missing)")),
        ],
        run: remove_control_point,
    },
    CtxSpec {
        name: "set_cable_shield",
        help: tr_const!("Sets the shield and the outer diameter of a cable"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            optional("shielded", Kind::Bool, tr_const!("The cable has an overall shield")),
            optional("ends", Kind::Str, tr_const!("Shield connected at: both, first, second or none")),
            optional("diameter", Kind::Num, tr_const!("Outer diameter in mm, 0 = estimated")),
        ],
        run: set_cable_shield,
    },
    CtxSpec {
        name: "add_cable",
        help: tr_const!("Adds a cable to the project; assign wires to it with add_cable_definition"),
        params: &[
            optional("tag", Kind::Str, tr_const!("Cable tag, e.g. -W1; the next free one when not given")),
            optional("structure", Kind::Str, tr_const!("Structure of the next free tag, e.g. =A1+CAB1")),
            optional("part", Kind::Str, tr_const!("Part number of a cable part, which gives type, cores and cross-section")),
            CABLE_TYPE,
            CORES,
            CROSS_SECTION,
            LENGTH,
            DESCRIPTION,
        ],
        run: add_cable,
    },
    CtxSpec {
        name: "set_cable",
        help: tr_const!("Changes type, cores, cross-section, length or description of a cable; wires keep their place when the cores are renamed"),
        params: &[param("cable", Kind::Str, tr_const!("Cable tag")), CABLE_TYPE, CORES, CROSS_SECTION, LENGTH, DESCRIPTION],
        run: set_cable,
    },
    CtxSpec {
        name: "list_cable_cores",
        help: tr_const!("Lists the cores of a cable with their ids, the connections they carry, spare marks and shields"),
        params: &[param("cable", Kind::Str, tr_const!("Cable tag"))],
        run: |c, a| list_cable_cores(c.project(), a),
    },
    CtxSpec {
        name: "assign_core",
        help: tr_const!("Assigns a core of a cable to a connection, or frees it; a connection is carried by one core only"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            param("core", Kind::Str, tr_const!("Core designation")),
            optional("connection", Kind::Str, tr_const!("Key of the connection as list_connections gives it; without it the core is freed")),
        ],
        run: assign_core,
    },
    CtxSpec {
        name: "set_core_spare",
        help: tr_const!("Marks a core of a cable as spare (reserved, not used) or clears the mark"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            param("core", Kind::Str, tr_const!("Core designation")),
            param("spare", Kind::Bool, tr_const!("The core is a spare")),
        ],
        run: set_core_spare,
    },
    CtxSpec {
        name: "add_shield",
        help: tr_const!("Adds a shield to a cable: over all cores, over a group of cores or external"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            optional("extent", Kind::Str, tr_const!("What the shield covers: all, group or external")),
            optional("cores", Kind::Str, tr_const!("Core designations a group shield covers, separated by blanks")),
            optional("name", Kind::Str, tr_const!("Name of the shield")),
        ],
        run: add_shield,
    },
    CtxSpec {
        name: "remove_shield",
        help: tr_const!("Removes a shield of a cable"),
        params: &[param("cable", Kind::Str, tr_const!("Cable tag")), param("shield", Kind::Num, tr_const!("Id of the shield"))],
        run: remove_shield,
    },
    CtxSpec {
        name: "move_cable_core",
        help: tr_const!("Moves a core of a cable before another core; wires keep their cores"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag")),
            param("core", Kind::Str, tr_const!("Core designation")),
            optional("before", Kind::Str, tr_const!("Core designation to put it before; without it: at the end")),
        ],
        run: |c, a| {
            c.edit(|prj| {
                let tag = a.req("cable");
                openecraft_core::ops::move_cable_core(prj, tag, a.req("core"), a.str("before"))?;
                Ok(prj.cable(tag).map(|c| cable_json(prj, c)).unwrap_or_default())
            })
        },
    },
];

const CABLE_TYPE: Param = optional("cable_type", Kind::Str, tr_const!("Cable type, e.g. H07RN-F"));
const CORES: Param = optional("cores", Kind::Str, tr_const!("Core designations separated by blanks, e.g. BN BK GY GNYE"));
const CROSS_SECTION: Param = optional("cross_section", Kind::Str, tr_const!("Cross-section, e.g. 1.5 mm²"));
const LENGTH: Param = optional("length", Kind::Num, tr_const!("Length in m"));
const DESCRIPTION: Param = optional("description", Kind::Str, tr_const!("Description"));

const ENCLOSURE: &str = tr_const!("Enclosure (location, e.g. +CAB1)");
const ROUTE_KEY: &str = tr_const!("Key of the routed item: the cable tag, hose:from|to of a tube, from|to of a wire");
const CONTROL_X: &str = tr_const!("X of the point in mm from the left of the enclosure");
const CONTROL_Y: &str = tr_const!("Y of the point in mm from the top of the enclosure");
const CONTROL_Z: &str = tr_const!("Z of the point in mm from the rear wall of the enclosure");
const LAYING: &str = tr_const!("How lines are laid in rooms: surface, wall (flush-mounted in the walls) or floor");

fn rules_json(r: &routing3d::RoutingRules) -> Value {
    serde_json::to_value(r).unwrap_or(Value::Null)
}

fn routing_rules(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let r = &mut prj.layout.routing;
        if let Some(v) = a.value("wires_3d").and_then(Value::as_bool) {
            r.wires_3d = v;
        }
        if let Some(v)=a.value("reuse_failed_searches").and_then(Value::as_bool) {r.reuse_failed_searches=v;}
        for (name, field) in [
            ("grid", &mut r.grid),
            ("clearance", &mut r.clearance),
            ("free_factor", &mut r.free_factor),
            ("segregation", &mut r.segregation),
            ("segregation_factor", &mut r.segregation_factor),
            ("bend_wire", &mut r.bend_wire),
            ("bend_cable", &mut r.bend_cable),
            ("bend_tube", &mut r.bend_tube),
            ("cut_wire", &mut r.cut_wire),
            ("cut_cable", &mut r.cut_cable),
            ("cut_tube", &mut r.cut_tube),
            ("cable_reserve", &mut r.cable_reserve),
            ("pigtail", &mut r.pigtail),
        ] {
            if let Some(v) = num_in(a, name, 0.0, NO_MAX)? {
                *field = v;
            }
        }
        for (name, field, max) in [("slot_depth", &mut r.slot_depth, 200.0), ("floor_depth", &mut r.floor_depth, 300.0)] {
            if let Some(v) = num_in(a, name, 1.0, max)? {
                *field = v;
            }
        }
        if let Some(l) = a.str("laying") {
            r.laying = Laying::from_key(l).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown laying: {}", l)))?;
        }
        r.grid = r.grid.max(5.0);
        Ok(rules_json(r))
    })
}

fn set_laying(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let key = a.req("item").trim().to_string();
        if key.is_empty() {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown item: {}", key)));
        }
        match a.req("laying").trim() {
            k if k.eq_ignore_ascii_case("default") => {
                prj.layout.laying.remove(key.as_str());
            }
            k => {
                let l = Laying::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown laying: {}", k)))?;
                prj.layout.laying.insert(key.into(), l);
            }
        }
        Ok(json!({ "default": prj.layout.routing.laying.key(), "items": prj.layout.laying.iter().map(|(k, l)| (k.to_string(), json!(l.key()))).collect::<serde_json::Map<_, _>>() }))
    })
}

fn zones_json(zones: &[InstallationZone]) -> Value {
    json!(zones.iter().map(|z| json!({ "name": z.name, "kind": z.kind.key(), "from": z.from, "to": z.to, "on": z.on })).collect::<Vec<_>>())
}

fn installation_zones(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let zones = &mut prj.layout.routing.zones;
        if a.flag("reset") {
            *zones = routing3d::german_zones();
        }
        if let Some(name) = a.str("name").map(str::trim).filter(|n| !n.is_empty()) {
            let k = match zones.iter().position(|z| z.name.eq_ignore_ascii_case(name)) {
                Some(k) => k,
                None if a.flag("remove") => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No installation zone {}", name))),
                None => {
                    zones.push(InstallationZone { name: name.into(), on: true, ..Default::default() });
                    zones.len() - 1
                }
            };
            if a.flag("remove") {
                zones.remove(k);
                return Ok(zones_json(zones));
            }
            let mut z = zones[k].clone();
            if let Some(kind) = a.str("kind") {
                z.kind = ZoneKind::from_key(kind).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown zone kind: {}", kind)))?;
            }
            z.from = num_in(a, "from", 0.0, NO_MAX)?.unwrap_or(z.from);
            z.to = num_in(a, "to", 0.0, NO_MAX)?.unwrap_or(z.to);
            if let Some(on) = a.value("on").and_then(Value::as_bool) {
                z.on = on;
            }
            if z.to <= z.from {
                return Err(tr_fmt!("The zone {} ends before it starts", z.name));
            }
            zones[k] = z;
        }
        Ok(zones_json(zones))
    })
}

fn classes_arg(a: &Args) -> Result<Vec<Class>, String> {
    let Some(list) = a.str("classes") else { return Ok(Vec::new()) };
    crate::builtin::common::words(list).into_iter().map(|c| Class::from_key(c).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown class: {}", c)))).collect()
}

fn add_routing_path(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ei = enclosure_index(prj, a.req("enclosure"))?;
        let kind = match a.str("kind") {
            Some(k) => PathKind::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown path kind: {}", k)))?,
            None => PathKind::Any,
        };
        let classes = classes_arg(a)?;
        let height = a.num("height").unwrap_or(50.0);
        let e = &prj.layout.enclosures[ei];
        let points: Vec<[f32; 3]> = a.points("points").into_iter().map(|[x, y]| e.plate_point(openecraft_core::geom::p(x, y), height)).collect();
        if points.len() < 2 {
            return Err(tr_fmt!("A routing path needs {} points at least", 2));
        }
        let id = prj.new_id();
        let name = a.str("name").map(String::from).unwrap_or_else(|| format!("P{}", prj.layout.enclosures[ei].paths.len() + 1));
        let path = RoutingPath { id, name, kind, points, width: num_in(a, "width", 1.0, NO_MAX)?.unwrap_or(50.0), classes, reserve: num_in(a, "reserve", 0.0, 90.0)?.unwrap_or(0.0), face: None };
        let out = serde_json::to_value(&path).unwrap_or(Value::Null);
        prj.layout.enclosures[ei].paths.push(path);
        Ok(out)
    })
}

fn add_routing_reservation(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ei = enclosure_index(prj, a.req("enclosure"))?;
        let mode = match a.str("mode").map(|m| m.trim().to_ascii_lowercase()) {
            None => ReserveMode::Keepout,
            Some(m) if m == "keepout" => ReserveMode::Keepout,
            Some(m) => ReserveMode::For(Class::from_key(&m).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown class: {}", m)))?),
        };
        let (x, y, w, h) = (a.num("x").unwrap_or(0.0), a.num("y").unwrap_or(0.0), a.num("w").unwrap_or(0.0).abs(), a.num("h").unwrap_or(0.0).abs());
        let depth = prj.layout.enclosures[ei].depth;
        let id = prj.new_id();
        let name = a.str("name").map(String::from).unwrap_or_else(|| format!("R{}", prj.layout.enclosures[ei].reservations.len() + 1));
        let e = &prj.layout.enclosures[ei];
        let (min, far) = (e.plate_point(openecraft_core::geom::p(x, y), 0.0), e.plate_point(openecraft_core::geom::p(x + w, y + h), 0.0));
        let r = Reservation { id, name, min, max: [far[0], far[1], depth], mode };
        let out = serde_json::to_value(&r).unwrap_or(Value::Null);
        prj.layout.enclosures[ei].reservations.push(r);
        Ok(out)
    })
}

fn remove_routing_object(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ei = enclosure_index(prj, a.req("enclosure"))?;
        let id = a.int("id").unwrap_or(0) as u64;
        let e = &mut prj.layout.enclosures[ei];
        let before = e.paths.len() + e.reservations.len();
        e.paths.retain(|p| p.id != id);
        e.reservations.retain(|r| r.id != id);
        if e.paths.len() + e.reservations.len() == before {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No routing path or reservation {}", id)));
        }
        Ok(json!({ "removed": id }))
    })
}

fn list_routing(prj: &Project, a: &Args) -> Result<Value, String> {
    let an = Analysis::build(prj);
    let r = &an.routing;
    let name = |k: usize| prj.layout.enclosures.get(k).map(|e| e.name.clone()).unwrap_or_default();
    let kind = a.str("kind").map(|k| k.trim().to_ascii_lowercase());
    let items: Vec<Value> = r
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| kind.as_deref().is_none_or(|k| i.kind.key() == k))
        .map(|(idx, i)| {
            json!({
                "key": i.key,
                "kind": i.kind.key(),
                "label": i.label,
                "class": i.class.key(),
                "from": i.ends[0].tag,
                "to": i.ends[1].tag,
                "enclosures": i.enclosures.iter().map(|&k| name(k)).collect::<Vec<_>>(),
                "length_mm": i.length.round(),
                "cut_mm": i.cut,
                "free_air_mm": i.free.round(),
                "bends": i.bends,
                "diameter_mm": (i.diameter * 10.0).round() / 10.0,
                "shielded": i.shielded,
                "status": i.status_text(),
                "bundles": r.bundles_of(idx),
                "control_points": control_list(prj, &i.key),
                "through_control_points": !i.controls.is_empty(),
            })
        })
        .collect();
    let bundles: Vec<Value> = r
        .bundles
        .iter()
        .map(|b| json!({ "items": b.items.iter().map(|&i| r.items[i].key.clone()).collect::<Vec<_>>(), "length_mm": b.length, "diameter_mm": (b.diameter * 10.0).round() / 10.0, "classes": b.classes.iter().map(|c| c.key()).collect::<Vec<_>>(), "cable_ties": b.ties.len() }))
        .collect();
    let branches: Vec<Value> = r.branches.iter().map(|b| json!({ "at": b.at, "bundles": b.bundles, "items": b.items })).collect();
    let shields: Vec<Value> = r
        .shields
        .iter()
        .map(|s| json!({ "cable": s.cable, "bus": s.bus, "ends": s.ends.iter().map(|e| json!({ "at": e.tag, "termination": e.termination.text() })).collect::<Vec<_>>() }))
        .collect();
    let paths: Vec<Value> = r.paths.iter().map(|p| json!({ "enclosure": name(p.enclosure), "id": p.path, "items": p.items, "area_mm2": p.area.round(), "capacity_mm2": p.capacity.round() })).collect();
    let changes: Vec<Value> = r.changes.iter().map(|c| json!({ "key": c.key, "label": c.label, "frozen_mm": c.before.round(), "now_mm": c.after.map(f32::round) })).collect();
    let problems: Vec<&str> = r.problems.iter().map(|p| p.message.as_str()).collect();
    Ok(json!({ "items": items, "bundles": bundles, "branches": branches, "shields": shields, "paths": paths, "frozen": prj.layout.frozen.len(), "changes": changes, "problems": problems }))
}

fn freeze_routes(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let keys: Vec<String> = a.str("keys").map(|k| k.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
        if a.flag("release") {
            let n = routing3d::release(prj, &keys);
            return Ok(json!({ "released": n, "frozen": prj.layout.frozen.len() }));
        }
        let an = Analysis::build(prj);
        if let Some(k) = keys.iter().find(|k| an.routing.item(k).is_none_or(|i| !i.routed())) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No routed item {}", k)));
        }
        let n = routing3d::freeze(prj, &an.routing, &keys);
        Ok(json!({ "frozen": n, "total": prj.layout.frozen.len() }))
    })
}

/// The control points of route `key`: the enclosure each is relative to and where.
fn control_list(prj: &Project, key: &str) -> Vec<Value> {
    let Some(c) = prj.layout.controls.iter().find(|c| c.key == key) else { return Vec::new() };
    let round = |v: f32| (v * 10.0).round() / 10.0;
    c.points.iter().map(|p| json!({ "enclosure": prj.layout.enclosures.iter().find(|e| e.id == p.enclosure).map(|e| e.name.clone()).unwrap_or_default(), "at": p.at.map(round) })).collect()
}

/// The point of `enclosure`, `x`, `y`, `z` in layout coordinates.
fn control_at(prj: &Project, a: &Args) -> Result<[f32; 3], String> {
    let ei = enclosure_index(prj, a.req("enclosure"))?;
    let o = openecraft_core::panel::positions(&prj.layout)[ei];
    Ok([o[0] + a.num("x").unwrap_or(0.0), o[1] + a.num("y").unwrap_or(0.0), o[2] + a.num("z").unwrap_or(0.0)])
}

/// The number (from 1) of `index`.
fn control_index(a: &Args) -> Result<Option<usize>, String> {
    match a.int("index") {
        None => Ok(None),
        Some(i) if i >= 1 => Ok(Some(i as usize - 1)),
        Some(i) => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No control point {}", i))),
    }
}

fn add_control_point(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let key = a.req("key");
        let at = control_at(prj, a)?;
        let an = Analysis::build(prj);
        let n = routing3d::add_control(prj, &an.routing, key, at)?;
        Ok(json!({ "key": key, "index": n + 1, "control_points": control_list(prj, key) }))
    })
}

fn move_control_point(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let key = a.req("key");
        let index = control_index(a)?.unwrap_or(0);
        let at = control_at(prj, a)?;
        routing3d::move_control(prj, key, index, at)?;
        Ok(json!({ "key": key, "index": index + 1, "control_points": control_list(prj, key) }))
    })
}

fn remove_control_point(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let key = a.req("key");
        let n = routing3d::remove_control(prj, key, control_index(a)?)?;
        Ok(json!({ "key": key, "removed": n, "control_points": control_list(prj, key) }))
    })
}

fn set_cable_shield(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.req("cable");
        let c = prj.cables.iter_mut().find(|c| c.tag == tag).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", tag)))?;
        if let Some(v) = a.value("shielded").and_then(Value::as_bool) {
            c.shielded = Some(v);
        }
        if let Some(e) = a.str("ends") {
            c.shield_ends = ShieldEnds::from_key(e).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown shield ends: {}", e)))?;
        }
        if let Some(d) = num_in(a, "diameter", 0.0, NO_MAX)? {
            c.diameter = d;
        }
        Ok(json!({
            "cable": c.tag,
            "shielded": routing3d::is_shielded(c),
            "ends": c.shield_ends.key(),
            "diameter_mm": (routing3d::cable_diameter(c) * 10.0).round() / 10.0,
        }))
    })
}

/// The cable part `number` of the project or the built-in catalog, taken into the project.
fn cable_part(prj: &mut Project, number: &str) -> Result<Part, String> {
    let catalog=openecraft_core::parts::catalog();
    let part=prj.parts.iter().chain(catalog.iter()).find(|p|p.number==number).cloned().ok_or_else(||crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No part {}",number)))?;
    if part.group!="Cables" {return Err(tr_fmt!("Part {} is not a cable",number));}
    if !prj.parts.iter().any(|p|p.number==number) {prj.parts.push(part.clone());}
    Ok(part)
}

fn cable_json(prj: &Project, c: &Cable) -> Value {
    let wires = prj.pages.iter().flat_map(|page| &page.wires).filter(|w| w.cable == c.tag).count();
    json!({ "cable": c.tag, "cable_type": c.cable_type, "cores": c.cores, "cross_section": c.cross_section, "length_m": c.length,
            "part": c.part, "description": c.description, "wires": wires })
}

fn list_cables(prj: &Project, _a: &Args) -> Result<Value, String> {
    Ok(prj.cables.iter().map(|c| cable_json(prj, c)).collect())
}

/// Takes the cable data of `a` into cable `index`; renamed cores keep their wires.
fn edit_cable(prj: &mut Project, index: usize, a: &Args) -> Result<(), String> {
    let length = num_in(a, "length", 0.0, NO_MAX)?;
    let old = prj.cables[index].core_list();
    let c = &mut prj.cables[index];
    if let Some(v) = a.str("cable_type") {
        c.cable_type = v.trim().into();
    }
    if let Some(v) = a.str("cores") {
        c.cores = v.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    if let Some(v) = a.str("cross_section") {
        c.cross_section = v.trim().into();
    }
    if let Some(v) = length {
        c.length = v;
    }
    if let Some(v) = a.str("description") {
        c.description = v.into();
    }
    let tag = c.tag.clone();
    openecraft_core::ops::remap_cable_cores(prj, &tag, &old);
    Ok(())
}

fn add_cable(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.str("tag").map(str::trim).unwrap_or_default();
        if let Some(problem) = (!tag.is_empty()).then(|| openecraft_core::ops::new_cable_problem(prj, tag)).flatten() {
            return Err(problem);
        }
        let auto = openecraft_core::ops::add_cable(prj, a.str("structure").map(str::trim).unwrap_or_default());
        let index = prj.cables.iter().position(|c| c.tag == auto).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", auto)))?;
        if !tag.is_empty() {
            prj.cables[index].tag = tag.into();
        }
        if let Some(number) = a.str("part") {
            let part = cable_part(prj, number)?;
            openecraft_core::ops::apply_project_cable_part(prj, index, &part);
        }
        edit_cable(prj, index, a)?;
        Ok(cable_json(prj, &prj.cables[index]))
    })
}

fn set_cable(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.req("cable");
        let index = prj.cables.iter().position(|c| c.tag == tag).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", tag)))?;
        edit_cable(prj, index, a)?;
        Ok(cable_json(prj, &prj.cables[index]))
    })
}

fn apply_cable_part(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag=a.req("cable");
        let index=prj.cables.iter().position(|c|c.tag==tag).ok_or_else(||crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}",tag)))?;
        let part=cable_part(prj,a.req("part"))?;
        openecraft_core::ops::apply_project_cable_part(prj,index,&part);
        let cable=&prj.cables[index];
        Ok(json!({"cable":cable.tag,"part":cable.part,"cable_type":cable.cable_type,"cores":cable.cores,
                  "cross_section":cable.cross_section,"diameter_mm":cable.diameter}))
    })
}

fn list_cable_parts(prj: &Project, _a: &Args) -> Result<Value, String> {
    let choices:Vec<Value>=openecraft_core::parts::group_choices(&prj.parts,None,"Cables").into_iter().map(|part|json!({
        "number":part.number,"type_number":part.type_number,"description":part.description,"manufacturer":part.manufacturer,
        "cores":part.tech_value("Cores"),"cross_section":part.tech_value("Cross-section"),
        "diameter_mm":part.dimension_mm("Outer diameter").filter(|d|*d>0.0),
    })).collect();
    Ok(json!(choices))
}

fn cable_index(prj: &Project, tag: &str) -> Result<usize, String> {
    prj.cables.iter().position(|c| c.tag == tag).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No cable {}", tag)))
}

fn no_core(core: &str, tag: &str) -> String {
    crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No core {} on cable {}", core.trim(), tag))
}

fn list_cable_cores(prj: &Project, a: &Args) -> Result<Value, String> {
    let c = &prj.cables[cable_index(prj, a.req("cable"))?];
    let cores: Vec<Value> = c.core_list().iter().map(|name| {
        let row = c.core_row(name);
        json!({ "core": name, "id": row.map(|r| r.id), "connection": row.and_then(|r| r.connection).map(|k| k.to_string()), "spare": row.is_some_and(|r| r.spare) })
    }).collect();
    let shields: Vec<Value> = c.shields.iter().map(|s| {
        let cores: Vec<&str> = s.cores.iter().filter_map(|id| c.core_rows.iter().find(|r| r.id == *id)).map(|r| r.name.as_str()).collect();
        json!({ "id": s.id, "name": s.name, "extent": s.extent.key(), "cores": cores })
    }).collect();
    Ok(json!({ "cable": c.tag, "cores": cores, "shields": shields }))
}

fn assign_core(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let key = match a.str("connection").map(str::trim).filter(|k| !k.is_empty()) {
        None => None,
        Some(text) => {
            let key: ConnectionKey = text.parse().map_err(|()| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection {}", text)))?;
            let prj = ctx.project();
            let (potentials, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
            if !openecraft_core::netlist::connections(prj, &potentials, &open).iter().any(|c| c.key == key) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection {}", text)));
            }
            Some(key)
        }
    };
    ctx.edit(|prj| {
        let (tag, core) = (a.req("cable"), a.req("core"));
        let index = cable_index(prj, tag)?;
        if let Some(key) = key {
            let other = prj.cables.iter().find_map(|c| c.core_of(key).map(|r| (c, r))).filter(|(c, r)| !(c.tag == tag && r.name == core.trim()));
            if let Some((c, r)) = other {
                return Err(tr_fmt!("Connection {} is already carried by core {} of cable {}", key, r.name, c.tag));
            }
        }
        let id = prj.new_id();
        let row = prj.cables[index].core_row_mut(core, || id).ok_or_else(|| no_core(core, tag))?;
        row.connection = key;
        let id = row.id;
        Ok(json!({ "cable": tag, "core": core.trim(), "id": id, "connection": key.map(|k| k.to_string()) }))
    })
}

fn set_core_spare(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (tag, core) = (a.req("cable"), a.req("core"));
        let index = cable_index(prj, tag)?;
        let id = prj.new_id();
        let row = prj.cables[index].core_row_mut(core, || id).ok_or_else(|| no_core(core, tag))?;
        row.spare = a.value("spare").and_then(Value::as_bool).unwrap_or_default();
        Ok(json!({ "cable": tag, "core": core.trim(), "id": row.id, "spare": row.spare }))
    })
}

fn add_shield(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.req("cable");
        let index = cable_index(prj, tag)?;
        let extent = match a.str("extent") {
            None => ShieldExtent::All,
            Some(e) => ShieldExtent::from_key(e).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown shield extent: {}", e)))?,
        };
        let mut cores = Vec::new();
        // Only a group shield names its cores.
        let names = if extent == ShieldExtent::Group { a.str("cores").unwrap_or_default() } else { "" };
        for name in names.split_whitespace() {
            let id = prj.new_id();
            cores.push(prj.cables[index].core_row_mut(name, || id).ok_or_else(|| no_core(name, tag))?.id);
        }
        let id = prj.new_id();
        let name = a.str("name").map(str::trim).unwrap_or_default().to_string();
        prj.cables[index].shields.push(Shield { id, name, extent, cores });
        Ok(json!({ "cable": tag, "shield": id, "extent": extent.key() }))
    })
}

fn remove_shield(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let tag = a.req("cable");
        let index = cable_index(prj, tag)?;
        let id = a.value("shield").and_then(Value::as_u64).unwrap_or_default();
        let shields = &mut prj.cables[index].shields;
        let at = shields.iter().position(|s| s.id == id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No shield {} on cable {}", id, tag)))?;
        shields.remove(at);
        Ok(json!({ "cable": tag, "removed": id }))
    })
}

#[cfg(test)]
mod tests;
