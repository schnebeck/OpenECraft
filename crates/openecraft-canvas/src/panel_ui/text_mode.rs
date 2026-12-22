//! Text mode in the front view of the panel layout (Edit › Text mode, or Text mode in the
//! context menu of the selection): the labels of the selected items (the tags of devices,
//! the cross-section and cut length of rails, ducts and busbars, the part numbers of
//! accessories), placed and formatted as [`crate::text_host`] does on the grid of the layout.
//! The labels are those of `openecraft_core::text_fields::panel`.

use super::*;
use crate::text_host::{Screen, TextHost};
use openecraft_core::text_fields::{panel as labels, Format, TextField};

/// The state of text mode in the front view.
#[derive(Clone, Debug, Default)]
pub struct TextMode {
    /// Enclosure and face (and side of the door) it began on: another one ends it.
    at: (usize, Face, bool),
    /// The items whose labels are shown.
    owners: BTreeSet<u64>,
    pub(super) mode: crate::text_host::TextMode,
}

/// The labels of the items `owners` of an enclosure as text mode places them.
struct Labels<'a, 'b> {
    prj: &'a mut CopyOnWrite<'b>,
    ei: usize,
    face: Face,
    inside: bool,
    owners: &'a BTreeSet<u64>,
}

impl TextHost for Labels<'_, '_> {
    fn fields(&self) -> Vec<TextField> {
        labels::fields(self.prj, self.ei, self.face, self.inside, self.owners)
    }
    fn origin(&self, id: u64) -> P {
        labels::origin(self.prj, self.ei, self.face, self.inside, id)
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        labels::place(self.prj.write(), self.ei, id, from, delta);
    }
    fn format_of(&self, id: u64) -> Format {
        labels::format_of(self.prj, self.ei, self.face, self.inside, id)
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        labels::set_format(self.prj.write(), self.ei, id, f);
    }
    fn reset(&mut self, id: u64) {
        labels::reset(self.prj.write(), self.ei, id);
    }
    fn owner_point(&self, id: u64, q: P) -> Option<P> {
        labels::owner_point(self.prj, self.ei, id, q)
    }
    fn object_at(&self, q: P) -> Option<u64> {
        item_at(&self.prj.layout.enclosures[self.ei], self.face, self.inside, q, 0.5)
    }
    fn grid(&self) -> f32 {
        panel::SNAP
    }
    fn keep(&self, id: u64) -> Option<String> {
        labels::item(self.prj, self.ei, id).and_then(|it| serde_json::to_string(&it.label).ok())
    }
    fn restore(&mut self, id: u64, kept: &str) {
        if let Ok(l) = serde_json::from_str::<openecraft_core::model::panel::ItemLabel>(kept) {
            labels::edit_label(self.prj.write(), self.ei, id, |x| *x = l);
        }
    }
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
    pub(super) fn screen(self, q: P) -> Pos2 {
        let x = q.x + self.face.x;
        self.origin + vec2(self.mirror.map_or(x, |m| m - x), q.y + self.face.y) * self.zoom
    }

    fn plate(self, s: Pos2) -> P {
        let w = (s - self.origin) / self.zoom;
        p(self.mirror.map_or(w.x, |m| m - w.x) - self.face.x, w.y - self.face.y)
    }
}

impl PanelUi {
    /// Text mode is on.
    pub fn text_mode(&self) -> bool {
        self.text.is_some() || self.plan_text.is_some()
    }

    /// Switches text mode on for the front view (the labels of the selected items, later of the
    /// item clicked) or for the floor plan of a room, or off. False when it cannot begin: another
    /// view.
    pub fn set_text_mode(&mut self, prj: &Project, on: bool) -> bool {
        if !on {
            self.text = None;
            self.plan_text = None;
            return true;
        }
        if self.view == View::Plan && self.in_room && self.enclosure < prj.layout.enclosures.len() {
            self.set_tool(Tool::Select);
            self.plan_text = Some((self.enclosure, Default::default()));
            return true;
        }
        if self.view != View::Front || self.site {
            return false;
        }
        let Some(ei) = Some(self.enclosure).filter(|ei| *ei < prj.layout.enclosures.len()) else { return false };
        self.set_tool(Tool::Select);
        self.text = Some(TextMode { at: (ei, self.face, self.door_inside), owners: self.selection.clone(), ..TextMode::default() });
        true
    }

    pub(super) fn view_2d(&self, rect: Rect, e: &Enclosure) -> View2d {
        View2d { origin: rect.min + self.offset, zoom: self.zoom, face: e.face_offset(self.face), mirror: self.mirror(e) }
    }

    /// Runs `f` with the labels of text mode and the screen of the view.
    fn with_labels<R>(&mut self, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, f: impl FnOnce(&mut crate::text_host::TextMode, &mut Labels, &Screen) -> R) -> Option<R> {
        let v = self.view_2d(rect, &prj.layout.enclosures[ei]);
        let (face, inside) = (self.face, self.door_inside);
        let t = self.text.as_mut()?;
        let (to_screen, to_world) = (move |q: P| v.screen(q), move |s: Pos2| v.plate(s));
        let screen = Screen { to_screen: &to_screen, to_world: &to_world };
        let mut host = Labels { prj, ei, face, inside, owners: &t.owners };
        Some(f(&mut t.mode, &mut host, &screen))
    }

    /// The labels of text mode this frame; another enclosure, face or tool ends it.
    pub(super) fn update_text_fields(&mut self, prj: &mut CopyOnWrite<'_>, ei: usize) {
        let here = (ei, self.face, self.door_inside);
        if self.text.as_ref().is_some_and(|t| t.at != here) || self.tool != Tool::Select || self.view != View::Front || self.site {
            self.text = None;
            return;
        }
        self.with_labels(prj, ei, Rect::NOTHING, |mode, host, _| mode.update(host));
    }

    /// The mouse and the keys of text mode. `kb`: the keys reach the view.
    pub(super) fn text_input(&mut self, ui: &egui::Ui, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect, kb: bool) {
        let Some(out) = self.with_labels(prj, ei, rect, |mode, host, screen| mode.input(ui, resp, rect, screen, host, kb)) else { return };
        if let Some(id) = out.add {
            if let Some(t) = &mut self.text {
                t.owners.insert(id);
            }
            self.selection.insert(id);
        }
        if out.leave {
            self.text = None;
        }
        // Beside every label: the labels of the item clicked are shown instead (none beside
        // every item); text mode stays on.
        if let (Some(q), Some(t)) = (out.pick, &mut self.text) {
            self.selection = item_at(&prj.layout.enclosures[ei], self.face, self.door_inside, q, 2.0 / self.zoom).into_iter().collect();
            t.owners = self.selection.clone();
        }
    }

    /// Draws text mode with its format bar.
    pub(super) fn draw_text_mode(&mut self, ui: &egui::Ui, painter: &egui::Painter, pal: &Palette, prj: &mut CopyOnWrite<'_>, ei: usize, rect: Rect) {
        self.with_labels(prj, ei, rect, |mode, host, screen| mode.draw(ui, painter, pal, rect, screen, host));
    }
}

#[cfg(test)]
mod tests;
