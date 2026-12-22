//! Text mode of the drawn views other than the schematic (the front view of the panel layout,
//! the field wiring, the floor plan of a room, the symbol editor and the title block editor):
//! one implementation over a [`TextHost`], the view that keeps the texts. It works as the text
//! mode of the schematic: dashed frames around the texts of the objects shown (empty ones with
//! their name), a click gives a text a handle, Ctrl-click further ones (or shows the texts of a
//! further object), a frame those inside it; texts with a handle are dragged so that the
//! baseline of the one taken hold of lands on the grid of the view (free with Alt), moved by the arrow keys, turned by the turning handle as a symbol is
//! ([`crate::handles::Turn`]: steps of 15°, of 1° with Alt), given a box width by the side
//! grips and formatted in the bar below them, all of them together (several turn as a group). Tab steps through them;
//! Discard takes them back to how they were when text mode began (or when their object
//! joined it), Reset (where they have one) to their automatic place. Text mode is switched on
//! and off by the user: a click beside every text takes the handles away and lets the view show
//! the texts of the object clicked ([`Outcome::pick`]); only Esc (or the command) ends it.

use crate::editor::Palette;
use crate::text_frames::{self, TURN_HANDLE_HIT};
use egui::{Key, PointerButton, Pos2, Rect, Stroke};
use openecraft_core::geom::{p, P};
use openecraft_core::symbols::Anchor;
use openecraft_core::text_fields::{Format, TextField};
use std::collections::BTreeMap;

/// A view that keeps texts text mode can place and format. Each field is told apart by the
/// `owner` of its [`TextField`] (an id the view chooses).
pub trait TextHost {
    /// The fields shown, in world coordinates, in reading order.
    fn fields(&self) -> Vec<TextField>;
    /// Where field `id` is placed now, in the form the view keeps (moved from by [`Self::place`]).
    fn origin(&self, id: u64) -> P;
    /// Puts field `id` at `from` moved by `delta`.
    fn place(&mut self, id: u64, from: P, delta: P);
    /// The settings the field has ([`Format`]; None: it has not that one).
    fn format_of(&self, id: u64) -> Format;
    /// Sets the settings of `f` that are given and that the field has.
    fn set_format(&mut self, id: u64, f: &Format);
    /// Takes the field back to its automatic place and settings.
    fn reset(&mut self, id: u64);
    /// The fields have an automatic place and settings to go back to (Reset).
    fn resets(&self) -> bool {
        true
    }
    /// The point of the object of field `id` nearest to `q`, for the line shown while it is
    /// dragged (None: no line).
    fn owner_point(&self, _id: u64, _q: P) -> Option<P> {
        None
    }
    /// The object under `q` (a click beside every field): Ctrl-click shows its texts too.
    fn object_at(&self, _q: P) -> Option<u64> {
        None
    }
    /// The step texts are dragged and moved by the arrow keys in (mm).
    fn grid(&self) -> f32;
    /// Field `id` in the form the view keeps it, for Discard (None: its place and settings are
    /// kept); [`Self::restore`] puts it back.
    fn keep(&self, _id: u64) -> Option<String> {
        None
    }
    /// Puts field `id` back as [`Self::keep`] gave it.
    fn restore(&mut self, _id: u64, _kept: &str) {}
    /// The layers the format bar offers (none: no layer setting).
    fn layers(&self) -> Vec<String> {
        Vec::new()
    }
}

/// From world coordinates to the screen and back.
pub struct Screen<'a> {
    pub to_screen: &'a dyn Fn(P) -> Pos2,
    pub to_world: &'a dyn Fn(Pos2) -> P,
}

/// A drag of text mode.
#[derive(Clone, Debug)]
enum Drag {
    /// `base`: the baseline point and angle of the text taken hold of, which snaps to `step`.
    Move { moving: Vec<(u64, P)>, base: (P, f32), start: P, last: Option<P>, step: f32 },
    /// One text turns about its own place, several as a group about the middle of the `frame`
    /// around them; `last`: the angle shown, of the one text or by which the group was turned.
    Turn { pivot: P, turn: crate::handles::Turn, from: Vec<text_frames::Turned<u64, P>>, frame: Option<[P; 4]>, last: f32 },
    Width { id: u64, origin: P, fixed: P, dir: P, right: bool, width: f32, last: f32 },
    Frame { start: Pos2 },
}

/// What a frame of text mode asks of the view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Text mode ends (Esc).
    pub leave: bool,
    /// A click beside every field, there (world): the view shows the texts of the object
    /// clicked instead of those shown (none beside every object); text mode stays on.
    pub pick: Option<P>,
    /// Ctrl-click on object `id` beside every field: the view shows its texts too.
    pub add: Option<u64>,
}

/// The state of text mode in a view.
#[derive(Clone, Debug, Default)]
pub struct TextMode {
    /// The fields as drawn this frame.
    pub fields: Vec<TextField>,
    /// The fields with a handle; the last one shows the turning handle and grips.
    pub active: Vec<u64>,
    drag: Option<Drag>,
    /// Each field as it was when text mode began or its object joined it: as the view keeps it,
    /// else its place and settings.
    kept: BTreeMap<u64, Kept>,
}

#[derive(Clone, Debug, PartialEq)]
enum Kept {
    Own(String),
    Placed(P, Format),
}

fn keep(host: &dyn TextHost, id: u64) -> Kept {
    host.keep(id).map_or_else(|| Kept::Placed(host.origin(id), host.format_of(id)), Kept::Own)
}

/// `q` lies in the quadrilateral `c` (either way round) or within `tol` of its edges.
pub fn in_quad(c: &[Pos2; 4], q: Pos2, tol: f32) -> bool {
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

/// The settings that differ between `now` and `then`, as `then` has them.
fn back_to(now: &Format, then: &Format) -> Format {
    Format {
        size: then.size.filter(|v| now.size != Some(*v)),
        bold: then.bold.filter(|v| now.bold != Some(*v)),
        italic: then.italic.filter(|v| now.italic != Some(*v)),
        anchor: then.anchor.filter(|v| now.anchor != Some(*v)),
        angle: then.angle.filter(|v| now.angle != Some(*v)),
        layer: then.layer.clone().filter(|v| now.layer.as_ref() != Some(v)),
        width: then.width.filter(|v| now.width != Some(*v)),
    }
}

impl TextMode {
    /// The fields of this frame; fields seen the first time are kept for Discard as they are.
    pub fn update(&mut self, host: &dyn TextHost) {
        self.fields = host.fields();
        for f in &self.fields {
            self.kept.entry(f.owner).or_insert_with(|| keep(host, f.owner));
        }
        let ids: Vec<u64> = self.fields.iter().map(|f| f.owner).collect();
        self.active.retain(|id| ids.contains(id));
    }

    /// A drag of text mode is running.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Field `id` is no longer as it was kept.
    pub fn changed(&self, host: &dyn TextHost, id: u64) -> bool {
        self.kept.get(&id).is_some_and(|k| *k != keep(host, id))
    }

    /// Takes field `id` back to how it was kept.
    pub fn discard(&self, host: &mut dyn TextHost, id: u64) {
        let (o, f) = match self.kept.get(&id).cloned() {
            Some(Kept::Own(s)) => return host.restore(id, &s),
            Some(Kept::Placed(o, f)) => (o, f),
            None => return,
        };
        let now = host.origin(id);
        if now != o {
            host.place(id, now, o - now);
        }
        let back = back_to(&host.format_of(id), &f);
        if back != Format::default() {
            host.set_format(id, &back);
        }
    }

    fn field_of(&self, id: u64) -> Option<&TextField> {
        self.fields.iter().find(|f| f.owner == id)
    }

    /// The field under the screen point `s`: one with a handle first.
    pub fn field_at(&self, v: &Screen, s: Pos2) -> Option<u64> {
        let hit = |f: &&TextField| in_quad(&f.corners.map(|q| (v.to_screen)(q)), s, 3.0);
        self.fields.iter().filter(|f| self.active.contains(&f.owner)).find(hit).or_else(|| self.fields.iter().rev().find(hit)).map(|f| f.owner)
    }

    /// The frame around the fields with a handle, turned with them while they are turned; None
    /// with fewer than two.
    fn group(&self, v: &Screen) -> Option<[P; 4]> {
        if let Some(Drag::Turn { pivot, turn, frame, .. }) = &self.drag {
            return frame.map(|c| c.map(|q| text_frames::turned(q, *pivot, turn.deg)));
        }
        let corners: Vec<[P; 4]> = self.active.iter().filter_map(|id| self.field_of(*id)).map(|f| f.corners).collect();
        let air = (v.to_world)(Pos2::new(text_frames::GROUP_AIR, 0.0)).dist((v.to_world)(Pos2::ZERO));
        (corners.len() > 1).then(|| text_frames::group_frame(corners, air))
    }

    /// The turning handle (foot, knob, middle in the world) and the side grips of the field with
    /// a handle clicked last; with several the turning handle is on the frame around them.
    #[allow(clippy::type_complexity)]
    pub fn handles(&self, v: &Screen) -> Option<(u64, (Pos2, Pos2, P), Vec<(Pos2, bool)>)> {
        let id = *self.active.last()?;
        let f = self.field_of(id)?;
        let c = f.corners.map(|q| (v.to_screen)(q));
        let group = self.group(v);
        let (foot, knob) = text_frames::turn_handle(group.map_or(c, |g| g.map(|q| (v.to_screen)(q))));
        let pivot = group.map_or(f.bounds.center(), |g| text_frames::middle(&g));
        Some((id, (foot, knob, pivot), text_frames::side_grips(c)))
    }

    /// The mouse and (with `kb`) the keys of text mode.
    #[allow(clippy::too_many_lines)]
    pub fn input(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: Rect, v: &Screen, host: &mut dyn TextHost, kb: bool) -> Outcome {
        let mut out = Outcome::default();
        let (ctrl, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.alt));
        let grip_size = crate::env::grip_size().max(6.0);
        let handles = self.handles(v);
        let on_handle = |s: Pos2| handles.as_ref().is_some_and(|(_, (_, knob, _), grips)| knob.distance(s) <= TURN_HANDLE_HIT || grips.iter().any(|(g, _)| g.distance(s) <= grip_size));
        if kb {
            if ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
                out.leave = true;
                return out;
            }
            self.keys(ui, host);
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            let at = (v.to_world)(origin);
            let turn = handles.as_ref().filter(|(_, (_, knob, _), _)| knob.distance(origin) <= TURN_HANDLE_HIT);
            let grip = handles.as_ref().and_then(|(id, _, grips)| grips.iter().find(|(g, _)| g.distance(origin) <= grip_size).map(|(_, right)| (*id, *right)));
            if let Some((_, (_, _, pivot), _)) = turn {
                let from: Vec<_> = self
                    .active
                    .iter()
                    .filter_map(|id| {
                        let angle = host.format_of(*id).angle;
                        Some(text_frames::Turned { key: *id, angle, at: text_frames::turning_point(self.field_of(*id)?, angle.is_some()), origin: host.origin(*id) })
                    })
                    .collect();
                let frame = self.group(v);
                let pivot = frame.map_or(*pivot, |f| text_frames::group_pivot(&f, host.grid()));
                let last = if frame.is_some() { 0.0 } else { from.first().and_then(|t| t.angle).unwrap_or(0.0) };
                self.drag = Some(Drag::Turn { pivot, turn: crate::handles::Turn::new(pivot, at), from, frame, last });
            } else if let Some((id, right)) = grip {
                if let Some(f) = self.field_of(id).cloned() {
                    let (c0, c1) = (f.corners[0], f.corners[1]);
                    let width = c0.dist(c1);
                    let dir = if width > 0.01 { (c1 - c0) * (1.0 / width) } else { p(1.0, 0.0) };
                    self.drag = Some(Drag::Width { id, origin: host.origin(id), fixed: if right { c0 } else { c1 }, dir, right, width, last: width });
                }
            } else if let Some(id) = self.field_at(v, origin) {
                if !self.active.contains(&id) {
                    if !ctrl {
                        self.active.clear();
                    }
                    self.active.push(id);
                }
                let moving = self.active.iter().map(|id| (*id, host.origin(*id))).collect();
                // Where it stands once it is set down by hand in its place.
                let from = host.origin(id);
                host.place(id, from, P::default());
                let base = host.fields().iter().find(|f| f.owner == id).map_or((P::default(), 0.0), |f| (f.baseline, f.angle));
                self.drag = Some(Drag::Move { moving, base, start: at, last: None, step: if alt { 0.0 } else { host.grid() } });
            } else {
                self.drag = Some(Drag::Frame { start: origin });
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if let (true, Some(s)) = (ui.input(|i| i.pointer.button_down(PointerButton::Primary)), pointer) {
            self.drag_step(alt, host, (v.to_world)(s));
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            if let (Some(Drag::Frame { start }), Some(end)) = (self.drag.take(), pointer) {
                let sel = Rect::from_two_pos(start, end);
                if !ctrl {
                    self.active.clear();
                }
                for f in &self.fields {
                    let r = Rect::from_points(&f.corners.map(|q| (v.to_screen)(q)));
                    if sel.contains_rect(r) && !self.active.contains(&f.owner) {
                        self.active.push(f.owner);
                    }
                }
            }
        }
        if !ui.input(|i| i.pointer.button_down(PointerButton::Primary)) && !matches!(self.drag, Some(Drag::Frame { .. })) {
            self.drag = None;
        }
        if resp.clicked_by(PointerButton::Primary) {
            if let Some(s) = resp.interact_pointer_pos().filter(|s| !on_handle(*s)) {
                match self.field_at(v, s) {
                    Some(id) if ctrl => {
                        if let Some(k) = self.active.iter().position(|a| *a == id) {
                            self.active.remove(k);
                        } else {
                            self.active.push(id);
                        }
                    }
                    // One of several with a handle: it shows the handles, the others keep theirs.
                    Some(id) if self.active.len() > 1 && self.active.contains(&id) => {
                        self.active.retain(|a| *a != id);
                        self.active.push(id);
                    }
                    Some(id) => self.active = vec![id],
                    None => {
                        let w = (v.to_world)(s);
                        match host.object_at(w) {
                            Some(id) if ctrl => out.add = Some(id),
                            _ => {
                                self.active.clear();
                                out.pick = Some(w);
                            }
                        }
                    }
                }
            }
        }
        if let Some(s) = resp.hover_pos() {
            if self.drag.is_none() && self.field_at(v, s).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if self.drag.as_ref().is_some_and(|d| !matches!(d, Drag::Frame { .. })) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        out
    }

    fn drag_step(&mut self, alt: bool, host: &mut dyn TextHost, w: P) {
        let active = self.active.clone();
        match &mut self.drag {
            Some(Drag::Move { moving, base, start, last, step }) => {
                let delta = text_frames::drag_delta(*base, w - *start, *step);
                if *last != Some(delta) {
                    *last = Some(delta);
                    for (id, from) in moving.iter() {
                        host.place(*id, *from, delta);
                    }
                }
            }
            Some(Drag::Turn { pivot, turn, from, frame, last }) => {
                // As the turning handle of a symbol: steps of 15°, of 1° with Alt held.
                let Some(by) = turn.to(alt, *pivot, w) else { return };
                let group = frame.is_some();
                *last = if group { by } else { from.first().and_then(|t| t.angle).unwrap_or(0.0) + by };
                for t in from.iter() {
                    if group {
                        host.place(t.key, t.origin, P::default());
                    }
                    if let Some(a) = t.angle {
                        host.set_format(t.key, &Format { angle: Some(a + by), ..Format::default() });
                    }
                }
                if group {
                    // Each kind of text turns about a point of its own: where its baseline is now is asked again.
                    let now = host.fields();
                    for t in from.iter() {
                        let at = now.iter().find(|f| f.owner == t.key).map_or(t.at, |f| text_frames::turning_point(f, t.angle.is_some()));
                        host.place(t.key, t.origin, text_frames::turned(t.at, *pivot, by) - at);
                    }
                }
            }
            Some(Drag::Width { id, origin, fixed, dir, right, width, last }) => {
                let along = (w - *fixed).x * dir.x + (w - *fixed).y * dir.y;
                let to = (if *right { along } else { -along }).max(2.0);
                let to = if alt { (to * 10.0).round() / 10.0 } else { to.round() };
                if to != *last {
                    *last = to;
                    // The point the text is aligned at moves so that the side not dragged stays.
                    let anchor = host.format_of(*id).anchor.unwrap_or(Anchor::Center);
                    let at = |w: f32| match (anchor, *right) {
                        (Anchor::Left, true) | (Anchor::Right, false) => 0.0,
                        (Anchor::Center, _) => w / 2.0,
                        (Anchor::Right, true) | (Anchor::Left, false) => w,
                    };
                    let shift = (at(to) - at(*width)) * if *right { 1.0 } else { -1.0 };
                    host.set_format(*id, &Format { width: Some(to), ..Format::default() });
                    host.place(*id, *origin, *dir * shift);
                    for o in active.iter().filter(|a| **a != *id) {
                        host.set_format(*o, &Format { width: Some(to), ..Format::default() });
                    }
                }
            }
            Some(Drag::Frame { .. }) | None => {}
        }
    }

    /// Tab and Shift+Tab step through the fields in reading order; the arrow keys move the
    /// fields with a handle so that the baseline of the first lands on the grid (Alt: 0.1 mm).
    fn keys(&mut self, ui: &egui::Ui, host: &mut dyn TextHost) {
        if let (Some(back), false) = (text_frames::tab_pressed(ui), self.fields.is_empty()) {
            let at = self.active.last().and_then(|id| self.fields.iter().position(|f| f.owner == *id));
            let k = text_frames::tab_step(at, self.fields.len(), back);
            self.active = vec![self.fields[k].owner];
            ui.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
        let Some(first) = self.active.last().and_then(|id| self.field_of(*id)) else { return };
        let delta = text_frames::arrow_delta(ui, (first.baseline, first.angle), host.grid());
        if delta == P::default() {
            return;
        }
        for id in self.active.clone() {
            let from = host.origin(id);
            host.place(id, from, delta);
        }
    }

    /// Draws text mode: the frames, the handles of the field clicked last, while fields are
    /// dragged a line from each to its object, and the format bar (whose buttons act here).
    pub fn draw(&mut self, ui: &egui::Ui, painter: &egui::Painter, pal: &Palette, rect: Rect, v: &Screen, host: &mut dyn TextHost) {
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|s| rect.contains(*s));
        let hovered = hover.and_then(|s| self.field_at(v, s));
        let handles = self.handles(v);
        let painter = painter.with_clip_rect(rect);
        for f in &self.fields {
            let corners = f.corners.map(|q| (v.to_screen)(q));
            let frame = text_frames::Frame { corners, name: &f.name, empty: f.empty, active: self.active.contains(&f.owner), hover: hovered == Some(f.owner) };
            text_frames::draw_frame(&painter, pal, &frame);
        }
        if let Some((id, (foot, knob, _), grips)) = &handles {
            let degrees = if let Some(Drag::Turn { last, .. }) = &self.drag { Some(*last) } else { None };
            let group = self.group(v);
            let turns = if group.is_some() { self.active.iter().any(|id| host.format_of(*id).angle.is_some()) } else { host.format_of(*id).angle.is_some() };
            if let Some(g) = group {
                text_frames::draw_group(&painter, pal, g.map(|q| (v.to_screen)(q)));
            }
            let wraps = host.format_of(*id).width.is_some();
            let on = degrees.is_some() || hover.is_some_and(|s| s.distance(*knob) <= TURN_HANDLE_HIT);
            let grips: &[(Pos2, bool)] = if wraps { grips } else { &[] };
            text_frames::draw_handles(&painter, pal, turns.then_some((*foot, *knob)), on, degrees, grips);
        }
        match &self.drag {
            Some(Drag::Move { moving, .. }) => {
                for (id, _) in moving {
                    let Some(f) = self.field_of(*id) else { continue };
                    let Some(target) = host.owner_point(*id, f.bounds.center()) else { continue };
                    let from = text_frames::nearest_on_outline(&f.corners, target);
                    let (a, b) = ((v.to_screen)(from), (v.to_screen)(target));
                    painter.line_segment([a, b], Stroke::new(1.0, pal.selected));
                    painter.circle_filled(b, 2.5, pal.selected);
                }
            }
            Some(Drag::Frame { start }) => {
                if let Some(s) = hover {
                    painter.rect_stroke(Rect::from_two_pos(*start, s), 0.0, Stroke::new(1.0, pal.selected), egui::StrokeKind::Inside);
                }
            }
            _ => self.format_bar(ui, rect, v, host),
        }
    }

    fn format_bar(&mut self, ui: &egui::Ui, rect: Rect, v: &Screen, host: &mut dyn TextHost) {
        let Some(first) = self.active.last().and_then(|id| self.field_of(*id)) else { return };
        let name = first.name.clone();
        let before = text_frames::merged(self.active.iter().rev().map(|id| host.format_of(*id)));
        let corners: Vec<Pos2> = self.fields.iter().flat_map(|f| f.corners).map(|q| (v.to_screen)(q)).collect();
        let at = text_frames::bar_place(corners.iter().copied(), rect);
        let changed = self.active.iter().any(|id| self.changed(host, *id));
        let bar = text_frames::format_bar(ui.ctx(), at, &name, self.active.len() - 1, &before, &host.layers(), (changed, host.resets(), None));
        for id in self.active.clone() {
            if bar.discard {
                self.discard(host, id);
            } else if bar.reset {
                host.reset(id);
            } else if let Some(f) = &bar.changed {
                host.set_format(id, f);
            }
        }
    }
}

#[cfg(test)]
mod tests;
