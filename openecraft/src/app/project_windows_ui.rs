use super::*;
use super::pane_windows_ui::viewport_id;
use crate::projects::MAIN;
pub(crate) use openecraft_panes::app::project_windows_ui::*;

/// The mouse is down or a field has the focus in the viewport being drawn. egui keeps
/// a field's focus when the window loses the system's focus: it counts only meanwhile.
/// The chat field of the AI assistant edits no project: it keeps the focus while the
/// assistant works, whose `undo` would otherwise wait for it.
pub(super) fn viewport_busy(ctx: &egui::Context) -> bool {
    let field = ctx.memory(|m| m.focused()).is_some_and(|id| id != super::assistant_ui::chat_input());
    ctx.input(|i| i.pointer.any_down()) || (ctx.input(|i| i.viewport().focused != Some(false)) && field)
}

impl App {
    /// Whether an edit may be in progress (mouse down, text field focused, drag): the
    /// device index follows every frame and nothing is committed.
    pub(super) fn input_busy(&self, ctx: &egui::Context) -> bool {
        // The windows of panes are drawn before the commit (`update` hands the refresh the previous frame's).
        viewport_busy(ctx) || self.windows_busy || self.editor.busy() || self.panel_ui.busy() || self.symed.busy() || self.forms_ui.busy()
    }

    /// Makes the project `project` the one in `session` and `editor`; what was there is
    /// parked.
    pub(super) fn activate(&mut self, project: u32) {
        if project == self.current {
            return;
        }
        let Some(p) = self.parked.iter_mut().find(|p| p.project == project) else { return };
        std::mem::swap(&mut self.session, &mut p.session);
        std::mem::swap(&mut self.editor, &mut p.editor);
        std::mem::swap(&mut self.review_ui, &mut p.review_ui);
        p.project = std::mem::replace(&mut self.current, project);
        self.lighting.follow_project();
        // Keys and gestures are settings of the user, not of a project: they go along.
        self.editor.shortcuts = p.editor.shortcuts.clone();
        self.editor.gestures = p.editor.gestures.clone();
        // What the Review pane lists and the markup the tools draw are the user's choices too.
        let (shown, parked) = (&mut self.review_ui, &p.review_ui);
        (shown.all_pages, shown.show_done, shown.pen, shown.markup_text) = (parked.all_pages, parked.show_done, parked.pen, parked.markup_text.clone());
        self.follow_rights();
    }

    /// Runs `f` with the main project in `session`: the project server and the vault
    /// belong to it, whichever window is in front.
    pub(super) fn with_main<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.current;
        self.activate(MAIN);
        let r = f(self);
        self.activate(before);
        r
    }

    pub(super) fn session_of(&self, project: u32) -> Option<&Session> {
        if project == self.current {
            Some(&self.session)
        } else {
            self.parked.iter().find(|p| p.project == project).map(|p| &p.session)
        }
    }

    /// The projects with unsaved changes, the one in front first; with `all` the parked
    /// ones too (closing the application), else only the one in front.
    pub(super) fn unsaved_projects(&self, all: bool) -> Vec<u32> {
        let front = self.session.dirty().then_some(self.current);
        let parked = self.parked.iter().filter(|p| all && p.session.dirty()).map(|p| p.project);
        front.into_iter().chain(parked).collect()
    }

    /// The name of a project for its window and its tab, with a star for unsaved changes.
    pub(super) fn project_label(&self, project: u32) -> String {
        match self.session_of(project) {
            Some(s) => format!("{}{}", s.prj.info.name, if s.dirty() { " *" } else { "" }),
            None => String::new(),
        }
    }

    /// The window with the focus puts its project in front, and its state in `session`
    /// for the frame: ribbon, keys and commands act on the project in front.
    pub(super) fn follow_front_window(&mut self, ctx: &egui::Context) {
        if self.projects.ids().len() > 1 {
            let focused = ctx.input(|i| i.raw.viewports.iter().find(|(_, v)| v.focused == Some(true)).map(|(id, _)| *id));
            match focused {
                Some(id) if id == egui::ViewportId::ROOT => self.projects.focus(&self.shell.windows, None),
                Some(id) => {
                    if let Some(window) = self.shell.windows.ids().into_iter().find(|w| viewport_id(*w) == id) {
                        self.projects.focus(&self.shell.windows, Some(window));
                    }
                }
                None => {}
            }
        }
        self.close_orphans(ctx);
        self.activate(self.projects.front);
    }

    /// A project whose window was closed is closed; with unsaved changes its window
    /// comes back instead, with a note.
    fn close_orphans(&mut self, ctx: &egui::Context) {
        let orphans = self.projects.orphans(&self.shell.windows);
        if !orphans.is_empty() {
            self.fold_projects();
        }
        for n in orphans {
            self.activate(MAIN);
            let dirty = self.session_of(n).is_some_and(|s| s.dirty());
            if dirty {
                let name = self.project_label(n);
                self.shell.windows.open(&mut self.dock, Pane::Project(n));
                self.notify_warning(ctx, tr_fmt!("Save {} before closing its window.", name));
            } else {
                // The write of its open cache its last commits left due goes on without it.
                if let Some(p) = self.parked.iter_mut().find(|p| p.project == n) {
                    p.session.close_cache();
                }
                self.parked.retain(|p| p.project != n);
                self.forms_ui.forget_typed(n);
                self.plugins_ui.forget_project(n);
                self.report_designer_ui.forget_project(n);
                self.projects.close(n);
            }
        }
    }

    /// Opens a project in a window of its own beside the others.
    pub(super) fn open_project_window(&mut self, mut prj: Project, file_name: Option<String>) {
        parts::link_unassigned_plc_parts(&mut prj, &self.parts_db, None);
        if let Some(p) = &file_name {
            self.remember_recent(p);
        }
        let mut session = Session::new(prj, file_name);
        // The files of a split project as they were just read.
        if let Some(t) = self.opened.take() {
            session.tracked = Some(t);
        }
        let mut editor = Editor::default();
        editor.shortcuts = self.editor.shortcuts.clone();
        editor.gestures = self.editor.gestures.clone();
        editor.fit_pending = true;
        let n = self.projects.add();
        self.parked.push(Parked { project: n, session, editor, review_ui: Default::default() });
        if let Some(id) = self.shell.windows.open(&mut self.dock, Pane::Project(n)) {
            self.raise_window = Some(id);
        }
    }

    /// The command that opens a project in a window of its own (a file to choose, or a
    /// new project). Not in the browser, which has one window.
    pub(super) fn project_in_new_window(&mut self, ctx: &egui::Context, open: bool) {
        if open {
            // The folder chosen may be open here: it is read with the last edits.
            self.fold_projects();
            self.io.open(ctx, Purpose::ProjectInWindow);
        } else {
            self.open_project_window(self.signed(Project::new_with_id()), None);
        }
    }

    /// A pane of the project `want` while another is the one in `session`: its state is
    /// swapped in, analysed, drawn and committed, then the project in front comes back.
    pub(super) fn pane_ui(&mut self, ui: &mut egui::Ui, pane: Pane, idx: &Index) {
        let want = self.projects.shown(&self.shell.windows, pane);
        if want == self.current || !self.parked.iter().any(|p| p.project == want) {
            return self.pane_content(ui, pane, idx);
        }
        let ctx = ui.ctx().clone();
        let before = self.current;
        self.activate(want);
        let busy = self.input_busy(&ctx);
        self.checks_beside(&ctx);
        // The worker of the page checks the project in front only.
        self.session.check_elsewhere(false);
        self.session.refresh(&self.plugins, busy);
        if let Some(progress) = self.session.opening() {
            ui.spinner();
            ui.label(format!("{} ({}/{})", progress.step.title(), progress.done, progress.total));
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        } else {
            self.session.clamp_page();
            let own = std::mem::take(&mut self.session.index);
            self.pane_content(ui, pane, &own);
            self.session.index = own;
            self.session.commit(!busy);
        }
        self.activate(before);
    }
}

#[cfg(test)]
mod tests;
