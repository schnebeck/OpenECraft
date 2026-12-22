//! The history of the library items of a project folder (roadmap 3.13 PR 3) and the sync of
//! its library from another folder (PR 4): the tools `library_history` and `sync_library`,
//! defined in `openecraft_api::builtin::library` with the editor's host, which answers alike
//! (`openecraft_core::store::{history, library_sync}`). The items with their hashes are the
//! command `list_library_items` of the plugin `library`. `export_symbol_file` writes a symbol
//! of the project as a shipped symbol file (roadmap 3.32 PR 2). The tool `project_history` (roadmap
//! 3.15) queries the operations kept in the history of the folder
//! (`openecraft_api::builtin::history`). `apply_library_files` reads the library files another
//! program changed back as one undo step (roadmap 3.5 PR 3, `openecraft_core::store::library_watch`).

use super::{Args, Tool};
use crate::session::Session;
use openecraft_api::builtin::history::{self, QUERY};
use openecraft_api::builtin::library::{FILES, HISTORY, SYNC};
use openecraft_api::params::{optional, param, Kind};
use openecraft_core::parts::FnKind;
use openecraft_core::symbols::Category;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub static TOOLS: &[Tool] = &[
    Tool { name: HISTORY.name, help: HISTORY.help, params: HISTORY.params, needs_project: true, run: library_history },
    Tool { name: SYNC.name, help: SYNC.help, params: SYNC.params, needs_project: true, run: sync_library },
    Tool { name: FILES.name, help: FILES.help, params: FILES.params, needs_project: true, run: apply_library_files },
    Tool { name: QUERY.name, help: QUERY.help, params: QUERY.params, needs_project: true, run: project_history },
    Tool {
        name: "export_symbol_file",
        help: tr_const!("Saves a symbol of the project as a shipped symbol file: the file a project folder writes for it, in the folder of its standard below the library folder of the shipped symbols (crates/openecraft-model/library of a checkout)"),
        params: &[
            param("key", Kind::Str, tr_const!("Key of the symbol in the project")),
            param("folder", Kind::Str, tr_const!("Library folder of the shipped symbols; the file goes to <folder>/<standard>/symbol/")),
            optional("standard", Kind::Str, tr_const!("Standard of the drawing: iec, nfpa, ch or general (default: general)")),
            optional("shipped_key", Kind::Str, tr_const!("Key of the shipped symbol (default: the key without user:, in lowercase)")),
            optional("category", Kind::Str, tr_const!("Category of the Insert center, e.g. coils, contacts, loads or fluid (default: that of the symbol)")),
            optional("function_kind", Kind::Str, tr_const!("Function kind for parts and function templates, e.g. Coil, No or Motor3 (default: that of the symbol or of the built-in symbol it copies)")),
        ],
        needs_project: true,
        run: export_symbol_file,
    },
];

/// [`QUERY`] on the folder of the open project; `unsaved` tells of changes the history lacks yet.
fn project_history(s: &mut Session, a: &Args) -> Result<Value, String> {
    s.project()?;
    let dir = s.folder().ok_or_else(|| tr("The project is not in a project folder and keeps no history of its operations."))?;
    let mut answer = history::query(&openecraft_core::fsys::Native, &dir, a)?;
    answer["unsaved"] = json!(s.unsaved());
    Ok(answer)
}

fn export_symbol_file(s: &mut Session, a: &Args) -> Result<Value, String> {
    let category = match a.str("category").map(str::trim).filter(|c| !c.is_empty()) {
        Some(name) => Some(serde_json::from_value::<Category>(Value::String(name.into())).map_err(|_| {
            let names: Vec<String> = Category::ALL.iter().filter_map(|c| serde_json::to_value(c).ok()?.as_str().map(str::to_string)).collect();
            tr_fmt!("Unknown category {} (categories: {})", name, names.join(", "))
        })?),
        None => None,
    };
    let function_kind = match a.str("function_kind").map(str::trim).filter(|k| !k.is_empty()) {
        Some(name) => Some(serde_json::from_value::<FnKind>(Value::String(name.into())).map_err(|_| {
            let names: Vec<String> = FnKind::ALL.iter().filter_map(|k| serde_json::to_value(k).ok()?.as_str().map(str::to_string)).collect();
            tr_fmt!("Unknown function kind {} (kinds: {})", name, names.join(", "))
        })?),
        None => None,
    };
    let standard = a.str("standard").map(str::trim).filter(|s| !s.is_empty()).unwrap_or("general");
    let symbol = openecraft_core::symlib::shipped_symbol(s.project()?, a.req("key"), a.str("shipped_key"), standard, category, function_kind)?;
    let (rel, bytes) = openecraft_core::storage::library::shipped_symbol_file(&symbol, standard)?;
    let path = std::path::Path::new(a.req("folder")).join(&rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| tr_fmt!("Cannot write {}: {}", dir.display(), openecraft_i18n::io_error(&e)))?;
    }
    std::fs::write(&path, &bytes).map_err(|e| tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e)))?;
    Ok(json!({ "path": path.display().to_string(), "file": rel, "standard": standard }))
}

/// [`FILES`]: every library file of the folder read and hashed, those another program changed
/// made one undo step `library_files`.
fn apply_library_files(s: &mut Session, _: &Args) -> Result<Value, String> {
    use openecraft_core::store::library_watch;
    s.project()?;
    let manifest = s.path.clone().filter(|p| openecraft_core::store::layout::is_manifest(p) && p.is_file()).ok_or_else(|| tr("The project is not in a project folder and has no library files."))?;
    let fs = openecraft_core::fsys::native();
    let changes = library_watch::Watch::default().scan_all(&fs, &manifest);
    let before = s.project()?.clone();
    let looked = library_watch::take_changes(&fs, &manifest, &before, &changes, |next| {
        if openecraft_core::engine::diff(&before, &next).is_empty() {
            return Ok(false);
        }
        super::edit_copy(s, library_watch::LIBRARY_FILES, |prj| {
            *prj = next;
            Ok(())
        })
        .map(|()| true)
    });
    Ok(openecraft_api::builtin::library::files_answer(&looked))
}

fn library_history(s: &mut Session, a: &Args) -> Result<Value, String> {
    openecraft_api::builtin::library::history(s.project()?, s.library_history().as_ref(), a)
}

fn sync_library(s: &mut Session, a: &Args) -> Result<Value, String> {
    let folder = s.folder();
    let outcome = openecraft_api::builtin::library::sync(&openecraft_core::fsys::Native, s.project()?, folder.as_deref(), a)?;
    if let Some((next, notes)) = outcome.taken {
        // The notes before the take: the write of the folder that follows the tool records them.
        s.writer.note_sync(notes);
        let made = super::edit_copy(s, SYNC.name, |prj| {
            *prj = next;
            Ok(())
        });
        if made.is_err() {
            s.writer.note_sync(Vec::new());
        }
        made?;
    }
    Ok(outcome.answer)
}

#[cfg(test)]
mod tests;
