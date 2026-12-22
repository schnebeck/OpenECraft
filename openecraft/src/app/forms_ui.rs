use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::forms::{self, Form, FormItem, FormLibrary, ReportForm};
use openecraft_core::geom::p;
use crate::io::Purpose;
use openecraft_core::model::{Project, ReportId, ReportKind};
use openecraft_core::table::Table;
use egui::RichText;
use openecraft_ui::ui_kit::{card, card_column, card_header, segmented_tabs, toolbar};
pub(crate) use openecraft_panes::app::forms_ui::*;

impl App {
    /// Writes what the controls of the pane changed (`edit`), the part `p` of the forms as they leave it.
    pub(super) fn forms_edit(&mut self, edit: Edit, p: Put) -> Result<(), String> {
        match edit {
            Edit::None => Ok(()),
            Edit::Open => {
                let mut after = self.session.prj.forms.clone();
                put(&mut after, p)?;
                if after == self.session.prj.forms {
                    return Ok(());
                }
                let op = TypedOp::set_field(FieldValue::forms(self.session.prj.forms.clone()), FieldValue::forms(after));
                self.session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
            }
            Edit::Step(command) => self.forms_step(Step::Put(command, Box::new(p))),
        }
    }

    /// Runs `step` as one undo step, an edit still open committed first; a refused step changes nothing and says why.
    /// The steps share the functions of the sheets plugin's commands but not its steps: the pane works with the plugin
    /// switched off, and on the pages of old files, whose ids repeat, where a command's step is refused.
    pub(super) fn forms_step(&mut self, step: Step) -> Result<(), String> {
        let edit = |app: &mut App, command: &str, f: &mut dyn FnMut(&mut Project) -> Result<(), String>| super::edit_copy(&mut app.session, command, f);
        match step {
            Step::CopyTitleBlock(from) => {
                // Named as the command would trim it.
                let name = unused(&self.session.prj, format!("{} (copy)", from.trim()));
                edit(self, "copy_title_block", &mut |prj| {
                    let f = Form { name: name.clone(), ..forms::find(prj, &from).into_owned() };
                    prj.forms.title_blocks.push(f);
                    Ok(())
                })?;
                (self.forms_ui.form, self.forms_ui.item) = (name, None);
            }
            Step::NewTitleBlock => {
                let name = unused(&self.session.prj, "My title block".into());
                edit(self, "new_title_block", &mut |prj| {
                    let line = FormItem::line(p(0.0, 0.0), p(forms::AREA_W, 0.0), 0.5);
                    prj.forms.title_blocks.push(Form { name: name.clone(), items: vec![line] });
                    Ok(())
                })?;
                (self.forms_ui.form, self.forms_ui.item) = (name, None);
            }
            // The names as stored, also those with blanks around them.
            Step::DefaultTitleBlock(name) => edit(self, "default_title_block", &mut |prj| {
                prj.forms.default_title_block = if name == forms::STANDARD { String::new() } else { name.clone() };
                Ok(())
            })?,
            Step::PageTypeTitleBlock(page_type, name) => edit(self, "page_type_title_block", &mut |prj| {
                if name.is_empty() {
                    prj.forms.page_type_title_blocks.remove(&page_type);
                } else {
                    prj.forms.page_type_title_blocks.insert(page_type.clone(), name.clone());
                }
                Ok(())
            })?,
            Step::SuggestStamp => edit(self, "suggest_stamp_texts", &mut |prj| {
                let s = &mut prj.forms.stamp;
                (s.draft, s.review, s.approved) = (tr("DRAFT").into(), tr("FOR APPROVAL").into(), tr("APPROVED").into());
                s.released.clear();
                Ok(())
            })?,
            Step::DeleteTitleBlock(name) => {
                edit(self, "remove_title_block", &mut |prj| if forms::delete_title_block(prj, &name) { Ok(()) } else { Err(tr_fmt!("No title block of the project named {}", name)) })?;
                self.forms_ui.item = None;
            }
            Step::NewScheme(kind, from) => {
                let mut name = String::new();
                edit(self, "new_report_scheme", &mut |prj| {
                    let schemes = forms::scheme_names(prj, kind);
                    name = (1..).map(|i| tr_fmt!("Scheme {}", i)).find(|n| !schemes.contains(n)).unwrap_or_default();
                    let form = forms::report_form(prj, kind, &from).cloned().unwrap_or_default();
                    prj.forms.schemes.push(forms::ReportScheme { name: name.clone(), kind, form });
                    Ok(())
                })?;
                self.forms_ui.scheme = name;
            }
            Step::DeleteScheme(kind, name) => {
                edit(self, "delete_report_scheme", &mut |prj| if forms::delete_scheme(prj, kind, &name) { Ok(()) } else { Err(tr_fmt!("Unknown scheme: {}", name)) })?;
                self.forms_ui.scheme.clear();
            }
            Step::Put(command, p) => edit(self, command, &mut |prj| put(&mut prj.forms, (*p).clone()))?,
        }
        Ok(())
    }

    /// Renames `old` to the name `typed` as one undo step; the pane follows the new name. A refused name changes
    /// nothing and says why; a name the project no longer has (undone, deleted, changed by another writer) is left.
    pub(super) fn forms_rename(&mut self, old: Named, typed: &str) -> Result<(), String> {
        let trimmed = typed.trim();
        match old {
            Named::TitleBlock(old) => {
                if typed == old || trimmed == old || !self.session.prj.forms.title_blocks.iter().any(|f| f.name == old) {
                    return Ok(());
                }
                super::edit_copy(&mut self.session, "name_title_block", |prj| forms::rename_title_block(prj, &old, typed))?;
                if self.forms_ui.form == old {
                    self.forms_ui.form = trimmed.to_string();
                }
            }
            Named::Scheme(kind, old) => {
                if typed == old || trimmed == old || !forms::scheme_names(&self.session.prj, kind).contains(&old) {
                    return Ok(());
                }
                super::edit_copy(&mut self.session, "name_report_scheme", |prj| {
                    if trimmed.is_empty() {
                        Err(tr("The scheme needs a name").to_string())
                    } else if forms::scheme_names(prj, kind).iter().any(|n| n == trimmed) {
                        Err(tr_fmt!("{} exists already", trimmed))
                    } else if forms::rename_scheme(prj, kind, &old, trimmed) {
                        Ok(())
                    } else {
                        Err(tr_fmt!("Unknown scheme: {}", old))
                    }
                })?;
                if self.forms_ui.scheme == old {
                    self.forms_ui.scheme = trimmed.to_string();
                }
            }
        }
        Ok(())
    }

    /// Renames by the name typed into a name field, in the project it was typed for whichever is in front, and says
    /// why when the name is refused.
    pub(super) fn forms_rename_typed(&mut self, ctx: &egui::Context) {
        let Some(t) = self.forms_ui.typed_name.take() else { return };
        if self.session_of(t.project).is_none() {
            return;
        }
        let (front, shown) = (self.current, (self.forms_ui.form.clone(), self.forms_ui.scheme.clone()));
        self.activate(t.project);
        let renamed = self.forms_rename(t.old, &t.typed);
        self.activate(front);
        // The pane shows the project in front.
        if t.project != front {
            (self.forms_ui.form, self.forms_ui.scheme) = shown;
        }
        if let Err(e) = renamed {
            self.notify_error(ctx, e);
        }
    }

    /// Renames by the typed name once its field lost the focus (left, its tab or pane not shown, its window closed);
    /// called every frame after the panes are drawn. The field tells it had the focus where it is drawn (`typed_seen`):
    /// egui keeps the focus per viewport, so the main window does not see a field focused in a pane window.
    pub(super) fn forms_typed_left(&mut self, ctx: &egui::Context) {
        if !std::mem::take(&mut self.forms_ui.typed_seen) {
            self.forms_rename_typed(ctx);
        }
    }

    /// Keeps the text typed into a name field (`typed`, when it changed); a name typed before for another field or
    /// form is renamed first. `focused`: the field of the text has the focus.
    fn typed_into(&mut self, ctx: &egui::Context, typed: Option<TypedName>, focused: bool) {
        if let Some(t) = typed {
            if self.forms_ui.typed_name.as_ref().is_some_and(|b| (b.project, b.field, &b.old) != (t.project, t.field, &t.old)) {
                self.forms_rename_typed(ctx);
            }
            self.forms_ui.typed_name = Some(t);
        }
        self.forms_ui.typed_seen |= focused;
    }

    /// Writes the edits and then the steps of the pane, saying why one was refused.
    fn forms_write(&mut self, ctx: &egui::Context, edits: Vec<(Edit, Put)>, steps: Vec<Step>) {
        let edits = edits.into_iter().map(|(e, p)| self.forms_edit(e, p)).collect::<Vec<_>>();
        let steps = steps.into_iter().map(|s| self.forms_step(s)).collect::<Vec<_>>();
        for e in edits.into_iter().chain(steps).filter_map(Result::err) {
            self.notify_error(ctx, e);
        }
    }

    pub(super) fn forms_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let mut template_action = None;
        ui.scope(|ui| {
            segmented_tabs(
                ui,
                "forms_tabs",
                &[
                    (Tab::TitleBlocks, tr("Title blocks")),
                    (Tab::Reports, tr("Report forms")),
                    (Tab::Frames, tr("Plot frames")),
                    (Tab::PageTemplates, tr("Page templates")),
                ],
                &mut self.forms_ui.tab,
            );
            ui.add_space(6.0);
            match self.forms_ui.tab {
                Tab::TitleBlocks => action = self.title_block_tab(ui),
                Tab::Reports => action = self.report_form_tab(ui),
                Tab::Frames => self.frame_tab(ui),
                Tab::PageTemplates => template_action = self.template_tab(ui),
            }
        });
        if let Some(a) = template_action {
            self.template_action(ctx, a);
        }
        if std::mem::take(&mut self.forms_ui.choose_picture) {
            self.io.open(ctx, Purpose::FormImage);
        }
        match action {
            Some(Action::LoadCompany) => self.parts_ui.server.library(ctx, openecraft_parts::api::FORMS_LIBRARY),
            Some(Action::PublishCompany) if self.may_export(ctx) => {
                let json = serde_json::to_string(&FormLibrary::of(&self.session.prj)).unwrap_or_default();
                self.parts_ui.server.save_library(ctx, openecraft_parts::api::FORMS_LIBRARY, &json);
            }
            Some(Action::PublishCompany) | None => {}
            Some(Action::Import) => self.io.open(ctx, Purpose::Forms),
            Some(Action::Export) => {
                let lib = FormLibrary::of(&self.session.prj);
                let json = serde_json::to_string_pretty(&lib).unwrap_or_default();
                self.export(ctx, "title_blocks.json".into(), (tr("OpenECraft title blocks"), "json"), json);
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn title_block_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let (mut edits, mut steps) = (Vec::new(), Vec::new());
        let mut name = (None, false);
        let names = forms::names(&self.session.prj);
        let server_ok = !self.parts_ui.server.read_only() && !self.parts_ui.server.busy();
        let current = self.current;
        let fu = &mut self.forms_ui;
        let prj: &Project = &self.session.prj;
        if !names.contains(&fu.form) {
            fu.form = if prj.forms.default_title_block.is_empty() { forms::STANDARD.into() } else { prj.forms.default_title_block.clone() };
            fu.item = None;
        }
        let custom = prj.forms.title_blocks.iter().position(|f| f.name == fu.form);
        toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Title block"));
                egui::ComboBox::from_id_salt("tbsel").selected_text(&fu.form).width(180.0).show_ui(ui, |ui| {
                    for n in &names {
                        let tag = if prj.forms.title_blocks.iter().any(|f| &f.name == n) { "" } else { "  (built-in)" };
                        if ui.selectable_label(&fu.form == n, format!("{n}{tag}")).clicked() {
                            fu.form = n.clone();
                            fu.item = None;
                        }
                    }
                });
                if ui.button(tr("Copy as new")).on_hover_text(tr("Editable copy of this title block")).clicked() {
                    steps.push(Step::CopyTitleBlock(fu.form.clone()));
                }
                if ui.button(tr("New empty")).clicked() {
                    steps.push(Step::NewTitleBlock);
                }
                let is_default = prj.forms.default_title_block == fu.form || (prj.forms.default_title_block.is_empty() && fu.form == forms::STANDARD);
                if ui.add_enabled(!is_default, egui::Button::new(tr("Use for all pages"))).on_hover_text(tr("Project default; pages can choose their own in the page properties")).clicked() {
                    steps.push(Step::DefaultTitleBlock(fu.form.clone()));
                }
                if custom.is_some() && icons::text_button(ui, Icon::Delete, tr("Delete")).on_hover_text(tr("The pages, page templates, plot frames and page types that chose it get the default")).clicked() {
                    steps.push(Step::DeleteTitleBlock(fu.form.clone()));
                }
                ui.separator();
                if icons::text_button(ui, Icon::Upload, tr("Import…")).clicked() {
                    action = Some(Action::Import);
                }
                if ui.add_enabled_ui(!prj.forms.title_blocks.is_empty(), |ui| icons::text_button(ui, Icon::Download, tr("Export…"))).inner.on_hover_text(tr("The project's own title blocks")).clicked() {
                    action = Some(Action::Export);
                }
                ui.separator();
                ui.label(tr("Company library"));
                let tip = tr("Title blocks, report schemes and plot frames shared by all projects on the parts server (Parts › Parts server)");
                if ui.add_enabled(server_ok, egui::Button::new(tr("Load"))).on_hover_text(tip).clicked() {
                    action = Some(Action::LoadCompany);
                }
                let own = !FormLibrary::of(prj).is_empty();
                if ui.add_enabled(server_ok && own, egui::Button::new(tr("Publish"))).on_hover_text(tr("Replaces the company library with the project's own title blocks, report schemes and plot frames (editors of the parts server)")).clicked() {
                    action = Some(Action::PublishCompany);
                }
            });
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt("tb_scroll").auto_shrink([false, false]).show(ui, |ui| {
            card(ui, |ui| {
                egui::CollapsingHeader::new(tr("Title block by page type")).id_salt("tbtypes").show(ui, |ui| {
                    ui.weak(tr("For pages that choose none; before the plot frame's title block and the project default."));
                    egui::Grid::new("tbtypegrid").num_columns(2).show(ui, |ui| {
                        for (key, title) in forms::PAGE_TYPES {
                            ui.label(tr(title));
                            let current = prj.forms.page_type_title_blocks.get(key).cloned().unwrap_or_default();
                            let shown = if current.is_empty() { tr("(project default)").to_string() } else { current.clone() };
                            let (mut chosen, mut changed) = (current, false);
                            egui::ComboBox::from_id_salt(("tbtype", key)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                                changed |= ui.selectable_value(&mut chosen, String::new(), tr("(project default)")).changed();
                                for n in &names {
                                    changed |= ui.selectable_value(&mut chosen, n.clone(), n).changed();
                                }
                            });
                            if changed {
                                steps.push(Step::PageTypeTitleBlock(key.to_string(), chosen));
                            }
                            ui.end_row();
                        }
                    });
                });
                egui::CollapsingHeader::new(tr("Stamp")).id_salt("tbstamp").show(ui, |ui| {
                    let mut stamp = prj.forms.stamp.clone();
                    let (edit, suggest) = stamp_editor(ui, prj, &mut stamp);
                    edits.push((edit, Put::Stamp(stamp)));
                    if suggest {
                        steps.push(Step::SuggestStamp);
                    }
                });
                let used = (0..prj.pages.len()).filter(|&i| forms::title_block(prj, i).name == fu.form).count();
                ui.weak(tr_fmt!("Used on {} of {} pages", used, prj.pages.len()));
            });
            ui.add_space(6.0);
            let page = self.session.page.min(prj.pages.len().saturating_sub(1));
            match custom {
                None => {
                    card(ui, |ui| {
                        ui.colored_label(crate::style::lock(), tr("Built-in title blocks are read only – use “Copy as new” to make your own."));
                        let mut form = forms::find(prj, &fu.form).into_owned();
                        preview(ui, fu, prj, page, &mut form, false);
                    });
                }
                Some(ci) => {
                    let mut form = prj.forms.title_blocks[ci].clone();
                    let mut edit = Edit::None;
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(tr("Name"));
                            name = name_field(ui, "tbname", current, fu.typed_name.as_ref(), Named::TitleBlock(form.name.clone()));
                        });
                        edit.changed(preview(ui, fu, prj, page, &mut form, true));
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::horizontal().id_salt("tbedit_h").auto_shrink([false, true]).show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            card_column(ui, 380.0, |ui| {
                                if let Some(i) = add_buttons(ui, &mut form.items, p(forms::AREA_W / 2.0, forms::AREA_H / 2.0), "{project}") {
                                    fu.item = Some(i);
                                    edit.clicked(true, "add_form_element");
                                }
                                if let Some(i) = item_list(ui, "tbitems", &form.items, fu.item) {
                                    fu.item = Some(i);
                                }
                            });
                            card_column(ui, 340.0, |ui| {
                                edit.and(item_properties(ui, fu, &mut form.items));
                            });
                            card_column(ui, 340.0, |ui| {
                                card_header(ui, tr("Placeholders"));
                                ui.weak(tr("Click to add to the selected text."));
                                egui::ScrollArea::vertical().id_salt("tbph").max_height(240.0).show(ui, |ui| {
                                    for (ph, meaning) in forms::PLACEHOLDERS {
                                        ui.horizontal(|ui| {
                                            if ui.link(RichText::new(ph).monospace()).clicked() {
                                                if let Some(FormItem::Text { text, .. }) = fu.item.and_then(|i| form.items.get_mut(i)) {
                                                    text.push_str(ph);
                                                    edit.clicked(true, "add_placeholder");
                                                }
                                            }
                                            ui.weak(tr(meaning));
                                        });
                                    }
                                });
                            });
                        });
                    });
                    edits.push((edit, Put::TitleBlock(form.name.clone(), form)));
                }
            }
        });
        let ctx = ui.ctx().clone();
        self.forms_write(&ctx, edits, steps);
        self.typed_into(&ctx, name.0, name.1);
        action
    }

    #[allow(clippy::too_many_lines)]
    fn report_form_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let mut steps = Vec::new();
        let mut name = (None, false);
        let reports = self.report_list("");
        let current = self.current;
        let fu = &mut self.forms_ui;
        let prj: &Project = &self.session.prj;
        let kind = *fu.report.get_or_insert(ReportKind::DeviceList.into());
        let kind_title = reports.iter().find(|(k, _)| *k == kind).map(|(_, t)| t.clone()).unwrap_or_else(|| kind.title());
        let schemes = forms::scheme_names(prj, kind);
        if !schemes.contains(&fu.scheme) {
            fu.scheme.clear();
        }
        toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Report"));
                egui::ComboBox::from_id_salt("rfkind").selected_text(kind_title.clone()).width(220.0).show_ui(ui, |ui| {
                    for (k, title) in &reports {
                        ui.selectable_value(&mut fu.report, Some(*k), title);
                    }
                });
                ui.label(tr("Scheme"));
                let standard = tr("Standard form of the report");
                let current = if fu.scheme.is_empty() { standard.to_string() } else { fu.scheme.clone() };
                egui::ComboBox::from_id_salt("rfscheme").selected_text(current).width(200.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut fu.scheme, String::new(), standard);
                    for s in &schemes {
                        ui.selectable_value(&mut fu.scheme, s.clone(), s);
                    }
                });
                if icons::text_button(ui, Icon::Plus, tr("New scheme")).on_hover_text(tr("Named copy of this form, for report blocks")).clicked() {
                    steps.push(Step::NewScheme(kind, fu.scheme.clone()));
                }
                if ui.add_enabled_ui(!fu.scheme.is_empty(), |ui| icons::text_button(ui, Icon::Delete, tr("Delete"))).inner.clicked() {
                    steps.push(Step::DeleteScheme(kind, fu.scheme.clone()));
                }
                ui.separator();
                if icons::text_button(ui, Icon::Upload, tr("Import…")).clicked() {
                    action = Some(Action::Import);
                }
                if icons::text_button(ui, Icon::Download, tr("Export…")).on_hover_text(tr("The project's own title blocks and report schemes")).clicked() {
                    action = Some(Action::Export);
                }
            });
        });
        ui.add_space(6.0);
        let table = (fu.report == Some(kind)).then(|| self.session.report(kind)).flatten();
        let Some(table) = table else {
            if fu.report != Some(kind) {
                fu.scheme.clear();
            }
            self.forms_write(&ui.ctx().clone(), Vec::new(), steps);
            return action;
        };
        let headers: Vec<&str> = table.header_keys();
        let titles: Vec<&str> = table.header_texts();
        let stored = if fu.scheme.is_empty() { prj.forms.reports.get(&kind) } else { prj.forms.schemes.iter().find(|s| s.kind == kind && s.name == fu.scheme).map(|s| &s.form) };
        let exists = stored.is_some();
        let mut form = stored.cloned().unwrap_or_default();
        let mut edit = Edit::None;
        let mut moved = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card(ui, |ui| {
                egui::Grid::new("rform").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    if !fu.scheme.is_empty() {
                        ui.label(tr("Scheme name"));
                        // The text typed for a scheme undone or deleted meanwhile is not shown over the next.
                        name = name_field(ui, "rfschemename", current, fu.typed_name.as_ref().filter(|_| exists), Named::Scheme(kind, fu.scheme.clone()));
                        ui.end_row();
                    }
                    ui.label(tr("Page heading"));
                    edit.changed(ui.add(egui::TextEdit::singleline(&mut form.title).hint_text(kind_title.clone()).desired_width(320.0)).changed());
                    ui.end_row();
                    edit.changed(rows_field(ui, &mut form, kind));
                    ui.label(tr("Text size"));
                    let size = drag(ui, &mut form.text_size, |d| d.speed(0.05).range(0.0..=5.0).clamp_existing_to_range(false).suffix(" mm"));
                    edit.changed(size.on_hover_text(tr("0 = fitted to the rows per page")).changed());
                    ui.end_row();
                    ui.label(tr("Group column"));
                    let first = tr_fmt!("{} (first column)", titles.first().copied().unwrap_or(""));
                    let current = if form.group.is_empty() { first.clone() } else { title_of(&form.group, &headers, &titles).to_string() };
                    let mut changed = false;
                    egui::ComboBox::from_id_salt("rfgroup").selected_text(current).width(240.0).show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut form.group, String::new(), first).changed();
                        for (h, title) in headers.iter().zip(&titles).skip(1) {
                            changed |= ui.selectable_value(&mut form.group, h.to_string(), *title).changed();
                        }
                    })
                    .response
                    .on_hover_text(tr("Report blocks start new pages for every value of this column"));
                    edit.changed(changed);
                    ui.end_row();
                    ui.label("");
                    edit.changed(ui.checkbox(&mut form.blank_repeats, tr("Leave repeated values of the first column blank")).changed());
                    ui.end_row();
                    ui.label("");
                    edit.changed(ui.checkbox(&mut form.shade_rows, tr("Shade every second row")).changed());
                    ui.end_row();
                    if kind == ReportId::from(ReportKind::BillOfMaterials) || table.sum_rows > 0 {
                        ui.label("");
                        let mut sums = !form.hide_sums;
                        let check = ui.checkbox(&mut sums, tr("Sum of the prices")).on_hover_text(tr("Adds up the prices per currency in the total row below the last row of the report"));
                        if check.changed() {
                            form.hide_sums = !sums;
                            edit.changed(true);
                        }
                        ui.end_row();
                    }
                    ui.label("");
                    let mut drawn = form.layout.is_some();
                    if ui.checkbox(&mut drawn, tr("Own drawn form")).on_hover_text(tr("Draw the page yourself: graphics for every page and a row drawing repeated for every row; texts take the columns as placeholders")).changed() {
                        let width = openecraft_core::frame::of_page(prj, self.session.page).area().width() - 17.0;
                        form.layout = drawn.then(|| forms::starting_layout(&headers, &titles, &table.widths, width));
                        fu.item = None;
                        edit.changed(true);
                    }
                    ui.end_row();
                    if openecraft_core::report_blocks::has_graphic(kind) && form.layout.is_none() {
                        ui.label("");
                        let graphic = ui.checkbox(&mut form.graphic, tr("Graphical form"))
                            .on_hover_text(tr("Draws the strip with its terminals and jumpers, the cables with their cores, or the copper bars for the workshop, instead of a table; the columns of the form are not used"));
                        edit.changed(graphic.changed());
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);
            if let Some(layout) = &mut form.layout {
                card(ui, |ui| {
                    let page = self.session.page.min(prj.pages.len().saturating_sub(1));
                    edit.and(super::form_layout_ui::layout_editor(ui, fu, prj, page, layout, &table, &kind_title));
                });
                ui.add_space(6.0);
            }
            // The part data a bill of materials shows when the form names it, after the report's columns.
            let (mut all_headers, mut all_titles, mut widths, mut on_demand) = (headers.clone(), titles.clone(), table.widths.clone(), table.on_demand.clone());
            for d in forms::offered_columns(kind, &table) {
                on_demand.push(all_headers.len());
                all_headers.push(&d.name);
                all_titles.push(tr(&d.name));
                widths.push(1.2);
            }
            ui.columns(2, |cols| {
                card(&mut cols[0], |ui| {
                    let (columns, column_moved) = columns_editor(ui, &mut form, &all_headers, &all_titles, &widths, &on_demand);
                    edit.and(columns);
                    moved = column_moved;
                });
                card(&mut cols[1], |ui| {
                    edit.and(filter_editor(ui, &mut form, &all_headers, &all_titles));
                    ui.add_space(8.0);
                    edit.and(sort_editor(ui, &mut form, &all_headers, &all_titles));
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Reset to standard")).clicked() {
                    form = ReportForm::default();
                    edit.clicked(true, "reset_report_form");
                }
                ui.weak(tr("Applies to report pages, the PDF and the print export."));
            });
        });
        let mut command = None;
        if let Some(m) = moved {
            command = column_move(kind, &fu.scheme, &mut form, &table, m);
            // A plugin's report moves its column in the form: a step of its own.
            if command.is_none() {
                edit.clicked(true, "move_report_column");
            }
        }
        let edits = vec![(edit, Put::Report(kind, fu.scheme.clone(), form))];
        let ctx = ui.ctx().clone();
        self.forms_write(&ctx, edits, steps);
        self.typed_into(&ctx, name.0, name.1);
        if let Some(args) = command {
            self.named_step(&ctx, "move_report_column", args);
        }
        action
    }
}

/// A column moved in the columns editor: the arguments of `move_report_column` for a built-in
/// report, so the step is typed. shortcut: the headers of a plugin's report are not known to a
/// command, so its `form` changes here with the rest of the form, until commands see the registry.
fn column_move(kind: ReportId, scheme: &str, form: &mut ReportForm, table: &Table, (column, before): (String, Option<String>)) -> Option<serde_json::Value> {
    if kind.builtin().is_some() {
        return Some(super::plugins_ui::move_args(serde_json::json!({ "kind": kind.as_str(), "scheme": scheme, "column": column }), before));
    }
    // The columns are the ones of the report: the move is not refused.
    let _ = forms::move_report_column(form, table, &column, before.as_deref());
    None
}
#[cfg(test)]
mod tests;
