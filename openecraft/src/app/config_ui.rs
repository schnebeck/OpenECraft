use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::config;
use openecraft_core::macros::MacroKind;
use egui::RichText;
pub(crate) use openecraft_panes::app::config_ui::*;

impl App {
    pub(super) fn config_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let page_macros: Vec<(String, Vec<String>)> =
            self.macro_lib.macros.iter().filter(|m| m.kind == MacroKind::Page).map(|m| (m.name.clone(), m.variant_names())).collect();
        let problems = config::problems(&self.session.prj.configuration, &self.macro_lib);
        let generated = self.session.prj.pages.iter().filter(|p| p.generated).count();
        let mut generate = false;
        let mut steps = Vec::new();
        let rules_on = self.plugins.command("add_rule").is_some() && self.plugins.command("delete_rule").is_some();
        let mut cfg = self.session.prj.configuration.clone();
        let shown = cfg.clone();
        ui.scope(|ui| {
            // With the plugin switched off the whole pane is read only: its commands and its steps are one function.
            if !rules_on {
                ui.disable();
                ui.label(tr_fmt!("The plugin {} is switched off", tr("Configurator")));
            }
            egui::ScrollArea::vertical().id_salt("config_pane").auto_shrink([false, false]).show(ui, |ui| {
                ui.weak(tr("Rules insert page macros when their condition holds. Generating replaces the pages generated before; option values fill {OPTION} placeholders."));
                ui.add_space(4.0);
                openecraft_ui::ui_kit::card(ui, |ui| {
                    openecraft_ui::ui_kit::card_header_with(ui, tr("Options"), |ui| {
                        if icons::text_button(ui, Icon::Plus, tr("Option")).clicked() {
                            steps.push(Step::AddOption);
                        }
                    });
                    egui::ScrollArea::horizontal().id_salt("cfgoptions_scroll").auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("cfgoptions").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                            for h in [tr("Name"), tr("Choices (separated by commas)"), tr("Value"), ""] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (i, o) in cfg.options.iter_mut().enumerate() {
                                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut o.name, 110.0));
                                let mut choices = o.choices.join(", ");
                                if ui.add(openecraft_ui::ui_kit::text_field(ui, &mut choices, 220.0)).changed() {
                                    o.choices = choices.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                                }
                                if o.choices.is_empty() {
                                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut o.value, 120.0));
                                } else {
                                    egui::ComboBox::from_id_salt(("cfgval", i)).selected_text(o.value.clone()).show_ui(ui, |ui| {
                                        for c in &o.choices {
                                            ui.selectable_value(&mut o.value, c.clone(), c);
                                        }
                                    });
                                }
                                if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                                    steps.push(Step::RemoveOption(i, shown.options[i].name.clone()));
                                }
                                ui.end_row();
                            }
                        });
                    });
                });
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| {
                    openecraft_ui::ui_kit::card_header_with(ui, tr("Rules"), |ui| {
                        if ui.add_enabled_ui(!page_macros.is_empty(), |ui| icons::text_button(ui, Icon::Plus, tr("Rule"))).inner.clicked() {
                            steps.push(Step::AddRule(page_macros[0].0.clone()));
                        }
                    });
                    if page_macros.is_empty() {
                        ui.weak(tr("The macro library has no page macros (Macros › Save page as macro…)."));
                    }
                    egui::ScrollArea::horizontal().id_salt("cfgrules_scroll").auto_shrink([false, true]).show(ui, |ui| {
                        egui::Grid::new("cfgrules").striped(true).num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                            for h in ["", tr("Page macro"), tr("Variant"), tr("Values (KEY=value; …)"), tr("Condition (OPTION=value & …)"), ""] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (i, r) in cfg.rules.iter_mut().enumerate() {
                                ui.label(format!("{}", i + 1));
                                egui::ComboBox::from_id_salt(("cfgmacro", i)).selected_text(r.macro_name.clone()).width(150.0).show_ui(ui, |ui| {
                                    for (name, _) in &page_macros {
                                        ui.selectable_value(&mut r.macro_name, name.clone(), name);
                                    }
                                });
                                let variants = page_macros.iter().find(|m| m.0 == r.macro_name).map(|m| m.1.clone()).unwrap_or_default();
                                egui::ComboBox::from_id_salt(("cfgvar", i)).selected_text(if r.variant.is_empty() { variants.first().cloned().unwrap_or_default() } else { r.variant.clone() }).width(50.0).show_ui(ui, |ui| {
                                    for (vi, v) in variants.iter().enumerate() {
                                        let value = if vi == 0 { String::new() } else { v.clone() };
                                        ui.selectable_value(&mut r.variant, value, v);
                                    }
                                });
                                ui.add(egui::TextEdit::singleline(&mut r.values).hint_text(tr("e.g. NAME=Pump; POWER={POWER}")).desired_width(220.0));
                                ui.add(egui::TextEdit::singleline(&mut r.condition).hint_text(tr("e.g. STARTER=DOL")).desired_width(170.0));
                                if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                                    steps.push(Step::RemoveRule(i, shown.rules[i].clone()));
                                }
                                ui.end_row();
                            }
                        });
                    });
                });
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| {
                    for p in &problems {
                        ui.colored_label(crate::style::lock(), p);
                    }
                    ui.horizontal_wrapped(|ui| {
                        generate = ui.add_enabled_ui(problems.is_empty() && !cfg.rules.is_empty(), |ui| icons::text_button(ui, Icon::Settings, tr("Generate pages"))).inner.clicked();
                        ui.weak(tr_fmt!("{} generated pages in the project (changes on them are replaced)", generated));
                    });
                });
            });
        });
        if let Err(e) = open_configuration(&mut self.session, cfg) {
            self.notify_error(ctx, e);
        }
        for step in steps {
            if let Err(e) = config_step(&mut self.session, &self.plugins, step) {
                self.notify_error(ctx, e);
            }
        }
        if generate {
            match generate_pages(&mut self.session, &self.macro_lib) {
                Ok(g) => self.notify(ctx, tr_fmt!("{} pages removed, {} pages generated", g.removed, g.pages.len())),
                Err(e) => self.notify_error(ctx, tr_fmt!("Generation failed: {}", e)),
            }
            self.session.page = self.session.page.min(self.session.prj.pages.len() - 1);
            self.editor.selection.clear();
        }
    }
}

#[cfg(test)]
mod tests;
