//! The property editor (pane and window, F2): the selected symbol in tabs (device,
//! display, parts, properties, connections), the wires, texts and graphics, the common
//! fields of a multiple selection, or the page.

use super::*;

pub mod steps;

pub fn wire_labels_ui(ui: &mut egui::Ui, labels: &mut Vec<openecraft_core::model::wiring::WireLabel>) {
    use openecraft_core::model::wiring::{WireLabel, WireLabelKind};
    ui.collapsing(tr("Placed wire labels"), |ui| {
        let mut remove = None;
        for (index, label) in labels.iter_mut().enumerate() {
            ui.push_id(index, |ui| {
                ui.horizontal(|ui| {
                    let title = |kind| match kind {
                        WireLabelKind::Core => tr("Core"), WireLabelKind::Cable => tr("Cable"),
                        WireLabelKind::Number => tr("Wire number"), WireLabelKind::Color => tr("Colour"),
                        WireLabelKind::CrossSection => tr("Cross-section"), WireLabelKind::Unknown => tr("Unknown"),
                    };
                    egui::ComboBox::from_id_salt("kind").selected_text(title(label.kind)).show_ui(ui, |ui| {
                        for kind in WireLabelKind::ALL {
                            ui.selectable_value(&mut label.kind, kind, title(kind));
                        }
                    });
                    if ui.button(tr("Delete")).clicked() {remove = Some(index);}
                });
                egui::Grid::new("layout").num_columns(2).show(ui, |ui| {
                    ui.label(tr("Position"));
                    ui.add(egui::DragValue::new(&mut label.along).speed(0.01).range(0.0..=1.0).clamp_existing_to_range(false));ui.end_row();
                    ui.label(tr("Offset"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut label.offset.x).speed(0.1).prefix("X "));
                        ui.add(egui::DragValue::new(&mut label.offset.y).speed(0.1).prefix("Y "));
                    });ui.end_row();
                    ui.label(tr("Size"));
                    ui.add(egui::DragValue::new(&mut label.size).speed(0.1).range(0.5..=100.0).clamp_existing_to_range(false));ui.end_row();
                    ui.label(tr("Angle"));
                    ui.add(egui::DragValue::new(&mut label.angle).speed(1.0));ui.end_row();
                    ui.label(tr("Width"));
                    ui.add(egui::DragValue::new(&mut label.width).speed(0.2).range(0.0..=500.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Box width; the text wraps at it (0: as wide as the text)"));ui.end_row();
                });
            });
        }
        if let Some(index) = remove {labels.remove(index);}
        if ui.button(tr("Add row")).clicked() {labels.push(WireLabel::default());}
    });
}

/// The tabs of a symbol's properties.
/// What the Belongs to device field does with the text typed when it loses the focus.
#[derive(Debug, PartialEq, Eq)]
pub enum TagEdit {
    /// Nothing changes: the same tag, Esc, or an empty field.
    Keep,
    /// The function moves to the device with this complete tag.
    Move(String),
}

/// The text `typed` (relative to the page structure `here`) for a function of the device
/// `current`; `cancelled` when Esc ended the input. An empty tag is not applied.
pub fn tag_edit(typed: &str, current: &str, here: &Dt, cancelled: bool) -> TagEdit {
    let typed = typed.trim();
    if cancelled || typed.is_empty() {
        return TagEdit::Keep;
    }
    let tag = here.complete(typed);
    if tag == current { TagEdit::Keep } else { TagEdit::Move(tag) }
}

/// [`tag_edit`] for a text `typed` in the notation `n` of the project. The text as shown
/// keeps the tag, also where reading it back would give another one (a stored tag that
/// holds a sign of the notation).
pub fn typed_tag_edit(n: &openecraft_core::structure::notation::Notation, typed: &str, current: &str, here: &Dt, cancelled: bool) -> TagEdit {
    if typed.trim() == n.show(&here.relative(current)) {
        return TagEdit::Keep;
    }
    tag_edit(&n.read(typed), current, here, cancelled)
}

/// The note below the field while typing: an empty tag (error), or the device the
/// function moves to. `typed` and the note are in the notation `n` of the project.
pub fn tag_note_of(n: &openecraft_core::structure::notation::Notation, typed: &str, current: &str, here: &Dt, idx: &Index) -> Option<(String, bool)> {
    if typed.trim().is_empty() {
        return Some((tr("Enter a device tag – an empty tag is not applied.").to_string(), true));
    }
    match typed_tag_edit(n, typed, current, here, false) {
        TagEdit::Keep => None,
        TagEdit::Move(tag) if idx.devices.contains_key(&tag) => Some((tr_fmt!("Moves this function to the existing device {}", n.show(&tag)), false)),
        TagEdit::Move(tag) => Some((tr_fmt!("Moves this function to the new device {}", n.show(&tag)), false)),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PropTab {
    #[default]
    Device,
    Display,
    Parts,
    Properties,
    Connections,
}

impl PropTab {
    pub fn title(self) -> &'static str {
        match self {
            PropTab::Device => tr("Device"),
            PropTab::Display => tr("Display"),
            PropTab::Parts => tr("Parts"),
            PropTab::Properties => tr("Properties"),
            PropTab::Connections => tr("Connections"),
        }
    }
}

/// Widths of the connection point fields, one per column of the rows of four, for
/// designations `texts` points wide in fields whose frame has `padding` on each side
/// (the button padding, larger in tablet mode). A symbol with one connection point
/// gets a field as wide as the other fields, wider for a longer designation; with
/// several, each column is as wide as its longest designation, from two characters up
/// to `cap`, the width four fields of a row may each take.
pub fn pin_column_widths(texts: &[f32], padding: f32, cap: f32) -> Vec<f32> {
    // The frame on both sides and room for the cursor.
    let fitted = |text: f32| text + 2.0 * padding + 2.0;
    if let [text] = texts {
        return vec![fitted(*text).max(120.0)];
    }
    let narrow = fitted(18.0);
    let mut widths = vec![narrow; texts.len().min(4)];
    for (i, text) in texts.iter().enumerate() {
        widths[i % 4] = widths[i % 4].max(fitted(*text));
    }
    widths.into_iter().map(|width| width.min(cap.max(narrow))).collect()
}
