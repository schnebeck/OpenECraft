//! The text fields of the symbols and wires of a schematic page as text mode shows them
//! (`openecraft_core::text_fields`): listed, moved, formatted and reset by name.

use super::anchor_code;
use crate::builtin::common::*;
use crate::params::Args;
use openecraft_core::geom::p;
use openecraft_core::model::Project;
use openecraft_core::symbols::Anchor;
use openecraft_core::text_fields::{self, FieldKey, Format, TextField};
use openecraft_i18n::{tr, tr_fmt};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn mm(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

fn format_json(f: &Format) -> Value {
    json!({
        "size": f.size.map(mm),
        "bold": f.bold,
        "italic": f.italic,
        "align": f.anchor.map(anchor_code),
        "angle": f.angle.map(mm),
        "layer": f.layer,
        "box_width": f.width.map(mm),
    })
}

fn field_json(prj: &Project, page_i: usize, f: &TextField) -> Value {
    json!({
        "id": f.owner,
        "field": f.key.id(),
        "name": f.name,
        "text": f.text,
        "empty": f.empty,
        "x": mm(f.bounds.min.x),
        "y": mm(f.bounds.min.y),
        "width": mm(f.bounds.width()),
        "height": mm(f.bounds.height()),
        "format": format_json(&text_fields::format_of(prj, page_i, f.owner, f.key)),
    })
}

/// The field named by the arguments `id` and `field` on page `page_i`, as it is now.
fn field_of(prj: &Project, page_i: usize, a: &Args) -> Result<TextField, String> {
    let id = a.int("id").unwrap_or_default() as u64;
    let name = a.req("field");
    let key = FieldKey::parse(name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown text field: {} (tag, prop:<n>, pin:<n>, only_pin, name, cross_reference, contact_image, symbol:<n>, label:<n>, core or cable)", name)))?;
    let page = &prj.pages[page_i];
    if !page.symbols.iter().any(|s| s.id == id) && !page.wires.iter().any(|w| w.id == id) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol or wire with id {} on this page", id)));
    }
    text_fields::page_fields(prj, page_i, Some(&BTreeSet::from([id])))
        .into_iter()
        .find(|f| f.key == key)
        .ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Symbol or wire {} has no text field {}", id, key.id())))
}

pub(super) fn list_text_fields(prj: &Project, a: &Args) -> Result<Value, String> {
    let i = page_index(prj, a.req("page"))?;
    let owners = match a.int("id") {
        Some(id) => {
            let page = &prj.pages[i];
            let id = id as u64;
            if !page.symbols.iter().any(|s| s.id == id) && !page.wires.iter().any(|w| w.id == id) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol or wire with id {} on this page", id)));
            }
            Some(BTreeSet::from([id]))
        }
        None => None,
    };
    let fields = text_fields::page_fields(prj, i, owners.as_ref());
    Ok(json!({ "fields": fields.iter().map(|f| field_json(prj, i, f)).collect::<Vec<_>>() }))
}

pub(super) fn move_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let f = field_of(prj, i, a)?;
    let (dx, dy) = (num_in(a, "dx", -10_000.0, 10_000.0)?.unwrap_or(0.0), num_in(a, "dy", -10_000.0, 10_000.0)?.unwrap_or(0.0));
    text_fields::move_by(prj, i, f.owner, f.key, p(dx, dy));
    text_fields::drop_given(prj, &BTreeSet::from([f.owner]));
    let moved = field_of(prj, i, a)?;
    Ok(field_json(prj, i, &moved))
}

pub(super) fn format_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let f = field_of(prj, i, a)?;
    let anchor = match a.str("align") {
        None => None,
        Some(v) => Some(match v.trim().to_ascii_lowercase().as_str() {
            "left" => Anchor::Left,
            "center" | "centre" => Anchor::Center,
            "right" => Anchor::Right,
            _ => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown alignment: {}", v))),
        }),
    };
    let layer = a.str("layer").map(str::trim).map(String::from);
    if let Some(l) = layer.as_deref().filter(|l| !l.is_empty()) {
        if !prj.layers.iter().any(|x| x.name == l) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No layer named {}", l)));
        }
    }
    let bool_arg = |name: &str| a.value(name).and_then(Value::as_bool);
    let format = Format {
        size: num_in(a, "size", 0.5, 100.0)?,
        bold: bool_arg("bold"),
        italic: bool_arg("italic"),
        anchor,
        angle: a.num("angle").filter(|v| v.is_finite()).map(|v| v.rem_euclid(360.0)),
        layer,
        width: num_in(a, "box_width", 0.0, 1_000.0)?,
    };
    if format == Format::default() {
        return Err(tr("Give at least one setting: size, bold, italic, align, angle, layer or box_width").to_string());
    }
    if !text_fields::set_format(prj, i, f.owner, f.key, &format) {
        return Err(tr_fmt!("Text field {} keeps none of the settings given", f.key.id()));
    }
    text_fields::drop_given(prj, &BTreeSet::from([f.owner]));
    let formatted = field_of(prj, i, a)?;
    Ok(field_json(prj, i, &formatted))
}

pub(super) fn reset_text(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let f = field_of(prj, i, a)?;
    let reset = text_fields::reset(prj, i, f.owner, f.key);
    let now = field_of(prj, i, a)?;
    Ok(json!({ "reset": reset, "field": field_json(prj, i, &now) }))
}

pub(super) fn copy_text_settings(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let i = editable(prj, a.req("page"))?;
    let from = a.int("id").unwrap_or_default() as u64;
    let to: BTreeSet<u64> = a.ids("ids").into_iter().filter(|id| *id != from).collect();
    if let Some(id) = std::iter::once(&from).chain(&to).find(|id| !prj.pages[i].symbols.iter().any(|s| s.id == **id)) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No symbol or wire with id {} on this page", id)));
    }
    let left = text_fields::copy_settings(prj, i, from, &to);
    text_fields::drop_given(prj, &to);
    Ok(json!({ "changed": to.len() - left, "other_symbol": left }))
}

#[cfg(test)]
mod tests;
