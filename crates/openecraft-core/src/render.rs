//! Backend independent page rendering. The same code draws to the egui canvas and
//! to SVG export, so what you see is what you print.

use crate::panel::EnclosureExt;
use crate::panel::PanelItemExt;
use openecraft_i18n::{tr, tr_fmt};
use crate::geom::{p, P, R};
use crate::index::{Index, Loc};
use crate::model::*;
use crate::model::wiring::{WireLabel, WireLabelKind};
use crate::netlist;
use crate::panel::{self, Enclosure, Face, ItemKind, PanelItem};
use crate::parts::{Model2d, Prim2d};
use crate::parts::{self, FnKind};
use crate::analysis::Analysis;
use crate::{graphics, references, structure, text, wirenum};
use crate::symbols::{Anchor, BlockRow, ContactKind, FieldKind, Func, PictureSource, Prim, SymbolDef, SymbolRef};
use std::collections::{BTreeMap, BTreeSet, HashSet};


pub use crate::draw::{baseline, image_placeholder, Draw, Ink, CAP_HEIGHT};
pub use crate::model::VAnchor;
pub use crate::text::TextStyle;

/// Draws a text of the field `name` of a symbol (see [`Draw::field`]).
fn with_field(d: &mut dyn Draw, name: &str, f: impl FnOnce(&mut dyn Draw)) {
    d.field(Some(name));
    f(d);
    d.field(None);
}

/// Name of the field of a symbol a field of its definition shows.
fn field_name(kind: FieldKind) -> String {
    match kind {
        FieldKind::Label => "LABEL".into(),
        FieldKind::FunctionText => "FUNCTION_TEXT".into(),
        FieldKind::Tag => "TAG".into(),
        FieldKind::TagName => "TAG_NAME".into(),
        FieldKind::Product(_) => "PRODUCT".into(),
        FieldKind::Pin(i) => format!("PIN_{}", i + 1),
    }
}


/// Width of a letter of a report table in text heights: wider than [`text::LETTER`] (on screen
/// letters are wider), so that no line runs into the next column.
const CELL_LETTER: f32 = 0.576 * crate::text_height::EM;

/// Estimated width of a text.
pub(crate) fn text_width(text: &str, size: f32) -> f32 {
    text::est_width(text, size)
}

/// The page and the symbol a cross reference leads to (0: only the page is known).
type LinkTarget = (usize, u64);

/// Links the area of a text (estimated from its length) to a page.
fn link_text(d: &mut dyn Draw, pos: P, text: &str, size: f32, h: Anchor, page: usize) {
    let w = text_width(text, size);
    let x0 = match h {
        Anchor::Left => pos.x,
        Anchor::Center => pos.x - w / 2.0,
        Anchor::Right => pos.x - w,
    };
    d.link(p(x0, pos.y - size * 0.7), p(x0 + w, pos.y + size * 0.7), page);
}

mod cable_labels;
mod drilling;
mod model_view;
pub mod ref_drawing;
pub mod installation_plan;
pub mod lighting_plan;
pub mod lighting_report;
pub use cable_labels::{core_labels, core_labels_with_index, core_text_bounds, preview_core_labels, align_core_labels, CoreLabel};
mod wire_labels;
pub use wire_labels::{all_wire_labels, placed_wire_labels, PlacedWireLabel};
mod item_labels;
pub use item_labels::{item_labels, ItemLabelKind, PlacedItemLabel};

mod contact_cross;
mod interruption;
pub mod jumps;
mod part_picture;
mod pin_labels;
mod potential;
pub mod bar_drawing;
pub mod readability;
pub mod symbol_fields;
mod report_graphics;
pub mod revision_marks;

pub use interruption::{interruption_places, interruption_text_bounds, interruption_text_style, interruption_xref, is_vertical_point, side_places, turned_places, IntrText};
pub use pin_labels::{pin_label_places, pin_label_stacks, stack_head, PinLabelPlace};

pub use crate::draw::SYMBOL_W;
pub const WIRE_W: f32 = 0.35;
pub const TAG_SIZE: f32 = 2.5;
pub const SMALL_SIZE: f32 = 1.8;

#[derive(Default)]
pub struct Opts {
    pub selected: BTreeSet<u64>,
    pub highlight_wires: HashSet<u64>,
    /// Colours that replace the ones of wires and of symbols (by id) unless they are
    /// selected: the state of a running simulation.
    pub wire_inks: std::collections::HashMap<u64, Ink>,
    pub symbol_inks: std::collections::HashMap<u64, Ink>,
    pub show_pins: bool,
    /// Revision marks for changes since the last revision are drawn unless hidden.
    pub hide_revision_marks: bool,
    /// Draw the review layer (comments, redline / greenline markup).
    pub review: bool,
    pub review_selected: Option<crate::review::Hit>,
    /// Drawn on screen: layers that are not printed are shown.
    pub screen: bool,
    /// Draw the macro boxes (on screen only).
    pub macro_boxes: bool,
    /// Leave out the reference drawings.
    pub hide_ref_drawings: bool,
    /// Leave out the plot frame and the title block (the page's own elements alone).
    pub hide_frame: bool,
    /// Wires in their own inks, without the colours of their potentials (which are worked
    /// out on the whole project).
    pub plain_wires: bool,
    /// Leave out the cross references: those of tag blocks and fields, of interruption
    /// points and the contact images.
    pub hide_cross_references: bool,
    /// Leave out the drawing of the page (pictures, shapes, dimensions): a page on disk loads
    /// none (what a check draws, plan 3.25: no check reads the graphics).
    pub hide_drawing: bool,
}

/// Draws a complete page including frame and title block. An export of pages: a drawing on
/// disk is read for the call and not kept loaded (`Page::with_graphics`, plan 3.27 / 3.3), so
/// exporting every page of a project keeps no drawing in memory that was not there before.
pub fn draw_page(d: &mut dyn Draw, prj: &Project, idx: &Index, an: &Analysis, page_i: usize, opts: &Opts) {
    let labels = core_labels_with_index(prj, idx, page_i);
    prj.pages[page_i].with_graphics(|g| crate::frame::with_column_offsets(prj, || draw_page_drawn(d, prj, idx, an, page_i, opts, &labels, g)));
}

/// The editor shares one page layout between drawing, hit testing and dragging. The page shown
/// keeps its drawing loaded (`Page::graphics`).
pub fn draw_page_with_core_labels(d: &mut dyn Draw, prj: &Project, idx: &Index, an: &Analysis, page_i: usize, opts: &Opts, labels: &[CoreLabel]) {
    crate::frame::with_column_offsets(prj, || draw_page_drawn(d, prj, idx, an, page_i, opts, labels, prj.pages[page_i].graphics()));
}

/// [`draw_page_with_core_labels`] with the column offsets of the pages computed once and the
/// drawn fields `g` of the page.
#[allow(clippy::too_many_arguments)]
fn draw_page_drawn(d: &mut dyn Draw, prj: &Project, idx: &Index, an: &Analysis, page_i: usize, opts: &Opts, labels: &[CoreLabel], g: PageGraphics<'_>) {
    let page = &prj.pages[page_i];
    if !opts.hide_ref_drawings {
        for r in g.ref_drawings() {
            ref_drawing::draw(d, r, &ref_drawing::Affine::of(r), !opts.screen);
        }
    }
    if !opts.hide_frame {
        draw_frame(d, prj, page_i);
        crate::forms::draw_stamp(d, prj, page_i);
    }
    let frame = crate::frame::of_page(prj, page_i);
    match page.kind {
        PageKind::Cover => draw_cover(d, prj, &frame, crate::cover::own_layout(prj, page)),
        PageKind::Report(kind) => match crate::report_blocks::page_table(prj, an, page_i) {
            Some(t) => {
                if let Some(layout) = &t.layout {
                    crate::forms::draw_layout(d, layout, &t, prj, page_i, frame.area().min);
                } else if !(t.graphic && report_graphics::draw(d, kind, &t, &frame)) {
                    draw_report(d, &t, &frame);
                }
            }
            None => draw_missing_report(d, kind, &frame),
        },
        PageKind::Mounting(id) => draw_mounting_page(d, prj, id, page.mounting_face, &frame),
        PageKind::Drilling(id) => drilling::draw_page(d, prj, id, &frame),
        PageKind::Model(id) => model_view::draw_page(d, prj, id, page, &frame),
        PageKind::InstallationPlan(level) => installation_plan::draw_page(d, prj, an, page, level, &frame, (!opts.hide_ref_drawings).then_some(!opts.screen)),
        PageKind::Document => crate::document::draw(d, &frame, g.document()),
        PageKind::Schematic | PageKind::Overview | PageKind::Graphic => {}
    }
    // The items changed since the last revision as the revision style marks them.
    let marks = if opts.hide_revision_marks { Default::default() } else { revision_marks::item_marks(&prj.revision_style(), an, page_i) };
    if marks.is_empty() {
        draw_sheet_drawn(d, prj, idx, (&an.netlist, &an.open), page_i, opts, labels, (!opts.hide_drawing).then_some(g));
    } else {
        let mut marked = revision_marks::Restyled::new(d, &marks, prj);
        draw_sheet_drawn(&mut marked, prj, idx, (&an.netlist, &an.open), page_i, opts, labels, (!opts.hide_drawing).then_some(g));
    }
    if !opts.hide_revision_marks {
        revision_marks::draw_deleted_and_clouds(d, prj, idx, an, page_i, opts);
        revision_marks::draw_markers(d, prj, an, page_i);
    }
    if opts.review {
        crate::review::draw(d, prj, page_i, opts.review_selected);
    }
    if opts.screen && opts.macro_boxes {
        for b in &page.macro_boxes {
            if let Some(r) = crate::macro_boxes::bounds(prj, page_i, b) {
                let (a, c) = (p(r.min.x - 2.0, r.min.y - 4.5), p(r.max.x + 2.0, r.max.y + 2.0));
                d.poly(&[a, p(c.x, a.y), c, p(a.x, c.y)], true, 0.2, Ink::Ghost, false);
                d.line(a, p(c.x, a.y), 0.2, Ink::Ghost, true);
                d.text(p(a.x + 1.0, a.y + 2.2), &b.name, 2.0, Anchor::Left, VAnchor::Middle, Ink::Ghost);
            }
        }
    }
}

/// The items of a page (pictures, shapes, wires with their numbers, symbols, free texts, …)
/// without its frame, the content its kind generates, the revision marks and the review;
/// each item announced with [`Draw::item`] or [`Draw::begin_symbol`]. Needs of the analysis
/// only the two netlists (`nets`, `open`: wire colours and numbers). A drawing on disk is read
/// for the call and not kept loaded, as by [`draw_page`]; none at all with [`Opts::hide_drawing`].
pub fn draw_sheet(d: &mut dyn Draw, prj: &Project, idx: &Index, nets: (&netlist::Netlist, &netlist::Netlist), page_i: usize, opts: &Opts, labels: &[CoreLabel]) {
    if opts.hide_drawing {
        return draw_sheet_drawn(d, prj, idx, nets, page_i, opts, labels, None);
    }
    prj.pages[page_i].with_graphics(|g| draw_sheet_drawn(d, prj, idx, nets, page_i, opts, labels, Some(g)))
}

/// [`draw_sheet`] with the drawn fields `g` of the page, none when [`Opts::hide_drawing`] leaves
/// them out.
#[allow(clippy::too_many_arguments)]
fn draw_sheet_drawn(d: &mut dyn Draw, prj: &Project, idx: &Index, (nets, open): (&netlist::Netlist, &netlist::Netlist), page_i: usize, opts: &Opts, labels: &[CoreLabel], g: Option<PageGraphics<'_>>) {
    let page = &prj.pages[page_i];
    let shown = |layer: &str| graphics::shown(prj, layer, !opts.screen);
    let item_ink = |id: u64, own: Option<[u8; 3]>, layer: &str, normal: Ink| {
        if opts.selected.contains(&id) {
            return Ink::Selected;
        }
        let look = graphics::Look::of(prj, layer);
        let rgb = own.or_else(|| graphics::color(prj, layer));
        match (rgb, normal) {
            (Some(c), _) => Ink::Color(look.blend(c)),
            (None, Ink::Line | Ink::Text) if look.transparent() && !opts.screen => Ink::Color(look.blend([0, 0, 0])),
            _ => normal,
        }
    };
    for img in g.map_or(&[][..], |g| g.images()).iter().filter(|i| shown(&i.layer)) {
        d.layer(Some(&img.layer));
        d.item(Some(img.id));
        if img.angle == 0.0 {
            d.image(img);
        } else {
            d.image_quad(img, &graphics::image_corners(img));
        }
        if opts.selected.contains(&img.id) {
            d.poly(&graphics::image_corners(img), true, SYMBOL_W, Ink::Selected, false);
        }
    }
    for s in g.map_or(&[][..], |g| g.shapes()).iter().filter(|s| shown(&s.layer)) {
        d.layer(Some(&s.layer));
        d.item(Some(s.id));
        let look = graphics::Look::of(prj, &s.layer);
        let own = s.color.or_else(|| line_type_color(look.shape_line_type(s)));
        draw_shape_on_layer(d, s, item_ink(s.id, own, &s.layer, Ink::Line), look);
    }
    for dm in g.map_or(&[][..], |g| g.dimensions()).iter().filter(|x| shown(&x.layer)) {
        d.layer(Some(&dm.layer));
        d.item(Some(dm.id));
        let look = graphics::Look::of(prj, &dm.layer);
        draw_dimension_on_layer(d, dm, item_ink(dm.id, line_type_color(look.line_type()), &dm.layer, Ink::Line), look);
    }
    d.layer(None);
    for b in &page.structure_boxes {
        d.item(Some(b.id));
        let ink = if opts.selected.contains(&b.id) { Ink::Selected } else { b.color.map(Ink::Color).unwrap_or(Ink::Line) };
        draw_structure_box(d, b, ink);
    }
    // Regions are drawn on screen only: they give structure and values, prints and exports
    // show what the devices took.
    for r in page.regions.iter().filter(|_| opts.screen) {
        d.item(Some(r.id));
        draw_region(d, r, if opts.selected.contains(&r.id) { Ink::Selected } else { Ink::Line });
    }
    d.item(None);
    let dots = netlist::junctions(prj, page);
    let bent = draw_sheet_wires(d, prj, (nets, open), page, opts, &dots);
    d.item(None);
    let style = &prj.wire_settings;
    // A directed T-junction replaces the dot where it fits its wires.
    let directed: Vec<P> = page.junctions.iter().filter(|j| !j.dot && !j.is_corner() && netlist::junctions::fits(prj, page, j)).map(|j| j.pos).collect();
    for j in dots {
        if directed.iter().any(|q| q.same(j)) {
            continue;
        }
        if let Some(r) = jumps::dot_radius(page, j, style.tee) {
            d.circle(j, r, 0.0, Ink::Wire, true);
        }
    }
    for (ji, j) in page.junctions.iter().enumerate() {
        d.item(Some(j.id));
        let ink = if opts.selected.contains(&j.id) { Ink::Selected } else { Ink::Wire };
        // Diagonals the wires bend into are drawn by them, the others in the ink of
        // their wire; a selected junction draws all of them on top.
        let links: Vec<(usize, Option<Ink>)> = if ink == Ink::Selected { Vec::new() } else { bent.iter().filter(|b| b.junction == ji).map(|b| (b.link, b.ink)).collect() };
        draw_junction_with(d, prj, page, j, ink, &links);
    }
    draw_wire_labels(d, prj, (nets, open), page_i, labels, !opts.screen);
    d.item(None);
    let structured = !structure::page_structure(page).is_empty() || structure::has_givers(page);
    for s in &page.symbols {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        let ink = if opts.selected.contains(&s.id) { Ink::Selected } else { opts.symbol_inks.get(&s.id).copied().unwrap_or(Ink::Line) };
        draw_page_symbol(d, prj, idx, page_i, structured, !opts.screen, !opts.hide_cross_references, &def, s, ink);
        if opts.show_pins {
            for i in 0..def.pins.len() {
                d.circle(def.pin_world(i, s.pos, s.rot, s.mirror), 0.6, 0.15, Ink::Pin, false);
            }
        }
    }
    for cd in &page.cable_defs {
        d.item(Some(cd.id));
        let ink = if opts.selected.contains(&cd.id) { Ink::Selected } else { Ink::Line };
        draw_cable_def(d, prj, page, cd, ink);
    }
    // A point placed for a number shows as the number of its wire.
    for cd in page.conn_defs.iter().filter(|c| !c.hidden && c.planned().is_none()) {
        d.item(Some(cd.id));
        let ink = if opts.selected.contains(&cd.id) { Ink::Selected } else { Ink::Line };
        draw_conn_def(d, page, cd, ink);
    }
    for t in page.texts.iter().filter(|t| shown(&t.layer)) {
        d.layer(Some(&t.layer));
        d.item(Some(t.id));
        let styled = graphics::Look::of(prj, &t.layer).text(t);
        draw_text_item(d, prj, page_i, &styled, item_ink(t.id, t.color, &t.layer, Ink::Text));
    }
    d.item(None);
    d.layer(None);
}

/// The text of a free text as shown: placeholders such as `{page}` or `{prop:Name}`
/// (special texts) are filled in.
pub fn text_shown(prj: &Project, page_i: usize, t: &TextItem) -> String {
    if t.text.contains('{') {
        crate::forms::fill(&t.text, prj, page_i)
    } else {
        t.text.clone()
    }
}

/// Area of a free text as shown (picking).
pub fn text_bounds(prj: &Project, page_i: usize, t: &TextItem) -> R {
    let t = &graphics::Look::of(prj, &t.layer).text(t);
    text::bounds(t, &text_shown(prj, page_i, t))
}

/// Draws a free text: background and frame, its lines with rotation, alignment and
/// style, and its hyperlink.
pub fn draw_text_item(d: &mut dyn Draw, prj: &Project, page_i: usize, t: &TextItem, ink: Ink) {
    let shown = text_shown(prj, page_i, t);
    if t.background || t.frame {
        let c = text::corners(t, &shown, 0.25);
        if t.background {
            d.poly(&c, true, 0.0, Ink::Paper, true);
        }
        if t.frame {
            d.poly(&c, true, SYMBOL_W, if ink == Ink::Text { Ink::Line } else { ink }, false);
        }
    }
    let style = TextStyle::of(t);
    for (q, line) in text::lines(t, &shown) {
        d.styled_text(q, &line, &style, ink);
    }
    if openecraft_parts::api::is_web_link(&t.link) {
        let b = text::bounds(t, &shown);
        d.link_url(b.min, b.max, &t.link);
    }
}

/// The colour of the colour index of a line type, for the lines without a colour of their
/// own; before the colour of the layer.
pub fn line_type_color(lt: &graphics::LineTypeDef) -> Option<[u8; 3]> {
    (lt.color_index > 0).then(|| graphics::aci_rgb(lt.color_index))
}

pub fn draw_shape(d: &mut dyn Draw, s: &Shape, ink: Ink) {
    draw_shape_on_layer(d, s, ink, graphics::Look::NONE);
}

/// The width a shape's lines are drawn with: its own, the layer's or the symbol line.
pub fn shape_width(s: &Shape, look: graphics::Look) -> f32 {
    match look.weight(s.width) {
        w if w > 0.0 => w,
        _ => SYMBOL_W,
    }
}

/// A shape with the line weight and line type of its layer where it has none of its own.
fn draw_shape_on_layer(d: &mut dyn Draw, s: &Shape, ink: Ink, look: graphics::Look) {
    let width = shape_width(s, look);
    let (pts, closed) = graphics::outline(s);
    if pts.len() < 2 {
        return;
    }
    // Closed and filled arrow heads: the line stops at their base (a spline then runs
    // along its points).
    let (pts, pieces) = match graphics::arrow_cut(s, width) {
        Some(cut) => (cut, Vec::new()),
        None => (pts, graphics::spline_pieces(s)),
    };
    for h in graphics::arrows(s, width) {
        let corners = h.points();
        match h.end {
            LineEnd::Open => d.poly(&corners, false, width, ink, false),
            _ => {
                if h.end == LineEnd::Filled && ink != Ink::Ghost {
                    d.poly(&corners, true, 0.0, ink, true);
                }
                d.poly(&corners, true, width, ink, false);
            }
        }
    }
    if s.fill && closed && ink != Ink::Ghost {
        if graphics::is_sector(s) {
            d.fan(pts[0], &pts[1..], ink);
        } else if !pieces.is_empty() {
            d.curve(&pieces, true, 0.0, ink, true);
        } else {
            d.poly(&pts, true, 0.0, ink, true);
        }
    }
    let lt = look.shape_line_type(s);
    // The two patterns of the layers before the line-type table keep their drawing: the
    // dashes of the back ends and the strokes of [`dash_dot`].
    let legacy = s.pattern_length == 0.0 && matches!(lt.name.as_str(), "dashed" | "dash_dot");
    let dotted = legacy && lt.name == "dash_dot";
    let dashed = legacy && lt.name == "dashed";
    let pattern = if legacy { None } else { lt.dashes(s.pattern_length, width) };
    if let Some(pattern) = pattern {
        // Curves and outlines of the projection "continuous" run the pattern on across
        // their points; the corners of other outlines start it anew.
        let curve = graphics::is_spline(s) || matches!(s.kind, ShapeKind::Circle | ShapeKind::Ellipse | ShapeKind::Arc);
        if curve || lt.projection == graphics::Projection::Continuous {
            patterned(d, &pts, closed, width, ink, pattern.period, &pattern.marks);
        } else {
            let n = if closed { pts.len() } else { pts.len() - 1 };
            for i in 0..n {
                patterned(d, &[pts[i], pts[(i + 1) % pts.len()]], false, width, ink, pattern.period, &pattern.marks);
            }
        }
    } else if (dashed || dotted) && graphics::is_spline(s) {
        // The points of a curve lie close together: the pattern runs on along the whole
        // curve instead of starting again at each of them (also when it stops at a head).
        let marks: &[(f64, f64)] = if dotted { &[(0.0, 6.0), (7.2, 0.4)] } else { &[(0.0, 1.5)] };
        patterned(d, &pts, closed, width, ink, if dotted { 8.8 } else { 2.5 }, marks);
    } else if dashed || dotted || matches!(s.kind, ShapeKind::Line | ShapeKind::Rect) {
        let n = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if dotted {
                dash_dot(d, a, b, width, ink);
            } else {
                d.line(a, b, width, ink, dashed);
            }
        }
    } else if !pieces.is_empty() {
        d.curve(&pieces, closed, width, ink, false);
    } else {
        d.poly(&pts, closed, width, ink, false);
    }
}

/// Outline of a structure box (dash-dot, dashed or solid) with its identifiers and
/// description inside the chosen corner.
pub fn draw_structure_box(d: &mut dyn Draw, b: &structure::StructureBox, ink: Ink) {
    let r = b.rect();
    let corners = [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)];
    for i in 0..4 {
        let (a, c) = (corners[i], corners[(i + 1) % 4]);
        match b.line {
            structure::BoxLine::Solid => d.line(a, c, SYMBOL_W, ink, false),
            structure::BoxLine::Dashed => d.line(a, c, SYMBOL_W, ink, true),
            structure::BoxLine::DashDot => dash_dot(d, a, c, SYMBOL_W, ink),
        }
    }
    let lines = crate::structure_boxes::label_lines(b);
    let at = crate::structure_boxes::label_pos(b);
    let (h, top) = match b.label {
        structure::BoxCorner::TopLeft => (Anchor::Left, true),
        structure::BoxCorner::TopRight => (Anchor::Right, true),
        structure::BoxCorner::BottomLeft => (Anchor::Left, false),
        structure::BoxCorner::BottomRight => (Anchor::Right, false),
    };
    let step = TAG_SIZE * 1.35;
    let n = lines.len() as f32;
    for (i, l) in lines.iter().enumerate() {
        let y = if top { at.y + i as f32 * step } else { at.y - (n - 1.0 - i as f32) * step };
        d.text(p(at.x, y), l, TAG_SIZE, h, if top { VAnchor::Top } else { VAnchor::Bottom }, ink);
    }
}

/// Outline of a region (dash-dot) with its name and the identifiers it gives inside it at its
/// top left ([`crate::model::region::Region::label_pos`]).
pub fn draw_region(d: &mut dyn Draw, r: &crate::model::region::Region, ink: Ink) {
    let n = r.polygon.len();
    if n < 2 {
        return;
    }
    for i in 0..n {
        dash_dot(d, r.polygon[i], r.polygon[(i + 1) % n], SYMBOL_W, ink);
    }
    let at = r.label_pos();
    let lines = [r.identifiers(), r.name.clone()];
    for (i, l) in lines.iter().filter(|l| !l.is_empty()).enumerate() {
        d.text(p(at.x, at.y + i as f32 * TAG_SIZE * 1.35), l, TAG_SIZE, Anchor::Left, VAnchor::Top, ink);
    }
}

/// Dash-dot line (long dash, gap, dot, gap) as single strokes, so that every back end
/// draws it alike.
fn dash_dot(d: &mut dyn Draw, a: P, b: P, width: f32, ink: Ink) {
    // One pattern is a dash and a dot with their gaps; positions are counted from the start in
    // f64, so a long edge neither loses its steps nor loops, and an edge longer than the most
    // patterns (a file written without the limits of the outline) is drawn solid.
    const PATTERN: f64 = 8.8;
    const MAX_PATTERNS: f64 = 20_000.0;
    let len = (a.dist(b)) as f64;
    if !len.is_finite() || len <= 0.0 {
        return;
    }
    if len / PATTERN > MAX_PATTERNS {
        d.line(a, b, width, ink, false);
        return;
    }
    let at = |t: f64| a + (b - a) * ((t / len) as f32);
    for k in 0..(len / PATTERN).ceil() as u32 {
        let base = k as f64 * PATTERN;
        for (start, l) in [(0.0, 6.0), (7.2, 0.4)] {
            let s = base + start;
            if s >= len {
                break;
            }
            d.line(at(s), at((s + l).min(len)), width, ink, false);
        }
    }
}

/// The line through `pts` drawn in a pattern of `period` mm with strokes at `marks`
/// (start, length), counted along the whole line; beyond the most patterns it is solid.
fn patterned(d: &mut dyn Draw, pts: &[P], closed: bool, width: f32, ink: Ink, period: f64, marks: &[(f64, f64)]) {
    const MAX_PATTERNS: f64 = 20_000.0;
    let mut path = pts.to_vec();
    if closed {
        path.push(pts[0]);
    }
    let mut at = vec![0.0f64];
    for w in path.windows(2) {
        at.push(at[at.len() - 1] + w[0].dist(w[1]) as f64);
    }
    let len = at[at.len() - 1];
    if !len.is_finite() || len <= 0.0 {
        return;
    }
    if len / period > MAX_PATTERNS {
        d.poly(pts, closed, width, ink, false);
        return;
    }
    let point = |i: usize, t: f64| {
        let span = at[i + 1] - at[i];
        let f = if span > 0.0 { ((t - at[i]) / span) as f32 } else { 0.0 };
        path[i] + (path[i + 1] - path[i]) * f
    };
    let mut i = 0;
    for k in 0..(len / period).ceil() as u32 {
        for &(start, l) in marks {
            let s = k as f64 * period + start;
            if s >= len {
                break;
            }
            let e = (s + l).min(len);
            while i + 2 < at.len() && at[i + 1] <= s {
                i += 1;
            }
            let mut stroke = vec![point(i, s)];
            let mut j = i;
            while j + 2 < at.len() && at[j + 1] < e {
                j += 1;
                stroke.push(path[j]);
            }
            stroke.push(point(j, e));
            d.poly(&stroke, false, width, ink, false);
        }
    }
}

/// Dimension line with arrows, extension lines and the measured value.
pub fn draw_dimension(d: &mut dyn Draw, dm: &Dimension, ink: Ink) {
    draw_dimension_on_layer(d, dm, ink, graphics::Look::NONE);
}

/// A dimension with the line weight and line type of its layer.
fn draw_dimension_on_layer(d: &mut dyn Draw, dm: &Dimension, ink: Ink, look: graphics::Look) {
    let g = graphics::dim_geom(dm);
    let w = match look.weight(0.0) {
        w if w > 0.0 => w,
        _ => SYMBOL_W * 0.7,
    };
    let lt = look.line_type();
    let pattern = lt.dashes(0.0, w);
    let line = |d: &mut dyn Draw, a: P, b: P| match (lt.name.as_str(), &pattern) {
        ("dashed", _) => d.line(a, b, w, ink, true),
        ("dash_dot", _) => dash_dot(d, a, b, w, ink),
        (_, Some(pt)) => patterned(d, &[a, b], false, w, ink, pt.period, &pt.marks),
        (_, None) => d.line(a, b, w, ink, false),
    };
    line(d, g.line.0, g.line.1);
    for (a, b) in g.ext {
        line(d, a, b);
    }
    if g.line.0.dist(g.line.1) > graphics::ARROW * 1.5 {
        for a in g.arrows {
            d.poly(&a, true, 0.0, ink, true);
        }
    }
    let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
    let text = graphics::dim_text(dm);
    match g.text_side {
        Some(right) => {
            let anchor = if right { Anchor::Left } else { Anchor::Right };
            d.text(g.text_pos, &text, TAG_SIZE, anchor, VAnchor::Middle, text_ink);
        }
        None if g.text_below => d.text(g.text_pos + p(0.0, TAG_SIZE * 0.6), &text, TAG_SIZE, Anchor::Center, VAnchor::Middle, text_ink),
        None => d.text(g.text_pos, &text, TAG_SIZE, Anchor::Center, VAnchor::Bottom, text_ink),
    }
}

/// The directional symbol of a T-junction: a diagonal from its source to its second
/// target (the first target lies straight on); a dot when it is drawn as one. A
/// corner that fits its wires is the bend of the wires and draws nothing. One that
/// does not fit its wires is drawn in the error colour with its arms. The selected one
/// gets a ring.
pub fn draw_junction(d: &mut dyn Draw, prj: &Project, page: &Page, j: &Junction, ink: Ink) {
    draw_junction_with(d, prj, page, j, ink, &[]);
}

/// [`draw_junction`] with the diagonals the wires left (link index into
/// [`Junction::links`]): left out where the wire drew it (`None`), else in the given
/// ink.
fn draw_junction_with(d: &mut dyn Draw, prj: &Project, page: &Page, j: &Junction, ink: Ink, links: &[(usize, Option<Ink>)]) {
    let fits = netlist::junctions::fits(prj, page, j);
    let mark = if fits { ink } else { Ink::Error };
    // The dot of a fitting one is the connection dot the wires get anyway.
    symbol_with(d, j, mark, !fits || !(j.dot || j.is_corner()), ink == Ink::Selected || !fits, links);
}

/// The symbol of a connection symbol at its position: the diagonal of a T-junction
/// from its source to its second target, or a dot; the two short arms of a corner;
/// with `ring` a circle around it.
pub fn junction_symbol(d: &mut dyn Draw, j: &Junction, ink: Ink, symbol: bool, ring: bool) {
    symbol_with(d, j, ink, symbol, ring, &[]);
}

fn symbol_with(d: &mut dyn Draw, j: &Junction, ink: Ink, symbol: bool, ring: bool, links: &[(usize, Option<Ink>)]) {
    if symbol && j.is_corner() {
        for a in j.arms() {
            d.line(j.pos, j.pos + a.vector() * JUNCTION_R, WIRE_W, ink, false);
        }
    } else if symbol && j.dot {
        d.circle(j.pos, 0.7, 0.0, ink, true);
    } else if symbol {
        // The first target lies straight on, the others get a diagonal.
        for (i, (a, b)) in j.links().into_iter().enumerate().skip(1) {
            let ink = match links.iter().find(|l| l.0 == i) {
                Some((_, None)) => continue,
                Some((_, Some(wire))) => *wire,
                None => ink,
            };
            d.line(j.pos + a.vector() * JUNCTION_R, j.pos + b.vector() * JUNCTION_R, WIRE_W, ink, false);
        }
    }
    if ring {
        d.circle(j.pos, JUNCTION_R * 0.7, SYMBOL_W, ink, false);
    }
}

/// Reach of the diagonal of a T-junction (mm).
pub const JUNCTION_R: f32 = 2.0;

/// Diamond on the wire and the defined values beside it.
fn draw_conn_def(d: &mut dyn Draw, page: &Page, cd: &ConnDef, ink: Ink) {
    let q = cd.pos;
    let r = 0.9;
    d.poly(&[q + p(0.0, -r), q + p(r, 0.0), q + p(0.0, r), q + p(-r, 0.0)], true, SYMBOL_W, ink, ink != Ink::Line);
    let text = crate::conndef::label(cd);
    if text.is_empty() {
        return;
    }
    let text_ink = if ink == Ink::Line { Ink::CrossRef } else { ink };
    let vertical = crate::conndef::wire_of(page, cd).is_some_and(|w| (w.b.x - w.a.x).abs() < (w.b.y - w.a.y).abs());
    if vertical {
        d.text(q + p(1.6, 0.0), &text, SMALL_SIZE, Anchor::Left, VAnchor::Middle, text_ink);
    } else {
        d.text(q + p(0.0, 3.4), &text, SMALL_SIZE, Anchor::Center, VAnchor::Bottom, text_ink);
    }
}

/// Cable definition line, shield and the cable data at its end.
fn draw_cable_def(d: &mut dyn Draw, prj: &Project, page: &Page, cd: &CableDef, ink: Ink) {
    d.line(cd.a, cd.b, SYMBOL_W, ink, false);
    let v = cd.b - cd.a;
    let len = v.len();
    if len < 0.1 {
        return;
    }
    let u = v * (1.0 / len);
    if cd.shield {
        let c = cd.a + v * 0.5;
        let n = p(-u.y, u.x);
        let pts: Vec<P> = (0..48)
            .map(|i| {
                let t = (i as f32 / 48.0) * std::f32::consts::TAU;
                c + u * (t.cos() * len * 0.42) + n * (t.sin() * 1.6)
            })
            .collect();
        d.poly(&pts, true, SYMBOL_W * 0.7, ink, false);
    }
    let text_ink = if ink == Ink::Line { Ink::CrossRef } else { ink };
    for (t, q, size, anchor) in cable_def_texts(prj, page, cd) {
        d.text(q, &t, size, anchor, VAnchor::Middle, text_ink);
    }
}

fn cable_def_texts(prj: &Project, page: &Page, cd: &CableDef) -> Vec<(String, P, f32, Anchor)> {
    let v = cd.b - cd.a;
    if v.len() < 0.1 { return Vec::new(); }
    let u = v * (1.0 / v.len());
    let lines = crate::cabledef::label(prj, page, cd);
    let horizontal = u.x.abs() >= u.y.abs();
    lines.iter().enumerate().map(|(i, t)| {
        let size = if i == 0 { TAG_SIZE } else { SMALL_SIZE };
        if horizontal {
            let anchor = if u.x >= 0.0 { Anchor::Left } else { Anchor::Right };
            let q = cd.b + u * 1.2 + p(0.0, i as f32 * 3.0 - (lines.len() as f32 - 1.0) * 1.5);
            (t.clone(), q, size, anchor)
        } else {
            let q = cd.b + u * 2.0 + p(0.0, if u.y >= 0.0 { i as f32 * 3.0 + 1.0 } else { -((lines.len() - 1 - i) as f32) * 3.0 - 1.0 });
            (t.clone(), q, size, Anchor::Center)
        }
    }).collect()
}

/// The same label positions used by the canvas and exports, for picking a cable.
pub fn cable_def_text_bounds(prj: &Project, page: &Page, cd: &CableDef) -> Vec<R> {
    cable_def_texts(prj, page, cd).into_iter().map(|(text, q, size, anchor)| {
        let width = text_width(&text, size).max(size);
        let x = match anchor { Anchor::Left => q.x, Anchor::Center => q.x - width / 2.0, Anchor::Right => q.x - width };
        R::from_points(p(x, q.y - size * 0.6), p(x + width, q.y + size * 0.6))
    }).collect()
}

/// The symbol with the tag `tag` and the texts of its function, as its fields show them.
fn with_function_texts(prj: &Project, s: &SymbolInst, tag: String) -> SymbolInst {
    let f = prj.function_of(s);
    SymbolInst { tag, label: f.label.clone(), function_text: f.function_text.clone(), ..s.clone() }
}

/// A symbol of a page with its fields, references (`xrefs`) and annotations.
#[allow(clippy::too_many_arguments)]
fn draw_page_symbol(d: &mut dyn Draw, prj: &Project, idx: &Index, page_i: usize, structured: bool, export: bool, xrefs: bool, def: &SymbolDef, s: &SymbolInst, ink: Ink) {
    let page = &prj.pages[page_i];
    let tag = if hides_tag(prj, page_i, def, s) {
        String::new()
    } else if structured {
        structure::relative_at(page, s.pos, &s.tag)
    } else {
        s.tag.clone()
    };
    let reference_lines = if xrefs && references::has_field(def, s) { references::shown(prj, idx, page_i, def, s) } else { Vec::new() };
    let property = |key: &str| if key == references::PROPERTY { references::text(&reference_lines) }
        else { crate::props::symbol_property_text(prj, page_i, s, key) };
    let picture = |source| part_picture::of(prj, s, source);
    d.begin_symbol(def, s);
    if tag != s.tag || s.is_placement() {
        draw_symbol_resolved(d, def, &with_function_texts(prj, s, tag), ink, (&property, &reference_lines, Some(&picture), Some(&prj.structures.notation)));
    } else {
        draw_symbol_resolved(d, def, s, ink, (&property, &reference_lines, Some(&picture), Some(&prj.structures.notation)));
    }
    draw_annotations(d, prj, idx, page_i, export, xrefs, def, s, ink);
    d.end_symbol();
}

/// The cross references a symbol of a page draws: their areas and the pages they lead to.
pub fn symbol_links(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Vec<(R, usize)> {
    symbol_targets(prj, idx, page_i, def, s).into_iter().map(|(area, page, _)| (area, page)).collect()
}

/// [`symbol_links`] with the symbol each leads to (0: only the page is known).
pub fn symbol_targets(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Vec<(R, usize, u64)> {
    #[derive(Default)]
    struct Links {
        found: Vec<(R, usize, u64)>,
        next: u64,
    }
    impl Draw for Links {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {}
        fn link(&mut self, min: P, max: P, page: usize) {
            self.found.push((R::from_points(min, max), page, std::mem::take(&mut self.next)));
        }
        fn link_symbol(&mut self, id: u64) {
            self.next = id;
        }
    }
    let page = &prj.pages[page_i];
    let structured = !structure::page_structure(page).is_empty() || structure::has_givers(page);
    let mut links = Links::default();
    draw_page_symbol(&mut links, prj, idx, page_i, structured, false, true, def, s, Ink::Line);
    links.found
}

/// Draws only the symbol graphics (used for canvas, ghost and library previews).
pub fn draw_symbol(d: &mut dyn Draw, def: &SymbolDef, s: &SymbolInst, ink: Ink) {
    draw_symbol_resolved(d, def, s, ink, (&|key| s.values.get(key).cloned().unwrap_or_default(), &[], None, None));
}

/// The pictures of the parts of a placed symbol ([`Prim::PartPicture`]); none where no
/// project is at hand (previews), which show the placeholders' frames.
type Pictures<'a> = Option<&'a dyn Fn(PictureSource) -> Option<crate::document::Document>>;

/// What the fields of a placed symbol show: its properties, its cross references, the
/// pictures of its parts and the notation its tag fields are shown in (the tag of the
/// instance stays in the default notation, which the fields parse).
type Resolve<'a> = (&'a dyn Fn(&str) -> String, &'a [references::Reference], Pictures<'a>, Option<&'a crate::structure::notation::Notation>);

fn draw_symbol_resolved(d: &mut dyn Draw, def: &SymbolDef, s: &SymbolInst, ink: Ink, resolve: Resolve) {
    // A device box drawn to its size.
    if let Some(sz) = s.size {
        let c = [p(0.0, 0.0), p(sz.x, 0.0), sz, p(0.0, sz.y)].map(|q| s.pos + q.transform(s.rot, false));
        for i in 0..4 {
            d.line(c[i], c[(i + 1) % 4], SYMBOL_W, ink, true);
        }
        return;
    }
    // The name of interruption points and of turned potential arrows has a place of its own.
    let potential = potential::label_at(def, s);
    let labels = def.func != Func::Interruption && potential.is_none();
    if s.pins.len() < def.pins.len() {
        let mut preview = s.clone();
        for pin in def.pins.iter().skip(preview.pins.len()) {
            preview.pins.push(pin.label.into());
        }
        draw_prims_resolved(d, &def.prims, &preview, ink, resolve, labels);
    } else {
        draw_prims_resolved(d, &def.prims, s, ink, resolve, labels);
    }
    if let Some(place) = potential {
        potential::draw_label(d, place, s, ink);
    } else if !labels {
        interruption::draw_label(d, def, s, ink);
    }
}

/// Symbol graphics placed like the instance `s` (also used by the symbol editor).
pub fn draw_prims(d: &mut dyn Draw, prims: &[Prim], s: &SymbolInst, ink: Ink) {
    draw_prims_resolved(d, prims, s, ink, (&|key| s.values.get(key).cloned().unwrap_or_default(), &[], None, None), true);
}

/// The text of a field; the tag fields parse the stored tag and show it in `notation`.
pub fn field_text(s: &SymbolInst, kind: FieldKind, notation: Option<&crate::structure::notation::Notation>) -> String {
    let show = |t: &str| notation.map_or_else(|| t.to_owned(), |n| n.show(t));
    match kind {
        FieldKind::Label => s.label.clone(),
        FieldKind::FunctionText => s.function_text.clone(),
        FieldKind::Tag => show(&s.tag),
        FieldKind::TagName => show(&crate::structure::Dt::parse(&s.tag).name),
        FieldKind::Pin(i) => s.pins.get(i).cloned().unwrap_or_default(),
        FieldKind::Product(levels) => {
            let dt = crate::structure::Dt::parse(&s.tag);
            let product = if dt.product.is_empty() { dt.name } else { format!("-{}{}", dt.product, dt.name) };
            let start = product.rmatch_indices('-').nth(levels.saturating_sub(1)).map_or(0, |(i, _)| i);
            show(&product[start..])
        }
    }
}

/// Symbol graphics, with or without the label fields (`labels`). Graphics with a colour
/// of their own keep it in the line and frame inks (a coloured logo in the artwork of a
/// plot frame), not when highlighted or greyed.
fn draw_prims_resolved(d: &mut dyn Draw, prims: &[Prim], s: &SymbolInst, ink: Ink, (property, refs, pictures, notation): Resolve, labels: bool) {
    let tf = |q: P| s.pos + q.transform(s.rot, s.mirror);
    let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
    let own = |color: &Option<[u8; 3]>, base: Ink| if matches!(ink, Ink::Line | Ink::Frame) { color.map(Ink::Color).unwrap_or(base) } else { base };
    let bounds = std::cell::OnceCell::new();
    let graphics = || *bounds.get_or_init(|| crate::symbols::bounds_of(prims, std::iter::empty()));
    let mut seen: Vec<String> = Vec::new();
    for prim in prims {
        match prim {
            Prim::PropertyBlock(block) => draw_property_block(d, block, s, ink, property, refs, notation),
            Prim::Line { a, b, dashed } => d.line(tf(*a), tf(*b), SYMBOL_W, ink, *dashed),
            Prim::Poly { pts, closed, fill } => {
                let v: Vec<P> = pts.iter().map(|q| tf(*q)).collect();
                d.poly(&v, *closed, SYMBOL_W, ink, *fill);
            }
            Prim::Circle { c, r, fill, color } => d.circle(tf(*c), *r, SYMBOL_W, own(color, ink), *fill),
            Prim::Image { name, data, corners } => {
                let world = corners.map(tf);
                let image = ImageItem {
                    a: world[0], b: world[2],
                    file: crate::document::Document { name: name.clone(), data: data.clone() },
                    ..Default::default()
                };
                d.image_quad(&image, &world);
            }
            Prim::PartPicture { source, corners, name, data } => {
                let fallback = || (!data.is_empty()).then(|| crate::document::Document { name: name.clone(), data: data.clone() });
                let picture = pictures.and_then(|of| of(*source)).or_else(fallback);
                part_picture::draw(d, corners.map(tf), picture, pictures.is_none());
            }
            Prim::Path { pts, closed, fill, width, color, dashed } => {
                let pen = own(color, ink);
                let points: Vec<_> = pts.iter().map(|q| tf(*q)).collect();
                if *dashed && !*fill {
                    for pair in points.windows(2) { d.line(pair[0],pair[1],*width,pen,true); }
                    if *closed && points.len()>2 { d.line(points[points.len()-1],points[0],*width,pen,true); }
                } else {
                    d.poly(&points,*closed,*width,pen,*fill);
                }
            }
            Prim::Text { pos, text, size, anchor, angle, color } => {
                let text_ink = own(color, text_ink);
                d.graphic(true);
                draw_symbol_text(d, s, *pos, text, &TextStyle::plain(*size, *anchor, VAnchor::Middle), *angle, text_ink, &graphics);
                d.graphic(false);
            }
            Prim::Field { kind, pos, size, anchor, angle } => {
                // Nothing is counted for the many symbols without a setting of their own.
                let set = if s.user_defined.texts.is_empty() {
                    None
                } else {
                    let before = seen.iter().filter(|k| **k == field_name(*kind)).count();
                    seen.push(field_name(*kind));
                    s.user_defined.texts.get(&symbol_fields::key(*kind, before))
                };
                let name = match kind {
                    FieldKind::Tag | FieldKind::TagName | FieldKind::Product(_) => field_text(s, *kind, notation),
                    _ => String::new(),
                };
                let t = match kind {
                    FieldKind::Label if !labels => continue,
                    FieldKind::Label => &s.label,
                    FieldKind::FunctionText => &s.function_text,
                    FieldKind::Tag | FieldKind::TagName | FieldKind::Product(_) => &name,
                    FieldKind::Pin(index) => {
                        s.pins.get(*index).map_or("", String::as_str)
                    }
                };
                if !t.is_empty() {
                    with_field(d, &field_name(*kind), |d| {
                        if let Some(set) = set {
                            let (at, style) = symbol_fields::from_symbol(s, *kind, *pos, *size, *anchor, *angle, &graphics);
                            symbol_fields::draw(d, symbol_fields::user_defined(s, set, at, style), t, text_ink);
                        } else if *kind == FieldKind::FunctionText {
                            draw_symbol_text(d, s, *pos, t, &TextStyle::plain(*size, *anchor, VAnchor::Middle), *angle, text_ink, &graphics);
                        } else if let Some(angle) = angle {
                            let mut style = TextStyle::plain(*size, *anchor, VAnchor::Middle);
                            style.angle = (if s.mirror { 180. - angle } else { *angle }) - 90. * s.rot as f32;
                            d.styled_text(tf(*pos), t, &style, text_ink);
                        } else {
                            d.text(tf(*pos), t, *size, rotated_anchor(*anchor, s, *pos, &graphics), VAnchor::Middle, text_ink);
                        }
                    });
                }
            }
        }
    }
}

fn draw_property_block(d: &mut dyn Draw, block: &crate::symbols::PropertyBlock, s: &SymbolInst, ink: Ink, property: &dyn Fn(&str) -> String, refs: &[references::Reference], notation: Option<&crate::structure::notation::Notation>) {
    // Text, page and symbol of a cross reference, field.
    let mut lines: Vec<(String, Option<LinkTarget>, Option<String>)> = Vec::new();
    for row in &block.rows {
        if matches!(row, BlockRow::Property(key) if key == references::PROPERTY) {
            lines.extend(refs.iter().map(|r| (r.text.clone(), r.page.map(|page| (page, r.sym_id)), None)));
            continue;
        }
        let (value, field) = match row {
            BlockRow::Property(key) => (property(key), Some(key.clone())),
            BlockRow::Field(kind) => (field_text(s, *kind, notation), Some(field_name(*kind))),
            BlockRow::Text(text) => (text.clone(), None),
        };
        if !value.is_empty() { lines.extend(value.split('\n').map(|line| (line.trim_end_matches('\r').to_owned(), None, field.clone()))); }
    }
    let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
    let pen = if matches!(ink, Ink::Line | Ink::Frame) { block.color.map(Ink::Color).unwrap_or(text_ink) } else { ink };
    let style = TextStyle::plain(block.size, block.anchor, VAnchor::Middle);
    for (i, (line, target, field)) in lines.iter().enumerate() {
        let pos = block.row_pos(i, lines.len());
        d.field(field.as_deref());
        draw_symbol_text(d, s, pos, line, &style, Some(block.angle), pen, &R::nothing);
        d.field(None);
        if let Some((page, id)) = target {
            let actual = symbol_text_style(s, style, block.angle);
            let item = TextItem { pos:s.pos + pos.transform(s.rot, s.mirror), size:actual.size,
                align:actual.h, valign:actual.v, angle:actual.angle, ..Default::default() };
            let bounds = text::bounds(&item, line);
            d.link_symbol(*id);
            d.link(bounds.min, bounds.max, *page);
        }
    }
}

fn symbol_text_style(s: &SymbolInst, mut style: TextStyle, angle: f32) -> TextStyle {
    let direction = (if s.mirror { 180. - angle } else { angle }) - 90. * s.rot as f32;
    style.angle = (direction + 180.).rem_euclid(360.) - 180.;
    if style.angle > 90. || style.angle <= -90. {
        style.angle += if style.angle > 0. { -180. } else { 180. };
        style.h = match style.h { Anchor::Left => Anchor::Right, Anchor::Right => Anchor::Left, Anchor::Center => Anchor::Center };
    }
    style
}

#[allow(clippy::too_many_arguments)]
fn draw_symbol_text(d: &mut dyn Draw, s: &SymbolInst, pos: P, text: &str, plain: &TextStyle, angle: Option<f32>, ink: Ink, graphics: &dyn Fn() -> R) {
    let tf = |q: P| s.pos + q.transform(s.rot, s.mirror);
    if let Some(angle) = angle {
        let style = symbol_text_style(s, *plain, angle);
        let (sin, cos) = angle.to_radians().sin_cos();
        for (i, line) in text.lines().enumerate() {
            let offset = p(sin, cos) * (i as f32 * style.size * text::LINE);
            d.styled_text(tf(pos + offset), line, &style, ink);
        }
    } else {
        d.text(tf(pos), text, plain.size, rotated_anchor(plain.h, s, pos, graphics), VAnchor::Middle, ink);
    }
}

/// Text stays horizontal when a symbol is rotated, so left/right anchors follow the
/// side the text ends up on. A centred text above or below the graphics (`graphics`, the
/// symbol's own bounds) ends up beside them when the symbol is turned by 90°: it then
/// runs away from them instead of across them, like the name of a potential.
fn rotated_anchor(a: Anchor, s: &SymbolInst, pos: P, graphics: &dyn Fn() -> R) -> Anchor {
    if s.rot.is_multiple_of(2) {
        if a == Anchor::Center || (s.rot.is_multiple_of(4) && !s.mirror) {
            return a;
        }
    } else if a == Anchor::Center {
        let b = graphics();
        let dir = if pos.y < b.min.y && pos.x >= b.min.x && pos.x <= b.max.x {
            p(0.0, -1.0)
        } else if pos.y > b.max.y && pos.x >= b.min.x && pos.x <= b.max.x {
            p(0.0, 1.0)
        } else {
            return a;
        };
        return if dir.transform(s.rot, s.mirror).x > 0.0 { Anchor::Left } else { Anchor::Right };
    }
    let dir = if a == Anchor::Left { p(1.0, 0.0) } else { p(-1.0, 0.0) };
    let w = dir.transform(s.rot, s.mirror);
    if w.x > 0.5 {
        Anchor::Left
    } else if w.x < -0.5 {
        Anchor::Right
    } else {
        Anchor::Center
    }
}

fn find_symbol(prj: &Project, loc: &Loc) -> Option<SymbolRef> {
    prj.pages[loc.page].symbols.iter().find(|s| s.id == loc.sym_id).and_then(|s| prj.symbol(&s.sym))
}

fn find_inst<'a>(prj: &'a Project, loc: &Loc) -> Option<&'a SymbolInst> {
    prj.pages[loc.page].symbols.iter().find(|s| s.id == loc.sym_id)
}

/// Distance of a wire number from the ends of its wire (mm).
const END_CLEARANCE: f32 = 4.5;
/// A diagonal of a T-junction as the wires of a sheet left it: drawn by the wire that
/// bends into it (`None`), or to be drawn by the junction in the ink of the wire that
/// could not bend (too short, curved).
struct BranchInk {
    junction: usize,
    link: usize,
    ink: Option<Ink>,
}

/// Draws the wires of a sheet. A wire that leaves a directed T-junction towards a
/// target reached by its diagonal bends into that diagonal instead of starting at the
/// junction's point, so that the branch reads at a glance.
fn draw_sheet_wires(d: &mut dyn Draw, prj: &Project, (nets, open): (&netlist::Netlist, &netlist::Netlist), page: &Page, opts: &Opts, dots: &[P]) -> Vec<BranchInk> {
    let colors = if prj.wire_colors && !opts.plain_wires && page.kind == PageKind::Schematic {
        crate::potentials::wire_colors(prj, nets, open)
    } else {
        Default::default()
    };
    let palette = crate::potentials::Palette::of(prj);
    let style = &prj.wire_settings;
    let jumps = jumps::jumps(page, dots, style.jump, style.jump_wire);
    let branches = branches(prj, page);
    let mut bent = Vec::new();
    for w in &page.wires {
        d.item(Some(w.id));
        let ink = if opts.selected.contains(&w.id) {
            Ink::Selected
        } else if opts.highlight_wires.contains(&w.id) {
            Ink::Highlight
        } else {
            opts.wire_inks.get(&w.id).copied().unwrap_or(Ink::Wire)
        };
        let parts = colors.get(&w.id).map(|c| palette.parts(c)).unwrap_or_default();
        let solid = parts.first().filter(|_| ink == Ink::Wire).map_or(ink, |c| Ink::Color(*c));
        let mut strokes = split_at_branches(jumps::strokes(w, jumps.get(&w.id).map_or(&[][..], |v| v), style.jump), &branches);
        for s in &mut strokes {
            bend_into_branches(s, &branches, solid, &mut bent);
        }
        if w.bend.is_some() {
            for path in &strokes {
                d.poly(path, false, WIRE_W, solid, false);
                if let [_, second] = parts.as_slice() {
                    if ink == Ink::Wire { dashed_wire_path(d, path, Ink::Color(*second)); }
                }
            }
            continue;
        }
        for (a, b) in strokes.iter().flat_map(|s| s.windows(2)).map(|s| (s[0], s[1])) {
            match parts.as_slice() {
                // Black too: the canvas shows it in its line colour when it is dark.
                [c] if ink == Ink::Wire => d.line(a, b, WIRE_W, Ink::Color(*c), false),
                // Two-colour wires: the second colour dashed over the first.
                [c1, c2] if ink == Ink::Wire => {
                    d.line(a, b, WIRE_W, Ink::Color(*c1), false);
                    d.line(a, b, WIRE_W, Ink::Color(*c2), true);
                }
                _ => d.line(a, b, WIRE_W, ink, false),
            }
        }
    }
    bent
}

/// A diagonal of a directed T-junction that fits its wires: junction index, link
/// index, the junction's point, the arm of the target and the start of the diagonal.
struct Branch {
    junction: usize,
    link: usize,
    pos: P,
    arm: P,
    from: P,
}

/// The diagonals of a T-junction drawn with its arms: (link index, source arm, target
/// arm) of every link after the first. Only T-junctions shown as their symbol have
/// them; crossings and bridges keep their wires straight.
pub fn diagonals(j: &Junction) -> Vec<(usize, TeeDir, TeeDir)> {
    if j.kind != JunctionKind::Tee || j.dot {
        return Vec::new();
    }
    j.links().into_iter().enumerate().skip(1).map(|(i, (a, b))| (i, a, b)).collect()
}

/// The arms of a connection symbol as lines of length `reach` from its point, as the
/// wires are drawn: an arm that a diagonal reaches starts at the diagonal's end.
pub fn junction_arms(j: &Junction, reach: f32) -> Vec<(P, P)> {
    let bent: Vec<TeeDir> = diagonals(j).into_iter().map(|(_, _, b)| b).collect();
    j.arms()
        .into_iter()
        .map(|a| {
            let start = if bent.contains(&a) { JUNCTION_R.min(reach) } else { 0.0 };
            (j.pos + a.vector() * start, j.pos + a.vector() * reach)
        })
        .collect()
}

fn branches(prj: &Project, page: &Page) -> Vec<Branch> {
    let mut out = Vec::new();
    for (ji, j) in page.junctions.iter().enumerate() {
        if !netlist::junctions::fits(prj, page, j) {
            continue;
        }
        for (li, a, b) in diagonals(j) {
            out.push(Branch { junction: ji, link: li, pos: j.pos, arm: b.vector(), from: j.pos + a.vector() * JUNCTION_R });
        }
    }
    out
}

/// Breaks the strokes of a wire running through a branch's point along its arm there,
/// so that the part towards the target can bend into the diagonal.
fn split_at_branches(strokes: Vec<Vec<P>>, branches: &[Branch]) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    for s in strokes {
        let mut cur: Vec<P> = Vec::new();
        for &q in &s {
            if let Some(&prev) = cur.last() {
                let len = prev.dist(q);
                if len > 0.0 {
                    let dir = (q - prev) * (1.0 / len);
                    // Distances along the segment of the branch points strictly inside it.
                    let mut cuts: Vec<f32> = branches
                        .iter()
                        .filter(|b| (dir.x * b.arm.y - dir.y * b.arm.x).abs() < 0.01)
                        .map(|b| ((b.pos - prev).x * dir.x + (b.pos - prev).y * dir.y, b.pos))
                        .filter(|&(t, at)| t > 0.01 && t < len - 0.01 && at.dist(prev + dir * t) < 0.01)
                        .map(|(t, _)| t)
                        .collect();
                    cuts.sort_by(f32::total_cmp);
                    cuts.dedup_by(|a, b| (*a - *b).abs() < 0.01);
                    for t in cuts {
                        let at = prev + dir * t;
                        cur.push(at);
                        out.push(std::mem::take(&mut cur));
                        cur.push(at);
                    }
                }
            }
            cur.push(q);
        }
        out.push(cur);
    }
    out
}

/// Replaces the ends of a stroke that leave a branch's point along its arm by the
/// branch's diagonal, so that the branch leaves the through wire at an angle. Both ends
/// are decided from the stroke as it comes; a straight stroke bent at both ends gives
/// each half its length (two diagonals meet in its middle). An end that cannot bend
/// (too short, curved) leaves the diagonal to the junction, in the wire's `ink`.
fn bend_into_branches(s: &mut Vec<P>, branches: &[Branch], ink: Ink, out: &mut Vec<BranchInk>) {
    if s.len() < 2 {
        return;
    }
    // The branch an end leaves, and whether the stroke runs exactly along its arm.
    let leaves = |end: P, next: P| -> Option<(&Branch, f32, bool)> {
        let len = end.dist(next);
        if len <= 0.0 {
            return None;
        }
        let dir = (next - end) * (1.0 / len);
        let b = branches.iter().find(|b| b.pos.same(end) && dir.x * b.arm.x + dir.y * b.arm.y > 0.7)?;
        Some((b, len, (dir.x * b.arm.y - dir.y * b.arm.x).abs() < 0.01))
    };
    let n = s.len();
    let start = leaves(s[0], s[1]);
    let stop = leaves(s[n - 1], s[n - 2]);
    let both = n == 2 && start.is_some() && stop.is_some();
    let reach = |(_, len, straight): (&Branch, f32, bool)| -> Option<f32> {
        let (r, need) = if both { ((len / 2.0).min(JUNCTION_R), JUNCTION_R / 2.0) } else { (len.min(JUNCTION_R), JUNCTION_R) };
        (straight && r >= need - 0.001).then_some(r)
    };
    let mut bend = |end: Option<(&Branch, f32, bool)>| -> Option<(P, P)> {
        let e = end?;
        let b = e.0;
        match reach(e) {
            Some(r) => {
                out.push(BranchInk { junction: b.junction, link: b.link, ink: None });
                Some((b.from, b.pos + b.arm * r))
            }
            None => {
                out.push(BranchInk { junction: b.junction, link: b.link, ink: Some(ink) });
                None
            }
        }
    };
    if let Some((from, to)) = bend(stop) {
        s[n - 1] = to;
        s.push(from);
    }
    if let Some((from, to)) = bend(start) {
        s[0] = to;
        s.insert(0, from);
    }
    s.dedup_by(|a, b| a.same(*b));
}

/// Carry dash phase across every segment of one sheet wire (millimetres).
fn dashed_wire_path(d: &mut dyn Draw, points: &[P], ink: Ink) {
    let mut draw = true;
    let mut left: f32 = 1.5;
    let mut dash = Vec::new();
    for s in points.windows(2) {
        let length = s[0].dist(s[1]);
        let mut along = 0.0;
        while along < length {
            let step = left.min(length - along);
            if draw && dash.is_empty() { dash.push(s[0] + (s[1] - s[0]) * (along / length)); }
            along += step;
            if draw { dash.push(s[0] + (s[1] - s[0]) * (along / length)); }
            left -= step;
            if left <= 0.0001 {
                if draw { d.poly(&dash, false, WIRE_W, ink, false); dash.clear(); }
                draw = !draw;
                left = if draw { 1.5 } else { 1.0 };
            }
        }
    }
    if dash.len() > 1 { d.poly(&dash, false, WIRE_W, ink, false); }
}

/// Length of a wire taken by the cable tag and core beside the cable stroke (mm).
const CORE_LABEL: f32 = 4.0;

/// Place of a text beside a wire at fraction `t` of its length: left of vertical
/// wires, above horizontal ones (`below`: right of / below the wire).
fn wire_text_place(w: &Wire, t: f32, below: bool) -> (P, Anchor, VAnchor) {
    let q = w.point_at(t);
    if (w.b.x - w.a.x).abs() < (w.b.y - w.a.y).abs() {
        let (dx, anchor) = if below { (1.2, Anchor::Left) } else { (-0.8, Anchor::Right) };
        (p(q.x + dx, q.y), anchor, VAnchor::Middle)
    } else if below {
        (p(q.x, q.y + 2.8), Anchor::Center, VAnchor::Bottom)
    } else {
        (p(q.x, q.y - 0.6), Anchor::Center, VAnchor::Bottom)
    }
}

fn wire_text(d: &mut dyn Draw, w: &Wire, t: f32, text: &str, below: bool, ink: Ink) {
    let (q, anchor, v) = wire_text_place(w, t, below);
    d.text(q, text, SMALL_SIZE, anchor, v, ink);
}

/// A text of the cable core annotation of a wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreText {
    /// The core designation, right of / below the wire.
    Core,
    /// The cable tag (once per cable and page), left of / above the wire.
    Cable,
}

impl CoreText {
    /// Offset of the text placed by hand.
    pub fn offset(self, w: &Wire) -> Option<P> {
        match self {
            CoreText::Core => w.core_offset,
            CoreText::Cable => w.cable_offset,
        }
    }

    pub fn offset_mut(self, w: &mut Wire) -> &mut Option<P> {
        match self {
            CoreText::Core => &mut w.core_offset,
            CoreText::Cable => &mut w.cable_offset,
        }
    }
}

/// Cabled wires of a page in drawing order, each with whether it shows the cable tag
/// (the first wire of its cable).
fn cabled_wires(page: &Page) -> Vec<(&Wire, bool)> {
    let mut cabled: Vec<&Wire> = page.wires.iter().filter(|w| !w.cable.is_empty() && !w.hide_labels).collect();
    cabled.sort_by(|a, b| a.a.x.min(a.b.x).total_cmp(&b.a.x.min(b.b.x)).then(a.a.y.total_cmp(&b.a.y)));
    let mut tagged: Vec<&str> = Vec::new();
    cabled
        .into_iter()
        .map(|w| {
            let first = !tagged.contains(&w.cable.as_str());
            if first {
                tagged.push(&w.cable);
            }
            (w, first)
        })
        .collect()
}

/// Wire numbers (once per connection, or per wire when numbered per wire, and page,
/// on its longest wire) and cable cores (a stroke across the wire, the core and once
/// per page the cable tag).
fn draw_wire_labels(d: &mut dyn Draw, prj: &Project, (nets, open): (&netlist::Netlist, &netlist::Netlist), page_i: usize, labels: &[CoreLabel], export: bool) {
    let page = &prj.pages[page_i];
    wire_labels::draw(d, prj, (nets, open), page_i, export);
    let on_page: Vec<_> = open.nets.iter().filter(|n| n.wires.iter().any(|w| w.0 == page_i)).collect();
    let points = crate::conndef::Index::new(prj, on_page.iter().flat_map(|n| n.wires.iter().map(|w| w.0)));
    for net in on_page.into_iter().flat_map(|n| wirenum::units_of(prj, n)) {
        let Some(w) = wirenum::label_wire(page, page_i, &net) else { continue };
        d.item(Some(w.id));
        let number = wirenum::number_in(prj, &points, &net);
        if !number.is_empty() {
            // The number goes into the middle of the longer part of the wire beside
            // the cable stroke, clear of the ends with the connection point
            // designations.
            let len = (w.b.x - w.a.x).hypot(w.b.y - w.a.y);
            let core = crate::cabledef::core_position(page, w);
            let (from, to) = if w.cable.is_empty() {
                (END_CLEARANCE, len - END_CLEARANCE)
            } else if core <= 0.5 {
                (core * len + CORE_LABEL, len - END_CLEARANCE)
            } else {
                (END_CLEARANCE, core * len - CORE_LABEL)
            };
            let t = if to > from && len > 0.0 {
                (from + to) / 2.0 / len
            } else if w.cable.is_empty() {
                0.5
            } else if core <= 0.5 {
                (core + 1.0) / 2.0 + 0.07
            } else {
                core / 2.0 - 0.07
            };
            wire_text(d, w, t.clamp(0.0, 1.0), &number, false, Ink::Text);
        }
    }
    for (w, _) in cabled_wires(page) {
        d.item(Some(w.id));
        let t = crate::cabledef::core_position(page, w);
        let q = w.point_at(t);
        d.line(q + p(-1.0, 0.8), q + p(1.0, -0.8), SYMBOL_W, Ink::Line, false);
    }
    for label in labels {
        d.item(Some(label.wire));
        d.text(label.pos, &label.text, SMALL_SIZE, label.anchor, label.v, Ink::CrossRef);
    }
}

fn draw_placed_references(d: &mut dyn Draw, prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst, pp: &PlacedProp) {
    for (i, r) in references::shown(prj, idx, page_i, def, s).iter().enumerate() {
        let shown = if pp.name && i == 0 { format!("{}: {}", tr("Cross references"), r.text) } else { r.text.clone() };
        let q = s.pos + pp.offset + p(0., i as f32 * pp.size * 1.35);
        d.text(q, &shown, pp.size, pp.anchor, VAnchor::Middle, Ink::CrossRef);
        if let Some(page) = r.page {
            d.link_symbol(r.sym_id);
            link_text(d, q, &shown, pp.size, pp.anchor, page);
        }
    }
}

/// Device tag, function text, connection point designations and cross references (`xrefs`).
#[allow(clippy::too_many_arguments)]
pub fn draw_annotations(d: &mut dyn Draw, prj: &Project, idx: &Index, page_i: usize, export: bool, xrefs: bool, def: &SymbolDef, s: &SymbolInst, ink: Ink) {
    let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
    // Connection point designations
    for l in pin_labels::pin_label_places(prj, idx, page_i, def, s) {
        with_field(d, &format!("PIN_{}", l.pin + 1), |d| arranged_text(d, prj, export, s.pin_text.as_ref(), l.pos, &l.text, SMALL_SIZE, l.anchor, l.v, text_ink));
    }

    // Cross reference of an interruption point, beside it
    if xrefs && def.func == Func::Interruption {
        interruption::draw_xref(d, prj, idx, page_i, def, s);
    }

    // Tag block with the cross references
    if let (true, Some(t)) = (def.show_tag, &s.tag_text) {
        let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
        let lines: Vec<TagLine> = lines.into_iter().filter(|l| xrefs || !l.reference).collect();
        let (placed, _) = styled_tag_block(def, s, lines, side, t);
        for (q, l, style) in placed {
            let ink = match (l.reference, l.text.as_str()) {
                (false, _) => text_ink,
                (true, "?") => Ink::Error,
                (true, _) => Ink::CrossRef,
            };
            d.field(l.field);
            d.styled_text(q, &l.text, &style, ink);
            d.field(None);
            if let (Some((page, id)), 0.0) = (l.target, style.angle) {
                d.link_symbol(id);
                link_text(d, q, &l.text, l.size, style.h, page);
            }
        }
    } else if def.show_tag {
        let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
        let (x, mut y, anchor) = tag_block_origin(def, s, &lines.iter().map(|l| l.size).collect::<Vec<_>>(), side);
        for l in lines.iter().filter(|l| xrefs || !l.reference) {
            let q = p(x, y + l.size * 0.675);
            let ink = match (l.reference, l.text.as_str()) {
                (false, _) => text_ink,
                (true, "?") => Ink::Error,
                (true, _) => Ink::CrossRef,
            };
            d.field(l.field);
            d.text(q, &l.text, l.size, anchor, VAnchor::Middle, ink);
            d.field(None);
            if let Some((page, id)) = l.target {
                d.link_symbol(id);
                link_text(d, q, &l.text, l.size, anchor, page);
            }
            y += l.size * 1.35;
        }
    }

    let placed = crate::props::layout::layout(prj, page_i, s, Some(def));
    for (pp, pl) in s.props.iter().zip(&placed) {
        match pl {
            None if xrefs => draw_placed_references(d, prj, idx, page_i, def, s, pp),
            None => {}
            Some(pl) => with_field(d, &pp.key, |d| draw_placed_prop(d, prj, export, def, s, pp, pl, text_ink)),
        }
    }

    // Contact image (mirror) of coils and other main functions
    if let Some(image) = contact_image(prj, idx, page_i, def, s).filter(|_| xrefs) {
        draw_contact_image(d, prj, export, s.contact_text.as_ref(), &image, text_ink);
    }
}

/// Where the designation of connection point `i` is written: placed by hand
/// ([`SymbolInst::pin_label`], the first point), else beside the point, away from
/// the middle of the symbol.
pub fn pin_label_at(def: &SymbolDef, s: &SymbolInst, i: usize) -> (P, Anchor, VAnchor) {
    if let (0, Some(l)) = (i, s.pin_label) {
        return (s.pos + l.offset, l.anchor, VAnchor::Middle);
    }
    let q = def.pin_world(i, s.pos, s.rot, s.mirror);
    let dlt = q - s.bounds(def).center();
    if dlt.y.abs() >= dlt.x.abs() {
        (p(q.x - 0.6, q.y - dlt.y.signum() * 1.1), Anchor::Right, VAnchor::Middle)
    } else {
        (p(q.x - dlt.x.signum() * 1.1, q.y - 0.5), Anchor::Center, VAnchor::Bottom)
    }
}

/// Area of the designation of the first connection point (to pick and drag it).
pub fn pin_label_bounds(def: &SymbolDef, s: &SymbolInst) -> Option<R> {
    let label = s.pins.first().filter(|l| !l.is_empty() && def.show_pin_labels && !def.pins.is_empty())?;
    let (q, h, v) = pin_label_at(def, s, 0);
    let (w, ht) = (text::est_width(label, SMALL_SIZE), SMALL_SIZE * crate::text_height::EM);
    let x0 = match h {
        Anchor::Left => q.x,
        Anchor::Center => q.x - w / 2.0,
        Anchor::Right => q.x - w,
    };
    let y0 = match v {
        VAnchor::Top => q.y,
        VAnchor::Middle => q.y - ht / 2.0,
        VAnchor::Bottom => q.y - ht,
    };
    Some(R::from_points(p(x0, y0), p(x0 + w, y0 + ht)))
}

/// The tag of a symbol is not written: a terminal or plug pin continuing its strip or
/// plug, a device connection point on the box of its device (the box shows it).
pub fn hides_tag(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> bool {
    continues_strip(prj, page_i, def, s) || (def.func == Func::Connection && crate::device_boxes::on_own_box(prj, &prj.pages[page_i], s))
}

/// A terminal or plug pin right beside the one before it of the same strip or plug
/// (same row, at most 20 mm apart): the tag is shown once, at the first of the row, or
/// it would run into the terminal and pin numbers.
pub fn continues_strip(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> bool {
    def.func.is_feedthrough()
        && s.tag_offset.is_none()
        && s.rot.is_multiple_of(2)
        && prj.pages[page_i].symbols.iter().any(|o| {
            let dx = s.pos.x - o.pos.x;
            o.id != s.id && o.tag == s.tag && (o.pos.y - s.pos.y).abs() < 0.1 && dx > 0.0 && dx <= 20.0 && o.rot == s.rot && prj.symbol(&o.sym).is_some_and(|d| o.func(&d).is_feedthrough())
        })
}

/// Side of its symbol a tag block is placed on automatically.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TagSide {
    Left,
    Right,
    Above,
    Below,
}

impl TagSide {
    /// Sides tried in turn: the usual one (left of vertical symbols, above horizontal
    /// ones), the opposite one, then the other two.
    fn order(s: &SymbolInst) -> [TagSide; 4] {
        use TagSide::*;
        if s.rot.is_multiple_of(2) { [Left, Right, Above, Below] } else { [Above, Below, Left, Right] }
    }
}

/// Where the tag block starts: x and top y of the first line and the text anchor
/// (on side `side` of the symbol, or where it was placed).
fn tag_block_origin(def: &SymbolDef, s: &SymbolInst, sizes: &[f32], side: TagSide) -> (f32, f32, Anchor) {
    let bounds = s.bounds(def);
    let total: f32 = sizes.iter().map(|z| z * 1.35).sum();
    match (s.tag_offset, side) {
        (Some(o), _) => (s.pos.x + o.x, s.pos.y + o.y, Anchor::Left),
        // Inside the top left corner of a device box, clear of the points on its outline.
        (None, _) if crate::device_boxes::is_box(s) => (bounds.min.x + 1.5, bounds.min.y + 1.5, Anchor::Left),
        (None, TagSide::Left) => (bounds.min.x - 1.2, bounds.center().y - total / 2.0, Anchor::Right),
        (None, TagSide::Right) => (bounds.max.x + 1.2, bounds.center().y - total / 2.0, Anchor::Left),
        (None, TagSide::Above) => (bounds.center().x, bounds.min.y - 1.0 - total, Anchor::Center),
        (None, TagSide::Below) => (bounds.center().x, bounds.max.y + 1.0, Anchor::Center),
    }
}

/// A line of a tag block: the tag, a line of the function text or a cross reference
/// (with the page it links to).
struct TagLine {
    text: String,
    size: f32,
    reference: bool,
    /// Page and symbol a cross reference leads to.
    target: Option<LinkTarget>,
    /// Field of the symbol the line shows (see [`Draw::field`]).
    field: Option<&'static str>,
}

impl TagLine {
    fn text(text: String, size: f32, field: &'static str) -> TagLine {
        TagLine { text, size, reference: false, target: None, field: Some(field) }
    }
}

/// Estimated area of tag block lines starting at `x`, `y`.
fn lines_box(x: f32, y: f32, anchor: Anchor, lines: &[TagLine]) -> R {
    let w = lines.iter().map(|l| text_width(&l.text, l.size)).fold(0.0, f32::max);
    let h: f32 = lines.iter().map(|l| l.size * 1.35).sum();
    let x0 = match anchor {
        Anchor::Left => x,
        Anchor::Center => x - w / 2.0,
        Anchor::Right => x - w,
    };
    R::from_points(p(x0, y), p(x0 + w, y + h))
}

/// The other symbols near `s` on its page with their definitions and areas.
fn neighbours<'a>(prj: &'a Project, page_i: usize, s: &SymbolInst) -> Vec<(&'a SymbolInst, crate::symbols::SymbolRef, R)> {
    let symbols = prj.symbol_table();
    prj.pages[page_i]
        .symbols
        .iter()
        .filter(|o| o.id != s.id && (o.pos.x - s.pos.x).abs() < 60.0 && (o.pos.y - s.pos.y).abs() < 60.0)
        .filter_map(|o| {
            let d = symbols.get(&o.sym)?;
            let r = o.bounds(&d);
            Some((o, d, r))
        })
        .collect()
}

/// Areas of the device tag written by the fields of the symbol (outside its bounds,
/// like the card tag of a PLC point), which its tag block keeps clear of.
fn tag_field_boxes(def: &SymbolDef, s: &SymbolInst) -> Vec<R> {
    if s.tag.is_empty() {
        return Vec::new();
    }
    def.prims
        .iter()
        .filter_map(|prim| match prim {
            Prim::Field { kind: FieldKind::Tag, pos, size, anchor, angle: None } if !s.user_defined.texts.contains_key("TAG") => {
                Some(pin_labels::text_box(s.pos + pos.transform(s.rot, s.mirror), &s.tag, *size, rotated_anchor(*anchor, s, *pos, &|| def.bounds), VAnchor::Middle))
            }
            _ => None,
        })
        .collect()
}

/// Lines of the tag block (tag, function text and cross references) and the side of
/// the symbol it goes on.
///
/// The tag of a function right beside one before it of the same device (same row
/// and turn) is left out where it would run into that function, so that it is shown
/// once at the first of them, like the strip tag of a row of terminals; so are the
/// cross references that function shows too. A block that runs into another symbol
/// or a tag field of its own on its usual side goes on the first other side that is
/// clear of them and of wires, else it stays. Blocks placed by hand stay where they
/// are.
fn tag_block_layout(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> (Vec<TagLine>, TagSide) {
    let mut lines: Vec<TagLine> = if def.has_function_text_field() { Vec::new() } else { prj.function_of(s).function_text.lines().map(|l| TagLine::text(l.to_string(), 2.0, "FUNCTION_TEXT")).collect() };
    lines.extend(references::in_tag_block(prj, idx, page_i, def, s).into_iter().map(|r| TagLine { text: r.text, size: 2.0, reference: true, target: r.page.map(|page| (page, r.sym_id)), field: None }));
    let tag = (!s.tag.is_empty() && !hides_tag(prj, page_i, def, s) && !def.has_tag_field()).then(|| TagLine::text(prj.structures.notation.show(&structure::relative_at(&prj.pages[page_i], s.pos, &s.tag)), TAG_SIZE, "TAG"));
    let usual = TagSide::order(s)[0];
    if s.tag_offset.is_some() {
        lines.splice(0..0, tag);
        return (lines, usual);
    }
    let near = neighbours(prj, page_i, s);
    let place = |lines: &[TagLine], side: TagSide| {
        let (x, y, anchor) = tag_block_origin(def, s, &lines.iter().map(|l| l.size).collect::<Vec<_>>(), side);
        lines_box(x, y, anchor, lines)
    };
    if let Some(tag) = tag {
        lines.insert(0, tag);
        let r = place(&lines, usual);
        let is_terminal = |d: &SymbolDef| matches!(d.func, Func::Terminal);
        let before = (s.rot.is_multiple_of(2) && !is_terminal(def))
            .then(|| near.iter().find(|(o, od, ob)| o.tag == s.tag && o.rot == s.rot && (o.pos.y - s.pos.y).abs() < 0.1 && o.pos.x < s.pos.x && od.show_tag && !is_terminal(od) && r.overlaps(ob)))
            .flatten();
        if let Some((o, od, _)) = before {
            lines.remove(0);
            // The cross references that function shows too; another kind of function
            // (a main contact beside an auxiliary one) keeps its own, so does one set
            // to show them always.
            if references::display(prj, s) != references::Display::Always {
                let shown = references::in_tag_block(prj, idx, page_i, od, o);
                // Two placements may stand in the same column: only the same one is shown already.
                let own = |l: &TagLine| l.target.filter(|&(page, id)| references::joins_placement(prj, s, page, id));
                lines.retain(|l| !l.reference || !shown.iter().any(|r| r.text == l.text && own(l).is_none_or(|(_, id)| id == r.sym_id)));
            }
        }
    }
    let fields = tag_field_boxes(def, s);
    let hits_symbol = |r: &R| near.iter().any(|(_, _, ob)| r.overlaps(ob)) || fields.iter().any(|f| r.overlaps(f));
    if lines.is_empty() || !hits_symbol(&place(&lines, usual)) {
        return (lines, usual);
    }
    let wires = &prj.pages[page_i].wires;
    let side = TagSide::order(s)[1..]
        .iter()
        .copied()
        .find(|side| {
            let r = place(&lines, *side);
            !hits_symbol(&r) && !wires.iter().any(|w| w.sheet_segments().any(|(a,b)| r.crosses(a,b)))
        })
        .unwrap_or(usual);
    (lines, side)
}

/// The lines of a tag block in the look set by hand (`t`): every line with its place and
/// style, wrapped at the box width, turned about the point its lines are aligned at on its top
/// edge; and the corners of the block (top left, top right, bottom right, bottom left as it
/// reads).
fn styled_tag_block(def: &SymbolDef, s: &SymbolInst, lines: Vec<TagLine>, side: TagSide, t: &TagText) -> (Vec<(P, TagLine, TextStyle)>, [P; 4]) {
    let scale = if t.size > 0.0 { t.size / TAG_SIZE } else { 1.0 };
    let factor = t.text.factor();
    let mut out: Vec<TagLine> = Vec::new();
    for l in lines {
        let size = l.size * scale;
        let pieces = if t.width > 0.0 { crate::props::layout::wrap(&l.text, size, factor, t.width, true) } else { vec![l.text.clone()] };
        for piece in pieces {
            out.push(TagLine { text: piece, size, reference: l.reference, target: l.target, field: l.field });
        }
    }
    let sizes: Vec<f32> = out.iter().map(|l| l.size).collect();
    let (x, top, side_anchor) = tag_block_origin(def, s, &sizes, side);
    // At least as wide as its widest line: a word longer than the box width stays whole.
    let widest = out.iter().map(|l| text::drawn_width(&l.text, l.size, t.text.bold) * factor).fold(0.0, f32::max);
    let w = t.width.max(widest);
    let h: f32 = sizes.iter().map(|z| z * 1.35).sum();
    // The lines are aligned at the point the block starts from, as other texts at their anchor.
    let anchor = t.anchor.unwrap_or(side_anchor);
    let xa = match anchor {
        Anchor::Left => 0.0,
        Anchor::Center => w / 2.0,
        Anchor::Right => w,
    };
    let o = p(x, top);
    let at = |q: P| o + text::rotate(q - p(xa, 0.0), t.angle);
    let mut y = 0.0;
    let mut placed = Vec::new();
    for l in out {
        let q = at(p(xa, y + l.size * 0.675));
        y += l.size * 1.35;
        let style = TextStyle {
            size: l.size,
            h: anchor,
            v: VAnchor::Middle,
            angle: t.angle,
            bold: t.text.bold,
            italic: t.text.italic,
            underline: t.text.underline,
            width: factor,
            font: t.text.font,
        };
        placed.push((q, l, style));
    }
    // Slanted letters lean out to the right by about a fifth of their height.
    let lean = if t.text.italic { sizes.iter().fold(0.0, |m: f32, z| m.max(*z)) * 0.25 } else { 0.0 };
    (placed, [at(p(0.0, 0.0)), at(p(w + lean, 0.0)), at(p(w + lean, h)), at(p(0.0, h))])
}

/// The alignment of the lines of a tag block not set by hand: left where the block was placed
/// by hand or stands in a device box, else by the usual side of the symbol (right-aligned left
/// of an upright symbol, centred above a turned one).
pub fn usual_tag_anchor(s: &SymbolInst) -> Anchor {
    if s.tag_offset.is_some() || crate::device_boxes::is_box(s) {
        Anchor::Left
    } else if s.rot.is_multiple_of(2) {
        Anchor::Right
    } else {
        Anchor::Center
    }
}

/// Corners of the tag block of a placed symbol (top left, top right, bottom right, bottom
/// left as it reads), turned with it: what the text mode frames.
pub fn tag_block_corners(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Option<[P; 4]> {
    let r = tag_block_bounds(prj, idx, page_i, def, s)?;
    match &s.tag_text {
        Some(t) => {
            let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
            Some(styled_tag_block(def, s, lines, side, t).1)
        }
        None => {
            // The box of the block, grown to the letters as the exports draw them.
            let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
            let (x, mut y, anchor) = tag_block_origin(def, s, &lines.iter().map(|l| l.size).collect::<Vec<_>>(), side);
            let mut b = r;
            for l in &lines {
                let style = TextStyle::plain(l.size, anchor, VAnchor::Middle);
                readability::text_corners(p(x, y + l.size * 0.675), &l.text, &style).into_iter().for_each(|q| b.extend(q));
                y += l.size * 1.35;
            }
            Some([b.min, p(b.max.x, b.min.y), b.max, p(b.min.x, b.max.y)])
        }
    }
}

/// The baseline of the first line of the tag block of a placed symbol
/// ([`readability::baseline_of`]).
pub fn tag_block_baseline(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> (P, f32) {
    let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
    let sizes: Vec<f32> = lines.iter().map(|l| l.size).collect();
    if let Some(t) = &s.tag_text {
        if let Some((q, _, style)) = styled_tag_block(def, s, lines, side, t).0.first() {
            return readability::baseline_of(*q, style);
        }
    }
    let (x, y, anchor) = tag_block_origin(def, s, &sizes, side);
    let size = sizes.first().copied().unwrap_or(TAG_SIZE);
    readability::baseline_of(p(x, y + size * 0.675), &TextStyle::plain(size, anchor, VAnchor::Middle))
}

/// The baseline of the first text of the contact image `image` of `s`.
pub fn contact_image_baseline(prj: &Project, s: &SymbolInst, image: &ContactImage) -> Option<(P, f32)> {
    readability::first_baseline(|d| draw_contact_image(d, prj, false, s.contact_text.as_ref(), image, Ink::Text))
}

/// Approximate area of the tag block (tag, function text and cross references) of a
/// placed symbol, used to pick and drag it.
pub fn tag_block_bounds(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Option<R> {
    if !def.show_tag || (s.tag.is_empty() && (prj.function_of(s).function_text.is_empty() || def.has_function_text_field())) {
        return None;
    }
    let (lines, side) = tag_block_layout(prj, idx, page_i, def, s);
    // Nothing to show and no hidden tag a drag could bring back.
    if lines.is_empty() && (s.tag.is_empty() || def.has_tag_field()) {
        return None;
    }
    if let Some(t) = &s.tag_text {
        let (_, corners) = styled_tag_block(def, s, lines, side, t);
        let mut r = R::nothing();
        for q in corners {
            r.extend(q);
        }
        return Some(r);
    }
    let (x, y, anchor) = tag_block_origin(def, s, &lines.iter().map(|l| l.size).collect::<Vec<_>>(), side);
    Some(lines_box(x, y, anchor, &lines))
}

/// Area of every placed property text of a symbol, in the order of [`SymbolInst::props`]
/// (laid out once). The cross reference property, which draws its own lines, gets a box
/// of at least three letters.
pub fn props_bounds(prj: &Project, page_i: usize, s: &SymbolInst, def: Option<&SymbolDef>) -> Vec<R> {
    let placed = crate::props::layout::layout(prj, page_i, s, def);
    s.props
        .iter()
        .zip(placed)
        .map(|(pp, pl)| match pl {
            Some(pl) => pl.bounds,
            None => {
                let w = 3.0 * pp.size * text::LETTER;
                let q = s.pos + pp.offset;
                let x0 = match pp.anchor {
                    Anchor::Left => q.x,
                    Anchor::Center => q.x - w / 2.0,
                    Anchor::Right => q.x - w,
                };
                R::from_points(p(x0, q.y - pp.size * 0.7), p(x0 + w, q.y + pp.size * 0.7))
            }
        })
        .collect()
}

/// Area of a placed property text.
pub fn prop_bounds(prj: &Project, page_i: usize, s: &SymbolInst, pp: &PlacedProp) -> R {
    let symbols = prj.symbol_table();
    let def = symbols.get(&s.sym);
    let bounds = |s: &SymbolInst, i: usize| props_bounds(prj, page_i, s, def.as_deref()).into_iter().nth(i);
    match s.props.iter().position(|q| std::ptr::eq(q, pp)) {
        Some(i) => bounds(s, i),
        None => bounds(&SymbolInst { props: vec![pp.clone()], ..s.clone() }, 0),
    }
    .unwrap_or_else(|| R::from_points(s.pos + pp.offset, s.pos + pp.offset))
}

/// A placed property text: its box, leader line and lines in its own font, colour and layer.
#[allow(clippy::too_many_arguments)]
fn draw_placed_prop(d: &mut dyn Draw, prj: &Project, export: bool, def: &SymbolDef, s: &SymbolInst, pp: &PlacedProp, pl: &crate::props::layout::Placed, ink: Ink) {
    if !pl.visible || !graphics::shown(prj, &pp.text.layer, export) {
        return;
    }
    let layer = Some(pp.text.layer.as_str()).filter(|l| !l.is_empty());
    d.layer(layer);
    let own = if ink == Ink::Text { pp.text.color.or_else(|| layer.and_then(|l| graphics::color(prj, l))) } else { None };
    let ink = own.map_or(ink, Ink::Color);
    if pp.text_box.fill {
        d.poly(&pl.corners, true, 0.0, Ink::Paper, true);
    }
    if pp.text_box.frame {
        d.poly(&pl.corners, true, SYMBOL_W, Ink::Line, false);
    }
    if pp.text_box.leader {
        if let Some((a, b)) = crate::props::layout::leader(s.bounds(def), pl) {
            d.line(a, b, SYMBOL_W * 0.5, Ink::Line, false);
        }
    }
    for (q, line) in &pl.lines {
        d.styled_text(*q, line, &pl.style, ink);
    }
    d.layer(None);
}

/// How the connection point designations of `s` are drawn (as [`arranged_text`] does).
pub fn pin_text_style(s: &SymbolInst, h: Anchor, v: VAnchor) -> TextStyle {
    match &s.pin_text {
        None => TextStyle::plain(SMALL_SIZE, h, v),
        Some(at) => TextStyle {
            size: at.height(SMALL_SIZE),
            h,
            v,
            angle: at.angle,
            bold: at.text.bold,
            italic: at.text.italic,
            underline: at.text.underline,
            width: at.text.factor(),
            font: at.text.font,
        },
    }
}

/// A text of a symbol drawn in the settings of its arrangement entry (font, width
/// factor, style, colour, layer, angle, height); without an entry as it always was.
#[allow(clippy::too_many_arguments)]
fn arranged_text(d: &mut dyn Draw, prj: &Project, export: bool, at: Option<&ArrangedText>, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
    let Some(at) = at else { return d.text(pos, text, size, h, v, ink) };
    if at.text.hidden || !graphics::shown(prj, &at.text.layer, export) {
        return;
    }
    let layer = Some(at.text.layer.as_str()).filter(|l| !l.is_empty());
    d.layer(layer);
    let own = if ink == Ink::Text { at.text.color.or_else(|| layer.and_then(|l| graphics::color(prj, l))) } else { None };
    let style = crate::text::TextStyle {
        size: at.height(size),
        h,
        v,
        angle: at.angle,
        bold: at.text.bold,
        italic: at.text.italic,
        underline: at.text.underline,
        width: at.text.factor(),
        font: at.text.font,
    };
    d.styled_text(pos, text, &style, own.map_or(ink, Ink::Color));
    d.layer(None);
}

/// A row of a contact image: kind, connection designations left and right of the
/// contact, cross reference and its page (None = reserve contact).
pub struct ContactRow {
    pub kind: ContactKind,
    /// The symbol drawn instead of a contact: the key of that of a function that is none.
    pub symbol: Option<String>,
    pub left: String,
    pub right: String,
    /// Its cross reference: text, page and symbol.
    pub reference: Option<(String, usize, u64)>,
}

/// Rows of a contact image are this far apart.
pub const CONTACT_ROW: f32 = 3.0;

/// The contact image of a coil or another main function: its rows and the middle of the
/// contact of its first row (a mirror) or the point where its lines cross (a cross).
pub struct ContactImage {
    pub origin: P,
    pub rows: Vec<ContactRow>,
    pub form: ContactImageForm,
}

impl ContactImage {
    /// Middle of the contact of row `i`.
    pub fn row_at(&self, i: usize) -> P {
        self.origin + p(0.0, i as f32 * CONTACT_ROW)
    }

    /// Where the cross reference of a row begins.
    fn reference_x(&self, row: &ContactRow) -> f32 {
        let cx = self.origin.x;
        (cx + 4.2 + row_text_width(&row.right)).max(cx + 7.5)
    }

    /// Area of the contact image (to pick and drag it).
    pub fn bounds(&self) -> R {
        if self.form == ContactImageForm::Cross {
            return contact_cross::Cross::of(&self.rows, SMALL_SIZE).bounds(self.origin);
        }
        let mut r = R::nothing();
        for (i, row) in self.rows.iter().enumerate() {
            let q = self.row_at(i);
            let reference = row.reference.as_ref().map_or("reserve", |(t, ..)| t.as_str());
            r.extend(p(q.x - 3.6 - row_text_width(&row.left), q.y - CONTACT_ROW / 2.0));
            r.extend(p(self.reference_x(row) + row_text_width(reference), q.y + CONTACT_ROW / 2.0));
        }
        r
    }
}

fn row_text_width(t: &str) -> f32 {
    t.chars().count() as f32 * SMALL_SIZE * 0.6
}

/// Does the symbol draw a contact image: coils and overload relays (symbols with a
/// contact image) and, if the project says so, every other main function of a device.
pub fn shows_contact_image(prj: &Project, def: &SymbolDef, s: &SymbolInst) -> bool {
    match s.func(def) {
        Func::Main { mirror } => {
            !prj.xref.hide_contact_image && s.box_role.is_device() && (mirror || prj.xref.contact_image_devices) && references::display(prj, s) != references::Display::Never
        }
        _ => false,
    }
}

/// The contact image of a symbol, None if it draws none or its device has no contacts.
pub fn contact_image(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst) -> Option<ContactImage> {
    if !shows_contact_image(prj, def, s) {
        return None;
    }
    let dev = idx.devices.get(&s.tag)?;
    // A main function without a contact image of its own lists only its contacts.
    let contacts_only = !matches!(def.func, Func::Main { mirror: true });
    let rows = contact_rows(prj, page_i, &s.tag, &references::main_auxs(prj, &s.tag, dev), contacts_only);
    if rows.is_empty() {
        return None;
    }
    let form = prj.xref.contact_image_form;
    let origin = match s.contact_image_offset {
        Some(o) => s.pos + o,
        None if form == ContactImageForm::Cross => contact_cross::origin(prj, page_i, def, s, &rows),
        None => contact_image_origin(prj, page_i, def, s, &rows),
    };
    Some(ContactImage { origin, rows, form })
}

/// Where the first row of the contact image of a symbol is drawn when it is not placed
/// by hand. Right of the connection points of an upright symbol, so that neither the
/// contacts nor the widest left designation ("1 3 5") overlap its wires or the
/// conductors of the other poles; below a turned one, clear of its wires and connection
/// point designations on both sides.
pub fn contact_image_origin(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst, rows: &[ContactRow]) -> P {
    let bounds = s.bounds(def);
    let x = if s.rot.is_multiple_of(2) {
        let right = pins_right(def, s);
        let widest_left = rows.iter().map(|r| row_text_width(&r.left)).fold(0.0, f32::max);
        right + 7.5_f32.max(3.6 + widest_left + 0.6)
    } else {
        bounds.center().x
    };
    match s.contact_image_place.unwrap_or(prj.xref.contact_image_place) {
        ContactImagePlace::Symbol => p(x, bounds.max.y + 3.0),
        ContactImagePlace::PageBottom => {
            let bottom = crate::frame::of_page(prj, page_i).area().max.y;
            p(x, bottom - 2.5 - rows.len().saturating_sub(1) as f32 * CONTACT_ROW)
        }
    }
}

/// The rightmost connection point of a symbol, at least the middle of its bounds.
fn pins_right(def: &SymbolDef, s: &SymbolInst) -> f32 {
    (0..def.pins.len()).map(|i| def.pin_world(i, s.pos, s.rot, s.mirror).x).fold(s.bounds(def).center().x, f32::max)
}

/// The rows of the contact image of device `tag`: its placed contacts and other auxiliary
/// functions (`auxs`), these with their own symbol, then the unused contacts of its parts
/// as reserve.
fn contact_rows(prj: &Project, page_i: usize, tag: &str, auxs: &[Loc], contacts_only: bool) -> Vec<ContactRow> {
    let mut rows = Vec::new();
    for loc in auxs {
        let (Some(def), Some(inst)) = (find_symbol(prj, loc), find_inst(prj, loc)) else { continue };
        let reference = Some((loc.reference_from(prj, page_i), loc.page, loc.sym_id));
        match def.contact_kind() {
            Some(kind) => rows.push(contact_row(kind, &inst.pins, reference)),
            None if contacts_only || !references::in_contact_image(prj, &def, inst) => {}
            None => rows.push(ContactRow { symbol: Some(inst.sym.clone()), ..contact_row(ContactKind::No, &inst.pins, reference) }),
        }
    }
    // Unused contacts of the assigned parts (function templates) are shown as reserve.
    for f in parts::reserve_functions(prj, None, tag) {
        let kind = match f.kind {
            FnKind::No => ContactKind::No,
            FnKind::Nc => ContactKind::Nc,
            FnKind::Changeover => ContactKind::Changeover,
            FnKind::NoOnDelay => ContactKind::NoOnDelay,
            FnKind::NcOnDelay => ContactKind::NcOnDelay,
            FnKind::NoOffDelay => ContactKind::NoOffDelay,
            FnKind::NcOffDelay => ContactKind::NcOffDelay,
            FnKind::MainContacts3 | FnKind::MainContacts4 | FnKind::MainContact => ContactKind::MainNo,
            _ => continue,
        };
        rows.push(contact_row(kind, &f.pin_list(), None));
    }
    rows
}

fn contact_row(kind: ContactKind, pins: &[String], reference: Option<(String, usize, u64)>) -> ContactRow {
    let (left, right) = if kind == ContactKind::MainNo && pins.len() > 3 {
        // 3-pole main contacts: "1 3 5" / "2 4 6"
        let half = pins.len() / 2;
        (pins[..half].join(" "), pins[half..].join(" "))
    } else if kind == ContactKind::Changeover {
        // Common pin is listed first for changeover contacts.
        (pins.first().cloned().unwrap_or_default(), pins.get(1..).map(|r| r.join(" ")).unwrap_or_default())
    } else {
        (pins.first().cloned().unwrap_or_default(), pins.get(1).cloned().unwrap_or_default())
    };
    ContactRow { kind, symbol: None, left, right, reference }
}

/// The contact image in the settings of its arrangement entry (`at`: layer, height and
/// shift of the texts; the rows are further apart for larger texts).
fn draw_contact_image(d: &mut dyn Draw, prj: &Project, export: bool, at: Option<&ArrangedText>, image: &ContactImage, ink: Ink) {
    if at.is_some_and(|a| a.text.hidden || !graphics::shown(prj, &a.text.layer, export)) {
        return;
    }
    // The rows, glyphs and links keep their upright place: the angle of the entry is no setting of the image.
    let upright = at.map(|a| ArrangedText { angle: 0.0, ..a.clone() });
    let at = upright.as_ref();
    let layer = at.map(|a| a.text.layer.as_str()).filter(|l| !l.is_empty());
    let size = at.map_or(SMALL_SIZE, |a| a.height(SMALL_SIZE));
    let pitch = CONTACT_ROW * (size / SMALL_SIZE).max(1.0);
    let shift = at.map_or_else(P::default, |a| a.offset);
    if image.form == ContactImageForm::Cross {
        return contact_cross::draw(d, prj, export, at, image.origin + shift, &image.rows, size, ink);
    }
    for (i, row) in image.rows.iter().enumerate() {
        let c = image.origin + shift + p(0.0, i as f32 * pitch);
        let (text_ink, line_ink) = match (&row.reference, ink) {
            (None, Ink::Text) => (Ink::FrameText, Ink::Frame),
            (_, Ink::Text) => (Ink::Text, Ink::Line),
            _ => (ink, ink),
        };
        d.layer(layer);
        match &row.symbol {
            Some(key) => own_glyph(d, prj, c, key, line_ink),
            None => mirror_glyph(d, c, row.kind, line_ink),
        }
        d.layer(None);
        arranged_text(d, prj, export, at, p(c.x - 3.6, c.y), &row.left, size, Anchor::Right, VAnchor::Middle, text_ink);
        arranged_text(d, prj, export, at, p(c.x + 3.6, c.y), &row.right, size, Anchor::Left, VAnchor::Middle, text_ink);
        let rx = (c.x + 4.2 + row.right.chars().count() as f32 * size * 0.6).max(c.x + 7.5);
        match &row.reference {
            Some((r, page, id)) => {
                arranged_text(d, prj, export, at, p(rx, c.y), r, size, Anchor::Left, VAnchor::Middle, Ink::CrossRef);
                d.layer(layer);
                d.link_symbol(*id);
                link_text(d, p(rx, c.y), r, size, Anchor::Left, *page);
                d.layer(None);
            }
            None => arranged_text(d, prj, export, at, p(rx, c.y), "reserve", size, Anchor::Left, VAnchor::Middle, Ink::FrameText),
        }
    }
}

/// The graphics of the symbol `key` lying in the place of a contact of the contact image,
/// without its texts and pictures; a box for a symbol without other graphics.
fn own_glyph(d: &mut dyn Draw, prj: &Project, c: P, key: &str, ink: Ink) {
    const SIZE: P = P { x: 6.0, y: 2.6 };
    let def = prj.symbol(key);
    let mut prims: Vec<Prim> = def.iter().flat_map(|def| def.prims.iter()).filter(|prim| !matches!(prim, Prim::Text { .. } | Prim::Field { .. } | Prim::PropertyBlock(_) | Prim::Image { .. } | Prim::PartPicture { .. })).cloned().collect();
    let b = crate::symbols::bounds_of(&prims, std::iter::empty());
    let (w, h) = (b.max.x - b.min.x, b.max.y - b.min.y);
    let (Some(def), true) = (def, !prims.is_empty() && w.max(h) > 0.0) else {
        return d.rect(c - p(3.0, 1.0), c + p(3.0, 1.0), 0.18, ink, false);
    };
    let rot = u8::from(h > w);
    let factor = (SIZE.x / w.max(h)).min(SIZE.y / w.min(h).max(0.01)).min(1.0);
    prims = crate::symlib::scale_def(&SymbolDef { prims, ..SymbolDef::clone(&def) }, factor, key).prims;
    let at = SymbolInst { pos: c - (b.center() * factor).transform(rot, false), rot, ..Default::default() };
    draw_prims(d, &prims, &at, ink);
}

/// Small horizontal contact symbol used in the contact image.
fn mirror_glyph(d: &mut dyn Draw, c: P, kind: ContactKind, ink: Ink) {
    let w = 0.18;
    d.line(c + p(-3.0, 0.0), c + p(-1.2, 0.0), w, ink, false);
    d.line(c + p(1.2, 0.0), c + p(3.0, 0.0), w, ink, false);
    match kind.base() {
        ContactKind::Nc => {
            d.line(c + p(-1.2, 0.0), c + p(-1.2, 0.9), w, ink, false);
            d.line(c + p(1.2, 0.0), c + p(-1.6, 1.2), w, ink, false);
        }
        ContactKind::Changeover => {
            d.line(c + p(-1.2, 0.0), c + p(-1.2, 0.9), w, ink, false);
            d.line(c + p(1.2, 0.0), c + p(-1.6, 1.2), w, ink, false);
            d.line(c + p(-1.2, 0.0), c + p(-1.2, -0.9), w, ink, false);
        }
        _ => d.line(c + p(1.2, 0.0), c + p(-1.5, -1.1), w, ink, false),
    }
    // Delayed contacts: a short stem from the blade with a bar, pointing up for on-delay.
    if let Some(on) = kind.delay() {
        let (y0, y1) = if on { (-0.4, -1.6) } else { (0.4, 1.6) };
        d.line(c + p(0.0, y0), c + p(0.0, y1), w, ink, false);
        d.line(c + p(-0.6, y1), c + p(0.6, y1), w, ink, false);
    }
}

pub fn draw_frame(d: &mut dyn Draw, prj: &Project, page_i: usize) {
    let f = crate::frame::of_page(prj, page_i);
    draw_plot_frame(d, prj, page_i, &f);
}

/// A selected frame with the current page context (also used by the frame editor).
pub fn draw_plot_frame(d: &mut dyn Draw, prj: &Project, page_i: usize, f: &crate::frame::PlotFrame) {
    let page = &prj.pages[page_i];
    if !f.visible { return; }
    let offset = crate::frame::column_offset(prj, page_i, f.column_numbering);
    if !f.artwork.is_empty() {
        let instance = SymbolInst::default();
        let property = |key: &str| crate::props::symbol_property_text(prj, page_i, &instance, key);
        for prim in &f.artwork {
            // The special texts of the frame: placeholders, and the column and row at the text.
            let filled = match prim {
                Prim::Text { pos, text, .. } if text.contains('{') => {
                    let mut filled = prim.clone();
                    if let Prim::Text { text: t, .. } = &mut filled {
                        *t = crate::forms::fill_frame_text(text, prj, page_i, f, offset, *pos);
                    }
                    Some(filled)
                }
                _ => None,
            };
            draw_prims_resolved(d, std::slice::from_ref(filled.as_ref().unwrap_or(prim)), &instance, Ink::Frame, (&property, &[], Some(&|_| None), None), true);
        }
        return;
    }
    let fi = Ink::Frame;
    let b = f.border();
    let a = f.area();
    d.rect(b.min, b.max, 0.5, fi, false);
    if f.strips && crate::frame::has_strips(page.kind) && a.min.x > b.min.x {
        // Column strip
        let size = ((a.min.y - b.min.y) * 0.5).min(2.5);
        // Lower end of the side strips: the drawing area, or the column strip below it.
        let (bottom, right) = (f.bottom_strip.then(|| f.title_origin().y), f.right_strip.then_some(b.max.x));
        let low = bottom.unwrap_or(a.max.y);
        d.line(p(a.min.x, a.min.y), p(b.max.x, a.min.y), 0.25, fi, false);
        d.line(p(a.min.x, b.min.y), p(a.min.x, low), 0.25, fi, false);
        if right.is_some() {
            d.line(p(a.max.x, b.min.y), p(a.max.x, low), 0.25, fi, false);
        }
        if let Some(y) = bottom {
            d.line(p(b.min.x, a.max.y), p(b.max.x, a.max.y), 0.25, fi, false);
            d.line(p(b.min.x, y), p(b.max.x, y), 0.25, fi, false);
        }
        for c in 0..f.column_count() {
            let (x, cw) = f.column_span(c);
            if c > 0 {
                d.line(p(x, b.min.y), p(x, a.min.y), 0.25, fi, false);
                d.line(p(x, a.max.y - if bottom.is_some() { 0.0 } else { 2.0 }), p(x, low), 0.25, fi, false);
            }
            // The columns of a ladder frame are its ladders: their rungs carry the numbers.
            let label = if f.ladder.is_some() { String::new() } else { f.column_label(c, offset) };
            d.text(p(x + cw / 2.0, (b.min.y + a.min.y) / 2.0), &label, size, Anchor::Center, VAnchor::Middle, Ink::FrameText);
            if let Some(y) = bottom {
                d.text(p(x + cw / 2.0, (a.max.y + y) / 2.0), &label, size, Anchor::Center, VAnchor::Middle, Ink::FrameText);
            }
        }
        for r in 0..f.row_count() {
            let (y, rh) = f.row_span(r);
            if r > 0 {
                d.line(p(b.min.x, y), p(a.min.x, y), 0.25, fi, false);
                if let Some(x) = right {
                    d.line(p(a.max.x, y), p(x, y), 0.25, fi, false);
                }
            }
            let label = f.rung_label(&page.name, 0, r).unwrap_or_else(|| f.row_labels.label(r));
            d.text(p((b.min.x + a.min.x) / 2.0, y + rh / 2.0), &label, size, Anchor::Center, VAnchor::Middle, Ink::FrameText);
            if let Some(x) = right {
                let last = f.rung_label(&page.name, f.column_count() - 1, r).unwrap_or(label);
                d.text(p((a.max.x + x) / 2.0, y + rh / 2.0), &last, size, Anchor::Center, VAnchor::Middle, Ink::FrameText);
            }
            // The rungs of the further ladders at their left edge.
            for c in 1..f.column_count() {
                if let Some(rung) = f.rung_label(&page.name, c, r) {
                    d.text(p(f.column_span(c).0 + 1.0, y + rh / 2.0), &rung, size, Anchor::Left, VAnchor::Middle, Ink::FrameText);
                }
            }
        }
    }
    draw_title_block(d, prj, page_i, f);
}

/// The title block of a page in the title block area of the given frame (in the
/// frame editor not necessarily the page's own).
fn draw_title_block(d: &mut dyn Draw, prj: &Project, page_i: usize, f: &crate::frame::PlotFrame) {
    let form = crate::forms::title_block(prj, page_i);
    crate::forms::draw_at(d, &form, prj, page_i, f.title_origin(), f.title_scale());
}

/// Area of the logo on the cover page (relative to the drawing area): the project's
/// own, otherwise above the project name.
pub fn cover_logo_place(prj: &Project, frame: &crate::frame::PlotFrame) -> crate::model::CoverLogo {
    if let Some(place) = prj.info.cover_logo {
        return place;
    }
    let a = frame.area();
    let k = a.height() / 240.0;
    crate::model::CoverLogo { x: a.width() / 2.0 - 60.0, y: 15.0 * k, width: 120.0, height: 38.0 * k }
}

/// The cover sheet: the logo of the project and, unless the page draws its `own` layout
/// ([`crate::cover`]), the built-in one.
fn draw_cover(d: &mut dyn Draw, prj: &Project, frame: &crate::frame::PlotFrame, own: bool) {
    let info = &prj.info;
    let a = frame.area();
    let cx = a.center().x;
    // Laid out for the 240 mm high area of A3; other heights move the blocks.
    let k = a.height() / 240.0;
    let at = |y: f32| a.min.y + (y - 15.0) * k;
    if let Some(logo) = &info.logo {
        let place = cover_logo_place(prj, frame);
        let o = a.min + p(place.x, place.y);
        d.image(&crate::forms::fitted_image(logo, o, o + p(place.width, place.height)));
    }
    if own {
        return;
    }
    d.text(p(cx, at(80.0)), &info.name, 10.0, Anchor::Center, VAnchor::Middle, Ink::Text);
    for (i, l) in info.description.lines().enumerate() {
        d.text(p(cx, at(100.0) + i as f32 * 8.0), l, 5.0, Anchor::Center, VAnchor::Middle, Ink::Text);
    }
    let rows = crate::cover::rows(prj);
    // The rows centred in the box, which is wide enough for the longest key and value.
    let (row, size, pad) = crate::cover::ROW;
    let top = at(150.0);
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = top + pad + (i as f32 + 0.5) * row;
        d.text(p(cx - 5.0, y), k, size, Anchor::Right, VAnchor::Middle, Ink::FrameText);
        d.text(p(cx + 5.0, y), v, size, Anchor::Left, VAnchor::Middle, Ink::Text);
    }
    let half = crate::cover::box_half_width(&rows, a);
    d.rect(p(cx - half, top), p(cx + half, top + rows.len() as f32 * row + 2.0 * pad), 0.25, Ink::Frame, false);
}

pub const REPORT_ROWS_PER_PAGE: usize = crate::report_blocks::ROWS_PER_PAGE;

/// Height of the terminal line-up drawing above the table.
const LINEUP_H: f32 = 58.0;

/// A report page whose report no plugin provides (a plugin that is not loaded) and
/// that has no frozen table: says so instead of staying empty.
fn draw_missing_report(d: &mut dyn Draw, kind: ReportId, frame: &crate::frame::PlotFrame) {
    let area = frame.area();
    d.text(p(area.min.x + 7.0, area.min.y + 9.0), &kind.title(), 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let note = tr_fmt!("Report {} is not available: the plugin that provides it is not loaded", kind.as_str());
    d.text(area.center(), &note, 3.5, Anchor::Center, VAnchor::Middle, Ink::Text);
}

/// For each of the `lines` [`wrap_cell`] made of `cell`, whether its first and its last
/// word are pieces of a word the wrapping broke or cut short (with `-` or `…`).
fn broken_ends(cell: &str, lines: &[String]) -> Vec<(bool, bool)> {
    let mut rest = Some(cell);
    let mut head = false;
    lines
        .iter()
        .map(|line| {
            let line = line.as_str();
            let Some(r) = rest.map(|r| r.trim_start_matches(' ')) else { return (true, true) };
            // The hyphen of a broken word and the `…` of a cut line are not in the cell.
            let own = if r.starts_with(line) { line } else { line.strip_suffix('-').or_else(|| line.strip_suffix('…')).unwrap_or(line) };
            let Some(after) = r.strip_prefix(own) else {
                rest = None;
                return (true, true);
            };
            let broken = own.len() < line.len() || !(after.is_empty() || after.starts_with(' '));
            rest = Some(after);
            (std::mem::replace(&mut head, broken), broken)
        })
        .collect()
}

/// Links the device tags of the `lines` the wrapping made of a `cell` (words separated by
/// blanks or commas) to the main functions of their devices, measured as the back end
/// draws the lines; the text stays as it is, a piece of a broken word links nowhere. `x`
/// is where the lines are anchored (`align`), `y` and `h` the top and height of the row.
/// False if no tag has a main function.
#[allow(clippy::too_many_arguments)]
fn device_tag_links(d: &mut dyn Draw, t: &crate::report_blocks::PageTable, cell: &str, lines: &[String], x: f32, align: Anchor, (y, h): (f32, f32), size: f32, line_h: f32) -> bool {
    let first = y + h / 2.0 - (lines.len().max(1) - 1) as f32 * line_h / 2.0;
    let mut linked = false;
    for ((k, line), (head, tail)) in lines.iter().enumerate().zip(broken_ends(cell, lines)) {
        let mid = first + k as f32 * line_h;
        let w = d.measure(line, line, size);
        let left = match align {
            Anchor::Left => x,
            Anchor::Center => x - w / 2.0,
            Anchor::Right => x - w,
        };
        let mut start = 0;
        for word in line.split([' ', ',']) {
            let at = start;
            start += word.len() + 1;
            if (at == 0 && head) || (at + word.len() == line.len() && tail) {
                continue;
            }
            if let Some(&(page, pos)) = t.mains.get(word) {
                let x0 = left + d.measure(&line[..at], line, size);
                let x1 = x0 + d.measure(word, line, size);
                d.link_at(p(x0, mid - size * 0.7), p(x1, mid + size * 0.7), page, pos);
                linked = true;
            }
        }
    }
    linked
}

fn draw_report(d: &mut dyn Draw, t: &crate::report_blocks::PageTable, frame: &crate::frame::PlotFrame) {
    let area = frame.area();
    let (x0, x1) = (area.min.x + 7.0, area.max.x - 10.0);
    let top = area.min.y;
    d.text(p(x0, top + 9.0), &t.title, 6.0, Anchor::Left, VAnchor::Middle, Ink::Text);
    let mut table_top = top + 19.0;
    if !t.lineup.is_empty() {
        draw_lineup(d, &t.lineup, p(x0, table_top), x1 - x0);
        table_top += LINEUP_H;
    }
    let total_w: f32 = t.widths.iter().sum::<f32>().max(0.01);
    let mut xs = vec![x0];
    for w in &t.widths {
        xs.push(xs.last().unwrap() + w / total_w * (x1 - x0));
    }
    // Headers without a width (a frozen table of a plugin) end at the right edge.
    while xs.len() <= t.headers.len() {
        xs.push(x1);
    }
    // Rows get lower (and their text smaller) when more of them must fit.
    let row_h = (5.0f32).min((area.max.y - table_top - 17.0) / t.per_page.max(1) as f32).max(2.0);
    let size = if t.text_size > 0.0 { t.text_size.min(row_h * 0.8) } else { 2.2 * row_h / 5.0 };
    let mut y = table_top;
    // Headers wrapped at their words (two lines at most) when their column is too narrow.
    let heads: Vec<Vec<String>> = t.headers.iter().enumerate().map(|(i, h)| wrap_cell(h, (((xs[i + 1] - xs[i] - 1.8) / (2.4 * CELL_LETTER)) as usize).max(2), 2)).collect();
    let head_lines = heads.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let head_h = 5.0 + 2.8 * (head_lines - 1) as f32;
    for (i, lines) in heads.iter().enumerate() {
        for (k, line) in lines.iter().enumerate() {
            d.text(p(xs[i] + 1.2, y + 2.5 + 2.8 * k as f32), line, 2.4, Anchor::Left, VAnchor::Middle, Ink::Text);
        }
    }
    y += head_h;
    d.line(p(x0, y), p(x1, y), 0.5, Ink::Frame, false);
    // Indent of each level of the tree column and the room of its symbol.
    const INDENT: f32 = 3.2;
    let text_x = |i: usize, depth: u8| xs[i] + 1.2 + if t.tree == Some(i) { depth as f32 * INDENT + if depth > 0 { 0.6 } else { 0.0 } } else { 0.0 };
    // A character is about half an em wide (`text_width`), on screen wider; more, so that
    // no line runs into the next column.
    let chars = |i: usize, depth: u8| (((xs[i + 1] - text_x(i, depth) - 0.6) / (size * CELL_LETTER)) as usize).max(2);
    // Every cell wrapped at its words (at most three lines); rows as high as their
    // highest cell, all of them lower if the page would overflow.
    let depth_of = |ri: usize| t.depth.get(ri).copied().unwrap_or(0);
    let wrapped: Vec<Vec<Vec<String>>> =
        t.rows.iter().enumerate().map(|(ri, row)| (0..t.headers.len()).map(|i| wrap_cell(row.get(i).map(String::as_str).unwrap_or(""), chars(i, depth_of(ri)), 3)).collect()).collect();
    let line_h = size * text::LINE;
    let heights: Vec<f32> = wrapped.iter().map(|cells| row_h + line_h * (cells.iter().map(Vec::len).max().unwrap_or(1).max(1) - 1) as f32).collect();
    let room = area.max.y - y - 17.0 - if t.totals.is_empty() { 0.0 } else { row_h };
    let scale = (room / heights.iter().sum::<f32>().max(0.01)).min(1.0);
    // Where the texts of column `i` are anchored.
    let anchor = |i: usize, depth: u8| {
        let align = t.align.get(i).copied().unwrap_or(Anchor::Left);
        let x = match align {
            Anchor::Left => text_x(i, depth),
            Anchor::Center => (xs[i] + xs[i + 1]) / 2.0,
            Anchor::Right => xs[i + 1] - 1.2,
        };
        (x, align)
    };
    let cells = |d: &mut dyn Draw, lines: &[Vec<String>], y: f32, h: f32, depth: u8, linked: bool| {
        for (i, cell) in lines.iter().enumerate() {
            let ink = if linked && t.link_column == Some(i) { Ink::CrossRef } else { Ink::Text };
            let (x, align) = anchor(i, depth);
            let first = y + h / 2.0 - (cell.len().max(1) - 1) as f32 * line_h * scale / 2.0;
            for (k, txt) in cell.iter().enumerate() {
                d.text(p(x, first + k as f32 * line_h * scale), txt, size * scale.max(0.6), align, VAnchor::Middle, ink);
            }
        }
    };
    let mut tops: Vec<(f32, f32)> = Vec::new();
    for (ri, lines) in wrapped.iter().enumerate() {
        let h = heights[ri] * scale;
        // Every device tag of these columns links to its main function; a row without one
        // links to where it leads as before.
        let mut tags_linked = false;
        for &c in &t.device_links {
            let (x, align) = anchor(c, depth_of(ri));
            let cell = t.rows.get(ri).and_then(|r| r.get(c)).map(String::as_str).unwrap_or("");
            tags_linked |= device_tag_links(d, t, cell, lines.get(c).map(Vec::as_slice).unwrap_or_default(), x, align, (y, h), size * scale.max(0.6), line_h * scale);
        }
        // The device's cell links to it (blue as cross references), else the whole row.
        if let (false, Some(Some((page, _)))) = (tags_linked, t.targets.get(ri)) {
            match t.link_column {
                Some(c) => d.link(p(xs[c], y), p(xs[c + 1], y + h), *page),
                None => d.link(p(x0, y), p(x1, y + h), *page),
            }
        }
        if t.shade_rows && ri % 2 == 1 {
            d.rect(p(x0, y), p(x1, y + h), 0.0, Ink::Plate, true);
        }
        cells(d, lines, y, h, depth_of(ri), matches!(t.targets.get(ri), Some(Some(_))));
        tops.push((y, h));
        y += h;
        d.line(p(x0, y), p(x1, y), 0.1, Ink::Frame, false);
    }
    if let Some(c) = t.tree {
        draw_tree(d, &t.depth, &tops, xs[c] + 1.2, INDENT, table_top + head_h);
    }
    let totals: Vec<Vec<String>> = t.totals.iter().enumerate().map(|(i, c)| wrap_cell(c, chars(i, 0), 1)).collect();
    if !t.totals.is_empty() {
        d.line(p(x0, y), p(x1, y), 0.4, Ink::Frame, false);
        cells(d, &totals, y, row_h, 0, false);
        y += row_h;
    }
    for x in &xs {
        d.line(p(*x, table_top), p(*x, y), 0.15, Ink::Frame, false);
    }
    d.rect(p(x0, table_top), p(x1, y), 0.3, Ink::Frame, false);
    let note = if t.rows.is_empty() {
        Some(tr("(no entries)").to_string())
    } else if t.continued {
        Some(tr("Continued on the next page").to_string())
    } else if t.more > 0 {
        Some(tr_fmt!("… {} more rows: Page properties › Continue on following pages", t.more))
    } else {
        None
    };
    if let Some(note) = note {
        d.text(p(x0 + 2.0, y + 5.0), &note, 2.5, Anchor::Left, VAnchor::Middle, Ink::FrameText);
    }
    if !t.source.is_empty() {
        d.text(p(x1, top + 9.0), &tr_fmt!("Output from project {}", t.source), 2.5, Anchor::Right, VAnchor::Middle, Ink::FrameText);
    }
}

/// The longest start of `word` up to a syllable break that fits in `room` characters
/// with its hyphen (by the rules of the current language), and the rest.
fn hyphenate(word: &str, room: usize) -> Option<(String, String)> {
    let chars: Vec<char> = word.chars().collect();
    let point = openecraft_i18n::hyphen::hyphen_points(word, openecraft_i18n::lang())
        .into_iter()
        .filter(|&p| p + usize::from(chars[p - 1] != '-') <= room)
        .max()?;
    let mut head: String = chars[..point].iter().collect();
    if chars[point - 1] != '-' {
        head.push('-');
    }
    Some((head, chars[point..].iter().collect()))
}

/// A cell's text in lines of at most `max` characters, broken at blanks (a word too long
/// for its line breaks between syllables with a hyphen, else it is cut); at most `lines`
/// lines, the last one ending with `…` when text is left over.
fn wrap_cell(text: &str, max: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let mut word = word.to_string();
        loop {
            let len = line.chars().count();
            let wl = word.chars().count();
            if len == 0 && wl > max {
                // A word longer than the line: broken between syllables (with a hyphen), else cut.
                match hyphenate(&word, max) {
                    Some((head, rest)) => (line, word) = (head, rest),
                    None => (line, word) = (word.chars().take(max).collect(), word.chars().skip(max).collect()),
                }
                out.push(std::mem::take(&mut line));
                continue;
            }
            if len > 0 && len + 1 + wl > max {
                // A word that has to be broken anyway starts at the end of this line.
                if let Some((head, rest)) = (wl > max && len + 1 < max).then(|| hyphenate(&word, max - len - 1)).flatten() {
                    line.push(' ');
                    line.push_str(&head);
                    word = rest;
                }
                out.push(std::mem::take(&mut line));
                continue;
            }
            if len > 0 {
                line.push(' ');
            }
            line.push_str(&word);
            break;
        }
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(last) = out.last_mut() {
            let keep: String = last.chars().take(max.saturating_sub(1)).collect();
            *last = keep + "…";
        }
    }
    out
}

/// The lines of the tree of a report page, as in a file manager but without symbols:
/// from the column of a row's parent down to the row and across to its text, which
/// starts right after the line (`indent` per depth).
fn draw_tree(d: &mut dyn Draw, depth: &[u8], tops: &[(f32, f32)], x: f32, indent: f32, table_top: f32) {
    let n = depth.len().min(tops.len());
    let mid = |i: usize| tops[i].0 + tops[i].1 / 2.0;
    // Level k's line goes on below row i while a later row of depth k comes before one
    // of a lower depth.
    let goes_on = |i: usize, k: u8| depth[i + 1..n].iter().take_while(|&&dd| dd >= k).any(|&dd| dd == k);
    let lx = |k: u8| x + (k as f32 - 1.0) * indent + indent * 0.3;
    for i in 0..n {
        let dep = depth[i];
        let (top, h) = tops[i];
        for k in 1..dep {
            if goes_on(i, k) {
                d.line(p(lx(k), top), p(lx(k), top + h), 0.18, Ink::Frame, false);
            }
        }
        if dep >= 1 {
            let from = if i == 0 { table_top } else { top };
            d.line(p(lx(dep), from), p(lx(dep), mid(i)), 0.18, Ink::Frame, false);
            d.line(p(lx(dep), mid(i)), p(x + dep as f32 * indent + 0.3, mid(i)), 0.18, Ink::Frame, false);
            if goes_on(i, dep) {
                d.line(p(lx(dep), mid(i)), p(lx(dep), top + h), 0.18, Ink::Frame, false);
            }
        }
    }
}

/// Terminal line-up: the elements side by side as on the rail (scaled to fit, at most
/// 4:1), designations inside, jumpers as bars below.
fn draw_lineup(d: &mut dyn Draw, boxes: &[crate::report_blocks::LineupBox], origin: P, width: f32) {
    let total: f32 = boxes.iter().map(|b| b.width).sum::<f32>().max(1.0);
    let k = (width / total).min(4.0);
    let (y0, h) = (origin.y + 6.0, 36.0);
    let mut x = origin.x + (width - total * k) / 2.0;
    let mut spans: Vec<(u32, f32, f32)> = Vec::new();
    d.line(p(origin.x, y0 + h / 2.0), p(origin.x + width, y0 + h / 2.0), 0.15, Ink::Frame, true);
    for b in boxes {
        let w = b.width * k;
        let (a, c) = (p(x, if b.accessory { y0 - 3.0 } else { y0 }), p(x + w, if b.accessory { y0 + h + 3.0 } else { y0 + h }));
        if b.accessory {
            d.rect(a, c, 0.0, Ink::Fill, true);
        }
        if b.spare {
            for (s, e) in [(a, p(c.x, a.y)), (p(c.x, a.y), c), (c, p(a.x, c.y)), (p(a.x, c.y), a)] {
                d.line(s, e, 0.25, Ink::Line, true);
            }
        } else {
            d.rect(a, c, 0.25, Ink::Line, false);
        }
        if !b.label.is_empty() {
            let size = (w * 0.8 / (b.label.chars().count() as f32 * text::LETTER)).min(2.5);
            if size >= 0.8 {
                d.text(p(x + w / 2.0, y0 + 5.0), &b.label, size, Anchor::Center, VAnchor::Middle, Ink::Text);
            }
        }
        if b.jumper > 0 {
            match spans.iter_mut().find(|s| s.0 == b.jumper) {
                Some(s) => s.2 = x + w / 2.0,
                None => spans.push((b.jumper, x + w / 2.0, x + w / 2.0)),
            }
        }
        x += w;
    }
    for (i, (_, a, b)) in spans.iter().enumerate() {
        let y = y0 + h - 4.0 - (i % 3) as f32 * 2.0;
        d.line(p(*a, y), p(*b, y), 0.6, Ink::Line, false);
        for x in [a, b] {
            d.circle(p(*x, y), 0.6, 0.0, Ink::Line, true);
        }
    }
}

// ---------------------------------------------------------------------- panel layout

/// Hatches a rectangle with lines at 45°, `step` apart (page mm): rising to the right
/// or falling.
fn hatch(d: &mut dyn Draw, r: R, step: f32, rising: bool) {
    let (a, b) = (r.min, r.max);
    if step <= 0.0 || b.x - a.x < 0.01 || b.y - a.y < 0.01 {
        return;
    }
    // Rising lines are x + y = c (y down), falling ones x - y = c.
    let (from, to) = if rising { (a.x + a.y, b.x + b.y) } else { (a.x - b.y, b.x - a.y) };
    let mut c = from + step / 2.0;
    while c < to {
        let (x0, x1) = if rising { ((c - b.y).max(a.x), (c - a.y).min(b.x)) } else { ((c + a.y).max(a.x), (c + b.y).min(b.x)) };
        let y = |x: f32| if rising { c - x } else { x - c };
        d.line(p(x0, y(x0)), p(x1, y(x1)), 0.1, Ink::Frame, false);
        c += step;
    }
}

/// Draws an enclosure in front view: its mounting plate or its door (seen from the
/// front). `origin` is the page position of the enclosure's top left corner, `k` the
/// scale (page mm per real mm). From the front, the cable ducts behind the door are
/// hidden (dashed); `inside` draws the door as seen from the inside (the caller
/// mirrors it): ducts as they are, door devices from the rear.
#[allow(clippy::too_many_arguments)]
pub fn draw_enclosure(
    d: &mut dyn Draw,
    e: &Enclosure,
    face: Face,
    inside: bool,
    origin: P,
    k: f32,
    selected: &BTreeSet<u64>,
    problems: &BTreeSet<u64>,
    prj: &Project,
) {
    draw_enclosure_tagged(d, e, face, inside, origin, k, selected, problems, prj, &PageTags::default());
}

/// The smallest height of the tag of a device on a mounting page, mm on paper.
const PAGE_TAG_MIN: f32 = 2.0;
/// Width of a column of the legend of numbered tags and the height of a row, mm.
const TAG_LEGEND_COLUMN: f32 = 32.0;
const TAG_LEGEND_ROW: f32 = 3.4;

/// How the tags of the devices are printed in a layout view. The editor prints them in
/// full and as large as the device allows; a mounting page leaves out the location of
/// its enclosure, keeps them readable and prints a number where a tag does not fit
/// its device (`numbers`: item and number; the legend of the page lists the tags).
#[derive(Clone, Copy, Default)]
struct PageTags<'a> {
    short: bool,
    min_size: f32,
    numbers: Option<&'a BTreeMap<u64, TagNumber>>,
}

/// The number of a tag that does not fit its device, and the place of the device among
/// the numbered devices in reading order (from 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TagNumber {
    number: usize,
    rank: usize,
}

impl PageTags<'_> {
    fn page(numbers: Option<&BTreeMap<u64, TagNumber>>) -> PageTags<'_> {
        PageTags { short: true, min_size: PAGE_TAG_MIN, numbers }
    }

    /// The tag of a device as printed, in the notation of the project.
    fn text(&self, prj: &Project, e: &Enclosure, it: &PanelItem) -> String {
        let tag = if self.short { crate::structure::marked_tag(&it.tag, &e.name) } else { it.tag.clone() };
        prj.structures.notation.show(&tag)
    }

    /// The text height for the height `wanted` by the size of the device.
    fn size(&self, wanted: f32) -> f32 {
        wanted.max(self.min_size)
    }
}

/// The text height of the tag of a device in a layout: it follows the device, and a
/// tag on a label (`labelled`) is a little smaller.
fn tag_size(it: &PanelItem, k: f32, labelled: bool) -> f32 {
    let size = (it.w.min(it.h) * 0.22).clamp(3.0, 9.0) * k;
    if labelled {
        size * 0.8
    } else {
        size
    }
}

/// Whether the tag of a device is drawn on a label: over its front view, or over busbar
/// terminals across the bars.
fn tag_labelled(prj: &Project, it: &PanelItem) -> bool {
    panel::project_part(prj, &it.part).and_then(|x| prj.symbol_cache.front_view(&x)).is_some()
        || panel::busbars::terminals_on_bars(prj, it).is_some()
}

/// Rows 50 mm apart at most from their first device.
const TAG_ROW: f32 = 50.0;

/// The devices in reading order: rows from the top, each from left to right. A row
/// takes the devices whose middle lies at most [`TAG_ROW`] below the middle of its
/// first device, so that devices of different heights on one rail share a row.
fn reading_order(mut items: Vec<&PanelItem>) -> Vec<&PanelItem> {
    fn middle(i: &PanelItem) -> f32 {
        i.y + i.h / 2.0
    }
    items.sort_by(|a, b| middle(a).total_cmp(&middle(b)).then(a.x.total_cmp(&b.x)));
    let mut rows: Vec<Vec<&PanelItem>> = Vec::new();
    for it in items {
        match rows.last_mut() {
            Some(row) if middle(it) - middle(row[0]) <= TAG_ROW => row.push(it),
            _ => rows.push(vec![it]),
        }
    }
    rows.into_iter()
        .flat_map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            row
        })
        .collect()
}

/// Whether a tag of height `size` fits the width of its device.
fn tag_fits(it: &PanelItem, text: &str, size: f32, k: f32) -> bool {
    text_width(text, size) + size * 0.4 <= it.w * k
}

/// The devices of `faces` whose tag does not fit them at the smallest text height of a
/// page: each tag gets a number, in reading order face by face ([`reading_order`]); a
/// device without a place of its own on its strip is left out. The map gives the number
/// of each device, the list the tag of each number.
fn numbered_tags(prj: &Project, e: &Enclosure, faces: &[Face], k: f32) -> (BTreeMap<u64, TagNumber>, Vec<String>) {
    let tags = PageTags::page(None);
    let (mut numbers, mut list) = (BTreeMap::new(), Vec::<String>::new());
    for face in faces {
        let items: Vec<&PanelItem> = e.items.iter().filter(|i| i.face == *face && i.kind == ItemKind::Device && i.terminal.is_empty() && !i.tag.is_empty()).collect();
        for it in reading_order(items) {
            let text = tags.text(prj, e, it);
            if tag_fits(it, &text, tags.size(tag_size(it, k, tag_labelled(prj, it))), k) {
                continue;
            }
            let n = list.iter().position(|t| *t == text).unwrap_or_else(|| {
                list.push(text);
                list.len() - 1
            });
            numbers.insert(it.id, TagNumber { number: n + 1, rank: numbers.len() });
        }
    }
    (numbers, list)
}

/// Draws a tag on a small label, so that it stays readable on the drawing.
fn draw_tag_label(d: &mut dyn Draw, c: P, text: &str, size: f32, ink: Ink) {
    let half = p(text.chars().count() as f32 * size * 0.33 + size * 0.2, size * 0.6);
    d.rect(c - half, c + half, 0.0, Ink::Plate, true);
    d.text(c, text, size, Anchor::Center, VAnchor::Middle, ink);
}

/// How far a number is lifted off the middle of its device: neighbouring numbers that
/// are wider than their devices take turns on three heights, by the place of the device
/// in reading order (`rank`), as devices with the same tag share a number.
fn number_lift(it: &PanelItem, rank: usize, text: &str, size: f32, k: f32) -> f32 {
    let lift = (rank % 3) as f32 * size * 1.4 - size * 1.4;
    if tag_fits(it, text, size, k) || lift.abs() + size * 0.7 > it.h * k / 2.0 {
        0.0
    } else {
        lift
    }
}

/// The legend of the numbered tags from `at`, `rows` rows to a column in at most
/// `columns` columns; the tags beyond them are left out.
fn draw_tag_legend(d: &mut dyn Draw, list: &[String], at: P, rows: usize, columns: usize) {
    d.text(at, tr("Tag"), 2.5, Anchor::Left, VAnchor::Middle, Ink::Text);
    d.line(at + p(0.0, 2.0), at + p(TAG_LEGEND_COLUMN - 4.0, 2.0), 0.15, Ink::Frame, false);
    for (i, text) in list.iter().enumerate().take(rows * columns) {
        let (col, row) = (i / rows, i % rows);
        let c = at + p(col as f32 * TAG_LEGEND_COLUMN, 2.0 + (row as f32 + 1.0) * TAG_LEGEND_ROW);
        d.text(c, &format!("{}  {}", i + 1, text), 2.2, Anchor::Left, VAnchor::Middle, Ink::Text);
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines)]
fn draw_enclosure_tagged(
    d: &mut dyn Draw,
    e: &Enclosure,
    face: Face,
    inside: bool,
    origin: P,
    k: f32,
    selected: &BTreeSet<u64>,
    problems: &BTreeSet<u64>,
    prj: &Project,
    tags: &PageTags,
) {
    let parts = &prj.parts[..];
    let m = e.face_offset(face);
    let tf = |x: f32, y: f32| origin + p((x + m.x) * k, (y + m.y) * k);
    let (vw, vh) = e.view_size(face);
    if !e.is_assembly() {d.rect(origin, origin + p(vw * k, vh * k), 0.5, Ink::Line, false);}
    match face {
        Face::Plate if e.is_assembly() || e.no_implicit_plate || e.items.iter().any(|i|i.kind==ItemKind::MountingPlate) => {}
        Face::Plate if panel::is_rack(e) => {
            // No plate in a rack: its front rails with the rack units, numbered from
            // the bottom.
            use panel::rack::{panel_left, unit_top, RACK_OPENING, RACK_UNIT, RACK_WIDTH};
            let n = panel::rack_units(e);
            let (l, rail) = (panel_left(e), (RACK_WIDTH - RACK_OPENING) / 2.0);
            let (top, bottom) = (unit_top(e, n, 1), unit_top(e, 1, 1) + RACK_UNIT);
            for x in [l, l + RACK_WIDTH - rail] {
                d.rect(tf(x, top), tf(x + rail, bottom), 0.0, Ink::Plate, true);
                d.rect(tf(x, top), tf(x + rail, bottom), 0.25, Ink::Frame, false);
                for u in 1..n {
                    let y = unit_top(e, u, 1);
                    d.line(tf(x, y), tf(x + rail, y), 0.1, Ink::Frame, false);
                }
            }
            for u in 1..=n {
                let y = unit_top(e, u, 1) + RACK_UNIT / 2.0;
                d.text(tf(l - 4.0, y), &u.to_string(), RACK_UNIT * 0.4 * k, Anchor::Right, VAnchor::Middle, Ink::Text);
            }
        }
        Face::Plate => {
            let (pw, ph) = e.plate_size();
            d.rect(tf(0.0, 0.0), tf(pw, ph), 0.0, Ink::Plate, true);
            d.rect(tf(0.0, 0.0), tf(pw, ph), 0.25, Ink::Frame, false);
        }
        Face::Door => {
            // The frame of each leaf, its hinges at its hinge edge; the handle on the
            // other edge of the widest leaf (the one that opens first), the joint
            // between two leaves a strong line.
            let f = panel::DOOR_FRAME;
            let all = panel::doors::leaves(e);
            let widest = all.iter().enumerate().fold(0, |b, (i, l)| if l.w >= all[b].w { i } else { b });
            for (i, leaf) in all.iter().enumerate() {
                let (x0, x1) = (leaf.x + if i == 0 { f } else { f / 2.0 }, leaf.x + leaf.w - if i + 1 == all.len() { f } else { f / 2.0 });
                let (a, b) = (tf(x0, f), tf(x1, e.height - f));
                for (s, t) in [(a, p(b.x, a.y)), (p(b.x, a.y), b), (b, p(a.x, b.y)), (p(a.x, b.y), a)] {
                    d.line(s, t, 0.15, Ink::Frame, true);
                }
                // x from the hinge edge of the leaf.
                let right = leaf.hinge == panel::DoorHinge::Right;
                let x = |from_hinge: f32| if right { leaf.x + leaf.w - from_hinge } else { leaf.x + from_hinge };
                // A rectangle between two distances from the hinge edge, its corners in order.
                let rect = |a: f32, b: f32, y0: f32, y1: f32| (tf(x(a).min(x(b)), y0), tf(x(a).max(x(b)), y1));
                for y in [0.15, 0.85] {
                    let hy = e.height * y;
                    let (s, t) = rect(-3.0, 3.0, hy - 25.0, hy + 25.0);
                    d.rect(s, t, 0.25, Ink::Frame, false);
                }
                if i == widest {
                    let hy = e.height / 2.0;
                    let (h0, h1) = rect(leaf.w - 32.0, leaf.w - 14.0, hy - 50.0, hy + 50.0);
                    d.rect(h0, h1, 0.0, Ink::Fill, true);
                    d.rect(h0, h1, 0.25, Ink::Line, false);
                }
                if i > 0 {
                    d.line(tf(leaf.x, 0.0), tf(leaf.x, e.height), 0.35, Ink::Frame, false);
                }
            }
        }
        Face::Plane(id, _) => {
            // The sheet of a mounting plane, the heads of its stand-offs and the hinges
            // of a swing frame at its hinge edge.
            d.rect(origin, origin + p(vw * k, vh * k), 0.0, Ink::Plate, true);
            d.rect(origin, origin + p(vw * k, vh * k), 0.25, Ink::Frame, false);
            if let Some(pl) = panel::plane(e, id) {
                for q in panel::standoff_points(pl) {
                    let at = panel::point_on_face(e, face, panel::face_point(e, pl.base, [q.x, q.y, pl.distance]));
                    d.circle(tf(at[0], at[1]), panel::planes::STANDOFF_SIZE / 2.0 * k, 0.15, Ink::Frame, false);
                }
                if pl.kind == panel::PlaneKind::SwingFrame {
                    // Where the hinge edge is on this side: the frame's x across the sheet.
                    let [_, u, _, _] = panel::face_frame(e, face);
                    let right = (pl.hinge == panel::DoorHinge::Right) == (u[0] > 0.0);
                    let x = if right { vw } else { 0.0 };
                    for y in [0.15, 0.85] {
                        let hy = vh * y;
                        d.rect(tf(x - 3.0, hy - 25.0), tf(x + 3.0, hy + 25.0), 0.25, Ink::Frame, false);
                    }
                }
            }
        }
        wall => {
            // The sheet, its mounting area inside the flanges (dashed) and, for walls
            // that are a separate component, the outline of that part.
            d.rect(origin, origin + p(vw * k, vh * k), 0.0, Ink::Plate, true);
            if e.is_room() {
                // A wall of a room has no flanges: the floor is drawn as a strong line.
                if wall != Face::Roof {
                    d.line(origin + p(0.0, vh * k), origin + p(vw * k, vh * k), 0.6, Ink::Frame, false);
                }
            } else {
                let a = panel::mounting_area(e, wall);
                let (s, t) = (tf(a.min.x, a.min.y), tf(a.max.x, a.max.y));
                for (u, v) in [(s, p(t.x, s.y)), (p(t.x, s.y), t), (t, p(s.x, t.y)), (p(s.x, t.y), s)] {
                    d.line(u, v, 0.15, Ink::Frame, true);
                }
            }
            let open = (wall == Face::Left && e.build.left_open) || (wall == Face::Right && e.build.right_open);
            if open {
                d.line(origin, origin + p(vw * k, vh * k), 0.15, Ink::Frame, false);
                d.line(origin + p(0.0, vh * k), origin + p(vw * k, 0.0), 0.15, Ink::Frame, false);
                d.text(origin + p(vw * k / 2.0, vh * k / 2.0), tr("bayed (open)"), 3.0 * k.max(0.2), Anchor::Center, VAnchor::Middle, Ink::Text);
            }
            if wall == Face::Rear && panel::is_rack(e) {
                // The rear rails of a rack with its units, as on its front.
                use panel::rack::{panel_left_on, unit_top_on, RACK_OPENING, RACK_UNIT, RACK_WIDTH};
                let n = panel::rack_units(e);
                let (l, rail) = (panel_left_on(e, wall), (RACK_WIDTH - RACK_OPENING) / 2.0);
                let (top, bottom) = (unit_top_on(e, wall, n, 1), unit_top_on(e, wall, 1, 1) + RACK_UNIT);
                for x in [l, l + RACK_WIDTH - rail] {
                    d.rect(tf(x, top), tf(x + rail, bottom), 0.25, Ink::Frame, false);
                    for u in 1..n {
                        let y = unit_top_on(e, wall, u, 1);
                        d.line(tf(x, y), tf(x + rail, y), 0.1, Ink::Frame, false);
                    }
                }
                for u in 1..=n {
                    let y = unit_top_on(e, wall, u, 1) + RACK_UNIT / 2.0;
                    d.text(tf(l - 4.0, y), &u.to_string(), RACK_UNIT * 0.4 * k, Anchor::Right, VAnchor::Middle, Ink::Text);
                }
            }
            if wall == Face::Bottom && e.build.gland_plate {
                let g = 3.0 * e.flange();
                if vw > 2.0 * g && vh > 2.0 * g {
                    d.rect(tf(g, g / 2.0), tf(vw - g, vh - g / 2.0), 0.2, Ink::Frame, false);
                }
            }
        }
    }
    // The mounting planes in front of this face: their outlines (dashed) and names.
    for pl in e.planes.iter().filter(|pl| pl.base == face) {
        let (s, t) = (tf(pl.x, pl.y), tf(pl.x + pl.w, pl.y + pl.h));
        for (u, v) in [(s, p(t.x, s.y)), (p(t.x, s.y), t), (t, p(s.x, t.y)), (p(s.x, t.y), s)] {
            d.line(u, v, 0.25, Ink::Frame, true);
        }
        d.text(s + p(2.0 * k.max(0.2), 2.0 * k.max(0.2)), &pl.name, 3.0 * k.max(0.2), Anchor::Left, VAnchor::Top, Ink::Text);
    }
    // The partitions and barriers seen edge on: their sheets where they divide the
    // space in front of this face into compartments (not on the door).
    if face != Face::Door {
        for (lo, hi) in panel::separation::sheets_across(e, face) {
            let (s, t) = (tf(lo[0], lo[1]), tf(hi[0], hi[1]));
            let r = R::from_points(s, t);
            d.rect(r.min, r.max, 0.0, Ink::Frame, true);
        }
    }
    // The restricted areas of the enclosure (its maker's data): placing areas hatched
    // rising, cut-out areas falling.
    for (kind, rising) in [(crate::parts::Restriction::Placing, true), (crate::parts::Restriction::Cutout, false)] {
        for a in panel::restricted_areas(prj, e, face, kind) {
            let (s, t) = (tf(a.min.x, a.min.y), tf(a.max.x, a.max.y));
            // 10 mm of the enclosure apart: as wide on screen as on paper.
            hatch(d, R::from_points(s, t), 10.0 * k, rising);
            for (u, v) in [(s, p(t.x, s.y)), (p(t.x, s.y), t), (t, p(s.x, t.y)), (p(s.x, t.y), s)] {
                d.line(u, v, 0.1, Ink::Frame, true);
            }
        }
    }
    // Cutouts first, then rails, ducts, busbars, devices on top.
    let mut items: Vec<&PanelItem> = e.items.iter().filter(|i| i.face == face).collect();
    items.sort_by_key(|i| i.kind.layer());
    for it in items {
        let ink = if selected.contains(&it.id) {
            Ink::Selected
        } else if problems.contains(&it.id) {
            Ink::Error
        } else {
            Ink::Line
        };
        let (a, b) = (tf(it.x, it.y), tf(it.x + it.w, it.y + it.h));
        let horizontal = it.horizontal();
        let len = it.length();
        match it.kind {
            ItemKind::Rail => {
                d.rect(a, b, 0.0, Ink::Plate, true);
                d.rect(a, b, 0.2, ink, false);
                // Mounting slots
                let mut t = 12.5;
                while t + 10.0 < len {
                    let (s0, s1) = if horizontal {
                        (tf(it.x + t, it.y + it.h / 2.0), tf(it.x + t + 10.0, it.y + it.h / 2.0))
                    } else {
                        (tf(it.x + it.w / 2.0, it.y + t), tf(it.x + it.w / 2.0, it.y + t + 10.0))
                    };
                    d.line(s0, s1, 0.15, Ink::Frame, false);
                    t += 25.0;
                }
            }
            ItemKind::Duct if face == Face::Door && !inside => {
                let ink = if ink == Ink::Line { Ink::Frame } else { ink };
                for (s, t) in [(a, p(b.x, a.y)), (p(b.x, a.y), b), (b, p(a.x, b.y)), (p(a.x, b.y), a)] {
                    d.line(s, t, 0.2, ink, true);
                }
            }
            ItemKind::Duct => {
                d.rect(a, b, 0.0, Ink::Fill, true);
                d.rect(a, b, 0.25, ink, false);
                // Comb of the duct
                let mut t = 10.0;
                while t < len {
                    let pairs = if horizontal {
                        [
                            (tf(it.x + t, it.y), tf(it.x + t, it.y + it.h * 0.25)),
                            (tf(it.x + t, it.y + it.h * 0.75), tf(it.x + t, it.y + it.h)),
                        ]
                    } else {
                        [
                            (tf(it.x, it.y + t), tf(it.x + it.w * 0.25, it.y + t)),
                            (tf(it.x + it.w * 0.75, it.y + t), tf(it.x + it.w, it.y + t)),
                        ]
                    };
                    for (s0, s1) in pairs {
                        d.line(s0, s1, 0.12, Ink::Frame, false);
                    }
                    t += 10.0;
                }
            }
            ItemKind::Busbar => {
                d.rect(a, b, 0.0, Ink::Plate, true);
                d.rect(a, b, 0.2, ink, false);
                // The bars across the system (at their centre distance).
                let horizontal = crate::panel::bars_along_x(parts, it);
                let across = if horizontal { it.h } else { it.w };
                let centres = crate::production::bar_centres(parts, &it.part, across);
                let pitch = centres.windows(2).map(|w| w[1] - w[0]).fold(across, f32::min);
                for off in centres {
                    let half = (pitch * 0.18).min(3.0);
                    let (r0, r1) = if horizontal {
                        (tf(it.x, it.y + off - half), tf(it.x + it.w, it.y + off + half))
                    } else {
                        (tf(it.x + off - half, it.y), tf(it.x + off + half, it.y + it.h))
                    };
                    d.rect(r0, r1, 0.0, Ink::Fill, true);
                    d.rect(r0, r1, 0.15, ink, false);
                }
            }
            ItemKind::Cutout if matches!(it.opening, crate::model::panel::Opening::Door | crate::model::panel::Opening::Window) => {
                // Doors and windows in the wall of a room, seen from inside: a frame,
                // the leaf with the opening sign (its tip at the hinges, dashed when it
                // opens outwards) or the arrow of a sliding leaf, the door's handle.
                let line_ink = if ink == Ink::Line { Ink::Frame } else { ink };
                d.rect(a, b, 0.0, Ink::Fill, true);
                d.rect(a, b, 0.3, ink, false);
                let f = 60.0_f32.min(it.w / 4.0).min(it.h / 4.0);
                let door = it.opening == crate::model::panel::Opening::Door;
                let (top, bottom) = (it.y + f, if door { it.y + it.h } else { it.y + it.h - f });
                let (left, right) = (it.x + f, it.x + it.w - f);
                d.rect(tf(left, top), tf(right, bottom), 0.15, line_ink, false);
                let slide = it.swing.slide();
                if slide != 0.0 {
                    // Sliding: the edge of the moving leaf and an arrow the way it opens.
                    let mid = it.x + it.w / 2.0;
                    if !door {
                        d.line(tf(mid, top), tf(mid, bottom), 0.15, line_ink, false);
                    }
                    let (y, len) = ((top + bottom) / 2.0, (right - left) * 0.3);
                    let (from, to) = (mid - slide * len, mid + slide * len);
                    d.line(tf(from, y), tf(to, y), 0.2, line_ink, false);
                    let head = 0.3 * len.min(150.0);
                    d.line(tf(to, y), tf(to - slide * head, y - head * 0.6), 0.2, line_ink, false);
                    d.line(tf(to, y), tf(to - slide * head, y + head * 0.6), 0.2, line_ink, false);
                } else {
                    let (hinge, free) = if it.swing.right() { (right, left) } else { (left, right) };
                    let tip = tf(hinge, (top + bottom) / 2.0);
                    // Opening away from the viewer: dashed, in dashes of the real size.
                    let mid = (top + bottom) / 2.0;
                    for y in [top, bottom] {
                        if it.swing.outward() {
                            let len = (free - hinge).hypot(mid - y);
                            let n = (len / 140.0).floor().max(1.0) as usize;
                            for s in 0..n {
                                let (t0, t1) = (s as f32 / n as f32, (s as f32 + 80.0 / 140.0) / n as f32);
                                let at = |t: f32| tf(free + (hinge - free) * t, y + (mid - y) * t);
                                d.line(at(t0), at(t1), 0.12, line_ink, false);
                            }
                        } else {
                            d.line(tf(free, y), tip, 0.12, line_ink, false);
                        }
                    }
                    if door {
                        let handle = tf(free - (free - hinge).signum() * 60.0, it.y + it.h - 1050.0_f32.min(it.h / 2.0));
                        d.circle(handle, 20.0 * k, 0.2, line_ink, false);
                    }
                }
            }
            ItemKind::Cutout => {
                let line_ink = if ink == Ink::Line { Ink::Frame } else { ink };
                if it.round {
                    let c = tf(it.x + it.w / 2.0, it.y + it.h / 2.0);
                    d.circle(c, it.w / 2.0 * k, 0.3, ink, false);
                    let r = it.w / 2.0 * k * std::f32::consts::FRAC_1_SQRT_2;
                    d.line(c + p(-r, -r), c + p(r, r), 0.12, line_ink, false);
                    d.line(c + p(-r, r), c + p(r, -r), 0.12, line_ink, false);
                } else {
                    d.rect(a, b, 0.3, ink, false);
                    d.line(a, b, 0.12, line_ink, false);
                    d.line(p(a.x, b.y), p(b.x, a.y), 0.12, line_ink, false);
                }
            }
            ItemKind::MountingPlate => {
                d.rect(a,b,0.0,Ink::Fill,true);
                d.rect(a,b,0.25,ink,false);
            }
            ItemKind::Accessory => {
                // Accessories: their outline with the part number.
                d.rect(a, b, 0.0, Ink::Fill, true);
                let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
                if let Some(l) = item_labels::item_label(prj, e, it, face, inside, tags, &tf, k) {
                    item_labels::draw(d, &l, text_ink);
                }
                d.rect(a, b, 0.25, ink, false);
                d.line(a, p(a.x + (b.x - a.x).min(b.y - a.y) * 0.3, a.y), 0.15, ink, false);
            }
            ItemKind::Device if inside => {
                // Rear of a door device: its box and tag.
                d.rect(a, b, 0.0, Ink::Fill, true);
                let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
                if let Some(l) = item_labels::item_label(prj, e, it, face, inside, tags, &tf, k) {
                    item_labels::draw(d, &l, text_ink);
                }
                d.rect(a, b, 0.3, ink, false);
            }
            ItemKind::Device => {
                d.rect(a, b, 0.0, Ink::Fill, true);
                let model = panel::project_part(prj, &it.part).and_then(|x| prj.symbol_cache.front_view(&x));
                let text_ink = if ink == Ink::Line { Ink::Text } else { ink };
                // Terminal strips: every element of the strip in its place.
                let cells = panel::strip_cells(prj, it);
                let mounted = panel::mounted(prj, it);
                let on_bars = panel::busbars::terminals_on_bars(prj, it);
                // The tag, or its number where the tag does not fit the device.
                let label = item_labels::item_label(prj, e, it, face, inside, tags, &tf, k);
                let tag = |d: &mut dyn Draw| {
                    if let Some(l) = &label {
                        item_labels::draw(d, l, text_ink);
                    }
                };
                match model.as_deref() {
                    // Busbar terminals across the bars: each upright on its bar.
                    _ if on_bars.is_some() => {
                        for (sub, number, _) in on_bars.as_ref().unwrap() {
                            let (pa, pb) = (tf(sub.x, sub.y), tf(sub.x + sub.w, sub.y + sub.h));
                            d.rect(pa, pb, 0.0, Ink::Fill, true);
                            match panel::part_by_number(prj, number).and_then(|x| prj.symbol_cache.front_view(&x)).as_deref() {
                                Some(m) => draw_model_2d(d, m, sub, &tf, k, ink),
                                None => d.rect(pa, pb, 0.15, ink, false),
                            }
                        }
                        tag(d);
                    }
                    Some(_) if mounted.is_some() => {
                        // Accessories on the main part: each part's front view in its
                        // box, front accessories over the main part.
                        let a = mounted.as_ref().unwrap();
                        for piece in a.pieces() {
                            let sub = a.piece_item(it, piece);
                            let (pa, pb) = (tf(sub.x, sub.y), tf(sub.x + sub.w, sub.y + sub.h));
                            d.rect(pa, pb, 0.0, Ink::Fill, true);
                            match prj.symbol_cache.front_view(&piece.part).as_deref() {
                                Some(m) => draw_model_2d(d, m, &sub, &tf, k, ink),
                                None => d.rect(pa, pb, 0.15, ink, false),
                            }
                        }
                        tag(d);
                    }
                    Some(_) if !cells.is_empty() => {
                        draw_strip_2d(d, prj, it, &cells, &tf, k, ink);
                        tag(d);
                    }
                    Some(m) => {
                        draw_model_2d(d, m, it, &tf, k, ink);
                        tag(d);
                    }
                    None => tag(d),
                }
                d.rect(a, b, 0.3, ink, false);
            }
        }
    }
    // The copper bars placed on the face, over the devices they connect.
    bar_drawing::draw_placed(d, prj, e, face, &tf, selected, problems);
    // Rails, ducts and busbars: cross-section and cut length in the longest stretch no
    // device covers; on a full one beside its end, in line with it (not on the door
    // ducts seen through the door).
    let mut labels: Vec<R> = Vec::new();
    for it in e.items.iter().filter(|i| i.face == face && i.kind.is_profile() && !(i.kind == ItemKind::Duct && face == Face::Door && !inside)) {
        let ink = if selected.contains(&it.id) {
            Ink::Selected
        } else if problems.contains(&it.id) {
            Ink::Error
        } else {
            Ink::Text
        };
        if let Some(l) = item_labels::item_label(prj, e, it, face, inside, tags, &tf, k) {
            labels.push(item_labels::draw(d, &l, ink));
        }
    }
    // Cutouts of door devices and accessories (dashed: under the item)
    {
        let under = |o: &crate::production::Opening| e.item(o.item).map(|i| matches!(i.kind, ItemKind::Device | ItemKind::Accessory)).unwrap_or(false);
        for o in crate::production::openings(e, parts, face).iter().filter(|o| under(o)) {
            let c = tf(o.center.x, o.center.y);
            if o.round {
                d.circle(c, o.w / 2.0 * k, 0.15, Ink::Frame, false);
            } else {
                let pts: Vec<P> = o.outline().into_iter().map(|q| tf(q.x, q.y)).collect();
                for (i, s) in pts.iter().enumerate() {
                    d.line(*s, pts[(i + 1) % pts.len()], 0.15, Ink::Frame, true);
                }
            }
        }
    }
    // Drilling pattern (holes hidden under other devices and the labels of ducts are
    // left out); weld studs as a filled dot.
    for h in crate::production::holes_on(e, parts, face) {
        let c = tf(h.pos.x, h.pos.y);
        let covered = e.items.iter().any(|i| i.kind == ItemKind::Device && i.face == face && i.id != h.item && i.rect().contains(h.pos));
        if covered || labels.iter().any(|r| r.contains(c)) {
            continue;
        }
        let stud = h.fastening == panel::Fastening::Stud;
        d.circle(c, (h.diameter / 2.0 * k).max(0.25), if stud { 0.0 } else { 0.1 }, Ink::Frame, stud);
    }
}

/// Label of a rail, duct or busbar: its middle along the item (mm of the enclosure), its
/// text and text size at `k`. It takes the longest stretch no device covers; on a full
/// item it stands beside its end, in line with it; none where neither has room.
fn profile_label_place(e: &Enclosure, it: &PanelItem, k: f32) -> Option<(f32, String, f32)> {
    let (from, to) = panel::free_stretch(e, it);
    if let Some((label, size)) = profile_label_fit(it, to - from, k) {
        return Some(((from + to) / 2.0, label, size));
    }
    let bounds = if it.face == Face::Plate {
        let (pw, ph) = e.plate_size();
        R::from_points(p(0.0, 0.0), p(pw, ph))
    } else {
        let ((vw, vh), m) = (e.view_size(it.face), e.face_offset(it.face));
        R::from_points(p(-m.x, -m.y), p(vw - m.x, vh - m.y))
    };
    // Beside the end, a gap of about the label's height away, else before the start.
    let across = it.w.min(it.h);
    let [(end, after), (before, start)] = panel::end_room(e, it, bounds);
    let beside = [(after - end, 1.0, end), (start - before, -1.0, start)];
    beside.into_iter().find_map(|(room, dir, edge)| {
        let (label, size) = profile_label_fit(it, room - across, k)?;
        let half = (text_width(&label, size) / 2.0 + size * 0.9) / k;
        Some((edge + dir * half, label, size))
    })
}

/// Label of a rail, duct or busbar on a free stretch `free` mm long, and its text size:
/// cross-section and cut length, only the cut length where that does not fit, none
/// where even that would become unreadable.
fn profile_label_fit(it: &PanelItem, free: f32, k: f32) -> Option<(String, f32)> {
    let across = it.w.min(it.h) * k;
    let room = free * k * 0.9;
    let fit = |label: String| {
        let size = (across * 0.5).min(30.0 * k);
        let size = size.min(size * room / text_width(&label, size));
        (size >= across * 0.3).then_some((label, size))
    };
    fit(it.profile_label()).or_else(|| fit(tr_fmt!("L = {} mm", panel::mm_text(it.length()))))
}

/// Draws the label of a rail, duct or busbar centred at `c`, along it, on a small
/// background; gives its box.
fn draw_profile_label(d: &mut dyn Draw, vertical: bool, c: P, label: &str, size: f32, ink: Ink) -> R {
    let half = (text_width(label, size) / 2.0 + size * 0.3, size * 0.65);
    let half = if !vertical { p(half.0, half.1) } else { p(half.1, half.0) };
    d.rect(c - half, c + half, 0.0, Ink::Plate, true);
    let mut style = TextStyle::plain(size, Anchor::Center, VAnchor::Middle);
    if vertical {
        style.angle = 90.0;
    }
    d.styled_text(c, label, &style, ink);
    R::from_points(c - half, c + half)
}

/// Draws a part's 2D front view into a placed device. Rotated devices (width and
/// height swapped) get the drawing turned by 90°, other size differences are scaled;
/// a strip of equal parts repeats it.
fn draw_model_2d(d: &mut dyn Draw, m: &Model2d, it: &PanelItem, tf: &dyn Fn(f32, f32) -> P, k: f32, ink: Ink) {
    if m.width <= 0.0 || m.height <= 0.0 {
        return;
    }
    let rotation = panel::item_rotation(it, m.height);
    let rotated = rotation.is_quarter();
    let n = if rotated { 1 } else { panel::tiles(it.w, m.width) };
    let cell = (if rotated { it.h } else { it.w }) / n as f32;
    for tile in 0..n {
        draw_model_2d_in(d, m, it, tf, k, ink, tile as f32 * cell, cell);
    }
}

/// A part's 2D front view in the stretch `at .. at + len` along a device.
#[allow(clippy::too_many_arguments)]
fn draw_model_2d_in(d: &mut dyn Draw, m: &Model2d, it: &PanelItem, tf: &dyn Fn(f32, f32) -> P, k: f32, ink: Ink, at: f32, len: f32) {
    if m.width <= 0.0 || m.height <= 0.0 {
        return;
    }
    let rotation = panel::item_rotation(it, m.height);
    let rotated = rotation.is_quarter();
    let (sx, sy) = if rotated { (it.w / m.height, len / m.width) } else { (len / m.width, it.h / m.height) };
    let s = (sx + sy) / 2.0;
    let map = |q: [f32; 2]| {
        let point=panel::front_point(it,rotation,at,len,[q[0]/m.width,q[1]/m.height]);tf(point.x,point.y)
    };
    let angle=if it.rotation.is_some() {-(rotation.degrees() as f32)} else {0.};
    draw_prims_2d_at_angle(d, &m.prims, &map, s * k, 0.15, ink,angle);
}

/// The elements of a terminal strip: each part's front view in its cell, a plain
/// outline where a part has none.
#[allow(clippy::too_many_arguments)]
fn draw_strip_2d(d: &mut dyn Draw, prj: &Project, it: &PanelItem, cells: &[panel::Cell], tf: &dyn Fn(f32, f32) -> P, k: f32, ink: Ink) {
    let rotation=panel::device_rotation(prj,it);
    for c in cells {
        match panel::part_by_number(prj, &c.part).and_then(|x| prj.symbol_cache.front_view(&x)).as_deref() {
            Some(m) => draw_model_2d_in(d, m, it, tf, k, ink, c.at, c.len),
            None => {
                let cell=panel::front_cell(it,rotation,c.at,c.len);
                let (a,b)=(tf(cell.min.x,cell.min.y),tf(cell.max.x,cell.max.y));
                d.rect(a, b, 0.15, ink, false);
            }
        }
    }
}

pub fn draw_prims_2d(d: &mut dyn Draw, prims: &[Prim2d], map: &dyn Fn([f32; 2]) -> P, s: f32, w: f32, ink: Ink) {
    draw_prims_2d_at_angle(d,prims,map,s,w,ink,0.);
}

fn draw_prims_2d_at_angle(d: &mut dyn Draw, prims: &[Prim2d], map: &dyn Fn([f32; 2]) -> P, s: f32, w: f32, ink: Ink,angle:f32) {
    for prim in prims {
        match prim {
            Prim2d::Line { a, b } => d.line(map(*a), map(*b), w, ink, false),
            Prim2d::Rect { min, max, fill } => {
                let corners = [*min, [max[0], min[1]], *max, [min[0], max[1]]].map(map);
                d.poly(&corners, true, if *fill { 0.0 } else { w }, ink, *fill);
            }
            Prim2d::Circle { c, r, fill } => d.circle(map(*c), r * s, if *fill { 0.0 } else { w }, ink, *fill),
            Prim2d::Polyline { pts, closed, fill } => {
                let v: Vec<P> = pts.iter().map(|q| map(*q)).collect();
                d.poly(&v, *closed, if *fill { 0.0 } else { w }, ink, *fill && *closed);
            }
            Prim2d::Text { pos, text, size } => {
                let ink = if ink == Ink::Line { Ink::Text } else { ink };
                if angle==0. {d.text(map(*pos), text, size * s, Anchor::Left, VAnchor::Middle, ink);}
                else {
                    let mut style=TextStyle::plain(size*s,Anchor::Left,VAnchor::Middle);style.angle=angle;
                    d.styled_text(map(*pos),text,&style,ink);
                }
            }
        }
    }
}

/// "Nice" drawing scale 1:N so that `real` fits into `space`.
pub fn drawing_scale(real: (f32, f32), space: (f32, f32)) -> f32 {
    let needed = (real.0 / space.0).max(real.1 / space.1);
    [1.0, 2.0, 2.5, 4.0, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0, 100.0]
        .into_iter()
        .find(|n| *n >= needed)
        .unwrap_or(needed.ceil())
}

/// Legend plates on a mounting page: text height and line pitch on the page, mm (as
/// readable as the tags, whatever the scale), the smallest plate (27 x 8 mm, the plate
/// of a 22 mm command device) and its distance below the device, mm of the enclosure.
const LEGEND_TEXT: f32 = 1.6;
const LEGEND_LINE: f32 = 2.2;
const LEGEND_PLATE: (f32, f32) = (27.0, 8.0);
const LEGEND_GAP: f32 = 2.0;

/// The legend plates under the devices of a face whose device has a legend plate text
/// ([`legend_lines`]): a frame at least the size of the plate, its text at the height of
/// the page.
fn draw_legend_plates(d: &mut dyn Draw, prj: &Project, e: &Enclosure, face: Face, origin: P, k: f32) {
    let m = e.face_offset(face);
    let tf = |x: f32, y: f32| origin + p((x + m.x) * k, (y + m.y) * k);
    for it in e.items.iter().filter(|i| i.face == face && !i.tag.is_empty()) {
        let Some(lines) = legend_lines(prj, it) else {
            continue;
        };
        let widest = lines.iter().map(|l| text_width(l, LEGEND_TEXT)).fold(0.0, f32::max) + 2.0;
        let (w, h) = ((LEGEND_PLATE.0 * k).max(widest), (LEGEND_PLATE.1 * k).max(LEGEND_LINE * lines.len() as f32 + 0.6));
        let top = tf(it.x + it.w / 2.0, it.y + it.h + LEGEND_GAP);
        d.rect(top - p(w / 2.0, 0.0), top + p(w / 2.0, h), 0.18, Ink::Frame, false);
        let first = top.y + (h - LEGEND_LINE * lines.len() as f32) / 2.0 + LEGEND_LINE / 2.0;
        for (n, l) in lines.iter().enumerate() {
            d.text(p(top.x, first + n as f32 * LEGEND_LINE), l, LEGEND_TEXT, Anchor::Center, VAnchor::Middle, Ink::Text);
        }
    }
}

/// The part of a face shown when a mounting page shows it alone, in the coordinates of
/// its view: its devices with room for their legend plates, its rails, ducts and busbars
/// with their labels, and 40 mm around them, within the face (accessories such as a
/// handle or a louvre may lie outside); the whole face when it carries no device.
fn face_window(prj: &Project, e: &Enclosure, face: Face) -> R {
    let (vw, vh) = e.view_size(face);
    let m = e.face_offset(face);
    let mut r: Option<R> = None;
    for it in e.items.iter().filter(|i| i.face == face && i.kind == ItemKind::Device) {
        let below = legend_lines(prj, it).map_or(0.0, |l| LEGEND_GAP + (LEGEND_PLATE.1 * l.len() as f32).max(LEGEND_PLATE.1));
        let b = R::from_points(p(it.x + m.x, it.y + m.y), p(it.x + m.x + it.w, it.y + m.y + it.h + below));
        r = Some(r.map_or(b, |mut r| {
            r.extend(b.min);
            r.extend(b.max);
            r
        }));
    }
    let Some(mut r) = r else {
        return R::from_points(p(0.0, 0.0), p(vw, vh));
    };
    // The ducts behind a door are only drawn dashed in its front view, without a label.
    for it in e.items.iter().filter(|i| i.face == face && i.kind.is_profile() && !(i.kind == ItemKind::Duct && face == Face::Door)) {
        r.extend(p(it.x + m.x, it.y + m.y));
        r.extend(p(it.x + m.x + it.w, it.y + m.y + it.h));
        // The label of a full one stands beside its end.
        if let Some((t, label, size)) = profile_label_place(e, it, 1.0) {
            let half = text_width(&label, size) / 2.0;
            for t in [t - half, t + half] {
                r.extend(if it.horizontal() { p(t + m.x, it.y + m.y) } else { p(it.x + m.x, t + m.y) });
            }
        }
    }
    R::from_points(p((r.min.x - 40.0).max(0.0), (r.min.y - 40.0).max(0.0)), p((r.max.x + 40.0).min(vw), (r.max.y + 40.0).min(vh)))
}

/// Draws only what lies inside `r` (a window onto a larger view): lines and areas that
/// cross its edge, such as a rail longer than its devices, are cut there; circles and
/// texts show when they lie inside.
struct Window<'a> {
    d: &'a mut dyn Draw,
    r: R,
}

impl Window<'_> {
    fn holds(&self, q: P) -> bool {
        q.x >= self.r.min.x - 0.01 && q.x <= self.r.max.x + 0.01 && q.y >= self.r.min.y - 0.01 && q.y <= self.r.max.y + 0.01
    }

    /// The part of a filled outline inside the window, cut at one edge after the other.
    fn cut(&self, pts: &[P]) -> Vec<P> {
        let r = self.r;
        // How far a point lies inside each edge.
        let edges: [&dyn Fn(P) -> f32; 4] = [&|q| q.x - r.min.x, &|q| r.max.x - q.x, &|q| q.y - r.min.y, &|q| r.max.y - q.y];
        let mut out = pts.to_vec();
        for inside in edges {
            let from = std::mem::take(&mut out);
            for (i, b) in from.iter().enumerate() {
                let a = from[(i + from.len() - 1) % from.len()];
                let (da, db) = (inside(a), inside(*b));
                if (da < 0.0) != (db < 0.0) {
                    let t = da / (da - db);
                    out.push(p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                }
                if db >= 0.0 {
                    out.push(*b);
                }
            }
        }
        out
    }
}

impl Draw for Window<'_> {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        if let Some((a, b)) = self.r.clip(a, b) {
            self.d.line(a, b, width, ink, dashed);
        }
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        if pts.iter().all(|q| self.holds(*q)) {
            self.d.poly(pts, closed, width, ink, fill);
        } else if fill {
            let cut = self.cut(pts);
            if cut.len() > 2 {
                self.d.poly(&cut, true, width, ink, true);
            }
        } else {
            for s in pts.windows(2) {
                self.line(s[0], s[1], width, ink, false);
            }
            if let (true, [first, .., last]) = (closed, pts) {
                self.line(*last, *first, width, ink, false);
            }
        }
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        if self.holds(c + p(-r, -r)) && self.holds(c + p(r, r)) {
            self.d.circle(c, r, width, ink, fill);
        }
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        if self.holds(pos) {
            self.d.text(pos, text, size, h, v, ink);
        }
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        if self.holds(pos) {
            self.d.styled_text(pos, text, style, ink);
        }
    }
    fn image(&mut self, img: &ImageItem) {
        if self.holds(img.a) && self.holds(img.b) {
            self.d.image(img);
        }
    }
    fn measure(&self, part: &str, text: &str, size: f32) -> f32 {
        self.d.measure(part, text, size)
    }
    fn group(&mut self, ink: Ink) {
        self.d.group(ink);
    }
    fn layer(&mut self, name: Option<&str>) {
        self.d.layer(name);
    }
    fn item(&mut self, id: Option<u64>) {
        self.d.item(id);
    }
}

/// The lines of the legend plate text of the device of an item (`device.legend`, lines
/// separated by `|` or a line break); none: no plate.
fn legend_lines(prj: &Project, it: &PanelItem) -> Option<Vec<String>> {
    let text = prj.device_own(&it.tag, "device.legend").filter(|t| !t.trim().is_empty())?;
    Some(text.split(['|', '\n']).map(|l| l.trim().to_string()).collect())
}

fn draw_mounting_page(d: &mut dyn Draw, prj: &Project, id: u64, only: Option<Face>, frame: &crate::frame::PlotFrame) {
    let Some(e) = prj.layout.enclosures.iter().find(|e| e.id == id) else {
        let msg = tr("Enclosure not found - choose another one in the page properties");
        d.text(frame.area().min + p(15.0, 25.0), msg, 4.0, Anchor::Left, VAnchor::Middle, Ink::Error);
        return;
    };
    let a = frame.area();
    let (x0, y0, x1, y1) = (a.min.x + 25.0, a.min.y + 12.0, a.max.x - 15.0, a.max.y - 22.0);
    // The mounting plate, then every other face that carries items (door, walls, roof,
    // bottom) side by side at one scale.
    // The face the page is set to shows alone.
    let faces: Vec<Face> = match only {
        Some(f) => vec![f],
        None => std::iter::once(Face::Plate).chain(Face::ALL.into_iter().chain(panel::plane_faces(e)).filter(|f| *f != Face::Plate && e.items.iter().any(|i| i.face == *f))).collect(),
    };
    let gap = e.width * 0.25;
    // A face alone shows only the part its items take ([`face_window`]): the rest of a
    // tall door would make its devices and legend plates too small to read.
    let window = only.map(|f| face_window(prj, e, f));
    let sizes: Vec<(f32, f32)> = match window {
        Some(w) => vec![(w.width(), w.height())],
        None => faces.iter().map(|f| e.view_size(*f)).collect(),
    };
    let total_w = sizes.iter().map(|s| s.0).sum::<f32>() + gap * (faces.len() - 1) as f32;
    let total_h = sizes.iter().map(|s| s.1).fold(0.0, f32::max);
    // The tags that do not fit their devices are numbered and listed in a legend at the
    // right; the legend takes room from the views, which can make more tags too wide.
    // At most 8 columns, and the views keep 50 mm.
    let legend_rows = (((y1 - y0 - 8.0) / TAG_LEGEND_ROW) as usize).max(1);
    let most_columns = (((x1 - x0 - 50.0) / TAG_LEGEND_COLUMN).max(0.0) as usize).min(8);
    let mut columns = 0;
    let (n, numbers, legend) = loop {
        let width = (x1 - x0) - columns as f32 * TAG_LEGEND_COLUMN;
        let n = drawing_scale((total_w, total_h), (width, y1 - y0));
        let (numbers, legend) = numbered_tags(prj, e, &faces, 1.0 / n);
        let needed = legend.len().div_ceil(legend_rows).min(most_columns);
        if needed <= columns {
            break (n, numbers, legend);
        }
        columns = needed;
    };
    let views_x1 = x1 - columns as f32 * TAG_LEGEND_COLUMN;
    let k = 1.0 / n;
    let (w, h) = window.map_or((e.width * k, e.height * k), |r| (r.width() * k, r.height() * k));
    let origin = p(x0 + ((views_x1 - x0) - total_w * k) / 2.0, y0 + ((y1 - y0) - total_h * k) / 2.0);
    let tags = PageTags::page(Some(&numbers));
    if !legend.is_empty() && columns > 0 {
        draw_tag_legend(d, &legend, p(views_x1 + 4.0, y0), legend_rows, columns);
    }
    let mut x = origin.x;
    for (f, (fw, _)) in faces.iter().zip(&sizes) {
        let o = p(x, origin.y);
        if faces.len() > 1 || window.is_some() {
            let title = if *f == Face::Door { tr("Door (front view)").to_string() } else { e.face_title(*f) };
            d.text(p(o.x + fw * k / 2.0, o.y - 3.0), &title, 3.0, Anchor::Center, VAnchor::Bottom, Ink::Text);
        }
        if let Some(r) = window {
            // Only what lies inside the window, which is drawn dashed.
            let (from, to) = (o, o + p(r.width() * k, r.height() * k));
            let shifted = o - p(r.min.x * k, r.min.y * k);
            let mut inside = Window { d, r: R::from_points(from, to) };
            draw_enclosure_tagged(&mut inside, e, *f, false, shifted, k, &BTreeSet::new(), &BTreeSet::new(), prj, &tags);
            // The plates keep their text height, so at a small scale they may reach over the edge.
            draw_legend_plates(d, prj, e, *f, shifted, k);
            for (a, b) in [(from, p(to.x, from.y)), (p(to.x, from.y), to), (to, p(from.x, to.y)), (p(from.x, to.y), from)] {
                d.line(a, b, 0.25, Ink::Frame, true);
            }
            x += (fw + gap) * k;
            continue;
        }
        draw_enclosure_tagged(d, e, *f, false, o, k, &BTreeSet::new(), &BTreeSet::new(), prj, &tags);
        x += (fw + gap) * k;
    }
    // Dimensions
    let bottom = origin.y + h + 6.0;
    d.line(p(origin.x, bottom), p(origin.x + w, bottom), 0.18, Ink::Frame, false);
    for x in [origin.x, origin.x + w] {
        d.line(p(x, bottom - 2.0), p(x, bottom + 2.0), 0.18, Ink::Frame, false);
    }
    d.text(p(origin.x + w / 2.0, bottom - 1.5), &format!("{:.0}", window.map_or(e.width, |r| r.width())), 2.5, Anchor::Center, VAnchor::Bottom, Ink::Text);
    let left = origin.x - 6.0;
    d.line(p(left, origin.y), p(left, origin.y + h), 0.18, Ink::Frame, false);
    for y in [origin.y, origin.y + h] {
        d.line(p(left - 2.0, y), p(left + 2.0, y), 0.18, Ink::Frame, false);
    }
    d.text(p(left - 1.5, origin.y + h / 2.0), &format!("{:.0}", window.map_or(e.height, |r| r.height())), 2.5, Anchor::Right, VAnchor::Middle, Ink::Text);
    let caption = format!("{}  {}  -  {:.0} x {:.0} x {:.0} mm  -  {}", e.name, e.part, e.width, e.height, e.depth, tr_fmt!("Scale 1:{}", n));
    d.text(p(x0, a.max.y - 8.0), &caption, 3.0, Anchor::Left, VAnchor::Middle, Ink::Text);
}

#[cfg(test)]
mod tests;
