//! Text mode (Edit › Text mode) is switched on and off by the user: every text field of the
//! symbols and wires selected is shown with a dashed frame, an empty one with its name; a click
//! on another symbol or wire shows its fields instead, a click beside every object none. A click
//! on a field gives it a handle: it is dragged so that the baseline of its first line lands on
//! the grid of the page, turned with the text (free with Alt), turned by
//! its turning handle (steps of 15°, of 1° with Alt, as the handle of a symbol), its box made wider or narrower by its side
//! grips (the text wraps at it), and formatted in the bar below it; Ctrl-click or a frame
//! gives several fields a handle, which move together and turn as a group, Ctrl-click on another symbol or wire
//! shows its fields too and Ctrl+A gives every one shown a handle, the first text of the object
//! selected first going on the grid for all of them; the arrow keys move them so that the
//! baseline of their first line lands on the next grid line (Alt: by 0.1 mm). A click into an empty field, or a
//! double-click on a field, types its text in place. Tab and Shift+Tab move the handle to the
//! next and the previous field in reading order. Esc or the command ends the mode, as does
//! another tool. The fields are those of `openecraft_core::text_fields`, which keeps the changes in the
//! project, so that every export draws them.

use super::*;
use openecraft_core::render::CoreLabel;

/// The handles of the field with a handle clicked last: the turning handle (its foot, its knob on
/// the screen and the middle it turns about) and the side grips (on the screen, and whether
/// it is the one at the end of the text).
pub(super) struct FieldHandles {
    pub handle: PropHandle,
    pub turn: Option<(Pos2, Pos2, P)>,
    pub grips: Vec<(Pos2, bool)>,
    /// The frame around several fields with a handle; the turning handle is on it and turns
    /// them about its middle.
    pub group: Option<[P; 4]>,
}

impl Editor {
    /// Switches text mode on for the symbols and wires selected (later for those clicked), or
    /// off; on, the Select tool is taken.
    pub fn set_text_mode(&mut self, on: bool) {
        if on && self.tool != Tool::Select {
            self.set_tool(Tool::Select);
        }
        self.text_mode = on;
        self.text_active.clear();
        self.text_owners = if on { self.selection.clone() } else { BTreeSet::new() };
        self.text_snapshot = None;
        if !on {
            self.text_fields.clear();
        }
    }

    /// The objects whose texts were shown in a text mode that has ended, for
    /// [`text_fields::drop_given`]; none while it is on.
    pub fn texts_left(&self) -> &BTreeSet<u64> {
        static NONE: BTreeSet<u64> = BTreeSet::new();
        if self.text_mode { &NONE } else { &self.text_seen }
    }

    /// The work on the texts of [`Self::texts_left`] is ended.
    pub fn end_texts_left(&mut self) {
        self.text_seen.clear();
    }

    /// The text fields shown in text mode: those of the symbols and wires selected when it began.
    pub(super) fn update_text_fields(&mut self, prj: &Project, idx: &Index, an: &Analysis, page_i: usize) {
        if self.tool != Tool::Select {
            self.set_text_mode(false);
            return;
        }
        let owners = self.text_owners.clone();
        self.text_seen.extend(&owners);
        // The fields as they are when text mode begins and when an object joins it.
        match &mut self.text_snapshot {
            Some(snap) => snap.add(prj, page_i, &owners),
            None => self.text_snapshot = Some(text_fields::Snapshot::take(prj, page_i, &owners)),
        }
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
        self.text_lead = self.text_reference();
    }

    /// Keeps which object of the selection was selected first: the one that was selected alone.
    pub(super) fn track_first_selected(&mut self) {
        self.first_selected = match self.selection.len() {
            1 => self.selection.first().copied(),
            _ => self.first_selected.filter(|id| self.selection.contains(id)),
        };
    }

    /// Select all in text mode: every text shown that has a value gets a handle, so that they
    /// move, turn and are formatted together. The first text of the object selected first, else
    /// the first in reading order, is the one that goes on the grid.
    pub fn select_all_texts(&mut self) {
        let mut all: Vec<PropHandle> = self.text_fields.iter().filter(|f| !f.empty).map(|f| PropHandle(f.owner, f.key)).collect();
        if all.is_empty() {
            return;
        }
        let lead = all.remove(all.iter().position(|h| Some(h.0) == self.first_selected).unwrap_or(0));
        // The handles show on the last one.
        all.push(lead);
        self.text_active = all;
        self.text_lead = Some(lead);
    }

    /// The text that goes on the grid for all with a handle, after [`Self::select_all_texts`].
    fn text_reference(&self) -> Option<PropHandle> {
        self.text_lead.filter(|h| self.text_active.len() > 1 && self.text_active.contains(h))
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

    /// The turning handle and the side grips of the field with a handle clicked last, where the
    /// form the project keeps it in has an angle and a box width; they act on every field with
    /// a handle. With several the turning handle is on the frame around them.
    pub(super) fn field_handles(&self, prj: &Project, page_i: usize, rect: Rect) -> Option<FieldHandles> {
        let h = *self.text_active.last()?;
        let f = self.field_of(h)?;
        let format = text_fields::format_of(prj, page_i, h.0, h.1);
        let c = f.corners.map(|q| self.w2s(rect, q));
        let group = self.text_group();
        let turn = if let Some(g) = group {
            let (foot, knob) = text_frames::turn_handle(g.map(|q| self.w2s(rect, q)));
            let turns = |h: &PropHandle| text_fields::format_of(prj, page_i, h.0, h.1).angle.is_some();
            self.text_active.iter().any(turns).then(|| (foot, knob, text_frames::group_pivot(&g, self.grid)))
        } else {
            format.angle.map(|_| {
                let (foot, knob) = text_frames::turn_handle(c);
                (foot, knob, f.bounds.center())
            })
        };
        let grips = if format.width.is_some() { text_frames::side_grips(c) } else { Vec::new() };
        Some(FieldHandles { handle: h, turn, grips, group })
    }

    /// The frame around the fields with a handle, turned with them while they are turned; None
    /// with fewer than two.
    fn text_group(&self) -> Option<[P; 4]> {
        if let Drag::FieldTurn { pivot, turn, frame, .. } = &self.drag {
            return frame.map(|c| c.map(|q| text_frames::turned(q, *pivot, turn.deg)));
        }
        let corners: Vec<[P; 4]> = self.text_active.iter().filter_map(|h| self.field_of(*h)).map(|f| f.corners).collect();
        (corners.len() > 1).then(|| text_frames::group_frame(corners, text_frames::GROUP_AIR / self.zoom))
    }

    /// The turning handle dragged to `w`: one field turns about its own place, several as a
    /// group about the middle of the frame around them (on the grid), their baselines each by the same angle; a text that keeps
    /// no angle goes round with the others and stays upright.
    fn turn_fields(&mut self, alt: bool, prj: &mut CopyOnWrite<'_>, an: &Analysis, idx: &Index, page_i: usize, w: P) {
        let Drag::FieldTurn { pivot, turn, from, frame, last } = &mut self.drag else { return };
        // As the turning handle of a symbol: steps of 15°, of 1° with Alt held.
        let Some(by) = turn.to(alt, *pivot, w) else { return };
        let prj = prj.write_page(page_i);
        let group = frame.is_some();
        *last = if group { by } else { from.first().and_then(|t| t.angle).unwrap_or(0.0) + by };
        for t in from.iter() {
            if group {
                text_fields::place(prj, idx, page_i, t.key.0, t.key.1, t.origin, P::default());
            }
            if let Some(a) = t.angle {
                text_fields::set_format(prj, page_i, t.key.0, t.key.1, &text_fields::Format { angle: Some(a + by), ..Default::default() });
            }
        }
        if !group {
            return;
        }
        // Each kind of text turns about a point of its own: where its baseline is now is asked again.
        let owners: BTreeSet<u64> = from.iter().map(|t| t.key.0).collect();
        let now = text_fields::fields(prj, idx, (&an.netlist, &an.open), page_i, &owners, &self.core_labels);
        for t in from.iter() {
            let at = now.iter().find(|f| t.angle.is_some() && f.owner == t.key.0 && f.key == t.key.1).map_or(t.at, |f| f.baseline);
            text_fields::place(prj, idx, page_i, t.key.0, t.key.1, t.origin, text_frames::turned(t.at, *pivot, by) - at);
        }
    }

    /// The mouse in text mode on a page that can be changed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_mouse(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, an: &Analysis, idx: &Index, page_i: usize, rect: Rect, world: Option<P>, out: &mut CanvasOutput) {
        let (ctrl, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.alt));
        let grip_size = crate::env::grip_size().max(6.0);
        let handles = self.field_handles(prj, page_i, rect);
        let on_handle = |at: Pos2| {
            handles.as_ref().is_some_and(|h| h.turn.is_some_and(|(_, knob, _)| knob.distance(at) <= TURN_HANDLE_HIT) || h.grips.iter().any(|(g, _)| g.distance(at) <= grip_size))
        };
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let ow = self.s2w(rect, origin);
            let turn = handles.as_ref().and_then(|h| h.turn.filter(|(_, knob, _)| knob.distance(origin) <= TURN_HANDLE_HIT).map(|(_, _, pivot)| (pivot, h.group)));
            let grip = handles.as_ref().and_then(|h| h.grips.iter().find(|(g, _)| g.distance(origin) <= grip_size).map(|(_, right)| (h.handle, *right)));
            if let Some((pivot, frame)) = turn {
                let from: Vec<_> = self
                    .text_active
                    .iter()
                    .filter_map(|h| {
                        let angle = text_fields::format_of(prj, page_i, h.0, h.1).angle;
                        Some(text_frames::Turned {
                            key: *h,
                            angle,
                            at: text_frames::turning_point(self.field_of(*h)?, angle.is_some()),
                            origin: text_fields::origin(prj, idx, page_i, h.0, h.1, &self.core_labels),
                        })
                    })
                    .collect();
                let last = if frame.is_some() { 0.0 } else { from.first().and_then(|t| t.angle).unwrap_or(0.0) };
                self.drag = Drag::FieldTurn { pivot, turn: crate::handles::Turn::new(pivot, ow), from, frame, last };
            } else if let Some((handle, right)) = grip {
                let Some(f) = self.field_of(handle) else { return };
                let (c0, c1) = (f.corners[0], f.corners[1]);
                let width = c0.dist(c1);
                let angle = text_fields::format_of(prj, page_i, handle.0, handle.1).angle.unwrap_or(0.0);
                let dir = if width > 0.01 { (c1 - c0) * (1.0 / width) } else { openecraft_core::text::rotate(p(1.0, 0.0), angle) };
                let origin = text_fields::origin(prj, idx, page_i, handle.0, handle.1, &self.core_labels);
                let others = self.text_active.iter().copied().filter(|h| *h != handle).collect();
                self.drag = Drag::FieldWidth { handle, origin, fixed: if right { c0 } else { c1 }, dir, right, width, last: width, others };
            } else if let Some(h) = self.text_field_at(ow) {
                if !self.text_active.contains(&h) {
                    if !ctrl {
                        self.text_active.clear();
                    }
                    self.text_active.push(h);
                }
                let moving: Vec<_> = self.text_active.iter().map(|h| (*h, text_fields::origin(prj, idx, page_i, h.0, h.1, &self.core_labels))).collect();
                // Set down by hand a text may stand a little differently (a tag block is then
                // left-aligned): where it stands is measured with it set down in its place.
                let h = self.text_reference().unwrap_or(h);
                if let Some((_, from)) = moving.iter().find(|m| m.0 == h) {
                    text_fields::place(prj.write_page(page_i), idx, page_i, h.0, h.1, *from, P::default());
                }
                let now = text_fields::fields(prj, idx, (&an.netlist, &an.open), page_i, &BTreeSet::from([h.0]), &self.core_labels);
                let base = now.iter().find(|f| f.owner == h.0 && f.key == h.1).map_or((P::default(), 0.0), |f| (f.baseline, f.angle));
                self.drag = Drag::Prop { moving, base, start: ow, last: None, step: if alt { 0.0 } else { self.grid } };
            } else {
                self.drag = Drag::Box { start: origin };
            }
        }
        if ui.input(|i| i.pointer.button_down(PointerButton::Primary)) {
            if let (Drag::FieldTurn { .. }, Some(w)) = (&self.drag, world) {
                self.turn_fields(alt, prj, an, idx, page_i, w);
            } else {
                self.drag_step(ui, prj, idx, page_i, world);
            }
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
                    // One of several with a handle: it is the one the handles show on, the others keep theirs.
                    Some(h) if self.text_active.len() > 1 && self.text_active.contains(&h) => {
                        self.text_active.retain(|a| *a != h);
                        self.text_active.push(h);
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
                        // Beside every field: the fields of the symbol or wire clicked are shown
                        // instead, none beside every object; text mode stays on.
                        let page = &prj.pages[page_i];
                        let picked = self.hit_for_action(prj, page_i, w).filter(|id| page.symbols.iter().any(|s| s.id == *id) || page.wires.iter().any(|x| x.id == *id));
                        self.text_active.clear();
                        self.selection = picked.into_iter().collect();
                        self.text_owners = self.selection.clone();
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
        let tab = text_frames::tab_pressed(ui);
        if let (Some(back), false) = (tab, self.text_fields.is_empty()) {
            let n = self.text_fields.len();
            let at = self.text_active.last().and_then(|h| self.text_fields.iter().position(|f| f.owner == h.0 && f.key == h.1));
            let k = text_frames::tab_step(at, n, back);
            let f = &self.text_fields[k];
            self.text_active = vec![PropHandle(f.owner, f.key)];
        }
        tab.is_some()
    }

    /// Draws the frames of the fields of text mode, the names of the empty ones and the
    /// handles of the field with a handle.
    pub(super) fn draw_text_fields(&self, painter: &Painter, rect: Rect, pal: &Palette, prj: &Project, page_i: usize, world: Option<P>) {
        let painter = painter.with_clip_rect(rect);
        let tol = (2. / self.zoom).max(0.3);
        for f in &self.text_fields {
            let corners = f.corners.map(|q| self.w2s(rect, q));
            let active = self.text_active.contains(&PropHandle(f.owner, f.key));
            let hover = world.is_some_and(|q| in_corners(&f.corners, q, tol));
            text_frames::draw_frame(&painter, pal, &text_frames::Frame { corners, name: &f.name, empty: f.empty, active, hover });
        }
        let Some(h) = self.field_handles(prj, page_i, rect) else { return };
        if let Some(g) = h.group {
            text_frames::draw_group(&painter, pal, g.map(|q| self.w2s(rect, q)));
        }
        let turn = h.turn.map(|(foot, knob, _)| (foot, knob));
        let on = matches!(self.drag, Drag::FieldTurn { .. }) || turn.is_some_and(|(_, knob)| world.is_some_and(|w| self.w2s(rect, w).distance(knob) <= TURN_HANDLE_HIT));
        let degrees = if let Drag::FieldTurn { last, .. } = &self.drag { Some(*last) } else { None };
        text_frames::draw_handles(&painter, pal, turn, on, degrees, &h.grips);
    }

    /// The format bar below the fields with a handle: height, style, alignment, angle, layer
    /// and box width, as far as the form the project keeps a field in has them, and Reset,
    /// which takes the fields back to their automatic places. A change applies to every field
    /// with a handle. Apply to selection gives the other objects shown the settings of the one
    /// selected first; returns a message where some of them are something else.
    pub(super) fn format_bar(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, page_i: usize, rect: Rect) -> Option<String> {
        let first = self.text_active.last().copied()?;
        let field = self.field_of(first).cloned()?;
        let template = self.text_template(prj, page_i);
        // The handle clicked last first: its values are shown where it has the setting.
        let before = text_frames::merged(self.text_active.iter().rev().map(|h| text_fields::format_of(prj, page_i, h.0, h.1)));
        let layers: Vec<String> = prj.layers.iter().map(|l| l.name.clone()).collect();
        let corners = self.text_fields.iter().flat_map(|f| f.corners).map(|q| self.w2s(rect, q)).collect::<Vec<_>>();
        let at = text_frames::bar_place(corners.iter().copied(), rect);
        let changed = self.text_snapshot.as_ref().is_some_and(|snap| self.text_active.iter().any(|h| snap.changed(prj, page_i, h.0, h.1)));
        let bar = text_frames::format_bar(ui.ctx(), at, &field.name, self.text_active.len() - 1, &before, &layers, (changed, true, template.as_ref().map(|t| t.1.as_str())));
        let handles = self.text_active.clone();
        if bar.discard {
            if let Some(snap) = self.text_snapshot.clone() {
                let prj = prj.write_page(page_i);
                for h in handles {
                    snap.discard(prj, page_i, h.0, h.1);
                }
            }
            return None;
        }
        if bar.reset {
            let prj = prj.write_page(page_i);
            for h in handles {
                text_fields::reset(prj, page_i, h.0, h.1);
            }
            return None;
        }
        if let Some((from, _)) = template.filter(|_| bar.transfer) {
            return match text_fields::copy_settings(prj.write_page(page_i), page_i, from, &self.text_owners) {
                0 => None,
                1 => Some(tr("1 selected object is not of the same symbol and stays as it is").to_string()),
                n => Some(tr_fmt!("{} selected objects are not of the same symbol and stay as they are", n)),
            };
        }
        if let Some(changed) = bar.changed {
            let prj = prj.write_page(page_i);
            for h in handles {
                text_fields::set_format(prj, page_i, h.0, h.1, &changed);
            }
        }
        None
    }

    /// The symbol the others shown can take the settings of their texts from, with its name: the
    /// one selected first, else the one of the field with a handle clicked last. None where no
    /// other of the same symbol is shown.
    pub(super) fn text_template(&self, prj: &Project, page_i: usize) -> Option<(u64, String)> {
        let symbols = &prj.pages[page_i].symbols;
        let id = self.first_selected.filter(|id| self.text_owners.contains(id)).or(self.text_active.last().map(|h| h.0))?;
        let s = symbols.iter().find(|s| s.id == id)?;
        let def = prj.symbol(&s.sym)?;
        symbols.iter().any(|o| o.id != id && o.sym == s.sym && self.text_owners.contains(&o.id)).then(|| {
            let name = match (s.tag.is_empty(), s.label.is_empty()) {
                (false, false) => format!("{}:{}", s.tag, s.label),
                (false, true) => s.tag.clone(),
                (true, false) => s.label.clone(),
                (true, true) => tr(def.name).to_string(),
            };
            (id, name)
        })
    }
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
                        .map(|d| text_frames::nearest_on(d.a, d.b, middle))
                        .min_by(|a, b| a.dist(middle).total_cmp(&b.dist(middle)))
                        .unwrap_or(crossing),
                    _ => crossing,
                }
            } else {
                continue;
            };
            out.push((text_frames::nearest_on_outline(&f.corners, target), target));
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

impl Editor {
    /// The arrow keys in text mode: the fields with a handle move together so that the baseline
    /// of the first line of the first of them (after Select all: of its [`Self::text_reference`]) lands on the next grid line in that direction;
    /// with Alt by 0.1 mm without the grid. Every key press is an edit of its own.
    pub(super) fn text_arrows(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, idx: &Index, page_i: usize) {
        let Some(first) = self.text_reference().or(self.text_active.first().copied()).and_then(|h| self.field_of(h)) else { return };
        let delta = text_frames::arrow_delta(ui, (first.baseline, first.angle), self.grid);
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
