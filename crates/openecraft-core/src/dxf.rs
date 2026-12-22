//! DXF export (AutoCAD R12, millimetres): lines, polylines, circles and texts on
//! layers by kind (lines, wires, texts, frame, cross references …) in the text style
//! `OEC`. Several pages are placed side by side. The exports write it as a drawing of
//! AutoCAD 2004 ([`crate::dwg`]). Every placed symbol is a block reference whose fields
//! (device tag, function text, connection point designations, properties) are
//! attributes; exploded, its elements stand alone. A page can also be written in the
//! coordinates of one of its reference drawings ([`page_dxf_in_reference`]), so that the
//! other trade takes it into its drawing as an external reference.

use crate::geom::P;
use crate::model::{Project, SymbolInst};
use crate::render::ref_drawing::Affine;
use crate::render::{draw_page, Draw, Ink, Opts, TextStyle, VAnchor};
use crate::analysis::Analysis;
use crate::symbols::{Anchor, SymbolDef};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// Layers: name and AutoCAD colour index.
const LAYERS: [(&str, u8); 8] = [
    ("OEC_LINES", 7),
    ("OEC_WIRES", 5),
    ("OEC_TEXT", 7),
    ("OEC_FRAME", 8),
    ("OEC_XREF", 4),
    ("OEC_ERROR", 1),
    ("OEC_FILL", 9),
    (HIDDEN_LAYER, 8),
];

pub use crate::dxf_header::{header, HIDDEN_LAYER, TEXT_STYLE};
use crate::dxf_header::header_with;

/// Invisible attributes of every symbol block, on [`HIDDEN_LAYER`]: the full device tag and
/// the symbol.
pub const TAG_ATTRIBUTE: &str = "OEC_TAG";
pub const SYMBOL_ATTRIBUTE: &str = "OEC_SYMBOL";

fn layer(ink: Ink) -> &'static str {
    match ink {
        Ink::Wire | Ink::Highlight | Ink::Color(_) => "OEC_WIRES",
        Ink::Text => "OEC_TEXT",
        Ink::Frame | Ink::FrameText => "OEC_FRAME",
        Ink::CrossRef => "OEC_XREF",
        Ink::Error => "OEC_ERROR",
        Ink::Plate | Ink::Fill | Ink::Paper => "OEC_FILL",
        _ => "OEC_LINES",
    }
}

/// Text for DXF: non-ASCII characters as `\U+XXXX`; the code has four digits, so
/// characters beyond U+FFFF become `?`.
fn dxf_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if (' '..='~').contains(&c) {
            out.push(c);
        } else if (c as u32) <= 0xFFFF {
            let _ = write!(out, "\\U+{:04X}", c as u32);
        } else {
            out.push('?');
        }
    }
    out
}

/// A name of blocks and attribute tags: letters, digits, `-` and `_`, upper case.
fn dxf_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_uppercase() } else { '_' }).collect()
}

/// A coordinate with three decimals, without a negative zero.
fn num(v: f32) -> String {
    let s = format!("{v:.3}");
    if s == "-0.000" { "0.000".into() } else { s }
}

/// FNV-1a hash of a block definition, folded to 32 bits (its name).
fn fingerprint(text: &str) -> u32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    (h ^ (h >> 32)) as u32
}

/// Where the elements drawn go.
#[derive(Clone, Copy, PartialEq)]
enum Sink {
    /// The entities of the drawing.
    Out,
    /// The definition of the block of the symbol drawn now (relative to its position).
    Def,
    /// The attributes of its block reference.
    Attribs,
}

/// A placed symbol while it is drawn.
struct Symbol {
    /// Name of the symbol (the block's name begins with it).
    name: String,
    /// Insertion point on the page.
    pos: P,
    def: String,
    attribs: String,
    /// Attribute tags given out.
    tags: Vec<String>,
}

pub struct DxfDraw {
    out: String,
    /// Horizontal offset of the current page.
    dx: f32,
    /// Paper height of the current page (DXF y runs upwards).
    h: f32,
    /// Layer of the project the following elements are on.
    user_layer: Option<String>,
    /// DXF layer of each project layer (unique, see [`user_layers`]).
    user_layers: HashMap<String, String>,
    /// DXF layers with a dashing line type: the lines drawn solid on them are written
    /// CONTINUOUS, since the page draws its dashes itself.
    dashed_layers: HashSet<String>,
    /// Placed symbols as block references; otherwise exploded.
    blocks: bool,
    /// Block definitions in the order of their first use: name and entities.
    defs: Vec<(String, String)>,
    symbol: Option<Symbol>,
    sink: Sink,
    /// Field of the symbol the following texts show.
    field: Option<String>,
    /// From the page to the drawing of a reference drawing (y up, mm): the page is
    /// written in its coordinates.
    place: Option<Affine>,
}

/// DXF layer of a project layer (the default layer has none of its own).
fn user_layer_name(name: &str) -> String {
    format!("USER_{}", dxf_name(name))
}

/// DXF layers of the project layers, added to `layers` in the order of the list: names
/// that become equal (DXF layer names know neither blanks nor case) get a number in the
/// byte order of the project names, so that moving a layer changes no DXF name.
fn user_layers(prj: &Project, layers: &mut Vec<(String, u8)>, attrs: &mut HashMap<String, String>) -> HashMap<String, String> {
    let names: Vec<String> = crate::graphics::layer_names(prj).into_iter().filter(|n| !n.is_empty()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    let mut taken: Vec<String> = layers.iter().map(|(n, _)| n.clone()).collect();
    let mut out = HashMap::new();
    for name in sorted {
        let base = user_layer_name(&name);
        let mut dxf = base.clone();
        let mut k = 2;
        while taken.iter().any(|n| n.eq_ignore_ascii_case(&dxf)) {
            dxf = format!("{base}_{k}");
            k += 1;
        }
        taken.push(dxf.clone());
        out.insert(name, dxf);
    }
    for name in &names {
        let dxf = &out[name];
        if layers.iter().any(|(n, _)| n == dxf) {
            continue;
        }
        layers.push((dxf.clone(), 7));
        if let Some(l) = crate::graphics::layer(prj, name) {
            attrs.insert(dxf.clone(), layer_attributes(l));
        }
    }
    out
}

/// Lineweight (1/100 mm) of group 370: only these values are valid.
fn lineweight(mm: f32) -> i32 {
    const STANDARD: [i32; 24] =
        [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
    let w = (mm * 100.0).round() as i32;
    *STANDARD.iter().min_by_key(|s| (**s - w).abs()).unwrap()
}

/// The DXF line type of a layer. A line type of the table is drawn as its strokes, which
/// the layer must not dash again.
fn layer_line_type(l: &crate::graphics::Layer) -> &'static str {
    use crate::graphics::LineType;
    match l.line_type {
        _ if !l.line_type_name.is_empty() => "CONTINUOUS",
        LineType::Solid => "CONTINUOUS",
        LineType::Dashed => "DASHED",
        LineType::DashDot => "DASHDOT",
    }
}

/// The DXF layers of `user_layers` whose line type dashes (see [`layer_line_type`]).
fn dashed_layers(prj: &Project, user_layers: &HashMap<String, String>) -> HashSet<String> {
    user_layers.iter().filter(|(name, _)| crate::graphics::layer(prj, name).is_some_and(|l| layer_line_type(l) != "CONTINUOUS")).map(|(_, dxf)| dxf.clone()).collect()
}

/// Line type, true colour, line weight and transparency of a layer as DXF group codes
/// (the plot style has no place in R12 files).
fn layer_attributes(l: &crate::graphics::Layer) -> String {
    let mut out = String::new();
    let _ = write!(out, "6\n{}\n", layer_line_type(l));
    if let Some([r, g, b]) = l.color {
        let _ = write!(out, "420\n{}\n", (r as u32) << 16 | (g as u32) << 8 | b as u32);
    }
    if l.weight > 0.0 {
        let _ = write!(out, "370\n{}\n", lineweight(l.weight));
    }
    if l.transparency > 0 {
        let opacity = 255 - (l.transparency.min(crate::graphics::MAX_TRANSPARENCY) as u32 * 255 + 50) / 100;
        let _ = write!(out, "440\n{}\n", 0x0200_0000 + opacity);
    }
    out
}

/// The layer of the project each DXF layer of an export of `prj` was written from, by
/// the lower case DXF name: the layers by kind are the default layer ("").
pub fn exported_layers(prj: &Project) -> HashMap<String, String> {
    let mut layers: Vec<(String, u8)> = LAYERS.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let mut out: HashMap<String, String> = LAYERS.iter().map(|(n, _)| (n.to_lowercase(), String::new())).collect();
    out.extend(user_layers(prj, &mut layers, &mut HashMap::new()).into_iter().map(|(name, dxf)| (dxf.to_lowercase(), name)));
    out
}

/// Where the baseline of a text placed at `pos` starts, for programs that do not heed its
/// alignment: the others place it by that.
fn text_start(pos: P, text: &str, st: &TextStyle) -> P {
    let width = st.width * if st.font == crate::model::PropFont::Mono {
        text.chars().count() as f32 * 0.6 * crate::text_height::em(st.size, crate::text_height::COURIER_CAP)
    } else {
        crate::text::drawn_width(text, st.size, false)
    };
    let left = width * match st.h {
        Anchor::Left => 0.0,
        Anchor::Center => 0.5,
        Anchor::Right => 1.0,
    };
    baseline_at(pos, st) + crate::text::rotate(P { x: -left, y: 0.0 }, st.angle)
}

/// The point of the baseline of a text placed at `pos` below (turned: beside) its anchor.
fn baseline_at(pos: P, st: &TextStyle) -> P {
    pos + crate::text::rotate(P { x: 0.0, y: st.size * crate::render::baseline(st.v) }, st.angle)
}

impl DxfDraw {
    fn new(user_layers: HashMap<String, String>, h: f32, blocks: bool) -> DxfDraw {
        DxfDraw { out: String::new(), dx: 0.0, h, user_layer: None, user_layers, dashed_layers: HashSet::new(), blocks, defs: Vec::new(), symbol: None, sink: Sink::Out, field: None, place: None }
    }

    fn target(&mut self) -> &mut String {
        match (self.sink, &mut self.symbol) {
            (Sink::Def, Some(s)) => &mut s.def,
            (Sink::Attribs, Some(s)) => &mut s.attribs,
            _ => &mut self.out,
        }
    }

    fn pt(&mut self, code: u16, q: P) {
        let (x, y) = match (&self.symbol, self.sink, &self.place) {
            (Some(s), Sink::Def, _) => (q.x - s.pos.x, s.pos.y - q.y),
            (_, _, Some(m)) => {
                let q = m.apply(q);
                (q.x, q.y)
            }
            _ => (q.x + self.dx, self.h - q.y),
        };
        let _ = write!(self.target(), "{}\n{}\n{}\n{}\n{}\n0.0\n", code, num(x), code + 10, num(y), code + 20);
    }

    /// Scale and turn of what is written now: those of the reference drawing's
    /// coordinates, none inside a block definition.
    fn placed(&self) -> (f32, f32) {
        match (&self.place, self.sink) {
            (Some(m), Sink::Out | Sink::Attribs) => (m.factor(), m.angle()),
            _ => (1.0, 0.0),
        }
    }

    fn layer_name(&self, ink: Ink) -> String {
        match &self.user_layer {
            Some(l) => self.user_layers.get(l).cloned().unwrap_or_else(|| user_layer_name(l)),
            None => layer(ink).to_string(),
        }
    }

    fn entity(&mut self, kind: &str, ink: Ink, dashed: bool) {
        let name = self.layer_name(ink);
        let solid_on_dashed = !dashed && matches!(kind, "LINE" | "POLYLINE" | "CIRCLE") && self.dashed_layers.contains(&name);
        let out = self.target();
        let _ = write!(out, "0\n{kind}\n8\n{name}\n");
        // A colour of its own (a coloured wire, a revision mark): the nearest colour index and the true colour.
        // Black only as index 7, which CAD programs show in the line colour of their background.
        if let Ink::Color(rgb @ [r, g, b]) = ink {
            match crate::graphics::aci_of(rgb) {
                7 => out.push_str("62\n7\n"),
                aci => { let _ = write!(out, "62\n{aci}\n420\n{}\n", (r as u32) << 16 | (g as u32) << 8 | b as u32); }
            }
        }
        if dashed {
            out.push_str("6\nDASHED\n");
        } else if solid_on_dashed {
            out.push_str("6\nCONTINUOUS\n");
        }
    }

    /// A TEXT, or with `attribute` (tag, flags) an ATTDEF of the block drawn now and
    /// an ATTRIB of its reference.
    fn text_entity(&mut self, pos: P, text: &str, st: &TextStyle, ink: Ink, attribute: Option<(&str, u8)>) {
        let kind = match (attribute, self.sink) {
            (None, _) => "TEXT",
            (Some(_), Sink::Def) => "ATTDEF",
            (Some(_), _) => "ATTRIB",
        };
        if attribute.is_some_and(|(_, flags)| flags & 1 != 0) {
            let _ = write!(self.target(), "0\n{kind}\n8\n{HIDDEN_LAYER}\n");
        } else {
            self.entity(kind, ink, false);
        }
        // Equal symbols share a definition whatever the values of their attributes.
        self.pt(10, text_start(pos, if kind == "ATTDEF" { "" } else { text }, st));
        // Cap height of the SVG / screen text (font size 1.25 × size); `%%u` underlines.
        let shown = if kind == "ATTDEF" { String::new() } else { format!("{}{}", if st.underline { "%%u" } else { "" }, dxf_text(text)) };
        let (k, turn) = self.placed();
        let angle = st.angle + turn;
        let out = self.target();
        let style = if st.font == crate::model::PropFont::Mono { "MONO" } else { TEXT_STYLE };
        let _ = write!(out, "40\n{:.3}\n1\n{}\n7\n{style}\n", st.size * crate::render::CAP_HEIGHT * k, shown);
        if let Some((tag, flags)) = attribute {
            if kind == "ATTDEF" {
                let _ = write!(out, "3\n{tag}\n");
            }
            let _ = write!(out, "2\n{tag}\n70\n{flags}\n");
        }
        if st.width != 1.0 {
            let _ = write!(out, "41\n{:.3}\n", st.width);
        }
        if angle != 0.0 {
            let _ = write!(out, "50\n{:.3}\n", angle);
        }
        if st.italic {
            out.push_str("51\n15.0\n");
        }
        let h = match st.h {
            Anchor::Left => 0,
            Anchor::Center => 1,
            Anchor::Right => 2,
        };
        // Vertically every text stands on its baseline: CAD programs measure top, middle and
        // bottom by their own fonts, and nanoCAD ignores them on attributes (#1023). The
        // aligned point is the baseline below the anchor; attributes keep the vertical
        // alignment in 74 (73 is their field length).
        let _ = write!(out, "72\n{h}\n{}\n0\n", if attribute.is_some() { 74 } else { 73 });
        self.pt(11, baseline_at(pos, st));
    }

    /// An attribute of the symbol drawn now: its definition and its value.
    fn attribute(&mut self, field: &str, pos: P, text: &str, st: &TextStyle, ink: Ink, flags: u8) {
        let Some(s) = &mut self.symbol else { return };
        let base = match dxf_name(field) {
            n if n.is_empty() => "FIELD".to_string(),
            n => n,
        };
        let mut tag = base.clone();
        let mut k = 2;
        while s.tags.contains(&tag) {
            tag = format!("{base}_{k}");
            k += 1;
        }
        s.tags.push(tag.clone());
        for sink in [Sink::Def, Sink::Attribs] {
            self.sink = sink;
            self.text_entity(pos, text, st, ink, Some((&tag, flags)));
        }
        self.sink = Sink::Def;
    }

    /// The drawing: header, block definitions and entities.
    fn finish(self, layers: &[(String, u8)], attrs: &HashMap<String, String>) -> String {
        let mut out = String::new();
        header_with(&mut out, layers, attrs);
        if !self.defs.is_empty() {
            out.push_str("0\nSECTION\n2\nBLOCKS\n");
            for (name, def) in &self.defs {
                let _ = write!(out, "0\nBLOCK\n8\n0\n2\n{name}\n70\n2\n10\n0.0\n20\n0.0\n30\n0.0\n3\n{name}\n{def}0\nENDBLK\n8\n0\n");
            }
            out.push_str("0\nENDSEC\n");
        }
        out.push_str("0\nSECTION\n2\nENTITIES\n");
        out.push_str(&self.out);
        out.push_str("0\nENDSEC\n0\nEOF\n");
        out
    }
}

impl Draw for DxfDraw {
    fn layer(&mut self, name: Option<&str>) {
        self.user_layer = name.filter(|n| !n.is_empty()).map(String::from);
    }

    fn begin_symbol(&mut self, def: &SymbolDef, s: &SymbolInst) {
        if !self.blocks || self.symbol.is_some() {
            return;
        }
        self.symbol = Some(Symbol { name: def.key.to_string(), pos: s.pos, def: String::new(), attribs: String::new(), tags: Vec::new() });
        self.sink = Sink::Def;
        let st = TextStyle::plain(2.5, Anchor::Left, VAnchor::Bottom);
        self.attribute(TAG_ATTRIBUTE, s.pos, &s.tag, &st, Ink::Text, 1);
        self.attribute(SYMBOL_ATTRIBUTE, s.pos, def.key, &st, Ink::Text, 1);
    }

    fn end_symbol(&mut self) {
        let Some(s) = self.symbol.take() else { return };
        self.sink = Sink::Out;
        // Equal definitions share a block; the name follows from the definition.
        let short: String = dxf_name(&s.name).chars().take(18).collect();
        let base = format!("OEC_{short}_{:08X}", fingerprint(&s.def));
        let mut name = base.clone();
        let mut k = 2;
        loop {
            match self.defs.iter().find(|(n, _)| *n == name) {
                Some((_, def)) if *def == s.def => break,
                Some(_) => {
                    name = format!("{base}_{k}");
                    k += 1;
                }
                None => {
                    self.defs.push((name.clone(), s.def));
                    break;
                }
            }
        }
        let layer = self.layer_name(Ink::Line);
        let _ = write!(self.out, "0\nINSERT\n8\n{layer}\n66\n1\n2\n{name}\n");
        self.pt(10, s.pos);
        if self.place.is_some() {
            let (k, turn) = self.placed();
            let _ = write!(self.out, "41\n{}\n42\n{}\n43\n{}\n50\n{}\n", num(k), num(k), num(k), num(turn));
        }
        self.out.push_str(&s.attribs);
        let _ = write!(self.out, "0\nSEQEND\n8\n{layer}\n");
    }

    fn field(&mut self, name: Option<&str>) {
        self.field = name.map(String::from);
    }

    fn line(&mut self, a: P, b: P, _width: f32, ink: Ink, dashed: bool) {
        self.entity("LINE", ink, dashed);
        self.pt(10, a);
        self.pt(11, b);
    }

    fn poly(&mut self, pts: &[P], closed: bool, _width: f32, ink: Ink, fill: bool) {
        if fill && (pts.len() == 3 || pts.len() == 4) {
            // SOLID corners are given in the order 1, 2, 4, 3.
            self.entity("SOLID", ink, false);
            let order = if pts.len() == 4 { [0, 1, 3, 2] } else { [0, 1, 2, 2] };
            for (i, k) in order.into_iter().enumerate() {
                self.pt(10 + i as u16, pts[k]);
            }
            return;
        }
        self.entity("POLYLINE", ink, false);
        let _ = write!(self.target(), "66\n1\n70\n{}\n10\n0.0\n20\n0.0\n30\n0.0\n", if closed || fill { 1 } else { 0 });
        for q in pts {
            self.entity("VERTEX", ink, false);
            self.pt(10, *q);
        }
        self.entity("SEQEND", ink, false);
    }

    fn fan(&mut self, c: P, pts: &[P], ink: Ink) {
        for w in pts.windows(2) {
            self.poly(&[c, w[0], w[1]], true, 0.0, ink, true);
        }
    }

    fn circle(&mut self, c: P, r: f32, _width: f32, ink: Ink, fill: bool) {
        self.entity("CIRCLE", ink, false);
        self.pt(10, c);
        let k = self.placed().0;
        let _ = write!(self.target(), "40\n{:.3}\n", r * k);
        if !fill {
            return;
        }
        // A filled circle (the dot of a junction) as a donut over it: a closed polyline of two
        // half circles through the middle of the radius, as wide as the radius, which every
        // reader fills; CIRCLE has no fill (#1023).
        self.entity("POLYLINE", ink, false);
        let w = r * k;
        let _ = write!(self.target(), "66\n1\n70\n1\n40\n{w:.3}\n41\n{w:.3}\n10\n0.0\n20\n0.0\n30\n0.0\n");
        for x in [-r / 2.0, r / 2.0] {
            self.entity("VERTEX", ink, false);
            self.pt(10, c + P { x, y: 0.0 });
            self.target().push_str("42\n1.0\n");
        }
        self.entity("SEQEND", ink, false);
    }

    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
    }

    fn styled_text(&mut self, pos: P, text: &str, st: &TextStyle, ink: Ink) {
        if text.is_empty() {
            return;
        }
        match (self.symbol.is_some(), self.field.clone()) {
            (true, Some(field)) => self.attribute(&field, pos, text, st, ink, 0),
            _ => self.text_entity(pos, text, st, ink, None),
        }
    }
}


/// A free drawing `h` mm high as a DXF drawing (DXF y runs upwards): a symbol alone,
/// as [`crate::svg::drawing_svg`] draws it as a picture.
pub fn drawing_dxf(h: f32, f: impl FnOnce(&mut DxfDraw)) -> String {
    let layers: Vec<(String, u8)> = LAYERS.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let mut d = DxfDraw::new(HashMap::new(), h, false);
    f(&mut d);
    d.finish(&layers, &HashMap::new())
}

/// Pages as one DXF drawing, drawn with the host's analysis; `blocks`: the symbols as
/// block references with their fields as attributes, else exploded.
pub fn pages_dxf_with(prj: &Project, an: &Analysis, pages: &[usize], blocks: bool) -> String {
    let idx = &an.index;
    let mut layers: Vec<(String, u8)> = LAYERS.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let mut attrs = HashMap::new();
    let user_layers = user_layers(prj, &mut layers, &mut attrs);
    let dashed = dashed_layers(prj, &user_layers);
    let mut d = DxfDraw::new(user_layers, 0.0, blocks);
    d.dashed_layers = dashed;
    for &i in pages {
        let (w, h) = crate::frame::of_page(prj, i).size();
        d.h = h;
        draw_page(&mut d, prj, idx, an, i, &Opts::default());
        d.dx += w + 20.0;
    }
    d.finish(&layers, &attrs)
}

/// The page `page` as one DXF drawing in the coordinates of its reference drawing `id`
/// (millimetres, y up): its own elements without the plot frame and the title block,
/// on the layers of the project, the reference drawings with `with_reference`. The
/// other trade takes it into its drawing as an external reference at the origin.
pub fn page_dxf_in_reference(prj: &Project, an: &Analysis, page: usize, id: u64, with_reference: bool, blocks: bool) -> Result<String, String> {
    let r = prj.pages.get(page).and_then(|pg| pg.graphics().ref_drawings().iter().find(|r| r.id == id)).ok_or_else(|| openecraft_i18n::tr("No such reference drawing on the page").to_string())?;
    let back = Affine::of(r).inverse().ok_or_else(|| openecraft_i18n::tr("The reference drawing has no scale").to_string())?;
    let mut layers: Vec<(String, u8)> = LAYERS.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    let mut attrs = HashMap::new();
    let user_layers = user_layers(prj, &mut layers, &mut attrs);
    let dashed = dashed_layers(prj, &user_layers);
    let mut d = DxfDraw::new(user_layers, 0.0, blocks);
    d.dashed_layers = dashed;
    d.place = Some(back);
    let opts = Opts { hide_frame: true, hide_ref_drawings: !with_reference, ..Default::default() };
    draw_page(&mut d, prj, &an.index, an, page, &opts);
    Ok(d.finish(&layers, &attrs))
}

#[cfg(test)]
mod tests;
