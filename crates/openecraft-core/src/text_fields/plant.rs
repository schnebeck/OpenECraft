//! The names of the plant layout of field wiring as its text mode shows them: of the outlines,
//! the segments (with their fill) and the places, each told apart by
//! [`TextOf::key`](crate::field::draw::TextOf::key). Where and how each is drawn is kept in its
//! [`FieldText`]: moved from its automatic place, turned, sized (in metres of the plant), bold
//! or italic; Reset takes it back to the place and look the plant layout gives it. Places,
//! angles and heights here are in drawing units at `scale` units per metre.

use super::{field, normal_angle, FieldKey, Format, TextField};
use crate::field::draw::{self, TextOf};
use crate::field::{Field, FieldText, Plan};
use crate::geom::{p, P};
use crate::render::readability;
use openecraft_i18n::tr;

/// The name of a kind of text, in the language of the user.
fn name(of: TextOf) -> String {
    match of {
        TextOf::Outline(_) => tr("Outline"),
        TextOf::Segment(_) => tr("Segment"),
        TextOf::Place(_) => tr("Place"),
    }
    .to_string()
}

/// The names of the plant layout as drawn at `scale`, in reading order.
pub fn fields(f: &Field, plan: &Plan, scale: f32) -> Vec<TextField> {
    let mut out: Vec<TextField> = draw::texts(f, plan, P::default(), scale)
        .into_iter()
        .map(|t| {
            let empty = t.text.trim().is_empty();
            let base = readability::baseline_of(t.pos, &t.style);
            let corners = if empty { readability::empty_frame(t.pos, &t.style) } else { readability::text_corners(t.pos, &t.text, &t.style) };
            field(t.of.key(), FieldKey::Element, name(t.of), t.text, corners, empty, base)
        })
        .collect();
    out.sort_by(|a, b| (a.bounds.min.y, a.bounds.min.x).partial_cmp(&(b.bounds.min.y, b.bounds.min.x)).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Changes how text `key` is shown: every change of a name's place or look goes through here.
/// True when anything changed.
pub fn edit_text(f: &mut Field, key: u64, edit: impl FnOnce(&mut FieldText)) -> bool {
    let Some(t) = TextOf::from_key(key).text_mut(f) else { return false };
    let before = t.clone();
    edit(t);
    *t != before
}

/// Where text `key` is moved from its automatic place.
pub fn origin(f: &Field, key: u64, scale: f32) -> P {
    TextOf::from_key(key).text(f).and_then(|t| t.offset).map_or(P::default(), |o| p(o[0], o[1]) * scale)
}

/// Moves text `key` to `at` from its automatic place.
pub fn place(f: &mut Field, key: u64, at: P, scale: f32) -> bool {
    edit_text(f, key, |t| t.offset = Some([at.x / scale, at.y / scale]))
}

/// Height, bold, italic and angle of text `key` as drawn at `scale`.
pub fn format_of(f: &Field, plan: &Plan, key: u64, scale: f32) -> Format {
    let of = TextOf::from_key(key);
    let Some(t) = draw::texts(f, plan, P::default(), scale).into_iter().find(|t| t.of == of) else { return Format::default() };
    Format { size: Some(t.style.size), bold: Some(t.style.bold), italic: Some(t.style.italic), angle: Some(t.style.angle), ..Format::default() }
}

/// Sets what `fmt` holds of the settings of text `key` (a height in drawing units at `scale`).
pub fn set_format(f: &mut Field, key: u64, fmt: &Format, scale: f32) -> bool {
    edit_text(f, key, |t| {
        if let Some(s) = fmt.size {
            t.size = s.max(0.5) / scale;
        }
        if let Some(b) = fmt.bold {
            t.bold = b;
        }
        if let Some(i) = fmt.italic {
            t.italic = i;
        }
        if let Some(a) = fmt.angle {
            t.angle = normal_angle(a);
        }
    })
}

/// Takes text `key` back to the place and look the plant layout gives it.
pub fn reset(f: &mut Field, key: u64) -> bool {
    edit_text(f, key, |t| *t = FieldText::default())
}

/// The point of the object of text `key` nearest to `q`: the first corner of an outline, the
/// middle of a segment, the node of a place.
pub fn owner_point(f: &Field, key: u64, scale: f32) -> Option<P> {
    let node = |id: u64| f.node(id).map(|n| p(n.x, n.y) * scale);
    match TextOf::from_key(key) {
        TextOf::Outline(id) => f.outlines.iter().find(|o| o.id == id).and_then(|o| o.points.first()).map(|q| p(q[0], q[1]) * scale),
        TextOf::Segment(id) => f.segments.iter().find(|s| s.id == id).and_then(|s| Some((node(s.a)? + node(s.b)?) * 0.5)),
        TextOf::Place(i) => f.places.get(i).and_then(|pl| node(pl.node)),
    }
}

#[cfg(test)]
mod tests;
