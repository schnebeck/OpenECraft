//! The labels of the items of a layout view (the tag of a device, the cross-section and cut
//! length of a rail, duct or busbar, the part number of an accessory) as text fields: found
//! with their areas, moved, turned, sized, given a box width and formatted here. Their place
//! and look are kept in [`PanelItem::label`]; what is not set there the drawing chooses.
//! Coordinates are those of the face, mm from its top left corner, as the items are placed.

use super::*;
use crate::model::panel::{Face, ItemLabel, PanelItem};
use crate::render::{item_labels, ItemLabelKind, PlacedItemLabel};

/// The name of the label of an item.
pub fn label_name(kind: ItemLabelKind) -> &'static str {
    match kind {
        ItemLabelKind::Tag => tr("Device tag"),
        ItemLabelKind::Profile => tr("Cross-section and cut length"),
        ItemLabelKind::Part => tr("Part number"),
    }
}

fn label_of(prj: &Project, ei: usize, face: Face, inside: bool, id: u64) -> Option<PlacedItemLabel> {
    let e = prj.layout.enclosures.get(ei)?;
    item_labels(prj, e, face, inside).into_iter().find(|l| l.item == id)
}

/// The label fields of the items `owners` of enclosure `ei` on `face` (`inside`: the door from
/// inside), also the empty ones, in reading order.
pub fn fields(prj: &Project, ei: usize, face: Face, inside: bool, owners: &BTreeSet<u64>) -> Vec<TextField> {
    let Some(e) = prj.layout.enclosures.get(ei) else { return Vec::new() };
    let mut out: Vec<TextField> = item_labels(prj, e, face, inside)
        .into_iter()
        .filter(|l| owners.contains(&l.item))
        .map(|l| {
            let f = field(l.item, FieldKey::ItemLabel, label_name(l.kind).to_string(), l.text.clone(), l.corners(), l.text.is_empty());
            on_line(f, l.lines.first().map_or(l.centre, |x| x.0), l.style.size)
        })
        .collect();
    reading_order(&mut out);
    out
}

/// The place of the label of item `id` before it is moved: its middle from the middle of the
/// item, also where the drawing placed it.
pub fn origin(prj: &Project, ei: usize, face: Face, inside: bool, id: u64) -> P {
    label_of(prj, ei, face, inside, id).map_or(P::default(), |l| l.centre - l.item_centre)
}

/// The item `id` of enclosure `ei`.
pub fn item(prj: &Project, ei: usize, id: u64) -> Option<&PanelItem> {
    prj.layout.enclosures.get(ei)?.items.iter().find(|i| i.id == id)
}

/// Changes the label of item `id`: every change of a label's place or look goes through here.
pub fn edit_label(prj: &mut Project, ei: usize, id: u64, edit: impl FnOnce(&mut ItemLabel)) -> bool {
    let Some(it) = prj.layout.enclosures.get_mut(ei).and_then(|e| e.items.iter_mut().find(|i| i.id == id)) else { return false };
    let before = it.label.clone();
    edit(&mut it.label);
    it.label != before
}

/// Moves the label of item `id` from `from` (see [`origin`]) by `delta`.
pub fn place(prj: &mut Project, ei: usize, id: u64, from: P, delta: P) -> bool {
    edit_label(prj, ei, id, |l| l.offset = Some(from + delta))
}

/// The settings of the label of item `id` as it is drawn: height, bold, italic, angle and box
/// width (a label has no alignment and no layer of its own).
pub fn format_of(prj: &Project, ei: usize, face: Face, inside: bool, id: u64) -> Format {
    let Some(l) = label_of(prj, ei, face, inside, id) else { return Format::default() };
    Format {
        size: Some(l.style.size),
        bold: Some(l.style.bold),
        italic: Some(l.style.italic),
        anchor: None,
        angle: Some(l.style.angle),
        layer: None,
        width: Some(l.width),
    }
}

/// Sets what `f` holds of the settings of the label of item `id`. True when anything changed.
pub fn set_format(prj: &mut Project, ei: usize, id: u64, f: &Format) -> bool {
    edit_label(prj, ei, id, |l| {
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
            l.angle = Some(normal_angle(a));
        }
        if let Some(w) = f.width {
            l.width = w.max(0.0);
        }
    })
}

/// Takes the label of item `id` back to the place and look the drawing gives it.
pub fn reset(prj: &mut Project, ei: usize, id: u64) -> bool {
    edit_label(prj, ei, id, |l| *l = ItemLabel::default())
}

/// The point of item `id` nearest to `q`: where the line from a dragged label to its item ends.
pub fn owner_point(prj: &Project, ei: usize, id: u64, q: P) -> Option<P> {
    let it = item(prj, ei, id)?;
    Some(p(q.x.clamp(it.x, it.x + it.w), q.y.clamp(it.y, it.y + it.h)))
}

/// The labels of the items of text mode as they were when it began (or when an item was added
/// to it), so that Discard takes a label back there.
#[derive(Clone, Debug, Default)]
pub struct LabelSnapshot {
    enclosure: usize,
    labels: Vec<(u64, ItemLabel)>,
}

impl LabelSnapshot {
    /// Keeps the labels of the items `owners` of enclosure `ei`.
    pub fn take(prj: &Project, ei: usize, owners: &BTreeSet<u64>) -> LabelSnapshot {
        let mut snap = LabelSnapshot { enclosure: ei, labels: Vec::new() };
        snap.add(prj, ei, owners);
        snap
    }

    /// Keeps the labels of further items as they are now; those kept already stay as they were.
    pub fn add(&mut self, prj: &Project, ei: usize, owners: &BTreeSet<u64>) {
        let Some(e) = prj.layout.enclosures.get(ei).filter(|_| ei == self.enclosure) else { return };
        for it in e.items.iter().filter(|i| owners.contains(&i.id)) {
            if !self.labels.iter().any(|(id, _)| *id == it.id) {
                self.labels.push((it.id, it.label.clone()));
            }
        }
    }

    /// The label of item `id` is no longer as it was kept (false where it was not kept).
    pub fn changed(&self, prj: &Project, ei: usize, id: u64) -> bool {
        let Some((_, was)) = self.labels.iter().find(|(i, _)| *i == id).filter(|_| ei == self.enclosure) else { return false };
        item(prj, ei, id).is_some_and(|it| it.label != *was)
    }

    /// Takes the label of item `id` back to how it was kept. True when anything changed.
    pub fn discard(&self, prj: &mut Project, ei: usize, id: u64) -> bool {
        if !self.changed(prj, ei, id) {
            return false;
        }
        let was = self.labels.iter().find(|(i, _)| *i == id).map(|x| x.1.clone()).unwrap_or_default();
        edit_label(prj, ei, id, |l| *l = was)
    }
}

#[cfg(test)]
mod tests;
