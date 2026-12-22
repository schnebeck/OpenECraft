//! The texts of the symbols and wires of a page as one layer of text fields, whatever form
//! the project keeps them in: the tag block, the placed properties, the connection point
//! designations, the name and cross reference of an interruption point, the contact image,
//! the placed labels of a wire and its cable core texts. A field is found with its area,
//! moved, turned, given a box width and formatted here, so that the text mode of the editor
//! and every other front end change them in one place. [`panel`] does the same for the labels
//! of the items of a layout view.

use crate::geom::{p, P, R};
use crate::index::Index;
use crate::model::wiring::WireLabelKind;
use crate::model::*;
use crate::netlist::Netlist;
use crate::render::readability::baseline_of;
use crate::render::{self, CoreLabel, CoreText, IntrText, TextStyle};
use crate::symbols::{Anchor, SymbolDef};
use openecraft_i18n::{tr, tr_fmt};
use std::collections::BTreeSet;

pub mod form;
pub mod panel;
pub mod plant;
pub mod room;
pub mod symbol;

/// Which text of its symbol or wire a field is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKey {
    /// The tag block of a symbol.
    Tag,
    /// A placed property (index in [`SymbolInst::props`]).
    Prop(usize),
    /// The designation of a connection point (pin index).
    Pin(usize),
    /// The designation of the only connection point of a symbol.
    OnlyPin,
    /// Name or cross reference of an interruption point.
    Intr(IntrText),
    /// The contact image of a coil or another main function.
    ContactImage,
    /// A text the graphics of the symbol write from its device, like the number of a terminal
    /// (index in [`render::symbol_fields::symbol_fields`]).
    Symbol(usize),
    /// A placed label of a wire (index in [`Wire::labels`]).
    Label(usize),
    /// A cable core text of a wire.
    Core(CoreText),
    /// The label of an item of a layout view (see [`panel`]).
    ItemLabel,
    /// A text kept as an element of a drawing by itself (see [`symbol`] and [`form`]) or a
    /// name of the plant layout ([`plant`]): the owner tells which.
    Element,
}

/// A text field of a symbol or wire as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    /// The symbol or wire the text belongs to.
    pub owner: u64,
    pub key: FieldKey,
    /// What the field shows, in the language of the user.
    pub name: String,
    pub text: String,
    /// Corners of its area, turned with the text.
    pub corners: [P; 4],
    pub bounds: R,
    /// The field shows no text (none, or hidden).
    pub empty: bool,
    /// The point of the baseline of its first line at the anchor of the text (its start, middle
    /// or end as it is aligned), as it is drawn: what is brought onto the grid. It does not
    /// depend on the letters or on the frame.
    pub baseline: P,
    /// The angle it is drawn at, degrees counter-clockwise.
    pub angle: f32,
}

/// The settings of a field; None where the form the project keeps it in has no such setting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Format {
    /// Text height in mm.
    pub size: Option<f32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub anchor: Option<Anchor>,
    /// Degrees, counter-clockwise.
    pub angle: Option<f32>,
    pub layer: Option<String>,
    /// Width of the text box in mm, the text wraps at it; 0 = as wide as the text.
    pub width: Option<f32>,
}

/// Where a field is, as it is moved: its offset (in the form the project keeps) and, for a
/// connection point designation, the side it is on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Origin {
    pub offset: P,
    pub side: Option<LabelSide>,
}

fn rect_corners(r: R) -> [P; 4] {
    [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)]
}

fn field(owner: u64, key: FieldKey, name: String, text: String, corners: [P; 4], empty: bool, (baseline, angle): (P, f32)) -> TextField {
    let mut bounds = R::nothing();
    for q in corners {
        bounds.extend(q);
    }
    TextField { owner, key, name, text, corners, bounds, empty, baseline, angle }
}

/// The name of a placed label of a wire.
pub fn label_name(kind: WireLabelKind) -> &'static str {
    match kind {
        WireLabelKind::Core => tr("Core"),
        WireLabelKind::Cable => tr("Cable"),
        WireLabelKind::Number => tr("Wire number"),
        WireLabelKind::Color => tr("Colour"),
        WireLabelKind::CrossSection => tr("Cross-section"),
        WireLabelKind::Unknown => tr("Unknown"),
    }
}

/// The text fields of the symbols and wires `owners` of page `page_i`, also the empty ones
/// (placed properties and wire labels without a value), in reading order. `nets` are the two
/// netlists of the analysis, `cores` the cable core texts of the page.
pub fn fields(prj: &Project, idx: &Index, nets: (&Netlist, &Netlist), page_i: usize, owners: &BTreeSet<u64>, cores: &[CoreLabel]) -> Vec<TextField> {
    let page = &prj.pages[page_i];
    let mut out = Vec::new();
    for s in page.symbols.iter().filter(|s| owners.contains(&s.id)) {
        let def = prj.symbol(&s.sym);
        symbol_fields(prj, idx, page_i, s, def.as_deref(), &mut out);
    }
    for l in render::all_wire_labels(prj, nets, page_i, Some(owners)) {
        let kind = page.wires.iter().find(|w| w.id == l.wire).map_or(WireLabelKind::Unknown, |w| w.labels[l.index].kind);
        let base = baseline_of(l.lines.first().map_or(l.pos, |x| x.0), &l.style);
        out.push(field(l.wire, FieldKey::Label(l.index), label_name(kind).to_string(), l.text.clone(), l.corners(), !l.visible, base));
    }
    for c in cores.iter().filter(|c| owners.contains(&c.wire)) {
        let name = match c.which {
            CoreText::Core => tr("Core"),
            CoreText::Cable => tr("Cable"),
        };
        let base = baseline_of(c.pos, &TextStyle::plain(render::SMALL_SIZE, c.anchor, c.v));
        out.push(field(c.wire, FieldKey::Core(c.which), name.to_string(), c.text.clone(), rect_corners(c.bounds), c.text.is_empty(), base));
    }
    reading_order(&mut out);
    out
}

fn symbol_fields(prj: &Project, idx: &Index, page_i: usize, s: &SymbolInst, def: Option<&SymbolDef>, out: &mut Vec<TextField>) {
    let boxes = render::props_bounds(prj, page_i, s, def);
    let placed = crate::props::layout::layout(prj, page_i, s, def);
    for (i, pp) in s.props.iter().enumerate() {
        let name = crate::properties::valid_key(prj, &pp.key).map_or_else(|| pp.key.clone(), |d| d.title_of(&pp.key));
        match placed.get(i).and_then(Option::as_ref) {
            Some(pl) => {
                let text = pl.lines.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
                let base = baseline_of(pl.lines.first().map_or(pl.anchor, |x| x.0), &pl.style);
                out.push(field(s.id, FieldKey::Prop(i), name, text, pl.corners, !pl.visible, base));
            }
            None => {
                let base = baseline_of(s.pos + pp.offset, &TextStyle::plain(pp.size, pp.anchor, VAnchor::Middle));
                out.push(field(s.id, FieldKey::Prop(i), name, String::new(), rect_corners(boxes[i]), false, base));
            }
        }
    }
    let Some(def) = def else { return };
    if let Some(c) = render::tag_block_corners(prj, idx, page_i, def, s) {
        out.push(field(s.id, FieldKey::Tag, tr("Device tag").to_string(), s.tag.clone(), c, false, render::tag_block_baseline(prj, idx, page_i, def, s)));
    }
    for l in render::pin_label_places(prj, idx, page_i, def, s) {
        let key = if def.pins.len() == 1 { FieldKey::OnlyPin } else { FieldKey::Pin(l.pin) };
        let style = render::pin_text_style(s, l.anchor, l.v);
        // The letters as the exports draw them; an empty designation its estimated place.
        let corners = if l.text.is_empty() { rect_corners(l.bounds) } else { render::readability::text_corners(l.pos, &l.text, &style) };
        out.push(field(s.id, key, tr_fmt!("Connection point {}", l.text), l.text.clone(), corners, l.text.is_empty(), baseline_of(l.pos, &style)));
    }
    for (t, r) in render::interruption_text_bounds(prj, idx, page_i, def, s) {
        let name = match t {
            IntrText::Label => tr("Name"),
            IntrText::Xref => tr("Cross reference"),
        };
        let place = intr_place(def, s, t);
        let base = baseline_of(s.pos + place.offset, &render::interruption_text_style(def, t, place));
        out.push(field(s.id, FieldKey::Intr(t), name.to_string(), String::new(), rect_corners(r), false, base));
    }
    for (i, f) in render::symbol_fields::symbol_fields(prj, page_i, def, s).into_iter().enumerate() {
        let corners = render::readability::drawn_frame(|d| render::symbol_fields::draw(d, (f.pos, f.style), &f.text, render::Ink::Text));
        let name = symbol::field_name(f.kind);
        out.push(field(s.id, FieldKey::Symbol(i), name, f.text, corners.unwrap_or_else(|| render::readability::empty_frame(f.pos, &f.style)), corners.is_none(), baseline_of(f.pos, &f.style)));
    }
    if let Some(c) = render::contact_image(prj, idx, page_i, def, s) {
        let base = render::contact_image_baseline(prj, s, &c).unwrap_or((c.origin, 0.0));
        out.push(field(s.id, FieldKey::ContactImage, tr("Contact image").to_string(), String::new(), rect_corners(c.bounds()), false, base));
    }
}

/// Sorts fields in reading order: rows of 2 mm from the top, each from left to right.
pub fn reading_order(fields: &mut [TextField]) {
    let row = |f: &TextField| (f.bounds.min.y / 2.0).floor() as i64;
    fields.sort_by(|a, b| row(a).cmp(&row(b)).then(a.bounds.min.x.total_cmp(&b.bounds.min.x)));
}

/// The place of a field before it is moved: the offset it has in the form the project keeps,
/// the one it is drawn at where it was placed automatically. `cores`: the cable core texts of
/// the page.
pub fn origin(prj: &Project, idx: &Index, page_i: usize, owner: u64, key: FieldKey, cores: &[CoreLabel]) -> Origin {
    let page = &prj.pages[page_i];
    let offset = |offset| Origin { offset, side: None };
    if let FieldKey::Core(which) = key {
        return offset(cores.iter().find(|l| l.wire == owner && l.which == which).map(|l| l.offset).unwrap_or_default());
    }
    if let FieldKey::Label(i) = key {
        return offset(page.wires.iter().find(|w| w.id == owner).and_then(|w| w.labels.get(i)).map(|l| l.offset).unwrap_or_default());
    }
    let Some(s) = page.symbols.iter().find(|s| s.id == owner) else { return Origin::default() };
    let def = prj.symbol(&s.sym);
    let pin = |i| def.as_deref().and_then(|d| pin_place(prj, idx, page_i, d, s, i));
    match key {
        FieldKey::Prop(i) => offset(s.props.get(i).map(|pp| pp.offset).unwrap_or_default()),
        FieldKey::Tag => offset(s.tag_offset.unwrap_or_else(|| def.as_deref().and_then(|d| render::tag_block_bounds(prj, idx, page_i, d, s)).map(|r| r.min - s.pos).unwrap_or_default())),
        FieldKey::Pin(i) => pin(i).map_or_else(Origin::default, |l| Origin { offset: l.shift, side: Some(l.side) }),
        FieldKey::OnlyPin => offset(pin(0).map(|l| l.pos - s.pos - s.pin_text.as_ref().map_or_else(P::default, |a| a.offset)).unwrap_or_default()),
        FieldKey::Intr(t) => offset(def.as_deref().map(|d| intr_place(d, s, t).offset).unwrap_or_default()),
        FieldKey::ContactImage => offset(def.as_deref().and_then(|d| render::contact_image(prj, idx, page_i, d, s)).map(|c| c.origin - s.pos).unwrap_or_default()),
        // In the orientation of the symbol, as it is kept.
        FieldKey::Symbol(i) => offset(def.as_deref().and_then(|d| symbol_field(prj, page_i, d, s, i)).map(|f| (f.pos - s.pos).untransform(s.rot, s.mirror)).unwrap_or_default()),
        FieldKey::Label(_) | FieldKey::Core(_) | FieldKey::ItemLabel | FieldKey::Element => Origin::default(),
    }
}

/// Where the designation of pin `i` of a placed symbol is drawn.
fn pin_place(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, s: &SymbolInst, i: usize) -> Option<render::PinLabelPlace> {
    let head = render::stack_head(def, s, i);
    render::pin_label_places(prj, idx, page_i, def, s).into_iter().find(|l| l.pin == head)
}

/// Text `i` of the graphics of a placed symbol, as it is drawn.
fn symbol_field(prj: &Project, page_i: usize, def: &SymbolDef, s: &SymbolInst, i: usize) -> Option<render::symbol_fields::SymbolField> {
    render::symbol_fields::symbol_fields(prj, page_i, def, s).into_iter().nth(i)
}

/// Changes what is set at the placed symbol `owner` for text `i` of its graphics: every change
/// of it goes through here. Nothing left set: the symbol gives it all again. A setting that is as the
/// symbol gives it stays until [`drop_given`].
pub fn edit_symbol_field(prj: &mut Project, page_i: usize, owner: u64, i: usize, edit: impl FnOnce(&mut TextSettings)) {
    let Some(s) = prj.pages[page_i].symbols.iter().find(|s| s.id == owner) else { return };
    let Some(field) = prj.symbol(&s.sym).and_then(|d| symbol_field(prj, page_i, &d, s, i)) else { return };
    let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return };
    let mut t = s.user_defined.texts.remove(&field.key).unwrap_or_default();
    edit(&mut t);
    if t != TextSettings::default() {
        s.user_defined.texts.insert(field.key, t);
    }
}

/// The user defined settings of the symbols `owners` without those that are as the symbol gives
/// them anyway: the index of the page, the symbol and what stays, for each that has some to drop.
fn without_given(prj: &Project, owners: &BTreeSet<u64>) -> Vec<(usize, u64, UserDefined)> {
    let mut out = Vec::new();
    for (page_i, page) in prj.pages.iter().enumerate().filter(|(_, pg)| pg.is_editable()) {
        for s in page.symbols.iter().filter(|s| owners.contains(&s.id) && !s.user_defined.is_empty()) {
            let Some(def) = prj.symbol(&s.sym) else { continue };
            let mut kept = s.user_defined.clone();
            for f in render::symbol_fields::symbol_fields(prj, page_i, &def, s) {
                if let Some(t) = kept.texts.get_mut(&f.key) {
                    f.drop_given(s, t);
                }
            }
            kept.texts.retain(|_, t| *t != TextSettings::default());
            if kept != s.user_defined {
                out.push((page_i, s.id, kept));
            }
        }
    }
    out
}

/// Whether [`drop_given`] has something to drop.
pub fn has_given(prj: &Project, owners: &BTreeSet<u64>) -> bool {
    !without_given(prj, owners).is_empty()
}

/// Ends the work on the texts of the symbols `owners`: what is set there as the symbol gives it
/// anyway is not user defined any more. Nothing is drawn differently.
pub fn drop_given(prj: &mut Project, owners: &BTreeSet<u64>) {
    for (page_i, id, kept) in without_given(prj, owners) {
        if let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == id) {
            s.user_defined = kept;
        }
    }
}

/// Gives the symbols `to` the settings of the texts of the symbol `from` on page `page_i`: places,
/// heights, style, alignment, angles and box widths, those that are not set included, so that they
/// look alike; what the texts say stays. Only the symbols of the same symbol definition take them.
/// Places go along with the orientation of the symbol, angles stay those of the page. Returns how
/// many objects of `to` were left as they are because they are something else.
pub fn copy_settings(prj: &mut Project, page_i: usize, from: u64, to: &BTreeSet<u64>) -> usize {
    let others = to.iter().filter(|id| **id != from).count();
    let Some(src) = prj.pages[page_i].symbols.iter().find(|s| s.id == from).cloned() else { return others };
    // The middle of each text, relative to the symbol: a place kept on the page is turned by it, so
    // that the text comes to lie on the same side of a turned symbol without being turned itself.
    let middles: Vec<(FieldKey, P)> = page_fields(prj, page_i, Some(&BTreeSet::from([from]))).into_iter().map(|f| (f.key, f.bounds.center() - src.pos)).collect();
    let mut taken = 0;
    for s in prj.pages[page_i].symbols.iter_mut().filter(|s| s.id != from && to.contains(&s.id) && s.sym == src.sym) {
        let (rot, mirror) = (s.rot, s.mirror);
        let place = |key: FieldKey, at: P| match middles.iter().find(|(k, _)| *k == key) {
            Some((_, m)) if (rot, mirror) != (src.rot, src.mirror) => at + (m.untransform(src.rot, src.mirror).transform(rot, mirror) - *m),
            _ => at,
        };
        let placed = |key: FieldKey, t: Option<TextPlace>| t.map(|t| TextPlace { offset: place(key, t.offset), ..t });
        s.user_defined.texts = src.user_defined.texts.clone();
        s.tag_offset = src.tag_offset.map(|o| place(FieldKey::Tag, o));
        s.tag_text = src.tag_text.clone();
        s.pin_placements = src.pin_placements.clone();
        s.pin_label = src.pin_label.map(|l| PinLabel { offset: place(FieldKey::OnlyPin, l.offset), ..l });
        s.pin_text = src.pin_text.clone();
        s.label_place = placed(FieldKey::Intr(IntrText::Label), src.label_place);
        s.xref_place = placed(FieldKey::Intr(IntrText::Xref), src.xref_place);
        s.contact_image_offset = src.contact_image_offset.map(|o| place(FieldKey::ContactImage, o));
        s.contact_text = src.contact_text.clone();
        for (i, pp) in src.props.iter().enumerate() {
            if let Some(x) = s.props.iter_mut().find(|x| x.key == pp.key) {
                *x = PlacedProp { offset: place(FieldKey::Prop(i), pp.offset), ..pp.clone() };
            }
        }
        taken += 1;
    }
    others - taken
}

/// Current place of the name or the cross reference of an interruption point.
fn intr_place(def: &SymbolDef, s: &SymbolInst, t: IntrText) -> TextPlace {
    let (label, xref) = render::interruption_places(def, s);
    if t == IntrText::Label { label } else { xref }
}

/// Moves a field by `delta` from its place `from` ([`origin`]).
pub fn place(prj: &mut Project, idx: &Index, page_i: usize, owner: u64, key: FieldKey, from: Origin, delta: P) {
    let to = from.offset + delta;
    let anchor = match key {
        FieldKey::OnlyPin => prj.pages[page_i].symbols.iter().find(|s| s.id == owner).and_then(|s| prj.symbol(&s.sym).and_then(|d| pin_place(prj, idx, page_i, &d, s, 0))).map(|l| l.anchor),
        _ => None,
    };
    let symbols = prj.symbol_table();
    match key {
        FieldKey::Label(i) => {
            if let Some(l) = wire_mut(prj, page_i, owner).and_then(|w| w.labels.get_mut(i)) {
                l.offset = to;
            }
        }
        FieldKey::Core(which) => {
            if let Some(w) = wire_mut(prj, page_i, owner) {
                *which.offset_mut(w) = Some(to);
            }
        }
        FieldKey::Prop(i) => edit_prop(prj, page_i, owner, i, |pp| pp.offset = to),
        FieldKey::Symbol(i) => {
            let Some(s) = prj.pages[page_i].symbols.iter().find(|s| s.id == owner) else { return };
            let to = from.offset + delta.untransform(s.rot, s.mirror);
            edit_symbol_field(prj, page_i, owner, i, |t| t.offset = Some(to));
        }
        _ => {
            let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return };
            match key {
                FieldKey::Tag => s.tag_offset = Some(to),
                FieldKey::ContactImage => s.contact_image_offset = Some(to),
                FieldKey::Pin(i) => {
                    let offset = from.offset + delta.untransform(s.rot, s.mirror);
                    s.set_pin_placement(i, PinPlacement { side: from.side, offset });
                }
                FieldKey::OnlyPin => s.pin_label = Some(PinLabel { offset: to, anchor: anchor.unwrap_or(Anchor::Left) }),
                FieldKey::Intr(t) => {
                    if let Some(def) = symbols.get(&s.sym) {
                        let place = TextPlace { offset: to, ..intr_place(&def, s, t) };
                        match t {
                            IntrText::Label => s.label_place = Some(place),
                            IntrText::Xref => s.xref_place = Some(place),
                        }
                    }
                }
                FieldKey::Prop(_) | FieldKey::Symbol(_) | FieldKey::Label(_) | FieldKey::Core(_) | FieldKey::ItemLabel | FieldKey::Element => {}
            }
        }
    }
}

fn wire_mut(prj: &mut Project, page_i: usize, id: u64) -> Option<&mut Wire> {
    prj.pages[page_i].wires.iter_mut().find(|w| w.id == id)
}

/// Every change of a placed property text at a symbol goes through here (moving, turning,
/// formatting, resetting it), so that a text changed at one symbol can be told from the
/// arrangement it was taken from.
pub fn edit_prop(prj: &mut Project, page_i: usize, owner: u64, i: usize, edit: impl FnOnce(&mut PlacedProp)) {
    if let Some(pp) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner).and_then(|s| s.props.get_mut(i)) {
        edit(pp);
    }
}

/// The settings of a field the project keeps.
pub fn format_of(prj: &Project, page_i: usize, owner: u64, key: FieldKey) -> Format {
    let page = &prj.pages[page_i];
    if let FieldKey::Label(i) = key {
        let Some(l) = page.wires.iter().find(|w| w.id == owner).and_then(|w| w.labels.get(i)) else { return Format::default() };
        return Format {
            size: Some(l.size),
            bold: Some(l.text.bold),
            italic: Some(l.text.italic),
            anchor: Some(l.anchor),
            angle: Some(l.angle),
            layer: Some(l.text.layer.clone()),
            width: Some(l.width.max(0.0)),
        };
    }
    let Some(s) = page.symbols.iter().find(|s| s.id == owner) else { return Format::default() };
    let arranged = |a: Option<&ArrangedText>, angle: bool| {
        let a = a.cloned().unwrap_or_default();
        Format {
            size: Some(a.height(render::SMALL_SIZE)),
            bold: Some(a.text.bold),
            italic: Some(a.text.italic),
            angle: angle.then_some(a.angle),
            layer: Some(a.text.layer),
            ..Format::default()
        }
    };
    match key {
        FieldKey::Prop(i) => s.props.get(i).map_or_else(Format::default, |pp| Format {
            size: Some(pp.size),
            bold: Some(pp.text.bold),
            italic: Some(pp.text.italic),
            anchor: Some(pp.anchor),
            angle: Some(pp.format.angle),
            layer: Some(pp.text.layer.clone()),
            width: Some(pp.fit.width.max(0.0)),
        }),
        FieldKey::Pin(_) | FieldKey::OnlyPin => arranged(s.pin_text.as_ref(), true),
        // The contact image is drawn upright whatever the angle.
        FieldKey::ContactImage => arranged(s.contact_text.as_ref(), false),
        FieldKey::Intr(t) => {
            let place = prj.symbol(&s.sym).map(|d| intr_place(&d, s, t));
            Format { anchor: place.map(|p| p.anchor), angle: place.map(|p| p.angle), ..Format::default() }
        }
        FieldKey::Tag => {
            let t = s.tag_text.clone().unwrap_or_default();
            Format {
                size: Some(if t.size > 0.0 { t.size } else { render::TAG_SIZE }),
                bold: Some(t.text.bold),
                italic: Some(t.text.italic),
                anchor: Some(t.anchor.unwrap_or_else(|| render::usual_tag_anchor(s))),
                angle: Some(t.angle),
                layer: None,
                width: Some(t.width),
            }
        }
        FieldKey::Symbol(i) => prj.symbol(&s.sym).and_then(|d| symbol_field(prj, page_i, &d, s, i)).map_or_else(Format::default, |f| Format {
            size: Some(f.style.size),
            bold: Some(f.style.bold),
            italic: Some(f.style.italic),
            anchor: Some(f.style.h),
            angle: Some(f.style.angle),
            layer: None,
            width: None,
        }),
        FieldKey::Core(_) | FieldKey::Label(_) | FieldKey::ItemLabel | FieldKey::Element => Format::default(),
    }
}


/// Changes the look of the tag block of symbol `owner` set by hand: every change of it goes
/// through here. Nothing left set: the page writes it as usual again.
pub fn edit_tag_text(prj: &mut Project, page_i: usize, owner: u64, edit: impl FnOnce(&mut TagText)) {
    let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return };
    let mut t = s.tag_text.clone().unwrap_or_default();
    edit(&mut t);
    s.tag_text = Some(t).filter(|t| *t != TagText::default());
}

/// Sets the settings of `f` that are given (and that the field has, [`format_of`]); true when
/// anything changed. The connection point designations of a symbol share their settings.
pub fn set_format(prj: &mut Project, page_i: usize, owner: u64, key: FieldKey, f: &Format) -> bool {
    let before = format_of(prj, page_i, owner, key);
    let set = |text: &mut PropText| {
        if let Some(b) = f.bold {
            text.bold = b;
        }
        if let Some(i) = f.italic {
            text.italic = i;
        }
        if let Some(l) = &f.layer {
            text.layer.clone_from(l);
        }
    };
    match key {
        FieldKey::Label(i) => {
            if let Some(l) = wire_mut(prj, page_i, owner).and_then(|w| w.labels.get_mut(i)) {
                set(&mut l.text);
                l.size = f.size.map_or(l.size, |v| v.max(0.5));
                l.anchor = f.anchor.unwrap_or(l.anchor);
                l.angle = f.angle.map_or(l.angle, normal_angle);
                l.width = f.width.map_or(l.width, |v| v.max(0.0));
            }
        }
        FieldKey::Prop(i) => edit_prop(prj, page_i, owner, i, |pp| {
            set(&mut pp.text);
            pp.size = f.size.map_or(pp.size, |v| v.max(0.5));
            pp.anchor = f.anchor.unwrap_or(pp.anchor);
            pp.format.angle = f.angle.map_or(pp.format.angle, normal_angle);
            pp.fit.width = f.width.map_or(pp.fit.width, |v| v.max(0.0));
        }),
        FieldKey::Pin(_) | FieldKey::OnlyPin | FieldKey::ContactImage => {
            let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return false };
            let entry = if key == FieldKey::ContactImage { &mut s.contact_text } else { &mut s.pin_text };
            let mut a = entry.clone().unwrap_or_default();
            set(&mut a.text);
            a.size = f.size.map_or(a.size, |v| v.max(0.5));
            if key != FieldKey::ContactImage {
                a.angle = f.angle.map_or(a.angle, normal_angle);
            }
            *entry = Some(a).filter(|a| *a != ArrangedText::default());
        }
        FieldKey::Intr(t) => {
            let symbols = prj.symbol_table();
            let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return false };
            let Some(def) = symbols.get(&s.sym) else { return false };
            let mut place = intr_place(&def, s, t);
            place.anchor = f.anchor.unwrap_or(place.anchor);
            place.angle = f.angle.map_or(place.angle, normal_angle);
            match t {
                IntrText::Label => s.label_place = Some(place),
                IntrText::Xref => s.xref_place = Some(place),
            }
        }
        FieldKey::Tag => edit_tag_text(prj, page_i, owner, |t| {
            set(&mut t.text);
            t.text.layer.clear();
            if let Some(v) = f.size {
                t.size = v.max(0.5);
            }
            if let Some(a) = f.anchor {
                t.anchor = Some(a);
            }
            t.angle = f.angle.map_or(t.angle, normal_angle);
            t.width = f.width.map_or(t.width, |v| v.max(0.0));
        }),
        FieldKey::Symbol(i) => edit_symbol_field(prj, page_i, owner, i, |t| {
            t.size = f.size.map(|v| v.max(0.5)).or(t.size);
            t.anchor = f.anchor.or(t.anchor);
            t.angle = f.angle.map(normal_angle).or(t.angle);
            t.bold = f.bold.or(t.bold);
            t.italic = f.italic.or(t.italic);
        }),
        FieldKey::Core(_) | FieldKey::ItemLabel | FieldKey::Element => return false,
    }
    format_of(prj, page_i, owner, key) != before
}

/// An angle in degrees in the range of -180 to 180, whole tenths.
fn normal_angle(a: f32) -> f32 {
    let a = (a + 180.0).rem_euclid(360.0) - 180.0;
    (a * 10.0).round() / 10.0
}

/// Takes a field back to the place and settings it gets automatically: the designations and
/// texts of a symbol to their automatic places, a placed property to the entry of its
/// arrangement (none: it stays), a wire label to the place of a new one. True when anything
/// changed.
pub fn reset(prj: &mut Project, page_i: usize, owner: u64, key: FieldKey) -> bool {
    let symbols = prj.symbol_table();
    let scheme = |s: &SymbolInst, i: usize| {
        let pp = s.props.get(i)?;
        let scheme = crate::props::scheme(prj, &s.scheme)?;
        let mut probe = s.clone();
        crate::props::apply_scheme(&symbols, &mut probe, scheme, &s.scheme);
        probe.props.into_iter().find(|e| e.key == pp.key)
    };
    let page = &prj.pages[page_i];
    let entry = page.symbols.iter().find(|s| s.id == owner).and_then(|s| if let FieldKey::Prop(i) = key { scheme(s, i) } else { None });
    let before = (page.symbols.iter().find(|s| s.id == owner).cloned(), page.wires.iter().find(|w| w.id == owner).cloned());
    match key {
        FieldKey::Label(i) => {
            if let Some(l) = wire_mut(prj, page_i, owner).and_then(|w| w.labels.get_mut(i)) {
                let new = wiring::WireLabel::default();
                *l = wiring::WireLabel { kind: l.kind, along: l.along, color: l.color, ..new };
            }
        }
        FieldKey::Core(which) => {
            if let Some(w) = wire_mut(prj, page_i, owner) {
                *which.offset_mut(w) = None;
            }
        }
        FieldKey::Prop(i) => {
            if let Some(e) = entry {
                edit_prop(prj, page_i, owner, i, |pp| *pp = e);
            }
        }
        FieldKey::Symbol(i) => edit_symbol_field(prj, page_i, owner, i, |t| *t = TextSettings::default()),
        _ => {
            let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return false };
            match key {
                FieldKey::Tag => (s.tag_offset, s.tag_text) = (None, None),
                FieldKey::ContactImage => s.contact_image_offset = None,
                FieldKey::Pin(i) => s.set_pin_placement(i, PinPlacement::default()),
                FieldKey::OnlyPin => s.pin_label = None,
                FieldKey::Intr(IntrText::Label) => s.label_place = None,
                FieldKey::Intr(IntrText::Xref) => s.xref_place = None,
                FieldKey::Prop(_) | FieldKey::Symbol(_) | FieldKey::Label(_) | FieldKey::Core(_) | FieldKey::ItemLabel | FieldKey::Element => {}
            }
        }
    }
    let page = &prj.pages[page_i];
    before != (page.symbols.iter().find(|s| s.id == owner).cloned(), page.wires.iter().find(|w| w.id == owner).cloned())
}

/// The wires of the connection of wire `id` on page `page_i`: the run of wires joined end to
/// end at points where exactly two wire ends meet, no connection point of a symbol and no
/// connection symbol (junction) is. Sorted by id.
pub fn connection_wires(prj: &Project, page_i: usize, id: u64) -> Vec<u64> {
    let page = &prj.pages[page_i];
    let symbols = prj.symbol_table();
    let pins: Vec<P> = page.symbols.iter().filter_map(|s| symbols.get(&s.sym).map(|d| (0..d.pins.len()).map(|i| d.pin_world(i, s.pos, s.rot, s.mirror)).collect::<Vec<_>>())).flatten().collect();
    let joins = |q: P| {
        page.wires.iter().map(|w| usize::from(w.a.same(q)) + usize::from(w.b.same(q))).sum::<usize>() == 2 && !pins.iter().any(|x| x.same(q)) && !page.junctions.iter().any(|j| j.pos.same(q))
    };
    let mut run = BTreeSet::from([id]);
    let mut todo = vec![id];
    while let Some(k) = todo.pop() {
        let Some(w) = page.wires.iter().find(|w| w.id == k) else { continue };
        for q in [w.a, w.b].into_iter().filter(|q| joins(*q)) {
            for o in page.wires.iter().filter(|o| (o.a.same(q) || o.b.same(q)) && run.insert(o.id)) {
                todo.push(o.id);
            }
        }
    }
    run.into_iter().collect()
}

/// The straight wire of the connection of wire `id` whose middle is nearest to `at`, with that
/// middle: the place a wire label at `at` belongs to. Wires bent into a curve are left out
/// (the label's own wire stays when it is the only one).
pub fn label_segment(prj: &Project, page_i: usize, id: u64, at: P) -> Option<(u64, P)> {
    let page = &prj.pages[page_i];
    let run = connection_wires(prj, page_i, id);
    let straight = page.wires.iter().filter(|w| run.contains(&w.id) && w.bend.is_none());
    straight
        .map(|w| (w.id, w.point_at(0.5), crate::geom::dist_to_segment(at, w.a, w.b)))
        .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)))
        .map(|(id, mid, _)| (id, mid))
        .or_else(|| page.wires.iter().find(|w| w.id == id).map(|w| (w.id, w.point_at(0.5))))
}

/// Attaches the placed label `index` of wire `id` to the middle of the straight wire of its
/// connection nearest to where it is ([`label_segment`]), so that its text stays where it is:
/// another wire of the connection takes it over. The wire and index of the label afterwards.
pub fn reattach_label(prj: &mut Project, page_i: usize, id: u64, index: usize) -> Option<(u64, usize)> {
    let page = &prj.pages[page_i];
    let w = page.wires.iter().find(|w| w.id == id)?;
    let label = w.labels.get(index)?.clone();
    let at = label.position(w);
    let (target, mid) = label_segment(prj, page_i, id, at)?;
    let moved = wiring::WireLabel { along: 0.5, offset: at - mid, ..label.clone() };
    if target == id {
        if moved != label {
            wire_mut(prj, page_i, id)?.labels[index] = moved;
        }
        return Some((id, index));
    }
    wire_mut(prj, page_i, id)?.labels.remove(index);
    let to = wire_mut(prj, page_i, target)?;
    to.labels.push(moved);
    Some((target, to.labels.len() - 1))
}

/// Whether text typed into a field is kept: a placed property of a value the symbol's object
/// holds, a label of the core, cable, colour or cross-section of a wire.
pub fn takes_text(prj: &Project, page_i: usize, owner: u64, key: FieldKey) -> bool {
    let page = &prj.pages[page_i];
    match key {
        FieldKey::Prop(i) => page.symbols.iter().find(|s| s.id == owner).and_then(|s| s.props.get(i).map(|pp| (s, pp))).is_some_and(|(s, pp)| prop_object(prj, page_i, s, &pp.key).is_some()),
        FieldKey::Label(i) => page.wires.iter().find(|w| w.id == owner).and_then(|w| w.labels.get(i)).is_some_and(|l| matches!(l.kind, WireLabelKind::Core | WireLabelKind::Cable | WireLabelKind::Color | WireLabelKind::CrossSection)),
        _ => false,
    }
}

fn prop_object(prj: &Project, page_i: usize, s: &SymbolInst, key: &str) -> Option<crate::properties::Object> {
    let d = crate::properties::valid_key(prj, key)?;
    if !d.editable() {
        return None;
    }
    let kinds = if d.kinds.is_empty() { std::slice::from_ref(&d.class) } else { &d.kinds[..] };
    kinds.iter().find_map(|c| crate::properties::object_at_symbol(prj, page_i, s, *c))
}

/// The value a field takes text into, as typed (not as shown with its unit or name).
pub fn value_of(prj: &Project, page_i: usize, owner: u64, key: FieldKey) -> String {
    let page = &prj.pages[page_i];
    match key {
        FieldKey::Prop(i) => page.symbols.iter().find(|s| s.id == owner).and_then(|s| s.props.get(i).map(|pp| (s, pp))).and_then(|(s, pp)| Some(crate::properties::get(prj, &prop_object(prj, page_i, s, &pp.key)?, &pp.key))).unwrap_or_default(),
        FieldKey::Label(i) => page.wires.iter().find(|w| w.id == owner).and_then(|w| w.labels.get(i).map(|l| l.text(w).to_string())).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Writes text typed into a field ([`takes_text`]): the value of the property, the core,
/// cable, colour or cross-section of the wire.
pub fn set_text(prj: &mut Project, page_i: usize, owner: u64, key: FieldKey, text: &str) -> Result<(), String> {
    match key {
        FieldKey::Prop(i) => {
            let page = &prj.pages[page_i];
            let s = page.symbols.iter().find(|s| s.id == owner).ok_or_else(|| tr("The symbol is gone").to_string())?;
            let pp = s.props.get(i).ok_or_else(|| tr("The text is gone").to_string())?;
            let key = pp.key.clone();
            let obj = prop_object(prj, page_i, s, &key).ok_or_else(|| tr("This text cannot be typed into").to_string())?;
            crate::tables::set_property(prj, &obj, &key, text)
        }
        FieldKey::Label(i) => {
            let w = wire_mut(prj, page_i, owner).ok_or_else(|| tr("The wire is gone").to_string())?;
            let kind = w.labels.get(i).map(|l| l.kind).ok_or_else(|| tr("The text is gone").to_string())?;
            let value = text.trim().to_string();
            match kind {
                WireLabelKind::Core => w.core = value,
                WireLabelKind::Cable => w.set_cable(value),
                WireLabelKind::Color => w.color = value,
                WireLabelKind::CrossSection => w.cross_section = value,
                _ => return Err(tr("This text cannot be typed into").to_string()),
            }
            Ok(())
        }
        _ => Err(tr("This text cannot be typed into").to_string()),
    }
}


/// The fields of the objects of text mode as they were when it began (or when an object was
/// added to it), so that Discard takes a field back there.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    page: usize,
    symbols: Vec<SymbolInst>,
    wires: Vec<Wire>,
    /// The names of the texts of the graphics of each symbol.
    symbol_keys: Vec<(u64, Vec<String>)>,
    /// The texts of the fields that take one.
    values: Vec<(u64, FieldKey, String)>,
}

impl Snapshot {
    /// Keeps the symbols and wires `owners` of page `page_i` (another page: none are kept).
    pub fn take(prj: &Project, page_i: usize, owners: &BTreeSet<u64>) -> Snapshot {
        let mut snap = Snapshot { page: page_i, ..Snapshot::default() };
        snap.add(prj, page_i, owners);
        snap
    }

    /// Keeps further objects as they are now; those kept already stay as they were.
    pub fn add(&mut self, prj: &Project, page_i: usize, owners: &BTreeSet<u64>) {
        if page_i != self.page {
            return;
        }
        let page = &prj.pages[page_i];
        let kept: BTreeSet<u64> = self.symbols.iter().map(|s| s.id).chain(self.wires.iter().map(|w| w.id)).collect();
        for s in page.symbols.iter().filter(|s| owners.contains(&s.id) && !kept.contains(&s.id)) {
            for i in 0..s.props.len() {
                self.values.push((s.id, FieldKey::Prop(i), value_of(prj, page_i, s.id, FieldKey::Prop(i))));
            }
            let keys = prj.symbol(&s.sym).map(|d| render::symbol_fields::symbol_fields(prj, page_i, &d, s).into_iter().map(|f| f.key).collect());
            self.symbol_keys.push((s.id, keys.unwrap_or_default()));
            self.symbols.push(s.clone());
        }
        for w in page.wires.iter().filter(|w| owners.contains(&w.id) && !kept.contains(&w.id)) {
            self.wires.push(w.clone());
        }
    }

    /// The field as it was kept: its place and look in the form the project keeps them.
    fn kept(&self, owner: u64, key: FieldKey) -> Option<Kept> {
        if let Some(w) = self.wires.iter().find(|w| w.id == owner) {
            return Some(match key {
                FieldKey::Label(i) => Kept::Label(w.labels.get(i).cloned()),
                FieldKey::Core(which) => Kept::Core(which.offset(w)),
                _ => return None,
            });
        }
        let s = self.symbols.iter().find(|s| s.id == owner)?;
        let value = || self.values.iter().find(|(o, k, _)| *o == owner && *k == key).map(|v| v.2.clone());
        Some(match key {
            FieldKey::Tag => Kept::Tag(s.tag_offset, s.tag_text.clone()),
            FieldKey::Prop(i) => Kept::Prop(s.props.get(i).cloned(), value()),
            FieldKey::Pin(i) => Kept::Pin(s.pin_placements.get(i).cloned().unwrap_or_default(), s.pin_text.clone()),
            FieldKey::OnlyPin => Kept::OnlyPin(s.pin_label, s.pin_text.clone()),
            FieldKey::Intr(IntrText::Label) => Kept::Intr(s.label_place),
            FieldKey::Intr(IntrText::Xref) => Kept::Intr(s.xref_place),
            FieldKey::ContactImage => Kept::Contact(s.contact_image_offset, s.contact_text.clone()),
            FieldKey::Symbol(i) => Kept::Symbol(self.symbol_keys.iter().find(|(o, _)| *o == owner).and_then(|(_, keys)| keys.get(i)).and_then(|k| s.user_defined.texts.get(k)).cloned().unwrap_or_default()),
            _ => return None,
        })
    }

    /// The field is no longer as it was kept (false where it was not kept).
    pub fn changed(&self, prj: &Project, page_i: usize, owner: u64, key: FieldKey) -> bool {
        if page_i != self.page {
            return false;
        }
        let Some(was) = self.kept(owner, key) else { return false };
        Snapshot::take(prj, page_i, &BTreeSet::from([owner])).kept(owner, key).is_none_or(|now| now != was)
    }

    /// Takes the field back to how it was kept: place, angle, height, style, alignment, box
    /// width and text. True when anything changed.
    pub fn discard(&self, prj: &mut Project, page_i: usize, owner: u64, key: FieldKey) -> bool {
        if !self.changed(prj, page_i, owner, key) {
            return false;
        }
        let Some(was) = self.kept(owner, key) else { return false };
        match was {
            Kept::Label(Some(l)) => {
                if let Some(w) = wire_mut(prj, page_i, owner) {
                    if let Some(x) = w.labels.get_mut(key_index(key)) {
                        *x = l;
                    }
                }
            }
            Kept::Label(None) => {}
            Kept::Core(o) => {
                if let (Some(w), FieldKey::Core(which)) = (wire_mut(prj, page_i, owner), key) {
                    *which.offset_mut(w) = o;
                }
            }
            Kept::Prop(pp, value) => {
                if let Some(v) = value.filter(|v| *v != value_of(prj, page_i, owner, key)) {
                    let _ = set_text(prj, page_i, owner, key, &v);
                }
                if let Some(pp) = pp {
                    edit_prop(prj, page_i, owner, key_index(key), |x| *x = pp);
                }
            }
            Kept::Symbol(t) => edit_symbol_field(prj, page_i, owner, key_index(key), |x| *x = t),
            other => {
                let Some(s) = prj.pages[page_i].symbols.iter_mut().find(|s| s.id == owner) else { return false };
                match (other, key) {
                    (Kept::Tag(o, t), _) => (s.tag_offset, s.tag_text) = (o, t),
                    (Kept::Pin(pl, t), FieldKey::Pin(i)) => {
                        s.set_pin_placement(i, pl);
                        s.pin_text = t;
                    }
                    (Kept::OnlyPin(l, t), _) => (s.pin_label, s.pin_text) = (l, t),
                    (Kept::Intr(place), FieldKey::Intr(IntrText::Label)) => s.label_place = place,
                    (Kept::Intr(place), _) => s.xref_place = place,
                    (Kept::Contact(o, t), _) => (s.contact_image_offset, s.contact_text) = (o, t),
                    _ => {}
                }
            }
        }
        true
    }
}

fn key_index(key: FieldKey) -> usize {
    match key {
        FieldKey::Prop(i) | FieldKey::Pin(i) | FieldKey::Symbol(i) | FieldKey::Label(i) => i,
        _ => 0,
    }
}

/// A field as a [`Snapshot`] keeps it.
#[derive(Clone, Debug, PartialEq)]
enum Kept {
    Tag(Option<P>, Option<TagText>),
    Symbol(TextSettings),
    Prop(Option<PlacedProp>, Option<String>),
    Pin(PinPlacement, Option<ArrangedText>),
    OnlyPin(Option<PinLabel>, Option<ArrangedText>),
    Intr(Option<TextPlace>),
    Contact(Option<P>, Option<ArrangedText>),
    Label(Option<wiring::WireLabel>),
    Core(Option<P>),
}

impl FieldKey {
    /// The name of the field for the command line and agents: `tag`, `prop:<i>`, `pin:<i>`,
    /// `only_pin`, `name`, `cross_reference`, `contact_image`, `symbol:<i>`, `label:<i>`, `core`, `cable`.
    pub fn id(self) -> String {
        match self {
            FieldKey::Tag => "tag".into(),
            FieldKey::Prop(i) => format!("prop:{i}"),
            FieldKey::Pin(i) => format!("pin:{i}"),
            FieldKey::OnlyPin => "only_pin".into(),
            FieldKey::Intr(IntrText::Label) => "name".into(),
            FieldKey::Intr(IntrText::Xref) => "cross_reference".into(),
            FieldKey::ContactImage => "contact_image".into(),
            FieldKey::Symbol(i) => format!("symbol:{i}"),
            FieldKey::Label(i) => format!("label:{i}"),
            FieldKey::Core(CoreText::Core) => "core".into(),
            FieldKey::Core(CoreText::Cable) => "cable".into(),
            FieldKey::ItemLabel => "item_label".into(),
            FieldKey::Element => "element".into(),
        }
    }

    /// The field named `id` ([`Self::id`]) of a symbol or a wire.
    pub fn parse(id: &str) -> Option<FieldKey> {
        let (kind, index) = match id.trim().split_once(':') {
            Some((k, i)) => (k, Some(i.trim().parse::<usize>().ok()?)),
            None => (id.trim(), None),
        };
        Some(match (kind, index) {
            ("tag", None) => FieldKey::Tag,
            ("prop", Some(i)) => FieldKey::Prop(i),
            ("pin", Some(i)) => FieldKey::Pin(i),
            ("only_pin", None) => FieldKey::OnlyPin,
            ("name", None) => FieldKey::Intr(IntrText::Label),
            ("cross_reference", None) => FieldKey::Intr(IntrText::Xref),
            ("contact_image", None) => FieldKey::ContactImage,
            ("symbol", Some(i)) => FieldKey::Symbol(i),
            ("label", Some(i)) => FieldKey::Label(i),
            ("core", None) => FieldKey::Core(CoreText::Core),
            ("cable", None) => FieldKey::Core(CoreText::Cable),
            _ => return None,
        })
    }
}

/// The text fields of the symbols and wires `owners` of page `page_i` (all of the page without
/// owners), with the netlists and the cable core texts worked out here: for front ends that do
/// not draw the page (the command line, agents).
pub fn page_fields(prj: &Project, page_i: usize, owners: Option<&BTreeSet<u64>>) -> Vec<TextField> {
    let page = &prj.pages[page_i];
    let all: BTreeSet<u64> = page.symbols.iter().map(|s| s.id).chain(page.wires.iter().map(|w| w.id)).collect();
    let owners = owners.unwrap_or(&all);
    let idx = Index::build(prj);
    let (netlist, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let cores = render::core_labels_with_index(prj, &idx, page_i);
    fields(prj, &idx, (&netlist, &open), page_i, owners, &cores)
}

/// Moves field `key` of the symbol or wire `owner` of page `page_i` by `delta` (mm) from where
/// it is now, as a drag of text mode does.
pub fn move_by(prj: &mut Project, page_i: usize, owner: u64, key: FieldKey, delta: P) {
    let idx = Index::build(prj);
    let cores = render::core_labels_with_index(prj, &idx, page_i);
    let from = origin(prj, &idx, page_i, owner, key, &cores);
    place(prj, &idx, page_i, owner, key, from, delta);
}

#[cfg(test)]
mod tests;
