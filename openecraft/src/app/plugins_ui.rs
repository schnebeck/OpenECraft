use super::App;
use egui::RichText;
use openecraft_api::params::{text, Kind};
use openecraft_api::{Command, Origin, PLUGIN_PATH_VAR};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use openecraft_ui::ui_kit::{card, chip, row_from_right, toolbar};
use serde_json::Value;
pub(crate) use openecraft_panes::app::plugins_ui::*;

impl App {
    /// The commands of the plugins act on the open project: without one they are greyed out
    /// (the welcome page), except those that need none (`Command::needs_project`), which run on
    /// the empty project behind the welcome page.
    pub(super) fn plugin_command_enabled(&self, c: &Command) -> bool {
        (!self.closed || !c.needs_project) && self.plugins.missing_right(c).is_none()
    }

    /// Why a command of a plugin is greyed out.
    pub(super) fn plugin_command_refusal(&self, c: &Command) -> String {
        match self.plugins.missing_right(c) {
            Some(right) if !self.closed => openecraft_core::collab::needs(right),
            _ => tr("Open or create a project first").to_string(),
        }
    }

    /// Opens the parameter form of a command (runs it at once when it has none).
    pub(super) fn start_plugin_command(&mut self, c: Command) {
        if !self.plugin_command_enabled(&c) {
            return;
        }
        self.plugin_cmds.used(&c.name);
        // Opened beside the page editor (from its ribbon or a tool pane such as Plugin commands):
        // its page and selection fill in the parameters naming them.
        let beside_page = matches!(self.active_doc, crate::dock::Pane::Page | crate::dock::Pane::PageView(_) | crate::dock::Pane::Tool(_));
        let pg = self.session.prj.pages.get(self.session.page).filter(|_| beside_page);
        let page = pg.map(openecraft_core::structure::page_full_name);
        let selection: Vec<u64> = pg.map(|_| self.editor.selection.iter().copied().collect()).unwrap_or_default();
        let texts = prefill(&c.params, page.as_deref(), &selection);
        self.plugins_ui.result = None;
        if c.params.is_empty() {
            self.run_plugin_command(&c, &[]);
        }
        self.plugins_ui.command = Some((c, texts));
    }

    fn run_plugin_command(&mut self, c: &Command, texts: &[String]) {
        // A translator may call a service: the Languages pane runs it beside the window, never on its thread.
        if c.name == openecraft_api::builtin::languages::MACHINE_TRANSLATE {
            let result = form_args(&c.params, texts).map(|args| {
                let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
                self.languages_ui.asked = Some((text("language"), text("translator")));
                self.languages_ui.open = true;
                tr("The machine translation runs beside the window; the Languages pane shows when it is done").to_string()
            });
            self.plugins_ui.result = Some(result);
            return;
        }
        let result = form_args(&c.params, texts).and_then(|args| {
            let done = self.session.run_command(&self.plugins, c, openecraft_core::engine::Origin::Editor, &args)?;
            // The user named this master here: it is read without asking.
            if let (true, Some(folder)) = (c.name == "set_library_master", args.get("folder").and_then(|v| v.as_str())) {
                self.library_masters.trust(folder);
            }
            Ok(done)
        });
        if result.is_ok() {
            self.find_ui.clear_results();
            self.unplaced_cache = Default::default();
        }
        self.plugins_ui.result = Some(result.map(|v| match v {
            Value::String(s) => s,
            Value::Null => tr("Done.").to_string(),
            v => serde_json::to_string_pretty(&v).unwrap_or_default(),
        }));
    }

    fn show_plugin_report(&mut self, name: String, title: String) {
        self.session.analysis_now(&self.plugins);
        let table = match self.plugins.report(&name) {
            Some(r) => (r.run)(&self.session.prj, &self.session.analysis),
            None => return,
        };
        self.plugins_ui.report = Some((name, title, table));
    }

    /// Plugins whose checks, reports or menu entries changed: the analysis is rebuilt.
    fn plugins_changed(&mut self) {
        self.session.plugins_changed();
    }

    pub(super) fn plugins_windows(&mut self, ctx: &egui::Context) {
        self.plugin_command_window(ctx);
        self.plugin_report_window(ctx);
    }

    /// Manage plugins: the plugins with what they add, switched on and off.
    pub(super) fn plugins_pane(&mut self, ui: &mut egui::Ui) {
        let mut toggled = Vec::new();
        let mut loaded = false;
        ui.scope(|ui| {
            card(ui, |ui| {
                ui.weak(tr_fmt!("Plugins add commands, checks, reports and exports. External plugins are loaded from the folders in the environment variable {} (one subfolder with a plugin.json per plugin).", PLUGIN_PATH_VAR));
                ui.add_space(4.0);
                ui.label(tr("Plugin folder"));
                row_from_right(ui, |ui| {
                    if ui.add_enabled(!self.plugins_ui.folder.trim().is_empty(), egui::Button::new(tr("Load plugins"))).clicked() {
                        loaded = self.plugins_ui.load_folder(&mut self.plugins);
                    }
                    let w = ui.available_width().max(120.0);
                    ui.add(egui::TextEdit::singleline(&mut self.plugins_ui.folder).desired_width(w))
                        .on_hover_text(tr("Folder containing plugin subfolders with plugin.json files"));
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for l in self.plugins.list() {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let mut on = l.enabled;
                            if ui.checkbox(&mut on, RichText::new(text(&l.info.name)).strong()).changed() {
                                toggled.push((l.info.id.clone(), on));
                            }
                            if !l.info.version.is_empty() {
                                chip(ui, &l.info.version);
                            }
                            match &l.origin {
                                Origin::BuiltIn => {
                                    chip(ui, tr("built-in"));
                                }
                                Origin::External(dir) => {
                                    ui.weak(dir.display().to_string());
                                }
                            }
                        });
                        if !l.info.description.is_empty() {
                            ui.label(text(&l.info.description));
                        }
                        let r = &l.registry;
                        ui.weak(tr_fmt!("{} commands, {} checks, {} reports, {} exports", r.commands.len(), r.checks.len(), r.reports.len(), r.exporters.len()));
                    });
                    ui.add_space(6.0);
                }
                for e in &self.plugins.errors {
                    ui.label(RichText::new(e).color(crate::style::error()));
                }
            });
        });
        if loaded || !toggled.is_empty() {
            for (id, on) in toggled {
                self.plugins.set_enabled(&id, on);
            }
            self.plugins_changed();
        }
    }

    /// Plugin commands: every command of the plugins by plugin, with a search; the star
    /// pins a command to the Plugins tab.
    pub(super) fn plugin_commands_pane(&mut self, ui: &mut egui::Ui) {
        let mut start = None;
        let mut star = None;
        let mut moved = None;
        // The favorites as the Plugins tab shows them: of the plugins switched on.
        let groups = self.plugin_groups();
        let all: Vec<&Command> = groups.iter().flat_map(|(_, c)| c).collect();
        let favorites: Vec<String> = crate::plugin_commands::pick(&self.plugin_cmds.favorites, &all, |c| &c.name).into_iter().map(|c| c.name.clone()).collect();
        toolbar(ui, |ui| {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Find, 16.0);
                ui.add(egui::TextEdit::singleline(&mut self.plugin_cmds.query).hint_text(tr("Search (* and ? as placeholders)…")).desired_width(f32::INFINITY));
            });
        });
        ui.add_space(6.0);
        let searching = !self.plugin_cmds.query.trim().is_empty();
        let mut found = 0;
        card(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (plugin, commands) in &groups {
                    let hits: Vec<&Command> = commands
                        .iter()
                        .filter(|c| self.plugin_cmds.matches(&[&super::ribbon_ui::humanize(&c.name), text(&c.help), plugin, &c.name]))
                        .collect();
                    if hits.is_empty() {
                        continue;
                    }
                    found += hits.len();
                    let header = format!("{plugin} ({})", hits.len());
                    egui::CollapsingHeader::new(header).id_salt(("plugin_commands", &plugin)).open(searching.then_some(true)).show(ui, |ui| {
                        for c in hits {
                            ui.horizontal(|ui| {
                                let fav = self.plugin_cmds.is_favorite(&c.name);
                                let tip = if fav { tr("Remove from favorites") } else { tr("Add to favorites") };
                                if icons::toggle_button(ui, if fav { Icon::StarFilled } else { Icon::Star }, tip, fav).clicked() {
                                    star = Some(c.name.clone());
                                }
                                if let Some(i) = favorites.iter().position(|f| *f == c.name) {
                                    for (up, icon, tip) in [(true, Icon::Upload, tr("Move up")), (false, Icon::Download, tr("Move down"))] {
                                        let step = openecraft_core::model::list_step(&favorites, i, up);
                                        if ui.add_enabled_ui(step.is_some(), |ui| icons::button(ui, icon, tip)).inner.clicked() {
                                            moved = step;
                                        }
                                    }
                                }
                                let enabled = self.plugin_command_enabled(c);
                                let r = ui.add_enabled_ui(enabled, |ui| icons::text_button(ui, Icon::Plugin, &super::ribbon_ui::humanize(&c.name))).inner;
                                if r.on_hover_text(text(&c.help)).on_disabled_hover_text(self.plugin_command_refusal(c)).clicked() {
                                    start = Some(c.clone());
                                }
                                ui.add(egui::Label::new(RichText::new(text(&c.help)).weak()).truncate());
                            });
                        }
                    });
                }
                if found == 0 {
                    ui.weak(tr("(no entries)"));
                }
            });
        });
        if let Some(name) = star {
            self.plugin_cmds.toggle_favorite(&name);
        }
        if let Some((name, before)) = moved {
            self.plugin_cmds.move_favorite(&name, before.as_deref());
        }
        if let Some(c) = start {
            self.start_plugin_command(c);
        }
    }

    fn plugin_command_window(&mut self, ctx: &egui::Context) {
        let Some((cmd, mut texts)) = self.plugins_ui.command.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, super::ribbon_ui::humanize(&cmd.name), "plugin_command", None);
        let mut open = !esc;
        let mut run = false;
        let mut cancel = false;
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(text(&cmd.help));
            if !cmd.params.is_empty() {
                egui::Grid::new("plugin_params").num_columns(2).show(ui, |ui| {
                    for (p, t) in cmd.params.iter().zip(texts.iter_mut()) {
                        let name = super::ribbon_ui::humanize(&p.name);
                        let name = if p.required { format!("{name} *") } else { name };
                        ui.label(name).on_hover_text(text(&p.help));
                        if p.kind == Kind::Bool && !p.required {
                            let label=match Kind::Bool.parse(t) {Some(Value::Bool(true))=>tr("Enabled"),Some(Value::Bool(false))=>tr("Disabled"),_=>tr("Use plugin default")};
                            egui::ComboBox::from_id_salt((&cmd.name,&p.name)).selected_text(label).show_ui(ui,|ui| {
                                ui.selectable_value(t,String::new(),tr("Use plugin default"));
                                ui.selectable_value(t,"true".into(),tr("Enabled"));
                                ui.selectable_value(t,"false".into(),tr("Disabled"));
                            });
                        } else if p.kind == Kind::Bool {
                            let mut on = Kind::Bool.parse(t) == Some(Value::Bool(true));
                            if ui.checkbox(&mut on, "").changed() {
                                *t = on.to_string();
                            }
                        } else {
                            ui.add(egui::TextEdit::singleline(t).hint_text(p.kind.hint()).desired_width(260.0));
                        }
                        ui.end_row();
                    }
                });
                ui.horizontal(|ui| {
                    run = icons::text_button(ui, Icon::Next, tr("Run")).clicked();
                    cancel = ui.button(tr("Cancel")).clicked();
                });
            }
            match &self.plugins_ui.result {
                Some(Ok(out)) => {
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| ui.monospace(out));
                }
                Some(Err(e)) => {
                    ui.separator();
                    ui.label(RichText::new(e).color(crate::style::error()));
                }
                None => {}
            }
        });
        if run {
            self.run_plugin_command(&cmd, &texts);
        }
        if open && !cancel {
            self.plugins_ui.command = Some((cmd, texts));
        }
    }

    fn plugin_report_window(&mut self, ctx: &egui::Context) {
        let Some((name, title, table)) = self.plugins_ui.report.take() else { return };
        let mut open = true;
        let (mut jump, mut export, mut refresh) = (None, false, false);
        egui::Window::new(title.as_str()).open(&mut open).default_size([700.0, 420.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                export = ui.add_enabled_ui(table.is_ok(), |ui| icons::text_button(ui, Icon::Download, tr("Export CSV"))).inner.clicked();
                refresh = icons::text_button(ui, Icon::Rotate, tr("Update")).clicked();
            });
            ui.separator();
            match &table {
                Ok(t) => {
                    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                        egui::Grid::new("plugin_report_grid").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            for h in t.header_texts() {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (row, target) in t.rows.iter().zip(t.targets.iter().chain(std::iter::repeat(&None))) {
                                for (i, cell) in row.iter().enumerate() {
                                    if i == 0 && target.is_some() {
                                        if ui.link(cell).clicked() {
                                            jump = *target;
                                        }
                                    } else {
                                        ui.label(cell);
                                    }
                                }
                                ui.end_row();
                            }
                        });
                        if t.rows.is_empty() {
                            ui.weak(tr("(no entries)"));
                        }
                    });
                }
                Err(e) => {
                    ui.label(RichText::new(e).color(crate::style::error()));
                }
            }
        });
        if let (true, Ok(t)) = (export, &table) {
            self.export(ctx, format!("{name}.csv"), ("CSV", "csv"), t.to_csv_bom());
        }
        if let Some((pg, id)) = jump {
            self.goto(pg, id);
        }
        if refresh {
            self.show_plugin_report(name, title);
        } else if open {
            self.plugins_ui.report = Some((name, title, table));
        }
    }
}

#[cfg(test)]
mod tests;
