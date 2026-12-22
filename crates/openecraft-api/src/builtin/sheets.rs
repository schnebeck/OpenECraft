//! Sheet commands: plot frames (paper format, orientation, columns / rows), title
//! blocks (also read from DXF drawings), page templates and document pages with
//! embedded files.

use crate::builtin::common::*;
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_dxf::dxf_import::title_block;
use openecraft_core::forms::{self, Form};
use openecraft_core::frame::{self, ColumnNumbering, Labels, Paper, PlotFrame};
use openecraft_core::issue::{Issue, Severity};
use openecraft_core::model::Project;
use openecraft_core::page_templates;
use openecraft_core::ref_drawing::{self, Owner, RefDrawing, RefLayer};
use super::buildings::{BUILDING, LEVEL};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Sheets;

impl Plugin for Sheets {
    fn info(&self) -> Info {
        info("sheets", tr_const!("Sheets"), tr_const!("Plot frames, title blocks and page templates of the project"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.check("title_blocks", tr_const!("Title blocks and plot frames"), |prj, _| Ok(title_block_issues(prj)));
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// Title blocks taller than the height their plot frame keeps for them: their lower
/// part is drawn below the border. One message per title block and frame.
pub fn title_block_issues(prj: &Project) -> Vec<Issue> {
    let mut seen = std::collections::BTreeSet::new();
    let mut v = Vec::new();
    for pi in 0..prj.pages.len() {
        let f = frame::of_page(prj, pi);
        if !f.visible || !f.artwork.is_empty() {
            continue;
        }
        let name = forms::title_block_name(prj, pi);
        if !seen.insert((name.clone(), f.name.clone())) {
            continue;
        }
        let height = forms::height(&forms::find(prj, &name));
        if height > f.title_height() + 0.5 {
            v.push(openecraft_core::issue!(Severity::Warning, Some((pi, 0)), "Title block {} is {} mm high, its plot frame {} keeps {} mm", name, format!("{height:.0}"), f.name, format!("{:.0}", f.title_height())));
        }
    }
    v
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_frames",
        help: tr_const!("Lists the plot frames (paper format, orientation, columns and rows) and the project default"),
        params: &[],
        run: |c, a| list_frames(c.project(), a),
    },
    CtxSpec {
        name: "list_title_blocks",
        help: tr_const!("Lists the title blocks (built-in and the project's own) with their elements, the project default and the placeholders"),
        params: &[],
        run: |c, a| list_title_blocks(c.project(), a),
    },
    CtxSpec {
        name: "list_page_templates",
        help: tr_const!("Lists the page templates (built-in and the project's own)"),
        params: &[],
        run: |c, a| list_page_templates(c.project(), a),
    },
    CtxSpec {
        name: "set_frame",
        help: tr_const!("Creates or changes a plot frame of the project (built-in frames are copied under a new name)"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the frame")),
            optional("based_on", Kind::Str, tr_const!("Frame to start from when the frame is new (default: A3 landscape)")),
            optional("paper", Kind::Str, tr_const!("A0, A1, A2, A3, A4, Letter, Legal, Tabloid or custom")),
            optional("landscape", Kind::Bool, tr_const!("Landscape (true) or portrait (false)")),
            optional("width", Kind::Num, tr_const!("Paper width in mm (custom paper)")),
            optional("height", Kind::Num, tr_const!("Paper height in mm (custom paper)")),
            optional("margin", Kind::Num, tr_const!("Distance of the border from the paper edge in mm")),
            optional("margin_y", Kind::Num, tr_const!("Distance of the border from the top and bottom paper edges in mm; null or equal to margin: margin on all sides")),
            optional("columns", Kind::Int, tr_const!("Number of columns")),
            optional("rows", Kind::Int, tr_const!("Number of rows")),
            optional("column_areas", Kind::Str, tr_const!("Path areas of the columns of a freely drawn frame as left edge:width in paper mm, separated by commas (20:40,60:25); empty: the even columns")),
            optional("row_areas", Kind::Str, tr_const!("Path areas of the rows as top edge:height in paper mm, separated by commas; empty: the even rows")),
            optional("column_labels", Kind::Str, tr_const!("numbers or letters")),
            optional("row_labels", Kind::Str, tr_const!("numbers or letters")),
            optional("column_numbering", Kind::Str, tr_const!("Columns per page (page), continued over the project (project) or over the pages of the same structure (the key of an aspect: function, location …)")),
            optional("strips", Kind::Bool, tr_const!("Column and row strips")),
            optional("right_strip", Kind::Bool, tr_const!("Row labels also on the right of the drawing area")),
            optional("bottom_strip", Kind::Bool, tr_const!("Column labels also below the drawing area")),
            optional("ladder", Kind::Bool, tr_const!("The rows are numbered rungs of a ladder diagram, one ladder per column (NFPA 79): cross references and device numbers name the rung")),
            optional("first_rung", Kind::Int, tr_const!("The number of the first rung of a page: 0 or 1")),
            optional("rungs_after_page", Kind::Bool, tr_const!("The rung numbers start with the page name (page 20: 2001)")),
            optional("artwork", Kind::Object, tr_const!("Frame drawing primitives in paper millimetres in an items array")),
            optional("title_block", Kind::Str, tr_const!("Title block of the pages with this frame that do not choose one; empty: the project default")),
            optional("title_height", Kind::Num, tr_const!("Height of the title block in mm on a 400 mm wide border; 0: the standard 32 mm")),
        ],
        run: set_frame,
    },
    CtxSpec {
        name: "delete_frame",
        help: tr_const!("Deletes a plot frame of the project that no page uses"),
        params: &[param("name", Kind::Str, tr_const!("Name of the frame"))],
        run: delete_frame,
    },
    CtxSpec {
        name: "set_default_frame",
        help: tr_const!("Sets the plot frame of all pages that do not choose one"),
        params: &[param("name", Kind::Str, tr_const!("Name of the frame"))],
        run: set_default_frame,
    },
    CtxSpec {
        name: "set_title_block",
        help: tr_const!("Creates or changes a title block of the project (built-in ones are copied under a new name)"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the title block")),
            optional("based_on", Kind::Str, tr_const!("Title block to start from when it is new (default: Standard)")),
            optional("items", Kind::Object, tr_const!("Elements (Line, Rect, Text, Image) in mm from the top left corner of the title block area in an items array")),
        ],
        run: set_title_block,
    },
    CtxSpec {
        name: "title_block_from_dxf",
        help: tr_const!("Makes a title block of the project from a DXF drawing: the lines and texts of a block (or of the drawing) inside a rectangle, attributes as placeholders, layers not plotted left out; a rectangle lower than the title block area sits at its bottom, a higher one needs the height as title_height of the plot frames (set_frame)"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the title block (one of the project's own is replaced)")),
            param("content", Kind::Str, tr_const!("The DXF drawing: the content of a .dxf file")),
            optional("block", Kind::Str, tr_const!("Block of the drawing that holds the title block (default: the drawing itself)")),
            optional("map", Kind::Str, tr_const!("Attribute tags or texts with their placeholders: TAG={placeholder};… (attributes without one are left out)")),
            optional("area", Kind::Str, tr_const!("Rectangle of the title block in drawing units: x1,y1,x2,y2 (default: the extents of what is read)")),
        ],
        run: |c, a| c.edit(|p| title_block_from_dxf(p, a)),
    },
    CtxSpec {
        name: "rename_title_block",
        help: tr_const!("Renames a title block of the project; the pages, page templates, plot frames and page types that chose it follow"),
        params: &[param("name", Kind::Str, tr_const!("Name of the title block")), param("new_name", Kind::Str, tr_const!("New name of the title block"))],
        run: rename_title_block,
    },
    CtxSpec {
        name: "delete_title_block",
        help: tr_const!("Deletes a title block of the project; the pages, page templates, plot frames and page types that chose it get the default"),
        params: &[param("name", Kind::Str, tr_const!("Name of the title block"))],
        run: delete_title_block,
    },
    CtxSpec {
        name: "set_default_title_block",
        help: tr_const!("Sets the title block of all pages that do not choose one, or of the pages of one type"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the title block (with page_type: empty removes the choice)")),
            optional("page_type", Kind::Str, tr_const!("Only for pages of this type: schematic, cover, report, mounting, overview, graphic or document")),
        ],
        run: set_default_title_block,
    },
    CtxSpec {
        name: "set_cover_logo",
        help: tr_const!("Places the project logo on the cover page (mm from the top left corner of the drawing area); without parameters it shows the place"),
        params: &[
            optional("x", Kind::Num, tr_const!("Left edge in mm")),
            optional("y", Kind::Num, tr_const!("Top edge in mm")),
            optional("width", Kind::Num, tr_const!("Width in mm")),
            optional("height", Kind::Num, tr_const!("Height in mm; the logo keeps its aspect ratio inside")),
            optional("automatic", Kind::Bool, tr_const!("Back to the place above the project name")),
        ],
        run: set_cover_logo,
    },
    CtxSpec {
        name: "set_stamp",
        help: tr_const!("Sets the stamp drawn across all pages by the state of the revision workflow (e.g. DRAFT); without parameters it shows the stamp"),
        params: &[
            optional("draft", Kind::Str, tr_const!("Text while a revision is a draft or nothing is released yet (placeholders allowed; empty: none)")),
            optional("review", Kind::Str, tr_const!("Text while a revision is in review or was rejected")),
            optional("approved", Kind::Str, tr_const!("Text when the revision is approved but not released")),
            optional("released", Kind::Str, tr_const!("Text when everything is released, e.g. AS BUILT")),
            optional("size", Kind::Num, tr_const!("Text height in mm (0: fitted to the page)")),
            optional("angle", Kind::Num, tr_const!("Angle in degrees, counter-clockwise")),
            optional("color", Kind::Str, tr_const!("Colour as #RRGGBB")),
        ],
        run: set_stamp,
    },
    CtxSpec {
        name: "save_page_template",
        help: tr_const!("Saves a page (type, plot frame, title block, structure, description, content) as a page template"),
        params: &[PAGE, param("name", Kind::Str, tr_const!("Name of the template"))],
        run: save_page_template,
    },
    CtxSpec {
        name: "copy_page_template",
        help: tr_const!("Copies a page template, a built-in one too, as a template of the project under a new name, to be changed: a copy of a cover sheet with the built-in layout gets that layout as texts and a box that are edited like any other (their values special texts such as {company})"),
        params: &[param("name", Kind::Str, tr_const!("Name of the template")), param("new_name", Kind::Str, tr_const!("Name of the copy"))],
        run: copy_page_template,
    },
    CtxSpec {
        name: "edit_cover_layout",
        help: tr_const!("Puts the built-in layout of a cover sheet on the page as texts and a box to edit, move or delete like any other (their values special texts that follow the project) and switches the built-in layout off (page property page.cover_layout)"),
        params: &[PAGE],
        run: edit_cover_layout,
    },
    CtxSpec {
        name: "delete_page_template",
        help: tr_const!("Deletes a page template of the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the template"))],
        run: delete_page_template,
    },
    CtxSpec {
        name: "list_reference_drawings",
        help: tr_const!("Lists the reference drawings (DXF / DWG of other trades) of the pages and the levels with their placement and layers"),
        params: &[
            optional("page", Kind::Str, tr_const!("Only those of this page")),
            optional("building", Kind::Str, BUILDING),
            optional("level", Kind::Str, LEVEL),
        ],
        run: |c, a| list_reference_drawings(c.project(), a),
    },
    CtxSpec {
        name: "set_reference_drawing",
        help: tr_const!("Changes a reference drawing: name, linked file, placement (origin, scale, angle), how faint it is drawn and which of its layers are shown and printed"),
        params: &[
            param("reference", Kind::Str, REFERENCE),
            optional("name", Kind::Str, tr_const!("New name")),
            optional("path", Kind::Str, tr_const!("Linked file, relative to the project folder or absolute")),
            optional("x", Kind::Num, tr_const!("Where the drawing's origin lies: x in mm of the page (of the building under a level)")),
            optional("y", Kind::Num, tr_const!("Where the drawing's origin lies: y in mm of the page, down (z of the building under a level)")),
            optional("scale", Kind::Num, tr_const!("Scale 1 : n: millimetres of the drawing per millimetre of the page (1 under a level)")),
            optional("angle", Kind::Num, tr_const!("Turn about the origin in degrees, counter-clockwise")),
            optional("fade", Kind::Int, tr_const!("How faint it is drawn, per cent towards the paper (0: in its own colours)")),
            optional("show", Kind::Str, tr_const!("Layers to show, separated by commas (* for all)")),
            optional("hide", Kind::Str, tr_const!("Layers to hide, separated by commas (* for all)")),
            optional("print", Kind::Str, tr_const!("Layers to print, separated by commas (* for all)")),
            optional("no_print", Kind::Str, tr_const!("Layers not to print, separated by commas (* for all)")),
        ],
        run: set_reference_drawing,
    },
    CtxSpec {
        name: "insert_reference_drawing",
        help: tr_const!("Puts a drawing of another trade, given as DXF text, under a page or a level as a reference drawing (the tool add_reference_drawing reads it from a DXF or DWG file)"),
        params: &[
            param("dxf", Kind::Str, DXF),
            param("file", Kind::Str, tr_const!("The linked file, relative to the project folder or absolute")),
            optional("page", Kind::Str, tr_const!("Page to put it under")),
            optional("building", Kind::Str, BUILDING),
            optional("level", Kind::Str, LEVEL),
            optional("name", Kind::Str, tr_const!("Name (default: the name of the file)")),
            optional("modified", Kind::Int, MODIFIED),
            optional("size", Kind::Int, SIZE),
        ],
        run: insert_reference_drawing,
    },
    CtxSpec {
        name: "update_reference_drawing",
        help: tr_const!("Replaces the drawing of a reference drawing by a new revision given as DXF text: placement and the layers switched stay (the tool reload_reference_drawings reads the linked files)"),
        params: &[
            param("reference", Kind::Str, REFERENCE),
            param("dxf", Kind::Str, DXF),
            optional("file", Kind::Str, tr_const!("The file the new revision was read from, to link instead (default: the linked file stays)")),
            optional("modified", Kind::Int, MODIFIED),
            optional("size", Kind::Int, SIZE),
        ],
        run: update_reference_drawing,
    },
    CtxSpec {
        name: "delete_reference_drawing",
        help: tr_const!("Removes a reference drawing from its page or level"),
        params: &[param("reference", Kind::Str, REFERENCE)],
        run: delete_reference_drawing,
    },
];

fn frame_json(f: &PlotFrame) -> Value {
    let (w, h) = f.size();
    json!({
        "name": f.name,
        "builtin": frame::is_builtin(&f.name),
        "paper": f.paper.name(),
        "landscape": w >= h,
        "width": w,
        "height": h,
        "margin": f.margin,
        "margin_y": f.margin_y,
        "columns": f.columns,
        "rows": f.rows,
        "column_areas": f.column_areas,
        "row_areas": f.row_areas,
        "column_labels": snake(f.column_labels),
        "row_labels": snake(f.row_labels),
        "column_numbering": f.column_numbering.key(),
        "strips": f.strips,
        "right_strip": f.right_strip,
        "bottom_strip": f.bottom_strip,
        "ladder": f.ladder.map(|l| json!({ "first_rung": l.first, "rungs_after_page": l.page_prefix })),
        "artwork": f.artwork,
        "title_block": f.title_block,
        "title_height": f.title_height(),
    })
}

fn labels(s: &str) -> Result<Labels, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "numbers" => Ok(Labels::Numbers),
        "letters" => Ok(Labels::Letters),
        _ => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown labels: {}", s))),
    }
}

/// `20:40,60:25`: path areas as `[start, size]` in mm.
fn path_areas(s: &str) -> Result<Vec<[f32; 2]>, String> {
    let areas = s.split(',').map(str::trim).filter(|t| !t.is_empty()).map(|t| {
        let (at, size) = t.split_once(':').and_then(|(a, b)| Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?))).filter(|(a, b)| (0.0..=5000.0).contains(a) && *b > 0.0 && *b <= 5000.0).ok_or_else(|| tr_fmt!("Invalid path area: {}", t))?;
        Ok([at, size])
    });
    let areas = areas.collect::<Result<Vec<_>, String>>()?;
    if areas.len() > 60 {
        return Err(tr("A frame has at most 60 path areas per direction").into());
    }
    Ok(areas)
}

fn list_frames(prj: &Project, _: &Args) -> Result<Value, String> {
    let frames: Vec<Value> = frame::names(prj).iter().map(|n| frame_json(&frame::find(prj, n))).collect();
    Ok(json!({ "default": frame::project_default(prj).name, "frames": frames }))
}

fn set_frame(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim();
        if name.is_empty() {
            return Err(tr("The name must not be empty").into());
        }
        if frame::is_builtin(name) {
            return Err(tr_fmt!("{} is a built-in frame; give the frame a new name", name));
        }
        let mut f = match prj.forms.frames.iter().find(|f| f.name == name) {
            Some(f) => f.clone(),
            None => frame::find(prj, a.str("based_on").unwrap_or(frame::DEFAULT)),
        };
        f.name = name.into();
        if let Some(paper) = a.str("paper") {
            f.paper = Paper::from_name(paper).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown paper format: {}", paper)))?;
        }
        if let Some(l) = a.value("landscape").and_then(Value::as_bool) {
            f.landscape = l;
        }
        num_in(a, "width", 50.0, 5000.0)?;
        num_in(a, "height", 50.0, 5000.0)?;
        if a.num("width").is_some() || a.num("height").is_some() {
            let (w, h) = f.size();
            f.custom = [a.num("width").unwrap_or(w), a.num("height").unwrap_or(h)];
            f.paper = Paper::Custom;
        }
        if let Some(m) = num_in(a, "margin", 0.0, 50.0)? {
            f.margin = m;
        }
        let margin_y = num_in(a, "margin_y", 0.0, 50.0)?;
        if margin_y.is_some() || a.value("margin_y").is_some_and(Value::is_null) {
            f.set_margin_y(margin_y);
        }
        if let Some(c) = int_in(a, "columns", 1, 60)? {
            f.columns = c as usize;
        }
        if let Some(r) = int_in(a, "rows", 1, 40)? {
            f.rows = r as usize;
        }
        if let Some(v) = a.str("column_areas") {
            f.column_areas = path_areas(v)?;
        }
        if let Some(v) = a.str("row_areas") {
            f.row_areas = path_areas(v)?;
        }
        if let Some(l) = a.str("column_labels") {
            f.column_labels = labels(l)?;
        }
        if let Some(l) = a.str("row_labels") {
            f.row_labels = labels(l)?;
        }
        if let Some(n) = a.str("column_numbering") {
            f.column_numbering = ColumnNumbering::from_key(n).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown column numbering: {}", n)))?;
        }
        if let Some(st) = a.value("strips").and_then(Value::as_bool) {
            f.strips = st;
        }
        if let Some(on) = a.value("ladder").and_then(Value::as_bool) {
            f.ladder = on.then(|| f.ladder.unwrap_or_default());
        }
        if let Some(first) = a.value("first_rung").and_then(Value::as_u64) {
            let ladder = f.ladder.as_mut().ok_or_else(|| tr("The frame has no ladder rungs: give ladder true").to_string())?;
            ladder.first = u32::try_from(first).ok().filter(|n| *n <= 1).ok_or_else(|| tr("The first rung is 0 or 1").to_string())?;
        }
        if let Some(after) = a.value("rungs_after_page").and_then(Value::as_bool) {
            f.ladder.as_mut().ok_or_else(|| tr("The frame has no ladder rungs: give ladder true").to_string())?.page_prefix = after;
        }
        if let Some(st) = a.value("right_strip").and_then(Value::as_bool) {
            f.right_strip = st;
        }
        if let Some(st) = a.value("bottom_strip").and_then(Value::as_bool) {
            f.bottom_strip = st;
        }
        if let Some(t) = a.str("title_block") {
            if !t.is_empty() && !forms::names(prj).iter().any(|n| n == t) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block named {}", t)));
            }
            f.title_block = t.into();
        }
        if let Some(h) = num_in(a, "title_height", 0.0, 100.0)? {
            f.title_height = h;
        }
        if let Some(artwork) = a.value("artwork") {
            f.artwork = serde_json::from_value(artwork.get("items").cloned().unwrap_or(Value::Null)).map_err(|e| tr_fmt!("Invalid frame artwork: {}", e))?;
        }
        let v = frame_json(&f);
        frame::set(prj, f)?;
        Ok(v)
    })
}

fn delete_frame(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        prj.refuse_shadowed("plot_frame", name)?;
        let Some(i) = prj.forms.frames.iter().position(|f| f.name == name) else {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No plot frame named {}", name)));
        };
        if prj.pages.iter().any(|p| p.frame == name) || prj.forms.default_frame == name {
            return Err(tr_fmt!("The plot frame {} is in use", name));
        }
        prj.forms.frames.remove(i);
        prj.drop_general_pin("plot_frame", name);
        Ok(json!({ "deleted": name }))
    })
}

fn set_default_frame(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        if !frame::names(prj).iter().any(|n| n == name) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No plot frame named {}", name)));
        }
        prj.forms.default_frame = name.into();
        Ok(frame_json(&frame::project_default(prj)))
    })
}

fn title_block_json(prj: &Project, f: &Form) -> Value {
    let used = (0..prj.pages.len()).filter(|&i| forms::title_block(prj, i).name == f.name).count();
    json!({
        "name": f.name,
        "builtin": !prj.forms.title_blocks.iter().any(|x| x.name == f.name),
        "pages": used,
        "height": forms::height(f),
        "items": f.items,
    })
}

fn list_title_blocks(prj: &Project, _: &Args) -> Result<Value, String> {
    let blocks: Vec<Value> = forms::names(prj).iter().map(|n| title_block_json(prj, &forms::find(prj, n))).collect();
    let default = if prj.forms.default_title_block.is_empty() { forms::STANDARD } else { prj.forms.default_title_block.as_str() };
    let placeholders: Vec<Value> = forms::PLACEHOLDERS.iter().map(|(ph, meaning)| json!({ "placeholder": ph, "meaning": tr(meaning) })).collect();
    let page_types = &prj.forms.page_type_title_blocks;
    // The height the frames keep for their title block (the standard one: `area`).
    let frame_heights: serde_json::Map<String, Value> = frame::names(prj).iter().map(|n| (n.clone(), json!(frame::find(prj, n).title_height()))).collect();
    Ok(json!({ "default": default, "page_types": page_types, "area": [forms::AREA_W, forms::AREA_H], "frame_title_heights": frame_heights, "title_blocks": blocks, "placeholders": placeholders }))
}

fn set_title_block(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| set_title_block_in(prj, a))
}

fn set_title_block_in(prj: &mut Project, a: &Args) -> Result<Value, String> {
    {
        let name = a.req("name").trim();
        if name.is_empty() {
            return Err(tr("The name must not be empty").into());
        }
        let own = prj.forms.title_blocks.iter().position(|f| f.name == name);
        if own.is_none() && forms::names(prj).iter().any(|n| n == name) {
            return Err(tr_fmt!("{} is a built-in title block; give the title block a new name", name));
        }
        let mut f = match own {
            Some(i) => prj.forms.title_blocks[i].clone(),
            None => {
                let base = a.str("based_on").unwrap_or(forms::STANDARD);
                if !forms::names(prj).iter().any(|n| n == base) {
                    return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block named {}", base)));
                }
                forms::find(prj, base).into_owned()
            }
        };
        f.name = name.into();
        if let Some(items) = a.value("items") {
            f.items = serde_json::from_value(items.get("items").cloned().unwrap_or(Value::Null)).map_err(|e| tr_fmt!("Invalid title block elements: {}", e))?;
        }
        let i = match own {
            Some(i) => {
                prj.forms.title_blocks[i] = f;
                i
            }
            None => {
                prj.forms.title_blocks.push(f);
                prj.forms.title_blocks.len() - 1
            }
        };
        Ok(title_block_json(prj, &prj.forms.title_blocks[i]))
    }
}

/// `add_title_block_image` with `picture`, read by the front end (`None`: the project logo).
pub fn add_title_block_image(prj: &mut Project, a: &Args, picture: Option<forms::Picture>) -> Result<Value, String> {
    let num = |k: &str| a.num(k).unwrap_or(0.0);
    let (x, y, w, h) = (num("x"), num("y"), num("width"), num("height"));
    if w <= 0.0 || h <= 0.0 {
        return Err(tr("Width and height must be greater than 0").into());
    }
    let name = a.req("title_block");
    let Some(f) = prj.forms.title_blocks.iter_mut().find(|f| f.name == name) else {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block of the project named {}", name)));
    };
    let file = picture.as_ref().map(|p| p.file.name.clone());
    f.items.push(forms::FormItem::image(openecraft_core::geom::p(x, y), openecraft_core::geom::p(x + w, y + h), picture));
    Ok(json!({ "title_block": name, "items": f.items.len(), "file": file }))
}

/// A title block read from a DXF drawing goes in through `set_title_block`, which
/// checks its name; the answer adds the size of the area and what was left out.
pub fn title_block_from_dxf(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let area = a.str("area").filter(|x| !x.trim().is_empty()).map(title_block::area).transpose()?;
    let block = a.str("block").filter(|b| !b.trim().is_empty());
    let tb = title_block::read(a.req("content"), block, &title_block::mapping(a.str("map").unwrap_or_default()), area)?;
    let args = json!({ "name": a.req("name"), "items": { "items": tb.items } });
    let mut v = set_title_block_in(prj, &Args(args.as_object().expect("an object")))?;
    v["width"] = json!(tb.width);
    v["height"] = json!(tb.height);
    v["unmapped"] = json!(tb.unmapped);
    v["not_imported"] = json!(tb.skipped);
    Ok(v)
}

fn rename_title_block(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (name, new) = (a.req("name"), a.req("new_name"));
        forms::rename_title_block(prj, name, new)?;
        Ok(json!({ "renamed": name, "name": new.trim() }))
    })
}

fn delete_title_block(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        let pages = prj.pages.iter().filter(|pg| pg.title_block == name).count();
        if !forms::delete_title_block(prj, name) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block of the project named {}", name)));
        }
        Ok(json!({ "deleted": name, "pages": pages }))
    })
}

fn set_default_title_block(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim();
        let page_type = a.str("page_type").map(|t| t.trim().to_ascii_lowercase());
        if let Some(t) = &page_type {
            if !forms::PAGE_TYPES.iter().any(|(k, _)| k == t) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown page type: {}", t)));
            }
        }
        if page_type.is_some() && !name.is_empty() && !forms::names(prj).iter().any(|n| n == name) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No title block named {}", name)));
        }
        match page_type {
            Some(t) if name.is_empty() => {
                prj.forms.page_type_title_blocks.remove(&t);
                return Ok(json!({ "page_type": t, "removed": true }));
            }
            Some(t) => {
                prj.forms.page_type_title_blocks.insert(t.clone(), name.into());
                let mut v = title_block_json(prj, &forms::find(prj, name));
                v["page_type"] = json!(t);
                return Ok(v);
            }
            None => forms::set_default_title_block(prj, name)?,
        }
        Ok(title_block_json(prj, &forms::find(prj, name)))
    })
}

fn set_cover_logo(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let page = prj.pages.iter().position(|p| p.kind == openecraft_core::model::PageKind::Cover).unwrap_or(0);
        let frame = frame::of_page(prj, page);
        if a.flag("automatic") {
            prj.info.cover_logo = None;
        } else if ["x", "y", "width", "height"].iter().any(|k| a.num(k).is_some()) {
            let mut place = openecraft_core::render::cover_logo_place(prj, &frame);
            let area = frame.area();
            place.x = num_in(a, "x", -50.0, area.width())?.unwrap_or(place.x);
            place.y = num_in(a, "y", -50.0, area.height())?.unwrap_or(place.y);
            place.width = num_in(a, "width", 1.0, area.width())?.unwrap_or(place.width);
            place.height = num_in(a, "height", 1.0, area.height())?.unwrap_or(place.height);
            prj.info.cover_logo = Some(place);
        }
        let place = openecraft_core::render::cover_logo_place(prj, &frame);
        Ok(json!({
            "automatic": prj.info.cover_logo.is_none(),
            "x": place.x, "y": place.y, "width": place.width, "height": place.height,
            "logo": prj.info.logo.as_ref().map(|l| l.file.name.clone()),
        }))
    })
}

fn set_stamp(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let color = a.str("color").map(hex_color).transpose()?;
        let size = num_in(a, "size", 0.0, 200.0)?;
        let s = &mut prj.forms.stamp;
        for (k, field) in [("draft", &mut s.draft), ("review", &mut s.review), ("approved", &mut s.approved), ("released", &mut s.released)] {
            if let Some(v) = a.str(k) {
                *field = v.into();
            }
        }
        if let Some(v) = size {
            s.size = v;
        }
        if let Some(v) = a.num("angle") {
            s.angle = v;
        }
        if let Some(c) = color {
            s.color = c;
        }
        let s = &prj.forms.stamp;
        let color = format!("#{:02X}{:02X}{:02X}", s.color[0], s.color[1], s.color[2]);
        Ok(json!({
            "draft": s.draft, "review": s.review, "approved": s.approved, "released": s.released,
            "size": s.size, "angle": s.angle, "color": color,
            "shown": forms::stamp_text(prj),
        }))
    })
}

fn list_page_templates(prj: &Project, _: &Args) -> Result<Value, String> {
    let list = page_templates::all(prj).into_iter().map(|t| {
        json!({
            "name": t.name,
            "builtin": page_templates::is_builtin(&t.name) && prj.resolve("page_template", &t.name).is_none(),
            "standard": prj.resolve("page_template", &t.name).map(|r| r.standard),
            "kind": kind_name(t.kind),
            "frame": t.frame,
            "title_block": t.title_block,
            "description": t.description,
            "structure": t.structure.structure(),
            "values": t.values,
            "items": t.content.symbols.len() + t.content.wires.len() + t.content.texts.len() + t.content.shapes.len(),
        })
    });
    Ok(Value::Array(list.collect()))
}

fn save_page_template(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let i = page_index(prj, a.req("page"))?;
        let name = a.req("name").trim();
        if name.is_empty() {
            return Err(tr("The name must not be empty").into());
        }
        let t = page_templates::from_page(prj, i, name);
        let items = t.content.symbols.len() + t.content.wires.len() + t.content.texts.len() + t.content.shapes.len();
        page_templates::save(prj, t)?;
        Ok(json!({ "name": name, "items": items }))
    })
}

fn copy_page_template(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let t = openecraft_core::cover::copy_template(prj, a.req("name"), a.req("new_name")).map_err(|e| crate::coded(crate::ErrorKind::NameConflict, e))?;
        let items = t.content.symbols.len() + t.content.wires.len() + t.content.texts.len() + t.content.shapes.len();
        let name = t.name.clone();
        page_templates::save(prj, t)?;
        Ok(json!({ "name": name, "items": items }))
    })
}

fn edit_cover_layout(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let i = page_index(prj, a.req("page"))?;
        let ids = openecraft_core::cover::edit_layout(prj, i)?;
        Ok(json!({ "page": prj.pages[i].name, "items": ids }))
    })
}

fn delete_page_template(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        if !page_templates::remove(prj, name)? {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No page template named {}", name)));
        }
        Ok(json!({ "deleted": name }))
    })
}


const REFERENCE: &str = tr_const!("Reference drawing: its id, or its name if no other has it");
const DXF: &str = tr_const!("The drawing as DXF text");
const MODIFIED: &str = tr_const!("Modification time of the linked file, seconds since 1970");
const SIZE: &str = tr_const!("Size of the linked file in bytes");

/// The modification time and size of the linked file the options give.
fn stamp(a: &Args) -> Result<(u64, u64), String> {
    Ok((int_in(a, "modified", 0, i64::MAX)?.unwrap_or(0) as u64, int_in(a, "size", 0, i64::MAX)?.unwrap_or(0) as u64))
}

/// What reading a drawing found, with the reference drawing.
fn read_json(prj: &Project, id: u64, read: &ref_drawing::Read) -> Value {
    let mut v = ref_drawing::find(prj, id).map_or(Value::Null, |(owner, r)| ref_drawing_json(prj, owner, r));
    v["not_shown"] = json!(read.skipped);
    v
}

fn insert_reference_drawing(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let owner = ref_owner(prj, a)?;
        let (modified, size) = stamp(a)?;
        let (id, read) = ref_drawing::add(prj, owner, a.req("file"), a.req("dxf"))?;
        if let Some(r) = ref_drawing::find_mut(prj, id) {
            (r.modified, r.size) = (modified, size);
            if let Some(name) = a.str("name").map(str::trim).filter(|n| !n.is_empty()) {
                r.name = name.into();
            }
        }
        Ok(read_json(prj, id, &read))
    })
}

fn update_reference_drawing(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = ref_arg(prj, a.req("reference"))?;
        let (modified, size) = stamp(a)?;
        let r = ref_drawing::find_mut(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No reference drawing {}", id)))?;
        if let Some(file) = a.str("file").map(str::trim).filter(|f| !f.is_empty()) {
            r.path = file.replace('\\', "/");
        }
        let file = match r.path.rsplit('/').next().filter(|f| !f.is_empty()) {
            Some(f) => f.to_string(),
            None => r.name.clone(),
        };
        let read = ref_drawing::load(r, &file, a.req("dxf"))?;
        (r.modified, r.size) = (modified, size);
        Ok(read_json(prj, id, &read))
    })
}

/// Where a reference drawing goes or is looked for: the page `page`, or the level
/// `level` of the building `building`.
pub fn ref_owner(prj: &Project, a: &Args) -> Result<Owner, String> {
    match (a.str("page"), a.str("level")) {
        (Some(page), None) => Ok(Owner::Page(page_index(prj, page)?)),
        (None, Some(level)) => {
            let bi = super::buildings::building_arg(prj, a, "building")?;
            Ok(Owner::Level(super::buildings::level_arg(prj, bi, level)?))
        }
        _ => Err(tr("Give either a page or a building and a level").into()),
    }
}

/// The reference drawing `key`: its id, or its name (any case) if no other has it.
pub fn ref_arg(prj: &Project, key: &str) -> Result<u64, String> {
    let key = key.trim();
    let all = ref_drawing::all(prj);
    if let Some((_, r)) = all.iter().find(|(_, r)| key.parse::<u64>().is_ok_and(|id| id == r.id)) {
        return Ok(r.id);
    }
    let named: Vec<u64> = all.iter().filter(|(_, r)| r.name.eq_ignore_ascii_case(key)).map(|(_, r)| r.id).collect();
    match named[..] {
        [id] => Ok(id),
        [] => Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No reference drawing {}", key))),
        _ => Err(tr_fmt!("{} names several reference drawings; give its id", key)),
    }
}

/// A reference drawing as JSON: where it is, its placement, its layers and what its
/// drawing holds.
pub fn ref_drawing_json(prj: &Project, owner: Owner, r: &RefDrawing) -> Value {
    let decoded = ref_drawing::geometry(r);
    let mut v = json!({
        "id": r.id,
        "name": r.name,
        "path": r.path,
        "x": r.at.x,
        "y": r.at.y,
        "scale": r.scale,
        "angle": r.angle,
        "fade": r.fade,
        "layers": r.layers.iter().map(|l| json!({ "name": l.name, "visible": l.visible, "print": l.print })).collect::<Vec<_>>(),
    });
    match owner {
        Owner::Page(i) => v["page"] = json!(prj.pages[i].name),
        Owner::Level(id) => {
            if let Some((bi, li)) = openecraft_core::panel::buildings::find_level(&prj.layout, id) {
                let b = &prj.layout.buildings[bi];
                (v["building"], v["level"]) = (json!(b.name), json!(b.levels[li].name));
            }
        }
    }
    match decoded.as_ref() {
        Ok(g) => {
            v["elements"] = json!(g.items.len());
            v["bounds"] = json!({ "min": xy(g.bounds.min), "max": xy(g.bounds.max) });
        }
        Err(e) => v["error"] = json!(e),
    }
    v
}

fn list_reference_drawings(prj: &Project, a: &Args) -> Result<Value, String> {
    let only = if a.str("page").is_some() || a.str("level").is_some() { Some(ref_owner(prj, a)?) } else { None };
    let list: Vec<Value> = ref_drawing::all(prj).into_iter().filter(|(o, _)| only.is_none_or(|w| w == *o)).map(|(o, r)| ref_drawing_json(prj, o, r)).collect();
    Ok(json!(list))
}

/// Switches the layers named in the option `key` of `r` (`*`: all) with `f`.
fn switch_layers(r: &mut RefDrawing, a: &Args, key: &str, f: impl Fn(&mut RefLayer)) -> Result<(), String> {
    let Some(names) = a.str(key) else { return Ok(()) };
    for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let mut hit = false;
        for l in r.layers.iter_mut().filter(|l| name == "*" || l.name.eq_ignore_ascii_case(name)) {
            f(l);
            hit = true;
        }
        if !hit {
            return Err(tr_fmt!("The reference drawing {} has no layer {}", r.name, name));
        }
    }
    Ok(())
}

fn set_reference_drawing(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = ref_arg(prj, a.req("reference"))?;
        let r = ref_drawing::find_mut(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No reference drawing {}", id)))?;
        if let Some(name) = a.str("name") {
            if name.trim().is_empty() {
                return Err(tr("The name must not be empty").into());
            }
            r.name = name.trim().into();
        }
        if let Some(path) = a.str("path") {
            r.path = path.trim().replace('\\', "/");
        }
        if let Some(x) = num_in(a, "x", -1e9, 1e9)? {
            r.at.x = x;
        }
        if let Some(y) = num_in(a, "y", -1e9, 1e9)? {
            r.at.y = y;
        }
        if let Some(scale) = num_in(a, "scale", 1e-3, 1e6)? {
            r.scale = scale;
        }
        if let Some(angle) = num_in(a, "angle", -360.0, 360.0)? {
            r.angle = angle;
        }
        if let Some(fade) = int_in(a, "fade", 0, 100)? {
            r.fade = fade as u8;
        }
        switch_layers(r, a, "show", |l| l.visible = true)?;
        switch_layers(r, a, "hide", |l| l.visible = false)?;
        switch_layers(r, a, "print", |l| l.print = true)?;
        switch_layers(r, a, "no_print", |l| l.print = false)?;
        let (owner, r) = ref_drawing::find(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No reference drawing {}", id)))?;
        Ok(ref_drawing_json(prj, owner, r))
    })
}

fn delete_reference_drawing(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = ref_arg(prj, a.req("reference"))?;
        let (owner, _) = ref_drawing::find(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No reference drawing {}", id)))?;
        if let Some(list) = ref_drawing::of_mut(prj, owner) {
            list.retain(|r| r.id != id);
        }
        Ok(json!({ "deleted": id }))
    })
}

#[cfg(test)]
mod tests;
