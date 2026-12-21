//! Drawing of the plant layout (canvas and SVG export): outlines, the route network
//! with fill and kind of every segment, nodes, placed enclosures and devices, and the
//! route of one cable highlighted. Plant coordinates are metres; `scale` gives the
//! drawing units per metre.

use super::{Field, FieldText, Plan, SegmentKind};
use crate::geom::{p, P};
use crate::model::Project;
use crate::render::{Draw, Ink, TextStyle, VAnchor};
use crate::symbols::Anchor;

/// Which name of the plant layout a text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextOf {
    /// The name of the outline with this id.
    Outline(u64),
    /// The name and fill of the segment with this id.
    Segment(u64),
    /// The tag of the place with this index.
    Place(usize),
}

impl TextOf {
    /// One number for each: the kind in the top bits.
    pub fn key(self) -> u64 {
        match self {
            TextOf::Outline(id) => id & KEY_MASK,
            TextOf::Segment(id) => (1 << 62) | (id & KEY_MASK),
            TextOf::Place(i) => (2 << 62) | (i as u64 & KEY_MASK),
        }
    }

    pub fn from_key(k: u64) -> TextOf {
        match k >> 62 {
            0 => TextOf::Outline(k & KEY_MASK),
            1 => TextOf::Segment(k & KEY_MASK),
            _ => TextOf::Place((k & KEY_MASK) as usize),
        }
    }

    /// What the plant layout keeps of how it shows the text.
    pub fn text(self, f: &Field) -> Option<&FieldText> {
        match self {
            TextOf::Outline(id) => f.outlines.iter().find(|o| o.id == id).map(|o| &o.text),
            TextOf::Segment(id) => f.segments.iter().find(|s| s.id == id).map(|s| &s.text),
            TextOf::Place(i) => f.places.get(i).map(|p| &p.text),
        }
    }

    /// The same, to change it.
    pub fn text_mut(self, f: &mut Field) -> Option<&mut FieldText> {
        match self {
            TextOf::Outline(id) => f.outlines.iter_mut().find(|o| o.id == id).map(|o| &mut o.text),
            TextOf::Segment(id) => f.segments.iter_mut().find(|s| s.id == id).map(|s| &mut s.text),
            TextOf::Place(i) => f.places.get_mut(i).map(|p| &mut p.text),
        }
    }
}

const KEY_MASK: u64 = (1 << 62) - 1;

/// A name of the plant layout as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanText {
    pub of: TextOf,
    /// The point it is aligned at, drawing units.
    pub pos: P,
    pub text: String,
    pub style: TextStyle,
    pub ink: Ink,
    /// Where the plant layout puts it by itself (`pos` without the offset set by hand).
    pub auto: P,
}

/// The usual height of the names at `scale` drawing units per metre.
pub fn usual_size(scale: f32) -> f32 {
    (scale * 0.25).clamp(1.5, 4.0)
}

/// The names of the outlines, segments and places of the plant layout with `origin` (metres)
/// at drawing position 0/0, each where and as text mode left it ([`FieldText`]), else where the
/// plant layout puts it.
pub fn texts(f: &Field, plan: &Plan, origin: P, scale: f32) -> Vec<PlanText> {
    let at = |x: f32, y: f32| p((x - origin.x) * scale, (y - origin.y) * scale);
    let text = usual_size(scale);
    let mut out = Vec::new();
    let mut push = |of: TextOf, auto: P, shown: String, size: f32, (h, v): (Anchor, VAnchor), ink: Ink, t: &FieldText| {
        let offset = t.offset.map_or(P::default(), |o| p(o[0], o[1]) * scale);
        let size = if t.size > 0.0 { t.size * scale } else { size };
        let style = TextStyle { angle: t.angle, bold: t.bold, italic: t.italic, ..TextStyle::plain(size, h, v) };
        out.push(PlanText { of, pos: auto + offset, text: shown, style, ink, auto });
    };
    for o in &f.outlines {
        if o.points.len() >= 2 {
            let first = at(o.points[0][0], o.points[0][1]);
            push(TextOf::Outline(o.id), p(first.x + text * 0.5, first.y + text * 1.2), o.name.clone(), text, (Anchor::Left, VAnchor::Bottom), Ink::FrameText, &o.text);
        }
    }
    for s in &f.segments {
        let (Some(a), Some(b)) = (f.node(s.a), f.node(s.b)) else { continue };
        let (qa, qb) = (at(a.x, a.y), at(b.x, b.y));
        let over = plan.segment(s.id).is_some_and(|u| u.capacity.is_some_and(|c| u.area > c));
        let mid = p((qa.x + qb.x) / 2.0, (qa.y + qb.y) / 2.0 - text * 0.6);
        let mut label = f.segment_name(s.id);
        if let Some(fill) = plan.segment(s.id).and_then(|u| u.fill(s)) {
            label = format!("{label} {fill:.0} %");
        }
        push(TextOf::Segment(s.id), mid, label, text * 0.8, (Anchor::Center, VAnchor::Bottom), if over { Ink::Error } else { Ink::Text }, &s.text);
    }
    for (i, pl) in f.places.iter().enumerate() {
        let Some(n) = f.node(pl.node) else { continue };
        let q = at(n.x, n.y);
        let r = place_size(scale);
        push(TextOf::Place(i), p(q.x + r * 1.4, q.y + text * 0.35), pl.tag.clone(), text, (Anchor::Left, VAnchor::Middle), Ink::Text, &pl.text);
    }
    out
}

/// Half the size of the mark of a place.
fn place_size(scale: f32) -> f32 {
    (scale * 0.15).clamp(0.8, 3.0)
}

/// Draws a name of the plant layout.
pub fn draw_text(d: &mut dyn Draw, t: &PlanText) {
    let st = &t.style;
    if st.angle == 0.0 && !st.bold && !st.italic {
        d.text(t.pos, &t.text, st.size, st.h, st.v, t.ink);
    } else {
        d.styled_text(t.pos, &t.text, st, t.ink);
    }
}

/// Extent of the plant layout in metres (min, max).
pub fn bounds(prj: &Project) -> Option<(P, P)> {
    let f = &prj.field;
    let pts: Vec<P> = f.nodes.iter().map(|n| p(n.x, n.y)).chain(f.outlines.iter().flat_map(|o| o.points.iter().map(|q| p(q[0], q[1])))).collect();
    let first = *pts.first()?;
    Some(pts.iter().fold((first, first), |(a, b), q| (p(a.x.min(q.x), a.y.min(q.y)), p(b.x.max(q.x), b.y.max(q.y)))))
}

/// Draws the plant layout with `origin` (metres) at drawing position 0/0.
pub fn draw(d: &mut dyn Draw, prj: &Project, plan: &Plan, origin: P, scale: f32, highlight: Option<&str>) {
    let f = &prj.field;
    let at = |x: f32, y: f32| p((x - origin.x) * scale, (y - origin.y) * scale);
    for o in &f.outlines {
        let pts: Vec<P> = o.points.iter().map(|q| at(q[0], q[1])).collect();
        if pts.len() >= 2 {
            d.poly(&pts, true, 0.35, Ink::Frame, false);
        }
    }
    let route: &[u64] = highlight.and_then(|c| plan.cable(c)).map(|c| c.segments.as_slice()).unwrap_or(&[]);
    for s in &f.segments {
        let (Some(a), Some(b)) = (f.node(s.a), f.node(s.b)) else { continue };
        let (qa, qb) = (at(a.x, a.y), at(b.x, b.y));
        let over = plan.segment(s.id).is_some_and(|u| u.capacity.is_some_and(|c| u.area > c));
        let ink = if route.contains(&s.id) {
            Ink::Highlight
        } else if over {
            Ink::Error
        } else if s.kind == SegmentKind::DragChain {
            Ink::CrossRef
        } else {
            Ink::Line
        };
        let width = match s.kind {
            SegmentKind::Tray | SegmentKind::Ladder | SegmentKind::Trunking => 1.2,
            SegmentKind::DragChain => 1.6,
            _ => 0.5,
        } * if route.contains(&s.id) { 1.8 } else { 1.0 };
        d.line(qa, qb, width, ink, matches!(s.kind, SegmentKind::Buried | SegmentKind::Free));
    }
    for n in &f.nodes {
        d.circle(at(n.x, n.y), (scale * 0.08).clamp(0.4, 1.5), 0.25, Ink::Line, false);
    }
    for pl in &f.places {
        let Some(n) = f.node(pl.node) else { continue };
        let q = at(n.x, n.y);
        let r = place_size(scale);
        let enclosure = prj.layout.enclosures.iter().any(|e| super::same_location(&e.name, &pl.tag));
        if enclosure {
            d.rect(p(q.x - r, q.y - r), p(q.x + r, q.y + r), 0.35, Ink::Fill, true);
            d.rect(p(q.x - r, q.y - r), p(q.x + r, q.y + r), 0.35, Ink::Line, false);
        } else {
            d.circle(q, r, 0.35, Ink::Pin, true);
        }
    }
    for t in texts(f, plan, origin, scale) {
        draw_text(d, &t);
    }
}

/// The plant layout as SVG, fitted to `width` mm.
pub fn svg(prj: &Project, plan: &Plan, highlight: Option<&str>, width: f32) -> String {
    let (min, max) = bounds(prj).unwrap_or((p(0.0, 0.0), p(10.0, 10.0)));
    let margin = 2.0;
    let origin = p(min.x - margin, min.y - margin);
    let (w, h) = ((max.x - min.x + 2.0 * margin).max(1.0), (max.y - min.y + 2.0 * margin).max(1.0));
    let scale = width / w;
    crate::svg::drawing_svg(width, h * scale, |d| draw(d, prj, plan, origin, scale, highlight))
}
