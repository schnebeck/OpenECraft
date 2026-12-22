use openecraft_i18n::tr;
use super::App;
use crate::io::Purpose;
use openecraft_core::properties::Library;
use openecraft_ui::ui_kit::{segmented_tabs, toolbar};
pub(crate) use openecraft_panes::app::properties_ui::*;

impl App {
    pub(super) fn property_db_pane(&mut self, ui: &mut egui::Ui) {
        self.properties_ui.project = self.current;
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let mut out = Out::default();
        let commands = self.plugins.command("apply_property_scheme").is_some();
        ui.scope(|ui| {
            let st = &mut self.properties_ui;
            segmented_tabs(
                ui,
                "property_db_tabs",
                &[
                    (Tab::Definitions, tr("Property definitions")),
                    (Tab::Functions, tr("Function definitions")),
                    (Tab::Schemes, tr("Placement schemes")),
                    (Tab::Values, tr("Values")),
                ],
                &mut st.tab,
            );
            ui.add_space(4.0);
            toolbar(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Import library…")).on_hover_text(tr("Adds user defined properties, function definitions and schemes of a property library file")).clicked() {
                        action = Some(Action::Import);
                    }
                    if ui.button(tr("Export library…")).on_hover_text(tr("Saves the project's own properties, function definitions and schemes for other projects")).clicked() {
                        action = Some(Action::Export);
                    }
                });
            });
            ui.add_space(6.0);
            let prj = &self.session.prj;
            match st.tab {
                Tab::Definitions => definitions_tab(ui, prj, st, &mut out, commands),
                Tab::Functions => functions_tab(ui, prj, st, &mut out, commands),
                Tab::Schemes => schemes_tab(ui, prj, st, &mut out, commands),
                Tab::Values => values_tab(ui, self.session.values(), st, &mut out),
            }
        });
        action = action.or(out.action.take());
        for notice in run_steps(&mut self.session, &self.plugins, &mut self.properties_ui, out) {
            self.notify(ctx, notice);
        }
        match action {
            Some(Action::Import) => self.io.open(ctx, Purpose::PropertyLibrary),
            Some(Action::Export) => {
                // The values set for this project stay with it, out of the shared file.
                let json = openecraft_core::props::library_for_export(&self.session.prj).to_json();
                self.export(ctx, "properties.json".into(), (tr("OpenECraft property library"), "json"), json);
            }
            Some(Action::EditFormat(key)) => self.open_format(&key),
            Some(Action::FormatDraft) => self.open_format_of_draft(),
            None => {}
        }
    }

    pub(super) fn import_property_library(&mut self, ctx: &egui::Context, text: &str) {
        match Library::from_json(text) {
            Ok(lib) => match properties_step(&mut self.session, &self.plugins, &mut self.properties_ui, Step::Import(Box::new(lib))) {
                Ok(notice) => notice.into_iter().for_each(|n| self.notify(ctx, n)),
                Err(e) => self.notify_error(ctx, e),
            },
            Err(e) => self.notify_error(ctx, e),
        }
    }
}

#[cfg(test)]
mod tests;
