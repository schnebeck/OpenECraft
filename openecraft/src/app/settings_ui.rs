use super::*;
use crate::commands;
use crate::gestures::{self, Binding, Clash, MouseAction, Role, View};
use openecraft_ui::nav::Mod;
use crate::ribbon::{self, CustomGroup, TABS};
use crate::shortcuts;
use openecraft_ui::ui_kit;
pub(crate) use openecraft_panes::app::settings_ui::*;
use openecraft_panes::app::settings_ui::Section;

impl App {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings.open {
            self.recording = None;
            self.settings.recording = None;
            self.flush_general(ctx, None);
            return;
        }
        self.flush_general(ctx, Some(self.settings.node));
        // One size at first for every node: the close button stays where it is.
        let screen = ctx.content_rect();
        let size = egui::vec2(920.0f32.min(screen.width() - 40.0), 580.0f32.min(screen.height() - 120.0));
        let (window, esc) = self.dialogs.window(ctx, tr("Settings"), "settings", None);
        let mut open = !esc;
        self.settings.node = self.settings.node.shown(!self.closed);
        let frame = ui_kit::floating_frame(&ctx.global_style());
        window.frame(frame).open(&mut open).default_size(size).min_size(egui::vec2(640.0, 420.0).min(size)).resizable(true).show(ctx, |ui| {
            let nodes: Vec<Node> = if self.closed { Node::USER.to_vec() } else { Node::PROJECT.iter().chain(Node::USER.iter()).copied().collect() };
            if let Some(back) = self.tab_step(super::commands_ui::Tabbed::Settings) {
                self.settings.node = openecraft_ui::tabs::cycle(&nodes, self.settings.node, back);
            }
            let surf = openecraft_shell::style::tones(ui.visuals());
            let side_frame = egui::Frame::new()
                .fill(surf.card)
                .stroke(egui::Stroke::new(1.0, surf.card_border))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 8));
            egui::Panel::left("settings_tree").frame(side_frame).resizable(true).default_size(210.0).min_size(170.0).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("settings_nav").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let nav_btn = |ui: &mut egui::Ui, selected: bool, enabled: bool, title: &str| {
                        let text = if selected {
                            RichText::new(title).strong().color(surf.tab_active_fg)
                        } else {
                            RichText::new(title)
                        };
                        let btn = egui::Button::selectable(selected, text)
                            .fill(if selected { surf.tab_active_bg } else { egui::Color32::TRANSPARENT })
                            .corner_radius(egui::CornerRadius::same(5))
                            .min_size(egui::vec2(ui.available_width(), crate::style::side_tab(ui.spacing())));
                        ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| ui.add_enabled(enabled, btn)).inner
                    };
                    ui.label(RichText::new(tr("Project")).small().strong().weak());
                    ui.add_space(2.0);
                    for n in Node::PROJECT {
                        let r = nav_btn(ui, self.settings.node == n, !self.closed, n.title());
                        if r.on_disabled_hover_text(tr("Open or create a project first")).clicked() {
                            self.settings.node = n;
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new(tr("User")).small().strong().weak());
                    ui.add_space(2.0);
                    for n in Node::USER {
                        if nav_btn(ui, self.settings.node == n, true, n.title()).clicked() {
                            self.settings.node = n;
                        }
                    }
                });
            });
            let body_frame = egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 4, top: 2, bottom: 2 });
            egui::CentralPanel::default().frame(body_frame).show(ui, |ui| {
                ui.heading(self.settings.node.title());
                ui_kit::hairline(ui);
                ui.add_space(4.0);
                egui::ScrollArea::vertical().id_salt("settings_body").auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    match self.settings.node {
                        Node::WireNumbering => self.wire_numbering_body(ui),
                        Node::DeviceTags => self.device_tags_body(ui),
                        Node::CrossReferences => self.xref_body(ui),
                        Node::Wires => self.wires_body(ui),
                        Node::Checks => self.check_settings_body(ui),
                        Node::Marking => self.marking_body(ui),
                        Node::Scheme => self.scheme_settings(ui),
                        Node::ProjectTools => self.project_tool_links(ui),
                        Node::Appearance => self.appearance_settings(ui),
                        Node::Startup => self.startup_settings(ui),
                        Node::Shortcuts => self.input_settings(ui),
                        Node::Ribbon => self.ribbon_settings(ui),
                        Node::Servers => self.server_links(ui),
                        Node::Assistant => self.assistant_settings(ui),
                        Node::Updates => self.update_settings(ui),
                        Node::General => self.general_settings(ui),
                        Node::Environment => self.environment_settings(ui),
                        Node::Paths => self.paths_settings(ui),
                        Node::Import => self.import_settings(ui),
                        Node::PartsFolders => self.parts_folders_settings(ui),
                    }
                });
            });
        });
        self.settings.open = open;
    }

    fn scheme_settings(&mut self, ui: &mut egui::Ui) {
        ui_kit::card(ui, |ui| {
            ui.label(tr(commands::def(Cmd::ExportSettings).tip));
            ui.horizontal_wrapped(|ui| {
                for c in [Cmd::ExportSettings, Cmd::ImportSettings] {
                    let d = commands::def(c);
                    if icons::text_button(ui, d.icon, tr(d.title)).clicked() {
                        self.run(&ui.ctx().clone(), c);
                    }
                }
            });
        });
    }

    /// The tools that hold further project settings, as links.
    fn project_tool_links(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::properties::AcceptProperties;
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("Property definitions of inserted macros"));
            let mut accept = self.session.prj.accept_properties_from_macros;
            let on = accept_properties_on(&self.plugins);
            ui.add_enabled_ui(on, |ui| {
                for a in AcceptProperties::ALL {
                    let title = match a {
                        AcceptProperties::Ask => tr("Ask"),
                        AcceptProperties::Always => tr("Take over"),
                        AcceptProperties::Never => tr("Do not take over"),
                    };
                    ui.radio_value(&mut accept, a, title);
                }
            });
            if !on {
                ui.weak(management_off());
            }
            if accept != self.session.prj.accept_properties_from_macros {
                if let Err(e) = set_accept_properties(&mut self.session, &self.plugins, accept) {
                    self.notify_error(&ui.ctx().clone(), e);
                }
            }
        });
        ui_kit::card(ui, |ui| {
            ui.weak(tr("These settings are edited in their panes:"));
            let mut run_cmd = None;
            egui::Grid::new("project_tool_links_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                for c in [Cmd::Potentials, Cmd::Structure, Cmd::PropertyDatabase, Cmd::ProjectLanguages, Cmd::Forms, Cmd::Process, Cmd::Configurator, Cmd::ProjectProperties] {
                    let d = commands::def(c);
                    // The pane opens beside the dialog, which stays open.
                    if icons::text_button(ui, d.icon, tr(d.title)).clicked() {
                        run_cmd = Some(c);
                    }
                    if !d.tip.is_empty() {
                        ui.weak(tr(d.tip));
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            if let Some(c) = run_cmd {
                self.run(&ui.ctx().clone(), c);
            }
        });
    }

    fn server_links(&mut self, ui: &mut egui::Ui) {
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("Project server"));
            self.server_autosave_setting(ui);
            ui.weak(tr("The state of the save shows in the status bar and in the Project server pane: saved, not saved yet, saving, waiting for the server, failed or partly saved. The local recovery copy is kept besides; it is no save on the project server."));
        });
        ui_kit::card(ui, |ui| {
            ui.weak(tr("Addresses and sign-in of the servers are set in their panes:"));
            let mut run_cmd = None;
            egui::Grid::new("server_links_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                for c in [Cmd::DataPortal, Cmd::ProjectServer, Cmd::Vault, Cmd::ManagePlugins] {
                    let d = commands::def(c);
                    // The pane opens beside the dialog, which stays open.
                    if icons::text_button(ui, d.icon, tr(d.title)).clicked() {
                        run_cmd = Some(c);
                    }
                    if !d.tip.is_empty() {
                        ui.weak(tr(d.tip));
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
            if let Some(c) = run_cmd {
                self.run(&ui.ctx().clone(), c);
            }
        });
    }

    /// What opens when the editor starts: the start page, the last project, the project
    /// server or a chosen local file or server project.
    fn startup_settings(&mut self, ui: &mut egui::Ui) {
        use crate::startup::{Mode, ServerProject, Startup, Target, MODES};
        use openecraft_core::settings;
        let local = FileIo::can_save_in_place();
        // The user's value, the user's choice here, then the workstation and the company
        // (roadmap F01.1, `startup::Reopen`).
        let reopen = crate::startup::Reopen::installed();
        let mode = crate::startup::effective(&self.shell.startup, self.shell.startup_chosen, &reopen).mode();
        // The level whose value decides is shown under the choice it makes: reopening, or the
        // start page in place of a stored *Reopen last project*.
        let deciding = reopen.deciding(&self.shell.startup, self.shell.startup_chosen);
        let switched_off = deciding.filter(|(on, _)| !on && self.shell.startup.mode() == Mode::ReopenLast).map(|(_, level)| level);
        let files = openecraft_ui::io::has_file_system();
        ui_kit::card(ui, |ui| {
            ui.checkbox(&mut self.shell.welcome, tr("Show the welcome page at start"));
        });
        ui_kit::card(ui, |ui| {
            ui.weak(tr("A project file opened from the file manager opens instead. Unsaved changes of the last session are never dropped without asking."));
            for (m, title, tip) in MODES {
                if ui.radio(mode == m, tr(title)).clicked() {
                    // A specific project starts as the open one.
                    let target = match (self.remote.project(), &self.session.file_name) {
                        (Some(p), _) => Target::Server(p),
                        (None, Some(f)) if local => Target::File(f.clone()),
                        _ => Target::Server(ServerProject { url: self.remote.url.clone(), name: String::new() }),
                    };
                    let (before, chosen) = (self.shell.startup.clone(), self.shell.startup_chosen);
                    self.shell.startup.set_mode(m, target);
                    // A choice made here wins over the workstation and the company from now on.
                    self.shell.startup_chosen = true;
                    // The user level is written only when whether the last project reopens changes.
                    if let Some(value) = reopen.user_value(&before, chosen, &self.shell.startup).filter(|_| files) {
                        if let Err(e) = crate::io::set_user_setting(settings::REOPEN_PROJECT, value) {
                            self.notify_error(ui.ctx(), e);
                        }
                    }
                }
                ui.indent(("startup_tip", title), |ui| {
                    ui.weak(tr(tip));
                    if m == Mode::ReopenLast && mode == m {
                        self.reopen_page_row(ui, deciding.map(|(_, level)| level), files);
                    } else if mode == m {
                        if let Some(level) = switched_off {
                            ui.weak(origin_text(level));
                        }
                    }
                });
            }
        });
        // The controls of a specific project only while that is what the start does.
        if crate::startup::effective(&self.shell.startup, self.shell.startup_chosen, &crate::startup::Reopen::installed()).mode() != Mode::Project {
            return;
        }
        let mut list = false;
        ui_kit::card(ui, |ui| {
            let Startup::Project(target) = &mut self.shell.startup else { return };
            ui.horizontal_wrapped(|ui| {
                let file = matches!(target, Target::File(_));
                if local && ui.radio(file, tr("Local file")).clicked() && !file {
                    *target = Target::File(self.session.file_name.clone().unwrap_or_default());
                }
                if ui.radio(!file, tr("Project on the project server")).clicked() && file {
                    *target = Target::Server(ServerProject { url: self.remote.url.clone(), name: String::new() });
                }
            });
            egui::Grid::new("startup_target").num_columns(2).min_col_width(100.0).spacing([14.0, 6.0]).show(ui, |ui| match target {
                Target::File(path) => {
                    ui.label(tr("File"));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, path, 320.0));
                        let r = ui.add_enabled(!self.recent.is_empty(), egui::Button::new(tr("Recent projects")));
                        egui::Popup::menu(&r).show(|ui| {
                            for r in crate::recent::shown(&self.recent) {
                                if ui.button(r.path.as_str()).clicked() {
                                    *path = r.path.clone();
                                }
                            }
                        });
                    });
                    ui.end_row();
                }
                Target::Server(p) => {
                    ui.label(tr("Server"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut p.url, 320.0));
                    ui.end_row();
                    ui.label(tr("Project"));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut p.name, 200.0).hint_text(tr("Name on the server")));
                        let r = ui.add_enabled(!self.remote.projects.is_empty(), egui::Button::new(tr("Projects on the server")));
                        egui::Popup::menu(&r).show(|ui| {
                            for s in &self.remote.projects {
                                if ui.button(s.name.as_str()).clicked() {
                                    p.name = s.name.clone();
                                }
                            }
                        });
                        list = icons::button(ui, Icon::Rotate, tr("List projects")).clicked();
                    });
                    ui.end_row();
                }
            });
        });
        if list {
            if let Startup::Project(Target::Server(p)) = &self.shell.startup {
                if self.remote.shared.is_none() {
                    if self.remote.url != p.url { self.reconnect = None; }
                    self.remote.select_server(&p.url);
                }
            }
            self.remote.list();
        }
    }

    /// Under *Reopen last project*: the level the choice comes from and whether the last
    /// page and the dialogs open at exit are shown too, kept as the user's settings
    /// (desktop: the browser has no levels).
    fn reopen_page_row(&mut self, ui: &mut egui::Ui, level: Option<openecraft_core::settings::SettingLevel>, files: bool) {
        use openecraft_core::settings;
        if let Some(level) = level {
            ui.weak(origin_text(level));
        }
        if !files {
            return;
        }
        let rows = [
            (settings::REOPEN_PAGE, tr("Show the page that was open last in the reopened project")),
            (settings::REOPEN_DIALOGS, tr("Open the dialogs again that were open at exit in the reopened project")),
        ];
        for (key, text) in rows {
            let (mut on, row_level) = match settings::outer(key) {
                Some((v, l)) => (v == "true", l),
                None => (false, settings::SettingLevel::Default),
            };
            ui.horizontal(|ui| {
                if ui.checkbox(&mut on, text).changed() {
                    if let Err(e) = crate::io::set_user_setting(key, if on { "true" } else { "false" }) {
                        self.notify_error(ui.ctx(), e);
                    }
                }
                ui.weak(origin_text(row_level));
            });
        }
    }

    fn appearance_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui_kit::card(ui, |ui| {
            egui::Grid::new("appearance_ui").num_columns(2).min_col_width(150.0).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(tr("Theme"));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| self.cmd_menu(ui, Cmd::Theme));
                    ui.checkbox(&mut self.shell.white_sheets, tr("Keep the sheets white in the dark theme"))
                        .on_hover_text(tr("The pages, forms and the panel layout are drawn on white paper with black lines; off: dark sheets with light lines"));
                });
                ui.end_row();
                ui.label(tr("UI scale"));
                ui.horizontal_wrapped(|ui| {
                    for s in SCALES {
                        ui.selectable_value(&mut self.shell.ui_scale, s, format!("{:.0} %", s * 100.0));
                    }
                });
                ui.end_row();
                ui.label(tr("Text contrast"));
                ui.horizontal(|ui| self.cmd_menu(ui, Cmd::TextContrast));
                ui.end_row();
                ui.label(tr("Density"));
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let now = self.shell.density();
                        for d in crate::style::Density::ALL {
                            if ui.selectable_label(now == d, tr(d.title())).clicked() && now != d {
                                self.shell.set_density(d);
                            }
                        }
                    });
                    ui.weak(tr("The room given to rows and buttons; touch is the tablet mode for a touch screen at the workbench"));
                });
                ui.end_row();
                ui.label(tr("Ribbon"));
                ui.checkbox(&mut self.shell.ribbon_minimized, tr("Minimize the ribbon"));
                ui.end_row();
                ui.label(tr("Title bar"));
                ui.vertical(|ui| {
                    ui.checkbox(&mut self.shell.frame_stats, tr("Show the frame time and the frames per second"));
                    ui.checkbox(&mut self.shell.discord_button, tr("Show the button of the Discord server"));
                    if self.title_bar_choice() && self.driver_frame {
                        ui.add_enabled(false, egui::Checkbox::new(&mut true, tr("Use the title bar of the system")))
                            .on_disabled_hover_text(tr("This graphics driver draws a window without the title bar of the system shifted against the mouse pointer: OpenECraft keeps it"));
                    } else if self.title_bar_choice() {
                        ui.checkbox(&mut self.shell.system_title_bar, tr("Use the title bar of the system"))
                            .on_hover_text(tr("Turn on when the window has a black edge and clicks land beside the mouse pointer: some graphics drivers draw a window without the title bar of the system shifted"));
                    }
                });
                ui.end_row();
                ui.label(tr("Schematic crosshair"));
                ui.checkbox(&mut self.shell.full_crosshair, tr("Extend guides to canvas edges"));
                ui.end_row();
                ui.label(tr("Data portal"));
                ui.checkbox(&mut self.shell.catalog_logos, tr("Show the logos of the catalogs"))
                    .on_hover_text(tr("The logos of the manufacturers' catalogs on the parts server, beside the details of a part"));
                ui.end_row();
            });
        });
        ui_kit::card(ui, |ui| {
            egui::Grid::new("appearance_3d").num_columns(2).min_col_width(150.0).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(tr("3D view"));
                ui.horizontal_wrapped(|ui| {
                    let r = ui.checkbox(&mut self.shell.gpu_3d, tr("Draw with the graphics card"));
                    r.on_hover_text(tr("Draws the 3D view of the panel layout with OpenGL 3 / WebGL 2, much faster for large rooms; off: drawn by the processor"));
                    if self.shell.gpu_3d && self.panel_ui.gpu_failed() {
                        ui.colored_label(crate::style::warning(), tr("not available, drawn by the processor"));
                    }
                });
                ui.end_row();
                ui.label(tr("Wall opacity"));
                let mut percent = self.shell.wall_opacity * 100.0;
                let r = ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).step_by(5.0).suffix(" %"));
                if r.on_hover_text(tr("Walls, ceilings and doors seen from the outside in the 3D view of the panel layout")).changed() {
                    self.shell.wall_opacity = percent / 100.0;
                }
                ui.end_row();
                ui.label(tr("Door opening angle"));
                let prefs = &mut self.panel_ui.prefs_3d;
                let r = ui.add(egui::Slider::new(&mut prefs.door_angle, crate::panel_ui::DOOR_ANGLES).step_by(5.0).suffix(" °"));
                r.on_hover_text(tr("How far the enclosure door opens in the 3D view of the panel layout"));
                ui.end_row();
                ui.label(tr("Orbit direction"));
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut prefs.invert_x, tr("Invert horizontally")).on_hover_text(tr("A drag to the side turns the 3D view the other way round"));
                    ui.checkbox(&mut prefs.invert_y, tr("Invert vertically")).on_hover_text(tr("A drag up or down tilts the 3D view the other way round"));
                });
                ui.end_row();
                ui.label(tr("View buttons"));
                ui.checkbox(&mut prefs.view_bar, tr("Show a row of buttons for the view settings at the top of the 3D view"))
                    .on_hover_text(tr("Wires, open cable ducts, walls in front and the other settings of Layout space › Show at a click"));
                ui.end_row();
            });
        });
        ui_kit::card(ui, |ui| {
            egui::Grid::new("appearance_lang").num_columns(2).min_col_width(150.0).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(tr("Language"));
                // All languages at once: a list that scrolls hid most of them.
                ui.horizontal_wrapped(|ui| {
                    for l in openecraft_i18n::Lang::ALL {
                        if ui.selectable_label(openecraft_i18n::lang() == l, l.native_name()).clicked() {
                            openecraft_i18n::set_lang(l);
                            openecraft_ui::fonts::follow_language(&ctx);
                        }
                    }
                });
                ui.end_row();
            });
        });
    }

    /// Keyboard shortcuts, modifier keys, mouse gestures, wheel and touch.
    fn input_settings(&mut self, ui: &mut egui::Ui) {
        let before = self.settings.section;
        let tabs: Vec<(Section, &str)> = Section::ALL.into_iter().map(|s| (s, s.title())).collect();
        ui_kit::segmented_tabs(ui, "settings_input_tabs", &tabs, &mut self.settings.section);
        if self.settings.section != before {
            self.recording = None;
            self.settings.recording = None;
        }
        match self.settings.section {
            Section::Keys => self.shortcut_settings(ui),
            Section::Modifiers => self.modifier_settings(ui),
            Section::Mouse => self.mouse_settings(ui),
            Section::WheelTouch => self.navigation_settings(ui),
        }
    }

    /// The modifier of every function done with one held: a choice of Shift, Ctrl, Alt
    /// or off, and the default.
    fn modifier_settings(&mut self, ui: &mut egui::Ui) {
        ui_kit::card(ui, |ui| {
            ui.weak(tr("Held while clicking, moving or scrolling. Ctrl is Cmd on macOS."));
            let conflicts = self.editor.gestures.conflicts();
            let error = crate::style::colors(self.dark).error;
            let name = |m: Option<Mod>| m.map_or_else(|| tr("Off").to_string(), |m| m.name().to_string());
            let g = &mut self.editor.gestures;
            egui::Grid::new("modifier_grid").num_columns(3).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                for r in Role::ALL {
                    ui.label(tr(r.title()));
                    let now = g.modifier(r);
                    let mut chosen = now;
                    let clash = conflicts.iter().any(|(_, ids)| ids.contains(&r.id()));
                    let shown = RichText::new(name(now)).monospace();
                    egui::ComboBox::from_id_salt(("modifier", r.id())).selected_text(if clash { shown.color(error) } else { shown }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut chosen, None, tr("Off"));
                        for m in Mod::ALL {
                            ui.selectable_value(&mut chosen, Some(m), m.name());
                        }
                    });
                    if chosen != now {
                        g.set_modifier(r, chosen);
                    }
                    if ui.add_enabled(!g.modifier_is_default(r), egui::Button::new(tr("Default")).small()).clicked() {
                        g.set_modifier(r, r.default());
                    }
                    ui.end_row();
                }
            });
            self.gesture_conflicts(ui, &conflicts, |c| matches!(c, Clash::Modifier(_)));
            ui_kit::hairline(ui);
            if ui.button(tr("Reset all to the defaults")).clicked() {
                self.editor.gestures.reset_modifiers();
            }
        });
    }

    /// The buttons of every mouse action, grouped by the views: record, add, clear,
    /// default.
    fn mouse_settings(&mut self, ui: &mut egui::Ui) {
        let conflicts = self.editor.gestures.conflicts();
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("Double-click on a device, a cable or a wire"));
            ui.radio_value(&mut self.shell.double_click_other, false, tr("Opens its properties (in the 3D view: turns the view to it)"));
            ui.radio_value(&mut self.shell.double_click_other, true, tr("Shows it in the other view: the panel layout or the schematic"));
        });
        ui.weak(tr("Record: do the gesture in the field that appears, holding a modifier if wanted (Esc cancels). Add keeps the gestures there are. Right click in the select tool opens the context menu."));
        for (title, view) in [(tr("Pages, panel layout and plans"), View::Flat), (tr("3D view"), View::Spatial)] {
            ui_kit::card(ui, |ui| {
                ui_kit::card_header(ui, title);
                for (idx, a) in MouseAction::ALL.into_iter().filter(|a| a.view() == view).enumerate() {
                    if idx > 0 {
                        ui_kit::hairline(ui);
                    }
                    self.mouse_row(ui, a, &conflicts);
                }
            });
        }
        if self.settings.refused {
            ui.colored_label(crate::style::warning(), tr("Not taken: the left button alone selects, draws and moves; hold a modifier or use another button."));
        }
        self.gesture_conflicts(ui, &conflicts, |c| matches!(c, Clash::Mouse(..)));
        if ui.button(tr("Reset all to the defaults")).clicked() {
            self.editor.gestures.reset_mouse();
            self.settings.recording = None;
        }
    }

    /// A mouse action: its title, then how it is done, its gestures and the buttons,
    /// wrapping in narrow dialogs and long languages; the recording field below.
    fn mouse_row(&mut self, ui: &mut egui::Ui, a: MouseAction, conflicts: &[(Clash, Vec<&'static str>)]) {
        let recording = self.settings.recording.filter(|(r, _)| *r == a);
        let g = &mut self.editor.gestures;
        let bindings = g.mouse(a);
        ui.label(tr(a.title()));
        let text = bindings.iter().map(Binding::text).collect::<Vec<_>>().join(" / ");
        let shown = if recording.is_some() {
            RichText::new(tr("Do the gesture…")).italics()
        } else if text.is_empty() {
            RichText::new("–").weak()
        } else {
            RichText::new(text).monospace()
        };
        let clash = conflicts.iter().any(|(_, ids)| ids.contains(&a.id()));
        let shown = if clash { shown.color(crate::style::colors(self.dark).error) } else { shown };
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr(a.kind().title()));
            ui.label(shown);
            ui.add_space(8.0);
            if ui.small_button(tr("Record")).clicked() {
                self.settings.recording = Some((a, false));
                self.settings.refused = false;
            }
            if ui.small_button(tr("Add")).on_hover_text(tr("Another gesture for the same function")).clicked() {
                self.settings.recording = Some((a, true));
                self.settings.refused = false;
            }
            if ui.add_enabled(!bindings.is_empty(), egui::Button::new(tr("Clear")).small()).on_hover_text(tr("No gesture")).clicked() {
                g.set_mouse(a, Vec::new());
            }
            if ui.add_enabled(!g.mouse_is_default(a), egui::Button::new(tr("Default")).small()).clicked() {
                g.set_mouse(a, a.defaults());
            }
        });
        if let Some((a, add)) = recording {
            self.gesture_pad(ui, a, add);
        }
    }

    /// The field a mouse gesture is recorded on.
    fn gesture_pad(&mut self, ui: &mut egui::Ui, a: MouseAction, add: bool) {
        let size = egui::vec2(ui.available_width().min(560.0), 80.0);
        let (resp, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let v = ui.visuals();
        painter.rect(resp.rect, 6.0, v.extreme_bg_color, v.selection.stroke, egui::StrokeKind::Inside);
        let text = tr_fmt!("{} – {} here (Esc cancels)", tr(a.title()), tr(a.kind().title()));
        painter.text(resp.rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), v.text_color());
        let (events, mods, esc) = ui.input(|i| (i.events.clone(), i.modifiers, i.key_pressed(Key::Escape)));
        if esc {
            self.settings.recording = None;
            return;
        }
        let Some(b) = gestures::recorded(a.kind(), &resp, &events, mods) else { return };
        self.settings.refused = !a.accepts(&b);
        if self.settings.refused {
            return;
        }
        if add {
            self.editor.gestures.add_mouse(a, b);
        } else {
            self.editor.gestures.set_mouse(a, vec![b]);
        }
        self.settings.recording = None;
    }

    /// The conflicts of the gestures `of` picks, as on the keyboard page.
    fn gesture_conflicts(&self, ui: &mut egui::Ui, conflicts: &[(Clash, Vec<&'static str>)], of: impl Fn(&Clash) -> bool) {
        for (clash, ids) in conflicts.iter().filter(|(c, _)| of(c)) {
            let names: Vec<&str> = ids.iter().map(|id| tr(gestures::title(id))).collect();
            ui.colored_label(crate::style::colors(self.dark).error, tr_fmt!("{} is used by: {}", clash.text(), names.join(", ")));
        }
    }

    /// What the wheel, a trackpad and a touch screen do in the 2D and 3D views.
    fn navigation_settings(&mut self, ui: &mut egui::Ui) {
        use openecraft_ui::nav::{Fingers, Scroll, WheelSourcePolicy};
        let nav = &mut self.shell.nav;
        let block = |ui: &mut egui::Ui, title: &str, body: &mut dyn FnMut(&mut egui::Ui)| {
            ui_kit::card(ui, |ui| {
                ui_kit::card_header(ui, title);
                body(ui);
            });
        };
        block(ui, tr("Scrolling"), &mut |ui| {
            for s in Scroll::ALL {
                ui.radio_value(&mut nav.scroll, s, tr(s.title()));
            }
            ui.weak(match nav.scroll {
                Scroll::Auto => tr("Automatic mode pans with identified trackpad input, zooms with mouse-wheel input, and uses the wheel-source policy below for unknown sources."),
                Scroll::Zoom => tr("Scrolling up and down zooms at the pointer, sideways (horizontal wheel, Shift + wheel) pans."),
                Scroll::Pan => tr("Scrolling pans in every direction; pinch or Ctrl + scroll to zoom."),
            });
        });
        block(ui, tr("Wheel source"), &mut |ui| {
            for policy in WheelSourcePolicy::ALL {
                ui.radio_value(&mut nav.wheel_source_policy, policy, tr(policy.title()));
            }
            ui.weak(tr("Assume Windows trackpad (default) pans unknown point-based or fractional-line scrolling; whole-line and page scrolling zoom. Strict treats every unknown source as a mouse wheel."));
        });
        block(ui, tr("Direction"), &mut |ui| {
            ui.checkbox(&mut nav.invert, tr("Invert the direction of panning by scrolling"));
        });
        block(ui, tr("Two fingers"), &mut |ui| {
            for f in Fingers::ALL {
                ui.radio_value(&mut nav.two_fingers, f, tr(f.title()));
            }
            ui.weak(tr("On a touch screen and a trackpad. Pan only: pinching does not zoom; zoom only: scrolling with two fingers on a trackpad zooms too, where the system tells trackpads apart. One finger works like the left mouse button."));
        });
        block(ui, tr("Three fingers"), &mut |ui| {
            ui.radio_value(&mut nav.three_fingers, None, tr("Like two fingers"));
            for f in Fingers::ALL {
                ui.radio_value(&mut nav.three_fingers, Some(f), tr(f.title()));
            }
            ui.weak(tr("On a touch screen; trackpads leave three-finger gestures to the system."));
        });
        ui.weak(tr("The modifiers that turn the wheel sideways or make it zoom are set under Modifier keys."));
        if ui.button(tr("Reset all to the defaults")).clicked() {
            self.shell.nav = Default::default();
        }
    }

    /// Every command and key of the page editor with its keys: record, clear, default.
    fn shortcut_settings(&mut self, ui: &mut egui::Ui) {
        ui_kit::card(ui, |ui| {
            ui.weak(tr("Record: press the new key with its modifiers (Esc cancels). Esc and copy / cut / paste stay fixed."));
            ui.add(egui::TextEdit::singleline(&mut self.settings.filter).hint_text(tr("Filter…")).desired_width(ui.available_width().min(320.0)));
            let conflicts = self.editor.shortcuts.conflicts();
            let f = self.settings.filter.to_lowercase();
            // Grouped like the ribbon; a filter opens every group with a match.
            for (gi, (group, ids)) in shortcuts::groups().into_iter().enumerate() {
                let ids: Vec<&str> = ids
                    .into_iter()
                    .filter(|id| f.is_empty() || tr(shortcuts::title(id)).to_lowercase().contains(&f) || self.editor.shortcuts.text(id).to_lowercase().contains(&f))
                    .collect();
                if ids.is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(RichText::new(tr(group)).strong()).id_salt(("shortcut_group", gi)).default_open(gi == 0).open((!f.is_empty()).then_some(true)).show(ui, |ui| {
                    egui::Grid::new(("shortcut_grid", gi)).num_columns(3).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                        for id in ids {
                            self.shortcut_row(ui, id, &conflicts);
                        }
                    });
                });
            }
            for (key, ids) in &conflicts {
                let names: Vec<&str> = ids.iter().map(|id| tr(shortcuts::title(id))).collect();
                ui.colored_label(crate::style::colors(self.dark).error, tr_fmt!("{} is used by: {}", key.text(), names.join(", ")));
            }
            ui_kit::hairline(ui);
            if ui.button(tr("Reset all to the defaults")).clicked() {
                self.editor.shortcuts.reset_all();
            }
        });
    }

    /// A binding of the shortcut editor: title, keys, Record / Clear / Default.
    fn shortcut_row(&mut self, ui: &mut egui::Ui, id: &'static str, conflicts: &[(shortcuts::Shortcut, Vec<&'static str>)]) {
        let text = self.editor.shortcuts.text(id);
        ui.label(tr(shortcuts::title(id)));
        let clash = conflicts.iter().any(|(_, v)| v.contains(&id));
        let shown = if self.recording == Some(id) {
            RichText::new(tr("Press a key…")).italics()
        } else if text.is_empty() {
            RichText::new("–").weak()
        } else {
            RichText::new(text.clone()).monospace()
        };
        ui.label(if clash { shown.color(crate::style::colors(self.dark).error) } else { shown });
        if shortcuts::fixed(id).is_some() {
            ui.weak(tr("(fixed)"));
            ui.end_row();
            return;
        }
        ui.horizontal(|ui| {
            if ui.small_button(tr("Record")).clicked() {
                self.recording = Some(id);
            }
            if ui.add_enabled(!text.is_empty(), egui::Button::new(tr("Clear")).small()).on_hover_text(tr("No shortcut")).clicked() {
                self.editor.shortcuts.set(id, Vec::new());
            }
            if ui.add_enabled(!self.editor.shortcuts.is_default(id), egui::Button::new(tr("Default")).small()).clicked() {
                self.editor.shortcuts.reset(id);
            }
        });
        ui.end_row();
    }

    /// Hide groups, own groups of commands, export and import of the customisation.
    #[allow(clippy::too_many_lines)]
    fn ribbon_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.weak(tr("Hide the groups you do not need and put the commands you use most into own groups."));
        ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Upload, tr("Export…")).clicked() {
                    let json = self.ribbon.custom.to_json();
                    self.save_bytes(&ctx, "ribbon.json".into(), (tr("Ribbon (JSON)"), "json"), json.as_bytes());
                }
                if icons::text_button(ui, Icon::Download, tr("Import…")).clicked() {
                    self.io.open(&ctx, Purpose::Ribbon);
                }
                if ui.button(tr("Reset the ribbon")).clicked() {
                    self.ribbon.custom = Default::default();
                }
            });
        });
        let tabs: Vec<&ribbon::Tab> = TABS.iter().filter(|t| !t.groups.is_empty()).collect();
        let tab_pairs: Vec<(usize, &str)> = tabs.iter().enumerate().map(|(i, t)| (i, tr(t.title))).collect();
        ui_kit::segmented_tabs(ui, "ribbon_settings_tabs", &tab_pairs, &mut self.settings.ribbon_tab);
        let tab = tabs[self.settings.ribbon_tab.min(tabs.len() - 1)];
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("Groups shown"));
            for g in tab.groups {
                let mut shown = !self.ribbon.custom.is_hidden(tab, g);
                if ui.checkbox(&mut shown, tr(g.title)).changed() {
                    self.ribbon.custom.set_hidden(tab, g, !shown);
                }
            }
        });
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("Own groups"));
            let mut remove = None;
            let mut add: Option<(usize, String)> = None;
            let mut drop: Option<(usize, usize)> = None;
            for (gi, g, cmds) in self.ribbon.custom.groups_of(tab) {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&g.title).strong());
                        if icons::button(ui, Icon::Delete, tr("Delete the group")).clicked() {
                            self.settings.confirm_group = Some(gi);
                        }
                    });
                    if self.settings.confirm_group == Some(gi) {
                        ui.horizontal(|ui| {
                            ui.colored_label(crate::style::warning(), tr_fmt!("Delete the group {}?", g.title));
                            if ui.button(tr("Delete")).clicked() {
                                remove = Some(gi);
                            }
                            if ui.button(tr("Cancel")).clicked() {
                                self.settings.confirm_group = None;
                            }
                        });
                    }
                    for (ci, c) in cmds.iter().enumerate() {
                        ui.horizontal(|ui| {
                            icons::show(ui, commands::def(*c).icon, 16.0);
                            ui.label(tr(commands::def(*c).title));
                            if icons::button(ui, Icon::Close, tr("Remove from the group")).clicked() {
                                drop = Some((gi, ci));
                            }
                        });
                    }
                    let r = icons::text_button(ui, Icon::Plus, tr("Add a command"));
                    egui::Popup::menu(&r).show(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.settings.add_filter).hint_text(tr("Filter…")));
                        let f = self.settings.add_filter.to_lowercase();
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for d in commands::ALL.iter().filter(|d| f.is_empty() || tr(d.title).to_lowercase().contains(&f)) {
                                if ui.button(tr(d.title)).clicked() {
                                    add = Some((gi, d.id.to_string()));
                                    ui.close();
                                }
                            }
                        });
                    });
                });
            }
            if let Some(gi) = remove {
                self.ribbon.custom.groups.remove(gi);
                self.settings.confirm_group = None;
            }
            if let Some((gi, id)) = add {
                if !self.ribbon.custom.groups[gi].commands.contains(&id) {
                    self.ribbon.custom.groups[gi].commands.push(id);
                }
            }
            if let Some((gi, ci)) = drop {
                // The visible commands skip unknown ids; remove by the shown index.
                let known: Vec<usize> = self.ribbon.custom.groups[gi].commands.iter().enumerate().filter(|(_, id)| commands::by_id(id).is_some()).map(|(i, _)| i).collect();
                if let Some(&i) = known.get(ci) {
                    self.ribbon.custom.groups[gi].commands.remove(i);
                }
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.settings.new_group).hint_text(tr("name")).desired_width(160.0));
                if ui.add_enabled(!self.settings.new_group.trim().is_empty(), egui::Button::new(tr("New group"))).clicked() {
                    self.ribbon.custom.groups.push(CustomGroup { tab: tab.key.to_string(), title: self.settings.new_group.trim().to_string(), commands: Vec::new() });
                    self.settings.new_group.clear();
                }
            });
        });
    }

    /// A ribbon customisation file was opened.
    pub(super) fn import_ribbon(&mut self, ctx: &egui::Context, text: &str) {
        match ribbon::Custom::from_json(text) {
            Ok(c) => {
                self.ribbon.custom = c;
                self.notify(ctx, tr("Ribbon imported"));
            }
            Err(e) => self.notify_error(ctx, tr_fmt!("Import failed: {}", e)),
        }
    }
}

impl App {
    /// The settings of the user for every project (roadmap F27B.9): the name written as
    /// creator and editor, the undo steps and the entries of the recent projects, kept in
    /// the user's settings file. The browser has none.
    fn general_settings(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::settings::{self, SettingLevel, IDENTITY, RECENT_PROJECTS, UNDO_STEPS};
        let can = openecraft_ui::io::has_file_system();
        ui.weak(tr("Kept in the settings file of the user. A project may set its own number of undo steps; the name and the recent projects are settings of this computer."));
        if !can {
            ui.weak(tr("The browser keeps no settings file: the name and the recent projects keep the program default; the number of undo steps comes from the project or the program default."));
        }
        ui.add_space(4.0);
        let name = |key: &str| tr(settings::def(key).map_or("", |d| d.name.as_str()));
        let outer_level = |key: &str| settings::outer(key).map_or(SettingLevel::Default, |(_, l)| l);
        let mut write: Vec<(&str, String)> = Vec::new();
        ui_kit::card(ui, |ui| {
            egui::Grid::new("general_settings").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(name(IDENTITY));
                let mut text = self.settings.identity.clone().unwrap_or_else(|| settings::identity().unwrap_or_default());
                let r = ui.add_enabled(can, openecraft_ui::ui_kit::text_field(ui, &mut text, 220.0).hint_text(self.remote.user.clone()));
                if r.changed() {
                    self.settings.identity = Some(text);
                }
                if r.lost_focus() {
                    if let Some(t) = self.settings.identity.take() {
                        write.push((IDENTITY, t.trim().to_string()));
                    }
                }
                let level = outer_level(IDENTITY);
                ui.weak(origin_text(level));
                if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                    self.settings.identity = None;
                    write.push((IDENTITY, String::new()));
                }
                ui.end_row();
                // The values of this computer: the open project may keep its own undo steps.
                for (key, value, range) in [(UNDO_STEPS, settings::outer_undo_steps(), 1..=10_000), (RECENT_PROJECTS, settings::recent_projects(), 0..=100)] {
                    ui.label(name(key));
                    // Typing, dragging, the arrow keys and the steps of a screen reader change
                    // the value shown alone; it is applied when the editing ends (the field
                    // loses the focus, the drag stops, the page is left, the dialog closes),
                    // so that no value passed on the way drops undo steps or recent projects.
                    // An arrow key steps by one (a whole number's default speed of 0.25 is
                    // rounded back to the value).
                    let mut n = self.settings.counting.filter(|(k, _)| *k == key).map_or(value, |(_, n)| n);
                    let r = ui.add_enabled(can, egui::DragValue::new(&mut n).range(range).speed(1.0).clamp_existing_to_range(false).update_while_editing(false));
                    if r.changed() {
                        self.settings.counting = Some((key, n));
                    }
                    if r.drag_stopped() || (!r.dragged() && !r.has_focus()) {
                        if let Some((k, n)) = self.settings.counting.take_if(|(k, _)| *k == key) {
                            write.push((k, n.to_string()));
                        }
                    }
                    let level = outer_level(key);
                    ui.weak(origin_text(level));
                    if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                        write.push((key, String::new()));
                    }
                    ui.end_row();
                }
            });
        });
        if settings::resolve(&self.session.prj, UNDO_STEPS).1 == SettingLevel::Project {
            ui.weak(tr_fmt!("The open project keeps its own number of undo steps: {}", settings::undo_steps(&self.session.prj)));
        }
        ui.add_space(4.0);
        ui.weak(tr("A name the project server knows (the signed-in user, or a user name typed for it) signs comments, markups, approvals and new revisions, and is the name checked against the approvers. Without one the name above is written; without that, the account name of this computer or the project's creator."));
        for (key, value) in write {
            self.write_user_setting(ui.ctx(), key, &value);
        }
    }

    /// The 2D and 3D environment of the user (roadmap F27B.9): the size of the grips, the
    /// key points of the object snap, the colours of the selection, the highlight and new
    /// objects, the axis triad of the 3D view; kept in the user's settings file and
    /// applied to every view at once. The browser has none.
    fn environment_settings(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::settings::{self, SettingLevel, COLORS, HANDLE_SIZE, HIDE_AXIS_TRIAD, KEY_POINT_RADIUS, KEY_POINT_TIME};
        let can = openecraft_ui::io::has_file_system();
        ui.weak(tr("Kept in the settings file of the user and used by every project."));
        if !can {
            ui.weak(tr("The browser keeps no settings file: the environment keeps the program default."));
        }
        ui.add_space(4.0);
        let name = |key: &str| tr(settings::def(key).map_or("", |d| d.name.as_str()));
        let outer_level = |key: &str| settings::outer(key).map_or(SettingLevel::Default, |(_, l)| l);
        let mut write: Vec<(&str, String)> = Vec::new();
        egui::Grid::new("environment_settings").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            let counts = [
                (HANDLE_SIZE, settings::handle_size() as usize, 3..=30, " px"),
                (KEY_POINT_RADIUS, settings::key_point_radius() as usize, 2..=50, " px"),
                (KEY_POINT_TIME, (settings::key_point_time() * 1000.0).round() as usize, 0..=10_000, " ms"),
            ];
            for (key, value, range, unit) in counts {
                ui.label(name(key));
                // Applied when the editing ends, as on the General page.
                let mut n = self.settings.counting.filter(|(k, _)| *k == key).map_or(value, |(_, n)| n);
                let speed = if key == KEY_POINT_TIME { 10.0 } else { 1.0 };
                let r = ui.add_enabled(can, egui::DragValue::new(&mut n).range(range).speed(speed).suffix(unit).clamp_existing_to_range(false).update_while_editing(false));
                if r.changed() {
                    self.settings.counting = Some((key, n));
                }
                if r.drag_stopped() || (!r.dragged() && !r.has_focus()) {
                    if let Some((k, n)) = self.settings.counting.take_if(|(k, _)| *k == key) {
                        write.push((k, n.to_string()));
                    }
                }
                let level = outer_level(key);
                ui.weak(origin_text(level));
                if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                    write.push((key, String::new()));
                }
                ui.end_row();
            }
            let theme = crate::editor::Palette::theme_colors(ui.visuals().dark_mode);
            for (key, normal) in COLORS.into_iter().zip(theme) {
                ui.label(name(key));
                // Chosen in the picker alone; written when it closes.
                let mut rgb = self.settings.coloring.filter(|(k, _)| *k == key).map(|(_, c)| c).or_else(|| settings::color(key)).unwrap_or_else(|| { let [r, g, b, _] = normal.to_srgba_unmultiplied(); [r, g, b] });
                ui.add_enabled_ui(can, |ui| {
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        self.settings.coloring = Some((key, rgb));
                    }
                });
                if !egui::Popup::is_any_open(ui.ctx()) {
                    if let Some((k, c)) = self.settings.coloring.take_if(|(k, _)| *k == key) {
                        write.push((k, settings::color_text(c)));
                    }
                }
                let level = outer_level(key);
                ui.weak(origin_text(level));
                if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                    self.settings.coloring.take_if(|(k, _)| *k == key);
                    write.push((key, String::new()));
                }
                ui.end_row();
            }
            ui.label(name(HIDE_AXIS_TRIAD));
            let mut hide = !settings::axis_triad();
            if ui.add_enabled(can, egui::Checkbox::without_text(&mut hide)).changed() {
                write.push((HIDE_AXIS_TRIAD, hide.to_string()));
            }
            let level = outer_level(HIDE_AXIS_TRIAD);
            ui.weak(origin_text(level));
            if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                write.push((HIDE_AXIS_TRIAD, String::new()));
            }
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.weak(tr("The grips are those of a selected item in the flat views and the control points of the 3D view; a key point is a point the object snap pulls the pointer onto. The colours paint the page editor, the panel layout and the 3D view; a new object is the preview of what is placed."));
        for (key, value) in write {
            self.write_user_setting(ui.ctx(), key, &value);
        }
    }

    /// The parts folders the parts database is kept in (plan 3.10, decision 10).
    fn parts_folders_settings(&mut self, ui: &mut egui::Ui) {
        use crate::parts_folders::Folders;
        ui.weak(tr("The parts database is kept in a parts folder: a file for each part, its picture and 3D model beside it. One folder of the list is the active one; a folder of a git checkout or a share can be added."));
        ui.add_space(4.0);
        let ctx = ui.ctx().clone();
        let Some(folders) = self.autosave.parts_folders() else { return };
        if !folders.in_folder() {
            ui.weak(if folders.pending() { tr("The parts folder is being read.") } else { tr("The parts database is kept in the store of the app: its parts folder could not be used.") });
            return;
        }
        let list = folders.folders.clone();
        let (mut switch, mut remove, mut add) = (None, None, None);
        egui::Grid::new("parts_folders").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
            for (at, path) in list.list.iter().enumerate() {
                if ui.radio(at == list.active, Folders::name(path)).on_hover_text(tr("The active parts folder")).clicked() && at != list.active {
                    switch = Some(at);
                }
                ui.weak(path.as_str());
                if at != list.active && ui.button(tr("Remove from the list")).on_hover_text(tr("The folder and its files stay where they are")).clicked() {
                    remove = Some(at);
                }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if openecraft_ui::io::has_file_system() && ui.button(tr("Add folder…")).clicked() {
                add = openecraft_ui::io::pick_folder();
            }
            if ui.button(tr("Reset parts database…")).on_hover_text(tr("Starts a new empty parts database in a parts folder of its own, e.g. after importing a huge database; the current one stays in its folder")).clicked() {
                self.settings.confirm_parts_reset = true;
            }
        });
        if self.settings.confirm_parts_reset {
            let mut answer = None;
            ui_kit::card(ui, |ui| {
                ui.label(tr_fmt!("Start a new empty parts database? Its {} parts stay in the parts folder of this one.", self.parts_db.len()));
                ui.horizontal(|ui| {
                    if ui.button(tr("Reset database")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
            if let Some(yes) = answer {
                self.settings.confirm_parts_reset = false;
                if yes {
                    self.reset_parts_database(&ctx);
                }
            }
        }
        let Some(folders) = self.autosave.parts_folders() else { return };
        if let Some(path) = add {
            let at = folders.add(&path);
            switch = switch.or(Some(at));
        }
        if let Some(at) = remove {
            folders.folders.remove(at);
        }
        if let Some(at) = switch {
            // A write of the autosave still under way goes into the folder before it is left.
            self.autosave.finish();
            let Some(folders) = self.autosave.parts_folders() else { return };
            if let Err(why) = folders.switch(at, &self.parts_db) {
                self.notify_failure(&ctx, tr("The parts folder could not be switched."), why);
            }
        }
    }

    /// Paths, the category tree and the backup of the user (roadmap F27B.9): the folders
    /// the dialogs of projects, templates and libraries start in, the categories the part
    /// browser shows first and whether saving a project file keeps the older one; kept in
    /// the user's settings file. The browser has none.
    fn paths_settings(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::settings::{self, SettingLevel, AUTO_BACKUP, FOLDERS, PART_CATEGORIES};
        let can = openecraft_ui::io::has_file_system();
        ui.weak(tr("Kept in the settings file of the user and used by every project."));
        if !can {
            ui.weak(tr("The browser keeps no settings file: the paths, the category tree and the backup keep the program default."));
        }
        ui.add_space(4.0);
        let name = |key: &str| tr(settings::def(key).map_or("", |d| d.name.as_str()));
        let outer_level = |key: &str| settings::outer(key).map_or(SettingLevel::Default, |(_, l)| l);
        // A click on another control takes the focus from a field in the same frame: the
        // field's text and the click are both written.
        let mut write: Vec<(&str, String)> = Vec::new();
        egui::Grid::new("paths_settings").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            for key in FOLDERS.into_iter().chain([PART_CATEGORIES]) {
                ui.label(name(key));
                // Applied when the field loses the focus, as the name of the General page.
                let mut text = self.settings.typing.clone().filter(|(k, _)| *k == key).map_or_else(|| settings::outer(key).map(|(v, _)| v).unwrap_or_default(), |(_, t)| t);
                ui.horizontal(|ui| {
                    let r = if key == PART_CATEGORIES {
                        ui.add_enabled(can, egui::TextEdit::multiline(&mut text).desired_width(320.0).desired_rows(4).hint_text(tr("One category a line, shown first in this order")))
                    } else {
                        ui.add_enabled(can, openecraft_ui::ui_kit::text_field(ui, &mut text, 260.0))
                    };
                    if r.changed() {
                        self.settings.typing = Some((key, text.clone()));
                    }
                    if r.lost_focus() {
                        if let Some((k, t)) = self.settings.typing.take_if(|(k, _)| *k == key) {
                            write.push((k, t.trim().to_string()));
                        }
                    }
                    if key != PART_CATEGORIES && ui.add_enabled(can, egui::Button::new(tr("Choose"))).clicked() {
                        if let Some(folder) = openecraft_ui::io::pick_folder() {
                            self.settings.typing.take_if(|(k, _)| *k == key);
                            write.push((key, folder));
                        }
                    }
                });
                let level = outer_level(key);
                ui.weak(origin_text(level));
                if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                    self.settings.typing.take_if(|(k, _)| *k == key);
                    write.push((key, String::new()));
                }
                ui.end_row();
            }
            ui.label(name(AUTO_BACKUP));
            let mut backup = settings::auto_backup();
            if ui.add_enabled(can, egui::Checkbox::without_text(&mut backup)).changed() {
                write.push((AUTO_BACKUP, backup.to_string()));
            }
            let level = outer_level(AUTO_BACKUP);
            ui.weak(origin_text(level));
            if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                write.push((AUTO_BACKUP, String::new()));
            }
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.weak(tr("Opening and saving projects starts in the folder of projects; project, page and structure templates and title blocks in the folder of templates; parts, macros, symbols, rule sets and property libraries in the folder of libraries. The category tree names top groups, manufacturers, suppliers, product groups or subgroups: the part browser shows them first, in this order. The backup keeps a project file as <file>.bak before it is saved over; project folders and split projects are kept by version control."));
        for (key, value) in write {
            self.write_user_setting(ui.ctx(), key, &value);
        }
    }

    /// The import of 3D data of the user (roadmap F27B.9): how finely STEP, IGES, Parasolid
    /// and SolidCraft models are tessellated, the unit of files that name none, the bodies
    /// kept and the axis that points up; kept in the user's settings file. The browser has
    /// none.
    fn import_settings(&mut self, ui: &mut egui::Ui) {
        use openecraft_core::settings::{self, SettingLevel, IMPORT, IMPORT_BODIES, IMPORT_TESSELLATION, IMPORT_UNIT};
        let can = openecraft_ui::io::has_file_system();
        ui.weak(tr("Kept in the settings file of the user and used by every project."));
        if !can {
            ui.weak(tr("The browser keeps no settings file: the import keeps the program default."));
        }
        ui.add_space(4.0);
        let options = settings::import_options();
        let current = |key: &str| match key {
            IMPORT_TESSELLATION => options.tessellation.key(),
            IMPORT_UNIT => options.unit.key(),
            IMPORT_BODIES => options.bodies.key(),
            _ => options.up.key(),
        };
        let mut write: Option<(&str, String)> = None;
        egui::Grid::new("import_settings").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
            for key in IMPORT {
                let Some(def) = settings::def(key) else { continue };
                ui.label(tr(def.name.as_str()));
                let shown = current(key);
                ui.add_enabled_ui(can, |ui| {
                    egui::ComboBox::from_id_salt(("import_settings", key)).selected_text(import_choice_text(shown)).show_ui(ui, |ui| {
                        for choice in &def.choices {
                            if ui.selectable_label(choice == shown, import_choice_text(choice)).clicked() && choice != shown {
                                write = Some((key, choice.clone()));
                            }
                        }
                    });
                });
                let level = settings::outer(key).map_or(SettingLevel::Default, |(_, l)| l);
                ui.weak(origin_text(level));
                if ui.add_enabled(can && level == SettingLevel::User, egui::Button::new(tr("Reset to level above"))).clicked() {
                    write = Some((key, String::new()));
                }
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        ui.weak(tr("The tessellation quality sets how finely the curved faces of STEP, IGES, Parasolid and SolidCraft models are divided into triangles; a model that would get too many is divided more coarsely. The unit is that of STEP files without a length unit and of STL and OBJ files. Only the largest body leaves out the parts of a model that do not touch its largest one. The up axis turns a model whose file points Z or X up so that its height lies along Y, as the 3D views have it. They apply to the 3D models of parts and the STEP models of enclosure packages (ZIP) read from now on."));
        if let Some((key, value)) = write {
            self.write_user_setting(ui.ctx(), key, &value);
        }
        if can {
            self.master_data_setting(ui);
        }
    }

    /// The folder of the EPLAN symbol library exports that imports of parts and macros take
    /// the symbols from that the macros only name; the same as in the dialog of a parts import.
    fn master_data_setting(&mut self, ui: &mut egui::Ui) {
        let dir = self.master_data_dir();
        let warning = crate::style::Level::Warning.color(ui.visuals().dark_mode, ui.visuals().text_color());
        let mut chosen = parts_import_ui::Chosen::Nothing;
        ui.add_space(4.0);
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, tr("EPLAN symbol libraries"));
            chosen = parts_import_ui::master_data(ui, dir.as_deref(), &Default::default(), warning);
        });
        if let parts_import_ui::Chosen::MasterData(choose) = chosen {
            self.choose_master_data(choose);
        }
    }

    /// Writes a setting of the user's file and applies it at once.
    fn write_user_setting(&mut self, ctx: &egui::Context, key: &str, value: &str) {
        match (self.settings.writer)(key, value) {
            Ok(()) => self.user_settings_changed(),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// A name typed on the General page, a number being dragged, a colour being chosen and a
    /// folder or the category tree being typed, not
    /// written yet, are written when their page is left (`shown`: the page shown) or the
    /// dialog closes (`None`).
    fn flush_general(&mut self, ctx: &egui::Context, shown: Option<Node>) {
        use openecraft_core::settings::{ENVIRONMENT, IDENTITY, PATHS, RECENT_PROJECTS, UNDO_STEPS};
        let on_page = |key: &str| match shown {
            Some(Node::General) => [IDENTITY, UNDO_STEPS, RECENT_PROJECTS].contains(&key),
            Some(Node::Environment) => ENVIRONMENT.contains(&key),
            Some(Node::Paths) => PATHS.contains(&key),
            _ => false,
        };
        if let Some(t) = self.settings.identity.take_if(|_| !on_page(IDENTITY)) {
            self.write_user_setting(ctx, IDENTITY, t.trim());
        }
        if let Some((key, rgb)) = self.settings.coloring.take_if(|(k, _)| !on_page(k)) {
            self.write_user_setting(ctx, key, &openecraft_core::settings::color_text(rgb));
        }
        if let Some((key, t)) = self.settings.typing.take_if(|(k, _)| !on_page(k)) {
            self.write_user_setting(ctx, key, t.trim());
        }
        if let Some((key, n)) = self.settings.counting.take_if(|(k, _)| !on_page(k)) {
            self.write_user_setting(ctx, key, &n.to_string());
        }
    }

    /// The settings of this computer changed: the undo steps and the author of the revision
    /// lines of every open project and the recent projects take the new values at once, its reports
    /// with the next analysis.
    pub(super) fn user_settings_changed(&mut self) {
        for s in std::iter::once(&mut self.session).chain(self.parked.iter_mut().map(|p| &mut p.session)) {
            s.follow_undo_steps();
            s.follow_author();
            s.invalidate();
        }
        crate::recent::keep(&mut self.recent, crate::recent::kept());
    }
}

/// What a click in a [`App::setting_row`] asks for.
enum SettingClick {
    Set(bool),
    Reset,
    MyDefault(String),
}

impl App {
    /// A yes / no setting of the project (`openecraft_core::settings`): its checkbox, the
    /// level its value comes from, and buttons to fall back to the level above and to keep
    /// the value as the user's default for every project. A change is a command of the
    /// registry, one undo step.
    pub(super) fn setting_row(&mut self, ui: &mut egui::Ui, key: &str, text: &str) {
        use openecraft_core::settings::{self, SettingLevel};
        let (value, level) = settings::resolve(&self.session.prj, key);
        let mut on = value == "true";
        let mut click = None;
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, text).changed() {
                click = Some(SettingClick::Set(on));
            }
            ui.weak(origin_text(level));
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(level == SettingLevel::Project, egui::Button::new(tr("Reset to level above"))).clicked() {
                click = Some(SettingClick::Reset);
            }
            if openecraft_ui::io::has_file_system() && ui.button(tr("Use as my default")).on_hover_text(tr("Every project without a value of its own takes this one")).clicked() {
                click = Some(SettingClick::MyDefault(if on { "true" } else { "false" }.into()));
            }
        });
        let done = match click {
            None => return,
            Some(SettingClick::Set(v)) => super::plugins_ui::run_named(&mut self.session, &self.plugins, "set_setting", serde_json::json!({ "key": key, "value": v.to_string() })).map(|_| ()),
            Some(SettingClick::Reset) => super::plugins_ui::run_named(&mut self.session, &self.plugins, "reset_setting", serde_json::json!({ "key": key })).map(|_| ()),
            Some(SettingClick::MyDefault(v)) => crate::io::set_user_setting(key, &v),
        };
        if let Err(e) = done {
            self.notify_error(ui.ctx(), e);
        }
    }
}

/// The level a setting's value comes from, as a [`App::setting_row`] names it.
pub(super) fn origin_text(level: openecraft_core::settings::SettingLevel) -> String {
    tr_fmt!("From: {}", tr(level.title()))
}

/// The text of a choice of the import of 3D data (the keys of `openecraft_parts::import3d`).
pub(super) fn import_choice_text(choice: &str) -> &'static str {
    match choice {
        "coarse" => tr("Coarse"),
        "normal" => tr("Normal"),
        "fine" => tr("Fine"),
        "mm" => tr("Millimetre"),
        "cm" => tr("Centimetre"),
        "m" => tr("Metre"),
        "in" => tr("Inch"),
        "all" => tr("All bodies"),
        "largest" => tr("Only the largest body"),
        "z" => tr("Z axis"),
        "y" => tr("Y axis"),
        "x" => tr("X axis"),
        _ => "",
    }
}

#[cfg(test)]
mod tests;
