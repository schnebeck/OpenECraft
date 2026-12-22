//! The projects of the server in their folders (`openecraft_core::collab::folders`): the
//! rows of the tree shown, which folders are open, the search across all of them, and the
//! requests that change the folders.

use super::{Remote, Reply};
use openecraft_client::decode;
use openecraft_core::collab::folders::{ancestors, parent, valid_folder};
use openecraft_core::collab::ProjectSummary;
use openecraft_i18n::tr_fmt;
use std::collections::BTreeSet;

/// How the tree of the projects is shown.
#[derive(Clone, Debug, Default)]
pub struct FolderView {
    /// The folders shown open.
    pub open: BTreeSet<String>,
    /// Shows the projects whose name, title or folder holds it, in all folders, open.
    pub filter: String,
    /// A folder being named.
    pub edit: Option<FolderEdit>,
}

/// A new folder in `parent`, or the folder `from` renamed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderEdit {
    pub parent: String,
    pub from: Option<String>,
    pub name: String,
}

/// A row of the tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// A folder `depth` levels down (0: at the top) with the number of projects in it and its folders.
    Folder { path: String, depth: usize, open: bool, projects: usize },
    /// The project of the list at `index`.
    Project { index: usize, depth: usize },
}

/// The rows of the tree: in each folder its folders, then its projects, each by name. A
/// `filter` shows the projects whose name, title or folder holds it (ignoring case) with the
/// folders above them, all open.
pub fn rows(folders: &[String], projects: &[ProjectSummary], open: &BTreeSet<String>, filter: &str) -> Vec<Row> {
    let all: BTreeSet<&str> = folders.iter().map(String::as_str).chain(projects.iter().map(|p| p.folder.as_str())).filter(|f| valid_folder(f)).flat_map(ancestors).collect();
    let f = filter.trim().to_lowercase();
    let shown: Vec<bool> = projects
        .iter()
        .map(|p| f.is_empty() || [p.name.as_str(), p.title.as_str(), folder_of(p)].iter().any(|t| t.to_lowercase().contains(&f)))
        .collect();
    let holds = |folder: &str, only_shown: bool| projects.iter().zip(&shown).filter(|(p, s)| (**s || !only_shown) && openecraft_core::collab::folders::within(folder_of(p), folder)).count();
    let mut out = Vec::new();
    let show = |path: &str| {
        let visible = f.is_empty() || path.to_lowercase().contains(&f) || holds(path, true) > 0;
        visible.then(|| (!f.is_empty() || open.contains(path), holds(path, false)))
    };
    emit(&mut out, "", 0, &all, projects, &shown, &show);
    out
}

/// The folder of a project; one the server should not have sent counts as the top level.
fn folder_of(p: &ProjectSummary) -> &str {
    if valid_folder(&p.folder) {
        p.folder.as_str()
    } else {
        ""
    }
}

/// The rows of the folder `at` and below, `depth` levels down; `show` tells whether a folder
/// is shown, open, and how many projects it holds.
fn emit(
    out: &mut Vec<Row>,
    at: &str,
    depth: usize,
    all: &BTreeSet<&str>,
    projects: &[ProjectSummary],
    shown: &[bool],
    show: &dyn Fn(&str) -> Option<(bool, usize)>,
) {
    let mut children: Vec<&str> = all.iter().copied().filter(|f| parent(f) == at).collect();
    children.sort_by_key(|f| (f.to_lowercase(), f.to_string()));
    for child in children {
        let Some((open, count)) = show(child) else { continue };
        out.push(Row::Folder { path: child.to_string(), depth, open, projects: count });
        if open {
            emit(out, child, depth + 1, all, projects, shown, show);
        }
    }
    let mut here: Vec<usize> = (0..projects.len()).filter(|&i| shown[i] && folder_of(&projects[i]) == at).collect();
    here.sort_by_key(|&i| (projects[i].name.to_lowercase(), projects[i].name.clone()));
    out.extend(here.into_iter().map(|index| Row::Project { index, depth }));
}

impl Remote {
    /// Creates the folder `path` on the server (with the folders above it).
    pub fn create_folder(&mut self, path: &str) {
        let req = self.endpoint().create_folder(path);
        self.send(req, tr_fmt!("Creating the folder {}…", path), |r| Reply::Organized(decode(r)));
    }

    /// Renames the folder `from` to `to` (also into another folder) with what it holds.
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        let req = self.endpoint().rename_folder(from, to);
        self.send(req, tr_fmt!("Renaming the folder {}…", from), |r| Reply::Organized(decode(r)));
    }

    /// Deletes the folder `path`, which holds no project.
    pub fn delete_folder(&mut self, path: &str) {
        let req = self.endpoint().delete_folder(path);
        self.send(req, tr_fmt!("Deleting the folder {}…", path), |r| Reply::Organized(decode(r)));
    }

    /// Moves the project `name` to the folder `folder` (`""`: the top level).
    pub fn move_project(&mut self, name: &str, folder: &str) {
        let req = self.endpoint().move_project(name, folder);
        self.send(req, tr_fmt!("Moving {}…", name), |r| Reply::Organized(decode(r)));
    }
}

#[cfg(test)]
mod tests;
