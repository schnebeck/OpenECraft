//! Field wiring window: plant layout with the route network (drawn and edited on a
//! canvas), places of enclosures and devices, the planned field cables with their
//! route definitions, equipotential bonding, cable accessories and the rules.

use openecraft_core::field::{Outline, SegmentKind};
use openecraft_core::geom::{p, P};
use openecraft_core::grips::polygon;
use crate::handles::Turn;
use openecraft_core::routing3d::Class;
use openecraft_core::text_fields::{plant, Format};
use egui::vec2;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Plant,
    Network,
    Cables,
    Bonding,
    Accessories,
    Rules,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum CanvasTool {
    #[default]
    Select,
    Node,
    Segment,
    Outline,
}

mod steps;
pub use steps::*;

/// Drawing units of the plant drawing per metre ([`field::draw::draw`]).
pub const UNITS: f32 = 10.0;

/// A gesture on the selected outline: its corners at the start and where the pointer
/// started (metres).
pub struct OutlineDrag {
    pub id: u64,
    pub from: Vec<P>,
    pub start: P,
    pub kind: OutlineGesture,
}

pub enum OutlineGesture {
    Move,
    Corner(usize),
    /// Turned about the middle.
    Turn(P, Turn),
}

pub fn outline_points(o: &Outline) -> Vec<P> {
    o.points.iter().map(|q| p(q[0], q[1])).collect()
}

/// The outline whose edge is within `tol` of `q` (metres): the nearest.
pub fn outline_at(outlines: &[Outline], q: P, tol: f32) -> Option<u64> {
    let edge = |o: &Outline| {
        let mut pts = outline_points(o);
        pts.extend(pts.first().copied());
        polygon::distance(&pts, false, q)
    };
    outlines.iter().map(|o| (o.id, edge(o))).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

pub struct FieldUi {
    pub open: bool,
    pub tab: Tab,
    pub tool: CanvasTool,
    pub kind: SegmentKind,
    /// First node of a segment being drawn.
    pub start: Option<u64>,
    /// Points of an outline being drawn.
    pub outline: Vec<[f32; 2]>,
    pub node: Option<u64>,
    pub dragging: Option<u64>,
    /// Selected outline (its id).
    pub outline_sel: Option<u64>,
    pub outline_drag: Option<OutlineDrag>,
    pub cable: Option<String>,
    /// Screen pixels per drawing unit and offset of the plant origin.
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub fitted: bool,
    pub tag: String,
    /// Text mode of the plant layout (`openecraft_canvas::text_host`); None: off.
    pub texts: Option<openecraft_canvas::text_host::TextMode>,
}

impl Default for FieldUi {
    fn default() -> Self {
        FieldUi {
            open: false,
            tab: Tab::Plant,
            tool: CanvasTool::Select,
            kind: SegmentKind::Tray,
            start: None,
            outline: Vec::new(),
            node: None,
            dragging: None,
            outline_sel: None,
            outline_drag: None,
            cable: None,
            zoom: 2.0,
            pan: vec2(40.0, 40.0),
            fitted: false,
            tag: String::new(),
            texts: None,
        }
    }
}

/// The names of the plant layout in text mode (`openecraft_core::text_fields::plant`), drawn at
/// [`UNITS`] drawing units a metre.
pub struct PlantTexts<'a> {
    pub field: &'a mut openecraft_core::field::Field,
    pub plan: &'a openecraft_core::field::Plan,
}

impl openecraft_canvas::text_host::TextHost for PlantTexts<'_> {
    fn fields(&self) -> Vec<openecraft_core::text_fields::TextField> {
        plant::fields(self.field, self.plan, UNITS)
    }
    fn origin(&self, id: u64) -> P {
        plant::origin(self.field, id, UNITS)
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        plant::place(self.field, id, from + delta, UNITS);
    }
    fn format_of(&self, id: u64) -> Format {
        plant::format_of(self.field, self.plan, id, UNITS)
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        plant::set_format(self.field, id, f, UNITS);
    }
    fn reset(&mut self, id: u64) {
        plant::reset(self.field, id);
    }
    fn owner_point(&self, id: u64, _: P) -> Option<P> {
        plant::owner_point(self.field, id, UNITS)
    }
    fn grid(&self) -> f32 {
        0.1 * UNITS
    }
    fn keep(&self, id: u64) -> Option<String> {
        let t = openecraft_core::field::draw::TextOf::from_key(id).text(self.field)?;
        serde_json::to_string(t).ok()
    }
    fn restore(&mut self, id: u64, kept: &str) {
        if let Ok(back) = serde_json::from_str(kept) {
            plant::edit_text(self.field, id, |t| *t = back);
        }
    }
}

/// Positions snap to 0.1 m.
pub fn snap(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

pub fn classes_ui(ui: &mut egui::Ui, bits: &mut u8) {
    for c in Class::ALL {
        let mut on = *bits == 0 || *bits & c.bit() != 0;
        if ui.checkbox(&mut on, c.title()).changed() {
            let all = Class::ALL.iter().fold(0, |m, c| m | c.bit());
            let cur = if *bits == 0 { all } else { *bits };
            let next = if on { cur | c.bit() } else { cur & !c.bit() };
            *bits = if next == all { 0 } else { next };
        }
    }
}
