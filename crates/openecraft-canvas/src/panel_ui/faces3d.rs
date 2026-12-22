//! Coloured faces in 3D on the scene, the camera and the renderers of the layout space,
//! for a view that shows something else than a layout (the lighting view: the surfaces
//! of the rooms in the colours of their light). The faces are drawn in the colours given,
//! a face seen from behind is left out; the camera orbits, pans and zooms by the same
//! gestures as in the layout space.

use super::gpu3d::{Camera, Frame, Gpu};
use super::nav3d;
use super::scene3d::{Scene3d, SceneFace, EQUIPMENT};
use super::view3d::{paint, project, ray_face, solid_depth_at};
use crate::gestures::MouseAction;
use egui::{vec2, Color32, Pos2, Rect, Vec2};
use openecraft_core::parts::vec3::{add, scale, Orbit, V3};
use std::sync::Arc;

/// A face: its corners in the plant (x, height, z; mm), the side it is seen from
/// (length 1) and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    pub corners: [V3; 4],
    pub normal: V3,
    pub colour: Color32,
}

/// Faces ready to be drawn.
#[derive(Clone)]
pub(crate) struct Faces {
    scene: Arc<Scene3d>,
}

impl Faces {
    pub(crate) fn new(faces: &[Face]) -> Faces {
        let face = |f: &Face| SceneFace::new(f.corners, 4, f.normal, f.colour, EQUIPMENT);
        Faces { scene: Arc::new(Scene3d::of_faces(faces.iter().map(face).collect())) }
    }

    pub(crate) fn len(&self) -> usize {
        self.scene.faces.len()
    }

    /// The smallest and the largest corner of the box around them.
    pub(crate) fn bounds(&self) -> (V3, V3) {
        self.scene.bounds
    }
}

/// A frame of the view: where the plant is on the screen.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    camera: Camera,
    rect: Rect,
}

impl Seen {
    /// Where point `q` of the plant is on the screen; `None` behind the eye.
    pub(crate) fn at(&self, q: V3) -> Option<Pos2> {
        self.camera.project(self.rect.center(), q).map(|s| s.0)
    }

    /// The face under `ptr` that is nearest to the eye: its number among the faces and
    /// the point of the plant met.
    pub(crate) fn face_at(&self, faces: &Faces, ptr: Pos2) -> Option<(usize, V3)> {
        let dir = self.camera.ray(ptr - self.rect.center());
        let hit = faces.scene.faces.iter().enumerate().filter_map(|(i, f)| ray_face(self.camera.eye, dir, f).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1));
        hit.map(|(i, t)| (i, add(self.camera.eye, scale(dir, t))))
    }
}

/// The camera of such a view and its renderer.
#[derive(Default)]
pub(crate) struct Space {
    cam: Option<Orbit>,
    gpu: Gpu,
}

/// Focal length (points) of a view `rect`, as in the layout space.
fn focal(rect: Rect) -> f32 {
    rect.height() * 1.3
}

impl Space {
    /// Looks at all of `faces` from the front right and a little above.
    pub(crate) fn fit(&mut self, faces: &Faces) {
        let (lo, hi) = faces.bounds();
        // The ball around the box fits the height of the view (see `focal`) from 2.8
        // times its radius away.
        let radius = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt().max(1.0) / 2.0;
        let (yaw, pitch) = nav3d::ISO;
        self.cam = Some(Orbit { yaw, pitch: pitch + 0.35, dist: (radius * 3.0).clamp(nav3d::MIN_DIST, nav3d::MAX_DIST), target: [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0) });
    }

    /// The view as the camera stands, in `rect`; `None` before the first [`Space::fit`].
    pub(crate) fn seen(&self, rect: Rect) -> Option<Seen> {
        let (eye, right, up, fwd) = self.cam?.basis();
        Some(Seen { camera: Camera { eye, right, up, fwd, f: focal(rect) }, rect })
    }

    /// Moves the camera by the pointer and draws `faces` into the area of `resp`, with
    /// the graphics card if `gpu` says so and it can.
    pub(crate) fn show(&mut self, ui: &egui::Ui, resp: &egui::Response, painter: &egui::Painter, faces: &Faces, gpu: bool) -> Seen {
        let rect = resp.rect;
        let f = focal(rect);
        if self.cam.is_none() {
            self.fit(faces);
        }
        let scene = &faces.scene;
        // Zooming closes in on the face under the pointer, never through it.
        let surface = |o: &Orbit, at: Vec2| {
            let (eye, right, up, fwd) = o.basis();
            solid_depth_at(scene, &Camera { eye, right, up, fwd, f }, at, 1.0, false)
        };
        let mods = ui.input(|i| i.modifiers);
        let gestures = crate::gestures::get(ui.ctx());
        let gesture = openecraft_ui::nav::read(ui, resp);
        let cam = self.cam.get_or_insert(Orbit { yaw: 0.0, pitch: 0.0, dist: 1000.0, target: [0.0; 3] });
        let drag = if gesture.touch { None } else { gestures.drag_of(&[MouseAction::Pan3d, MouseAction::Orbit3d], resp, mods) };
        match drag {
            Some(MouseAction::Pan3d) => nav3d::pan(cam, resp.drag_delta(), f),
            Some(_) => nav3d::orbit(cam, resp.drag_delta()),
            None => {}
        }
        nav3d::gesture(cam, &gesture, rect.center(), f, &surface);
        let (yaw, pitch) = (cam.yaw, cam.pitch);
        let seen = self.seen(rect).expect("the camera stands");
        let camera = seen.camera;
        let background = if ui.visuals().dark_mode { Color32::from_rgb(24, 26, 30) } else { Color32::from_rgb(214, 218, 224) };
        painter.rect_filled(rect, 0.0, background);
        if gpu && !self.gpu.failed() {
            painter.add(self.gpu.shape(ui.ctx(), rect, scene.clone(), Frame { camera, opacity: 1.0, hide_front: false, background, tints: Vec::new(), highlight: Default::default() }));
        } else {
            paint(painter, &project(scene, &[], &Default::default(), &camera, rect, 1.0, false));
        }
        openecraft_ui::view_cube::axes(painter, rect.left_bottom() + vec2(34.0, -34.0), yaw, pitch, 20.0);
        seen
    }
}

#[cfg(test)]
mod tests;
