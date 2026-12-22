//! The folders of the server (`openecraft_core::collab::folders`) and the folder of each
//! project, kept in `folders.json` in the data directory. Every folder above another one or
//! above a project is kept too; a project not listed lies at the top level.

use openecraft_core::collab::folders::{ancestors, moved, valid_folder, within};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The name of the file of the folders in the data directory.
pub const FILE: &str = "folders.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
    pub folders: BTreeSet<String>,
    /// The folder of each project not at the top level.
    pub projects: BTreeMap<String, String>,
}

/// Why a change of the folders is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderError {
    Invalid(String),
    NotFound(String),
    Exists(String),
    /// A folder would move into itself.
    IntoItself(String),
    /// The folder still holds projects.
    NotEmpty(String, usize),
}

impl std::fmt::Display for FolderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FolderError::Invalid(p) => write!(f, "'{p}' is not a valid folder"),
            FolderError::NotFound(p) => write!(f, "folder '{p}' not found"),
            FolderError::Exists(p) => write!(f, "folder '{p}' already exists"),
            FolderError::IntoItself(p) => write!(f, "folder '{p}' cannot be moved into itself"),
            FolderError::NotEmpty(p, n) => write!(f, "folder '{p}' holds {n} projects: move them out first"),
        }
    }
}

impl Folders {
    /// Read from the file of earlier versions or by hand: the folders above every folder and
    /// project are added, projects not on the server (`exists`) and invalid folders dropped.
    pub fn tidy(mut self, exists: impl Fn(&str) -> bool) -> Folders {
        self.projects.retain(|name, folder| exists(name) && valid_folder(folder));
        let kept = self.folders.iter().filter(|f| valid_folder(f)).chain(self.projects.values());
        let folders = kept.flat_map(|f| ancestors(f)).map(String::from).collect();
        Folders { folders, projects: self.projects }
    }

    /// The folders, top down and sorted by name.
    pub fn list(&self) -> Vec<String> {
        self.folders.iter().cloned().collect()
    }

    /// The folder of project `name`, `""` at the top level.
    pub fn of(&self, name: &str) -> &str {
        self.projects.get(name).map_or("", String::as_str)
    }

    /// Adds the folder `path` with the folders above it.
    pub fn create(&mut self, path: &str) -> Result<(), FolderError> {
        if !valid_folder(path) {
            return Err(FolderError::Invalid(path.into()));
        }
        if self.folders.contains(path) {
            return Err(FolderError::Exists(path.into()));
        }
        self.folders.extend(ancestors(path).map(String::from));
        Ok(())
    }

    /// Renames the folder `from` to `to` (also into another folder), with the folders and
    /// projects in it.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), FolderError> {
        if !self.folders.contains(from) {
            return Err(FolderError::NotFound(from.into()));
        }
        if !valid_folder(to) {
            return Err(FolderError::Invalid(to.into()));
        }
        if within(to, from) {
            return Err(FolderError::IntoItself(from.into()));
        }
        if self.folders.contains(to) {
            return Err(FolderError::Exists(to.into()));
        }
        let folders = std::mem::take(&mut self.folders);
        self.folders = folders.iter().map(|f| moved(f, from, to).unwrap_or_else(|| f.clone())).collect();
        // A deeper path can exceed the depth: what does not fit is refused as a whole.
        if self.folders.iter().any(|f| !valid_folder(f)) {
            self.folders = folders;
            return Err(FolderError::Invalid(to.into()));
        }
        self.folders.extend(ancestors(to).map(String::from));
        for folder in self.projects.values_mut() {
            if let Some(to) = moved(folder, from, to) {
                *folder = to;
            }
        }
        Ok(())
    }

    /// Deletes the folder `path` with the folders in it, if none of them holds a project.
    pub fn delete(&mut self, path: &str) -> Result<(), FolderError> {
        if !self.folders.contains(path) {
            return Err(FolderError::NotFound(path.into()));
        }
        let held = self.projects.values().filter(|f| within(f, path)).count();
        if held > 0 {
            return Err(FolderError::NotEmpty(path.into(), held));
        }
        self.folders.retain(|f| !within(f, path));
        Ok(())
    }

    /// Moves project `name` to the folder `to` (`""`: the top level), which must exist.
    pub fn place(&mut self, name: &str, to: &str) -> Result<(), FolderError> {
        if to.is_empty() {
            self.projects.remove(name);
            return Ok(());
        }
        if !self.folders.contains(to) {
            return Err(FolderError::NotFound(to.into()));
        }
        self.projects.insert(name.into(), to.into());
        Ok(())
    }

    /// Project `name` is gone.
    pub fn forget(&mut self, name: &str) -> bool {
        self.projects.remove(name).is_some()
    }
}

#[cfg(test)]
mod tests;
