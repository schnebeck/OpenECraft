//! The labels of the items of a layout view: the tag of a device, the cross-section and cut
//! length of a rail, duct or busbar and the part number of an accessory. The drawing places
//! and sizes each one; what the user set in [`PanelItem::label`] (place, angle, height, box
//! width, bold, italic) goes before that.

use super::*;
use crate::model::panel::ItemLabel;

/// Narrowest empty label, in letters, so that it can be picked.
const EMPTY_LETTERS: f32 = 3.0;
/// Distance of the lines of a wrapped label, in text heights.
const LINE_PITCH: f32 = 1.3;

/// What a label of an item shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemLabelKind {
    /// The tag of a device (or its number on a mounting page).
    Tag,
    /// Cross-section and cut length of a rail, duct or busbar.
    Profile,
    /// The part number of an accessory.
    Part,
}

/// A label of a panel item as it is drawn, in the coordinates of the drawing (`tf`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedItemLabel {
    pub item: u64,
    pub kind: ItemLabelKind,
    pub text: String,
    /// Middle of the label.
    pub centre: P,
    /// Middle of the item, from which a place the user set counts.
    pub item_centre: P,
    /// Middle of every line with its text.
    pub lines: Vec<(P, String)>,
    pub style: TextStyle,
    /// Width of the box (0: as wide as the text).
    pub width: f32,
    /// Drawn on a small background (over the drawing of the part).
    pub plate: bool,
    /// The drawing chose the place and the look (nothing set by the user).
    pub auto: bool,
    /// Scale of the drawing (drawing units per mm of the enclosure).
    pub k: f32,
}

impl PlacedItemLabel {
    /// Corners of the area the text covers, turned with it (top left, top right, bottom
    /// right, bottom left as it reads); an empty label is three letters wide.
    pub fn corners(&self) -> [P; 4] {
        let size = self.style.size;
        let text_w = self.lines.iter().map(|(_, l)| text::drawn_width(l, size, self.style.bold)).fold(0.0, f32::max);
        // At least as wide as the widest line (a word longer than the box width stays whole),
        // slanted letters leaning out by a fifth of their height.
        let lean = if self.style.italic { size * 0.25 } else { 0.0 };
        let w = if self.text.is_empty() {
            self.width.max(size * text::LETTER * EMPTY_LETTERS)
        } else {
            self.width.max(text_w + size * 0.4) + lean
        };
        let n = self.lines.len().max(1) as f32;
        // From the capitals of the first line to the descenders of the last.
        let h = size * (0.75 + (n - 1.0) * LINE_PITCH / 2.0);
        [p(-w / 2.0, -h), p(w / 2.0, -h), p(w / 2.0, h), p(-w / 2.0, h)].map(|q| self.centre + text::rotate(q, self.style.angle))
    }
}

/// The automatic label of an item before what the user set: middle, text, height, angle and
/// whether it stands on a background.
struct Auto {
    centre: P,
    text: String,
    size: f32,
    angle: f32,
    plate: bool,
    kind: ItemLabelKind,
}

/// The label of an item on `face` (`inside`: the door seen from inside), drawn by `tf` at
/// scale `k`; none where the item has none or a rail, duct or busbar has no room for it.
#[allow(clippy::too_many_arguments)]
pub(super) fn item_label(prj: &Project, e: &Enclosure, it: &PanelItem, face: Face, inside: bool, tags: &PageTags, tf: &dyn Fn(f32, f32) -> P, k: f32) -> Option<PlacedItemLabel> {
    let item_centre = tf(it.x + it.w / 2.0, it.y + it.h / 2.0);
    let auto = auto_label(prj, e, it, face, inside, tags, tf, k)?;
    Some(placed(it, &it.label, auto, item_centre, tags, k))
}

#[allow(clippy::too_many_arguments)]
fn auto_label(prj: &Project, e: &Enclosure, it: &PanelItem, face: Face, inside: bool, tags: &PageTags, tf: &dyn Fn(f32, f32) -> P, k: f32) -> Option<Auto> {
    let centre = tf(it.x + it.w / 2.0, it.y + it.h / 2.0);
    match it.kind {
        ItemKind::Device if inside => {
            let size = tags.size((it.w.min(it.h) * 0.22).clamp(3.0, 9.0) * k);
            Some(Auto { centre, text: tags.text(prj, e, it), size, angle: 0.0, plate: false, kind: ItemLabelKind::Tag })
        }
        ItemKind::Device => {
            let model = panel::project_part(prj, &it.part).and_then(|x| prj.symbol_cache.front_view(&x));
            let on_bars = panel::busbars::terminals_on_bars(prj, it).is_some();
            let labelled = model.is_some() || on_bars;
            let size = tags.size(tag_size(it, k, labelled));
            let number = tags.numbers.and_then(|n| n.get(&it.id)).copied();
            let text = number.map_or_else(|| tags.text(prj, e, it), |n| n.number.to_string());
            let lift = p(0.0, number.map_or(0.0, |n| number_lift(it, n.rank, &text, size, k)));
            // Accessories on the main part: the tag over the main part.
            let centre = match panel::mounted(prj, it) {
                Some(a) if model.is_some() && !on_bars => {
                    let main = a.piece_item(it, &a.main);
                    tf(main.x + main.w / 2.0, main.y + main.h / 2.0)
                }
                _ => centre,
            };
            Some(Auto { centre: centre + lift, text, size, angle: 0.0, plate: labelled, kind: ItemLabelKind::Tag })
        }
        ItemKind::Accessory => {
            let size = (it.w.min(it.h) * 0.18).clamp(2.0, 7.0) * k;
            Some(Auto { centre, text: it.part.trim_start_matches("GEN.").to_string(), size, angle: 0.0, plate: false, kind: ItemLabelKind::Part })
        }
        _ if it.kind.is_profile() && !(it.kind == ItemKind::Duct && face == Face::Door && !inside) => {
            let angle = if it.horizontal() { 0.0 } else { 90.0 };
            match profile_label_place(e, it, k) {
                Some((t, text, size)) => {
                    let centre = if it.horizontal() { tf(t, it.y + it.h / 2.0) } else { tf(it.x + it.w / 2.0, t) };
                    Some(Auto { centre, text, size, angle, plate: true, kind: ItemLabelKind::Profile })
                }
                // No room on it or beside it: only a place the user set shows it.
                None if !it.label.is_auto() => {
                    let size = (it.w.min(it.h) * 0.5).min(30.0) * k;
                    Some(Auto { centre, text: it.profile_label(), size, angle, plate: true, kind: ItemLabelKind::Profile })
                }
                None => None,
            }
        }
        _ => None,
    }
}

fn placed(it: &PanelItem, set: &ItemLabel, auto: Auto, item_centre: P, tags: &PageTags, k: f32) -> PlacedItemLabel {
    let size = set.size.map_or(auto.size, |s| tags.size(s * k));
    let angle = set.angle.unwrap_or(auto.angle);
    let centre = set.offset.map_or(auto.centre, |o| item_centre + o * k);
    let width = set.width.max(0.0) * k;
    let style = TextStyle {
        size,
        h: Anchor::Center,
        v: VAnchor::Middle,
        angle,
        bold: set.text.bold,
        italic: set.text.italic,
        underline: set.text.underline,
        width: set.text.factor(),
        font: set.text.font,
    };
    let wrapped = if width > 0.0 { crate::props::layout::wrap(&auto.text, size, set.text.factor(), width, true) } else { vec![auto.text.clone()] };
    let n = wrapped.len() as f32;
    let lines = wrapped
        .into_iter()
        .enumerate()
        .map(|(i, l)| (centre + text::rotate(p(0.0, (i as f32 - (n - 1.0) / 2.0) * size * LINE_PITCH), angle), l))
        .collect();
    PlacedItemLabel { item: it.id, kind: auto.kind, text: auto.text, centre, item_centre, lines, style, width, plate: auto.plate, auto: set.is_auto(), k }
}

/// Draws a label: as the drawing places it where nothing is set, else at its place, turned,
/// wrapped and formatted as set; gives the area it covers.
pub(super) fn draw(d: &mut dyn Draw, l: &PlacedItemLabel, ink: Ink) -> R {
    if l.text.is_empty() {
        return R::from_points(l.centre, l.centre);
    }
    if l.auto {
        return match l.kind {
            ItemLabelKind::Profile => draw_profile_label(d, l.style.angle != 0.0, l.centre, &l.text, l.style.size, ink),
            _ if l.plate => {
                draw_tag_label(d, l.centre, &l.text, l.style.size, ink);
                R::from_points(l.centre, l.centre)
            }
            _ => {
                d.text(l.centre, &l.text, l.style.size, Anchor::Center, VAnchor::Middle, ink);
                R::from_points(l.centre, l.centre)
            }
        };
    }
    let corners = l.corners();
    if l.plate {
        d.poly(&corners, true, 0.0, Ink::Plate, true);
    }
    for (q, line) in &l.lines {
        d.styled_text(*q, line, &l.style, ink);
    }
    let mut r = R::nothing();
    for q in corners {
        r.extend(q);
    }
    r
}

/// Every label of the items of `e` on `face` (`inside`: the door from inside), also the
/// empty ones, in the coordinates of the face (mm, from its top left corner, as the items
/// are placed): what the editor frames, picks and drags.
pub fn item_labels(prj: &Project, e: &Enclosure, face: Face, inside: bool) -> Vec<PlacedItemLabel> {
    let tf = |x: f32, y: f32| p(x, y);
    let tags = PageTags::default();
    e.items.iter().filter(|i| i.face == face).filter_map(|it| item_label(prj, e, it, face, inside, &tags, &tf, 1.0)).collect()
}

#[cfg(test)]
mod tests;
