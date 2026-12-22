//! Page commands: list, show, add, change and delete pages and page sections.

use crate::builtin::common::*;
use crate::params::{optional, optional_values, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::engine::{PropRef, Value as Prop};
use openecraft_core::model::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::structure::{self, Aspect, Dt};
use openecraft_core::numbering::{self, PageNumbering};
use openecraft_core::{frame, ops, potentials, sections};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Pages;

impl Plugin for Pages {
    fn info(&self) -> Info {
        info("pages", tr_const!("Pages"), tr_const!("Lists, changes and deletes pages and page sections"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands that work through a [`Ctx`]: the list commands read through `ctx.project()`, what the
/// others change in the pages and in the section table is typed ops.
/// All are listed in `builtin::TYPED`.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_pages",
        help: tr_const!("Lists the pages of the project"),
        params: &[optional("work_area", Kind::Str, tr_const!("Only the pages of this work area (list_structure)"))],
        run: |c, a| list_pages(c.project(), a),
    },
    CtxSpec {
        name: "get_page",
        help: tr_const!("Shows the content of a page: symbols with their connection point positions, wires and texts"),
        params: &[PAGE],
        run: |c, a| get_page(c.project(), a),
    },
    CtxSpec {
        name: "list_cross_references",
        help: tr_const!("Cross references"),
        params: &[
            optional("id", Kind::Int, tr_const!("Symbol ID")),
            optional("page", Kind::Str, tr_const!("Page")),
        ],
        run: |c, a| list_cross_references(c.project(), a),
    },
    CtxSpec {
        name: "list_sections",
        help: tr_const!("Lists the page sections in tree order; the page names start with the section number"),
        params: &[],
        run: |c, a| list_sections(c.project(), a),
    },
    CtxSpec {
        name: "set_cross_references",
        help: tr_const!("Sets how cross references are shown (only the given settings) and shows the settings"),
        params: &[
            optional("prefix", Kind::Str, tr_const!("In front of the page name (default /)")),
            optional("separator", Kind::Str, tr_const!("Between page and column (default .)")),
            optional("row", Kind::Bool, tr_const!("Show the row after the column")),
            optional("row_separator", Kind::Str, tr_const!("Between column and row when row is shown (default: same as separator; empty string joins them, e.g. /3.4B)")),
            optional("structure", Kind::Str, tr_const!("Structure of the target page: different (default), always or never")),
            optional("page", Kind::Str, tr_const!("Page of the target: full (default) or local (number within the section if both pages are in the same section)")),
            optional("interruptions", Kind::Str, tr_const!("Interruption points refer to: all (default), star, pairs or chain")),
            optional("interruption_text", Kind::Str, tr_const!("Cross reference text of interruption points with placeholders: {ref} (default), {page}, {column}, {device}, {device.short}, {pin}, {label}")),
            optional("contact_image", Kind::Bool, tr_const!("Draw the contact image of coils and overload relays (default true)")),
            optional("contact_image_devices", Kind::Bool, tr_const!("Other main functions (motor protection switches, circuit breakers …) draw a contact image of their auxiliary contacts too (default false)")),
            optional_values("contact_image_place", tr_const!("Where contact images are drawn: symbol (below the symbol, default) or bottom (at the bottom of the page)"), &ContactImagePlace::KEYS),
            optional_values("contact_image_form", tr_const!("How contact images are drawn: mirror (the contacts with their connection points, default) or cross (the cross references below a normally open and a normally closed contact)"), &ContactImageForm::KEYS),
            optional("first_only", Kind::Bool, tr_const!("Show only the first cross reference to each representation type: the first main function, device box (default false)")),
        ],
        run: set_cross_references,
    },
    CtxSpec {
        name: "add_section",
        help: tr_const!("Adds a page section with the next free number"),
        params: &[
            optional("parent", Kind::Str, tr_const!("Section to add a subsection to (default: top level)")),
            optional("number", Kind::Str, tr_const!("Number within the parent (default: the next free one)")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        run: add_section,
    },
    CtxSpec {
        name: "set_section",
        help: tr_const!("Changes number, description or parent of a page section; the names of its pages follow"),
        params: &[
            SECTION,
            optional("number", Kind::Str, tr_const!("New number within the parent")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("parent", Kind::Str, tr_const!("Moves the section into this one (empty = top level)")),
            optional("move", Kind::Str, tr_const!("up or down: swaps place and number with the neighbouring section")),
            optional("before", Kind::Str, tr_const!("Moves the section before this section of its parent (or of the parent given); it keeps its number unless that number is taken there (renumber with renumber_pages sections)")),
        ],
        run: set_section,
    },
    CtxSpec {
        name: "delete_section",
        help: tr_const!("Deletes a page section; its pages and subsections go to the section above"),
        params: &[SECTION],
        run: delete_section,
    },
    CtxSpec {
        name: "set_section_separator",
        help: tr_const!("Sets what stands between the section and the page number in page names (C.1, C1, C-1); the names of the pages follow"),
        params: &[param("separator", Kind::Str, tr_const!(". (default), empty for none or another character such as -"))],
        run: set_section_separator,
    },
    CtxSpec {
        name: "set_page",
        help: tr_const!("Changes name, description or structure of a page"),
        params: &[
            PAGE,
            optional("name", Kind::Str, tr_const!("New page name")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("frame", Kind::Str, tr_const!("Plot frame (list_frames); empty = the project default")),
            optional("title_block", Kind::Str, tr_const!("Title block (list_title_blocks); empty = the project default")),
            optional("scale", Kind::Num, tr_const!("Drawing scale: real length per millimetre on the page, e.g. 50 for 1 : 50 (sizes of shapes, new dimensions)")),
            optional("grid", Kind::Num, tr_const!("Grid size of the page in mm, one of the editor's grid sizes (View › Grid size), which the editor snaps to on it (schematic, overview and graphics pages only); 0: none of its own, the user's grid size applies")),
            optional("assignment", Kind::Str, tr_const!("Functional assignment aspect (==) of the page; the devices on the page move along")),
            optional("function", Kind::Str, tr_const!("Function aspect (=) of the page; the devices on the page move along")),
            optional("installation", Kind::Str, tr_const!("Installation site aspect (++) of the page; the devices on the page move along")),
            optional("location", Kind::Str, tr_const!("Location aspect (+) of the page; the devices on the page move along")),
            optional("other", Kind::Str, tr_const!("Other aspect (#) of the page; the devices on the page move along")),
            optional("product", Kind::Str, tr_const!("Higher-level product aspect (-) of the page; the devices on the page move along")),
            DOCUMENT,
            optional("section", Kind::Str, tr_const!("Moves the page into this section (list_sections; empty = top level); its name gets the section number")),
            optional("before", Kind::Str, tr_const!("Moves the page before this page of its section (or of the section given)")),
            optional("condition", Kind::Str, tr_const!("On a page of a project template: OPTION=value, OPTION!=value, OPTION=a|b joined by & (parameters and formulas of get_template); a project started from the template leaves the page out when it does not hold. Empty: always")),
            optional("tags", Kind::Bool, tr_const!("Installation plan: the device tags beside the symbols")),
            optional("circuit_colors", Kind::Bool, tr_const!("Installation plan: symbols and connections in the colour of their circuit, with a legend")),
            optional("connections", Kind::Bool, tr_const!("Installation plan: the connections of the circuits from device to device")),
            optional("room_names", Kind::Bool, tr_const!("Installation plan: the names of the rooms")),
            optional("room_descriptions", Kind::Bool, tr_const!("Installation plan: the descriptions of the rooms (those of their location identifiers)")),
            optional("legend", Kind::Bool, tr_const!("Installation plan: the legend of the circuits")),
            optional("legend_at", Kind::Str, tr_const!("Installation plan: where the legend stands: right, left, top or bottom")),
            optional("tag_size", Kind::Num, tr_const!("Installation plan: font size of the device tags in pt")),
            optional("room_size", Kind::Num, tr_const!("Installation plan: font size of the rooms in pt")),
            optional("legend_size", Kind::Num, tr_const!("Installation plan: font size of the legend in pt")),
            optional("symbol_scale", Kind::Num, tr_const!("Installation plan: size of the device symbols in % (100: the usual size)")),
            optional("cabinet_scale", Kind::Num, tr_const!("Installation plan: size of the cabinet symbols in % (100: their footprint)")),
            optional("rooms", Kind::Str, tr_const!("Installation plan: the rooms the page is about, comma separated (the rest of the level is cut off at the edge); empty: the whole level")),
            optional("tag_parts", Kind::Str, tr_const!("Installation plan: the aspects of the device tags shown, comma separated (assignment, function, installation, location, other, product or ==, =, ++, +, #, -); all: the full tag")),
            optional("view", Kind::Str, tr_const!("Model view: the direction its first view looks from: front, back, left, right, top or iso (set_model_view for further views)")),
            optional("section_axis", Kind::Str, tr_const!("Model view: the axis (x, y or z) of the plane the model is cut at; none: no section")),
            optional("section_at", Kind::Num, tr_const!("Model view: where the section plane cuts its axis in mm (what lies beyond is left out)")),
            optional("section_flip", Kind::Bool, tr_const!("Model view: leave out what lies before the section plane instead")),
            optional("explode", Kind::Num, tr_const!("Model view: how far the parts move apart (0: not exploded, 1: twice as far from the middle)")),
            optional("explode_axis", Kind::Str, tr_const!("Model view: the axis (x, y or z) the parts move apart along")),
            optional("dimension", Kind::Str, tr_const!("Model view: adds a dimension between two points of the model in mm: x1,y1,z1,x2,y2,z2; none: removes all dimensions")),
            optional("lineup", Kind::Bool, tr_const!("Model view: the whole line-up the enclosure is bayed in instead of the enclosure alone")),
            optional("mounting_face", Kind::Str, tr_const!("Mounting layout: the one face shown alone, larger and with the legend plates of its devices (plate, door, left, right, rear, roof or bottom); all: every face that carries items")),
        ],
        run: set_page,
    },
    CtxSpec {
        name: "set_model_view",
        help: tr_const!("Changes, adds or removes a view of a model view page: direction, doors, overall dimensions and place on the page (all views at the scale of the page, set_page --scale)"),
        params: &[
            PAGE,
            optional("view", Kind::Int, tr_const!("Number of the view: 1 is the first one, with the section, the explosion and the hand dimensions; none: a new view")),
            optional("dir", Kind::Str, tr_const!("The direction the view looks from: front, back, left, right, top or iso")),
            optional("doors", Kind::Bool, tr_const!("The doors shown closed (otherwise they are left out and the inside shows)")),
            optional("overall_dimensions", Kind::Bool, tr_const!("The overall width and height dimensioned (the depth in a top view; not in an isometric view)")),
            optional("at", Kind::Str, tr_const!("The middle of the view on the page in mm from the top left corner of the drawing area: x,y; auto: beside the other views")),
            optional("remove", Kind::Bool, tr_const!("Removes the view (not the first one)")),
        ],
        run: set_model_view,
    },
    CtxSpec {
        name: "duplicate_pages",
        help: tr_const!("Copies pages within the project: the copies get free page names and their devices, strips, plugs and cables new tags, so that their cross references stay among the copies"),
        params: &[
            param("pages", Kind::Str, tr_const!("The pages to copy (names separated by commas)")),
            optional("after", Kind::Str, tr_const!("Inserts the copies after this page (default: after the last of the pages copied)")),
        ],
        run: duplicate_pages,
    },
    CtxSpec {
        name: "delete_page",
        help: tr_const!("Deletes a page"),
        params: &[PAGE],
        run: delete_page,
    },
    CtxSpec {
        name: "renumber_pages",
        help: tr_const!("Numbers the pages with a start value and step; released pages keep their name"),
        params: &[
            optional("start", Kind::Int, tr_const!("First page number (default 1)")),
            optional("step", Kind::Int, tr_const!("Counting step (default 1)")),
            optional("per_structure", Kind::Bool, tr_const!("Start again on every page whose designation (structure and document kind) differs from the page before")),
            optional("subpages", Kind::Bool, tr_const!("Pages with a suffix (3.a) stay sub-pages of the page before (default true)")),
            optional("sections", Kind::Bool, tr_const!("Number the sections 1, 2, 3 … on every level first")),
            optional("pages", Kind::Str, tr_const!("Only these pages (names separated by commas)")),
        ],
        run: renumber_pages,
    },
    CtxSpec {
        name: "sort_pages",
        help: tr_const!("Sorts the pages by their designation within the sections: by the levels of the page tree (all aspects without), the codes of a page aspect in the order of their definition, then by page number"),
        params: &[],
        run: sort_pages,
    },
    CtxSpec {
        name: "list_page_types",
        help: tr_const!("Lists the page types: the built-in ones and those of the project, with their flags"),
        params: &[],
        run: |c, _| Ok(list_page_types(c.project())),
    },
    CtxSpec {
        name: "define_page_type",
        help: tr_const!("Adds or changes a page type of the project based on a built-in one; a type with the key of a built-in one takes its place"),
        params: &[
            param("key", Kind::Str, tr_const!("Key of the type")),
            optional("name", Kind::Str, tr_const!("Name")),
            optional("base", Kind::Str, tr_const!("Key of the built-in type whose pages may take it (list_page_types)")),
            optional("flags", Kind::Str, tr_const!("Flags separated by commas: analysed, autoconnect, report, graphic, planning, topology")),
            optional("remove", Kind::Bool, tr_const!("Remove the type: its pages take the built-in type of their kind")),
        ],
        run: |c, a| c.edit(|prj| define_page_type(prj, a)),
    },
    CtxSpec {
        name: "set_page_type",
        help: tr_const!("Gives a page a type based on the built-in type of its kind; a graphic type is refused for a page with functions"),
        params: &[PAGE, param("type", Kind::Str, tr_const!("Key of the type (list_page_types)"))],
        run: |c, a| set_page_type(c, a),
    },
];

/// The page aspect `document` (see `structure::PAGE_ASPECTS`).
pub const DOCUMENT: crate::params::Param = optional("document", Kind::Str, tr_const!("Document kind (&) of the page, e.g. EFS (codes: list_structure); empty: none"));

fn section_json(prj: &Project, id: u64) -> Value {
    let s = sections::get(prj, id).cloned().unwrap_or_default();
    json!({
        "number": sections::full_number(prj, id),
        "description": s.description,
        "parent": sections::full_number(prj, s.parent),
        "pages": prj.pages.iter().filter(|p| p.section == id).map(|p| p.name.clone()).collect::<Vec<_>>(),
    })
}

fn sort_pages(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    let changed = ctx.edit(|p| Ok(openecraft_core::page_tree::sort_pages(p)))?;
    let prj = ctx.project();
    Ok(json!({ "changed": changed, "pages": prj.pages.iter().map(structure::page_full_name).collect::<Vec<_>>() }))
}

fn list_sections(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(sections::tree(prj).into_iter().map(|(id, _)| section_json(prj, id)).collect())
}

fn add_section(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let parent = section_id(prj, a.str("parent").unwrap_or_default())?;
        let id = sections::add(prj, parent, a.str("description").unwrap_or_default());
        if let Some(n) = a.str("number") {
            if let Err(e) = sections::set_number(prj, id, n) {
                prj.sections.retain(|s| s.id != id);
                return Err(tr(e).into());
            }
        }
        Ok(section_json(prj, id))
    })
}

fn set_section(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = section_id(prj, a.req("section"))?;
        if id == 0 {
            return Err(tr("Give a section").into());
        }
        let before = match a.str("before").map(str::trim) {
            Some(b) if !b.is_empty() => Some((b, section_id(prj, b)?)),
            _ => None,
        };
        let parent_of = |prj: &Project, s: u64| sections::get(prj, s).map_or(0, |s| s.parent);
        match (a.str("parent"), before) {
            (p, Some((name, b))) => {
                let parent = match p {
                    Some(p) => section_id(prj, p)?,
                    None => parent_of(prj, b),
                };
                if parent_of(prj, b) != parent {
                    return Err(tr_fmt!("{} is not in that section", name));
                }
                sections::place_section(prj, id, parent, Some(b)).map_err(tr)?;
            }
            (Some(p), None) => {
                let parent = section_id(prj, p)?;
                sections::set_parent(prj, id, parent).map_err(tr)?;
            }
            (None, None) => {}
        }
        if let Some(n) = a.str("number") {
            sections::set_number(prj, id, n).map_err(tr)?;
        }
        if let Some(d) = a.str("description") {
            if let Some(s) = prj.sections.iter_mut().find(|s| s.id == id) {
                s.description = d.into();
            }
        }
        match a.str("move").map(|m| m.trim().to_ascii_lowercase()) {
            Some(m) if m == "up" || m == "down" => {
                sections::move_section(prj, id, m == "up");
            }
            Some(m) => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", m))),
            None => {}
        }
        Ok(section_json(prj, id))
    })
}

fn delete_section(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = section_id(prj, a.req("section"))?;
        if id == 0 {
            return Err(tr("Give a section").into());
        }
        let number = sections::full_number(prj, id);
        sections::delete(prj, id).map_err(tr)?;
        Ok(json!({ "deleted": number }))
    })
}

fn set_section_separator(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        sections::set_page_separator(prj, a.req("separator").trim()).map_err(tr)?;
        Ok(json!({ "separator": sections::page_separator(prj), "pages": prj.pages.iter().map(|p| p.name.clone()).collect::<Vec<_>>() }))
    })
}

fn list_pages(prj: &Project, a: &Args) -> Result<Value, String> {
    let area = match a.str("work_area") {
        Some(name) => Some(prj.structures.work_area(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No work area named {}", name)))?),
        None => None,
    };
    let pages = prj.pages.iter().enumerate().filter(|(_, pg)| area.is_none_or(|w| w.shows_page(pg))).map(|(i, pg)| {
        let mut v = page_json(pg);
        v["section"] = sections::full_number(prj, sections::of_page(prj, i)).into();
        v["symbols"] = pg.symbols.len().into();
        v["wires"] = pg.wires.len().into();
        v["texts"] = pg.texts.len().into();
        v
    });
    Ok(Value::Array(pages.collect()))
}

fn get_page(prj: &Project, a: &Args) -> Result<Value, String> {
    let pi = page_index(prj, a.req("page"))?;
    let pg = &prj.pages[pi];
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let numbers = openecraft_core::wirenum::wire_numbers(prj, &open, Some(pi));
    let mut v = page_json(pg);
    let symbols = prj.symbol_table();
    v["symbols"] = pg
        .symbols
        .iter()
        .map(|s| {
            let mut v = symbol_json(prj, &symbols, s);
            v["placed_properties"] = s.props.iter().map(|pp| json!({ "key": pp.key, "dx": pp.offset.x, "dy": pp.offset.y, "size": pp.size, "hidden": pp.text.hidden, "dock_to": pp.position.dock.as_ref().map(|d| d.to.as_str()) })).collect();
            v
        })
        .collect();
    v["wires"] = pg
        .wires
        .iter()
        .map(|w| {
            let auto = potentials::props_of_wire(prj, &nl, &open, w.id);
            json!({
                "id": w.id,
                "from": xy(w.a),
                "to": xy(w.b),
                "number": numbers.get(&w.id).cloned().unwrap_or_default(),
                "color": w.color,
                "cross_section": w.cross_section,
                "class": w.class,
                "cable": w.cable,
                "core": w.core,
                "bezier_offsets": w.bend.map(|b| b.map(xy)),
                "core_offset": w.core_offset.map(xy),
                "cable_offset": w.cable_offset.map(xy),
                "potential": auto.potential,
                "resulting_color": auto.color,
                "resulting_cross_section": auto.cross_section,
            })
        })
        .collect();
    v["texts"] = pg.texts.iter().map(|t| json!({ "id": t.id, "x": t.pos.x, "y": t.pos.y, "text": t.text, "size": t.size })).collect();
    v["shapes"] = serde_json::to_value(pg.graphics().shapes()).unwrap_or_default();
    if !pg.structure_boxes.is_empty() {
        v["structure_boxes"] = serde_json::to_value(&pg.structure_boxes).unwrap_or_default();
    }
    if !pg.regions.is_empty() {
        v["regions"] = serde_json::to_value(&pg.regions).unwrap_or_default();
    }
    Ok(v)
}

/// The keys of [`set_page`] for the options of an installation plan page.
const PLAN_KEYS: [&str; 14] = ["tags", "circuit_colors", "connections", "room_names", "room_descriptions", "legend", "legend_at", "tag_size", "room_size", "legend_size", "symbol_scale", "cabinet_scale", "tag_parts", "rooms"];

/// The options of an installation plan page with the values given, checked: `None` when
/// none is given.
fn plan_of(prj: &Project, i: usize, a: &Args) -> Result<Option<PlanView>, String> {
    if !PLAN_KEYS.iter().any(|k| a.value(k).is_some()) {
        return Ok(None);
    }
    let PageKind::InstallationPlan(level) = prj.pages[i].kind else {
        return Err(tr_fmt!("Page {} is no installation plan", prj.pages[i].name));
    };
    let mut plan = prj.pages[i].plan.clone();
    for (key, v) in [("tags", &mut plan.tags), ("circuit_colors", &mut plan.circuit_colors), ("connections", &mut plan.connections), ("room_names", &mut plan.room_names), ("room_descriptions", &mut plan.room_descriptions), ("legend", &mut plan.legend)] {
        if let Some(b) = a.value(key).and_then(Value::as_bool) {
            *v = b;
        }
    }
    if let Some(at) = a.str("legend_at") {
        plan.legend_at = openecraft_core::model::LegendAt::ALL.into_iter().find(|l| l.key().eq_ignore_ascii_case(at.trim())).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown legend position: {} (right, left, top or bottom)", at)))?;
    }
    for (key, v, lo, hi) in [("tag_size", &mut plan.tag_size, 2.0, 72.0), ("room_size", &mut plan.room_size, 2.0, 72.0), ("legend_size", &mut plan.legend_size, 2.0, 72.0), ("symbol_scale", &mut plan.symbol_scale, 10.0, 1000.0), ("cabinet_scale", &mut plan.cabinet_scale, 10.0, 1000.0)] {
        if let Some(x) = num_in(a, key, lo, hi)? {
            *v = x;
        }
    }
    if let Some(t) = a.str("tag_parts") {
        let t = t.trim();
        let mut parts = openecraft_core::model::TagParts::NONE;
        if t.is_empty() || t.eq_ignore_ascii_case("all") {
            parts = openecraft_core::model::TagParts::default();
        } else {
            for k in t.split(',').map(str::trim).filter(|k| !k.is_empty()) {
                *parts.get_mut(Aspect::from_key(k).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown aspect: {}", k)))?) = true;
            }
        }
        plan.tag_parts = parts;
    }
    if let Some(t) = a.str("rooms") {
        let names: Vec<String> = t.split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect();
        let on_level = openecraft_core::panel::buildings::rooms_on(&prj.layout, level);
        if let Some(n) = names.iter().find(|n| !on_level.iter().any(|&ri| prj.layout.enclosures[ri].name == **n)) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No room named {} on the level of the page", n)));
        }
        plan.rooms = names;
    }
    Ok(Some(plan))
}

/// The keys of [`set_page`] for the options of a model view page.
const MODEL_KEYS: [&str; 8] = ["view", "section_axis", "section_at", "section_flip", "explode", "explode_axis", "dimension", "lineup"];

fn axis(t: &str) -> Result<Axis3, String> {
    Axis3::ALL.into_iter().find(|x| x.key().eq_ignore_ascii_case(t.trim())).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown axis: {} (x, y or z)", t)))
}

/// The options of a model view page with the values given, checked: `None` when none is given.
fn model_of(prj: &Project, i: usize, a: &Args) -> Result<Option<ModelView>, String> {
    if !MODEL_KEYS.iter().any(|k| a.value(k).is_some()) {
        return Ok(None);
    }
    if !matches!(prj.pages[i].kind, PageKind::Model(_)) {
        return Err(tr_fmt!("Page {} is no model view", prj.pages[i].name));
    }
    let mut m = prj.pages[i].model.clone();
    if let Some(v) = a.str("view") {
        m.dir = view_dir(v)?;
    }
    if let Some(t) = a.str("section_axis") {
        m.section = match t.trim().to_ascii_lowercase().as_str() {
            "" | "none" => None,
            _ => {
                let ax = axis(t)?;
                let enc = prj.layout.enclosures.iter().find(|e| matches!(prj.pages[i].kind, PageKind::Model(id) if id == e.id));
                Some(match (m.section, enc) {
                    (Some(s), _) => SectionPlane { axis: ax, ..s },
                    (None, Some(e)) => SectionPlane::through_middle(ax, e),
                    (None, None) => SectionPlane { axis: ax, ..Default::default() },
                })
            }
        };
    }
    if let Some(at) = num_in(a, "section_at", -100_000.0, 100_000.0)? {
        m.section.as_mut().ok_or_else(|| tr("Set section_axis first").to_string())?.at = at;
    }
    if let Some(flip) = a.value("section_flip").and_then(Value::as_bool) {
        m.section.as_mut().ok_or_else(|| tr("Set section_axis first").to_string())?.flip = flip;
    }
    if let Some(x) = num_in(a, "explode", 0.0, 10.0)? {
        m.explode = x;
    }
    if let Some(t) = a.str("explode_axis") {
        m.explode_axis = axis(t)?;
    }
    if let Some(on) = a.value("lineup").and_then(Value::as_bool) {
        m.lineup = on;
    }
    if let Some(t) = a.str("dimension") {
        if t.trim().eq_ignore_ascii_case("none") {
            m.dimensions.clear();
        } else {
            let v: Vec<f32> = t.split(',').map(|n| n.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|_| tr_fmt!("Not six numbers x1,y1,z1,x2,y2,z2: {}", t))?;
            if v.len() != 6 || v.iter().any(|n| !n.is_finite()) {
                return Err(tr_fmt!("Not six numbers x1,y1,z1,x2,y2,z2: {}", t));
            }
            m.dimensions.push(HandDim { a: [v[0], v[1], v[2]], b: [v[3], v[4], v[5]] });
        }
    }
    Ok(Some(m))
}

fn view_dir(t: &str) -> Result<ViewDir, String> {
    ViewDir::of_key(t).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown view: {} (front, back, left, right, top or iso)", t)))
}

fn set_model_view(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let i = unlocked(ctx.project(), a.req("page"))?;
    let pg = &ctx.project().pages[i];
    if !matches!(pg.kind, PageKind::Model(_)) {
        return Err(tr_fmt!("Page {} is no model view", pg.name));
    }
    let (id, mut m) = (pg.id, pg.model.clone());
    let count = m.views.len() + 1;
    let n = int_in(a, "view", 1, count as i64)?.map_or(count + 1, |n| n as usize);
    if a.value("remove").and_then(Value::as_bool) == Some(true) {
        match n {
            1 => return Err(tr("The first view of a model view page cannot be removed").to_string()),
            n if n > count => return Err(tr("Name the view to remove (view)").to_string()),
            n => {
                m.views.remove(n - 2);
            }
        }
    } else {
        let mut v = match m.places().get(n - 1) {
            Some(v) => *v,
            None => ViewPlace { dir: view_dir(a.str("dir").ok_or_else(|| tr("A new view needs its direction (dir)").to_string())?)?, ..ViewPlace::default() },
        };
        if let Some(t) = a.str("dir") {
            v.dir = view_dir(t)?;
        }
        if let Some(on) = a.value("doors").and_then(Value::as_bool) {
            v.doors = on;
        }
        if let Some(on) = a.value("overall_dimensions").and_then(Value::as_bool) {
            v.overall = on;
        }
        if let Some(t) = a.str("at") {
            v.at = match t.trim().to_ascii_lowercase().as_str() {
                "" | "auto" => None,
                _ => {
                    let xy: Vec<f32> = t.split(',').map(|n| n.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|_| tr_fmt!("Not two numbers x,y: {}", t))?;
                    match xy[..] {
                        [x, y] if x.is_finite() && y.is_finite() => Some([x, y]),
                        _ => return Err(tr_fmt!("Not two numbers x,y: {}", t)),
                    }
                }
            };
        }
        if n > count {
            m.views.push(v);
        } else {
            m.set_place(n - 1, v);
        }
    }
    let views = model_views_json(&m);
    ctx.set(id, PropRef::PageModel, Prop::Model(Box::new(m)))?;
    Ok(json!({ "page": ctx.project().pages[i].name, "views": views }))
}

fn set_page(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let i = unlocked(ctx.project(), a.req("page"))?;
    let id = ctx.project().pages[i].id;
    if let Some(name) = a.str("name") {
        let prj = ctx.project();
        let name = structure::page_name::check(prj, Some(i), name, &structure::page_designation(&prj.pages[i]))?;
        ctx.set(id, PropRef::PageName, Prop::Text(name))?;
    }
    if let Some(d) = a.str("description") {
        ctx.set(id, PropRef::PageDescription, Prop::Text(d.into()))?;
    }
    if let Some(c) = a.str("condition") {
        ctx.set(id, PropRef::PageCondition, Prop::Text(c.trim().into()))?;
        let prj = ctx.project();
        if let Some(p) = openecraft_core::project_templates::problems(prj).into_iter().find(|p| p.starts_with(&tr_fmt!("Page {}: {}", prj.pages[i].name, ""))) {
            return Err(p);
        }
    }
    if let Some(f) = a.str("frame") {
        if !f.is_empty() && !frame::names(ctx.project()).iter().any(|n| n == f) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No plot frame named {}", f)));
        }
        ctx.set(id, PropRef::PageFrame, Prop::Text(f.into()))?;
    }
    if let Some(t) = a.str("title_block") {
        if !t.is_empty() && !openecraft_core::forms::names(ctx.project()).iter().any(|n| n == t) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block named {}", t)));
        }
        ctx.set(id, PropRef::PageTitleBlock, Prop::Text(t.into()))?;
    }
    if let Some(s) = num_in(a, "scale", 0.001, 100_000.0)? {
        ctx.set(id, PropRef::PageScale, Prop::Num(s))?;
    }
    // Only the sizes the editor offers (`Page::GRIDS`), on the pages it snaps on; 0 clears it anywhere.
    if let Some(g) = a.num("grid") {
        if g != 0.0 && !Page::GRIDS.contains(&g) {
            let sizes = Page::GRIDS.map(|s| s.to_string()).join(", ");
            return Err(tr_fmt!("{} must be 0 or one of {}", "grid", sizes));
        }
        if g != 0.0 && !ctx.project().pages[i].kind.is_drawing() {
            return Err(tr("Only schematic, overview and graphics pages keep a grid size").to_string());
        }
        ctx.set(id, PropRef::PageGrid, Prop::Num(g))?;
    }
    if let Some(t) = a.str("mounting_face") {
        if !matches!(ctx.project().pages[i].kind, PageKind::Mounting(_)) {
            return Err(tr_fmt!("Page {} is no mounting layout", ctx.project().pages[i].name));
        }
        let key = match t.trim().to_ascii_lowercase().as_str() {
            "" | "all" => String::new(),
            k => match openecraft_core::panel::Face::from_key(k).filter(|f| openecraft_core::panel::Face::ALL.contains(f)) {
                Some(f) => f.key().to_string(),
                None => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown face: {}", t))),
            },
        };
        ctx.set(id, PropRef::PageMountingFace, Prop::Text(key))?;
    }
    if let Some(plan) = plan_of(ctx.project(), i, a)? {
        ctx.set(id, PropRef::PagePlan, Prop::Plan(Box::new(plan)))?;
    }
    if let Some(model) = model_of(ctx.project(), i, a)? {
        ctx.set(id, PropRef::PageModel, Prop::Model(Box::new(model)))?;
    }
    if Aspect::ALL.iter().any(|asp| a.str(asp.key()).is_some()) {
        let mut dt = Dt::of_page(&ctx.project().pages[i]);
        for asp in Aspect::ALL {
            if let Some(v) = a.str(asp.key()) {
                *dt.get_mut(asp) = openecraft_core::structure::check_identifier_in(&ctx.project().structures.notation, asp, v)?;
            }
        }
        // The devices on the page move along: renaming them reaches the whole project.
        ctx.edit(|p| {
            ops::set_page_structure(p, i, &dt, true);
            Ok(())
        })?;
    }
    for kind in structure::PAGE_ASPECTS {
        if let Some(v) = a.str(kind.key) {
            let code = structure::check_code(kind, v)?;
            ctx.edit(|p| {
                structure::set_page_aspect(p, i, kind, &code);
                Ok(())
            })?;
        }
    }
    let mut i = i;
    let before = match a.str("before").map(str::trim) {
        Some(b) if !b.is_empty() => Some((b, page_index(ctx.project(), b)?)),
        _ => None,
    };
    match (a.str("section"), before) {
        (s, Some((name, b))) => {
            let section = match s {
                Some(s) => section_id(ctx.project(), s)?,
                None => sections::of_page(ctx.project(), b),
            };
            if sections::of_page(ctx.project(), b) != section {
                return Err(tr_fmt!("{} is not in that section", name));
            }
            i = ctx.edit(|p| sections::move_page_to(p, i, section, Some(b)).map_err(|e| tr(e).to_string()))?;
        }
        (Some(s), None) => {
            let section = section_id(ctx.project(), s)?;
            i = ctx.edit(|p| sections::move_page(p, i, section).map_err(|e| tr(e).to_string()))?;
        }
        (None, None) => {}
    }
    let prj = ctx.project();
    let mut v = page_json(&prj.pages[i]);
    v["section"] = sections::full_number(prj, sections::of_page(prj, i)).into();
    Ok(v)
}

fn set_cross_references(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let x = &mut prj.xref;
        if let Some(v) = a.str("prefix") {
            x.prefix = v.to_string();
        }
        if let Some(v) = a.str("separator") {
            x.separator = v.to_string();
        }
        if let Some(v) = a.value("row").and_then(Value::as_bool) {
            x.row = v;
        }
        if let Some(v) = a.str("row_separator") {
            x.row_separator = if v == x.separator { None } else { Some(v.to_string()) };
        }
        if let Some(v) = a.value("contact_image").and_then(Value::as_bool) {
            x.hide_contact_image = !v;
        }
        if let Some(v) = a.value("contact_image_devices").and_then(Value::as_bool) {
            x.contact_image_devices = v;
        }
        if let Some(v) = a.value("first_only").and_then(Value::as_bool) {
            x.first_only = v;
        }
        if let Some(v) = a.str("contact_image_place") {
            x.contact_image_place = ContactImagePlace::from_code(v.trim()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", v)))?;
        }
        if let Some(v) = a.str("contact_image_form") {
            x.contact_image_form = ContactImageForm::from_code(v.trim()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", v)))?;
        }
        if let Some(v) = a.str("structure") {
            x.structure = match v.trim().to_ascii_lowercase().as_str() {
                "different" => XrefStructure::Different,
                "always" => XrefStructure::Always,
                "never" => XrefStructure::Never,
                other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", other))),
            };
        }
        if let Some(v) = a.str("page") {
            x.page = match v.trim().to_ascii_lowercase().as_str() {
                "full" => XrefPage::Full,
                "local" => XrefPage::LocalInSection,
                other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", other))),
            };
        }
        if let Some(v) = a.str("interruptions") {
            x.interruptions = match v.trim().to_ascii_lowercase().as_str() {
                "all" => InterruptionMode::All,
                "star" => InterruptionMode::Star,
                "pairs" => InterruptionMode::Pairs,
                "chain" => InterruptionMode::Chain,
                other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown setting: {}", other))),
            };
        }
        if let Some(v) = a.str("interruption_text") {
            x.interruption_text = if v.trim().is_empty() { DEFAULT_INTERRUPTION_TEXT.to_string() } else { v.to_string() };
        }
        let structure = match x.structure {
            XrefStructure::Different => "different",
            XrefStructure::Always => "always",
            XrefStructure::Never => "never",
        };
        let page = match x.page {
            XrefPage::Full => "full",
            XrefPage::LocalInSection => "local",
        };
        let interruptions = match x.interruptions {
            InterruptionMode::All => "all",
            InterruptionMode::Star => "star",
            InterruptionMode::Pairs => "pairs",
            InterruptionMode::Chain => "chain",
        };
        Ok(json!({ "prefix": x.prefix, "separator": x.separator, "row": x.row, "row_separator": x.effective_row_separator(), "structure": structure, "page": page, "interruptions": interruptions, "interruption_text": x.interruption_text, "contact_image": !x.hide_contact_image, "contact_image_devices": x.contact_image_devices, "contact_image_place": x.contact_image_place.code(), "contact_image_form": x.contact_image_form.code(), "first_only": x.first_only }))
    })
}

fn list_cross_references(prj: &Project, a: &Args) -> Result<Value, String> {
    let selected_page = a.str("page").map(|name| page_index(prj, name)).transpose()?;
    let selected_id = a.int("id").map(|id| u64::try_from(id).map_err(|_| tr_fmt!("Not a symbol id: {}", id))).transpose()?;
    let idx = openecraft_core::index::Index::build(prj);
    let mut rows = Vec::new();
    for (pi, page) in prj.pages.iter().enumerate().filter(|(pi, _)| selected_page.is_none_or(|p| p == *pi)) {
        for symbol in page.symbols.iter().filter(|s| selected_id.is_none_or(|id| id == s.id)) {
            let Some(def) = prj.symbol(&symbol.sym) else { continue };
            let refs = openecraft_core::references::shown(prj, &idx, pi, &def, symbol);
            rows.push(json!({"id":symbol.id,"page":page.name,"tag":symbol.tag,
                "text":openecraft_core::references::text(&refs),
                "references":refs.iter().map(|r|json!({"text":r.text,"page":r.page.map(|p|prj.pages[p].name.as_str()),"id":(r.sym_id != 0).then_some(r.sym_id)})).collect::<Vec<_>>() }));
        }
    }
    Ok(rows.into())
}

fn renumber_pages(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let defaults = PageNumbering::default();
    let start = a.int("start").unwrap_or(defaults.start.into());
    let step = a.int("step").unwrap_or(defaults.step.into());
    if !(0..=u32::MAX as i64).contains(&start) {
        return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The first page number must not be negative").to_string()));
    }
    if !(1..=u32::MAX as i64).contains(&step) {
        return Err(crate::coded(crate::ErrorKind::OutOfRange, tr("The counting step must be at least 1").to_string()));
    }
    let opts = PageNumbering {
        start: start as u32,
        step: step as u32,
        per_structure: a.flag("per_structure"),
        subpages: a.value("subpages").and_then(Value::as_bool).unwrap_or(defaults.subpages),
        sections: a.flag("sections"),
        pages: crate::builtin::devices::page_list(ctx.project(), a.str("pages"))?,
    };
    let n = ctx.edit(|p| Ok(numbering::renumber_pages(p, &opts)))?;
    let prj = ctx.project();
    let mut out = json!({ "renamed": n, "pages": prj.pages.iter().map(|pg| pg.name.clone()).collect::<Vec<_>>() });
    // Released pages keep their names: the numbers of the others count their places.
    let kept: Vec<String> = prj.pages.iter().enumerate().filter(|(i, pg)| pg.locked && (opts.pages.is_empty() || opts.pages.contains(i))).map(|(_, pg)| pg.name.clone()).collect();
    if !kept.is_empty() {
        out["kept"] = json!(kept);
        out["note"] = json!(tr_fmt!("Released pages keep their names: {}", kept.join(", ")));
    }
    Ok(out)
}

fn duplicate_pages(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let prj = ctx.project();
    let pages = crate::builtin::devices::page_list(prj, a.str("pages"))?;
    let at = a.str("after").map(str::trim).filter(|s| !s.is_empty()).map(|after| page_index(prj, after).map(|i| i + 1)).transpose()?;
    let r = ctx.edit(|p| openecraft_core::transfer::duplicate_pages(p, &pages, at))?;
    let prj = ctx.project();
    let names: Vec<String> = r.pages.iter().filter_map(|id| prj.pages.iter().find(|pg| pg.id == *id)).map(structure::page_full_name).collect();
    let renamed: Vec<Value> = r.renamed.iter().map(|(from, to)| json!({ "from": from, "to": to })).collect();
    Ok(json!({ "pages": names, "renamed": renamed }))
}

fn delete_page(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let prj = ctx.project();
    let i = page_index(prj, a.req("page"))?;
    if out_in_subproject(prj, i).is_some() {
        return Err(openecraft_core::model::released::Refusal::of(prj, [prj.pages[i].id]).refuse());
    }
    let pg = ctx.edit(|p| ops::delete_page(p, i).map_err(|e| tr(e).to_string()))?;
    Ok(json!({ "deleted": pg.name }))
}

fn page_type_json(t: &page_types::PageType) -> Value {
    let flags: Vec<&str> = [("analysed", t.analysed), ("autoconnect", t.autoconnect), ("report", t.report), ("graphic", t.graphic), ("planning", t.planning), ("topology", t.topology)].into_iter().filter(|(_, on)| *on).map(|(f, _)| f).collect();
    json!({ "key": t.key, "name": t.title(), "base": t.base_key(), "flags": flags, "origin": t.origin, "document_kind": t.document_kind })
}

fn list_page_types(prj: &Project) -> Value {
    let builtin = page_types::BUILTIN.iter().filter_map(|(k, ..)| page_types::builtin(k)).filter(|b| !prj.page_types.iter().any(|t| t.key == b.key));
    Value::Array(builtin.chain(prj.page_types.iter().cloned()).map(|t| page_type_json(&t)).collect())
}

fn define_page_type(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let key = a.req("key").trim();
    if a.flag("remove") {
        let n = prj.page_types.len();
        prj.page_types.retain(|t| t.key != key);
        if prj.page_types.len() == n {
            return Err(tr_fmt!("No page type {}", key));
        }
        // Pages of a removed type take the built-in type of their kind.
        prj.pages.iter_mut().filter(|p| p.type_key == key).for_each(|p| p.type_key.clear());
        return Ok(json!({ "removed": key }));
    }
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(tr_fmt!("A page type key is lower case letters, digits and _: {}", key));
    }
    let builtin = page_types::builtin(key);
    let base = match (a.str("base").map(str::trim).filter(|b| !b.is_empty()), &builtin) {
        (_, Some(_)) => String::new(),
        (Some(b), None) if page_types::builtin(b).is_some() => b.to_string(),
        (Some(b), None) => return Err(tr_fmt!("No built-in page type {}", b)),
        (None, None) => match prj.page_types.iter().find(|t| t.key == key) {
            Some(t) => t.base.clone(),
            None => return Err(tr_fmt!("A new page type needs the built-in type it is based on: {}", key)),
        },
    };
    let mut t = prj.page_types.iter().find(|t| t.key == key).cloned().or_else(|| builtin.clone()).unwrap_or_else(|| page_types::PageType { name: key.to_string(), ..page_types::builtin(&base).expect("built-in base") });
    t.key = key.to_string();
    t.base = base;
    if let Some(name) = a.str("name") {
        t.name = name.trim().to_string();
    }
    if let Some(flags) = a.str("flags") {
        let (mut an, mut au, mut re, mut gr, mut pl, mut to) = (false, false, false, false, false, false);
        for f in flags.split(',').map(str::trim).filter(|f| !f.is_empty()) {
            match f {
                "analysed" => an = true,
                "autoconnect" => au = true,
                "report" => re = true,
                "graphic" => gr = true,
                "planning" => pl = true,
                "topology" => to = true,
                _ => return Err(tr_fmt!("Unknown page type flag {} (use analysed, autoconnect, report, graphic, planning, topology)", f)),
            }
        }
        if au && !an {
            return Err(tr("A page type that connects automatically must be analysed").to_string());
        }
        (t.analysed, t.autoconnect, t.report, t.graphic, t.planning, t.topology) = (an, au, re, gr, pl, to);
    }
    // What `set_page_type` refuses, a change of the type does not bring to the pages that have it.
    let turns_graphic = t.graphic && !prj.page_types.iter().find(|x| x.key == key).cloned().or(builtin).is_some_and(|x| x.graphic);
    for page in prj.pages.iter().filter(|p| prj.page_type(p).key == key) {
        if page_types::key_of(page.kind) != t.base_key() {
            return Err(not_based(page, key));
        }
        if turns_graphic {
            refuse_functions(page)?;
        }
    }
    let shown = page_type_json(&t);
    match prj.page_types.iter_mut().find(|x| x.key == key) {
        Some(x) => *x = t,
        None => prj.page_types.push(t),
    }
    Ok(shown)
}

fn not_based(page: &Page, key: &str) -> String {
    tr_fmt!("Page {} cannot take the page type {}: it is not based on the type of its kind ({})", page.name, key, page_types::key_of(page.kind))
}

/// Refuses a page that holds functions, for a graphic type.
fn refuse_functions(page: &Page) -> Result<(), String> {
    let functions: Vec<String> = page.symbols.iter().filter(|s| s.device.id().is_some() || !s.tag.is_empty()).map(|s| s.id.to_string()).collect();
    if functions.is_empty() {
        return Ok(());
    }
    Err(tr_fmt!("Page {} holds functions, which a graphic page type does not take: {}", page.name, functions.join(", ")))
}

fn set_page_type(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let prj = ctx.project();
    let i = page_index(prj, a.req("page"))?;
    let key = a.req("type").trim();
    let page = &prj.pages[i];
    let Some(t) = prj.page_types_for(page.kind).into_iter().find(|t| t.key == key) else {
        return Err(not_based(page, key));
    };
    if t.graphic {
        refuse_functions(page)?;
    }
    let stored = if key == page_types::key_of(page.kind) { String::new() } else { key.to_string() };
    let name = page.name.clone();
    ctx.edit(|p| {
        p.pages[i].type_key = stored;
        Ok(())
    })?;
    Ok(json!({ "page": name, "type": key }))
}

#[cfg(test)]
mod tests;
