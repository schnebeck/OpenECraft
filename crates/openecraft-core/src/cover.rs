//! Cover sheets drawn as the user draws them (#1362): the built-in layout of a cover sheet (title,
//! description, the box of company, author, date, revision and number of pages) is drawn by
//! `render` from the project data; [`edit_layout`] puts it on the page as texts and a rectangle
//! that the user moves, changes and deletes like any other, their values special texts
//! (`{company}`, `{sheets}`, …) that follow the project. The page property [`LAYOUT`] says which
//! of the two a cover sheet draws; the logo of the project stays where its settings place it.

use crate::geom::{p, P};
use crate::model::{Page, PageKind, Project, Shape, ShapeKind, TextItem, VAnchor};
use crate::model::ops::Clip;
use crate::page_templates::{self, PageTemplate};
use crate::properties::{self, Object};
use crate::symbols::Anchor;
use openecraft_i18n::{tr, tr_fmt};
use std::collections::BTreeSet;

/// The page property that gives a cover sheet a layout of its own: `own`; empty or `built_in`: the
/// built-in layout.
pub const LAYOUT: &str = "page.cover_layout";
/// The value of [`LAYOUT`] of a cover sheet drawn as the user draws it.
pub const OWN: &str = "own";

/// Whether the cover sheet `page` draws its own layout instead of the built-in one.
pub fn own_layout(prj: &Project, page: &Page) -> bool {
    page.kind == PageKind::Cover && properties::get(prj, &Object::Page(page.id), LAYOUT) == OWN
}

/// The places of the built-in layout in the drawing area `a` of a frame: its middle, the scale of
/// its height against the 240 mm of A3 and the height of a line of the layout of A3 there.
fn places(a: crate::geom::R) -> (f32, impl Fn(f32) -> f32) {
    let k = a.height() / 240.0;
    (a.center().x, move |y: f32| a.min.y + (y - 15.0) * k)
}

/// The rows of the box of the built-in layout: the name of each and its value.
pub fn rows(prj: &Project) -> Vec<(String, String)> {
    let info = &prj.info;
    vec![
        (tr("Company").to_string(), info.company.clone()),
        (tr("Created by").to_string(), info.creator.clone()),
        (tr("Date").to_string(), info.date.clone()),
        (tr("Revision").to_string(), info.revision.clone()),
        (tr("Number of pages").to_string(), prj.pages.len().to_string()),
    ]
}

/// The special texts of the values of [`rows`], in their order.
const ROW_FIELDS: [&str; 5] = ["{company}", "{creator}", "{date}", "{revision}", "{sheets}"];
/// Height of a row, size of its texts and the space around them in the box (mm).
pub const ROW: (f32, f32, f32) = (9.0, 3.5, 3.0);

/// The half width of the box of the rows `rows` in the drawing area `a`: wide enough for the
/// longest name and value, at least 100 mm.
pub fn box_half_width(rows: &[(String, String)], a: crate::geom::R) -> f32 {
    let (_, size, pad) = ROW;
    let longest = rows.iter().map(|(k, v)| crate::text::est_width(k, size).max(crate::text::est_width(v, size))).fold(0.0, f32::max);
    (longest + 5.0 + 2.0 * pad).max(100.0).min(a.width() / 2.0 - 5.0)
}

/// The built-in layout of the cover sheet of frame `frame` as items of a page: the title and
/// the description as special texts, the names of the rows as texts and their values as special
/// texts, and the box around them.
pub fn content(prj: &Project, frame: &crate::frame::PlotFrame) -> Clip {
    let a = frame.area();
    let (cx, at) = places(a);
    let text = |pos: P, text: &str, size: f32, align: Anchor| TextItem { pos, text: text.to_string(), size, align, valign: VAnchor::Middle, ..TextItem::default() };
    let mut texts = vec![text(p(cx, at(80.0)), "{project}", 10.0, Anchor::Center)];
    texts.push(TextItem { valign: VAnchor::Top, ..text(p(cx, at(100.0) - 2.5), "{project.description}", 5.0, Anchor::Center) });
    let rows = rows(prj);
    let (row, size, pad) = ROW;
    let top = at(150.0);
    for (i, ((name, _), field)) in rows.iter().zip(ROW_FIELDS).enumerate() {
        let y = top + pad + (i as f32 + 0.5) * row;
        texts.push(text(p(cx - 5.0, y), name, size, Anchor::Right));
        texts.push(text(p(cx + 5.0, y), field, size, Anchor::Left));
    }
    let half = box_half_width(&rows, a);
    // Ids of their own in the clip, which a paste maps to new ones.
    for (i, t) in texts.iter_mut().enumerate() {
        t.id = i as u64 + 1;
    }
    let frame_box = Shape { id: texts.len() as u64 + 1, kind: ShapeKind::Rect, a: p(cx - half, top), b: p(cx + half, top + rows.len() as f32 * row + 2.0 * pad), width: 0.25, ..Shape::default() };
    Clip { texts, shapes: vec![frame_box], ..Clip::default() }
}

/// Puts the built-in layout of the cover sheet `page_i` on the page as its own texts and
/// rectangle and switches the built-in one off ([`LAYOUT`]); gives the ids of the new items.
/// Refused for a page that is no cover sheet or has its own layout already.
pub fn edit_layout(prj: &mut Project, page_i: usize) -> Result<BTreeSet<u64>, String> {
    let page = prj.pages.get(page_i).ok_or_else(|| tr("No such page").to_string())?;
    if page.kind != PageKind::Cover {
        return Err(tr_fmt!("Page {} is no cover sheet", page.name));
    }
    if own_layout(prj, page) {
        return Err(tr_fmt!("The cover sheet {} has its own layout already", page.name));
    }
    let id = page.id;
    let clip = content(prj, &crate::frame::of_page(prj, page_i));
    let ids = crate::ops::paste(prj, page_i, &clip, clip.bounds().min);
    properties::set(prj, &Object::Page(id), LAYOUT, OWN)?;
    Ok(ids)
}

/// A copy of the page template `name` under the new name `new_name` ([`page_templates::copy`]):
/// a cover sheet that draws the built-in layout gets that layout as its content, texts and a box
/// the user changes, and draws its own.
pub fn copy_template(prj: &Project, name: &str, new_name: &str) -> Result<PageTemplate, String> {
    let mut t = page_templates::copy(prj, name, new_name)?;
    if t.kind == PageKind::Cover && t.values.get(LAYOUT).map(String::as_str) != Some(OWN) {
        let frame = if t.frame.is_empty() { crate::frame::project_default(prj) } else { crate::frame::find(prj, &t.frame) };
        let clip = content(prj, &frame);
        let base = max_id(&t.content);
        t.content.texts.extend(clip.texts.into_iter().map(|mut x| {
            x.id += base;
            x
        }));
        t.content.shapes.extend(clip.shapes.into_iter().map(|mut x| {
            x.id += base;
            x
        }));
        t.values.insert(LAYOUT.into(), OWN.into());
    }
    Ok(t)
}

/// The largest id of the items of a clip, so that items added to it take ids of their own.
fn max_id(c: &Clip) -> u64 {
    let ids = c.symbols.iter().map(|x| x.id).chain(c.wires.iter().map(|x| x.id)).chain(c.texts.iter().map(|x| x.id)).chain(c.shapes.iter().map(|x| x.id));
    let ids = ids.chain(c.dimensions.iter().map(|x| x.id)).chain(c.images.iter().map(|x| x.id)).chain(c.conn_defs.iter().map(|x| x.id)).chain(c.cable_defs.iter().map(|x| x.id));
    ids.chain(c.junctions.iter().map(|x| x.id)).max().unwrap_or(0)
}

#[cfg(test)]
mod tests;
