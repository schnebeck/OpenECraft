use super::*;
use crate::commands::{self, Hit};
use crate::ribbon;
pub(crate) use openecraft_panes::app::command_search::*;

impl App {
    /// The entries with the texts they are found by (the title first).
    fn search_items(&self) -> Vec<(Entry, Vec<String>)> {
        let mut out: Vec<(Entry, Vec<String>)> = commands::ALL
            .iter()
            .map(|d| {
                let place = self.cmd_place(d.cmd);
                (Entry::Cmd(d.cmd), vec![tr(d.title).to_string(), tr(d.tip).to_string(), d.id.replace('_', " "), place, d.title.to_string()])
            })
            .collect();
        let sub = |cmd: Cmd, title: String| vec![title, tr(commands::def(cmd).title).to_string(), self.cmd_place(cmd)];
        for a in openecraft_core::arrange::Align::ALL {
            out.push((Entry::Align(a), sub(Cmd::Align, tr_fmt!("Align: {}", super::arrange_ui::align_title(a)))));
        }
        out.push((Entry::Distribute(true), sub(Cmd::Distribute, tr("Distribute horizontally").to_string())));
        out.push((Entry::Distribute(false), sub(Cmd::Distribute, tr("Distribute vertically").to_string())));
        for (kind, title) in new_page_entries() {
            out.push((Entry::NewPage(kind), sub(Cmd::NewPage, tr(title).to_string())));
        }
        for (plugin, cmds) in self.plugin_groups() {
            for c in cmds {
                let texts = vec![super::ribbon_ui::humanize(&c.name), text(&c.help).to_string(), plugin.clone(), c.name.clone()];
                out.push((Entry::Plugin(c), texts));
            }
        }
        out
    }

    /// The command an entry of the Align and Distribute menus runs is there (its plugin is not switched off).
    fn entry_runs(&self, entry: &Entry) -> bool {
        match entry {
            Entry::Align(_) => self.plugins.command("align_items").is_some(),
            Entry::Distribute(_) => self.plugins.command("distribute_items").is_some(),
            _ => true,
        }
    }

    /// Where a command is in the ribbon: `Insert › Graphics`.
    fn cmd_place(&self, cmd: Cmd) -> String {
        for t in ribbon::TABS {
            for g in t.groups {
                if g.items.iter().any(|i| i.cmd() == cmd) {
                    return format!("{} › {}", tr(t.title), tr(g.title));
                }
            }
        }
        if commands::def(cmd).pane.is_some() {
            return format!("{} › {}", tr("View"), tr("Panes"));
        }
        tr("File").to_string()
    }

    pub(super) fn command_search_window(&mut self, ctx: &egui::Context) {
        if !self.search.open {
            return;
        }
        let items = self.search_items();
        let hits: Vec<Hit<Entry>> = commands::rank(&self.search.query, &items);
        let hits: Vec<Hit<Entry>> = hits.into_iter().take(40).collect();
        // Taken before the text field sees them.
        let (up, down, enter, esc) = ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, Key::ArrowUp), i.consume_key(none, Key::ArrowDown), i.consume_key(none, Key::Enter), i.consume_key(none, Key::Escape))
        });
        if down {
            self.search.selected = (self.search.selected + 1).min(hits.len().saturating_sub(1));
        }
        if up {
            self.search.selected = self.search.selected.saturating_sub(1);
        }
        if up || down {
            self.search.reveal = true;
        }
        let mut run: Option<Entry> = None;
        let mut open = true;
        // The click that opened the search does not close it again.
        let just_opened = self.search.focus;
        let width = (ctx.content_rect().width() * 0.5).clamp(360.0, 640.0);
        let shown = egui::Window::new(tr("Find a command"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
            .default_width(width)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Find, 18.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.search.query).hint_text(tr("Find a command…")).desired_width(f32::INFINITY));
                    if self.search.focus {
                        r.request_focus();
                        self.search.focus = false;
                    }
                    if r.changed() {
                        self.search.selected = 0;
                        self.search.reveal = true;
                    }
                });
                ui.separator();
                ui.set_width(width);
                egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (i, h) in hits.iter().enumerate() {
                        let (icon, title, place, keys, enabled) = match &h.item {
                            Entry::Cmd(c) => {
                                let d = commands::def(*c);
                                (d.icon, tr(d.title).to_string(), self.cmd_place(*c), self.editor.shortcuts.cmd_text(*c), self.cmd_enabled(*c))
                            }
                            Entry::Plugin(c) => (Icon::Plugin, super::ribbon_ui::humanize(&c.name), tr("Plugins").to_string(), String::new(), self.plugin_command_enabled(c)),
                            sub => {
                                let c = sub.cmd().unwrap_or(Cmd::Align);
                                let title = match sub {
                                    Entry::Align(a) => tr_fmt!("Align: {}", super::arrange_ui::align_title(*a)),
                                    Entry::Distribute(true) => tr("Distribute horizontally").to_string(),
                                    Entry::Distribute(false) => tr("Distribute vertically").to_string(),
                                    Entry::NewPage(k) => new_page_entries().iter().find(|(kind, _)| kind == k).map(|(_, t)| tr(t).to_string()).unwrap_or_default(),
                                    Entry::Cmd(_) | Entry::Plugin(_) => String::new(),
                                };
                                (commands::def(c).icon, title, self.cmd_place(c), String::new(), self.cmd_enabled(c) && self.entry_runs(sub))
                            }
                        };
                        let selected = i == self.search.selected;
                        let r = ui.add_enabled_ui(enabled, |ui| {
                            ui.horizontal(|ui| {
                                icons::show(ui, icon, 16.0);
                                let r = ui.selectable_label(selected, &title);
                                ui.weak(place);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.monospace(keys);
                                });
                                r
                            })
                            .inner
                        });
                        if !self.entry_runs(&h.item) {
                            r.inner.clone().on_disabled_hover_text(tr_fmt!("The plugin {} is switched off", tr("Drawing")));
                        }
                        let refusal = match &h.item {
                            Entry::Plugin(c) => (!enabled).then(|| self.plugin_command_refusal(c)),
                            item => item.cmd().and_then(|c| self.cmd_refusal(c)),
                        };
                        if let Some(why) = refusal {
                            r.inner.clone().on_disabled_hover_text(why);
                        }
                        // Only when the selection moved: every frame would undo the wheel.
                        if selected && self.search.reveal {
                            r.inner.scroll_to_me(None);
                        }
                        if r.inner.clicked() {
                            run = Some(h.item.clone());
                        }
                    }
                    if hits.is_empty() {
                        ui.weak(tr("(no entries)"));
                    }
                });
                self.search.reveal = false;
            });
        // No title bar and no close button: a click outside closes the search.
        let outside = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()).flatten())
            .is_some_and(|at| shown.as_ref().is_some_and(|r| !r.response.rect.contains(at)));
        if outside && !just_opened {
            open = false;
        }
        if enter {
            run = hits.get(self.search.selected).map(|h| h.item.clone()).filter(|e| match e {
                Entry::Plugin(c) => self.plugin_command_enabled(c),
                e => e.cmd().is_none_or(|c| self.cmd_enabled(c)) && self.entry_runs(e),
            });
        }
        if esc || !open {
            self.search.open = false;
        }
        if let Some(e) = run {
            self.search.open = false;
            let page = self.session.page;
            match e {
                Entry::Cmd(c) => self.run(ctx, c),
                Entry::Plugin(c) => self.start_plugin_command(c),
                Entry::Align(a) => {
                    if let Err(e) = align_selection(&mut self.session, &self.plugins, page, &self.editor.selection, a) {
                        self.notify_error(ctx, e);
                    }
                }
                Entry::Distribute(horizontal) => {
                    if let Err(e) = distribute_selection(&mut self.session, &self.plugins, page, &self.editor.selection, horizontal) {
                        self.notify_error(ctx, e);
                    }
                }
                Entry::NewPage(kind) => self.add_page(kind),
            }
        }
    }

    /// The command line of the status bar: a name or an alias, Enter runs the best
    /// command of the editor or of a plugin.
    pub(super) fn command_line_field(&mut self, ui: &mut egui::Ui) {
        use openecraft_shell::command_line::{self, Hit};
        let ctx = ui.ctx().clone();
        let plugin_cmds: Vec<openecraft_api::Command> = if self.search.line.trim().is_empty() { Vec::new() } else { self.plugin_groups().into_iter().flat_map(|(_, c)| c).collect() };
        let names: Vec<&str> = plugin_cmds.iter().map(|c| c.name.as_str()).collect();
        let title = |hit: Hit| match hit {
            Hit::Cmd(c) => tr(commands::def(c).title).to_string(),
            Hit::Plugin(i) => super::ribbon_ui::humanize(&plugin_cmds[i].name),
        };
        let best = command_line::best(&self.search.line, |d| tr(d.title).to_string(), &names);
        let r = ui
            .add(openecraft_ui::ui_kit::text_field(ui, &mut self.search.line, 110.0).hint_text(tr("Command…")))
            .on_hover_text(match self.editor.shortcuts.cmd_text(Cmd::CommandLine) {
                keys if keys.is_empty() => tr(commands::def(Cmd::CommandLine).tip).to_string(),
                keys => format!("{} ({keys})", tr(commands::def(Cmd::CommandLine).tip)),
            });
        if std::mem::take(&mut self.search.line_focus) {
            r.request_focus();
        }
        if let Some(hit) = best.filter(|_| r.has_focus()) {
            ui.weak(format!("> {}", title(hit)));
        }
        // egui drops the focus on Esc before the field runs, so it shows as a lost focus.
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.line.clear();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let text = std::mem::take(&mut self.search.line);
            // The text may have changed in this frame, after `best` was computed.
            let plugin_cmds: Vec<openecraft_api::Command> = self.plugin_groups().into_iter().flat_map(|(_, c)| c).collect();
            let names: Vec<&str> = plugin_cmds.iter().map(|c| c.name.as_str()).collect();
            match command_line::best(&text, |d| tr(d.title).to_string(), &names) {
                Some(Hit::Cmd(c)) if self.cmd_enabled(c) => self.run(&ctx, c),
                Some(Hit::Cmd(c)) => self.notify(&ctx, tr_fmt!("{} is not available now", tr(commands::def(c).title))),
                Some(Hit::Plugin(i)) if self.plugin_command_enabled(&plugin_cmds[i]) => self.start_plugin_command(plugin_cmds[i].clone()),
                Some(Hit::Plugin(i)) => self.notify(&ctx, tr_fmt!("{} is not available now", super::ribbon_ui::humanize(&plugin_cmds[i].name))),
                None if text.trim().is_empty() => {}
                None => self.notify(&ctx, tr_fmt!("Unknown command: {}", text.trim())),
            }
        }
    }

    /// The entries of a menu command run from the search, a key or a key tip.
    pub(super) fn command_menu_window(&mut self, ctx: &egui::Context) {
        let Some(cmd) = self.search.menu else { return };
        let r = egui::Modal::new(egui::Id::unique("command_menu")).show(ctx, |ui| {
            ui.set_width(280.0);
            ui.horizontal(|ui| {
                icons::show(ui, commands::def(cmd).icon, 18.0);
                ui.strong(tr(commands::def(cmd).title));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, Icon::Close, tr("Close")).clicked() {
                        ui.close();
                    }
                });
            });
            ui.separator();
            self.cmd_menu(ui, cmd);
        });
        if r.should_close() {
            self.search.menu = None;
        }
    }
}

#[cfg(test)]
mod tests;
