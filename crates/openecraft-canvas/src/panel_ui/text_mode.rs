//! Text mode in the front view of the panel layout (Edit › Text mode, or Text mode in the
//! context menu of the selection): the labels of the selected items (the tags of devices,
//! the cross-section and cut length of rails, ducts and busbars, the part numbers of
//! accessories) are shown with a dashed frame, an empty one with its name. It works as in the
//! schematic: a click gives a label a handle, Ctrl-click gives further ones a handle (or shows
//! the labels of a further item), a frame gives the labels inside it one; they are dragged on
//! the grid of the layout (free with Alt), moved by the arrow keys, turned by the turning
//! handle (steps of 15°, of 1° with Alt, as the handle of a symbol), given a box width by the side grips and formatted in the
//! bar below them, all of them together. Tab steps through them, Esc or a click beside them
//! ends the mode. The labels are those of `openecraft_core::text_fields::panel`.

use super::*;
use crate::text_frames::{self, TURN_HANDLE_HIT};
use openecraft_core::text_fields::{panel as labels, Format, TextField};

/// The state of text mode in the front view.
#[derive(Clone, Debug, Default)]
pub struct TextMode {
    /// Enclosure and face (and side of the door) it began on: another one ends it.
    at: (usize, Face, bool),
    /// The items whose labels are shown.
    owners: BTreeSet<u64>,
    /// Their labels as drawn this frame, in reading order.
    pub fields: Vec<TextField>,
    /// The items whose label has a handle; the last one shows the turning handle and grips.
    pub active: Vec<u64>,
    drag: Option<LabelDrag>,
    /// The labels as they were when the mode began, for Discard.
    snapshot: labels::LabelSnapshot,
}

/// A drag of text mode.
#[derive(Clone, Debug)]
enum LabelDrag {
    /// The labels with a handle, each from its place (from the middle of its item).
    Move { moving: Vec<(u64, P)>, start: P, last: Option<P>, step: f32 },
    /// The turning handle, turning as the handle of a symbol does ([`crate::handles::Turn`]):
    /// the angle of each label when it began, the angle given last to the one clicked last.
    Turn { pivot: P, turn: crate::handles::Turn, from: Vec<(u64, f32)>, last: f32 },
    /// A side grip of label `id`: its box width, the other side staying.
    Width { id: u64, origin: P, fixed: P, dir: P, right: bool, width: f32, last: f32 },
    /// A frame drawn on the screen from `start`.
    Frame { start: Pos2 },
}

/// The screen of the front view: plate coordinates to the screen and back.
#[derive(Clone, Copy)]
pub(super) struct View2d {
    origin: Pos2,
    zoom: f32,
    face: P,
    mirror: Option<f32>,
}

impl View2d {
    fn screen(self, q: P) -> Pos2 {
        let x = q.x + self.face.x;
        self.origin + vec2(self.mirror.map_or(x, |m| m - x), q.y + self.face.y) * self.zoom
    }

    fn plate(self, s: Pos2) -> P {
        let w = (s - self.origin) / self.zoom;
        p(self.mirror.map_or(w.x, |m| m - w.x) - self.face.x, w.y - self.face.y)
    }
}


/// `q` lies in the quadrilateral `c` (either way round) or within `tol` of its edges.
fn in_quad(c: &[Pos2; 4], q: Pos2, tol: f32) -> bool {
    let cross = |a: Pos2, b: Pos2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
    let s: Vec<f32> = (0..4).map(|i| cross(c[i], c[(i + 1) % 4])).collect();
    let inside = s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0);
    let near = |a: Pos2, b: Pos2| {
        let ab = b - a;
        let t = if ab.length_sq() > 0.0 { ((q - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        (a + ab * t).distance(q) <= tol
    };
    inside || (0..4).any(|i| near(c[i], c[(i + 1) % 4]))
}

fn snap_step(v: P, step: f32) -> P {
    if step > 0.0 { p((v.x / step).round() * step, (v.y / step).round() * step) } else { v }
}

impl PanelUi {
    /// Text mode is on.
    pub fn text_mode(&self) -> bool {
        self.text.is_some()
    }

    /// Switches text mode on for the selected items of the front view, or off. False when it
    /// cannot begin: nothing selected, or not the front view of an enclosure.
    pub fn set_text_mode(&mut self, prj: &Project, on: bool) -> bool {
        if !on {
            self.text = None;
            return true;
        }
        if self.selection.is_empty() || self.view != View::Front || self.site {
            return false;
        }
        let Some(ei) = Some(self.enclosure).filter(|ei| *ei < prj.layout.enclosures.len()) else { return false };
        self.set_tool(Tool::Select);
        let owners = self.selection.clone();
        let snapshot = labels::LabelSnapshot::take(prj, ei, &owners);
        self.text = Some(TextMode { at: (ei, self.face, self.door_inside), owners, snapshot, ..TextMode::default() });
        true
    }

    pub(super) fn view_2d(&self, rect: Rect, e: &Enclosure) -> View2d {
        View2d { origin: rect.min + self.offset, zoom: self.zoom, face: e.face_offset(self.face), mirror: self.mirror(e) }
    }

    /// The labels of text mode this frame; another enclosure, face or tool ends it.
    pub(super) fn update_text_fields(&mut self, prj: &Project, ei: usize) {
        let here = (ei, self.face, self.door_inside);
        let Some(t) = &mut self.text else { return };
        if t.at != here || self.tool != Tool::Select || self.view != View::Front || self.site {
            self.text = None;
            return;
        }
        t.snapshot.add(prj, ei, &t.owners);
        t.fields = labels::fields(prj, ei, self.face, self.door_inside, &t.owners);
        let ids: BTreeSet<u64> = t.fields.iter().map(|f| f.owner).collect();
        t.active.retain(|id| ids.contains(id));
    }

    fn field_of(&self, id: u64) -> Option<&TextField> {
        self.text.as_ref()?.fields.iter().find(|f| f.owner == id)
    }

    /// The label under the screen point `s`: one with a handle first.
    fn label_at(&self, v: &View2d, s: Pos2) -> Option<u64> {
        let t = self.text.as_ref()?;
        let hit = |f: &&TextField| in_quad(&f.corners.map(|q| v.screen(q)), s, 3.0);
        t.fields.iter().filter(|f| t.active.contains(&f.owner)).find(hit).or_else(|| t.fields.iter().rev().find(hit)).map(|f| f.owner)
    }

    /// The turning handle (foot, knob, middle on the plate) and the side grips of the label with a
    /// handle clicked last.
    #[allow(clippy::type_complexity)]
    fn label_handles(&self, v: &View2d) -> Option<(u64, (Pos2, Pos2, P), Vec<(Pos2, bool)>)> {
        let id = *self.text.as_ref()?.active.last()?;
        let f = self.field_of(id)?;
        let c = f.corners.map(|q| v.screen(q));
        let (foot, knob) = text_frames::turn_handle(c);
        Some((id, (foot, knob, f.bounds.center()), text_frames::side_grips(c)))
    }

    /// The mouse and the keys of text mode. `kb`: the keys reach the view.
    #[allow(clippy::too_many_lines)]
    pub(super) fn text_input(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, kb: bool) {
        let v = self.view_2d(rect, &prj.layout.enclosures[ei]);
        let (ctrl, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.alt));
        let grip_size = crate::env::grip_size().max(6.0);
        let handles = self.label_handles(&v);
        let on_handle = |s: Pos2| handles.as_ref().is_some_and(|(_, (_, knob, _), grips)| knob.distance(s) <= TURN_HANDLE_HIT || grips.iter().any(|(g, _)| g.distance(s) <= grip_size));
        let (face, inside) = (self.face, self.door_inside);
        if kb {
            if ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
                self.text = None;
                return;
            }
            self.text_keys(ui, prj, ei);
        }
        let Some(t) = &mut self.text else { return };
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let at = v.plate(origin);
            let turn = handles.as_ref().filter(|(_, (_, knob, _), _)| knob.distance(origin) <= TURN_HANDLE_HIT);
            let grip = handles.as_ref().and_then(|(id, _, grips)| grips.iter().find(|(g, _)| g.distance(origin) <= grip_size).map(|(_, right)| (*id, *right)));
            if let Some((_, (_, _, pivot), _)) = turn {
                let from = t.active.iter().map(|id| (*id, labels::format_of(prj, ei, face, inside, *id).angle.unwrap_or(0.0))).collect::<Vec<_>>();
                let last = from.last().map_or(0.0, |x| x.1);
                t.drag = Some(LabelDrag::Turn { pivot: *pivot, turn: crate::handles::Turn::new(*pivot, at), from, last });
            } else if let Some((id, right)) = grip {
                let f = t.fields.iter().find(|f| f.owner == id).cloned();
                if let Some(f) = f {
                    let (c0, c1) = (f.corners[0], f.corners[1]);
                    let width = c0.dist(c1);
                    let dir = if width > 0.01 { (c1 - c0) * (1.0 / width) } else { p(1.0, 0.0) };
                    let origin = labels::origin(prj, ei, face, inside, id);
                    t.drag = Some(LabelDrag::Width { id, origin, fixed: if right { c0 } else { c1 }, dir, right, width, last: width });
                }
            } else if let Some(id) = self.label_at(&v, origin) {
                let t = self.text.as_mut().unwrap();
                if !t.active.contains(&id) {
                    if !ctrl {
                        t.active.clear();
                    }
                    t.active.push(id);
                }
                let moving = t.active.iter().map(|id| (*id, labels::origin(prj, ei, face, inside, *id))).collect();
                t.drag = Some(LabelDrag::Move { moving, start: at, last: None, step: if alt { 0.0 } else { panel::SNAP } });
            } else {
                self.text.as_mut().unwrap().drag = Some(LabelDrag::Frame { start: origin });
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if let (true, Some(s)) = (ui.input(|i| i.pointer.button_down(PointerButton::Primary)), pointer) {
            self.label_drag_step(ui, prj, ei, v.plate(s));
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            let t = self.text.as_mut().unwrap();
            if let (Some(LabelDrag::Frame { start }), Some(end)) = (t.drag.take(), pointer) {
                let sel = Rect::from_two_pos(start, end);
                if !ctrl {
                    t.active.clear();
                }
                for f in &t.fields {
                    let r = Rect::from_points(&f.corners.map(|q| v.screen(q)));
                    if sel.contains_rect(r) && !t.active.contains(&f.owner) {
                        t.active.push(f.owner);
                    }
                }
            }
        }
        if resp.clicked_by(PointerButton::Primary) {
            if let Some(s) = resp.interact_pointer_pos().filter(|s| !on_handle(*s)) {
                let hit = self.label_at(&v, s);
                let t = self.text.as_mut().unwrap();
                match hit {
                    Some(id) if ctrl => {
                        if let Some(k) = t.active.iter().position(|a| *a == id) {
                            t.active.remove(k);
                        } else {
                            t.active.push(id);
                        }
                    }
                    // One of several with a handle: it shows the handles, the others keep theirs.
                    Some(id) if t.active.len() > 1 && t.active.contains(&id) => {
                        t.active.retain(|a| *a != id);
                        t.active.push(id);
                    }
                    Some(id) => t.active = vec![id],
                    None => {
                        let e = &prj.layout.enclosures[ei];
                        let item = item_at(e, face, inside, v.plate(s), 2.0 / self.zoom);
                        match item {
                            // Ctrl-click on a further item: its label is shown too.
                            Some(id) if ctrl => {
                                t.owners.insert(id);
                                self.selection.insert(id);
                            }
                            // Beside every label: text mode ends, the click selects as usual.
                            _ => {
                                self.text = None;
                                self.selection = item.into_iter().collect();
                            }
                        }
                    }
                }
            }
        }
        if let Some(s) = resp.hover_pos() {
            if self.label_at(&v, s).is_some() && self.text.as_ref().is_some_and(|t| t.drag.is_none()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if self.text.as_ref().is_some_and(|t| t.drag.as_ref().is_some_and(|d| !matches!(d, LabelDrag::Frame { .. }))) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    fn label_drag_step(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, w: P) {
        let Some(t) = &mut self.text else { return };
        let alt = ui.input(|i| i.modifiers.alt);
        match &mut t.drag {
            Some(LabelDrag::Move { moving, start, last, step }) => {
                let delta = snap_step(w - *start, *step);
                if *last != Some(delta) {
                    *last = Some(delta);
                    let prj = prj.write();
                    for (id, from) in moving.iter() {
                        labels::place(prj, ei, *id, *from, delta);
                    }
                }
            }
            Some(LabelDrag::Turn { pivot, turn, from, last }) => {
                // As the turning handle of a symbol: steps of 15°, of 1° with Alt held.
                let Some(&(_, primary)) = from.last() else { return };
                if let Some(by) = turn.to(alt, *pivot, w) {
                    *last = primary + by;
                    let prj = prj.write();
                    for (id, a) in from.iter() {
                        labels::set_format(prj, ei, *id, &Format { angle: Some(*a + by), ..Format::default() });
                    }
                }
            }
            Some(LabelDrag::Width { id, origin, fixed, dir, right, width, last }) => {
                let along = (w - *fixed).x * dir.x + (w - *fixed).y * dir.y;
                let to = (if *right { along } else { -along }).max(2.0);
                let to = if ui.input(|i| i.modifiers.alt) { (to * 10.0).round() / 10.0 } else { to.round() };
                if to != *last {
                    *last = to;
                    // The label is centred: its middle moves by half the change, the other side stays.
                    let shift = (to - *width) / 2.0 * if *right { 1.0 } else { -1.0 };
                    let (id, origin, dir) = (*id, *origin, *dir);
                    let others: Vec<u64> = t.active.iter().copied().filter(|a| *a != id).collect();
                    let prj = prj.write();
                    labels::set_format(prj, ei, id, &Format { width: Some(to), ..Format::default() });
                    labels::place(prj, ei, id, origin, dir * shift);
                    for o in others {
                        labels::set_format(prj, ei, o, &Format { width: Some(to), ..Format::default() });
                    }
                }
            }
            Some(LabelDrag::Frame { .. }) | None => {}
        }
        if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            t.drag = None;
        }
    }

    /// Tab and Shift+Tab step through the labels in reading order; the arrow keys move the
    /// labels with a handle so that the baseline of the first lands on the grid of the layout
    /// (Alt: by 0.1 mm).
    fn text_keys(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize) {
        let (face, inside) = (self.face, self.door_inside);
        let Some(t) = &mut self.text else { return };
        if let (Some(back), false) = (text_frames::tab_pressed(ui), t.fields.is_empty()) {
            let at = t.active.last().and_then(|id| t.fields.iter().position(|f| f.owner == *id));
            let k = text_frames::tab_step(at, t.fields.len(), back);
            t.active = vec![t.fields[k].owner];
            ui.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
        let Some(first) = t.active.last().and_then(|id| t.fields.iter().find(|f| f.owner == *id)) else { return };
        let delta = text_frames::arrow_delta(ui, first.baseline, panel::SNAP);
        if delta == P::default() {
            return;
        }
        let moving: Vec<(u64, P)> = t.active.iter().map(|id| (*id, labels::origin(prj, ei, face, inside, *id))).collect();
        let prj = prj.write();
        for (id, from) in moving {
            labels::place(prj, ei, id, from, delta);
        }
    }

    /// Draws text mode: the frames of the labels, the handles of the one clicked last, while
    /// labels are dragged a line from each to its item, and the format bar.
    pub(super) fn draw_text_mode(&mut self, ui: &egui::Ui, painter: &egui::Painter, pal: &Palette, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect) {
        let v = self.view_2d(rect, &prj.layout.enclosures[ei]);
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|s| rect.contains(*s));
        let hovered = hover.and_then(|s| self.label_at(&v, s));
        let handles = self.label_handles(&v);
        let Some(t) = &self.text else { return };
        let painter = painter.with_clip_rect(rect);
        for f in &t.fields {
            let corners = f.corners.map(|q| v.screen(q));
            let frame = text_frames::Frame { corners, name: &f.name, empty: f.empty, active: t.active.contains(&f.owner), hover: hovered == Some(f.owner) };
            text_frames::draw_frame(&painter, pal, &frame);
        }
        if let Some((_, (foot, knob, _), grips)) = &handles {
            let degrees = if let Some(LabelDrag::Turn { last, .. }) = &t.drag { Some(*last) } else { None };
            let on = degrees.is_some() || hover.is_some_and(|s| s.distance(*knob) <= TURN_HANDLE_HIT);
            text_frames::draw_handles(&painter, pal, Some((*foot, *knob)), on, degrees, grips);
        }
        if let Some(LabelDrag::Move { moving, .. }) = &t.drag {
            for (id, _) in moving {
                let (Some(f), Some(_)) = (t.fields.iter().find(|f| f.owner == *id), labels::item(prj, ei, *id)) else { continue };
                let middle = f.bounds.center();
                let Some(target) = labels::owner_point(prj, ei, *id, middle) else { continue };
                let from = text_frames::nearest_on_outline(&f.corners, target);
                let (a, b) = (v.screen(from), v.screen(target));
                painter.line_segment([a, b], Stroke::new(1.0, pal.selected));
                painter.circle_filled(b, 2.5, pal.selected);
            }
        }
        if t.drag.as_ref().is_some_and(|d| matches!(d, LabelDrag::Move { .. })) {
            return;
        }
        if let Some(LabelDrag::Frame { start }) = &t.drag {
            if let Some(s) = hover {
                painter.rect_stroke(Rect::from_two_pos(*start, s), 0.0, Stroke::new(1.0, pal.selected), egui::StrokeKind::Inside);
            }
            return;
        }
        self.label_format_bar(ui, prj, ei, rect, &v);
    }

    fn label_format_bar(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, v: &View2d) {
        let (face, inside) = (self.face, self.door_inside);
        let Some(t) = &self.text else { return };
        let Some(first) = t.active.last().and_then(|id| t.fields.iter().find(|f| f.owner == *id)) else { return };
        let before = text_frames::merged(t.active.iter().rev().map(|id| labels::format_of(prj, ei, face, inside, *id)));
        let corners: Vec<Pos2> = t.fields.iter().flat_map(|f| f.corners).map(|q| v.screen(q)).collect();
        let at = text_frames::bar_place(corners.iter().copied(), rect);
        let changed = t.active.iter().any(|id| t.snapshot.changed(prj, ei, *id));
        let bar = text_frames::format_bar(ui.ctx(), at, &first.name, t.active.len() - 1, &before, &[], changed);
        let (active, snapshot) = (t.active.clone(), t.snapshot.clone());
        if bar.discard {
            let prj = prj.write();
            for id in active {
                snapshot.discard(prj, ei, id);
            }
        } else if bar.reset {
            let prj = prj.write();
            for id in active {
                labels::reset(prj, ei, id);
            }
        } else if let Some(f) = bar.changed {
            let prj = prj.write();
            for id in active {
                labels::set_format(prj, ei, id, &f);
            }
        }
    }
}


#[cfg(test)]
mod tests;
