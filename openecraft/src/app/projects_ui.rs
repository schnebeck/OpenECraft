use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use openecraft_core::archive::{self, ArchiveOptions};
use crate::io::{self, Purpose};
use openecraft_core::model::*;
use openecraft_core::projects::{self, Batch, Entry};
use openecraft_core::issue::Severity;
use openecraft_core::{options, subproject, verify};
use egui::RichText;
use openecraft_ui::io as fs;
pub(crate) use openecraft_panes::app::projects_ui::*;

impl App {
    pub(super) fn projects_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut action = None;
        let mut typed = Vec::new();
        ui.scope(|ui| {
            openecraft_ui::ui_kit::segmented_tabs(
                ui,
                "projects_tabs",
                &[
                    (Tab::Database, tr("Project database")),
                    (Tab::Subprojects, tr("Subprojects")),
                    (Tab::Options, tr("Options")),
                    (Tab::Archive, tr("Archive and version")),
                    (Tab::Verification, tr("Verification")),
                ],
                &mut self.projects_ui.tab,
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("projects_tab_scroll").auto_shrink([false, false]).show(ui, |ui| {
                action = match self.projects_ui.tab {
                    Tab::Database => self.database_tab(ui),
                    Tab::Subprojects => self.subprojects_tab(ui),
                    Tab::Options => self.options_tab(ui, &mut typed),
                    Tab::Archive => self.archive_tab(ui),
                    Tab::Verification => self.verification_tab(ui),
                };
            });
        });
        // The typing first: a click after it commits it as a step of its own.
        if let Err(e) = open_model_options(&mut self.session, &typed) {
            self.notify(ctx, e);
        }
        match action {
            // Like a recent file: the questions about unsaved changes and an older format first.
            Some(Action::Open(path)) => self.request_replace(ctx, super::Replace::Path(path)),
            Some(Action::Goto(page, id)) => self.goto(page, id),
            Some(Action::Notify(msg)) => self.notify(ctx, msg),
            Some(Action::Extract) => self.extract_subproject(ctx),
            Some(Action::Insert) => self.io.open(ctx, Purpose::Subproject),
            Some(Action::OpenArchive) => self.io.open(ctx, Purpose::Project),
            Some(Action::Archive) => {
                let st = &self.projects_ui;
                let opts = ArchiveOptions { comment: st.comment.clone(), date: fs::today(), pdf: st.pdf.then_some(openecraft_pdf::pdf::document_with), compact: st.compact };
                self.start_archive(ctx, opts);
            }
            Some(Action::Batch(paths)) => self.run_batch(ctx, paths),
            Some(Action::Copy(paths)) => {
                if let Some(folder) = fs::pick_folder() {
                    self.copy_projects(&paths, &folder);
                }
            }
            Some(Action::Step(step)) => self.run_projects_step(ctx, step),
            None => {}
        }
    }

    /// Runs the click `step` of the pane; one refused changes nothing and keeps what the pane shows.
    fn run_projects_step(&mut self, ctx: &egui::Context, step: Step) {
        let define = matches!(step, Step::Define(_));
        match projects_step(&mut self.session, &self.plugins, step) {
            Ok(Done::Switched(n)) => self.notify(ctx, tr_fmt!("{} options switched", n)),
            Ok(Done::Note(note)) => self.notify(ctx, note),
            Ok(Done::Repaired(repaired)) => {
                self.projects_ui.repaired = repaired;
                self.projects_ui.result = Some(verify::verify_with(&self.session.prj, &openecraft_analysis::checked_analysis(&self.session.prj)));
            }
            Ok(_) if define => self.projects_ui.new_option.clear(),
            Ok(_) => {}
            Err(e) => self.notify(ctx, e),
        }
        // Hidden objects can no longer be selected.
        let prj = &self.session.prj;
        self.editor.selection.retain(|id| options::in_pages(prj, *id));
    }

    // --------------------------------------------------------------- database

    #[allow(clippy::too_many_lines)]
    fn database_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        if !fs::has_file_system() {
            ui.label(tr("The project database needs the desktop version: the browser cannot search folders."));
            return None;
        }
        let mut action = None;
        let st = &mut self.projects_ui;
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::FolderOpen, tr("Add folder…")).on_hover_text(tr("Adds the project files and archives of a folder and its subfolders")).clicked() {
                    if let Some(folder) = fs::pick_folder() {
                        let found = scan(&folder, st.verify_scan);
                        st.db.update_folder(&folder, found);
                    }
                }
                if icons::text_button(ui, Icon::Rotate, tr("Update all")).clicked() {
                    for folder in st.db.folders.clone() {
                        let found = scan(&folder, st.verify_scan);
                        st.db.update_folder(&folder, found);
                    }
                }
                ui.checkbox(&mut st.verify_scan, tr("Verify while reading"));
            });
            let mut remove = None;
            for f in &st.db.folders {
                ui.horizontal(|ui| {
                    if icons::button(ui, Icon::Delete, tr("Remove the folder from the database")).clicked() {
                        remove = Some(f.clone());
                    }
                    ui.label(f);
                });
            }
            if let Some(f) = remove {
                st.db.remove_folder(&f);
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Search"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.query, 240.0))
                    .on_hover_text(tr("Terms separated by ';': key=value (equal), key~text (contains) or text found anywhere"));
                if ui.button(tr("Select all")).clicked() {
                    st.selected = st.db.search(&st.query).iter().map(|e| e.path.clone()).collect();
                }
                if ui.button(tr("Select none")).clicked() {
                    st.selected.clear();
                }
            });
        });
        let found: Vec<Entry> = st.db.search(&st.query).into_iter().cloned().collect();
        let open_file = self.session.file_name.clone();
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::ScrollArea::both().id_salt("project_db").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("project_db_grid").striped(true).num_columns(9).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("");
                    for h in [tr("Name"), tr("Description"), tr("Company"), tr("Date"), tr("Revision"), tr("Pages"), tr("Check"), tr("File")] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for e in &found {
                        let mut on = st.selected.contains(&e.path);
                        if ui.checkbox(&mut on, "").changed() {
                            if on {
                                st.selected.insert(e.path.clone());
                            } else {
                                st.selected.remove(&e.path);
                            }
                        }
                        if !e.error.is_empty() {
                            ui.colored_label(crate::style::error(), &e.error);
                            for _ in 0..6 {
                                ui.label("");
                            }
                        } else {
                            let name = if open_file.as_deref() == Some(e.path.as_str()) { RichText::new(&e.name).strong() } else { RichText::new(&e.name) };
                            if ui.link(name).on_hover_text(tr("Open the project")).clicked() {
                                action = Some(Action::Open(e.path.clone()));
                            }
                            ui.label(&e.description);
                            ui.label(&e.company);
                            ui.label(&e.date);
                            ui.label(&e.revision);
                            ui.label(e.pages.to_string());
                            match e.verified {
                                Some((0, 0)) => ui.label("✔"),
                                Some((err, warn)) => ui.label(super::errors_warnings(err, warn)),
                                None => ui.label("–"),
                            };
                        }
                        let mut file = io::short_name(&e.path).to_string();
                        if e.archive {
                            file = tr_fmt!("{} (archive)", file);
                        }
                        if !e.parent.is_empty() {
                            file = tr_fmt!("{} (subproject of {})", file, e.parent);
                        }
                        ui.label(file).on_hover_text(&e.path);
                        ui.end_row();
                    }
                });
            });
            if found.is_empty() {
                ui.weak(tr("No projects. Add a folder with project files."));
            }
            let selected: Vec<String> = st.selected.iter().filter(|p| st.db.entries.iter().any(|e| &e.path == *p && e.error.is_empty())).cloned().collect();
            openecraft_ui::ui_kit::hairline(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr_fmt!("{} projects selected", selected.len()));
                if ui.add_enabled(!selected.is_empty(), egui::Button::new(tr("Verify selected"))).clicked() {
                    for p in &selected {
                        if let Ok(bytes) = fs::read_file(p) {
                            st.db.upsert(Entry::read(p, &bytes, Some(openecraft_analysis::checked_analysis)));
                        }
                    }
                }
                egui::ComboBox::from_id_salt("copy_scope").selected_text(st.copy_scope.title()).show_ui(ui, |ui| {
                    for scope in openecraft_core::project_copy::Scope::ALL {
                        ui.selectable_value(&mut st.copy_scope, scope, scope.title()).on_hover_text(scope.tip());
                    }
                });
                if ui.add_enabled(!selected.is_empty(), egui::Button::new(tr("Copy selected…"))).on_hover_text(tr("Copies the selected projects into a folder, each stored as its original")).clicked() {
                    action = Some(Action::Copy(selected.clone()));
                }
            });
        });
        let selected: Vec<String> = st.selected.iter().filter(|p| st.db.entries.iter().any(|e| &e.path == *p && e.error.is_empty())).cloned().collect();
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("Change project properties of the selected projects"));
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("batch_op").selected_text(st.op.title()).show_ui(ui, |ui| {
                    for op in [BatchOp::Set, BatchOp::Remove, BatchOp::Replace, BatchOp::Rename] {
                        ui.selectable_value(&mut st.op, op, op.title());
                    }
                });
                ui.label(tr("Property"));
                let keys: Vec<String> = projects::FIELDS.iter().map(|f| f.to_string()).chain(st.db.property_keys()).collect();
                egui::ComboBox::from_id_salt("batch_key").selected_text(st.key.clone()).show_ui(ui, |ui| {
                    if st.op == BatchOp::Replace {
                        ui.selectable_value(&mut st.key, "*".into(), tr("* (all)"));
                    }
                    for k in keys {
                        ui.selectable_value(&mut st.key, k.clone(), k);
                    }
                });
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.key, 140.0)).on_hover_text(tr("Field (name, description, company, creator, date, revision) or project property"));
                match st.op {
                    BatchOp::Set => {
                        ui.label(tr("Value"));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.value, 160.0));
                    }
                    BatchOp::Remove => {}
                    BatchOp::Replace => {
                        ui.label(tr("Find"));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.value, 110.0));
                        ui.label(tr("Replace with"));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.with, 110.0));
                    }
                    BatchOp::Rename => {
                        ui.label(tr("New name"));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.value, 140.0));
                    }
                }
                if ui.add_enabled(!selected.is_empty() && !st.key.trim().is_empty(), egui::Button::new(tr_fmt!("Apply to {} projects", selected.len()))).clicked() {
                    action = Some(Action::Batch(selected.clone()));
                }
            });
            if !st.log.is_empty() {
                egui::ScrollArea::vertical().id_salt("batch_log").max_height(120.0).show(ui, |ui| {
                    for l in &st.log {
                        ui.label(l);
                    }
                });
            }
        });
        action
    }

    /// Copies the projects of `paths` with the scope chosen into `folder`; the log says
    /// where each went or why it was not copied.
    pub(super) fn copy_projects(&mut self, paths: &[String], folder: &str) {
        let scope = self.projects_ui.copy_scope;
        // The copy of an archive with a PDF gets a PDF again.
        let opts = ArchiveOptions { date: fs::today(), pdf: Some(openecraft_pdf::pdf::document_with), ..Default::default() };
        let mut log = Vec::new();
        for path in paths {
            // The whole path: projects of the same name in different folders are told apart.
            match openecraft_core::project_copy::copy_into(std::path::Path::new(path), std::path::Path::new(folder), scope, None, &opts, &|p| self.plugins.reports_of(p)) {
                Ok(to) => log.push(tr_fmt!("{}: copied to {}", path, to.display())),
                Err(e) => log.push(format!("{path}: {e}")),
            }
        }
        self.projects_ui.log = log;
    }

    fn run_batch(&mut self, ctx: &egui::Context, paths: Vec<String>) {
        let st = &mut self.projects_ui;
        let key = st.key.trim().to_string();
        let mut b = Batch::default();
        match st.op {
            BatchOp::Set => {
                let value = batch_value(&self.session.prj, &key, &st.value);
                b.set.insert(key, value);
            }
            BatchOp::Remove => b.remove.push(key),
            BatchOp::Replace => b.replace.push((key, st.value.clone(), st.with.clone())),
            BatchOp::Rename => b.rename.push((key, st.value.trim().to_string())),
        }
        let mut log = Vec::new();
        let date = fs::today();
        for path in paths {
            let name = io::short_name(&path).to_string();
            // The open project is changed in the editor (one undo step), not in its file.
            if self.session.file_name.as_deref() == Some(path.as_str()) {
                match projects_step(&mut self.session, &self.plugins, Step::Batch(b.clone())) {
                    Ok(Done::Changes(c)) => log.push(tr_fmt!("{}: {} changes in the open project (not saved yet)", name, c)),
                    Ok(_) => {}
                    Err(e) => log.push(format!("{name}: {e}")),
                }
                continue;
            }
            match b.apply_on_disk(&path, &date, true, Some((openecraft_pdf::pdf::document_with, &|p: &openecraft_core::model::Project| self.plugins.reports_of(p)))) {
                Ok((c, Some(entry))) => {
                    log.push(tr_fmt!("{}: {} changes saved", name, c.len()));
                    self.projects_ui.db.upsert(entry);
                }
                Ok((_, None)) => log.push(tr_fmt!("{}: nothing to change", name)),
                Err(e) => log.push(format!("{name}: {e}")),
            }
        }
        let n = log.len();
        self.projects_ui.log = log;
        self.notify(ctx, tr_fmt!("Project properties changed in {} projects", n));
    }

    // ------------------------------------------------------------- subprojects

    fn subprojects_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let st = &mut self.projects_ui;
        let page_name = |id: &u64| self.session.prj.pages.iter().find(|p| p.id == *id).map(|p| p.name.clone()).unwrap_or_else(|| "?".into());
        let mut discard = None;
        let on = commands_on(&self.plugins);
        openecraft_ui::ui_kit::card(ui, |ui| {
            if let Some(p) = &self.session.prj.subprojects.parent {
                ui.label(tr_fmt!("This project is subproject {} of {} (taken out {}). Save it and insert it into the main project when the work is done.", p.name, p.project, p.exported));
                openecraft_ui::ui_kit::hairline(ui);
            }
            if self.session.prj.subprojects.children.is_empty() {
                ui.weak(tr("No subprojects were taken out of this project."));
            } else {
                egui::ScrollArea::horizontal().id_salt("subprojects_grid_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("subprojects_grid").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Name"), tr("Pages"), tr("State"), ""] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for c in &self.session.prj.subprojects.children {
                            ui.label(&c.name).on_hover_text(&c.description);
                            ui.label(c.pages.iter().map(page_name).collect::<Vec<_>>().join(", "));
                            if c.out {
                                ui.label(tr_fmt!("Out since {} (pages locked)", c.exported));
                                if ui.add_enabled(on, egui::Button::new(tr("Discard"))).on_hover_text(tr("Gives up a subproject: its pages are unlocked again")).on_disabled_hover_text(plugin_off()).clicked() {
                                    discard = Some(c.name.clone());
                                }
                            } else {
                                ui.label(tr_fmt!("Inserted {}", c.inserted));
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            if ui.button(tr("Insert edited subproject…")).on_hover_text(tr("Its pages replace the pages taken out")).clicked() {
                action = Some(Action::Insert);
            }
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("Take out a subproject"));
            egui::Grid::new("new_subproject").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Name"));
                ui.text_edit_singleline(&mut st.sub_name);
                ui.end_row();
                ui.label(tr("Description"));
                ui.text_edit_singleline(&mut st.sub_description);
                ui.end_row();
                ui.label(tr("Structure"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.sub_structure).hint_text(tr("=A1+CAB1")).desired_width(140.0));
                    if ui.button(tr("Choose pages")).on_hover_text(tr("Chooses the pages whose structure starts with this")).clicked() {
                        if let Ok(ids) = subproject::select_pages(&self.session.prj, &[], &st.sub_structure) {
                            st.sub_pages = ids.into_iter().collect();
                        }
                    }
                });
                ui.end_row();
            });
            egui::ScrollArea::vertical().id_salt("sub_pages").max_height(220.0).show(ui, |ui| {
                for pg in &self.session.prj.pages {
                    if pg.kind.enclosure().is_some() {
                        continue;
                    }
                    let mut on = st.sub_pages.contains(&pg.id);
                    let label = format!("{} {}", openecraft_core::structure::page_full_name(pg), pg.description);
                    if ui.add_enabled(!pg.locked || on, egui::Checkbox::new(&mut on, label)).changed() {
                        if on {
                            st.sub_pages.insert(pg.id);
                        } else {
                            st.sub_pages.remove(&pg.id);
                        }
                    }
                }
            });
            let n = st.sub_pages.len();
            if ui.add_enabled(n > 0 && !st.sub_name.trim().is_empty(), egui::Button::new(tr_fmt!("Take out {} pages…", n))).clicked() {
                action = Some(Action::Extract);
            }
        });
        if let Some(name) = discard {
            action = Some(Action::Step(Step::Discard(name)));
        }
        action
    }

    fn extract_subproject(&mut self, ctx: &egui::Context) {
        if !self.may_export(ctx) {
            return;
        }
        let st = &self.projects_ui;
        let pages: Vec<u64> = self.session.prj.pages.iter().filter(|p| st.sub_pages.contains(&p.id)).map(|p| p.id).collect();
        let date = fs::today();
        // The file first, from a copy; the project takes the pages out (the same step on it) once the file is saved.
        let mut edited = self.session.prj.clone();
        let sub = match subproject::extract(&mut edited, &st.sub_name, &st.sub_description, &pages, &date) {
            Ok(s) => s,
            Err(e) => return self.notify_error(ctx, e),
        };
        match sub.checked_json().and_then(|json| self.io.save_as(&projects::file_name(&st.sub_name, crate::io::PROJECT_EXT), (tr("OpenECraft project"), crate::io::PROJECT_EXT), &json)) {
            Ok(Some(path)) => {
                let step = Step::Extract { name: st.sub_name.clone(), description: st.sub_description.clone(), pages, date };
                if let Err(e) = projects_step(&mut self.session, &self.plugins, step) {
                    return self.notify_error(ctx, e);
                }
                self.projects_ui.sub_pages.clear();
                self.notify(ctx, tr_fmt!("Subproject saved as {}: its pages are locked until it is inserted", io::short_name(&path)));
            }
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, tr_fmt!("Saving failed: {}", e)),
        }
    }

    pub(super) fn insert_subproject(&mut self, ctx: &egui::Context, loaded: &io::Loaded) {
        let result = io::read_project(&loaded.name, &loaded.bytes).and_then(|(sub, _, _)| projects_step(&mut self.session, &self.plugins, Step::Insert(Box::new(sub), fs::today())));
        match result {
            Ok(Done::Inserted(r)) => {
                self.editor.selection.clear();
                let msg = tr_fmt!("Subproject {} inserted: {} pages replaced by {}", r.name, r.pages_removed, r.pages_inserted);
                self.notify(ctx, msg);
            }
            Ok(_) => {}
            Err(e) => self.notify_error(ctx, e),
        }
    }

    // ----------------------------------------------------------------- options

    /// Draws the model options; the descriptions and conditions as typed go to `typed`, applied after drawing.
    fn options_tab(&mut self, ui: &mut egui::Ui, typed: &mut Vec<OptionFields>) -> Option<Action> {
        let mut step = None;
        let page_id = self.session.prj.pages.get(self.session.page).map(|p| p.id).unwrap_or(0);
        let selection: Vec<u64> = self.editor.selection.iter().copied().collect();
        let on = commands_on(&self.plugins);
        let off = plugin_off();
        // Why a control is greyed out when the plugin is off; otherwise its own reason shows (or none).
        let why = |r: egui::Response| if on { r } else { r.on_disabled_hover_text(off) };
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.weak(tr("Content of an inactive option is hidden: it is not drawn, evaluated, reported or exported."));
            if let Some(o) = self.session.prj.model_options.option_of(page_id) {
                ui.label(tr_fmt!("The current page belongs to option {}.", o.name));
            }
            let prj = &self.session.prj;
            let config = &prj.configuration;
            egui::ScrollArea::horizontal().id_salt("model_options_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("model_options").striped(true).num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Active"), tr("Name"), tr("Description"), tr("Condition"), tr("Content"), ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (i, o) in prj.model_options.options.iter().enumerate() {
                        let pages = options::page_count(prj, o);
                        let mut fields = OptionFields { row: i, name: o.name.clone(), description: o.description.clone(), condition: o.condition.clone() };
                        let mut active = o.active;
                        let by_hand = o.condition.trim().is_empty();
                        let r = ui.add_enabled(by_hand && on, egui::Checkbox::new(&mut active, ""));
                        if r.on_disabled_hover_text(if on { tr("Follows its condition: use Apply conditions") } else { off }).changed() {
                            step = Some(Step::SetActive(o.name.clone(), active));
                        }
                        ui.label(&o.name);
                        why(ui.add_enabled(on, openecraft_ui::ui_kit::text_field(ui, &mut fields.description, 180.0)));
                        ui.horizontal(|ui| {
                            let r = why(ui.add_enabled(on, egui::TextEdit::singleline(&mut fields.condition).hint_text(tr("HEATER=yes")).desired_width(140.0)));
                            if !fields.condition.trim().is_empty() {
                                if let Err(e) = config.holds(&fields.condition) {
                                    r.on_hover_text(&e);
                                    ui.colored_label(crate::style::error(), "⚠").on_hover_text(e);
                                }
                            }
                        });
                        ui.label(tr_fmt!("{} objects, {} pages", o.members.len(), pages));
                        ui.horizontal(|ui| {
                            if why(ui.add_enabled(on && !selection.is_empty(), egui::Button::new(tr("Assign selection")))).clicked() {
                                step = Some(Step::Assign(o.name.clone(), selection.clone()));
                            }
                            if ui.add_enabled(on, egui::Button::new(tr("Assign page"))).on_hover_text(tr("Makes the current page content of the option")).on_disabled_hover_text(off).clicked() {
                                step = Some(Step::Assign(o.name.clone(), vec![page_id]));
                            }
                            if ui.add_enabled_ui(on, |ui| icons::button(ui, Icon::Delete, tr("Removes the option; its content stays in the project"))).inner.on_disabled_hover_text(off).clicked() {
                                step = Some(Step::Remove(o.name.clone()));
                            }
                        });
                        typed.push(fields);
                        ui.end_row();
                    }
                });
            });
            let st = &mut self.projects_ui;
            openecraft_ui::ui_kit::hairline(ui);
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.new_option).hint_text(tr("New option")).desired_width(160.0));
                if why(ui.add_enabled_ui(on && !st.new_option.trim().is_empty(), |ui| icons::text_button(ui, Icon::Plus, tr("Add"))).inner).clicked() {
                    step = Some(Step::Define(st.new_option.clone()));
                }
                if why(ui.add_enabled(on && !selection.is_empty(), egui::Button::new(tr("Take selection out of its option")))).clicked() {
                    step = Some(Step::Unassign(selection.clone()));
                }
                if ui.add_enabled(on, egui::Button::new(tr("Take page out of its option"))).on_disabled_hover_text(off).clicked() {
                    step = Some(Step::Unassign(vec![page_id]));
                }
                if ui.add_enabled(on, egui::Button::new(tr("Apply conditions"))).on_hover_text(tr("Switches the options with a condition by the configurator options")).on_disabled_hover_text(off).clicked() {
                    step = Some(Step::ApplyConditions);
                }
            });
        });
        // Hidden objects can no longer be selected.
        let prj = &self.session.prj;
        self.editor.selection.retain(|id| options::in_pages(prj, *id));
        step.map(Action::Step)
    }

    // ----------------------------------------------------------------- archive

    fn archive_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        let st = &mut self.projects_ui;
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.label(tr_fmt!("File format version {}. Files of older versions are converted when they are opened.", NEWEST_FORMAT));
            openecraft_ui::ui_kit::hairline(ui);
            ui.weak(tr("An archive (.oecz) is a ZIP file with the project, a manifest and the embedded documents and images as files of their own."));
            ui.weak(tr("A split project (.oecp) is a folder with one small file per page, device, part and embedded file, for version control such as git: File › Save as split project."));
            egui::Grid::new("archive_opts").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Comment"));
                ui.text_edit_singleline(&mut st.comment);
                ui.end_row();
            });
            ui.checkbox(&mut st.pdf, tr("Add a PDF of all pages"));
            ui.checkbox(&mut st.compact, tr("Leave out checkpoints, release projects and wiring marks"));
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Download, tr("Archive project…")).clicked() {
                    action = Some(Action::Archive);
                }
                if icons::text_button(ui, Icon::FolderOpen, tr("Open archive…")).clicked() {
                    action = Some(Action::OpenArchive);
                }
            });
        });
        action
    }

    // ------------------------------------------------------------ verification

    fn verification_tab(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.weak(tr("Checks the project data (ids, references, device data, options, subprojects) together with the engineering checks."));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Verify project")).clicked() {
                    self.projects_ui.result = Some(verify::verify_with(&self.session.prj, &openecraft_analysis::checked_analysis(&self.session.prj)));
                    self.projects_ui.repaired.clear();
                }
                let repairable = self.projects_ui.result.as_ref().map_or(0, |v| v.repairable());
                let on = commands_on(&self.plugins);
                let r = ui.add_enabled(on && repairable > 0, egui::Button::new(tr_fmt!("Repair {} findings", repairable)));
                if (if on { r } else { r.on_disabled_hover_text(plugin_off()) }).clicked() {
                    action = Some(Action::Step(Step::Repair));
                }
            });
            let st = &self.projects_ui;
            for r in &st.repaired {
                ui.label(format!("✔ {r}"));
            }
            let Some(v) = &st.result else { return };
            openecraft_ui::ui_kit::hairline(ui);
            ui.label(tr_fmt!(
                "{} errors, {} warnings, {} notes in the project data; engineering check: {} errors, {} warnings",
                v.count(Severity::Error),
                v.count(Severity::Warning),
                v.count(Severity::Info),
                v.check_errors,
                v.check_warnings
            ));
            for f in &v.findings {
                ui.horizontal_wrapped(|ui| {
                    ui.label(severity_icon(ui, f.severity));
                    let r = ui.add(egui::Label::new(&f.message).sense(egui::Sense::click()));
                    if f.repairable {
                        ui.weak(tr("(repairable)"));
                    }
                    if let Some((page, id)) = f.target {
                        if r.on_hover_text(tr("Click to show")).clicked() {
                            action = Some(Action::Goto(page, id));
                        }
                    }
                });
            }
            if v.findings.is_empty() {
                ui.label(tr("✔ The project data is consistent."));
            }
        });
        action
    }

    /// Writes an archive of the project beside the window (with the folder's files of a
    /// project folder); the file is saved once it is ready. The drawings on disk are read page
    /// by page and not kept loaded (plan 3.27, PR 9).
    fn start_archive(&mut self, ctx: &egui::Context, opts: ArchiveOptions) {
        // Those of the project too (its report definitions); asked for by the job, as an export does.
        let reports = self.plugins.report_list();
        let folder = self.session.file_name.as_deref().map(std::path::Path::new).filter(|p| openecraft_core::store::layout::is_manifest(p));
        let folder = folder.and_then(|p| openecraft_core::store::ProjectFolder::open(p).ok());
        // The files beside the project are read now: the window's saves go on while the job runs.
        let folder = match folder.map(|f| f.beside_project().map(|beside| (f, beside))).transpose() {
            Ok(folder) => folder,
            Err(e) => return self.notify(ctx, e),
        };
        let prj: Project = (*self.session.prj).clone();
        let name = self.suggested_name(archive::ARCHIVE_EXT);
        let (title, extension) = (tr("OpenECraft project archive").to_string(), archive::ARCHIVE_EXT.to_string());
        let label = tr_fmt!("Exporting {}", name);
        self.jobs.push(crate::jobs::Job::start(label, ctx, move || {
            let reports = reports.of(&prj);
            let out = match folder {
                Some((f, beside)) => f.archive_beside(&prj, &opts, reports, beside),
                None => archive::archive_with(&prj, &opts, reports),
            };
            openecraft_panes::app::files::Done::Export { name, title, extension, out: out.map(|bytes| (bytes, Vec::new())) }
        }));
    }
}

#[cfg(test)]
mod tests;
