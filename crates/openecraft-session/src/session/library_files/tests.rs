use super::*;
use crate::session::FoldTimes;
use openecraft_core::fsys::{Fs, MemoryFs};
use openecraft_core::model::symlib::UserSymbol;
use openecraft_core::model::Project;
use openecraft_core::sample::demo_project;
use openecraft_core::store::{ProjectFolderStore, ProjectStore};
use std::path::{Path, PathBuf};

/// A project folder with the symbol `user:x` on a file system in memory, folded at every commit.
fn folder_on(fs: &Fs) -> (Session, PathBuf) {
    let manifest = PathBuf::from("/projects/plant/plant.oecproj");
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolderStore::create_in(fs, &manifest, &prj).unwrap();
    let loaded = ProjectFolderStore::open_in(fs, &manifest).unwrap().load().unwrap();
    let mut s = Session::new(Project::default(), None);
    s.replace_in(Some(fs.clone()), loaded.project, Some(manifest.display().to_string()), None);
    s.set_fold_times(FoldTimes { idle: std::time::Duration::ZERO, longest: std::time::Duration::ZERO });
    (s, manifest)
}

fn symbol_file(fs: &Fs, manifest: &Path) -> PathBuf {
    let dir = manifest.parent().unwrap().join("library/general/symbol");
    let mut stack = vec![dir];
    while let Some(at) = stack.pop() {
        for e in fs.list(&at).unwrap() {
            if e.stat.is_dir {
                stack.push(e.path);
            } else if String::from_utf8_lossy(&fs.read(&e.path).unwrap()).contains("\"user:x\"") {
                return e.path;
            }
        }
    }
    panic!("no file of user:x");
}

fn edit_name(fs: &Fs, path: &Path, name: &str) {
    let mut envelope: serde_json::Value = serde_json::from_slice(&fs.read(path).unwrap()).unwrap();
    envelope["item"]["name"] = serde_json::json!(name);
    fs.write(path, &serde_json::to_vec_pretty(&envelope).unwrap()).unwrap();
}

fn name(s: &Session) -> Option<String> {
    s.prj.symbols.iter().find(|x| x.key == "user:x").map(|x| x.name.clone())
}

#[test]
fn an_item_file_edited_elsewhere_changes_the_project_as_one_undo_step() {
    let fs: Fs = MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    assert_eq!(s.poll_library(), None);
    let path = symbol_file(&fs, &manifest);
    edit_name(&fs, &path, "Edited");
    let seen = s.poll_library().unwrap();
    assert_eq!(seen, LibraryFiles { applied: vec!["symbol:user:x".into()], invalid: vec![] });
    assert_eq!(name(&s).as_deref(), Some("Edited"));
    assert_eq!(s.history.log().entries().last().map(|e| e.txn.command.as_str()), Some(LIBRARY_FILES));
    assert_eq!(s.poll_library(), None, "applied once");
    // Undo restores the item, and the fold that writes it back is no change of another program.
    s.undo();
    s.commit(true);
    assert_eq!(name(&s).as_deref(), Some("X"));
    assert!(String::from_utf8_lossy(&fs.read(&path).unwrap()).contains("\"X\""));
    assert_eq!(s.poll_library(), None);
    assert_eq!(s.take_store_foreign(), 0);
}

#[test]
fn an_edit_in_the_editor_does_not_come_back_from_its_files() {
    let fs: Fs = MemoryFs::shared();
    let (mut s, _manifest) = folder_on(&fs);
    assert_eq!(s.poll_library(), None);
    s.edit_typed(Origin::Editor, "rename", |prj| {
        let mut next = prj.clone();
        next.symbols.iter_mut().find(|x| x.key == "user:x").unwrap().name = "Mine".into();
        Ok(openecraft_core::engine::diff(prj, &next))
    })
    .unwrap();
    s.commit(true);
    assert_eq!(s.poll_library(), None);
    assert_eq!(name(&s).as_deref(), Some("Mine"));
}

#[test]
fn an_invalid_file_is_reported_and_changes_nothing() {
    let fs: Fs = MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.poll_library();
    let path = symbol_file(&fs, &manifest);
    fs.write(&path, b"{ not json").unwrap();
    let seen = s.poll_library().unwrap();
    assert!(seen.applied.is_empty() && seen.invalid.len() == 1, "{seen:?}");
    assert_eq!(name(&s).as_deref(), Some("X"));
    assert!(!s.can_undo());
    assert_eq!(s.poll_library(), None, "reported once");
    // The file stays as the other program left it, also through a fold.
    s.edit_typed(Origin::Editor, "rename", |prj| {
        let mut next = prj.clone();
        next.info.name = "Other".into();
        Ok(openecraft_core::engine::diff(prj, &next))
    })
    .unwrap();
    s.commit(true);
    assert_eq!(fs.read(&path).unwrap(), b"{ not json");
}

#[test]
fn a_removed_item_file_removes_the_item_until_undone() {
    let fs: Fs = MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    s.poll_library();
    fs.remove_file(&symbol_file(&fs, &manifest)).unwrap();
    let seen = s.poll_library().unwrap();
    assert_eq!(seen.applied, vec!["symbol:user:x".to_string()]);
    assert_eq!(name(&s), None);
    s.undo();
    s.commit(true);
    assert_eq!(name(&s).as_deref(), Some("X"));
    assert_eq!(s.poll_library(), None);
    symbol_file(&fs, &manifest);
}

#[test]
fn the_check_on_request_reads_every_file_as_a_step_of_its_origin() {
    let fs: Fs = MemoryFs::shared();
    let (mut s, manifest) = folder_on(&fs);
    assert_eq!(s.check_library(Origin::Mcp), Some(LibraryFiles::default()), "nothing changed");
    edit_name(&fs, &symbol_file(&fs, &manifest), "Edited");
    let seen = s.check_library(Origin::Mcp).unwrap();
    assert_eq!(seen.applied, vec!["symbol:user:x".to_string()]);
    assert_eq!(name(&s).as_deref(), Some("Edited"));
    let last = s.history.log().entries().last().map(|e| (e.txn.command.clone(), e.txn.origin));
    assert_eq!(last, Some((LIBRARY_FILES.to_string(), Origin::Mcp)));
    assert_eq!(s.check_library(Origin::Mcp), Some(LibraryFiles::default()), "applied once");
    assert_eq!(s.poll_library(), None, "nor seen by the next look");
    let mut loose = Session::new(Project::default(), None);
    assert_eq!(loose.check_library(Origin::Mcp), None, "no folder");
}
