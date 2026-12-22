use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::model::*;
use openecraft_core::wirenum;
use egui::RichText;
pub(crate) use openecraft_panes::app::cables_ui::*;

impl App {
    pub(super) fn wire_numbering_body(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let (mut number, mut remove) = (false, false);
        let units = wirenum::units(&self.session.prj, &self.session.analysis.open);
        let nets: Vec<&openecraft_core::netlist::Net> = units.iter().map(|n| &**n).filter(|n| !n.wires.is_empty() && !n.pins.is_empty()).collect();
        let points = openecraft_core::conndef::Index::all(&self.session.prj);
        let numbered = nets.iter().filter(|n| !wirenum::number_in(&self.session.prj, &points, n).is_empty()).count();
        let total = nets.len();
        let mut settings = self.session.prj.wire_numbering.clone();
        let can_number = self.plugins.command("renumber_wires").is_some();
        ui.scope(|ui| {
            let s = &mut settings;
            openecraft_ui::ui_kit::card(ui, |ui| {
                for per in NumberPer::ALL {
                    ui.radio_value(&mut s.per, per, per.title());
                }
                ui.label(RichText::new(match s.per {
                    NumberPer::Connection => tr("Every connection gets one number for all its wires; the two sides of a terminal are separate connections."),
                    NumberPer::Wire => tr("Every wire between two connection points gets its own number, e.g. for pre-cut wires: a connection looped from A over B to C gets two."),
                }).weak());
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                for scheme in NumberScheme::ALL {
                    ui.radio_value(&mut s.scheme, scheme, scheme.title());
                }
                openecraft_ui::ui_kit::hairline(ui);
                egui::Grid::new("numbering").num_columns(2).min_col_width(110.0).spacing([14.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Prefix"));
                    ui.add(egui::TextEdit::singleline(&mut s.prefix).desired_width(80.0).hint_text(tr("e.g. W")));
                    ui.end_row();
                    ui.label(tr("Start at"));
                    ui.add(egui::DragValue::new(&mut s.start).range(0..=1_000_000).clamp_existing_to_range(false));
                    ui.end_row();
                    ui.label(tr("Step"));
                    ui.add(egui::DragValue::new(&mut s.step).range(1..=1000).clamp_existing_to_range(false));
                    ui.end_row();
                    ui.label(tr("Digits"));
                    ui.add(egui::DragValue::new(&mut s.digits).range(0..=9).clamp_existing_to_range(false)).on_hover_text(tr("Minimum digits of the counter (leading zeros)"));
                    ui.end_row();
                    if s.scheme == NumberScheme::Format {
                        ui.label(tr("Format"));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.format, 220.0).hint_text(FORMAT_HINT).font(egui::TextStyle::Monospace));
                        ui.end_row();
                    }
                    ui.label(tr("No numbers for"));
                    ui.horizontal_wrapped(|ui| {
                        for kind in openecraft_core::potentials::PotentialKind::ALL {
                            let mut on = s.skip_kinds.contains(&kind);
                            if ui.checkbox(&mut on, kind.title()).changed() {
                                s.skip_kinds.retain(|k| *k != kind);
                                if on {
                                    s.skip_kinds.push(kind);
                                }
                            }
                        }
                    });
                    ui.end_row();
                });
                if s.scheme == NumberScheme::Format {
                    ui.label(RichText::new(tr("Placeholders: {n} counter (counted per value of the rest), {page}, {column}, {row}, {potential}, {kind}, {color}, {cross_section}. Without {n}, connections with the same text share the number.")).weak());
                }
                ui.checkbox(&mut self.numbering_overwrite, tr("Include manually set numbers"));
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(match s.per {
                        NumberPer::Connection => tr_fmt!("{} of {} connections numbered", numbered, total),
                        NumberPer::Wire => tr_fmt!("{} of {} wires numbered", numbered, total),
                    });
                    number = ui.add_enabled(can_number, egui::Button::new(tr("Number wires"))).on_disabled_hover_text(tr("The plugin of wiring is switched off")).clicked();
                    remove = ui.button(tr("Remove numbers")).clicked();
                });
            });
        });
        if let Err(e) = open_numbering(&mut self.session, settings) {
            self.notify(ctx, e);
        }
        if number {
            match number_wires(&mut self.session, &self.plugins, self.numbering_overwrite) {
                Ok(n) => {
                    let text = match self.session.prj.wire_numbering.per {
                        NumberPer::Connection => tr_fmt!("{} connections numbered", n),
                        NumberPer::Wire => tr_fmt!("{} wires numbered", n),
                    };
                    self.notify(ctx, text);
                }
                Err(e) => self.notify(ctx, e),
            }
        }
        if remove {
            match remove_numbers(&mut self.session, self.numbering_overwrite) {
                Ok(n) => self.notify(ctx, tr_fmt!("Numbers removed from {} wires", n)),
                Err(e) => self.notify(ctx, e),
            }
        }
    }
}

#[cfg(test)]
mod tests;
