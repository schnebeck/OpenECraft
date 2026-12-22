use super::*;
use crate::commands;
pub(crate) use openecraft_panes::app::start_page::*;

impl App {
    /// The welcome page: the logo, what to begin with, the recent projects beside the
    /// demo and the examples, the tutorial and what is new.
    pub(super) fn start_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("welcome").auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width().min(CONTENT_WIDTH);
            // Centred; a margin of a frame ends at 127 points.
            let left = (ui.available_width() - width) / 2.0;
            ui.horizontal_top(|ui| {
                ui.add_space(left);
                egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 16, bottom: 24 }).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(width - 32.0);
                        self.welcome_content(ui);
                    });
                });
            });
        });
    }

    fn welcome_content(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            ecad_logo(ui, env!("CARGO_PKG_VERSION"));
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.add_space(18.0);
                ui.label(RichText::new(tr("Welcome to OpenECraft")).size(30.0));
                ui.add_space(4.0);
                ui.label(tr("An open electrical CAE editor in the spirit of EPLAN Electric P8."));
                if !self.closed {
                    ui.weak(tr_fmt!("Project: {}", self.session.prj.info.name));
                }
                ui.add_space(12.0);
                ui.checkbox(&mut self.shell.welcome, tr("Show the welcome page at start"));
            });
        });
        ui.add_space(20.0);
        welcome_heading(ui, tr("Start"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
            for c in [Cmd::NewProject, Cmd::Open, Cmd::NewFromTemplateFile, Cmd::ProjectWizard, Cmd::OpenDemo] {
                let d = commands::def(c);
                let r = action_card(ui, d.icon, tr(d.title));
                let r = if d.tip.is_empty() { r } else { r.on_hover_text(tr(d.tip)) };
                if r.clicked() {
                    self.run(&ui.ctx().clone(), c);
                }
            }
        });
        ui.add_space(20.0);
        if ui.available_width() >= TWO_COLUMNS {
            // Columns are justified: their texts would be spread to the full width.
            let layout = egui::Layout::top_down(egui::Align::Min);
            ui.columns(2, |cols| {
                cols[0].with_layout(layout, |ui| self.welcome_recent(ui));
                cols[1].with_layout(layout, |ui| self.demo_and_examples(ui));
            });
        } else {
            self.welcome_recent(ui);
            ui.add_space(16.0);
            self.demo_and_examples(ui);
        }
        ui.add_space(20.0);
        welcome_heading(ui, tr("Getting started"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            // All chapters of docs/tutorial.md, numbered like there.
            for (n, icon, title) in [
                (1, Icon::FileNew, tr("A new project")),
                (2, Icon::PageProperties, tr("Pages and structure")),
                (3, Icon::InsertCenter, tr("Placing symbols")),
                (4, Icon::Wire, tr("Wires and potentials")),
                (5, Icon::Parts, tr("Parts")),
                (6, Icon::Terminal, tr("Terminals and plugs")),
                (7, Icon::Plc, tr("PLC")),
                (8, Icon::Check, tr("The project check")),
                (9, Icon::Report, tr("Reports")),
                (10, Icon::Enclosure, tr("Panel layout")),
                (11, Icon::Upload, tr("Printing and export")),
                (12, Icon::Compare, tr("Changes and review")),
                (13, Icon::Plugin, tr("Automation")),
            ] {
                if icons::text_button(ui, icon, &format!("{n}. {title}")).clicked() {
                    self.help_chapter(n);
                }
            }
        });
        ui.add_space(20.0);
        welcome_heading(ui, tr("What is new"));
        for line in [
            tr("The ribbon with the File tab replaces the menus; Ctrl+Shift+P finds any command."),
            tr("Every tool is a pane: drag its tab beside the page, into the navigators or out as a window."),
            tr("Workspaces for the schematic, the panel layout, the wiring and mounting assistants, the review and the pre-planning."),
            tr("The Insert center finds symbols, macros, devices and unplaced functions; favorites and recently used ones come first."),
        ] {
            ui.label(format!("•  {line}"));
        }
    }

    /// The last projects opened, the full list in File › Open.
    fn welcome_recent(&mut self, ui: &mut egui::Ui) {
        welcome_heading(ui, tr("Recent projects"));
        if self.recent.is_empty() {
            ui.weak(tr("Projects you open or save appear here."));
            return;
        }
        let mut open = None;
        for r in crate::recent::shown(&self.recent).take(RECENT_SHOWN) {
            ui.horizontal(|ui| {
                icons::show(ui, if r.pinned { Icon::StarFilled } else { Icon::File }, 16.0);
                if ui.link(io::short_name(&r.path)).on_hover_text(&r.path).clicked() {
                    open = Some(r.path.clone());
                }
                ui.weak(r.mode());
                ui.weak(&r.date);
            });
        }
        if let Some(p) = open {
            self.request_replace(&ui.ctx().clone(), Replace::Path(p));
        }
        ui.add_space(4.0);
        if ui.link(tr("All recent projects (File › Open project)")).clicked() {
            self.backstage = Some(crate::ribbon::Page::Open);
        }
    }

    /// The projects of the project server, apart from the local files: a click opens
    /// one there (asking before unsaved changes are dropped).
    pub(super) fn server_projects(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr_fmt!("Projects on the project server {}", self.remote.url)).strong());
        let has_user = self.remote.named();
        ui.horizontal(|ui| {
            if ui.add_enabled_ui(!self.remote.busy(), |ui| icons::text_button(ui, Icon::Rotate, tr("List projects"))).inner.clicked() {
                self.remote.list();
            }
            let d = commands::def(Cmd::ProjectServer);
            if icons::text_button(ui, d.icon, tr(d.title)).on_hover_text(tr("Server address and sign-in")).clicked() {
                self.run(&ui.ctx().clone(), Cmd::ProjectServer);
            }
            if self.remote.busy() {
                ui.spinner();
            }
            ui.weak(&self.remote.status);
        });
        if !has_user {
            ui.colored_label(crate::style::lock(), tr("Enter a user name: other users see it on your locks."));
        }
        let mut open = None;
        let view = &mut self.remote.folder_view;
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut view.filter, 200.0).hint_text(tr("Search all folders…")));
        let folders = self.remote.folders.clone().unwrap_or_default();
        let searching = !view.filter.trim().is_empty();
        for row in crate::remote::folders::rows(&folders, &self.remote.projects, &view.open, &view.filter) {
            match row {
                crate::remote::folders::Row::Folder { path, depth, open: shown, projects } => {
                    ui.horizontal(|ui| {
                        ui.add_space(depth as f32 * 16.0);
                        let icon = if shown { Icon::ChevronDown } else { Icon::ChevronRight };
                        let name = openecraft_core::collab::folders::folder_name(&path);
                        if icons::text_button(ui, icon, name).on_hover_text(tr_fmt!("{} projects", projects)).clicked() && !searching {
                            if shown {
                                view.open.remove(&path);
                            } else {
                                view.open.insert(path.clone());
                            }
                        }
                    });
                }
                crate::remote::folders::Row::Project { index, depth } => {
                    let p = &self.remote.projects[index];
                    ui.horizontal(|ui| {
                        ui.add_space(depth as f32 * 16.0);
                        icons::show(ui, Icon::Server, 16.0);
                        let r = ui.add_enabled(has_user, egui::Link::new(&p.name));
                        if r.on_hover_text(tr_fmt!("{} pages, users: {}", p.pages, p.users.join(", "))).clicked() {
                            open = Some(p.name.clone());
                        }
                        ui.weak(&p.title);
                    });
                }
            }
        }
        if let Some(name) = open {
            self.request_replace(&ui.ctx().clone(), Replace::Shared(name));
        }
    }

    /// The demo project above the example projects, beside the recent projects: a line
    /// each, what it shows on hover.
    fn demo_and_examples(&mut self, ui: &mut egui::Ui) {
        welcome_heading(ui, tr("Demo and example projects"));
        let demo = commands::def(Cmd::OpenDemo);
        ui.horizontal(|ui| {
            icons::show(ui, demo.icon, 16.0);
            if ui.link(tr(demo.title)).on_hover_text(tr("A conveyor: direct-on-line motor starter with control circuit and PLC inputs and outputs.")).clicked() {
                self.run(&ui.ctx().clone(), Cmd::OpenDemo);
            }
        });
        self.example_rows(ui);
    }

    /// The example projects, simplest first: a click opens one (asking before unsaved
    /// changes are dropped).
    pub(super) fn example_list(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Example projects")).strong());
        ui.weak(tr("Each example builds on the one before and shows more of the features."));
        self.example_rows(ui);
    }

    fn example_rows(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        for e in &sample::EXAMPLES {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Book, 16.0);
                if ui.link(tr(e.title)).on_hover_text(tr(e.description)).clicked() {
                    chosen = Some(e.key);
                }
            });
        }
        if let Some(key) = chosen {
            self.pending_example = Some(key);
            self.backstage = None;
            self.run(&ui.ctx().clone(), Cmd::OpenExample);
        }
    }
}

/// How many recent projects the welcome page lists.
const RECENT_SHOWN: usize = 6;

/// A heading of the welcome page.
fn welcome_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(18.0));
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests;
