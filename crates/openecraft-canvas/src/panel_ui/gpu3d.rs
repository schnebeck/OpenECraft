//! The 3D view drawn by the graphics card (OpenGL 3 or WebGL 2 through egui_glow): the
//! [`Scene3d`] is uploaded when it changes, each frame only passes the camera. A depth
//! buffer takes the place of the painting order, multisampling smooths the edges; both
//! live in a framebuffer of the view's own, which is then copied into the window.
//! Without OpenGL 3 / WebGL 2, or after an error, the view is projected on the processor
//! again ([`super::view3d::project`]).
//!
//! The wires keep the rules of the painted view: they show through the cable ducts (the
//! ducts are drawn after them where no wire is, by the stencil buffer), walls, ceilings
//! and doors seen from the outside are translucent, the selected wire or route is on top.

use super::instancing::tri_normal;
use super::scene3d::{light, packed_normal, shade, Highlight, Scene3d, SceneFace, SceneLine, SceneSide, NO_TINT};
use super::OUTER_WALLS;
use egui::{Color32, Pos2, Rect, Vec2};
use glow::HasContext;
use openecraft_core::parts::bvh::Frustum;
use openecraft_core::parts::vec3::{dot, sub, V3};
use std::sync::{Arc, Mutex};

/// Nearest depth drawn (mm), as by the processor.
pub(super) const NEAR: f32 = 10.0;
/// Samples per pixel (at most what the graphics card offers).
const SAMPLES: i32 = 4;
/// Width of a stripe on a two-colour wire, of the wire's width.
const STRIPE: f32 = 0.45;

/// Camera of the 3D view: the eye, its axes and the focal length (points).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    pub eye: V3,
    pub right: V3,
    pub up: V3,
    pub fwd: V3,
    pub f: f32,
}

impl Camera {
    /// A point on the screen in a view centred on `center`, and its depth; `None` for a
    /// point behind the eye or too close to it.
    pub fn project(&self, center: Pos2, q: V3) -> Option<(Pos2, f32)> {
        let v = sub(q, self.eye);
        let z = dot(v, self.fwd);
        if z < NEAR {
            return None;
        }
        Some((center + egui::vec2(dot(v, self.right) / z * self.f, -dot(v, self.up) / z * self.f), z))
    }

    /// The point at depth `z` seen at `at` points from the centre of the view (the
    /// reverse of [`Camera::project`]).
    pub fn unproject(&self, at: Vec2, z: f32) -> V3 {
        let k = z / self.f;
        std::array::from_fn(|i| self.eye[i] + self.fwd[i] * z + self.right[i] * at.x * k - self.up[i] * at.y * k)
    }

    /// Direction of the ray through `at` points from the centre of the view, a step of
    /// one in depth.
    pub fn ray(&self, at: Vec2) -> V3 {
        std::array::from_fn(|i| self.fwd[i] + (self.right[i] * at.x - self.up[i] * at.y) / self.f)
    }

    /// What a view of `size` points sees from the nearest depth on, widened by `pad` points
    /// on every side.
    pub fn frustum(&self, size: Vec2, pad: f32) -> Frustum {
        self.frustum_at(Vec2::ZERO, size / 2.0 + Vec2::splat(pad))
    }

    /// What is seen within `half` points (each way) of `at` points from the centre of the
    /// view, from the nearest depth on.
    pub fn frustum_at(&self, at: Vec2, half: Vec2) -> Frustum {
        let (cx, cy, hx, hy) = (at.x / self.f, at.y / self.f, half.x / self.f, half.y / self.f);
        let plane = |n: V3| (n, -dot(n, self.eye));
        let side = |d: V3, s: f32, h: f32| plane(std::array::from_fn(|i| d[i] * s + self.fwd[i] * h));
        let (n, d) = plane(self.fwd);
        // The screen's y runs down, `up` up.
        Frustum(vec![side(self.right, 1.0, hx - cx), side(self.right, -1.0, hx + cx), side(self.up, 1.0, hy + cy), side(self.up, -1.0, hy - cy), (n, d - NEAR)])
    }

    /// Matrix (column major) to the clip space of a view of `size` points that shows the
    /// depths `near` .. `far`; it projects as [`Camera::project`].
    pub fn matrix(&self, size: Vec2, near: f32, far: f32) -> [f32; 16] {
        let (fx, fy) = (2.0 * self.f / size.x.max(1.0), 2.0 * self.f / size.y.max(1.0));
        let (a, b) = ((far + near) / (far - near), -2.0 * far * near / (far - near));
        let row = |s: f32, d: V3, o: f32| [s * d[0], s * d[1], s * d[2], o - s * dot(d, self.eye)];
        let rows = [row(fx, self.right, 0.0), row(fy, self.up, 0.0), row(a, self.fwd, b), row(1.0, self.fwd, 0.0)];
        std::array::from_fn(|i| rows[i % 4][i / 4])
    }
}

/// Depths to draw for a scene within `bounds` seen from `eye`: from the box (or the
/// nearest depth) to its farthest corner.
fn depth_range((lo, hi): (V3, V3), eye: V3) -> (f32, f32) {
    let corner = |c: usize| [0, 1, 2].map(|k| if c >> k & 1 == 0 { lo[k] } else { hi[k] });
    let far = (0..8).map(|c| dot(sub(corner(c), eye), sub(corner(c), eye)).sqrt()).fold(0.0, f32::max) * 1.01 + 1.0;
    let gap = [0, 1, 2].map(|k| (lo[k] - eye[k]).max(eye[k] - hi[k]).max(0.0));
    let near = (dot(gap, gap).sqrt() * 0.9).max(NEAR);
    (near, far.max(near + 1.0))
}

/// How the faces of a wall or door are drawn from where the eye is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Hidden,
    Opaque,
    Translucent,
}

fn look(side: &SceneSide, eye: V3, hide_front: bool, opacity: f32) -> Look {
    if side.glass {
        return Look::Translucent;
    }
    match side.layer(eye, hide_front) {
        None => Look::Hidden,
        Some(OUTER_WALLS) if opacity <= 0.0 => Look::Hidden,
        Some(OUTER_WALLS) if opacity < 1.0 => Look::Translucent,
        Some(_) => Look::Opaque,
    }
}

/// Vertices from `first` on, `count` of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span {
    first: i32,
    count: i32,
}

/// Where the parts of a scene are in the vertex buffers.
#[derive(Debug, Default, PartialEq)]
struct Spans {
    /// Faces of everything that is neither a duct nor a wall: as they are, and those
    /// lying on another face.
    base: Span,
    decal: Span,
    ducts: Span,
    /// Faces of each wall or door ([`Scene3d::sides`]).
    sides: Vec<Span>,
    /// Lines among the equipment, the stripes of two-colour ones, lines on top.
    wires: Span,
    stripes: Span,
    top: Span,
    /// Faces of each object of `base`, `decal` and `ducts`: grouped by object, after the
    /// faces of no object (tubes, rails, ...), so that the objects in view are a few runs.
    objects: [Vec<(usize, Span)>; 3],
    /// The vertices of each mesh drawn as instances, and the mesh and object of each
    /// instance in the order of their data ([`Geometry::instances`]).
    meshes: Vec<Span>,
    instances: Vec<(usize, Option<usize>)>,
}

/// Runs closer than this many vertices are drawn as one: a few extra vertices cost less
/// than a draw call.
const RUN_GAP: i32 = 2048;
/// More runs than this, or more than this share (percent) of the vertices in them, and the
/// whole part is drawn with one call, as before.
const MAX_RUNS: usize = 64;
const MAX_SHARE: i32 = 70;

/// The runs of vertices to draw of a part (`whole`, its objects `grouped`): what belongs
/// to no object and the objects `seen`, runs less than [`RUN_GAP`] apart merged into one;
/// the whole part when that takes too many calls or hardly saves anything.
fn runs(whole: Span, grouped: &[(usize, Span)], seen: &[bool]) -> Vec<Span> {
    let loose = grouped.first().map_or(whole.count, |(_, s)| s.first - whole.first);
    let mut out = vec![Span { first: whole.first, count: loose }];
    for &(o, span) in grouped {
        if !seen.get(o).copied().unwrap_or(true) {
            continue;
        }
        match out.last_mut() {
            Some(last) if span.first - (last.first + last.count) < RUN_GAP => last.count = span.first + span.count - last.first,
            _ => out.push(span),
        }
    }
    out.retain(|s| s.count > 0);
    let drawn: i64 = out.iter().map(|s| s.count as i64).sum();
    if out.len() > MAX_RUNS || drawn * 100 > whole.count as i64 * MAX_SHARE as i64 {
        out = vec![whole];
        out.retain(|s| s.count > 0);
    }
    out
}

/// Bytes per vertex of a face: position (f32 × 3), normal (i8 × 3 and one spare), colour
/// with how bright it is lit in place of its alpha (u8 × 4) and its tint (f32, -1 for none).
const FACE_STRIDE: i32 = 24;
/// Tints in a row of the texture of their colours.
const TINT_ROW: usize = 1024;
/// Bytes per vertex of a mesh drawn as instances: position (f32 × 3), normal (i8 × 3 and
/// one spare), its own colour (u8 × 3, and 255 where it has one).
const MESH_STRIDE: i32 = 20;
/// Bytes per instance: its map in rows (f32 × 12), its colour (u8 × 3, and 255 when it
/// is for all triangles) and its tint (f32, -1 for none).
const INSTANCE_STRIDE: usize = 56;
/// Bytes per vertex of a line: both ends (f32 × 3 each), colour (u8 × 4) and the
/// parameters (f32 × 4: end, side, least width, diameter).
const LINE_STRIDE: i32 = 44;

/// Vertex data of a scene for the graphics card: the faces drawn on their own, the lines,
/// the meshes drawn as instances and the instances (in the order of their meshes).
struct Geometry {
    faces: Vec<u8>,
    lines: Vec<u8>,
    meshes: Vec<u8>,
    instances: Vec<u8>,
    spans: Spans,
}

fn put(v: &mut Vec<u8>, xs: &[f32]) {
    for x in xs {
        v.extend_from_slice(&x.to_ne_bytes());
    }
}

/// The faces of `scene` the graphics card draws on their own, in buckets: base, decal,
/// ducts, then one per side ([`Scene3d::sides`]); the models drawn as instances (with
/// `instanced`) are left out. Faces of no object come first in each of the first three,
/// then each object's; the tubes go after the faces of no object of the base
/// ([`tubes_at`]).
fn face_buckets(scene: &Scene3d, instanced: bool) -> Vec<Vec<&SceneFace>> {
    let mut as_instance = vec![false; scene.tints.len()];
    if instanced {
        scene.instances.instances.iter().for_each(|i| as_instance[i.tint as usize] = true);
    }
    let mut buckets: Vec<Vec<&SceneFace>> = vec![Vec::new(); 3 + scene.sides.len()];
    for face in scene.faces.iter().filter(|f| !as_instance.get(f.tint as usize).copied().unwrap_or(false)) {
        let bucket = match face.side() {
            Some(s) => 3 + s,
            None if face.obj().is_some_and(|o| scene.ducts[o]) => 2,
            None if face.decal => 1,
            None => 0,
        };
        buckets[bucket].push(face);
    }
    for b in buckets.iter_mut().take(3) {
        // Faces of no object first, then each object's (stable: the order within stays).
        b.sort_by_key(|f| f.obj());
    }
    buckets
}

/// Where the tubes go among the faces of the base: after those of no object.
fn tubes_at(base: &[&SceneFace]) -> usize {
    base.partition_point(|f| f.obj().is_none())
}

/// Corners drawn of a face of `n` corners: two triangles for a quadrilateral.
fn corners(n: u8) -> usize {
    if n == 4 {
        6
    } else {
        3
    }
}

/// The bytes of the faces, lines, meshes and instances [`geometry`] makes of `buckets` of
/// `scene`: each buffer is made at its size at once (a large layout has hundreds of
/// megabytes of them, which growing by doubling would take twice).
fn sizes(scene: &Scene3d, buckets: &[Vec<&SceneFace>], instanced: bool) -> [usize; 4] {
    let tubes = scene.round_tubes.iter().map(|t| 3 * t.count).sum::<usize>() + scene.tubes.iter().map(|f| corners(f.n)).sum::<usize>();
    let faces = buckets.iter().flatten().map(|f| corners(f.n)).sum::<usize>() + tubes;
    let flat = scene.wires.iter().filter(|w| !w.line.tube);
    let lines = 6 * (flat.clone().count() + flat.filter(|w| w.line.stripe.is_some()).count() + scene.lines.len());
    let (meshes, instances) = match instanced {
        true => (scene.instances.meshes.iter().map(|m| 3 * m.tris.len()).sum(), scene.instances.instances.len()),
        false => (0, 0),
    };
    [faces * FACE_STRIDE as usize, lines * LINE_STRIDE as usize, meshes * MESH_STRIDE as usize, instances * INSTANCE_STRIDE]
}

/// The vertices of `scene`; with `instanced`, the models of [`Scene3d::instances`] as
/// instances of their meshes instead of faces.
fn geometry(scene: &Scene3d, instanced: bool) -> Geometry {
    let inst = &scene.instances;
    let buckets = face_buckets(scene, instanced);
    let [faces_size, lines_size, meshes_size, instances_size] = sizes(scene, &buckets, instanced);
    let mut faces = Vec::with_capacity(faces_size);
    let put_face = |faces: &mut Vec<u8>, pts: &[V3; 4], n: u8, normal: [i8; 3], color: [u8; 4], tint: f32| {
        let corners: &[usize] = if n == 4 { &[0, 1, 2, 0, 2, 3] } else { &[0, 1, 2] };
        for &i in corners {
            put(faces, &pts[i]);
            faces.extend_from_slice(&[normal[0] as u8, normal[1] as u8, normal[2] as u8, 0, color[0], color[1], color[2], color[3]]);
            put(faces, &[tint]);
        }
    };
    // The round tubes made here, then the other faces of the tubes.
    let put_tubes = |faces: &mut Vec<u8>| {
        for (t, tint) in scene.tube_faces() {
            put_face(faces, &t.pts, t.n, t.normal, t.color, if tint == NO_TINT { -1.0 } else { tint as f32 });
        }
    };
    let mut spans: Vec<Span> = Vec::new();
    let mut objects: [Vec<(usize, Span)>; 3] = Default::default();
    for (n, b) in buckets.iter().enumerate() {
        let first = faces.len() as i32 / FACE_STRIDE;
        // The round tubes of the wires, cables and tubes with the faces of no object.
        let tubes = if n == 0 { tubes_at(b) } else { usize::MAX };
        for (k, face) in b.iter().enumerate() {
            if k == tubes {
                put_tubes(&mut faces);
            }
            let at = faces.len() as i32 / FACE_STRIDE;
            let [r, g, b, _] = face.color.to_array();
            let lit = (shade(face.normal) * 255.0).round() as u8;
            let tint = if face.tint == NO_TINT { -1.0 } else { face.tint as f32 };
            put_face(&mut faces, &face.pts, face.n, packed_normal(face.normal), [r, g, b, lit], tint);
            let count = corners(face.n) as i32;
            if let (true, Some(o)) = (n < 3, face.obj()) {
                match objects[n].last_mut() {
                    Some((last, span)) if *last == o => span.count += count,
                    _ => objects[n].push((o, Span { first: at, count })),
                }
            }
        }
        if n == 0 && tubes == b.len() {
            put_tubes(&mut faces);
        }
        spans.push(Span { first, count: faces.len() as i32 / FACE_STRIDE - first });
    }
    let (lines, [wires, stripes, top]) = lines(scene, &Highlight::default(), lines_size);
    // The meshes, and the instances mesh by mesh.
    let (mut meshes, mut mesh_spans, mut instances, mut order) = (Vec::with_capacity(meshes_size), Vec::new(), Vec::with_capacity(instances_size), Vec::new());
    if instanced {
        for m in &inst.meshes {
            let first = meshes.len() as i32 / MESH_STRIDE;
            for (t, own) in m.tris.iter().zip(&m.colors) {
                let normal = tri_normal(t).map(|c| (c * 127.0).round() as i8 as u8);
                let [r, g, b] = own.unwrap_or_default();
                for q in t {
                    put(&mut meshes, q);
                    meshes.extend_from_slice(&[normal[0], normal[1], normal[2], 0, r, g, b, if own.is_some() { 255 } else { 0 }]);
                }
            }
            mesh_spans.push(Span { first, count: meshes.len() as i32 / MESH_STRIDE - first });
        }
        let mut sorted: Vec<&super::instancing::Instance> = inst.instances.iter().collect();
        sorted.sort_by_key(|i| i.mesh);
        for i in sorted {
            i.map.iter().for_each(|row| put(&mut instances, row));
            let [r, g, b, _] = i.base.to_array();
            instances.extend_from_slice(&[r, g, b, if i.all { 255 } else { 0 }]);
            put(&mut instances, &[if i.tint == NO_TINT { -1.0 } else { i.tint as f32 }]);
            order.push((i.mesh, i.obj));
        }
    }
    let spans = Spans { base: spans[0], decal: spans[1], ducts: spans[2], sides: spans[3..].to_vec(), wires, stripes, top, objects, meshes: mesh_spans, instances: order };
    Geometry { faces, lines, meshes, instances, spans }
}

/// The instances to draw of those `spans` has (their indices) and, mesh by mesh, where
/// they are among them: `(mesh, first, count)`. Those of objects out of view (`seen`) are
/// left out.
fn visible_instances(spans: &Spans, seen: &[bool]) -> (Vec<u32>, Vec<(usize, i32, i32)>) {
    let (mut drawn, mut groups): (Vec<u32>, Vec<(usize, i32, i32)>) = (Vec::new(), Vec::new());
    for (i, &(mesh, obj)) in spans.instances.iter().enumerate() {
        if obj.is_some_and(|o| !seen.get(o).copied().unwrap_or(true)) {
            continue;
        }
        match groups.last_mut() {
            Some((m, _, count)) if *m == mesh => *count += 1,
            _ => groups.push((mesh, drawn.len() as i32, 1)),
        }
        drawn.push(i as u32);
    }
    (drawn, groups)
}

/// The bytes of the vertices of `scene` on the graphics card: faces, lines, the shared meshes and
/// the instances of them; `instanced` selects the layout with instances, else all are faces.
pub(super) fn vertex_bytes(scene: &Scene3d, instanced: bool) -> usize {
    sizes(scene, &face_buckets(scene, instanced), instanced).iter().sum()
}

/// The vertices of the lines of `scene` as `h` highlights them ([`Scene3d::look`]), with
/// room for `size` bytes, and where those among the equipment, their stripes and those on
/// top are. A new highlight only sends them again (only those not drawn as tubes are
/// among them).
fn lines(scene: &Scene3d, h: &Highlight, size: usize) -> (Vec<u8>, [Span; 3]) {
    let mut lines = Vec::with_capacity(size);
    let add = |lines: &mut Vec<u8>, l: &SceneLine, color: Color32, least: f32| {
        // Two triangles across the segment: (end, side) of each corner.
        for (t, side) in [(0.0, -1.0), (0.0, 1.0), (1.0, 1.0), (0.0, -1.0), (1.0, 1.0), (1.0, -1.0)] {
            put(lines, &l.a);
            put(lines, &l.b);
            lines.extend_from_slice(&color.to_array());
            put(lines, &[t, side, least, l.diameter]);
        }
    };
    let span = |lines: &mut Vec<u8>, fill: &mut dyn FnMut(&mut Vec<u8>)| {
        let first = lines.len() as i32 / LINE_STRIDE;
        fill(lines);
        Span { first, count: lines.len() as i32 / LINE_STRIDE - first }
    };
    // Lines drawn as tubes are left out; a selected one stays on top as a thin line.
    let flat = || scene.wires.iter().filter(|w| !w.line.tube).filter_map(|w| Some((&w.line, scene.look(&w.line, h)?)));
    let wires = span(&mut lines, &mut |v: &mut Vec<u8>| flat().for_each(|(l, (color, _, least))| add(v, l, color, least)));
    let stripes = span(&mut lines, &mut |v: &mut Vec<u8>| flat().for_each(|(l, (_, stripe, least))| stripe.into_iter().for_each(|s| add(v, l, s, least))));
    let top = span(&mut lines, &mut |v: &mut Vec<u8>| {
        for l in scene.lines.iter().chain(&scene.top_lines(h)) {
            let thin = SceneLine { diameter: 0.0, least: l.least.min(2.0), ..l.clone() };
            add(v, if l.tube { &thin } else { l }, l.color, if l.tube { thin.least } else { l.least });
        }
    });
    (lines, [wires, stripes, top])
}

/// The texture of the colours of `tints` for the `count` tints of a scene: `TINT_ROW` a
/// row, opaque for a colour, transparent for none. Its size and its pixels.
fn tint_texels(tints: &[Option<Color32>], count: usize) -> ((i32, i32), Vec<u8>) {
    let count = count.max(1);
    let size = (count.min(TINT_ROW), count.div_ceil(TINT_ROW));
    let mut texels = vec![0u8; size.0 * size.1 * 4];
    for (i, c) in tints.iter().enumerate().take(count) {
        if let Some(c) = c {
            texels[i * 4..i * 4 + 4].copy_from_slice(&[c.r(), c.g(), c.b(), 255]);
        }
    }
    ((size.0 as i32, size.1 as i32), texels)
}

/// The colours of the highlights of the lines of the user ([`crate::env`]).
fn highlight_colors() -> [Color32; 2] {
    [super::wire_highlight(), crate::env::selection(Color32::from_rgb(255, 150, 40))]
}

/// The renderer shared with the paint callbacks; `failed` once it could not draw.
#[derive(Default)]
struct Shared {
    renderer: Option<Renderer>,
    failed: bool,
}

/// The graphics card renderer of a 3D view.
#[derive(Clone, Default)]
pub(super) struct Gpu {
    shared: Arc<Mutex<Shared>>,
}

impl Gpu {
    /// The graphics card cannot draw the view (no OpenGL 3 / WebGL 2, or an error).
    pub fn failed(&self) -> bool {
        self.shared.lock().map(|s| s.failed).unwrap_or(true)
    }

    /// A shape that draws `scene` into `rect`.
    pub fn shape(&self, ctx: &egui::Context, rect: Rect, scene: Arc<Scene3d>, frame: Frame) -> egui::Shape {
        let shared = self.shared.clone();
        let ctx = ctx.clone();
        let callback = egui_glow::CallbackFn::new(move |info, painter| {
            let Ok(mut s) = shared.lock() else { return };
            if s.failed {
                return;
            }
            if s.renderer.is_none() {
                match Renderer::new(painter.gl()) {
                    Ok(r) => s.renderer = Some(r),
                    Err(e) => {
                        log::warn!("3D view on the processor: {e}");
                        s.failed = true;
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            let painted = s.renderer.as_mut().map(|r| r.paint(painter.gl(), &info, painter.intermediate_fbo(), &scene, &frame));
            if let Some(Err(e)) = painted {
                log::warn!("3D view on the processor: {e}");
                s.failed = true;
                ctx.request_repaint();
            }
        });
        egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(callback) })
    }
}

/// How a frame shows the scene: the camera, the opacity of the walls seen from the
/// outside, whether the walls in front are left out, the background, the colours of the
/// tints of the scene ([`super::PanelUi::tints_3d`]) and what is highlighted of its lines.
pub(super) struct Frame {
    pub camera: Camera,
    pub opacity: f32,
    pub hide_front: bool,
    pub background: Color32,
    pub tints: Vec<Option<Color32>>,
    pub highlight: Highlight,
}

/// Framebuffer of the view: multisampled colour, depth and stencil, and the texture it
/// is resolved into.
struct Target {
    size: (i32, i32),
    fbo: glow::Framebuffer,
    color: glow::Renderbuffer,
    depth: glow::Renderbuffer,
    resolved: glow::Framebuffer,
    texture: glow::Texture,
}

/// A shader program and the names of its uniforms (their locations are looked up when
/// used: in the browser they cannot be kept across threads).
struct Program {
    program: glow::Program,
    uniforms: &'static [&'static str],
}

impl Program {
    /// Compiles and links; `attributes` get the locations 0, 1, …
    fn new(gl: &glow::Context, prefix: &str, vertex: &str, fragment: &str, attributes: &[&str], uniforms: &'static [&'static str]) -> Result<Program, String> {
        unsafe {
            let program = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("{prefix}{src}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            for (i, name) in attributes.iter().enumerate() {
                gl.bind_attrib_location(program, i as u32, name);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            Ok(Program { program, uniforms })
        }
    }

    fn uniform(&self, gl: &glow::Context, i: usize) -> Option<glow::UniformLocation> {
        // SAFETY: a plain OpenGL call on the context egui paints with.
        unsafe { gl.get_uniform_location(self.program, self.uniforms[i]) }
    }
}

/// A face of a tint with a colour (see [`tint_texels`]) is drawn in it, lit as its own.
const FACE_VERTEX: &str = "
uniform mat4 u_matrix;
uniform vec3 u_eye;
uniform sampler2D u_tints;
in vec3 a_pos;
in vec3 a_normal;
in vec4 a_color;
in float a_tint;
out vec4 v_color;
out float v_facing;
void main() {
    gl_Position = u_matrix * vec4(a_pos, 1.0);
    v_color = a_color;
    if (a_tint >= 0.0) {
        int t = int(a_tint);
        vec4 tint = texelFetch(u_tints, ivec2(t % 1024, t / 1024), 0);
        if (tint.a > 0.0) {
            v_color = vec4(tint.rgb * a_color.a, 1.0);
        }
    }
    v_facing = dot(a_normal, u_eye - a_pos);
}
";

/// A triangle of a mesh drawn as an instance: mapped and lit as the face of the processor
/// ([`super::instancing::apply`], [`super::instancing::normal`], [`shade`]).
const INSTANCE_VERTEX: &str = "
uniform mat4 u_matrix;
uniform vec3 u_eye;
uniform sampler2D u_tints;
uniform vec3 u_light;
in vec3 a_pos;
in vec3 a_normal;
in vec4 a_color;
in vec4 i_row0;
in vec4 i_row1;
in vec4 i_row2;
in vec4 i_base;
in float i_tint;
out vec4 v_color;
out float v_facing;
void main() {
    vec4 q = vec4(a_pos, 1.0);
    vec3 p = vec3(dot(i_row0, q), dot(i_row1, q), dot(i_row2, q));
    vec3 c0 = vec3(i_row0.x, i_row1.x, i_row2.x);
    vec3 c1 = vec3(i_row0.y, i_row1.y, i_row2.y);
    vec3 c2 = vec3(i_row0.z, i_row1.z, i_row2.z);
    vec3 n = normalize(cross(c1, c2) * a_normal.x + cross(c2, c0) * a_normal.y + cross(c0, c1) * a_normal.z);
    vec3 base = (i_base.a > 0.5 || a_color.a < 0.5) ? i_base.rgb : a_color.rgb;
    if (i_tint >= 0.0) {
        int t = int(i_tint);
        vec4 tint = texelFetch(u_tints, ivec2(t % 1024, t / 1024), 0);
        if (tint.a > 0.0) {
            base = tint.rgb;
        }
    }
    gl_Position = u_matrix * vec4(p, 1.0);
    v_color = vec4(base * (0.55 + 0.45 * max(dot(n, u_light), 0.0)), 1.0);
    v_facing = dot(n, u_eye - p);
}
";

const FACE_FRAGMENT: &str = "
uniform float u_alpha;
in vec4 v_color;
in float v_facing;
out vec4 o_color;
void main() {
    if (v_facing <= 0.0) {
        discard;
    }
    o_color = vec4(v_color.rgb, 1.0) * u_alpha;
}
";

/// A line is a band across the segment, as wide on the screen as the painted one.
const LINE_VERTEX: &str = "
uniform mat4 u_matrix;
uniform vec2 u_view;
uniform float u_f;
uniform float u_ppp;
uniform float u_scale;
uniform float u_bias;
uniform float u_near;
in vec3 a_a;
in vec3 a_b;
in vec4 a_color;
in vec4 a_params;
out vec4 v_color;
void main() {
    vec4 ca = u_matrix * vec4(a_a, 1.0);
    vec4 cb = u_matrix * vec4(a_b, 1.0);
    v_color = a_color;
    if (min(ca.w, cb.w) < u_near) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    vec2 d = (cb.xy / cb.w - ca.xy / ca.w) * u_view;
    float len = length(d);
    vec2 n = len > 1e-4 ? vec2(-d.y, d.x) / len : vec2(0.0, 1.0);
    float z = 0.5 * (ca.w + cb.w);
    float w = a_params.w > 0.0 ? clamp(a_params.w * u_f / z, a_params.z, 24.0) : a_params.z;
    vec4 c = a_params.x < 0.5 ? ca : cb;
    c.xy += n * (a_params.y * 0.5 * w * u_scale * u_ppp) * 2.0 / u_view * c.w;
    c.z -= u_bias * c.w;
    gl_Position = c;
}
";

const LINE_FRAGMENT: &str = "
in vec4 v_color;
out vec4 o_color;
void main() {
    o_color = v_color;
}
";

/// The resolved view, a rectangle over the whole viewport.
const COPY_VERTEX: &str = "
out vec2 v_uv;
void main() {
    vec2 p = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

const COPY_FRAGMENT: &str = "
uniform sampler2D u_texture;
in vec2 v_uv;
out vec4 o_color;
void main() {
    o_color = vec4(texture(u_texture, v_uv).rgb, 1.0);
}
";

// Uniforms of the programs, by their index.
const F_MATRIX: usize = 0;
const F_EYE: usize = 1;
const F_ALPHA: usize = 2;
const F_TINTS: usize = 3;
const F_LIGHT: usize = 4;
const L_MATRIX: usize = 0;
const L_VIEW: usize = 1;
const L_F: usize = 2;
const L_PPP: usize = 3;
const L_SCALE: usize = 4;
const L_BIAS: usize = 5;
const L_NEAR: usize = 6;

/// What a frame needs from the scene and the camera before it draws: the matrix, how the
/// walls look, the translucent ones far to near, and the runs of faces to draw of the
/// base, decals and ducts (only the objects in view).
struct Plan {
    matrix: [f32; 16],
    looks: Vec<Look>,
    translucent: Vec<usize>,
    runs: [Vec<Span>; 3],
    /// The instances in view and their groups ([`visible_instances`]).
    instances: (Vec<u32>, Vec<(usize, i32, i32)>),
}

/// The processor's share of a frame, without the graphics card.
fn plan(scene: &Scene3d, spans: &Spans, frame: &Frame, viewport: Rect) -> Plan {
    let cam = &frame.camera;
    let (near, far) = depth_range(scene.bounds, cam.eye);
    let matrix = cam.matrix(viewport.size(), near, far);
    // Walls and doors drawn opaque, and the translucent ones far to near.
    let looks: Vec<Look> = scene.sides.iter().map(|s| look(s, cam.eye, frame.hide_front, frame.opacity)).collect();
    let mut translucent: Vec<usize> = (0..looks.len()).filter(|&i| looks[i] == Look::Translucent).collect();
    let distance = |i: usize| dot(sub(scene.sides[i].at, cam.eye), sub(scene.sides[i].at, cam.eye));
    translucent.sort_by(|&a, &b| distance(b).total_cmp(&distance(a)));
    // The boxes of the tree reach the faces of their objects, so nothing in view is left out.
    let seen = super::view3d::visible_objects(scene, cam, viewport);
    let part = |whole: Span, i: usize| runs(whole, &spans.objects[i], &seen);
    Plan { matrix, looks, translucent, runs: [part(spans.base, 0), part(spans.decal, 1), part(spans.ducts, 2)], instances: visible_instances(spans, &seen) }
}

struct Renderer {
    faces: Program,
    lines: Program,
    copy: Program,
    face_vao: glow::VertexArray,
    face_vbo: glow::Buffer,
    line_vao: glow::VertexArray,
    line_vbo: glow::Buffer,
    copy_vao: glow::VertexArray,
    /// The meshes drawn as instances (when the graphics card can: OpenGL 3.3, WebGL 2), the
    /// data of all instances and those in the buffer (their indices).
    meshes: Option<Program>,
    mesh_vao: glow::VertexArray,
    mesh_vbo: glow::Buffer,
    instance_vbo: glow::Buffer,
    instances: Vec<u8>,
    sent: Vec<u32>,
    /// The colours of the tints ([`tint_texels`]) and the scene and colours they are of.
    tint_texture: glow::Texture,
    tinted: Option<(u64, Vec<Option<Color32>>)>,
    /// The scene and what was highlighted (in which colours) when its lines were sent.
    lined: Option<(u64, Highlight, [Color32; 2])>,
    /// Scene uploaded and where its parts are.
    uploaded: u64,
    spans: Spans,
    target: Option<Target>,
    samples: i32,
}

impl Renderer {
    fn new(gl: &glow::Context) -> Result<Renderer, String> {
        let version = egui_glow::ShaderVersion::get(gl);
        if !version.is_new_shader_interface() {
            return Err(format!("needs OpenGL 3 or WebGL 2, has {version:?}"));
        }
        let prefix = format!("{}{}", version.version_declaration(), if version.is_embedded() { "precision highp float;\n" } else { "" });
        // SAFETY: plain OpenGL calls on the context egui paints with, on its thread.
        unsafe {
            let faces = Program::new(gl, &prefix, FACE_VERTEX, FACE_FRAGMENT, &["a_pos", "a_normal", "a_color", "a_tint"], &["u_matrix", "u_eye", "u_alpha", "u_tints"])?;
            let lines = Program::new(gl, &prefix, LINE_VERTEX, LINE_FRAGMENT, &["a_a", "a_b", "a_color", "a_params"], &["u_matrix", "u_view", "u_f", "u_ppp", "u_scale", "u_bias", "u_near"])?;
            let copy = Program::new(gl, &prefix, COPY_VERTEX, COPY_FRAGMENT, &[], &["u_texture"])?;
            // (attribute, components, type, offset) of each layout.
            let layout = |vao: glow::VertexArray, vbo: glow::Buffer, stride: i32, attributes: &[(i32, u32, i32)]| {
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                for (i, &(size, ty, offset)) in attributes.iter().enumerate() {
                    gl.enable_vertex_attrib_array(i as u32);
                    gl.vertex_attrib_pointer_f32(i as u32, size, ty, ty != glow::FLOAT, stride, offset);
                }
                gl.bind_vertex_array(None);
            };
            let (face_vao, face_vbo) = (gl.create_vertex_array()?, gl.create_buffer()?);
            layout(face_vao, face_vbo, FACE_STRIDE, &[(3, glow::FLOAT, 0), (3, glow::BYTE, 12), (4, glow::UNSIGNED_BYTE, 16), (1, glow::FLOAT, 20)]);
            let (line_vao, line_vbo) = (gl.create_vertex_array()?, gl.create_buffer()?);
            layout(line_vao, line_vbo, LINE_STRIDE, &[(3, glow::FLOAT, 0), (3, glow::FLOAT, 12), (4, glow::UNSIGNED_BYTE, 24), (4, glow::FLOAT, 28)]);
            let copy_vao = gl.create_vertex_array()?;
            // Instances need OpenGL 3.3 or OpenGL ES 3 (WebGL 2).
            let v = gl.version();
            let meshes = if v.is_embedded || (v.major, v.minor) >= (3, 3) {
                // A driver that rejects the program draws the faces instead.
                Program::new(gl, &prefix, INSTANCE_VERTEX, FACE_FRAGMENT, &["a_pos", "a_normal", "a_color", "i_row0", "i_row1", "i_row2", "i_base", "i_tint"], &["u_matrix", "u_eye", "u_alpha", "u_tints", "u_light"]).ok()
            } else {
                None
            };
            let (mesh_vao, mesh_vbo, instance_vbo) = (gl.create_vertex_array()?, gl.create_buffer()?, gl.create_buffer()?);
            layout(mesh_vao, mesh_vbo, MESH_STRIDE, &[(3, glow::FLOAT, 0), (3, glow::BYTE, 12), (4, glow::UNSIGNED_BYTE, 16)]);
            if meshes.is_some() {
                gl.bind_vertex_array(Some(mesh_vao));
                for i in 3..8 {
                    gl.enable_vertex_attrib_array(i);
                    gl.vertex_attrib_divisor(i, 1);
                }
                gl.bind_vertex_array(None);
            }
            let tint_texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tint_texture));
            for (name, value) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            let samples = gl.get_parameter_i32(glow::MAX_SAMPLES).clamp(0, SAMPLES);
            Ok(Renderer { faces, lines, copy, face_vao, face_vbo, line_vao, line_vbo, copy_vao, meshes, mesh_vao, mesh_vbo, instance_vbo, instances: Vec::new(), sent: Vec::new(), tint_texture, tinted: None, lined: None, uploaded: 0, spans: Spans::default(), target: None, samples })
        }
    }

    /// The framebuffer for a view of `size` pixels.
    fn target(&mut self, gl: &glow::Context, size: (i32, i32)) -> Result<&Target, String> {
        unsafe {
            if self.target.as_ref().is_some_and(|t| t.size != size) {
                if let Some(t) = self.target.take() {
                    gl.delete_framebuffer(t.fbo);
                    gl.delete_framebuffer(t.resolved);
                    gl.delete_renderbuffer(t.color);
                    gl.delete_renderbuffer(t.depth);
                    gl.delete_texture(t.texture);
                }
            }
            if self.target.is_none() {
                let (w, h) = size;
                let fbo = gl.create_framebuffer()?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                let buffer = |format: u32, attachment: u32| -> Result<glow::Renderbuffer, String> {
                    let rb = gl.create_renderbuffer()?;
                    gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
                    gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, self.samples, format, w, h);
                    gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, attachment, glow::RENDERBUFFER, Some(rb));
                    Ok(rb)
                };
                let color = buffer(glow::RGBA8, glow::COLOR_ATTACHMENT0)?;
                let depth = buffer(glow::DEPTH24_STENCIL8, glow::DEPTH_STENCIL_ATTACHMENT)?;
                gl.bind_renderbuffer(glow::RENDERBUFFER, None);
                let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
                let texture = gl.create_texture()?;
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                for (name, value) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
                }
                let resolved = gl.create_framebuffer()?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(resolved));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
                let complete = complete && gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
                gl.bind_texture(glow::TEXTURE_2D, None);
                self.target = Some(Target { size, fbo, color, depth, resolved, texture });
                if !complete {
                    return Err("incomplete framebuffer".into());
                }
            }
            self.target.as_ref().ok_or_else(String::new)
        }
    }

    /// Sends a new scene and the colours of its tints when they changed (a new selection only
    /// sends the colours).
    fn upload(&mut self, gl: &glow::Context, scene: &Scene3d, frame: &Frame) {
        // SAFETY: plain OpenGL calls on the context egui paints with, on its thread.
        unsafe {
            if self.uploaded != scene.id {
                let g = geometry(scene, self.meshes.is_some());
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.face_vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &g.faces, glow::STATIC_DRAW);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.line_vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &g.lines, glow::STATIC_DRAW);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.mesh_vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &g.meshes, glow::STATIC_DRAW);
                gl.bind_buffer(glow::ARRAY_BUFFER, None);
                (self.uploaded, self.spans, self.instances) = (scene.id, g.spans, g.instances);
                self.sent = vec![u32::MAX];
                self.lined = Some((scene.id, Highlight::default(), highlight_colors()));
            }
            // A new highlight of the wires sends the lines again (not those drawn as tubes).
            let lined = (scene.id, frame.highlight.clone(), highlight_colors());
            if self.lined.as_ref() != Some(&lined) {
                let (data, [wires, stripes, top]) = lines(scene, &frame.highlight, 0);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.line_vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STATIC_DRAW);
                gl.bind_buffer(glow::ARRAY_BUFFER, None);
                (self.spans.wires, self.spans.stripes, self.spans.top) = (wires, stripes, top);
                self.lined = Some(lined);
            }
            // A new selection only sends the colours of the tints.
            if self.tinted.as_ref().is_none_or(|(id, tints)| *id != scene.id || *tints != frame.tints) {
                let ((w, h), texels) = tint_texels(&frame.tints, scene.tints.len());
                gl.bind_texture(glow::TEXTURE_2D, Some(self.tint_texture));
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&texels)));
                gl.bind_texture(glow::TEXTURE_2D, None);
                self.tinted = Some((scene.id, frame.tints.clone()));
            }
        }
    }

    /// Sends the instances in view (`drawn`) when they changed.
    fn send_instances(&mut self, gl: &glow::Context, drawn: Vec<u32>) {
        if drawn != self.sent {
            let data: Vec<u8> = drawn.iter().flat_map(|&i| &self.instances[i as usize * INSTANCE_STRIDE..(i as usize + 1) * INSTANCE_STRIDE]).copied().collect();
            // SAFETY: plain OpenGL calls on the context egui paints with, on its thread.
            unsafe {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instance_vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STREAM_DRAW);
                gl.bind_buffer(glow::ARRAY_BUFFER, None);
            }
            self.sent = drawn;
        }
    }

    /// Draws the groups of instances in view; `false` when instances are not drawn (the
    /// program of the faces is then still in use).
    fn draw_instances(&self, gl: &glow::Context, matrix: &[f32; 16], eye: [f32; 3], groups: &[(usize, i32, i32)]) -> bool {
        let Some(meshes) = &self.meshes else {
            return false;
        };
        // SAFETY: plain OpenGL calls on the context egui paints with, on its thread.
        unsafe {
            let l = light();
            gl.use_program(Some(meshes.program));
            gl.uniform_matrix_4_f32_slice(meshes.uniform(gl, F_MATRIX).as_ref(), false, matrix);
            gl.uniform_3_f32(meshes.uniform(gl, F_EYE).as_ref(), eye[0], eye[1], eye[2]);
            gl.uniform_1_f32(meshes.uniform(gl, F_ALPHA).as_ref(), 1.0);
            gl.uniform_1_i32(meshes.uniform(gl, F_TINTS).as_ref(), 0);
            gl.uniform_3_f32(meshes.uniform(gl, F_LIGHT).as_ref(), l[0], l[1], l[2]);
            gl.bind_vertex_array(Some(self.mesh_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.instance_vbo));
            for &(mesh, first, count) in groups {
                // WebGL 2 has no first instance: the data of the first one is pointed at.
                let at = first * INSTANCE_STRIDE as i32;
                for (k, (size, ty, offset)) in [(4, glow::FLOAT, 0), (4, glow::FLOAT, 16), (4, glow::FLOAT, 32), (4, glow::UNSIGNED_BYTE, 48), (1, glow::FLOAT, 52)].into_iter().enumerate() {
                    gl.vertex_attrib_pointer_f32(3 + k as u32, size, ty, ty != glow::FLOAT, INSTANCE_STRIDE as i32, at + offset);
                }
                let span = self.spans.meshes[mesh];
                gl.draw_arrays_instanced(glow::TRIANGLES, span.first, span.count, count);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
        true
    }

    fn paint(&mut self, gl: &glow::Context, info: &egui::PaintCallbackInfo, window: Option<glow::Framebuffer>, scene: &Scene3d, frame: &Frame) -> Result<(), String> {
        let viewport = info.viewport_in_pixels();
        let size = (viewport.width_px.max(1), viewport.height_px.max(1));
        let cam = &frame.camera;
        // The scene is uploaded first: the parts the frame is planned from are known then.
        self.upload(gl, scene, frame);
        let Plan { matrix, looks, translucent, runs: seen_runs, instances: (drawn, groups) } = plan(scene, &self.spans, frame, info.viewport);
        self.send_instances(gl, drawn);
        // SAFETY: plain OpenGL calls on the context egui paints with, on its thread; the
        // state egui needs is set again after the callback.
        unsafe {
            let target = self.target(gl, size)?;
            let (fbo, resolved, texture) = (target.fbo, target.resolved, target.texture);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.viewport(0, 0, size.0, size.1);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::CULL_FACE);
            let [r, g, b, _] = frame.background.to_array().map(|c| c as f32 / 255.0);
            gl.clear_color(r, g, b, 1.0);
            gl.depth_mask(true);
            gl.stencil_mask(0xff);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT | glow::STENCIL_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            // Colours are premultiplied, as egui's.
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            let draw = |span: Span| {
                if span.count > 0 {
                    gl.draw_arrays(glow::TRIANGLES, span.first, span.count);
                }
            };
            let draw_all = |spans: &[Span]| spans.iter().for_each(|&s| draw(s));
            let decal = |on: bool| {
                if on {
                    gl.enable(glow::POLYGON_OFFSET_FILL);
                    gl.polygon_offset(-1.0, -2.0);
                } else {
                    gl.disable(glow::POLYGON_OFFSET_FILL);
                }
            };
            let faces = &self.faces;
            let tint_texture = self.tint_texture;
            let use_faces = |alpha: f32| {
                gl.use_program(Some(faces.program));
                gl.uniform_matrix_4_f32_slice(faces.uniform(gl, F_MATRIX).as_ref(), false, &matrix);
                gl.uniform_3_f32(faces.uniform(gl, F_EYE).as_ref(), cam.eye[0], cam.eye[1], cam.eye[2]);
                gl.uniform_1_f32(faces.uniform(gl, F_ALPHA).as_ref(), alpha);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(tint_texture));
                gl.uniform_1_i32(faces.uniform(gl, F_TINTS).as_ref(), 0);
                gl.bind_vertex_array(Some(self.face_vao));
            };
            let lines = &self.lines;
            let use_lines = |scale: f32, bias: f32| {
                gl.use_program(Some(lines.program));
                gl.uniform_matrix_4_f32_slice(lines.uniform(gl, L_MATRIX).as_ref(), false, &matrix);
                gl.uniform_2_f32(lines.uniform(gl, L_VIEW).as_ref(), size.0 as f32, size.1 as f32);
                gl.uniform_1_f32(lines.uniform(gl, L_F).as_ref(), cam.f);
                gl.uniform_1_f32(lines.uniform(gl, L_PPP).as_ref(), info.pixels_per_point);
                gl.uniform_1_f32(lines.uniform(gl, L_SCALE).as_ref(), scale);
                gl.uniform_1_f32(lines.uniform(gl, L_BIAS).as_ref(), bias);
                gl.uniform_1_f32(lines.uniform(gl, L_NEAR).as_ref(), NEAR);
                gl.bind_vertex_array(Some(self.line_vao));
            };
            let spans = &self.spans;
            // Everything solid but the ducts.
            use_faces(1.0);
            draw_all(&seen_runs[0]);
            if !groups.is_empty() && self.draw_instances(gl, &matrix, cam.eye, &groups) {
                use_faces(1.0);
            }
            decal(true);
            draw_all(&seen_runs[1]);
            decal(false);
            for (i, span) in spans.sides.iter().enumerate().filter(|(i, _)| looks[*i] == Look::Opaque) {
                decal(scene.sides[i].decal);
                draw(*span);
            }
            decal(false);
            // The wires, marking where they are seen; then the ducts everywhere else.
            gl.enable(glow::STENCIL_TEST);
            gl.stencil_func(glow::ALWAYS, 1, 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::REPLACE);
            use_lines(1.0, 0.0);
            draw(spans.wires);
            use_lines(STRIPE, 2e-6);
            draw(spans.stripes);
            gl.stencil_func(glow::NOTEQUAL, 1, 0xff);
            gl.stencil_op(glow::KEEP, glow::KEEP, glow::KEEP);
            use_faces(1.0);
            draw_all(&seen_runs[2]);
            gl.disable(glow::STENCIL_TEST);
            // Walls seen from the outside, far to near, over everything.
            if !translucent.is_empty() {
                gl.depth_mask(false);
                for i in translucent {
                    use_faces(if scene.sides[i].glass { super::scene3d::GLASS_ALPHA } else { frame.opacity });
                    decal(scene.sides[i].decal);
                    draw(spans.sides[i]);
                }
                decal(false);
                gl.depth_mask(true);
            }
            gl.disable(glow::DEPTH_TEST);
            use_lines(1.0, 0.0);
            draw(spans.top);
            // Into the window.
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(resolved));
            gl.blit_framebuffer(0, 0, size.0, size.1, 0, 0, size.0, size.1, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, window);
            gl.viewport(viewport.left_px, viewport.from_bottom_px, size.0, size.1);
            let clip = info.clip_rect_in_pixels();
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(clip.left_px, clip.from_bottom_px, clip.width_px, clip.height_px);
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.copy.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_1_i32(self.copy.uniform(gl, 0).as_ref(), 0);
            gl.bind_vertex_array(Some(self.copy_vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_vertex_array(None);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
