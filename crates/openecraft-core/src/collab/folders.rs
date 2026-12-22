//! The folders of a project server: a tree of names shared by all its users, in which each
//! project has its place (none: the top level). A folder is named by its path, the names from
//! the top down joined by `/` (`Customers/Customer A`). Folders change neither a project nor a
//! right: the rights stay on the project names, and moving a project keeps its name.

use super::{project_path, API_PREFIX};
use serde::{Deserialize, Serialize};

/// Joins the names of a folder path.
pub const SEPARATOR: char = '/';
/// The deepest a folder may lie.
pub const MAX_DEPTH: usize = 16;
/// The longest name of a folder, in characters.
pub const MAX_NAME: usize = 64;

/// The folders of a server, also the empty ones (`GET /api/v1/folders`, and the answer of
/// every change of them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderList {
    pub folders: Vec<String>,
}

/// A folder created with the folders above it (`POST /api/v1/folders`) or an empty one deleted
/// (`POST /api/v1/folders/delete`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderRequest {
    pub path: String,
}

/// A folder renamed or moved into another one with all it holds (`POST /api/v1/folders/rename`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderRename {
    pub from: String,
    pub to: String,
}

/// The folder a project moves to, empty for the top level (`PUT /api/v1/projects/{name}/folder`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectMove {
    pub folder: String,
}

/// Path of the folders, `/api/v1/folders`.
pub fn folders_path() -> String {
    format!("{API_PREFIX}/folders")
}

/// Path of the folder of a project, e.g. `/api/v1/projects/Plant%201/folder`.
pub fn folder_path(name: &str) -> String {
    format!("{}/folder", project_path(name))
}

/// A name of a folder: not empty, without spaces around it, without `/` and control characters,
/// at most [`MAX_NAME`] characters.
pub fn valid_folder_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.chars().count() <= MAX_NAME && !name.chars().any(|c| c == SEPARATOR || c.is_control())
}

/// The path of a folder: valid names, at most [`MAX_DEPTH`] deep. The top level (`""`) is no folder.
pub fn valid_folder(path: &str) -> bool {
    !path.is_empty() && path.split(SEPARATOR).count() <= MAX_DEPTH && path.split(SEPARATOR).all(valid_folder_name)
}

/// The folder `path` lies in, `""` for one at the top level.
pub fn parent(path: &str) -> &str {
    path.rsplit_once(SEPARATOR).map_or("", |(parent, _)| parent)
}

/// The name of the folder `path` (its last part).
pub fn folder_name(path: &str) -> &str {
    path.rsplit_once(SEPARATOR).map_or(path, |(_, name)| name)
}

/// The folder `name` in `parent` (`""`: at the top level).
pub fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}{SEPARATOR}{name}")
    }
}

/// How deep `path` lies: 1 at the top level, 0 for the top level itself.
pub fn depth(path: &str) -> usize {
    if path.is_empty() {
        0
    } else {
        path.split(SEPARATOR).count()
    }
}

/// `path` is `folder` or lies in it; everything lies in the top level (`""`).
pub fn within(path: &str, folder: &str) -> bool {
    folder.is_empty() || path == folder || path.strip_prefix(folder).is_some_and(|rest| rest.starts_with(SEPARATOR))
}

/// Where `path` goes when the folder `from` is renamed to `to`: `None` if it does not lie in it.
pub fn moved(path: &str, from: &str, to: &str) -> Option<String> {
    if from.is_empty() || !within(path, from) {
        return None;
    }
    Some(format!("{to}{}", &path[from.len()..]))
}

/// The folders above `path` and `path` itself, from the top down (none for the top level).
pub fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices(SEPARATOR).map(move |(i, _)| &path[..i]).chain((!path.is_empty()).then_some(path))
}

#[cfg(test)]
mod tests;
