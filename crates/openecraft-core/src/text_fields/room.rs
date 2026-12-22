//! The texts of the floor plan of a room as its text mode shows them: the number and length of
//! each wall and inner wall, the name of each cabinet standing in the room and the tag (or part
//! number) of each device or accessory standing on its floor, each told apart by its
//! [`RoomTextOf`] ([`key`]). The floor plan draws them as high on the screen at every zoom
//! (`px`: millimetres of the room a pixel of the screen shows); what text mode set is kept in
//! [`Enclosure::plan_texts`]: the place from the automatic one, the angle, a height in mm of
//! the room, bold and italic. Places are in mm of the room, x across and z down the plan.

use super::{field, normal_angle, FieldKey, Format, TextField};
use crate::geom::{p, P};
use crate::model::panel::{Enclosure, Face, ItemKind, ItemLabel, PanelItem, RoomText, RoomTextOf};
use crate::model::Project;
use crate::panel;
use crate::render::{readability, TextStyle, VAnchor};
use crate::symbols::Anchor;
use openecraft_i18n::tr;

/// Height of the screen font of the floor plan in pixels: walls, cabinets (12) and items (11).
const WALL_PX: f32 = 12.0;
const ITEM_PX: f32 = 11.0;
/// Capitals of the screen font in its size.
const CAP: f32 = crate::text_height::UBUNTU_LIGHT_CAP;

/// A text of the floor plan as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnRoomText {
    pub of: RoomTextOf,
    /// The point it is aligned at, mm of the room.
    pub pos: P,
    pub text: String,
    pub style: TextStyle,
    /// Where the floor plan puts it by itself.
    pub auto: P,
}

/// One number for each text: the kind in the top bits.
pub fn key(of: RoomTextOf) -> u64 {
    const MASK: u64 = (1 << 61) - 1;
    match of {
        RoomTextOf::Wall(i) => u64::from(i),
        RoomTextOf::Inner(id) => (1 << 61) | (id & MASK),
        RoomTextOf::Cabinet(id) => (2 << 61) | (id & MASK),
        RoomTextOf::Item(id) => (3 << 61) | (id & MASK),
    }
}

/// The text [`key`] gave `k`.
pub fn of_key(k: u64) -> RoomTextOf {
    const MASK: u64 = (1 << 61) - 1;
    match k >> 61 {
        0 => RoomTextOf::Wall(k as u16),
        1 => RoomTextOf::Inner(k & MASK),
        2 => RoomTextOf::Cabinet(k & MASK),
        _ => RoomTextOf::Item(k & MASK),
    }
}

/// A device or accessory standing on the floor of a room.
pub fn on_floor(it: &PanelItem) -> bool {
    it.face == Face::Bottom && matches!(it.kind, ItemKind::Device | ItemKind::Accessory)
}

fn middle(pts: &[[f32; 2]; 4]) -> P {
    p(pts.iter().map(|q| q[0]).sum::<f32>() / 4.0, pts.iter().map(|q| q[1]).sum::<f32>() / 4.0)
}

/// What text mode set of text `of` of room `e`.
pub fn label_of(e: &Enclosure, of: RoomTextOf) -> Option<&ItemLabel> {
    e.plan_texts.iter().find(|t| t.of == of).map(|t| &t.label)
}

/// The texts of the floor plan of room `ei`, `px` mm of the room a pixel.
pub fn texts(prj: &Project, ei: usize, px: f32) -> Vec<DrawnRoomText> {
    let e = &prj.layout.enclosures[ei];
    let mut out = Vec::new();
    let mut push = |of: RoomTextOf, auto: P, text: String, screen: f32, (h, v): (Anchor, VAnchor)| {
        let l = label_of(e, of);
        let offset = l.and_then(|l| l.offset).unwrap_or_default();
        let size = l.and_then(|l| l.size).unwrap_or(screen * CAP * px);
        let style = TextStyle {
            angle: l.and_then(|l| l.angle).unwrap_or(0.0),
            bold: l.is_some_and(|l| l.text.bold),
            italic: l.is_some_and(|l| l.text.italic),
            ..TextStyle::plain(size, h, v)
        };
        out.push(DrawnRoomText { of, pos: auto + offset, text, style, auto });
    };
    // Number and length inside the room, beside the wall.
    for (i, w) in panel::walls(e).iter().enumerate() {
        let mid = p((w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0) + p(w.normal[0], w.normal[1]) * (8.0 * px);
        let align = match w.normal {
            [x, _] if x > 0.5 => (Anchor::Left, VAnchor::Middle),
            [x, _] if x < -0.5 => (Anchor::Right, VAnchor::Middle),
            [_, z] if z > 0.5 => (Anchor::Center, VAnchor::Top),
            _ => (Anchor::Center, VAnchor::Bottom),
        };
        push(RoomTextOf::Wall(i as u16), mid, format!("{}  {:.2} m", i + 1, w.length() / 1000.0), WALL_PX, align);
    }
    for (k, w) in e.inner_walls.iter().enumerate() {
        let (a, b) = panel::wall_box(e, Face::Inner(w.id, 0));
        let (lo, hi) = (p(a[0].min(b[0]), a[2].min(b[2])), p(a[0].max(b[0]), a[2].max(b[2])));
        let length = (w.b[0] - w.a[0]).abs() + (w.b[1] - w.a[1]).abs();
        let (at, align) = if hi.x - lo.x < hi.y - lo.y {
            (p(hi.x + 6.5 * px, (lo.y + hi.y) / 2.0), (Anchor::Left, VAnchor::Middle))
        } else {
            (p((lo.x + hi.x) / 2.0, hi.y + 4.5 * px), (Anchor::Center, VAnchor::Top))
        };
        push(RoomTextOf::Inner(w.id), at, format!("I{}  {:.2} m", k + 1, length / 1000.0), WALL_PX, align);
    }
    for c in panel::cabinets_in(&prj.layout, ei) {
        let fp = panel::footprint(prj, ei, c);
        let cab = &prj.layout.enclosures[c];
        push(RoomTextOf::Cabinet(cab.id), middle(&fp), cab.name.clone(), WALL_PX, (Anchor::Center, VAnchor::Middle));
    }
    for it in e.items.iter().filter(|i| on_floor(i)) {
        let name = if it.tag.is_empty() { it.part.clone() } else { it.tag.clone() };
        push(RoomTextOf::Item(it.id), middle(&panel::floor_footprint(e, it)), name, ITEM_PX, (Anchor::Center, VAnchor::Middle));
    }
    out
}

fn name(of: RoomTextOf) -> String {
    match of {
        RoomTextOf::Wall(_) => tr("Wall"),
        RoomTextOf::Inner(_) => tr("Inner wall"),
        RoomTextOf::Cabinet(_) => tr("Cabinet"),
        RoomTextOf::Item(_) => tr("Device"),
    }
    .to_string()
}

/// The texts of the floor plan of room `ei` as fields of text mode, in reading order.
pub fn fields(prj: &Project, ei: usize, px: f32) -> Vec<TextField> {
    let mut out: Vec<TextField> = texts(prj, ei, px)
        .into_iter()
        .map(|t| {
            let empty = t.text.trim().is_empty();
            let base = readability::baseline_of(t.pos, &t.style);
            let corners = if empty { readability::empty_frame(t.pos, &t.style) } else { readability::text_corners(t.pos, &t.text, &t.style) };
            field(key(t.of), FieldKey::Element, name(t.of), t.text, corners, empty, base)
        })
        .collect();
    out.sort_by(|a, b| (a.bounds.min.y, a.bounds.min.x).partial_cmp(&(b.bounds.min.y, b.bounds.min.x)).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Changes what text mode keeps of text `k` of room `e`: every change of a text's place or
/// look goes through here. A text taken back to the automatic place and look is not kept.
pub fn edit_text(e: &mut Enclosure, k: u64, edit: impl FnOnce(&mut ItemLabel)) -> bool {
    let of = of_key(k);
    let before = label_of(e, of).cloned().unwrap_or_default();
    let mut l = before.clone();
    edit(&mut l);
    if l == before {
        return false;
    }
    e.plan_texts.retain(|t| t.of != of);
    if !l.is_auto() {
        e.plan_texts.push(RoomText { of, label: l });
        e.plan_texts.sort_by_key(|t| t.of);
    }
    true
}

/// Where text `k` is moved from its automatic place.
pub fn origin(e: &Enclosure, k: u64) -> P {
    label_of(e, of_key(k)).and_then(|l| l.offset).unwrap_or_default()
}

/// Moves text `k` to `at` from its automatic place.
pub fn place(e: &mut Enclosure, k: u64, at: P) -> bool {
    edit_text(e, k, |l| l.offset = Some(at))
}

/// Height, bold, italic and angle of text `k` as drawn at `px`.
pub fn format_of(prj: &Project, ei: usize, k: u64, px: f32) -> Format {
    let of = of_key(k);
    let Some(t) = texts(prj, ei, px).into_iter().find(|t| t.of == of) else { return Format::default() };
    Format { size: Some(t.style.size), bold: Some(t.style.bold), italic: Some(t.style.italic), angle: Some(t.style.angle), ..Format::default() }
}

/// Sets what `f` holds of the settings of text `k`. A height given keeps the text that high in
/// mm of the room at every zoom.
pub fn set_format(e: &mut Enclosure, k: u64, f: &Format) -> bool {
    edit_text(e, k, |l| {
        if let Some(s) = f.size {
            l.size = Some(s.max(0.5));
        }
        if let Some(b) = f.bold {
            l.text.bold = b;
        }
        if let Some(i) = f.italic {
            l.text.italic = i;
        }
        if let Some(a) = f.angle {
            l.angle = Some(normal_angle(a)).filter(|a| *a != 0.0);
        }
    })
}

/// Takes text `k` back to the place and look the floor plan gives it.
pub fn reset(e: &mut Enclosure, k: u64) -> bool {
    edit_text(e, k, |l| *l = ItemLabel::default())
}

/// The point of the object of text `k` nearest to `q`: the middle of a wall, of an inner
/// wall, of a cabinet or of an item.
pub fn owner_point(prj: &Project, ei: usize, k: u64) -> Option<P> {
    let e = &prj.layout.enclosures[ei];
    match of_key(k) {
        RoomTextOf::Wall(i) => panel::walls(e).get(i as usize).map(|w| p((w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0)),
        RoomTextOf::Inner(id) => e.inner_walls.iter().find(|w| w.id == id).map(|w| p((w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0)),
        RoomTextOf::Cabinet(id) => {
            let c = prj.layout.enclosures.iter().position(|c| c.id == id)?;
            Some(middle(&panel::footprint(prj, ei, c)))
        }
        RoomTextOf::Item(id) => e.items.iter().find(|i| i.id == id).map(|it| middle(&panel::floor_footprint(e, it))),
    }
}

#[cfg(test)]
mod tests;
