use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_ui::icons::{self, Icon};
use openecraft_api::params::text;
use openecraft_core::checks;
use openecraft_core::issue::Severity;
use openecraft_core::model::checks::Level;
use egui::RichText;
pub(crate) use openecraft_panes::app::check_ui::*;

impl App {
    /// The Messages pane: the messages of the project check as a table with filters;
    /// a click on a column sorts, a click on a row shows the object, right click for more.
    #[allow(clippy::too_many_lines)]
    pub(super) fn check_tab(&mut self, ui: &mut egui::Ui) {
        let issues = self.session.analysis.issues.clone();
        let open = |s| issues.iter().filter(|i| i.severity == s && !i.accepted).count();
        let accepted = issues.iter().filter(|i| i.accepted).count();
        let colors = crate::style::colors(self.dark);
        let mut export = false;
        let mut settings = false;
        if self.session.issues_outdated() {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tr("Results of an earlier state: the project changed since it was last checked")).weak());
                    if ui.button(tr("Check again")).on_hover_text(tr("Check the project as it is now")).clicked() {
                        self.session.plugins_changed();
                    }
                });
            });
            ui.add_space(4.0);
        }
        // A run of a part of the project (roadmap F15.3): after the checks were cancelled or while they run, the
        // messages of the part are found in the project as it is now, the others stay as they were.
        let mut scoped = None;
        let (ne, nw, ni) = (open(Severity::Error), open(Severity::Warning), open(Severity::Info));
        let (page_idx, selection_ids) = (self.session.page, self.editor.selection.clone());
        let can_scoped = self.session.can_check_scoped();
        let outdated = self.session.issues_outdated();
        let (scheme_names, in_use) = schemes(&self.session.prj.check_settings);
        let commands = commands_on(&self.plugins);
        let mut use_scheme = None;
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            let st = &mut self.check_ui;
            ui.horizontal_wrapped(|ui| {
                use crate::style::Level as StyleLevel;
                let e_text = super::counted(ne, tr("1 error"), tr_fmt!("{} errors", ne));
                if openecraft_ui::ui_kit::severity_chip(ui, StyleLevel::Error, &e_text, st.errors).on_hover_text(tr("Errors")).clicked() {
                    st.errors = !st.errors;
                }
                let w_text = super::counted(nw, tr("1 warning"), tr_fmt!("{} warnings", nw));
                if openecraft_ui::ui_kit::severity_chip(ui, StyleLevel::Warning, &w_text, st.warnings).on_hover_text(tr("Warnings")).clicked() {
                    st.warnings = !st.warnings;
                }
                let n_text = super::counted(ni, tr("1 note"), tr_fmt!("{} notes", ni));
                if openecraft_ui::ui_kit::severity_chip(ui, StyleLevel::Info, &n_text, st.notes).on_hover_text(tr("Notes")).clicked() {
                    st.notes = !st.notes;
                }
                ui.toggle_value(&mut st.accepted, tr_fmt!("Accepted ({})", accepted)).on_hover_text(tr("Show the messages accepted as checked"));
                ui.toggle_value(&mut st.current_page, tr("This page")).on_hover_text(tr("Only messages of the current page"));
                ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter")).desired_width(140.0));
                let why = tr("Only while the messages are of an earlier state and the project as it is now is analysed");
                ui.menu_button(tr("Check part of the project"), |ui| {
                    let run = |scope| openecraft_api::CheckRun { scope, ..Default::default() };
                    if ui.add_enabled(can_scoped, egui::Button::new(tr("Check this page"))).on_disabled_hover_text(why).clicked() {
                        scoped = Some(run(openecraft_api::RunScope::Pages(vec![page_idx])));
                    }
                    let picked = ui.add_enabled(can_scoped && !selection_ids.is_empty(), egui::Button::new(tr("Check the selection")));
                    let picked = if can_scoped { picked.on_disabled_hover_text(tr("Select objects on the page first")) } else { picked.on_disabled_hover_text(why) };
                    if picked.clicked() {
                        scoped = Some(run(openecraft_api::RunScope::Items(selection_ids.iter().map(|id| (page_idx, *id)).collect())));
                    }
                    let accepted_btn = ui.add_enabled(can_scoped, egui::Button::new(tr("Check only the accepted messages")));
                    if accepted_btn.on_hover_text(tr("Accepted messages that are no longer found disappear; the other messages stay as they are")).on_disabled_hover_text(why).clicked() {
                        scoped = Some(openecraft_api::CheckRun { completed_only: true, ..Default::default() });
                    }
                    if ui.button(tr("Check the entire project")).clicked() {
                        scoped = Some(run(openecraft_api::RunScope::Project));
                    }
                });
                ui.add_enabled_ui(commands, |ui| {
                    let shown = if in_use.is_empty() { tr("No check scheme").to_string() } else { in_use.clone() };
                    egui::ComboBox::from_id_salt("check_scheme").selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(in_use.is_empty(), tr("No check scheme")).clicked() && !in_use.is_empty() {
                            use_scheme = Some(String::new());
                        }
                        for name in &scheme_names {
                            if ui.selectable_label(*name == in_use, name.as_str()).clicked() && *name != in_use {
                                use_scheme = Some(name.clone());
                            }
                        }
                    });
                })
                .response
                .on_hover_text(tr("The check scheme the project uses: which checks run, the level and the category of their messages"))
                .on_disabled_hover_text(plugin_off());
                settings = icons::button(ui, Icon::Settings, tr("Check settings: checks, message levels, accepted messages")).clicked();
                export = ui.add_enabled_ui(!outdated, |ui| icons::button(ui, Icon::Download, tr("Export the messages as CSV"))).inner.on_disabled_hover_text(tr("The messages are those of an earlier state: check the project again before exporting them")).clicked();
            });
        });
        match scoped {
            // The whole project is checked beside the window, like "Check again".
            Some(run) if run.scope == openecraft_api::RunScope::Project && !run.completed_only => self.session.plugins_changed(),
            Some(run) => {
                self.session.check_scoped(&self.plugins, &run);
            }
            None => {}
        }
        if settings {
            self.check_ui.show_settings = true;
        }
        if let Some(name) = use_scheme {
            self.check_edit(ui.ctx(), Step::UseScheme(name));
        }
        if export {
            let csv = checks::issues_csv(&self.session.prj, &issues);
            self.export(ui.ctx(), "check.csv".into(), ("CSV", "csv"), csv);
        }
        let mut reason = std::mem::take(&mut self.check_ui.reason);
        let page = self.session.page;
        let sort = self.check_ui.sort;
        if !self.check_ui.is_current(&self.session) {
            // The messages follow in the next frame (`CheckUi::update`).
            ui.ctx().request_repaint();
        }
        let groups = self.check_ui.shown(page);
        let prj = &self.session.prj;
        let on = commands_on(&self.plugins);
        let explanations: std::collections::HashMap<&str, &str> = self.plugins.checks().filter_map(|c| Some((c.name.as_str(), text(c.explanation.as_ref()?)))).collect();
        let fixes: std::collections::HashSet<&str> = issues.iter().filter_map(|i| i.fix.as_ref()).map(|f| f.command.as_str()).filter(|c| self.plugins.command(c).is_some()).collect();
        let headings = groups.len() > 1 || groups.first().is_some_and(|g| !g.0.is_empty());
        let mut action = None;
        let mut sort_by = None;
        egui::ScrollArea::both().id_salt("messages").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("messages_table").striped(true).num_columns(5).spacing([12.0, 3.0]).show(ui, |ui| {
                for (c, title) in [(0, ""), (1, tr("Check")), (2, tr("Message")), (3, tr("Page")), (4, tr("Object"))] {
                    let arrow = if sort.0 == c { if sort.1 { " ⏶" } else { " ⏷" } } else { "" };
                    if ui.add(egui::Button::new(RichText::new(format!("{title}{arrow}")).strong()).frame(false)).clicked() {
                        sort_by = Some(c);
                    }
                }
                ui.end_row();
                for (category, rows) in &groups {
                    if headings {
                        ui.label(String::new());
                        let title = if category.is_empty() { tr("No category").to_string() } else { category.to_string() };
                        ui.label(RichText::new(tr_fmt!("{} ({})", title, rows.len())).strong());
                        ui.end_row();
                    }
                    for m in rows {
                        let (issue, pg, obj, check) = (&m.issue, &m.page, &m.object, &m.check);
                        let (icon, color) = match issue.severity {
                            Severity::Error => (Icon::Error, colors.error),
                            Severity::Warning => (Icon::Warning, colors.warning),
                            Severity::Info => (Icon::Info, ui.visuals().weak_text_color()),
                        };
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        icons::paint(ui.painter(), rect, if issue.accepted { Icon::Check } else { icon }, color);
                        ui.label(check.as_str()).on_hover_text(tr_fmt!("Code: {}", issue.code()));
                        let msg = if issue.accepted { RichText::new(issue.message()).weak() } else { RichText::new(issue.message()) };
                        let r = ui.add(egui::Label::new(msg).sense(egui::Sense::click()));
                        ui.label(pg);
                        ui.monospace(obj);
                        ui.end_row();
                        // The full text too: the column may be narrower than the message.
                        let layout = issue.target.is_none() && issue.check == "panel_layout";
                        let how = if issue.target.is_some() || layout { tr("Click to show, right click for more") } else { tr("Right click for more") };
                        let accepted = acceptance_text(&prj.check_settings, issue).map(|t| format!("\n\n{t}")).unwrap_or_default();
                        let explained = explanations.get(issue.check.as_str()).map(|t| format!("\n\n{t}")).unwrap_or_default();
                        let r = r.on_hover_text(format!("{}{explained}{accepted}\n\n{}", issue.message(), how));
                        if r.clicked() {
                            if let Some((pg, id)) = issue.target {
                                action = Some(Action::Jump(pg, id));
                            } else if layout {
                                action = Some(Action::ShowLayout);
                            }
                        }
                        r.context_menu(|ui| {
                            if issue.target.is_some() && ui.button(tr("Show")).clicked() {
                                if let Some((pg, id)) = issue.target {
                                    action = Some(Action::Jump(pg, id));
                                }
                                ui.close();
                            }
                            if let Some(fix) = issue.fix.as_ref().filter(|_| !issue.accepted) {
                                let known = fixes.contains(fix.command.as_str());
                                let fix_btn = ui.add_enabled(known, egui::Button::new(fix.title())).on_hover_text(tr("Quick fix: one undo step")).on_disabled_hover_text(tr("The plugin of the quick fix is switched off"));
                                if fix_btn.clicked() {
                                    action = Some(Action::Edit(Step::Fix(fix.command.clone(), fix.args.clone())));
                                    ui.close();
                                }
                            }
                            let label = if issue.accepted { tr("Take the acceptance back") } else { tr("Accept as checked") };
                            if ui.add_enabled(on, egui::Button::new(label)).on_disabled_hover_text(plugin_off()).clicked() {
                                action = Some(Action::Accept((*issue).clone(), !issue.accepted, String::new()));
                                ui.close();
                            }
                            if !issue.accepted {
                                ui.add_enabled_ui(on, |ui| ui.menu_button(tr("Accept with a reason"), |ui| {
                                    ui.add(egui::TextEdit::singleline(&mut reason).hint_text(tr("Why the message is accepted")).desired_width(240.0));
                                    if ui.add_enabled(!reason.trim().is_empty(), egui::Button::new(tr("Accept as checked"))).clicked() {
                                        action = Some(Action::Accept((*issue).clone(), true, reason.trim().to_string()));
                                        ui.close();
                                    }
                                }))
                                .response
                                .on_disabled_hover_text(plugin_off());
                            }
                            ui.add_enabled_ui(on, |ui| ui.menu_button(tr("Level of this kind of message"), |ui| {
                                for l in [Level::Error, Level::Warning, Level::Info, Level::Off] {
                                    if ui.button(level_title(l)).clicked() {
                                        action = Some(Action::Edit(Step::Level(issue.code(), Some(l))));
                                        ui.close();
                                    }
                                }
                                if ui.button(tr("As defined by the check")).clicked() {
                                    action = Some(Action::Edit(Step::Level(issue.code(), None)));
                                    ui.close();
                                }
                            }))
                            .response
                            .on_disabled_hover_text(plugin_off());
                            if !issue.check.is_empty() && ui.add_enabled(on, egui::Button::new(tr_fmt!("Switch off the check \"{}\"", check))).on_disabled_hover_text(plugin_off()).clicked() {
                                action = Some(Action::Edit(Step::Check(issue.check.clone(), false)));
                                ui.close();
                            }
                            ui.separator();
                            if icons::text_button(ui, Icon::Assistant, tr("Ask the AI assistant")).clicked() {
                                action = Some(Action::Ask((*issue).clone()));
                                ui.close();
                            }
                        });
                    }
                }
            });
            if groups.is_empty() {
                ui.label(tr("✔ No problems found."));
            }
        });
        self.check_ui.reason = std::mem::take(&mut reason);
        if let Some(c) = sort_by {
            let st = &mut self.check_ui;
            st.sort = if st.sort.0 == c { (c, !st.sort.1) } else { (c, false) };
        }
        match action {
            Some(Action::Jump(pg, id)) => self.goto(pg, id),
            Some(Action::ShowLayout) => self.show_pane(crate::dock::Pane::LayoutView),
            Some(Action::Edit(step)) => self.check_edit(ui.ctx(), step),
            Some(Action::Accept(issue, on, note)) => {
                let step = Step::Accept { issue, on, note, user: self.user_name(), date: self.today() };
                self.check_edit(ui.ctx(), step);
                self.check_ui.reason.clear();
            }
            Some(Action::Ask(issue)) => self.ask_about_issue(&issue),
            None => {}
        }
    }

    fn check_edit(&mut self, ctx: &egui::Context, step: Step) {
        if let Err(e) = check_step(&mut self.session, &self.plugins, step) {
            self.notify_error(ctx, e);
        }
    }

    pub(super) fn check_settings_body(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let checks: Vec<(String, String, String)> = self.plugins.checks().map(|c| (c.name.clone(), text(&c.title).to_string(), c.explanation.as_ref().map_or_else(|| c.name.clone(), |t| format!("{}\n\n{}", c.name, text(t))))).collect();
        // Unknown while the issues shown are not those of the project as it is.
        let (known, stale) = self.session.stale_accepted().map_or((false, Vec::new()), |s| (true, s));
        let (mut export, mut import) = (false, false);
        let commands = commands_on(&self.plugins);
        // Typing a note edits the copy (an open edit, see `open_check_settings`), the clicks become steps.
        let mut settings = self.session.prj.check_settings.clone();
        let s = &mut settings;
        // The checks switched off and the levels of the check scheme the project uses.
        let (disabled, levels) = (s.disabled_checks(), s.message_levels());
        let mut step = None;
        ui.scope(|ui| {
            openecraft_ui::ui_kit::toolbar(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    export = ui.button(tr("Export check scheme…")).on_hover_text(tr("Checks switched off and message levels as a file for other projects")).clicked();
                    import = ui.button(tr("Import check scheme…")).clicked();
                });
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(tr("Checks")).strong()).default_open(true).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("checks").max_height(240.0).show(ui, |ui| {
                        for (name, title, hover) in &checks {
                            let mut on = !disabled.contains(name);
                            if ui.add_enabled(commands, egui::Checkbox::new(&mut on, title)).on_hover_text(hover).on_disabled_hover_text(plugin_off()).changed() {
                                step = Some(Step::Check(name.clone(), on));
                            }
                        }
                    });
                });
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(tr_fmt!("Changed message levels ({})", levels.len())).strong()).show(ui, |ui| {
                    let mut remove = None;
                    for (code, level) in &levels {
                        ui.horizontal(|ui| {
                            ui.monospace(code);
                            ui.label(level_title(*level));
                            if icons::button(ui, Icon::Delete, tr("As defined by the check")).clicked() {
                                remove = Some(code.clone());
                            }
                        });
                    }
                    if let Some(c) = remove {
                        step = Some(Step::RemoveLevel(c));
                    }
                    if levels.is_empty() {
                        ui.weak(tr("Right click a message in the Messages pane to change its level."));
                    }
                });
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::CollapsingHeader::new(RichText::new(tr_fmt!("Accepted messages ({})", s.accepted.len())).strong()).show(ui, |ui| {
                    let mut reopen = s.reopen_changed;
                    let hint = tr("Off: a message stays accepted while its check finds it about the same objects, also after a rename");
                    if ui.add_enabled(commands, egui::Checkbox::new(&mut reopen, tr("Show accepted messages again when their text changes"))).on_hover_text(hint).on_disabled_hover_text(plugin_off()).changed() {
                        step = Some(Step::ReopenChanged(reopen));
                    }
                    let mut remove = None;
                    egui::ScrollArea::vertical().id_salt("accepted").max_height(220.0).show(ui, |ui| {
                        for (i, a) in s.accepted.iter_mut().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                if icons::button(ui, Icon::Delete, tr("Take the acceptance back")).clicked() {
                                    remove = Some(i);
                                }
                                let gone = known.then(|| stale.contains(&a.id));
                                let msg = if gone == Some(true) { RichText::new(&a.message).weak().strikethrough() } else { RichText::new(&a.message) };
                                let hover = match gone {
                                    Some(true) => tr("No longer reported"),
                                    Some(false) => tr("Still reported"),
                                    None => tr("Not known until the project is checked again"),
                                };
                                ui.label(msg).on_hover_text(hover);
                                ui.weak(format!("{} {}", a.user, a.date));
                            });
                            ui.add(egui::TextEdit::singleline(&mut a.note).hint_text(tr("Note")).desired_width(f32::INFINITY));
                        }
                    });
                    if let Some(i) = remove {
                        step = Some(Step::Unaccept(s.accepted[i].id.clone()));
                    }
                    if !stale.is_empty() && ui.button(tr_fmt!("Remove the {} messages no longer reported", stale.len())).clicked() {
                        step = Some(Step::RemoveStale(stale.clone()));
                    }
                });
            });
        });
        if let Err(e) = open_check_settings(&mut self.session, settings) {
            self.notify_error(ctx, e);
        }
        if let Some(step) = step {
            self.check_edit(ctx, step);
        }
        if export {
            self.export(ctx, "check_scheme.json".into(), (tr("Check scheme (JSON)"), "json"), checks::scheme_json(&self.session.prj));
        }
        if import {
            self.io.open(ctx, crate::io::Purpose::CheckScheme);
        }
    }
}

#[cfg(test)]
mod tests;
