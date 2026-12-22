use super::{backstage::tile, App, Replace};
use openecraft_core::model::Project;
use openecraft_core::project_templates::{self as templates};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::Icon;
pub(crate) use openecraft_panes::app::templates_ui::*;

impl App {
    fn template_library(&mut self) -> Vec<(Project, bool)> {
        if self.templates_ui.library.is_none() {
            let user = match folder() {
                Some(dir) => {
                    let (found, errors) = templates::read_folder(&dir);
                    self.templates_ui.errors = errors;
                    found.into_iter().map(|(_, t)| t).collect()
                }
                None => self.templates_ui.stored.clone(),
            };
            self.templates_ui.library = Some(templates::library(user));
        }
        self.templates_ui.library.clone().unwrap_or_default()
    }

    /// The templates of the backstage page New, those used lately first: a click asks for
    /// the name, creator and date of the project (and the values of a parametric template);
    /// the menu of a tile opens the template itself to change it or deletes one of the user.
    pub(super) fn backstage_templates(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let lib = crate::recent::recent_first(self.template_library(), |(t, _)| templates::name(t), &self.templates_ui.recent);
        let (mut start, mut edit, mut delete) = (None, None, None);
        ui.horizontal_wrapped(|ui| {
            for (i, (t, own)) in lib.iter().enumerate() {
                let title = templates::shown(&templates::name(t));
                let tip = if *own { tr_fmt!("{} (template of the user)", templates::shown(&t.template.description)) } else { templates::shown(&t.template.description) };
                let r = tile(ui, Icon::Template, &title).on_hover_text(tip);
                if r.clicked() {
                    start = Some(i);
                }
                r.context_menu(|ui| {
                    if ui.button(tr("Edit template")).clicked() {
                        edit = Some(i);
                    }
                    if *own && ui.button(tr("Delete template")).clicked() {
                        delete = Some(i);
                    }
                });
            }
        });
        for e in self.templates_ui.errors.clone() {
            ui.colored_label(crate::style::lock(), e);
        }
        if let Some(i) = start {
            self.ask_start(lib[i].0.clone());
        }
        if let Some(i) = edit {
            let mut prj = templates::from_template(&lib[i].0, "", "");
            if prj.info.date.trim().is_empty() {
                prj.info.date = openecraft_ui::io::today();
            }
            self.request_replace(&ctx, Replace::Project(Box::new(prj), None));
            self.show_pane(crate::dock::Pane::Tool(crate::dock::ToolPane::ProjectTemplate));
        }
        if let Some(i) = delete {
            self.delete_template(&ctx, &templates::name(&lib[i].0));
        }
    }

    /// Asks for the name, creator and date of a project started from `t`: today where the
    /// user is, by the template's creator, without one by `settings::signer` (a name the
    /// project server knows, else the override identity, else the account name; never the
    /// creator of the project open). A creator the user clears stays cleared.
    pub(super) fn ask_start(&mut self, t: Project) {
        let values = t.template.parameters.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
        let creator = if t.info.creator.trim().is_empty() {
            openecraft_core::settings::signer(&self.remote.known_names(), &openecraft_core::settings::account_name())
        } else {
            t.info.creator.clone()
        };
        // A template made with the US conventions keeps them.
        let us = openecraft_core::us::inches(&t);
        self.templates_ui.start = Some(Start { template: t, values, name: String::new(), creator, date: openecraft_ui::io::local_today(), us });
    }

    /// Starts the project of `s`; the template goes to the top of those used lately once
    /// the project is replaced. A field left blank is not given: the name is the one the
    /// template computes (New project for a template without parameters), the creator the
    /// template's own (filled as the template fills it), the date today.
    pub(super) fn start_from_template(&mut self, ctx: &egui::Context, s: &Start) {
        let name = if s.name.trim().is_empty() && s.template.template.parameters.is_empty() { tr("New project") } else { s.name.trim() };
        let date = if s.date.trim().is_empty() { openecraft_ui::io::local_today() } else { s.date.trim().to_string() };
        match templates::instantiate(&s.template, name, &date, &s.values) {
            Ok(mut prj) => {
                if prj.info.name.trim().is_empty() {
                    prj.info.name = tr("New project").into();
                }
                let creator = s.creator.trim();
                if !creator.is_empty() && creator != s.template.info.creator.trim() {
                    prj.info.creator = creator.to_string();
                }
                if s.us {
                    if let Err(e) = openecraft_core::us::adopt(&mut prj) {
                        self.notify_error(ctx, e);
                        return;
                    }
                }
                self.request_replace(ctx, Replace::Template(Box::new(prj), templates::name(&s.template)));
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    fn delete_template(&mut self, ctx: &egui::Context, name: &str) {
        let result = match folder() {
            Some(dir) => templates::remove_from_folder(&dir, name).map(|_| ()),
            None => {
                self.templates_ui.stored.retain(|t| templates::name(t) != name);
                Ok(())
            }
        };
        self.templates_ui.library = None;
        self.templates_ui.recent.retain(|n| n != name);
        match result {
            Ok(()) => self.notify(ctx, tr_fmt!("Template {} deleted", name)),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// File › Save as project template: asks for its name and description.
    pub(super) fn save_as_template(&mut self) {
        let prj = &self.session.prj;
        self.templates_ui.save = Some(Save { name: templates::name(prj), description: prj.template.description.clone() });
    }

    pub(super) fn template_windows(&mut self, ctx: &egui::Context) {
        self.start_project_template_window(ctx);
        self.save_project_template_window(ctx);
    }

    fn start_project_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.templates_ui.start.take() else { return };
        let title = tr_fmt!("New project from {}", templates::shown(&templates::name(&s.template)));
        let (window, esc) = self.dialogs.window(ctx, &title, "start_template", None);
        let mut open = !esc;
        let (mut create, mut cancel) = (false, false);
        let computed = templates::values(&s.template.template, &s.values);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("template_values").num_columns(3).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Project name"));
                // Left blank, a template with parameters computes the name itself.
                let hint = if s.template.template.parameters.is_empty() { tr("New project") } else { "" };
                ui.add(egui::TextEdit::singleline(&mut s.name).hint_text(hint).desired_width(200.0));
                ui.end_row();
                ui.label(tr("Created by"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.creator, 200.0));
                ui.end_row();
                ui.label(tr("Date"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.date, 200.0));
                ui.end_row();
                ui.label(tr("Conventions"));
                ui.checkbox(&mut s.us, tr("US: inches, NFPA symbols and ladder rungs"))
                    .on_hover_text(tr("Lengths in inches, the NFPA symbols and the ladder frame of 11 x 17 in whose rungs are numbered after the page (page 20: 2001 to 2060); off: millimetres and IEC"));
                ui.end_row();
                for p in &s.template.template.parameters {
                    ui.label(label(&p.label, &p.name));
                    let v = s.values.entry(p.name.clone()).or_default();
                    if p.choices.is_empty() {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, v, 200.0));
                    } else {
                        egui::ComboBox::from_id_salt(("template_choice", &p.name)).selected_text(v.clone()).width(200.0).show_ui(ui, |ui| {
                            for c in &p.choices {
                                ui.selectable_value(v, c.clone(), c);
                            }
                        });
                    }
                    ui.weak(&p.unit);
                    ui.end_row();
                }
            });
            ui.separator();
            match &computed {
                Ok(values) => {
                    egui::Grid::new("template_results").num_columns(3).spacing([10.0, 2.0]).show(ui, |ui| {
                        for f in &s.template.template.formulas {
                            let v = values.iter().find(|(n, _)| *n == f.name).map(|(_, v)| v.as_str()).unwrap_or_default();
                            ui.weak(label(&f.label, &f.name));
                            ui.label(v);
                            ui.weak(&f.unit);
                            ui.end_row();
                        }
                    });
                }
                Err(e) => {
                    ui.colored_label(crate::style::lock(), e);
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                create = ui.add_enabled(computed.is_ok(), egui::Button::new(tr("Create"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if create {
            self.start_from_template(ctx, &s);
        } else if open && !cancel {
            self.templates_ui.start = Some(s);
        }
    }

    fn save_project_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.templates_ui.save.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Save as project template"), "save_template", None);
        let mut open = !esc;
        let (mut save, mut export, mut cancel) = (false, false, false);
        let exists = self.template_library().iter().any(|(t, own)| *own && templates::name(t).eq_ignore_ascii_case(s.name.trim()));
        let bundled = templates::BUILTIN.iter().any(|(n, _)| n.eq_ignore_ascii_case(s.name.trim()) || tr(n).eq_ignore_ascii_case(s.name.trim()));
        let problems = templates::problems(&self.session.prj);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("save_template").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Name"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.name, 260.0));
                ui.end_row();
                ui.label(tr("Description"));
                ui.add(egui::TextEdit::multiline(&mut s.description).desired_rows(2).desired_width(260.0));
                ui.end_row();
            });
            match folder() {
                Some(dir) => ui.weak(tr_fmt!("Saved in {}, where the command line finds it too", dir.display())),
                None => ui.weak(tr("Saved in the browser")),
            };
            if exists {
                ui.colored_label(crate::style::warning(), tr("A template of this name is replaced."));
            } else if bundled {
                ui.colored_label(crate::style::warning(), tr("It takes the place of the bundled template of this name."));
            }
            for p in &problems {
                ui.colored_label(crate::style::lock(), p);
            }
            ui.horizontal(|ui| {
                save = ui.add_enabled(!s.name.trim().is_empty() && problems.is_empty(), egui::Button::new(tr("Save"))).clicked();
                export = ui.button(tr("Export as file…")).on_hover_text(tr("A template file to pass on; New › From a template file… starts projects from it")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        let t = templates::save_as(&self.session.prj, &s.name, &s.description);
        if save && self.may_export(ctx) {
            let result = match folder() {
                Some(dir) => templates::write_to_folder(&dir, &t, true).map(|_| ()),
                None => {
                    self.templates_ui.stored.retain(|x| !templates::name(x).eq_ignore_ascii_case(&templates::name(&t)));
                    self.templates_ui.stored.push(t);
                    Ok(())
                }
            };
            self.templates_ui.library = None;
            match result {
                Ok(()) => self.notify_ok(ctx, tr_fmt!("Template {} saved", s.name.trim())),
                Err(e) => self.notify_error(ctx, e),
            }
        } else if export {
            let file = templates::file_name(&s.name);
            match t.checked_json() {
                Ok(json) => self.export(ctx, file, (tr("OpenECraft project template"), "oec"), json),
                Err(e) => self.notify_error(ctx, tr_fmt!("Export failed: {}", e)),
            }
        } else if open && !cancel {
            self.templates_ui.save = Some(s);
        }
    }
}

#[cfg(test)]
mod tests;
