use super::*;
use crate::workspaces::{self, Layout};
use openecraft_client::workspaces as file;

/// The window View › Workspaces › Manage workspaces: the built-in workspace a saved one
/// is overwritten from.
pub(super) struct ManageLayouts {
    template: Workspace,
    /// The saved workspace whose overwrite from the template waits for the confirmation.
    confirm: Option<String>,
}

impl App {
    pub(super) fn current_layout(&mut self, name: &str) -> Layout {
        let left_tab = crate::dock::active_tab(&self.dock).unwrap_or(LeftTab::Pages).key().to_string();
        let ribbon = if self.ribbon.custom == crate::ribbon::Custom::default() { String::new() } else { self.ribbon.custom.to_json() };
        // A mark on the main window is kept without windows of panes too.
        let pane_windows = if self.shell.windows.is_empty() && self.shell.windows.main.is_none() { String::new() } else { self.shell.windows.to_json() };
        Layout { name: name.into(), description: String::new(), workspace: self.workspace.key().to_string(), left_tab, windows: Vec::new(), dock: crate::dock::to_json(&self.dock), pane_windows, ribbon, main_window: None, project_windows: self.shell.windows.project_places(), hidden: self.shell.hidden.clone() }
    }

    /// The arrangement of the panes and the places of the windows of a layout, nothing
    /// else (what a monitor setup brings back).
    pub(super) fn apply_windows(&mut self, layout: &Layout) {
        if let Some(tree) = crate::dock::from_json(&layout.dock) {
            self.dock = tree;
            let mut projects = self.shell.windows.take_projects();
            crate::pane_windows::PaneWindows::place_projects(&mut projects, &layout.project_windows);
            self.shell.windows = crate::pane_windows::PaneWindows::from_json(&layout.pane_windows, &self.dock);
            self.shell.windows.adopt(projects);
            // The windows got new ids: the focus orders them again.
            self.projects.forget_raised();
            self.shell.hidden = layout.hidden.clone();
            self.shell.hidden.tidy(&self.dock);
            self.peek.close();
            self.window_placed.clear();
        }
    }

    pub(super) fn apply_layout(&mut self, layout: &Layout) {
        if let Some(w) = Workspace::from_key(&layout.workspace) {
            self.set_workspace(w);
        }
        // Made from a template: the default arrangement of its workspace.
        if layout.is_template() {
            self.reset_layout();
        }
        self.apply_windows(layout);
        if let Some(t) = LeftTab::from_key(&layout.left_tab) {
            self.show_tab(t);
        }
        // Workspaces of the earlier editor list the windows that were open.
        for t in workspaces::window_panes(layout) {
            self.show_pane(Pane::Tool(t));
        }
        if let Ok(c) = crate::ribbon::Custom::from_json(&layout.ribbon) {
            self.ribbon.custom = c;
        }
    }

    /// Switches to a built-in workspace in its default arrangement, whatever was
    /// changed in it before.
    pub(super) fn restore_workspace(&mut self, w: Workspace) {
        self.set_workspace(w);
        self.reset_layout();
    }

    /// The standard and the saved workspaces (View › Workspaces).
    pub(super) fn workspaces_menu(&mut self, ui: &mut egui::Ui) {
        let mut standard = None;
        let mut apply = None;
        let mut confirm = None;
        ui.weak(tr("Standard workspaces"));
        for w in Workspace::ALL {
            let r = ui.add(egui::Button::selectable(w == self.workspace, tr(w.title())));
            if r.on_hover_text(tr("Switches to this workspace with its panes at their default places")).clicked() {
                standard = Some(w);
            }
        }
        ui.separator();
        ui.weak(tr("Saved workspaces"));
        for l in &self.layouts {
            ui.horizontal(|ui| {
                let ws = Workspace::from_key(&l.workspace).map(|w| tr(w.title())).unwrap_or("");
                let tip = if l.description.is_empty() { ws.to_string() } else { format!("{}\n{ws}", l.description) };
                if ui.button(&l.name).on_hover_text(tip).clicked() {
                    apply = Some(l.clone());
                }
                if icons::button(ui, Icon::Close, tr("Delete this workspace")).clicked() {
                    confirm = Some(l.name.clone());
                }
            });
        }
        if self.layouts.is_empty() {
            ui.weak(tr("No saved workspaces yet."));
        }
        ui.separator();
        if ui.button(tr("Save current…")).on_hover_text(tr("Saves the workspace, the arrangement of the panels and the open windows")).clicked() {
            self.layout_name = Some(String::new());
            self.layout_description.clear();
            ui.close();
        }
        for cmd in [Cmd::ManageWorkspaces, Cmd::ImportWorkspaces, Cmd::ExportWorkspaces] {
            self.cmd_button(ui, cmd);
        }
        if let Some(w) = standard {
            self.restore_workspace(w);
            ui.close();
        }
        if let Some(l) = apply {
            self.apply_layout(&l);
            ui.close();
        }
        if confirm.is_some() {
            // Asked in a dialog (`remove_layout_window`): the menu closes.
            self.confirm_remove_layout = confirm;
            ui.close();
        }
    }

    /// Asks before a saved workspace is deleted (there is no undo for it).
    pub(super) fn remove_layout_window(&mut self, ctx: &egui::Context) {
        let Some(name) = self.confirm_remove_layout.clone() else { return };
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("confirm_remove_layout")).show(ctx, |ui| {
            ui.label(tr_fmt!("Delete the workspace {}?", name));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Delete")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    answer = Some(false);
                }
            });
        });
        if let Some(delete) = answer {
            if delete {
                workspaces::remove(&mut self.layouts, &name);
            }
            self.confirm_remove_layout = None;
        }
    }

    /// The small window that asks for the name of the workspace to save.
    pub(super) fn save_layout_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.layout_name.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Save workspace"), "save_workspace", None);
        let mut open = !esc;
        let mut save = false;
        let mut cancel = false;
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("name")).desired_width(180.0));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if name.is_empty() && !r.has_focus() {
                    r.request_focus();
                }
                save = (ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save"))).clicked() || enter) && !name.trim().is_empty();
                cancel = ui.button(tr("Cancel")).clicked();
            });
            ui.add(egui::TextEdit::singleline(&mut self.layout_description).hint_text(tr("description")).desired_width(f32::INFINITY));
        });
        if save {
            let mut layout = self.current_layout(&name);
            layout.description = std::mem::take(&mut self.layout_description).trim().to_string();
            // Saved again under its name without a new description: it keeps its own.
            if layout.description.is_empty() {
                if let Some(l) = self.layouts.iter().find(|l| l.name == name.trim()) {
                    layout.description = l.description.clone();
                }
            }
            workspaces::save(&mut self.layouts, layout);
        } else if open && !cancel {
            self.layout_name = Some(name);
        } else {
            self.layout_description.clear();
        }
    }

    /// View › Workspaces › Export workspaces (all) and Manage workspaces (one): the saved
    /// workspaces as a file.
    pub(super) fn export_layouts(&mut self, ctx: &egui::Context, names: &[String]) {
        if self.layouts.is_empty() {
            self.notify(ctx, tr("No saved workspaces yet."));
            return;
        }
        match file::pick(&self.layouts, names) {
            Ok(list) => {
                let name = match names {
                    [one] => openecraft_core::projects::file_name(one, "json"),
                    _ => "workspaces.json".into(),
                };
                self.save_bytes(ctx, name, (tr("Workspaces (JSON)"), "json"), file::to_file(&list).as_bytes());
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// A workspace file was opened: its workspaces are added, a name in use gets a number.
    pub(super) fn import_layouts(&mut self, ctx: &egui::Context, text: &str) {
        match file::from_file::<Layout>(text).and_then(|list| file::import(&mut self.layouts, list, file::Conflict::Rename)) {
            Ok(names) => self.notify_ok(ctx, tr_fmt!("Workspaces imported: {}", names.join(", "))),
            Err(e) => self.notify_error(ctx, tr_fmt!("Import failed: {}", e)),
        }
    }

    /// Opens the workspace the command line left for this start (`workspace_open`).
    pub fn open_workspace_of_command_line(mut self, ctx: &egui::Context) -> Self {
        let Some(bytes) = openecraft_ui::io::read_setting(file::OPEN_FILE).filter(|b| !b.is_empty()) else { return self };
        if let Err(e) = openecraft_ui::io::write_setting(file::OPEN_FILE, b"") {
            self.notify_error(ctx, e);
        }
        if let Err(e) = self.open_layout_file(&String::from_utf8_lossy(&bytes)) {
            self.notify_error(ctx, tr_fmt!("The workspace of the command line could not be opened: {}", e));
        }
        self
    }

    /// Opens the first workspace of a workspace file: a saved one that is the same (also
    /// under the numbered name it was given before), else a new saved one (a name in use
    /// gets a number).
    fn open_layout_file(&mut self, text: &str) -> Result<String, String> {
        let list: Vec<Layout> = file::from_file(text)?;
        let first = list.into_iter().next().ok_or_else(|| tr("The workspace file holds no workspace").to_string())?;
        // Handed over before: the same under its name or under the free name it got then
        // (`Name (2)`), so that handing it over again adds no further copy.
        let base = first.name.trim().to_string();
        let taken_as = |n: &str| n == base || n.strip_prefix(base.as_str()).and_then(|r| r.strip_prefix(" (")?.strip_suffix(')')).is_some_and(|k| k.parse::<u32>().is_ok());
        let name = match self.layouts.iter().find(|l| taken_as(&l.name) && **l == Layout { name: l.name.clone(), ..first.clone() }) {
            Some(l) => l.name.clone(),
            None => file::import(&mut self.layouts, vec![first], file::Conflict::Rename)?.remove(0),
        };
        if let Some(l) = self.layouts.iter().find(|l| l.name == name).cloned() {
            self.apply_layout(&l);
        }
        Ok(name)
    }

    /// View › Workspaces › Manage workspaces: describe, copy, export, overwrite from a
    /// built-in workspace and delete the saved workspaces.
    pub(super) fn manage_layouts_window(&mut self, ctx: &egui::Context) {
        let Some(mut manage) = self.manage_layouts.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Manage workspaces"), "manage_workspaces", None);
        let mut open = !esc;
        let (mut copy, mut export, mut overwrite, mut remove, mut import, mut export_all) = (None, None, None, None, false, false);
        window.open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Template"));
                egui::ComboBox::from_id_salt("workspace_template").selected_text(tr(manage.template.title())).show_ui(ui, |ui| {
                    for w in Workspace::ALL {
                        ui.selectable_value(&mut manage.template, w, tr(w.title()));
                    }
                });
            });
            ui.separator();
            if self.layouts.is_empty() {
                ui.weak(tr("No saved workspaces yet."));
            }
            egui::Grid::new("manage_workspaces_grid").num_columns(6).striped(true).show(ui, |ui| {
                for l in &mut self.layouts {
                    ui.label(&l.name);
                    ui.add(egui::TextEdit::singleline(&mut l.description).hint_text(tr("description")).desired_width(220.0));
                    if icons::button(ui, Icon::Copy, tr("Copy this workspace")).clicked() {
                        copy = Some(l.name.clone());
                    }
                    if icons::button(ui, Icon::Upload, tr("Export this workspace")).clicked() {
                        export = Some(l.name.clone());
                    }
                    if icons::button(ui, Icon::Template, tr("Overwrite from the template: the panes of the built-in workspace at their default places")).clicked() {
                        overwrite = Some(l.name.clone());
                    }
                    if icons::button(ui, Icon::Close, tr("Delete this workspace")).clicked() {
                        remove = Some(l.name.clone());
                    }
                    ui.end_row();
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                import = icons::text_button(ui, Icon::Download, tr("Import…")).clicked();
                export_all = icons::text_button(ui, Icon::Upload, tr("Export…")).clicked();
            });
        });
        if let Some(name) = copy {
            let to = file::free_name(&self.layouts, &name);
            if let Err(e) = file::copy(&mut self.layouts, &name, &to) {
                self.notify_error(ctx, e);
            }
        }
        if let Some(name) = export {
            self.export_layouts(ctx, &[name]);
        }
        if overwrite.is_some() {
            manage.confirm = overwrite;
        }
        if let Some(name) = manage.confirm.clone() {
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("confirm_overwrite_layout")).show(ctx, |ui| {
                ui.label(tr_fmt!("Overwrite the workspace {} with the panes of the built-in workspace {}?", name, tr(manage.template.title())));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("Overwrite")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        answer = Some(false);
                    }
                });
            });
            if let Some(yes) = answer {
                manage.confirm = None;
                if yes {
                    if let Err(e) = file::overwrite(&mut self.layouts, &name, manage.template.key()) {
                        self.notify_error(ctx, e);
                    }
                }
            }
        }
        if remove.is_some() {
            self.confirm_remove_layout = remove;
        }
        if import {
            self.io.open(ctx, Purpose::Workspaces);
        }
        if export_all {
            self.export_layouts(ctx, &[]);
        }
        if open {
            self.manage_layouts = Some(manage);
        }
    }

    pub(super) fn manage_layouts(&mut self) {
        self.manage_layouts = Some(ManageLayouts { template: self.workspace, confirm: None });
    }
}

#[cfg(test)]
mod tests;
