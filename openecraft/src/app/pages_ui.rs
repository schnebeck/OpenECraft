use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::document;
use openecraft_core::frame::{self, Labels, Paper};
use crate::io::{Loaded, Purpose};
use openecraft_core::page_templates::{self, Library};
use egui::RichText;
use openecraft_ui::ui_kit::{card, card_column, toolbar};
pub(crate) use openecraft_panes::app::pages_ui::*;

impl App {
    #[allow(clippy::too_many_lines)]
    pub(super) fn frame_tab(&mut self, ui: &mut egui::Ui) {
        let names = frame::names(&self.session.prj);
        let pu = &mut self.pages_ui;
        let prj = &*self.session.prj;
        let mut step = None;
        if !names.contains(&pu.frame) {
            pu.frame = frame::page_frame_name(prj, self.session.page).to_string();
            pu.rename = pu.frame.clone();
        }
        let default = if prj.forms.default_frame.is_empty() { frame::DEFAULT.to_string() } else { prj.forms.default_frame.clone() };
        // The project's own frame, editable while no standard shadows it.
        let shadowed = prj.shadowed("plot_frame", &pu.frame).map(str::to_string);
        let custom = prj.forms.frames.iter().position(|f| f.name == pu.frame).filter(|_| shadowed.is_none());
        let title_blocks = openecraft_core::forms::names(prj);
        toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Plot frame"));
                egui::ComboBox::from_id_salt("frame_sel").selected_text(frame::display_name(&pu.frame)).width(200.0).show_ui(ui, |ui| {
                    for n in &names {
                        let label = match prj.shadowed("plot_frame", n) {
                            Some(standard) => tr_fmt!("{} (standard {})", frame::display_name(n), standard),
                            None if frame::is_builtin(n) && prj.library_plot_frame(n).is_none() => tr_fmt!("{} (built-in)", frame::display_name(n)),
                            None => frame::display_name(n),
                        };
                        if ui.selectable_label(&pu.frame == n, label).clicked() {
                            pu.frame = n.clone();
                            pu.rename = n.clone();
                        }
                    }
                });
                if ui.button(tr("Copy as new")).on_hover_text(tr("Editable copy of this plot frame")).clicked() {
                    let mut name = tr_fmt!("{} (copy)", frame::display_name(&pu.frame));
                    while names.contains(&name) {
                        name.push('+');
                    }
                    step = Some(Step::CopyFrame { from: pu.frame.clone(), name });
                }
                let is_default = pu.frame == default;
                if ui.add_enabled(!is_default, egui::Button::new(tr("Use as project default"))).on_hover_text(tr("Frame of all pages that do not choose one")).clicked() {
                    step = Some(Step::DefaultFrame(pu.frame.clone()));
                }
                if let Some(i) = custom {
                    let used = prj.pages.iter().filter(|p| p.frame == pu.frame).count();
                    if ui.add_enabled(used == 0 && !is_default, egui::Button::new(tr("Delete"))).on_hover_text(tr("Only frames no page uses can be deleted")).clicked() {
                        step = Some(Step::DeleteFrame(i, pu.frame.clone()));
                    }
                }
            });
        });
        if step.is_some() {
            self.frame_step(ui.ctx(), step);
            return;
        }
        ui.add_space(4.0);
        ui.weak(tr_fmt!("Project default: {}", frame::display_name(&default)));
        if let Some(standard) = &shadowed {
            ui.weak(tr_fmt!("From the standard {}: copy it to change it", standard));
        }
        ui.add_space(4.0);
        let mut f = frame::find(prj, &pu.frame);
        let used = prj.pages.iter().enumerate().filter(|(i, _)| frame::page_frame_name(prj, *i) == pu.frame).count();
        let mut areas = None;
        egui::ScrollArea::vertical().id_salt("frame_scroll").auto_shrink([false, false]).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("frame_scroll_h").auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    card_column(ui, 460.0, |ui| {
                        ui.add_enabled_ui(custom.is_some(), |ui| {
                            egui::Grid::new("frame_props").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                                ui.label(tr("Name"));
                                ui.horizontal(|ui| {
                                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut pu.rename, 160.0));
                                    let new = pu.rename.trim().to_string();
                                    let ok = !new.is_empty() && new != f.name && !names.contains(&new);
                                    if ui.add_enabled(ok, egui::Button::new(tr("Rename"))).on_hover_text(tr("Pages and templates using the frame follow")).clicked() {
                                        if let Some(index) = custom {
                                            step = Some(Step::RenameFrame { index, old: f.name.clone(), new });
                                        }
                                    }
                                });
                                ui.end_row();
                                ui.label(tr("Paper"));
                                egui::ComboBox::from_id_salt("frame_paper").selected_text(f.paper.name()).show_ui(ui, |ui| {
                                    for paper in Paper::ALL {
                                        ui.selectable_value(&mut f.paper, paper, paper.name());
                                    }
                                });
                                ui.end_row();
                                if f.paper == Paper::Custom {
                                    ui.label(tr("Width / height (mm)"));
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut f.custom[0]).range(50.0..=5000.0).clamp_existing_to_range(false));
                                        ui.add(egui::DragValue::new(&mut f.custom[1]).range(50.0..=5000.0).clamp_existing_to_range(false));
                                    });
                                } else {
                                    ui.label(tr("Orientation"));
                                    ui.horizontal(|ui| {
                                        ui.radio_value(&mut f.landscape, true, tr("Landscape"));
                                        ui.radio_value(&mut f.landscape, false, tr("Portrait"));
                                    });
                                }
                                ui.end_row();
                                ui.label(tr("Border distance (mm)"));
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut f.margin).range(0.0..=50.0).clamp_existing_to_range(false).speed(0.5)).on_hover_text(tr("Left and right"));
                                    let mut y = f.margin_y.unwrap_or(f.margin);
                                    if ui.add(egui::DragValue::new(&mut y).range(0.0..=50.0).clamp_existing_to_range(false).speed(0.5)).on_hover_text(tr("Top and bottom")).changed() {
                                        f.set_margin_y(Some(y));
                                    }
                                });
                                ui.end_row();
                                ui.label(if f.artwork.is_empty() {tr("Show generated frame")} else {tr("Show frame artwork")});
                                ui.checkbox(&mut f.visible, "");
                                ui.end_row();
                                ui.label(tr("Column / row strips"));
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut f.strips, "");
                                    ui.add_enabled(f.strips, egui::DragValue::new(&mut f.strip).range(2.0..=20.0).clamp_existing_to_range(false).speed(0.5).suffix(" mm"));
                                });
                                ui.end_row();
                                ui.label("");
                                ui.add_enabled_ui(f.strips, |ui| {
                                    ui.checkbox(&mut f.right_strip, tr("Row labels also on the right"));
                                    ui.checkbox(&mut f.bottom_strip, tr("Column labels also at the bottom"));
                                });
                                ui.end_row();
                                ui.label(tr("Columns / rows"));
                                ui.horizontal(|ui| {
                                    ui.add_enabled(f.column_areas.is_empty(), egui::DragValue::new(&mut f.columns).range(1..=60).clamp_existing_to_range(false));
                                    ui.add_enabled(f.row_areas.is_empty(), egui::DragValue::new(&mut f.rows).range(1..=40).clamp_existing_to_range(false));
                                });
                                ui.end_row();
                                ui.label(tr("Path areas"));
                                ui.vertical(|ui| areas = areas_ui(ui, &mut f));
                                ui.end_row();
                                for (label, value, id_source) in [(tr("Column labels"), &mut f.column_labels, "col_labels"), (tr("Row labels"), &mut f.row_labels, "row_labels")] {
                                    ui.label(label);
                                    egui::ComboBox::from_id_salt(id_source).selected_text(value.title()).show_ui(ui, |ui| {
                                        for l in [Labels::Numbers, Labels::ZeroBasedNumbers, Labels::Letters] {
                                            ui.selectable_value(value, l, l.title());
                                        }
                                    });
                                    ui.end_row();
                                }
                                ui.label(tr("Ladder rungs"));
                                ui.horizontal_wrapped(|ui| {
                                    let mut on = f.ladder.is_some();
                                    let r = ui.checkbox(&mut on, tr("Number the rows as rungs"));
                                    r.on_hover_text(tr("A ladder diagram after NFPA 79: one ladder per column, its rows numbered down the first column, then down the next; cross references and device numbers name the rung"));
                                    if on != f.ladder.is_some() {
                                        f.ladder = on.then(frame::Ladder::default);
                                    }
                                    if let Some(l) = f.ladder.as_mut() {
                                        ui.label(tr("First rung"));
                                        ui.add(egui::DragValue::new(&mut l.first).range(0..=1).clamp_existing_to_range(false));
                                        ui.checkbox(&mut l.page_prefix, tr("After the page (page 20: 2001)"));
                                    }
                                });
                                ui.end_row();
                                ui.label(tr("Column numbering"));
                                egui::ComboBox::from_id_salt("col_numbering").selected_text(f.column_numbering.title()).width(180.0).show_ui(ui, |ui| {
                                    for n in frame::ColumnNumbering::all() {
                                        ui.selectable_value(&mut f.column_numbering, n, n.title());
                                    }
                                })
                                .response
                                .on_hover_text(tr("Whether the columns start again on every page or continue over the pages of the project or of the same structure"));
                                ui.end_row();
                                ui.label(tr("Title block"));
                                let shown = if f.title_block.is_empty() { tr("(project default)").to_string() } else { f.title_block.clone() };
                                egui::ComboBox::from_id_salt("frame_tb").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut f.title_block, String::new(), tr("(project default)"));
                                    for n in &title_blocks {
                                        ui.selectable_value(&mut f.title_block, n.clone(), n);
                                    }
                                })
                                .response
                                .on_hover_text(tr("Title block of the pages with this frame that choose none, e.g. a narrower one for A4 portrait"));
                                ui.end_row();
                                ui.label(tr("Title block height (mm)"));
                                ui.add(egui::DragValue::new(&mut f.title_height).range(0.0..=100.0).clamp_existing_to_range(false).speed(0.5))
                                    .on_hover_text(tr("Height reserved for the title block on a 400 mm wide border; 0: the standard 32 mm"));
                                ui.end_row();
                            });
                        });
                        if custom.is_none() {
                            ui.weak(tr("Built-in frames cannot be changed; copy one to adapt it."));
                        }
                    });
                    card_column(ui, 260.0, |ui| {
                        frame_preview(ui, &f, prj, self.session.page);
                        if !f.artwork.is_empty() {
                            ui.label(tr_fmt!("Frame artwork: {} primitives", f.artwork.len()));
                        }
                        ui.label(RichText::new(f.summary()).strong());
                        let a = f.area();
                        ui.label(tr_fmt!("Drawing area {} x {} mm, column width {} mm", format!("{:.0}", a.width()), format!("{:.0}", a.height()), format!("{:.1}", f.column_width())));
                        if !f.column_areas.is_empty() || !f.row_areas.is_empty() {
                            ui.label(tr_fmt!("Path areas: {} columns, {} rows", f.column_count(), f.row_count()));
                        }
                        ui.label(tr_fmt!("Used by {} pages", used));
                    });
                });
            });
        });
        if let Some(a) = areas {
            edit_areas(&mut f, a);
        }
        // The values first: a rename is a step of its own after them.
        if let Some(i) = custom {
            if let Err(e) = open_frame(&mut self.session, i, f) {
                self.notify_error(ui.ctx(), e);
            }
        }
        self.frame_step(ui.ctx(), step);
    }

    /// Runs the click of the plot frame tab, if any; the tab follows the frame it made, renamed or deleted.
    fn frame_step(&mut self, ctx: &egui::Context, step: Option<Step>) {
        let Some(step) = step else { return };
        let shown = match &step {
            Step::CopyFrame { name, .. } | Step::RenameFrame { new: name, .. } => Some(name.clone()),
            Step::DeleteFrame(..) => Some(String::new()),
            _ => None,
        };
        match pages_step(&mut self.session, step) {
            Ok(_) => {
                if let Some(name) = shown {
                    self.pages_ui.frame.clone_from(&name);
                    self.pages_ui.rename = name;
                }
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    pub(super) fn template_tab(&mut self, ui: &mut egui::Ui) -> Option<TemplateAction> {
        let ctx = ui.ctx().clone();
        let mut action = None;
        let mut insert = None;
        let mut remove = None;
        let mut step = None;
        toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Save current page as template…")).clicked() {
                    self.open_save_template();
                }
                let page = self.session.page;
                let pg = &self.session.prj.pages[page];
                if pg.kind == openecraft_core::model::PageKind::Cover && !openecraft_core::cover::own_layout(&self.session.prj, pg) {
                    let hover = tr("Puts the title, the description and the box of the current cover sheet on the page as texts and a rectangle to move, change or delete; their values stay special texts that follow the project");
                    if ui.button(tr("Edit cover sheet layout")).on_hover_text(hover).clicked() {
                        step = Some(Step::EditCover(page));
                    }
                }
                if ui.button(tr("Import…")).on_hover_text(tr("Page templates (JSON) from another project")).clicked() {
                    action = Some(TemplateAction::Import);
                }
                if ui.add_enabled(!self.session.prj.page_templates.is_empty(), egui::Button::new(tr("Export…"))).on_hover_text(tr("The project's own page templates as a file")).clicked() {
                    action = Some(TemplateAction::Export);
                }
            });
        });
        ui.add_space(4.0);
        ui.weak(tr("A template sets the page type, plot frame, title block, structure and description of a new page and places its content."));
        ui.add_space(6.0);
        card(ui, |ui| {
            egui::ScrollArea::both().id_salt("page_templates_scroll").auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("page_templates").num_columns(6).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.strong(tr("Name"));
                    ui.strong(tr("Page type"));
                    ui.strong(tr("Plot frame"));
                    ui.strong(tr("Description"));
                    ui.strong(tr("Content"));
                    ui.label("");
                    ui.end_row();
                    for t in page_templates::all(&self.session.prj) {
                        let standard = self.session.prj.shadowed("page_template", &t.name).map(str::to_string);
                        let own = standard.is_none() && self.session.prj.page_templates.iter().any(|x| x.name == t.name);
                        let name = page_templates::display_name(&t.name);
                        ui.label(match &standard {
                            Some(standard) => RichText::new(tr_fmt!("{} (standard {})", name, standard)),
                            None if own => RichText::new(&name).strong(),
                            None => RichText::new(tr_fmt!("{} (built-in)", name)),
                        });
                        ui.label(t.kind.label());
                        ui.label(if t.frame.is_empty() { tr("(project default)").to_string() } else { frame::display_name(&t.frame) });
                        ui.label(&t.description);
                        let n = t.content.symbols.len() + t.content.wires.len() + t.content.texts.len() + t.content.shapes.len();
                        ui.label(n.to_string());
                        ui.horizontal(|ui| {
                            if ui.button(tr("Insert page")).on_hover_text(tr("New page after the current one")).clicked() {
                                insert = Some(t.clone());
                            }
                            let copy_hover = if t.kind == openecraft_core::model::PageKind::Cover { tr("A template of the project to change; a cover sheet gets its layout as texts and a box to edit") } else { tr("A template of the project to change") };
                            if icons::button(ui, Icon::Copy, copy_hover).clicked() {
                                self.pages_ui.copy_template = Some((t.name.clone(), tr_fmt!("{} (copy)", name)));
                            }
                            if own && icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                                remove = Some(t.name.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        });
        if let Some((from, mut name)) = self.pages_ui.copy_template.take() {
            let mut keep = true;
            ui.horizontal(|ui| {
                ui.label(tr_fmt!("Copy of {} named", page_templates::display_name(&from)));
                let r = ui.add(openecraft_ui::ui_kit::text_field(ui, &mut name, 200.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Copy"))).clicked() || (enter && !name.trim().is_empty()) {
                    step = Some(Step::CopyTemplate { from: from.clone(), name: name.trim().to_string() });
                    keep = false;
                }
                if ui.button(tr("Cancel")).clicked() {
                    keep = false;
                }
            });
            if keep {
                self.pages_ui.copy_template = Some((from, name));
            }
        }
        if let Some(step) = step {
            let done = match &step {
                Step::CopyTemplate { name, .. } => tr_fmt!("Page template {} saved", name),
                _ => tr("The cover sheet has its own layout now").to_string(),
            };
            match pages_step(&mut self.session, step) {
                Ok(_) => self.notify(&ctx, done),
                Err(e) => self.notify_error(&ctx, e),
            }
        }
        if let Some(t) = insert {
            self.insert_template(&ctx, &t);
        }
        if let Some(name) = remove {
            if let Err(e) = pages_step(&mut self.session, Step::DeleteTemplate(name)) {
                self.notify_error(&ctx, e);
            }
        }
        action
    }

    pub(super) fn insert_template(&mut self, ctx: &egui::Context, t: &page_templates::PageTemplate) {
        let at = (self.session.page + 1).min(self.session.prj.pages.len());
        match pages_step(&mut self.session, Step::InsertTemplate(Box::new(t.clone()), at)) {
            Ok(Some(i)) => self.goto_page(i, 0),
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, e),
        }
    }

    pub(super) fn template_action(&mut self, ctx: &egui::Context, action: TemplateAction) {
        match action {
            TemplateAction::Import => self.io.open(ctx, Purpose::PageTemplates),
            TemplateAction::Export => {
                let lib = Library { page_templates: self.session.prj.page_templates.clone() };
                self.export(ctx, "page_templates.json".into(), (tr("OpenECraft page templates"), "json"), lib.to_json());
            }
        }
    }

    pub(super) fn open_save_template(&mut self) {
        let pg = &self.session.prj.pages[self.session.page];
        let name = if pg.description.is_empty() { tr("My page").to_string() } else { pg.description.clone() };
        self.pages_ui.template_name = Some(name);
    }

    pub(super) fn save_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.pages_ui.template_name.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Save page as template"), "save_page_template", None);
        let mut open = !esc;
        let mut save = false;
        let mut cancel = false;
        let exists = self.session.prj.page_templates.iter().any(|t| t.name == name.trim());
        let shadowed = self.session.prj.shadowed("page_template", name.trim()).map(str::to_string);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr("The page type, plot frame, title block, structure, description and the whole content are saved."));
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.text_edit_singleline(&mut name);
            });
            if let Some(standard) = &shadowed {
                ui.colored_label(crate::style::lock(), tr_fmt!("The standard {} has a template of this name: choose another name", standard));
            } else if exists {
                ui.colored_label(crate::style::lock(), tr("A template of this name is replaced."));
            }
            ui.horizontal(|ui| {
                save = ui.add_enabled(!name.trim().is_empty() && shadowed.is_none(), egui::Button::new(tr("Save"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if save {
            let t = page_templates::from_page(&self.session.prj, self.session.page, &name);
            match pages_step(&mut self.session, Step::SaveTemplate(Box::new(t))) {
                Ok(_) => self.notify(ctx, tr_fmt!("Page template {} saved", name.trim())),
                Err(e) => self.notify_error(ctx, e),
            }
        } else if open && !cancel {
            self.pages_ui.template_name = Some(name);
        }
    }

    /// A file chosen for a document page: replaces the file of the page waiting for
    /// one, otherwise becomes a new page after the current one.
    pub(super) fn load_document(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = crate::io::short_name(&loaded.name).to_string();
        let step = Step::Document { replace: self.pages_ui.replace_document.take(), after: self.session.page, name: name.clone(), bytes: loaded.bytes.clone() };
        match pages_step(&mut self.session, step) {
            Ok(added) => {
                if let Some(i) = added {
                    self.goto_page(i, 0);
                }
                self.notify(ctx, tr_fmt!("Document {} embedded ({})", name, document::size_text(loaded.bytes.len())));
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    pub(super) fn save_document(&mut self, ctx: &egui::Context, page: usize) {
        if !self.may_export(ctx) {
            return;
        }
        let Some(doc) = self.session.prj.pages[page].graphics().document().cloned() else { return };
        match doc.bytes() {
            Ok(bytes) => {
                let ext = doc.extension();
                match self.io.save_bytes_as(&doc.name, (doc.kind().title(), &ext), &bytes) {
                    Ok(Some(path)) => self.notify_ok(ctx, tr_fmt!("Exported {}", crate::io::short_name(&path))),
                    Ok(None) => {}
                    Err(e) => self.notify_error(ctx, tr_fmt!("Export failed: {}", e)),
                }
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }
}

#[cfg(test)]
mod tests;
