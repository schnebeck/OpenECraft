//! Region commands (roadmap 2.37): outlines of any shape on a page whose objects take the
//! structure identifiers and property values of the region (`openecraft_core::model::region`).

use crate::builtin::common::*;
use crate::params::{optional, param, Args, Kind, Param};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::geom::{p, P};
use openecraft_core::model::region::{self, Region};
use openecraft_core::model::{Page, Project};
use openecraft_core::properties;
use openecraft_core::structure::{self, Aspect, Giver};
use openecraft_core::symbols::Func;
use openecraft_core::symlib::Symbols;
use openecraft_core::structure_boxes;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Regions;

impl Plugin for Regions {
    fn info(&self) -> Info {
        info("regions", tr_const!("Regions"), tr_const!("Outlines on a page whose objects take their structure identifiers and property values"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const ID: Param = param("id", Kind::Int, tr_const!("Id of the region"));
const NAME: Param = optional("name", Kind::Str, tr_const!("Name of the region"));
const KIND: Param = optional("kind", Kind::Str, tr_const!("Region type: structure_box (default), device_box, macro_box, mounting_panel or a key of your own; for now it only groups regions for the overlap check, every type gives structure identifiers like a structure box"));
const VALUES: Param = optional("values", Kind::Object, tr_const!("Property values the objects inside take while they have none of their own (properties defined with inherit_from_region), e.g. {\"user.zone\": \"Z1\"}; an empty value removes one"));
const ASSIGNMENT: Param = optional("assignment", Kind::Str, tr_const!("Functional assignment (==) the region gives; empty = inherited"));
const FUNCTION: Param = optional("function", Kind::Str, tr_const!("Function (=) the region gives; empty = inherited"));
const INSTALLATION: Param = optional("installation", Kind::Str, tr_const!("Installation site (++) the region gives; empty = inherited"));
const LOCATION: Param = optional("location", Kind::Str, tr_const!("Location (+) the region gives; empty = inherited"));
const OTHER: Param = optional("other", Kind::Str, tr_const!("Other aspect (#) the region gives; empty = inherited"));
const PRODUCT: Param = optional("product", Kind::Str, tr_const!("Product (-) the region gives; empty = inherited"));

/// The commands of the area, run through a [`Ctx`].
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_regions",
        help: tr_const!("Lists the regions of a page (or of all pages) with their outline, what they give and the devices that take it"),
        params: &[optional("page", Kind::Str, tr_const!("Page name as shown by list_pages (default: all pages)"))],
        run: |c, a| list_regions(c.project(), a),
    },
    CtxSpec {
        name: "get_regions_at",
        help: tr_const!("The regions that contain a point or a symbol, innermost first, and the structure in effect there"),
        params: &[
            PAGE,
            optional("x", Kind::Num, tr_const!("X position in mm")),
            optional("y", Kind::Num, tr_const!("Y position in mm (downwards)")),
            optional("symbol", Kind::Int, tr_const!("Id of a symbol on the page: the regions at its insertion point are listed")),
        ],
        run: |c, a| regions_at(c.project(), a),
    },
    CtxSpec {
        name: "add_region",
        help: tr_const!("Draws a region with an outline of any shape: the devices whose main function lies in it take its structure identifiers instead of the page's"),
        params: &[
            PAGE,
            param("points", Kind::Points, tr_const!("Corners of the outline in mm, at least 3, e.g. 0,0 100,0 100,80")),
            NAME,
            KIND,
            ASSIGNMENT,
            FUNCTION,
            INSTALLATION,
            LOCATION,
            OTHER,
            PRODUCT,
            VALUES,
        ],
        run: add_region,
    },
    CtxSpec {
        name: "update_region",
        help: tr_const!("Changes a region (only the given properties); the devices in it follow"),
        params: &[PAGE, ID, optional("points", Kind::Points, tr_const!("New corners of the outline in mm")), NAME, KIND, ASSIGNMENT, FUNCTION, INSTALLATION, LOCATION, OTHER, PRODUCT, VALUES],
        run: update_region,
    },
    CtxSpec {
        name: "delete_region",
        help: tr_const!("Deletes a region; the devices in it take the structure of the place around"),
        params: &[PAGE, ID],
        run: delete_region,
    },
];

fn points_json(r: &Region) -> Value {
    Value::Array(r.polygon.iter().map(|q| json!([q.x, q.y])).collect())
}

/// The devices whose main function lies in `r` and take something from it: its structure
/// identifiers where it is the innermost giver (as `list_structure_boxes` lists those of a box), or
/// a value where it is the innermost region that has one for the key.
fn devices_inside(symbols: &Symbols, pg: &Page, r: &Region) -> Vec<String> {
    let holds = |q| {
        if !r.contains(q) {
            return false;
        }
        let around = pg.regions_at(q);
        let gives_value = r.values.keys().any(|k| around.iter().find(|o| o.values.get(k).is_some_and(|v| !v.is_empty())).is_some_and(|o| o.id == r.id));
        gives_value || (r.gives_structure() && structure::listed_under(pg, q) == Some(Giver::Region(r.id)))
    };
    let mut tags: Vec<String> = pg
        .symbols
        .iter()
        .filter(|s| !s.tag.is_empty() && matches!(symbols.get(&s.sym).map(|d| s.func(&d)), Some(Func::Main { .. })) && holds(s.pos))
        .map(|s| s.tag.clone())
        .collect();
    tags.sort();
    tags.dedup();
    tags
}

fn region_json(prj: &Project, symbols: &Symbols, page: usize, r: &Region) -> Value {
    let pg = &prj.pages[page];
    let aspects: serde_json::Map<String, Value> = Aspect::ALL.into_iter().filter(|a| !r.assigns.get(*a).is_empty()).map(|a| (a.key().to_string(), json!(r.assigns.get(a)))).collect();
    json!({
        "page": pg.name,
        "id": r.id,
        "name": r.name,
        "kind": r.kind(),
        "points": points_json(r),
        "identifiers": r.identifiers(),
        "aspects": aspects,
        "values": r.values,
        "devices": devices_inside(symbols, pg, r),
    })
}

fn list_regions(prj: &Project, a: &Args) -> Result<Value, String> {
    let pages: Vec<usize> = match a.str("page").filter(|s| !s.is_empty()) {
        Some(name) => vec![page_index(prj, name)?],
        None => (0..prj.pages.len()).collect(),
    };
    let symbols = prj.symbol_table();
    Ok(Value::Array(pages.into_iter().flat_map(|i| prj.pages[i].regions.iter().map(|r| region_json(prj, &symbols, i, r)).collect::<Vec<_>>()).collect()))
}

fn regions_at(prj: &Project, a: &Args) -> Result<Value, String> {
    let i = page_index(prj, a.req("page"))?;
    let pg = &prj.pages[i];
    let q = match a.int("symbol") {
        Some(id) => pg.symbols.iter().find(|s| s.id as i64 == id).map(|s| s.pos).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol with id {}", id)))?,
        None => match (a.num("x"), a.num("y")) {
            (Some(x), Some(y)) => p(x, y),
            _ => return Err(tr("Give x and y or a symbol").into()),
        },
    };
    let found: Vec<Value> = pg.regions_at(q).into_iter().map(|r| json!({ "id": r.id, "name": r.name, "kind": r.kind(), "identifiers": r.identifiers(), "values": r.values })).collect();
    Ok(json!({ "x": q.x, "y": q.y, "regions": found, "structure": structure::scope(pg, q).structure() }))
}

fn polygon(a: &Args) -> Result<Vec<P>, String> {
    let poly = region::without_closing_corner(a.points("points").into_iter().map(|[x, y]| p(x, y)).collect());
    region::check_polygon(&poly).map_err(region::Fault::message)?;
    Ok(poly)
}

/// Applies the optional properties of a region.
fn apply(prj: &Project, r: &mut Region, a: &Args) -> Result<(), String> {
    if a.value("points").is_some_and(|v| !v.is_null()) {
        r.polygon = polygon(a)?;
    }
    if let Some(n) = a.str("name") {
        r.name = n.trim().to_string();
    }
    if let Some(k) = a.str("kind") {
        let k = k.trim().to_ascii_lowercase();
        if !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(tr_fmt!("Invalid region type: {}", k));
        }
        r.kind = if k == region::STRUCTURE_BOX { String::new() } else { k };
    }
    for aspect in Aspect::ALL {
        if let Some(v) = a.str(aspect.key()) {
            *r.assigns.get_mut(aspect) = structure::check_identifier_in(&prj.structures.notation, aspect, v)?;
        }
    }
    if let Some(values) = a.value("values").and_then(Value::as_object) {
        for (key, v) in values {
            let text = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                Value::Number(_) | Value::Bool(_) => v.to_string(),
                Value::Array(_) | Value::Object(_) => return Err(tr_fmt!("The value of {} must be a text, a number or true/false", key)),
            };
            // A value is always removed, also one of a property that no longer takes region values.
            if text.trim().is_empty() {
                r.values.remove(key);
                continue;
            }
            let d = properties::valid_key(prj, key).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown property: {}", key)))?;
            if !d.inherit_from_region {
                return Err(tr_fmt!("Property {} is not inherited from regions", key));
            }
            let checked = properties::to_map(d, &d.check(&text)?);
            // A locked property takes no new value; one sent as it is stays (roadmap 2.36).
            if d.locked() && !checked.is_empty() && r.values.get(key) != Some(&checked) {
                return Err(tr_fmt!("{} is locked and cannot be changed", d.title()));
            }
            if checked.is_empty() {
                r.values.remove(key);
            } else {
                r.values.insert(key.clone(), checked);
            }
        }
    }
    Ok(())
}

/// Lets the devices follow the changed regions; the answer lists those that could not.
fn after_change(prj: &mut Project, before: &Project, page: usize, id: u64) -> Value {
    let kept = structure_boxes::follow(prj, before);
    let mut v = prj.pages[page].regions.iter().find(|r| r.id == id).map_or(json!({ "deleted": id }), |r| region_json(prj, &prj.symbol_table(), page, r));
    if !kept.is_empty() {
        v["kept"] = json!(kept);
    }
    v
}

fn add_region(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let i = editable(prj, a.req("page"))?;
        let before = prj.clone();
        // `points` is required, so `apply` sets the outline.
        let mut r = Region { id: prj.new_id(), ..Default::default() };
        apply(prj, &mut r, a)?;
        let id = r.id;
        prj.pages[i].regions.push(r);
        Ok(after_change(prj, &before, i, id))
    })
}

fn update_region(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let i = editable(prj, a.req("page"))?;
        let id = a.int("id").unwrap_or_default() as u64;
        let before = prj.clone();
        let mut r = prj.pages[i].regions.iter().find(|r| r.id == id).cloned().ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No region with id {}", id)))?;
        apply(prj, &mut r, a)?;
        if let Some(slot) = prj.pages[i].regions.iter_mut().find(|x| x.id == id) {
            *slot = r;
        }
        Ok(after_change(prj, &before, i, id))
    })
}

fn delete_region(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let i = editable(prj, a.req("page"))?;
        let id = a.int("id").unwrap_or_default() as u64;
        let before = prj.clone();
        let n = prj.pages[i].regions.len();
        prj.pages[i].regions.retain(|r| r.id != id);
        if prj.pages[i].regions.len() == n {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No region with id {}", id)));
        }
        Ok(after_change(prj, &before, i, id))
    })
}

#[cfg(test)]
mod tests;
