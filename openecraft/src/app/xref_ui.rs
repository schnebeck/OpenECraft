use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::model::{ContactImageForm, ContactImagePlace, InterruptionMode, XrefPage, XrefStructure, DEFAULT_INTERRUPTION_TEXT};
use openecraft_core::references;
use egui::RichText;
pub(crate) use openecraft_panes::app::xref_ui::*;

impl App {
    pub(super) fn xref_body(&mut self, ui: &mut egui::Ui) {
        let mut edited = self.session.prj.xref.clone();
        let x = &mut edited;
        ui.scope(|ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::Grid::new("xref").num_columns(2).min_col_width(110.0).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Prefix"));
                    ui.add(egui::TextEdit::singleline(&mut x.prefix).desired_width(60.0));
                    ui.end_row();
                    ui.label(tr("Separator"));
                    ui.add(egui::TextEdit::singleline(&mut x.separator).desired_width(60.0));
                    ui.end_row();
                    ui.label(tr("Row"));
                    ui.checkbox(&mut x.row, tr("Show the row after the column"));
                    ui.end_row();
                    ui.label(tr("Row separator"));
                    let mut row_sep = x.effective_row_separator().to_string();
                    let resp = ui.add_enabled(x.row, egui::TextEdit::singleline(&mut row_sep).desired_width(60.0))
                        .on_hover_text(tr("Leave empty to join column and row without a separator (/3.4B)"));
                    if resp.changed() {
                        x.row_separator = if row_sep == x.separator { None } else { Some(row_sep) };
                    }
                    ui.end_row();
                });
                let sample = format!("{}3{}4{}", x.prefix, x.separator, if x.row { format!("{}B", x.effective_row_separator()) } else { String::new() });
                ui.label(RichText::new(tr_fmt!("Example: {}", sample)).monospace());
                ui.checkbox(&mut x.first_only, tr("Show only the first cross reference to each representation type"))
                    .on_hover_text(tr("The first main function and device box, not a list of all; the auxiliary contacts of a main function are always listed"));
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Structure of the target page"));
                for s in [XrefStructure::Different, XrefStructure::Always, XrefStructure::Never] {
                    ui.radio_value(&mut x.structure, s, structure_title(s));
                }
                openecraft_ui::ui_kit::hairline(ui);
                openecraft_ui::ui_kit::card_header(ui, tr("Page of the target"));
                for p in [XrefPage::Full, XrefPage::LocalInSection] {
                    ui.radio_value(&mut x.page, p, page_title(p));
                }
                openecraft_ui::ui_kit::hairline(ui);
                egui::Grid::new("xref_default_grid").num_columns(2).min_col_width(160.0).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new(tr("Default for new projects")).strong())
                        .on_hover_text(tr("User setting: the page of the target in projects created with New project"));
                    egui::ComboBox::from_id_salt("xref_page_default").selected_text(page_title(self.shell.xref_page)).show_ui(ui, |ui| {
                        for p in [XrefPage::Full, XrefPage::LocalInSection] {
                            ui.selectable_value(&mut self.shell.xref_page, p, page_title(p));
                        }
                    });
                    ui.end_row();
                });
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Interruption points refer to"));
                for m in [InterruptionMode::All, InterruptionMode::Star, InterruptionMode::Pairs, InterruptionMode::Chain] {
                    ui.radio_value(&mut x.interruptions, m, interruption_title(m));
                }
                egui::Grid::new("xref_intr_grid").num_columns(2).min_col_width(140.0).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Cross reference text"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut x.interruption_text, 240.0))
                        .on_hover_text(tr("An interruption point can have its own in its property Cross reference text"));
                    ui.end_row();
                });
                ui.label(RichText::new(tr("Placeholders: {ref}, {page}, {column}, {device}, {device.short}, {pin}, {label}")).small().weak());
                let reference = format!("{}3{}2{}", x.prefix, x.separator, if x.row { format!("{}B", x.effective_row_separator()) } else { String::new() });
                let sample = |name: &str| {
                    Some(match name {
                        "ref" => format!("=DIS+C1{reference}"),
                        "page" => "3".into(),
                        "column" => "2".into(),
                        "device" => "=SUP+C1-XD1".into(),
                        "device.short" => "-XD1".into(),
                        "pin" => "1".into(),
                        "label" => "L+".into(),
                        _ => return None,
                    })
                };
                let pattern = if x.interruption_text.trim().is_empty() { DEFAULT_INTERRUPTION_TEXT } else { x.interruption_text.as_str() };
                ui.label(RichText::new(tr_fmt!("Example: {}", references::fill(pattern, sample))).monospace());
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                let mut image = !x.hide_contact_image;
                if ui.checkbox(&mut image, tr("Contact image of coils and overload relays")).changed() {
                    x.hide_contact_image = !image;
                }
                ui.add_enabled_ui(image, |ui| {
                    ui.checkbox(&mut x.contact_image_devices, tr("Also for other devices with auxiliary contacts"))
                        .on_hover_text(tr("Motor protection switches, circuit breakers and other main functions list their auxiliary contacts"));
                    ui.horizontal_wrapped(|ui| {
                        for p in ContactImagePlace::ALL {
                            ui.radio_value(&mut x.contact_image_place, p, contact_image_place_title(p));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for f in ContactImageForm::ALL {
                            ui.radio_value(&mut x.contact_image_form, f, contact_image_form_title(f));
                        }
                    });
                    ui.label(RichText::new(tr("Drag the contact image of a selected symbol to place it by hand.")).small().weak());
                });
            });
        });
        if let Err(e) = open_xref(&mut self.session, edited) {
            self.notify_error(ui.ctx(), e);
        }
    }
}

#[cfg(test)]
mod tests;
