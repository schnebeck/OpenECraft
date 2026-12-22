//! The texts of a symbol as the symbol editor shows them in text mode: its texts, fields and
//! property blocks ([`Prim::Text`], [`Prim::Field`], [`Prim::PropertyBlock`]), each told
//! apart by its index in the elements of the symbol. What they keep is what the element
//! keeps: place, height, alignment and angle; they have no bold, italic, layer or box width.
//! Their frames enclose what the symbol draws of them on a symbol placed upright.

use super::{field, normal_angle, FieldKey, Format, TextField};
use crate::geom::P;
use crate::model::SymbolInst;
use crate::render::{self, readability, Ink, TextStyle, VAnchor};
use crate::symbols::{Anchor, BlockRow, FieldKind, Prim};
use openecraft_i18n::tr;

/// The name of a text element, in the language of the user.
pub fn name(prim: &Prim) -> String {
    match prim {
        Prim::Text { .. } => tr("Text"),
        Prim::Field { kind, .. } => return field_name(*kind),
        _ => tr("Attribute block"),
    }
    .to_string()
}

/// The name of a text the graphics write from the device, in the language of the user.
pub fn field_name(kind: FieldKind) -> String {
    match kind {
        FieldKind::Tag => tr("Device tag"),
        FieldKind::TagName => tr("Device name only"),
        FieldKind::Product(_) => tr("Product designation levels"),
        FieldKind::Label => tr("Label"),
        FieldKind::FunctionText => tr("Function text"),
        FieldKind::Pin(_) => tr("Connection point"),
    }
    .to_string()
}

/// What the element shows on the symbol `preview` (the rows of a property block one a line).
fn shown(prim: &Prim, preview: &SymbolInst) -> Option<String> {
    Some(match prim {
        Prim::Text { text, .. } => text.clone(),
        Prim::Field { kind, .. } => render::field_text(preview, *kind, None),
        Prim::PropertyBlock(b) => b
            .rows
            .iter()
            .map(|r| match r {
                BlockRow::Property(key) => preview.values.get(key).cloned().unwrap_or_default(),
                BlockRow::Field(kind) => render::field_text(preview, *kind, None),
                BlockRow::Text(t) => t.clone(),
            })
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    })
}

/// Place, height, alignment and angle of a text element.
fn placed(prim: &Prim) -> Option<(P, f32, Anchor, f32)> {
    match prim {
        Prim::Text { pos, size, anchor, angle, .. } | Prim::Field { pos, size, anchor, angle, .. } => Some((*pos, *size, *anchor, angle.unwrap_or(0.0))),
        Prim::PropertyBlock(b) => Some((b.pos, b.size, b.anchor, b.angle)),
        _ => None,
    }
}

/// The texts of the elements `prims` as drawn on `preview`, the symbol placed upright that the
/// symbol editor shows, in their order.
pub fn fields(prims: &[Prim], preview: &SymbolInst) -> Vec<TextField> {
    prims
        .iter()
        .enumerate()
        .filter_map(|(i, prim)| {
            let (pos, size, anchor, angle) = placed(prim)?;
            let text = shown(prim, preview)?;
            let draw = |d: &mut dyn render::Draw| render::draw_prims(d, std::slice::from_ref(prim), preview, Ink::Line);
            let drawn = readability::drawn_frame(draw);
            let empty = drawn.is_none();
            let style = TextStyle { angle, ..TextStyle::plain(size, anchor, VAnchor::Middle) };
            let corners = drawn.unwrap_or_else(|| readability::empty_frame(pos, &style));
            let base = readability::first_baseline(draw).unwrap_or_else(|| readability::baseline_of(pos, &style));
            Some(field(i as u64, FieldKey::Element, name(prim), text, corners, empty, base))
        })
        .collect()
}

/// Where the element is placed.
pub fn origin(prim: &Prim) -> P {
    placed(prim).map_or(P::default(), |(pos, ..)| pos)
}

/// Puts a text element at `at`.
pub fn place(prim: &mut Prim, at: P) {
    match prim {
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos = at,
        Prim::PropertyBlock(b) => b.pos = at,
        _ => {}
    }
}

/// Height, alignment and angle of a text element.
pub fn format_of(prim: &Prim) -> Format {
    let Some((_, size, anchor, angle)) = placed(prim) else { return Format::default() };
    Format { size: Some(size), anchor: Some(anchor), angle: Some(angle), ..Format::default() }
}

/// Sets what `f` holds of the height, alignment and angle of a text element. A text or field
/// without an angle stays upright when the symbol is turned; it keeps none while it is given 0°.
pub fn set_format(prim: &mut Prim, f: &Format) {
    let (size, anchor, angle) = match prim {
        Prim::Text { size, anchor, angle, .. } | Prim::Field { size, anchor, angle, .. } => {
            if let Some(a) = f.angle {
                *angle = Some(normal_angle(a)).filter(|a| *a != 0.0 || angle.is_some());
            }
            (size, anchor, None)
        }
        Prim::PropertyBlock(b) => {
            // The rows keep following each other across the turned text.
            if let Some(a) = f.angle {
                let (sin, cos) = (normal_angle(a) - b.angle).to_radians().sin_cos();
                // Counter-clockwise on the page, y down.
                b.step = P { x: b.step.x * cos + b.step.y * sin, y: b.step.y * cos - b.step.x * sin };
            }
            (&mut b.size, &mut b.anchor, Some(&mut b.angle))
        }
        _ => return,
    };
    if let Some(s) = f.size {
        *size = s.max(0.5);
    }
    if let Some(a) = f.anchor {
        *anchor = a;
    }
    if let (Some(a), Some(angle)) = (f.angle, angle) {
        *angle = normal_angle(a);
    }
}

#[cfg(test)]
mod tests;
