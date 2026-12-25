//! 3D view of the panel layout: the current enclosure or its whole line-up with walls,
//! door, mounting plate, rails, ducts, busbars, devices and the routed wiring; moving
//! the camera ([`super::nav3d`]) and picking. What it shows comes from the [`Scene3d`];
//! it is drawn by the graphics card ([`super::gpu3d`]) or projected here and painted far
//! to near.

use openecraft_core::engine::CopyOnWrite;
use openecraft_i18n::{tr, tr_fmt};
use super::gpu3d::{Camera, Frame, NEAR};
use super::nav3d;
use crate::commands::Cmd;
use crate::gestures::{MouseAction, Role};
use super::routing_ui::{ControlDrag, RouteMenu, RouteRef, PICK};
use super::scene3d::{Highlight, Scene3d, SceneFace, EQUIPMENT, FACE_RUN, ON_TOP};
use super::{PanelUi, RoofTarget, Tool, DOOR_ANGLES, OUTER_WALLS};
use openecraft_core::geom::p;
use openecraft_core::model::Project;
use openecraft_core::panel::{self, ItemKind, SitePose};
use openecraft_core::parts::vec3::{self, dot, sub, Orbit, V3};
use openecraft_core::analysis::Analysis;
use openecraft_ui::view_cube::{self, Action, ViewCube};
use egui::{vec2, Color32, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};

impl PanelUi {
    /// Opens or closes the door in the 3D view.
    pub fn door_button(&mut self, ui: &mut egui::Ui) {
        let text = if self.door_open { tr("Close door") } else { tr("Open door") };
        if ui.button(text).on_hover_text(tr("Swing the enclosure door open or shut (door devices and their wires move with it)")).clicked() {
            self.door_open = !self.door_open;
        }
        if self.door_open {
            let r = ui.add(egui::DragValue::new(&mut self.prefs_3d.door_angle).speed(1.0).range(DOOR_ANGLES).clamp_existing_to_range(false).suffix(" °"));
            r.on_hover_text(tr("Opening angle of the door in the 3D view"));
        }
    }

    /// 3D view of the current enclosure without the toolbar (wiring assistant).
    pub fn view_3d_current(&mut self, ui: &mut egui::Ui, prj: &mut Project, an: &Analysis) {
        if let Some(ei) = self.enclosure_index(prj) {
            self.view_3d(ui, &mut CopyOnWrite::direct(prj), ei, an);
        }
    }

    /// The item under `ptr` in the 3D view of the current enclosure drawn in `rect`, seen
    /// with its camera: what a click there picks before wires and mounting planes (the
    /// boxes of the equipment through the tree of the scene). `None` before the view was
    /// shown. The 3D view benchmark measures picking with it.
    pub fn item_at_3d(&mut self, ctx: &egui::Context, prj: &Project, an: &Analysis, rect: Rect, ptr: Pos2) -> Option<(usize, u64)> {
        let ei = self.enclosure_index(prj)?;
        let (eye, right, up, fwd) = self.cam?.basis();
        let shown = self.shown_3d(prj, ei);
        let scene = self.scene_3d(ctx, prj, an, ei, &shown);
        pick_face(&scene, &Camera { eye, right, up, fwd, f: rect.height() * 1.3 }, rect, ptr).and_then(|t| t.0)
    }

    /// The wires, cables and tubes of the 3D scene are being laid out on their thread: it is
    /// built again when that is done. The 3D view benchmark waits for it.
    pub fn laying_out_3d(&self) -> bool {
        self.layouts.progress().is_some()
    }

    /// The bytes of the vertices the graphics card gets for the 3D scene shown last: with
    /// the models drawn as instances of their meshes, and without (a graphics card without
    /// instances); 0 before one was shown. The 3D view benchmark reports them.
    pub fn vertex_bytes_3d(&self) -> (usize, usize) {
        self.scene.as_ref().map_or((0, 0), |s| (super::gpu3d::vertex_bytes(s, true), super::gpu3d::vertex_bytes(s, false)))
    }

    /// Enclosures shown in the 3D view with their poses in view coordinates (x right,
    /// y up, z towards the door): all of them at their places in the room, a room with
    /// the cabinets standing in it, or the current one or its whole line-up from the
    /// left with the first one's bottom at y 0.
    /// The 3D view shows all of the plant: all enclosures, or the site is shown.
    pub(super) fn whole_site(&self) -> bool {
        self.show_site || self.site
    }

    /// The level whose rooms the 3D view shows side by side (its id): the level clicked
    /// in the navigator while the 3D view is shown.
    pub(super) fn level_3d(&self) -> Option<u64> {
        (self.site && self.site_plan.level != 0).then_some(self.site_plan.level)
    }

    pub(super) fn shown_3d(&self, prj: &Project, ei: usize) -> Vec<(usize, SitePose)> {
        if let Some(level) = self.level_3d() {
            // All rooms of the level at their places, with the cabinets standing in them.
            let poses = panel::site_poses(prj);
            return panel::buildings::rooms_on(&prj.layout, level).into_iter().flat_map(|r| std::iter::once(r).chain(panel::cabinets_in(&prj.layout, r))).map(|k| (k, poses[k])).collect();
        }
        if self.whole_site() {
            return panel::site_poses(prj).into_iter().enumerate().collect();
        }
        if prj.layout.enclosures[ei].is_room() {
            let poses = panel::site_poses(prj);
            let room = poses[ei];
            let local = |p: SitePose| SitePose { at: room.local(p.at), angle: p.angle - room.angle };
            // The whole building: its rooms with the cabinets in them.
            let rooms = match panel::buildings::building_of(&prj.layout, ei).filter(|_| self.show_building) {
                Some(bi) => {
                    let mut v = vec![ei];
                    v.extend(panel::buildings::building_rooms(&prj.layout, bi).into_iter().filter(|&r| r != ei));
                    v
                }
                None => vec![ei],
            };
            return rooms.into_iter().flat_map(|r| std::iter::once(r).chain(panel::cabinets_in(&prj.layout, r))).map(|k| (k, local(poses[k]))).collect();
        }
        let lu = if self.show_lineup { panel::lineup_of(&prj.layout, ei) } else { vec![ei] };
        let pos = panel::positions(&prj.layout);
        let first = lu.first().copied().unwrap_or(ei);
        let base = pos[first];
        let bottom = base[1] + prj.layout.enclosures[first].height;
        lu.into_iter()
            .map(|k| {
                let o = pos[k];
                (k, SitePose { at: [o[0] - base[0], bottom - o[1] - prj.layout.enclosures[k].height, o[2] - base[2]], angle: 0.0 })
            })
            .collect()
    }

    /// The pose of the room the 3D view is drawn in the coordinates of (the plant
    /// points `q` are at `local(q)`), `None` when it is drawn in the plant's.
    pub(super) fn view_frame(&self, prj: &Project, ei: usize) -> Option<SitePose> {
        (!self.whole_site() && prj.layout.enclosures.get(ei).is_some_and(|e| e.is_room())).then(|| panel::site_poses(prj)[ei])
    }

    /// The buildings whose floor slabs, stairs and roofs the 3D view shows: all of them
    /// with all enclosures, the room's own with its building.
    pub(super) fn buildings_3d(&self, prj: &Project, ei: usize) -> Vec<usize> {
        if let Some(level) = self.level_3d() {
            return panel::buildings::find_level(&prj.layout, level).map(|(bi, _)| bi).into_iter().collect();
        }
        if self.whole_site() {
            return (0..prj.layout.buildings.len()).collect();
        }
        panel::buildings::building_of(&prj.layout, ei).filter(|_| self.show_building).into_iter().collect()
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn view_3d(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, an: &Analysis) {
        let shown = self.shown_3d(prj, ei);
        let dark = ui.visuals().dark_mode;
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let target = if self.door_open { self.prefs_3d.door_open_angle() } else { 0.0 };
        if (self.door_angle - target).abs() > 1e-3 {
            let step = dt * 2.5;
            self.door_angle += (target - self.door_angle).clamp(-step, step);
            ui.ctx().request_repaint();
        }
        // The swing frames follow: out of the cabinet only through its open door.
        let target = if self.frames_open && self.door_open { super::FRAME_OPEN_ANGLE } else { 0.0 };
        if (self.frame_angle - target).abs() > 1e-3 {
            let step = dt * 2.5;
            self.frame_angle += (target - self.frame_angle).clamp(-step, step);
            ui.ctx().request_repaint();
        }
        // A camera set elsewhere (fit, focus) ends the glide to a view.
        if self.cam_goal.is_some_and(|(_, left)| self.cam != Some(left)) {
            self.cam_goal = None;
        }
        let fitted = default_cam(prj, &shown);
        let control_key = self.control_key(an);
        let mut scene = self.scene_3d(ui.ctx(), prj, an, ei, &shown);
        let opacity = self.wall_opacity.clamp(0.0, 1.0);
        let hide_front = self.hide_front_walls;
        let f = rect.height() * 1.3;
        // Zooming closes in on the solid face under the pointer, never through it.
        let surface = |o: &Orbit, at: Vec2| {
            let (eye, right, up, fwd) = o.basis();
            solid_depth_at(&scene, &Camera { eye, right, up, fwd, f }, at, opacity, hide_front)
        };
        // A grip of the selected mounting plane dragged (where it was drawn in the last
        // frame) moves the plane instead of the camera.
        if resp.drag_started_by(PointerButton::Primary) && self.control_drag.is_none() {
            if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                self.start_plane_drag(prj, ei, origin);
            }
        }
        // The keys of a control point selected or of a tool go first.
        let marker = self.marker_selected(prj, an).is_some();
        let keys = (self.keys_active || resp.hovered()) && !ui.ctx().egui_wants_keyboard_input();
        let taken = keys && self.selection.is_empty() && self.selected_plane.is_none() && matches!(self.tool, Tool::Select | Tool::RouteByHand) && self.hand_keys(ui, prj, an);
        let cam = self.cam.get_or_insert(fitted);
        let mut moved = false;
        // Orbit and pan by the gestures chosen (left button; right or middle button or
        // Shift); zoom at the pointer. Two fingers on a touch screen pan and zoom; the
        // first one does not orbit then.
        let mods = ui.input(|i| i.modifiers);
        let gestures = crate::gestures::get(ui.ctx());
        let gesture = openecraft_ui::nav::read(ui, &resp);
        // A control point of the selected wire, cable or tube dragged (where it was drawn in the
        // last frame) moves instead of the camera.
        if resp.drag_started_by(PointerButton::Primary) && self.control_drag.is_none() {
            let origin = ui.input(|i| i.pointer.press_origin());
            let near = origin.and_then(|o| self.handles_3d.iter().filter(|(s, ..)| s.distance(o) <= super::routing_ui::pick()).min_by(|a, b| a.0.distance(o).total_cmp(&b.0.distance(o))));
            if let (Some((_, h, v, z)), Some(key)) = (near.cloned(), control_key) {
                self.control_drag = Some(ControlDrag { key, index: h.index, at: h.at, from: h.at, view: Some((v, z)), point: None });
            }
        }
        let drag = if gesture.touch || self.control_drag.is_some() || self.plane_drag.is_some() { None } else { gestures.drag_of(&[MouseAction::Pan3d, MouseAction::Orbit3d], &resp, mods) };
        match drag {
            Some(MouseAction::Pan3d) => nav3d::pan(cam, resp.drag_delta(), f),
            Some(_) => nav3d::orbit(cam, self.prefs_3d.orbit_drag(resp.drag_delta())),
            None => {}
        }
        moved |= drag.is_some();
        moved |= nav3d::gesture(cam, &gesture, rect.center(), f, &surface);
        // Keyboard: moving through the view, Home fits it.
        let mut fit = false;
        let mut delete = false;
        if (self.keys_active || resp.hovered()) && !ui.ctx().egui_wants_keyboard_input() {
            let sc = crate::shortcuts::get(ui.ctx());
            let ((dir, fast), home, del) = ui.input(|i| (nav3d::held(i, &sc, gestures.modifier(Role::Faster3d)), sc.cmd_pressed(i, Cmd::FitPage), sc.cmd_pressed(i, Cmd::Delete)));
            delete = del && !taken;
            let dir = if marker { nav3d::without_arrows(&ui.input(|i| i.clone()), dir) } else { dir };
            if dir.iter().any(|d| *d != 0.0) {
                nav3d::keys(cam, dir, fast, dt, &surface);
                moved = true;
                ui.ctx().request_repaint();
            }
            fit = home;
        }
        let mut goal = self.cam_goal.filter(|_| !moved).map(|g| g.0);
        if fit {
            goal = Some(Orbit { yaw: cam.yaw, pitch: cam.pitch, ..fitted });
        }
        if let Some(g) = goal {
            if nav3d::glide(cam, &g, dt) {
                goal = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        let cam = *cam;
        self.cam_goal = goal.map(|g| (g, cam));
        if delete && (!self.selection.is_empty() || self.selected_plane.is_some()) {
            self.delete_selected_3d(prj.write());
            scene = self.scene_3d(ui.ctx(), prj, an, ei, &shown);
        }
        let (eye, right, up, fwd) = cam.basis();
        let camera = Camera { eye, right, up, fwd, f };
        let project_view = |q: V3| camera.project(rect.center(), q);
        let background = if dark { Color32::from_rgb(24, 26, 30) } else { Color32::from_rgb(214, 218, 224) };
        painter.rect_filled(rect, 0.0, background);

        let picking = resp.clicked_by(PointerButton::Primary);
        let menu_pick = resp.secondary_clicked();
        let focusing = gestures.double_clicked(MouseAction::Focus3d, &resp, mods);
        // A part of the installation menu goes where a wall or the ceiling of a room shown
        // is clicked.
        let rooms: Vec<usize> = shown.iter().map(|s| s.0).filter(|&k| prj.layout.enclosures[k].is_room()).collect();
        let placing = match &self.tool {
            Tool::Accessory(part) if !rooms.is_empty() => Some(part.clone()),
            _ => None,
        };
        let hover = resp.hover_pos().filter(|_| placing.is_some());
        // The tool that places a mounting plane needs the face under the pointer too.
        let planning = matches!(self.tool, Tool::Plane(_));
        let highlight = self.highlight_3d(an, &shown);
        let tints = self.tints_3d(&scene, ei, &highlight);
        let prims = if self.gpu_3d && !self.gpu.failed() {
            painter.add(self.gpu.shape(ui.ctx(), rect, scene.clone(), Frame { camera, opacity, hide_front, background, tints: tints.clone(), highlight: highlight.clone() }));
            // The faces under the pointer are only needed to focus on one, for the part
            // shown where it would go, for the tool that places a mounting plane and for the
            // sheets of the mounting planes clicked (a click picks through the tree of the boxes).
            let sheets = picking && !prj.layout.enclosures[ei].planes.is_empty();
            if focusing || hover.is_some() || (picking && placing.is_some()) || planning || sheets || self.hand_needs_faces() { project(&scene, &tints, &highlight, &camera, rect, opacity, hide_front) } else { Vec::new() }
        } else {
            let prims = project(&scene, &tints, &highlight, &camera, rect, opacity, hide_front);
            paint(&painter, &prims);
            prims
        };
        // The front edges of the enclosures, the plot boundary and the reference point.
        for ((a, b), stroke) in scene.outlines.iter().map(|l| (l, Stroke::new(1.5, Color32::from_rgb(110, 115, 125)))).chain(scene.plot_lines.iter().map(|l| (l, Stroke::new(2.0, crate::style::ok())))) {
            if let (Some(pa), Some(pb)) = (project_view(*a), project_view(*b)) {
                painter.line_segment([pa.0, pb.0], stroke);
            }
        }
        // Only names that land in the view are laid out (thousands in a large layout);
        // warnings are readable from anywhere.
        let in_view = rect.expand(100.0);
        for label in &scene.labels {
            if let Some((q, z)) = project_view(label.at).filter(|(q, _)| label.warning || in_view.contains(*q)) {
                let size = (label.size * 0.25 * camera.f / z).clamp(0.0, 18.0);
                if label.warning {
                    // Readable from anywhere: on a pale box, in the colour of errors.
                    let galley = painter.layout_no_wrap(label.tag.clone(), egui::FontId::proportional(size.max(11.0)), Color32::from_rgb(170, 30, 30));
                    let rect = egui::Rect::from_center_size(q, galley.size()).expand(4.0);
                    painter.rect(rect, 3.0, Color32::from_rgba_unmultiplied(255, 245, 240, 230), Stroke::new(1.0, Color32::from_rgb(200, 60, 60)), egui::StrokeKind::Outside);
                    painter.galley(rect.shrink(4.0).min, galley, Color32::from_rgb(170, 30, 30));
                } else if size >= 7.0 && dot(sub(eye, label.at), label.normal) > 0.0 {
                    painter.text(q, egui::Align2::CENTER_CENTER, &label.tag, egui::FontId::proportional(size), Color32::from_rgb(20, 30, 50));
                }
            }
        }
        // The branch points near enough to tell apart (level of detail): thousands of
        // them in a large layout seen from afar cost more to draw than the whole scene.
        let near = |(q, z): &(Pos2, f32)| *z <= BRANCH_DEPTH * camera.f && in_view.contains(*q);
        for q in scene.branches.iter().filter_map(|q| project_view(*q)).filter(near) {
            painter.circle(q.0, 3.5, Color32::WHITE, Stroke::new(1.5, Color32::from_rgb(60, 60, 60)));
        }
        // While the 3D routing is searched again after a change, the routes shown are
        // those from before it.
        if an.routes_pending {
            let text = tr("Routing the cables and wires again… the routes shown are from before the last change");
            painter.text(rect.left_top() + vec2(10.0, 10.0), egui::Align2::LEFT_TOP, text, egui::FontId::proportional(13.0), crate::style::warning());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        // While the wires, cables and tubes are laid out on another thread: how far it is.
        if let Some(done) = self.layouts.progress() {
            let width = 300.0;
            let at = Rect::from_min_size(Pos2::new(rect.center().x - width / 2.0, rect.top() + 48.0), vec2(width, 60.0));
            let mut boxed = ui.new_child(egui::UiBuilder::new().max_rect(at));
            egui::Frame::popup(boxed.style()).show(&mut boxed, |ui| {
                ui.set_width(width - 20.0);
                ui.label(tr("Laying out the wires, cables and tubes…"));
                ui.add(egui::ProgressBar::new(done).show_percentage().animate(true));
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.prefs_3d.view_bar {
            self.view_bar(ui, rect);
        }
        let mut view = self.view_cube(ui, rect, resp.id, cam, fitted);
        if crate::env::axis_triad() {
            view_cube::axes(&painter, rect.left_bottom() + vec2(34.0, -58.0), cam.yaw, cam.pitch, 20.0);
        }
        // Double-click: what is selected in the schematic where the user chose it,
        // otherwise the camera turns to what is under the pointer and closes in.
        let focusing = if focusing && self.double_click_other && !self.pick().is_empty() {
            self.show_schematic = true;
            false
        } else {
            focusing
        };
        if let Some(ptr) = resp.interact_pointer_pos().filter(|_| focusing) {
            if let Some(z) = depth_under(&prims, ptr, opacity < 0.99) {
                view = Some(nav3d::look_at(&cam, camera.unproject(ptr - rect.center(), z)));
            }
        }
        if let Some(view) = view {
            self.cam_goal = Some((view, cam));
            ui.ctx().request_repaint();
        }
        // Where the pointer meets the inside of a wall or the ceiling of a room shown
        // (seen through or not), otherwise the nearest solid face under it.
        let frame = self.view_frame(prj, ei);
        let target = |prj: &Project, ptr: Pos2| -> Option<Target> {
            let far = camera.unproject(ptr - rect.center(), 1000.0);
            let dir = vec3::norm(sub(far, eye));
            let plant = panel::site_poses(prj);
            let mut best: Option<(f32, Target)> = None;
            for &(k, pose) in shown.iter().filter(|s| rooms.contains(&s.0)) {
                let (le, lf) = (pose.local(eye), pose.local(vec3::add(eye, dir)));
                let ld = sub(lf, le);
                if let Some((q, t)) = openecraft_core::installation::inside_hit(&prj.layout.enclosures[k], le, ld) {
                    if best.as_ref().is_none_or(|b| t < b.0) {
                        let w = plant[k].apply([q[0], 0.0, q[2]]);
                        best = Some((t, Target { room: Some(k), at: [w[0], w[2]], height: Some(q[1]) }));
                    }
                }
            }
            best.map(|b| b.1).or_else(|| {
                let v = camera.unproject(ptr - rect.center(), solid_depth_under(&prims, ptr)?);
                let q = frame.map_or(v, |pose| pose.apply(v));
                Some(Target { room: None, at: [q[0], q[2]], height: None })
            })
        };
        if let (Some(part), Some(ptr)) = (&placing, resp.interact_pointer_pos().filter(|_| picking)) {
            let t = target(prj, ptr);
            self.place_at(prj.write(), ei, &rooms, part, t);
            self.ghost = None;
            return;
        }
        // The part where it would go, see-through.
        if let (Some(part), Some(ptr)) = (&placing, hover) {
            if let Some(t) = target(prj, ptr) {
                match self.ghost_3d(prj, ei, &rooms, part, &t) {
                    Ok((k, it)) => {
                        if let Some(pose) = shown.iter().find(|s| s.0 == k).map(|s| s.1) {
                            draw_ghost(&painter, prj, k, &it, &pose, &project_view);
                        }
                    }
                    Err(e) => {
                        painter.text(ptr + vec2(14.0, 14.0), egui::Align2::LEFT_TOP, e, egui::FontId::proportional(12.0), crate::style::error());
                    }
                }
            }
        }
        // An accessory dragged from the parts management: where it fits.
        if let Some(pose) = shown.iter().find(|s| s.0 == ei).map(|s| s.1) {
            self.accessory_drop_3d(ui, &resp, prj, ei, &pose, &project_view);
        }
        // The mounting planes of the cabinet shown: the tool that places one in front of
        // the face under the pointer, and the one selected with its grips.
        let cabinet = shown.iter().find(|s| s.0 == ei).map(|s| s.1).filter(|_| !prj.layout.enclosures[ei].is_room() && !self.whole_site());
        let cabinet = cabinet.map(|pose| super::planes_ui::Cabinet3d { pose, height: prj.layout.enclosures[ei].height, camera: &camera, centre: rect.center() });
        let under = |ptr: Pos2| solid_depth_under(&prims, ptr).map(|z| camera.unproject(ptr - rect.center(), z));
        if let Some(cab) = &cabinet {
            if self.place_plane_3d(&painter, prj, ei, cab, resp.hover_pos().and_then(under), picking) {
                return;
            }
            self.plane_3d(ui, &painter, prj, ei, cab);
        }
        // The control points of the selected wire, cable or tube; one dragged follows the pointer
        // at the depth it had, the route is searched through it where it is dropped.
        self.hand_asked(prj, an);
        let pos = panel::positions(&prj.layout);
        let to_view = |room: Option<usize>, q: V3| super::scene3d::layout_to_view(prj, &shown, &pos, ei, room, q);
        // A control point goes through its own enclosure, and so do its rays, however far they
        // reach.
        let door_angle = self.door_angle;
        let through = |k: Option<usize>, leaf: Option<usize>, q: V3| match k.and_then(|k| shown.iter().find(|s| s.0 == k)) {
            Some(&(k, pose)) => {
                let e = &prj.layout.enclosures[k];
                let q = [q[0] - pos[k][0], e.height - (q[1] - pos[k][1]), q[2] - pos[k][2]];
                // On the door as far as that is open.
                pose.apply(match leaf.and_then(|l| panel::doors::leaves(e).get(l).cloned()) {
                    Some(leaf) => super::door_swing(e, &leaf, door_angle, q),
                    None => q,
                })
            }
            None => to_view(None, q),
        };
        let from = self.ray_origin(prj, an).map(|h| (h.enclosure, h.leaf));
        let hand_view = |q: V3| through(from.map(|f| f.0), from.and_then(|f| f.1), q);
        let hand_screen = |v: V3| project_view(v);
        let space = |ptr: Pos2| super::hand_ui::Space3d { to_view: &hand_view, through: &through, door_angle, shown: &shown, screen: &hand_screen, eye, toward: vec3::norm(sub(camera.unproject(ptr - rect.center(), 1000.0), eye)) };
        if let Some(d) = self.control_drag.clone() {
            let ptr = ui.input(|i| i.pointer.hover_pos()).or_else(|| resp.interact_pointer_pos());
            let dragged = prj.layout.controls.iter().find(|c| c.key == d.key).and_then(|c| c.points.get(d.index));
            let within = dragged.and_then(|p| prj.layout.enclosures.iter().position(|e| e.id == p.enclosure));
            let leaf = dragged.and_then(|p| super::routing_ui::leaf_of(prj, p));
            if let (Some((v0, z)), Some(ptr)) = (d.view, ptr) {
                let moved = sub(camera.unproject(ptr - rect.center(), z), v0);
                // Back to layout coordinates along the axes of the view there.
                let base = through(within, leaf, d.from);
                let axis = |k: usize| {
                    let mut q = d.from;
                    q[k] += 1.0;
                    sub(through(within, leaf, q), base)
                };
                let level = std::array::from_fn(|k| d.from[k] + dot(moved, axis(k)));
                let view = |q: V3| through(within, leaf, q);
                self.drag_marker_3d(prj, an, &super::hand_ui::Space3d { to_view: &view, ..space(ptr) }, ptr, under(ptr), Some(level));
                ui.ctx().request_repaint();
            }
        }
        let dropped = self.control_drag.is_some() && !ui.input(|i| i.pointer.button_down(PointerButton::Primary));
        self.handles_3d.clear();
        self.draw_automatic(&painter, prj, an, &|w, q| project_view(w.door.map_or_else(|| to_view(w.leg, q), |(k, leaf)| through(Some(k), Some(leaf), q))).map(|s| s.0));
        for h in self.control_handles(prj, an) {
            let v = through(Some(h.enclosure), h.leaf, h.at);
            if let Some((s, z)) = project_view(v) {
                super::routing_ui::draw_handle(&painter, s, &h);
                self.handles_3d.push((s, h, v, z));
            }
        }
        // Where a route runs nearest to the pointer on the screen.
        let on_route = |prj: &Project, key: &str, ptr: Pos2| {
            type Part = (Option<usize>, Option<(usize, usize)>);
            let flat = |(leg, door): Part, v: V3| project_view(door.map_or_else(|| to_view(leg, v), |(k, leaf)| through(Some(k), Some(leaf), v))).map(|s| p(s.0.x, s.0.y));
            let ways = an.routing.item(key).map(|it| it.ways(&prj.layout, &pos)).unwrap_or_default();
            let near = super::routing_ui::nearest_on(ways.iter().flat_map(|w| w.points.windows(2).map(move |s| ((w.leg, w.door), s[0], s[1]))), flat, p(ptr.x, ptr.y));
            near.map(|n| n.0)
        };
        // Laying a route by hand: a click on a control point selects it, one on a surface or
        // a ray sets the next one, one on a route picks it.
        let pointer = resp.hover_pos().or_else(|| resp.interact_pointer_pos());
        self.draw_hand_3d(&painter, prj, an, &space(pointer.unwrap_or(rect.center())), pointer, pointer.filter(|_| self.hand_needs_faces()).and_then(under));
        if let Some(ptr) = resp.interact_pointer_pos().filter(|_| picking && placing.is_none()) {
            let shown: Vec<(Pos2, super::routing_ui::Handle)> = self.handles_3d.iter().map(|(s, h, ..)| (*s, h.clone())).collect();
            if self.click_marker(super::routing_ui::handle_near(&shown, ptr).as_ref(), prj, an) {
                return;
            }
            if self.tool == Tool::RouteByHand && self.control_key(an).is_some() {
                let point = self.aimed_3d(prj, an, &space(ptr), ptr, under(ptr));
                self.hand_3d(prj, an, point.map(|p| p.0));
                return;
            }
            if matches!(self.tool, Tool::FollowRoute | Tool::LayUnder) {
                self.take_follower(an);
                let follower = self.hand.follower.clone();
                self.deselect();
                self.pick_3d(prj, an, &scene, &camera, rect, &project_view, ptr);
                let mut picked = self.control_key(an);
                if picked.is_some() && picked == follower {
                    // Not itself: the next one lying there.
                    self.pick_3d(prj, an, &scene, &camera, rect, &project_view, ptr);
                    picked = self.control_key(an);
                }
                let on = picked.as_ref().and_then(|k| on_route(prj, k, ptr));
                self.follow_3d(prj, an, picked, on);
                return;
            }
        }
        // A right click selects what is under the pointer for the context menu: a control
        // point of the selected wire, cable or tube, or a wire, cable or tube to add one to.
        if let Some(ptr) = resp.interact_pointer_pos().filter(|_| menu_pick && placing.is_none()) {
            (self.route_menu, self.ferrule_clicked) = (None, None);
            let shown: Vec<(Pos2, super::routing_ui::Handle)> = self.handles_3d.iter().map(|(s, h, ..)| (*s, h.clone())).collect();
            let near = super::routing_ui::handle_near(&shown, ptr);
            match (near, self.control_key(an)) {
                (Some(h), Some(key)) => self.route_menu = Some(RouteMenu { key, at: h.at, handle: Some(h.index) }),
                _ => {
                    // The route selected stays where it is drawn under the pointer (the
                    // wires of a duct lie side by side there: the one chosen by clicking);
                    // otherwise what is under the pointer is picked.
                    let drawn_here = |ui: &PanelUi| {
                        let (wire, route) = (ui.wire_index(an), ui.selected_route.as_deref());
                        scene.picks_near(&camera, rect, ptr, PICK).into_iter().map(|i| &scene.picks[i]).any(|(a, b, target)| {
                            let mine = match target {
                                RouteRef::Wire(wi) => wire == Some(*wi),
                                RouteRef::Item(key) => route == Some(key.as_str()),
                                RouteRef::None => false,
                            };
                            let (Some(pa), Some(pb)) = (project_view(*a).filter(|_| mine), project_view(*b)) else { return false };
                            openecraft_core::geom::dist_to_segment(p(ptr.x, ptr.y), p(pa.0.x, pa.0.y), p(pb.0.x, pb.0.y)) <= PICK
                        })
                    };
                    if !(self.control_key(an).is_some() && drawn_here(self)) {
                        self.pick_3d(prj, an, &scene, &camera, rect, &project_view, ptr);
                    }
                    self.ferrule_clicked = self.ferrule_near(an, &scene.ferrules, |v| project_view(v).map(|s| p(s.0.x, s.0.y)), p(ptr.x, ptr.y));
                    if let Some(key) = self.control_key(an).filter(|_| drawn_here(self)) {
                        self.route_menu = on_route(prj, &key, ptr).map(|at| RouteMenu { key, at, handle: None });
                    }
                }
            }
        }
        if dropped {
            self.drop_control(prj.write(), an);
        }
        self.control_feedback(an);
        if placing.is_none() {
            egui::Popup::context_menu(&resp).show(|ui| self.menu_3d(ui, prj, an));
        }
        // Picking: items of a neighbour in the line-up make it the current enclosure.
        if let Some(ptr) = resp.interact_pointer_pos().filter(|_| picking) {
            if self.pick_3d(prj, an, &scene, &camera, rect, &project_view, ptr) {
                return;
            }
            // Nothing else was clicked: the sheet of a mounting plane under the pointer.
            if let (Some(cab), true) = (&cabinet, self.selection.is_empty()) {
                self.pick_plane_3d(prj, ei, cab, under(ptr));
            }
        }
        let help = if self.hand_tool() { self.hand_help(an) } else { self.help_3d(ui, &resp, placing.is_some()) };
        if (self.hand_tool() || self.hand_marker()) && (resp.hovered() || self.keys_active) && ui.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
            self.stop_hand();
        }
        painter.text(
            rect.left_bottom() + vec2(10.0, -10.0),
            egui::Align2::LEFT_BOTTOM,
            help,
            egui::FontId::proportional(12.0),
            if dark { Color32::GRAY } else { Color32::DARK_GRAY },
        );
        if !self.route_selected() && !self.hand_tool() && placing.is_none() {
            let e = &prj.layout.enclosures[self.enclosure.min(prj.layout.enclosures.len() - 1)];
            // A room as in the list: width × depth × height; an enclosure width × height × depth.
            self.status = if e.is_room() {
                tr_fmt!("{}  room {} × {} × {}", e.name, format!("{:.0}", e.width), format!("{:.0}", e.depth), format!("{:.0}", e.height))
            } else {
                format!("{}  {:.0} × {:.0} × {:.0} mm", e.name, e.width, e.height, e.depth)
            };
        }
    }

    /// The help line of the 3D view; Esc stops placing a part or a mounting plane.
    fn help_3d(&mut self, ui: &egui::Ui, resp: &egui::Response, placing: bool) -> &'static str {
        if matches!(self.tool, Tool::Plane(_)) {
            if resp.hovered() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.set_tool(Tool::Select);
                self.status.clear();
            }
            return tr("Click on the mounting plate, a wall, the roof or the bottom: place the mounting plane in front of it · Esc: stop · drag: orbit · wheel: zoom");
        }
        if self.selected_plane.is_some() {
            return tr("Drag the square: move the mounting plane · the grip in front of it: its distance · the grips on its edges: its size · Del: remove it · click elsewhere: deselect");
        }
        if !placing {
            return tr("Drag: orbit · right/middle or Shift+drag: pan · wheel: zoom at the pointer · double-click: look there · W A S D / arrows, Q E: move · click: select");
        }
        if resp.hovered() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_tool(Tool::Select);
            self.status.clear();
        }
        tr("Click on a wall or the ceiling: place the part · Esc: stop · drag: orbit · wheel: zoom")
    }

    /// Places `part` where a wall or the ceiling was clicked: at `v` of the view (none:
    /// nothing solid was clicked), in the room of `rooms` there (the current one, `ei`,
    /// where none takes the point).
    pub(super) fn place_at(&mut self, prj: &mut Project, ei: usize, rooms: &[usize], part: &str, t: Option<Target>) {
        let Some(t) = t else {
            self.status = tr("Click on a wall or the ceiling of the room").to_string();
            return;
        };
        let Some(room) = t.room.or_else(|| openecraft_core::installation::room_at(prj, rooms, t.at)).or_else(|| rooms.contains(&ei).then_some(ei)) else {
            self.status = tr("Click on a wall or the ceiling of the room").to_string();
            return;
        };
        let height = t.height.and_then(|h| openecraft_core::installation::height_for(prj, part, h));
        self.place_in_room(prj, room, part, t.at, height);
    }

    /// Where `part` would go for point `at` of the plant (see [`Self::place_at`]): the
    /// room and the item, or why it cannot go there; kept while the pointer stays.
    fn ghost_3d(&mut self, prj: &Project, ei: usize, rooms: &[usize], part: &str, t: &Target) -> Result<(usize, panel::PanelItem), String> {
        let at = t.at;
        let height = t.height.and_then(|h| openecraft_core::installation::height_for(prj, part, h));
        let key = (part.to_string(), [(at[0] / 5.0).round() as i64, (at[1] / 5.0).round() as i64, height.map_or(-1, |h| (h / 5.0).round() as i64)]);
        if let Some((_, r)) = self.ghost.as_ref().filter(|(k, _)| *k == key) {
            return r.clone();
        }
        let r = match t.room.or_else(|| openecraft_core::installation::room_at(prj, rooms, at)).or_else(|| rooms.contains(&ei).then_some(ei)) {
            Some(room) => openecraft_core::installation::preview(prj, room, part, at, height).map(|it| (room, it)),
            None => Err(tr("Click on a wall or the ceiling of the room").to_string()),
        };
        self.ghost = Some((key, r.clone()));
        r
    }

    /// The context menu of the 3D view: what was right-clicked.
    fn menu_3d(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis) {
        self.ferrule_menu(ui, prj, an);
        self.control_menu(ui, prj, an);
        // A room has no door to swing.
        if !self.in_room && !self.whole_site() {
            ui.horizontal(|ui| self.door_button(ui));
            ui.separator();
        }
        // The selection is of the current enclosure (picking an item makes its enclosure
        // the current one).
        self.fittings_menu(ui, prj, self.enclosure);
        self.schematic_entry(ui);
        let any = !self.selection.is_empty();
        if ui.add_enabled(any, egui::Button::new(tr("Properties"))).clicked() {
            self.open_properties = true;
            ui.close();
        }
        let delete = ui.add_enabled(any, egui::Button::new(tr("Delete")).shortcut_text("Del")).on_hover_text(tr("Devices go back to the devices to place"));
        if delete.clicked() {
            self.delete_selected_3d(prj.write());
            ui.close();
        }
        self.delete_completely_entry(ui);
    }

    /// Deletes the items selected in the 3D view (of the current enclosure).
    pub(super) fn delete_selected_3d(&mut self, prj: &mut Project) {
        // The mounting plane selected by its sheet, with what is mounted on it.
        if let Some(id) = self.selected_plane.take().filter(|_| self.selection.is_empty()) {
            self.remove_plane(prj, id);
            return;
        }
        // Taken first: finding the current enclosure may switch the face and clear it.
        let ids: Vec<u64> = self.selection.iter().copied().collect();
        if let Some(k) = self.enclosure_index(prj) {
            let n = panel::remove_items(&mut prj.layout.enclosures[k], &ids);
            self.selection.clear();
            self.status = tr_fmt!("{} items deleted", n);
        }
    }

    /// The row of buttons at the top middle of `rect` that switch the view settings of
    /// Layout space › Show, as the ribbon does.
    fn view_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let cmds = self.view_bar_commands();
        let size = ui.spacing().interact_size.y;
        let gap = 2.0;
        let pad = 4.0;
        let width = cmds.len() as f32 * (size + gap) - gap + 2.0 * pad;
        let at = bar_rect(rect, vec2(width, size + 2.0 * pad), ViewCube::full().size());
        let visuals = ui.visuals();
        ui.painter().rect(at, 6.0, visuals.window_fill.gamma_multiply(0.85), visuals.window_stroke, egui::StrokeKind::Inside);
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(at.shrink(pad)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        bar.spacing_mut().item_spacing.x = gap;
        for &cmd in cmds {
            let def = crate::commands::def(cmd);
            let on = self.view_setting(cmd).unwrap_or(false);
            let mut r = openecraft_ui::icons::toggle_button(&mut bar, def.icon, tr(def.title), on);
            if !def.tip.is_empty() {
                r = r.on_hover_text(tr(def.tip));
            }
            if r.clicked() {
                self.toggle_view_setting(cmd);
            }
        }
    }

    /// The view cube in the top right corner of `rect`: looking from a side, an edge or a
    /// corner, quarter turns, the starting view and fitting (turns start from where a
    /// glide is heading); gives the view to glide to. A drag on it orbits at once.
    fn view_cube(&mut self, ui: &mut egui::Ui, rect: Rect, id: egui::Id, cam: Orbit, fitted: Orbit) -> Option<Orbit> {
        let cube = ViewCube::full();
        let centre = rect.right_top() + vec2(-cube.size().x / 2.0 - 6.0, cube.size().y / 2.0 + 6.0);
        let aim = self.cam_goal.map_or(cam, |(g, _)| g);
        match cube.show(ui, id.with("view_cube"), centre, cam.yaw, cam.pitch)? {
            Action::Look(d) => {
                let (yaw, pitch) = vec3::view_from(d, aim.yaw);
                Some(Orbit { yaw, pitch: pitch.clamp(-nav3d::MAX_PITCH, nav3d::MAX_PITCH), ..aim })
            }
            Action::Turn(q) => Some(Orbit { yaw: vec3::quarter_turn(aim.yaw, q), ..aim }),
            Action::Orbit(dl) => {
                if let Some(c) = self.cam.as_mut() {
                    nav3d::orbit(c, self.prefs_3d.orbit_drag(dl));
                }
                self.cam_goal = None;
                ui.ctx().request_repaint();
                None
            }
            Action::Home => {
                let (yaw, pitch) = nav3d::ISO;
                Some(Orbit { yaw, pitch, ..fitted })
            }
            Action::Fit => Some(Orbit { yaw: aim.yaw, pitch: aim.pitch, ..fitted }),
        }
    }

    /// Selects what was clicked at `ptr`: a device, a wire, a cable or tube, another item.
    /// True when the status shows what was picked.
    #[allow(clippy::too_many_arguments)]
    fn pick_3d(&mut self, prj: &Project, an: &Analysis, scene: &Scene3d, camera: &Camera, rect: Rect, project_view: &dyn Fn(V3) -> Option<(Pos2, f32)>, ptr: Pos2) -> bool {
        // The sheet of a mounting plane is picked after everything else.
        self.selected_plane = None;
        // The nearest item or PV array under the pointer (a PV array nearer to the eye than
        // an item is in front of it).
        let top = pick_face(scene, camera, rect, ptr);
        let array = top.and_then(|t| t.1);
        let hit = top.and_then(|(item, _, z)| item.map(|i| (i, z)));
        let on_device = hit.and_then(|((k, id), _)| prj.layout.enclosures[k].item(id)).map(|i| i.kind == ItemKind::Device).unwrap_or(false);
        // Wires, cables and tubes in front of a device or a PV array clicked are picked,
        // those behind it not.
        let device_depth = top.filter(|_| on_device || array.is_some()).map(|t| t.2);
        let hit = hit.map(|(item, _)| item);
        let mut candidates: Vec<(usize, f32)> = Vec::new();
        let mut near_route: Option<(&str, f32)> = None;
        for (a, b, target) in scene.picks_near(camera, rect, ptr, WIRE_REACH).into_iter().map(|i| &scene.picks[i]) {
            let (Some(pa), Some(pb)) = (project_view(*a), project_view(*b)) else { continue };
            let d = openecraft_core::geom::dist_to_segment(p(ptr.x, ptr.y), p(pa.0.x, pa.0.y), p(pb.0.x, pb.0.y));
            if d > WIRE_REACH {
                continue;
            }
            let ab = pb.0 - pa.0;
            let t = if ab.length_sq() > 0.0 { ((ptr - pa.0).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            if device_depth.is_some_and(|dz| pa.1 + (pb.1 - pa.1) * t > dz - 1.0) {
                continue;
            }
            match target {
                RouteRef::Wire(wi) => match candidates.iter_mut().find(|c| c.0 == *wi) {
                    Some(c) => c.1 = c.1.min(d),
                    None => candidates.push((*wi, d)),
                },
                RouteRef::Item(key) if near_route.is_none_or(|(_, n)| d < n) => near_route = Some((key, d)),
                _ => {}
            }
        }
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let candidates: Vec<usize> = candidates.into_iter().map(|c| c.0).collect();
        // Earth electrodes, conductors and rods of the lightning protection near the
        // pointer and not behind what was clicked.
        let mut near_earthing: Option<((usize, panel::lightning::Owner), f32)> = None;
        for (a, b, target) in &scene.earthing_picks {
            let (Some(pa), Some(pb)) = (project_view(*a), project_view(*b)) else { continue };
            let d = openecraft_core::geom::dist_to_segment(p(ptr.x, ptr.y), p(pa.0.x, pa.0.y), p(pb.0.x, pb.0.y));
            let ab = pb.0 - pa.0;
            let t = if ab.length_sq() > 0.0 { ((ptr - pa.0).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            if d > WIRE_REACH || device_depth.is_some_and(|dz| pa.1 + (pb.1 - pa.1) * t > dz - 1.0) {
                continue;
            }
            if near_earthing.is_none_or(|(_, n)| d < n) {
                near_earthing = Some((*target, d));
            }
        }
        match (hit, near_route) {
            _ if !candidates.is_empty() => {
                self.pick_wire(an, &candidates);
                return true;
            }
            // Cables and tubes of the 3D routing.
            (_, Some((key, _))) => {
                self.select_route(an, key);
                return true;
            }
            (_, None) if near_earthing.is_some() => {
                if let Some((target, _)) = near_earthing {
                    self.select_earthing(prj, target);
                }
                return true;
            }
            (Some((k, id)), None) => {
                self.switch_enclosure(k);
                self.select_item(id);
            }
            (None, None) if array.is_some() => {
                self.select_array(prj, array.unwrap_or_default());
                return true;
            }
            (None, None) => match roof_at(scene, project_view, ptr) {
                Some(target) => {
                    self.select_roof(prj, target);
                    return true;
                }
                None => self.deselect(),
            },
        }
        false
    }
}

/// How far (points) from a wire, cable, tube or earthing line a click picks it.
const WIRE_REACH: f32 = 6.0;

/// The branch points of the bundles are drawn closer to the eye than this many focal
/// lengths: where 50 mm are at least 10 points.
pub(super) const BRANCH_DEPTH: f32 = 5.0;

/// Item, PV array and depth of what a pointer is on.
type Picked = (Option<(usize, u64)>, Option<u64>, f32);

/// The item or PV array nearest to the eye on the ray through `ptr` and its depth: the
/// boxes of the equipment through the tree of the scene, the faces of what has no box
/// (rails, cutouts, PV arrays) through the tree of their groups. Items only; walls and
/// wires never block.
pub(super) fn pick_face(scene: &Scene3d, camera: &Camera, rect: Rect, ptr: Pos2) -> Option<Picked> {
    let dir = camera.ray(ptr - rect.center());
    // The step along the ray is one in depth: `t` is the depth `project` gives. The
    // box of a model is larger than its faces: the nearest box met is tried on its faces,
    // and the next ones as long as they begin before the nearest face found.
    let mut best: Option<Picked> = None;
    let mut tried: Vec<usize> = Vec::new();
    while let Some((i, t)) = scene.bvh.ray(camera.eye, dir, |i| scene.object_item[i].is_some() && !tried.contains(&i)) {
        if best.is_some_and(|b| t >= b.2) {
            break;
        }
        tried.push(i);
        let near = scene.object_faces[i].iter().filter_map(|&f| ray_face(camera.eye, dir, &scene.faces[f as usize])).reduce(f32::min);
        if let Some(t) = near.filter(|t| best.is_none_or(|b| *t < b.2)) {
            best = Some((scene.object_item[i], None, t));
        }
    }
    // The faces of no object (rails, cutouts, PV arrays): the groups of them the ray
    // meets, nearest box first, as long as a box begins before the nearest face found.
    tried.clear();
    while let Some((g, t)) = scene.loose_bvh.ray(camera.eye, dir, |g| !tried.contains(&g)) {
        if best.is_some_and(|b| t >= b.2) {
            break;
        }
        tried.push(g);
        for f in scene.loose_faces[g].iter().map(|&i| &scene.faces[i as usize]) {
            if let Some(t) = ray_face(camera.eye, dir, f).filter(|t| best.is_none_or(|b| *t < b.2)) {
                best = Some((f.item(), f.pv(), t));
            }
        }
    }
    best
}

/// Where the ray meets a face seen from the front.
pub(super) fn ray_face(eye: V3, dir: V3, f: &super::scene3d::SceneFace) -> Option<f32> {
    if dot(f.normal, sub(eye, f.pts[0])) <= 0.0 {
        return None;
    }
    (1..f.n as usize - 1).find_map(|i| {
        let (a, e1, e2) = (f.pts[0], sub(f.pts[i], f.pts[0]), sub(f.pts[i + 1], f.pts[0]));
        let p = vec3::cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-12 {
            return None;
        }
        let (s, inv) = (sub(eye, a), 1.0 / det);
        let u = dot(s, p) * inv;
        let q = vec3::cross(s, e1);
        let v = dot(dir, q) * inv;
        let t = dot(e2, q) * inv;
        (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0 + 1e-4 && t >= NEAR).then_some(t)
    })
}

/// Where a click in the 3D view puts a part: the room whose wall or ceiling it met (none:
/// the room the point lies in), the point of the plant (x, z) and its height above the
/// room's floor (none: not on a wall or ceiling).
pub(super) struct Target {
    pub(super) room: Option<usize>,
    pub(super) at: [f32; 2],
    pub(super) height: Option<f32>,
}

/// Part `it` of enclosure `k` (shown at `pose`) drawn see-through on top: its model, or
/// its box where its part has none.
fn draw_ghost(painter: &egui::Painter, prj: &Project, k: usize, it: &panel::PanelItem, pose: &SitePose, project_view: &dyn Fn(V3) -> Option<(Pos2, f32)>) {
    let e = &prj.layout.enclosures[k];
    let model = openecraft_core::installation::find_part(prj, &it.part).and_then(|p| p.model_3d.clone());
    let tris = match model {
        Some(m) => panel::place_triangles(e, it, panel::place_mesh(&m, it)),
        None => {
            let (a, b) = panel::item_box(e, it);
            let c = |i: usize| [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }];
            [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|f| [[c(f[0]), c(f[1]), c(f[2])], [c(f[0]), c(f[2]), c(f[3])]]).collect()
        }
    };
    // One mesh without feathered edges (no seams between its triangles), only the faces
    // turned to the eye (no layers of it over each other).
    let fill = crate::env::new_object(Color32::from_rgba_unmultiplied(70, 150, 255, 90));
    let mut mesh = egui::Mesh::default();
    for t in tris {
        let Some(pts) = t.iter().map(|q| project_view(pose.apply([q[0], e.height - q[1], q[2]])).map(|p| p.0)).collect::<Option<Vec<Pos2>>>() else { continue };
        let area = (pts[1] - pts[0]).x * (pts[2] - pts[0]).y - (pts[1] - pts[0]).y * (pts[2] - pts[0]).x;
        if area.abs() < 0.01 {
            continue;
        }
        let i = mesh.vertices.len() as u32;
        for q in pts {
            mesh.colored_vertex(q, fill);
        }
        mesh.add_triangle(i, i + 1, i + 2);
    }
    // Drawn twice over, the faces of both windings: keep those of the winding with the
    // larger area seen (the front of a closed model).
    let (mut front, mut back) = (egui::Mesh::default(), egui::Mesh::default());
    for t in mesh.indices.chunks(3) {
        let v = |k: usize| mesh.vertices[t[k] as usize].pos;
        let area = (v(1) - v(0)).x * (v(2) - v(0)).y - (v(1) - v(0)).y * (v(2) - v(0)).x;
        let m = if area > 0.0 { &mut front } else { &mut back };
        let i = m.vertices.len() as u32;
        for k in 0..3 {
            m.colored_vertex(v(k), fill);
        }
        m.add_triangle(i, i + 1, i + 2);
    }
    let area = |m: &egui::Mesh| m.indices.chunks(3).map(|t| {
        let v = |k: usize| m.vertices[t[k] as usize].pos;
        ((v(1) - v(0)).x * (v(2) - v(0)).y - (v(1) - v(0)).y * (v(2) - v(0)).x).abs()
    }).sum::<f32>();
    let shown = if area(&front) >= area(&back) { front } else { back };
    painter.add(egui::Shape::mesh(shown));
}

/// A projected face or line of one frame.
pub(super) enum Prim {
    /// `item`: enclosure and item id for picking; `z`: depth of the corners.
    /// `pv`: the PV array (id) for picking.
    Face { pts: [Pos2; 4], z: [f32; 4], n: u8, color: Color32, item: Option<(usize, u64)>, outline: bool, #[cfg_attr(not(test), allow(dead_code))] pv: Option<u64> },
    Line { a: Pos2, b: Pos2, color: Color32, width: f32 },
}

/// Width on the screen of a line of `diameter` mm at depth `z` (at least `least` px)
/// with the focal length `f`.
pub(super) fn line_px(diameter: f32, z: f32, least: f32, f: f32) -> f32 {
    if diameter > 0.0 { (diameter * f / z).clamp(least, 24.0) } else { least }
}

/// Cells per side of the [`ScreenGrid`].
const GRID: usize = 24;

/// The objects by the cells of a grid over the view that their rectangles on the
/// screen touch: the ones that may hide a wire there.
struct ScreenGrid {
    origin: Pos2,
    cell: Vec2,
    cells: Vec<Vec<usize>>,
    /// Objects with a corner behind the eye (no rectangle): candidates everywhere.
    everywhere: Vec<usize>,
}

impl ScreenGrid {
    fn new(view: Rect, rects: &[Option<Rect>]) -> ScreenGrid {
        let mut grid = ScreenGrid { origin: view.min, cell: view.size() / GRID as f32, cells: vec![Vec::new(); GRID * GRID], everywhere: Vec::new() };
        for (i, r) in rects.iter().enumerate() {
            match r {
                Some(r) if r.min.x > r.max.x => {}
                Some(r) => {
                    let ((x0, y0), (x1, y1)) = (grid.cell_of(r.min), grid.cell_of(r.max));
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            grid.cells[y * GRID + x].push(i);
                        }
                    }
                }
                None => grid.everywhere.push(i),
            }
        }
        grid
    }

    /// The cell of a point, the nearest one for a point outside the view.
    fn cell_of(&self, q: Pos2) -> (usize, usize) {
        let c = |v: f32, o: f32, s: f32| (((v - o) / s.max(1e-3)).floor().max(0.0) as usize).min(GRID - 1);
        (c(q.x, self.origin.x, self.cell.x), c(q.y, self.origin.y, self.cell.y))
    }

    /// The objects whose rectangles may touch `r` into `out`, each once: `seen` marks
    /// them with `stamp`, new for each call.
    fn candidates(&self, r: Rect, seen: &mut [u32], stamp: u32, out: &mut Vec<usize>) {
        out.clear();
        out.extend(self.everywhere.iter().copied());
        let ((x0, y0), (x1, y1)) = (self.cell_of(r.min), self.cell_of(r.max));
        for y in y0..=y1 {
            for x in x0..=x1 {
                for &i in &self.cells[y * GRID + x] {
                    if seen[i] != stamp {
                        seen[i] = stamp;
                        out.push(i);
                    }
                }
            }
        }
    }
}

/// Which of the objects of the scene may show in `rect` (a few points of margin for the
/// width of lines and edges).
pub(super) fn visible_objects(scene: &Scene3d, camera: &Camera, rect: Rect) -> Vec<bool> {
    let mut seen = Vec::new();
    scene.bvh.cull(&camera.frustum(rect.size(), 24.0), &mut seen);
    seen
}

/// The rectangle on the screen around a box; `None` when a corner is behind the eye.
pub(super) fn screen_rect(camera: &Camera, rect: Rect, lo: V3, hi: V3) -> Option<Rect> {
    let corners = (0..8).map(|c| camera.project(rect.center(), [0, 1, 2].map(|k| if c >> k & 1 == 0 { lo[k] } else { hi[k] })));
    corners.map(|p| p.map(|x| x.0)).collect::<Option<Vec<Pos2>>>().map(|pts| Rect::from_points(&pts))
}

/// The pairs `(i, j)`, `i < j`, of rectangles that overlap (a sweep along x); a `None`
/// (a corner behind the eye) overlaps every other. Boxes whose rectangles are apart cannot
/// hide each other, so only these pairs need ordering.
// shortcut: a box with a corner behind the eye is paired with all others (close cameras
// approach n^2 pairs); clip such a box at the near plane if that gets slow.
pub(super) fn overlapping_pairs(rects: &[Option<Rect>]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let mut by_x: Vec<usize> = Vec::new();
    for (i, r) in rects.iter().enumerate() {
        match r {
            None => {
                pairs.extend((0..i).filter(|&j| rects[j].is_some()).map(|j| (j, i)));
                pairs.extend((i + 1..rects.len()).map(|j| (i, j)));
            }
            Some(_) => by_x.push(i),
        }
    }
    by_x.sort_by(|&a, &b| rects[a].unwrap().min.x.total_cmp(&rects[b].unwrap().min.x));
    let mut active: Vec<usize> = Vec::new();
    for &i in &by_x {
        let r = rects[i].unwrap();
        active.retain(|&j| rects[j].unwrap().max.x >= r.min.x);
        for &j in &active {
            let o = rects[j].unwrap();
            if o.min.y <= r.max.y && r.min.y <= o.max.y {
                pairs.push((i.min(j), i.max(j)));
            }
        }
        active.push(i);
    }
    pairs
}

/// The scene projected for the camera, in painting order: layer by layer, far to near,
/// the equipment object by object in the order of their boxes (walls and plate are
/// always behind the equipment when looking through the open door). The faces of the
/// `tints` that have a colour ([`PanelUi::tints_3d`]) are drawn in it, the wires, cables,
/// tubes and earthing lines as `h` highlights them.
pub(super) fn project(scene: &Scene3d, tints: &[Option<Color32>], h: &Highlight, camera: &Camera, rect: Rect, opacity: f32, hide_front: bool) -> Vec<Prim> {
    let eye = camera.eye;
    let project_view = |q: V3| camera.project(rect.center(), q);
    // Equipment outside the view is neither ordered nor projected; the order of those in
    // view is the same relative order.
    let in_view = visible_objects(scene, camera, rect);
    let shown: Vec<usize> = (0..scene.objects.len()).filter(|&i| in_view[i]).collect();
    let boxes: Vec<(V3, V3)> = shown.iter().map(|&i| scene.objects[i]).collect();
    // Screen rectangles of the objects, of the boxes widened to their faces like the
    // culling (a model sticking out of its box may cover a neighbour); `None` when a
    // corner is behind the eye.
    let rects: Vec<Option<Rect>> = (0..scene.objects.len())
        .map(|i| {
            if !in_view[i] {
                return Some(Rect::NOTHING); // touches no cell, hides nothing
            }
            let (lo, hi) = scene.reach_of(i);
            screen_rect(camera, rect, lo, hi)
        })
        .collect();
    let shown_rects: Vec<Option<Rect>> = shown.iter().map(|&i| rects[i]).collect();
    let order: Vec<usize> = vec3::paint_order_of(&boxes, eye, overlapping_pairs(&shown_rects)).into_iter().map(|k| shown[k]).collect();
    let mut rank = vec![0usize; scene.objects.len()];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }
    // Sort key: the layer; the object and its part (none first; 0 wires it may hide,
    // 1 its faces, 2 the wires in a duct, 3 wires nothing hides, after the last object);
    // far to near.
    let key = |layer: u8, obj: Option<(usize, u8)>, z: f32| -> u64 {
        let obj = obj.map_or(0, |(i, part)| 1 + rank[i] as u64 * 4 + part as u64);
        (layer as u64) << 56 | obj << 32 | (!z.to_bits()) as u64
    };
    let mut prims: Vec<Prim> = Vec::new();
    let mut keys: Vec<(u64, u32)> = Vec::new();
    let mut push = |prims: &mut Vec<Prim>, k: u64, prim: Prim| {
        keys.push((k, prims.len() as u32));
        prims.push(prim);
    };
    for face in &scene.faces {
        let layer = match face.side() {
            Some(s) => match scene.sides[s].layer(eye, hide_front) {
                Some(layer) => layer,
                None => continue,
            },
            None => face.layer,
        };
        if dot(face.normal, sub(eye, face.pts[0])) <= 0.0 || face.obj().is_some_and(|o| !in_view[o]) {
            continue; // back face, or outside the view
        }
        let n = face.n as usize;
        let (mut pts, mut zs) = ([Pos2::ZERO; 4], [0.0; 4]);
        let mut seen = true;
        for (i, corner) in face.pts[..n].iter().enumerate() {
            match project_view(*corner) {
                Some((q, z)) => (pts[i], zs[i]) = (q, z),
                None => seen = false,
            }
        }
        let depth: f32 = zs[..n].iter().sum();
        if !seen {
            continue;
        }
        let glass = face.side().is_some_and(|s| scene.sides[s].glass);
        let own = match tints.get(face.tint as usize) {
            Some(Some(tint)) => super::scene3d::lit(*tint, face.normal),
            _ => face.color,
        };
        let color = if glass { own.gamma_multiply(super::scene3d::GLASS_ALPHA) } else if layer == OUTER_WALLS { own.gamma_multiply(opacity) } else { own };
        let k = key(layer, face.obj().map(|o| (o, 1)), depth / n as f32);
        push(&mut prims, k, Prim::Face { pts, z: zs, n: face.n, color, item: face.item(), outline: face.outline, pv: face.pv() });
    }
    for l in scene.lines.iter().chain(&scene.top_lines(h)) {
        if let (Some(pa), Some(pb)) = (project_view(l.a), project_view(l.b)) {
            let z = (pa.1 + pb.1) / 2.0;
            let width = line_px(l.diameter, z, l.least, camera.f);
            push(&mut prims, key(ON_TOP, None, z), Prim::Line { a: pa.0, b: pb.0, color: l.color, width });
        }
    }
    // Wires over the ducts that cover them on the screen (the one they run in and its
    // neighbours), under the devices.
    let grid = ScreenGrid::new(rect, &rects);
    let mut seen = vec![0u32; scene.objects.len()];
    let mut near = Vec::new();
    for (stamp, w) in (1u32..).zip(&scene.wires) {
        let l = &w.line;
        let Some((color, stripe, least)) = scene.look(l, h) else { continue };
        let (Some(pa), Some(pb)) = (project_view(l.a), project_view(l.b)) else { continue };
        let piece = ([0, 1, 2].map(|k| l.a[k].min(l.b[k])), [0, 1, 2].map(|k| l.a[k].max(l.b[k])));
        let z = (pa.1 + pb.1) / 2.0;
        let width = line_px(l.diameter, z, least, camera.f);
        let on_screen = Rect::from_two_pos(pa.0, pb.0).expand(width);
        grid.candidates(on_screen, &mut seen, stamp, &mut near);
        let hiders = near
            .iter()
            .filter(|&&i| rects[i].is_none_or(|r| r.intersects(on_screen)) && vec3::may_hide(&scene.objects[i], &piece, eye))
            .map(|&i| (i, scene.ducts[i]))
            .chain(w.inside.map(|d| (d, true)));
        let obj = match vec3::wire_place(hiders, &rank) {
            Some((i, true)) => Some((i, 2)),
            Some((i, false)) => Some((i, 0)),
            None => order.last().map(|&i| (i, 3)),
        };
        push(&mut prims, key(EQUIPMENT, obj, z), Prim::Line { a: pa.0, b: pb.0, color, width });
        // A two-colour wire (green-yellow) with its second colour along the middle.
        if let Some(stripe) = stripe {
            push(&mut prims, key(EQUIPMENT, obj, z), Prim::Line { a: pa.0, b: pb.0, color: stripe, width: width * 0.45 });
        }
    }
    // Equal keys keep the order they were made in.
    keys.sort_unstable();
    let mut slots: Vec<Option<Prim>> = prims.into_iter().map(Some).collect();
    keys.into_iter().filter_map(|(_, i)| slots[i as usize].take()).collect()
}

/// Paints the projected primitives in their order.
pub(super) fn paint(painter: &egui::Painter, prims: &[Prim]) {
    // Mesh triangles in a row go into one mesh: without feathering they show no seams.
    let mut mesh = egui::Mesh::default();
    let flush = |mesh: &mut egui::Mesh| {
        if !mesh.is_empty() {
            painter.add(egui::Shape::mesh(std::mem::take(mesh)));
        }
    };
    for prim in prims {
        match *prim {
            Prim::Face { pts, n, color, outline, .. } => {
                let pts = &pts[..n as usize];
                if outline {
                    flush(&mut mesh);
                    painter.add(openecraft_ui::faces::face(pts.to_vec(), color, Stroke::new(0.6, color.gamma_multiply(0.6))));
                } else {
                    let first = mesh.vertices.len() as u32;
                    for &q in pts {
                        mesh.colored_vertex(q, color);
                    }
                    for i in 1..pts.len() as u32 - 1 {
                        mesh.add_triangle(first, first + i, first + i + 1);
                    }
                }
            }
            Prim::Line { a, b, color, width } => {
                flush(&mut mesh);
                painter.line_segment([a, b], Stroke::new(width, color));
            }
        }
    }
    flush(&mut mesh);
}

/// Camera looking at the enclosures shown (see [`PanelUi::shown_3d`]).
pub(super) fn default_cam(prj: &Project, shown: &[(usize, SitePose)]) -> Orbit {
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for &(k, pose) in shown {
        let e = &prj.layout.enclosures[k];
        for c in 0..8 {
            let q = pose.apply([if c & 1 == 0 { 0.0 } else { e.width }, if c & 2 == 0 { 0.0 } else { e.height }, if c & 4 == 0 { 0.0 } else { e.depth }]);
            for i in 0..3 {
                min[i] = min[i].min(q[i]);
                max[i] = max[i].max(q[i]);
            }
        }
    }
    if shown.is_empty() {
        (min, max) = ([0.0; 3], [600.0, 800.0, 250.0]);
    }
    let target = [0, 1, 2].map(|i| (min[i] + max[i]) / 2.0);
    let size = (max[0] - min[0]).max(max[1] - min[1]).max(max[2] - min[2]);
    let (yaw, pitch) = nav3d::ISO;
    Orbit { yaw, pitch, dist: size * 1.9, target }
}

/// Depth of what is seen at `q`: the nearest face, or with `items_first` (walls seen
/// through) the nearest face of an item if there is one.
fn depth_under(prims: &[Prim], q: Pos2, items_first: bool) -> Option<f32> {
    let faces = || {
        prims.iter().rev().filter_map(|prim| match prim {
            Prim::Face { pts, z, n, item, .. } if point_in_convex(q, &pts[..*n as usize]) => Some((item.is_some(), depth_at(q, &pts[..*n as usize], z))),
            _ => None,
        })
    };
    faces().find(|f| f.0 && items_first).or_else(|| faces().next()).map(|f| f.1)
}

/// Depth of the nearest solid face at `q` (not one seen through: the outer walls in
/// front, glass), or of the nearest face.
fn solid_depth_under(prims: &[Prim], q: Pos2) -> Option<f32> {
    let faces = || {
        prims.iter().filter_map(|prim| match prim {
            Prim::Face { pts, z, n, color, .. } if point_in_convex(q, &pts[..*n as usize]) => Some((color.a() == 255, depth_at(q, &pts[..*n as usize], z))),
            _ => None,
        })
    };
    let nearest = |solid: bool| faces().filter(|f| f.0 || !solid).map(|f| f.1).reduce(f32::min);
    nearest(true).or_else(|| nearest(false))
}

/// Depth of the nearest solid face drawn (as [`solid_depth_under`] counts them: not
/// glass, not the outer walls seen through) on the ray through `at` points from the
/// centre of the view.
pub(super) fn solid_depth_at(scene: &Scene3d, camera: &Camera, at: Vec2, opacity: f32, hide_front: bool) -> Option<f32> {
    let eye = camera.eye;
    let dir = camera.ray(at);
    let mut best: Option<f32> = None;
    // The runs of faces the ray enters before the nearest face found.
    let runs = scene.face_runs.len() == scene.faces.len().div_ceil(FACE_RUN);
    let mut visit = |faces: &[SceneFace]| {
        for face in faces {
            let layer = match face.side().map(|s| &scene.sides[s]) {
                Some(side) if side.glass => continue,
                Some(side) => match side.layer(eye, hide_front) {
                    Some(layer) => layer,
                    None => continue,
                },
                None => face.layer,
            };
            if face.color.a() < 255 || layer == OUTER_WALLS && opacity < 1.0 {
                continue;
            }
            let a = face.pts[0];
            let towards = dot(face.normal, dir);
            if towards >= 0.0 || dot(face.normal, sub(eye, a)) <= 0.0 {
                continue; // back face
            }
            let t = dot(face.normal, sub(a, eye)) / towards;
            if best.is_some_and(|b| t >= b) {
                continue;
            }
            let hit = vec3::add(eye, vec3::scale(dir, t));
            let pts = &face.pts[..face.n as usize];
            let sides = (0..pts.len()).map(|i| dot(vec3::cross(sub(pts[(i + 1) % pts.len()], pts[i]), sub(hit, pts[i])), face.normal));
            let (lo, hi) = sides.fold((0.0f32, 0.0f32), |(lo, hi), d| (lo.min(d), hi.max(d)));
            if (lo >= 0.0 || hi <= 0.0) && hi > lo {
                best = Some(t);
            }
        }
        best.unwrap_or(f32::INFINITY)
    };
    if runs {
        scene.face_runs.ray_each(eye, dir, f32::INFINITY, |r, _| visit(&scene.faces[r * FACE_RUN..((r + 1) * FACE_RUN).min(scene.faces.len())]));
    } else {
        visit(&scene.faces);
    }
    best
}

/// Depth at `q` of a convex face with the corners `pts` at the depths `z`.
/// The roof whose top is nearest to the eye at `ptr`, with the point there in the
/// building's floor plan.
fn roof_at(scene: &Scene3d, project_view: &dyn Fn(V3) -> Option<(Pos2, f32)>, ptr: Pos2) -> Option<RoofTarget> {
    let mut best: Option<(f32, RoofTarget)> = None;
    for r in &scene.roof_picks {
        let Some(seen) = r.pts.iter().map(|&q| project_view(q)).collect::<Option<Vec<(Pos2, f32)>>>() else { continue };
        // The triangles of the face from its first corner: the barycentric weights of the
        // pointer, corrected for the perspective.
        for i in 1..seen.len().saturating_sub(1) {
            let ((a, za), (b, zb), (c, zc)) = (seen[0], seen[i], seen[i + 1]);
            let det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if det.abs() < 1e-6 {
                continue;
            }
            let u = ((ptr.x - a.x) * (c.y - a.y) - (c.x - a.x) * (ptr.y - a.y)) / det;
            let v = ((b.x - a.x) * (ptr.y - a.y) - (ptr.x - a.x) * (b.y - a.y)) / det;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            let w = [(1.0 - u - v) / za, u / zb, v / zc];
            let sum = w[0] + w[1] + w[2];
            let depth = 1.0 / sum;
            let at: [f32; 3] = std::array::from_fn(|k| (w[0] * r.plan[0][k] + w[1] * r.plan[i][k] + w[2] * r.plan[i + 1][k]) / sum);
            if best.is_none_or(|(d, _)| depth < d) {
                best = Some((depth, RoofTarget { building: r.building, roof: r.roof, at: [at[0].round(), at[2].round()] }));
            }
            break;
        }
    }
    best.map(|b| b.1)
}

/// Depth of a face at a point of the screen inside it. Across a face seen at an angle
/// it is the reciprocal of the depth that changes evenly on the screen, not the depth.
fn depth_at(q: Pos2, pts: &[Pos2], z: &[f32; 4]) -> f32 {
    let near = z[..pts.len().min(4)].iter().all(|d| *d > 1e-3);
    for i in 1..pts.len().saturating_sub(1) {
        let (a, b, c) = (pts[0], pts[i], pts[i + 1]);
        let det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if det.abs() < 1e-6 {
            continue;
        }
        let u = ((q.x - a.x) * (c.y - a.y) - (c.x - a.x) * (q.y - a.y)) / det;
        let v = ((b.x - a.x) * (q.y - a.y) - (q.x - a.x) * (b.y - a.y)) / det;
        if u >= -1e-3 && v >= -1e-3 && u + v <= 1.0 + 1e-3 {
            if near {
                let w = |k: usize| 1.0 / z[k];
                return 1.0 / (w(0) + u * (w(i) - w(0)) + v * (w(i + 1) - w(0)));
            }
            return z[0] + u * (z[i] - z[0]) + v * (z[i + 1] - z[0]);
        }
    }
    z[..pts.len()].iter().sum::<f32>() / pts.len().max(1) as f32
}

pub(super) fn point_in_convex(q: Pos2, pts: &[Pos2]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let c = (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
        if c.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = c.signum();
        } else if c.signum() != sign {
            return false;
        }
    }
    true
}

/// The place of the row of buttons of `size` in the view `rect`: in the middle of its top, moved
/// left where the view cube (`cube`, in the top right corner) is in the way, below the cube where
/// both do not fit side by side.
fn bar_rect(rect: Rect, size: Vec2, cube: Vec2) -> Rect {
    let gap = 8.0;
    let right = rect.right() - cube.x - 6.0 - gap;
    let beside = rect.left() + gap + size.x <= right;
    let x = if beside { (rect.center().x - size.x / 2.0).min(right - size.x) } else { (rect.center().x - size.x / 2.0).max(rect.left() + gap) };
    let y = if beside { rect.top() + gap } else { rect.top() + 6.0 + cube.y + gap };
    Rect::from_min_size(Pos2::new(x, y), size)
}

#[cfg(test)]
mod tests;

