//! Data of `crate::wiring` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use crate::geom::{p, P};
use crate::symbols::Anchor;
use super::Wire;

/// A placed label reads its text from its owning wire, including after edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WireLabelKind {
    #[default]
    Core,
    Cable,
    Number,
    /// The resulting colour (`potentials::props_of_wire`, `resulting_color` of
    /// `get_page`): the wire's own, else one set on another wire of its run, else a
    /// cable core's from its cable and core designation, else its connection class's or
    /// that of a wire of its run, else the potential's, else the
    /// wire defaults (never for PE, nor for a defined potential without a colour).
    Color,
    /// The resulting cross-section, like `Color` (`resulting_cross_section`).
    CrossSection,
    /// A kind of a later version: loads, draws nothing.
    #[serde(other)]
    Unknown,
}

impl WireLabelKind {
    pub const ALL: [Self; 5] = [Self::Core, Self::Cable, Self::Number, Self::Color, Self::CrossSection];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WireLabel {
    pub kind: WireLabelKind,
    /// Attachment along the wire, from 0 at `a` to 1 at `b`.
    pub along: f32,
    /// Drawing offset from the attachment, in mm.
    pub offset: P,
    pub size: f32,
    pub anchor: Anchor,
    pub angle: f32,
    pub color: Option<[u8; 3]>,
    /// Width of the text box in mm: the text wraps at it; 0 = one line as wide as the text.
    #[serde(skip_serializing_if = "is_no_width")]
    pub width: f32,
    /// Font, style, layer and visibility (its colour is [`WireLabel::color`]).
    #[serde(skip_serializing_if = "super::is_zero")]
    pub text: super::PropText,
}

fn is_no_width(v: &f32) -> bool {
    *v <= 0.0
}

impl Default for WireLabel {
    fn default() -> Self {
        Self { kind: WireLabelKind::Core, along: 0.5, offset: p(0., -1.), size: 1.8, anchor: Anchor::Left, angle: 0., color: None, width: 0., text: Default::default() }
    }
}

impl WireLabel {
    pub fn attachment(&self, wire: &Wire) -> P {
        wire.point_at(self.along)
    }

    pub fn position(&self, wire: &Wire) -> P {
        self.attachment(wire) + self.offset
    }

    /// The value set on the wire itself; colour and cross-section are drawn with the
    /// resulting value when there is one, the number with that of a definition point (`render`).
    pub fn text<'a>(&self, wire: &'a Wire) -> &'a str {
        match self.kind {
            WireLabelKind::Core => &wire.core,
            WireLabelKind::Cable => &wire.cable,
            // On the definition points of its connection (`render`).
            WireLabelKind::Number => "",
            WireLabelKind::Color => &wire.color,
            WireLabelKind::CrossSection => &wire.cross_section,
            WireLabelKind::Unknown => "",
        }
    }

    /// Whether the text is the resulting value of the connection rather than the wire's own.
    pub fn is_resulting(&self) -> bool {
        matches!(self.kind, WireLabelKind::Color | WireLabelKind::CrossSection)
    }

    pub fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.along) && self.offset.x.is_finite() && self.offset.y.is_finite()
            && self.size.is_finite() && self.size >= 0.5 && self.angle.is_finite() && self.width.is_finite()
    }

    /// Keeps the drawing position when its wire is joined to another wire.
    pub fn rebase(&mut self, from: &Wire, a: P, b: P) {
        let at = self.attachment(from);
        let pos = at + self.offset;
        let dir = b - a;
        let len2 = dir.x * dir.x + dir.y * dir.y;
        self.along = if len2 > 0.0 { (((at - a).x * dir.x + (at - a).y * dir.y) / len2).clamp(0., 1.) } else { 0. };
        self.offset = pos - (a + dir * self.along);
    }
}

/// Mark of a wire, keyed by its two ends (connection points `tag:pin`, bound to their devices by id in memory).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WiringMark {
    pub from: super::device_ref::DeviceText,
    pub to: super::device_ref::DeviceText,
    pub mark: Mark,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Properties of the wire when it was marked.
    pub color: String,
    pub cross_section: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mark {
    #[default]
    Done,
    /// Could not be wired (wrong length, missing part …), see the note.
    Problem,
}

#[cfg(test)]
mod tests;
