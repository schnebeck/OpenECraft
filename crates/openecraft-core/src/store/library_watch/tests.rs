use super::*;
use crate::fsys::MemoryFs;
use crate::model::symlib::UserSymbol;
use crate::sample::demo_project;
use crate::store::layout::ProjectFolderStore;
use crate::store::{Changeset, ProjectStore};
use std::sync::Arc;

fn with_symbol() -> Project {
    let mut prj = demo_project();
    prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    prj
}

/// A project folder with the symbol `user:x` on a file system in memory, read as the editor reads it.
fn folder(at: &str) -> (Fs, PathBuf, Project) {
    let fs: Fs = Arc::new(MemoryFs::new());
    let manifest = PathBuf::from(format!("/{at}/plant.oecproj"));
    ProjectFolderStore::create_in(&fs, &manifest, &with_symbol()).unwrap();
    let prj = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
    (fs, manifest, prj)
}

/// The path of the file of the symbol `key` in the folder.
fn symbol_file(fs: &Fs, manifest: &Path, key: &str) -> PathBuf {
    let dir = manifest.parent().unwrap();
    super::super::layout::walk_listed(&**fs, &dir.join("library/general/symbol"))
        .into_iter()
        .map(|(p, _)| p)
        .find(|p| library::item_of_file(&super::super::layout::rel_path(dir, p), &fs.read(p).unwrap()).is_some_and(|i| i.key == key))
        .unwrap()
}

/// The file of `key` with its name set to `name`, as a text editor saves it.
fn rename_in_file(fs: &Fs, manifest: &Path, key: &str, name: &str) -> PathBuf {
    let path = symbol_file(fs, manifest, key);
    let mut envelope: serde_json::Value = serde_json::from_slice(&fs.read(&path).unwrap()).unwrap();
    envelope["item"]["name"] = serde_json::json!(name);
    fs.write(&path, &serde_json::to_vec_pretty(&envelope).unwrap()).unwrap();
    path
}

fn name(prj: &Project, key: &str) -> Option<String> {
    prj.symbols.iter().find(|s| s.key == key).map(|s| s.name.clone())
}

#[test]
fn a_file_changed_by_another_program_is_read_into_the_project_once() {
    let (fs, manifest, prj) = folder("changed");
    let mut watch = Watch::default();
    assert!(watch.scan(&fs, &manifest).is_empty(), "the files as read are no change");
    rename_in_file(&fs, &manifest, "user:x", "Edited");
    let changes = watch.scan(&fs, &manifest);
    assert_eq!((changes.changed.len(), changes.removed.len()), (1, 0));
    let applied = apply(&prj, &changes);
    assert!(applied.invalid.is_empty(), "{:?}", applied.invalid);
    assert_eq!(applied.items, vec!["symbol:user:x".to_string()]);
    let next = applied.project.unwrap();
    assert_eq!(name(&next, "user:x").as_deref(), Some("Edited"));
    assert_eq!(next.symbols.len(), prj.symbols.len(), "nothing else changed");
    see(&fs, &manifest, &applied.taken, false);
    assert!(watch.scan(&fs, &manifest).is_empty(), "seen once applied");
    // A new watch (another session of the process) finds nothing either.
    assert!(Watch::default().scan(&fs, &manifest).is_empty());
}

#[test]
fn a_file_whose_stamp_holds_is_not_read_again() {
    let at = std::time::UNIX_EPOCH + Duration::from_secs(1_000);
    let stat = Stat { len: 10, modified: Some(at), ..Stat::default() };
    let resolution = Duration::from_millis(1);
    let held = Stamp::new(&stat, "h".into(), Some(at + Duration::from_secs(5)));
    assert!(unchanged(None, Some(&held), &stat, resolution), "the first look after an open reads no file the open read");
    let racy = Stamp::new(&stat, "h".into(), Some(at));
    assert!(!unchanged(None, Some(&racy), &stat, resolution), "a stamp taken in the step of the file's time");
    let longer = Stat { len: 11, ..stat };
    assert!(!unchanged(None, Some(&held), &longer, resolution));
    assert!(unchanged(Some(&longer), Some(&held), &longer, resolution), "as at the last look");
    assert!(!unchanged(None, None, &stat, resolution));
}

#[test]
fn what_a_save_of_the_process_writes_is_no_change() {
    let (fs, manifest, prj) = folder("own");
    let mut watch = Watch::default();
    watch.scan(&fs, &manifest);
    let mut next = prj.clone();
    next.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "Saved".into();
    next.symbols.push(UserSymbol { key: "user:y".into(), name: "Y".into(), ..Default::default() });
    let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
    store.load().unwrap();
    store.commit_with(&Changeset::between(Some(&prj), &next).unwrap(), None).unwrap();
    assert!(watch.scan(&fs, &manifest).is_empty());
}

#[test]
fn a_file_that_is_no_library_item_is_reported_and_not_applied() {
    let (fs, manifest, prj) = folder("invalid");
    let mut watch = Watch::default();
    watch.scan(&fs, &manifest);
    fs.write(&symbol_file(&fs, &manifest, "user:x"), b"{ \"half\": ").unwrap();
    let applied = apply(&prj, &watch.scan(&fs, &manifest));
    assert!(applied.project.is_none() && applied.items.is_empty());
    assert_eq!(applied.invalid.len(), 1);
    assert!(applied.invalid[0].contains("library/general/symbol/"), "{}", applied.invalid[0]);
    assert!(watch.scan(&fs, &manifest).is_empty(), "reported once, until it changes again");
}

#[test]
fn a_valid_file_is_applied_beside_an_invalid_one() {
    let (fs, manifest, prj) = folder("mixed");
    let path = rename_in_file(&fs, &manifest, "user:x", "Good");
    let rel = super::super::layout::rel_path(manifest.parent().unwrap(), &path);
    let mixed = Changes { changed: Files::from([(rel, fs.read(&path).unwrap()), ("library/general/symbol/broken.json".into(), b"{}".to_vec())]), ..Changes::default() };
    let applied = apply(&prj, &mixed);
    assert_eq!(applied.invalid.len(), 1, "{:?}", applied.invalid);
    assert_eq!(name(applied.project.as_ref().unwrap(), "user:x").as_deref(), Some("Good"));
    assert_eq!(applied.taken.changed.len(), 1);
}

#[test]
fn a_removed_file_removes_its_item() {
    let (fs, manifest, prj) = folder("removed");
    let mut watch = Watch::default();
    watch.scan(&fs, &manifest);
    fs.remove_file(&symbol_file(&fs, &manifest, "user:x")).unwrap();
    let changes = watch.scan(&fs, &manifest);
    assert_eq!((changes.changed.len(), changes.removed.len()), (0, 1));
    let applied = apply(&prj, &changes);
    assert_eq!(applied.items, vec!["symbol:user:x".to_string()]);
    assert_eq!(name(applied.project.as_ref().unwrap(), "user:x"), None);
    see(&fs, &manifest, &applied.taken, false);
    assert!(watch.scan(&fs, &manifest).is_empty());
}

#[test]
fn the_check_on_request_reads_every_file_and_a_refused_step_forgets_them() {
    let (fs, manifest, prj) = folder("all");
    assert!(Watch::default().scan_all(&fs, &manifest).is_empty(), "every file as read is no change");
    rename_in_file(&fs, &manifest, "user:x", "Edited");
    let changes = Watch::default().scan_all(&fs, &manifest);
    assert_eq!((changes.changed.len(), changes.removed.len()), (1, 0));
    let refused = take_changes(&fs, &manifest, &prj, &changes, |_| Err("refused".into()));
    assert_eq!(refused, LibraryFiles { applied: vec![], invalid: vec!["refused".into()] });
    assert_eq!(Watch::default().scan_all(&fs, &manifest), changes, "a refused step leaves the files unknown");
    let mut made = None;
    let looked = take_changes(&fs, &manifest, &prj, &changes, |next| {
        made = Some(next);
        Ok(true)
    });
    assert_eq!(looked, LibraryFiles { applied: vec!["symbol:user:x".into()], invalid: vec![] });
    assert_eq!(name(&made.unwrap(), "user:x").as_deref(), Some("Edited"));
    assert!(Watch::default().scan_all(&fs, &manifest).is_empty(), "seen once applied");
}
