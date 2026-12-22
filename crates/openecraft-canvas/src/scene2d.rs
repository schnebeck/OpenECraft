//! The retained scene of a page (roadmap 1.4, `docs/roadmap/plans/1-4-gpu-scene.md`): a
//! [`SceneBuilder`] records a page through [`Draw`] into chunks, one per item of the page
//! ([`Draw::item`], [`Draw::begin_symbol`]) and one per run of drawing that belongs to none
//! (frame, report tables, dots). A chunk keeps its calls, their hash and their geometry,
//! tessellated in page millimetres so that it holds at any pan and zoom; recording the page
//! again tessellates only the chunks whose hash changed. Lines, outlines, fills and circles
//! become [`Vertex`]es; [`Scene::expand`] is the twin of the vertex shader of the graphics card
//! (plan step 4) and turns them into the triangles the painter ([`EguiDraw`]) would draw at a
//! view: the same widths, feathering, miters, dashes and pixel snapping. Texts and pictures
//! are still drawn by the painter ([`Scene::paint`]) until plan step 3. Not used by the editor
//! yet.

use crate::editor::{convex, fill_mesh, fingerprint, stroke_runs, EguiDraw, Palette, Runs, Textures};
use egui::emath::GuiRounding;
use egui::epaint::{CircleShape, TessellationOptions, Tessellator};
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Shape, Stroke, Vec2};
use openecraft_core::geom::{cubic_points_within, Cubic, P, R};
use openecraft_core::model::{ImageItem, SymbolInst};
use openecraft_core::render::{Draw, Ink, TextStyle};
use openecraft_core::symbols::{Anchor, SymbolDef};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::discriminant;
use std::sync::Arc;

/// What a chunk draws: an item of the page, a placed symbol, or drawing of the page itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Page,
    Item(u64),
    Symbol(u64),
}

/// A chunk of a scene: its owner and how many chunks of the same owner come before it (the
/// runs of the page between items, a wire drawn again for its number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub owner: Owner,
    pub n: u32,
}

/// A recorded call of [`Draw`].
#[derive(Clone, Debug)]
enum Call {
    Line(P, P, f32, Ink, bool),
    Poly(Vec<P>, bool, f32, Ink, bool),
    Circle(P, f32, f32, Ink, bool),
    Text(P, String, TextStyle, Ink),
    Image(ImageItem),
    ImageQuad(ImageItem, [P; 4]),
    /// The size of the following reference drawing item, mm on the page (0: every size).
    Detail(f32),
}

/// How a vertex is placed around its point by the view ([`Scene::expand`]): a fill, its
/// feathered edge, or one of the four edges of a stroke (outer and inner, on the side of the
/// normal and opposite), the opposite outer edge in the fill colour where a stroke closes
/// around a fill, or a corner of a circle's square.
pub mod role {
    pub const FILL: u16 = 0;
    pub const FILL_IN: u16 = 1;
    pub const FILL_OUT: u16 = 2;
    pub const OUT_L: u16 = 3;
    pub const IN_L: u16 = 4;
    pub const IN_R: u16 = 5;
    pub const OUT_R: u16 = 6;
    pub const EDGE: u16 = 7;
    pub const CIRCLE: u16 = 8;
}

/// Flags of a vertex: the point of a vertical (`SNAP_X`) or horizontal (`SNAP_Y`) line
/// rounded to pixels, at the end with the lower coordinate along it (`LOW`); the outer edges
/// at the start or end of an open line extended by a pixel (`CAP_START`, `CAP_END`); a circle
/// filled (`FILLED`).
pub mod flag {
    pub const SNAP_X: u16 = 1;
    pub const SNAP_Y: u16 = 2;
    pub const LOW: u16 = 4;
    pub const CAP_START: u16 = 8;
    pub const CAP_END: u16 = 16;
    pub const FILLED: u16 = 32;
}

/// A vertex of a scene, in page millimetres: 36 bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub pos: [f32; 2],
    /// Direction the edges are moved in, as long as a miter needs (egui's path normals).
    pub normal: [f32; 2],
    /// Width of the stroke, mm.
    pub width: f32,
    /// Radius of a circle, mm; on a vertical or horizontal line, where its other end lies along it.
    pub radius: f32,
    /// Size of a reference drawing item, mm: left out under half a pixel; 0: always drawn.
    pub detail: f32,
    /// [`ink_code`] of the colour.
    pub ink: u32,
    pub role: u16,
    pub flags: u16,
}

/// An ink as a vertex holds it: the index of a palette colour, or an RGB colour with the top bit.
pub fn ink_code(ink: Ink) -> u32 {
    match ink {
        Ink::Line => 0,
        Ink::Wire => 1,
        Ink::Text => 2,
        Ink::Frame => 3,
        Ink::FrameText => 4,
        Ink::Selected => 5,
        Ink::Highlight => 6,
        Ink::Ghost => 7,
        Ink::Pin => 8,
        Ink::CrossRef => 9,
        Ink::Error => 10,
        Ink::Plate => 11,
        Ink::Fill => 12,
        Ink::Paper => 13,
        Ink::Color([r, g, b]) => (1 << 31) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
    }
}

/// The ink of an [`ink_code`].
pub fn ink_of(code: u32) -> Ink {
    const INKS: [Ink; 14] = [Ink::Line, Ink::Wire, Ink::Text, Ink::Frame, Ink::FrameText, Ink::Selected, Ink::Highlight, Ink::Ghost, Ink::Pin, Ink::CrossRef, Ink::Error, Ink::Plate, Ink::Fill, Ink::Paper];
    if code & (1 << 31) != 0 {
        Ink::Color([(code >> 16) as u8, (code >> 8) as u8, code as u8])
    } else {
        INKS.get(code as usize).copied().unwrap_or(Ink::Line)
    }
}

/// A part of a chunk's geometry, in drawing order.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Triangles: a range of [`Geometry::indices`].
    Mesh(std::ops::Range<u32>),
    /// A dashed line: the eight vertices of its stroke from this one, cut into dashes by the view.
    Dashed(u32),
    /// A circle: the four corners of its square from this vertex.
    Circle(u32),
    /// A text or a picture, drawn by the painter: the index of the call.
    Painter(u32),
}

/// The tessellated calls of a chunk.
#[derive(Debug, Default, PartialEq)]
pub struct Geometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub pieces: Vec<Piece>,
}

/// The calls of one owner in a row, their hash and their geometry.
#[derive(Debug)]
pub struct Chunk {
    pub key: Key,
    pub hash: u64,
    calls: Vec<Call>,
    pub geometry: Arc<Geometry>,
}

/// A recorded page: its chunks in drawing order and the areas that lead to other pages.
#[derive(Debug, Default)]
pub struct Scene {
    pub chunks: Vec<Chunk>,
    pub links: Vec<(R, usize)>,
    /// Chunks tessellated by this recording; the others were taken from the scene before.
    pub tessellated: usize,
}

/// What changed from one scene of a page to the next.
#[derive(Debug, Default, PartialEq)]
pub struct Diff {
    /// Chunks that are new or drew something else.
    pub changed: Vec<Key>,
    /// Chunks that are gone.
    pub removed: Vec<Key>,
}

impl Scene {
    /// The chunks that differ from `old`.
    pub fn diff(&self, old: &Scene) -> Diff {
        let before: HashMap<Key, u64> = old.chunks.iter().map(|c| (c.key, c.hash)).collect();
        let now: HashMap<Key, u64> = self.chunks.iter().map(|c| (c.key, c.hash)).collect();
        Diff {
            changed: self.chunks.iter().filter(|c| before.get(&c.key) != Some(&c.hash)).map(|c| c.key).collect(),
            removed: old.chunks.iter().filter(|c| !now.contains_key(&c.key)).map(|c| c.key).collect(),
        }
    }

    /// The bytes of the vertices and indices.
    pub fn bytes(&self) -> usize {
        self.chunks.iter().map(|c| c.geometry.vertices.len() * size_of::<Vertex>() + c.geometry.indices.len() * 4).sum()
    }

    /// The triangles of the scene at `view` in screen points, without texts and pictures.
    pub fn expand(&self, view: &View) -> Mesh {
        let mut out = Mesh::default();
        for c in &self.chunks {
            for piece in &c.geometry.pieces {
                view.piece(&c.geometry, piece, &mut out);
            }
        }
        out
    }

    /// Draws the scene with `painter` at `view`: the geometry as expanded, texts and pictures
    /// through [`EguiDraw`], in the order they were recorded.
    pub fn paint(&self, painter: &Painter, view: &View, textures: Option<&Textures>) {
        let mut mesh = Mesh::default();
        for c in &self.chunks {
            for piece in &c.geometry.pieces {
                let Piece::Painter(i) = piece else {
                    view.piece(&c.geometry, piece, &mut mesh);
                    continue;
                };
                if !mesh.is_empty() {
                    painter.add(Shape::mesh(std::mem::take(&mut mesh)));
                }
                let mut d = EguiDraw { painter, origin: view.origin, zoom: view.zoom, pal: view.pal, force: None, mirror: None, textures, links: Vec::new() };
                match &c.calls[*i as usize] {
                    Call::Text(pos, text, style, ink) => d.styled_text(*pos, text, style, *ink),
                    Call::Image(img) => d.image(img),
                    Call::ImageQuad(img, corners) => d.image_quad(img, corners),
                    _ => {}
                }
            }
        }
        if !mesh.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
    }
}

/// Records a page into a [`Scene`] ([`SceneBuilder::finish`]).
#[derive(Default)]
pub struct SceneBuilder {
    chunks: Vec<(Key, Vec<Call>)>,
    counts: HashMap<Owner, u32>,
    links: Vec<(R, usize)>,
}

impl SceneBuilder {
    fn calls(&mut self) -> &mut Vec<Call> {
        if self.chunks.is_empty() {
            self.start(Owner::Page);
        }
        &mut self.chunks.last_mut().expect("a chunk").1
    }

    fn start(&mut self, owner: Owner) {
        // A run that drew nothing gives its number back, so that the keys of the runs after it
        // do not depend on how many symbols and items came before.
        if let Some((key, _)) = self.chunks.pop_if(|c| c.0.owner != owner && c.1.is_empty()) {
            *self.counts.get_mut(&key.owner).expect("a counted chunk") -= 1;
        }
        if self.chunks.last().is_some_and(|c| c.0.owner == owner) {
            return;
        }
        let n = self.counts.entry(owner).or_default();
        self.chunks.push((Key { owner, n: *n }, Vec::new()));
        *n += 1;
    }

    /// The scene of what was recorded; chunks that `prev` has with the same calls keep its geometry.
    pub fn finish(self, prev: Option<&Scene>) -> Scene {
        let old: HashMap<(Key, u64), &Arc<Geometry>> = prev.map(|s| s.chunks.iter().map(|c| ((c.key, c.hash), &c.geometry)).collect()).unwrap_or_default();
        let mut tessellated = 0;
        let chunks = self
            .chunks
            .into_iter()
            .filter(|(_, calls)| !calls.is_empty())
            .map(|(key, calls)| {
                let hash = hash_calls(&calls);
                let geometry = old.get(&(key, hash)).map(|g| Arc::clone(g)).unwrap_or_else(|| {
                    tessellated += 1;
                    Arc::new(tessellate(&calls))
                });
                Chunk { key, hash, calls, geometry }
            })
            .collect();
        Scene { chunks, links: self.links, tessellated }
    }
}

impl Draw for SceneBuilder {
    fn line(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        self.calls().push(Call::Line(a, b, width, ink, dashed));
    }
    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        self.calls().push(Call::Poly(pts.to_vec(), closed, width, ink, fill));
    }
    /// The painter places a curve's points for its zoom; the scene for the closest zoom (a
    /// tenth of a point at 8 points per millimetre).
    fn curve(&mut self, pieces: &[Cubic], closed: bool, width: f32, ink: Ink, fill: bool) {
        let mut pts = cubic_points_within(pieces, 0.0125);
        if closed && pts.len() > 1 {
            pts.pop();
        }
        self.poly(&pts, closed, width, ink, fill);
    }
    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        self.calls().push(Call::Circle(c, r, width, ink, fill));
    }
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: openecraft_core::model::VAnchor, ink: Ink) {
        self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        self.calls().push(Call::Text(pos, text.to_string(), *style, ink));
    }
    fn image(&mut self, img: &ImageItem) {
        self.calls().push(Call::Image(img.clone()));
    }
    fn image_quad(&mut self, img: &ImageItem, corners: &[P; 4]) {
        self.calls().push(Call::ImageQuad(img.clone(), *corners));
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        self.links.push((R::from_points(min, max), page));
    }
    fn item(&mut self, id: Option<u64>) {
        self.start(id.map_or(Owner::Page, Owner::Item));
    }
    fn begin_symbol(&mut self, _def: &SymbolDef, s: &SymbolInst) {
        self.start(Owner::Symbol(s.id));
    }
    fn end_symbol(&mut self) {
        self.start(Owner::Page);
    }
    fn detail(&mut self, size: Option<f32>) {
        self.calls().push(Call::Detail(size.unwrap_or(0.0)));
    }
}

fn hash_calls(calls: &[Call]) -> u64 {
    let mut h = DefaultHasher::new();
    let f = |h: &mut DefaultHasher, v: &[f32]| v.iter().for_each(|x| x.to_bits().hash(h));
    let pt = |h: &mut DefaultHasher, q: &P| f(h, &[q.x, q.y]);
    for c in calls {
        discriminant(c).hash(&mut h);
        match c {
            Call::Line(a, b, w, ink, dashed) => {
                f(&mut h, &[a.x, a.y, b.x, b.y, *w]);
                (ink_code(*ink), dashed).hash(&mut h);
            }
            Call::Poly(pts, closed, w, ink, fill) => {
                pts.iter().for_each(|q| pt(&mut h, q));
                f(&mut h, &[*w]);
                (pts.len(), closed, ink_code(*ink), fill).hash(&mut h);
            }
            Call::Circle(c, r, w, ink, fill) => {
                f(&mut h, &[c.x, c.y, *r, *w]);
                (ink_code(*ink), fill).hash(&mut h);
            }
            Call::Text(pos, text, st, ink) => {
                f(&mut h, &[pos.x, pos.y, st.size, st.angle, st.width]);
                (text, st.bold, st.italic, st.underline, ink_code(*ink)).hash(&mut h);
                (discriminant(&st.h), discriminant(&st.v), discriminant(&st.font)).hash(&mut h);
            }
            Call::Image(img) | Call::ImageQuad(img, _) => {
                f(&mut h, &[img.a.x, img.a.y, img.b.x, img.b.y, img.angle]);
                (img.id, fingerprint(&img.file)).hash(&mut h);
                if let Call::ImageQuad(_, corners) = c {
                    corners.iter().for_each(|q| pt(&mut h, q));
                }
            }
            Call::Detail(size) => f(&mut h, &[*size]),
        }
    }
    h.finish()
}

/// Points and normals of an open path, as egui's `Path::add_open_points` makes them: miters,
/// and corners sharper than a right angle cut off by two points.
fn open_normals(pts: &[Pos2]) -> Vec<(Pos2, Vec2)> {
    let n = pts.len();
    let dir = |a: Pos2, b: Pos2| (b - a).normalized().rot90();
    if n == 2 {
        let normal = dir(pts[0], pts[1]);
        return vec![(pts[0], normal), (pts[1], normal)];
    }
    let mut out = vec![(pts[0], dir(pts[0], pts[1]))];
    let mut n0 = dir(pts[0], pts[1]);
    for i in 1..n - 1 {
        let mut n1 = dir(pts[i], pts[i + 1]);
        if n0 == Vec2::ZERO {
            n0 = n1;
        } else if n1 == Vec2::ZERO {
            n1 = n0;
        }
        let normal = (n0 + n1) * 0.5;
        let length_sq = normal.length_sq();
        if length_sq < 0.5 {
            let center = normal.normalized();
            let (n0c, n1c) = ((n0 + center) * 0.5, (n1 + center) * 0.5);
            out.push((pts[i], n0c / n0c.length_sq()));
            out.push((pts[i], n1c / n1c.length_sq()));
        } else {
            out.push((pts[i], normal / length_sq));
        }
        n0 = n1;
    }
    out.push((pts[n - 1], dir(pts[n - 2], pts[n - 1])));
    out
}

/// Points and normals of a closed path, as egui's `Path::add_line_loop` makes them.
fn loop_normals(pts: &[Pos2]) -> Vec<(Pos2, Vec2)> {
    let n = pts.len();
    let mut n0 = (pts[0] - pts[n - 1]).normalized().rot90();
    (0..n)
        .map(|i| {
            let mut n1 = (pts[(i + 1) % n] - pts[i]).normalized().rot90();
            if n0 == Vec2::ZERO {
                n0 = n1;
            } else if n1 == Vec2::ZERO {
                n1 = n0;
            }
            let normal = (n0 + n1) * 0.5;
            n0 = n1;
            (pts[i], normal / normal.length_sq())
        })
        .collect()
}

/// egui's `cw_signed_area`: negative for a path egui turns round before filling it.
fn cw_signed_area(path: &[(Pos2, Vec2)]) -> f64 {
    let mut prev = path.last().map_or(Pos2::ZERO, |p| p.0);
    path.iter()
        .map(|(q, _)| {
            let a = f64::from(prev.x * q.y - q.x * prev.y);
            prev = *q;
            a
        })
        .sum()
}

/// Builds the geometry of a chunk's calls.
struct Tess {
    g: Geometry,
    detail: f32,
}

impl Tess {
    fn vertex(&mut self, q: Pos2, n: Vec2, width: f32, ink: Ink, role: u16, flags: u16) -> u32 {
        let v = Vertex { pos: [q.x, q.y], normal: [n.x, n.y], width, radius: 0.0, detail: self.detail, ink: ink_code(ink), role, flags };
        self.g.vertices.push(v);
        self.g.vertices.len() as u32 - 1
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.g.indices.extend([a, b, c]);
    }

    /// Records the triangles added since `from` as one piece.
    fn piece(&mut self, from: u32) {
        let to = self.g.indices.len() as u32;
        if to > from {
            self.g.pieces.push(Piece::Mesh(from..to));
        }
    }

    /// The four edges of a stroke at each point of `path` (`ends`: open, with flags for its two
    /// ends; none: closed), joined as egui joins them; `fill`: the outer edge opposite the
    /// normal takes this ink, and the fill spans it.
    fn stroke(&mut self, path: &[(Pos2, Vec2)], width: f32, ink: Ink, ends: Option<[u16; 2]>, fill: Option<Ink>) {
        let n = path.len() as u32;
        if n < 2 {
            return;
        }
        let from = self.g.indices.len() as u32;
        let idx = self.g.vertices.len() as u32;
        for (i, (q, nm)) in path.iter().enumerate() {
            let at = match ends {
                Some([a, _]) if i == 0 => a | flag::CAP_START,
                Some([_, b]) if i + 1 == path.len() => b | flag::CAP_END,
                _ => 0,
            };
            let at = if fill.is_some() { at | flag::FILLED } else { at };
            let plain = at & !(flag::CAP_START | flag::CAP_END);
            self.vertex(*q, *nm, width, ink, role::OUT_L, at);
            self.vertex(*q, *nm, width, ink, role::IN_L, plain);
            self.vertex(*q, *nm, width, ink, role::IN_R, plain);
            match fill {
                Some(f) => self.vertex(*q, *nm, width, f, role::EDGE, plain),
                None => self.vertex(*q, *nm, width, ink, role::OUT_R, at),
            };
        }
        let quad = |t: &mut Tess, i0: u32, i1: u32| {
            for k in 0..3 {
                t.tri(idx + 4 * i0 + k, idx + 4 * i0 + k + 1, idx + 4 * i1 + k);
                t.tri(idx + 4 * i0 + k + 1, idx + 4 * i1 + k, idx + 4 * i1 + k + 1);
            }
        };
        if ends.is_some() {
            self.tri(idx, idx + 1, idx + 2);
            self.tri(idx, idx + 2, idx + 3);
            for i1 in 1..n {
                quad(self, i1 - 1, i1);
            }
            let e = idx + 4 * (n - 1);
            self.tri(e, e + 1, e + 2);
            self.tri(e, e + 2, e + 3);
        } else {
            for i1 in 0..n {
                quad(self, (i1 + n - 1) % n, i1);
            }
            if fill.is_some() {
                for i in 2..n {
                    self.tri(idx + 3, idx + 3 + 4 * (i - 1), idx + 3 + 4 * i);
                }
            }
        }
        self.piece(from);
    }

    /// A convex area with its feathered edge, as egui's `fill_closed_path`.
    fn fill(&mut self, path: &[(Pos2, Vec2)], ink: Ink) {
        let n = path.len() as u32;
        if n < 3 {
            return;
        }
        let from = self.g.indices.len() as u32;
        let idx = self.g.vertices.len() as u32;
        let mut i0 = n - 1;
        for i1 in 0..n {
            let (q, nm) = path[i1 as usize];
            self.vertex(q, nm, 0.0, ink, role::FILL_IN, 0);
            self.vertex(q, nm, 0.0, ink, role::FILL_OUT, 0);
            self.tri(idx + i1 * 2, idx + i0 * 2, idx + 1 + 2 * i0);
            self.tri(idx + 1 + i0 * 2, idx + 1 + i1 * 2, idx + 2 * i1);
            i0 = i1;
        }
        for i in 2..n {
            self.tri(idx, idx + 2 * (i - 1), idx + 2 * i);
        }
        self.piece(from);
    }

    /// A line from `a` to `b`: its flags at both ends where egui rounds it to pixels.
    fn segment(&mut self, a: P, b: P, width: f32, ink: Ink, dashed: bool) {
        let (a, b) = (pos2(a.x, a.y), pos2(b.x, b.y));
        let axis = if dashed {
            0
        } else if a.x == b.x {
            flag::SNAP_X
        } else if a.y == b.y {
            flag::SNAP_Y
        } else {
            0
        };
        let a_low = if axis == flag::SNAP_X { a.y < b.y } else { a.x < b.x };
        let low = |is: bool| if axis != 0 && is { flag::LOW } else { 0 };
        let start = self.g.vertices.len() as u32;
        self.stroke(&open_normals(&[a, b]), width, ink, Some([axis | low(a_low), axis | low(!a_low)]), None);
        // Each end knows where the other lies along the line: rounded onto the same pixel, egui
        // draws nothing of it.
        let along = |q: Pos2| if axis == flag::SNAP_X { q.y } else { q.x };
        if axis != 0 {
            for (k, v) in self.g.vertices[start as usize..].iter_mut().enumerate() {
                v.radius = along(if k < 4 { b } else { a });
            }
        }
        if dashed {
            // The view cuts the line into dashes.
            if let Some(Piece::Mesh(_)) = self.g.pieces.last() {
                self.g.pieces.pop();
                self.g.pieces.push(Piece::Dashed(start));
            }
        }
    }

    fn poly(&mut self, pts: &[P], closed: bool, width: f32, ink: Ink, fill: bool) {
        let v: Vec<Pos2> = pts.iter().map(|q| pos2(q.x, q.y)).collect();
        if fill {
            if pts.len() > 3 && !convex(pts) {
                let mesh = fill_mesh(pts, &v, Color32::WHITE);
                let from = self.g.indices.len() as u32;
                let idx = self.g.vertices.len() as u32;
                for q in &v {
                    self.vertex(*q, Vec2::ZERO, 0.0, ink, role::FILL, 0);
                }
                self.g.indices.extend(mesh.indices.iter().map(|i| idx + i));
                self.piece(from);
                if width > 0.0 && v.len() >= 2 {
                    self.stroke(&loop_normals(&v), width, ink, None, None);
                }
            } else if v.len() >= 2 {
                let mut path = loop_normals(&v);
                if cw_signed_area(&path) < 0.0 {
                    path.reverse();
                    path.iter_mut().for_each(|p| p.1 = -p.1);
                }
                if width > 0.0 {
                    self.stroke(&path, width, ink, None, Some(ink));
                } else {
                    self.fill(&path, ink);
                }
            }
        } else {
            match stroke_runs(v, closed) {
                Runs::Loop(v) => self.stroke(&loop_normals(&v), width, ink, None, None),
                Runs::Open(runs) => {
                    for run in runs {
                        self.stroke(&open_normals(&run), width, ink, Some([0, 0]), None);
                    }
                }
            }
        }
    }

    fn circle(&mut self, c: P, r: f32, width: f32, ink: Ink, fill: bool) {
        let from = self.g.indices.len() as u32;
        let first = self.g.vertices.len() as u32;
        for corner in [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)] {
            let i = self.vertex(pos2(c.x, c.y), corner, width, ink, role::CIRCLE, if fill { flag::FILLED } else { 0 });
            self.g.vertices[i as usize].radius = r;
        }
        self.tri(first, first + 1, first + 2);
        self.tri(first, first + 2, first + 3);
        self.piece(from);
        self.g.pieces.pop();
        self.g.pieces.push(Piece::Circle(first));
    }
}

/// The geometry of a chunk's calls in page millimetres.
fn tessellate(calls: &[Call]) -> Geometry {
    let mut t = Tess { g: Geometry::default(), detail: 0.0 };
    for (i, c) in calls.iter().enumerate() {
        match c {
            Call::Line(a, b, w, ink, dashed) => t.segment(*a, *b, *w, *ink, *dashed),
            Call::Poly(pts, closed, w, ink, fill) => t.poly(pts, *closed, *w, *ink, *fill),
            Call::Circle(c, r, w, ink, fill) => t.circle(*c, *r, *w, *ink, *fill),
            Call::Text(..) | Call::Image(_) | Call::ImageQuad(..) => t.g.pieces.push(Piece::Painter(i as u32)),
            Call::Detail(size) => t.detail = *size,
        }
    }
    t.g
}

/// Where and how a scene is shown: the screen point of the page origin, points per millimetre,
/// pixels per point and the colours.
pub struct View<'a> {
    pub origin: Pos2,
    pub zoom: f32,
    pub ppp: f32,
    pub pal: &'a Palette,
}

impl View<'_> {
    /// Width of a stroke in points, as the painter's `(width * zoom).max(1.0)`.
    fn width(&self, v: &Vertex) -> f32 {
        (v.width * self.zoom).max(1.0)
    }

    /// Whether a reference drawing item is smaller than half a pixel, as [`Draw::view`] leaves out.
    fn hidden(&self, v: &Vertex) -> bool {
        v.detail > 0.0 && v.detail * self.zoom * self.ppp < 0.5
    }

    /// The point of a vertex on the screen, rounded to pixels as egui rounds the ends of a
    /// vertical or horizontal line segment; true: both ends of the segment fell on one point,
    /// where egui's line has no normal.
    fn point(&self, v: &Vertex) -> (Pos2, bool) {
        let mut c = pos2(self.origin.x + v.pos[0] * self.zoom, self.origin.y + v.pos[1] * self.zoom);
        let stroke = Stroke::new(self.width(v), Color32::WHITE);
        let quarter = 0.25 / self.ppp;
        let low = v.flags & flag::LOW != 0;
        let end = |x: f32, low: bool| (x + if low { quarter } else { -quarter }).round_to_pixel_center(self.ppp);
        let (o, k) = if v.flags & flag::SNAP_X != 0 { (self.origin.y, 1) } else { (self.origin.x, 0) };
        if v.flags & (flag::SNAP_X | flag::SNAP_Y) == 0 {
            return (c, false);
        }
        stroke.round_center_to_pixel(self.ppp, &mut c[1 - k]);
        c[k] = end(c[k], low);
        (c, c[k] == end(o + v.radius * self.zoom, !low))
    }

    /// A vertex on the screen: what the vertex shader computes (plan step 6). Strokes thinner
    /// than 0.9 pixel are a ridge two pixels wide, fainter instead of thinner, as egui draws them.
    pub fn vertex(&self, v: &Vertex) -> egui::epaint::Vertex {
        let (mut c, collapsed) = self.point(v);
        let n = if collapsed { Vec2::ZERO } else { vec2(v.normal[0], v.normal[1]) };
        let f = 1.0 / self.ppp;
        let w = self.width(v);
        let thin = w <= 0.9 * f;
        if thin && v.flags & flag::FILLED != 0 && v.role != role::CIRCLE {
            // egui moves a thin stroke around a fill outwards, so that the fill keeps its size.
            c += 0.5 * (f - w) * n;
        }
        let color = self.pal.ink(ink_of(v.ink));
        let (inner, outer) = (0.5 * (w - f), 0.5 * (w + f));
        let cap = if v.flags & flag::CAP_START != 0 {
            n.rot90() * f
        } else if v.flags & flag::CAP_END != 0 {
            -n.rot90() * f
        } else {
            Vec2::ZERO
        };
        let none = Color32::TRANSPARENT;
        let (pos, color) = match (v.role, thin) {
            (role::FILL_IN, _) => (c - 0.5 * f * n, color),
            (role::FILL_OUT, _) => (c + 0.5 * f * n, none),
            (role::OUT_L, true) => (c + n * f, none),
            (role::OUT_L, false) => (c + n * outer + cap, none),
            (role::IN_L | role::IN_R, true) => (c, color.gamma_multiply(w / f)),
            (role::IN_L, false) => (c + n * inner, color),
            (role::IN_R, false) => (c - n * inner, color),
            (role::OUT_R, true) => (c - n * f, none),
            (role::OUT_R, false) => (c - n * outer + cap, none),
            (role::EDGE, true) => (c - n * f, color),
            (role::EDGE, false) => (c - n * outer, color),
            _ => (c, color),
        };
        egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color }
    }

    /// Appends the triangles of a piece at this view.
    fn piece(&self, g: &Geometry, piece: &Piece, out: &mut Mesh) {
        match piece {
            Piece::Mesh(range) => {
                let indices = &g.indices[range.start as usize..range.end as usize];
                let (lo, hi) = indices.iter().fold((u32::MAX, 0), |(lo, hi), i| (lo.min(*i), hi.max(*i)));
                if g.vertices[lo as usize..=hi as usize].iter().any(|v| self.hidden(v)) {
                    return;
                }
                let base = out.vertices.len() as u32;
                out.vertices.extend(g.vertices[lo as usize..=hi as usize].iter().map(|v| self.vertex(v)));
                out.indices.extend(indices.iter().map(|i| base + i - lo));
            }
            Piece::Dashed(first) => self.dashes(&g.vertices[*first as usize..*first as usize + 8], out),
            Piece::Circle(first) => self.circle(&g.vertices[*first as usize], out),
            Piece::Painter(_) => {}
        }
    }

    /// The dashes of a dashed line as the painter cuts it (`Shape::dashed_line` with dashes of
    /// 1.5 and gaps of 1.0 times `zoom.max(0.5)` points), each a line segment of its own, rounded
    /// to pixels where it is vertical or horizontal.
    fn dashes(&self, line: &[Vertex], out: &mut Mesh) {
        let (a, b) = (line[0], line[4]);
        if self.hidden(&a) {
            return;
        }
        let (pa, pb) = (pos2(a.pos[0], a.pos[1]), pos2(b.pos[0], b.pos[1]));
        let len = (pb - pa).length() * self.zoom;
        let z = self.zoom.max(0.5);
        let (dash, gap) = (1.5 * z, 1.0 * z);
        let mut t = 0.0;
        while t < len {
            let (s, e) = (pa + (pb - pa) * (t / len), pa + (pb - pa) * ((t + dash).min(len) / len));
            let mut dashed = Tess { g: Geometry::default(), detail: 0.0 };
            dashed.segment(openecraft_core::geom::p(s.x, s.y), openecraft_core::geom::p(e.x, e.y), a.width, ink_of(a.ink), false);
            let base = out.vertices.len() as u32;
            out.vertices.extend(dashed.g.vertices.iter().map(|v| self.vertex(v)));
            out.indices.extend(dashed.g.indices.iter().map(|i| base + i));
            t += dash + gap;
        }
    }

    /// A circle as egui tessellates it without its prepared discs: the coverage the fragment
    /// shader's distance gives. Its stroke lies outside the radius, as the painter's.
    fn circle(&self, v: &Vertex, out: &mut Mesh) {
        if self.hidden(v) {
            return;
        }
        let c = pos2(self.origin.x + v.pos[0] * self.zoom, self.origin.y + v.pos[1] * self.zoom);
        let r = (v.radius * self.zoom).max(1.0);
        let color = self.pal.ink(ink_of(v.ink));
        let shape = if v.flags & flag::FILLED != 0 { CircleShape::filled(c, r, color) } else { CircleShape::stroke(c, r, Stroke::new(self.width(v), color)) };
        let options = TessellationOptions { prerasterized_discs: false, ..Default::default() };
        Tessellator::new(self.ppp, options, [1, 1], Vec::new()).tessellate_circle(shape, out);
    }
}

#[cfg(test)]
mod tests;
