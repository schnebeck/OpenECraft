//! Interactive schematic canvas: pan/zoom, selection, moving, placing symbols,
//! drawing wires, texts, graphics, dimensions and connection / cable definitions.

use openecraft_core::ops::ClipExt;
use crate::commands::Cmd;
use crate::gestures::{MouseAction, Role};
use crate::shortcuts::Action;
use openecraft_ui::part_editor::PartDrag;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_core::geom::{cubic_points_within, dist_to_segment, p, Cubic, P, R, GRID};
use openecraft_core::frame::PlotFrame;
use openecraft_core::index::Index;
use openecraft_core::engine::CopyOnWrite;
use openecraft_core::model::*;
use openecraft_core::ops::{self, Clip, PlaceCtx};
use openecraft_core::render::{self, Draw, Ink, Opts, TextStyle, VAnchor};
use egui::emath::Rot2;
use egui::epaint::{Tessellator, TextShape};
use egui::Mesh;
use openecraft_core::analysis::Analysis;
use openecraft_core::review::{Hit, MarkupKind, Pen};
use openecraft_core::symlib::Symbols;
use openecraft_core::symbols::{Anchor, Func};
use openecraft_core::device_boxes;
use openecraft_core::netlist::junctions;
use openecraft_core::structure::StructureBox;
use openecraft_core::model::region;
use openecraft_core::grips::{self, Grip};
use crate::handles::grip_cursor;
use openecraft_core::{cabledef, conndef, graphics, routing, snap_lines, structure_boxes};
use openecraft_core::text_fields::{self, FieldKey, TextField};
use crate::text_frames;
use egui::{pos2, vec2, Align2, Color32, FontId, Key, Painter, PointerButton, Pos2, Rect, Sense, Shape as EShape, Stroke, Vec2};
use openecraft_core::spatial::{Kind, PageIndex, Snap, SnapKind, SnapKinds};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

mod views;
mod text_frame;
mod text_mode;
pub use text_frame::TextFrame;

#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    Select,
    Place(&'static str),
    Wire,
    Text,
    Line,
    Rect,
    Circle,
    Ellipse,
    Arc,
    Sector,
    Polyline,
    Polygon,
    /// Smooth curve through the clicked points.
    Spline,
    Dimension(DimKind),
    /// Connection definition point on a wire.
    ConnDef,
    /// Cable definition line across wires.
    CableDef,
    /// Structure box: a rectangle whose devices take other structure identifiers.
    StructureBox,
    /// Region: the corners of an outline of any shape whose devices take its structure
    /// identifiers and property values.
    Region,
    /// Connection symbol: a directed T-junction where three wires meet, or a corner.
    Junction(JunctionKind),
    /// Place the items of `Editor::insert` (macro, image).
    Insert,
    /// Place a review comment.
    Comment,
    /// Draw redline / greenline markup.
    Markup(MarkupKind, Pen),
    /// Device box: two corners of its outline.
    DeviceBox,
}

impl Tool {
    /// Tools of the review layer: they work on every page.
    pub fn is_review(&self) -> bool {
        matches!(self, Tool::Comment | Tool::Markup(..))
    }

    /// Clicks needed by a graphic tool (None: open ended).
    fn points(&self) -> Option<usize> {
        match self {
            Tool::Line | Tool::Rect | Tool::Circle | Tool::Ellipse | Tool::CableDef | Tool::DeviceBox | Tool::StructureBox => Some(2),
            Tool::Arc | Tool::Sector | Tool::Dimension(_) => Some(3),
            _ => None,
        }
    }

    fn shape_kind(&self) -> Option<ShapeKind> {
        Some(match self {
            Tool::Line => ShapeKind::Line,
            Tool::Rect => ShapeKind::Rect,
            Tool::Circle => ShapeKind::Circle,
            Tool::Ellipse => ShapeKind::Ellipse,
            Tool::Arc => ShapeKind::Arc,
            Tool::Sector => ShapeKind::Arc,
            Tool::Polyline => ShapeKind::Polyline,
            Tool::Polygon => ShapeKind::Polygon,
            Tool::Spline => ShapeKind::Polyline,
            _ => return None,
        })
    }
}

// Distance of the turning handle from the item, and how near the pointer must be to take it.
use crate::text_frames::{TURN_HANDLE, TURN_HANDLE_HIT};

/// Direction of `q` seen from `c` in degrees, counter-clockwise on the page (y down).
fn direction(c: P, q: P) -> f32 {
    (-(q.y - c.y)).atan2(q.x - c.x).to_degrees()
}

/// Text that can be dragged on its own: the tag block, a placed property, a connection point
/// designation, the interruption texts or the contact image of a symbol, or a placed label or a
/// cable core text of a wire ([`text_fields::FieldKey`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct PropHandle(u64, FieldKey);

impl PropHandle {
    /// The symbol or wire the text belongs to.
    fn id(self) -> u64 {
        self.0
    }

    /// A text of a wire: it is dragged without selecting the wire first.
    fn is_wire(self) -> bool {
        matches!(self.1, FieldKey::Label(_) | FieldKey::Core(_))
    }
}

/// Is `q` inside the area of `corners` (a turned rectangle), or within `tol` of it?
fn in_corners(corners: &[P; 4], q: P, tol: f32) -> bool {
    let side = |a: P, b: P| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
    let s: Vec<f32> = (0..4).map(|i| side(corners[i], corners[(i + 1) % 4])).collect();
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) || (0..4).any(|i| dist_to_segment(q, corners[i], corners[(i + 1) % 4]) <= tol)
}

fn bend_wire(w: &mut Wire, pointer: P, start: P, offsets: [P; 2], t: f32, grid: f32) {
    let displacement = (pointer - start).snap(grid);
    // Limit amplification near either terminal, where the Bézier weight tends to zero.
    let delta = displacement * (1.0 / (3.0 * t * (1.0 - t)).max(0.35));
    w.bend = if dist_to_segment(pointer, w.a, w.b) <= 0.35 && displacement.len() > 0.0 {
        None
    } else {
        Some([offsets[0] + delta, offsets[1] + delta])
    };
}

enum Drag {
    Bend { id: u64, start: P, controls: [P; 2], t: f32, last: Option<P> },
    None,
    /// The selection with the connection points of its device boxes (`items`) moves;
    /// its connection points and wire ends (`points`) snap to the invisible grid lines
    /// of what stays (`lines`).
    Move { start: P, applied: P, moving: Box<routing::Moving>, items: BTreeSet<u64>, points: Vec<P>, lines: snap_lines::SnapLines },
    /// One end of a selected wire moves alone, from `from`, snapping like a moved
    /// connection point.
    End { start: P, from: P, applied: P, moving: Box<routing::Moving>, lines: snap_lines::SnapLines },
    Box { start: Pos2 },
    /// Texts dragged on their own, each from its place; `step`: the grid `base` snaps to (0:
    /// free), the baseline point and angle of the text taken hold of (in text mode; the origin: the
    /// move itself snaps). The others move by as much.
    Prop { moving: Vec<(PropHandle, text_fields::Origin)>, base: (P, f32), start: P, last: Option<P>, step: f32 },
    /// The turning handle of a text field in text mode, turning as the handle of a symbol does
    /// ([`crate::handles::Turn`]): `from` are the fields with a handle as they were when the drag
    /// began. One turns about its own place, several as a group about the middle of the `frame`
    /// around them; `last` is the angle shown, of the one field or by which the group was turned.
    FieldTurn { pivot: P, turn: crate::handles::Turn, from: Vec<text_frames::Turned<PropHandle, text_fields::Origin>>, frame: Option<[P; 4]>, last: f32 },
    /// A side grip of a text field in text mode: the box width. `fixed`: the other side, `dir`
    /// the direction of the text, `right` the grip on the end of the text; `others`: the other
    /// fields with a handle, which get the same width.
    FieldWidth { handle: PropHandle, origin: text_fields::Origin, fixed: P, dir: P, right: bool, width: f32, last: f32, others: Vec<PropHandle> },
    /// A grip of the single selected item changes its size or shape; `last`: where
    /// it was put last.
    Grip { grab: grips::Grab, last: Option<P> },
    /// The turning handle of the single selected item: `start` is the direction of the
    /// pointer from its middle when the drag began, `deg` how far it is turned.
    Turn { turning: grips::Turning, start: f32, deg: f32 },
}

type PageIndexKey = (u64, u64, Option<u64>, [usize; 10]);

struct SnapCache {
    page: usize,
    analysis: u64,
    grid: f32,
    wires: usize,
    symbols: usize,
    lines: snap_lines::SnapLines,
}

pub struct Palette {
    pub canvas: Color32,
    pub paper: Color32,
    pub grid: Color32,
    pub line: Color32,
    pub wire: Color32,
    pub text: Color32,
    pub frame: Color32,
    pub selected: Color32,
    pub highlight: Color32,
    pub ghost: Color32,
    pub pin: Color32,
    pub crossref: Color32,
    pub error: Color32,
    pub plate: Color32,
    pub fill: Color32,
    /// Dark canvas: black items are drawn in the line colour to stay visible.
    pub dark: bool,
}

impl Palette {
    /// The colours of the theme of the user interface (`dark`) with the selection, highlight and
    /// new object colours of the user (`crate::env`). A dark theme keeps the sheets white on its
    /// dark canvas unless the user chose dark sheets (`crate::env::dark_sheets`).
    pub fn new(dark: bool) -> Palette {
        Palette::with_sheet(dark, dark && crate::env::dark_sheets())
    }

    /// The colours of a dark or white sheet (`dark_sheet`) on the canvas of the theme (`dark`).
    pub fn with_sheet(dark: bool, dark_sheet: bool) -> Palette {
        let mut theme = Palette::theme(dark_sheet);
        if dark != dark_sheet {
            theme.canvas = Palette::theme(dark).canvas;
        }
        Palette { selected: crate::env::selection(theme.selected), highlight: crate::env::highlight(theme.highlight), ghost: crate::env::new_object(theme.ghost), ..theme }
    }

    /// The selection, highlight and new object colours of the theme, in the order of
    /// `openecraft_core::settings::COLORS`: what a colour of the user replaces.
    pub fn theme_colors(dark: bool) -> [Color32; 3] {
        let t = Palette::theme(dark && crate::env::dark_sheets());
        [t.selected, t.highlight, t.ghost]
    }

    fn theme(dark: bool) -> Palette {
        if dark {
            Palette {
                canvas: Color32::from_rgb(18, 19, 22),
                paper: Color32::from_rgb(32, 34, 38),
                grid: Color32::from_rgb(70, 72, 78),
                line: Color32::from_rgb(225, 225, 225),
                wire: Color32::from_rgb(120, 175, 255),
                text: Color32::from_rgb(232, 232, 232),
                frame: Color32::from_rgb(130, 133, 140),
                selected: Color32::from_rgb(255, 150, 40),
                highlight: Color32::from_rgb(255, 80, 220),
                ghost: Color32::from_rgba_unmultiplied(80, 170, 255, 170),
                pin: Color32::from_rgb(255, 90, 90),
                crossref: Color32::from_rgb(140, 180, 255),
                error: Color32::from_rgb(255, 90, 90),
                plate: Color32::from_rgb(52, 55, 60),
                fill: Color32::from_rgb(78, 82, 90),
                dark: true,
            }
        } else {
            Palette {
                canvas: Color32::from_rgb(190, 193, 198),
                paper: Color32::WHITE,
                grid: Color32::from_rgb(190, 190, 190),
                line: Color32::BLACK,
                wire: Color32::from_rgb(0, 40, 160),
                text: Color32::BLACK,
                frame: Color32::from_rgb(90, 90, 90),
                selected: Color32::from_rgb(235, 110, 0),
                highlight: Color32::from_rgb(210, 0, 170),
                ghost: Color32::from_rgba_unmultiplied(0, 110, 230, 170),
                pin: Color32::from_rgb(220, 0, 0),
                crossref: Color32::from_rgb(20, 60, 170),
                error: Color32::from_rgb(220, 0, 0),
                plate: Color32::from_rgb(236, 238, 241),
                fill: Color32::from_rgb(214, 218, 224),
                dark: false,
            }
        }
    }

    pub(crate) fn ink(&self, ink: Ink) -> Color32 {
        match ink {
            Ink::Line => self.line,
            Ink::Wire => self.wire,
            Ink::Text => self.text,
            Ink::Frame | Ink::FrameText => self.frame,
            Ink::Selected => self.selected,
            Ink::Highlight => self.highlight,
            Ink::Ghost => self.ghost,
            Ink::Pin => self.pin,
            Ink::CrossRef => self.crossref,
            Ink::Error => self.error,
            Ink::Plate => self.plate,
            Ink::Fill => self.fill,
            // Black (wires of colour BK, black shapes) would vanish on a dark canvas.
            Ink::Color([r, g, b]) if self.dark && r.max(g).max(b) < 64 => self.line,
            Ink::Color([r, g, b]) => Color32::from_rgb(r, g, b),
            Ink::Paper => self.paper,
        }
    }
}

/// Textures of the images on a page: image id -> (fingerprint of the file, texture;
/// None when the file cannot be decoded).
pub type Textures = HashMap<u64, (u64, Option<egui::TextureHandle>)>;

/// How a polyline is stroked.
#[derive(Debug, PartialEq)]
pub(crate) enum Runs {
    /// A closed outline without sharp turns.
    Loop(Vec<Pos2>),
    /// Open lines, split where the outline turns back.
    Open(Vec<Vec<Pos2>>),
}

/// The runs a polyline (screen points) is stroked in. egui joins segments with a miter
/// that grows without limit where a line turns back on itself or repeats a point, so
/// imported drawings got spikes across the page: repeated points are dropped and the
/// line is split where it turns by more than about 135°.
pub(crate) fn stroke_runs(mut v: Vec<Pos2>, closed: bool) -> Runs {
    v.dedup_by(|b, a| a.distance(*b) < 0.01);
    if closed && v.len() > 2 && v[0].distance(v[v.len() - 1]) < 0.01 {
        v.pop();
    }
    let sharp = |a: Pos2, b: Pos2, c: Pos2| (b - a).normalized().dot((c - b).normalized()) < -0.7;
    let n = v.len();
    if closed && n > 2 && !(0..n).any(|i| sharp(v[(i + n - 1) % n], v[i], v[(i + 1) % n])) {
        return Runs::Loop(v);
    }
    if closed && n > 2 {
        v.push(v[0]);
    }
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, &q) in v.iter().enumerate() {
        run.push(q);
        if i > 0 && i + 1 < v.len() && sharp(v[i - 1], q, v[i + 1]) {
            runs.push(std::mem::replace(&mut run, vec![q]));
        }
    }
    runs.push(run);
    runs.retain(|r| r.len() > 1);
    Runs::Open(runs)
}

/// Renders page geometry with an egui painter.
pub struct EguiDraw<'a> {
    pub painter: &'a Painter,
    pub origin: Pos2,
    pub zoom: f32,
    pub pal: &'a Palette,
    /// Forces every element to this ink (ghost previews).
    pub force: Option<Ink>,
    /// Mirrors the drawing at `x = mirror / 2` (inside view of a door).
    pub mirror: Option<f32>,
    /// Decoded images (bitmaps are drawn as frames without).
    pub textures: Option<&'a Textures>,
    /// Areas that lead to another page (cross references), in page millimetres.
    pub links: Vec<(R, usize)>,
}

/// Top of a laid out text of the height `size` (in points of the screen) relative to its
/// anchor: its baseline is where the exports draw it ([`render::baseline`]), not where the
/// line height of the screen font would put it.
fn text_top(galley: &egui::Galley, size: f32, v: VAnchor) -> f32 {
    match galley.rows.as_slice() {
        [row] if !row.glyphs.is_empty() => size * render::baseline(v) - row.pos.y - row.glyphs[0].pos.y,
        _ => match v {
            VAnchor::Top => 0.0,
            VAnchor::Middle => -galley.size().y / 2.0,
            VAnchor::Bottom => -galley.size().y,
        },
    }
}

impl EguiDraw<'_> {
    fn w2s(&self, q: P) -> Pos2 {
        let x = self.mirror.map(|m| m - q.x).unwrap_or(q.x);
        pos2(self.origin.x + x * self.zoom, self.origin.y + q.y * self.zoom)
    }
    fn color(&self, ink: Ink) -> Color32 {
        self.pal.ink(self.force.unwrap_or(ink))
    }
    fn stroke(&self, width: f32, ink: Ink) -> Stroke {
        Stroke::new((width * self.zoom).max(1.0), self.color(ink))
    }
}

impl Draw for EguiDraw<'_> {
    fn view(&self) -> Option<(R, f32)> {
        let clip = self.painter.clip_rect();
        let page = |s: Pos2| {
            let x = (s.x - self.origin.x) / self.zoom;
            p(self.mirror.map_or(x, |m| m - x), (s.y - self.origin.y) / self.zoom)
        };
        (self.zoom > 0.0).then(|| (R::from_points(page(clip.min), page(clip.max)), self.zoom * self.painter.ctx().pixels_per_point()))
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        self.links.push((R::from_points(min, max), page));
    }
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let pts = [self.w2s(a), self.w2s(b)];
        let st = self.stroke(width, ink);
        if dashed {
            let z = self.zoom.max(0.5);
            self.painter.extend(EShape::dashed_line(&pts, st, 1.5 * z, 1.0 * z));
        } else {
            self.painter.line_segment(pts, st);
        }
    }

    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let v: Vec<Pos2> = pts.iter().map(|q| self.w2s(*q)).collect();
        if fill {
            let st = if width > 0.0 { self.stroke(width, ink) } else { Stroke::NONE };
            if pts.len() > 3 && !convex(pts) {
                // Fan triangles of the even-odd filled area.
                self.painter.add(EShape::mesh(fill_mesh(pts, &v, self.color(ink))));
                if width > 0.0 {
                    self.painter.add(EShape::closed_line(v, st));
                }
            } else {
                self.painter.add(EShape::convex_polygon(v, self.color(ink), st));
            }
        } else {
            let st = self.stroke(width, ink);
            match stroke_runs(v, closed) {
                Runs::Loop(v) => {
                    self.painter.add(EShape::closed_line(v, st));
                }
                Runs::Open(runs) => self.painter.extend(runs.into_iter().map(|run| EShape::line(run, st))),
            }
        }
    }

    /// As few points as the curve needs at this zoom (a tenth of a point on the screen): the
    /// filled area is cut into triangles in every frame.
    fn curve(&mut self, pieces: &[Cubic], closed: bool, width: f32, ink: Ink, fill: bool) {
        let mut pts = cubic_points_within(pieces, 0.1 / self.zoom.max(1e-3));
        if closed && pts.len() > 1 {
            pts.pop();
        }
        self.poly(&pts, closed, width, ink, fill);
    }

    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let c = self.w2s(c);
        let r = (r * self.zoom).max(1.0);
        if fill {
            self.painter.circle_filled(c, r, self.color(ink));
        } else {
            self.painter.circle_stroke(c, r, self.stroke(width, ink));
        }
    }

    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
        self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
    }

    fn styled_text(&mut self, pos: P, text: &str, st: &TextStyle, ink: Ink) {
        use openecraft_core::text_height::{em, HACK_CAP, UBUNTU_LIGHT_CAP};
        let mono = st.font == openecraft_core::model::PropFont::Mono;
        // egui's fonts: capitals as high as the size, as in the exports.
        let px = em(st.size, if mono { HACK_CAP } else { UBUNTU_LIGHT_CAP }) * self.zoom;
        if px < 3.0 || text.is_empty() {
            return;
        }
        let color = self.color(ink);
        let family = if mono { FontId::monospace(px) } else { FontId::proportional(px) };
        let galley = self.painter.layout_no_wrap(text.to_string(), family, color);
        let size = vec2(galley.size().x * st.width, galley.size().y);
        // Top left corner of the text relative to its anchor, before the rotation.
        let off = vec2(
            match st.h {
                Anchor::Left => 0.0,
                Anchor::Center => -size.x / 2.0,
                Anchor::Right => -size.x,
            },
            text_top(&galley, st.size * self.zoom, st.v),
        );
        // egui turns clockwise; the text's angle is counter-clockwise.
        let angle = -st.angle.to_radians();
        let rot = Rot2::from_angle(angle);
        let anchor = self.w2s(pos);
        let underline = if st.underline { Stroke::new((px * 0.06).max(1.0), color) } else { Stroke::NONE };
        // Bold: a second copy a little to the right.
        let copies: &[f32] = if st.bold { &[0.0, px * 0.05] } else { &[0.0] };
        for dx in copies {
            let shape = TextShape::new(anchor + rot * (off + vec2(*dx, 0.0)), galley.clone(), color).with_angle(angle).with_underline(underline);
            if st.italic || st.width != 1.0 {
                self.painter.add(EShape::mesh(skewed(self.painter, &shape, if st.italic { 0.2 } else { 0.0 }, st.width)));
            } else {
                self.painter.add(EShape::Text(shape));
            }
        }
    }

    fn image_quad(&mut self, img: &ImageItem, corners: &[P; 4]) {
        let key = egui::Id::unique(("symbol-bitmap", fingerprint(&img.file)));
        let texture = self.painter.ctx().data_mut(|data| data.get_temp::<Option<egui::TextureHandle>>(key));
        let texture = texture.unwrap_or_else(|| {
            let ctx = self.painter.ctx();
            let texture = decode_image(ctx, &img.file).map(|image| ctx.load_texture(
                format!("symbol-bitmap-{}", img.id), image, egui::TextureOptions::LINEAR));
            ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
            texture
        });
        if let Some(texture) = texture.filter(|_| self.force.is_none()) {
            let mut mesh = Mesh::with_texture(texture.id());
            for (corner, uv) in corners.iter().zip([pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)]) {
                mesh.vertices.push(egui::epaint::Vertex { pos: self.w2s(*corner), uv, color: Color32::WHITE });
            }
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            self.painter.add(EShape::mesh(mesh));
        } else {
            render::image_placeholder(self, img);
        }
    }

    fn image(&mut self, img: &ImageItem) {
        let tex = self.textures.and_then(|t| t.get(&img.id)).and_then(|t| t.1.as_ref());
        match (tex, self.force) {
            (Some(tex), None) => {
                let r = Rect::from_two_pos(self.w2s(img.a), self.w2s(img.b));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                self.painter.image(tex.id(), r, uv, Color32::WHITE);
            }
            _ => render::image_placeholder(self, img),
        }
    }
}

/// Tessellates a text shape with its glyphs leaning by `k` (italic): a shear along
/// the baseline, and stretched along it by `wide` (the width factor of the letters),
/// applied before the shape's rotation.
fn skewed(painter: &Painter, shape: &TextShape, k: f32, wide: f32) -> Mesh {
    let tex = painter.fonts(|f| f.font_image_size());
    let options = painter.ctx().tessellation_options(|o| *o);
    let local = TextShape::new(Pos2::ZERO, shape.galley.clone(), shape.fallback_color).with_underline(shape.underline);
    let mut mesh = Mesh::default();
    Tessellator::new(painter.pixels_per_point(), options, tex, Vec::new()).tessellate_text(&local, &mut mesh);
    let h = shape.galley.size().y;
    let rot = Rot2::from_angle(shape.angle);
    for v in &mut mesh.vertices {
        v.pos = shape.pos + rot * vec2((v.pos.x + (h - v.pos.y) * k) * wide, v.pos.y);
    }
    mesh
}

/// Faint dotted lines where auto-connect would draw wires.
fn draw_hints(g: &EguiDraw<'_>, segs: &[(P, P)]) {
    let color = g.pal.ghost.gamma_multiply(0.7);
    for (a, b) in segs {
        g.painter.extend(EShape::dotted_line(&[g.w2s(*a), g.w2s(*b)], color, 5.0, 1.0));
    }
}

pub(crate) fn convex(pts: &[P]) -> bool {
    let n = pts.len();
    let mut sign = 0.0f32;
    for i in 0..n {
        let (a, b, c) = (pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        let z = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if z.abs() > 1e-6 {
            if sign != 0.0 && z.signum() != sign {
                return false;
            }
            sign = z.signum();
        }
    }
    true
}

/// Ear clipping of a simple polygon (screen points `v`, page points `pts`).
pub(crate) fn fill_mesh(pts: &[P], v: &[Pos2], color: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for q in v {
        mesh.colored_vertex(*q, color);
    }
    let area: f32 = (0..pts.len()).map(|i| {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        a.x * b.y - b.x * a.y
    }).sum();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let cross = |a: P, b: P, c: P| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = idx.len();
        let mut cut = None;
        for i in 0..n {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) * area <= 0.0 {
                continue;
            }
            let inside = idx.iter().filter(|&&k| k != ia && k != ib && k != ic).any(|&k| {
                let q = pts[k];
                let (d1, d2, d3) = (cross(a, b, q), cross(b, c, q), cross(c, a, q));
                (d1 * area >= 0.0) && (d2 * area >= 0.0) && (d3 * area >= 0.0)
            });
            if !inside {
                cut = Some(i);
                break;
            }
        }
        let Some(i) = cut else { break };
        let n = idx.len();
        mesh.add_triangle(idx[(i + n - 1) % n] as u32, idx[i] as u32, idx[(i + 1) % n] as u32);
        idx.remove(i);
    }
    if idx.len() == 3 {
        mesh.add_triangle(idx[0] as u32, idx[1] as u32, idx[2] as u32);
    }
    mesh
}

/// A function dragged from a navigator onto the page: symbol, device tag, label and
/// connection point designations.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacePayload {
    pub symbol: &'static str,
    pub tag: String,
    pub label: String,
    pub pins: Vec<String>,
}

/// The marker of an object snap at `at`, in the shape CAD programs use for its kind.
fn snap_marker(painter: &Painter, at: Pos2, kind: SnapKind) {
    let stroke = Stroke::new(1.8, crate::style::snap());
    let r = 5.0;
    match kind {
        SnapKind::Endpoint => {
            painter.rect_stroke(Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), 0.0, stroke, egui::StrokeKind::Middle);
        }
        SnapKind::Midpoint => {
            painter.add(EShape::closed_line(vec![at + vec2(0.0, -r), at + vec2(r, r), at + vec2(-r, r)], stroke));
        }
        SnapKind::Intersection => {
            painter.line_segment([at + vec2(-r, -r), at + vec2(r, r)], stroke);
            painter.line_segment([at + vec2(-r, r), at + vec2(r, -r)], stroke);
        }
        SnapKind::Perpendicular => {
            painter.line_segment([at + vec2(-r, r), at + vec2(r, r)], stroke);
            painter.line_segment([at + vec2(-r, r), at + vec2(-r, -r)], stroke);
            painter.line_segment([at + vec2(-r, 0.0), at + vec2(0.0, 0.0)], stroke);
            painter.line_segment([at + vec2(0.0, 0.0), at + vec2(0.0, r)], stroke);
        }
        SnapKind::Tangent => {
            painter.circle_stroke(at, r, stroke);
            painter.line_segment([at + vec2(-r - 2.0, -r), at + vec2(r + 2.0, -r)], stroke);
        }
        SnapKind::Centre => {
            painter.circle_stroke(at, r, stroke);
            painter.circle_filled(at, 1.2, crate::style::snap());
        }
    }
}

fn crosshair_segments(rect: Rect, center: Pos2, full_canvas: bool) -> [[Pos2; 2]; 2] {
    let (left, right, top, bottom) = if full_canvas {
        (rect.left(), rect.right(), rect.top(), rect.bottom())
    } else {
        (center.x - 8.0, center.x + 8.0, center.y - 8.0, center.y + 8.0)
    };
    [[pos2(left, center.y), pos2(right, center.y)], [pos2(center.x, top), pos2(center.x, bottom)]]
}

/// Pixels per millimetre at 100 % (real size on a 96 dpi screen).
pub const ZOOM_ACTUAL: f32 = 3.78;

pub struct Editor {
    pub tool: Tool,
    /// Screen offset of page origin relative to the canvas rect.
    pub offset: Vec2,
    /// Pixels per millimetre.
    pub zoom: f32,
    pub selection: BTreeSet<u64>,
    pub place_rot: u8,
    pub place_mirror: bool,
    /// The connection symbol the junction tools place where the wires do not decide
    /// it (R turns it).
    pub symbol_proto: Junction,
    pub show_grid: bool,
    /// Draw a full-canvas crosshair at the current snapped working point.
    pub full_crosshair: bool,
    /// Snap and drawing grid in mm (EPLAN grid sizes; connection points are on 4 mm).
    pub grid: f32,
    /// The user's grid size while the page shown keeps one of its own (`page_grid`).
    pub user_grid: Option<f32>,
    /// A point typed into the coordinate field: used like a click of the current tool.
    pub typed: Option<P>,
    /// Last point clicked or typed (relative coordinates `@dx dy`).
    pub last_point: Option<P>,
    pub show_pins: bool,
    pub place_ctx: PlaceCtx,
    pub fit_pending: bool,
    pub hover: Option<P>,
    pub status: String,
    pub center_on: Option<P>,
    /// Items placed with `Tool::Insert`.
    pub insert: Option<Clip>,
    /// The window macro (with its placeholder values) `insert` comes from: recorded as
    /// a macro box when placed.
    pub insert_macro: Option<(openecraft_core::macros::Macro, std::collections::BTreeMap<String, String>)>,
    /// Macro boxes are drawn.
    pub show_macro_boxes: bool,
    pub show_revision_marks: bool,
    /// Layer of new graphics, texts, dimensions and images.
    pub active_layer: String,
    /// The next text to place (path function text, special text); None: a plain text.
    pub text_proto: Option<TextItem>,
    /// An unplaced function to place once: label (PLC address) and connection point
    /// designations of the next symbol; the tool returns to Select afterwards.
    pub place_once: Option<(String, Vec<String>)>,
    /// Connect facing connection points after placing or moving symbols.
    pub autoconnect: bool,
    /// Moving keeps the connections: attached wires stretch, moved wires stay on the
    /// connection points they end at. Alt held at the start of a drag reverses it.
    pub keep_connections: bool,
    /// The wire tool routes around symbols and other wires.
    pub autoroute: bool,
    /// Cable of new cable definition lines; empty = a new cable.
    pub cable_target: String,
    pub core_label_preview: Vec<render::CoreLabel>,
    pub core_label_preview_page: Option<u64>,
    core_label_hits: Vec<(u64, render::CoreText, R)>,
    core_labels: Vec<render::CoreLabel>,
    core_label_page: Option<u64>,
    /// Cross references of the page drawn last: their areas and the pages they lead to.
    page_links: Vec<(R, usize)>,
    /// Page `page_links` belongs to.
    page_links_of: Option<u64>,
    /// Device tag of the next symbols placed (navigator: place a function); ends with
    /// the Place tool.
    pub place_tag: Option<String>,
    /// Part of the next symbol placed (Insert center): goes to its device.
    pub place_part: Option<String>,
    /// The page is locked by another user of a shared project.
    pub read_only: bool,
    /// Why the page is read only (shown on the page instead of the hint of generated pages).
    pub read_only_reason: String,
    /// What the page shows of a running simulation (set by the application before
    /// every frame): its colours replace the ones of the wires and symbols, the
    /// conducting paths are drawn and nothing shows as selected.
    pub live: Option<openecraft_core::simulation::live::Live>,
    /// Where the beads that mark the currents are on their way (0 to 1, counted up
    /// with the clock); none: a still picture with arrowheads.
    pub live_phase: Option<f32>,
    /// Comments and markup are drawn.
    pub review_layer: bool,
    /// Selected comment or markup.
    pub review_selected: Option<Hit>,
    wire_start: Option<P>,
    wire_hfirst: bool,
    /// Points clicked so far by a graphic tool.
    pts: Vec<P>,
    drag: Drag,
    /// What is dragged on an installation plan page, how the page showed the floor
    /// plan when the drag began (the page is laid out anew with every change) and
    /// where it was grabbed: from its middle to the pointer, in the plant.
    plan_drag: Option<(openecraft_core::installation::PlanHit, render::installation_plan::Map, [f32; 2])>,
    /// What was clicked on an installation plan page: it stays marked.
    plan_selected: Option<openecraft_core::installation::PlanHit>,
    /// What is marked on the plan page this frame: its points on the page, the
    /// radius of a symbol on the page, and whether it is selected.
    plan_marks: Vec<(Vec<P>, f32, bool)>,
    canvas_size: Vec2,
    /// Where the page was drawn last ([`Editor::to_screen`]).
    screen: Rect,
    /// Plot frame of the page shown.
    frame: PlotFrame,
    textures: Textures,
    /// Wire routing preview: from, to and the path.
    route_cache: Option<(P, P, Vec<P>)>,
    snap_cache: Option<SnapCache>,
    /// The object snaps that are on (Edit > Object snap).
    pub snap_kinds: SnapKinds,
    /// The object snap the pointer is on: shown as a marker.
    pub snap_found: Option<Snap>,
    /// The object snap marked last and when (seconds): its marker stays for the display time
    /// of key points of the user (`crate::env::held_key_point`).
    snap_held: Option<(Snap, f64)>,
    /// Analysis of the frame shown last: tells when `page_index` is out of date.
    index_analysis: Option<u64>,
    /// The frame shown last while an edit may not be committed yet (pointer down, a
    /// field with the focus, a drag): the analysis stays the same then, so `page_index`
    /// is built afresh once a frame.
    index_frame: Option<u64>,
    page_index: Mutex<Option<(PageIndexKey, Arc<PageIndex>)>>,
    /// View › History › View back / View forward.
    views: views::Views,
    /// The user's keyboard shortcuts.
    pub shortcuts: crate::shortcuts::Shortcuts,
    /// The user's mouse gestures and modifier keys.
    pub gestures: crate::gestures::Gestures,
    /// The page is the document worked in: it takes the keys.
    pub keys_active: bool,
    /// The items copied or cut last (Home › Paste).
    pub clip: Option<Clip>,
    /// The text of that clip as put on the clipboard.
    pub clip_text: String,
    /// The page (id) the clip was copied or cut from.
    pub clip_page: Option<u64>,
    /// Symbols of the page that belong to the devices selected in the page worked in (on
    /// a second page): drawn highlighted.
    pub linked: BTreeSet<u64>,
    /// Base point, increment, grid units and the coordinate entry window.
    pub coords: crate::coords::Coords,
    /// The keyboard cursor: the arrow keys move it, Enter clicks there.
    pub key_cursor: crate::key_cursor::KeyCursor,
    /// The free text edited in place on the page (#1149), opened by a double-click on it.
    pub text_frame: Option<TextFrame>,
    /// Text mode (Edit › Text mode): the text fields of the selection are shown with their
    /// frames and placed, turned and formatted on their own.
    pub text_mode: bool,
    /// The text fields with a handle in text mode.
    text_active: Vec<PropHandle>,
    /// The text whose baseline goes on the grid when the texts taken together by Select all move:
    /// the first one of the object selected first. Kept while it is one of several with a handle.
    text_lead: Option<PropHandle>,
    /// The object of the selection that was selected first (none known after a frame selection).
    first_selected: Option<u64>,
    /// The symbols and wires whose fields text mode shows: those selected when it began.
    text_owners: BTreeSet<u64>,
    /// Every object whose texts were shown since text mode began ([`Editor::texts_left`]).
    text_seen: BTreeSet<u64>,
    /// The fields of text mode as they were when it began, for Discard.
    text_snapshot: Option<text_fields::Snapshot>,
    /// The text fields of the page drawn last in text mode.
    text_fields: Vec<TextField>,
    /// The placed wire labels drawn last, to pick and drag them.
    wire_labels: Vec<render::PlacedWireLabel>,
}

/// True when `page` holds an item of `clip` where the clip has it: pasted at its own
/// coordinates, the clip would lie on top of that copy.
fn holds_copy(page: &Page, clip: &Clip) -> bool {
    let same_ends = |a: (P, P), b: (P, P)| a == b || a == (b.1, b.0);
    clip.symbols.iter().any(|c| page.symbols.iter().any(|s| (&s.sym, s.pos, s.rot, s.mirror) == (&c.sym, c.pos, c.rot, c.mirror)))
        || clip.wires.iter().any(|c| page.wires.iter().any(|w| same_ends((w.a, w.b), (c.a, c.b))))
        || clip.texts.iter().any(|c| page.texts.iter().any(|t| (t.pos, &t.text) == (c.pos, &c.text)))
        || holds_drawn_copy(page, clip)
}

/// [`holds_copy`] for the drawn items of `clip`; the drawn fields of the page are only read
/// when the clip has drawn items.
fn holds_drawn_copy(page: &Page, clip: &Clip) -> bool {
    if clip.shapes.is_empty() && clip.dimensions.is_empty() && clip.images.is_empty() {
        return false;
    }
    let g = page.graphics();
    clip.shapes.iter().any(|c| g.shapes().iter().any(|s| s.kind == c.kind && (s.a, s.b, &s.pts) == (c.a, c.b, &c.pts)))
        || clip.dimensions.iter().any(|c| g.dimensions().iter().any(|d| (d.a, d.b) == (c.a, c.b)))
        || clip.images.iter().any(|c| g.images().iter().any(|i| (i.a, i.b) == (c.a, c.b)))
}

/// [`ops::item_bounds`] for drawing, so that a paint never waits on the disk: while the drawn
/// fields of the page are loaded it is `item_bounds` itself; while they are not (the front end
/// repaints once they are), shapes, dimensions and images get no frame and the other items
/// are framed from a list of their kinds that never reads the drawn fields. A kind missed in
/// that list loses only its hover frame in that state, until `item_bounds` takes the drawn
/// fields as a parameter (a later part of PR 7, plan 3.27) and replaces the list.
fn ready_bounds(symbols: &Symbols, page: &Page, id: u64) -> Option<R> {
    if page.graphics_ready().is_some() {
        return ops::item_bounds(symbols, page, id);
    }
    // `item_bounds` looks at symbols, wires and texts before the drawn fields.
    if page.symbols.iter().any(|s| s.id == id) || page.wires.iter().any(|w| w.id == id) || page.texts.iter().any(|t| t.id == id) {
        return ops::item_bounds(symbols, page, id);
    }
    let dot = |q: P| R::from_points(q, q).expand(1.0);
    page.conn_defs.iter().find(|c| c.id == id).map(|c| dot(c.pos))
        .or_else(|| page.junctions.iter().find(|j| j.id == id).map(|j| dot(j.pos)))
        .or_else(|| page.structure_boxes.iter().find(|b| b.id == id).map(|b| b.rect()))
        .or_else(|| page.regions.iter().find(|r| r.id == id).map(|r| r.bounds()))
        .or_else(|| page.cable_defs.iter().find(|c| c.id == id).map(|c| R::from_points(c.a, c.b)))
}

/// The extent of `clip` with the graphics of its symbols, not only their insertion
/// points ([`Clip::bounds`]).
fn drawing_extent(prj: &Project, clip: &Clip) -> R {
    let mut r = clip.bounds();
    for s in &clip.symbols {
        if let Some(def) = clip.symbol(prj, &s.sym) {
            let b = def.bounds;
            for q in [b.min, p(b.max.x, b.min.y), b.max, p(b.min.x, b.max.y)] {
                r.extend(s.pos + q.transform(s.rot, s.mirror));
            }
        }
    }
    r
}

impl Default for Editor {
    fn default() -> Self {
        Editor {
            tool: Tool::Select,
            offset: vec2(20.0, 20.0),
            zoom: 3.0,
            selection: BTreeSet::new(),
            place_rot: 0,
            place_mirror: false,
            symbol_proto: Junction::new(JunctionKind::Tee, P::default()),
            show_grid: true,
            full_crosshair: false,
            grid: GRID,
            user_grid: None,
            typed: None,
            last_point: None,
            show_pins: false,
            place_ctx: PlaceCtx::default(),
            fit_pending: true,
            hover: None,
            status: String::new(),
            center_on: None,
            insert: None,
            show_revision_marks: true,
            active_layer: String::new(),
            autoconnect: true,
            keep_connections: true,
            autoroute: false,
            shortcuts: Default::default(),
            gestures: Default::default(),
            cable_target: String::new(),
            core_label_preview: Vec::new(),
            core_label_preview_page: None,
            core_label_hits: Vec::new(),
            core_labels: Vec::new(),
            core_label_page: None,
            page_links: Vec::new(),
            page_links_of: None,
            place_tag: None,
            place_part: None,
            live: None,
            live_phase: None,
            read_only: false,
            read_only_reason: String::new(),
            review_layer: true,
            insert_macro: None,
            show_macro_boxes: true,
            review_selected: None,
            wire_start: None,
            wire_hfirst: true,
            pts: Vec::new(),
            drag: Drag::None,
            plan_drag: None,
            plan_selected: None,
            plan_marks: Vec::new(),
            canvas_size: vec2(800.0, 600.0),
            screen: Rect::NOTHING,
            frame: PlotFrame::default(),
            textures: HashMap::new(),
            route_cache: None,
            snap_cache: None,
            snap_kinds: SnapKinds::default(),
            snap_found: None,
            snap_held: None,
            index_analysis: None,
            index_frame: None,
            page_index: Mutex::new(None),
            views: views::Views::default(),
            text_proto: None,
            place_once: None,
            keys_active: true,
            clip: None,
            clip_text: String::new(),
            clip_page: None,
            linked: BTreeSet::new(),
            coords: crate::coords::Coords::default(),
            key_cursor: crate::key_cursor::KeyCursor::default(),
            text_frame: None,
            text_mode: false,
            text_active: Vec::new(),
            text_lead: None,
            first_selected: None,
            text_owners: BTreeSet::new(),
            text_seen: BTreeSet::new(),
            text_snapshot: None,
            text_fields: Vec::new(),
            wire_labels: Vec::new(),
        }
    }
}

/// What the canvas wants the application to do.
#[derive(Default)]
pub struct CanvasOutput {
    /// The user double clicked an item (show its properties).
    pub open_properties: bool,
    /// Message for the status line.
    pub message: Option<String>,
    /// A comment or markup to add (review tools).
    pub review: Option<ReviewInput>,
    /// Click with the select tool (world position), for picking comments and markup.
    pub clicked: Option<P>,
    /// Hyperlink of a text the user Ctrl-clicked.
    pub open_url: Option<String>,
    /// Cross reference the user Ctrl-clicked: the page it leads to and the item to
    /// show there (0: the page only).
    pub goto: Option<(usize, u64)>,
    /// The selection was double-clicked (with `open_properties`): the application may
    /// show it in another view instead.
    pub double_clicked: bool,
    /// A symbol was placed (its id).
    pub placed: Option<u64>,
    /// The part chosen for the symbol placed.
    pub placed_part: Option<String>,
    /// A part dropped onto the page (parts management, data portal) and where.
    pub dropped_part: Option<(String, P)>,
    /// The canvas with the select tool, for the context menu.
    pub response: Option<egui::Response>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReviewInput {
    Comment(P),
    Markup(MarkupKind, Pen, P, P),
}

/// Cheap fingerprint of an embedded file (changes when it is replaced).
pub(crate) fn fingerprint(doc: &openecraft_core::document::Document) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    doc.data.len().hash(&mut h);
    doc.data.get(..256.min(doc.data.len())).hash(&mut h);
    doc.data.get(doc.data.len().saturating_sub(256)..).hash(&mut h);
    h.finish()
}

/// Loads the textures of pictures of title blocks and report forms (by their id).
pub fn load_pictures(ctx: &egui::Context, textures: &mut Textures, pics: &[openecraft_core::forms::Picture]) {
    for pic in pics {
        let id = openecraft_core::forms::picture_id(pic);
        textures.entry(id).or_insert_with(|| {
            let tex = decode_image(ctx, &pic.file).map(|ci| ctx.load_texture(format!("form-picture-{id}"), ci, egui::TextureOptions::LINEAR));
            (id, tex)
        });
    }
}

/// A picture as an image the graphics card takes.
fn decode_image(ctx: &egui::Context, doc: &openecraft_core::document::Document) -> Option<egui::ColorImage> {
    openecraft_ui::pictures::decode(&doc.bytes().ok()?, openecraft_ui::pictures::max_side(ctx))
}

fn ghost_shape(g: &mut dyn Draw, kind: ShapeKind, a: P, b: P) {
    let s = Shape { kind, a, b, ..Default::default() };
    render::draw_shape(g, &s, Ink::Ghost);
}

/// Counter-clockwise angle in degrees from `start` to `end` around `c`.
fn sweep(c: P, start: P, end: P) -> f32 {
    let ang = |q: P| (-(q.y - c.y)).atan2(q.x - c.x).to_degrees();
    (ang(end) - ang(start)).rem_euclid(360.0)
}

/// Whether new items may go onto `layer`: it is shown and not locked.
pub fn layer_usable(prj: &Project, layer: &str) -> bool {
    graphics::shown(prj, layer, false) && !graphics::locked(prj, layer)
}

/// Window selection: from left to right the items inside the window, from right to
/// left (crossing) also the items it touches.
pub fn box_selects(window: R, crossing: bool, item: R) -> bool {
    if crossing {
        window.min.x <= item.max.x && item.min.x <= window.max.x && window.min.y <= item.max.y && item.min.y <= window.max.y
    } else {
        window.contains_rect(&item)
    }
}

impl Editor {
    /// The connection symbol tool places its next symbol with the following routing.
    pub fn next_routing(&mut self) {
        if matches!(self.tool, Tool::Junction(_)) {
            self.symbol_proto = junctions::next_choice(&self.symbol_proto);
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        if !matches!(tool, Tool::Place(_)) {
            self.place_tag = None;
        }
        if let Tool::Junction(kind) = tool {
            if self.symbol_proto.kind != kind {
                self.symbol_proto = Junction::new(kind, P::default());
            }
        }
        self.tool = tool;
        self.wire_start = None;
        self.text_proto = None;
        self.place_once = None;
        self.place_part = None;
        self.pts.clear();
        self.coords.picking_base = false;
        if self.tool != Tool::Select {
            self.selection.clear();
        }
    }

    /// The keys of a binding for the hints ("–" without a key).
    fn key(&self, id: &str) -> String {
        let k = self.shortcuts.text(id);
        if k.is_empty() { "–".to_string() } else { k }
    }

    fn cmd_key(&self, cmd: Cmd) -> String {
        self.key(crate::commands::def(cmd).id)
    }

    /// What the current tool expects, with the user's keys.
    pub fn hint(&self) -> String {
        if self.coords.picking_base {
            return tr("Click or type the base point the coordinates are shown relative to (typed x y from the current base point, !x y on the page) · Esc to cancel").to_string();
        }
        if self.text_mode {
            return tr_fmt!(
                "Text mode: click a symbol or a wire to frame its texts, click a text to drag, turn or format it · Ctrl+click adds · Tab steps through the texts · Esc or {} ends text mode",
                self.cmd_key(Cmd::TextMode)
            );
        }
        let finish = Action::FinishPolyline.id();
        match &self.tool {
            Tool::Select => format!(
                "{} {}",
                tr("Click to select, drag to move, drag on empty space for window selection (from right to left: crossing). Drag the tag or a property text of a selected symbol to place it. Right/middle drag pans, wheel zooms."),
                tr("Drag an end of a selected wire to move only that end. Alt-drag reverses Keep connections.")
            ),
            Tool::Place(key) if *key == openecraft_core::symbols::DEVICE_POINT => tr_fmt!(
                "Click on the outline of a device box: the point belongs to its device, leads away from the edge and is numbered on · {} turns it off the outline · Esc or right click to finish",
                self.cmd_key(Cmd::Rotate)
            ),
            Tool::DeviceBox => tr("Click two corners of the device box, then place device connection points on its outline · Esc or right click to finish").to_string(),
            Tool::Place(_) => match &self.place_tag {
                Some(tag) => tr_fmt!("Click to place for device {} · {} rotate · {} mirror · Esc or right click to finish", tag, self.cmd_key(Cmd::Rotate), self.cmd_key(Cmd::Mirror)),
                None => tr_fmt!("Click to place · {} rotate · {} mirror · Esc or right click to finish", self.cmd_key(Cmd::Rotate), self.cmd_key(Cmd::Mirror)),
            },
            Tool::Wire => tr_fmt!(
                "Click start and corner points · {} toggles corner direction · {} toggles routing around symbols · ends automatically on a connection · {} or double click ends the wire · Esc or right click to finish",
                self.key(Action::WireCorner.id()),
                self.key(Action::Autoroute.id()),
                self.key(finish)
            ),
            Tool::Text => tr("Click to place a text · Esc or right click to finish").to_string(),
            Tool::Line | Tool::Rect | Tool::Ellipse | Tool::Markup(MarkupKind::Line | MarkupKind::Rect | MarkupKind::Cloud, _) => tr("Click start point, click end point · Esc or right click to finish").to_string(),
            Tool::Circle => tr("Click the centre, then a point of the circle · Esc or right click to finish").to_string(),
            Tool::Arc => tr("Click the centre, the start point and the end point (counter-clockwise) · Esc or right click to finish").to_string(),
            Tool::Sector => tr("Click the centre, the start point and the end point of the sector (counter-clockwise) · Esc or right click to finish").to_string(),
            Tool::Polyline | Tool::Polygon => tr_fmt!("Click the corner points · double click, {} or right click ends the shape · Esc to finish", self.key(finish)),
            Tool::Spline => tr_fmt!("Click the points the curve runs through · double click, {} or right click ends the spline · Esc to finish", self.key(finish)),
            Tool::Dimension(_) => tr("Click the two points to measure, then the position of the dimension line · Esc or right click to finish").to_string(),
            Tool::ConnDef => tr("Click on a wire: the point defines number, colour, cross-section and cable core of the connection · Esc or right click to finish").to_string(),
            Tool::Junction(JunctionKind::Tee) => tr_fmt!(
                "Click where three wires meet: the T-junction names the device the wires start from and the order of their targets · {} turns it where no wires meet yet · Esc or right click to finish",
                self.cmd_key(Cmd::Rotate)
            ),
            Tool::Junction(JunctionKind::Corner) => tr_fmt!(
                "Click where two wires meet at a right angle, or where connection points face each other across the corner: with Auto-connect on, wires are drawn to it · {} turns it · Esc or right click to finish",
                self.cmd_key(Cmd::Rotate)
            ),
            Tool::Junction(JunctionKind::Crossing) => tr_fmt!(
                "Click where two wires cross: the crossing connects them and leads each end of its line straight on first, then across · {} turns it · Esc or right click to finish",
                self.cmd_key(Cmd::Rotate)
            ),
            Tool::Junction(JunctionKind::Bridge) => tr_fmt!(
                "Click where four wires meet: the bridge leads the connection from one side to the three others, the opposite side first · {} turns it · Esc or right click to finish",
                self.cmd_key(Cmd::Rotate)
            ),
            Tool::CableDef if self.cable_target.is_empty() => tr("Draw a line across the wires that are cores of a new cable · Esc or right click to finish").to_string(),
            Tool::CableDef => tr_fmt!("Draw a line across the wires that are cores of cable {} · Esc or right click to finish", self.cable_target),
            Tool::StructureBox => tr("Click two corners of the structure box, then set its identifiers in the properties · Esc or right click to finish").to_string(),
            Tool::Region => tr_fmt!("Click the corners of the region · double click, {} or right click ends the outline, then set its identifiers in the properties · Esc to finish", self.key(finish)),
            Tool::Insert => tr("Click to insert · Esc cancel").to_string(),
            Tool::Comment => tr("Click to place a comment").to_string(),
            Tool::Markup(..) => tr("Click to place the markup text").to_string(),
        }
    }

    /// Where Paste puts the items: at the cursor over the page, else at the last
    /// point clicked, else near the top left corner of the drawing area.
    pub fn paste_point(&self) -> P {
        self.hover.map(|q| q.snap(self.grid)).or(self.last_point).unwrap_or(self.frame.area().min + p(20.0, 20.0))
    }

    /// Notes `clip`, put on the clipboard as `text`, as copied from the page `page_id`.
    pub fn copied(&mut self, clip: Clip, text: String, page_id: u64) {
        (self.clip, self.clip_text, self.clip_page) = (Some(clip), text, Some(page_id));
    }

    /// Another project was opened: its pages are not the page the clip was copied
    /// from nor the pages of the views kept for View back and View forward, even where
    /// their ids are the same.
    pub fn project_replaced(&mut self) {
        self.forget_views();
        self.clip_page = None;
        self.coords.project_replaced();
        self.key_cursor.hide();
    }

    /// True when `text` is the clip copied last (line ends and surrounding space aside).
    fn is_copied(&self, text: &str) -> bool {
        let plain = |t: &str| t.trim().replace("\r\n", "\n");
        !self.clip_text.is_empty() && plain(&self.clip_text) == plain(text)
    }

    /// Where Paste puts `clip` (clipboard text `text`) on page `page_i`: at its own
    /// coordinates when its drawing lies in the drawing area of that page; on the page
    /// it was copied or cut from, on a page holding a copy of it at those coordinates,
    /// or where it does not fit, at the paste point.
    pub fn paste_at(&self, prj: &Project, page_i: usize, clip: &Clip, text: &str) -> P {
        let page = &prj.pages[page_i];
        let here = (self.is_copied(text) && self.clip_page == Some(page.id)) || holds_copy(page, clip);
        let b = drawing_extent(prj, clip);
        let area = openecraft_core::frame::of_page(prj, page_i).area();
        if clip.anchor.is_none() && !here && area.contains(b.min) && area.contains(b.max) {
            clip.bounds().min
        } else {
            self.paste_point()
        }
    }

    /// Pastes `clip` (clipboard text `text`) on a page ([`Editor::paste_at`]); a clip
    /// of another program becomes the clip of Home › Paste.
    pub fn paste(&mut self, prj: &mut Project, page_i: usize, clip: &Clip, text: &str) -> BTreeSet<u64> {
        let at = self.paste_at(prj, page_i, clip, text);
        if !self.is_copied(text) {
            (self.clip, self.clip_text, self.clip_page) = (Some(clip.clone()), text.to_string(), None);
        }
        ops::paste(prj, page_i, clip, at)
    }

    /// True while a multi-click operation (wire, rectangle) is in progress.
    pub fn busy(&self) -> bool {
        self.wire_start.is_some() || !self.pts.is_empty() || !matches!(self.drag, Drag::None) || self.text_frame.is_some()
    }

    /// What Esc cancels first, on the page and in the coordinate window: picking the base
    /// point, else the wire or shape drawn. False when there was nothing to cancel (the page
    /// then ends the tool, the window closes).
    pub fn cancel_step(&mut self) -> bool {
        if self.coords.picking_base {
            self.coords.picking_base = false;
            true
        } else if self.wire_start.is_some() || !self.pts.is_empty() {
            self.wire_start = None;
            self.pts.clear();
            true
        } else {
            false
        }
    }

    pub fn cancel(&mut self) {
        self.wire_start = None;
        self.pts.clear();
        self.drag = Drag::None;
        self.coords.picking_base = false;
        self.text_frame = None;
    }

    /// Another page is shown: the operation in progress, the selection and the keyboard
    /// cursor belonged to the page before.
    pub fn leave_page(&mut self) {
        self.cancel();
        self.selection.clear();
        self.key_cursor.hide();
        self.snap_found = None;
        self.snap_held = None;
    }

    fn s2w(&self, rect: Rect, s: Pos2) -> P {
        p((s.x - rect.min.x - self.offset.x) / self.zoom, (s.y - rect.min.y - self.offset.y) / self.zoom)
    }

    fn w2s(&self, rect: Rect, q: P) -> Pos2 {
        pos2(rect.min.x + self.offset.x + q.x * self.zoom, rect.min.y + self.offset.y + q.y * self.zoom)
    }

    /// Where the point `q` of the page was on the screen in the last frame.
    pub fn to_screen(&self, q: P) -> Pos2 {
        self.w2s(self.screen, q)
    }

    pub fn fit(&mut self, size: Vec2) {
        let margin = 16.0;
        let (w, h) = self.frame.size();
        self.zoom = ((size.x - 2.0 * margin) / w).min((size.y - 2.0 * margin) / h).max(0.1);
        self.offset = vec2((size.x - w * self.zoom) / 2.0, (size.y - h * self.zoom) / 2.0);
    }

    /// Zooms about the middle of the canvas (View › Zoom).
    pub fn zoom_center(&mut self, factor: f32) {
        let rect = Rect::from_min_size(Pos2::ZERO, self.canvas_size);
        self.zoom_at(rect, rect.center(), factor);
    }

    fn zoom_at(&mut self, rect: Rect, screen: Pos2, factor: f32) {
        let before = self.s2w(rect, screen);
        self.zoom = (self.zoom * factor).clamp(0.4, 80.0);
        let after = self.w2s(rect, before);
        self.offset += screen - after;
    }

    /// The selection with the connection points of the device boxes in it: what moves,
    /// turns, copies and deletes.
    pub fn items(&self, prj: &Project, page_i: usize) -> BTreeSet<u64> {
        device_boxes::with_points(prj, page_i, &self.selection)
    }

    /// The end of a selected wire under `q` (world): wire id, is end `a`, its place.
    fn wire_end_hit(&self, prj: &Project, page_i: usize, q: P) -> Option<(u64, bool, P)> {
        if self.tool != Tool::Select {
            return None;
        }
        let tol = (crate::env::grip_hit() / self.zoom).max(0.3);
        let ends = prj.pages[page_i].wires.iter().filter(|w| self.selection.contains(&w.id)).flat_map(|w| [(w.id, true, w.a), (w.id, false, w.b)]);
        ends.map(|e| (e.2.dist(q), e)).filter(|(d, _)| *d <= tol).min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
    }

    /// The grips of the single selected item that can be dragged: none for several
    /// selected items or on a page that cannot be changed.
    fn selected_grips(&self, prj: &Project, page_i: usize) -> (u64, Vec<(Grip, P)>) {
        let editable = prj.pages[page_i].is_editable() && !self.read_only;
        match (self.tool == Tool::Select && editable && self.selection.len() == 1).then(|| *self.selection.iter().next().unwrap()) {
            Some(id) => (id, grips::grips(prj, page_i, id)),
            None => (0, Vec::new()),
        }
    }

    /// The grip of the single selected item under `q` (world).
    fn grip_hit(&self, prj: &Project, page_i: usize, q: P) -> Option<(u64, Grip)> {
        let tol = (crate::env::grip_hit() / self.zoom).max(0.3);
        let (id, grips) = self.selected_grips(prj, page_i);
        grips.into_iter().map(|(g, at)| (at.dist(q), g)).filter(|(d, _)| *d <= tol).min_by(|x, y| x.0.total_cmp(&y.0)).map(|(_, g)| (id, g))
    }

    /// The turning handle of the single selected item that can be turned (screen): the
    /// point it grows from on the item, the handle, and the middle it turns about.
    fn turn_handle(&self, prj: &Project, page_i: usize, rect: Rect) -> Option<(Pos2, Pos2, P)> {
        let editable = prj.pages[page_i].is_editable() && !self.read_only;
        if self.tool != Tool::Select || !editable || self.selection.len() != 1 {
            return None;
        }
        let id = *self.selection.iter().next()?;
        let (pivot, base) = grips::turn_handle(&prj.pages[page_i], id)?;
        let (c, b) = (self.w2s(rect, pivot), self.w2s(rect, base));
        // While turning the handle follows the pointer.
        let dir = match (&self.drag, self.hover) {
            (Drag::Turn { .. }, Some(q)) => self.w2s(rect, q) - c,
            _ => b - c,
        };
        let dir = if dir.length() < 0.5 { vec2(0.0, -1.0) } else { dir.normalized() };
        let base = if matches!(self.drag, Drag::Turn { .. }) { c + dir * (b - c).length() } else { b };
        Some((base, base + dir * TURN_HANDLE, pivot))
    }

    /// Selects and centres the item `id` of the page `page_i` (0: none, only clears the
    /// selection).
    pub fn show_item(&mut self, prj: &Project, page_i: usize, id: u64) {
        self.cancel();
        self.selection.clear();
        if id == 0 {
            return;
        }
        self.selection.insert(id);
        if let Some(b) = ops::item_bounds(&prj.symbol_table(), &prj.pages[page_i], id) {
            if self.zoom < 3.0 {
                self.zoom = 4.0;
            }
            self.center_on = Some(b.center());
        }
    }

    /// An editor for a second page: the settings of the user and the clip of this one,
    /// its own view and selection, fitted to the page when first drawn.
    pub fn for_second_page(&self) -> Editor {
        let mut e = Editor::default();
        e.take_settings(self);
        e
    }

    /// The settings of the user that all pages share (keys, gestures, grid, snaps,
    /// connecting, what is shown, the active layer) and the clip, taken from `from`.
    fn take_settings(&mut self, from: &Editor) {
        self.shortcuts = from.shortcuts.clone();
        self.gestures = from.gestures.clone();
        self.show_grid = from.show_grid;
        self.full_crosshair = from.full_crosshair;
        (self.grid, self.user_grid) = (from.user_grid(), None);
        self.show_pins = from.show_pins;
        self.snap_kinds = from.snap_kinds;
        self.autoconnect = from.autoconnect;
        self.keep_connections = from.keep_connections;
        self.autoroute = from.autoroute;
        self.show_macro_boxes = from.show_macro_boxes;
        self.show_revision_marks = from.show_revision_marks;
        self.review_layer = from.review_layer;
        self.active_layer = from.active_layer.clone();
        self.clip = from.clip.clone();
        self.clip_text = from.clip_text.clone();
        self.clip_page = from.clip_page;
        self.coords.take_settings(&from.coords);
    }

    /// Another page becomes the one worked in (a second page was clicked): `to` takes
    /// the settings, the clip and the tool with what it places; this one stops what it
    /// was doing and goes back to selecting. Its view and selection stay.
    pub fn hand_over(&mut self, to: &mut Editor) {
        // Picking the base point goes along; `cancel` would end it.
        let picking = std::mem::take(&mut self.coords.picking_base);
        self.key_cursor.hide();
        self.cancel();
        to.cancel();
        to.take_settings(self);
        self.coords.picking_base = picking;
        self.coords.hand_over(&mut to.coords);
        to.tool = std::mem::replace(&mut self.tool, Tool::Select);
        to.place_rot = self.place_rot;
        to.place_mirror = self.place_mirror;
        to.symbol_proto = self.symbol_proto.clone();
        to.place_ctx = std::mem::take(&mut self.place_ctx);
        to.insert = self.insert.take();
        to.insert_macro = self.insert_macro.take();
        to.text_proto = self.text_proto.take();
        to.place_once = self.place_once.take();
        to.place_tag = self.place_tag.take();
        to.place_part = self.place_part.take();
        to.linked.clear();
        if to.tool != Tool::Select {
            to.selection.clear();
        }
    }

    /// Selects the items `ids` of the page `page_i` (cross selection); `centre` moves
    /// the view to the first one, at the zoom it has.
    pub fn select_items(&mut self, prj: &Project, page_i: usize, ids: &[u64], centre: bool) {
        self.cancel();
        self.selection = ids.iter().copied().collect();
        let first = ids.first().and_then(|id| ops::item_bounds(&prj.symbol_table(), prj.pages.get(page_i)?, *id));
        if let Some(b) = first.filter(|_| centre) {
            self.center_on = Some(b.center());
        }
    }

    /// Ctrl + click (the key that opens links) on a cross reference: leads to its page.
    fn follow_link(&self, prj: &Project, idx: &Index, page_i: usize, w: P, mods: egui::Modifiers, out: &mut CanvasOutput) -> bool {
        if !self.gestures.held(Role::OpenLink, mods) {
            return false;
        }
        let Some(target) = self.link_at(prj, idx, page_i, w) else { return false };
        out.goto = Some(target);
        true
    }

    /// The page a cross reference drawn at `q` on the page `page_id` leads to.
    fn linked_page(&self, page_id: u64, q: P) -> Option<usize> {
        if self.page_links_of != Some(page_id) {
            return None;
        }
        [0.0, self.link_tolerance()].into_iter().find_map(|tol| self.page_links.iter().find(|(r, _)| r.expand(tol).contains(q))).map(|l| l.1)
    }

    /// How far beside a cross reference a click still follows it (mm).
    fn link_tolerance(&self) -> f32 {
        (2. / self.zoom).max(0.3)
    }

    /// The cross reference at `q`: the page it leads to and the function it names
    /// there: the counterpart of an interruption point, the contact of a coil, the coil
    /// of a contact (0 for references to other devices).
    pub fn link_at(&self, prj: &Project, idx: &Index, page_i: usize, q: P) -> Option<(usize, u64)> {
        let page = &prj.pages[page_i];
        let target = self.linked_page(page.id, q)?;
        // The references of one text touch: the one under the pointer wins over one within the tolerance.
        let counterpart = [0.0, self.link_tolerance()].into_iter().find_map(|tol| {
            page.symbols.iter().find_map(|s| {
                let def = prj.symbol(&s.sym)?;
                let links = render::symbol_targets(prj, idx, page_i, &def, s);
                links.iter().find(|(r, ..)| r.expand(tol).contains(q)).map(|&(_, to, id)| (to, id))
            })
        });
        Some(counterpart.unwrap_or((target, 0)))
    }

    /// Hit test: returns the id of the item under `q` (world), preferring texts and
    /// electrical symbols. Decorative symbols stay behind wires and their
    /// definitions. Items on hidden or locked layers are skipped. For the pointer of a
    /// frame (hover, cursor, status line, simulation hover): shapes, dimensions and images are hit once their fields
    /// are loaded, so that it never waits on the disk.
    pub fn hit(&self, prj: &Project, page_i: usize, q: P) -> Option<u64> {
        self.hit_with(prj, page_i, q, prj.pages[page_i].graphics_ready())
    }

    /// [`Self::hit`] for a user action (click, right click, drag start, simulation click): shapes,
    /// dimensions and images are always hit (their fields load).
    pub fn hit_for_action(&self, prj: &Project, page_i: usize, q: P) -> Option<u64> {
        self.hit_with(prj, page_i, q, Some(prj.pages[page_i].graphics()))
    }

    /// [`Self::hit`] with the drawn fields `drawn` of the page (none: no drawn item is hit).
    fn hit_with(&self, prj: &Project, page_i: usize, q: P, drawn: Option<PageGraphics<'_>>) -> Option<u64> {
        let page = &prj.pages[page_i];
        let tol = (8.0 / self.zoom).max(0.4);
        let usable = |layer: &str| graphics::shown(prj, layer, false) && !graphics::locked(prj, layer);
        let ix = self.page_index(prj, page_i);
        let near = ix.near(q, tol.max(1.2) + 0.01);
        if self.core_label_page == Some(page.id) {
            if let Some((id, _, _)) = self.core_label_hits.iter().find(|(_, _, r)| r.expand((2. / self.zoom).max(0.3)).contains(q)) { return Some(*id); }
            if let Some(l) = self.wire_label_at(prj, q) { return Some(l.wire); }
        }
        for t in near.of(Kind::Text).iter().map(|i| &page.texts[*i]).filter(|t| usable(&t.layer)) {
            if render::text_bounds(prj, page_i, t).expand(tol * 0.5).contains(q) {
                return Some(t.id);
            }
        }
        let mut best: Option<(f32, u64)> = None;
        let mut graphic: Option<(f32, u64)> = None;
        for s in near.of(Kind::Symbol).iter().map(|i| &page.symbols[*i]) {
            let Some(def) = prj.symbol(&s.sym) else { continue };
            let b = s.bounds(&def);
            // A device box is picked at its outline: what is inside stays selectable.
            if device_boxes::is_box(s) && !device_boxes::outline_hit(b, q, tol) {
                continue;
            }
            if b.expand(tol * 0.5).contains(q) {
                let d = b.center().dist(q) / (b.width() + b.height()).max(1.0);
                let candidate = if def.func == openecraft_core::symbols::Func::Graphic { &mut graphic } else { &mut best };
                if candidate.map(|(bd, _)| d < bd).unwrap_or(true) {
                    *candidate = Some((d, s.id));
                }
            }
        }
        if let Some((_, id)) = best {
            return Some(id);
        }
        for c in near.of(Kind::CableDef).iter().map(|i| &page.cable_defs[*i]) {
            if render::cable_def_text_bounds(prj, page, c).iter().any(|r| r.contains(q)) { return Some(c.id); }
        }
        if let Some(c) = near.of(Kind::ConnDef).iter().map(|i| &page.conn_defs[*i]).find(|c| c.pos.dist(q) <= tol.max(1.2)) {
            return Some(c.id);
        }
        if let Some(j) = near.of(Kind::Junction).iter().map(|i| &page.junctions[*i]).find(|j| j.pos.dist(q) <= tol.max(1.2)) {
            return Some(j.id);
        }
        for w in near.of(Kind::Wire).iter().map(|i| &page.wires[*i]) {
            if w.distance_to(q) <= tol {
                return Some(w.id);
            }
        }
        if let Some(c) = near.of(Kind::CableDef).iter().map(|i| &page.cable_defs[*i]).find(|c| dist_to_segment(q, c.a, c.b) <= tol) {
            return Some(c.id);
        }
        if let Some((_, id)) = graphic {
            return Some(id);
        }
        if let Some(d) = drawn.and_then(|g| near.of(Kind::Dimension).iter().map(|i| &g.dimensions()[*i]).find(|d| usable(&d.layer) && graphics::dim_hit(d, q, tol))) {
            return Some(d.id);
        }
        if let Some(s) = drawn.and_then(|g| near.of(Kind::Shape).iter().map(|i| &g.shapes()[*i]).find(|s| usable(&s.layer) && graphics::shape_hit(s, q, tol))) {
            return Some(s.id);
        }
        // A structure box is picked at its outline, so that clicks inside reach its devices.
        if let Some(b) = near.of(Kind::StructureBox).iter().map(|i| &page.structure_boxes[*i]).find(|b| structure_boxes::outline_distance(b, q) <= tol) {
            return Some(b.id);
        }
        // A region likewise, the nearest outline of those under the pointer.
        let region = page.regions.iter().filter(|r| r.bounds().expand(tol).contains(q)).map(|r| (r.outline_distance(q), r.id)).filter(|(d, _)| *d <= tol).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = region {
            return Some(id);
        }
        drawn.and_then(|g| near.of(Kind::Image).iter().map(|i| &g.images()[*i]).find(|i| usable(&i.layer) && graphics::image_hit(i, q))).map(|i| i.id)
    }

    /// The spatial index of page `page_i`: kept while the analysis of the project, the
    /// page and the number of its items stay the same (and, while an edit may not be
    /// committed yet, the frame), built afresh for every call when no analysis is known.
    fn page_index(&self, prj: &Project, page_i: usize) -> Arc<PageIndex> {
        let page = &prj.pages[page_i];
        let Some(analysis) = self.index_analysis else { return Arc::new(PageIndex::of_page(prj, page_i)) };
        let (dimensions, shapes, images) = page.graphics_ready().map_or((0, 0, 0), |g| (g.dimensions().len(), g.shapes().len(), g.images().len()));
        let key = (
            page.id,
            analysis,
            self.index_frame,
            [page.texts.len(), page.symbols.len(), page.cable_defs.len(), page.conn_defs.len(), page.junctions.len(), page.wires.len(), dimensions, shapes, page.structure_boxes.len(), images],
        );
        let mut cache = self.page_index.lock().unwrap_or_else(|e| e.into_inner());
        match cache.as_ref().filter(|(k, _)| *k == key) {
            Some((_, ix)) => ix.clone(),
            None => {
                let ix = Arc::new(PageIndex::of_page(prj, page_i));
                *cache = Some((key, ix.clone()));
                ix
            }
        }
    }

    /// The placed wire label drawn under `q` (on a layer that is shown).
    fn wire_label_at(&self, prj: &Project, q: P) -> Option<&render::PlacedWireLabel> {
        let tol = (2. / self.zoom).max(0.3);
        self.wire_labels.iter().rev().find(|l| graphics::shown(prj, &l.layer, false) && !graphics::locked(prj, &l.layer) && in_corners(&l.corners(), q, tol))
    }

    /// A text of a wire under `q`, or the tag block, a placed property or another text of a
    /// selected symbol.
    fn prop_hit(&self, prj: &Project, idx: &Index, page_i: usize, q: P) -> Option<PropHandle> {
        let page = &prj.pages[page_i];
        if let Some((id, which, _)) = self.core_label_hits.iter().find(|(_,_,r)| r.expand((2. / self.zoom).max(0.3)).contains(q)) {
            return Some(PropHandle(*id, FieldKey::Core(*which)));
        }
        if let Some(l) = self.wire_label_at(prj, q) {
            return Some(PropHandle(l.wire, FieldKey::Label(l.index)));
        }
        for s in page.symbols.iter().filter(|s| self.selection.contains(&s.id)) {
            let def = prj.symbol(&s.sym);
            for (i, r) in render::props_bounds(prj, page_i, s, def.as_deref()).into_iter().enumerate() {
                if r.expand(0.3).contains(q) {
                    return Some(PropHandle(s.id, FieldKey::Prop(i)));
                }
            }
            let Some(def) = def else { continue };
            if let Some(l) = render::pin_label_places(prj, idx, page_i, &def, s).iter().find(|l| l.bounds.expand(0.2).contains(q)) {
                let pin = if def.pins.len() == 1 { FieldKey::OnlyPin } else { FieldKey::Pin(l.pin) };
                return Some(PropHandle(s.id, pin));
            }
            if render::tag_block_bounds(prj, idx, page_i, &def, s).is_some_and(|r| r.expand(0.3).contains(q)) {
                return Some(PropHandle(s.id, FieldKey::Tag));
            }
            if let Some((t, _)) = render::interruption_text_bounds(prj, idx, page_i, &def, s).into_iter().find(|(_, r)| r.expand(0.3).contains(q)) {
                return Some(PropHandle(s.id, FieldKey::Intr(t)));
            }
            if render::contact_image(prj, idx, page_i, &def, s).is_some_and(|c| c.bounds().expand(0.3).contains(q)) {
                return Some(PropHandle(s.id, FieldKey::ContactImage));
            }
        }
        None
    }

    /// Does `q` touch a connection point, an existing wire or a T-junction (to end a
    /// wire there)?
    fn is_connection(symbols: &Symbols, page: &Page, q: P) -> bool {
        let pin = page.symbols.iter().any(|s| {
            symbols.get(&s.sym)
                .map(|d| (0..d.pins.len()).any(|i| d.pin_world(i, s.pos, s.rot, s.mirror).same(q)))
                .unwrap_or(false)
        });
        pin || page.wires.iter().any(|w| w.a.same(q) || w.b.same(q) || w.contact_inside(q)) || page.junctions.iter().any(|j| j.pos.same(q))
    }

    /// The connection symbol the tool would place at `q`: a T-junction or a corner
    /// turned to take the wires there and, with Auto-connect on, the most facing
    /// connection points; else (and among equal turns) in the tool's direction.
    fn junction_at(&self, prj: &Project, page: &Page, q: P, kind: JunctionKind) -> Junction {
        let proto = if self.symbol_proto.kind == kind { self.symbol_proto.clone() } else { Junction::new(kind, q) };
        routing::orient_junction(&prj.symbol_table(), page, Junction { pos: q, ..proto }, self.autoconnect)
    }

    fn wire_path(&mut self, prj: &Project, page: &Page, a: P, b: P) -> Vec<P> {
        if self.autoroute {
            if let Some((ca, cb, path)) = &self.route_cache {
                if ca.same(a) && cb.same(b) {
                    return path.clone();
                }
            }
            let path = routing::route(&prj.symbol_table(), page, self.frame.area(), a, b);
            self.route_cache = Some((a, b, path.clone()));
            return path;
        }
        if a.x == b.x || a.y == b.y {
            return vec![a, b];
        }
        let corner = if self.wire_hfirst { p(b.x, a.y) } else { p(a.x, b.y) };
        vec![a, corner, b]
    }

    /// Point on a wire for a connection definition: the grid point if it is on a
    /// wire, otherwise the nearest point of a wire close to the pointer.
    fn wire_point(&self, page: &Page, world: P, snapped: P) -> Option<P> {
        if conndef::wire_at(page, snapped).is_some() {
            return Some(snapped);
        }
        let tol = (8.0 / self.zoom).max(0.4);
        let w = page.wires.iter().find(|w| w.distance_to(world) <= tol)?;
        if w.bend.is_some() { return Some(w.point_at(w.drag_parameter(world))); }
        let ab = w.b - w.a;
        let l2 = ab.x * ab.x + ab.y * ab.y;
        let t = if l2 > 0.0 { (((world.x - w.a.x) * ab.x + (world.y - w.a.y) * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let q = w.a + ab * t;
        // Whole millimetres along axis parallel wires.
        Some(if w.a.x == w.b.x { p(w.a.x, q.y.round()) } else if w.a.y == w.b.y { p(q.x.round(), w.a.y) } else { q })
    }

    fn crosshair_point(&self, page: &Page, world: P, snapped: P) -> P {
        match self.tool {
            Tool::Select | Tool::Comment | Tool::Markup(..) => world,
            Tool::ConnDef => self.wire_point(page, world, snapped).unwrap_or(snapped),
            _ => snapped,
        }
    }

    /// Loads textures of the page's images and of the pictures of its title block
    /// and report form that are new or changed.
    fn update_textures(&mut self, ctx: &egui::Context, prj: &Project, page_i: usize) {
        // Nothing to load while the drawn fields are not: drawing never waits on the disk.
        for img in prj.pages[page_i].graphics_ready().map_or(&[][..], |g| g.images()) {
            let fp = fingerprint(&img.file);
            if self.textures.get(&img.id).is_some_and(|t| t.0 == fp) {
                continue;
            }
            let tex = decode_image(ctx, &img.file).map(|ci| ctx.load_texture(format!("page-image-{}", img.id), ci, egui::TextureOptions::LINEAR));
            self.textures.insert(img.id, (fp, tex));
        }
        load_pictures(ctx, &mut self.textures, &openecraft_core::forms::page_pictures(prj, page_i));
    }

    #[allow(clippy::too_many_lines)]
    pub fn ui(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, idx: &Index, an: &Analysis) -> CanvasOutput {
        let mut out = CanvasOutput::default();
        let dark = ui.visuals().dark_mode;
        let pal = Palette::new(dark);
        self.coords.inches = openecraft_core::us::inches(prj);
        self.track_first_selected();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        take_keys(ui, &resp);
        let rect = resp.rect;
        self.canvas_size = rect.size();
        self.screen = rect;
        let frame = openecraft_core::frame::of_page(prj, page_i);
        if frame.size() != self.frame.size() {
            self.fit_pending = true;
        }
        self.frame = frame;
        self.follow_page_grid(prj.pages.get(page_i).and_then(openecraft_core::model::Page::own_grid));
        // Wait for a sensible canvas size (the first web frame can be tiny).
        if self.fit_pending && rect.width() > 200.0 && rect.height() > 150.0 {
            self.fit(rect.size());
            self.fit_pending = false;
            self.view_jumped();
        }
        if let Some(c) = self.center_on.take() {
            self.offset = rect.size() / 2.0 - vec2(c.x, c.y) * self.zoom;
            self.view_jumped();
        }

        // ------------------------------------------------------------ navigation
        // Wheel, trackpad and touch: CAD style zoom around the cursor, no smoothing.
        let gesture = openecraft_ui::nav::read(ui, &resp);
        self.offset += gesture.pan;
        if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
            self.zoom_at(rect, at, gesture.zoom);
        }
        let panning = self.gestures.dragged(MouseAction::PanView, &resp, ui.input(|i| i.modifiers));
        if panning {
            self.offset += resp.drag_delta();
        }
        self.track_view(prj, page_i, ui.input(|i| i.time));
        // Fingers navigating, or the left button panning with a modifier, leave out the
        // selection window; a move already under way goes on.
        let navigating = gesture.touch || (panning && resp.dragged_by(PointerButton::Primary));
        if navigating && matches!(self.drag, Drag::Box { .. }) {
            self.drag = Drag::None;
        }
        let pointer_tools = !navigating || !matches!(self.drag, Drag::None);

        let locked = prj.pages[page_i].locked;
        let editable = prj.pages[page_i].is_editable() && !self.read_only;
        // Not where a window, menu or popup lies over the canvas (crosshair, previews,
        // hits); a press or drag that started on the canvas keeps the pointer.
        let covered = |p: Pos2| ui.ctx().layer_id_at(p).is_some_and(|l| l != ui.layer_id()) && !resp.is_pointer_button_down_on();
        let ptr = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p) && !covered(*p));
        // The keyboard cursor stands for the pointer while it is shown; the mouse moved or
        // pressed over the page takes over again.
        if ptr.is_some() && ui.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_pressed()) {
            self.key_cursor.at = None;
        }
        // Tab moves the handle in text mode; the focus egui moves by Tab (to the page or the
        // format bar) is given up.
        if self.text_mode && self.text_frame.is_none() && self.keys_active && self.text_tab(ui) {
            ui.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
        let kb = self.keys_active && !ui.ctx().egui_wants_keyboard_input();
        // Enter that ends a field drawn before the page is still in the input though the field
        // has given up the keys; a question over the window and a button held keep them too.
        let typed_elsewhere = std::mem::replace(&mut self.key_cursor.typing, ui.ctx().egui_wants_keyboard_input());
        let cursor_kb = kb && !typed_elsewhere && ui.ctx().memory(|m| m.top_modal_layer().is_none()) && !ui.input(|i| i.pointer.any_down());
        self.cursor_keys(ui, prj, page_i, rect, ptr.map(|s| self.s2w(rect, s)), cursor_kb, &mut out);
        let key_at = self.key_cursor.on(prj.pages[page_i].id);
        // Where the mouse is, and where the tools work: at the keyboard cursor while it is shown.
        let mouse_at = ptr.map(|s| self.s2w(rect, s)).filter(|_| key_at.is_none());
        let world = key_at.or(mouse_at);
        if pointer_tools {
            self.plan_page(ui, &resp, rect, prj, an, page_i, mouse_at, &mut out);
        }
        // Hit the actual galley drawn at this zoom/DPI, rather than an estimated
        // model text box. This also gives unselected texts their own drag target.
        self.core_labels = render::core_labels_with_index(prj, idx, page_i);
        self.core_label_page = Some(prj.pages[page_i].id);
        self.core_label_hits = self.core_labels.iter().map(|l| {
            let galley = ui.painter().layout_no_wrap(l.text.clone(), FontId::proportional(openecraft_core::text_height::em(render::SMALL_SIZE, openecraft_core::text_height::UBUNTU_LIGHT_CAP) * self.zoom), Color32::WHITE);
            let size = galley.size() / self.zoom;
            let dx = match l.anchor { Anchor::Left => 0., Anchor::Center => -size.x / 2., Anchor::Right => -size.x };
            let dy = text_top(&galley, render::SMALL_SIZE * self.zoom, l.v) / self.zoom;
            let min = l.pos + p(dx, dy);
            (l.wire, l.which, R::from_points(min, min + p(size.x, size.y)))
        }).collect();
        self.wire_labels = render::placed_wire_labels(prj, (&an.netlist, &an.open), page_i);
        if self.text_mode {
            self.update_text_fields(prj, idx, an, page_i);
        } else {
            self.text_fields.clear();
            self.text_active.clear();
        }
        // Connection points and wire ends off the grid are invisible grid lines.
        // A symbol dragged in snaps by itself, also while a place tool is in use (it is
        // still hovered in the frame of the release).
        let placing = resp.dnd_hover_payload::<PlacePayload>().map(|pl| (pl.symbol, false)).or(match self.tool {
            Tool::Place(key) => Some((key, true)),
            _ => None,
        });
        let drop_hover = resp.dnd_hover_payload::<PlacePayload>().is_some() || resp.dnd_hover_payload::<PartDrag>().is_some();
        self.index_analysis = Some(an.id);
        // The front ends commit an edit (and analyse it) only when the pointer is up and
        // no field has the focus; until then the items may change under the same analysis.
        let editing = ui.input(|i| i.pointer.any_down()) || ui.memory(|m| m.focused().is_some()) || self.busy();
        self.index_frame = editing.then(|| ui.ctx().cumulative_pass_nr());
        self.snap_found = None;
        let needs_snap = !self.tool.is_review() && (self.tool != Tool::Select || resp.clicked_by(PointerButton::Primary) || drop_hover);
        let snapped = if needs_snap {
            // A part dragged in is placed at its origin: no object snaps either.
            world.map(|w| if key_at.is_some() { w } else if resp.dnd_hover_payload::<PartDrag>().is_some() { self.grid_snap_pointer(prj, page_i, an.id, w, placing) } else { self.snap_pointer(prj, page_i, an.id, w, placing) })
        } else {
            None
        };
        self.hover = world;
        // New items never go onto a hidden or locked layer.
        if !layer_usable(prj, &self.active_layer) {
            self.active_layer.clear();
        }
        // A click into the page takes the keys from a text field.
        if resp.hovered() && ui.input(|i| i.pointer.any_pressed()) {
            ui.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }

        // ------------------------------------------------------------ keyboard
        if kb {
            self.keyboard(ui, prj, page_i, &mut out);
            if self.text_mode && editable && self.text_frame.is_none() {
                self.text_arrows(ui, prj, idx, page_i);
            }
        }
        // Enter on the empty field of the coordinate window.
        if std::mem::take(&mut self.coords.finish) && editable {
            self.finish_shape(prj, page_i, &mut out);
        }
        // Something dragged onto the page ends picking the base point: the drop is placed.
        if drop_hover {
            self.coords.picking_base = false;
        }

        // ------------------------------------------------------------ mouse
        if self.tool == Tool::Select && pointer_tools && !self.coords.picking_base && resp.clicked_by(PointerButton::Primary) {
            out.clicked = world;
        }
        // Right click selects what is under the cursor; the app shows the context menu.
        if self.tool == Tool::Select {
            if resp.secondary_clicked() {
                if let Some(id) = world.and_then(|w| self.hit_for_action(prj, page_i, w)) {
                    if !self.selection.contains(&id) {
                        self.selection = BTreeSet::from([id]);
                    }
                }
            }
            // An open menu must remain drawn during its command's press/release.
            let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
            if menu_open || !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
                out.response = Some(resp.clone());
            }
        }
        if self.coords.picking_base {
            // Set base point: the next click or typed point sets it for this page in this pane;
            // no tool, the simulation or the review sees it. A clicked point snaps like the
            // pointer of the Select tool, not like a symbol being placed. Fingers that navigate
            // set no point.
            let clicked = (pointer_tools && resp.clicked_by(PointerButton::Primary)).then_some(world).flatten().map(|w| self.snap_pointer(prj, page_i, an.id, w, None));
            if let Some(q) = clicked.or_else(|| self.typed.take()) {
                self.coords.set_base(prj.pages[page_i].id, q);
            }
        } else if !pointer_tools {
            // The fingers navigate.
        } else if self.tool.is_review() {
            self.review_mouse(&resp, world, &mut out);
        } else if editable && self.text_mode {
            self.text_mouse(ui, &resp, prj, an, idx, page_i, rect, world, &mut out);
        } else if editable {
            self.mouse(ui, &resp, prj, page_i, rect, world, snapped, an, idx, &mut out);
        } else if resp.dnd_hover_payload::<PartDrag>().is_some() {
            // A part dragged onto a released, locked or generated page: say why it
            // cannot be dropped here instead of ignoring it.
            ui.ctx().set_cursor_icon(egui::CursorIcon::NoDrop);
            if crate::dropped::<PartDrag>(&resp).is_some() {
                out.message = Some(tr("Parts can only be dropped onto pages that can be changed; this one is released, locked or generated").to_string());
            }
        } else if self.tool == Tool::Select {
            // Read only: select and inspect, no moves.
            if let Some(q) = self.typed.take() {
                self.select_at(prj, page_i, q, false);
            }
            self.select_mouse(ui, &resp, prj, idx, page_i, rect, world, false, &mut out);
        } else if self.typed.take().is_some() {
            out.message = Some(tr("The page is read only").to_string());
        }
        let pointer_hit = world.and_then(|w| self.hit(prj, page_i, w));
        let pointer_prop = if self.tool == Tool::Select {
            world.and_then(|w| self.prop_hit(prj, idx, page_i, w))
        } else {
            None
        };
        let pointer_end = world.and_then(|w| self.wire_end_hit(prj, page_i, w)).is_some();
        let pointer_turn = ptr.is_some_and(|s| self.turn_handle(prj, page_i, rect).is_some_and(|(_, h, _)| h.distance(s) <= TURN_HANDLE_HIT));
        let pointer_grip = world.filter(|_| !pointer_turn).and_then(|w| self.grip_hit(prj, page_i, w)).map(|(id, g)| (g, grips::frame_angle(&prj.pages[page_i], id)));
        self.cursor(ui, prj.pages[page_i].id, mouse_at, editable, pointer_hit, (pointer_prop.is_some(), pointer_end, pointer_grip, pointer_turn));

        // ------------------------------------------------------------ drawing
        self.update_textures(ui.ctx(), prj, page_i);
        painter.rect_filled(rect, 0.0, pal.canvas);
        let page_rect = Rect::from_min_max(self.w2s(rect, p(0.0, 0.0)), self.w2s(rect, p(self.frame.width(), self.frame.height())));
        painter.rect_filled(page_rect.translate(vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(60));
        painter.rect_filled(page_rect, 0.0, pal.paper);
        if self.show_grid && editable && self.zoom * self.grid >= 7.0 {
            self.draw_grid(&painter, rect, &pal);
        }

        let mut opts = Opts {
            selected: self.items(prj, page_i),
            show_pins: self.show_pins || self.tool == Tool::Wire,
            hide_revision_marks: !self.show_revision_marks,
            review: self.review_layer || self.tool.is_review(),
            review_selected: self.review_selected,
            screen: true,
            macro_boxes: self.show_macro_boxes,
            ..Default::default()
        };
        // Highlight the complete potential of a selected wire.
        if self.selection.len() == 1 {
            let id = *self.selection.iter().next().unwrap();
            if let Some(net) = an.netlist.net_of_wire(id) {
                opts.highlight_wires = net.wires.iter().map(|w| w.1).collect::<HashSet<u64>>();
            }
        }
        for id in self.linked.iter().filter(|id| !opts.selected.contains(id)) {
            opts.symbol_inks.insert(*id, Ink::Highlight);
        }
        if let Some(live) = &self.live {
            opts.selected.clear();
            opts.highlight_wires.clear();
            opts.wire_inks = live.wires.clone();
            opts.symbol_inks = live.symbols.clone();
        }
        let origin = rect.min + self.offset;
        let mut d = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: None, mirror: None, textures: Some(&self.textures), links: Vec::new() };
        render::draw_page_with_core_labels(&mut d, prj, idx, an, page_i, &opts, &self.core_labels);
        if let Some(live) = &self.live {
            openecraft_core::simulation::live::draw(&mut d, live, self.live_phase);
        }
        self.page_links = std::mem::take(&mut d.links);
        self.page_links_of = Some(prj.pages[page_i].id);
        self.paint_plan_marks(&painter, rect, &pal);

        // Previews
        if let (Tool::Markup(kind, _), Some(&a), Some(b)) = (&self.tool, self.pts.first(), world) {
            let mut g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
            match kind {
                MarkupKind::Line => g.line(a, b, 0.5, Ink::Ghost, true),
                _ => g.rect(a, b, 0.5, Ink::Ghost, false),
            }
        }
        if self.tool == Tool::Select && !self.text_mode && matches!(self.drag, Drag::None) && !pointer_prop.is_some_and(PropHandle::is_wire) {
            self.draw_hover(&painter, rect, &pal, prj, page_i, pointer_hit, an);
        }
        if let (Some(sn), Some(pl), true) = (snapped, resp.dnd_hover_payload::<PlacePayload>(), editable) {
            if let Some(def) = prj.symbol(pl.symbol) {
                let mut g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
                let inst = SymbolInst { pos: sn, ..ops::symbol_preview(prj, &def) };
                render::draw_symbol(&mut g, &def, &inst, Ink::Ghost);
                self.autoconnect_hints(&g, prj, &prj.pages[page_i], inst);
            }
        }
        if let (Some(sn), Some(pl), true) = (snapped, resp.dnd_hover_payload::<PartDrag>(), editable) {
            // Where the dragged part lands, with its number.
            let c = self.w2s(rect, sn);
            let text = painter.layout_no_wrap(pl.number.clone(), egui::FontId::proportional(12.0), pal.ghost);
            let at = c + vec2(12.0, -12.0 - text.size().y);
            painter.rect_filled(Rect::from_min_size(at, text.size()).expand(3.0), 3.0, pal.ghost.gamma_multiply(0.18));
            painter.galley(at, text, pal.ghost);
        }
        if let (Drag::Move { applied, .. }, true) = (&self.drag, self.autoconnect) {
            let pg = &prj.pages[page_i];
            let moves_symbols = pg.symbols.iter().any(|s| self.selection.contains(&s.id)) || pg.junctions.iter().any(|j| self.selection.contains(&j.id));
            if moves_symbols && (applied.x != 0.0 || applied.y != 0.0) {
                let g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
                draw_hints(&g, &routing::autoconnect(&prj.symbol_table(), pg, &self.selection, routing::AUTOCONNECT_REACH));
            }
        }
        if let Some(w) = world {
            let placement_drag = resp.dnd_hover_payload::<PlacePayload>().is_some()
                || resp.dnd_hover_payload::<PartDrag>().is_some();
            // While something is dragged in, only it is previewed, not the tool.
            if let (Some(sn), true, false) = (snapped, editable, placement_drag) {
                let mut g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(Ink::Ghost), mirror: None, textures: None, links: Vec::new() };
                self.previews(&mut g, prj, idx, page_i, w, sn);
            }
            if (self.tool != Tool::Select || self.full_crosshair || placement_drag)
                && (editable || self.tool.is_review() || self.tool == Tool::Select)
            {
                let point = self.crosshair_point(&prj.pages[page_i], w, snapped.unwrap_or(w));
                let center = self.w2s(rect, point);
                let guides = painter.with_clip_rect(rect);
                let stroke = Stroke::new(if self.full_crosshair { 0.8 } else { 1.0 }, pal.ghost);
                for segment in crosshair_segments(rect, center, self.full_crosshair) {
                    guides.line_segment(segment, stroke);
                }
            }
        }
        let now = ui.input(|i| i.time);
        let marked = crate::env::held_key_point(self.snap_found, &mut self.snap_held, now, openecraft_core::settings::key_point_time());
        if marked.is_some() && self.snap_found.is_none() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(found) = marked.filter(|_| editable) {
            let at = self.w2s(rect, found.point);
            snap_marker(&painter.with_clip_rect(rect), at, found.kind);
            let label = tr(found.kind.name());
            painter.with_clip_rect(rect).text(at + vec2(10.0, -10.0), Align2::LEFT_BOTTOM, label, FontId::proportional(11.0), crate::style::snap());
        }
        // The base point the coordinates are shown relative to: a small cross in a circle.
        if let Some(base) = self.coords.base_on(prj.pages[page_i].id) {
            let (at, stroke) = (self.w2s(rect, base), Stroke::new(1.0, crate::style::snap()));
            let clip = painter.with_clip_rect(rect);
            clip.circle_stroke(at, 4.0, stroke);
            clip.line_segment([at + vec2(-7.0, 0.0), at + vec2(7.0, 0.0)], stroke);
            clip.line_segment([at + vec2(0.0, -7.0), at + vec2(0.0, 7.0)], stroke);
        }
        // The keyboard cursor: a square with arms, apart from the crosshair of the pointer.
        if let Some(q) = key_at {
            let (at, stroke) = (self.w2s(rect, q), Stroke::new(1.5, crate::style::snap()));
            let clip = painter.with_clip_rect(rect);
            clip.rect_stroke(Rect::from_center_size(at, vec2(10.0, 10.0)), 0.0, stroke, egui::StrokeKind::Middle);
            for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                clip.line_segment([at + d * 5.0, at + d * 12.0], stroke);
            }
        }
        if let Drag::Box { start } = self.drag {
            if let Some(ptr) = ptr {
                let r = Rect::from_two_pos(start, ptr);
                let st = Stroke::new(1.0, pal.ghost);
                if ptr.x < start.x {
                    // Crossing: dashed, a lighter fill.
                    painter.rect_filled(r, 0.0, pal.ghost.gamma_multiply(0.07));
                    let c = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                    painter.extend(EShape::dashed_line(&c, st, 5.0, 3.0));
                } else {
                    painter.rect_filled(r, 0.0, pal.ghost.gamma_multiply(0.15));
                    painter.rect_stroke(r, 0.0, st, egui::StrokeKind::Inside);
                }
            }
        }
        // Grips of the single selected item: they change its size or shape; the one under
        // the pointer or dragged is filled and larger.
        let active = match &self.drag {
            Drag::Grip { grab, .. } => Some(grab.grip),
            Drag::None => pointer_grip.map(|(g, _)| g),
            _ => None,
        };
        if let Some((base, handle, pivot)) = self.turn_handle(prj, page_i, rect) {
            let on = pointer_turn || matches!(self.drag, Drag::Turn { .. });
            painter.line_segment([base, handle], Stroke::new(1.0, pal.selected));
            painter.circle(handle, if on { 6.5 } else { 5.0 }, if on { pal.selected } else { pal.canvas }, Stroke::new(1.5, pal.selected));
            if let Drag::Turn { deg, .. } = &self.drag {
                painter.circle_stroke(self.w2s(rect, pivot), 3.0, Stroke::new(1.0, pal.selected));
                let at = ptr.unwrap_or(handle) + vec2(14.0, -18.0);
                let text = painter.layout_no_wrap(format!("{:.0}°", deg), FontId::proportional(12.0), pal.selected);
                painter.rect_filled(Rect::from_min_size(at, text.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.85));
                painter.galley(at, text, pal.selected);
            }
        }
        let grip = crate::env::grip_size();
        for (g, q) in self.selected_grips(prj, page_i).1 {
            let on = active == Some(g);
            let r = Rect::from_center_size(self.w2s(rect, q), vec2(grip, grip) * if on { 1.4 } else { 1.0 });
            painter.rect_filled(r, 0.0, if on { pal.selected } else { pal.canvas });
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Inside);
        }
        // Handles of the ends of the selected wires, dragged alone.
        if self.tool == Tool::Select && editable {
            for w in prj.pages[page_i].wires.iter().filter(|w| self.selection.contains(&w.id)) {
                if w.bend.is_some() { painter.circle_stroke(self.w2s(rect, w.point_at(0.5)), 4.0, Stroke::new(1.5, pal.selected)); }
                for q in [w.a, w.b] {
                    let r = Rect::from_center_size(self.w2s(rect, q), vec2(grip, grip));
                    painter.rect_filled(r, 0.0, pal.canvas);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Inside);
                }
            }
        }
        // Handles of the movable texts of a single selected symbol or wire.
        if self.tool == Tool::Select && !self.text_mode && self.selection.len() == 1 && editable {
            let page = &prj.pages[page_i];
            let mut boxes: Vec<R> = Vec::new();
            if let Some(s) = page.symbols.iter().find(|s| self.selection.contains(&s.id)) {
                boxes.extend(render::props_bounds(prj, page_i, s, prj.symbol(&s.sym).as_deref()));
                if let Some(def) = prj.symbol(&s.sym) {
                    boxes.extend(render::tag_block_bounds(prj, idx, page_i, &def, s));
                    boxes.extend(render::pin_label_places(prj, idx, page_i, &def, s).into_iter().map(|l| l.bounds));
                    boxes.extend(render::contact_image(prj, idx, page_i, &def, s).map(|c| c.bounds()));
                }
            }
            if let Some(w) = page.wires.iter().find(|w| self.selection.contains(&w.id)) {
                boxes.extend(self.core_label_hits.iter().filter(|(id,_,_)| *id == w.id).map(|(_,_,r)| *r));
                boxes.extend(self.wire_labels.iter().filter(|l| l.wire == w.id).map(render::PlacedWireLabel::bounds));
            }
            for r in boxes {
                let sr = Rect::from_min_max(self.w2s(rect, r.min), self.w2s(rect, r.max)).expand(1.0);
                painter.rect_stroke(sr, 0.0, Stroke::new(1.0, pal.ghost), egui::StrokeKind::Outside);
            }
        }
        if self.tool == Tool::Select && !self.text_mode && editable {
            if let Some(l) = world.and_then(|q| self.wire_label_at(prj, q)) {
                let c = l.corners().map(|q| self.w2s(rect, q));
                painter.add(EShape::closed_line(c.to_vec(), Stroke::new(1., pal.selected)));
                ui.ctx().set_cursor_icon(if matches!(self.drag, Drag::Prop { .. }) { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            for label in &self.core_labels {
                let target = self.core_label_hits.iter().find(|(id,which,_)| *id == label.wire && *which == label.which).map(|(_,_,r)| *r).unwrap_or(label.bounds);
                let hover = world.is_some_and(|q| target.expand((2. / self.zoom).max(0.3)).contains(q));
                if hover || label.conflict {
                    let sr = Rect::from_min_max(self.w2s(rect, target.min), self.w2s(rect, target.max)).expand(2.);
                    painter.rect_stroke(sr, 0., Stroke::new(1., if label.conflict { pal.error } else { pal.selected }), egui::StrokeKind::Outside);
                    if hover { ui.ctx().set_cursor_icon(if matches!(self.drag, Drag::Prop { .. }) { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab }); }
                }
            }
        }
        if self.text_mode {
            self.draw_text_fields(&painter, rect, &pal, prj, page_i, world);
        }
        // What a dragged text belongs to: an overlay of the drag, neither kept nor exported.
        for (a, b) in self.drag_anchor_lines(prj, idx, an, page_i) {
            let (a, b) = (self.w2s(rect, a), self.w2s(rect, b));
            painter.with_clip_rect(rect).line_segment([a, b], Stroke::new(1.0, pal.selected.gamma_multiply(0.8)));
            painter.with_clip_rect(rect).circle_filled(b, 2.5, pal.selected);
        }
        for label in self.core_label_preview.iter().filter(|_| self.core_label_preview_page == Some(prj.pages[page_i].id)) {
            let mut g = EguiDraw { painter: &painter, origin, zoom: self.zoom, pal: &pal, force: Some(if label.conflict { Ink::Error } else { Ink::Ghost }), mirror: None, textures: None, links: Vec::new() };
            g.text(label.pos, &label.text, render::SMALL_SIZE, label.anchor, label.v, Ink::Ghost);
            let sr = Rect::from_min_max(self.w2s(rect, label.bounds.min), self.w2s(rect, label.bounds.max)).expand(2.);
            painter.rect_stroke(sr, 0., Stroke::new(1., if label.conflict { pal.error } else { pal.ghost }), egui::StrokeKind::Outside);
        }
        if !editable {
            let msg = if locked {
                tr("Released page – unlock it in Project data › Revisions to change it")
            } else if self.read_only && !self.read_only_reason.is_empty() {
                self.read_only_reason.as_str()
            } else if matches!(prj.pages[page_i].kind, PageKind::InstallationPlan(_)) && !self.read_only {
                tr("Installation plan – drag devices, doors and walls to move them in the layout; what the page shows is set in the page properties")
            } else {
                tr("Generated page – edit via page properties")
            };
            painter.text(rect.left_top() + vec2(10.0, 10.0), Align2::LEFT_TOP, msg, FontId::proportional(13.0), pal.frame);
        }
        // A graphics file that cannot be read: the page shows nothing drawn and keeps the file.
        if let Some(failed) = prj.pages[page_i].graphics_failed() {
            let msg = tr_fmt!("The drawing of this page cannot be read and is not saved until the file is repaired: {}", failed);
            painter.text(rect.left_top() + vec2(10.0, 30.0), Align2::LEFT_TOP, msg, FontId::proportional(13.0), pal.error);
        }

        // Status line
        self.status = match world {
            Some(w) => {
                let mut s = match self.frame.rung(&prj.pages[page_i].name, w) {
                    Some(rung) => tr_fmt!("Rung {}", rung),
                    None => tr_fmt!("Column {}  Row {}", self.frame.column_label(self.frame.column_index(w), openecraft_core::frame::column_offset(prj, page_i, self.frame.column_numbering)), self.frame.row_of(w)),
                };
                if let Some(id) = pointer_hit {
                    let page = &prj.pages[page_i];
                    if let Some(sym) = page.symbols.iter().find(|s| s.id == id) {
                        let name = prj.symbol(&sym.sym).map(|d| tr(d.name)).unwrap_or("?");
                        s += &format!("   |  {} {} {}", sym.tag, name, prj.function_of(sym).label);
                    } else if let Some(&net) = an.netlist.wire_net.get(&id) {
                        s += &tr_fmt!("   |  Potential {}", openecraft_core::potentials::name_at(prj, &an.netlist, net));
                    } else if let Some(dm) = page.graphics_ready().and_then(|g| g.dimensions().iter().find(|d| d.id == id)) {
                        s += &format!("   |  {}", graphics::dim_text(dm));
                    } else if let Some(c) = page.cable_defs.iter().find(|c| c.id == id) {
                        s += &format!("   |  {}", c.cable);
                    } else if let Some(b) = page.structure_boxes.iter().find(|b| b.id == id) {
                        s += &format!("   |  {} {}", tr("Structure box"), b.identifiers());
                    } else if let Some(r) = page.regions.iter().find(|r| r.id == id) {
                        s += &format!("   |  {} {}", tr("Region"), structure_boxes::region_name(page, r));
                    }
                }
                if self.tool == Tool::Wire && self.autoroute {
                    s += &format!("   |  {}", tr("Routing around symbols"));
                }
                s
            }
            None => String::new(),
        };
        // Drawn last: over the page, and the pointer reaches it before the canvas.
        if editable && self.text_mode && self.text_frame.is_none() && matches!(self.drag, Drag::None | Drag::FieldTurn { .. } | Drag::FieldWidth { .. }) {
            if let Some(m) = self.format_bar(ui, prj, page_i, rect) {
                out.message = Some(m);
            }
        }
        if editable {
            if let Some(m) = self.text_frame_ui(ui, prj, page_i, rect) {
                out.message = Some(m);
            }
        } else {
            self.text_frame = None;
        }
        out
    }

    fn previews(&mut self, g: &mut EguiDraw<'_>, prj: &Project, idx: &Index, page_i: usize, world: P, sn: P) {
        let page = &prj.pages[page_i];
        match self.tool.clone() {
            Tool::Place(key) => {
                if let Some(def) = prj.symbol(key) {
                    let mut inst = SymbolInst {
                        pos: sn,
                        rot: self.place_rotation(prj, page, &def, sn),
                        mirror: self.place_mirror,
                        ..ops::symbol_preview(prj, &def)
                    };
                    // The strip or tag it adopts in the search direction, `-X?` for a new one.
                    if let Some(tag) = ops::preview_tag(prj, page_i, &def, sn).filter(|_| self.place_tag.is_none()) {
                        inst.set_tag(tag);
                    }
                    // A tinted box behind it: the symbol stays visible on a page zoomed out.
                    let b = inst.bounds(&def);
                    let r = Rect::from_two_pos(g.w2s(b.min), g.w2s(b.max)).expand(3.0);
                    g.painter.rect_filled(r, 2.0, g.pal.ghost.gamma_multiply(0.18));
                    render::draw_symbol(g, &def, &inst, Ink::Ghost);
                    self.autoconnect_hints(g, prj, page, inst);
                }
            }
            Tool::Wire => {
                if let Some(a) = self.wire_start {
                    let path = self.wire_path(prj, page, a, sn);
                    for w in path.windows(2) {
                        g.line(w[0], w[1], render::WIRE_W, Ink::Ghost, false);
                    }
                }
            }
            Tool::Line | Tool::Rect | Tool::Circle | Tool::Ellipse => {
                if let (Some(&a), Some(kind)) = (self.pts.first(), self.tool.shape_kind()) {
                    ghost_shape(g, kind, a, sn);
                }
            }
            Tool::DeviceBox => {
                if let Some(&a) = self.pts.first() {
                    let r = R::from_points(a, sn);
                    let c = [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)];
                    for i in 0..4 {
                        g.line(c[i], c[(i + 1) % 4], render::SYMBOL_W, Ink::Ghost, true);
                    }
                }
            }
            Tool::StructureBox => {
                if let Some(&a) = self.pts.first() {
                    let r = R::from_points(a, sn);
                    render::draw_structure_box(g, &StructureBox { a: r.min, b: r.max, ..Default::default() }, Ink::Ghost);
                }
            }
            Tool::Arc | Tool::Sector => match self.pts.as_slice() {
                [c] => g.line(*c, sn, render::SYMBOL_W, Ink::Ghost, true),
                [c, s] => {
                    let arc = Shape { kind: ShapeKind::Arc, a: *c, b: *s, sweep: sweep(*c, *s, sn), pie: self.tool == Tool::Sector, ..Default::default() };
                    render::draw_shape(g, &arc, Ink::Ghost);
                }
                _ => {}
            },
            Tool::Polyline | Tool::Polygon | Tool::Spline => {
                if !self.pts.is_empty() {
                    let mut pts = self.pts.clone();
                    pts.push(sn);
                    let kind = self.tool.shape_kind().unwrap_or_default();
                    let s = Shape { kind, pts, spline: self.tool == Tool::Spline, ..Default::default() };
                    render::draw_shape(g, &s, Ink::Ghost);
                }
            }
            Tool::Region => {
                if !self.pts.is_empty() {
                    let mut polygon = self.pts.clone();
                    polygon.push(sn);
                    render::draw_region(g, &region::Region { polygon, ..Default::default() }, Ink::Ghost);
                }
            }
            Tool::Dimension(kind) => match self.pts.as_slice() {
                [a] => g.line(*a, sn, render::SYMBOL_W * 0.7, Ink::Ghost, true),
                [a, b] => {
                    let (scale, unit, decimals) = openecraft_core::us::dimension_units(prj, graphics::page_scale(&prj.pages[page_i]));
                    let mut dm = Dimension { kind, a: *a, b: *b, scale, unit: unit.into(), decimals, ..Default::default() };
                    dm.offset = graphics::dim_offset_through(&dm, sn);
                    render::draw_dimension(g, &dm, Ink::Ghost);
                }
                _ => {}
            },
            Tool::CableDef => {
                if let Some(&a) = self.pts.first() {
                    g.line(a, sn, render::SYMBOL_W, Ink::Ghost, false);
                    let preview = cabledef::plan_with_uses(prj, page_i, a, sn, &self.cable_target, idx.cable_cores.get(&self.cable_target).map_or(&[][..], Vec::as_slice));
                    g.text(sn + p(2.0, 3.0), &preview.summary(), render::SMALL_SIZE, Anchor::Left, VAnchor::Top, Ink::Ghost);
                    for id in cabledef::crossed_wires(page, a, sn) {
                        if let Some(w) = page.wires.iter().find(|w| w.id == id) {
                            g.poly(&w.drawn_points(), false, render::WIRE_W * 2.0, Ink::Ghost, false);
                        }
                    }
                }
            }
            Tool::ConnDef => {
                if let Some(q) = self.wire_point(page, world, sn) {
                    let r = 0.9;
                    g.poly(&[q + p(0.0, -r), q + p(r, 0.0), q + p(0.0, r), q + p(-r, 0.0)], true, render::SYMBOL_W, Ink::Ghost, true);
                }
            }
            Tool::Junction(kind) => {
                let j = self.junction_at(prj, page, sn, kind);
                // The arms themselves where no wires are there yet.
                if junctions::arms(page, sn).is_none_or(|a| a.is_empty()) {
                    for (a, b) in render::junction_arms(&j, render::JUNCTION_R * 2.0) {
                        g.line(a, b, render::WIRE_W, Ink::Ghost, false);
                    }
                }
                render::junction_symbol(g, &j, Ink::Ghost, !j.is_corner(), true);
                if self.autoconnect && !page.junctions.iter().any(|o| o.pos.same(sn)) {
                    draw_hints(g, &routing::autoconnect_junction(&prj.symbol_table(), page, &j));
                }
            }
            Tool::Comment | Tool::Markup(..) => {}
            Tool::Insert => {
                if let Some(clip) = &self.insert {
                    let d = ops::paste_offset(clip, sn);
                    for s in &clip.symbols {
                        if let Some(def) = clip.symbol(prj,&s.sym) {
                            let inst = SymbolInst { pos: s.pos + d, ..s.clone() };
                            render::draw_symbol(g, &def, &inst, Ink::Ghost);
                        }
                    }
                    for w in &clip.wires {
                        let path: Vec<_> = w.drawn_points().into_iter().map(|q| q + d).collect();
                        g.poly(&path, false, render::WIRE_W, Ink::Ghost, false);
                    }
                    for s in &clip.shapes {
                        let mut s = s.clone();
                        graphics::map_shape(&mut s, |q| q + d);
                        render::draw_shape(g, &s, Ink::Ghost);
                    }
                    for i in &clip.images {
                        g.rect(i.a + d, i.b + d, render::SYMBOL_W, Ink::Ghost, false);
                    }
                }
            }
            Tool::Select | Tool::Text => {}
        }
    }

    fn draw_grid(&self, painter: &Painter, rect: Rect, pal: &Palette) {
        let tl = self.s2w(rect, rect.min);
        let br = self.s2w(rect, rect.max);
        let g = self.grid;
        let x0 = (tl.x.max(0.0) / g).ceil() as i32;
        let x1 = (br.x.min(self.frame.width()) / g).floor() as i32;
        let y0 = (tl.y.max(0.0) / g).ceil() as i32;
        let y1 = (br.y.min(self.frame.height()) / g).floor() as i32;
        let mut mesh = egui::Mesh::default();
        let r = if self.zoom * g > 20.0 { 1.0 } else { 0.6 };
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                let c = self.w2s(rect, p(gx as f32 * g, gy as f32 * g));
                mesh.add_colored_rect(Rect::from_center_size(c, vec2(r * 2.0, r * 2.0)), pal.grid);
            }
        }
        painter.add(EShape::mesh(mesh));
    }

    /// An installation plan is drawn from the rooms of its level: a device, a door or
    /// window, or a wall dragged on it with the select tool moves in the layout, and
    /// the page follows. What lies under the pointer is marked, what was clicked stays
    /// marked.
    #[allow(clippy::too_many_arguments)]
    fn plan_page(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, prj: &mut CopyOnWrite<'_>, an: &Analysis, page_i: usize, world: Option<P>, out: &mut CanvasOutput) {
        use openecraft_core::installation::{plan_anchor, plan_hit, plan_marks, plan_move};
        self.plan_marks.clear();
        let shown = match prj.pages[page_i].kind {
            PageKind::InstallationPlan(level) if !prj.pages[page_i].locked && !self.read_only && self.tool == Tool::Select => render::installation_plan::page_map(prj, an, page_i).map(|map| (level, map)),
            _ => None,
        };
        let Some((level, now)) = shown else {
            (self.plan_drag, self.plan_selected) = (None, None);
            return;
        };
        // The symbols of the devices and a few pixels around the pointer, in the plant.
        let radius = render::installation_plan::symbol_radius(&prj.pages[page_i]);
        let (symbol, reach) = (radius * now.scale(), (5.0 / self.zoom).max(0.3) * now.scale());
        let at = |prj: &Project, q: P| plan_hit(prj, level, now.plant(q), reach, symbol);
        let hover = world.filter(|_| self.plan_drag.is_none()).and_then(|q| at(prj, q));
        if resp.drag_started_by(PointerButton::Primary) {
            let pressed = ui.input(|i| i.pointer.press_origin()).map(|s| self.s2w(rect, s)).or(world);
            // It keeps its place under the pointer: a door grabbed at its leaf does not
            // jump with its middle to the pointer.
            self.plan_drag = pressed.and_then(|q| Some((at(prj, q)?, q))).map(|(hit, q)| {
                let pointer = now.plant(q);
                (hit, now, plan_anchor(prj, hit, symbol).map_or([0.0, 0.0], |middle| [pointer[0] - middle[0], pointer[1] - middle[1]]))
            });
            if let Some((hit, ..)) = self.plan_drag {
                self.plan_selected = Some(hit);
            }
        }
        if resp.clicked_by(PointerButton::Primary) {
            self.plan_selected = hover;
        }
        if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            self.plan_drag = None;
        }
        match (self.plan_drag, world) {
            // The page is laid out anew with every change: the pointer is read as the
            // page showed the plan when the drag began.
            (Some((hit, map, grabbed)), Some(q)) => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                // The move is to where the pointer is: a frame it did not move in writes nothing.
                if resp.dragged_by(PointerButton::Primary) && resp.drag_delta() != Vec2::ZERO {
                    let to = map.plant(q);
                    if let Err(why) = plan_move(prj.write(), hit, [to[0] - grabbed[0], to[1] - grabbed[1]]) {
                        out.message = Some(why);
                    }
                }
            }
            _ if hover.is_some() => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
            _ => {}
        }
        for (hit, strong) in [(self.plan_selected, true), (hover.filter(|h| Some(*h) != self.plan_selected), false)] {
            let Some(hit) = hit else { continue };
            let marks: Vec<P> = plan_marks(prj, hit, symbol).into_iter().map(|q| now.at(q)).collect();
            if !marks.is_empty() {
                self.plan_marks.push((marks, radius, strong));
            }
        }
    }

    /// Marks what is selected and what lies under the pointer on a plan page: a ring
    /// around the symbol of a device, a bar along a window or wall, a door along all
    /// that is drawn of it.
    fn paint_plan_marks(&self, painter: &Painter, rect: Rect, pal: &Palette) {
        for (marks, radius, strong) in &self.plan_marks {
            let ink = if *strong { pal.selected } else { pal.selected.gamma_multiply(0.55) };
            match marks.as_slice() {
                [middle] => {
                    painter.circle_stroke(self.w2s(rect, *middle), (radius * 1.5 * self.zoom).max(6.0), Stroke::new(if *strong { 2.0 } else { 1.5 }, ink));
                }
                [] => {}
                line => {
                    let points: Vec<Pos2> = line.iter().map(|q| self.w2s(rect, *q)).collect();
                    painter.add(EShape::line(points, Stroke::new(if *strong { 4.0 } else { 3.0 }, ink)));
                }
            }
        }
    }

    fn keyboard(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, out: &mut CanvasOutput) {
        let editable = prj.pages[page_i].is_editable() && !self.read_only;
        // The arrow keys step by the increment (the grid size unless one is chosen).
        let g = self.coords.increment(self.grid);
        let sc = &self.shortcuts;
        let (esc, enter, r, m, a, del, space, fit, all, arrows, next, events) = ui.input(|i| {
            (
                i.key_pressed(Key::Escape),
                sc.action_pressed(i, Action::FinishPolyline),
                sc.cmd_pressed(i, Cmd::Rotate),
                sc.cmd_pressed(i, Cmd::Mirror),
                sc.action_pressed(i, Action::Autoroute),
                sc.cmd_pressed(i, Cmd::Delete),
                sc.action_pressed(i, Action::WireCorner),
                sc.cmd_pressed(i, Cmd::FitPage),
                sc.cmd_pressed(i, Cmd::SelectAll),
                [
                    (sc.action_pressed(i, Action::NudgeLeft), p(-g, 0.0)),
                    (sc.action_pressed(i, Action::NudgeRight), p(g, 0.0)),
                    (sc.action_pressed(i, Action::NudgeUp), p(0.0, -g)),
                    (sc.action_pressed(i, Action::NudgeDown), p(0.0, g)),
                ],
                sc.action_pressed(i, Action::NextRouting),
                i.events.clone(),
            )
        });
        if self.text_mode {
            if esc && self.text_frame.is_none() {
                self.set_text_mode(false);
            } else if all {
                self.select_all_texts();
            }
            return;
        }
        if esc && !self.cancel_step() {
            if self.tool != Tool::Select {
                self.set_tool(Tool::Select);
            } else {
                self.selection.clear();
                self.place_tag = None;
            }
        }
        if fit {
            self.fit(self.canvas_size);
            self.view_jumped();
        }
        if all {
            let page = &prj.pages[page_i];
            self.selection = ops::all_ids(page).into_iter().filter(|id| graphics::item_layer(page, *id).is_none_or(|l| !graphics::locked(prj, l))).collect();
        }
        // Copy works on read only pages too.
        for ev in &events {
            if matches!(ev, egui::Event::Copy) && !self.selection.is_empty() {
                let clip = ops::copy_with_data(prj, page_i, &self.items(prj, page_i));
                let text = clip.to_text();
                ui.ctx().copy_text(text.clone());
                self.copied(clip, text, prj.pages[page_i].id);
            }
        }
        if !editable {
            return;
        }
        if enter {
            self.finish_shape(prj, page_i, out);
        }
        if a && self.tool == Tool::Wire {
            self.autoroute = !self.autoroute;
            self.route_cache = None;
        }
        if next {
            self.next_routing();
        }
        if r {
            if matches!(self.tool, Tool::Place(_)) {
                self.place_rot = (self.place_rot + 1) % 4;
            } else if matches!(self.tool, Tool::Junction(_)) {
                self.symbol_proto.turn();
            } else if !self.selection.is_empty() {
                let items = self.items(prj, page_i);
                routing::rotate(prj.write(), page_i, &items);
            }
        }
        let items = self.items(prj, page_i);
        if m {
            if matches!(self.tool, Tool::Place(_)) {
                self.place_mirror = !self.place_mirror;
            } else if !items.is_empty() {
                routing::mirror(prj.write(), page_i, &items);
            }
        }
        if space && self.tool == Tool::Wire {
            self.wire_hfirst = !self.wire_hfirst;
        }
        if del && !self.selection.is_empty() {
            ops::delete(&mut prj.write().pages[page_i], &items);
            self.selection.clear();
        }
        if !self.selection.is_empty() && arrows.iter().any(|(pressed, _)| *pressed) {
            for (pressed, d) in arrows {
                if pressed {
                    routing::move_selection_keeping(prj.write(), page_i, &items, d, self.keep_connections);
                }
            }
            // Like a drag: facing connection points of moved symbols are connected.
            let moved_symbols = prj.pages[page_i].symbols.iter().any(|s| self.selection.contains(&s.id))
                || prj.pages[page_i].junctions.iter().any(|j| self.selection.contains(&j.id));
            if self.autoconnect && moved_symbols {
                let n = routing::apply_autoconnect(prj.write(), page_i, &self.selection);
                if n > 0 {
                    out.message = Some(if n == 1 { tr("1 connection drawn automatically").to_string() } else { tr_fmt!("{} connections drawn automatically", n) });
                }
            }
        }
        for ev in events {
            match ev {
                egui::Event::Cut if !self.selection.is_empty() => {
                    let items = self.items(prj, page_i);
                    let clip = ops::cut_with_data(prj, page_i, &items);
                    let text = clip.to_text();
                    ui.ctx().copy_text(text.clone());
                    let page = &mut prj.write().pages[page_i];
                    self.copied(clip, text, page.id);
                    ops::delete(page, &items);
                    self.selection.clear();
                }
                egui::Event::Paste(text) => {
                    if let Some(clip) = Clip::from_text(&text) {
                        if !clip.is_empty() {
                            self.selection = self.paste(prj.write(), page_i, &clip, &text);
                            self.set_tool(Tool::Select);
                            out.message = Some(if self.selection.len() == 1 { tr("1 object pasted").to_string() } else { tr_fmt!("{} objects pasted", self.selection.len()) });
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    /// The keys of the keyboard cursor, read before the pointer: the arrow keys move it by
    /// the increment (also while the selection is kept: [`key_cursor::arrows`]), Shift
    /// with an arrow jumps to the next point of the page that way, Enter clicks at it with
    /// the tool, or ends the wire or shape when it is on the point placed last. Keys it
    /// takes are taken from the input, so the selection does not move as well. `keys`:
    /// the keys belong to the page (no text field has them, no mouse button is held).
    ///
    /// [`key_cursor::arrows`]: crate::key_cursor::arrows
    #[allow(clippy::too_many_arguments)]
    fn cursor_keys(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, rect: Rect, pointer: Option<P>, keys: bool, out: &mut CanvasOutput) {
        use crate::key_cursor::{self as kc, Arrows, Dir};
        let page = prj.pages[page_i].id;
        let size = p(self.frame.width(), self.frame.height());
        let inc = self.coords.increment(self.grid);
        let shown = self.key_cursor.on(page).is_some();
        let route = kc::arrows(shown, !self.selection.is_empty());
        let sc = &self.shortcuts;
        let (steps, jumps, enter) = if keys {
            ui.input_mut(|i| {
                let mut take = |a: Action| sc.consume(i, a.id());
                let steps: Vec<Dir> = if route == Arrows::Cursor {
                    [(Action::NudgeLeft, Dir::Left), (Action::NudgeRight, Dir::Right), (Action::NudgeUp, Dir::Up), (Action::NudgeDown, Dir::Down)].into_iter().filter(|(a, _)| take(*a)).map(|(_, d)| d).collect()
                } else {
                    Vec::new()
                };
                let jumps: Vec<Dir> = [(Action::JumpLeft, Dir::Left), (Action::JumpRight, Dir::Right), (Action::JumpUp, Dir::Up), (Action::JumpDown, Dir::Down)].into_iter().filter(|(a, _)| take(*a)).map(|(_, d)| d).collect();
                let enter = shown && take(Action::FinishPolyline);
                (steps, jumps, enter)
            })
        } else {
            (Vec::new(), Vec::new(), false)
        };
        let before = self.key_cursor.on(page);
        let mut at = match before {
            Some(q) => q,
            None if std::mem::take(&mut self.key_cursor.show) || !steps.is_empty() || !jumps.is_empty() => {
                kc::on_page(kc::start(pointer, self.last_point, size * 0.5, self.coords.origin(page), inc), self.coords.origin(page), inc, size)
            }
            None => return,
        };
        for d in steps {
            at = kc::step(at, d, inc, size);
        }
        if !jumps.is_empty() {
            let points = kc::page_points(prj, &prj.pages[page_i]);
            for d in jumps {
                at = kc::jump(at, d, &points).unwrap_or(at);
            }
        }
        self.key_cursor.at = Some((page, at));
        if enter {
            let editable = prj.pages[page_i].is_editable() && !self.read_only;
            let ends = editable && !self.coords.picking_base && matches!(self.tool, Tool::Wire | Tool::Polyline | Tool::Polygon | Tool::Spline | Tool::Region);
            if ends && (self.wire_start.is_some_and(|w| w.same(at)) || self.pts.last().is_some_and(|q| q.same(at))) {
                self.finish_shape(prj, page_i, out);
            } else {
                // The application sees the click of the Select tool too (simulation, review).
                if self.tool == Tool::Select && !self.coords.picking_base {
                    out.clicked = Some(at);
                }
                self.typed = Some(at);
            }
        }
        // The view follows a cursor that leaves it (its arms are 12 long; Fit page leaves 16).
        let s = self.w2s(rect, at);
        if before != Some(at) && !rect.shrink(12.0).contains(s) {
            self.offset += rect.center() - s;
        }
    }

    /// Enter: ends the wire, the polyline, the polygon, the spline or the region drawn.
    fn finish_shape(&mut self, prj: &mut CopyOnWrite<'_>, page_i: usize, out: &mut CanvasOutput) {
        if self.tool == Tool::Wire {
            self.wire_start = None;
        } else {
            self.finish_poly(prj, page_i, out);
        }
    }

    /// Ends a polyline, polygon or spline (if it has enough points) or a region (if its outline is one:
    /// it is selected and its properties shown, else the reason is told and its corners stay).
    fn finish_poly(&mut self, prj: &mut CopyOnWrite<'_>, page_i: usize, out: &mut CanvasOutput) {
        if self.tool == Tool::Region {
            let mut pts = std::mem::take(&mut self.pts);
            pts.dedup_by(|a, b| a.same(*b));
            if pts.is_empty() {
                return;
            }
            let polygon = region::without_closing_corner(pts);
            match region::check_polygon(&polygon) {
                Ok(()) => {
                    let prj = prj.write();
                    let id = prj.new_id();
                    prj.pages[page_i].regions.push(region::Region { id, polygon, ..Default::default() });
                    self.selection = BTreeSet::from([id]);
                    out.open_properties = true;
                }
                Err(fault) => {
                    // The corners stay: more of them may lead a closing edge that crosses around.
                    if polygon.len() >= 3 {
                        self.pts = polygon;
                    }
                    out.message = Some(fault.message());
                }
            }
            return;
        }
        let Some(kind) = self.tool.shape_kind().filter(|k| matches!(k, ShapeKind::Polyline | ShapeKind::Polygon)) else { return };
        let mut pts = std::mem::take(&mut self.pts);
        pts.dedup_by(|a, b| a.same(*b));
        let needed = if kind == ShapeKind::Polygon { 3 } else { 2 };
        if pts.len() >= needed {
            let prj = prj.write();
            let id = prj.new_id();
            let layer = graphics::new_item_layer(prj, &self.active_layer, graphics::GraphicKind::Shape);
            let spline = self.tool == Tool::Spline;
            prj.pages[page_i].graphics_mut().shapes_mut().push(Shape { id, kind, pts, spline, layer, ..Default::default() });
        }
    }

    /// Adds the shape, dimension or definition of a graphic tool once all its points
    /// are clicked.
    fn complete(&mut self, prj: &mut Project, page_i: usize, out: &mut CanvasOutput) {
        let pts = std::mem::take(&mut self.pts);
        let active = self.active_layer.clone();
        match self.tool.clone() {
            Tool::Dimension(kind) => {
                let layer = graphics::new_item_layer(prj, &active, graphics::GraphicKind::Dimension);
                let (scale, unit, decimals) = openecraft_core::us::dimension_units(prj, graphics::page_scale(&prj.pages[page_i]));
                let mut dm = Dimension { kind, a: pts[0], b: pts[1], layer, scale, unit: unit.into(), decimals, ..Default::default() };
                dm.offset = graphics::dim_offset_through(&dm, pts[2]);
                if graphics::dim_length(&dm).abs() > 0.01 {
                    dm.id = prj.new_id();
                    prj.pages[page_i].graphics_mut().dimensions_mut().push(dm);
                }
            }
            Tool::StructureBox => {
                let r = R::from_points(pts[0], pts[1]);
                if r.width() > 0.0 && r.height() > 0.0 {
                    let b = structure_boxes::new_box(prj, r.min, r.max, Default::default(), "");
                    self.selection = BTreeSet::from([b.id]);
                    prj.pages[page_i].structure_boxes.push(b);
                    out.open_properties = true;
                }
            }
            Tool::CableDef => {
                let id = cabledef::add(prj, page_i, pts[0], pts[1], &self.cable_target);
                if let Some(c) = prj.pages[page_i].cable_defs.iter().find(|c| c.id == id) {
                    let result = cabledef::plan(prj, page_i, c.a, c.b, &c.cable);
                    out.message = Some(result.summary());
                    // The next line continues the cable while it has free cores, else it makes a new cable.
                    let free = prj.cable(&c.cable).is_some() && !result.free_cores.is_empty();
                    self.cable_target = if free { c.cable.clone() } else { String::new() };
                }
                self.selection = BTreeSet::from([id]);
                out.open_properties = true;
            }
            Tool::DeviceBox => match device_boxes::add_box(prj, page_i, pts[0], pts[1], "", "") {
                Ok(id) => {
                    self.selection = BTreeSet::from([id]);
                    out.open_properties = true;
                }
                Err(e) => out.message = Some(e),
            },
            tool => {
                let Some(kind) = tool.shape_kind() else { return };
                let (a, b) = (pts[0], pts[1]);
                let swept = kind == ShapeKind::Arc;
                let sweep_deg = if swept { sweep(a, b, pts[2]) } else { 0.0 };
                if a.same(b) || (swept && sweep_deg == 0.0) {
                    return;
                }
                let id = prj.new_id();
                let layer = graphics::new_item_layer(prj, &active, graphics::GraphicKind::Shape);
                prj.pages[page_i].graphics_mut().shapes_mut().push(Shape { id, kind, a, b, sweep: sweep_deg, pie: tool == Tool::Sector, layer, ..Default::default() });
            }
        }
    }

    /// Places the symbol `key` at `sn` (with the tag and label / connection points of
    /// an unplaced function when one is being placed).
    /// Places a part at `at` (a part dropped onto the page): the symbol of its main
    /// function with the connection point designations, as a new device; the output
    /// names the part to assign to it.
    pub fn place_part_at(&mut self, prj: &mut Project, page_i: usize, symbol: &'static str, pins: Vec<String>, number: &str, at: P) -> CanvasOutput {
        let mut out = CanvasOutput::default();
        let payload = PlacePayload { symbol, tag: String::new(), label: String::new(), pins };
        self.drop_at(prj, page_i, &payload, Some(number), at, &mut out);
        out
    }

    /// Places exactly one symbol dragged onto the page at `at` (unturned, with the tag,
    /// label and connection points of the payload and the part `number`); the tool in
    /// use and its placement settings stay as they were.
    fn drop_at(&mut self, prj: &mut Project, page_i: usize, pl: &PlacePayload, number: Option<&str>, at: P, out: &mut CanvasOutput) {
        let tool = self.tool.clone();
        let kept = (self.place_tag.take(), self.place_once.take(), self.place_part.take(), self.place_rot, self.place_mirror);
        // A symbol without a device (Insert center) gets its tag as when placed by click.
        self.place_tag = (!pl.tag.is_empty()).then(|| pl.tag.clone());
        self.place_once = Some((pl.label.clone(), pl.pins.clone()));
        self.place_part = number.map(str::to_string);
        self.place_rot = 0;
        self.place_mirror = false;
        self.place_at(prj, page_i, pl.symbol, at, out);
        (self.place_tag, self.place_once, self.place_part, self.place_rot, self.place_mirror) = kept;
        self.tool = tool;
        self.selection.clear();
        if self.tool == Tool::Select {
            self.selection.extend(out.placed);
        }
    }

    fn place_at(&mut self, prj: &mut Project, page_i: usize, key: &str, sn: P, out: &mut CanvasOutput) {
        let Some(def) = prj.symbol(key) else { return };
        let mut ctx = self.place_ctx.clone();
        ctx.plc_article.clone_from(&self.place_part);
        ctx.tag_given = self.place_tag.is_some();
        if let Some(tag) = &self.place_tag {
            ctx.last_main.insert(def.letter.to_string(), tag.clone());
            ctx.last_plc.insert(def.key.into(), tag.clone());
        }
        let rot = self.place_rotation(prj, &prj.pages[page_i], &def, sn);
        let mut s = ops::new_symbol(prj, page_i, &ctx, &def, sn, rot, self.place_mirror);
        if let (Some(tag), true) = (&self.place_tag, def.func.has_tag()) {
            if def.func == Func::Connection && s.tag != *tag {
                s.pins = vec![device_boxes::next_designation(prj, tag)];
            }
            s.set_tag(tag.clone());
        }
        let once = self.place_once.take();
        if let Some((label, pins)) = &once {
            if !label.is_empty() {
                s.label = label.clone();
            }
            if pins.len() == s.pins.len() {
                s.pins = pins.clone();
            }
        }
        self.place_ctx.remember(prj, &s);
        let id = s.id;
        prj.pages[page_i].symbols.push(s);
        out.placed = Some(id);
        out.placed_part = self.place_part.take();
        routing::insert_into_wires(prj, page_i, &BTreeSet::from([id]));
        if self.autoconnect {
            let n = routing::apply_autoconnect(prj, page_i, &BTreeSet::from([id]));
            if n > 0 {
                out.message = Some(if n == 1 { tr("1 connection drawn automatically").to_string() } else { tr_fmt!("{} connections drawn automatically", n) });
            }
        }
        if once.is_some() {
            self.place_tag = None;
            self.set_tool(Tool::Select);
            self.selection.insert(id);
        } else if out.placed_part.is_none() && def.plc_channel.is_some() {
            if let Some(next) = prj.next_picker_symbol(key) {
                self.tool = Tool::Place(next);
            }
        }
    }

    /// Rotation of a symbol placed at `sn`: a device connection point on the outline of a
    /// device box leads away from its edge, everything else as turned by the user.
    /// Where the pointer at `w` snaps: to the grid or an invisible grid line. A symbol
    /// being `placing` (by the tool, or dragged in unturned) snaps from its connection
    /// points instead, so they land on such lines; a device connection point snaps
    /// itself, onto the outline of its box. Otherwise the object snaps that are on
    /// come first; a symbol being placed keeps the snap of its pins.
    fn snap_pointer(&mut self, prj: &Project, page_i: usize, analysis: u64, w: P, placing: Option<(&str, bool)>) -> P {
        let grid_point = self.grid_snap_pointer(prj, page_i, analysis, w, placing);
        if self.snap_kinds.is_empty() || placing.is_some() {
            return grid_point;
        }
        let from = self.wire_start.or(self.pts.last().copied());
        match self.page_index(prj, page_i).snap(w, crate::env::key_point_radius() / self.zoom, from, self.snap_kinds) {
            Some(found) => {
                self.snap_found = Some(found);
                found.point
            }
            None => grid_point,
        }
    }

    fn grid_snap_pointer(&mut self, prj: &Project, page_i: usize, analysis: u64, w: P, placing: Option<(&str, bool)>) -> P {
        let page = &prj.pages[page_i];
        let rebuild = self.snap_cache.as_ref().is_none_or(|cache| {
            cache.page != page_i
                || cache.analysis != analysis
                || cache.grid != self.grid
                || cache.wires != page.wires.len()
                || cache.symbols != page.symbols.len()
        });
        if rebuild {
            self.snap_cache = Some(SnapCache {
                page: page_i,
                analysis,
                grid: self.grid,
                wires: page.wires.len(),
                symbols: page.symbols.len(),
                lines: snap_lines::SnapLines::of_page(prj, page, self.grid),
            });
        }
        let lines = &self.snap_cache.as_ref().expect("snap cache was built").lines;
        let Some((def, by_tool)) = placing.and_then(|(key, by_tool)| Some((prj.symbol(key)?, by_tool))).filter(|(d, _)| d.func != Func::Connection) else {
            return lines.snap(w, self.grid);
        };
        let inst = match by_tool {
            true => SymbolInst { rot: self.place_rotation(prj, page, &def, w.snap(self.grid)), mirror: self.place_mirror, ..Default::default() },
            false => ops::symbol_preview(prj, &def),
        };
        match snap_lines::pins_at_origin(&def, &inst) {
            pins if pins.is_empty() => lines.snap(w, self.grid),
            pins => lines.snap_from(w, &pins, self.grid),
        }
    }

    /// With Auto-connect on, the wires a symbol placed as `inst` would get.
    fn autoconnect_hints(&self, g: &EguiDraw<'_>, prj: &Project, page: &Page, inst: SymbolInst) {
        if self.autoconnect {
            // An id no item has: the symbol is not on the page yet.
            draw_hints(g, &routing::autoconnect_placed(&prj.symbol_table(), page, SymbolInst { id: u64::MAX, ..inst }));
        }
    }

    fn place_rotation(&self, prj: &Project, page: &Page, def: &openecraft_core::symbols::SymbolDef, sn: P) -> u8 {
        match def.func {
            Func::Connection => device_boxes::direction_at(prj, page, sn).unwrap_or(self.place_rot),
            _ => self.place_rot,
        }
    }

    /// Places a connection symbol at `sn` and, with Auto-connect on, the wires to the
    /// connection points facing its arms; the message says what is still missing.
    fn place_junction(&mut self, prj: &mut Project, page_i: usize, sn: P, kind: JunctionKind, out: &mut CanvasOutput) {
        if prj.pages[page_i].junctions.iter().any(|j| j.pos.same(sn)) {
            out.message = Some(tr("There is a connection symbol at this point already").to_string());
            return;
        }
        let mut j = self.junction_at(prj, &prj.pages[page_i], sn, kind);
        j.id = prj.new_id();
        let id = j.id;
        prj.pages[page_i].junctions.push(j);
        let drawn = if self.autoconnect { routing::apply_autoconnect(prj, page_i, &BTreeSet::from([id])) } else { 0 };
        let j = prj.pages[page_i].junctions.last().cloned().unwrap_or_default();
        out.message = Some(if drawn > 0 {
            if drawn == 1 { tr("1 connection drawn automatically").to_string() } else { tr_fmt!("{} connections drawn automatically", drawn) }
        } else if junctions::fits(prj, &prj.pages[page_i], &j) {
            String::new()
        } else if self.autoconnect {
            tr("Auto-connect found no free connection point facing its arms: draw the missing wires to it, or place it in line with free connection points").to_string()
        } else {
            match kind {
                JunctionKind::Corner => tr("Draw the two wires of the corner to it, or switch on Auto-connect and place it facing free connection points").to_string(),
                JunctionKind::Tee => tr("Draw the three wires of the T-junction to it, or switch on Auto-connect and place it facing free connection points").to_string(),
                JunctionKind::Crossing | JunctionKind::Bridge => tr("Draw wires in all four directions to it, or switch on Auto-connect and place it facing free connection points").to_string(),
            }
        })
        .filter(|m| !m.is_empty());
        // The tool stays for the next symbol: changing the routing now changes that
        // one, never the symbol just placed. The properties show the next one.
        out.open_properties = true;
    }

    fn rotate_while_dragging(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, world: Option<P>, editable: bool) {
        if !editable || !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            return;
        }
        let presses = ui.input(|i| self.gestures.presses(MouseAction::RotateWhileMoving, &i.events));
        let rotations: Vec<bool> = presses.into_iter().map(|m| self.gestures.held(Role::RotateBack, m)).collect();
        for counter_clockwise in rotations {
            if let Drag::Move { start, applied, moving, items, points, lines } = &mut self.drag {
                if counter_clockwise {
                    routing::rotate_back(prj.write(), page_i, items);
                } else {
                    routing::rotate(prj.write(), page_i, items);
                }
                let mut next = routing::Moving::keeping(prj, page_i, items, moving.keeps());
                next.carry_warnings(moving);
                **moving = next;
                let page = &prj.pages[page_i];
                *points = snap_lines::points_of(prj, page, items);
                *lines = snap_lines::SnapLines::without(prj, page, self.grid, points);
                if let Some(w) = world {
                    *start = w - *applied;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mouse(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        prj: &mut CopyOnWrite<'_>,
        page_i: usize,
        rect: Rect,
        world: Option<P>,
        snapped: Option<P>,
        an: &Analysis,
        idx: &Index,
        out: &mut CanvasOutput,
    ) {
        let mods = ui.input(|i| i.modifiers);
        let shift = self.gestures.held(Role::AddToSelection, mods);
        let finish = self.gestures.double_clicked(MouseAction::FinishByDoubleClick, resp, mods);
        if self.gestures.clicked(MouseAction::CancelTool, resp, mods) {
            if matches!(self.tool, Tool::Polyline | Tool::Polygon | Tool::Spline | Tool::Region) && !self.pts.is_empty() {
                self.finish_poly(prj, page_i, out);
            } else if self.wire_start.is_some() || !self.pts.is_empty() {
                self.wire_start = None;
                self.pts.clear();
            } else if self.tool != Tool::Select {
                self.set_tool(Tool::Select);
            }
        }
        // A part from the parts management or the data portal: the application imports
        // it when needed and places it.
        if let (Some(sn), Some(pl)) = (snapped, crate::dropped::<PartDrag>(resp)) {
            out.dropped_part = Some((pl.number.clone(), sn));
            return;
        }
        if let (Some(sn), Some(pl)) = (snapped, crate::dropped::<PlacePayload>(resp)) {
            self.drop_at(prj.write(), page_i, &pl, None, sn, out);
            return;
        }
        let click = resp.clicked_by(PointerButton::Primary).then_some(snapped).flatten().or_else(|| self.typed.take());
        if click.is_some() {
            self.last_point = click;
        }
        match self.tool.clone() {
            Tool::Select => {
                if let Some(q) = click.filter(|_| !resp.clicked_by(PointerButton::Primary)) {
                    self.select_at(prj, page_i, q, shift);
                }
                self.select_mouse(ui, resp, prj, idx, page_i, rect, world, true, out);
            }
            Tool::Insert => {
                if let (Some(sn), Some(clip)) = (click, click.and_then(|_| self.insert.take())) {
                    let prj = prj.write();
                    let ids = ops::paste(prj, page_i, &clip, sn);
                    if let Some((m, values)) = self.insert_macro.take() {
                        let id = openecraft_core::macro_boxes::record(prj, page_i, &m, &values, &ids);
                        openecraft_core::macro_boxes::connect(prj, page_i, id, &m, &ids, self.autoconnect);
                    }
                    self.set_tool(Tool::Select);
                    self.selection = ids;
                }
            }
            Tool::Place(key) => {
                if let Some(sn) = click {
                    self.place_at(prj.write(), page_i, key, sn, out);
                }
            }
            Tool::Wire => {
                if let Some(sn) = click {
                    match self.wire_start {
                        None => self.wire_start = Some(sn),
                        Some(a) if a.same(sn) => self.wire_start = None,
                        Some(a) => {
                            let prj = prj.write();
                            let ends_on_connection = Self::is_connection(&prj.symbol_table(), &prj.pages[page_i], sn);
                            let path = self.wire_path(prj, &prj.pages[page_i], a, sn);
                            let before = routing::shapes(&prj.pages[page_i]);
                            for seg in path.windows(2) {
                                let id = prj.new_id();
                                prj.pages[page_i].wires.push(Wire { id, a: seg[0], b: seg[1], ..Default::default() });
                            }
                            ops::cleanup_wires(&mut prj.pages[page_i]);
                            routing::join_changed(&prj.symbol_table(), &mut prj.pages[page_i], &before);
                            self.route_cache = None;
                            self.wire_start = if ends_on_connection { None } else { Some(sn) };
                        }
                    }
                }
                if finish {
                    self.wire_start = None;
                }
            }
            Tool::Text => {
                if let Some(sn) = click {
                    let prj = prj.write();
                    let id = prj.new_id();
                    let mut t = self.text_proto.clone().unwrap_or_else(|| TextItem { text: "Text".into(), ..Default::default() });
                    t.id = id;
                    t.pos = sn;
                    t.layer = graphics::new_item_layer(prj, &self.active_layer, graphics::GraphicKind::Text);
                    prj.pages[page_i].texts.push(t);
                    // The tool stays for the next text; the properties show this one.
                    self.selection = BTreeSet::from([id]);
                    out.open_properties = true;
                }
            }
            Tool::ConnDef => {
                let target = match resp.clicked_by(PointerButton::Primary) {
                    true => world.zip(snapped),
                    false => click.map(|q| (q, q)),
                };
                if let Some((w, sn)) = target {
                    match self.wire_point(&prj.pages[page_i], w, sn) {
                        Some(q) => {
                            let prj = prj.write();
                            let mut cd = conndef::adopt(prj, &an.open, page_i, q);
                            cd.id = prj.new_id();
                            let id = cd.id;
                            prj.pages[page_i].conn_defs.push(cd);
                            self.selection = BTreeSet::from([id]);
                            out.open_properties = true;
                        }
                        None => out.message = Some(tr("Click on a wire to place the connection definition point").to_string()),
                    }
                }
            }
            Tool::Polyline | Tool::Polygon | Tool::Spline | Tool::Region => {
                if let Some(sn) = click {
                    // The region drawn before was selected: the keys must not change it while the next one is drawn.
                    if self.tool == Tool::Region && self.pts.is_empty() {
                        self.selection.clear();
                    }
                    if !self.pts.last().is_some_and(|l| l.same(sn)) {
                        self.pts.push(sn);
                    }
                }
                if finish {
                    self.finish_poly(prj, page_i, out);
                }
            }
            Tool::Junction(kind) => {
                if let Some(sn) = click {
                    self.place_junction(prj.write(), page_i, sn, kind, out);
                }
            }
            tool => {
                let Some(needed) = tool.points() else { return };
                if let Some(sn) = click {
                    if self.pts.last().is_some_and(|l| l.same(sn)) && !matches!(tool, Tool::Arc | Tool::Sector) {
                        return;
                    }
                    self.pts.push(sn);
                    if self.pts.len() >= needed {
                        self.complete(prj.write(), page_i, out);
                    }
                }
            }
        }
    }

    /// A frame of the drag under way: what is dragged follows the pointer. It writes the page alone, so
    /// that its ops are found by comparing that page.
    fn drag_step(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, idx: &Index, page_i: usize, world: Option<P>) {
        match (&mut self.drag, world) {
            // A pointer held still writes nothing: the project is copied only when the drag changes it.
            (Drag::Bend { id, start, controls, t, last }, Some(q)) if *last != Some(q) => {
                *last = Some(q);
                if let Some(w) = prj.write_page(page_i).pages[page_i].wires.iter_mut().find(|w| w.id == *id) {
                    bend_wire(w, q, *start, *controls, *t, self.grid);
                }
            }
            (Drag::Move { start, applied, moving, items, points, lines }, Some(w)) => {
                let total = lines.snap_from(w - *start, points, self.grid);
                let delta = total - *applied;
                if delta.x != 0.0 || delta.y != 0.0 {
                    moving.step(prj.write_page(page_i), page_i, items, delta);
                    *applied = total;
                }
            }
            (Drag::End { start, from, applied, moving, lines }, Some(w)) => {
                let total = lines.snap_from(w - *start, &[*from], self.grid);
                let delta = total - *applied;
                if delta.x != 0.0 || delta.y != 0.0 {
                    moving.step(prj.write_page(page_i), page_i, &BTreeSet::new(), delta);
                    *applied = total;
                }
            }
            (Drag::Turn { turning, start, deg }, Some(w)) => {
                // Steps of 15°, of 1° with Alt held.
                let step = if ui.input(|i| i.modifiers.alt) { 1.0 } else { 15.0 };
                let to = ((direction(turning.pivot, w) - *start) / step).round() * step;
                if to != *deg {
                    grips::turn(&mut prj.write_page(page_i).pages[page_i], turning, to);
                    *deg = to;
                }
            }
            (Drag::Grip { grab, last }, Some(w)) => {
                // The grid point under the pointer: what a grip on it gives does not
                // change between two of them.
                let at = w.snap(self.grid);
                if *last != Some(at) {
                    // A device box too small for its points keeps its last size.
                    let _ = grips::drag_on_grid(prj.write_page(page_i), page_i, grab, w, self.grid);
                    *last = Some(at);
                }
            }
            (Drag::Prop { moving, base, start, last, step }, Some(w)) if *last != Some(text_frames::drag_delta(*base, w - *start, *step)) => {
                let delta = text_frames::drag_delta(*base, w - *start, *step);
                *last = Some(delta);
                let prj = prj.write_page(page_i);
                for (h, from) in moving.iter() {
                    text_fields::place(prj, idx, page_i, h.0, h.1, *from, delta);
                }
            }
            (Drag::FieldWidth { handle, origin, fixed, dir, right, width, last, others }, Some(w)) => {
                let along = (w - *fixed).x * dir.x + (w - *fixed).y * dir.y;
                let to = (if *right { along } else { -along }).max(2.0);
                let to = if ui.input(|i| i.modifiers.alt) { (to * 10.0).round() / 10.0 } else { to.round() };
                if to != *last {
                    *last = to;
                    let anchor = text_fields::format_of(prj, page_i, handle.0, handle.1).anchor.unwrap_or(Anchor::Left);
                    // The anchor point moves so that the side not dragged stays.
                    let at = |w: f32| match (anchor, *right) {
                        (Anchor::Left, true) | (Anchor::Right, false) => 0.0,
                        (Anchor::Center, _) => w / 2.0,
                        (Anchor::Right, true) | (Anchor::Left, false) => w,
                    };
                    let shift = (at(to) - at(*width)) * if *right { 1.0 } else { -1.0 };
                    let prj = prj.write_page(page_i);
                    text_fields::set_format(prj, page_i, handle.0, handle.1, &text_fields::Format { width: Some(to), ..Default::default() });
                    text_fields::place(prj, idx, page_i, handle.0, handle.1, *origin, *dir * shift);
                    for h in others.iter() {
                        text_fields::set_format(prj, page_i, h.0, h.1, &text_fields::Format { width: Some(to), ..Default::default() });
                    }
                }
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Select tool: clicks select, drags move the selection or the texts of a single
    /// selected symbol, drags on empty space select by window. On a page that is not
    /// `editable` only the selection changes.
    fn select_mouse(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, idx: &Index, page_i: usize, rect: Rect, world: Option<P>, editable: bool, out: &mut CanvasOutput) {
        let (mods, shift) = ui.input(|i| (i.modifiers, self.gestures.held(Role::AddToSelection, i.modifiers)));
        self.rotate_while_dragging(ui, prj, page_i, world, editable);
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let ow = self.s2w(rect, origin);
            let turn = self.turn_handle(prj, page_i, rect).filter(|(_, h, _)| editable && h.distance(origin) <= TURN_HANDLE_HIT);
            let turn = turn.and_then(|(_, _, pivot)| Some((grips::start_turn(&prj.pages[page_i], *self.selection.iter().next()?)?, pivot)));
            let grip = self.grip_hit(prj, page_i, ow).filter(|_| editable && turn.is_none()).and_then(|(id, g)| grips::grab(prj, page_i, id, g));
            let handle = self.prop_hit(prj, idx, page_i, ow).filter(|_| editable);
            let end = self.wire_end_hit(prj, page_i, ow).filter(|_| editable && !handle.is_some_and(PropHandle::is_wire));
            let handle = handle.filter(|_| end.is_none());
            // The texts of a single selected symbol are placed on their own; with several
            // selected, dragging a text moves them all.
            let group = handle.filter(|_| self.selection.len() > 1).map(PropHandle::id);
            let hit = self.hit_for_action(prj, page_i, ow).or(group).filter(|_| editable);
            if let Some((turning, pivot)) = turn {
                self.drag = Drag::Turn { turning, start: direction(pivot, ow), deg: 0.0 };
            } else if let Some(grab) = grip {
                self.drag = Drag::Grip { grab, last: None };
            } else if let Some(wire) = hit.and_then(|id| prj.pages[page_i].wires.iter().find(|w| w.id == id))
                .filter(|w| end.is_none() && handle.is_none() && (self.gestures.held(Role::BendSheetWire, mods) || (w.bend.is_some() && self.selection.len() == 1 && self.selection.contains(&w.id) && self.w2s(rect, w.point_at(0.5)).distance(origin) <= 6.0))) {
                self.selection = BTreeSet::from([wire.id]);
                self.drag = Drag::Bend { id: wire.id, start: ow, controls: wire.bezier_offsets(), t: wire.drag_parameter(ow), last: None };
            } else if let Some(end) = end {
                self.start_end_drag(prj, page_i, ow, end);
            } else if let Some(handle) = handle.filter(|h| h.is_wire() || self.selection.len() == 1) {
                let from = text_fields::origin(prj, idx, page_i, handle.0, handle.1, &self.core_labels);
                if handle.is_wire() { self.selection = BTreeSet::from([handle.id()]); }
                self.drag = Drag::Prop { moving: vec![(handle, from)], base: (P::default(), 0.0), start: ow, last: None, step: 0.5 };
            } else if let Some(id) = hit {
                if !self.selection.contains(&id) {
                    if !shift {
                        self.selection.clear();
                    }
                    self.selection.insert(id);
                }
                let items = self.items(prj, page_i);
                let keep = self.keep_connections != self.gestures.held(Role::ReverseKeepConnections, mods);
                let moving = Box::new(routing::Moving::keeping(prj, page_i, &items, keep));
                let page = &prj.pages[page_i];
                let points = snap_lines::points_of(prj, page, &items);
                let lines = snap_lines::SnapLines::without(prj, page, self.grid, &points);
                self.drag = Drag::Move { start: ow, applied: p(0.0, 0.0), moving, items, points, lines };
            } else if self.plan_drag.is_none() {
                self.drag = Drag::Box { start: origin };
            }
        }
        if ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            self.drag_step(ui, prj, idx, page_i, world);
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Box { start } => {
                    if let Some(end) = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.hover_pos())) {
                        self.window_select(prj, page_i, rect, (start, end), shift);
                    }
                }
                Drag::Move { applied, moving, .. } => {
                    moving.finish(prj.write(), page_i);
                    let pg = &prj.pages[page_i];
                    let moved_symbols = pg.symbols.iter().any(|s| self.selection.contains(&s.id)) || pg.junctions.iter().any(|j| self.selection.contains(&j.id));
                    if self.autoconnect && moved_symbols && (applied.x != 0.0 || applied.y != 0.0) {
                        let n = routing::apply_autoconnect(prj.write(), page_i, &self.selection);
                        if n > 0 {
                            out.message = Some(if n == 1 { tr("1 connection drawn automatically").to_string() } else { tr_fmt!("{} connections drawn automatically", n) });
                        }
                    }
                }
                Drag::End { moving, .. } => { moving.finish(prj.write(), page_i); }
                Drag::Prop { moving, last: Some(_), .. } => self.reattach_labels(prj, page_i, &moving),
                Drag::Prop { .. } | Drag::FieldTurn { .. } | Drag::FieldWidth { .. } | Drag::Grip { .. } | Drag::Turn { .. } | Drag::Bend { .. } | Drag::None => {}
            }
        }
        if resp.clicked_by(PointerButton::Primary) {
            if let Some(w) = world {
                let hit = self.hit_for_action(prj, page_i, w);
                if let (true, Some(link)) = (self.gestures.held(Role::OpenLink, mods), hit.and_then(|id| prj.pages[page_i].texts.iter().find(|t| t.id == id)).map(|t| t.link.trim().to_string()).filter(|l| !l.is_empty())) {
                    if openecraft_parts::api::is_web_link(&link) {
                        out.open_url = Some(link);
                    } else {
                        out.message = Some(tr("Only web and e-mail addresses (http, https, mailto) are links").to_string());
                    }
                    return;
                }
                if self.follow_link(prj, idx, page_i, w, mods, out) {
                    return;
                }
                self.select_at(prj, page_i, w, shift);
            }
        }
        if self.gestures.double_clicked(MouseAction::OpenProperties, resp, mods) {
            self.double_click(prj, idx, page_i, world, editable, out);
        }
    }

    /// A double-click on a cross reference follows it, like the key that opens links; on a
    /// free text of a page that can be changed it edits the text in place (#1149); on the
    /// selection it opens its properties.
    fn double_click(&mut self, prj: &Project, idx: &Index, page_i: usize, world: Option<P>, editable: bool, out: &mut CanvasOutput) {
        let text = world.and_then(|w| self.hit_for_action(prj, page_i, w)).filter(|id| editable && prj.pages[page_i].texts.iter().any(|t| t.id == *id));
        if let Some(target) = world.and_then(|w| self.link_at(prj, idx, page_i, w)) {
            out.goto = Some(target);
        } else if let Some(id) = text {
            self.edit_text_in_place(prj, page_i, id);
        } else if !self.selection.is_empty() {
            out.open_properties = true;
            out.double_clicked = true;
        }
    }
}

impl Editor {
    /// Faint highlight of the item under the pointer (select tool).
    #[allow(clippy::too_many_arguments)]
    fn draw_hover(&self, painter: &Painter, rect: Rect, pal: &Palette, prj: &Project, page_i: usize, hit: Option<u64>, an: &Analysis) {
        let Some(id) = hit.filter(|id| !self.selection.contains(id)) else { return };
        let page = &prj.pages[page_i];
        let color = pal.selected.gamma_multiply(0.35);
        if let Some(wire) = page.wires.iter().find(|x| x.id == id) {
            // The whole potential of a wire, as the selection shows it.
            let ids: HashSet<u64> = an.netlist.net_of_wire(id).map(|n| n.wires.iter().map(|x| x.1).collect()).unwrap_or_else(|| HashSet::from([wire.id]));
            for x in page.wires.iter().filter(|x| ids.contains(&x.id)) {
                for s in x.drawn_points().windows(2) { painter.line_segment([self.w2s(rect, s[0]), self.w2s(rect, s[1])], Stroke::new(4.0, color)); }
            }
            return;
        }
        if let Some(b) = ready_bounds(&prj.symbol_table(), page, id) {
            let r = Rect::from_min_max(self.w2s(rect, b.min), self.w2s(rect, b.max)).expand(2.0);
            painter.rect_filled(r, 2.0, color.gamma_multiply(0.3));
            painter.rect_stroke(r, 2.0, Stroke::new(1.0, color), egui::StrokeKind::Outside);
        }
    }

    /// Starts dragging the end `is_a` at `from` of the selected wire `wire` alone.
    fn start_end_drag(&mut self, prj: &Project, page_i: usize, start: P, (wire, is_a, from): (u64, bool, P)) {
        let moving = Box::new(routing::Moving::wire_end(prj, page_i, wire, is_a));
        let lines = snap_lines::SnapLines::without(prj, &prj.pages[page_i], self.grid, &[from]);
        self.drag = Drag::End { start, from, applied: p(0.0, 0.0), moving, lines };
    }

    /// Selects with the window dragged from `start` to `end` (screen): from right to
    /// left what it crosses, else what lies inside; `shift` adds to the selection.
    fn window_select(&mut self, prj: &Project, page_i: usize, rect: Rect, (start, end): (Pos2, Pos2), shift: bool) {
        let sel = R::from_points(self.s2w(rect, start), self.s2w(rect, end));
        let crossing = end.x < start.x;
        if !shift {
            self.selection.clear();
        }
        let symbols = prj.symbol_table();
        let page = &prj.pages[page_i];
        for id in ops::all_ids(page) {
            let usable = graphics::item_layer(page, id).is_none_or(|l| graphics::shown(prj, l, false) && !graphics::locked(prj, l));
            // A crossing window inside a structure box or region touches its devices, not it.
            let within_box = structure_boxes::window_passes_over(page, id, sel, crossing);
            if usable && !within_box && ops::item_bounds(&symbols, page, id).is_some_and(|bb| box_selects(sel, crossing, bb)) {
                self.selection.insert(id);
            }
        }
    }

    /// Pointer shape over the page: move or point over an item, grab over the texts
    /// of a selected symbol (`prop_hit`) and the ends of selected wires (`end_hit`),
    /// crosshair for the drawing tools.
    #[allow(clippy::too_many_arguments)]
    fn cursor(&self, ui: &egui::Ui, page_id: u64, world: Option<P>, editable: bool, hit: Option<u64>, (prop_hit, end_hit, grip, turn): (bool, bool, Option<(Grip, f32)>, bool)) {
        let Some(w) = world else { return };
        // A grip tells that it resizes and the turning handle that it turns, also with
        // the crosshair over the whole canvas.
        let grip = match (&self.tool, &self.drag) {
            (_, Drag::Turn { .. }) => Some(egui::CursorIcon::Grabbing),
            (_, Drag::Grip { grab, .. }) => Some(grip_cursor(grab.grip, grab.angle(), true)),
            (Tool::Select, Drag::None) if editable && turn => Some(egui::CursorIcon::Grab),
            (Tool::Select, Drag::None) if editable => grip.map(|(g, angle)| grip_cursor(g, angle, false)),
            _ => None,
        };
        if let Some(icon) = grip {
            ui.ctx().set_cursor_icon(icon);
            return;
        }
        // With the key that opens links held, a cross reference tells that a click follows it.
        if matches!((&self.tool, &self.drag), (Tool::Select, Drag::None)) && self.gestures.held(Role::OpenLink, ui.input(|i| i.modifiers)) && self.linked_page(page_id, w).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            return;
        }
        if self.full_crosshair {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            return;
        }
        let icon = match (&self.tool, &self.drag) {
            (_, Drag::Bend { .. } | Drag::Prop { .. } | Drag::FieldTurn { .. } | Drag::FieldWidth { .. } | Drag::End { .. }) => egui::CursorIcon::Grabbing,
            (_, Drag::Move { .. }) => egui::CursorIcon::Move,
            (_, Drag::Box { .. }) => egui::CursorIcon::Crosshair,
            (Tool::Select, Drag::None) if editable && end_hit => egui::CursorIcon::Grab,
            (Tool::Select, Drag::None) if editable && self.selection.len() == 1 && prop_hit => egui::CursorIcon::Grab,
            (Tool::Select, Drag::None) if editable && prop_hit => egui::CursorIcon::Move,
            (Tool::Select, Drag::None) => match hit {
                Some(_) if editable => egui::CursorIcon::Move,
                Some(_) => egui::CursorIcon::PointingHand,
                None => egui::CursorIcon::Crosshair,
            },
            _ if editable || self.tool.is_review() => egui::CursorIcon::Crosshair,
            _ => egui::CursorIcon::NotAllowed,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    /// A click of the select tool at `q`: selects the item there (Shift toggles it).
    fn select_at(&mut self, prj: &Project, page_i: usize, q: P, shift: bool) -> Option<u64> {
        let hit = self.hit_for_action(prj, page_i, q);
        match hit {
            Some(id) => {
                if shift {
                    if !self.selection.remove(&id) {
                        self.selection.insert(id);
                    }
                } else {
                    self.selection.clear();
                    self.selection.insert(id);
                }
                if let Some(s) = prj.pages[page_i].symbols.iter().find(|s| s.id == id) {
                    self.place_ctx.remember(prj, s);
                }
            }
            None if !shift => self.selection.clear(),
            None => {}
        }
        hit
    }

    /// Comment and markup tools: two clicks for lines and rectangles, one otherwise;
    /// a typed point acts as a click.
    fn review_mouse(&mut self, resp: &egui::Response, world: Option<P>, out: &mut CanvasOutput) {
        let click = resp.clicked_by(PointerButton::Primary).then_some(world).flatten().or_else(|| self.typed.take());
        let Some(w) = click else { return };
        match self.tool {
            Tool::Comment => out.review = Some(ReviewInput::Comment(w)),
            Tool::Markup(MarkupKind::Text, pen) => out.review = Some(ReviewInput::Markup(MarkupKind::Text, pen, w, w)),
            Tool::Markup(kind, pen) => match self.pts.pop() {
                None => self.pts.push(w),
                Some(a) if a.dist(w) > 0.5 => out.review = Some(ReviewInput::Markup(kind, pen, a, w)),
                // A second click on the start point keeps it.
                Some(a) => self.pts.push(a),
            },
            _ => {}
        }
    }
}

/// Draws a symbol preview into a small rectangle (symbol library).
pub fn symbol_icon(ui: &mut egui::Ui, prj: &Project, key: &str, size: Vec2) -> egui::Response {
    let (resp, painter) = ui.allocate_painter(size, Sense::click());
    if !ui.is_rect_visible(resp.rect) {
        return resp;
    }
    let Some(def) = prj.symbol(key) else { return resp };
    let pal = Palette::new(ui.visuals().dark_mode);
    let b = def.bounds;
    let zoom = ((size.x - 6.0) / b.width()).min((size.y - 6.0) / b.height()).min(3.2);
    let center = resp.rect.center();
    let origin = center - vec2(b.center().x, b.center().y) * zoom;
    let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
    let inst = ops::symbol_preview(prj, &def);
    render::draw_symbol(&mut d, &def, &inst, Ink::Line);
    resp
}

/// A press in a canvas takes the keys back from a field, list or button used before
/// (their focus would keep R, Del and Enter away from the canvas).
pub fn take_keys(ui: &egui::Ui, resp: &egui::Response) {
    if resp.contains_pointer() && ui.input(|i| i.pointer.any_pressed()) {
        ui.memory_mut(|m| m.stop_text_input());
    }
}


#[cfg(test)]
mod tests;
