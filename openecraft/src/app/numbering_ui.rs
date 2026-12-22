use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::allocation::Reuse;
use openecraft_core::numbering::{self, DEVICE_FORMATS};
use egui::RichText;
pub(crate) use openecraft_panes::app::numbering_ui::*;

impl App {
    pub(super) fn numbering_windows(&mut self, ctx: &egui::Context) {
        self.device_numbering_window(ctx);
        self.page_numbering_window(ctx);
    }

    /// Opens the device numbering: the run starts from the format new devices get their tags by.
    pub(super) fn open_device_numbering(&mut self) {
        if self.session.prj.device_tags.by_format {
            self.numbering_ui.devices.format = self.session.prj.device_tags.format.clone();
        }
        self.numbering_ui.show_devices = true;
    }

    fn device_numbering_window(&mut self, ctx: &egui::Context) {
        if !self.numbering_ui.show_devices {
            return;
        }
        let (window, esc) = self.dialogs.window(ctx, tr("Device numbering"), "device_numbering", None);
        let mut open = !esc;
        let mut apply = false;
        let mut cancel = false;
        let page = self.session.page;
        let can = self.plugins.command("renumber_devices").is_some();
        let st = &mut self.numbering_ui;
        st.devices.pages = if st.current_page { vec![page] } else { Vec::new() };
        st.devices.letters = st.letters.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
        let plan = numbering::plan_devices(&self.session.prj, &effective(&st.devices));
        window.open(&mut open).resizable(true).default_width(420.0).show(ctx, |ui| {
            ui.label(tr("Numbers the device tags per structure and identifying letter in schematic order (page, column, top to bottom)"));
            ui.add_space(4.0);
            egui::Grid::new("devnum").num_columns(2).show(ui, |ui| {
                ui.label(tr("Format"));
                ui.horizontal(|ui| {
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.devices.format, 280.0).font(egui::TextStyle::Monospace));
                    egui::ComboBox::from_id_salt("devfmt").selected_text("…").width(30.0).show_ui(ui, |ui| {
                        for (f, example) in DEVICE_FORMATS {
                            if ui.button(format!("{f}   {example}")).clicked() {
                                st.devices.format = f.to_string();
                            }
                        }
                    });
                });
                ui.end_row();
                ui.label(tr("Start at"));
                ui.add(egui::DragValue::new(&mut st.devices.start).range(0..=100_000).clamp_existing_to_range(false));
                ui.end_row();
                ui.label(tr("Step"));
                ui.add(egui::DragValue::new(&mut st.devices.step).range(1..=1000).clamp_existing_to_range(false));
                ui.end_row();
                ui.label(tr("Identifying letters"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.letters, 120.0).hint_text(tr("all, or e.g. K, Q")));
                ui.end_row();
            });
            ui.checkbox(&mut st.current_page, tr("Only devices on the current page"));
            ui.checkbox(&mut st.devices.skip_terminals, tr("Terminal strips, plugs and PLC cards keep their tags"));
            ui.label(RichText::new(tr("Names: letter (identifying letters), n (counter), page, column and row (where the main function stands), joined with &")).weak());
            ui.label(RichText::new(tr("pad_digits(page, 2) writes page 9 as 09, pad(n, 3) the counter with three digits.")).weak());
            ui.separator();
            if plan.is_empty() {
                ui.label(tr("All devices are numbered already."));
            } else {
                ui.label(if plan.len() == 1 { tr("1 device gets a new tag").to_string() } else { tr_fmt!("{} devices get a new tag", plan.len()) });
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    egui::Grid::new("devplan").striped(true).num_columns(2).show(ui, |ui| {
                        for (old, new) in &plan {
                            ui.monospace(old);
                            ui.monospace(format!("› {new}"));
                            ui.end_row();
                        }
                    });
                });
            }
            ui.horizontal(|ui| {
                let button = ui.add_enabled(can && !plan.is_empty(), egui::Button::new(tr("Number devices")));
                apply = if can { button } else { button.on_disabled_hover_text(tr_fmt!("The plugin {} is switched off", tr("Devices"))) }.clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if apply {
            let opts = self.numbering_ui.devices.clone();
            match number_devices(&mut self.session, &self.plugins, &opts) {
                Ok(n) => self.notify(ctx, if n == 1 { tr("1 device renamed").to_string() } else { tr_fmt!("{} devices renamed", n) }),
                Err(e) => self.notify_error(ctx, e),
            }
        }
        self.numbering_ui.show_devices = open && !cancel;
    }

    fn page_numbering_window(&mut self, ctx: &egui::Context) {
        if !self.numbering_ui.show_pages {
            return;
        }
        let (window, esc) = self.dialogs.window(ctx, tr("Renumber pages"), "renumber_pages", None);
        let mut open = !esc;
        let mut apply = false;
        let mut cancel = false;
        let can = self.plugins.command("renumber_pages").is_some();
        let st = &mut self.numbering_ui;
        let plan = numbering::plan_pages(&self.session.prj, &st.pages);
        let sectioned = !self.session.prj.sections.is_empty();
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("pagenum").num_columns(2).show(ui, |ui| {
                ui.label(tr("Start at"));
                ui.add(egui::DragValue::new(&mut st.pages.start).range(0..=100_000).clamp_existing_to_range(false));
                ui.end_row();
                ui.label(tr("Step"));
                ui.add(egui::DragValue::new(&mut st.pages.step).range(1..=1000).clamp_existing_to_range(false));
                ui.end_row();
            });
            ui.checkbox(&mut st.pages.per_structure, tr("Start again when the page structure changes"));
            ui.checkbox(&mut st.pages.subpages, tr("Keep sub-pages (3.a, 3.1) with the page before"));
            if sectioned {
                ui.checkbox(&mut st.pages.sections, tr("Number the sections 1, 2, 3 … on every level first"));
                ui.label(RichText::new(tr("In every section counting starts again after the section number (2.3.1).")).weak());
            }
            ui.label(RichText::new(tr("Released pages keep their name.")).weak());
            ui.separator();
            ui.label(if plan.len() == 1 { tr("1 page gets a new name").to_string() } else { tr_fmt!("{} pages get a new name", plan.len()) });
            ui.horizontal(|ui| {
                let button = ui.add_enabled(can && !plan.is_empty(), egui::Button::new(tr("Renumber pages")));
                apply = if can { button } else { button.on_disabled_hover_text(tr_fmt!("The plugin {} is switched off", tr("Pages"))) }.clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if apply {
            let opts = self.numbering_ui.pages.clone();
            match number_pages(&mut self.session, &self.plugins, &opts) {
                Ok(n) => self.notify(ctx, if n == 1 { tr("1 page renamed").to_string() } else { tr_fmt!("{} pages renamed", n) }),
                Err(e) => self.notify_error(ctx, e),
            }
        }
        self.numbering_ui.show_pages = open && !cancel;
    }

    /// The settings of the tags new devices get: by a format with their place, or by letters and a counter.
    pub(super) fn device_tags_body(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut t = TagsDraft::follow(self.numbering_ui.tags.take(), &self.session.prj.device_tags);
        let example = |ui: &mut egui::Ui, format: &str| match tag_example(format) {
            Ok(tag) => ui.label(RichText::new(tr_fmt!("e.g. {}", tag)).weak()),
            Err(e) => ui.colored_label(ui.visuals().error_fg_color, e),
        };
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.checkbox(&mut t.draft.by_format, tr("Tag new devices by format"));
            ui.label(RichText::new(tr("Off: identifying letters and a counter per structure (-K1, -K2).")).weak());
            ui.add_enabled_ui(t.draft.by_format, |ui| {
                egui::Grid::new("device_tags").num_columns(3).min_col_width(110.0).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Format"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut t.draft.format, 240.0).font(egui::TextStyle::Monospace));
                    example(ui, &t.draft.format);
                    ui.end_row();
                    let mut remove = None;
                    for (letter, format) in t.draft.letters.iter_mut() {
                        ui.label(tr_fmt!("Format of {}", letter));
                        ui.horizontal(|ui| {
                            ui.add(openecraft_ui::ui_kit::text_field(ui, format, 200.0).font(egui::TextStyle::Monospace));
                            if ui.button(tr("Remove")).clicked() {
                                remove = Some(letter.clone());
                            }
                        });
                        example(ui, format);
                        ui.end_row();
                    }
                    if let Some(letter) = remove {
                        t.draft.letters.remove(&letter);
                    }
                    ui.add(egui::TextEdit::singleline(&mut t.letter).desired_width(60.0).hint_text(tr("e.g. Q")));
                    ui.horizontal(|ui| {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut t.letter_format, 200.0).font(egui::TextStyle::Monospace).hint_text(t.draft.format.clone()));
                        let letter = t.letter.trim().to_string();
                        let can = !letter.is_empty() && letter.chars().all(char::is_alphabetic);
                        if ui.add_enabled(can, egui::Button::new(tr("Add letter"))).clicked() {
                            let format = if t.letter_format.trim().is_empty() { t.draft.format.clone() } else { t.letter_format.trim().to_string() };
                            t.draft.letters.insert(letter, format);
                            t.letter.clear();
                            t.letter_format.clear();
                        }
                    });
                    ui.end_row();
                });
                ui.label(RichText::new(tr("Names: letter (identifying letters), n (counter), page, column and row (where the device is placed), joined with &; pad_digits(page, 2) writes page 9 as 09. Without n, a second device in the same place gets .2.")).weak());
            });
        });
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::Grid::new("device_tag_counter").num_columns(2).min_col_width(110.0).spacing([14.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Start at"));
                ui.add(egui::DragValue::new(&mut t.draft.start).range(0..=1_000_000).clamp_existing_to_range(false));
                ui.end_row();
                ui.label(tr("Step"));
                ui.add(egui::DragValue::new(&mut t.draft.step).range(1..=1000).clamp_existing_to_range(false));
                ui.end_row();
            });
            openecraft_ui::ui_kit::hairline(ui);
            ui.radio_value(&mut t.draft.reuse, Reuse::Never, tr("A number once given is not given again"));
            ui.radio_value(&mut t.draft.reuse, Reuse::FillGaps, tr("Fill the gaps of deleted devices"));
            ui.label(RichText::new(tr("Moving a device never changes its tag: Device numbering brings the tags in line with their places again.")).weak());
        });
        match t.draft.check() {
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Ok(()) if t.draft != self.session.prj.device_tags => match open_device_tags(&mut self.session, t.draft.clone()) {
                Ok(()) => t.synced = t.draft.clone(),
                Err(e) => self.notify_error(ctx, e),
            },
            Ok(()) => {}
        }
        self.numbering_ui.tags = Some(t);
    }
}

#[cfg(test)]
mod tests;
