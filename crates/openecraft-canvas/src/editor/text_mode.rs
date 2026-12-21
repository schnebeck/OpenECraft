//! Text mode (Edit › Text mode): every text field of the symbols and wires selected when it
//! begins is shown with a dashed frame, an empty one with its name; with nothing selected it
//! does not begin. A click gives a field a handle: it is dragged on the grid (free with Alt), turned by
//! its turning handle (steps of 15° with Shift), its box made wider or narrower by its side
//! grips (the text wraps at it), and formatted in the bar below it; Ctrl-click or a frame
//! gives several fields a handle, which move together, Ctrl-click on another symbol or wire
//! shows its fields too; the arrow keys move them so that the
//! baseline of their first line lands on the next grid line (Alt: by 0.1 mm). A click into an empty field, or a
//! double-click on a field, types its text in place. Tab and Shift+Tab move the handle to the
//! next and the previous field in reading order. Esc, or a click beside every field, ends the
//! mode. The fields are those of `openecraft_core::text_fields`, which keeps the changes in the
//! project, so that every export draws them.

use super::*;
use openecraft_core::render::CoreLabel;

/// The handles of the single field with a handle: the turning handle (its foot, its knob on
/// the screen and the middle it turns about) and the side grips (on the screen, and whether
/// it is the one at the end of the text).
pub(super) struct FieldHandles {
    pub handle: PropHandle,
    pub turn: Option<(Pos2, Pos2, P)>,
    pub grips: Vec<(Pos2, bool)>,
}

impl Editor {
    /// Switches text mode on for the symbols and wires selected, or off; on, the Select tool is
    /// taken. False when it cannot begin: nothing is selected.
    pub fn set_text_mode(&mut self, on: bool) -> bool {
        if on && self.selection.is_empty() {
            return false;
        }
        if on && self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        }
        self.text_mode = on;
        self.text_active.clear();
        self.text_owners = if on { self.selection.clone() } else { BTreeSet::new() };
        if !on {
            self.text_fields.clear();
        }
        true
    }

    /// The text fields shown in text mode: those of the symbols and wires selected when it began.
    pub(super) fn update_text_fields(&mut self, prj: &Project, idx: &Index, an: &Analysis, page_i: usize) {
        if self.tool != Tool::Select {
            self.set_text_mode(false);
            return;
        }
        let owners = self.text_owners.clone();
        // The core texts where their galleys are drawn.
        let cores: Vec<CoreLabel> = self
            .core_labels
            .iter()
            .map(|l| {
                let mut l = l.clone();
                if let Some((_, _, r)) = self.core_label_hits.iter().find(|(id, w, _)| *id == l.wire && *w == l.which) {
                    l.bounds = *r;
                }
                l
            })
            .collect();
        self.text_fields = text_fields::fields(prj, idx, (&an.netlist, &an.open), page_i, &owners, &cores);
        let fields = &self.text_fields;
        self.text_active.retain(|h| fields.iter().any(|f| f.owner == h.0 && f.key == h.1));
    }

    fn field_of(&self, h: PropHandle) -> Option<&TextField> {
        self.text_fields.iter().find(|f| f.owner == h.0 && f.key == h.1)
    }

    /// The text field under `q` (world): the one with a handle first.
    pub(super) fn text_field_at(&self, q: P) -> Option<PropHandle> {
        let tol = (2. / self.zoom).max(0.3);
        let hit = |f: &&TextField| in_corners(&f.corners, q, tol);
        let active = self.text_fields.iter().filter(|f| self.text_active.contains(&PropHandle(f.owner, f.key))).find(hit);
        active.or_else(|| self.text_fields.iter().rev().find(hit)).map(|f| PropHandle(f.owner, f.key))
    }

    /// The turning handle and the side grips of the single field with a handle, where the
    /// form the project keeps it in has an angle and a box width.
    pub(super) fn field_handles(&self, prj: &Project, page_i: usize, rect: Rect) -> Option<FieldHandles> {
        let [h] = self.text_active[..] else { return None };
        let f = self.field_of(h)?;
        let format = text_fields::format_of(prj, page_i, h.0, h.1);
        let c = f.corners.map(|q| self.w2s(rect, q));
        let turn = format.angle.map(|_| {
            let foot = c[0] + (c[1] - c[0]) / 2.0;
            let up = (c[0] - c[3]).normalized();
            let up = if up.is_finite() && up != Vec2::ZERO { up } else { vec2(0.0, -1.0) };
            (foot, foot + up * TURN_HANDLE, f.bounds.center())
        });
        let grips = if format.width.is_some() { vec![(c[0] + (c[3] - c[0]) / 2.0, false), (c[1] + (c[2] - c[1]) / 2.0, true)] } else { Vec::new() };
        Some(FieldHandles { handle: h, turn, grips })
    }

    /// The mouse in text mode on a page that can be changed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_mouse(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, idx: &Index, page_i: usize, rect: Rect, world: Option<P>, out: &mut CanvasOutput) {
        let (ctrl, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.alt));
        let grip_size = crate::env::grip_size().max(6.0);
        let handles = self.field_handles(prj, page_i, rect);
        let on_handle = |at: Pos2| {
            handles.as_ref().is_some_and(|h| h.turn.is_some_and(|(_, knob, _)| knob.distance(at) <= TURN_HANDLE_HIT) || h.grips.iter().any(|(g, _)| g.distance(at) <= grip_size))
        };
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let ow = self.s2w(rect, origin);
            let turn = handles.as_ref().and_then(|h| h.turn.filter(|(_, knob, _)| knob.distance(origin) <= TURN_HANDLE_HIT).map(|(_, _, pivot)| (h.handle, pivot)));
            let grip = handles.as_ref().and_then(|h| h.grips.iter().find(|(g, _)| g.distance(origin) <= grip_size).map(|(_, right)| (h.handle, *right)));
            if let Some((handle, pivot)) = turn {
                let from = text_fields::format_of(prj, page_i, handle.0, handle.1).angle.unwrap_or(0.0);
                self.drag = Drag::FieldTurn { handle, pivot, start: direction(pivot, ow), from, last: from };
            } else if let Some((handle, right)) = grip {
                let Some(f) = self.field_of(handle) else { return };
                let (c0, c1) = (f.corners[0], f.corners[1]);
                let width = c0.dist(c1);
                let angle = text_fields::format_of(prj, page_i, handle.0, handle.1).angle.unwrap_or(0.0);
                let dir = if width > 0.01 { (c1 - c0) * (1.0 / width) } else { openecraft_core::text::rotate(p(1.0, 0.0), angle) };
                let origin = text_fields::origin(prj, idx, page_i, handle.0, handle.1, &self.core_labels);
                self.drag = Drag::FieldWidth { handle, origin, fixed: if right { c0 } else { c1 }, dir, right, width, last: width };
            } else if let Some(h) = self.text_field_at(ow) {
                if !self.text_active.contains(&h) {
                    if !ctrl {
                        self.text_active.clear();
                    }
                    self.text_active.push(h);
                }
                let moving = self.text_active.iter().map(|h| (*h, text_fields::origin(prj, idx, page_i, h.0, h.1, &self.core_labels))).collect();
                self.drag = Drag::Prop { moving, start: ow, last: None, step: if alt { 0.0 } else { self.grid } };
            } else {
                self.drag = Drag::Box { start: origin };
            }
        }
        if ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            self.drag_step(ui, prj, idx, page_i, world);
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            let ended = std::mem::replace(&mut self.drag, Drag::None);
            if let Drag::Prop { moving, last: Some(_), .. } = &ended {
                self.reattach_labels(prj, page_i, moving);
            }
            if let Drag::Box { start } = ended {
                if let Some(end) = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.hover_pos())) {
                    let sel = R::from_points(self.s2w(rect, start), self.s2w(rect, end));
                    if !ctrl {
                        self.text_active.clear();
                    }
                    for f in self.text_fields.iter().filter(|f| box_selects(sel, end.x < start.x, f.bounds)) {
                        let h = PropHandle(f.owner, f.key);
                        if !self.text_active.contains(&h) {
                            self.text_active.push(h);
                        }
                    }
                }
            }
        }
        if resp.clicked_by(PointerButton::Primary) {
            let at = resp.interact_pointer_pos();
            if let (Some(w), false) = (world, at.is_some_and(on_handle)) {
                match self.text_field_at(w) {
                    Some(h) if ctrl => {
                        if let Some(k) = self.text_active.iter().position(|a| *a == h) {
                            self.text_active.remove(k);
                        } else {
                            self.text_active.push(h);
                        }
                    }
                    Some(h) => {
                        self.text_active = vec![h];
                        // An empty field takes text where it is clicked.
                        if self.field_of(h).is_some_and(|f| f.empty) {
                            self.edit_field_in_place(prj, page_i, h.0, h.1);
                        }
                    }
                    None if ctrl => {
                        // Ctrl-click on another symbol or wire: its fields are shown too.
                        let page = &prj.pages[page_i];
                        if let Some(id) = self.hit_for_action(prj, page_i, w).filter(|id| page.symbols.iter().any(|s| s.id == *id) || page.wires.iter().any(|x| x.id == *id)) {
                            self.selection.insert(id);
                            self.text_owners.insert(id);
                        }
                    }
                    None => {
                        // Beside every field: text mode ends and the click selects as usual.
                        self.set_text_mode(false);
                        self.select_at(prj, page_i, w, false);
                    }
                }
            }
        }
        if self.gestures.double_clicked(MouseAction::OpenProperties, resp, ui.input(|i| i.modifiers)) {
            if let Some(h) = world.and_then(|w| self.text_field_at(w)) {
                self.text_active = vec![h];
                if !self.edit_field_in_place(prj, page_i, h.0, h.1) {
                    out.message = Some(tr("This text cannot be typed into").to_string());
                }
            }
        }
        if world.is_some_and(|w| self.text_field_at(w).is_some()) && matches!(self.drag, Drag::None) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    /// Tab and Shift+Tab: the handle goes to the next and the previous field in reading order.
    /// True when Tab was pressed.
    pub(super) fn text_tab(&mut self, ui: &egui::Ui) -> bool {
        // Read from the events: egui moves its focus by Tab as well.
        let tab = ui.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => Some(modifiers.shift),
            _ => None,
        }));
        let (next, back) = (tab == Some(false), tab == Some(true));
        if (next || back) && !self.text_fields.is_empty() {
            let n = self.text_fields.len();
            let at = self.text_active.last().and_then(|h| self.text_fields.iter().position(|f| f.owner == h.0 && f.key == h.1));
            let k = match (at, next) {
                (Some(k), true) => (k + 1) % n,
                (Some(k), false) => (k + n - 1) % n,
                (None, true) => 0,
                (None, false) => n - 1,
            };
            let f = &self.text_fields[k];
            self.text_active = vec![PropHandle(f.owner, f.key)];
        }
        next || back
    }

    /// Draws the frames of the fields of text mode, the names of the empty ones and the
    /// handles of the field with a handle.
    pub(super) fn draw_text_fields(&self, painter: &Painter, rect: Rect, pal: &Palette, prj: &Project, page_i: usize, world: Option<P>) {
        let painter = painter.with_clip_rect(rect);
        let tol = (2. / self.zoom).max(0.3);
        for f in &self.text_fields {
            let c = f.corners.map(|q| self.w2s(rect, q));
            let active = self.text_active.contains(&PropHandle(f.owner, f.key));
            let hover = world.is_some_and(|q| in_corners(&f.corners, q, tol));
            let color = if active { pal.selected } else if hover { pal.selected.gamma_multiply(0.7) } else { pal.frame };
            if active {
                painter.add(EShape::closed_line(c.to_vec(), Stroke::new(1.5, color)));
            } else {
                painter.extend(EShape::dashed_line(&[c[0], c[1], c[2], c[3], c[0]], Stroke::new(1.0, color), 4.0, 3.0));
            }
            let height = (c[3] - c[0]).length();
            if f.empty {
                let size = (height * 0.6).clamp(8.0, 12.0);
                let middle = c[0] + (c[2] - c[0]) / 2.0;
                painter.text(middle, Align2::CENTER_CENTER, &f.name, FontId::proportional(size), pal.frame);
            } else if active || hover {
                let up = (c[0] - c[3]).normalized();
                let at = if up.y < -0.5 { c[0] } else { pos2(c[0].x.min(c[3].x), c[0].y.min(c[1].y).min(c[2].y).min(c[3].y)) };
                painter.text(at + vec2(0.0, -2.0), Align2::LEFT_BOTTOM, &f.name, FontId::proportional(10.0), pal.frame);
            }
        }
        let Some(h) = self.field_handles(prj, page_i, rect) else { return };
        if let Some((foot, knob, _)) = h.turn {
            let on = matches!(self.drag, Drag::FieldTurn { .. }) || world.is_some_and(|w| self.w2s(rect, w).distance(knob) <= TURN_HANDLE_HIT);
            painter.line_segment([foot, knob], Stroke::new(1.0, pal.selected));
            painter.circle(knob, if on { 6.5 } else { 5.0 }, if on { pal.selected } else { pal.canvas }, Stroke::new(1.5, pal.selected));
            if let Drag::FieldTurn { last, .. } = &self.drag {
                let text = painter.layout_no_wrap(format!("{:.0}°", last), FontId::proportional(12.0), pal.selected);
                let at = knob + vec2(12.0, -18.0);
                painter.rect_filled(Rect::from_min_size(at, text.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.85));
                painter.galley(at, text, pal.selected);
            }
        }
        let grip = crate::env::grip_size();
        for (g, _) in h.grips {
            let r = Rect::from_center_size(g, vec2(grip, grip));
            painter.rect_filled(r, 0.0, pal.canvas);
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Inside);
        }
    }

    /// The format bar below the fields with a handle: height, style, alignment, angle, layer
    /// and box width, as far as the form the project keeps a field in has them, and Reset,
    /// which takes the fields back to their automatic places. A change applies to every field
    /// with a handle.
    pub(super) fn format_bar(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, rect: Rect) {
        let Some(first) = self.text_active.first().copied() else { return };
        let Some(field) = self.field_of(first).cloned() else { return };
        let before = text_fields::format_of(prj, page_i, first.0, first.1);
        let mut f = before.clone();
        let layers: Vec<String> = prj.layers.iter().map(|l| l.name.clone()).collect();
        // Below the fields, clear of their turning handle above them.
        let corners = || self.text_active.iter().filter_map(|h| self.field_of(*h)).flat_map(|f| f.corners).map(|q| self.w2s(rect, q));
        let left = corners().map(|q| q.x).fold(f32::MAX, f32::min);
        let bottom = corners().map(|q| q.y).fold(f32::MIN, f32::max);
        let at = pos2(left.max(rect.left() + 4.0), (bottom + 12.0).min(rect.bottom() - 40.0));
        let mut reset = false;
        egui::Area::new(egui::Id::unique("text_mode_format_bar")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&field.name).weak());
                    if self.text_active.len() > 1 {
                        ui.label(egui::RichText::new(format!("+{}", self.text_active.len() - 1)).weak());
                    }
                    if let Some(v) = &mut f.size {
                        ui.add(egui::DragValue::new(v).speed(0.05).range(0.5..=50.0).suffix(" mm")).on_hover_text(tr("Text height in mm"));
                    }
                    if let Some(b) = &mut f.bold {
                        ui.toggle_value(b, tr("Bold"));
                    }
                    if let Some(i) = &mut f.italic {
                        ui.toggle_value(i, tr("Italic"));
                    }
                    if let Some(a) = &mut f.anchor {
                        ui.selectable_value(a, Anchor::Left, tr("Left"));
                        ui.selectable_value(a, Anchor::Center, tr("Centre"));
                        ui.selectable_value(a, Anchor::Right, tr("Right"));
                    }
                    if let Some(v) = &mut f.angle {
                        ui.add(egui::DragValue::new(v).speed(1.0).range(-180.0..=180.0).suffix("°")).on_hover_text(tr("Angle"));
                    }
                    if let Some(l) = &mut f.layer {
                        let shown = if l.is_empty() { tr("(default)").to_string() } else { l.clone() };
                        egui::ComboBox::from_id_salt("text_mode_layer").selected_text(shown).show_ui(ui, |ui| {
                            ui.selectable_value(l, String::new(), tr("(default)"));
                            for n in layers.iter().filter(|n| !n.is_empty()) {
                                ui.selectable_value(l, n.clone(), n);
                            }
                        });
                    }
                    if let Some(v) = &mut f.width {
                        ui.add(egui::DragValue::new(v).speed(0.2).range(0.0..=500.0).suffix(" mm")).on_hover_text(tr("Box width; the text wraps at it (0: as wide as the text)"));
                    }
                    reset = ui.button(tr("Reset")).on_hover_text(tr("Back to the automatic place and settings")).clicked();
                });
            });
        });
        if reset {
            let handles = self.text_active.clone();
            let prj = prj.write_page(page_i);
            for h in handles {
                text_fields::reset(prj, page_i, h.0, h.1);
            }
            return;
        }
        if f != before {
            let changed = text_fields::Format {
                size: f.size.filter(|_| f.size != before.size),
                bold: f.bold.filter(|_| f.bold != before.bold),
                italic: f.italic.filter(|_| f.italic != before.italic),
                anchor: f.anchor.filter(|_| f.anchor != before.anchor),
                angle: f.angle.filter(|_| f.angle != before.angle),
                layer: f.layer.clone().filter(|_| f.layer != before.layer),
                width: f.width.filter(|_| f.width != before.width),
            };
            let handles = self.text_active.clone();
            let prj = prj.write_page(page_i);
            for h in handles {
                text_fields::set_format(prj, page_i, h.0, h.1, &changed);
            }
        }
    }
}

/// The point of the segment `a`–`b` nearest to `q`.
fn nearest_on(a: P, b: P, q: P) -> P {
    let ab = b - a;
    let l2 = ab.x * ab.x + ab.y * ab.y;
    let t = if l2 > 0.0 { (((q - a).x * ab.x + (q - a).y * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
    a + ab * t
}

/// The point of the outline `corners` nearest to `q`.
fn nearest_on_outline(corners: &[P; 4], q: P) -> P {
    (0..4).map(|i| nearest_on(corners[i], corners[(i + 1) % 4], q)).min_by(|a, b| a.dist(q).total_cmp(&b.dist(q))).unwrap_or(corners[0])
}

impl Editor {
    /// While texts are dragged: a line from each to what it belongs to, from the nearest point
    /// of its frame to the nearest point of its symbol, to the middle of the straight wire of its
    /// connection a placed label goes to ([`text_fields::label_segment`]), to the crossing of the wire with its cable definition line for a core text, or
    /// to the nearest point of that line for the cable tag.
    pub(super) fn drag_anchor_lines(&self, prj: &Project, idx: &Index, an: &Analysis, page_i: usize) -> Vec<(P, P)> {
        let Drag::Prop { moving, .. } = &self.drag else { return Vec::new() };
        let page = &prj.pages[page_i];
        let owners: BTreeSet<u64> = moving.iter().map(|(h, _)| h.0).collect();
        let computed;
        let fields = if self.text_mode {
            &self.text_fields
        } else {
            computed = text_fields::fields(prj, idx, (&an.netlist, &an.open), page_i, &owners, &self.core_labels);
            &computed
        };
        let mut out = Vec::new();
        for (h, _) in moving {
            let Some(f) = fields.iter().find(|f| f.owner == h.0 && f.key == h.1) else { continue };
            let middle = f.bounds.center();
            let target = if let Some(s) = page.symbols.iter().find(|s| s.id == h.0) {
                let b = prj.symbol(&s.sym).map_or(R::from_points(s.pos, s.pos), |d| s.bounds(&d));
                p(middle.x.clamp(b.min.x, b.max.x), middle.y.clamp(b.min.y, b.max.y))
            } else if let Some(w) = page.wires.iter().find(|w| w.id == h.0) {
                // The core where it crosses its cable definition line, the cable tag on that line.
                let crossing = w.point_at(cabledef::core_position(page, w));
                match h.1 {
                    // The middle of the straight wire of the connection the label goes to when dropped.
                    FieldKey::Label(i) => w.labels.get(i).and_then(|l| text_fields::label_segment(prj, page_i, w.id, l.position(w))).map_or(w.a, |(_, mid)| mid),
                    FieldKey::Core(render::CoreText::Cable) => page
                        .cable_defs
                        .iter()
                        .filter(|d| d.cable == w.cable && cabledef::wire_crossing(w, d.a, d.b).is_some())
                        .map(|d| nearest_on(d.a, d.b, middle))
                        .min_by(|a, b| a.dist(middle).total_cmp(&b.dist(middle)))
                        .unwrap_or(crossing),
                    _ => crossing,
                }
            } else {
                continue;
            };
            out.push((nearest_on_outline(&f.corners, target), target));
        }
        out
    }
}

impl Editor {
    /// At the end of a drag of texts: every placed wire label among them goes to the middle of
    /// the straight wire of its connection nearest to where it was dropped
    /// ([`text_fields::reattach_label`]); the handles and the selection follow it.
    pub(super) fn reattach_labels(&mut self, prj: &mut CopyOnWrite<'_>, page_i: usize, moving: &[(PropHandle, text_fields::Origin)]) {
        let mut labels: Vec<(u64, usize)> = moving.iter().filter_map(|(h, _)| if let FieldKey::Label(i) = h.1 { Some((h.0, i)) } else { None }).collect();
        // The highest index of a wire first: taking a label away does not shift the others still to come.
        labels.sort_by_key(|l| std::cmp::Reverse(l.1));
        for (wire, i) in labels {
            let page = &prj.pages[page_i];
            let Some(w) = page.wires.iter().find(|w| w.id == wire) else { continue };
            let Some(at) = w.labels.get(i).map(|l| l.position(w)) else { continue };
            let Some((target, mid)) = text_fields::label_segment(prj, page_i, wire, at) else { continue };
            if target == wire && w.labels[i].along == 0.5 && w.labels[i].offset == at - mid {
                continue;
            }
            let Some((to, k)) = text_fields::reattach_label(prj.write_page(page_i), page_i, wire, i) else { continue };
            for a in &mut self.text_active {
                match a.1 {
                    FieldKey::Label(j) if a.0 == wire && j == i => *a = PropHandle(to, FieldKey::Label(k)),
                    FieldKey::Label(j) if a.0 == wire && j > i && to != wire => *a = PropHandle(wire, FieldKey::Label(j - 1)),
                    _ => {}
                }
            }
            if to != wire {
                if self.text_mode {
                    self.text_owners.insert(to);
                    self.selection.insert(to);
                } else if self.selection.remove(&wire) {
                    self.selection.insert(to);
                }
            }
        }
    }
}

/// The next grid line of `grid` after `v` in the direction `sign` (-1 or 1), never `v` itself.
fn next_line(v: f32, grid: f32, sign: f32) -> f32 {
    let k = v / grid;
    if sign < 0.0 { (k - 1e-3).floor() * grid } else { (k + 1e-3).ceil() * grid }
}

impl Editor {
    /// The arrow keys in text mode: the fields with a handle move together so that the baseline
    /// of the first line of the first of them lands on the next grid line in that direction;
    /// with Alt by 0.1 mm without the grid. Every key press is an edit of its own.
    pub(super) fn text_arrows(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, idx: &Index, page_i: usize) {
        let Some(first) = self.text_active.first().and_then(|h| self.field_of(*h)) else { return };
        let pressed: Vec<(Key, bool)> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.shift && matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown) => Some((*key, modifiers.alt)),
                    _ => None,
                })
                .collect()
        });
        let mut at = first.baseline;
        let mut delta = P::default();
        for (key, alt) in pressed {
            let (axis_x, sign) = match key {
                Key::ArrowLeft => (true, -1.0),
                Key::ArrowRight => (true, 1.0),
                Key::ArrowUp => (false, -1.0),
                _ => (false, 1.0),
            };
            let v = if axis_x { at.x } else { at.y };
            let to = if alt { v + 0.1 * sign } else { next_line(v, self.grid, sign) };
            let step = if axis_x { p(to - v, 0.0) } else { p(0.0, to - v) };
            at = at + step;
            delta = delta + step;
        }
        if delta == P::default() {
            return;
        }
        let moving: Vec<(PropHandle, text_fields::Origin)> = self.text_active.iter().map(|h| (*h, text_fields::origin(prj, idx, page_i, h.0, h.1, &self.core_labels))).collect();
        let prj = prj.write_page(page_i);
        for (h, from) in moving {
            text_fields::place(prj, idx, page_i, h.0, h.1, from, delta);
        }
    }
}
