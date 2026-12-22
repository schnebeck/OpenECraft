//! The library files of the project folder changed by another program, read back as one undo
//! step (roadmap 3.5 PR 1, `openecraft_core::store::library_watch`).

use super::Session;
use openecraft_core::engine::{Op, Origin};
use openecraft_core::store::library_watch;

pub use library_watch::{LibraryFiles, LIBRARY_FILES};

impl Session {
    /// Looks at the library files of the project folder and reads those another program
    /// changed, added or removed into the project as one undo step [`LIBRARY_FILES`]; none when
    /// nothing changed. Nothing while the project is in no folder or an edit is open. The last
    /// change wins: a file changed after an edit of its item in the editor replaces it, and an
    /// undo brings the edit back.
    pub fn poll_library(&mut self) -> Option<LibraryFiles> {
        self.look_at_library(Origin::Editor, false)
    }

    /// [`Session::poll_library`] on request (roadmap 3.5 PR 3): every library file is read and
    /// hashed, also one whose size and times did not change; the step is made with `origin`.
    pub fn check_library(&mut self, origin: Origin) -> Option<LibraryFiles> {
        self.look_at_library(origin, true)
    }

    fn look_at_library(&mut self, origin: Origin, all: bool) -> Option<LibraryFiles> {
        let manifest = self.stored_at.clone()?;
        if self.stored.is_none() || self.lost || self.has_open_ops() {
            return None;
        }
        let fs = self.file_system();
        let changes = if all { self.library_watch.scan_all(&fs, &manifest) } else { self.library_watch.scan(&fs, &manifest) };
        if changes.is_empty() {
            return all.then(LibraryFiles::default);
        }
        let prj = self.prj.clone();
        let out = library_watch::take_changes(&fs, &manifest, &prj, &changes, |mut next| {
            next.follow_library_ids(&prj);
            let ops = openecraft_core::engine::diff(&prj, &next);
            if ops.is_empty() {
                return Ok(false);
            }
            self.edit_ops(origin, LIBRARY_FILES, ops.into_iter().map(Op::Typed).collect()).map(|()| true).map_err(|e| e.to_string())
        });
        (all || !out.is_empty()).then_some(out)
    }
}

#[cfg(test)]
mod tests;
