//! The mounting planes of a cabinet in the layout ([`openecraft_core::panel::planes`]):
//! the menu that shows their sides and adds them (Layout space › View › Mounting
//! planes) and their properties among those of the enclosure.

use openecraft_core::engine::CopyOnWrite;
use openecraft_core::panel::EnclosureExt;
use super::gpu3d::Camera;
use super::routing_ui::PICK;
use super::{MenuWrite, PanelUi, Tool, View};
use egui::{Color32, PointerButton, Pos2, Rect, Stroke};
use openecraft_core::model::Project;
use openecraft_core::panel::{self, DoorHinge, Face, MountingPlane, PlaneGrip, PlaneKind, SitePose, PLANE_BASES};
use openecraft_core::parts::vec3::sub;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};

/// A grip of the selected plane dragged in the 3D view: the plane as it was when the
/// grip was pressed, the grip, and where it was pressed (view point and depth).
#[derive(Clone, Debug)]
pub(super) struct PlaneDrag {
    pub id: u64,
    pub grip: PlaneGrip,
    pub from: MountingPlane,
    pub view: ([f32; 3], f32),
}

/// The cabinet whose planes the 3D view works on: where it is shown, the camera and
/// the centre of the view on the screen.
pub(super) struct Cabinet3d<'a> {
    pub pose: SitePose,
    pub height: f32,
    pub camera: &'a Camera,
    pub centre: Pos2,
}

impl Cabinet3d<'_> {
    /// A point of the cabinet (enclosure coordinates, y down) in the view.
    fn view(&self, q: [f32; 3]) -> [f32; 3] {
        self.pose.apply([q[0], self.height - q[1], q[2]])
    }

    /// A point of the view in enclosure coordinates.
    pub(super) fn enclosure(&self, v: [f32; 3]) -> [f32; 3] {
        let l = self.pose.local(v);
        [l[0], self.height - l[1], l[2]]
    }

    fn screen(&self, q: [f32; 3]) -> Option<(Pos2, f32)> {
        self.camera.project(self.centre, self.view(q))
    }

    /// A step in the view as a step in enclosure coordinates.
    fn step(&self, moved: [f32; 3]) -> [f32; 3] {
        sub(self.enclosure(moved), self.enclosure([0.0; 3]))
    }

    /// The edges of a box of the cabinet on the screen (those in front of the eye).
    fn edges(&self, (lo, hi): ([f32; 3], [f32; 3])) -> Vec<[Pos2; 2]> {
        let c = |k: usize| [[lo[0], hi[0]][k & 1], [lo[1], hi[1]][k >> 1 & 1], [lo[2], hi[2]][k >> 2]];
        [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)]
            .into_iter()
            .filter_map(|(a, b)| Some([self.screen(c(a))?.0, self.screen(c(b))?.0]))
            .collect()
    }
}

/// Colour of the selected plane and its grips, and of a plane about to be placed.
const PLANE_MARK: Color32 = Color32::from_rgb(255, 150, 40);

impl PanelUi {
    /// The tool that places a mounting plane, in the 3D view: the plane it would put
    /// in front of the face under the pointer (`under`: the point of the view there) is
    /// drawn as its outline; a click places it and selects it, ready to be moved by its
    /// grips. True when the click was taken.
    pub(super) fn place_plane_3d(&mut self, painter: &egui::Painter, prj: &mut CopyOnWrite<'_>, ei: usize, cab: &Cabinet3d, under: Option<[f32; 3]>, clicked: bool) -> bool {
        let Tool::Plane(kind) = self.tool else { return false };
        let e = &prj.layout.enclosures[ei];
        let Some(base) = under.and_then(|v| panel::base_at(e, cab.enclosure(v))) else {
            if clicked {
                self.status = tr("Click on the mounting plate, a wall, the roof or the bottom of the cabinet").to_string();
            }
            return clicked;
        };
        let pl = panel::default_plane(e, kind, base);
        for [a, b] in cab.edges(panel::sheet_box(e, &pl)) {
            painter.line_segment([a, b], Stroke::new(2.0, PLANE_MARK));
        }
        if !clicked {
            return false;
        }
        match panel::add_plane(prj.write(), ei, pl) {
            Ok(id) => {
                self.deselect();
                self.selected_plane = Some(id);
                self.set_tool(Tool::Select);
                self.status = tr_fmt!("{} added: drag its grips to move it", prj.layout.enclosures[ei].planes.last().map(|x| x.name.clone()).unwrap_or_default());
            }
            Err(msg) => self.status = msg,
        }
        true
    }

    /// Selects the plane whose sheet was clicked in the 3D view (`under`: the point of
    /// the view under the pointer); none where no sheet was clicked.
    pub(super) fn pick_plane_3d(&mut self, prj: &Project, ei: usize, cab: &Cabinet3d, under: Option<[f32; 3]>) {
        let e = &prj.layout.enclosures[ei];
        self.selected_plane = under.and_then(|v| panel::plane_at(e, cab.enclosure(v), 3.0));
        if let Some(pl) = self.selected_plane.and_then(|id| panel::plane(e, id)) {
            self.status = format!("{}  {:.0} × {:.0} mm", pl.name, pl.w, pl.h);
        }
    }

    /// Starts dragging the grip of the selected plane that was drawn at `origin` in
    /// the last frame. True when one was pressed.
    pub(super) fn start_plane_drag(&mut self, prj: &Project, ei: usize, origin: Pos2) -> bool {
        let near = self.plane_grips_3d.iter().filter(|g| g.0.distance(origin) <= PICK + 3.0).min_by(|a, b| a.0.distance(origin).total_cmp(&b.0.distance(origin))).copied();
        let plane = self.selected_plane.and_then(|id| prj.layout.enclosures.get(ei).and_then(|e| panel::plane(e, id)));
        match (near, plane) {
            (Some((_, grip, v, z)), Some(pl)) => {
                self.plane_drag = Some(PlaneDrag { id: pl.id, grip, from: pl.clone(), view: (v, z) });
                true
            }
            _ => false,
        }
    }

    /// The plane selected in the 3D view: the grip that is dragged follows the pointer
    /// (at the depth it was pressed at), then its sheet is outlined and its grips are
    /// drawn (in the middle: move; in front of the middle: distance; on the edges:
    /// size). A swing frame that is swung out shows none.
    pub(super) fn plane_3d(&mut self, ui: &egui::Ui, painter: &egui::Painter, prj: &mut CopyOnWrite<'_>, ei: usize, cab: &Cabinet3d) {
        self.plane_grips_3d.clear();
        if let Some(d) = self.plane_drag.clone() {
            let (down, ptr) = ui.input(|i| (i.pointer.button_down(PointerButton::Primary), i.pointer.hover_pos()));
            match (down, ptr) {
                (true, Some(ptr)) => {
                    let moved = sub(cab.camera.unproject(ptr - cab.centre, d.view.1), d.view.0);
                    let e = &prj.layout.enclosures[ei];
                    let pl = panel::drag_plane(e, &d.from, d.grip, cab.step(moved));
                    self.status = format!("{}  X {:.0}  Y {:.0}  {:.0} × {:.0}  Z {:.0} mm", pl.name, pl.x, pl.y, pl.w, pl.h, pl.distance);
                    // Written only when the plane changes: a pointer held still copies nothing.
                    if e.planes.iter().any(|x| x.id == d.id && *x != pl) {
                        let e = &mut prj.write().layout.enclosures[ei];
                        if let Some(old) = e.planes.iter_mut().find(|x| x.id == d.id) {
                            *old = pl;
                            panel::apply_anchors(e);
                        }
                    }
                    ui.ctx().request_repaint();
                }
                (true, None) => {}
                (false, _) => self.plane_drag = None,
            }
        }
        let e = &prj.layout.enclosures[ei];
        let Some(pl) = self.selected_plane.and_then(|id| panel::plane(e, id)) else {
            self.selected_plane = None;
            return;
        };
        if pl.kind == PlaneKind::SwingFrame && self.frame_angle.abs() > 1e-4 {
            return;
        }
        for [a, b] in cab.edges(panel::sheet_box(e, pl)) {
            painter.line_segment([a, b], Stroke::new(2.0, PLANE_MARK));
        }
        let grips = panel::plane_grips(e, pl);
        let centre = grips.iter().find(|g| g.0 == PlaneGrip::Move).and_then(|g| cab.screen(g.1));
        for (grip, at) in grips {
            let Some((s, z)) = cab.screen(at) else { continue };
            let dragged = self.plane_drag.as_ref().is_some_and(|d| d.grip == grip);
            let fill = if dragged { PLANE_MARK } else { Color32::WHITE };
            let stroke = Stroke::new(1.5, Color32::from_rgb(60, 60, 60));
            match grip {
                PlaneGrip::Move => painter.rect(Rect::from_center_size(s, egui::vec2(11.0, 11.0)), 2.0, fill, stroke, egui::StrokeKind::Outside),
                PlaneGrip::Distance => {
                    // On a stalk out of the middle of the sheet.
                    if let Some((c, _)) = centre {
                        painter.line_segment([c, s], Stroke::new(2.0, PLANE_MARK));
                    }
                    painter.circle(s, 6.0, fill, stroke)
                }
                _ => painter.circle(s, 4.5, fill, stroke),
            };
            self.plane_grips_3d.push((s, grip, cab.view(at), z));
        }
    }
}

/// The form of internal separation of a cabinet and the number of compartments its
/// partitions and barriers divide it into.
fn separation_row(ui: &mut egui::Ui, e: &mut panel::Enclosure) {
    use panel::separation::Separation;
    let title = |f: Option<Separation>| f.map_or_else(|| tr("Not declared").to_string(), |f| f.title());
    ui.horizontal(|ui| {
        ui.label(tr("Internal separation"));
        let mut form = e.separation;
        egui::ComboBox::from_id_salt("separation").selected_text(title(form)).show_ui(ui, |ui| {
            ui.selectable_value(&mut form, None, title(None));
            for f in Separation::ALL {
                ui.selectable_value(&mut form, Some(f), title(Some(f))).on_hover_text(f.description());
            }
        })
        .response
        .on_hover_text(tr("Form of internal separation (IEC 61439-2): which parts the partitions and barriers have to keep in different compartments; the check Internal separation verifies it"));
        if form != e.separation {
            e.separation = form;
        }
        let n = panel::separation::compartments(e).count;
        ui.weak(tr_fmt!("Compartments: {}", n));
    });
}

/// Title of the button that adds a plane of a kind.
fn new_title(kind: PlaneKind) -> &'static str {
    match kind {
        PlaneKind::Plate => tr("New plate on stand-offs"),
        PlaneKind::Partition => tr("New partition"),
        PlaneKind::SwingFrame => tr("New swing frame"),
        PlaneKind::Barrier => tr("New barrier"),
    }
}

impl PanelUi {
    /// Adds a plane of `kind` to the cabinet shown and shows its front: a plate
    /// parallel to the face shown (where a plane can be parallel to it), a partition
    /// parallel to the wall shown, otherwise to the left side.
    pub fn add_plane(&mut self, prj: &mut Project, kind: PlaneKind) -> Option<u64> {
        let ei = self.enclosure_index(prj)?;
        let e = &prj.layout.enclosures[ei];
        match panel::add_plane(prj, ei, panel::default_plane(e, kind, self.plane_base(kind))) {
            Ok(id) => {
                self.front_face(Face::Plane(id, 0), false);
                self.status = tr_fmt!("{} added", prj.layout.enclosures[ei].face_title(Face::Plane(id, 0)));
                Some(id)
            }
            Err(msg) => {
                self.status = msg;
                None
            }
        }
    }

    /// The face a new plane of `kind` is parallel to: a plate parallel to the face shown (where a plane can be
    /// parallel to it), a partition parallel to the wall shown, otherwise to the left side.
    fn plane_base(&self, kind: PlaneKind) -> Face {
        match (kind, self.face) {
            (PlaneKind::Partition, f) if f != Face::Plate && PLANE_BASES.contains(&f) => f,
            (PlaneKind::Partition, _) => Face::Left,
            (PlaneKind::Barrier, f) if PLANE_BASES.contains(&f) => f,
            (PlaneKind::Plate, f) if PLANE_BASES.contains(&f) => f,
            _ => Face::Plate,
        }
    }

    /// Removes a plane of the cabinet shown with what is mounted on it; the mounting
    /// plate is shown where one of its sides was.
    pub fn remove_plane(&mut self, prj: &mut Project, id: u64) {
        let Some(ei) = self.enclosure_index(prj) else { return };
        let e = &mut prj.layout.enclosures[ei];
        let name = panel::plane(e, id).map(|pl| pl.name.clone()).unwrap_or_default();
        if panel::remove_plane(e, id) {
            if matches!(self.face, Face::Plane(shown, _) if shown == id) {
                self.show_face(Face::Plate, false);
            }
            self.selection.retain(|s| prj.layout.enclosures[ei].item(*s).is_some());
            self.status = tr_fmt!("{} removed", name);
        }
    }

    /// The mounting planes of the cabinet shown (Layout space › View › Mounting
    /// planes): their sides to show, and new planes.
    pub fn planes_menu(&mut self, ui: &mut egui::Ui, prj: &Project) -> Option<MenuWrite> {
        let Some(ei) = self.enclosure_index(prj).filter(|&i| !prj.layout.enclosures[i].is_room() && !prj.layout.enclosures[i].is_assembly()) else {
            ui.weak(tr("Choose a cabinet first: mounting planes divide its inside."));
            return None;
        };
        let mut write = None;
        let e = &prj.layout.enclosures[ei];
        for f in panel::plane_faces(e) {
            if ui.selectable_label(self.face == f && self.view == View::Front, e.face_title(f)).clicked() {
                self.front_face(f, false);
                ui.close();
            }
        }
        if !e.planes.is_empty() {
            ui.separator();
        }
        for kind in PlaneKind::ALL {
            if icons::text_button(ui, Icon::Plus, new_title(kind)).clicked() {
                write = Some(MenuWrite::AddPlane { enclosure: ei, kind, base: self.plane_base(kind) });
                ui.close();
            }
        }
        if let Some(pl) = panel::plane_of(&prj.layout.enclosures[ei], self.face) {
            ui.separator();
            if icons::text_button(ui, Icon::Delete, &tr_fmt!("Remove {}", pl.name)).on_hover_text(tr("Removes the mounting plane with everything mounted on it")).clicked() {
                write = Some(MenuWrite::RemovePlane { enclosure: ei, id: pl.id, name: pl.name.clone() });
                ui.close();
            }
        }
        write
    }

    /// The mounting planes among the properties of cabinet `ei`: name, kind, place,
    /// size and parts of each, its sides to show, and new planes.
    #[allow(clippy::too_many_lines)]
    pub(super) fn planes_section(&mut self, ui: &mut egui::Ui, prj: &mut Project, ei: usize) {
        let e = &prj.layout.enclosures[ei];
        if e.is_room() || e.is_assembly() {
            return;
        }
        egui::CollapsingHeader::new(tr("Mounting planes")).id_salt("planes").show(ui, |ui| {
            separation_row(ui, &mut prj.layout.enclosures[ei]);
            let mut remove = None;
            let mut show = None;
            for k in 0..prj.layout.enclosures[ei].planes.len() {
                let e = &prj.layout.enclosures[ei];
                let before = e.planes[k].clone();
                let mut pl = before.clone();
                let sides = [0, 1].map(|s| (Face::Plane(pl.id, s), e.face_title(Face::Plane(pl.id, s))));
                let (bw, bh) = e.face_size(pl.base);
                let room = e.face_room(pl.base);
                ui.push_id(pl.id, |ui| {
                    egui::Grid::new("plane").num_columns(2).show(ui, |ui| {
                        ui.label(tr("Name"));
                        ui.text_edit_singleline(&mut pl.name);
                        ui.end_row();
                        ui.label(tr("Kind"));
                        egui::ComboBox::from_id_salt("kind").selected_text(pl.kind.title()).show_ui(ui, |ui| {
                            for kind in PlaneKind::ALL {
                                ui.selectable_value(&mut pl.kind, kind, kind.title());
                            }
                        });
                        ui.end_row();
                        ui.label(tr("Parallel to"));
                        ui.add_enabled_ui(pl.kind != PlaneKind::SwingFrame, |ui| {
                            egui::ComboBox::from_id_salt("base").selected_text(pl.base.title()).show_ui(ui, |ui| {
                                for f in PLANE_BASES {
                                    ui.selectable_value(&mut pl.base, f, f.title());
                                }
                            });
                        })
                        .response
                        .on_hover_text(tr("The face of the cabinet the sheet is parallel to: its place and its distance are measured on and from that face"));
                        ui.end_row();
                        ui.label(tr("Left / top edge"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut pl.x).speed(1.0).range(-50.0..=bw.max(10.0)).clamp_existing_to_range(false).suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut pl.y).speed(1.0).range(-50.0..=bh.max(10.0)).clamp_existing_to_range(false).suffix(" mm"));
                        });
                        ui.end_row();
                        ui.label(tr("Width × height"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut pl.w).speed(1.0).range(10.0..=5000.0).clamp_existing_to_range(false));
                            ui.add(egui::DragValue::new(&mut pl.h).speed(1.0).range(10.0..=5000.0).clamp_existing_to_range(false));
                        });
                        ui.end_row();
                        ui.label(tr("Distance"));
                        ui.add(egui::DragValue::new(&mut pl.distance).speed(1.0).range(0.0..=(room + before.distance).max(10.0)).clamp_existing_to_range(false).suffix(" mm"))
                            .on_hover_text(tr("Distance of the sheet from the face it is parallel to: the length of the stand-offs of a plate"));
                        ui.end_row();
                        ui.label(tr("Thickness"));
                        ui.add(egui::DragValue::new(&mut pl.thickness).speed(0.1).range(0.5..=50.0).clamp_existing_to_range(false).suffix(" mm"));
                        ui.end_row();
                        ui.label(tr("Part"));
                        ui.text_edit_singleline(&mut pl.part);
                        ui.end_row();
                        if pl.kind == PlaneKind::Plate {
                            ui.label(tr("Stand-offs"));
                            ui.horizontal(|ui| {
                                let auto = openecraft_core::parts::mechanics::plate_standoff_number(pl.distance).unwrap_or_default();
                                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut pl.standoff, 110.0).hint_text(auto))
                                    .on_hover_text(tr("Part number of the stand-offs for the bill of materials; empty: the stand-off of the catalog as long as the distance"));
                                ui.weak(format!("{} ×", panel::standoff_points(&pl).len()));
                            });
                            ui.end_row();
                        }
                        if pl.kind == PlaneKind::SwingFrame {
                            ui.label(tr("Hinge"));
                            ui.horizontal(|ui| {
                                for (hinge, title) in [(DoorHinge::Left, tr("Left")), (DoorHinge::Right, tr("Right"))] {
                                    ui.selectable_value(&mut pl.hinge, hinge, title);
                                }
                            })
                            .response
                            .on_hover_text(tr("Edge the swing frame is hinged at, seen from the front: its wires cross to the cabinet there"));
                            ui.end_row();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (face, title) in &sides {
                            if ui.selectable_label(self.face == *face && self.view == View::Front, title).clicked() {
                                show = Some(*face);
                            }
                        }
                        if icons::button(ui, Icon::Delete, tr("Remove the mounting plane with everything mounted on it")).clicked() {
                            remove = Some(pl.id);
                        }
                    });
                });
                ui.separator();
                // A name the cabinet has not: an empty or a taken one stays as it was.
                let e = &mut prj.layout.enclosures[ei];
                if pl.name.trim().is_empty() || e.planes.iter().any(|x| x.id != pl.id && x.name == pl.name) {
                    pl.name = before.name.clone();
                }
                panel::normalize_plane(&mut pl);
                if pl != before {
                    e.planes[k] = pl;
                    panel::apply_anchors(e);
                }
            }
            ui.horizontal_wrapped(|ui| {
                for kind in PlaneKind::ALL {
                    if icons::text_button(ui, Icon::Plus, new_title(kind)).clicked() {
                        self.add_plane(prj, kind);
                    }
                }
            });
            if let Some(face) = show {
                self.front_face(face, false);
            }
            if let Some(id) = remove {
                self.remove_plane(prj, id);
            }
        });
    }
}
