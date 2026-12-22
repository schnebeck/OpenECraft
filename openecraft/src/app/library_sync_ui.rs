use super::App;
use openecraft_i18n::{tr, tr_fmt};
pub(crate) use openecraft_panes::app::library_sync_ui::*;

/// Seconds between two looks at the library files of the project folder.
const LIBRARY_POLL: f64 = 2.0;

impl App {
    /// Looks at the library files of the project folder every [`LIBRARY_POLL`] seconds and
    /// reads those another program changed back as one undo step (roadmap 3.5). Not for a
    /// folder on the app's own file system (the browser's): only the app writes there.
    pub(super) fn watch_library(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.library_master_due) && openecraft_ui::io::has_file_system() {
            self.look_at_library_master(ctx);
        }
        if self.session.on_own_file_system() || !self.session.saves_per_operation() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(LIBRARY_POLL));
        let now = ctx.input(|i| i.time);
        if (now - self.library_polled).abs() < LIBRARY_POLL {
            return;
        }
        self.library_polled = now;
        let Some(seen) = self.session.poll_library() else { return };
        self.tell_library_files(ctx, seen);
    }

    /// Check library files: every library file of the project folder read and hashed, those
    /// another program changed applied as one undo step (roadmap 3.5 PR 3).
    pub(super) fn check_library_files(&mut self, ctx: &egui::Context) {
        match self.session.check_library(openecraft_core::engine::Origin::Editor) {
            Some(seen) if seen.is_empty() => self.notify_ok(ctx, tr("No library file was changed by another program")),
            Some(seen) => self.tell_library_files(ctx, seen),
            None => self.notify_warning(ctx, tr("The library files cannot be checked now: the project is not in a project folder, or an edit is open")),
        }
    }

    fn tell_library_files(&mut self, ctx: &egui::Context, seen: openecraft_session::session::LibraryFiles) {
        if !seen.applied.is_empty() {
            self.session.refresh_analysis(&self.plugins);
            self.notify_ok(ctx, tr_fmt!("Library files changed by another program were applied ({}): {}", seen.applied.len(), seen.applied.join(", ")));
        }
        for invalid in seen.invalid {
            self.notify_warning(ctx, invalid);
        }
    }

    /// The master library of General of the project just opened (roadmap 3.5 PR 2): its items
    /// newer than the project's are offered in the dialog of the sync, with their diff; nothing
    /// is taken without it. A master that cannot be read is told, not asked again. Only a master
    /// this user trusted is read; another one is asked for ([`MasterTrust`]).
    fn look_at_library_master(&mut self, ctx: &egui::Context) {
        self.library_masters.asking = None;
        let Some(master) = self.library_masters.may_read(self.session.prj.standards.master(openecraft_core::model::standards::GENERAL)) else { return };
        // shortcut: read on the editor's thread, a master on a slow share holds the frame; a job when that hurts.
        match self.read_library_master(ctx, &master) {
            Ok(dialog) if dialog.has_newer() => {
                self.notify_ok(ctx, tr("The master library has newer library items: check them before you synchronize"));
                self.library_sync = LibrarySyncUi { dialog: Some(dialog), error: None };
            }
            Ok(_) => {}
            Err(e) => self.notify_warning(ctx, tr_fmt!("The master library could not be read: {}", e)),
        }
    }

    /// Synchronize library…: shows the plan of the sync from the master library of the project,
    /// else from a folder the user picks (also with Other folder… of the dialog: `pick`).
    /// A master this user has not trusted yet is asked for first.
    pub(super) fn start_library_sync(&mut self, ctx: &egui::Context, pick: bool) {
        let named = self.session.prj.standards.master(openecraft_core::model::standards::GENERAL).filter(|_| !pick);
        let master = self.library_masters.may_read(named);
        if master.is_none() && named.is_some() {
            return;
        }
        let from_master = master.is_some();
        let Some(folder) = master.or_else(openecraft_ui::io::pick_folder) else { return };
        let read = if from_master { self.read_library_master(ctx, &folder) } else { SyncDialog::read(openecraft_core::fsys::native(), &mut self.session, std::path::Path::new(&folder)) };
        match read {
            Ok(dialog) => {
                self.library_sync.dialog = Some(dialog);
                self.library_sync.error = None;
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// The plan of a sync from the master library `master`; when the project follows it
    /// (`set_library_follow`, roadmap 3.8) its newer items are taken first, as one undo step.
    fn read_library_master(&mut self, ctx: &egui::Context, master: &str) -> Result<SyncDialog, String> {
        let fs = openecraft_core::fsys::native();
        if !self.session.prj.standards.follows(openecraft_core::model::standards::GENERAL) {
            return SyncDialog::read(fs, &mut self.session, std::path::Path::new(master));
        }
        let (n, dialog) = follow(fs, &mut self.session, std::path::Path::new(master))?;
        if n > 0 {
            self.session.refresh_analysis(&self.plugins);
            self.notify_ok(ctx, tr_fmt!("{} library items taken from the master library the project follows", n));
        }
        Ok(dialog)
    }

    /// The question for a master library this user has not trusted yet: Check trusts the
    /// folder and compares the project with it.
    fn library_master_window(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.library_masters.asking.clone() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Master library"), "library_master", None);
        let mut open = !esc;
        let mut check = false;
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr_fmt!("The project names the master library {}, which this computer has not read for you yet. It is read only when you check it, and from then on when a project names it.", folder));
            check = ui.button(tr("Check master library")).clicked();
        });
        if check {
            self.library_masters.trust(&folder);
            self.start_library_sync(ctx, false);
        } else if !open {
            self.library_masters.asking = None;
        }
    }

    /// The dialog of the sync while it has a plan.
    pub(super) fn library_sync_window(&mut self, ctx: &egui::Context) {
        self.library_master_window(ctx);
        if self.library_sync.dialog.is_none() {
            return;
        }
        let (window, esc) = self.dialogs.window(ctx, tr("Synchronize library"), "library_sync", None);
        let mut open = !esc;
        let mut action = None;
        window.open(&mut open).default_size([820.0, 520.0]).resizable(true).show(ctx, |ui| {
            action = library_sync_body(&mut self.library_sync, ui);
        });
        match action {
            Some(Action::Apply) => {
                let Some(dialog) = self.library_sync.dialog.as_mut() else { return };
                match dialog.apply(&mut self.session) {
                    Ok(n) => {
                        self.library_sync = LibrarySyncUi::default();
                        self.session.refresh_analysis(&self.plugins);
                        self.notify_ok(ctx, tr_fmt!("{} library items synchronized", n));
                    }
                    Err(e) => self.library_sync.error = Some(e),
                }
            }
            Some(Action::Choose) => self.start_library_sync(ctx, true),
            Some(Action::Close) => open = false,
            None => {}
        }
        if !open {
            self.library_sync = LibrarySyncUi::default();
        }
    }
}
