//! The settings of a placed property (its property arrangement): text, format, text
//! box, alignment box, value and unit, position (`docs/architecture/properties.md`).

use crate::builtin::common::{int_in, num_in};
use crate::params::{optional, param, Args, Kind, Param};
use openecraft_core::geom::p;
use openecraft_core::model::*;
use openecraft_core::symbols::Anchor;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

/// The largest shift of a text from its symbol (`dx`, `dy`) in mm, either way.
const OFFSET_MAX: f32 = 1e6;

pub const PARAMS: &[Param] = &[
    param("id", Kind::Int, tr_const!("Symbol id")),
    param("key", Kind::Str, tr_const!("Property key")),
    optional("dx", Kind::Num, tr_const!("Offset from the base point in mm")),
    optional("dy", Kind::Num, tr_const!("Offset from the base point in mm")),
    optional("size", Kind::Num, tr_const!("Text height in mm")),
    optional("name", Kind::Bool, tr_const!("Show as \"Name: value\"")),
    optional("font", Kind::Str, tr_const!("Font: default or mono")),
    optional("width_factor", Kind::Num, tr_const!("Width of the letters to their usual width (0.1 to 10)")),
    optional("bold", Kind::Bool, tr_const!("Bold")),
    optional("italic", Kind::Bool, tr_const!("Italic")),
    optional("underline", Kind::Bool, tr_const!("Underline")),
    optional("color", Kind::Str, tr_const!("Colour as #RRGGBB (empty: the colour of the layer or the drawing)")),
    optional("layer", Kind::Str, tr_const!("Layer")),
    optional("hidden", Kind::Bool, tr_const!("Placed but not drawn")),
    optional("anchor", Kind::Str, tr_const!("Horizontal alignment: left, center or right")),
    optional("valign", Kind::Str, tr_const!("Vertical alignment: top, middle, baseline or bottom")),
    optional("angle", Kind::Num, tr_const!("Angle in degrees, counter-clockwise")),
    optional("line_spacing", Kind::Num, tr_const!("Distance of the lines in text heights")),
    optional("dock_gap", Kind::Num, tr_const!("Gap between docked texts in mm")),
    optional("languages", Kind::Str, tr_const!("Languages shown: source, stacked, side_by_side, neutral or a language code")),
    optional("box_size", Kind::Str, tr_const!("Text box size: project (with the margin of the project) or fitted")),
    optional("frame", Kind::Bool, tr_const!("Frame around the text")),
    optional("fill", Kind::Bool, tr_const!("Opaque background in the colour of the paper")),
    optional("leader", Kind::Bool, tr_const!("Leader line from the text to the symbol")),
    optional("box_width", Kind::Num, tr_const!("Fixed width in mm (0: as wide as the text)")),
    optional("box_height", Kind::Num, tr_const!("Fixed height in mm (0: as high as the text)")),
    optional("join_lines", Kind::Bool, tr_const!("Replace line breaks with blanks")),
    optional("no_hyphen", Kind::Bool, tr_const!("Do not divide long words")),
    optional("shrink", Kind::Bool, tr_const!("Shrink the text to fit the fixed width and height")),
    optional("unit", Kind::Str, tr_const!("Unit a quantity is shown in (empty: the unit of the property)")),
    optional("decimals", Kind::Int, tr_const!("Decimal places of numbers (-1: as stored)")),
    optional("blank_zero", Kind::Bool, tr_const!("Do not show a number that is zero")),
    optional("date_format", Kind::Str, tr_const!("Date format: iso, dmy or mdy")),
    optional("dock_to", Kind::Str, tr_const!("Property key of the text this one is docked to (empty: not docked)")),
    optional("dock_side", Kind::Str, tr_const!("Side of that text: above, below, left or right")),
    optional("centring", Kind::Int, tr_const!("How many of the first texts docked to this one are centred on it (0 to 3)")),
    optional("base", Kind::Str, tr_const!("Base point of the offset: insertion, centre or pin:<number>")),
    optional("x_from_column", Kind::Bool, tr_const!("X is the middle of the column of the page path")),
    optional("y_from_row", Kind::Bool, tr_const!("Y is the middle of the row of the page path")),
];

fn unknown(name: &str, value: &str) -> String {
    crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown value {} for {}", value, name))
}

fn choice<T: Copy>(a: &Args, name: &str, table: &[(&str, T)]) -> Result<Option<T>, String> {
    let Some(v) = a.str(name) else { return Ok(None) };
    table.iter().find(|(k, _)| k.eq_ignore_ascii_case(v.trim())).map(|(_, t)| Some(*t)).ok_or_else(|| unknown(name, v))
}

fn colour(v: &str) -> Result<Option<[u8; 3]>, String> {
    let v = v.trim().trim_start_matches('#');
    if v.is_empty() {
        return Ok(None);
    }
    let n = (v.len() == 6).then(|| u32::from_str_radix(v, 16).ok()).flatten().ok_or_else(|| unknown("color", v))?;
    Ok(Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]))
}

/// Sets the text settings (font, width factor, style, colour, layer, hidden) the
/// arguments name; the others stay.
fn apply_text(text: &mut PropText, a: &Args) -> Result<(), String> {
    let flag = |name: &str, field: &mut bool| {
        if a.value(name).is_some() {
            *field = a.flag(name);
        }
    };
    if let Some(font) = choice(a, "font", &[("default", PropFont::Default), ("mono", PropFont::Mono)])? {
        text.font = font;
    }
    if let Some(f) = num_in(a, "width_factor", *WIDTH_FACTOR.start(), *WIDTH_FACTOR.end())? {
        text.width_factor = f;
    }
    flag("bold", &mut text.bold);
    flag("italic", &mut text.italic);
    flag("underline", &mut text.underline);
    if let Some(c) = a.str("color") {
        text.color = colour(c)?;
    }
    if let Some(l) = a.str("layer") {
        text.layer = l.trim().into();
    }
    flag("hidden", &mut text.hidden);
    Ok(())
}

/// Sets the settings of an arrangement entry of the connection point designations or
/// the contact image the arguments name (the text settings, `size`, `angle`, `dx`
/// and `dy` as the shift).
pub fn apply_arranged(at: &mut ArrangedText, a: &Args) -> Result<(), String> {
    apply_text(&mut at.text, a)?;
    if let Some(size) = num_in(a, "size", 1.0, 10.0)? {
        at.size = size;
    }
    if let Some(angle) = num_in(a, "angle", -360.0, 360.0)? {
        at.angle = angle;
    }
    if let Some(dx) = num_in(a, "dx", -OFFSET_MAX, OFFSET_MAX)? {
        at.offset.x = dx;
    }
    if let Some(dy) = num_in(a, "dy", -OFFSET_MAX, OFFSET_MAX)? {
        at.offset.y = dy;
    }
    Ok(())
}

/// Sets the settings the arguments name; the others stay.
pub fn apply(pp: &mut PlacedProp, a: &Args) -> Result<(), String> {
    if let Some(dx) = num_in(a, "dx", -OFFSET_MAX, OFFSET_MAX)? {
        pp.offset.x = dx;
    }
    if let Some(dy) = num_in(a, "dy", -OFFSET_MAX, OFFSET_MAX)? {
        pp.offset.y = dy;
    }
    if let Some(size) = num_in(a, "size", 1.0, 10.0)? {
        pp.size = size;
    }
    let flag = |name: &str, field: &mut bool| {
        if a.value(name).is_some() {
            *field = a.flag(name);
        }
    };
    flag("name", &mut pp.name);
    apply_text(&mut pp.text, a)?;
    if let Some(h) = choice(a, "anchor", &[("left", Anchor::Left), ("center", Anchor::Center), ("centre", Anchor::Center), ("right", Anchor::Right)])? {
        pp.anchor = h;
    }
    if let Some(v) = choice(a, "valign", &[("top", PropVAlign::Top), ("middle", PropVAlign::Middle), ("baseline", PropVAlign::Baseline), ("bottom", PropVAlign::Bottom)])? {
        pp.format.valign = v;
    }
    if let Some(angle) = num_in(a, "angle", -360.0, 360.0)? {
        pp.format.angle = angle;
    }
    if let Some(s) = num_in(a, "line_spacing", 0.1, 10.0)? {
        pp.format.line_spacing = s;
    }
    if let Some(g) = num_in(a, "dock_gap", 0.0, 100.0)? {
        pp.format.dock_gap = g;
    }
    if let Some(l) = a.str("languages") {
        let l = l.trim();
        pp.format.languages = match l.to_ascii_lowercase().as_str() {
            "" | "source" => PropLanguages::Source,
            "stacked" => PropLanguages::Stacked,
            "side_by_side" => PropLanguages::SideBySide,
            "neutral" => PropLanguages::Neutral,
            _ => PropLanguages::One(l.into()),
        };
    }
    if let Some(s) = choice(a, "box_size", &[("project", PropBoxSize::Project), ("fitted", PropBoxSize::Fitted)])? {
        pp.text_box.size = s;
    }
    flag("frame", &mut pp.text_box.frame);
    flag("fill", &mut pp.text_box.fill);
    flag("leader", &mut pp.text_box.leader);
    if let Some(w) = num_in(a, "box_width", 0.0, 1000.0)? {
        pp.fit.width = w;
    }
    if let Some(h) = num_in(a, "box_height", 0.0, 1000.0)? {
        pp.fit.height = h;
    }
    flag("join_lines", &mut pp.fit.join_lines);
    flag("no_hyphen", &mut pp.fit.no_hyphen);
    flag("shrink", &mut pp.fit.shrink);
    if let Some(u) = a.str("unit") {
        pp.value.unit = u.trim().into();
    }
    if let Some(n) = int_in(a, "decimals", -1, 12)? {
        pp.value.decimals = u8::try_from(n).ok();
    }
    flag("blank_zero", &mut pp.value.blank_zero);
    if let Some(d) = choice(a, "date_format", &[("iso", DateFormat::Iso), ("dmy", DateFormat::Dmy), ("mdy", DateFormat::Mdy)])? {
        pp.value.date = d;
    }
    if let Some(to) = a.str("dock_to") {
        let to = to.trim();
        pp.position.dock = (!to.is_empty()).then(|| Dock { to: to.into(), side: pp.position.dock.as_ref().map_or(DockSide::Below, |d| d.side) });
        // A docked text is placed against the other one: its offset only adjusts that.
        if pp.position.dock.is_some() && a.num("dx").is_none() && a.num("dy").is_none() {
            pp.offset = p(0.0, 0.0);
        }
    }
    if let Some(side) = choice(a, "dock_side", &[("above", DockSide::Above), ("below", DockSide::Below), ("left", DockSide::Left), ("right", DockSide::Right)])? {
        if let Some(d) = pp.position.dock.as_mut() {
            d.side = side;
        }
    }
    if let Some(n) = int_in(a, "centring", 0, 3)? {
        pp.position.centring = n as u8;
    }
    if let Some(b) = a.str("base") {
        let b = b.trim().to_ascii_lowercase();
        pp.position.base = match b.as_str() {
            "" | "insertion" => PropBase::Insertion,
            "centre" | "center" => PropBase::Centre,
            _ => b.strip_prefix("pin:").and_then(|n| n.trim().parse().ok()).map(PropBase::Pin).ok_or_else(|| unknown("base", &b))?,
        };
    }
    flag("x_from_column", &mut pp.position.x_from_column);
    flag("y_from_row", &mut pp.position.y_from_row);
    Ok(())
}

/// The settings of a placed property that differ from the defaults, as a JSON object.
pub fn settings_json(pp: &PlacedProp) -> Value {
    let mut v = serde_json::to_value(pp).unwrap_or_else(|_| json!({}));
    if let Some(o) = v.as_object_mut() {
        for k in ["key", "offset", "size", "anchor", "name"] {
            o.remove(k);
        }
    }
    v
}

#[cfg(test)]
mod tests;
