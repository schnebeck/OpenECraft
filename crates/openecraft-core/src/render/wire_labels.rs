//! The placed labels of the wires of a page (number, colour, cross-section and the other
//! kinds of [`WireLabelKind`]): their texts as drawn and the areas they cover, by which
//! the editor picks and drags them.

use super::*;

/// Narrowest empty label, in letters, so that it can be picked.
const EMPTY_LETTERS: f32 = 3.0;

/// A placed label of a wire as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedWireLabel {
    pub wire: u64,
    /// Index of the label among the labels of the wire.
    pub index: usize,
    pub text: String,
    /// The anchor point of the text: attachment on the wire plus the label's offset.
    pub pos: P,
    /// Anchor point of every line with its text, wrapped at the width of the label.
    pub lines: Vec<(P, String)>,
    pub style: TextStyle,
    pub color: Option<[u8; 3]>,
    pub layer: String,
    /// Width of the text box (0: as wide as the text).
    pub width: f32,
    /// The label is drawn: it has a text and is not hidden.
    pub visible: bool,
}

impl PlacedWireLabel {
    /// Corners of the area the text covers, turned with it; an empty label is three
    /// letters wide.
    pub fn corners(&self) -> [P; 4] {
        let size = self.style.size;
        let text_w = self.lines.iter().map(|(_, l)| text::drawn_width(l, size, self.style.bold)).fold(0.0, f32::max);
        let w = if self.width > 0.0 {
            self.width
        } else if self.text.is_empty() {
            size * text::LETTER * EMPTY_LETTERS
        } else {
            text_w
        };
        let (x0, x1) = match self.style.h {
            Anchor::Left => (0.0, w),
            Anchor::Center => (-w / 2.0, w / 2.0),
            Anchor::Right => (-w, 0.0),
        };
        let h = size * 0.7;
        let below = (self.lines.len().max(1) - 1) as f32 * size * LINE_PITCH;
        [p(x0, -h), p(x1, -h), p(x1, h + below), p(x0, h + below)].map(|q| self.pos + text::rotate(q, self.style.angle))
    }

    /// Axis-aligned area of the text.
    pub fn bounds(&self) -> R {
        let mut r = R::nothing();
        for q in self.corners() {
            r.extend(q);
        }
        r
    }
}

/// Distance of the lines of a wrapped label, in text heights.
const LINE_PITCH: f32 = 1.4;

/// The placed labels of the wires of a page that are drawn, in drawing order. The
/// number comes from the wire numbering, colour and cross-section from the potential
/// where the label shows the resulting value (`nets`, `open`: the two netlists).
pub fn placed_wire_labels(prj: &Project, nets: (&netlist::Netlist, &netlist::Netlist), page_i: usize) -> Vec<PlacedWireLabel> {
    let mut v = all_wire_labels(prj, nets, page_i, None);
    v.retain(|l| l.visible);
    v
}

/// Every valid placed label of the wires of a page, also those without a text or hidden
/// (`visible` tells), in drawing order; `only`: of these wires alone.
pub fn all_wire_labels(prj: &Project, (nets, open): (&netlist::Netlist, &netlist::Netlist), page_i: usize, only: Option<&std::collections::BTreeSet<u64>>) -> Vec<PlacedWireLabel> {
    let page = &prj.pages[page_i];
    let wires = || page.wires.iter().filter(|w| only.is_none_or(|o| o.contains(&w.id)));
    // The number of a connection is on its definition points, not on its wires.
    let numbers = wires().any(|w| w.labels.iter().any(|l| l.kind == WireLabelKind::Number)).then(|| wirenum::wire_numbers(prj, open, Some(page_i)));
    let mut out = Vec::new();
    for w in wires() {
        let resulting = w.labels.iter().any(WireLabel::is_resulting).then(|| crate::potentials::props_of_wire(prj, nets, open, w.id));
        for (index, label) in w.labels.iter().enumerate().filter(|(_, l)| l.is_valid()) {
            let text = match (label.kind, &resulting) {
                (WireLabelKind::Color, Some(r)) if !r.color.is_empty() => &r.color,
                (WireLabelKind::CrossSection, Some(r)) if !r.cross_section.is_empty() => &r.cross_section,
                (WireLabelKind::Number, _) => numbers.as_ref().and_then(|n| n.get(&w.id)).map_or("", String::as_str),
                _ => label.text(w),
            };
            let style = TextStyle {
                size: label.size,
                h: label.anchor,
                v: VAnchor::Middle,
                angle: label.angle,
                bold: label.text.bold,
                italic: label.text.italic,
                underline: label.text.underline,
                width: label.text.factor(),
                font: label.text.font,
            };
            let pos = label.position(w);
            let lines = crate::props::layout::wrap(text, label.size, label.text.factor(), label.width.max(0.0), true)
                .into_iter()
                .enumerate()
                .map(|(i, l)| (pos + text::rotate(p(0.0, i as f32 * label.size * LINE_PITCH), label.angle), l))
                .collect();
            let visible = !text.is_empty() && !label.text.hidden;
            out.push(PlacedWireLabel { wire: w.id, index, text: text.to_string(), pos, lines, style, color: label.color, layer: label.text.layer.clone(), width: label.width.max(0.0), visible });
        }
    }
    out
}

/// Draws the labels of [`placed_wire_labels`] on the layers they are on (`export`: a print
/// or an export, which leaves out the layers that are not printed).
pub(super) fn draw(d: &mut dyn Draw, prj: &Project, nets: (&netlist::Netlist, &netlist::Netlist), page_i: usize, export: bool) {
    for l in placed_wire_labels(prj, nets, page_i) {
        if !graphics::shown(prj, &l.layer, export) {
            continue;
        }
        let layer = Some(l.layer.as_str()).filter(|n| !n.is_empty());
        d.item(Some(l.wire));
        d.layer(layer);
        let own = l.color.or_else(|| layer.and_then(|n| graphics::color(prj, n)));
        for (q, line) in &l.lines {
            d.styled_text(*q, line, &l.style, own.map_or(Ink::Text, Ink::Color));
        }
        d.layer(None);
    }
}

#[cfg(test)]
mod tests;
