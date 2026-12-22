//! The texts of a title block as its editor shows them in text mode (Forms › Title blocks):
//! its text elements ([`FormItem::Text`]), fixed labels and fields with placeholders alike,
//! each told apart by its index in the elements of the form. What they keep is what the
//! element keeps: place, height, bold, italic, alignment and angle (the most width that shrinks
//! a long value stays in the properties of the element). Their frames enclose what the form
//! draws of them with the values of a page.

use super::{field, normal_angle, FieldKey, Format, TextField};
use crate::forms::{self, FormItem};
use crate::geom::P;
use crate::render::{readability, TextStyle, VAnchor};
use openecraft_i18n::tr;

/// The text elements of `items` as drawn with the placeholders filled by `value`.
pub fn fields(items: &[FormItem], value: &dyn Fn(&str) -> String) -> Vec<TextField> {
    let ctx = forms::Context { logo: None, page_type: None, value };
    items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| {
            let FormItem::Text { pos, text, size, anchor, label, bold, italic, angle, .. } = it else { return None };
            let draw = |d: &mut dyn crate::render::Draw| forms::draw_items(d, std::slice::from_ref(it), P::default(), 1.0, &ctx);
            let drawn = readability::drawn_frame(draw);
            let style = TextStyle { angle: *angle, bold: *bold, italic: *italic, ..TextStyle::plain(*size, *anchor, VAnchor::Middle) };
            let corners = drawn.unwrap_or_else(|| readability::empty_frame(*pos, &style));
            let name = if *label { tr("Label") } else { tr("Text") };
            let name = if text.chars().count() > 24 { name.to_string() } else { format!("{name}: {text}") };
            let base = readability::first_baseline(draw).unwrap_or_else(|| readability::baseline_of(*pos, &style));
            Some(field(i as u64, FieldKey::Element, name, value(text), corners, drawn.is_none(), base))
        })
        .collect()
}

/// Where a text element is placed.
pub fn origin(item: &FormItem) -> P {
    if let FormItem::Text { pos, .. } = item { *pos } else { P::default() }
}

/// Puts a text element at `at`.
pub fn place(item: &mut FormItem, at: P) {
    if let FormItem::Text { pos, .. } = item {
        *pos = at;
    }
}

/// Height, bold, italic, alignment and angle of a text element.
pub fn format_of(item: &FormItem) -> Format {
    let FormItem::Text { size, anchor, bold, italic, angle, .. } = item else { return Format::default() };
    Format { size: Some(*size), bold: Some(*bold), italic: Some(*italic), anchor: Some(*anchor), angle: Some(*angle), ..Format::default() }
}

/// Sets what `f` holds of the settings of a text element.
pub fn set_format(item: &mut FormItem, f: &Format) {
    let FormItem::Text { size, anchor, bold, italic, angle, .. } = item else { return };
    if let Some(s) = f.size {
        *size = s.max(0.5);
    }
    if let Some(b) = f.bold {
        *bold = b;
    }
    if let Some(i) = f.italic {
        *italic = i;
    }
    if let Some(a) = f.anchor {
        *anchor = a;
    }
    if let Some(a) = f.angle {
        *angle = normal_angle(a);
    }
}

#[cfg(test)]
mod tests;
