use super::*;
use crate::jobs::{Job, Outcome};
use openecraft_ui::part_editor as pe;
pub(crate) use openecraft_panes::app::files::*;

/// Opens the project of an [`Upgrade`].
pub(super) type OpenUpgraded = Box<dyn FnOnce(&mut App, &egui::Context)>;

/// A project of an older file format that opens once the user agrees to upgrade it (D-R5).
pub(super) struct Upgrade {
    /// The file or folder, as the question names it.
    pub(super) name: String,
    pub(super) conv: openecraft_core::archive::Conversion,
    pub(super) keep: Keep,
    /// The question, filled in by `ask_upgrade`.
    pub(super) question: String,
    /// Told when the project opens without a conversion; none tells nothing (start-up).
    pub(super) note: Option<String>,
    /// The file or folder the browser opened it from: kept while the question waits.
    pub(super) handle: Option<openecraft_ui::io::Handle>,
    /// Opens the project (Upgrade).
    pub(super) open: OpenUpgraded,
    /// Leaves it unopened (Cancel).
    pub(super) decline: fn(&mut App),
}

/// A project folder being read beside the window ([`App::read_folder`]).
pub(super) struct Reading {
    job: Job<Result<io::Opened, String>>,
    /// The manifest.
    pub(super) name: String,
    then: AfterReading,
}

/// What follows the read of a project folder.
pub(super) enum AfterReading {
    /// Opened by the user (a file chosen or dropped): as [`App::open_loaded_project`] goes on.
    Loaded { handle: Option<openecraft_ui::io::Handle>, bytes: Vec<u8>, new_window: bool, target: Option<u32> },
    /// Read again at the start ([`App::reopen_folder`]).
    Reopened { unsaved: bool },
}

/// A project whose save raises its file or folder to the newest file format: it is written once
/// the user agrees (D-R5).
pub(super) struct Raised {
    pub(super) project: u32,
    pub(super) from: openecraft_core::model::FileFormat,
    pub(super) keep: Keep,
    pub(super) question: String,
}

use super::edit_step as step;

impl App {
    /// The file a save or export suggests: named after the project, as every file named
    /// after a project is ([`openecraft_core::projects::file_stem`]).
    pub(super) fn suggested_name(&self, ext: &str) -> String {
        openecraft_core::projects::file_name(&self.session.prj.info.name, ext)
    }

    pub(super) fn save(&mut self, ctx: &egui::Context, save_as: bool) {
        // Another file than its own is a copy that leaves the project.
        if save_as && !self.may_export(ctx) {
            return;
        }
        // A name being typed is saved too.
        self.forms_rename_typed(ctx);
        // The project folder gets what its journal holds at once (Save folds).
        self.session.fold_now();
        // The record of the counter before the files that hold the new ids: without it
        // the working copy is not written (a copy saved as a new file does not need it).
        if let (Err(e), false) = (self.session.keep_counter(), save_as) {
            return self.notify_error(ctx, tr_fmt!("Saving failed: {}", e));
        }
        // The server and the vault belong to the main project.
        let main = self.current == crate::projects::MAIN;
        if main && self.remote.shared.is_some() && !save_as {
            if !self.save_remote(Vec::new()) {
                self.notify_warning(ctx, self.remote.status.clone());
            }
            return;
        }
        // A project opened from the vault (and not saved locally since) goes back to it.
        if main && self.vault.origin.is_some() && self.vault.signed_in && self.session.file_name.is_none() && !save_as {
            if let Err(e) = self.check_in_project() {
                self.notify_error(ctx, tr_fmt!("Saving failed: {}", e));
            }
            return;
        }
        // The file or folder needs a newer file format now: asked first.
        if !save_as && self.raised_from().is_some() {
            return self.ask_raised(ctx);
        }
        // A folder kept in the browser is saved with every change: Save downloads nothing.
        if !save_as && self.kept_in_browser() {
            let name = self.session.file_name.clone().unwrap_or_default();
            return self.notify_ok(ctx, tr_fmt!("{} is kept in the browser and saved with every change.", io::short_name(&name)));
        }
        // Opened in the browser with a file or folder to write back to.
        if !save_as && self.web_target.is_some() {
            return self.write_back(ctx);
        }
        let ext = self.project_ext();
        let filter = (tr("OpenECraft project"), ext);
        let result = match (&self.session.file_name, save_as) {
            (Some(path), false) if FileIo::can_save_in_place() => {
                let path = path.clone();
                self.write_with_id(&path).map(|foreign| Some((path, foreign)))
            }
            // On the desktop the file name decides: an index file saves a split project.
            _ if FileIo::can_save_in_place() => match self.io.pick_save_in(io::projects_folder().as_deref(), &self.save_name(ext), filter) {
                Some(path) => self.write_project_as(io::with_ext(&path, ext)).map(Some),
                None => Ok(None),
            },
            _ => self.session.prj.checked_json().and_then(|json| self.io.save_as(&self.save_name(ext), filter, &json)).map(|path| path.map(|p| (p, 0))),
        };
        self.saved(ctx, result);
    }

    /// The file format of the file or folder Save writes to, when it raises that to the newest
    /// format and the user has not agreed yet.
    fn raised_from(&self) -> Option<openecraft_core::model::FileFormat> {
        match &self.web_target {
            Some(target) => target.format().filter(|from| !self.session.raise_agreed() && openecraft_core::store::raises(*from, &self.session.prj)),
            None => self.session.raised_from(),
        }
    }

    /// Asks whether the project in front may be saved in the newest file format
    /// (`raised_window`), once at a time for each project. One whose original has no place
    /// stays unsaved.
    pub(super) fn ask_raised(&mut self, ctx: &egui::Context) {
        self.session.take_raise();
        let project = self.current;
        if self.raised.iter().any(|r| r.project == project) {
            return;
        }
        let Some(from) = self.raised_from() else { return };
        let name = self.session.file_name.clone().unwrap_or_default();
        // The browser has no place beside a file or folder for a copy.
        let keep = if self.web_target.is_some() || self.session.on_own_file_system() {
            Keep::Overwrites
        } else {
            // Read for the name of the copy only; a folder has no bytes.
            Keep::Backup(name.clone(), std::fs::read(&name).unwrap_or_default())
        };
        match keep.question_to(&name, from, self.session.prj.file_format()) {
            Ok(question) => self.raised.push(Raised { project, from, keep, question }),
            Err(e) => self.notify_error(ctx, tr_fmt!("Saving failed: {}", e)),
        }
    }

    /// Upgrade: the original is kept, then the project is saved. Without the copy it is not.
    pub(super) fn agree_raised(&mut self, ctx: &egui::Context, r: Raised) {
        self.with_project(r.project, |app| {
            if let Keep::Backup(path, _) = &r.keep {
                if let Err(e) = openecraft_core::store::keep_original(std::path::Path::new(path), r.from) {
                    return app.notify_error(ctx, tr_fmt!("Saving failed: {}", e));
                }
            }
            app.session.agree_raise();
            app.save(ctx, false);
        });
    }

    /// The project is a folder kept in the browser that takes its changes; after a failed write
    /// Save downloads the project instead.
    pub(super) fn kept_in_browser(&self) -> bool {
        self.session.on_own_file_system() && self.session.saves_per_operation() && !self.session.folder_failed()
    }

    /// Extension Save suggests: `.oecproj` (a project folder, saved per operation) on the
    /// desktop for a new project and for a project folder; the single file elsewhere
    /// (the web editor downloads one file) and for projects opened from a file.
    pub(super) fn project_ext(&self) -> &'static str {
        save_ext(self.session.file_name.as_deref(), FileIo::can_save_in_place())
    }

    /// Writes the project back to the file or folder the browser opened it from; the
    /// browser writes in the background ([`App::poll_written`]).
    fn write_back(&mut self, ctx: &egui::Context) {
        let Some(target) = &self.web_target else { return };
        if self.web_saving.is_some() {
            return self.notify_warning(ctx, tr("The project is being saved."));
        }
        let reports = self.plugins.reports_of(&self.session.prj);
        let archive = || {
            let opts = openecraft_core::archive::ArchiveOptions { date: openecraft_ui::io::today(), ..Default::default() };
            openecraft_core::archive::archive_with(&self.session.prj, &opts, reports)
        };
        match target.write(&self.session.prj, archive) {
            Ok((write, files)) => {
                self.web_saving = Some((self.session.history.state(), files));
                self.io.write_back(ctx, target.handle(), write);
            }
            Err(e) => self.notify_error(ctx, tr_fmt!("Saving failed: {}", e)),
        }
    }

    /// A write back of [`App::write_back`] finished.
    pub(super) fn poll_written(&mut self, ctx: &egui::Context) {
        if let Some(e) = self.io.poll_failed() {
            self.notify_error(ctx, e);
        }
        let Some((handle, result)) = self.io.poll_written() else { return };
        if self.web_target.as_ref().map(io::WebTarget::handle) != Some(handle) {
            return;
        }
        let Some((state, files)) = self.web_saving.take() else { return };
        match result {
            Ok(()) => {
                if let (Some(io::WebTarget::Folder { files: known, .. }), Some(files)) = (&mut self.web_target, files) {
                    *known = files;
                }
                self.session.mark_saved_at(state);
                if self.current == crate::projects::MAIN {
                    self.recovery = None;
                }
                let name = self.session.file_name.clone().unwrap_or_default();
                self.notify_ok(ctx, tr_fmt!("Saved {}", io::short_name(&name)));
            }
            Err(openecraft_ui::io::WriteError::Changed(changed)) => {
                let dir = match &self.web_target {
                    Some(io::WebTarget::Folder { dir, .. }) => dir.as_str(),
                    _ => "",
                };
                let message = io::folder_changed(dir, &changed);
                self.notify_error(ctx, tr_fmt!("Saving failed: {}", message));
            }
            Err(openecraft_ui::io::WriteError::Failed(e)) => self.notify_error(ctx, tr_fmt!("Saving failed: {}", e)),
        }
    }

    /// The files and folders the browser opened that are still needed: the place
    /// Save writes to and the one a folder picker starts at.
    pub(super) fn release_handles(&self) {
        let keep: Vec<_> = self.web_target.as_ref().map(io::WebTarget::handle).into_iter()
            .chain(self.pick_folder.as_ref().and_then(|(_, start)| *start))
            .chain(self.upgrade.pending().and_then(|u| u.handle))
            .collect();
        openecraft_ui::io::keep_handles(&keep);
    }

    /// Opens `up` at once when it is of the current format, otherwise asks first whether to
    /// upgrade it (`upgrade_window`). One whose original has no place is not opened. A
    /// question still waiting (one of the start-up) is dropped: another project is opened.
    pub(super) fn ask_upgrade(&mut self, ctx: &egui::Context, mut up: Upgrade) {
        self.upgrade.cancel();
        if up.conv.converted() {
            match up.keep.question(&up.name, up.conv.from) {
                Ok(question) => up.question = question,
                Err(e) => return self.not_kept(ctx, up, e),
            }
        }
        if let Some(up) = self.upgrade.request(up.conv.converted(), up) {
            self.agree_upgrade(ctx, up);
        }
    }

    /// The original of `up` could not be kept (`e`): it is not opened.
    fn not_kept(&mut self, ctx: &egui::Context, up: Upgrade, e: String) {
        (up.decline)(self);
        self.notify_failure(ctx, tr_fmt!("{} was not opened: the original could not be kept.", io::short_name(&up.name)), e);
    }

    /// Upgrade: the original is kept, then the project opens. One whose original could
    /// not be kept is not opened, its next save would write over the only original.
    pub(super) fn agree_upgrade(&mut self, ctx: &egui::Context, up: Upgrade) {
        match up.keep.keep(&up.conv) {
            // Told first: what opening warns of comes after it.
            Ok(note) => {
                if let Some(note) = note.or(up.note) {
                    self.notify_ok(ctx, note);
                }
                // A project reopened at the start shows its last page after the upgrade too;
                // another project opened meanwhile does not.
                let page = self.take_pending_page(&crate::startup::Target::File(up.name.clone()));
                (up.open)(self, ctx);
                if let Some(page) = page {
                    self.show_last_page(page);
                }
            }
            Err(e) => self.not_kept(ctx, up, e),
        }
    }

    /// Saves the project as a split project: a folder of small files for version
    /// control (desktop only).
    pub(super) fn save_split(&mut self, ctx: &egui::Context) {
        let Some(path) = self.io.pick_save_in(io::projects_folder().as_deref(), &self.save_name(io::INDEX_EXT), (tr("OpenECraft split project"), io::INDEX_EXT)) else { return };
        let result = self.write_project_as(format!("{}.{}", openecraft_core::projects::without_ext(&path), io::INDEX_EXT));
        self.saved(ctx, result.map(Some));
    }

    /// File name suggested for saving with this extension: the one of the file, or
    /// one made from the project name.
    fn save_name(&self, ext: &str) -> String {
        match self.session.file_name.as_deref().map(io::short_name) {
            Some(name) => std::path::Path::new(name).with_extension(ext).display().to_string(),
            None => self.suggested_name(ext),
        }
    }

    /// Writes the project to a path the user chose; returns where it went (a split
    /// project chosen among other files gets a folder of its own).
    fn write_project_as(&mut self, path: String) -> Result<(String, usize), String> {
        let path = if io::is_split(&path) {
            openecraft_core::store::split_folder::place(std::path::Path::new(&path)).display().to_string()
        } else if openecraft_core::store::layout::is_manifest(std::path::Path::new(&path)) {
            openecraft_core::store::layout::place(std::path::Path::new(&path)).display().to_string()
        } else {
            path
        };
        // Chosen again as the place to save to: the original is kept as Save does.
        if self.session.file_name.as_deref() == Some(path.as_str()) {
            if let Some(from) = self.session.raised_from() {
                openecraft_core::store::keep_original(std::path::Path::new(&path), from)?;
            }
        }
        self.write_with_id(&path).map(|foreign| (path, foreign))
    }

    /// Writes the project to `path` ([`io::write_project`]) with the project ID it has there:
    /// saved as another file, a project of its own with a new ID; a project without one gets
    /// one with its first file. A failed write keeps the ID of before.
    fn write_with_id(&mut self, path: &str) -> Result<usize, String> {
        let before = self.session.id_for_save(path);
        let written = io::write_project(&self.io, path, &self.session.prj, &mut self.session.tracked, Some(&mut self.session.writer));
        if written.is_err() {
            self.session.take_project_id(before);
        }
        written
    }

    /// The project was saved to a file (none: the user cancelled). With files of a
    /// split project that another program changed meanwhile (git), the project is
    /// read again: it then holds their changes next to those just saved.
    pub(super) fn saved(&mut self, ctx: &egui::Context, result: Result<Option<(String, usize)>, String>) {
        match result {
            Ok(Some((path, foreign))) => {
                self.remember_recent(&path);
                let folder = openecraft_core::store::layout::is_manifest(std::path::Path::new(&path));
                let new = self.session.file_name.as_deref() != Some(path.as_str());
                self.session.file_name = Some(path.clone());
                // A file this session wrote first is no older project: nothing to ask or keep.
                if new {
                    self.session.agree_raise();
                }
                // Other copies of a folder may be edited from now on: this one creates its
                // objects as the computer's client number.
                self.session.work_on_copy();
                self.session.mark_saved();
                // A project folder takes every change from now on.
                self.session.attach_store();
                // Saved elsewhere: the folder kept in the browser is no longer the project's, its lock goes.
                if self.current == crate::projects::MAIN && !self.session.on_own_file_system() {
                    self.browser_read_only = false;
                    if let Some(browser) = &mut self.browser {
                        browser.close();
                    }
                }
                // Saved as another file (a download in the browser): Save no longer
                // writes back to the file or folder that was opened.
                self.web_target = None;
                self.web_saving = None;
                self.release_handles();
                // Saved locally: no longer a copy of the server project.
                if self.current == crate::projects::MAIN {
                    self.recovery = None;
                }
                if foreign == 0 {
                    self.notify_ok(ctx, tr_fmt!("Saved {}", io::short_name(&path)));
                    return;
                }
                if folder {
                    self.notify_warning(ctx, tr_fmt!("Saved {}. Another program changed files of the project meanwhile ({}): they were kept; open the project again to see them", io::short_name(&path), foreign));
                    return;
                }
                // The files of others are read in; the undo steps keep them.
                let names = self.session.tracked.as_ref().map(|t| t.foreign().clone()).unwrap_or_default();
                match openecraft_core::store::split_folder::open_tracked(std::path::Path::new(&path)) {
                    Ok((disk, _, tracked)) => {
                        self.session.take_over(&disk, &names, tracked);
                        self.editor.selection.clear();
                        self.editor.cancel();
                        self.find_ui.clear_results();
                        self.notify_ok(ctx, tr_fmt!("Saved {}. Another program changed files of the project meanwhile ({}): the project was read again with their changes", io::short_name(&path), foreign));
                    }
                    Err(e) => self.notify_error(ctx, tr_fmt!("Saved {}, but the changes of another program could not be read: {}", io::short_name(&path), e)),
                }
            }
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, tr_fmt!("Saving failed: {}", e)),
        }
    }

    /// Gives the project folder a new project ID (File › Project information, the
    /// question about a folder copied by hand).
    pub(super) fn new_project_id(&mut self, ctx: &egui::Context) {
        match self.session.new_project_id() {
            Ok(_) => self.notify_ok(ctx, tr("The project folder has a new project ID")),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// File › Copy project: the name of the copy and what it holds; the copy of the
    /// project the dialog was opened for is saved where the user chooses (downloaded in
    /// the browser), under a file name made from its name; the project stays open.
    pub(super) fn copy_project_window(&mut self, ctx: &egui::Context) {
        let Some((project, mut c)) = self.copy_project.take() else { return };
        // Its project was closed.
        if self.session_of(project).is_none() {
            return;
        }
        let (window, esc) = self.dialogs.window(ctx, tr("Copy project"), "copy_project", None);
        let mut open = !esc;
        let (mut copy, mut cancel) = (false, false);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Name of the copy"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut c.name, 260.0));
            });
            let problem = c.problem();
            if let Some(p) = &problem {
                ui.colored_label(crate::style::lock(), p);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tr("What the copy holds")).strong());
            for scope in openecraft_core::project_copy::Scope::ALL {
                ui.radio_value(&mut c.scope, scope, scope.title()).on_hover_text(scope.tip());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                copy = ui.add_enabled(problem.is_none(), egui::Button::new(tr("Copy…"))).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if copy {
            let path = if FileIo::can_save_in_place() {
                let ext = self.with_project(project, |app| app.project_ext());
                self.io.pick_save_in(io::projects_folder().as_deref(), &c.file_name(ext), (tr("OpenECraft project"), ext)).map(|p| io::with_ext(&p, ext))
            } else {
                None
            };
            if path.is_some() || !FileIo::can_save_in_place() {
                self.copy_with(ctx, project, &c, path);
            } else {
                self.copy_project = Some((project, c));
            }
        } else if open && !cancel {
            self.copy_project = Some((project, c));
        }
    }

    /// Runs `f` with the project `project` in front; the project in front before comes
    /// back after it.
    pub(super) fn with_project<R>(&mut self, project: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.current;
        self.activate(project);
        let r = f(self);
        self.activate(before);
        r
    }

    /// Writes the copy `c` of the project `project` (whichever is in front) to `path`
    /// ([`App::write_copy`]).
    pub(super) fn copy_with(&mut self, ctx: &egui::Context, project: u32, c: &CopyProject, path: Option<String>) {
        self.with_project(project, |app| app.write_copy(ctx, c, path));
    }

    /// Writes the copy `c` of the open project to `path` (a project folder or split project
    /// in a folder of its own), without one downloads it. Nothing is written over: not
    /// the open project's own file, nor any other.
    pub(super) fn write_copy(&mut self, ctx: &egui::Context, c: &CopyProject, path: Option<String>) {
        if !self.may_export(ctx) {
            return;
        }
        let copy = match c.copy(&self.session.prj) {
            Ok(copy) => copy,
            Err(e) => return self.notify_error(ctx, e),
        };
        let result = match path {
            Some(path) => {
                // As the command line and the project database write a copy: an archive with
                // a PDF of the reports of the plugins, the files beside a project folder kept.
                let opts = openecraft_core::archive::ArchiveOptions { date: openecraft_ui::io::today(), pdf: Some(openecraft_pdf::pdf::document_with), ..Default::default() };
                let reports = self.plugins.reports_of(&self.session.prj);
                let file = self.session.file_name.clone();
                let original = file.as_deref().map(|f| openecraft_core::project_copy::Original { path: std::path::Path::new(f), archive: None });
                openecraft_core::project_copy::write_at(&copy, original.as_ref(), c.scope, std::path::Path::new(&path), &opts, &reports).map(|p| Some(p.display().to_string()))
            }
            None => copy.checked_json().and_then(|json| self.io.save_as(&c.file_name(io::PROJECT_EXT), (tr("OpenECraft project"), io::PROJECT_EXT), &json)),
        };
        match result {
            Ok(Some(path)) => self.notify_ok(ctx, tr_fmt!("Copied the project to {}", io::short_name(&path))),
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, tr_fmt!("Copying failed: {}", e)),
        }
    }

    /// Asks, without stopping the work, whether a project folder copied by hand gets a
    /// project ID of its own.
    pub(super) fn copied_folder_window(&mut self, ctx: &egui::Context) {
        let Some(of) = self.session.copy_of() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Copied project folder"), "copied_folder", None);
        let mut open = !esc;
        let (mut renew, mut keep) = (false, false);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr_fmt!("This project folder looks like a copy of {}. Give it a new project ID?", of));
            ui.label(egui::RichText::new(tr("A copy with a new ID is a project of its own; one that keeps the ID goes on as the same project.")).weak());
            ui.horizontal(|ui| {
                renew = ui.button(tr("Give new ID")).clicked();
                keep = ui.button(tr("Keep")).clicked();
            });
        });
        if renew {
            self.new_project_id(ctx);
        } else if keep {
            self.session.keep_project_id();
        } else if !open {
            self.session.dismiss_copy();
        }
    }

    pub(super) fn export(&mut self, ctx: &egui::Context, name: String, filter: (&str, &str), content: String) {
        self.export_bytes(ctx, name, filter, content.as_bytes());
    }

    /// Adds title blocks, report schemes, report definitions and plot frames of a form library (file or
    /// the company library of the parts server).
    fn import_forms(&mut self, ctx: &egui::Context, text: &str) {
        match openecraft_core::forms::FormLibrary::from_json(text) {
            Ok(lib) => match step(&mut self.session, "import_forms", |prj| Ok(openecraft_core::forms::merge(prj, lib))) {
                Ok(n) => {
                    self.notify(ctx, tr_fmt!("Imported {} title blocks, {} report schemes and {} report definitions", n.title_blocks, n.schemes, n.report_defs));
                    self.notify_shadowed(ctx, &n.shadowed);
                }
                Err(e) => self.notify_error(ctx, e),
            },
            Err(e) => self.notify_error(ctx, tr_fmt!("Not a title block file: {}", e)),
        }
    }

    /// Names the items an import left out because a standard of the project shadows them.
    fn notify_shadowed(&mut self, ctx: &egui::Context, shadowed: &[String]) {
        if !shadowed.is_empty() {
            self.notify_error(ctx, tr_fmt!("Not imported, as a standard of the project has them: {}", shadowed.join(", ")));
        }
    }

    pub(super) fn parts_actions(&mut self, ctx: &egui::Context, actions: Vec<PartsAction>) {
        for action in actions {
            match action {
                PartsAction::Import => self.io.open(ctx, Purpose::Parts),
                PartsAction::ImportModel(kind) => self.io.open(ctx, Purpose::Model(kind)),
                PartsAction::Export { name, filter, content } => self.save_bytes(ctx, name, filter, content.as_bytes()),
                PartsAction::SaveFile { name, data } => {
                    let ext = name.rsplit('.').next().filter(|e| *e != name).unwrap_or("bin").to_string();
                    self.save_bytes(ctx, name.clone(), (tr("File"), &ext), &data);
                }
                PartsAction::ImportMacros(text) => self.import_macros(ctx, &text),
                PartsAction::ImportForms(text) => self.import_forms(ctx, &text),
                PartsAction::Message(m) => self.notify(ctx, m),
                PartsAction::ResetDatabase => self.reset_parts_database(ctx),
            }
        }
    }

    /// Resets the parts database: a new empty parts folder, the one before kept (plan 3.10,
    /// decision 10); where no parts folder keeps it, the example catalog as before.
    pub(super) fn reset_parts_database(&mut self, ctx: &egui::Context) {
        let today = openecraft_ui::io::today();
        // A write of the autosave still under way goes into the folder before it is left.
        self.autosave.finish();
        match self.autosave.parts_folders().filter(|f| f.in_folder()) {
            Some(folders) => match folders.reset(&self.parts_db, &today) {
                Ok(dir) => self.notify(ctx, tr_fmt!("New empty parts database in {}; the one before stays in its parts folder", dir.display())),
                Err(why) => self.notify_failure(ctx, tr("The parts database could not be reset."), why),
            },
            None => {
                let before = self.parts_db.reset();
                self.notify(ctx, tr_fmt!("Parts database reset: {} parts dropped, {} example catalog parts restored", before, self.parts_db.len()));
            }
        }
    }

    /// Runs an exporter on the project (with its texts in `lang` if given) and saves
    /// the file. Exporters that take a page get the current one.
    /// Runs an export; exports with parameters beyond the page and the file name ask
    /// for them first.
    pub(super) fn run_exporter(&mut self, ctx: &egui::Context, e: &openecraft_api::Exporter, lang: Option<&str>) {
        if e.params.iter().any(|p| p.name != "page" && p.name != "file") {
            let page = self.session.prj.pages[self.session.page].name.clone();
            let harness = self.harness_ui.sel.clone().or_else(|| self.session.prj.harnesses.first().map(|h| h.tag.clone())).unwrap_or_default();
            let texts = e
                .params
                .iter()
                .map(|p| match p.name.as_ref() {
                    "page" => page.clone(),
                    "harness" => harness.clone(),
                    _ => String::new(),
                })
                .collect();
            self.export_form = Some((e.clone(), lang.map(String::from), texts));
            return;
        }
        self.run_exporter_with(ctx, e, lang, Map::new());
    }

    /// The window with the parameters of an export.
    pub(super) fn export_form_window(&mut self, ctx: &egui::Context) {
        let Some((e, lang, mut texts)) = self.export_form.take() else { return };
        let marking = marking_choices(&self.session.prj);
        let (window, esc) = self.dialogs.window(ctx, text(&e.title).to_string(), "export_parameters", None);
        let mut open = !esc;
        let mut run = false;
        let mut cancel = false;
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("export_params").num_columns(2).show(ui, |ui| {
                for (p, t) in e.params.iter().zip(texts.iter_mut()).filter(|(p, _)| p.name != "file") {
                    if let Some((label, choices)) = marking_param(&e, &p.name, &marking) {
                        ui.label(label).on_hover_text(text(&p.help));
                        marking_combo(ui, &p.name, choices, t);
                        ui.end_row();
                        continue;
                    }
                    let name = super::ribbon_ui::humanize(&p.name);
                    let name = if p.required { format!("{name} *") } else { name };
                    ui.label(name).on_hover_text(text(&p.help));
                    if p.kind == openecraft_api::params::Kind::Bool {
                        let mut on = t.trim() == "true";
                        if ui.checkbox(&mut on, "").changed() {
                            *t = on.to_string();
                        }
                    } else {
                        ui.add(egui::TextEdit::singleline(t).hint_text(text(&p.help)).desired_width(320.0));
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                run = icons::text_button(ui, Icon::Download, tr("Export…")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if run {
            match self.export_form_args(&e, lang.as_deref(), &texts) {
                Ok((name, args)) => {
                    self.start_export(ctx, &e, lang.as_deref(), name, args);
                    return;
                }
                Err(err) => self.notify_error(ctx, err),
            }
        }
        if open && !cancel {
            self.export_form = Some((e, lang, texts));
        }
    }

    /// Runs an export on another thread (with an analysis of its own, so that the
    /// editor goes on); the file is saved once it is ready.
    pub(super) fn run_exporter_with(&mut self, ctx: &egui::Context, e: &openecraft_api::Exporter, lang: Option<&str>, extra: Map<String, serde_json::Value>) {
        let (name, args) = self.export_args(e, lang, extra, true);
        self.start_export(ctx, e, lang, name, args);
    }

    /// File name and arguments of an export from the texts of its form; a page left
    /// empty there stays empty (all pages where the page is optional).
    fn export_form_args(&self, e: &openecraft_api::Exporter, lang: Option<&str>, texts: &[String]) -> Result<(String, Map<String, serde_json::Value>), String> {
        let params: Vec<openecraft_api::params::Param> = e.params.iter().filter(|p| p.name != "file").cloned().collect();
        let shown: Vec<String> = e.params.iter().zip(texts).filter(|(p, _)| p.name != "file").map(|(_, t)| t.clone()).collect();
        // A revision marking chosen in the form is given also when empty (the built-in style, the last released revision);
        // the other texts stay as typed (`=A1` is a designation).
        let marking = |p: &openecraft_api::params::Param| marks_revisions(e) && matches!(p.name.as_ref(), "style" | "since");
        let chosen: Vec<(String, String)> = params.iter().zip(&shown).filter(|(p, _)| marking(p)).filter_map(|(p, t)| Some((p.name.to_string(), t.strip_prefix(CHOSEN)?.to_string()))).collect();
        let shown: Vec<String> = params.iter().zip(shown).map(|(p, t)| if marking(p) { String::new() } else { t }).collect();
        let mut args = super::plugins_ui::form_args(&params, &shown)?;
        args.extend(chosen.into_iter().map(|(k, v)| (k, serde_json::Value::String(v))));
        Ok(self.export_args(e, lang, args, false))
    }

    fn start_export(&mut self, ctx: &egui::Context, e: &openecraft_api::Exporter, lang: Option<&str>, name: String, args: Map<String, serde_json::Value>) {
        if !self.may_export(ctx) {
            return;
        }
        let (title, extension) = (text(&e.title).to_string(), e.extension.clone());
        let mut snapshot = self.session.snapshot(&self.plugins);
        let (e, lang) = (e.clone(), lang.map(String::from));
        let label = tr_fmt!("Exporting {}", name);
        let (analysing, writing) = (tr("Analysing the project"), tr("Making the file"));
        self.jobs.push(Job::start_with(label, ctx, move |job| {
            // Cancelling takes effect at the steps; one step itself is not interrupted.
            job.progress(0.0, analysing);
            let out = match lang.as_deref() {
                Some(l) => {
                    if job.cancelled() {
                        return Done::Export { name, title, extension, out: Err(String::new()) };
                    }
                    export_in(&snapshot.prj, snapshot.reports.of(&snapshot.prj), &e, l, &args)
                }
                None => {
                    let an = snapshot.analyse();
                    if job.cancelled() {
                        return Done::Export { name, title, extension, out: Err(String::new()) };
                    }
                    job.progress(0.5, writing);
                    (e.run)(&snapshot.prj, &an, &Args(&args))
                }
            };
            Done::Export { name, title, extension, out: out.map(|o| (o.content.into_bytes(), o.changed)) }
        }));
    }

    /// Says which names an export had to change for its target, after the message of the
    /// saved file; the names are listed on hover.
    pub(super) fn notify_changed_names(&mut self, ctx: &egui::Context, changed: &[openecraft_api::Changed]) {
        if changed.is_empty() {
            return;
        }
        let detail = changed.iter().map(|c| format!("{} -> {}", c.from, c.to)).collect::<Vec<_>>().join("\n");
        let text = tr_fmt!("Names changed because the target does not accept them: {}", changed.len());
        self.post(ctx, Message { text, detail, level: crate::style::Level::Warning });
    }

    /// File name and content of an export, made at once; exporters that take a page get
    /// the current one.
    pub(super) fn exporter_output(&mut self, e: &openecraft_api::Exporter, lang: Option<&str>, extra: Map<String, serde_json::Value>) -> Result<(String, Vec<u8>), String> {
        self.plugins.may_export()?;
        if lang.is_none() {
            self.session.analysis_now(&self.plugins);
        }
        let (name, args) = self.export_args(e, lang, extra, true);
        let result = match lang {
            Some(l) => export_in(&self.session.prj, self.plugins.reports_of(&self.session.prj), e, l, &args),
            None => (e.run)(&self.session.prj, &self.session.analysis, &Args(&args)),
        };
        result.map(|out| (name, out.into_bytes()))
    }

    /// The finished exports and imports.
    pub(super) fn poll_jobs(&mut self, ctx: &egui::Context) {
        let mut i = 0;
        while i < self.jobs.len() {
            let Some(outcome) = self.jobs[i].take_outcome() else {
                i += 1;
                continue;
            };
            let job = self.jobs.remove(i);
            let done = match outcome {
                Outcome::Done(done) => Ok(done),
                Outcome::Cancelled => {
                    self.notify(ctx, tr_fmt!("{} cancelled", job.label));
                    continue;
                }
                Outcome::Failed(err) => Err(err),
            };
            match done {
                Ok(Done::Export { name, title, extension, out: Ok((out, changed)) }) => {
                    self.export_bytes(ctx, name, (&title, &extension), &out);
                    self.notify_changed_names(ctx, &changed);
                }
                Ok(Done::Export { out: Err(err), .. }) => self.notify_error(ctx, tr_fmt!("Export failed: {}", err)),
                Ok(Done::Model { name, model }) => self.model_read(ctx, &name, model),
                Ok(Done::Parts { list, merge, source, found }) => {
                    self.add_found(ctx, &found);
                    self.add_parts(ctx, list, merge, source);
                    if let Some(import) = &mut self.parts_import {
                        import.found = found;
                    }
                }
                Ok(Done::FloorPlan { level, name, sheets: Ok(sheets) }) => {
                    let msg = self.buildings_ui.floor.read(&mut self.session, &self.plugins, level, name, sheets);
                    self.notify(ctx, msg);
                }
                Ok(Done::FloorPlan { sheets: Err(e), .. }) => self.notify_error(ctx, tr_fmt!("Floor plan import failed: {}", e)),
                Ok(Done::RefDrawings(read)) => self.ref_drawings_read(ctx, read),
                Err(err) => self.notify_error(ctx, tr_fmt!("{} stopped with an error: {}", job.label, err)),
            }
        }
    }

    /// A model read for the part the parts pane asked it for: put into a part of the project as one undo step.
    pub(super) fn model_read(&mut self, ctx: &egui::Context, name: &str, model: Result<pe::Model, String>) {
        let (parts_ui, db) = (&mut self.parts_ui, &mut self.parts_db);
        let msg = match model.and_then(|m| step(&mut self.session, "assign_model", |prj| parts_ui.assign_model(name, m, db, prj))) {
            Ok(m) => m,
            Err(e) => tr_fmt!("Model import failed: {}", e),
        };
        self.notify(ctx, msg);
    }

    /// What runs on another thread, for the status bar.
    pub(super) fn jobs_running(&self) -> &[Job<Done>] {
        &self.jobs
    }

    /// File name and arguments of an export; exporters that take a page get the current
    /// one when `current_page` and none is given. The file name names the page exported.
    fn export_args(&self, e: &openecraft_api::Exporter, lang: Option<&str>, extra: Map<String, serde_json::Value>, current_page: bool) -> (String, Map<String, serde_json::Value>) {
        let takes = |n: &str| e.params.iter().any(|p| p.name == n);
        let mut args = extra;
        if current_page && takes("page") && !args.contains_key("page") {
            args.insert("page".into(), self.session.prj.pages[self.session.page].name.clone().into());
        }
        let base = openecraft_core::projects::file_stem(&self.session.prj.info.name);
        let page = args.get("page").filter(|_| takes("page")).map(|p| p.as_str().map_or_else(|| p.to_string(), String::from));
        let mut stem = if let Some(page) = page {
            format!("{base}_page_{page}")
        } else if e.extension == "csv" {
            format!("{base}_{}", e.name)
        } else {
            base
        };
        if let Some(l) = lang.filter(|l| *l != self.session.prj.languages.source) {
            stem = format!("{stem}_{l}");
        }
        let name = format!("{stem}.{}", e.extension);
        if takes("file") {
            args.insert("file".into(), name.clone().into());
        }
        (name, args)
    }

    /// File › Copy share link: the project in the address of this web editor, or of the
    /// public one where the editor is no web page (`openecraft_core::share`).
    pub(super) fn copy_share_link(&mut self, ctx: &egui::Context) {
        if !self.may_export(ctx) {
            return;
        }
        let editor = openecraft_ui::io::page_address().unwrap_or_else(|| openecraft_core::share::PUBLIC_EDITOR.to_string());
        let prj = &self.session.prj;
        let link = match openecraft_core::model::page_graphics::drawings_read(|| openecraft_core::share::link(&editor, prj)) {
            Ok(link) => link,
            Err(e) => return self.notify_error(ctx, tr_fmt!("Export failed: {}", e)),
        };
        let n = link.len();
        ctx.copy_text(link);
        if n > openecraft_core::share::LONG {
            self.notify_warning(ctx, tr_fmt!("Share link copied ({} characters). Many chats and forums cut addresses this long: send the project file instead.", n));
        } else {
            self.notify_ok(ctx, tr_fmt!("Share link copied ({} characters)", n));
        }
    }

    /// Opens the project of a share link: the code after `#project=` in the address of
    /// the web editor. Unsaved work of the last session is asked about first.
    pub fn open_shared(mut self, ctx: &egui::Context, code: Option<&str>) -> Self {
        match code.map(openecraft_core::share::project) {
            Some(Ok(prj)) => self.request_replace(ctx, Replace::Project(Box::new(prj), None)),
            Some(Err(e)) => self.notify_error(ctx, tr_fmt!("The project of the link could not be opened: {}", e)),
            None => {}
        }
        self
    }

    /// Whether the rights on the open project let something of it out (roadmap 4.11); a refusal is shown.
    pub(super) fn may_export(&mut self, ctx: &egui::Context) -> bool {
        match self.plugins.may_export() {
            Ok(()) => true,
            Err(e) => {
                self.notify_error(ctx, e);
                false
            }
        }
    }

    /// Writes a file made from the open project: every export of the editor ends here, checked against the rights.
    pub(super) fn export_bytes(&mut self, ctx: &egui::Context, name: String, filter: (&str, &str), content: &[u8]) {
        if self.may_export(ctx) {
            self.save_bytes(ctx, name, filter, content);
        }
    }

    /// Writes a file that is not of the open project: settings of the user, parts, a file of the vault.
    pub(super) fn save_bytes(&mut self, ctx: &egui::Context, name: String, filter: (&str, &str), content: &[u8]) {
        match self.io.save_bytes_as(&name, filter, content) {
            Ok(Some(path)) => self.notify_ok(ctx, tr_fmt!("Exported {}", io::short_name(&path))),
            Ok(None) => {}
            Err(e) => self.notify_error(ctx, tr_fmt!("Export failed: {}", e)),
        }
    }

    pub(super) fn export_dwg(&mut self, ctx: &egui::Context, name: String, content: Result<Vec<u8>, String>) {
        match content {
            Ok(dwg) => self.export_bytes(ctx, name, (tr("DWG drawing"), "dwg"), &dwg),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    fn import_plot_styles(&mut self, ctx: &egui::Context, bytes: &[u8]) {
        let shadowed = self.session.prj.refuse_shadowed("plot_style_table", openecraft_core::model::standards::ONE);
        let table = openecraft_core::plotstyle::parse(bytes).and_then(|table| shadowed.map(|()| table));
        match table.and_then(|table| {
            step(&mut self.session, "import_plot_styles", |prj| {
                prj.plot_table = Some(table);
                Ok(())
            })
        }) {
            Ok(()) => self.notify(ctx, tr("Plot style table taken over; the PDF and SVG exports use it")),
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Files dropped onto a window (`None`: the main window): the first project among
    /// them (a project file or folder, or the file of another program an importer reads)
    /// replaces the project of that window like one of the recent list, after the
    /// questions about unsaved changes and an older format. Without a project among them, a
    /// file only an import into the open project reads opens the import preview. Other files are named, and so
    /// is a window of panes of several projects, where no project is meant.
    pub(super) fn open_dropped(&mut self, ctx: &egui::Context, dropped: Vec<egui::DroppedFileHandle>, window: Option<u32>) {
        if dropped.is_empty() {
            return;
        }
        // A question waits for its answer: the action it is about stays.
        if self.discard.pending().is_some() || self.upgrade.pending().is_some() || !self.raised.is_empty() {
            return self.notify_error(ctx, tr("Answer the open question first, then drop the project again"));
        }
        let plugins = &self.plugins;
        let found = dropped.iter().find_map(|f| openecraft_core::projects::dropped_project(f.path(), |name| plugins.importer_for(io::short_name(name)).is_some()).map(|p| (p, f.clone())));
        let into = || dropped.iter().find(|f| self.imports_into(&f.path().display().to_string()));
        if let (None, Some(file)) = (&found, into()) {
            return self.drop_into_project(ctx, file.clone(), window);
        }
        let Some((path, file)) = found else {
            let names: Vec<String> = dropped.iter().map(|f| io::short_name(&f.path().display().to_string()).to_string()).collect();
            let browser = !openecraft_ui::io::has_file_system();
            let text = match (names.len() > 1, browser) {
                (false, false) => tr_fmt!("{} is not a project: drop a project file or folder to open it", names.join(", ")),
                (true, false) => tr_fmt!("{} are not projects: drop a project file or folder to open one", names.join(", ")),
                (false, true) => tr_fmt!("{} is not a project file: drop a project file (.oec, .oecz) to open it, a folder opens with File › Open", names.join(", ")),
                (true, true) => tr_fmt!("{} are not project files: drop a project file (.oec, .oecz) to open one, a folder opens with File › Open", names.join(", ")),
            };
            return self.notify_error(ctx, text);
        };
        let project = match self.dropped_onto(window) {
            Ok(project) => project,
            // A window closed meanwhile: what was dropped onto it goes with it.
            Err(false) => return,
            Err(true) => return self.notify_error(ctx, tr("This window shows panes of several projects: drop the project onto the main window or onto the window of a project")),
        };
        // The project of the window it was dropped onto comes to the front: the question
        // about unsaved changes and the project replaced are about it.
        self.bring_to_front(project);
        let viewport = window.map_or(egui::ViewportId::ROOT, crate::app::pane_windows_ui::viewport_id);
        ctx.send_viewport_cmd_to(viewport, egui::ViewportCommand::Focus);
        self.request_replace(ctx, Replace::Dropped(project, path.display().to_string(), file));
    }

    /// A file only an import into the open project reads, dropped onto a window (`None`: the
    /// main window): read for the import preview of the project of that window.
    fn drop_into_project(&mut self, ctx: &egui::Context, file: egui::DroppedFileHandle, window: Option<u32>) {
        let path = file.path().display().to_string();
        if self.closed {
            return self.notify_error(ctx, tr_fmt!("{} is imported into the open project: open or start a project first", io::short_name(&path)));
        }
        let project = match self.dropped_onto(window) {
            Ok(project) => project,
            Err(false) => return,
            Err(true) => return self.notify_error(ctx, tr("This window shows panes of several projects: drop the file onto the main window or onto the window of a project")),
        };
        self.bring_to_front(project);
        if let Err(e) = self.io.open_dropped(ctx, &path, file, Purpose::ImportInto) {
            self.notify_error(ctx, tr_fmt!("Cannot read {}: {}", io::short_name(&path), e));
        }
    }

    /// The project `project` in front, if it is open.
    pub(super) fn bring_to_front(&mut self, project: u32) {
        if self.session_of(project).is_some() {
            self.projects.front = project;
            self.activate(project);
        }
    }

    /// The project a file dropped onto `window` (`None`: the main window) replaces: of the
    /// main window the main project, of a window the project it shows. `Err(true)` for a
    /// window of panes of several projects, `Err(false)` for a window that is gone.
    fn dropped_onto(&self, window: Option<u32>) -> Result<u32, bool> {
        let Some(id) = window else { return Ok(crate::projects::MAIN) };
        let w = self.shell.windows.get(id).ok_or(false)?;
        if let Some(p) = w.project() {
            return Ok(p);
        }
        let shown: std::collections::BTreeSet<u32> = w.panes().into_iter().map(|p| self.projects.shown(&self.shell.windows, p)).collect();
        match shown.len() {
            1 => shown.into_iter().next().ok_or(true),
            _ => Err(true),
        }
    }

    /// Opens what was dropped onto the main window (`dropped`) or a window of panes, and the
    /// files read. While a project folder is read they wait for it, so that the last choice
    /// wins: an older read would replace what opened meanwhile.
    pub(super) fn take_opens(&mut self, ctx: &egui::Context, dropped: Vec<egui::DroppedFileHandle>) {
        if !dropped.is_empty() {
            self.window_drops.push((None, dropped));
        }
        if self.reading.is_some() {
            return;
        }
        for (window, dropped) in std::mem::take(&mut self.window_drops) {
            self.open_dropped(ctx, dropped, window);
        }
        self.poll_loaded(ctx);
    }

    pub(super) fn poll_loaded(&mut self, ctx: &egui::Context) {
        let Some(loaded) = self.io.poll() else { return };
        self.file_loaded(ctx, loaded);
    }

    /// The project folders on the browser's private file system: a folder opened replaces the
    /// main project (read-only when another tab holds it), and the writes of the open one count
    /// as saved once its worker made them. Never waits for the worker.
    pub(super) fn poll_browser_projects(&mut self, ctx: &egui::Context) {
        use crate::browser_projects::Event;
        if self.browser.as_ref().is_some_and(|b| b.opening()) {
            // The folder open now is closed when the next one opens: its last edits go there first.
            self.fold_projects();
        }
        let Some((event, failures)) = self.browser.as_mut().map(|b| (b.pump(), b.take_failures())) else { return };
        // The changes of a folder closed meanwhile that never reached the disk, a folder not removed.
        for failure in failures {
            self.notify_error(ctx, failure);
        }
        self.with_main(|app| {
            if app.session.poll_disk() {
                ctx.request_repaint();
            }
            match event {
                Some(Event::Opened(opened)) => app.browser_opened(ctx, *opened),
                Some(Event::Failed(why)) => app.notify_failure(ctx, tr("The project folder could not be opened in the browser."), why),
                None => {}
            }
        });
    }

    /// A folder of the browser's file system was read: it replaces the main project (in front).
    pub(super) fn browser_opened(&mut self, ctx: &egui::Context, opened: crate::browser_projects::Opened) {
        let name = io::short_name(&opened.manifest.display().to_string()).to_string();
        self.replace_project_in(Some(opened.fs), opened.read_only, opened.project, Some(opened.manifest.display().to_string()));
        if opened.read_only {
            self.notify_warning(ctx, tr_fmt!("{} is edited in another tab of the browser: it is shown read only here.", name));
        } else {
            // A copy, or changes of the folder open before, are saved once the worker made them.
            if let Some(mark) = opened.written {
                self.session.await_disk(mark);
            }
            self.notify_ok(ctx, tr_fmt!("Opened {}", name));
        }
    }

    /// A file read for `loaded.purpose`: opened, or imported into the open project as one undo step.
    pub(super) fn file_loaded(&mut self, ctx: &egui::Context, loaded: Loaded) {
        match loaded.purpose {
            Purpose::Project | Purpose::ProjectInWindow | Purpose::Dropped(_) => {
                let mut loaded = loaded;
                let new_window = loaded.purpose == Purpose::ProjectInWindow;
                self.open_loaded_project(ctx, &mut loaded, new_window);
                self.release_handles();
            }
            // Asked for like a template of the library: name, creator, date and parameters.
            Purpose::ProjectTemplate => match io::read_project(&loaded.name, &loaded.bytes) {
                Ok((t, _, _)) => self.ask_start(t),
                Err(e) => self.notify_failure(ctx, tr_fmt!("{} is not an OpenECraft project template.", io::short_name(&loaded.name)), e),
            },
            Purpose::Parts => self.import_parts(ctx, &loaded.name, &loaded.bytes),
            Purpose::Model(kind) => {
                // STEP, IGES and Parasolid files are tessellated on another thread.
                let (name, bytes) = (loaded.name.clone(), loaded.bytes.clone());
                let label = tr_fmt!("Reading {}", io::short_name(&name));
                self.jobs.push(Job::start(label, ctx, move || {
                    let model = pe::read_model(kind, &name, &bytes);
                    Done::Model { name, model }
                }));
            }
            Purpose::PlcTable => match step(&mut self.session, "import_plc_symbol_table", |prj| openecraft_core::plc::import_symbol_table(prj, &loaded.text())) {
                Ok(n) => self.notify(ctx, tr_fmt!("{} PLC function texts updated", n)),
                Err(e) => self.notify_error(ctx, tr_fmt!("Symbol table import failed: {}", e)),
            },
            Purpose::Symbols | Purpose::Macros if openecraft_edz::is_edz(&loaded.bytes) => {
                self.import_parts(ctx, &loaded.name, &loaded.bytes);
            }
            Purpose::Symbols if openecraft_core::symlib::ema::definitions::is_definitions_export(&openecraft_edz::decode_text(&loaded.bytes[..loaded.bytes.len().min(4096)])) => {
                self.import_eplan_definitions(ctx, &loaded);
            }
            Purpose::Symbols | Purpose::Macros if loaded.name.to_ascii_lowercase().ends_with(".ema") || openecraft_edz::is_macro(&loaded.bytes) => {
                self.import_ema(ctx, &loaded);
            }
            Purpose::Macros => self.import_macros(ctx, &loaded.text()),
            Purpose::Symbols if openecraft_kicad::kicad::is_kind(&loaded.text(), "kicad_symbol_lib") => self.import_kicad_symbols(ctx, &loaded),
            Purpose::Symbols => match openecraft_core::symlib::SymbolLibrary::from_json(&loaded.text()) {
                Ok(lib) => match step(&mut self.session, "import_symbols", |prj| Ok(openecraft_core::symlib::merge(&mut prj.symbols, lib))) {
                    Ok((added, replaced)) => {
                        self.symed.open = true;
                        self.notify(ctx, tr_fmt!("{} symbols added, {} replaced", added, replaced));
                    }
                    Err(e) => self.notify_error(ctx, e),
                },
                Err(e) => self.notify_error(ctx, tr_fmt!("Not a symbol library: {}", e)),
            },
            Purpose::Forms => self.import_forms(ctx, &loaded.text()),
            Purpose::ImportProject => self.import_project(ctx, &loaded),
            Purpose::ImportInto => self.import_into_loaded(ctx, &loaded),
            Purpose::Drawing => self.import_drawing(ctx, &loaded),
            Purpose::RefDrawing(target) => self.ref_drawing_file(ctx, target, &loaded),
            Purpose::KicadBoard => self.import_kicad_board(ctx, &loaded),
            Purpose::FloorPlan(level) => {
                // Large scans take a moment.
                let (name, bytes) = (io::short_name(&loaded.name).to_string(), loaded.bytes.clone());
                let label = tr_fmt!("Reading {}", name);
                self.jobs.push(Job::start(label, ctx, move || {
                    let sheets = openecraft_scan::read(&name, &bytes);
                    Done::FloorPlan { level, name, sheets }
                }));
            }
            Purpose::Table(kind) => {
                let text = if openecraft_core::archive::is_archive(&loaded.bytes) { openecraft_core::xlsx::first_sheet_csv(&loaded.bytes) } else { Ok(loaded.text()) };
                match text {
                    Ok(text) => self.import_table(ctx, kind, &text),
                    Err(e) => self.notify_error(ctx, tr_fmt!("Table import failed: {}", e)),
                }
            }
            Purpose::Dictionary => match step(&mut self.session, "import_dictionary", |prj| translation::from_csv(prj, &loaded.text())) {
                Ok(n) => self.notify(ctx, tr_fmt!("{} translations imported", n)),
                Err(e) => self.notify_error(ctx, tr_fmt!("Import failed: {}", e)),
            },
            Purpose::OutputTarget => self.output_reports(ctx, &loaded),
            Purpose::Aml | Purpose::DeviceDescription => self.plc_file_loaded(ctx, loaded.purpose, &loaded.name, &loaded.text()),
            Purpose::Weather => self.weather_file_loaded(ctx, &loaded.name, &loaded.text()),
            Purpose::StructureTemplate => match structure::Structures::from_json(&loaded.text()) {
                Ok(file) => match super::structure_ui::structure_step(&mut self.session, &self.plugins, super::structure_ui::Step::MergeTemplate(Box::new(file))) {
                    Ok(text) => self.notify(ctx, text.unwrap_or_default()),
                    Err(e) => self.notify_error(ctx, e),
                },
                Err(e) => self.notify_error(ctx, e),
            },
            Purpose::Document => self.load_document(ctx, &loaded),
            Purpose::Image => self.load_image(ctx, &loaded),
            Purpose::FormImage | Purpose::Logo | Purpose::SymbolPicture => self.picture_loaded(ctx, &loaded),
            Purpose::SymbolImage => self.symbol_image_loaded(ctx, io::short_name(&loaded.name), &loaded.bytes),
            Purpose::PageTemplates => match openecraft_core::page_templates::Library::from_json(&loaded.text()) {
                Ok(lib) => match step(&mut self.session, "import_page_templates", |prj| Ok(openecraft_core::page_templates::merge(prj, lib))) {
                    Ok((n, shadowed)) => {
                        self.notify(ctx, tr_fmt!("Imported {} page templates", n));
                        self.notify_shadowed(ctx, &shadowed);
                    }
                    Err(e) => self.notify_error(ctx, e),
                },
                Err(e) => self.notify_error(ctx, tr_fmt!("Not a page template file: {}", e)),
            },
            Purpose::Compare => match io::read_project(&loaded.name, &loaded.bytes) {
                Ok((prj, _, _)) => self.compare_ui.set_file(io::short_name(&loaded.name), prj),
                Err(e) => self.notify_error(ctx, e),
            },
            Purpose::ChangeRequests => match step(&mut self.session, "import_change_requests", |prj| openecraft_core::review::import_requests(prj, &loaded.text())) {
                Ok((added, updated)) => self.notify(ctx, tr_fmt!("{} change requests added, {} updated", added, updated)),
                Err(e) => self.notify_error(ctx, e),
            },
            Purpose::PdfComments => {
                let (user, date) = (self.user_name(), self.today());
                match step(&mut self.session, "import_pdf_comments", |prj| {
                    openecraft_pdf::pdf_comments::import(prj, &loaded.bytes, &user, &openecraft_core::settings::default_names(), &date)
                }) {
                    Ok(r) => {
                        self.editor.review_layer = true;
                        let mut msg = tr_fmt!("{} comments, {} replies and {} markups imported", r.comments, r.replies, r.markups);
                        if r.skipped > 0 {
                            msg = format!("{msg}\n{}", tr_fmt!("{} comments were imported before", r.skipped));
                        }
                        if r.outside > 0 {
                            msg = format!("{msg}\n{}", tr_fmt!("{} comments are on pages the project does not have", r.outside));
                        }
                        self.notify(ctx, msg);
                    }
                    Err(e) => self.notify_error(ctx, e),
                }
            }
            Purpose::Preplanning => self.import_preplanning(ctx, &loaded.bytes),
            Purpose::SettingsScheme => match step(&mut self.session, "import_settings", |prj| openecraft_core::settings_scheme::apply(prj, &loaded.text())) {
                Ok(parts) => self.notify(ctx, tr_fmt!("Settings taken over: {}", parts.iter().map(|p| tr(p)).collect::<Vec<_>>().join(", "))),
                Err(e) => self.notify_error(ctx, e),
            },
            Purpose::PlotStyles => self.import_plot_styles(ctx, &loaded.bytes),
            Purpose::CheckScheme => match crate::app::check_ui::check_step(&mut self.session, &self.plugins, crate::app::check_ui::Step::ApplyScheme(loaded.text())) {
                Ok(()) => self.notify(ctx, tr("Check scheme taken over")),
                Err(e) => self.notify_error(ctx, e),
            },
            Purpose::RuleSets => self.import_rule_sets(ctx, &loaded.text()),
            Purpose::PropertyLibrary => self.import_property_library(ctx, &loaded.text()),
            Purpose::Subproject => self.insert_subproject(ctx, &loaded),
            Purpose::Integration => self.integration_file_loaded(ctx, &loaded.name, &loaded.bytes),
            Purpose::Ribbon => self.import_ribbon(ctx, &loaded.text()),
            Purpose::Workspaces => self.import_layouts(ctx, &loaded.text()),
            Purpose::Favorites => match self.insert_center.import_favorites(&loaded.text()) {
                Ok(n) => self.notify(ctx, tr_fmt!("{} favorites added", n)),
                Err(e) => self.notify_error(ctx, tr_fmt!("Import failed: {}", e)),
            },
        }
    }

    /// The project file of another program replaces the open project: it is read by
    /// the importer for its file name and is not saved yet. An importer with
    /// parameters asks for them first.
    /// A bitmap chosen for an image of a title block or report form, the project's logo
    /// or the fallback image of a part picture of the symbol editor.
    fn picture_loaded(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = crate::io::short_name(&loaded.name).to_string();
        match openecraft_core::forms::picture(&name, &loaded.bytes) {
            Some(pic) if loaded.purpose == Purpose::Logo => {
                if let Err(e) = edit_copy(&mut self.session, "set_logo", |prj| {
                    prj.info.logo = Some(pic);
                    Ok(())
                }) {
                    self.notify_error(ctx, e);
                }
            }
            Some(pic) if loaded.purpose == Purpose::SymbolPicture => self.symbol_picture_loaded(ctx, pic.file),
            Some(pic) => self.forms_ui.picture_loaded(pic),
            None => self.notify(ctx, tr_fmt!("{} is not a PNG or JPEG image", name)),
        }
    }

    pub(super) fn import_project(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = io::short_name(&loaded.name);
        let Some(importer) = self.plugins.importer_for(name).cloned() else {
            return self.notify_error(ctx, tr_fmt!("No importer reads {}", name));
        };
        if importer.params.is_empty() {
            self.run_importer(ctx, &importer, name, &loaded.bytes, Map::new());
        } else {
            let texts = importer.params.iter().map(|_| String::new()).collect();
            // A file the importer cannot read says so when it is imported.
            let notes = importer.notes_of(&loaded.bytes).unwrap_or_default();
            self.import_form = Some(ImportForm { importer, name: name.to_string(), bytes: loaded.bytes.clone(), texts, notes });
        }
    }

    /// A file of another system read for the import preview: the import that reads it is
    /// chosen by its name; the preview shows what it would change before anything is imported.
    /// More than one import that reads it: the preview offers them, the first is read first.
    fn import_into_loaded(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = io::short_name(&loaded.name);
        let mergers: Vec<openecraft_api::Merger> = self.plugins.mergers_for(name).into_iter().cloned().collect();
        if !mergers.is_empty() {
            self.import_preview.set_file_of(mergers, name, loaded.bytes.clone());
        } else if self.reads_automationml(name) {
            self.import_preview.set_automationml(name, loaded.bytes.clone());
        } else {
            return self.notify_error(ctx, tr_fmt!("No import reads {}", name));
        }
        self.show_pane(Pane::Tool(ToolPane::ImportPreview));
    }

    fn reads_automationml(&self, name: &str) -> bool {
        name.to_lowercase().ends_with(".aml") && self.plugins.command("import_automationml").is_some()
    }

    /// Whether only an import into the open project reads the file of the name: no project
    /// importer does and it is no project file.
    pub(super) fn imports_into(&self, name: &str) -> bool {
        let name = io::short_name(name);
        !openecraft_core::projects::is_project_file(name) && self.plugins.importer_for(name).is_none() && (self.plugins.merger_for(name).is_some() || self.reads_automationml(name))
    }

    /// A file only an import into the open project reads, dropped or chosen in File › Open:
    /// the import preview shows it; without an open project it says that one is needed.
    fn open_into_project(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        if self.closed {
            return self.notify_error(ctx, tr_fmt!("{} is imported into the open project: open or start a project first", io::short_name(&loaded.name)));
        }
        self.import_into_loaded(ctx, loaded);
    }

    /// The window with the parameters of an import.
    pub(super) fn import_form_window(&mut self, ctx: &egui::Context) {
        let Some(ImportForm { importer, name, bytes, mut texts, notes }) = self.import_form.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, text(&importer.title).to_string(), "import_parameters", None);
        let mut open = !esc;
        let mut run = false;
        let mut cancel = false;
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(name.as_str());
            // What the importer says about the file: sentences, each with its details.
            for (i, note) in notes.iter().enumerate() {
                let mut lines = note.lines();
                ui.label(lines.next().unwrap_or_default());
                let details: Vec<&str> = lines.collect();
                if !details.is_empty() {
                    egui::ScrollArea::vertical().id_salt(("import_notes", i)).max_height(90.0).show(ui, |ui| {
                        for line in details {
                            ui.weak(line);
                        }
                    });
                }
            }
            if !notes.is_empty() {
                ui.separator();
            }
            for (p, t) in importer.params.iter().zip(texts.iter_mut()) {
                super::plugins_ui::param_row(ui, p, t);
            }
            ui.horizontal(|ui| {
                run = icons::text_button(ui, Icon::Download, tr("Import")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if run {
            match super::plugins_ui::form_args(&importer.params, &texts) {
                Ok(args) => return self.run_importer(ctx, &importer, &name, &bytes, args),
                Err(err) => self.notify_error(ctx, err),
            }
        }
        if open && !cancel {
            self.import_form = Some(ImportForm { importer, name, bytes, texts, notes });
        }
    }

    fn run_importer(&mut self, ctx: &egui::Context, importer: &openecraft_api::Importer, name: &str, bytes: &[u8], args: Map<String, serde_json::Value>) {
        match (importer.run)(bytes, &Args(&args)) {
            Ok(got) => {
                self.opened = None;
                self.replace_project(got.project, None);
                let note = if got.left_out.is_empty() { tr_fmt!("Imported {}", name) } else { tr_fmt!("Imported {}. Not imported: {}", name, got.left_out.join("; ")) };
                self.notify_ok(ctx, note);
            }
            Err(e) => self.notify_failure(ctx, tr_fmt!("{} could not be imported.", name), e),
        }
    }

    /// A project file or archive replaces the open project; the file of another
    /// program an importer reads is imported.
    pub(super) fn open_loaded_project(&mut self, ctx: &egui::Context, loaded: &mut Loaded, new_window: bool) {
        // A dropped project replaces the project of the window it landed on, also when an
        // upgrade is agreed to later in the main window; only the load of the dropped file
        // knows that project, so no other load (nor a failed read) takes it. A project chosen
        // in File › Open replaces the project in front now, also when another one comes to
        // the front while its folder is read.
        let target = match loaded.purpose {
            Purpose::Dropped(p) if !new_window => self.session_of(p).is_some().then_some(p),
            Purpose::Project => Some(self.current),
            _ => None,
        };
        if let Some(p) = target {
            self.bring_to_front(p);
        }
        if self.plugins.importer_for(io::short_name(&loaded.name)).is_some() {
            return self.import_project(ctx, loaded);
        }
        if self.imports_into(&loaded.name) {
            return self.open_into_project(ctx, loaded);
        }
        let manifest = openecraft_core::store::layout::is_manifest(std::path::Path::new(&loaded.name));
        let to_browser = if manifest && self.browser.is_some() { loaded.folder.take() } else { None };
        if let (Some(files), Some(browser)) = (to_browser, self.browser.as_mut()) {
            // A project folder picked in the browser is kept on its private file system and opened there.
            if let Err(e) = browser.copy_in(io::short_name(&loaded.name), files) {
                self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&loaded.name)), e);
            }
            return;
        }
        if manifest && self.browser.is_some() && !openecraft_ui::io::has_file_system() && openecraft_ui::io::can_open_folder() {
            self.pick_folder = Some((loaded.name.clone(), loaded.handle));
            return;
        }
        if let Some(files) = loaded.folder.take() {
            let opened = match loaded.handle {
                Some(handle) => io::open_folder_target(&loaded.name, files, handle).map(|(prj, conv, target)| (prj, conv, Some(target))),
                // Without a handle the browser cannot write the folder: saving downloads a project file.
                None => io::open_folder(&loaded.name, files).map(|(prj, conv)| (prj, conv, None)),
            };
            return match opened {
                Ok((prj, conv, target)) => {
                    let name = loaded.name.clone();
                    // A folder picked in the browser has no place beside it for a copy.
                    let keep = if target.is_some() { Keep::Overwrites } else { Keep::Stays };
                    let open = Box::new(move |app: &mut App, _: &egui::Context| {
                        app.opened = None;
                        app.replace_project(prj, None);
                        if target.is_some() {
                            app.session.file_name = Some(io::short_name(&name).to_string());
                            app.session.work_on_copy();
                            // A step of the open (links of PLC parts) stays unsaved.
                            if !app.session.can_undo() {
                                app.session.mark_saved();
                            }
                        }
                        app.web_target = target;
                    });
                    let note = Some(tr_fmt!("Opened {}", io::short_name(&loaded.name)));
                    self.ask_upgrade(ctx, Upgrade { name: loaded.name.clone(), conv, keep, question: String::new(), note, handle: loaded.handle, open, decline: |_| {} });
                }
                Err(e) => self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&loaded.name)), e),
            };
        }
        if io::is_split(&loaded.name) && !openecraft_ui::io::has_file_system() && openecraft_ui::io::can_open_folder() {
            self.pick_folder = Some((loaded.name.clone(), loaded.handle));
            return;
        }
        let then = AfterReading::Loaded { handle: loaded.handle, bytes: std::mem::take(&mut loaded.bytes), new_window, target };
        // A project folder is read beside the window: its files or its open cache.
        if io::reads_beside(&loaded.name) {
            return self.read_folder(ctx, loaded.name.clone(), then);
        }
        let AfterReading::Loaded { bytes, .. } = &then else { return };
        let result = io::open_project(&loaded.name, bytes);
        self.opened_project(ctx, loaded.name.clone(), then, result);
    }

    /// Reads the project folder of the manifest `name` beside the window (plan 3.27): the
    /// window shows that it is being read ([`App::reading_window`]) until
    /// [`App::poll_reading`] goes on as `then` says.
    pub(super) fn read_folder(&mut self, ctx: &egui::Context, name: String, then: AfterReading) {
        let path = name.clone();
        let job = Job::start(tr("Reading the project folder").to_string(), ctx, move || io::open_project(&path, &[]));
        self.reading = Some(Reading { job, name, then });
    }

    /// The project folder read beside the window, once it is read.
    pub(super) fn poll_reading(&mut self, ctx: &egui::Context) {
        let Some(result) = self.reading.as_ref().and_then(|reading| reading.job.take()) else { return };
        let Some(Reading { name, then, .. }) = self.reading.take() else { return };
        let result = result.and_then(|opened| opened);
        match then {
            AfterReading::Reopened { unsaved } => self.reopened_folder(ctx, name, unsaved, result),
            then => self.opened_project(ctx, name, then, result),
        }
    }

    /// Another project replaced the main one: the folder of the last session still being
    /// read again ([`App::reopen_folder`]) is not opened over it, so that the later choice
    /// of the start (File › Start, the project server, a share link) wins.
    pub(super) fn forget_reopen(&mut self) {
        if self.reading.as_ref().is_some_and(|r| matches!(r.then, AfterReading::Reopened { .. })) {
            self.reading = None;
        }
    }

    /// The folder of the last session is no longer read again: the copy restored from it
    /// is detached (Save asks for a new place), so that nothing writes it over the folder
    /// it was not compared with. Returns the folder and whether the copy has unsaved changes.
    fn drop_reopen(&mut self) -> Option<(String, bool)> {
        if !self.reading.as_ref().is_some_and(|r| matches!(r.then, AfterReading::Reopened { .. })) {
            return None;
        }
        let Some(Reading { name, then: AfterReading::Reopened { unsaved }, .. }) = self.reading.take() else { return None };
        self.session.file_name = None;
        self.session.attach_store();
        Some((name, unsaved))
    }

    /// The start opens another project ([`App::open_at_start`]): it does not wait for the
    /// folder of the last session read again ([`App::drop_reopen`]).
    pub(super) fn let_go_reopen(&mut self) {
        self.drop_reopen();
    }

    /// Stops waiting for the project folder being read (the window is to close and asks
    /// first, which a read on a share that stopped answering would hold up for ever): its
    /// result is not taken. The folder of the last session is let go of until the question
    /// is answered: a Cancel reads it again ([`App::resume_reopen`]), a close keeps it as the
    /// folder of the project for the next start ([`App::keep_reopen_folder`]).
    pub(super) fn stop_reading(&mut self, ctx: &egui::Context) {
        if let Some(reopen) = self.drop_reopen() {
            self.stopped_reopen = Some(reopen);
            return;
        }
        let Some(Reading { name, .. }) = self.reading.take() else { return };
        // Told, so that a close cancelled in the question leaves no open silently undone.
        self.notify_warning(ctx, tr_fmt!("{} was not opened: the read was stopped to close the window.", io::short_name(&name)));
    }

    /// The close that stopped reading the folder of the last session again was cancelled:
    /// it is read again.
    pub(super) fn resume_reopen(&mut self, ctx: &egui::Context) {
        let Some((path, unsaved)) = self.stopped_reopen.take() else { return };
        if self.session.file_name.is_none() {
            self.session.file_name = Some(path.clone());
            self.reopen_folder(ctx, path, unsaved);
        }
    }

    /// The window closes after reading the folder of the last session again was stopped:
    /// the project keeps the folder, so that the next start reads it again.
    pub(super) fn keep_reopen_folder(&mut self) {
        let Some((path, _)) = self.stopped_reopen.take() else { return };
        if self.session.file_name.is_none() {
            self.session.file_name = Some(path);
        }
    }

    /// Cancel in the window of the read: the open project stays. The folder of the last
    /// session read again is let go of, Save asks for a new place.
    pub(super) fn cancel_reading(&mut self, ctx: &egui::Context) {
        if let Some((path, _)) = self.drop_reopen() {
            self.notify_warning(ctx, tr_fmt!("{} was not read again; Save asks where to keep the project.", io::short_name(&path)));
        }
        self.reading = None;
    }

    /// As [`App::read_folder`], the read held until the sender returned sends (tests).
    #[cfg(test)]
    pub(super) fn read_folder_held(&mut self, ctx: &egui::Context, name: String, then: AfterReading) -> std::sync::mpsc::Sender<()> {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let path = name.clone();
        let job = Job::start("held".to_string(), ctx, move || {
            let _ = held.recv();
            io::open_project(&path, &[])
        });
        self.reading = Some(Reading { job, name, then });
        release
    }

    /// Waits for the project folder being read and goes on with it (tests).
    #[cfg(test)]
    pub(super) fn finish_reading(&mut self, ctx: &egui::Context) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.reading.is_some() {
            assert!(std::time::Instant::now() < end, "the project folder is not read");
            std::thread::sleep(std::time::Duration::from_millis(2));
            self.poll_reading(ctx);
        }
    }

    /// The project `name` was read (`result`) to open as `then` ([`AfterReading::Loaded`]) says.
    fn opened_project(&mut self, ctx: &egui::Context, name: String, then: AfterReading, result: Result<io::Opened, String>) {
        let AfterReading::Loaded { handle, bytes, new_window, target } = then else { return };
        let loaded_name = name;
        match result {
            Ok(io::Opened { project: prj, conversion: conv, archive: is_archive, tracked, changed }) => {
                let merged = io::changed_note(&prj, &changed);
                let format = conv.from;
                let keep = match handle {
                    Some(_) => Keep::Overwrites,
                    None if is_archive || !openecraft_ui::io::has_file_system() => Keep::Stays,
                    None => Keep::Backup(loaded_name.clone(), bytes),
                };
                // An archive is opened like a new project: saving writes a project file.
                // Opened in the browser with a handle, saving writes it back.
                let file = (!is_archive).then(|| loaded_name.clone());
                let name = loaded_name.clone();
                let open = Box::new(move |app: &mut App, ctx: &egui::Context| {
                    if let Some(p) = target {
                        app.bring_to_front(p);
                    }
                    app.opened = tracked;
                    if new_window {
                        app.open_project_window(prj, file);
                    } else {
                        app.replace_project(prj, file);
                        if let Some(handle) = handle {
                            app.session.file_name = Some(name);
                            app.web_target = Some(io::WebTarget::File { handle, archive: is_archive, format });
                        }
                    }
                    if let Some(merged) = merged {
                        app.notify_warning(ctx, merged);
                    }
                });
                let note = Some(tr_fmt!("Opened {}", io::short_name(&loaded_name)));
                self.ask_upgrade(ctx, Upgrade { name: loaded_name.clone(), conv, keep, question: String::new(), note, handle, open, decline: |_| {} });
            }
            Err(e) => self.notify_failure(ctx, tr_fmt!("{} could not be opened as an OpenECraft project.", io::short_name(&loaded_name)), e),
        }
    }

    /// Imports a parts file (CSV, JSON, BMEcat, EPLAN XML, EDZ or the ZIP package of an
    /// enclosure configurator) into the database; it is read on another thread.
    pub(super) fn import_parts(&mut self, ctx: &egui::Context, name: &str, data: &[u8]) {
        let bytes = data.to_vec();
        let path = name.to_owned();
        let mappings: Vec<_> = self.session.prj.symbols.iter().filter(|s| s.key.starts_with("user:eplan-lib:")).cloned().collect();
        let master = self.master_data.as_ref().map(|(_, m)| m.clone());
        self.jobs.push(Job::start(tr("Reading the parts file").to_string(), ctx, move || {
            let mut found = openecraft_edz::master_data::Found::default();
            let source = openecraft_edz::report::Source::read(&path, &bytes);
            // A reader that stops on a file is a failed import its dialog reports.
            let package = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if openecraft_edz::package::is_zip(&bytes) {
                    openecraft_edz::package::read(&bytes, Some(openecraft_step::parse_step_without))
                } else {
                    let mut guard = master.as_ref().and_then(|m| m.lock().ok());
                    let read = |mappings: &[openecraft_core::symlib::UserSymbol]| openecraft_edz::folder::read_with_library(std::path::Path::new(&path), &bytes, mappings);
                    openecraft_edz::master_data::read_with(&mappings, guard.as_deref_mut(), read).map(|(package, f)| {
                        found = f;
                        package
                    })
                }
            }))
            .unwrap_or_else(|panic| {
                let text = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                Err(format!("the reader stopped with an error: {text}"))
            });
            let merge = openecraft_edz::is_edz(&bytes) || openecraft_edz::package::is_zip(&bytes) || parts::is_eplan_xml(&openecraft_edz::decode_text(&bytes));
            Done::Parts { list: package.map(|package| package.parts), merge, source, found }
        }));
    }

    /// Adds the parts read from a parts file to the database; EPLAN data (`merge`)
    /// merged into the parts of the database and of the shipped catalogs they are
    /// ([`parts::merge`]). The dialog of the import tells what each part got.
    pub(super) fn add_parts(&mut self, ctx: &egui::Context, list: Result<Vec<parts::Part>, String>, merge: bool, source: openecraft_edz::report::Source) {
        use openecraft_edz::report::{PartFacts, Report};
        match list.and_then(|list| if list.is_empty() { Err("the file contains no parts".to_string()) } else { Ok(list) }) {
            Ok(list) => {
                let merged = if merge {
                    let shipped: Vec<parts::Part> = parts::bundled::all().unwrap_or_default().into_iter().flat_map(|b| b.parts).collect();
                    parts::merge::merge_imported(list, self.parts_db.iter().chain(&shipped))
                } else {
                    parts::merge::Merged { parts: list, ..Default::default() }
                };
                let list = merged.parts;
                let front_views = openecraft_core::symlib::front_views();
                let facts = list.iter().map(|p| PartFacts::of(p, source.kind, &front_views)).collect();
                // The database before, taken back when the project refuses the parts: both keep the same parts.
                let old = self.parts_db.clone();
                for p in &list {
                    self.parts_db.upsert(p.clone());
                }
                self.parts_db.sort();
                // A part the project has already takes what the import brings, as one undo step.
                let db = &self.parts_db;
                let refreshed = step(&mut self.session, "import_parts", |prj| {
                    for p in &list {
                        parts::refresh_in_project(prj, p);
                    }
                    parts::link_unassigned_plc_parts(prj, db, None);
                    prj.refresh_rail_mounts();
                    Ok(())
                });
                match refreshed {
                    Ok(()) => self.show_parts_import(ctx, Report { source, outcome: Ok(facts), merged: merged.merged }),
                    Err(e) => {
                        self.parts_db = old;
                        self.show_parts_import(ctx, Report::failed(source, e));
                    }
                }
            }
            Err(e) => self.show_parts_import(ctx, Report::failed(source, e)),
        }
    }

    /// Merges a macro library file into the macro library.
    pub(super) fn import_macros(&mut self, ctx: &egui::Context, text: &str) {
        match openecraft_core::macros::MacroLibrary::from_json(text) {
            Ok(lib) => {
                let n = self.macro_lib.merge(lib);
                self.notify(ctx, tr_fmt!("Imported {} macros", n));
            }
            Err(e) => self.notify_error(ctx, tr_fmt!("Not a macro file: {}", e)),
        }
    }

    /// The 2D window macro variants of an EPLAN file (.ema) as user symbols by the command `import_ema`, and their
    /// window macros in the macro library.
    fn import_ema(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let xml = openecraft_edz::decode_text(&loaded.bytes);
        // Read here for the macro library and the warnings; the command reads it again into the project.
        let mut variants = match openecraft_core::symlib::ema::decode_with_library(&xml, &self.session.prj.symbols) {
            Ok(variants) => variants,
            Err(e) => return self.notify_error(ctx, tr_fmt!("Not a symbol library: {}", e)),
        };
        // The symbols it only names, from the EPLAN master data.
        if let Some(found) = self.master_data_for(&variants) {
            self.add_found(ctx, &found);
            if !found.definitions.is_empty() {
                if let Ok(again) = openecraft_core::symlib::ema::decode_with_library(&xml, &self.session.prj.symbols) {
                    variants = again;
                }
            }
            if let Some(error) = found.error {
                self.notify_error(ctx, tr_fmt!("The EPLAN master data could not be read: {}", error));
            }
        }
        let ran = self.command_on("import_ema", tr("Drawing")).and_then(|()| super::plugins_ui::run_named(&mut self.session, &self.plugins, "import_ema", serde_json::json!({ "xml": xml })));
        let n = match ran {
            Ok(answer) => answer["added"].as_u64().unwrap_or_default(),
            Err(e) => return self.notify_error(ctx, e),
        };
        for m in variants.iter().filter_map(openecraft_core::macros::eplan_window) {
            match self.macro_lib.macros.iter_mut().find(|old| old.name == m.name) {
                Some(old) if old.clip.symbol_defs.is_empty() => old.clip.symbol_defs = m.clip.symbol_defs,
                None => self.macro_lib.upsert(m),
                _ => {}
            }
        }
        let issues = variants.iter().filter(|v| !v.warnings.is_empty()).count();
        self.symed.open = true;
        self.notify(ctx, tr_fmt!("Added {} symbols. {} variants have unresolved graphics or functions.", n, issues));
    }

    /// The definitions of the EPLAN symbols the project's parts could not map, from a project
    /// export or the export of a symbol library (`.esl`).
    fn import_eplan_definitions(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let args = serde_json::json!({ "xml": openecraft_edz::decode_text(&loaded.bytes) });
        let name = "import_eplan_symbol_definitions";
        match self.command_on(name, tr("Drawing")).and_then(|()| super::plugins_ui::run_named(&mut self.session, &self.plugins, name, args)) {
            Ok(answer) => {
                let count = |key: &str| answer[key].as_array().map_or(0, Vec::len);
                self.notify(ctx, tr_fmt!("{} EPLAN symbol definitions read, {} not in the file. Import the parts again to use them.", count("keys"), count("not_found")));
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// Whether the command `name` runs: refused, naming the `plugin` (its shown name), when that plugin is switched off.
    fn command_on(&self, name: &str, plugin: &str) -> Result<(), String> {
        self.plugins.command(name).map(|_| ()).ok_or_else(|| tr_fmt!("The plugin {} is switched off", plugin))
    }

    /// A DXF / DWG drawing becomes a new page after the current one.
    pub(super) fn import_drawing(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = io::short_name(&loaded.name);
        let description = name.rsplit_once('.').map(|x| x.0).unwrap_or(name).to_string();
        let is_dwg = openecraft_dwg::dwg::is_dwg(&loaded.bytes);
        let after = self.session.page;
        let command = if is_dwg { "import_dwg" } else { "import_dxf" };
        match step(&mut self.session, command, |prj| openecraft_dwg::dwg::import_drawing(prj, &loaded.bytes, &description, after, Default::default())) {
            Ok(r) => {
                self.goto_page(r.page, 0);
                let page = self.session.prj.pages[r.page].name.clone();
                let msg = match (is_dwg, r.skipped.is_empty()) {
                    (false, true) => tr_fmt!("DXF imported as page {}: {} drawing elements, {} texts", page, r.shapes, r.texts),
                    (false, false) => tr_fmt!("DXF imported as page {}: {} drawing elements, {} texts (not imported: {})", page, r.shapes, r.texts, r.skipped.join(", ")),
                    (true, true) => tr_fmt!("DWG imported as page {}: {} drawing elements, {} texts", page, r.shapes, r.texts),
                    (true, false) => tr_fmt!("DWG imported as page {}: {} drawing elements, {} texts (not imported: {})", page, r.shapes, r.texts, r.skipped.join(", ")),
                };
                self.notify(ctx, msg);
            }
            Err(e) if is_dwg => self.notify_error(ctx, tr_fmt!("DWG import failed: {}", e)),
            Err(e) => self.notify_error(ctx, tr_fmt!("DXF import failed: {}", e)),
        }
    }

    /// A KiCad symbol library as user symbols; the library is named after its file, as
    /// in KiCad.
    fn import_kicad_symbols(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let file = io::short_name(&loaded.name);
        let library = file.rsplit_once('.').map_or(file, |x| x.0);
        // Read here first, so that a file that is no symbol library is named as one.
        if let Err(e) = openecraft_kicad::kicad::sym::import(&loaded.text(), library) {
            return self.notify_error(ctx, tr_fmt!("Not a symbol library: {}", e));
        }
        let args = serde_json::json!({ "symbols": loaded.text(), "library": library });
        match self.command_on("import_kicad_symbols", tr("Integration")).and_then(|()| super::plugins_ui::run_named(&mut self.session, &self.plugins, "import_kicad_symbols", args)) {
            Ok(answer) => {
                let count = |key: &str| answer[key].as_u64().unwrap_or_default();
                self.symed.open = true;
                self.notify(ctx, tr_fmt!("{} symbols added, {} replaced", count("added"), count("replaced")));
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// The board of a KiCad netlist as a device on a new page after the current one.
    pub(super) fn import_kicad_board(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        // Run by position, after the current page: the command `import_kicad_board` names that page, and old files
        // repeat page names. It obeys the Integration plugin all the same.
        if let Err(e) = self.command_on("import_kicad_board", tr("Integration")) {
            return self.notify_error(ctx, e);
        }
        let opts = openecraft_kicad::kicad::board::Options { after: self.session.page, ..Default::default() };
        let netlist = openecraft_kicad::kicad::net::read(&loaded.text());
        match netlist.and_then(|netlist| step(&mut self.session, "import_kicad_board", |prj| openecraft_kicad::kicad::board::import(prj, &netlist, &opts))) {
            Ok(r) => {
                self.goto_page(r.page, 0);
                let page = self.session.prj.pages[r.page].name.clone();
                self.notify(ctx, tr_fmt!("KiCad board imported as device {} on page {}: {} connection points", r.tag, page, r.points));
            }
            Err(e) => self.notify_error(ctx, tr_fmt!("KiCad import failed: {}", e)),
        }
    }
}

/// Marks the text of a revision marking chosen in the export form ([`marking_combo`]); without it the export follows the
/// project.
const CHOSEN: &str = "=";

/// The revision styles and the revisions of the project, by name, for the export form.
fn marking_choices(prj: &openecraft_core::model::Project) -> [Vec<String>; 2] {
    let mut revisions: Vec<String> = Vec::new();
    for r in prj.revisions.iter().filter(|r| !r.name.is_empty()) {
        if !revisions.contains(&r.name) {
            revisions.push(r.name.clone());
        }
    }
    [prj.revision_marking.styles.iter().map(|s| s.name.clone()).filter(|n| !n.is_empty()).collect(), revisions]
}

/// The label and the choices of the parameter `name` of the export `e` when it is one of its revision marking
/// (`style`, `since` of `openecraft_core::exporters`).
fn marking_param<'a>(e: &openecraft_api::Exporter, name: &str, choices: &'a [Vec<String>; 2]) -> Option<(&'static str, (&'static str, &'a [String]))> {
    match name {
        "style" if marks_revisions(e) => Some((tr("Revision style"), (tr("Built-in style"), &choices[0]))),
        "since" if marks_revisions(e) => Some((tr("Marks since"), (tr("Last released revision"), &choices[1]))),
        _ => None,
    }
}

/// Whether the export `e` takes a revision marking of its own (`style` and `since`).
fn marks_revisions(e: &openecraft_api::Exporter) -> bool {
    e.params.iter().any(|p| p.name == "style") && e.params.iter().any(|p| p.name == "since")
}

/// A revision marking of an export: as in the project (empty text), the default (`CHOSEN` alone) or a name.
fn marking_combo(ui: &mut egui::Ui, id: &str, (default, names): (&str, &[String]), t: &mut String) {
    let shown = match t.strip_prefix(CHOSEN) {
        None => tr("As in the project").to_string(),
        Some("") => default.to_string(),
        Some(name) => name.to_string(),
    };
    egui::ComboBox::from_id_salt(("export_marking", id)).selected_text(shown).width(320.0).show_ui(ui, |ui| {
        if ui.selectable_label(t.is_empty(), tr("As in the project")).clicked() {
            t.clear();
        }
        if ui.selectable_label(t.as_str() == CHOSEN, default).clicked() {
            *t = CHOSEN.to_string();
        }
        for name in names {
            let value = format!("{CHOSEN}{name}");
            if ui.selectable_label(*t == value, name).clicked() {
                *t = value;
            }
        }
    });
}

#[cfg(test)]
mod tests;
